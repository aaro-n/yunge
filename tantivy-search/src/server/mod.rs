//! Service shell (S1-C, ADR-009).
//!
//! Routes stay thin and only expose process-level endpoints. Business write and
//! search endpoints remain S2 work and must not call Tantivy from a handler.

pub mod config;
pub mod error;
pub mod request_id;
pub mod routes;
pub mod shutdown;

use std::sync::Arc;

use axum::Router;
use tower_http::trace::TraceLayer;

use crate::server::config::Config;

/// Shared state for the HTTP shell.
#[derive(Clone)]
pub struct AppState {
    pub build: Arc<BuildInfo>,
}

/// Build and contract versions reported by `GET /version`.
#[derive(Debug, Clone)]
pub struct BuildInfo {
    pub engine_version: &'static str,
    pub api_version: &'static str,
    pub profile_id: &'static str,
    pub normalizer_version: &'static str,
    pub tantivy_version: &'static str,
}

impl BuildInfo {
    pub fn current() -> Self {
        Self {
            engine_version: env!("CARGO_PKG_VERSION"),
            api_version: crate::API_VERSION,
            profile_id: crate::PROFILE_ID,
            normalizer_version: crate::NORMALIZER_VERSION,
            tantivy_version: crate::TANTIVY_VERSION,
        }
    }
}

/// Builds the router without binding a socket, so contract tests can use it.
pub fn app(state: AppState) -> Router {
    Router::new()
        .merge(routes::router())
        .fallback(routes::not_found)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Runs the HTTP shell until a shutdown signal is received.
pub async fn serve(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&config.data_dir)?;
    let state = AppState {
        build: Arc::new(BuildInfo::current()),
    };
    let app = app(state);
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    tracing::info!(
        bind = %config.bind,
        data_dir = %config.data_dir.display(),
        worker_threads = config.worker_threads,
        "listening"
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown::shutdown_signal())
        .await?;
    Ok(())
}
