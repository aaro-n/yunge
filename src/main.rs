//! 云阁 Book Server — 入口
//!
//! 阶段 3（完整 CRUD）：注册 + 登录 + JWT + 集成测试
//! 参考：[axum-harness](https://github.com/openclosed-org/axum-harness)
//!        [clean-axum](https://github.com/kigawas/clean-axum)

mod config;
mod db;
mod domain;
mod handler;
mod middleware;
mod repository;
mod service;
mod util;

#[cfg(test)]
mod tests;

use axum::{routing::{get, post}, Router};
use config::AppConfig;
use repository::{PgUserRepo, UserRepo};
use sqlx::SqlitePool;
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// 全局共享状态（阶段 3：配置 + 数据库 + 仓储 + 预留槽位）
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: SqlitePool,
    pub user_repo: Arc<dyn UserRepo>,
    // Phase 2+ 预留:
    // pub redis: Option<redis::aio::ConnectionManager>,
    // pub s3: Option<aws_sdk_s3::Client>,
    // pub event_bus: Option<EventBus>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 1. 初始化日志
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "book_server=info,tower_http=info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // 2. 加载配置
    let config = AppConfig::from_env();
    let addr = format!("0.0.0.0:{}", config.server.port);

    // 3. 初始化数据库
    let db = db::init_pool(&config.database_url).await?;

    // 4. 组装路由
    let state = AppState {
        config: Arc::new(config),
        user_repo: Arc::new(PgUserRepo::new(db.clone())),
        db,
    };
    let app = Router::new()
        .route("/", get(handler::page_handler::index))
        .route("/health", get(handler::health_handler::health_check))
        .route("/auth/register", post(handler::auth_handler::register))
        .route("/auth/login", post(handler::auth_handler::login))
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    // 5. 启动
    tracing::info!("云阁 Book Server 启动 → http://{}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
