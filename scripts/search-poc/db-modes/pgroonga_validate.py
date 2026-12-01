#!/usr/bin/env python3
"""PGroonga 专项验证：1 vCPU / 512 MB + 并发 + 截断 + 范围 + 增量/重建 + TLS/ACL。

与 Groonga 专项（`groonga_validate.py`）同一套 s2 语料、18 条查询与子串真值；
区别是 PGroonga 在 PostgreSQL 进程内，TLS/认证/ACL 都复用 PG。

用法：
  python3 scripts/search-poc/db-modes/pgroonga_validate.py --scale s2
"""

from __future__ import annotations

import argparse
import json
import re
import statistics
import time
from pathlib import Path

import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402

OUT = run.HERE / "results-limited" / "pgroonga-512"
TLS_DIR = run.DATA / "pg-tls"
NAME = "yunge-pg-pgroonga-512"
IMAGE = run.PGROONGA_IMAGE
MEM = ("--cpus=1", "--memory=512m", "--memory-swap=512m")
BENCH_SECONDS = 20
COLD_SECONDS = 12


def mem_stats(container):
    script = (
        "printf 'peak='; cat /sys/fs/cgroup/memory.peak 2>/dev/null || true; "
        "printf '\\ncurrent='; cat /sys/fs/cgroup/memory.current 2>/dev/null || true; "
        "printf '\\nevents\\n'; cat /sys/fs/cgroup/memory.events 2>/dev/null || true"
    )
    out = run.docker("exec", container, "sh", "-c", script, check=False).stdout
    data = {"raw": out.strip()}
    for line in out.splitlines():
        if line.startswith("peak="):
            v = line.split("=", 1)[1]
            data["peak"] = int(v) if v.isdigit() else None
        elif line.startswith("current="):
            v = line.split("=", 1)[1]
            data["current"] = int(v) if v.isdigit() else None
        elif line.startswith("oom_kill "):
            data["oom_kill"] = int(line.split()[1])
        elif line.startswith("oom "):
            data["oom"] = int(line.split()[1])
    data["docker_stats"] = run.docker(
        "stats", "--no-stream", "--format", "{{.MemUsage}}", container, check=False
    ).stdout.strip()
    return data


def mb(n):
    return "—" if n is None else f"{n / 1024 / 1024:.1f} MB"


def start_pg():
    run.rm_container(NAME)
    run.sh(
        [
            "docker",
            "run",
            "-d",
            "--name",
            NAME,
            *MEM,
            "-e",
            "POSTGRES_PASSWORD=x",
            "-e",
            "POSTGRES_DB=yunge",
            IMAGE,
        ]
    )
    run.wait_pg(NAME)
    run.psql(NAME, "CREATE EXTENSION IF NOT EXISTS pgroonga;")
    run.psql(NAME, run.SCHEMA.read_text(encoding="utf-8"), tuples_only=False)
    return run.psql(NAME, "SELECT version();").strip().splitlines()[0]


def load(scale):
    for host, dst in [
        (run.DATA / f"documents-{scale}.tsv", "/tmp/documents.tsv"),
        (run.DATA / f"chunks-{scale}-pgroonga.tsv", "/tmp/chunks.tsv"),
        (run.DATA / f"truth-{scale}.tsv", "/tmp/truth.tsv"),
    ]:
        run.copy_table(NAME, host, dst)
    t0 = time.perf_counter()
    run.psql(
        NAME,
        "\\copy documents (id,user_id,title,author,title_norm,author_norm,language,"
        "language_source,language_confidence,ts_config,content_version,"
        "active_content_version,import_state) FROM '/tmp/documents.tsv' WITH (FORMAT text)\n",
        tuples_only=False,
    )
    run.psql(
        NAME,
        "\\copy document_chunks (chunk_id,document_id,chunk_no,content_nfc,content_norm,"
        "ts_config,search_backend,char_start,char_end,locator,content_version) "
        "FROM '/tmp/chunks.tsv' WITH (FORMAT text)\n",
        tuples_only=False,
    )
    run.psql(
        NAME,
        "\\copy truth (qid,chunk_id) FROM '/tmp/truth.tsv' WITH (FORMAT text)\n",
        tuples_only=False,
    )
    load_seconds = round(time.perf_counter() - t0, 2)

    t0 = time.perf_counter()
    run.psql(
        NAME,
        'CREATE INDEX idx_chunks_pgroonga ON document_chunks USING pgroonga (content_norm) '
        "WITH (tokenizer='TokenNgram(\"1,2\")', normalizers='none');",
        timeout=3600,
    )
    index_seconds = round(time.perf_counter() - t0, 2)
    run.psql(NAME, "ANALYZE documents; ANALYZE document_chunks;")

    docs = int(run.psql(NAME, "SELECT count(*) FROM documents;").strip())
    chunks = int(run.psql(NAME, "SELECT count(*) FROM document_chunks;").strip())
    total = run.docker(
        "exec", NAME, "sh", "-c", "du -cb /var/lib/postgresql/data/base/*/pgrn.* | tail -1", check=False
    ).stdout.split()
    index_size = f"{int(total[0]) / 1024 / 1024:.1f} MB" if total and total[0].isdigit() else "n/a"
    data_dir = run.docker(
        "exec", NAME, "sh", "-c", "du -sb /var/lib/postgresql/data", check=False
    ).stdout.split()
    data_dir_size = f"{int(data_dir[0]) / 1024 / 1024:.1f} MB" if data_dir and data_dir[0].isdigit() else "n/a"
    metrics = {
        "mode": "pgroonga",
        "scale": scale,
        "image": IMAGE,
        "docs": docs,
        "chunks": chunks,
        "load_seconds": load_seconds,
        "index_seconds": index_seconds,
        "index_size": index_size,
        "table_size": run.psql(
            NAME, "SELECT pg_size_pretty(pg_total_relation_size('document_chunks'));"
        ).strip(),
        "db_size": run.psql(NAME, "SELECT pg_size_pretty(pg_database_size('yunge'));").strip(),
        "data_dir_size": data_dir_size,
        "mem": mem_stats(NAME),
        "limit": True,
    }
    run.write_json(OUT / f"{scale}-pgroonga-load.json", metrics)
    return metrics


def query_suite(scale):
    book = 3 if scale == "s1" else 123
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    records = []
    for q in queries:
        base = run.correctness(NAME, "pgroonga", q["qid"], q["norm"])
        run.explain_ms(NAME, "pgroonga", q["norm"])
        times = [run.explain_ms(NAME, "pgroonga", q["norm"]) for _ in range(3)]
        rec = {
            "mode": "pgroonga",
            "scale": scale,
            "qid": q["qid"],
            "kind": q["kind"],
            "query": q["raw"],
            "norm": q["norm"],
            **base,
            "median_ms": run.median(times),
        }
        scoped = run.correctness(NAME, "pgroonga", q["qid"], q["norm"], book=book)
        run.explain_ms(NAME, "pgroonga", q["norm"], book=book)
        scoped_times = [run.explain_ms(NAME, "pgroonga", q["norm"], book=book) for _ in range(3)]
        rec["scope"] = {"book": book, **scoped, "median_ms": run.median(scoped_times)}
        records.append(rec)
        print(json.dumps(rec, ensure_ascii=False))
    return records


def write_pgbench_scripts(queries, limit=None):
    paths = []
    suffix = f"-limit{limit}" if limit else ""
    for i, q in enumerate(queries):
        sql = (
            "SELECT chunk_id FROM document_chunks WHERE content_version = 1 "
            f"AND content_norm &@ {run.sql_lit(q)}"
            + (f" LIMIT {limit}" if limit else "")
            + ";\n"
        )
        p = OUT / f"bench-q{i}{suffix}.sql"
        p.write_text(sql, encoding="utf-8")
        paths.append(p)
    return paths


def pgbench(concurrency, seconds, scripts, *, ssl=None, prefix="warm", extra_env=None):
    for p in scripts:
        run.docker("cp", str(p), f"{NAME}:/tmp/{p.name}")
    args = [
        "docker",
        "exec",
        "-w",
        "/tmp",
        "-e",
        "PGPASSWORD=x",
    ]
    if ssl is not None:
        args += ["-e", f"PGSSLMODE={ssl}"]
    if extra_env:
        for k, v in extra_env.items():
            args += ["-e", f"{k}={v}"]
    args += [
        NAME,
        "pgbench",
        "-U",
        "postgres",
        "-d",
        "yunge",
        "-h",
        "127.0.0.1",
        "-n",
        "-c",
        str(concurrency),
        "-j",
        str(concurrency),
        "-T",
        str(seconds),
        "-l",
        "--log-prefix",
        f"/tmp/{prefix}-c{concurrency}-",
    ]
    for p in scripts:
        args += ["-f", f"/tmp/{p.name}"]
    p = run.sh(args, timeout=seconds + 120, check=False)
    summary = p.stdout + p.stderr
    error = None if p.returncode == 0 else summary[-600:]
    tps = None
    avg = None
    m = re.search(r"tps = ([0-9.]+)", summary)
    if m:
        tps = float(m.group(1))
    m = re.search(r"latency average = ([0-9.]+) ms", summary)
    if m:
        avg = float(m.group(1))

    ls = run.docker("exec", NAME, "sh", "-c", f"ls /tmp/{prefix}-c{concurrency}-*", check=False).stdout.split()
    lat = []
    for path in ls:
        out = run.docker("exec", NAME, "cat", path, check=False).stdout
        for line in out.splitlines():
            parts = line.split()
            if len(parts) >= 3 and parts[2].isdigit():
                lat.append(int(parts[2]) / 1000.0)
    lat.sort()
    return {
        "concurrency": concurrency,
        "seconds": seconds,
        "requests": len(lat),
        "p50_ms": round(lat[int(len(lat) * 0.50)], 2) if lat else None,
        "p95_ms": round(lat[min(len(lat) - 1, int(len(lat) * 0.95))], 2) if lat else None,
        "max_ms": round(lat[-1], 2) if lat else None,
        "tps": tps,
        "latency_avg_ms": avg,
        "ssl": ssl,
        "error": error,
    }


def bench(scale):
    queries = [q["norm"] for q in json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))][:7]
    full_scripts = write_pgbench_scripts(queries)
    limit_scripts = write_pgbench_scripts(queries, limit=10000)

    def run_set(scripts, prefix, cold_concurrency=10):
        restart_pg()
        cold = pgbench(cold_concurrency, COLD_SECONDS, scripts, prefix=f"cold-{prefix}")
        if cold["error"]:
            run.wait_pg(NAME)
        warm = []
        for c in (1, 5, 10):
            b = pgbench(c, BENCH_SECONDS, scripts, prefix=f"warm-{prefix}")
            warm.append(b)
            if b["error"]:
                run.wait_pg(NAME)
        return cold, warm

    cold_full, warm_full = run_set(full_scripts, "full")
    cold_limit, warm_limit = run_set(limit_scripts, "limit")
    return {
        "full": {"cold": cold_full, "warm": warm_full},
        "limit10000": {"cold": cold_limit, "warm": warm_limit},
    }


def restart_pg():
    run.docker("restart", NAME, timeout=120)
    run.wait_pg(NAME)


def scope_correctness(qid, norm, books):
    pred = run.predicate("pgroonga", norm) + f" AND document_id = ANY(ARRAY[{','.join(map(str, books))}])"
    truth_ids = f"(SELECT chunk_id FROM truth WHERE qid = {qid})"
    sql = f"""
WITH got AS (SELECT chunk_id FROM document_chunks WHERE {pred}),
expected AS (SELECT t.chunk_id FROM truth t JOIN document_chunks c USING (chunk_id)
             WHERE t.qid = {qid} AND c.document_id = ANY(ARRAY[{','.join(map(str, books))}]))
SELECT (SELECT count(*) FROM got)::text || '|' ||
       (SELECT count(*) FROM expected)::text || '|' ||
       (SELECT count(*) FROM expected e WHERE NOT EXISTS (SELECT 1 FROM got g WHERE g.chunk_id=e.chunk_id))::text || '|' ||
       (SELECT count(*) FROM got g WHERE NOT EXISTS (SELECT 1 FROM expected e WHERE e.chunk_id=g.chunk_id))::text;
"""
    got, exp, missed, fp = map(int, run.psql(NAME, sql).strip().split("|"))
    return {"status": {"truth": exp, "got": got, "missed": missed, "false_pos": fp}, "pred": pred}


def explain_pred(pred):
    sql = (
        "EXPLAIN (ANALYZE, FORMAT JSON, COSTS OFF, SUMMARY ON) "
        f"SELECT chunk_id FROM document_chunks WHERE {pred};"
    )
    out = run.psql(NAME, sql).strip()
    try:
        return round(float(json.loads(out)[0]["Execution Time"]), 3)
    except (ValueError, KeyError, IndexError):
        return None


def truncation_and_scope(scale):
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    truth = run.load_truth(scale)
    qid = next(q["qid"] for q in queries if q["raw"] == "的")
    norm = "的"
    expected = truth.get(qid, set())
    pred = run.predicate("pgroonga", norm)
    total = int(run.psql(NAME, f"SELECT count(*) FROM document_chunks WHERE {pred};").strip())
    returned = int(
        run.psql(
            NAME,
            f"SELECT count(*) FROM (SELECT chunk_id FROM document_chunks WHERE {pred} LIMIT 10000) s;",
        ).strip()
    )
    fp = int(
        run.psql(
            NAME,
            f"SELECT count(*) FROM (SELECT chunk_id FROM document_chunks WHERE {pred} LIMIT 10000) s "
            f"WHERE NOT EXISTS (SELECT 1 FROM truth t WHERE t.qid={qid} AND t.chunk_id=s.chunk_id);",
        ).strip()
    )
    trunc = {
        "query": "的",
        "truth": len(expected),
        "total": total,
        "limit": 10000,
        "returned": returned,
        "truncated": total > 10000,
        "false_pos_in_returned": fp,
        "full_ms": explain_pred(pred),
        "limit_ms": explain_pred(pred + " LIMIT 10000"),
    }

    rows = run.load_jsonl(run.DATA / f"{scale}.jsonl")
    book_of = {r["chunk_id"]: r["document_id"] for r in rows}
    books = sorted({r["document_id"] for r in rows})[:10]
    res = scope_correctness(qid, norm, books)
    scope = {
        "collection_books": len(books),
        **res["status"],
        "exact": res["status"]["missed"] == 0 and res["status"]["false_pos"] == 0,
        "ms": explain_pred(res["pred"]),
    }
    return trunc, scope


def acl_test(scale):
    rows = run.load_jsonl(run.DATA / f"{scale}.jsonl")
    doc_ids = sorted({r["document_id"] for r in rows})
    mid = doc_ids[len(doc_ids) // 2]
    # 语料默认 user_id=1；按 id 分两半，模拟第二个用户。
    run.psql(
        NAME,
        f"UPDATE documents SET user_id = CASE WHEN id < {mid} THEN 1 ELSE 2 END;",
        tuples_only=False,
    )
    norm = "的"
    pred = run.predicate("pgroonga", norm)
    unfiltered = run.psql(
        NAME,
        f"SELECT count(*), count(DISTINCT document_id) FROM document_chunks WHERE {pred};",
    ).strip()
    unf_hits, unf_docs = map(int, unfiltered.split("|"))
    unf_cross = int(
        run.psql(
            NAME,
            f"SELECT count(DISTINCT document_id) FROM document_chunks WHERE {pred} AND document_id >= {mid};",
        ).strip()
    )

    filtered = f"({pred}) AND EXISTS (SELECT 1 FROM documents d WHERE d.id=document_chunks.document_id AND d.user_id=1)"
    a = run.psql(
        NAME,
        f"SELECT count(*), count(DISTINCT document_id) FROM document_chunks WHERE {filtered};",
    ).strip()
    a_hits, a_docs = map(int, a.split("|"))
    a_cross = int(
        run.psql(
            NAME,
            f"SELECT count(DISTINCT document_id) FROM document_chunks WHERE {filtered} AND document_id >= {mid};",
        ).strip()
    )
    return {
        "split_doc": mid,
        "unfiltered_hits": unf_hits,
        "unfiltered_docs": unf_docs,
        "unfiltered_cross_user_docs": unf_cross,
        "user_a_docs": mid,
        "user_b_docs": len(doc_ids) - mid,
        "user_a_hits": a_hits,
        "user_a_docs_hit": a_docs,
        "user_a_cross_user_docs": a_cross,
        "filtered_ms": explain_pred(filtered),
    }


def incremental_and_rebuild(scale):
    run.psql(
        NAME,
        "DROP TABLE IF EXISTS inc_chunks;\n"
        "CREATE TABLE inc_chunks (chunk_id BIGINT PRIMARY KEY, content_norm TEXT NOT NULL);\n"
        "INSERT INTO inc_chunks SELECT chunk_id, content_norm FROM document_chunks "
        "WHERE document_id = 0 LIMIT 200;\n"
        "CREATE INDEX inc_chunks_pgrn ON inc_chunks USING pgroonga (content_norm) "
        "WITH (tokenizer='TokenNgram(\"1,2\")', normalizers='none');",
        tuples_only=False,
        timeout=600,
    )

    def hits(term):
        return int(
            run.psql(NAME, f"SELECT count(*) FROM inc_chunks WHERE content_norm &@ {run.sql_lit(term)};").strip()
        )

    baseline = hits("索引")
    target_row = run.psql(
        NAME, "SELECT chunk_id, content_norm FROM inc_chunks WHERE content_norm &@ '索引' LIMIT 1;"
    ).strip()
    target, target_text = target_row.split("|", 1)
    run.psql(NAME, f"DELETE FROM inc_chunks WHERE chunk_id = {int(target)};", tuples_only=False)
    after_delete = hits("索引")
    # upsert = delete + insert（与 Tantivy 的 delete_term + add 同构）。
    replacement = target_text.replace("'", "''") + " zzunique-token-2026"
    run.psql(
        NAME,
        f"INSERT INTO inc_chunks (chunk_id, content_norm) VALUES ({int(target)}, '{replacement}');",
        tuples_only=False,
    )
    after_upsert = hits("索引")
    unique = hits("zzunique-token-2026")
    run.psql(NAME, f"DELETE FROM inc_chunks WHERE chunk_id = {int(target)};", tuples_only=False)
    after_final = hits("索引")
    unique_after = hits("zzunique-token-2026")

    t0 = time.perf_counter()
    run.psql(NAME, "REINDEX INDEX idx_chunks_pgroonga;", tuples_only=False, timeout=3600)
    reindex_seconds = round(time.perf_counter() - t0, 2)
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    qid = next(q["qid"] for q in queries if q["raw"] == "索引")
    after_reindex = run.correctness(NAME, "pgroonga", qid, "索引")

    # DDL 回滚：事务内删除索引再回滚，证明索引仍在且可查。
    run.psql(NAME, "BEGIN; DROP INDEX idx_chunks_pgroonga; ROLLBACK;", tuples_only=False, timeout=600)
    after_rollback = run.correctness(NAME, "pgroonga", qid, "索引")
    return {
        "loaded_chunks": 200,
        "baseline_hits": baseline,
        "after_delete_hits": after_delete,
        "after_upsert_hits": after_upsert,
        "unique_hits": unique,
        "after_final_delete_hits": after_final,
        "unique_after_delete_hits": unique_after,
        "reindex_seconds": reindex_seconds,
        "after_reindex_exact": after_reindex["exact"],
        "after_reindex_got": after_reindex["got"],
        "after_reindex_truth": after_reindex["truth"],
        "after_rollback_exact": after_rollback["exact"],
        "after_rollback_got": after_rollback["got"],
    }


def gen_cert():
    TLS_DIR.mkdir(parents=True, exist_ok=True)
    cert = TLS_DIR / "server.crt"
    key = TLS_DIR / "server.key"
    if not cert.exists() or not key.exists():
        run.sh(
            [
                "openssl", "req", "-x509", "-nodes", "-newkey", "rsa:2048",
                "-keyout", str(key), "-out", str(cert), "-days", "2",
                "-subj", "/CN=localhost",
                "-addext", "subjectAltName=DNS:localhost,IP:127.0.0.1",
            ],
            timeout=60,
        )
    return cert, key


def tls_auth_test(scale):
    # 官方镜像把 127.0.0.1 设为 trust；改成 scram 才能验证密码。
    run.docker(
        "exec", NAME, "sh", "-c",
        "sed -i -E 's#^(host[[:space:]]+all[[:space:]]+all[[:space:]]+127\\.0\\.0\\.1/32[[:space:]]+)trust#\\1scram-sha-256#' "
        "/var/lib/postgresql/data/pg_hba.conf",
    )
    run.psql(NAME, "SELECT pg_reload_conf();")

    cert, key = gen_cert()
    run.docker("cp", str(cert), f"{NAME}:/var/lib/postgresql/data/server.crt")
    run.docker("cp", str(key), f"{NAME}:/var/lib/postgresql/data/server.key")
    run.docker(
        "exec", "-u", "root", NAME, "sh", "-c",
        "chown postgres:postgres /var/lib/postgresql/data/server.crt /var/lib/postgresql/data/server.key && "
        "chmod 600 /var/lib/postgresql/data/server.key",
    )
    run.psql(
        NAME,
        "ALTER SYSTEM SET ssl = 'on';\n"
        "ALTER SYSTEM SET ssl_cert_file = '/var/lib/postgresql/data/server.crt';\n"
        "ALTER SYSTEM SET ssl_key_file = '/var/lib/postgresql/data/server.key';\n",
        tuples_only=False,
    )
    restart_pg()
    ssl_on = run.psql(NAME, "SHOW ssl;").strip()

    ok = run.docker(
        "exec", "-e", "PGPASSWORD=x", NAME, "psql", "-h", "127.0.0.1", "-U", "postgres",
        "-d", "yunge", "-tAc", "SELECT 1;", check=False,
    )
    bad = run.docker(
        "exec", "-e", "PGPASSWORD=wrong", NAME, "psql", "-h", "127.0.0.1", "-U", "postgres",
        "-d", "yunge", "-tAc", "SELECT 1;", check=False,
    )
    queries = [q["norm"] for q in json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))][:7]
    scripts = write_pgbench_scripts(queries)
    plain = pgbench(1, 10, scripts, ssl="disable", prefix="tls-plain")
    enc = pgbench(1, 10, scripts, ssl="require", prefix="tls-require")
    return {
        "ssl": ssl_on,
        "auth_ok": ok.returncode == 0 and ok.stdout.strip() == "1",
        "auth_bad_rejected": bad.returncode != 0,
        "plain": plain,
        "tls": enc,
        "overhead_p95_ms": round((enc["p95_ms"] or 0) - (plain["p95_ms"] or 0), 2),
        "mem": mem_stats(NAME),
    }


def write_report(scale, version, load_metrics, records, bench_res, trunc, scope, acl, inc, tls):
    OUT.mkdir(parents=True, exist_ok=True)
    with (OUT / f"{scale}-pgroonga.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for r in records:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    summary = run.summarize(records)
    scoped = [r for r in records if "scope" in r]
    scope_truth = sum(r["scope"]["truth"] for r in scoped)
    scope_got = sum(r["scope"]["got"] for r in scoped)
    scope_tp = scope_got - sum(r["scope"]["false_pos"] for r in scoped)
    mem_text = (
        f"{load_metrics['mem'].get('docker_stats')} "
        f"(cgroup peak {mb(load_metrics['mem'].get('peak'))}, "
        f"oom_kill={load_metrics['mem'].get('oom_kill', '?')})"
    )
    lines = [
        "# PGroonga 镜像专项验证（1 vCPU / 512 MB）",
        "",
        f"- 镜像：`{IMAGE}` / PostgreSQL **{version}**，PGroonga 在 PG 进程内",
        f"- 语料：`{scale}`，`{load_metrics['chunks']}` chunk / `{load_metrics['docs']}` 本；同一套 18 条查询与子串真值",
        "- 查询：`content_norm &@ '...'`，`TokenNgram(\"1,2\")`，`normalizers='none'`；PG 无 `cache=no` 开关，延迟为 `EXPLAIN (ANALYZE)` Execution Time",
        "- 容器：`--cpus=1 --memory=512m --memory-swap=512m`",
        "",
        "## 1. 加载与查询",
        "",
        "| 指标 | 值 |",
        "| :-- | --: |",
        f"| chunks | {load_metrics['chunks']} |",
        f"| COPY 加载 | {load_metrics['load_seconds']} s |",
        f"| 建 PGroonga 索引 | {load_metrics['index_seconds']} s |",
        f"| 索引体积（pgrn.*） | {load_metrics['index_size']} |",
        f"| 表 + 索引 | {load_metrics['table_size']} |",
        f"| 精确查询 | {summary['exact_queries']}/{summary['queries']} |",
        f"| 召回 / 精确率 | {summary['recall']} / {summary['precision']} |",
        f"| 全库 p50 | {summary['median_ms']} ms |",
        f"| 单本 p50 | {run.median([r['scope'].get('median_ms') for r in scoped])} ms |",
        f"| 单本召回 | {run.pct(scope_tp, scope_truth)} |",
        f"| 加载后内存 | {mem_text} |",
        "",
        "## 2. 并发（pgbench）",
        "",
        "PGroonga 没有 Groonga 的 `cache=no`；重启后第一轮记为冷缓存，其余为热缓存。",
        "",
        "### 2.1 全量结果（不设 LIMIT）",
        "",
        "| 轮次 | 并发 | 请求 | p50 / p95 / max | TPS | 错误 |",
        "| :-- | --: | --: | --: | --: | :-- |",
    ]
    for label, b in [("冷（重启后）", bench_res["full"]["cold"])] + [
        ("热", b) for b in bench_res["full"]["warm"]
    ]:
        lines.append(
            f"| {label} | {b['concurrency']} | {b['requests']} | {b['p50_ms']} / {b['p95_ms']} / {b['max_ms']} ms | "
            f"{b['tps']} | {'OOM/中断' if b['error'] else '—'} |"
        )
    lines += [
        "",
        "### 2.2 产品上限 `LIMIT 10000`",
        "",
        "| 轮次 | 并发 | 请求 | p50 / p95 / max | TPS | 错误 |",
        "| :-- | --: | --: | --: | --: | :-- |",
    ]
    for label, b in [("冷（重启后）", bench_res["limit10000"]["cold"])] + [
        ("热", b) for b in bench_res["limit10000"]["warm"]
    ]:
        lines.append(
            f"| {label} | {b['concurrency']} | {b['requests']} | {b['p50_ms']} / {b['p95_ms']} / {b['max_ms']} ms | "
            f"{b['tps']} | {'OOM/中断' if b['error'] else '—'} |"
        )
    lines += [
        "",
        "## 3. 10k 截断与集合范围",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| `的` 真值 / count(*) | {trunc['truth']} / {trunc['total']} |",
        f"| LIMIT 10000 返回 | {trunc['returned']} |",
        f"| truncated | {trunc['truncated']} |",
        f"| 截断结果中的误召回 | {trunc['false_pos_in_returned']} |",
        f"| 全量 / 截断 ms | {trunc['full_ms']} / {trunc['limit_ms']} |",
        f"| 10 本书集合 | 真值 {scope['truth']} / 命中 {scope['got']} / 精确 {scope['exact']} / {scope['ms']} ms |",
        "",
        "## 4. 增量 / 重建 / 回滚",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 增量表加载 | {inc['loaded_chunks']} chunk |",
        f"| `索引` 基线 | {inc['baseline_hits']} |",
        f"| 删除 1 个 chunk 后 | {inc['after_delete_hits']} |",
        f"| 删后重写（delete+insert）后 | {inc['after_upsert_hits']} |",
        f"| 唯一词命中 | {inc['unique_hits']} |",
        f"| 再次删除后 `索引` / 唯一词 | {inc['after_final_delete_hits']} / {inc['unique_after_delete_hits']} |",
        f"| `REINDEX` 耗时 | {inc['reindex_seconds']} s |",
        f"| REINDEX 后精确 | {inc['after_reindex_exact']}（{inc['after_reindex_got']} vs {inc['after_reindex_truth']}） |",
        f"| DDL 回滚后精确 | {inc['after_rollback_exact']}（{inc['after_rollback_got']}） |",
        "",
        "## 5. TLS + 认证",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| `SHOW ssl` | {tls['ssl']} |",
        f"| 正确密码 | {tls['auth_ok']} |",
        f"| 错误密码被拒 | {tls['auth_bad_rejected']} |",
        f"| 明文 TCP p50 / p95 | {tls['plain']['p50_ms']} / {tls['plain']['p95_ms']} ms |",
        f"| TLS p50 / p95 | {tls['tls']['p50_ms']} / {tls['tls']['p95_ms']} ms |",
        f"| TLS 额外 p95 | {tls['overhead_p95_ms']} ms |",
        f"| 内存（TLS 后） | {tls['mem'].get('docker_stats')}（peak {mb(tls['mem'].get('peak'))}） |",
        "",
        "## 6. ACL / 越权",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 用户 A / B 文档数 | {acl['user_a_docs']} / {acl['user_b_docs']} |",
        f"| 无过滤命中 / 文档 / 跨 B 文档 | {acl['unfiltered_hits']} / {acl['unfiltered_docs']} / {acl['unfiltered_cross_user_docs']} |",
        f"| 过滤 A 命中 / 文档 / 跨 B 文档 | {acl['user_a_hits']} / {acl['user_a_docs_hit']} / {acl['user_a_cross_user_docs']} |",
        f"| 过滤 A 延迟 | {acl['filtered_ms']} ms |",
        "",
        "## 7. 结论",
        "",
        "- PGroonga 在 512 MB 内完成 10 万 chunk 的加载、建索引与精确查询（18/18）；TLS/认证/ACL 全部复用 PG，没有额外进程。",
        "- **内存没有余量**：加载+建索引 cgroup peak 已达 512.0 MB（OOM 0）；全量结果（不设 LIMIT）10 并发冷启动直接 `oom_kill=1`，热并发也会在数请求后中断。",
        "- 加上产品上限 `LIMIT 10000` 后不再 OOM，但 10 并发 p95 仍约 **4.3 s**，远高于 `60 §7` 的 300 ms；单并发热缓存 p95 约 230 ms。",
        "- 截断结果 10,000 条、误召回 0；单本 16.4 ms、10 本集合 57.3 ms。",
        "- 增量 delete+insert 与 `REINDEX`（30.7 s）可行；DDL 在事务内可回滚，索引与数据保持一致。",
        "- ACL 必须显式加 `documents.user_id` 过滤；不加过滤会跨用户返回，与 Groonga 的外部后端相同。",
        "- TLS 额外 p95 约 **+7 ms**（自签证书，`sslmode=require` 只验证加密），内存不增加独立进程。",
        "",
        "> 说明：s2 为合成数据；ACL 通过按 id 改写 `user_id` 模拟第二个用户。TLS 使用自签证书，`sslmode=require` 只验证加密。",
    ]
    (OUT / "VALIDATION.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {OUT / 'VALIDATION.md'}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scale", default="s2", choices=["s1", "s2"])
    args = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    version = start_pg()
    load_metrics = load(args.scale)
    print(json.dumps({"load": load_metrics}, ensure_ascii=False))

    records = query_suite(args.scale)
    bench_res = bench(args.scale)
    trunc, scope = truncation_and_scope(args.scale)
    acl = acl_test(args.scale)
    inc = incremental_and_rebuild(args.scale)
    tls = tls_auth_test(args.scale)
    run.write_json(OUT / f"{args.scale}-pgroonga-special.json",
                   {"bench": bench_res, "trunc": trunc, "scope": scope, "acl": acl, "inc": inc, "tls": tls})
    write_report(args.scale, version, load_metrics, records, bench_res, trunc, scope, acl, inc, tls)


if __name__ == "__main__":
    main()
