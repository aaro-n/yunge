//! 参考代码：Kavita 用户权限、年龄限制与细粒度访问控制
//!
//! - **来源**: https://github.com/Kareadita/Kavita
//!   - 权限模型: `Kavita/Server/Domain/Models/AppUser.cs` — AgeRestriction + accessible libraries
//!   - 设置同步: `Kavita/Server/Domain/Models/` — UserSettings 实体
//! - **核心模式**:
//!   1. **年龄限制 (AgeRestriction)** — 内容分级控制
//!   2. **库级权限 (Library Access)** — 用户只能访问被授权的书库
//!   3. **UserSettings 跨设备同步** — 阅读器偏好随用户漫游
//!   4. **Scanner → Analyzer → Sidecar 流水线** — 文件发现→元数据分析→外部信息合并

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================
// 1. 用户模型（含年龄限制 + 库级权限）
// ============================================================
/// Kavita AppUser.cs: AgeRestriction + accessible libraries

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUser {
    pub id: i64,
    pub email: String,
    pub username: String,
    pub password_hash: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub is_active: bool,

    /// 年龄限制（0 = 无限制）
    /// 来源: https://github.com/Kareadita/Kavita `AppUser.cs` AgeRestriction
    pub age_restriction: AgeRestriction,

    /// 可访问的书库 ID 列表
    /// 来源: https://github.com/Kareadita/Kavita `AppUser.cs` Libraries access
    pub accessible_libraries: Vec<i64>,

    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgeRestriction {
    /// 年龄等级：0=无限制, 13=PG-13, 18=R18
    pub age_rating: i32,
    /// 是否强制限制（true=不允许关闭限制）
    pub include_restricted: bool,
}

impl Default for AgeRestriction {
    fn default() -> Self {
        Self { age_rating: 0, include_restricted: false }
    }
}

// ============================================================
// 2. 用户-书库权限关联（白名单模式）
// ============================================================
/// 空表 = 所有用户可访问所有书库；有记录 = 白名单模式

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserLibraryAccess {
    pub user_id: i64,
    pub library_id: i64,
}

impl AppUser {
    /// 检查用户是否有权访问指定书库
    pub fn can_access_library(&self, library_id: i64) -> bool {
        self.accessible_libraries.is_empty() || self.accessible_libraries.contains(&library_id)
    }

    /// 检查用户是否可以查看指定年龄等级的内容
    pub fn can_view_age_rating(&self, rating: i32) -> bool {
        self.age_restriction.age_rating == 0 || rating <= self.age_restriction.age_rating
    }
}

// ============================================================
// 3. 用户设置（跨设备同步）
// ============================================================
/// Kavita 不仅同步阅读进度，还允许同步阅读器的个性化设置
/// 来源: https://github.com/Kareadita/Kavita 客户端设置同步

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSettings {
    pub user_id: i64,

    /// 阅读器设置（JSON 自由格式）
    /// 示例: {"theme":"dark","font_size":16,"page_mode":"scroll","background_color":"#fff"}
    pub reader_settings: serde_json::Value,

    /// 书架展示模式: "grid" | "list" | "cover"
    pub shelf_view: ShelfView,

    /// UI 语言偏好 BCP 47
    pub language: String,

    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShelfView {
    Grid,
    List,
    Cover,
}

// ============================================================
// 4. Scanner → Analyzer → Sidecar 元数据处理流水线
// ============================================================
/// Kavita 成熟的文件处理流水线：文件发现→元数据分析→外部信息合并
/// 来源: https://github.com/Kareadita/Kavita `Scanner` / `Analyzer` / `Sidecar`

/// 扫描阶段：发现文件系统变更
pub struct FileScanResult {
    pub new_files: Vec<String>,
    pub modified_files: Vec<String>,
    pub deleted_files: Vec<String>,
}

/// 分析阶段：提取文件内置元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub description: Option<String>,
    pub page_count: Option<i32>,
    pub format: String, // "epub", "pdf", "cbz"
}

/// Sidecar 外部元数据（如 comicinfo.xml）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidecarMetadata {
    pub title: Option<String>,
    pub series: Option<String>,
    pub volume: Option<i32>,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub age_rating: Option<i32>,
}

/// 元数据合并策略：Sidecar 优先覆盖 Analyzed
impl AnalyzedMetadata {
    pub fn merge_sidecar(&mut self, sidecar: SidecarMetadata) {
        if sidecar.title.is_some() { self.title = sidecar.title; }
        if sidecar.series.is_some() {
            // Series 信息合并到 title 或单独的 series 字段
        }
        if sidecar.summary.is_some() { self.description = sidecar.summary; }
        // ... 其他字段按需合并
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_age_restriction_filtering() {
        let user = AppUser {
            id: 1,
            email: "test@test.com".into(),
            username: "test".into(),
            password_hash: "hash".into(),
            display_name: None,
            avatar_url: None,
            is_active: true,
            age_restriction: AgeRestriction { age_rating: 13, include_restricted: false },
            accessible_libraries: vec![],
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            last_login_at: None,
        };
        assert!(user.can_view_age_rating(10));   // PG-10 < PG-13 ✓
        assert!(!user.can_view_age_rating(18));  // R18 > PG-13 ✗
    }

    #[test]
    fn test_library_access_empty_allows_all() {
        let user = AppUser {
            accessible_libraries: vec![],
            ..create_test_user()
        };
        assert!(user.can_access_library(42)); // 空列表 = 允许所有
    }

    #[test]
    fn test_library_access_whitelist() {
        let user = AppUser {
            accessible_libraries: vec![1, 2, 3],
            ..create_test_user()
        };
        assert!(user.can_access_library(2));
        assert!(!user.can_access_library(42));
    }

    fn create_test_user() -> AppUser {
        AppUser {
            id: 1,
            email: "test@test.com".into(),
            username: "test".into(),
            password_hash: "hash".into(),
            display_name: None,
            avatar_url: None,
            is_active: true,
            age_restriction: AgeRestriction::default(),
            accessible_libraries: vec![],
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            last_login_at: None,
        }
    }
}
