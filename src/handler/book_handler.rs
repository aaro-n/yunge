//! 书籍/文档 Handler — 通过 BookService 编排
//!
//! 所有 Handler 都从 `Extension<Claims>` 读取 `uid`，
//! 并把 `uid` 透传给 Service/Repository —— 数据隔离不依赖任何默认值。

use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Response,
    Extension, Json,
};
use serde::Deserialize;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

use crate::util::jwt::Claims;
use crate::util::{ApiResult, AppError};
use crate::AppState;

/// 单文件上限：200 MiB
pub const MAX_UPLOAD_BYTES: usize = 200 * 1024 * 1024;

// ── 请求 DTO ──

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBookRequest {
    pub title: String,
    pub author: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBookRequest {
    pub title: Option<String>,
    pub author: Option<String>,
    pub metadata_json: Option<String>,
    pub page_count: Option<i32>,
}

fn clamp_page(page: Option<i64>, limit: Option<i64>) -> (i64, i64) {
    (page.unwrap_or(1).max(1), limit.unwrap_or(20).clamp(1, 100))
}

// ── Handler ──

/// GET /api/v1/documents — 获取书籍列表（分页）
pub async fn list_books(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let (page, limit) = clamp_page(q.page, q.limit);
    let result = state.book_service.list(claims.uid, page, limit).await?;
    Ok(Json(serde_json::to_value(result)?))
}

/// GET /api/v1/documents/:id — 获取书籍详情
pub async fn get_book(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let book = state.book_service.get_by_id(claims.uid, id).await?;
    Ok(Json(serde_json::to_value(book)?))
}

/// POST /api/v1/documents — 仅创建元数据（无实体文件的占位记录）
///
/// 安全说明：**绝不接受客户端传入 `file_path`**。
/// 否则用户可以写入任意服务器路径，再通过 `/documents/:id/file` 读取任意文件。
/// 实体文件只能通过 `upload` 接口由服务端自行落盘。
pub async fn create_book(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(req): Json<CreateBookRequest>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let created = state
        .book_service
        .create(
            claims.uid,
            req.title,
            req.author.unwrap_or_default(),
            // 永远为空：占位记录没有实体文件
            String::new(),
            0,
            req.mime_type.unwrap_or_else(|| "application/pdf".into()),
        )
        .await?;

    Ok((StatusCode::CREATED, Json(serde_json::to_value(created)?)))
}

/// PUT /api/v1/documents/:id — 更新书籍元数据
pub async fn update_book(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateBookRequest>,
) -> ApiResult<Json<Value>> {
    let updated = state
        .book_service
        .update(
            claims.uid,
            id,
            req.title,
            req.author,
            req.metadata_json,
            req.page_count,
        )
        .await?;

    Ok(Json(serde_json::to_value(updated)?))
}

/// DELETE /api/v1/documents/:id — 删除书籍（连同磁盘文件）
pub async fn delete_book(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    // 先取实体拿到 file_path，删除成功后再清理磁盘
    let book = state.book_service.get_entity(claims.uid, id).await?;
    state.book_service.delete(claims.uid, id).await?;

    if !book.file_path.is_empty() {
        if let Err(e) = tokio::fs::remove_file(&book.file_path).await {
            // 文件删除失败不影响数据库删除结果，仅记录
            tracing::warn!(path = %book.file_path, error = %e, "删除书籍文件失败");
        }
    }

    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/v1/documents/search — 搜索书籍
pub async fn search_books(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<Value>> {
    let (page, limit) = clamp_page(q.page, q.limit);
    let result = state
        .book_service
        .search(claims.uid, &q.q, page, limit)
        .await?;
    Ok(Json(serde_json::to_value(result)?))
}

/// POST /api/v1/documents/upload — multipart 上传实体文件并入库
///
/// 表单字段：`file`（必填）、`title`（可选）、`author`（可选）
pub async fn upload_book(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    mut multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let mut title: Option<String> = None;
    let mut author: Option<String> = None;
    let mut stored: Option<StoredFile> = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::InvalidInput(format!("表单解析失败: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        match name.as_str() {
            "title" => {
                title = Some(field.text().await.map_err(|e| {
                    AppError::InvalidInput(format!("读取 title 失败: {e}"))
                })?);
            }
            "author" => {
                author = Some(field.text().await.map_err(|e| {
                    AppError::InvalidInput(format!("读取 author 失败: {e}"))
                })?);
            }
            "file" => {
                let filename = field.file_name().unwrap_or("upload.bin").to_owned();
                stored = Some(
                    store_stream(&state.config.data_dir, &claims.uid, &filename, &mut field).await?,
                );
            }
            _ => { /* 未知字段直接忽略 */ }
        }
    }

    let stored = stored.ok_or_else(|| AppError::InvalidInput("缺少 file 字段".into()))?;
    let book_title = title
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| stored.display_title.clone());

    let created = state
        .book_service
        .create(
            claims.uid,
            book_title,
            author.unwrap_or_default(),
            stored.path.clone(),
            stored.size,
            stored.mime_type.to_owned(),
        )
        .await;

    match created {
        Ok(book) => Ok((StatusCode::CREATED, Json(serde_json::to_value(book)?))),
        Err(e) => {
            // 入库失败时回收已落盘的文件，避免产生孤儿文件
            let _ = tokio::fs::remove_file(&stored.path).await;
            Err(e)
        }
    }
}

/// GET /api/v1/documents/:id/file — 流式下载/在线阅读（支持单段 Range）
pub async fn download_book(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let book = state.book_service.get_entity(claims.uid, id).await?;

    if book.file_path.is_empty() {
        return Err(AppError::NotFound("该书暂无实体文件".into()));
    }

    let mut file = tokio::fs::File::open(&book.file_path)
        .await
        .map_err(|_| AppError::NotFound("实体文件已丢失".into()))?;
    let total = file
        .metadata()
        .await
        .map_err(|e| AppError::Storage(format!("读取文件元数据失败: {e}")))?
        .len();

    let range = parse_range(&headers, total)?;

    let (status, start, end) = match range {
        Some((s, e)) => (StatusCode::PARTIAL_CONTENT, s, e),
        None => (StatusCode::OK, 0, total.saturating_sub(1)),
    };

    let len = if total == 0 { 0 } else { end - start + 1 };

    if start > 0 {
        file.seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(|e| AppError::Storage(format!("定位文件失败: {e}")))?;
    }
    let stream = tokio_util::io::ReaderStream::new(file.take(len));

    let filename = std::path::Path::new(&book.file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("book");
    let disposition = format!(
        "inline; filename=\"{filename}\"; filename*=UTF-8''{}",
        percent_encode(filename)
    );

    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, book.mime_type.as_str())
        .header(header::CONTENT_LENGTH, len.to_string())
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_DISPOSITION, disposition)
        // 禁止浏览器嗅探（上传的 PDF/EPUB 内容不可信）
        .header("x-content-type-options", "nosniff")
        .body(Body::from_stream(stream))
        .map_err(|e| AppError::Internal(format!("构造响应失败: {e}")))?;

    if status == StatusCode::PARTIAL_CONTENT {
        let value = format!("bytes {start}-{end}/{total}");
        if let Ok(hv) = HeaderValue::from_str(&value) {
            response.headers_mut().insert(header::CONTENT_RANGE, hv);
        }
    }

    Ok(response)
}

/// 上传路由的 body 上限（仅该路由生效）
pub fn upload_body_limit() -> DefaultBodyLimit {
    DefaultBodyLimit::max(MAX_UPLOAD_BYTES)
}

// ── 内部工具 ──

struct StoredFile {
    path: String,
    size: i64,
    mime_type: &'static str,
    display_title: String,
}

/// 将 multipart 字段流式写入磁盘，边写边校验 MAGIC 与大小
async fn store_stream(
    data_dir: &str,
    user_id: &i64,
    filename: &str,
    field: &mut axum::extract::multipart::Field<'_>,
) -> ApiResult<StoredFile> {
    let ext = std::path::Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if ext != "pdf" && ext != "epub" {
        return Err(AppError::InvalidFile("仅支持 PDF / EPUB 文件".into()));
    }

    let display_title = std::path::Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("未命名")
        .to_owned();

    let dir = std::path::Path::new(data_dir).join(user_id.to_string());
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Storage(format!("创建目录失败: {e}")))?;

    let id = uuid::Uuid::new_v4();
    let final_path = dir.join(format!("{id}.{ext}"));
    let tmp_path = dir.join(format!("{id}.{ext}.part"));

    let mut out = tokio::fs::File::create(&tmp_path)
        .await
        .map_err(|e| AppError::Storage(format!("创建文件失败: {e}")))?;

    let mut written: usize = 0;
    let mut head: Vec<u8> = Vec::with_capacity(8);

    loop {
        let chunk = match field.chunk().await {
            Ok(Some(c)) => c,
            Ok(None) => break,
            Err(e) => {
                cleanup(&tmp_path).await;
                return Err(AppError::InvalidFile(format!("读取上传流失败: {e}")));
            }
        };

        if written == 0 {
            head.extend_from_slice(&chunk[..chunk.len().min(8)]);
        }
        written += chunk.len();
        if written > MAX_UPLOAD_BYTES {
            cleanup(&tmp_path).await;
            return Err(AppError::InvalidFile(format!(
                "文件超过上限 {} MiB",
                MAX_UPLOAD_BYTES / 1024 / 1024
            )));
        }
        if let Err(e) = out.write_all(&chunk).await {
            cleanup(&tmp_path).await;
            return Err(AppError::Storage(format!("写入文件失败: {e}")));
        }
    }

    if written == 0 {
        cleanup(&tmp_path).await;
        return Err(AppError::InvalidFile("上传文件为空".into()));
    }

    // 魔数校验：拒绝伪造后缀的文件
    let mime_type = match sniff_mime(&ext, &head) {
        Some(m) => m,
        None => {
            cleanup(&tmp_path).await;
            return Err(AppError::InvalidFile(
                "文件内容与扩展名不符（魔数校验失败）".into(),
            ));
        }
    };

    out.flush()
        .await
        .map_err(|e| AppError::Storage(format!("刷盘失败: {e}")))?;
    out.sync_all()
        .await
        .map_err(|e| AppError::Storage(format!("同步磁盘失败: {e}")))?;
    drop(out);

    tokio::fs::rename(&tmp_path, &final_path)
        .await
        .map_err(|e| AppError::Storage(format!("重命名文件失败: {e}")))?;

    Ok(StoredFile {
        path: final_path.to_string_lossy().into_owned(),
        size: written as i64,
        mime_type,
        display_title,
    })
}

fn sniff_mime(ext: &str, head: &[u8]) -> Option<&'static str> {
    match ext {
        // PDF 必须以 %PDF- 开头（允许前面有少量空白/BOM）
        "pdf" if head.starts_with(b"%PDF-") => Some("application/pdf"),
        // EPUB 是 ZIP 容器：PK\x03\x04 / PK\x05\x06（空包）
        "epub" if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") => {
            Some("application/epub+zip")
        }
        _ => None,
    }
}

async fn cleanup(path: &std::path::Path) {
    if let Err(e) = tokio::fs::remove_file(path).await {
        tracing::warn!(path = %path.display(), error = %e, "清理临时文件失败");
    }
}

/// 解析单段 `bytes=start-end`；非法 Range 返回 416
fn parse_range(headers: &HeaderMap, total: u64) -> ApiResult<Option<(u64, u64)>> {
    let Some(raw) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) else {
        return Ok(None);
    };
    let Some(spec) = raw.strip_prefix("bytes=") else {
        return Err(AppError::InvalidInput("仅支持 bytes Range".into()));
    };
    // 多段 Range 暂不支持，退化为整文件返回更安全
    if spec.contains(',') {
        return Ok(None);
    }

    let (start_s, end_s) = spec
        .split_once('-')
        .ok_or_else(|| AppError::InvalidInput("Range 格式错误".into()))?;

    if total == 0 {
        return Err(AppError::InvalidInput("文件为空，无法读取区间".into()));
    }

    let (start, end) = if start_s.is_empty() {
        // bytes=-500 → 末尾 500 字节
        let suffix: u64 = end_s
            .parse()
            .map_err(|_| AppError::InvalidInput("Range 格式错误".into()))?;
        let len = suffix.min(total);
        (total - len, total - 1)
    } else {
        let start: u64 = start_s
            .parse()
            .map_err(|_| AppError::InvalidInput("Range 格式错误".into()))?;
        let end: u64 = if end_s.is_empty() {
            total - 1
        } else {
            end_s
                .parse::<u64>()
                .map_err(|_| AppError::InvalidInput("Range 格式错误".into()))?
                .min(total - 1)
        };
        (start, end)
    };

    if start > end || start >= total {
        return Err(AppError::InvalidInput("Range 超出文件范围".into()));
    }
    Ok(Some((start, end)))
}

/// 仅保留 RFC 3986 unreserved 字符，其余百分号编码
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_pdf_and_epub() {
        assert_eq!(sniff_mime("pdf", b"%PDF-1.7"), Some("application/pdf"));
        assert_eq!(sniff_mime("epub", b"PK\x03\x04"), Some("application/epub+zip"));
        assert_eq!(sniff_mime("pdf", b"PK\x03\x04"), None);
        assert_eq!(sniff_mime("txt", b"hello"), None);
    }

    #[test]
    fn parses_range_variants() {
        let mut h = HeaderMap::new();
        assert!(parse_range(&h, 100).expect("no range").is_none());

        h.insert(header::RANGE, HeaderValue::from_static("bytes=0-9"));
        assert_eq!(parse_range(&h, 100).expect("range"), Some((0, 9)));

        h.insert(header::RANGE, HeaderValue::from_static("bytes=10-"));
        assert_eq!(parse_range(&h, 100).expect("open range"), Some((10, 99)));

        h.insert(header::RANGE, HeaderValue::from_static("bytes=-5"));
        assert_eq!(parse_range(&h, 100).expect("suffix range"), Some((95, 99)));

        h.insert(header::RANGE, HeaderValue::from_static("bytes=200-300"));
        assert!(parse_range(&h, 100).is_err());
    }
}
