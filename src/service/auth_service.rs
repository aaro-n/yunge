//! 认证服务 — 注册/登录 + bcrypt + JWT 签发
//!
//! 参考: blueprints/50-认证与安全/15-认证与安全.md, reference/reference-code/jwt_error_kind_match.rs

use std::sync::Arc;

use serde::Serialize;

use crate::domain::User;
use crate::repository::UserRepo;
use crate::util::jwt;
use crate::util::AppError;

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
        Self {
            user_repo,
            jwt_secret,
            bcrypt_cost,
        }
    }

    /// 注册新用户
    pub async fn register(&self, username: &str, password: &str) -> Result<AuthResponse, AppError> {
        let username = username.trim();
        if username.is_empty() {
            return Err(AppError::InvalidInput("用户名不能为空".into()));
        }
        if username.chars().count() > 32 {
            return Err(AppError::InvalidInput("用户名最多 32 个字符".into()));
        }
        if password.chars().count() < 8 {
            return Err(AppError::InvalidInput("密码至少 8 位".into()));
        }

        if self.user_repo.find_by_username(username).await?.is_some() {
            return Err(AppError::Conflict(format!("用户名已存在: {username}")));
        }

        // bcrypt 哈希（spawn_blocking 防 Tokio 线程饥饿）
        let cost = self.bcrypt_cost;
        let password_owned = password.to_owned();
        let hash = tokio::task::spawn_blocking(move || bcrypt::hash(&password_owned, cost))
            .await
            .map_err(|e| AppError::Internal(format!("哈希任务失败: {e}")))?
            .map_err(|e| AppError::Internal(format!("密码哈希失败: {e}")))?;

        let user = User::new(username.to_owned(), hash);
        let created = self.user_repo.create(&user).await?;

        let token = jwt::sign(
            created.id,
            &created.username,
            &created.role,
            &self.jwt_secret,
        )
        .map_err(|e| AppError::Internal(format!("JWT 签发失败: {e}")))?;

        Ok(AuthResponse {
            token,
            username: created.username,
        })
    }

    /// 登录
    pub async fn login(&self, username: &str, password: &str) -> Result<AuthResponse, AppError> {
        let user = self
            .user_repo
            .find_by_username(username.trim())
            .await?
            // 用户不存在与密码错误返回同一消息，避免用户名枚举
            .ok_or_else(|| AppError::Unauthorized("用户名或密码错误".into()))?;

        // bcrypt 验证（spawn_blocking）
        let password_owned = password.to_owned();
        let hash_owned = user.password_hash.clone();
        let valid =
            tokio::task::spawn_blocking(move || bcrypt::verify(&password_owned, &hash_owned))
                .await
                .map_err(|e| AppError::Internal(format!("校验任务失败: {e}")))?
                .map_err(|e| AppError::Internal(format!("密码校验失败: {e}")))?;

        if !valid {
            return Err(AppError::Unauthorized("用户名或密码错误".into()));
        }

        let token = jwt::sign(user.id, &user.username, &user.role, &self.jwt_secret)
            .map_err(|e| AppError::Internal(format!("JWT 签发失败: {e}")))?;

        Ok(AuthResponse {
            token,
            username: user.username,
        })
    }
}
