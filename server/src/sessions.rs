//! Opaque session tokens with server-side revocation.
//!
//! A token is `<user_id>.<expiry_epoch>.<nonce>.<hmac>`. The HMAC uses a
//! domain-separated
//! key derived from the configured secret, so a token cannot be forged and a
//! signature produced here can never validate as anything else.
//!
//! Identity and expiry are checked without a database read. Whether the session
//! was revoked does require one, which is the price of making "sign out"
//! actually invalidate the token instead of only clearing it in the browser.

use std::fmt;

use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::config::Settings;
use crate::db::Database;
use crate::security::{generate_urlsafe_token, hash_token, iso, new_id, utc_now};

const TOKEN_PURPOSE: &[u8] = b"protein-session-v1";

type HmacSha256 = Hmac<Sha256>;

/// The token is well formed but its session row is gone or revoked.
#[derive(Debug, Clone)]
pub struct SessionNotFound;

impl fmt::Display for SessionNotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Session is no longer valid.")
    }
}

impl std::error::Error for SessionNotFound {}

#[derive(Debug, Clone)]
pub struct IssuedSession {
    pub token: String,
    pub session_id: String,
    pub user_id: String,
    pub expires_at: String,
}

fn signing_key(settings: &Settings) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(TOKEN_PURPOSE).expect("hmac accepts any key length");
    mac.update(settings.jwt_secret.as_bytes());
    mac.finalize().into_bytes().into()
}

fn signature(settings: &Settings, payload: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(&signing_key(settings)).expect("hmac key");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Return the user id when the token is well formed, unexpired, and signed.
///
/// Revocation is not checked here; [`SessionStore::require_live`] does that.
pub fn verify_token(token: &str, settings: &Settings) -> Option<String> {
    if token.is_empty() {
        return None;
    }
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let (user_id, expiry_raw, nonce, provided) = (parts[0], parts[1], parts[2], parts[3]);
    if user_id.is_empty() || expiry_raw.is_empty() || nonce.is_empty() || provided.is_empty() {
        return None;
    }

    let payload = format!("{user_id}.{expiry_raw}.{nonce}");
    let expected = signature(settings, &payload);
    if !crate::security::constant_time_equals(&expected, provided) {
        return None;
    }

    let expires_epoch: i64 = expiry_raw.parse().ok()?;
    if expires_epoch <= utc_now().timestamp() {
        return None;
    }
    Some(user_id.to_string())
}

pub struct SessionStore<'a> {
    db: &'a Database,
    settings: &'a Settings,
}

impl<'a> SessionStore<'a> {
    pub fn new(db: &'a Database, settings: &'a Settings) -> Self {
        Self { db, settings }
    }

    /// Mint a token and record the session so it can be revoked later.
    pub async fn issue(
        &self,
        user_id: &str,
        user_agent: Option<&str>,
        ip: Option<&str>,
    ) -> Result<IssuedSession, crate::db::DbError> {
        let now = utc_now();
        let expires_at = now + chrono::Duration::seconds(self.settings.session_ttl_seconds);
        let expires_epoch = expires_at.timestamp();
        let payload = format!("{user_id}.{expires_epoch}.{}", generate_urlsafe_token(16));
        let token = format!("{payload}.{}", signature(self.settings, &payload));
        let session_id = new_id();

        let truncate = |value: Option<&str>, limit: usize| -> Option<String> {
            let value = value.unwrap_or("");
            let clipped: String = value.chars().take(limit).collect();
            if clipped.is_empty() {
                None
            } else {
                Some(clipped)
            }
        };

        self.db
            .execute(
                "INSERT INTO sessions (id, user_id, token_hash, created_at, expires_at, \
                 revoked_at, user_agent, ip) VALUES (?, ?, ?, ?, ?, NULL, ?, ?)",
                &[
                    session_id.clone().into(),
                    user_id.into(),
                    hash_token(&token).into(),
                    iso(now).into(),
                    iso(expires_at).into(),
                    truncate(user_agent, 200).into(),
                    truncate(ip, 64).into(),
                ],
            )
            .await?;

        Ok(IssuedSession {
            token,
            session_id,
            user_id: user_id.to_string(),
            expires_at: iso(expires_at),
        })
    }

    /// The user id when the session row exists, is unrevoked, and unexpired.
    pub async fn find_live(&self, token: &str) -> Result<Option<String>, crate::db::DbError> {
        let row = self
            .db
            .query_one(
                "SELECT user_id, expires_at FROM sessions \
                 WHERE token_hash = ? AND revoked_at IS NULL",
                &[hash_token(token).into()],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let expires_at = row.as_string("expires_at").unwrap_or_default();
        if expires_at <= iso(utc_now()) {
            return Ok(None);
        }
        Ok(row.as_string("user_id"))
    }

    /// Error unless the session is still usable.
    pub async fn require_live(&self, token: &str, user_id: &str) -> Result<(), RequirementError> {
        let row = self
            .db
            .query_one(
                "SELECT user_id, expires_at FROM sessions \
                 WHERE token_hash = ? AND revoked_at IS NULL",
                &[hash_token(token).into()],
            )
            .await
            .map_err(RequirementError::Db)?;
        let Some(row) = row else {
            return Err(RequirementError::NotFound);
        };
        if row.as_string("user_id").as_deref() != Some(user_id) {
            return Err(RequirementError::NotFound);
        }
        let expires_at = row.as_string("expires_at").unwrap_or_default();
        if expires_at <= iso(utc_now()) {
            return Err(RequirementError::NotFound);
        }
        Ok(())
    }

    pub async fn revoke(&self, token: &str) -> Result<bool, crate::db::DbError> {
        let affected = self
            .db
            .execute(
                "UPDATE sessions SET revoked_at = ? WHERE token_hash = ? AND revoked_at IS NULL",
                &[iso(utc_now()).into(), hash_token(token).into()],
            )
            .await?;
        Ok(affected > 0)
    }

    pub async fn revoke_all(&self, user_id: &str) -> Result<u64, crate::db::DbError> {
        self.db
            .execute(
                "UPDATE sessions SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL",
                &[iso(utc_now()).into(), user_id.into()],
            )
            .await
    }

    pub async fn active_count(&self, user_id: &str) -> Result<i64, crate::db::DbError> {
        let row = self
            .db
            .query_one(
                "SELECT COUNT(*) AS n FROM sessions WHERE user_id = ? AND revoked_at IS NULL",
                &[user_id.into()],
            )
            .await?;
        Ok(row.and_then(|r| r.as_i64("n")).unwrap_or(0))
    }

    pub async fn purge_closed(&self) -> Result<u64, crate::db::DbError> {
        self.db
            .execute(
                "DELETE FROM sessions WHERE expires_at <= ? OR revoked_at IS NOT NULL",
                &[iso(utc_now()).into()],
            )
            .await
    }
}

/// Failure from [`SessionStore::require_live`].
#[derive(Debug)]
pub enum RequirementError {
    NotFound,
    Db(crate::db::DbError),
}

impl fmt::Display for RequirementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RequirementError::NotFound => f.write_str("Session is no longer valid."),
            RequirementError::Db(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RequirementError {}
