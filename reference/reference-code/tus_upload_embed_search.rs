//! 参考代码：TUS 断点续传上传 + 单二进制前端嵌入
//!
//! - **来源**: https://github.com/filebrowser/filebrowser
//!   - TUS 上传: `http/tus_handlers.go` — 大文件断点续传上传
//!   - 单二进制: `cmd/root.go` + Vue SPA embed — 一个文件即服务
//!   - CLI 架构: `cmd/root.go` — Cobra + Viper 命令树
//!   - 搜索 DSL: 自定义查询语法 `type:pdf before:2024`
//! - **核心模式**:
//!   1. **TUS 协议** — HEAD/PATCH/DELETE 端点，大文件断点续传
//!   2. **单二进制 + embed** — Rust `rust-embed` / `include_dir` 前端嵌入
//!   3. **搜索 DSL** — 自定义查询语法解析

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

// ============================================================
// 1. TUS 断点续传协议实现
// ============================================================
/// 来源: https://github.com/filebrowser/filebrowser `http/tus_handlers.go`
/// TUS 协议: https://tus.io/protocols/resumable-upload

pub struct TusUpload {
    pub id: String,
    pub file_name: String,
    pub file_size: u64,
    pub offset: u64,          // 已上传字节数
    pub metadata: HashMap<String, String>,
}

pub type TusStore = Arc<Mutex<HashMap<String, TusUpload>>>;

/// POST /tus/ — 创建上传会话
/// 返回 `Location: /tus/{upload_id}` 供后续 PATCH 使用
pub async fn tus_post(
    State(store): State<TusStore>,
    Json(req): Json<TusPostRequest>,
) -> impl IntoResponse {
    let upload_id = uuid::Uuid::new_v4().to_string();
    let upload = TusUpload {
        id: upload_id.clone(),
        file_name: req.file_name,
        file_size: req.file_size,
        offset: 0,
        metadata: req.metadata,
    };
    store.lock().await.insert(upload_id.clone(), upload);

    (
        StatusCode::CREATED,
        [(header::LOCATION, format!("/tus/{}", upload_id))],
    )
}

/// HEAD /tus/{id} — 查询上传进度
/// 返回 `Upload-Offset: N` 表示已上传 N 字节
pub async fn tus_head(
    State(store): State<TusStore>,
    Path(upload_id): Path<String>,
) -> impl IntoResponse {
    match store.lock().await.get(&upload_id) {
        Some(upload) => (
            StatusCode::OK,
            [
                (header::CACHE_CONTROL, "no-store".to_string()),
                ("Upload-Offset", upload.offset.to_string()),
                ("Upload-Length", upload.file_size.to_string()),
            ],
        ).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// PATCH /tus/{id} — 上传分片数据
/// 请求头 `Upload-Offset: N` 指定从哪个字节偏移开始写入
pub async fn tus_patch(
    State(store): State<TusStore>,
    Path(upload_id): Path<String>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let mut store = store.lock().await;
    let upload = match store.get_mut(&upload_id) {
        Some(u) => u,
        None => return StatusCode::NOT_FOUND.into_response(),
    };

    // 验证 offset
    let req_offset: u64 = headers
        .get("Upload-Offset")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    if req_offset != upload.offset {
        return (StatusCode::CONFLICT, format!(
            "Offset 不匹配: 期望 {}, 收到 {}", upload.offset, req_offset
        )).into_response();
    }

    // 追加数据（生产中应写入文件系统/S3）
    upload.offset += body.len() as u64;

    (
        StatusCode::NO_CONTENT,
        [("Upload-Offset", upload.offset.to_string())],
    )
}

/// DELETE /tus/{id} — 取消上传
pub async fn tus_delete(
    State(store): State<TusStore>,
    Path(upload_id): Path<String>,
) -> impl IntoResponse {
    store.lock().await.remove(&upload_id);
    StatusCode::NO_CONTENT
}

#[derive(Debug, serde::Deserialize)]
pub struct TusPostRequest {
    pub file_name: String,
    pub file_size: u64,
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

// ============================================================
// 2. 单二进制 + 前端嵌入
// ============================================================
/// 来源: https://github.com/filebrowser/filebrowser `http/http.go`
/// Go: embed.FS → Rust: rust-embed 或 include_dir
///
/// Cargo.toml:
/// ```toml
/// rust-embed = "8"     # 编译时嵌入静态文件
/// ```
///
/// 使用方式:
/// ```rust,ignore
/// use rust_embed::RustEmbed;
/// #[derive(RustEmbed)]
/// #[folder = "web/dist/"]  // Vite build 输出
/// struct WebAssets;
///
/// // 嵌入后路由:
/// app.fallback(static_files::ServeDir::new("web/dist"))
///     // 对 /api/ 路径不 fallback
/// ```

/// Rust 单二进制嵌入示例（等同 Go embed.FS）
pub mod embedded_web {
    // 编译时嵌入前端构建产物
    // use rust_embed::RustEmbed;
    //
    // #[derive(RustEmbed)]
    // #[folder = "../../web/dist/"]
    // pub struct WebAssets;
    //
    // pub async fn serve_embedded(path: &str) -> Option<EmbeddedFile> {
    //     WebAssets::get(path).map(|f| EmbeddedFile {
    //         data: f.data.to_vec(),
    //         content_type: mime_guess::from_path(path).first_or_octet_stream().to_string(),
    //     })
    // }
}

// ============================================================
// 3. 搜索 DSL 解析器
// ============================================================
/// 来源: https://github.com/filebrowser/filebrowser 自定义查询语法
/// 示例: `type:pdf before:2024 language:zh`
/// 可扩展为书籍元数据搜索

#[derive(Debug, Default)]
pub struct BookSearchQuery {
    pub keywords: String,           // 自由文本
    pub file_type: Option<String>,   // type:pdf, type:epub
    pub before: Option<String>,      // before:2024-01-01
    pub after: Option<String>,       // after:2023-01-01
    pub language: Option<String>,    // language:zh
    pub author: Option<String>,      // author:鲁迅
    pub publisher: Option<String>,   // publisher:人民出版社
}

impl BookSearchQuery {
    /// 解析 DSL 字符串为结构化查询
    /// "鲁迅 type:pdf language:zh" → BookSearchQuery { keywords:"鲁迅", file_type:"pdf", language:"zh" }
    pub fn parse(input: &str) -> Self {
        let mut query = BookSearchQuery::default();
        let mut keywords = Vec::new();

        for part in input.split_whitespace() {
            if let Some((key, value)) = part.split_once(':') {
                match key {
                    "type" => query.file_type = Some(value.to_string()),
                    "before" => query.before = Some(value.to_string()),
                    "after" => query.after = Some(value.to_string()),
                    "language" | "lang" => query.language = Some(value.to_string()),
                    "author" => query.author = Some(value.to_string()),
                    "publisher" | "pub" => query.publisher = Some(value.to_string()),
                    _ => keywords.push(part.to_string()),
                }
            } else {
                keywords.push(part.to_string());
            }
        }

        query.keywords = keywords.join(" ");
        query
    }

    /// 生成对应的 SQL WHERE 子句
    pub fn to_sql_where(&self) -> (String, Vec<String>) {
        let mut conditions = vec!["d.is_deleted = false".to_string()];
        let mut params = Vec::new();

        if !self.keywords.is_empty() {
            let idx = params.len() + 1;
            conditions.push(format!(
                "(d.title ILIKE ${idx} OR d.description ILIKE ${idx})"
            ));
            params.push(format!("%{}%", self.keywords));
        }

        if let Some(ref ft) = self.file_type {
            let idx = params.len() + 1;
            conditions.push(format!("d.mime_type = ${idx}"));
            params.push(match ft.as_str() {
                "pdf" => "application/pdf".into(),
                "epub" => "application/epub+zip".into(),
                _ => ft.clone(),
            });
        }

        if let Some(ref lang) = self.language {
            let idx = params.len() + 1;
            conditions.push(format!("d.language = ${idx}"));
            params.push(lang.clone());
        }

        (conditions.join(" AND "), params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_dsl_simple() {
        let q = BookSearchQuery::parse("鲁迅 type:pdf");
        assert_eq!(q.keywords, "鲁迅");
        assert_eq!(q.file_type, Some("pdf".into()));
    }

    #[test]
    fn test_search_dsl_full() {
        let q = BookSearchQuery::parse("经济学 type:epub language:zh before:2024");
        assert_eq!(q.keywords, "经济学");
        assert_eq!(q.file_type, Some("epub".into()));
        assert_eq!(q.language, Some("zh".into()));
        assert_eq!(q.before, Some("2024".into()));
    }

    #[test]
    fn test_sql_generation() {
        let q = BookSearchQuery::parse("三体 type:pdf language:zh");
        let (where_clause, params) = q.to_sql_where();
        assert!(where_clause.contains("ILIKE"));
        assert_eq!(params.len(), 3); // keywords + type + language
    }
}
