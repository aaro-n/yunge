#!/bin/sh
# Measures idle RSS of the S1-C HTTP shell. Not a production benchmark.
set -eu

BIN=${1:-target/release/tantivy-search}
PORT=${2:-18081}
DATA_DIR=${3:-/tmp/tantivy-search-s1c}
LOG=${4:-/tmp/tantivy-search-s1c.log}

"$BIN" serve --bind "127.0.0.1:$PORT" --data-dir "$DATA_DIR" >"$LOG" 2>&1 &
SERVER_PID=$!
sleep 1
ps -o pid=,rss=,vsz=,comm= -p "$SERVER_PID"
kill -TERM "$SERVER_PID"
wait "$SERVER_PID" 2>/dev/null || true
