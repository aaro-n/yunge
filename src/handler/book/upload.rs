//! 实体文件上传：multipart 流式落盘 + 魔数校验 + 大小上限。

use axum::{
    extract::{DefaultBodyLimit, Multipart, State},
    http::StatusCode,
    Extension, Json,
};
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use super::dto::MAX_UPLOAD_BYTES;
use crate::util::jwt::Claims;
use crate::util::{ApiResult, AppError};
use crate::AppState;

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
                title = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| AppError::InvalidInput(format!("读取 title 失败: {e}")))?,
                );
            }
            "author" => {
                author = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| AppError::InvalidInput(format!("读取 author 失败: {e}")))?,
                );
            }
            "file" => {
                let filename = field.file_name().unwrap_or("upload.bin").to_owned();
                stored = Some(
                    store_stream(&state.config.data_dir, &claims.uid, &filename, &mut field)
                        .await?,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_pdf_and_epub() {
        assert_eq!(sniff_mime("pdf", b"%PDF-1.7"), Some("application/pdf"));
        assert_eq!(
            sniff_mime("epub", b"PK\x03\x04"),
            Some("application/epub+zip")
        );
        assert_eq!(sniff_mime("pdf", b"PK\x03\x04"), None);
        assert_eq!(sniff_mime("txt", b"hello"), None);
    }
}
