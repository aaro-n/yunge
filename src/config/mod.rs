//! 配置模块：加载和验证应用配置
//!
//! 从环境变量读取；Argon2id 参数见 `55` D-51 / `48`。

pub mod app_config;
pub use app_config::{AppConfig, Argon2Config};
