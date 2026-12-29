//! 参考模式：显式 AppState 与启动装配（无 DI 容器 / 无全局 static）
//!
//! - **来源**:
//!   - https://github.com/launchbadge/realworld-axum-sqlx
//!     - `src/main.rs`（`PgPoolOptions` + `sqlx::migrate!().run(&db)`，L31-52）
//!     - `src/http/mod.rs`（`ApiContext { config, db }`，L56-97）
//!   - https://github.com/kigawas/clean-axum
//!     - `app/src/state.rs`（`AppState { conn }`，L1-6）
//!     - `api/src/init.rs`（`setup_config` / `setup_db` / `setup_router`，L12-30）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`state.rs` / `database.rs` / `config.rs`）
//!   与 §2.1a（启动/关闭顺序）；`55` D-45/D-52/D-53
//! - **适配说明**: 云阁目标为 Axum 0.8 + SQLx 0.9 + PostgreSQL 19；原项目旧版
//!   Axum `AddExtensionLayer`/`Extension` 改为 `State` 提取器与 `.with_state()`。
//!   `AppState` 保持字段少：配置 + 连接池 + Storage；不给 `AppState` 塞业务 service。
//!   启动失败必须显式返回错误（不用 `expect`/`unwrap` 掩盖）。

use std::sync::Arc;

use axum::extract::State;
use axum::{Json, Router};
use serde::Serialize;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use crate::base::config::AppConfig;
use crate::base::storage::Storage;

/// 共享依赖容器：Clone 廉价（Arc / PgPool 内部为 Arc）。
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: PgPool,
    pub storage: Arc<Storage>,
}

/// 启动装配：配置 → tracing → PG 池 → 迁移 → Storage → AppState → Router。
///
/// 生产代码放在 `src/main.rs`（`base/*` 只提供无业务的基础能力）。
pub async fn bootstrap() -> anyhow::Result<AppState> {
    // 开发环境可加载 .env；生产由 systemd EnvironmentFile / 环境变量注入。
    // dotenvy::dotenv().ok();  // 仅开发入口调用，见 48-配置管理实现.md

    // from_env() 返回 Result：缺项/非法/生产默认密钥必须失败，不静默降级。
    let config = AppConfig::from_env()?;

    // 日志初始化在配置之后（log 过滤器来自配置/RUST_LOG）。
    crate::base::log::init(&config);

    // 池参数按 55 D-23：max 5 / min 1 / acquire 5s（具体值以 44-数据库连接池.md 为准）。
    let db = PgPoolOptions::new()
        .max_connections(5)
        .min_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(&config.database_url)
        .await?;

    // 根 migrations/ 在 compile time 嵌入；失败即启动失败。
    sqlx::migrate!("./migrations").run(&db).await?;

    let storage = Arc::new(Storage::from_config(&config)?);

    Ok(AppState {
        config: Arc::new(config),
        db,
        storage,
    })
}

/// 路由只组合；每个 feature 暴露自己的 `router() -> Router<AppState>`。
pub fn build_router(_state: AppState) -> Router {
    Router::new()
        // .merge(crate::api::routes::health())
        // .merge(crate::features::documents::router())
        // .merge(crate::features::reading::router())
        // 具体组合见 API composition root 示例。
        .route("/health", axum::routing::get(health))
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

async fn health(State(_state): State<AppState>) -> Json<Health> {
    // P0 最小健康检查；若接入 DB 探活，失败应显式返回 503 而不是伪装 ok。
    Json(Health { status: "ok" })
}

// 入口示意：
//
// #[tokio::main]
// async fn main() -> anyhow::Result<()> {
//     let state = bootstrap().await?;
//     let app = build_router(state);
//     let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
//     axum::serve(listener, app)
//         .with_graceful_shutdown(crate::base::shutdown::signal())
//         .await?;
//     Ok(())
// }
