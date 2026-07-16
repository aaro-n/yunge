//! 认证集成测试 — 6 个测试

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use serde_json::Value;
use tower::util::ServiceExt;

use super::common::setup_test_app;

struct TestCtx {
    app: Router,
}

impl TestCtx {
    async fn new() -> Self {
        let (app, _pool) = setup_test_app().await;
        Self { app }
    }

    async fn post(&self, uri: &str, body: &str) -> (StatusCode, Value) {
        let req = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let body_bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
        let json: Value = serde_json::from_slice(&body_bytes).unwrap_or_default();
        (status, json)
    }
}

#[tokio::test]
async fn register_new_user_returns_201_and_token() {
    let ctx = TestCtx::new().await;
    let (status, json) = ctx.post("/auth/register", r#"{"username":"alice","password":"secret"}"#).await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(json["token"].is_string());
    assert_eq!(json["username"], "alice");
}

#[tokio::test]
async fn duplicate_register_returns_409() {
    let ctx = TestCtx::new().await;
    ctx.post("/auth/register", r#"{"username":"bob","password":"pass1"}"#).await;
    let (status, json) = ctx.post("/auth/register", r#"{"username":"bob","password":"pass2"}"#).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(json["error"].as_str().unwrap().contains("已存在"));
}

#[tokio::test]
async fn login_with_correct_password_returns_token() {
    let ctx = TestCtx::new().await;
    ctx.post("/auth/register", r#"{"username":"charlie","password":"mypass"}"#).await;
    let (status, json) = ctx.post("/auth/login", r#"{"username":"charlie","password":"mypass"}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert!(json["token"].is_string());
}

#[tokio::test]
async fn login_wrong_password_returns_401() {
    let ctx = TestCtx::new().await;
    ctx.post("/auth/register", r#"{"username":"dave","password":"right"}"#).await;
    let (status, json) = ctx.post("/auth/login", r#"{"username":"dave","password":"wrong1"}"#).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json["error"].as_str().unwrap().contains("用户名或密码错误"));
}

#[tokio::test]
async fn login_nonexistent_user_returns_401() {
    let ctx = TestCtx::new().await;
    let (status, json) = ctx.post("/auth/login", r#"{"username":"ghost","password":"boo12"}"#).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json["error"].as_str().unwrap().contains("用户名或密码错误"));
}

#[tokio::test]
async fn health_check_returns_ok_with_db_true() {
    let ctx = TestCtx::new().await;
    let req = Request::builder().method("GET").uri("/health").body(Body::empty()).unwrap();
    let res = ctx.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let json: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["db"], true);
}
