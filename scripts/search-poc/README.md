# 搜索 PoC

| 目录/脚本 | 内容 | 依据 |
| :-- | :-- | :-- |
| `groonga_poc.py` + `corpus/` | Groonga HTTP 的 512 MB / 正确性实验 | `blueprints/30-搜索/历史/64`、`65` |
| `tantivy-poc/` | Tantivy 每书一目录的实验 | `blueprints/30-搜索/历史/66` |
| `db-modes/` | 按项目 schema 实测 PostgreSQL 原生 FTS、PGroonga、Groonga、Tantivy（含 N2 单索引与分片路由）、ParadeDB pg_search | `blueprints/30-搜索/71`、`73`、`历史/74`、`历史/75` |

`db-modes/` 是当前与项目契约最接近的一组：它复用 `src/search/normalizer.rs`、`71 §4` 的 `documents` / `document_chunks`，并用朴素子串真值比较 native / PGroonga / Groonga / Tantivy。Tantivy 除 `tantivy-poc` 的每书索引外，还提供 **N2 单索引 + `document_id`/`library_id`/多值 `collection_ids` 四级 scope**，以及 **按用户/书库的多索引分片路由**（`tantivy_shard.py`）。逐查询结果见 [`db-modes/results/REPORT.md`](db-modes/results/REPORT.md)，横向对比见 [`db-modes/results/COMPARISON.md`](db-modes/results/COMPARISON.md)；Groonga 专项见 [`db-modes/results-limited/groonga-512/VALIDATION.md`](db-modes/results-limited/groonga-512/VALIDATION.md)，PGroonga 专项见 [`db-modes/results-limited/pgroonga-512/VALIDATION.md`](db-modes/results-limited/pgroonga-512/VALIDATION.md)，Tantivy N2 见 [`db-modes/results-limited/tantivy-n2/VALIDATION.md`](db-modes/results-limited/tantivy-n2/VALIDATION.md)，分片路由见 [`db-modes/results-limited/tantivy-shard/`](db-modes/results-limited/tantivy-shard/)。
