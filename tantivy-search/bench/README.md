# bench — 资源门槛测量

本目录只放**测量协议入口与原始结果**。协议全文见 `blueprints/06 §7`；硬门槛见 `blueprints/01 §7` 与 `blueprints/04 §4`。

## 现在有什么

- `results/`：原始测量数据，一个场景一个 JSON，文件名 `<UTC 时间>-<场景>.json`。
- `scripts/res-gate.sh`：L5 preflight。它只证明"这台机器能不能产出可信数字"，不产出数字；测量 harness 随 S1-A 落地。

## 硬性要求（不要绕过）

1. **只在 Linux cgroup v2 上跑**：`memory.max=536870912`、`memory.swap.max=0`、`cpu.max=100000 100000`。Windows 开发机、GitHub 托管 runner 的结论一律无效。
2. **D2 预算**：`memory.peak ≤ 448 MiB`（512 MiB 的 12.5% 余量），全库 10 并发 P95 ≤300 ms。
3. **记录元数据**：commit、rustc、Tantivy、Unicode 数据版本、CPU 型号、cgroup 上限、数据集 SHA-256、索引配置、并发、冷热状态、runbook 版本。
4. **不许挑选**：失败场景的原始数据也保留；不删不利结果，不重跑直到好看。
5. **不许改门槛**：不通过就停在 PoC 并记录 blocker，不得抬高 512 MiB 或依赖 swap（`blueprints/04:41`）。

## 结果 JSON 的最小字段

```json
{
  "scenario": "s1a_core_build_100k",
  "commit": "<sha>",
  "rustc": "<version>",
  "tantivy": "0.27.0",
  "unicode_data_version": "<pinned>",
  "cpu_model": "<model>",
  "cgroup": { "memory_max": 536870912, "swap_max": 0, "cpu_max": "100000 100000" },
  "dataset_sha256": "<hex>",
  "index_config": { "profile_id": "book-substring-v1", "chunk_scalars": 1024, "overlap": 63 },
  "concurrency": 1,
  "cache_state": "cold",
  "runs": [{ "memory_peak": 0, "memory_anon": 0, "memory_file": 0, "rss": 0, "cpu_seconds": 0, "index_bytes": 0, "latency_ms": { "p50": 0, "p95": 0, "p99": 0 } }],
  "gate": { "res_008_margin_ok": false, "res_009_p95_ok": false }
}
```

`gate` 字段必须由测量工具计算并写入，不能事后手填。
