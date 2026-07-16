//! 认证 Handler — 注册与登录
//!
//! 参考: 52-MVP 阶段 3
//!       reference/reference-code/error_handling.rs（两级错误处理）

use axum::{extract::State, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::domain::User;
use crate::middleware::ApiError;
use crate::repository::UserRepo;
use crate::util::AppError;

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

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub username: String,
}

/// POST /auth/register
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let user_repo: Arc<dyn UserRepo> = state.user_repo.clone();

    // 检查用户名是否已存在
    if user_repo.find_by_username(&req.username).await?.is_some() {
        return Err(AppError::Conflict(format!("用户名已存在: {}", req.username)).into());
    }

    // 哈希密码
    let hash = bcrypt::hash(&req.password, 4).map_err(|e| AppError::Internal(e.to_string()))?;

    let user = User::new(req.username.clone(), hash);
    let created = user_repo.create(&user).await?;

    // 签发 JWT
    let token = crate::util::jwt::sign(&created.username, &created.role)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok((StatusCode::CREATED, Json(json!({
        "token": token,
        "username": created.username,
    }))))
}

/// POST /auth/login
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let user_repo: Arc<dyn UserRepo> = state.user_repo.clone();

    let user = user_repo
        .find_by_username(&req.username)
        .await?
        .ok_or_else(|| AppError::NotFound("用户名或密码错误".into()))?;

    let valid = bcrypt::verify(&req.password, &user.password_hash)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    if !valid {
        return Err(AppError::NotFound("用户名或密码错误".into()).into());
    }

    let token = crate::util::jwt::sign(&user.username, &user.role)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok((StatusCode::OK, Json(json!({
        "token": token,
        "username": user.username,
    }))))
}
