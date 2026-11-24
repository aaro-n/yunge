//! 云阁 Yunge — 个人书库服务器
//!
//! 端口策略:
//!   生产: cargo run → 前端已构建则直接托管 web/dist/ → 单端口 3000
//!   开发: npm run dev (5173, HMR) + cargo run (3000, API)

// clippy: 测试代码允许 unwrap/expect（断言失败即测试失败，语义正确）
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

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

use std::path::Path;
use std::sync::Arc;

use axum::{
    middleware as axum_middleware,
    routing::{get, post},
    Router,
};
use sqlx::SqlitePool;
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use config::AppConfig;
use repository::{BookRepo, SqliteBookRepo, SqliteUserRepo, UserRepo};
use service::{AuthService, BookService};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: SqlitePool,
    pub user_repo: Arc<dyn UserRepo>,
    pub book_repo: Arc<dyn BookRepo>,
    pub auth_service: Arc<AuthService>,
    pub book_service: Arc<BookService>,
}

/// 组装 AppState（生产与集成测试共用，避免路由/依赖漂移）
pub fn build_state(
    config: AppConfig,
    pool: SqlitePool,
    bcrypt_cost: u32,
) -> AppState {
    let user_repo: Arc<dyn UserRepo> = Arc::new(SqliteUserRepo::new(pool.clone()));
    let book_repo: Arc<dyn BookRepo> = Arc::new(SqliteBookRepo::new(pool.clone()));

    let auth_service = Arc::new(AuthService::new(
        user_repo.clone(),
        config.jwt_secret.clone(),
        bcrypt_cost,
    ));
    let book_service = Arc::new(BookService::new(book_repo.clone()));

    AppState {
        config: Arc::new(config),
        db: pool,
        user_repo,
        book_repo,
        auth_service,
        book_service,
    }
}

/// 纯 API 路由（不含静态资源），测试直接复用
pub fn build_api_router(state: AppState) -> Router {
    // ── 受保护路由（需要 Bearer Token）──
    // Axum 0.7 使用的是 matchit 0.7，路径参数语法为 `:id`（0.8 才改为 `{id}`）。
    let protected_routes = Router::new()
        .route(
            "/api/v1/documents",
            get(handler::book_handler::list_books).post(handler::book_handler::create_book),
        )
        .route(
            "/api/v1/documents/search",
            get(handler::book_handler::search_books),
        )
        .route(
            "/api/v1/documents/upload",
            // 仅上传路由放开较大的 body 上限
            post(handler::book_handler::upload_book)
                .layer(handler::book_handler::upload_body_limit()),
        )
        .route(
            "/api/v1/documents/:id",
            get(handler::book_handler::get_book)
                .put(handler::book_handler::update_book)
                .delete(handler::book_handler::delete_book),
        )
        .route(
            "/api/v1/documents/:id/file",
            get(handler::book_handler::download_book),
        )
        .route_layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::require_auth,
        ));

    Router::new()
        .route("/health", get(handler::health_handler::health_check))
        .route(
            "/api/v1/auth/register",
            post(handler::auth_handler::register),
        )
        .route("/api/v1/auth/login", post(handler::auth_handler::login))
        .merge(protected_routes)
        .with_state(state)
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    // 初始化错误报告：自动捕获 SpanTrace + 彩色输出
    color_eyre::install()?;

    // 加载 .env 文件（不存在时静默跳过）
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "yunge=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .with(tracing_error::ErrorLayer::default())
        .init();

    let config = AppConfig::from_env();
    let addr = format!("0.0.0.0:{}", config.server.port);
    let db = db::init_pool(&config.database_url).await?;

    let bcrypt_cost = config.bcrypt_cost;
    let state = build_state(config, db, bcrypt_cost);
    let api_router = build_api_router(state);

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
