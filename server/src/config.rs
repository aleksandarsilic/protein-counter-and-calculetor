//! Runtime configuration, read from the process environment.
//!
//! Every value has a development default and production startup is refused (see
//! [`crate::app::assert_config`]) when a default would be unsafe.

use std::sync::RwLock;

/// Placeholder so a laptop can boot with no configuration at all. Production
/// startup rejects this value outright.
pub const DEV_JWT_SECRET: &str = "dev-only-insecure-secret-change-me";

pub const DEFAULT_POOL_SIZE: u32 = 10;
pub const DEFAULT_CONNECT_RETRIES: u32 = 30;
pub const DEFAULT_CONNECT_RETRY_DELAY: f64 = 1.0;
pub const DEFAULT_PORT: u16 = 5000;

/// The packaged app runs inside a WebView that is served from a local scheme,
/// so the phone or emulator is always a cross-origin caller of the API. These
/// origins are therefore always allowed; a real deployment adds its own web
/// origins through `CORS_ORIGINS`.
pub const NATIVE_ORIGINS: [&str; 2] = ["https://localhost", "capacitor://localhost"];

fn env_nonempty(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => Some(value),
        _ => None,
    }
}

fn flag(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Err(_) => default,
        Ok(raw) => matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        ),
    }
}

fn int(name: &str, default: i64) -> i64 {
    match std::env::var(name) {
        Err(_) => default,
        Ok(raw) => {
            if raw.trim().is_empty() {
                return default;
            }
            raw.trim().parse::<i64>().unwrap_or(default)
        }
    }
}

fn float(name: &str, default: f64) -> f64 {
    match std::env::var(name) {
        Err(_) => default,
        Ok(raw) => {
            if raw.trim().is_empty() {
                return default;
            }
            raw.trim().parse::<f64>().unwrap_or(default)
        }
    }
}

/// The MySQL DSN, or `None` to run on SQLite.
///
/// A blank value is treated as unset rather than as an error, so a Compose file
/// that passes `DATABASE_URL=` does not stop the app from starting locally.
fn database_url() -> Option<String> {
    env_nonempty("DATABASE_URL")
}

/// `url` with any trailing slash removed.
fn rstrip_slash(url: &str) -> String {
    url.trim_end_matches('/').to_string()
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub env: String,
    pub is_production: bool,

    pub host: String,
    pub port: u16,

    pub public_url: String,
    pub client_url: String,

    pub database_path: String,
    pub database_url: Option<String>,
    pub database_pool_size: u32,
    pub database_connect_retries: u32,
    pub database_connect_retry_delay: f64,

    pub client_dist: String,

    pub jwt_secret: String,
    pub session_ttl_seconds: i64,

    pub encryption_key: Option<String>,
    pub encryption_key_set: bool,

    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_user: String,
    pub smtp_password: String,
    pub smtp_from: String,
    pub smtp_starttls: bool,

    pub mailer_transport: String,
    pub expose_dev_codes: bool,

    pub argon2_time_cost: u32,
    pub argon2_memory_kib: u32,
    pub argon2_parallelism: u32,

    pub cors_origins: Vec<String>,

    pub security_contact_email: String,

    pub food_cache_ttl_seconds: i64,
    pub food_upstream_timeout_seconds: f64,

    pub trust_proxy_hops: i64,

    pub rate_limit_enabled: bool,
}

impl Settings {
    /// Whether storage is MySQL rather than a local SQLite file.
    pub fn uses_mysql(&self) -> bool {
        self.database_url.is_some()
    }
}

pub fn load_settings() -> Settings {
    let env = env_nonempty("NODE_ENV")
        .or_else(|| env_nonempty("APP_ENV"))
        .unwrap_or_else(|| "development".to_string());
    let public_url = rstrip_slash(
        &env_nonempty("PUBLIC_URL").unwrap_or_else(|| "http://localhost:5000".to_string()),
    );
    let client_url = rstrip_slash(
        &env_nonempty("CLIENT_URL").unwrap_or_else(|| "http://localhost:5173".to_string()),
    );

    let raw_origins = env_nonempty("CORS_ORIGINS").unwrap_or_default();
    let mut origins: Vec<String> = raw_origins
        .split(',')
        .map(|o| o.trim())
        .filter(|o| !o.is_empty())
        .map(rstrip_slash)
        .collect();
    if origins.is_empty() {
        origins = vec![client_url.clone(), public_url.clone()];
    }
    // The packaged app always calls from a local scheme, so it is allowed
    // whether or not CORS_ORIGINS was configured.
    for native in NATIVE_ORIGINS {
        if !origins.iter().any(|origin| origin == native) {
            origins.push(native.to_string());
        }
    }

    let enc = env_nonempty("ENCRYPTION_KEY");
    let enc_set = enc.is_some();
    let is_production = env == "production";

    Settings {
        env,
        is_production,
        // 0.0.0.0 is correct for a container behind a reverse proxy. Binding to
        // loopback only is set via HOST.
        host: env_nonempty("HOST").unwrap_or_else(|| "0.0.0.0".to_string()),
        port: int("PORT", DEFAULT_PORT as i64) as u16,
        public_url,
        client_url,
        database_path: env_nonempty("DATABASE_PATH")
            .unwrap_or_else(|| "./data/protein.db".to_string()),
        database_url: database_url(),
        database_pool_size: int("DATABASE_POOL_SIZE", DEFAULT_POOL_SIZE as i64).max(1) as u32,
        database_connect_retries: int("DATABASE_CONNECT_RETRIES", DEFAULT_CONNECT_RETRIES as i64)
            .max(1) as u32,
        database_connect_retry_delay: float(
            "DATABASE_CONNECT_RETRY_DELAY",
            DEFAULT_CONNECT_RETRY_DELAY,
        ),
        client_dist: env_nonempty("CLIENT_DIST").unwrap_or_else(|| "./static".to_string()),
        jwt_secret: env_nonempty("JWT_SECRET").unwrap_or_else(|| DEV_JWT_SECRET.to_string()),
        session_ttl_seconds: int("SESSION_TTL_SECONDS", 7 * 24 * 60 * 60),
        encryption_key: enc,
        encryption_key_set: enc_set,
        smtp_host: env_nonempty("SMTP_HOST").unwrap_or_default(),
        smtp_port: int("SMTP_PORT", 587) as u16,
        smtp_user: env_nonempty("SMTP_USER").unwrap_or_default(),
        smtp_password: env_nonempty("SMTP_PASSWORD").unwrap_or_default(),
        smtp_from: env_nonempty("SMTP_FROM").unwrap_or_default(),
        smtp_starttls: flag("SMTP_STARTTLS", true),
        mailer_transport: env_nonempty("MAILER_TRANSPORT")
            .unwrap_or_else(|| "auto".to_string())
            .trim()
            .to_ascii_lowercase(),
        expose_dev_codes: flag("EXPOSE_DEV_CODES", !is_production),
        argon2_time_cost: int("ARGON2_TIME_COST", 3).max(1) as u32,
        argon2_memory_kib: int("ARGON2_MEMORY_KIB", 65536).max(8) as u32,
        argon2_parallelism: int("ARGON2_PARALLELISM", 4).max(1) as u32,
        cors_origins: origins,
        security_contact_email: env_nonempty("SECURITY_CONTACT_EMAIL")
            .unwrap_or_else(|| "security@example.com".to_string())
            .trim()
            .to_string(),
        food_cache_ttl_seconds: int("FOOD_CACHE_TTL_SECONDS", 24 * 60 * 60),
        food_upstream_timeout_seconds: float("FOOD_UPSTREAM_TIMEOUT_SECONDS", 8.0),
        trust_proxy_hops: int("TRUST_PROXY_HOPS", 1),
        rate_limit_enabled: flag("RATE_LIMIT_ENABLED", true),
    }
}

// `encryption_key_set` mirrors `bool(enc)`.

static SETTINGS_CACHE: RwLock<Option<Settings>> = RwLock::new(None);

/// Cached settings, so the environment is read once per process.
pub fn get_settings() -> Settings {
    {
        let guard = SETTINGS_CACHE.read().unwrap();
        if let Some(cached) = guard.as_ref() {
            return cached.clone();
        }
    }
    let loaded = load_settings();
    let mut guard = SETTINGS_CACHE.write().unwrap();
    *guard = Some(loaded.clone());
    loaded
}

/// Drop the cached settings. Used by tests that patch the environment.
pub fn reset_settings_cache() {
    let mut guard = SETTINGS_CACHE.write().unwrap();
    *guard = None;
}

pub fn random_jwt_secret() -> String {
    use base64::engine::general_purpose::URL_SAFE;
    use base64::Engine;
    use rand::RngCore;
    let mut bytes = [0u8; 48];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    URL_SAFE.encode(bytes)
}
