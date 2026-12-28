# 工程规范

> **状态：Accepted，2026-12-03。** 本文件的规则由 `blueprints/04 §1` 和
> `docs/adr/008-file-size-gate.md` 确立；实现和 CI 必须遵守。数值的唯一来源是
> [`scripts/file-size.policy`](../scripts/file-size.policy)。

## 1. 单文件代码规模

| 类别 | 告警线（`cargo:warning` / `⚠`） | 硬上限（编译失败 / CI 失败） |
| :-- | :-- | :-- |
| 业务源码 `src/**/*.rs`（非测试） | > 400 行 | > 800 行 |
| 测试 `tests/**/*.rs`、`src/tests/**/*.rs` | > 600 行 | > 1200 行 |
| `build.rs`、`benches/**/*.rs`、`examples/**/*.rs` | 按源码 400 | 按源码 800 |
| 生成代码 `generated/**` | 不检查 | 不检查 |

计数口径是 `wc -l`：统计换行符字节，包含注释与空行。不要用“有效代码行”替代，否则
`build.rs`、shell 脚本和 CI 会得出不同结论。

为什么设门：

- 单个文件过大时，人和 AI 都难以一次读全、容易把截断内容当全文，浪费上下文和审查时间；
- 400 行是“该看一眼职责是否混杂”的告警，不是失败线；
- 800 行仍可一次审阅；超过后优先按职责拆分，而不是按行数硬切；
- 200 行之类的硬上限会诱发过度拆分，让借用关系在函数间来回传递。

## 2. 执行方式

| 层 | 文件 | 行为 |
| :-- | :-- | :-- |
| 编译期 | `build.rs` | 扫描 `src/**/*.rs`、`tests/**/*.rs` 和自身；超告警线打印 `cargo:warning`，超硬上限 `exit(1)` |
| CI / 本地快检 | `scripts/check-file-size.sh` | 与 `build.rs` 共用 `scripts/file-size.policy`；超硬上限 `exit 1` |
| 数字来源 | `scripts/file-size.policy` | 唯一阈值来源；只改这里，不改检查器里的默认值 |

CI 顺序：

```text
sh scripts/check-file-size.sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`build.rs` 是第二道门：即使 CI 漏跑脚本，`cargo build/test/check` 也会在超硬上限时失败。
本地排障可用 `TANTIVY_SEARCH_SKIP_SIZE_CHECK=1` 临时绕过；CI 不应设置该变量。

## 3. 例外登记

例外必须同时满足：

1. 文件前 3 行有 `// filesize:allow <理由>`；
2. PR 说明为什么不能按职责拆分；
3. 在下表登记，且理由是可复核的职责边界，而不是“先合并、以后再说”。

例外不是掩盖职责混杂的工具；判断标准始终是单一职责，行数只是信号。

| 文件 | 行数 | `filesize:allow` 理由 | 复核人/日期 |
| :-- | :-- | :-- | :-- |
| （当前为空） | — | — | — |

## 4. 相关文档

- `blueprints/04 §1`：实施规范与门禁来源。
- `docs/adr/008-file-size-gate.md`：引入本门禁的决策记录。
- `scripts/file-size.policy`、`build.rs`、`scripts/check-file-size.sh`：执行三件套。
