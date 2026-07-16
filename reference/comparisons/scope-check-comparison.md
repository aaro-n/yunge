# 代码溯源与实现对比：API Key 权限范围 (Scope)

本文件旨在对比 `Tauri` 项目中 ACL (访问控制列表) 的设计思想，以及本项目根据该思想适配的、用于 Web API 的权限范围检查中间件。

- **源项目**: `tauri-apps/tauri`
- **源文件**: `/home/li/book/reference/projects/tauri/examples/api/src-tauri/tauri.conf.json`
- **本项目实现**: [`../reference-code/middleware_scope_check.rs`](../reference-code/middleware_scope_check.rs)

---

## 1. 核心思想 (思想借鉴)

Tauri 作为一个桌面端框架，其安全模型的核心思想之一是**默认拒绝**和**最小权限**。前端的 JavaScript 代码默认不能调用任何后端的 Rust 函数，除非在 `tauri.conf.json` 的 `allowlist` (白名单) 中被明确授权。我们将此思想平移到 Web API 的 API Key 权限管理上：一个 API Key 默认没有任何权限，除非在创建时被授予了明确的权限范围 (Scopes)。

---

## 2. 原始参考 (`Tauri` 的 `allowlist` 配置)

以下是从 `Tauri` 项目示例中提取的 `allowlist` 配置片段。它展示了如何以白名单的形式，精确控制前端可以访问的 API。

```json
// Filename: /home/li/book/reference/projects/tauri/examples/api/src-tauri/tauri.conf.json

"tauri": {
  "allowlist": {
    "all": false, // 首先，默认禁用所有 API
    "fs": {
      "all": false,
      "readFile": true, // 只允许读取文件
      "scope": ["$APP/*"] // 且只能读取应用目录下的文件
    },
    "shell": {
      "all": false,
      "open": true // 只允许打开外部链接
    },
    "window": {
      "all": false,
      "close": true, // 只允许关闭窗口
      "maximize": true,
      "setTitle": true,
      "unmaximize": true
    }
  },
  // ...
}
```

**分析**:
- 这种声明式的、默认拒绝的配置，提供了一个非常强大的安全边界。
- 我们要借鉴的不是它的具体语法，而是其“为每个客户端（这里是WebView）配置一套独立的、最小化的权限集”的核心安全哲学。

---

## 3. 本项目 Rust 实现 (Axum 中间件)

本项目将此思想转化为一个 Axum 中间件。API Key 在数据库中与一组 `scopes` (如 `books:read`, `books:write`) 关联。当请求到来时，一个中间件会检查该 Key 拥有的 `scopes` 是否包含了当前路由所要求的 `scope`。

```rust
// Filename: src-rust-reference-code/middleware_scope_check.rs

//! 参考代码：API Key 权限范围 (Scope) 检查中间件
//!
//! - **对齐**: 本代码是对 `tauri-apps/tauri` 项目中 ACL (Access Control List) 设计思想的 Axum 中间件化实现。
// ... (完整的参考代码)
use axum::{
    async_trait,
    extract::{FromRequestParts, State},
    http::{request::Parts, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
// ...

// 在 handler 中使用这个 Extractor 来声明所需的权限。
pub struct Scope(pub &'static str);

// 核心：Scope 检查中间件
pub async fn scope_check_middleware<B>(
    request: Request<B>,
    next: Next<B>,
) -> Result<Response, StatusCode> {
    // ...
    // 从请求 extensions 中获取路由声明的权限要求
    let required_scope = ...;
    
    // 从请求 extensions 中获取认证中间件注入的用户上下文
    let user_context = ...;

    // 检查用户是否拥有所需权限
    if user_context.scopes.contains(required_scope) {
        Ok(next.run(request).await) // 有权限，放行
    } else {
        Err(StatusCode::FORBIDDEN) // 无权限，拒绝
    }
}
```

**对比总结**:
- **共同点**: 都实现了“最小权限”和“白名单”的安全哲学。
- **差异与改进**: 本项目将 Tauri 的**静态配置**思想，转化为了一个**动态的、数据库驱动的**权限检查系统。Tauri 的 allowlist 在编译时确定，而我们的 Scope 系统在运行时根据数据库中存储的 API Key 信息进行判断，更加灵活，适用于多租户、多权限等级的 Web 服务场景。
