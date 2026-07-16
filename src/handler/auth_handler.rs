//! 认证 Handler — 注册与登录
//!
//! 参考: 52-MVP 阶段 3, 15-认证与安全.md
//!       reference/reference-code/error_handling.rs（两级错误处理）

use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::middleware::ApiError;

use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

/// POST /auth/register
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let result = state.auth_service
        .register(&req.username, &req.password)
        .await?;

    Ok((StatusCode::CREATED, Json(json!({
        "token": result.token,
        "username": result.username,
    }))))
}

/// POST /auth/login
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let result = state.auth_service
        .login(&req.username, &req.password)
        .await?;

    Ok((StatusCode::OK, Json(json!({
        "token": result.token,
        "username": result.username,
    }))))
}
