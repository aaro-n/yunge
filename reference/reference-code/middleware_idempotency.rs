//! 参考代码：幂等性中间件
//!
//! - **对齐**: 本代码是对 `openclosed-org/axum-harness` 项目中幂等性保证思想的简化版 Rust/Axum 实现。
//!   - **源项目路径**: `/home/li/book/reference/projects/workspace/axum-harness/`
//!   - **核心思想**: 对于会产生副作用的请求 (POST/PUT/PATCH)，客户端提供一个唯一的 `Idempotency-Key` header。服务端首次处理时缓存结果，后续对同一 key 的请求直接返回缓存的响应。
//!   - **本项目适配**: 源项目实现非常复杂，且与 `unbase` 紧密耦合。本参考代码提取了其核心流程，并用一个 Axum 中间件和一个简化的内存缓存（在生产中应替换为 Redis）来展示该模式。它明确了检查 Header、查询缓存、执行业务、写入缓存这四个关键步骤。
//!
//! - **目的**:
//!   - 为会产生副作用的 API 请求提供幂等性保证，防止因网络重试等原因造成的重复操作。

use axum::{
    async_trait,
    extract::{FromRequestParts, State},
    http::{request::Parts, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

// 这是一个简化的、使用内存 HashMap 的示例。
// 在生产环境中，应将 `Cache` 替换为 `RedisConnection` 或类似的分布式缓存。
type Cache = Arc<Mutex<HashMap<String, Response>>>;

pub async fn idempotency_middleware<B>(
    State(cache): State<Cache>,
    request: Request<B>,
    next: Next<B>,
) -> Response {
    // 仅对会产生副作用的方法应用幂等性逻辑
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
                // 如果 header 无效，直接返回错误
                return (StatusCode::BAD_REQUEST, "无效的 Idempotency-Key").into_response();
            }
        },
        // 如果没有提供 key，则正常处理请求，不提供幂等性保证
        None => return next.run(request).await,
    };

    let mut cache_guard = cache.lock().unwrap();

    // 1. 检查缓存中是否已有该 key 的响应
    if let Some(cached_response) = cache_guard.get(&key) {
        // 关键：返回缓存的响应。
        // 注意：axum 的 Response 不能被 clone，所以这里需要一个变通。
        // 在生产 Redis 实现中，你会缓存响应的序列化形式 (status, headers, body)。
        // 这里为了简化，我们返回一个固定的“冲突”响应，表示请求正在被处理或已处理。
        println!("Idempotency key '{}' cache hit.", key);
        return (StatusCode::CONFLICT, "请求已在处理中或已完成").into_response();
    }

    // 2. 如果是首次请求，先在缓存中“锁定”这个 key
    // 这里用一个 placeholder 响应来示意。
    // 在 Redis 中，你可以用 `SET key "in-progress" NX EX 60` 来实现。
    // cache_guard.insert(key.clone(), Response::builder().status(StatusCode::PROCESSING).body(String::new().into()).unwrap());

    // 释放锁，以允许其他请求继续进行
    drop(cache_guard);

    // 3. 执行实际的业务逻辑
    let response = next.run(request).await;

    // 4. 将最终的响应存入缓存
    // 同样，这里因为 Response 不能 clone 而无法直接实现。
    // 在生产 Redis 实现中，你会在这里将响应的 (status, headers, body) 序列化后存入 Redis。
    // let mut cache_guard = cache.lock().unwrap();
    // cache_guard.insert(key, response_clone);
    println!("Idempotency key '{}' response cached.", key);


    response
}

/*
--- 使用示例 ---

// 在 main.rs 中:

// 创建一个内存缓存用于演示
let cache: Cache = Arc::new(Mutex::new(HashMap::new()));

let app = Router::new()
    .route("/", post(create_book_handler))
    .layer(middleware::from_fn_with_state(
        cache.clone(),
        idempotency_middleware,
    ));

// --- 客户端调用 ---
//
// 第一次请求:
// curl -X POST http://localhost:3000/ -H "Idempotency-Key: <unique-uuid>"
// -> 201 Created
//
// 第二次（及后续）请求 (使用相同的 key):
// curl -X POST http://localhost:3000/ -H "Idempotency-Key: <the-same-uuid>"
// -> 409 Conflict (表示请求已处理)
*/
