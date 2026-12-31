# Book Server API 规范 v1 — 对外发布标准

> **定位**：本文档是对外发布的 REST API 设计参考。
> **P0 / P1 边界（2026-12-29，`55` D-44/D-49）**：
> - **P0 使用 `78` §2 的最小 REST API**：认证登录、书库（文档列表/详情/删除）、原始 PDF 上传、阅读进度、书签、最小高亮（`04` §4A，`rects[]` 多矩形，`55` D-56）。错误体统一 RFC 9457 `application/problem+json`（`43`）。
> - 本文的 W3C Web Annotation 完整模型、`/sync/annotations` 增量同步（`since_version` 游标/分页/`410`）、OPDS Progression、KOReader/Kobo/WebDAV 兼容层均为 **P1/P2 设计**，不进入春节 P0 验收。
> - **禁止**把 `modified`/ISO8601 时间戳作为同步游标；P1 增量游标只用服务端 `sync_version`（D-49）。
> - P0 认证：JWT HS256（24h，不建 Redis 黑名单）+ P1 API Key；Session Token/Redis 描述已废弃（D-04）。
> **核心标准**：**W3C Web Annotation** + **OPDS Progression 草案**。前者定义标注/高亮/书签的数据模型，后者定义阅读进度的交换格式。
> **辅助实现**：Readium Locator 用于内部位置定位（被 W3C Annotation 的 `target` 和 OPDS Progression 的 `_yunge.locator` 可选扩展引用），开发者无需直接操作 Locator 结构。
> **版本**：`v1`（`/api/v1/` 前缀）
> **✅ 正文搜索接口（P1/P2；HTTP 方法待定）**：`/api/v1/search` 的检索能力已由 `71` S-A~S-E 定案（实例级三模式 `native`/`pgroonga_full`/`external`，offset/limit 分页）；契约见 `60` v7.5（`external` 按 `55` D-63 暂缓启用）。**搜索不进入春节 P0**（D-44）。**HTTP 方法未冻结**：`07-API接口定义.md` 写 `GET /api/v1/search`，本文此前写 `POST /api/v1/search`，`71` L620 记为路径待定；实施前由维护者确认唯一方法并同步 `07`/`41`/`71`，不得擅自选择。
> **参考基准**：
> - [w3c/web-annotation](https://github.com/w3c/web-annotation) `model/wd/index.html` — W3C Web Annotation 规范
> - [opds-community/drafts](https://github.com/opds-community/drafts.git) `opds-progression-1.0.md` — OPDS Progression 草案
> - [readium/architecture](https://github.com/readium/architecture) `models/locators/` — Readium Locator 规范
> - [gotson/komga](https://github.com/gotson/komga) `komga/src/main/kotlin/org/gotson/komga/interfaces/api/kosync/` — KOReader Sync 参考实现
> - [koreader/koreader-sync-server](https://github.com/koreader/koreader-sync-server) `syncs_controller.lua` — KOReader 官方同步协议
> - [BigBlueHat/annotator-pouchdb](https://github.com/BigBlueHat/annotator-pouchdb) `index.js` — PouchDB 离线标注 + CouchDB 同步模式参考
> **更新日期**：2026-12-29（增补 P0/P1 边界、RFC 9457、JWT 认证）；2026-12-31（P2-02：明确 OPDS Progression 对外 JSON 不含顶层 `completed`，完成状态由 `progression` 表达；区分协议字段、输入/输出 DTO 与内部状态；B2：按 OPDS Progression 1.0 明确 `device.id` 必填 URI、`device.name` 必填、`progression` 范围 0–1）

---

## 一、为什么选择这套 API 方案？

### 1.1 三大标准的关系

本 API 基于**两个主导标准** + **一个辅助实现**：

```
┌─────────────────────────────────────────────────────────────┐
│                    对外 API 标准层                           │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  ┌─────────────────────┐    ┌─────────────────────────────┐│
│  │ W3C Web Annotation  │    │ OPDS Progression 草案        ││
│  │                     │    │                             ││
│  │ • 标注 (Annotation) │    │ • 阅读进度 (Progression)    ││
│  │ • 高亮 (Highlight)  │    │ • 设备追踪 (Device)         ││
│  │ • 书签 (Bookmark)   │    │ • 完成度 (progression)      ││
│  │ • 笔记 (Note)       │    │                             ││
│  │                     │    │                             ││
│  │ GET/POST /sync/     │    │ PUT/GET /progression/       ││
│  │     annotations     │    │                             ││
│  └─────────────────────┘    └─────────────────────────────┘│
│           │                            │                    │
│           └────────────┬───────────────┘                    │
│                        ▼                                    │
│           ┌─────────────────────────┐                      │
│           │  Readium Locator（辅助） │                      │
│           │                         │                      │
│           │ • 被 W3C Annotation 的  │                      │
│           │   target.selector 引用  │                      │
│           │ • 被 OPDS Progression   │                      │
│           │   的 locator 字段引用   │                      │
│           │                         │                      │
│           │ 开发者通常不直接操作，   │                      │
│           │ 而是使用上层标准字段    │                      │
│           └─────────────────────────┘                      │
│                                                             │
├─────────────────────────────────────────────────────────────┤
│                    兼容层（对内实现）                         │
│  ├── KOReader Sync — /koreader-sync/*                      │
│  ├── Kobo Sync     — /kobo/{key}/v1/*                      │
│  └── WebDAV        — /webdav/*                             │
└─────────────────────────────────────────────────────────────┘
```

**为什么这样分层？**

| 标准 | 负责什么 | 为什么不直接用 Readium Locator 替代 |
|------|---------|----------------------------------|
| **W3C Web Annotation** | 标注/高亮/书签/笔记的**完整数据模型** | Locator 只是位置，Annotation 还包含 body（笔记）、motivation（动机）、creator（作者）等 |
| **OPDS Progression** | 阅读进度的**交换格式** | Locator 无设备追踪、无 modified 时间戳，完成状态也需通过 OPDS Progression 的 progression 表达，不适合同步协议 |
| **Readium Locator** | **位置定位的通用语言** | 被 W3C Annotation 和 OPDS Progression 内部引用，开发者通常不直接操作 |

### 1.2 与主流方案的对比

| 方案 | 代表项目 | 优点 | 缺点 | 本项目选择 |
|------|---------|------|------|-----------|
| **CouchDB/PouchDB 协议** | annotator-pouchdb | 双向同步、离线优先、冲突自动合并 | 客户端必须用 PouchDB；服务端需模拟完整 CouchDB 协议（_id/_rev/附件/设计文档）；复杂度高 | ❌ **不采用** |
| **KOReader Sync Protocol** | koreader-sync-server | 轻量、KOReader 原生支持 | 只支持进度（不支持高亮/注释）；文档标识用 MD5（不安全）；无标准格式 | 🟡 **兼容层** |
| **Kobo Sync Protocol** | Calibre-Web | Kobo 设备原生支持 | 封闭协议需逆向；只支持 Kobo 设备；标注能力弱 | 🟡 **兼容层** |
| **WebDAV 文件同步** | 静读天下/KyBook | 通用、任何阅读器都支持 | 不同阅读器格式不互通；只能同步进度文件；无法同步结构化标注 | 🟡 **兼容层** |
| **OPDS Progression 草案** | OPDS 社区 | 官方标准方向、自动发现、设备追踪 | 仍在草案阶段；只定义进度格式，无标注/高亮 | ✅ **进度同步标准** |
| **W3C Web Annotation** | Thorium Reader / Komga | **开放标准**、业界共识、可跨系统互操作、支持高亮/注释/书签 | 需自行设计同步协议（增量/冲突/设备追踪） | ✅ **标注同步标准** |

### 1.3 本方案的核心优势

**五大优势**：

1. **开放标准，无供应商锁定**
   - W3C Web Annotation 是 W3C 推荐标准，Thorium Reader、Readium Toolkit、Komga 都在使用
   - OPDS Progression 是 OPDS 社区推进的官方草案，有自动发现机制
   - 客户端退出成本低：数据是标准 JSON-LD，可随时导出到其他系统

2. **任何 HTTP 客户端都能接入**
   - 不需要 PouchDB、不需要专用 SDK、不需要 CouchDB 协议知识
   - 一个 `curl` 命令就能同步：
     ```bash
     curl -H "Authorization: Bearer $TOKEN" \
          "https://api.example.com/api/v1/sync/annotations?since_version=1024"
     ```

3. **增量同步极简（P1/P2）**
   - 只有一个参数：`?since_version={server_version}`
   - 服务端返回该时间后所有变更（创建/修改/删除）
   - 无 SyncToken、无 continuation token、无 cursor；`sync_version` 是服务端单调序列游标（D-49），不是业务版本号 `_rev`
   - 适合移动端的弱网环境（请求简单、响应可缓存）

4. **冲突解决透明**
   - LWW（Last Write Wins）+ 设备优先
   - 规则简单到可以写在一张卡片上：
     - 同设备？直接覆盖
     - 删除标记？永远赢
     - 时间戳新？接受
     - 时间戳旧？返回 409，客户端决定

5. **渐进兼容第三方阅读器**
   - KOReader 用户：进度走 `/koreader-sync/*`，标注走核心 API
   - Kobo 用户：进度+书签走 `/kobo/*`，标注走核心 API
   - 自研客户端：全部走核心 API
   - 所有数据最终统一存储在 PostgreSQL，跨设备互通

---

## 二、标准数据格式

### 2.1 W3C Web Annotation（标注/高亮/书签）

**规范**：https://www.w3.org/TR/annotation-model/

```json
{
  "@context": "http://www.w3.org/ns/anno.jsonld",
  "type": "Annotation",
  "id": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
  "created": "2026-07-14T10:00:00Z",
  "modified": "2026-07-14T10:30:00Z",
  "motivation": "highlighting",
  "target": {
    "source": "/api/v1/documents/101",
    "selector": [
      {
        "type": "FragmentSelector",
        "value": "page=42&viewrect=120,340,180,15",
        "conformsTo": "http://tools.ietf.org/rfc/rfc3778"
      },
      {
        "type": "TextQuoteSelector",
        "exact": "加速比 = 1/((1-α) + α/k)",
        "prefix": "Amdahl 定律：",
        "suffix": "，其中 α 为串行比例"
      }
    ]
  },
  "body": {
    "type": "TextualBody",
    "value": "考试重点",
    "format": "text/plain"
  },
  "creator": {
    "id": "urn:uuid:device-pixel8-abc123",
    "type": "Person",
    "name": "Alice"
  }
}
```

**关键字段说明**：

| 字段 | 必需 | 说明 |
|------|:---:|------|
| `@context` | ✅ | 固定 `"http://www.w3.org/ns/anno.jsonld"` |
| `type` | ✅ | 固定 `"Annotation"` |
| `id` | ✅ | IRI 格式，建议 `urn:uuid:{uuid}` |
| `motivation` | ✅ | `highlighting`/`bookmarking`/`commenting`/... |
| `target` | ✅ | 被标注的位置（含 `source` + `selector`） |
| `body` | 🟡 | 用户笔记（`TextualBody`），高亮可无 |
| `created` | ✅ | ISO 8601 创建时间 |
| `modified` | 🟡 | ISO 8601 修改时间（**LWW 冲突依据**） |
| `creator` | 🟡 | 创建者信息，`creator.id` = 设备 ID |
| `canonical` | 🟡 | 跨系统去重 IRI |
| `via` | 🟡 | 来源标注 IRI |

### 2.2 OPDS Progression 草案（阅读进度）

**规范**：https://drafts.opds.io/opds-progression-1.0

> **设计原则**：OPDS Progression 是比 Readium Locator 更适合**同步交换**的格式。
> 它在 Locator 基础上精简为 5 个顶层字段，并增加 `device` 追踪与 `modified` 时间戳。
>
> 🔴 **字段边界（必须严格遵守）**：`opds-progression-1.0` 草案只有
> `title / modified / device / progression / references` **这 5 个顶层字段**。
> Readium Locator 是服务端**内部实现细节**（用于精确定位到段落/分片），
> **不得**以 `locator` 名义出现在顶层，否则严格校验的客户端会直接拒绝；
> 若需要交换内部定位信息，统一放进下文的 `_yunge` 扩展对象（带前缀，可被忽略）。

```json
{
  "title": "第 3 章 - 程序的机器级表示",
  "modified": "2026-07-14T12:00:00Z",
  "device": {
    "id": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
    "name": "Pixel 8"
  },
  "progression": 0.345,
  "references": [
    "chapter3.xhtml#section2",
    "#page=187"
  ]
}
```

**关键字段说明**：

| 字段 | 必需 | 说明 |
|------|:---:|------|
| `title` | 🟡 | 当前阅读位置的章节标题（用于上下文显示） |
| `modified` | ✅ | ISO 8601 修改时间（**LWW 冲突依据**） |
| `device.id` | ✅ | 必填；设备唯一标识，必须是合法 URI（如 `urn:uuid:...` 或 `https://...`） |
| `device.name` | ✅ | 必填；人类可读设备名（String，不可省略/为 null） |
| `progression` | ✅ | 必填；整书进度 0.0 ~ 1.0（0–1 范围校验，越界拒绝） |
| `references` | 🟡 | 精确位置引用数组（URI 片段或页码） |

> 🔴 **标准字段校验（OPDS Progression 1.0）**：`device.id` 必填且必须通过 URI 校验；`device.name` 必填字符串；`progression` 必填且必须在 0.0–1.0（含边界 0 和 1）范围内，非数值/越界/缺失须显式拒绝；`modified` 必填 ISO 8601；`title`、`references` 可选。校验不得静默截断、补默认值或忽略非法字段；`_yunge` 仅为私有可选扩展，不改变标准字段的必填性与校验规则；相关 DTO/验收见 §8。

> 🔴 **`completed` 与 DTO 边界（2026-12-31，P2-02 维护者决定）**：
> - **OPDS 对外协议字段**：仅 `title / modified / device / progression / references` 这 5 个顶层字段；**对外 JSON 不得包含顶层 `completed`**，不新增非标准顶层字段。
> - **完成状态**：通过 `progression` 表达（调用方据 `progression` 判断），`completed` 不是草案字段，也不是本服务对外字段。
> - **输入 DTO / 输出 DTO**：PUT 请求体与 GET 响应字段不同才拆分——PUT 无 `title`/`modified`（服务端维护），可带 `_yunge` 可选扩展；GET 按标准 5 字段输出（见 §8 的 DTO 示例）。只有在字段或校验规则实际不同时才拆分；若字段与校验一致则复用同一 DTO，不为抽象而额外增加结构体。
> - **内部业务状态**：内部如需独立完成状态（如数据库 `progressions.completed` / 内部 `ProgressionRow.completed`）或内部 Locator，属于内部状态，不属于对外协议字段，不得通过普通 Serde 序列化带入对外 JSON（序列化验收见 §8）。

**进度同步请求体**（PUT `/api/v1/progression/{doc_id}`；本文档统一用 OpenAPI 风格
`{param}` 描述路径，Rust 侧 Axum 0.7 代码必须写成 `:doc_id`）：

```json
{
  "progression": 0.345,
  "references": ["chapter3.xhtml#section2"],
  "device": {
    "id": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
    "name": "Pixel 8"
  },
  "_yunge": {
    "locator": {
      "href": "chapter3.xhtml",
      "type": "application/xhtml+xml",
      "locations": {
        "fragments": ["#section2"],
        "progression": 0.35,
        "position": 3
      }
    }
  }
}
```

> `_yunge` 是本服务的**可选扩展命名空间**：标准客户端忽略它仍可正常工作；
> 云阁自己的 Web/Flutter 客户端提交它以获得像素级恢复精度。
> 服务端持久化保存它，但**回传时的顶层仍是标准 5 字段**。

### 2.3 Readium Locator（位置定位）

**规范**：https://readium.org/architecture/models/locators/

> **定位**：Locator 是**底层位置语言**，被 W3C Web Annotation 的 `target.selector` 和 OPDS Progression 的 `_yunge.locator` 可选扩展引用。
>
> **开发者通常不需要直接构造 Locator**——W3C Annotation 的 `FragmentSelector` 或 OPDS Progression 的 `references` 已足够表达位置。Locator 在服务端内部用于标准化存储和跨格式转换。

```json
{
  "href": "page_042.pdf",
  "type": "application/pdf",
  "locations": {
    "fragments": ["page=42"],
    "progression": 0.21,
    "position": 42,
    "totalProgression": 0.21
  },
  "text": {
    "before": "前文内容...",
    "highlight": "当前页首行",
    "after": "后文内容..."
  }
}
```

### 2.4 软删除标记

W3C 规范无内置删除机制。本项目采用**软删除**：

```json
{
  "@context": "http://www.w3.org/ns/anno.jsonld",
  "type": "Annotation",
  "id": "urn:uuid:anno-001",
  "motivation": "highlighting",
  "target": { "source": "/api/v1/documents/101", "selector": [...] },
  "modified": "2026-07-14T12:00:00Z",
  "metadata": {
    "deleted": true
  }
}
```

- `metadata.deleted: true` 表示该标注已被删除
- 增量同步时仍返回该记录（让客户端知道要删除本地副本）
- 服务端 30 天后物理清理（可配置）

---

## 三、增量同步 API（P1/P2；P0 不使用本节）

### 3.1 拉取变更（Pull）

```
GET /api/v1/sync/annotations?document_id={doc_id}&since_version=1024&limit=200
```

**参数**：

| 参数 | 类型 | 必需 | 说明 |
|------|------|:---:|------|
| `since_version` | int64 | ✅ | 服务端单调序列号水位（🔴 **不是** ISO 8601，见 `55` D-11） |
| `document_id` | int | 🟡 | 限定某文档，不传则返回全部 |
| `include_deleted` | bool | 🟡 | 是否包含软删除记录（默认 true） |
| `limit` | int | 🟡 | 每页条数（默认 200，硬上限 500；超限返回 `400`） |

**响应**：

```json
{
  "items": [
    { /* Annotation 1 */ },
    { /* Annotation 2（软删除）*/ }
  ],
  "latest_version": 1056,
  "has_more": true,
  "min_available_version": 800,
  "server_time": "2026-11-23T10:00:00Z"
}
```

| 字段 | 说明 |
|------|------|
| `items` | 本页记录，按 `sync_version ASC` 排序 |
| `latest_version` | 本页内最大 `sync_version`，用作下次 `since_version` |
| `has_more` | 是否还有下一页；为 `true` 时必须继续拉取 |
| `min_available_version` | 服务端仍能提供的最小游标；客户端 cursor 低于它 → `410 Gone` |
| `server_time` | 仅供诊断与日志，**不得**当作游标 |

**客户端策略**：
1. 记录本次响应的 `latest_version`，作为下次 `since_version`
2. 循环拉取直到 `has_more=false`；**不得**跳过中间页直接跳到最新水位
3. 处理 `items` 中的每条记录：
   - 有 `metadata.deleted=true` → 删除本地副本
   - 无 `metadata.deleted` → 创建或更新本地副本（以 `id` 为主键）
4. 只有整批**落库成功**后才持久化 `latest_version`（见 `24` §二-B 不变量 2）

**游标过期（`410 Gone`，RFC 9457；P1/P2）**：

```http
HTTP/1.1 410 Gone
Content-Type: application/problem+json
```

```json
{
  "type": "https://yunge.example/problems/sync-cursor-expired",
  "title": "Sync cursor expired",
  "status": 410,
  "detail": "游标早于服务端保留窗口，请全量重拉",
  "min_available_version": 800
}
```

> 旧错误体 `{"error":...,"message":...}` 已废弃（`43` RFC 9457）；扩展字段可随问题体并列。

客户端必须：清空该 dataset 的 cursor → **保留 outbox** → `since_version=0` 全量重拉 → 重放 outbox → 保存新 cursor。
详见 `24-同步策略对齐.md` §二-B.5。

### 3.2 推送变更（Push）

```
POST /api/v1/sync/annotations
```

**请求体**：

```json
{
  "annotations": [
    { /* Annotation A（客户端新建）*/ },
    { /* Annotation B（客户端修改）*/ },
    { /* Annotation C（客户端删除，metadata.deleted=true）*/ }
  ]
}
```

**响应**：

```json
{
  "accepted": ["urn:uuid:anno-a", "urn:uuid:anno-c"],
  "rejected": [
    {
      "id": "urn:uuid:anno-b",
      "reason": "older_than_existing",
      "hint": "服务器上的版本更新（modified: 2026-07-14T11:00:00Z > 你的 2026-07-14T10:00:00Z）"
    }
  ]
}
```

**客户端处理被拒绝**：
- `older_than_existing` → 放弃本地修改，拉取服务器版本覆盖本地
- `invalid_format` → 修复格式后重试
- `document_not_found` → 文档可能已被删除

### 3.3 阅读进度同步（OPDS Progression 格式）

```
PUT /api/v1/progression/{document_id}
GET /api/v1/progression/{document_id}
GET /api/v1/progression/{document_id}?device_id={device_id}
```

**PUT 请求体**（OPDS Progression 格式）：

```json
{
  "progression": 0.345,
  "references": ["chapter3.xhtml#section2"],
  "device": {
    "id": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
    "name": "Pixel 8"
  },
  "_yunge": {
    "locator": {
      "href": "chapter3.xhtml",
      "type": "application/xhtml+xml",
      "locations": {
        "fragments": ["#section2"],
        "progression": 0.35,
        "position": 3
      }
    }
  }
}
```

**GET 响应**（严格遵循标准 5 字段；完成状态通过 `progression` 表达（例如调用方按 `progression >= 0.99` 判断）；`completed` 不是草案字段，也不是本服务对外字段，不得作为顶层输出）：

```json
{
  "progression": 0.345,
  "references": ["chapter3.xhtml#section2"],
  "device": {
    "id": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
    "name": "Pixel 8"
  },
  "modified": "2026-07-14T12:00:00Z"
}
```

**多设备进度**：同一用户同一文档，不同 `device_id` 各自保存独立进度。客户端可列出所有设备进度：

```
GET /api/v1/progression/{document_id}/all
```

---

## 四、冲突解决规范

### 4.1 规则（按优先级排序）

```
规则1: 同设备 → 直接覆盖（incoming.device_id == existing.device_id）
规则2: 删除优先（is_deleted=true 时，覆盖所有本地版本）
规则3: 最后修改者获胜（incoming.modified > existing.modified 时接受）
规则4: 旧于已存 → 拒绝（incoming.modified <= existing.modified 时返回 409）
```

### 4.2 为什么不用 `_rev` 版本号？（历史 P1 讨论；D-49 已预留 version/sync_version）

> **P0/P1 修正（D-49）**：P0 不做多设备冲突引擎；字段预留 `sync_version`（增量游标）与 `version`（乐观锁）。下列对比只说明“不模拟 PouchDB `_rev`”，不代表永远不维护版本字段。

| | 版本号（_rev） | LWW（modified 时间戳） |
|---|:---:|:---:|
| 服务端复杂度 | 高（需维护递增版本、处理并发） | 低（只比较时间戳） |
| 客户端复杂度 | 中（需处理冲突、合并） | 低（时间不对就放弃） |
| 离线场景 | 复杂（离线期间版本号可能分叉） | 简单（时间戳天然单调） |
| 多设备冲突 | 需人工干预或自动合并算法 | 自动解决（时间新的赢） |
| 调试难度 | 难（需追踪版本链） | 易（看谁的时间戳新） |

> **适用场景**：个人书库（日活 <50），冲突概率极低。LWW 足够（P1 演进参考）。
> **不适用场景**：多人协作编辑同一文档（如 Google Docs），此时需要 OT/CRDT（P2 远期）。

### 4.3 客户端应对冲突

```typescript
// 伪代码
async function syncAnnotation(localAnno: Annotation) {
  const response = await fetch('/api/v1/sync/annotations', {
    method: 'POST',
    body: JSON.stringify({ annotations: [localAnno] })
  });

  const result = await response.json();

  if (result.rejected.find(r => r.id === localAnno.id)) {
    // 被拒绝 → 拉取服务器版本覆盖本地
    const serverVersion = await fetch(`/api/v1/annotations/${localAnno.id}`);
    await db.annotations.put(await serverVersion.json());
    showToast('该标注已被其他设备更新，已同步最新版本');
  }
}
```

---

## 五、认证

> **P0 口径（`55` D-04）**：JWT HS256（有效期 24h）+ P1 API Key；**不引入 Redis 登录态/黑名单**。旧 Session Token + Redis 方案已废弃。

### 5.1 方式一：JWT Access Token（P0；Web/Flutter）

```
Authorization: Bearer {jwt}
```

- 通过 `POST /api/v1/auth/login` 获取
- HS256 签名，有效期 24 小时；不以 Redis 维护黑名单
- 生产环境缺少高熵 JWT 密钥时服务直接启动失败（D-48）

### 5.2 方式二：API Key（P1，推荐用于第三方阅读器/脚本）

```
Authorization: Bearer {api_key}
```

- 通过 Web 界面创建，明文只展示一次
- 服务端只存 SHA256 哈希，不可逆
- 支持命名、过期时间、撤销
- 详见 `31-APIKey管理.md`

### 5.3 方式三：URL 路径嵌入（Kobo 兼容）

```
/kobo/{api_key}/v1/library/sync
```

- Kobo 设备固件不支持自定义 Header
- API Key 嵌入 URL 路径

---

## 六、第三方阅读器兼容端点

### 6.1 KOReader Sync Protocol

| 端点 | 方法 | 说明 |
|------|------|------|
| `/koreader/syncs/progress/{document_hash}` | POST | 上报进度 |
| `/koreader/syncs/progress/{document_hash}` | GET | 拉取进度 |
| `/koreader/users/auth` | GET | 认证（X-Auth-User + X-Auth-Key） |

**限制**：只同步进度（percentage + page），不同步高亮/注释。
KOReader 的高亮/注释需通过**核心 W3C API**手动导出/导入。

### 6.2 Kobo Sync Protocol

| 端点 | 方法 | 说明 |
|------|------|------|
| `/kobo/{api_key}/v1/initialization` | GET | 设备初始化 |
| `/kobo/{api_key}/v1/library/sync` | GET | 增量同步（SyncToken 分页） |
| `/kobo/{api_key}/v1/library/{book_id}/state` | PUT | 上传阅读状态 |
| `/kobo/{api_key}/v1/annotations` | GET/POST | 书签同步 |

**限制**：Kobo 使用 `koboSpan` 格式定位，服务端自动转换为 Readium Locator。
Kobo 的标注能力弱（仅书签），完整高亮/注释需走核心 W3C API。

### 6.3 WebDAV

| 端点 | 方法 | 说明 |
|------|------|------|
| `/webdav/{user_id}/{doc_hash}.xml` | GET | 拉取 progress.xml |
| `/webdav/{user_id}/{doc_hash}.xml` | PUT | 推送 progress.xml |

**限制**：只支持 KOReader 格式的 `progress.xml`。
其他阅读器的进度文件格式不互通。

---

## 七、客户端接入示例

### 7.1 最小可运行同步脚本（Python）

```python
#!/usr/bin/env python3
"""极简同步脚本：拉取自上次同步后的所有标注变更

游标是服务端单调序列号（55 D-11），不是时间戳。
"""

import requests, os

API = "https://your-server.com/api/v1"
TOKEN = os.environ["BOOK_API_KEY"]
SINCE_FILE = ".last_since_version"

def get_since_version():
    try:
        with open(SINCE_FILE) as f:
            return int(f.read().strip())
    except (FileNotFoundError, ValueError):
        return 0

def save_since_version(v):
    with open(SINCE_FILE, "w") as f:
        f.write(str(v))

def pull():
    since_version = get_since_version()
    next_version = since_version

    while True:
        resp = requests.get(
            f"{API}/sync/annotations",
            headers={"Authorization": f"Bearer {TOKEN}"},
            params={"since_version": next_version, "limit": 200},
        )
        if resp.status_code == 410:
            # 游标过期：从 0 全量重拉（24 §二-B.5）
            next_version = 0
            continue
        resp.raise_for_status()
        data = resp.json()

        for anno in data["items"]:
            if anno.get("metadata", {}).get("deleted"):
                print(f"[-] 删除: {anno['id']}")
            else:
                print(f"[+] 更新: {anno['id']} ({anno.get('motivation')})")

        next_version = data["latest_version"]
        if not data["has_more"]:
            break

    save_since_version(next_version)
    print(f"同步完成，下次 since_version={next_version}")

if __name__ == "__main__":
    pull()
```

### 7.2 Flutter 客户端同步逻辑

```dart
// 伪代码：完整不变量见 24-同步策略对齐.md §二-B
class SyncService {
  final Database _db;
  final ApiClient _api;
  int _sinceVersion = 0;

  Future<void> syncAnnotations() async {
    // 1. 拉取服务器变更（循环到 has_more=false）
    var cursor = _sinceVersion;
    while (true) {
      final page = await _api.getAnnotations(sinceVersion: cursor, limit: 200);

      for (final anno in page.items) {
        if (anno.metadata['deleted'] == true) {
          await _db.annotations.delete(anno.id);
        } else {
          await _db.annotations.upsert(anno);
        }
      }

      cursor = page.latestVersion;
      if (!page.hasMore) break;
    }

    // 2. 推送本地变更（outbox 按 seq 顺序，带幂等键）
    for (final op in await _db.outbox.pendingOrdered()) {
      try {
        final result = await _api.pushAnnotation(op, idempotencyKey: op.idempotencyKey);
        await _db.outbox.confirm(op.seq);
        if (result.rejected) {
          // 3. 版本冲突：拉服务端版本覆盖本地（不删 outbox 以外的数据）
          final serverVersion = await _api.getAnnotation(op.itemId);
          await _db.annotations.upsert(serverVersion);
        }
      } on SyncCursorExpired {
        // 4. 410：清游标、保留 outbox、从 0 重拉（24 §二-B.5）
        cursor = 0;
        await _db.syncState.resetCursor(dataset: 'annotation');
        return syncAnnotations();
      }
    }

    // 5. 整批落库成功后才持久化游标
    await _db.syncState.saveCursor(dataset: 'annotation', cursor: cursor);
    _sinceVersion = cursor;
  }
}
```

### 7.3 第三方阅读器接入指南

**如果你开发一个阅读器，想接入本服务**：

1. **最简单**（只同步进度）：
   - 实现 `PUT/GET /api/v1/progression/{doc_id}`
   - 用 Readium Locator 格式存储位置
   - 用户配置 API Key 即可

2. **完整功能**（进度 + 高亮 + 注释）：
   - 实现 `GET/POST /api/v1/sync/annotations`
   - 用 W3C Web Annotation 格式存储标注
   - 用 `?since_version=` 增量同步
   - 处理 `accepted`/`rejected` 响应

3. **如果已有 KOReader/Kobo 用户**：
   - 进度自动走兼容层（无需改动客户端）
   - 标注引导用户导出为 W3C JSON 后导入

---

## 八、Rust 服务层接口（SyncService trait；P1/P2 参考，P0 不用 trait 抽象）

> 🔴 **P1/P2 参考（`55` D-45）**：P0 不提前抽象通用 trait（无第二个真实实现），直接写具体 service 函数即可。目录以 `79` 为准（`src/base/` + `src/features/`）。
>
> **定位**：P1 可为同步服务提供 trait 约束（原文 `src/service/sync_service.rs` 为旧目录口径）。
> **设计原则**：trait 只定义接口，实现单独存放。

```rust
// src/service/sync_service.rs

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::{Annotation, Locator};
use crate::util::errors::AppError;

/// 同步服务接口
#[async_trait]
pub trait SyncService: Send + Sync {
    // ===== 标注同步 =====

    /// 增量拉取标注变更
    ///
    /// `since_version`：服务端单调序列号水位（消费端上次拿到的 `latest_version`）
    /// `document_id`：可选，限定某文档
    /// `limit`：分页大小（默认 200，硬上限 500）
    /// `cursor`：分页游标（首次请求为 None）
    ///
    /// 返回：(标注列表, 本页最大 sync_version, 是否还有下一页, 下一页游标)
    ///
    /// 游标早于 `min_available_version` 时必须返回 `410 Gone`，
    /// 不得静默全量返回（区分“全量”与“续拉”是客户端重建本地副本的前提）。
    async fn pull_annotations(
        &self,
        user_id: i32,
        document_id: Option<i32>,
        since_version: i64,
        limit: Option<u32>,
        cursor: Option<String>,
    ) -> Result<PullAnnotationsResult, AppError>;

    /// 批量推送标注变更
    ///
    /// 客户端上传本地修改，服务端按 LWW 规则合并。
    /// 返回每条标注的接受/拒绝结果。
    async fn push_annotations(
        &self,
        user_id: i32,
        annotations: Vec<Annotation>,
        device_id: &str,
    ) -> Result<PushAnnotationsResult, AppError>;

    // ===== 阅读进度同步 =====

    /// 获取阅读进度（单设备或全部设备）
    async fn get_progression(
        &self,
        user_id: i32,
        document_id: i32,
        device_id: Option<&str>,
    ) -> Result<Option<OpdsProgression>, AppError>;

    /// 更新阅读进度（输入 DTO：PUT 请求体不含 title/modified/顶层 completed）
    ///
    /// 按 LWW 规则合并，同设备直接覆盖，跨设备比较 modified 时间戳。
    async fn put_progression(
        &self,
        user_id: i32,
        document_id: i32,
        progression: OpdsProgressionInput,
    ) -> Result<(), AppError>;

    /// 获取某文档的所有设备进度列表
    async fn list_progressions(
        &self,
        user_id: i32,
        document_id: i32,
    ) -> Result<Vec<OpdsProgression>, AppError>;
}

/// 增量拉取响应
#[derive(Debug, Clone, Serialize)]
pub struct PullAnnotationsResult {
    pub items: Vec<Annotation>,
    /// 本页内最大 sync_version；续拉时作为下次 since_version
    pub latest_version: i64,
    /// 是否还有下一页
    pub has_more: bool,
    /// 服务端保留窗口下界；低于它返回 410
    pub min_available_version: i64,
    pub next_cursor: Option<String>,
}

/// 批量推送响应
#[derive(Debug, Clone, Serialize)]
pub struct PushAnnotationsResult {
    pub accepted: Vec<String>,           // 接受的标注 id 列表
    pub rejected: Vec<Rejection>,        // 被拒绝的标注及原因
}

/// 推送被拒绝详情
#[derive(Debug, Clone, Serialize)]
pub struct Rejection {
    pub id: String,
    pub reason: RejectionReason,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectionReason {
    OlderThanExisting,    // 本地版本比服务器旧
    InvalidFormat,        // W3C 格式验证失败
    DocumentNotFound,     // 文档已被删除
    PermissionDenied,     // 无权限修改此标注
}

/// OPDS Progression 对外输出 DTO（GET 响应；严格 5 个协议字段）
///
/// 参考：OPDS Progression 草案 https://drafts.opds.io/opds-progression-1.0
/// 协议字段：`title?` / `modified` / `device` / `progression` / `references`。
/// `completed` 不是协议字段：不得出现在顶层输出；完成状态由 `progression` 表达。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpdsProgression {
    /// 当前章节标题（可选）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,

    /// 修改时间（LWW 冲突依据；服务端维护）
    pub modified: DateTime<Utc>,

    /// 设备信息
    pub device: DeviceInfo,

    /// 整书进度 0.0 ~ 1.0（必填；范围 0.0–1.0，越界拒绝；完成状态由该字段表达）
    pub progression: f64,

    /// 精确位置引用（URI 片段列表）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
}

/// OPDS Progression 输入 DTO（PUT 请求体）
///
/// 与输出 DTO 字段不同才拆分：PUT 无 `title`/`modified`（服务端维护），
/// 允许 `_yunge` 可选扩展；不要求顶层 `completed`，不得依赖非标准顶层字段。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpdsProgressionInput {
    /// 设备信息
    pub device: DeviceInfo,

    /// 整书进度 0.0 ~ 1.0（必填；范围 0.0–1.0，越界拒绝）
    pub progression: f64,

    /// 精确位置引用（URI 片段列表）
    #[serde(default)]
    pub references: Vec<String>,

    /// 可选扩展（如内部 Locator）；标准客户端可忽略
    #[serde(default, rename = "_yunge")]
    pub yunge: Option<serde_json::Value>,
}

/// 内部业务状态（不进入对外协议 JSON）
///
/// 数据库 `progressions.completed` / 内部 `ProgressionRow.completed`（`20` §4.2）
/// 及内部 Locator 属于内部状态：如保留 `completed`，只能用于内部判断/存储，
/// 不得通过 Serde 序列化到 `OpdsProgression` 输出 JSON（不得出现顶层 `completed`）。

/// 设备信息（OPDS Progression 1.0 Device Object：id 与 name 均必填）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// 设备唯一标识（必填；必须是合法 URI，如 urn:uuid:... 或 https://...）
    pub id: String,
    /// 人类可读设备名（必填；String，不可省略/为 null）
    pub name: String,
}
```

**序列化验收要求（2026-12-31，P2-02）**：
- 对外输出 JSON 顶层**不得包含 `completed`**（包括普通 Serde 序列化/`serde_json::to_value` 路径）；输出 DTO 不得持有会意外序列化的 `completed` 字段。
- 合法的协议字段（`progression`，以及 `modified`/`device`/`references`/可选 `title`）必须正常输出；验收须覆盖协议字段存在性与字段类型。
- 内部业务状态（如 `progressions.completed`、`ProgressionRow.completed`、内部 Locator）与对外 DTO 分离；内部完成状态变化不得影响协议序列化结果或引入顶层 `completed`。
- 输入 DTO 仅按协议/扩展字段处理；内部状态不改变输入校验规则，不要求顶层 `completed`。

**字段校验验收要求（2026-12-31，B2 / OPDS Progression 1.0）**：
- `device.id`：必填且为合法 URI；缺失、非法 URI 拒绝（输出与输入一致）。
- `device.name`：必填字符串；缺失/null 拒绝，不得作为可选字段或静默省略。
- `progression`：必填数值，合法范围 0.0–1.0（含 0 和 1）；越界、NaN/非数值拒绝。
- `modified` 必填 ISO 8601；`title`、`references` 可选；`_yunge` 仅为私有可选扩展，不改变上述标准字段校验。
- 标准字段与 `_yunge` 分开描述/验证，不把私有扩展当成标准字段，也不因扩展存在而放宽标准字段要求。

### 8.1 trait 实现要点

```rust
// src/service/sync_service.rs

use async_trait::async_trait;

pub struct SyncServiceImpl<R: AnnotationRepo, P: ProgressionRepo> {
    annotation_repo: R,
    progression_repo: P,
}

#[async_trait]
impl<R, P> SyncService for SyncServiceImpl<R, P>
where
    R: AnnotationRepo + Send + Sync,
    P: ProgressionRepo + Send + Sync,
{
    async fn pull_annotations(
        &self, user_id: i32, document_id: Option<i32>,
        since_version: i64, limit: Option<u32>, cursor: Option<String>,
    ) -> Result<PullAnnotationsResult, AppError> {
        // 1. 若 since_version < min_available_version → 返回 410 Gone
        // 2. 解析 cursor（base64 JSON，只含 {"v": <sync_version>}）
        // 3. 查询 annotations 表：user_id + sync_version > since_version [AND sync_version > cursor.v]
        // 4. 分页（ORDER BY sync_version ASC, LIMIT limit+1）→ has_more
        // 5. 组装结果（latest_version = 本页最大 sync_version）
        todo!()
    }

    async fn push_annotations(
        &self, user_id: i32, annotations: Vec<Annotation>, device_id: &str,
    ) -> Result<PushAnnotationsResult, AppError> {
        let mut accepted = vec![];
        let mut rejected = vec![];

        for anno in annotations {
            // 1. 验证 W3C 格式
            if let Err(e) = validate_annotation(&anno) {
                rejected.push(Rejection {
                    id: anno.id.clone(),
                    reason: RejectionReason::InvalidFormat,
                    hint: e.to_string(),
                });
                continue;
            }

            // 2. LWW 冲突解决
            match self.resolve_conflict(user_id, &anno, device_id).await? {
                ConflictResolution::Accept => {
                    self.annotation_repo.upsert(user_id, &anno).await?;
                    accepted.push(anno.id);
                }
                ConflictResolution::Reject { hint } => {
                    rejected.push(Rejection {
                        id: anno.id,
                        reason: RejectionReason::OlderThanExisting,
                        hint,
                    });
                }
            }
        }

        Ok(PushAnnotationsResult { accepted, rejected })
    }

    // ... get_progression / put_progression / list_progressions
}
```

---

## 七-A、分页机制

> **问题**：增量同步 `?since_version=` 在标注量大时（如一本 800 页的技术书标注了 200+ 条），单次响应可能过大。需要分页支持。

### 7A.1 分页参数

```
GET /api/v1/sync/annotations?document_id=101&since_version=1024&limit=50&cursor=eyJwYWdlIjoyfQ
```

| 参数 | 类型 | 必需 | 说明 |
|------|------|:---:|------|
| `since_version` | int64 | ✅ | 增量同步起点（服务端单调序列号） |
| `limit` | int | 🟡 | 每页条数（默认 200，硬上限 500） |
| `cursor` | base64 | 🟡 | 分页游标（首次请求不传） |

### 7A.2 响应格式

```json
{
  "items": [/* 50 条标注 */],
  "latest_version": 1056,
  "has_more": true,
  "min_available_version": 800,
  "server_time": "2026-11-23T12:00:00Z",
  "next": "/api/v1/sync/annotations?since_version=1024&limit=50&cursor=eyJ2Ijo1NX0"
}
```

| 字段 | 说明 |
|------|------|
| `items` | 本页标注列表（按 `sync_version ASC`） |
| `latest_version` | 本页内最大 `sync_version`；下一页的 `since_version` 起点 |
| `has_more` | 是否还有下一页 |
| `min_available_version` | 服务端保留窗口下界；低于它返回 `410` |
| `server_time` | **仅供诊断**，不得当作游标（🔴 见 `55` D-11） |
| `next` | 下一页 URL（无下一页时为 null） |

> 🔴 **已移除 `total` 与 `synced_at`**：`total` 每次都要 `COUNT(*)`，在 10 万条级别不可接受；`synced_at` 是时间戳语义，与 D-11 冲突。

### 7A.3 Cursor 设计

Cursor 是 base64 编码的 JSON，只含**服务端单调版本号**锚点：

```json
{
  "v": 1055
}
```

服务端 SQL：

```sql
SELECT * FROM annotations
WHERE user_id = $1
  AND sync_version > $2          -- since_version
  AND ($3::bigint IS NULL OR sync_version > $3)  -- cursor 锚点
ORDER BY sync_version ASC
-- 必须 ASC（排雷二十五已确认修复 ✅）：正序确保新增/修改的行追加到末尾，客户端下次请求必能扫到；DESC 在并发写入时会漏数
LIMIT $4;
```

> **为什么用 `sync_version` 而不是 `(modified_iso, id)`？**
> - `modified_iso` 是**业务时间**：离线设备补传的旧数据会插到已扫描过的区间之前 → **永久漏同步**（`24` §0.1 已论证）
> - `sync_version` 由 PG SEQUENCE 单调分配，与服务端提交顺序一致，任何迟到的写入都会落在水位之后
> - offset 分页在数据变更时会导致重复或遗漏；游标分页天然稳定

### 7A.4 客户端分页流程

```typescript
async function fullSync(sinceVersion: number) {
  let cursor: string | null = null;
  let nextSince = sinceVersion;
  const allItems: Annotation[] = [];

  while (true) {
    const params = new URLSearchParams({ since_version: String(nextSince), limit: '200' });
    if (cursor) params.set('cursor', cursor);

    const resp = await fetch(`/api/v1/sync/annotations?${params}`);
    if (resp.status === 410) {
      // 游标过期：清 cursor、保留 outbox、从 0 重拉（见 24 §二-B.5）
      throw new SyncCursorExpired(await resp.json());
    }
    const page = await resp.json();

    allItems.push(...page.items);

    cursor = page.next ? new URL(page.next).searchParams.get('cursor') : null;
    if (!page.has_more) {
      nextSince = page.latest_version;
      break;
    }
  }

  // 只有整批落库成功后，才持久化游标（不变量 2）
  await saveSyncCursor(nextSince);
  return allItems;
}
```

---

## 八、未来演进

### P1/P2 演进规划（春节 P0 不包含以下能力）

- P0 只交付 `78` §2 最小 REST API（认证/书库/上传/进度/书签/最小高亮）。

### 原 Phase 1（P1/P2 目标，非春节 P0）
- W3C Web Annotation 核心 API
- Readium Locator 进度同步
- LWW 冲突解决
- KOReader / Kobo / WebDAV 兼容层
- 分页机制（本文档 § 七-A）

### Phase 2
- 🟡 WebSocket/SSE 实时推送（服务端主动通知变更）
- 🟡 批量导入/导出（Readium Annotation Set JSON）
- 🟡 标注分享（生成公开链接）

### Phase 3
- 🟢 CRDT 演进（离线多设备同时编辑同一标注）
- 🟢 协作标注（多人共享同一文档的标注层）
- 🟢 OPDS Progression 草案正式标准化后对齐

---

## 九、参考文档

| 文档 | 内容 |
|------|------|
| `20-数据模型实现.md` | W3C Web Annotation + Readium Locator Rust 结构体 |
| `24-同步策略对齐.md` | LWW 冲突解决 + 增量同步实现细节 |
| `13-同步方案研究.md` | Komga/Kavita/Calibre-Web 同步机制调研 |
| `29-第三方阅读器兼容方案.md` | KOReader + Kobo 协议细节 |
| `32-WebDAV同步方案.md` | WebDAV 进度文件同步 |
| `07-API接口定义.md` | 完整路由列表 + 请求/响应示例 |
| `31-APIKey管理.md` | API Key 创建/撤销/认证 |

---

## 十、客户端数据下载

> **搜索状态（2026-11-18）**：本节原文中的“客户端 Dart bigram + SQLite FTS5”是已被 54 §15 取代的历史方案。MVP 同步阅读所需原文与定位；离线正文搜索不承诺，未来本地索引格式另行决定。

> **历史契约（2026-11-16，已被 54 §15 / D59 取代）**
>
> 旧方案：Flutter 同步每个 chunk 的 `raw_text` + 定位信息 + `contentRevision` + normalizer/chunking 版本；客户端用 Dart bigram 生成 SQLite FTS5 索引；在线搜索另交给服务端。该方案只作历史记录。
>
> **当前同步契约**：为阅读与标注同步而传递经过授权的原文/出版物定位、内容版本和同步游标。正文全文搜索索引字段、normalizer 元数据及离线索引不属于已定同步契约；后端选型与产品需求确认后再扩展。
>
> 正文搜索与本节同步接口当前尚未实现。

### 全量下载

```
GET /api/v1/documents/{id}/content.tar.gz
  → 服务端 streaming 打包 S3 content/*.tsv → tar.gz → 200
```

内容包的通用契约是授权后的原文、出版物定位和必要元数据；具体文件封装和增量版本须与存储/API实现对齐。MVP 客户端可缓存这些内容用于离线阅读，**不建立离线正文搜索索引**。

**响应**：`Content-Type: application/gzip`，`Cache-Control: private, max-age=3600`

客户端处理：
```dart
final response = await http.get('/api/v1/documents/$docId/content.tar.gz');
final archive = tar.Reader(GZipDecoder(response.bodyBytes));
for (final entry in archive) {
  final raw = utf8.decode(await entry.contents);   // 单列：仅原文
  final locator = entry.name.replaceAll('.txt', '');
  await db.insert('pages', {
    'book_id': docId,
    'locator': locator,
    'raw_text': raw,
  });
}
```

**性能**（200 页）：
- S3 GET × 200（内网 <1ms 每次）→ 200ms
- gzip streaming → 50ms
- 服务端内存 8KB 缓冲
- 总耗时 < 500ms

### 增量更新

客户端先 `GET /api/v1/documents/{id}/manifest` 比较 `version`：
- `version` 没变 → 跳过下载
- `version` 变了 → 重新全量下载（内容数据本身不可增量修改，只整本覆盖）

## 十一、规范变更日志

| 日期 | 版本 | 变更 |
|------|------|------|
| 2026-07-14 | v1.0 | 初始发布 |
