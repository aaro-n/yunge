//! S1-C process endpoints: liveness, readiness, and build information.

use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;

use crate::server::{error::AppError, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route("/version", get(version))
}

#[derive(Debug, Serialize)]
struct LiveResponse {
    status: &'static str,
}

async fn live() -> Json<LiveResponse> {
    Json(LiveResponse { status: "ok" })
}

#[derive(Debug, Serialize)]
struct ReadyResponse {
    status: &'static str,
}

async fn ready() -> Result<Json<ReadyResponse>, AppError> {
    // S1-C has no index lifecycle yet. Fail closed instead of pretending an
    // index is available; S2 replaces this with a manifest/reader check.
    Err(AppError::IndexNotReady)
}

#[derive(Debug, Serialize)]
struct VersionResponse {
    engine_version: &'static str,
    api_version: &'static str,
    profile_id: &'static str,
    normalizer_version: &'static str,
    tantivy_version: &'static str,
}

async fn version(State(state): State<AppState>) -> Json<VersionResponse> {
    let build = &state.build;
    Json(VersionResponse {
        engine_version: build.engine_version,
        api_version: build.api_version,
        profile_id: build.profile_id,
        normalizer_version: build.normalizer_version,
        tantivy_version: build.tantivy_version,
    })
}

/// Fallback for unknown routes, using the same RFC 9457 envelope.
pub async fn not_found() -> AppError {
    AppError::NotFound
}
