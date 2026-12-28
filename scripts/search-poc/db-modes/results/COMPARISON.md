# 搜索后端横向对比（native / PGroonga / Groonga / Tantivy）

由 `scripts/search-poc/db-modes/compare.py` 从同一组结果 JSON 生成。

## 0. 结论摘要

1. **只有 native 不满足产品语义**：这里的 native 指 PostgreSQL 内置全文检索（`content_tsv` + GIN + `plainto_tsquery`），由 `71` S-A 定为默认模式；它不是独立引擎，本轮作为基线与 PGroonga 缺失时的降级路径。中文子串、拉丁子串、多词/含符号查询都不精确，不能当作“全文搜索已完成”。
2. **PGroonga 是单节点内最均衡的方案**：`TokenNgram("1,2")` + `normalizers='none'` 后 18/18 精确；512 MB 下建索引 34.6 s、s2 全库 203.9 ms、单本 16.4 ms；代价是 523 MB 索引与 LGPL 扩展，且 10 并发不达标。
3. **Groonga 外部节点单线程查询最快**：s2 全库 16 ms、单本 5 ms，语义精确；它也支持单表字段过滤（`doc_id`/`collection_ids`），与 Tantivy 的 scope 能力等价，差异在 696 MB 体积（约 Tantivy 的 3.5 倍）、512 MB 下 Page Cache 竞争、无内置 TLS/ACL，以及 10 并发 P95 1.50 s。
4. **Tantivy N2 单索引推翻了“构建最慢”**：34.8 s / 201.3 MB、全库 5.28 ms、单本 0.32 ms、书库 1.15 ms、集合 3.31 ms，五级范围均 18/18；此前的 442 s / 350 MB 是每书一索引的开销。更准确地说，构建与 PGroonga（34.6 s）基本持平、索引最小、单线程查询最快，不是绝对构建最快。代价是 HTTP/TLS/鉴权/分页/健康检查与索引生命周期自建。
5. 1 vCPU / 512 MB 下加载阶段四种后端均 OOM 0，但 PGroonga/Groonga 峰值顶到上限；PGroonga 全量结果 10 并发会 OOM，`LIMIT 10000` 后 P95 仍约 4.3 s；Groonga 10 并发 P95 约 1.50 s。

## 1. 测试口径

- 语料：`s1` = 64 份蓝图快照 / 1,472 chunk；`s2` = 合成 100,000 chunk / 500 本。
- 归一化：直接复用 `src/search/normalizer.rs`（`nfc-v1`），查询侧同构。
- 真值：对 `content_norm` 做朴素子串扫描；18 条查询，含 1/2/3 字中文、拉丁子串/前缀/整词、对抗性拼接、负例、含符号。
- schema：`71 §4.1/§4.2` 的 `documents` / `document_chunks`；native 与 PGroonga 共用。
- 延迟口径：PG 用 `EXPLAIN (ANALYZE)` 的 Execution Time；Groonga 用服务端 `elapsed_time`（`cache=no`）；Tantivy 用进程内全库 wall time。三者不能直接相减。

## 2. 总表（未限制资源）

| scale | backend | 精确查询 | 召回 | 精确率 | 构建/加载 | 索引体积 | 表体积 | 数据目录 | 峰值内存 | 全库查询 p50 | 单本 p50 |
| :-- | :-- | --: | --: | --: | --: | --: | --: | --: | :-- | --: | --: |
| s1 | native | 2/18 | 0.1842 | 1.0 | 0.29 s | 3512 kB | 10 MB | 73.0 MB | 69.52MiB / 5.789GiB | 0.21 | 0.21 |
| s1 | pgroonga | 18/18 | 1.0 | 1.0 | 1.08 s | 140.1 MB | 4472 kB | 191.2 MB | 100.5MiB / 5.789GiB | 1.02 | 0.81 |
| s1 | groonga | 18/18 | 1.0 | 1.0 | 0.82 s | 131.8 MB | n/a | 131.8 MB | 44.49MiB / 5.789GiB | 0.51 | 0.45 |
| s1 | tantivy | 18/18 | 1.0 | 1.0 | 51.44 s | 5.8 MB | n/a | 5.8 MB | process hwm=31388 kB | 13.84 | 0.24 |
| s2 | native | 3/18 | 0.1728 | 0.9998 | 11.73 s | 43 MB | 554 MB | 1230.1 MB | 622.4MiB / 5.789GiB | 5.5 | 0.72 |
| s2 | pgroonga | 18/18 | 1.0 | 1.0 | 30.57 s | 522.9 MB | 312 MB | 1287.5 MB | 424.8MiB / 5.789GiB | 105.31 | 14.2 |
| s2 | groonga | 18/18 | 1.0 | 1.0 | 81.58 s | 696.3 MB | n/a | 696.3 MB | 259.7MiB / 5.789GiB | 16.05 | 5.06 |
| s2 | tantivy | 18/18 | 1.0 | 1.0 | 442.32 s | 350.0 MB | n/a | 350.0 MB | process hwm=33 MB (unconstrained host) | 138.68 | 0.29 |

> `native` 的“全库 p50”被大量 0 命中查询拉低；高频查询的差异见 §5。Tantivy 的 p50 是逐本打开 500 个索引的进程内 wall time。

## 3. s2 逐查询召回（got）

| kind | query | truth | native got | pgroonga got | groonga got | tantivy got |
| :-- | :-- | --: | --: | --: | --: | --: |
| freq1 | `的` | 86798 | 28561 | 86798 | 86798 | 86798 |
| freq1 | `不` | 81430 | 1026 | 81430 | 81430 | 81430 |
| freq1 | `文` | 76208 | 74 | 76208 | 76208 | 76208 |
| rare1 | `巨` | 65 | 0 | 65 | 65 | 65 |
| freq2 | `索引` | 42618 | 6200 | 42618 | 42618 | 42618 |
| freq2 | `搜索` | 41599 | 5060 | 41599 | 41599 | 41599 |
| freq2 | `数据` | 44425 | 1402 | 44425 | 44425 | 44425 |
| rare2 | `档服` | 0 | 0 | 0 | 0 | 0 |
| mid3 | `客户端` | 30927 | 7939 | 30927 | 30927 | 30927 |
| mid3 | `服务端` | 26242 | 5235 | 26242 | 26242 | 26242 |
| latin | `string` | 30064 | 22946 | 30064 | 30064 | 30064 |
| len10 | `e input; t` | 88 | 11 | 88 | 88 | 88 |
| sem-latin-sub | `gres` | 34826 | 229 | 34826 | 34826 | 34826 |
| sem-latin-prefix | `postgre` | 14172 | 20 | 14172 | 14172 | 14172 |
| sem-latin-word | `postgresql` | 11802 | 11369 | 11802 | 11802 | 11802 |
| sem-adversarial | `正文件` | 0 | 0 | 0 | 0 | 0 |
| sem-negative | `龘龘龘` | 0 | 0 | 0 | 0 | 0 |
| sem-symbol | `s-6 \| **禁止` | 70 | 9 | 70 | 70 | 70 |

## 4. s2 逐查询延迟（ms）

| kind | query | native ms | pgroonga ms | groonga ms | tantivy ms |
| :-- | :-- | --: | --: | --: | --: |
| freq1 | `的` | 2756.55 | 187.73 | 62.38 | 139.77 |
| freq1 | `不` | 2.63 | 197.86 | 55.28 | 133.9 |
| freq1 | `文` | 0.33 | 160.43 | 41.74 | 131.62 |
| rare1 | `巨` | 0.06 | 1.17 | 0.67 | 118.85 |
| freq2 | `索引` | 13.85 | 121.39 | 16.61 | 132.73 |
| freq2 | `搜索` | 11.25 | 125.59 | 15.44 | 135 |
| freq2 | `数据` | 4.21 | 124.08 | 16.57 | 130.8 |
| rare2 | `档服` | 0.06 | 0.45 | 0.3 | 121.83 |
| mid3 | `客户端` | 14.82 | 116.27 | 15.54 | 137.58 |
| mid3 | `服务端` | 12.16 | 89.18 | 12.28 | 140.03 |
| latin | `string` | 31.55 | 115.13 | 42.56 | 161.16 |
| len10 | `e input; t` | 10.88 | 13.04 | 8.09 | 149.63 |
| sem-latin-sub | `gres` | 1.13 | 129.12 | 35.89 | 161.84 |
| sem-latin-prefix | `postgre` | 1.52 | 95.48 | 21.21 | 155.55 |
| sem-latin-word | `postgresql` | 19.47 | 87.39 | 20.99 | 158.31 |
| sem-adversarial | `正文件` | 0.06 | 85.54 | 4.16 | 154.98 |
| sem-negative | `龘龘龘` | 0.06 | 0.61 | 0.25 | 130.28 |
| sem-symbol | `s-6 \| **禁止` | 6.79 | 19.74 | 9.68 | 151.74 |

## 5. 高频/关键查询延迟（s2，未限制）

| query | native | pgroonga | groonga | tantivy |
| :-- | --: | --: | --: | --: |
| `的` | 2756.55 | 187.73 | 62.38 | 139.77 |
| `索引` | 13.85 | 121.39 | 16.61 | 132.73 |
| `客户端` | 14.82 | 116.27 | 15.54 | 137.58 |
| `gres` | 1.13 | 129.12 | 35.89 | 161.84 |
| `postgresql` | 19.47 | 87.39 | 20.99 | 158.31 |
| `正文件` | 0.06 | 85.54 | 4.16 | 154.98 |
| `s-6 \| **禁止` | 6.79 | 19.74 | 9.68 | 151.74 |

## 6. 按查询类型聚合（s2）

| kind | 查询数 | 真值 | native 召回 / p50 ms | pgroonga 召回 / p50 ms | groonga 召回 / p50 ms | tantivy 召回 / p50 ms |
| :-- | --: | --: | --: | --: | --: | --: |
| freq1 | 3 | 244436 | 0.1213 / 2.63 | 1.0 / 187.73 | 1.0 / 55.28 | 1.0 / 133.9 |
| rare1 | 1 | 65 | 0.0 / 0.06 | 1.0 / 1.17 | 1.0 / 0.67 | 1.0 / 118.85 |
| freq2 | 3 | 128642 | 0.0984 / 11.25 | 1.0 / 124.08 | 1.0 / 16.57 | 1.0 / 132.73 |
| rare2 | 1 | 0 | — / 0.06 | — / 0.45 | — / 0.3 | — / 121.83 |
| mid3 | 2 | 57169 | 0.2304 / 13.49 | 1.0 / 102.72 | 1.0 / 13.91 | 1.0 / 138.81 |
| latin | 1 | 30064 | 0.7632 / 31.55 | 1.0 / 115.13 | 1.0 / 42.56 | 1.0 / 161.16 |
| len10 | 1 | 88 | 0.0 / 10.88 | 1.0 / 13.04 | 1.0 / 8.09 | 1.0 / 149.63 |
| sem-latin-sub | 1 | 34826 | 0.0066 / 1.13 | 1.0 / 129.12 | 1.0 / 35.89 | 1.0 / 161.84 |
| sem-latin-prefix | 1 | 14172 | 0.0014 / 1.52 | 1.0 / 95.48 | 1.0 / 21.21 | 1.0 / 155.55 |
| sem-latin-word | 1 | 11802 | 0.9633 / 19.47 | 1.0 / 87.39 | 1.0 / 20.99 | 1.0 / 158.31 |
| sem-adversarial | 1 | 0 | — / 0.06 | — / 85.54 | — / 4.16 | — / 154.98 |
| sem-negative | 1 | 0 | — / 0.06 | — / 0.61 | — / 0.25 | — / 130.28 |
| sem-symbol | 1 | 70 | 0.0 / 6.79 | 1.0 / 19.74 | 1.0 / 9.68 | 1.0 / 151.74 |

## 7. 单本范围（scope，s2）

| backend | 精确查询 | 召回 | 精确率 | p50 ms |
| :-- | --: | --: | --: | --: |
| native | 5/18 | 0.1612 | 1.0 | 0.72 |
| pgroonga | 18/18 | 1.0 | 1.0 | 14.2 |
| groonga | 18/18 | 1.0 | 1.0 | 5.06 |
| tantivy | 18/18 | 1.0 | 1.0 | 0.29 |

## 8. 1 vCPU / 512 MB

| scale | backend | 精确查询 | 召回 | 构建/加载 | 索引体积 | 峰值内存 | 全库 p50 | 单本 p50 |
| :-- | :-- | --: | --: | --: | --: | :-- | --: | --: |
| s1 | native | 2/18 | 0.1842 | 0.37 s | 3512 kB | 58.33MiB / 512MiB | 0.2 | 0.2 |
| s1 | pgroonga | 18/18 | 1.0 | 1.01 s | 140.1 MB | 88.07MiB / 512MiB | 1.09 | 0.77 |
| s2 | native | 3/18 | 0.1728 | 16.14 s | 43 MB | 283.1MiB / 512MiB | 6.28 | 0.78 |
| s2 | pgroonga | 18/18 | 1.0 | 33.78 s | 522.9 MB | 248.9MiB / 512MiB | 187.52 | 15.24 |
| s2 | groonga | 18/18 | 1.0 | 121.87 s | 753.5 MB | 283.2MiB / 512MiB (cgroup peak 512.2 MB, oom_kill=0) | 22.69 | 4.51 |
| s2 | tantivy | 18/18 | 1.0 | 418.36 s | 350.0 MB | cg_peak=408.5 MB, proc_hwm=46.8 MB, oom_kill=0 | 126.27 | 0.29 |
| s2 | tantivy-n2 | 18/18 | 1.0 | 34.86 s | 201.3 MB | cg_peak=512.0 MB, oom_kill=0 | 5.28 | 0.32 |

> Groonga s2 已在 512 MB 下实测；10 并发（cache=no）服务端 P95 约 1.50 s，加载峰值 512.2 MB；详见 `results-limited/groonga-512/VALIDATION.md`。其 753.5 MB 目录包含增量/重建测试表，纯主表约 696 MB。Tantivy 的 `tantivy` 行是每书一索引；`tantivy-n2` 是单索引（详见 `results-limited/tantivy-n2/VALIDATION.md`）。PGroonga 的 512 MB 专项见 `results-limited/pgroonga-512/VALIDATION.md`。

## 9. 语义与工程对比

| 维度 | native | pgroonga | groonga | tantivy |
| :-- | :-- | :-- | :-- | :-- |
| 中文连续子串 | ❌ 整段 lexeme | ✅ TokenNgram | ✅ TokenNgram | ✅ CharNgram+Phrase |
| 拉丁连续子串（`gres`） | ❌ 词级 | ✅（显式 TokenNgram） | ✅ | ✅ |
| 整词/子串区分 | 词级 AND | 精确子串 | 精确子串 | 精确子串 |
| 多词/含符号 | ❌ 会误召回 | ✅ | ✅ | ✅ |
| 1 字查询 | ❌ 仅独立 token | ✅ | ✅ | ✅ |
| 单本范围 | SQL `document_id` | SQL `document_id` | `doc_key` 过滤 | 单索引 `document_id` 过滤 |
| 索引形态 | PG GIN | PG 内 `pgrn.*` | 独立 DB 目录 | 单索引（N2） |
| 额外进程 | 无 | 无 | 有 | 无（但需自建服务/索引生命周期） |
| 扩展/依赖 | 无 | PGroonga（LGPL-2.1） | Groonga（LGPL-2.1） | Tantivy（MIT） |
| TLS/网络 | PG 协议 | PG 协议 | HTTP，需 TLS 终端 | 需自建 HTTPS 服务 |
| s2 建索引 | 11.7 s | 34.6 s（512 MB） | 81.6 s | **34.8 s**（N2） |
| s2 索引体积 | 43 MB GIN（表 554 MB） | 523 MB | 696 MB | **201.3 MB**（N2） |
| 512 MB | ✅ | ✅ 但 10 并发不达标 | ✅（s2 实测，10 并发 P95≈1.50 s） | ✅ 峰值 512.0 MB |
| 与契约 | 降级路径 | S-A 推荐 | external 备选 | external；N2 已完成，外壳未做 |

## 10. 其他搜索维度

| 维度 | 本轮做法/结果 | 说明 |
| :-- | :-- | :-- |
| 元数据 title/author | 四种后端都用 PG `ILIKE`（S-34） | 与正文后端无关；s1 命中 6 本，s2 合成标题无“搜索”命中 0 |
| ACL | PG 权威 | Groonga/PGroonga 已实测：无过滤会跨用户；必须由 PG 复核 `user_id`（`历史/74`） |
| 分页 | 应用层 `offset/limit` | `73` S-D；已测 10k 截断（PGroonga 47.3 ms，Groonga 43.6 ms），未测深分页 |
| snippet / 高亮 | Rust 生成 | `73 §6`；本轮未测 |
| 查询长度 / 空查询 | 应用层 | `73 §1`；本轮未测边界 |
| 本地 SQLite FTS5 | 离线优先 Phase 2 | 未实现、未测 |
| 其他候选 | pg_bigm / zhparser / Sonic / Manticore / SeekStorm | 历史评估后未进入最终候选，本轮未实测 |

## 11. 选择建议

- **只允许标准 PG、无法装扩展**：只能用 native，但必须接受词级/整段匹配，并在 UI 显示 `native_fts`，不能承诺子串。
- **单节点、愿意装 PGroonga**：优先 `pgroonga_full`。它没有独立进程，查询/构建/索引在 PG 内，512 MB 可跑；语义与项目一致。
- **允许独立搜索节点**：Groonga 单线程查询最快，但 LGPL、无内置 TLS/ACL、696 MB 体积和 10 并发 P95 1.50 s 要单独评估；它不是“缺少按书/集合过滤”。
- **考虑 Tantivy**：N2 已完成（单索引 + `document_id`/`library_id`/多值 `collection_ids`）：构建 34.8 s（与 PGroonga 34.6 s 基本持平）、201 MB、全库 5.28 ms、单本 0.32 ms、书库 1.15 ms、集合 3.31 ms，五级范围均 18/18；剩余成本全在 HTTP/TLS/鉴权/分页/健康检查、双 generation 与增量 outbox。首版索引建议静态 hash N 片或每用户一索引，不按书拆；动态再平衡不是首版必需。
- **本地 SQLite FTS5**：属于 `73` 的离线优先 Phase 2，本轮未测；需要单独验证 tokenizer、分页与同步。

## 12. 限制

- s2 是合成数据，只用于规模与延迟对照。
- Tantivy 的 HTTP/TLS/鉴权/分页/健康检查外壳、冷启动、双 generation、1M chunk、outbox 崩溃/重试/乱序、ACL 与删除竞态未测。
- Tantivy 全库 10 并发 P95 493 ms 的主因是 1 vCPU 下 `DocSetCollector` 完整枚举 + 长度 L 查询的 L−1 个重叠 2-gram 交集，不是 mmap/RSS 墙；Index Sorting + `TopDocs` + 步长 2 非重叠 2-gram 仍未复测。

## 13. 2026-11-30 补充：PGroonga 512 MB 与 Tantivy N2

| 项 | PGroonga（512 MB） | Tantivy N2（512 MB） |
| :-- | --: | --: |
| 构建 / 索引 | 34.6 s / 523 MB | **34.8 s / 201.3 MB** |
| 峰值 / OOM | 512.0 MB / 加载 0 | 512.0 MB / 0 |
| 全库 / 单本 p50 | 203.9 / 16.4 ms | **5.28 / 0.32 ms** |
| 10 本集合 / 书库 / 集合 | 57.3 / — / — ms | **0.47 / 1.15 / 3.31 ms** |
| 全库 10 并发 P95 | 4.30 s（`LIMIT 10000`） | **493 ms** |
| 单本 10 并发 P95 | 未测 | **2.99 ms** |
| 10k 截断 | 返回 10,000，误召回 0 | 未测 |
| ACL | PG `user_id`（必须显式过滤） | 未测 |
| 增量 | delete+insert / `REINDEX` 30.7 s | delete_term+add（s1 0.58 s；s2 单本 0.81 s） |
| TLS/认证 | PG 内置（P95 +7.2 ms） | 未做，需自建 |

> 结论：PGroonga 是“无需额外进程”的低运维均衡选择，但 512 MB 下 10 并发不达标且全量 OOM；Tantivy N2 在延迟、体积、构建上更有竞争力（构建与 PGroonga 基本持平），但仍需自己补 HTTP/TLS/鉴权/分页/健康检查/索引生命周期。
> 分片：按用户 2 片总构建 29.6 s / 单分片峰值 233.7 MB / fan-out 4.79 ms；按用户+书库 6 片 27.8 s / 143.9 MB / 5.01 ms；均 18/18。这是每用户/每用户+书库目录形态；首版更推荐静态 hash N 片，尚未实测。详见 `results-limited/tantivy-shard/`。
> Tantivy 493 ms 是 1 vCPU 算力问题，不是内存墙；Index Sorting + `TopDocs` + 步长 2 非重叠 2-gram 的优化尚未复测，不能当作已达标。

## 14. 2026-12-01 补充：ParadeDB pg_search（Tantivy + PG 插件）

镜像 `paradedb/paradedb:0.27.1-pg16`，PostgreSQL 16.16，`pg_search` 0.27.1；1 vCPU / 512 MB，s2 = 100,000 chunk。

| 项 | 值 |
| :-- | --: |
| 语义 | **18/18** 精确 |
| 构建 / 索引 | 57.4 s / 338 MB |
| 表+索引 / DB | 825 MB / 872 MB |
| 构建 cgroup peak / OOM | 512.0 MB / 0 |
| 全库 / 单本 p50 | 94.21 / 1.81 ms |
| 10 并发全量 P95 | 1895.03 ms |
| 10 并发 10k P95 | 600.21 ms |
| 10k 截断 | 返回 10000，误召回 0 |
| 书库 / 集合 ms | 19.734 / 151.923 |
| 增量小表 REINDEX | 0.23 s |
| TLS 额外 P95 | 8.93 ms |
| 许可 | **AGPL-3.0**（`55` D-21 仍排除） |

> 结论：ParadeDB 证明 Tantivy + PG 插件可行，18/18 精确、无需独立搜索服务；但 10 并发全量 P95 1.895 s、10k 上限 600 ms，且 AGPL-3.0 与 D-21 冲突。详见 `历史/75` 与 `results-limited/paradedb-512/VALIDATION.md`。

