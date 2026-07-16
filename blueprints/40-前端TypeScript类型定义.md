# 前端 TypeScript 类型定义 — 与 Rust 数据模型对齐

> **定位**：将 `20-数据模型实现.md` 的 Rust 结构体翻译为 TypeScript interface，确保前后端 JSON 序列化行为完全一致。
> **更新日期**：2026-07-14

---

## 一、核心原则

| Rust 侧 | TypeScript 侧 | 说明 |
|---------|--------------|------|
| `#[serde(untagged)]` | `T \| T[]` 联合类型 | `OneOrMany<T>` 自动适配单值/数组 |
| `#[serde(tag = "type")]` | `type` 字段做 discriminant | 联合类型区分变体 |
| `#[serde(skip_serializing_if = "Option::is_none")]` | `?: T` 可选字段 | 序列化时不输出 undefined |
| `#[serde(rename = "camelCase")]` | camelCase 命名 | 两端一致 |
| `HashMap<String, Value>` | `Record<string, unknown>` | 动态扩展字段 |

---

## 二、Locator（Readium 通用位置）

```typescript
// src/types/locator.ts

/** Readium Locator — 出版物中的精确位置 */
export interface Locator {
  /** 出版物中资源的 URI（必需）
   *  PDF: "page_042.pdf"、EPUB: "chapter1.xhtml"
   */
  href: string;

  /** 资源的 MIME 类型（必需）
   *  PDF: "application/pdf"、EPUB: "application/xhtml+xml"
   */
  type: string;

  /** 可选标题（章节名等） */
  title?: string;

  /** 位置表达式（可选但推荐） */
  locations?: Locations;

  /** 位置周围的文本上下文（高亮/书签用） */
  text?: LocatorText;
}

/** 位置的多种表达方式，至少填一个字段 */
export interface Locations {
  /** 片段标识符列表
   *  PDF: ["page=42"]、EPUB: ["#chapter1"]、有声书: ["t=389.84"]
   */
  fragments?: string[];

  /** 当前资源内的进度 0.0 ~ 1.0 */
  progression?: number;

  /** 出版物中的全局位置索引（从 1 开始） */
  position?: number;

  /** 整本出版物的全局进度 0.0 ~ 1.0 */
  totalProgression?: number;

  /** 扩展位置（HTML: cssSelector/partialCfi/domRange） */
  otherLocations?: Record<string, unknown>;
}

/** 定位点周围的文本上下文 */
export interface LocatorText {
  /** 定位点之前的文本 */
  before?: string;

  /** 定位点处的文本（被高亮的文本） */
  highlight?: string;

  /** 定位点之后的文本 */
  after?: string;
}

/** DOM Range（EPUB 专用） */
export interface DomRange {
  start: DomRangePoint;
  end?: DomRangePoint;
}

export interface DomRangePoint {
  cssSelector: string;
  textNodeIndex: number;
  charOffset: number;
}
```

---

## 三、Selector（W3C Web Annotation 选择器）

```typescript
// src/types/annotation.ts

/** W3C Web Annotation 选择器联合类型 */
export type Selector =
  | FragmentSelector
  | TextQuoteSelector
  | CssSelector
  | XPathSelector
  | RangeSelector
  | TextPositionSelector
  | ProgressionSelector;

/** 选择器种类枚举（用于 best_for 优先级匹配） */
export enum SelectorKind {
  Fragment = "FragmentSelector",
  TextQuote = "TextQuoteSelector",
  Css = "CssSelector",
  XPath = "XPathSelector",
  Range = "RangeSelector",
  TextPosition = "TextPositionSelector",
  Progression = "ProgressionSelector",
}

/** 媒体片段 URI 选择器（PDF 页码定位） */
export interface FragmentSelector {
  type: "FragmentSelector";
  value: string;                // "page=42" 或 "page=42&viewrect=120,340,180,15"
  conformsTo?: string;          // "http://tools.ietf.org/rfc/rfc3778"
}

/** 纯文本引号选择器（MVP 核心高亮方式） */
export interface TextQuoteSelector {
  type: "TextQuoteSelector";
  exact: string;                // 精确匹配的文本
  prefix?: string;              // 前文上下文（消歧）
  suffix?: string;              // 后文上下文（消歧）
  refinedBy?: Selector;         // 嵌套精化选择器
}

/** CSS 选择器（EPUB HTML DOM 定位） */
export interface CssSelector {
  type: "CssSelector";
  value: string;
}

/** XPath 选择器（EPUB XML 定位） */
export interface XPathSelector {
  type: "XPathSelector";
  value: string;
}

/** 范围选择器（Phase 2） */
export interface RangeSelector {
  type: "RangeSelector";
  startSelector: Selector;
  endSelector: Selector;
}

/** 字符位置选择器（版权安全替代） */
export interface TextPositionSelector {
  type: "TextPositionSelector";
  start: number;                // 0-based 字符偏移
  end: number;
}

/** 进度选择器（Thorium 自定义） */
export interface ProgressionSelector {
  type: "ProgressionSelector";
  value: number;                // 0.0 ~ 1.0
}
```

---

## 四、Annotation（W3C Web Annotation）

```typescript
// src/types/annotation.ts (续)

/** W3C Web Annotation 核心类型 */
export interface Annotation {
  /** JSON-LD 上下文（必需） */
  "@context": string | string[];

  /** 类型标识（必需，固定 "Annotation"） */
  type: "Annotation";

  /** 唯一标识符 IRI */
  id: string;

  /** 标注目标（必需）：被标注的内容位置
   *  W3C 允许单值或数组（多目标场景）
   */
  target: AnnotationTarget | AnnotationTarget[];

  /** 标注正文（可选）：用户笔记/标签等
   *  W3C 允许单值或数组（多 body 场景）
   */
  body?: AnnotationBody | AnnotationBody[];

  /** W3C 简化 body 字段：纯文本正文
   *  与 body 互斥（不能同时存在）
   */
  bodyValue?: string;

  /** 动机（必需） */
  motivation: AnnotationMotivation;

  /** 创建者（单值或数组） */
  creator?: Agent | Agent[];

  /** 创建时间 ISO 8601 */
  created: string;

  /** 最后修改时间 ISO 8601 */
  modified?: string;

  /** 生成此标注的软件（单值或数组） */
  generator?: Agent | Agent[];

  /** 版权/许可 */
  rights?: string;

  /** 文本方向："auto" | "ltr" | "rtl" */
  textDirection?: TextDirection;

  /** 处理语言（BCP 47 标签） */
  processingLanguage?: string;

  /** 规范 IRI：跨系统标注去重用 */
  canonical?: string;

  /** 来源标注 IRI：标注可引用其他标注 */
  via?: string;

  /** 标签数组 */
  tags?: string[];

  /** 剧透标记 */
  containsSpoiler?: boolean;
}

/** 标注目标：直接 IRI 或 SpecificResource */
export type AnnotationTarget = string | SpecificResource;

/** 带选择器的目标资源 */
export interface SpecificResource {
  type: "SpecificResource";
  source: string;                 // 源资源 IRI（必需）
  selector?: Selector | Selector[];  // 选择器：支持单个或数组
  styleClass?: string;            // 渲染提示（如 "hlt-red"）
}

/** 标注正文：TextualBody 或外部 IRI */
export type AnnotationBody = TextualBody | string;

/** 内联文本正文 */
export interface TextualBody {
  type: "TextualBody";
  value: string;                  // 文本内容（必需）
  format?: string;                // "text/plain" | "text/html" | "text/markdown"
  language?: string;              // BCP 47 语言标签
  purpose?: AnnotationMotivation; // 正文目的

  // === Readium 扩展字段（非 W3C 标准）===
  /** 高亮颜色（如 "#FFFF00"）— 后端从 metadata JSONB 注入 */
  color?: string;

  /** 高亮样式 — 后端从 annotation_type 注入 */
  highlight?: "solid" | "underline" | "strikethrough" | "outline" | "bookmark";
}

/** W3C Agent（创建者/生成者） */
export interface Agent {
  id?: string;                    // Agent IRI
  type?: "Person" | "Software" | "Organization";
  name?: string;                  // 显示名称
  nickname?: string;              // 昵称
  email?: string;
  email_sha1?: string;            // 邮箱 SHA1 哈希
  homepage?: string;
}

/** 动机枚举 */
export enum AnnotationMotivation {
  Highlighting = "highlighting",
  Bookmarking = "bookmarking",
  Commenting = "commenting",
  Identifying = "identifying",
  Classifying = "classifying",
  Describing = "describing",
  Editing = "editing",
  Linking = "linking",
  Moderating = "moderating",
  Questioning = "questioning",
  Replying = "replying",
  Tagging = "tagging",
  Assessing = "assessing",
  Reviewing = "reviewing",
}

/** 文本方向 */
export enum TextDirection {
  Auto = "auto",
  Ltr = "ltr",
  Rtl = "rtl",
}
```

---

## 五、AnnotationSet（Readium 标注集合）

```typescript
// src/types/annotationSet.ts

/** Readium Annotation Set — 一本书所有标注的容器 */
export interface AnnotationSet {
  "@context": string;
  type: "AnnotationSet";
  id?: string;
  about?: PublicationMeta;
  version?: string;
  exportedBy?: string;
  exportedAt?: string;
  totalItems: number;
  first?: string;                 // 分页用
  next?: string;
  items: Annotation[];
}

/** 出版物元数据（AnnotationSet.about） */
export interface PublicationMeta {
  "dc:identifier"?: string;       // URN / DOI
  "dc:format"?: string;           // MIME 类型
  "dc:title"?: string;
  "dc:creator"?: string[];
  "dc:publisher"?: string;
  "dc:date"?: string;
  "dc:language"?: string;
}
```

---

## 六、API 请求/响应类型

```typescript
// src/types/api.ts

// ===== 标注 CRUD =====

export interface CreateAnnotationRequest {
  documentId: number;
  annotation: Annotation;         // 完整的 W3C Web Annotation JSON-LD
}

export interface CreateAnnotationResponse {
  id: string;                     // 服务端分配的 w3c_id
  annotation: Annotation;
}

export interface ListAnnotationsResponse {
  items: Annotation[];
  total: number;
}

export interface UpdateAnnotationRequest {
  note?: string;
  color?: string;
}

// ===== 同步 =====

export interface SyncAnnotationsQuery {
  documentId?: number;
  since: string;                  // ISO 8601，上次同步时间
}

export interface SyncAnnotationsResponse {
  items: Annotation[];
}

export interface PushAnnotationsRequest {
  annotations: Annotation[];
}

export interface PushAnnotationsResponse {
  accepted: string[];             // 接受的标注 ID
  rejected: PushRejection[];
}

export interface PushRejection {
  id: string;
  reason: "older_than_existing" | "regression" | "invalid";
  hint?: string;
}

// ===== 进度 =====

export interface UpdateProgressionRequest {
  locator: Locator;
  deviceId?: string;
  deviceName?: string;
}

export interface GetProgressionResponse {
  locator: Locator;
  deviceId?: string;
  deviceName?: string;
  updatedAt: string;
}
```

---

## 七、Rust ↔ TypeScript 对齐检查表

| Rust 类型 | TypeScript 类型 | 序列化行为验证 |
|-----------|----------------|---------------|
| `OneOrMany<T>` (untagged) | `T \| T[]` | ✅ 单值 ↔ 对象，数组 ↔ 数组 |
| `Option<T>` | `?: T` | ✅ `None` → 字段省略 |
| `HashMap<String, Value>` | `Record<string, unknown>` | ✅ 动态键值对 |
| `Vec<String>` | `string[]` | ✅ JSON 数组 |
| `enum Selector` (tag="type") | 联合类型 + `type` discriminant | ✅ `"type":"FragmentSelector"` 路由到正确变体 |
| `#[serde(rename_all = "camelCase")]` | camelCase | ✅ `created_iso` → `createdIso` |
| `#[serde(rename = "@context")]` | `"@context"` | ✅ 保留 @ 前缀 |
| `chrono::DateTime<Utc>` | `string` (ISO 8601) | ✅ `to_rfc3339()` ↔ `new Date().toISOString()` |
| `f64` | `number` | ✅ 注意 `0.0` 序列化为 `0` 的 JS 行为 |

---

## 八、序列化边缘情况

### 8.1 `progression: 0.0` 的序列化

```typescript
// Rust: serde_json 将 0.0f64 序列化为 JSON 数字 0
// TypeScript: 0 === 0.0（JavaScript 不区分整数/浮点）

// 安全比较
function isZeroProgression(p: number | undefined): boolean {
  return p === 0;  // ✅ 同时匹配 Rust 的 0.0 和 JS 的 0
}
```

### 8.2 `OneOrMany::One` vs `OneOrMany::Many`

```typescript
// Rust: OneOrMany::One("x") → JSON: "x"（字符串）
//       OneOrMany::Many(["x","y"]) → JSON: ["x","y"]（数组）

// TypeScript 反序列化需要处理两种情况
function normalizeOneOrMany<T>(value: T | T[]): T[] {
  return Array.isArray(value) ? value : [value];
}

// 使用示例
const targets = normalizeOneOrMany(annotation.target);
```

### 8.3 `#[serde(untagged)] AnnotationTarget`

```typescript
// Rust: AnnotationTarget::Iri("/docs/101") → JSON: "/docs/101"（字符串）
//       AnnotationTarget::Specific(...) → JSON: { type: "SpecificResource", ... }

// TypeScript 类型守卫
function isSpecificResource(target: AnnotationTarget): target is SpecificResource {
  return typeof target === "object" && target.type === "SpecificResource";
}

// 使用示例
if (isSpecificResource(annotation.target)) {
  console.log(annotation.target.source);
}
```

---

## 九、zod 运行时验证（可选）

```typescript
// src/types/validation.ts
import { z } from "zod";

export const LocatorSchema = z.object({
  href: z.string(),
  type: z.string(),
  title: z.string().optional(),
  locations: z.object({
    fragments: z.array(z.string()).optional(),
    progression: z.number().min(0).max(1).optional(),
    position: z.number().int().positive().optional(),
    totalProgression: z.number().min(0).max(1).optional(),
  }).optional(),
  text: z.object({
    before: z.string().optional(),
    highlight: z.string().optional(),
    after: z.string().optional(),
  }).optional(),
});

export const AnnotationSchema = z.object({
  "@context": z.union([z.string(), z.array(z.string())]),
  type: z.literal("Annotation"),
  id: z.string(),
  target: z.union([z.string(), z.any()]),  // SpecificResource 需进一步细化
  body: z.union([z.any(), z.array(z.any())]).optional(),
  motivation: z.string(),
  created: z.string().datetime(),
});

// 导出推断类型（与 interface 等价）
export type ValidatedLocator = z.infer<typeof LocatorSchema>;
export type ValidatedAnnotation = z.infer<typeof AnnotationSchema>;
```

---

## 十、文件组织

```
web/src/
├── types/
│   ├── index.ts              # 统一导出
│   ├── locator.ts            # Locator + Locations + LocatorText + DomRange
│   ├── annotation.ts         # Annotation + Selector + Agent + Motivation
│   ├── annotationSet.ts      # AnnotationSet + PublicationMeta
│   ├── api.ts                # 请求/响应类型
│   └── validation.ts         # zod schemas（可选）
```

---

## 十一、与现有文档的关系

| 文档 | 使用本类型定义 |
|------|--------------|
| `18-Web前端MVP方案.md` | React 组件 props 使用这些 interface |
| `20-数据模型实现.md` | Rust 结构体的 TS 等价物 |
| `30-标注渲染策略.md` | `AnnotationLayer.tsx` 接收 `Annotation` 类型 |
| `35-前端PDF集成.md` | `TextSelection` 转换为 `TextQuoteSelector` |
