//! 参考模式：Axum 认证 Extractor（Header 解析 → 验签 → UserContext）
//!
//! - **来源**: https://github.com/launchbadge/realworld-axum-sqlx
//!   - `src/http/extractor.rs`（`AuthUser` / `MaybeAuthUser` / `from_authorization`，L1-130）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`auth.rs`）与 §2.1a（`middleware.rs`）、
//!   `55` D-06/D-04、`15-认证与安全.md`
//! - **适配说明**: 原项目用旧 `jwt` crate + `FromRequest` + `Extension<ApiContext>`；
//!   云阁改为 Axum 0.8 的 `FromRequestParts<AppState>` + `jsonwebtoken`，
//!   失败统一返回 `AppError`（RFC 9457）。业务 handler 只消费 `UserContext`，
//!   不直接读 `Authorization` 或解码 JWT（`55` D-53 / `79` §2.1）。
//!
//! 注意：`UserContext` 属于 `base/auth.rs`；本文件展示 `api/middleware.rs` 中的提取逻辑。
//! `MaybeAuthUser` 的语义是「无 Header → None；有 Header 但无效 → 401」，
//! 不要用 `Option<AuthUser>` 直接代替（会把解析错误也吞成 None）。

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::base::auth::UserContext;
use crate::base::error::AppError;
use crate::AppState;

const BEARER_PREFIX: &str = "Bearer ";

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: Uuid,
    uid: i64,
    exp: usize,
}

#[derive(Error, Debug)]
enum AuthError {
    #[error("missing or malformed Authorization header")]
    Malformed,
    #[error("invalid token")]
    Invalid,
}

impl From<AuthError> for AppError {
    fn from(_: AuthError) -> Self {
        // 不把内部验签细节返回给客户端；统一 401。
        AppError::Unauthorized
    }
}

/// 强制登录：handler 参数写 `user: UserContext` 即可获得已验签身份。
impl FromRequestParts<AppState> for UserContext {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(AuthError::Malformed)?;
        let token = header
            .strip_prefix(BEARER_PREFIX)
            .ok_or(AuthError::Malformed)?;

        let validation = Validation::new(jsonwebtoken::Algorithm::HS256);
        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(state.config.jwt_secret.expose().as_bytes()),
            &validation,
        )
        .map_err(|_| AuthError::Invalid)?;

        Ok(UserContext {
            user_id: data.claims.uid,
        })
    }
}

// 可选登录：仅用于允许匿名的路由（云阁 P0 基本不需要，保留作参考）。
// pub struct MaybeUserContext(pub Option<UserContext>);
//
// 实现要点：无 Authorization 头 → Ok(None)；有头但校验失败 → Err(AppError::Unauthorized)，
// 不能吞成 None（来源项目明确注释了这一点）。

#[allow(dead_code)]
struct _ClaimsNote {
    // sub 用于可追溯标识；云阁 P0 以 uid/user_id 为准（55 D-06）。
    _sub: Uuid,
}
