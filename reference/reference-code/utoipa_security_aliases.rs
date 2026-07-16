//! 参考代码：utoipa 安全方案 + 类型别名 + Modify Trait
//!
//! - **来源**: https://github.com/juhaku/utoipa
//!   - #[aliases]: `utoipa/src/lib.rs` — 泛型类型的 OpenAPI 别名
//!   - #[security]: 安全方案定义，自动生成 Swagger UI "Authorize" 按钮
//!   - Modify trait: 运行时动态修改 OpenAPI spec
//! - **核心模式**:
//!   1. **#[aliases]** — Page<BookDto> → PageBook 简化文档
//!   2. **SecurityAddon** — JWT Bearer + API Key 双认证方案
//!   3. **Modify trait** — 按环境动态设置服务器 URL

use utoipa::{
    openapi::security::{ApiKey, ApiKeyValue, HttpAuth, HttpBuilder, SecurityScheme},
    Modify, OpenApi, ToSchema,
};

// ============================================================
// 1. #[aliases] — 泛型类型别名
// ============================================================
/// 来源: https://docs.rs/utoipa/latest/utoipa/derive.ToSchema.html#aliases-attribute
/// 对复杂泛型类型创建清晰的 OpenAPI 别名

#[derive(ToSchema)]
#[aliases(
    PageBook = Page<BookDto>,
    PageAnnotation = Page<AnnotationDto>,
    PageUser = Page<UserDto>,
)]
pub struct Page<T: ToSchema> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(ToSchema)]
pub struct BookDto {
    pub id: i64,
    pub title: String,
    #[schema(example = "epub")]
    pub format: String,
}

#[derive(ToSchema)]
pub struct AnnotationDto {
    pub id: String,
    pub motivation: String,
    pub created: String,
}

#[derive(ToSchema)]
pub struct UserDto {
    pub id: i64,
    pub username: String,
}

#[derive(ToSchema)]
pub struct ErrorResponse {
    pub error: String,
    pub message: String,
}

// ============================================================
// 2. SecurityAddon — JWT + API Key 双认证方案
// ============================================================
/// 来源: https://github.com/juhaku/utoipa #[security] 属性
/// 在 Utoipa 中定义安全方案，Swagger UI 自动生成 "Authorize" 按钮

pub struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        // 添加 JWT Bearer 认证方案
        let jwt_scheme = SecurityScheme::Http(
            HttpBuilder::new()
                .scheme(utoipa::openapi::security::HttpAuthScheme::Bearer)
                .bearer_format("JWT")
                .description(Some("输入 JWT Token：Bearer <token>"))
                .build(),
        );
        openapi
            .components
            .as_mut()
            .unwrap()
            .security_schemes
            .insert("bearer_auth".to_string(), jwt_scheme);

        // 添加 API Key 认证方案
        let api_key_scheme = SecurityScheme::ApiKey(
            ApiKey::Header(ApiKeyValue::new("X-API-Key"))
        );
        openapi
            .components
            .as_mut()
            .unwrap()
            .security_schemes
            .insert("api_key".to_string(), api_key_scheme);
    }
}

// ============================================================
// 3. 路由示例：在 handler 上声明安全需求
// ============================================================
/// 带 JWT 认证的端点：
/// ```
/// #[utoipa::path(
///     get,
///     path = "/api/v1/books",
///     responses(
///         (status = 200, description = "书单", body = PageBook),
///         (status = 401, description = "未认证", body = ErrorResponse),
///         (status = 403, description = "无权限", body = ErrorResponse),
///     ),
///     security(
///         ("bearer_auth" = []),  // ★ 自动生成 Swagger Authorize
///         ("api_key" = []),
///     ),
/// )]
/// pub async fn list_books(...) { ... }
/// ```

// ============================================================
// 4. OpenApi Builder — 程序化组装
// ============================================================
/// 全量 OpenAPI 定义

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Book Server API",
        version = "1.0.0",
        description = "个人书库 API — 支持 PDF/EPUB/CBZ 管理与阅读进度同步",
    ),
    components(
        schemas(BookDto, AnnotationDto, UserDto, PageBook, PageAnnotation, ErrorResponse),
    ),
    modifiers(&SecurityAddon),
    // 全局安全方案（所有端点都需要认证）
    // security(
    //     ("bearer_auth" = []),
    //     ("api_key" = []),
    // ),
)]
pub struct ApiDoc;

// ============================================================
// 5. Modify trait 运行时修改 — 按环境切换服务器 URL
// ============================================================
/// 来源: https://github.com/juhaku/utoipa Modify trait
/// 开发环境 → http://localhost:3000，生产环境 → https://api.book-server.dev

pub struct ServerUrlModifier {
    pub base_url: String,
}

impl Modify for ServerUrlModifier {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi.servers = Some(vec![
            utoipa::openapi::ServerBuilder::new()
                .url(self.base_url.clone())
                .description(Some("当前环境"))
                .build(),
        ]);
    }
}

// Axum 路由注册示例（略，详见 46-OpenAPI规范生成.md）
// let (router, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
//     .routes(routes!(list_books, get_book))
//     .split_for_parts();
// let router = router
//     .merge(SwaggerUi::new("/swagger").url("/api-docs/openapi.json", api))
//     .merge(ScalarUi::new("/scalar"));
