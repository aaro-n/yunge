//! 参考模式：缓存未命中合并（Moka `get_with` / singleflight）与并发初始化边界
//! （REFERENCE_ONLY；2026-12-30 研究阶段提取，**未引入依赖、未编译、未接入**）
//!
//! - **来源**:
//!   - https://github.com/moka-rs/moka（commit `661777ee0d7aeffc8b05c019fa1c558457f01ef6`，MIT OR Apache-2.0）
//!     - `README.md`：TinyLFU 准入 + LRU 淘汰、TTL/TTI、加权容量、`get_with` / `try_get_with`
//!       per-key 原子初始化（并发 miss 合并）；v0.12 无后台线程；`get` 返回 clone（大值建议存 `Arc`）
//!   - https://github.com/golang/sync（commit `1f920df1e8fcf601d1aaf0f2ea500e1d2ccce105`，BSD-3-Clause）
//!     - `singleflight/singleflight.go`：`Group.Do` / `DoChan`，mutex + map[key]*call + WaitGroup；
//!       panic/Goexit 传播、`shared` 标志、`Forget`；只合并进行中调用，不缓存结果
//! - **对应蓝图**: `10-架构/87` §4/§12；`10-架构/88` #6；`95-参考与研究/86` §6.2/§6.3
//! - **适配说明 / 边界**:
//!   - 云阁若未来 C1/C2 启用 L1 缓存，**优先用成熟库的原子初始化**（如 Moka `get_with` /
//!     `try_get_with`）避免重复计算；不自研淘汰算法、不引入 Go 运行时代码。
//!   - 同一 key 的并发未命中只执行一次 loader，其余请求等待同一结果（singleflight）。
//!     必须明确：**超时/取消**、**错误是否共享**、**错误是否缓存**、**loader panic 处理**。
//!   - `get_with` 只保证“缓存层同 key 合并”，**不能替代资源版本/可信状态校验**；
//!     权限范围/语言/版本必须进入 key；缓存结果不能当 PostgreSQL 权威数据。
//!   - 当前仅参考模式；不新增 Cargo 依赖、不创建 `CacheBackend` trait/空模块（`87` §12）。
//!
//! 状态：🔲 REFERENCE_ONLY（研究阶段，未接入）

use std::future::Future;
use std::hash::Hash;
use std::sync::Arc;
use std::time::Duration;

use moka::future::Cache;

/// 单资源/热点派生缓存的单 key 初始化模式（示意）。
///
/// 关键约束：
/// - key 必须包含版本/语言/权限范围等维度（例如 `yunge:response:book:{id}:v{version}`）。
/// - loader 返回错误时不写入成功缓存；错误语义需显式返回给调用方。
/// - 并发 miss 由缓存库 per-key 初始化合并，避免重复回源。
/// - 不能把结果当作权威数据；版本不匹配/通知丢失时按 `87` §3/§6 标 Uncertain 并回源。
///
/// 注意：以下 `moka` API 以 Moka v0.12 文档为参考；云阁当前 `Cargo.toml` **不引入 moka**，
/// 实际实施前需按选定版本核对方法签名与错误类型（例如 `try_get_with` 的错误为 `Arc<E>`）。
pub struct CachedLoader<V> {
    cache: Cache<String, Arc<V>>,
}

impl<V> CachedLoader<V>
where
    V: Send + Sync + 'static,
{
    pub fn new(max_entries: u64, ttl: Duration) -> Self {
        let cache = Cache::builder()
            .max_capacity(max_entries)
            .time_to_live(ttl)
            .build();
        Self { cache }
    }

    /// 不可失败 loader：同 key 并发只执行一次，其余等待并复用结果。
    pub async fn get_or_load<F, Fut>(&self, key: String, load: F) -> Arc<V>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = V> + Send + 'static,
    {
        self.cache
            .get_with(key, async move { Arc::new(load().await) })
            .await
    }

    /// 可失败 loader：失败不当作命中结果缓存；错误由调用方显式处理。
    pub async fn try_get_or_load<E, F, Fut>(&self, key: String, load: F) -> Result<Arc<V>, Arc<E>>
    where
        E: Send + Sync + 'static,
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<V, E>> + Send + 'static,
    {
        self.cache
            .try_get_with(key, async move { load().await.map(Arc::new) })
            .await
    }
}

/// 最小 singleflight 结构示意（仿 `golang/sync/singleflight.Group`）。
///
/// 与 Golang 版的差异/待处理项（实施前必须补齐）：
/// - 本示意未实现等待超时、panic 传播、`shared` 标志、`Forget`；
/// - 错误结果会被同 key 的并发等待者共享；是否缓存错误由上层决定（通常不缓存）；
/// - 生产实现优先使用成熟库或 Moka `get_with`；当前不引入依赖、不接入业务代码。
pub struct SingleFlight<K, V> {
    slots: std::sync::Mutex<
        std::collections::HashMap<K, Arc<tokio::sync::OnceCell<Result<Arc<V>, Arc<str>>>>>,
    >,
}

impl<K, V> SingleFlight<K, V>
where
    K: Eq + Hash + Clone,
{
    pub fn new() -> Self {
        Self {
            slots: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// 同一 key 的并发调用只执行一次 `load`；后续调用等待并复用结果。
    /// 仅合并“进行中/刚完成尚未清理”的调用，结果不由本结构长期缓存。
    pub async fn do_or_load<F, Fut>(&self, key: K, load: F) -> Result<Arc<V>, Arc<str>>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<V, Arc<str>>> + Send + 'static,
    {
        let cell = {
            let mut slots = self.slots.lock().expect("singleflight mutex poisoned");
            slots
                .entry(key.clone())
                .or_insert_with(|| Arc::new(tokio::sync::OnceCell::new()))
                .clone()
        };

        let result = cell
            .get_or_init(|| async { load().await.map(Arc::new) })
            .await
            .clone();

        // 简化：完成后移除 slot（真实实现需处理等待者竞态与超时取消）。
        self.slots
            .lock()
            .expect("singleflight mutex poisoned")
            .remove(&key);
        result
    }
}
