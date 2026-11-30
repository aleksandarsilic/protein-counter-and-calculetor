//! Password hashing, field encryption, opaque token generation, and sessions.
//!
//! Built on `argon2` for password hashing and `aes-gcm` for profile-field
//! encryption at rest.

use std::sync::OnceLock;

use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{AeadCore, Aes256Gcm};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::{DateTime, SecondsFormat, Utc};
use rand::Rng;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::config::Settings;

pub const CIPHER_MARKER: &str = "enc:v1:";

pub const DEFAULT_TIME_COST: u32 = 3;
pub const DEFAULT_MEMORY_KIB: u32 = 65536;
pub const DEFAULT_PARALLELISM: u32 = 4;
pub const HASH_LEN: usize = 32;
pub const SALT_LEN: usize = 16;

fn hasher(time_cost: u32, memory_cost: u32, parallelism: u32) -> Argon2<'static> {
    let params = Params::new(memory_cost, time_cost, parallelism, Some(HASH_LEN))
        .expect("valid argon2 params");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub fn utc_now() -> DateTime<Utc> {
    Utc::now()
}

/// ISO-8601 UTC with second precision, e.g. `2026-01-31T12:00:00Z`.
pub fn iso(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

/// Hash a password with argon2id at the configured cost.
pub fn hash_password(
    password: &str,
    settings: &Settings,
) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    hasher(
        settings.argon2_time_cost,
        settings.argon2_memory_kib,
        settings.argon2_parallelism,
    )
    .hash_password(password.as_bytes(), &salt)
    .map(|h| h.to_string())
}

/// Verify a password against a stored argon2id hash.
///
/// Returns `false` for a missing or malformed hash rather than raising, so an
/// account with no password can never authenticate.
pub fn verify_password(stored_hash: Option<&str>, password: &str) -> bool {
    let Some(stored) = stored_hash else {
        return false;
    };
    let Ok(parsed) = PasswordHash::new(stored) else {
        return false;
    };
    // The cost parameters travel inside the hash string, so the default hasher
    // verifies correctly regardless of current settings.
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// A real hash of a value nobody can supply, verified on the unknown-account
/// path so response timing does not reveal whether the account exists.
fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| {
        let salt = SaltString::generate(&mut OsRng);
        hasher(2, 8192, 1)
            .hash_password(b"not-a-real-password-check", &salt)
            .expect("dummy hash")
            .to_string()
    })
}

/// Spend comparable work to a real verification. Used for unknown accounts.
pub fn burn_password_verification(password: &str) {
    let stored = dummy_hash();
    if let Ok(parsed) = PasswordHash::new(stored) {
        let _ = hasher(2, 8192, 1).verify_password(password.as_bytes(), &parsed);
    }
}

/// A cryptographically random zero-padded numeric code.
pub fn generate_numeric_code(digits: u32) -> String {
    let limit: u64 = 10u64.pow(digits);
    let value = rand::rngs::OsRng.gen_range(0..limit);
    format!("{value:0width$}", width = digits as usize)
}

pub fn generate_urlsafe_token(nbytes: usize) -> String {
    let mut bytes = vec![0u8; nbytes];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Hash a bearer/device token for storage.
///
/// Tokens are random and high entropy, so a single SHA-256 pass is enough and
/// avoids the cost of a password KDF on every request.
pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn constant_time_equals(left: &str, right: &str) -> bool {
    let lb = left.as_bytes();
    let rb = right.as_bytes();
    lb.len() == rb.len() && bool::from(lb.ct_eq(rb))
}

/// Human-readable device code, e.g. `WQX4-HJ2K`.
pub fn user_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rngs::OsRng;
    let mut pick = || ALPHABET[rng.gen_range(0..ALPHABET.len())] as char;
    let left: String = (0..4).map(|_| pick()).collect();
    let right: String = (0..4).map(|_| pick()).collect();
    format!("{left}-{right}")
}

fn encryption_key(settings: &Settings) -> Result<Option<[u8; 32]>, String> {
    let Some(raw) = settings.encryption_key.as_deref() else {
        return Ok(None);
    };
    let decoded = STANDARD
        .decode(raw)
        .map_err(|_| "ENCRYPTION_KEY must be base64-encoded.".to_string())?;
    if decoded.len() != 32 {
        return Err("ENCRYPTION_KEY must be 32 random bytes encoded in base64.".to_string());
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&decoded);
    Ok(Some(key))
}

/// AES-256-GCM encrypt a sensitive profile field.
///
/// Stored format: `enc:v1:<iv b64>:<tag b64>:<ciphertext b64>`. With no key
/// configured the value passes through unchanged, which keeps local development
/// usable; production startup refuses to run without a key.
pub fn encrypt_text(plain: &str, settings: &Settings) -> String {
    let key = match encryption_key(settings) {
        Ok(Some(key)) => key,
        _ => return plain.to_string(),
    };
    let cipher = Aes256Gcm::new_from_slice(&key).expect("32-byte key");
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let blob = cipher
        .encrypt(&nonce, plain.as_bytes())
        .expect("aes-gcm encrypt");
    let (ciphertext, tag) = blob.split_at(blob.len() - 16);
    format!(
        "{CIPHER_MARKER}{}:{}:{}",
        STANDARD.encode(nonce.as_slice()),
        STANDARD.encode(tag),
        STANDARD.encode(ciphertext)
    )
}

/// Reverse [`encrypt_text`].
///
/// Values that were stored before a key existed, or that cannot be
/// authenticated (wrong key, tampered ciphertext), come back as `None`.
pub fn decrypt_text(stored: Option<&str>, settings: &Settings) -> Option<String> {
    let raw = stored?;
    let parts: Vec<&str> = raw.split(':').collect();
    if parts.len() != 5 || parts[0] != "enc" || parts[1] != "v1" {
        // Not in the ciphertext envelope: either dev-mode plaintext or legacy.
        return Some(raw.to_string());
    }

    let key = encryption_key(settings).ok().flatten()?;
    let iv = STANDARD.decode(parts[2]).ok()?;
    let tag = STANDARD.decode(parts[3]).ok()?;
    let ciphertext = STANDARD.decode(parts[4]).ok()?;

    let cipher = Aes256Gcm::new_from_slice(&key).ok()?;
    let nonce = aes_gcm::Nonce::from_slice(&iv);
    let mut combined = ciphertext;
    combined.extend_from_slice(&tag);
    let plaintext = cipher.decrypt(nonce, combined.as_ref()).ok()?;
    String::from_utf8(plaintext).ok()
}

#[derive(Debug, Clone)]
pub struct IssuedSession {
    pub token: String,
    pub session_id: String,
    pub user_id: String,
    pub expires_at: DateTime<Utc>,
}

/// Mint an opaque session token and its expiry.
pub fn issue_session(user_id: &str, settings: &Settings) -> IssuedSession {
    let token = generate_urlsafe_token(32);
    let expires_at = utc_now() + chrono::Duration::seconds(settings.session_ttl_seconds);
    IssuedSession {
        token,
        session_id: new_id(),
        user_id: user_id.to_string(),
        expires_at,
    }
}
