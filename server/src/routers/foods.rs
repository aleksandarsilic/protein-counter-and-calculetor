//! Nutrition and recipe endpoints.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{json, Value};

use crate::app::AppState;
use crate::foods::{
    fetch_recipe, fetch_recipe_suggestions, lookup_barcode, normalize_barcode, search_foods,
    MAX_SEARCH_RESULTS,
};
use crate::limits::FOOD_LIMIT;
use crate::middleware::{enforce_rate_limit, message_response, ClientIp};

pub const MAX_QUERY_LENGTH: usize = 120;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/foods/barcode/{barcode}", get(food_by_barcode))
        .route("/api/foods/search", get(food_search))
        .route("/api/recipes", get(recipe_suggestions))
        .route("/api/recipes/{meal_id}", get(recipe_detail))
}

async fn food_by_barcode(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    Path(barcode): Path<String>,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&FOOD_LIMIT, &state, &ip) {
        return limited;
    }
    let code = normalize_barcode(&barcode);
    if !(7..=14).contains(&code.chars().count()) {
        return message_response(StatusCode::BAD_REQUEST, "A barcode is 8 to 14 digits.");
    }
    match lookup_barcode(&state.settings, &state.db, &code).await {
        Ok(None) => (
            StatusCode::OK,
            axum::Json(json!({"found": false, "barcode": code})),
        )
            .into_response(),
        Ok(Some(record)) => {
            let mut body = record;
            if let Value::Object(map) = &mut body {
                map.insert("found".to_string(), json!(true));
            }
            (StatusCode::OK, axum::Json(body)).into_response()
        }
        Err(exc) => message_response(StatusCode::BAD_GATEWAY, exc.to_string()),
    }
}

async fn food_search(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&FOOD_LIMIT, &state, &ip) {
        return limited;
    }
    let raw = params.get("q").cloned().unwrap_or_default();
    if raw.chars().count() > MAX_QUERY_LENGTH {
        return message_response(StatusCode::BAD_REQUEST, "Invalid request: q.");
    }
    let term = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if term.is_empty() {
        return (
            StatusCode::OK,
            axum::Json(
                json!({"query": "", "count": 0, "limit": MAX_SEARCH_RESULTS, "results": []}),
            ),
        )
            .into_response();
    }
    if term.chars().count() > MAX_QUERY_LENGTH {
        return message_response(
            StatusCode::BAD_REQUEST,
            format!("Search text must be {MAX_QUERY_LENGTH} characters or fewer."),
        );
    }
    match search_foods(&state.settings, &state.db, &term).await {
        Ok(results) => (
            StatusCode::OK,
            axum::Json(json!({
                "query": term,
                "count": results.len(),
                "limit": MAX_SEARCH_RESULTS,
                "results": results,
            })),
        )
            .into_response(),
        Err(exc) => message_response(StatusCode::BAD_GATEWAY, exc.to_string()),
    }
}

async fn recipe_suggestions(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&FOOD_LIMIT, &state, &ip) {
        return limited;
    }
    let limit = match params.get("limit") {
        None => 30usize,
        Some(raw) => match raw.parse::<i64>() {
            Ok(value) if (1..=60).contains(&value) => value as usize,
            _ => return message_response(StatusCode::BAD_REQUEST, "Invalid request: limit."),
        },
    };
    match fetch_recipe_suggestions(&state.settings, &state.db, limit).await {
        Ok(meals) => (StatusCode::OK, axum::Json(json!({"meals": meals}))).into_response(),
        Err(exc) => message_response(StatusCode::BAD_GATEWAY, exc.to_string()),
    }
}

async fn recipe_detail(
    State(state): State<Arc<AppState>>,
    ClientIp(ip): ClientIp,
    Path(meal_id): Path<String>,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&FOOD_LIMIT, &state, &ip) {
        return limited;
    }
    if !meal_id.chars().all(|c| c.is_ascii_digit()) {
        return message_response(StatusCode::BAD_REQUEST, "That recipe id is not valid.");
    }
    match fetch_recipe(&state.settings, &state.db, &meal_id).await {
        Ok(None) => message_response(StatusCode::NOT_FOUND, "Recipe not found."),
        Ok(Some(recipe)) => (StatusCode::OK, axum::Json(recipe)).into_response(),
        Err(exc) => message_response(StatusCode::BAD_GATEWAY, exc.to_string()),
    }
}
