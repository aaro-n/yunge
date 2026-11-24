//! Book 仓储 trait（Port）
//!
//! 所有方法都要求 `user_id`：数据隔离是仓储层的第一性约束，
//! 而不是靠 Handler 自觉过滤（否则任何一处漏写都会造成越权）。
//!
//! 参考: clean-axum 的 Ports 模式

use async_trait::async_trait;
use crate::domain::Book;
use crate::util::AppError;

#[async_trait]
pub trait BookRepo: Send + Sync {
    /// 分页获取某用户的书籍列表（按 id 倒序，稳定且不受时间戳格式影响）
    async fn list(
        &self,
        user_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Book>, i64), AppError>;

    /// 按 ID 获取书籍（仅限该用户）
    async fn find_by_id(&self, user_id: i64, id: i64) -> Result<Option<Book>, AppError>;

    /// 创建书籍（user_id 取自 book.user_id）
    async fn create(&self, book: &Book) -> Result<Book, AppError>;

    /// 更新书籍元数据，返回是否命中（false = 不存在或不属于该用户）
    async fn update(&self, book: &Book) -> Result<bool, AppError>;

    /// 删除书籍，返回是否命中（false = 不存在或不属于该用户）
    async fn delete(&self, user_id: i64, id: i64) -> Result<bool, AppError>;

    /// 搜索书籍（按标题/作者，仅限该用户）
    async fn search(
        &self,
        user_id: i64,
        query: &str,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Book>, i64), AppError>;
}

