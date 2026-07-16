//! 测试辅助函数
//!
//! 参考: 52-MVP 阶段 3

use axum::{routing::{get, post}, Router};
use sqlx::SqlitePool;
use std::sync::Arc;
use tower_http::trace::TraceLayer;

use crate::config::AppConfig;
use crate::handler;
use crate::repository::PgUserRepo;
use crate::AppState;

/// 构建测试用的 App，返回 Router + 共享 pool（用于清理）
pub async fn setup_test_app() -> (Router, SqlitePool) {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./src/db/migrations")
        .run(&pool)
        .await
        .unwrap();

    let config = AppConfig::from_env();
    let state = AppState {
        config: Arc::new(config),
        user_repo: Arc::new(PgUserRepo::new(pool.clone())),
        db: pool.clone(),
    };

    let app = Router::new()
        .route("/", get(handler::page_handler::index))
        .route("/health", get(handler::health_handler::health_check))
        .route("/auth/register", post(handler::auth_handler::register))
        .route("/auth/login", post(handler::auth_handler::login))
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    (app, pool)
}
