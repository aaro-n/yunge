//! 测试辅助函数
//!
//! 参考: 52-MVP 阶段 3

use axum::{routing::{get, post}, Router};
use sqlx::SqlitePool;
use std::sync::Arc;
use tower_http::trace::TraceLayer;

use crate::config::AppConfig;
use crate::handler;
use crate::repository::{PgUserRepo, PgBookRepo};
use crate::service::{AuthService, BookService};
use crate::AppState;

/// 构建测试用的 App，返回 Router + 共享 pool（用于清理）
pub async fn setup_test_app() -> (Router, SqlitePool) {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./src/db/migrations")
        .run(&pool)
        .await
        .unwrap();

    let config = AppConfig::from_env();
    let jwt_secret = config.jwt_secret.clone();
    let bcrypt_cost = 4; // 测试用低 cost 加速

    let user_repo = Arc::new(PgUserRepo::new(pool.clone()));
    let book_repo = Arc::new(PgBookRepo::new(pool.clone()));

    let auth_service = Arc::new(AuthService::new(
        user_repo.clone(),
        jwt_secret,
        bcrypt_cost,
    ));
    let book_service = Arc::new(BookService::new(book_repo.clone()));

    let state = AppState {
        config: Arc::new(config),
        user_repo,
        book_repo,
        db: pool.clone(),
        auth_service,
        book_service,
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
