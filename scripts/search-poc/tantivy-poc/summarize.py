#!/usr/bin/env python3
"""汇总 tantivy-poc 的 JSON 输出日志（每行一个 JSON）。

用法：python3 summarize.py data/logs/batch50.log [更多日志...]
"""
import json
import sys


def main():
    for path in sys.argv[1:]:
        print(f"== {path}")
        for line in open(path, encoding="utf-8"):
            if not line.startswith("{"):
                continue
            d = json.loads(line)
            if d.get("cmd") == "query" and "queries" in d:
                print("  MEM", json.dumps(d["mem"]))
            elif d.get("cmd") == "query":
                print(f"  {d['qidx']:>2} {d['kind']:<11} {d['query']:<8} batch={d['batch']:<4} hits={d['hits']:<6} "
                      f"wall={d['wall_ms']:<9} batch_ms p50/max={d['batch_ms_p50']}/{d['batch_ms_max']} "
                      f"open_us p50={d['open_us_p50']} search_us p50={d['search_us_p50']} close_us p50={d['close_us_p50']}")
            elif d.get("cmd") == "single":
                if "mem" in d:
                    print("  MEM", json.dumps(d["mem"]))
                else:
                    print(f"  book={d['book']} {d['query']:<8} hits={d['hits']} first={d['first_total_ms']}ms "
                          f"open={d['open_ms_p50']}ms search={d['search_ms_p50']}ms close={d['close_ms_p50']}ms "
                          f"total p50/p95={d['total_ms_p50']}/{d['total_ms_p95']}ms")
            elif d.get("cmd") == "bench":
                print(f"  bench concurrency={d['concurrency']} batch={d['batch']} requests={d['requests']} "
                      f"queries={d['queries']} req_ms p50/p95/max={d['request_ms_p50']}/{d['request_ms_p95']}/{d['request_ms_max']} "
                      f"batch_max_p95={d['batch_ms_max_p95']} wall={d['wall_ms']} qps={d['qps']}")
                print("  MEM", json.dumps(d["mem"]))
            else:
                print("  ", json.dumps(d, ensure_ascii=False))


if __name__ == "__main__":
    main()
