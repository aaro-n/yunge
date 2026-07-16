# WebPub Manifest — OPDS 2.0 资源描述规范

> **定位**：OPDS 2.0 / Readium Web Publication Manifest 是 OPDS Feed 中每个 Publication 的"标准元数据 + 资源列表"。
> **设计原则**：复用 20-数据模型实现.md 的 `Locator` 概念，输出严格的 W3C/Readium JSON-LD 格式。
> **参考基准**：
> - [Readium WebPub Manifest 规范](https://github.com/readium/webpub-manifest) `schema/publication.schema.json`
> - [OPDS 2.0 规范](https://github.com/opds-community/specs) `opds-2.0.md`
> - [Readium Architecture](https://github.com/readium/architecture) `models/locators/`
> **更新日期**：2026-07-15

---

## 一、为什么需要 WebPub Manifest？

OPDS 1.2 用 Atom XML，**每个 entry 是简化的 `<title>/<id>/<link>` 列表**。
OPDS 2.0 用 JSON-LD，**每个 publication 是完整的 WebPub Manifest**：

| 特性 | OPDS 1.2 (Atom) | OPDS 2.0 (WebPub Manifest) |
|------|:---:|:---:|
| 阅读位置 | ❌ 无 | ✅ `positions` 字段 |
| 资源列表 | ❌ 只列 link | ✅ `readingOrder` + `resources` |
| 目录 | ❌ 无 | ✅ `toc` 嵌套结构 |
| 标注 | ❌ 无 | ✅ `annotations` 字段 |
| 加密 | ❌ 无 | ✅ `encrypted` 字段 |
| 图像 | ❌ 简单 `<link>` | ✅ 完整的 `image` 数组 |

**WebPub Manifest = 出版物的"自描述文档"**，客户端拿到一份 JSON 就能知道：
- 怎么读（`readingOrder`）
- 进度在哪（`positions`）
- 目录结构（`toc`）
- 标注有哪些（`annotations`）

---

## 二、规范位置与 JSON Schema 验证

- **Readium 规范**：https://github.com/readium/webpub-manifest
- **JSON Schema**：[webpub-manifest schema/](https://github.com/readium/webpub-manifest)（含 `publication.schema.json`、`link.schema.json`、`metadata.schema.json`、`contributor.schema.json`）
- **JSON-LD 上下文**：[webpub-manifest context.jsonld](https://github.com/readium/webpub-manifest)

### 2.0 编译时 Schema 验证

生成的 WebPub Manifest JSON 必须通过 Readium 官方 JSON Schema 验证：

```rust
#[cfg(test)]
mod tests {
    const SCHEMA: &str = include_str!("../../schemas/publication.schema.json");

    #[test]
    fn test_manifest_validates() {
        let manifest = build_test_manifest();
        let json = serde_json::to_value(&manifest).unwrap();
        let schema = serde_json::from_str(SCHEMA).unwrap();
        let compiled = jsonschema::JSONSchema::compile(&schema).unwrap();
        assert!(compiled.validate(&json).next().is_none());
    }
}
```

---

## 三、Rust 实现

### 3.1 领域模型

```rust
// src/domain/webpub.rs

use chrono::{DateTime, Utc};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use crate::domain::one_or_many::OneOrMany;

/// WebPub Manifest 根对象
///
/// 规范：https://github.com/readium/webpub-manifest/blob/master/schema/manifest.schema.json
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPubManifest {
    /// JSON-LD 上下文（必须包含 webpub 和 opds 上下文）
    /// 支持单值或数组反序列化
    #[serde(rename = "@context")]
    pub context: OneOrMany<String>,

    /// 元数据
    pub metadata: WebPubMetadata,

    /// 链接（self / search / annotationService 等）
    #[serde(default)]
    pub links: Vec<WebPubLink>,

    /// 阅读顺序（spine）— 必填
    pub reading_order: Vec<WebPubLink>,

    /// 资源列表（图片、样式、字体、脚本等）
    #[serde(default)]
    pub resources: Vec<WebPubLink>,

    /// 目录（toc）— 可选
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toc: Option<WebPubNavigation>,

    /// 标注集合
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotations: Option<Value>, // 用 20 中的 AnnotationSet JSON

    /// 加密信息
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encrypted: Option<Value>,

    /// 阅读位置（页码位置索引）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positions: Option<WebPubPositions>,

    /// 文本方向
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_direction: Option<String>,
}

/// 多语言字符串 — WebPub Manifest 的 `title` / `description` 等字段支持 language-map
///
/// 单语言场景序列化为 `"Title"`，多语言场景序列化为 `{"en": "Title", "zh": "标题"}`
///
/// 参考 [webpub-manifest context.jsonld](https://github.com/readium/webpub-manifest)：
/// `@container: @language` 声明 title/description 字段支持多语言映射。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LocalizedString {
    Single(String),
    Multi(HashMap<String, String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPubMetadata {
    /// Readium 内部标识符（urn:uuid:...）
    #[serde(rename = "@type")]
    pub r#type: String,  // "Publication"

    /// 出版物遵循的规范 URI 列表
    /// 示例：["https://readium.org/webpub-manifest/profiles/pdf"]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conforms_to: Option<OneOrMany<String>>,

    /// 标题 — 支持多语言（language-map）
    ///
    /// 单语言：`"Title"`（Rust 侧常用）
    /// 多语言：`{"en": "Title", "zh": "标题"}`（EPUB 多语言场景）
    ///
    /// 参考 [webpub-manifest context.jsonld](https://github.com/readium/webpub-manifest)：
    /// `title` 定义为 `{"@id": "http://schema.org/name", "@container": "@language"}`
    pub title: LocalizedString,

    pub identifier: String,
    pub language: OneOrMany<String>,
    pub modified: DateTime<Utc>,

    /// 创作者（作者）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<OneOrMany<String>>,

    /// 译者
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translator: Option<OneOrMany<String>>,

    /// 编辑
    #[serde(skip_serializing_if = "Option::is_none")]
    pub editor: Option<OneOrMany<String>>,

    /// 绘画
    #[serde(skip_serializing_if = "Option::is_none")]
    pub illustrator: Option<OneOrMany<String>>,

    /// 出版者
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<OneOrMany<String>>,

    /// 出版日期
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,

    /// 描述
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// 主题
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subject: Vec<String>,

    /// 排序键
    #[serde(skip_serializing_if = "Option::is_none", rename = "sortAs")]
    pub sort_as: Option<String>,

    /// 序号
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<f64>,

    /// 媒体类型（application/pdf, application/epub+zip）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type_alt: Option<String>,

    /// 序号（所属集合）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub belongs_to: Option<WebPubBelongsTo>,

    /// 图像（封面等）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image: Vec<String>,

    /// 渲染信息（replaces 取舍）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rendition: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPubBelongsTo {
    pub series: Option<WebPubSeries>,
    pub collection: Option<WebPubCollection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebPubSeries {
    pub name: String,
    pub position: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebPubCollection {
    pub name: String,
    pub position: Option<f64>,
}

/// WebPub Link（readingOrder / resources / links 通用）
///
/// **规范约束**（参考 [webpub-manifest link.schema.json](https://github.com/readium/webpub-manifest)）：
/// - `readingOrder` 和 `resources` 中的每个 link **必须有 `type`**（媒体类型）
/// - `href` 格式取决于 `templated`：
///   - `templated=false/null` → `href` 必须是 `uri-reference`
///   - `templated=true` → `href` 必须是 `uri-template`（含 `{` `}` 占位符）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPubLink {
    /// URL（相对或绝对）
    ///
    /// 非模板链接：uri-reference 格式，如 `/files/42/pages/001.pdf`
    /// 模板链接（templated=true）：uri-template 格式，如 `/search?q={query}`
    pub href: String,

    /// 媒体类型 — **必填**
    ///
    /// 规范要求 readingOrder/resources 中的所有 link 必须包含 media type。
    /// PDF: "application/pdf"、EPUB XHTML: "application/xhtml+xml"、封面: "image/jpeg"
    #[serde(rename = "type")]
    pub media_type: String,

    /// 是否为 URI 模板（如搜索链接）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub templated: Option<bool>,

    /// 关系（self / alternate / cover / ...）
    /// 支持单字符串或数组
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rel: Option<OneOrMany<String>>,

    /// 标题
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,

    /// 高度（图像 / PDF 页面）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,

    /// 宽度
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,

    /// 持续时间（音频 / 视频，秒）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,

    /// 字节大小
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,

    /// 加密属性 (LCP)
    ///
    /// 参考 r2-streamer-js 和 LCP 规范，为未来 DRM 支持做准备。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<LinkProperties>,

    /// 替代资源
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternates: Option<Vec<WebPubLink>>,
// ... existing code ...
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<WebPubLink>>,
}

/// Link Properties，用于加密等元数据
///
/// 规范: https://readium.org/lcp-specs/releases/lcp/latest.html
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkProperties {
    /// LCP 加密信息
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encrypted: Option<Encryption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Encryption {
    /// 加密算法
    pub algorithm: String, // e.g., "http://www.w3.org/2001/04/xmlenc#aes256-cbc"
    /// 压缩方法
    pub compression: Option<String>,
    /// 原始长度
    pub original_length: Option<u64>,
}


/// 目录（嵌套）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPubNavigation {
    pub title: Option<String>,
    pub href: Option<String>,
    #[serde(default)]
    pub children: Vec<WebPubNavigation>,
}

/// 阅读位置（页码 + 标题）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebPubPositions {
    /// 总位置数
    pub total: u32,

    /// 位置信息
    #[serde(default)]
    pub positions: Vec<WebPubPosition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPubPosition {
    /// 位置索引（0-based）
    pub position: u32,

    /// href（指向 readingOrder 中的某个 link）
    pub href: String,

    /// 进度 0.0 ~ 1.0
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progression: Option<f64>,

    /// 标题
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}
```

### 3.2 构造器

```rust
// src/service/webpub_service.rs

use crate::domain::webpub::*;
use crate::domain::document::Document;

pub struct WebPubBuilder;

impl WebPubBuilder {
    pub fn from_document(doc: &Document, base_url: &str) -> WebPubManifest {
        let is_pdf = doc.mime_type == "application/pdf";
        let doc_base_url = format!("{}/files/{}", base_url, doc.id);

        WebPubManifest {
            context: vec![
// ... existing code ...
                "https://opds.io/2.0/context.jsonld".into(),
            ],
            metadata: WebPubMetadata {
                r#type: "Publication".into(),
                title: doc.title.clone(),
                identifier: format!("urn:uuid:{}", doc.id),
                language: vec![doc.language.clone()],
                modified: doc.updated_at,
                author: doc.authors.clone(),
                publisher: doc.publishers.clone(),
                published: doc.issued.clone(),
                description: doc.description.clone(),
                image: vec![format!("{}/cover.jpg", doc_base_url)],
                ..Default::default()
            },
            reading_order: Self::build_reading_order(doc, &doc_base_url),
            resources: Self::build_resources(doc, &doc_base_url),
            toc: Self::build_toc(doc, &doc_base_url),
            positions: Self::build_positions(doc, &doc_base_url),
            links: vec![
                WebPubLink {
                    rel: Some("self".into()),
                    href: format!("{}/opds/v2/publication/{}", base_url, doc.id),
                    media_type: "application/webpub+json".into(),
                    // ...
                },
                WebPubLink {
                    rel: Some("http://opds-spec.org/image/cover".into()),
                    href: format!("{}/cover.jpg", doc_base_url),
                    media_type: "image/jpeg".into(),
                    // ...
                },
            ],
// ... existing code ...
            text_direction: Some("auto".into()),
        }
    }

    fn build_reading_order(doc: &Document, doc_base_url: &str) -> Vec<WebPubLink> {
        let is_pdf = doc.mime_type == "application/pdf";
        (1..=doc.page_count).map(|i| {
            if is_pdf {
                WebPubLink {
                    href: format!("{}/pages/{:03}.pdf", doc_base_url, i),
                    media_type: "application/pdf".into(),
                    // ...
                }
            } else {
                // EPUB 章节
                WebPubLink {
                    href: format!("{}/chapters/chapter-{:02}.xhtml", doc_base_url, i),
                    media_type: "application/xhtml+xml".into(),
                    // ...
                }
            }
        }).collect()
    }

    fn build_resources(doc: &Document, doc_base_url: &str) -> Vec<WebPubLink> {
        let mut links = Vec::new();
        // 封面
        links.push(WebPubLink {
            href: format!("{}/cover.jpg", doc_base_url),
            media_type: "image/jpeg".into(),
            rel: Some("cover".into()),
            // ...
        });
        // 缩略图
        for i in 1..=doc.page_count {
            links.push(WebPubLink {
                href: format!("{}/thumbs/{:03}.jpg", doc_base_url, i),
                media_type: "image/jpeg".into(),
                // ...
            });
        }
        // EPUB 内嵌资源 (CSS, Fonts)
        // 注意：这部分应在 EPUB 解析时提取并存储
        // links.push(...)
        links
    }

    fn build_toc(doc: &Document, doc_base_url: &str) -> Option<WebPubNavigation> {
        // 从 doc.toc_json 反序列化，并递归地将 href 路径转换为绝对 URL
        if let Some(toc_str) = doc.toc_json.as_ref() {
            if let Ok(mut toc) = serde_json::from_str::<WebPubNavigation>(toc_str) {
                absolutize_toc_hrefs(&mut toc, doc_base_url);
                return Some(toc);
            }
        }
        None
    }

    fn build_positions(doc: &Document, doc_base_url: &str) -> Option<WebPubPositions> {
        // 注意：EPUB 的 positions 列表是复杂的计算过程，
        // 应该在文件导入和解析阶段（见 34-EPUB处理实现.md）完成，
        // 然后从数据库字段（如 doc.positions_json）读取，而非在此处实时计算。
        // 此处仅为 PDF 生成简单示例。
        let total = doc.page_count as u32;
        Some(WebPubPositions {
            total,
            positions: (1..=total).map(|i| WebPubPosition {
                position: i,
                href: format!("{}/pages/{:03}.pdf", doc_base_url, i),
                progression: Some(i as f64 / total as f64),
                title: None,
            }).collect(),
        })
    }
}

/// 递归将 TOC link 中的 href 转换为绝对 URL
fn absolutize_toc_hrefs(nav: &mut WebPubNavigation, base_url: &str) {
    if let Some(href) = &mut nav.href {
        *href = format!("{}{}", base_url, href);
    }
    for child in &mut nav.children {
        absolutize_toc_hrefs(child, base_url);
    }
}

```

### 3.3 Handler

```rust
// src/handler/webpub_handler.rs

use axum::{extract::{State, Path}, http::header, response::IntoResponse, Json};

pub async fn get_publication(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<impl IntoResponse, AppError> {
    let doc = state.document_service.find_by_id(id).await?;
    let manifest = WebPubBuilder::from_document(&doc);
    
    // 可选：附加 annotations
    let mut manifest = manifest;
    if let Some(anno) = state.annotation_service.export_set(id, doc.user_id).await? {
        manifest.annotations = Some(serde_json::to_value(&anno)?);
    }
    
    Ok((
        StatusCode::OK,
        [("content-type", "application/webpub+json; charset=utf-8")],
        Json(manifest),
    ))
}
```

### 3.4 路由

```rust
// src/handler/mod.rs

// OPDS 2.0 + WebPub Manifest
let opds2 = Router::new()
    .route("/opds/v2/catalog", get(opds_handler::catalog_v2))
    .route("/opds/v2/catalog/search", get(opds_handler::search_v2))
    .route("/opds/v2/publication/{id}", get(webpub_handler::get_publication))
    .route("/opds/v2/publication/{id}/manifest",

    // 基于 r2-streamer-js 的实践，增加 ETag 缓存和资源预取 (Prefetch) Link 头
    let manifest_json = serde_json::to_string(&manifest)?;
    let etag = format!("\"{}\"", sha256::digest(&manifest_json));

    let prefetch_links = manifest.resources.iter()
        .filter(|link| link.media_type.starts_with("image/")) // 预取封面和缩略图
        .map(|link| format!("<{}>; rel=prefetch", link.href))
        .collect::<Vec<_>>()
        .join(", ");
    
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/webpub+json; charset=utf-8"),
            (header::ETAG, etag),
            (header::LINK, prefetch_links),
        ],
        manifest_json
## 四、完整示例输出

`GET /opds/v2/publication/42` 的响应：

```json
{
  "@context": [
    "https://readium.org/webpub-manifest/context.jsonld",
    "https://opds.io/2.0/context.jsonld"
  ],
  "metadata": {
    "@type": "Publication",
    "title": "深入理解计算机系统（第3版）",
    "identifier": "urn:uuid:42",
    "language": ["zh"],
    "modified": "2026-07-14T10:00:00Z",
    "author": ["Randal E. Bryant", "David R. O'Halloron"],
    "publisher": ["机械工业出版社"],
    "published": "2016-11",
    "description": "本书从程序员的视角详细阐述计算机系统的本质概念",
    "image": ["/files/42/cover.jpg"],
    "belongsTo": {
      "series": { "name": "计算机科学丛书", "position": 3.0 }
    }
  },
  "links": [
    { "rel": "self", "href": "/opds/v2/publication/42", "type": "application/webpub+json" },
    { "rel": "http://opds-spec.org/image/cover", "href": "/files/42/cover.jpg", "type": "image/jpeg" },
    { "rel": "http://opds-spec.org/acquisition", "href": "/files/42/original.pdf", "type": "application/pdf" }
  ],
  "readingOrder": [
    { "href": "/files/42/pages/001.pdf", "type": "application/pdf" },
    { "href": "/files/42/pages/002.pdf", "type": "application/pdf" },
    "..." // 800 页
  ],
  "resources": [
    { "href": "/files/42/cover.jpg", "type": "image/jpeg", "rel": "cover", "width": 400, "height": 600 },
    { "href": "/files/42/thumbs/001.jpg", "type": "image/jpeg", "width": 150, "height": 200 },
    "..."
  ],
  "toc": {
    "title": "目录",
    "children": [
      { "title": "第 1 章 计算机系统漫游", "href": "/files/42/pages/001.pdf" },
      { "title": "第 2 章 信息的表示和处理", "href": "/files/42/pages/025.pdf" }
    ]
  },
  "positions": {
    "total": 800,
    "positions": [
      { "position": 1, "href": "/files/42/pages/001.pdf", "progression": 0.00125 },
      "..."
    ]
  },
  "annotations": {
    "@context": "http://www.w3.org/ns/anno.jsonld",
    "type": "AnnotationSet",
    "totalItems": 42,
    "items": [ "..." ]
  }
}
```

---

## 五、缓存策略

WebPub Manifest 包含全部章节 URL，是高频查询目标：

```
L1: Redis 缓存  → key: "webpub:{doc_id}"  → TTL 1 小时
L2: 数据库      → 文档元数据 + 章节列表
L3: 现算         → 从 documents + document_content 聚合
```

```rust
// src/util/webpub_cache.rs

pub async fn get_or_build(
    redis: &mut Connection, doc_id: i32, doc: &Document,
) -> Result<WebPubManifest, AppError> {
    let key = format!("webpub:{}", doc_id);
    if let Ok(Some(json)) = redis.get::<_, String>(&key).await {
        if let Ok(m) = serde_json::from_str(&json) {
            return Ok(m);
        }
    }
    let manifest = WebPubBuilder::from_document(doc);
    let json = serde_json::to_string(&manifest)?;
    let _: () = redis.set_ex(&key, json, 3600).await?;
    Ok(manifest)
}
```

**失效时机**：
- 文档元数据更新（标题/作者）
- 新增/删除标注
- 章节内容变化

---

## 六、与现有文档的关系

| 文档 | 关系 |
|------|------|
| `12-OPDS扩展协议.md` | 父文档，本文件是 OPDS 2.0 部分的展开 |
| `20-数据模型实现.md` | `AnnotationSet` 通过 `annotations` 字段挂载 |
| `16-S3存储方案.md` | `readingOrder` 链接走 S3 签名 URL（302 跳转） |
| `27-标注导出与迁移方案.md` | 导出格式兼容（AnnotationSet 是 annotations 字段值） |

---

## 七、客户端使用

### Thorium Reader

```
"webpub" 协议 → 直接打开 WebPub Manifest URL
```

### Readium LCP 客户端

同样支持 WebPub Manifest。

### 自定义前端

```typescript
const pub = await fetch('/opds/v2/publication/42').then(r => r.json());
console.log('Pages:', pub.readingOrder.length);
console.log('TOC:', pub.toc);
console.log('Annotations:', pub.annotations.totalItems);
```

---

## 八、测试

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_context_required() {
        let doc = Document::sample();
        let manifest = WebPubBuilder::from_document(&doc);
        assert!(manifest.context.contains(
            &"https://readium.org/webpub-manifest/context.jsonld".to_string()
        ));
    }

    #[test]
    fn test_pdf_reading_order_count() {
        let mut doc = Document::sample();
        doc.page_count = 100;
        let manifest = WebPubBuilder::from_document(&doc);
        assert_eq!(manifest.reading_order.len(), 100);
    }

    #[test]
    fn test_positions_progression() {
        let doc = Document::sample(); // page_count = 10
        let manifest = WebPubBuilder::from_document(&doc);
        let positions = manifest.positions.unwrap();
        assert_eq!(positions.total, 10);
        assert_eq!(positions.positions[4].progression, Some(0.5));
    }
}
```
