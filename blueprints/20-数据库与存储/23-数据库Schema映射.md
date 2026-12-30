# 数据库 Schema 映射 — Rust 数据模型 → PostgreSQL

> **定位**：将 `20-数据模型实现.md` 中的 Rust 结构体映射到 `04-数据库设计.md` 的实际表结构。
> **核心原则**：**旁路（Sidecar）存储** — PDF 源文件永远不修改，所有标注数据存 PG JSONB。
> **更新日期**：2026-12-29（`55` D-44~D-50 二批收敛）
>
> **P0 / P1 边界（D-48）**：
> - **P0 表映射以 `04-数据库设计.md` 为准**：`users` → §1、`documents`（仅原始 PDF 元数据）→ §2、`progressions` → 本文 §六、`bookmarks` → `04` §5、`highlights` 最小高亮 → `04` §4A。P0 所有主键统一 `BIGSERIAL`/`BIGINT`。
> - 本文 §二/§三/§四/§五的 `annotations` W3C 完整模型（多选择器/18 类标注/调色板/SVG）以及 §七 `api_keys` 均为 **P1/P2 设计**，不得放进 P0 迁移。
> - 时间字段统一 `TIMESTAMPTZ`（`55` D-49）；禁止用 `VARCHAR` 存 ISO 时间或同步游标。

---

## 零、P0 最小映射（D-44/D-48，春节 P0）

| 领域对象 | P0 表 | 来源 | 说明 |
|----------|--------|------|------|
| User | `users` | `04` §1 | 认证与用户隔离，不建演示用户；P0 含 `is_active`/`token_version`（2026-12-30 JWT 撤销收敛） |
| Document | `documents` | `04` §2 | 原始 PDF 元数据：`storage_key`/`source_sha256`/`original_filename`/`mime_type`/`file_size`/`document_version` |
| Progression | `progressions` | 本文 §六 | Readium Locator 兼容；P0 单 Windows 客户端在线写入 |
| Bookmark | `bookmarks` | `04` §5 | 独立表，唯一书签入口；不使用 annotations 特例 |
| Highlight | `highlights` | `04` §4A | 最小定位契约（2026-12-30 收敛为多矩形）：`document_id/document_version/page_index(0-based)/selected_text/prefix_text/suffix_text/rects[]/annotation_content/created_at`；坐标契约见 `04` §4A |
| API Key | `api_keys` | 本文 §七 | **P1**，P0 只使用 JWT |
| W3C Annotation | `annotations` | 本文 §二 | **P1/P2**，不进 P0 baseline |

---

## 一、映射原则

1. **Rust 模型先行**：先在 `domain/`（原 `models/`）中定义 Serde 结构体（文档 20），再映射到 SQL
2. **JSONB 存复杂结构**：`Locator`、`Selector` 等嵌套结构存为 JSONB，应用层反序列化
3. **平面字段建索引**：`document_id`、`page_num`、`motivation` 等查询字段单独列
4. **W3C 兼容**：保留 `@context`、`id`(IRI)、`type` 等 W3C 必需字段

---

## 二、Annotation 表（增强版，P1/P2；不进 P0 baseline）

> 🔴 **P1/P2 设计（D-44/D-48）**：P0 使用 `04` §4A 的最小 `highlights` 表与独立 `bookmarks` 表。以下 W3C Web Annotation 表仅在 P1/P2 扩展批注时启用。

在 `04-数据库设计.md` 基础上，增加 W3C Web Annotation 字段：

```sql
CREATE TABLE annotations (
    id BIGSERIAL PRIMARY KEY,
    
    -- W3C Web Annotation 字段
    w3c_id VARCHAR(255) UNIQUE,               -- Annotation.id (IRI)
    w3c_context TEXT DEFAULT 'http://www.w3.org/ns/anno.jsonld',
    
    -- 关联
    document_id BIGINT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    
    -- 位置（简化为页码范围，用于快速查询）
    -- ⚠️ 排雷三十八回应：从单一 page_num 改为 page_num_range (int4range)
    -- 跨页高亮（如42页末→43页首）可通过 int4range 查询：
    --   WHERE page_num_range @> 43 → 找到所有覆盖第43页的标注
    -- 🟢 关键修复：EPUB 重排版标注没有物理页码概念，此字段应允许为 NULL
    page_num_range INT4RANGE,                 -- Postgres 范围类型，如 '[42,43]'
    
    -- 兼容旧查询（GIN 索引加速 @>）
    page_num_from INTEGER GENERATED ALWAYS AS (lower(page_num_range)) STORED,
    page_num_to   INTEGER GENERATED ALWAYS AS (upper(page_num_range)) STORED,
    
    -- === Locator 字段（Readium 通用位置） ===
    -- 对应 src/domain/locator.rs 的 Locator 结构体
    locator_href TEXT,                        -- Locator.href
    locator_type TEXT,                        -- Locator.type (MIME)
    locator_locations JSONB,                  -- Locator.locations (完整 JSON)
    locator_text JSONB,                       -- Locator.text (完整 JSON)
    
    -- === Selector 字段（W3C 选择器，支持多选择器冗余） ===
    -- 对应 src/domain/annotation.rs 的 SelectorList enum
    -- 支持单个或数组（多选择器冗余策略，详见文档 20）
    selector_type TEXT,                       -- "text_quote" | "fragment" | "css" | "xpath" | "range" | "text_position" | "progression"
    selector_data JSONB,                      -- 完整 Selector JSON（单个或数组）
    
    -- === Body 字段（用户笔记） ===
    text_body TEXT,                           -- TextualBody.value
    text_body_format VARCHAR(20) DEFAULT 'text/plain',  -- "text/plain" | "text/markdown" | "text/html"
    context TEXT,                             -- 标注位置上下文文本（创建时计算，不更新）
    
    -- 标注类型 + 样式
    annotation_type VARCHAR(20) NOT NULL,
    color VARCHAR(9) DEFAULT '#FFFF00',       -- 渲染快照：#RRGGBB 或 #RRGGBBAA
    color_semantic VARCHAR(32),               -- 语义名：important/question/...（检索以此为准，见 30 §2.3）
    opacity REAL DEFAULT 0.3,
    motivation VARCHAR(20) NOT NULL,

    -- 标注元数据
    tags TEXT[] DEFAULT '{}',                 -- 用户自定义标签
    contains_spoiler BOOLEAN DEFAULT false,    -- 剧透标记
    metadata JSONB DEFAULT '{}',               -- 应用特定扩展字段（extras）
    
    -- W3C 时间（统一 TIMESTAMPTZ，禁止用 VARCHAR 存 ISO 时间；D-49）
    created_iso TIMESTAMPTZ,                  -- 创建时间
    modified_iso TIMESTAMPTZ,                 -- 修改时间
    
    -- 同步字段（P1；见文档 24）
    device_id VARCHAR(64),
    is_deleted BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    version BIGINT NOT NULL DEFAULT 1,        -- D-49 乐观锁预留
    sync_version BIGINT                       -- D-49 增量游标预留（P1 启用）
);

CREATE INDEX idx_ann_doc_page ON annotations(document_id, page_num_from);  -- 🟢 关键修复：修复了原索引字段拼写错误
CREATE INDEX idx_ann_user ON annotations(user_id);
CREATE INDEX idx_ann_motivation ON annotations(motivation);
CREATE INDEX idx_ann_selector_type ON annotations(selector_type);
CREATE INDEX idx_ann_color_semantic ON annotations(user_id, color_semantic)
    WHERE color_semantic IS NOT NULL AND is_deleted = false;
```

### 2.1 调色板表 annotation_palettes（P1/P2）

> 🔴 P1/P2 设计（D-44/D-48），不进入 P0 baseline。
> 颜色语义与检索的完整方案见 `70-标注与同步/30-标注渲染策略.md` §2.3。

```sql
CREATE TABLE annotation_palettes (
    id          BIGSERIAL PRIMARY KEY,
    user_id     BIGINT REFERENCES users(id) ON DELETE CASCADE, -- NULL = 全局预设
    semantic    VARCHAR(32) NOT NULL,      -- important/question/vocabulary/...
    label       TEXT NOT NULL,             -- 可重命名的显示名
    hex         VARCHAR(9) NOT NULL,       -- #RRGGBB 或 #RRGGBBAA
    sort_order  INTEGER NOT NULL DEFAULT 0,
    is_enabled  BOOLEAN NOT NULL DEFAULT true,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, semantic)
);

-- PG 中 NULL 不参与 UNIQUE，全局预设需单独约束
CREATE UNIQUE INDEX uq_palette_global_semantic
    ON annotation_palettes(semantic) WHERE user_id IS NULL;
```

> 写入规则：服务端以 `color_semantic` 为准，同时把解析出的 `hex` 写入 `color`。渲染读 `color`，筛选/检索读 `color_semantic`。

---

## 三、Rust ↔ SQL 字段映射表（P1/P2 W3C Annotation）

### 3.1 Locator → 数据库字段

| Rust 字段 | 类型 | 数据库字段 | 说明 |
|-----------|------|-----------|------|
| `Locator.href` | String | `locator_href` | 资源路径 |
| `Locator.media_type` | String | `locator_type` | MIME 类型 |
| `Locator.title` | Option\<String\> | — | 可选，不存 |
| `Locator.locations` | Option\<Locations\> | `locator_locations` | JSONB |
| `Locator.text` | Option\<LocatorText\> | `locator_text` | JSONB |

### 3.2 Selector → 数据库字段

| Rust 字段 | 类型 | 数据库字段 | 说明 |
|-----------|------|-----------|------|
| `Selector::TextQuoteSelector` | TextQuoteSelector | `selector_type="text_quote"` | `selector_data` 存完整 JSON |
| `Selector::FragmentSelector` | FragmentSelector | `selector_type="fragment"` | 同上 |
| `Selector::CssSelector` | CssSelector | `selector_type="css"` | 同上 |
| `Selector::XPath` | XPathSelector | `selector_type="xpath"` | 同上 |
| `Selector::RangeSelector` | RangeSelector | `selector_type="range"` | 同上（Phase 2） |
| `Selector::TextPositionSelector` | TextPositionSelector | `selector_type="text_position"` | 同上 |
| `Selector::ProgressionSelector` | ProgressionSelector | `selector_type="progression"` | 同上 |
| `SelectorList::Multiple` | `Vec<Selector>` | `selector_type="multi"` | `selector_data` 存 JSON 数组 |

> **多选择器冗余策略**：同一标注可携带多种选择器（如 FragmentSelector + TextQuoteSelector），
> 提高跨平台兼容性。`selector_type="multi"` 时 `selector_data` 为 JSON 数组。
> 客户端按优先级使用：TextQuoteSelector > FragmentSelector > CssSelector > XPath。

### 3.3 Annotation → 数据库字段

| Rust 字段 | 类型 | 数据库字段 | 说明 |
|-----------|------|-----------|------|
| `Annotation.id` | String | `w3c_id` | W3C IRI |
| `Annotation.target` | AnnotationTarget | 分解存储 | source → page_num, selector → selector_data |
| `Annotation.body` | Option\<AnnotationBody\> | `text_body` + `text_body_format` | 展开存储 |
| `Annotation.motivation` | AnnotationMotivation | `motivation` | 字符串 |
| `Annotation.created` | String | `created_iso` | ISO 8601 |
| `Annotation.modified` | Option\<String\> | `modified_iso` | ISO 8601 |
| `Annotation.text_direction` | Option\<TextDirection\> | `metadata` JSONB | 国际化 |
| `Annotation.processing_language` | Option\<String\> | `metadata` JSONB | 国际化 |
| `Annotation.canonical` | Option\<String\> | `metadata` JSONB | 跨系统去重 |
| `Annotation.via` | Option\<String\> | `metadata` JSONB | 来源追溯 |
| `Annotation.tags` | Vec\<String\> | `tags` TEXT[] | 用户自定义标签 |
| 高亮语义名 | String | `color_semantic` | `important`/`question`…；检索以它为准 |
| 高亮渲染色 | String | `color` | hex 渲染快照，不作为语义身份 |
| `Annotation.contains_spoiler` | Option\<bool\> | `contains_spoiler` | 剧透标记 |
| `Annotation.motivation` | AnnotationMotivation | `motivation` | 字符串 |
| `Annotation.created` | String | `created_iso` | ISO 8601 |

### 3.4 AnnotationBody 变体完整映射

> MVP 阶段主要使用 `TextualBody`，但 W3C 规范还定义了 `Choice`、`ExternalBody`、`SpecificResource` 等变体。
> 以下给出所有变体的数据库映射规则，Phase 2 按需实现。

| Rust 变体 | 数据库 `text_body` | 数据库 `body_format` | `body_type`（新增字段） | 说明 |
|-----------|-------------------|---------------------|------------------------|------|
| `AnnotationBody::Textual(tb)` | `tb.value` | `tb.format` 或 `text/plain` | `textual` | MVP 核心，用户笔记 |
| `AnnotationBody::Iri(url)` | — | — | `external` | 外链 body，`metadata` 存 `{"bodyIri": "url"}` |
| `AnnotationBody::Choice(c)` | — | — | `choice` | Phase 2：多选一 body，`metadata` 存完整 Choice JSON |
| `AnnotationBody::SpecificResource(sr)` | — | — | `specific` | Phase 2：嵌套 SpecificResource 作为 body |
| `AnnotationBody::Video` | — | — | `video` | Phase 3：视频注释 |
| `AnnotationBody::Audio` | — | — | `audio` | Phase 3：音频注释 |
| `AnnotationBody::Image` | — | — | `image` | Phase 3：图片注释 |

> **说明**：
> - 原表结构中的 `text_body` + `text_body_format` 足以覆盖 `TextualBody` 场景（MVP 占比 >95%）。
> - 非文本 body 的变体信息统一存入 `metadata` JSONB 的 `body_type` + `body_data` 子字段。
> - 如果未来非文本 body 使用频率升高，可新增 `body_json JSONB` 列存储完整 body 结构。

#### body_type 与 metadata.body_data 的 JSON 结构示例

```json
// ExternalBody（外链）
{
  "bodyType": "external",
  "bodyData": {
    "id": "https://example.com/note.html",
    "format": "text/html",
    "language": "zh"
  }
}

// Choice（多选一）
{
  "bodyType": "choice",
  "bodyData": {
    "type": "Choice",
    "items": [
      {"type": "TextualBody", "value": "注释 A"},
      {"type": "TextualBody", "value": "注释 B"}
    ]
  }
}

// SpecificResource（嵌套资源）
{
  "bodyType": "specific",
  "bodyData": {
    "type": "SpecificResource",
    "source": "https://example.com/image.png",
    "selector": {"type": "FragmentSelector", "value": "xywh=10,20,100,50"}
  }
}
```

---

## 四、Rust 读写示例（P1/P2 W3C Annotation）

```rust
// 写入标注
async fn create_annotation(
    pool: &PgPool,
    anno: &Annotation,
    locator: &Locator,
    doc_id: i32,
    user_id: i32,
) -> Result<i32> {
    let page_num = locator.page_number().unwrap_or(1);
    
    sqlx::query!(
        r#"INSERT INTO annotations 
           (w3c_id, document_id, user_id, page_num,
            locator_href, locator_type, locator_locations, locator_text,
            selector_type, selector_data,
            text_body, body_format,
            annotation_type, motivation, created_iso)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)"#,
        anno.id,
        doc_id,
        user_id,
        page_num,
        locator.href,
        locator.media_type,
        serde_json::to_value(&locator.locations)?,
        serde_json::to_value(&locator.text)?,
        "text_quote",  // 根据实际 selector 类型
        serde_json::to_value(&anno.target)?,
        match &anno.body {
            Some(AnnotationBody::Textual(tb)) => Some(&tb.value),
            _ => None,
        },
        "text/plain",
        "highlight",
        format!("{:?}", anno.motivation).to_lowercase(),
        anno.created,
    )
    .execute(pool)
    .await?;
    
    Ok(1)
}

// 读取标注 → 还原为 Rust 结构体
async fn get_annotation(pool: &PgPool, id: i32) -> Result<(Annotation, Locator)> {
    let row = sqlx::query!(
        r#"SELECT w3c_id, w3c_context, locator_href, locator_type,
                  locator_locations, locator_text,
                  selector_data, text_body, motivation,
                  created_iso, modified_iso
           FROM annotations WHERE id = $1"#,
        id
    )
    .fetch_one(pool)
    .await?;
    
    // 从 JSONB 还原 Locator
    let locator = Locator {
        href: row.locator_href.unwrap_or_default(),
        media_type: row.locator_type.unwrap_or_default(),
        title: None,
        locations: serde_json::from_value(row.locator_locations.unwrap())?,
        text: serde_json::from_value(row.locator_text.unwrap())?,
    };
    
    // 从 JSONB 还原 Annotation
    let annotation = Annotation { ... };
    
    Ok((annotation, locator))
}
```

---

## 五、JSONB 存储示例（P1/P2 W3C Annotation）

### locator_locations 字段

```json
{
  "fragments": ["page=42"],
  "progression": 0.65,
  "position": 42,
  "total_progression": 0.65
}
```

### locator_text 字段

```json
{
  "before": "这是前文",
  "highlight": "高亮的文本内容",
  "after": "这是后文"
}
```

### selector_data 字段（TextQuoteSelector）

```json
{
  "type": "TextQuoteSelector",
  "exact": "高亮的文本内容",
  "prefix": "这是前文",
  "suffix": "这是后文"
}
```

### selector_data 字段（多选择器冗余 — selector_type="multi"）

```json
[
  {
    "type": "FragmentSelector",
    "value": "page=42&xywh=120,340,180,15",
    "conformsTo": "http://tools.ietf.org/rfc/rfc3778"
  },
  {
    "type": "TextQuoteSelector",
    "exact": "高亮的文本内容",
    "prefix": "这是前文",
    "suffix": "这是后文"
  }
]
```

### metadata 字段（扩展数据）

```json
{
  "textDirection": "ltr",
  "processingLanguage": "zh",
  "canonical": "urn:uuid:cross-system-id",
  "via": "urn:uuid:source-annotation-id"
}
```

---

## 六、progressions 表（P0，Readium Locator 兼容，替代旧 reading_progress）

> **更新说明**：`reading_progress` 已升级为 `progressions`，支持 Readium Locator 模型和每设备多进度。参考 `28-EPUB进度容错算法.md` 和 `20-数据模型实现.md`。
> **P0 口径（D-48/D-49）**：主键统一 `BIGSERIAL`/`BIGINT`；P0 单 Windows 客户端在线写服务端，`device_id` 字段保留；`version`/`sync_version` 为 D-49 预留。

```sql
CREATE TABLE progressions (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    document_id BIGINT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,

    -- === Locator 字段（Readium 通用位置）===
    -- 对应 Rust Locator 序列化（目录以 79 为准：src/base/ + src/features/book/）
    locator_json JSONB NOT NULL,              -- 完整 Locator JSON
    locator_href TEXT,                        -- Locator.href（冗余，加速查询）

    -- === 进度摘要（从 locator_json 提取，避免频繁解析 JSONB）===
    page_num INTEGER,                         -- PDF 页码 / EPUB 章节序号
    total_progression REAL,                   -- 整书进度 0.0 ~ 1.0
    completed BOOLEAN DEFAULT false,          -- 是否已读完

    -- === 设备信息（与 24-同步策略对齐.md 对应）===
    device_id VARCHAR(64),                    -- 设备唯一 ID（KOReader UUID 等）
    device_name VARCHAR(100),                 -- 人类可读设备名

    -- === 时间戳/并发预留（D-49） ===
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    version BIGINT NOT NULL DEFAULT 1,        -- 乐观锁预留
    sync_version BIGINT,                      -- 增量游标预留（P1 启用）

    -- 同一用户同一文档同一设备只能有一条进度
    UNIQUE(user_id, document_id, device_id)
);

CREATE INDEX idx_progressions_user_doc ON progressions(user_id, document_id);
CREATE INDEX idx_progressions_device ON progressions(device_id);
```

### 6.1 Rust ↔ SQL 映射

| Rust 字段 | 类型 | 数据库字段 | 说明 |
|-----------|------|-----------|------|
| `ProgressionRow.locator_json` | serde_json::Value | `locator_json` | 完整 Locator 序列化 |
| `ProgressionRow.locator_href` | String | `locator_href` | 资源路径（冗余索引） |
| `ProgressionRow.page_num` | i32 | `page_num` | 页码/章节（冗余索引） |
| `ProgressionRow.total_progression` | Option<f64> | `total_progression` | 0.0 ~ 1.0 |
| `ProgressionRow.completed` | bool | `completed` | 读完标记 |
| `ProgressionRow.device_id` | Option<String> | `device_id` | 设备追踪 |
| `ProgressionRow.device_name` | Option<String> | `device_name` | 设备名称 |
| `ProgressionRow.updated_at` | DateTime<Utc> | `updated_at` | 时间戳（仅 LWW/展示，不作同步游标） |
| `ProgressionRow.version` | i64 | `version` | D-49 乐观锁预留 |
| `ProgressionRow.sync_version` | Option<i64> | `sync_version` | D-49 增量游标预留（P1） |

### 6.2 与旧 reading_progress 的区别

| | 旧 `reading_progress` | 新 `progressions` |
|---|:---:|:---:|
| 每设备进度 | ❌ 单条（覆盖） | ✅ 多 device_id |
| Locator JSONB | ❌ 无 | ✅ 完整 Locator |
| 跨格式兼容 | ❌ PDF/EPUB 分开 | ✅ Locator 统一 |
| 容错恢复 | ❌ 无 | ✅ 28-EPUB进度容错算法 |
| KOReader 兼容 | ❌ 无 | ✅ device_id 匹配 |

### 6.3 从 progressions 还原 Locator

```rust
// 目录按 79：例如 src/features/book/ 或 repository 层；P0 单用户/单设备在线读取

async fn get_progression(
    pool: &PgPool,
    user_id: i64,
    document_id: i64,
    device_id: Option<&str>,
) -> Result<Option<Locator>> {
    let row = sqlx::query!(
        r#"SELECT locator_json FROM progressions
           WHERE user_id = $1 AND document_id = $2
             AND ($3::text IS NULL OR device_id = $3)
           ORDER BY updated_at DESC
           LIMIT 1"#,
        user_id, document_id, device_id
    )
    .fetch_optional(pool)
    .await?;

    match row {
        Some(r) => {
            let locator: Locator = serde_json::from_value(r.locator_json)?;
            Ok(Some(locator))
        }
        None => Ok(None),
    }
}
```

---

## 七、api_keys 表（P1 可选；与 31-APIKey管理.md 对齐）

> 🔴 **P1 可选（D-48）**：P0 认证使用 JWT，不建本表；随 API Key / OPDS / KOReader 功能启用。

```sql
CREATE TABLE api_keys (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,

    -- === Key 内容（明文只展示一次）===
    key_hash VARCHAR(64) NOT NULL,            -- SHA256(明文) → 64 字符
    key_prefix VARCHAR(8) NOT NULL,           -- 明文前 8 字符（UI 展示用）

    -- === 元数据 ===
    name VARCHAR(100) NOT NULL,               -- 用户命名（如"我的 KOReader"）
    is_active BOOLEAN DEFAULT true,           -- 软删除（撤销 = false）
    expires_at TIMESTAMPTZ,                   -- NULL = 永不过期

    -- === 审计 ===
    last_used_at TIMESTAMPTZ,                 -- 最后使用时间
    last_used_ip INET,                        -- 最后使用 IP

    -- === 时间戳 ===
    created_at TIMESTAMPTZ DEFAULT NOW(),

    -- 索引
    UNIQUE(key_hash)
);

CREATE INDEX idx_api_keys_user ON api_keys(user_id);
CREATE INDEX idx_api_keys_active ON api_keys(user_id, is_active);
```

### 7.1 Rust ↔ SQL 映射

| Rust 字段 | 类型 | 数据库字段 | 说明 |
|-----------|------|-----------|------|
| `ApiKey.id` | i64 | `id` | |
| `ApiKey.user_id` | i64 | `user_id` | |
| `ApiKey.key_hash` | String | `key_hash` | SHA256 哈希 |
| `ApiKey.key_prefix` | String | `key_prefix` | 明文前缀 |
| `ApiKey.name` | String | `name` | 用户命名 |
| `ApiKey.is_active` | bool | `is_active` | 是否有效 |
| `ApiKey.expires_at` | Option<DateTime<Utc>> | `expires_at` | 过期时间 |
| `ApiKey.last_used_at` | Option<DateTime<Utc>> | `last_used_at` | |
| `ApiKey.last_used_ip` | Option<String> | `last_used_ip` | |
| `ApiKey.created_at` | DateTime<Utc> | `created_at` | |

### 7.2 验证流程（中间件层）

```rust
// src/middleware/auth.rs

/// 通过 API Key 鉴权
async fn authenticate_api_key(
    pool: &PgPool,
    header_value: &str,
) -> Result<UserContext, AuthError> {
    // 1. 计算 SHA256
    let hash = sha2::Sha256::digest(header_value);
    let hash_str = format!("{:x}", hash);

    // 2. 查数据库
    let row = sqlx::query!(
        r#"SELECT user_id, is_active, expires_at FROM api_keys
           WHERE key_hash = $1"#,
        hash_str
    )
    .fetch_optional(pool)
    .await?;

    let row = row.ok_or(AuthError::InvalidApiKey)?;

    // 3. 检查是否撤销
    if !row.is_active {
        return Err(AuthError::RevokedApiKey);
    }

    // 4. 检查是否过期
    if let Some(expires) = row.expires_at {
        if Utc::now() > expires {
            return Err(AuthError::ExpiredApiKey);
        }
    }

    // 5. 更新最后使用时间（异步，不阻塞请求；失败显式记录，不影响认证结果）
    if let Err(e) = sqlx::query!(
        "UPDATE api_keys SET last_used_at = NOW() WHERE key_hash = $1",
        hash_str
    )
    .execute(pool)
    .await
    {
        tracing::debug!(error = %e, "api_key_last_used_update_failed");
    }

    Ok(UserContext { user_id: row.user_id })
}
```
