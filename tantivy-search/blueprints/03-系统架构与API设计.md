# 03 — 系统架构与 API 设计

> **状态**：实施前方案。API 路径和内部存储建议可由 PoC 修订；`book-substring-v1` 的查询语义、版本门控和资源要求不可静默改变。

---

## 1. 项目与运行形态

- 独立 Cargo 项目、独立版本、CI、release artifact、配置、日志、数据目录和运维文档；不作为其他项目的 workspace member，不依赖外部 domain/repository 类型。
- 首版建议一个 Rust binary + library：library 封装 Tantivy/schema/query/task/storage；binary 提供 server 和受限 CLI 子命令。先单机单进程，不引入 Kubernetes、Redis、Kafka 或微服务集群。
- Tantivy 0.27.x 锁定；Rust MSRV ≥1.91。`Cargo.toml` 使用 `tantivy = "0.27.0"`（caret 范围，允许 0.27.x），实际版本由 `Cargo.lock` 固定；语义参考固定 0.27.0 / commit `67889269`。升级前评估索引格式、内存、体积和 API 语义。HTTP 框架在确认 MSRV、编译体积和运行内存后锁定。
- 一套本地数据目录包含 index metadata、durable tasks、manifest 和 generation 文件。Metadata/task store 建议先评估嵌入式 SQLite（WAL、单 writer、备份简单）；不让首版依赖外部数据库。若选其他存储，必须证明重启恢复、任务与索引提交不丢失。
- 逻辑组件：HTTP/API → authentication & index registry → bounded durable task queue → 单活跃 Tantivy writer / query reader → Tantivy index files；metrics/health 与 CLI 复用同一 manifest/校验代码。单机单进程、1 vCPU 硬约束下不并行创建多个 writer。

```text
External clients
       │ HTTPS + scoped API key
       ▼
Tantivy Search Engine（独立 Rust 进程）
  ├─ Index / API-key registry
  ├─ durable task store + bounded worker
  ├─ generic search API（逐阶段开放）
  ├─ candidate-recall API（供权威数据保存在上游的调用方使用）
  ├─ 单活跃 writer / 有界 reader 生命周期
  ├─ Tantivy index generations
  └─ health / metrics / CLI
```

### 1.1 读写与任务安全

Tantivy writer 不能被多个 HTTP handler 并发直接操纵。P0 全进程最多一个活跃 writer；单核下不并发构建 shards/generations。writer 的 buffer、merge 线程与生命周期必须通过 Tantivy 0.27.x PoC 测量；不能未经测量地假定“每次 commit 后 drop”即可解决内存峰值。

1. 校验 API key、index UID、请求/批次字节数、完整文档边界、版本和 schema；HTTP body 与临时 spool 都有硬上限，按流处理，禁止无界聚合。
2. 在同一 metadata 事务中持久化 `task` 和其 `operation` 记录后再返回 task UID。`task` 是请求状态；`operation` 是文档级 upsert/delete/scope 更新；`document_state.applied_version` 和 tombstone 才是文档实际状态。
3. 有界 worker 按 index 串行执行；同一个文档的全量替换在一个 Tantivy commit 中删除旧 chunks 并写入完整新 chunks。并发、队列长度、batch 大小和 retry 次数均有硬上限。
4. commit、document state/manifest 更新及 reader reload 完成后，operation/task 才可标 `succeeded`。因此 task 成功意味着该版本已能被新的搜索请求观察到；不成功时不得假报可见。
5. 重启后恢复 `enqueued/processing`，对“commit 成功但 task 状态未更新”等故障点做幂等对账；同版本不同 payload 必须冲突，不能 last-write-wins。

Tantivy commit 与 metadata store 事务不是一个原子事务。实现通过持久 operation、版本门控和启动恢复解决两者间崩溃，不得“先回成功，再后台尽力写”。队列满、请求超限或资源预算不足时显式拒绝（429/503），不可排入无界任务。

Tantivy 0.27 的 `IndexWriterOptions` 默认每线程最小 15 MB、1 worker / 4 merge；`Index::writer(memory)` 还会按 `available_parallelism()` 自动选择线程数（最多 8）。1 vCPU / 512 MiB 下不得依赖这些默认值。S1 初始候选为 **1 worker / 1 merge**，仅作起点；最终值必须由本项目 cgroup 实测决定。显式使用 `writer_with_options` 设置 `num_worker_threads`、`num_merge_threads` 和 `memory_budget_per_thread`，预算不得低于 15 MB；不得把 1/1 写死为永久常量，也不得无意沿用默认 4 merge。

`LogMergePolicy` 默认 `del_docs_ratio_before_merge = 1.0`，即默认不因删除比例触发 merge；频繁整文档替换时应显式评估并把该阈值调到小于 1，具体值由替换比例、磁盘和 512 MiB 峰值实测决定。不得用“关闭 merge 省内存”替代评估；长期不 merge 会让删除文档和 segment 数持续增长。

writer 是阻塞式 API，不得直接在 Tokio async executor 上长时间执行；使用单一有界 worker 或受控 blocking task。关闭时调用 `wait_merging_threads()` 或确保 writer drop 后 merge 线程结束；不得在 merge 未完成时切换 generation。

### 1.2 索引目录与 generation 隔离

Tantivy 只应看到自己的最小、专用、可整体替换的目录；metadata、task、package、日志、临时文件和备份清单一律放在其外。`Index::open_in_dir` 以目录中的 `meta.json` 识别索引，`Index::create_in_dir` 在目录已有索引时返回 `IndexAlreadyExists`；把其他文件混入索引目录会让“打开哪个索引”“哪些文件可回收”“锁文件属于谁”产生歧义。推荐布局：

```text
<data_dir>/
├── indexes/
│   └── <index_uid>/
│       ├── manifest.json              # active generation、schema/version、校验信息
│       └── generations/
│           ├── <generation_id>/       # 只放 Tantivy 文件：meta.json、*.term、*.idx、*.pos、*.store...
│           ├── .tmp-<generation_id>/  # 新 generation 构建目录，校验后原子 rename
│           └── <old_generation_id>/   # 回滚保留；先关闭 reader，再回收
├── tasks/                             # 持久 task/operation 存储
├── tmp/                               # 上传 spool、package 解压、临时文件
└── logs/
```

规则：

- 每个 index 的每个 generation 使用独立目录，**不得**两个 index/generation 共用同一 Tantivy 目录。
- Tantivy 目录内**只允许** Tantivy 自己生成的文件；不得手动编辑 `meta.json`，不得把外部生成的 segment 文件复制进来充当索引。需要迁移/备份时整目录复制，并用 Tantivy API 重新打开校验。
- 活动 generation 指针只来自 **Tantivy generation 目录之外**的 `manifest.json` / metadata store（推荐布局中位于 `indexes/<index_uid>/manifest.json`）；不得通过目录名、mtime 或扫描 `meta.json` 猜测。
- 新 generation 先在 `.tmp-<id>/` 构建并校验，再原子 rename 到最终目录；不得在活动 generation 目录原地重建或覆盖。
- 只对空目录调用 `Index::create_in_dir`；目录已有 `meta.json` 时必须走 `open_in_dir` + 版本/schema 校验，**不得**自动删除或“修复”已有索引。打开前校验 `meta.json`、schema、profile、tokenizer、normalizer、Unicode 数据版本；不兼容时 fail closed。
- 目录中出现未知文件、符号链接、嵌套 Tantivy 索引或非本 generation 的 segment 时，拒绝启动/写入并报告可操作错误；不得自动清理未知文件。
- 索引目录放在本地文件系统，必须支持 mmap 与文件锁；**不得**放在 NFS/SMB 等网络文件系统。
- `INDEX_WRITER_LOCK` 由 Tantivy 管理；第二个 writer 必须失败。启动时不得无条件删除锁文件；只有确认没有存活 writer 或由运维显式处理后才能清理。
- 旧 generation 只有在 reader 关闭、task 状态不再引用、回滚窗口结束后才能删除；Windows 上 mmap 文件删除可能失败，GC 必须可重试，不能因此删除活动文件。
- 目录权限只授予服务账号；不得把索引目录放在公开静态目录、Web 根目录或备份工具会随意改写的路径下。

---

## 2. 索引与文档模型

### 2.1 Index registry

每个 index 有不可变 UID、创建时间、schema/settings version、当前 generation、状态、容量/任务统计和访问策略。首版 settings 不允许任意动态 Tantivy schema；先提供预定义的 `book-substring-v1` profile，确保索引版本改变时能完整重建。

推荐 manifest 最少记录：

```text
engine_version / api_version
index_uid
profile_id / profile_version / settings_version
normalizer_version / lowercase_semantics / tokenizer_version
nfc_data_version / case_data_version / unicode_data_fingerprint / rustc_version
schema_version / index_format_version / metadata_version / tantivy_version
active_generation / generation_state
record_count / chunk_count / index_bytes
created_at / last_commit_at / last_verified_at
source_snapshot_id / source_snapshot_digest / applied_checkpoint（由调用方提供且有明确定义时）
last_package_id / last_package_sha256 / applied_content_version
```

manifest 不得写正文、API key 或用户凭证。任何 profile/schema/tokenizer 变化都需兼容检查和新 generation，不得原地假装旧索引满足新设置。manifest 的运行时序列化若使用 `serde`/`serde_json`/`sha2`，需从 `dev-dependencies` 移入 `dependencies` 并评估二进制体积；当前仅测试使用，保持 `dev-dependencies`。

### 2.2 `book-substring-v1` schema

首发字段由 `01-首发书籍搜索需求与契约.md` 定义：`document_id`、可信 `owner_id`/scope、`content_version`、`scope_version`、`chunk_no`、`content_uni`、带位置的 `content_bi`。稳定候选键为 `(document_id, content_version, chunk_no)`；不依赖调用方数据库自增 ID。使用 custom `CharNgram` + `nfc-v1`。这些字段是首发 profile 的通用过滤/候选协议，不表示核心引擎认识某个调用方的 Book、书架或 ACL；调用方的 Outbox、业务事务和适配器留在引擎之外。

P0 不存正文、snippet 或原始 query；索引是可重建派生数据。Tantivy FieldType、indexed/stored/fast-field 组合、positions 和 tokenizer offset 的实际语义必须在 S1 PoC 逐项验证。逻辑位置以 Unicode scalar 定义，不得把 UTF-8 byte offset 当 scalar offset。候选模式只返回候选主键、版本、term 归属及枚举状态；调用方用权威正文精确复核。未来独立文档 profile 可以独立定义正文存储与字段属性，不得改变首发 profile。

Tantivy 集成代码放在 `src/tantivy/`，按职责拆分（`schema`、`tokenizer`、`writer`、`reader`、`recall`、`directory`、`rebuild`），不写成单个巨型 `tantivy.rs`；HTTP handler 不得直接依赖 Tantivy 类型。先有真实切片再拆，不创建未使用的抽象或空模块。

### 2.3 分区与 writer 数量

- 先用一个 logical index 证明语义和 512 MB 可行性；不得按书创建数百个物理索引。
- 1 vCPU / 512 MB 是硬门槛。静态 hash shards 不天然降低总内存；多 index/segment reader、文件缓存、游标 fan-out 和 merge 还会增加开销。只有单索引 kill-gate 的测量证明有必要后，才比较分片方案。
- 即使未来选择多个静态 shards，任意时刻全进程最多一个活跃 `IndexWriter`，按 shard 串行构建/提交；不得同时打开多个 writer 或并发 rebuild。
- P0 不做按书分片、动态再平衡或在线修改 shard 数。

---

## 3. API 轮廓

API 采用版本化 JSON over HTTPS；所有写操作需认证，管理与搜索 key 分权，所有路由对外语义通过 OpenAPI 描述。以下 route 是建议路径，实施时可以调整路径，但必须保持行为契约。

### 3.1 P0 必需接口（首发 profile）

| Method / path | 能力 | 要点 |
| :-- | :-- | :-- |
| `GET /health/live` | 进程存活 | 不依赖索引 ready |
| `GET /health/ready` | 可服务检查 | 活动 generation、schema/version、reader 和磁盘状态 |
| `GET /version` | 构建信息 | engine / API / Tantivy / schema profile 版本 |
| `POST /v1/indexes` | 建立/声明 index | 稳定 UID、profile、持久配置；重复请求幂等 |
| `GET /v1/indexes/{uid}` | 查看状态 | generation、版本、doc/chunk 数、大小、可搜索状态；ready 不代表已追平调用方 source |
| `GET /v1/indexes/{uid}/documents/versions` | 反熵/对账 | 有界分页返回已 commit 的 `document_id`、`content_high_water`、`deleted`、`scope_version`；只返回 caller 授权范围，不返回正文或未完成 task |
| `POST /v1/indexes/{uid}/documents:batchUpsert` | 在线整文档替换 | 有界流式 JSON/NDJSON；每个文档一次提交完整 chunk 集合；按内容/metadata 版本幂等；返回持久 task UID |
| `POST /v1/indexes/{uid}/documents:batchMetadataUpsert` | 只更新 scope 元数据 | `scope_version` 门控；不重传正文、不改变 `content_version`；返回 task UID |
| `POST /v1/indexes/{uid}/documents:batchDelete` | 删除/墓碑 | 必须带更高 `content_version`；旧 delete 不能删除新内容或令已删内容复活；返回 task UID |
| `GET /v1/tasks/{task_uid}` | 跟踪任务 | enqueued / processing / succeeded / failed / canceled、进度与稳定错误码 |
| `POST /v1/indexes/{uid}/search/candidates` | 候选召回 | term、可信 `owner_id`/scope、cursor、batch → `(document_id, content_version, chunk_no)`；不得返回正文或 score |
| `POST /v1/indexes/{uid}:verify` | 校验 | golden/manifest/计数/抽样召回；高资源任务走异步 task |

P0 的主写入接口是受限 batch upsert；在线请求体必须流式、有界且按完整文档原子处理。所有 `batchUpsert` 必须校验 `chunk_no` 从 0 连续与相邻 chunk scalar 重叠 ≥63；错误码见 `01 §6`（`invalid_chunk_sequence` / `invalid_chunk_overlap`）。`book-content-package-v1` 暂不作为 P0 HTTP 写入端点，只由离线 CLI 导入；package 与在线 API 共用同一 operation/version 语义。若未来增加 package HTTP API，须先通过 ZIP 解压资源和安全上限测试。

Bootstrap admin key 通过 root-only 配置/系统凭证提供，首次启动后可用受限 CLI 创建服务 key；P1 再提供 key 管理 API。离线 package task 保存 `pack_id`、package SHA-256、profile/pipeline version、`document_id` 与内容版本。调用方的 `owner_id`/scope 必须来自经认证、被授权的服务端上下文；API key 要绑定允许的 index 和 owner 范围，不能仅凭 key 有效就查询所有 owner。引擎强制 scope 预过滤，业务调用方仍负责最终 ACL 和正文精确校验。

维护式 `rebuild` 在 P0 由受限 CLI/运维入口执行：该 index 进入 `rebuilding` 后搜索返回 `503 index_rebuilding`，写入暂停；旧 reader 关闭，旧 generation 文件留盘回滚。调用方须提供稳定快照；重建时该 index 的写 API 暂停，调用方在权威侧暂存/延迟变更，并在新 generation ready 后重放、通过版本对账验证。`ready` 仅代表 generation 可读取且语义兼容，不代表已追平调用方 source。构建校验、manifest 原子切换和新 reader 打开成功后才恢复 ready；不假设双 generation 可同时驻留 512 MB 内存。

### 3.2 通用产品接口（分阶段开放）

| API 能力 | 产品阶段 | 典型语义 |
| :-- | :-- | :-- |
| `POST/GET/DELETE /v1/indexes` | P1 | index lifecycle、UID、主键和 settings |
| `GET /v1/capabilities` | P1 | 声明 engine/API/profile 能力、限制和实际启用的查询语义；客户端不靠猜版本推断能力 |
| `POST /v1/indexes/{uid}/documents` | P1 | JSON 文档 batch upsert；返回 durable task |
| `DELETE /v1/indexes/{uid}/documents` | P1 | 主键列表删除；版本化 tombstone |
| `POST /v1/indexes/{uid}/search` | P1 基础版 | q、filter、limit/offset、requested attributes；仅开放真实实现的语义 |
| `GET/PUT /v1/indexes/{uid}/settings` | P1/P2 | searchable/filterable/sortable/displayed attributes；改设置触发明确 reindex task |
| `GET /v1/tasks/{uid}` | P1 | task 状态、进度、错误码、时间戳 |
| `/v1/keys` 管理端点 | P1 | master/search/write/index-scoped keys；创建/撤销/轮换与审计 |
| backup / restore CLI/API | P1/P2 | 一致 snapshot、校验、异机恢复演练；不是复制当前写入目录 |

通用 search API 的 filter DSL、sort、facet、ranking、highlight 与 typo tolerance 都要先定义语义并按 profile 验收。未知字段/操作返回明确错误，不能默默忽略。不能把候选 recall 的“穷尽候选、调用方后验授权”语义混同为通用引擎的 top-N 搜索 API。

---

## 4. 认证、隔离与失败语义

- 服务端到端 TLS 是部署契约的一部分；若由受信任网关终止 TLS，内网边界、认证和部署要求须另行明确，P0 不以“省内存”为由绕过证书/传输威胁分析。生产服务不允许 public anonymous write。Master/admin key 只用于管理；search key 只读；write/index key 限定 index UID 和授权 owner 范围。key 只存哈希/安全派生值，不回显明文；支持轮换与撤销。
- 每个请求均检查 index 和 key scope；授权模型至少区分 principal、允许的 index UID、允许的 owner 范围和过期时间。scope 更新若改变 owner，必须验证 principal 对目标 owner 的授权，不能因原 owner 有权限就默许跨 owner 转移。对每个租户/索引设置文档数、请求体字节、chunk 数、并发、任务队列、候选枚举和执行时间上限。
- 查询成本受限不等同于结果数量受限：高频 1-gram、term 数、每 term 候选扫描和 API key 并发都必须有预算；`limit=20` 不能作为只扫描 20 条的证明。
- 候选模式只通过 server-to-server key 调用；服务不直接暴露给最终用户客户端，除非调用方明确选择通用产品 search API。候选数据不可信，调用方必须复核自己的权限与数据版本。
- 错误响应至少含稳定 `code`、安全的 `message`、关联 ID；5xx 细节只进脱敏日志。建议错误：`index_not_found`、`index_not_ready`、`index_rebuilding`、`cursor_stale`、`version_conflict`、`invalid_query`、`task_not_found`、`unauthorized`、`forbidden`、`rate_limited`、`index_unavailable`、`resource_exhausted`。
- 服务不可用时调用方得到 `503 search_unavailable`；不得偷偷切换语义不同的 backend。
