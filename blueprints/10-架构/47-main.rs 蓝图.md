# main.rs 蓝图 — 应用入口完整设计（部分历史；现行以 `79` 单 crate 为准）

> 🔴 **历史/过时声明（2026-12-29，`55` D-45/D-48）**：本文包含 **EventBus、Redis、旧 `/api/v1` 路由与 `book-server` 名称**，均为已废止/历史设计；**不得照搬**。
> **P0 入口要求**：单 crate `src/main.rs`；初始化顺序：配置（加载后校验生产 JWT 密钥，缺失/默认值直接失败）→ PG19 连接池 → S3 → JWT/Router → 监听 → 优雅关闭；**不初始化 Redis/事件总线/编译期解析器**。
> 目录与基座见 `79` §4；数据库见 `04`；S3 见 `16`；认证见 `15` §零。
>
> **定位**：本文原本汇总 `06`/`09`/`44`/`38`/`46` 中的入口设计，作为历史参考。
> **更新日期**：2026-12-29（标历史并加现行入口要点）

---

---

# 历史方案（已弃用，仅作来源与演进脉络）

> 以下为旧 `main.rs` 入口蓝图原文（含 EventBus/Redis/旧路由），保留用于追溯方案形成过程；**已弃用，不再作为执行依据，禁止照此实现**。与顶部现行入口要点及 `79` 冲突时，以现行口径为准。

## 一、设计原则

```
1. main.rs < 100 行（只做编排，不做业务）
2. 优雅的 shutdown（SIGINT/SIGTERM）
3. 所有初始化失败都返回 ExitCode（不 panic）
4. 配置加载 → 基础设施初始化 → 组装 Router → bind → serve
```

---

## 二、完整实现

```rust
// src/main.rs

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use tokio::signal;
use tracing::info;

mod config;
mod db;
mod domain;
mod handler;
mod infrastructure;
mod middleware;
pub mod openapi;
pub mod pdf;
pub mod repository;
pub mod service;
pub mod sync;
pub mod util;

use crate::config::AppConfig;
use crate::db::init_pool;
use crate::infrastructure::{init_redis, init_s3, EventBus};
use crate::middleware::build_middleware_stack;
use crate::openapi::ApiDoc;
use crate::util::errors::AppError;

/// 全局应用状态，注入到所有 handler 中
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: sqlx::PgPool,
    pub redis: Option<redis::aio::ConnectionManager>,
    pub s3: aws_sdk_s3::Client,
    pub event_bus: Arc<EventBus>,
}

#[tokio::main]
async fn main() -> ExitCode {
    // 1. 加载配置
    let config = match AppConfig::load() {
        Ok(c) => Arc::new(c),
        Err(e) => {
            eprintln!("配置加载失败: {}", e);
            return ExitCode::FAILURE;
        }
    };

    // 2. 初始化 tracing
    util::logger::init_tracing(&config.log);
    info!(version = env!("CARGO_PKG_VERSION"), "book-server 启动中...");

    // 3. 初始化数据库
    let db_pool = match init_pool(&config.database).await {
        Ok(pool) => pool,
        Err(e) => {
            tracing::error!(error = %e, "数据库初始化失败");
            return ExitCode::FAILURE;
        }
    };

    // 4. 初始化 Redis（可选，失败不阻塞）
    let redis = init_redis(&config.redis).await.ok();
    if redis.is_none() {
        tracing::warn!("Redis 初始化失败，降级为无缓存模式");
    }

    // 5. 初始化 S3
    let s3 = match init_s3(&config.s3).await {
        Ok(client) => client,
        Err(e) => {
            tracing::error!(error = %e, "S3 初始化失败");
            return ExitCode::FAILURE;
        }
    };

    // 6. 初始化事件总线
    let event_bus = Arc::new(EventBus::new(1024));

    // 7. 启动后台订阅者
    spawn_subscribers(&event_bus, &db_pool, &redis).await;

    // 8. 构建 AppState
    let state = AppState {
        config: config.clone(),
        db: db_pool.clone(),
        redis: redis.clone(),
        s3,
        event_bus: event_bus.clone(),
    };

    // 9. 组装 Router
    let app = build_router(state);

    // 10. bind 并启动服务器
    let addr = SocketAddr::from(([0, 0, 0, 0], config.server.port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!(error = %e, "端口绑定失败");
            return ExitCode::FAILURE;
        }
    };

    info!(addr = %addr, "HTTP 服务已启动");

    // 11. 优雅 shutdown
    let server = axum::serve(listener, app);
    if let Err(e) = server.with_graceful_shutdown(shutdown_signal()).await {
        tracing::error!(error = %e, "服务器异常退出");
        return ExitCode::FAILURE;
    }

    info!("book-server 已安全关闭");
    ExitCode::SUCCESS
}

/// 构建 Router（handler 注册 + OpenAPI + Swagger UI）
fn build_router(state: AppState) -> axum::Router {
    use utoipa_axum::router::OpenApiRouter;
    use utoipa_axum::routes;
    use utoipa_swagger_ui::SwaggerUi;

    // 业务路由（通过 OpenApiRouter 自动收集 OpenAPI 文档）
    let (api_router, api_doc) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(handler::auth_handler::login))
        .routes(routes!(handler::auth_handler::register))
        .routes(routes!(handler::document_handler::upload))
        .routes(routes!(handler::document_handler::list))
        .routes(routes!(handler::annotation_handler::create))
        .routes(routes!(handler::annotation_handler::list))
        .routes(routes!(handler::annotation_handler::get))
        .routes(routes!(handler::annotation_handler::delete))
        .routes(routes!(handler::search_handler::search))
        .routes(routes!(handler::sync_handler::pull_annotations))
        .routes(routes!(handler::sync_handler::push_annotations))
        .routes(routes!(handler::sync_handler::get_progression))
        .routes(routes!(handler::sync_handler::put_progression))
        .routes(routes!(handler::opds_handler::catalog_v1))
        .routes(routes!(handler::opds_handler::catalog_v2))
        .routes(routes!(handler::opds_handler::search_v1))
        .routes(routes!(handler::opds_handler::search_v2))
        .routes(routes!(handler::admin_handler::health))
        .split_for_parts();

    // 非 OpenAPI 路由（兼容层 + 静态文件）
    let compat_router = axum::Router::new()
        .nest("/koreader-sync", handler::koreader_handler::router())
        .nest("/kobo", handler::kobo_handler::router())
        .nest("/webdav", handler::webdav_handler::router());

    // Swagger UI + ReDoc
    let docs_router = axum::Router::new()
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", api_doc.clone()))
        .merge(utoipa_redoc::Redoc::with_url("/redoc", api_doc));

    // 根路由组装
    axum::Router::new()
        .nest("/api/v1", api_router)
        .nest("/opds", handler::opds_handler::router())
        .merge(compat_router)
        .merge(docs_router)
        .route("/health", axum::routing::get(handler::admin_handler::health))
        .route("/.well-known/book-server", axum::routing::get(handler::admin_handler::well_known))
        .layer(build_middleware_stack())
        .with_state(state)
}

/// 启动后台事件订阅者
async fn spawn_subscribers(
    bus: &Arc<EventBus>,
    pool: &sqlx::PgPool,
    redis: &Option<redis::aio::ConnectionManager>,
) {
    // 缓存失效订阅者
    if let Some(redis) = redis.clone() {
        crate::subscribers::cache_invalidator::CacheInvalidator::new(redis, bus)
            .spawn();
    }

    // SSE 推送订阅者
    crate::subscribers::sse_notifier::SseNotifier::new(bus)
        .spawn();

    // 审计日志订阅者
    crate::subscribers::audit_logger::AuditLogger::new(pool.clone(), bus)
        .spawn();

    // 搜索索引订阅者（仅在启用 tantivy feature 时）
    #[cfg(feature = "search-tantivy")]
    {
        // crate::subscribers::search_indexer::SearchIndexer::new(...).spawn();
    }

    info!("后台事件订阅者已启动");
}

/// 优雅 shutdown 信号处理
async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => info!("收到 Ctrl+C，开始优雅关闭..."),
        _ = terminate => info!("收到 SIGTERM，开始优雅关闭..."),
    }
}
```

---

## 三、模块归属澄清

| 代码 | 归属文件 | 说明 |
|------|---------|------|
| `AppState` | `src/main.rs` | 全局状态，所有 handler 共享 |
| `build_router()` | `src/main.rs` | 路由组装入口 |
| `spawn_subscribers()` | `src/main.rs` | 后台任务启动 |
| `shutdown_signal()` | `src/main.rs` | 信号处理 |
| `OpenApiRouter` | `src/openapi/mod.rs` | ApiDoc 宏定义（见 `46-OpenAPI规范生成.md`） |
| `init_pool()` | `src/db/mod.rs` | 数据库初始化（见 `44-数据库连接池.md`） |
| `init_redis()` | `src/infrastructure/redis.rs` | Redis 初始化 |
| `init_s3()` | `src/infrastructure/s3.rs` | S3 初始化 |
| `EventBus` | `src/infrastructure/event_bus.rs` | 事件总线（见 `37-事件总线与副作用.md`） |
| `build_middleware_stack()` | `src/middleware/mod.rs` | 中间件链组装 |

---

## 四、启动流程图

```
main()
  │
  ├─ 1. AppConfig::load()           → 环境变量 + YAML 文件
  │
  ├─ 2. init_tracing()              → tracing_subscriber::fmt::init()
  │
  ├─ 3. init_pool()                 → sqlx::PgPool + 迁移
  │
  ├─ 4. init_redis()                → redis::Client (可选，失败降级)
  │
  ├─ 5. init_s3()                   → aws_sdk_s3::Client
  │
  ├─ 6. EventBus::new(1024)         → tokio::broadcast
  │
  ├─ 7. spawn_subscribers()         → CacheInvalidator / SSE / Audit
  │
  ├─ 8. AppState { ... }            → 组装全局状态
  │
  ├─ 9. build_router()              → OpenApiRouter + 兼容层 + Swagger
  │     │
  │     ├─ /api/v1/*                → REST API（带 OpenAPI 文档）
  │     ├─ /opds/*                  → OPDS 协议
  │     ├─ /koreader-sync/*         → KOReader 兼容
  │     ├─ /kobo/*                  → Kobo 兼容
  │     ├─ /webdav/*                → WebDAV 兼容
  │     ├─ /swagger-ui              → Swagger UI
  │     ├─ /redoc                   → Redoc 文档
  │     ├─ /health                  → 健康检查
  │     └─ /.well-known/book-server → 服务发现
  │
  ├─ 10. TcpListener::bind()        → 0.0.0.0:8080
  │
  └─ 11. axum::serve().with_graceful_shutdown() → 等待 SIGINT/SIGTERM
```

---

## 五、错误处理策略

| 初始化步骤 | 失败行为 | ExitCode |
|-----------|---------|:--------:|
| 配置加载 | 打印错误，直接退出 | `FAILURE` |
| 数据库连接 | 打印错误，直接退出 | `FAILURE` |
| Redis 连接 | 警告日志，降级无缓存 | 不退出 |
| S3 连接 | 打印错误，直接退出 | `FAILURE` |
| 端口绑定 | 打印错误，直接退出 | `FAILURE` |
| 运行中 panic | `panic = "abort"`（见 `39-Cargo.toml`） | `FAILURE` |

---

## 六、环境变量覆盖

```bash
# 数据库连接（最高优先级）
BOOK_SERVER_DATABASE_URL=postgres://user:pass@host:5432/db

# 服务器端口
BOOK_SERVER_PORT=8080

# 日志级别
RUST_LOG=info,book_server=debug,sqlx=warn

# SQLx 离线模式（CI 构建）
SQLX_OFFLINE=true

# 配置文件路径（覆盖默认 ./config/app.yaml）
BOOK_SERVER_CONFIG=/etc/book-server/app.yaml
```

详见 `48-配置管理实现.md`。
