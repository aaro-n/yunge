# 🏗️ 云阁 Yunge — 开发进度

> 更新时间: 2026-11-23
> 历史计划参考: `blueprints/52-MVP最小可运行计划.md`（未按当前代码状态重排，不是当前执行清单）
> **架构唯一事实源**: `blueprints/55-全局架构收敛决议.md`（与其余蓝图冲突时以此为准）
> 状态口径：此文记录代码已实现项；蓝图的“完成”只代表设计材料，不代表功能交付。

---

## 🗄️ 数据库口径（重要）

| 项 | 结论 |
| :--- | :--- |
| **主数据库** | **PostgreSQL 16**（开发 / 测试 / 生产同方言，`55-ADR` D-02/D-03） |
| **当前代码状态** | ⚠️ **仍为 SQLite 过渡态**（`sqlx` 未切 `postgres` feature，仓储类名仍 `Sqlite*Repo`） |
| **迁移清单** | `blueprints/55-全局架构收敛决议.md` §7（依赖 → 迁移脚本 → 仓储 → 测试 → 文档回写） |

> 新增代码、迁移脚本、查询与测试**一律按 PG 写**，不再新增 SQLite 分支。
> 迁移完成前，任何“已完成 PG”的表述都是不准确的。

---

## 📛 项目命名

**云阁 · Yunge** — 个人云端书库服务器。

| 字 | 含义 |
|----|------|
| **云** | 云端同步、随处可读、轻如浮云 |
| **阁** | 书阁、藏经阁、私人书房 |

两个字合起来，既有古典文人气息（藏书楼阁），又暗含"云端书房"的技术定位。英文品牌名 **Yunge**，与 GitHub 仓库 `aaro-n/yunge` 一致。

---

## ✅ 已完成

### 阶段 1 — Hello World

- [x] `main.rs` — Axum 服务器启动
- [x] `config/` — `AppConfig` + `ServerConfig`（PORT 环境变量）
- [x] `util/errors.rs` — `AppError` 枚举
- [x] `handler/health_handler.rs` — `GET /health`
- [x] `handler/page_handler.rs` — `GET /` 首页 HTML

### 阶段 2 — 数据库连接

- [x] `domain/user.rs` — `User` 实体
- [x] `db/mod.rs` — `sqlx::SqlitePool` 初始化 + `sqlx::migrate!`
- [x] `db/migrations/001_init_schema.sql` — `users` 表
- [x] `repository/user_repo.rs` — `UserRepo` trait（Port）
- [x] `repository/pg_user_repo.rs` — SQLite 实现（Adapter）+ 测试

### 阶段 3 — 认证 API

- [x] `handler/auth_handler.rs` — `POST /auth/register` + `POST /auth/login`
- [x] `util/jwt.rs` — JWT 签发与验证（HS256）
- [x] `middleware/error.rs` — `ApiError` 全局错误处理层

### Phase 2 — 安全加固

- [x] `util/errors.rs` — AppError 4 → 16 变体（Unauthorized/Forbidden/InvalidInput/RateLimit/…）
- [x] `config/app_config.rs` — jwt_secret + bcrypt_cost 从环境变量加载
- [x] `util/jwt.rs` — 密钥参数化 + `jwt_error_message()` 精确错误映射
- [x] `middleware/auth.rs` — JWT 鉴权中间件（Bearer Token → 验证 → 注入 Claims）
- [x] `service/auth_service.rs` — bcrypt cost=12 + `spawn_blocking` 防 Tokio 饥饿
- [x] `.env.example` — 配置模板（可提交 Git）
- [x] `db/migrations/003_seed_default_user.sql` — demo/demo1234 启动即用
- [x] `main.rs` — 公开路由 vs 受保护路由拆分 + `dotenvy` 加载

### Phase 2 — 书籍管理 API

- [x] `domain/book.rs` — `Book` 领域实体（含 `user_id`）
- [x] `db/migrations/002_documents.sql` — `documents` 表
- [x] `db/migrations/004_documents_user_id.sql` — 多租户隔离（历史数据回填首用户）
- [x] `repository/book_repo.rs` — `BookRepo` trait（所有方法强制 `user_id`）
- [x] `repository/sqlite_book_repo.rs` — SQLite 实现 + 4 个测试
- [x] `service/book_service.rs` — BookService 编排层（DTO 转换 + 输入验证）
- [x] `handler/book_handler.rs` — 通过 BookService 调用，BookResponse DTO 隔离
  - `GET /api/v1/documents` — 分页列表
  - `GET /api/v1/documents/search?q=` — 搜索
  - `GET /api/v1/documents/:id` — 详情
  - `POST /api/v1/documents` — 创建元数据
  - `POST /api/v1/documents/upload` — 实体文件上传（流式落盘 + 魔数校验 + 200MB 上限）
  - `GET /api/v1/documents/:id/file` — 阅读/下载（单段 Range → 206）
  - `PUT /api/v1/documents/:id` — 更新元数据
  - `DELETE /api/v1/documents/:id` — 删除

### 前端 — React SPA

- [x] Vite 6 + React 19 + TypeScript 5.7 + Tailwind CSS 3
- [x] 全局布局 Shell / Sidebar / Navbar
- [x] UI 组件 Button / Input / Card + Design Tokens
- [x] 认证：LoginPage / RegisterPage / AuthGuard / authStore（Zustand persist）
- [x] 首页 HomePage（AuthGuard 保护，未登录自动跳转 /login）
- [x] 书架 LibraryPage + BookCard + BookGrid（分页/真实文件上传/响应式网格）
- [x] 书详情 BookDetailPage（查看/编辑/删除/鉴权下载）
- [x] 搜索 SearchPage（SQLite 标题/作者 `LIKE` 搜索；不是正文全文搜索或 CJK 分词搜索）
- [x] 设置 SettingsPage（账户信息/退出登录）
- [x] 阅读器 ReaderPage（鉴权取 Blob → iframe 渲染 PDF；EPUB 引导下载）
- [x] SPA 生产模式路由回退修复
- [x] API 客户端 `client.ts`（ApiError 含 status/type + 401 自动登出 + blob/upload）

### 质量工具

- [x] `color-eyre` 替代 anyhow（错误带行号+变量+原因链）
- [x] `tracing-error` ErrorLayer（span 上下文追踪）
- [x] Clippy 分级 lint（deny unwrap/expect + warn suspicious/complexity/style）
- [x] ESLint strict（no-floating-promises / no-misused-promises）
- [x] Zod 运行时 API 响应校验（5 个 schema 覆盖所有 Book API）
- [x] ErrorBoundary 组件（崩溃时优雅降级，不白屏）
- [x] `deny.toml`（cargo-deny 依赖安全审计）
- [x] `.cargo/config.toml`（中科大稀疏索引，国内下载加速）

### 运维配置

- [x] `README.md` — 项目文档（快速开始/技术栈/项目结构/镜像配置）
- [x] `.env.example` — 配置模板（含默认账户说明）
- [x] 端口统一 — 生产单端口 3000 托管前后端
- [x] 命名统一 — `yunge`（云阁）

---

## 🔲 待完成

### 🔴 P0 — 数据库切换到 PostgreSQL 16（阻塞其余后端工作）

> 既然已定「以 PG 为主库开发」，**该迁移必须先做**：否则新增任何表/查询都会又写一遍
> SQLite 版本，和 55-ADR D-02/D-03 直接矛盾。

| 步骤 | 内容 |
|------|------|
| 1 | `Cargo.toml` 的 `sqlx` feature `sqlite` → `postgres`；新增 `docker-compose.yml`（PG 16） |
| 2 | 迁移脚本 `001`–`004` 改写为 PG 方言（`BIGSERIAL`/`JSONB`/`TIMESTAMPTZ`） |
| 3 | `src/db/mod.rs` 换 `PgPoolOptions`；`AppState.db` 类型改 `PgPool` |
| 4 | 仓储 `sqlite_*_repo.rs` → `pg_*_repo.rs`；`?` → `$n`；`last_insert_rowid()` → `RETURNING id` |
| 5 | 测试改 `testcontainers-rs`；CI 加 `postgres:16` 服务 |
| 6 | 文档回写（README / PROGRESS / `04` / `19` / `50` 去过渡态注记） |

完整清单：`blueprints/55-全局架构收敛决议.md` §7

### Phase 2（剩余）

| 模块 | 蓝图 |
|------|------|
| EPUB 元数据解析 | `34-EPUB处理实现.md` |
| OPDS Feed | `12-OPDS扩展协议.md` |
| PDF 阅读器（react-pdf + 标注） | `35-前端PDF集成.md` |
| Token 续期 / API Key | `31-APIKey管理.md` |
| 封面缩略图缓存 | `17-缓存与安全策略.md` |

### Phase 3

| 模块 | 蓝图 |
|------|------|
| PDF 文字提取 | `21-PDF处理实现.md` |
| 正文全文/CJK 搜索（后端与 tokenizer 待 ADR/PoC） | `05-分词搜索方案.md` |
| W3C Web Annotation 标注 | `25-WebAnnotation验证方案.md` |
| CRDT 同步（Automerge） | `42-CRDT冲突解决.md` |
| KOReader/Kobo 兼容 | `29-第三方阅读器兼容方案.md` |
| WebDAV | `32-WebDAV同步方案.md` |
| S3 存储 | `16-S3存储方案.md` |
| Docker 部署 | `08-部署和配置.md` |
| Cargo Workspace 5 crate（远期可选） | `51-模块化切割方案.md` |

---

## 📊 统计

| 指标 | 数值 |
|------|------|
| 源文件 (Rust) | 27 |
| 源文件 (TypeScript) | 20 |
| 依赖 crate (Rust) | 17 |
| 依赖包 (npm) | 14 |
| 测试 | 27 passed, 0 failed |
| 蓝图文档 | 55（含 1 份架构收敛 ADR） |
| 质量工具 | 6 (color-eyre/tracing-error/clippy/ESLint/Zod/ErrorBoundary) |
