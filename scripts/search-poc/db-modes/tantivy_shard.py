#!/usr/bin/env python3
"""Tantivy 分片路由 PoC：按用户 / 用户+书库拆多个索引。

分片粒度（不按书）：
  * user          ：每个用户一个索引；书库/集合用索引内字段过滤
  * user-library  ：每个 (user, library) 一个索引；查询直接路由到目标分片

s2 的合成映射：
  user_id    = document_id // 250   （2 个用户）
  library_id = document_id // 100   （5 个书库；与 build-unified 的映射一致）
  collection_ids = [did % 7, 100 + did % 3]

用法：
  python3 scripts/search-poc/db-modes/tantivy_shard.py --scale s2 --mode user
  python3 scripts/search-poc/db-modes/tantivy_shard.py --scale s2 --mode user-library
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402
import tantivy_n2 as t2  # noqa: E402

OUT = run.HERE / "results-limited" / "tantivy-shard"
USER_SIZE = 250
LIBRARY_SIZE = 100


def user_of(did: int) -> int:
    return did // USER_SIZE


def library_of(did: int) -> int:
    return did // LIBRARY_SIZE


def shard_key(did: int, mode: str) -> str:
    if mode == "user":
        return f"user_{user_of(did)}"
    if mode == "user-library":
        return f"u{user_of(did)}-lib{library_of(did)}"
    raise ValueError(f"unknown mode: {mode}")


def shard_scope(key: str, books, mode: str):
    if mode == "user":
        uid = int(key.split("_", 1)[1])
        return {did for did in books if user_of(did) == uid}
    uid, lib = key.split("-")
    uid = int(uid[1:])
    lib = int(lib[3:])
    return {did for did in books if user_of(did) == uid and library_of(did) == lib}


def split_corpus(scale, books, mode):
    src = run.DATA / f"tantivy-{scale}" / "corpus.tsv"
    root = run.DATA / f"tantivy-{scale}" / "shards" / mode
    if root.exists():
        shutil.rmtree(root)
    root.mkdir(parents=True, exist_ok=True)
    handles = {}
    try:
        with src.open(encoding="utf-8") as f:
            for line in f:
                if not line.strip():
                    continue
                _, did_s, _ = line.split("\t", 2)
                did = int(did_s)
                key = shard_key(did, mode)
                if key not in handles:
                    d = root / key
                    d.mkdir(parents=True, exist_ok=True)
                    handles[key] = (d / "corpus.tsv").open("w", encoding="utf-8", newline="\n")
                handles[key].write(line if line.endswith("\n") else line + "\n")
    finally:
        for h in handles.values():
            h.close()
    return root, sorted(handles)


def build_shard(scale, root, key, queries_file):
    shard_dir = root / key
    index = shard_dir / "index"
    if index.exists():
        shutil.rmtree(index)
    args = [
        "build-unified",
        "--corpus",
        t2.rel(shard_dir / "corpus.tsv"),
        "--index",
        t2.rel(index),
    ]
    p = t2.in_container(args)
    rec = next(r for r in t2.json_lines(p.stdout) if r.get("cmd") == "build-unified")
    return index, rec


def query_shard(index, queries_file, extra, out_name):
    out_dir = index.parent / out_name
    if out_dir.exists():
        shutil.rmtree(out_dir)
    args = [
        "query-unified",
        "--index",
        t2.rel(index),
        "--queries",
        t2.rel(queries_file),
        *extra,
        "--out-dir",
        t2.rel(out_dir),
    ]
    p = t2.in_container(args)
    rows = t2.json_lines(p.stdout)
    walls = {}
    mem = None
    for row in rows:
        if row.get("cmd") == "query-unified" and "qidx" in row:
            walls.setdefault(row["qidx"], []).append(row["wall_ms"])
        elif row.get("cmd") == "query-unified" and "mem" in row:
            mem = row["mem"]
    return out_dir, walls, mem


def combine(out_dirs, dest, queries):
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True, exist_ok=True)
    for q in queries:
        qid = q["qid"]
        ids = set()
        for d in out_dirs:
            ids |= t2.read_hits(d / f"{qid}.tsv")
        with (dest / f"{qid}.tsv").open("w", encoding="utf-8", newline="\n") as f:
            for cid in sorted(ids):
                f.write(f"0\t{cid}\n")


def write_report(mode, scale, shards, build_rows, query_rows, fanout, correctness):
    OUT.mkdir(parents=True, exist_ok=True)
    total_build = sum(r["build"]["seconds"] for r in build_rows)
    total_index = sum(r["index_bytes"] for r in build_rows) / 1024 / 1024
    max_peak = max((r["build"]["mem"].get("cg_peak") or 0) for r in build_rows)
    lines = [
        "# Tantivy 分片路由 PoC（按用户 / 用户+书库）",
        "",
        f"- 语料：`{scale}`，{sum(r['build']['chunks'] for r in build_rows)} chunk / {sum(r['build']['books'] for r in build_rows)} 本",
        f"- 分片模式：`{mode}`；分片数 **{len(shards)}**",
        "- 合成映射：`user_id = document_id // 250`，`library_id = document_id // 100`，`collection_ids = [did%7, 100+did%3]`",
        "- 容器：`--cpus=1 --memory=512m --memory-swap=512m`（`debian:stable-slim`）",
        "",
        "## 1. 分片构建",
        "",
        "| 分片 | 书 | chunk | 构建 s | 索引 MB | cgroup peak MB |",
        "| :-- | --: | --: | --: | --: | --: |",
    ]
    for r in build_rows:
        lines.append(
            f"| {r['shard']} | {r['build']['books']} | {r['build']['chunks']} | {r['build']['seconds']} | "
            f"{r['index_bytes'] / 1024 / 1024:.1f} | {(r['build']['mem'].get('cg_peak') or 0) / 1024 / 1024:.1f} |"
        )
    lines += [
        "",
        f"- 总构建：**{total_build:.2f} s**；总索引：**{total_index:.1f} MB**；单分片峰值最大：**{max_peak / 1024 / 1024:.1f} MB**",
        "- 对照：单索引构建 34.8 s / 201.3 MB / 峰值 512.0 MB（见 `tantivy-n2/VALIDATION.md`）",
        "",
        "## 2. 查询（分片内）",
        "",
        "| 分片 | 范围 | 精确 | 真值 / 命中 | p50 ms | 峰值 MB |",
        "| :-- | :-- | --: | --: | --: | --: |",
    ]
    for r in query_rows:
        lines.append(
            f"| {r['shard']} | {r['scope']} | {r['exact']}/{r['queries']} | {r['truth']} / {r['got']} | "
            f"{r['p50']} | {(r.get('peak') or 0) / 1024 / 1024:.1f} |"
        )
    lines += [
        "",
        "## 3. 跨分片 fan-out（全部用户）",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 分片数 | {fanout['shards']} |",
        f"| 精确 | {fanout['exact']}/{fanout['queries']} |",
        f"| 真值 / 命中 | {fanout['truth']} / {fanout['got']} |",
        f"| 子查询 wall 合计 p50 | {fanout['p50']} ms |",
        f"| 单分片 p50 的最大值 | {fanout['max_shard_p50']} ms |",
        "",
        "## 4. 结论",
        "",
        "- **分片粒度按用户/书库，不按书**：本 PoC 是形态 B，`user` 模式每用户一个索引，`user-library` 模式每用户每书库一个索引。",
        "- 单本/集合查询只打开目标分片，工作集随分片大小下降；构建峰值也按分片计。",
        "- 跨用户/全库搜索必须 fan-out 后合并；分片越多，fan-out 成本越高，所以不要按书拆。",
        "- 若一个用户的库很大，在 B 形态下优先 `user-library`；若用户少、库中等，`user` 模式更简单。生产 512 MB 首版更建议形态 A：静态 hash N 片（每片多用户、片内 `user_id` 强制过滤），A 尚未实测；动态再平衡不是首版必需。",
        "- 本 PoC 只做索引路由；ACL、HTTP/TLS/鉴权、分页、健康检查、双 generation 仍未实现。",
    ]
    (OUT / f"{mode}-{scale}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {OUT / f'{mode}-{scale}.md'}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scale", default="s2", choices=["s1", "s2"])
    ap.add_argument("--mode", default="user", choices=["user", "user-library"])
    args = ap.parse_args()
    run.ensure_tantivy()
    OUT.mkdir(parents=True, exist_ok=True)

    rows = run.load_jsonl(run.DATA / f"{args.scale}.jsonl")
    doc_of = {r["chunk_id"]: r["document_id"] for r in rows}
    books = sorted({r["document_id"] for r in rows})
    queries_file = run.DATA / f"tantivy-{args.scale}" / "queries.tsv"
    queries = json.loads((run.DATA / f"queries-{args.scale}.json").read_text(encoding="utf-8"))

    root, shards = split_corpus(args.scale, books, args.mode)
    print(json.dumps({"mode": args.mode, "shards": shards}, ensure_ascii=False))

    build_rows = []
    indexes = {}
    for key in shards:
        index, build = build_shard(args.scale, root, key, queries_file)
        size = t2.index_size(index)
        build_rows.append({"shard": key, "build": build, "index_bytes": size})
        indexes[key] = index
        print(json.dumps({"shard": key, "build": build, "index_mb": round(size / 1024 / 1024, 1)}, ensure_ascii=False))

    # 分片内全量 + 单本 + 集合
    query_rows = []
    all_dirs = []
    book = 3 if args.scale == "s1" else 123
    for key in shards:
        index = indexes[key]
        scope = shard_scope(key, books, args.mode)
        qdir, walls, mem = query_shard(index, queries_file, [], "out-all")
        records = t2.evaluate(args.scale, qdir, doc_of, scope=scope)
        agg = t2.aggregate(records)
        query_rows.append(
            {
                "shard": key,
                "scope": "全部分片内图书",
                "exact": agg["exact_queries"],
                "queries": agg["queries"],
                "truth": agg["truth"],
                "got": agg["got"],
                "p50": t2.median_walls(walls),
                "peak": (mem or {}).get("cg_peak"),
            }
        )
        all_dirs.append(qdir)

        if book in scope:
            qdir_b, walls_b, mem_b = query_shard(index, queries_file, ["--book", str(book)], "out-book")
            rb = t2.aggregate(t2.evaluate(args.scale, qdir_b, doc_of, scope={book}))
            query_rows.append(
                {
                    "shard": key,
                    "scope": f"单本 {book}",
                    "exact": rb["exact_queries"],
                    "queries": rb["queries"],
                    "truth": rb["truth"],
                    "got": rb["got"],
                    "p50": t2.median_walls(walls_b),
                    "peak": (mem_b or {}).get("cg_peak"),
                }
            )

        col_books = t2.books_in_collections(scope, [3, 101])
        if col_books:
            qdir_c, walls_c, mem_c = query_shard(
                index, queries_file, ["--collection-list", "3,101"], "out-collection"
            )
            rc = t2.aggregate(t2.evaluate(args.scale, qdir_c, doc_of, scope=col_books))
            query_rows.append(
                {
                    "shard": key,
                    "scope": "集合 3/101",
                    "exact": rc["exact_queries"],
                    "queries": rc["queries"],
                    "truth": rc["truth"],
                    "got": rc["got"],
                    "p50": t2.median_walls(walls_c),
                    "peak": (mem_c or {}).get("cg_peak"),
                }
            )

    combined = root / "fanout-all"
    combine(all_dirs, combined, queries)
    fan_records = t2.evaluate(args.scale, combined, doc_of)
    fan_agg = t2.aggregate(fan_records)
    shard_walls = [r["p50"] for r in query_rows if r["scope"] == "全部分片内图书"]
    fanout = {
        "shards": len(shards),
        "exact": fan_agg["exact_queries"],
        "queries": fan_agg["queries"],
        "truth": fan_agg["truth"],
        "got": fan_agg["got"],
        "p50": round(sum(shard_walls), 2),
        "max_shard_p50": max(shard_walls) if shard_walls else None,
    }
    run.write_json(
        OUT / f"{args.mode}-{args.scale}.json",
        {"mode": args.mode, "scale": args.scale, "builds": build_rows, "queries": query_rows, "fanout": fanout},
    )
    write_report(args.mode, args.scale, shards, build_rows, query_rows, fanout, fan_agg)


if __name__ == "__main__":
    main()
