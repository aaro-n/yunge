# EPUB 处理实现 — epub-rs + 章节切分 + CFI 生成

> **定位**：服务端 EPUB 处理仅做**章节提取 + 纯文本提取 + 分词**，不渲染、不生成 CFI 给阅读器。
> **目标架构**：服务端提取文字并保存原文；选定的 PG tokenizer/搜索扩展或第三方搜索引擎负责在线索引及原始查询处理，Rust 负责 adapter 与索引同步。可另生成有来源/版本元数据的规范化文本供 SQLite 离线同步；默认客户端对原文做简单 LIKE，不要求分词。当前正文搜索未实现。
> **内存预算**：≤ 30MB（比 PDF 文本提取更轻）
> **参考基准**：
> - [gotson/komga](https://github.com/gotson/komga) `komga/src/main/kotlin/org/gotson/komga/domain/model/Book.kt` — EPUB 章节切分 + 元数据提取（Kotlin）
> - [w3c/epub-specs](https://github.com/w3c/epub-specs) `epub34/authoring/` + `epub34/rs/` + `common/` — EPUB 3.4 创作规范 + 阅读系统规范 + 共享解析规则
> - [readium/architecture](https://github.com/readium/architecture) `streamer/parser/metadata.md` — EPUB 元数据解析的完整规则
> - [readium/swift-toolkit](https://github.com/readium/swift-toolkit) `Sources/Streamer/Parser/` — Parser 组合模式（`CompositePublicationParser` → `EpubParser`/`PdfParser`/`CbzParser`）
> - [edrlab/r2-streamer-js](https://github.com/edrlab/r2-streamer-js) `src/parser/` + `src/http/server.ts` — Publication Server 的 JS 参考实现（流式解包）
> - [janeczku/calibre-web](https://github.com/janeczku/calibre-web.git) `cps/editbooks.py` — MOBI→EPUB 转换
> - **[53-技术吸收与溯源指南.md](./53-技术吸收与溯源指南.md)** — Kavita CSS 强隔离与双层宽容模式在服务端的集成设计
> **更新日期**：2026-07-16

---

## 一、处理范围

### 服务端做

| 操作 | 使用 crate | 内存 |
|------|-----------|------|
| 检测 EPUB 结构 | `epub` | ~5MB |
| 提取封面 | `epub` + `image` | ~10MB |
| 提取目录 (TOC) | `epub` | ~2MB |
| 提取纯文本 | `scraper` + `quick-xml` | ~15MB |
| 分词 | `jieba-rs` | ~10MB |
| 存入 PG | `sqlx` | ~5MB |

### 服务端不做（交给前端）

| 操作 | 原因 |
|------|------|
| EPUB 渲染 | 前端 epub.js 处理 |
| 高亮坐标计算 | 前端 epub.js 计算 |
| CFI 生成 | 前端阅读时实时计算 |
| 字体处理 | 前端负责 |

### 未来扩展：SMIL / Media Overlays 解析（有声书支持）

> 参考: https://readium.org/architecture/navigator/  — Readium 架构详细描述了 EPUB3 Media Overlays（文本与音频同步高亮）
> 参考: https://github.com/w3c/sync-media-pub  — W3C 同步多媒体规范
> 参考: [53-技术吸收与溯源指南.md](./53-技术吸收与溯源指南.md) §4 优点1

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

# 分词
jieba-rs = "0.7"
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
    /// 提取的纯文本（去 HTML 标签后）
    pub plain_text: String,
    /// 分词结果（空格分隔）
    pub segmented_text: String,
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
use jieba_rs::Jieba;
use std::path::Path;
use std::io::Read;

pub fn process_epub(path: &Path, jieba: &Jieba) -> Result<ProcessedEpub, AppError> {
    // 1. 打开 EPUB
    let mut doc = EpubDoc::new(path)
        .map_err(|e| AppError::Internal(format!("EPUB 打开失败: {}", e)))?;

    // 2. 提取元数据
    let metadata = extract_metadata(&mut doc);

    // 3. 提取章节
    let chapters = extract_chapters(&mut doc, jieba)?;
    let total_chars: u32 = chapters.iter().map(|c| c.char_count).sum();

    if chapters.is_empty() {
        return Ok(ProcessedEpub {
            metadata,
            chapters: vec![],
            total_chars: 0,
            epub_type: EpubType::Corrupted { error: "EPUB 无章节内容".into() },
        });
    }

    Ok(ProcessedEpub {
        metadata,
        chapter_count: chapters.len() as u32,
        chapters,
        total_chars,
        epub_type: EpubType::TextLayer { chapter_count: chapters.len() as u32 },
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

### 4.4 章节提取 + 纯文本 + 分词

```rust
// src/epub/extract.rs (续)

fn extract_chapters(doc: &mut EpubDoc, jieba: &Jieba) 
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

        // 分词
        let segmented = jieba.cut(&plain_text, true).join(" ");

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
            plain_text,
            segmented_text: segmented,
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

参考 `readium/r2-shared-js`，`positions` 的生成算法如下：

1.  **连接内容**: 将 EPUB `readingOrder`（阅读顺序）中的所有 XHTML 文件，按顺序拼接成一个巨大的虚拟字符串。
2.  **分割定位点**: 以一个固定的**字符长度**（`positionLocator.bytesPerPosition`，Readium 默认为 `1024` 或 `2048` 字节）为步长，对这个虚拟字符串进行切片。**每个切片的起始点就是一个 position**。
3.  **记录元数据**: 对于每个 `position`，记录以下信息：
    *   `href`: 该 `position` 所在的 XHTML 文件的路径。
    *   `progression`: 该 `position` 在**当前 XHTML 文件内**的进度百分比（0.0 ~ 1.0）。
    *   `totalProgression`: 该 `position` 在**整本书**的进度百分比（0.0 ~ 1.0）。
    *   `title`: (可选) 该 `position` 所在的章节标题。

#### 4.9.2 Rust 实现要点

```rust
// src/epub/positions.rs

use crate::domain::webpub::WebPubPosition;
use crate::domain::epub::EpubChapter;

const BYTES_PER_POSITION: usize = 2048; // 每 2048 字节计为一个 position

pub fn calculate_positions(chapters: &[EpubChapter]) -> Vec<WebPubPosition> {
    let total_bytes: usize = chapters.iter().map(|c| c.plain_text.len()).sum();
    if total_bytes == 0 {
        return vec![];
    }

    let mut positions = Vec::new();
    let mut accumulated_bytes: usize = 0;
    let mut position_index = 1;

    for chapter in chapters {
        let chapter_bytes = chapter.plain_text.len();
        if chapter_bytes == 0 {
            continue;
        }

        // 计算本章内需要插入多少个 position
        let start_pos_in_chapter = (accumulated_bytes as f64 / BYTES_PER_POSITION as f64).ceil() as usize;
        let end_pos_in_chapter = ((accumulated_bytes + chapter_bytes) as f64 / BYTES_PER_POSITION as f64).floor() as usize;

        for i in start_pos_in_chapter..=end_pos_in_chapter {
            // 这个 position 在整本书中的字节偏移
            let byte_offset_global = i * BYTES_PER_POSITION;

            // 字节偏移相对于本章开头的偏移
            let byte_offset_in_chapter = byte_offset_global.saturating_sub(accumulated_bytes);
            if byte_offset_in_chapter >= chapter_bytes && byte_offset_in_chapter > 0 {
                continue; // 已超出本章范围
            }
            
            // 避免重复添加 position
            if positions.last().map_or(false, |p| p.href == chapter.href && p.progression.map_or(false, |pr| pr > (byte_offset_in_chapter as f64 / chapter_bytes as f64))) {
                continue;
            }

            positions.push(WebPubPosition {
                position: position_index,
                href: chapter.href.clone(),
                progression: Some(byte_offset_in_chapter as f64 / chapter_bytes as f64),
                total_progression: Some(byte_offset_global as f64 / total_bytes as f64),
                title: chapter.title.clone(),
            });
            position_index += 1;
        }

        accumulated_bytes += chapter_bytes;
    }

    // 确保至少有一个 position 指向开头
    if positions.is_empty() {
        if let Some(first_chapter) = chapters.first() {
            positions.push(WebPubPosition {
                position: 1,
                href: first_chapter.href.clone(),
                progression: Some(0.0),
                total_progression: Some(0.0),
                title: first_chapter.title.clone(),
            });
        }
    }

    positions
}
```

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

```rust
// src/service/document_service.rs (续)

pub async fn process_epub_upload(
    &self, user_id: i32, file: &Path, title: Option<String>,
) -> Result<i32, AppError> {
    // 1. 计算 hash
    let sha256 = sha256_of_file(file)?;
    let koreader_hash = partial_md5_of_file(file, 1024)?;

    // 2. 提取内容
    let processed = epub::extract::process_epub(file, &self.jieba)?;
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
| `jieba.cut()` | ~10MB | 词典加载 |
| **总计** | **~30MB** | 优于 PDF（~60MB） |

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
        let jieba = Jieba::new();
        let result = process_epub(Path::new(path), &jieba);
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

## 八、前端 EPUB 方案

服务端只负责文字提取，前端用 **epub.js** 处理：

```
┌─────────────────────────────────────┐
│         服务端（Rust）               │
│                                     │
│  EPUB 上传 → epub-rs 解析          │
│           → scraper 去 HTML 标签    │
│           → jieba-rs 分词           │
│           → 存入 PG document_content│
└─────────────────────────────────────┘

┌─────────────────────────────────────┐
│         前端（浏览器）               │
│                                     │
│  epub.js 渲染 EPUB                  │
│  epub.js 提取 DOM Range 坐标        │
│  用户选择高亮 → 计算 CFI → 存服务端  │
│  SVG/iframe 叠加层渲染高亮           │
└─────────────────────────────────────┘
```

---

## 九、CFI 生成（前端职责，服务端不实现）

**CFI**（Canonical Fragment Identifier）是 EPUB 标准的位置标识，epub.js 自动生成：

```
epubcfi(/6/8[chap04ref]!/4/2/1:0)
```

服务端只在数据模型中支持 CssSelector 即可，具体 CFI 字符串由前端在选择高亮时生成并上传。

---

## 十、Crash 安全

```rust
// src/epub/extract.rs (续)

pub fn safe_process_epub(path: &Path, jieba: &Jieba) 
    -> Result<ProcessedEpub, AppError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        process_epub(path, jieba)
    }))
    .map_err(|_| AppError::Internal("EPUB 处理时发生内部错误（panic）".into()))?
}
```

---

## 十一、与现有文档的关系

| 文档 | 关系 |
|------|------|
| `03-技术架构.md` | 服务端处理能力边界表 ↔ `EpubType::TextLayer / Corrupted` |
| `04-数据库设计.md` | `document_content` 表支持 EPUB 章节（chapter_num 字段复用 page_num） |
| `06-Rust项目结构.md` | 代码放入 `src/domain/epub.rs` + `src/epub/extract.rs` |
| `14-导入CLI工具.md` | CLI 处理 >100MB / 加密 / 重型 EPUB |
| `20-数据模型实现.md` | `Locator` fragments 支持 `"#chapter1"` 格式（EPUB 锚点） |
| `22-PDF库选型.md` | 兄弟文档：PDF 处理 |
