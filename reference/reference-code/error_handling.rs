//! 参考代码：两级错误处理
//!
//! > ⚠️ **历史方案（已被取代）**：`55` D-41 / `79` 已定单一 `AppError` + RFC 9457；
//! > 请使用 `rfc7807_error_mapping.rs`。本文件仅保留为决策史，不要照此实现。
//!
//! - **对齐**: 本代码是对 `kigawas/clean-axum` 项目中错误处理模式的 Rust 实现。
//!   - **源项目路径**: `/home/li/book/reference/projects/workspace/clean-axum/`
//!   - **核心思想**: 将业务逻辑错误 (`app::Error`) 与 API 表现层错误 (`api::Error`) 分离。
//!   - **本项目适配**: 使用 `thiserror` 来定义 `ServiceError` 和 `ApiError`，并为 `ApiError` 实现 `axum::response::IntoResponse`，将其无缝集成到 Axum 的响应流程中。
//!
//! - **目的**:
//!   - `ServiceError` 只关心业务，不依赖 `axum`，易于测试和在非 Web 环境（如 CLI）中复用。
//!   - `ApiError` 负责将 `ServiceError` 转换为对用户友好的、符合 RFC 7807 规范的 HTTP 响应。

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;

// --- 1. 业务层错误 (`book-server-service`) ---
// 这个枚举只应在 service 和 infra crate 中使用。
// 它不依赖任何 Web 框架。

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("认证失败: 无效的凭证")]
    InvalidCredentials,

    #[error("资源未找到: {resource}[id={id}]")]
    NotFound { resource: String, id: String },

    #[error("数据库操作失败")]
    DatabaseError(#[from] sqlx::Error),
    // ... 其他业务相关的错误
}

// --- 2. API表现层错误 (`book-server-api`) ---
// 这个枚举是唯一实现了 IntoResponse 的错误类型。

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("服务内部错误")]
    ServiceError(#[from] ServiceError),
    // ... 其他仅与 API 相关的错误，如请求解析失败
}

// --- 3. 错误转换与响应生成 (`book-server-api`) ---

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error_message) = match self {
            ApiError::ServiceError(ServiceError::InvalidCredentials) => {
                (StatusCode::UNAUTHORIZED, self.to_string())
            }
            ApiError::ServiceError(ServiceError::NotFound { .. }) => {
                (StatusCode::NOT_FOUND, self.to_string())
            }
            // 将所有其他业务错误和数据库错误映射为 500
            ApiError::ServiceError(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "内部服务器错误".to_string(),
            ),
        };

        // 遵循 RFC 7807 错误格式
        let body = Json(json!({
            "type": format!("https://example.com/errors/{}", status.as_u16()),
            "title": status.canonical_reason().unwrap_or("Error").to_string(),
            "status": status.as_u16(),
            "detail": error_message,
        }));

        (status, body).into_response()
    }
}

/*
--- 使用示例 ---

// 在 Service 层:
async fn get_book_by_id(pool: &PgPool, id: i64) -> Result<Book, ServiceError> {
    sqlx::query_as("SELECT * FROM books WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| ServiceError::NotFound { resource: "Book".to_string(), id: id.to_string() })
}

// 在 Handler (API) 层:
async fn get_book_handler(State(pool): State<PgPool>, Path(id): Path<i64>) -> Result<Json<Book>, ApiError> {
    let book = get_book_by_id(&pool, id).await?; // `?` 操作符会自动通过 `From` trait 将 `ServiceError` 转换为 `ApiError`
    Ok(Json(book))
}
*/
