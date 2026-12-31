# 🏗️ 云阁 Yunge — 开发进度

> 更新时间: 2026-12-31
> 历史计划参考: `blueprints/00-总览/52-MVP最小可运行计划.md`（未按当前代码状态重排，不是当前执行清单）
> **当前执行权威**: `blueprints/00-总览/78-2027春节开发计划与现行口径.md`（春节 **Windows 基础客户端 + 服务端 API P0；服务端不要求网页；Web 可选/最好有，不进 P0 验收**）；`26`/`76` 为历史
> **架构唯一事实源**: `blueprints/10-架构/55-全局架构收敛决议.md`（含 2026-12-29 §1A、2026-12-30 §1B–§1G 与 2026-12-31 §1H；与其余蓝图冲突时以此为准）
> **协作入口**: 根目录 `AGENTS.md`（硬红线）+ `CURRENT.md`（当前任务单）
> ⚠️ **Greenfield 声明（`55` D-54）**：当前 `src/`、`web/` 为旧实现，已全部废弃；下文“当前代码状态”均只作历史记录，新实现按 `79` 从空白重建。
> 状态口径：任务状态统一使用 `78` §2 的状态词（NOT STARTED / IN PROGRESS / IMPLEMENTED / TESTED / VERIFIED / BLOCKED / DEFERRED）；研究与文档推进另标 RESEARCHED（调研完成）/ DECIDED（已批准决策）/ DOCUMENTED（文档已同步），三者不等于实施、测试或验证完成。下文旧实现记录均为历史，不代表新基线已交付；蓝图的“完成”只代表设计材料。

---

## 📌 现行状态摘要（2026-12-30）

- **当前阶段**：Greenfield 重建前准备期（免费准备期至 1/15，`78` §5）。
- **已完成实际功能**：新基线尚未实现（无新 `src/base/`、`src/api/`、`src/features/` 功能）；旧 `src/`、`web/` 已按 `55` D-54 全部废弃，只作历史。
- **已通过测试**：新实现无；旧实现测试结果为历史记录（数量记载不一致：README 27 / PROGRESS 43 / 2026-12-29 旧 CURRENT 记录 57），不作交付证据。
- **真实环境验证**：本文件未记录任何新基线的 PG19 baseline 或四项探针验证结果（相关前置见 `78` §5）；不把未记录推断为已完成。
- **当前阻塞**：本文件未记录已确认阻塞；不代表不存在，需按 `CURRENT.md` 与 `78` §5 核对前置条件。
- **下一步**：按 `CURRENT.md` 任务单推进（任务 2 为 P0 前置，任务 3 为免费准备期；优先级以任务单为准）；文档研究完成不等于实现/验证完成。
- **状态用词**：按 `78` §2 的统一状态口径（NOT STARTED / IN PROGRESS / IMPLEMENTED / TESTED / VERIFIED / BLOCKED / DEFERRED）。

---

## 📅 2026-12-31 更新（文档与决策推进，非代码）

### 文件保护与修改授权制度独立化（`55` §1H）

- **D-67**（DECIDED / DOCUMENTED，2026-12-31）：文件保护与修改授权制度独立为 `blueprints/00-总览/文件保护与修改授权规范.md`（P0，唯一完整权威来源）；取代 D-66 中“完整清单归 `79` §5”与“不创建新治理文件/目录”两处指路，D-66 其他内容继续有效、原文保留；`79` §5 保留为指针；同步 `55` §1H、`AGENTS.md`、`77`、`02`、`90`。本记录不改变物理权限现状。

---

## 📅 2026-12-30 更新（文档与决策推进，非代码）

> 以下均未改动旧代码/迁移；旧 `src/`、`web/` 按 `55` D-54 已废弃，新基线（PG19 baseline / 新服务端基座）仍未实现。

### 评审收敛与决策（`55` §1B–§1G）

- **D-56**（DECIDED / DOCUMENTED，实现 NOT_STARTED）：PDF 高亮定位契约 `rects[]` 多矩形（PDF 用户空间、0..1、4 位小数、旋转不烘焙、P0 单页跨页拆分）；同步 `04` §4A、`23`、`24`、`25`、`78` §4、`07`、参考代码 #36。
- **D-57**（DECIDED / DOCUMENTED，实现 NOT_STARTED）：JWT 生命周期 `token_version`/`is_active` 每请求 PK 校验、首个管理员仅空库可注册、`Argon2id` 独立 `Semaphore` 并发闸门；同步 `15`、`07` §7、`04` users DDL、`23`、`78` §4，参考代码 #37 转正为已采纳（代码仍未接入）。
- **D-58**（DECIDED / DOCUMENTED，实现 NOT_STARTED）：Flutter 客户端本地库统一 SQLite + Drift（`schemaVersion=1`，本地库为可重建缓存）；同步 `11` §三、`78` 现行口径表。
- **D-59**（DECIDED / DOCUMENTED，实现 NOT_STARTED）：S3 `inbox/` 由服务端定时任务清理（TTL 可配置，不使用 S3 Lifecycle）；同步 `16` S-1/S-4/S-5，不改 D-38/D-50 对象布局。
- **D-65**（DECIDED / DOCUMENTED，实现 NOT_STARTED）：Axum Greenfield 口径澄清——新代码直接 Axum 0.8（`{id}` / `{*rest}`），旧 `src/`、`web/` 不做 0.7→0.8 升级；D-20/D-42 过渡条款失效；同步 `78` §3、`90` §4.5/§9。
- **D-66**（DECIDED / DOCUMENTED）：文件保护与修改授权统一，唯一完整清单归 `79` §5；D-36 旧指路由 D-66 取代（原文保留）；同步 `AGENTS.md`、`02`、`77`、`78`、`90`、`79`。Zed/GitHub 物理权限未配置/未验证。

### 缓存架构研究（仅 RESEARCHED，不实施）

- 讨论史 `95/85`、调研 `95/86`、长期蓝图研究稿 `10/87`、21 项待选择 `10/88`；`78` §4B 加预留口、`16`/`17` 加注。
- 参考项目 `reference/projects/README.md` §十一登记 15 个 `cache-*`；`reference-code` #38-40（REFERENCE_ONLY，未编译/未接入/不引入依赖）。
- 维护者确认缓存键前缀 `yunge:`；**缓存架构仍不写 `55`、不实施、不改计划，维护者确认前不得实施**（`78` §4B）。
- 扩展研究（数据复用/HTTP 其他协议/同步边界）：并入 `95/85` §4A、`95/86` §10–§11、`10/87` §19、`10/88` §9；`reference/projects/README.md` §十二 7 个目录、`reference-code` #41-42（均仅研究，不写 `55`/不改 `78`；不再保留 `research/` 目录）。

### S3 存储审查与搜索审查（DOCUMENTED，未改代码/迁移）

- S3 存储架构审查：新增 `blueprints/20-数据库与存储/17-S3存储架构审查与改进方案.md`，修订 `16`/`07`/`04`/`55` §1C/`15`/`14`/`README`（功能矩阵、逐项差异、上传意图与 GC、待选择登记）；未改代码/迁移、未提交。
- 维护者授权拍板 **D-60**（`upload_intents` 纳入 P0 baseline，修订 D-48）与 **D-61**（P0 支持 Multipart 上传）；已同步 `04`/`16`/`07`/`14`/`15`/`17`/`55` §1D；仍未改代码/迁移。
- 搜索文档审查与 SeekStorm 首选候选对齐：**D-62**（SeekStorm 第三方首选候选、PoC 准入、P0/P1 不变），`60` v7.4（通用契约与 Tantivy 适配层分离）、`71`/`72`/`73`/`89`、README/reference 及现行文档；本地 `reference/seacher/SeekStorm` 固定 v5.4.0（ignored）；SeekStorm PoC 未执行、P0/P1 范围未变。
- 同日补成熟搜索项目对照（Tantivy/Meilisearch/Typesense/Groonga/Manticore/Bleve，本地快照）并写入 `89` §3.6/§3.6.1；维护者拍板 **D-63**（`external` 暂缓启用，维持 `60` S-6/S-12，不另立有界候选合同，不启动 SeekStorm PoC/实现）与 **D-64**（`tokens.jsonl` 不进入正式内容包，只固定 `analyzer_id`/`analyzer_version`/`analyzer_data_version`/`normalizer_version`）；已同步 `60` v7.5/`72` v0.4/`73` v0.8/`71` 头部/`89`/README；未改代码/迁移、未执行 PoC、P0/P1 范围未变。

### 文档修复与协作机制（DOCUMENTED，未改代码/迁移）

- Rust MSRV：`Cargo.toml` `rust-version` 由 1.91 上调至 1.94（保留 SQLx 0.9 与现有 features；`Cargo.lock` 未改动）；README 口径同步。仅字段修改，未执行完整构建/测试，不等同于 PostgreSQL 19 兼容性探针完成。
- 文档修复（职责边界/复杂度止损/成熟项目调查/参考规则/进度状态/跨 AI 交接）：修改 `AGENTS.md`、`77`、`02`、`79`、`78`、`90`、`README.md`、`PROGRESS.md`、`blueprints/README.md`、`reference/README.md`、`reference/projects/README.md`、`reference/reference-code/README.md`；`55` 增补 D-65/D-66。
- 验证：`git diff --check` 通过；未执行 Rust 构建/测试；本次所有改动未提交、未推送。
- 外部讨论稿归档入口：`blueprints/99-归档/2026-12-30-外部讨论稿/`（只读）。

### 协作规则与状态单修复（本轮，文档）

- 拆分职责：`AGENTS.md` 改为简短硬规则入口；`CURRENT.md` 改为当前阶段/任务/状态/决策/验收/阻塞/下一步/以后再说；长历史迁入本文件；`77` 补充三方交接、执行证据字段与进度审查纪律。
- 验证：`git diff --check` 通过；未提交、未推送；无代码/依赖/迁移变更。

---

## 📅 2026-12-29 更新（文档收敛，非代码）

- 12 月六块讨论已整理归档：`blueprints/99-归档/2026-12-29-春节前集中讨论/`（A 春节计划 / B 开发者背景 / C 架构收敛史 / D 搜索分词 / E S3 v5 / F 基座门禁）。
- 新增 `00/78` 执行权威、根 `AGENTS.md`/`CURRENT.md`；`55` 新增 §1A D-34～D-40；`01/02/16/26` 与索引已同步。
- 代码状态未变：仍为 SQLite 过渡态，**PG baseline 迁移（`55` §7）仍是 P0 前置**。
- 已拍板（2026-12-29，`55` D-41~D-50）：① 错误体一次改为 RFC 9457；② Axum 0.7 → 0.8 单独任务升级；③ Windows 客户端 = **Flutter + pdfrx + PDFium 自研**（春节 P0）；④ 春节范围 = **Windows 基础客户端 + 服务端 API P0；服务端不要求网页；Web 可选/最好有（不进 P0 验收，见 D-55）**；⑤ PG 基线改 **PostgreSQL 19**；⑥ P0 baseline 只含 users/documents/progressions/bookmarks/highlights。
- 同日补充拍板（`55` D-51~D-55）：Argon2id（D-51）；环境变量唯一契约 `YUNGE_*`/`YG_*`（D-52）；单 Cargo 包多 binary `yunge-server`/`yunge` 与 CLI 落位（D-53）；旧 `src/`、`web/` 按 D-54 全部废弃（Greenfield 重建）；春节交付校准为服务端 API 必须、Web 可选（D-55）。
- 同日历史文档重排：`15/17/03/06/39/47/49/51/38/08/02/09/37/48/19` 等旧正文/示例标历史；旧代码按 `55` D-54 全部废弃、仅作历史记录（`cargo test` 57 项为旧结果）。
- 上游参考同步：`reference/projects/README.md` §十 新增 8 个固定版本部分同步（pdfrx/zotero-reader/pdfjs/pgroonga/icu4x/drift/kavita-upstream/immich-mobile）；`reference-code` 新增 #36/#37（REFERENCE_ONLY；2026-12-30 已转正为已采纳 D-56/D-57，代码仍未接入）。
- 后续修订注：上述 `2026-12-29` 记录中的“Axum 0.7 → 0.8 单独任务升级”与“P0 baseline 只含 users/documents/progressions/bookmarks/highlights”已分别由 `55` D-65（新代码直接 0.8、旧代码不升级）与 D-60（baseline 增补 `upload_intents`）更新；原记录保留作历史。

---

## 🗄️ 数据库口径（重要）

| 项 | 结论 |
| :--- | :--- |
| **主数据库** | **PostgreSQL 19**（SQL 兼容 PG16+ 通用子集，不写版本分支；`55` D-02/D-03/D-46） |
| **当前代码状态** | ⚠️ **旧代码（已按 `55` D-54 全部废弃）仍为 SQLite 过渡态**（`sqlx` 未切 `postgres` feature，仓储类名仍 `Sqlite*Repo`）；新实现按 `79` 从空白重建，将直接建立全新 PG baseline，**不迁移 SQLite 数据** |
| **迁移清单** | `blueprints/10-架构/55-全局架构收敛决议.md` §7（P0 001–004；P1 另建内容/搜索表） |

> 新增代码、迁移脚本、查询与测试**一律按 PG 写**，不再新增 SQLite 分支。
> 迁移完成前，任何“已完成 PG”的表述都是不准确的。
>
> **内容包（`55` D-33/D-50，P1 设计、代码未实现）**：P0 只上传原始 PDF；P1 私有 S3 不可变内容包是规范提取内容源；PG 管 metadata/ACL/active version，`document_chunks` 是可重建查询投影。搜索后端（第三方 `external` 按 `55` D-63 暂缓；Tantivy 为历史/备选）与客户端本地 SQLite 将从同一包独立导入；outbox 只传 package ref/version/checksum，不传正文。

---

## 🖥️ 运行环境与资源预算（已确认 2026-11-27）

> 唯一事实源：`blueprints/10-架构/55-全局架构收敛决议.md` §0.2 / D-23 / §9。本节只记结论与待办。

| 项 | 结论 |
| :--- | :--- |
| **应用节点** | 1 vCPU / **512 MB**，由本项目独占 |
| **主库位置** | PostgreSQL 19，**独立 VPS**（不占应用节点内存；SQL 兼容 PG16+） |
| **构建** | 只在 CI / 开发机；节点只接收 musl 静态二进制与 `web/dist`（节点上编译必 OOM） |
| **容器** | 应用节点**不用 Docker**（daemon 常驻 ~100 MB），systemd 直接运行 |
| **内存护栏** | `MemoryHigh=320M` / `MemoryMax=400M` + 1 GB swap |
| **搜索（P1/P2）** | 默认 PG `native`、PGroonga 可选；`external`/第三方搜索暂缓（`55` D-62/D-63）；若启用第三方节点为独立 **1 vCPU / 512 MB**（与 App、PG 分离），App↔搜索必须 **HTTPS + 证书校验**（`55` D-26/D-28） |

**尚不符约束、必须收敛的项**（`55` §9.2 / §9.5）：

- [ ] 上传限额口径：应用节点处理 50 MiB（D-23）；P1 内容包 64 MiB（D-32）；P0 只上传原始 PDF（D-50），不将旧 200 MiB 作为目标值
- [ ] 文本解析加 **`Semaphore(1)`** 并发闸门
- [ ] 生产 `.env` 设高熵 `YUNGE_JWT_SECRET` 与 `YUNGE_ARGON2_*`（`55` D-51/D-52）
- [ ] PG 池参数（5 / min 1 / acquire 5s）与 `statement_timeout=5s`
- [ ] 反例检查：**不得**对 `/:id/file` 启用传输压缩（与 Range/206 冲突）

---

## 📛 项目命名

**云阁 · Yunge** — 个人云端书库服务器。

| 字 | 含义 |
|----|------|
| **云** | 云端同步、随处可读、轻如浮云 |
| **阁** | 书阁、藏经阁、私人书房 |

两个字合起来，既有古典文人气息（藏书楼阁），又暗含"云端书房"的技术定位。英文品牌名 **Yunge**，与 GitHub 仓库 `aaro-n/yunge` 一致。

---

## ✅ 已完成（旧实现历史记录，`55` D-54 已全部废弃）

> 以下均为废弃旧代码的历史实现记录，不代表新基线已交付；新实现重建后按 `78` 状态口径重新登记。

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
- [x] `config/app_config.rs` — jwt_secret + `YUNGE_ARGON2_*` 参数从环境变量加载（`55` D-51/D-52；`YUNGE_BCRYPT_COST` 已移除，`YUNGE_DATA_DIR` 仍为 SQLite 过渡）
- [x] `util/jwt.rs` — 密钥参数化 + `jwt_error_message()` 精确错误映射
- [x] `middleware/auth.rs` — JWT 鉴权中间件（Bearer Token → 验证 → 注入 Claims）
- [x] `service/auth_service.rs` — Argon2id（`argon2 0.6`）+ `spawn_blocking`；bcrypt 已移除（`55` D-51）
- [x] `.env.example` — 配置模板（可提交 Git）
- [x] `db/migrations/003_seed_default_user.sql` — demo/demo1234（⚠️ 仅 SQLite 过渡/本地开发；PG P0 baseline 不创建，开发/测试需显式脚本）
- [x] `main.rs` — 公开路由 vs 受保护路由拆分 + `dotenvy` 加载

### Phase 2 — 书籍管理 API

- [x] `domain/book.rs` — `Book` 领域实体（含 `user_id`）
- [x] `db/migrations/002_documents.sql` — `documents` 表
- [x] `db/migrations/004_documents_user_id.sql` — 多租户隔离（历史数据回填首用户）
- [x] `repository/book_repo.rs` — `BookRepo` trait（所有方法强制 `user_id`）
- [x] `repository/sqlite_book_repo.rs` — SQLite 实现 + 4 个测试
- [x] `service/book_service.rs` — BookService 编排层（DTO 转换 + 输入验证）
- [x] `handler/book/{dto,crud,upload,file}.rs` — 按关注点拆分（D-24，原 524 行单文件），通过 BookService 调用，BookResponse DTO 隔离
  - `GET /api/v1/documents` — 分页列表
  - `GET /api/v1/documents/search?q=` — 搜索
  - `GET /api/v1/documents/:id` — 详情
  - `POST /api/v1/documents` — 创建元数据
  - `POST /api/v1/documents/upload` — 实体文件上传（历史实现：流式落盘 + 魔数校验 + 200MB 上限；P0 目标改为 S3 `inbox/` 预签名直传，见 `16` S-4）
  - `GET /api/v1/documents/:id/file` — 阅读/下载（单段 Range → 206）
  - `PUT /api/v1/documents/:id` — 更新元数据
  - `DELETE /api/v1/documents/:id` — 删除

### 前端 — React SPA

- [x] Vite 8 + React 19 + TypeScript 5.7 + Tailwind CSS 4（以 `web/package.json` 为准）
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

### 搜索 — 设计已定，待实现

- [x] `src/search/normalizer.rs` — 对齐 `60` §5：NFC → 半角假名→全角 → 全角 ASCII→半角 → Unicode 空白折叠 → 小写 → 再 NFC（不做 NFKC；零宽字符保留）
- [x] `NormalizedText` 偏移映射（输出字符 → NFC scalar 下标）；`NORMALIZER_VERSION = nfc-v1`
- [x] `src/tests/normalizer_test.rs` — **207 条 golden vectors**：NFC 等价、全角 ASCII、半角假名、浊音合成、空白、大小写、防 NFKC、幂等、偏移
- [x] `Cargo.toml` `rust-version` 1.80 → **1.91**（Tantivy 0.27 前置；external 仍为可选增强）〔历史记录；现行 MSRV 1.94，Tantivy 为历史/备选，搜索口径见 `55` D-62/D-63、`60` v7.5〕
- [x] `blueprints/30-搜索/71-搜索实施决议.md` — 2026-11-30 收口 41 项搜索决策（资源、PGroonga 可选、客户端处理、原生 FTS、归一化、external/Web 边界）
- [x] `blueprints/30-搜索/72-内容与导入协议.md` / `73-搜索一致性与迁移协议.md` — R2 拆分骨架（S-E）；71 冻结为决策史
- [x] **R2-01**：chunk 唯一约束 `UNIQUE(document_id, content_version, chunk_no)` + `documents.active_content_version`
- [x] **S-A**：删除 `pgroonga_supplement`，实例级 `native` / `pgroonga_full` / `external`
- [x] **S-D**：分页改 `offset/limit`，取消 keyset、`search_generation` 与 HMAC 游标
- [x] **R2-02**：staging 内容版本 + 分批写入（≤100 条且 ≤1 MiB/批）+ 短事务切换；`import_jobs` 增 `staging_content_version` / `written_chunks` / `total_chunks` / `content_sha256`
- [x] `60` 升 **v7**；`04` 当前搜索 baseline 同步三模式、`active_content_version`、staging 字段
- [ ] **P0：PG baseline 迁移** — 新 `001`–`004`（users/documents/progressions+bookmarks+highlights/索引，按 `55` §7.2 / D-48），SQLite 数据全部丢弃；内容包/搜索表属 P1
- [ ] `document_chunks`：`content_nfc` + `content_norm` 双列、`content_tsv` 生成列、`search_backend`/`ts_config`、`locator JSONB`；`chunk_id` 统一 `i64`；`char_start/end` 半开 + CHECK
- [ ] `documents`：`title_norm`/`author_norm`、`search_analyzer_version`/`analyzer_fingerprint`、`content_updated_at`、`active_content_version`
- [ ] （P1）客户端 CLI 生成版本化中立内容包：BagIt + Readium、`data/publication.json`、`content.txt`、`chunks.jsonl`、pipeline versions/checksums；私有 S3 immutable 保存，原始大文件单独暂存
- [ ] （P1）PG 导入器校验包并重算 `content_norm`，分批写入 staging `document_chunks` projection；短事务绑定 package ref / `active_content_version` 并写 package-reference outbox；P0 原始 PDF 上传不受影响
- [ ] 外部 Tantivy connector 只消费 package ref，按授权从 S3/包 API 导入并回报 task；禁止从 PG 批量同步正文。客户端 SQLite 从同一包导入；这三条链路当前均未实现〔历史设计；现行 `external` 按 `55` D-63 暂缓，第三方首选候选为 SeekStorm〕
- [ ] 索引迁移：实例 `desired_mode` / `active_mode` / `migration_state` + 单书 `index_state`；逐书验证后切换（无 supplement）
- [ ] 原生 FTS：按 `ts_config` 分组、`plainto_tsquery`（关键词 AND）、GIN、`documents` 驱动 + `LATERAL` 每书取 1 chunk
- [ ] 分页：`offset/limit`（默认 20、上限 50、`offset` ≤10,000）、`has_more` / `next_offset`、`partial_reasons` / `failed_count`（S-D）
- [ ] 搜索 API：单端点合并元数据/正文、`search-config`、`partial`/`truncated`/`no_searchable_terms`；纯零宽查询 `400 query_empty`
- [ ] 语言：脚本统计 + `whatlang`、手动优先、`mixed`、ISO→`pg_ts_config` 映射
- [ ] PGroonga：用户安装后按 `71` U-2 做契约 PoC；检测 available/installed/index_ready；启用即全库切换；默认不安装
- [ ] S3：`content.txt.zst` / `chunks.jsonl.zst`、复制后 SHA-256、孤儿清理、删除 tombstone/异步任务
- [ ] PG 参数：`autovacuum_max_workers=1`、`max_parallel_maintenance_workers=0`、`maintenance_work_mem≤32 MB`、PgBouncer、语句超时
- [ ] 测试：NFC 属性/模糊测试、chunk overlap 64 字窗口、ACL、分页、导入重试、分析器版本重建、复合外键、DR
- [ ] **Phase 2（S-B）**：客户端 SQLite FTS5 本地索引、离线优先、`chunks.jsonl` 可重建性
- [ ] external（Tantivy/Groonga）：可选增强，MVP 不实现；启用前跑 N1–N7〔历史口径；现行 `external` 按 `55` D-63 暂缓，第三方首选候选 SeekStorm；Tantivy/Groonga 为历史/备选〕

### 质量工具

- [x] `color-eyre` 替代 anyhow（错误带行号+变量+原因链）
- [x] `tracing-error` ErrorLayer（span 上下文追踪）
- [x] Clippy 分级 lint（deny unwrap/expect + warn suspicious/complexity/style）
- [x] ESLint strict（no-floating-promises / no-misused-promises）
- [x] Zod 运行时 API 响应校验（5 个 schema 覆盖所有 Book API）
- [x] ErrorBoundary 组件（崩溃时优雅降级，不白屏）
- [x] `deny.toml`（cargo-deny 依赖安全审计）
- [x] `build.rs` + `scripts/check-file-size.sh` — 单文件 **>400 行告警、>800 行编译失败**（测试 600/1200，D-24）
- [x] `blueprints/00-总览/59-工程标准.md` — 分层/组织/文件规模/函数/API/测试/变更粒度统一规范
- [x] `.cargo/config.toml`（中科大稀疏索引，国内下载加速）

### 运维配置

- [x] `README.md` — 项目文档（快速开始/技术栈/项目结构/镜像配置）
- [x] `.env.example` — 配置模板（含默认账户说明）
- [x] 端口统一 — 生产单端口 3000 托管前后端
- [x] 命名统一 — `yunge`（云阁）

---

## 🔲 待完成

### 🔴 P0 — 数据库切换到 PostgreSQL 19（阻塞其余后端工作）

> 既然已定「以 PG 为主库开发」，**该迁移必须先做**：否则新增任何表/查询都会又写一遍
> SQLite 版本，和 55-ADR D-02/D-03/D-46 矛盾。

| 步骤 | 内容 |
|------|------|
| 1 | `Cargo.toml` 的 `sqlx` feature `sqlite` → `postgres`；新增 `docker-compose.yml`（PostgreSQL 19 本地开发） |
| 2 | 建立全新 PG baseline `001`–`004`（users / documents / progressions+bookmarks+highlights / 索引；按 `55` §7.2 / D-48）；SQLite 数据全部丢弃，不迁移；内容包/搜索表属 P1 |
| 3 | `src/db/mod.rs` 换 `PgPoolOptions`；`AppState.db` 类型改 `PgPool` |
| 4 | 仓储 `sqlite_*_repo.rs` → `pg_*_repo.rs`；`?` → `$n`；`last_insert_rowid()` → `RETURNING id` |
| 5 | 测试改 `testcontainers-rs`；CI 加 `postgres:19` 服务（PG16 仅兼容 smoke） |
| 6 | 文档回写（README / PROGRESS / `04` / `19` / `50` 去过渡态注记） |

完整清单：`blueprints/10-架构/55-全局架构收敛决议.md` §7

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
| 正文搜索 | 默认 PG 原生 FTS（`native`）；PGroonga 可选（用户自装，`pgroonga_full`）；第三方 `external` 按 `55` D-63 暂缓启用，第三方首选候选 SeekStorm；客户端 CLI 做提取/归一化/chunk；PG 为正文/ACL 权威。实现清单见“搜索 — 设计已定，待实现” | `55` D-32/D-62/D-63、`60` v7.5、`71-搜索实施决议.md`、`89` |
| W3C Web Annotation 标注 | `25-WebAnnotation验证方案.md` |
| CRDT 同步（Automerge） | `42-CRDT冲突解决.md` |
| KOReader/Kobo 兼容 | `29-第三方阅读器兼容方案.md` |
| WebDAV | `32-WebDAV同步方案.md` |
| S3 存储 | `16-S3存储方案.md` |
| Docker 部署 | `08-部署和配置.md` |
| Cargo Workspace 5 crate（远期可选） | `51-模块化切割方案.md` |

---

## 📊 统计（旧实现历史统计，非新基线验证）

| 指标 | 数值 |
|------|------|
| 源文件 (Rust) | 37（`src/` 36 + `build.rs` 1） |
| 源文件 (TypeScript) | 28 |
| 依赖 crate (Rust) | 17 |
| 依赖包 (npm) | 14 |
| 测试 | 旧实现历史记录 43 passed（与 README 27 / 旧 CURRENT 记录 57 不一致；均非新基线验证） |
| 蓝图文档 | 61（含 1 份架构收敛 ADR、1 份工程标准、1 份搜索契约、1 份搜索实施决议） |
| 质量工具 | 9（color-eyre / tracing-error / clippy / ESLint / Zod / ErrorBoundary / build.rs 行数检查 / cargo-deny / check-file-size.sh） |
