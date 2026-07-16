//! 中间件模块
//!
//! 阶段 3: error.rs — ApiError 全局错误处理层
//! 参考: clean-axum 两级错误处理

pub mod error;
pub use error::ApiError;

