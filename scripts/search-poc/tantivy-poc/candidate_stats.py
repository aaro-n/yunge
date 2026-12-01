#!/usr/bin/env python3
"""按 blueprints/60 §1/§8 的契约口径统计候选数（不依赖 Tantivy）。

契约：1 字 → unigram 候选即真值；≥2 字 → 相邻 bigram 全部 AND 召回候选，再由 PG 做原文子串复核。
输出：
  1. 每个查询的真值数、候选数、PG 需拒绝的数量（候选 - 真值），以及是否超过 MAX_ENUMERATED=10000（60 S-6 / Q-13）。
  2. 按书范围的截断演示：单一全局索引下，若按 chunk 顺序枚举并在 10000 条处截止，
     每本书能看到的命中数（60 S-6 与 65 §1.2 的按书搜索需求之间的冲突）。

用法：python3 candidate_stats.py
输入：data/corpus/s2.tsv、data/queries.tsv（由 export_corpus.py 生成）
"""
import json
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
MAX_ENUMERATED = 10_000
SCOPE_DEMO_QUERY = "的"


def unescape(s):
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            out.append("\n" if n == "n" else n)
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def load_rows():
    rows = []
    for line in open(HERE / "data" / "corpus" / "s2.tsv", encoding="utf-8"):
        cid, did, text = line.rstrip("\n").split("\t", 2)
        rows.append((int(cid), int(did), unescape(text)))
    return rows


def candidate_stats(rows):
    queries = [l.rstrip("\n").split("\t", 1) for l in open(HERE / "data" / "queries.tsv", encoding="utf-8") if l.strip()]
    total_cand, total_truth = 0, 0
    for kind, q in queries:
        n = len(q)
        truth = sum(1 for _, _, t in rows if q in t)
        if n == 1:
            cand = truth
        else:
            grams = {q[i:i + 2] for i in range(n - 1)}
            cand = sum(1 for _, _, t in rows if all(g in t for g in grams))
        total_cand += cand
        total_truth += truth
        print(json.dumps({
            "kind": kind,
            "query": q,
            "qlen": n,
            "truth": truth,
            "candidates": cand,
            "pg_rejects": cand - truth,
            "precision_before_pg": round(truth / cand, 4) if cand else None,
            "over_cap_10k": cand > MAX_ENUMERATED,
        }, ensure_ascii=False))
    print(json.dumps({
        "queries": len(queries),
        "total_truth": total_truth,
        "total_candidates": total_cand,
        "total_pg_rejects": total_cand - total_truth,
    }))


def scope_demo(rows, q):
    """全局索引按 chunk 顺序枚举，截止于 MAX_ENUMERATED：统计每本书可见的命中数。"""
    hits = [(cid, did) for cid, did, t in rows if q in t]  # rows 已按 cid 升序
    visible = Counter(did for _, did in hits[:MAX_ENUMERATED])
    books_with_hits = Counter(did for _, did in hits)
    zero = [d for d in books_with_hits if visible.get(d, 0) == 0]
    partial = [d for d in books_with_hits if 0 < visible.get(d, 0) < books_with_hits[d]]
    last_visible_book = hits[min(len(hits), MAX_ENUMERATED) - 1][1]
    print(json.dumps({
        "scope_demo_query": q,
        "total_hits": len(hits),
        "books_with_hits": len(books_with_hits),
        "cap": MAX_ENUMERATED,
        "last_visible_doc_id": last_visible_book,
        "books_fully_visible": len(books_with_hits) - len(zero) - len(partial),
        "books_partially_visible": len(partial),
        "books_zero_visible": len(zero),
    }, ensure_ascii=False))


def main():
    rows = load_rows()
    candidate_stats(rows)
    scope_demo(rows, SCOPE_DEMO_QUERY)


if __name__ == "__main__":
    main()
