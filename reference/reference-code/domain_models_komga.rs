//! 参考代码：Komga 领域模型设计模式
//!
//! - **来源**: https://github.com/gotson/komga
//!   - 核心模型: `komga-domain/src/main/kotlin/org/gotson/komga/domain/model/`
//!   - Book.kt — Book 实体含 fileHash + fileHashKoreader 双重哈希
//!   - R2Locator.kt — Readium Locator 的 Kotlin 生产级实现
//!   - SeriesMetadata.kt — 每个字段带 `*Lock` 标志
//! - **核心模式**:
//!   1. **双重哈希** — content_hash (SHA256) + koreader_hash (前1024字节MD5) 兼容 KOReader
//!   2. **Metadata Lock** — 每个元数据字段有对应的 `locked` 标志，控制是否自动重新解析
//!   3. **TSID** — 时间有序唯一ID，B-Tree 索引友好
//!   4. **R2Locator** — Readium Locator 的书签/进度/批注位置标准格式
//!   5. **Auditable** — createdDate + lastModifiedDate 所有实体继承

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================
// 1. 双重哈希策略（兼容 KOReader）
// ============================================================
/// Komga Book.kt: fileHash (SHA256) + fileHashKoreader (前1024字节MD5)
/// KOReader 对不同格式的哈希计算方式特殊，需要独立存储

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub name: String,
    pub url: String,                     // 文件路径 URI
    pub file_last_modified: DateTime<Utc>,
    pub file_size: i64,
    pub file_hash: String,               // SHA256 全文件哈希，用于防重
    pub file_hash_koreader: Option<String>, // KOReader partial MD5（阶梯采样 11×1KB），专用于 KOReader 同步
    pub series_id: Option<i64>,
    pub library_id: i64,
    pub oneshot: bool,
    // Auditable
    pub created_date: DateTime<Utc>,
    pub last_modified_date: DateTime<Utc>,
}

/// 计算 KOReader 兼容哈希
///
/// 与 KOReader `frontend/util.lua::partialMD5()` 完全一致：
/// 从 offset 0 开始，每次取样 1KB，下一次 offset = 1024 << (2*i)，最多 11 块。
/// 切勿简化为「前 1KB 的 MD5」——那样 >1KB 的书全部无法命中。
pub fn compute_koreader_hash<R: std::io::Read + std::io::Seek>(reader: &mut R) -> std::io::Result<String> {
    use md5::{Digest, Md5};
    use std::io::{Read, Seek, SeekFrom};

    const SAMPLE_SIZE: u64 = 1024;
    const SAMPLE_COUNT: usize = 11;

    let mut hasher = Md5::new();
    let mut offset: u64 = 0;
    let mut buf = [0u8; SAMPLE_SIZE as usize];

    for i in 0..SAMPLE_COUNT {
        reader.seek(SeekFrom::Start(offset))?;
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        offset = match SAMPLE_SIZE.checked_shl((2 * i) as u32) {
            Some(o) => o,
            None => break,
        };
    }

    Ok(format!("{:x}", hasher.finalize()))
}

// ============================================================
// 2. Metadata Lock 模式
// ============================================================
/// Komga SeriesMetadata.kt: 每个字段有对应的 `*Lock` 标志
/// 控制是否允许从 EPUB/PDF 内置元数据中自动重新解析覆盖

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Locked<T> {
    pub value: T,
    pub locked: bool,
}

impl<T> Locked<T> {
    pub fn new(value: T) -> Self {
        Self { value, locked: false }
    }
    pub fn locked(value: T) -> Self {
        Self { value, locked: true }
    }
    /// 只有在未锁定时才更新
    pub fn maybe_update(&mut self, new_value: T) {
        if !self.locked {
            self.value = new_value;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesMetadata {
    pub title: Locked<String>,
    pub title_sort: Locked<Option<String>>,
    pub summary: Locked<Option<String>>,
    pub reading_direction: Locked<ReadingDirection>,
    pub publisher: Locked<Option<String>>,
    pub age_rating: Locked<Option<i32>>,
    pub language: Locked<Option<String>>,
    pub genres: Locked<Vec<String>>,
    pub tags: Locked<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ReadingDirection {
    #[serde(rename = "ltr")]
    LeftToRight,
    #[serde(rename = "rtl")]
    RightToLeft,
    #[serde(rename = "ttb")]
    TopToBottom,
}

// ============================================================
// 3. TSID（Time-Sorted Unique Identifier）
// ============================================================
/// Komga 使用 TsidCreator.getTsid256() 生成有序唯一ID
/// Rust 对应方案：使用 `tsid` crate 或自实现

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tsid(i64);

impl Tsid {
    /// 生成新的 TSID（简化实现，生产环境建议用 `tsid` crate）
    pub fn new() -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        // 简化：时间戳左移 + 随机后缀
        let random: i16 = rand::random();
        Self((now << 16) | (random as i64 & 0xFFFF))
    }
}

// ============================================================
// 4. R2Locator（Readium Locator 的生产级实现）
// ============================================================
/// Komga R2Locator.kt 的 Rust 等价实现
/// 用于书签进度、高亮/注释定位

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct R2Locator {
    pub href: String,
    #[serde(rename = "type")]
    pub media_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locations: Option<R2Locations>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<R2LocatorText>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct R2Locations {
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub fragments: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progression: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_progression: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct R2LocatorText {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

// ============================================================
// 5. Library 配置粒度
// ============================================================
/// Komga Library: 可独立控制每种格式的扫描开关

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Library {
    pub id: i64,
    pub name: String,
    pub root: String,                // 根路径 URI
    pub scan_cbx: bool,
    pub scan_pdf: bool,
    pub scan_epub: bool,
    pub scan_interval_seconds: i64,
    pub hash_files: bool,             // 是否计算文件哈希
    pub hash_pages: bool,             // 是否计算页面哈希
    pub oneshots_directory: Option<String>, // 单册书籍目录
    pub created_date: DateTime<Utc>,
    pub last_modified_date: DateTime<Utc>,
}

// ============================================================
// 6. ReadProgress（带设备追踪）
// ============================================================
/// Komga ReadProgress: page + completed + device + locator

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadProgress {
    pub book_id: i64,
    pub user_id: i64,
    pub page: i32,
    pub completed: bool,
    pub device_id: String,
    pub device_name: Option<String>,
    pub locator: Option<R2Locator>,
    pub created_date: DateTime<Utc>,
    pub last_modified_date: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locked_maybe_update_when_unlocked() {
        let mut title = Locked::new("旧标题".to_string());
        title.maybe_update("新标题".to_string());
        assert_eq!(title.value, "新标题");
    }

    #[test]
    fn test_locked_maybe_update_when_locked() {
        let mut title = Locked::locked("手动标题".to_string());
        title.maybe_update("自动解析标题".to_string());
        assert_eq!(title.value, "手动标题");
    }

    #[test]
    fn test_koreader_hash_length() {
        let data = vec![0u8; 2048];
        let hash = compute_koreader_hash(&data);
        assert_eq!(hash.len(), 32); // MD5 hex = 32 chars
    }

    #[test]
    fn test_tsid_uniqueness() {
        let a = Tsid::new();
        let b = Tsid::new();
        assert_ne!(a, b);
    }
}
