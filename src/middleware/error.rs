//! 全局错误处理中间件 — AppError → HTTP Response
//!
//! 参考: clean-axum 两级错误处理模式
//!       reference/reference-code/error_handling.rs
//!       reference/comparisons/error-handling-comparison.md

use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

/// API 错误响应体（RFC 7807 简化版）
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

impl From<crate::util::AppError> for ApiError {
    fn from(e: crate::util::AppError) -> Self {
        use crate::util::AppError;
        let (status, message) = match &e {
            AppError::Config(m) => (StatusCode::INTERNAL_SERVER_ERROR, m.clone()),
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "内部服务器错误".into()),
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, m.clone()),
            AppError::Conflict(m) => (StatusCode::CONFLICT, m.clone()),
        };
        ApiError { status, message }
    }
}
