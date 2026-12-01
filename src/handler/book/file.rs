//! 实体文件读取：单段 Range 下载 / 在线阅读（供 PDF.js 直读）。

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Response,
    Extension,
};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::util::jwt::Claims;
use crate::util::{ApiResult, AppError};
use crate::AppState;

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
