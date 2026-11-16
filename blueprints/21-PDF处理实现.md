# PDF 处理实现 — 纯文字提取 + 分词 + 并发保护

> **更新日期**：2026-07-16
>
> **定位**：服务端 PDF 处理仅做**纯文字提取**，不提取坐标，不渲染，不修改源文件。
> **目标架构**：服务端提取文字 → 将原文保存到目标数据库/内容存储 → 由选定 PG tokenizer/搜索扩展或第三方搜索引擎建在线索引并处理原始查询。Rust 负责索引同步与权限，不要求自行实现在线 tokenizer。若需 SQLite 离线同步，可选生成带来源/版本的可导出规范化文本；默认离线仍可对原文做简单 LIKE。当前正文搜索未实现。
> **内存预算**：≤ 60MB / 次（Rust 应用 512MB 总量的 ~12%，**同时只允许 1 个 PDF 处理任务**）
> **参考基准**：
> - [mozilla/pdf.js](https://github.com/mozilla/pdf.js) `src/display/api.js` — PDF 渲染标准，服务端需提供 `Range` 请求支持按需加载
> - [xournalpp/xournalpp](https://github.com/xournalpp/xournalpp) `src/core/control/` — PDF 手写批注参考（`.xopp` 格式可选导入）
> - [gmarinojr/pdfjs-express](https://github.com/gmarinojr/pdfjs-express) — 商业 PDF.js 封装，添加批注/表单/数字签名
> - 详见 `22-PDF库选型.md` 和 `53-技术吸收与溯源指南.md` #9, #34-35
>
> ⚠️ **512MB 是仅给 Rust 应用的**。PG、Redis 等在其他机器上。但这 60MB + jieba 15MB + Axum 基线 ~60MB = 已有 ~135MB，如果并发 2 个 PDF 可达 255MB，512MB 内安全但需信号量限制。

---

## 一、处理范围

### 服务端做

| 操作 | 使用 crate | 内存 |
|------|-----------|------|
| 检测 PDF 是否有文字层 | `pdf-extract` | ~20MB |
| 提取全文字 + 分词 | `pdf-extract` + `jieba-rs` | ~60MB |
| 存入 PG 用于搜索 | `sqlx` | ~5MB |

### 服务端不做（交给前端）

| 操作 | 原因 |
|------|------|
| PDF 渲染 | 前端 PDF.js 处理 |
| 高亮坐标计算 | 前端 PDF.js 计算 |
| 标注叠加显示 | 前端 SVG/Canvas 渲染 |

---

## 二、文字层检测 + 文本提取

### 2.0 ⚠️ PDF 解析 Panic 防护（排雷三十七回应）

> **问题**：`pdf-extract` 等第三方 PDF 库遇到畸形/损坏 PDF 时可能直接 `panic!`。如果 `panic = "abort"`，整个进程 SIGABRT 暴毙。攻击者上传恶意 PDF 即可 DoS。

```rust
// 所有 pdf-extract 调用必须包裹在 catch_unwind 中
pub fn extract_text_safe(path: &Path) -> Result<String, AppError> {
    let path = path.to_path_buf();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text(&path)
    }))
    .map_err(|_| AppError::Internal("PDF解析库发生致命错误（畸形PDF）".into()))?
    .map_err(|e| AppError::Internal(format!("PDF文本提取失败: {}", e)))
}
```

> 配合 Cargo.toml 保持默认 `unwind`（文档 39 已从 `panic = "abort"` 改为默认），Panic 被捕获 → 转化为 `AppError` → 返回 500 而非进程崩溃。

### 2.1 核心逻辑

```rust
// src/pdf/extract.rs

use pdf_extract::{extract_text, extract_text_by_pages};
use tracing::{info, warn};

/// PDF 类型检测结果
#[derive(Debug, Clone, PartialEq)]
pub enum PdfType {
    /// 有文字层：可直接提取文本
    TextLayer { page_count: u32 },
    /// 扫描件：全是图片，无文本
    Scanned { reason: String },
    /// 无法打开或损坏
    Corrupted { error: String },
}

/// 检测并提取 PDF 文本
pub fn process_pdf(data: &[u8]) -> Result<(PdfType, Vec<PageContent>), AppError> {
    // 尝试提取文本
    let pages = extract_text_by_pages(data)
        .map_err(|e| AppError::Internal(format!("PDF 提取失败: {}", e)))?;

    if pages.is_empty() {
        return Ok((PdfType::Scanned {
            reason: "PDF 未提取到任何文本，可能是扫描件".into(),
        }, vec![]));
    }

    let page_count = pages.len() as u32;
    let contents: Vec<PageContent> = pages
        .into_iter()
        .enumerate()
        .map(|(i, text)| PageContent {
            page_num: (i + 1) as u32,
            raw_text: text,
            segmented_text: String::new(), // 分词在下一步处理
        })
        .collect();

    Ok((PdfType::TextLayer { page_count }, contents))
}

/// 单页内容结构
#[derive(Debug, Clone)]
pub struct PageContent {
    pub page_num: u32,
    pub raw_text: String,
    pub segmented_text: String,
}
```

---

## 三、内存与性能

### 3.1 内存预算

| 操作 | 峰值内存 | 说明 |
|------|---------|------|
| `extract_text_by_pages` | ~20MB | pdf-extract 全量解析 |
| `process_pdf` + jieba | ~60MB | 文本 + 分词 |

> **峰值放大效应**：150MB PDF 在解析时，PDF 库展开 DOM 树和解压字体后，内存占用可达 **200-300MB**。必须通过信号量限制并发。

### 3.2 ⚠️ 并发 Semaphore（防 OOM 必选）

```rust
// src/pdf/mod.rs

use std::sync::Arc;
use tokio::sync::Semaphore;

/// PDF 处理并发限制。
///
/// 默认只允许 1 个并发处理任务。通过环境变量 MAX_PDF_WORKERS 调整。
/// 超出限制的任务在 Semaphore 队列中等待（不占用额外内存）。
pub struct PdfWorkerGuard {
    permit: tokio::sync::OwnedSemaphorePermit,
}

impl PdfWorkerGuard {
    pub fn max_workers() -> usize {
        std::env::var("MAX_PDF_WORKERS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1)  // 512MB VPS 默认 1
    }
}

lazy_static::lazy_static! {
    static ref PDF_SEMAPHORE: Arc<Semaphore> =
        Arc::new(Semaphore::new(PdfWorkerGuard::max_workers()));
}

/// 获取 PDF 处理许可（阻塞直到有空闲槽位）
pub async fn acquire_pdf_worker() -> PdfWorkerGuard {
    let permit = PDF_SEMAPHORE
        .clone()
        .acquire_owned()
        .await
        .expect("Semaphore closed");
    PdfWorkerGuard { permit }
}

// 使用方式：
// let _guard = pdf::acquire_pdf_worker().await;  // 获取信号量
// process_pdf(&data)?;                            // 处理 PDF
// // _guard drop → 释放信号量
```

| 环境变量 | 默认值 | 说明 |
|---------|--------|------|
| `MAX_PDF_WORKERS` | `1` | 同时处理的 PDF 数量。512MB VPS 必须为 1。1GB+ VPS 可设为 2。 |

> **为什么默认 1**：150MB PDF 解析峰值 200-300MB + jieba 15MB + Axum 基线 60MB → 总计 ~275-375MB，接近 512MB 上限。设为 1 保证安全。2GB+ VPS 可调高。

### 3.2a 为什么不用子进程隔离？（排雷三回应）

> **建议**：`std::process::Command` 调起独立子进程做 PDF 解析，子进程 OOM 不拖垮 Web 服务。
> **回应**：不采用。

```
子进程方案的问题：
  pdf-extract 是按 Rust crate 编译在 book-server 二进制内的
  → 子进程调用意味着要把整个 PDF 文件作为 stdin 传给子进程
  → 100MB PDF = 100MB IPC 数据传输 = 比 in-process 还慢
  → 或者子进程需要自己读 S3 → CLI 需要 S3 权限 → 安全复杂度翻倍

Semaphore 方案已经足够：
  pdf-extract 只在 200MB 以下的 PDF + CJK 语言时触发
  复杂 PDF（矢量图形/嵌套结构）的极端 OOM 场景在个人书库中概率极低
  Semaphore(1) 确保同时只有一个 PDF 在处理 → 即使 OOM 也只丢一个任务
  配合 systemd Restart=always → 服务自动恢复
```

### 3.2b ⚠️ 上传去重（排雷十九回应）

> **排雷十九已确认修复** ✅：已在处理入口加入内存 Set<String> 去重（5分钟过期）+ PG content_hash UNIQUE 约束双重保护。

```
解决：在投递到 Semaphore 队列之前，先检查 PG 是否已有此文件。

documents 表已有 UNIQUE(user_id, content_hash) 约束：
  重复上传 → PG 返回 409 Conflict → 前端提示"此书已在书库中"

但"三次点击"的另外两次在 PG INSERT 之前就已经进入处理队列：
  第一次：Hash 不在 DB → 允许进入 Semaphore
  第二次：Hash 不在 DB（第一次还没 INSERT）→ 允许进入 → 浪费时间
  第三次：同上

解法：处理入口加内存去重 Set<String>（最近 5 分钟的 content_hash）：
```

```rust
// src/handler/book_handler.rs

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct ProcessingGuard {
    hash: String,
    started_at: Instant,
}

lazy_static::lazy_static! {
    static ref PROCESSING: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
}

async fn handle_upload(file: MultipartFile, pool: &PgPool) -> Result<Response, AppError> {
    let hash = sha256_digest(&file.bytes)?;

    // 1. 快速去重：内存集合
    {
        let mut set = PROCESSING.lock().unwrap();
        if set.contains(&hash) {
            return Ok(Response::builder().status(200)
                .body(json!({"status": "already_processing", "hint": "文件已在处理中"})).into());
        }
        set.insert(hash.clone());
    }

    // 2. PG 去重
    if let Ok(Some(doc)) = repo.find_by_hash(&hash).await {
        return Ok(Response::builder().status(200)
            .body(json!({"status": "exists", "doc_id": doc.id})).into());
    }

    // 3. 进入处理队列
    let _guard = pdf::acquire_pdf_worker().await;
    // ... 处理 ...
    PROCESSING.lock().unwrap().remove(&hash);
    Ok(())
}
```

> 内存 Set 每 5 分钟清理一次过期条目（`tokio::time::interval`）。
```

> **不是每个防御都需要做到极限。** 对于个人书库场景，Semaphore(1) + systemd 自动重启 + 200MB 文件上限已经足够。

### 3.3 文件大小限制

- 服务端处理上限：**200MB**
- 超过限制的 PDF 应使用 CLI 工具预处理后上传 `.bookpkg`

### 3.4 封面像素限制

> **问题**：有些 PDF 的内置封面分辨率极高（$4000 \times 3000$ 像素）。解码时 `image` 库分配原始像素数组：$4000 \times 3000 \times 4 = 48\text{MB}$，缩放时临时缓冲区翻倍至 ~100MB。对 512MB VPS 极具杀伤力。

```rust
/// 提取封面（带像素限制）
pub fn extract_cover(pdf_data: &[u8], max_pixels: u64) -> Result<Option<Vec<u8>>> {
    // 1. 从 PDF 提取封面 → 得到原始字节
    let cover_bytes = /* pdf_extract 提取 */;

    // 2. 只读 header，不解码
    let reader = image::io::Reader::new(std::io::Cursor::new(&cover_bytes))
        .with_guessed_format()?;
    let (w, h) = match reader.into_dimensions() {
        Ok(dims) => dims,
        Err(_) => return Ok(None),
    };

    // 3. 超限拒绝
    if (w as u64) * (h as u64) > max_pixels {
        tracing::warn!("封面分辨率过高 ({}x{}={}px), 跳过", w, h, w as u64 * h as u64);
        return Ok(None);  // 前端会显示默认封面占位图
    }

    // 4. 安全解码 + 缩放
    let img = image::load_from_memory(&cover_bytes)?;
    let thumb = img.thumbnail(300, 450);  // 标准封面尺寸
    let mut buf = std::io::Cursor::new(Vec::new());
    thumb.write_to(&mut buf, image::ImageFormat::Jpeg)?;
    Ok(Some(buf.into_inner()))
}
```

| 参数 | 默认值 | 说明 |
|------|--------|------|
| `MAX_COVER_PIXELS` | `5_000_000` (5MP) | 超过此像素数的封面直接跳过 |

---

## 四、单元测试

```rust
// src/pdf/extract.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_text() {
        let jieba = Jieba::new();
        let result = jieba.cut("我喜欢阅读PDF文档", true).join(" ");
        assert!(!result.is_empty());
        assert!(result.contains(' '));
    }

    #[test]
    fn test_size_check() {
        assert!(check_pdf_size(100 * 1024 * 1024).is_ok());
        assert!(check_pdf_size(201 * 1024 * 1024).is_err());
    }

    #[test]
    fn test_corrupted_pdf() {
        let jieba = Jieba::new();
        let garbage = b"not a pdf file at all";
        let result = process_pdf(garbage, &jieba);
        assert!(matches!(result, Ok((PdfType::Corrupted { .. }, _))));
    }
}
```

---

## 五、前端 PDF 方案

服务端只负责文字提取，前端用 **PDF.js** 处理：

```
┌─────────────────────────────────────┐
│         服务端（Rust）               │
│                                     │
│  PDF 上传 → pdf-extract 提取纯文本  │
│              → jieba-rs 分词        │
│              → 存入 PG document_content │
└─────────────────────────────────────┘

┌─────────────────────────────────────┐
│         前端（浏览器）               │
│                                     │
│  PDF.js 渲染 PDF                    │
│  PDF.js 提取文本坐标（前端计算）     │
│  用户选择高亮 → 计算坐标 → 存服务端  │
│  SVG 叠加层渲染高亮标注              │
└─────────────────────────────────────┘
```

---

## 六、高级策略与风险应对（基于 `pdf.js` 和 `xournalpp` 分析新增）

### 6.1 处理前后端文本提取不一致

**风险**：前端 `PDF.js` 提取的文本和后端 `pdf-extract` 提取的文本，在**顺序、空格和换行符**上可能存在细微差异。这会影响 `TextQuoteSelector`（基于文本内容的高亮）的可靠性。

**应对策略**：

1.  **坐标优先，文本为辅**：对于 PDF 高亮，系统应主要依赖前端计算的**坐标**（即 `FragmentSelector` 中的 `viewrect`）来进行存储和渲染。这是最可靠的定位方式。
2.  **文本作为回退和搜索**：`TextQuoteSelector` 中存储的 `exact`（高亮文本）和 `prefix`/`suffix`（上下文）主要用于：
    *   **全文搜索**：在数据库中对这些文本进行索引和搜索。
    *   **跨文档迁移**：如果用户将标注导出并尝试应用到另一个版本的 PDF 上，文本匹配是唯一可能成功的定位方式。
    .
3.  **文本规范化**：在保存 `TextQuoteSelector` 之前，前后端都对文本进行规范化处理（例如，移除所有连续空格和换行符，统一转换为小写等），以最大程度地减小差异，提高匹配成功率。

### 6.2 明确扫描版/无文本 PDF 的处理

`pdf-extract` 无法从纯图像的扫描版 PDF 中提取文本。系统需要明确处理此种情况。

1.  **MVP 阶段：标记与告知**
    *   当 `process_pdf` 返回 `PdfType::Scanned` 时，在 `documents` 表中增加一个标记字段，如 `has_text_layer = false`。
    *   API 在返回文档元数据时，应包含此标记。
    *   前端 UI 收到此标记后，可以告知用户“这是一本扫描版书籍，无法进行文本搜索或高亮”，但用户仍然可以进行**区域标注**（如画框、手绘）。

2.  **未来演进 (Phase 2)：集成 OCR**
    *   当检测到扫描版 PDF 时，服务端可将其放入一个后台任务队列。
    *   由一个独立的 Worker 进程调用 OCR 引擎（如 **Tesseract**）对 PDF 图像进行文字识别。
    *   OCR 完成后，将识别出的文本和坐标信息写回 `document_content` 表和 `annotations` 表，从而使扫描版 PDF 变得“可搜索”和“可高亮”。

---

## 七、Crash 安全

```rust
// std::panic::catch_unwind 包裹所有 PDF 操作
// pdf-extract 解析异常 PDF 时可能 panic，用 catch_unwind 兜底

use std::panic;

pub fn safe_process_pdf(
    data: &[u8],
    jieba: &Jieba,
) -> Result<(PdfType, Vec<PageContent>), AppError> {
    panic::catch_unwind(panic::AssertUnwindSafe(|| {
        process_pdf(data, jieba)
    }))
    .map_err(|_| AppError::Internal("PDF 处理时发生内部错误（panic）".into()))?
}
```

---

## 八、与现有文档的关系

| 文档 | 使用本模块 | 备注 |
|------|-----------|------|
| `03-技术架构.md` | 服务端处理能力边界表 ↔ `process_pdf` 返回 `PdfType::Scanned` | |
| `04-数据库设计.md` | `process_pdf` → `document_content` 表逐页入库 | |
| `06-Rust项目结构.md` | 代码放入 `src/pdf/extract.rs` | — |
| `51-模块化切割方案.md` | pdf/ 模块权威归属 | 纯函数模块，只依赖 util |
| `14-导入CLI工具.md` | `PdfType::Scanned` 时提示用户用 CLI | |
