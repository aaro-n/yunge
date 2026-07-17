# 变更日志

本项目遵循 [Semantic Versioning](https://semver.org/lang/zh-CN/) 和 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。

> **当前状态**：活跃开发阶段（`0.0.x`）。API 尚未稳定，随时可能变更。
> 第一个功能完整的里程碑将发布为 `0.1.0`。

## [Unreleased]

### Changed
- **Dependencies**: 升级所有已验证兼容的依赖至最新稳定版
  - Rust: tower-http 0.7, config 0.15, sqlx 0.9, bcrypt 0.19
  - Frontend: Tailwind CSS 4 (CSS-first config), Vite 8, lucide-react 1, ESLint 9
- Tailwind CSS 3 → 4: 删除 `tailwind.config.js`，改用 `@theme` CSS 指令
- ESLint 10 → 9: 降级以获得稳定的 typescript-eslint 兼容性

### Fixed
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
