//! 参考模式：功能模块公开契约（contracts）与边界（不绕过模块接口查表）
//!
//! - **来源**: https://github.com/m-jovanovic/modular-monolith
//!   - `runtimes/rust/crates/modules/src/orders/mod.rs`（模块根与 `contracts`，L1-60）
//!   - `runtimes/rust/crates/modules/src/orders/contracts/mod.rs`（契约再导出，L1-10）
//!   - `runtimes/rust/crates/modules/src/catalog/features/catalog_public_api.rs`（读取快照 API）
//! - **对应蓝图**: `79-基座与门禁规范.md` §4（`features/*` 只经公开接口协作）、
//!   `55` D-45/D-53（P0 仅 `reading/bookmarks/annotations -> documents`）
//! - **适配说明**: 来源项目是 Workspace + `Arc<dyn ...>` + outbox/inbox；云阁 P0 单 crate、
//!   无 outbox，不强制 trait。默认用**具体类型**的公开契约结构（静态分发、无 `async_trait`）；
//!   只有出现第二个真实实现时才引入 trait（`79` §2.1 准入铁律）。
//!   模块内部模块（`service`/`sql`/`model`）保持私有，跨模块只能调用 `contracts` 暴露的接口。

// ── 文件示意：src/features/documents/mod.rs ──────────────────────────────
//
// mod service;   // 私有
// mod sql;       // 私有（不 pub(crate) 暴露给别的 feature）
//
// pub mod contracts; // 唯一跨模块入口
//
// pub fn router() -> axum::Router<crate::AppState> {
//     use axum::routing::get;
//     axum::Router::new().route("/documents", get(service::list))
// }
//
pub mod documents {
    pub mod contracts {
        use sqlx::PgPool;

        /// 其他 feature 可用的只读契约（具体类型；P0 不需要 trait）。
        #[derive(Clone)]
        pub struct DocumentsPublicApi {
            pool: PgPool,
        }

        impl DocumentsPublicApi {
            pub fn new(pool: PgPool) -> Self {
                Self { pool }
            }

            /// 文档是否属于该用户（只返回布尔/错误，不暴露 documents 表结构）。
            pub async fn is_owned_by(
                &self,
                document_id: i64,
                user_id: i64,
            ) -> Result<bool, crate::base::error::AppError> {
                let exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM documents WHERE id = $1 AND user_id = $2)",
                )
                .bind(document_id)
                .bind(user_id)
                .fetch_one(&self.pool)
                .await?;
                Ok(exists)
            }
        }
    }
}

// 使用方式（如 features/reading/service.rs）：
//
// pub async fn save_progress(
//     state: &AppState,
//     user: &UserContext,
//     document_id: i64,
// ) -> Result<(), AppError> {
//     let documents = documents::contracts::DocumentsPublicApi::new(state.db.clone());
//     if !documents.is_owned_by(document_id, user.user_id).await? {
//         return Err(AppError::NotFound);
//     }
//     // ... 写 reading 自己的表
//     Ok(())
// }
//
// 反例（禁止）：`sqlx::query("SELECT ... FROM documents ...")` 直接出现在 reading 里，
// 或 `use crate::features::documents::service::...` 访问私有实现。
// 架构测试可参考来源项目的 `crates/architecture-tests`：但云阁 P0 不引入重型门禁（83）。
