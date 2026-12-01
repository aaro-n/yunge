# MVP 最小可运行计划 — 先跑起来

> **定位**：在 51 份设计文档的基础上，制定一份「先跑起来」的最小代码计划。只写能编译、能运行、能证明架构正确的代码，其余全部留好扩展槽。
> **原则**：每行代码都要有存在的理由，每省略一行代码都要有明确的扩展点。
> **更新日期**：2026-07-15
> **状态**：历史计划（2026-11-16 校正）。仓库当前已超出本文设定的起步阶段，本文的文件数、阶段、SQLite/PG 切换假设和任务清单未经重排；不得视为当前执行计划。当前基线与下一步以 `26-开发路线图.md`、`PROGRESS.md` 和架构 ADR 为准。

---

## 一、为什么需要这份计划

原有路线图（`26-开发路线图.md`）的 MVP 阶段规划了 **约 60 个源文件 + 4 周**的工作量。这在团队开发中是合理的，但对**单人验证架构可行性**来说太重了。

本计划将 MVP 压缩为 **3 个阶段、~20 个源文件**，目标：

| 目标 | 标准 |
|------|------|
| `cargo build` | ✅ 零 warning 通过 |
| `cargo test` | ✅ 至少 6 个测试全绿 |
| `cargo run` | ✅ 启动 HTTP 服务，`curl /health` 返回 200 |
| 架构可扩展 | ✅ 所有模块目录已建好 `mod.rs`，后续加文件即可 |

---

## 二、砍掉了什么（以及什么时候加回来）

| 砍掉的功能 | 原因 | 如何加回来 | 目标阶段 |
|-----------|------|-----------|---------|
| PDF 处理 (`pdf/`) | 需要 pdf-extract crate，MVP 先跳过 | 在 `pdf/extract.rs` 写函数即可 | 第 2 周 |
| EPUP 处理 (`domain/epub.rs`) | 需要 epub crate，MVP 先跳过 | 在 `domain/epub.rs` 加 struct | Phase 2 |
| Redis (`infrastructure/redis.rs`) | 需要 Redis 服务，MVP 可以不依赖 | `infrastructure/redis.rs` 已声明 trait | Phase 2 |
| S3 (`infrastructure/s3.rs`) | 需要 MinIO/S3 服务 | `infrastructure/s3.rs` 已声明 trait | 第 3 周 |
| EventBus (`infrastructure/event_bus.rs`) | MVP 不需要副作用 | `infrastructure/event_bus.rs` 已声明 struct | Phase 2 |
| 正文全文搜索与 CJK 规范化 | 需要先决定数据库、backend/tokenizer 并建立真实集成测试 | 当前仅 SQLite 标题/作者 LIKE；正文搜索未实现 | 后续独立阶段，见 05 |
| OpenAPI/Swagger (`openapi/`) | utoipa 宏增加编译时间 | `openapi/mod.rs` 已声明 ApiDoc | 第 2 周 |
| CSRF 中间件 | MVP 先不防 CSRF | `middleware/csrf.rs` 已预留 | Phase 2 |
| 限流中间件 | MVP 不需要 | `middleware/rate_limit.rs` 已预留 | Phase 2 |
| KOReader/Kobo/WebDAV 同步 | 第三方阅读器兼容 | `sync/` 模块预留 + handler 文件预留 | Phase 2 |
| 标注导出/导入 | 非核心 MVP | `service/export_service.rs` 等已预留 | Phase 2 |
| CRDT (`42-CRDT冲突解决.md`) | Phase 3 才需要 | 不影响现有架构 | Phase 3 |
| Web 前端 (`web/`) | 独立项目 | 独立目录，Rust 只提供 API。骨架来源：`npx degit satnaing/shadcn-admin web/`（<https://github.com/satnaing/shadcn-admin>） | Phase 2 |
| `book-import` CLI | 独立 crate | 独立 Cargo 项目 | Phase 2 |

---

## 三、三阶段最小可执行计划

```
阶段 1（Hello World）   阶段 2（数据库）        阶段 3（完整 CRUD）
  main.rs              + domain/user.rs        + handler/auth_handler.rs
  config/              + domain/mod.rs           handler/mod.rs
  util/errors.rs       + db/mod.rs             + tests/
    ↓                   + repository/          + middleware/
  GET /health            + service/              ↓
  返回 "ok"               ↓                    register + login
  0 测试                 SQLite 连接             6+ 测试全部通过
                        1 测试
```

---

## 四、阶段 1：Hello World（6 个文件）

### 目标：Axum 服务器启动 + 健康检查端点

### 文件清单

```
src/
├── main.rs                     # ← 入口（~30行）：tokio::main + Router + bind
├── config/
│   ├── mod.rs                  # ← pub mod app_config; pub use AppConfig;
│   └── app_config.rs           # ← AppConfig { server: ServerConfig } + from_env()
├── util/
│   ├── mod.rs                  # ← pub mod errors; pub use AppError;
│   └── errors.rs               # ← AppError 枚举（3 个变体：Config/Internal/NotFound）
└── handler/
    ├── mod.rs                  # ← pub mod health_handler;
    └── health_handler.rs       # ← GET /health → { "status": "ok" }
```

### AppState（阶段 1 最小版）

```rust
// main.rs
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
}
```

### 验证标准

```bash
cargo build                    # 零 warning
cargo run                      # 启动
curl http://localhost:3000/health  # {"status":"ok"}
```

### 扩展槽（阶段 1 已建好但未使用）

| 目录/文件 | 状态 | 阶段 2-3 用来做什么 |
|-----------|------|-------------------|
| `domain/` | 空（仅 `mod.rs`） | User、Annotation 等实体 |
| `db/` | 空（仅 `mod.rs`） | 数据库连接池 |
| `repository/` | 空（仅 `mod.rs`） | trait 定义 + PG/SQLite 实现 |
| `service/` | 空（仅 `mod.rs`） | 业务编排 |
| `middleware/` | 空（仅 `mod.rs`） | CORS/认证/错误处理 |
| `infrastructure/` | 空（仅 `mod.rs`） | S3/Redis/EventBus |
| `pdf/` | 空（仅 `mod.rs`） | PDF 文字提取 |
| `sync/` | 空（仅 `mod.rs`） | 进度匹配/冲突解决 |
| `openapi/` | 空（仅 `mod.rs`） | utoipa API 文档 |
| `tests/` | 空目录 | 集成测试 |

---

## 五、阶段 2：数据库连接（+5 个文件，累计 11 个）

### 目标：SQLite 连接 + User 实体 + trait 定义

### 新增文件

```
src/
├── main.rs                     # 更新：AppState 增加 db_pool
├── domain/
│   ├── mod.rs                  # ← pub mod user; pub use User;
│   └── user.rs                 # ← User { id, username, password_hash, role, created_at }
├── db/
│   ├── mod.rs                  # ← init_pool(url) -> SqlitePool（阶段 2 只用 SQLite）
│   └── migrations/
│       └── 001_init.sql        # ← CREATE TABLE users (...)
├── repository/
│   ├── mod.rs                  # ← pub mod user_repo; pub use UserRepo;
│   └── user_repo.rs            # ← #[async_trait] trait UserRepo { create, find_by_username }
└── service/
    ├── mod.rs                  # ← pub mod auth_service;
    └── auth_service.rs         # ← AuthService { repo: Arc<dyn UserRepo> } + register()
```

### AppState（阶段 2）

```rust
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub user_repo: Arc<dyn UserRepo>,   // ← 新增：Ports 模式注入
}
```

### 关键设计决策

```
阶段 2 只用 SQLite，不做 AnyPool 枚举切换：
  - 理由：MVP 验证阶段不需要 PostgreSQL，SQLite :memory: 即可
  - 扩展点：db/mod.rs 的 init_pool 函数签名预留了 PG 切换空间
  - 何时加 PG：阶段 3 结束后，改 init_pool 为 AnyPool 枚举即可
```

### 验证标准

```bash
cargo test                      # user_repo::tests 至少 1 个测试
cargo run                       # 启动时自动执行 migrate，打印 "数据库已就绪"
```

---

## 六、阶段 3：完整 CRUD API（+5 个文件，累计 16 个）

### 目标：注册 + 登录端点 + 中间件 + 集成测试

### 新增/修改文件

```
src/
├── main.rs                     # 更新：build_router() 注册 auth 路由
├── handler/
│   ├── mod.rs                  # 更新：pub mod auth_handler;
│   └── auth_handler.rs         # ← POST /auth/register, POST /auth/login
├── middleware/
│   ├── mod.rs                  # ← pub mod error; pub use error_middleware;
│   └── error.rs                # ← 全局错误处理层（AppError → HTTP Response）
└── tests/
    ├── common/
    │   └── mod.rs              # ← setup_test_app() 辅助函数
    └── auth_test.rs            # ← 注册 + 登录集成测试
```

### AppState（阶段 3 最终版，已为未来预留所有槽位）

```rust
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: Option<sqlx::SqlitePool>,        // 阶段 2 加入，类型后续改为 AnyPool
    pub user_repo: Arc<dyn UserRepo>,         // 阶段 2 加入
    pub redis: Option<()>,                    // 占位，Phase 2 改为 ConnectionManager
    pub s3: Option<()>,                       // 占位，Phase 2 改为 S3 Client
    pub event_bus: Option<()>,                // 占位，Phase 2 改为 EventBus
}
```

### 完整路由表（阶段 3 最终）

| 方法 | 路径 | 说明 | 状态 |
|------|------|------|------|
| `GET` | `/health` | 健康检查 | ✅ 阶段 1 |
| `POST` | `/auth/register` | 用户注册 | ✅ 阶段 3 |
| `POST` | `/auth/login` | 用户登录 | ✅ 阶段 3 |
| — | `/api/v1/...` | 业务 API（预留） | 🔲 Phase 2 |
| — | `/opds/...` | OPDS Feed（预留） | 🔲 Phase 2 |
| — | `/koreader-sync/...` | KOReader 同步（预留） | 🔲 Phase 2 |
| — | `/webdav/...` | WebDAV 进度（预留） | 🔲 Phase 2 |
| — | `/swagger-ui/...` | API 文档（预留） | 🔲 Phase 2 |

---

## 七、完整文件清单（16 个源文件 + 1 个 SQL 迁移）

```
book-server/
├── Cargo.toml                          # 已存在（已删空 [workspace]）
├── src/
│   ├── main.rs                         # 阶段 1（~50 行）
│   │
│   ├── config/
│   │   ├── mod.rs                      # 阶段 1
│   │   └── app_config.rs               # 阶段 1
│   │
│   ├── domain/
│   │   ├── mod.rs                      # 阶段 2
│   │   └── user.rs                     # 阶段 2
│   │
│   ├── db/
│   │   ├── mod.rs                      # 阶段 2
│   │   └── migrations/
│   │       └── 001_init.sql            # 阶段 2
│   │
│   ├── repository/
│   │   ├── mod.rs                      # 阶段 2
│   │   └── user_repo.rs                # 阶段 2
│   │
│   ├── service/
│   │   ├── mod.rs                      # 阶段 2
│   │   └── auth_service.rs             # 阶段 2
│   │
│   ├── handler/
│   │   ├── mod.rs                      # 阶段 1
│   │   ├── health_handler.rs           # 阶段 1
│   │   └── auth_handler.rs             # 阶段 3
│   │
│   ├── middleware/
│   │   ├── mod.rs                      # 阶段 1（空壳）
│   │   └── error.rs                    # 阶段 3
│   │
│   ├── util/
│   │   ├── mod.rs                      # 阶段 1
│   │   └── errors.rs                   # 阶段 1
│   │
│   ├── infrastructure/                 # 🔲 预留（空 mod.rs）
│   ├── pdf/                            # 🔲 预留（空 mod.rs）
│   ├── sync/                           # 🔲 预留（空 mod.rs）
│   └── openapi/                        # 🔲 预留（空 mod.rs）
│
└── tests/
    ├── common/
    │   └── mod.rs                      # 阶段 3
    └── auth_test.rs                    # 阶段 3
```

---

## 八、依赖裁剪（阶段 1-3 实际需要的依赖）

`Cargo.toml` 已包含全部依赖（~30 个），但阶段 1-3 实际只用这些：

```toml
[dependencies]
# 阶段 1：HTTP 服务
axum = { version = "0.7", features = ["macros"] }
tokio = { version = "1", features = ["full"] }
tower-http = { version = "0.5", features = ["cors", "trace"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }

# 阶段 1：配置
serde = { version = "1", features = ["derive"] }
serde_yaml = "0.9"
config = "0.14"

# 阶段 1：错误处理
thiserror = "1"

# 阶段 1：时间
chrono = { version = "0.4", features = ["serde"] }

# 阶段 2：数据库（仅 SQLite）
sqlx = { version = "0.8", features = ["runtime-tokio", "sqlite", "migrate", "chrono", "uuid"] }

# 阶段 2：ID
uuid = { version = "1", features = ["v4", "serde"] }

# 阶段 2：密码哈希
bcrypt = "0.15"

# 阶段 2：异步 trait
async-trait = "0.1"

# 阶段 3：序列化响应
serde_json = "1"

# 🔲 以下依赖已声明但阶段 1-3 不激活，后续直接 use 即可：
# tower-governor, aws-sdk-s3, redis, tantivy, jieba-rs,
# pdf-extract, epub, scraper, quick-xml, reqwest,
# utoipa, utoipa-axum, utoipa-swagger-ui, validator, url
```

> **建议**：不做依赖裁剪，保持 Cargo.toml 不变。未使用的依赖不会编译进二进制（Rust 的 dead code elimination），只影响 `cargo fetch` 速度。

---

## 九、与原有路线图的对照

| 原有路线图（doc 26） | 本计划 | 说明 |
|---------------------|--------|------|
| 第 1 周：项目骨架 + 全量数据模型（16 个 domain 文件） | 阶段 1-2：只写 User | 其余 domain 文件已预留路径 |
| 第 2 周：数据库 + 7 个 repository trait | 阶段 2：只写 UserRepo trait | 其余 trait 文件已预留路径 |
| 第 3 周：PDF 处理 | 跳过 | `pdf/extract.rs` 已预留 |
| 第 4 周：标注 + 同步 | 跳过 | handler 文件已预留 |
| 第 5-6 周：前端 | 跳过 | 独立项目 |

---

## 十、下一步动作

| 顺序 | 动作 | 产出 |
|------|------|------|
| 1 | 创建所有空壳目录 + `mod.rs` | 13 个顶层模块的 `mod.rs`（内容仅为 `// 预留`） |
| 2 | 实现阶段 1 的 6 个文件 | `cargo run` → `GET /health` 返回 200 |
| 3 | 实现阶段 2 的 5 个文件 | `cargo test` → 1 个 DB 测试通过 |
| 4 | 实现阶段 3 的 5 个文件 | `cargo test` → 6+ 测试全绿 |

---

## 十一、扩展路线（从 MVP 到完整版）

```
MVP（本计划）
  │
  ├─→ 加 PostgreSQL（改 db/mod.rs init_pool → AnyPool 枚举）
  ├─→ 加 Document 领域（domain/document.rs + repository/document_repo.rs + handler/document_handler.rs）
  ├─→ 加 Annotation 领域（domain/annotation.rs 全套 W3C 模型）
  ├─→ 加 PDF 处理（pdf/extract.rs）
  ├─→ 加搜索（util/segment.rs + service/search_service.rs）
  ├─→ 加 OpenAPI（openapi/mod.rs 添加 utoipa 宏）
  ├─→ 加 S3（infrastructure/s3.rs）
  ├─→ 加 Redis 缓存（infrastructure/redis.rs + middleware/cache.rs）
  │
  ├─→ 完整版（~80 文件，对齐 doc 26 Phase 2）
  │
  └─→ 生产版（Docker + CI/CD + 监控，对齐 doc 26 Phase 3）
```

> **关键点**：从 MVP 到完整版，**不需要重构任何架构**。只在预留的文件路径里填入代码即可。`main.rs` 的 AppState 字段从 `Option<()>` 改为真实类型，build_router 逐步增加路由注册。
