//! 认证集成测试

use axum::body::Body;
use axum::http::StatusCode;

use super::common::TestApp;

#[tokio::test]
async fn register_new_user_returns_201_and_token() {
    let client = TestApp::new().await;
    let (status, json) = client
        .post_json(
            "/api/v1/auth/register",
            serde_json::json!({ "username": "alice", "password": "password123" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(json["token"].is_string());
    assert_eq!(json["username"], "alice");
}

#[tokio::test]
async fn duplicate_register_returns_409() {
    let client = TestApp::new().await;
    client
        .post_json(
            "/api/v1/auth/register",
            serde_json::json!({ "username": "bob", "password": "password123" }),
        )
        .await;
    let (status, json) = client
        .post_json(
            "/api/v1/auth/register",
            serde_json::json!({ "username": "bob", "password": "password456" }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(json["error"]
        .as_str()
        .expect("error msg")
        .contains("已存在"));
    assert_eq!(json["type"], "conflict");
}

#[tokio::test]
async fn weak_password_is_rejected() {
    let client = TestApp::new().await;
    let (status, json) = client
        .post_json(
            "/api/v1/auth/register",
            serde_json::json!({ "username": "weak", "password": "short" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["type"], "invalid_request");
}

#[tokio::test]
async fn login_with_correct_password_returns_token() {
    let client = TestApp::with_user("charlie").await;
    let (status, json) = client
        .post_json(
            "/api/v1/auth/login",
            serde_json::json!({ "username": "charlie", "password": "password123" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(json["token"].is_string());
}

#[tokio::test]
async fn login_wrong_password_returns_401() {
    let client = TestApp::with_user("dave").await;
    let (status, json) = client
        .post_json(
            "/api/v1/auth/login",
            serde_json::json!({ "username": "dave", "password": "wrong-password" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json["error"]
        .as_str()
        .expect("error msg")
        .contains("用户名或密码错误"));
}

#[tokio::test]
async fn login_nonexistent_user_returns_401() {
    let client = TestApp::new().await;
    let (status, json) = client
        .post_json(
            "/api/v1/auth/login",
            serde_json::json!({ "username": "ghost", "password": "password123" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json["error"]
        .as_str()
        .expect("error msg")
        .contains("用户名或密码错误"));
}

#[tokio::test]
async fn health_check_returns_ok_with_db_true() {
    let client = TestApp::new().await;
    let (status, _, bytes) = client
        .raw("GET", "/health", Some(Body::empty()), None, &[])
        .await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(json["status"], "ok");
    assert_eq!(json["db"], true);
}
