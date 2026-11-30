//! Food lookups, served from the server's own cache.
//!
//! The client never contacts Open Food Facts or TheMealDB directly. Going
//! through here keeps the app's Content-Security-
//! Policy at `connect-src 'self'` and means an upstream outage or rate limit is
//! cached rather than felt by the user.

use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT};
use serde_json::{json, Value};

use crate::config::Settings;
use crate::db::{Database, Dialect};
use crate::security::{iso, utc_now};

pub const OFF_BASE: &str = "https://world.openfoodfacts.org";
pub const MEALDB_BASE: &str = "https://www.themealdb.com/api/json/v1/1";

pub const USER_AGENT: &str =
    "ProteinCounter/2.0 (self-hosted; https://github.com/self-hosted/protein-counter)";

pub const MAX_SEARCH_RESULTS: usize = 25;
pub const BARCODE_MAX: usize = 14;
pub const CACHE_PREFIX: &str = "food:";
pub const RECIPE_PREFIX: &str = "recipe:";

/// An upstream was unreachable or returned something unusable.
#[derive(Debug, Clone)]
pub struct UpstreamError {
    pub message: String,
}

impl UpstreamError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for UpstreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for UpstreamError {}

pub fn cache_key(prefix: &str, identifier: &str) -> String {
    format!("{prefix}{identifier}")
}

/// Barcodes are digits; strip spaces and separators, reject anything else.
pub fn normalize_barcode(barcode: &str) -> String {
    barcode.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Row counts, so an operator can see the cache is doing something.
pub async fn cache_stats(db: &Database) -> Result<Value, crate::db::DbError> {
    let foods = db
        .query_one(
            "SELECT COUNT(*) AS n FROM food_cache WHERE cache_key LIKE 'food:%'",
            &[],
        )
        .await?;
    let recipes = db
        .query_one(
            "SELECT COUNT(*) AS n FROM food_cache WHERE cache_key LIKE 'recipe:%'",
            &[],
        )
        .await?;
    Ok(json!({
        "foods": foods.and_then(|r| r.as_i64("n")).unwrap_or(0),
        "recipes": recipes.and_then(|r| r.as_i64("n")).unwrap_or(0),
    }))
}

fn client(settings: &Settings) -> reqwest::Client {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    reqwest::Client::builder()
        .timeout(Duration::from_secs_f64(
            settings.food_upstream_timeout_seconds,
        ))
        .user_agent(USER_AGENT)
        .default_headers(headers)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .unwrap_or_default()
}

async fn cached(db: &Database, key: &str) -> Result<Option<Value>, crate::db::DbError> {
    let row = db
        .query_one(
            "SELECT payload, expires_at FROM food_cache WHERE cache_key = ?",
            &[key.into()],
        )
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    if row.as_string("expires_at").unwrap_or_default() <= iso(utc_now()) {
        return Ok(None);
    }
    let Some(payload) = row.as_string("payload") else {
        return Ok(None);
    };
    match serde_json::from_str::<Value>(&payload) {
        Ok(value) if value.is_object() => Ok(Some(value)),
        _ => Ok(None),
    }
}

// One statement that writes a cache entry whether or not the key is already
// present. SQLite spells this `ON CONFLICT ... DO UPDATE` and MySQL spells it
// `ON DUPLICATE KEY UPDATE`; both take the same five parameters in the same
// order, so only the statement is swapped.
const SQLITE_UPSERT: &str = "INSERT INTO food_cache (cache_key, kind, payload, fetched_at, expires_at) \
     VALUES (?, ?, ?, ?, ?) \
     ON CONFLICT(cache_key) DO UPDATE SET \
         payload = excluded.payload, fetched_at = excluded.fetched_at, expires_at = excluded.expires_at";

const MYSQL_UPSERT: &str = "INSERT INTO food_cache (cache_key, kind, payload, fetched_at, expires_at) \
     VALUES (?, ?, ?, ?, ?) \
     ON DUPLICATE KEY UPDATE \
         payload = VALUES(payload), fetched_at = VALUES(fetched_at), expires_at = VALUES(expires_at)";

async fn store(
    db: &Database,
    key: &str,
    value: &Value,
    ttl_seconds: i64,
) -> Result<(), crate::db::DbError> {
    let expires = utc_now() + chrono::Duration::seconds(ttl_seconds);
    let statement = match db.dialect() {
        Dialect::Sqlite => SQLITE_UPSERT,
        Dialect::Mysql => MYSQL_UPSERT,
    };
    let kind = key.split(':').next().unwrap_or("");
    let payload = serde_json::to_string(value).unwrap_or_else(|_| "null".to_string());
    db.execute(
        statement,
        &[
            key.into(),
            kind.into(),
            payload.into(),
            iso(utc_now()).into(),
            iso(expires).into(),
        ],
    )
    .await?;
    Ok(())
}

// ---- Open Food Facts --------------------------------------------------------

/// Return nutrition for a packaged food, or `None` when it is unknown.
pub async fn lookup_barcode(
    settings: &Settings,
    db: &Database,
    barcode: &str,
) -> Result<Option<Value>, UpstreamError> {
    let code = normalize_barcode(barcode);
    if !(7..=BARCODE_MAX).contains(&code.len()) {
        return Ok(None);
    }

    let key = cache_key(CACHE_PREFIX, &format!("barcode:{code}"));
    if let Some(hit) = cached(db, &key).await.map_err(UpstreamError::from)? {
        return Ok(Some(hit));
    }

    let response = client(settings)
        .get(format!("{OFF_BASE}/api/v2/product/{code}.json"))
        .send()
        .await
        .map_err(|_| UpstreamError::new("The food database is not reachable right now."))?;

    let status = response.status().as_u16();
    if status == 404 {
        store(db, &key, &json!({ "found": false }), 3600)
            .await
            .map_err(UpstreamError::from)?;
        return Ok(None);
    }
    if status != 200 {
        return Err(UpstreamError::new(format!(
            "Food database returned HTTP {status}."
        )));
    }

    let payload: Value = response
        .json()
        .await
        .map_err(|_| UpstreamError::new("Food database returned a malformed response."))?;

    let product = payload.get("product");
    let Some(product) = product.filter(|p| !p.is_null()) else {
        // Known to be absent. Cache the negative so we stop asking.
        store(db, &key, &json!({ "found": false }), 3600)
            .await
            .map_err(UpstreamError::from)?;
        return Ok(None);
    };

    let record = normalize_off_product(product);
    store(db, &key, &record, settings.food_cache_ttl_seconds)
        .await
        .map_err(UpstreamError::from)?;
    Ok(Some(record))
}

/// Open Food Facts returns numbers as strings, blanks, or `0`.
fn number(value: Option<&Value>) -> Option<f64> {
    let parsed = match value? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.parse::<f64>().ok()?,
        _ => return None,
    };
    // Zero and empty mean "unknown" in this dataset, not a genuine measurement.
    if parsed > 0.0 {
        Some(parsed)
    } else {
        None
    }
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(true),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn truthy_or_string(values: &[Option<&Value>]) -> Value {
    for value in values.iter().flatten() {
        if is_truthy(value) {
            return (*value).clone();
        }
    }
    Value::String(String::new())
}

/// Flatten the upstream shape into the fields the app actually uses.
fn normalize_off_product(product: &Value) -> Value {
    let nutrients = product
        .get("nutriments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let nutrient = |key: &str| number(nutrients.get(key));

    let categories = match product.get("categories_tags") {
        Some(value) if is_truthy(value) => value.clone(),
        _ => json!([]),
    };

    json!({
        "found": true,
        "source": "openfoodfacts",
        "barcode": product.get("code").cloned().unwrap_or(Value::Null),
        "name": truthy_or_string(&[product.get("product_name"), product.get("generic_name")]),
        "brand": truthy_or_string(&[product.get("brands")]),
        "quantity": truthy_or_string(&[product.get("quantity")]),
        "image": truthy_or_string(&[product.get("image_front_small_url"), product.get("image_url")]),
        "categories": categories,
        "nutriments": {
            "energyKcal": nutrient("energy-kcal_100g"),
            "proteinPer100g": nutrient("proteins_100g"),
            "carbsPer100g": nutrient("carbohydrates_100g"),
            "fatPer100g": nutrient("fat_100g"),
            "fibrePer100g": nutrient("fiber_100g"),
            "sugarPer100g": nutrient("sugars_100g"),
            "saltPer100g": nutrient("salt_100g"),
        },
    })
}

/// Search packaged foods by name.
pub async fn search_foods(
    settings: &Settings,
    db: &Database,
    term: &str,
) -> Result<Vec<Value>, UpstreamError> {
    let key = cache_key(CACHE_PREFIX, &format!("search:{}", term.to_lowercase()));
    if let Some(hit) = cached(db, &key).await.map_err(UpstreamError::from)? {
        return Ok(hit
            .get("results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default());
    }

    let params = vec![
        ("search_terms", term.to_string()),
        ("search_simple", "1".to_string()),
        ("action", "process".to_string()),
        ("json", "1".to_string()),
        ("page_size", MAX_SEARCH_RESULTS.to_string()),
        (
            "fields",
            "code,product_name,brands,image_front_small_url,nutriments".to_string(),
        ),
    ];
    let response = client(settings)
        .get(format!("{OFF_BASE}/cgi/search.pl"))
        .query(&params)
        .send()
        .await
        .map_err(|_| UpstreamError::new("The food database is not reachable right now."))?;

    let status = response.status().as_u16();
    if status != 200 {
        return Err(UpstreamError::new(format!(
            "Food database returned HTTP {status}."
        )));
    }

    let payload: Value = response
        .json()
        .await
        .map_err(|_| UpstreamError::new("Food database returned a malformed response."))?;

    let empty = Vec::new();
    let products = payload
        .get("products")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let results: Vec<Value> = products
        .iter()
        .filter(|item| item.get("product_name").map(is_truthy).unwrap_or(false))
        .map(normalize_off_product)
        .take(MAX_SEARCH_RESULTS)
        .collect();

    store(
        db,
        &key,
        &json!({ "results": results }),
        settings.food_cache_ttl_seconds,
    )
    .await
    .map_err(UpstreamError::from)?;
    Ok(results)
}

// ---- TheMealDB --------------------------------------------------------------

fn tag_regexes() -> &'static (Regex, Regex, Regex) {
    static RES: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    RES.get_or_init(|| {
        (
            Regex::new(r"(?i)<br\s*/?>").unwrap(),
            Regex::new(r"(?i)</(p|div|li|tr|h[1-6])\s*>").unwrap(),
            Regex::new(r"<[^>]+>").unwrap(),
        )
    })
}

/// Flatten an HTML fragment to readable text.
///
/// Line breaks become newlines before the tags go, otherwise
/// `<p>a</p><p>b</p>` collapses into `ab` and the steps merge into one.
fn strip_tags(value: Option<&str>) -> String {
    let (br, block_end, tags) = tag_regexes();
    let raw = value.unwrap_or("");
    let raw = br.replace_all(raw, "\n");
    let raw = block_end.replace_all(&raw, "\n");
    tags.replace_all(&raw, "").trim().to_string()
}

/// One recipe with its ingredients and instructions split into lines.
pub async fn fetch_recipe(
    settings: &Settings,
    db: &Database,
    meal_id: &str,
) -> Result<Option<Value>, UpstreamError> {
    let key = cache_key(RECIPE_PREFIX, meal_id);
    if let Some(hit) = cached(db, &key).await.map_err(UpstreamError::from)? {
        return Ok(Some(hit));
    }

    let response = client(settings)
        .get(format!("{MEALDB_BASE}/lookup.php"))
        .query(&[("i", meal_id)])
        .send()
        .await
        .map_err(|_| UpstreamError::new("The recipe service is not reachable right now."))?;

    let status = response.status().as_u16();
    if status != 200 {
        return Err(UpstreamError::new(format!(
            "Recipe service returned HTTP {status}."
        )));
    }

    let payload: Value = response
        .json()
        .await
        .map_err(|_| UpstreamError::new("Recipe service returned a malformed response."))?;

    let empty = Vec::new();
    let meals = payload
        .get("meals")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let Some(meal) = meals.first() else {
        store(db, &key, &json!({ "found": false }), 3600)
            .await
            .map_err(UpstreamError::from)?;
        return Ok(None);
    };

    let recipe = normalize_meal(meal);
    store(db, &key, &recipe, settings.food_cache_ttl_seconds)
        .await
        .map_err(UpstreamError::from)?;
    Ok(Some(recipe))
}

/// A list of recipes to browse, cached as one unit.
pub async fn fetch_recipe_suggestions(
    settings: &Settings,
    db: &Database,
    limit: usize,
) -> Result<Vec<Value>, UpstreamError> {
    let key = cache_key(RECIPE_PREFIX, &format!("list:{limit}"));
    if let Some(hit) = cached(db, &key).await.map_err(UpstreamError::from)? {
        return Ok(hit
            .get("meals")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default());
    }

    let response = client(settings)
        .get(format!("{MEALDB_BASE}/filter.php"))
        .query(&[("c", "Protein")])
        .send()
        .await
        .map_err(|_| UpstreamError::new("The recipe service is not reachable right now."))?;

    let status = response.status().as_u16();
    if status != 200 {
        return Err(UpstreamError::new(format!(
            "Recipe service returned HTTP {status}."
        )));
    }

    let payload: Value = response
        .json()
        .await
        .map_err(|_| UpstreamError::new("Recipe service returned a malformed response."))?;

    let empty = Vec::new();
    let source = payload
        .get("meals")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let meals: Vec<Value> = source
        .iter()
        .map(|m| {
            json!({
                "id": m.get("idMeal").cloned().unwrap_or(Value::Null),
                "name": m.get("strMeal").cloned().unwrap_or(Value::Null),
                "image": m.get("strMealThumb").cloned().unwrap_or(Value::Null),
            })
        })
        .take(limit)
        .collect();

    store(
        db,
        &key,
        &json!({ "meals": meals }),
        settings.food_cache_ttl_seconds,
    )
    .await
    .map_err(UpstreamError::from)?;
    Ok(meals)
}

fn trimmed_string(meal: &Value, key: &str) -> String {
    meal.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Turn TheMealDB's flat ingredient fields into a list.
fn normalize_meal(meal: &Value) -> Value {
    let mut ingredients = Vec::new();
    for index in 1..=20 {
        let name = trimmed_string(meal, &format!("strIngredient{index}"));
        if name.is_empty() {
            continue;
        }
        ingredients.push(json!({
            "name": name,
            "measure": trimmed_string(meal, &format!("strMeasure{index}")),
        }));
    }

    let instructions_text = strip_tags(meal.get("strInstructions").and_then(Value::as_str));
    let instructions: Vec<Value> = instructions_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| Value::String(line.to_string()))
        .collect();

    json!({
        "found": true,
        "source": "themealdb",
        "id": meal.get("idMeal").cloned().unwrap_or(Value::Null),
        "name": meal.get("strMeal").cloned().unwrap_or(Value::Null),
        "category": meal.get("strCategory").cloned().unwrap_or(Value::Null),
        "area": meal.get("strArea").cloned().unwrap_or(Value::Null),
        "image": meal.get("strMealThumb").cloned().unwrap_or(Value::Null),
        "youtube": meal.get("strYoutube").cloned().unwrap_or(Value::Null),
        "sourceUrl": meal.get("strSource").cloned().unwrap_or(Value::Null),
        "ingredients": ingredients,
        "instructions": instructions,
        "instructionsText": instructions_text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "),
    })
}

impl From<crate::db::DbError> for UpstreamError {
    fn from(value: crate::db::DbError) -> Self {
        UpstreamError::new(value.to_string())
    }
}
