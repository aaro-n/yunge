//! 参考模式：Request-ID 中间件 + 请求作用域日志字段
//!
//! - **来源**: https://github.com/AngusGMorrison/realworld-go
//!   - `internal/inbound/rest/middleware/request_id.go`（UUIDv4 生成、Header `Request-ID`，L10-30）
//!   - `internal/inbound/rest/middleware/logging.go`（request-scoped logger 注入，L25-61）
//!   - `internal/inbound/rest/api/v0/json_error.go`（错误体携带 `id` 便于排障）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`log.rs` 仅值/span）与 §2.1a
//!   （`api/middleware.rs` 处理 HTTP 头）；`43-错误处理策略.md`
//! - **适配说明**: Go 项目把 request id 放 Fiber `Locals`；Axum 0.8 用请求扩展 +
//!   `tracing::Span` + 响应头。云阁 `base/log.rs` 不依赖 axum，HTTP 头逻辑统一放在
//!   `api/middleware.rs`；不要把 request id 拼进业务错误文本，按 RFC 9457 可作扩展字段。
//!
//! 注意：生成器使用 UUIDv4（来源项目注释：默认 fast generator 会泄漏请求序号，
//! 所以改用 UUIDv4）；上游已传入合法 ID 时透传，便于网关链路追踪。

use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use tracing::Instrument;
use uuid::Uuid;

const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// 请求扩展中的 request id 值（handler / 错误响应可读取）。
#[derive(Clone, Debug)]
pub struct RequestId(pub String);

/// Axum 中间件：读取/生成 request id → 写入请求扩展 → 回写响应头 → 绑定 tracing span。
pub async fn request_id_middleware(mut req: Request, next: Next) -> Response {
    let request_id = req
        .headers()
        .get(&REQUEST_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    req.extensions_mut().insert(RequestId(request_id.clone()));

    let span = tracing::info_span!(
        "http_request",
        request_id = %request_id,
        method = %req.method(),
        path = %req.uri().path()
    );

    let mut response = next.run(req).instrument(span).await;

    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert(REQUEST_ID_HEADER, value);
    }
    response
}

// 错误响应可把 request_id 作为 RFC 9457 扩展字段（避免把内部细节拼进 detail）：
//
// #[derive(Serialize)]
// struct ProblemDetails {
//     #[serde(rename = "type")]
//     type_uri: &'static str,
//     title: &'static str,
//     status: u16,
//     #[serde(skip_serializing_if = "Option::is_none")]
//     detail: Option<String>,
//     #[serde(skip_serializing_if = "Option::is_none")]
//     request_id: Option<String>,
// }
