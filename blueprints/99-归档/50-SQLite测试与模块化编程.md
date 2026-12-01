# SQLite 测试与模块化编程 — Ports 模式 + sqlx 双数据库

> 🔴 **已被 `55-全局架构收敛决议.md` D-02/D-03 收敛**：
> **PostgreSQL 16 是唯一主库，不保留 SQLite 并行实现**。
> 因此本文的「SQLite 测试 / `AnyPool` 双数据库」方案**已废弃**，仅保留：
> ① §一 的 `testcontainers-rs` 起真实 PG 结论；② Ports 模式（`trait` + `Arc<dyn>` 依赖注入）的架构设计。
> 文件名为历史遗留，**不再代表当前数据库选型**。

> **定位**：将 `19-测试策略.md` 的"SQLite 替代 PG 做测试"落地为可执行的实现方案。
> **参考**：[clean-axum](https://github.com/kigawas/clean-axum.git)（SeaORM 双数据库 + Migration）和 [task-list.rs](https://github.com/microsoft/task-list.rs.git)（Ports 模式 + InMemory Repository）。
> **前提**：本项目采用 **Cargo Workspace 多 crate 结构**（权威见 51-模块化切割方案.md），依赖流向：`domain -> service(trait) -> infra(impl) -> api -> main`。
> **更新日期**：2026-07-14

---

## 一、测试策略（排雷三十修正后）

> ⚠️ **排雷三十问题**：原方案要同时维护 `migrations/pg/` 和 `migrations/sqlite/` 两套 SQL 脚本。AI 加字段时只改一套、忘记另一套 → Schema 漂移 → 测试全绿、上线崩溃。
>
> **修正**：扔掉 SQLite 迁移脚本。L3 集成测试用 `testcontainers-rs` 自动启动真实 PG Docker → 跑唯一的 `migrations/` → 100% 生产一致。

| 测试层级 | 数据库 | 怎么做 |
|---------|--------|------|
| L1 单元 | 无 | 纯函数，不碰数据库 |
| L2 服务层 | mock | `mockall` 生成假 Repository |
| L3 集成 | **真实 PG 16** | `testcontainers-rs` 自动启 Docker |
| 生产 | PG 16 | 真实实例 |

### testcontainers-rs 集成测试示例

```rust
// tests/annotation_integration_test.rs
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use sqlx::PgPool;

#[tokio::test]
async fn test_create_and_get_annotation() {
    // 1. 启动 PG 容器（首次拉镜像 ~30s，后续 <3s）
    let pg = Postgres::default().start().await.unwrap();
    let db_url = format!(
        "postgres://postgres:postgres@{}:{}/test",
        pg.get_host().await.unwrap(),
        pg.get_host_port_ipv4().await.unwrap()
    );

    // 2. 跑迁移
    let pool = PgPool::connect(&db_url).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    // 3. 跑测试（与生产 PG 完全相同）
    let repo = PgAnnotationRepo::new(pool);
    let result = repo.create(1, 101, &annotation).await;
    assert!(result.is_ok());

    // 4. 容器自动销毁（testcontainers 管理生命周期）
}
```

> **对比 SQLite 方案**：
> | | SQLite `:memory:` | testcontainers-rs |
> |---|---|---|
> | 生产一致性 | 99%（方言差异） | **100%**（同一 PG 版本） |
> | 迁移脚本 | 需两套 | **只需一套** |
> | CI 依赖 | 零 | 需 Docker |
> | 启动时间 | <10ms | 2-5s（可接受） |

> **以下 § 二~八是 Ports 模式（trait 抽象）的架构设计。** 虽然 L3 测试不用 SQLite 了，但 `trait AnnotationRepo` + `Arc<dyn>` 依赖注入这套模式仍然有价值：L2 测试注入 mock、生产注入 PG 实现。代码保留作为参考。

---

## 二、sqlx 双数据库支持（架构参考，L3 测试已不用）

> ⚠️ 本节代码来自排雷三十前的设计。实际 L3 测试已改用 `testcontainers-rs`（见上节），不再需要 `AnyPool` / `SqlitePool`。
> 保留此节作为 **Ports 模式 + 多后端抽象** 的架构范例——如果未来需要支持其他数据库（如 MySQL），可参考此模式扩展。

### 2.1 Cargo.toml 配置（排雷三十后简化）

```toml
[dependencies]
sqlx = { version = "0.8", features = [
    "runtime-tokio",
    "tls-rustls",
    "postgres",      # 唯一数据库
    "migrate",       # sqlx migrate!
    "chrono",
    "uuid",
] }
# 不再需要 "sqlite" feature —— 测试用 testcontainers-rs 启真实 PG
```

### 2.2 数据库连接抽象

```rust
// src/db/mod.rs

use sqlx::{Pool, Sqlite, Postgres};

/// 数据库连接枚举 — 运行时根据 URL 协议自动选择
pub enum AnyPool {
    Postgres(Pool<Postgres>),
    Sqlite(Pool<Sqlite>),
}

impl AnyPool {
    /// 执行通用查询（返回受影响的行数）
    pub async fn execute(&self, query: &str) -> Result<u64, sqlx::Error> {
        match self {
            Self::Postgres(p) => {
                let result = sqlx::query(query).execute(p).await?;
                Ok(result.rows_affected())
            }
            Self::Sqlite(p) => {
                let result = sqlx::query(query).execute(p).await?;
                Ok(result.rows_affected())
            }
        }
    }

    /// 获取 PostgreSQL 连接池（生产代码用）
    pub fn as_pg(&self) -> Option<&Pool<Postgres>> {
        match self {
            Self::Postgres(p) => Some(p),
            _ => None,
        }
    }

    /// 获取 SQLite 连接池（测试代码用）
    pub fn as_sqlite(&self) -> Option<&Pool<Sqlite>> {
        match self {
            Self::Sqlite(p) => Some(p),
            _ => None,
        }
    }
}

/// 根据 URL 协议创建对应连接池
pub async fn init_pool(db_url: &str) -> Result<AnyPool, sqlx::Error> {
    if db_url.starts_with("postgres://") || db_url.starts_with("postgresql://") {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(5)
            .connect(db_url)
            .await?;
        Ok(AnyPool::Postgres(pool))
    } else if db_url.starts_with("sqlite:") {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(5)
            .connect(db_url)
            .await?;
        Ok(AnyPool::Sqlite(pool))
    } else {
        Err(sqlx::Error::Configuration(
            format!("不支持的数据库 URL 协议: {}", db_url).into(),
        ))
    }
}
```

### 2.3 Repository trait 使用泛型数据库连接

```rust
// src/repository/mod.rs

use async_trait::async_trait;
use crate::util::errors::AppError;

/// 数据库连接标记 trait — 让 Repository 实现同时支持 PG 和 SQLite
///
/// sqlx::Postgres 和 sqlx::Sqlite 都实现了 sqlx::Database，
/// 但 sqlx::query_as! 宏需要具体的连接类型。
/// 解决方案：Repository impl 用泛型参数 `<DB: sqlx::Database>`，
/// 在编译时分别为 PG 和 SQLite 生成代码。
pub trait DbConnection: sqlx::Database + Send + Sync {}
impl DbConnection for sqlx::Postgres {}
impl DbConnection for sqlx::Sqlite {}
```

---

## 三、模块化编程：Ports 模式

### 3.1 参考 `task-list.rs` 的 Ports 设计

```
task-list.rs 结构（workspace 多 crate）：
├── domain/          → 纯数据结构（Task, TaskId, UserId）
├── application/     → 业务逻辑 + ports（trait 接口）
│   └── ports.rs     → TaskRepository trait, Clock trait
├── infrastructure/  → 基础设施实现
│   └── repository.rs → InMemoryTaskRepository（impl TaskRepository）
└── api/             → HTTP handler
    └── state.rs     → AppState { repo: Arc<dyn TaskRepository> }
```

**核心洞察**：`application` 只依赖 `domain` + `ports`（trait），不依赖 `infrastructure`。`infrastructure` 依赖 `application` 的 `ports` 来实现。

### 3.2 映射到本项目（workspace DDD 分层）

```
本项目结构（workspace 多 crate）：
├── domain/          → 领域核心（Annotation, Locator, 业务规则）
├── repository/      → 数据访问接口（Ports）
│   ├── mod.rs       → pub trait AnnotationRepo: Send + Sync
│   └── pg.rs        → PgAnnotationRepo（唯一实现）
├── service/         → 业务逻辑层（= task-list.rs 的 application）
│   └── annotation_service.rs
├── handler/         → HTTP 边界（= task-list.rs 的 api）
└── infrastructure/  → S3 / Redis / EventBus（非数据库）
```

### 3.3 Repository trait 定义（Ports）

```rust
// src/repository/annotation_repo.rs

use async_trait::async_trait;
use crate::domain::{Annotation, Locator};
use crate::util::errors::AppError;
use chrono::{DateTime, Utc};

/// 标注仓库接口 — 不依赖任何具体数据库
#[async_trait]
pub trait AnnotationRepo: Send + Sync {
    /// 创建标注
    async fn create(
        &self,
        user_id: i32,
        document_id: i32,
        annotation: &Annotation,
        locator: &Locator,
    ) -> Result<i32, AppError>;

    /// 按 ID 获取
    async fn get(&self, id: i32) -> Result<Option<(Annotation, Locator)>, AppError>;

    /// 增量查询（since 之后变更的标注）
    async fn list_since(
        &self,
        user_id: i32,
        document_id: Option<i32>,
        since: DateTime<Utc>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<(Annotation, Locator)>, AppError>;

    /// 按 ID 更新（LWW 冲突解决后调用）
    async fn upsert(
        &self,
        user_id: i32,
        annotation: &Annotation,
        locator: &Locator,
    ) -> Result<(), AppError>;

    /// 软删除
    async fn soft_delete(&self, user_id: i32, w3c_id: &str) -> Result<(), AppError>;
}
```

### 3.4 PgAnnotationRepo 实现（唯一实现）

```rust
// src/repository/pg_user_repo.rs — PostgreSQL 实现

use async_trait::async_trait;
use sqlx::PgPool;
use crate::domain::{Annotation, Locator};
use crate::repository::AnnotationRepo;
use crate::util::errors::AppError;

pub struct PgAnnotationRepo {
    pool: PgPool,
}

impl PgAnnotationRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AnnotationRepo for PgAnnotationRepo {
    async fn create(&self, user_id: i32, document_id: i32, annotation: &Annotation, locator: &Locator) -> Result<i32, AppError> {
        // 使用 sqlx::query! 宏，编译时检查 SQL
        // ... 详见 23-数据库Schema映射.md
        todo!()
    }

    // ... 其他方法
}
```

---

## ~~SqliteAnnotationRepo（已废弃）~~

> SqliteAnnotationRepo 随排雷三十修正后不再使用。测试用 testcontainers-rs 启真实 PG 容器。旧代码略。

---

## 四、测试中的数据库切换（排雷三十后简化）

L3 集成测试用 `testcontainers-rs`（见 §一示例），不需要 `AnyPool` / `SqlitePool` 切换。
L2 服务层测试用 `mockall` 生成假 Repository（见 §四-A）。

### 4.2 ~~旧测试代码（SQLite，已废弃）~~

### 4.2 ~~旧测试代码（SQLite，已废弃）~~

> ~~`test_pool()`、`test_annotation_repo()`、`#[serial]` 等 SQLite 测试代码已废弃。~~
> L3 集成测试见 §一 testcontainers-rs 示例。

### 4.3 Mock Repository（L2 服务层测试）

```rust
// src/service/annotation_service.rs

#[cfg(test)]
mod tests {
    use mockall::predicate::*;
    use crate::repository::MockAnnotationRepo; // mockall 自动生成
    use crate::service::AnnotationService;

    #[tokio::test]
    async fn test_create_annotation_triggers_event() {
        let mut mock_repo = MockAnnotationRepo::new();
        mock_repo
            .expect_create()
            .with(eq(1), eq(101), always(), always())
            .returning(|_, _, _, _| Ok(42));

        let service = AnnotationService::new(Arc::new(mock_repo), /* event_bus */);

        let result = service.create(1, 101, /* input */).await;
        assert!(result.is_ok());
    }
}
```

---

## 五、迁移脚本（目标数据库由 ADR 确认）

> **状态校正**：本文此前“只保留 PG 迁移”的结论，与 SQLite/双数据库方案及其他章节中的目标库表述相互冲突，不能视为已完成的迁移事实。生产主库与迁移目标须由架构决策记录（ADR）确定。ADR 确认后，L3 集成测试须针对选定目标库启动真实实例、执行对应迁移并验证该库的专属行为；不能用 SQLite 替代 PG 专属行为测试。若 ADR 选择 PG，则执行真实 PostgreSQL 集成测试，并制定可验证的数据迁移与回滚计划。

```
src/db/
├── mod.rs                   # 连接池初始化
└── migrations/              # PostgreSQL 迁移（唯一一套）
    ├── 001_init_schema.sql
    ├── 002_add_indexes.sql
    └── 003_add_constraints.sql
```

> L3 测试和生产共用这一套。先跑 `sqlx::migrate!("./migrations").run(&pool)` 再到 testcontainers-rs PG 容器里执行测试。
>
> ~~`migrations_sqlite/` 已删除。~~ 以下 §5.3 方言差异表保留作为"PG vs SQLite 差异速查"（了解即可，不再维护 SQLite 迁移）。

### 5.3 方言差异速查表（仅供参考，不再维护 SQLite 版本）

| 特性 | PostgreSQL | SQLite | 处理方式 |
|------|-----------|--------|---------|
| 自增主键 | `SERIAL PRIMARY KEY` | `INTEGER PRIMARY KEY AUTOINCREMENT` | 各自迁移文件 |
| 时区时间戳 | `TIMESTAMPTZ` | `TEXT`（ISO 8601） | 各自迁移文件 |
| 数组类型 | `TEXT[]` | `TEXT`（JSON 数组） | 应用层序列化/反序列化 |
| JSONB | `JSONB` | `TEXT`（JSON 字符串） | 应用层统一用 serde_json |
| 全文搜索 | `tsvector` + GIN | 不支持 | SQLite 测试跳过搜索测试 |
| UUID | `UUID` 类型 | `TEXT` | serde 自动处理 |
| 布尔值 | `BOOLEAN` | `INTEGER`（0/1） | sqlx 自动转换 |
| `NOW()` | `NOW()` | `datetime('now')` | 各自迁移文件 |
| `ILIKE` | 支持 | 不支持（用 `LOWER() LIKE`） | 搜索 SQL 走分支 |

### 5.4 SQLite 迁移示例（已废弃）

> ~~以下 SQL 已废弃。~~ 测试改用真实 PG（testcontainers-rs），不再需要 SQLite 方言适配。

---

## 六、Service 层依赖注入

```rust
// src/service/mod.rs

use std::sync::Arc;
use crate::repository::AnnotationRepo;

pub struct AnnotationService {
    repo: Arc<dyn AnnotationRepo>,
    // 其他依赖...
}

impl AnnotationService {
    /// 构造函数 — 运行时注入任意 AnnotationRepo 实现
    pub fn new(repo: Arc<dyn AnnotationRepo>) -> Self {
        Self { repo }
    }
}
```

### 6.2 main.rs 中的组装（生产环境）

```rust
// src/main.rs（生产）
let pool = PgPool::connect(&config.database.url).await?;
let annotation_repo = Arc::new(PgAnnotationRepo::new(pool));
let annotation_service = AnnotationService::new(annotation_repo);
```

### 6.3 测试中的组装（testcontainers-rs）

```rust
// tests/ 中的测试（见 §一完整示例）
let pg = Postgres::default().start().await.unwrap();
let pool = PgPool::connect(&db_url).await.unwrap();
sqlx::migrate!("./migrations").run(&pool).await.unwrap();
let repo = Arc::new(PgAnnotationRepo::new(pool));
// ... 跑测试，容器自动销毁
```

---

## 七、参考项目对照表

| 概念 | task-list.rs | clean-axum | 本项目（排雷三十后） |
|------|-------------|-----------|--------|
| **架构** | workspace 多 crate | workspace 多 crate | workspace 多 crate DDD |
| **依赖流向** | domain ← application ← infrastructure/api | models ← app ← api | domain ← repository ← service ← handler |
| **Ports** | `TaskRepository` trait | 无（直接 SeaORM） | `AnnotationRepo` trait |
| **实现注入** | `Arc<dyn TaskRepository>` | `DatabaseConnection` | `Arc<dyn AnnotationRepo>` |
| **测试数据库** | 内存实现 | PG + SQLite（SeaORM） | **testcontainers-rs + 真实 PG** |
| **迁移** | 无 | SeaORM Migration | sqlx migrate!（唯一一套） |
| **ORM** | 无（手写） | SeaORM | sqlx（非 ORM） |

---

## 八、文件创建清单

按以下顺序创建文件，确保每一步都可编译：

```
# 第 1 步：数据库连接
src/db/mod.rs                      # PgPool 初始化

# 第 2 步：领域层
src/domain/mod.rs
src/domain/annotation.rs
src/domain/locator.rs

# 第 3 步：仓库层（Ports）
src/repository/mod.rs              # trait 定义
src/repository/annotation_repo.rs  # AnnotationRepo trait
src/repository/pg_user_repo.rs               # PgAnnotationRepo（唯一实现）

# 第 4 步：服务层
src/service/annotation_service.rs  # 构造函数注入 Arc<dyn AnnotationRepo>

# 第 5 步：集成测试（testcontainers-rs）
tests/annotation_integration_test.rs
```

> ~~`migrations_sqlite/`、`SqliteAnnotationRepo`、`AnyPool` 等文件已不需要。~~
```

---

## 九、关键决策记录

| 决策 | 选择 | 理由 |
|------|------|------|
| workspace vs 单 crate | workspace | 项目已采用 Cargo Workspace（51） |
| sqlx vs SeaORM | sqlx | 已定 sqlx（39），MVP 不需要 ORM |
| 测试数据库 | `testcontainers-rs` + 真实 PG | 排雷三十：消灭双迁移维护地狱 |
| mockall vs 手写 mock | mockall | L2 测试自动生成 mock |
