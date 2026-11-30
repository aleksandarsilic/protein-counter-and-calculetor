//! Account creation, password sign-in, passwordless sign-in, and profile.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{json, Value};

use crate::app::{AppState, RequestContext};
use crate::flows::{
    device_flow_page, is_valid_user_code, normalize_user_code, CODE_PURPOSE_PASSWORDLESS,
    CODE_TTL_SECONDS,
};
use crate::limits::{
    CHECK_EMAIL_LIMIT, DEVICE_APPROVE_LIMIT, DEVICE_POLL_LIMIT, DEVICE_START_LIMIT, LOGIN_LIMIT,
    MAGIC_LINK_LIMIT, RESEND_LIMIT, SIGNUP_LIMIT, VERIFY_LIMIT,
};
use crate::mailer::{is_configured, send_code_email};
use crate::middleware::{enforce_rate_limit, message_response, AuthUser, ClientIp, JsonBody};
use crate::security::{burn_password_verification, hash_password, iso, utc_now, verify_password};
use crate::sessions::SessionStore;
use crate::users::{
    normalize_email, public_user, validate_profile, UserRecord, UserRepository, ValidationError,
    PASSWORD_MAX, PASSWORD_MIN,
};

const GENERIC_LOGIN_MESSAGE: &str = "Incorrect email or password.";
const GENERIC_LINK_MESSAGE: &str = "Check your inbox for a sign-in code.";
const CODE_DIGITS: usize = 6;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/auth/signup", axum::routing::post(signup))
        .route(
            "/api/auth/link/request",
            axum::routing::post(request_sign_in_code),
        )
        .route(
            "/api/auth/link/verify",
            axum::routing::post(verify_sign_in_code),
        )
        .route("/api/auth/resend-code", axum::routing::post(resend_code))
        .route("/api/auth/check-email", axum::routing::post(check_email))
        .route("/api/auth/login", axum::routing::post(login))
        .route("/api/auth/password", axum::routing::post(set_password))
        .route("/api/auth/logout", axum::routing::post(logout))
        .route(
            "/api/auth/logout-all",
            axum::routing::post(logout_everywhere),
        )
        .route("/api/auth/me", get(me).patch(update_me))
        .route("/api/auth/profile", axum::routing::put(update_profile))
        .route("/api/auth/account", axum::routing::delete(delete_account))
        .route("/api/auth/device/start", axum::routing::post(device_start))
        .route("/api/auth/device/poll", axum::routing::post(device_poll))
        .route("/api/auth/device/verify", get(device_verify_page))
        .route(
            "/api/auth/device/approve",
            axum::routing::post(device_approve),
        )
        .route("/api/auth/device/deny", axum::routing::post(device_deny))
        .route("/api/auth/device/session", get(device_session))
}

fn fail(status: StatusCode, message: &str) -> Response {
    message_response(status, message)
}

fn minutes(seconds: i64) -> i64 {
    let rounded = ((seconds as f64) / 60.0).round() as i64;
    rounded.max(1)
}

fn users(state: &AppState) -> UserRepository<'_> {
    UserRepository::new(&state.db, &state.settings)
}

fn sessions(state: &AppState) -> SessionStore<'_> {
    SessionStore::new(&state.db, &state.settings)
}

fn flows(state: &AppState) -> crate::flows::AuthFlowStore<'_> {
    crate::flows::AuthFlowStore::new(&state.db, &state.settings)
}

/// Mark the account verified if needed and mint a session token.
async fn issue_session(
    state: &AppState,
    mut user: UserRecord,
    user_agent: &str,
    ip: &str,
    message: &str,
) -> Response {
    if !user.is_verified {
        let _ = users(state).mark_verified(&user.id).await;
        user.is_verified = true;
    }
    let session = match sessions(state)
        .issue(
            &user.id,
            Some(&user_agent[..user_agent.len().min(200)]),
            Some(ip),
        )
        .await
    {
        Ok(session) => session,
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    (
        StatusCode::OK,
        axum::Json(json!({
            "message": message,
            "token": session.token,
            "expiresAt": session.expires_at,
            "user": public_user(&user, &state.settings),
        })),
    )
        .into_response()
}

/// Create a sign-in code for `email` and try to deliver it.
async fn issue_and_deliver(state: &AppState, email: &str) -> (bool, Option<String>) {
    let repo = users(state);
    let Some(user) = repo.find_by_email(email).await.ok().flatten() else {
        return (false, None);
    };
    let code = match flows(state)
        .create_challenge(&user.id, CODE_PURPOSE_PASSWORDLESS, CODE_TTL_SECONDS)
        .await
    {
        Ok((code, _expires)) => code,
        Err(_) => return (false, None),
    };

    if !is_configured(&state.settings) {
        if send_code_email(&state.settings, email, &code, CODE_TTL_SECONDS / 60)
            .await
            .is_err()
        {
            // Written to the log only; that is not delivery.
        }
        return (false, Some(code));
    }

    match send_code_email(&state.settings, email, &code, CODE_TTL_SECONDS / 60).await {
        Ok(()) => (true, None),
        Err(_) => (false, Some(code)),
    }
}

fn link_sent_response(state: &AppState, email: &str, dev_code: Option<String>) -> Response {
    // The same reply for a brand-new address and one that already has an
    // account: status, message, and fields must not reveal which it was.
    let mut body = json!({ "message": GENERIC_LINK_MESSAGE, "email": email });
    if state.settings.expose_dev_codes && !is_configured(&state.settings) {
        if let Some(code) = dev_code {
            body["devCode"] = json!(code);
        }
    }
    (StatusCode::ACCEPTED, axum::Json(body)).into_response()
}

// ---- account creation -------------------------------------------------------

async fn signup(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&SIGNUP_LIMIT, &state, &ip) {
        return limited;
    }

    let raw_email = payload.get("email");
    if !matches!(raw_email, Some(Value::String(_))) {
        return fail(StatusCode::BAD_REQUEST, "Email address is not valid.");
    }
    let Some(email) = normalize_email(raw_email) else {
        return fail(StatusCode::BAD_REQUEST, "Email address is not valid.");
    };

    let raw_name = payload.get("fullName");
    if let Some(value) = raw_name {
        if !matches!(value, Value::String(_)) {
            return fail(StatusCode::BAD_REQUEST, "Full name is not valid.");
        }
    }
    let name = raw_name
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .chars()
        .take(80)
        .collect::<String>();
    let name = if name.is_empty() {
        email
            .split('@')
            .next()
            .unwrap_or("")
            .chars()
            .take(80)
            .collect()
    } else {
        name
    };

    let raw_password = payload.get("password");
    if let Some(value) = raw_password {
        if !matches!(value, Value::Null | Value::String(_)) {
            return fail(StatusCode::BAD_REQUEST, "Password must be text.");
        }
    }
    let password = raw_password.and_then(Value::as_str).unwrap_or("");
    if !password.is_empty() && !(PASSWORD_MIN..=PASSWORD_MAX).contains(&password.chars().count()) {
        return fail(
            StatusCode::BAD_REQUEST,
            &format!("Password must be {PASSWORD_MIN} to {PASSWORD_MAX} characters."),
        );
    }

    let exists = users(&state).email_exists(&email).await.unwrap_or(false);
    if exists {
        let (_delivered, code) = issue_and_deliver(&state, &email).await;
        return link_sent_response(&state, &email, code);
    }

    let mut password_hash = String::new();
    if !password.is_empty() {
        match hash_password(password, &state.settings) {
            Ok(hash) => password_hash = hash,
            Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
        }
    }

    let user = match users(&state)
        .create(&name, &email, &password_hash, Some("Web"))
        .await
    {
        Ok(user) => user,
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    let _ = user;

    let (_delivered, code) = issue_and_deliver(&state, &email).await;
    link_sent_response(&state, &email, code)
}

// ---- passwordless sign-in ---------------------------------------------------

async fn request_sign_in_code(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&MAGIC_LINK_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(email) = normalize_email(payload.get("email")) else {
        return fail(StatusCode::BAD_REQUEST, "Email address is not valid.");
    };
    let (_delivered, code) = issue_and_deliver(&state, &email).await;
    link_sent_response(&state, &email, code)
}

async fn verify_sign_in_code(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&VERIFY_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(email) = normalize_email(payload.get("email")) else {
        return fail(
            StatusCode::BAD_REQUEST,
            "Enter the 6-digit code from your email.",
        );
    };
    let Some(code) = payload.get("code").and_then(Value::as_str) else {
        return fail(
            StatusCode::BAD_REQUEST,
            "Enter the 6-digit code from your email.",
        );
    };
    let code = code.trim().to_string();
    if code.len() != CODE_DIGITS || !code.chars().all(|c| c.is_ascii_digit()) {
        return fail(
            StatusCode::BAD_REQUEST,
            "Enter the 6-digit code from your email.",
        );
    }

    let Some(user) = users(&state).find_by_email(&email).await.ok().flatten() else {
        burn_password_verification(&code);
        return fail(
            StatusCode::UNAUTHORIZED,
            "That code is not valid or has expired.",
        );
    };

    match flows(&state)
        .consume_challenge(&user.id, CODE_PURPOSE_PASSWORDLESS, &code)
        .await
    {
        Ok(true) => {}
        _ => {
            return fail(
                StatusCode::UNAUTHORIZED,
                "That code is not valid or has expired.",
            )
        }
    }

    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    issue_session(&state, user, &user_agent, &ip, "Signed in.").await
}

async fn resend_code(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&RESEND_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(email) = normalize_email(payload.get("email")) else {
        return fail(StatusCode::BAD_REQUEST, "Email address is not valid.");
    };
    let (_delivered, code) = issue_and_deliver(&state, &email).await;
    link_sent_response(&state, &email, code)
}

async fn check_email(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&CHECK_EMAIL_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(email) = normalize_email(payload.get("email")) else {
        return fail(StatusCode::BAD_REQUEST, "Email address is not valid.");
    };
    let user = users(&state).find_by_email(&email).await.ok().flatten();
    (
        StatusCode::OK,
        axum::Json(json!({
            "exists": user.is_some(),
            "hasPassword": user.as_ref().map(UserRecord::has_password).unwrap_or(false),
        })),
    )
        .into_response()
}

// ---- password sign-in -------------------------------------------------------

async fn login(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&LOGIN_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(email) = normalize_email(payload.get("email")) else {
        return fail(StatusCode::BAD_REQUEST, "Email and password are required.");
    };
    let Some(password) = payload.get("password").and_then(Value::as_str) else {
        return fail(StatusCode::BAD_REQUEST, "Email and password are required.");
    };

    if let Some(remaining) = state.lockout.remaining_seconds(&email) {
        return fail(
            StatusCode::TOO_MANY_REQUESTS,
            &format!(
                "Too many failed attempts. Try again in {} minutes.",
                minutes(remaining)
            ),
        );
    }

    let user = users(&state).find_by_email(&email).await.ok().flatten();
    let verified = match &user {
        Some(record) => verify_password(record.password_hash.as_deref(), password),
        None => false,
    };
    if !verified {
        if user.is_none() {
            burn_password_verification(password);
        }
        let (locked, lock_seconds) = state.lockout.record_failure(&email);
        if locked {
            return fail(
                StatusCode::TOO_MANY_REQUESTS,
                &format!(
                    "Too many failed attempts. Try again in {} minutes.",
                    minutes(lock_seconds)
                ),
            );
        }
        state.limiter.refund(&ip, &LOGIN_LIMIT);
        return fail(StatusCode::UNAUTHORIZED, GENERIC_LOGIN_MESSAGE);
    }

    state.lockout.clear(&email);
    state.limiter.refund(&ip, &LOGIN_LIMIT);
    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    issue_session(&state, user.unwrap(), &user_agent, &ip, "Signed in.").await
}

async fn set_password(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    JsonBody(payload): JsonBody,
) -> Response {
    let Some(password) = payload.get("password").and_then(Value::as_str) else {
        return fail(
            StatusCode::BAD_REQUEST,
            &format!("Password must be {PASSWORD_MIN} to {PASSWORD_MAX} characters."),
        );
    };
    if !(PASSWORD_MIN..=PASSWORD_MAX).contains(&password.chars().count()) {
        return fail(
            StatusCode::BAD_REQUEST,
            &format!("Password must be {PASSWORD_MIN} to {PASSWORD_MAX} characters."),
        );
    }

    let Some(user) = users(&state).find_by_id(&user_id).await.ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    };

    if user.has_password() {
        let current = payload.get("currentPassword").and_then(Value::as_str);
        match current {
            Some(value) if verify_password(user.password_hash.as_deref(), value) => {}
            _ => return fail(StatusCode::UNAUTHORIZED, "Current password is not correct."),
        }
    }

    let hash = match hash_password(password, &state.settings) {
        Ok(hash) => hash,
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    if users(&state)
        .set_password_hash(&user.id, &hash)
        .await
        .is_err()
    {
        return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error.");
    }
    let _ = sessions(&state).revoke_all(&user.id).await;
    let session = match sessions(&state).issue(&user.id, None, None).await {
        Ok(session) => session,
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    (
        StatusCode::OK,
        axum::Json(json!({
            "message": "Password updated. Other devices were signed out.",
            "token": session.token,
            "expiresAt": session.expires_at,
            "user": public_user(&user, &state.settings),
        })),
    )
        .into_response()
}

// ---- sessions ---------------------------------------------------------------

async fn logout(
    State(state): State<Arc<AppState>>,
    AuthUser(_user_id): AuthUser,
    request: axum::extract::Request<axum::body::Body>,
) -> Response {
    let token = request
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .map(|h| {
            if h.to_ascii_lowercase().starts_with("bearer ") {
                h[7..].trim().to_string()
            } else {
                String::new()
            }
        })
        .unwrap_or_default();
    let _ = sessions(&state).revoke(&token).await;
    (
        StatusCode::OK,
        axum::Json(json!({"message": "Signed out."})),
    )
        .into_response()
}

async fn logout_everywhere(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> Response {
    let count = sessions(&state).revoke_all(&user_id).await.unwrap_or(0);
    (
        StatusCode::OK,
        axum::Json(json!({"message": format!("Signed out of {count} device(s).")})),
    )
        .into_response()
}

async fn me(State(state): State<Arc<AppState>>, AuthUser(user_id): AuthUser) -> Response {
    let Some(user) = users(&state).find_by_id(&user_id).await.ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    };
    let active = sessions(&state).active_count(&user.id).await.unwrap_or(0);
    (
        StatusCode::OK,
        axum::Json(json!({
            "user": public_user(&user, &state.settings),
            "activeSessions": active,
        })),
    )
        .into_response()
}

async fn update_me(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    JsonBody(payload): JsonBody,
) -> Response {
    let Some(user) = users(&state).find_by_id(&user_id).await.ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    };

    if let Some(value) = payload.get("fullName") {
        let Some(name) = value.as_str() else {
            return fail(StatusCode::BAD_REQUEST, "Full name is not valid.");
        };
        let clean = name.trim();
        let length = clean.chars().count();
        if !(2..=80).contains(&length) {
            return fail(
                StatusCode::BAD_REQUEST,
                "Full name must be 2 to 80 characters.",
            );
        }
        let _ = state
            .db
            .execute(
                "UPDATE users SET full_name = ? WHERE id = ?",
                &[clean.into(), user.id.clone().into()],
            )
            .await;
    }

    if let Some(value) = payload.get("deviceName") {
        let Some(name) = value.as_str() else {
            return fail(StatusCode::BAD_REQUEST, "Device name is not valid.");
        };
        let trimmed: String = name.trim().chars().take(64).collect();
        let trimmed = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        let _ = users(&state)
            .set_device_name(&user.id, trimmed.as_deref())
            .await;
    }

    let updated = users(&state).find_by_id(&user.id).await.ok().flatten();
    let Some(updated) = updated else {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    };
    (
        StatusCode::OK,
        axum::Json(json!({ "user": public_user(&updated, &state.settings) })),
    )
        .into_response()
}

// ---- profile ----------------------------------------------------------------

async fn update_profile(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    JsonBody(payload): JsonBody,
) -> Response {
    let (age, weight_kg, height_cm) = match validate_profile(
        payload.get("age"),
        payload.get("weightKg"),
        payload.get("heightCm"),
    ) {
        Ok(values) => values,
        Err(ValidationError { message }) => return fail(StatusCode::BAD_REQUEST, &message),
    };

    let Some(user) = users(&state).find_by_id(&user_id).await.ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    };

    if users(&state)
        .update_profile(&user.id, age, weight_kg, height_cm)
        .await
        .is_err()
    {
        return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error.");
    }
    let updated = users(&state).find_by_id(&user.id).await.ok().flatten();
    let Some(updated) = updated else {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    };
    (
        StatusCode::OK,
        axum::Json(json!({
            "message": "Profile saved.",
            "user": public_user(&updated, &state.settings),
        })),
    )
        .into_response()
}

async fn delete_account(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> Response {
    let deleted = users(&state).delete(&user_id).await.unwrap_or(false);
    if !deleted {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    }
    (
        StatusCode::OK,
        axum::Json(json!({"message": "Account deleted."})),
    )
        .into_response()
}

// ---- device code flow -------------------------------------------------------

async fn device_start(State(state): State<Arc<AppState>>, ClientIp(ip): ClientIp) -> Response {
    if let Some(limited) = enforce_rate_limit(&DEVICE_START_LIMIT, &state, &ip) {
        return limited;
    }
    match flows(&state).start_device_flow().await {
        Ok(value) => (StatusCode::OK, axum::Json(value)).into_response(),
        Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

async fn device_poll(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&DEVICE_POLL_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(device_code) = payload.get("deviceCode").and_then(Value::as_str) else {
        return fail(StatusCode::BAD_REQUEST, "Missing device code.");
    };
    if device_code.is_empty() {
        return fail(StatusCode::BAD_REQUEST, "Missing device code.");
    }

    let (status, user_id) = match flows(&state).poll_device_flow(device_code).await {
        Ok(result) => result,
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    if status != "authorized" || user_id.is_none() {
        return (StatusCode::OK, axum::Json(json!({ "status": status }))).into_response();
    }

    let Some(user) = users(&state)
        .find_by_id(user_id.as_deref().unwrap_or(""))
        .await
        .ok()
        .flatten()
    else {
        return (
            StatusCode::OK,
            axum::Json(json!({ "status": "expired_token" })),
        )
            .into_response();
    };

    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    issue_session(&state, user, &user_agent, &ip, "Signed in.").await
}

async fn device_verify_page(
    axum::extract::Extension(ctx): axum::extract::Extension<RequestContext>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let user_code = params.get("user_code").cloned().unwrap_or_default();
    Html(device_flow_page(&user_code, &ctx.csp_nonce)).into_response()
}

async fn device_approve(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    AuthUser(user_id): AuthUser,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&DEVICE_APPROVE_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(code) = payload.get("userCode").and_then(Value::as_str) else {
        return fail(
            StatusCode::BAD_REQUEST,
            "Enter the code shown on your device.",
        );
    };
    if !is_valid_user_code(code) {
        return fail(
            StatusCode::BAD_REQUEST,
            "That code is not right. It should be 8 characters.",
        );
    }
    let normalized = normalize_user_code(code.trim());

    let row = match flows(&state).find_device_flow_by_code(&normalized).await {
        Ok(row) => row,
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    let Some(row) = row else {
        return fail(
            StatusCode::NOT_FOUND,
            "That code is not valid or has expired.",
        );
    };
    if row.as_string("expires_at").unwrap_or_default() <= iso(utc_now()) {
        return fail(
            StatusCode::NOT_FOUND,
            "That code is not valid or has expired.",
        );
    }
    if row.as_string("status").as_deref() != Some("pending") {
        return fail(StatusCode::CONFLICT, "That request was already handled.");
    }

    match flows(&state)
        .approve_device_flow(&normalized, &user_id)
        .await
    {
        Ok(true) => {}
        _ => return fail(StatusCode::CONFLICT, "That request was already handled."),
    }

    (
        StatusCode::OK,
        axum::Json(json!({"message": "Device approved. You can close this tab."})),
    )
        .into_response()
}

async fn device_deny(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    AuthUser(_user_id): AuthUser,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&DEVICE_APPROVE_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(code) = payload.get("userCode").and_then(Value::as_str) else {
        return fail(
            StatusCode::BAD_REQUEST,
            "Enter the code shown on your device.",
        );
    };
    if !is_valid_user_code(code) {
        return fail(
            StatusCode::BAD_REQUEST,
            "That code is not right. It should be 8 characters.",
        );
    }
    let normalized = normalize_user_code(code.trim());

    let row = match flows(&state).find_device_flow_by_code(&normalized).await {
        Ok(row) => row,
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    let Some(row) = row else {
        return fail(
            StatusCode::NOT_FOUND,
            "That code is not valid or has expired.",
        );
    };
    if row.as_string("expires_at").unwrap_or_default() <= iso(utc_now()) {
        return fail(
            StatusCode::NOT_FOUND,
            "That code is not valid or has expired.",
        );
    }

    match flows(&state).deny_device_flow(&normalized).await {
        Ok(true) => {}
        _ => return fail(StatusCode::CONFLICT, "That request was already handled."),
    }
    (
        StatusCode::OK,
        axum::Json(json!({"message": "Request denied."})),
    )
        .into_response()
}

async fn device_session(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> Response {
    let Some(user) = users(&state).find_by_id(&user_id).await.ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "User not found.");
    };
    (
        StatusCode::OK,
        axum::Json(json!({ "user": public_user(&user, &state.settings) })),
    )
        .into_response()
}
