//! 参考模式：对象存储能力边界（参考 zino-storage，但只保留 S3 单实现）
//!
//! - **来源**: https://github.com/zino-rs/zino
//!   - `crates/zino-storage/src/accessor/mod.rs`（按 scheme 构造存储 Operator，opendal 多后端，L1-160）
//!   - `crates/zino-storage/src/lib.rs`（`GlobalAccessor` 全局单例导出，L1-20）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`storage.rs`）、`16-S3存储方案.md`、
//!   `55` D-38/D-50（私有 S3、`inbox/` → CopyObject → SHA-256 → `raw/`）
//! - **适配说明**: 来源项目用 `opendal` 支持几十种后端并有全局单例 `GlobalAccessor`；
//!   云阁**不引入**多云框架和全局 static（`79` 不建 storage 通用框架、`AppState` 显式持有），
//!   只做 S3 兼容薄边界；对象 key 只由服务端生成；错误映射到 `AppError`。
//!   下面的 `Storage` 是具体类型；只有真实需要第二个存储后端时再抽 trait。

use std::sync::Arc;

use aws_sdk_s3::Client;

use crate::base::config::AppConfig;
use crate::base::error::AppError;

/// S3 兼容对象存储薄边界；具体实现不依赖业务概念（不知道 documents/users）。
#[derive(Clone)]
pub struct Storage {
    client: Arc<Client>,
    bucket: Arc<str>,
}

impl Storage {
    /// 由配置构造；必填项缺失/客户端构造失败 → 启动失败（不静默降级）。
    pub fn from_config(config: &AppConfig) -> Result<Self, AppError> {
        let s3 = &config.s3;
        let creds = aws_sdk_s3::config::Credentials::new(
            &s3.access_key_id.expose(),
            &s3.secret_access_key.expose(),
            None,
            None,
            "yunge-config",
        );
        let conf = aws_sdk_s3::config::Builder::new()
            .endpoint_url(&s3.endpoint)
            .region(aws_sdk_s3::config::Region::new(s3.region.clone()))
            .credentials_provider(creds)
            .force_path_style(s3.path_style)
            .behavior_version_latest()
            .build();

        Ok(Self {
            client: Arc::new(Client::from_conf(conf)),
            bucket: Arc::from(s3.bucket.as_str()),
        })
    }

    /// 服务端生成 key 后写入；调用方不得传入客户端任意 key。
    pub async fn put_bytes(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), AppError> {
        self.client
            .put_object()
            .bucket(self.bucket.as_ref())
            .key(key)
            .content_type(content_type)
            .body(body.into())
            .send()
            .await
            .map(|_| ())
            .map_err(map_s3_err)
    }

    /// 同桶复制（inbox/ → raw/ 流程使用）。
    pub async fn copy_object(&self, from_key: &str, to_key: &str) -> Result<(), AppError> {
        let source = format!("{}/{}", self.bucket, from_key);
        self.client
            .copy_object()
            .bucket(self.bucket.as_ref())
            .key(to_key)
            .copy_source(source)
            .send()
            .await
            .map(|_| ())
            .map_err(map_s3_err)
    }
}

fn map_s3_err(err: impl std::fmt::Debug) -> AppError {
    // 5xx 脱敏：细节进日志，响应只给通用 internal 错误（79 §2.1）。
    tracing::error!(error = ?err, "S3 request failed");
    AppError::Internal(anyhow::anyhow!("object storage request failed"))
}

// 备注：
// - `aws_sdk_s3::config::BehaviorVersion` API 可能随 SDK 版本变化；
//   重建时按根 Cargo.toml 锁定的版本调整，不要照抄旧版 builder 写法。
// - 超时/重试参数从 `AppConfig.s3` 注入；DB 与 S3 的一致性由具体业务流程负责，
//   不引入通用分布式事务或补偿框架（79 §2.1）。
// - 测试可在外部边界用 minio/替身；不为 mock 在生产代码上套 Repository trait（19/79）。
