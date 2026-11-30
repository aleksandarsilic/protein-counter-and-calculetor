//! The database interface every repository programs against.
//!
//! One dialect is spoken everywhere above this module: `?` placeholders, plain
//! `INSERT`/`UPDATE`/`DELETE`, and rows read as mappings. SQLite is what tests
//! and local development run on; MySQL is what production runs on. Both drivers
//! use `?` natively, so no placeholder rewrite is needed here. Reads inside a
//! write transaction append `FOR UPDATE` on MySQL.

pub mod dsn;
pub mod schema;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::Once;

use serde::Serialize;
use serde_json::{Map, Number, Value};
use sqlx::any::{install_default_drivers, AnyArguments, AnyPoolOptions, AnyRow};
use sqlx::{Any, Column, Executor, Pool, Row as SqlxRow, TypeInfo};

pub use dsn::{parse_mysql_url, ConfigError, MySqlTarget};

type AnyPool = Pool<Any>;

#[derive(Debug)]
pub enum DbError {
    Sqlx(sqlx::Error),
    Config(String),
    Backend(String),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Sqlx(e) => write!(f, "{e}"),
            DbError::Config(m) => write!(f, "{m}"),
            DbError::Backend(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<sqlx::Error> for DbError {
    fn from(value: sqlx::Error) -> Self {
        DbError::Sqlx(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Sqlite,
    Mysql,
}

impl Dialect {
    pub fn as_str(self) -> &'static str {
        match self {
            Dialect::Sqlite => "sqlite",
            Dialect::Mysql => "mysql",
        }
    }
}

#[derive(Debug, Clone)]
pub enum DbValue {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

impl DbValue {
    fn to_json(&self) -> Value {
        match self {
            DbValue::Null => Value::Null,
            DbValue::Int(i) => Value::Number(Number::from(*i)),
            DbValue::Real(r) => Number::from_f64(*r)
                .map(Value::Number)
                .unwrap_or(Value::Null),
            DbValue::Text(t) => Value::String(t.clone()),
        }
    }
}

/// A result row, keyed by column name.
#[derive(Debug, Clone, Default)]
pub struct Row(HashMap<String, DbValue>);

impl Row {
    pub fn get(&self, key: &str) -> Option<&DbValue> {
        self.0.get(key)
    }

    pub fn is_null(&self, key: &str) -> bool {
        matches!(self.0.get(key), None | Some(DbValue::Null))
    }

    /// `str(row["col"])` semantics: stringify whatever is stored.
    pub fn as_string(&self, key: &str) -> Option<String> {
        match self.0.get(key)? {
            DbValue::Null => None,
            DbValue::Int(i) => Some(i.to_string()),
            DbValue::Real(r) => Some(r.to_string()),
            DbValue::Text(t) => Some(t.clone()),
        }
    }

    pub fn as_i64(&self, key: &str) -> Option<i64> {
        match self.0.get(key)? {
            DbValue::Int(i) => Some(*i),
            DbValue::Real(r) => Some(*r as i64),
            DbValue::Text(t) => t.parse().ok(),
            DbValue::Null => None,
        }
    }

    pub fn as_f64(&self, key: &str) -> Option<f64> {
        match self.0.get(key)? {
            DbValue::Int(i) => Some(*i as f64),
            DbValue::Real(r) => Some(*r),
            DbValue::Text(t) => t.parse().ok(),
            DbValue::Null => None,
        }
    }

    pub fn as_bool(&self, key: &str) -> Option<bool> {
        match self.0.get(key)? {
            DbValue::Int(i) => Some(*i != 0),
            DbValue::Real(r) => Some(*r != 0.0),
            DbValue::Text(t) => Some(matches!(t.to_ascii_lowercase().as_str(), "1" | "true")),
            DbValue::Null => None,
        }
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        for (key, value) in &self.0 {
            map.insert(key.clone(), value.to_json());
        }
        Value::Object(map)
    }
}

impl Serialize for Row {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_json().serialize(serializer)
    }
}

#[derive(Debug, Clone)]
pub enum DbParam {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

impl From<&str> for DbParam {
    fn from(value: &str) -> Self {
        DbParam::Text(value.to_string())
    }
}

impl From<String> for DbParam {
    fn from(value: String) -> Self {
        DbParam::Text(value)
    }
}

impl From<&String> for DbParam {
    fn from(value: &String) -> Self {
        DbParam::Text(value.clone())
    }
}

impl From<i64> for DbParam {
    fn from(value: i64) -> Self {
        DbParam::Int(value)
    }
}

impl From<i32> for DbParam {
    fn from(value: i32) -> Self {
        DbParam::Int(value as i64)
    }
}

impl From<f64> for DbParam {
    fn from(value: f64) -> Self {
        DbParam::Real(value)
    }
}

impl From<bool> for DbParam {
    fn from(value: bool) -> Self {
        DbParam::Int(if value { 1 } else { 0 })
    }
}

impl From<Option<String>> for DbParam {
    fn from(value: Option<String>) -> Self {
        match value {
            Some(v) => DbParam::Text(v),
            None => DbParam::Null,
        }
    }
}

/// Build a `Vec<DbParam>` from any mix of bindable values.
#[macro_export]
macro_rules! params {
    ($($p:expr),* $(,)?) => {
        vec![$($crate::db::DbParam::from($p)),*]
    };
}

type AnyQuery<'q> = sqlx::query::Query<'q, Any, AnyArguments<'q>>;

fn bind_one<'q>(query: AnyQuery<'q>, param: &DbParam) -> AnyQuery<'q> {
    match param {
        DbParam::Null => query.bind(Option::<String>::None),
        DbParam::Int(i) => query.bind(*i),
        DbParam::Real(r) => query.bind(*r),
        DbParam::Text(t) => query.bind(t.clone()),
    }
}

fn bind_all<'q>(sql: &'q str, params: &[DbParam]) -> AnyQuery<'q> {
    let mut query = sqlx::query(sql);
    for param in params {
        query = bind_one(query, param);
    }
    query
}

fn decode_int(row: &AnyRow, index: usize) -> Option<i64> {
    if let Ok(Some(v)) = row.try_get::<Option<i64>, _>(index) {
        return Some(v);
    }
    if let Ok(Some(v)) = row.try_get::<Option<i32>, _>(index) {
        return Some(v as i64);
    }
    if let Ok(Some(v)) = row.try_get::<Option<i16>, _>(index) {
        return Some(v as i64);
    }
    None
}

fn decode_real(row: &AnyRow, index: usize) -> Option<f64> {
    if let Ok(Some(v)) = row.try_get::<Option<f64>, _>(index) {
        return Some(v);
    }
    decode_int(row, index).map(|v| v as f64)
}

fn decode_value(row: &AnyRow, index: usize) -> DbValue {
    let type_name = row.column(index).type_info().name().to_ascii_uppercase();
    if type_name.contains("INT") {
        decode_int(row, index)
            .map(DbValue::Int)
            .unwrap_or(DbValue::Null)
    } else if type_name.contains("REAL")
        || type_name.contains("FLOA")
        || type_name.contains("DOUB")
        || type_name.contains("NUMERIC")
        || type_name.contains("DECIMAL")
    {
        decode_real(row, index)
            .map(DbValue::Real)
            .unwrap_or_else(|| {
                decode_int(row, index)
                    .map(DbValue::Int)
                    .unwrap_or(DbValue::Null)
            })
    } else if let Ok(Some(v)) = row.try_get::<Option<String>, _>(index) {
        DbValue::Text(v)
    } else if type_name.contains("BLOB") {
        DbValue::Null
    } else {
        decode_real(row, index)
            .map(DbValue::Real)
            .or_else(|| decode_int(row, index).map(DbValue::Int))
            .unwrap_or(DbValue::Null)
    }
}

fn row_from_any(row: &AnyRow) -> Row {
    let mut map = HashMap::new();
    for (index, column) in row.columns().iter().enumerate() {
        map.insert(column.name().to_string(), decode_value(row, index));
    }
    Row(map)
}

/// An open write transaction.
///
/// If the `Writer` is dropped without [`Writer::commit`], sqlx rolls the
/// transaction back, which keeps a read-modify-write from leaking a partial
/// write on an error path.
pub struct Writer {
    tx: sqlx::Transaction<'static, Any>,
    dialect: Dialect,
}

impl Writer {
    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    pub async fn execute(&mut self, sql: &str, params: &[DbParam]) -> Result<u64, DbError> {
        let result = bind_all(sql, params).execute(&mut *self.tx).await?;
        Ok(result.rows_affected())
    }

    pub async fn select(&mut self, sql: &str, params: &[DbParam]) -> Result<Vec<Row>, DbError> {
        let rows = bind_all(sql, params).fetch_all(&mut *self.tx).await?;
        Ok(rows.iter().map(row_from_any).collect())
    }

    /// Read rows inside the transaction, locking them against writers.
    ///
    /// MySQL appends `SELECT ... FOR UPDATE`; SQLite is already exclusive
    /// because the enclosing transaction holds the database's single write lock.
    pub async fn select_for_update(
        &mut self,
        sql: &str,
        params: &[DbParam],
    ) -> Result<Vec<Row>, DbError> {
        if self.dialect == Dialect::Mysql {
            let locked = lock_for_update(sql);
            self.select(&locked, params).await
        } else {
            self.select(sql, params).await
        }
    }

    pub async fn select_one(
        &mut self,
        sql: &str,
        params: &[DbParam],
    ) -> Result<Option<Row>, DbError> {
        Ok(self.select(sql, params).await?.into_iter().next())
    }

    pub async fn select_one_for_update(
        &mut self,
        sql: &str,
        params: &[DbParam],
    ) -> Result<Option<Row>, DbError> {
        Ok(self
            .select_for_update(sql, params)
            .await?
            .into_iter()
            .next())
    }

    pub async fn commit(self) -> Result<(), DbError> {
        self.tx.commit().await?;
        Ok(())
    }

    pub async fn rollback(self) -> Result<(), DbError> {
        self.tx.rollback().await?;
        Ok(())
    }
}

/// Append a row-locking clause to a `SELECT`.
///
/// Placed at the end rather than before `ORDER BY`/`LIMIT` because that is the
/// only position every supported MySQL version accepts.
pub fn lock_for_update(sql: &str) -> String {
    let statement = sql.trim().trim_end_matches(';').trim_end();
    if statement.to_ascii_uppercase().ends_with("FOR UPDATE") {
        return statement.to_string();
    }
    format!("{statement} FOR UPDATE")
}

#[derive(Clone)]
pub struct Database {
    pool: AnyPool,
    dialect: Dialect,
    summary: String,
}

impl Database {
    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    pub fn is_sqlite(&self) -> bool {
        self.dialect == Dialect::Sqlite
    }

    pub fn is_mysql(&self) -> bool {
        self.dialect == Dialect::Mysql
    }

    pub fn pool(&self) -> &AnyPool {
        &self.pool
    }

    pub fn summary(&self) -> &str {
        &self.summary
    }

    pub async fn query(&self, sql: &str, params: &[DbParam]) -> Result<Vec<Row>, DbError> {
        let rows = bind_all(sql, params).fetch_all(&self.pool).await?;
        Ok(rows.iter().map(row_from_any).collect())
    }

    pub async fn query_one(&self, sql: &str, params: &[DbParam]) -> Result<Option<Row>, DbError> {
        Ok(self.query(sql, params).await?.into_iter().next())
    }

    pub async fn execute(&self, sql: &str, params: &[DbParam]) -> Result<u64, DbError> {
        let mut writer = self.write().await?;
        let affected = writer.execute(sql, params).await?;
        writer.commit().await?;
        Ok(affected)
    }

    pub async fn execute_many(&self, sql: &str, rows: &[Vec<DbParam>]) -> Result<u64, DbError> {
        if rows.is_empty() {
            return Ok(0);
        }
        let mut writer = self.write().await?;
        let mut total = 0u64;
        for params in rows {
            total += writer.execute(sql, params).await?;
        }
        writer.commit().await?;
        Ok(total)
    }

    pub async fn write(&self) -> Result<Writer, DbError> {
        let tx = self.pool.begin().await?;
        Ok(Writer {
            tx,
            dialect: self.dialect,
        })
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

fn ensure_drivers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        install_default_drivers();
    });
}

fn percent(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn mysql_url(target: &MySqlTarget, with_database: bool) -> String {
    let mut url = format!(
        "mysql://{}:{}@{}:{}",
        percent(&target.user),
        percent(&target.password),
        target.host,
        target.port
    );
    if with_database {
        url.push('/');
        url.push_str(&percent(&target.database));
    }
    let mut first_query = true;
    if let Some(socket) = &target.unix_socket {
        url.push_str(if first_query { "?" } else { "&" });
        first_query = false;
        url.push_str("socket=");
        url.push_str(&percent(socket));
    }
    let _ = first_query;
    url
}

/// Create the target MySQL database if it is absent, retrying while the server
/// finishes starting up.
async fn ensure_database(target: &MySqlTarget, retries: u32, delay: f64) -> Result<(), DbError> {
    use sqlx::Connection;

    let admin_url = mysql_url(target, false);
    let attempts = retries.max(1);
    let mut last_error: Option<String> = None;
    for attempt in 1..=attempts {
        match sqlx::MySqlConnection::connect(&admin_url).await {
            Ok(mut conn) => {
                let statement = format!(
                    "CREATE DATABASE IF NOT EXISTS `{}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci",
                    target.database.replace('`', "``")
                );
                conn.execute(statement.as_str()).await?;
                let _ = conn.close().await;
                return Ok(());
            }
            Err(exc) => {
                last_error = Some(exc.to_string());
                if attempt < attempts {
                    tokio::time::sleep(std::time::Duration::from_secs_f64(delay)).await;
                }
            }
        }
    }
    Err(DbError::Backend(format!(
        "Could not reach MySQL at {} after {attempts} attempts: {}",
        target.safe_summary(),
        last_error.unwrap_or_default()
    )))
}

/// Open the configured backend and bring its schema up to date.
pub async fn open_database(
    settings: &crate::config::Settings,
    applied_at: &str,
) -> Result<Database, DbError> {
    ensure_drivers();

    let db = if let Some(url) = &settings.database_url {
        let target = parse_mysql_url(url).map_err(|e| DbError::Config(e.0))?;
        ensure_database(
            &target,
            settings.database_connect_retries,
            settings.database_connect_retry_delay,
        )
        .await?;
        let pool = AnyPoolOptions::new()
            .max_connections(settings.database_pool_size)
            .connect(&mysql_url(&target, true))
            .await?;
        Database {
            pool,
            dialect: Dialect::Mysql,
            summary: target.safe_summary(),
        }
    } else {
        let path = settings.database_path.clone();
        let is_memory = path == ":memory:";
        if !is_memory {
            if let Some(parent) = Path::new(&path).parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        DbError::Backend(format!("could not create database directory: {e}"))
                    })?;
                }
            }
        }
        let url = if is_memory {
            "sqlite::memory:".to_string()
        } else {
            let absolute =
                std::path::absolute(&path).unwrap_or_else(|_| Path::new(&path).to_path_buf());
            let slashed = absolute.to_string_lossy().replace('\\', "/");
            format!("sqlite:{slashed}?mode=rwc")
        };

        let max_connections = if is_memory {
            1
        } else {
            settings.database_pool_size.max(1)
        };
        let pragmas: Vec<&str> = if is_memory {
            vec!["PRAGMA foreign_keys = ON", "PRAGMA busy_timeout = 15000"]
        } else {
            vec![
                "PRAGMA foreign_keys = ON",
                "PRAGMA busy_timeout = 15000",
                "PRAGMA journal_mode = WAL",
                "PRAGMA synchronous = NORMAL",
            ]
        };
        let pool = AnyPoolOptions::new()
            .max_connections(max_connections)
            .after_connect(move |conn, _meta| {
                let pragmas = pragmas.clone();
                Box::pin(async move {
                    for statement in pragmas {
                        sqlx::query(statement).fetch_all(&mut *conn).await?;
                    }
                    Ok(())
                })
            })
            .connect(&url)
            .await?;
        Database {
            pool,
            dialect: Dialect::Sqlite,
            summary: format!("sqlite:{path}"),
        }
    };

    migrate(&db, applied_at).await?;
    Ok(db)
}

/// A log-safe one-liner identifying where storage lives.
pub fn describe_target(db: &Database) -> String {
    db.summary().to_string()
}

/// Bring the schema up to date. Returns the names of the steps it applied.
pub async fn migrate(db: &Database, applied_at: &str) -> Result<Vec<String>, DbError> {
    let mut applied: Vec<String> = Vec::new();
    let mut writer = db.write().await?;

    let bootstrap = match db.dialect() {
        Dialect::Sqlite => schema::SQLITE_MIGRATIONS_TABLE.to_string(),
        Dialect::Mysql => schema::mysql_migrations_table(),
    };
    for statement in schema::split_statements(&bootstrap) {
        writer.execute(&statement, &[]).await?;
    }

    let already: std::collections::HashSet<String> = writer
        .select("SELECT name FROM schema_migrations", &[])
        .await?
        .iter()
        .filter_map(|row| row.as_string("name"))
        .collect();

    let steps = [
        schema::MIGRATION_0001_BASE,
        schema::MIGRATION_0002_USERS_DEVICE_NAME,
        schema::MIGRATION_0003_PLANS,
    ];
    for name in steps {
        if already.contains(name) {
            continue;
        }
        let statements = match name {
            schema::MIGRATION_0001_BASE => match db.dialect() {
                Dialect::Sqlite => schema::split_statements(schema::SQLITE_BASE),
                Dialect::Mysql => schema::split_statements(&schema::mysql_base()),
            },
            schema::MIGRATION_0003_PLANS => {
                // Databases created before the plans feature recorded 0001 but
                // never got the tables this step seeds, so ensure the full base
                // schema exists before touching `plans`. Every statement is
                // `CREATE ... IF NOT EXISTS`, so this is a no-op on a current
                // database.
                let base = match db.dialect() {
                    Dialect::Sqlite => schema::split_statements(schema::SQLITE_BASE),
                    Dialect::Mysql => schema::split_statements(&schema::mysql_base()),
                };
                for statement in base {
                    if !statement.trim().is_empty() {
                        writer.execute(&statement, &[]).await?;
                    }
                }
                // The plan rows are reference data, so they are upserted rather
                // than only inserted: a re-run refreshes names, prices, and
                // wording without disturbing anyone's subscription.
                for (id, name, price, interval, features, sort) in schema::PLAN_SEED {
                    let sql = if db.is_sqlite() {
                        "INSERT INTO plans (id, name, price_cents, interval, features, sort_order) \
                         VALUES (?, ?, ?, ?, ?, ?) \
                         ON CONFLICT(id) DO UPDATE SET name = excluded.name, \
                         price_cents = excluded.price_cents, interval = excluded.interval, \
                         features = excluded.features, sort_order = excluded.sort_order"
                    } else {
                        "INSERT INTO plans (id, name, price_cents, interval, features, sort_order) \
                         VALUES (?, ?, ?, ?, ?, ?) \
                         ON DUPLICATE KEY UPDATE name = VALUES(name), \
                         price_cents = VALUES(price_cents), interval = VALUES(interval), \
                         features = VALUES(features), sort_order = VALUES(sort_order)"
                    };
                    writer
                        .execute(
                            sql,
                            &[
                                (*id).into(),
                                (*name).into(),
                                DbParam::Int(*price),
                                (*interval).into(),
                                (*features).into(),
                                DbParam::Int(*sort),
                            ],
                        )
                        .await?;
                }
                // Every account starts on the free plan.
                writer
                    .execute(
                        "INSERT INTO subscriptions \
                         (user_id, plan_id, status, started_at, current_period_end, canceled_at) \
                         SELECT id, ?, 'active', created_at, NULL, NULL FROM users \
                         WHERE id NOT IN (SELECT user_id FROM subscriptions)",
                        &[schema::PLAN_FREE.into()],
                    )
                    .await?;
                Vec::new()
            }
            schema::MIGRATION_0002_USERS_DEVICE_NAME => {
                if db.dialect() == Dialect::Sqlite {
                    let existing: std::collections::HashSet<String> = writer
                        .select("PRAGMA table_info(users)", &[])
                        .await?
                        .iter()
                        .filter_map(|row| row.as_string("name"))
                        .collect();
                    if existing.contains("device_name") {
                        Vec::new()
                    } else {
                        vec!["ALTER TABLE users ADD COLUMN device_name TEXT".to_string()]
                    }
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        };
        for statement in statements {
            if !statement.trim().is_empty() {
                writer.execute(&statement, &[]).await?;
            }
        }
        writer
            .execute(
                "INSERT INTO schema_migrations (name, applied_at) VALUES (?, ?)",
                &[name.into(), applied_at.into()],
            )
            .await?;
        applied.push(name.to_string());
    }

    writer.commit().await?;
    verify(db).await?;
    Ok(applied)
}

/// Confirm the tables the application needs are actually there.
pub async fn verify(db: &Database) -> Result<(), DbError> {
    let sql = if db.is_sqlite() {
        "SELECT name FROM sqlite_master WHERE type = 'table'"
    } else {
        "SELECT table_name AS name FROM information_schema.tables WHERE table_schema = DATABASE()"
    };
    let rows = db.query(sql, &[]).await.map_err(|exc| {
        DbError::Backend(format!(
            "Could not read the {} schema: {exc}",
            db.dialect().as_str()
        ))
    })?;

    let present: std::collections::HashSet<String> = rows
        .iter()
        .filter_map(|row| row.as_string("name"))
        .collect();
    let mut missing: Vec<&str> = schema::EXPECTED_TABLES
        .iter()
        .copied()
        .filter(|table| !present.contains(*table))
        .collect();
    missing.sort_unstable();
    if !missing.is_empty() {
        return Err(DbError::Backend(format!(
            "The {} schema is missing {}. Point DATABASE_URL at an empty database, or apply the migrations by hand.",
            db.dialect().as_str(),
            missing.join(", ")
        )));
    }
    Ok(())
}
