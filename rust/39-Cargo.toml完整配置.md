# Cargo.toml 完整配置 — 三项目依赖总清单

> **定位**：将散落在 21/22/25/31/33/34/36/37/38 等文档中的依赖汇总为可执行的 Cargo.toml。AI 编程时直接复制即可开始编码。
> **更新日期**：2026-07-14

---

## 一、book-server（服务端）

```toml
[package]
name = "book-server"
version = "0.1.0"
edition = "2021"
rust-version = "1.80"
authors = ["Book Server Team"]

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
# ⚠️ 排雷三十七回应：Web Server 绝对不能 panic = "abort"
# panic = "abort"  → 第三方 PDF 库 panic 时整个进程 SIGABRT 暴毙
# 保持默认 "unwind" → 用 catch_unwind 包裹 pdf-extract 等不可控操作
# panic = "abort"  # ← 已删除！

[profile.dev]
opt-level = 1

[workspace]
# Cargo Workspace 多 crate（权威见 51-模块化切割方案.md）
members = ["crates/*"]

# 🟢 关键修复：Workspace 子 Crate 依赖划分指引
# 为遵循 51-模块化切割方案.md 中的“硬切割”，各子 Crate Cargo.toml 依赖拆分如下：
# 
# 1. crates/book-server-domain/Cargo.toml (核心领域实体，零外部库依赖):
#    [dependencies]
#    serde = { version = "1", features = ["derive"] }
#    serde_json = "1"
#    chrono = { version = "0.4", features = ["serde"] }
#    uuid = { version = "1", features = ["v4", "serde"] }
# 
# 2. crates/book-server-service/Cargo.toml (业务契约与编排，定义 Repository Ports):
#    [dependencies]
#    book-server-domain = { path = "../book-server-domain" }
#    serde = { version = "1" }
#    async-trait = "0.1"
#    thiserror = "1"
#    anyhow = "1"
#    tracing = "0.1"
# 
# 3. crates/book-server-infra/Cargo.toml (具体基础设施，实现 Repository Ports):
#    [dependencies]
#    book-server-domain = { path = "../book-server-domain" }
#    book-server-service = { path = "../book-server-service" }
#    sqlx = { version = "0.8", features = ["runtime-tokio", "tls-rustls", "postgres", "migrate", "chrono", "uuid"] }
#    redis = { version = "0.25", features = ["tokio-comp", "connection-manager"] }
#    aws-config = "1.5"
#    aws-sdk-s3 = "1.50"
#    pdf-extract = "0.12"
#    epub = "1.0"
#    scraper = "0.18"
#    quick-xml = "0.36"
#    jieba-rs = "0.7"
#    image = { version = "0.25", default-features = false, features = ["jpeg", "png", "webp"] }
#    sha2 = "0.10"
#    md-5 = "0.10"
#    tar = "0.4"
#    flate2 = "1"
#    tokio = { version = "1", features = ["full"] }
# 
# 4. crates/book-server-api/Cargo.toml (表现层，Axum Routers & Handlers):
#    [dependencies]
#    book-server-domain = { path = "../book-server-domain" }
#    book-server-service = { path = "../book-server-service" }
#    axum = { version = "0.7", features = ["macros"] }
#    tower = { version = "0.4", features = ["util", "limit"] }
#    tower-http = { version = "0.5", features = ["cors", "trace", "limit", "compression-full"] }
#    tower-governor = "0.4"
#    jsonwebtoken = "9"   # JWT 认证
#    # crypto-backend 选择（吸收 jsonwebtoken 可选加密后端设计）
#    # 参考: https://github.com/Keats/jsonwebtoken  `Cargo.toml` features section
#    # ring 后端（默认，纯 Rust，无 C 依赖）→ 推荐用于最小化部署
#    # jsonwebtoken = { version = "9", default-features = false, features = ["use_ring"] }
#    # openssl 后端 → 需要系统预装 libssl-dev
#    # jsonwebtoken = { version = "9", default-features = false, features = ["openssl"] }
#    validator = { version = "0.18", features = ["derive"] }
#    utoipa = { version = "5", features = ["axum_extras", "chrono", "uuid"] }
#    utoipa-axum = "0.2"
#    utoipa-swagger-ui = "9"
#    serde_json = "1"
# 
# 5. crates/book-server-main/Cargo.toml (最终程序集装与启动器):
#    [dependencies]
#    book-server-domain = { path = "../book-server-domain" }
#    book-server-service = { path = "../book-server-service" }
#    book-server-infra = { path = "../book-server-infra" }
#    book-server-api = { path = "../book-server-api" }
#    tokio = { version = "1", features = ["full"] }
#    tracing = "0.1"
#    tracing-subscriber = { version = "0.3", features = ["env-filter", "json", "fmt"] }
#    serde_yaml = "0.9"

[dependencies]
# ===== HTTP / Web =====
axum = { version = "0.7", features = ["macros"] }
tower = { version = "0.4", features = ["util", "limit"] }
tower-http = { version = "0.5", features = ["cors", "trace", "limit", "compression-full"] }
tower-governor = "0.4"           # 限流

# ===== 异步运行时 =====
tokio = { version = "1", features = ["full"] }
tokio-util = { version = "0.7", features = ["io"] }
futures = "0.3"

# ===== 数据库 =====
sqlx = { version = "0.8", features = ["runtime-tokio", "tls-rustls", "postgres", "migrate", "chrono", "uuid"] }

# ===== 序列化 / 配置 =====
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serde_yaml = "0.9"
indexmap = { version = "2", features = ["serde"] }

# ===== 时间与 ID =====
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4", "serde"] }

# ===== 日志 / 追踪 =====
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json", "fmt"] }

# ===== 安全 / 认证 =====
bcrypt = "0.15"
# 密码强度校验（可选，MVP 可先不用）
# zxcvbn = "3"

# ===== 错误处理 =====
thiserror = "1"
anyhow = "1"

# ===== 验证 =====
validator = { version = "0.18", features = ["derive"] }

# ===== OpenAPI 文档生成 =====
utoipa = { version = "5", features = ["axum_extras", "chrono", "uuid"] }
utoipa-axum = "0.2"            # OpenApiRouter：自动注册 handler + 文档
utoipa-swagger-ui = "9"        # Swagger UI 交互式文档

# ===== URL / IRI =====
url = "2.5"

# ===== PDF 文字提取（服务端只做纯文字） =====
pdf-extract = "0.12"

# ===== EPUB 解析（服务端轻量处理） =====
epub = "1.0"
scraper = "0.18"
quick-xml = "0.36"

# ===== 中文分词 =====
jieba-rs = "0.7"

# ===== 图像处理（封面提取，可选 feature） =====
image = { version = "0.25", default-features = false, features = ["jpeg", "png", "webp"] }

# ===== S3 对象存储 =====
aws-config = "1.5"
aws-sdk-s3 = "1.50"

# ===== Redis（Session / 缓存 / 限流计数） =====
redis = { version = "0.25", features = ["tokio-comp", "connection-manager"] }

# ===== 搜索（可选 feature） =====
tantivy = { version = "0.23", optional = true }

# ===== 事件总线（tokio broadcast）=====
# 零外部依赖，用 tokio::sync::broadcast

# ===== HTTP 客户端（调用外部服务，如 TTS）=====
reqwest = { version = "0.12", features = ["json", "rustls-tls"], default-features = false }

# ===== 哈希 =====
sha2 = "0.10"
md-5 = "0.10"

# ===== 压缩（.bookpkg 解包）=====
tar = "0.4"
flate2 = "1"

# ===== 工具 =====
once_cell = "1"
regex = "1"
mime = "0.3"
bytes = "1"

[dependencies.sqlx]
version = "0.8"
features = ["runtime-tokio", "tls-rustls", "postgres", "migrate", "chrono", "uuid"]

[features]
default = []
# 启用 Tantivy 搜索引擎（512MB VPS 建议关闭）
search-tantivy = ["tantivy"]
# 启用 Meilisearch 远程客户端
search-meilisearch = []
# 启用 Typesense 远程客户端
search-typesense = []
# 全功能编译（CI/release 用）
full = ["search-tantivy"]

[dev-dependencies]
# ===== HTTP 测试 =====
axum-test = "15"
reqwest = { version = "0.12", features = ["json", "rustls-tls"] }

# ===== Mock =====
mockall = "0.13"

# ===== 数据库测试（SQLite 替代 PG，加速 L3 测试）=====
sqlx = { version = "0.8", features = ["runtime-tokio", "tls-rustls", "postgres", "sqlite", "migrate"] }

# ===== 测试运行时 =====
tokio-test = "0.4"

# ===== 断言增强 =====
pretty_assertions = "1"

# ===== 日志捕获 =====
test-log = { version = "0.2", features = ["trace"] }

# ===== 串行测试 =====
serial_test = "3"
```

---

## 二、book-import（导入 CLI）

```toml
[package]
name = "book-import"
version = "0.1.0"
edition = "2021"
rust-version = "1.80"

[[bin]]
name = "book-import"
path = "src/main.rs"

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true

[dependencies]
# ===== CLI =====
clap = { version = "4", features = ["derive", "wrap_help", "env"] }
clap_complete = "4"
indicatif = "0.17"               # 进度条
console = "0.15"                 # 终端颜色

# ===== 异步 =====
tokio = { version = "1", features = ["full"] }

# ===== 日志 =====
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }

# ===== 错误处理 =====
thiserror = "1"
anyhow = "1"

# ===== 配置 =====
serde = { version = "1", features = ["derive"] }
serde_json = "1"
toml = "0.8"
dirs = "5"                       # ~/.config 路径

# ===== PDF 处理（重型）=====
# 服务端只用 pdf-extract；CLI 可选 pdf-oxide 提取坐标
pdf-extract = "0.12"
pdf-oxide = { version = "0.3", optional = true }

# ===== EPUB 解析 =====
epub = "1.0"
scraper = "0.18"
quick-xml = "0.36"

# ===== MOBI 解析 =====
mobi = "0.4"                     # pure Rust MOBI 解析

# ===== OCR（扫描件）=====
# tesseract = "0.15"             # 如需要，启用
# leptess = "0.14"               # leptonica + tesseract 绑定

# ===== 图像处理（拆页渲染）=====
image = { version = "0.25", default-features = false, features = ["jpeg", "png", "webp", "bmp", "tiff"] }

# ===== 分词（全语言）=====
jieba-rs = "0.7"
unicode-segmentation = "1"       # Unicode 单词边界（泰语/阿拉伯语等）

# ===== 压缩（.bookpkg）=====
tar = "0.4"
flate2 = "1"
zip = "2"                        # EPUB 本质是 zip

# ===== 哈希 =====
sha2 = "0.10"
md-5 = "0.10"

# ===== HTTP（上传 .bookpkg 到服务端）=====
reqwest = { version = "0.12", features = ["json", "rustls-tls", "multipart", "stream"], default-features = false }

# ===== 文件系统 =====
walkdir = "2"                    # 批量处理目录遍历
tempfile = "3"                   # 临时文件

# ===== 工具 =====
regex = "1"
mime_guess = "2"

[features]
default = []
ocr = []                         # 启用 Tesseract OCR
full = ["ocr"]

[dev-dependencies]
assert_cmd = "2"                 # CLI 命令断言
predicates = "3"                 # 断言谓词
tempfile = "3"
```

---

## 三、book-reader（Flutter FFI 共享库）

> **定位**：Flutter 客户端调用的 Rust 共享库，负责本地离线搜索、标注解析、进度计算。
> **构建方式**：`flutter_rust_bridge_codegen` 生成 FFI 胶水代码。

```toml
[package]
name = "book-reader"
version = "0.1.0"
edition = "2021"

[lib]
name = "book_reader"
crate-type = ["cdylib", "staticlib"]

[dependencies]
# ===== FFI 桥接 =====
flutter_rust_bridge = "2"

# ===== 序列化 =====
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# ===== 时间 =====
chrono = { version = "0.4", features = ["serde"] }

# ===== 日志（移动端用 log crate）=====
log = "0.4"

# ===== 本地搜索（Tantivy 轻量版）=====
tantivy = { version = "0.23", default-features = false, features = ["mmap"] }

# ===== 分词 =====
jieba-rs = "0.7"
unicode-segmentation = "1"

# ===== 错误处理 =====
thiserror = "1"

# ===== 工具 =====
once_cell = "1"
regex = "1"

# ===== 文件系统（移动端沙盒路径）=====
dirs = "5"

[dev-dependencies]
flutter_rust_bridge_codegen = "2"
```

---

## 四、依赖版本锁定策略

```toml
# 根目录 Cargo.lock 提交到 Git
# 原因：AI 编程时锁定版本可避免编译失败

# 升级策略：
# 1. 安全补丁：dependabot 自动 PR
# 2. 功能升级：手动 cargo update -p <crate>，跑完全部测试后合并
# 3. Rust 版本：跟随 stable 通道，每 6 周评估一次
```

---

## 五、feature flags 使用指南

| 场景 | 启动命令 |
|------|---------|
| 本地开发（默认，无 Tantivy） | `cargo run` |
| 启用 Tantivy 搜索 | `cargo run --features search-tantivy` |
| CI 全量测试 | `cargo test --all-features` |
| 生产构建（最小体积） | `cargo build --release` |
| CLI 全功能（含 OCR） | `cargo build --release --features full` |

---

## 六、依赖来源速查

| 功能 | Crate | 来源文档 |
|------|-------|---------|
| HTTP Web | `axum` | 03, 06, 07 |
| 数据库 | `sqlx` | 04, 06, 23 |
| PDF 文字提取 | `pdf-extract` | 21, 22 |
| EPUB 解析 | `epub` + `scraper` | 34 |
| 中文分词 | `jieba-rs` | 05 |
| S3 存储 | `aws-sdk-s3` | 16 |
| Redis | `redis` | 17 |
| 搜索 | `tantivy` (可选) | 05 |
| 验证 | `validator` | 25 |
| 事件总线 | `tokio::sync::broadcast` | 37 |
| CLI | `clap` | 33 |
| 进度条 | `indicatif` | 33 |
| 测试 Mock | `mockall` | 19 |
| HTTP 测试 | `axum-test` | 19 |
