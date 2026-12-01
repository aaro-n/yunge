//! 书籍元数据 CRUD 与搜索 Handler — 通过 BookService 编排。

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Extension, Json,
};
use serde_json::Value;

use super::dto::{CreateBookRequest, ListQuery, SearchQuery, UpdateBookRequest};
use crate::util::jwt::Claims;
use crate::util::ApiResult;
use crate::AppState;

fn clamp_page(page: Option<i64>, limit: Option<i64>) -> (i64, i64) {
    (page.unwrap_or(1).max(1), limit.unwrap_or(20).clamp(1, 100))
}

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
