//! Book 仓储 trait（Port）
//!
//! 参考: clean-axum 的 Ports 模式

use async_trait::async_trait;
use crate::domain::Book;
use crate::util::AppError;

#[async_trait]
pub trait BookRepo: Send + Sync {
    /// 分页获取书籍列表
    async fn list(&self, offset: i64, limit: i64) -> Result<(Vec<Book>, i64), AppError>;
    /// 按 ID 获取书籍
    async fn find_by_id(&self, id: i64) -> Result<Option<Book>, AppError>;
    /// 创建书籍
    async fn create(&self, book: &Book) -> Result<Book, AppError>;
    /// 更新书籍元数据
    async fn update(&self, book: &Book) -> Result<Book, AppError>;
    /// 删除书籍
    async fn delete(&self, id: i64) -> Result<(), AppError>;
    /// 搜索书籍（按标题/作者）
    async fn search(&self, query: &str, offset: i64, limit: i64) -> Result<(Vec<Book>, i64), AppError>;
}
