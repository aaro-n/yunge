//! JWT 认证中间件
//!
//! 提取 Bearer Token → 验证 JWT → 将 `Claims` 注入 request extensions。
//! 下游 Handler 通过 `Extension<Claims>` 读取 `claims.uid` 做数据隔离。
//!
//! 参考: blueprints/50-认证与安全/15-认证与安全.md, reference/reference-code/jwt_error_kind_match.rs

use axum::{
    body::Body,
    extract::State,
    http::{header, Request},
    middleware::Next,
    response::Response,
};

use crate::util::jwt;
use crate::util::AppError;
use crate::AppState;

/// 认证中间件：验证 Bearer Token 并将 Claims 注入 request extensions
pub async fn require_auth(
    State(state): State<AppState>,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(|| AppError::Unauthorized("缺少认证凭据，请先登录".into()))?;

    match jwt::verify(token, &state.config.jwt_secret) {
        Ok(claims) => {
            req.extensions_mut().insert(claims);
            Ok(next.run(req).await)
        }
        Err(e) => {
            tracing::warn!(error = %e, "JWT 验证失败");
            Err(AppError::Unauthorized(jwt::jwt_error_message(&e)))
        }
    }
}
