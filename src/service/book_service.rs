//! 书籍服务 — 业务编排层
//!
//! 参考: 06-Rust项目结构.md §层间数据传输
//!       handler 不直接调 repository，通过 service 编排

use std::sync::Arc;
use crate::domain::Book;
use crate::repository::BookRepo;
use crate::util::AppError;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct BookListResponse {
    pub books: Vec<BookResponse>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

/// 对外暴露的书籍 DTO（不暴露内部 file_path 等字段）
#[derive(Debug, Serialize)]
pub struct BookResponse {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub mime_type: String,
    pub page_count: i32,
    pub cover_path: String,
    pub file_size: i64,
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

    pub async fn list(&self, page: i64, limit: i64) -> Result<BookListResponse, AppError> {
        let offset = (page - 1) * limit;
        let (books, total) = self.book_repo.list(offset, limit).await?;

        Ok(BookListResponse {
            books: books.into_iter().map(BookResponse::from).collect(),
            total,
            page,
            limit,
        })
    }

    pub async fn get_by_id(&self, id: i64) -> Result<BookResponse, AppError> {
        let book = self.book_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("书籍不存在: id={id}")))?;
        Ok(BookResponse::from(book))
    }

    pub async fn create(
        &self,
        title: String,
        author: String,
        file_path: String,
        file_size: i64,
        mime_type: String,
    ) -> Result<BookResponse, AppError> {
        if title.trim().is_empty() {
            return Err(AppError::InvalidInput("书名不能为空".into()));
        }
        let book = Book::new(title, author, file_path, file_size, mime_type);
        let created = self.book_repo.create(&book).await?;
        Ok(BookResponse::from(created))
    }

    pub async fn update(
        &self,
        id: i64,
        title: Option<String>,
        author: Option<String>,
        metadata_json: Option<String>,
        page_count: Option<i32>,
    ) -> Result<BookResponse, AppError> {
        let mut book = self.book_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("书籍不存在: id={id}")))?;

        if let Some(t) = title { book.title = t; }
        if let Some(a) = author { book.author = a; }
        if let Some(m) = metadata_json { book.metadata_json = m; }
        if let Some(p) = page_count { book.page_count = p; }

        let updated = self.book_repo.update(&book).await?;
        Ok(BookResponse::from(updated))
    }

    pub async fn delete(&self, id: i64) -> Result<(), AppError> {
        self.book_repo.delete(id).await
    }

    pub async fn search(&self, q: &str, page: i64, limit: i64) -> Result<BookListResponse, AppError> {
        if q.trim().is_empty() {
            return Err(AppError::InvalidInput("搜索关键词不能为空".into()));
        }
        let offset = (page - 1) * limit;
        let (books, total) = self.book_repo.search(q, offset, limit).await?;

        Ok(BookListResponse {
            books: books.into_iter().map(BookResponse::from).collect(),
            total,
            page,
            limit,
        })
    }
}
