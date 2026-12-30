//! 参考模式：HTTP 条件请求与缓存控制策略边界（不是服务端缓存实现）
//! （REFERENCE_ONLY；2026-12-30 研究阶段提取，**未编译、未接入、未引入依赖**）
//!
//! - **来源**:
//!   - RFC 9110（HTTP Semantics）与 RFC 9111（HTTP Caching）——本地
//!     `reference/projects/cache-rfcs/rfc9110.txt`、`rfc9111.txt`
//!   - `reference/projects/cache-github-docs/.../best-practices-for-using-the-rest-api.md`
//!     （ETag/If-None-Match/304 实际 API 落地）
//!   - `reference/projects/cache-microsoft-api-guidelines/azure/Guidelines.md`
//!     （If-Match/If-None-Match 矩阵、hash vs version、强弱 ETag）
//!   - `reference/projects/cache-cloudflare-docs/...`（Cache Key/Vary/Tags/Stale）
//! - **对应蓝图**: `blueprints/10-架构/87-缓存与数据复用长期蓝图.md` §19.2、§5.3/§10；
//!   `10-架构/88-缓存与数据复用待选择事项.md` §9
//! - **适配说明 / 边界**:
//!   - 本文件只做 **HTTP 表示验证/缓存策略**的参考，不是服务端响应缓存；不能把
//!     “支持 304”当作“数据未变时不查库/不计算”（见 `02`/`09` 0 SQL 对照表）。
//!   - 条件请求必须在鉴权之后执行；ETag 只验证表示，不能替代认证/权限检查。
//!   - `If-Match`（强比较）用于写入并发控制；`If-None-Match` 可用于 GET 验证
//!     （弱比较）；不要用弱 ETag 做写入并发保护。
//!   - 私有 API 响应不进入共享缓存；Cache-Control 必须与 `private`/`no-store`、
//!     `Vary`（Accept-Encoding/Authorization 等）一起设计；`stale-*` 只能用于
//!     明确允许短时陈旧的数据。
//!   - Range/206、RFC 9530 Digest、JSON Patch/Merge Patch、SSE/WebSocket 不属于本
//!     策略函数；它们分别解决文件部分传输/完整性/局部写入/通知同步。
//!
//! 状态：🔲 REFERENCE_ONLY（研究阶段，未接入）

/// 响应的缓存范围（研究模型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheScope {
    /// 私有数据（书库/用户/标注等）：只能 private 缓存，不得进共享 CDN 缓存。
    Private,
    /// 敏感/认证响应：no-store（是否采用需按端点评估）。
    NoStore,
}

/// 条件 GET 的结果：只负责 HTTP 语义，不负责查库/计算。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionalOutcome {
    /// 客户端已有相同表示：返回 304、无 body（仍需先鉴权）。
    NotModified,
    /// 返回完整表示（可来自服务端已缓存字节，或未命中回源生成）。
    Full,
}

/// 表示元数据（研究概念）：ETag 必须对应具体表示变体（语言/编码/权限范围）。
#[derive(Debug, Clone, Copy)]
pub struct RepresentationMeta<'a> {
    pub etag: &'a str,
    pub last_modified: Option<&'a str>,
    pub vary: &'a [&'a str],
}

/// 简化演示：判断 If-None-Match 是否命中（真实实现需按 RFC 9110 解析列表、
/// 处理 `*`、弱比较及多 ETag；不要直接把这里的字符串比较用于生产）。
pub fn if_none_match_hit(if_none_match: Option<&str>, etag: &str) -> bool {
    match if_none_match {
        None => false,
        Some(value) => value
            .split(',')
            .map(str::trim)
            .any(|candidate| candidate == "*" || candidate == etag),
    }
}

/// 命中已生成的缓存字节后，决定返回 304 还是 200（0 业务 SQL/0 计算/0 序列化）。
/// 调用前提：已完成鉴权与权限范围校验；缓存条目版本/表示变体与请求匹配；
/// 缓存来源可信（不是用旧数据猜测）。未命中时由调用方回源（见 #42 / `02`）。
pub fn cached_get_outcome(
    meta: RepresentationMeta<'_>,
    if_none_match: Option<&str>,
) -> ConditionalOutcome {
    if if_none_match_hit(if_none_match, meta.etag) {
        ConditionalOutcome::NotModified
    } else {
        ConditionalOutcome::Full
    }
}

/// 生成 Cache-Control 头的示意；实际按端点/数据陈旧容忍度决定。
/// - 私有数据默认 `private`；认证/敏感响应可用 `no-store`。
/// - 不把 `stale-while-revalidate`/`stale-if-error` 当作正确性机制；只用于
///   明确允许短时陈旧的数据（`08` §3）。
pub fn cache_control_value(scope: CacheScope, max_age_secs: Option<u64>) -> String {
    match (scope, max_age_secs) {
        (CacheScope::NoStore, _) => "no-store".to_string(),
        (CacheScope::Private, None) => "private, no-cache".to_string(),
        (CacheScope::Private, Some(secs)) => format!("private, max-age={secs}"),
    }
}

/// 说明常量：写入并发/文件/完整性与缓存的分界（不是实现）。
pub const BOUNDARY_NOTES: &[&str] = &[
    "If-Match/If-Unmodified-Since：写入并发控制（强验证器）；不与弱 ETag 混用",
    "If-None-Match/If-Modified-Since：GET/HEAD 表示验证；304 必须在鉴权后",
    "Range/206/If-Range：文件部分传输（PDF），不是业务缓存",
    "RFC 9530 Digest：完整性，不是缓存失效机制",
    "JSON Patch/Merge Patch：局部写入，不是缓存方案",
    "SSE/WebSocket/Change Feed/Sync Token：通知/同步，不是服务端缓存核心",
    "服务端响应缓存 + 可信版本/写入失效才是数据复用核心（见 #42 / 02）",
];
