//! 数据访问层 — Repository trait 定义 + 实现
//!
//! 分层约定：trait（Port）定义在 `*_repo.rs`，适配器（Adapter）在 `sqlite_*_repo.rs`。
//! 参考: clean-axum 的 Ports & Adapters 模式

pub mod user_repo;
pub mod sqlite_user_repo;
pub mod book_repo;
pub mod sqlite_book_repo;
pub use user_repo::UserRepo;
pub use sqlite_user_repo::SqliteUserRepo;
pub use book_repo::BookRepo;
pub use sqlite_book_repo::SqliteBookRepo;

