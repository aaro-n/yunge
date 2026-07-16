//! 参考代码：KOReader Sync 协议兼容端点 + 版本化 MIME + 时间戳冲突解决
//!
//! - **来源**: https://github.com/koreader/koreader-sync-server
//!   - 协议实现: `syncs_controller.lua` — 核心同步端点逻辑
//!   - Redis Key: `user:{user}:document:{md5hash}:percentage/progress/device`
//! - **核心模式**:
//!   1. **版本化 MIME 类型** — `application/vnd.koreader.v1+json` 在 MIME 中包含版本号
//!   2. **时间戳 + 设备ID 冲突解决** — LWW (Last-Write-Wins) 多设备同步
//!   3. **极简同步协议** — 仅 MD5 哈希 + 进度，不存储文件名（隐私保护）
//!   4. **本项目的版本化 MIME** — `application/vnd.book-server.v1+json`

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================
// 1. 版本化 MIME 类型常量
// ============================================================
/// 来源: koreader-sync-server `application/vnd.koreader.v1+json`
/// 本项目: `application/vnd.book-server.v1+json`
/// 在 MIME 类型中包含版本号确保协议升级时的向后兼容性

pub const KOBO_SYNC_MIME: &str = "application/vnd.koreader.v1+json";
pub const BOOK_SERVER_V1_MIME: &str = "application/vnd.book-server.v1+json";

// ============================================================
// 2. KOReader Sync 请求/响应模型
// ============================================================

/// KOReader 同步进度请求
/// 来源: https://github.com/koreader/koreader-sync-server `syncs_controller.lua`
#[derive(Debug, Serialize, Deserialize)]
pub struct KoreaderProgressRequest {
    /// 文档 MD5 哈希（前1024字节），不暴露文件名
    pub document_hash: String,
    /// 阅读进度 0.0 ~ 1.0
    pub progress: f64,
    /// 阅读百分比 0.0 ~ 100.0
    pub percentage: Option<f64>,
    /// 设备标识
    pub device: Option<String>,
    /// 设备唯一 ID
    pub device_id: Option<String>,
    /// 客户端时间戳（用于 LWW 冲突解决）
    pub timestamp: Option<DateTime<Utc>>,
}

/// KOReader 同步进度响应
#[derive(Debug, Serialize, Deserialize)]
pub struct KoreaderProgressResponse {
    pub username: String,
    pub document_hash: String,
    pub progress: f64,
    pub percentage: f64,
    pub device: Option<String>,
    pub device_id: Option<String>,
    pub timestamp: DateTime<Utc>,
}

// ============================================================
// 3. LWW 冲突解决（时间戳 + 设备ID）
// ============================================================
/// 来源: https://github.com/koreader/koreader-sync-server Redis key 设计
/// Redis Key: `user:{user}:document:{hash}:percentage/progress/device/device_id/timestamp`
///
/// 冲突解决策略：Last-Write-Wins（时间戳最新者获胜）
/// 同时记录 device_id 用于审计追踪

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadProgress {
    pub user_id: i64,
    pub document_hash: String,
    pub progress: f64,
    pub percentage: f64,
    pub device_id: String,
    pub device_name: Option<String>,
    /// 设备侧的最后修改时间
    pub last_modified_on_device: DateTime<Utc>,
    /// 服务端记录的最后更新时间
    pub updated_at: DateTime<Utc>,
}

impl ReadProgress {
    /// LWW 冲突解决：比较时间戳，只有更新的才接受
    pub fn should_overwrite(&self, incoming: &KoreaderProgressRequest) -> bool {
        incoming.timestamp
            .map(|ts| ts > self.last_modified_on_device)
            .unwrap_or(true) // 无时间戳默认接受
    }
}

// ============================================================
// 4. KOReader Sync Endpoint 实现
// ============================================================

/// PUT /kosync/syncs/progress
/// KOReader 兼容的进度同步端点
/// 来源: https://github.com/koreader/koreader-sync-server `syncs_controller.lua`
pub async fn kosync_put_progress(
    State(state): State<AppState>,
    Path(username): Path<String>,
    Json(req): Json<KoreaderProgressRequest>,
) -> impl IntoResponse {
    // 1. 计算 Redis Key（与 KOReader 协议兼容）
    let redis_key = format!(
        "user:{}:document:{}:progress",
        username, req.document_hash
    );

    // 2. 检查冲突（LWW）
    // let existing = state.redis.get::<ReadProgress>(&redis_key).await?;
    // if let Some(existing) = existing {
    //     if !existing.should_overwrite(&req) {
    //         return (StatusCode::CONFLICT, Json(existing)).into_response();
    //     }
    // }

    // 3. 存储进度
    let response = KoreaderProgressResponse {
        username,
        document_hash: req.document_hash.clone(),
        progress: req.progress,
        percentage: req.percentage.unwrap_or(req.progress * 100.0),
        device: req.device,
        device_id: req.device_id,
        timestamp: Utc::now(),
    };

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, KOBO_SYNC_MIME)],
        Json(response),
    )
        .into_response()
}

/// GET /kosync/syncs/progress/{document_hash}
/// KOReader 兼容的进度获取端点
pub async fn kosync_get_progress(
    State(state): State<AppState>,
    Path((username, document_hash)): Path<(String, String)>,
) -> impl IntoResponse {
    let redis_key = format!(
        "user:{}:document:{}:progress",
        username, document_hash
    );
    // let progress = state.redis.get::<ReadProgress>(&redis_key).await?;
    let response = KoreaderProgressResponse {
        username,
        document_hash: document_hash.clone(),
        progress: 0.5, // placeholder
        percentage: 50.0,
        device: None,
        device_id: None,
        timestamp: Utc::now(),
    };
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, KOBO_SYNC_MIME)],
        Json(response),
    )
        .into_response()
}

// ============================================================
// 5. 本项目版本化 MIME 端点（参考 KOReader 设计）
// ============================================================
/// 获取用户设置（返回时带版本化 MIME 类型）
/// GET /api/v1/sync/settings
/// Content-Type: application/vnd.book-server.v1+json
pub async fn get_user_settings_v1(
    State(_state): State<AppState>,
) -> impl IntoResponse {
    let settings = serde_json::json!({
        "theme": "dark",
        "font_size": 16,
        "page_mode": "scroll",
    });
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, BOOK_SERVER_V1_MIME)],
        Json(settings),
    )
        .into_response()
}

// Placeholder
#[derive(Clone)]
pub struct AppState;
