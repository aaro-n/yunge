# 前端 PDF 集成 — PDF.js + 文本坐标提取 + 高亮算法

> 🔴 **2026-12-29 补充（存档 E / `55` D-38）**：Web 阅读器 PDF.js 加载参数统一为（防预取拉全本、省 B 类请求）：
> ```js
> pdfjsLib.getDocument({
>   url: signedOrCdnUrl,
>   rangeChunkSize: 1024 * 1024,  // 1 MB 块，请求数砍 ~85%
>   disableAutoFetch: true,
>   disableStream: true,           // 必须 true，否则 disableAutoFetch 失效
> });
> ```
> 令牌放 Query 不走 Cookie；`Referrer-Policy: no-referrer`；阅读令牌 TTL 60 分钟，遇 403/临期静默重签。
>
> 🔴 **坐标契约澄清（2026-12-31；`55` D-56 / `04` §4A）**
>
> 本文原有坐标算法主要用于 PDF.js 浏览器端的屏幕渲染与交互参考，**不构成现行坐标存储与交换契约**。
>
> 现行坐标契约以 `55` D-56 与 `04` §4A 为准：`highlights.rects` 为 `[x0,y0,x1,y1]` 数组，采用 **PDF 用户空间**（未旋转、页面左下角为原点、Y 轴向上），归一化到**有效页面框**（CropBox；无 CropBox 时退 MediaBox）的未旋转宽高，坐标范围 `0..1`，四舍五入 4 位小数（`55` D-13）；页面旋转由 PDF 引擎按 `/Rotate` 与 CropBox 偏移换算，不烘焙进持久化坐标。
>
> 本文中涉及浏览器视口、容器百分比、fragment `viewrect`、`TextPosition` 偏移等内容，仅可作为 **Web/PDF.js 屏幕坐标转换或实现参考**；不得将这些百分比坐标直接写入数据库或作为 API 持久化契约。
>
> 春节 P0 坐标探针及跨引擎（PDFium 与 PDF.js）坐标一致性验证，以 `04` §4A 为准（`78` §2、`11` 探针要求）。Web 网页端与正文搜索属 P1/P2，**Web 不属于春节 P0**（`78` §2）。
>
> **定位**：补完 [18-Web前端MVP方案.md](./18-Web前端MVP方案.md) 中只提了一句"用 react-pdf" 的部分。
> **设计原则**：服务端只存 PDF 纯文字（用于搜索），前端负责**渲染 + 选区文本匹配 + 坐标计算**。
> **参考基准**：
> - [PDF.js](https://github.com/mozilla/pdf.js)（Mozilla 官方）
> - [Kavita](https://github.com/Kareadita/Kavita.git) `PdfBookReaderComponent`
> - [Thorium Reader](https://github.com/edrlab/thorium-reader) PDF Annotations
> - [Hypothesis Client](https://github.com/hypothesis/client) PDF 锚定实现
> **更新日期**：2026-07-14

---

## 一、为什么前端负责坐标计算？

服务端 `21-PDF处理实现.md` 明确：

> 服务端只做 PDF 纯文字提取 → 存数据库用于搜索；网页端用 PDF.js 渲染和高亮。

**为什么不把坐标也存服务端？**

| 方案 | 优势 | 劣势 |
|------|------|------|
| **服务端预计算坐标** | 后端可缓存；多人共享 | 占用 4-8 倍原 PDF 大小；缩放/重排后失效 |
| **前端实时计算坐标** ✅ | 不占存储；适配任意缩放 | 每次渲染都要算（< 100ms） |

**结论**：前端计算，前端存。服务端只存选区文本和页码（用于反向定位）。

---

## 二、技术栈

| 工具 | 用途 |
|------|------|
| `pdfjs-dist` | PDF.js 主库 |
| `react-pdf` | React 包装（基于 pdfjs-dist） |
| `tailwindcss` | 样式 |
| `zustand` | 阅读器状态（当前页、缩放、选区） |

`react-pdf` 6.x 依赖 `pdfjs-dist@3.x`，配置 worker：

```typescript
// web/src/lib/pdf.ts
import { pdfjs } from 'react-pdf';
pdfjs.GlobalWorkerOptions.workerSrc = `//unpkg.com/pdfjs-dist@${pdfjs.version}/build/pdf.worker.min.js`;
```

---

## 三、PDF 渲染组件

### 3.1 单页渲染

```typescript
// web/src/components/reader/PdfPage.tsx
import { Document, Page, TextLayer, AnnotationLayer } from 'react-pdf';
import { useState, useCallback } from 'react';

interface PdfPageProps {
  pageNumber: number;
  scale: number;
  pdfUrl: string;
  onTextSelected: (selection: TextSelection) => void;
}

export function PdfPage({ pageNumber, scale, pdfUrl, onTextSelected }: PdfPageProps) {
  const [pageSize, setPageSize] = useState({ width: 0, height: 0 });
  
  const onPageLoad = useCallback((page: any) => {
    const { width, height } = page.getViewport({ scale: 1 });
    setPageSize({ width, height });
  }, []);

  const onTextLayerMouseUp = useCallback(() => {
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed) return;
    const text = selection.toString().trim();
    if (text.length === 0) return;
    
    const range = selection.getRangeAt(0);
    const rects = Array.from(range.getClientRects());
    
    onTextSelected({
      page: pageNumber,
      exact: text,
      // ⚠️ 排雷二十：不直接存屏幕像素！先归一化为百分比 (0~1)
      rects: rects.map(r => ({
        x: (r.left - containerRect.left) / containerRect.width,   // 百分比
        y: (r.top - containerRect.top) / containerRect.height,    // 百分比
        w: r.width / containerRect.width,                         // 百分比
        h: r.height / containerRect.height,                       // 百分比
      })),
      pageWidth: pageSize.width,   // PDF 用户空间尺寸（参考）
      pageHeight: pageSize.height,
    });
  }, [pageNumber, pageSize, onTextSelected]);

  return (
    <div className="pdf-page relative" style={{ width: pageSize.width * scale, height: pageSize.height * scale }}>
      <Page
        pageNumber={pageNumber}
        scale={scale}
        onLoadSuccess={onPageLoad}
        renderTextLayer={true}
        renderAnnotationLayer={false}
        onMouseUp={onTextLayerMouseUp}
      />
    </div>
  );
}

interface TextSelection {
  page: number;
  exact: string;
  rects: Array<{ x: number; y: number; w: number; h: number }>;
  pageWidth: number;
  pageHeight: number;
}
```

### 3.2 多页文档渲染

```typescript
// web/src/components/reader/PdfReader.tsx
import { Document, Page } from 'react-pdf';
import { useReaderStore } from '@/stores/readerStore';
import { useAnnotations } from '@/hooks/useAnnotations';

export function PdfReader({ documentId, pdfUrl, totalPages }: Props) {
  const { scale, currentPage, setCurrentPage } = useReaderStore();
  const { annotations, highlightRects } = useAnnotations(documentId, currentPage);

  return (
    <div className="pdf-reader overflow-y-auto h-full">
      <Document file={pdfUrl} onLoadSuccess={({ numPages }) => {
        // 设置总页数
      }}>
        {Array.from({ length: totalPages }, (_, i) => i + 1).map(pageNum => (
          <div
            key={pageNum}
            data-page={pageNum}
            className="pdf-page-container"
          >
            <PdfPage
              pageNumber={pageNum}
              scale={scale}
              pdfUrl={pdfUrl}
              onTextSelected={handleTextSelected}
            />
            {/* 高亮覆盖层 */}
            <AnnotationOverlay
              page={pageNum}
              scale={scale}
              annotations={annotations.filter(a => a.page_num === pageNum)}
            />
          </div>
        ))}
      </Document>
    </div>
  );
}
```

---

## 四、文本坐标提取算法

### 4.1 PDF.js TextItem 坐标

> ⚠️ **排雷二十回应**：以下代码使用 `getClientRects()` 获取的是**屏幕像素坐标**，会随设备/缩放变化。必须转换为百分比（0~1）再存入数据库，才能跨设备一致。

PDF.js 通过 `getTextContent()` 返回文本项：

```typescript
interface TextItem {
  str: string;           // 文本内容
  dir: string;           // 方向 "ltr" | "rtl"
  width: number;         // 宽度（用户空间）
  height: number;        // 高度
  transform: number[];   // [scaleX, skewY, skewX, scaleY, x, y]
  fontName: string;
}

async function extractTextItems(page: PDFPageProxy) {
  const content = await page.getTextContent();
  return content.items as TextItem[];
}
```

**坐标转换**：PDF 用户空间 → 视口坐标：

```typescript
function transformItem(item: TextItem, scale: number, viewport: PDFPageViewport) {
  // transform[4]=x, transform[5]=y（基线）
  // 注意：PDF Y 轴向上，屏幕 Y 轴向下，需要翻转
  const tx = pdfjs.Util.transform(viewport.transform, item.transform);
  const fontHeight = Math.hypot(item.transform[2], item.transform[3]);
  return {
    text: item.str,
    x: tx[4],
    y: tx[5] - fontHeight,  // 顶部 = 基线 - 字高
    w: item.width * scale,
    h: fontHeight * scale,
  };
}
```

> ⚠️ **排雷二十：屏幕像素坐标 → PDF 百分比归一化**。`getClientRects()` 返回的是浏览器视口像素坐标，换设备/缩放后完全不同。必须转百分比再存数据库：

```typescript
// ✅ 正确：归一化为百分比 (0~1)
function normalizeRectsToPercent(
  rects: DOMRectList, container: HTMLElement, pageViewport: any
): NormalizedRect[] {
  const containerRect = container.getBoundingClientRect();
  return Array.from(rects).map(r => ({
    x: (r.left - containerRect.left) / containerRect.width,
    y: (r.top - containerRect.top) / containerRect.height,
    w: r.width / containerRect.width,
    h: r.height / containerRect.height,
  }));
}

// 渲染时：百分比 → 当前屏幕像素
function denormalizeRects(rects: NormalizedRect[], container: HTMLElement) {
  const { width, height } = container.getBoundingClientRect();
  return rects.map(r => ({
    x: r.x * width, y: r.y * height,
    w: r.w * width, h: r.h * height,
  }));
}
```

> **备选方案**：`viewport.convertToPdfPoint(clientX, clientY)` 将屏幕坐标转为 PDF 内部标准点位（PDF Points，1pt = 1/72 inch）。两种方案选其一即可；但**存储与交换必须遵循 `55` D-56 / `04` §4A 的 PDF 用户空间归一化 `rects[]` 契约**（见文首坐标契约澄清）。本节百分比法仅作为 PDF.js 屏幕渲染换算参考，不得直接作为数据库或 API 的持久化坐标。

### 4.2 文本匹配算法（高亮反向定位）

场景：用户从列表点开已有标注，定位到 PDF 中高亮区域。

```typescript
// web/src/lib/pdfTextSearch.ts

interface PageText {
  /** 完整文本 */
  fullText: string;
  /** TextItem 列表 */
  items: TextItem[];
}

/**
 * 在 PDF 页面文本中查找高亮选区
 * 策略：基于 prefix + exact + suffix 模糊匹配
 */
export function findTextSelection(
  pageText: PageText,
  exact: string,
  prefix?: string,
  suffix?: string,
): TextMatch | null {
  if (!exact) return null;
  
  // 1. 优先：prefix + exact + suffix 联合匹配
  if (prefix || suffix) {
    const result = findWithContext(pageText, exact, prefix ?? '', suffix ?? '');
    if (result) return result;
  }
  
  // 2. fallback：仅 exact 首次出现
  const result = findExact(pageText, exact);
  if (result) return result;
  
  // 3. fallback：去除空白后 exact 匹配
  return findExactNormalized(pageText, exact);
}

function findWithContext(
  pageText: PageText, exact: string, prefix: string, suffix: string,
): TextMatch | null {
  const full = pageText.items.map(i => i.str).join(' ');
  
  // 在 full 中找 context+exact+context
  const searchStr = prefix + exact + suffix;
  const idx = full.indexOf(searchStr);
  if (idx < 0) return null;
  
  // 找到 context 长度，得到 exact 范围
  const exactStartInFull = idx + prefix.length;
  const exactEndInFull = exactStartInFull + exact.length;
  
  // 把 full 索引映射到 TextItem 索引
  return mapRangeToItems(pageText, exactStartInFull, exactEndInFull);
}

function mapRangeToItems(
  pageText: PageText, startChar: number, endChar: number,
): TextMatch | null {
  const items: Array<{ item: TextItem; charStart: number; charEnd: number }> = [];
  let cursor = 0;
  for (const item of pageText.items) {
    const charStart = cursor;
    const charEnd = cursor + item.str.length;
    items.push({ item, charStart, charEnd });
    cursor = charEnd + 1; // 算上空格
  }
  
  const matched = items.filter(
    x => x.charEnd > startChar && x.charStart < endChar,
  );
  if (matched.length === 0) return null;
  
  // 计算合并后的高亮矩形
  const firstItem = matched[0].item;
  const lastItem = matched[matched.length - 1].item;
  const minY = Math.min(...matched.map(m => m.item.transform[5] - Math.hypot(m.item.transform[2], m.item.transform[3])));
  const maxY = Math.max(...matched.map(m => m.item.transform[5]));
  const minX = Math.min(...matched.map(m => m.item.transform[4]));
  const maxX = Math.max(...matched.map(m => m.item.transform[4] + m.item.width));
  
  return {
    rect: { x: minX, y: minY, w: maxX - minX, h: maxY - minY },
    items: matched.map(m => m.item),
  };
}
```

### 4.3 多行/跨段高亮

高亮跨越多行时，需要为每一行生成一个独立矩形：

```typescript
function splitIntoLineRects(matched: MatchedItem[]): Rect[] {
  // 按 y 坐标聚类 → 同一行的 item 合并成一个 rect
  const lines = new Map<number, MatchedItem[]>();
  for (const m of matched) {
    const y = Math.round(m.item.transform[5]);
    const arr = lines.get(y) ?? [];
    arr.push(m);
    lines.set(y, arr);
  }
  
  return Array.from(lines.entries()).map(([_, lineItems]) => {
    const minX = Math.min(...lineItems.map(i => i.item.transform[4]));
    const maxX = Math.max(...lineItems.map(i => i.item.transform[4] + i.item.width));
    const minY = Math.min(...lineItems.map(i => i.item.transform[5] - Math.hypot(i.item.transform[2], i.item.transform[3])));
    const maxY = Math.max(...lineItems.map(i => i.item.transform[5]));
    return { x: minX, y: minY, w: maxX - minX, h: maxY - minY };
  });
}
```

---

## 五、Annotation Overlay（高亮渲染层）

```typescript
// web/src/components/reader/AnnotationOverlay.tsx

import { useReaderStore } from '@/stores/readerStore';
import type { Annotation } from '@/types/annotation';

interface AnnotationOverlayProps {
  page: number;
  scale: number;
  annotations: Annotation[];
}

export function AnnotationOverlay({ page, scale, annotations }: AnnotationOverlayProps) {
  return (
    <div className="annotation-overlay absolute inset-0 pointer-events-none">
      {annotations.map(anno => {
        // 解析 viewrect from FragmentSelector
        const rect = parseViewrect(anno);
        if (!rect) return null;
        
        const color = anno.color || '#FFEB3B';
        const opacity = anno.opacity ?? 0.3;
        
        switch (anno.annotation_type) {
          case 'highlight':
            return (
              <div
                key={anno.id}
                className="absolute rounded-sm"
                style={{
                  left: rect.x * scale,
                  top: rect.y * scale,
                  width: rect.w * scale,
                  height: rect.h * scale,
                  backgroundColor: color,
                  opacity,
                }}
                title={anno.body?.value}
              />
            );
          case 'underline':
            return (
              <div
                key={anno.id}
                className="absolute border-b-2"
                style={{
                  left: rect.x * scale,
                  top: (rect.y + rect.h) * scale,
                  width: rect.w * scale,
                  borderColor: color,
                }}
              />
            );
          // ... 其他类型
        }
      })}
    </div>
  );
}

function parseViewrect(anno: Annotation): Rect | null {
  // 从 W3C Annotation 的 selector 中提取 viewrect
  const target = Array.isArray(anno.target) ? anno.target[0] : anno.target;
  if (target.type !== 'SpecificResource') return null;
  
  const selector = target.selector;
  if (!selector) return null;
  
  // 多选择器：按优先级选最佳
  const best = Array.isArray(selector) ? selector[0] : selector;
  if (best.type !== 'FragmentSelector') return null;
  
  // 解析 "page=42&viewrect=120,340,180,15"
  const match = /viewrect=([\d.]+),([\d.]+),([\d.]+),([\d.]+)/.exec(best.value);
  if (!match) return null;
  return {
    x: parseFloat(match[1]),
    y: parseFloat(match[2]),
    w: parseFloat(match[3]),
    h: parseFloat(match[4]),
  };
}
```

---

## 六、用户选区 → 上传标注

```typescript
// web/src/hooks/useAnnotationCreator.ts

import { useState, useCallback } from 'react';
import type { TextSelection } from '@/components/reader/PdfPage';

export function useAnnotationCreator(documentId: number) {
  const [pending, setPending] = useState<TextSelection | null>(null);
  
  const onTextSelected = useCallback((sel: TextSelection) => {
    setPending(sel);
  }, []);
  
  const createAnnotation = useCallback(async (color: string, note?: string) => {
    if (!pending) return;
    
    // 构造 W3C Annotation JSON
    const anno = {
      '@context': 'http://www.w3.org/ns/anno.jsonld',
      'type': 'Annotation',
      'id': `urn:uuid:${crypto.randomUUID()}`,
      'motivation': note ? 'commenting' : 'highlighting',
      'target': {
        'type': 'SpecificResource',
        'source': `/api/v1/documents/${documentId}`,
        'selector': {
          'type': 'FragmentSelector',
          // ⚠️ 必须用 4 位小数：PDF 用户坐标是 0~1 归一化浮点，
          // toFixed(0) 会把 0.33 变成 0，导致高亮框全部塌缩到左上角。
          'value': `page=${pending.page}&viewrect=${pending.rects.map(r =>
            `${r.x.toFixed(4)},${r.y.toFixed(4)},${r.w.toFixed(4)},${r.h.toFixed(4)}`
          ).join(';')}`,
          'conformsTo': 'http://tools.ietf.org/rfc/rfc3778',
        },
        'styleClass': `hlt-${color}`,
      },
      'body': {
        'type': 'TextualBody',
        'value': pending.exact,
        'format': 'text/plain',
        'purpose': note ? 'commenting' : 'highlighting',
      },
      'created': new Date().toISOString(),
    };
    
    // 上传到服务端
    const response = await fetch(`/api/v1/annotations`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        document_id: documentId,
        annotation_json: anno,
      }),
    });
    
    if (!response.ok) throw new Error('Failed to create annotation');
    setPending(null);
    return await response.json();
  }, [pending, documentId]);
  
  return { pending, onTextSelected, createAnnotation, cancel: () => setPending(null) };
}
```

---

## 七、性能优化

### 7.1 文本内容缓存

```typescript
// web/src/lib/pdfTextCache.ts
const cache = new Map<number, PageText>();

export async function getPageText(
  page: PDFPageProxy, pageNumber: number,
): Promise<PageText> {
  if (cache.has(pageNumber)) return cache.get(pageNumber)!;
  
  const content = await page.getTextContent();
  const items = content.items as TextItem[];
  const fullText = items.map(i => i.str).join(' ');
  
  const pageText = { fullText, items };
  cache.set(pageNumber, pageText);
  return pageText;
}

// 切换文档时清空
export function clearPdfTextCache() {
  cache.clear();
}
```

### 7.2 虚拟滚动（多页 PDF）

```typescript
// web/src/components/reader/VirtualizedPdfReader.tsx
import { useVirtualizer } from '@tanstack/react-virtual';

export function VirtualizedPdfReader({ totalPages, ...props }: Props) {
  const parentRef = useRef<HTMLDivElement>(null);
  
  const virtualizer = useVirtualizer({
    count: totalPages,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 1200,  // 估算每页高度
    overscan: 2,               // 预渲染上下 2 页
  });
  
  return (
    <div ref={parentRef} className="h-full overflow-y-auto">
      <div style={{ height: virtualizer.getTotalSize(), position: 'relative' }}>
        {virtualizer.getVirtualItems().map(vItem => (
          <div
            key={vItem.key}
            style={{
              position: 'absolute',
              top: 0,
              left: 0,
              width: '100%',
              transform: `translateY(${vItem.start}px)`,
            }}
          >
            <PdfPage pageNumber={vItem.index + 1} {...props} />
          </div>
        ))}
      </div>
    </div>
  );
}
```

**为什么需要虚拟滚动？**
- 800 页 PDF 全量渲染 → 800 个 `<canvas>` 标签 → 浏览器卡死
- 虚拟滚动只渲染可视区域 + 上下 2 页 → 始终 ~10 个 canvas

### 7.3 Web Worker 处理文本

PDF.js 自身已在 worker 中解析 PDF，但文本匹配算法可以放自定义 worker：

```typescript
// web/src/workers/pdfTextMatcher.ts
import { findTextSelection } from '@/lib/pdfTextSearch';

self.addEventListener('message', (e) => {
  const { pageText, exact, prefix, suffix } = e.data;
  const match = findTextSelection(pageText, exact, prefix, suffix);
  self.postMessage(match);
});
```

---

## 七之一、PDF 标注锚定 — 三重选择器策略

> 参考：[Hypothesis Client pdf.ts](https://github.com/hypothesis/client) `anchoring/pdf.ts`、[Apache Annotator](https://github.com/apache/incubator-annotator) `match-text-quote.ts`

用户选中 PDF 文本创建高亮时，前端同时生成三种选择器：

```typescript
interface TextSelectionAnchor {
  textQuote: {       // 优先级1: 文本内容匹配（最稳定）
    exact: string;
    prefix: string;  // 前 32 字符上下文
    suffix: string;  // 后 32 字符上下文
  };
  textPosition: {    // 优先级2: 页面内字符偏移（快速）
    start: number;
    end: number;
  };
  fragment: {        // 优先级3: 页码+坐标（兜底）
    value: string;   // "page=42&viewrect=120,340,180,15"
    conformsTo: "http://tools.ietf.org/rfc/rfc3778";
  };
}
```

匹配优先级：TextQuoteSelector（文本匹配）→ TextPositionSelector（偏移）→ FragmentSelector（坐标兜底）。任一成功即停止。

> Apache Annotator 的 `textQuoteSelectorMatcher` 使用 block chunking 处理跨元素匹配。本项目的 `findTextSelection()` 应引用该设计而非简化版。

### 八、PDF 无文字层处理

> 参考：[Hypothesis Client annotator/](https://github.com/hypothesis/client) (Hypothesis 有 `isTextLayerRenderingDone` 检查)

无文字层时：
- 显示提示："此 PDF 为扫描件，无法选择文字。请使用 CLI 工具（`yunge`；OCR 属 P1/P2 CLI 侧可选能力，见 `55` D-47 与 `03` 能力边界）预处理。"
- 禁用文本选择/高亮功能
- 仅允许区域标注（Phase 2）

## 八、键盘快捷键

```typescript
// web/src/hooks/useReaderShortcuts.ts

import { useHotkeys } from 'react-hotkeys-hook';

export function useReaderShortcuts() {
  useHotkeys('left, pageup', () => useReaderStore.getState().prevPage());
  useHotkeys('right, pagedown, space', () => useReaderStore.getState().nextPage());
  useHotkeys('ctrl+=, cmd+=', () => useReaderStore.getState().zoomIn());
  useHotkeys('ctrl+-, cmd+-', () => useReaderStore.getState().zoomOut());
  useHotkeys('ctrl+0, cmd+0', () => useReaderStore.getState().resetZoom());
  useHotkeys('h', () => useReaderStore.getState().toggleHighlighter());
  useHotkeys('escape', () => useReaderStore.getState().cancelSelection());
}
```

---

## 九、与现有文档的关系

| 文档 | 关系 |
|------|------|
| `18-Web前端MVP方案.md` | 父文档，本文件是 PDF 阅读器部分的展开 |
| `20-数据模型实现.md` | 上传的 W3C Annotation JSON 结构 |
| `30-标注渲染策略.md` | AnnotationOverlay 的 TypeScript 实现 |
| `21-PDF处理实现.md` | 服务端只存 raw_text 用于搜索，坐标全部前端算 |
| `16-S3存储方案.md` | PDF URL 走 S3 签名 URL（302 跳转） |
