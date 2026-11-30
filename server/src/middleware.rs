//! Shared request helpers: client IP resolution, optional JSON bodies, bearer
//! authentication, and rate-limit enforcement.

use std::sync::Arc;

use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Map, Value};

use crate::app::AppState;
use crate::config::Settings;
use crate::error::ApiError;
use crate::limits::LimitRule;
use crate::sessions::{verify_token, RequirementError, SessionStore};

/// Resolve the caller's address.
///
/// Only the forwarded headers are trusted when a proxy is declared, and only the
/// configured number of hops, so a caller cannot spoof `X-Forwarded-For` to walk
/// around every rate limit.
pub fn client_ip(request: &Request, settings: &Settings) -> String {
    if settings.trust_proxy_hops > 0 {
        if let Some(forwarded) = request.headers().get("x-forwarded-for") {
            if let Ok(text) = forwarded.to_str() {
                let parts: Vec<&str> = text
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .collect();
                if !parts.is_empty() {
                    let hops = settings.trust_proxy_hops as usize;
                    let index = if parts.len() <= hops {
                        0
                    } else {
                        parts.len() - hops
                    };
                    return parts[index].to_string();
                }
            }
        }
    }
    request
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|info| info.0.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// The caller's address, resolved once so handlers can rate-limit by it.
pub struct ClientIp(pub String);

impl FromRequestParts<Arc<AppState>> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        if state.settings.trust_proxy_hops > 0 {
            if let Some(forwarded) = parts.headers.get("x-forwarded-for") {
                if let Ok(text) = forwarded.to_str() {
                    let items: Vec<&str> = text
                        .split(',')
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .collect();
                    if !items.is_empty() {
                        let hops = state.settings.trust_proxy_hops as usize;
                        let index = if items.len() <= hops {
                            0
                        } else {
                            items.len() - hops
                        };
                        return Ok(ClientIp(items[index].to_string()));
                    }
                }
            }
        }
        let ip = parts
            .extensions
            .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
            .map(|info| info.0.ip().to_string())
            .unwrap_or_else(|| "unknown".to_string());
        Ok(ClientIp(ip))
    }
}

/// The 429 response for a rule that has been exhausted.
pub fn rate_limit_response(rule: &LimitRule, retry_after: i64) -> Response {
    let mut response = (
        StatusCode::TOO_MANY_REQUESTS,
        Json(json!({ "message": rule.message })),
    )
        .into_response();
    let headers = response.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&retry_after.to_string()) {
        headers.insert(header::RETRY_AFTER, v.clone());
        headers.insert("X-RateLimit-Reset", v);
    }
    if let Ok(v) = HeaderValue::from_str(&rule.limit.to_string()) {
        headers.insert("X-RateLimit-Limit", v);
    }
    response
}

/// Shared guard used by routers. Returns a 429 response when over budget.
pub fn enforce_rate_limit(rule: &LimitRule, state: &AppState, bucket: &str) -> Option<Response> {
    let (allowed, _remaining, retry_after) = state.limiter.check(bucket, rule);
    if allowed {
        None
    } else {
        Some(rate_limit_response(rule, retry_after))
    }
}

/// A JSON object body, defaulting to `{}` when the request has no body.
///
/// An empty request is accepted and a non-object is rejected with the same
/// validation error every route returns.
pub struct JsonBody(pub Map<String, Value>);

impl JsonBody {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }
}

impl<S: Send + Sync> FromRequest<S> for JsonBody {
    type Rejection = ApiError;

    async fn from_request(req: Request, _state: &S) -> Result<Self, Self::Rejection> {
        let bytes = axum::body::to_bytes(req.into_body(), 1024 * 1024)
            .await
            .map_err(|_| ApiError::bad_request("Invalid request: body."))?;
        if bytes.is_empty() {
            return Ok(JsonBody(Map::new()));
        }
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(map)) => Ok(JsonBody(map)),
            _ => Err(ApiError::bad_request("Invalid request: body.")),
        }
    }
}

/// The authenticated user id, resolved from a bearer token.
pub struct AuthUser(pub String);

impl FromRequestParts<Arc<AppState>> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        if !header.to_ascii_lowercase().starts_with("bearer ") {
            return Err(ApiError::unauthorized("Not authorized."));
        }
        let token = header[7..].trim();
        let Some(user_id) = verify_token(token, &state.settings) else {
            return Err(ApiError::unauthorized("Invalid or expired session."));
        };
        let sessions = SessionStore::new(&state.db, &state.settings);
        match sessions.require_live(token, &user_id).await {
            Ok(()) => Ok(AuthUser(user_id)),
            Err(RequirementError::NotFound) => Err(ApiError::unauthorized(
                "This session was signed out. Please sign in again.",
            )),
            Err(RequirementError::Db(_)) => Err(ApiError::internal("Server error.")),
        }
    }
}

/// Extract the raw bearer token from request headers.
pub fn bearer_token(parts: &Parts) -> String {
    let header = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if header.to_ascii_lowercase().starts_with("bearer ") {
        header[7..].trim().to_string()
    } else {
        String::new()
    }
}

/// Build a `{"message": ...}` JSON response with the given status.
pub fn message_response(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({ "message": message.into() }))).into_response()
}
