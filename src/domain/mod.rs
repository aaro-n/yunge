//! 领域核心 — 实体、值对象、业务规则
//!
//! 阶段 2: User 实体（参考 Komga Auditable 模式）
//! Phase 2: Book 实体
//! 参考: reference/reference-code/domain_models_komga.rs

pub mod book;
pub mod user;
pub use book::Book;
pub use user::User;
