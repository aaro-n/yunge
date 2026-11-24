//! 中间件模块
//!
//! auth.rs — JWT 认证中间件：校验 Bearer Token 并注入 `Claims`
//!
//! 错误响应统一由 `crate::util::AppError` 产出，本模块不再手写 JSON。

pub mod auth;
pub use auth::require_auth;

