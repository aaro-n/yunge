//! JWT 签发与验证工具
//!
//! 密钥从 AppConfig 传入，不再硬编码。
//! Claims 中同时携带 `uid`（主键）与 `sub`（用户名）：
//! 数据隔离必须依赖不可变的 `uid`，而不是可被重命名的用户名。
//!
//! 参考: blueprints/50-认证与安全/15-认证与安全.md, reference/reference-code/jwt_error_kind_match.rs

use jsonwebtoken::errors::ErrorKind as JwtErrorKind;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

/// Token 有效期（小时）
const TOKEN_TTL_HOURS: i64 = 24;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// 用户名（展示用）
    pub sub: String,
    /// 用户主键 —— 仓储层过滤依据
    pub uid: i64,
    /// "user" | "admin"
    pub role: String,
    /// 签发时间（Unix 秒）
    pub iat: usize,
    /// 过期时间（Unix 秒）
    pub exp: usize,
}

/// 签发 JWT Token
pub fn sign(
    user_id: i64,
    username: &str,
    role: &str,
    secret: &str,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = chrono::Utc::now();
    let exp = now
        .checked_add_signed(chrono::Duration::hours(TOKEN_TTL_HOURS))
        // 极不可能的分支：24h 后的时间戳溢出
        .unwrap_or(now)
        .timestamp() as usize;

    let claims = Claims {
        sub: username.into(),
        uid: user_id,
        role: role.into(),
        iat: now.timestamp() as usize,
        exp,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
}

/// 验证 JWT Token，返回精确错误类型
pub fn verify(token: &str, secret: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    let mut validation = Validation::default();
    validation.set_required_spec_claims(&["exp", "sub"]);
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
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
        _ => "Token 验证失败".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret";

    #[test]
    fn sign_and_verify_roundtrip() {
        let token = sign(42, "alice", "user", SECRET).expect("sign");
        let claims = verify(&token, SECRET).expect("verify");
        assert_eq!(claims.uid, 42);
        assert_eq!(claims.sub, "alice");
        assert_eq!(claims.role, "user");
    }

    #[test]
    fn wrong_secret_is_rejected() {
        let token = sign(1, "bob", "user", SECRET).expect("sign");
        assert!(verify(&token, "another-secret").is_err());
    }
}
