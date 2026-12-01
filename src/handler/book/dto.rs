//! 书籍接口的请求 DTO 与公共常量。

use serde::Deserialize;

/// 单文件上限：200 MiB
pub const MAX_UPLOAD_BYTES: usize = 200 * 1024 * 1024;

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
