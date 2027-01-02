# API接口定义 — OPDS 主干 + 自定义扩展

> **更新日期**：2026-12-30（P0/P1 分层；JWT + `token_version`；RFC 9457；高亮 `rects[]`；2026-12-31 补全 §6 Multipart 完成核对与 abort 清理语义；2026-12-31 标注条件请求/缓存头为未来/P1–P2 设计；2026-12-31 标注 `cleanup_pending` 为预留状态；2026-12-31 区分文件访问 `Cache-Control: private, no-store` 现行安全要求与未来条件请求/缓存设计，并从当前扫描集合移除预留状态 `cleanup_pending`）
> 🔴 **条件请求/缓存头阶段口径（2026-12-31）**：当前 P0 的**安全要求**是文件访问响应（如 `GET /api/v1/documents/{id}/file`、`GET /api/v1/files/{*s3_key}`，见 §6.1、`15`）使用 `Cache-Control: private, no-store`，必须保留。本文 ETag、If-None-Match、If-Match、304、412 及其他缓存策略（如 `max-age`、`public` 缓存）均为**未来/P1–P2 设计**；当前 P0 不要求默认启用（`78` §4B、`24` §二-A、`55` D-04/D-23），不新增依赖。
> 🔴 **P0 / P1 边界（`55` D-44/D-48/D-50）**：P0 使用 `78` §2 最小 REST API（认证/书库/原始 PDF 上传/进度/书签/高亮 `rects[]`）；OPDS/KOReader/Kobo/WebDAV、W3C 完整标注、搜索、内容包同步均为 **P1/P2**，不进入春节验收。
> **认证**：JWT HS256（24h，claims `uid/sub/tv`）+ 每次认证按 `uid` 查 `users.token_version/is_active`（`55` D-04；2026-12-30 拍板）；P1 API Key；错误体统一 RFC 9457（`43`）。
> **交互式文档**：本文档描述的所有 API 均通过 `utoipa` 自动生成 OpenAPI 规范，并提供 Swagger UI。详见 `46-OpenAPI规范生成.md`。
> **协议规范**：
> - [OPDS 2.0](https://github.com/opds-community/specs) `opds-2.0.md`
> - [OPDS 1.2](https://github.com/opds-community/specs) `opds-1.2.md`
> - [Readium WebPub Manifest](https://github.com/readium/webpub-manifest)
> **Axum 类型化 HTTP 头**：
> - [hyperium/headers](https://github.com/hyperium/headers) `src/common/` — `ContentType`, `Authorization`, `CacheControl`, `Accept` 等强类型 HTTP 头
> - [hyperium/mime](https://github.com/hyperium/mime) `src/lib.rs` — MIME 类型常量（`TEXT_PLAIN`, `APPLICATION_JSON`, `IMAGE_PNG`, `APPLICATION_EPUB_ZIP` 等）

## 🎯 设计原则

> **OPDS 只管发现和分发，同步由自建扩展 API 负责。**
> **OPDS 标准只做三件事：浏览书目、搜索内容、获取文件。没有同步功能。**
> **搜索状态更新（2026-12-30）**：正文搜索端点契约以 `30-搜索/60-搜索语义与后端契约.md`（v7.5）/`71`/`72`/`73` 为准（`54` §15 为历史讨论）；口径：**PG 优先**（`native` 默认、PGroonga 用户自装可选、第三方 `external` 按 `55` D-62/D-63 首选候选 SeekStorm 但暂缓启用，`55` D-37）。
> **错误响应格式（2026-12-29 拍板，`55` D-41）**：全站错误一次改为 **RFC 9457 Problem Details**（`application/problem+json`，`type/title/status/detail`），取代旧 `{"error","type","status"}`；5xx 脱敏不变。
> **文件读取 API（S3 v5，`55` D-38）**：服务端统一返回完整 URL 列表（`{ expires_at, files: [{ name, url }] }`），由服务端决定走 `direct_s3`（预签名 URL 直连）还是 `edge_cdn`（边缘缓存），客户端只认最终 URL；PDF.js 用 1 MB Range 块，详见 `20-数据库与存储/16` 头部与 `99-归档/…/E`。
> **OPDS 下载**：`GET /opds/v1.2/download/{book_id}` 校验身份后 `302` 跳 15 分钟预签名 URL（零服务器带宽）。
> **Axum 路由语法（`55` D-42/D-65）**：路径参数为 `{id}`/`{*rest}`；Greenfield 新代码直接按 Axum 0.8 编写，旧代码按 D-54 废弃、不升级。

| 原则 | 说明 |
|------|------|
| **OPDS 主干** | OPDS 1.2 / 2.0 — 书目发现、正文搜索 API 目标草案、文件获取（正文搜索未实现；不含同步） |
| **扩展协议** | RESTful JSON — 上传、管理；正文搜索端点契约见 `60` v7.5/`71`（实例级三模式 `native`/`pgroonga_full`/`external`；`external` 按 `55` D-63 暂缓） |
| **同步协议** | Readium Locator（进度定位） + W3C Web Annotation（高亮/注释） |
| **兼容同步** | KOReader Sync Protocol + WebDAV（第三方阅读器进度同步） |
| **认证** | Bearer JWT（HS256）+ P1 API Key（详见 `15-认证与安全.md`） |
| **内容协商** | OPDS 路由通过 `Accept` 头区分 Atom XML / JSON-LD |
| **版本** | `/opds/` 无版本号（协议自带版本），`/api/v1/` 带版本 |
| **条件请求**（未来/P1–P2 设计；当前 P0 不要求默认启用） | 未来启用时：GET API 返回 `ETag` + 条件/缓存响应头（文件访问现行安全响应头 `private, no-store` 除外，见下方「HTTP 缓存标记」），PUT/PATCH 支持 `If-Match` 乐观锁（`78` §4B、`24` §二-A） |

### HTTP 缓存标记（条件请求/缓存策略为未来/P1–P2 设计；当前 P0 仅文件访问安全响应头 `private, no-store` 必须保留）

> **阶段说明（2026-12-31）**：以下 ETag / If-None-Match / If-Match / 304 / 412 及表内其他缓存策略（如 `private, max-age=60`、`public, max-age=300`）为未来启用条件请求/缓存时的设计要求，当前 P0 不要求默认启用（`78` §4B、`24` §二-A；`55` D-04/D-23）。当前 P0 仍必须保留文件访问响应（如 `GET /api/v1/files/{*s3_key}`、`GET /api/v1/documents/{id}/file`）的 `Cache-Control: private, no-store` 安全要求（`15`、§6.1 现行口径），不得因本段未来口径而移除。未来具体启用项与时间由维护者另行决定。
> 详细讨论与设计决策见 `24-同步策略对齐.md` §二-A。

**ETag 用于 GET**（内容没变时省带宽）：

| API | ETag 值来源 | Cache-Control |
|-----|-----------|--------------|
| `GET /manifest/{id}` | `documents.manifest_version` | `private, max-age=60` |
| `GET /progression/{id}` | `progressions.updated_at` | `private, max-age=10` |
| `GET /sync/annotations` | `MAX(annotations.modified_iso)` | `private, no-cache` |
| `GET /documents` | `MAX(documents.updated_at)` | `private, max-age=60` |
| `GET /opds/catalog` | `MAX(documents.updated_at)` | `public, max-age=300` |
| `GET /api/v1/files/{*s3_key}` | — | `private, no-store`（**现行安全要求，必须保留**；302 本身不缓存；目标为短期预签名 URL） |

**If-Match 用于 PUT/PATCH**（防并发覆盖）：

| API | If-Match 值 | 冲突时 |
|-----|-----------|--------|
| `PUT /annotations/{id}` | `annotations.modified_iso` | 412 + `{ "conflict": {...} }` |
| `PUT /progression/{id}` | `progressions.updated_at` | 412 + `{ "server_version": "..." }` |

> 所有值从数据库现有字段直接取，服务端零额外计算。路由全景见下方。

---

## 📡 路由全景（与 utoipa tags 对齐）

```
                    ┌────────────────────────┐
                    │  opds                  │  OPDS 1.2 / 2.0 标准协议
                    ├────────────────────────┤
                    │ GET  /opds/catalog      │  书目导航 (Atom Feed)
                    │ GET  /opds/v2/catalog   │  书目目录 (JSON-LD)
                    │ GET  /opds/search       │  OpenSearch 描述文档
                    │ GET  /opds/catalog/search│ 计划中的正文搜索 (Atom, 未实现)
                    │ GET  /opds/v2/catalog/search│计划中的正文搜索 (JSON-LD, 未实现)
                    │ GET  /opds/acquisition/  │  获取/下载 PDF
                    └────────────────────────┘

                    ┌─────────────────────────────┐
                    │   auth                      │  认证与 API Key
                    ├─────────────────────────────┤
                    │ POST /api/v1/auth/register  │  注册
                    │ POST /api/v1/auth/login     │  登录
                    │ POST /api/v1/auth/logout    │  登出
                    │ GET  /api/v1/auth/me        │  获取当前用户信息
                    │ CRUD /api/v1/auth/api-keys  │  API Key 管理
                    └─────────────────────────────┘

                    ┌─────────────────────────────┐
                    │   documents                 │  文档管理
                    ├─────────────────────────────┤
                    │ POST /api/v1/documents/uploads │ P0 原始 PDF 上传初始化（single/multipart）
                    │ POST /api/v1/documents/uploads/{upload_id}/parts │ P0 Multipart 分片预签名 URL
                    │ POST /api/v1/documents/uploads/{upload_id}/complete │ P0 幂等完成/触发归档
                    │ POST /api/v1/documents/uploads/{upload_id}/abort │ P0 取消 Multipart 上传
                    │ GET  /api/v1/documents/uploads/{upload_id} │ P0 上传/归档状态
                    │ POST /api/v1/documents/imports/presign │ P1 内容包预签名上传（非 P0）
                    │ POST /api/v1/documents/imports/{job_id}/complete │ P1 校验并提交导入
                    │ GET  /api/v1/import-jobs/{id} │ P1 导入任务状态
                    │ GET  /api/v1/files/{*s3_key} │ 鉴权后 302 到短期预签名 URL（不代理文件流）
                    └─────────────────────────────┘

                    ┌─────────────────────────────┐
                    │   progression & annotations │  阅读进度与标注
                    ├─────────────────────────────┤
                    │ GET/PUT /api/v1/progression/:id │ 阅读进度（OPDS Progression）
                    │ CRUD /api/v1/annotations/:id  │  高亮/注释/书签（Web Annotation）
                    └─────────────────────────────┘

                    ┌─────────────────────────────┐
                    │   search & sync             │  搜索与同步
                    ├─────────────────────────────┤
                    │ GET  /api/v1/search           │ 计划中的正文搜索（未实现；方法待定，见 §搜索 API）
                    │ GET  /api/v1/sync/pull        │ 增量拉取
                    │ POST /api/v1/sync/push        │ 增量推送
                    └─────────────────────────────┘

                    ┌─────────────────────────────┐
                    │   开发者工具 (无认证)         │
                    ├─────────────────────────────┤
                    │ GET  /api-docs/openapi.json  │  OpenAPI 3.x 规范
                    │ GET  /swagger-ui             │  Swagger UI 交互式文档
                    │ GET  /redoc                  │  Redoc 只读文档
                    │ GET  /health                 │  健康检查
                    └─────────────────────────────┘

                    ┌─────────────────────────────────┐
                    │   兼容层 (第三方阅读器)           │
                    ├─────────────────────────────────┤
                    │ /koreader/syncs/progress        │  KOReader Sync Protocol
                    │ /webdav/*                       │  WebDAV 进度文件
                    └─────────────────────────────────┘
```
> ★ 同步路由是私有 REST API，不属于 OPDS 标准。OPDS Feed 中通过自定义 `rel` 链接指向它们。

---

## 🔎 搜索 API（v7，2026-11-30）

> 权威：`55` D-32 / `71` S-A～S-E / `60` v7 / `73`。以下为目标契约；旧 `GET /api/v1/documents/search?q=` 仅保留为兼容别名或逐步废弃。
>
> **HTTP 方法待决（2026-12-31）**：本节示例使用 `GET /api/v1/search`，`41-同步API标准.md` 写 `POST /api/v1/search`，`71` L620 亦记为路径待定。搜索属 P1/P2（`55` D-44），春节 P0 不实施；实施前由维护者确认唯一 HTTP 方法并同步 `07`/`41`/`71`，不得擅自选择。

### 搜索

```http
GET /api/v1/search?q=...&document_id=...&offset=0&limit=20
```

- 单端点合并元数据（title/author）与正文结果；`match_kind`：title/author/tag > content；同一本书去重；
- `mode`：`native` / `pgroonga_full` / `external`；每条结果带 `effective_backend`；迁移期可标 `migrating`；
- `partial`（有书未就绪）与 `truncated`（达到上限）分开；`partial_reasons` 只列进行中原因（`index_building` / `index_migrating`），`failed_count` 单独返回；不返回精确 total；
- 每本书 MVP 返回 1 个 snippet：纯文本 + `highlight_ranges`（NFC 偏移）+ `locator`；不返回 HTML；
- 分页用 `offset` / `limit`：`limit` 默认 20、上限 50；`offset` 默认 0、上限 10,000；响应 `has_more` / `next_offset`；**不再使用游标、`search_generation` 或 HMAC 签名**；
- 正文查询以 `documents` 驱动，`LATERAL` 每书取 1 个 chunk；元数据用 `title_norm` / `author_norm` + `ILIKE ... ESCAPE`；
- 纯零宽字符查询 → `400 query_empty`。

### 单书搜索配置

```http
GET  /api/v1/documents/:id/search-config
PUT  /api/v1/documents/:id/search-config
```

- 单书**不再有 `search_profile`**；后端由实例 `active_mode` 决定。本接口只保留语言覆盖（`language`，合法代码或 `auto`）与只读索引状态。
- 返回：`language` / `language_source` / `detected_language` / `confidence` / `ts_config` / `index_state` / `effective_backend` / `last_error`。修改语言后返回 `202`，后台重建/校验，UI 轮询 `GET`。

### 实例级搜索配置

```http
GET  /api/v1/admin/search/config
PUT  /api/v1/admin/search/config
```

字段：`desired_mode` / `active_mode`（`native` / `pgroonga_full` / `external`）、`migration_state`（`idle` / `building` / `validating`）、`pgroonga_available` / `pgroonga_installed` / `pgroonga_index_ready`、`pgroonga_version`、`last_error`。

- 用户安装并启用 PGroonga 后，全库从 `native` 迁向 `pgroonga_full`；全部书完成后才更新 `active_mode`。
- 不存在 `pgroonga_supplement` 补缺模式，也不存在按语言/按书的后端分派。

### 搜索错误码

| 状态 | 场景 |
| :-- | :-- |
| `400 query_empty` | 原始/归一化后为空，或纯零宽字符 |
| `400 query_too_long` | 归一化后 >64 scalar 或原始 >1024 B |
| `400 offset_too_large` | `offset` > 10,000 |
| `400 cli_package_required` | （P1/P2）内容包导入接口拒收未打包文件；P0 原始 PDF 上传见 `16` S-4 |
| `409 index_not_ready` | 单本范围的书仍在导入/构建 |
| `409 index_failed` | 单本索引失败 |
| `409 external_not_configured` | 选择 external 但未实现/未配置 |
| `503 search_unavailable` | 后端整体不可用 |

`200 + no_searchable_terms`：原生 FTS 查询被停用词/标点吃掉；不切模式。
`200 + partial=true`：全库/集合范围有书未就绪。
`200 + truncated=true`：达到候选/结果上限。

> `409 cursor_expired` 已随 S-D 取消（不再使用游标）。

---

# 第一部分：OPDS 主干（标准协议）

> OPDS 1.2 规范范围：https://specs.opds.io/opds-1.2
> OPDS 2.0 规范范围：https://drafts.opds.io/opds-2.0

## 📚 1. OPDS 书目目录

### 1.1 根目录导航（OPDS 1.2 Navigation Feed）

- **GET** `/opds/catalog`
- **Accept**: `application/atom+xml`
- **Auth**: `Authorization: Bearer <session_token>` 或 URL 路径 `/opds/{apiKey}/catalog`

**Response** `200 OK`：
```xml
<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom"
      xmlns:opds="http://opds-spec.org/2010/catalog"
      xmlns:dcterms="http://purl.org/dc/terms/">

  <id>urn:uuid:book-server-root</id>
  <title>我的 PDF 图书馆</title>
  <updated>2024-01-15T10:30:00Z</updated>
  <author><name>PDF Manager</name></author>

  <link rel="self" href="/opds/catalog"
        type="application/atom+xml;profile=opds-catalog;kind=navigation"/>
  <link rel="start" href="/opds/catalog"
        type="application/atom+xml;profile=opds-catalog;kind=navigation"/>
  <link rel="search" href="/opds/search"
        type="application/opensearchdescription+xml"/>

  <entry>
    <title>最近添加</title>
    <id>urn:uuid:recent</id>
    <content type="text">最近 30 天上传的文档</content>
    <link rel="subsection" href="/opds/catalog/recent"
          type="application/atom+xml;profile=opds-catalog;kind=acquisition"/>
  </entry>

  <entry>
    <title>按标签浏览</title>
    <id>urn:uuid:tags</id>
    <link rel="subsection" href="/opds/catalog/tags"
          type="application/atom+xml;profile=opds-catalog;kind=acquisition"/>
  </entry>

  <entry>
    <title>所有文档</title>
    <id>urn:uuid:all</id>
    <link rel="subsection" href="/opds/catalog/all"
          type="application/atom+xml;profile=opds-catalog;kind=acquisition"/>
  </entry>
</feed>
```

### 1.2 书目列表（OPDS 1.2 Acquisition Feed）

- **GET** `/opds/catalog/all?page=1&limit=20`
- **Accept**: `application/atom+xml`

**Response** `200 OK`：
```xml
<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom"
      xmlns:opds="http://opds-spec.org/2010/catalog"
      xmlns:dcterms="http://purl.org/dc/terms/">

  <id>urn:uuid:all-documents</id>
  <title>所有文档</title>
  <updated>2024-01-15T10:30:00Z</updated>

  <link rel="self"  href="/opds/catalog/all?page=1" type="application/atom+xml"/>
  <link rel="next"  href="/opds/catalog/all?page=2" type="application/atom+xml"/>

  <entry>
    <title>深入理解计算机系统（第3版）</title>
    <id>urn:uuid:550e8400-e29b-41d4-a716-446655440000</id>
    <author><name>Randal E. Bryant</name></author>
    <author><name>David R. O&apos;Hallaron</name></author>
    <dcterms:publisher>机械工业出版社</dcterms:publisher>
    <dcterms:issued>2016-11</dcterms:issued>
    <dcterms:language>zh</dcterms:language>
    <summary>计算机科学经典教材，涵盖数据表示、汇编、内存层次、链接等核心主题</summary>
    <updated>2024-01-10T08:00:00Z</updated>

    <!-- OPDS 标准链接：封面 -->
    <link rel="http://opds-spec.org/image/thumbnail"
          href="/api/v1/documents/101/cover"
          type="image/jpeg"/>

    <!-- OPDS 标准链接：获取 PDF -->
    <link rel="http://opds-spec.org/acquisition"
          href="/opds/acquisition/101"
          type="application/pdf"/>

    <!-- 自定义扩展链接：进度同步（OPDS Progression 草案） -->
    <link rel="http://opds-spec.org/progression"
          href="/api/v1/progression/101"
          type="application/opds-progression+json"
          title="阅读进度"/>

    <!-- 自定义扩展链接：标记同步（W3C Web Annotation） -->
    <link rel="http://www.w3.org/ns/oa#annotationService"
          href="/api/v1/annotations?document_id=101"
          type="application/ld+json"
          title="标记"/>
  </entry>
</feed>
```

### 1.3 书目目录（OPDS 2.0 JSON-LD）

- **GET** `/opds/v2/catalog`
- **Accept**: `application/opds+json`

```json
{
  "metadata": {
    "title": "我的 PDF 图书馆",
    "numberOfItems": 42,
    "modified": "2024-01-15T10:30:00Z"
  },
  "links": [
    { "rel": "self",   "href": "/opds/v2/catalog", "type": "application/opds+json" },
    { "rel": "search", "href": "/opds/search?q={query}&page={page}", "type": "application/opds+json", "templated": true }
  ],
  "publications": [
    {
      "metadata": {
        "@type": "http://schema.org/Book",
        "identifier": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
        "title": "深入理解计算机系统（第3版）",
        "author": [{"name": "Randal E. Bryant"}, {"name": "David R. O'Hallaron"}],
        "publisher": "机械工业出版社",
        "language": "zh",
        "published": "2016-11",
        "description": "计算机科学经典教材",
        "numberOfPages": 737,
        "modified": "2024-01-10T08:00:00Z"
      },
      "links": [
        {"rel": "http://opds-spec.org/acquisition", "href": "/opds/acquisition/101", "type": "application/pdf"},
        {"rel": "http://opds-spec.org/progression", "href": "/api/v1/progression/101", "type": "application/opds-progression+json", "title": "阅读进度"},
        {"rel": "http://www.w3.org/ns/oa#annotationService", "href": "/api/v1/annotations?document_id=101", "type": "application/ld+json", "title": "标记"}
      ],
      "images": [
        {"href": "/api/v1/documents/101/cover", "type": "image/jpeg", "rel": "http://opds-spec.org/image/thumbnail"}
      ]
    }
  ]
}
```

---

## 🔍 2. OPDS 搜索

### 2.1 OpenSearch 描述文档

- **GET** `/opds/search`
- **Accept**: `application/opensearchdescription+xml`

```xml
<?xml version="1.0" encoding="UTF-8"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">
  <ShortName>PDF 图书馆搜索</ShortName>
  <Description>计划中的 PDF/EPUB 正文全文搜索；按 `55` D-37/D-62/D-63 三模式（`native` 默认 / `pgroonga_full` 可选 / `external` 第三方首选 SeekStorm，按 D-63 暂缓启用），随 `60` v7.5 契约推进，当前未实现</Description>
  <Url type="application/atom+xml"
       template="/opds/catalog/search?q={searchTerms}&amp;page={startPage?}&amp;language={language?}"/>
  <Url type="application/opds+json"
       template="/opds/v2/catalog/search?q={searchTerms}&amp;page={startPage?}&amp;language={language?}"/>
  <!-- 语言列表仅是旧版示例；正文搜索实现并通过语料验收后再公布支持语言。 -->
  <Language>en</Language>
  <Language>en</Language>
</OpenSearchDescription>
```

### 2.2 执行搜索（OPDS 1.2）

> **目标查询契约**：客户端提交用户输入的原始查询；不要求 Web、Flutter 或第三方 OPDS 客户端预先分词。未来由 Rust API 将查询交给所选 PG 搜索能力或第三方引擎。具体查询语义、后端 tokenizer/analyzer 与字段契约尚未决定；查询是否含空格不得被客户端用于自行切分或改变 API 语义。

> 当前仓库尚未实现 OPDS 正文搜索；此处是候选 API 草案，不是完整冻结的目标契约。当前已实现搜索仅位于 `GET /api/v1/documents/search`，且只搜索书名/作者。搜索后端与 CJK 能力已定案：`60` v7.5 / `71`（实例级三模式，`55` D-32/D-37/D-62；`external` 按 D-63 暂缓）。

- **GET** `/opds/catalog/search?q=人工%20智能&page=1&limit=20`
- **Accept**: `application/atom+xml`

```xml
<feed xmlns="http://www.w3.org/2005/Atom"
      xmlns:opensearch="http://a9.com/-/spec/opensearch/1.1/">
  <title>搜索：人工 智能</title>
  <opensearch:totalResults>15</opensearch:totalResults>
  <opensearch:startIndex>1</opensearch:startIndex>
  <opensearch:itemsPerPage>20</opensearch:itemsPerPage>
  <entry>
    <title>深入理解计算机系统</title>
    <id>urn:uuid:550e8400-e29b-41d4-a716-446655440000</id>
    <summary>...&lt;em&gt;人工智能&lt;/em&gt;是计算机科学的重要分支...</summary>
    <link rel="http://opds-spec.org/acquisition" href="/opds/acquisition/101" type="application/pdf"/>
  </entry>
</feed>
```

### 2.3 执行搜索（OPDS 2.0 JSON-LD）

- **GET** `/opds/v2/catalog/search?q=人工%20智能&page=1`
- **Accept**: `application/opds+json`

```json
{
  "metadata": { "title": "搜索：人工智能", "numberOfItems": 15, "itemsPerPage": 20, "currentPage": 1 },
  "publications": [{
    "metadata": { "title": "深入理解计算机系统", "identifier": "urn:uuid:..." },
    "links": [{ "rel": "http://opds-spec.org/acquisition", "href": "/opds/acquisition/101", "type": "application/pdf" }],
    "searchInfo": {
      "score": 0.98,
      "hits": [
        { "pageNum": 12, "snippet": "...<em>人工智能</em>是计算机科学的重要分支..." },
        { "pageNum": 45, "snippet": "...<em>人工智能</em>系统的设计与实现..." }
      ]
    }
  }]
}
```

---

## 📥 3. OPDS 获取（Acquisition）

### 3.1 下载 PDF

- **GET** `/opds/acquisition/{document_id}`
- **Auth**: `Authorization: Bearer <session_token>` 或 `X-API-Key: <api_key>`

后端从 S3 获取预签名 URL，302 重定向（省流量），也可 `?format=url` 返回 JSON：
```json
{ "url": "https://s3.amazonaws.com/...", "expires_at": "2024-01-15T11:30:00Z" }
```

> **待核对（S3 归档审查 I-003）**：本节路径 `/opds/acquisition/{document_id}` 与文件头部（`GET /opds/v1.2/download/{book_id}`，L23）及 `16` S-5 的 OPDS 条目不一致，两套路径尚未统一为唯一正式契约；本节不预设最终路径，实施前由维护者确认。

---

# 第二部分：同步与标记 API（Readium 生态标准）

> **进度同步**：OPDS Progression 草案（简单、内置 device、支持冲突解决）
> **高亮/注释**：W3C Web Annotation + Readium Locator fragments
> 所有字段均已做 PDF 适配。全部为私有 API，不属于 OPDS 标准。
>
> 详细研究见 `13-同步方案研究.md`（分析了 Komga、Kavita、Calibre-Web 等 10 个项目的同步机制）

---

## 🔄 4. 阅读进度同步（OPDS Progression 草案格式）

> 格式依据：`opds-community/drafts` 的 `opds-progression-1.0.md`
> **为什么不用 Locator 做进度同步？** Progression 比 Locator 更简单（标准 5 个顶层字段：`title`/`modified`/`device`/`progression`/`references`），内置 device 追踪和 modified 时间戳，专为"读到哪了"设计。

### 4.1 获取进度

- **GET** `/api/v1/progression/{document_id}`
- **Header**: `If-None-Match: "W/\"2026-07-14T10:00:00Z\""`（可选，上次拿到的 `updated_at`；未来/P1–P2 可选，P0 不要求）
- **Response**: 进度没变 → `304 Not Modified`；变了 → `200 OK`

- **Response** `200 OK` — OPDS Progression 格式：
```json
{
  "title": "深入理解计算机系统（第3版）",
  "modified": "2024-01-15T10:30:00Z",
  "device": {
    "id": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
    "name": "PDF Manager Web"
  },
  "progression": 0.057,
  "references": [
    "#page=42"
  ]
}
```

**字段说明（PDF 适配）**：
| 字段 | 含义 | 示例 |
|------|------|------|
| `progression` | 必填；全书进度 0.0 ~ 1.0（0–1 范围校验，越界拒绝） | `0.057` (= 第42页 / 737页) |
| `references` | 媒体片段 URI 数组（可选） | `["#page=42"]` |
| `device.id` | 必填；设备唯一标识，必须是合法 URI（如 `urn:uuid:...`） | 多端同步时区分"iPad读到哪 vs 手机读到哪" |
| `device.name` | 必填；人类可读设备名（String，不可省略/为 null） | `"PDF Manager Web"` |
| `modified` | 必填；最后更新时间（ISO 8601） | 用于冲突解决（两台设备同时更新，以新的为准） |

> **标准字段校验（OPDS Progression 1.0，2026-12-31，B2 同步）**：`device.id` 必填且通过 URI 校验；`device.name` 必填字符串；`progression` 必填且范围为 0.0–1.0（含边界），非法值显式拒绝；`modified` 必填 ISO 8601；`title`/`references` 可选；对外 JSON 不含顶层 `completed`（完成状态由 `progression` 表达）；详细 DTO/验收见 `41` §2.2/§8。

### 4.2 更新进度

- **PUT** `/api/v1/progression/{document_id}`
- **Header**: `If-Match: "W/\"2026-07-14T10:00:00Z\""`（上次拿到的 `updated_at`，可选；未来/P1–P2 可选，P0 不要求）
- **Body**（OPDS Progression 格式）:
```json
{
  "progression": 0.058,
  "references": ["#page=43"],
  "device": {
    "id": "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
    "name": "PDF Manager Web"
  }
}
```
- **Response** `200 OK`:
```json
{ "status": "synced", "modified": "2024-01-15T10:31:00Z" }
```

### 4.3 OPDS Feed 自动发现

在 OPDS Feed 中嵌入 Progression 端点链接，让兼容客户端自动发现：

```json
{
  "rel": "http://opds-spec.org/progression",
  "href": "/api/v1/progression/101",
  "type": "application/opds-progression+json"
}
```

### 4.4 获取所有文档的进度列表（增量同步）

- **GET** `/api/v1/progression?since_version=1024`
- **Response**：只返回 `sync_version > since_version` 的进度记录
- 用于客户端「自从上次同步以来，哪些文档的进度变了」

> 🔴 **游标已统一为服务端单调序列号**（见 `55-全局架构收敛决议` D-11）。
> 不使用 `?since=<ISO8601>`：设备时钟偏移或离线攒批会让时间戳游标**漏数据**。
> 客户端存储上次拿到的最大 `sync_version`，下次带上即可。

---

## 🖍️ 5. 高亮与注释（W3C Web Annotation + Readium Locator）

> W3C Web Annotation 规范：https://www.w3.org/TR/annotation-model/
> Locator fragments 规范：`readium.org/architecture/models/locators/`
> **PDF 适配**：`target.selector` 使用 PDF 页面坐标（Media Fragment URI），而非 EPUB 的 DOM 选择器。

### 5.1 Readium Locator 在标记中的角色

高亮/注释用 W3C Web Annotation 的 JSON-LD 作为数据模型，但其 `target.selector.value` 使用 Readium Locator 的 fragments 格式：

| 格式 | fragments 示例 |
|------|---------------|
| PDF | `"page=42"`、`"page=42&xywh=120,340,180,15"` |
| EPUB | `"#chapter1"`、`"#:~:text=重要的段落"` |
| 音频 | `"#t=67"` |

### 5.2 Web Annotation 核心结构

```json
{
  "@context": "http://www.w3.org/ns/anno.jsonld",
  "type": "Annotation",
  "motivation": "highlighting",      // "highlighting" | "commenting" | "bookmarking"
  "body": {
    "type": "TextualBody",
    "value": "用户的笔记文字",        // （仅当 motivation=commenting 时）
    "format": "text/plain"
  },
  "target": {
    "source": "/docs/101",           // 文档标识
    "selector": {
      "type": "FragmentSelector",
      "value": "page=42&xywh=120,340,180,15"  // PDF 坐标片段
    }
  }
}
```

### 5.3 创建高亮

- **POST** `/api/v1/documents/{doc_id}/annotations`
- **Body**（W3C Web Annotation）:
```json
{
  "@context": "http://www.w3.org/ns/anno.jsonld",
  "type": "Annotation",
  "motivation": "highlighting",
  "target": {
    "source": "/docs/101",
    "selector": {
      "type": "FragmentSelector",
      "value": "page=42&xywh=120,340,180,15"
    }
  },
  "body": {
    "type": "TextualBody",
    "value": "加速比 = 1/((1-α) + α/k)",
    "format": "text/plain"
  },
  "style": { "color": "#FFEB3B" }
}
```
- **Response** `201 Created`: 返回完整 Annotation，含服务端生成的 `id` 和时间戳。

> **`selector.value` 格式说明（PDF 专用）**：
> `page=42&xywh=120,340,180,15` 表示第 42 页，坐标 (x=120, y=340)，宽 180，高 15。
> 这是 Media Fragment URI 风格，替代 EPUB 的 DOM 选择器。

### 5.4 motivation 对照表（扩展）

| motivation | 本项目含义 | 对应 `annotation_type` | body 是否必需 |
|-----------|-----------|----------------------|--------------|
| `highlighting` | 高亮/划线 | `highlight` / `underline` / `squiggly` / `strikethrough` | 否 |
| `commenting` | 带文字笔记 | `note` / `sticky_note` / `freetext` | 是 |
| `bookmarking` | 书签 | `bookmark` | 否 |
| `drawing` | 图形标注 | `freehand` / `circle` / `rectangle` / `line` / `polygon` / `stamp` | 可选 |

### 5.5 创建标注（全类型）

Flutter 客户端可创建全类型。Web 端可创建文本型标注，图形型为只读渲染。

- **POST** `/api/v1/documents/{doc_id}/annotations`
- **Body**（W3C Web Annotation 扩展）:
```json
{
  "@context": "http://www.w3.org/ns/anno.jsonld",
  "type": "Annotation",
  "motivation": "drawing",
  "target": {
    "source": "/docs/101",
    "selector": {
      "type": "FragmentSelector",
      "value": "page=15"
    }
  },
  "body": [
    {
      "type": "TextualBody",
      "value": "这个公式重要",
      "format": "text/plain"
    },
    {
      "type": "Image",
      "value": "data:image/svg+xml;base64,...",
      "format": "image/svg+xml"
    }
  ],
  "style": {
    "type": "freehand",
    "color": "#FF0000",
    "strokeWidth": 2.0
  },
  "device": { "id": "urn:uuid:a1b2c3d4-..." }
}
```

### 5.6 获取文档所有标注

- **GET** `/api/v1/documents/{doc_id}/annotations`
- **Query 参数**:

| 参数 | 类型 | 说明 |
|------|------|------|
| `page_num` | int | 过滤：查询覆盖此页码的标注（含跨页高亮） |
| `page_num_range` | string | 精确范围过滤 `[42,43]`（跨页高亮专用，排雷三十八回应） |
| `type` | string | 过滤：标注类型，逗号分隔（如 `highlight,note`） |
| `color` | string | 过滤：颜色值（如 `#FFFF00`） |
| `motivation` | string | 过滤：动机（如 `highlighting`） |
| `tag` | string | 过滤：标签（如 `重要`） |
| `search` | string | 全文搜索标注内容 |
| `sort` | string | 排序：`created_at:desc` / `page_num:asc` / `modified:desc` |
| `page` | int | 分页页码（从 1 开始） |
| `limit` | int | 每页数量（默认 20，最大 100） |

> **排雷三十八实现**：`page_num` 查询时后端 SQL 使用 `WHERE page_num_range @> $page_num`（Postgres 范围包含运算符），跨页高亮 (page 42-43) 在查询 page 42 or 43 时均被返回。

- **Response** `200 OK` — W3C `AnnotationPage` 分页格式:
```json
{
  "@context": "http://www.w3.org/ns/anno.jsonld",
  "type": "AnnotationPage",
  "partOf": {
    "id": "/api/v1/documents/101/annotations",
    "totalItems": 42
  },
  "next": "/api/v1/documents/101/annotations?page=2&limit=20",
  "prev": null,
  "startIndex": 0,
  "totalItems": 42,
  "items": [ /* Annotation 数组 */ ]
}
```

> **分页格式**：遵循 W3C Web Annotation 的 `AnnotationCollection` + `AnnotationPage` 模型
> （`as:OrderedCollection` / `as:OrderedCollectionPage`）。
> `partOf` 指向完整集合，`next`/`prev` 用于翻页，`totalItems` 为总数。

### 5.7 更新/删除

- **PUT** `/api/v1/annotations/{id}`
  - **Header**: `If-Match: "W/\"2026-07-14T10:00:00Z\""`（上次拿到的 `modified_iso`；未来/P1–P2 可选，P0 不要求）
  - 更新 `body.value`、`style.color`、`stroke_data`
  - 冲突 → `412 Precondition Failed` + 服务端最新版本（未来/P1–P2；P0 不要求 If-Match/412）
- **DELETE** `/api/v1/annotations/{id}` — 软删除（`is_deleted=true`）

### 5.8 标注导出

- **GET** `/api/v1/documents/{doc_id}/annotations/export?format=json`
  - `format=json` — Readium Annotation Set JSON（标准格式，可导入其他阅读器）
  - `format=markdown` — Markdown 文件（人类可读，按页码组织）
  - `format=html` — HTML 文件（带样式，可直接打印）
- **Response** `200 OK`（`format=json`）:
```json
{
  "@context": "http://www.w3.org/ns/anno.jsonld",
  "type": "AnnotationSet",
  "about": {
    "dc:identifier": "urn:uuid:550e8400-...",
    "dc:format": "application/pdf",
    "dc:title": "深入理解计算机系统",
    "dc:creator": ["Randal E. Bryant"],
    "dc:date": "2016-11"
  },
  "first": "/api/v1/documents/101/annotations/export?format=json&page=1",
  "totalItems": 42,
  "items": [ /* Annotation 数组 */ ]
}
```

> **导出格式详见** `27-标注导出与迁移方案.md`

### 5.9 标注导入

- **POST** `/api/v1/documents/{doc_id}/annotations/import`
  - `multipart/form-data`, file (Readium Annotation Set JSON)
  - 服务端验证 JSON Schema，逐条导入标注
  - 冲突处理：按 `id` 去重，已存在的跳过

> **Web 端渲染**：GET 标注后，文本型 → CSS 绝对定位覆盖；图形型 → 读取 `stroke_data` 中的 SVG path 用 Canvas/SVG 绘制。Web 端无法创建手写/涂鸦，但可**完整展示**所有类型。详见 `30-标注渲染策略.md`。

---

## 📤 6. 文档上传（扩展）

> 🔴 **现行口径（2026-12-29，`55` D-50 / `72`）**：**P0 只上传原始 PDF**：`inbox/{drop_id}/original.pdf` → 服务端 `CopyObject` + SHA-256 → `raw/documents/{sha256}/original.pdf`（`16` S-4）。`yunge pack` 生成 BagIt + Readium 内容包（包内 `data/publication.json`）属于 **P1**，不得与 P0 原始上传混淆；旧 `upload`/`presign-upload`/`.bookpkg` 流程为历史。

### P0 原始 PDF 上传（现行契约；2026-12-30 补全）

> P0 只上传原始 PDF（`55` D-50）；`upload_intents` 已为 P0 baseline 表（`55` D-60）；P0 支持 S3 Multipart（`55` D-61）；路径与字段为本节契约。

| Method / path | 作用 | 约束 |
| :-- | :-- | :-- |
| `POST /api/v1/documents/uploads` | 创建上传意图并返回单次 PUT 或多部分上传模式 | JWT 认证；请求 `{ filename, content_type, size, sha256? }`；校验 `application/pdf`、声明大小与配额；单次：返回 `{ upload_id, drop_id, upload_mode:"single", upload_url, method:"PUT", required_headers, expires_at }`；Multipart（超过可配置阈值）：返回 `{ upload_id, drop_id, upload_mode:"multipart", part_size, expires_at }`；`drop_id` 与 `inbox/{drop_id}/original.pdf` 由服务端生成，**不接受客户端指定最终 key** |
| `PUT <upload_url>` | 单次模式：客户端直传 `inbox/{drop_id}/original.pdf` | 单对象、单方法、短期（15–60 分钟）；`Content-Type: application/pdf`；不经过应用节点 |
| `POST /api/v1/documents/uploads/{upload_id}/parts` | Multipart 模式：申请指定分片的预签名 URL | 仅 owner 且状态 `uploading`；请求 `{ part_numbers: [..] }`；返回 `{ parts: [{ part_number, url, required_headers, expires_at }] }`；分片号范围由服务端按声明大小/`part_size` 校验，单分片单 URL 短期，URL 绑定该 `upload_id` 与对象 Key |
| `PUT <part_url>` | Multipart 模式：CLI 直传单个分片 | 序列化分片 ETag 由客户端保存；失败可重试；不经过应用节点 |
| `POST /api/v1/documents/uploads/{upload_id}/complete` | 幂等触发完成/校验/归档 | 单次模式空 body；Multipart 模式提交 `{ parts: [{ part_number, etag }] }`；服务端先分页读取 `ListParts` 并核对分片清单（编号、ETag、分片大小、清单完整性，见下节），一致才 `CompleteMultipartUpload`，再走 `16` S-4 归档/校验；返回 `{ upload_id, status, document_id? }`；重复调用返回同一最终状态 |
| `POST /api/v1/documents/uploads/{upload_id}/abort` | 取消上传（幂等） | 仅 owner；业务终态置 `aborted`（幂等，重复调用返回同一终态）；尽力调用 `AbortMultipartUpload` 并清理 `inbox/` 临时对象；清理失败不改变业务终态、不得伪报清理完成，必须把失败持久化到 `upload_intents`（`error_code`/`updated_at`，保留行与 `s3_upload_id`/`drop_id`），由后台任务扫描非终态与所有 `aborted`/`failed`/`expired` 等终态行（`cleanup_pending` 为预留状态，不纳入当前扫描集合）（无专用清理标记时逐行按 `s3_upload_id`/`drop_id` 对账，不依赖 `error_code` 筛选）并重试（清理确认以对账为准：`inbox/` 用 `HeadObject`/`ListObjectsV2`；已知 `s3_upload_id` 的 MPU 必须先尝试调用 `AbortMultipartUpload`（不得因 `ListParts` 初始为空而跳过 Abort），Abort 后分页调用 `ListParts`：仍有分片则再次 `AbortMultipartUpload` 并重新分页 `ListParts`，直到分片列表为空（满足分片清理确认要求）；`AbortMultipartUpload`/`ListParts` 返回 `NoSuchUpload` 不得直接判定整个清理完成：须核对 `inbox/` 对象并按需清理，同时以 `inbox/{drop_id}/original.pdf` 为 Prefix 分页查询 `ListMultipartUploads`（每页最多 1,000 条；若 `IsTruncated` 为真，使用返回的 `NextKeyMarker`/`NextUploadIdMarker` 继续查询直到全部页读取完成），并对每条返回记录比较其 `Key` 是否与 `inbox/{drop_id}/original.pdf` 完全相等，只对 Key 完全匹配的未完成 MPU 以实际 UploadId 执行 `AbortMultipartUpload` 并用分页 `ListParts` 确认分片清理（不得把仅 Prefix 匹配的其他对象当成目标 MPU）；只有对象与相关 MPU 均完成清理确认后，才进入行删除判断，查询失败或无法确认时保留行等待后续重试；`ListMultipartUploads`（分页）只用于发现/核对未完成 MPU，不能替代已知 UploadId 的 Abort + `ListParts` 清理确认；不能用 `HeadObject` 确认 MPU；`error_code` 不假定区分上传失败与清理失败；S3 不可用或无法确认时保留行等待后续重试（不得删行）；`16` S-4、`04` §2.1.1/§2.1.5、`03` 故障矩阵） |
| `GET /api/v1/documents/uploads/{upload_id}` | 查询上传/归档状态 | 仅 owner；返回 `{ upload_id, status, upload_mode, part_size?, document_id?, expires_at }`；当前对外可返回状态 `created/uploading/uploaded/verifying/archiving/ready/expired/failed/aborted`；`cleanup_pending` 暂定为预留状态（2026-12-31 维护者决定），不属于当前 P0 正式状态机，不作为当前对外 API 状态返回（转换规则待维护者决策，见 `04` §2.1.1）；`ready` 时返回 `document_id` 与文件入口 |

- **权限与错误**：未认证 401；非本人/不存在 404（不泄露存在性）；非法状态转换 409（重复 `complete`/`abort` 按上表幂等返回同一最终状态，不属于状态冲突）；预签名过期 410；超过声明大小或配额 413；非 PDF 415；校验/分片列表不匹配 422（含 Multipart 分片清单核对不一致）；错误体统一 RFC 9457。
- **失败与幂等**：重复 `complete`/`abort` 幂等并返回同一最终状态/同一 `document_id`；服务重启从 `upload_intents` 恢复；归档失败可重试；`inbox/` 对象仅在正式对象校验成功后删除；`ready` 前不对客户端暴露文档；PG↔S3 失败/孤儿/GC 契约见 `04` §2.1.5。
- **Multipart 完成核对（2026-12-31 补全；同日补正分片大小与 Complete 清单来源；`55` D-61、`16` S-2.1/S-4）**：客户端提交的 `parts` 是完成请求的候选清单；服务端从 `ListParts`（单页最多 1,000，必须取完全部页）取得**实际上传分片状态**用于核验，逐项核对：`part_number` 必须为 `1..n` 连续序列（无缺号/跳号；`n` 由 `declared_size` 与 `part_size` 决定）；每个提交的 `ETag` 与对应实际分片一致；分片大小符合预期（非末片必须等于 `part_size` 且满足存储供应商最小分片大小限制；末片 = `declared_size - part_size×(n-1)` 且 > 0；所有分片大小之和必须等于 `declared_size`）；清单完整（无遗漏已上传分片，也无未提交的实际分片）；`part_size`、最大分片数、单片大小上限与对象总大小上限由存储适配层按实际供应商限制校验，不依赖 `CompleteMultipartUpload` 失败才发现。核对一致后，服务端以**客户端提交清单**的 `part_number + ETag` 按 `part_number` 升序构造 `CompleteMultipartUpload` 请求；**不得不加区分地直接把 `ListParts` 返回结果当作 Complete 请求清单**。不一致时拒绝完成（复用既有 `422` 校验/分片列表不匹配语义，不新增错误体系；更精确的 `type`/细分错误码由维护者决定），不调用 `CompleteMultipartUpload`、不创建/修改 `documents`、不置 `ready`，`upload_intents` 保持现有非终态，已上传分片与 `inbox/` 对象保留供客户端修正后重试或按过期/TTL 清理（`04` §2.1.1/§2.1.5）。**ETag 只用于分片状态核对，不是整文件内容校验值**（`16` S-2.1）；`CompleteMultipartUpload` 成功后仍按 `16` S-4 执行 `HeadObject` + 整文件流式 SHA-256，SHA-256 与声明值不一致时不提交。
- **`abort` 与物理清理（2026-12-31 补全；同日补清理责任闭环；同日补清理确认方式与 `error_code` 边界）**：`abort` 的幂等结果是业务终态 `aborted`；`AbortMultipartUpload` 与 `inbox/` 对象删除是尽力清理，失败时不得回滚业务终态、不得在响应或日志中伪报“已清理”，必须**持久化失败**到 `upload_intents`（现有 `error_code`/`updated_at`；清理确认前保留行与 `s3_upload_id`/`drop_id`，删除前提见 `04` §2.1.1），由后台任务对非终态与所有 `aborted`/`failed`/`expired` 等终态行（`cleanup_pending` 为预留状态，不纳入当前扫描集合）（无专用清理标记时逐行按 `s3_upload_id`/`drop_id` 对账，不依赖 `error_code` 筛选）重试清理（`16` S-4、`03` 故障矩阵）；清理完成以 S3 对账为准：`inbox/` 对象用 `HeadObject`（确认不存在）或 `ListObjectsV2(inbox/{drop_id}/)` 为空确认；**Multipart Upload 不能用 `HeadObject` 确认**——已知 `s3_upload_id` 时**必须先尝试调用 `AbortMultipartUpload`**（不得因 `ListParts` 初始为空而跳过 Abort），Abort 后分页调用 `ListParts`：仍有分片则再次 `AbortMultipartUpload` 并重新分页 `ListParts`，直到分片列表为空（满足分片清理确认要求；并发分片上传期间一次 Abort 成功不等于资源已清理）；`AbortMultipartUpload` 或 `ListParts` 返回 `NoSuchUpload` **不得直接判定整个清理完成**（也可能表示无效 UploadId 或已 Complete，且不能证明 `inbox/` 对象已删）：须检查对应 `inbox/` 对象是否存在并按对象清理流程处理，同时以 `inbox/{drop_id}/original.pdf` 为 Prefix 分页查询 `ListMultipartUploads`（每页最多 1,000 条；若 `IsTruncated` 为真，使用返回的 `NextKeyMarker`/`NextUploadIdMarker` 继续查询直到全部页读取完成），并对每条返回记录比较其 `Key` 是否与 `inbox/{drop_id}/original.pdf` 完全相等，只对 Key 完全匹配的未完成 MPU 执行 `AbortMultipartUpload`，再用分页 `ListParts` 确认分片清理（不得把仅 Prefix 匹配的其他对象当成目标 MPU）；只有对象与相关 MPU 均完成清理确认后，才进入行删除判断，查询失败或无法确认时保留行等待后续重试；`ListMultipartUploads`（分页读取全部）可用于发现/核对未完成 MPU，但不能替代对已知 UploadId 的 Abort + `ListParts` 清理确认；`error_code` 是通用错误字段，**不能假定能区分“上传失败”与“清理失败”，清理是否完成不得仅凭 `error_code` 判断**；S3 不可用或无法确认时保留行等待后续重试（不得删行；`04` §2.1.1）。重复 `abort` 返回同一 `aborted` 终态，不因清理是否完成而改变。业务终态、物理清理完成、行可删除是三个独立判定，`status='aborted'` 不表示清理已完成。`upload_intents.status` 中 `cleanup_pending` 暂定为**预留状态**（2026-12-31 维护者决定）：不属于当前 P0 正式状态机，不作为当前对外 API 状态返回；其进入/退出条件、失败重试、终态与多实例行为等状态机规则继续**待维护者决策**（`04` §2.1.1 保留状态值与历史说明），本节不新增状态转换。
- **重复上传**：同用户重复上传相同 `source_sha256` 的响应语义（返回已有文档或 409）**待决策**；不得产生重复 `documents`/重复对象（`04` §2.1.5）。
- **Multipart 清理**：过期未完成的 Multipart 由服务端后台任务按 TTL 中止（`AbortMultipartUpload`）并清理 `inbox/`，不依赖 S3 事件通知；阈值/分片大小/并发数为服务端可配置项（默认值实现前按真实 PDF 与 R2/B2 实测锁定）。
- **大小与配额**：P0 原始 PDF 上限与用户配额数值仍待维护者决定（`17` 待选择）；P1 内容包 64 MiB 不适用于 P0 原始 PDF。预签名 PUT 受供应商限制时不能替代服务端检查，归档前必须 `HeadObject` 复核实际大小。
- **不提供**：服务端 `multipart/form-data` 代理接收原始文件、客户端指定 `raw/` Key、长效（7 天）预签名；S3 Multipart 由服务端控制、CLI 直传分片。
- **待核对（S3 归档审查 I-002）**：`16` §S-4 与 `17` §6.1 把 `POST /api/v1/inbox/scan` 列为归档兜底触发，但本节与「路由全景」均未定义该端点（认证/幂等/扫描范围/响应）；另：`07` §6.1 的 `GET /api/v1/documents/{id}/file` 未列入「路由全景」。是否属 P0 交付面待维护者确认；确认前本节不新增路由，`complete` + 低频轮询仍可独立完成归档兜底。

### 版本化内容包上传（P1；拟定 API，非 P0）

| Method / path | 作用 | 约束 |
| :-- | :-- | :-- |
| `POST /api/v1/documents/imports/presign` | 创建 `import_jobs`、登记 `pack_id`/size/package SHA-256，返回短期 S3 staging URL | 认证后 owner 由 token 决定；不接受客户端指定最终 object key；仅 P1 内容包（≤64 MiB） |
| `PUT <presigned-url>` | CLI 将内容包直接上传 S3 staging | URL 短期、单对象、私有桶；上限 64 MiB；checksum 必须匹配 |
| `POST /api/v1/documents/imports/{job_id}/complete` | 触发包校验、PG projection 导入和活动版本提交 | 幂等；校验失败保留旧 active version |
| `GET /api/v1/import-jobs/{id}` | 查询导入阶段与错误 | `pending → verifying → importing_projection → ready/failed` |

提交成功后，PG 在短事务切换 `active_content_version` 并写 package-reference outbox（只含 package key/checksum/version，不含正文）。应用侧 connector 用该引用通知独立 Tantivy 导入同一内容包；引擎不连 PG。客户端可按授权下载相同 package 构建 SQLite FTS。详见 `72` / `73` / `55` D-33。

> **待核对（S3 归档审查 I-008）**：本段“独立 Tantivy 导入”为 `55` D-62/D-63 之前的表述；现行状态是 PG 默认（`native` 可选 PGroonga）+ 第三方首选候选 SeekStorm 且 `external` 暂缓，Tantivy/Groonga 降为历史/备选。本段措辞需按现行决策核对，导入协议与 outbox 契约不变。

### 历史原始文件上传草案（不实施）

> 以下 `presign-upload` / `confirm` / 原始文件 multipart 流程已由上方 D-33 内容包导入 API 取代，只作历史参考。
>
> ```
> POST /api/v1/documents/presign-upload → 返回 S3 预签名 PUT URL（7天有效，排雷十二已修正）
> 客户端直接 PUT 到 S3 → 完全绕过 VPS → 省带宽、不占 Tokio Worker
> POST /api/v1/documents/confirm → 服务端提取并保存原文/页定位；所选搜索后端建立索引（后端待定）
> ```
>
> 小文件（例如 EPUB，大小阈值待部署资源验证）可直接用 `POST /api/v1/documents/upload`（multipart），走传统路径。

- **POST** `/api/v1/documents/presign-upload`
  - `{ "filename": "book.pdf", "content_type": "application/pdf", "size": 104857600 }`
  - Response: `{ "upload_url": "https://s3.example.com/...?Sig=...", "expires_in": 604800, "doc_id": null }`
  - 客户端拿到 `upload_url` 后直接 `PUT` 文件到 S3
- **POST** `/api/v1/documents/confirm`
  - `{ "s3_key": "uploads/xxx/book.pdf", "title": "深入理解计算机系统", "tags": ["CS"] }`
  - 服务端验证 S3 文件存在 → INSERT documents (status='processing') → 后台提取原文；搜索索引交给所选 backend（待选）
  - Response: `{ "doc_id": 42, "status": "processing" }`
- **POST** `/api/v1/documents/upload`
  - `multipart/form-data`, file (pdf/epub) + title + tags
  - 用于小文件。大小阈值须按目标部署资源和网关限制验证；大文件可走 presign-upload 路径
  - 服务端自动检测文档类型，能力范围内直接处理（路径 A），超范围的返回提示
  - 路径 A 不产生分页文件（pages/images/thumbs），前端用 PDF.js HTTP Range 请求 original.pdf
- **POST** `/api/v1/documents/import`
  - `multipart/form-data`, file (.bookpkg) — 历史：CLI 预处理书籍包导入
  - 服务端解包：元数据 → documents 表 + 逐页原文/定位数据 → 内容存储 + 文件 → S3；正文搜索索引按所选 backend 契约另行生成
- **PUT** `/api/v1/documents/{doc_id}/pages`
  - （历史）`multipart/form-data`, file (.bookpkg) — 旧路径 A → B 升级；已被 P1 内容包流程取代
  - 要求 `import_source = 'A'`，只解析 pages/images/thumbs，不重建文档记录
  - 成功后 `import_source` 更新为 `'B'`
- **GET** `/api/v1/documents/{id}/status`
  - 状态: `processing` → `ready` → `error`
  - `error` 时附带 `hint` 字段提示下一步操作

---

## 📎 6.1. 文档内容访问（扩展）

> 🔴 **现行口径（2026-12-30，`55` D-38/D-50）**：文件交付**不代理文件流**。服务端在鉴权与归属校验后返回 `302`，`Location` 为 15–60 分钟预签名 URL（`direct_s3`）或 `edge_cdn` 签名 URL；响应 `Cache-Control: private, no-store`。**不缓存预签名 URL**（不使用 Redis/PG 7 天缓存），不把预签名 URL 写入数据库。
>
> `Range`/`206`/`416`/`Content-Range`/`Accept-Ranges`/`Content-Length` 由最终对象存储/CDN 按 HTTP 处理，服务端不解析 Range、不代理；浏览器/Flutter/OPDS 跟随 302 的行为按 `16` S-5 实测。

| API | 说明 |
|-----|------|
| **GET** `/api/v1/documents/{id}/file` | 文档原始文件入口：鉴权 + 归属 → `302` 短期预签名 URL（`private, no-store`）；客户端直连对象存储 |
| **GET** `/api/v1/files/{*s3_key}` | 统一文件入口：鉴权 + 归属/路径检查 → `302`；**不是服务端文件代理**，不得匿名或越权前缀 |
| **GET** `/api/v1/documents/{id}` | 元数据与文件入口说明，不返回长效直连凭证 |

> P0 不提供分页图片/缩略图/内容包文件接口；旧 manifest / `pages?format=url` / cover / `pdf_url` 为历史设计（见下）。

### 历史文件访问草案（不实施）

> ⚠️ 以下 manifest / `pages?format=url` / cover / `pdf_url`（7 天预签名）/ `/files/{s3_key}` 代理等均为旧设计，与现行 302 短期 URL 冲突，仅作历史参考。

| API | 说明 |
|-----|------|
| **GET** `/api/v1/documents/{id}/manifest` | 文件清单 JSON（import_source + pages/images/thumbs 路径）。客户端首请求，判断走 PDF.js Range 还是直接 GET 单页 |
| **GET** `/api/v1/documents/{id}/pages?format=url` | 返回所有页面的完整 URL 列表（Flutter 客户端一次性获取，缓存 7 天） |
| **GET** `/api/v1/documents/{id}/cover` | 封面（→ 302 → CDN/S3） |
| **GET** `/files/{s3_key}` | 旧文件代理端点 → 302 → CDN/S3 |

> 前端 HTML：`<img src="/files/{doc_id}/thumbs/001.jpg">`、`<embed src="/files/{doc_id}/pages/001.pdf">`
> Flutter：`GET /api/v1/documents/{id}/pages?format=url` 一次性拿全部 URL 存本地。

**GET /api/v1/documents/{id}/manifest 响应示例**：

```json
// 路径 A（服务端直接上传，无分页文件）
{
  "doc_id": "550e8400-...",
  "import_source": "A",
  "page_count": 200,
  "pdf_url": "https://cdn.example.com/550e8400.../original.pdf?Sig=AAA",
  "files": {
    "cover": "cover.jpg",
    "original": "original.pdf",
    "content": { "1": "content/001.tsv",  "2": "content/002.tsv", ... },
    "pages": null,
    "images": null,
    "thumbs": null
  }
}

// 路径 B 或升级后
{
  "doc_id": "550e8400-...",
  "import_source": "B",
  "page_count": 200,
  "pdf_url": "https://cdn.example.com/550e8400.../original.pdf?Sig=AAA",
  "files": {
    "cover": "cover.jpg",
    "original": "original.pdf",
    "pages":  { "1": "pages/001.pdf",  "2": "pages/002.pdf", ... },
    "images": { "1": "images/001.webp", "2": "images/002.webp", ... },
    "thumbs": { "1": "thumbs/001.jpg",  "2": "thumbs/002.jpg", ... }
  }
}
```

> `pdf_url` = S3 预签名 URL，有效期 7 天（AWS SigV4 硬上限）。前端直接传给 PDF.js，绕过 `/files/*` 302 端点。
> 如果浏览器 302 跨域丢失 Range 头（Safari/iOS WebKit 已知问题），此字段是兜底方案。
```

### 文件路由的 URL 编码（参考 r2-streamer-js）

> **参考**：[r2-streamer-js](https://github.com/edrlab/r2-streamer-js) `server-pub.ts` 使用 Base64 编码文件路径作为 URL 段，避免特殊字符问题。

本项目采用类似的策略：S3 key 中的 `{doc_id}` 是 UUID（无特殊字符），但如有需要可启用 Base64 编码模式：

```rust
/// S3 key 编码（可选 Base64 模式）
pub fn encode_file_key(s3_key: &str) -> String {
    // 默认：直接使用 s3_key（UUID 格式无特殊字符）
    // 如 s3_key 含中文/特殊字符，启用 Base64：
    // base64::encode(s3_key).replace('/', '_').replace('+', '-')
    s3_key.to_string()
}
```

---

## 🔐 7. 认证模块（扩展）

> **完整设计见** `15-认证与安全.md`。此处仅列出端点摘要。
>
> 认证方案：**JWT（HS256，24h，Claims 含 `uid`/`sub`/`tv`；每次认证按 `uid` 查主键 `users.token_version/is_active`）+ P1 API Key（SHA256 存储）**（`55` D-04；2026-12-30 拍板）。Session Token（Redis）已废除，仅保留在 `15` 的历史设计记录中。

| 方法 | 路径 | 说明 |
|------|------|------|
| **POST** | `/api/v1/auth/register` | 首个管理员：仅 `users` 为空时允许（事务/锁防并发），注册即登录返回 token 与管理员角色；之后关闭公开注册 → 403 |
| **POST** | `/api/v1/auth/login` | 登录（邮箱/用户名 + 密码）→ 返回 `{ token, user }`；JWT 含 `uid/sub/tv` |
| **POST** | `/api/v1/auth/logout` | `204`；客户端丢弃 JWT；服务端不建黑名单，旧 token 到 exp（≤24h）前仍有效 |
| **GET** | `/api/v1/auth/me` | 获取当前用户信息 |
| **PUT** | `/api/v1/auth/password` | 验旧密码；同事务更新 Argon2id 哈希 + `token_version += 1`，全部旧 token 立即失效（踢出所有设备） |
| **GET** | `/api/v1/auth/api-keys` | **P1**：列出 API Key |
| **POST** | `/api/v1/auth/api-keys` | **P1**：创建 API Key（明文仅展示一次） |
| **DELETE** | `/api/v1/auth/api-keys/{id}` | **P1**：删除 API Key |

---

## 📖 8. 自定义词典管理（旧版草案，非当前 API）

> 应用层 Jieba 自定义词典管理属于旧方案，当前不实现这些路由。若选定的数据库扩展或搜索引擎需要词典维护，应采用其原生管理方式或另行设计受控的运维 API。
>
> 历史路由：`GET/POST /api/v1/dictionaries`、`POST /api/v1/dictionaries/import`、`GET /api/v1/dictionaries/export`、`DELETE /api/v1/dictionaries/{id}`。不要生成或实现为当前 API。

---

## ⚙️ 9. 后台管理（扩展）

> 应用层 segmenter/词典管理路由属于旧方案，不列为当前 API。

- **GET/PUT** `/api/v1/admin/search-engine` — 仅为候选路由；须待后端选型和 adapter 实现后定义。
- **GET** `/api/v1/admin/metrics`

---

## 🏥 10. 健康检查

- **GET** `/health` → `{ "status": "ok", "db": "ok", "redis": "ok", "s3": "ok" }`

---

# 第三部分：第三方阅读器同步兼容层（可选）

> 以下协议与 OPDS 完全独立，用于让第三方阅读器（KOReader 等）也能同步进度。

## 📡 KOReader Sync Protocol（推荐）

KOReader 有一套轻量的专属同步 API。可通过 Docker 自建 `koreader-sync-server`。

- **项目地址**：https://github.com/koreader/koreader-sync-server
- **Docker 部署**：`ghcr.io/koreader/koreader-sync-server`
- **作用**：KOReader 多设备间进度秒级同步
- **本项目如何对接**：KOReader 通过 OPDS 从本项目获取 PDF，通过自建 sync-server 同步进度

## 📂 WebDAV 方案（最通用）

绝大多数第三方阅读器（静读天下 Moon+ Reader、KOReader、KyBook 3 等）支持 WebDAV 同步。

- **原理**：阅读器将进度/书签打包为 JSON/SQLite 文件，通过 WebDAV 上传/下载
- **缺点**：不同阅读器间不互通（静读天下的进度 ≠ KOReader 的进度）
- **本项目如何对接**：可部署 WebDAV 服务（如 Nginx + WebDAV 模块），让用户的第三方阅读器自行同步

---

## 🔀 11. 内容协商

| Accept 头 | 格式 | 适用路由 |
|-----------|------|---------|
| `application/atom+xml` | OPDS 1.2 Atom Feed | `/opds/catalog*` |
| `application/opds+json` | OPDS 2.0 JSON-LD | `/opds/v2/*` |
| `application/opensearchdescription+xml` | OpenSearch | `/opds/search` |
| `application/json` | 默认 JSON | `/api/v1/*` |
| `application/ld+json` | W3C Annotation | `/api/v1/annotations/*` |

---

## 📊 12. 路由对照表

| 功能 | 路由 | 协议归属 |
|------|------|---------|
| 书目浏览 | `GET /opds/catalog/*` | **OPDS 1.2 标准** |
| 书目浏览 | `GET /opds/v2/catalog` | **OPDS 2.0 标准** |
| 全文搜索 | `GET /opds/catalog/search` | **OPDS 1.2 + OpenSearch** |
| PDF 下载 | `GET /opds/acquisition/:id` | **OPDS 1.2 标准** |
| 进度同步 | `GET/PUT /api/v1/progression/:id` | **OPDS Progression 草案** |
| 增量同步 | `GET /api/v1/progression?since_version=...` | **OPDS Progression 草案** |
| 高亮/注释/书签 | `/api/v1/annotations/*` | **W3C Web Annotation + Locator fragments** |
| 上传 | `/api/v1/documents/upload` | 私有 API |
| ~~词典~~ | ~~`/api/v1/dictionaries/*`~~ | 旧版应用层分词草案；不属于当前 API |
| 管理 | `/api/v1/admin/*` | 私有 API |
| 认证 | `/api/v1/auth/*` | 私有 API |
| 设备管理 | `DELETE /api/v1/devices/:id` | 排雷二十六回应：用户手动踢掉幽灵设备 |

---

## 🔗 13. 第三方阅读器兼容

实现 OPDS 后，以下阅读器可直接接入**书目浏览和下载**：

| 阅读器 | 平台 | OPDS 支持 | 同步方式 |
|--------|------|----------|---------|
| **KOReader** | 桌面/手机/E-ink | OPDS 1.2 | KOReader Sync Server 或 WebDAV |
| **FBReader** | 全平台 | OPDS 1.2 + 2.0 | 无内置同步 |
| **Marvin** | iOS | OPDS 1.2 | 无内置同步 |
| **Calibre** | 桌面 | OPDS 1.2 客户端 | 无内置同步 |
| **静读天下 Moon+** | Android | OPDS 1.2 | WebDAV |
| **自研 Flutter 客户端** | 全平台 | OPDS 2.0 + 私有 API | Readium Locator + Web Annotation |

> **第三方阅读器的进度同步 ≠ 本项目高亮/注释同步**。KOReader 等通过自带 sync-server/WebDAV 同步进度；高亮/注释只能通过本项目的 W3C Web Annotation API。

---

## 📚 14. Readium 生态参考资料

| 资源 | 地址 | 用途 |
|------|------|------|
| **Readium 架构总览** | `github.com/readium/architecture` | 理解 Streamer / Navigator / Publication Server 分工 |
| **WebPub Manifest 规范** | `github.com/readium/webpub-manifest` | 图书元数据的 JSON 清单格式（`readingOrder`, `resources`） |
| **OPDS 2.0 规范** | `specs.opds.io/opds-2.0.html` | 分发协议：目录 Feed + 获取链接 |
| **Readium Locator 规范** | `readium.org/architecture/models/locators/` | 进度定位数据结构（position, progression, totalProgression） |
| **W3C Web Annotation** | `w3.org/TR/annotation-model/` | 高亮/注释的标准 JSON-LD 模型 |
| **Readium Kotlin Toolkit** | `github.com/readium/kotlin-toolkit` | Android 客户端参考实现（如何生成 Locator） |

> **WebPub Manifest** 在本项目中的意义：PDF 的 `readingOrder` 就是页面列表（`page=1` 到 `page=N`），`resources` 包含封面图片、字体等。可在 `/opds/v2/catalog` 中嵌入 WebPub Manifest 链接，让 Readium 兼容阅读器直接理解文档结构。

---

## 🏥 15. 健康检查端点

- **GET** `/health`
- **Auth**: 无

```json
{
  "status": "healthy",
  "version": "0.1.0",
  "uptime": "2d3h15m",
  "checks": {
    "database": "ok",
    "redis": "ok",
    "s3": "ok"
  }
}
```

| 字段 | 说明 |
|------|------|
| `status` | `"healthy"` 或 `"degraded"`（部分依赖不可用） |
| `checks.database` | `"ok"` / `"down"` |
| `checks.redis` | `"ok"` / `"down"`（不可用时降级到 PG，系统仍可用） |
| `checks.s3` | `"ok"` / `"down"` |

---

## 📐 16. API 版本策略

| 内容 | 策略 |
|------|------|
| **URL 版本** | `/api/v1/`、`/api/v2/`（用于破坏性变更） |
| **OPDS 路由** | 无版本号（协议自带版本） |
| **旧版本维护** | 至少 6 个月，通过 `Deprecation` header 通知 |
| **废弃标记** | `Deprecation: true` + `Sunset: <ISO8601>` header |

> 首个破坏性 API 变更时升级到 `/api/v2/`，同时保持 `/api/v1/` 可用至少 6 个月。

### 16.1 版本化媒体类型（吸收 koreader-sync-server 设计）

> 参考: https://github.com/koreader/koreader-sync-server  `syncs_controller.lua` — KOReader 使用 `application/vnd.koreader.v1+json`，在 MIME 类型中包含版本号
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §36 优点1

**设计决策**：为自定义 API 响应定义版本化媒体类型，确保未来协议升级时的向后兼容性。

```
标准 OPDS：application/opds+json        （OPDS 2.0 规范自带版本）
自定义 API：application/vnd.book-server.v1+json  （本项目自定义版本）
KOReader： application/vnd.koreader.v1+json     （第三方协议）
```

```rust
// src/http/mime_types.rs
pub const BOOK_SERVER_V1: &str = "application/vnd.book-server.v1+json";
pub const OPDS_JSON: &str = "application/opds+json";
pub const OPDS_XML: &str = "application/atom+xml";
```

---

## 📡 17. SSE 实时通知（Phase 2）

- **GET** `/api/v1/events`
- **Accept**: `text/event-stream`
- **Auth**: `Authorization: Bearer <token>`

```
event: annotation-created
data: {"document_id": 101, "annotation_id": "urn:uuid:abc123", "page_num": 42}

event: progression-updated
data: {"document_id": 101, "progression": 0.58, "device_id": "urn:uuid:..."}

event: keepalive
data: {}
```

> 基于 `37-事件总线与副作用.md` 的 `SseNotifier` 订阅者。MVP 可跳过。

---

## 🔍 18. 文档内搜索（In-Publication Search）

> 参考：[Readium Search Service 提案](https://github.com/readium/architecture) `proposals/007-search-service.md`

- **GET** `/api/v1/documents/{id}/search?q=keyword&page=1`
- **Auth**: Bearer Token 或 API Key

```json
{
  "query": "人工智能",
  "totalResults": 15,
  "results": [
    {
      "locator": {
        "href": "page_042.pdf",
        "type": "application/pdf",
        "locations": {
          "fragments": ["page=42"],
          "position": 42,
          "progression": 0.057
        },
        "text": {
          "before": "...传感器网络的",
          "highlight": "人工智能",
          "after": "技术正在改变..."
        }
      },
      "score": 0.98
    }
  ]
}
```

> 与跨文档搜索（`/api/v1/search`）的区别：本端点限定单个文档，返回精确的 Locator 位置，用于"在当前书内搜索"。

---

## 📝 19. OPDS Progression — Scroll to Text Fragment 支持

> 参考：[OPDS Progression 草案](https://github.com/opds-community/drafts.git) `opds-progression-1.0.md`
>
> EPUB 文档的 `references` 字段支持 WICG Scroll to Text Fragment：

```json
{
  "progression": 0.0175,
  "references": [
    "chapter1.html#:~:text=It%20was%20expected",
    "chapter1.html#par36"
  ]
}
```

> PDF 文档使用 `#page=N` fragment；EPUB 文档使用 `chapter.html#:~:text=xxx` 提供比页码更精确的定位。

---

## 📋 20. Export Content-Type 规范

| 导出格式 | Content-Type |
|---------|-------------|
| Readium Annotation Set | `application/vnd.readium.annotation-set+json` |
| Markdown | `text/markdown` |
| HTML | `text/html` |
| OPDS 1.2 Feed | `application/atom+xml` |
| OPDS 2.0 Catalog | `application/opds+json` |
