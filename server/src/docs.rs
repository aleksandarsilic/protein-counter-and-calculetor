//! Self-hosted API documentation.
//!
//! The OpenAPI document is assembled from the same table of routes the router
//! is built from. The viewer is a single hand-written HTML page, so nothing is
//! fetched from a CDN.

use serde_json::{json, Map, Value};

pub const DESCRIPTION: &str = "Self-hosted API for Protein Calculator and Counter.\n\n\
Accounts are created here directly. There is no third-party identity provider, \
so deploying this service requires no vendor account, no client ID, and no API \
key.\n\n\
**Signing in**\n\n\
* `POST /api/auth/login` with an email and password, or\n\
* `POST /api/auth/link/request` then `POST /api/auth/link/verify` for a \
passwordless email code, or\n\
* `POST /api/auth/device/start` + `POST /api/auth/device/poll` for the \
device-code flow used by the native app.\n\n\
Authenticated calls send `Authorization: Bearer <token>`.";

struct Route {
    method: &'static str,
    path: &'static str,
    tag: &'static str,
    summary: &'static str,
    protected: bool,
}

const fn r(
    method: &'static str,
    path: &'static str,
    tag: &'static str,
    summary: &'static str,
    protected: bool,
) -> Route {
    Route {
        method,
        path,
        tag,
        summary,
        protected,
    }
}

const ROUTES: &[Route] = &[
    r(
        "post",
        "/api/auth/signup",
        "Authentication",
        "Create an account and email a sign-in code.",
        false,
    ),
    r(
        "post",
        "/api/auth/link/request",
        "Authentication",
        "Email a 6-digit sign-in code.",
        false,
    ),
    r(
        "post",
        "/api/auth/link/verify",
        "Authentication",
        "Exchange a 6-digit code for a session token.",
        false,
    ),
    r(
        "post",
        "/api/auth/resend-code",
        "Authentication",
        "Send another sign-in code.",
        false,
    ),
    r(
        "post",
        "/api/auth/check-email",
        "Authentication",
        "Whether an account exists.",
        false,
    ),
    r(
        "post",
        "/api/auth/login",
        "Authentication",
        "Sign in with an email and password.",
        false,
    ),
    r(
        "post",
        "/api/auth/password",
        "Authentication",
        "Add or change the account password.",
        true,
    ),
    r(
        "post",
        "/api/auth/logout",
        "Authentication",
        "Revoke this session on the server.",
        true,
    ),
    r(
        "post",
        "/api/auth/logout-all",
        "Authentication",
        "Revoke every session for the account.",
        true,
    ),
    r(
        "get",
        "/api/auth/me",
        "Authentication",
        "The signed-in account.",
        true,
    ),
    r(
        "patch",
        "/api/auth/me",
        "Authentication",
        "Update the display name or device label.",
        true,
    ),
    r(
        "put",
        "/api/auth/profile",
        "Authentication",
        "Save age, weight, and height.",
        true,
    ),
    r(
        "delete",
        "/api/auth/account",
        "Authentication",
        "Delete the account.",
        true,
    ),
    r(
        "post",
        "/api/auth/device/start",
        "Authentication",
        "Open a device authorization request.",
        false,
    ),
    r(
        "post",
        "/api/auth/device/poll",
        "Authentication",
        "Poll for the outcome of a device request.",
        false,
    ),
    r(
        "get",
        "/api/auth/device/verify",
        "Authentication",
        "The device approval page.",
        false,
    ),
    r(
        "post",
        "/api/auth/device/approve",
        "Authentication",
        "Approve a pending device request.",
        true,
    ),
    r(
        "post",
        "/api/auth/device/deny",
        "Authentication",
        "Refuse a pending device request.",
        true,
    ),
    r(
        "get",
        "/api/auth/device/session",
        "Authentication",
        "Session state for the approval page.",
        true,
    ),
    r(
        "get",
        "/api/health",
        "Operations",
        "Liveness and readiness in one call.",
        false,
    ),
    r(
        "get",
        "/api/health/cache",
        "Operations",
        "Size of the server-side nutrition cache.",
        false,
    ),
    r(
        "get",
        "/api/config",
        "Operations",
        "Non-secret capabilities the client needs.",
        false,
    ),
    r(
        "get",
        "/api/foods/barcode/{barcode}",
        "Food database",
        "Look up a packaged food by its barcode.",
        false,
    ),
    r(
        "get",
        "/api/foods/search",
        "Food database",
        "Search the food database by name.",
        false,
    ),
    r(
        "get",
        "/api/recipes",
        "Food database",
        "High-protein recipes to browse.",
        false,
    ),
    r(
        "get",
        "/api/recipes/{meal_id}",
        "Food database",
        "A single recipe with parsed ingredients.",
        false,
    ),
    r(
        "get",
        "/api/items",
        "Items",
        "All items, newest first.",
        false,
    ),
    r("post", "/api/items", "Items", "Create an item.", false),
    r(
        "get",
        "/api/plans",
        "Billing",
        "The plan catalogue (Free, Pro, Team).",
        false,
    ),
    r(
        "get",
        "/api/billing/subscription",
        "Billing",
        "The account's current plan and entitlements.",
        true,
    ),
    r(
        "post",
        "/api/billing/subscribe",
        "Billing",
        "Switch plans (mock enrollment, no payment).",
        true,
    ),
    r(
        "post",
        "/api/billing/cancel",
        "Billing",
        "Cancel the subscription and return to Free.",
        true,
    ),
    r(
        "get",
        "/api/team",
        "Billing",
        "The caller's team, members, and shared meals.",
        true,
    ),
    r(
        "post",
        "/api/team",
        "Billing",
        "Create a team (Team plan).",
        true,
    ),
    r(
        "post",
        "/api/team/join",
        "Billing",
        "Join a team (Team plan).",
        true,
    ),
    r(
        "get",
        "/api/team/meals",
        "Billing",
        "Shared team meals.",
        true,
    ),
    r(
        "post",
        "/api/team/meals",
        "Billing",
        "Add a shared team meal (Team plan).",
        true,
    ),
];

/// Build the OpenAPI 3.1 document.
pub fn openapi_spec() -> Value {
    let mut paths: Map<String, Value> = Map::new();
    for route in ROUTES {
        let mut operation = Map::new();
        operation.insert("tags".to_string(), json!([route.tag]));
        operation.insert("summary".to_string(), json!(route.summary));
        operation.insert(
            "responses".to_string(),
            json!({ "200": { "description": "OK" } }),
        );
        if route.protected {
            operation.insert("security".to_string(), json!([{ "bearerAuth": [] }]));
        }
        let entry = paths
            .entry(route.path.to_string())
            .or_insert_with(|| json!({}));
        if let Value::Object(map) = entry {
            map.insert(route.method.to_string(), Value::Object(operation));
        }
    }

    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Protein Calculator and Counter API",
            "version": "2.0.0",
            "description": DESCRIPTION,
        },
        "components": {
            "securitySchemes": {
                "bearerAuth": { "type": "http", "scheme": "bearer" }
            }
        },
        "paths": Value::Object(paths),
    })
}

/// A spec-shaped document used when the real one cannot be produced.
pub fn fallback_spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": { "title": "Protein Calculator and Counter API", "version": "2.0.0" },
        "paths": {},
    })
}

const VIEWER: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Protein Counter API</title>
<style>
  :root {
    color-scheme: light dark;
    --bg: #FAF6F0; --panel: #FFFFFF; --ink: #3D2B1F; --muted: #9C8776;
    --accent: #8B5A3C; --line: #E8D5BE; --code-bg: #F3EADC;
  }
  @media (prefers-color-scheme: dark) {
    :root {
      --bg: #1B1512; --panel: #241C18; --ink: #F2E7DC; --muted: #B7A395;
      --accent: #D89A6A; --line: #3A2D25; --code-bg: #2E241E;
    }
  }
  * { box-sizing: border-box; }
  body {
    margin: 0; background: var(--bg); color: var(--ink); line-height: 1.6;
    font: 16px/1.6 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  }
  header { padding: 2rem 1.5rem 1rem; border-bottom: 1px solid var(--line); }
  h1 { margin: 0 0 .25rem; font-size: 1.6rem; }
  .sub { color: var(--muted); font-size: .95rem; }
  main { max-width: 60rem; margin: 0 auto; padding: 1.5rem; }
  .group { margin-bottom: 1rem; border: 1px solid var(--line); border-radius: 10px;
           background: var(--panel); overflow: hidden; }
  .group > summary { cursor: pointer; padding: .85rem 1rem; font-weight: 650;
                     list-style: none; display: flex; align-items: center; gap: .6rem; }
  .group > summary::-webkit-details-marker { display: none; }
  .op { padding: .25rem 1rem .9rem 1rem; border-top: 1px solid var(--line); }
  .path { font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
          font-size: .9rem; word-break: break-all; }
  .summary { margin: .35rem 0 .1rem; font-weight: 600; }
  .desc { color: var(--muted); font-size: .92rem; margin: 0; }
  .tag {
    font: 700 .7rem/1.6 ui-monospace, monospace; text-transform: uppercase;
    padding: .15rem .5rem; border-radius: 999px; letter-spacing: .04em;
    border: 1px solid currentColor;
  }
  .get { color: #2E7D5B; } .post { color: #1F6FA8; }
  .put { color: #A8641B; } .delete { color: #B3402F; }
  code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
  pre { background: var(--code-bg); padding: .8rem; border-radius: 8px;
        overflow-x: auto; font-size: .85rem; }
  a { color: var(--accent); }
  .auth { margin: 0 1rem 1rem; padding: .7rem .9rem; border-radius: 8px;
          background: var(--code-bg); font-size: .85rem; }
  .empty { color: var(--muted); padding: 2rem 0; }
</style>
</head>
<body>
<header>
  <h1>Protein Calculator and Counter API</h1>
  <p class="sub">
    Self-hosted. No vendor account, client ID, or API key is required to run it.
    &middot; <a href="/api/openapi.json">OpenAPI JSON</a>
  </p>
</header>
<main id="out"><p class="empty">Loading the API description&hellip;</p></main>
<script nonce="__CSP_NONCE__">
const esc = (s) => String(s ?? "").replace(/[&<>"']/g,
  (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

function authNote(op) {
  if (!op.security || !op.security.length) return "";
  return '<p class="auth">Requires <code>Authorization: Bearer &lt;token&gt;</code>.</p>';
}

function render(spec) {
  const groups = new Map();
  for (const [path, methods] of Object.entries(spec.paths || {})) {
    for (const [method, op] of Object.entries(methods)) {
      const tag = (op.tags && op.tags[0]) || "Other";
      if (!groups.has(tag)) groups.set(tag, []);
      groups.get(tag).push({ path, method, op });
    }
  }

  const html = [...groups.entries()].map(([tag, ops]) => {
    const body = ops.map(({ path, method, op }) => `
      <div class="op">
        <div class="path"><span class="tag ${esc(method)}">${esc(method)}</span> ${esc(path)}</div>
        <p class="summary">${esc(op.summary || "")}</p>
        <p class="desc">${esc(op.description || "")}</p>
        ${authNote(op)}
      </div>`).join("");
    return `<details class="group" open><summary>${esc(tag)} <span class="tag">${ops.length}</span></summary>${body}</details>`;
  }).join("");

  document.getElementById("out").innerHTML =
    '<p class="desc">' + esc((spec.info && spec.info.description) || "").replace(/\\n/g, "<br>") + '</p>'
    + (html || '<p class="empty">No endpoints documented.</p>');
}

fetch("/api/openapi.json")
  .then((r) => r.json())
  .then(render)
  .catch(() => {
    document.getElementById("out").innerHTML =
      '<p class="empty">Could not load <a href="/api/openapi.json">/api/openapi.json</a>.</p>';
  });
</script>
</body>
</html>
"##;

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

/// The documentation viewer page, with the per-request CSP nonce substituted in.
pub fn docs_ui_html(nonce: &str) -> String {
    VIEWER.replace("__CSP_NONCE__", &html_escape_quoted(nonce))
}
