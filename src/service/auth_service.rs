//! 认证服务 — 注册/登录 + Argon2id + JWT 签发
//!
//! 参考: blueprints/50-认证与安全/15-认证与安全.md（`55` D-51）, reference/reference-code/jwt_error_kind_match.rs

use std::sync::Arc;

use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Algorithm, Argon2, Params, Version,
};
use serde::Serialize;

use crate::config::Argon2Config;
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
    argon2: Argon2Config,
}

impl AuthService {
    pub fn new(user_repo: Arc<dyn UserRepo>, jwt_secret: String, argon2: Argon2Config) -> Self {
        Self {
            user_repo,
            jwt_secret,
            argon2,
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

        // Argon2id 哈希（spawn_blocking 防 Tokio 线程饥饿）
        let argon2_config = self.argon2;
        let password_owned = password.to_owned();
        let hash =
            tokio::task::spawn_blocking(move || hash_password(&password_owned, argon2_config))
                .await
                .map_err(|e| AppError::Internal(format!("哈希任务失败: {e}")))?
                .map_err(AppError::Internal)?;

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

        // Argon2id 验证（spawn_blocking）；校验参数从 PHC 字符串读取
        let password_owned = password.to_owned();
        let hash_owned = user.password_hash.clone();
        let valid =
            tokio::task::spawn_blocking(move || verify_password(&password_owned, &hash_owned))
                .await
                .map_err(|e| AppError::Internal(format!("校验任务失败: {e}")))?
                .map_err(AppError::Internal)?;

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

fn hash_password(password: &str, config: Argon2Config) -> Result<String, String> {
    let params = Params::new(
        config.memory_kib,
        config.iterations,
        config.parallelism,
        None,
    )
    .map_err(|e| format!("Argon2 参数无效: {e}"))?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| format!("密码哈希失败: {e}"))
}

fn verify_password(password: &str, encoded_hash: &str) -> Result<bool, String> {
    let parsed = PasswordHash::new(encoded_hash).map_err(|e| format!("密码哈希格式无效: {e}"))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_hash_uses_phc_and_verifies() {
        let config = Argon2Config {
            memory_kib: 4 * 1024,
            iterations: 1,
            parallelism: 1,
        };
        let hash = hash_password("password123", config).expect("hash");
        assert!(
            hash.starts_with("$argon2id$v=19$"),
            "unexpected hash: {hash}"
        );
        assert_ne!(hash, "password123");
        assert!(verify_password("password123", &hash).expect("verify"));
        assert!(!verify_password("wrong-password", &hash).expect("verify"));
    }
}
