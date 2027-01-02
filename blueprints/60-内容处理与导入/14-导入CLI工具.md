# 导入 CLI 工具 — Rust 命令行工具 `yunge`（短别名 `yg`）

> **更新日期**：2026-12-29（`55` D-47/D-50 二批收敛；同日 D-53 定物理落位；命名最终口径：服务端 `yunge-server`，CLI `yunge` / `yg`）
>
> **定位**：客户端 Rust CLI **`yunge`**（短别名 **`yg`**，`yunge -v` / `yg -v` 同一程序；服务端二进制为 **`yunge-server`**）。`yunge-cli`、`yunge-pack`、`book-import`、`.bookpkg` 均为历史名/历史格式，不得再用作现行 CLI 名称或包名。
> **物理落位（D-53）**：**单 Cargo 包多 binary**：服务端 `src/main.rs`（二进制 `yunge-server`），CLI `src/bin/yunge.rs`（二进制 `yunge`，短别名 `yg`）；**不拆 Workspace，不新增独立 crate**。CLI 通过 HTTP API 与服务端交互，尽量不共享服务端内部模块；若未来依赖显著膨胀或需要独立发布，按 ADR 再评估拆 crate。P0 客户端配置（`~/.config/yunge/config.toml`）独立于服务端环境变量契约（`48` / `55` D-52）。
> **客户端环境变量别名**：CLI 的 `YUNGE_*` 变量（如 `YUNGE_TOKEN`、`YUNGE_SERVER_URL`）同样兼容短别名 `YG_*`（`YG_TOKEN`、`YG_SERVER_URL`）；同一后缀同时设置且值不同 → 报错退出。
> **P0 / P1 边界（`55` D-47/D-50）**：
> - **P0（春节）**：`yunge login`、`config`、`upload <file.pdf>`、`doctor`。**只上传原始 PDF** 到服务端 `inbox/`（服务端 `CopyObject` + SHA-256 后转 `raw/documents/{sha256}/original.pdf`，见 `16` S-4）。不提取、不打包、不在服务端解析。
> - **P1（以后）**：`yunge pack` 将 PDF/EPUB 提取并生成版本化 BagIt + Readium 内容包，供 PG、独立搜索引擎和本地 SQLite 分别导入；内容包格式/文件名以 `72` 为唯一来源。
> **当前内容权威（`55` D-33/D-50 / `72` v0.4）**：私有 S3 中的不可变内容包是 P1 规范提取内容源；PG 只管理 metadata/ACL/active version 并物化可重建的 `document_chunks` 投影。外部搜索（首选候选 SeekStorm，按 `55` D-63 暂缓启用；Tantivy/Groonga 历史/备选）通过 package-reference/认证导入 API 读取同一包，不从 PG 拉正文。包版本、publication、S3 生命周期以 `72` 为准。
> **历史声明**：本文早期 `.bookpkg` / tar.gz / resident daemon、服务端直接处理、`yunge-pack` 的设计均非当前实现；只可参考其流式解压和安全校验实现，不得据此实现格式或数据流。
> **CLI 设计参考**（通用做法：单一短二进制名 + 子命令，stdout 数据/stderr 日志，`--json`）：
> - [clig.dev](https://clig.dev/) — 命令行界面设计通用准则
> - [filebrowser/filebrowser](https://github.com/filebrowser/filebrowser) `cmd/root.go` — Cobra 子命令 + Viper 配置的 Go 参考，可映射为 Rust `clap` + `config`
> - [sharkdp/fd](https://github.com/sharkdp/fd) / [BurntSushi/ripgrep](https://github.com/BurntSushi/ripgrep) — Rust CLI 设计风格标杆
> 详见 `33-CLI命令设计.md`（P0 命令以本文与 `33` 顶部为准）和 `53-技术吸收与溯源指南.md` #51

---

## 零、P0 命令与职责（现行）

```text
yunge
├── login          登录并保存访问令牌（JWT）
├── config         配置服务端地址/配置路径（show/path）
├── upload         上传原始 PDF 到服务端 inbox/（单个/多个文件）
└── doctor         检查服务端连通性、令牌、配置
```

- `upload` 只做原始文件投递（申请上传意图 → 单次预签名 PUT 或 Multipart 分片上传 `inbox/{drop_id}/original.pdf` → 调 complete/服务端归档），不做文本提取、不改写 PDF。
- **上传契约（2026-12-30，`55` D-60/D-61；与 `07` §6、`16` S-4 一致）**：
  - 初始化：`POST /api/v1/documents/uploads` 提交 `filename`/`content_type`/`size`/可选 `sha256`，获得 `upload_id`、`drop_id`、`upload_mode`、`expires_at`；单次模式同时返回 `upload_url`/必需请求头，Multipart 模式返回 `part_size`；不得自行拼接或指定 `raw/` Key。
  - 上传方式：小于服务端阈值的文件用预签名单次 `PUT` 直传；超过阈值由服务端返回 `multipart`，CLI 通过 `POST /api/v1/documents/uploads/{upload_id}/parts` 申请分片预签名 URL，逐片上传并记录 ETag，完成后向 `complete` 提交 `{ parts: [{ part_number, etag }] }`；服务端控制 `CreateMultipartUpload`/`CompleteMultipartUpload`/`AbortMultipartUpload`（`55` D-61）。阈值/分片大小以服务端下发为准，可配置，不得自行决定或依赖 rclone。
  - 中断与恢复：`upload` 本地记录 `upload_id`、`upload_mode`、`part_size` 与已完成分片/ETag；单次模式可在有效期内重试 `PUT`，Multipart 模式续传缺失分片（分片 URL 过期时重新申请）；取消或最终失败时调用 `abort`。URL 过期/403/410 后重新申请分片 URL 或重新初始化；`complete` 幂等，重试不得重复建文档；可通过 `GET /api/v1/documents/uploads/{upload_id}` 查状态。服务端重启恢复依赖 `upload_intents`（`04` §2.1，D-60）；过期未完成 Multipart 由服务端后台任务中止/清理。
  - 大小与限额：P0 原始 PDF 上限与用户配额数值待维护者决定（`17`）；P1 内容包 64 MiB 上限与 P0 原始 PDF 上限是两个口径，不得混用。上传前本地检查大小；服务端归档前 `HeadObject` 复核实际大小，超额显式失败并触发清理。
  - SHA-256：CLI **可以**本地流式计算并随初始化声明（可选）；服务端归档时重新流式计算并以其为权威值，不匹配返回 422 并清理；CLI 不得把本地哈希当作服务端已校验。
  - 预签名与重试：URL（单次与分片）短期（15–60 分钟）、单对象、单分片、单方法；`PUT` 必须带服务端要求的请求头（至少 `Content-Type`）；不得日志输出 URL/签名；仅对幂等 `PUT`/分片 `PUT` 在有效期内做有限次重试，超时/过期重新申请。
  - **待后续补充（S3 归档审查 I-010）**：弱网/被墙环境下的代理与不可达排障尚无实施指引（归档原稿提出本地 `HTTPS_PROXY`/`SOCKS5`、自定义域名边缘转发受限 `PUT`、切换国内可达源站）。当前代理由操作系统/环境变量处理，CLI 不内建代理管理；是否需写入 CLI 使用与排障指引待后续确认，本行不构成 P0 实现要求。
- 失败输出 RFC 9457 风格错误信息到 stderr，非零退出码；不得静默降级为本地处理。
- P1 再新增：`pack`（生成内容包）、可选 `inspect`/`validate` 等；子命令名与职责见 `33` §一。

---

## 一、为什么独立？

> ⚠️ **排雷三十三回应**：服务端接收 .bookpkg (tar.gz) 必须严苛校验：
> 1. **目录穿越（Tar Slip）**：每个 `entry.path()` 检查是否含 `..` 或绝对路径 → 发现即拒绝
> 2. **解压炸弹**：每类文件设硬上限（`manifest.json` ≤1MB, 单张图片 ≤10MB），用 `entry.take(LIMIT)` 包装

| 理由 | 说明 |
|------|------|
| **编译体积** | 服务端不需要 Tesseract/OCR 依赖，二进制小很多 |
| **依赖冲突** | 导入工具可能用不同版本的 PDF 库，互不干扰 |
| **独立发布** | CLI 工具可以单独发版，不需要动服务端和客户端 |
| **安全隔离** | 导入工具跑在用户电脑上，服务端不暴露重型处理能力 |
| **单一提取路径** | `55` D-27：服务端不解析原文件，提取只在 CLI 一处，避免两套实现漂移 |

> **2026-12-29 口径（`55` D-27/D-32）**：早期「服务端高性能时也能解析 PDF/EPUB、CLI 只兜底」的设想已被排除——提取/归一化/chunk/语言检测统一在 `yunge`，服务端不得绕过 package contract 解析原文件。排除理由：① 应用节点 1 vCPU/512 MB 预算无法承担解析峰值（D-23）；② 单一提取路径避免服务端/CLI 两套实现产生版本漂移；③ 服务端只做校验/导入，二进制不携带 PDF/EPUB 解析依赖。

**三者的唯一联系（P1 内容包）**：BagIt ZIP 内容包格式（`72` v0.4）；P0 只传原始 PDF。

---

## 二、处理能力（P0 仅原始上传；P1 提取）

> 🔴 **P0 口径（D-47/D-50）**：P0 的 `yunge` **不做 PDF/EPUB 提取与打包**，只上传原始 PDF。下述提取/归一化/chunk/OCR 能力均为 **P1 设计**；P0 服务端不解析原文件，只存储原文件与 PG 元数据。

### 提取职责（P1；`55` D-27/D-32：全部由 CLI 承担，服务端不解析原文件）

早期「服务端在能力范围内也解析 PDF/EPUB、CLI 只兜底」的分工已被 `55` D-27 废除：**P1 所有提取/归一化/chunk/语言检测都在 `yunge` 完成**，服务端只校验内容包并导入。下表为 P1 目标能力：

| 场景 | 服务端 (Rust应用 1vCPU+512MB) | CLI | 说明 |
|------|:---:|:---:|------|
| PDF 文字版 | ❌ 不解析原文件 | ✅ | `pdf-extract` 峰值在用户本机，需用目标文档压测 |
| PDF 扫描件（无文字层） | ❌ | ✅ | OCR 由用户自理或 CLI `--ocr`（Tesseract），服务端不运行 OCR |
| 超出 50 MiB 的原文件 | ❌ 不经应用节点 | ✅ | 大文件走 S3 暂存，内容包上限 64 MiB（`55` D-32） |
| PDF 特殊语言（泰语/阿拉伯语） | ❌ | ✅ | 语言检测由 CLI 写入 manifest（`55` D-31），搜索语言覆盖由搜索后端评估 |
| EPUB | ❌ | ✅ | 解压和文本提取在 CLI |
| EPUB 特殊语言/超大/大量图片 | — | ✅ | CLI 负责解析/预处理；在线搜索分析由所选后端负责 |
| 任何 MOBI | — | ✅ | 服务端不做格式转换，MOBI 由用户转 EPUB 后处理 |

### CLI 全部能力（P1 目标；P0 仅见 §零）

| 能力 | 说明 |
|------|------|
|（P0）上传原始 PDF | `yunge upload` 投递 `inbox/`，服务端归档校验 |
|（P1）OCR 扫描件 | Tesseract OCR，支持多语言包 |
| EPUB 解析 | 解压 + 提取 XHTML + 目录 + 封面 |
| MOBI 解析 | 格式转换为 EPUB 后再处理 |
| 正文提取 | PDF/EPUB 等解析并保留原文与定位；语言覆盖按提取质量验证 |
| 重型 PDF | 超出服务端 50 MiB 限制的大文件，特殊语言 PDF |
| 含大量图片的 EPUB | 渲染章节截图 → 打包书页 |
| 拆页渲染 | PDF → WebP 预览图 + 单页 PDF<br>单页 PDF 可选：PDF.js/Flutter 均可从 original.pdf 按需读取。保留此能力仅用于第三方兼容 |
| 缩略图 | 生成书架列表用的小图 |
|（P1）打包 | 生成 BagIt ZIP 内容包（`72`），可选自动上传；不再使用 `.bookpkg` |
| **补传分页** | 用户已用路径 A 导入，CLI 本地生成 pages/images/thumbs → PUT 到已有文档 |

---

## 二-B、历史方案：服务端 Jieba 加载策略（已废弃，仅作决策记录）

> **状态校正**：本节及“resident daemon”续节是废弃的应用层 Jieba 历史方案，不属于当前实现。在线搜索按 `55` D-37/D-62 三模式（`native` 默认 / `pgroonga_full` 可选 / `external` 第三方首选 SeekStorm，需 PoC 准入；Tantivy/Groonga 历史/备选）。CLI 只提取/打包，不生成在线 tokens；分析中间格式评估见 `72` §5.1/`89`。离线搜索若纳入范围，另行决策。

> **前提澄清（历史口径，已被 `55` D-27 废除）**：以下「服务端 in-process 处理 pdf-extract」的设想不再成立——现行：服务端**不解析原文件**，只校验/导入内容包；提取全部在 `yunge`。服务端也永远不唤起 CLI 作为子进程。

服务端的 jieba-rs 加载有两种策略，由 `BOOK_IMPORT_MODE` 环境变量控制：

### spawn 模式（默认）

每次上传 PDF 时加载 jieba-rs 词典，处理完即释放。零空闲内存，每次冷启动 1-3 秒。

### resident 模式（可选优化）

服务端启动后预加载 jieba-rs 词典并常驻内存（~15MB），后续每次分词 <50ms。通过 Unix Domain Socket 通信，空闲 5 分钟自动退出。

```
服务启动 → daemon 预加载词典 (~15MB)
              │
  上传 PDF → socket 发任务 → <50ms 分词 → 返回结果
  上传 PDF → socket 发任务 → <50ms 分词 → 返回结果
  ... 空闲 300 秒 ...
              │
  自动退出 → 释放 15MB
  下次上传 → 自动降级到 spawn 冷启动
```

> 详细实现（环境变量、Socket 协议、降级逻辑）见 §二-B-续。

### ⚠️ 注意区分

```
服务端 resident daemon     ≠   用户本地 CLI
   只做 jieba-rs 缓存           做 OCR/渲染/拆页/打包
   编译在 book-server            独立 book-import 二进制
   ~15MB 内存                    仅运行在用户 PC 上
```

---

## 二-B-续：resident daemon 实现细节（已废弃历史方案）

### 💾 长驻模式（Daemon）：避免重复冷启动

> **前提重申（历史，已被 `55` D-27 废除）**：服务端不做 OCR，且服务端不解析原文件——PDF 文字提取 + 分词全部在 CLI。
> CLI 长驻模式也**不含 OCR**，仅在用户自己电脑上运行 `book-import process --ocr` 时才加载。

> **问题**：spawn 模式下，每次处理一个文件都要重新启动 CLI 进程、重新加载 jieba-rs 词典（~15MB，耗时 1-3 秒）。虽然不算大，但一天导入 10 本书就浪费了 10 次词典加载。

> **解决**：CLI daemon 保持 jieba-rs 词典在内存中热等待，通过 Unix Domain Socket 接收任务。**处理 10 本书只加载一次词典。**

### 两种模式对比

| 维度 | **spawn 模式**（默认） | **resident 模式** |
|------|:---:|:---:|
| 空闲时内存 | **0MB**（进程已退出） | 旧方案估算 ~30-50MB（Jieba daemon 已废弃） |
| 每本书延迟 | 1-3 秒（冷启动加载词典） | <50ms（词典已热） |
| CPU 占用 | 每本书重建词典 | ✅ 一次加载，重复使用 |
| 适合场景 | 偶尔导入，512MB 小 VPS | 经常导入，内存充裕 |
| 磁盘占用 | 无 | Unix socket 文件（几百字节） |
| 内存独立性 | CLI 资源占用在运行 CLI 的用户设备；服务端/外部服务资源按各自实际部署拓扑核算。此表描述的 Jieba daemon 为废弃方案 |

> **资源说明（历史估算）**：本 daemon/Jieba 方案已废弃；相关 RSS 数字不作为当前容量依据。1 vCPU / 512MB 的容器/整机口径与 PG/Redis 是否共机，须以部署拓扑和压测结果确定。

### 环境变量控制

```bash
# 服务端 config/app.yaml 或 .env
BOOK_IMPORT_MODE=spawn      # 默认：每次唤起新进程，零空闲内存
BOOK_IMPORT_MODE=resident   # 长驻：CLI 作为 daemon 持续运行

# resident 模式专用配置
BOOK_IMPORT_SOCKET=/tmp/book-import.sock   # Unix socket 路径
BOOK_IMPORT_IDLE_TIMEOUT=300               # 空闲超时（秒），默认 5 分钟，超时自动退出释放内存
```

### 架构：Web 服务 ↔ Unix Socket ↔ CLI Daemon

```
用户上传 PDF
      │
      ▼
┌─────────────┐         Unix Domain Socket          ┌──────────────────┐
│  Axum Web   │ ───── /tmp/book-import.sock ─────→  │  CLI Daemon      │
│  服务        │                                     │  (长驻进程)        │
│             │ ←──── 处理结果 JSON ─────────────── │                   │
│  512MB      │                                     │  保持热加载：       │
│             │                                     │  • jieba-rs 词典    │
└─────────────┘                                     │  (~15MB, 热就绪)    │
                                                    │                    │
                                                    │  空闲 5 分钟 → 自动退出 │
                                                    └──────────────────┘
```

### CLI Daemon 命令

```bash
# 启动 daemon（前台运行，由 systemd 或 Docker 管理）
book-import daemon --socket /tmp/book-import.sock --idle-timeout 300

# 手动向 daemon 发送处理任务（测试用）
book-import send --socket /tmp/book-import.sock process mybook.pdf

# 优雅关闭 daemon
book-import shutdown --socket /tmp/book-import.sock
```

### Web 服务端连接逻辑（Rust）

```rust
// src/infrastructure/cli_client.rs

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

/// CLI 调用模式
#[derive(Debug, Clone)]
pub enum CliMode {
    /// 每次 spawn 新进程（默认，零空闲内存）
    Spawn,
    /// 连接 Unix socket daemon（热就绪，低延迟）
    Resident { socket_path: String },
}

impl CliMode {
    pub fn from_env() -> Self {
        match std::env::var("BOOK_IMPORT_MODE").as_deref() {
            Ok("resident") => CliMode::Resident {
                socket_path: std::env::var("BOOK_IMPORT_SOCKET")
                    .unwrap_or_else(|_| "/tmp/book-import.sock".into()),
            },
            _ => CliMode::Spawn,
        }
    }
}

/// 处理文档导入请求（自动选择 spawn 或 resident）
pub async fn import_document(
    file_path: &str,
    mode: &CliMode,
) -> Result<ImportResult, AppError> {
    match mode {
        CliMode::Spawn => import_via_spawn(file_path).await,
        CliMode::Resident { socket_path } => {
            match import_via_socket(file_path, socket_path).await {
                Ok(result) => Ok(result),
                Err(e) => {
                    // Daemon 不在线 → 自动降级到 spawn 模式
                    tracing::warn!(
                        "CLI daemon 不可用 ({}), 降级到 spawn 模式",
                        e
                    );
                    import_via_spawn(file_path).await
                }
            }
        }
    }
}

/// Spawn 模式：唤起新进程
async fn import_via_spawn(file_path: &str) -> Result<ImportResult, AppError> {
    let output = tokio::process::Command::new("book-import")
        .args(["process", file_path, "--upload"])
        .output()
        .await?;

    if output.status.success() {
        Ok(serde_json::from_slice(&output.stdout)?)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(AppError::Internal(format!("CLI 失败: {}", stderr)))
    }
}

/// Resident 模式：通过 Unix socket 发送任务
async fn import_via_socket(
    file_path: &str,
    socket_path: &str,
) -> Result<ImportResult, AppError> {
    let mut stream = UnixStream::connect(socket_path).await?;

    let request = serde_json::json!({
        "command": "process",
        "file": file_path,
        "upload": true,
    });

    stream.write_all(request.to_string().as_bytes()).await?;
    stream.write_all(b"\n").await?;
    stream.shutdown().await?;  // 半关闭写入端

    let mut reader = BufReader::new(&mut stream);
    let mut response = String::new();
    reader.read_line(&mut response).await?;

    Ok(serde_json::from_str(&response)?)
}
```

### 安全性：为什么选 Unix Socket 而不是 TCP？

| 维度 | Unix Socket | TCP |
|------|:-----------:|:---:|
| 网络暴露 | ❌ 仅本地进程可访问 | ⚠️ 可能被外部扫描 |
| 认证 | 文件系统权限（`chmod 600`） | 需要额外认证层 |
| 延迟 | ~0（内核内存拷贝） | ~0.05ms（本地回环） |
| 端口冲突 | 无（文件路径） | 可能冲突 |
| Docker 容器 | `docker-compose` 共享 volume 即可 | 需要网络配置 |

### idle-timeout：自动释放内存

Daemon 不是永久占着内存的。`--idle-timeout 300` 意味着：

```
最后一次处理完成 → 开始计时 300 秒
    │
    ├─ 300 秒内有新任务 → 重置计时器，继续服务
    │
    └─ 300 秒无任务 → daemon 自动退出，OS 回收全部内存
```

用户上传下一本书时，Web 服务检测到 socket 连接失败 → 自动降级到 spawn 模式 → CLI 冷启动 → 处理完毕 → 如果 `BOOK_IMPORT_MODE=resident`，Web 服务重新拉起 daemon 等待下一本书。

### Docker Compose 部署（resident 模式）

```yaml
# docker-compose.yml 追加
services:
  book-import-daemon:
    image: book-server:latest       # 同一镜像，不同 CMD
    command: book-import daemon --socket /tmp/book-import.sock --idle-timeout 300
    volumes:
      - import-socket:/tmp          # 共享 socket 文件
    profiles:
      - resident                    # docker compose --profile resident up
```

> daemon 仅热保持 jieba-rs 词典（~15MB），可通过 Docker profiles 按需启用。

### 配置汇总

| 环境变量 | 默认值 | 说明 |
|---------|--------|------|
| `BOOK_IMPORT_MODE` | `spawn` | `spawn` 每次新进程 / `resident` 长驻 daemon |
| `BOOK_IMPORT_SOCKET` | `/tmp/book-import.sock` | resident 模式的 socket 路径 |
| `BOOK_IMPORT_IDLE_TIMEOUT` | `300` | resident 模式空闲超时秒数 |

> **设计原则**：永远以 spawn 模式为兜底。daemon 崩溃、socket 不存在、连接超时 → 自动降级到 spawn。用户无感知。

---

## 三、旧 `.bookpkg` 压缩包格式（历史，不作当前实现依据）

> **设计决策**：讨论过 tar.gz vs ZIP，最终选 tar.gz，理由见 §三-A。
> `package.json` **必须放在 tar 归档的第一个文件位置**，服务端先读元数据再处理后续文件。
> 同时接受 `.bookpkg` 和 `.bookpkg.tar.gz` 后缀（后者可用系统 `tar xzf` 直接解压调试）。

### 格式选型理由

| | tar.gz | ZIP |
|---|---|---|
| 压缩率（文本） | ✅ 固实压缩，跨页共享字典，200 页中文文本压缩比 > 5:1 | ⚠️ 每文件独立压缩 |
| 随机访问 | ⚠️ 顺序扫描，200 页约 0.5ms 跳过 | ✅ 中央目录直接定位 |
| 流式处理 | ✅ 一行代码 `tar::Archive::new(GzDecoder::new(file))` | ⚠️ Rust `zip` 库需要完整读到内存 |
| 服务端场景 | ✅ 一次全量入 PG，顺序处理最合适 | ❌ 不支持流式读取 |

> **选择 tar.gz**：导入是一次性全量操作，不需要随机访问单页。固实压缩对中文文本效果极好（5:1），流式解压保障 512MB 内存安全。

### ⚠️ 服务端处理铁律（必须流式解压）

```
AI 极容易写出以下错误代码：
  ❌ Command::new("tar").args(["-xzf", "书.bookpkg", "-C", "/tmp"]).output()
     → 500MB .bookpkg 展开到磁盘 1.5GB → OOM

正确做法：
  ✅ 每读完一个 tar::Entry 立即处理，内存中始终只有当前条目数据
  大文件（pages/*.pdf）→ 流式 PUT S3，不落盘
        文本文件（pages-text/*.tsv）→ read_to_string(几KB) → 保存原文/页定位；索引由选定后端异步建立
```

### 文件结构

```
三体.bookpkg (= tar.gz)
│
├── package.json               ← 元数据（必须放首位，<1KB）
│
├── original.epub              ← 整本原件（备份 / 客户端离线阅读）
│
├── chapters/                  ← EPUB：单章 XHTML（Web 原生渲染）
│   chapter-01.xhtml
│   ...
│
├── pages/                     ← PDF：单页 PDF（CLI 物理拆页）
│   page_001.pdf
│   ...
│
├── pages-text/                ← 逐页文本 TSV，一页一文件
│   001.tsv                     ← 第一页：raw_text（唯一必需字段）+ 可选 normalized_text
│   002.tsv                     ← 每页一行，tab 分隔
│   ...
│
├── images/                    ← WebP 预览图
│   page_001.webp
│   ...
│
├── thumbs/                    ← 缩略图
│   page_001.jpg
│   ...
│
└── toc.json                   ← 目录结构
```

### 为什么选 TSV（而不是 JSON 包全文、.txt+.seg 分文件）

| 方案 | package.json 大小 | 总文件数(200页) | 客户端兼容 |
|------|:---:|:---:|:---:|
| JSON 包全文（旧） | 1-5MB | 1 | ❌ 一个 JSON 解析全部页 |
| `.txt` + `.seg` 分文件 | <1KB | 402 | ⚠️ 每页 2 次 I/O |
| **TSV 每页一个文件** ✅ | <1KB | 202 | ✅ 逐页读写；原文唯一必需，规范化文本可选（附来源/版本 metadata） |

TSV 对逐页内容导入/归档简单；客户端可使用原文做 SQLite LIKE 搜索。原文是唯一必需字段，规范化文本可以不导出；若导出，须附上生成来源及版本 metadata：
```bash
# 001.tsv 内容
第一章 科学边界 三体问题 至今没有解决 ...\t第一章 科学 边界 三体 问题 至今 没有 解决 ...

# 客户端处理（一行）
let tsv = std::fs::read_to_string("001.tsv")?;
let (raw, normalized) = tsv.split_once('\t').unwrap_or((tsv.as_str(), ""));
// raw → 唯一必需字段；normalized → 可选规范化导出文本，导出时须附来源/版本 metadata
```

### package.json 结构（瘦身版）

```
三体.bookpkg
│
├── package.json               ← 元数据、分页/章节清单及内容 schema 信息
│
├── original.epub              ← 整本原件（备份 / 客户端离线阅读）
│
├── chapters/                  ← EPUB：单章 XHTML（Web 原生渲染）
│   chapter-01.xhtml            ← 服务端直接流式渲染，不用 PDF.js
│   chapter-02.xhtml
│   ...
│
├── pages/                     ← 可选：PDF 单页 PDF（第三方兼容）。Web/Flutter 可直接从 original.pdf 读取
│   page_001.pdf
│   ...
│
├── images/                    ← WebP 预览图（快速翻页 / 搜索结果）
│   page_001.webp
│   ...
│
├── thumbs/                    ← 缩略图（书架网格列表）
│   page_001.jpg
│   ...
│
├── images-epub/               ← EPUB 内嵌图片（封面、插图等）
│   cover.jpg
│   figure-01.png
│   ...
│
└── toc.json                   ← 目录结构
```

### package.json 结构（瘦身版）

```json
{
  "version": "1.0",
  "source": "book-import v0.2.1",
  "document": {
    "title": "三体",
    "author": "刘慈欣",
    "file_hash": "sha256:abc123...",
    "page_count": 34,
    "language": "zh",
    "mime_type": "application/epub+zip",
    "cover_image": "images-epub/cover.jpg"
  },
  "pages": [
    { "num": 1, "text": "pages-text/001.tsv", "chapter": "chapters/chapter-01.xhtml", "image": "images/page_001.webp", "thumb": "thumbs/page_001.jpg", "width": 1200, "height": 1700 },
    { "num": 2, "text": "pages-text/002.tsv", "chapter": null, "image": "images/page_002.webp", "thumb": "thumbs/page_002.jpg", "width": 1200, "height": 1700 }
  ],
  "toc": [
    { "level": 1, "title": "第一章 科学边界", "page": 1 },
    { "level": 1, "title": "第二章 台球", "page": 2 }
  ]
}
```

> **瘦身要点**：不再在 JSON 里存 `raw_text` 和 `segmented_text`。只存文件路径指针。
> 200 页的压缩包，package.json 从 1-5MB 缩减到 <2KB。解析从 O(N·M) 变成 O(1)。

> **PDF 格式**：`page_num` = 物理页码；`num` 对应 `pages/page_{N:03}.pdf`
> **EPUB 格式**：`num` = 章节序号；`chapter` = XHTML 章节路径；`page_{N:03}.pdf` 不存在时为 null

### 服务端处理 .bookpkg（流式解压 + 安全校验）

```rust
// ⚠️ 必须流式！！！不要先解压到 /tmp 再遍历
// ⚠️ 排雷三十三：必须加目录穿越 + 解压炸弹防护

async fn import_bookpkg(
    s3: &S3Service,
    pool: &PgPool,
    file_path: &Path,
) -> Result<(), AppError> {
    let file = tokio::fs::File::open(file_path).await?;
    let decoder = flate2::read::GzDecoder::new(file.into_std().await);
    let mut archive = tar::Archive::new(decoder);

    let mut package: Option<PackageJson> = None;

    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_owned();
        let path_str = path.to_str().unwrap_or("");

        // === 排雷三十三：目录穿越检测 ===
        if path_str.contains("..") || path_str.starts_with('/') {
            return Err(AppError::InvalidFile(format!("路径包含非法字符：{}", path_str)));
        }

        // === 排雷三十三：文件大小硬上限 ===
        let max_size = match path_str {
            p if p == "package.json" => 1 * 1024 * 1024,     // 1MB
            p if p.starts_with("pages-text/") => 10 * 1024 * 1024,  // 10MB
            p if p.starts_with("pages/") | p.starts_with("images/") | p.starts_with("thumbs/") => 10 * 1024 * 1024,
            "original.pdf" | "original.epub" => 250 * 1024 * 1024,  // 250MB
            _ => 1 * 1024 * 1024,  // 未知文件最多 1MB
        };

        match path_str {
            "package.json" => {
                let mut content = Vec::new();
                entry.take(max_size as u64).read_to_end(&mut content)?;
                if content.len() >= max_size {
                    return Err(AppError::InvalidFile("package.json 超过 1MB 上限".into()));
                }
                package = Some(serde_json::from_slice(&content)?);
                // INSERT documents 表
            }
            p if p.starts_with("pages-text/") => {
                let mut content = String::new();
                entry.take(max_size as u64).read_to_string(&mut content)?;
                // ... 后续处理 ...
            }
            // ...
        }
    }
    // ...
}
```
```

> **关键**：内存中始终只有当前 `tar::Entry` 的数据（文本几 KB、PDF 页 ~300KB 流式转发）。不会把整个压缩包展开到磁盘。
> **写入顺序**：content/*.tsv 先写 → pages/images/thumbs 次之 → manifest.json 最后。manifest 存在 = 全部数据就绪，PG 崩溃时可以放心从 S3 恢复。

### 历史语言处理草案（非当前 CLI 职责）
> 以下为早期语言切分/分词构想；现行 CLI 不生成在线搜索 tokens。语言搜索质量由部署所选的 PostgreSQL 搜索能力或第三方引擎验证。

CLI 的目标是**处理任何语言**。策略自动检测，用户无需手动指定：

```
任何语言的文本
      │
      ▼
┌─ 自动检测 ──────────────────────────────┐
│                                         │
│  中文（zh）          → 评估 Jieba 分词；其他 CJK 单独验证 │
│  含空格 (英/俄/阿…)  → split_whitespace  │
│  其余所有语言        → Unicode 单词边界   │
│                                         │
│  全语言覆盖 ✅                            │
└─────────────────────────────────────────┘
```

| 策略 | 触发条件 | 示例语言 | 实现 |
|------|---------|---------|------|
| **jieba-rs** | 语言标记为 `zh` 时作为中文候选 | 中文候选实现；不可据此承诺日文、韩文质量 | `jieba.cut(text, true)`，以项目语料验证 |
| **空格切分** | 文本包含空格字符 | 英文、法语、俄文、**阿拉伯文**、希伯来文等 | `text.split_whitespace()` |
| **Unicode 单词边界** | 兜底：非 CJK 且无空格 | 泰语、高棉语、老挝语、缅甸语、**任何未知语言** | `UnicodeSegmentation::split_word_bounds()` |

> **阿拉伯语**：本身按空格分隔词，自动命中策略 2。前端不需要任何处理。
> **泰语/高棉语等**：自动命中策略 3。前端用 `Intl.Segmenter` 浏览器原生 API。
> **任何未知语言**：策略 3 兜底。Unicode 单词边界只是通用边界规则，不等于词法分词或该语言的高质量搜索支持；需按目标语言单独测试。

---

## 四、配置

### 配置文件 `~/.config/yunge/config.toml`（当前配置不含在线搜索分词器）

> P0 只使用 `[server]`（`url`/令牌）；`[ocr]`/`[pages]`/`[processing]`/`[output]` 为 P1 提取设计的配置。旧路径 `~/.config/book-import/config.toml` 为历史名。

```toml
[server]
# 服务端地址
url = "https://my-books.example.com"
# JWT 访问令牌（建议用环境变量 YUNGE_TOKEN 覆盖；旧 BOOK_TOKEN 为历史名）
token = ""

# ----- 以下为 P1 提取/打包配置（P0 不使用） -----

[ocr]
# OCR 引擎: "tesseract" | "none"
# none = 遇到扫描件直接报错跳过
engine = "tesseract"
# OCR 语言包，逗号分隔
languages = ["chi_sim", "chi_tra", "eng", "jpn"]
# 多语言时是否自动检测（慢但准）
auto_language = false
# 临时文件目录，默认系统临时目录
temp_dir = "/tmp/book-import"

[pages]
# 单页图片渲染 DPI
image_dpi = 150
# 图片格式: "webp" | "png" | "jpg"
image_format = "webp"
# WebP 质量 (1-100)
image_quality = 75
# 是否生成单页 PDF
generate_pdf = true
# 缩略图宽度（等比缩放）
thumb_width = 200

[processing]
# 并发页数（OCR/渲染时并行处理）
concurrency = 4
# 单文件大小上限，超过则拒绝 OCR（避免内存爆炸）
max_file_size_mb = 500

[output]
# 默认输出目录，为空则输出在当前目录
dir = ""
# 压缩等级 (1-9)
compression = 6
# 是否保留中间文件（调试用）
keep_temp = false

[logging]
level = "info"  # trace | debug | info | warn | error
```

### 环境变量

```bash
export YUNGE_SERVER_URL="https://my-books.example.com"
export YUNGE_TOKEN="<jwt>"                  # JWT 访问令牌
export YUNGE_OCR_LANGS="chi_sim,eng"        # P1 默认 OCR 语言
export YUNGE_CONCURRENCY=4                  # P1 默认并发数
```

### 配置优先级

```
命令行参数  >  环境变量  >  配置文件  >  默认值
```

---

## 五、命令行使用（历史 `book-import` 示例；P0 现行命令见 §零）

> ⚠️ **历史示例**：以下为旧 `book-import` / `.bookpkg` / 拆页渲染用法，不作为 P0 命令依据。P0 仅 `yunge login/config/upload/doctor`（见 §零）；P1 提取/打包命令见 `33` §一。

```bash
# [历史] 基本用法
book-import ./三体.epub              # → 生成 三体.bookpkg
book-import ./战争与和平.pdf          # → 生成 战争与和平.bookpkg

# 处理并直接上传
book-import --upload ./百年孤独.pdf   # → 生成 → 上传 → 服务端自动导入

# 批量导入
book-import --batch ./books/          # → 遍历目录逐个处理

# 只预览，不生成文件
book-import --dry-run ./扫描书.pdf
# 输出: 🔍 检测: PDF扫描件, 342页, 预计OCR耗时 5min

# 覆盖配置
book-import --config ~/my-config.toml \     # 指定配置文件
            --server https://alt-server.com \# 覆盖服务端地址
            --ocr-langs "chi_sim,eng" \      # 只装中英文OCR
            --image-dpi 200 \               # 高清渲染
            --image-format png \            # 无损
            --no-pdf \                      # 不生成单页PDF
            --concurrency 2 \               # 低配电脑
            --output ~/books/ \             # 输出到指定目录
            --verbose \
            ./三体.epub
```

### 场景化预设

```bash
# 低配电脑
book-import --concurrency 1 --image-dpi 100 --no-pdf ./书.pdf

# 高清归档
book-import --image-dpi 300 --image-format png --compression 1 ./珍藏.pdf

# 批量导入并上传
book-import --upload --batch ./books/

# 仅提取文字，不生成预览图片（原文交由服务端搜索后端处理）
book-import process book.pdf --text-only
```

---

## 六、默认值（零配置可用）

| 配置项 | 默认值 | 说明 |
|--------|--------|------|
| OCR 引擎 | `tesseract` | 扫描件自动 OCR |
| OCR 语言 | `chi_sim,eng` | 中英文 |
| 图片 DPI | 150 | 适合屏幕阅读 |
| 图片格式 | `webp` | 体积最小 |
| 并发数 | CPU 核心数 | 自动检测 |
| 自定义词典 | 无 | 用 jieba 内置词典 |
| 输出目录 | 当前目录 | `./书名.bookpkg` |

---

## 七、项目结构（独立仓库）

```
book-import/                    # 独立 Git 仓库
├── Cargo.toml                  # 依赖: clap, tesseract, epub, pdf, jieba-rs, flate2, tar
├── src/
│   ├── main.rs                 # CLI 入口 (clap)
│   ├── config.rs               # 配置加载 (toml + env)
│   ├── pdf/
│   │   ├── detect.rs           # PDF 类型检测 (文字版 vs 扫描件)
│   │   ├── extract.rs          # 文字提取 (lopdf)
│   │   └── render.rs           # 页面渲染 (pdfium/poppler)
│   ├── epub/
│   │   └── parser.rs           # EPUB 解析
│   ├── ocr/
│   │   └── tesseract.rs        # Tesseract OCR 封装
│   ├── segmenter.rs            # 历史草案；当前 CLI 不实现在线分词
│   ├── package.rs              # .bookpkg 打包/解包
│   └── upload.rs               # HTTP 上传到服务端
└── config/
    └── default.toml            # 默认配置
```

---

## 八、与 Go 版本对照

| 能力 | Rust CLI | Go CLI |
|------|----------|--------|
| OCR | ✅ Tesseract FFI | ⚠️ 需 CGO |
| PDF 渲染 | ✅ pdfium/poppler | ⚠️ 依赖系统库 |
| EPUB 解析 | ✅ 纯 Rust | ✅ 纯 Go |
| 分词 (CJK) | ✅ jieba-rs | ✅ gse/jieba |
| 分词 (空格语言) | ✅ split_whitespace | ✅ strings.Fields |
| 分词 (泰语等) | ✅ unicode-segmentation | ✅ golang.org/x/text |
| 打包 | ✅ flate2+tar | ✅ archive/tar |
| 单二进制 | ✅ 静态链接 | ✅ 静态编译 |


---

## 2026-12 追加：CLI 演变结论（12 月讨论，存档 `99-归档/2026-12-29-春节前集中讨论/D`）

1. **命令形态演进**：`yunge ingest`（一次性确定性产包，$0，无 AI）与 `yunge enrich`（可选增强：词典/统计/AI；重跑只覆盖 `suggest.tsv`/`expansions.jsonl`/`publication.json`，**不重提 PDF、不改主包、用户高亮永不失效**）解耦。这些均为 **P1 演进方向**；P0 只 `login/config/upload/doctor`（D-47）。当前 `book-import` 命令树（`33`）升级时向此形态靠拢，包契约仍以 `72` 为准。
2. **六阶段流水线**：① 校验与指纹（魔数/加密/SHA-256，区分文字版与扫描件）→ ② 版面提取清洗 + 严格 NFC（抓 TOC/标题/题注，去页眉页脚，修双栏序与跨行断词）→ ③ 逻辑分块（每块 2,000–4,000 字符）→ ④ 确定性切词产 `body_tokens` 与 chunk 内偏移 → ⑤ 单书词表分层增强（词典/标题加权/统计/可选 AI）→ ⑥ 打包与校验（偏移合法性、≤64 MiB、manifest）。
3. **产物清单（P1；与 `72` 统一）**：内容包为单个 BagIt ZIP，包内以 `data/publication.json` 为元数据入口（不是 `manifest.json`），加 `content.txt`/`chunks.jsonl`；旧 `documents.jsonl`/`terms.jsonl`/`suggest.tsv`/`vocab.txt` 为历史草案。源 PDF 与 `.cache/` 不入包。
4. **探针隔离规则（春节准备期）**：技术探针放独立 `spike/` 目录或临时分支，不进正式代码、不混入主干 PR；通过后先评估再迁入，不再需要的清理掉。
5. **重活归本地**：CLI 跑在使用者本地计算机，不受服务端 512 MB 限制；服务端只校验上传包（哈希/版本/≤64 MiB/偏移合法性）并导入。
