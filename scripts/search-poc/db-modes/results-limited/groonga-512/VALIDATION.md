# Groonga 镜像专项验证（1 vCPU / 512 MB）

- 镜像：`groonga/groonga:latest`，Groonga **16.1.5**
- 语料：`s2`（docs/chunks 见下），同一套 18 条查询与子串真值
- 查询：`content @ "..."`，`TokenNgram("1,2")`，`cache=no`；延迟为服务端 `elapsed_time`，另记客户端 wall
- 容器：`--cpus=1 --memory=512m --memory-swap=512m`；TLS/认证另加 `nginx:alpine`（64m）

## 1. 加载与查询

| 指标 | 值 |
| :-- | --: |
| chunks | 100000 |
| 加载 + 建索引 | 121.87 s |
| 精确查询 | 18/18 |
| 召回 | 1.0 |
| 精确率 | 1.0 |
| 全库 p50 | 22.69 ms |
| 单本 p50 | 4.51 ms |
| 单本召回 | 1.0 |
| 加载后内存 | 283.2MiB / 512MiB (cgroup peak 512.2 MB, oom_kill=0) |
| 目录体积（测试后） | 753.5 MB |

## 2. 10 并发（cache=no）

| 并发 | 请求 | 客户端 p50/p95 | 服务端 p50/p95 | QPS |
| --: | --: | --: | --: | --: |
| 1 | 60 | 42.0/109.1 ms | 26.0/82.6 ms | 13.8 |
| 5 | 60 | 296.9/652.4 ms | 225.0/542.7 ms | 14.5 |
| 10 | 60 | 742.3/1659.3 ms | 511.7/1497.8 ms | 11.0 |

## 3. 10k 截断与集合范围

| 项 | 值 |
| :-- | --: |
| `的` 真值 | 86798 |
| 全量 n_hits / 返回 | 86798 / 86798 |
| limit=10000 n_hits / 返回 | 86798 / 10000 |
| truncated | True |
| 截断结果中的误召回 | 0 |
| 全量服务端 ms | 80.653 |
| 截断服务端 ms | 43.589 |
| 10 本书集合 | 真值 1712 / 命中 1712 / 精确 True / 服务端 39.174 ms |

## 4. 增量 / 重建 / 回滚

| 项 | 值 |
| :-- | --: |
| 增量表加载 | 200 chunk |
| `索引` 基线 | 76 |
| 删除 1 个 chunk 后 | 75 |
| 重新写入后 | 76 |
| 唯一词命中 | 1 |
| 再次删除后 `索引` / 唯一词 | 75 / 0 |
| s1 重建耗时 | 1.35 s |
| 重建查询精确 | True（400 vs 400） |
| 回滚后主表命中 | 42618 |

## 5. TLS + 认证

> 官方 `groonga/groonga` 镜像不含 `groonga-httpd`/Nginx，`groonga --protocol http` 本身没有 TLS；下表使用 `nginx:alpine` 做 TLS 终端与 Basic Auth。

| 项 | 值 |
| :-- | --: |
| 无认证访问 | HTTP 401 |
| 带认证访问 | True |
| 直连 HTTP p50 | 24.98 ms |
| HTTPS+auth p50 | 30.03 ms |
| 代理额外 p50 | 5.05 ms |
| Nginx 内存 | 7.789MiB / 64MiB（peak 9.6 MB） |
| Groonga 内存 | 363.5MiB / 512MiB（peak 512.2 MB） |

## 6. ACL / 越权

| 项 | 值 |
| :-- | --: |
| 用户 A 文档数 | 250 |
| 用户 B 文档数 | 250 |
| 无过滤命中 | 86798（文档 500，跨 B 250） |
| 过滤 A 命中 | 43251（文档 250，跨 B 0） |
| 过滤 B 命中 | 43547（文档 250，跨 A 0） |
| 过滤 A 服务端 | 76.138 ms |

## 7. 结论

- Groonga 在 512 MB 下能完成 100k chunk 的加载与精确查询，但并发/内存需要以上表为准。
- 10k 截断必须在应用层设置；Groonga 的 `n_hits` 仍给出真实命中数，可用于 `truncated`。
- 增量 delete/upsert 与重建/回滚可在 Groonga 侧完成，但需要应用层 outbox、版本校验和切换。
- TLS/认证需要额外 Nginx（约 64 MB 级）；单节点 512 MB 预算要同时计入 Groonga + 代理。
- Groonga 本身没有用户 ACL；无过滤会跨用户返回，必须由 PG 复核或应用层强制 `doc_key` 过滤。
- 目录体积是测试结束后的值，包含 `ChunksInc`/`Rebuild` 测试表；纯 `Chunks` 主表在未限制资源下约 696 MB。

> 说明：TLS/ACL 是应用层模拟；Groonga 不持有 ACL 权威。s2 为合成数据。
