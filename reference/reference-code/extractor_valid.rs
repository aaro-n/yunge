//! 参考代码：自定义验证 Extractor
//!
//! - **对齐**: 本代码是对 `kigawas/clean-axum` 项目中自定义 Extractor 的 Rust 实现。
//!   - **源项目路径**: `/home/li/book/reference/projects/workspace/clean-axum/api/src/extractor/valid.rs`
//!   - **核心思想**: 创建一个 Axum Extractor (`Valid<T>`)，在请求进入 handler 之前，自动对请求体进行验证。
//!   - **本项目适配**: 完整复刻了其 `FromRequest` 实现逻辑，使用 `validator` crate 驱动验证，并在验证失败时自动返回 `422 Unprocessable Entity` 响应。
//!
//! - **目的**:
//!   - 使 handler 函数的签名极其干净，无需在函数体内编写重复的验证样板代码。
//!   - 将验证逻辑与业务逻辑完全分离。

use async_trait::async_trait;
use axum::{
    extract::{FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;
use validator::Validate;

/// 自定义 Extractor，用于自动验证请求体
pub struct Valid<T>(pub T);

#[async_trait]
impl<T, S> FromRequest<S> for Valid<T>
where
    T: DeserializeOwned + Validate,
    S: Send + Sync,
    Json<T>: FromRequest<S>,
    // `rejection` 需要是 `Send` 类型
    <Json<T> as FromRequest<S>>::Rejection: Send,
{
    type Rejection = ServerError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        // 首先，使用 axum 内置的 Json extractor 解析请求体
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|rejection| {
                // 如果 JSON 解析失败，转换为我们的自定义错误
                ServerError::AxumJsonRejection(rejection.to_string())
            })?;

        // 然后，对解析出的值进行验证
        value.validate().map_err(|errors| {
            // 如果验证失败，转换为我们的自定义错误
            ServerError::Validation(errors)
        })?;

        // 验证通过，返回值
        Ok(Self(value))
    }
}

/// Extractor 可能产生的错误类型
#[derive(Debug)]
pub enum ServerError {
    Validation(validator::ValidationErrors),
    AxumJsonRejection(String),
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        match self {
            ServerError::Validation(errors) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("输入验证失败: {}", errors),
            )
                .into_response(),
            ServerError::AxumJsonRejection(msg) => (
                StatusCode::BAD_REQUEST,
                format!("无效的请求体: {}", msg),
            )
                .into_response(),
        }
    }
}

/*
--- 使用示例 ---
use validator::Validate;
use serde::Deserialize;

#[derive(Deserialize, Validate)]
pub struct CreateBookDto {
    #[validate(length(min = 1, message = "书名不能为空"))]
    pub title: String,
    #[validate(range(min = 1, message = "页数必须大于0"))]
    pub pages: i32,
}

// 在 Handler (API) 层:
// handler 的签名变得非常干净，`payload` 在进入函数体时已保证是有效的。
async fn create_book_handler(
    Valid(payload): Valid<CreateBookDto> // 使用 Valid extractor
) -> Result<StatusCode, ApiError> {
    // ... 执行业务逻辑 ...
    Ok(StatusCode::CREATED)
}
*/
