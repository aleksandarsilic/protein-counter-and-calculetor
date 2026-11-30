//! In-process abuse protection: per-IP rate limits and per-account lockout.
//!
//! State lives in memory for the lifetime of the process. That is intentional:
//! it keeps the deployment stateless (no
//! shared cache to run or pay for) and nothing attacker-controlled is ever
//! written to the database.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A sliding-window budget: `limit` requests per `window_seconds`.
///
/// `name` namespaces the counter. Two rules must not share a bucket: a signup
/// must not spend the budget for asking for a sign-in code, or a handful of
/// unrelated actions would lock a legitimate user out of the app.
#[derive(Debug, Clone, Copy)]
pub struct LimitRule {
    pub name: &'static str,
    pub limit: i64,
    pub window_seconds: i64,
    pub message: &'static str,
    /// Requests that succeeded should not count against a credential-guessing
    /// budget (a correct password is not an attack).
    pub skip_successful: bool,
}

impl fmt::Display for LimitRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}/{}s", self.name, self.limit, self.window_seconds)
    }
}

/// Sliding-window counters keyed by `(rule, caller)`.
pub struct RateLimiter {
    enabled: bool,
    hits: Mutex<HashMap<(String, String), VecDeque<Instant>>>,
}

/// `(allowed, remaining, retry_after_seconds)`.
pub type LimitVerdict = (bool, i64, i64);

impl RateLimiter {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            hits: Mutex::new(HashMap::new()),
        }
    }

    fn prune<'a>(
        &self,
        bucket: &'a mut VecDeque<Instant>,
        now: Instant,
        window: i64,
    ) -> &'a mut VecDeque<Instant> {
        let cutoff = now - Duration::from_secs(window.max(0) as u64);
        while let Some(front) = bucket.front() {
            if *front <= cutoff {
                bucket.pop_front();
            } else {
                break;
            }
        }
        bucket
    }

    pub fn check(&self, key: &str, rule: &LimitRule) -> LimitVerdict {
        if !self.enabled {
            return (true, rule.limit, 0);
        }

        let now = Instant::now();
        let slot = (rule.name.to_string(), key.to_string());
        let mut hits = self.hits.lock().unwrap();
        if hits.len() > MAX_TRACKED_BUCKETS {
            let stale = Duration::from_secs(3600);
            hits.retain(|_, bucket| {
                bucket
                    .back()
                    .map(|seen| now.saturating_duration_since(*seen) < stale)
                    .unwrap_or(false)
            });
            if hits.len() > MAX_TRACKED_BUCKETS {
                hits.clear();
            }
        }
        let bucket = self.prune(hits.entry(slot).or_default(), now, rule.window_seconds);
        if bucket.len() as i64 >= rule.limit {
            let unlock = bucket.front().copied().unwrap_or(now)
                + Duration::from_secs(rule.window_seconds.max(0) as u64);
            let retry_after = unlock.saturating_duration_since(now).as_secs() as i64;
            return (false, 0, retry_after.max(1));
        }
        bucket.push_back(now);
        (true, (rule.limit - bucket.len() as i64).max(0), 0)
    }

    /// Give back one slot, for requests that later succeeded.
    pub fn refund(&self, key: &str, rule: &LimitRule) {
        if !self.enabled {
            return;
        }
        let now = Instant::now();
        let slot = (rule.name.to_string(), key.to_string());
        let mut hits = self.hits.lock().unwrap();
        if let Some(bucket) = hits.get_mut(&slot) {
            self.prune(bucket, now, rule.window_seconds);
            bucket.pop_back();
        }
    }

    pub fn reset(&self, key: &str, rule: Option<&LimitRule>) {
        let mut hits = self.hits.lock().unwrap();
        match rule {
            None => {
                hits.retain(|slot, _| slot.1 != key);
            }
            Some(rule) => {
                hits.remove(&(rule.name.to_string(), key.to_string()));
            }
        }
    }

    pub fn clear(&self) {
        self.hits.lock().unwrap().clear();
    }
}

// Endpoint budgets. Cheap protection against abuse and accidental overload;
// raise them once real traffic numbers are known.
pub const GLOBAL_LIMIT: LimitRule = LimitRule {
    name: "global",
    limit: 300,
    window_seconds: 60,
    message: "Too many requests. Try again shortly.",
    skip_successful: false,
};
pub const LOGIN_LIMIT: LimitRule = LimitRule {
    name: "login",
    limit: 6,
    window_seconds: 60,
    message: "Too many login attempts. Try again in a minute.",
    skip_successful: true,
};
pub const SIGNUP_LIMIT: LimitRule = LimitRule {
    name: "signup",
    limit: 10,
    window_seconds: 600,
    message: "Too many signup attempts. Try again later.",
    skip_successful: false,
};
pub const VERIFY_LIMIT: LimitRule = LimitRule {
    name: "verify-code",
    limit: 20,
    window_seconds: 900,
    message: "Too many verification attempts. Try again in a few minutes.",
    skip_successful: false,
};
pub const RESEND_LIMIT: LimitRule = LimitRule {
    name: "resend-code",
    limit: 5,
    window_seconds: 600,
    message: "Too many code requests. Try again later.",
    skip_successful: false,
};
pub const CHECK_EMAIL_LIMIT: LimitRule = LimitRule {
    name: "check-email",
    limit: 30,
    window_seconds: 60,
    message: "Too many requests. Try again shortly.",
    skip_successful: false,
};
pub const MAGIC_LINK_LIMIT: LimitRule = LimitRule {
    name: "request-code",
    limit: 5,
    window_seconds: 600,
    message: "Too many sign-in codes requested. Try again later.",
    skip_successful: false,
};
pub const DEVICE_START_LIMIT: LimitRule = LimitRule {
    name: "device-start",
    limit: 10,
    window_seconds: 600,
    message: "Too many device sign-ins requested. Try again later.",
    skip_successful: false,
};
pub const DEVICE_POLL_LIMIT: LimitRule = LimitRule {
    name: "device-poll",
    limit: 120,
    window_seconds: 60,
    message: "Too many polls. Try again shortly.",
    skip_successful: false,
};
pub const ITEMS_LIMIT: LimitRule = LimitRule {
    name: "items",
    limit: 120,
    window_seconds: 60,
    message: "Too many requests. Try again shortly.",
    skip_successful: false,
};
pub const FOOD_LIMIT: LimitRule = LimitRule {
    name: "food",
    limit: 60,
    window_seconds: 60,
    message: "Too many lookups. Try again shortly.",
    skip_successful: false,
};
pub const DEVICE_APPROVE_LIMIT: LimitRule = LimitRule {
    name: "device-approve",
    limit: 30,
    window_seconds: 60,
    message: "Too many device approvals. Try again shortly.",
    skip_successful: false,
};
pub const TEAM_LIMIT: LimitRule = LimitRule {
    name: "team",
    limit: 30,
    window_seconds: 60,
    message: "Too many team requests. Try again shortly.",
    skip_successful: false,
};

/// Hard ceiling on tracked callers, so a flood of unique addresses cannot grow
/// the in-memory limiters without bound.
const MAX_TRACKED_BUCKETS: usize = 100_000;

pub const MAX_FAILED_LOGINS: u32 = 5;
pub const LOGIN_WINDOW_SECONDS: u64 = 15 * 60;
pub const LOCK_SECONDS: u64 = 15 * 60;

#[derive(Debug, Clone)]
struct AccountState {
    fails: u32,
    first_fail_at: Instant,
    locked_until: Option<Instant>,
}

/// Per-account lockout, layered on top of the per-IP limiter.
///
/// Rate limiting throttles an address; this throttles an account, so an
/// attacker rotating IP addresses still cannot hammer one login.
pub struct AccountLockout {
    state: Mutex<HashMap<String, AccountState>>,
}

impl Default for AccountLockout {
    fn default() -> Self {
        Self::new()
    }
}

impl AccountLockout {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(HashMap::new()),
        }
    }

    fn key(email: &str) -> String {
        email.trim().to_lowercase()
    }

    pub fn remaining_seconds(&self, email: &str) -> Option<i64> {
        let now = Instant::now();
        let state = self.state.lock().unwrap();
        let entry = state.get(&Self::key(email))?;
        let locked_until = entry.locked_until?;
        if locked_until <= now {
            return None;
        }
        Some((locked_until - now).as_secs().max(1) as i64)
    }

    /// Record a failed attempt. Returns `(locked, remaining_seconds)`.
    pub fn record_failure(&self, email: &str) -> (bool, i64) {
        let key = Self::key(email);
        let now = Instant::now();
        let mut state = self.state.lock().unwrap();
        if state.len() > MAX_TRACKED_BUCKETS {
            let stale = Duration::from_secs(LOGIN_WINDOW_SECONDS.max(LOCK_SECONDS) + 60);
            state.retain(|_, entry| {
                let last = entry.locked_until.unwrap_or(entry.first_fail_at);
                now.saturating_duration_since(last) < stale
            });
            if state.len() > MAX_TRACKED_BUCKETS {
                state.clear();
            }
        }
        let entry = state.entry(key).or_insert_with(|| AccountState {
            fails: 0,
            first_fail_at: now,
            locked_until: None,
        });

        // An active lock keeps running rather than restarting the counter.
        if let Some(locked_until) = entry.locked_until {
            if locked_until > now {
                return (true, (locked_until - now).as_secs().max(1) as i64);
            }
        }

        // Sliding window: a burst of old failures stops counting.
        if now.duration_since(entry.first_fail_at) > Duration::from_secs(LOGIN_WINDOW_SECONDS) {
            entry.fails = 0;
            entry.first_fail_at = now;
        }

        entry.fails += 1;
        if entry.fails >= MAX_FAILED_LOGINS {
            entry.locked_until = Some(now + Duration::from_secs(LOCK_SECONDS));
            entry.fails = 0;
        }

        if let Some(locked_until) = entry.locked_until {
            if locked_until > now {
                return (true, (locked_until - now).as_secs().max(1) as i64);
            }
        }
        (false, 0)
    }

    pub fn clear(&self, email: &str) {
        self.state.lock().unwrap().remove(&Self::key(email));
    }

    pub fn reset_all(&self) {
        self.state.lock().unwrap().clear();
    }
}
