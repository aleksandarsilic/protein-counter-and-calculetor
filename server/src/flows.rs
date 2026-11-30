//! Sign-in methods that need no vendor, no client ID, and no API key.
//!
//! Two flows, both self-hosted:
//!
//! - `passwordless link`: the user posts their email and receives a single-use
//!   link (or 6-digit code). Proving access to the inbox is the authentication.
//! - `device code`: the RFC 8628 pattern. The app shows a short user code and a
//!   URL; the user approves the request in any browser, and the app polls.

use serde_json::{json, Value};

use crate::config::Settings;
use crate::db::{Database, Row};
use crate::security::{
    constant_time_equals, generate_numeric_code, generate_urlsafe_token, hash_token, iso, new_id,
    user_code, utc_now,
};
use crate::users::UserRecord;

// Challenge TTLs. Long enough to read an email on a phone, short enough that a
// leaked inbox link is not a standing credential.
pub const CODE_TTL_SECONDS: i64 = 10 * 60;
pub const LINK_TTL_SECONDS: i64 = 15 * 60;

// Device code flow (RFC 8628 §5.1).
pub const DEVICE_CODE_TTL_SECONDS: i64 = 15 * 60;
pub const DEVICE_POLL_INTERVAL_SECONDS: i64 = 5;

pub const CODE_PURPOSE_PASSWORDLESS: &str = "passwordless";
pub const CODE_PURPOSE_DEVICE_APPROVAL: &str = "device_approval";

pub const MAX_CHALLENGES_PER_USER: i64 = 5;

#[derive(Debug, Clone)]
pub struct Challenge {
    pub id: String,
    pub user_id: String,
    pub purpose: String,
    pub code_hash: String,
    pub expires_at: String,
    pub consumed_at: Option<String>,
}

/// Persistence for one-time codes and in-flight device authorizations.
pub struct AuthFlowStore<'a> {
    db: &'a Database,
    settings: &'a Settings,
}

impl<'a> AuthFlowStore<'a> {
    pub fn new(db: &'a Database, settings: &'a Settings) -> Self {
        Self { db, settings }
    }

    // ---- one-time codes (passwordless email) --------------------------------

    /// Issue a 6-digit code for `user_id`.
    ///
    /// Returns `(plaintext_code, expires_at_iso)`. Only a hash is stored, so a
    /// database dump does not reveal usable codes.
    pub async fn create_challenge(
        &self,
        user_id: &str,
        purpose: &str,
        ttl_seconds: i64,
    ) -> Result<(String, String), crate::db::DbError> {
        self.prune_user_challenges(user_id, purpose).await?;
        let code = generate_numeric_code(6);
        let challenge_id = new_id();
        let now = utc_now();
        let expires = now + chrono::Duration::seconds(ttl_seconds);
        self.db
            .execute(
                "INSERT INTO login_challenges (id, user_id, purpose, code_hash, created_at, \
                 expires_at, consumed_at) VALUES (?, ?, ?, ?, ?, ?, NULL)",
                &[
                    challenge_id.into(),
                    user_id.into(),
                    purpose.into(),
                    hash_token(&code).into(),
                    iso(now).into(),
                    iso(expires).into(),
                ],
            )
            .await?;
        Ok((code, iso(expires)))
    }

    /// Redeem a code. Single use: the row is consumed whether or not it matched.
    pub async fn consume_challenge(
        &self,
        user_id: &str,
        purpose: &str,
        code: &str,
    ) -> Result<bool, crate::db::DbError> {
        let mut writer = self.db.write().await?;
        let rows = writer
            .select_for_update(
                "SELECT id, code_hash, expires_at FROM login_challenges \
                 WHERE user_id = ? AND purpose = ? AND consumed_at IS NULL \
                 ORDER BY created_at DESC",
                &[user_id.into(), purpose.into()],
            )
            .await?;

        let now = utc_now();
        let now_iso = iso(now);
        let mut matched: Option<String> = None;
        for row in &rows {
            if row.as_string("expires_at").unwrap_or_default() <= now_iso {
                continue;
            }
            if constant_time_equals(
                &row.as_string("code_hash").unwrap_or_default(),
                &hash_token(code),
            ) {
                matched = row.as_string("id");
                break;
            }
        }

        let result = match matched {
            None => {
                // Burn every outstanding challenge for this purpose so guessing
                // cannot be repeated against a still-valid code.
                writer
                    .execute(
                        "UPDATE login_challenges SET consumed_at = ? \
                         WHERE user_id = ? AND purpose = ? AND consumed_at IS NULL",
                        &[now_iso.clone().into(), user_id.into(), purpose.into()],
                    )
                    .await?;
                false
            }
            Some(challenge_id) => {
                let affected = writer
                    .execute(
                        "UPDATE login_challenges SET consumed_at = ? WHERE id = ?",
                        &[now_iso.into(), challenge_id.into()],
                    )
                    .await?;
                affected > 0
            }
        };
        writer.commit().await?;
        Ok(result)
    }

    /// Keep only the newest few outstanding challenges per user/purpose.
    ///
    /// The inner select is wrapped in a derived table because MySQL refuses to
    /// read the table a `DELETE` targets from a plain subquery in the same
    /// statement (error 1093). SQLite accepts the derived table unchanged.
    pub async fn prune_user_challenges(
        &self,
        user_id: &str,
        purpose: &str,
    ) -> Result<(), crate::db::DbError> {
        self.db
            .execute(
                "DELETE FROM login_challenges \
                 WHERE user_id = ? AND purpose = ? AND consumed_at IS NULL \
                   AND id NOT IN ( \
                     SELECT id FROM ( \
                       SELECT id FROM login_challenges \
                       WHERE user_id = ? AND purpose = ? AND consumed_at IS NULL \
                       ORDER BY created_at DESC LIMIT ? \
                     ) AS keep_newest \
                   )",
                &[
                    user_id.into(),
                    purpose.into(),
                    user_id.into(),
                    purpose.into(),
                    MAX_CHALLENGES_PER_USER.into(),
                ],
            )
            .await?;
        Ok(())
    }

    pub async fn outstanding_count(
        &self,
        user_id: &str,
        purpose: &str,
    ) -> Result<i64, crate::db::DbError> {
        let row = self
            .db
            .query_one(
                "SELECT COUNT(*) AS n FROM login_challenges \
                 WHERE user_id = ? AND purpose = ? AND consumed_at IS NULL",
                &[user_id.into(), purpose.into()],
            )
            .await?;
        Ok(row.and_then(|r| r.as_i64("n")).unwrap_or(0))
    }

    // ---- device code flow ----------------------------------------------------

    /// Open a device authorization request (RFC 8628 device authorization).
    pub async fn start_device_flow(&self) -> Result<Value, crate::db::DbError> {
        self.purge_expired_device_flows().await?;
        let device_code = generate_urlsafe_token(32);
        let code = user_code();
        let now = utc_now();
        let expires = now + chrono::Duration::seconds(DEVICE_CODE_TTL_SECONDS);
        let flow_id = new_id();

        self.db
            .execute(
                "INSERT INTO device_flows (id, user_code, device_code_hash, status, user_id, \
                 created_at, expires_at, completed_at) VALUES (?, ?, ?, 'pending', NULL, ?, ?, NULL)",
                &[
                    flow_id.into(),
                    code.clone().into(),
                    hash_token(&device_code).into(),
                    iso(now).into(),
                    iso(expires).into(),
                ],
            )
            .await?;

        let verify_url = format!("{}/api/auth/device/verify", self.settings.public_url);
        Ok(json!({
            "status": "pending",
            "deviceCode": device_code,
            "userCode": code,
            "verifyUrl": verify_url,
            "verificationUri": verify_url,
            "verificationUriComplete": format!("{verify_url}?user_code={code}"),
            "expiresIn": DEVICE_CODE_TTL_SECONDS,
            "interval": DEVICE_POLL_INTERVAL_SECONDS,
        }))
    }

    pub async fn find_device_flow_by_code(
        &self,
        code: &str,
    ) -> Result<Option<Row>, crate::db::DbError> {
        self.db
            .query_one(
                "SELECT * FROM device_flows WHERE user_code = ?",
                &[normalize_user_code(code).into()],
            )
            .await
    }

    /// Attach the signed-in user to a pending request.
    pub async fn approve_device_flow(
        &self,
        user_code_value: &str,
        user_id: &str,
    ) -> Result<bool, crate::db::DbError> {
        let Some(row) = self.find_device_flow_by_code(user_code_value).await? else {
            return Ok(false);
        };
        if row.as_string("status").as_deref() != Some("pending") {
            return Ok(false);
        }
        if row.as_string("expires_at").unwrap_or_default() <= iso(utc_now()) {
            return Ok(false);
        }
        let affected = self
            .db
            .execute(
                "UPDATE device_flows SET user_id = ?, status = 'approved', completed_at = ? \
                 WHERE id = ? AND status = 'pending'",
                &[
                    user_id.into(),
                    iso(utc_now()).into(),
                    row.as_string("id").unwrap_or_default().into(),
                ],
            )
            .await?;
        Ok(affected > 0)
    }

    pub async fn deny_device_flow(
        &self,
        user_code_value: &str,
    ) -> Result<bool, crate::db::DbError> {
        let Some(row) = self.find_device_flow_by_code(user_code_value).await? else {
            return Ok(false);
        };
        if row.as_string("status").as_deref() != Some("pending") {
            return Ok(false);
        }
        let affected = self
            .db
            .execute(
                "UPDATE device_flows SET status = 'denied', completed_at = ? WHERE id = ?",
                &[
                    iso(utc_now()).into(),
                    row.as_string("id").unwrap_or_default().into(),
                ],
            )
            .await?;
        Ok(affected > 0)
    }

    /// Resolve a device code to a status plus the user id, if authorized.
    ///
    /// A successful poll *consumes* the flow, so a leaked device code cannot be
    /// replayed for the rest of its fifteen-minute life to mint more sessions.
    pub async fn poll_device_flow(
        &self,
        device_code: &str,
    ) -> Result<(String, Option<String>), crate::db::DbError> {
        let digest = hash_token(device_code);
        let mut writer = self.db.write().await?;

        // select_for_update, not a bare SELECT: on MySQL this takes a row lock
        // so two concurrent polls of the same device code cannot both read
        // "approved" and each mint a session.
        let row = writer
            .select_one_for_update(
                "SELECT * FROM device_flows WHERE device_code_hash = ?",
                &[digest.into()],
            )
            .await?;

        let Some(row) = row else {
            writer.commit().await?;
            return Ok(("expired_token".to_string(), None));
        };

        let now = iso(utc_now());
        if row.as_string("expires_at").unwrap_or_default() <= now {
            writer.commit().await?;
            return Ok(("expired_token".to_string(), None));
        }

        let status = row.as_string("status").unwrap_or_default();
        if status == "pending" {
            writer.commit().await?;
            return Ok(("authorization_pending".to_string(), None));
        }
        if status == "denied" {
            writer.commit().await?;
            return Ok(("access_denied".to_string(), None));
        }
        if status != "approved" {
            // Already redeemed by an earlier poll.
            writer.commit().await?;
            return Ok(("expired_token".to_string(), None));
        }

        let Some(user_id) = row.as_string("user_id") else {
            writer.commit().await?;
            return Ok(("expired_token".to_string(), None));
        };

        // Claim it. The status change is what makes a second poll fail.
        writer
            .execute(
                "UPDATE device_flows SET status = 'consumed' WHERE id = ? AND status = 'approved'",
                &[row.as_string("id").unwrap_or_default().into()],
            )
            .await?;
        writer.commit().await?;
        Ok(("authorized".to_string(), Some(user_id)))
    }

    pub async fn purge_expired_device_flows(&self) -> Result<u64, crate::db::DbError> {
        self.db
            .execute(
                "DELETE FROM device_flows WHERE expires_at <= ?",
                &[iso(utc_now()).into()],
            )
            .await
    }
}

/// The alphabet used to build user codes. Mirrors `security::user_code`.
pub const USER_CODE_ALPHABET: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
pub const USER_CODE_LENGTH: usize = 8;

/// Uppercase and strip separators so hand-typed input matches.
pub fn normalize_user_code(value: &str) -> String {
    let cleaned: Vec<char> = value
        .to_uppercase()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect();
    if cleaned.len() != USER_CODE_LENGTH {
        return cleaned.into_iter().collect();
    }
    let left: String = cleaned[..4].iter().collect();
    let right: String = cleaned[4..].iter().collect();
    format!("{left}-{right}")
}

/// Whether `value` could be a real user code.
pub fn is_valid_user_code(value: &str) -> bool {
    let cleaned: Vec<char> = value
        .to_uppercase()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect();
    if cleaned.len() != USER_CODE_LENGTH {
        return false;
    }
    cleaned.iter().all(|ch| USER_CODE_ALPHABET.contains(*ch))
}

/// A label for the device-authorization screen, so the user can tell requests apart.
pub fn user_public_device_label(user: &UserRecord) -> String {
    match &user.device_name {
        Some(name) if !name.is_empty() => name.clone(),
        _ => format!("{} ({})", user.full_name, user.email),
    }
}

pub fn passwordless_signup_message(email: &str, delivered: bool) -> String {
    if delivered {
        format!("We sent a sign-in link and a 6-digit code to {email}.")
    } else {
        format!("If an account exists for {email}, a sign-in code has been sent.")
    }
}

fn html_escape_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

const DEVICE_PAGE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Approve sign-in &middot; Protein Counter</title>
<style>
  :root {
    color-scheme: light dark;
    --bg: #FAF6F0; --panel: #FFFFFF; --ink: #3D2B1F; --muted: #9C8776;
    --accent: #8B5A3C; --line: #E8D5BE; --danger: #A13D2D;
  }
  @media (prefers-color-scheme: dark) {
    :root { --bg: #1B1512; --panel: #241C18; --ink: #F2E7DC; --muted: #B7A395;
            --accent: #D89A6A; --line: #3A2D25; --danger: #E08573; }
  }
  * { box-sizing: border-box; }
  body { margin: 0; min-height: 100vh; display: grid; place-items: center;
         background: var(--bg); color: var(--ink); padding: 1.5rem;
         font: 16px/1.6 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; }
  .card { width: 100%; max-width: 26rem; background: var(--panel);
          border: 1px solid var(--line); border-radius: 14px; padding: 1.75rem; }
  h1 { margin: 0 0 .35rem; font-size: 1.3rem; }
  p.sub { margin: 0 0 1.25rem; color: var(--muted); font-size: .92rem; }
  .code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 2rem;
          letter-spacing: .18em; text-align: center; background: var(--bg);
          border: 1px solid var(--line); border-radius: 10px; padding: 1rem .5rem;
          margin-bottom: 1.1rem; }
  label { display: block; font-size: .85rem; font-weight: 600; margin: .8rem 0 .3rem; }
  input { width: 100%; padding: .7rem .8rem; font-size: 1rem; color: var(--ink);
          background: var(--bg); border: 1px solid var(--line); border-radius: 8px; }
  input:focus { outline: 2px solid var(--accent); outline-offset: 1px; }
  button { width: 100%; margin-top: 1rem; padding: .8rem 1rem; font-size: 1rem;
           font-weight: 650; color: #fff; background: var(--accent); border: 0;
           border-radius: 8px; cursor: pointer; }
  button.link { background: transparent; color: var(--muted); font-weight: 500;
                margin-top: .5rem; }
  button.link:hover { color: var(--ink); }
  button[disabled] { opacity: .55; cursor: default; }
  .msg { margin-top: 1rem; padding: .75rem .9rem; border-radius: 8px; font-size: .9rem;
         background: var(--bg); border: 1px solid var(--line); }
  .msg.err { color: var(--danger); border-color: var(--danger); }
  .msg.ok { color: var(--accent); }
  .who { color: var(--muted); font-size: .9rem; margin-bottom: .5rem; }
  .hide { display: none; }
</style>
</head>
<body>
<main class="card">
  <h1>Approve sign-in</h1>
  <p class="sub">Confirm this code matches the one shown on your device, then
     approve to let it sign in to your account.</p>

  <div class="code" id="code">____-____</div>

  <section id="signin">
    <p class="who">Sign in to continue.</p>
    <label for="email">Email</label>
    <input id="email" type="email" autocomplete="username" inputmode="email" required>
    <label for="password">Password</label>
    <input id="password" type="password" autocomplete="current-password" required>
    <button id="loginBtn" type="button">Sign in</button>
    <button class="link" id="codeBtn" type="button">
      Use a 6-digit email code instead
    </button>
  </section>

  <section id="codeEntry" class="hide">
    <label for="otp">6-digit code from your email</label>
    <input id="otp" inputmode="numeric" autocomplete="one-time-code"
           maxlength="6" placeholder="000000" required>
    <button id="otpBtn" type="button">Continue</button>
    <button class="link" id="pwBtn" type="button">Use my password instead</button>
  </section>

  <section id="approve" class="hide">
    <p class="who">Signed in as <strong id="who"></strong></p>
    <button id="approveBtn" type="button">Approve this device</button>
    <button class="link" id="denyBtn" type="button">Deny</button>
  </section>

  <p class="msg hide" id="msg"></p>
</main>
<script nonce="__CSP_NONCE__">
// The code is already rendered into #code server-side; only fall back to the
// query string when scripting runs before that markup is read.
const params = new URLSearchParams(location.search);
const fromQuery = (params.get("user_code") || "").toUpperCase();
const codeEl = document.getElementById("code");
if (fromQuery && /^[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(fromQuery)) {
  codeEl.textContent = fromQuery;
}

let token = null;
const $ = (id) => document.getElementById(id);

function say(text, kind) {
  const el = $("msg");
  el.textContent = text;
  el.className = "msg " + (kind || "");
  el.classList.remove("hide");
}

async function api(path, options) {
  const opts = Object.assign({ headers: {} }, options || {});
  opts.headers = Object.assign(
    { "Content-Type": "application/json" }, opts.headers
  );
  if (token) opts.headers.Authorization = "Bearer " + token;
  const res = await fetch(path, opts);
  let body = {};
  try { body = await res.json(); } catch (e) { /* empty body */ }
  if (!res.ok) throw new Error(body.message || "Something went wrong.");
  return body;
}

function show(id) {
  ["signin", "codeEntry", "approve"].forEach((name) =>
    $(name).classList.toggle("hide", name !== id)
  );
}

function afterLogin(data) {
  token = data.token;
  const user = data.user || {};
  $("who").textContent = user.email || user.fullName || "your account";
  show("approve");
  say("Signed in. Review the code above before approving.", "ok");
}

$("loginBtn").addEventListener("click", async () => {
  $("loginBtn").disabled = true;
  try {
    const data = await api("/api/auth/login", {
      method: "POST",
      body: JSON.stringify({
        email: $("email").value.trim(),
        password: $("password").value,
      }),
    });
    afterLogin(data);
  } catch (err) {
    say(err.message, "err");
  } finally {
    $("loginBtn").disabled = false;
  }
});

$("otpBtn").addEventListener("click", async () => {
  $("otpBtn").disabled = true;
  try {
    const email = $("email").value.trim() || (prompt("Email address") || "").trim();
    const data = await api("/api/auth/link/verify", {
      method: "POST",
      body: JSON.stringify({ email, code: $("otp").value.trim() }),
    });
    afterLogin(data);
  } catch (err) {
    say(err.message, "err");
  } finally {
    $("otpBtn").disabled = false;
  }
});

$("codeBtn").addEventListener("click", () => show("codeEntry"));
$("pwBtn").addEventListener("click", () => show("signin"));

$("approveBtn").addEventListener("click", async () => {
  $("approveBtn").disabled = true;
  try {
    await api("/api/auth/device/approve", {
      method: "POST",
      body: JSON.stringify({ userCode }),
    });
    show("");
    say("Approved. Go back to your device, it will sign in on its own.", "ok");
  } catch (err) {
    say(err.message, "err");
  } finally {
    $("approveBtn").disabled = false;
  }
});

$("denyBtn").addEventListener("click", async () => {
  try {
    await api("/api/auth/device/deny", {
      method: "POST",
      body: JSON.stringify({ userCode }),
    });
    show("");
    say("Denied.", "ok");
  } catch (err) {
    say(err.message, "err");
  }
});

// When the app and this page share an origin the browser already holds a token,
// so the user can approve without signing in again.
(async function restore() {
  try {
    const stored = JSON.parse(localStorage.getItem("protein.session") || "null");
    if (!stored || !stored.token) return;
    token = stored.token;
    const data = await api("/api/auth/device/session");
    $("who").textContent = data.user.email || data.user.fullName;
    show("approve");
  } catch (e) {
    token = null;
  }
})();
</script>
</body>
</html>
"##;

/// HTML for the device-approval page.
///
/// The user code is rendered into the markup rather than left for JavaScript to
/// pull from the query string, so the code on screen always matches the request
/// being approved. `nonce` is the per-request value the caller also puts in the
/// Content-Security-Policy header.
pub fn device_flow_page(user_code: &str, nonce: &str) -> String {
    let page = DEVICE_PAGE.replace("__CSP_NONCE__", &html_escape_quoted(nonce));

    if !is_valid_user_code(user_code) {
        // Nothing usable was supplied, so let the page ask for it.
        return page.replace(
            "<div class=\"code\" id=\"code\">____-____</div>",
            "<div class=\"code hide\" id=\"code\">____-____</div>",
        );
    }

    let normalized = html_escape_quoted(&normalize_user_code(user_code));
    page.replace("____-____", &normalized)
}
