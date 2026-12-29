# 代码溯源与实现对比：两级错误处理（历史方案）

> ⚠️ **历史记录**：`55` D-41 / `79` 已定单一 `AppError` + RFC 9457；本文所述“两级错误处理”已被取代。现行参考代码见 [`../reference-code/rfc7807_error_mapping.rs`](../reference-code/rfc7807_error_mapping.rs)，本文仅保留为决策过程记录，不得作为实现依据。

本文件旨在说明本项目采纳的“两级错误处理”模式，并将其与原始灵感来源 `clean-axum` 的设计思想进行对比。

- **源项目**: `kigawas/clean-axum`
- **源文件**: `/home/li/book/reference/projects/workspace/clean-axum/` (注意：在最终审查时源文件已无法定位，以下为根据蓝图和记忆还原的核心设计)
- **本项目实现**: [`../reference-code/error_handling.rs`](../reference-code/error_handling.rs)

---

## 1. 核心思想

将应用程序的错误分为两个层次：
1.  **业务层错误 (`ServiceError`)**: 只关心业务逻辑失败的原因（如“找不到用户”、“无效的密码”），不应包含任何 HTTP 或 Web 框架的细节。
2.  **表现层错误 (`ApiError`)**: 负责捕获 `ServiceError`，并将其转换为对用户友好的、符合 HTTP 规范（如 RFC 7807）的响应。

这种分离使得业务逻辑代码更加纯净、可测试，并且可以被不同的表现层（如 Web API, gRPC, CLI）复用。

---

## 2. 原始参考 (`clean-axum` 的设计模式)

尽管无法展示原始代码，但其核心设计模式是清晰的：

1.  在 `app` (业务) crate 中，定义一个 `enum AppError`。
2.  在 `api` (表现) crate 中，定义一个 `enum ApiError`。
3.  `ApiError` 实现 `axum::response::IntoResponse` trait，这是将错误转换为 HTTP 响应的关键。
4.  实现 `impl From<AppError> for ApiError`，使得在 handler 中使用 `?` 操作符时，业务错误可以被自动提升为 API 错误。

---

## 3. 本项目 Rust 实现

本项目完整地采纳并实现了上述设计模式，并使用 `thiserror` crate 来简化错误类型的定义。

```rust
// Filename: src-rust-reference-code/error_handling.rs

//! 参考代码：两级错误处理
//!
//! - **对齐**: 本代码是对 `kigawas/clean-axum` 项目中错误处理模式的 Rust 实现。
// ... (完整的参考代码)
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;


// --- 1. 业务层错误 (`book-server-service`) ---
#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("认证失败: 无效的凭证")]
    InvalidCredentials,

    #[error("资源未找到: {resource}[id={id}]")]
    NotFound { resource: String, id: String },
    
    // ...
}

// --- 2. API表现层错误 (`book-server-api`) ---
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("服务内部错误")]
    ServiceError(#[from] ServiceError), // <-- 关键的 `From` 实现
    // ...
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
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "内部服务器错误".to_string(),
            ),
        };
        
        // ... 构造 RFC 7807 响应体 ...

        (status, body).into_response()
    }
}
```

**对比总结**:
- 本项目的实现忠实地再现了 `clean-axum` 的核心分层思想。
- 通过使用 `thiserror` 的 `#[from]` 宏，我们进一步简化了从 `ServiceError`到 `ApiError` 的转换，使其更加自动化和符合人体工程学。
