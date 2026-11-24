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

pub struct SqliteUserRepo {
    pool: SqlitePool,
}

impl SqliteUserRepo {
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
impl UserRepo for SqliteUserRepo {
    async fn find_by_username(&self, username: &str) -> Result<Option<User>, AppError> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, role, created_at, updated_at \
             FROM users WHERE username = ?",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.as_ref().map(row_to_user))
    }

    async fn find_by_id(&self, id: i64) -> Result<Option<User>, AppError> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, role, created_at, updated_at \
             FROM users WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.as_ref().map(row_to_user))
    }

    async fn create(&self, user: &User) -> Result<User, AppError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO users (username, password_hash, role, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&user.username)
        .bind(&user.password_hash)
        .bind(&user.role)
        .bind(user.created_at.to_rfc3339())
        .bind(user.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let id = sqlx::query_scalar::<_, i64>("SELECT last_insert_rowid()")
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;

        Ok(User {
            id,
            ..user.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    async fn setup_test_db() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(db::connect_options("sqlite::memory:").expect("sqlite options"))
            .await
            .expect("connect in-memory sqlite");
        db::run_migrations(&pool).await.expect("run migrations");
        pool
    }

    #[tokio::test]
    async fn create_and_find_user() {
        let pool = setup_test_db().await;
        let repo = SqliteUserRepo::new(pool);

        let user = User::new("alice".into(), "hash123".into());
        let created = repo.create(&user).await.expect("create");
        assert!(created.id > 0);
        assert_eq!(created.username, "alice");

        let found = repo.find_by_username("alice").await.expect("find");
        let found = found.expect("alice exists");
        assert_eq!(found.username, "alice");

        let by_id = repo.find_by_id(created.id).await.expect("find by id");
        assert_eq!(by_id.map(|u| u.username).as_deref(), Some("alice"));
    }

    #[tokio::test]
    async fn find_nonexistent_user() {
        let pool = setup_test_db().await;
        let repo = SqliteUserRepo::new(pool);

        let found = repo.find_by_username("nobody").await.expect("find");
        assert!(found.is_none());
    }
}
