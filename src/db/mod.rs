//! 数据库连接池
//!
//! 阶段 2: SQLite 连接池 + 迁移（过渡态）
//! 当前过渡迁移文件: src/db/migrations/*.sql（仅 SQLite 过渡；P0 PG baseline 位于根目录 `migrations/`，D-53）
//!
//! ⚠️ **主库已定为 PostgreSQL 19**（blueprints/10-架构/55-全局架构收敛决议.md D-02/D-03/D-46）。
//! 本模块当前仍是 SQLite 过渡态实现；切换步骤见该文档 §7（目标位置 src/base/database.rs），
//! 请勿在此基础上新增 SQLite 专有逻辑（PRAGMA、`last_insert_rowid()` 等）。
//!
//! 当前 SQLite PRAGMA（蓝图 44-数据库连接池.md）：
//!   * `journal_mode = WAL`   读写并发，进程异常退出后仍可恢复
//!   * `synchronous = NORMAL` WAL 下的性能/安全平衡点
//!   * `foreign_keys = ON`    SQLite 默认不启用外键，必须显式打开
//!   * `busy_timeout`         写锁竞争时等待而非立刻返回 SQLITE_BUSY

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;
use std::str::FromStr;
use std::time::Duration;

/// 由连接串构造统一的 SQLite 连接选项（连接池与集成测试共用）
pub fn connect_options(database_url: &str) -> color_eyre::Result<SqliteConnectOptions> {
    let opts = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(5));

    Ok(opts)
}

/// 创建 SQLite 连接池并运行迁移
pub async fn init_pool(database_url: &str) -> color_eyre::Result<SqlitePool> {
    let opts = connect_options(database_url)?;

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    run_migrations(&pool).await?;

    tracing::info!("数据库已连接，迁移完成");
    Ok(pool)
}

/// 运行内置迁移（生产与测试共用同一套 SQL 文件）
pub async fn run_migrations(pool: &SqlitePool) -> color_eyre::Result<()> {
    sqlx::migrate!("./src/db/migrations").run(pool).await?;
    Ok(())
}
