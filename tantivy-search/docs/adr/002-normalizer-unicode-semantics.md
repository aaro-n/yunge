# ADR-002: Normalizer 小写语义与 Unicode 数据 pinning

- Status: Accepted
- Date: 2026-12-02
- Deciders: 项目维护者
- Supersedes: 无
- Related: `blueprints/01 §3.1`, `blueprints/06 §4.1`

## Context

`nfc-v1` 的步骤 5 原文是“Unicode 默认小写映射（非 full case folding）”，但没有说明：

- 是逐个 Unicode scalar 映射，还是对整个字符串做上下文相关映射；
- 是否应用 Greek Final_Sigma（`Σ` 在词尾变 `ς`）；
- 是否允许一对多展开；
- 展开后 scalar 数变化如何影响 query/chunk 上限。

这个歧义会直接影响子串语义。例如：

- `normalize("ΟΣ")`：per-scalar 得到 `οσ`；string-level 在词尾得到 `ος`。
- `normalize("ΟΣΑ")`：两者都得到 `οσα`。
- 如果查询是 `ΟΣ`（作为 `ΟΣΑ` 的前缀子串），string-level 会得到 `ος`，而正文是 `οσα`，
  导致字面前缀无法匹配。子串搜索不能接受这种上下文相关结果。

同时，Unicode 数据来源也必须固定。实测：

| 来源 | 版本 |
| :-- | :-- |
| `rustc 1.96.1` 的 `char::UNICODE_VERSION` | `(17, 0, 0)` |
| `unicode-normalization 0.1.25` 的 `UNICODE_VERSION` | `(17, 0, 0)` |
| `unicode-normalization 0.1.26` 的 `UNICODE_VERSION` | `(18, 0, 0)` |

如果 NFC 用 0.1.26、lowercase 用 rustc，就会混用 Unicode 18 和 17，边界码点可能不一致。

## Decision

### 1. `nfc-v1` 的小写语义

步骤 5 定义为 **per-scalar default lowercase**：

- 对每个 Unicode scalar 独立应用 Unicode 默认小写映射；
- 允许一对多展开（例如 `İ` → `i` + U+0307）；
- 不应用 `SpecialCasing.txt` 中依赖上下文的 `Final_Sigma` 条件规则；
- 不做 full case folding；
- 不做 locale-specific 映射（例如土耳其语 `I` → `ı` 不启用）。

契约表述：

> 对每个 Unicode scalar 独立应用 Unicode 默认小写映射（含一对多展开），
> 跳过依赖上下文的 `Final_Sigma` 条件规则；不做 full case folding，
> 不做 locale-specific 映射。

### 2. Unicode 数据 pinning

- 语义验收的硬约束是 **`char::UNICODE_VERSION == (17, 0, 0)`**。CI 固定 Rust 1.96.1；
  本地 `rust-toolchain.toml` 使用 `stable`（当前 1.96.1）以避免强制下载独立工具链，
  `NORM-021` 会拒绝任何 Unicode 版本漂移。
- NFC 依赖固定为 **`unicode-normalization = "=0.1.25"`**，其
  `UNICODE_VERSION == (17, 0, 0)`。
- `NORM-021` 断言 `char::UNICODE_VERSION == unicode_normalization::UNICODE_VERSION == (17, 0, 0)`。
  任一不匹配即视为语义不兼容，测试失败；不得静默放行。
- 新增公开常量：
  - `LOWERCASE_SEMANTICS = "scalar-default-v1"`
  - `normalizer::UNICODE_VERSION = (17, 0, 0)`

### 3. Manifest 字段

索引 manifest 必须分别记录，而不是只写一个 `unicode_data_version`：

```text
normalizer_version      = nfc-v1
lowercase_semantics     = scalar-default-v1
nfc_data_version        = 17.0.0
case_data_version       = 17.0.0
unicode_data_fingerprint= <NFC 表 + lowercase 数据来源的复合指纹>
rustc_version           = 1.96.1
```

`unicode_data_version` 可以保留为复合展示字段，但**不能**代替上述分项。

### 4. 展开与上限

- chunk 上限按 `content_nfc` 输入计（`≤1024 scalar / 8192 bytes`）。
- `content_norm` 可以因一对多小写而超过 1024 scalar。例如 1024 个 `İ` 展开为 2048 scalar、
  3072 bytes。索引实现必须接受这一展开，并在资源测试中计入。
- 查询上限按**归一化后**的 scalar 计（`≤64`）。64 个 `İ` 展开为 128 scalar，必须返回
  `query_too_long`。
- 不因为展开而回退到 NFKC 或截断；超限是显式错误。

### 5. 未来的 σ/ς 等价

如果未来需要让 `σ` 和 `ς` 在搜索中等价，增加一个**显式的 `ς` → `σ` 折叠步骤**：

- 它是上下文无关的，仍然适合 chunk 和子串；
- 会改变 `nfc-v1` 的输出，必须升级 normalizer 版本（例如 `nfc-v2`）并重建索引；
- 不能通过改成 string-level lowercase 来实现。

## Alternatives

| 方案 | 未选原因 |
| :-- | :-- |
| String-level default lowercase（含 Final_Sigma） | 破坏子串组合性：`ΟΣ` 与 `ΟΣΑ` 的前缀关系会因词尾规则失配；依赖词边界，而 chunk 没有词边界契约 |
| 使用 ICU4X 做 string-level casing | 若选 string-level，ICU4X 是候选；但本项目选 per-scalar，`char::to_lowercase` 已足够；ICU4X 的体积/编译成本需另测 |
| NFC 用 0.1.26（Unicode 18）+ lowercase 用 rustc（17） | 混用 Unicode 数据版本；边界码点可能不一致 |
| 全量 full case folding | 违反 `01 §3.1` 的“非 full case folding”；会改变 `ß`、`ς` 等语义 |
| vendored/generated Unicode 表 | 可获得完全 hermetic 的构建；但维护成本高，P0 不需要，保留为 future |

## Consequences

- `ΟΣ` 规范化为 `οσ`；`ς` 保持 `ς`。查询 `ος` 不会自动匹配 `ΟΣ`，除非未来启用显式折叠。
- 语义构建必须使用 Unicode 17.0.0 的工具链（当前 Rust 1.96.1）。用其他 rustc 构建时，
  `NORM-021` 会失败，避免静默漂移。
- MSRV 仍为 1.91（语法/API 下限），但 **语义验收**要求 Unicode 17.0.0；MSRV 构建只做编译检查。
- 一对多展开会使 `content_norm` 超过输入 chunk 上限；索引和资源测试必须覆盖。
- 未固定版本前不得声称跨 Rust/依赖版本逐字节兼容。

## Constraints

- 不得改用 NFKC/NFKD 或 full case folding。
- 不得引入上下文相关小写或 locale-specific 小写。
- 不得在未升级 normalizer 版本、未重建索引的情况下修改 Unicode 数据版本。
- 不得删除 `NORM-021` 或 207 向量断言来“修绿”。
- 新增 Unicode 相关依赖必须先评估许可证、MSRV、UCD 版本、二进制体积和运行内存。

## Verification

| 测试 | 断言 |
| :-- | :-- |
| `NORM-015` | `Σ`→`σ`、`ΟΣ`→`οσ`、`ΟΣΑ` 包含 `οσ`；不产生 `ς` |
| `NORM-016` | `İ`→`i`+U+0307（2 scalar）；`ẞ`→`ß` |
| `NORM-017` | `I`+U+0307 与 `İ` 均归一为 `i`+U+0307 |
| `NORM-018` | NBSP/OGHAM/EN QUAD/NEL 等折叠为 ASCII 空格；U+200B/U+FEFF 保留 |
| `NORM-019` | 64 个 `İ` 展开为 128 scalar；1024 个 `İ` 的 `content_norm` 为 2048 scalar |
| `NORM-020` | 半角片假名全表映射；`ｶﾞ`→`ガ`、`ｳﾞ`→`ヴ`、`ﾊﾟ`→`パ`；无残留 U+FF61–FF9F |
| `NORM-021` | `char::UNICODE_VERSION == unicode_normalization::UNICODE_VERSION == (17,0,0)` |
| `NORM-022` | 64-scalar 子串跨 chunk 边界仍可规范化并召回 |

命令：

```text
cargo test --test norm_contract -- --skip norm_012
cargo test --test tok_positions
cargo test --test oracle_selfcheck --test chunker_selfcheck --test corpus_determinism
```

`NORM-012`（207 条批准向量）仍被 `blueprints/06 §2 D1` 的 fixture 抽取阻塞；
fixture 未批准前不得编造或宣称语义验收闭合。

## References

- `blueprints/01 §3.1`、`blueprints/03 §2.1`、`blueprints/06 §4.1`
- Unicode UAX #15（NFC）
- Unicode `SpecialCasing.txt`（Final_Sigma 条件规则，未采用）
- `unicode-normalization 0.1.25`（Unicode 17.0.0）
- Rust `char::UNICODE_VERSION`（1.96.1 = 17.0.0）
