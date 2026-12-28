# tests/fixtures — 批准的静态测试数据

**当前状态：`pending`。S1 语义验收处于阻塞状态。** 这里是设计状态，不是故障。

## 为什么是空的

`blueprints/04:30` 和 `04:83` 规定：207 条 normalizer vectors 与 query corpus 必须以**已批准、可追溯的静态 fixture** 进入本目录；**fixture 未提供时不得编造，S1 阻塞**。

`blueprints/06 §2 D1` 已记录维护者授权：一次性抽取来源项目中的向量数据，只抽数据，不抽代码。抽取尚未执行。

## 抽取时必须做的事

1. 只提交数据文件，不得包含来源项目 Rust 代码、数据库 schema、正文、密钥或个人数据。
2. 每个文件进 `manifest.json` 的 `files`，填写：
   - `present: true`
   - `sha256`：文件字节的 SHA-256（小写十六进制）
   - `count`：有效行数（JSONL 非空行）
3. 把顶层 `status` 改为 `"approved"`。
4. 把 `unicode_data_version` 填成 S0 锁定的 Unicode 数据版本（不能留空）。
5. 校验：`cargo test --test fixture_gate` 必须转绿。

## 文件格式

`normalizer/vectors.jsonl` — 每行一个向量：

```json
{"id":"nfc-001","input":"e\u0301","expected":"é","anchor":"01 §3.1","note":"NFC 合成"}
```

`query/corpus.jsonl` — 每行一个查询案例：

```json
{"id":"q-001","query":"长江","scope":"owner","note":"CJK 2-scalar"}
```

## 纪律

- **不要**为了让测试变绿而伪造向量。测试红着是可操作的阻塞信号；伪造是静默的契约破坏。
- **不要**用 `#[ignore]` 或 CI `--skip` 隐藏缺失。fail-loud 是设计要求（`blueprints/06 §5`）。
- 抽取完成前，`NORM-012` 与 `REC-001` 只能标 `Implemented`（红），不得标 `Tested`/`Verified`。
