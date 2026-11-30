//! Plans and the account's subscription.
//!
//! No payment provider is involved. `POST /api/billing/subscribe` moves the
//! account between the same rows a real provider webhook would, so the pricing
//! UI and the entitlement checks are exercised for real while the money side
//! stays out of the codebase.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};

use crate::app::AppState;
use crate::billing::{effective_plan, BillingRepository, Entitlements, PLAN_FREE};
use crate::config::Settings;
use crate::db::{Database, DbParam};
use crate::limits::{ITEMS_LIMIT, TEAM_LIMIT};
use crate::middleware::{enforce_rate_limit, message_response, AuthUser, ClientIp, JsonBody};
use crate::security::{iso, new_id, utc_now};

/// A billing period is 30 days. Real providers send their own end date; this is
/// only used to display "renews on ...".
const PERIOD_DAYS: i64 = 30;
const TEAM_MAX_MEMBERS: i64 = 10;
const MEAL_NAME_MAX: usize = 120;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/plans", get(list_plans))
        .route("/api/billing/subscription", get(subscription))
        .route("/api/billing/subscribe", post(subscribe))
        .route("/api/billing/cancel", post(cancel))
        .route("/api/team", get(team_state).post(create_team))
        .route("/api/team/join", post(join_team))
        .route("/api/team/meals", get(list_team_meals).post(add_team_meal))
}

fn billing<'a>(db: &'a Database, settings: &'a Settings) -> BillingRepository<'a> {
    BillingRepository::new(db, settings)
}

/// The plan catalogue is public: the pricing screen is shown before sign-in.
async fn list_plans(State(state): State<Arc<AppState>>, ClientIp(ip): ClientIp) -> Response {
    if let Some(limited) = enforce_rate_limit(&ITEMS_LIMIT, &state, &ip) {
        return limited;
    }
    match billing(&state.db, &state.settings).list_plans().await {
        Ok(plans) => {
            let out: Vec<Value> = plans.iter().map(|plan| plan.to_json()).collect();
            (StatusCode::OK, axum::Json(json!({ "plans": out }))).into_response()
        }
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

/// The signed-in account's current plan, with the full plan detail so the
/// client can render "you are on Pro" without a second request.
async fn subscription(State(state): State<Arc<AppState>>, AuthUser(user_id): AuthUser) -> Response {
    let repo = billing(&state.db, &state.settings);
    let now = iso(utc_now());
    let sub = match repo.ensure_free(&user_id, &now).await {
        Ok(sub) => sub,
        Err(_) => return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    let plan = repo
        .find_plan(&sub.plan_id)
        .await
        .ok()
        .flatten()
        .map(|plan| plan.to_json());
    let entitlements = Entitlements::for_plan(effective_plan(Some(&sub))).to_json(&sub.plan_id);
    (
        StatusCode::OK,
        axum::Json(json!({
            "subscription": sub.to_json(),
            "plan": plan,
            "entitlements": entitlements,
        })),
    )
        .into_response()
}

/// Switch plans. `{"planId": "pro"}` upgrades; `{"planId": "free"}` downgrades.
async fn subscribe(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&ITEMS_LIMIT, &state, &ip) {
        return limited;
    }
    let Some(plan_id) = payload.get("planId").and_then(Value::as_str) else {
        return message_response(StatusCode::BAD_REQUEST, "A plan is required.");
    };
    let repo = billing(&state.db, &state.settings);
    let plan = match repo.find_plan(plan_id).await {
        Ok(Some(plan)) => plan,
        Ok(None) => return message_response(StatusCode::BAD_REQUEST, "That plan does not exist."),
        Err(_) => return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };

    let now = iso(utc_now());
    let period_end = if plan.price_cents > 0 {
        Some(iso(utc_now() + chrono::Duration::days(PERIOD_DAYS)))
    } else {
        None
    };
    if repo
        .set_plan(&user_id, &plan.id, &now, period_end.as_deref())
        .await
        .is_err()
    {
        return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error.");
    }

    let sub = repo.subscription(&user_id).await.ok().flatten();
    (
        StatusCode::OK,
        axum::Json(json!({
            "message": format!("You are now on the {} plan.", plan.name),
            "subscription": sub.map(|s| s.to_json()),
            "plan": plan.to_json(),
        })),
    )
        .into_response()
}

/// Cancel: drop back to free immediately. With a real provider this would keep
/// the paid plan until the period ends and mark it canceled instead.
async fn cancel(State(state): State<Arc<AppState>>, AuthUser(user_id): AuthUser) -> Response {
    let repo = billing(&state.db, &state.settings);
    let now = iso(utc_now());
    if repo.cancel(&user_id, &now).await.is_err() {
        return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error.");
    }
    let plan = repo.find_plan(PLAN_FREE).await.ok().flatten();
    (
        StatusCode::OK,
        axum::Json(json!({
            "message": "Your subscription was canceled. You are on the Free plan.",
            "plan": plan.map(|p| p.to_json()),
        })),
    )
        .into_response()
}

// ---- team (Team plan only) --------------------------------------------------

/// The team the caller belongs to, if any, with its members and shared meals.
async fn team_state(State(state): State<Arc<AppState>>, AuthUser(user_id): AuthUser) -> Response {
    match load_team(&state, &user_id).await {
        Ok(view) => (StatusCode::OK, axum::Json(view)).into_response(),
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

async fn load_team(state: &AppState, user_id: &str) -> Result<Value, crate::db::DbError> {
    let team = state
        .db
        .query_one(
            "SELECT t.id, t.name, t.owner_id, t.created_at FROM teams t \
             JOIN team_members m ON m.team_id = t.id WHERE m.user_id = ?",
            &[user_id.into()],
        )
        .await?;
    let Some(team) = team else {
        return Ok(json!({ "team": null }));
    };
    let team_id = team.as_string("id").unwrap_or_default();
    let members = state
        .db
        .query(
            "SELECT m.user_id, m.role, m.joined_at, u.full_name, u.email \
             FROM team_members m JOIN users u ON u.id = m.user_id \
             WHERE m.team_id = ? ORDER BY m.joined_at ASC",
            &[team_id.clone().into()],
        )
        .await?;
    let meals = state
        .db
        .query(
            "SELECT id, user_id, name, protein, calories, created_at \
             FROM team_meals WHERE team_id = ? ORDER BY created_at DESC",
            &[team_id.clone().into()],
        )
        .await?;
    Ok(json!({
        "team": {
            "id": team_id,
            "name": team.as_string("name"),
            "ownerId": team.as_string("owner_id"),
            "createdAt": team.as_string("created_at"),
            "members": members.iter().map(|row| row.to_json()).collect::<Vec<_>>(),
            "meals": meals.iter().map(|row| row.to_json()).collect::<Vec<_>>(),
        }
    }))
}

async fn create_team(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&TEAM_LIMIT, &state, &ip) {
        return limited;
    }
    if let Some(response) = require_team_plan(&state, &user_id).await {
        return response;
    }
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        return message_response(StatusCode::BAD_REQUEST, "A team name is required.");
    }
    if name.chars().count() > 80 {
        return message_response(StatusCode::BAD_REQUEST, "Team name is too long.");
    }

    let existing = load_team(&state, &user_id).await.ok().and_then(|v| {
        v.get("team")
            .and_then(|t| if t.is_null() { None } else { Some(()) })
    });
    if existing.is_some() {
        return message_response(StatusCode::CONFLICT, "You are already on a team.");
    }

    let now = iso(utc_now());
    let team_id = new_id();
    let mut writer = match state.db.write().await {
        Ok(w) => w,
        Err(_) => return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    let result = async {
        writer
            .execute(
                "INSERT INTO teams (id, name, owner_id, created_at) VALUES (?, ?, ?, ?)",
                &[
                    team_id.clone().into(),
                    name.into(),
                    user_id.clone().into(),
                    now.clone().into(),
                ],
            )
            .await?;
        writer
            .execute(
                "INSERT INTO team_members (team_id, user_id, role, joined_at) VALUES (?, ?, ?, ?)",
                &[
                    team_id.clone().into(),
                    user_id.clone().into(),
                    "owner".into(),
                    now.clone().into(),
                ],
            )
            .await?;
        Ok::<_, crate::db::DbError>(())
    }
    .await;
    match result {
        Ok(()) => {
            if writer.commit().await.is_err() {
                return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error.");
            }
        }
        Err(_) => return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }

    match load_team(&state, &user_id).await {
        Ok(view) => (StatusCode::CREATED, axum::Json(view)).into_response(),
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

async fn join_team(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&TEAM_LIMIT, &state, &ip) {
        return limited;
    }
    if let Some(response) = require_team_plan(&state, &user_id).await {
        return response;
    }
    let Some(team_id) = payload.get("teamId").and_then(Value::as_str) else {
        return message_response(StatusCode::BAD_REQUEST, "A team is required.");
    };
    let team = match state
        .db
        .query_one("SELECT id FROM teams WHERE id = ?", &[team_id.into()])
        .await
    {
        Ok(Some(row)) => row,
        Ok(None) => return message_response(StatusCode::NOT_FOUND, "That team does not exist."),
        Err(_) => return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    let team_id = team.as_string("id").unwrap_or_default();

    let members = match state
        .db
        .query(
            "SELECT COUNT(*) AS n FROM team_members WHERE team_id = ?",
            &[team_id.clone().into()],
        )
        .await
    {
        Ok(rows) => rows.first().and_then(|r| r.as_i64("n")).unwrap_or(0),
        Err(_) => return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    if members >= TEAM_MAX_MEMBERS {
        return message_response(StatusCode::CONFLICT, "This team is full.");
    }

    let now = iso(utc_now());
    let inserted = state
        .db
        .execute(
            "INSERT INTO team_members (team_id, user_id, role, joined_at) SELECT ?, ?, 'member', ? \
             WHERE NOT EXISTS (SELECT 1 FROM team_members WHERE team_id = ? AND user_id = ?)",
            &[
                team_id.clone().into(),
                user_id.clone().into(),
                now.into(),
                team_id.clone().into(),
                user_id.clone().into(),
            ],
        )
        .await;
    match inserted {
        Ok(_) => match load_team(&state, &user_id).await {
            Ok(view) => (StatusCode::OK, axum::Json(view)).into_response(),
            Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
        },
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

async fn list_team_meals(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> Response {
    match load_team(&state, &user_id).await {
        Ok(view) => (StatusCode::OK, axum::Json(view)).into_response(),
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

async fn add_team_meal(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    ClientIp(ip): ClientIp,
    JsonBody(payload): JsonBody,
) -> Response {
    if let Some(limited) = enforce_rate_limit(&TEAM_LIMIT, &state, &ip) {
        return limited;
    }
    if let Some(response) = require_team_plan(&state, &user_id).await {
        return response;
    }
    let team_id = match current_team_id(&state, &user_id).await {
        Ok(Some(id)) => id,
        Ok(None) => return message_response(StatusCode::BAD_REQUEST, "You are not on a team."),
        Err(_) => return message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    };
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() || name.chars().count() > MEAL_NAME_MAX {
        return message_response(StatusCode::BAD_REQUEST, "A meal name is required.");
    }
    let protein = payload
        .get("protein")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let calories = payload.get("calories").and_then(Value::as_f64);
    let now = iso(utc_now());

    let result = state
        .db
        .execute(
            "INSERT INTO team_meals (id, team_id, user_id, name, protein, calories, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                new_id().into(),
                team_id.into(),
                user_id.clone().into(),
                name.into(),
                DbParam::Real(protein),
                match calories {
                    Some(value) => DbParam::Real(value),
                    None => DbParam::Null,
                },
                now.into(),
            ],
        )
        .await;
    match result {
        Ok(_) => match load_team(&state, &user_id).await {
            Ok(view) => (StatusCode::CREATED, axum::Json(view)).into_response(),
            Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
        },
        Err(_) => message_response(StatusCode::INTERNAL_SERVER_ERROR, "Server error."),
    }
}

async fn current_team_id(
    state: &AppState,
    user_id: &str,
) -> Result<Option<String>, crate::db::DbError> {
    let row = state
        .db
        .query_one(
            "SELECT team_id FROM team_members WHERE user_id = ? ORDER BY joined_at ASC",
            &[user_id.into()],
        )
        .await?;
    Ok(row.and_then(|row| row.as_string("team_id")))
}

/// A response to return when the caller is not on the Team plan, else `None`.
/// A lookup failure is treated as denied, never as allowed.
async fn require_team_plan(state: &AppState, user_id: &str) -> Option<Response> {
    let repo = billing(&state.db, &state.settings);
    let denied = || {
        Some(message_response(
            StatusCode::FORBIDDEN,
            "Sharing is a Team plan feature. Upgrade to create or join a team.",
        ))
    };
    let sub = match repo.ensure_free(user_id, &iso(utc_now())).await {
        Ok(sub) => sub,
        Err(_) => {
            return Some(message_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Server error.",
            ))
        }
    };
    if Entitlements::for_plan(effective_plan(Some(&sub))).team {
        None
    } else {
        denied()
    }
}
