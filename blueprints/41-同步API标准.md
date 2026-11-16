# Book Server API 规范 v1 — 对外发布标准

> **定位**：本文档是**对外发布的 REST API 规范**，供第三方开发者、阅读器客户端、脚本工具、浏览器插件接入本服务。
> **核心标准**：**W3C Web Annotation** + **OPDS Progression 草案**。前者定义标注/高亮/书签的数据模型，后者定义阅读进度的交换格式。
> **辅助实现**：Readium Locator 用于内部位置定位（被 W3C Annotation 的 `target` 和 OPDS Progression 的 `locator` 字段引用），开发者无需直接操作 Locator 结构。
> **版本**：`v1`（`/api/v1/` 前缀）
> **⏸ 正文搜索接口冻结（2026-11-16）**：`POST /api/v1/search` 的检索能力仍待 3 项决策（见 `54-搜索架构ADR与PoC.md` §14）；**内容同步契约（`raw_text` 下发）已定，不受影响**。
> **参考基准**：
> - [w3c/web-annotation](https://github.com/w3c/web-annotation) `model/wd/index.html` — W3C Web Annotation 规范
> - [opds-community/drafts](https://github.com/opds-community/drafts.git) `opds-progression-1.0.md` — OPDS Progression 草案
> - [readium/architecture](https://github.com/readium/architecture) `models/locators/` — Readium Locator 规范
> - [gotson/komga](https://github.com/gotson/komga) `komga/src/main/kotlin/org/gotson/komga/interfaces/api/kosync/` — KOReader Sync 参考实现
> - [koreader/koreader-sync-server](https://github.com/koreader/koreader-sync-server) `syncs_controller.lua` — KOReader 官方同步协议
> - [BigBlueHat/annotator-pouchdb](https://github.com/BigBlueHat/annotator-pouchdb) `index.js` — PouchDB 离线标注 + CouchDB 同步模式参考
> **更新日期**：2026-07-16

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
│  │ • 书签 (Bookmark)   │    │ • 完成状态 (Completed)      ││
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
| **OPDS Progression** | 阅读进度的**交换格式** | Locator 无设备追踪、无 modified 时间戳、无完成状态，不适合同步协议 |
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
          "https://api.example.com/api/v1/sync/annotations?since=2026-07-01T00:00:00Z"
     ```

3. **增量同步极简**
   - 只有一个参数：`?since_version={server_version}`
   - 服务端返回该时间后所有变更（创建/修改/删除）
   - 无 SyncToken、无 continuation token、无 cursor、无版本号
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

> **设计原则**：OPDS Progression 是比 Readium Locator 更适合**同步交换**的格式。它在 Locator 基础上增加了 `device` 追踪、`modified` 时间戳、`progression` 百分比，以及 `references` 精确位置引用。
>
> 开发者在 API 层操作的是 OPDS Progression 结构，Readium Locator 作为其 `locator` 子字段被内部引用。

```json
{
  "title": "第 3 章 - 程序的机器级表示",
  "modified": "2026-07-14T12:00:00Z",
  "device": {
    "id": "urn:uuid:device-pixel8-abc123",
    "name": "Pixel 8"
  },
  "progression": 0.345,
  "locator": {
    "href": "chapter3.xhtml",
    "type": "application/xhtml+xml",
    "locations": {
      "fragments": ["#section2"],
      "progression": 0.35,
      "position": 3,
      "totalProgression": 0.345
    },
    "text": {
      "before": "前文内容...",
      "highlight": "当前章节标题",
      "after": "后文内容..."
    }
  },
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
| `device.id` | ✅ | 设备唯一标识（URI 格式，如 `urn:uuid:...`） |
| `device.name` | 🟡 | 人类可读设备名 |
| `progression` | ✅ | 整书进度 0.0 ~ 1.0 |
| `locator` | ✅ | Readium Locator 对象（见下方 2.3） |
| `references` | 🟡 | 精确位置引用数组（URI 片段或页码） |

**进度同步请求体**（PUT `/api/v1/progression/{doc_id}`）：

```json
{
  "progression": 0.345,
  "locator": {
    "href": "chapter3.xhtml",
    "type": "application/xhtml+xml",
    "locations": {
      "fragments": ["#section2"],
      "progression": 0.35,
      "position": 3
    }
  },
  "device": {
    "id": "urn:uuid:device-pixel8-abc123",
    "name": "Pixel 8"
  },
  "references": ["chapter3.xhtml#section2"]
}
```

### 2.3 Readium Locator（位置定位）

**规范**：https://readium.org/architecture/models/locators/

> **定位**：Locator 是**底层位置语言**，被 W3C Web Annotation 的 `target.selector` 和 OPDS Progression 的 `locator` 字段引用。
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

## 三、增量同步 API

### 3.1 拉取变更（Pull）

```
GET /api/v1/sync/annotations?document_id={doc_id}&since={iso8601}
```

**参数**：

| 参数 | 类型 | 必需 | 说明 |
|------|------|:---:|------|
| `since` | ISO 8601 | ✅ | 客户端上次同步时间（含时区） |
| `document_id` | int | 🟡 | 限定某文档，不传则返回全部 |
| `include_deleted` | bool | 🟡 | 是否包含软删除记录（默认 true） |

**响应**：

```json
{
  "items": [
    { /* Annotation 1 */ },
    { /* Annotation 2（软删除）*/ }
  ],
  "latest_version": 1056
}
```

**客户端策略**：
1. 记录本次响应的 `latest_version`
2. 下次请求用 `?since_version={上次latest_version}`
3. 处理 `items` 中的每条记录：
   - 有 `metadata.deleted=true` → 删除本地副本
   - 无 `metadata.deleted` → 创建或更新本地副本（以 `id` 为主键）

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
  "locator": {
    "href": "chapter3.xhtml",
    "type": "application/xhtml+xml",
    "locations": {
      "fragments": ["#section2"],
      "progression": 0.35,
      "position": 3
    }
  },
  "device": {
    "id": "urn:uuid:device-pixel8-abc123",
    "name": "Pixel 8"
  },
  "references": ["chapter3.xhtml#section2"],
  "completed": false
}
```

**GET 响应**（OPDS Progression 格式）：

```json
{
  "progression": 0.345,
  "locator": { /* Readium Locator */ },
  "device": {
    "id": "urn:uuid:device-pixel8-abc123",
    "name": "Pixel 8"
  },
  "references": ["chapter3.xhtml#section2"],
  "completed": false,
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

### 4.2 为什么不用版本号？

| | 版本号（_rev） | LWW（modified 时间戳） |
|---|:---:|:---:|
| 服务端复杂度 | 高（需维护递增版本、处理并发） | 低（只比较时间戳） |
| 客户端复杂度 | 中（需处理冲突、合并） | 低（时间不对就放弃） |
| 离线场景 | 复杂（离线期间版本号可能分叉） | 简单（时间戳天然单调） |
| 多设备冲突 | 需人工干预或自动合并算法 | 自动解决（时间新的赢） |
| 调试难度 | 难（需追踪版本链） | 易（看谁的时间戳新） |

> **适用场景**：个人书库（日活 <50），冲突概率极低。LWW 足够。
> **不适用场景**：多人协作编辑同一文档（如 Google Docs），此时需要 OT/CRDT。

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

### 5.1 方式一：Session Token（推荐用于 Web/Flutter）

```
Authorization: Bearer {session_token}
```

- 通过 `POST /api/v1/auth/login` 获取
- 有效期 7 天，每次请求自动续期
- 存储于 Redis，服务端可随时作废

### 5.2 方式二：API Key（推荐用于第三方阅读器/脚本）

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
"""极简同步脚本：拉取自上次同步后的所有标注变更"""

import requests, json, os
from datetime import datetime, timezone

API = "https://your-server.com/api/v1"
TOKEN = os.environ["BOOK_API_KEY"]
SINCE_FILE = ".last_sync"

def get_since():
    try:
        with open(SINCE_FILE) as f:
            return f.read().strip()
    except FileNotFoundError:
        return "1970-01-01T00:00:00Z"

def save_since(ts):
    with open(SINCE_FILE, "w") as f:
        f.write(ts)

def pull():
    since = get_since()
    resp = requests.get(
        f"{API}/sync/annotations",
        headers={"Authorization": f"Bearer {TOKEN}"},
        params={"since": since}
    )
    resp.raise_for_status()
    data = resp.json()

    for anno in data["items"]:
        if anno.get("metadata", {}).get("deleted"):
            print(f"[-] 删除: {anno['id']}")
        else:
            print(f"[+] 更新: {anno['id']} ({anno.get('motivation')})")

    save_since(data["synced_at"])
    print(f"同步完成，下次 since={data['synced_at']}")

if __name__ == "__main__":
    pull()
```

### 7.2 Flutter 客户端同步逻辑

```dart
// 伪代码
class SyncService {
  final Database _db;
  final ApiClient _api;
  DateTime? _lastSync;

  Future<void> syncAnnotations() async {
    // 1. 拉取服务器变更
    final serverAnnos = await _api.getAnnotations(since: _lastSync);

    for (final anno in serverAnnos.items) {
      if (anno.metadata['deleted'] == true) {
        await _db.annotations.delete(anno.id);
      } else {
        await _db.annotations.upsert(anno);
      }
    }

    // 2. 推送本地变更
    final localChanges = await _db.annotations.getModifiedSince(_lastSync);
    if (localChanges.isNotEmpty) {
      final result = await _api.pushAnnotations(localChanges);

      // 3. 处理被拒绝的
      for (final rejection in result.rejected) {
        final serverVersion = await _api.getAnnotation(rejection.id);
        await _db.annotations.upsert(serverVersion);
      }
    }

    _lastSync = serverAnnos.syncedAt;
    await _prefs.setString('last_sync', _lastSync!.toIso8601String());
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
   - 用 `?since=` 增量同步
   - 处理 `accepted`/`rejected` 响应

3. **如果已有 KOReader/Kobo 用户**：
   - 进度自动走兼容层（无需改动客户端）
   - 标注引导用户导出为 W3C JSON 后导入

---

## 八、Rust 服务层接口（SyncService trait）

> **定位**：为 `src/service/sync_service.rs` 提供 trait 约束，供 `handler/sync_handler.rs` 调用。
> **设计原则**：trait 只定义接口，实现放在 `src/service/sync_service.rs`。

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
    /// `since`：客户端上次同步时间（ISO 8601）
    /// `document_id`：可选，限定某文档
    /// `limit`：分页大小（默认 50，最大 200）
    /// `cursor`：分页游标（首次请求为 None）
    ///
    /// 返回：(标注列表, 同步时间戳, 下一页游标)
    async fn pull_annotations(
        &self,
        user_id: i32,
        document_id: Option<i32>,
        since: DateTime<Utc>,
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

    /// 更新阅读进度
    ///
    /// 按 LWW 规则合并，同设备直接覆盖，跨设备比较 modified 时间戳。
    async fn put_progression(
        &self,
        user_id: i32,
        document_id: i32,
        progression: OpdsProgression,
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
    pub synced_at: DateTime<Utc>,
    pub total: Option<u32>,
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

/// OPDS Progression 格式（阅读进度）
///
/// 参考：OPDS Progression 草案 https://drafts.opds.io/opds-progression-1.0
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpdsProgression {
    /// 当前章节标题
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,

    /// 修改时间（LWW 冲突依据）
    pub modified: DateTime<Utc>,

    /// 设备信息
    pub device: DeviceInfo,

    /// 整书进度 0.0 ~ 1.0
    pub progression: f64,

    /// Readium Locator（精确位置）
    pub locator: Locator,

    /// 完成状态
    #[serde(default)]
    pub completed: bool,

    /// 精确位置引用（URI 片段列表）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
}

/// 设备信息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// 设备唯一标识
    pub id: String,
    /// 人类可读设备名
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
```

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
        since: DateTime<Utc>, limit: Option<u32>, cursor: Option<String>,
    ) -> Result<PullAnnotationsResult, AppError> {
        // 1. 解析 cursor（base64 JSON）
        // 2. 查询 annotations 表：user_id + modified >= since
        // 3. 分页（limit + cursor）
        // 4. 组装结果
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

> **问题**：增量同步 `?since=` 在标注量大时（如一本 800 页的技术书标注了 200+ 条），单次响应可能过大。需要分页支持。

### 7A.1 分页参数

```
GET /api/v1/sync/annotations?document_id=101&since=2026-07-01T00:00:00Z&limit=50&cursor=eyJwYWdlIjoyfQ
```

| 参数 | 类型 | 必需 | 说明 |
|------|------|:---:|------|
| `since` | ISO 8601 | ✅ | 增量同步起点 |
| `limit` | int | 🟡 | 每页条数（默认 50，最大 200） |
| `cursor` | base64 | 🟡 | 分页游标（首次请求不传） |

### 7A.2 响应格式

```json
{
  "items": [/* 50 条标注 */],
  "synced_at": "2026-07-14T12:00:00Z",
  "total": 237,
  "next": "/api/v1/sync/annotations?since=...&limit=50&cursor=eyJpZCI6NTUsIm1vZGlmaWVkIjoiMjAyNi0wNy0xNFQxMDowMDowMFoifQ"
}
```

| 字段 | 说明 |
|------|------|
| `items` | 本页标注列表 |
| `synced_at` | **整个同步窗口**的最新时间戳（不是本页的）— 客户端应以此值作为下次 `since` |
| `total` | 满足条件的总数（首次请求返回，后续可为 null） |
| `next` | 下一页 URL（无下一页时为 null） |

### 7A.3 Cursor 设计

Cursor 是 base64 编码的 JSON，包含分页锚点：

```json
{
  "id": 55,
  "modified": "2026-07-14T10:00:00Z"
}
```

服务端 SQL：

```sql
SELECT * FROM annotations
WHERE user_id = $1
  AND modified_iso > $2
  AND (modified_iso, id) > ($3, $4)  -- cursor 锚点
ORDER BY modified_iso ASC, id ASC
-- 必须 ASC（排雷二十五已确认修复 ✅）：正序确保新修改数据追加到末尾，客户端下次请求必能扫到；DESC 在并发修改时会漏数
LIMIT $5;
```

> **为什么用 (modified, id) 复合键而不是 offset？**
> - offset 分页在数据变更时会导致重复或遗漏（同步窗口内可能有新标注插入）
> - 基于游标的分页天然稳定：无论中间插入多少条，下一页总是从 anchor 之后开始

### 7A.4 客户端分页流程

```typescript
async function fullSync(since: string) {
  let cursor: string | null = null;
  let syncedAt = since;
  let allItems: Annotation[] = [];

  do {
    const params = new URLSearchParams({ since, limit: '50' });
    if (cursor) params.set('cursor', cursor);

    const resp = await fetch(`/api/v1/sync/annotations?${params}`);
    const page = await resp.json();

    allItems.push(...page.items);
    syncedAt = page.synced_at;  // 始终用服务端返回的最新时间戳

    // 解析 next URL 中的 cursor
    cursor = page.next ? new URL(page.next).searchParams.get('cursor') : null;
  } while (cursor);

  // 持久化 syncedAt，下次用这个时间戳
  await saveLastSync(syncedAt);
  return allItems;
}
```

---

## 八、未来演进

### Phase 1（MVP）— 当前
- ✅ W3C Web Annotation 核心 API
- ✅ Readium Locator 进度同步
- ✅ LWW 冲突解决
- ✅ KOReader / Kobo / WebDAV 兼容层
- ✅ 分页机制（本文档 § 七-A）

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

> **✅ 终态契约（2026-11-16 二次修订，见 54 号 ADR D5/D20/D51/D55）**
>
> Flutter 同步每个 chunk 的 `raw_text` + 定位信息 + `contentRevision` + normalizer/chunking 版本。
> **客户端用 Dart bigram 纯函数**本地生成索引文本并写入 SQLite FTS5；**不下载派生文本**（`search_text` 不下发）。`word_text` 已随 D51 永久删除，D35「同步派生文本」路径不再存在。
> 离线默认语义 = **短语/词组**，与在线一致（`MATCH '"a b c"'`）。
> PG `tsvector`/GIN 及任何第三方搜索内部倒排索引**从不**作为同步格式（既是实现细节，也是体积灾难）。
> 在线 API 始终提交原始查询；客户端不上传分词结果。
>
> ⚠️ **在线可升级不影响本契约**（D51）：服务端升到 L2（PG 插件）或 L3（第三方引擎）时，切分在 PG 进程/独立服务里，**同步内容与客户端索引完全不变**。这是「客户端独立」的核心收益。
>
> 正文搜索与本节同步接口当前尚未实现。

### 全量下载

```
GET /api/v1/documents/{id}/content.tar.gz
  → 服务端 streaming 打包 S3 content/*.tsv → tar.gz → 200
```

内容包**只包含原文与元数据**——不包含任何派生分词文本。客户端本地生成 bigram。

**响应**：`Content-Type: application/gzip`，`Cache-Control: private, max-age=3600`

客户端处理：
```dart
final response = await http.get('/api/v1/documents/$docId/content.tar.gz');
final archive = tar.Reader(GZipDecoder(response.bodyBytes));
for (final entry in archive) {
  final raw = utf8.decode(await entry.contents);   // 单列：仅原文
  final locator = entry.name.replaceAll('.txt', '');
  final id = await db.insert('pages', {
    'book_id': docId,
    'locator': locator,
    'raw_text': raw,
  });
  // 本地生成索引文本 → FTS5（写完即丢弃该串，不落盘）
  final searchText = bigramTokens(raw).join(' ');
  await db.insert('pages_fts', {'rowid': id, 'search_text': searchText});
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
