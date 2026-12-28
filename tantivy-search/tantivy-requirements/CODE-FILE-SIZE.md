# 单文件代码规模：父项目基准与 tantivy-search 可选实施方案（Proposal）

> **边界：本文件位于 `tantivy-search/tantivy-requirements/`，只提出建议，不修改
> `tantivy-search/` 现有代码、文档或配置。**
>
> **授权状态（重要）**：`tantivy-search/blueprints/04 §1` 明确“文件行数只作职责拆分提示，
> **不作为硬性质量门槛**”。因此本文件是**可选提案**，不是当前 L1 验收要求；未经 L1/ADR 修订，
> 不得把 400/800 或 400–500 作为 CI 阻断门。
>
> **基准来源（本项目现行实现）**：
> - `scripts/file-size.policy`：唯一数字来源
> - `build.rs`：编译期检查，告警写 `cargo:warning`，超硬上限 `exit(1)`
> - `scripts/check-file-size.sh`：CI / 本地免编译快检
> - `blueprints/00-总览/59-工程标准.md §3`：阈值、理由、例外与拆分维度
>
> **口径说明**：本项目现行基准是 **源码 400 告警 / 800 失败；测试 600 告警 / 1200 失败**。
> 400–500 不是本项目 `scripts/file-size.policy` 里的值；若维护者另有 400–500 的目标，必须先改
> policy 并同步所有读取方，不能只在文档里另写一套。

---

## 0. 结论

如果维护者决定在 tantivy-search 引入单文件规模门禁，建议复制父项目的**机制**，而不是只抄一个数字：

1. 用 `scripts/file-size.policy` 做唯一数字来源。
2. 用 `build.rs` 做编译期双阈值检查：超告警线 `cargo:warning`，超硬上限编译失败。
3. 用 `scripts/check-file-size.sh` 做 CI 快速失败，与 `build.rs` 共用同一份 policy。
4. 例外只能走 `// filesize:allow <理由>`（文件前 3 行）并登记到例外清单。
5. 若采用，日志应内联规则文档路径和 policy 路径，读日志的人/AI 不用猜。
6. 当前 tantivy-search 最大代码文件约 246 行，引入 400/800 不会立刻失败；应先落地门禁，
   再阻止未来膨胀。

---

## 1. 父项目现行基准（参考，不是 tantivy-search L1）

| 类别 | 告警线（`cargo:warning`） | 硬上限（编译失败 / CI 失败） |
| :-- | :-- | :-- |
| 业务源码 `src/**/*.rs`（非测试） | > 400 行 | > 800 行 |
| 测试 `src/tests/**`、`tests/**` | > 600 行 | > 1200 行 |
| 前端 `web/src/**/*.{ts,tsx}`（tantivy-search 当前没有） | > 400 行 | > 800 行 |
| 生成代码 `generated/**`、`.sql` 迁移 | 不检查 | 不检查 |
| `build.rs` | 按源码 400 | 按源码 800 |

**计数口径**：`wc -l`，即数换行符，包含注释与空行。不要用“有效代码行”口径替代，否则
`build.rs` 与 shell 脚本会得出不同结论。

**为什么是 400 / 800**（`59 §3.2`）：

- 400 是“该看一眼设计”的告警信号，不是失败线。
- 800 行 Rust ≈ 9–11k tokens，仍可一次读全；1000 行开始逼近单次读取上限。
- 200 作硬上限会诱发过度拆分，借用关系在函数间传来传去，编译错误激增。
- 5000 行 ≈65k tokens，多数上下文窗口会中途截断，AI 会把半个文件当全文。

> 如果维护者另有 400–500 的目标，应把它写进 policy 并同步检查器；不要把“目标区间”当成
> 另一个独立硬上限，否则 400–800 之间就没有“先告警、后拆分”的缓冲。

---

## 2. tantivy-search 需要新增的文件（建议）

以下文件目前**不存在**于 tantivy-search；本节只给建议内容，不直接写入。

### 2.1 `scripts/file-size.policy`

唯一数字来源，`build.rs` 与 shell 脚本都读它：

```text
# 单文件代码规模阈值（与 wc -l 一致，含注释与空行）
warn_source_lines=400
max_source_lines=800
warn_test_lines=600
max_test_lines=1200
```

### 2.2 `build.rs`

建议从本项目 `build.rs` 裁剪，保留同样语义：

- `POLICY = "scripts/file-size.policy"`，文件缺失或格式异常时回落到默认 400/800/600/1200。
- 扫描 `src/**/*.rs`、`tests/**/*.rs`，并把 `build.rs` 自身加入检查。
- `tests/**` 与 `src/tests/**` 使用测试阈值；其余 `.rs` 使用源码阈值。
- `generated/**` 跳过；文件前 3 行含 `filesize:allow` 跳过。
- 行数用 `content.bytes().filter(|b| *b == b'\n').count()`，与 `wc -l` 一致。
- 超硬上限打印文件、实际行数、上限、规则文档路径、policy 路径，然后 `exit(1)`。
- `cargo:rerun-if-changed=src`、`tests`、`scripts/file-size.policy`。
- 应急绕过变量建议命名为 `TANTIVY_SEARCH_SKIP_SIZE_CHECK`，并声明
  `cargo:rerun-if-env-changed`；否则一次绕过会被 cargo 缓存成“永久通过”。

关键逻辑示意（不是要求逐字复制）：

```rust
const POLICY: &str = "scripts/file-size.policy";
// 建议路径；tantivy-search 也可指向自己的规范文件，或引用本文
const DOC: &str = "docs/engineering-standards.md";

let (warn, max) = if path.starts_with("tests/") || path.starts_with("src/tests/") {
    (limits.warn_test, limits.max_test)
} else {
    (limits.warn_source, limits.max_source)
};
if lines > max {
    offenders.push((lines, max, path));
} else if lines > warn {
    warnings.push((lines, warn, path));
}
```

### 2.3 `scripts/check-file-size.sh`

与 `build.rs` 共用 policy，作为 CI 的快速失败层：

- `set -e`，`cd "$(dirname "$0")/.."`。
- 先给默认值 400/800/600/1200，再 `source scripts/file-size.policy` 覆盖。
- `find src tests -type f -name '*.rs'`，并把 `build.rs` 加入列表。
- `tests/*` 与 `src/tests/*` 使用测试阈值；其余使用源码阈值。
- `generated/*` 与 `*/generated/*` 跳过；前 3 行含 `filesize:allow` 跳过。
- 超硬上限输出 `✗ 行数 (硬上限 N) 文件`，并 `exit 1`；超告警线输出 `⚠` 但不阻断。
- 成功输出当前生效阈值，便于确认 policy 是否被读到。

### 2.4 例外登记

- 文件前 3 行写 `// filesize:allow <理由>`。
- 采用时，例外应同时满足：职责单一、PR 说明为什么不可拆、登记到例外清单。
- 例外清单建议放在 `docs/engineering-standards.md §10`（tantivy-search 需要新建该文档，
  或采纳本文件作为规则来源）。
- **不得**用 `filesize:allow` 掩盖职责混杂；判断标准始终是单一职责，行数只是信号。
- 应急绕过只用于本地排障，不用于 CI；CI 不应设置跳过变量。

### 2.5 日志与规则文档

若采用，告警/错误应直接带出：

- 规则文档路径，例如 `docs/engineering-standards.md §3`
- 阈值文件路径，例如 `scripts/file-size.policy`
- 当前生效数字与拆分建议（按职责，不按行数硬切）

这样读日志的人/AI 不需要猜“400 还是 800、去哪个文件看规则”。

### 2.6 CI 顺序

建议在 CI 中先跑快速检查，再编译：

```text
bash scripts/check-file-size.sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`build.rs` 是第二道门：即使 CI 漏跑脚本，`cargo build/test/check` 也会在超硬上限时失败。

---

## 3. 若获批准后的落地步骤

1. **先落 policy**：新增 `scripts/file-size.policy`，写入 400/800/600/1200。
2. **再落脚本**：新增 `scripts/check-file-size.sh`，本地跑一次，确认当前没有超限文件。
3. **再落 build.rs**：加入编译期检查；跑 `cargo check`、`cargo test`，确认没有误报。
4. **接入 CI**：把 `check-file-size.sh` 放在 build 之前；失败即阻断。
5. **建例外清单**：在规则文档中增加 §10 表格；没有登记就不算完成豁免。
6. **PR 审查**：新增超限文件必须说明拆分思路；不允许“先合并、以后再说”。

**迁移注意**：

- 当前 tantivy-search 最大文件约 246 行（`tests/norm_contract.rs`），引入门禁不会立刻失败。
- 现有测试在顶层 `tests/`，不在 `src/tests/`；检查脚本和 `build.rs` 必须同时覆盖两处。
- `tests/fixtures/**`、`reference-projects/**`、`target/**` 不是代码输入，检查时跳过。
- 未来若增加 `benches/**/*.rs`、`web/**`，先明确用源码还是测试阈值，再写进 policy/脚本；
  不要默认漏检。

---

## 4. 与 `TANTIVY-REQUIREMENTS.md` 的对应

- `TANTIVY-REQUIREMENTS.md §0` 结论第 7 条：L1 明确行数不是硬性质量门槛。
- `TANTIVY-REQUIREMENTS.md §2.1` 单文件表：L1 未规定硬上限；父项目 400/800 仅为参考。
- `TANTIVY-REQUIREMENTS.md §9`：指向本文件，说明这是可选提案。
- `TANTIVY-REQUIREMENTS.md §11 TNT-CODE-001`：标记为提案，不是 L1 门。
- `TANTIVY-REQUIREMENTS.md §12 TQ-5`：是否修改 L1/ADR 后再引入 400/800 policy。

---

## 5. 不要做

- 不要把 400/800 或 400–500 直接当成 `tantivy-search` 的 L1 硬规则；`04 §1` 明确行数只是
  职责拆分提示。
- 不要只写文档、不落 policy/脚本/`build.rs` 三件套，却声称已经有门禁。
- 不要用删除测试、删断言、拆出无意义小文件来“过线”。
- 不要用 `filesize:allow` 掩盖职责混杂。
- 不要让 `build.rs` 与 shell 脚本各自维护一套数字；只改 policy。
- 不要依赖增量构建的 `cargo:warning` 作为唯一提醒；需要复查时跑脚本。
- 不要把父项目 `scripts/file-size.policy` 直接复制成 `tantivy-search` 契约而不改 L1/ADR。
