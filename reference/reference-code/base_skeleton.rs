//! 参考模式：云阁基座启动骨架（整合成熟项目做法，按 `79` 拆分到 `src/base/` 与 `src/main.rs`）
//!
//! - **来源**:
//!   - https://github.com/launchbadge/realworld-axum-sqlx
//!     - `src/main.rs`（`PgPoolOptions` + `sqlx::migrate!`）
//!     - `src/http/mod.rs`（薄 `ApiContext`）
//!     - `src/http/error.rs`（统一错误/5xx 不泄露）
//!     - `src/http/extractor.rs`（`FromRequestParts` 认证）
//!   - https://github.com/microsoft/task-list.rs（`api/src/lib.rs` 组合根、`api/src/error.rs` RFC 7807）
//!   - https://github.com/kigawas/clean-axum（`app/src/state.rs` 小 `AppState`、`api/src/init.rs` 启动顺序）
//!   - https://github.com/stumpapp/stump（`apps/server/src/utils/signal.rs` 优雅关闭）
//!   - https://github.com/AngusGMorrison/realworld-go（`middleware/request_id.go` Request-ID）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1/§2.1a、`55` D-45/D-51/D-52/D-53、
//!   `48-配置管理实现.md`、`43-错误处理策略.md`
//! - **适配说明**: 这是整合示意，实际代码按 `79` 拆分：
//!   `base/config.rs`、`base/error.rs`、`base/log.rs`、`base/database.rs`、
//!   `base/storage.rs`、`base/auth.rs`、`base/state.rs`、`src/api/{routes,middleware}.rs`、`src/main.rs`。
//!   P0 不引入 DI 容器/事件总线/Redis/Repository trait；启动失败即退出（不降级）。
//!
//! 依赖示意（版本以根 `Cargo.toml` 为准）：
//! axum 0.8, sqlx 0.9(postgres), tokio, tracing-subscriber, thiserror, anyhow,
//! jsonwebtoken 9, uuid, dotenvy, aws-sdk-s3。

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use thiserror::Error;
use tracing::Instrument;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

// ── config.rs ─────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(value)
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required env var: {0}")]
    Missing(String),
    #[error("invalid env var {key}: {reason}")]
    Invalid { key: String, reason: String },
}

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub jwt_secret: Secret,
    pub s3_endpoint: String,
    pub s3_bucket: String,
}

impl Config {
    /// 环境变量唯一入口；缺失/非法/生产默认密钥 → 启动失败（不 `expect`/panic）。
    /// 变量契约见 `48` / `55` D-52（`PORT`、`DATABASE_URL`、`YUNGE_*`/`YG_*`）。
    pub fn from_env() -> Result<Self, ConfigError> {
        let port = match std::env::var("PORT") {
            Ok(raw) => raw.parse().map_err(|e| ConfigError::Invalid {
                key: "PORT".into(),
                reason: format!("{e}"),
            })?,
            Err(_) => 3000,
        };
        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| ConfigError::Missing("DATABASE_URL".into()))?;
        let jwt_secret = std::env::var("YUNGE_JWT_SECRET")
            .or_else(|_| std::env::var("YG_JWT_SECRET"))
            .map_err(|_| ConfigError::Missing("YUNGE_JWT_SECRET".into()))?;
        if jwt_secret.len() < 32 {
            return Err(ConfigError::Invalid {
                key: "YUNGE_JWT_SECRET".into(),
                reason: "must be >= 32 bytes".into(),
            });
        }
        let s3_endpoint = std::env::var("YUNGE_S3_ENDPOINT")
            .map_err(|_| ConfigError::Missing("YUNGE_S3_ENDPOINT".into()))?;
        let s3_bucket = std::env::var("YUNGE_S3_BUCKET")
            .map_err(|_| ConfigError::Missing("YUNGE_S3_BUCKET".into()))?;

        Ok(Self {
            port,
            database_url,
            jwt_secret: Secret::new(jwt_secret),
            s3_endpoint,
            s3_bucket,
        })
    }
}

// ── error.rs ──────────────────────────────────────────────────────────────

#[derive(Debug, Error)]
pub enum AppError {
    #[error("unauthorized")]
    Unauthorized,
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Validation(String),
    #[error("database error")]
    Database(#[from] sqlx::Error),
    #[error("internal error")]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    fn status(&self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::Database(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

#[derive(Serialize)]
struct ProblemDetails {
    #[serde(rename = "type")]
    type_uri: &'static str,
    title: &'static str,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        if status.is_server_error() {
            tracing::error!(error = ?self, "server error");
        }
        let detail = match &self {
            Self::Validation(msg) => Some(msg.clone()),
            _ => None,
        };
        let body = ProblemDetails {
            type_uri: "about:blank",
            title: status.canonical_reason().unwrap_or("Error"),
            status: status.as_u16(),
            detail,
        };
        let mut res = (status, Json(body)).into_response();
        res.headers_mut().insert(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        res
    }
}

// ── log.rs（不依赖 axum；X-Request-Id 在 api/middleware.rs）───────────────

fn init_tracing() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "yunge_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
}

// ── database.rs ───────────────────────────────────────────────────────────

async fn init_db(cfg: &Config) -> Result<PgPool, AppError> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| AppError::Internal(anyhow::Error::new(e)))?;
    Ok(pool)
}

// ── storage.rs（薄边界；实现细节见 storage_accessor_boundary.rs）──────────

#[derive(Clone)]
pub struct Storage {
    #[allow(dead_code)]
    bucket: Arc<str>,
}

impl Storage {
    fn from_config(cfg: &Config) -> Result<Self, AppError> {
        // 实际构造 aws_sdk_s3::Client（见 storage_accessor_boundary.rs）；
        // 这里只保留骨架里的装配位置。
        if cfg.s3_endpoint.is_empty() || cfg.s3_bucket.is_empty() {
            return Err(AppError::Internal(anyhow::anyhow!(
                "S3 config must not be empty"
            )));
        }
        Ok(Self {
            bucket: Arc::from(cfg.s3_bucket.as_str()),
        })
    }
}

// ── auth.rs + api/middleware.rs ───────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct UserContext {
    pub user_id: i64,
}

#[derive(Deserialize)]
struct Claims {
    uid: i64,
    exp: usize,
}

impl FromRequestParts<AppState> for UserContext {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let value = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;

        let data = decode::<Claims>(
            value,
            &DecodingKey::from_secret(state.config.jwt_secret.expose().as_bytes()),
            &Validation::new(jsonwebtoken::Algorithm::HS256),
        )
        .map_err(|_| AppError::Unauthorized)?;

        Ok(UserContext {
            user_id: data.claims.uid,
        })
    }
}

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

async fn request_id_middleware(mut req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get(&REQUEST_ID)
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let span = tracing::info_span!(
        "http_request",
        request_id = %id,
        method = %req.method(),
        path = %req.uri().path()
    );
    let mut res = next.run(req).instrument(span).await;
    if let Ok(v) = HeaderValue::from_str(&id) {
        res.headers_mut().insert(REQUEST_ID, v);
    }
    res
}

// ── state.rs + api/routes.rs ──────────────────────────────────────────────

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: PgPool,
    pub storage: Arc<Storage>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        // feature router：features::documents::router() 等，只经公开接口组合
        .route("/api/v1/documents", get(list_documents))
        .with_state(state)
        .layer(axum::middleware::from_fn(request_id_middleware))
}

async fn health() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn list_documents(
    user: UserContext,
    State(state): State<AppState>,
) -> Result<Json<Vec<String>>, AppError> {
    // 示例：只用 UserContext.user_id 做隔离，SQL 写在 feature 内。
    let _ = (&state, user.user_id);
    Ok(Json(Vec::new()))
}

// ── main.rs ───────────────────────────────────────────────────────────────

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

// #[tokio::main]
// async fn main() -> anyhow::Result<()> {
//     dotenvy::dotenv().ok(); // 仅开发环境需要；生产用 EnvironmentFile/环境变量
//     let config = Config::from_env()?;
//     init_tracing();
//     let port = config.port;
//     let db = init_db(&config).await?;
//     let storage = Arc::new(Storage::from_config(&config)?);
//     let state = AppState { config: Arc::new(config), db, storage };
//     let app = build_router(state);
//     let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
//     axum::serve(listener, app)
//         .with_graceful_shutdown(shutdown_signal())
//         .await?;
//     Ok(())
// }
