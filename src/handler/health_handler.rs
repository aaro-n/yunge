//! 健康检查端点 — GET /health（阶段 2: 含数据库检测）

use axum::{extract::State, http::StatusCode, Json};
use serde_json::{json, Value};

use crate::AppState;

/// 返回健康状态 JSON，包含数据库连通性
pub async fn health_check(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let db_ok = sqlx::query("SELECT 1").fetch_one(&state.db).await.is_ok();
    let status = if db_ok { "ok" } else { "degraded" };

    (StatusCode::OK, Json(json!({
        "status": status,
        "db": db_ok,
    })))
}
