//! Health and readiness endpoints.

use std::sync::Arc;
use std::time::Instant;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json};
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::app::AppState;
use crate::security::{iso, utc_now};

static STARTED_AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
const VERSION: &str = "2.0.0";

fn started() -> Instant {
    *STARTED_AT.get_or_init(Instant::now)
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/health/cache", get(cache_health))
        .route("/api/config", get(public_config))
}

async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let mut database_ok = true;
    if state.db.query_one("SELECT 1 AS ok", &[]).await.is_err() {
        database_ok = false;
    }
    let payload = json!({
        "status": if database_ok { "ok" } else { "degraded" },
        "message": "Server is running",
        "version": VERSION,
        "env": state.settings.env,
        "uptimeSeconds": started().elapsed().as_secs(),
        "time": iso(utc_now()),
        "db": if database_ok { "connected" } else { "unavailable" },
        "mailer": if crate::mailer::is_configured(&state.settings) { "smtp" } else { "log" },
        "requiresExternalKeys": false
    });
    let status = if database_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(payload))
}

async fn cache_health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let stats = crate::foods::cache_stats(&state.db)
        .await
        .unwrap_or_else(|_| json!({"foods": 0, "recipes": 0}));
    Json(json!({ "cache": stats }))
}

async fn public_config(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(json!({
        "signInMethods": ["passwordlessCode", "password", "deviceCode"],
        "passwordlessCodeDigits": 6,
        "passwordlessCodeTtlSeconds": 600,
        "sessionTtlSeconds": state.settings.session_ttl_seconds,
        "devCodesExposed": state.settings.expose_dev_codes,
        "socialLogin": false,
        "externalKeysRequired": false,
    }))
}
