# 变更日志

本项目遵循 [Semantic Versioning](https://semver.org/lang/zh-CN/) 和 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。

> **当前状态**：活跃开发阶段（`0.0.x`）。API 尚未稳定，随时可能变更。
> 第一个功能完整的里程碑将发布为 `0.1.0`。

## [Unreleased]

> ⚠️ **历史记录说明（2026-12-31）**：以下条目保留当时变更原文；其中**被后续 ADR 取代的早期选型条目**不再代表当前技术决策或实施口径：主库现为 PostgreSQL 19（SQL 兼容下界 PG16+，`55` D-46；旧 PG 16 主库口径已过时）；密码哈希现为 Argon2id（`55` D-51；bcrypt 已废除）；搜索现行为 PG 原生 FTS 默认 / PGroonga 可选 / 第三方首选候选 SeekStorm 但 `external` 按 `55` D-63 暂缓（旧“SeekStorm 默认排除”已由 `55` D-62 修订；独立节点与自建 Tantivy 主线由 `55` D-28/D-30/D-32 修订、Tantivy 按 D-62 降为历史/备选；`external` 按 `55` D-63 暂缓）；Rust MSRV 以 `Cargo.toml` 现行值为准（现为 1.94，旧 1.91/Tantivy 0.27 前置口径已过时）。其余条目并非全部失效（如 D-24 文件规模双阈值、许可证等仍有效）；具体是否现行以 `55`、`60` v7.5、`78` 及当前代码/配置为准；历史原文不删除。

### Changed (architecture)
- **搜索档 1 降为回退**：CJK 以 1–2 字查询为主，`pg_trgm`（3-gram）无法为短查询用索引；
  取消独立节点时用 `pg_bigm` 2-gram 作正文兼底，`pg_trgm` 仅用于元数据/拉丁/无扩展场景（`55` §8.2）
- **SeekStorm 默认排除**：分词器为索引级（`index.rs:1315`）且仅提供词项级 n-gram，
  无法兑现字符级子串语义；仅在“写入侧逐字切分 + Phrase 查询”的降级模式下勉强可用，
  但需额外一台机器 + outbox 同步，性价比不成立（`60` §8.1）
- **单文件代码规模改为双阈值**（D-24 修订，细则见 `59-工程标准` §3）：业务源码 **>400 行告警、
  >800 行编译失败**（测试 600/1200，前端同源码）。告警以 `cargo:warning` 输出，硬上限由
  `build.rs` `exit(1)`；数字唯一来源 `scripts/file-size.policy`。
  理由：400 沿用 SwiftLint 默认告警线；800 ≈ 9–11k tokens 仍可一次读全；原「>400 一律失败」会诱发过度拆分。
- **行数告警/错误内联规范路径**：`build.rs` 与 `check-file-size.sh` 的输出直接带上
  `blueprints/00-总览/59-工程标准.md §3` 与 `scripts/file-size.policy`，读日志的 AI 无需猜规则在哪；
  并在 `59` §3.4 补上该日志约定与「增量构建可能不重放告警」的说明。
- **`src/handler/book_handler.rs`（524 行）拆分**为 `handler/book/{mod,dto,crud,upload,file}.rs`，
  路由引用同步改为 `handler::book::*`（无行为变更）
- **运行环境与资源预算落定**（`blueprints/10-架构/55-全局架构收敛决议.md` D-23 / §9）：应用节点
  **1 vCPU / 512 MB 独占**，主库 PG 16 在独立 VPS；节点禁止编译、禁止 Docker daemon、不跑
  PG/Redis/搜索。硬预算：上传 50 MiB、解析并发 1、bcrypt cost 10、PG 池 5、`MemoryMax=400M`
  + 1 GB swap。同步改写 `01`/`03`/`08` 中「512MB 待校准」的表述，`README`/`PROGRESS` 增补部署约束。
- **数据库主库定为 PostgreSQL 16**（`blueprints/10-架构/55-全局架构收敛决议.md` D-02/D-03）：
  开发/测试/生产统一 PG 方言，不维护 SQLite 并行实现。
  ⚠️ 当前代码仍为 SQLite 过渡态，迁移清单见 55-ADR §7（已列为本项目 P0）。
- 同步更新的口径：`03-技术架构.md`、`04-数据库设计.md`、`19-测试策略.md`、`50`、`README.md`、`PROGRESS.md`、`.env.example`

### Added
- **搜索阶段 1：归一化落地**（`60` §5 / Q-6 / Q-11）
  - `src/search/normalizer.rs`：固定管道 NFC → 半角假名→全角（显式表）→ 全角 ASCII→半角 → 空白折叠
    → Unicode 默认小写 → 再 NFC；`NORMALIZER_VERSION=nfc-v1`；`MAX_QUERY_CHARS=64`
  - `NormalizedText` 提供「输出字符 → NFC 字符下标」映射，供后续 chunk/高亮使用（契约 §4.3）
  - `src/tests/normalizer_test.rs`：**207 条 golden vectors**，含全角 ASCII 全区间、半角假名 56 项、
    浊音合成（`ｶﾞ`→`ガ`）、空白折叠、大小写、防 NFKC（`①`≠`1`、`㍑`≠`リットル`、`ﬁ`≠`fi`）、幂等与偏移
  - 依赖新增 `unicode-normalization 0.1`；`rust-version` 1.80 → **1.91**（Tantivy 0.27 前置）
- **`blueprints/30-搜索/60-搜索语义与后端契约.md`（v2）**：搜索语义一次性拍板并落地为可测契约——
  **承诺 A（全文本子串，拉丁同样子串）/ 索引 C（unigram+bigram）/ 排序 B（词项仅加权）**；
  定义 `SearchBackend` 只做召回（可续召、禁固定 Top-K）、ACL 一律由 PG 复核、正文落
  `document_chunks.content_nfc`、归一化全局 NFC + 受控日文假名折叠；附 Q-1–Q-12 验收断言。
  v2 修正：拉丁子串统一、chunk `overlap_chars=63`、删除墓碑与版本门控、
  `content_version`/`acl_version` 分离、outbox 不用 sequence 作水位线、scalar 偏移。
  解除 `54` D83 的搜索阻塞（`55` 新增 **D-25/D-26**）。
- **搜索部署定为独立节点 + 自建 Tantivy**（`55` D-26）：搜索独立于 App 与 PG，规格 1 vCPU / 512 MB；
  App↔搜索强制 HTTPS + 证书校验；实现选 Tantivy（MIT），**锁定 0.27.x / MSRV 1.91**；
  用内置 `NgramTokenizer(1,1)/(2,2)` + `Basic` 记录，不存原文/位置/词频，**索引内不含 ACL**；
  Groonga（LGPL）为备选，Manticore（仅 unigram + GPL-3.0）降级。
- **`60` v3 修订**：分页改为「枚举后全局排序」（禁提前停止）；多词按文档级 AND；
  全角 ASCII 折半角（修正 Q-6 与 §5 的矛盾）；补 chunk 区间与坐标映射；
  内存可行性改为实测验收表；补客户端认证（端口白名单 + 服务凭证/mTLS）。
- **`blueprints/00-总览/59-工程标准.md`**：把 ISO/IEC 25010、SwiftLint `file_length`、Linux 内核风格、
  Rust API Guidelines、Google Small CL、Clean Architecture、Flutter 官方架构收敛为项目自有规则
  （分层与依赖方向、代码组织、文件规模、函数复杂度、API/数据、测试、变更粒度、执行矩阵）
- **图书生命周期闭环**：`POST /api/v1/documents/upload`（multipart 流式落盘、魔数校验 PDF/EPUB、200 MiB 上限）+ `GET /api/v1/documents/:id/file`（单段 `Range` → `206`，供 PDF.js 直读/下载）
- **多租户隔离**：`documents.user_id` 迁移（`004`）、仓储层全方法强制 `user_id`、他人资源统一 404
- **架构收敛 ADR**：`blueprints/10-架构/55-全局架构收敛决议.md`（20 条决策，唯一事实源）
- 集成测试：上传/下载/Range、跨用户越权、`LIKE` 通配符转义等（测试总数 12 → 27）
- 前端：真实文件上传、带鉴权 Blob 阅读与下载、401 自动登出

### Changed
- 仓储实现重命名 `Pg*Repo` → `Sqlite*Repo`（命名与真实数据库一致）
- 错误响应收敛为单一出口：`{"error","type","status"}`；删除 `middleware/error.rs` 的 `ApiError` 双层包装
- JWT Claims 增加 `uid`/`iat`（隔离只认主键，不认用户名）
- 认证路由统一到 `/api/v1/auth/*`
- SQLite 连接统一开启 WAL / `foreign_keys` / `busy_timeout`
- 书籍列表与搜索排序改 `ORDER BY id DESC`（不再依赖混用的时间戳字符串）

### Fixed
- **Axum 0.7 路由参数语法**：`/api/v1/documents/{id}` → `:id`（原写法导致详情/更新/删除全部 404）
- **移除 `panic = "abort"`**：保证后续 PDF/EPUB 解析 panic 可被 `catch_unwind` 隔离，不会拖垮整个服务
- 蓝图协议硬伤：KOReader partial MD5（阶梯采样）、Readium Positions（`entryLength/1024`）、WebDAV Lua Table、OPDS Progression 顶层字段、Kobo/KOReader 路由前缀、增量游标 `since_version`、PDF 标注坐标 `toFixed(4)`

### Changed (deps)
- **Dependencies**: 升级所有已验证兼容的依赖至最新稳定版
  - Rust: tower-http 0.7, config 0.15, sqlx 0.9, bcrypt 0.19
  - Frontend: Tailwind CSS 4 (CSS-first config), Vite 8, lucide-react 1, ESLint 9
- Tailwind CSS 3 → 4: 删除 `tailwind.config.js`，改用 `@theme` CSS 指令
- ESLint 10 → 9: 降级以获得稳定的 typescript-eslint 兼容性

### Fixed (tooling)
- TypeScript 7 `baseUrl` 移除准备: tsconfig.json 提前适配
- 添加 `vite-env.d.ts` 类型声明文件

### Added
- SPDX 版权头批量添加/移除脚本 (`scripts/`)
- MIT + Apache-2.0 双许可证 (`LICENSE-MIT`, `LICENSE-APACHE`)
- Contributor License Agreement (`CLA.md`, 8 条款)
- 商业化说明 (`COMMERCIAL.md`, 6 种商业模式)
- 商标政策 (`TRADEMARK.md`)
- 安全漏洞上报流程 (`SECURITY.md`)
- GitHub Actions CI: 自动构建+测试+clippy+eslint (`.github/workflows/ci.yml`)
- GitHub Actions CLA 自动签署检查 (`.github/workflows/cla.yml`)
- GitHub Actions CodeQL 安全分析 (`.github/workflows/codeql.yml`)
- Dependabot 依赖自动更新 (`.github/dependabot.yml`)
- 归属声明 (`NOTICE`, Apache-2.0 要求)
- 版本规范文档 (`VERSIONING.md`)

## [0.0.1] — 2026-07-16

### Added
- Axum 服务器启动 + 健康检查端点 (`GET /health`)
- 用户认证: 注册/登录 + JWT HS256 + bcrypt cost=12
- JWT 鉴权中间件，保护 `/api/v1/*` 路由
- 16 个 AppError 变体（Unauthorized/Forbidden/InvalidInput/…）
- Book 领域实体 + 完整 CRUD API (`/api/v1/documents`)
- AuthService + BookService 业务编排层
- SQLite 数据库 + sqlx migrations (users / documents)
- Ports 模式: UserRepo/BookRepo trait + PgUserRepo/PgBookRepo 实现
- Rust 集成测试 12 个
- 默认用户种子数据 + `.env.example` 配置模板

### Frontend
- React 19 SPA: 首页/登录/注册/书架/书详情/搜索/设置
- AuthGuard 路由守卫（未登录自动跳转 /login）
- API 客户端封装 + Zod 运行时校验
- ESLint strict + ErrorBoundary

### Quality
- color-eyre 替代 anyhow（错误带行号）
- tracing-error ErrorLayer
- Clippy 分级 lint（deny unwrap/expect）
- `.cargo/config.toml` 中科大镜像

[Unreleased]: https://github.com/aaro-n/yunge/compare/v0.0.1...HEAD
[0.0.1]: https://github.com/aaro-n/yunge/releases/tag/v0.0.1
