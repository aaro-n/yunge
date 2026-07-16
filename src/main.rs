//! 云阁 Yunge — 个人书库服务器
//!
//! 阶段 3（完整 CRUD）：注册 + 登录 + JWT + 集成测试
//!
//! 端口策略:
//!   生产: cargo run → 前端已构建则直接托管 web/dist/ → 单端口 3000
//!   开发: npm run dev (5173, HMR) + cargo run (3000, API)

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
use std::path::Path;
use std::sync::Arc;
use tower_http::{services::ServeDir, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: SqlitePool,
    pub user_repo: Arc<dyn UserRepo>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "yunge=info,tower_http=info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = AppConfig::from_env();
    let addr = format!("0.0.0.0:{}", config.server.port);
    let db = db::init_pool(&config.database_url).await?;

    let state = AppState {
        config: Arc::new(config),
        user_repo: Arc::new(PgUserRepo::new(db.clone())),
        db,
    };

    let api = Router::new()
        .route("/health", get(handler::health_handler::health_check))
        .route("/auth/register", post(handler::auth_handler::register))
        .route("/auth/login", post(handler::auth_handler::login))
        .with_state(state);

    // 生产: 托管前端静态文件 → 单端口 3000
    // 开发: web/dist/ 不存在时回退到 HTML 占位页
    let dist = Path::new("web/dist");
    let app = if dist.exists() {
        tracing::info!("前端已构建 → 托管 web/dist/，单端口运行（生产模式）");
        Router::new()
            .nest("/", api)
            .fallback_service(ServeDir::new(dist))
            .layer(TraceLayer::new_for_http())
    } else {
        tracing::info!("前端未构建 → 请运行 cd web && npm run dev（开发模式）");
        Router::new()
            .route("/", get(handler::page_handler::index))
            .nest("/", api)
            .layer(TraceLayer::new_for_http())
    };

    tracing::info!("云阁 Yunge 启动 → http://{}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
