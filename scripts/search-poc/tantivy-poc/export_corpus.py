#!/usr/bin/env python3
"""导出 Tantivy PoC 的输入：与 Groonga PoC 完全相同的 s2 语料、查询与真值（blueprints/65 §9）。

输出到 data/（已由 .gitignore 排除）：
  corpus/s2.tsv   cid \t did \t text，文本已规范化，按 did 连续排列
  queries.tsv     kind \t query，与 groonga_poc.pick_queries 相同
  truth.tsv       qidx \t did \t cid，朴素子串扫描（与 groonga_poc.query 的真值定义相同）

用法：python3 export_corpus.py
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import groonga_poc as gp  # noqa: E402


def main():
    rows = gp.dataset("s2")
    queries = gp.pick_queries(rows)

    out = HERE / "data"
    (out / "corpus").mkdir(parents=True, exist_ok=True)

    # s2 由 "\n".join 拼接，文本中含换行；转义后写入，保证真值与 Groonga PoC 逐字节一致。
    with open(out / "corpus" / "s2.tsv", "w", encoding="utf-8", newline="\n") as f:
        for cid, did, text in rows:
            assert "\t" not in text
            esc = text.replace("\\", "\\\\").replace("\n", "\\n")
            f.write(f"{cid}\t{did}\t{esc}\n")

    with open(out / "queries.tsv", "w", encoding="utf-8", newline="\n") as f:
        for kind, q in queries:
            f.write(f"{kind}\t{q}\n")

    truth_rows = 0
    with open(out / "truth.tsv", "w", encoding="utf-8", newline="\n") as f:
        for qi, (_, q) in enumerate(queries):
            for cid, did, text in rows:
                if q in text:
                    f.write(f"{qi}\t{did}\t{cid}\n")
                    truth_rows += 1

    print(json.dumps({
        "chunks": len(rows),
        "books": len({did for _, did, _ in rows}),
        "queries": len(queries),
        "truth_rows": truth_rows,
    }, ensure_ascii=False))


if __name__ == "__main__":
    main()
