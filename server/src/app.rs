//! Axum app wiring.
use std::sync::Arc;

use axum::http::{header, HeaderValue, Method};
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::config::{Settings, DEV_JWT_SECRET};
use crate::db::{describe_target, open_database};
use crate::limits::{AccountLockout, RateLimiter, GLOBAL_LIMIT};
use crate::security::{iso, utc_now};

pub const ROBOTS_TXT: &str = "User-agent: *\nAllow: /\nDisallow: /api/\n";

pub fn security_txt_body(contact_email: &str) -> String {
    format!(
        "Contact: mailto:{contact_email}\n\
         Expires: 2027-09-13T00:00:00.000Z\n\
         Preferred-Languages: en\n\
         Canonical: /.well-known/security.txt\n"
    )
}

#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub db: Arc<crate::db::Database>,
    pub limiter: Arc<RateLimiter>,
    pub lockout: Arc<AccountLockout>,
}

impl AppState {
    pub async fn new(settings: Settings) -> Result<Self, crate::db::DbError> {
        let settings_arc = Arc::new(settings);
        let db = open_database(&settings_arc, &iso(utc_now())).await?;
        let db_arc = Arc::new(db);
        let limiter = Arc::new(RateLimiter::new(settings_arc.rate_limit_enabled));
        let lockout = Arc::new(AccountLockout::new());
        Ok(Self {
            settings: settings_arc,
            db: db_arc,
            limiter,
            lockout,
        })
    }

    pub fn database_target(&self) -> String {
        describe_target(&self.db)
    }

    pub async fn close(&self) {
        self.db.close().await;
    }
}

#[derive(Clone)]
pub struct RequestContext {
    pub csp_nonce: String,
    pub request_id: String,
}

fn csp_policy(nonce: &str) -> String {
    if nonce.is_empty() {
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; connect-src 'self'; font-src 'self' data:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'; form-action 'self'".to_string()
    } else {
        format!("default-src 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; connect-src 'self'; font-src 'self' data:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'; form-action 'self'")
    }
}

fn nonce() -> String {
    use rand::distributions::Alphanumeric;
    use rand::Rng;
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(16)
        .map(char::from)
        .collect()
}

async fn security_headers(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
    mut request: axum::extract::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let ctx = RequestContext {
        csp_nonce: nonce(),
        request_id: crate::logging::new_request_id(),
    };
    request.extensions_mut().insert(ctx.clone());
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let mut timer = crate::logging::Timer::new();
    let mut response = next.run(request).await;
    timer.stop();

    let headers = response.headers_mut();
    headers.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        axum::http::header::X_FRAME_OPTIONS,
        axum::http::HeaderValue::from_static("DENY"),
    );
    headers.insert(
        axum::http::header::REFERRER_POLICY,
        axum::http::HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        axum::http::header::HeaderName::from_static("permissions-policy"),
        axum::http::HeaderValue::from_static(
            "camera=(self), microphone=(), geolocation=(), payment=(), usb=(), \
             serial=(), interest-cohort=()",
        ),
    );
    headers.insert(
        axum::http::header::HeaderName::from_static("cross-origin-opener-policy"),
        axum::http::HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        axum::http::header::HeaderName::from_static("cross-origin-resource-policy"),
        axum::http::HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        axum::http::header::HeaderName::from_static("x-permitted-cross-domain-policies"),
        axum::http::HeaderValue::from_static("none"),
    );
    // Auth tokens and account data must never be written to a shared cache.
    if path.starts_with("/api/") {
        headers.insert(
            axum::http::header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store"),
        );
    }
    headers.insert(
        axum::http::header::HeaderName::from_static("x-request-id"),
        axum::http::HeaderValue::from_str(&ctx.request_id)
            .unwrap_or_else(|_| axum::http::HeaderValue::from_static("")),
    );
    let csp = csp_policy(&ctx.csp_nonce);
    if let Ok(h) = axum::http::HeaderValue::from_str(&csp) {
        headers.insert(axum::http::header::CONTENT_SECURITY_POLICY, h);
    }
    if state.settings.is_production {
        headers.insert(
            axum::http::header::STRICT_TRANSPORT_SECURITY,
            axum::http::HeaderValue::from_static("max-age=15552000; includeSubDomains; preload"),
        );
    }
    let _ = headers.remove("x-powered-by");
    tracing::info!(
        requestId = %ctx.request_id,
        method = %method,
        path = %path,
        status = response.status().as_u16(),
        durationMs = timer.elapsed_ms,
        "request"
    );
    response
}

// ---- global rate limiting ---------------------------------------------------

async fn global_rate_limit(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
    request: axum::extract::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    if request.uri().path().starts_with("/api/") {
        let ip = crate::middleware::client_ip(&request, &state.settings);
        if let Some(limited) = crate::middleware::enforce_rate_limit(&GLOBAL_LIMIT, &state, &ip) {
            return limited;
        }
    }
    next.run(request).await
}

// ---- app factory ------------------------------------------------------------

pub fn build_app(state: AppState) -> axum::Router {
    use axum::routing::get;

    let shared = Arc::new(state);
    let client_dist = shared.settings.client_dist.clone();

    let mut app = axum::Router::new()
        .route("/api/openapi.json", get(openapi_json))
        .route("/api/docs", get(docs_spec))
        .route("/api/docs-ui", get(docs_ui))
        .route("/.well-known/security.txt", get(security_txt))
        .route("/security.txt", get(security_txt_legacy))
        .route("/robots.txt", get(robots))
        .merge(crate::routers::health::router())
        .merge(crate::routers::auth::router())
        .merge(crate::routers::billing::router())
        .merge(crate::routers::foods::router())
        .merge(crate::routers::items::router());

    let has_dist = std::path::Path::new(&client_dist).is_dir();
    app = app.fallback(move |request: axum::extract::Request<axum::body::Body>| {
        let client_dist = client_dist.clone();
        let has_dist = has_dist;
        async move { spa_or_404(request, client_dist, has_dist).await }
    });

    // The packaged app runs in a WebView on a local scheme, so every request it
    // makes is cross-origin. Without this the phone cannot reach the API at all.
    // Credentials are not allowed: the app authenticates with a bearer token in
    // the Authorization header, never with cookies.
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(
            shared
                .settings
                .cors_origins
                .iter()
                .filter_map(|origin| HeaderValue::from_str(origin).ok()),
        ))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        .expose_headers([header::HeaderName::from_static("x-request-id")])
        .max_age(std::time::Duration::from_secs(600));

    app.layer(axum::middleware::from_fn_with_state(
        shared.clone(),
        global_rate_limit,
    ))
    .layer(axum::middleware::from_fn_with_state(
        shared.clone(),
        security_headers,
    ))
    .layer(cors)
    .with_state(shared)
}

async fn spa_or_404(
    request: axum::extract::Request<axum::body::Body>,
    client_dist: String,
    has_dist: bool,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let path = request.uri().path().trim_start_matches('/').to_string();
    if path == "api" || path.starts_with("api/") {
        return (
            axum::http::StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"message": "Not found."})),
        )
            .into_response();
    }
    if !has_dist {
        return (
            axum::http::StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"message": "Not Found"})),
        )
            .into_response();
    }
    let base = std::path::Path::new(&client_dist);
    if !path.is_empty() {
        // Only plain path segments are allowed. `..`, an absolute path, or a
        // Windows drive/prefix would let a request read files outside the built
        // client, so those requests are rejected instead of joined.
        let Some(candidate) = safe_join(base, &path) else {
            return (
                axum::http::StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"message": "Not Found"})),
            )
                .into_response();
        };
        if candidate.is_file() {
            let cache = if path.starts_with("assets/") {
                "public, max-age=31536000, immutable"
            } else {
                "public, max-age=0, must-revalidate"
            };
            return file_response(&candidate, cache).await;
        }
    }
    file_response(&base.join("index.html"), "no-store").await
}

/// Join a URL path onto the static directory, refusing segments that could
/// escape it. Returns `None` for `..`, absolute paths, and Windows prefixes.
fn safe_join(base: &std::path::Path, relative: &str) -> Option<std::path::PathBuf> {
    use std::path::Component;
    let mut joined = base.to_path_buf();
    for component in std::path::Path::new(relative).components() {
        match component {
            Component::Normal(part) => joined.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(joined)
}

async fn file_response(path: &std::path::Path, cache: &str) -> axum::response::Response {
    use axum::response::IntoResponse;
    match tokio::fs::read(path).await {
        Ok(bytes) => {
            let content_type = content_type_for(path);
            let mut response = (
                axum::http::StatusCode::OK,
                [(axum::http::header::CONTENT_TYPE, content_type)],
            )
                .into_response();
            *response.body_mut() = axum::body::Body::from(bytes);
            response.headers_mut().insert(
                axum::http::header::CACHE_CONTROL,
                axum::http::HeaderValue::from_str(cache).unwrap(),
            );
            response
        }
        Err(_) => (
            axum::http::StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"message": "Not Found"})),
        )
            .into_response(),
    }
}

fn content_type_for(path: &std::path::Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "txt" => "text/plain; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    }
    .to_string()
}

// ---- docs / security handlers ----------------------------------------------

async fn openapi_json() -> axum::Json<serde_json::Value> {
    axum::Json(crate::docs::openapi_spec())
}

async fn docs_spec() -> axum::Json<serde_json::Value> {
    axum::Json(crate::docs::openapi_spec())
}

async fn docs_ui(
    axum::extract::Extension(ctx): axum::extract::Extension<RequestContext>,
) -> axum::response::Html<String> {
    // fall through
    axum::response::Html(crate::docs::docs_ui_html(&ctx.csp_nonce))
}

async fn security_txt(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> impl axum::response::IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; charset=utf-8",
        )],
        security_txt_body(&state.settings.security_contact_email),
    )
}

async fn security_txt_legacy(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> impl axum::response::IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; charset=utf-8",
        )],
        security_txt_body(&state.settings.security_contact_email),
    )
}

async fn robots() -> impl axum::response::IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; charset=utf-8",
        )],
        ROBOTS_TXT,
    )
}

pub fn assert_config(settings: &Settings) -> Result<(), Box<dyn std::error::Error>> {
    if !settings.is_production {
        return Ok(());
    }
    if settings.jwt_secret == DEV_JWT_SECRET || settings.jwt_secret.len() < 32 {
        return Err("JWT_SECRET must be set to a long random value in production.".into());
    }
    if !settings.encryption_key_set {
        return Err("ENCRYPTION_KEY must be set in production.".into());
    }
    if settings.public_url.starts_with("http://") {
        return Err("PUBLIC_URL must be an https:// URL in production.".into());
    }
    if !settings.uses_mysql() {
        return Err("DATABASE_URL must point at MySQL in production.".into());
    }
    if !settings.rate_limit_enabled {
        return Err("RATE_LIMIT_ENABLED must stay on in production.".into());
    }
    if settings.security_contact_email.trim().is_empty()
        || settings.security_contact_email == "security@example.com"
    {
        return Err("SECURITY_CONTACT_EMAIL must be a real address in production.".into());
    }
    for origin in &settings.cors_origins {
        let native = crate::config::NATIVE_ORIGINS.contains(&origin.as_str());
        if !native && !origin.starts_with("https://") {
            return Err(format!("CORS origin {origin} must use https:// in production.").into());
        }
    }
    Ok(())
}
