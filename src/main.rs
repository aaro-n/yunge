//! 云阁 Book Server — 入口
//!
//! 阶段 1（Hello World）：启动 Axum HTTP 服务，提供首页和健康检查端点。
//! 参考：[axum-harness](https://github.com/openclosed-org/axum-harness)
//!        [clean-axum](https://github.com/kigawas/clean-axum)

mod config;
mod handler;

use axum::{routing::get, Router};
use config::AppConfig;
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// 全局共享状态（阶段 1 最小版：仅持有配置）
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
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

    // 3. 组装路由
    let app = Router::new()
        .route("/", get(handler::page_handler::index))
        .route("/health", get(handler::health_handler::health_check))
        .with_state(AppState {
            config: Arc::new(config),
        })
        .layer(TraceLayer::new_for_http());

    // 4. 启动
    tracing::info!("云阁 Book Server 启动 → http://{}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
