# 搜索后端数据库实测（native / PGroonga / Groonga / Tantivy）

对应 `blueprints/30-搜索` 的三种实例模式（`71` S-A）：

| 模式 | 镜像 | 索引 | 查询 |
| :-- | :-- | :-- | :-- |
| `native` | `postgres:16-alpine` | `GIN(content_tsv)`，`content_tsv = to_tsvector(ts_config, content_norm)` | `plainto_tsquery(config, q)` |
| `pgroonga_full` | `groonga/pgroonga:latest-alpine-16`（PGroonga 4.1.0 / PG 16.15） | `USING pgroonga (content_norm)`，`TokenNgram("1,2")`，`normalizers='none'` | `content_norm &@ q` |
| `external`（Groonga 对照） | `groonga/groonga:latest`（16.1.5） | `TokenNgram("1,2")` + `WITH_POSITION` | `content @ "q"` |
| `external`（Tantivy 对照） | `tantivy-poc` 0.27 | 每书一个索引；自写 `CharNgram` 1/2-gram + 位置 | 1 字 `TermQuery`，≥2 字 `PhraseQuery` |
| `external`（Tantivy **N2**） | `tantivy-poc` 0.27 | **全局单索引**；`document_id` / `library_id` / 多值 `collection_ids` | 内容查询 + `TermSetQuery` 四级 scope 过滤 |

Tantivy 复用 `scripts/search-poc/tantivy-poc/` 的既有实现（`blueprints/30-搜索/历史/66` 的口径），输入改为本目录同一份 `s1/s2.jsonl`、同一套查询与真值；另提供 **N2 单索引 + `document_id`/`library_id`/多值 `collection_ids` 四级 scope**（`tantivy_n2.py`）。

## 目的

搜索文档已经把语义、schema、模式和验收写成契约，但还没有在**真实数据库**上按项目 schema 跑过。本目录做三件事：

1. 用项目自己的归一化实现（`src/search/normalizer.rs`）生成 `content_norm`；
2. 按 `71 §4.1/§4.2` 建立 `documents` / `document_chunks`，三种后端使用同一份数据和同一套查询；
3. 用朴素子串扫描作为真值，比较召回、精确率、延迟、构建时间、索引体积和 512 MB 内存表现。

## 文件

```text
scripts/search-poc/db-modes/
├── run.py                  # 编排：生成语料、起容器、加载、查询、报告
├── compare.py              # 把各后端结果汇总成 results/COMPARISON.md
├── groonga_validate.py     # Groonga 512 MB 专项：并发/截断/增量/重建/TLS/ACL
├── pgroonga_validate.py    # PGroonga 512 MB 专项：并发/截断/增量/SSL/ACL
├── tantivy_n2.py           # Tantivy N2：单索引 + document_id/library_id/collection_ids 过滤 + 并发/增量
├── tantivy_shard.py        # Tantivy 分片路由：按 user / user-library 拆索引 + fan-out
├── paradedb_validate.py   # ParadeDB pg_search：Tantivy+PG 插件，512 MB 专项
├── schema.sql              # 项目搜索 schema 的 PoC 子集
├── corpus-gen/             # Rust：引入 src/search/normalizer.rs 导出 s1 语料
├── data/                   # 生成物（已 gitignore，约 873 MB + Tantivy 索引）
├── results/                # 未限制资源的正式结果与 REPORT.md
└── results-limited/        # 1 vCPU / 512 MB 下的 s1、s2 结果（含 Tantivy s2）
```

## 复现

```bash
# 1. 生成 s1（blueprints 快照）与 s2（10 万 chunk 合成）
python3 scripts/search-poc/db-modes/run.py gen --scales s1,s2

# 2. 跑 native + pgroonga
python3 scripts/search-poc/db-modes/run.py all --scales s1,s2 --skip-gen

# 3. 加 Groonga / Tantivy 外部对照
python3 scripts/search-poc/db-modes/run.py all --scales s1,s2 --skip-gen --with-groonga --with-tantivy

# 也可以单独跑 Tantivy（复用已有 tantivy-poc 二进制）
python3 scripts/search-poc/db-modes/run.py tantivy --scale s2

# 4. 512 MB 约束
python3 scripts/search-poc/db-modes/run.py all --scales s1 --skip-gen --limit

# 5. 清理容器
python3 scripts/search-poc/db-modes/run.py down

# 6. 重新生成横向对比表
python3 scripts/search-poc/db-modes/compare.py

# 7. Groonga 专项（1 vCPU / 512 MB、并发、截断、增量、TLS/ACL）
python3 scripts/search-poc/db-modes/groonga_validate.py --scale s2

# 8. PGroonga 专项（1 vCPU / 512 MB、并发、截断、增量、内置 SSL/ACL）
python3 scripts/search-poc/db-modes/pgroonga_validate.py --scale s2

# 9. Tantivy N2（单索引 + 四级 scope，512 MB）
python3 scripts/search-poc/db-modes/tantivy_n2.py --scale s2

# 10. Tantivy 分片路由（按用户 / 用户+书库，不按书）
python3 scripts/search-poc/db-modes/tantivy_shard.py --scale s2 --mode user
python3 scripts/search-poc/db-modes/tantivy_shard.py --scale s2 --mode user-library

# 11. ParadeDB pg_search（Tantivy + PostgreSQL 插件）
python3 scripts/search-poc/db-modes/paradedb_validate.py --scale s2
```

需要 Python 3、Docker、Rust/Cargo。镜像：

```bash
docker pull postgres:16-alpine
docker pull groonga/pgroonga:latest-alpine-16
docker pull groonga/groonga:latest
```

## 数据与真值

- **s1**：`scripts/search-poc/corpus/*.md`（64 份蓝图文档快照）→ 1472 个 chunk。
- **s2**：用 s1 的句子按固定种子（42）重排，500 本 × 200 chunk = 100,000 chunk；合成数据，不代表真实书库词频。
- 切分：1024 Unicode scalar，重叠 63，与 `60 §4.2` 一致。
- 归一化：直接 `#[path]` 引入 `src/search/normalizer.rs`，`NORMALIZER_VERSION=nfc-v1`；查询也由同一实现归一化。
- 真值：对每个 chunk 的 `content_norm` 做 `q in text` 扫描（语义 A），不复用任何被测分词器。
- 查询：沿用 Groonga/Tantivy PoC 的词频分层，并补充 1/2/3 字中文、拉丁子串/前缀/整词、对抗性拼接、负例、含符号串，共 18 条。

## 结果摘要（未限制资源）

完整逐查询表见 [`results/REPORT.md`](results/REPORT.md)；四种后端的横向对比见 [`results/COMPARISON.md`](results/COMPARISON.md)。

| scale | mode | chunks | 构建/加载 | 索引体积 | 表体积 | 精确查询 | 召回 | 精确率 | 查询中位数 |
| :-- | :-- | --: | --: | --: | --: | --: | --: | --: | --: |
| s1 | native | 1,472 | 0.29 s | 3.5 MB | 10 MB | 2/18 | 0.184 | 1.000 | 0.21 ms |
| s1 | pgroonga | 1,472 | 1.08 s | 140 MB | 4.5 MB | 18/18 | 1.000 | 1.000 | 1.0 ms |
| s1 | groonga | 1,472 | 0.82 s | 132 MB | — | 18/18 | 1.000 | 1.000 | 0.51 ms |
| s1 | tantivy | 1,472 | 51.4 s | 5.8 MB | — | 18/18 | 1.000 | 1.000 | 13.8 ms |
| s2 | native | 100,000 | 11.7 s | 43 MB | 554 MB | 3/18 | 0.173 | 0.9998 | 5.5 ms |
| s2 | pgroonga | 100,000 | 30.6 s | 523 MB | 312 MB | 18/18 | 1.000 | 1.000 | 105 ms |
| s2 | groonga | 100,000 | 81.6 s | 696 MB | — | 18/18 | 1.000 | 1.000 | 16 ms |
| s2 | tantivy | 100,000 | 442.3 s | 350 MB | — | 18/18 | 1.000 | 1.000 | 138.7 ms |
| s2 | tantivy-n2 | 100,000 | **34.8 s** | **201.3 MB** | — | 18/18 | 1.000 | 1.000 | **5.28 ms** |

> `native` 的“查询中位数”被低频查询拉低；高频单字 `的` 在 s2 上是 **2.76 s**（未限制）/**3.56 s**（512 MB），因为规划器选择了 Seq Scan。`pgroonga` 同查询为 **188 ms**，`groonga` 为 **62 ms**。
>
> Tantivy 的 `median ms` 是 **一次全库查询的进程内 wall time**（逐本打开 500 个索引）；它不包含 HTTP/网络，和 PG 的 `EXPLAIN` 执行时间、Groonga 的服务端 `elapsed_time` 不是同一口径。单本 scope 为 0.29 ms。

## 512 MB 约束（`--limit`）

| scale | mode | 加载 | 建索引 | 容器内存 | 代表查询 |
| :-- | :-- | --: | --: | --: | :-- |
| s1 | native | 1.02 s | 0.37 s | 58 MiB / 512 MiB | `的` 31.7 ms |
| s1 | pgroonga | 0.56 s | 1.01 s | 88 MiB / 512 MiB | `的` 2.46 ms |
| s2 | native | 54.1 s | 16.1 s | 283 MiB / 512 MiB | `的` 3.56 s（Seq Scan） |
| s2 | pgroonga | 25.9 s | 33.8 s | 249 MiB / 512 MiB | `数据` 392 ms |
| s2 | groonga | 121.9 s | 121.9 s | 283 MiB / 512 MiB；cgroup peak 512.2 MB；OOM 0 | 全库 22.7 ms；单本 4.5 ms；10 并发 P95 1.50 s |
| s2 | tantivy | 418.4 s | 418.4 s | 428 MB peak / 512 MB | 全库 126 ms；单本 0.29 ms |
| s2 | tantivy-n2 | **34.8 s** | 34.8 s | cgroup peak 512.0 MB / 512 MB | 全库 5.28 ms；单本 0.32 ms；书库 1.15 ms；集合 3.31 ms；10 并发全库 P95 493 ms |

加载阶段所有后端都没有 OOM；但 `native` 在高频中文查询上会退化为全表扫描，`pgroonga` 的延迟随结果集增长明显，且 **512 MB 下全量结果 10 并发会 OOM**（`LIMIT 10000` 后 P95 仍约 4.3 s）。Tantivy 的 418 s / 350 MB 是“每书一个索引”的开销；N2 单索引为 34.8 s / 201.3 MB。Groonga 的加载峰值顶到 512 MB 上限，单线程查询仍快，但 10 并发 P95 约 1.50 s，详见 [`results-limited/groonga-512/VALIDATION.md`](results-limited/groonga-512/VALIDATION.md)。PGroonga 专项见 [`results-limited/pgroonga-512/VALIDATION.md`](results-limited/pgroonga-512/VALIDATION.md)，Tantivy N2 见 [`results-limited/tantivy-n2/VALIDATION.md`](results-limited/tantivy-n2/VALIDATION.md)，ParadeDB pg_search 见 [`results-limited/paradedb-512/VALIDATION.md`](results-limited/paradedb-512/VALIDATION.md)。

### Tantivy 分片路由（user / user-library）

| 模式 | 分片 | 总构建 | 总索引 | 单分片峰值 | 分片内全量 p50 | fan-out p50 |
| :-- | --: | --: | --: | --: | --: | --: |
| 单索引 | 1 | 34.8 s | 201.3 MB | 512.0 MB | 5.28 ms | — |
| 按用户 | 2 | 29.6 s | 215.7 MB | 233.7 MB | 2.4 ms | 4.79 ms |
| 按用户+书库 | 6 | 27.8 s | 215.8 MB | 143.9 MB | 0.5–1.0 ms | 5.01 ms |

> 结论：本 PoC 是“每用户 / 每用户+书库一个目录”的形态 B；逻辑分片键是用户，绝不按书。生产 512 MB 首版更推荐形态 A：静态 hash N 片（每片多用户、片内 `user_id` 强制过滤），A 尚未实测；动态再平衡不是首版必需。详见 [`results-limited/tantivy-shard/user-s2.md`](results-limited/tantivy-shard/user-s2.md) 与 `user-library-s2.md`。

Groonga 官方镜像只提供明文 HTTP：`groonga/groonga:latest` 不含 `groonga-httpd`/Nginx，`groonga --protocol http` 没有 TLS 选项。因此 external 模式要么加 Nginx/Caddy 等 TLS 终端（本测试用 `nginx:alpine`，约 8–10 MB），要么自己构建带 `groonga-httpd` 的镜像。

Tantivy 的 512 MB 结果使用 `debian:stable-slim` 容器复现。每书一索引的旧形态约 7 分钟；N2 单索引约 37 秒：

```bash
DATA="$PWD/scripts/search-poc/db-modes/data"
BIN="$PWD/scripts/search-poc/tantivy-poc/target/release/tantivy-poc"
docker run --rm --cpus=1 --memory=512m --memory-swap=512m \
  -v "$DATA:/data" -v "$BIN:/usr/local/bin/tantivy-poc:ro" \
  docker.m.daocloud.io/library/debian:stable-slim \
  /usr/local/bin/tantivy-poc build --corpus /data/tantivy-s2/corpus.tsv \
  --index /data/tantivy-s2-limit/index
```

### PGroonga tokenizer 复现

默认 PGroonga 索引会把拉丁词当整词（`TokenBigram` + `NormalizerAuto`），所以 `gres` 不会命中 `postgresql`；项目已经在应用层做 NFC/宽度/小写归一化，因此索引必须显式关闭归一化并启用 1/2-gram：

```sql
CREATE INDEX idx_chunks_pgroonga ON document_chunks USING pgroonga (content_norm)
WITH (tokenizer='TokenNgram("1,2")', normalizers='none');
```

小表验证：

```bash
docker run -d --rm --name pgrn-probe -e POSTGRES_PASSWORD=x groonga/pgroonga:latest-alpine-16
docker exec pgrn-probe psql -U postgres -c "CREATE EXTENSION pgroonga;"
docker exec pgrn-probe psql -U postgres -c "CREATE TABLE t(c text); CREATE INDEX ti ON t USING pgroonga (c);"
docker exec pgrn-probe psql -U postgres -c "INSERT INTO t VALUES ('postgresql httpserver');"
# 默认 tokenizer：0 rows
docker exec pgrn-probe psql -U postgres -c "SELECT * FROM t WHERE c &@ 'gres';"
docker exec -i pgrn-probe psql -U postgres <<'SQL'
DROP INDEX ti;
CREATE INDEX ti ON t USING pgroonga (c)
  WITH (tokenizer='TokenNgram("1,2")', normalizers='none');
SQL
# 显式 1/2-gram：1 row
docker exec pgrn-probe psql -U postgres -c "SELECT * FROM t WHERE c &@ 'gres';"
docker rm -f pgrn-probe
```

## 对应用的影响

1. **`native` 不满足产品语义 A。** s1/s2 分别只有 2/18、3/18 查询精确，且这些精确项都是 0 命中的负例；`plainto_tsquery` 是关键词 AND，不是子串：
   - `simple` 把连续汉字当一个 lexeme，`索引` 不会命中 `客户端搜索的索引用户端`；
   - 拉丁文在 `simple` 下按词匹配，`PostgreSQL` 不命中 `gres`/`postgre`；
   - 只有 `postgresql` 这类整词能命中（s2 召回 96.3%），`gres` 只有 0.7%；
   - 多词/含符号查询会出现误召回（`e input; t`、`s-6 | **禁止`）。
   这与 `70` 的结论一致，量化后说明：**native 只能作为 PGroonga 缺失时的降级路径**，且必须显示 `effective_backend=native_fts`，不能承诺子串语义（`71` S-03）。
2. **PGroonga 要用对 tokenizer。** 默认 `TokenBigram` 会把 `PostgreSQL` 当成一个整词，`gres` 不命中；本项目应在 `content_norm` 上使用 `TokenNgram("1,2")` 且 `normalizers='none'`（因为归一化已在应用层完成）。按此配置，18/18 查询与真值完全一致，包括对抗性拼接和含符号串。
3. **按书搜索不是问题。** 单本 scope 下：
   - `native` s2 只有 5/18 精确，召回 0.161；
   - `pgroonga` 与 `groonga` 都是 18/18、召回 1.0；
   - `pgroonga` 单本中位数 14.2 ms（s2），`groonga` 5.1 ms。
4. **资源和运维取舍。**
   - 索引体积：`native` GIN 43 MB，但生成列使表达到 554 MB；`pgroonga` 索引 523 MB + 表 312 MB；`groonga` 目录 696 MB。`pgroonga` 是 PG 内扩展，数据在 `PGDATA/base/<db>/pgrn.*`，`pg_relation_size` 显示 0，需要按文件统计。
   - 构建：`native` 11.7 s，`pgroonga` 30.6 s，`groonga` 81.6 s（s2，未限制）。
   - 外部 Groonga 还要额外进程、LGPL 声明、TLS 终端；PGroonga 只需装扩展，但要求用户自装并接受 LGPL。
5. **Tantivy N2 单索引已完成。** 复用 `66` 的 `CharNgram` + `PhraseQuery`，改为一个索引 + `document_id`/`library_id`/多值 `collection_ids` 过滤后，五级范围均 18/18 查询精确，s2 构建 **34.8 s**、索引 **201.3 MB**、全库 **5.28 ms**、单本 **0.32 ms**、书库 **1.15 ms**、集合 **3.31 ms**。此前的 442 s / 350 MB 是 500 个索引目录的开销，不是 Tantivy 本身；构建与 PGroonga（34.6 s）基本持平，索引更小、单线程查询更快。剩余成本是 HTTP/TLS/鉴权/分页/健康检查/双 generation 与 outbox。
6. **分页/截断仍需在应用层做。** 本实验为了验证引擎能力，使用 `limit=-1` 全量枚举；真实接口按 `73` 的 `offset/limit` 和 10,000 上限截断，延迟会低于上表的大结果集数字，但召回语义不变。

## 限制与未覆盖

- 没有多用户 ACL、集合/标签范围、`content_version` 新旧并存、冷启动；这些应按 `73 §10` 的 `SearchConformanceTests` 另建测试。PGroonga/Groonga 的 ACL 与 10k 截断已在专项中模拟，Tantivy N2 的 ACL 未测。
- s2 是合成数据，只用于规模和延迟对照，不代表真实书库分布。
- 查询延迟口径：PG 用 `EXPLAIN (ANALYZE)` 的 Execution Time；Groonga 用响应头 `elapsed_time`（`cache=no`）；两者都不含网络与客户端解析。Groonga 的 `median_wall_ms` 另存于结果 JSONL。
- 512 MB 结果在 `results-limited/`；Tantivy s2、Groonga s2、PGroonga s2 都在该约束下实测。Groonga 的 10k 截断、集合范围、增量/重建、TLS/ACL 见 `results-limited/groonga-512/VALIDATION.md`；PGroonga 的并发/截断/增量/SSL/ACL 见 `results-limited/pgroonga-512/VALIDATION.md`；Tantivy N2 见 `results-limited/tantivy-n2/VALIDATION.md`；ParadeDB pg_search 见 `results-limited/paradedb-512/VALIDATION.md`（Tantivy+PG 插件，AGPL 仍排除）。
- Tantivy 的并发 `bench` 只在 N2 单索引上重跑；每书一索引的 10 并发与 mmap 争用分析仍见 `历史/66`。
- Tantivy N2 的 HTTP/TLS/鉴权/分页/健康检查、冷启动、双 generation、1M chunk、outbox 崩溃/重试/乱序、ACL 与删除竞态未做；全库 10 并发 P95 493 ms 的 CPU 归因与优化（Index Sorting + `TopDocs` + 步长 2 非重叠 2-gram）也尚未复测。
- PGroonga 版本随镜像更新，`latest-alpine-16` 目前是 4.1.0；生产应固定 digest/tag。
