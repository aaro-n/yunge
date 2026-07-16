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
- [x] `main.rs` — `AppState` 含 config + db + user_repo + book_repo
- [x] `tests/` — 12 个测试全绿

### Phase 2 — 书籍管理 API

- [x] `domain/book.rs` — `Book` 领域实体
- [x] `db/migrations/002_documents.sql` — `documents` 表（title/author/file_path/…）
- [x] `repository/book_repo.rs` — `BookRepo` trait（list/find_by_id/create/update/delete/search）
- [x] `repository/pg_book_repo.rs` — SQLite 实现 + 3 个单元测试
- [x] `handler/book_handler.rs` — 完整 CRUD + 搜索端点
  - `GET /api/v1/documents` — 分页列表
  - `GET /api/v1/documents/search?q=` — 搜索
  - `GET /api/v1/documents/{id}` — 详情
  - `POST /api/v1/documents` — 创建
  - `PUT /api/v1/documents/{id}` — 更新元数据
  - `DELETE /api/v1/documents/{id}` — 删除

### 前端骨架 — React SPA

- [x] `web/` — Vite 6 + React 19 + TypeScript 5.7 + Tailwind CSS 3
- [x] `web/src/shared/layout/` — Shell / Sidebar / Navbar 全局布局
- [x] `web/src/shared/ui/` — Button / Input / Card 基础组件
- [x] `web/src/features/auth/` — LoginPage / RegisterPage / AuthGuard / authStore (Zustand persist)
- [x] `web/src/features/home/` — HomePage 首页欢迎页
- [x] `web/src/api/client.ts` — fetch 封装 + token 注入 + 401 拦截
- [x] `web/src/styles/tokens.css` — Design Tokens 主题变量
- [x] `web/public/favicon.svg` — 书本图标

### 前端 Phase 2 — 完整功能页面 ★ NEW

- [x] `web/src/api/types.ts` — 共享 TypeScript 类型（Book/User/AuthResponse）
- [x] `web/src/api/queries/documents.ts` — 书籍 API 封装（CRUD + 搜索）
- [x] `web/src/api/queries/auth.ts` — 认证 API 封装（login/register/logout）
- [x] `web/src/features/library/` — LibraryPage / BookCard / BookGrid
  - 书籍网格展示（2-6 列响应式）
  - 添加书籍表单（书名/作者/格式）
  - 分页导航
- [x] `web/src/features/book-detail/BookDetailPage.tsx` — 书籍详情页
  - 封面 + 元数据展示 / 内联编辑 / 删除确认
- [x] `web/src/features/search/SearchPage.tsx` — 搜索页
  - 按书名/作者模糊搜索
- [x] `web/src/features/settings/SettingsPage.tsx` — 设置页
  - 账户信息 / 退出登录
- [x] `web/src/features/reader/ReaderPage.tsx` — 阅读器骨架（Phase 2 集成）
- [x] `web/vite.config.ts` — `/api` 代理配置
- [x] AuthGuard 保护所有需要登录的路由

### Phase 2 安全加固 — 审计修复 ★ NEW 2026-07-16

- [x] `util/errors.rs` — AppError 扩展至 16 变体（Unauthorized/Forbidden/InvalidInput/RateLimit/…）
- [x] `config/app_config.rs` — AppConfig 扩展（jwt_secret + bcrypt_cost）从环境变量加载
- [x] `util/jwt.rs` — 密钥从 AppConfig 传入，不再硬编码；新增 `jwt_error_message()` 精确错误映射
- [x] `middleware/auth.rs` — JWT 鉴权中间件（提取 Bearer Token → 验证 → 注入 Claims）
- [x] `service/auth_service.rs` — 重写：bcrypt cost=12 + `tokio::spawn_blocking` 防线程饥饿
- [x] `service/book_service.rs` — 新增 BookService 编排层（DTO 转换 + 输入验证）
- [x] `handler/auth_handler.rs` — 改为通过 AuthService 调用（不再直调 UserRepo）
- [x] `handler/book_handler.rs` — 改为通过 BookService 调用，响应使用 BookResponse DTO
- [x] `main.rs` — 公开路由免鉴权、受保护路由挂载 JWT 中间件

### 端口统一

- [x] `main.rs` — 生产模式：检测 `web/dist/` → 单端口 3000 托管前后端
- [x] `main.rs` — 开发模式：`web/dist/` 不存在 → 占位 HTML + API（配合 `npm run dev`）
- [x] `handler/health_handler.rs` — 浏览器访问返回 HTML 页面，API 调用返回 JSON

### 命名统一

- [x] 项目名 `book-server` → `yunge`（云阁）
- [x] `Cargo.toml` / 日志 / 数据库文件名 / JWT 密钥 全部统一

### 测试结果

- [x] `cargo test` — 12 passed, 0 failed
- [x] `npx vite build` — 286KB JS (gzip 90KB)
- [x] 端到端验证 — 注册 / 登录 / 添加书籍 / 列表 / 搜索 / 前端托管 全流程通过

---

## 🔲 待完成

### Phase 2（进行中）

| 模块 | 蓝图 | 说明 |
|------|------|------|
| ~~Book 实体~~ | `20-数据模型实现.md` | ✅ 已完成 |
| ~~书架 API~~ | `07-API接口定义.md` | ✅ `GET/POST/PUT/DELETE /api/v1/documents` |
| ~~前端书架页面~~ | `18-Web前端MVP方案.md` | ✅ LibraryPage + BookCard + BookGrid |
| ~~前端书详情~~ | `18-Web前端MVP方案.md` | ✅ BookDetailPage（查看/编辑/删除） |
| ~~前端搜索页~~ | `18-Web前端MVP方案.md` | ✅ SearchPage（标题/作者模糊搜索） |
| ~~前端设置页~~ | — | ✅ SettingsPage（账户/退出） |
| 密码加密 | `15-认证与安全.md` | `bcrypt` cost 升级（当前 4 → 12） |
| JWT 密钥 | `15-认证与安全.md` | `AppConfig` 读取密钥，不再硬编码 |
| 文件导入 | `14-导入CLI工具.md` | `POST /api/v1/books` 上传 EPUB/PDF |
| EPUB 解析 | `34-EPUB处理实现.md` | 提取元数据、目录、封面 |
| OPDS Feed | `12-OPDS扩展协议.md` | `GET /opds/v2/catalog` |
| PDF 阅读器 | `35-前端PDF集成.md` | `react-pdf` 集成到 ReaderPage |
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
| 源文件 (Rust) | 24 |
| 源文件 (TypeScript) | 19 |
| 依赖 crate | 14 |
| 测试 | 12 passed, 0 failed |
| 蓝图文档 | 54 |
| 参考代码 | 20 (Rust/TS) |
| 第三方参考项目 | 50+ (480MB, 已精简) |
