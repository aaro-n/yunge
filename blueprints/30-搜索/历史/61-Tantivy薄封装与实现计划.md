# 61 — Tantivy 薄封装与实现计划

> 🔴 **定位已由 `55` D-30/D-32 与 `71` 修订**：本文仅是 Tantivy 被显式选作 **external 可选增强**时的实现计划；**MVP 不实现**，不是默认搜索主线。
> **状态**：条件性实施计划草案；不得覆盖架构 ADR 或 PoC 验收结果。
> **上位决策**：`55` D-30；搜索模式契约见 `60`。
> **目的**：在不 fork Tantivy、不重造搜索引擎的前提下，评估 Tantivy 0.27 作为 PG 查询执行补充的集成成本；PG 仍是内容、权限和版本权威。
> **当前事实**：正文索引、搜索服务和 PG Outbox 尚未实现。PG 迁移是前置 P0；Tantivy PoC 未通过前，不应将其作为已准入能力。

---

## 0. 结论

1. **不维护 Tantivy fork**。锁定官方 Tantivy 0.27.x 与 `Cargo.lock`；只通过公开 API 使用索引、查询、reader、writer、merge 和 tokenizer 功能。
2. **搜索节点运行一个 `yunge-search` 服务进程**，Tantivy 作为 Rust library 嵌入该进程。它不是 App 进程内的 Tantivy，也不是额外再启动一个 Tantivy daemon：仅在 external 增强启用时按 `55` D-26 分为 App、PG、Search 三个节点；MVP 不部署 Search 节点。
3. **只实现 `60` 规定的检索能力**：内置 unigram/bigram 候选召回、完整枚举、PG 原文/ACL 复核、文档级 AND 与业务排序。不实现通用搜索产品功能。
4. **PG 是内容、权限、版本和任务状态的权威**；Tantivy 只保存可重建的候选索引。Outbox、版本门控、删除墓碑、重建和回滚属于云阁/Yunge 集成层，不指望搜索库自动提供。
5. **`reference/tantivy-lizi` 作为设计参考，不把 Bichon、Lnx、Quickwit 或 `tantivy-cli` 整个作为运行依赖。** 复用必须逐模块审许可证、版本、API、内存和与 PG 契约的适配成本。

### 当前部署是否必须安装 Tantivy

- 当前代码尚未实现正文搜索；仅有元数据 LIKE 搜索，因此现阶段运行 App 不需要 Tantivy。
- 默认正文搜索不要求部署 Tantivy：按 `55` D-30 使用 PG 原生 FTS 与 PGroonga 按语言路由。
- 只有显式选择 Tantivy 补缺或全量模式时才部署 `yunge-search`；服务不可用时不得静默改走语义不同的模式，应按 `60` 返回错误并保留 PG 权威路径。

---

## 1. “薄封装”的范围

薄封装不是把所有搜索功能都塞进一个巨大模块，而是让 Tantivy 只做它擅长的索引与候选召回，并把业务不变式放在清晰的边界上。

| 能力 | 由谁负责 | 本项目处理方式 |
|---|---|---|
| 倒排索引、segment、reader/writer、merge | Tantivy | 使用官方 0.27 API；不改引擎源码 |
| unigram/bigram 分词 | Tantivy 内置 tokenizer | 使用 `NgramTokenizer(1,1)` 与 `(2,2)`；不接入 jieba、Lindera 或自定义词典 |
| 用户查询安全构造 | SearchService + Tantivy Query API | 将归一化后的查询转为 `TermQuery` / `BooleanQuery`；**不把原始输入交给通用 Query Parser 执行** |
| 连续子串精确性 | PG + `60` normalizer | Tantivy 只召回候选；PG 在 `content_nfc` 上逐条验证 |
| ACL 与撤销 | PG | 每次查询按当前 ACL 复核；索引不存 ACL |
| 内容版本、更新/删除顺序 | PG Outbox + IndexWorker | 版本门控、按文档串行、带版本删除墓碑；旧事件拒绝 |
| BM25、引擎字段权重、引擎位置高亮 | MVP 不使用 | Tantivy `Basic` 记录，不存词频/位置/原文；排序和高亮按 `60` 在 Service/PG 完成 |
| API、TLS、服务凭证、状态与监控 | 云阁/Yunge | 实现最小内部服务接口；不暴露管理接口到公网 |
| 备份、重建、generation 切换 | 云阁/Yunge 调用 Tantivy | 新目录构建、校验、reader 切换、旧 generation 回滚 |

**因此，“10 项自研”不能直接等同于“重造 Tantivy”。** 查询语法、评分、高亮等泛化能力按当前语义可以删减；Outbox、ACL、版本、重建等则是业务一致性要求，换成其他外部搜索引擎通常仍然需要。

---

## 2. 目标部署与服务边界

```text
浏览器 / Flutter / OPDS
        │ 原始 query
        ▼
Rust App / SearchService（App 节点）
  ├─ 身份与 API 权限
  ├─ query 校验、按 `60` 归一化
  ├─ 调用内部 Search API 获取候选 ID
  ├─ PG 校验 content_version、当前 ACL、content_nfc 精确子串
  ├─ 多词文档级 AND、元数据/正文结果合并、稳定排序与分页
  └─ 从 PG 构造匹配位置/snippet
        │ HTTPS + 证书校验 + 服务凭证
        ▼
`yunge-search`（独立 Search 节点，单个服务进程）
  ├─ Tantivy Index / 单一 IndexWriter / IndexReader
  ├─ 内部 Recall、Upsert、Delete、Health API
  ├─ 按批 commit，受控 merge
  ├─ build / verify / inspect / rebuild 子命令
  └─ 不保存原文，不保存 ACL，不向客户端暴露内部候选 API

PostgreSQL 16（独立 PG 节点）
  ├─ document_chunks.content_nfc / locator / content_version
  ├─ ACL 权威数据
  └─ search_outbox / index_state / index_generation
```

### 2.1 IndexWriter 与 Outbox 消费者

Tantivy 对一个索引应使用一个受控 writer；不能让多个 handler 各自创建 writer 并发写同一目录。

`60` 已规定 outbox、版本门控和单写入契约，但实现前还要把**Outbox 消费者的进程归属**明确写入 `60`：

- **建议方案**：由 Search 节点上的 `yunge-search` 单一 worker 领取 PG Outbox，读正文、执行版本校验并更新同一 IndexWriter。PG 使用仅限所需表/列的服务账号、TLS 连接；搜索节点没有 ACL 管理权限。
- 如果安全部署不允许 Search 节点访问 PG，则由 App worker 领取 Outbox，并向 Search API 推送带版本的文档事件；仍必须保证同一文档顺序和幂等。
- 两种方案只能选择一种作为唯一消费者；不能 App 与 Search 同时消费同一 Outbox。

这个选择不改变 PG 为唯一事实源，也不能省略 Search API 的服务认证。

### 2.2 App/Search API 的职责

- 用户 API 只由 App 暴露；Search 节点仅在内网监听，防火墙只允许 App 节点访问。
- Search API 的 Recall 返回 `document_id`、`chunk_id`、`content_version` 和内部游标，不返回正文、snippet 或未校验的可见性信息。
- Search API 不负责最终用户 ACL；App 的 SearchService 必须在客户端分页、用户可见候选上限、排序、计数和 snippet 之前完成 PG 复核。
- `RecallCursor` 只在内部使用；客户端 `SearchCursor` 由 App 管理，并绑定 `index_generation`、查询指纹和排序版本（见 `60` S-8）。

---

## 3. Tantivy 索引与查询的最小实现

### 3.1 Schema

严格按 `60` §4：

| 字段 | Tantivy 设置 | 作用 |
|---|---|---|
| `document_id` | fast field | 书级聚合、批量删除 |
| `chunk_id` | fast field | 定位正文 chunk |
| `content_version` | fast field | PG 版本门控 |
| `gram_uni` | `NgramTokenizer(1,1)` + `IndexRecordOption::Basic` | 单 scalar 查询 |
| `gram_bi` | `NgramTokenizer(2,2)` + `IndexRecordOption::Basic` | ≥2 scalar 查询候选 |

- 不存 `content_nfc`、ACL、positions、term frequency 或引擎 score。
- `NORMALIZER_VERSION`、schema 版本和 Tantivy 版本纳入 `index_version`。
- 不因参考项目使用了专用 tokenizer，就把其邮件/语言 analyzer 移植到云阁/Yunge。

### 3.2 查询步骤

1. App 按 `60` 校验空白、64 scalar 上限，并执行统一 normalizer。
2. 空格分隔为子查询；标点是普通字面字符，不作为 DSL 操作符。
3. 单 scalar 查询使用 unigram；≥2 scalar 查询通过注册的 Tantivy bigram tokenizer 生成相邻 gram，去重后构造 AND 候选查询。不得在 App/CLI 另写一份 tokenizer；索引侧与查询侧使用同一注册配置并由 golden vectors 对拍。
4. Search 节点用 `DocSet` 分批**完整枚举**，不使用 Top-K；重复 gram、候选误报和真正子串由 PG 原文验证处理。
5. App/PG 逐批检查 `content_version`、当前 ACL 和连续子串；仅保留授权且精确命中的结果。
6. 多词按文档级 AND 合并；元数据结果与正文结果的排序键按 `60` S-9 在 API 实施前定稿。
7. 达到 `MAX_ENUMERATED` 时返回 `truncated=true`；不把未经 PG 验证的 ID、snippet 或计数暴露给客户端。

不实现任意 `OR/NOT`、模糊词典扩展、引擎分数融合或“搜不到自动放宽”。将来需要这些功能时，先修订产品语义和验收集。

### 3.3 IndexWriter 与执行器

- 每个 Search 节点每个 active generation 一个 writer；线程数固定为 1，不能照搬其他项目的 writer 线程或缓冲区默认值。
- Tantivy 写入和 merge 是阻塞操作；不得直接长时间占用 Tokio async executor。通过单一有界写入 worker 或受控 blocking task 执行，并限制批大小。
- 初始批上限按 `60`：≤200 chunks 或 ≤8 MiB，满足任一上限即 commit；最终以负载测试调整并版本化记录。
- 记录 commit 耗时、待处理数量、merge 状态、generation 和错误；每次失败都保留 PG Outbox 重试依据。
- **不采用 Bichon 的固定 4 writer threads / 64 MiB buffer**：该设置属于其附件索引，不适配云阁/Yunge 的 512 MB Search 节点。

---

## 4. PG 一致性、删除与重建

### 4.1 正常写入

1. PG 事务写入正文 chunk、定位、递增 `content_version` 和 Outbox 事件。
2. 单一 Outbox worker 按文档顺序处理；事件 ID 只作标识，不能当提交顺序水位线。
3. 写 Tantivy 前对照 PG 当前版本；旧 upsert/delete 直接丢弃。
4. Upsert 使用 `delete(document_id)` + add 当前版本的全部 chunks，随后按批 commit。
5. Delete 必须携带 `document_id + content_version`；PG 持久化 tombstone，不允许无版本按 ID 删除。
6. commit 成功后更新 Outbox/index state；worker 崩溃或重复消费必须幂等。

### 4.2 重建与 generation 切换

按 `60` §6.3 / §8.3 执行：快照边界 → 临时 generation 构建 → 消费快照后的 Outbox → 按文档比对版本与计数 → 校验索引完整性 → 发布 generation → Search 进程 reopen reader 并原子切换 → 保留旧 generation 供回滚。

**仅对目录执行 `rename` 不等于运行中的 reader 已切换。** 必须有 generation 发布、reader 重开、请求级 generation 绑定和旧 generation 保留/清理策略。

---

## 5. `reference/tantivy-lizi` 的可借鉴范围

| 快照项目 | 可借鉴 | 不直接复用的原因 |
|---|---|---|
| **Bichon** | `attachment.rs` 的有界 channel、单 writer、1000 条/60 秒 commit、backup flush 前 drain、merge policy 与 shutdown flush，可作为 worker/维护流程样例 | 邮件 schema、`bichon-memdb`、blob store 和 Poem API 与云阁/Yunge 紧耦合；不是独立通用 Search crate，也没有 PG Outbox/PG ACL 集成。快照的 Tantivy 依赖为 0.26.1，不是本项目锁定的 0.27。**本地快照 LICENSE 是 MIT**，贴文中 AGPL 判断不适用于此份快照；发行版/商业功能仍需按具体代码核对。 |
| **Lnx** | Query AST 的类型拆分、配置与 reader/writer 参数分层可供设计参考 | 本地 README 明确提示当前分支是开发版；`lnx-server/src/apis/query.rs` 的 select/explain 目前只是 `dbg!` 并返回 `true`，不能把 README 功能列表视为已实现。Lnx 整体 `LICENSE` 是 AGPL-3.0；不作为云阁/Yunge 依赖。 |
| **`lnx-search-tantivy`** | 可用于研究 Tantivy fork 对异步/并发的改动 | Lnx workspace 实际指向 Git `lnx-dev` 分支；本地 fork 清单不是稳定 Rust crate API。其 `Cargo.toml` 标 MIT、快照 `LICENSE` 为 Apache-2.0，许可元数据不一致；未解决前不复制或依赖。 |
| **`tantivy-cli`** | JSONL 导入、索引管理命令、merge 和参数 UX | `serve` 是单独 HTTP 进程，使用简单 Iron server；没有云阁/Yunge 的 TLS/服务认证、ACL、PG 校验、可靠 Outbox 或在线更新契约。其默认线程/缓冲参数不能照搬 512 MB 节点。 |
| **Quickwit** | 大型 Tantivy 系统的索引管理、任务和可观测性设计 | 完整独立搜索服务/分布式系统，不是嵌入 Axum 的薄 crate，与单节点 1 vCPU / 512 MB 目标不匹配。 |

**复用原则**：优先复用官方 Tantivy 公开 API；参考项目只提取经过本项目测试的局部模式，不把整套应用、运行时或授权义务带入云阁/Yunge。第三方代码引用必须记录来源、版本/commit、许可证和本地修改。

---

## 6. 当前代码结构建议

沿用单 crate 和 `59` 文件规模规则；下面是模块边界建议，不要求先创建空文件：

```text
src/search/
├── mod.rs                 # 公共 SearchService / error re-export
├── normalizer.rs          # 已有；以 60 为契约
├── query.rs               # 查询校验、terms 规划，不实现通用 DSL
├── service.rs             # App 侧调用、PG ACL/原文复核、多词合并
├── backend.rs             # `60` SearchBackend / DTO 边界
├── tantivy/
│   ├── schema.rs          # schema、tokenizer、版本
│   ├── index.rs           # writer/reader 生命周期与 generation
│   ├── recall.rs          # unigram/bigram BooleanQuery、DocSet 分批枚举
│   ├── writer.rs          # 版本化 upsert/delete、commit
│   └── rebuild.rs         # build/verify/publish/rollback
└── outbox/
    ├── worker.rs          # 唯一消费者、batch、retry
    └── version_gate.rs    # PG 当前版本、墓碑和过期事件拒绝

src/bin/yunge-search.rs   # Search API + serve/build/verify/inspect/rebuild 子命令
```

根据 `59`，业务源文件超过 400 行告警、超过 800 行失败；不要把所有内容塞进 `search.rs`，也不要为对齐示意图预先创建空模块。App 的用户-facing handler 只调用 `SearchService`，不得直接依赖 Tantivy。

---

## 7. 分阶段实施与 Go/No-Go

### 阶段 0：固定接口边界

- [ ] 确认 Outbox worker 归属与 Search 节点 PG 网络权限（§2.1），写回 `60`。
- [ ] 定稿元数据/正文统一排序键与分页 cursor（`60` S-9）。
- [ ] 明确全文搜索关闭/未部署时的 API 行为；与服务故障的 `503` 区分。
- [ ] 完成 PG 迁移前不在 SQLite 过渡态实现正文索引。

### 阶段 1：最小 PoC

使用 Tantivy 0.27，仅实现 `schema → ingest → recall → PG verify`，不用 UI、不引入 fork。先过 `60` Q-1–Q-18 的正确性与安全断言，再运行 10 万 chunk、单 writer、1/2/3/10 scalar 查询、冷/热缓存和并发 1/5/10 的资源矩阵。

### 阶段 2：一致性与恢复

- [ ] 真实 PG Outbox 测重复事件、乱序 upsert/delete、worker 重启、tombstone 和重试。
- [ ] 测 1 万次增量更新/删除、全量重建、双 generation 并存和 reader 原子切换。
- [ ] 测撤销共享后立即搜索，未授权 ID/snippet/count 均不得返回。
- [ ] Search 节点 512 MB 内存下 OOM = 0；不以 swap 通过验收；记录 merge 和重建峰值。

### 阶段 3：服务与受控上线

- [ ] 内部 Search API 仅 Search node 上运行，内网访问；HTTPS 证书校验和服务凭证按 `60` §9。
- [ ] App SearchService 集成 PG 校验、排序、分页、snippet/highlight。
- [ ] 维护命令用同一 `yunge-search` 二进制；索引变更通过 generation 发布，不在运行中的 active 目录直接重建。
- [ ] 先小规模真实书库观察召回、误报、内存、索引体积和恢复，再决定是否上线正文搜索。

### Go/No-Go

- **Go**：Q-1/Q-2 正确性门槛、权限/版本门槛、容量门槛全部通过；`55`/`60` 的 PoC 状态回写具体数字。
- **No-Go**：候选召回不完整、ACL 泄漏、旧事件能复活数据、资源超限或 reader 切换不可恢复。停止 Tantivy 上线；默认仍保持 D-30 的 PG FTS/PGroonga 路由，只有经正式决策和 PoC 才切换其他外部后端。

---

## 8. 参考资料与核验边界

- 项目搜索模式、PG 权威边界、ACL、一致性与验收以 `55` D-30 和 `60-搜索语义与后端契约.md` 为准；本文仅是 Tantivy 作为可选外部后端的实施草案。
- 本文关于 Bichon/Lnx/Tantivy CLI 的观察仅代表仓库 `reference/tantivy-lizi` 快照。上游后续版本、分支或商业版本可能不同；复用前必须重新核验 commit、Cargo 依赖和许可证。
- 本计划不宣称 Bichon/lnx 的某个模块已能作为独立 crate 直接接入，也不以 README feature list 代替源码与集成测试。
