//! 参考代码：事务性 Outbox 模式
//!
//! - **对齐**: 本代码是对 `openclosed-org/axum-harness` 项目中核心数据一致性模式的 Rust/sqlx 实现。
//!   - **源项目路径**: `/home/li/book/reference/projects/workspace/axum-harness/packages/messaging/src/outbox/`
//!   - **核心思想**: 将“写入业务数据”和“写入待发送的消息（如领域事件）到 outbox 表”这两个操作，放在同一个数据库事务中。这确保了只要业务成功，消息就 100% 不会丢失。一个独立的后台 Worker 进程会轮询 outbox 表并处理消息。
//!   - **本项目适配**: 提供了一个 `create_book_with_event` service 函数示例，它接受一个 `sqlx::Transaction` 作为参数。函数内部同时调用 `book_repository::create` 和 `outbox_repository::save`，最后由调用者 `commit` 事务。这是在 Rust 中实现此模式的标准方式。
//!
//! - **目的**:
//!   - 保证业务操作和其引发的副作用（如发送通知、更新缓存、启动异步任务）之间的最终一致性。

use sqlx::{Postgres, Transaction, PgPool};
use serde::{Serialize, Deserialize};
use uuid::Uuid;

// --- 1. Outbox 消息的定义 ---

#[derive(Serialize, Deserialize)]
pub enum DomainEvent {
    BookCreated { book_id: i64, title: String },
    // ... 其他事件
}

#[derive(sqlx::FromRow)]
pub struct OutboxMessage {
    pub id: Uuid,
    pub topic: String,
    pub payload: serde_json::Value,
    // ... 其他字段，如 `status`, `retries`
}

// --- 2. Repository 层 ---

// 假设我们有 Book 和 Outbox 的 Repository
mod book_repository {
    use super::*;
    pub async fn create(transaction: &mut Transaction<'_, Postgres>, title: &str) -> Result<i64, sqlx::Error> {
        let rec = sqlx::query!("INSERT INTO books (title) VALUES ($1) RETURNING id", title)
            .fetch_one(transaction)
            .await?;
        Ok(rec.id)
    }
}

mod outbox_repository {
    use super::*;
    pub async fn save(transaction: &mut Transaction<'_, Postgres>, event: &DomainEvent) -> Result<(), sqlx::Error> {
        let (topic, payload) = match event {
            DomainEvent::BookCreated { .. } => ("book.created", serde_json::to_value(event).unwrap()),
        };
        sqlx::query!(
            "INSERT INTO outbox_messages (id, topic, payload) VALUES ($1, $2, $3)",
            Uuid::new_v4(), topic, payload
        ).execute(transaction).await?;
        Ok(())
    }
}


// --- 3. Service 层：核心逻辑 ---

/// Service 函数接受一个可变的事务引用
pub async fn create_book_with_event(
    transaction: &mut Transaction<'_, Postgres>,
    title: &str,
) -> Result<i64, sqlx::Error> {
    // 在同一个事务中，先创建 book
    let book_id = book_repository::create(transaction, title).await?;

    // 再创建领域事件并存入 outbox
    let event = DomainEvent::BookCreated { book_id, title: title.to_string() };
    outbox_repository::save(transaction, &event).await?;

    Ok(book_id)
}


/*
--- 使用示例 ---

// 在 Handler (API) 层:
async fn create_book_handler(State(pool): State<PgPool>, /*...*/) -> Result<StatusCode, ApiError> {
    // 1. 开始一个数据库事务
    let mut transaction = pool.begin().await.map_err(ServiceError::from)?;

    // 2. 将事务传递给 service 函数
    let result = create_book_with_event(&mut transaction, "My New Book").await;

    match result {
        Ok(book_id) => {
            // 3. 业务成功，提交事务
            transaction.commit().await.map_err(ServiceError::from)?;
            Ok(StatusCode::CREATED)
        }
        Err(e) => {
            // 4. 业务失败，回滚事务
            transaction.rollback().await.map_err(ServiceError::from)?;
            Err(ApiError::from(ServiceError::from(e)))
        }
    }
}

// 另有一个独立的 Worker 进程（或线程），它会定期查询 `outbox_messages` 表，
// 找到未处理的消息，执行相应的副作用（如发送邮件、更新 ES 索引），然后标记消息为已处理。
*/
