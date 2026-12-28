# 75 — ParadeDB `pg_search` 512 MB 专项验证（2026-12-01）

> **状态**：实验记录（PoC）。**不改变** `55` D-21 对 ParadeDB AGPL-3.0 的排除，也不改变 `71` S-A/S-03；只记录“如果接受许可，Tantivy 插件路线是否可行”的实测。
> **代码与结果**：`scripts/search-poc/db-modes/paradedb_validate.py`、`scripts/search-poc/db-modes/results-limited/paradedb-512/`
> **镜像**：`paradedb/paradedb:0.27.1-pg16`（PostgreSQL 16.16，`pg_search` 0.27.1，Tantivy 索引）
> **资源**：`--cpus=1 --memory=512m --memory-swap=512m`；容器内 PG 参数 `shared_buffers=96MB`、`work_mem=4MB`、`maintenance_work_mem=32MB`、`max_parallel_maintenance_workers=0`
> **语料**：s2 = 500 本 × 200 = **100,000 chunk**（合成）；复用同一套 18 条查询、`nfc-v1` 与朴素子串真值。

---

## 1. 结论

1. **语义成立**：`content_uni = pdb.ngram(1,1,positions=true)` + `content_bi = pdb.ngram(2,2,positions=true)`，查询用 `###`，18/18 与真值完全一致；连续子串、1 字、拉丁子串、符号/空白都通过。
2. **确实是“Tantivy + 现成 PG 外壳”**：Tantivy 索引在 PG 进程内，协议/TLS/认证/分页/备份/ACL 全部复用 PG，没有独立搜索服务。
3. **512 MB 能构建，但没有余量**：COPY 13.31 s + 列填充 8.83 s + 建索引 **57.4 s**；索引 **338 MB**，表+索引 **825 MB**；cgroup peak **512.0 MB**，OOM 0，但恰好顶到上限。
4. **单线程查询优于 PGroonga，仍慢于 Tantivy**：18 条全库中位 **94.2 ms**，`的` **152.0 ms**，单本 **1.81 ms**；Tantivy N2 为 **5.28 / 0.32 ms**，PGroonga 为 203.9 / 16.4 ms。
5. **10 并发不达标，但没有 OOM**：全量结果 10 并发 P95 **1.895 s**；`LIMIT 10000` 后 **600 ms**。对比 Tantivy N2 493 ms、PGroonga 4.3 s、Groonga 1.50 s。
6. **许可仍是硬阻塞**：ParadeDB Community 是 **AGPL-3.0**，`55` D-21 已排除；本轮只证明技术可行，不改变许可决策。

---

## 2. 实现方式

```sql
CREATE INDEX idx_chunks_paradedb ON document_chunks
USING paradedb (
  chunk_id,
  user_id,
  document_id,
  library_id,
  (content_norm::pdb.ngram(2,2,'positions=true','alias=content_bi')),
  (content_norm::pdb.ngram(1,1,'positions=true','alias=content_uni'))
);
```

查询：

```sql
-- 1 字
SELECT chunk_id FROM document_chunks
WHERE content_norm::pdb.alias('content_uni') ### '的'
  AND user_id = 0;

-- ≥2 字
SELECT chunk_id FROM document_chunks
WHERE content_norm::pdb.alias('content_bi') ### '索引'
  AND document_id = 123;
```

- `ngram(min=max, positions=true)` 保留位置；
- `###` 是 phrase，按位置做连续子串；
- `pdb.alias(...)` 选择 1-gram 或 2-gram 字段；
- `document_id`/`library_id`/`user_id` 作为索引字段，用于范围过滤；
- `collection_ids` 用 SQL `&&` 过滤，未作为 pg_search 字段。

---

## 3. 加载与查询

| 指标 | 值 |
| :-- | --: |
| chunks / docs | 100,000 / 500 |
| COPY 加载 | **13.31 s** |
| 加 user/library/collection 列 | **8.83 s** |
| 建 `pg_search` 索引 | **57.4 s** |
| 索引体积 | **338 MB** |
| 表 + 索引 | **825 MB** |
| 数据库目录 | **872 MB** |
| 精确查询 | **18/18** |
| 召回 / 精确率 | **1.0 / 1.0** |
| 全库 18 条中位 | **94.2 ms** |
| `的`（86,798 命中） | **152.0 ms** |
| 单本 p50 | **1.81 ms** |
| 单本召回 | **1.0** |
| 加载+构建 cgroup peak | **512.0 MB**，OOM 0 |
| 加载后 `docker stats` | 182.8 MiB / 512 MiB |

范围：

| 范围 | 真值 / 命中 | 精确 | ms |
| :-- | --: | :--: | --: |
| 10 本书 | 1,712 / 1,712 | ✅ | **4.47** |
| 书库 `library_id=1` | 17,298 / 17,298 | ✅ | **19.73** |
| 集合 `collection_ids && [3]` | 12,356 / 12,356 | ✅ | **151.92** |

10k 截断：

| 项 | 值 |
| :-- | --: |
| `的` 真值 / `count(*)` | 86,798 / 86,798 |
| `LIMIT 10000` 返回 | 10,000 |
| `truncated` | true |
| 截断结果误召回 | 0 |
| 全量 / 截断 ms | 127.7 / **18.7** |

---

## 4. 10 并发（pgbench）

### 4.1 全量结果（不设 LIMIT）

| 轮次 | 并发 | 请求 | p50 / p95 / max | TPS |
| :-- | --: | --: | :-- | --: |
| 冷（重启后） | 10 | 81 | 1796.4 / **2287.3** / 2381.6 ms | 6.09 |
| 热 | 1 | 177 | 114.7 / 164.5 / 183.3 ms | 8.80 |
| 热 | 5 | 112 | 1011.9 / 1193.6 / 1310.6 ms | 5.35 |
| 热 | 10 | 134 | 1695.4 / **1895.0** / 1995.6 ms | 6.60 |

### 4.2 产品上限 `LIMIT 10000`

| 轮次 | 并发 | 请求 | p50 / p95 / max | TPS |
| :-- | --: | --: | :-- | --: |
| 冷（重启后） | 10 | 352 | 305.9 / 601.2 / 968.0 ms | 28.68 |
| 热 | 1 | 1087 | 20.0 / 28.8 / 39.4 ms | 54.34 |
| 热 | 5 | 558 | 199.5 / 286.0 / 296.7 ms | 27.72 |
| 热 | 10 | 605 | 307.9 / **600.2** / 701.2 ms | 29.71 |

结论：**全量 10 并发不达标；10k 上限下 5 并发 P95 约 286 ms，10 并发约 600 ms。全程 OOM 0。**

---

## 5. 增量 / 重建 / TLS / ACL

### 5.1 增量（200 chunk 小表）

| 项 | 值 |
| :-- | --: |
| `索引` 基线 | 76 |
| 删除 1 chunk | 75 |
| delete+insert 重写 | 76 |
| 唯一词 | 1 |
| 再次删除 | 75 / 唯一词 0 |
| `REINDEX` | **0.23 s** |
| DDL 回滚后 | 75 |

> 这是 200 chunk 小表，不是 100k 主索引；主索引 `REINDEX`、双 generation、outbox 崩溃/重试/乱序未测。

### 5.2 TLS + 认证

| 项 | 值 |
| :-- | --: |
| `SHOW ssl` | on |
| 正确密码 | 通过 |
| 错误密码 | 拒绝 |
| 明文 p50 / p95 | 127.3 / 163.6 ms |
| TLS p50 / p95 | 126.7 / 172.5 ms |
| TLS 额外 p95 | **+8.93 ms** |
| TLS 后内存 | 124 MiB / 512 MiB（peak 133.3 MB） |

### 5.3 ACL

| 项 | 值 |
| :-- | --: |
| 无过滤 | 86,798 命中 / 500 文档 / 跨 user 1 有 **250** 本 |
| 过滤 `user_id=0` | 43,251 / 250 文档 / 跨 user 1 **0** |
| 过滤延迟 | 100.0 ms |

结论与 PGroonga/Groonga 一致：**必须显式 `user_id` 过滤；PG 插件不会自动做行级 ACL**。

---

## 6. 与现有后端对比

| 项 | ParadeDB `pg_search` | Tantivy N2 | PGroonga | Groonga |
| :-- | --: | --: | --: | --: |
| 构建 | **57.4 s** | 34.8 s | 34.6 s | 121.9 s |
| 索引 | **338 MB** | **201.3 MB** | 523 MB | 696 MB |
| 全库 p50 | 94.2 ms | **5.28 ms** | 203.9 ms | 22.7 ms |
| 单本 p50 | 1.81 ms | **0.32 ms** | 16.4 ms | 4.5 ms |
| 10 并发全量 P95 | 1.895 s | **493 ms** | OOM（`LIMIT 10000` 4.3 s） | 1.50 s |
| 10 并发 10k P95 | 600 ms | **493 ms** | 4.3 s | — |
| 512 MB 峰值 | 512.0 MB | 512.0 MB | 512.0 MB | 512.2 MB |
| 额外进程 | 无（PG 插件） | 需搜索服务 | 无（PG 插件） | 有 |
| 许可 | **AGPL-3.0** | MIT | LGPL-2.1 | LGPL-2.1 |

> Tantivy N2 的“构建 34.8 s”与 PGroonga 34.6 s 基本持平；ParadeDB 因为 PG + pgrx + 两套 ngram 字段，构建更慢、索引更大。

---

## 7. 适用边界

- **语义**：本轮 18/18，包括 1 字、2/3 字、拉丁子串、符号/空白；但仍是合成语料，真实书库需复测。
- **索引**：双 ngram 字段使索引达到 338 MB；如果只保留 2-gram，体积会下降，但 1 字查询需要额外方案。
- **内存**：构建峰值 512 MB；PG 侧没有独立搜索进程，但也没有资源隔离，重查询会影响主库。
- **并发**：10 并发全量 1.9 s、10k 上限 600 ms；不满足 300 ms 目标。
- **许可**：AGPL-3.0 与 `55` D-21 冲突；采用前必须先改决策。
- **未测**：100k 主索引 `REINDEX`、双 generation、outbox 崩溃/重试/乱序、1M chunk、冷启动首查、`pg_search` 索引损坏恢复。

---

## 8. 建议

1. **如果接受 AGPL-3.0**：ParadeDB 是当前最接近“Tantivy 内核 + 现成外壳”的方案，且 18/18 语义成立；可以进入生产 PoC，但先解决 10 并发和主索引重建。
2. **如果 AGPL 不可接受**：保持 `55` D-21 排除；选择 PGroonga（低运维、非 Tantivy）或薄 UDS/进程内 Tantivy。
3. **不要**因为“插件”就认为零维护：扩展升级、PG 主版本、索引重建、512 MB 峰值仍需负责。
