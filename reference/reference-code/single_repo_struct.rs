//! 参考模式：单 crate 组合根 + 单 Repo 结构体（不按表拆 Repository trait）
//!
//! - **来源**: https://github.com/kasbuunk/monolith
//!   - `src/main.rs`（配置 → 连接池 → `Repo` → migrate → `App::new`，L14-52）
//!   - `src/repository.rs`（单个 `Repo { conn: PgPool }` 承载 SQL，L10-80）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`database.rs` / `state.rs`）、
//!   `55` D-45（单 crate、不建通用 Repository trait）
//! - **适配说明**: 来源项目有 `Repository` trait 与多 transport（Tcp/HTTP/gRPC）和 RON 配置，
//!   云阁**不照搬**这些；可借鉴的是：一个具体结构体持有 `PgPool`，SQL 直接写，
//!   组合根按顺序构造并显式失败。若需要多实现/测试替身，再按 79 准入铁律引入 trait。
//!   云阁 P0 使用 SQLx 0.9 + PostgreSQL 19；错误统一 `AppError`（不是 `sqlx::Error` 裸抛）。

use sqlx::PgPool;

use crate::base::error::AppError;

/// 只承载本功能/本模块的 SQL；不要按每张表拆出多个 trait。
#[derive(Clone)]
pub struct Repo {
    pool: PgPool,
}

impl Repo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// 启动时执行根目录 migrations（编译期嵌入）；失败即启动失败。
    pub async fn migrate(&self) -> Result<(), AppError> {
        sqlx::migrate!("./migrations")
            .run(&self.pool)
            .await
            .map_err(|err| AppError::Internal(anyhow::Error::new(err)))
    }

    pub async fn user_get(&self, id: i64) -> Result<Option<UserRow>, AppError> {
        let row = sqlx::query_as::<_, UserRow>(
            "SELECT id, email, username FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct UserRow {
    pub id: i64,
    pub email: String,
    pub username: String,
}

// 组合根示意（main.rs）：
//
// let config = AppConfig::from_env()?;
// let pool = base::database::init_pool(&config).await?;
// let repo = Arc::new(repo::Repo::new(pool));
// repo.migrate().await?;
// let state = AppState { config: Arc::new(config), db: repo.pool().clone(), .. };
//
// 与 thin_app_state_bootstrap.rs 的区别：这里强调「一个 Repo 具体结构体承载 SQL」，
// 不为每张表建 trait / async_trait 实现；需要事务时在 service/feature 内显式 begin。
