//! 参考模式：SQLx 约束冲突 → 业务错误映射（ResultExt::on_constraint）
//!
//! - **来源**: https://github.com/launchbadge/realworld-axum-sqlx
//!   - `src/http/error.rs`（`ResultExt::on_constraint`，L185-229）
//!   - `src/http/users.rs`（`.on_constraint("user_username_key", ...)`，L80-86）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`error.rs`）、`43-错误处理策略.md`
//! - **适配说明**: 原项目使用自建 `Error` + `sqlx::Error`；云阁统一为 `AppError`
//!   （RFC 9457）。约束名来自 PostgreSQL，仅用于把数据库细节转成稳定的 4xx 语义，
//!   不要把原始 SQL 错误文本返回给客户端。
//!
//! ## 用法
//!
//! ```ignore
//! let user_id = sqlx::query_scalar!(
//!     r#"insert into users (username, email, password_hash)
//!        values ($1, $2, $3) returning id"#,
//!     username, email, password_hash
//! )
//! .fetch_one(&state.db)
//! .await
//! .on_constraint("users_username_key", |_| AppError::conflict("username taken"))?;
//! ```
//!
//! 约束名（如 `users_username_key`）以实际迁移里的 `CONSTRAINT` 命名为准；若数据库
//! 没有显式命名，迁移里应显式命名，避免依赖自动生成名字。

use sqlx::error::DatabaseError;

use crate::base::error::AppError;

/// 把 SQLx 的 PostgreSQL 唯一约束/外键冲突转换为稳定的业务错误。
///
/// 未匹配的约束错误保持 `AppError::from(sqlx::Error)` 的默认 5xx 映射；
/// 匹配时由调用方给出 4xx 语义（通常是 `conflict` 或 `validation`）。
pub trait ResultExt<T> {
    fn on_constraint(
        self,
        constraint: &str,
        map_err: impl FnOnce(Box<dyn DatabaseError>) -> AppError,
    ) -> Result<T, AppError>;
}

impl<T> ResultExt<T> for Result<T, sqlx::Error> {
    fn on_constraint(
        self,
        constraint: &str,
        map_err: impl FnOnce(Box<dyn DatabaseError>) -> AppError,
    ) -> Result<T, AppError> {
        self.map_err(|err| match err {
            sqlx::Error::Database(db_err) if db_err.constraint() == Some(constraint) => {
                map_err(db_err)
            }
            other => AppError::from(other),
        })
    }
}

/// 连 `?` 之前先转换错误类型的写法（可选，便于在 handler 中直接 `?`）。
impl<T, E> ResultExt<T> for Result<T, E>
where
    E: Into<AppError>,
{
    fn on_constraint(
        self,
        constraint: &str,
        map_err: impl FnOnce(Box<dyn DatabaseError>) -> AppError,
    ) -> Result<T, AppError> {
        self.map_err(|err| match err.into() {
            AppError::Database(sqlx::Error::Database(db_err))
                if db_err.constraint() == Some(constraint) =>
            {
                map_err(db_err)
            }
            other => other,
        })
    }
}
