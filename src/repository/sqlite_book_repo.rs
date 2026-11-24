//! Book 仓储 SQLite 实现（Adapter）
//!
//! 所有 SQL 都带 `user_id` 过滤 + `ORDER BY id DESC`：
//!   * `id` 单调递增，天然是稳定的时间序，不受 `created_at` 字符串格式影响
//!     （SQLite 默认 `datetime('now')` 与 Rust `to_rfc3339()` 混用会破坏字典序）。

use async_trait::async_trait;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::domain::Book;
use crate::repository::BookRepo;
use crate::util::AppError;

// 用 `concat!` 拼接后仍是编译期静态字符串，满足 sqlx 0.9 的 `SqlSafeStr` 约束
const SELECT_BOOKS_BY_USER: &str = concat!(
    "SELECT id, user_id, title, author, file_path, file_size, mime_type, ",
    "page_count, cover_path, metadata_json, created_at, updated_at ",
    "FROM documents WHERE user_id = ? ORDER BY id DESC LIMIT ? OFFSET ?"
);

const SELECT_BOOK_BY_ID: &str = concat!(
    "SELECT id, user_id, title, author, file_path, file_size, mime_type, ",
    "page_count, cover_path, metadata_json, created_at, updated_at ",
    "FROM documents WHERE id = ? AND user_id = ?"
);

const SEARCH_BOOKS_BY_USER: &str = concat!(
    "SELECT id, user_id, title, author, file_path, file_size, mime_type, ",
    "page_count, cover_path, metadata_json, created_at, updated_at ",
    "FROM documents WHERE user_id = ? ",
    "AND (title LIKE ? ESCAPE '\\' OR author LIKE ? ESCAPE '\\') ",
    "ORDER BY id DESC LIMIT ? OFFSET ?"
);

pub struct SqliteBookRepo {
    pool: SqlitePool,
}

impl SqliteBookRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn row_to_book(row: &SqliteRow) -> Book {
    use chrono::TimeZone;
    // 历史数据存在两种时间格式：`datetime('now')` → "YYYY-MM-DD HH:MM:SS"，
    // 以及 Rust 写入的 RFC3339，两种都兼容。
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
        user_id: row.get("user_id"),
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
impl BookRepo for SqliteBookRepo {
    async fn list(
        &self,
        user_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Book>, i64), AppError> {
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;

        let rows = sqlx::query(SELECT_BOOKS_BY_USER)
            .bind(user_id)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;

        let books: Vec<Book> = rows.iter().map(row_to_book).collect();
        Ok((books, total))
    }

    async fn find_by_id(&self, user_id: i64, id: i64) -> Result<Option<Book>, AppError> {
        let row = sqlx::query(SELECT_BOOK_BY_ID)
            .bind(id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(row.as_ref().map(row_to_book))
    }

    async fn create(&self, book: &Book) -> Result<Book, AppError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO documents \
             (user_id, title, author, file_path, file_size, mime_type, page_count, cover_path, metadata_json, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(book.user_id)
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

    async fn update(&self, book: &Book) -> Result<bool, AppError> {
        let now = chrono::Utc::now();
        let result = sqlx::query(
            "UPDATE documents SET title = ?, author = ?, metadata_json = ?, page_count = ?, updated_at = ? \
             WHERE id = ? AND user_id = ?",
        )
        .bind(&book.title)
        .bind(&book.author)
        .bind(&book.metadata_json)
        .bind(book.page_count)
        .bind(now.to_rfc3339())
        .bind(book.id)
        .bind(book.user_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete(&self, user_id: i64, id: i64) -> Result<bool, AppError> {
        let result = sqlx::query("DELETE FROM documents WHERE id = ? AND user_id = ?")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    async fn search(
        &self,
        user_id: i64,
        query: &str,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Book>, i64), AppError> {
        // 转义 LIKE 通配符，避免用户输入 `%` 时命中全表
        let escaped = query
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");

        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM documents \
             WHERE user_id = ? AND (title LIKE ? ESCAPE '\\' OR author LIKE ? ESCAPE '\\')",
        )
        .bind(user_id)
        .bind(&pattern)
        .bind(&pattern)
        .fetch_one(&self.pool)
        .await?;

        let rows = sqlx::query(SEARCH_BOOKS_BY_USER)
            .bind(user_id)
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
    use crate::db;

    async fn setup() -> SqlitePool {
        // 每个测试独立内存库，并跑真实迁移（不再手写一份会漂移的 DDL）
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(db::connect_options("sqlite::memory:").expect("sqlite options"))
            .await
            .expect("connect in-memory sqlite");
        db::run_migrations(&pool).await.expect("run migrations");
        sqlx::query(
            "INSERT OR IGNORE INTO users (id, username, password_hash) \
             VALUES (1, 'u1', 'x'), (2, 'u2', 'x')",
        )
        .execute(&pool)
        .await
        .expect("seed users");
        pool
    }

    #[tokio::test]
    async fn create_and_list_books() {
        let pool = setup().await;
        let repo = SqliteBookRepo::new(pool);

        let book = Book::new(
            1,
            "测试书".into(),
            "作者".into(),
            "/tmp/test.pdf".into(),
            1024,
            "application/pdf".into(),
        );
        let created = repo.create(&book).await.expect("create");
        assert!(created.id > 0);

        let (books, total) = repo.list(1, 0, 10).await.expect("list");
        assert_eq!(total, 1);
        assert_eq!(books[0].title, "测试书");
    }

    #[tokio::test]
    async fn books_are_isolated_between_users() {
        let pool = setup().await;
        let repo = SqliteBookRepo::new(pool);

        let mine = Book::new(
            1,
            "我的书".into(),
            String::new(),
            "/tmp/a.pdf".into(),
            1,
            "application/pdf".into(),
        );
        repo.create(&mine).await.expect("create");

        // 用户 2 看不到、查不到、删不掉
        let (_, total) = repo.list(2, 0, 10).await.expect("list");
        assert_eq!(total, 0);
        assert!(repo.find_by_id(2, 1).await.expect("find").is_none());
        assert!(!repo.delete(2, 1).await.expect("delete"));
        let (hits, _) = repo.search(2, "我的", 0, 10).await.expect("search");
        assert!(hits.is_empty());
    }

    #[tokio::test]
    async fn search_books() {
        let pool = setup().await;
        let repo = SqliteBookRepo::new(pool);

        let b1 = Book::new(
            1,
            "Rust编程".into(),
            "张三".into(),
            "/tmp/rust.pdf".into(),
            100,
            "application/pdf".into(),
        );
        let b2 = Book::new(
            1,
            "Python入门".into(),
            "李四".into(),
            "/tmp/python.pdf".into(),
            200,
            "application/pdf".into(),
        );
        repo.create(&b1).await.expect("create b1");
        repo.create(&b2).await.expect("create b2");

        let (results, total) = repo.search(1, "rust", 0, 10).await.expect("search");
        assert_eq!(total, 1);
        assert_eq!(results[0].title, "Rust编程");
    }

    #[tokio::test]
    async fn delete_book() {
        let pool = setup().await;
        let repo = SqliteBookRepo::new(pool);

        let book = Book::new(
            1,
            "待删除".into(),
            String::new(),
            "/tmp/del.pdf".into(),
            0,
            "application/pdf".into(),
        );
        let created = repo.create(&book).await.expect("create");
        assert!(repo.delete(1, created.id).await.expect("delete"));

        let (_, total) = repo.list(1, 0, 10).await.expect("list");
        assert_eq!(total, 0);
    }
}
