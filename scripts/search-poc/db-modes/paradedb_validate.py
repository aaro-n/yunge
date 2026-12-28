#!/usr/bin/env python3
"""ParadeDB `pg_search` 专项：1 vCPU / 512 MB + 子串语义 + 范围 + 并发 + 增量 + TLS/ACL。

与 PGroonga 专项同一套 s2 语料、18 条查询与子串真值；区别是索引由
ParadeDB 的 Tantivy 扩展 `pg_search` 提供，查询走 PostgreSQL SQL。

用法：
  python3 scripts/search-poc/db-modes/paradedb_validate.py --scale s2
  python3 scripts/search-poc/db-modes/paradedb_validate.py --scale s2 --phase load
  python3 scripts/search-poc/db-modes/paradedb_validate.py --scale s2 --phase query --reuse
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

OUT = run.HERE / "results-limited" / "paradedb-512"
TLS_DIR = run.DATA / "pg-tls"
NAME = "yunge-pg-paradedb-512"
IMAGE = "paradedb/paradedb:0.27.1-pg16"
MEM = ("--cpus=1", "--memory=512m", "--memory-swap=512m")
PG_CONF = (
    "-c",
    "shared_buffers=96MB",
    "-c",
    "work_mem=4MB",
    "-c",
    "maintenance_work_mem=32MB",
    "-c",
    "max_parallel_maintenance_workers=0",
    "-c",
    "max_connections=20",
)
BENCH_SECONDS = 20
COLD_SECONDS = 12
INDEX = "idx_chunks_paradedb"


def mb(n):
    return "—" if n is None else f"{n / 1024 / 1024:.1f} MB"


def mem_stats(container=NAME):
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
            *PG_CONF,
        ]
    )
    run.wait_pg(NAME)
    # ParadeDB 的 init 脚本会在第一次启动后写 auto-tune 配置并重启 PG；
    # 必须等这次重启完成，否则 CREATE TABLE 会被管理员命令中断。
    time.sleep(8)
    run.wait_pg(NAME)
    # ParadeDB 镜像不一定在目标库自动建扩展；pg_search 依赖 vector，必须按顺序创建。
    installed = run.psql(NAME, "SELECT count(*) FROM pg_extension WHERE extname='pg_search';").strip()
    if installed == "0":
        run.psql(NAME, "CREATE EXTENSION IF NOT EXISTS vector;")
        run.psql(NAME, "CREATE EXTENSION pg_search;")
    run.psql(NAME, run.SCHEMA.read_text(encoding="utf-8"), tuples_only=False)
    return run.psql(NAME, "SELECT version();").strip().splitlines()[0]


def ensure_columns():
    run.psql(
        NAME,
        "ALTER TABLE document_chunks ADD COLUMN IF NOT EXISTS user_id BIGINT;\n"
        "ALTER TABLE document_chunks ADD COLUMN IF NOT EXISTS library_id BIGINT;\n"
        "ALTER TABLE document_chunks ADD COLUMN IF NOT EXISTS collection_ids BIGINT[];\n"
        "UPDATE documents SET user_id = (id / 250)::bigint;\n"
        "UPDATE document_chunks SET "
        "user_id = (document_id / 250)::bigint, "
        "library_id = (document_id / 100)::bigint, "
        "collection_ids = ARRAY[(document_id % 7)::bigint, (100 + document_id % 3)::bigint];\n",
        tuples_only=False,
    )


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
    ensure_columns()
    columns_seconds = round(time.perf_counter() - t0, 2)

    t0 = time.perf_counter()
    run.psql(
        NAME,
        f"""
        CREATE INDEX {INDEX} ON document_chunks
        USING paradedb (
          chunk_id,
          user_id,
          document_id,
          library_id,
          (content_norm::pdb.ngram(2,2,'positions=true','alias=content_bi')),
          (content_norm::pdb.ngram(1,1,'positions=true','alias=content_uni'))
        );
        """,
        tuples_only=False,
        timeout=7200,
    )
    index_seconds = round(time.perf_counter() - t0, 2)
    run.psql(NAME, "ANALYZE documents; ANALYZE document_chunks;")

    docs = int(run.psql(NAME, "SELECT count(*) FROM documents;").strip())
    chunks = int(run.psql(NAME, "SELECT count(*) FROM document_chunks;").strip())
    metrics = {
        "mode": "paradedb-pg-search",
        "scale": scale,
        "image": IMAGE,
        "pg_search_version": run.psql(
            NAME, "SELECT extversion FROM pg_extension WHERE extname='pg_search';"
        ).strip(),
        "docs": docs,
        "chunks": chunks,
        "load_seconds": load_seconds,
        "columns_seconds": columns_seconds,
        "index_seconds": index_seconds,
        "index_size": run.psql(
            NAME, f"SELECT pg_size_pretty(pg_relation_size('{INDEX}'));"
        ).strip(),
        "table_size": run.psql(
            NAME, "SELECT pg_size_pretty(pg_total_relation_size('document_chunks'));"
        ).strip(),
        "db_size": run.psql(NAME, "SELECT pg_size_pretty(pg_database_size('yunge'));").strip(),
        "mem": mem_stats(),
        "limit": True,
    }
    run.write_json(OUT / f"{scale}-paradedb-load.json", metrics)
    print(json.dumps(metrics, ensure_ascii=False))
    return metrics


def qexpr(norm):
    field = "content_uni" if len(norm) == 1 else "content_bi"
    return f"(content_norm::pdb.alias('{field}') ### {run.sql_lit(norm)})"


def scope_filters(scope):
    """返回 (got 条件, truth 条件，truth 侧表别名 c)。"""
    if scope == "all":
        return "", ""
    if scope == "book":
        return "document_id = 123", "c.document_id = 123"
    if scope == "library":
        return "library_id = 1", "c.library_id = 1"
    if scope == "collection":
        return (
            "collection_ids && ARRAY[3]::bigint[]",
            "c.collection_ids && ARRAY[3]::bigint[]",
        )
    if scope == "books10":
        ids = ",".join(str(i) for i in range(0, 10))
        return f"document_id = ANY(ARRAY[{ids}])", f"c.document_id = ANY(ARRAY[{ids}])"
    if scope == "user0":
        return "user_id = 0", "c.user_id = 0"
    raise ValueError(scope)


def correctness(qid, norm, scope="all"):
    got_f, truth_f = scope_filters(scope)
    got_where = f"content_version = 1 AND {qexpr(norm)}"
    if got_f:
        got_where += f" AND {got_f}"
    truth_where = f"t.qid = {qid}"
    if truth_f:
        truth_where += f" AND {truth_f}"
    sql = f"""
WITH got AS (SELECT chunk_id FROM document_chunks WHERE {got_where}),
expected AS (SELECT t.chunk_id FROM truth t JOIN document_chunks c USING (chunk_id)
             WHERE {truth_where})
SELECT (SELECT count(*) FROM got)::text || '|' ||
       (SELECT count(*) FROM expected)::text || '|' ||
       (SELECT count(*) FROM expected e WHERE NOT EXISTS
          (SELECT 1 FROM got g WHERE g.chunk_id = e.chunk_id))::text || '|' ||
       (SELECT count(*) FROM got g WHERE NOT EXISTS
          (SELECT 1 FROM expected e WHERE e.chunk_id = g.chunk_id))::text;
"""
    got, exp, missed, false_pos = map(int, run.psql(NAME, sql).strip().split("|"))
    return {
        "truth": exp,
        "got": got,
        "missed": missed,
        "false_pos": false_pos,
        "recall": run.pct(got - false_pos, exp),
        "precision": run.pct(got - false_pos, got),
        "exact": missed == 0 and false_pos == 0,
    }


def explain_ms(where):
    sql = (
        "EXPLAIN (ANALYZE, FORMAT JSON, COSTS OFF, SUMMARY ON) "
        f"SELECT chunk_id FROM document_chunks WHERE {where};"
    )
    out = run.psql(NAME, sql).strip()
    try:
        return round(float(json.loads(out)[0]["Execution Time"]), 3)
    except (ValueError, KeyError, IndexError):
        return None


def query_suite(scale):
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    records = []
    for q in queries:
        base = correctness(q["qid"], q["norm"], "all")
        where = f"content_version = 1 AND {qexpr(q['norm'])}"
        explain_ms(where)
        times = [explain_ms(where) for _ in range(3)]
        scoped = correctness(q["qid"], q["norm"], "book")
        scoped_where = where + " AND document_id = 123"
        scoped_times = [explain_ms(scoped_where) for _ in range(3)]
        rec = {
            "mode": "paradedb-pg-search",
            "scale": scale,
            "qid": q["qid"],
            "kind": q["kind"],
            "query": q["raw"],
            "norm": q["norm"],
            **base,
            "median_ms": run.median(times),
            "scope": {"book": 123, **scoped, "median_ms": run.median(scoped_times)},
        }
        records.append(rec)
        print(json.dumps(rec, ensure_ascii=False))
    return records


def write_bench_scripts(queries, limit=None):
    paths = []
    suffix = f"-limit{limit}" if limit else ""
    for i, q in enumerate(queries):
        sql = (
            "SELECT chunk_id FROM document_chunks WHERE content_version = 1 "
            f"AND {qexpr(q)}"
            + (f" LIMIT {limit}" if limit else "")
            + ";\n"
        )
        p = OUT / f"bench-q{i}{suffix}.sql"
        p.write_text(sql, encoding="utf-8")
        paths.append(p)
    return paths


def pgbench(concurrency, seconds, scripts, *, ssl=None, prefix="warm"):
    for p in scripts:
        run.docker("cp", str(p), f"{NAME}:/tmp/{p.name}")
    args = ["docker", "exec", "-w", "/tmp", "-e", "PGPASSWORD=x"]
    if ssl is not None:
        args += ["-e", f"PGSSLMODE={ssl}"]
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
    p = run.sh(args, timeout=seconds + 180, check=False)
    summary = p.stdout + p.stderr
    error = None if p.returncode == 0 else summary[-600:]
    tps = None
    m = re.search(r"tps = ([0-9.]+)", summary)
    if m:
        tps = float(m.group(1))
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
        "ssl": ssl,
        "error": error,
    }


def restart_pg():
    run.docker("restart", NAME, timeout=120)
    run.wait_pg(NAME)


def bench(scale):
    queries = [q["norm"] for q in json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))][:7]
    full_scripts = write_bench_scripts(queries)
    limit_scripts = write_bench_scripts(queries, limit=10000)

    def run_set(scripts, prefix):
        restart_pg()
        cold = pgbench(10, COLD_SECONDS, scripts, prefix=f"cold-{prefix}")
        if cold["error"]:
            run.wait_pg(NAME)
        warm = []
        for c in (1, 5, 10):
            b = pgbench(c, BENCH_SECONDS, scripts, prefix=f"warm-{prefix}")
            warm.append(b)
            if b["error"]:
                run.wait_pg(NAME)
        return cold, warm

    full_cold, full_warm = run_set(full_scripts, "full")
    limit_cold, limit_warm = run_set(limit_scripts, "limit")
    return {
        "full": {"cold": full_cold, "warm": full_warm},
        "limit10000": {"cold": limit_cold, "warm": limit_warm},
    }


def truncation_and_scope():
    norm = "的"
    qid = 0
    where = f"content_version = 1 AND {qexpr(norm)}"
    truth = int(run.psql(NAME, "SELECT count(*) FROM truth WHERE qid=0;").strip())
    total = int(run.psql(NAME, f"SELECT count(*) FROM document_chunks WHERE {where};").strip())
    returned = int(
        run.psql(NAME, f"SELECT count(*) FROM (SELECT chunk_id FROM document_chunks WHERE {where} LIMIT 10000) s;").strip()
    )
    fp = int(
        run.psql(
            NAME,
            f"SELECT count(*) FROM (SELECT chunk_id FROM document_chunks WHERE {where} LIMIT 10000) s "
            "WHERE NOT EXISTS (SELECT 1 FROM truth t WHERE t.qid=0 AND t.chunk_id=s.chunk_id);",
        ).strip()
    )
    trunc = {
        "query": norm,
        "truth": truth,
        "total": total,
        "limit": 10000,
        "returned": returned,
        "truncated": total > 10000,
        "false_pos_in_returned": fp,
        "full_ms": explain_ms(where),
        "limit_ms": explain_ms(where + " LIMIT 10000"),
    }
    scope = {}
    for name, filt in [
        ("books10", "document_id = ANY(ARRAY[0,1,2,3,4,5,6,7,8,9])"),
        ("library", "library_id = 1"),
        ("collection", "collection_ids && ARRAY[3]::bigint[]"),
    ]:
        r = correctness(0, norm, name)
        scope[name] = {
            **r,
            "ms": explain_ms(where + " AND " + filt),
        }
    return trunc, scope


def acl_test():
    norm = "的"
    where = f"content_version = 1 AND {qexpr(norm)}"
    unf = run.psql(NAME, f"SELECT count(*), count(DISTINCT document_id) FROM document_chunks WHERE {where};").strip()
    unf_hits, unf_docs = map(int, unf.split("|"))
    cross_b = int(
        run.psql(NAME, f"SELECT count(DISTINCT document_id) FROM document_chunks WHERE {where} AND user_id = 1;").strip()
    )
    a = run.psql(
        NAME,
        f"SELECT count(*), count(DISTINCT document_id) FROM document_chunks WHERE {where} AND user_id = 0;",
    ).strip()
    a_hits, a_docs = map(int, a.split("|"))
    a_cross = int(
        run.psql(
            NAME,
            f"SELECT count(DISTINCT document_id) FROM document_chunks WHERE {where} AND user_id = 0 AND user_id = 1;",
        ).strip()
    )
    return {
        "split_user": 0,
        "unfiltered_hits": unf_hits,
        "unfiltered_docs": unf_docs,
        "unfiltered_cross_user_docs": cross_b,
        "user_a_hits": a_hits,
        "user_a_docs_hit": a_docs,
        "user_a_cross_user_docs": a_cross,
        "filtered_ms": explain_ms(where + " AND user_id = 0"),
    }


def incremental_and_rebuild():
    run.psql(
        NAME,
        "DROP TABLE IF EXISTS inc_chunks;\n"
        "CREATE TABLE inc_chunks (chunk_id BIGINT PRIMARY KEY, content_norm TEXT NOT NULL, content_version BIGINT NOT NULL DEFAULT 1);\n"
        "INSERT INTO inc_chunks (chunk_id, content_norm) SELECT chunk_id, content_norm FROM document_chunks WHERE document_id = 0 LIMIT 200;\n"
        "CREATE INDEX inc_chunks_idx ON inc_chunks USING paradedb ("
        "chunk_id, (content_norm::pdb.ngram(2,2,'positions=true','alias=content_bi')), "
        "(content_norm::pdb.ngram(1,1,'positions=true','alias=content_uni')));",
        tuples_only=False,
        timeout=600,
    )

    def hits(term):
        return int(run.psql(NAME, f"SELECT count(*) FROM inc_chunks WHERE {qexpr(term)};").strip())

    baseline = hits("索引")
    # 直接引用 content_norm 会被 pg_search 判为多个 alias 的歧义列；
    # 用 to_jsonb 取堆上的原始文本，避免解析器把该列当成搜索字段。
    row = run.psql(
        NAME,
        "SELECT chunk_id, to_jsonb(inc_chunks)->>'content_norm' AS content_norm "
        "FROM inc_chunks WHERE (to_jsonb(inc_chunks)->>'content_norm') LIKE '%索引%' LIMIT 1;",
    ).strip()
    target, target_text = row.split("|", 1)
    run.psql(NAME, f"DELETE FROM inc_chunks WHERE chunk_id={int(target)};", tuples_only=False)
    after_delete = hits("索引")
    replacement = target_text.replace("'", "''") + " zzunique-token-2026"
    run.psql(
        NAME,
        f"INSERT INTO inc_chunks (chunk_id, content_norm) VALUES ({int(target)}, '{replacement}');",
        tuples_only=False,
    )
    after_upsert = hits("索引")
    unique = hits("zzunique-token-2026")
    run.psql(NAME, f"DELETE FROM inc_chunks WHERE chunk_id={int(target)};", tuples_only=False)
    after_final = hits("索引")
    unique_after = hits("zzunique-token-2026")
    t0 = time.perf_counter()
    run.psql(NAME, "REINDEX INDEX inc_chunks_idx;", tuples_only=False, timeout=3600)
    reindex_seconds = round(time.perf_counter() - t0, 2)
    run.psql(NAME, "BEGIN; DROP INDEX inc_chunks_idx; ROLLBACK;", tuples_only=False, timeout=600)
    after_rollback = hits("索引")
    return {
        "loaded_chunks": 200,
        "baseline_hits": baseline,
        "after_delete_hits": after_delete,
        "after_upsert_hits": after_upsert,
        "unique_hits": unique,
        "after_final_delete_hits": after_final,
        "unique_after_delete_hits": unique_after,
        "reindex_seconds": reindex_seconds,
        "after_rollback_hits": after_rollback,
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
        "ALTER SYSTEM SET ssl='on';\n"
        "ALTER SYSTEM SET ssl_cert_file='/var/lib/postgresql/data/server.crt';\n"
        "ALTER SYSTEM SET ssl_key_file='/var/lib/postgresql/data/server.key';\n",
        tuples_only=False,
    )
    restart_pg()
    ok = run.docker(
        "exec", "-e", "PGPASSWORD=x", NAME, "psql", "-h", "127.0.0.1", "-U", "postgres",
        "-d", "yunge", "-tAc", "SELECT 1;", check=False,
    )
    bad = run.docker(
        "exec", "-e", "PGPASSWORD=wrong", NAME, "psql", "-h", "127.0.0.1", "-U", "postgres",
        "-d", "yunge", "-tAc", "SELECT 1;", check=False,
    )
    queries = [q["norm"] for q in json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))][:7]
    scripts = write_bench_scripts(queries)
    plain = pgbench(1, 10, scripts, ssl="disable", prefix="tls-plain")
    enc = pgbench(1, 10, scripts, ssl="require", prefix="tls-require")
    return {
        "ssl": run.psql(NAME, "SHOW ssl;").strip(),
        "auth_ok": ok.returncode == 0 and ok.stdout.strip() == "1",
        "auth_bad_rejected": bad.returncode != 0,
        "plain": plain,
        "tls": enc,
        "overhead_p95_ms": round((enc["p95_ms"] or 0) - (plain["p95_ms"] or 0), 2),
        "mem": mem_stats(),
    }


def write_report(scale, version, load_metrics, records, bench_res, trunc, scope, acl, inc, tls):
    OUT.mkdir(parents=True, exist_ok=True)
    with (OUT / f"{scale}-paradedb.jsonl").open("w", encoding="utf-8", newline="\n") as f:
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
        "# ParadeDB `pg_search` 专项验证（1 vCPU / 512 MB）",
        "",
        f"- 镜像：`{IMAGE}` / PostgreSQL **{version}**，`pg_search` **{load_metrics['pg_search_version']}**（Tantivy 索引）",
        f"- 语料：`{scale}`，`{load_metrics['chunks']}` chunk / `{load_metrics['docs']}` 本；同一套 18 条查询与子串真值",
        "- 查询：`content_norm::pdb.alias('content_uni'/'content_bi') ### ...`；1 字走 1-gram，≥2 字走 2-gram；两者 `positions=true`",
        "- 容器：`--cpus=1 --memory=512m --memory-swap=512m`；PG 参数 `shared_buffers=96MB`、`work_mem=4MB`、`maintenance_work_mem=32MB`、`max_parallel_maintenance_workers=0`",
        "",
        "## 1. 加载与索引",
        "",
        "| 指标 | 值 |",
        "| :-- | --: |",
        f"| chunks | {load_metrics['chunks']} |",
        f"| COPY 加载 | {load_metrics['load_seconds']} s |",
        f"| 加 user/library/collection 列 | {load_metrics['columns_seconds']} s |",
        f"| 建 `pg_search` 索引 | {load_metrics['index_seconds']} s |",
        f"| 索引体积 | {load_metrics['index_size']} |",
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
        "### 2.1 全量结果（不设 LIMIT）",
        "",
        "| 轮次 | 并发 | 请求 | p50 / p95 / max | TPS | 错误 |",
        "| :-- | --: | --: | :-- | --: | :-- |",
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
        "| :-- | --: | --: | :-- | --: | :-- |",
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
        "## 3. 10k 截断与范围",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| `的` 真值 / count(*) | {trunc['truth']} / {trunc['total']} |",
        f"| LIMIT 10000 返回 | {trunc['returned']} |",
        f"| truncated | {trunc['truncated']} |",
        f"| 截断结果中的误召回 | {trunc['false_pos_in_returned']} |",
        f"| 全量 / 截断 ms | {trunc['full_ms']} / {trunc['limit_ms']} |",
    ]
    for name, r in scope.items():
        lines.append(f"| {name} | 真值 {r['truth']} / 命中 {r['got']} / 精确 {r['exact']} / {r['ms']} ms |")
    lines += [
        "",
        "## 4. 增量 / 重建 / 回滚",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 增量表加载 | {inc['loaded_chunks']} chunk |",
        f"| `索引` 基线 | {inc['baseline_hits']} |",
        f"| 删除 1 个 chunk 后 | {inc['after_delete_hits']} |",
        f"| 删后重写后 | {inc['after_upsert_hits']} |",
        f"| 唯一词命中 | {inc['unique_hits']} |",
        f"| 再次删除后 `索引` / 唯一词 | {inc['after_final_delete_hits']} / {inc['unique_after_delete_hits']} |",
        f"| `REINDEX` 耗时 | {inc['reindex_seconds']} s |",
        f"| DDL 回滚后命中 | {inc['after_rollback_hits']} |",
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
        f"| 无过滤命中 / 文档 / 跨 user 1 文档 | {acl['unfiltered_hits']} / {acl['unfiltered_docs']} / {acl['unfiltered_cross_user_docs']} |",
        f"| 过滤 user 0 命中 / 文档 / 跨 user 1 文档 | {acl['user_a_hits']} / {acl['user_a_docs_hit']} / {acl['user_a_cross_user_docs']} |",
        f"| 过滤 user 0 延迟 | {acl['filtered_ms']} ms |",
        "",
        "## 7. 结论",
        "",
        "- ParadeDB `pg_search` 在 PG 进程内提供 Tantivy 索引，复用 PG 协议/TLS/认证/备份/分页/ACL，无需独立搜索服务。",
        "- 语义：`ngram(1,1,positions=true)` + `ngram(2,2,positions=true)` 分别覆盖 1 字与 ≥2 字；`###` 做连续子串。",
        "- 仍需按本表判断 512 MB 下的构建峰值、10 并发、增量/重建和 ACL；未达标不得上线。",
    ]
    (OUT / "VALIDATION.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {OUT / 'VALIDATION.md'}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scale", default="s2")
    ap.add_argument("--phase", choices=["all", "load", "query", "bench", "inc", "tls", "report"], default="all")
    ap.add_argument("--reuse", action="store_true", help="复用已运行容器，不重建")
    args = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)

    if args.reuse:
        run.wait_pg(NAME)
        version = run.psql(NAME, "SELECT version();").strip().splitlines()[0]
    else:
        version = start_pg()

    load_metrics = None
    records = []
    bench_res = trunc = scope = acl = inc = tls = None

    if args.phase in ("all", "load"):
        load_metrics = load(args.scale)
    if args.phase in ("all", "query", "bench", "inc", "tls"):
        load_metrics = json.loads((OUT / f"{args.scale}-paradedb-load.json").read_text(encoding="utf-8"))
    if args.phase in ("all", "query"):
        records = query_suite(args.scale)
        run.write_json(OUT / f"{args.scale}-paradedb-records.json", records)
    if args.phase in ("all", "bench"):
        bench_res = bench(args.scale)
        run.write_json(OUT / f"{args.scale}-paradedb-bench.json", bench_res)
    if args.phase in ("all", "query", "bench"):
        trunc, scope = truncation_and_scope()
        acl = acl_test()
        run.write_json(OUT / f"{args.scale}-paradedb-scope.json", {"trunc": trunc, "scope": scope, "acl": acl})
    if args.phase in ("all", "inc"):
        inc = incremental_and_rebuild()
        run.write_json(OUT / f"{args.scale}-paradedb-inc.json", inc)
    if args.phase in ("all", "tls"):
        tls = tls_auth_test(args.scale)
        run.write_json(OUT / f"{args.scale}-paradedb-tls.json", tls)

    if args.phase == "report":
        load_metrics = json.loads((OUT / f"{args.scale}-paradedb-load.json").read_text(encoding="utf-8"))
        records = json.loads((OUT / f"{args.scale}-paradedb-records.json").read_text(encoding="utf-8"))
        bench_res = json.loads((OUT / f"{args.scale}-paradedb-bench.json").read_text(encoding="utf-8"))
        scope_data = json.loads((OUT / f"{args.scale}-paradedb-scope.json").read_text(encoding="utf-8"))
        trunc, scope, acl = scope_data["trunc"], scope_data["scope"], scope_data["acl"]
        inc = json.loads((OUT / f"{args.scale}-paradedb-inc.json").read_text(encoding="utf-8"))
        tls = json.loads((OUT / f"{args.scale}-paradedb-tls.json").read_text(encoding="utf-8"))

    if args.phase in ("all", "report"):
        write_report(args.scale, version, load_metrics, records, bench_res, trunc, scope, acl, inc, tls)


if __name__ == "__main__":
    main()
