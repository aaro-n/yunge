//! 参考模式：Redis/Valkey client-side caching(tracking) 与 PostgreSQL 权威失效的边界
//! （REFERENCE_ONLY；2026-12-30 研究阶段提取，**未引入 redis 依赖、未编译、未接入**）
//!
//! - **来源**:
//!   - https://github.com/redis/redis（commit `3e14ddad960a2a723c627213a90282323c12d03a`；
//!     Redis 8 tri-license：RSALv2 / SSPLv1 / AGPLv3）
//!     - `src/tracking.c`、`src/commands/client-tracking.json`、`tests/unit/tracking.tcl`、`redis.conf`
//!   - https://github.com/valkey-io/valkey（commit `9987e2bd6ee2ffa4283f68f968e117a78406ce93`；BSD-3-Clause）
//!     - `docs/topics/client-side-caching.md`、`docs/commands/client-caching.md`、
//!       `docs/commands/client-tracking.md`、`src/tracking.c`
//!   - 机制：`CLIENT TRACKING ON|OFF`、`optin`/`optout`、`BCAST`、`REDIRECT`、`NOLOOP`、RESP3；
//!     invalidation table 有容量/淘汰；断线/重定向失败/表淘汰可能丢失失效消息；
//!     tracking 只针对 Redis key 的修改/驱逐，**不是关系数据库事务事件**。
//! - **对应蓝图**: `10-架构/87` §4/§9/§12；`10-架构/88` #3/#5；`95-参考与研究/86` §2.3/§5
//! - **适配说明 / 边界**:
//!   - 云阁当前 P0 **不启用 Redis/Valkey**（`55` D-04/D-23）；仅作为未来可选 L2 的上游参考。
//!   - **PG 是权威**：Redis tracking 失效消息只能触发清理 L1 派生缓存/标记 L2 key 失效，
//!     绝不能替代 PG Trigger/LISTEN/NOTIFY 作为业务数据变更信号，也不能证明 PG 数据未变。
//!   - 默认不启用 tracking；若未来使用，必须处理断线/重连后失效表丢失（重连后按版本校验/重建），
//!     不依赖“收到失效消息就一定最新”的假设；不把 Redis 持久化当最新/权威。
//!   - 不引入 Redis 命令到业务代码；未来通过缓存边界调用（当前不创建 trait/空模块）。
//!
//! 状态：🔲 REFERENCE_ONLY（研究阶段，未接入）

use std::collections::HashMap;

/// 缓存失效来源（研究模型）：必须区分“权威变更”与“缓存层 key 变化”。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidationSource {
    /// PG Trigger/LISTEN/NOTIFY 或明确业务写入成功：权威数据可能变化。
    PgAuthoritative,
    /// Redis/Valkey tracking 失效消息：仅表示该缓存 key 在 L2 被修改/驱逐。
    RedisTracking,
    /// 管理端/清理任务：只清除可重建缓存。
    ManualCleanup,
}

/// 失效事件的最小字段；不含业务真值，只用于定位 L1/L2 可重建缓存。
#[derive(Debug, Clone)]
pub struct InvalidationEvent {
    pub source: InvalidationSource,
    pub namespace: &'static str,
    pub key: String,
    /// 若可提供版本（PG 通知/缓存条目元数据），用于校验；未知则 None → 按 Uncertain 处理。
    pub version: Option<String>,
}

/// 处理失效时的边界规则（示意，不实现真实缓存）。
///
/// 核心规则：
/// 1. `PgAuthoritative` 才能作为“业务数据可能变化”的信号；无法确认版本/影子状态时转 Uncertain 并回 PG。
/// 2. `RedisTracking` 只清 L1 中对应 L2 key 的可重建副本；不得据此断言 PG 数据已变/未变。
/// 3. `ManualCleanup` 只清可重建缓存；绝不删除 PG/S3/正式搜索数据/词典/规则/业务状态。
pub fn on_invalidation(event: InvalidationEvent, derived: &mut HashMap<String, ()>) {
    let derived_key = format!("{}:{}", event.namespace, event.key);
    match event.source {
        InvalidationSource::PgAuthoritative => {
            // 未来实现：按资源/依赖 tag 失效派生 key；影子缺失或多实例不确定 → Uncertain/Resyncing。
            derived.remove(&derived_key);
        }
        InvalidationSource::RedisTracking => {
            // 仅 L1 可重建副本失效；版本不一致/无法确认 → 丢弃并回源 PG，而不是复用旧值。
            derived.remove(&derived_key);
        }
        InvalidationSource::ManualCleanup => {
            // 仅清可重建缓存（`87` §15）；不能清权威数据。
            derived.clear();
        }
    }
}

/// `CLIENT TRACKING` 关键选项（仅供实施前核对；当前不发送任何命令）。
pub const TRACKING_NOTES: &[&str] = &[
    "Redis/Valkey: CLIENT TRACKING ON|OFF, optin/optout, BCAST, REDIRECT, NOLOOP；需 RESP3/相应客户端支持",
    "失效表有上限/淘汰；断线、REDIRECT 失败、被淘汰可能丢失失效消息 -> 重连后必须校验/重建",
    "tracking 只通知 Redis key 变更/驱逐；不是 PG 权威变更通知，不能替代 LISTEN/NOTIFY",
    "Redis 8 许可证 tri-license；Valkey BSD-3；选型/部署待 88 #5 与维护者批准",
];
