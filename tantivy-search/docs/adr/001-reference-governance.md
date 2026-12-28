# ADR-001: 外部参考源分级与治理

- Status: Accepted
- Date: 2026-12-02
- Deciders: 项目维护者
- Supersedes: 无

## Context

`reference-projects/` 现在包含 27 个外部仓库，涵盖 Tantivy、Meilisearch、Quickwit、ParadeDB、
summa、lnx、sonic、OpenAPI、OWASP、arc42、ADR/MADR、Pact、AsyncAPI、CloudEvents 等。

项目规则要求：引擎独立构建、发布和运行，不读取或依赖其他项目的代码、数据库和蓝图。
但实现又需要核对 Tantivy 0.27.0 的 API 语义，产品设计也需要比较成熟搜索引擎的取舍。
如果不把“参考”和“契约”分开，AI 很容易把外部实现细节当成项目要求，或把主分支快照当成标准。

## Decision

采用四级文档层级，冲突顺序为 **L1 > L2 > L3 > L4**：

| 层级 | 内容 | 效力 |
| :-- | :-- | :-- |
| L1 | `AGENTS.md`、`blueprints/01`–`06`、Accepted ADR | 实现和验收必须遵守 |
| L2 | 在 `docs/standards/README.md` 中显式登记的外部标准条款 | 仅登记范围内有约束力 |
| L3 | `reference-projects/` 下的实现与产品文档 | 只读参考，非规范、非依赖 |
| L4 | ChatGPT/Gemini 等 AI 建议 | 假设，不是规范 |

具体规则：

1. `reference-projects/` 只读；不得作为 Cargo path 依赖、workspace member、构建输入，
   不得进入 CI、lint 或代码搜索范围。
2. 引用 L3 行为时必须写明“仓库 + tag/commit + 文件路径 + 验证方式”；`main`/`master`/`develop`
   快照不是标准。Tantivy 只引用 `0.27.0`（commit `67889269`）。
3. 不复制 L3 源码或长段文本。短引用需注明来源与许可证；ParadeDB（AGPL-3.0）、
   lnx（MPL-2.0）、OWASP/arc42（CC BY-SA 4.0）等许可证差异必须核对。
4. L2 标准只有在 `docs/standards/README.md` 登记固定版本/commit、适用范围和验证方式后才被采纳。
5. L3 的 benchmark 不得作为本项目 512 MiB / 1 vCPU 的资源验收证据。
6. 发现 L1 空白时，先写 Proposed ADR 或待决项；不得用 L3/L4 暗中补充。

## Alternatives

| 方案 | 未选原因 |
| :-- | :-- |
| 完全禁止外部参考 | 无法核对 Tantivy 语义，也无法比较产品取舍；成本高于收益 |
| 把参考内容复制进 `docs/` | 许可证、维护和上下文丢失风险；容易变成第二套规范 |
| 把上游 `main` 当标准 | 与发布版分叉，已发生过 Tantivy main 与 0.27.0 不一致的问题 |
| 只保留 Tantivy 一个参考 | 产品/API/安全阶段仍需要 Meilisearch、OWASP、AIP 等输入 |

## Consequences

- 使用参考源前需要固定版本和引用路径，短期比“直接抄”慢。
- AI 不能把 Meilisearch/Quickwit 的架构自动当成项目架构。
- 参考库可以继续扩充，但每增加一个 L2 候选都要登记用途和边界。
- 外部标准的采纳变成可审查的决策，而不是隐式依赖。

## Constraints

- 不得修改 `reference-projects/` 下的上游源码；需要实验时在项目外复制。
- 不得在 `Cargo.toml` 中出现指向 `reference-projects/` 的 path 依赖。
- 不得用参考项目的测试结果替代本项目 `tests/` 和 cgroup 实测。
- 不得把“参考实现这样做”作为跳过 ADR 或契约修订的理由。

## Verification

- `reference-projects/README.md` 记录 27 个仓库的固定点、层级和边界。
- `.gitignore` 忽略 `reference-projects/*`，只保留 provenance README。
- 代码评审检查：`Cargo.toml` 无 path 依赖；CI 不引用 `reference-projects/`。
- 本文与 `docs/standards/README.md` 的层级、冲突规则一致。

## References

- `AGENTS.md`
- `docs/standards/README.md`
- `reference-projects/README.md`
- Tantivy `0.27.0`（commit `67889269`）
