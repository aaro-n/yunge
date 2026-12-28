# ADR-009: 提前引入服务壳基座（S1-C）

- Status: Accepted
- Date: 2026-12-03
- Deciders: 项目维护者
- Supersedes: 无；修订 `blueprints/04 §2` 的切片顺序，新增 S1-C
- Related: `blueprints/03 §1`、`blueprints/04 §2`、`docs/standards/reference-intake.md`、ADR-004、ADR-005

## Context

`blueprints/04 §2` 原先把 HTTP、认证和持久任务全部放在 S2，前提是 S1 kill-gate 通过。
实际协作中出现了两类成本：

- 如果外围设施全部等 S2，AI 在 S2 会同时面对框架选型、模块边界、错误体、配置、日志和
  业务端点，容易自行发明结构或手写脆弱逻辑；
- 会话中的框架建议属于 L4 假设，但其中 Axum/Tokio/Tower/Clap/tracing 等成熟库可以先用
  小切片固化边界，不需要等核心 kill-gate 完成。

维护者要求提前引入外围框架与库，避免“自己摸索”。这不改变搜索引擎核心的验收顺序，也不
允许用未实测的框架假设替代 512 MiB kill-gate。

## Decision

新增 **S1-C：服务壳基座**，可在 S1-A 继续进行的同时落地。范围仅限外围基座：

- **HTTP**：Axum `0.8.x`；Tower `0.5.x`；Tower-HTTP `0.7.x`。
- **运行时**：Tokio `1.x`；默认 1 个 worker thread，可配置，但不得无依据提高。
- **CLI**：Clap `4.x`；S1-C 只实现 `serve` 与 `version`。
- **配置**：Serde + TOML；未知字段必须导致启动失败。
- **错误**：Thiserror 定义内部错误；`problem_details 0.11.x` 输出 RFC 9457
  `application/problem+json`，保留稳定 `code` 与 `request_id`。
- **可观测性**：`tracing` + `tracing-subscriber`；日志不输出正文、原始 query 或凭证。
- **模块边界**：单 crate，新增 `src/server/`；不拆多个 crate（沿用 D6 暂缓结论）。
- **端点**：仅 `GET /health/live`、`GET /health/ready`、`GET /version`。
  `ready` 在索引生命周期落地前必须 fail closed（503 `index_not_ready`）。
- **契约**：`docs/openapi.yaml` 先描述这三个端点；完整 OpenAPI 工具链仍由 D5 决定。

S2 的业务端点、认证、持久任务队列和写入路径**仍然在 S1 kill-gate 通过后**实施。S1-C 只
证明框架边界可编译、可测试、可测量，不证明产品可用。

## Alternatives

- **Loco 作为应用骨架**：拒绝。默认耦合 SeaORM/Redis，和“不依赖外部数据库、单 binary”
  冲突，且版本迭代快，AI 容易写错。
- **Poem / Dropshot / Actix**：暂缓。作为 S2 HTTP 框架 ADR 的候选；S1-C 先用 Axum，
  因为它与 Tower 生态和现有 L3 参考一致。
- **继续手写 HTTP/CLI/日志/错误**：拒绝。正是本次要消除的“自己摸索”。
- **继续等 S2 再引入**：拒绝。维护者明确要求提前，且框架边界可以与核心 kill-gate 并行。
- **同时引入 SQLite/Apalis 任务队列**：暂缓。任务事务语义（`03 §1.1`）尚未定稿，
  先不把存储选型与 HTTP 基座绑死；S1-D 单独决策。

## Consequences

- 依赖数量增加：2026-12-03 `cargo check` 首次锁定新增 58 个包（含 Tokio/Hyper/Axum/
  Tower/Clap/Tracing/TOML/Problem Details）；清理未用 feature 后，正常依赖树共
  202 个唯一包（含 Tantivy 原有依赖）。
- 必须记录 release 二进制体积、空闲 RSS、编译时间；超过预算时回退或替换组件。
- HTTP handler 仍然不能直接调用 Tantivy；写入/搜索仍走 S2 的 service 边界。
- CI 增加 `http_shell` 契约测试；原有 harness 测试和文件规模门禁不变。
- `ready` 默认 503 是有意的 fail-closed 行为，不是缺陷。

## Constraints

- 不因引入框架而改变 `book-substring-v1` 的 schema、normalizer、tokenizer、候选召回或
  10k 截断语义。
- 不在 HTTP handler 中创建 `IndexWriter`、持有 reader 或执行阻塞 Tantivy 调用。
- 不引入无界队列、无界并发或未测量的 worker/thread 数值。
- 不把 `main` 分支参考源码变成 path 依赖或 workspace member。
- 不得声称 S1-C 通过等于生产准入；S1 kill-gate 和 S2–S4 仍是阻塞项。

## Verification

```text
cargo check
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --test oracle_selfcheck --test chunker_selfcheck \
  --test corpus_determinism --test http_shell
sh scripts/check-file-size.sh
cargo build --release
```

2026-12-03 实测：

- `cargo check`：通过，新增 58 个包。
- `cargo fmt --all -- --check`：通过。
- `cargo clippy --all-targets -- -D warnings`：通过。
- `http_shell`：4/4 通过；harness：12/12 通过。
- `sh scripts/check-file-size.sh`：通过。
- release 二进制体积与空闲 RSS：见下方“资源记录”。

资源记录（2026-12-03 实测，shell-only，无索引加载）：

| 项 | 值 |
| :-- | :-- |
| release 二进制 | 5.2 MB |
| 空闲 RSS | 4,896 KB（约 4.8 MiB） |
| 空闲 VSZ | 75,092 KB（约 73.3 MiB） |
| `cargo build --release` 耗时 | 2m 00s |
| 测量命令 | `sh scripts/measure-shell-rss.sh` |

这些数字不是 S1 kill-gate 证据：没有加载索引、没有执行查询、没有 writer/merge。它们只说明
S1-C 外壳本身没有突破 512 MiB 预算的大头。

## References

- `blueprints/03 §1`（单 binary + library、HTTP 框架锁定条件）
- `blueprints/03 §1.1`（单 writer、任务事务、重启恢复）
- `blueprints/04 §2`（S1-A/S1-B/S1-C/S2 切片）
- `docs/standards/reference-intake.md`（RI-1、RI-6）
- `docs/openapi.yaml`
- Axum 0.8.9、Tokio 1.54.1、Tower 0.5.3、Tower-HTTP 0.7.1、Clap 4.6.10、
  Problem Details 0.11.0、Thiserror 2.0.21（2026-12-03 `cargo check` 锁定）
