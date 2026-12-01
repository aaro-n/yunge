#!/usr/bin/env python3
"""在项目自己的 schema 上对照 PostgreSQL 原生 FTS、PGroonga 与 Groonga。

这不是生产实现，而是 blueprints/30-搜索 的可复现实验：
  * 语料：scripts/search-poc/corpus/*.md（固定快照）
  * 归一化：直接复用 src/search/normalizer.rs（corpus-gen 通过 #[path] 引入）
  * schema：对齐 blueprints/30-搜索/71 §4.1 / §4.2
  * 真值：对 content_norm 做朴素子串扫描（与 60 §1 的语义 A 一致）
  * 模式：
      native     postgres:16-alpine，GIN(content_tsv) + plainto_tsquery
      pgroonga   groonga/pgroonga:latest-alpine-16，TokenNgram("1,2") + normalizers='none'
      groonga    groonga/groonga:latest，HTTP，TokenNgram("1,2")

用法：
  python run.py gen --scales s1,s2
  python run.py all --scales s1,s2 --with-groonga
  python run.py down
  python run.py report
"""

from __future__ import annotations

import argparse
import json
import random
import re
import shutil
import statistics
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
SEARCH_POC = HERE.parent
CORPUS = SEARCH_POC / "corpus"
DATA = HERE / "data"
RESULTS = HERE / "results"
SCHEMA = HERE / "schema.sql"
CORPUS_GEN = HERE / "corpus-gen"
CORPUS_GEN_BIN = CORPUS_GEN / "target" / "release" / "corpus-gen"
TANTIVY_DIR = SEARCH_POC / "tantivy-poc"
TANTIVY_BIN = TANTIVY_DIR / "target" / "release" / "tantivy-poc"

NATIVE_IMAGE = "postgres:16-alpine"
PGROONGA_IMAGE = "groonga/pgroonga:latest-alpine-16"
GROONGA_IMAGE = "groonga/groonga:latest"

CONTAINERS = {
    "native": "yunge-pg-native",
    "pgroonga": "yunge-pg-pgroonga",
    "groonga": "yunge-groonga",
}

CHUNK_CHARS = 1024
OVERLAP_CHARS = 63
CJK = re.compile(r"[\u4e00-\u9fff]")


# ────────────────────────── 通用 ──────────────────────────


def sh(cmd, *, input_text=None, timeout=1800, check=True, cwd=None):
    p = subprocess.run(
        cmd,
        cwd=cwd,
        input=input_text,
        text=True,
        encoding="utf-8",
        errors="replace",
        capture_output=True,
        timeout=timeout,
    )
    if check and p.returncode != 0:
        raise RuntimeError(
            f"command failed ({p.returncode}): {' '.join(map(str, cmd))}\n"
            f"stdout:\n{p.stdout[-4000:]}\nstderr:\n{p.stderr[-4000:]}"
        )
    return p


def docker(*args, check=True, timeout=1800, input_text=None):
    return sh(["docker", *map(str, args)], check=check, timeout=timeout, input_text=input_text)


def rm_container(name):
    docker("rm", "-f", name, check=False, timeout=120)


def psql(container, sql, *, tuples_only=True, timeout=1800, check=True):
    args = [
        "docker",
        "exec",
        "-i",
        container,
        "psql",
        "-U",
        "postgres",
        "-d",
        "yunge",
        "-X",
        "-v",
        "ON_ERROR_STOP=1",
    ]
    if tuples_only:
        args += ["-tA"]
    p = sh(args, input_text=sql, timeout=timeout, check=check)
    return p.stdout


def wait_pg(container, timeout=120):
    deadline = time.time() + timeout
    while time.time() < deadline:
        # pg_isready 只检查 server 是否接受连接；初始化期间 yunge 可能尚不存在，
        # 必须真正连上目标库才能开始建 schema。
        p = docker(
            "exec",
            container,
            "psql",
            "-U",
            "postgres",
            "-d",
            "yunge",
            "-tA",
            "-c",
            "SELECT 1;",
            check=False,
            timeout=10,
        )
        if p.returncode == 0:
            return
        time.sleep(1)
    raise RuntimeError(f"postgres in {container} did not become ready")


def sql_lit(s):
    return "'" + s.replace("'", "''") + "'"


def md_cell(s):
    return str(s).replace("|", "\\|").replace("\n", " ")


def pct(part, total):
    return round(part / total, 4) if total else None


def median(vals):
    vals = [v for v in vals if v is not None]
    return round(statistics.median(vals), 2) if vals else None


def load_jsonl(path):
    return [json.loads(line) for line in Path(path).read_text(encoding="utf-8").splitlines() if line]


def write_json(path, obj):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(obj, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def copy_escape(s):
    return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")


# ────────────────────────── 语料生成 ──────────────────────────


def build_helper():
    p = sh(
        ["cargo", "build", "--release", "--manifest-path", str(CORPUS_GEN / "Cargo.toml")],
        cwd=str(HERE),
        timeout=1800,
    )
    if not CORPUS_GEN_BIN.exists():
        raise RuntimeError(f"helper not built: {p.stderr[-2000:]}")


def normalize_lines(lines):
    if not lines:
        return []
    DATA.mkdir(parents=True, exist_ok=True)
    src = DATA / "_norm_in.txt"
    dst = DATA / "_norm_out.txt"
    src.write_text("\n".join(lines) + "\n", encoding="utf-8")
    sh(
        [str(CORPUS_GEN_BIN), "normqueries", "--in", str(src), "--out", str(dst)],
        timeout=120,
    )
    return dst.read_text(encoding="utf-8").splitlines()


def gen_s1():
    s1 = DATA / "s1.jsonl"
    docs = DATA / "documents-s1.jsonl"
    sh(
        [
            str(CORPUS_GEN_BIN),
            "s1",
            "--corpus",
            str(CORPUS),
            "--out",
            str(s1),
            "--docs-out",
            str(docs),
        ],
        timeout=300,
    )
    return load_jsonl(s1), load_jsonl(docs)


def synth_s2(s1_rows):
    """用 s1 的句子确定性地重组 10 万 chunk（500 本 × 200 chunk），保留 63 重叠。"""
    sentences = []
    for row in s1_rows:
        for part in re.split(r"(?<=[。！？\n])", row["content_norm"]):
            if part.strip():
                sentences.append(part)
    if not sentences:
        raise RuntimeError("no sentences for s2")

    rng = random.Random(42)
    window = CHUNK_CHARS
    step = CHUNK_CHARS - OVERLAP_CHARS
    per_book = 200
    rows = []
    docs = []
    chunk_id = 0
    for document_id in range(500):
        need = per_book * step + window
        pieces = []
        length = 0
        while length < need:
            s = rng.choice(sentences)
            pieces.append(s)
            length += len(s)
        text = "".join(pieces)
        chars = list(text)
        for chunk_no in range(per_book):
            start = chunk_no * step
            end = min(start + window, len(chars))
            if start >= len(chars):
                break
            piece = "".join(chars[start:end])
            chunk_id += 1
            rows.append(
                {
                    "chunk_id": chunk_id,
                    "document_id": document_id,
                    "chunk_no": chunk_no,
                    "char_start": start,
                    "char_end": end,
                    "content_nfc": piece,
                    "content_norm": piece,
                    "language": "zh",
                    "ts_config": "simple",
                }
            )
            if end == len(chars):
                break
        docs.append(
            {
                "document_id": document_id,
                "title": f"synthetic-book-{document_id:03d}",
                "author": "synthetic",
                "language": "zh",
                "ts_config": "simple",
            }
        )
    return rows, docs


def pick_queries(rows):
    """沿用 Groonga/Tantivy PoC 的词频分层，并补充语义边界查询。"""
    sample = rows[: min(len(rows), 20000)]
    c1, c2, c3 = Counter(), Counter(), Counter()
    for row in sample:
        cjk = "".join(CJK.findall(row["content_norm"]))
        c1.update(cjk)
        c2.update(cjk[i : i + 2] for i in range(len(cjk) - 1))
        c3.update(cjk[i : i + 3] for i in range(len(cjk) - 2))
    latin = Counter(
        word
        for row in sample
        for word in re.findall(r"[a-z]{5,}", row["content_norm"])
    )

    out = []

    def add(kind, q):
        if q and all(q != old for _, old in out):
            out.append((kind, q))

    for ch, _ in c1.most_common(3):
        add("freq1", ch)
    rare1 = next((ch for ch, n in sorted(c1.items(), key=lambda x: x[1]) if n >= 3), None)
    if rare1:
        add("rare1", rare1)
    for gram, _ in c2.most_common(3):
        add("freq2", gram)
    rare2 = next((b for b, n in sorted(c2.items(), key=lambda x: x[1]) if n >= 3), None)
    if rare2:
        add("rare2", rare2)
    for gram, _ in c3.most_common(2):
        add("mid3", gram)
    if latin:
        add("latin", latin.most_common(1)[0][0])
    if rows:
        mid = rows[len(rows) // 2]["content_norm"]
        if len(mid) >= 310:
            add("len10", mid[300:310])

    # 项目语义边界：子串 / 前缀 / 整词、CJK 词、对抗性拼接、负例、含符号。
    for kind, q in [
        ("sem-cjk1", "的"),
        ("sem-cjk2", "索引"),
        ("sem-cjk3", "客户端"),
        ("sem-latin-sub", "gres"),
        ("sem-latin-prefix", "postgre"),
        ("sem-latin-word", "postgresql"),
        ("sem-adversarial", "正文件"),
        ("sem-negative", "龘龘龘"),
        ("sem-symbol", "s-6 | **禁止"),
    ]:
        add(kind, q)
    return out


def build_queries(scale, rows):
    raw_queries = pick_queries(rows)
    norms = normalize_lines([q for _, q in raw_queries])
    queries = []
    truth = {}
    for qid, ((kind, raw), norm) in enumerate(zip(raw_queries, norms)):
        queries.append({"qid": qid, "kind": kind, "raw": raw, "norm": norm})
        hits = []
        if norm:
            for row in rows:
                if norm in row["content_norm"]:
                    hits.append(row["chunk_id"])
        truth[qid] = hits
    write_json(DATA / f"queries-{scale}.json", queries)

    with (DATA / f"truth-{scale}.tsv").open("w", encoding="utf-8", newline="\n") as f:
        for qid, hits in truth.items():
            for chunk_id in hits:
                f.write(f"{qid}\t{chunk_id}\n")

    for q in queries:
        q["truth"] = len(truth[q["qid"]])
    write_json(DATA / f"queries-{scale}.json", queries)
    return queries, truth


def write_scale(scale, rows, docs):
    DATA.mkdir(parents=True, exist_ok=True)
    with (DATA / f"{scale}.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for row in rows:
            f.write(json.dumps(row, ensure_ascii=False) + "\n")
    title_norms = normalize_lines([d["title"] for d in docs])
    author_norms = normalize_lines([d["author"] or "" for d in docs])

    with (DATA / f"documents-{scale}.tsv").open("w", encoding="utf-8", newline="\n") as f:
        for doc, title_norm, author_norm in zip(docs, title_norms, author_norms):
            cols = [
                doc["document_id"],
                1,
                copy_escape(doc["title"]),
                copy_escape(doc["author"] or ""),
                copy_escape(title_norm),
                copy_escape(author_norm),
                doc["language"],
                "fallback",
                1.0,
                doc["ts_config"],
                1,
                1,
                "ready",
            ]
            f.write("\t".join(map(str, cols)) + "\n")

    for mode in ("native", "pgroonga"):
        with (DATA / f"chunks-{scale}-{mode}.tsv").open("w", encoding="utf-8", newline="\n") as f:
            for row in rows:
                ts_config = "\\N" if mode == "pgroonga" else row["ts_config"]
                backend = "pgroonga" if mode == "pgroonga" else "native_fts"
                locator = '{"kind":"text"}'
                cols = [
                    row["chunk_id"],
                    row["document_id"],
                    row["chunk_no"],
                    copy_escape(row["content_nfc"]),
                    copy_escape(row["content_norm"]),
                    ts_config,
                    backend,
                    row["char_start"],
                    row["char_end"],
                    locator,
                    row["content_version"] if "content_version" in row else 1,
                ]
                f.write("\t".join(map(str, cols)) + "\n")

    queries, truth = build_queries(scale, rows)
    print(
        json.dumps(
            {
                "scale": scale,
                "docs": len(docs),
                "chunks": len(rows),
                "queries": len(queries),
                "truth_rows": sum(len(v) for v in truth.values()),
            },
            ensure_ascii=False,
        )
    )


def cmd_gen(args):
    build_helper()
    DATA.mkdir(parents=True, exist_ok=True)
    s1_rows, s1_docs = gen_s1()
    if "s1" in args.scales:
        write_scale("s1", s1_rows, s1_docs)
    if "s2" in args.scales:
        s2_rows, s2_docs = synth_s2(s1_rows)
        write_scale("s2", s2_rows, s2_docs)


# ────────────────────────── PostgreSQL 实例 ──────────────────────────


def start_pg(mode, limit):
    container = CONTAINERS[mode]
    rm_container(container)
    image = NATIVE_IMAGE if mode == "native" else PGROONGA_IMAGE
    cmd = [
        "docker",
        "run",
        "-d",
        "--name",
        container,
        "-e",
        "POSTGRES_PASSWORD=x",
        "-e",
        "POSTGRES_DB=yunge",
    ]
    if limit:
        cmd += ["--cpus=1", "--memory=512m", "--memory-swap=512m"]
    cmd.append(image)
    sh(cmd)
    wait_pg(container)
    if mode == "pgroonga":
        psql(container, "CREATE EXTENSION IF NOT EXISTS pgroonga;")
    psql(container, SCHEMA.read_text(encoding="utf-8"), tuples_only=False)
    return container


def copy_table(container, host_path, container_path):
    docker("cp", str(host_path), f"{container}:{container_path}", timeout=600)


def load_pg(mode, scale, limit):
    container = start_pg(mode, limit)
    copy_table(container, DATA / f"documents-{scale}.tsv", "/tmp/documents.tsv")
    copy_table(container, DATA / f"chunks-{scale}-{mode}.tsv", "/tmp/chunks.tsv")
    copy_table(container, DATA / f"truth-{scale}.tsv", "/tmp/truth.tsv")

    t0 = time.perf_counter()
    psql(
        container,
        "\\copy documents (id,user_id,title,author,title_norm,author_norm,language,"
        "language_source,language_confidence,ts_config,content_version,"
        "active_content_version,import_state) FROM '/tmp/documents.tsv' WITH (FORMAT text)\n",
        tuples_only=False,
    )
    psql(
        container,
        "\\copy document_chunks (chunk_id,document_id,chunk_no,content_nfc,content_norm,"
        "ts_config,search_backend,char_start,char_end,locator,content_version) "
        "FROM '/tmp/chunks.tsv' WITH (FORMAT text)\n",
        tuples_only=False,
    )
    psql(
        container,
        "\\copy truth (qid,chunk_id) FROM '/tmp/truth.tsv' WITH (FORMAT text)\n",
        tuples_only=False,
    )
    load_seconds = round(time.perf_counter() - t0, 2)

    t0 = time.perf_counter()
    if mode == "native":
        psql(
            container,
            "CREATE INDEX idx_chunks_tsv ON document_chunks USING GIN (content_tsv);",
            timeout=3600,
        )
    else:
        psql(
            container,
            'CREATE INDEX idx_chunks_pgroonga ON document_chunks USING pgroonga (content_norm) '
            "WITH (tokenizer='TokenNgram(\"1,2\")', normalizers='none');",
            timeout=3600,
        )
    index_seconds = round(time.perf_counter() - t0, 2)

    psql(container, "ANALYZE documents; ANALYZE document_chunks;")

    version = psql(container, "SELECT version();").strip().splitlines()[0]
    docs = int(psql(container, "SELECT count(*) FROM documents;").strip())
    chunks = int(psql(container, "SELECT count(*) FROM document_chunks;").strip())
    if mode == "native":
        index_size = psql(
            container, "SELECT pg_size_pretty(pg_relation_size('idx_chunks_tsv'));"
        ).strip()
    else:
        # PGroonga 把索引数据放在 PGDATA/base/<db>/pgrn.*，pg_relation_size 为 0；
        # 这里按 pgroonga 文件的实际字节数统计（du -cb，含 sparse 文件的 apparent size）。
        total = docker(
            "exec",
            container,
            "sh",
            "-c",
            "du -cb /var/lib/postgresql/data/base/*/pgrn.* | tail -1",
            check=False,
        ).stdout.split()
        index_size = (
            f"{int(total[0]) / 1024 / 1024:.1f} MB" if total and total[0].isdigit() else "n/a"
        )
    table_size = psql(
        container, "SELECT pg_size_pretty(pg_total_relation_size('document_chunks'));"
    ).strip()
    db_size = psql(container, "SELECT pg_size_pretty(pg_database_size('yunge'));").strip()
    data_dir = docker(
        "exec", container, "sh", "-c", "du -sb /var/lib/postgresql/data", check=False
    ).stdout.split()
    data_dir_size = (
        f"{int(data_dir[0]) / 1024 / 1024:.1f} MB" if data_dir and data_dir[0].isdigit() else "n/a"
    )
    mem = docker(
        "stats", "--no-stream", "--format", "{{.MemUsage}}", container, check=False
    ).stdout.strip()

    metrics = {
        "mode": mode,
        "scale": scale,
        "image": NATIVE_IMAGE if mode == "native" else PGROONGA_IMAGE,
        "version": version,
        "docs": docs,
        "chunks": chunks,
        "load_seconds": load_seconds,
        "index_seconds": index_seconds,
        "index_size": index_size,
        "table_size": table_size,
        "db_size": db_size,
        "data_dir_size": data_dir_size,
        "container_mem": mem,
        "limit": bool(limit),
    }
    write_json(RESULTS / f"{scale}-{mode}-load.json", metrics)
    print(json.dumps(metrics, ensure_ascii=False))
    return container


# ────────────────────────── 查询 ──────────────────────────


def predicate(mode, norm):
    lit = sql_lit(norm)
    if mode == "native":
        return (
            "content_version = 1 AND ("
            "(ts_config = 'simple'::regconfig AND content_tsv @@ plainto_tsquery('simple', "
            f"{lit})) OR "
            "(ts_config = 'english'::regconfig AND content_tsv @@ plainto_tsquery('english', "
            f"{lit})))"
        )
    return f"content_version = 1 AND content_norm &@ {lit}"


def correctness(container, mode, qid, norm, book=None):
    pred = predicate(mode, norm)
    if book is not None:
        pred += f" AND document_id = {book}"
        truth = (
            f"(SELECT t.chunk_id FROM truth t JOIN document_chunks c "
            f"USING (chunk_id) WHERE t.qid = {qid} AND c.document_id = {book})"
        )
    else:
        truth = f"(SELECT chunk_id FROM truth WHERE qid = {qid})"
    sql = f"""
WITH got AS (
    SELECT chunk_id FROM document_chunks WHERE {pred}
),
expected AS (
    SELECT chunk_id FROM {truth} AS x
)
SELECT
    (SELECT count(*) FROM got)::text || '|' ||
    (SELECT count(*) FROM expected)::text || '|' ||
    (SELECT count(*) FROM expected e WHERE NOT EXISTS
        (SELECT 1 FROM got g WHERE g.chunk_id = e.chunk_id))::text || '|' ||
    (SELECT count(*) FROM got g WHERE NOT EXISTS
        (SELECT 1 FROM expected e WHERE e.chunk_id = g.chunk_id))::text;
"""
    out = psql(container, sql).strip()
    got, exp, missed, false_pos = map(int, out.split("|"))
    return {
        "truth": exp,
        "got": got,
        "missed": missed,
        "false_pos": false_pos,
        "recall": pct(got - false_pos, exp),
        "precision": pct(got - false_pos, got),
        "exact": missed == 0 and false_pos == 0,
    }


def explain_ms(container, mode, norm, book=None):
    pred = predicate(mode, norm)
    if book is not None:
        pred += f" AND document_id = {book}"
    sql = (
        "EXPLAIN (ANALYZE, FORMAT JSON, COSTS OFF, SUMMARY ON) "
        f"SELECT chunk_id FROM document_chunks WHERE {pred};"
    )
    out = psql(container, sql).strip()
    try:
        plan = json.loads(out)
        return round(float(plan[0]["Execution Time"]), 3)
    except (ValueError, KeyError, IndexError):
        return None


def meta_search(container, queries):
    q = "搜索"
    raw = q.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_")
    sql = (
        "SELECT count(*) FROM documents WHERE user_id = 1 AND "
        f"(title_norm ILIKE '%{raw}%' ESCAPE '\\' OR author_norm ILIKE '%{raw}%' ESCAPE '\\');"
    )
    got = int(psql(container, sql).strip())
    return {"query": q, "got": got}


def test_pg(mode, scale, book):
    container = CONTAINERS[mode]
    queries = json.loads((DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    records = []
    for q in queries:
        base = correctness(container, mode, q["qid"], q["norm"])
        explain_ms(container, mode, q["norm"])  # warmup
        times = [explain_ms(container, mode, q["norm"]) for _ in range(3)]
        rec = {
            "mode": mode,
            "scale": scale,
            "qid": q["qid"],
            "kind": q["kind"],
            "query": q["raw"],
            "norm": q["norm"],
            **base,
            "median_ms": median(times),
        }
        if book is not None:
            scoped = correctness(container, mode, q["qid"], q["norm"], book=book)
            explain_ms(container, mode, q["norm"], book=book)  # warmup
            scoped_times = [explain_ms(container, mode, q["norm"], book=book) for _ in range(3)]
            rec["scope"] = {"book": book, **scoped, "median_ms": median(scoped_times)}
        records.append(rec)
        print(json.dumps(rec, ensure_ascii=False))

    meta = meta_search(container, queries)
    records.append({"mode": mode, "scale": scale, "kind": "meta", **meta})
    with (RESULTS / f"{scale}-{mode}.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for rec in records:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    return records


# ────────────────────────── Groonga HTTP 对照 ──────────────────────────

GROONGA_BASE = "http://127.0.0.1:10041"


def groonga_call(path, params=None, body=None):
    url = GROONGA_BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    data = None
    headers = {}
    if body is not None:
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=data, headers=headers, method="POST" if data else "GET")
    with urllib.request.urlopen(req, timeout=1800) as resp:
        return json.loads(resp.read().decode("utf-8"))


def groonga_check(resp, what):
    if resp[0][0] != 0:
        raise RuntimeError(f"groonga {what} failed: {resp}")
    return resp[1] if len(resp) > 1 else None


def wait_groonga(timeout=60):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            groonga_call("/d/status")
            return
        except Exception:
            time.sleep(1)
    raise RuntimeError("groonga did not become ready")


def groonga_start():
    container = CONTAINERS["groonga"]
    rm_container(container)
    sh(
        [
            "docker",
            "run",
            "-d",
            "--name",
            container,
            "-p",
            "10041:10041",
            GROONGA_IMAGE,
        ]
    )
    wait_groonga()
    return container


def groonga_setup():
    steps = [
        (
            "/d/table_create",
            {
                "name": "Terms",
                "flags": "TABLE_PAT_KEY",
                "key_type": "ShortText",
                "default_tokenizer": 'TokenNgram("1,2")',
            },
        ),
        ("/d/table_create", {"name": "Chunks", "flags": "TABLE_NO_KEY"}),
        ("/d/column_create", {"table": "Chunks", "name": "chunk_id", "flags": "COLUMN_SCALAR", "type": "UInt64"}),
        ("/d/column_create", {"table": "Chunks", "name": "doc_id", "flags": "COLUMN_SCALAR", "type": "UInt64"}),
        ("/d/column_create", {"table": "Chunks", "name": "doc_key", "flags": "COLUMN_SCALAR", "type": "ShortText"}),
        ("/d/column_create", {"table": "Chunks", "name": "content", "flags": "COLUMN_SCALAR", "type": "LongText"}),
        (
            "/d/column_create",
            {
                "table": "Terms",
                "name": "chunks_content",
                "flags": "COLUMN_INDEX|WITH_POSITION",
                "type": "Chunks",
                "source": "content",
            },
        ),
        ("/d/table_create", {"name": "DocKeys", "flags": "TABLE_HASH_KEY", "key_type": "ShortText"}),
        (
            "/d/column_create",
            {
                "table": "DocKeys",
                "name": "chunks_doc_key",
                "flags": "COLUMN_INDEX",
                "type": "Chunks",
                "source": "doc_key",
            },
        ),
    ]
    for path, params in steps:
        groonga_check(groonga_call(path, params), path)


def groonga_load(scale):
    rows = load_jsonl(DATA / f"{scale}.jsonl")
    t0 = time.perf_counter()
    batch = []
    for row in rows:
        batch.append(
            {
                "chunk_id": row["chunk_id"],
                "doc_id": row["document_id"],
                "doc_key": str(row["document_id"]),
                "content": row["content_norm"],
            }
        )
        if len(batch) >= 500:
            groonga_check(groonga_call("/d/load", {"table": "Chunks"}, batch), "load")
            batch = []
    if batch:
        groonga_check(groonga_call("/d/load", {"table": "Chunks"}, batch), "load")
    return round(time.perf_counter() - t0, 2)


def groonga_escape(q):
    return q.replace("\\", "\\\\").replace('"', '\\"')


def groonga_query(qnorm, book=None):
    cond = f'content @ "{groonga_escape(qnorm)}"'
    if book is not None:
        cond = f'doc_key == "{book}" && ({cond})'
    t0 = time.perf_counter()
    resp = groonga_call(
        "/d/select",
        {
            "table": "Chunks",
            "filter": cond,
            "output_columns": "chunk_id",
            "limit": "-1",
            "cache": "no",
        },
    )
    wall = (time.perf_counter() - t0) * 1000
    body = groonga_check(resp, "select")
    table = body[0]
    ids = {row[0] for row in table[2:]}
    server_ms = round(resp[0][2] * 1000, 3)
    return ids, server_ms, wall


def test_groonga(scale, book):
    container = groonga_start()
    groonga_setup()
    load_seconds = groonga_load(scale)
    rows = load_jsonl(DATA / f"{scale}.jsonl")
    book_of = {row["chunk_id"]: row["document_id"] for row in rows}
    queries = json.loads((DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    truth = {}
    for line in (DATA / f"truth-{scale}.tsv").read_text(encoding="utf-8").splitlines():
        if not line:
            continue
        qid, cid = map(int, line.split("\t"))
        truth.setdefault(qid, set()).add(cid)

    records = []
    for q in queries:
        expected = truth.get(q["qid"], set())
        got, server_ms, wall = groonga_query(q["norm"])
        times, walls = [server_ms], [wall]
        for _ in range(2):
            got_i, ms_i, wall_i = groonga_query(q["norm"])
            got |= got_i
            times.append(ms_i)
            walls.append(wall_i)
        inter = len(got & expected)
        rec = {
            "mode": "groonga",
            "scale": scale,
            "qid": q["qid"],
            "kind": q["kind"],
            "query": q["raw"],
            "norm": q["norm"],
            "truth": len(expected),
            "got": len(got),
            "missed": len(expected - got),
            "false_pos": len(got - expected),
            "recall": pct(inter, len(expected)),
            "precision": pct(inter, len(got)),
            "exact": got == expected,
            "median_ms": median(times),
            "median_wall_ms": median(walls),
        }
        if book is not None:
            scoped_expected = {cid for cid in expected if book_of.get(cid) == book}
            sg, sms, sw = groonga_query(q["norm"], book=book)
            s_inter = len(sg & scoped_expected)
            rec["scope"] = {
                "book": book,
                "truth": len(scoped_expected),
                "got": len(sg),
                "missed": len(scoped_expected - sg),
                "false_pos": len(sg - scoped_expected),
                "recall": pct(s_inter, len(scoped_expected)),
                "precision": pct(s_inter, len(sg)),
                "exact": sg == scoped_expected,
                "median_ms": sms,
                "median_wall_ms": sw,
            }
        records.append(rec)
        print(json.dumps(rec, ensure_ascii=False))

    size = docker("exec", container, "du", "-sb", "/var/lib/groonga/db", check=False).stdout.split()
    metrics = {
        "mode": "groonga",
        "scale": scale,
        "image": GROONGA_IMAGE,
        "docs": len({int(r["document_id"]) for r in load_jsonl(DATA / f"{scale}.jsonl")}),
        "chunks": len(load_jsonl(DATA / f"{scale}.jsonl")),
        "load_seconds": load_seconds,
        "index_seconds": load_seconds,
        "index_size": f"{int(size[0]) / 1024 / 1024:.1f} MB" if size and size[0].isdigit() else "n/a",
        "table_size": "n/a",
        "db_size": "n/a",
        "data_dir_size": f"{int(size[0]) / 1024 / 1024:.1f} MB" if size and size[0].isdigit() else "n/a",
        "container_mem": docker(
            "stats", "--no-stream", "--format", "{{.MemUsage}}", container, check=False
        ).stdout.strip(),
        "limit": False,
    }
    write_json(RESULTS / f"{scale}-groonga-load.json", metrics)
    with (RESULTS / f"{scale}-groonga.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for rec in records:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print(json.dumps(metrics, ensure_ascii=False))
    return records


# ────────────────────────── Tantivy 对照 ──────────────────────────


def ensure_tantivy():
    if TANTIVY_BIN.exists():
        return
    sh(
        ["cargo", "build", "--release", "--manifest-path", str(TANTIVY_DIR / "Cargo.toml")],
        timeout=3600,
    )
    if not TANTIVY_BIN.exists():
        raise RuntimeError(f"tantivy-poc binary not found: {TANTIVY_BIN}")


def export_tantivy(scale, rows):
    """导出 tantivy-poc 期望的 corpus/queries/truth TSV（沿用 66 的实验口径）。"""
    out = DATA / f"tantivy-{scale}"
    out.mkdir(parents=True, exist_ok=True)
    book_of = {row["chunk_id"]: row["document_id"] for row in rows}

    with (out / "corpus.tsv").open("w", encoding="utf-8", newline="\n") as f:
        for row in rows:
            text = row["content_norm"]
            if "\t" in text:
                raise RuntimeError(f"tab in corpus chunk {row['chunk_id']}")
            escaped = text.replace("\\", "\\\\").replace("\n", "\\n")
            f.write(f"{row['chunk_id']}\t{row['document_id']}\t{escaped}\n")

    queries = json.loads((DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    with (out / "queries.tsv").open("w", encoding="utf-8", newline="\n") as f:
        for q in queries:
            qn = q["norm"]
            if "\t" in qn or "\n" in qn:
                raise RuntimeError(f"unsupported query whitespace: {q['raw']!r}")
            f.write(f"{q['kind']}\t{qn}\n")

    with (out / "truth.tsv").open("w", encoding="utf-8", newline="\n") as f:
        for line in (DATA / f"truth-{scale}.tsv").read_text(encoding="utf-8").splitlines():
            if not line:
                continue
            qid, cid = map(int, line.split("\t"))
            f.write(f"{qid}\t{book_of[cid]}\t{cid}\n")
    return out


def read_tantivy_out(path):
    ids = set()
    if not path.exists():
        return ids
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line:
            continue
        parts = line.split("\t")
        if len(parts) >= 2:
            ids.add(int(parts[1]))
    return ids


def load_truth(scale):
    truth = {}
    for line in (DATA / f"truth-{scale}.tsv").read_text(encoding="utf-8").splitlines():
        if not line:
            continue
        qid, cid = map(int, line.split("\t"))
        truth.setdefault(qid, set()).add(cid)
    return truth


def parse_tantivy_json(output):
    rows = []
    for line in output.splitlines():
        if line.startswith("{"):
            rows.append(json.loads(line))
    return rows


def tantivy_query_run(index, books_spec, batch, queries_file, out_dir=None):
    cmd = [
        str(TANTIVY_BIN),
        "query",
        "--index",
        str(index),
        "--books",
        books_spec,
        "--batch",
        str(batch),
        "--queries",
        str(queries_file),
    ]
    if out_dir is not None:
        cmd += ["--out-dir", str(out_dir)]
    p = sh(cmd, timeout=3600)
    return parse_tantivy_json(p.stdout)


def test_tantivy(scale, book, batch=50):
    ensure_tantivy()
    rows = load_jsonl(DATA / f"{scale}.jsonl")
    out = export_tantivy(scale, rows)
    index = out / "index"
    if index.exists():
        shutil.rmtree(index)

    build_rows = parse_tantivy_json(
        sh(
            [
                str(TANTIVY_BIN),
                "build",
                "--corpus",
                str(out / "corpus.tsv"),
                "--index",
                str(index),
            ],
            timeout=3600,
        ).stdout
    )
    build = next((r for r in build_rows if r.get("cmd") == "build"), {})

    queries = json.loads((DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    truth = load_truth(scale)
    book_of = {row["chunk_id"]: row["document_id"] for row in rows}
    max_book = max(row["document_id"] for row in rows)
    out_dir = out / "out"
    out_scope = out / "out-scope"
    if out_dir.exists():
        shutil.rmtree(out_dir)
    if out_scope.exists():
        shutil.rmtree(out_scope)

    passes = []
    for rep in range(3):
        rows_json = tantivy_query_run(
            index, f"0-{max_book}", batch, out / "queries.tsv", out_dir if rep == 0 else None
        )
        passes.append({r["qidx"]: r for r in rows_json if "qidx" in r})

    scope_passes = []
    for rep in range(3):
        rows_json = tantivy_query_run(
            index, str(book), 1, out / "queries.tsv", out_scope if rep == 0 else None
        )
        scope_passes.append({r["qidx"]: r for r in rows_json if "qidx" in r})

    records = []
    for q in queries:
        qid = q["qid"]
        expected = truth.get(qid, set())
        got = read_tantivy_out(out_dir / f"{qid}.tsv")
        times = [p[qid]["wall_ms"] for p in passes if qid in p]
        inter = len(got & expected)
        rec = {
            "mode": "tantivy",
            "scale": scale,
            "qid": qid,
            "kind": q["kind"],
            "query": q["raw"],
            "norm": q["norm"],
            "truth": len(expected),
            "got": len(got),
            "missed": len(expected - got),
            "false_pos": len(got - expected),
            "recall": pct(inter, len(expected)),
            "precision": pct(inter, len(got)),
            "exact": got == expected,
            "median_ms": median(times),
        }
        scoped_expected = {cid for cid in expected if book_of.get(cid) == book}
        scoped_got = read_tantivy_out(out_scope / f"{qid}.tsv")
        scoped_times = [p[qid]["wall_ms"] for p in scope_passes if qid in p]
        s_inter = len(scoped_got & scoped_expected)
        rec["scope"] = {
            "book": book,
            "truth": len(scoped_expected),
            "got": len(scoped_got),
            "missed": len(scoped_expected - scoped_got),
            "false_pos": len(scoped_got - scoped_expected),
            "recall": pct(s_inter, len(scoped_expected)),
            "precision": pct(s_inter, len(scoped_got)),
            "exact": scoped_got == scoped_expected,
            "median_ms": median(scoped_times),
        }
        records.append(rec)
        print(json.dumps(rec, ensure_ascii=False))

    size_bytes = sum(p.stat().st_size for p in index.rglob("*") if p.is_file())
    mem = build.get("mem", {})
    metrics = {
        "mode": "tantivy",
        "scale": scale,
        "image": "tantivy-poc 0.27 (per-book index)",
        "docs": len({row["document_id"] for row in rows}),
        "chunks": len(rows),
        "load_seconds": build.get("seconds"),
        "index_seconds": build.get("seconds"),
        "index_size": f"{size_bytes / 1024 / 1024:.1f} MB",
        "table_size": "n/a",
        "db_size": "n/a",
        "data_dir_size": f"{size_bytes / 1024 / 1024:.1f} MB",
        "container_mem": f"process hwm={mem.get('proc_hwm_kb')} kB",
        "limit": False,
    }
    write_json(RESULTS / f"{scale}-tantivy-load.json", metrics)
    with (RESULTS / f"{scale}-tantivy.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for rec in records:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print(json.dumps(metrics, ensure_ascii=False))
    return records


# ────────────────────────── 报告 ──────────────────────────


def summarize(records):
    content = [r for r in records if "truth" in r and "got" in r]
    total_truth = sum(r["truth"] for r in content)
    total_got = sum(r["got"] for r in content)
    true_positive = total_got - sum(r["false_pos"] for r in content)
    exact = sum(1 for r in content if r["exact"])
    return {
        "queries": len(content),
        "exact_queries": exact,
        "truth": total_truth,
        "got": total_got,
        "recall": pct(true_positive, total_truth),
        "precision": pct(true_positive, total_got),
        "median_ms": median([r.get("median_ms") for r in content]),
    }


def cmd_report(args):
    lines = ["# 搜索后端实测报告", ""]
    lines.append("由 `scripts/search-poc/db-modes/run.py` 生成。")
    lines.append("")
    lines.append("数据：项目语料快照 + 项目 `normalizer.rs`；真值为 `content_norm` 的朴素子串扫描。")
    lines.append("")
    lines.append("## 汇总")
    lines.append("")
    lines.append(
        "| scale | mode | chunks | build/load | index size | table size | data dir | exact | recall | precision | median query ms |"
    )
    lines.append("| :-- | :-- | --: | --: | --: | --: | --: | --: | --: | --: | --: |")
    scales = sorted({p.name.split("-")[0] for p in RESULTS.glob("*-load.json")})
    for scale in scales:
        for mode in ("native", "pgroonga", "groonga", "tantivy"):
            mp = RESULTS / f"{scale}-{mode}-load.json"
            rp = RESULTS / f"{scale}-{mode}.jsonl"
            if not mp.exists() or not rp.exists():
                continue
            m = json.loads(mp.read_text(encoding="utf-8"))
            s = summarize(load_jsonl(rp))
            lines.append(
                f"| {scale} | {mode} | {m.get('chunks')} | {m.get('index_seconds')} s | "
                f"{m.get('index_size')} | {m.get('table_size')} | "
                f"{m.get('data_dir_size') or m.get('index_size')} | "
                f"{s['exact_queries']}/{s['queries']} | {s['recall']} | {s['precision']} | "
                f"{s['median_ms']} |"
            )
    lines.append("")

    for scale in scales:
        lines.append(f"## {scale} 逐查询结果")
        lines.append("")
        for mode in ("native", "pgroonga", "groonga", "tantivy"):
            rp = RESULTS / f"{scale}-{mode}.jsonl"
            if not rp.exists():
                continue
            lines.append(f"### {mode}")
            lines.append("")
            lines.append("| kind | query | truth | got | missed | false_pos | exact | median ms |")
            lines.append("| :-- | :-- | --: | --: | --: | --: | :--: | --: |")
            for r in load_jsonl(rp):
                if "truth" not in r:
                    lines.append(
                        f"| {r.get('kind')} | {md_cell(r.get('query'))} | - | {r.get('got')} | - | - | - | - |"
                    )
                    continue
                lines.append(
                    f"| {r['kind']} | `{md_cell(r['query'])}` | {r['truth']} | {r['got']} | "
                    f"{r['missed']} | {r['false_pos']} | {'✅' if r['exact'] else '❌'} | "
                    f"{r.get('median_ms')} |"
                )
            lines.append("")
        lines.append("### 单本范围（scope）")
        lines.append("")
        lines.append("| mode | exact queries | recall | precision | median ms |")
        lines.append("| :-- | --: | --: | --: | --: |")
        for mode in ("native", "pgroonga", "groonga", "tantivy"):
            rp = RESULTS / f"{scale}-{mode}.jsonl"
            if not rp.exists():
                continue
            scoped = [r for r in load_jsonl(rp) if "scope" in r]
            if not scoped:
                continue
            total_truth = sum(r["scope"]["truth"] for r in scoped)
            total_got = sum(r["scope"]["got"] for r in scoped)
            tp = total_got - sum(r["scope"]["false_pos"] for r in scoped)
            lines.append(
                f"| {mode} | {sum(1 for r in scoped if r['scope']['exact'])}/{len(scoped)} | "
                f"{pct(tp, total_truth)} | {pct(tp, total_got)} | "
                f"{median([r['scope'].get('median_ms') for r in scoped])} |"
            )
        lines.append("")

    lines.append("## 结论要点")
    lines.append("")
    lines.append("- `native`（PostgreSQL 原生 FTS）是**词级 AND**，不是子串：中文连续文本在 `simple` 下整段成为一个 lexeme，`索引` 不会命中 `客户端搜索的索引用户端`；拉丁文在 `simple` 下按词，`english` 还会词干化。s2 上 18 条查询只有 3 条精确（均为 0 命中的负例），整体召回 0.173；`gres` 召回 0.007，`postgre` 0.001。")
    lines.append("- `native` 的高频中文查询会触发 Seq Scan：s2 的 `的` 默认计划 2.76 s（512 MB 下 3.56 s），强制 GIN 后仍约 0.69 s；而 `pgroonga` 为 0.19 s、`groonga` 为 0.06 s。")
    lines.append("- `pgroonga` 使用 `TokenNgram(\"1,2\")` + `normalizers='none'` 时按连续 n-gram 加位置匹配，18/18 查询与真值一致；默认 `TokenBigram` 会把拉丁词当整词，`gres` 不命中，拉丁子串必须显式指定 tokenizer。")
    lines.append("- `groonga` 外部服务与 PGroonga 同源，语义接近、全量枚举更快；代价是独立进程、LGPL、TLS 代理与额外运维。")
    lines.append("- `tantivy` 沿用 `66` 的每书一索引 + 自写 CharNgram（1/2-gram，position=字符下标）+ 1 字 TermQuery / ≥2 字 PhraseQuery，18/18 精确；s2 建索引 442 s、索引 350 MB、全库查询 139 ms、单本 0.29 ms；512 MB 容器内建索引 418 s、峰值约 428 MB、未 OOM。按书分目录与 `60` 单索引契约不同，进实现前需决定 `67 §5` 的按书方案。")
    lines.append("- 1 vCPU / 512 MB：s1 与 s2 均未 OOM；s2 native 峰值约 283 MiB，pgroonga 约 249 MiB，tantivy 约 428 MB（建索引 418 s）。索引体积、构建时间与单本范围结果见上表。")
    lines.append("")
    results_md = RESULTS / "REPORT.md"
    results_md.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {results_md}")


# ────────────────────────── CLI ──────────────────────────


def parse_scales(s):
    return [x.strip() for x in s.split(",") if x.strip()]


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_gen = sub.add_parser("gen")
    p_gen.add_argument("--scales", default="s1,s2")

    p_all = sub.add_parser("all")
    p_all.add_argument("--scales", default="s1")
    p_all.add_argument("--with-groonga", action="store_true")
    p_all.add_argument("--with-tantivy", action="store_true")
    p_all.add_argument("--limit", action="store_true", help="1 vCPU / 512 MB")
    p_all.add_argument("--skip-gen", action="store_true")

    p_gro = sub.add_parser("groonga")
    p_gro.add_argument("--scale", default="s1")
    p_gro.add_argument("--book", type=int, default=None)

    p_tan = sub.add_parser("tantivy")
    p_tan.add_argument("--scale", default="s1")
    p_tan.add_argument("--book", type=int, default=None)

    sub.add_parser("down")
    sub.add_parser("report")

    args = ap.parse_args()
    args.scales = parse_scales(args.scales) if hasattr(args, "scales") else []

    if args.cmd == "gen":
        cmd_gen(args)
    elif args.cmd == "down":
        for name in CONTAINERS.values():
            rm_container(name)
    elif args.cmd == "report":
        cmd_report(args)
    elif args.cmd == "groonga":
        book = args.book if args.book is not None else (3 if args.scale == "s1" else 123)
        test_groonga(args.scale, book)
        cmd_report(args)
    elif args.cmd == "tantivy":
        book = args.book if args.book is not None else (3 if args.scale == "s1" else 123)
        test_tantivy(args.scale, book)
        cmd_report(args)
    elif args.cmd == "all":
        if not args.skip_gen:
            cmd_gen(args)
        for scale in args.scales:
            book = 3 if scale == "s1" else 123
            for mode in ("native", "pgroonga"):
                load_pg(mode, scale, args.limit)
                test_pg(mode, scale, book)
            if args.with_groonga:
                test_groonga(scale, book)
            if args.with_tantivy:
                test_tantivy(scale, book)
        cmd_report(args)


if __name__ == "__main__":
    main()
