//! Items endpoints.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{json, Value};

use crate::app::AppState;
use crate::limits::ITEMS_LIMIT;
use crate::middleware::{enforce_rate_limit, message_response, AuthUser, ClientIp, JsonBody};
use crate::security::{iso, new_id, utc_now};

pub const NAME_MAX: usize = 80;
pub const DESCRIPTION_MAX: usize = 500;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/api/items", get(list_items).post(create_item))
}

async fn list_items(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    AuthUser(_user_id): AuthUser,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&ITEMS_LIMIT, &state, &ip) {
        return limited;
    }
    match state
        .db
        .query("SELECT * FROM items ORDER BY created_at DESC", &[])
        .await
    {
        Ok(rows) => {
            let out: Vec<Value> = rows.iter().map(|row| row.to_json()).collect();
            (StatusCode::OK, axum::Json(out)).into_response()
        }
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

async fn create_item(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    AuthUser(_user_id): AuthUser,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&ITEMS_LIMIT, &state, &ip) {
        return limited;
    }
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        return message_response(StatusCode::BAD_REQUEST, "Name is required.");
    }
    if name.chars().count() > NAME_MAX {
        return message_response(
            StatusCode::BAD_REQUEST,
            format!("Name must be {NAME_MAX} characters or fewer."),
        );
    }
    let description = payload
        .get("description")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if description.is_empty() {
        return message_response(StatusCode::BAD_REQUEST, "Description is required.");
    }
    if description.chars().count() > DESCRIPTION_MAX {
        return message_response(
            StatusCode::BAD_REQUEST,
            format!("Description must be {DESCRIPTION_MAX} characters or fewer."),
        );
    }

    let item = json!({
        "id": new_id(),
        "name": name,
        "description": description,
        "createdAt": iso(utc_now()),
    });
    let result = state
        .db
        .execute(
            "INSERT INTO items (id, name, description, created_at) VALUES (?, ?, ?, ?)",
            &[
                item["id"].as_str().unwrap_or("").into(),
                name.into(),
                description.into(),
                item["createdAt"].as_str().unwrap_or("").into(),
            ],
        )
        .await;
    match result {
        Ok(_) => (StatusCode::CREATED, axum::Json(item)).into_response(),
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}
