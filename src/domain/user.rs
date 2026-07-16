//! User 领域实体
//!
//! 参考: [Komga](https://github.com/gotson/komga) Auditable 模式
//!       reference/reference-code/domain_models_komga.rs

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 用户实体（阶段 2 最小版）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub role: String, // "user" | "admin"
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl User {
    /// 创建新用户，自动设置时间戳（阶段 3 handler 中使用）
    #[allow(dead_code)]
    pub fn new(username: String, password_hash: String) -> Self {
        let now = Utc::now();
        Self {
            id: 0,
            username,
            password_hash,
            role: "user".into(),
            created_at: now,
            updated_at: now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_user_sets_timestamps() {
        let user = User::new("alice".into(), "hash123".into());
        assert_eq!(user.username, "alice");
        assert!(user.created_at <= Utc::now());
        assert_eq!(user.created_at, user.updated_at);
    }
}
