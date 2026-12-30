//! 参考模式：服务端响应缓存命中路径（版本影子 + 已序列化字节 + 写入失效）
//! （REFERENCE_ONLY；2026-12-30 研究阶段提取，**未编译、未接入、不引入依赖**）
//!
//! - **目标**（见 `blueprints/10-架构/87-缓存与数据复用长期蓝图.md` §19.1/§19.9）：
//!   数据未变时，服务端在命中条件下可做到 **0 次业务 SQL、0 次业务计算、
//!   0 次 JSON 重新序列化**（直接返回已存字节；若客户端带 If-None-Match 可 304）。
//!   注意：按 `55` D-57，认证请求仍会查 `users` 主键做 `token_version/is_active`
//!   校验；该既有鉴权查询不属于“业务 SQL”，**不可被缓存绕过**。
//! - **机制来源**:
//!   - `10-架构/87` §3–§6、§12（两套系统/三层存储/状态机/缓存边界）
//!   - `10-架构/88` #1/#2/#6/#7（版本/影子/预算/TTL 待选择）
//!   - `reference/reference-code/cache_pg_notify_state_machine.rs`（#39 状态机）
//!   - `reference/reference-code/cache_moka_get_with_singleflight.rs`（#38 并发合并）
//!   - RFC 9110/9111（条件请求/缓存语义，见 `01`）
//! - **边界**:
//!   - 本文件只是**流程示意/参考模式**，不是可直接生产的缓存实现；不创建
//!     `CacheBackend` trait、不引入 Moka/Redis 依赖、不改业务 `src/`。
//!   - 缓存 Key 必须包含用户/权限范围、资源/版本、表示变体（语言/编码等）；
//!     权限校验必须在缓存返回之前执行。
//!   - 影子/条目必须处于 `Coherent` 且版本匹配才可命中；`Uncertain`/`Resyncing`
//!     时不得用旧值猜“未变化”，应回 PG 校验或回源（`87` §6、`02` §5）。
//!   - 写入提交成功后更新版本并删除/替换相关缓存；提交失败不更新缓存；
//!     跨路径/跨实例需 Trigger/NOTIFY/版本兜底、重启/断线重同步（`03`/`08`）。
//!
//! 状态：🔲 REFERENCE_ONLY（研究阶段，未接入）

use std::collections::HashMap;
use std::sync::Mutex;

/// 影子/缓存可信状态（与 #39 一致）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShadowState {
    Coherent,
    Uncertain { reason: &'static str },
    Resyncing,
}

/// 缓存键（概念）：实际类型需按业务/权限/版本/表示变体定义。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResponseKey {
    pub user_scope: i64, // 用户/权限范围（不可跨用户复用私有响应）
    pub resource: &'static str,
    pub resource_id: i64,
    pub version: i64, // 来自影子/写入路径/Trigger 的资源版本（来源待 #1 决定）
    pub representation: &'static str, // 如 "json" / "zh-CN" / 压缩变体等
}

/// 已生成表示（响应字节已序列化）与元数据。
#[derive(Debug, Clone)]
pub struct CachedResponse {
    pub version: i64,
    pub etag: String,
    pub body: Vec<u8>, // 已序列化字节；缓存命中时不再执行 JSON 序列化
}

/// 命中结果：NotModified（304，无 body）或 Full（200 + 已存字节）。
#[derive(Debug, Clone)]
pub enum CachedGet {
    NotModified,
    Full(Vec<u8>),
}

/// 最小响应缓存容器（示意；真实实现需容量/淘汰/TTL/并发/统计，见 #38/#05）。
#[derive(Default)]
pub struct ResponseCache {
    entries: Mutex<HashMap<ResponseKey, CachedResponse>>,
}

impl ResponseCache {
    /// 命中路径（调用前已完成鉴权与权限范围校验）：
    /// - 影子必须 `Coherent`；否则返回 None（回源/Resync），不得猜未变；
    /// - Key 含版本/用户范围/表示变体；
    /// - 返回已存字节或根据 If-None-Match 返回 304，0 业务 SQL/0 计算/0 序列化。
    pub fn try_get(
        &self,
        shadow: &ShadowState,
        key: &ResponseKey,
        if_none_match: Option<&str>,
    ) -> Option<CachedGet> {
        if !matches!(shadow, ShadowState::Coherent) {
            return None;
        }
        let entries = self.entries.lock().ok()?;
        let cached = entries.get(key)?;
        if cached.version != key.version {
            return None; // 版本不匹配：按未命中处理，不返回旧值
        }
        if if_none_match.is_some_and(|v| v.split(',').any(|x| x.trim() == cached.etag)) {
            return Some(CachedGet::NotModified);
        }
        Some(CachedGet::Full(cached.body.clone()))
    }

    /// 回源生成后写入（示意）：真实实现需容量/淘汰并避免旧值回填。
    /// 使用前应确认资源版本仍为 `key.version`（避免回源期间被更新覆盖）。
    pub fn put(&self, key: ResponseKey, cached: CachedResponse) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert(key, cached);
        }
    }

    /// 写入/变更失效（示意）：写入事务提交成功后调用；通知丢失/不确定时
    /// 应由状态机转 `Uncertain` 并重同步，而非继续信任未失效条目。
    pub fn invalidate_by_resource(&self, resource: &str, resource_id: i64) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.retain(|k, _| !(k.resource == resource && k.resource_id == resource_id));
        }
    }
}

/// 流程注释（未实现）：
/// 1) `POST/PUT/PATCH` 成功提交 PG → 递增/更新版本影子 → 失效相关缓存
///    （可同进程直接执行；跨进程/外路径写由 Trigger/NOTIFY/版本兜底，见 `03`）；
/// 2) `GET`（鉴权后）→ 构造 Key → `try_get` 命中则直接返回 304/200；
/// 3) 未命中 → Singleflight 合并同 Key → 查 PG/业务计算/JSON 序列化 → `put`；
/// 4) 重启/断线/通知丢失/影子和缓存淘汰 → `Uncertain` → 回 PG 校验/重建 →
///    `Resyncing` → `Coherent`（不得凭内存为空推断未变化）。
pub const FLOW_NOTES: &[&str] = &[
    "命中前提：Coherent + Key 版本匹配 + 用户/权限范围隔离 + 表示变体一致",
    "未命中/不确定：回 PG 校验或回源；不能伪装命中或返回旧版本",
    "写入：提交成功后失效；提交失败不更新缓存；启动/通知丢失按 #39 状态机恢复",
    "TTL 只用于明确允许陈旧的数据，不能替代失效/权限正确性（08 §3）",
    "认证 users 主键校验（55 D-57）仍在每次请求执行，不属于 0 业务 SQL 范围",
];
