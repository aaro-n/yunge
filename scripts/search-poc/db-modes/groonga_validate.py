#!/usr/bin/env python3
"""Groonga 专项验证：1 vCPU / 512 MB + 并发 + 截断 + 范围 + 增量/重建 + TLS/ACL。

复用 db-modes 的 s1/s2 语料、18 条查询、子串真值；与之前 Tantivy 512 MB 的验证方式一致。
结果写入 results-limited/groonga-512/，并生成 VALIDATION.md。

用法：
  python3 scripts/search-poc/db-modes/groonga_validate.py --scale s2
"""

from __future__ import annotations

import argparse
import base64
import json
import ssl
import statistics
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402

OUT = run.HERE / "results-limited" / "groonga-512"
TLS_DIR = run.DATA / "groonga-tls"
NGINX_NAME = "yunge-nginx"
GROONGA_NAME = "yunge-groonga-512"
NETWORK = "yunge-search-net"
IMAGE = run.GROONGA_IMAGE
MEM_LIMIT = "512m"
NGINX_MEM = "64m"
HTTPS_PORT = 10443
HTTP_PORT = 10041
AUTH_USER = "yunge"
AUTH_PASS = "yunge-test-pass"


def ensure_network():
    p = run.sh(["docker", "network", "inspect", NETWORK], check=False)
    if p.returncode != 0:
        run.sh(["docker", "network", "create", NETWORK])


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
            data["peak"] = int(line.split("=", 1)[1]) if line.split("=", 1)[1].isdigit() else None
        elif line.startswith("current="):
            data["current"] = int(line.split("=", 1)[1]) if line.split("=", 1)[1].isdigit() else None
        elif line.startswith("oom_kill "):
            data["oom_kill"] = int(line.split()[1])
        elif line.startswith("oom "):
            data["oom"] = int(line.split()[1])
    stats = run.docker("stats", "--no-stream", "--format", "{{.MemUsage}}", container, check=False).stdout.strip()
    data["docker_stats"] = stats
    return data


def gb(n):
    return "—" if n is None else f"{n / 1024 / 1024:.1f} MB"


def start_groonga():
    run.rm_container(GROONGA_NAME)
    run.sh(
        [
            "docker",
            "run",
            "-d",
            "--name",
            GROONGA_NAME,
            "--network",
            NETWORK,
            "--cpus=1",
            "--memory=512m",
            "--memory-swap=512m",
            "-p",
            f"{HTTP_PORT}:{HTTP_PORT}",
            IMAGE,
        ]
    )
    run.wait_groonga()
    status = run.groonga_call("/d/status")
    return status[1].get("version", "unknown")


def select_raw(table, q, *, limit=-1, filter_extra=None):
    cond = f'content @ "{run.groonga_escape(q)}"'
    if filter_extra:
        cond = f"({filter_extra}) && ({cond})"
    t0 = time.perf_counter()
    resp = run.groonga_call(
        "/d/select",
        {
            "table": table,
            "filter": cond,
            "output_columns": "chunk_id,doc_id",
            "limit": str(limit),
            "cache": "no",
        },
    )
    wall = (time.perf_counter() - t0) * 1000
    body = run.groonga_check(resp, "select")
    table_body = body[0]
    n_hits = int(table_body[0][0])
    rows = table_body[2:]
    return {
        "n_hits": n_hits,
        "rows": [(int(r[0]), int(r[1])) for r in rows],
        "server_ms": round(resp[0][2] * 1000, 3),
        "wall_ms": round(wall, 3),
    }


def load_truth(scale):
    return run.load_truth(scale)


def truth_for_books(truth_by_qid, qid, book_of, books):
    return {cid for cid in truth_by_qid.get(qid, set()) if book_of.get(cid) in books}


def query_suite(scale, container):
    rows = run.load_jsonl(run.DATA / f"{scale}.jsonl")
    book_of = {r["chunk_id"]: r["document_id"] for r in rows}
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    truth = load_truth(scale)
    book = 3 if scale == "s1" else 123
    records = []
    for q in queries:
        expected = truth.get(q["qid"], set())
        times, walls, got = [], [], set()
        for _ in range(3):
            res = select_raw("Chunks", q["norm"])
            got |= {cid for cid, _ in res["rows"]}
            times.append(res["server_ms"])
            walls.append(res["wall_ms"])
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
            "recall": run.pct(inter, len(expected)),
            "precision": run.pct(inter, len(got)),
            "exact": got == expected,
            "median_ms": run.median(times),
            "median_wall_ms": run.median(walls),
        }
        scoped_expected = truth_for_books(truth, q["qid"], book_of, {book})
        st, sw, sg = [], [], set()
        for _ in range(3):
            res = select_raw("Chunks", q["norm"], filter_extra=f'doc_key == "{book}"')
            sg |= {cid for cid, _ in res["rows"]}
            st.append(res["server_ms"])
            sw.append(res["wall_ms"])
        s_inter = len(sg & scoped_expected)
        rec["scope"] = {
            "book": book,
            "truth": len(scoped_expected),
            "got": len(sg),
            "missed": len(scoped_expected - sg),
            "false_pos": len(sg - scoped_expected),
            "recall": run.pct(s_inter, len(scoped_expected)),
            "precision": run.pct(s_inter, len(sg)),
            "exact": sg == scoped_expected,
            "median_ms": run.median(st),
            "median_wall_ms": run.median(sw),
        }
        records.append(rec)
        print(json.dumps(rec, ensure_ascii=False))
    return records


def bench(queries, concurrency, total):
    def one(i):
        q = queries[i % len(queries)]
        res = select_raw("Chunks", q, limit=-1)
        return res["wall_ms"], res["server_ms"], len(res["rows"])

    t0 = time.perf_counter()
    with ThreadPoolExecutor(max_workers=concurrency) as ex:
        results = list(ex.map(one, range(total)))
    wall = (time.perf_counter() - t0) * 1000
    client = sorted(r[0] for r in results)
    server = sorted(r[1] for r in results)

    def pct(vals, p):
        return round(vals[min(len(vals) - 1, int(len(vals) * p))], 1)

    return {
        "concurrency": concurrency,
        "requests": total,
        "client_p50_ms": pct(client, 0.50),
        "client_p95_ms": pct(client, 0.95),
        "server_p50_ms": pct(server, 0.50),
        "server_p95_ms": pct(server, 0.95),
        "wall_ms": round(wall, 1),
        "qps": round(total / (wall / 1000), 1),
        "hits_sum": sum(r[2] for r in results),
    }


def truncation_and_scope(scale):
    rows = run.load_jsonl(run.DATA / f"{scale}.jsonl")
    book_of = {r["chunk_id"]: r["document_id"] for r in rows}
    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    truth = load_truth(scale)
    qid = next(q["qid"] for q in queries if q["raw"] == "的")
    expected = truth.get(qid, set())

    full = select_raw("Chunks", "的", limit=-1)
    capped = select_raw("Chunks", "的", limit=10000)
    capped_ids = {cid for cid, _ in capped["rows"]}
    trunc = {
        "query": "的",
        "truth": len(expected),
        "full_n_hits": full["n_hits"],
        "full_returned": len(full["rows"]),
        "limit": 10000,
        "limit_n_hits": capped["n_hits"],
        "limit_returned": len(capped["rows"]),
        "truncated": capped["n_hits"] > 10000,
        "false_pos_in_returned": len(capped_ids - expected),
        "full_server_ms": full["server_ms"],
        "full_wall_ms": full["wall_ms"],
        "limit_server_ms": capped["server_ms"],
        "limit_wall_ms": capped["wall_ms"],
    }

    books = sorted({r["document_id"] for r in rows})[:10]
    cond = " || ".join(f'doc_key == "{b}"' for b in books)
    coll = select_raw("Chunks", "的", filter_extra=cond)
    coll_ids = {cid for cid, _ in coll["rows"]}
    coll_truth = truth_for_books(truth, qid, book_of, set(books))
    scope = {
        "collection_books": len(books),
        "truth": len(coll_truth),
        "got": len(coll_ids),
        "missed": len(coll_truth - coll_ids),
        "false_pos": len(coll_ids - coll_truth),
        "exact": coll_ids == coll_truth,
        "server_ms": coll["server_ms"],
        "wall_ms": coll["wall_ms"],
    }
    return trunc, scope


def acl_test(scale):
    rows = run.load_jsonl(run.DATA / f"{scale}.jsonl")
    doc_ids = sorted({r["document_id"] for r in rows})
    mid = len(doc_ids) // 2
    user_a = set(doc_ids[:mid])
    user_b = set(doc_ids[mid:])

    def fetch(books):
        cond = " || ".join(f'doc_key == "{b}"' for b in sorted(books))
        res = select_raw("Chunks", "的", filter_extra=cond)
        got_books = {did for _, did in res["rows"]}
        return {
            "books": len(books),
            "hits": len(res["rows"]),
            "docs": len(got_books),
            "cross_user_hits": len(got_books & user_b) if books is user_a else len(got_books & user_a),
            "server_ms": res["server_ms"],
            "wall_ms": res["wall_ms"],
        }

    unfiltered = select_raw("Chunks", "的")
    unfiltered_books = {did for _, did in unfiltered["rows"]}
    return {
        "user_a_docs": sorted(user_a),
        "user_b_docs": sorted(user_b),
        "unfiltered_hits": len(unfiltered["rows"]),
        "unfiltered_docs": len(unfiltered_books),
        "unfiltered_cross_user": len(unfiltered_books & user_b),
        "user_a": fetch(user_a),
        "user_b": fetch(user_b),
    }


def drop_table(name):
    try:
        run.groonga_call("/d/table_remove", {"name": name})
    except Exception:
        pass


def create_pair(table, terms, content_type="LongText"):
    drop_table(terms)
    drop_table(table)
    steps = [
        ("/d/table_create", {"name": table, "flags": "TABLE_HASH_KEY", "key_type": "ShortText"}),
        ("/d/table_create", {"name": terms, "flags": "TABLE_PAT_KEY", "key_type": "ShortText", "default_tokenizer": 'TokenNgram("1,2")'}),
        ("/d/column_create", {"table": table, "name": "chunk_id", "flags": "COLUMN_SCALAR", "type": "UInt64"}),
        ("/d/column_create", {"table": table, "name": "doc_id", "flags": "COLUMN_SCALAR", "type": "UInt64"}),
        ("/d/column_create", {"table": table, "name": "content", "flags": "COLUMN_SCALAR", "type": content_type}),
        ("/d/column_create", {"table": terms, "name": "idx", "flags": "COLUMN_INDEX|WITH_POSITION", "type": table, "source": "content"}),
    ]
    for path, params in steps:
        run.groonga_check(run.groonga_call(path, params), path)


def load_rows(table, rows):
    batch = []
    for row in rows:
        batch.append(
            {
                "_key": str(row["chunk_id"]),
                "chunk_id": row["chunk_id"],
                "doc_id": row["document_id"],
                "content": row["content_norm"],
            }
        )
        if len(batch) >= 500:
            run.groonga_check(run.groonga_call("/d/load", {"table": table}, batch), "load")
            batch = []
    if batch:
        run.groonga_check(run.groonga_call("/d/load", {"table": table}, batch), "load")


def incremental_and_rebuild(scale):
    rows_s2 = run.load_jsonl(run.DATA / "s2.jsonl")
    doc0 = [r for r in rows_s2 if r["document_id"] == 0][:200]
    create_pair("ChunksInc", "TermsInc")
    load_rows("ChunksInc", doc0)

    before = select_raw("ChunksInc", "索引")
    target = next((r for r in doc0 if "索引" in r["content_norm"]), None)
    if target is None:
        target = doc0[0]
    key = str(target["chunk_id"])
    run.groonga_check(run.groonga_call("/d/delete", {"table": "ChunksInc", "key": key}), "delete")
    after_delete = select_raw("ChunksInc", "索引")
    replacement = {
        "_key": key,
        "chunk_id": target["chunk_id"],
        "doc_id": target["document_id"],
        "content": target["content_norm"] + " zzunique-token-2026",
    }
    run.groonga_check(run.groonga_call("/d/load", {"table": "ChunksInc"}, [replacement]), "upsert")
    after_upsert = select_raw("ChunksInc", "索引")
    unique = select_raw("ChunksInc", "zzunique-token-2026")
    run.groonga_check(run.groonga_call("/d/delete", {"table": "ChunksInc", "key": key}), "delete-after")
    after_final = select_raw("ChunksInc", "索引")
    unique_after = select_raw("ChunksInc", "zzunique-token-2026")

    s1_rows = run.load_jsonl(run.DATA / "s1.jsonl")
    t0 = time.perf_counter()
    create_pair("ChunksRebuild", "TermsRebuild")
    load_rows("ChunksRebuild", s1_rows)
    rebuild_seconds = round(time.perf_counter() - t0, 2)
    rebuild_query = select_raw("ChunksRebuild", "索引")
    s1_queries = json.loads((run.DATA / "queries-s1.json").read_text(encoding="utf-8"))
    s1_qid = next(q["qid"] for q in s1_queries if q["raw"] == "索引")
    s1_truth = run.load_truth("s1")
    rebuild_truth = s1_truth.get(s1_qid, set())
    rebuild_ids = {cid for cid, _ in rebuild_query["rows"]}
    # 删除重建表，主表仍可用，模拟放弃新 generation 的回滚。
    run.groonga_check(run.groonga_call("/d/table_remove", {"name": "TermsRebuild"}), "drop terms")
    run.groonga_check(run.groonga_call("/d/table_remove", {"name": "ChunksRebuild"}), "drop chunks")
    rollback_query = select_raw("Chunks", "索引")

    return {
        "table": "ChunksInc",
        "loaded_chunks": len(doc0),
        "baseline_hits": before["n_hits"],
        "after_delete_hits": after_delete["n_hits"],
        "after_upsert_hits": after_upsert["n_hits"],
        "unique_hits": unique["n_hits"],
        "after_final_delete_hits": after_final["n_hits"],
        "unique_after_delete_hits": unique_after["n_hits"],
        "target_chunk": target["chunk_id"],
        "rebuild_seconds": rebuild_seconds,
        "rebuild_hits": rebuild_query["n_hits"],
        "rebuild_truth": len(rebuild_truth),
        "rebuild_exact": rebuild_ids == rebuild_truth,
        "rollback_main_hits": rollback_query["n_hits"],
    }


def gen_tls():
    TLS_DIR.mkdir(parents=True, exist_ok=True)
    cert = TLS_DIR / "server.crt"
    key = TLS_DIR / "server.key"
    if not cert.exists() or not key.exists():
        run.sh(
            [
                "openssl",
                "req",
                "-x509",
                "-nodes",
                "-newkey",
                "rsa:2048",
                "-keyout",
                str(key),
                "-out",
                str(cert),
                "-days",
                "2",
                "-subj",
                "/CN=localhost",
                "-addext",
                "subjectAltName=DNS:localhost,IP:127.0.0.1",
            ],
            timeout=60,
        )
    passwd = run.sh(["openssl", "passwd", "-apr1", AUTH_PASS], timeout=30).stdout.strip()
    (TLS_DIR / ".htpasswd").write_text(f"{AUTH_USER}:{passwd}\n", encoding="utf-8")
    conf = TLS_DIR / "nginx.conf"
    conf.write_text(
        """worker_processes 1;
events { worker_connections 128; }
http {
  access_log off;
  error_log /var/log/nginx/error.log warn;
  server {
    listen 80;
    server_name _;
    return 301 https://$host$request_uri;
  }
  server {
    listen 443 ssl;
    server_name localhost;
    ssl_certificate /etc/nginx/tls/server.crt;
    ssl_certificate_key /etc/nginx/tls/server.key;
    ssl_protocols TLSv1.2 TLSv1.3;
    auth_basic "yunge";
    auth_basic_user_file /etc/nginx/tls/.htpasswd;
    location / {
      proxy_pass http://yunge-groonga-512:10041;
      proxy_http_version 1.1;
      proxy_set_header Connection "";
    }
  }
}
""",
        encoding="utf-8",
    )
    return conf


def start_nginx(conf):
    run.rm_container(NGINX_NAME)
    run.sh(
        [
            "docker",
            "run",
            "-d",
            "--name",
            NGINX_NAME,
            "--network",
            NETWORK,
            "--cpus=1",
            "--memory=64m",
            "--memory-swap=64m",
            "-p",
            f"{HTTPS_PORT}:443",
            "-v",
            f"{TLS_DIR}:/etc/nginx/tls:ro",
            "-v",
            f"{conf}:/etc/nginx/nginx.conf:ro",
            "nginx:alpine",
        ]
    )


def http_select(q):
    params = {
        "table": "Chunks",
        "filter": f'content @ "{run.groonga_escape(q)}"',
        "output_columns": "chunk_id",
        "limit": "-1",
        "cache": "no",
    }
    url = f"http://127.0.0.1:{HTTP_PORT}/d/select?" + urllib.parse.urlencode(params)
    t0 = time.perf_counter()
    with urllib.request.urlopen(url, timeout=60) as resp:
        body = json.loads(resp.read().decode())
    wall = (time.perf_counter() - t0) * 1000
    table = body[1][0]
    return {
        "n_hits": int(table[0][0]),
        "server_ms": round(body[0][2] * 1000, 3),
        "wall_ms": round(wall, 3),
    }


def https_select(q, auth=True):
    params = {
        "table": "Chunks",
        "filter": f'content @ "{run.groonga_escape(q)}"',
        "output_columns": "chunk_id",
        "limit": "-1",
        "cache": "no",
    }
    url = f"https://127.0.0.1:{HTTPS_PORT}/d/select?" + urllib.parse.urlencode(params)
    headers = {}
    if auth:
        token = base64.b64encode(f"{AUTH_USER}:{AUTH_PASS}".encode()).decode()
        headers["Authorization"] = "Basic " + token
    ctx = ssl._create_unverified_context()
    t0 = time.perf_counter()
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, context=ctx, timeout=60) as resp:
        body = json.loads(resp.read().decode())
    wall = (time.perf_counter() - t0) * 1000
    table = body[1][0]
    return {
        "n_hits": int(table[0][0]),
        "server_ms": round(body[0][2] * 1000, 3),
        "wall_ms": round(wall, 3),
    }


def wait_nginx():
    deadline = time.time() + 60
    while time.time() < deadline:
        try:
            res = https_select("索引")
            if res["n_hits"] >= 0:
                return
        except Exception:
            time.sleep(1)
    raise RuntimeError("nginx did not become ready")


def tls_test(scale):
    conf = gen_tls()
    start_nginx(conf)
    wait_nginx()
    unauth_status = None
    try:
        https_select("索引", auth=False)
    except urllib.error.HTTPError as e:
        unauth_status = e.code
    except Exception as e:
        unauth_status = repr(e)

    queries = json.loads((run.DATA / f"queries-{scale}.json").read_text(encoding="utf-8"))
    direct, proxied = [], []
    proxy_server = []
    for q in queries:
        d = http_select(q["norm"])
        direct.append(d["wall_ms"])
        p = https_select(q["norm"])
        proxied.append(p["wall_ms"])
        proxy_server.append(p["server_ms"])
    return {
        "unauth_status": unauth_status,
        "auth_ok": True,
        "direct_http_p50_ms": run.median(direct),
        "https_auth_p50_ms": run.median(proxied),
        "https_server_p50_ms": run.median(proxy_server),
        "overhead_p50_ms": round((run.median(proxied) or 0) - (run.median(direct) or 0), 2),
        "nginx_mem": mem_stats(NGINX_NAME),
        "groonga_mem": mem_stats(GROONGA_NAME),
    }


def write_report(scale, version, load_seconds, mem_after_load, records, bench_rows, trunc, scope, acl, inc, tls):
    OUT.mkdir(parents=True, exist_ok=True)
    with (OUT / f"{scale}-groonga.jsonl").open("w", encoding="utf-8", newline="\n") as f:
        for r in records:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    summary = run.summarize(records)
    scoped = [r for r in records if "scope" in r]
    scope_truth = sum(r["scope"]["truth"] for r in scoped)
    scope_got = sum(r["scope"]["got"] for r in scoped)
    scope_tp = scope_got - sum(r["scope"]["false_pos"] for r in scoped)
    size = run.docker(
        "exec", GROONGA_NAME, "du", "-sb", "/var/lib/groonga/db", check=False
    ).stdout.split()
    size_mb = f"{int(size[0]) / 1024 / 1024:.1f} MB" if size and size[0].isdigit() else "—"
    mem_text = (
        f"{mem_after_load.get('docker_stats')} (cgroup peak {gb(mem_after_load.get('peak'))}, "
        f"oom_kill={mem_after_load.get('oom_kill', '?')})"
    )
    metrics = {
        "mode": "groonga",
        "scale": scale,
        "image": IMAGE,
        "version": version,
        "docs": len({r["document_id"] for r in run.load_jsonl(run.DATA / f"{scale}.jsonl")}),
        "chunks": len(run.load_jsonl(run.DATA / f"{scale}.jsonl")),
        "load_seconds": load_seconds,
        "index_seconds": load_seconds,
        "index_size": size_mb,
        "table_size": "n/a",
        "db_size": "n/a",
        "data_dir_size": size_mb,
        "container_mem": mem_text,
        "limit": True,
    }
    run.write_json(OUT / f"{scale}-groonga-load.json", metrics)

    lines = [
        "# Groonga 镜像专项验证（1 vCPU / 512 MB）",
        "",
        f"- 镜像：`{IMAGE}`，Groonga **{version}**",
        f"- 语料：`{scale}`（docs/chunks 见下），同一套 18 条查询与子串真值",
        "- 查询：`content @ \"...\"`，`TokenNgram(\"1,2\")`，`cache=no`；延迟为服务端 `elapsed_time`，另记客户端 wall",
        "- 容器：`--cpus=1 --memory=512m --memory-swap=512m`；TLS/认证另加 `nginx:alpine`（64m）",
        "",
        "## 1. 加载与查询",
        "",
        "| 指标 | 值 |",
        "| :-- | --: |",
        f"| chunks | {metrics['chunks']} |",
        f"| 加载 + 建索引 | {load_seconds} s |",
        f"| 精确查询 | {summary['exact_queries']}/{summary['queries']} |",
        f"| 召回 | {summary['recall']} |",
        f"| 精确率 | {summary['precision']} |",
        f"| 全库 p50 | {summary['median_ms']} ms |",
        f"| 单本 p50 | {run.median([r['scope'].get('median_ms') for r in scoped])} ms |",
        f"| 单本召回 | {run.pct(scope_tp, scope_truth)} |",
        f"| 加载后内存 | {mem_text} |",
        f"| 目录体积（测试后） | {metrics['index_size']} |",
        "",
        "## 2. 10 并发（cache=no）",
        "",
        "| 并发 | 请求 | 客户端 p50/p95 | 服务端 p50/p95 | QPS |",
        "| --: | --: | --: | --: | --: |",
    ]
    for b in bench_rows:
        lines.append(
            f"| {b['concurrency']} | {b['requests']} | {b['client_p50_ms']}/{b['client_p95_ms']} ms | "
            f"{b['server_p50_ms']}/{b['server_p95_ms']} ms | {b['qps']} |"
        )
    lines += [
        "",
        "## 3. 10k 截断与集合范围",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| `的` 真值 | {trunc['truth']} |",
        f"| 全量 n_hits / 返回 | {trunc['full_n_hits']} / {trunc['full_returned']} |",
        f"| limit=10000 n_hits / 返回 | {trunc['limit_n_hits']} / {trunc['limit_returned']} |",
        f"| truncated | {trunc['truncated']} |",
        f"| 截断结果中的误召回 | {trunc['false_pos_in_returned']} |",
        f"| 全量服务端 ms | {trunc['full_server_ms']} |",
        f"| 截断服务端 ms | {trunc['limit_server_ms']} |",
        f"| 10 本书集合 | 真值 {scope['truth']} / 命中 {scope['got']} / 精确 {scope['exact']} / 服务端 {scope['server_ms']} ms |",
        "",
        "## 4. 增量 / 重建 / 回滚",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 增量表加载 | {inc['loaded_chunks']} chunk |",
        f"| `索引` 基线 | {inc['baseline_hits']} |",
        f"| 删除 1 个 chunk 后 | {inc['after_delete_hits']} |",
        f"| 重新写入后 | {inc['after_upsert_hits']} |",
        f"| 唯一词命中 | {inc['unique_hits']} |",
        f"| 再次删除后 `索引` / 唯一词 | {inc['after_final_delete_hits']} / {inc['unique_after_delete_hits']} |",
        f"| s1 重建耗时 | {inc['rebuild_seconds']} s |",
        f"| 重建查询精确 | {inc['rebuild_exact']}（{inc['rebuild_hits']} vs {inc['rebuild_truth']}） |",
        f"| 回滚后主表命中 | {inc['rollback_main_hits']} |",
        "",
        "## 5. TLS + 认证",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 无认证访问 | HTTP {tls['unauth_status']} |",
        f"| 带认证访问 | {tls['auth_ok']} |",
        f"| 直连 HTTP p50 | {tls['direct_http_p50_ms']} ms |",
        f"| HTTPS+auth p50 | {tls['https_auth_p50_ms']} ms |",
        f"| 代理额外 p50 | {tls['overhead_p50_ms']} ms |",
        f"| Nginx 内存 | {tls['nginx_mem'].get('docker_stats')}（peak {gb(tls['nginx_mem'].get('peak'))}） |",
        f"| Groonga 内存 | {tls['groonga_mem'].get('docker_stats')}（peak {gb(tls['groonga_mem'].get('peak'))}） |",
        "",
        "## 6. ACL / 越权",
        "",
        "| 项 | 值 |",
        "| :-- | --: |",
        f"| 用户 A 文档数 | {len(acl['user_a_docs'])} |",
        f"| 用户 B 文档数 | {len(acl['user_b_docs'])} |",
        f"| 无过滤命中 | {acl['unfiltered_hits']}（文档 {acl['unfiltered_docs']}，跨 B {acl['unfiltered_cross_user']}） |",
        f"| 过滤 A 命中 | {acl['user_a']['hits']}（文档 {acl['user_a']['docs']}，跨 B {acl['user_a']['cross_user_hits']}） |",
        f"| 过滤 B 命中 | {acl['user_b']['hits']}（文档 {acl['user_b']['docs']}，跨 A {acl['user_b']['cross_user_hits']}） |",
        f"| 过滤 A 服务端 | {acl['user_a']['server_ms']} ms |",
        "",
        "## 7. 结论",
        "",
        "- Groonga 在 512 MB 下能完成 100k chunk 的加载与精确查询，但并发/内存需要以上表为准。",
        "- 10k 截断必须在应用层设置；Groonga 的 `n_hits` 仍给出真实命中数，可用于 `truncated`。",
        "- 增量 delete/upsert 与重建/回滚可在 Groonga 侧完成，但需要应用层 outbox、版本校验和切换。",
        "- TLS/认证需要额外 Nginx（约 64 MB 级）；单节点 512 MB 预算要同时计入 Groonga + 代理。",
        "- Groonga 本身没有用户 ACL；无过滤会跨用户返回，必须由 PG 复核或应用层强制 `doc_key` 过滤。",
        "- 目录体积是测试结束后的值，包含 `ChunksInc`/`Rebuild` 测试表；纯 `Chunks` 主表在未限制资源下约 696 MB。",
        "",
        "> 说明：TLS/ACL 是应用层模拟；Groonga 不持有 ACL 权威。s2 为合成数据。",
    ]
    (OUT / "VALIDATION.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {OUT / 'VALIDATION.md'}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scale", default="s2", choices=["s1", "s2"])
    args = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    ensure_network()
    run.rm_container(NGINX_NAME)
    version = start_groonga()
    run.groonga_setup()
    t0 = time.perf_counter()
    load_seconds = run.groonga_load(args.scale)
    mem_after_load = mem_stats(GROONGA_NAME)
    print(json.dumps({"load_seconds": load_seconds, "mem": mem_after_load}, ensure_ascii=False))

    records = query_suite(args.scale, GROONGA_NAME)
    queries = [q["norm"] for q in json.loads((run.DATA / f"queries-{args.scale}.json").read_text(encoding="utf-8"))]
    bench_rows = [bench(queries[:7], c, 60) for c in (1, 5, 10)]
    for b in bench_rows:
        print(json.dumps(b, ensure_ascii=False))
    trunc, scope = truncation_and_scope(args.scale)
    acl = acl_test(args.scale)
    inc = incremental_and_rebuild(args.scale)
    tls = tls_test(args.scale)
    write_report(args.scale, version, load_seconds, mem_after_load, records, bench_rows, trunc, scope, acl, inc, tls)


if __name__ == "__main__":
    main()
