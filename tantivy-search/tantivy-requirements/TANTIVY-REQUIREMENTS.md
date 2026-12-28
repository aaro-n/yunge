# Tantivy 0.27 集成要求

> **状态：Proposal，2026-12-02。** 本文把 `blueprints/01`–`06`、`docs/adr/002` 与
> `docs/standards/README.md` 中与 Tantivy 有关的约束汇总成可执行清单。
>
> **边界：本文位于 `tantivy-search/tantivy-requirements/`（本项目内新建的独立目录），
> 只提出要求和审查意见，不修改 `tantivy-search/` 现有代码、文档或配置。** 文中
> `blueprints/...`、`docs/...`、`reference-projects/...` 均指上一级 `tantivy-search/`
> 下的对应路径；如无特别说明，`本项目` 指待独立的 `tantivy-search` 引擎项目。
>
> **本文不是新的 L1 契约**；与蓝图冲突时以蓝图为准。本文新增的数值、测试 ID 和目录规则，
> 应由 `tantivy-search` 维护者在实现前回写对应蓝图/ADR，不能只停留在本文。
>
> **固定参考点**：Tantivy `0.27.0`，annotated tag `a22c1b18`，commit `67889269`。
> 引用语义时以 `reference-projects/tantivy/` 的该快照为准；不得用 `main` 分支行为替代。

---

## 0. 结论先行

1. **只用官方 `tantivy` crate 的公开 API**，运行依赖锁定 `0.27.x`（当前 `Cargo.toml` 写
   `0.27.0`，实际由 `Cargo.lock` 固定；语义参考固定 `0.27.0`/commit `67889269`），不 fork、
   不复制源码、不引入 `path` 依赖或 workspace member。
2. **一个逻辑索引、全进程最多一个活跃 `IndexWriter`**；writer 与 merge 线程数、内存预算必须
   在 S1 实测，不能依赖 `Index::writer(memory)` 自动线程数或 `IndexWriterOptions` 默认值；
   具体配置方式是推导/建议，不是 L1 已定值。
3. **Tantivy 目录必须与 metadata/task/package/临时文件分离**；每个 index/generation 使用独立
   目录是 Tantivy `meta.json` 语义推导 + 实现建议，具体布局未在 L1 定稿。
4. **Tantivy 不是无界写入器**：chunk、文档、batch、package、查询、token 都有硬上限；
   自己的单文件/单输入上限必须在调用 Tantivy 之前执行。
5. **写入可见性以 `commit()` + 显式 `IndexReader::reload()` 为准**；默认的
   `ReloadPolicy::OnCommitWithDelay` 不保证 `commit()` 返回时新 reader 已可见。
6. **不存正文、不返回 score、不做 Top-K**；只做 `book-substring-v1` 的候选召回，
   完整枚举受 10,000 chunk 上限约束。
7. **单文件代码行数不是 tantivy-search L1 的硬性质量门槛**：`blueprints/04 §1` 明确
   “文件行数只作职责拆分提示，不作为硬性质量门槛”。父项目的 400/800 工程标准只能作为
   参考/提案；若要设硬门，必须先改 L1/ADR。见 [`CODE-FILE-SIZE.md`](CODE-FILE-SIZE.md)。

### 0.1 设计文档能确定什么（审计结论）

**能直接确定（L1 明示）**：

- Tantivy `0.27.x` + Rust MSRV ≥1.91；只用公开 API，不 fork、不复制参考库。
- `book-substring-v1`：自定义 `CharNgram`、1-gram/2-gram、scalar position、scope 先过滤、
  每 term 10,000 chunk 上限；不存正文、不返回 score、不做 Top-K。
- 单逻辑索引、全进程最多一个活跃 writer；`commit` + 显式 reader reload 后才可见；
  同一 commit 内删除旧 chunks 并写入新版本 chunks。
- 1 vCPU / 512 MiB cgroup 硬门槛；OOM=0、无 swap、`memory.peak ≤448 MiB`、全库 P95 ≤300 ms。
- 维护式 rebuild、旧 reader 关闭、旧 generation 文件保留、manifest 原子切换。
- 在线 batch / package 必须流式处理并有硬上限；但**具体数值未定**。

**只能推导或需 S1 PoC 验证（设计文档未给值）**：

- 字段 `FieldType`、indexed/stored/fast 组合、`IndexRecordOption`。
- writer 内存预算、worker/merge 线程数、merge policy、删除比例阈值。
- “显式 reader reload”是 L1 要求；是否使用 `ReloadPolicy::Manual` 是实现选择。
- 索引目录布局、generation 命名、锁文件处理（Tantivy 语义推导，需实现决策/ADR）。
- tokenizer 注册名、schema/version 细节、索引排序。

**设计文档明确未定（TBD）**：

- 请求体/文档数/chunk 数/解压字节/临时磁盘/任务队列上限。
- package 单文件解压大小、压缩比、文件数、路径深度。
- 单文档最大 chunk 数、batch 上限、shard 方案。
- 索引 segment 参数、writer/merge 资源预算的最终值。

**不能由当前 L1 支持**：

- **单文件代码行数硬门槛**：`blueprints/04 §1` 明确说它只是职责拆分提示，不是硬性质量
  门槛。父项目 `scripts/file-size.policy` 的 400/800 不是 tantivy-search 的 L1；若要引入，
  必须先改 L1/ADR。
- `200 MiB` / `50 MiB` / `64 MiB` 等数值来自来源项目；`tantivy-search` 的 L1 只说“必须在
  S0 固化”，没有给出这些数字。

---

## 1. 版本、依赖与代码边界

| ID | 要求 | 依据 | 验证 |
| :-- | :-- | :-- | :-- |
| TNT-001 | 运行依赖允许 `tantivy 0.27.x`（`Cargo.toml` 当前 `0.27.0`，实际由 `Cargo.lock` 固定）；语义参考固定 `0.27.0`/commit `67889269`。升级前评估索引格式、内存、体积和 API 语义 | `AGENTS.md`、`blueprints/03 §1`、`docs/standards` | `cargo tree -i tantivy`；`Cargo.lock` diff |
| TNT-002 | Rust MSRV ≥1.91；不得引入抬高 MSRV 的 feature 或依赖 | `blueprints/03 §1` | CI 的 pinned toolchain |
| TNT-003 | 只使用公开 API；不得 fork Tantivy、不得复制 `reference-projects/tantivy/src`、不得把参考库编进构建 | `AGENTS.md`、`docs/standards §6` | 代码审查；`deny.toml`/依赖树 |
| TNT-004 | 新增 Tantivy feature 前先评估编译体积、运行内存、文件格式与回滚；P0 需要 `mmap`，不因为“可能有用”开启额外 feature | `blueprints/03 §1`、`04 §2` | feature 清单与资源实测 |
| TNT-005 | 首版保持单 crate；Tantivy 集成放在 `src/tantivy/` 子模块，不得提前拆成多个 crate | `blueprints/04 §2 S0` | 目录与 `cargo metadata` |

**禁止**：直接把 `reference-projects/tantivy` 作为路径依赖；用 `main` 分支源码补 0.27.0 的 API
空白；把 Tantivy 类型泄漏到 HTTP handler 或调用方 DTO。

---

## 2. 输入模型与单文件/单输入上限

### 2.1 Tantivy 实际接收什么

`book-substring-v1` 的 Tantivy 输入**不是原始 PDF/EPUB，也不是整本书**，而是一条已经切好的
正文 chunk。原始文件、包解压、NFC 归一化、chunk 切分都在进入 Tantivy 之前完成。

| 输入层级 | 上限 | 来源/状态 | 对 Tantivy 的含义 |
| :-- | :-- | :-- | :-- |
| 原始书籍文件（上游） | `MAX_UPLOAD_BYTES = 200 MiB`（来源项目参考值） | **不是 tantivy-search L1 数值**；本项目不接收原文件 | Tantivy **MUST NOT** 读取、解析或 mmap 原始 PDF/EPUB |
| 生产上传/内容包 | 原始文件 50 MiB；内容包 ZIP 64 MiB（来源项目参考值） | **不是 tantivy-search L1 数值**；本项目须在 S0 重新固化 | 属于导入层，不直接成为 Tantivy 输入 |
| 内容包 ZIP | `<来源项目参考 64 MiB；tantivy-search 未定>` | `blueprints/01 §2.1` 只要求包/解压/单文件/压缩比/文件数/路径深度在 S0 定为可测试数值 | package parser **MUST** 流式读取并拒绝超限；Tantivy 永远看不到 ZIP |
| 包内单个文件（解压后） | **TBD**，必须在实现 package parser 前固化 | `blueprints/01 §2.1`、`blueprints/06 PKG-002` | 不得把整个条目读入内存；超限整体拒绝 |
| 单个 chunk | ≤1024 Unicode scalar、≤8192 UTF-8 bytes；相邻 overlap 63 scalar | `blueprints/01 §2`、`blueprints/06 DOC-012` | 一条 chunk 对应一个 Tantivy 文档；不得切断 UTF-8 字符 |
| 单个文档（父文档） | 该版本完整 chunk 集合；最大 chunk 数 **TBD** | `blueprints/01 §2.1`、`04 §2 S0` | 必须在 `add_document` 前限制数量；不得无界聚合 |
| 单个 batch | 请求字节、文档数、chunk 数、临时磁盘均 **TBD** | `blueprints/01 §2.1`、`03 §1.1` | 队列与 batch 必须有界；不允许无界缓冲 |
| 单条查询 | 原始 ≤1024 UTF-8 bytes；归一化后 ≤64 scalar | `blueprints/01 §3.1` | query token 数有界；不得把原始输入交给通用 Query Parser |
| 单个 Tantivy token | ≤65,530 bytes（`MAX_TOKEN_LEN = u16::MAX - 5`） | Tantivy `src/tokenizer/mod.rs`、`src/postings/postings_writer.rs` | 超过上限的 token 会被下游丢弃并告警；本项目必须在 tokenizer 层断言不超限 |
| 单个代码文件行数 | **L1 未规定硬上限** | `blueprints/04 §1` 明确：文件行数只作职责拆分提示，不作为硬性质量门槛 | 父项目 400/800 只能作参考/提案；若设硬门必须先改 L1/ADR；见 §9 与 [`CODE-FILE-SIZE.md`](CODE-FILE-SIZE.md) |

> `200 MiB` 是来源书库项目当前的上传常量，生产部署目标另行收敛到 50 MiB；两者都属于
> **上游导入边界**，不是 `tantivy-search` 的 Tantivy 输入。本项目若要把它们变成自己的契约，
> 必须在 S0 重新固化，不能从来源项目暗中继承。

### 2.2 Tantivy 自身没有“单文件大小”配置

Tantivy 0.27 的公开 API 没有“单个索引文件最大字节数”之类的配置；segment 文件由 Tantivy
自己写、自己回收。因此：

- **MUST NOT** 为了让单个文件变小而手动拆分/合并 Tantivy 的 segment 文件，或按文件大小移动
  `meta.json`、`*.term`、`*.idx`、`*.pos`、`*.store` 等文件。
- **MUST** 把项目自己的单文件/单输入上限放在 Tantivy 之前：chunk 上限、文档 chunk 数、
  batch 字节数、package 单文件/解压总量。
- **MUST** 把 Tantivy 的 token 上限当成硬约束：`MAX_TOKEN_LEN` 超出会导致 posting 被丢弃，
  表现为“合法查询召回缺失”，而不是写入报错。自定义 `CharNgram` 必须在生成 token 时检查。
- **MUST** 在资源测试中计入 `content_norm` 的一对多展开（例如 1024 个 `İ` 展开为 2048
  scalar/3072 bytes），不能只按 `content_nfc` 的 8192 bytes 估算 writer 内存。

### 2.3 单文件上限的执行顺序

```text
原始文件/包上传
  → 校验包 ZIP、解压总量、单文件大小、压缩比、文件数、路径（导入层）
  → 读取 chunks.jsonl，校验 chunk ≤1024 scalar / ≤8192 bytes、chunk_no 连续、overlap ≥63
  → 校验单文档 chunk 数、batch 字节数、临时磁盘上限
  → normalize + CharNgram（检查 MAX_TOKEN_LEN）
  → Tantivy add_document / delete / commit
```

任何一层超限都必须**整体拒绝**，不能部分应用，也不能把超限输入交给 Tantivy 后依赖它报错。

写入时还必须校验 `chunk_no` 从 0 连续、相邻 chunk 的 scalar 重叠 ≥63；不满足则整文档拒收，
错误码为 `invalid_chunk_sequence` / `invalid_chunk_overlap`。这是 `06 D4` 已拍板的决策；
`06 §10` 明确 `01 §6` / `03 §3.1` 的契约同步仍是待办，不能假装已经写进 L1 错误表。

---

## 3. Schema 与 tokenizer

### 3.1 逻辑字段

`book-substring-v1` 的字段语义由 `blueprints/01 §4` 和 `03 §2.2` 定义；下表“Tantivy 要求”
是**候选实现**，不是 L1 已定值：

| 字段 | 语义 | 候选 Tantivy 配置（待 S1 PoC 验证） |
| :-- | :-- | :-- |
| `document_id` | 父文档 ID，候选主键的一部分 | 必须可索引/过滤/删除且可取回；indexed+fast 是候选，fast vs stored 由 PoC 决定；禁止当自增业务主键解释 |
| `owner_id` / `library_id` / `collection_ids` | 可信 scope 过滤 | 必须可索引过滤；是否 fast 由 PoC 决定；scope 过滤必须先于候选上限 |
| `content_version` / `scope_version` | 版本门控、替换、墓碑 | 必须可取回/可比较；fast 是候选实现 |
| `chunk_no` | 文档内序号 | 必须可取回；fast 是候选实现；候选身份 `(document_id, content_version, chunk_no)` |
| `content_uni` | 1-gram 候选召回 | 自定义 `CharNgram(1,1)`；不存正文；`IndexRecordOption` 由 PoC 决定 |
| `content_bi` | 2-gram 候选召回，保留位置 | 自定义 `CharNgram(2,2)`；需要 position；`Basic`/`WithFreqsAndPositions` 由 PoC 决定 |

具体的 `FieldType`、indexed/stored/fast 组合、`IndexRecordOption` 必须在 S1 PoC 中逐项验证，
不能仅凭字段名假定。P0 **不存**正文、snippet、HTML、原始 query。

### 3.2 自定义 `CharNgram`

- 逻辑 position 以 **Unicode scalar** 为定义单位；Tantivy/UTF-8 byte offset 不能冒充 scalar
  position。`Gram.byte_range` 是 UTF-8 字节区间，供 Tantivy offset 使用。
- Tantivy 0.27 内置 `NgramTokenizer` 把 `token.position` 硬写为 `0`，且 offset 是字节区间；
  因此不能直接用它实现 `content_bi` 的 scalar position。继续使用本项目 `src/char_ngram.rs`。
- tokenizer 必须在索引侧和查询侧注册**同一名称、同一参数、同一版本**；tokenizer 配置变化
  必须升 `tokenizer_version` 并重建，不得原地复用旧索引。
- `content_norm` 必须由 `nfc-v1` 生成；禁止 NFKC/NFKD、词典分词、繁简转换、词干化和同义
  扩展（`01 §3.1`）。Tantivy 只索引这个 `content_norm` 的 gram，不索引原始 `content_nfc`。
- 每个 gram 的 token 文本远小于 `MAX_TOKEN_LEN`（1-gram 最多 1 个 scalar，2-gram 最多 2 个
  scalar），但仍须在 tokenizer 出口做防御性检查，防止未来参数变化引入超长 token。
- 标点、`C++`、`#` 等按普通字面 scalar 处理，不交给通用 Query Parser 解释为操作符。

### 3.3 查询构造

- 使用 `TermQuery` / `BooleanQuery` 组合已归一化的 gram；**MUST NOT** 把原始用户输入直接交给
  Tantivy 的通用 Query Parser。
- 1 scalar 查询走 `content_uni` 的 1-gram；≥2 scalar 查询用 `content_bi` 的 2-gram 缩小候选。
- `content_bi` 命中只是候选，允许假阳性；不得因为 bigram 命中就宣称精确子串命中。
- P0 不使用 BM25、fieldnorm、score 或 Top-K；排序由调用方/上层按稳定键决定。

---

## 4. Writer、commit 与 reader 生命周期

### 4.1 单 writer 与显式配置

Tantivy 0.27 的 `IndexWriterOptions` 默认值是：

- `memory_budget_per_thread = MEMORY_BUDGET_NUM_BYTES_MIN`（15,000,000 bytes，约 15 MB）；
- `num_worker_threads = 1`；
- `num_merge_threads = 4`。

`Index::writer(memory)` 还会按 `available_parallelism()` 自动选择线程数（最多 8）。在 1 vCPU /
512 MiB 环境下，**不得依赖这些默认值**。注意：线程数是需要测量的参数，不是永久常量；
`docs/standards §5` 已明确不采纳“未经实测就固定 `with_num_threads(1)` / 禁用 merge”的建议。

| ID | 要求 |
| :-- | :-- |
| TNT-WRITER-001 | **推导/建议（L1 只要求 S1 实测）**：使用 `writer_with_options`，显式设置 `num_worker_threads`、`num_merge_threads`、`memory_budget_per_thread(...)`；初始候选为 1 worker/1 merge，但最终值必须由本项目 cgroup 实测决定，预算不得低于 15 MB。**不得把未验证的线程数写死为永久常量，也不得无意沿用默认 4 merge 线程** |
| TNT-WRITER-002 | 全进程每个 index 最多一个活跃 `IndexWriter`；不得多个 HTTP handler 各自创建 writer，也不得并发构建多个 generation/shard |
| TNT-WRITER-003 | writer 是阻塞式 API，不得直接在 Tokio async executor 上长时间执行；用单一有界 worker / 受控 blocking task |
| TNT-WRITER-004 | 关闭时调用 `wait_merging_threads()` 或确保 writer drop 后 merge 线程结束；不得在 merge 未完成时切换 generation |

### 4.2 commit 与可见性

Tantivy 的写入在 `commit()` 前不可搜索。`commit()` 返回后数据已持久化，崩溃可从最后一次 commit
恢复；但**已打开的 `IndexReader` 不会同步看到新 commit**：

- 默认 `ReloadPolicy::OnCommitWithDelay` 是异步 reload，`commit()` 返回时可能仍看到旧状态。
- 本项目 **MUST** 在 `commit()` 成功后显式调用 `IndexReader::reload()`（`01 §5.2`、
  `03 §1.1`）；建议用 `ReloadPolicy::Manual` 让 reload 可控。只有 reload 成功后才允许把
task/operation 标记为 `succeeded`。
- 每次查询取一个 `Searcher` 并全程使用；同一查询不能混用不同 searcher 的 segment 集合。

### 4.3 删除、替换与墓碑

- 按 `document_id` 删除旧 chunks（Tantivy `delete_term`/`delete_query` 的具体 API 由 PoC
  决定）只影响之前 commit 的文档，以及同一 commit 中更早加入的文档；删除本身也要 `commit()`
  后才可见。
- 整文档替换必须在**同一个 commit** 中完成：按 `document_id` 删除该文档所有旧 chunk，再加入
  新版本全部 chunks。不能先删后分多次 commit，也不能让新旧版本同时可见。
- 新版本 chunk 数少于旧版本时，必须确保旧尾部 chunk 被删除；不能留下 ghost chunk。
- 删除是带更高 `content_version` 的 tombstone；低版本重放不得复活文档。
- 不要用 `delete_query` 做未定义语义的批量删除；P0 的删除键必须来自 `document_id`/
  `content_version` 契约。

### 4.4 merge 策略

`LogMergePolicy` 的默认 `del_docs_ratio_before_merge = 1.0`，即默认**不因删除比例触发 merge**。
这与频繁整文档替换的负载不匹配：

- **SHOULD** 显式设置 merge policy，并评估把 `del_docs_ratio_before_merge` 调到小于 1；
  具体值由替换比例、磁盘和 512 MiB 峰值实测决定。这不是 L1 已定值。
- **MUST** 在资源测试中覆盖 merge 峰值；即使最终 merge 线程数为 1，也要测量 merge 期间的
  cgroup `memory.current`/peak，不能只看空闲 RSS。
- **SHOULD NOT** 关闭 merge 来“省内存”；长期不 merge 会让删除文档和 segment 数持续增长。
  若确实关闭，必须记录理由并证明删除/segment 增长在可接受范围内。

---

## 5. 目录与文件隔离（Tantivy 语义要求：独立目录）

L1 要求引擎拥有自己的数据目录、索引、任务和 generation（`01 §1`、`03 §1`）；具体布局未在
L1 给出。下面是 **Tantivy `meta.json`/目录语义推导 + 实现建议**，不是已批准的 L1 布局。

Tantivy 的 `Index::open_in_dir` 以目录中的 `meta.json` 识别索引；`Index::create_in_dir` 在目录
已有索引时返回 `IndexAlreadyExists`。把 Tantivy 索引和 metadata/task/package/临时文件混在
同一目录，会让“打开哪个索引”“哪些文件可回收”“锁文件属于谁”产生歧义。

### 5.1 推荐布局

```text
<data_dir>/
├── indexes/
│   └── <index_uid>/
│       ├── manifest.json              # active generation、schema/version、校验信息
│       └── generations/
│           ├── <generation_id>/       # 只放 Tantivy 文件：meta.json、*.term、*.idx、*.pos、*.store...
│           ├── .tmp-<generation_id>/  # 新 generation 构建目录，校验后原子 rename
│           └── <old_generation_id>/   # 回滚保留；先关闭 reader，再回收
├── tasks/                             # SQLite/WAL 或等价 task/operation 存储
├── tmp/                               # 上传 spool、package 解压、临时文件
└── logs/
```

### 5.2 实现规则（采用独立目录方案时）

| ID | 要求 |
| :-- | :-- |
| TNT-DIR-001 | 每个 index 的每个 generation 使用独立目录；**MUST NOT** 两个 index/generation 共用同一 Tantivy 目录 |
| TNT-DIR-002 | Tantivy 目录内**只允许** Tantivy 自己生成的文件；metadata、task、package、日志、临时文件、备份清单一律放在目录外 |
| TNT-DIR-003 | 活动 generation 指针保存在目录外的 `manifest.json`/metadata store；不得通过目录名、mtime 或扫描 `meta.json` 猜测活动 generation |
| TNT-DIR-004 | 新建 generation 先在 `.tmp-<id>/` 构建并校验，再原子 rename 到最终目录；不得在活动 generation 目录原地重建或覆盖 |
| TNT-DIR-005 | 本项目只允许对空目录调用 `Index::create_in_dir`；目录已有 `meta.json` 时必须走 `open_in_dir` + 版本/schema 校验，**MUST NOT** 自动删除或“修复”已有索引 |
| TNT-DIR-006 | 打开目录前校验 `meta.json`、schema、profile、tokenizer、normalizer、Unicode 数据版本；不兼容时 fail closed，不得静默降级 |
| TNT-DIR-007 | 目录中出现未知文件、符号链接、嵌套 Tantivy 索引或非本 generation 的 segment 时，拒绝启动/写入，并报告可操作错误；不得自动清理未知文件 |
| TNT-DIR-008 | 索引目录放在本地文件系统；必须支持 mmap 与文件锁。**MUST NOT** 放在 NFS/SMB 等网络文件系统 |
| TNT-DIR-009 | `INDEX_WRITER_LOCK` 由 Tantivy 管理；第二个 writer 必须失败。启动时**MUST NOT** 无条件删除锁文件；只有确认没有存活 writer（进程/锁所有权）或由运维显式处理后才能清理 |
| TNT-DIR-010 | 旧 generation 只有在 reader 关闭、SQLite/task 状态不再引用、回滚窗口结束后才能删除；Windows 上 mmap 文件删除可能失败，GC 必须可重试，不能因此删除活动文件 |
| TNT-DIR-011 | 目录权限只授予服务账号；不得把索引目录放在公开静态目录、Web 根目录或备份工具会随意改写的路径下 |

另外：**MUST NOT** 手动编辑 `meta.json`，也不要把外部生成的 segment 文件复制进索引目录充当索引。
Tantivy 只把 `meta.json` 引用的文件当作 managed 文件；手工拼装的文件不会被正常 GC，后续
segment/generation 回收会出现无法解释的残留。需要迁移/备份时整目录复制，并用 Tantivy API
重新打开校验。

### 5.3 为什么不能把 Tantivy 指向父目录

`Index::open_in_dir("<data_dir>")` 会尝试把 `<data_dir>/meta.json` 当成索引元数据；如果
`<data_dir>` 下同时有 `tasks/`、`tmp/`、`logs/`，Tantivy 可能把残留文件当成自己的 segment，
或者因为缺少/错误 `meta.json` 而打开失败。**索引目录必须是最小、专用、可整体替换的目录。**

---

## 6. 资源与 512 MiB 约束

| ID | 要求 | 依据 |
| :-- | :-- | :-- |
| TNT-RES-001 | 1 vCPU / 512 MiB 是硬门槛；OOM=0、无 swap、`memory.peak ≤448 MiB`（至少 64 MiB 余量），全库 10 并发 P95 ≤300 ms | `blueprints/01 §7`、`06 D2`、`bench/README.md` |
| TNT-RES-002 | 必须计入 mmap 文件页缓存；不能只看进程 RSS。cgroup `memory.current`/peak、anon/file cache、swap、CPU、磁盘、索引体积都要记录 | `blueprints/01 §7`、`06 §7` |
| TNT-RES-003 | writer 内存预算、merge 线程、docstore cache、fast field、reader 数量都要显式有界；不得未经评估沿用 Tantivy 默认的 4 merge 线程 | 本文 §4.1 |
| TNT-RES-004 | 先证明单逻辑索引可行，再评估静态 shard；任意时刻最多一个活跃 writer，不得并发构建多个 shard/generation | `blueprints/03 §2.3`、`01 §7` |
| TNT-RES-005 | 10,000 chunk 候选上限必须先应用 scope 再计数；达到上限必须 `truncated=true`，不得伪装成完整结果 | `blueprints/01 §3.2`、`04 §3` |
| TNT-RES-006 | 1-gram 高频 posting 的枚举成本必须单独测量；不能用“limit=20”证明只扫描了 20 条 | `blueprints/03 §4`、`04 §3` |

已知参考基线（100k chunk：单索引 build 34.8 s、索引 201.3 MB、cgroup peak 512.0 MB、OOM 0；
全库 10 并发 P95 493 ms）**只能作对照，不是本项目准入**；构建峰值已顶到硬上限，必须在本项目重测。
参考项目的 benchmark 不能作为 512 MiB 证据。

---

## 7. 查询与候选召回

- **完整枚举，不做 Top-K**：用 postings/DocSet 逐批枚举候选，按 `(document_id, chunk_no)` 稳定
  输出；不得为了省内存只取前 N 个再过滤。
- **scope 先于上限**：先应用可信 `owner_id`/library/collection 过滤，再计算候选数或触发 10k 上限。
- **不返回正文/score/snippet/内部路径**：P0 候选只返回 `(document_id, content_version, chunk_no)`
  与 term 归属、`truncated`/`exhausted` 状态。
- **不做精确子串验证**：引擎不持久化正文，调用方用权威正文做同版本 `nfc-v1` 精确校验。
- **cursor 绑定 generation**：cursor 必须绑定 index、generation、query hash、scope hash、枚举状态
  和过期时间；generation 改变后旧 cursor 明确失效，不能静默续到新索引。
- **不把 Position 当作返回语义**：`content_bi` 的 position 用于减少假阳性/诊断，不构成 P0 的
  位置或 snippet 承诺。

---

## 8. 版本、兼容与重建

- manifest 建议至少记录（`03 §2.1` 的推荐清单）：`engine_version`、`api_version`、`index_uid`、`profile_id/version`、
  `settings_version`、`normalizer_version`、`lowercase_semantics`、`tokenizer_version`、
  `nfc_data_version`、`case_data_version`、`unicode_data_fingerprint`、`rustc_version`、
  `schema_version`、`index_format_version`、`tantivy_version`、`active_generation`、
  `generation_state`、`record_count`、`chunk_count`、`index_bytes`。
- 任一 profile/schema/tokenizer/normalizer/Unicode/Tantivy 版本变化都必须生成新 generation 并
  重建；不得原地假装旧索引满足新设置。
- 重建在**新 generation/目录**构建，校验 schema/版本/记录数/抽样召回后，先持久化 manifest 并原子切换，
  再打开新 reader；reader 加载成功后才恢复 `ready`。
- P0 不承诺在线双 generation 重建；重建期间搜索返回 `503 index_rebuilding`，写入暂停，旧
  generation 文件保留回滚，但旧 reader 关闭。
- 打开索引时若 `meta.json` 中的 schema/版本与 manifest 不一致，fail closed；不得自动覆盖。

---

## 9. 代码组织与单文件规模

**L1 明确：文件行数只作职责拆分提示，不作为硬性质量门槛（`blueprints/04 §1`）。** 因此
`tantivy-search` 不能把 400/800 或 400–500 作为验收门；父项目的 `scripts/file-size.policy`
只能作为工程参考/提案。若要设硬门，必须先改 L1/ADR。

完整的提案（policy、`build.rs`、`scripts/check-file-size.sh`、例外登记、CI 顺序、迁移步骤）
见 [`CODE-FILE-SIZE.md`](CODE-FILE-SIZE.md)。

### 9.1 模块拆分

Tantivy 集成代码不得写成单个巨型 `tantivy.rs`。按职责拆分，建议：

```text
src/tantivy/
├── mod.rs          # 对外边界与错误映射
├── schema.rs       # 字段、FieldType、IndexRecordOption、版本
├── tokenizer.rs    # tokenizer 注册；复用 src/char_ngram.rs
├── writer.rs       # writer 生命周期、batch、commit、merge
├── reader.rs       # reader/reload/searcher/generation 绑定
├── recall.rs       # term query、scope 过滤、10k 枚举与截断
├── directory.rs    # 目录校验、锁、generation 路径、原子切换
└── rebuild.rs      # build/verify/publish/rollback
```

- HTTP handler 不得直接依赖 Tantivy 类型；通过 `src/tantivy/` 的边界调用。
- 不在模块里塞未使用的抽象或空文件；先有真实切片再拆。
- 拆分按职责（schema/tokenizer/writer/reader/recall/directory/rebuild），不按行数硬切。

---

## 10. 从 Tantivy 参考文档吸收的内容

参考点：`reference-projects/tantivy/`（0.27.0，commit `67889269`）。
以下是**已吸收为项目要求/实现建议**或**明确不采纳**的条目；具体以各条“本项目落点”与
§0.1 的确定性分级为准。

| 参考 | 可吸收 | 本项目落点 | 不采纳/注意 |
| :-- | :-- | :-- | :-- |
| `README.md` FAQ | 数据不可变；编辑 = 删除 + 重新索引；commit 后才可搜索；已有 reader 需要 reload；新 searcher 才看到变更 | `TNT-WRITER-*`、§4.2 | 不采用“自动 reload 足够”的假设 |
| `ARCHITECTURE.md` | segment、deletes、merges、searcher、directory、schema、store、fastfield、termdict、postings、positions、fieldnorm、tokenizer、query、collector 的分层 | §3/§4/§7 | 不照搬 Lucene 式评分/高亮能力 |
| `doc/src/basis.md` | `Directory` 实际以 mmap 为主，缓存交给 OS；索引 = 目录中的 segment 文件 + `meta.json`；segment 文件名为 `<UUID>.*`；手工拼装/编辑 `meta.json` 的文件不是 managed，GC 不会回收 | §5、§6 | 不手动编辑 `meta.json`；不手工拼装 segment；不把索引放网络盘 |
| `doc/src/index_sorting.md` | 预排序可改善压缩与 Top-N/裁剪；仅 fast field 可排序 | 作为未来优化候选 | 0.16 文档明确 Top-N/裁剪尚未实现；P0 不启用 `sort_by_field` |
| `src/tokenizer/mod.rs` | `MAX_TOKEN_LEN = u16::MAX - 5 = 65,530` bytes；tokenizer 负责不产出超长 token | §2.1、§3.2 | 不能静默让下游丢弃 token |
| `src/postings/postings_writer.rs` | 超长 token 会被丢弃并告警，不会让写入失败 | §2.1 | 必须由本项目 tokenizer 断言兜底 |
| `src/indexer/index_writer.rs` | 每线程最小 15 MB；默认 1 worker / 4 merge；`commit` 持久化；`delete_term` 语义；writer 锁；`wait_merging_threads` | §4 | 不直接使用 `writer(memory)` 自动线程 |
| `src/indexer/log_merge_policy.rs` | 默认 `del_docs_ratio_before_merge = 1.0`，默认不因删除触发 merge | §4.4 | 必须显式调整，不能依赖默认 |
| `src/index/index_meta.rs` | `IndexSettings` 的 docstore compression/blocksize/dedicated thread；schema/segments/opstamp 是 `meta.json` 的一部分 | §8 | P0 不存正文，不为了压缩开启额外复杂度 |
| `src/index/index.rs` | `create_in_dir` 对已有索引返回 `IndexAlreadyExists`；`open_in_dir` 依赖 `meta.json`；writer 锁失败语义 | §5 | 不自动删除/修复已有索引 |
| `src/reader/mod.rs` | `ReloadPolicy::Manual` + `reload()` 才能确定性读后写；`searcher()` 保证单查询一致 segment 集合 | §4.2 | 不依赖 `OnCommitWithDelay` 的时序 |
| `src/directory/*` | mmap 目录、GC、锁、文件页缓存；持有 searcher 时文件不能删除；Windows 删除 mmap 文件可能失败 | §5、§6 | 不假设 mmap 零成本；不把索引放网络盘 |

**明确不吸收**：分布式/集群、Kafka、在线多 generation、通用 Query Parser DSL、BM25/score、
fieldnorm、stored 正文、snippet/highlight、facet/aggregation、index sorting（P0）、
`tantivy-cli`/Meilisearch/Quickwit 的整套运行时与参数。

---

## 11. 建议新增的 Tantivy 专项测试 ID

以下 ID 尚未登记到 `blueprints/06`；实现前应先登记，避免“测试存在但契约没有”。

| ID | 断言 | 层 |
| :-- | :-- | :-- |
| TNT-DIR-001 | 两个 index/generation 不能共用同一 Tantivy 目录 | L4 |
| TNT-DIR-002 | Tantivy 目录内出现未知文件/嵌套索引时 fail closed | L4 |
| TNT-DIR-003 | 新 generation 在 tmp 目录构建，校验后原子 rename；失败不改变活动指针 | L4 |
| TNT-DIR-004 | 活动 generation 指针只来自 manifest，不来自目录名/mtime | L4 |
| TNT-WRITER-001 | 第二个 `IndexWriter` 获取锁失败，不创建第二个 writer | L4 |
| TNT-WRITER-002 | 陈旧锁只在确认无存活 writer 后清理；无条件删除会失败测试 | L4 |
| TNT-WRITER-003 | `commit` + 显式 `reload` 后可确定性读到新文档；`ReloadPolicy::Manual` 是候选实现 | L4 |
| TNT-WRITER-004 | 同一 commit 内 `delete(document_id)` + 新 chunks，查询只看到新版本 | L4 |
| TNT-MERGE-001 | 按实测选定的 merge 策略执行后，ghost chunks 不再出现在候选中；具体策略不是 L1 已定值 | L4 |
| TNT-TOKEN-001 | 任何 `CharNgram` 输出 token 都 ≤ `MAX_TOKEN_LEN`；超长输入被拒或安全处理 | L1 |
| TNT-SCHEMA-001 | 字段 `FieldType`/indexed/stored/fast/`IndexRecordOption` 与 S1 PoC 选定配置一致 | L2 |
| TNT-MEM-001 | writer 线程数与内存预算显式配置生效；默认 4 merge 未被无意沿用；最终值有实测记录 | L4/L5 |
| TNT-CODE-001 | **提案，非 L1 门**：若 L1/ADR 批准 400/800（测试 600/1200），则超硬上限 CI/编译失败；当前 `04 §1` 明确行数不是硬性质量门槛 | 提案/CI |

已有测试映射：`TOK-001…006`（tokenizer）、`REC-001…010`（召回）、`DOC-001…012`
（版本/替换/墓碑）、`BATCH/PKG-*`（输入与包安全）、`TASK/GEN/RECON-*`（任务与 generation）、
`RES-008/009`（资源）。新增测试不得替代这些契约测试。

---

## 12. 未决事项

| ID | 未决 | 影响 | 建议 |
| :-- | :-- | :-- | :-- |
| TQ-1 | 各字段的 `FieldType`、indexed/stored/fast 组合 | 索引体积、查询、候选取回 | S1 PoC 逐项验证并回写 `03 §2.2` |
| TQ-2 | writer `memory_budget_per_thread`、merge 策略与删除比例阈值 | 512 MiB 峰值、merge 行为 | 在 cgroup 实测后固化，不先用默认值 |
| TQ-3 | 单文档最大 chunk 数、batch 字节/文档/chunk 上限 | 写入内存与临时磁盘 | S0 用目标数据测量后回写 `01 §2.1` |
| TQ-4 | 内容包单文件解压后大小、解压总量、压缩比、文件数、路径深度 | package parser 安全 | 实现 parser 前固化；当前只有来源项目的 ZIP ≤64 MiB 口径，本项目仍需 S0 确认 |
| TQ-5 | 是否修改 L1/ADR，把父项目 400/800（测试 600/1200）引入 `tantivy-search` | 代码组织、CI 门禁 | 当前 `04 §1` 明确“文件行数只作职责拆分提示，不作为硬性质量门槛”；不先改 L1/ADR 就不能把它当验收门。可选方案见 `CODE-FILE-SIZE.md` |
| TQ-6 | 是否使用 `IndexSettings.sort_by_field` | 压缩/查询优化 | P0 不启用；有实测收益再评估 |
| TQ-7 | 旧 generation 回收时机与 Windows mmap 删除失败处理 | 磁盘、回滚窗口 | 先关 reader，再按 manifest 回收；GC 可重试 |
| TQ-8 | `ReloadPolicy::Manual` 下 reader reload 失败的重试/降级 | 任务可见性 | reload 失败不得标记 succeeded；按 task 恢复策略重试 |

---

## 13. 对 tantivy-search 的只读审查意见

以下意见只写在本文，不修改本目录之外的 `tantivy-search/` 现有文件。未发现确定性的语义
错误；以下是需要确认的风险/改进点。

| ID | 位置 | 观察 | 建议/影响 |
| :-- | :-- | :-- | :-- |
| REV-01 | `tantivy-search/Cargo.toml` | `tantivy = "0.27.0"` 是 caret 范围，允许 0.27.x；L1 要求 `0.27.x`，语义参考固定 0.27.0/`67889269` | 明确“0.27.x + `Cargo.lock`”是运行锁定策略；若确需精确 0.27.0，改为 `=0.27.0` |
| REV-02 | `tantivy-search/src/char_ngram.rs` | `grams()` 为每个 gram 分配一个 `String`；100k chunks 的索引路径会产生大量小分配 | 不是正确性问题；建议索引路径改用借用切片/迭代器或复用 buffer，并在 S1-A 基准中记录分配开销 |
| REV-03 | `tantivy-search/src/normalizer.rs` | `normalize()` 生成多个中间 `String`（NFC、片假名、全半角、空白、小写、再 NFC） | 单 chunk 有界（≤8192 bytes），但高频写入/查询应测 CPU 与分配；先测量再优化，避免提前复杂化 |
| REV-04 | `tantivy-search/blueprints/06` | 本文 §11 的 `TNT-*` 测试 ID 尚未登记 | 实现前登记到 `blueprints/06` 测试登记表，避免“测试存在但契约没有” |
| REV-05 | `tantivy-search/Cargo.toml` | `serde`、`serde_json`、`sha2` 目前只在 `dev-dependencies` | 若 manifest/fixture 的运行时代码也要用，需移到 `dependencies` 并评估二进制体积；如果只用于测试则保持现状 |
| REV-06 | `tantivy-search/blueprints/04 §1` | 明确“文件行数只作职责拆分提示，不作为硬性质量门槛”，与父项目的 400/800 工程标准不是同一套契约 | 不能把父项目硬门直接带入 `tantivy-search`；若要设门，先改 L1/ADR，并由维护者决定数值 |

---

## 14. 修订记录

| 日期 | 变更 |
| :-- | :-- |
| 2026-12-02 | 初版：汇总 Tantivy 版本、schema/tokenizer、writer/reader、单文件/单输入上限、目录隔离、512 MiB 资源要求、参考文档吸收清单与专项测试建议。 |
| 2026-12-02 | 移入 `tantivy-search/tantivy-requirements/`（新建目录）；补“只读审查意见”，明确不修改 `tantivy-search/` 现有内容。 |
| 2026-12-02 | 按本项目现行基准纠正单文件代码规模：源码 400 告警/800 失败，测试 600/1200；新增 `CODE-FILE-SIZE.md` 落地指南，移除 400–500 的错误表述。 |
| 2026-12-02 | 重新审计 L1 设计文档：新增 §0.1 确定性分级；明确单文件行数不是 `tantivy-search` 的硬性门槛（`04 §1`），父项目 400/800 仅作提案；Tantivy 运行版本改为 0.27.x，语义参考固定 0.27.0。 |
