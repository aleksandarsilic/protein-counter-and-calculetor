//! User repository and the public user shape returned to clients.

use std::fmt;

use serde_json::{json, Value};

use crate::config::Settings;
use crate::db::{Database, DbParam, Row};
use crate::security::{decrypt_text, encrypt_text, iso, new_id, utc_now};

pub const EMAIL_MAX: usize = 320;
pub const FULL_NAME_MIN: usize = 2;
pub const FULL_NAME_MAX: usize = 80;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 1024;

pub const AGE_MIN: i64 = 1;
pub const AGE_MAX: i64 = 120;
pub const WEIGHT_MIN_KG: f64 = 1.0;
pub const WEIGHT_MAX_KG: f64 = 500.0;
pub const HEIGHT_MIN_CM: f64 = 30.0;
pub const HEIGHT_MAX_CM: f64 = 250.0;

pub type ProfileValues = (Option<i64>, Option<f64>, Option<f64>);

/// Input that failed validation. Carries a user-safe message.
#[derive(Debug, Clone)]
pub struct ValidationError {
    pub message: String,
}

impl ValidationError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ValidationError {}

impl From<ValidationError> for crate::error::ApiError {
    fn from(value: ValidationError) -> Self {
        crate::error::ApiError::bad_request(value.message)
    }
}

/// Shape-check an email. This is deliberately loose: it rejects obvious
/// non-addresses without pretending to validate deliverability.
fn is_plausible_email(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut at = None;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'@' => {
                if at.is_some() {
                    return false;
                }
                at = Some(index);
            }
            b' ' | b'\t' | b'\n' | b'\r' => return false,
            _ => {}
        }
    }
    let Some(at) = at else {
        return false;
    };
    let (local, rest) = value.split_at(at);
    let domain = &rest[1..];
    if local.is_empty() || domain.is_empty() {
        return false;
    }
    match domain.rsplit_once('.') {
        Some((label, tld)) => !label.is_empty() && !tld.is_empty(),
        None => false,
    }
}

/// Lowercase, trim, and shape-check an email address.
///
/// Returns `None` for anything that is not a plausible address.
pub fn normalize_email(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > EMAIL_MAX {
        return None;
    }
    let lowered = trimmed.to_lowercase();
    if is_plausible_email(&lowered) {
        Some(lowered)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: String,
    pub full_name: String,
    pub email: String,
    pub password_hash: Option<String>,
    pub is_verified: bool,
    pub age_enc: Option<String>,
    pub weight_kg_enc: Option<String>,
    pub height_cm_enc: Option<String>,
    pub created_at: String,
    pub device_name: Option<String>,
}

impl UserRecord {
    pub fn has_password(&self) -> bool {
        self.password_hash
            .as_deref()
            .map(|h| !h.is_empty())
            .unwrap_or(false)
    }
}

fn to_record(row: Option<Row>) -> Option<UserRecord> {
    let row = row?;
    Some(UserRecord {
        id: row.as_string("id").unwrap_or_default(),
        full_name: row.as_string("full_name").unwrap_or_default(),
        email: row.as_string("email").unwrap_or_default(),
        password_hash: row.as_string("password_hash"),
        is_verified: row.as_bool("is_verified").unwrap_or(false),
        age_enc: row.as_string("age_enc"),
        weight_kg_enc: row.as_string("weight_kg_enc"),
        height_cm_enc: row.as_string("height_cm_enc"),
        created_at: row.as_string("created_at").unwrap_or_default(),
        device_name: row.as_string("device_name"),
    })
}

const SELECT: &str = "SELECT id, full_name, email, password_hash, is_verified, \
    age_enc, weight_kg_enc, height_cm_enc, created_at, device_name FROM users";

pub struct UserRepository<'a> {
    db: &'a Database,
    settings: &'a Settings,
}

impl<'a> UserRepository<'a> {
    pub fn new(db: &'a Database, settings: &'a Settings) -> Self {
        Self { db, settings }
    }

    pub async fn find_by_id(
        &self,
        user_id: &str,
    ) -> Result<Option<UserRecord>, crate::db::DbError> {
        let row = self
            .db
            .query_one(&format!("{SELECT} WHERE id = ?"), &[user_id.into()])
            .await?;
        Ok(to_record(row))
    }

    pub async fn find_by_email(
        &self,
        email: &str,
    ) -> Result<Option<UserRecord>, crate::db::DbError> {
        let row = self
            .db
            .query_one(&format!("{SELECT} WHERE email = ?"), &[email.into()])
            .await?;
        Ok(to_record(row))
    }

    pub async fn email_exists(&self, email: &str) -> Result<bool, crate::db::DbError> {
        let row = self
            .db
            .query_one(
                "SELECT 1 AS found FROM users WHERE email = ?",
                &[email.into()],
            )
            .await?;
        Ok(row.is_some())
    }

    pub async fn create(
        &self,
        full_name: &str,
        email: &str,
        password_hash: &str,
        device_name: Option<&str>,
    ) -> Result<UserRecord, crate::db::DbError> {
        let user = UserRecord {
            id: new_id(),
            full_name: full_name.to_string(),
            email: email.to_string(),
            password_hash: if password_hash.is_empty() {
                None
            } else {
                Some(password_hash.to_string())
            },
            is_verified: false,
            age_enc: None,
            weight_kg_enc: None,
            height_cm_enc: None,
            created_at: iso(utc_now()),
            device_name: device_name.map(str::to_string),
        };
        self.db
            .execute(
                "INSERT INTO users (id, full_name, email, password_hash, is_verified, \
                 age_enc, weight_kg_enc, height_cm_enc, created_at, device_name) \
                 VALUES (?, ?, ?, ?, ?, NULL, NULL, NULL, ?, ?)",
                &[
                    user.id.clone().into(),
                    user.full_name.clone().into(),
                    user.email.clone().into(),
                    user.password_hash.clone().into(),
                    DbParam::Int(0),
                    user.created_at.clone().into(),
                    user.device_name.clone().into(),
                ],
            )
            .await?;
        Ok(user)
    }

    pub async fn set_password_hash(
        &self,
        user_id: &str,
        password_hash: &str,
    ) -> Result<(), crate::db::DbError> {
        self.db
            .execute(
                "UPDATE users SET password_hash = ? WHERE id = ?",
                &[password_hash.into(), user_id.into()],
            )
            .await?;
        Ok(())
    }

    pub async fn mark_verified(&self, user_id: &str) -> Result<(), crate::db::DbError> {
        self.db
            .execute(
                "UPDATE users SET is_verified = 1 WHERE id = ?",
                &[user_id.into()],
            )
            .await?;
        Ok(())
    }

    /// Store the three sensitive fields encrypted at rest.
    pub async fn update_profile(
        &self,
        user_id: &str,
        age: Option<i64>,
        weight_kg: Option<f64>,
        height_cm: Option<f64>,
    ) -> Result<(), crate::db::DbError> {
        let encode_i =
            |value: Option<i64>| value.map(|v| encrypt_text(&v.to_string(), self.settings));
        let encode_f =
            |value: Option<f64>| value.map(|v| encrypt_text(&v.to_string(), self.settings));
        self.db
            .execute(
                "UPDATE users SET age_enc = ?, weight_kg_enc = ?, height_cm_enc = ? WHERE id = ?",
                &[
                    encode_i(age).into(),
                    encode_f(weight_kg).into(),
                    encode_f(height_cm).into(),
                    user_id.into(),
                ],
            )
            .await?;
        Ok(())
    }

    pub async fn set_device_name(
        &self,
        user_id: &str,
        device_name: Option<&str>,
    ) -> Result<(), crate::db::DbError> {
        self.db
            .execute(
                "UPDATE users SET device_name = ? WHERE id = ?",
                &[device_name.map(str::to_string).into(), user_id.into()],
            )
            .await?;
        Ok(())
    }

    pub async fn delete(&self, user_id: &str) -> Result<bool, crate::db::DbError> {
        let affected = self
            .db
            .execute("DELETE FROM users WHERE id = ?", &[user_id.into()])
            .await?;
        Ok(affected > 0)
    }
}

/// Decrypt a stored profile value and coerce it back to a number.
pub fn profile_number(stored: Option<&str>, settings: &Settings) -> Option<f64> {
    let plaintext = decrypt_text(stored, settings)?;
    if plaintext.is_empty() {
        return None;
    }
    plaintext.parse::<f64>().ok()
}

/// The user shape sent to the client.
///
/// Never includes the password hash, verification codes, or device metadata
/// beyond the friendly device label the user set themselves.
pub fn public_user(user: &UserRecord, settings: &Settings) -> Value {
    let as_int = |value: Option<f64>| value.map(|v| v.round() as i64);
    json!({
        "id": user.id,
        "fullName": user.full_name,
        "email": user.email,
        "isVerified": user.is_verified,
        "age": as_int(profile_number(user.age_enc.as_deref(), settings)),
        "weightKg": profile_number(user.weight_kg_enc.as_deref(), settings),
        "heightCm": profile_number(user.height_cm_enc.as_deref(), settings),
        "deviceName": user.device_name,
        "createdAt": user.created_at,
    })
}

/// Validate and normalize signup input.
pub fn validate_signup(
    full_name: Option<&Value>,
    email: Option<&Value>,
    password: Option<&Value>,
) -> Result<(String, String, String), ValidationError> {
    let (Some(name_raw), Some(email_raw), Some(password_raw)) = (full_name, email, password) else {
        return Err(ValidationError::new("All fields are required."));
    };
    let (Some(_), Some(_), Some(password)) =
        (name_raw.as_str(), email_raw.as_str(), password_raw.as_str())
    else {
        return Err(ValidationError::new("All fields are required."));
    };

    let name = name_raw.as_str().unwrap().trim();
    let name_len = name.chars().count();
    if !(FULL_NAME_MIN..=FULL_NAME_MAX).contains(&name_len) {
        return Err(ValidationError::new(format!(
            "Full name must be {FULL_NAME_MIN} to {FULL_NAME_MAX} characters."
        )));
    }

    let password_len = password.chars().count();
    if password_len < PASSWORD_MIN {
        return Err(ValidationError::new(format!(
            "Password must be at least {PASSWORD_MIN} characters."
        )));
    }
    if password_len > PASSWORD_MAX {
        return Err(ValidationError::new(format!(
            "Password must be {PASSWORD_MAX} characters or fewer."
        )));
    }

    let normalized = normalize_email(email)
        .ok_or_else(|| ValidationError::new("Email address is not valid."))?;

    Ok((name.to_string(), normalized, password.to_string()))
}

fn as_number(value: Option<&Value>) -> Result<Option<f64>, ValidationError> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value {
        Value::Null => Ok(None),
        Value::String(text) if text.is_empty() => Ok(None),
        Value::Number(number) => Ok(number.as_f64()),
        Value::String(text) => text
            .parse::<f64>()
            .map(Some)
            .map_err(|_| ValidationError::new("Profile values must be numbers.")),
        _ => Err(ValidationError::new("Profile values must be numbers.")),
    }
}

/// Validate profile input. Empty values clear the field.
pub fn validate_profile(
    age: Option<&Value>,
    weight_kg: Option<&Value>,
    height_cm: Option<&Value>,
) -> Result<ProfileValues, ValidationError> {
    let age_value = as_number(age)?;
    let weight_value = as_number(weight_kg)?;
    let height_value = as_number(height_cm)?;

    if let Some(value) = age_value {
        if !(AGE_MIN as f64..=AGE_MAX as f64).contains(&value) {
            return Err(ValidationError::new("Age is not valid."));
        }
    }
    if let Some(value) = weight_value {
        if !(WEIGHT_MIN_KG..=WEIGHT_MAX_KG).contains(&value) {
            return Err(ValidationError::new("Weight is not valid."));
        }
    }
    if let Some(value) = height_value {
        if !(HEIGHT_MIN_CM..=HEIGHT_MAX_CM).contains(&value) {
            return Err(ValidationError::new("Height is not valid."));
        }
    }

    let round_one = |value: f64| (value * 10.0).round() / 10.0;
    Ok((
        age_value.map(|v| v.round() as i64),
        weight_value.map(round_one),
        height_value.map(round_one),
    ))
}
