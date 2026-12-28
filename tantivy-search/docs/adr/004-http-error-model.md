# ADR-004: HTTP 错误模型（RFC 9457 超集）

- Status: Accepted
- Date: 2026-12-03
- Deciders: 项目维护者
- Supersedes: 无；把 `docs/standards/README.md §3 #4` 的 Proposal 落为 S1-C 实现约束
- Related: `blueprints/01 §6`、`blueprints/03 §4`、`docs/openapi.yaml`、ADR-009

## Context

S1-C 需要统一的 HTTP 错误体，避免每个 handler 自拼 JSON。蓝图要求至少包含稳定 `code`、
安全 `message` 和关联 ID；`docs/standards/README.md` 已把 RFC 9457 登记为候选，但当时
仍未决定是否采用。维护者要求提前落地外围框架，错误体是其中不可回避的一部分。

## Decision

采用 RFC 9457 Problem Details，并在其扩展字段中保留本项目契约：

- `Content-Type: application/problem+json`。
- 标准字段：`type`（可省略，等价 `about:blank`）、`title`、`status`、`detail`、
  `instance`（可省略）。
- 扩展字段：
  - `code`：稳定错误码，客户端只依赖它做分支；
  - `request_id`：日志/支持关联 ID，不作为鉴权或业务主键。
- S1-C 已实现的 shell 错误码：`not_found`、`index_not_ready`、`internal`。
- 5xx 的 `detail` 只给安全描述；内部原因、堆栈、正文、原始 query、凭证只进脱敏日志。
- S2 业务错误码仍以 `blueprints/01 §6` 为准；新增或改名必须先更新契约/ADR，不能只在
  代码里加字符串。

## Alternatives

- **自定义 JSON 错误体**：拒绝。缺少标准语义，客户端和网关要单独适配。
- **纯文本/空 body**：拒绝。无法稳定区分错误类别。
- **RFC 7807 旧版**：拒绝。RFC 9457 已取代，且语义兼容。
- **不返回 `request_id`**：拒绝。排障时无法把响应与日志关联。

## Consequences

- 客户端必须按 `application/problem+json` 解析；切换旧格式需要版本化。
- `code` 成为稳定契约，改名属于破坏性变更。
- `docs/openapi.yaml` 必须同步更新 `Problem` schema。
- `problem_details` crate 只负责信封；业务错误码映射仍由项目维护。

## Constraints

- 不得在错误响应中输出正文、原始 query、API key、认证头或内部堆栈。
- 不得用 HTTP 状态码替代 `code`；两者都要有。
- 不得为单个 handler 发明不同的错误信封。
- S2 业务错误码不得绕过 `blueprints/01 §6` 直接新增。

## Verification

```text
cargo test --test http_shell
```

覆盖：

- `GET /health/ready` → 503、`application/problem+json`、`code=index_not_ready`、
  存在 `request_id`；
- 未知路由 → 404、`code=not_found`、存在 `request_id`。

## References

- `blueprints/01 §6`（稳定错误码）
- `blueprints/03 §4`（认证、隔离与失败语义）
- `docs/openapi.yaml`（`Problem` schema）
- `docs/standards/README.md §3 #4`、§8 D2
- `tests/http_shell.rs`
