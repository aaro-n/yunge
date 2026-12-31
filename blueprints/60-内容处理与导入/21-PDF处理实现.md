# PDF 处理实现 — 原文提取 + 并发保护（P1 提取设计；P0 只上传原始 PDF）

> 🔴 **2026-12-29 口径修正（`55` D-27/D-32/D-44/D-50）**：
> - **P0（春节）只上传原始 PDF**：`yunge upload` / Windows 客户端把原文件投递到 `inbox/`，服务端 `CopyObject` + SHA-256 + 写 PG 元数据；**不解析 PDF、不提取文本、不生成内容包**。服务端接受原始 PDF 上传，不再以“未处理文件禁止”阻断 P0。
> - **P1 才做提取**：PDF/EPUB 提取与归一化在客户端 CLI（`yunge pack`）完成，服务端只校验内容包并导入，不在应用节点解析原文件。内容包格式以 `72` 为准。
> - **本文正文是 P1 客户端提取设计**：提取库选型（§九）、并发=1、panic 隔离、内存预算等细节适用 CLI 提取进程；P0 服务端侧只做原文件存储与元数据。
>
> **更新日期**：2026-12-29（按 `55` D-27/D-43/D-50 分层）
>
> **定位**：本文 = **P1 客户端 CLI（`yunge pack`）的 PDF 提取处理**：纯文字提取 + 页级定位，不提取坐标，不渲染，不修改源文件。服务端不解析原 PDF，只校验内容包并导入（P1）。
> **搜索决策（`55` D-37/D-62/D-63 / `60` v7.5）**：提取文本写入 PG `document_chunks.content_nfc`。实例级三模式 `native`（默认）/ `pgroonga_full`（用户自装 PGroonga 可选）/ `external`（第三方首选候选 SeekStorm，按 D-63 暂缓启用；Tantivy/Groonga 历史/备选）。PG 保持 metadata、ACL 与活动版本权威；正文搜索与内容包均不进入春节 P0。
> **内存预算（P1 CLI 提取）**：≤ 60MB / 次（提取进程并发=1；服务端不运行提取）。
> **参考基准**：
> - [mozilla/pdf.js](https://github.com/mozilla/pdf.js) `src/display/api.js` — PDF 渲染标准，客户端需 `Range` 请求按需加载
> - [xournalpp/xournalpp](https://github.com/xournalpp/xournalpp) `src/core/control/` — PDF 手写批注参考（`.xopp` 格式可选导入）
> - [gmarinojr/pdfjs-express](https://github.com/gmarinojr/pdfjs-express) — 商业 PDF.js 封装，添加批注/表单/数字签名
> - 库选型对比见本文 §九；参考实现见 `53-技术吸收与溯源指南.md` #9, #34-35
>
> **资源提醒**：PDF 解析会产生明显峰值内存，**提取并发上限 1**（CLI 侧）。注意区分三个上限：应用节点处理上限（**50 MiB**，`55` D-23）、P1 内容包上限（**64 MiB**，`55` D-32）、原文件上传/客户端节点上限（不得把二者混成同一个阈值）。P0 原文件上传不经过 PDF 解析，不受提取 50 MiB 限制。

---

## 一、处理范围（P0 原文件上传；P1 提取在 CLI，服务端只导入）

### P0（春节）：服务端与 CLI 都不解析

| 角色 | 操作 |
|------|------|
| `yunge upload` / Windows 客户端 | 上传原始 PDF 到 `inbox/{drop_id}/original.pdf` |
| 服务端 | `CopyObject` + 流式 SHA-256 → `raw/documents/{sha256}/original.pdf`；写 `documents` 元数据；不解析 PDF |

### P1：CLI 做（`yunge pack`，用户本机执行）

| 操作 | 使用 crate | 内存 |
|------|-----------|------|
| 检测 PDF 是否有文字层 | `pdf-extract` | ~20MB |
| 提取全文字 | `pdf-extract` | 以真实文件压测 |
| 归一化 + chunk + 语言检测，生成内容包（D-33） | CLI 自身模块 | 待压测 |
| 上传内容包 → S3 暂存/校验 → PG 投影 | 上传协议（`07`/`72`） | — |

### P1 服务端做（只校验与导入内容包）

| 操作 | 说明 |
|------|------|
| 校验内容包 publication/checksum/chunk 不变量 | `55` D-33 / `72` v0.4 |
| 物化 PG `document_chunks` 投影、绑定 package ref、切换 `active_content_version` | `55` D-33 |
| 未处理原文件 | **P0 允许作为原始 PDF 上传并存储；P1 若需搜索则另由 CLI 生成内容包**，服务端仍不解析原文件 |

### 服务端不做（`55` D-27 硬约束：不得绕过 package contract 解析原文件）

| 操作 | 原因 |
|------|------|
| PDF 解析 / 文本提取 | 服务端永远不解析；P1 下放 CLI |
| PDF 渲染 | 客户端处理：Web 用 PDF.js；Windows 用 pdfrx + PDFium（`55` D-43） |
| 高亮坐标计算 | 客户端计算 |
| 标注叠加显示 | 客户端 SVG/Flutter 渲染 |

---

## 二、文字层检测 + 文本提取

### 2.0 ⚠️ PDF 解析 Panic 防护（排雷三十七回应）

> **问题**：`pdf-extract` 等第三方 PDF 库遇到畸形/损坏 PDF 时可能直接 `panic!`。如果 `panic = "abort"`，整个进程 SIGABRT 暴毙——现在这里是 `yunge` 本地提取进程崩溃。服务端不再运行提取，其导入侧由内容包校验承担防线（解压防路径穿越/压缩炸弹，`55` D-27）。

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
    // 尝试提取文本；本步骤不做搜索分词或索引生成。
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
        })
        .collect();

    Ok((PdfType::TextLayer { page_count }, contents))
}

/// 单页内容结构
#[derive(Debug, Clone)]
pub struct PageContent {
    pub page_num: u32,
    pub raw_text: String,
}
```

---

## 三、内存与性能

> **2026-12-29 口径**：提取已下放 `yunge`（D-27）。本节的内存预算、并发=1、panic 隔离与封面像素上限适用于 CLI 进程；服务端导入侧只做 ≤64 MiB 内容包校验与 PG 物化，并发受 PG 池 5 与内存硬预算（`55` §9）约束。3.2b 的「服务端上传去重」是历史实现草图，去重始终以 PG hash 唯一键为准，不依赖应用内存 set。

### 3.1 内存预算

| 操作 | 峰值内存 | 说明 |
|------|---------|------|
| `extract_text_by_pages` | 待基准测试 | pdf-extract 全量解析 |
| `process_pdf` | 待基准测试 | 峰值取决于文件大小、字体与文档结构 |

> **峰值放大效应（历史估算，待验证）**：较大的 PDF 解析时可能因字体解压和内部结构显著增大内存；具体峰值需用目标文件压测。应通过信号量限制并发。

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
            .unwrap_or(1)  // 保守默认 1；按实际整机/容器预算和压测结果调整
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
| `MAX_PDF_WORKERS` | `1` | 同时处理的 PDF 数量。默认 1 为保守值；结合整机/容器资源和压测结果调整，不能仅按 VPS 标称内存定值。 |

> **为什么默认 1**：PDF 解析峰值会随文件和文档结构显著变化；默认单任务是保守起点。上线前须结合 Axum 和实际部署拓扑压测，整机预算还应计入同机数据库、缓存及搜索进程。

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
  pdf-extract 只在 50 MiB 以下的 PDF + CJK 语言时触发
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

> **不是每个防御都需要做到极限。** 对于个人书库场景，Semaphore(1) + systemd 自动重启 + 50 MiB 文件上限已经足够。

### 3.3 文件大小限制

- 原文件上传上限：按客户端节点/部署预算定义，**不得与 P1 提取用应用节点 50 MiB 上限混用**（`55` D-23）。
- P1 CLI 提取/打包的应用节点处理上限：**50 MiB**（`55` D-23 N-1）；仅适用于 P1 内容包导入链路。
- **搜索导入内容包上限：64 MiB**（`55` D-32 / `71` S-15），超大原文件走 S3 暂存，不经过应用节点中转。
- P0 原始 PDF 上传不经过解析（`55` D-50）；P1 需正文搜索时再由 `yunge pack` 生成内容包。

### 3.4 封面像素限制

> **资源风险**：有些 PDF 的内置封面分辨率极高（$4000 \times 3000$ 像素）。解码时 `image` 库分配原始像素数组：$4000 \times 3000 \times 4 = 48\text{MB}$，缩放时临时缓冲区可能翻倍至约 100MB。应按目标整机/容器预算评估并设置像素上限。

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
    fn test_size_check() {
        assert!(check_pdf_size(100 * 1024 * 1024).is_ok());
        assert!(check_pdf_size(201 * 1024 * 1024).is_err());
    }

    #[test]
    fn test_corrupted_pdf() {
        let garbage = b"not a pdf file at all";
        let result = process_pdf(garbage);
        assert!(matches!(result, Ok((PdfType::Corrupted { .. }, _))));
    }
}
```

---

## 五、提取与阅读职责划分（按 `55` D-27/D-43 改写）

文本提取与阅读分属不同端，都不在服务端：

```
┌─────────────────────────────────────┐
│   yunge pack（P1；用户本机）     │
│                                     │
│  PDF → pdf-extract 提取纯文本        │
│      → 归一化 + chunk（D-33）        │
│      → 生成内容包 → 上传 S3 暂存     │
└─────────────────────────────────────┘

┌─────────────────────────────────────┐
│       服务端（Rust，P1 导入）        │
│  校验内容包 publication/checksum/chunk│
│  → 物化 PG document_chunks 投影      │
│  → 绑定 package ref / active version │
└─────────────────────────────────────┘

┌─────────────────────────────────────┐
│       客户端（Web / Windows）        │
│  Web：PDF.js 渲染与文本选择（P1）     │
│  Windows：pdfrx + PDFium（`55` D-43）│
│  用户选择高亮 → 计算坐标 → 存服务端  │
│  SVG / Flutter 叠加层渲染高亮        │
└─────────────────────────────────────┘
```

---

## 六、高级策略与风险应对（基于 `pdf.js` 和 `xournalpp` 分析新增）

### 6.1 CLI 提取与客户端选择文本不一致

**风险**：客户端（Web PDF.js / Windows pdfrx）选择文本与 `yunge` 里 `pdf-extract` 提取的文本，在**顺序、空格和换行符**上可能存在细微差异。这会影响 `TextQuoteSelector`（基于文本内容的高亮）的可靠性。

**应对策略**：

1.  **坐标优先，文本为辅**：对于 PDF 高亮，系统应主要依赖前端计算的**坐标**（即 `FragmentSelector` 中的 `viewrect`）来进行存储和渲染。这是最可靠的定位方式。
2.  **文本作为回退和搜索**：`TextQuoteSelector` 中存储的 `exact`（高亮文本）和 `prefix`/`suffix`（上下文）主要用于：
    *   **全文搜索**：按 `55` D-37/D-62/D-63 / `60` v7.5 三模式——`native` 默认、`pgroonga_full` 可选、`external` 第三方首选 SeekStorm（按 D-63 暂缓启用；Tantivy/Groonga 历史/备选）；任何模式下 PG 都复核 ACL、版本与 `content_nfc`。正文搜索实现随 `60` 契约推进。
    *   **跨文档迁移**：如果用户将标注导出并尝试应用到另一个版本的 PDF 上，文本匹配是唯一可能成功的定位方式。
    .
3.  **文本规范化**：搜索 normalizer 以 `60` §5 为唯一规范。标注定位文本与搜索索引文本是不同契约，不得自行删除换行、改大小写后覆盖 `content_nfc` 或 W3C selector 原文。

### 6.2 明确扫描版/无文本 PDF 的处理

`pdf-extract` 无法从纯图像的扫描版 PDF 中提取文本。系统需要明确处理此种情况。

1.  **MVP 阶段：标记与告知**
    *   当 `process_pdf` 返回 `PdfType::Scanned` 时，在 `documents` 表中增加一个标记字段，如 `has_text_layer = false`。
    *   API 在返回文档元数据时，应包含此标记。
    *   前端 UI 收到此标记后，可以告知用户“这是一本扫描版书籍，无法进行文本搜索或高亮”，但用户仍然可以进行**区域标注**（如画框、手绘）。

2.  **未来演进 (Phase 2)：OCR 预处理（不在服务端）**
    *   扫描版 PDF 由**用户自行用 OCR 工具处理**（或 CLI 后续提供 OCR 前置步骤），产成含文字层的 PDF 或直接产出 OCR 文本。
    *   OCR 文本经 `yunge` 提取/归一化/chunk 后随内容包上传；服务端不运行 OCR（`55` D-27：服务端不解析原文件，OCR 负担在原文件侧）。

---

## 七、Crash 安全

```rust
// std::panic::catch_unwind 包裹所有 PDF 操作
// pdf-extract 解析异常 PDF 时可能 panic，用 catch_unwind 兜底

use std::panic;

pub fn safe_process_pdf(
    data: &[u8],
) -> Result<(PdfType, Vec<PageContent>), AppError> {
    panic::catch_unwind(panic::AssertUnwindSafe(|| {
        process_pdf(data)
    }))
    .map_err(|_| AppError::Internal("PDF 处理时发生内部错误（panic）".into()))?
}
```

---

## 八、与现有文档的关系

| 文档 | 使用本模块 | 备注 |
|------|-----------|------|
| `03-技术架构.md` | 处理能力边界表 ↔ `process_pdf` 返回 `PdfType::Scanned`（`process_pdf` 现由 `yunge` 执行） | |
| `04-数据库设计.md` | `process_pdf` → 保存原文和页定位；搜索索引 schema 待后端选型 | |
| `06-Rust项目结构.md` | 代码放入 `src/pdf/extract.rs` | — |
| `51-模块化切割方案.md` | pdf/ 模块权威归属 | 纯函数模块，只依赖 util |
| `14-导入CLI工具.md` | `PdfType::Scanned` 时提示用户用 CLI | |

---

## 九、PDF 库选型对比（并入原 22-PDF库选型.md）

> **CLI 只需要**：从 PDF 提取原文并保留页级定位，按 D-33 生成内容包（`content.txt` + `chunks.jsonl`）；服务端只导入内容包。
> **不需要**：坐标提取、渲染、写回 PDF；这些由客户端负责（Web PDF.js / Windows pdfrx，`55` D-43）。

| 库 | 版本 | 纯文本提取 | 坐标提取 | 纯 Rust | 许可证 | 结论 |
| :-- | :-- | :-- | :-- | :--: | :-- | :-- |
| **pdf-extract** | 0.12 | ✅ 优秀 | ❌ 无 | ✅ | Apache-2.0 | **采用** |
| **pdf-oxide** | 0.3 | ✅ | ✅ 完整 | ✅ | MIT/Apache | 需要坐标时可替换评估 |
| **lopdf** | 0.44 | ⚠️ 手动解析 | ⚠️ 手动 | ✅ | MIT | 仅底层工具 |
| **mupdf-sys** | 绑定 | ✅ | ✅ | ❌ C 绑定 | AGPL | 不采用 |

**为什么选 `pdf-extract`**：API 简单（`extract_text` / `extract_text_by_pages`）、与 lopdf 同源、无需处理坐标，符合 CLI 纯文字提取、服务端只导入的边界。

```toml
[dependencies]
pdf-extract = "0.12"   # 纯文字提取；分词/搜索由部署所选后端承担
```

**为什么不选 `mupdf-sys`**：AGPL 许可证不适合当前项目；C 绑定需要 C 工具链，增加部署复杂度与二进制体积，不符合“纯 Rust”目标。

**参考基准**：
- [mozilla/pdf.js](https://github.com/mozilla/pdf.js) `src/display/api.js` — 前端渲染标准，服务端需支持 `Range` 请求
- [xournalpp/xournalpp](https://github.com/xournalpp/xournalpp) — PDF 手写批注参考
- [gmarinojr/pdfjs-express](https://github.com/gmarinojr/pdfjs-express) — 商业 PDF.js 封装（批注/表单/签名）
