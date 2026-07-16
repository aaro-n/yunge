//! 参考代码：API Key 权限范围 (Scope) 检查中间件
//!
//! - **对齐**: 本代码是对 `tauri-apps/tauri` 项目中 ACL (Access Control List) 设计思想的 Axum 中间件化实现。
//!   - **源项目路径**: `/home/li/book/reference/projects/tauri/` (见 `tauri.conf.json` 的 `allowlist` 功能)
//!   - **核心思想**: Tauri 能以白名单形式精确控制前端可调用的 Rust 函数。我们将此思想平移到 Web API 的 API Key 权限管理上。
//!   - **本项目适配**: 设计了一个 `scope_check_middleware`，它从请求的 `extensions` 中读取由上层中间件注入的 `UserContext`（包含用户拥有的 scopes）和路由自身声明的 `Scope`（需要的权限），然后进行比对。这是一个灵活且可扩展的权限检查模式。
//!
//! - **目的**:
//!   - 为通过 API Key 认证的用户实现细粒度的权限控制，遵循最小权限原则。

use axum::{
    async_trait,
    extract::{FromRequestParts, State},
    http::{request::Parts, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::collections::HashSet;
use std::sync::Arc;

// --- 1. 在认证后注入的用户上下文 ---

/// 这个结构体应由你的主认证中间件（验证 API Key 或 Session Token 后）注入。
/// 为了演示，我们在这里手动定义它。
#[derive(Debug, Clone)]
pub struct UserContext {
    pub user_id: i64,
    pub scopes: Arc<HashSet<String>>,
}

// --- 2. 用于声明路由所需权限的 Extractor ---

/// 在 handler 中使用这个 Extractor 来声明所需的权限。
/// 例如: `Scope("books:write")`
pub struct Scope(pub &'static str);

// --- 3. 核心：Scope 检查中间件 ---

pub async fn scope_check_middleware<B>(
    request: Request<B>,
    next: Next<B>,
) -> Result<Response, StatusCode> {
    // 从请求的 extensions 中获取由上一个中间件（或 extractor）声明的权限要求
    let required_scope = request.extensions().get::<Arc<Scope>>();

    // 如果该路由没有声明权限要求，直接放行
    let required_scope = match required_scope {
        Some(scope) => scope.0,
        None => return Ok(next.run(request).await),
    };

    // 从请求的 extensions 中获取由主认证中间件注入的用户上下文
    let user_context = request
        .extensions()
        .get::<UserContext>()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?; // 如果没有用户上下文，说明中间件顺序错了

    // 检查用户是否拥有所需权限
    if user_context.scopes.contains(required_scope) {
        // 有权限，放行
        Ok(next.run(request).await)
    } else {
        // 无权限，拒绝
        Err(StatusCode::FORBIDDEN)
    }
}

// --- 4. 一个辅助函数，用于将 Scope 声明附加到路由上 ---
// axum 的路由层（layer）不能直接传递每个路由独有的数据，
// 所以我们用一个简单的中间件来将 Scope "注入" 到请求的 extensions 中。
pub fn require_scope(scope: &'static str) -> axum::routing::MethodRouter {
    axum::routing::post(|| async {}).layer(axum::middleware::from_fn(
        move |mut request: Request<_>, next: Next<_>| async move {
            request.extensions_mut().insert(Arc::new(Scope(scope)));
            next.run(request).await
        },
    ))
}


/*
--- 使用示例 ---

// 在 main.rs 或 api 模块中:

async fn create_book_handler() -> &'static str {
    "Book created"
}

async fn delete_book_handler() -> &'static str {
    "Book deleted"
}

// 假设我们有一个 `auth_middleware` 负责验证 token/key 并注入 `UserContext`

let app = Router::new()
    .route("/books", post(create_book_handler).layer(axum::middleware::from_fn(
        // 将 "books:write" 权限要求注入到请求中
        |mut req, next| async {
            req.extensions_mut().insert(Arc::new(Scope("books:write")));
            next.run(req).await
        }
    )))
    .route("/books/:id", delete(delete_book_handler).layer(axum::middleware::from_fn(
        // 将 "books:delete" 权限要求注入到请求中
        |mut req, next| async {
            req.extensions_mut().insert(Arc::new(Scope("books:delete")));
            next.run(req).await
        }
    )))
    .route_layer(middleware::from_fn(auth_middleware)) // 主认证中间件
    .route_layer(middleware::from_fn(scope_check_middleware)); // 权限检查中间件
*/
