//! JWT 签发与验证工具
//!
//! 密钥从 AppConfig 传入，不再硬编码。
//! 参考: reference/reference-code/jwt_error_kind_match.rs

use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use jsonwebtoken::errors::ErrorKind as JwtErrorKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,   // username
    pub role: String,  // "user" | "admin"
    pub exp: usize,    // expiry timestamp
}

/// 签发 JWT Token
pub fn sign(username: &str, role: &str, secret: &str) -> Result<String, jsonwebtoken::errors::Error> {
    let exp = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::hours(24))
        .map(|t| t.timestamp() as usize)
        .unwrap_or(usize::MAX);  // 极不可能的分支：24h 后的时间戳溢出

    let claims = Claims {
        sub: username.into(),
        role: role.into(),
        exp,
    };

    encode(&Header::default(), &claims, &EncodingKey::from_secret(secret.as_bytes()))
}

/// 验证 JWT Token，返回精确错误类型
pub fn verify(token: &str, secret: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
}

/// 将 JWT 错误映射为用户友好的消息
pub fn jwt_error_message(err: &jsonwebtoken::errors::Error) -> String {
    match err.kind() {
        JwtErrorKind::ExpiredSignature => "Token 已过期，请重新登录".into(),
        JwtErrorKind::InvalidToken
        | JwtErrorKind::InvalidSignature
        | JwtErrorKind::InvalidAlgorithm
        | JwtErrorKind::InvalidKeyFormat => "Token 无效".into(),
        JwtErrorKind::ImmatureSignature => "Token 尚未生效".into(),
        JwtErrorKind::InvalidIssuer => "Token 发行者不匹配".into(),
        _ => format!("Token 验证失败: {err}"),
    }
}
