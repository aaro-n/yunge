#!/usr/bin/env python3
"""比对 tantivy-poc query --out-dir 的输出与 truth.tsv（口径同 groonga_poc.query）。

用法：python3 verify.py --out-dir data/out [--books 0-499]
输出每个查询的召回率、精确率，以及一行汇总。
"""
import argparse
import json
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent


def parse_books(spec):
    if "-" in spec:
        lo, hi = spec.split("-")
        return set(range(int(lo), int(hi) + 1))
    return {int(x) for x in spec.split(",")}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", required=True)
    ap.add_argument("--books", default="0-499")
    args = ap.parse_args()
    books = parse_books(args.books)
    out_dir = Path(args.out_dir)

    queries = [line.rstrip("\n").split("\t", 1) for line in (HERE / "data" / "queries.tsv").read_text(encoding="utf-8").splitlines() if line]
    truth = defaultdict(set)
    for line in (HERE / "data" / "truth.tsv").read_text(encoding="utf-8").splitlines():
        qi, did, cid = map(int, line.split("\t"))
        if did in books:
            truth[qi].add((did, cid))

    all_exact = True
    for qi, (kind, q) in enumerate(queries):
        got = set()
        for line in (out_dir / f"{qi}.tsv").read_text(encoding="utf-8").splitlines():
            did, cid = map(int, line.split("\t"))
            got.add((did, cid))
        t = truth[qi]
        inter = len(got & t)
        exact = got == t
        all_exact &= exact
        print(json.dumps({
            "qidx": qi,
            "kind": kind,
            "query": q,
            "truth": len(t),
            "got": len(got),
            "missed": len(t - got),
            "false_pos": len(got - t),
            "recall": round(inter / len(t), 4) if t else None,
            "precision": round(inter / len(got), 4) if got else None,
            "exact": exact,
        }, ensure_ascii=False))
    print(json.dumps({"verify": "done", "queries": len(queries), "books": args.books, "all_exact": all_exact}))


if __name__ == "__main__":
    main()
