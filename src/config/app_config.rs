//! 应用配置，阶段 1 只包含服务端口。

/// 顶层配置
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
}

/// 服务器相关配置
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// 监听端口，默认 3000，可通过 PORT 环境变量覆盖
    pub port: u16,
}

impl AppConfig {
    /// 从环境变量加载配置（阶段 1 最小版）
    pub fn from_env() -> Self {
        let port = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(3000);

        Self {
            server: ServerConfig { port },
        }
    }
}
