# EPUB 处理实现 — 章节解析 + 原文提取 + CFI 生成（P1 提取设计；P0 只上传原始 PDF）

> 🔴 **2026-12-29 口径修正（`55` D-27/D-32/D-44/D-50）**：**P0 只上传原始 PDF（不解析）**；EPUB 章节解析与提取属于 **P1 客户端 CLI（`yunge pack`）**，服务端仍不解析原文件。P0 原始 PDF 上传不受 `cli_package_required` 阻断（见 `16` S-4）；该错误仅用于 P1/P2 内容包导入链路。
>
> **定位**：本文 = **客户端 CLI（`yunge`）的 EPUB 处理**：章节解析 + 原文提取 + 页级定位，不渲染、不生成 CFI 给阅读器；服务端不解析原 EPUB。
> **搜索决策（`55` D-37/D-62/D-63 / `60` v7.5）**：正文和章节资源定位保存在 PG。实例级三模式 `native`（默认）/ `pgroonga_full`（用户自装 PGroonga 可选）/ `external`（第三方首选候选 SeekStorm，按 D-63 暂缓启用；Tantivy/Groonga 历史/备选）。PG 保持 metadata、ACL 与活动版本权威；正文搜索实现随 `60` 契约推进，MVP 不承诺离线正文搜索。
> **内存预算**：≤ 30MB（比 PDF 文本提取更轻）
> **参考基准**：
> - [gotson/komga](https://github.com/gotson/komga) `komga/src/main/kotlin/org/gotson/komga/domain/model/Book.kt` — EPUB 章节切分 + 元数据提取（Kotlin）
> - [w3c/epub-specs](https://github.com/w3c/epub-specs) `epub34/authoring/` + `epub34/rs/` + `common/` — EPUB 3.4 创作规范 + 阅读系统规范 + 共享解析规则
> - [readium/architecture](https://github.com/readium/architecture) `streamer/parser/metadata.md` — EPUB 元数据解析的完整规则
> - [readium/swift-toolkit](https://github.com/readium/swift-toolkit) `Sources/Streamer/Parser/` — Parser 组合模式（`CompositePublicationParser` → `EpubParser`/`PdfParser`/`CbzParser`）
> - [edrlab/r2-streamer-js](https://github.com/edrlab/r2-streamer-js) `src/parser/` + `src/http/server.ts` — Publication Server 的 JS 参考实现（流式解包）
> - [janeczku/calibre-web](https://github.com/janeczku/calibre-web.git) `cps/editbooks.py` — MOBI→EPUB 转换
> - **[53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md)** — Kavita CSS 强隔离与双层宽容模式的集成设计（客户端渲染参考）
> **更新日期**：2026-11-18（2026-12-29 按 `55` D-27/D-43 改 CLI 口径）

---

## 一、处理范围

### CLI 做（`yunge`，用户本机执行）

| 操作 | 使用 crate | 内存 |
|------|-----------|------|
| 检测 EPUB 结构 | `epub` | ~5MB |
| 提取封面 | `epub` + `image` | ~10MB |
| 提取目录 (TOC) | `epub` | ~2MB |
| 提取纯文本 | `scraper` + `quick-xml` | ~15MB |
| 归一化 + chunk + 语言检测，生成内容包（D-33） | CLI 自身模块 | 待压测 |
| 上传内容包 → S3 暂存/校验 → PG 投影 | 上传协议（`07`/`72`） | — |

EPUB parser 只产出原文和定位，不生成 tokens（搜索侧按 `60` v7.5 三模式执行：`native` 默认 / `pgroonga_full` 可选 / `external` 第三方首选 SeekStorm，按 D-63 暂缓启用；Tantivy/Groonga 历史/备选）。

### 服务端做（只校验与导入）

| 操作 | 说明 |
|------|------|
| 校验内容包 manifest/checksum/chunk 不变量 | `55` D-33 / `72` v0.4 |
| 物化 PG `document_chunks` 投影、绑定 package ref、切换 `active_content_version` | `55` D-33 |
| 未处理原文件 | **P0 允许原始 PDF 上传并存储；P1 若需搜索则由 `yunge pack` 生成内容包，服务端仍不解析** |

### 服务端不做（`55` D-27 硬约束：不得绕过 package contract 解析原文件）

| 操作 | 原因 |
|------|------|
| EPUB 解析 / 章节提取 | 已下放 CLI |
| EPUB 渲染 | 客户端处理：Web 用 epub.js；Windows 用 Flutter（`55` D-43） |
| CFI 生成 | 客户端阅读时实时计算（§九） |
| 字体处理 | 客户端负责 |

### 未来扩展：SMIL / Media Overlays 解析（有声书支持）

> 参考: https://readium.org/architecture/navigator/  — Readium 架构详细描述了 EPUB3 Media Overlays（文本与音频同步高亮）
> 参考: https://github.com/w3c/sync-media-pub  — W3C 同步多媒体规范
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §4 优点1

Phase 2 若有声书支持，需要：
- 解析 EPUB3 中的 SMIL 文件（`*.smil`），提取时间戳与文本片段的映射
- `Locator.fragments` 支持 `"#t=120,180"` 时间片段
- 前端 Navigator 处理时间戳与高亮的精确同步

---

## 二、Cargo 依赖

```toml
[dependencies]
# EPUB 解析
epub = "1.0"           # 主流 EPUB 解析库，pure Rust
scraper = "0.18"       # HTML 解析（提取纯文本）
quick-xml = "0.36"     # XML 解析（提取 metadata）

# 图像处理（封面）
image = { version = "0.25", default-features = false, features = ["jpeg", "png"] }

# 搜索侧 tokenizer 按 `60` v7.5 当前契约与所选后端处理（native 默认 / pgroonga_full 可选 /
# external 第三方首选 SeekStorm 按 D-63 暂缓；Tantivy 为历史/备选，不是当前默认）；
# EPUB parser 只产出原文和章节资源定位，不生成在线 tokens。
```

---

## 三、EPUB 结构速览

```
mybook.epub (ZIP)
├── mimetype                  ← 内容固定 "application/epub+zip"
├── META-INF/
│   └── container.xml         ← 指向 OPF 文件
├── OEBPS/
│   ├── content.opf           ← 出版信息、章节列表
│   ├── nav.xhtml             ← EPUB 3 导航
│   ├── toc.ncx               ← EPUB 2 目录
│   ├── chapter1.xhtml        ← 章节正文
│   ├── chapter2.xhtml
│   └── images/cover.jpg
```

---

## 四、核心实现

### 4.1 领域模型

```rust
// src/domain/epub.rs

use serde::{Deserialize, Serialize};

/// EPUB 文档元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpubMetadata {
    pub title: String,
    pub authors: Vec<String>,
    pub publishers: Vec<String>,
    pub languages: Vec<String>,
    pub identifiers: Vec<String>,
    pub description: Option<String>,
    pub issued: Option<String>,  // ISO 8601
    pub modified: Option<String>,
    pub cover_href: Option<String>,
}

/// EPUB 章节（spine 项）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpubChapter {
    /// 章节顺序（0-based，对应 spine index）
    pub index: u32,
    /// 资源 ID（来自 OPF manifest）
    pub id: String,
    /// 文件路径（如 "OEBPS/chapter1.xhtml"）
    pub href: String,
    /// 媒体类型
    pub media_type: String,
    /// 章节标题（来自 nav.xhtml / toc.ncx）
    pub title: Option<String>,
    /// 章节原文（去 HTML 标签后的纯文本）；在线搜索索引由所选后端建立。
    pub raw_text: String,
    /// 字符数（用于统计）
    pub char_count: u32,
}

/// EPUB 处理结果
#[derive(Debug, Clone)]
pub struct ProcessedEpub {
    pub metadata: EpubMetadata,
    pub chapters: Vec<EpubChapter>,
    pub total_chars: u32,
    /// EPUB 类型：TextLayer / Corrupted
    pub epub_type: EpubType,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EpubType {
    /// 正常 EPUB
    TextLayer { chapter_count: u32 },
    /// 无法打开或损坏
    Corrupted { error: String },
}
```

### 4.2 解析入口

```rust
// src/epub/extract.rs

use crate::domain::epub::*;
use epub::doc::EpubDoc;
use std::path::Path;
use std::io::Read;

pub fn process_epub(path: &Path) -> Result<ProcessedEpub, AppError> {
    // 1. 打开 EPUB
    let mut doc = EpubDoc::new(path)
        .map_err(|e| AppError::Internal(format!("EPUB 打开失败: {}", e)))?;

    // 2. 提取元数据
    let metadata = extract_metadata(&mut doc);

    // 3. 提取章节
    let chapters = extract_chapters(&mut doc)?;
    let total_chars: u32 = chapters.iter().map(|c| c.char_count).sum();

    if chapters.is_empty() {
        return Ok(ProcessedEpub {
            metadata,
            chapters: vec![],
            total_chars: 0,
            epub_type: EpubType::Corrupted { error: "EPUB 无章节内容".into() },
        });
    }

    let chapter_count = chapters.len() as u32;
    Ok(ProcessedEpub {
        metadata,
        chapters,
        total_chars,
        epub_type: EpubType::TextLayer { chapter_count },
    })
}
```

### 4.3 元数据提取

```rust
// src/epub/extract.rs (续)

fn extract_metadata(doc: &mut EpubDoc) -> EpubMetadata {
    EpubMetadata {
        title: doc.mdata("title").unwrap_or_default(),
        authors: doc.mdata("creator").map(|s| vec![s]).unwrap_or_default(),
        publishers: doc.mdata("publisher").map(|s| vec![s]).unwrap_or_default(),
        languages: doc.mdata("language").map(|s| vec![s]).unwrap_or_default(),
        identifiers: doc.mdata("identifier").map(|s| vec![s]).unwrap_or_default(),
        description: doc.mdata("description"),
        issued: doc.mdata("date"),
        modified: None, // epub crate 暂不提供
        cover_href: None, // 通过 get_cover() 单独获取
    }
}
```

### 4.4 章节提取与原文保存

```rust
// src/epub/extract.rs (续)

fn extract_chapters(doc: &mut EpubDoc)
    -> Result<Vec<EpubChapter>, AppError> {
    let mut chapters = Vec::new();
    let spine_len = doc.get_num_pages();
    let mut idx = 0u32;

    while idx < spine_len as u32 {
        // 重置到第 idx 个 spine 资源
        doc.set_current_page(idx);

        // 读取章节内容
        let (content, mime) = doc.get_current()
            .map_err(|e| AppError::Internal(format!("读取章节失败: {}", e)))?;
        let content_str = String::from_utf8_lossy(&content).to_string();

        // 提取纯文本（去 HTML 标签）
        let plain_text = html_to_text(&content_str);

        // 跳过纯图片章节（小于 100 字符视为无文本）
        if plain_text.trim().len() < 100 {
            idx += 1;
            continue;
        }

        // 章节元数据
        let id = doc.get_current_id().unwrap_or_else(|| format!("chapter_{}", idx));
        let href = doc.get_current_href().unwrap_or_default();

        chapters.push(EpubChapter {
            index: idx,
            id,
            href,
            media_type: mime,
            title: None, // 后续从 nav.xhtml/toc.ncx 解析
            char_count: plain_text.chars().count() as u32,
            raw_text: plain_text,
        });

        idx += 1;
    }

    Ok(chapters)
}
```

### 4.5 HTML → 纯文本

```rust
// src/epub/extract.rs (续)

use scraper::{Html, Selector};

fn html_to_text(html: &str) -> String {
    let doc = Html::parse_document(html);
    let body_sel = Selector::parse("body").unwrap();

    let mut text = String::new();
    if let Some(body) = doc.select(&body_sel).next() {
        for node in body.text() {
            text.push_str(node);
            text.push(' ');
        }
    }

    // 规范化空白：合并连续空白，保留段落换行
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
```

### 4.6 目录解析（TOC）

```rust
// src/epub/extract.rs (续)

use quick_xml::events::Event;
use quick_xml::Reader;

pub fn extract_toc(doc: &mut EpubDoc) -> Result<Vec<TocItem>, AppError> {
    // EPUB 3 优先：nav.xhtml
    // EPUB 2 兜底：toc.ncx
    let toc_xml = doc.get_toc()
        .map_err(|e| AppError::Internal(format!("读取 TOC 失败: {}", e)))?
        .0; // (Vec<u8>, String)

    let xml = String::from_utf8_lossy(&toc_xml.0);
    parse_ncx_or_nav(&xml)
}

#[derive(Debug, Clone)]
pub struct TocItem {
    pub level: u32,
    pub title: String,
    pub href: String,
}

fn parse_ncx_or_nav(xml: &str) -> Result<Vec<TocItem>, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut items = Vec::new();
    let mut level = 0;
    let mut buf = Vec::new();
    let mut current_label = String::new();
    let mut in_nav_label = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if matches!(e.name().as_ref(), b"navPoint" | b"li") => {
                level += 1;
            }
            Ok(Event::End(e)) if matches!(e.name().as_ref(), b"navPoint" | b"li") => {
                level -= 1;
            }
            Ok(Event::Start(e)) if matches!(e.name().as_ref(), b"text" | b"a") => {
                in_nav_label = true;
            }
            Ok(Event::Text(e)) if in_nav_label => {
                current_label.push_str(&e.unescape().unwrap_or_default());
            }
            Ok(Event::End(_)) if in_nav_label => {
                in_nav_label = false;
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(AppError::Internal(format!("XML 解析失败: {}", e))),
            _ => {}
        }
        buf.clear();
    }
    Ok(items)
}
```

### 4.7 封面提取

```rust
// src/epub/extract.rs (续)

use image::ImageFormat;
use std::io::Cursor;

/// 提取 EPUB 封面（三级回退策略）。
///
/// 参考 [readium-js-viewer PackageParser.js](https://github.com/readium/readium-js-viewer) 的封面探测逻辑：
/// 1. EPUB3: manifest 中 `properties="cover-image"`
/// 2. EPUB2: `meta[name="cover"]` 指向的 item
/// 3. 兜底: 使用 epub 库默认的 `get_cover()`（通常是第一个图片）
pub fn extract_cover(doc: &mut EpubDoc) -> Result<Option<Vec<u8>>, AppError> {
    // 策略1: EPUB3 manifest properties="cover-image"
    for (id, href, mime) in &doc.resources {
        if mime.starts_with("image/") {
            // 检查 properties 是否包含 cover-image
            // 注意: epub crate 的 resources 列表可能不暴露 properties，
            // 需要手动解析 OPF 的 XML
            if has_cover_image_property(doc, id) {
                if let Ok(data) = doc.get_resource_by_path(href) {
                    if is_valid_image(&data) {
                        return Ok(Some(data));
                    }
                }
            }
        }
    }

    // 策略2: EPUB2 meta[name="cover"] / id="cover"
    if let Some(cover_id) = find_cover_meta(doc) {
        if let Some(href) = doc.resources.get(&cover_id).map(|(h, _)| h.clone()) {
            if let Ok(data) = doc.get_resource_by_path(&href) {
                if is_valid_image(&data) {
                    return Ok(Some(data));
                }
            }
        }
    }

    // 策略3: 使用 epub 库默认方法兜底
    let cover_data = match doc.get_cover() {
        Ok(d) => d,
        Err(_) => return Ok(None),
    };

    if !is_valid_image(&cover_data) {
        return Ok(None);
    }

    // 可选：缩放为固定尺寸（节省 S3 空间）
    // let img = image::load_from_memory(&cover_data)?;
    // let resized = img.resize(400, 600, image::imageops::FilterType::Lanczos3);
    // let mut buf = Vec::new();
    // resized.write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)?;

    Ok(Some(cover_data))
}

/// 验证数据是否为合法图像
fn is_valid_image(data: &[u8]) -> bool {
    image::guess_format(data).is_some()
}

/// 检查 OPF manifest 中某 item 是否有 properties="cover-image"
fn has_cover_image_property(doc: &EpubDoc, item_id: &str) -> bool {
    // epub crate 不直接暴露 properties，需手动解析 OPF XML
    // 简化处理：如果 get_cover() 失败且 resources 中有图片，逐个尝试
    // 实际实现中可用 quick-xml 解析 content.opf 的 manifest 节点
    false // 占位：Phase 2 用 quick-xml 实现完整解析
}

/// 查找 EPUB2 的 meta[name="cover"] 或 id="cover"
fn find_cover_meta(doc: &EpubDoc) -> Option<String> {
    // 尝试 epub crate 的 metadata 中查找 "cover" 键
    doc.metadata.get("cover")
        .and_then(|v| v.first().cloned())
        .cloned()
}
```
```

### 4.9 Readium positions 生成（基于 r2-streamer-js 分析新增）

`positions` 是 WebPub Manifest 的一个关键部分，它提供了一个虚拟的“页码”列表，使得客户端可以像操作 PDF 一样处理 EPUB 的进度和定位。

**此过程应在书籍导入时一次性计算完成，并将结果（JSON 格式）存入 `documents` 表的 `positions_json` 字段。**

#### 4.9.1 算法原理

> 🔴 **已按 Readium 官方实现纠正**（原文「拼接全书 plain_text 后按 2048 字节切分」是错的）。
> 权威依据：`readium/swift-toolkit` →
> `Sources/Streamer/Parser/EPUB/Services/EPUBPositionsService.swift`
> （`ReflowableStrategy.recommended = archiveEntryLength(pageLength: 1024)`），
> 以及 <https://github.com/readium/architecture/issues/123>。

正确算法：

1.  **逐资源独立计算**：`positions` 按 `readingOrder` 中的**每个资源（XHTML 章节）独立**计算，
   绝不跨文件拼接。
2.  **用归档字节长度**：取该资源在 ZIP 中的**原始归档长度**（`entryLength`，
    即未解压时的长度；也就是 `archive.properties.entryLength`），
    而非解压后的 HTML 字符数、也不是去标签后的纯文本长度。
3.  **每 1024 字节一个 position**：
    `count = max(1, ceil(entryLength / 1024.0))`。
    - 固定版式（`layout = pre-paginated`）资源**恒为 1 个 position**。
4.  **position 全局 1 基递增**：跨资源累加，`totalProgression = (position - 1) / totalCount`，
    其中 `totalCount = Σ count`。
5.  资源内的 `progression = i / count`（i 从 0 开始）。

#### 4.9.2 Rust 实现要点

```rust
// src/epub/positions.rs

use crate::domain::webpub::WebPubPosition;
use crate::domain::epub::EpubChapter;

/// Readium 统一使用 1024 字节（与 Adobe RMSDK 一致）
const BYTES_PER_POSITION: u64 = 1024;

pub fn calculate_positions(chapters: &[EpubChapter]) -> Vec<WebPubPosition> {
    // position 总数决定 totalProgression，需要先算一遍
    let counts: Vec<u32> = chapters
        .iter()
        .map(|c| {
            if c.is_fixed_layout {
                1
            } else {
                ((c.archive_entry_length as f64 / BYTES_PER_POSITION as f64).ceil() as u32).max(1)
            }
        })
        .collect();

    let total: u64 = counts.iter().map(|c| u64::from(*c)).sum();
    if total == 0 {
        return Vec::new();
    }

    let mut positions = Vec::new();
    let mut position_index: i64 = 1;

    for (chapter, count) in chapters.iter().zip(counts.iter()) {
        for i in 0..*count {
            positions.push(WebPubPosition {
                position: position_index,
                href: chapter.href.clone(),
                progression: Some(f64::from(i) / f64::from(*count)),
                // (position - 1) / totalCount，与 Readium 完全一致
                total_progression: Some((position_index - 1) as f64 / total as f64),
                title: chapter.title.clone(),
            });
            position_index += 1;
        }
    }

    positions
}
```

> `EpubChapter` 需额外携带两个字段：
> `archive_entry_length: u64`（ZIP 中央目录中的 uncompressed size）与
> `is_fixed_layout: bool`（来自 OPF 的 `rendition:layout`）。
> 二者在解析 OPF/容器时即可获得，无需解压全文。

#### 4.9.3 数据库集成

1.  在 `04-数据库设计.md` 的 `documents` 表中，新增一个 `positions_json` 字段：
    ```sql
    -- documents 表
    -- ...
    page_count INTEGER,
    positions_json JSONB, -- 新增：存储 WebPubPosition 列表
    language VARCHAR(10) DEFAULT 'auto',
    -- ...
    ```

2.  在 `process_epub_upload` 流程中，调用 `calculate_positions`，并将结果序列化为 JSON 存入数据库。


### 4.8 整合到 Service

> **2026-12-29 口径**：以下 `process_epub_upload` 服务端整合代码为历史草图，**已废止**。按 `55` D-27/D-32，提取与归一化在 `yunge` 完成，服务端整合路径改为「校验内容包 → 物化 `document_chunks` 投影 → 绑定 package ref / 切换 `active_content_version`」（历史引用：`72` 当时为 v0.2；现行内容包格式以 `72` v0.4 为准）。此段保留仅为演进对照，不代表现行实现。

```rust
// src/service/document_service.rs (续)

pub async fn process_epub_upload(
    &self, user_id: i32, file: &Path, title: Option<String>,
) -> Result<i32, AppError> {
    // 1. 计算 hash
    let sha256 = sha256_of_file(file)?;
    let koreader_hash = partial_md5_of_file(file, 1024)?;

    // 2. 提取内容
    let processed = epub::extract::process_epub(file)?;
    let ProcessedEpub { metadata, chapters, total_chars, .. } = processed;

    // 3. 提取封面
    let mut doc = EpubDoc::new(file)?;
    let cover = epub::extract::extract_cover(&mut doc)?;

    // 4. 入库
    let doc_id = self.document_repo.create(DocumentInput {
        user_id,
        title: title.or(metadata.title),
        sha256,
        koreader_hash,
        mime_type: "application/epub+zip",
        page_count: chapters.len() as i32,
        language: metadata.languages.first().cloned().unwrap_or("en".into()),
        ..Default::default()
    }).await?;

    // 5. 章节内容入库
    for ch in &chapters {
        self.content_repo.insert_chapter(doc_id, ch).await?;
    }

    // 6. 封面上传 S3
    if let Some(cover_data) = cover {
        let key = cover_key(&doc_id.to_string());
        self.s3.put_object(&key, &cover_data).await?;
    }

    // 7. 整本上传 S3
    let s3_key = original_key(&doc_id.to_string(), "epub");
    self.s3.upload_file(&s3_key, file).await?;

    Ok(doc_id)
}
```

---

## 五、内存与性能

### 5.1 内存预算

| 操作 | 峰值内存 | 说明 |
|------|---------|------|
| `EpubDoc::new()` | ~5MB | 解析 container.xml + OPF |
| 读取一章 | ~2MB | 单个 chapter XHTML |
| `html_to_text` | ~5MB | scraper DOM 树 |
| 在线搜索分词/分析 | 由选定后端承担 | 资源计入 PostgreSQL/搜索进程或同机整机预算 |
| **EPUB 解析** | 目标预算约 20MB，待压测 | 具体取决于章节和嵌入资源 |

### 5.2 大文件处理

EPUB 上限：**100MB**（比 PDF 200MB 更小，因为 EPUB 内嵌资源多）

```rust
// src/util/file_check.rs

pub fn check_epub_size(size: u64) -> Result<(), AppError> {
    const MAX: u64 = 100 * 1024 * 1024;
    if size > MAX {
        return Err(AppError::BadRequest(
            format!("EPUB 超过 {}MB 限制（CLI 工具处理）", MAX / 1024 / 1024)
        ));
    }
    Ok(())
}
```

---

## 六、错误处理

| 错误 | 处理 |
|------|------|
| ZIP 损坏 | 标记 `EpubType::Corrupted`，提示用户重新下载 |
| 加密 EPUB | 标记 `Encrypted`，拒绝（暂不支持解密） |
| 无文本章节（漫画 EPUB） | 跳过文本提取，保留章节元数据 |
| 编码非 UTF-8 | 自动 fallback 到 GBK（用 `encoding_rs`） |

### 6.1 编码 fallback

```rust
// src/epub/extract.rs (续)

fn decode_bytes(bytes: &[u8]) -> String {
    // 尝试 UTF-8
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    // 兜底 GBK
    let (cow, _, had_errors) = encoding_rs::GBK.decode(bytes);
    if !had_errors {
        return cow.into_owned();
    }
    // 最终兜底：lossy
    String::from_utf8_lossy(bytes).into_owned()
}
```

---

## 七、测试

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_sample_epub() {
        let path = "tests/fixtures/sample.epub";
        let result = process_epub(Path::new(path));
        assert!(result.is_ok());
        let processed = result.unwrap();
        assert!(processed.chapters.len() > 0);
        assert!(processed.total_chars > 100);
    }

    #[test]
    fn test_html_to_text_strips_tags() {
        let html = "<html><body><h1>标题</h1><p>正文 <b>粗体</b> 结尾</p></body></html>";
        let text = html_to_text(html);
        assert!(text.contains("标题"));
        assert!(text.contains("正文"));
        assert!(text.contains("粗体"));
        assert!(text.contains("结尾"));
        assert!(!text.contains("<"));
    }

    #[test]
    fn test_decoded_chinese() {
        // 模拟 GBK 编码的章节
        let gbk_bytes = b"\xc4\xe3\xba\xc3";  // "你好" in GBK
        let text = decode_bytes(gbk_bytes);
        assert!(text.contains("你好"));
    }
}
```

---

## 八、提取与阅读职责划分（按 `55` D-27/D-43 改写）

文本提取与阅读分属不同端，都不在服务端：

```
┌─────────────────────────────────────┐
│      yunge（用户本机）           │
│                                     │
│  EPUB → epub-rs 解析                │
│       → scraper 去 HTML 标签        │
│       → 归一化 + chunk（D-33）       │
│       → 生成内容包 → 上传 S3 暂存   │
└─────────────────────────────────────┘

┌─────────────────────────────────────┐
│         服务端（Rust）               │
│  校验内容包 manifest/checksum/chunk  │
│  → 物化 PG document_chunks 投影      │
│  → 绑定 package ref / active version │
└─────────────────────────────────────┘

┌─────────────────────────────────────┐
│       客户端（Web / Windows）        │
│  Web：epub.js 渲染与 DOM Range 坐标  │
│  Windows：Flutter（`55` D-43）       │
│  用户选择高亮 → 计算 CFI → 存服务端  │
│  SVG/iframe / Flutter 叠加层渲染高亮 │
└─────────────────────────────────────┘
```

---

## 九、CFI 生成（客户端职责；服务端只存储）

**CFI**（Canonical Fragment Identifier）是 EPUB 标准的位置标识，由阅读客户端（Web epub.js / Windows Flutter）自动生成：

```
epubcfi(/6/8[chap04ref]!/4/2/1:0)
```

服务端只在数据模型中支持 CssSelector 存储即可，具体 CFI 字符串由客户端在选择高亮时生成并上传。

---

## 十、Crash 安全

```rust
// src/epub/extract.rs (续)

pub fn safe_process_epub(path: &Path)
    -> Result<ProcessedEpub, AppError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        process_epub(path)
    }))
    .map_err(|_| AppError::Internal("EPUB 处理时发生内部错误（panic）".into()))?
}
```

---

## 十一、与现有文档的关系

| 文档 | 关系 |
|------|------|
| `03-技术架构.md` | 处理能力边界表 ↔ `EpubType::TextLayer / Corrupted`（提取由 `yunge` 执行） |
| `04-数据库设计.md` | 保存章节原文和资源定位；搜索索引 schema 待选定 backend 后确定 |
| `06-Rust项目结构.md` | 代码放入 `src/domain/epub.rs` + `src/epub/extract.rs` |
| `14-导入CLI工具.md` | CLI 是唯一提取/产包入口（D-27/D-32）；超大原文件走 S3 暂存，加密/重型 EPUB 同样由 CLI 负责 |
| `20-数据模型实现.md` | `Locator` fragments 支持 `"#chapter1"` 格式（EPUB 锚点） |
| `21-PDF处理实现.md` | 同模块（§九 含原 22 的 PDF 库选型） |
