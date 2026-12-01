//! 统一应用错误类型 —— 全站唯一错误响应出口
//!
//! 设计要点：
//!   * 只有 `AppError` 实现 `IntoResponse`，Handler / Middleware 全部返回它，
//!     避免出现两套 `{"error": ...}` 结构；
//!   * 5xx 一律对外脱敏，细节只写日志；
//!   * `type` 是稳定的机器可读 slug，前端可据此做兜底（如 unauthorized → 登出）。
//!
//! 参考: blueprints/10-架构/43-错误处理策略.md

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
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

/// Handler 层的便捷返回类型
pub type ApiResult<T> = Result<T, AppError>;

impl AppError {
    /// 稳定的机器可读错误码（前端用于分支处理）
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::InvalidInput(_) | Self::InvalidFile(_) => "invalid_request",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::RateLimit(_) => "rate_limit",
            _ => "internal_error",
        }
    }

    /// HTTP 状态码
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::InvalidInput(_) | Self::InvalidFile(_) => StatusCode::BAD_REQUEST,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::RateLimit(_) => StatusCode::TOO_MANY_REQUESTS,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// 对外可见的消息：4xx 原样返回，5xx 一律脱敏
    fn public_message(&self) -> String {
        match self {
            Self::Unauthorized(m)
            | Self::Forbidden(m)
            | Self::InvalidInput(m)
            | Self::InvalidFile(m)
            | Self::NotFound(m)
            | Self::Conflict(m)
            | Self::RateLimit(m) => m.clone(),
            Self::Database(_) => "数据库错误".into(),
            Self::Cache(_) | Self::Storage(_) | Self::Search(_) => "服务暂不可用".into(),
            Self::PdfProcessing(_) | Self::EpubProcessing(_) | Self::Serde(_) => {
                "服务器内部错误".into()
            }
            Self::Config(_) | Self::Internal(_) => "内部服务器错误".into(),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();

        if status.is_server_error() {
            // 只为 5xx 记录完整错误链，4xx 属于正常业务流
            tracing::error!(error = %self, kind = self.kind(), "请求处理失败");
        }

        let body = json!({
            "error": self.public_message(),
            "type": self.kind(),
            "status": status.as_u16(),
        });

        (status, Json(body)).into_response()
    }
}
