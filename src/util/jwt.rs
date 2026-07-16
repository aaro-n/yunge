//! JWT 签发与验证工具
//!
//! 阶段 3: HS256 临时密钥（Phase 2 改为从配置读取 RS256 密钥对）
//! 参考: reference/reference-code/jwt_error_kind_match.rs

use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

/// 临时密钥（阶段 3 硬编码，Phase 2 移到 AppConfig）
const JWT_SECRET: &[u8] = b"book-server-dev-secret-change-me-in-production";

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,   // username
    pub role: String,  // "user" | "admin"
    pub exp: usize,    // expiry timestamp
}

/// 签发 JWT Token
pub fn sign(username: &str, role: &str) -> Result<String, jsonwebtoken::errors::Error> {
    let exp = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::hours(24))
        .unwrap()
        .timestamp() as usize;

    let claims = Claims {
        sub: username.into(),
        role: role.into(),
        exp,
    };

    encode(&Header::default(), &claims, &EncodingKey::from_secret(JWT_SECRET))
}

/// 验证 JWT Token
pub fn verify(token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(JWT_SECRET),
        &Validation::default(),
    )
    .map(|data| data.claims)
}
