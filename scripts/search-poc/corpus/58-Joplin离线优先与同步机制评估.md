# 58 — Joplin 离线优先与同步机制评估

> **状态**：评估结论（**v1，2026-11-23**）。**本文不改变任何既有决策**：`55` 的 **D-09**（LWW + 乐观锁）、**D-11**（`since_version` 游标）、**D-02/D-03**（PG 唯一主库）全部保持有效。本文与 `55` 冲突时以 `55` 为准。
> **评估对象**：`reference/joplin`（`packages/lib/` — 桌面 / 移动 / CLI 共用的同步实现层）
> **评估动机**：验证「离线完整可用 + 可选云同步」这一体验目标，是否应照搬 Joplin 的实现机制。
> **评估前提（与 `55` 一致）**：
> 1. **PostgreSQL 16 是唯一主库与服务端权威**，客户端按需缓存，不做「每端全量副本」。
> 2. 服务端承担多租户隔离（`user_id`）、权限、索引；同步目标**不是**哑存储。
> 3. 对外契约是 **W3C Web Annotation + OPDS Progression + KOReader/Kobo 兼容层**，不是私有格式。
> 4. 部署规格 3 × 1C/512MB，禁止在客户端或服务端维护第二份全文。
> **核实方式**：所有机制描述均来自本仓库源码，出处见「附录：核实清单」。
> **同行文档**：实现细节见 `24-同步策略对齐.md` §二-B；对外契约见 `41-同步API标准.md`；客户端队列见 `11-Flutter客户端方案.md` §C。

---

## 0. 一张表看完

| 维度 | Joplin 的实际做法 | 本项目现状（`55` 已定） | 判定 |
| :--- | :--- | :--- | :--- |
| **谁是权威** | 客户端 SQLite；远端只是文件树 | **PostgreSQL 权威**，`documents.user_id` 强制隔离（D-06） | 🔴 拓扑相反 |
| **同步单元** | 一条记录 = 一个 `<32位uuid>.md` 文件 | PG 行 + `JSONB`；标注直接存 W3C 结构 | 🔴 不可复用 |
| **增量游标** | `sync_items.sync_time` 对比 `items.updated_time` | **`?since_version=`**（PG SEQUENCE，D-11） | 🟢 本项目更优 |
| **脏数据判定** | `sync_time < updated_time OR force_sync = 1` | 客户端 outbox + 服务端单调序列 | 🟢 同源，本项目更简 |
| **删除传播** | `deleted_items` 表，下次同步删远端 | 软删 `is_deleted` + 级联 + `sync_version` 自增 | 🟢 本项目更简单 |
| **冲突处理** | 静默 LWW，或生成 `is_conflict=1` 副本文件 | LWW + `version` 乐观锁 + `If-Match` 412 + 用户弹窗 | 🟢 本项目更安全 |
| **时钟依赖** | 依赖各端 `updated_time`，需 `remoteItemSyncTime()` 截断防漂移 | 拉取用服务端序列，不依赖客户端时钟 | 🟢 本项目已避坑 |
| **附件 / 大文件** | `.resource/<id>` + `fetch_status` 懒下载状态机 | 书籍 `original.pdf` + Range 流式 + 本地缓存 | 🟡 **同构，值得借** |
| **多设备语义** | 所有设备同一份数据，靠锁 + 冲突副本收敛 | 进度按 `device_id` 各存一条（OPDS Progression） | 🟢 领域不同，本项目更合理 |
| **第三方客户端** | 私有 `.md` 序列化格式，只有 Joplin 能解析 | KOReader / Kobo / OPDS / W3C（D-14~D-17） | 🔴 完全不可复用 |
| **并发互斥** | `locks/` 文件锁 + TTL | 无状态 REST + ETag | 🟢 本项目更轻 |
| **服务端逻辑** | 无（不认证、不索引、不鉴权） | 认证、鉴权、索引、统计全在服务端 | 🔴 不可退化 |

**评分**：**思路适配 8/10，机制适配 2/10。**

> 结论一句话：**Joplin 的「离线优先思路」可以借，Joplin 的「同步实现机制」不能照搬，而且本项目在关键点上已经更优。**

---

## 1. 结论：思想可借，机制不可照搬

### 1.1 拓扑对比：两者不是同一个问题

```
Joplin（去中心化，服务端零逻辑）
┌──────────┐   md 文件树    ┌──────────┐
│ 设备 A   │ ◄────────────► │ 文件系统 │
│ SQLite   │                │ WebDAV   │
│ 全量数据 │                │ Dropbox  │
└──────────┘ ◄────────────► └──────────┘
┌──────────┐        ▲
│ 设备 B   │        │ 服务端不认证、不鉴权、不索引、不管冲突
│ 全量数据 │        └─ 谁先写谁赢，冲突靠副本文件
└──────────┘

本项目（中心化，服务端权威）
┌──────────┐   REST + Range   ┌────────────────────┐
│ Flutter  │ ◄──────────────► │ PostgreSQL 16      │
│ 本地缓存 │                  │ + user_id 隔离     │
│ + outbox │                  │ + ACL + 索引       │
└──────────┘                  │ + sync_version     │
┌──────────┐                  └────────────────────┘
│ Web/PWA  │ ◄──────────────►          ▲
└──────────┘                          │
┌──────────┐   kosync / Kobo           │
│ KOReader │ ◄─────────────────────────┘
└──────────┘
```

**这两张图唯一的共同点**是「本地先写、后台补同步」。**其余全部不同**：数据规模、权限模型、客户端能力、对外契约。

### 1.2 五个硬性约束（为什么机制不能照搬）

| # | 约束 | Joplin 的前提 | 本项目事实 | 照搬的后果 |
| :-- | :--- | :--- | :--- | :--- |
| 1 | **数据体量** | 笔记是 KB 级文本，可以每端全量持有 | 一本书 100MB；`16-S3存储方案.md` 的客户端策略是「按需下载整本」 | 手机存不下整个书库 |
| 2 | **服务端职责** | 远端无用户、无权限、无索引 | PG 同时承担隔离、ACL、全文索引、统计 | 引入「远端只是文件堆」等于放弃这些能力 |
| 3 | **增量成本** | 文件系统 / WebDAV 没有 delta API，只能 `basicDelta()` **全目录扫描**（`file-api.ts:485`） | `?since_version=1024` 走索引，O(变更数) | 10 万条标注每次同步都全表列举 |
| 4 | **并发语义** | 冲突面是「所有记录」，靠逐条时间戳比较 | 标注 `id` 本就是 `urn:uuid:`，客户端可离线生成 | 无谓放大冲突面，增加重试风暴 |
| 5 | **对外契约** | 私有序列化，第三方无法实现 | KOReader/Kobo 只会讲 kosync/Kobo API（D-14） | 兼容层直接失去可行性 |

### 1.3 一个反证：Joplin 自己的边界缺陷

源码里为「基于时间戳判定脏数据」打的补丁，正好说明这条路走不通：

```ts
// safety check to avoid infinite loops —— Synchronizer.ts「1. UPLOAD」段
throw new JoplinError(sprintf('Processing a path that has already been done: %s. Remote item has an updated_time in the future', path), 'processingPathTwice');
throw new JoplinError(sprintf('Processing a path that has already been done: %s. Item was marked for sync using force_sync', path), 'processingPathTwice');
throw new JoplinError(sprintf('Processing a path that has already been done: %s. The user is making changes while the sync is in progress', path), 'changedDuringSync');
```

含义：**同步进行中用户继续输入**会让 `updated_time` 与 `sync_time` 落在同一毫秒，导致同一路径被处理两次，只能靠循环 + 抛错兜底。

`remoteItemSyncTime()`（`BaseItem.ts:1226`）也是同类补丁——把远端时间截断到本机时间，防止时钟漂移引发假冲突。

> **本项目的服务端单调序列 + 客户端 outbox 不会有这两个问题**，因为「拉到哪」由服务端分配，而不是由各端时钟决定。

---

## 2. 吸收清单（6 项，可直接落地）

> 原则：**只借「状态管理与失败处理」的思想，不借数据布局与协议格式。**

| # | Joplin 的事实（出处） | 映射到本项目 | 优先级 | 落到哪份文档 |
| :-- | :--- | :--- | :--- | :--- |
| 1 | **同步状态独立于业务表**：`sync_items(sync_target, item_type, item_id, sync_time, ...)`，业务表不塞同步字段 | 客户端本地 SQLite 增 `sync_state(server_id, user_id, dataset, cursor)`；**不给 `annotations` 加同步列** | ⭐⭐⭐ | `24` §二-B、`11` §C |
| 2 | **按同步目标隔离游标**：`sync.<targetId>.context` | `sync_state` 以 `(server_id, user_id, dataset)` 为复合主键；换服务器/换账号不串味 | ⭐⭐ | `24` §二-B |
| 3 | **游标损坏 → 从零重来**：`registry.ts` 解析 `sync.<id>.context` 失败时清空并全量重同步 | 服务端下发 `min_available_version`；客户端 cursor 低于它 → `410 Gone` → 全量重拉 | ⭐⭐⭐ | `41` §3.1/§7-A、`24` §二-B |
| 4 | **大规模删除 fail-safe**：`basicDelta()` 中删除比例 ≥ 90% 时抛 `failSafe` | 同样设阈值：一次响应中删除数占比超阈值 → 中止并要求显式确认 | ⭐⭐⭐ | `24` §二-B |
| 5 | **附件懒下载状态机**：`FETCH_STATUS_IDLE(0) / STARTED(1) / DONE(2) / ERROR(3)`（`Resource.ts:64`） | 书籍缓存状态：`NOT_CACHED / DOWNLOADING / CACHED / STALE` + `sha256` 校验 + 断点续传 | ⭐⭐⭐ | `11`、`17-缓存与安全策略.md` |
| 6 | **E2EE 只加密内容**：`serializeForSync()` 的 `keepKeys` 保留 `id/share_id/updated_time/type_` 等 | 未来若做「服务端不可读标注」：`body.value` 密文，`id/target/modified/sync_version` 明文 | ⭐ 可选 | 暂不进入 MVP |

### 2.1 第 1 项为什么重要

Joplin 的业务表（`notes`）与同步表（`sync_items`）**完全分离**。好处是：

- 同步逻辑演进（换目标、加冲突副本、重放）**不需要迁移业务表**
- 业务查询不会被同步字段污染
- 多个同步目标可以各自记录水位

本项目当前把「同步」隐含在 `sync_version` 上（服务端正确），但**客户端**需要一个对应物：`outbox`（要发什么）+ `sync_state`（收到哪了）。两者不该混进 `annotations` 表。

---

## 3. 拒绝清单（8 项）

| # | 被拒绝的机制 | 拒绝理由 | 若照搬会怎样 |
| :-- | :--- | :--- | :--- |
| 1 | **`<uuid>.md` 扁平文件布局** | 私有序列化格式，非标准；服务端无法做 SQL 查询/索引 | 索引、统计、ACL 全部要另建一套 |
| 2 | **`sync_time < updated_time` 脏判定** | 依赖客户端时钟，必须靠补丁兜底（§1.3） | 时钟漂移 → 假冲突 / 漏同步 |
| 3 | **`basicDelta()` 全目录扫描** | 文件系统场景的被迫选择，O(N) | 10 万标注每轮同步全量列举 |
| 4 | **冲突副本文件（`is_conflict=1`）** | 会在书库中凭空多出「冲突笔记」，阅读器无处置语义 | 标注数膨胀、第三方阅读器读到垃圾 |
| 5 | **`locks/` 文件锁 + TTL** | 文件系统没有事务，只能靠锁；PG 有事务与行锁 | 多一层超时/续租逻辑，故障面扩大 |
| 6 | **服务端零逻辑** | 与多租户 + ACL + 索引目标冲突 | 安全边界崩塌 |
| 7 | **每端全量副本** | 书籍体积不允许 | 移动端存储爆炸 |
| 8 | **把内部同步协议暴露给第三方** | 第三方只支持 kosync/Kobo/OPDS | 兼容层不可实现 |

> 另有一个**认知误区**要避开：Joplin 同步的是「笔记」，其对应物在本项目是**书籍内容**（大文件），而真正对应 `notes` 的是**标注/书签/进度**（小对象）。**别拿笔记的机制去管 PDF。**

---

## 4. 本项目应采用的四层同步模型

Joplin 只有一层（记录同步）。本项目应是四层，**各层用不同机制，禁止互相简化**：

```
┌──────────────────────────────────────────────────────────────┐
│ L4 第三方客户端                                               │
│   KOReader / Kobo    → 只给进度（kosync / Kobo API，D-14）    │
│   OPDS / WebPub      → 只给发现 + 下载（D-17）                │
│   禁止暴露 L2 内部同步协议                                     │
├──────────────────────────────────────────────────────────────┤
│ L3 官方客户端（Flutter / Web）                                │
│   本地 SQLite 镜像 + outbox（待发送）+ sync_state（收水位）    │
│   写入与入队同事务；游标只随成功批推进                          │
├──────────────────────────────────────────────────────────────┤
│ L2 用户数据：标注 / 书签 / 进度 / 书单                         │
│   POST /api/v1/sync/... 推送（幂等键）                         │
│   GET  /api/v1/sync/...?since_version= 拉取（服务端序列）      │
│   软删除 + 级联 + version 乐观锁                               │
├──────────────────────────────────────────────────────────────┤
│ L1 书籍二进制：不是「同步」，是「分发 + 缓存」                  │
│   GET /api/v1/documents/:id/file  支持 Range（D-12）           │
│   ETag / If-None-Match + sha256 校验 + LRU 淘汰                │
│   不进入 L2 的增量变更流                                       │
└──────────────────────────────────────────────────────────────┘
```

| 层 | 谁负责 | 机制 | 不可越界 |
| :--- | :--- | :--- | :--- |
| **L1** | 服务端文件存储 + 客户端缓存 | Range 分片读取、ETag 条件请求、本地校验 | 不得把书籍纳入 `sync_version` 变更流 |
| **L2** | PG（权威） | `since_version` 增量 + 软删 + 乐观锁 | 不得依赖客户端时钟做游标 |
| **L3** | 客户端 | `outbox` 顺序发送 + `sync_state` 水位 | 不得先推游标后写数据 |
| **L4** | 适配层 | kosync / Kobo / OPDS | 不得要求第三方实现内部协议 |

> **为什么必须分层**：把 L1 混进 L2，会让「阅读一本 100MB 的书」变成「同步 100MB 的变更」；把 L4 混进 L2，会让协议被第三方兼容性锁死。

---

## 5. 需要补的三个工程细节

> 这三点是本轮评估的**唯一需要落地的改动**。均已在 `41` / `24` 同步写入。

### 5.1 分页：单次响应必须有上限

Joplin 的 `basicDelta()` 有 `outputLimit = 50` 与 `hasMore`。本项目若只返回 `latest_version` 而无上限，**首次同步的老用户会一次性拉爆内存**。

```
GET /api/v1/sync/annotations?since_version=1024&limit=200
→ 200
{
  "items": [ /* ≤ limit 条 */ ],
  "latest_version": 1056,      // 本页内最大 sync_version，用于续拉
  "window_version": 1090,      // 本次同步窗口开始时的服务端水位（可选）
  "has_more": true,
  "min_available_version": 800,
  "server_time": "2026-11-23T10:00:00Z"
}
```

规则：

- 客户端用 `latest_version` 续拉，直到 `has_more=false`
- **不得**用 `window_version` 直接跳到末尾（会跳过未读完的数据）
- `limit` 上限硬编码（建议 500），服务端拒绝超限而不是静默截断

### 5.2 游标过期：`min_available_version` + `410 Gone`

Joplin 的处理是「解析失败 → 清空 context → 全量重来」。本项目需要在服务端把它**显式化**：

```rust
// src/handler/sync_handler.rs（示意）
if query.since_version < state.min_available_version {
    return Err(AppError::Gone {
        min_available_version: state.min_available_version,
    });
}
```

```json
// 410 Gone
{
  "error": "sync_cursor_expired",
  "message": "游标早于服务端保留窗口，请全量重拉",
  "min_available_version": 800
}
```

客户端行为（必须写死，不允许「静默继续」）：

1. 收到 `410` → **清空该 dataset 的 cursor**
2. **保留 outbox**（本地未发送的改动不能丢）
3. 全量重拉（`since_version=0`），按 `id` 合并到本地
4. 重放 outbox（服务端用幂等键去重）
5. 保存新 cursor

> 何时会出现：软删除清理任务删除历史行、数据库归档、迁移重建。**只要保留期存在，就一定会发生**，必须有确定语义。

### 5.3 客户端 `outbox` + `sync_state` 不变量

`11-Flutter客户端方案.md` §C 已有雏形，这里补成**可验收的 5 条不变量**：

```sql
CREATE TABLE outbox (
  seq             INTEGER PRIMARY KEY AUTOINCREMENT,
  op              TEXT NOT NULL,      -- create | update | delete
  dataset         TEXT NOT NULL,      -- annotation | bookmark | progression
  item_id         TEXT NOT NULL,
  base_version    TEXT,               -- 编辑时的 If-Match 基准
  payload         TEXT NOT NULL,
  idempotency_key TEXT UNIQUE NOT NULL,
  attempts        INTEGER NOT NULL DEFAULT 0,
  next_retry_at   INTEGER
);

CREATE TABLE sync_state (
  server_id TEXT NOT NULL,
  user_id   TEXT NOT NULL,
  dataset   TEXT NOT NULL,
  cursor    INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (server_id, user_id, dataset)
);
```

| # | 不变量 | 违反的后果 |
| :-- | :--- | :--- |
| **1** | 业务写入与 `outbox` 入队**同一事务** | 崩溃后本地有数据但永远不会上传 |
| **2** | `sync_state.cursor` 只在整批**落库成功后**推进 | 先推游标 = 永久丢数据 |
| **3** | `outbox` 按 `seq` 严格顺序发送；同一 `item_id` 的 `create` 必须先于 `update` | 服务端收到孤儿 update |
| **4** | 失败指数退避，但**不阻塞其他 dataset** | 一条坏数据锁死全部同步 |
| **5** | 收到 `410` 只清 `cursor`，**不清 `outbox`** | 离线改动被静默丢弃 |

> **比 Joplin 更强的一点**：W3C 标注的 `id` 是 `urn:uuid:`，客户端可**离线生成**。
> 因此「新建」是 `PUT /annotations/{uuid}`（天然幂等），不冲突；只有「编辑已有」才需要 `If-Match`。
> 冲突面从「所有记录」缩小到「真正被并发编辑的少数记录」。

---

## 6. 为什么阅读进度不能沿用 LWW 合并

这是本项目与 Joplin 最本质的**领域差异**，不能靠调参数解决：

| | Joplin（笔记） | 本项目（阅读进度） |
| :--- | :--- | :--- |
| 语义 | 一份内容、多个副本 | 一个用户、多台设备各读到不同位置 |
| 正确做法 | LWW：旧副本被覆盖 | **按 `device_id` 各存一条，不合并** |
| 原因 | 用户期望「一份笔记」 | 手机读到 30%、平板读到 50%，合并成 40% 是**错的** |

因此：

- **标注 / 书签** → 跨设备共享，LWW + `version` 乐观锁（`24` §四）
- **阅读进度** → 按设备独立（`41` §2.2 的 `device` 对象）；「继续阅读」由客户端挑最近活跃设备
- **不要**给进度套 Joplin 的冲突副本逻辑，也**不要**给标注套进度的 per-device 语义

---

## 7. 落地清单（本轮对文档的改动）

| 文档 | 变更 | 状态 |
| :--- | :--- | :--- |
| `58`（本文） | 新增：Joplin 机制评估 + 吸收/拒绝清单 + 四层模型 | ✅ 本次 |
| `24-同步策略对齐.md` | 新增 **§二-B 客户端 outbox 与 sync_state 不变量**（含分页、`410`、fail-safe） | ✅ 本次 |
| `41-同步API标准.md` | §3.1 拉取契约补 `has_more` / `min_available_version` / `410`；§7-A 分页游标统一为 `sync_version` | ✅ 本次 |
| `11-Flutter客户端方案.md` | §C 增指引：队列不变量以 `24` §二-B 为准（原文保留，不重复定义） | ✅ 本次 |
| 代码 | **不改**。本轮只做文档收敛 | — |

> ⚠️ 本轮**不引入**：Joplin 的文件布局、`sync_time` 判定、冲突副本、文件锁、客户端全量副本、E2EE 标注加密。

---

## 附录：核实清单

| 文件（相对 `reference/joplin/packages/lib/`） | 符号 / 位置 | 本文用它证明 |
| :--- | :--- | :--- |
| `JoplinDatabase.ts` | `structureSql`（:11） | 远端/本地表结构；`sync_items`、`deleted_items`、`item_changes` |
| `JoplinDatabase.ts` | `upgradeDatabase` / v10（:511） | `item_changes` 建表与索引 |
| `models/BaseItem.ts` | `itemsThatNeedSync`（:808） | 脏数据判定 SQL（未同步 + `sync_time < updated_time`） |
| `models/BaseItem.ts` | `updateSyncTimeQueries`（:1018） | 同步水位写回方式 |
| `models/BaseItem.ts` | `systemPath` / `isSystemPath`（:182/:189） | `<uuid>.md` 扁平布局 |
| `models/BaseItem.ts` | `serializeForSync`（:547） | E2EE `keepKeys` 白名单 |
| `models/BaseItem.ts` | `remoteItemSyncTime`（:1226） | 时钟漂移补丁 |
| `models/BaseItem.ts` | `deletedItems` / `remoteDeletedItems`（:394/:412） | 删除 outbox |
| `Synchronizer.ts` | `start()` 三步（:437 起） | `update_remote` → `delete_remote` → `delta` |
| `Synchronizer.ts` | UPLOAD 段的 `processingPathTwice` / `changedDuringSync` | 时间戳判定的边界缺陷 |
| `file-api.ts` | `basicDelta`（:485） | 全目录扫描 + 90% 删除 fail-safe + `outputLimit=50` |
| `file-api-driver-joplinServer.ts` | `delta`（:93） | 真正的 cursor 增量（对照实现） |
| `services/synchronizer/utils/handleConflictAction.ts` | 全文 | 冲突副本 / 远端覆盖 |
| `services/synchronizer/LockHandler.ts` | `LockType` / `activeLock` | 文件锁 + TTL |
| `services/synchronizer/utils/types.ts` | `Dirnames` | `.resource` / `locks` 目录 |
| `models/ItemChange.ts` | `TYPE_CREATE/UPDATE/DELETE`、`SOURCE_SYNC` | 本地变更日志（对应本项目 outbox 的思想来源） |
| `models/Note.ts` | `ItemChange.add`（:1087） | 写入后记录变更 |
| `registry.ts` | `syncAsYouTypeInterval`（:72）、`scheduleSync`（:116）、`setupRecurrentSync`（:249） | 触发策略：编辑防抖 + 定时 + 补同步 |
| `BaseApplication.ts` | `generalMiddleware`（:533 附近） | 编辑后触发**部分同步** |
| `BaseApplication.ts` | `database_.open`（:864） | 本地 profile = `database.sqlite` + `resources/` |
| `models/Resource.ts` | `FETCH_STATUS_*`（:64–:66） | 附件懒下载状态机 |
| `SyncTargetNone.ts` | `id() = 0` | 「纯离线」就是一等的同步目标 |
