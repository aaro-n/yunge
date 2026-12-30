//! 参考模式：PDF 高亮多矩形（`rects[]`）与跨引擎坐标契约
//! （REFERENCE_ONLY；2026-12-30 契约已冻结，未编译、未接入）
//!
//! - **来源**:
//!   - https://github.com/espresso3389/pdfrx（tag `pdfrx-v3.9.1`，MIT）
//!     - `doc/Coordinate-Conversion.md`：四套坐标系（Global/Local/Document 72DPI/Page PDF bottom-left Y-up）、旋转与 Y 轴翻转
//!     - `packages/pdfrx_engine/lib/src/pdf_rect.dart`：`PdfRect`（bottom-left/Y-up；`rotate`/`rotateReverse` 处理 `/Rotate`）
//!     - `packages/pdfrx_engine/lib/src/pdf_text.dart`：`PdfPageText`（1-based pageNumber、charRects、fragments）；
//!       `PdfTextSearchResult.rects` 按 fragment 保留多行/多栏矩形，`bounds` 只用于导航
//!     - `doc/Text-Selection.md`：`PdfTextSelectionPoint(pageText, charIndex)`，char index 为 inclusive；
//!       恢复选择依赖文档结构未变（插入/修改页后失效）
//!   - https://github.com/zotero/reader（commit `bd8fdb86dc88fbce38fc4496195f0b67a6643470`，AGPL-3.0，**只借鉴数据模型，不复制代码**）
//!     - `src/pdf/native-text-selection.js`：按页聚合 `{ pageIndex, rects: [[x1,y1,x2,y2], ...] }`，
//!       先 clamp 到 pageRect，再用 `viewport.transform` 逆变换回 PDF 坐标并取 min/max
//!     - `src/pdf/lib/coordinates.js`：`p2v`/`v2p`；支持 `nextPageRects`（跨页）
//!     - `src/common/annotation-manager.js`：`sortIndex` 必填；更新 `position` 必须同时带 `sortIndex`
//!   - https://github.com/mozilla/pdf.js（tag `v6.5.438`，Apache-2.0）
//!     - `src/display/page_viewport.js`：`viewBox`（有效 CropBox）、`userUnit`、`scale`、`rotation` → `transform`；
//!       `convertToPdfPoint` 为逆变换
//!     - `src/display/editor/highlight.js:469-486`：导入的 `quadPoints`（每 8 个 float 一个四边形）归一化为
//!       `{x, y, width, height}`，`x=(px-pageX)/pageWidth`、`y=1-(py-pageY)/pageHeight`（左上原点，y 翻转）；
//!       `src/display/editor/drawers/highlight.js:390-404` 反向序列化为 PDF `quadPoints`；另存 `rect` 与 `rotation`
//!   - 本地 Readium Flutter：`reference/projects/readium/flutter_readium/docs/api-reference/locator.md`
//!     - PDF 单资源出版物 canonical position 为 **1-based** page；EPUB 用 href + locator 字段
//! - **对应蓝图**: `04-数据库设计.md` §4A（`highlights`）、`55` **D-56**、`78` §4、`23-数据库Schema映射.md`、`11-Flutter客户端方案.md`
//! - **坐标契约（2026-12-30 已拍板，`55` D-56）**:
//!   1. **存储坐标 = PDF 用户空间**（未旋转、左下原点、Y 向上），**不烘焙** `/Rotate`；
//!      渲染/命中时由客户端按 `/Rotate` + CropBox 换算到展示页。
//!   2. **归一化基准 = 有效 CropBox**（无 CropBox 时退 MediaBox）：
//!      `nx = (x - crop_llx) / (crop_urx - crop_llx)`，`ny = (y - crop_lly) / (crop_ury - crop_lly)`；
//!      值域 `0..1`，四舍五入 4 位小数（`55` D-13）。
//!   3. 矩形元组 `[x0,y0,x1,y1]`，`x0<x1`、`y0<y1`（Y 向上所以阅读上“上行”的 y 更大）；
//!      空/退化矩形过滤；归一化后越界 clamp 到 `[0,1]` 或按错误处理（调用方不可静默接受越界）。
//!   4. `page_index` **0-based**；上游 1-based（pdfrx/Readium）在引擎边界显式 `±1`。
//!   5. **数组顺序 = 选区在展示页（应用 `/Rotate` 后）的视觉阅读顺序**（行：上→下；同行：左→右）。
//!      该顺序由客户端计算后写入，服务端不重排（服务端不持有渲染旋转信息）；
//!      跨引擎换算坐标时不得仅靠坐标排序推断顺序（旋转后坐标轴不同）。
//!   6. **跨页**：P0 单条 highlight 限定单页；跨页选择拆分为多页记录（P1 再评估 rect 级 page 维度）。
//!   7. PDF 原件不变；标注是独立数据。`document_version` 继续保留用于定位资源版本。
//!   8. 需探针验证 PDFium（pdfrx）与 PDF.js 双向转换一致：CJK 多行、双栏、旋转页、不同 CropBox/页面尺寸、
//!      重开恢复、同一高亮双引擎互显。
//!   - 对照：PDF.js 内存里存“相对 viewBox 左上原点 + rotation”并导出 QuadPoints；
//!     Zotero 存 PDF 用户空间多矩形 + 0-based pageIndex；云阁采用**PDF 用户空间归一化**（接近 Zotero），
//!     与 PDF.js 差异点仅在 Y 翻转与旋转不在存储中 → 由探针锁定双向转换。
//!   - `selected_text`/`prefix_text`/`suffix_text` 继续按 `78` 保存；若未来加 `char_start/char_end`，
//!     必须记录提取器/文本层版本（页文本变化会使 char index 失效，见 pdfrx `Text-Selection.md` 注意事项）。
//!
//! 状态：🔲 REFERENCE_ONLY（未编译、未接入；契约已按 `55` D-56 冻结，待探针验证）

use serde::{Deserialize, Serialize};

/// 归一化矩形（PDF 用户空间 / 有效 CropBox，左下原点、Y 向上，值域 `0..=1`）。
/// 对应 `highlights.rects JSONB` 数组的单个元素：`[x0, y0, x1, y1]`。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NormalizedRect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl NormalizedRect {
    pub fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.x0)
            && (0.0..=1.0).contains(&self.y0)
            && (0.0..=1.0).contains(&self.x1)
            && (0.0..=1.0).contains(&self.y1)
            && self.x0 < self.x1
            && self.y0 < self.y1
    }

    /// 从 PDF 用户空间矩形（未旋转，pt/user unit，左下原点 Y 向上）
    /// 归一化到有效 CropBox（`crop_llx/crop_lly/crop_urx/crop_ury` 为 PDF 用户空间坐标）。
    /// 调用方负责：取有效 CropBox（无则 MediaBox）、处理 `/UserUnit`（如非 1）；
    /// **不要**在这里应用 `/Rotate`（旋转由渲染端处理）。
    pub fn from_pdf_user_space(
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        crop_llx: f64,
        crop_lly: f64,
        crop_urx: f64,
        crop_ury: f64,
    ) -> Result<Self, &'static str> {
        let width = crop_urx - crop_llx;
        let height = crop_ury - crop_lly;
        if !(width > 0.0 && height > 0.0) {
            return Err("effective crop box size must be positive");
        }
        let rect = Self {
            x0: round4((x0 - crop_llx) / width),
            y0: round4((y0 - crop_lly) / height),
            x1: round4((x1 - crop_llx) / width),
            y1: round4((y1 - crop_lly) / height),
        };
        if rect.is_valid() {
            Ok(rect)
        } else {
            Err("rect is empty/degenerate or outside [0,1]")
        }
    }

    /// 反向：归一化矩形 → PDF 用户空间矩形（未旋转）。
    /// 渲染前仍须按 `/Rotate` + CropBox 做展示页变换。
    pub fn to_pdf_user_space(
        &self,
        crop_llx: f64,
        crop_lly: f64,
        crop_urx: f64,
        crop_ury: f64,
    ) -> (f64, f64, f64, f64) {
        let width = crop_urx - crop_llx;
        let height = crop_ury - crop_lly;
        (
            crop_llx + self.x0 * width,
            crop_lly + self.y0 * height,
            crop_llx + self.x1 * width,
            crop_lly + self.y1 * height,
        )
    }
}

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

/// `highlights.rects JSONB` 对应的高亮定位载荷（顶层 `page_index` 与 `04` §4A 一致）。
/// 建议 DDL（Greenfield，新 baseline 直接建列名）：
/// `rects JSONB NOT NULL CHECK (jsonb_typeof(rects) = 'array')`，不保留单个 `normalized_rect`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighlightPosition {
    /// 0-based 页索引（与 `04` §4A `highlights.page_index` 一致）。
    pub page_index: i32,
    /// 至少 1 个；数组顺序 = 展示页（应用 `/Rotate` 后）的视觉阅读顺序；
    /// 数量上限由应用层限制（例如 ≤ 200）。
    pub rects: Vec<NormalizedRect>,
}

impl HighlightPosition {
    /// 校验；**不重排**（视觉阅读顺序由客户端在展示页上计算并保持）。
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.page_index < 0 {
            return Err("page_index must be 0-based non-negative");
        }
        if self.rects.is_empty() {
            return Err("rects must not be empty");
        }
        if self.rects.len() > 200 {
            return Err("too many rects");
        }
        if self.rects.iter().any(|rect| !rect.is_valid()) {
            return Err("invalid normalized rect");
        }
        Ok(())
    }
}

/// 引擎边界转换提醒：
/// - pdfrx `PdfPageText.pageNumber` / `PdfTextSelectionPoint` 是 1-based → 入库 `page_index - 1`
/// - Readium Locator PDF `locations.position` 是 1-based → 入库 `position - 1`
/// - PDF.js / Zotero `pageIndex` 已是 0-based
/// - 坐标轴：pdfrx `PdfRect` 已是未旋转 PDF 页坐标（bottom-left/Y-up），可直接按 CropBox 归一化；
///   PDF.js 需从 `viewport`（含 rotation/CropBox/userUnit）逆变换回 PDF 用户空间，再按同一公式归一化。
/// - 旋转：存储不烘焙 `/Rotate`；PDFium 渲染时用 `PdfRect.rotate`，PDF.js 用 `viewport` 的 rotation。
/// - cropbox 原点必须取有效 CropBox 的 `[llx, lly]`，不能假设为 `(0, 0)`。
