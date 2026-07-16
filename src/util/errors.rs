//! 统一应用错误类型
//!
//! 参考: 43-错误处理策略.md, reference/reference-code/error_handling.rs
//!       蓝图要求 15+ 变体，覆盖认证/验证/资源/冲突/基础设施

use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    // === 认证与授权 (401/403) ===
    #[error("未认证: {0}")]
    Unauthorized(String),

    #[error("无权限: {0}")]
    Forbidden(String),

    // === 输入验证 (400) ===
    #[error("请求参数错误: {0}")]
    InvalidInput(String),

    #[error("文件无效: {0}")]
    InvalidFile(String),

    // === 资源 (404) ===
    #[error("未找到: {0}")]
    NotFound(String),

    // === 业务冲突 (409) ===
    #[error("冲突: {0}")]
    Conflict(String),

    // === 速率限制 (429) ===
    #[error("请求过于频繁: {0}")]
    RateLimit(String),

    // === 文件处理 (500) ===
    #[error("PDF 处理失败: {0}")]
    PdfProcessing(String),

    #[error("EPUB 处理失败: {0}")]
    EpubProcessing(String),

    // === 基础设施 (500) ===
    #[error("数据库错误")]
    Database(#[from] sqlx::Error),

    #[error("缓存错误: {0}")]
    Cache(String),

    #[error("存储错误: {0}")]
    Storage(String),

    #[error("搜索服务错误: {0}")]
    Search(String),

    #[error("序列化错误")]
    Serde(#[from] serde_json::Error),

    // === 通用 ===
    #[error("配置错误: {0}")]
    Config(String),

    #[error("内部错误: {0}")]
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self {
            AppError::Unauthorized(m) => (StatusCode::UNAUTHORIZED, m.clone()),
            AppError::Forbidden(m) => (StatusCode::FORBIDDEN, m.clone()),
            AppError::InvalidInput(m) => (StatusCode::BAD_REQUEST, m.clone()),
            AppError::InvalidFile(m) => (StatusCode::BAD_REQUEST, m.clone()),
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
            AppError::Config(_) => (StatusCode::INTERNAL_SERVER_ERROR, self.to_string()),
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "内部服务器错误".into()),
        };

        let body = json!({
            "error": msg,
            "type": match status.as_u16() {
                400 => "invalid_request",
                401 => "unauthorized",
                403 => "forbidden",
                404 => "not_found",
                409 => "conflict",
                429 => "rate_limit",
                _ => "internal_error",
            }
        });

        (status, Json(body)).into_response()
    }
}
