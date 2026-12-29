//! 参考模式：RFC 9457 Problem Details 错误映射（5xx 脱敏）
//!
//! - **来源**: https://github.com/microsoft/task-list.rs
//!   - `api/src/error.rs`（`ApiError` / `ProblemDetails` / `IntoResponse`，L1-61）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`error.rs`）、`43-错误处理策略.md`
//!   （`55` D-41：`application/problem+json`）
//! - **适配说明**: 原项目用 `ApplicationError` 分层；云阁保留单一 `AppError`，在
//!   `IntoResponse` 内映射状态码并脱敏 5xx。`detail` 仅给客户端可公开的信息；
//!   内部错误链只进日志（`tracing::error!`），不要拼进响应体。
//!
//! 注意：RFC 9457 的 `type` 使用稳定 URI（默认 `about:blank`）；云阁可逐步为
//! 常用错误定义 `https://yunge.example/problems/<code>`，但不得改变既有 `status` 语义。

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use thiserror::Error;

/// 统一业务/系统错误。生产代码按 `79` 放在 `src/base/error.rs`。
#[derive(Debug, Error)]
pub enum AppError {
    #[error("invalid request")]
    Validation(String),
    #[error("resource not found")]
    NotFound,
    #[error("conflict")]
    Conflict(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("database error")]
    Database(#[from] sqlx::Error),
    #[error("internal error")]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::Validation(msg.into())
    }

    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::Conflict(msg.into())
    }

    fn status(&self) -> StatusCode {
        match self {
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Database(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// 客户端可见的 detail：只对 4xx 暴露具体原因；5xx 一律 None（脱敏）。
    fn public_detail(&self) -> Option<String> {
        match self {
            Self::Validation(msg) | Self::Conflict(msg) => Some(msg.clone()),
            Self::NotFound | Self::Unauthorized | Self::Database(_) | Self::Internal(_) => None,
        }
    }
}

#[derive(Debug, Serialize)]
struct ProblemDetails {
    #[serde(rename = "type")]
    type_uri: &'static str,
    title: &'static str,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();

        // 5xx 记录完整内部错误链，响应只给通用信息。
        if status.is_server_error() {
            tracing::error!(error = ?self, "request failed with server error");
        }

        let title = status.canonical_reason().unwrap_or("Error");
        let body = ProblemDetails {
            type_uri: "about:blank",
            title,
            status: status.as_u16(),
            detail: self.public_detail(),
        };

        let mut response = (status, Json(body)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}
