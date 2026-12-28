# 参考源吸收与 `rust-search-reference` 裁决（Proposal）

> **状态：Proposal，2026-12-03。** 未经维护者批准，本文不构成 L1 契约；不得据此修改
> `blueprints/`、实现或对外 API。批准后只把结论合并进
> [`README.md`](README.md) 的采纳矩阵、纠正清单和待决事项，不回写蓝图。
>
> 本文回答：`rust-search-reference/` 与 AI 会话中的框架/库建议，哪些现在吸收、
> 哪些登记待评估、哪些明确不采纳。

## 0. 结论先行

1. **S1-A 从 `rust-search-reference/` 提升 0 个文件。** S1 只需要 Tantivy 0.27.0
   的 API 语义；该固定点已存在于 `reference-projects/tantivy`（tag `0.27.0`，
   commit `67889269`）。
2. **S1 的 Tantivy 引用只认 `reference-projects/tantivy`（tag `0.27.0`）。**
   `rust-search-reference/` 中同名的 `main` 浅克隆快照 `893a6bd` 曾与固定点不一致，
   已于 2026-12-03 删除，避免误引用。
3. **重名副本已清理。** `reference-projects/` 是唯一受治理的 L3 库；
   `rust-search-reference/` 只保留 19 个独有仓库，作为临时候选池并已加入
   `.gitignore`，需要时按 tag 并入 `reference-projects/` 并登记。
4. **聊天中的 Web / 任务 / 存储建议全部属于 S2 及以后。** S1 吸收的是测量假设和
   证据规则，不是框架选型。
5. **三 crate 拆分、Loco、固定 writer/merge 参数、未实测 `posix_fadvise` 等建议
   与现有 L1 或 `README.md §5` 冲突，当前不采纳。**

## 1. 层级与生效规则

沿用 [`README.md §1`](README.md) 的层级与冲突顺序：

| 层级 | 内容 | 效力 |
| :-- | :-- | :-- |
| **L1** | `AGENTS.md`、`blueprints/01`–`06`、经批准的规范条目 | 实现和验收必须遵守 |
| **L2** | 已登记并固定的外部标准条款 | 仅在采纳范围内有约束力 |
| **L3** | `reference-projects/` 中的只读实现与产品文档 | 只读参考，非规范、非依赖 |
| **L4** | ChatGPT / Gemini / DeepSeek 等会话建议 | 假设；必须逐条对照 L1 |

冲突顺序：**L1 > L2 > L3 > L4**。本文属于 Proposal：批准前只有 L4 效力。

## 2. 现状：两套参考库

### 2.1 目录对比（2026-12-03 实测）

| 项 | `reference-projects/` | `rust-search-reference/` |
| :-- | :-- | :-- |
| 体积 | 约 1.0 GB | 约 114 MB（清理后） |
| 仓库数 | 27 | 19（清理后） |
| 治理 | `reference-projects/README.md` 登记固定点、层级、用途、边界 | 无 provenance、无登记 |
| 固定方式 | 优先 tag，其次 commit；Tantivy 与 cargo registry diff = 0 | 全部 `--depth 1` 的 `main` 快照 |
| Git | 已忽略，仅保留 README | 已加入 `.gitignore` |
| 是否构建输入 | 否 | 否（临时候选池） |

### 2.2 重名仓库比对与清理（已完成）

清理前两库有 10 个同名仓库。下表保留当时的比对结果作为 provenance；短 SHA 与日期为
2026-12-03 实测。**2026-12-03 已删除 `rust-search-reference/` 中的这 10 个副本，只保留
`reference-projects/` 的登记副本。**

| 仓库 | `rust-search-reference` | `reference-projects` 固定点 | 一致 | 处置 |
| :-- | :-- | :-- | :-- | :-- |
| `tantivy` | `893a6bd` 2026-12-02（main） | tag `0.27.0` / `67889269` | **否** | 已删除副本，保留登记副本 |
| `meilisearch` | `4517b22` 2026-12-02 | `main` `d90220d` | **否** | 已删除副本，保留登记副本 |
| `paradedb` | `9ae4d13` 2026-12-02 | `main` `0043e8e` | **否** | 已删除副本，保留登记副本（AGPL-3.0） |
| `axum` | `216d1ae` | `main` `216d1ae` | 是 | 已删除副本，保留登记副本 |
| `milli` | `28e125e` | `main` `28e125e` | 是 | 已删除副本，保留登记副本 |
| `quickwit` | `f9f0477` | `main` `f9f0477` | 是 | 已删除副本，保留登记副本 |
| `summa` | `8085936` | tag `v2.2.7` / `8085936` | 是 | 已删除副本，保留登记副本 |
| `lnx` | `885e672` | branch `0.10.0-lighting-feature` / `885e672` | 是 | 已删除副本，保留登记副本（MPL-2.0） |
| `typesense` | `dd7c62b` | branch `v31` / `dd7c62b` | 是 | 已删除副本，保留登记副本 |
| `zincsearch` | `c72e6ee` | tag `v1.0.0-beta3` / `c72e6ee` | 是 | 已删除副本，保留登记副本 |

结论：7 个一致、3 个不一致。不一致的三个都是更晚的 `main` 快照，**不是发布标准**；
尤其 `tantivy` 的快照不能用来论证 0.27 的行为。清理后 `rust-search-reference/` 只保留
19 个独有仓库。

### 2.3 `rust-search-reference/` 独有仓库

这些仓库在 `reference-projects/` 中不存在。当前一律**不并入、不引用**；只有对应
切片真正需要时才按 §5 的闸门处理。

| 仓库 | HEAD（短 SHA / 日期） | 相关阶段 | 处置 |
| :-- | :-- | :-- | :-- |
| `loco` | `40833bf` 2026-12-02 | — | 仅 L3 参考；不采纳为应用骨架（默认耦合 SeaORM/Redis） |
| `actix-web` | `3f7ceee` 2026-12-02 | S2 | HTTP 框架候选，需 ADR + 实测 |
| `poem` | `eddf799` 2026-10-28 | S2 | HTTP/OpenAPI 候选，需 ADR + 实测 |
| `cot` | `86c5438` 2026-11-30 | S2 | HTTP 框架参考；不优先 |
| `Rocket` | `0ca096f` 2026-11-21 | S2 | HTTP 框架参考；不优先 |
| `tower` | `df06d70` 2026-06-22 | S2 | 仅在选定 Axum/Tower 栈后评估 |
| `tower-http` | `8569ec8` 2026-10-26 | S2 | 超时/限流/请求追踪候选 |
| `tokio` | `d64421a` 2026-12-02 | S2 | 异步运行时候选 |
| `apalis` | `de7775c` 2026-11-28 | S2 | 任务执行候选；须满足 SQLite 同事务与单有界 worker |
| `rusqlite` | `9a23620` 2026-12-02 | S2 | 嵌入式 SQLite 候选，需与 SQLx 对比 |
| `sqlx` | `e7d74ad` 2026-12-02 | S2 | SQLite 驱动候选，需与 rusqlite 对比 |
| `utoipa` | `262f56f` 2026-11-25 | S2 | OpenAPI 生成候选；先解决 D5 |
| `problem-details-rs` | `3c9b1c2` 2026-10-16 | S2 | RFC 9457 候选；先解决 D2 |
| `thiserror` | `aa7e816` 2026-11-22 | S2 | 内部错误类型候选 |
| `serde` | `5be4690` 2026-11-24 | S2 | 已为 `dev-dependencies`；运行时序列化时再评估提升 |
| `tracing` | `8d4d4d6` 2026-11-12 | S2 | 结构化日志候选 |
| `subtle` | `369e746` 2024-06-19 | S2 | API key 常量时间比较候选 |
| `async-compression` | `118cf0a` 2026-12-02 | S2 | 流式解压与上限控制候选 |
| `charabia` | `bc63b98` 2026-08-13 | — | 不采纳；`nfc-v1` + 自定义 `CharNgram` 已锁定 |

## 3. S1 相关性筛选

S1-A 的范围（`blueprints/04 §2 S1-A`）：规范化、参考子串实现、最小 `CharNgram`
schema、单索引/单活跃 writer、合成 100k chunks、512 MiB cgroup 测量；**禁止** HTTP、
认证、持久任务和 ZIP/BagIt parser。

| S1 需要 | 依据 | 应读的参考 | 结论 |
| :-- | :-- | :-- | :-- |
| tokenizer / position / offset 语义 | `01 §4`、`03 §2.2`、`06 §4.2` | `reference-projects/tantivy` 0.27.0：`src/tokenizer/*`、`examples/custom_tokenizer.rs` | 已有固定点 |
| schema / indexed / stored / fast-field | `03 §2.2` | `src/schema/index_record_option.rs` | 已有固定点 |
| writer 默认值、merge、commit/reload | `03 §1.1`、`06 §4.9` | `src/indexer/index_writer.rs`、`log_merge_policy.rs`、`src/reader/mod.rs` | 已有固定点 |
| segment / generation / 目录回收 | `03 §1.2`、`06 §7` | `src/index/index_meta.rs`、`segment_meta.rs`、`segment_updater.rs`、`src/directory/*` | 已有固定点 |
| 候选召回与提前终止 | `01 §3.2`、`03 §3.1`、`06 §4.3` | `reference-projects/tantivy` 的 collector 语义；`lnx` 的 channel 单 writer 仅作结构参考 | 语义以蓝图为准 |

**筛选结果：`rust-search-reference/` 中与 S1 相关的只有 `tantivy`，但它是错误快照，
已随重名副本一并删除，因此提升文件数为 0。** 其余仓库（Web、任务、存储、错误、
OpenAPI）在 S1 均不相关。

## 4. AI 会话建议裁决

| 会话建议 | 项目依据 | 裁决 |
| :-- | :-- | :-- |
| 拆 `search-core` / `search-store` / `search-server` | `04 §2 S0` 不先拆多个 crate；`README.md §5` 暂缓；D6 留到 S2 | 现在不采纳；仅按 `03 §2.2` 在 `src/tantivy/` 内拆文件 |
| 用 Loco 做应用骨架 | `03 §1` 单 binary + library；Loco 默认 SeaORM/Redis 耦合 | 不采纳为骨架；仅 L3 参考 |
| 引入 Axum | `03 §1` 要求先评估 MSRV、编译体积、运行内存 | S1 不引入；S2 前 ADR |
| Dropshot / Poem / Actix | 同上，未锁定 | S2 ADR 候选；不因会话直接切换 |
| Apalis 做持久任务 | `03 §1.1` 要求 task + operation + 版本同事务、单有界 worker | S2 评估 SQLite 后端；先定 D3 |
| SQLx 或 rusqlite | `03 §1` 建议先评估嵌入式 SQLite；D3/D6 未决 | S2 ADR 决策；现在不选 |
| RFC 9457 + `problem-details-rs` | `README.md §3 #4` 为提案；D2 未决 | S2 前 ADR；现在不写错误体 |
| Utoipa 生成 OpenAPI | 蓝图要求 `openapi.yaml` 契约先行；D5 未决 | S2 先定 3.1.x 与工具链，再定是否用 Utoipa |
| `Idempotency-Key` | `README.md §3 #6` 为提案；D3 未决 | S2 吸收语义；不照搬 draft |
| `IndexProfile` / `AuthPrincipal` / 模板文件 | `04 §2 S0` 禁止未使用抽象 | 现在不落代码；记为 S2 设计假设 |
| 固定 `with_num_threads(1)`、禁用 merge | `README.md §5` 明确不能未实测写死 | 只作 S1 测量假设；终值由 cgroup 实测 |
| 每次 commit 后 drop writer、`posix_fadvise` | `README.md §5` 暂缓；未验证 | 只作测量项，不写成规则 |
| 512 MiB 红线与测量清单 | 已是 L1 硬约束 | 可吸收进 S1 kill-gate；数字只认本项目实测 |
| 另写一套 `AGENTS.md` 铁律 | 项目已有 `AGENTS.md` + `README.md §7` 检查表 | 增量补充，不另起规则文件 |

## 5. 吸收闸门

任何仓库从候选池进入项目，必须依次通过：

1. **隔离**：留在 `rust-search-reference/`（已在 `.gitignore`）或项目外；不得成为
   path 依赖、workspace member、CI/lint/代码搜索输入。
2. **去重**：先查 `reference-projects/README.md`；已有固定点的不再克隆第二份。
3. **固定**：`git clone --depth 1 --branch <tag>`；无 tag 才用 commit；**禁止把
   `main` 快照当标准**。
4. **登记**：在 `reference-projects/README.md` 记录上游 URL、tag/commit、日期、
   L2/L3 层级、用途、禁止照搬项、许可证。
5. **依赖 ADR**：进入 `Cargo.toml` 前写 ADR，至少覆盖候选对比、MSRV、许可证、
   release 二进制体积、空闲 RSS、feature 组合（`cargo tree -e features`）、回滚方式。
6. **引用格式**：`仓库 + tag/commit + 文件 + 验证方式`；缺一项视为未验证。
7. **禁止**：复制源码、路径依赖、用参考项目 benchmark 作为 512 MiB 准入证据、
   用 L3/L4 补充 L1 空白。

## 6. 待决事项

| ID | 待决 | 触发阶段 | 建议 |
| :-- | :-- | :-- | :-- |
| RI-1 | HTTP 框架 ADR（Axum / Dropshot / Poem；Loco 不作为骨架） | S2 前 | 用本项目二进制体积、空闲 RSS、middleware 需求对比 |
| RI-2 | 嵌入式存储 ADR（`rusqlite` vs `sqlx` SQLite） | S2 前 | 与 D3/D6 合并决策；以同事务、单 writer、备份恢复为硬条件 |
| RI-3 | 任务执行 ADR（自建 SQLite 事务队列 vs Apalis） | S2 前 | 先按 `03 §1.1` 定义 task/operation/version 语义，再决定是否用库 |
| RI-4 | RFC 9457 错误体与 `problem-details-rs` | S2 前 | 与 D2 合并；稳定错误码仍以 `01 §6` 为准 |
| RI-5 | OpenAPI 3.1.x 固定版本、校验工具链与 `utoipa` | S2 前 | 与 D5 合并；先有 `openapi.yaml`，再决定生成器 |
| RI-6 | 依赖预算测量协议（二进制、RSS、编译时间） | S1/S2 | 固化命令与记录格式，避免“感觉不重” |
| RI-7 | 新仓库许可证复核 | 并入前 | ParadeDB AGPL-3.0、lnx MPL-2.0 已知；其余逐个查 `LICENSE` |

2026-12-03 状态更新：

- **RI-1（HTTP 框架）已按 Axum 0.8 + Tower 0.5 + Tower-HTTP 0.7 落地**，见
  `docs/adr/009-bring-forward-service-shell.md`；Poem/Dropshot/Actix 仍保留为 S2 复核候选。
- **RI-6（依赖预算）已记录 shell-only 基线**：release 5.2 MB、空闲 RSS 4,812 KB。
- RI-2/RI-3（存储与任务）转入 S1-D；RI-4/RI-5 仍待 S2。

## 7. 批准与后续

- **批准后**：把 §2.2、§2.3、§4、§6 的结论合并进 `README.md` 的采纳矩阵、
  纠正清单和待决事项；不修改 `blueprints/`。
- **批准前**：本文仅为 Proposal；`rust-search-reference/` 只作临时只读候选池。
- **下一步**：S1-A 继续 fixture 与 100k/512 MiB kill-gate；S1-C 服务壳基座已落地；
  S1-D 处理 SQLite 存储与有界任务队列；S2 业务端点仍以 kill-gate 通过为前提。

## 8. 修订记录

| 日期 | 变更 |
| :-- | :-- |
| 2026-12-03 | 初版：记录两套参考库差异、10 个重名仓库比对、19 个独有仓库处置、S1 筛选结果、会话建议裁决与吸收闸门。 |
| 2026-12-03 | 删除 `rust-search-reference/` 中 10 个重名副本，只保留 `reference-projects/` 登记副本；`rust-search-reference/` 现为 19 个独有仓库、约 114 MB。 |
