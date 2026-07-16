//! 应用配置，阶段 1 只包含服务端口。

/// 顶层配置
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database_url: String,
}

/// 服务器相关配置
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// 监听端口，默认 3000，可通过 PORT 环境变量覆盖
    pub port: u16,
}

impl AppConfig {
    /// 从环境变量加载配置（阶段 2：增加 DATABASE_URL）
    pub fn from_env() -> Self {
        let port = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(3000);

        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite:book-server.db?mode=rwc".to_string());

        Self {
            server: ServerConfig { port },
            database_url,
        }
    }
}
