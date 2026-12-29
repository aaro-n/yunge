//! 参考模式：环境变量配置的 Fail-Fast 解析（返回 Result，不 panic）
//!
//! - **来源**:
//!   - https://github.com/kigawas/clean-axum（`app/src/config.rs`，L7-20：`from_env` 用 `expect` 是反例）
//!   - https://github.com/launchbadge/realworld-axum-sqlx（`src/config.rs` + `src/main.rs`：env 配置）
//!   - https://github.com/microsoft/task-list.rs（`infrastructure/src/config.rs`：环境枚举 + 默认值）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1（`config.rs`）、`48-配置管理实现.md`、
//!   `55` D-52（环境变量唯一契约，`YUNGE_*` 兼容 `YG_*`）
//! - **适配说明**: 云阁不允许配置文件/YAML，也不允许加载时 `expect`/panic。
//!   统一 `from_env() -> Result<AppConfig, ConfigError>`；敏感值用 `Secret` 包装；
//!   同一后缀 `YUNGE_*` 与 `YG_*` 同时设置且值不同必须报错，不静默取一。
//!   这里只给最小骨架，完整变量清单以 `48` 为准。

use std::env;
use std::fmt;

#[derive(Debug, Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Missing { key: String },
    Invalid { key: String, reason: String },
    Conflict { long_key: String, short_key: String },
}

impl std::error::Error for ConfigError {}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { key } => write!(f, "missing required env var: {key}"),
            Self::Invalid { key, reason } => write!(f, "invalid env var {key}: {reason}"),
            Self::Conflict { long_key, short_key } => write!(
                f,
                "conflicting env vars: {long_key} and {short_key} are both set with different values"
            ),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub port: u16,
    pub database_url: String,
    pub jwt_secret: Secret,
}

fn read_aliased(suffix: &str) -> Result<Option<String>, ConfigError> {
    let long_key = format!("YUNGE_{suffix}");
    let short_key = format!("YG_{suffix}");
    let long = env::var(&long_key).ok();
    let short = env::var(&short_key).ok();

    match (long, short) {
        (Some(a), Some(b)) if a != b => Err(ConfigError::Conflict {
            long_key,
            short_key,
        }),
        (Some(v), _) | (None, Some(v)) => Ok(Some(v)),
        (None, None) => Ok(None),
    }
}

fn parse_port() -> Result<u16, ConfigError> {
    match env::var("PORT") {
        Ok(raw) => raw.parse().map_err(|e| ConfigError::Invalid {
            key: "PORT".into(),
            reason: format!("{e}"),
        }),
        Err(_) => Ok(3000),
    }
}

impl AppConfig {
    /// 唯一读取环境变量的入口；启动失败即进程退出，不降级。
    pub fn from_env() -> Result<Self, ConfigError> {
        let port = parse_port()?;

        let database_url = env::var("DATABASE_URL").map_err(|_| ConfigError::Missing {
            key: "DATABASE_URL".into(),
        })?;
        if database_url.trim().is_empty() {
            return Err(ConfigError::Invalid {
                key: "DATABASE_URL".into(),
                reason: "must not be empty".into(),
            });
        }

        let jwt_secret = read_aliased("JWT_SECRET")?.ok_or_else(|| ConfigError::Missing {
            key: "YUNGE_JWT_SECRET".into(),
        })?;
        if jwt_secret.len() < 32 || jwt_secret.contains("replace-with") {
            return Err(ConfigError::Invalid {
                key: "YUNGE_JWT_SECRET".into(),
                reason: "must be >= 32 bytes high-entropy secret".into(),
            });
        }

        Ok(Self {
            port,
            database_url,
            jwt_secret: Secret::new(jwt_secret),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_never_prints_value() {
        let s = Secret::new("super-secret".into());
        assert_eq!(s.to_string(), "[REDACTED]");
        assert_eq!(format!("{s:?}"), "Secret(\"[REDACTED]\")");
    }
}
