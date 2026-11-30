//! Black-box HTTP smoke tests against the full axum app.
//! Boots build_app with an in-memory SQLite database and asserts JSON contract.

use axum::http::{Request, StatusCode};
use axum::Router;
use protein_server::app::{assert_config, build_app, AppState};
use std::env;
use tower::ServiceExt;

async fn test_app() -> Router {
    // Use SQLite in-memory for tests; also set env flags if needed
    env::set_var("DATABASE_PATH", ":memory:");
    env::set_var("PORT", "0");
    env::set_var("HOST", "127.0.0.1");
    let settings = protein_server::config::load_settings();
    let state = AppState::new(settings).await.expect("app state");
    assert_config(&state.settings).ok();
    build_app(state)
}

#[tokio::test]
async fn health_returns_ok() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/api/health")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["status"], "ok");
    assert_eq!(v["message"], "Server is running");
    assert!(v.get("version").is_some());
}

#[tokio::test]
async fn robots_disallow_api() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/robots.txt")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let txt = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(txt.contains("Disallow: /api/"));
}

#[tokio::test]
async fn openapi_has_paths_and_version() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/api/openapi.json")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(v["openapi"].as_str().unwrap_or("").starts_with("3."));
    let paths = v["paths"].as_object().unwrap();
    assert!(paths.contains_key("/api/auth/signup"));
    assert!(paths.contains_key("/api/foods/barcode/{barcode}"));
    assert!(paths.contains_key("/api/auth/device/start"));
    assert!(v["info"]["description"]
        .as_str()
        .unwrap_or("")
        .contains("device/start"));
    assert_eq!(v["info"]["title"], "Protein Calculator and Counter API");
    assert_eq!(v["info"]["version"], "2.0.0");
}

#[tokio::test]
async fn api_404_returns_json() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/api/unknown")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["message"], "Not found.");
}

#[tokio::test]
async fn root_404_returns_json_not_found() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/something")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    // When no client_dist, non-api → "Not Found"
    assert_eq!(v["message"], "Not Found");
}
#[tokio::test]
async fn docs_endpoints_ok() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/api/docs")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let req = Request::builder()
        .uri("/api/docs-ui")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let html = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(html.contains("nonce="));
}

#[tokio::test]
async fn security_and_robots() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/.well-known/security.txt")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let txt = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(txt.contains("Contact: mailto:security@example.com"));
    assert!(txt.contains("Canonical: /.well-known/security.txt"));

    let req = Request::builder()
        .uri("/security.txt")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let req = Request::builder()
        .uri("/robots.txt")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let txt = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(txt.contains("Disallow: /api/"));
}

#[tokio::test]
async fn security_headers_are_set() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/api/health")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let headers = res.headers();
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["x-frame-options"], "DENY");
    assert_eq!(headers["referrer-policy"], "no-referrer");
    assert!(headers
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .contains("default-src 'self'"));
    assert!(!headers
        .get("x-request-id")
        .map(|v| v.is_empty())
        .unwrap_or(true));
}

#[tokio::test]
async fn foods_errors() {
    let app = test_app().await;
    let req = Request::builder()
        .uri("/api/foods/barcode/123")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["message"], "A barcode is 8 to 14 digits.");
}

#[tokio::test]
async fn device_start_shape() {
    let app = test_app().await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/auth/device/start")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(v.get("deviceCode").is_some());
    assert!(v.get("userCode").is_some());
    assert!(v.get("verificationUri").is_some());
}
#[tokio::test]
async fn auth_signup_verify_flow() {
    let app = test_app().await;
    let body = axum::body::Body::from(
        r#"{"email":"smokeflow@example.com","fullName":"Smoke","password":"password123"}"#,
    );
    let req = Request::builder()
        .method("POST")
        .uri("/api/auth/signup")
        .header("content-type", "application/json")
        .body(body)
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert!(res.status().is_success());
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    // expose_dev_codes true in dev; devCode present
    assert!(v.get("devCode").is_some());
    let code = v["devCode"].as_str().unwrap();
    // verify
    let vbody = serde_json::json!({"email":"smokeflow@example.com","code":code}).to_string();
    let body = axum::body::Body::from(vbody);
    let req = Request::builder()
        .method("POST")
        .uri("/api/auth/link/verify")
        .header("content-type", "application/json")
        .body(body)
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["message"], "Signed in.");
    assert!(v.get("token").is_some());
    assert!(v.get("user").is_some());
}
