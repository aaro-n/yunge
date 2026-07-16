//! 认证服务 — 注册/登录 + bcrypt + JWT 签发
//!
//! 参考: 15-认证与安全.md, reference/reference-code/jwt_error_kind_match.rs

use std::sync::Arc;
use crate::domain::User;
use crate::repository::UserRepo;
use crate::util::AppError;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub username: String,
}

pub struct AuthService {
    user_repo: Arc<dyn UserRepo>,
    jwt_secret: String,
    bcrypt_cost: u32,
}

impl AuthService {
    pub fn new(user_repo: Arc<dyn UserRepo>, jwt_secret: String, bcrypt_cost: u32) -> Self {
        Self { user_repo, jwt_secret, bcrypt_cost }
    }

    /// 注册新用户
    pub async fn register(
        &self,
        username: &str,
        password: &str,
    ) -> Result<AuthResponse, AppError> {
        if username.trim().is_empty() {
            return Err(AppError::InvalidInput("用户名不能为空".into()));
        }
        if password.len() < 4 {
            return Err(AppError::InvalidInput("密码至少4位".into()));
        }

        if self.user_repo.find_by_username(username).await?.is_some() {
            return Err(AppError::Conflict(format!("用户名已存在: {username}")));
        }

        // bcrypt 哈希（spawn_blocking 防 Tokio 线程饥饿）
        let cost = self.bcrypt_cost;
        let password_owned = password.to_owned();
        let hash = tokio::task::spawn_blocking(move || {
            bcrypt::hash(&password_owned, cost)
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
        .map_err(|e| AppError::Internal(e.to_string()))?;

        let user = User::new(username.to_owned(), hash);
        let created = self.user_repo.create(&user).await?;

        let token = crate::util::jwt::sign(&created.username, &created.role, &self.jwt_secret)
            .map_err(|e| AppError::Internal(format!("JWT 签发失败: {e}")))?;

        Ok(AuthResponse { token, username: created.username })
    }

    /// 登录
    pub async fn login(
        &self,
        username: &str,
        password: &str,
    ) -> Result<AuthResponse, AppError> {
        let user = self.user_repo
            .find_by_username(username)
            .await?
            .ok_or_else(|| AppError::Unauthorized("用户名或密码错误".into()))?;

        // bcrypt 验证（spawn_blocking）
        let password_owned = password.to_owned();
        let hash_owned = user.password_hash.clone();
        let valid = tokio::task::spawn_blocking(move || {
            bcrypt::verify(&password_owned, &hash_owned)
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
        .map_err(|e| AppError::Internal(e.to_string()))?;

        if !valid {
            return Err(AppError::Unauthorized("用户名或密码错误".into()));
        }

        let token = crate::util::jwt::sign(&user.username, &user.role, &self.jwt_secret)
            .map_err(|e| AppError::Internal(format!("JWT 签发失败: {e}")))?;

        Ok(AuthResponse { token, username: user.username })
    }
}
