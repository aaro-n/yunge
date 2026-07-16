//! JWT 认证中间件
//!
//! 提取 Bearer Token → 验证 JWT → 注入 Claims
//! 参考: 15-认证与安全.md, reference/reference-code/jwt_error_kind_match.rs

use axum::{
    body::Body,
    extract::State,
    http::{header, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Json, Response},
};
use serde_json::json;

use crate::util::jwt;
use crate::AppState;

/// 认证中间件：验证 Bearer Token 并将 Claims 注入 request extensions
pub async fn require_auth(
    State(state): State<AppState>,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response, Response> {
    // 提取 Authorization header
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let token = match auth_header {
        Some(t) => t,
        None => return Err(unauthorized("缺少认证凭据，请先登录")),
    };

    // 验证 JWT
    match jwt::verify(token, &state.config.jwt_secret) {
        Ok(claims) => {
            req.extensions_mut().insert(claims);
            Ok(next.run(req).await)
        }
        Err(e) => {
            let msg = jwt::jwt_error_message(&e);
            tracing::warn!(error = %e, "JWT 验证失败");
            Err(unauthorized(&msg))
        }
    }
}

fn unauthorized(msg: &str) -> Response {
    let body = json!({ "error": msg, "type": "unauthorized" });
    (StatusCode::UNAUTHORIZED, Json(body)).into_response()
}
