//! Book 仓储 SQLite 实现（Adapter）

use async_trait::async_trait;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::domain::Book;
use crate::repository::BookRepo;
use crate::util::AppError;

pub struct PgBookRepo {
    pool: SqlitePool,
}

impl PgBookRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn row_to_book(row: &SqliteRow) -> Book {
    use chrono::TimeZone;
    let parse_dt = |col: &str| -> chrono::DateTime<chrono::Utc> {
        let s: String = row.get(col);
        chrono::DateTime::parse_from_rfc3339(&s)
            .map(|d| d.with_timezone(&chrono::Utc))
            .or_else(|_| {
                chrono::NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S")
                    .map(|d| chrono::Utc.from_utc_datetime(&d))
            })
            .unwrap_or_else(|_| chrono::Utc::now())
    };
    Book {
        id: row.get("id"),
        title: row.get("title"),
        author: row.get("author"),
        file_path: row.get("file_path"),
        file_size: row.get("file_size"),
        mime_type: row.get("mime_type"),
        page_count: row.get("page_count"),
        cover_path: row.get("cover_path"),
        metadata_json: row.get("metadata_json"),
        created_at: parse_dt("created_at"),
        updated_at: parse_dt("updated_at"),
    }
}

#[async_trait]
impl BookRepo for PgBookRepo {
    async fn list(&self, offset: i64, limit: i64) -> Result<(Vec<Book>, i64), AppError> {
        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM documents")
                .fetch_one(&self.pool)
                .await?;

        let rows = sqlx::query(
            "SELECT id, title, author, file_path, file_size, mime_type, page_count, cover_path, metadata_json, created_at, updated_at FROM documents ORDER BY created_at DESC LIMIT ? OFFSET ?",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        let books: Vec<Book> = rows.iter().map(row_to_book).collect();
        Ok((books, total))
    }

    async fn find_by_id(&self, id: i64) -> Result<Option<Book>, AppError> {
        let row = sqlx::query(
            "SELECT id, title, author, file_path, file_size, mime_type, page_count, cover_path, metadata_json, created_at, updated_at FROM documents WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.as_ref().map(row_to_book))
    }

    async fn create(&self, book: &Book) -> Result<Book, AppError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO documents (title, author, file_path, file_size, mime_type, page_count, cover_path, metadata_json, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&book.title)
        .bind(&book.author)
        .bind(&book.file_path)
        .bind(book.file_size)
        .bind(&book.mime_type)
        .bind(book.page_count)
        .bind(&book.cover_path)
        .bind(&book.metadata_json)
        .bind(book.created_at.to_rfc3339())
        .bind(book.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let id = sqlx::query_scalar::<_, i64>("SELECT last_insert_rowid()")
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;

        Ok(Book {
            id,
            ..book.clone()
        })
    }

    async fn update(&self, book: &Book) -> Result<Book, AppError> {
        let now = chrono::Utc::now();
        sqlx::query(
            "UPDATE documents SET title=?, author=?, metadata_json=?, page_count=?, updated_at=? WHERE id=?",
        )
        .bind(&book.title)
        .bind(&book.author)
        .bind(&book.metadata_json)
        .bind(book.page_count)
        .bind(now.to_rfc3339())
        .bind(book.id)
        .execute(&self.pool)
        .await?;

        let mut updated = book.clone();
        updated.updated_at = now;
        Ok(updated)
    }

    async fn delete(&self, id: i64) -> Result<(), AppError> {
        sqlx::query("DELETE FROM documents WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn search(&self, query: &str, offset: i64, limit: i64) -> Result<(Vec<Book>, i64), AppError> {
        let pattern = format!("%{}%", query);
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM documents WHERE title LIKE ? OR author LIKE ?",
        )
        .bind(&pattern)
        .bind(&pattern)
        .fetch_one(&self.pool)
        .await?;

        let rows = sqlx::query(
            "SELECT id, title, author, file_path, file_size, mime_type, page_count, cover_path, metadata_json, created_at, updated_at FROM documents WHERE title LIKE ? OR author LIKE ? ORDER BY created_at DESC LIMIT ? OFFSET ?",
        )
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        let books: Vec<Book> = rows.iter().map(row_to_book).collect();
        Ok((books, total))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use sqlx::SqlitePool;

    async fn setup() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE documents (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL DEFAULT '',
                author TEXT NOT NULL DEFAULT '',
                file_path TEXT NOT NULL DEFAULT '',
                file_size INTEGER NOT NULL DEFAULT 0,
                mime_type TEXT NOT NULL DEFAULT 'application/pdf',
                page_count INTEGER NOT NULL DEFAULT 0,
                cover_path TEXT NOT NULL DEFAULT '',
                metadata_json TEXT NOT NULL DEFAULT '{}',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            )",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn create_and_list_books() {
        let pool = setup().await;
        let repo = PgBookRepo::new(pool);

        let book = Book::new("测试书".into(), "作者".into(), "/tmp/test.pdf".into(), 1024, "application/pdf".into());
        let created = repo.create(&book).await.unwrap();
        assert!(created.id > 0);

        let (books, total) = repo.list(0, 10).await.unwrap();
        assert_eq!(total, 1);
        assert_eq!(books[0].title, "测试书");
    }

    #[tokio::test]
    async fn search_books() {
        let pool = setup().await;
        let repo = PgBookRepo::new(pool);

        let b1 = Book::new("Rust编程".into(), "张三".into(), "/tmp/rust.pdf".into(), 100, "application/pdf".into());
        let b2 = Book::new("Python入门".into(), "李四".into(), "/tmp/python.pdf".into(), 200, "application/pdf".into());
        repo.create(&b1).await.unwrap();
        repo.create(&b2).await.unwrap();

        let (results, total) = repo.search("rust", 0, 10).await.unwrap();
        assert_eq!(total, 1);
        assert_eq!(results[0].title, "Rust编程");
    }

    #[tokio::test]
    async fn delete_book() {
        let pool = setup().await;
        let repo = PgBookRepo::new(pool);

        let book = Book::new("待删除".into(), "".into(), "/tmp/del.pdf".into(), 0, "application/pdf".into());
        let created = repo.create(&book).await.unwrap();
        repo.delete(created.id).await.unwrap();

        let (_, total) = repo.list(0, 10).await.unwrap();
        assert_eq!(total, 0);
    }
}
