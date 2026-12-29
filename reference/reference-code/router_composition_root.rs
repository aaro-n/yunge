//! 参考模式：API 组合根（build_router + feature router 合并 + OpenAPI / SPA 回退）
//!
//! - **来源**:
//!   - https://github.com/microsoft/task-list.rs
//!     - `api/src/lib.rs`（`build_router`、`/api` 嵌套、Swagger、SPA fallback，L30-48）
//!     - `api/src/routes/mod.rs`（`/api/openapi.json` + RFC7807 404 fallback）
//!   - https://github.com/launchbadge/realworld-axum-sqlx
//!     - `src/http/mod.rs`（各业务模块暴露 `router()` 后 `.merge()`，L95-105）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1a（`api/routes.rs`）、`55` D-53
//! - **适配说明**: 云阁目标为 Axum 0.8（路径参数 `{id}`，不再用 `:id`）。
//!   P0 不需要 Swagger UI / utoipa；保留结构位置，等 `46-OpenAPI规范生成.md` 任务接入。
//!   每个 feature 在自己目录暴露 `router() -> Router<AppState>`，`api/routes.rs` 只 `.merge()`。

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::api::middleware;
use crate::base::error::AppError;
use crate::features;
use crate::AppState;

/// 组合根：只做路由装配与全局中间件，不写业务规则/SQL。
pub fn build_router(state: AppState, web_dist: &str) -> Router {
    let api = Router::new()
        .route("/health", get(|| async { StatusCode::NO_CONTENT }))
        // 每个 feature 暴露公开 router；顺序只影响可读性。
        .merge(features::documents::router())
        .merge(features::reading::router())
        // 未匹配的 /api/* 返回统一 RFC 9457 404，而不是 SPA HTML。
        .fallback(not_found)
        .layer(axum::middleware::from_fn(middleware::request_id))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::require_auth,
        ));

    let router = Router::new().nest("/api/v1", api).with_state(state);

    // 前端构建产物存在时才托管；否则保持 API-only（开发时由 Vite 提供 HMR）。
    let index = std::path::Path::new(web_dist).join("index.html");
    if index.exists() {
        router
            .nest_service(
                "/assets",
                ServeDir::new(std::path::Path::new(web_dist).join("assets")),
            )
            .fallback_service(ServeFile::new(index))
    } else {
        router
    }
    .layer(TraceLayer::new_for_http())
}

async fn not_found() -> impl IntoResponse {
    // 示意：实际使用 base::error::AppError::NotFound 的 IntoResponse。
    AppError::NotFound
}

// feature 侧（如 src/features/documents/mod.rs）：
//
// pub fn router() -> Router<AppState> {
//     Router::new()
//         .route("/documents", get(list_documents).post(create_document))
//         .route("/documents/{id}", get(get_document))
// }
//
// handler 用 `State<AppState>` 与 `UserContext` 提取器；SQL 写在 feature 内。
#[allow(dead_code)]
async fn _handler_example(State(_state): State<AppState>) -> impl IntoResponse {
    StatusCode::OK
}
