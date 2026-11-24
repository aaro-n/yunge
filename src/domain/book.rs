//! Book 领域实体
//!
//! 参考: 20-数据模型实现.md

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 书籍/文档实体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    /// 归属用户 — 多租户隔离的第一道防线
    pub user_id: i64,
    pub title: String,
    pub author: String,
    pub file_path: String,
    pub file_size: i64,
    pub mime_type: String,
    pub page_count: i32,
    pub cover_path: String,
    pub metadata_json: String, // JSON string for extensible metadata
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Book {
    /// 创建新书籍（用于上传时构造）
    pub fn new(
        user_id: i64,
        title: String,
        author: String,
        file_path: String,
        file_size: i64,
        mime_type: String,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: 0,
            user_id,
            title,
            author,
            file_path,
            file_size,
            mime_type,
            page_count: 0,
            cover_path: String::new(),
            metadata_json: "{}".into(),
            created_at: now,
            updated_at: now,
        }
    }
}
