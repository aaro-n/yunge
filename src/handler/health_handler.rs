//! 健康检查端点 — GET /health
//!
//! 浏览器访问 → HTML 页面
//! curl/API 调用 → JSON

use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse, Json, Response},
};
use serde_json::json;

use crate::AppState;

pub async fn health_check(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Response {
    let db_ok = sqlx::query("SELECT 1").fetch_one(&state.db).await.is_ok();
    let status = if db_ok { "ok" } else { "degraded" };

    let accept = headers
        .get("accept")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if accept.contains("text/html") {
        let color = if db_ok { "#22c55e" } else { "#f59e0b" };
        let bg_rgba = if db_ok { "34,197,94" } else { "245,158,11" };
        return Html(format!(
            "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"UTF-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1.0\"><title>云阁 · 健康检查</title><style>body{{font-family:system-ui,sans-serif;background:#0f172a;color:#e2e8f0;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0}}div{{text-align:center}}h1{{font-size:3rem;margin:0}}p{{color:#94a3b8}}span{{display:inline-block;margin-top:1rem;padding:.2em .8em;border-radius:999px;font-size:.85rem;background:rgba({bg_rgba},.15);border:1px solid {color}}}</style></head><body><div><h1>☁️ 云阁</h1><p>Yunge Book Server</p><span>{status}</span><p style=\"font-size:.75rem;margin-top:2rem\">DB: {db_ok} · Rust/Axum</p></div></body></html>"
        )).into_response();
    }

    (StatusCode::OK, Json(json!({"status": status, "db": db_ok}))).into_response()
}
