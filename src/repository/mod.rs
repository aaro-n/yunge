//! 数据访问层 — Repository trait 定义 + 实现
//!
//! 阶段 2: UserRepo trait（Port）
//! 阶段 3: PgUserRepo SQLite 实现（Adapter）
//! 参考: clean-axum 的 Ports & Adapters 模式

pub mod user_repo;
pub mod pg_user_repo;
pub use user_repo::UserRepo;
pub use pg_user_repo::PgUserRepo;

