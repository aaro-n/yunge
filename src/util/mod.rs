//! 工具模块 — 通用错误类型 + JWT
//!
//! 参考: 52-MVP最小可运行计划.md §四

pub mod errors;
pub mod jwt;
pub use errors::{ApiResult, AppError};
