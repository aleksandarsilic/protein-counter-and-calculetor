//! Schema definition for both backends.
//!
//! Each backend gets its own copy of the same logical schema, because the DDL
//! differs in ways SQLite does not allow. What is deliberately identical: column
//! names and order, logical types, and the constraints the application relies on.

pub const SQLITE_BASE: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id                TEXT PRIMARY KEY,
    full_name         TEXT NOT NULL,
    email             TEXT NOT NULL UNIQUE,
    password_hash     TEXT,
    is_verified       INTEGER NOT NULL DEFAULT 0,
    age_enc           TEXT,
    weight_kg_enc     TEXT,
    height_cm_enc     TEXT,
    created_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS login_challenges (
    id                TEXT PRIMARY KEY,
    user_id           TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    purpose           TEXT NOT NULL,
    code_hash         TEXT NOT NULL,
    created_at        TEXT NOT NULL,
    expires_at        TEXT NOT NULL,
    consumed_at       TEXT
);

CREATE INDEX IF NOT EXISTS idx_login_challenges_user
    ON login_challenges(user_id, purpose);

CREATE TABLE IF NOT EXISTS sessions (
    id                TEXT PRIMARY KEY,
    user_id           TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash        TEXT NOT NULL UNIQUE,
    created_at        TEXT NOT NULL,
    expires_at        TEXT NOT NULL,
    revoked_at        TEXT,
    user_agent        TEXT,
    ip                TEXT
);

CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);

CREATE TABLE IF NOT EXISTS device_flows (
    id                TEXT PRIMARY KEY,
    user_code         TEXT NOT NULL UNIQUE,
    device_code_hash  TEXT NOT NULL,
    status            TEXT NOT NULL,
    user_id           TEXT REFERENCES users(id) ON DELETE CASCADE,
    created_at        TEXT NOT NULL,
    expires_at        TEXT NOT NULL,
    completed_at      TEXT
);

CREATE TABLE IF NOT EXISTS items (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL,
    description       TEXT NOT NULL,
    created_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS food_cache (
    cache_key         TEXT PRIMARY KEY,
    kind              TEXT NOT NULL,
    payload           TEXT NOT NULL,
    fetched_at        TEXT NOT NULL,
    expires_at        TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_food_cache_expiry ON food_cache(expires_at);

CREATE TABLE IF NOT EXISTS plans (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL,
    price_cents       INTEGER NOT NULL,
    interval          TEXT NOT NULL,
    features          TEXT NOT NULL,
    sort_order        INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS teams (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL,
    owner_id          TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at        TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_teams_owner ON teams(owner_id);

CREATE TABLE IF NOT EXISTS team_members (
    team_id           TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    user_id           TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role              TEXT NOT NULL,
    joined_at         TEXT NOT NULL,
    PRIMARY KEY (team_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_team_members_user ON team_members(user_id);

CREATE TABLE IF NOT EXISTS team_meals (
    id                TEXT PRIMARY KEY,
    team_id           TEXT NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    user_id           TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name              TEXT NOT NULL,
    protein           REAL NOT NULL,
    calories          REAL,
    created_at        TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_team_meals_team ON team_meals(team_id);

CREATE TABLE IF NOT EXISTS subscriptions (
    user_id            TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    plan_id            TEXT NOT NULL REFERENCES plans(id),
    status             TEXT NOT NULL,
    started_at         TEXT NOT NULL,
    current_period_end TEXT,
    canceled_at        TEXT
);
"#;

const TABLE_OPTIONS: &str = " ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci";

pub fn mysql_base() -> String {
    format!(
        r#"
CREATE TABLE IF NOT EXISTS users (
    id                VARCHAR(36)  NOT NULL,
    full_name         VARCHAR(80)  NOT NULL,
    email             VARCHAR(320) NOT NULL,
    password_hash     VARCHAR(255) NULL,
    is_verified       TINYINT(1)   NOT NULL DEFAULT 0,
    age_enc           TEXT         NULL,
    weight_kg_enc     TEXT         NULL,
    height_cm_enc     TEXT         NULL,
    created_at        VARCHAR(32)  NOT NULL,
    device_name       VARCHAR(64)  NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uq_users_email (email)
){opt};

CREATE TABLE IF NOT EXISTS login_challenges (
    id                VARCHAR(36) NOT NULL,
    user_id           VARCHAR(36) NOT NULL,
    purpose           VARCHAR(32) NOT NULL,
    code_hash         VARCHAR(64) NOT NULL,
    created_at        VARCHAR(32) NOT NULL,
    expires_at        VARCHAR(32) NOT NULL,
    consumed_at       VARCHAR(32) NULL,
    PRIMARY KEY (id),
    KEY idx_login_challenges_user (user_id, purpose),
    CONSTRAINT fk_login_challenges_user
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
){opt};

CREATE TABLE IF NOT EXISTS sessions (
    id                VARCHAR(36)  NOT NULL,
    user_id           VARCHAR(36)  NOT NULL,
    token_hash        VARCHAR(64)  NOT NULL,
    created_at        VARCHAR(32)  NOT NULL,
    expires_at        VARCHAR(32)  NOT NULL,
    revoked_at        VARCHAR(32)  NULL,
    user_agent        VARCHAR(255) NULL,
    ip                VARCHAR(64)  NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uq_sessions_token_hash (token_hash),
    KEY idx_sessions_user (user_id),
    CONSTRAINT fk_sessions_user
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
){opt};

CREATE TABLE IF NOT EXISTS device_flows (
    id                VARCHAR(36) NOT NULL,
    user_code         VARCHAR(16) NOT NULL,
    device_code_hash  VARCHAR(64) NOT NULL,
    status            VARCHAR(16) NOT NULL,
    user_id           VARCHAR(36) NULL,
    created_at        VARCHAR(32) NOT NULL,
    expires_at        VARCHAR(32) NOT NULL,
    completed_at      VARCHAR(32) NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uq_device_flows_device_code_hash (device_code_hash),
    UNIQUE KEY uq_device_flows_user_code (user_code),
    CONSTRAINT fk_device_flows_user
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
){opt};

CREATE TABLE IF NOT EXISTS items (
    id                VARCHAR(36)  NOT NULL,
    name              VARCHAR(80)  NOT NULL,
    description       VARCHAR(500) NOT NULL,
    created_at        VARCHAR(32)  NOT NULL,
    PRIMARY KEY (id)
){opt};

CREATE TABLE IF NOT EXISTS food_cache (
    cache_key         VARCHAR(191) NOT NULL,
    kind              VARCHAR(16)  NOT NULL,
    payload           MEDIUMTEXT   NOT NULL,
    fetched_at        VARCHAR(32)  NOT NULL,
    expires_at        VARCHAR(32)  NOT NULL,
    PRIMARY KEY (cache_key),
    KEY idx_food_cache_expiry (expires_at)
){opt};

CREATE TABLE IF NOT EXISTS plans (
    id                VARCHAR(32) NOT NULL,
    name              VARCHAR(40) NOT NULL,
    price_cents       INT         NOT NULL,
    interval          VARCHAR(16) NOT NULL,
    features          TEXT        NOT NULL,
    sort_order        INT         NOT NULL,
    PRIMARY KEY (id)
){opt};

CREATE TABLE IF NOT EXISTS teams (
    id                VARCHAR(36) NOT NULL,
    name              VARCHAR(80) NOT NULL,
    owner_id          VARCHAR(36) NOT NULL,
    created_at        VARCHAR(32) NOT NULL,
    PRIMARY KEY (id),
    KEY idx_teams_owner (owner_id),
    CONSTRAINT fk_teams_owner
        FOREIGN KEY (owner_id) REFERENCES users(id) ON DELETE CASCADE
){opt};

CREATE TABLE IF NOT EXISTS team_members (
    team_id           VARCHAR(36) NOT NULL,
    user_id           VARCHAR(36) NOT NULL,
    role              VARCHAR(16) NOT NULL,
    joined_at         VARCHAR(32) NOT NULL,
    PRIMARY KEY (team_id, user_id),
    KEY idx_team_members_user (user_id),
    CONSTRAINT fk_team_members_team
        FOREIGN KEY (team_id) REFERENCES teams(id) ON DELETE CASCADE,
    CONSTRAINT fk_team_members_user
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
){opt};

CREATE TABLE IF NOT EXISTS team_meals (
    id                VARCHAR(36) NOT NULL,
    team_id           VARCHAR(36) NOT NULL,
    user_id           VARCHAR(36) NOT NULL,
    name              VARCHAR(120) NOT NULL,
    protein           DOUBLE NOT NULL,
    calories          DOUBLE NULL,
    created_at        VARCHAR(32) NOT NULL,
    PRIMARY KEY (id),
    KEY idx_team_meals_team (team_id),
    CONSTRAINT fk_team_meals_team
        FOREIGN KEY (team_id) REFERENCES teams(id) ON DELETE CASCADE,
    CONSTRAINT fk_team_meals_user
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
){opt};

CREATE TABLE IF NOT EXISTS subscriptions (
    user_id            VARCHAR(36) NOT NULL,
    plan_id            VARCHAR(32) NOT NULL,
    status             VARCHAR(16) NOT NULL,
    started_at         VARCHAR(32) NOT NULL,
    current_period_end VARCHAR(32) NULL,
    canceled_at        VARCHAR(32) NULL,
    PRIMARY KEY (user_id),
    CONSTRAINT fk_subscriptions_user
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
    CONSTRAINT fk_subscriptions_plan
        FOREIGN KEY (plan_id) REFERENCES plans(id)
){opt};
"#,
        opt = TABLE_OPTIONS
    )
}

pub const SQLITE_MIGRATIONS_TABLE: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    name        TEXT PRIMARY KEY,
    applied_at  TEXT NOT NULL
)
"#;

pub fn mysql_migrations_table() -> String {
    format!(
        r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    name        VARCHAR(64) NOT NULL,
    applied_at  VARCHAR(32) NOT NULL,
    PRIMARY KEY (name)
){opt}
"#,
        opt = TABLE_OPTIONS
    )
}

/// The tables a working deployment must have.
pub const EXPECTED_TABLES: &[&str] = &[
    "device_flows",
    "food_cache",
    "items",
    "login_challenges",
    "plans",
    "sessions",
    "subscriptions",
    "team_meals",
    "team_members",
    "teams",
    "users",
];

pub const MIGRATION_0001_BASE: &str = "0001_base";
pub const MIGRATION_0002_USERS_DEVICE_NAME: &str = "0002_users_device_name";
pub const MIGRATION_0003_PLANS: &str = "0003_plans";

/// Plan catalogue rows, identical on both backends. Prices are in cents so no
/// floating point ever touches money. `features` is a `|`-separated list, which
/// keeps the schema free of a join table for a handful of fixed bullets.
pub const PLAN_SEED: &[(&str, &str, i64, &str, &str, i64)] = &[
    (
        "free",
        "Free",
        0,
        "month",
        "Track meals and protein|Barcode scanner|Photo and food recognition|Weekly progress",
        0,
    ),
    (
        "pro",
        "Pro",
        499,
        "month",
        "Everything in Free|Unlimited custom meals|Per-dollar leaderboard|Full history and export|Priority support",
        1,
    ),
    (
        "team",
        "Team",
        999,
        "month",
        "Everything in Pro|Shared team meals|Team leaderboard|Up to 10 members|Central billing",
        2,
    ),
];

pub const PLAN_FREE: &str = "free";
pub const PLAN_PRO: &str = "pro";
pub const PLAN_TEAM: &str = "team";

/// Split a script into individual statements, dropping blank fragments.
pub fn split_statements(script: &str) -> Vec<String> {
    script
        .split(';')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}
