//! 参考代码：分层配置加载
//!
//! > ⚠️ **历史方案（已被取代）**：`55` D-52 / `48` 已定「环境变量唯一契约」，
//! > 禁止 YAML/config crate；请使用 `env_config_failfast.rs`。本文件仅保留作对比。
//!
//! - **对齐**: 本代码是对 `openclosed-org/axum-harness` 和 `Dub.co` 项目中配置管理模式的 Rust 实现。
//!   - **源项目路径**: `/home/li/book/reference/projects/workspace/axum-harness/packages/config/`, `/home/li/book/reference/projects/news-ui/dub/apps/web/env.mjs`
//!   - **核心思想**:
//!     1. (`axum-harness`): 使用 `figment` 或 `config` crate 从多个源（文件、环境变量）分层加载配置。
//!     2. (`Dub.co`): 在应用启动时，对加载后的配置进行类型和逻辑的严格校验。
//!   - **本项目适配**: 使用 `config` crate 完整实现了“默认配置 -> 环境配置 -> 本地配置 -> 环境变量”的分层加载逻辑，并增加了一个 `validate()` 方法来对关键配置进行业务校验，结合了两个项目的优点。
//!
//! - **目的**:
//!   - 提供一个灵活、强大且类型安全的配置管理方案。
//!   - 将配置错误从“运行时随机失败”提前到“启动时立刻报错”。

use config::{Config, ConfigError, Environment, File};
use serde::Deserialize;
use std::env;

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct ServerConfig {
    pub port: u16,
    pub body_limit_bytes: usize,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct DatabaseConfig {
    pub url: String,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    // ... 其他配置
}

impl AppConfig {
    /// 加载并合并配置
    pub fn new() -> Result<Self, ConfigError> {
        let run_mode = env::var("RUN_MODE").unwrap_or_else(|_| "development".into());

        let s = Config::builder()
            // 1. 从默认配置文件开始
            .add_source(File::with_name("config/default"))
            // 2. 根据运行环境覆盖
            //    例如 `RUN_MODE=production` 会加载 `config/production.yaml`
            .add_source(File::with_name(&format!("config/{}", run_mode)).required(false))
            // 3. 从本地配置文件覆盖（这个文件不应提交到 git）
            .add_source(File::with_name("config/local").required(false))
            // 4. 从环境变量覆盖
            //    例如 `APP_SERVER_PORT=9000` 会覆盖 `server.port`
            .add_source(Environment::with_prefix("app").separator("_"))
            .build()?;

        // 将配置反序列化到 AppConfig 结构体中
        s.try_deserialize()
    }

    /// 校验配置的业务逻辑
    pub fn validate(&self) -> Result<(), anyhow::Error> {
        // 示例：确保数据库 URL 被正确设置
        if self.database.url.is_empty() {
            anyhow::bail!("数据库 URL (APP_DATABASE_URL) 不能为空");
        }
        // ... 其他校验逻辑
        Ok(())
    }
}

/*
--- 使用示例 ---

// 在 main.rs 中:
fn main() -> Result<(), anyhow::Error> {
    // 1. 加载配置
    let config = AppConfig::new().expect("配置加载失败");

    // 2. 校验配置
    if let Err(e) = config.validate() {
        eprintln!("配置错误: {}", e);
        std::process::exit(1);
    }

    // ... 启动服务器 ...
    Ok(())
}

--- 目录结构 ---
/
├── config/
│   ├── default.yaml
│   ├── production.yaml
│   └── local.yaml (在 .gitignore 中)
├── src/
│   └── main.rs
└── Cargo.toml

--- config/default.yaml ---
server:
  port: 8080
  body_limit_bytes: 209715200 # 200MB

database:
  url: "" # 必须由环境变量提供

*/
