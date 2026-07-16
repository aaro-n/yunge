//! 云阁 Yunge — 个人书库服务器
//!
//! Phase 2: JWT 鉴权中间件 + Service 层 + DTO 隔离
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

use axum::{routing::{get, post}, Router, middleware as axum_middleware};
use config::AppConfig;
use repository::{PgUserRepo, UserRepo, PgBookRepo, BookRepo};
use service::{AuthService, BookService};
use sqlx::SqlitePool;
use std::path::Path;
use std::sync::Arc;
use tower_http::{services::{ServeDir, ServeFile}, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: SqlitePool,
    pub user_repo: Arc<dyn UserRepo>,
    pub book_repo: Arc<dyn BookRepo>,
    pub auth_service: Arc<AuthService>,
    pub book_service: Arc<BookService>,
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    // 初始化错误报告：自动捕获 SpanTrace + 彩色输出
    color_eyre::install()?;

    // 加载 .env 文件（不存在时静默跳过）
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "yunge=info,tower_http=info".into()))
        .with(tracing_subscriber::fmt::layer())
        .with(tracing_error::ErrorLayer::default())
        .init();

    let config = AppConfig::from_env();
    let addr = format!("0.0.0.0:{}", config.server.port);
    let db = db::init_pool(&config.database_url).await?;

    let user_repo: Arc<dyn UserRepo> = Arc::new(PgUserRepo::new(db.clone()));
    let book_repo: Arc<dyn BookRepo> = Arc::new(PgBookRepo::new(db.clone()));

    let auth_service = Arc::new(AuthService::new(
        user_repo.clone(),
        config.jwt_secret.clone(),
        config.bcrypt_cost,
    ));
    let book_service = Arc::new(BookService::new(book_repo.clone()));

    let state = AppState {
        config: Arc::new(config),
        db,
        user_repo,
        book_repo,
        auth_service,
        book_service,
    };

    // ── 受保护路由（/api/v1/* 需要 Bearer Token）──
    let protected_routes = Router::new()
        .route("/api/v1/documents", get(handler::book_handler::list_books).post(handler::book_handler::create_book))
        .route("/api/v1/documents/search", get(handler::book_handler::search_books))
        .route("/api/v1/documents/{id}", get(handler::book_handler::get_book).put(handler::book_handler::update_book).delete(handler::book_handler::delete_book))
        .route_layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::require_auth,
        ));

    // ── 公开路由（无需鉴权）──
    let api_router = Router::new()
        .route("/health", get(handler::health_handler::health_check))
        .route("/auth/register", post(handler::auth_handler::register))
        .route("/auth/login", post(handler::auth_handler::login))
        .merge(protected_routes)
        .with_state(state);

    // 生产: API + 静态资源 + SPA fallback
    // 开发: web/dist/ 不存在时回退到 HTML 占位页
    let dist = Path::new("web/dist");
    let app = if dist.exists() {
        tracing::info!("前端已构建 → 托管 web/dist/，单端口运行（生产模式）");
        let index_html = dist.join("index.html");
        Router::new()
            .merge(api_router)
            .nest_service("/assets", ServeDir::new(dist.join("assets")))
            .route_service("/favicon.svg", ServeFile::new(dist.join("favicon.svg")))
            .fallback_service(ServeFile::new(index_html))
            .layer(TraceLayer::new_for_http())
    } else {
        tracing::info!("前端未构建 → 请运行 cd web && npm run dev（开发模式）");
        Router::new()
            .route("/", get(handler::page_handler::index))
            .merge(api_router)
            .layer(TraceLayer::new_for_http())
    };

    tracing::info!("云阁 Yunge 启动 → http://{}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
