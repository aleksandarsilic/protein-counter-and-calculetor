//! Plans, subscriptions, and the entitlements they unlock.
//!
//! Payments are out of scope: there is no payment provider wired in. Enrolling
//! in a plan is a local state change so the feature is functional end to end
//! (pricing UI, gated behaviour, cancellation) without pretending to charge
//! anyone. When a provider is added it only has to move a subscription between
//! the same rows, so nothing above this module changes.

use serde_json::{json, Value};

use crate::config::Settings;
use crate::db::{Database, DbParam, Row};

pub const STATUS_ACTIVE: &str = "active";
pub const STATUS_CANCELED: &str = "canceled";

pub const PLAN_FREE: &str = crate::db::schema::PLAN_FREE;
pub const PLAN_PRO: &str = crate::db::schema::PLAN_PRO;
pub const PLAN_TEAM: &str = crate::db::schema::PLAN_TEAM;

/// A plan as shown to clients. `features` is split for the UI; the raw row
/// stores it as one `|`-separated string.
#[derive(Debug, Clone)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub price_cents: i64,
    pub interval: String,
    pub features: Vec<String>,
    pub sort_order: i64,
}

impl Plan {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "priceCents": self.price_cents,
            "priceLabel": format_price(self.price_cents),
            "interval": self.interval,
            "features": self.features,
            "sortOrder": self.sort_order,
        })
    }
}

/// A `$4.99`-style label. Prices are whole cents, so this never rounds oddly.
pub fn format_price(cents: i64) -> String {
    if cents <= 0 {
        return "Free".to_string();
    }
    format!("${}.{:02}", cents / 100, cents % 100)
}

fn row_to_plan(row: &Row) -> Plan {
    let raw_features = row.as_string("features").unwrap_or_default();
    Plan {
        id: row.as_string("id").unwrap_or_default(),
        name: row.as_string("name").unwrap_or_default(),
        price_cents: row.as_i64("price_cents").unwrap_or(0),
        interval: row
            .as_string("interval")
            .unwrap_or_else(|| "month".to_string()),
        features: raw_features
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        sort_order: row.as_i64("sort_order").unwrap_or(0),
    }
}

/// The plan a request is entitled to, plus its subscription state.
#[derive(Debug, Clone)]
pub struct Subscription {
    pub plan_id: String,
    pub status: String,
    pub started_at: String,
    pub current_period_end: Option<String>,
    pub canceled_at: Option<String>,
}

impl Subscription {
    pub fn is_active(&self) -> bool {
        self.status == STATUS_ACTIVE
    }

    pub fn to_json(&self) -> Value {
        json!({
            "planId": self.plan_id,
            "status": self.status,
            "startedAt": self.started_at,
            "currentPeriodEnd": self.current_period_end,
            "canceledAt": self.canceled_at,
        })
    }
}

pub struct BillingRepository<'a> {
    db: &'a Database,
    #[allow(dead_code)]
    settings: &'a Settings,
}

impl<'a> BillingRepository<'a> {
    pub fn new(db: &'a Database, settings: &'a Settings) -> Self {
        Self { db, settings }
    }

    /// Every plan, cheapest first. This is what the pricing screen renders.
    pub async fn list_plans(&self) -> Result<Vec<Plan>, crate::db::DbError> {
        let rows = self
            .db
            .query(
                "SELECT id, name, price_cents, interval, features, sort_order \
                 FROM plans ORDER BY sort_order ASC",
                &[],
            )
            .await?;
        Ok(rows.iter().map(row_to_plan).collect())
    }

    pub async fn find_plan(&self, plan_id: &str) -> Result<Option<Plan>, crate::db::DbError> {
        let row = self
            .db
            .query_one(
                "SELECT id, name, price_cents, interval, features, sort_order \
                 FROM plans WHERE id = ?",
                &[plan_id.into()],
            )
            .await?;
        Ok(row.as_ref().map(row_to_plan))
    }

    /// The account's subscription, or `None` if it somehow has no row (an old
    /// account made before billing existed).
    pub async fn subscription(
        &self,
        user_id: &str,
    ) -> Result<Option<Subscription>, crate::db::DbError> {
        let row = self
            .db
            .query_one(
                "SELECT plan_id, status, started_at, current_period_end, canceled_at \
                 FROM subscriptions WHERE user_id = ?",
                &[user_id.into()],
            )
            .await?;
        Ok(row.map(|row| Subscription {
            plan_id: row
                .as_string("plan_id")
                .unwrap_or_else(|| PLAN_FREE.to_string()),
            status: row
                .as_string("status")
                .unwrap_or_else(|| STATUS_ACTIVE.to_string()),
            started_at: row.as_string("started_at").unwrap_or_default(),
            current_period_end: row.as_string("current_period_end"),
            canceled_at: row.as_string("canceled_at"),
        }))
    }

    /// Switch the account to `plan_id`. Enrolling in `free` is the same call as
    /// downgrading, so there is one code path for every transition.
    pub async fn set_plan(
        &self,
        user_id: &str,
        plan_id: &str,
        now: &str,
        period_end: Option<&str>,
    ) -> Result<(), crate::db::DbError> {
        let exists = self
            .db
            .query_one(
                "SELECT 1 AS found FROM subscriptions WHERE user_id = ?",
                &[user_id.into()],
            )
            .await?
            .is_some();
        let mut writer = self.db.write().await?;
        if exists {
            writer
                .execute(
                    "UPDATE subscriptions SET plan_id = ?, status = ?, started_at = ?, \
                     current_period_end = ?, canceled_at = NULL WHERE user_id = ?",
                    &[
                        plan_id.into(),
                        STATUS_ACTIVE.into(),
                        now.into(),
                        DbParam::from(period_end.map(str::to_string)),
                        user_id.into(),
                    ],
                )
                .await?;
        } else {
            writer
                .execute(
                    "INSERT INTO subscriptions \
                     (user_id, plan_id, status, started_at, current_period_end, canceled_at) \
                     VALUES (?, ?, ?, ?, ?, NULL)",
                    &[
                        user_id.into(),
                        plan_id.into(),
                        STATUS_ACTIVE.into(),
                        now.into(),
                        DbParam::from(period_end.map(str::to_string)),
                    ],
                )
                .await?;
        }
        writer.commit().await?;
        Ok(())
    }

    /// Cancel: the plan stays until the period ends, but it is marked canceled
    /// and the account drops back to the free entitlements.
    pub async fn cancel(&self, user_id: &str, now: &str) -> Result<(), crate::db::DbError> {
        self.db
            .execute(
                "UPDATE subscriptions SET status = ?, canceled_at = ?, plan_id = ? \
                 WHERE user_id = ?",
                &[
                    STATUS_CANCELED.into(),
                    now.into(),
                    PLAN_FREE.into(),
                    user_id.into(),
                ],
            )
            .await?;
        Ok(())
    }

    /// Ensure an account has a subscription row, defaulting to free. Called
    /// after signup and when reading the subscription so a missing row never
    /// leaves the account in a null state.
    pub async fn ensure_free(
        &self,
        user_id: &str,
        now: &str,
    ) -> Result<Subscription, crate::db::DbError> {
        if let Some(existing) = self.subscription(user_id).await? {
            return Ok(existing);
        }
        self.set_plan(user_id, PLAN_FREE, now, None).await?;
        Ok(Subscription {
            plan_id: PLAN_FREE.to_string(),
            status: STATUS_ACTIVE.to_string(),
            started_at: now.to_string(),
            current_period_end: None,
            canceled_at: None,
        })
    }
}

/// Whether a plan is one of the two paid tiers. Anything else is free-tier.
pub fn is_paid(plan_id: &str) -> bool {
    plan_id == PLAN_PRO || plan_id == PLAN_TEAM
}

/// The concrete limits a plan grants. The client reads these so it can gate the
/// features it owns locally (meals, custom meals, exports), and the server uses
/// them for anything it stores itself. A value of `0` means "no limit".
#[derive(Debug, Clone, Copy)]
pub struct Entitlements {
    pub custom_meals: i64,
    pub history_days: i64,
    pub leaderboard: bool,
    pub team: bool,
}

impl Entitlements {
    pub fn for_plan(plan_id: &str) -> Self {
        match plan_id {
            PLAN_TEAM => Entitlements {
                custom_meals: 0,
                history_days: 0,
                leaderboard: true,
                team: true,
            },
            PLAN_PRO => Entitlements {
                custom_meals: 0,
                history_days: 0,
                leaderboard: true,
                team: false,
            },
            // Free: a taste of each feature, capped.
            _ => Entitlements {
                custom_meals: 10,
                history_days: 30,
                leaderboard: false,
                team: false,
            },
        }
    }

    pub fn to_json(&self, plan_id: &str) -> Value {
        json!({
            "planId": plan_id,
            "isPaid": is_paid(plan_id),
            "customMeals": self.custom_meals,
            "historyDays": self.history_days,
            "leaderboard": self.leaderboard,
            "team": self.team,
        })
    }
}

/// Effective plan id for entitlement checks, treating a canceled subscription as
/// free regardless of the stored plan.
pub fn effective_plan(subscription: Option<&Subscription>) -> &str {
    match subscription {
        Some(sub) if sub.is_active() => sub.plan_id.as_str(),
        _ => PLAN_FREE,
    }
}
