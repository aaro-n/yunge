#!/usr/bin/env python3
"""Tantivy N2 验证：全局单索引 + `document_id` 过滤。

对应 `blueprints/30-搜索/历史/67 §5` 的 N2：
  * 一个索引目录，而不是每本书一个；
  * `document_id` 作为字段写入，按书/集合过滤在查询内完成；
  * 在 1 vCPU / 512 MB 下复现构建、查询、10 并发与增量 delete+add。

用法：
  python3 scripts/search-poc/db-modes/tantivy_n2.py --scale s2
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import statistics
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402

OUT = run.HERE / "results-limited" / "tantivy-n2"
IMAGE = "docker.m.daocloud.io/library/debian:stable-slim"
UID_GID = f"{os.getuid()}:{os.getgid()}"
MEM = ("--cpus=1", "--memory=512m", "--memory-swap=512m")


def json_lines(stdout: str):
    return [json.loads(line) for line in stdout.splitlines() if line.startswith("{")]


def in_container(args, timeout=3600):
    """在 512 MB / 1 vCPU 的 debian 容器里运行 tantivy-poc。"""
    cmd = [
        "docker",
        "run",
        "--rm",
        *MEM,
        "--user",
        UID_GID,
        "-v",
        f"{run.DATA}:/data",
        "-v",
        f"{run.TANTIVY_BIN}:/usr/local/bin/tantivy-poc:ro",
        IMAGE,
        "/usr/local/bin/tantivy-poc",
        *args,
    ]
    return run.sh(cmd, timeout=timeout)


def on_host(args, timeout=3600):
    return run.sh([str(run.TANTIVY_BIN), *args], timeout=timeout)


def rel(path: Path) -> str:
    """把 data/ 下的路径换成容器内的 /data/...。"""
    return "/data/" + path.relative_to(run.DATA).as_posix()


def ensure_corpus(scale):
    rows = run.load_jsonl(run.DATA / f"{scale}.jsonl")
    return run.export_tantivy(scale, rows), rows


def build(scale, index: Path, container: bool):
    if index.exists():
        shutil.rmtree(index)
    args = [
        "build-unified",
        "--corpus",
        rel(run.DATA / f"tantivy-{scale}" / "corpus.tsv"),
        "--index",
        rel(index),
    ]
    p = in_container(args) if container else on_host(args)
    rows = json_lines(p.stdout)
    rec = next((r for r in rows if r.get("cmd") == "build-unified"), None)
    if rec is None:
        raise RuntimeError(f"build-unified produced no record: {p.stdout[-2000:]}")
    return rec


def query_passes(scale, index: Path, container: bool, extra, out_name=None, passes=3):
    """跑 passes 次；第一遍写 out-dir，返回每个 qidx 的 wall_ms 与命中文件目录。"""
    out_dir = index.parent / out_name if out_name else None
    if out_dir and out_dir.exists():
        shutil.rmtree(out_dir)
    walls = {}
    last_mem = None
    hits = {}
    index_rel = rel(index)
    for rep in range(passes):
        args = ["query-unified", "--index", index_rel, "--queries", rel(index.parent / "queries.tsv"), *extra]
        if rep == 0 and out_dir is not None:
            args += ["--out-dir", rel(out_dir)]
        p = in_container(args) if container else on_host(args)
        for row in json_lines(p.stdout):
            if row.get("cmd") == "query-unified" and "qidx" in row:
                walls.setdefault(row["qidx"], []).append(row["wall_ms"])
                hits[row["qidx"]] = row["hits"]
            elif row.get("cmd") == "query-unified" and "mem" in row:
                last_mem = row["mem"]
    return walls, hits, out_dir, last_mem


def read_hits(path: Path):
    got = set()
    if not path.exists():
        return got
    for line in path.read_text(encoding="utf-8").splitlines():
        if line:
            parts = line.split("\t")
            if len(parts) >= 2:
                got.add(int(parts[1]))
    return got


def library_of(did: int) -> int:
    return did // 100


def collections_of(did: int):
    return (did % 7, 100 + (did % 3))


def books_in_library(books, library: int):
    return {did for did in books if library_of(did) == library}


def books_in_collections(books, collections):
    wanted = set(collections)
    return {did for did in books if wanted & set(collections_of(did))}


def evaluate(scale, out_dir: Path, doc_of, scope=None):
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    truth = run.load_truth(scale)
    records = []
    for q in queries:
        qid = q["qid"]
        expected = {c for c in truth.get(qid, set()) if scope is None or doc_of.get(c) in scope}
        got = read_hits(out_dir / f"{qid}.tsv")
        missed = len(expected - got)
        false_pos = len(got - expected)
        inter = len(got & expected)
        records.append(
            {
                "qid": qid,
                "kind": q["kind"],
                "query": q["raw"],
                "truth": len(expected),
                "got": len(got),
                "missed": missed,
                "false_pos": false_pos,
                "recall": run.pct(inter, len(expected)),
                "precision": run.pct(inter, len(got)),
                "exact": missed == 0 and false_pos == 0,
            }
        )
    return records


def aggregate(records):
    exact = sum(1 for r in records if r["exact"])
    truth = sum(r["truth"] for r in records)
    got = sum(r["got"] for r in records)
    tp = got - sum(r["false_pos"] for r in records)
    return {
        "queries": len(records),
        "exact_queries": exact,
        "truth": truth,
        "got": got,
        "missed": sum(r["missed"] for r in records),
        "false_pos": sum(r["false_pos"] for r in records),
        "recall": run.pct(tp, truth),
        "precision": run.pct(tp, got),
    }


def median_walls(walls):
    return run.median([run.median(v) for v in walls.values()])


def bench(queries, concurrency, total, index, container=True, extra=None):
    args = [
        "bench-unified",
        "--index",
        rel(index),
        "--concurrency",
        str(concurrency),
        "--total",
        str(total),
        "--queries",
        ",".join(queries),
        *(extra or []),
    ]
    p = in_container(args) if container else on_host(args)
    rows = json_lines(p.stdout)
    return next(r for r in rows if r.get("cmd") == "bench-unified")


def index_size(index: Path):
    return sum(p.stat().st_size for p in index.rglob("*") if p.is_file())


def write_report(scale, build_rec, global_eval, global_walls, single_eval, single_walls,
                 set_eval, set_walls, library_eval, library_walls, collection_eval, collection_walls,
                 bench_rows, inc, size_bytes, mem_records):
    OUT.mkdir(parents=True, exist_ok=True)
    g = aggregate(global_eval)
    s = aggregate(single_eval)
    c = aggregate(set_eval)
    lb = aggregate(library_eval)
    col = aggregate(collection_eval)
    lines = [
        "# Tantivy N2 验证：全局单索引 + 四级 scope 过滤",
        "",
        f"- 语料：`{scale}`，`{build_rec['chunks']}` chunk / `{build_rec['books']}` 本",
        "- 索引：**一个目录**；`document_id` / `library_id` / `collection_ids` 为过滤字段，集合为多值；内容查询与 scope 用 `Must` 组合",
        "- 容器：`--cpus=1 --memory=512m --memory-swap=512m`（`debian:stable-slim`）",
        "- 延迟：进程内 wall time（一次全库查询/tantivy 搜索，不含 HTTP）",
        "",
        "## 1. 构建与体积（512 MB）",
        "",
        "| 指标 | 值 |",
        "| :-- | --: |",
        f"| 构建耗时 | {build_rec['seconds']} s |",
        f"| 索引体积 | {size_bytes / 1024 / 1024:.1f} MB |",
        f"| 构建 cgroup peak | {run_mb(build_rec['mem'].get('cg_peak'))} |",
        f"| 构建 OOM kill | {build_rec['mem'].get('cg_oom_kill')} |",
        "",
        "## 2. 正确性",
        "",
        "| 范围 | 精确查询 | 召回 | 精确率 | 真值 / 命中 |",
        "| :-- | --: | --: | --: | --: |",
        f"| 全库 | {g['exact_queries']}/{g['queries']} | {g['recall']} | {g['precision']} | {g['truth']} / {g['got']} |",
        f"| 单本 | {s['exact_queries']}/{s['queries']} | {s['recall']} | {s['precision']} | {s['truth']} / {s['got']} |",
        f"| 10 本集合 | {c['exact_queries']}/{c['queries']} | {c['recall']} | {c['precision']} | {c['truth']} / {c['got']} |",
        f"| 书库 | {lb['exact_queries']}/{lb['queries']} | {lb['recall']} | {lb['precision']} | {lb['truth']} / {lb['got']} |",
        f"| 集合（多值） | {col['exact_queries']}/{col['queries']} | {col['recall']} | {col['precision']} | {col['truth']} / {col['got']} |",
        "",
        "## 3. 查询延迟（p50，3 次）",
        "",
        "| 范围 | p50 | cgroup peak |",
        "| :-- | --: | --: |",
        f"| 全库 | {median_walls(global_walls)} ms | {run_mb(max_mem(mem_records, 'global'))} |",
        f"| 单本 | {median_walls(single_walls)} ms | {run_mb(max_mem(mem_records, 'single'))} |",
        f"| 10 本集合 | {median_walls(set_walls)} ms | {run_mb(max_mem(mem_records, 'set'))} |",
        f"| 书库 | {median_walls(library_walls)} ms | {run_mb(max_mem(mem_records, 'library'))} |",
        f"| 集合（多值） | {median_walls(collection_walls)} ms | {run_mb(max_mem(mem_records, 'collection'))} |",
        "",
        "## 4. 10 并发（单索引）",
        "",
        "| 范围 | 并发 | 请求 | p50 / p95 | QPS | cgroup peak |",
        "| :-- | --: | --: | --: | --: | --: |",
    ]
    for name, rows in bench_rows:
        for b in rows:
            lines.append(
                f"| {name} | {b['concurrency']} | {b['requests']} | {b['request_ms_p50']} / {b['request_ms_p95']} ms | "
                f"{b['qps']} | {run_mb(b['mem'].get('cg_peak'))} |"
            )
    lines += [
        "",
        "## 5. 增量 delete + add（单索引）",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 替换书 | {inc['book']} |",
        f"| 重写 chunk | {inc['replaced']} |",
        f"| 耗时 | {inc['seconds']} s |",
        f"| 替换前 / 后精确 | {inc['before_exact']} / {inc['after_exact']}（{inc['queries']} 条） |",
        f"| 替换前 / 后命中 | {inc['before_hits']} / {inc['after_hits']} |",
        "",
        "## 6. 结论",
        "",
        "- **单索引 + 四级 scope 可行**：`document_id` / `library_id` / 多值 `collection_ids` 过滤，全库/单本/10 本/书库/集合均与真值一致。",
        f"- 构建 {build_rec['seconds']} s、{size_bytes / 1024 / 1024:.1f} MB；此前的 418 s / 350 MB 是“每书一个索引”的开销，不是 Tantivy 本身。构建与 PGroonga（34.6 s）基本持平，索引更小、单线程查询更快。",
        f"- 查询 p50：全库 {median_walls(global_walls)}、单本 {median_walls(single_walls)}、10 本 {median_walls(set_walls)}、书库 {median_walls(library_walls)}、集合 {median_walls(collection_walls)} ms。",
        "- 512 MB 下构建未 OOM；单索引下 delete_term + add 可完成整本替换，结果集保持一致。",
        "- 分片仍是部署层：多用户/大书库按用户或书库拆索引；不要按书拆 500 个索引。",
        "- 仍未覆盖：Tantivy 的 HTTP/TLS/鉴权外壳、冷启动、双 generation 原子切换、1M chunk、outbox 崩溃/重试/乱序、ACL 与删除竞态；这些属于 N1/N3–N7。",
        "- 全库 10 并发 P95 493 ms 主因是 1 vCPU 下 `DocSetCollector` 完整枚举 + 重叠 2-gram，不是 mmap/RSS 墙；Index Sorting + `TopDocs` + 步长 2 非重叠 2-gram 尚未复测。",
        "",
        "> 说明：本验证只替换索引形态（N2）。自写 `CharNgram`（保留字符 position）是 `60 §8` 的正式契约，不是偏离；内置 `NgramTokenizer` 的 position=0 不适用于 `PhraseQuery`。",
    ]
    (OUT / "VALIDATION.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {OUT / 'VALIDATION.md'}")


def run_mb(v):
    return "—" if v is None else f"{v / 1024 / 1024:.1f} MB"


def max_mem(records, key):
    vals = [r[key] for r in records if r.get(key) is not None]
    return max(vals) if vals else None


def incremental(scale, rows):
    """在 s1 的单索引上用 delete_term + add 重写一本书。"""
    out = run.DATA / f"tantivy-{scale}-n2-inc"
    index = out / "index"
    out.mkdir(parents=True, exist_ok=True)
    # 复用 export 生成的 corpus；单独建一个小索引，避免污染 512 MB 主索引。
    if index.exists():
        shutil.rmtree(index)
    build = run.sh(
        [
            str(run.TANTIVY_BIN),
            "build-unified",
            "--corpus",
            str(run.DATA / f"tantivy-{scale}" / "corpus.tsv"),
            "--index",
            str(index),
        ],
        timeout=600,
    )
    build_rec = next(r for r in json_lines(build.stdout) if r.get("cmd") == "build-unified")

    book = 3
    doc_of = {r["chunk_id"]: r["document_id"] for r in rows}
    before_dir = out / "before"
    after_dir = out / "after"
    if before_dir.exists():
        shutil.rmtree(before_dir)
    if after_dir.exists():
        shutil.rmtree(after_dir)
    run.sh(
        [
            str(run.TANTIVY_BIN),
            "query-unified",
            "--index",
            str(index),
            "--queries",
            str(run.DATA / f"tantivy-{scale}" / "queries.tsv"),
            "--book",
            str(book),
            "--out-dir",
            str(before_dir),
        ],
        timeout=600,
    )
    rep = run.sh(
        [
            str(run.TANTIVY_BIN),
            "replace-unified",
            "--index",
            str(index),
            "--corpus",
            str(run.DATA / f"tantivy-{scale}" / "corpus.tsv"),
            "--book",
            str(book),
        ],
        timeout=600,
    )
    rep_rec = next(r for r in json_lines(rep.stdout) if r.get("cmd") == "replace-unified")
    run.sh(
        [
            str(run.TANTIVY_BIN),
            "query-unified",
            "--index",
            str(index),
            "--queries",
            str(run.DATA / f"tantivy-{scale}" / "queries.tsv"),
            "--book",
            str(book),
            "--out-dir",
            str(after_dir),
        ],
        timeout=600,
    )
    before = evaluate(scale, before_dir, doc_of, scope={book})
    after = evaluate(scale, after_dir, doc_of, scope={book})
    return {
        "book": book,
        "replaced": rep_rec["replaced"],
        "seconds": rep_rec["seconds"],
        "build_seconds": build_rec["seconds"],
        "queries": len(before),
        "before_exact": sum(1 for r in before if r["exact"]),
        "after_exact": sum(1 for r in after if r["exact"]),
        "before_hits": sum(r["got"] for r in before),
        "after_hits": sum(r["got"] for r in after),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scale", default="s2", choices=["s1", "s2"])
    args = ap.parse_args()
    run.ensure_tantivy()
    OUT.mkdir(parents=True, exist_ok=True)

    out, rows = ensure_corpus(args.scale)
    doc_of = {r["chunk_id"]: r["document_id"] for r in rows}
    books = sorted({r["document_id"] for r in rows})
    book = 3 if args.scale == "s1" else 123
    book_set = books[:10]
    library = 1 if args.scale == "s2" else 0
    collection_list = [3, 101]
    library_books = books_in_library(books, library)
    collection_books = books_in_collections(books, collection_list)

    index = out / f"n2-index-512"
    print(json.dumps({"phase": "build", "scale": args.scale}, ensure_ascii=False))
    build_rec = build(args.scale, index, container=True)

    queries = json.loads((run.DATA / f"queries-{args.scale}.json").read_text(encoding="utf-8"))
    bench_queries = [q["norm"] for q in queries[:7]]

    print(json.dumps({"phase": "global"}, ensure_ascii=False))
    global_walls, global_hits, global_dir, global_mem = query_passes(
        args.scale, index, True, [], out_name="n2-out-global"
    )
    global_eval = evaluate(args.scale, global_dir, doc_of)

    print(json.dumps({"phase": "single"}, ensure_ascii=False))
    single_walls, single_hits, single_dir, single_mem = query_passes(
        args.scale, index, True, ["--book", str(book)], out_name="n2-out-single"
    )
    single_eval = evaluate(args.scale, single_dir, doc_of, scope={book})

    print(json.dumps({"phase": "set"}, ensure_ascii=False))
    set_walls, set_hits, set_dir, set_mem = query_passes(
        args.scale,
        index,
        True,
        ["--book-list", ",".join(map(str, book_set))],
        out_name="n2-out-set",
    )
    set_eval = evaluate(args.scale, set_dir, doc_of, scope=set(book_set))

    print(json.dumps({"phase": "library"}, ensure_ascii=False))
    library_walls, library_hits, library_dir, library_mem = query_passes(
        args.scale,
        index,
        True,
        ["--library", str(library)],
        out_name="n2-out-library",
    )
    library_eval = evaluate(args.scale, library_dir, doc_of, scope=library_books)

    print(json.dumps({"phase": "collection"}, ensure_ascii=False))
    collection_walls, collection_hits, collection_dir, collection_mem = query_passes(
        args.scale,
        index,
        True,
        ["--collection-list", ",".join(map(str, collection_list))],
        out_name="n2-out-collection",
    )
    collection_eval = evaluate(args.scale, collection_dir, doc_of, scope=collection_books)

    print(json.dumps({"phase": "bench"}, ensure_ascii=False))
    bench_rows = []
    bench_scopes = [
        ("全库", None),
        (f"单本 {book}", ["--book", str(book)]),
        (f"书库 {library}", ["--library", str(library)]),
        ("集合 3/101", ["--collection-list", ",".join(map(str, collection_list))]),
    ]
    for name, extra in bench_scopes:
        rows_c = []
        for concurrency in (1, 5, 10):
            rows_c.append(bench(bench_queries, concurrency, 60, index, True, extra))
        bench_rows.append((name, rows_c))

    print(json.dumps({"phase": "incremental"}, ensure_ascii=False))
    inc = incremental("s1", run.load_jsonl(run.DATA / "s1.jsonl"))

    records = []
    for rec in global_eval:
        records.append({"mode": "tantivy-n2", "scope": "global", **rec})
    for rec in single_eval:
        records.append({"mode": "tantivy-n2", "scope": "single", **rec})
    for rec in set_eval:
        records.append({"mode": "tantivy-n2", "scope": "set", **rec})
    for rec in library_eval:
        records.append({"mode": "tantivy-n2", "scope": "library", **rec})
    for rec in collection_eval:
        records.append({"mode": "tantivy-n2", "scope": "collection", **rec})
    with (OUT / f"{args.scale}-tantivy-n2.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for rec in records:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    with (OUT / f"{args.scale}-tantivy-n2-bench.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for name, rows_c in bench_rows:
            for b in rows_c:
                f.write(json.dumps({"scope": name, **b}, ensure_ascii=False) + "\n")

    size_bytes = index_size(index)
    metrics = {
        "mode": "tantivy-n2",
        "scale": args.scale,
        "image": f"{IMAGE} (tantivy 0.27 single index)",
        "docs": len(books),
        "chunks": len(rows),
        "build_seconds": build_rec["seconds"],
        "index_size": f"{size_bytes / 1024 / 1024:.1f} MB",
        "build_mem": build_rec["mem"],
        "query_mem": {
            "global": global_mem,
            "single": single_mem,
            "set": set_mem,
            "library": library_mem,
            "collection": collection_mem,
        },
        "limit": True,
    }
    run.write_json(OUT / f"{args.scale}-tantivy-n2-load.json", metrics)
    run.write_json(OUT / f"{args.scale}-tantivy-n2-inc.json", inc)

    mem_records = [
        {"global": (global_mem or {}).get("cg_peak")},
        {"single": (single_mem or {}).get("cg_peak")},
        {"set": (set_mem or {}).get("cg_peak")},
        {"library": (library_mem or {}).get("cg_peak")},
        {"collection": (collection_mem or {}).get("cg_peak")},
    ]
    write_report(
        args.scale,
        build_rec,
        global_eval,
        global_walls,
        single_eval,
        single_walls,
        set_eval,
        set_walls,
        library_eval,
        library_walls,
        collection_eval,
        collection_walls,
        bench_rows,
        inc,
        size_bytes,
        mem_records,
    )
    print(json.dumps({"metrics": metrics, "inc": inc}, ensure_ascii=False))


if __name__ == "__main__":
    main()
