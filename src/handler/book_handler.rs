//! 书籍/文档 Handler — 通过 BookService 编排
//!
//! Phase 2: DTO 隔离 — handler 不直接暴露 domain 实体

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::Value;

use crate::middleware::ApiError;
use crate::AppState;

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
    pub file_path: Option<String>,
    pub file_size: Option<i64>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBookRequest {
    pub title: Option<String>,
    pub author: Option<String>,
    pub metadata_json: Option<String>,
    pub page_count: Option<i32>,
}

/// Helper: convert serde_json error to ApiError
fn serde_err(e: serde_json::Error) -> ApiError {
    ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: e.to_string(),
    }
}

// ── Handler ──

/// GET /api/v1/documents — 获取书籍列表（分页）
pub async fn list_books(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let page = q.page.unwrap_or(1).max(1);
    let limit = q.limit.unwrap_or(20).clamp(1, 100);

    let result = state.book_service.list(page, limit).await?;
    let json = serde_json::to_value(result).map_err(serde_err)?;
    Ok(Json(json))
}

/// GET /api/v1/documents/:id — 获取书籍详情
pub async fn get_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let book = state.book_service.get_by_id(id).await?;
    let json = serde_json::to_value(book).map_err(serde_err)?;
    Ok(Json(json))
}

/// POST /api/v1/documents — 创建书籍记录
pub async fn create_book(
    State(state): State<AppState>,
    Json(req): Json<CreateBookRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let created = state.book_service.create(
        req.title,
        req.author.unwrap_or_default(),
        req.file_path.unwrap_or_default(),
        req.file_size.unwrap_or(0),
        req.mime_type.unwrap_or_else(|| "application/pdf".into()),
    ).await?;

    let json = serde_json::to_value(created).map_err(serde_err)?;
    Ok((StatusCode::CREATED, Json(json)))
}

/// PUT /api/v1/documents/:id — 更新书籍元数据
pub async fn update_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateBookRequest>,
) -> Result<Json<Value>, ApiError> {
    let updated = state.book_service.update(
        id,
        req.title,
        req.author,
        req.metadata_json,
        req.page_count,
    ).await?;

    let json = serde_json::to_value(updated).map_err(serde_err)?;
    Ok(Json(json))
}

/// DELETE /api/v1/documents/:id — 删除书籍
pub async fn delete_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.book_service.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/v1/documents/search — 搜索书籍
pub async fn search_books(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Value>, ApiError> {
    let page = q.page.unwrap_or(1).max(1);
    let limit = q.limit.unwrap_or(20).clamp(1, 100);

    let result = state.book_service.search(&q.q, page, limit).await?;
    let json = serde_json::to_value(result).map_err(serde_err)?;
    Ok(Json(json))
}
