//! User 仓储 SQLite 实现（Adapter）
//!
//! 参考: clean-axum 的 Ports 模式
//!       reference/reference-code/domain_models_komga.rs

use async_trait::async_trait;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::domain::User;
use crate::repository::UserRepo;
use crate::util::AppError;

pub struct PgUserRepo {
    pool: SqlitePool,
}

impl PgUserRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn row_to_user(row: &SqliteRow) -> User {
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
    User {
        id: row.get("id"),
        username: row.get("username"),
        password_hash: row.get("password_hash"),
        role: row.get("role"),
        created_at: parse_dt("created_at"),
        updated_at: parse_dt("updated_at"),
    }
}

#[async_trait]
impl UserRepo for PgUserRepo {
    async fn find_by_username(&self, username: &str) -> Result<Option<User>, AppError> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, role, created_at, updated_at FROM users WHERE username = ?",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.as_ref().map(|r| row_to_user(r)))
    }

    async fn create(&self, user: &User) -> Result<User, AppError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO users (username, password_hash, role, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&user.username)
        .bind(&user.password_hash)
        .bind(&user.role)
        .bind(&user.created_at.to_rfc3339())
        .bind(&user.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let id = sqlx::query_scalar::<_, i64>("SELECT last_insert_rowid()")
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;

        Ok(User {
            id,
            username: user.username.clone(),
            password_hash: user.password_hash.clone(),
            role: user.role.clone(),
            created_at: user.created_at,
            updated_at: user.updated_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup_test_db() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'user',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn create_and_find_user() {
        let pool = setup_test_db().await;
        let repo = PgUserRepo::new(pool);

        let user = User::new("alice".into(), "hash123".into());
        let created = repo.create(&user).await.unwrap();
        assert_eq!(created.id, 1);
        assert_eq!(created.username, "alice");

        let found = repo.find_by_username("alice").await.unwrap();
        assert!(found.is_some());
        assert_eq!(found.unwrap().username, "alice");
    }

    #[tokio::test]
    async fn find_nonexistent_user() {
        let pool = setup_test_db().await;
        let repo = PgUserRepo::new(pool);

        let found = repo.find_by_username("nobody").await.unwrap();
        assert!(found.is_none());
    }
}
