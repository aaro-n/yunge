//! 中间件模块
//!
//! error.rs — ApiError 全局错误处理层
//! auth.rs  — JWT 认证中间件（Phase 2）
//! 参考: clean-axum 两级错误处理

pub mod error;
pub mod auth;
pub use error::ApiError;
pub use auth::require_auth;

