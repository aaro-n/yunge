//! 书籍服务 — 业务编排层
//!
//! 参考: blueprints/10-架构/06-Rust项目结构.md §层间数据传输
//!       Handler 不直接调 repository，通过 service 编排；所有方法强制携带 user_id。

use std::sync::Arc;

use serde::Serialize;

use crate::domain::Book;
use crate::repository::BookRepo;
use crate::util::AppError;

#[derive(Debug, Serialize)]
pub struct BookListResponse {
    pub books: Vec<BookResponse>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

/// 对外暴露的书籍 DTO（不暴露内部 file_path，改为提供 /file 端点）
#[derive(Debug, Serialize)]
pub struct BookResponse {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub mime_type: String,
    pub page_count: i32,
    pub cover_path: String,
    pub file_size: i64,
    /// 扩展元数据（写入后可读回，前端依赖此字段）
    pub metadata_json: String,
    /// 是否已有可下载的实体文件
    pub has_file: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl From<Book> for BookResponse {
    fn from(b: Book) -> Self {
        Self {
            id: b.id,
            title: b.title,
            author: b.author,
            mime_type: b.mime_type,
            page_count: b.page_count,
            cover_path: b.cover_path,
            file_size: b.file_size,
            metadata_json: b.metadata_json,
            has_file: !b.file_path.is_empty(),
            created_at: b.created_at.to_rfc3339(),
            updated_at: b.updated_at.to_rfc3339(),
        }
    }
}

pub struct BookService {
    book_repo: Arc<dyn BookRepo>,
}

impl BookService {
    pub fn new(book_repo: Arc<dyn BookRepo>) -> Self {
        Self { book_repo }
    }

    pub async fn list(
        &self,
        user_id: i64,
        page: i64,
        limit: i64,
    ) -> Result<BookListResponse, AppError> {
        let offset = (page - 1) * limit;
        let (books, total) = self.book_repo.list(user_id, offset, limit).await?;

        Ok(BookListResponse {
            books: books.into_iter().map(BookResponse::from).collect(),
            total,
            page,
            limit,
        })
    }

    pub async fn get_by_id(&self, user_id: i64, id: i64) -> Result<BookResponse, AppError> {
        Ok(BookResponse::from(self.get_entity(user_id, id).await?))
    }

    /// 取领域实体（文件下载需要 file_path，DTO 不对外暴露）
    pub async fn get_entity(&self, user_id: i64, id: i64) -> Result<Book, AppError> {
        self.book_repo
            .find_by_id(user_id, id)
            .await?
            // 他人书籍与不存在同样返回 404，避免通过状态码枚举资源
            .ok_or_else(|| AppError::NotFound(format!("书籍不存在: id={id}")))
    }

    pub async fn create(
        &self,
        user_id: i64,
        title: String,
        author: String,
        file_path: String,
        file_size: i64,
        mime_type: String,
    ) -> Result<BookResponse, AppError> {
        if title.trim().is_empty() {
            return Err(AppError::InvalidInput("书名不能为空".into()));
        }
        let book = Book::new(
            user_id,
            title.trim().to_owned(),
            author,
            file_path,
            file_size,
            mime_type,
        );
        let created = self.book_repo.create(&book).await?;
        Ok(BookResponse::from(created))
    }

    pub async fn update(
        &self,
        user_id: i64,
        id: i64,
        title: Option<String>,
        author: Option<String>,
        metadata_json: Option<String>,
        page_count: Option<i32>,
    ) -> Result<BookResponse, AppError> {
        let mut book = self.get_entity(user_id, id).await?;

        if let Some(t) = title {
            if t.trim().is_empty() {
                return Err(AppError::InvalidInput("书名不能为空".into()));
            }
            book.title = t.trim().to_owned();
        }
        if let Some(a) = author {
            book.author = a;
        }
        if let Some(m) = metadata_json {
            // 提前校验，避免把非法 JSON 写进数据库
            if serde_json::from_str::<serde_json::Value>(&m).is_err() {
                return Err(AppError::InvalidInput("metadata_json 不是合法 JSON".into()));
            }
            book.metadata_json = m;
        }
        if let Some(p) = page_count {
            if p < 0 {
                return Err(AppError::InvalidInput("page_count 不能为负数".into()));
            }
            book.page_count = p;
        }

        if !self.book_repo.update(&book).await? {
            return Err(AppError::NotFound(format!("书籍不存在: id={id}")));
        }
        Ok(BookResponse::from(self.get_entity(user_id, id).await?))
    }

    pub async fn delete(&self, user_id: i64, id: i64) -> Result<(), AppError> {
        if !self.book_repo.delete(user_id, id).await? {
            return Err(AppError::NotFound(format!("书籍不存在: id={id}")));
        }
        Ok(())
    }

    pub async fn search(
        &self,
        user_id: i64,
        q: &str,
        page: i64,
        limit: i64,
    ) -> Result<BookListResponse, AppError> {
        if q.trim().is_empty() {
            return Err(AppError::InvalidInput("搜索关键词不能为空".into()));
        }
        let offset = (page - 1) * limit;
        let (books, total) = self
            .book_repo
            .search(user_id, q.trim(), offset, limit)
            .await?;

        Ok(BookListResponse {
            books: books.into_iter().map(BookResponse::from).collect(),
            total,
            page,
            limit,
        })
    }
}
