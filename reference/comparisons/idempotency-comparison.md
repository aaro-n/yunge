# 代码溯源与实现对比：幂等性中间件

本文件旨在并排对比 `axum-harness` 项目中关于幂等性（Idempotency）的原始实现，以及本项目根据其核心思想适配的 Rust 参考代码。

- **源项目**: `openclosed-org/axum-harness`
- **源文件**: `/home/li/book/reference/projects/workspace/axum-harness/servers/bff/web-bff/src/http.rs`
- **本项目实现**: [`../reference-code/middleware_idempotency.rs`](../reference-code/middleware_idempotency.rs)

---

## 1. 核心思想

对于会产生副作用的请求 (POST/PUT/PATCH)，客户端提供一个唯一的 `Idempotency-Key` header。服务端首次处理时缓存结果，后续对同一 key 的请求直接返回缓存的响应，防止重复操作。

---

## 2. 原始参考代码 (`axum-harness`)

以下是从 `axum-harness` 中提取的、处理 `Idempotency-Key` header 的核心逻辑片段。

```rust
// Filename: /home/li/book/reference/projects/workspace/axum-harness/servers/bff/web-bff/src/http.rs

pub fn parse_idempotency_key(
    headers: &HeaderMap,
) -> Result<Option<String>, BffError> {
    let Some(value) = headers.get("Idempotency-Key") else {
        return Ok(None);
    };

    let key = value
        .to_str()
        .map_err(|_| BffError::BadRequest("Idempotency-Key must be valid ASCII".to_string()))?;

    Ok(Some(key.to_string()))
}
```

**分析**:
- 这段代码展示了从请求头中解析 `Idempotency-Key` 的具体实现。
- 它非常严谨，处理了 key 不存在、key 不是有效 ASCII 字符串等边界情况。
- `axum-harness` 的完整实现非常复杂，与 `unbase` 紧密耦合，分散在多个模块中。这段代码是其入口点的最佳代表。

---

## 3. 本项目 Rust 实现

本项目提取了其核心流程，并用一个独立的 Axum 中间件和一个简化的内存缓存（在生产中应替换为 Redis）来展示该模式，使其更具通用性和可读性。

```rust
// Filename: src-rust-reference-code/middleware_idempotency.rs

//! 参考代码：幂等性中间件
//!
//! - **对齐**: 本代码是对 `openclosed-org/axum-harness` 项目中幂等性保证思想的简化版 Rust/Axum 实现。
// ... (完整的参考代码)
use axum::{
    async_trait,
    extract::{FromRequestParts, State},
    http::{request::Parts, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
// ...

pub async fn idempotency_middleware<B>(
    State(cache): State<Cache>,
    request: Request<B>,
    next: Next<B>,
) -> Response {
    if !matches!(
        *request.method(),
        http::Method::POST | http::Method::PUT | http::Method::PATCH
    ) {
        return next.run(request).await;
    }

    let key = match request.headers().get("Idempotency-Key") {
        Some(key) => match key.to_str() {
            Ok(s) if !s.is_empty() => s.to_string(),
            _ => {
                return (StatusCode::BAD_REQUEST, "无效的 Idempotency-Key").into_response();
            }
        },
        None => return next.run(request).await,
    };
    
    // ... 检查缓存、执行业务、写入缓存的逻辑 ...

    let response = next.run(request).await;
    
    // ...
    
    response
}
```

**对比总结**:
- **共同点**: 都围绕 `Idempotency-Key` header 进行处理。
- **差异与改进**: 本项目的实现将该逻辑**封装成了独立的 Axum 中间件**，与业务 handler 完全解耦，更符合 Axum 的编程模型。同时，通过完整的函数骨架，明确了“检查缓存、执行业务、写入缓存”这三个核心步骤，为后续替换成 Redis 提供了清晰的指引。
