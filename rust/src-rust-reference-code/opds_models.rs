//! 参考代码：OPDS 2.0 完整数据模型 + Link Relations 枚举
//!
//! - **来源**: https://github.com/opds-community/specs
//!   - 规范: `opds-2.0.md` — OPDS 2.0 JSON-LD catalog 规范
//!   - Schema: `schema/` — JSON Schema 定义
//! - **核心模式**:
//!   1. **Link Relations 枚举** — 用 enum 替代 String，增强健壮性和可发现性
//!   2. **Grouped Feeds** — 通过 `groups` 角色组织多个 publication 集合
//!   3. **Price 模型** — 商业化场景的标准价格对象
//!   4. **Facets** — 按语言/作者/格式的动态筛选维度

use serde::{Deserialize, Serialize};

// ============================================================
// 1. OPDS 2.0 Catalog 主体结构
// ============================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2Catalog {
    pub metadata: OPDS2Metadata,
    #[serde(default)]
    pub links: Vec<OPDS2Link>,
    #[serde(default)]
    pub publications: Vec<OPDS2Publication>,
    /// 分组目录：编辑推荐、热门书籍、新书上架
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<OPDS2Group>,
    /// Facets 筛选维度
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facets: Vec<OPDS2Facet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_info: Option<OPDS2SearchInfo>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2Metadata {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_of_items: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items_per_page: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_page: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
}

// ============================================================
// 2. Link Relations 枚举（类型安全）
// ============================================================
/// 来源: https://specs.opds.io/opds-2.0.html#link-relations
/// 规范定义了 http://opds-spec.org/acquisition, shelf 等标准 rel
/// 用 enum 替代 String，增强代码健壮性和可发现性

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OPDSCatalogRelation {
    /// 当前 Feed 自身
    #[serde(rename = "self")]
    Self_,
    /// 起始目录
    #[serde(rename = "start")]
    Start,
    /// 子目录
    #[serde(rename = "subsection")]
    Subsection,
    /// 获取文件（下载）
    #[serde(rename = "http://opds-spec.org/acquisition")]
    Acquisition,
    /// 缩略图
    #[serde(rename = "http://opds-spec.org/image/thumbnail")]
    ImageThumbnail,
    /// 搜索
    #[serde(rename = "search")]
    Search,
    /// 分页
    #[serde(rename = "next")]
    Next,
    #[serde(rename = "previous")]
    Previous,
    #[serde(rename = "first")]
    First,
    #[serde(rename = "last")]
    Last,
    /// 书架
    #[serde(rename = "http://opds-spec.org/shelf")]
    Shelf,
    /// 标注服务
    #[serde(rename = "http://www.w3.org/ns/oa#annotationService")]
    AnnotationService,
    /// 兜底：非标准 rel
    #[serde(untagged)]
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OPDS2Link {
    pub rel: OPDSCatalogRelation,   // ★ 从 String 升级为 enum
    pub href: String,
    #[serde(rename = "type")]
    pub media_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub templated: Option<bool>,
}

// ============================================================
// 3. Grouped Feeds（分组目录）
// ============================================================
/// 来源: https://specs.opds.io/opds-2.0.html#grouped-feeds
/// 将多个 publications 集合到一个逻辑分组下

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2Group {
    pub metadata: OPDS2Metadata,
    #[serde(default)]
    pub links: Vec<OPDS2Link>,
    #[serde(default)]
    pub publications: Vec<OPDS2Publication>,
}

// ============================================================
// 4. Price 模型（商业化预留）
// ============================================================
/// 来源: https://github.com/opds-community/specs `opds-2.0.md`
/// 规范定义 price 对象含 currency 和 value

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2Price {
    pub value: f64,
    /// ISO 4217 货币代码（"USD", "CNY"）
    pub currency: String,
}

// ============================================================
// 5. Publication + Facets + SearchInfo
// ============================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2Publication {
    pub metadata: PublicationMetadata,
    #[serde(default)]
    pub links: Vec<OPDS2Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<OPDS2Image>,
    /// 价格（商业化预留）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<OPDS2Price>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PublicationMetadata {
    #[serde(rename = "@type")]
    pub r#type: String,              // "http://schema.org/Book"
    pub identifier: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub author: Vec<NameOnly>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_of_pages: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NameOnly { pub name: String }

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2Image {
    pub href: String,
    #[serde(rename = "type")]
    pub media_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rel: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2Facet {
    pub metadata: OPDS2Metadata,
    #[serde(default)]
    pub links: Vec<OPDS2Link>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2SearchInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hits: Vec<OPDS2SearchHit>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OPDS2SearchHit {
    pub page_num: i32,
    pub snippet: String,
}
