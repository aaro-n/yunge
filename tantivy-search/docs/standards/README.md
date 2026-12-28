# 工程规范与参考源登记（Proposal）

> **状态：Proposal，2026-12-02。** 未经维护者批准，本文不构成 L1 契约；不得据此修改
> `blueprints/`、实现或对外 API。
>
> 本文回答三个问题：哪些外部规范值得用、用到本项目哪一节、哪些不能照搬。
> 参考库本身见 [`reference-projects/README.md`](../../reference-projects/README.md)。

## 0. 结论先行

1. **现在（S1-A）只需要两样**：Tantivy 0.27.0 的 API 语义，以及 Unicode NFC 的固定数据版本。
   其余规范先登记，不进入实现。
2. **不把 `01`–`06` 改写成 arc42，也不引入 Meilisearch/Quickwit 的架构。** 蓝图是 L1。
3. 真正需要新增的工程约束只有四项：RFC 2119 关键词、ADR、多轴版本策略、OpenAPI 契约文件。
   其余是 checklist 或 L3 参考。
4. **任何外部标准被采纳，必须在本表登记固定版本/commit、适用范围和验证方式**；否则视为未采纳。
5. 参考实现不是规范。与蓝图冲突时蓝图赢；发现蓝图空白，先写 ADR/待决项，不用 L3 暗中补。

## 1. 文档层级与冲突规则

| 层级 | 内容 | 效力 |
| :-- | :-- | :-- |
| **L1** | `AGENTS.md`、`blueprints/01`–`06`、经批准的本文件条目 | 实现和验收必须遵守 |
| **L2** | 本文件显式采纳的外部标准/规范条款 | 仅在采纳范围内有约束力 |
| **L3** | `reference-projects/` 下的实现与产品文档 | 只读参考，非规范、非依赖 |
| **L4** | ChatGPT/Gemini 等 AI 建议 | 假设，不是规范；必须逐条对照 L1 |

冲突顺序：**L1 > L2 > L3 > L4**。

- 不能用 L3 的实现细节补充 L1 的空白；空白先记录为待决项。
- 不能用 L2 的“最佳实践”放宽 L1 的硬约束（尤其是 512 MiB、Tantivy 0.27.x、`nfc-v1`、10k 截断）。
- L3 的 benchmark 不能作为本项目资源验收证据（`blueprints/04 §2`、`§6`）。

## 2. 规范关键词

本文中的 `MUST`、`MUST NOT`、`SHOULD`、`SHOULD NOT`、`MAY` 仅在**全部大写**时，
按 RFC 2119 与 RFC 8174 的含义解释；小写形式是普通措辞。

- `MUST`：必须满足；实现不得自行更改。
- `MUST NOT`：绝对禁止。
- `SHOULD`：原则上必须；例外需记录理由和影响。
- `SHOULD NOT`：原则上不允许；例外需说明。
- `MAY`：可选能力，不构成兼容性承诺。

## 3. 采纳矩阵

“状态”含义：**已规定**＝蓝图已有，不需要新规范；**提案**＝需 ADR/契约修订后才生效；
**参考**＝只作评审 checklist；**暂缓**＝当前阶段不引入；**不采纳**＝明确拒绝。

| # | 关注点 | 参考源（固定点） | 本项目怎么用 | 落点 | 阶段 | 状态 |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| 1 | Unicode 归一化 | Unicode UAX #15（NFC）；Unicode 数据版本（外部标准，未 vendored） | 只采用 NFC；禁止 NFKC/NFKD；`nfc-v1` 六步顺序不变；per-scalar 小写；ADR-002 固定 Rust 1.96.1 + `unicode-normalization 0.1.25`（均 17.0.0） | `01 §3.1`、`06 §4.1` | S1-A | 已规定；ADR-002 Accepted；207 向量仍待 fixture |
| 2 | Tokenizer / position / offset | `reference-projects/tantivy`，tag `0.27.0`，commit `67889269`：`src/tokenizer/*`、`examples/custom_tokenizer.rs`、`src/schema/index_record_option.rs` | 只核对 API 语义；位置用 Unicode scalar；offset 用 UTF-8 byte range；不复制源码 | `01 §4`、`03 §2.2`、`06 §4.2` | S1-A | 已采纳为只读语义参考 |
| 3 | 索引 / segment / generation | 同上：`src/index/index_meta.rs`、`segment_meta.rs`、`segment_updater.rs`、`src/indexer/index_writer.rs`、`merge_policy.rs`、`src/directory/*` | 核对 commit、merge、mmap、目录回收语义；内存结论必须用本项目 cgroup 实测 | `03 §1.1`、`§2.3`、`06 §7` | S1-A / S4 | 只读；不得引用其 bench 作准入 |
| 4 | HTTP 错误体 | RFC 9457 Problem Details；本地 `rfc7807bis/draft-ietf-httpapi-rfc7807bis.md`，commit `ef2a6da` | 提案 `application/problem+json`：`type/title/status/detail/instance` + 扩展 `code/request_id`；稳定错误码仍以 `01 §6` 为准 | `01 §6`、`03 §4` | S2 | **已采纳（ADR-004）**；S1-C shell 已实现，S2 业务错误码扩展仍需契约修订 |
| 5 | 分页 / cursor | Google AIP-158；本地 `google.aip.dev/aip/general/0158.md`，commit `b78e92a` | 游标必须是调用方不透明、服务端签名、绑定 index/generation/query hash/scope hash/expiry；不暴露 offset、shard、数组下标 | `01 §3.2/§4`、`03 §3.1` | S3 | 已规定；签名密钥管理待决 |
| 6 | 写请求幂等 | IETF `Idempotency-Key` draft-09；本地 `idempotency/draft-ietf-httpapi-idempotency-key-header.md`，commit `67864a2` | 提案对 `POST` 任务创建支持 `Idempotency-Key`：key + method/path + body hash + 原响应；进行中返回 409；TTL 与存储有界 | `03 §1.1` | S2 | **提案**；draft 不是 RFC，只采纳语义 |
| 7 | 资源命名 / 标准方法 | Google AIP-121/155/193；本地 `google.aip.dev/aip/general/0121.md`、`0155.md`、`0193.md` | 作 API 评审 checklist；不照搬全部 AIP，不为了“像 Google”改已有路径 | `03 §3` | S2 | 参考 |
| 8 | HTTP 契约 | OpenAPI 3.1.x；本地 `OpenAPI-Specification/`（main `4f86429`，**不是标准版本**） | 契约先行：`openapi.yaml` 是唯一接口描述；请求/响应/错误/上限/幂等头/版本路径必须可校验；采纳时固定 release tag | `03 §3` | S2 | **蓝图要求；S1-C 已创建 `docs/openapi.yaml`（health/version），校验工具链 D5 未决** |
| 9 | Rust 公共 API | Rust API Guidelines；本地 `api-guidelines/`，commit `97a0969` | 约束库 API 命名、错误类型、文档、MSRV；库内不 panic/不 `unwrap` 外部输入 | `src/lib.rs` | S1 / S2 | 参考 |
| 10 | API 安全 | OWASP API Security Top 10 2023；本地 `API-Security/editions/2023/en/`，commit `33cea37` | 逐条映射 `SEC-001`–`SEC-006`；API1=BOLA→`owner_id` 强制前置过滤；API4=资源耗尽→请求/队列/候选上限；API5=功能级授权→rebuild 仅运维入口 | `03 §4`、`06 §4.8` | S2 / S4 | 采纳为 checklist |
| 11 | 上传 / 日志 | OWASP Cheat Sheets：`File_Upload_Cheat_Sheet.md`、`Logging_Cheat_Sheet.md`；本地 `CheatSheetSeries/`，commit `5abf24e` | 上传：ZIP 炸弹、路径穿越、符号链接、重复路径、压缩比/总解压字节；日志：不记录正文/原始 query/凭证，必须有 request/task ID | `01 §2.1`、`03 §4`、`06 §4.6/§4.8` | S2 / S4 | 采纳为 checklist；该仓库 README 明说 Markdown 是工作源，外部引用以官网发布版为准 |
| 12 | 部署 / 运行 | The Twelve-Factor App；本地 `twelve-factor/`，branch `next`，commit `3ad5a5f` | 配置/日志/admin 进程/可丢弃性作 S4 checklist；**例外**：索引目录与任务状态是持久数据，不按“无状态进程”处理 | `03 §1`、`06 §4.8` | S4 | 参考；`next` 分支非发布版 |
| 13 | 版本与兼容 | Semantic Versioning 2.0（外部标准） | 建立多轴版本表：Engine API / Index schema / Profile / Normalizer / Unicode 数据 / Package / Task-Event；每轴定义兼容与迁移规则 | `03 §2.1` | S0 / S2 | **提案**；不能只用一个 crate 版本 |
| 14 | 架构文档 / 决策 | arc42（本地 tag `2026.11.28`，`b062033`）；ADR（`10853bf`）；MADR（`ba75bb1`） | arc42 只作完整性 checklist，不改写蓝图；ADR 一决策一文件，Accepted 后不静默改，需新 ADR 取代 | `docs/adr/` | S0 | **已落地**：ADR-001/002 Accepted；003–006 Proposed |
| 15 | 任务状态机 | Meilisearch specs：`specifications/text/0060-tasks-api.md`、`0061-error-format-and-definitions.md`、`0085-api-keys.md`、`0089-tenant-tokens.md`、`0096-auto-batching.md` | 对照 `enqueued/processing/succeeded/failed/canceled`、task 查询与错误格式；不复制其存储、batch 策略或 tenant token 实现 | `03 §3.1` | S2 | L3 参考 |
| 16 | 消费者契约测试 | Pact specification；本地 `pact-specification/`，commit `2746817` | P0 不引入 Pact broker；用 OpenAPI schema + `tests/contract/` 消费者夹具；出现第二个真实调用方再评估 Pact | `04 §4` | S2 / S3 | **暂缓** |
| 17 | 异步事件 | AsyncAPI `spec/`（`f98baaf`）；CloudEvents（`5391e18`） | P0 没有事件总线，Outbox 在调用方；未来若做 webhook/事件，采用 CloudEvents 信封 + AsyncAPI 描述 | `02` 路线图 | P1+ | **暂缓**；不得现在加事件基础设施 |
| 18 | Tantivy 运行时/目录语义 | `reference-projects/tantivy`，tag `0.27.0`，commit `67889269`：`src/indexer/index_writer.rs`、`log_merge_policy.rs`、`src/reader/mod.rs`、`src/index/index.rs`、`src/directory/*`、`src/tokenizer/mod.rs` | 只核对 writer 默认值、merge 策略、commit/reload、目录/锁/GC 语义；线程与内存数值以本项目 cgroup 实测为准 | `03 §1.1/§1.2`、`06 §4.9` | S1-A / S4 | **已规定**（2026-12-03 吸收）；1 worker / 1 merge 仅作 S1 起点 |

## 4. 参考实现（L3）怎么读

| 参考 | 可以借鉴 | 禁止照搬 |
| :-- | :-- | :-- |
| Meilisearch / milli | HTTP 路由、异步 task 生命周期、错误格式、API key 作用域、核心与服务分层 | LMDB/update store、任务库 schema、内存模型、“能跑就能上 512 MiB”的推断 |
| Quickwit | Rust workspace 分层、metastore、index/split 生命周期、故障恢复的边界划分 | 分布式控制面、Kafka、集群调度、在线多 generation |
| ParadeDB | Tantivy 与权威数据源的一致性、事务边界、可见性 | 把 Tantivy 集成进 PostgreSQL；本项目是独立服务，不连调用方数据库 |
| summa | `IndexRegistry` 多索引生命周期、自定义 tokenizer 注册、consumer offset 思路 | 并发 writer/内存配置；它没有 512 MiB 约束 |
| lnx | REST 封装、channel 收敛到单 writer、auth filter 结构 | 内存缓存与 fuzzy 预计算表；其内存模型不适合 512 MiB |
| sonic | “不存正文、只返回 ID”的候选召回、极低内存配置、通道/缓冲上限 | FST 前缀匹配不是连续子串语义；不能替代 `CharNgram` |
| Typesense | 搜索 API 的过滤/排序/批量导入体验、错误文案 | C++ 实现与默认内存参数 |
| ZincSearch | 单二进制、轻量 HTTP、批量导入的产品形态 | Go 实现与索引模型 |
| axum | Rust HTTP 组织、中间件、状态与错误映射 | 在未完成 MSRV/编译体积/内存评估前锁定框架 |

**统一规则**：只读；不复制源码；引用行为时写清“仓库 + commit + 文件 + 验证方式”。
参考实现的许可证不同（例如 ParadeDB 为 AGPL-3.0、lnx 为 MPL-2.0），复制或改编会引入义务。

## 5. 明确不采纳 / 需要纠正的 AI 建议

| 建议 | 处理 | 原因 |
| :-- | :-- | :-- |
| 用 NFKC 折叠全半角/兼容字符 | **不采纳** | 违反 `01 §3.1` 与 `NORM-008`；`①` 必须保持不等于 `1` |
| 用 string-level lowercase（含 Final_Sigma） | **不采纳** | 破坏子串组合性（`ΟΣ` 与 `ΟΣΑ`）；ADR-002 选 per-scalar；未来 σ/ς 等价用显式折叠并升版本 |
| 按 grapheme cluster / UAX #29 切 chunk | **不采纳（除非改契约 + ADR）** | 蓝图以 Unicode scalar 定义 chunk/overlap/position；换成字素簇会改变语义和验收 |
| 现在就把 crate 拆成 `search-core` / `search-server` | **暂缓** | `blueprints/04 §2 S0` 明确“不先拆多个 crate”；S2 有真实服务壳后再评估 |
| 固定 `IndexWriter::with_num_threads(1)`、禁用 merge | **不采纳为永久常量** | 1 worker / 1 merge 只作 S1 初始候选；必须按 Tantivy 0.27.0 在本项目 cgroup 实测后固化，不能把未验证结论写死 |
| 强制 `posix_fadvise(DONTNEED)` 淘汰旧 generation | **暂缓** | Linux 特定；可能伤查询延迟；先测量再决定，失败回滚方案必须明确 |
| 用 Pact broker 作为 P0 契约测试 | **暂缓** | 单调用方 + 无 broker 运维预算；OpenAPI + 夹具足够，第二调用方出现再评估 |
| 现在引入 AsyncAPI/CloudEvents | **暂缓** | P0 无事件总线；Outbox 在调用方，引擎只提供任务轮询与对账 |
| 把 `01`–`05` 全部改写成 arc42 | **不采纳** | 蓝图是 L1；arc42 只作查缺 checklist，避免两套需求文档竞争 |
| 直接采用 OpenAPI 3.2.1 | **不采纳为未验证前提** | 最新版不等于工具链可用；采纳时固定 release tag 并验证生成/校验链路 |
| 照搬 Meilisearch tenant token | **不采纳** | 本项目用受限 API key + server-side `owner_id` scope；JWT tenant token 不是 P0 需求 |
| 用 Meilisearch/Typesense 的运行事实证明 512 MiB 可行 | **不采纳** | `04 §2/§6` 明确禁止；必须本项目实测 |
| `Zstd` 压缩 stored fields / `verify_stored` | **不适用** | P0 不持久化正文；不得为“优化”引入正文存储 |

## 6. 引用、版本与许可证规则

1. **引用必须可复核**：仓库 + tag/commit + 文件路径 + 日期。`main`/`master`/`develop` 快照不是发布标准。
2. **Tantivy 特殊规则**：只引用 `0.27.0`（`67889269`）；引用行号前先确认 tag；与 cargo registry 的 `diff` 结果必须记录。
3. **不复制源码/长段文本**：外部规范用于提炼本项目自己的规则；短引用需注明来源与许可证。
4. **许可证差异**：arc42/OWASP 多为 CC BY-SA 4.0，AIP 为 CC BY 4.0，OpenAPI/Apache 项目多为 Apache-2.0，
   ParadeDB 为 AGPL-3.0，lnx 为 MPL-2.0。复制/改编前查对应 `LICENSE`，不要把 share-alike 文本直接并入跟踪文档。
5. **资源结论只认本项目测量**：`06 §7` 的协议、cgroup v2、1 vCPU/512 MiB、无 swap；参考项目 benchmark 仅作对照。
6. **未验证就标注**：文档和交付说明中，未运行的命令、未复现的性能、未固定的版本，必须写“未运行/未验证”。

## 7. AI 执行检查表

任何涉及实现、契约或架构的改动前，先回答：

1. 改动涉及哪些层（core / service / adapter / ops）？
2. 是否改变公共 API、错误体、字段、索引 schema、profile/normalizer 版本？
3. 是否影响现有调用方或未来第二调用方？
4. 是否需要 ADR、版本升级、索引重建或迁移？
5. 契约依据是 `blueprints/` 的哪一节？如果没有，是否先提出方案而不是自行补？
6. 如何验证（测试 ID、命令、fixture、cgroup 测量）？
7. 哪些项未运行/未验证？

红线：

- 不得用 L3/L4 替代 L1，或悄悄改变已有契约。
- 不得引入未评估的依赖（许可证、MSRV、编译体积、运行内存）。
- 不得只实现正常路径；写入、任务、删除、恢复必须覆盖重复、失败、重启、并发。
- 不得用 mock 代替集成验收。
- 不得声称未运行的检查已通过；不得删除断言来“修绿”。
- 不得提前实现未来需求（事件总线、分布式、多 generation 在线重建）。

## 8. 待决事项

| ID | 待决 | 影响 | 建议 |
| :-- | :-- | :-- | :-- |
| D1 | Unicode 数据版本如何固定（crate 版本 / 数据文件 / 构建指纹） | `nfc-v1` 跨环境逐字节一致性 | **已由 ADR-002 解决**：Rust 1.96.1 + `unicode-normalization 0.1.25`；NORM-021 断言 |
| D2 | 是否采用 RFC 9457 错误体，何时切换 | `01 §6`、`03 §4`、客户端解析 | 已由 ADR-004 解决（S1-C shell）；S2 业务错误码扩展待定 |
| D3 | `Idempotency-Key` 的 TTL、存储上限、并发语义 | 任务创建去重、磁盘/内存 | S2 前定；与 task store 同事务 |
| D4 | cursor 签名算法、密钥轮换、过期与跨 generation 失效 | 分页安全与可运维性 | S3 前定；密钥不进日志 |
| D5 | OpenAPI 固定版本与校验工具链 | 契约先行、客户端生成 | `docs/openapi.yaml` 已创建（3.1.0，S1-C shell）；校验工具链仍待定 |
| D6 | 是否/何时拆 `search-core` 与 `search-server` | 编译依赖方向、可嵌入性 | S2 有服务壳后评估，不提前 |
| D7 | Pact vs OpenAPI + 夹具契约 | 第二调用方接入成本 | P0 用后者；P1 再评估 |
| D8 | 外部规范文本的引用/摘录政策 | 许可证合规 | 只写本项目规则；短引用注明出处 |
| D9 | 单文件规模门禁的例外治理 | 代码组织、CI | 已由 `ADR-008` 定为源码 400/800、测试 600/1200；例外用 `filesize:allow` 并登记 `docs/engineering-standards.md` |

## 9. 最小落地顺序

1. **S1-A（进行中）**：`normalize()` 与 `grams()` 已实现；ADR-002 已固定 Unicode 数据版本；207 向量仍待 fixture 抽取。除 Tantivy 0.27.0 语义外不引入新规范。
2. **S0 收尾**：建立 `docs/adr/`，先写 ADR-001（参考源治理）、ADR-002（多轴版本策略）。
3. **S1-C（已落地）**：服务壳基座（ADR-009）；S1-D 再引入 SQLite 存储与有界任务队列。
4. **S2**：OpenAPI 3.1 工具链、业务错误码扩展、`Idempotency-Key`、OWASP SEC checklist、任务状态机对照。
5. **S3**：cursor 签名与失效语义；用 `01 §3.2` 的测试 ID 验收。
6. **S4**：Twelve-Factor 运维 checklist、备份恢复、日志脱敏与资源门。
7. **P1+**：Pact（若有第二调用方）、AsyncAPI/CloudEvents（若有事件/ webhook）、arc42 查缺。

## 10. 修订记录

| 日期 | 变更 |
| :-- | :-- |
| 2026-12-02 | 初版：登记 L1–L4 层级、17 项参考源、L3 使用边界、AI 建议纠正清单与待决事项。 |
| 2026-12-03 | S1-C 采纳 RFC 9457（ADR-004）并创建 `docs/openapi.yaml`；更新 #4/#8/D2/D5。 |
