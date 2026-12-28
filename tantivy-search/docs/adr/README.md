# Architecture Decision Records

每个 ADR 只记录一个决策。状态：

- **Proposed**：已提出，尚未成为实现约束；可修改。
- **Accepted**：已批准；实现必须遵守，变更需新 ADR 取代。
- **Superseded**：已被新 ADR 取代；正文不删除。
- **Rejected**：明确不采纳；保留原因和替代方案。

| ADR | 内容 | 状态 | 时机 |
| :-- | :-- | :-- | :-- |
| [001](001-reference-governance.md) | 外部参考源分级与治理 | Accepted | 现在 |
| [002](002-normalizer-unicode-semantics.md) | Normalizer 小写语义与 Unicode 数据 pinning | Accepted | 现在 |
| 003 | 多轴版本管理与索引迁移原则 | Proposed | S1 完成前 |
| [004](004-http-error-model.md) | HTTP 错误模型（RFC 9457 超集） | Accepted | 2026-12-03 |
| 005 | 请求幂等与 task store 事务 | Proposed | S2 前 |
| 006 | Cursor 快照一致性、签名与轮换 | Proposed | S3 前 |
| [007](007-index-directory-layout.md) | 索引目录与 generation 隔离 | Accepted | 2026-12-03 |
| [008](008-file-size-gate.md) | 单文件代码规模门禁 | Accepted | 2026-12-03 |
| [009](009-bring-forward-service-shell.md) | 提前引入服务壳基座（S1-C） | Accepted | 2026-12-03 |

## 模板

```markdown
# ADR-NNN: 标题

- Status: Proposed | Accepted | Superseded by ADR-NNN | Rejected
- Date: YYYY-MM-DD
- Deciders: ...
- Supersedes: ...

## Context

为什么必须做这个决定？有哪些约束和证据？

## Decision

决定是什么？必须具体到可实现、可测试。

## Alternatives

考虑过哪些方案？为什么没选？

## Consequences

好处、成本、副作用、不可逆影响。

## Constraints

以后哪些设计不能违反？

## Verification

用什么测试、命令或测量证明实施正确？

## References

契约章节、标准、固定 commit 的参考源。
```
