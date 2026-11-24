# 变更日志

本项目遵循 [Semantic Versioning](https://semver.org/lang/zh-CN/) 和 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。

> **当前状态**：活跃开发阶段（`0.0.x`）。API 尚未稳定，随时可能变更。
> 第一个功能完整的里程碑将发布为 `0.1.0`。

## [Unreleased]

### Changed (architecture)
- **数据库主库定为 PostgreSQL 16**（`blueprints/55-全局架构收敛决议.md` D-02/D-03）：
  开发/测试/生产统一 PG 方言，不维护 SQLite 并行实现。
  ⚠️ 当前代码仍为 SQLite 过渡态，迁移清单见 55-ADR §7（已列为本项目 P0）。
- 同步更新的口径：`03-技术架构.md`、`04-数据库设计.md`、`19-测试策略.md`、`50`、`README.md`、`PROGRESS.md`、`.env.example`

### Added
- **图书生命周期闭环**：`POST /api/v1/documents/upload`（multipart 流式落盘、魔数校验 PDF/EPUB、200 MiB 上限）+ `GET /api/v1/documents/:id/file`（单段 `Range` → `206`，供 PDF.js 直读/下载）
- **多租户隔离**：`documents.user_id` 迁移（`004`）、仓储层全方法强制 `user_id`、他人资源统一 404
- **架构收敛 ADR**：`blueprints/55-全局架构收敛决议.md`（20 条决策，唯一事实源）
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
