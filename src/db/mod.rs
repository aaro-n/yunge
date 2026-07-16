//! 数据库连接池
//!
//! 阶段 2: SQLite 连接池 + 迁移
//! 迁移文件: db/migrations/001_init_schema.sql

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::str::FromStr;

/// 创建 SQLite 连接池并运行迁移
pub async fn init_pool(database_url: &str) -> color_eyre::Result<SqlitePool> {
    let opts = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    // 运行迁移（db/migrations/*.sql）
    sqlx::migrate!("./src/db/migrations")
        .run(&pool)
        .await?;

    tracing::info!("数据库已连接，迁移完成");
    Ok(pool)
}

