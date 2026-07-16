# 🏗️ 云阁 Yunge — 开发进度

> 更新时间: 2026-07-16
> 蓝图参考: `blueprints/52-MVP最小可运行计划.md`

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
- [x] `util/errors.rs` — `AppError` 枚举（Config / Internal / NotFound / Conflict）
- [x] `handler/health_handler.rs` — `GET /health`
- [x] `handler/page_handler.rs` — `GET /` 首页 HTML

### 阶段 2 — 数据库连接

- [x] `domain/user.rs` — `User` 实体（id, username, password_hash, role, created_at, updated_at）
- [x] `db/mod.rs` — `sqlx::SqlitePool` 初始化 + `sqlx::migrate!`
- [x] `db/migrations/001_init_schema.sql` — `users` 表（SQLite）
- [x] `repository/user_repo.rs` — `UserRepo` trait（Port）
- [x] `repository/pg_user_repo.rs` — SQLite 实现（Adapter）+ 2 个单元测试
- [x] `service/auth_service.rs` — `AuthService::register()`（预留）

### 阶段 3 — 完整 CRUD API

- [x] `handler/auth_handler.rs` — `POST /auth/register` + `POST /auth/login`
- [x] `util/jwt.rs` — JWT 签发与验证（HS256，24h 过期）
- [x] `middleware/error.rs` — `ApiError` 全局错误处理层
- [x] `main.rs` — `AppState` 含 config + db + user_repo + Phase 2 预留槽位
- [x] `tests/` — 9 个测试全绿

### 前端骨架 — React SPA

- [x] `web/` — Vite 6 + React 19 + TypeScript 5.7 + Tailwind CSS 3
- [x] `web/src/shared/layout/` — Shell / Sidebar / Navbar 全局布局
- [x] `web/src/shared/ui/` — Button / Input / Card 基础组件
- [x] `web/src/features/auth/` — LoginPage / RegisterPage / AuthGuard / authStore (Zustand persist)
- [x] `web/src/features/home/` — HomePage 首页欢迎页
- [x] `web/src/api/client.ts` — fetch 封装 + token 注入
- [x] `web/src/styles/tokens.css` — Design Tokens 主题变量
- [x] `web/public/favicon.svg` — 书本图标
- [x] 6 个 Phase 2 预留目录（reader/library/search/book-detail/annotation/settings）

### 端口统一

- [x] `main.rs` — 生产模式：检测 `web/dist/` → 单端口 3000 托管前后端
- [x] `main.rs` — 开发模式：`web/dist/` 不存在 → 占位 HTML + API（配合 `npm run dev`）
- [x] `handler/health_handler.rs` — 浏览器访问返回 HTML 页面，API 调用返回 JSON

### 命名统一

- [x] 项目名 `book-server` → `yunge`（云阁）
- [x] `Cargo.toml` / 日志 / 数据库文件名 / JWT 密钥 全部统一

### 测试结果

- [x] `cargo test` — 9 passed, 0 failed
- [x] `npx vite build` — 267KB JS (gzip 85KB)
- [x] 浏览器实测 — 注册 / 登录 / 首页 / 健康检查 全流程通过
- [x] 单端口 3000 — 前端 + API 全部正常

---

## 🔲 待完成

### Phase 2（下一个里程碑）

| 模块 | 蓝图 | 说明 |
|------|------|------|
| 密码加密 | `15-认证与安全.md` | `bcrypt` cost 升级（当前 4 → 12） |
| JWT 密钥 | `15-认证与安全.md` | `AppConfig` 读取密钥，不再硬编码 |
| Book 实体 | `20-数据模型实现.md` | 领域模型（Book/Series/Library/R2Locator） |
| 文件导入 | `14-导入CLI工具.md` | `POST /api/v1/books` 上传 EPUB/PDF |
| EPUB 解析 | `34-EPUB处理实现.md` | 提取元数据、目录、封面 |
| 书架 API | `07-API接口定义.md` | `GET /api/v1/books` 分页列表 |
| OPDS Feed | `12-OPDS扩展协议.md` | `GET /opds/v2/catalog` |
| 前端骨架 | `18-Web前端MVP方案.md` | Vite + React + shadcn/ui 书架页面 |
| Token 续期 | `31-APIKey管理.md` | refresh token 机制 |
| 缓存 | `17-缓存与安全策略.md` | 封面缩略图 Redis 缓存 |

### Phase 3

| 模块 | 蓝图 |
|------|------|
| PDF 处理 | `21-PDF处理实现.md` |
| 全文搜索 | `05-分词搜索方案.md`（jieba-rs + Tantivy） |
| CRDT 同步 | `42-CRDT冲突解决.md`（Automerge） |
| KOReader/Kobo 兼容 | `29-第三方阅读器兼容方案.md` |
| WebDAV | `32-WebDAV同步方案.md` |
| 标注体系 | `25-WebAnnotation验证方案.md` |
| S3 存储 | `16-S3存储方案.md` |
| Docker 部署 | `08-部署和配置.md` |

---

## 📊 统计

| 指标 | 数值 |
|------|------|
| 源文件 | 24 |
| 依赖 crate | 14 |
| 测试 | 9 passed, 0 failed |
| 蓝图文档 | 54 |
| 参考代码 | 20 (Rust/TS) |
| 第三方参考项目 | 50+ (480MB, 已精简) |
