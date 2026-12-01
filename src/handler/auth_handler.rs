//! 认证 Handler — 注册与登录
//!
//! 路由：POST /api/v1/auth/register, POST /api/v1/auth/login
//! 参考: blueprints/50-认证与安全/15-认证与安全.md, blueprints/00-总览/52-MVP最小可运行计划.md

use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::util::ApiResult;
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

/// POST /api/v1/auth/register
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let result = state
        .auth_service
        .register(&req.username, &req.password)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "token": result.token,
            "username": result.username,
        })),
    ))
}

/// POST /api/v1/auth/login
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let result = state
        .auth_service
        .login(&req.username, &req.password)
        .await?;

    Ok((
        StatusCode::OK,
        Json(json!({
            "token": result.token,
            "username": result.username,
        })),
    ))
}
