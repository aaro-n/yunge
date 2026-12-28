# ADR-008: 单文件代码规模门禁

- Status: Accepted
- Date: 2026-12-03
- Deciders: 项目维护者
- Supersedes: 无（修订 `blueprints/04 §1` 原先“行数只作提示、不作硬性门槛”的表述）
- Related: `blueprints/04 §1`, `docs/engineering-standards.md`

## Context

`blueprints/04 §1` 原先规定文件行数只作职责拆分提示，不作为硬性质量门槛。实际协作中发现：

- 单个文件过大时，人和 AI 都难以一次读全，工具输出会被截断，容易把部分内容当全文；
- 审查成本和上下文消耗随文件行数快速增长；
- 没有门禁时，膨胀通常发生在职责已经混杂之后，拆分成本更高。

维护者决定引入硬门禁，以“单文件可一次审阅”为工程目标，而不是以覆盖率为目标。

## Decision

采用双阈值：

| 类别 | 告警线 | 硬上限 |
| :-- | :-- | :-- |
| 源码 `src/**/*.rs` | > 400 行 | > 800 行 |
| 测试 `tests/**/*.rs`、`src/tests/**/*.rs` | > 600 行 | > 1200 行 |
| `build.rs`、`benches/**/*.rs`、`examples/**/*.rs` | 按源码 400 | 按源码 800 |

执行方式：

- `scripts/file-size.policy` 是唯一数字来源；
- `build.rs` 编译期检查：超告警打印 `cargo:warning`，超硬上限 `exit(1)`；
- `scripts/check-file-size.sh` 做 CI 快速失败；
- 计数用 `wc -l`，包含注释与空行；
- 例外用文件前 3 行的 `// filesize:allow <理由>`，并登记到 `docs/engineering-standards.md`；
- 本地可用 `TANTIVY_SEARCH_SKIP_SIZE_CHECK=1` 临时绕过，CI 不设置。

## Alternatives

- **只写文档、不落检查器**：拒绝。无法阻止膨胀，也无法给出确定性失败。
- **只做 CI 脚本**：拒绝。本地编译和 `cargo test` 仍会绕过，反馈太晚。
- **只做 `build.rs`**：拒绝。CI 需要不编译就能快速失败。
- **按有效代码行计数**：拒绝。`build.rs` 与 shell 脚本口径难以一致。
- **更低硬上限（如 200/500）**：拒绝。容易诱发过度拆分，借用关系在函数间来回传递。

## Consequences

- 超限文件必须按职责拆分，或走例外登记；不得删测试、删断言或拆出无意义小文件。
- 新增文件默认受检查，`generated/**` 除外。
- `build.rs` 与 shell 脚本必须共用 policy；只改 policy，不同步维护两套数字。
- 门禁只解决“文件过大”，不替代架构审查、测试和资源测量。

## Verification

```text
sh scripts/check-file-size.sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

当前最大文件为 `tests/norm_contract.rs`（246 行），引入门禁不会立即失败。

## References

- `blueprints/04 §1`
- `docs/engineering-standards.md`
- `scripts/file-size.policy`、`build.rs`、`scripts/check-file-size.sh`
