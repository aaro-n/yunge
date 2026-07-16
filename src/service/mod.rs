//! 应用服务层 — 业务编排
//!
//! 阶段 2: AuthService
//! 阶段 3: 保持 AuthService（直接由 handler 调用 repository，AuthService 供后续复用）

pub mod auth_service;
#[allow(unused_imports)]
pub use auth_service::AuthService;

