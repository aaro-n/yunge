//! 应用配置 — 环境变量加载（过渡态）
//!
//! 参考: blueprints/90-测试与运维/48-配置管理实现.md, blueprints/10-架构/55-全局架构收敛决议.md D-51/D-52
//!
//! 当前仍处于 SQLite 过渡态：`DATABASE_URL`/`YUNGE_DATA_DIR` 的旧默认值会在 PG/S3 迁移任务中删除。
//! 密码哈希配置已切到 Argon2id（`YUNGE_ARGON2_*` / `YG_ARGON2_*`，见 `55` D-51）。
//! 云阁自有变量支持长前缀 `YUNGE_` 与短别名 `YG_`；两者同时设置且值不同则启动失败。

use std::fmt::Display;
use std::str::FromStr;

/// Argon2id 密码哈希参数（`55` D-51）
#[derive(Debug, Clone, Copy)]
pub struct Argon2Config {
    /// 内存成本，单位 KiB（默认 19 MiB）
    pub memory_kib: u32,
    /// 迭代次数（默认 2）
    pub iterations: u32,
    /// 并行度（默认 1）
    pub parallelism: u32,
}

impl Default for Argon2Config {
    fn default() -> Self {
        Self {
            memory_kib: 19 * 1024,
            iterations: 2,
            parallelism: 1,
        }
    }
}

impl Argon2Config {
    /// 启动时校验参数，非法配置直接失败（不静默回退）。
    pub fn validate(&self) -> Result<(), ConfigError> {
        argon2::Params::new(self.memory_kib, self.iterations, self.parallelism, None)
            .map(|_| ())
            .map_err(|e| {
                ConfigError::Invalid(format!(
                    "Argon2id 参数无效（memory_kib={} iterations={} parallelism={}）：{e}",
                    self.memory_kib, self.iterations, self.parallelism
                ))
            })
    }
}

/// 配置加载错误
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0}")]
    Invalid(String),
}

/// 顶层配置
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database_url: String,
    /// JWT 签名密钥（生产环境必须通过环境变量设置）
    pub jwt_secret: String,
    /// Argon2id 密码哈希参数
    pub argon2: Argon2Config,
    /// 书籍实体文件根目录（默认 data/books；SQLite 过渡态，S3 迁移后删除）
    pub data_dir: String,
}

/// 服务器相关配置
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// 监听端口，默认 3000，可通过 PORT 环境变量覆盖
    pub port: u16,
}

fn lookup_env(key: &str) -> Result<Option<String>, ConfigError> {
    match std::env::var(key) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::Invalid(format!(
            "环境变量 {key} 不是有效 UTF-8"
        ))),
    }
}

/// 读取云阁自有变量：`YUNGE_<suffix>` 与短别名 `YG_<suffix>` 都支持；
/// 同时存在且值不同则报错，避免静默取错。
fn read_aliased<F>(suffix: &str, lookup: &F) -> Result<Option<String>, ConfigError>
where
    F: Fn(&str) -> Result<Option<String>, ConfigError>,
{
    let long_key = format!("YUNGE_{suffix}");
    let short_key = format!("YG_{suffix}");
    let long = lookup(&long_key)?;
    let short = lookup(&short_key)?;
    match (long, short) {
        (Some(a), Some(b)) if a != b => Err(ConfigError::Invalid(format!(
            "配置冲突：{long_key} 与 {short_key} 同时设置且值不同，请只保留一个"
        ))),
        (Some(value), _) | (None, Some(value)) => Ok(Some(value)),
        (None, None) => Ok(None),
    }
}

fn parse_value<T>(label: &str, raw: &str) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: Display,
{
    raw.parse::<T>()
        .map_err(|e| ConfigError::Invalid(format!("环境变量 {label}={raw:?} 无效: {e}")))
}

fn parse_aliased<T>(suffix: &str, default: T) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: Display,
{
    match read_aliased(suffix, &lookup_env)? {
        Some(raw) => parse_value(&format!("YUNGE_{suffix}/YG_{suffix}"), &raw),
        None => Ok(default),
    }
}

fn parse_env<T>(key: &str, default: T) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: Display,
{
    match lookup_env(key)? {
        Some(raw) => parse_value(key, &raw),
        None => Ok(default),
    }
}

impl AppConfig {
    /// 从环境变量加载配置
    pub fn from_env() -> Result<Self, ConfigError> {
        let port = parse_env("PORT", 3000_u16)?;

        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite:yunge.db?mode=rwc".to_string());

        // JWT 密钥：YUNGE_JWT_SECRET / YG_JWT_SECRET
        let jwt_secret = read_aliased("JWT_SECRET", &lookup_env)?
            .unwrap_or_else(|| "yunge-dev-secret-change-me-in-production".to_string());

        let argon2 = Argon2Config {
            memory_kib: parse_aliased("ARGON2_MEMORY_KIB", 19 * 1024)?,
            iterations: parse_aliased("ARGON2_ITERATIONS", 2)?,
            parallelism: parse_aliased("ARGON2_PARALLELISM", 1)?,
        };
        argon2.validate()?;

        let data_dir =
            read_aliased("DATA_DIR", &lookup_env)?.unwrap_or_else(|| "data/books".to_string());

        if jwt_secret == "yunge-dev-secret-change-me-in-production" {
            tracing::warn!(
                "⚠️  使用默认 JWT 密钥，生产环境请设置 YUNGE_JWT_SECRET 或 YG_JWT_SECRET"
            );
        }

        Ok(Self {
            server: ServerConfig { port },
            database_url,
            jwt_secret,
            argon2,
            data_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup_from(
        map: HashMap<&'static str, &'static str>,
    ) -> impl Fn(&str) -> Result<Option<String>, ConfigError> {
        move |key| Ok(map.get(key).map(|value| (*value).to_string()))
    }

    #[test]
    fn accepts_yunge_and_yg_aliases() {
        let lookup = lookup_from(HashMap::from([("YG_JWT_SECRET", "short-secret")]));
        assert_eq!(
            read_aliased("JWT_SECRET", &lookup).expect("read"),
            Some("short-secret".into())
        );

        let lookup = lookup_from(HashMap::from([("YUNGE_ARGON2_ITERATIONS", "3")]));
        assert_eq!(
            read_aliased("ARGON2_ITERATIONS", &lookup).expect("read"),
            Some("3".into())
        );
    }

    #[test]
    fn rejects_conflicting_aliases() {
        let lookup = lookup_from(HashMap::from([
            ("YUNGE_JWT_SECRET", "long-secret"),
            ("YG_JWT_SECRET", "short-secret"),
        ]));
        let err = read_aliased("JWT_SECRET", &lookup).expect_err("must reject conflict");
        assert!(err.to_string().contains("配置冲突"));
    }
}
