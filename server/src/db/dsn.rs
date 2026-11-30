//! MySQL DSN parsing: user, password, host, port, database, and Unix socket.

use percent_encoding::percent_decode_str;
use url::Url;

pub const DEFAULT_PORT: u16 = 3306;
pub const DEFAULT_CHARSET: &str = "utf8mb4";
pub const DEFAULT_CONNECT_TIMEOUT: u64 = 10;

#[derive(Debug, Clone)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Clone)]
pub struct MySqlTarget {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub database: String,
    pub charset: String,
    pub unix_socket: Option<String>,
    pub connect_timeout: u64,
}

impl MySqlTarget {
    /// Enough to identify the target in a log, with no credentials in it.
    pub fn safe_summary(&self) -> String {
        let where_ = self
            .unix_socket
            .clone()
            .unwrap_or_else(|| format!("{}:{}", self.host, self.port));
        format!("mysql://{}@{}/{}", self.user, where_, self.database)
    }
}

fn password_error(cause: &str) -> ConfigError {
    ConfigError(format!(
        "Could not read the port from DATABASE_URL ({cause}). This usually means the \
             password contains an unescaped '/', '@', ':' or '#'. Percent-encode it, or \
             generate a password with `openssl rand -hex 32`, which needs no escaping."
    ))
}

/// Read a MySQL DSN.
///
/// Accepts a `mysql://` URL. Credentials are percent-decoded, because they
/// routinely contain characters that are not URL-safe.
pub fn parse_mysql_url(url: &str) -> Result<MySqlTarget, ConfigError> {
    let raw = url.trim();
    if raw.is_empty() {
        return Err(ConfigError("DATABASE_URL is empty.".to_string()));
    }

    let parts = match Url::parse(raw) {
        Ok(parts) => parts,
        Err(exc) => {
            let text = exc.to_string();
            return Err(if text.contains("port") {
                password_error(&text)
            } else {
                ConfigError(format!("DATABASE_URL is not a valid URL ({text})."))
            });
        }
    };

    let scheme = parts.scheme().to_ascii_lowercase();
    if scheme != "mysql" {
        return Err(ConfigError(format!(
            "DATABASE_URL must start with mysql://, not '{}'.",
            parts.scheme()
        )));
    }

    if parts.path().is_empty() || parts.path() == "/" {
        return Err(ConfigError(
            "DATABASE_URL must name a database, e.g. mysql://user:pass@host:3306/app.".to_string(),
        ));
    }

    // A URL parser reads an unescaped `/` in the password as the end of
    // the authority, then blames the port when it parses the remainder. The
    // `url` crate instead parses the same input with an empty host. Both are
    // the same operator mistake, so both point at the password.
    if parts.host_str().map(str::is_empty).unwrap_or(true) {
        return Err(password_error("missing host"));
    }

    let mut charset = DEFAULT_CHARSET.to_string();
    let mut unix_socket: Option<String> = None;
    let mut connect_timeout = DEFAULT_CONNECT_TIMEOUT;
    for (key, value) in parts.query_pairs() {
        match key.as_ref() {
            "charset" => charset = value.to_string(),
            "unix_socket" => unix_socket = Some(value.to_string()),
            "connect_timeout" => connect_timeout = value.parse().unwrap_or(DEFAULT_CONNECT_TIMEOUT),
            _ => {}
        }
    }
    if charset != DEFAULT_CHARSET {
        // Everything the app stores is either ASCII or valid Unicode, but the
        // schema is written against utf8mb4 and a narrower charset would make
        // writes fail on names rather than on the thing that is actually wrong.
        return Err(ConfigError(format!(
            "DATABASE_URL requests charset '{charset}', but this schema requires utf8mb4."
        )));
    }

    let user = percent_decode_str(parts.username())
        .decode_utf8_lossy()
        .to_string();
    let password = parts
        .password()
        .map(|p| percent_decode_str(p).decode_utf8_lossy().to_string())
        .unwrap_or_default();
    let database = percent_decode_str(parts.path().trim_start_matches('/'))
        .decode_utf8_lossy()
        .to_string();

    Ok(MySqlTarget {
        host: parts.host_str().unwrap_or("localhost").to_string(),
        port: parts.port().unwrap_or(DEFAULT_PORT),
        user,
        password,
        database,
        charset,
        unix_socket,
        connect_timeout,
    })
}
