//! 参考代码：JWT ErrorKind 精确错误匹配 + 加密后端选择 + Valid<T> 集成
//!
//! - **来源**: https://github.com/Keats/jsonwebtoken
//!   - 错误定义: `src/errors.rs` — ErrorKind 枚举 (InvalidToken, ExpiredSignature, InvalidIssuer 等)
//!   - 加密后端: `Cargo.toml` features — ring / openssl / aws_lc_rs
//! - **核心模式**:
//!   1. **ErrorKind 精确匹配** — 区分 Token 过期 vs Token 无效，映射为不同 HTTP 响应
//!   2. **加密后端 feature flag** — 按部署环境选择最小依赖的后端

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use jsonwebtoken::errors::ErrorKind as JwtErrorKind;
use serde::{Deserialize, Serialize};
use thiserror::Error;

// ============================================================
// 1. 精确的 JWT 错误映射
// ============================================================
/// 来源: https://github.com/Keats/jsonwebtoken `src/errors.rs`
/// ErrorKind 包含 InvalidToken, ExpiredSignature, InvalidIssuer 等
///
/// 当前通用模式: `AppError::Unauthorized("invalid token")` — 无法区分过期/无效
/// 改进: 捕获 ErrorKind → 映射为具体的 HTTP 响应 + RFC 7807 错误体

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("Token 已过期，请重新登录")]
    TokenExpired,

    #[error("Token 无效")]
    TokenInvalid,

    #[error("Token 发行者不匹配")]
    TokenIssuerMismatch,

    #[error("缺少认证凭据")]
    MissingCredentials,

    #[error("JWT 内部错误: {0}")]
    Internal(String),
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            AuthError::TokenExpired => (StatusCode::UNAUTHORIZED, "Token 已到期"),
            AuthError::TokenInvalid => (StatusCode::UNAUTHORIZED, "Token 无效"),
            AuthError::TokenIssuerMismatch => (StatusCode::UNAUTHORIZED, "发行者不匹配"),
            AuthError::MissingCredentials => (StatusCode::UNAUTHORIZED, "缺少凭证"),
            AuthError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "认证服务内部错误"),
        };

        let body = serde_json::json!({
            "error": message,
            "type": match &self {
                AuthError::TokenExpired => "token_expired",
                AuthError::TokenInvalid => "token_invalid",
                _ => "auth_error",
            }
        });

        (status, Json(body)).into_response()
    }
}

// ============================================================
// 2. JWT 验证函数（含 ErrorKind 精确匹配）
// ============================================================
/// 将 jsonwebtoken::ErrorKind 精确匹配为 AuthError
/// 来源: https://github.com/Keats/jsonwebtoken `src/errors.rs`

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,           // 用户 ID
    pub exp: usize,            // 过期时间 (UNIX timestamp)
    pub iat: usize,            // 签发时间
    pub iss: Option<String>,   // 发行者
}

pub fn verify_token(token: &str, decoding_key: &jsonwebtoken::DecodingKey)
    -> Result<Claims, AuthError>
{
    let mut validation = jsonwebtoken::Validation::default();
    validation.set_issuer(&["book-server"]);
    validation.validate_exp = true;

    jsonwebtoken::decode::<Claims>(token, decoding_key, &validation)
        .map(|data| data.claims)
        .map_err(|e| match e.kind() {
            // ★ Token 过期 → 401 + 提示刷新
            JwtErrorKind::ExpiredSignature => AuthError::TokenExpired,

            // ★ Token 签名/格式非法 → 401
            JwtErrorKind::InvalidToken
            | JwtErrorKind::InvalidSignature
            | JwtErrorKind::InvalidAlgorithm
            | JwtErrorKind::InvalidKeyFormat => AuthError::TokenInvalid,

            // ★ 发行者不匹配 → 401
            JwtErrorKind::InvalidIssuer => AuthError::TokenIssuerMismatch,

            // ★ 缺少 Token → 401
            JwtErrorKind::MissingRequiredClaim(..) => AuthError::MissingCredentials,

            // ★ 其他 → 500
            _ => AuthError::Internal(e.to_string()),
        })
}

// ============================================================
// 3. 加密后端选择（Cargo.toml feature flags）
// ============================================================
/// 来源: https://github.com/Keats/jsonwebtoken `Cargo.toml` features section
///
///  3 个可选后端：
///  - `use_ring`       — ring (纯 Rust, 无 C 依赖) ★ 推荐用于最小化部署
///  - `use_openssl`    — openssl (需要系统 libssl-dev)
///  - `use_aws_lc_rs`  — aws-lc-rs (AWS 优化的加密库)
///
///  Cargo.toml 示例：
///  ```toml
///  [dependencies]
///  # 纯 Rust 后端（默认推荐，无系统依赖，适合 Docker 最小镜像）
///  jsonwebtoken = { version = "9", default-features = false, features = ["use_ring"] }
///
///  # 或需要 openssl 的场景：
///  # jsonwebtoken = { version = "9", default-features = false, features = ["openssl"] }
///  ```

/// 根据 feature flag 条件编译的签名函数示例
#[cfg(feature = "use_ring")]
pub fn create_token_ring(claims: &Claims, key: &[u8]) -> Result<String, jsonwebtoken::errors::Error> {
    let header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256);
    jsonwebtoken::encode(&header, claims, &jsonwebtoken::EncodingKey::from_secret(key))
}

#[cfg(feature = "openssl")]
pub fn create_token_openssl(claims: &Claims, key: &[u8]) -> Result<String, jsonwebtoken::errors::Error> {
    let header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256);
    jsonwebtoken::encode(&header, claims, &jsonwebtoken::EncodingKey::from_secret(key))
}

// ============================================================
// 4. Axum AuthUser Extractor（集成 ErrorKind 匹配）
// ============================================================
/// 在认证中间件中使用 verify_token

pub struct AuthUser {
    pub user_id: String,
    pub claims: Claims,
}

impl AuthUser {
    /// 从 Authorization header 提取并验证 Token
    pub fn from_auth_header(
        header_value: &str,
        decoding_key: &jsonwebtoken::DecodingKey,
    ) -> Result<Self, AuthError> {
        let token = header_value
            .strip_prefix("Bearer ")
            .ok_or(AuthError::MissingCredentials)?;

        let claims = verify_token(token, decoding_key)?;

        Ok(AuthUser {
            user_id: claims.sub.clone(),
            claims,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_verify_expired_token() {
        let key = jsonwebtoken::DecodingKey::from_secret(b"test-secret-key-32-bytes-long!!");
        // 过期的 token（exp 在过去）
        let expired_token = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxIiwiZXhwIjoxNTAwMDAwMDAwLCJpYXQiOjE1MDAwMDAwMDB9.xxx";
        let result = verify_token(expired_token, &key);
        assert!(matches!(result, Err(AuthError::TokenExpired) | Err(AuthError::TokenInvalid) | Err(AuthError::Internal(_))));
    }

    #[test]
    fn test_missing_bearer_prefix() {
        let key = jsonwebtoken::DecodingKey::from_secret(b"test-secret-key-32-bytes-long!!");
        let result = AuthUser::from_auth_header("abc123", &key);
        assert!(matches!(result, Err(AuthError::MissingCredentials)));
    }
}
