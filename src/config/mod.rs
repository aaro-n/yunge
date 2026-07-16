//! 配置模块：加载和验证应用配置
//!
//! 阶段 1 最小版：仅从环境变量读取服务器端口，其余全用合理默认值。

pub mod app_config;
pub use app_config::AppConfig; // ServerConfig 供后续阶段使用
