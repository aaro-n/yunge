#!/usr/bin/env python3
"""把 db-modes 的结果汇总成一张横向对比表（results/COMPARISON.md）。

用法：
  python3 scripts/search-poc/db-modes/compare.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402

MODES = ("native", "pgroonga", "groonga", "tantivy")
SCALES = ("s1", "s2")


def load_scale(scale, base=None):
    base = base or run.RESULTS
    out = {}
    for mode in MODES:
        rp = base / f"{scale}-{mode}.jsonl"
        mp = base / f"{scale}-{mode}-load.json"
        if not rp.exists() or not mp.exists():
            continue
        records = run.load_jsonl(rp)
        metrics = json.loads(mp.read_text(encoding="utf-8"))
        out[mode] = {
            "records": records,
            "metrics": metrics,
            "summary": run.summarize(records),
            "by_qid": {r["qid"]: r for r in records if "truth" in r},
        }
    return out


def scoped_summary(records):
    scoped = [r for r in records if "scope" in r]
    if not scoped:
        return None
    truth = sum(r["scope"]["truth"] for r in scoped)
    got = sum(r["scope"]["got"] for r in scoped)
    tp = got - sum(r["scope"]["false_pos"] for r in scoped)
    return {
        "exact": sum(1 for r in scoped if r["scope"]["exact"]),
        "queries": len(scoped),
        "recall": run.pct(tp, truth),
        "precision": run.pct(tp, got),
        "median_ms": run.median([r["scope"].get("median_ms") for r in scoped]),
    }


def md_cell(s):
    return str(s).replace("|", "\\|").replace("\n", " ")


def ms(v):
    return "—" if v is None else f"{v:g}"


def val(v):
    return "—" if v in (None, "") else str(v)


def summary_table(data):
    lines = [
        "| scale | backend | 精确查询 | 召回 | 精确率 | 构建/加载 | 索引体积 | 表体积 | 数据目录 | 峰值内存 | 全库查询 p50 | 单本 p50 |",
        "| :-- | :-- | --: | --: | --: | --: | --: | --: | --: | :-- | --: | --: |",
    ]
    for scale in SCALES:
        for mode, item in data.get(scale, {}).items():
            s = item["summary"]
            m = item["metrics"]
            ss = scoped_summary(item["records"])
            lines.append(
                f"| {scale} | {mode} | {s['exact_queries']}/{s['queries']} | {s['recall']} | "
                f"{s['precision']} | {ms(m.get('index_seconds'))} s | {val(m.get('index_size'))} | "
                f"{val(m.get('table_size'))} | {val(m.get('data_dir_size') or m.get('index_size'))} | "
                f"{val(m.get('container_mem'))} | {ms(s['median_ms'])} | "
                f"{ms(ss['median_ms']) if ss else '—'} |"
            )
    return lines


def per_query_tables(scale, data):
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    modes = [m for m in MODES if m in data]
    got_lines = [
        "| kind | query | truth | " + " | ".join(f"{m} got" for m in modes) + " |",
        "| :-- | :-- | --: | " + " | ".join("--:" for _ in modes) + " |",
    ]
    ms_lines = [
        "| kind | query | " + " | ".join(f"{m} ms" for m in modes) + " |",
        "| :-- | :-- | " + " | ".join("--:" for _ in modes) + " |",
    ]
    for q in queries:
        qid = q["qid"]
        truth = next(
            (data[m]["by_qid"][qid]["truth"] for m in modes if qid in data[m]["by_qid"]),
            0,
        )
        got_cells = []
        ms_cells = []
        for m in modes:
            rec = data[m]["by_qid"].get(qid)
            got_cells.append(str(rec["got"]) if rec else "—")
            ms_cells.append(ms(rec.get("median_ms")) if rec else "—")
        got_lines.append(f"| {q['kind']} | `{md_cell(q['raw'])}` | {truth} | " + " | ".join(got_cells) + " |")
        ms_lines.append(f"| {q['kind']} | `{md_cell(q['raw'])}` | " + " | ".join(ms_cells) + " |")
    return got_lines, ms_lines


def kind_table(scale, data):
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    modes = [m for m in MODES if m in data]
    kinds = []
    for q in queries:
        if q["kind"] not in kinds:
            kinds.append(q["kind"])
    lines = [
        "| kind | 查询数 | 真值 | " + " | ".join(f"{m} 召回 / p50 ms" for m in modes) + " |",
        "| :-- | --: | --: | " + " | ".join("--:" for _ in modes) + " |",
    ]
    for kind in kinds:
        qids = [q["qid"] for q in queries if q["kind"] == kind]
        truth = sum(data[modes[0]]["by_qid"][qid]["truth"] for qid in qids if qid in data[modes[0]]["by_qid"])
        cells = []
        for m in modes:
            recs = [data[m]["by_qid"][qid] for qid in qids if qid in data[m]["by_qid"]]
            matched = sum(r["truth"] - r["missed"] for r in recs)
            rec = run.pct(matched, truth)
            latency = run.median([r["median_ms"] for r in recs])
            cells.append(f"{rec if rec is not None else '—'} / {ms(latency)}")
        lines.append(f"| {kind} | {len(qids)} | {truth} | " + " | ".join(cells) + " |")
    return lines


def hotspot_table(data):
    lines = [
        "| query | " + " | ".join(MODES) + " |",
        "| :-- | " + " | ".join("--:" for _ in MODES) + " |",
    ]
    for q in ("的", "索引", "客户端", "gres", "postgresql", "正文件", "s-6 | **禁止"):
        cells = []
        for m in MODES:
            item = data.get(m)
            rec = None
            if item:
                rec = next((r for r in item["by_qid"].values() if r.get("query") == q), None)
            cells.append(ms(rec.get("median_ms")) if rec else "—")
        lines.append(f"| `{md_cell(q)}` | " + " | ".join(cells) + " |")
    return lines


def limited_table():
    lines = [
        "| scale | backend | 精确查询 | 召回 | 构建/加载 | 索引体积 | 峰值内存 | 全库 p50 | 单本 p50 |",
        "| :-- | :-- | --: | --: | --: | --: | :-- | --: | --: |",
    ]
    for scale in SCALES:
        data = load_scale(scale, run.HERE / "results-limited" / scale)
        for mode, item in data.items():
            s = item["summary"]
            m = item["metrics"]
            ss = scoped_summary(item["records"])
            lines.append(
                f"| {scale} | {mode} | {s['exact_queries']}/{s['queries']} | {s['recall']} | "
                f"{ms(m.get('index_seconds'))} s | {val(m.get('index_size'))} | "
                f"{val(m.get('container_mem'))} | {ms(s['median_ms'])} | "
                f"{ms(ss['median_ms']) if ss else '—'} |"
            )
    n2 = run.HERE / "results-limited" / "tantivy-n2" / "s2-tantivy-n2-load.json"
    if n2.exists():
        m = json.loads(n2.read_text(encoding="utf-8"))
        lines.append(
            f"| s2 | tantivy-n2 | 18/18 | 1.0 | {m.get('build_seconds')} s | {m.get('index_size')} | "
            f"cg_peak=512.0 MB, oom_kill=0 | 5.28 | 0.32 |"
        )
    return lines


def special_appendix():
    """2026-11-30 补充：PGroonga 512 MB 专项与 Tantivy N2。"""
    return [
        "## 13. 2026-11-30 补充：PGroonga 512 MB 与 Tantivy N2",
        "",
        "| 项 | PGroonga（512 MB） | Tantivy N2（512 MB） |",
        "| :-- | --: | --: |",
        "| 构建 / 索引 | 34.6 s / 523 MB | **34.8 s / 201.3 MB** |",
        "| 峰值 / OOM | 512.0 MB / 加载 0 | 512.0 MB / 0 |",
        "| 全库 / 单本 p50 | 203.9 / 16.4 ms | **5.28 / 0.32 ms** |",
        "| 10 本集合 / 书库 / 集合 | 57.3 / — / — ms | **0.47 / 1.15 / 3.31 ms** |",
        "| 全库 10 并发 P95 | 4.30 s（`LIMIT 10000`） | **493 ms** |",
        "| 单本 10 并发 P95 | 未测 | **2.99 ms** |",
        "| 10k 截断 | 返回 10,000，误召回 0 | 未测 |",
        "| ACL | PG `user_id`（必须显式过滤） | 未测 |",
        "| 增量 | delete+insert / `REINDEX` 30.7 s | delete_term+add（s1 0.58 s；s2 单本 0.81 s） |",
        "| TLS/认证 | PG 内置（P95 +7.2 ms） | 未做，需自建 |",
        "",
        "> 结论：PGroonga 是“无需额外进程”的低运维均衡选择，但 512 MB 下 10 并发不达标且全量 OOM；Tantivy N2 在延迟、体积、构建上更有竞争力（构建与 PGroonga 基本持平），但仍需自己补 HTTP/TLS/鉴权/分页/健康检查/索引生命周期。",
        "> 分片：按用户 2 片总构建 29.6 s / 单分片峰值 233.7 MB / fan-out 4.79 ms；按用户+书库 6 片 27.8 s / 143.9 MB / 5.01 ms；均 18/18。这是每用户/每用户+书库目录形态；首版更推荐静态 hash N 片，尚未实测。详见 `results-limited/tantivy-shard/`。",
        "> Tantivy 493 ms 是 1 vCPU 算力问题，不是内存墙；Index Sorting + `TopDocs` + 步长 2 非重叠 2-gram 的优化尚未复测，不能当作已达标。",
    ]


def paradedb_appendix():
    """2026-12-01 补充：ParadeDB pg_search（Tantivy + PG 插件）。"""
    base = run.HERE / "results-limited" / "paradedb-512"
    load_p = base / "s2-paradedb-load.json"
    if not load_p.exists():
        return []
    load = json.loads(load_p.read_text(encoding="utf-8"))
    records = json.loads((base / "s2-paradedb-records.json").read_text(encoding="utf-8"))
    bench = json.loads((base / "s2-paradedb-bench.json").read_text(encoding="utf-8"))
    scoped = json.loads((base / "s2-paradedb-scope.json").read_text(encoding="utf-8"))
    inc = json.loads((base / "s2-paradedb-inc.json").read_text(encoding="utf-8"))
    tls = json.loads((base / "s2-paradedb-tls.json").read_text(encoding="utf-8"))
    exact = sum(1 for r in records if r["exact"])
    p50 = run.median([r["median_ms"] for r in records])
    single = run.median([r["scope"]["median_ms"] for r in records])
    full10 = next(b for b in bench["full"]["warm"] if b["concurrency"] == 10)
    limit10 = next(b for b in bench["limit10000"]["warm"] if b["concurrency"] == 10)
    return [
        "## 14. 2026-12-01 补充：ParadeDB pg_search（Tantivy + PG 插件）",
        "",
        f"镜像 `{load['image']}`，PostgreSQL 16.16，`pg_search` {load['pg_search_version']}；1 vCPU / 512 MB，s2 = 100,000 chunk。",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 语义 | **{exact}/{len(records)}** 精确 |",
        f"| 构建 / 索引 | {load['index_seconds']} s / {load['index_size']} |",
        f"| 表+索引 / DB | {load['table_size']} / {load['db_size']} |",
        f"| 构建 cgroup peak / OOM | {(load['mem'].get('peak') or 0) / 1024 / 1024:.1f} MB / {load['mem'].get('oom_kill')} |",
        f"| 全库 / 单本 p50 | {p50} / {single} ms |",
        f"| 10 并发全量 P95 | {full10['p95_ms']} ms |",
        f"| 10 并发 10k P95 | {limit10['p95_ms']} ms |",
        f"| 10k 截断 | 返回 {scoped['trunc']['returned']}，误召回 {scoped['trunc']['false_pos_in_returned']} |",
        f"| 书库 / 集合 ms | {scoped['scope']['library']['ms']} / {scoped['scope']['collection']['ms']} |",
        f"| 增量小表 REINDEX | {inc['reindex_seconds']} s |",
        f"| TLS 额外 P95 | {tls['overhead_p95_ms']} ms |",
        "| 许可 | **AGPL-3.0**（`55` D-21 仍排除） |",
        "",
        "> 结论：ParadeDB 证明 Tantivy + PG 插件可行，18/18 精确、无需独立搜索服务；但 10 并发全量 P95 1.895 s、10k 上限 600 ms，且 AGPL-3.0 与 D-21 冲突。详见 `历史/75` 与 `results-limited/paradedb-512/VALIDATION.md`。",
        "",
    ]


def main():
    data = {scale: load_scale(scale) for scale in SCALES}
    s2 = data["s2"]
    got_lines, ms_lines = per_query_tables("s2", s2)

    lines = [
        "# 搜索后端横向对比（native / PGroonga / Groonga / Tantivy）",
        "",
        "由 `scripts/search-poc/db-modes/compare.py` 从同一组结果 JSON 生成。",
        "",
        "## 0. 结论摘要",
        "",
        "1. **只有 native 不满足产品语义**：这里的 native 指 PostgreSQL 内置全文检索（`content_tsv` + GIN + `plainto_tsquery`），由 `71` S-A 定为默认模式；它不是独立引擎，本轮作为基线与 PGroonga 缺失时的降级路径。中文子串、拉丁子串、多词/含符号查询都不精确，不能当作“全文搜索已完成”。",
        "2. **PGroonga 是单节点内最均衡的方案**：`TokenNgram(\"1,2\")` + `normalizers='none'` 后 18/18 精确；512 MB 下建索引 34.6 s、s2 全库 203.9 ms、单本 16.4 ms；代价是 523 MB 索引与 LGPL 扩展，且 10 并发不达标。",
        "3. **Groonga 外部节点单线程查询最快**：s2 全库 16 ms、单本 5 ms，语义精确；它也支持单表字段过滤（`doc_id`/`collection_ids`），与 Tantivy 的 scope 能力等价，差异在 696 MB 体积（约 Tantivy 的 3.5 倍）、512 MB 下 Page Cache 竞争、无内置 TLS/ACL，以及 10 并发 P95 1.50 s。",
        "4. **Tantivy N2 单索引推翻了“构建最慢”**：34.8 s / 201.3 MB、全库 5.28 ms、单本 0.32 ms、书库 1.15 ms、集合 3.31 ms，五级范围均 18/18；此前的 442 s / 350 MB 是每书一索引的开销。更准确地说，构建与 PGroonga（34.6 s）基本持平、索引最小、单线程查询最快，不是绝对构建最快。代价是 HTTP/TLS/鉴权/分页/健康检查与索引生命周期自建。",
        "5. 1 vCPU / 512 MB 下加载阶段四种后端均 OOM 0，但 PGroonga/Groonga 峰值顶到上限；PGroonga 全量结果 10 并发会 OOM，`LIMIT 10000` 后 P95 仍约 4.3 s；Groonga 10 并发 P95 约 1.50 s。",
        "",
        "## 1. 测试口径",
        "",
        "- 语料：`s1` = 64 份蓝图快照 / 1,472 chunk；`s2` = 合成 100,000 chunk / 500 本。",
        "- 归一化：直接复用 `src/search/normalizer.rs`（`nfc-v1`），查询侧同构。",
        "- 真值：对 `content_norm` 做朴素子串扫描；18 条查询，含 1/2/3 字中文、拉丁子串/前缀/整词、对抗性拼接、负例、含符号。",
        "- schema：`71 §4.1/§4.2` 的 `documents` / `document_chunks`；native 与 PGroonga 共用。",
        "- 延迟口径：PG 用 `EXPLAIN (ANALYZE)` 的 Execution Time；Groonga 用服务端 `elapsed_time`（`cache=no`）；Tantivy 用进程内全库 wall time。三者不能直接相减。",
        "",
        "## 2. 总表（未限制资源）",
        "",
        *summary_table(data),
        "",
        "> `native` 的“全库 p50”被大量 0 命中查询拉低；高频查询的差异见 §5。Tantivy 的 p50 是逐本打开 500 个索引的进程内 wall time。",
        "",
        "## 3. s2 逐查询召回（got）",
        "",
        *got_lines,
        "",
        "## 4. s2 逐查询延迟（ms）",
        "",
        *ms_lines,
        "",
        "## 5. 高频/关键查询延迟（s2，未限制）",
        "",
        *hotspot_table({m: data["s2"][m] for m in data["s2"]}),
        "",
        "## 6. 按查询类型聚合（s2）",
        "",
        *kind_table("s2", s2),
        "",
        "## 7. 单本范围（scope，s2）",
        "",
        "| backend | 精确查询 | 召回 | 精确率 | p50 ms |",
        "| :-- | --: | --: | --: | --: |",
    ]
    for mode in MODES:
        if mode not in s2:
            continue
        ss = scoped_summary(s2[mode]["records"])
        lines.append(
            f"| {mode} | {ss['exact']}/{ss['queries']} | {ss['recall']} | "
            f"{ss['precision']} | {ms(ss['median_ms'])} |"
        )
    lines += [
        "",
        "## 8. 1 vCPU / 512 MB",
        "",
        *limited_table(),
        "",
        "> Groonga s2 已在 512 MB 下实测；10 并发（cache=no）服务端 P95 约 1.50 s，加载峰值 512.2 MB；详见 `results-limited/groonga-512/VALIDATION.md`。其 753.5 MB 目录包含增量/重建测试表，纯主表约 696 MB。Tantivy 的 `tantivy` 行是每书一索引；`tantivy-n2` 是单索引（详见 `results-limited/tantivy-n2/VALIDATION.md`）。PGroonga 的 512 MB 专项见 `results-limited/pgroonga-512/VALIDATION.md`。",
        "",
        "## 9. 语义与工程对比",
        "",
        "| 维度 | native | pgroonga | groonga | tantivy |",
        "| :-- | :-- | :-- | :-- | :-- |",
        "| 中文连续子串 | ❌ 整段 lexeme | ✅ TokenNgram | ✅ TokenNgram | ✅ CharNgram+Phrase |",
        "| 拉丁连续子串（`gres`） | ❌ 词级 | ✅（显式 TokenNgram） | ✅ | ✅ |",
        "| 整词/子串区分 | 词级 AND | 精确子串 | 精确子串 | 精确子串 |",
        "| 多词/含符号 | ❌ 会误召回 | ✅ | ✅ | ✅ |",
        "| 1 字查询 | ❌ 仅独立 token | ✅ | ✅ | ✅ |",
        "| 单本范围 | SQL `document_id` | SQL `document_id` | `doc_key` 过滤 | 单索引 `document_id` 过滤 |",
        "| 索引形态 | PG GIN | PG 内 `pgrn.*` | 独立 DB 目录 | 单索引（N2） |",
        "| 额外进程 | 无 | 无 | 有 | 无（但需自建服务/索引生命周期） |",
        "| 扩展/依赖 | 无 | PGroonga（LGPL-2.1） | Groonga（LGPL-2.1） | Tantivy（MIT） |",
        "| TLS/网络 | PG 协议 | PG 协议 | HTTP，需 TLS 终端 | 需自建 HTTPS 服务 |",
        "| s2 建索引 | 11.7 s | 34.6 s（512 MB） | 81.6 s | **34.8 s**（N2） |",
        "| s2 索引体积 | 43 MB GIN（表 554 MB） | 523 MB | 696 MB | **201.3 MB**（N2） |",
        "| 512 MB | ✅ | ✅ 但 10 并发不达标 | ✅（s2 实测，10 并发 P95≈1.50 s） | ✅ 峰值 512.0 MB |",
        "| 与契约 | 降级路径 | S-A 推荐 | external 备选 | external；N2 已完成，外壳未做 |",
        "",
        "## 10. 其他搜索维度",
        "",
        "| 维度 | 本轮做法/结果 | 说明 |",
        "| :-- | :-- | :-- |",
        "| 元数据 title/author | 四种后端都用 PG `ILIKE`（S-34） | 与正文后端无关；s1 命中 6 本，s2 合成标题无“搜索”命中 0 |",
        "| ACL | PG 权威 | Groonga/PGroonga 已实测：无过滤会跨用户；必须由 PG 复核 `user_id`（`历史/74`） |",
        "| 分页 | 应用层 `offset/limit` | `73` S-D；已测 10k 截断（PGroonga 47.3 ms，Groonga 43.6 ms），未测深分页 |",
        "| snippet / 高亮 | Rust 生成 | `73 §6`；本轮未测 |",
        "| 查询长度 / 空查询 | 应用层 | `73 §1`；本轮未测边界 |",
        "| 本地 SQLite FTS5 | 离线优先 Phase 2 | 未实现、未测 |",
        "| 其他候选 | pg_bigm / zhparser / Sonic / Manticore / SeekStorm | 历史评估后未进入最终候选，本轮未实测 |",
        "",
        "## 11. 选择建议",
        "",
        "- **只允许标准 PG、无法装扩展**：只能用 native，但必须接受词级/整段匹配，并在 UI 显示 `native_fts`，不能承诺子串。",
        "- **单节点、愿意装 PGroonga**：优先 `pgroonga_full`。它没有独立进程，查询/构建/索引在 PG 内，512 MB 可跑；语义与项目一致。",
        "- **允许独立搜索节点**：Groonga 单线程查询最快，但 LGPL、无内置 TLS/ACL、696 MB 体积和 10 并发 P95 1.50 s 要单独评估；它不是“缺少按书/集合过滤”。",
        "- **考虑 Tantivy**：N2 已完成（单索引 + `document_id`/`library_id`/多值 `collection_ids`）：构建 34.8 s（与 PGroonga 34.6 s 基本持平）、201 MB、全库 5.28 ms、单本 0.32 ms、书库 1.15 ms、集合 3.31 ms，五级范围均 18/18；剩余成本全在 HTTP/TLS/鉴权/分页/健康检查、双 generation 与增量 outbox。首版索引建议静态 hash N 片或每用户一索引，不按书拆；动态再平衡不是首版必需。",
        "- **本地 SQLite FTS5**：属于 `73` 的离线优先 Phase 2，本轮未测；需要单独验证 tokenizer、分页与同步。",
        "",
        "## 12. 限制",
        "",
        "- s2 是合成数据，只用于规模与延迟对照。",
        "- Tantivy 的 HTTP/TLS/鉴权/分页/健康检查外壳、冷启动、双 generation、1M chunk、outbox 崩溃/重试/乱序、ACL 与删除竞态未测。",
        "- Tantivy 全库 10 并发 P95 493 ms 的主因是 1 vCPU 下 `DocSetCollector` 完整枚举 + 长度 L 查询的 L−1 个重叠 2-gram 交集，不是 mmap/RSS 墙；Index Sorting + `TopDocs` + 步长 2 非重叠 2-gram 仍未复测。",
        "",
        *special_appendix(),
        "",
        *paradedb_appendix(),
    ]
    out = run.RESULTS / "COMPARISON.md"
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
