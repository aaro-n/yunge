//! 参考模式：PostgreSQL Trigger + LISTEN/NOTIFY 与缓存影子可信状态机
//! （REFERENCE_ONLY；2026-12-30 研究阶段提取，**未编译、未接入、未建 Trigger/迁移**）
//!
//! - **来源**:
//!   - https://github.com/postgres/postgres（文件按 tag `REL_19_0`，commit
//!     `5c839a2a08b9b87a349be97371fac6c5a2873b10`；本地 `reference/projects/cache-postgres/`）
//!     - `doc/src/sgml/trigger.sgml`：行级 AFTER 触发器可调用 `pg_notify`；事务回滚不投递；
//!     - `doc/src/sgml/ref/notify.sgml`：`NOTIFY` 在事务提交后才投递；payload 有长度限制；
//!       相同通知可被合并/去重（PG 不为接收方保证精确次数）；
//!     - `doc/src/sgml/ref/listen.sgml`：会话断开期间的通知不会补发；`LISTEN` 生效前存在竞争；
//!     - `doc/src/sgml/logicaldecoding.sgml`：Logical Decoding / Replication Slot 为更可靠
//!       变更流路径（当前不启用，见 `88` #18）。
//!   - 本地研究：`85` 阶段 4、`86` §3.2、`87` §6、`88` #17/#18。
//! - **对应蓝图**: `10-架构/87` §6；`10-架构/88` #17/#18；`95-参考与研究/85` 阶段 4、`86` §3.2
//! - **适配说明 / 边界**:
//!   - 初期候选：Trigger + LISTEN/NOTIFY 只作为“资源可能变化”的信号，**不携带业务真值**；
//!     通知丢失/断线/重启/影子缺失 → `Uncertain`/`Resyncing` → 从 PG 重新读取权威版本/数据。
//!   - 通知 payload 只带 `resource_type`/`resource_id`/`op`（可选 version），不传敏感/大内容。
//!   - 不把 `NOTIFY` 当持久队列/可靠跨实例投递；当前不引入 Kafka/Debezium；
//!     Outbox / Logical Decoding 仅在未来评估（`88` #17/#18）。
//!   - 当前不创建 Trigger/迁移、不实现 LISTEN/NOTIFY（`87` §1.2/§16.3）。
//!
//! 状态：🔲 REFERENCE_ONLY（研究阶段，未接入）

use std::time::Duration;

use serde::Deserialize;
use sqlx::postgres::{PgListener, PgNotification};

/// 最小 Trigger 示例（研究用，**不创建迁移**）。
///
/// 注意：
/// - `AFTER INSERT OR UPDATE OR DELETE` 在事务提交后由 `pg_notify` 投递；回滚不投递。
/// - `row_to_json`/`to_jsonb` 字段与版本列按实际表定义；本示意假定表有 `id` 与 `updated_at`。
/// - 不覆盖 `TRUNCATE` 等未触发 FOR EACH ROW 的操作；大权限/批量操作需另行处理。
pub const NOTIFY_TRIGGER_SQL: &str = r#"
CREATE OR REPLACE FUNCTION yunge_notify_resource_change() RETURNS trigger AS $$
DECLARE
    payload jsonb;
BEGIN
    payload := jsonb_build_object(
        'resource_type', TG_TABLE_NAME,
        'resource_id', COALESCE(NEW.id, OLD.id),
        'op', lower(TG_OP),
        'version', COALESCE(NEW.updated_at, OLD.updated_at)::text
    );
    PERFORM pg_notify('yunge_resource_changed', payload::text);
    RETURN COALESCE(NEW, OLD);
END;
$$ LANGUAGE plpgsql;

-- 每张需要通知的表（示意，本次不创建）：
-- CREATE TRIGGER trg_documents_notify
-- AFTER INSERT OR UPDATE OR DELETE ON documents
-- FOR EACH ROW EXECUTE FUNCTION yunge_notify_resource_change();
"#;

/// 影子/派生缓存的可信状态（`87` §3.1/§6.2）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShadowState {
    /// 已与 PG 权威对齐并处理完此前通知；可用于 ETag/缓存命中判断。
    Coherent,
    /// 通知可能丢失/刚启动/重连/清理后/影子缺失；不得凭旧版本或“内存为空”判断未变化。
    Uncertain { reason: &'static str },
    /// 正在从 PG 重取权威版本/校验；完成后转 `Coherent`。
    Resyncing,
}

/// 资源变更信号（仅定位用，不当作权威数据）。
#[derive(Debug, Clone, Deserialize)]
pub struct ChangeSignal {
    pub resource_type: String,
    pub resource_id: i64,
    pub op: String, // insert / update / delete
    pub version: Option<String>,
}

/// 监听循环示意。
///
/// 启动/重连顺序（必须遵守）：
/// 1. `listener.listen("yunge_resource_changed").await?` 成功后；
/// 2. 标记 `Uncertain`（或 `Resyncing`）；
/// 3. 从 PG 全量/按需读取权威版本或重建影子；
/// 4. 完成后置 `Coherent`，再信任后续通知。
pub struct PgChangeListener {
    listener: PgListener,
    state: ShadowState,
}

impl PgChangeListener {
    /// 连接/重连后先进入不确定状态，避免使用旧影子/旧缓存。
    pub fn after_connect_or_reconnect(listener: PgListener) -> Self {
        Self {
            listener,
            state: ShadowState::Uncertain {
                reason: "startup_or_reconnect",
            },
        }
    }

    pub fn state(&self) -> &ShadowState {
        &self.state
    }

    /// 处理一条通知：解析失败/版本不可确认 → `Uncertain`，交由重同步处理。
    ///
    /// 未来实现（当前不接业务）：更新 L1 影子版本、失效依赖该资源的派生缓存；
    /// 若通知只有 ID/操作而无版本，可回 PG 读取权威版本/数据（不要盲信 payload）。
    pub fn handle_notification(&mut self, notification: &PgNotification) {
        match serde_json::from_str::<ChangeSignal>(notification.payload()) {
            Ok(signal) => {
                // TODO（未来实现）：按 resource_type 白名单分派；校验版本/影子存在性；
                // 无法确认时转 Uncertain/Resyncing，而不是继续使用旧缓存。
                let _ = (
                    signal.resource_type,
                    signal.resource_id,
                    signal.op,
                    signal.version,
                );
            }
            Err(_) => {
                self.state = ShadowState::Uncertain {
                    reason: "bad_notify_payload",
                };
            }
        }
    }

    /// 监听断开/通道溢出/接收错误：必须转为 `Uncertain`，不能继续信旧影子。
    pub fn mark_uncertain(&mut self, reason: &'static str) {
        self.state = ShadowState::Uncertain { reason };
    }

    /// 读取下一条通知的最小循环骨架（超时不代表丢失；超时后仍应检查连接/心跳）。
    /// 实际实现需配合重连、重同步任务与优雅关闭（`79` §2.1a）。
    pub async fn recv_once(&mut self) -> Result<Option<PgNotification>, sqlx::Error> {
        match tokio::time::timeout(Duration::from_secs(30), self.listener.recv()).await {
            Ok(Ok(n)) => {
                self.handle_notification(&n);
                Ok(Some(n))
            }
            Ok(Err(e)) => {
                self.mark_uncertain("listen_error");
                Err(e)
            }
            Err(_) => Ok(None),
        }
    }

    /// 重同步完成后的显式状态转换（示意；真实实现须完成权威读取后才能调用）。
    pub fn mark_coherent(&mut self) {
        self.state = ShadowState::Coherent;
    }
}
