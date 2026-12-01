//! User 仓储 trait（Port）
//!
//! 参考: 52-MVP 阶段 2, clean-axum 的 Ports 模式

use crate::domain::User;
use crate::util::AppError;
use async_trait::async_trait;

#[async_trait]
pub trait UserRepo: Send + Sync {
    async fn find_by_username(&self, username: &str) -> Result<Option<User>, AppError>;
    async fn find_by_id(&self, id: i64) -> Result<Option<User>, AppError>;
    async fn create(&self, user: &User) -> Result<User, AppError>;
}
