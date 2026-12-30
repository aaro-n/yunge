# OpenAPI 规范生成 — utoipa + Axum + Swagger UI

> **定位**：用 `utoipa` 自动从 Axum handler 生成 OpenAPI 3.x 规范，让第三方开发者通过 Swagger UI / Redoc 直接浏览和测试 API.
> **P0 / P1 边界（`55` D-44/D-48）**：P0 契约保留 `/api/v1` REST + OpenAPI（认证/书库/上传/进度/书签/最小高亮）；W3C Annotation/W3C 完整批注、搜索、同步增量等标位 P1/P2，不作为本期验收。
> **错误体口径（`55` D-41）**：全站唯一 `application/problem+json`（RFC 9457：`type/title/status/detail`，可选 `instance`）；旧 `ErrorResponse { error, message }` 已废弃。
> **认证口径（`55` D-04）**：JWT HS256（24h）+ P1 API Key；Bearer 为 JWT，不是 Session Token。
> **目录口径（`55` D-45/`79`）**：下文 `src/openapi/`、`src/handler/` 为旧分层示例；实际以 `src/base/` + `src/features/` 为准。
> **设计原则**：**注解驱动**，不手写 YAML/JSON。每新增一个 handler，只在上面加 `#[utoipa::path]` 宏即可。
> **参考基准**：
> - [utoipa](https://github.com/juhaku/utoipa) — Rust OpenAPI 生成库，`utoipa/src/` 核心宏 + `utoipa-axum/` Axum 绑定
> - [OAI/OpenAPI-Specification](https://github.com/OAI/OpenAPI-Specification) `versions/3.1.0.md` — OpenAPI 3.1 规范全文
> - [tokio-rs/axum](https://github.com/tokio-rs/axum) `examples/` — Axum 官方 utoipa 集成示例
> **更新日期**：2026-12-29（RFC 9457 + JWT + P0/P1 边界）

---

## 一、为什么需要 OpenAPI 规范？

### 1.1 第三方的"合约"

当项目运行起来后，其他开发者、第三方阅读器客户端、脚本工具需要知道：

- 有哪些 API 端点？
- 每个端点接受什么参数？返回什么格式？
- 怎么认证？
- 错误响应长什么样？

**OpenAPI 规范**（原 Swagger）是回答这些问题的**标准格式**。生成后可以得到：

| 产出 | 用途 |
|------|------|
| `/api-docs/openapi.json` | 机器可读的 API 规范（JSON/YAML） |
| `/swagger-ui` | 交互式 API 文档浏览器（可在线测试） |
| `/redoc` | 只读 API 参考文档（美观、适合打印） |
| OpenAPI Generator | 自动生成客户端 SDK（TypeScript/Python/Kotlin/...） |

### 1.2 业界现状

| 项目 | OpenAPI 支持 | 方式 |
|------|:--:|------|
| **Komga** | ✅ | SpringDoc + 注解 |
| **Kavita** | ✅ | Swashbuckle（C#）|
| **Calibre-Web** | ❌ | 无（传统 SSR）|
| **本项目** | ✅ | utoipa + 注解 |

### 1.2a 类型别名与泛型简化（吸收 utoipa `#[aliases]`）

> 参考: https://github.com/juhaku/utoipa  `utoipa/src/lib.rs` — `#[aliases(...)]` 属性为复杂泛型类型创建清晰的 OpenAPI 别名
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §14 优点1

**最佳实践**：对所有分页和泛型 API 响应使用 `#[aliases(...)]` 简化生成的文档：

```rust
use utoipa::ToSchema;

#[derive(ToSchema)]
#[aliases(
    PageBook = Page<BookDto>,
    PageAnnotation = Page<AnnotationDto>,
)]
pub struct Page<T: ToSchema> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}
```

---

## 二、Cargo 依赖

```toml
[dependencies]
# OpenAPI 生成 + Swagger UI
utoipa = { version = "5", features = ["axum_extras", "chrono", "uuid"] }
utoipa-axum = "0.2"            # OpenApiRouter：自动注册 handler + 文档
utoipa-swagger-ui = "9"        # Swagger UI（交互式文档）
utoipa-redoc = "0.2"           # Redoc（只读文档，可选）
utoipa-scalar = "0.2"          # Scalar（现代化 UI，可选）

# 序列化支持（已有的依赖，加 features）
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4", "serde"] }
```

---

## 三、项目结构

```
src/
├── openapi/                   # ★ 新增：OpenAPI 文档模块
│   ├── mod.rs                 # ApiDoc 定义 + 安全方案注册
│   └── examples.rs            # 为各类型生成 example 常量（swagger 展示用）
├── handler/
│   ├── mod.rs                 # 路由注册（改用 OpenApiRouter）
│   ├── auth_handler.rs        # #[utoipa::path(...)] 在每个 handler 上
│   ├── document_handler.rs
│   ├── annotation_handler.rs
│   ├── search_handler.rs
│   └── ...
├── domain/
│   └── ...                    # 领域类型上 #[derive(ToSchema)]
└── main.rs                    # merge Swagger UI
```

---

## 四、核心实现

### 4.1 ApiDoc 根定义

```rust
// src/openapi/mod.rs

use utoipa::{
    OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
    Modify,
};

use crate::handler;

/// 全局安全方案：注册 API Key + Bearer 两种认证
struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            // Bearer Token（JWT HS256 24h，D-04）
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    utoipa::openapi::security::Http::new(
                        utoipa::openapi::security::HttpAuthScheme::Bearer,
                    )
                    .with_bearer_format("JWT")
                    .with_description(Some("通过 POST /api/v1/auth/login 获取的 JWT（HS256，24h）")),
                ),
            );

            // API Key（Header 方式）
            components.add_security_scheme(
                "api_key_header",
                SecurityScheme::ApiKey(ApiKey::Header(
                    ApiKeyValue::with_description("X-API-Key", "通过 Web 后台创建，明文仅展示一次"),
                )),
            );

            // API Key（URL 路径方式 — OPDS 客户端用）
            components.add_security_scheme(
                "api_key_path",
                SecurityScheme::ApiKey(ApiKey::Header(
                    ApiKeyValue::with_description("apiKey", "嵌入 URL 路径 /opds/{apiKey}/catalog"),
                )),
            );
        }
    }
}

/// 根 OpenAPI 文档
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Book Server API",
        version = "1.0.0",
        description = "PDF 文档阅读管理系统 API — 支持 OPDS + W3C Web Annotation + 阅读进度同步",
        contact(
            name = "Book Server Team",
        ),
        license(
            name = "MIT",
        )
    ),
    servers(
        (url = "http://localhost:8080", description = "本地开发"),
        (url = "https://your-server.com", description = "生产环境"),
    ),
    tags(
        (name = "auth", description = "认证：注册 / 登录 / 登出 / me / 密码（JWT）；API Key 管理为 P1"),
        (name = "documents", description = "文档：上传原始 PDF / 列表 / 详情 / 删除"),
        (name = "highlights", description = "P0 最小高亮（04 §4A，`rects[]` 多矩形）"),
        (name = "bookmarks", description = "P0 独立书签表"),
        (name = "annotations", description = "P1/P2：W3C Web Annotation（完整批注）"),
        (name = "progression", description = "阅读进度（P0 REST）"),
        (name = "search", description = "P1/P2：正文搜索 API；P0 不实现"),
        (name = "sync", description = "P1/P2：增量同步 Pull / Push；P0 只做在线 REST"),
        (name = "opds", description = "P1/P2：OPDS 1.2 / 2.0"),
    ),
    modifiers(&SecurityAddon),
    // 列出所有 handler 路径（每个 handler 上也有 #[utoipa::path]）
    paths(
        // auth
        handler::auth_handler::register,
        handler::auth_handler::login,
        handler::auth_handler::logout,
        handler::auth_handler::me,
        handler::auth_handler::change_password,
        handler::auth_handler::list_api_keys,
        handler::auth_handler::create_api_key,
        handler::auth_handler::revoke_api_key,
        // documents
        handler::document_handler::upload,
        handler::document_handler::list,
        handler::document_handler::get,
        handler::document_handler::delete,
        handler::document_handler::cover,
        // annotations
        handler::annotation_handler::create,
        handler::annotation_handler::list_by_document,
        handler::annotation_handler::get,
        handler::annotation_handler::update,
        handler::annotation_handler::delete,
        // progression
        handler::progression_handler::get,
        handler::progression_handler::put,
        // search
        handler::search_handler::search,
        // sync
        handler::sync_handler::pull_annotations,
        handler::sync_handler::push_annotations,
        // health
        handler::health_handler::health,
    ),
)]
pub struct ApiDoc;
```

### 4.2 Handler 注解示例

```rust
// src/handler/auth_handler.rs

use axum::{extract::State, Json};
use axum::http::StatusCode;
use utoipa::ToSchema;
use serde::{Deserialize, Serialize};

// ===== 请求/响应类型（均需 derive ToSchema） =====

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    #[schema(example = "alice@example.com")]
    pub email: String,
    #[schema(example = "mySecret123")]
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LoginResponse {
    pub token: String, // JWT HS256，24h
    pub user: UserInfo,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserInfo {
    pub id: i64,
    #[schema(example = "alice")]
    pub username: String,
    #[schema(example = "Alice")]
    pub display_name: Option<String>,
}

// ===== 错误响应（RFC 9457 Problem Details，全站唯一错误体） =====

#[derive(Debug, Serialize, ToSchema)]
pub struct ProblemDetails {
    /// 错误类型 URI
    #[serde(rename = "type")]
    #[schema(example = "https://yunge.example/problems/invalid-credentials")]
    pub problem_type: String,
    /// 人类可读标题
    #[schema(example = "认证失败")]
    pub title: String,
    /// HTTP 状态码
    #[schema(example = 401)]
    pub status: u16,
    /// 具体错误详情（5xx 脱敏）
    pub detail: String,
    /// 出错请求路径（可选）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
}

// ===== Handler（带 utoipa 注解） =====

/// 用户登录
///
/// 使用邮箱/用户名和密码登录，返回 JWT（HS256，24h）。
#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "登录成功", body = LoginResponse),
        (status = 401, description = "邮箱或密码错误", body = ProblemDetails,
         content_type = "application/problem+json",
         example = json!({
             "type": "https://yunge.example/problems/invalid-credentials",
             "title": "认证失败",
             "status": 401,
             "detail": "邮箱或密码错误"
         })),
    ),
)]
pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<(StatusCode, Json<LoginResponse>), AppError> {
    let result = state.auth_service.login(&body.email, &body.password).await?;
    Ok((StatusCode::OK, Json(result)))
}

/// 获取当前登录用户信息
#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "auth",
    security(("bearer_auth" = [])),  // 强制 Bearer 认证
    responses(
        (status = 200, description = "当前用户信息", body = UserInfo),
        (status = 401, description = "未登录", body = ProblemDetails,
         content_type = "application/problem+json"),
    ),
)]
pub async fn me(
    user: UserContext,  // 从中间件注入
) -> Result<Json<UserInfo>, AppError> {
    Ok(Json(user.into()))
}
```

### 4.3 领域类型的 ToSchema 派生

```rust
// src/domain/annotation.rs

use utoipa::ToSchema;

/// W3C Web Annotation 核心类型
///
/// 符合 https://www.w3.org/TR/annotation-model/
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    #[serde(rename = "@context")]
    #[schema(example = "http://www.w3.org/ns/anno.jsonld")]
    pub context: serde_json::Value,

    #[serde(rename = "type")]
    #[schema(example = "Annotation")]
    pub anno_type: String,

    #[schema(example = "urn:uuid:550e8400-e29b-41d4-a716-446655440000")]
    pub id: String,

    #[schema(example = "highlighting")]
    pub motivation: AnnotationMotivation,

    pub target: OneOrMany<AnnotationTarget>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<OneOrMany<AnnotationBody>>,

    #[schema(example = "2026-07-14T10:00:00Z")]
    pub created: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<OneOrMany<Agent>>,

    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub tags: Vec<String>,
}

/// W3C 标注动机枚举
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum AnnotationMotivation {
    #[schema(example = "highlighting")]
    Highlighting,
    Bookmarking,
    Commenting,
    Identifying,
    Classifying,
    Describing,
    Editing,
    Linking,
    Moderating,
    Questioning,
    Replying,
    Tagging,
}
```

### 4.4 路由注册（改用 OpenApiRouter）

```rust
// src/handler/mod.rs

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::openapi::ApiDoc;

pub fn build_router(state: AppState) -> (axum::Router, utoipa::openapi::OpenApi) {
    let (router, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        // OpenAPI 文档端点（无需认证）
        .routes(routes!(health_handler::health))
        // 认证路由
        .nest("/api/v1/auth", auth_routes(state.clone()))
        // 文档路由
        .nest("/api/v1/documents", document_routes(state.clone()))
        // 标注路由
        .nest("/api/v1/annotations", annotation_routes(state.clone()))
        // OPDS 路由
        .nest("/opds", opds_routes(state.clone()))
        // 同步路由
        .nest("/api/v1/sync", sync_routes(state.clone()))
        .split_for_parts();

    (router, api)
}
```

然后在 `main.rs` 中注册 Swagger UI：

```rust
use utoipa_swagger_ui::SwaggerUi;
use utoipa_redoc::{Redoc, Servable};

let (router, api) = build_router(state);

let app = router
    .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", api.clone()))
    .merge(Redoc::with_url("/redoc", api));

axum::serve(listener, app).await?;
```

---

## 五、OpenAPI 端点一览

| 端点 | 格式 | 说明 |
|------|------|------|
| **GET** `/api-docs/openapi.json` | JSON | OpenAPI 3.x 规范文件（机器可读） |
| **GET** `/swagger-ui` | HTML | Swagger UI（交互式，可在线测试 API） |
| **GET** `/redoc` | HTML | Redoc（只读参考文档，适合打印和分享） |
| **GET** `/scalar` | HTML | Scalar（现代化 UI，可选） |

> 这些端点**无需认证**。服务启动后开发者直接访问 `/swagger-ui` 即可浏览全部 API。

---

## 六、给第三方开发者的 API 发现路径

```
第三方开发者
    │
    ├─ 1. 打开 https://your-server.com/swagger-ui
    │      → 交互式文档，可在线测试每个 API
    │
    ├─ 2. 下载 https://your-server.com/api-docs/openapi.json
    │      → 用 OpenAPI Generator 生成客户端 SDK：
    │         openapi-generator-cli generate -i openapi.json -g typescript-axios
    │
    ├─ 3. 阅读 https://your-server.com/redoc
    │      → 只读参考文档，适合打印和离线浏览
    │
    └─ 4. 直接 curl
           curl https://your-server.com/api-docs/openapi.json | jq .
```

## 七、注解约定（AI 编程用）

每个 handler 上必须加 `#[utoipa::path(...)]`，保持以下格式：

```rust
/// 简短中文描述（1 行）
///
/// 详细描述（可选，2-3 行）
#[utoipa::path(
    method,                              // get / post / put / delete / patch
    path = "/api/v1/...",               // 完整路径
    tag = "auth",                        // 对应 openapi/mod.rs 的 tags
    request_body = RequestType,          // 仅 POST/PUT/PATCH
    params(                              // 仅 GET / DELETE
        ("doc_id" = i32, Path, description = "文档 ID"),
        QueryParams,                     // 查询参数类型（#[derive(IntoParams)]）
    ),
    responses(
        (status = 200, description = "成功", body = ResponseType),
        (status = 404, description = "未找到", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 401, description = "未登录", body = ProblemDetails, content_type = "application/problem+json"),
    ),
    security(("bearer_auth" = [])),      // 需要认证
)]
pub async fn handler_name(...) -> ... { ... }
```

---

## 八、与其他文档的关系

| 文档 | 关系 |
|------|------|
| `07-API接口定义.md` | API 路由全景 + 每个端点的详细说明（人读） |
| `41-同步API标准.md` | 对外发布的同步 API 规范（W3C + OPDS Progression） |
| `46-OpenAPI规范生成.md`（本文档） | utoipa 注解 + OpenAPI 自动生成（机器读） |

> **三者不重复**：`07` 是路线图，`41` 是标准说明，`46` 是实现方式。
