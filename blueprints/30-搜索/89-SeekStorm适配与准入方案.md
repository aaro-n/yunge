# 89 — SeekStorm 适配与准入方案（第三方首选候选；P1/P2 研究）

> **状态**：📝 适配方案 + 准入检查（2026-12-30）；**`external` 已按 `55` D-63 暂缓启用，本阶段不启动 PoC；不是实现任务，不进入春节 P0，不改变 P1/P2 范围**。
> **决策**：`55` D-62 将 **SeekStorm** 定为第三方搜索首选候选（PG `native` 仍是默认，PGroonga 可选；SeekStorm 只在 PoC 准入后作为 `external` 可选增强启用）。2026-12-30 维护者决定：`external` 暂缓（`55` D-63），`tokens.jsonl` 不进入正式内容包（`55` D-64）。`55` D-37 的默认口径不变。
> **权威关系**：`55`（ADR/SSOT）> `60`（引擎无关搜索契约）> `72`（内容包协议）> `73`（一致性/迁移）> `89`（SeekStorm 适配，仅实现层）> `71`/`30-搜索/历史/`（历史记录）。
> **搜索方案排除记录**：AI 分词/各分词库（charabia、vaporetto、lindera、rime-ice 等）/各引擎（Meilisearch、Typesense、OpenSearch/ES、Sonic、ZincSearch、XERJ 等）的候选与排除原因、Q1–Q49 关键修正，见 `95-参考与研究/90-决策演进索引.md` §5（非 ADR）。
> **编号说明**：`30-搜索/历史/74-搜索后端镜像实测与512MB专项验证.md` 已占用 74（历史实测记录）；本文件使用下一个可用编号 **89**，不复用 74，也不改历史文件。

## 0. 固定版本与本地参考

| 项 | 值 |
| :-- | :-- |
| 上游 | `https://github.com/SeekStorm/SeekStorm` |
| 固定版本 | tag **`v5.4.0`**；commit `96981a3ba8512114ce90c4e9ee7ff79a5bb6b5ae`（2026-12-14） |
| 许可证 | **Apache-2.0**（`seekstorm/Cargo.toml`） |
| 本地参考副本 | `reference/seacher/SeekStorm`（已被 `.gitignore` 忽略，不提交；已切换到 `v5.4.0` detached HEAD） |
| 版本边界 | 查询时上游已有 `v5.5.0`；本文只对 `v5.4.0` 源码做事实核对。PoC 必须固定具体 tag/commit 并重跑准入，不得自动跟随最新 |
| 版本/特性事实 | `seekstorm/Cargo.toml`：`version = "5.4.0"`、`edition = "2024"`、默认 features `["zh","pdf","vb"]`（`zh` 中文分词、`pdf` PDF 提取、`vb`）；`pdf` 对云阁无用（PDF 提取在 CLI），可评估关闭，但必须实测 `zh` 与依赖影响 |

## 1. 定位与结论

1. **SeekStorm 是第三方搜索的首选候选，不是默认后端，也不是已通过生产准入的实现**。
2. **PG 仍是唯一 ACL / `active_content_version` / metadata 权威**；SeekStorm 只做候选召回，返回的候选必须逐条经 PG 复核当前权限、活动版本与正文。
3. **不改变 CLI 统一分析方向**：CLI 产出内容包与统一分析结果；`document_id`/`content_version`/`chunk_no` 是跨消费者稳定身份，SeekStorm 内部 `docid` 只作适配层映射，**不得成为云阁永久身份**。
4. **不因 SeekStorm 支持向量检索/混合检索而提前引入向量模型、embedding 或 hybrid search**；本期范围只讨论词法候选召回。
5. **Tantivy/Groonga 降为历史/备选**：`60` 的 Tantivy 专属规格移入适配层/历史参考，不再作为通用契约的实现前提。

### 1.1 候选理由（需在真实数据上验证）

- Rust 原生、Apache-2.0，提供 **library + standalone Server + REST API**；与云阁 Rust 技术栈一致，许可证治理比 LGPL 组合简单。
- 索引使用磁盘/Mmap 访问（`AccessType` 默认 `Mmap`，可选 `Ram`），对 1 vCPU / 512 MB 独立搜索节点有潜在适配性——但**只是架构目标，不是 512 MB 实测结论**。
- 词法能力完整（BM25F、AND/OR/短语、拼写纠错、自动补全、高亮、同义词、facet/排序等）可减少自造检索机制；项目仍需 PoC 验证实际召回与兼容性。
- 语言能力不能夸大：`TokenizerType` 为**索引级固定枚举**，中文有 `UnicodeAlphanumericZH`（需 `zh` feature）；日文/韩文没有同等专用 tokenizer。支持多语言 stemmer 不等于支持多语言专业分词。

## 2. v5.4.0 源码核对事实（阻断点依据）

> 行号基于本地 `reference/seacher/SeekStorm` 的 v5.4.0；PoC 升级后必须重新核对。

| 事实 | 源码证据 | 对云阁的影响 |
| :-- | :-- | :-- |
| 结果类型只有 `Count` / `Topk` / `TopkCount` | `seekstorm/src/search.rs:538-554` | 没有公开的“按查询条件完整枚举 + 内部游标”结果类型；`TopkCount` 只返回 Top-k + 总数。不能直接满足 `60` S-6/RecallCursor 的完整枚举要求 |
| `SearchRequest` 支持 `offset`、`length`、`result_type`、`field_filter`、`query_facets`、`facet_filter`、`result_sort`、`query_type_default`、`include_uncommitted`、`return_documents` | `seekstorm/src/search.rs:161-330` | 具备范围/facet 过滤、排序、分页参数，但 `offset/length` 是 Top-k 语义的窗口；需验证 `length` 上限、深偏移与能否枚举任意全量命中 |
| `SearchResult` 返回 `results`/`documents`/`count`/`count_total`/`facets`/`suggestions` | `seekstorm/src/search.rs:556-608` | `count_total` 在 `TopkCount`/`Count` 才准确；没有 `truncated`/`next_cursor` 字段；Top-k 不能冒充完整命中 |
| `enable_empty_query` 仅表示空查询时遍历全部已索引文档 | `seekstorm/src/search.rs:175-178` | 这是**全索引浏览**，不是“给定查询条件枚举全部命中”；不能用它替代 `RecallCursor` |
| `TokenizerType` 固定枚举：`AsciiAlphabetic`、`UnicodeAlphanumeric`、`UnicodeAlphanumericFolded`、`Whitespace`、`WhitespaceLowercase`、`UnicodeAlphanumericZH` | `seekstorm/src/index.rs:415-438` | 没有公开的“直接导入外部 token 序列 + position + byte offset”的接口；CLI ICU4X token 不能假设可直接原样建倒排 |
| `Whitespace` 按空白切分并生成词项；位置/词频由引擎从文本序列建立 | `seekstorm/src/tokenizer.rs:246-264` | 路径 A（预分词文本 + Whitespace）可做 PoC，但 **token position、原文 byte offset、重复词、标点与查询端一致性** 需逐项实测 |
| `Document = IndexMap<String, Value>`；`index_document` 接收 JSON 文档 | `seekstorm/src/index.rs:312, 5551-5573` | 只接受字段值，不接受外部 token/position 结构；需要适配层把内容包映射成字段 |
| `FieldType` 含 `Text`/`Json`/`String*`/`U64` 等；`SchemaField` 可设 `store`/`index_lexical`/`facet`/`boost` | `seekstorm/src/index.rs:827-895, 918-974` | 稳定身份字段可用 `U64` + `facet`（如 `document_id`、`content_version`、`chunk_no`、`user_id`）；`store=false` 可减少正文存储，需验证 |
| `IndexConfig` 的 `tokenizer` 是**索引级**字段；`access_type` 默认 `Mmap`，可选 `Ram`；`stemmer` 默认 `None` | `seekstorm/src/index.rs:356-370, 1350-1410` | 一个索引只能选一个 tokenizer；不同语言/分词流需要多索引或统一预处理；不能等同一索引内自由切换 tokenizer |
| `NgramSet` 是**词项级** n-gram（frequent/rare term 组合），不是字符级连续子串索引 | `seekstorm/src/index.rs:2022-2059`、`NGRAM_SEARCH.md` | 不能把 SeekStorm n-gram 当作 `60` 的字符子串语义；若 `external` 必须保持子串语义，需用预切分/Whitespace 路径 PoC，否则必须另立语义决策 |
| 文档 ID 为内部 `docid`，`delete_document`/`update_document` 依赖内部 ID；更新 = delete + index；删除不回收空间（直到 compaction） | `seekstorm/src/index.rs:5402-5542` | 适配层必须维护 `(document_id, content_version, chunk_no) ↔ internal docid` 的映射/删除策略；不得把 docid 写入内容包或对外响应 |
| 自动 commit：每 shard 64K 新文档或关闭索引时；手动 commit 昂贵；未 commit 文档需 `include_uncommitted=true` 才能查 | `seekstorm/src/commit.rs:50-66`、`search.rs:189-191` | 增量导入/微批提交、可见性与崩溃恢复必须 PoC；不能假设每次写入立即可持久 |
| `FacetFilter` 支持范围过滤（U8/U16/U32/U64/I*/F*/String 等） | `seekstorm/src/search.rs:1122+` | 可用于 `document_id`/`content_version`/`user_id` 等字段的范围/值过滤；**仍需验证过滤发生在 Top-k 之前**（`SearchRequest` 注释称 facet filters active during search） |

## 3. 适配设计（提案，PoC 前不冻结）

### 3.1 运行形态

| 形态 | 建议 | 说明/风险 |
| :-- | :-- | :-- |
| **独立 SeekStorm Server（首选 PoC）** | 独立进程 + 独立搜索节点 1 vCPU/512 MB，经 HTTPS/mTLS 或内网隔离访问 | 进程隔离，避免搜索内存/崩溃影响 `yunge-server`；需确认 Server 的鉴权、TLS、端口隔离、管理接口保护；不新增 Redis/Kafka/数据库 |
| Rust library 嵌入独立搜索进程 | 备选 | 少一层 HTTP，但需自维护进程生命周期/API 外壳；**不得直接嵌入 `yunge-server`**（D-23 禁止 App 节点运行搜索引擎） |

### 3.2 字段与稳定身份（提案）

- 每 chunk 一个 SeekStorm 文档；最少字段：
  - `document_id: U64`、`content_version: U64`、`chunk_no: U64`、`user_id: U64`（facet=true，用于过滤/范围）；
  - `library_id`/`collection_ids` 如 `73` 分片/范围需要，按 PG 权威解析后写入（客户端不得直接指定）；
  - 文本字段：PoC 路径 A 使用预分词编码后的 `content_tokens`（`Text`，`tokenizer=Whitespace`）；路径 B 使用 `content_norm`（原生 tokenizer）；不存 `content_nfc` 全文（snippet 由 PG 投影生成）。
- 禁止：内容包写入 SeekStorm 内部 docid/segment/字段结构；云阁响应暴露 SeekStorm docid；用引擎 score 替代业务排序契约。
- 删除/更新：优先尝试按稳定字段查询删除（PoC 验证 `delete_documents_by_query` 是否可先按 `document_id` + `content_version` 过滤且不受 Top-k 截断影响）；若不行，需要适配层持久化映射（新表/状态文件须另立设计，不在本任务擅自加）。旧版本 tombstone 与回滚按 `73`。

### 3.3 Tokenizer / 统一分析中间格式（核心 PoC）

**路径 A（优先）：CLI 统一 token 流 → Whitespace 字段**

- CLI 输出统一分析结果；按 `55` D-64 / `72` §5.1，`tokens.jsonl` **不进入正式内容包**。若未来恢复 PoC，适配器按内容包固定的 `analyzer_id`/`analyzer_version`/`analyzer_data_version` 从 `content_nfc`/`content_norm` 现场重算 token 序列（包内不携带 token 流、位置或 offset 表）。
- 适配器将 token 序列以稳定分隔符编码成文本，SeekStorm 索引使用 `Whitespace` tokenizer；查询端用同一分析器生成 token 序列并按同规则编码为查询字符串。
- 必须实测：空 token/连续分隔符、标点、重复 token、position 是否保留、原始 byte offset 能否反查、AND/OR/短语语义、查询长度限制、中文词/字符、混合语言。
- **风险**：SeekStorm 没有外部 token position/offset 输入；即使 Whitespace 按空白切，位置由引擎编，**原文 offset 仍需从内容包/PG 独立映射**，不能假设引擎可还原高亮字节偏移。若 A 无法保持语义，必须调整适配或重新决策，不得牺牲统一中间格式。

**路径 B（对照）：SeekStorm 原生 tokenizer**

- 索引 `content_norm`，由 SeekStorm tokenizer 切词；查询端同一 tokenizer/规则。
- 优点：实现少；风险：与 CLI/ICU4X 及 PG/SQLite 的分词口径可能漂移，且 `TokenizerType` 为索引级固定枚举（中文依赖 `zh` feature，日/韩无专用 tokenizer）。仅作为对照与备选，不能默认替代统一分析契约。
- 中英文/多语言召回、OOV、标点/全半角/大小写必须与 `60` §5 归一化 golden vectors 对拍；`normalizer` 仍是 CLI/云阁职责，SeekStorm 不得再做隐式 folded/lowercase（索引中应关闭 `UnicodeAlphanumericFolded` 等额外折叠，按 PoC 结果确认）。
- **边界（`60` §5.1，2027-01-02）**：统一分词中间件采用共同能力交集原则，不满足公共接口的服务直接排除；路径 B（引擎原生 tokenizer）仅作对拍对照，不作为满足公共接口的兼容路径（不改变 `55` D-62/D-63）。

### 3.4 查询与候选枚举（核心阻断）

- SeekStorm 支持查询操作符 `+`（AND）、`|`（OR）、`""`（phrase）、`-`（NOT）、`query_type_default=Intersection`，以及 `field_filter`/`facet_filter`/`result_sort`。
- 云阁 `60` 要求：外部后端**逐批枚举匹配候选**（不是 Top-K），由 PG 复核后再排序/分页；`MAX_ENUMERATED = 10_000`，到限必须 `truncated=true` 且不得伪装完整。
- `v5.4.0` 公开 API 只有 `Count/Topk/TopkCount` + `offset/length`；**没有 `next_cursor`/完整命中迭代器**，`count_total` 不是候选列表。PoC 必须验证：
  1. 将 `length` 提高能否枚举全部命中；是否存在内部上限/内存风险；
  2. `offset` 深分页在 `TopkCount` 下的行为与稳定性；
  3. 是否能用多轮分段查询（例如按 `document_id` / `chunk_no` 范围切分）覆盖完整命中，且不漏不重；
  4. `facet_filter`/`field_filter` 是否真在 Top-k 前生效（避免先 Top-K 再过滤造成漏召回）；
  5. 是否存在无任何公开方式获取全部命中的情况。
- **结论规则**：
  - 若 SeekStorm 无法完整枚举，则 `60` 的外部候选枚举契约不能直接套用；必须由维护者另立 ADR 决定（例如调整 external 语义/范围）或暂缓 external；**禁止把 Top-K 当作完整结果、禁止仅凭 `count_total` 伪造完整枚举**。维护者 2026-12-30 已按 `55` D-63 决定暂缓 `external`、不另立有界候选合同。
  - 若可用“查询 + 范围切分”实现完整覆盖，必须在适配器与 PoC 中证明不漏不重、与 PG 复核一致；当前 PoC 暂缓，本条仅作未来恢复时规则。

### 3.5 索引生命周期、恢复与安全

- 构建/重建：只从 S3 不可变内容包（授权 package API）导入；不读 PG 正文；按 generation 构建、校验、原子切换/回滚按 `73`。
- 增量：消费 PG package-reference outbox；按 `(document_id, content_version, package_sha256)` 幂等；旧版本拒绝；删除 tombstone 保留窗口按 `73`。
- 提交：基于源码自动 commit（64K docs/shard）与手动 commit 的代价，PoC 确定微批策略；验证崩溃/重启/未 commit 文档行为（`include_uncommitted`、`close_index` flush）。
- 恢复：进程重启后打开持久化索引；索引损坏/丢失 → 从内容包全量重建；保留旧 generation 回滚；验证磁盘占用、`delete` 后空间未回收/compaction 行为。
- 安全：独立节点端口只对 App 开放；HTTPS + 证书校验/mTLS（若 Server 不支持 mTLS，前置代理并验证）；管理/写接口鉴权；不暴露索引路径/内部 docid；候选返回前 PG 当前 ACL+active version 复核；`inbox/`/无权限数据不进入索引。
- 资源：1 vCPU/512 MB 下空载/构建峰值/查询峰值/10 并发/冷启动/重启/重建/磁盘占用；必须记录 P50/P95/P99，不以官方 benchmark 代替。

### 3.6 成熟项目做法对照（2026-12-30 本地源码核对）

> **目的**：为 §3.3/§3.4/§4 的待验证项提供业界基线，不替代 SeekStorm PoC，也不改变 `60` 契约。
> **证据边界**：来自 `reference/seacher/*` 本地源码快照；除 SeekStorm v5.4.0 外均未固定 commit（`UNPINNED`），只作做法对照，不写成版本承诺。

| 项目（本地快照） | 分析器归属 / 索引与查询一致性 | 外部预分词输入 | 候选/分页上限 | 内存/资源限制 | CJK/多语言 |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Tantivy 0.27.0 | 可插拔 `Tokenizer`；`TokenizerManager` 绑定索引；schema 字段选 tokenizer，查询复用同一配置 | **支持**：`Token` 含 `offset_from/to`、`position`、`position_length`；`Document::add_pre_tokenized_text(PreTokenizedString)` | `TopDocs::with_limit` 为标准路径；`DocSetCollector` 可收集全部命中（源码注明主要用于测试）；另有 `Count` | writer 按线程设 `memory_budget_per_thread`（`writer_with_num_threads`） | `SimpleTokenizer` 仅按非字母数字切分，无 CJK 词典分词；需 `NgramTokenizer` 或自定义 tokenizer |
| Meilisearch 1.57.0 | 索引与查询都构造 charabia `TokenizerBuilder`，并读取同一份索引设置（停用词/分隔符/词典） | 无（只接受文本 + 索引设置） | `maxTotalHits` 默认 **1000**；offset/limit 被 clamp；`estimatedTotalHits` 受上限影响；filter 先求 bitmap 再检索 | `MEILI_MAX_INDEXING_MEMORY`，默认物理内存 2/3；可设索引线程数 | 由 charabia 做语言处理（本仓库未展开 charabia 实现） |
| Typesense（nightly 快照） | 引擎侧 `Tokenizer`（ICU BreakIterator + locale/stemmer/符号配置），索引与查询一致 | 仅查询侧 `pre_segmented_query`：按空格切分查询、跳过 tokenizer；**不支持索引侧外部 token/offset** | `max_per_page` 默认 **250**（超出报错）；`limit_hits` 默认 **1,000,000**；`exhaustive_search` 只把组合候选上限提高到 **10,000**；`search_cutoff_ms` 默认 30s | 无统一内存预算参数（以进程/部署为准） | locale 特化（zh 繁简转换、ja normalizer 等），无外部 token 接口 |
| Groonga（快照） | 表 schema 固定 `default_tokenizer`/`default_normalizer`，查询使用同一套 | 无；`tokenize` 命令仅用于调试/核对分词 | `limit` 默认 10、`offset`；`--limit 0` 取总数；结果含 `n_hits` | `thread_limit`、`cache_limit`（查询缓存条目上限） | `TokenBigram` 推荐通用，`TokenNgram` 可调 n，`TokenMecab` 需外部词典；`NormalizerNFKC*` 版本化 |
| Manticore（快照） | 表级 `charset_table`/`morphology`/`ngram_*`；`CALL KEYWORDS` 可核对分词 | 无外部 token 导入 | `max_matches` 默认 **1000**，超出默认报错；`scroll` token 可分页超过 `max_matches`；提高上限增加内存/耗时 | `rt_mem_limit` 默认 **128M**（严格上限）；`max_matches` 影响查询内存 | 中文有 `icu_chinese`/`jieba_chinese`（仅中文）；其他连续文字用 `ngram_len=1`/`ngram_chars=cont|cjk,thai` |
| Bleve（快照） | 字段 analyzer 由 index mapping 定义，查询按字段取同一 analyzer | 无（自定义 analyzer 只在引擎内实现） | 默认 `Size=10, From=0`；支持 `SearchAfter`/`SearchBefore` 深分页 | 无统一内存预算 | 内置 `cjk` analyzer = unicode tokenizer + width/lower + CJK bigram filter（含 offset/position） |

**证据位置（本地路径）**：

- Tantivy：`reference/seacher/tantivy/tokenizer-api/src/lib.rs:15-28`；`src/tokenizer/tokenized_string.rs:11-19`；`src/schema/document/default_document.rs:85`；`src/collector/docset_collector.rs:7-10`；`src/collector/top_score_collector.rs:18-25`；`src/indexer/index_writer.rs:32-33,506`；`src/tokenizer/simple_tokenizer.rs`。
- Meilisearch：`reference/seacher/meilisearch/crates/meilisearch-types/src/settings.rs:32`；`crates/meilisearch/src/search/mod.rs:1783-1791,1816-1817,2017`；`crates/meilisearch/src/option.rs:814,1093-1105`；`crates/milli/src/update/settings.rs:741`；`crates/milli/src/search/new/mod.rs:724-743,925`；`crates/milli/src/update/index_documents/extract/extract_docid_word_positions.rs:186-198`。
- Typesense：`reference/seacher/typesense/include/tsconfig.h:155`；`include/collection.h:68,159-162`；`include/index.h:739`；`src/collection.cpp:3173-3176,5479-5506,10074`；`src/tokenizer.cpp`。
- Groonga：`reference/seacher/groonga/doc/source/reference/commands/table_create.rst:28,114,309`；`commands/tokenize.rst`；`commands/select.rst:285-292`；`tokenizers/token_bigram.rst`、`tokenizers/token_ngram.rst`；`lib/tokenizers.c:3127-3190`；`commands/thread_limit.rst`、`commands/cache_limit.rst`。
- Manticore：`reference/seacher/manticoresearch/manual/english/Searching/Pagination.md:46-55,82+`；`Creating_a_table/NLP_and_tokenization/Languages_with_continuous_scripts.md:1-15,109,211-225`；`Supported_languages.md:26`；`Searching/Autocomplete.md:293-303`；`Local_tables/Plain_and_real-time_table_settings.md:61,614-630`。
- Bleve：`reference/seacher/bleve/search.go:441-476`；`mapping/index.go:422-467`；`search/query/query.go:562-566`；`analysis/lang/cjk/analyzer_cjk.go:25-54`；`analysis/lang/cjk/cjk_bigram.go:50+`。
- SeekStorm 特性：`reference/seacher/SeekStorm/seekstorm/Cargo.toml:16-23`、`README.md:800-816`。

#### 3.6.1 对五项待验证/待决策的对照结论（不替代 PoC）

1. **路径 A（预分词文本 + Whitespace）vs 路径 B（原生 tokenizer）**
   - 成熟项目的共同点：索引和查询必须使用**同一套分析器配置**，配置保存在索引/表/字段定义并随分析器版本重建（Meilisearch index settings、Groonga table schema、Manticore table settings、Bleve mapping、Tantivy schema/tokenizer）；查询侧不会在未配置的情况下使用另一套切词规则。
   - 外部预分词输入并不普遍：只有 Tantivy 提供 `PreTokenizedString`（带 byte offset/position 的引擎内 API）；Typesense 的 `pre_segmented_query` 只是**查询侧**按空格预分词，仍要求文档按引擎 tokenizer 建索引。没有看到“把 token 流作为跨引擎规范内容包”的成熟做法。
   - 含义：路径 B 造成多后端口径漂移的根因不只是 SeekStorm，而是任何外部引擎都有自己的一套 tokenizer；路径 A 也不是成熟范式，仍需在适配层解决编码/转义（SeekStorm 查询语法的 `+ | - "`、空白、重复/空 token）、phrase 位置和 offset 映射。Typesense 的查询预分词只能证明“查询侧按空格传 token”可行，不能证明索引侧 + 精确 offset 可行。
   - 仍需（`55` D-63 暂缓后仅作为未来恢复项）：未来恢复 `external` 时先按 §4.1 跑路径 A，并记录失败点；A 失败时不得静默改用 B 或 Top-K，应保持 `60` 语义并把“是否允许跨后端不同分析口径/是否改用支持自定义 tokenizer 的引擎”提交维护者决定。

2. **完整候选枚举 vs Top-K**
   - 成熟项目普遍提供**有界结果窗口**并显式暴露上限/总数/游标：Meilisearch `maxTotalHits=1000`（offset/limit 被 clamp，总数取 `min(candidates, maxTotalHits)`）；Manticore `max_matches=1000`（超出报错；`scroll` token 可超过 `max_matches`）；Typesense `per_page` 上限 250、`limit_hits` 默认 1,000,000、组合候选上限 10,000；Bleve 默认 `Size=10` 并有 `SearchAfter`；Groonga `limit/offset` 且有 `--limit 0` 取总数；Tantivy `TopDocs` 为生产路径、`DocSetCollector` 注明主要用于测试；SeekStorm 仅 `Count/Topk/TopkCount`。
   - 没有看到“任意查询完整枚举全部命中”的通用公开 API；深分页/遍历通常由引擎提供额外能力（Manticore `scroll`、Bleve `SearchAfter`、Tantivy 收集器）。这说明 `60` S-6 的“逐批完整枚举”要求比常见引擎契约更严格，不能因业界普遍 Top-K 就悄然改 `60`。
   - **已决定（`55` D-63）**：维持 `60` S-6/S-12 的完整枚举与 PG 复核契约不变；不采用有界 Top-K，不另立有界候选合同；`external` 暂缓启用，本阶段不启动/推进 SeekStorm PoC 或实现；上列 (b)/(c) 不作为当前决策路径（未来如重新评估须由维护者另立 ADR）。
   - 仍需（未来恢复 PoC 时）：按 §4.2 验证 `length` 上限、深 `offset`、`facet_filter`/`field_filter` 是否在 Top-K 前生效、分段覆盖是否漏/重；禁止用 `count_total` 冒充完整枚举。

3. **`tokens.jsonl` 是否进入正式内容包**
   - 成熟项目都把 token 视为**从文本 + 分析器配置派生**的索引数据，不把 token 流作为跨引擎规范内容：设置保存在索引/表 schema，索引时生成倒排；分析器/词典变化要求重建（Tantivy schema/tokenizer、Meilisearch settings、Groonga schema、Manticore settings）。Groonga `tokenize` 是调试命令；Tantivy `PreTokenizedString` 是引擎内 API；Typesense `pre_segmented_query` 是查询侧参数。
   - 含义：`72` §5.1 原先将 `tokens.jsonl` 列为评估项；成熟做法不把 token 流作为规范内容包。优先在 `publication.json` 固定 `analyzer_id`/`analyzer_version`/`analyzer_data_version`（Unicode/ICU4X 数据版本）与 `normalizer_version`，各消费者用同版本从 `content_nfc`/`content_norm` 与 `chunks.jsonl` 重算 token。
   - **已决定（`55` D-64）**：`tokens.jsonl` **不进入正式内容包**，不作为 PG/SQLite/外部搜索引擎的规范输入；不再讨论“是否写入正式包”。如未来需要缓存，只能是包外派生数据另行立项。未来恢复 PoC 时路径 A 也不得依赖包内 token 文件，偏移/位置规则只作为适配层内部实现；不得把引擎内部 docid/segment/字段写入包。

4. **SeekStorm 在 1 vCPU / 512 MB 的 RSS、构建峰值、恢复、TLS/鉴权与双 generation**
   - 成熟引擎普遍显式暴露资源预算/上限：Meilisearch `MEILI_MAX_INDEXING_MEMORY`（默认 RAM 2/3）；Tantivy writer 每线程 memory budget；Manticore `rt_mem_limit`（默认 128M，严格要求不超）与 `max_matches`；Groonga `thread_limit`/`cache_limit`。SeekStorm v5.4.0 `IndexConfig` 未发现内存预算字段，仅有 `access_type`（Mmap/Ram）、压缩、ngram、拼写/补全、`segment_number_bits` 等；`Mmap` 不等于 512 MB 下稳定。
   - 含义：成熟项目的做法是“预算可配 + 超限有界/明确失败 + 冷启动/构建/合并/重建均可测”。SeekStorm 缺预算参数，PoC 必须用 cgroup/容器 512 MB 硬限测空载、首次构建、增量、重建、删除/compaction、并发查询、重启和 double generation 的峰值与失败行为；不能只报官方 benchmark 或稳态 RSS。
   - 仍需（未来恢复 PoC 时）：按 §4.3 实测；是否允许独立搜索节点资源、`AccessType` 选择、关闭 `pdf/vb/zh` 后的体积/内存变化均待 PoC。当前 `external` 暂缓（D-63），不请求资源、不启动实测。

5. **`zh`/`pdf`/`vb` features 与 `zh` 之外语言的分词覆盖**
   - SeekStorm feature 事实（`Cargo.toml:16-23`、`README.md:800-816`）：`zh` 仅启用 `TokenizerType::UnicodeAlphanumericZH`（中文分词）；`pdf` 启用 pdfium PDF 提取（云阁 PDF 提取在 CLI，通常不需要）；`vb` 只让 `Result` 增加 `field_id`、`chunk_id`、`vector_score`、`source` 等 verbose/vector/hybrid 字段（纯词法检索不需要，除非客户端确有需要）。`pdf`、`vb` 可评估关闭；`zh` 仅在使用 `UnicodeAlphanumericZH` 时需要，关闭后必须重测构建/依赖/行为。
   - 语言覆盖：成熟项目也不是每种语言都有专用分词器——Manticore 仅中文有 ICU/Jieba，其他连续文字用 ngram；Bleve `cjk` 使用 bigram；Groonga 推荐语言无关的 `TokenBigram`；Tantivy `SimpleTokenizer` 没有 CJK 词典分词。云阁 CLI 统一分析器 + 路径 A 可用同一套 ICU4X token（对无词典语言可用 bigram/字符方案）覆盖多语言，不必依赖 SeekStorm 的单一语言 tokenizer。路径 B 则只有中文受益于 `zh`，日/韩等无专用 tokenizer，必然与 PG/SQLite 口径漂移；不得把 stemmer 数量宣传为分词覆盖。
   - 仍需（未来恢复 PoC 时）：保持 `60` 的 T1 语言门禁，PoC 覆盖 `zh-Hans/zh-Hant/ja/ko/th/lo/km/my` 与拉丁、OOV/术语；是否关闭 `zh` 或改为按语言多索引/多口径由维护者决定。当前 `external` 暂缓（D-63），不据此调整语言门禁。

**现状（2026-12-30 维护者决定）**：`external` 按 `55` D-63 暂缓启用，本阶段不启动路径 A/B、512 MB 或 feature 关闭测试；`tokens.jsonl` 按 `55` D-64 不进入正式内容包，内容包只固定分析器/数据版本。上述建议仅保留为未来恢复 `external` 时的测试/准入建议，不改变 P0/P1/P2，也不把任何能力写成已通过。

## 4. PoC 验收清单（必须全部有结果后才能从候选升级）

> **当前状态：PoC 暂缓（`55` D-63）。** 以下清单保留作为未来恢复 `external` 准入时的检查清单，当前不执行，也不据此宣称任何能力已通过。

### 4.1 Tokenizer 与中间格式
- [ ] 路径 A：CLI token 流 → Whitespace 文本编码 → SeekStorm 导入；查询端同编码；标点、空 token、重复词、连续空白、混合中英、大小写/全半角、position 与 offset 映射逐项通过。
- [ ] 路径 B：原生 tokenizer 对照；记录与路径 A/PG/SQLite 的召回差异；确认不违反 `60` §5 归一化与 `60` §1 语义。
- [ ] 路径 A 编码/转义：查询语法字符 `+ | - "`、空白、空 token、重复 token、短语位置与跨 token 查询；查询字符串只由适配器重写，不把用户原文直接交给 SeekStorm（对照 Typesense `pre_segmented_query` 仅查询侧空格预分词）。
- [ ] `zh` feature、`pdf` feature、`vb` feature 关闭对功能/依赖/体积/内存的影响；确认 `TokenizerType` 索引级限制下的多语言策略。
- [ ] 位置与高亮：引擎不返回可信 NFC scalar offset 时，snippet/highlight 仍由 PG `content_nfc` + Rust 复算，验证跨 chunk 高亮正确。

### 4.2 查询、过滤与候选枚举
- [ ] AND/OR/短语/NOT、`field_filter`、`facet_filter`、`result_sort`、`offset/length` 行为。
- [ ] 完整候选枚举尝试（提高 length / 范围分段 / `enable_empty_query` 边界）；记录是否漏/重、是否有上限、是否能识别不完整；对照成熟项目上限（Meilisearch 1000、Manticore 1000+scroll、Typesense 250/per_page+1e6/limit_hits+10k/candidates、Bleve 10+SearchAfter）。
- [ ] 证明或否定“满足 `60` S-6/S-7/S-12 的完整枚举与 `MAX_ENUMERATED=10k`/`truncated` 语义”；若不能满足，记录契约冲突并提交维护者决策，不修改 `60` 语义。
- [ ] 范围过滤先于候选上限：用户范围/collection/library/document 的过滤不泄露其他用户候选；PG 复核后分页正确。
- [ ] 1 字/2 字/多字、重复词、标点、CJK、跨 chunk 查询与 `60` §7 断言对照。

### 4.3 资源、稳定性与运维
- [ ] 空载 RSS、索引构建峰值 RSS、查询峰值 RSS、CPU 时间、磁盘占用、构建耗时、冷启动、重启恢复、增量 1 万次、全量重建、双 generation/回滚、删除空间行为；以 cgroup/容器 512 MB 硬限测试，并记录超限/失败行为。
- [ ] 10 万 / 100 万 chunk 与 10 并发查询 P50/P95/P99；与 PGroonga/Tantivy 历史 PoC 同条件对比（仅作参考，不替代本项目目标）。
- [ ] 崩溃/断电/未 commit 文档/索引损坏恢复；`close_index`/自动 commit 行为。
- [ ] 独立 Server 的 TLS/鉴权/端口隔离/请求上限/背压；不把管理端口暴露到公网。

## 5. 现有搜索文档审查与修复对照

| # | 文件/位置 | 原问题 | 修复动作 | 状态 |
| :-- | :-- | :-- | :-- | :-- |
| S-01 | `55` D-21/D-26/D-28/D-37、§8.2/§8.7 | 仍写 SeekStorm 被排除/第三方推迟，无首选候选决议 | 新增 `§1E D-62`；旧行/准入表加 D-62 修订注记，保留历史 | 已修复 |
| S-02 | `60` 头部/§0/§3/§4/§5/§6/§9/§10 | 通用契约写死 Tantivy/Groonga；外部后端缺候选枚举/输入接口缺口 | 提升 v7.4；`§8` 改为历史/备选引擎适配层；新增 `§3.1` 缺口；通用条款改为 engine-neutral | 已修复 |
| S-03 | `60` §8.1/§8.3/§8.6/§8.7/§8.8 | `Tantivy` 专属字段/构建/节点描述混在通用序列 | 标题/前言明确仅历史/备选参考；SeekStorm 适配放 `89`；通用节点安全保留 §9 | 已修复（待 PoC 验证） |
| S-04 | `71` 头部/S-40 | 历史决议把 Tantivy/Groonga 写作外部增强实现 | 头部加现行文档索引；S-40 标注历史，现行见 `55` D-62/`89`；保留历史原文 | 已修复 |
| S-05 | `72` §1/§5/§8 | 有 Tantivy importer/schema/tokenizer 专属表述；缺 tokens 中间格式 | 改为通用消费者/importer；§8 去引擎绑定；`§5.1` 原评估项已由 `55` D-64 改为“不进入正式内容包、只固定分析器版本” | 已修复（D-64 关闭评估） |
| S-06 | `05-分词搜索方案.md` 路径 | 远程仓库根路径 404，易误判丢失 | 本地已存在 `30-搜索/历史/05-分词搜索方案.md`；不新建重复文件；README 已列为历史 | 已确认无须修改 |
| S-07 | `74` 编号 | 新适配文档建议用 74，但历史实测文档已占用 | 新文档改用下一个可用编号 `89`，在头部说明；不移动/覆盖历史 74 | 已修复 |
| S-08 | `reference/` | SeekStorm 本地副本旧（5.1.0），未登记固定版本 | 更新本地 `reference/seacher/SeekStorm` 到 tag `v5.4.0`（commit 固定），登记于 `reference/README.md` 与本文件 §0 | 已修复 |
| S-09 | `60` §3 S-6/S-12 vs SeekStorm API | 要求完整枚举，但 SeekStorm 仅 Count/Topk/TopkCount，无游标 | 不改 `60`；维护者 2026-12-30 决定暂缓 `external`、不另立有界候选合同（`55` D-63），本阶段不推进 PoC | 已决定（D-63：暂缓） |
| S-10 | `60` §5 统一分析 vs SeekStorm tokenizer | 外部 token + position/offset 无公开导入 API；`tokens.jsonl` 是否入包未定 | 路径 A/B 保留为未来 PoC 项（D-63 暂缓）；`55` D-64 已决定 `tokens.jsonl` 不进入正式内容包，内容包只固定分析器/数据版本 | 已决定（D-64）；PoC 暂缓（D-63） |
| S-11 | `60`/`73`/`55` 中旧 Tantivy PoC 结果 | 历史实测不应作为 SeekStorm 结论 | 保留历史记录并标历史；`89` 要求独立重跑 512 MB/资源/召回测试 | 已修复（数据待重跑） |
| S-12 | `60` §11 追加口径 item 9 | 写“第三方推迟，SeekStorm 仅远期候选” | 追加 2026-12-30 条目：SeekStorm 首选候选、仍待 PoC；旧条目标历史 | 已修复 |

### 5.1 已确定 / 建议 / 待验证

- **已确定（D-62/D-63/D-64）**：PG `native` 默认；PGroonga 可选；SeekStorm 第三方首选候选；Tantivy/Groonga 历史/备选；SeekStorm 不拥有 ACL/版本权威；S3 内容包为规范源；CLI 统一分析/中间格式方向不变（但不把 token 流放入内容包）；不引入向量/混合检索；不新增基础设施；**`external` 按 D-63 暂缓启用**；**`tokens.jsonl` 按 D-64 不进入正式内容包**；内容包只固定 `analyzer_id`/`analyzer_version`/`analyzer_data_version`/`normalizer_version`；P0/P1 范围不变。
- **建议（仅未来恢复 PoC 时参考，当前不执行）**：若未来维护者重新启动 external，先跑独立 SeekStorm Server；优先测试 `Whitespace` 预分词路径 A，再对照原生 tokenizer 路径 B；只从内容包导入、按稳定身份字段管理；`pdf`/`vb` feature 可评估关闭（需实测）；索引字段/`schema` 见 §3.2 提案。
- **待用户决定（未来恢复时）**：是否重新启动 `external`/SeekStorm PoC；是否接受 `zh`/`pdf`/`vb` feature 的默认依赖/体积及关闭方案；是否允许为外部后端增加独立节点资源。`tokens.jsonl` 与 `external` 有界候选问题已分别由 D-64、D-63 决定，不再列为待定。
- **成熟项目对照**：2026-12-30 已核对 Tantivy/Meilisearch/Typesense/Groonga/Manticore/Bleve 的本地源码快照，证据与逐项结论见 §3.6；这些只作基线，不替代 §4 的 SeekStorm PoC，也不改变 `60`/`55` 决策。
- **待真实验证（当前暂缓）**：§4 全部 PoC 项（tokenizer、候选枚举、资源、恢复、TLS/鉴权、双语/多语言 golden vectors）均未执行；D-63 暂缓期间不得声称任何一项已通过。

## 6. 未解决风险与后续

1. **接口阻断（最高优先级）**：SeekStorm v5.4.0 没有公开完整候选枚举游标；TopK/TopkCount 不能冒充全量。若不能在 PoC 中证明可分段完整覆盖，必须保留 `60` 契约并暂缓 external，或由维护者立新 ADR 修改外部语义。**2026-12-30 D-63 已决定暂缓 `external`、不另立有界候选合同；本阶段不推进 PoC。**
2. **Tokenizer 接口阻断**：外部 token position/offset 无公开导入接口；路径 A 需实测是否可保持查询/位置/高亮语义，路径 B 存在多后端分词口径漂移风险。**D-63 暂缓后保留为未来恢复时的首要验证项；D-64 同时明确包内不携带 token 流。**
3. **语言能力**：`UnicodeAlphanumericZH` 仅中文且需 `zh` feature；日/韩等没有同等专用 tokenizer；不得以 stemmer 数量冒充分词能力。T1 语言回归门禁保持，不因选型降低。
4. **资源未证**：Mmap/磁盘索引不等于 512 MB 下稳定；构建峰值、并发查询、重建与双 generation 必须实测（当前 `external` 暂缓，不请求资源/不启动实测）。
5. **版本漂移**：本文固定 v5.4.0；上游已有 v5.5.0；未来恢复 PoC/实现必须锁定 tag/commit，升级需重跑准入与索引重建。

## 7. 参考证据

- 本地固定源码：`reference/seacher/SeekStorm`（tag `v5.4.0`，commit `96981a3ba8512114ce90c4e9ee7ff79a5bb6b5ae`，Apache-2.0，ignored）。
- 源码关键位置：`seekstorm/src/index.rs`（`AccessType`、`TokenizerType`、`FieldType`、`SchemaField`、`IndexConfig`、`Document`/`IndexDocuments`、delete/update、`NgramSet`）、`seekstorm/src/tokenizer.rs`（Whitespace/ZH）、`seekstorm/src/search.rs`（`SearchRequest`、`ResultType`、`SearchResult`、`FacetFilter`）、`seekstorm/src/commit.rs`、`seekstorm/Cargo.toml`（features）、`NGRAM_SEARCH.md`。
- 现行契约：`55` §1E D-62/D-63/D-64、`60`（v7.6 §5.1：统一分词中间件原则）、`72`（v0.5 §5.1：`tokens.jsonl` 不进包）、`73`（v0.8）。
- 历史参考：`30-搜索/历史/74-搜索后端镜像实测与512MB专项验证.md`、`61-Tantivy薄封装与实现计划.md`、`71-搜索实施决议.md`（仅决策史）。
- 成熟项目对照源码（本地快照，仅作做法基线；除 SeekStorm 外均未固定 commit）：`reference/seacher/tantivy`（0.27.0）、`reference/seacher/meilisearch`（1.57.0）、`reference/seacher/typesense`（nightly 快照）、`reference/seacher/groonga`、`reference/seacher/manticoresearch`、`reference/seacher/bleve`；逐项证据见 §3.6。
- 未做/未验证：未在真实 512 MB 节点构建或运行 SeekStorm；未执行 tokenizer/候选枚举 PoC；未实际下载 v5.5.0；价格/性能不做推断。
