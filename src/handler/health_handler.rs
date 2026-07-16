//! 健康检查端点 — GET /health

use axum::{http::StatusCode, Json};
use serde_json::{json, Value};

/// 返回简单的健康状态 JSON，供负载均衡器或监控使用
pub async fn health_check() -> (StatusCode, Json<Value>) {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}
