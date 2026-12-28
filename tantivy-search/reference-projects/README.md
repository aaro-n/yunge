# reference-projects — 只读参考库，不是依赖

本目录是本地离线参考库，用于查阅 Tantivy 0.27.0 的 API 语义，以及比较其他搜索产品的设计与实现。
**它不是构建输入，不是 Cargo 依赖，不是契约依据，也不得进入 CI、lint 或代码搜索范围。**

- 规范采纳、冲突规则和 AI 使用边界见 [`../docs/standards/README.md`](../docs/standards/README.md)。
- `reference-projects/*` 已在 `.gitignore` 中忽略；只有本 README 作为 provenance 记录保留。
- 所有仓库均为浅克隆（`grafted`），记录的是 **2026-12-02** 的本地快照，不代表发布版本。
  `main`/`master`/`develop` 快照不是标准；引用前必须固定 tag 或 commit。

## 1. 使用层级

| 层级 | 本目录中的内容 | 用法 |
| :-- | :-- | :-- |
| **L2 外部标准（候选）** | `google.aip.dev`、`idempotency`、`rfc7807bis`、`OpenAPI-Specification`、`api-guidelines`、`arc42-template`、`architecture-decision-record`、`madr`、`API-Security`、`CheatSheetSeries`、`pact-specification`、`spec`、`CloudEvents`、`twelve-factor` | 只有被 `docs/standards/README.md` 显式采纳的条款才有约束力 |
| **L3 参考实现** | `tantivy`、`meilisearch`、`milli`、`specifications`、`documentation`、`quickwit`、`paradedb`、`summa`、`lnx`、`sonic`、`typesense`、`zincsearch`、`axum` | 只读比较；不得复制源码，不得据此改变蓝图语义 |

冲突顺序：**`blueprints/01`–`06` > 已采纳的 L2 条款 > L3 参考**。

## 2. 快照与 provenance

| 目录 | 上游 | 本地固定点（2026-12-02） | 层级 | 主要用途与边界 |
| :-- | :-- | :-- | :-- | :-- |
| `tantivy` | https://github.com/quickwit-oss/tantivy | tag `0.27.0`；commit `67889269` | L3（API 语义） | tokenizer、position/offset、schema、segment/generation、writer/merge、directory 语义；不能作 512 MiB 证据，不能复制源码 |
| `meilisearch` | https://github.com/meilisearch/meilisearch | `main` `d90220d` | L3 | HTTP 路由、task queue、settings、API key 的产品形态；不复制 LMDB/update store/内存模型 |
| `milli` | https://github.com/meilisearch/milli | `main` `28e125e` | L3 | 搜索核心与服务分层、索引抽象；API 不兼容，不复制实现 |
| `specifications` | https://github.com/meilisearch/specifications | `main` `103221a` | L3 | task API、错误格式、API keys、tenant tokens、auto-batching 规格；不是本项目契约 |
| `documentation` | https://github.com/meilisearch/documentation | `main` `a0697c7` | L3 | 产品文档与 API 体验；不作规范 |
| `quickwit` | https://github.com/quickwit-oss/quickwit | `main` `f9f0477` | L3 | Rust workspace、metastore、index/split 生命周期；分布式控制面、Kafka、集群调度不适用 P0 |
| `paradedb` | https://github.com/paradedb/paradedb | `main` `0043e8e` | L3 | Tantivy 与权威数据源的一致性、事务边界；不采用 PostgreSQL 集成部署；许可证 AGPL-3.0，禁止复制 |
| `summa` | https://github.com/izihawa/summa | tag `v2.2.7`；`8085936` | L3 | `IndexRegistry`、多索引生命周期、自定义 tokenizer 注册、consumer offset 思路；并发/内存配置不照搬 |
| `lnx` | https://github.com/lnx-search/lnx | branch `0.10.0-lighting-feature`；`885e672` | L3 | REST 封装、channel 收敛到单 writer、auth filter；内存缓存/fuzzy 表不照搬；分支非 release，许可证 MPL-2.0 |
| `sonic` | https://github.com/valeriansaliou/sonic | `master` `f16560b` | L3 | 极低内存、只返回 ID、配置/通道上限；FST 前缀匹配不是连续子串语义 |
| `typesense` | https://github.com/typesense/typesense | branch `v31`；`dd7c62b` | L3 | 搜索 API、过滤/排序、批量导入体验；C++，不照搬实现 |
| `zincsearch` | https://github.com/zincsearch/zincsearch | tag `v1.0.0-beta3`；`c72e6ee` | L3 | 单二进制、轻量 HTTP、批量导入的产品形态；Go，beta tag |
| `axum` | https://github.com/tokio-rs/axum | `main` `216d1ae` | L3（候选） | Rust HTTP 组织、中间件、状态与错误映射；未锁定，需评估 MSRV/编译体积/内存 |
| `google.aip.dev` | https://github.com/aip-dev/google.aip.dev | `master` `b78e92a` | L2（候选） | AIP-121/155/158/193 的 API 设计；master 非发布标准，不全量采纳 |
| `idempotency` | https://github.com/ietf-wg-httpapi/idempotency | tag `draft-ietf-httpapi-idempotency-key-header-09`；`67864a2` | L2（草案） | `Idempotency-Key` 语义；draft 不是 RFC，只采纳语义 |
| `rfc7807bis` | https://github.com/ietf-wg-httpapi/rfc7807bis | `main` `ef2a6da` | L2 | RFC 9457 Problem Details；采纳时固定 RFC/发布版，改错误体需 ADR |
| `OpenAPI-Specification` | https://github.com/OAI/OpenAPI-Specification | `main` `4f86429` | L2 | OpenAPI 语法与版本；仓库含多个版本，采纳时固定 release tag，不用 main |
| `api-guidelines` | https://github.com/rust-lang/api-guidelines | `master` `97a0969` | L2 | Rust 公共 API 风格；推荐性，不是产品契约 |
| `arc42-template` | https://github.com/arc42/arc42-template | tag `2026.11.28`；`b062033` | L2（模板） | 架构文档完整性 checklist，含中文模板；不改写 `blueprints/01`–`06` |
| `architecture-decision-record` | https://github.com/architecture-decision-record/architecture-decision-record | `main` `10853bf` | L2（模板） | ADR 格式与示例；只取模板 |
| `madr` | https://github.com/adr/madr | `develop` `ba75bb1` | L2（模板） | MADR 模板；`develop` 非 release |
| `API-Security` | https://github.com/OWASP/API-Security | `master` `33cea37`；`VERSION` 2.7.0；`editions/2023/en/` | L2 | OWASP API Security Top 10 2023 checklist；写清版本/年份，不复制文本 |
| `CheatSheetSeries` | https://github.com/OWASP/CheatSheetSeries | `master` `5abf24e` | L2 | File Upload / Logging 等 checklist；README 明说 Markdown 是工作源，外部引用以官网发布版为准 |
| `pact-specification` | https://github.com/pact-foundation/pact-specification | `master` `2746817` | L2（候选） | 消费者驱动契约测试语义；P0 不引入 broker，暂缓 |
| `spec` | https://github.com/asyncapi/spec | `master` `f98baaf` | L2（候选） | AsyncAPI 异步事件契约；P0 无事件总线，暂缓 |
| `CloudEvents` | https://github.com/cloudevents/spec | `main` `5391e18` | L2（候选） | 事件信封格式；P0 暂缓 |
| `twelve-factor` | https://github.com/twelve-factor/twelve-factor | branch `next`；`3ad5a5f` | L2（候选） | 配置/日志/admin/disposability checklist；索引与任务状态是持久数据，不按无状态进程处理；`next` 非发布版 |

## 3. 它能回答什么（以最相关的三项为例）

### Tantivy 0.27.0

| 问题 | 文件 |
| :-- | :-- |
| 自定义 tokenizer、position/offset 语义 | `src/tokenizer/*`、`src/schema/index_record_option.rs`、`examples/custom_tokenizer.rs` |
| position 的用途与代价（phrase 必须带 positions） | `src/query/phrase_query/phrase_query.rs` |
| writer 内存预算与 merge 线程 | `src/indexer/index_writer.rs`、`merge_policy.rs`、`log_merge_policy.rs` |
| commit / 原子写 / 崩溃点 | `index_writer.rs::commit`、`prepared_commit.rs`、`src/directory/managed_directory.rs` |
| segment/generation 与文件回收 | `src/index/index_meta.rs`、`segment_meta.rs`、`segment_updater.rs` |
| 为什么 mmap 文件缓存也计入 cgroup 内存 | `src/directory/*` |

**不能回答**：512 MiB / 1 vCPU 下的真实内存与延迟；`book-substring-v1` 的候选枚举、10k 截断、
scope 预过滤成本；HTTP / 认证 / 持久任务语义。其 benches 不在 cgroup 约束下运行，不能作为 `RES-008/009` 证据。

### Meilisearch / milli / specifications

可参考：HTTP API 资源组织、异步 task 状态机（`specifications/text/0060-tasks-api.md`）、
错误格式（`0061-error-format-and-definitions.md`）、API key/tenant token（`0085`、`0089`）、
auto-batching（`0096`）、核心与服务分层（`milli`）。

不可照搬：LMDB 存储、update store 的任务库 schema、batch 策略、tenant token 实现、
以及“Meilisearch 能运行所以本项目能运行”的推断。

### Quickwit / ParadeDB / summa / lnx / sonic

- Quickwit：Rust workspace 分层、metastore、index/split 生命周期；分布式架构不适用 P0。
- ParadeDB：Tantivy 与权威数据源的一致性、事务边界；不采用其 PostgreSQL 集成。
- summa：多索引生命周期、tokenizer 注册、consumer offset 思路；无 512 MiB 约束。
- lnx：REST 封装、channel 单 writer、auth filter；内存缓存不适用。
- sonic：ID-only 召回、极低内存配置；FST 前缀不是连续子串。

## 4. 铁律

1. **禁止** `path` 依赖、workspace member，或把这里任何东西编进本项目构建。
2. **禁止**复制源码；只读参考语义，实现自己写。
3. **禁止**进 CI、lint 或代码搜索范围（`/reference-projects/*` 已在 `.gitignore`）。
4. **引用行号/行为前先核对固定点。** 主分支与发布版会在 fastfield/postings/merger/collector 等位置分叉。
5. 引用结论时附上“仓库 + commit/tag + 文件 + 验证方式”，否则视为未验证。
6. **不得用参考项目的 benchmark 作为本项目资源准入证据**；512 MiB / 1 vCPU 结论只认本项目 cgroup 实测。
7. **许可证差异**：arc42/OWASP 多为 CC BY-SA 4.0，AIP 为 CC BY 4.0，OpenAPI 多为 Apache-2.0，
   ParadeDB 为 AGPL-3.0，lnx 为 MPL-2.0。复制或改编前查对应 `LICENSE`。

## 5. Tantivy 0.27.0 一致性校验

| 项 | 值 |
| :-- | :-- |
| upstream | https://github.com/quickwit-oss/tantivy |
| tag | `0.27.0`（annotated tag `a22c1b18`，解引用 commit `67889269`：`Version bump and changelog for tantivy 0.27`） |
| 获取方式 | `git clone --depth 1 --branch 0.27.0 <url>` |
| 一致性校验 | `diff -rq <cargo-registry>/tantivy-0.27.0/src reference-projects/tantivy/src` → **0 行差异**（2026-12-02 实测） |

**重要**：曾有一份 `main` 分支快照（commit `f6bdf49`，无 tag）放在此处，它与真正的 0.27.0 在 24 个 `src` 文件上不同，
涉及 `fastfield/readers.rs`、`index/inverted_index_reader.rs`、`indexer/merger.rs`、`postings/block_segment_postings.rs`、`collector/*`。
用它论证 0.27 行为会得出错误结论，已移除。

## 6. 已移出本目录的内容（2026-12-02）

| 内容 | 原因 |
| :-- | :-- |
| `tantivy` main 快照（`f6bdf49`） | 与 0.27.0 不一致，会误导语义结论 |
| `tantivy-cli 0.26.0` | 锁 `tantivy = "0.26"`，与本项目 0.27 冲突 |
| `tantivy-search.github.io` | 旧官网源码（5.9 MiB 为 bench 数据），对引擎无参考价值 |
| `tantivy/target`（940 MiB） | 纯构建产物 |

三份目录已归档到仓库外（`/home/li/reference-archive/`），确认无用后可删。

## 7. 刷新规则

- 需要更新某个参考时，优先 `git clone --depth 1 --branch <tag>`；没有 tag 才用 commit。
- 更新后同步修改本 README 的“本地固定点”和用途边界，并注明日期。
- 不允许为了拿到某个结论而临时切到 `main`；若必须看 main，明确标注“未发布，不能作为标准”。
- 新增参考仓库前先判断它属于 L2 还是 L3；L2 必须登记到 `docs/standards/README.md` 才能被采纳。
