# Rust 项目结构 — 代码组织和模块划分（历史参考；现行见 `55` D-45 + `79` §4）

> 🔴 **现行结构唯一口径（2026-12-29）**：**单 crate + `src/base/` + `src/api/` + `src/features/`**（`55` D-45/D-53 + `79` §4）。**不引入 Cargo Workspace、不引入事件总线、不建通用 Repository trait**。目录参考：
>
> ```text
> src/
> ├── main.rs              # 服务端 yunge-server
> ├── bin/yunge.rs         # CLI yunge（短别名 yg；单包多 binary）
> ├── base/                # config.rs database.rs storage.rs auth.rs error.rs log.rs state.rs
> ├── api/                 # routes.rs middleware.rs（不放业务规则）
> └── features/            # 按功能组织，如 users/ documents/ reading/ bookmarks/ annotations/
> ```
>
> ⚠️ **本文以下内容为历史设计（Workspace 多 crate / 事件总线 / 51/49 / Jieba 分词等）**，已被 `79` §3/§4 与 `55` D-45 否决，**不得作为实现依据**；模块结构不得引用 51/49 当权威。
>
> **搜索职责更新（`55` D-37）**：搜索内容抽取/归一化属 **P1/P2**，P0 不实现；在线搜索分词由目标后端决定，Rust 服务不初始化应用层分词器。下方 `segmenter`、词典路由、`jieba-rs` 均为历史方案。
>
> **更新日期**：2026-12-29（按 `79` / D-45 标历史）
>
> **参考基准**：
> - [gotson/komga](https://github.com/gotson/komga) `komga/src/main/kotlin/org/gotson/komga/domain/model/` — 领域模型参考
> - [openclosed-org/axum-harness](https://github.com/openclosed-org/axum-harness) — Axum 结构参考
> - [kigawas/clean-axum](https://github.com/kigawas/clean-axum) — 分层分离参考
> - [microsoft/task-list.rs](https://github.com/microsoft/task-list.rs) — 历史 Workspace 参考（不采用）
> - [stumpapp/stump](https://github.com/stumpapp/stump) — 历史竞品参考

---

---

# 历史方案（已弃用，仅作来源与演进脉络）

> 以下为旧 Rust 项目结构/Workspace/DDD 分层原文，保留用于追溯方案形成过程；**已弃用，不再作为执行依据，禁止按 Workspace/事件总线/旧分层实现**。与顶部现行口径及 `55` / `79` 冲突时，以现行口径为准。

## 🏛️ 分层架构（历史 DDD 图示；现行见顶部）

> 🔴 **以下为 2026-07 历史架构（分层/Workspace/事件总线），已不适用；实际目录只看顶部与 `79` §4。**
>
> **设计原则**：领域核心与基础设施隔离，参考 [Komga](https://github.com/gotson/komga) `domain/model/`（Kotlin DDD）和 [Kavita](https://github.com/Kareadita/Kavita)（C# Layered）。
> **AI 编程友好**：层次清晰 → AI 写代码时知道“放哪”和“不能跨层引用”。
> **旧模块清单（已废止）**：51-模块化切割方案.md，仅历史参考。

```
┌─────────────────────────────────────────────────────────────┐
│  handler/         →  HTTP 边界（Axum Router + 鉴权校验）       │
│                    ↑ 调用 service / domain                   │
├─────────────────────────────────────────────────────────────┤
│  service/         →  应用服务（编排：事务/事件/缓存）           │
│                    ↑ 调用 domain / repository               │
├─────────────────────────────────────────────────────────────┤
│  domain/          →  领域核心（实体/值对象/业务规则/事件）  ★   │
│                    ↕ 依赖 repository 接口，不依赖实现          │
├─────────────────────────────────────────────────────────────┤
│  repository/      →  数据访问接口（trait + sqlx 实现）        │
├─────────────────────────────────────────────────────────────┤
│  infrastructure/  →  S3 / Redis / 搜索引擎 / 第三方协议        │
│     (s3/, redis/, search/, koreader/, kobo/)                │
├─────────────────────────────────────────────────────────────┤
│  util/ / pdf/     →  纯函数工具、PDF 文字提取                  │
└─────────────────────────────────────────────────────────────┘
```

**禁止的引用方向**：
- ❌ `domain/` 不能 import `service/` 或 `handler/`
- ❌ `repository/` 接口不能依赖 sqlx（用 trait 抽象）
- ✅ `handler/` 可以 import `service/` / `domain/` / `repository/`
- ✅ `service/` 可以 import `domain/` / `repository/` / `infrastructure/`

**为什么把 `models/` 升级为 `domain/`？**
- `models/` 只放"数据结构"，`domain/` 放"数据结构 + 业务规则"（如 `Annotation::is_valid()`、`Locator::view_rect()`）
- 业务规则散落在 `service/` 容易让 AI 写成"贫血模型"

---

## 📞 层间数据传输 (DTOs)

为保持各层之间的解耦，我们采用 DTO (Data Transfer Object) 模式进行数据传输，特别是在 `handler` 层和 `service` 层之间。

**原则**:
1.  **`handler` 层**：定义用于 API 请求体和响应体的结构体（DTOs）。这些 DTOs 放置在对应的 handler 文件中，例如 `handler/annotation_handler.rs` 内定义 `CreateAnnotationRequest` 和 `AnnotationResponse`。
2.  **输入验证**：使用 `validator` crate 对请求 DTOs 进行验证。
3.  **`service` 层**：方法的输入和输出应使用 DTOs 或基本类型，**不应直接暴露 `domain` 实体**。
4.  **转换逻辑**：`service` 层内部负责将输入的 DTO 转换为 `domain` 实体进行业务处理，然后将处理结果（`domain` 实体）再转换回响应 DTO。

**示例**:
```rust
// In handler/annotation_handler.rs
#[derive(Deserialize, Validate)]
pub struct CreateAnnotationRequest {
    #[validate(url)]
    pub target_source: String,
    pub body_value: Option<String>,
    // ...
}

pub async fn create_annotation(
    State(state): State<AppState>,
    Json(payload): Json<CreateAnnotationRequest>,
) -> Result<Json<AnnotationResponse>, AppError> {
    payload.validate()?;
    // 调用 service，传入 DTO
    let annotation_response = state.annotation_service.create(payload).await?;
    Ok(Json(annotation_response))
}


// In service/annotation_service.rs
pub async fn create(
    &self, 
    req: CreateAnnotationRequest
) -> Result<AnnotationResponse, AppError> {
    // 1. DTO -> Domain Entity
    let new_annotation = Annotation::new(req.target_source, ...);

    // 2. 调用 repository 执行业务逻辑
    let created_id = self.repo.save(new_annotation).await?;

    // 3. Domain Entity -> DTO
    let response = AnnotationResponse { id: created_id, ... };
    
    Ok(response)
}
```

**好处**：
- **API 契约稳定**：内部领域模型可以自由重构，只要 DTO 保持不变，API 就不受影响。
- **职责清晰**：`handler` 负责 HTTP 和验证，`service` 负责业务编排和模型转换。
- **安全**：避免意外泄露数据库或内部模型的敏感字段。

---

## 🧩 三项目总览

系统由三个**独立 Git 仓库**组成，互不依赖：

| 项目 | 仓库名 | 技术栈 | 定位 |
|------|--------|--------|------|
| **服务端** | `yunge-server` | Rust/Axum + PG19 + S3 | API + 原始文件存储/元数据（P0 不解析） |
| **导入 CLI** | `yunge`（短别名 `yg`） | Rust CLI | P0 只上传原始 PDF；P1 提取/内容包 |
| **阅读器** | `book-reader` | Flutter + Rust FFI | 跨平台阅读 + 本地离线搜索 |

三者唯一联系（P1）：BagIt ZIP 内容包（`72`）；P0 只上传原始 PDF。详见 `14-导入CLI工具.md`。

---

## 📁 服务端项目目录树（历史 Cargo Workspace 结构；现行单 crate 见顶部）

```
book-server/ (Workspace Root — 历史；已否决，见顶部 `79` 单 crate)
│
├── Cargo.toml            # [workspace] members = ["crates/*"]
│
├── crates/
│   │
│   ├── book-server-main    # (二进制) 最终的应用入口
│   │   ├── Cargo.toml      # 依赖所有其他 book-server-* Crates
│   │   └── src/
│   │       ├── main.rs     # 组装 AppState, 启动 Axum 服务
│   │       └── config.rs   # 配置加载、数据库和外部服务初始化
│   │
│   ├── book-server-api     # (库) 表现层
│   │   ├── Cargo.toml      # 依赖 service, domain
│   │   └── src/
│   │       ├── lib.rs      # 模块声明
│   │       ├── router.rs   # Axum Router 构建
│   │       ├── middleware/ # Axum 中间件
│   │       ├── openapi.rs  # utoipa OpenAPI 定义
│   │       └── handlers/   # 所有 HTTP Handler
│   │           ├── auth.rs
│   │           ├── document.rs
│   │           └── ...
│   │
│   ├── book-server-service # (库) 应用层
│   │   ├── Cargo.toml      # 依赖 domain
│   │   └── src/
│   │       ├── lib.rs      # 模块声明
│   │       ├── services/   # 所有业务 Service
│   │       │   ├── auth.rs
│   │       │   └── ...
│   │       └── repositories.rs # 定义所有 Repository Traits (Ports)
│   │
│   ├── book-server-domain  # (库) ★ 领域核心
│   │   ├── Cargo.toml      # 零内部依赖
│   │   └── src/
│   │       └── lib.rs      # 定义所有领域实体和业务规则
│   │
│   └── book-server-infra   # (库) 基础设施层
│       ├── Cargo.toml      # 依赖 service (for traits), domain
│       └── src/
│           ├── lib.rs      # 模块声明
│           ├── postgres/   # PostgreSQL Repository 实现
│           ├── sqlite/     # SQLite Repository 实现
│           ├── s3.rs       # AWS S3 SDK 封装
│           ├── redis.rs    # Redis 客户端封装
│           └── event_bus.rs # 事件总线实现
│
├── tests/                  # 集成测试
├── scripts/                # 脚本
├── config/                 # 配置文件
├── migrations/             # SQL 迁移脚本 (PostgreSQL)
├── migrations-sqlite/      # SQL 迁移脚本 (SQLite)
├── docker-compose.yml
├── Dockerfile
├── .env.example
└── README.md
```

---

## 📄 各文件职责说明

### src/main.rs（应用入口，<50行）

```rust
use axum::Router;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing::info;

mod config;
mod domain;
mod handler;
mod infrastructure;
mod middleware;
mod repository;
mod service;
mod pdf;
mod sync;
mod util;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 1. 加载配置
    let cfg = config::load()?;
    config::init_logger(&cfg);

    // 2. 初始化数据库连接池
    let pool = config::init_db(&cfg).await?;
    sqlx::migrate!("./src/db/migrations")
        .run(&pool).await?;

    // 3. 初始化 Redis
    let redis = config::init_redis(&cfg)?;

    // 4. 初始化 S3 客户端
    let s3 = config::init_s3(&cfg).await;

    // 5. 组装 AppState
    // 在线搜索文本分析交给选定的 PostgreSQL 搜索能力或第三方引擎；
    // 此处不初始化应用层分词器。
    let state = AppState { pool, redis, s3 };

    // 7. 构建路由
    let app = handler::build_routes(state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    // 8. 启动服务器
    let addr = format!("0.0.0.0:{}", cfg.server.port);
    info!("Server listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

/// 应用状态（在 main.rs 中初始化，注入到所有 handler）
///
/// 字段命名约定：所有外部资源（pool/redis/s3） + 业务服务（svc_xxx）+ 共享组件（event_bus）
/// 完整服务字段见 37-事件总线与副作用.md。
pub struct AppState {
    // ===== 外部资源 =====
    pub pool: sqlx::PgPool,
    pub redis: redis::aio::ConnectionManager,
    pub s3: aws_sdk_s3::Client,

    // ===== 共享组件 =====
    pub event_bus: Arc<EventBus>,

    // ===== 业务服务（按需注入，避免 handler 直接持有 repo）=====
    pub auth_service: Arc<service::auth_service::AuthService>,
    pub document_service: Arc<service::document_service::DocumentService>,
    pub annotation_service: Arc<service::annotation_service::AnnotationService>,
    pub search_service: Arc<service::search_service::SearchService>,
    pub opds_service: Arc<service::opds_service::OPDSService>,
    pub sync_service: Arc<service::sync_service::SyncService>,
    pub s3_service: Arc<service::s3_service::S3Service>,
    pub export_service: Arc<service::export_service::ExportService>,
    pub import_service: Arc<service::import_service::ImportService>,
    pub api_key_service: Arc<service::api_key_service::ApiKeyService>,
    pub koreader_service: Arc<service::koreader_service::KoreaderService>,
    pub kobo_service: Arc<service::kobo_service::KoboService>,
    pub webdav_service: Arc<service::webdav_service::WebDavService>,
}
```

### handler/mod.rs（路由注册）

```rust
use axum::{middleware, Router, routing::{get, post, put, delete}};
use super::AppState;

pub fn build_routes(state: AppState) -> Router {
    // ===== OPDS 主干（标准协议）=====
    // 注意：Axum 0.7 用 `:param` 与 `*rest`；`{param}` / `{*rest}` 是 0.8 语法。
    let opds = Router::new()
        .route("/opds/catalog", get(opds_handler::navigation_feed))
        .route("/opds/catalog/*path", get(opds_handler::acquisition_feed))
        .route("/opds/search", get(opds_handler::search_descriptor))
        .route("/opds/catalog/search", get(opds_handler::search_feed))
        .route("/opds/v2/catalog", get(opds_handler::catalog_v2))
        .route("/opds/v2/catalog/search", get(opds_handler::search_v2))
        .route("/opds/acquisition/:id", get(opds_handler::download));

    // ===== 进度同步（OPDS Progression 草案格式）=====
    let progression = Router::new()
        .route("/api/v1/progression", get(progression_handler::list_all))       // GET ?since_version=
        .route("/api/v1/progression/:id",
            get(progression_handler::get).put(progression_handler::update));

    // ===== 标记（W3C Web Annotation + Locator fragments）=====
    let annotations = Router::new()
        .route("/api/v1/annotations", get(annotation_handler::list_by_doc))      // GET ?document_id=&since_version=
        .route("/api/v1/annotations/:id",
            post(annotation_handler::create)
            .put(annotation_handler::update)
            .delete(annotation_handler::delete));

    // ===== 认证（扩展 API）=====
    let auth = Router::new()
        .route("/api/v1/auth/register", post(auth_handler::register))
        .route("/api/v1/auth/login", post(auth_handler::login))
        .route("/api/v1/auth/logout", post(auth_handler::logout))
        .route("/api/v1/auth/me", get(auth_handler::me))
        .route("/api/v1/auth/password", put(auth_handler::change_password));

    // ===== API Key 管理（需认证）=====
    let api_keys = Router::new()
        .route("/api/v1/auth/api-keys",
            get(auth_handler::list_api_keys).post(auth_handler::create_api_key))
        .route("/api/v1/auth/api-keys/:id", delete(auth_handler::delete_api_key))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::require_auth,
        ));

    // ===== 需认证的扩展 API（标记已统一为 W3C Web Annotation）=====
    let api = Router::new()
        .route("/api/v1/documents/upload", post(document_handler::upload))
        .route("/api/v1/documents/:id/status", get(document_handler::status))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::require_auth,
        ));

    // ===== 管理员路由 =====
    let admin = Router::new()
        // 正文搜索 backend/tokenizer 未选型；adapter 完成后再注册具体管理 API。
        .route("/api/v1/admin/search-engine",
            get(admin_handler::get_search_config)
            .put(admin_handler::update_search_config))
        .route("/api/v1/admin/metrics", get(admin_handler::metrics))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::require_admin,
        ));

    // ===== 健康检查 =====
    let health = Router::new()
        .route("/health", get(|| async { axum::Json(serde_json::json!({"status": "ok"})) }));

    // ===== KOReader Sync 兼容层（路由前缀与 29-第三方阅读器兼容方案.md 保持一致）=====
    // 路径使用 KOReader 官方协议格式：/koreader/syncs/progress/:document_hash
    // ⚠️ Axum 0.7 的路径参数写法是 `:name`；`{name}` 属于 Axum 0.8，
    //    在 0.7 下会被当成字面量路径，导致真机请求全部 404。
    // 文档参考：https://github.com/koreader/koreader-sync-server/blob/master/config/routes.lua
    let koreader = Router::new()
        .route("/koreader/users/create",
            post(koreader_handler::create_user))
        .route("/koreader/users/auth",
            get(koreader_handler::auth_user))
        .route("/koreader/syncs/progress",
            put(koreader_handler::update_progress))
        .route("/koreader/syncs/progress/:document_hash",
            get(koreader_handler::get_progress))
        .route("/koreader/healthcheck", get(koreader_handler::healthcheck));

    // ===== Kobo 兼容层（详见 29-第三方阅读器兼容方案.md）=====
    let kobo = Router::new()
        .route("/kobo/:api_key/v1/library/sync",
            get(kobo_handler::sync))
        .route("/kobo/:api_key/v1/library/:doc_id/state",
            put(kobo_handler::update_state))
        .route("/kobo/:api_key/v1/library/:doc_id",
            get(kobo_handler::get_metadata));

    Router::new()
        .merge(opds)
        .merge(progression)
        .merge(annotations)
        .merge(auth)
        .merge(api_keys)
        .merge(api)
        .merge(admin)
        .merge(health)
        .merge(koreader)
        .merge(kobo)
        .with_state(state)
}
```

### handler/opds_handler.rs（OPDS Handler 示例）

```rust
use axum::{extract::{State, Query, Path}, http::StatusCode, response::IntoResponse, Json};
use serde::Deserialize;
use super::AppState;
use crate::util::errors::AppError;

#[derive(Deserialize)]
pub struct CatalogQuery {
    pub page: Option<i32>,
    pub limit: Option<i32>,
}

pub async fn navigation_feed(
    State(state): State<AppState>,
) -> Result<axum::response::Response, AppError> {
    let feed = state.services.opds.build_navigation_feed();
    Ok((
        StatusCode::OK,
        [("content-type", "application/atom+xml")],
        quick_xml::se::to_string(&feed)?
    ).into_response())
}

pub async fn acquisition_feed(
    State(state): State<AppState>,
    Query(params): Query<CatalogQuery>,
    axum::extract::RequestParts(parts): _,
) -> Result<impl IntoResponse, AppError> {
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(20);

    let (docs, total) = state.services
        .document
        .list_documents(page, limit)
        .await?;

    let feed = state.services.opds
        .build_acquisition_feed(&docs, page, limit, total);

    Ok((
        StatusCode::OK,
        [("content-type", "application/atom+xml")],
        quick_xml::se::to_string(&feed)?
    ))
}
```

---

## 📦 Cargo.toml 依赖

```toml
[package]
name = "book-server"
version = "0.1.0"
edition = "2021"

[features]
default = []
# 正文搜索依赖/feature 由后端选型 PoC 决定；当前不启用 Tantivy 搜索 feature。

[dependencies]
# 异步运行时
tokio = { version = "1", features = ["full"] }

# Web 框架
axum = "0.7"
tower = "0.4"
tower-http = { version = "0.5", features = ["cors", "trace", "auth"] }

# 数据库
sqlx = { version = "0.8", features = ["runtime-tokio", "tls-rustls", "postgres", "chrono", "uuid", "migrate"] }

# Redis
redis = { version = "0.25", features = ["tokio-comp", "connection-manager"] }

# S3
aws-sdk-s3 = "1"
aws-config = "1"

# 在线搜索 tokenizer/analyzer 由部署所选的 PostgreSQL 搜索能力或第三方引擎提供；
# 未选 backend 前不加入 Jieba/Tantivy 依赖。

# PDF 处理
pdf-extract = "0.12"

# 密码哈希
bcrypt = "0.15"

# 序列化
serde = { version = "1", features = ["derive"] }
serde_json = "1"
quick-xml = { version = "0.36", features = ["serialize"] }  # OPDS Atom XML

# 配置
config = "0.14"
serde_yaml = "0.9"

# 日志
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }

# 密码哈希
bcrypt = "0.15"

# UUID
uuid = { version = "1", features = ["v4", "serde"] }

# 时间
chrono = { version = "0.4", features = ["serde"] }

# 错误处理
anyhow = "1"
thiserror = "2"

# 参数校验
validator = { version = "0.18", features = ["derive"] }

# 环境变量
dotenvy = "0.15"

[dev-dependencies]
axum-test = "15"
tokio-test = "0.4"
```

---

## 🔄 Go → Rust 文件映射速查

| Go 文件 | Rust 文件 | 关键变化 |
|---------|----------|---------|
| `cmd/main/main.go` | `src/main.rs` | `gin` → `axum`, `defer` → `Drop` |
| `internal/handler/opds_handler.go` | `src/handler/opds_handler.rs` | `c.JSON()` → `axum::Json()` |
| `internal/service/opds_service.go` | `src/service/opds_service.rs` | 结构体方法 → `impl` 块 |
| `internal/middleware/auth.go` | `src/middleware/auth.rs` | Gin 中间件 → Axum `from_fn` |
| `internal/util/errors.go` | `src/util/errors.rs` | 自定义 error → `thiserror::Error` derive |
| `internal/util/segment.go` | — | 旧 Go 应用层分词实现；当前 Rust 在线搜索不设置对应模块 |
| `internal/repository/user_repo.go` | `src/repository/user_repo.rs` | `database/sql` → `sqlx::query_as!` |
| `go.mod` | `Cargo.toml` | Go modules → Cargo crates |

---

## 📎 补充：项目结构增强（参考开源项目实践）

> **参考项目**：
> - [clean-axum](https://github.com/kigawas/clean-axum.git) — Rust DDD + Axum 多 crate workspace
> - [task-list.rs](https://github.com/microsoft/task-list.rs.git) — Microsoft Rust workspace + Ports 模式 + utoipa
> - [axum-harness](https://github.com/openclosed-org/axum-harness.git) — 多包 workspace 企业模板
> - [Komga](https://github.com/gotson/komga) — Kotlin DDD 分层参考
> - [Kavita](https://github.com/Kareadita/Kavita.git) — C# Layered Architecture 参考

> 以下文件结构从 Kavita（C#）、Komga（Kotlin）等项目提炼，补充到现有项目结构中。

### 新增文件清单

```
src/
├── util/
│   ├── events.rs             ← 新增：领域事件总线（参考 Komga ApplicationEventPublisher）
│   └── cache.rs              ← 新增：缓存辅助函数（参考 Readium Architecture）
├── service/
│   └── document_lifecycle.rs ← 新增：文档生命周期管理（参考 Komga BookLifecycle）
├── handler/
│   ├── koreader_handler.rs   ← 新增：KOReader Sync 兼容层（详见 29-第三方阅读器兼容方案.md）
│   └── kobo_handler.rs       ← 新增：Kobo Protocol 兼容层（详见 29）
├── sync/                     ← 新增：同步模块（参考 24-同步策略对齐.md + 28-EPUB进度容错算法.md）
│   ├── mod.rs
│   ├── progression.rs        ← 新增：进度匹配算法（match_epub_progression + match_pdf_progression）
│   ├── conflict.rs           ← 新增：冲突解决（last-write-wins + 设备优先）
│   └── device.rs             ← 新增：设备追踪（device_id / device_name）
└── middleware/
    └── cache.rs              ← 新增：ETag 缓存中间件（参考 Readium server/caching.md）
```

### AppState 扩展

> **AppState 完整定义见上方"应用入口"部分。** 本节不再重复列出。
>
> 字段扩展规则：
> - 外部资源（pool/redis/s3）→ 放最前
> - 共享组件（event_bus）→ 中间
> - 业务服务（svc_xxx）→ 最后，按字母顺序
> - 新增服务时只追加到 `service` 字段，不修改其他字段

### 路由注册扩展

```rust
// src/handler/mod.rs — KOReader / Kobo 路由已在上面 build_routes() 中定义，
// 完整路由表见 `06-Rust项目结构.md` 上方主路由区。Koreader 路径前缀固定为
// /koreader/syncs/progress/...（与 koreader-sync-server 官方协议一致）。

// 简化版示意（路径前缀以主路由区为准）：
// let koreader = Router::new()
//     .route("/koreader/syncs/progress/:document_hash", get(koreader_handler::get_progress))
//     .route("/koreader/syncs/progress",                    put(koreader_handler::update_progress));
```

### Cargo.toml 补充依赖

```toml
# src/util/events.rs — 已在 tokio features 中包含（broadcast channel）
tokio = { version = "1", features = ["full"] }

# src/handler/mod.rs — cached_file 需要 MIME 类型猜测
mime_guess = "2"

# src/middleware/cache.rs — ETag 计算
md-5 = "0.10"
```
