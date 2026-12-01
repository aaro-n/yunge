#!/usr/bin/env python3
"""Groonga 512 MB PoC 测试脚本（依据 blueprints/63）。仅使用标准库。

数据：
  s1 = blueprints/*.md 按文档切分（60 §4.2：1024 字符，重叠 63 字符），约 1.5 千 chunk。
  s2 = 用 s1 的句子随机重组生成 10 万 chunk（合成数据，不代表真实书库分布）。

归一化（近似 60 §5，仅用于 PoC）：NFC、全角 ASCII 转半角、半角假名转全角、空白折叠、小写、再 NFC。

用法：
  python3 groonga_poc.py setup                        # 建表（Terms: TokenBigram，无归一化器）
  python3 groonga_poc.py load --scale s1|s2           # 写入
  python3 groonga_poc.py query --scale s1|s2 --method plain|phrase
"""
import argparse
import json
import random
import re
import statistics
import time
import unicodedata
import urllib.parse
import urllib.request
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASE = "http://127.0.0.1:10041"
CHUNK_CHARS = 1024
OVERLAP = 63
BATCH = 500
CJK = re.compile(r"[\u4e00-\u9fff]")


def normalize(text: str) -> str:
    text = unicodedata.normalize("NFC", text)
    buf = []
    for ch in text:
        o = ord(ch)
        if 0xFF01 <= o <= 0xFF5E:
            buf.append(chr(o - 0xFEE0))
        elif 0xFF61 <= o <= 0xFF9F:
            buf.append(unicodedata.normalize("NFKC", ch))
        else:
            buf.append(ch)
    text = re.sub(r"\s+", " ", "".join(buf)).strip().lower()
    return unicodedata.normalize("NFC", text)


def docs_from_blueprints():
    # 语料快照：可复现，不随 blueprints/ 的修改而变
    files = sorted((Path(__file__).resolve().parent / "corpus").glob("*.md"))
    return [normalize(p.read_text(encoding="utf-8")) for p in files]


def chunks_for_doc(text):
    out, i, step = [], 0, CHUNK_CHARS - OVERLAP
    while i < len(text):
        out.append(text[i : i + CHUNK_CHARS])
        i += step
    return out


def dataset(scale):
    docs = docs_from_blueprints()
    if scale == "s1":
        out, cid = [], 0
        for did, text in enumerate(docs):
            for c in chunks_for_doc(text):
                cid += 1
                out.append((cid, did, c))
        return out
    corpus = "\n".join(docs)
    sents = [s for s in re.split(r"(?<=[。！？\n])", corpus) if s]
    rng = random.Random(42)
    out = []
    for cid in range(1, 100001):
        buf, n = [], 0
        while n < CHUNK_CHARS:
            s = rng.choice(sents)
            buf.append(s)
            n += len(s)
        out.append((cid, (cid - 1) // 200, "".join(buf)[:CHUNK_CHARS]))
    return out


def call(path, params=None):
    url = BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    with urllib.request.urlopen(url, timeout=900) as r:
        return json.loads(r.read().decode("utf-8"))


def check(resp, what):
    header = resp[0]
    if header[0] != 0:
        raise RuntimeError(f"{what} failed: {resp}")
    return resp[1]


def setup(with_dockey=False):
    steps = [
        ("/d/table_create", dict(name="Terms", flags="TABLE_PAT_KEY", key_type="ShortText", default_tokenizer="TokenBigram")),
        ("/d/table_create", dict(name="Chunks", flags="TABLE_NO_KEY")),
        ("/d/column_create", dict(table="Chunks", name="chunk_id", flags="COLUMN_SCALAR", type="UInt64")),
        ("/d/column_create", dict(table="Chunks", name="doc_id", flags="COLUMN_SCALAR", type="UInt64")),
        ("/d/column_create", dict(table="Chunks", name="content", flags="COLUMN_SCALAR", type="LongText")),
        ("/d/column_create", dict(table="Terms", name="chunks_content", flags="COLUMN_INDEX|WITH_POSITION", type="Chunks", source="content")),
    ]
    if with_dockey:
        steps += [
            ("/d/column_create", dict(table="Chunks", name="doc_key", flags="COLUMN_SCALAR", type="ShortText")),
            ("/d/table_create", dict(name="DocKeys", flags="TABLE_HASH_KEY", key_type="ShortText")),
            ("/d/column_create", dict(table="DocKeys", name="chunks_doc_key", flags="COLUMN_INDEX", type="Chunks", source="doc_key")),
        ]
    for path, params in steps:
        check(call(path, params), path)
    print("setup ok")


def send_batch(batch, table="Chunks"):
    data = json.dumps(batch, ensure_ascii=False).encode("utf-8")
    req = urllib.request.Request(
        BASE + "/d/load?table=" + table,
        data=data,
        method="POST",
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=900) as r:
        check(json.loads(r.read().decode("utf-8")), "load")


def load(scale, with_dockey=False):
    rows = dataset(scale)
    t0 = time.perf_counter()
    batch = []
    for cid, did, text in rows:
        item = {"chunk_id": cid, "doc_id": did, "content": text}
        if with_dockey:
            item["doc_key"] = str(did)
        batch.append(item)
        if len(batch) == BATCH:
            send_batch(batch)
            batch = []
    if batch:
        send_batch(batch)
    print(json.dumps({"scale": scale, "chunks": len(rows), "load_seconds": round(time.perf_counter() - t0, 2)}))


def escape_literal(s):
    return s.replace("\\", "\\\\").replace('"', '\\"')


def match_expr(q, method):
    if method == "plain":
        return f'content @ "{escape_literal(q)}"'
    if method == "phrase":
        return f'content @ "{escape_literal(chr(34) + q + chr(34))}"'
    raise ValueError(method)


def search_ids(q, method, limit="-1"):
    resp = call(
        "/d/select",
        dict(table="Chunks", filter=match_expr(q, method), output_columns="chunk_id", limit=limit),
    )
    body = check(resp, "select")
    table = body[0]
    return {row[0] for row in table[2:]}


def pick_queries(rows):
    sample = rows[: min(len(rows), 20000)]
    c1, c2, c3 = Counter(), Counter(), Counter()
    for _, _, t in sample:
        cjk = "".join(CJK.findall(t))
        c1.update(cjk)
        c2.update(cjk[i : i + 2] for i in range(len(cjk) - 1))
        c3.update(cjk[i : i + 3] for i in range(len(cjk) - 2))
    latin = Counter(w for _, _, t in sample for w in re.findall(r"[a-z]{5,}", t))
    queries = []
    queries += [("freq1", ch) for ch, _ in c1.most_common(3)]
    queries += [("rare1", next(ch for ch, n in sorted(c1.items(), key=lambda x: x[1]) if n >= 3))]
    queries += [("freq2", b) for b, _ in c2.most_common(3)]
    queries += [("rare2", next(b for b, n in sorted(c2.items(), key=lambda x: x[1]) if n >= 3))]
    queries += [("mid3", g) for g, _ in c3.most_common(2)]
    long_src = rows[len(rows) // 2][2]
    queries += [("len10", long_src[300:310])]
    if latin:
        queries += [("latin", latin.most_common(1)[0][0])]
    joined = "\n".join(t for _, _, t in sample)
    top2 = [b for b, _ in c2.most_common(60)]
    adv = []
    for x in top2:
        for y in top2:
            z = x + y[1]
            if x[1] == y[0] and z not in joined and z not in adv and len(adv) < 2:
                adv.append(z)
    queries += [("adv3", z) for z in adv]
    queries += [("neg", "龘龘龘")]
    return queries


def query(scale, method):
    rows = dataset(scale)
    results = []
    for kind, q in pick_queries(rows):
        truth = {cid for cid, _, text in rows if q in text}
        times, got = [], set()
        for _ in range(3):
            t0 = time.perf_counter()
            got = search_ids(q, method)
            times.append((time.perf_counter() - t0) * 1000)
        inter = len(got & truth)
        results.append(
            {
                "kind": kind,
                "query": q,
                "qlen": len(q),
                "truth": len(truth),
                "got": len(got),
                "missed": len(truth - got),
                "false_pos": len(got - truth),
                "recall": round(inter / len(truth), 4) if truth else None,
                "precision": round(inter / len(got), 4) if got else None,
                "ms_median": round(statistics.median(times), 1),
            }
        )
        print(json.dumps(results[-1], ensure_ascii=False))
    print(json.dumps({"scale": scale, "method": method, "queries": len(results)}))


def bench(queries, concurrency, total, limit):
    from concurrent.futures import ThreadPoolExecutor

    def one(i):
        q = queries[i % len(queries)]
        t0 = time.perf_counter()
        resp = call(
            "/d/select",
            dict(table="Chunks", filter=match_expr(q, "plain"), output_columns="chunk_id", limit=limit),
        )
        check(resp, "select")
        return (time.perf_counter() - t0) * 1000, resp[0][2] * 1000

    def pct(vals, x):
        vals = sorted(vals)
        return round(vals[min(len(vals) - 1, int(len(vals) * x))], 1)

    t0 = time.perf_counter()
    with ThreadPoolExecutor(max_workers=concurrency) as ex:
        res = list(ex.map(one, range(total)))
    wall = time.perf_counter() - t0
    client = [r[0] for r in res]
    server = [r[1] for r in res]
    print(json.dumps({
        "concurrency": concurrency,
        "requests": total,
        "limit": limit,
        "server_p50_ms": pct(server, 0.50),
        "server_p95_ms": pct(server, 0.95),
        "client_p50_ms": pct(client, 0.50),
        "client_p95_ms": pct(client, 0.95),
        "qps": round(total / wall, 1),
    }))


def booktables(scale):
    """每本书一对表：Terms_<id>（TokenBigram 索引） + Chunks_<id>。"""
    rows = dataset(scale)
    by_doc = {}
    for cid, did, text in rows:
        by_doc.setdefault(did, []).append({"chunk_id": cid, "content": text})
    t0 = time.perf_counter()
    for did in sorted(by_doc):
        check(call("/d/table_create", dict(name=f"Terms_{did}", flags="TABLE_PAT_KEY", key_type="ShortText", default_tokenizer="TokenBigram")), "terms")
        check(call("/d/table_create", dict(name=f"Chunks_{did}", flags="TABLE_NO_KEY")), "chunks")
        check(call("/d/column_create", dict(table=f"Chunks_{did}", name="chunk_id", flags="COLUMN_SCALAR", type="UInt64")), "col")
        check(call("/d/column_create", dict(table=f"Chunks_{did}", name="content", flags="COLUMN_SCALAR", type="LongText")), "col")
        check(call("/d/column_create", dict(table=f"Terms_{did}", name="idx", flags="COLUMN_INDEX|WITH_POSITION", type=f"Chunks_{did}", source="content")), "idx")
        send_batch(by_doc[did], table=f"Chunks_{did}")
    print(json.dumps({"mode": "table-per-book", "books": len(by_doc), "chunks": len(rows), "load_seconds": round(time.perf_counter() - t0, 2)}))


def scope_batch(q, books, batch):
    """每批 batch 本书合并为一次请求（doc_key 或连接），按批汇总并与真值对比。"""
    rows = dataset("s2")
    truth = {cid for cid, did, text in rows if did in books and q in text}
    got, server, t_all = set(), [], time.perf_counter()
    for i in range(0, len(books), batch):
        group = books[i : i + batch]
        cond = " || ".join(f'doc_key == "{d}"' for d in group)
        resp = call(
            "/d/select",
            dict(table="Chunks", filter=f'({cond}) && content @ "{escape_literal(q)}"', output_columns="chunk_id", limit="-1"),
        )
        check(resp, "select")
        got |= {row[0] for row in resp[1][0][2:]}
        server.append(resp[0][2] * 1000)
    wall = (time.perf_counter() - t_all) * 1000
    print(json.dumps({
        "mode": "dockey-batch",
        "query": q,
        "books": len(books),
        "batch": batch,
        "requests": len(server),
        "hits": len(got),
        "truth_hits": len(truth),
        "exact": got == truth,
        "wall_ms": round(wall, 1),
        "server_sum_ms": round(sum(server), 1),
        "server_max_ms": round(max(server), 1),
    }, ensure_ascii=False))


def scope(q, books, workers, mode="doc-filter"):
    """按书逐本搜索（每本一个请求），与 s2 真值逐本比对。mode: doc-filter | table-per-book"""
    from concurrent.futures import ThreadPoolExecutor

    rows = dataset("s2")
    truth = {}
    for cid, did, text in rows:
        if did in books and q in text:
            truth.setdefault(did, set()).add(cid)

    def one(did):
        t0 = time.perf_counter()
        if mode == "table-per-book":
            params = dict(table=f"Chunks_{did}", filter=f'content @ "{escape_literal(q)}"', output_columns="chunk_id", limit="-1")
        elif mode == "dockey":
            params = dict(table="Chunks", filter=f'doc_key == "{did}" && content @ "{escape_literal(q)}"', output_columns="chunk_id", limit="-1")
        else:
            params = dict(table="Chunks", filter=f'doc_id == {did} && content @ "{escape_literal(q)}"', output_columns="chunk_id", limit="-1")
        resp = call("/d/select", params)
        check(resp, "select")
        ids = {row[0] for row in resp[1][0][2:]}
        return did, ids, resp[0][2] * 1000, (time.perf_counter() - t0) * 1000

    t0 = time.perf_counter()
    with ThreadPoolExecutor(max_workers=workers) as ex:
        res = list(ex.map(one, books))
    wall = (time.perf_counter() - t0) * 1000
    mismatch = sum(1 for did, ids, _, _ in res if ids != truth.get(did, set()))
    server = [r[2] for r in res]
    print(json.dumps({
        "mode": mode,
        "query": q,
        "books": len(books),
        "workers": workers,
        "hits": sum(len(r[1]) for r in res),
        "truth_hits": sum(len(v) for v in truth.values()),
        "mismatch_books": mismatch,
        "wall_ms": round(wall, 1),
        "server_sum_ms": round(sum(server), 1),
        "server_max_ms": round(max(server), 1),
        "per_book_server_p50_ms": round(statistics.median(server), 2),
    }, ensure_ascii=False))


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p_setup = sub.add_parser("setup")
    p_setup.add_argument("--with-dockey", action="store_true")
    p_scope = sub.add_parser("scope")
    p_scope.add_argument("--query", required=True)
    p_scope.add_argument("--books", required=True, help="doc_id 列表，如 0-9 或 0,5,7")
    p_scope.add_argument("--workers", type=int, default=1)
    p_scope.add_argument("--mode", choices=["doc-filter", "table-per-book", "dockey", "dockey-batch"], default="doc-filter")
    p_scope.add_argument("--batch", type=int, default=1)
    sub.add_parser("booktables").add_argument("--scale", choices=["s1", "s2"], default="s2")
    p_bench = sub.add_parser("bench")
    p_bench.add_argument("--concurrency", type=int, required=True)
    p_bench.add_argument("--total", type=int, default=60)
    p_bench.add_argument("--limit", default="-1", help="-1 表示全部枚举；60 Q-13 截断时用 10001")
    p_bench.add_argument("--queries", default="的,索引,客户端,宿,bigram", help="逗号分隔的查询词")
    p_load = sub.add_parser("load")
    p_load.add_argument("--scale", choices=["s1", "s2"], required=True)
    p_load.add_argument("--with-dockey", action="store_true")
    p_query = sub.add_parser("query")
    p_query.add_argument("--scale", choices=["s1", "s2"], required=True)
    p_query.add_argument("--method", choices=["plain", "phrase"], required=True)
    args = ap.parse_args()
    if args.cmd == "setup":
        setup(args.with_dockey)
    elif args.cmd == "load":
        load(args.scale, args.with_dockey)
    elif args.cmd == "scope":
        if "-" in args.books:
            lo, hi = args.books.split("-")
            books = list(range(int(lo), int(hi) + 1))
        else:
            books = [int(x) for x in args.books.split(",")]
        if args.mode == "dockey-batch":
            scope_batch(args.query, books, args.batch)
        else:
            scope(args.query, books, args.workers, args.mode)
    elif args.cmd == "booktables":
        booktables(args.scale)
    elif args.cmd == "bench":
        bench(args.queries.split(","), args.concurrency, args.total, args.limit)
    else:
        query(args.scale, args.method)


if __name__ == "__main__":
    main()
