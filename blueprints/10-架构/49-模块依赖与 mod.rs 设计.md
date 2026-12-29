# 模块依赖与 mod.rs 设计 — 避免循环依赖 + 重导出路径（历史参考；现行见 `79` §4）

> 🔴 **历史文档（2026-12-29，`55` D-45）**：本文的 `src/domain/` `repository/` `service/` `handler/` `middleware/` `infrastructure/` (`event_bus`) 分层与 `06` 配套结构已废止；现行唯一口径为**单 crate + `src/base/` + `src/features/`**，不引入事件总线/Workspace/通用 Repository trait。实际模块以 `79` §4 为准；下述 `mod.rs` 图与 `EventBus` 均不得照搬。
>
> **定位（历史）**：为 `06-Rust项目结构.md` 的目录树补充所有 `mod.rs` 的 `pub mod` / `pub use` 关系。
> **设计原则**：层次清晰、重导出减少深层路径、零循环依赖。
> **更新日期**：2026-12-29（标历史）

---

---

# 历史方案（已弃用，仅作来源与演进脉络）

> 以下为旧 `mod.rs`/模块依赖原文，保留用于追溯方案形成过程；**已弃用，不再作为执行依据，禁止照此实现**。现行目录以 `55` D-45 + `79` §4 为准。

## 一、模块依赖总图

```
                        main.rs
                          │
              ┌───────────┼───────────┐
              ▼           ▼           ▼
          config/     handler/    middleware/
              │           │           │
              │           │ 依赖      │
              │           ▼           │
              │       service/        │
              │           │           │
              │     ┌───┼───┐        │
              │     ▼   ▼   ▼        │
              │  domain/ infra/   repository/
              │     │     │         │
              │     └─────┴─────┬───┘
              │                 ▼
              │              db/mod.rs
              │                 │
              ▼                 ▼
        util/  pdf/  sync/   migrations/
```

**禁止的引用方向**（编译时循环依赖检查）：
- ❌ `domain/` → `service/` / `handler/` / `repository/`
- ❌ `repository/` trait → sqlx（用 `#[async_trait]` 抽象）
- ❌ `handler/` → 另一个 `handler/`
- ✅ `handler/` → `service/` / `domain/` / `repository/`
- ✅ `service/` → `domain/` / `repository/` / `infrastructure/`
- ✅ `repository/` impl → sqlx（仅实现文件）

---

## 二、各模块 mod.rs 定义

### 2.1 `src/main.rs`（入口，见 `47-main.rs 蓝图.md`）

```rust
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

// AppState 定义...
```

> 注意：`main.rs` 使用 `mod`（非 `pub mod`）声明顶层模块，这些模块内部的 `pub` 项由各自的 `mod.rs` 控制导出。

---

### 2.2 `src/config/mod.rs`

```rust
pub mod app_config;
pub mod logger;

pub use app_config::AppConfig;
```

---

### 2.3 `src/db/mod.rs`

```rust
pub mod migrations;

use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

pub use crate::config::DatabaseConfig;
pub use crate::util::errors::AppError;

/// 创建连接池并运行迁移
pub async fn init_pool(config: &DatabaseConfig) -> Result<PgPool, AppError> { ... }
```

---

### 2.4 `src/domain/mod.rs` ★ 核心模块

```rust
// 子模块声明
pub mod annotation;
pub mod annotation_set;
pub mod api_key;
pub mod document;
pub mod epub;
pub mod event;
pub mod locator;
pub mod locator_html;
pub mod one_or_many;
pub mod opds;
pub mod progression;
pub mod search;
pub mod segment;
pub mod user;
pub mod webdav_progress;
pub mod webpub;

// ============================================================
// 重导出：将常用类型提升到 domain 根，减少 import 路径深度
// ============================================================

// W3C Web Annotation
pub use annotation::{
    Agent, Annotation, AnnotationBody, AnnotationMotivation, AnnotationTarget,
    CssSelector, FragmentSelector, Selector, SelectorKind, SelectorList,
    SpecificResource, TextDirection, TextQuoteSelector, TextualBody, XPathSelector,
};

// Readium Locator
pub use locator::{
    CopyLocationsBuilder, Locator, LocatorText, Locations,
};
pub use locator_html::{
    DomRange, DomRangePoint,
};

// 容器
pub use annotation_set::AnnotationSet;
pub use one_or_many::OneOrMany;

// 进度
pub use progression::{
    EpubProgression, PdfProgression,
};

// 搜索
pub use search::{
    SearchQuery, SearchResult,
};

// 用户
pub use user::{
    User, UserContext, UserRole,
};

// 文档
pub use document::{
    Document, DocumentStatus, PageContent,
};

// API Key
pub use api_key::ApiKey;

// WebPub / OPDS
pub use webpub::{
    LocalizedString, WebPubLink, WebPubManifest, WebPubMetadata,
    WebPubNavigation, WebPubPosition, WebPubPositions,
};
pub use opds::{
    OPDS2Catalog, OPDS2Link, OPDS2Metadata, OPDS2Publication,
    OPDSFeed, OPDSEntry, AtomLink, AtomAuthor,
};

// 事件
pub use event::{AuthMethod, DomainEvent};
```

---

### 2.5 `src/repository/mod.rs`

```rust
// trait 接口定义
pub mod annotation_repo;
pub mod api_key_repo;
pub mod document_repo;
pub mod progression_repo;
pub mod search_repo;
pub mod user_repo;
pub mod webdav_repo;

// 重导出 trait
pub use annotation_repo::AnnotationRepo;
pub use api_key_repo::ApiKeyRepo;
pub use document_repo::DocumentRepo;
pub use progression_repo::ProgressionRepo;
pub use search_repo::SearchRepo;
pub use user_repo::UserRepo;
pub use webdav_repo::WebdavRepo;

// sqlx 实现（放在同文件或 impl 子模块）
// pub mod impls;
```

> **关键设计**：`repository/` 只暴露 trait 接口。sqlx 实现在 `repository/impls/` 子模块中，或用 `impl Trait for SqlxAnnotationRepo` 的方式放在各自文件底部。

---

### 2.6 `src/service/mod.rs`

```rust
pub mod annotation_service;
pub mod auth_service;
pub mod document_service;
pub mod export_service;
pub mod import_service;
pub mod koreader_service;
pub mod kobo_service;
pub mod opds_service;
pub mod search_service;
pub mod segment_service;
pub mod s3_service;
pub mod sync_service;

// 重导出常用服务
pub use annotation_service::AnnotationService;
pub use auth_service::AuthService;
pub use document_service::DocumentService;
pub use search_service::SearchService;
pub use sync_service::SyncService;
```

---

### 2.7 `src/handler/mod.rs`

```rust
pub mod admin_handler;
pub mod annotation_handler;
pub mod auth_handler;
pub mod document_handler;
pub mod kobo_handler;
pub mod koreader_handler;
pub mod opds_handler;
pub mod search_handler;
pub mod sync_handler;
pub mod webdav_handler;

// 重导出（供 OpenApiRouter 使用）
pub use admin_handler::*;
pub use annotation_handler::*;
pub use auth_handler::*;
pub use document_handler::*;
pub use search_handler::*;
pub use sync_handler::*;
```

---

### 2.8 `src/middleware/mod.rs`

```rust
pub mod auth;
pub mod cache;
pub mod cors;
pub mod csrf;
pub mod error;
pub mod rate_limit;

use axum::Router;
use tower::ServiceBuilder;
use tower_http::{
    cors::CorsLayer,
    trace::TraceLayer,
    compression::CompressionLayer,
};

use crate::AppState;

/// 组装中间件栈（从外到内）
pub fn build_middleware_stack() -> ServiceBuilder<tower::layer::util::Stack<...>> {
    ServiceBuilder::new()
        .layer(TraceLayer::new_for_http())
        .layer(CompressionLayer::new())
        .layer(cors::layer())
        .layer(rate_limit::layer())
}

/// 给 Router 附加认证中间件
pub fn with_auth(router: Router<AppState>) -> Router<AppState> {
    router.layer(axum::middleware::from_fn_with_state(
        ..., auth::auth_middleware,
    ))
}
```

---

### 2.9 `src/infrastructure/mod.rs`

```rust
pub mod event_bus;
pub mod koreader;
pub mod redis;
pub mod s3;

// 重导出
pub use event_bus::EventBus;
pub use redis::init_redis;
pub use s3::init_s3;
```

---

### 2.10 `src/util/mod.rs`

```rust
pub mod errors;
pub mod hash;
pub mod log_mask;
pub mod presigned_cache;
pub mod response;
pub mod segment;
pub mod segment_cache;
pub mod validator;

// 重导出
pub use errors::AppError;
pub use response::{JsonResponse, success, error};
```

> **职责分工**：
> - `util/segment.rs` → jieba-rs 的纯函数封装（分词、关键词提取），不依赖 service 层
> - `util/segment_cache.rs` → 分词结果缓存（LRU / Redis 缓存策略）
> - `service/segment_service.rs` → 编排分词 + 缓存，供 handler 调用

---

### 2.11 `src/pdf/mod.rs`

```rust
pub mod extract;

pub use extract::{process_pdf, PdfType, PageContent};
```

---

### 2.12 `src/sync/mod.rs`

```rust
pub mod conflict;
pub mod device;
pub mod progression;

pub use conflict::resolve_conflict;
pub use device::DeviceInfo;
pub use progression::{
    match_epub_progression, match_pdf_progression,
};
```

---

### 2.13 `src/openapi/mod.rs`

```rust
pub mod examples;

use utoipa::OpenApi;
use crate::handler;

/// 根 OpenAPI 文档
#[derive(OpenApi)]
#[openapi(
    info(title = "Book Server API", version = "1.0.0"),
    paths(
        handler::auth_handler::login,
        handler::auth_handler::register,
        handler::document_handler::upload,
        handler::document_handler::list,
        handler::annotation_handler::create,
        handler::annotation_handler::list,
        handler::annotation_handler::get,
        handler::annotation_handler::delete,
        handler::search_handler::search,
        handler::sync_handler::pull_annotations,
        handler::sync_handler::push_annotations,
        handler::sync_handler::get_progression,
        handler::sync_handler::put_progression,
        handler::admin_handler::health,
    ),
    components(schemas(
        crate::domain::Annotation,
        crate::domain::Locator,
        crate::domain::TextualBody,
        crate::domain::WebPubManifest,
        // ... 其他需要暴露的 schema
    )),
)]
pub struct ApiDoc;
```

---

## 三、import 路径速查表

| 需要使用的类型 | import 路径 | 重导出来源 |
|-------------|-----------|-----------|
| `Annotation` | `crate::domain::Annotation` | `domain/mod.rs` |
| `Locator` | `crate::domain::Locator` | `domain/mod.rs` |
| `OneOrMany<T>` | `crate::domain::OneOrMany` | `domain/mod.rs` |
| `AppError` | `crate::util::AppError` | `util/mod.rs` |
| `AppState` | `crate::AppState` | `main.rs` |
| `EventBus` | `crate::infrastructure::EventBus` | `infrastructure/mod.rs` |
| `AnnotationRepo` | `crate::repository::AnnotationRepo` | `repository/mod.rs` |
| `AnnotationService` | `crate::service::AnnotationService` | `service/mod.rs` |
| `ApiDoc` | `crate::openapi::ApiDoc` | `openapi/mod.rs` |
| `process_pdf` | `crate::pdf::process_pdf` | `pdf/mod.rs` |
| `resolve_conflict` | `crate::sync::resolve_conflict` | `sync/mod.rs` |

---

## 四、循环依赖检测清单

编码完成后，运行以下命令检查循环依赖：

```bash
# 安装 cargo-modules
cargo install cargo-modules

# 检查结构
cargo modules structure

# 检查循环依赖
cargo modules dependencies --package book-server
```

**常见陷阱**：
1. `handler/` 之间互相 import → 提取公共逻辑到 `service/` 或 `domain/`
2. `service/` 需要另一个 `service/` → 提取公共逻辑到 `domain/` 或新建 `service/util.rs`
3. `repository/` trait 需要 `domain/` 的类型 → 正常，这是预期方向
4. `domain/` 需要 `repository/` 的 trait → ❌ 禁止，用依赖注入在 service 层桥接
