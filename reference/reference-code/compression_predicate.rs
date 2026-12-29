//! 参考模式：压缩层白名单（排除 PDF / EPUB / ZIP 等已压缩内容）
//!
//! - **来源**: https://github.com/stumpapp/stump
//!   - `apps/server/src/http_server.rs`（`CompressionLayer::new().compress_when(...)`，
//!     `NotForContentType` 排除 epub/zip/pdf/octet-stream 等，L86-113）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1a（HTTP 中间件）、`16-S3存储方案.md`
//! - **适配说明**: 云阁 P0 只做 API + 原始 PDF 下载；PDF/EPUB/ZIP 本身已压缩，
//!   再压缩浪费 CPU/内存，且可能去掉 `Content-Length` 影响下载进度/断点续传
//!   （Stump 注释中明确提到移动端下载进度问题）。是否启用压缩层由 P0/P1 决定；
//!   若启用，按下面白名单排除二进制内容类型。Range 请求场景不要压缩流式响应。

use axum::Router;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::compression::CompressionLayer;

/// 仅压缩文本/JSON 等可压缩类型；二进制/已压缩类型直接透传。
pub fn compression_layer() -> CompressionLayer<impl Predicate> {
    let predicate = DefaultPredicate::new()
        .and(NotForContentType::const_new("application/pdf"))
        .and(NotForContentType::const_new("application/epub+zip"))
        .and(NotForContentType::const_new("application/zip"))
        .and(NotForContentType::const_new("application/octet-stream"));

    CompressionLayer::new().compress_when(predicate)
}

/// 挂载示意（依赖 `tower-http` 的 `compression` feature）。
#[allow(dead_code)]
fn with_compression(router: Router) -> Router {
    router.layer(compression_layer())
}
