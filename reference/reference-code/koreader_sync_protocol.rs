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
    Extension, Json,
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
///
/// 🔴 **字段类型必须与真机一致**：
///   * `progress` 是**字符串**（EPUB 为 XPointer，如 `/body/DocFragment[3].0`；
///     PDF 为页码字符串 `"12"`），**不是** f64；
///   * `percentage` 才是 f64（0.0 ~ 1.0，注意不是 0~100）；
///   * `timestamp` 是 **Unix 秒级整数**，不是 ISO 8601 字符串。
/// 类型写错会让 KOReader 客户端解析失败 / 永远判定“服务器数据过旧”。
#[derive(Debug, Serialize, Deserialize)]
pub struct KoreaderProgressRequest {
    /// 文档 partial MD5（阶梯采样 11×1KB，见 29 §1.4），不暴露文件名
    pub document_hash: String,
    /// 阅读进度：XPointer 字符串或页码字符串
    pub progress: String,
    /// 阅读百分比 0.0 ~ 1.0
    pub percentage: Option<f64>,
    /// 设备标识
    pub device: Option<String>,
    /// 设备唯一 ID
    pub device_id: Option<String>,
    /// 客户端时间戳（Unix 秒，用于 LWW 冲突解决）
    pub timestamp: Option<i64>,
}

/// KOReader 同步进度响应
#[derive(Debug, Serialize, Deserialize)]
pub struct KoreaderProgressResponse {
    pub username: String,
    pub document_hash: String,
    pub progress: String,
    pub percentage: f64,
    pub device: Option<String>,
    pub device_id: Option<String>,
    /// Unix 秒级时间戳
    pub timestamp: i64,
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
    /// XPointer 或页码字符串
    pub progress: String,
    pub percentage: f64,
    pub device_id: String,
    pub device_name: Option<String>,
    /// 设备侧的最后修改时间（Unix 秒）
    pub last_modified_on_device: i64,
    /// 服务端记录的最后更新时间
    pub updated_at: DateTime<Utc>,
}

impl ReadProgress {
    /// LWW 冲突解决：比较时间戳，只有更新的才接受
    pub fn should_overwrite(&self, incoming: &KoreaderProgressRequest) -> bool {
        incoming
            .timestamp
            .map(|ts| ts > self.last_modified_on_device)
            .unwrap_or(true) // 无时间戳默认接受
    }
}

// ============================================================
// 4. KOReader Sync Endpoint 实现
// ============================================================
// 🔴 路由 SSOT：官方 koreader-sync-server 暴露
//   PUT /syncs/progress
//   GET /syncs/progress/:document
// 云阁把整棵子树挂在 `/koreader` 前缀下（见 55-全局架构收敛决议 D-14）：
//   PUT /koreader/syncs/progress
//   GET /koreader/syncs/progress/:document_hash
// 注意：不是 `/koreader/v1/syncs/progress`（多一段 v1 会让 KOReader 404），
// 也不是 `/koreader-sync/*`。KOReader 客户端只配置「服务器地址」，路径由它自己拼。

/// PUT /koreader/syncs/progress
/// KOReader 兼容的进度同步端点
/// 来源: https://github.com/koreader/koreader-sync-server `syncs_controller.lua`
pub async fn kosync_put_progress(
    State(_state): State<AppState>,
    // 用户名由 Basic Auth 中间件注入，不放在路径里（官方协议即如此）
    Extension(username): Extension<Username>,
    Json(req): Json<KoreaderProgressRequest>,
) -> impl IntoResponse {
    let _redis_key = format!(
        "user:{}:document:{}:progress",
        username.0, req.document_hash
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
        username: username.0,
        document_hash: req.document_hash.clone(),
        progress: req.progress.clone(),
        percentage: req.percentage.unwrap_or_default(),
        device: req.device,
        device_id: req.device_id,
        timestamp: Utc::now().timestamp(),
    };

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, KOBO_SYNC_MIME)],
        Json(response),
    )
        .into_response()
}

/// GET /koreader/syncs/progress/:document_hash
/// KOReader 兼容的进度获取端点
pub async fn kosync_get_progress(
    State(_state): State<AppState>,
    Extension(username): Extension<Username>,
    Path(document_hash): Path<String>,
) -> impl IntoResponse {
    let _redis_key = format!(
        "user:{}:document:{}:progress",
        username.0, document_hash
    );
    // 官方行为：进度不存在时返回 200 + 空 JSON `{}`，绝不返回 404，
    // 否则 KOReader 会提示同步失败并阻断阅读。
    let response = KoreaderProgressResponse {
        username: username.0,
        document_hash,
        progress: String::new(), // placeholder
        percentage: 0.0,
        device: None,
        device_id: None,
        timestamp: Utc::now().timestamp(),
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

/// Basic Auth 中间件注入的用户名（newtype，避免误用裸 String）
#[derive(Debug, Clone)]
pub struct Username(pub String);
