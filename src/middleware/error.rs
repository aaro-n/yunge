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
        let body = json!({
            "error": self.message,
            "status": self.status.as_u16(),
        });
        (self.status, Json(body)).into_response()
    }
}

impl From<crate::util::AppError> for ApiError {
    fn from(e: crate::util::AppError) -> Self {
        use crate::util::AppError;
        let (status, message) = match &e {
            AppError::Unauthorized(m) => (StatusCode::UNAUTHORIZED, m.clone()),
            AppError::Forbidden(m) => (StatusCode::FORBIDDEN, m.clone()),
            AppError::InvalidInput(m) | AppError::InvalidFile(m) => (StatusCode::BAD_REQUEST, m.clone()),
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, m.clone()),
            AppError::Conflict(m) => (StatusCode::CONFLICT, m.clone()),
            AppError::RateLimit(m) => (StatusCode::TOO_MANY_REQUESTS, m.clone()),
            AppError::Database(_) => (StatusCode::INTERNAL_SERVER_ERROR, "数据库错误".into()),
            AppError::Cache(_) | AppError::Storage(_) | AppError::Search(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "服务暂不可用".into())
            }
            AppError::PdfProcessing(_) | AppError::EpubProcessing(_) | AppError::Serde(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误".into())
            }
            AppError::Config(m) => (StatusCode::INTERNAL_SERVER_ERROR, m.clone()),
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "内部服务器错误".into()),
        };
        ApiError { status, message }
    }
}
