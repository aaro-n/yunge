//! 应用服务层 — 业务编排
//!
//! 阶段 3: AuthService（注册/登录 + Argon2id + JWT）
//! Phase 2: BookService（书籍 CRUD 编排）

pub mod auth_service;
pub mod book_service;
pub use auth_service::AuthService;
pub use book_service::BookService;
