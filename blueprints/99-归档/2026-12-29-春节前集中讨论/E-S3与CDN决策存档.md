# 存档 E — S3 对象存储、上传导入与 CDN 分发决策存档（2026-12-26 → 12-27，v3–v5 收敛版）

> **性质**：历史存档。执行版结论已摘入 `55-全局架构收敛决议.md`（2026-12-29 修订）；专题蓝图 `20-数据库与存储/16-S3存储方案.md` 与本文冲突时，以 55 新条款 + 本文为准。
> **来源**：S3 架构讨论 v3（12-26）、v4（Q18–Q25）、v5 评审（12-27）。整理版，非逐字稿。

---

## 1. 需求与硬约束（定稿）

- 单人维护 + AI 协作：最少组件、低运维面、可移植、不绑定单一云厂商。
- 后端 1 vCPU / 512 MB：**禁代理传输上传/下载文件流**（导入期流式读索引入 PG 属一次性数据的例外；原文件不落内存和磁盘）。
- 预算尽量 $0：免费 CDN 必须**超额硬停、不自动转按量**。
- 无绝对机密文件：但仍要 `user_id` 权限隔离、私有桶防直连、防未授权遍历/覆盖/盗刷。
- 典型生命周期：上传后 7 天内各端下载 1 次原文件和索引包，之后只剩进度/批注/书签同步（纯 PG，不碰 S3）。
- 兼容 Web（PDF.js 按页 Range 懒加载）与 OPDS 1.2（KOReader/Librera 等现成阅读器）。

## 2. S3 最大 API 交集（`storage` 代码唯一允许依赖）

- **6 项核心操作**：`PutObject`、`GetObject`、`HeadObject`、`DeleteObject`、`ListObjectsV2`（Continuation Token 分页）、**同桶 `CopyObject`**（`inbox/` 归档专用；`x-amz-copy-source` 限安全 ASCII key；`MetadataDirective: REPLACE` 显式写回 `Content-Type`/`Content-Encoding`/`Cache-Control`）。
- **强制锁定**：SigV4（`s3v4`，防静默降级 SigV2）；`path-style` 与 `virtual-hosted-style` 可配置切换；单范围 `Range GET`（**禁把 `Range` 签进 `X-Amz-SignedHeaders`**；Wasabi 越界返 200 需按 `Content-Range` 判断）；预签名仅 `GET`/`PUT`（程序化最大交集 7 天 = 604,800 秒）；校验和开关 `when_required`；纯私有桶 + CORS（放行 `Range`，暴露 `Content-Range/Accept-Ranges/Content-Length/ETag`）。
- **禁止依赖**：条件写入（B2 对 `If-None-Match` 返 501，用 `{sha256}` 内容寻址 + PG 状态守门替代）、S3 事件通知（各家不统一，用主动 commit + 低频轮询）、Versioning/Object Lock/ACL/Bucket Policy/Lifecycle、多范围 Range、Multipart（仅大文件上传工具 rclone 侧）、跨桶 CopyObject、原生 Checksum/`ETag` 作权威哈希（权威哈希永远是 PG 里的自算 SHA-256）。

## 3. 存储布局（定稿）

```text
yunge/
├── raw/documents/{sha256}/original.{pdf|epub}       # 唯一不可变明文权威源（离桶/异地备份它）
├── derived/index-package/{sha256}/{schema_version}-{manifest哈希前缀}/
│   ├── documents.jsonl / chunks.jsonl / terms.jsonl / vocab.txt   # 先传；可各自 gzip（Content-Encoding: gzip）
│   └── manifest.json                                  # 最后传 = 提交锚点；校验解压后明文逻辑字节 sha256
├── inbox/{ascii_drop_id}/                             # 私有投递箱（边缘禁放行、孤儿清理豁免）
└── backups/pg/{YYYY-MM-DD}.sql.zst.age                # 加密压缩 PG 快照（边缘禁放行）
```

- **源站**：首发 Cloudflare R2（免费 10 GB/月 + 100 万 A 类 + 1000 万 B 类 + 零出口）；备选 Backblaze B2（10 GB 永久免费，仅配 Cloudflare 免出口；混入 ESA/EdgeOne 必须用 R2）。
- **提交与去重**：4 个数据文件先传、`manifest.json` 最后传；多用户去重删除前确认 PG 引用计数为 0。

## 4. 双模交付（DELIVERY_MODE = `direct_s3` | `edge_cdn`）

- **模式 1（`direct_s3`，MVP 首发即可跑通）**：Rust 鉴权后本地生成 15–60 分钟预签名 URL，返 `302 Found` + `Cache-Control: private, no-store`；单文件下载加 `response-content-disposition` 设置文件名。
- **模式 2（`edge_cdn`，有加速需求再挂载）**：Cloudflare Workers Free（主力）/ 阿里云 ESA 免费版（国内备用）/ 腾讯云 EdgeOne Makers（第三候选）。
  - **两段签名**：外层 Rust 用固定 `TOKEN_KEYS_JSON` 本地算 `HMAC-SHA256`（签名原文不含域名：`GET\n{allowed_prefix}\n{exp}\n{kid}`，Query 传 `exp/kid/sig`）；内层边缘用 `aws4fetch`（2.5 KB，MIT）做 SigV4 回源。零 KV/D1/Redis。
  - 仅放行 `raw/`、`derived/`（`inbox/`、`backups/` 返 403）；验签前规范化路径拦 `..`/`\`/`%2e%2e`/`%2f`；`OPTIONS` 预检置于验签之前返 204，`403` 也带 CORS 头。
  - **缓存**：~20 行薄 Cache Adapter（`edgeCacheGet/Put`）；写 `Cache-Control: public, max-age=604800, immutable`，返回客户端前改写为 `private`；禁用 Workers Caching 自动前置缓存（只在网关入口禁用缓存逻辑）；跨平台只用 `crypto.subtle.verify`，CPU ≤10 ms、子请求 ≤3，禁手动读写 `Host/Connection/Upgrade/TE`。
  - **多 CDN**：主备切换或按区域/文件类型分流，额度吃紧按 `{sha256} % N` 固定哈希分片；禁用随机轮询。
- **API 返回统一形态**（v5 修正，两模式无感切换）：`{ "expires_at": "...", "files": [ { "name": "chunks.jsonl", "url": "https://…" } ] }`——由服务端决定走哪种模式，客户端只认最终 URL。
- **Web PDF.js 配置（v5 修正版）**：
  ```js
  { rangeChunkSize: 1024 * 1024, disableAutoFetch: true, disableStream: true }
  ```
  （`disableStream: false` 会使 `disableAutoFetch` 失效；默认 64 KB 块太碎，1 MB 块可把请求数砍 ~85%。令牌放 Query 不走 Cookie；`Referrer-Policy: no-referrer`；阅读 TTL 60 分钟，遇 403/临期静默重签。）

## 5. 上传导入（v5 定稿的双路径合一）

**总原则：客户端凭证只允许写 `inbox/`，正式路径由服务端复制并校验。**（v5 第 4.1 节补的洞：不让客户端直写 `raw/`，否则预签名 URL 未过期时 `ready` 后仍可覆盖正式对象。）

- **单一投递入口（v5 4.1 补洞）**：客户端凭证只写 `inbox/`，正式路径由服务端 `CopyObject` 复制并校验 SHA-256 后才 `ready`（防预签名未过期时 `ready` 后仍可覆盖正式对象）。程序化投递：`init`（查 PG 去重，已 `ready` 拒签）→ 传 `inbox/{drop_id}/` 6 个明文文件（`manifest.json` 最后）→ `commit` 仅表示“现在扫一下”（漏调由定时扫描兜底）；`rclone`/GUI 直接丢 `inbox/{ascii_drop_id}/`。
- **归档（幂等）**：手动/钩子 `POST /api/v1/inbox/scan` 或每 15–30 分钟 `ListObjectsV2` 轮询 → 同一 `sha256` 用 PG 锁串行、已 `ready` 跳过复制 → 同桶 `CopyObject` 复制到正式路径（最后复制 `manifest.json`）→ `HeadObject` 核对 → 短事务切 `ready` → **最后**删 `inbox/`。
- **5 步服务端流水线**：① 接通知/扫描 → ② 读 `manifest.json` 校各文件解压后逻辑字节 SHA-256；原文件 `CopyObject` 后固定小缓冲区流式过一遍哈希（不落盘，D-38 内容寻址校验）→ ③ 固定小缓冲区流式拉 4 个索引文件（gzip 解压限最大输出、限单行最大字节防 OOM；边算 SHA-256 边分批入 PG；不跨慢流持长事务；失败回滚本 job 行）→ ④ 极短事务切 `ready` → ⑤ 后台异步错峰驱动第三方搜索（故障不阻塞阅读；当前推迟）。
- 大文件用 rclone（>200 MiB 自动 Multipart）；孤儿清理 `ListObjectsV2` 豁免 `inbox/`、宽限期 ≥24h、跳过活跃 `pending`。

## 6. PG ↔ S3 三层对账与备份

1. 写入闭环：`HeadObject` 精确大小 + 索引流式哈希。
2. 日常巡检：`HeadObject` + `GET manifest.json` + 孤儿扫描 + 可选 PDF 尾部 `Range bytes=-1024` 查 `%%EOF`。
3. 低频全量：流式 SHA-256。
4. **备份必须离桶/离厂**（NAS 只读凭证 `rclone copy`，不用 `sync`）；只备份 `raw/` + 加密 `pg_dump`；做一次真实恢复演练才算数。

## 7. OPDS 1.2（纯 PG + 模式 1 的 302）

`GET /opds/v1.2/catalog` 返回书目目录；`GET /opds/v1.2/download/{book_id}` 校验身份后 `302` 跳 15 分钟预签名 URL（零服务器带宽）。上线前实测阅读器跟随 302 时是否把 `Authorization` 头带到存储端。

## 8. 被否定/暂缓的方案（防回退）

- 全库双存（明文 + 加密）、Workers 在线拼接分片、全库 chunked_e2ee 块加密（**仅留给未来 >512 MB 巨型 PDF 且必走 CF 缓存的单书特例**）、PDF.js 人工"前 10 页 + 后 50 页"预取（打开即关白拉 ~12 MB）、桶内冷备份、Redis 缓存预签名、预签名直套 CDN、S3 事件通知、多 CDN 随机轮询。
- 单文件只读 `index.sqlite`：可选演进方向，当前保持 5 个明文文件。

## 9. 上线前必测清单（摘要）

- 伪造/过期/无签名 token 与 `inbox/`/`backups/` 全返 403（带 CORS 头）；客户端响应头为 `private` 非 `public`；同区新签名二次请求命中边缘缓存不回源；PDF.js 翻页 206、临期静默续签；`CopyObject` 归档保留 `Content-Type`/`Content-Encoding`；已 `ready` 重复 `init` 拒签；坏包标 `failed` 不死循环；超长 JSONL/错哈希不 OOM、回滚不切 ready；日志无 `exp/sig/X-Amz-Signature`；桶直连测试、rclone 续传测试、NAS 恢复演练。

---

## 10. 存储与 CDN 排除平台明细（含理由，防重新调研）

| 平台 | 结论 | 原因 |
| :-- | :-- | :-- |
| AWS S3 | 排除（$0 长期基线） | 免费层仅新号首年（5 GB / 20k GET / 2k PUT），到期出口 $0.09/GB |
| Wasabi | 排除 | $7.99/TB/月免费出口是 fair-use 政策（不能超存储量）；越界 Range 返 200 全量 |
| MinIO 社区版 | 排除 | 2026-04 归档，无安全修复 |
| Ceph / SeaweedFS / RustFS | 排除 | Ceph 过重；SeaweedFS 多进程；RustFS 偏年轻 |
| Garage / Tigris | 暂缓/排除 | Garage 挤占 512 MB 或需另买 VPS（有闲置 VPS 时才考虑）；Tigris 无 10 GB 免费优势 |
| AWS CloudFront | 排除 | OAC 仅限 AWS S3；`cf.fetch()`（2026-11）限 1 次/s、10 KB；Lambda@Edge 签外部 S3 仍按量计费；不支持 `CDN-Cache-Control` |
| Bunny CDN | 排除 | 无免费档（最低 $1/月，亚洲 $0.03/GB） |
| Google Cloud CDN | 排除 | 无永久免费层（大陆方向 $0.20/GiB + 回源填充费） |
| Fastly Free | 排除 | 超额扣费（亚太 $0.19/GB，韩/印/非 $0.28/GB）；Wasm 非 JS 标准；新号限 20 MB |
| Gcore | 排除 | 2026-09 取消旧免费档，改为首 1 TB 后按量 |
| Deno Deploy / Vercel / Netlify / Supabase Edge | 排除 | 纯函数平台缺大文件持久化 Cache API，带宽易超限扣费 |
| 国内传统云 CDN | 排除 | 多为限量试用 + 超额扣费，缺免费通用 `aws4fetch` 边缘函数 |
| 多 CDN 随机轮询 | 禁用 | 缓存命中率被打散成 1/N；用主备切换/区域分流/`{sha256} % N` 固定哈希 |

**入池三平台**：Cloudflare Workers Free（主力：10 万 req/天、10 ms CPU/次、超额 `1027` 硬停）／阿里云 ESA 免费版（国内备用：10 万 req/天、超额 5xx 硬停、内地节点需 ICP 备案）／腾讯云 EdgeOne Makers（第三候选：超额受限不转按量）。

---

## 11. 参考项目与规范清单

| 参考 | 用途 | 注意 |
| :-- | :-- | :-- |
| `mhart/aws4fetch`（MIT，2.5 KB） | 边缘 SigV4 回源组件 | 核心依赖 |
| `twilligon/git-lfs-s3-proxy`（135 stars） | CF Workers 多 S3 切换模板 | 参考 |
| `nusu-github/cf-workers-s3-proxy`（1 star） | exp+sig 常量时间校验、Range 结构参考 | 勿直投生产 |
| `nginx/nginx-s3-gateway`（771 stars，Apache-2.0） | 自建 S3 缓存网关 | 留意 Issue #188 / `PROXY_CACHE_SLICE_SIZE` |
| `Cloudreve` v4 / `GoToSocial` | `302` 跳预签名 URL 模式（`storage-s3-proxy: false`） | GoToSocial 默认预签名秒数待查源码 |
| `rclone` | `inbox/` 离线投递、代理、断点续传 | 路径 B 工具 |
| `imgproxy` 签名规范、CF `Sign requests`、RFC 9213 | 短签/缓存头设计参考 | — |
