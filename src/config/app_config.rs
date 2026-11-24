//! 应用配置 — 分层加载
//!
//! 参考: 48-配置管理实现.md, reference/reference-code/config_loader.rs

/// 顶层配置
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database_url: String,
    /// JWT 签名密钥（生产环境必须通过环境变量设置）
    pub jwt_secret: String,
    /// bcrypt 哈希成本（默认 12，测试可用 4）
    pub bcrypt_cost: u32,
    /// 书籍实体文件根目录（默认 data/books）
    pub data_dir: String,
}

/// 服务器相关配置
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// 监听端口，默认 3000，可通过 PORT 环境变量覆盖
    pub port: u16,
}

impl AppConfig {
    /// 从环境变量加载配置
    pub fn from_env() -> Self {
        let port = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(3000);

        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite:yunge.db?mode=rwc".to_string());

        // JWT 密钥：生产环境必须设置 YUNGE_JWT_SECRET 环境变量
        let jwt_secret = std::env::var("YUNGE_JWT_SECRET")
            .unwrap_or_else(|_| "yunge-dev-secret-change-me-in-production".to_string());

        // bcrypt cost：默认 12，测试环境可通过 YUNGE_BCRYPT_COST=4 加速
        let bcrypt_cost = std::env::var("YUNGE_BCRYPT_COST")
            .ok()
            .and_then(|c| c.parse::<u32>().ok())
            .unwrap_or(12);

        let data_dir = std::env::var("YUNGE_DATA_DIR").unwrap_or_else(|_| "data/books".into());

        if jwt_secret == "yunge-dev-secret-change-me-in-production" {
            tracing::warn!("⚠️  使用默认 JWT 密钥，生产环境请设置 YUNGE_JWT_SECRET 环境变量");
        }

        Self {
            server: ServerConfig { port },
            database_url,
            jwt_secret,
            bcrypt_cost,
            data_dir,
        }
    }
}
