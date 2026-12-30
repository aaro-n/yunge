//! 参考模式：JWT 撤销（SecurityStamp / token_version）+ 禁用用户校验 + Argon2 并发闸门
//! （REFERENCE_ONLY；**2026-12-30 已采纳**，见 `55` D-57 / `15` §零）
//!
//! - **来源**:
//!   - https://github.com/Kareadita/Kavita（commit `7acdd6beb24dac96c775f9f88b48868234e19efe`，
//!     v0.9.2.2，GPL-3.0，**行为参考，不复制代码**）
//!     - `Kavita.Server/Controllers/AccountController.cs`
//!       - L184-235 `RegisterFirstUser`：仅当不存在 Admin 时允许创建第一个管理员，否则拒绝
//!       - L250-300 `Login`：无 LoginRole 拒绝（禁用账号）；`CheckPasswordSignInAsync(..., lockoutOnFailure: true)`；
//!         触发锁定时 `UpdateSecurityStampAsync`
//!       - L115-175 `UpdatePassword`：改密默认更新 SecurityStamp；`LogoutOtherDevices=false` 时恢复旧 stamp 保留现有登录
//!     - `Kavita.Services/TokenService.cs`：JWT claims 含 `SecurityStamp`
//!     - `Kavita.Server/Helpers/JwtBearerEventsHelper.cs`：验签后再查 DB：用户存在 + 具备 Login/Admin 角色 +
//!       `stampClaim == securityStamp`；不一致即 `ctx.Fail(...)`（不依赖 Redis/黑名单，改密/禁用即时失效）
//!   - 对照：`stump`（本地 full clone）用 `tower_sessions` + JWT access/refresh（refresh 的 `jti` 存 DB，单次使用），
//!     并在 JWT 中间件按 uid 查用户（非 deleted、非 locked；`apps/server/src/middleware/auth.rs:334-363`）——即同样每请求查 DB，只是没有 stamp；
//!     其首个用户 `is_server_owner=true`（`routers/api/v2/auth.rs:378-440`），失败登录 24h≥9 次锁定；密码哈希用 bcrypt。
//!   - 对照：`zino`（本地 clone）用 JWT access/refresh + `Argon2::default()`（`zino-core/src/crypto/password.rs`），无 DB stamp 检查。
//!   - 评审意见（2026-12-29）：登录/注册需速率限制；Argon2id 必须 `spawn_blocking` 且独立信号量限并发
//! - **对应蓝图**: `15-认证与安全.md` §零、`79` §2.1（`auth.rs`/`middleware.rs`）、`55` D-04/D-48/D-51/D-57
//! - **适配说明 / 已拍板（2026-12-30，`55` D-57）**:
//!   - **已采纳本模式**：`users` 加 `token_version BIGINT NOT NULL DEFAULT 0` 与 `is_active NOT NULL DEFAULT true`；
//!     签发 JWT 时写 claim `tv`；提取器按 `uid` 查主键 `token_version, is_active`，不匹配/禁用 → 401。
//!     改密/禁用时 `token_version += 1` / `is_active=false` 即可撤销全部设备；无需 Redis/黑名单。
//!     代价：每个认证请求多一次主键查询（PG 独立 VPS，P0 规模可接受）。
//!   - 登出语义已明确：客户端清 token，`POST /api/v1/auth/logout` 返回 204，旧 token 到 exp（≤24h）前
//!     仍有效；需立即失效走改密/禁用递增 `tv`。
//!   - 首个管理员：已采纳 Kavita `RegisterFirstUser` 的“仅零用户时开放”，事务内加锁/唯一约束防并发注册；
//!     之后关闭公开注册；生产迁移不建种子用户（D-48）。
//!   - Argon2id：`spawn_blocking` + `Arc<Semaphore>`（应用节点 1 vCPU/512MB，初始 permits=1，实测后调）；
//!     Semaphore 只限并发，不替代登录/注册速率限制（内存限流如 `15` 的 5 次/15 分钟/IP）。
//!
//! 状态：🔲 REFERENCE_ONLY（未编译、未接入；契约已于 2026-12-30 采纳，落地见 `15` §零与 `79`）

use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::base::auth::UserContext;
use crate::base::error::AppError;
use crate::AppState;

const BEARER_PREFIX: &str = "Bearer ";

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    /// 主键（隔离只认 uid，`55` D-06）
    uid: i64,
    sub: String,
    exp: usize,
    /// token_version（2026-12-30 已采纳；对应 Kavita `SecurityStamp`，见 `55` D-57）
    tv: i64,
}

/// 在 `src/api/middleware.rs` 的 extractor 里，验签后再做一次主键校验。
/// 2026-12-30 已拍板采纳（`55` D-57）：这是“可撤销 JWT”与纯无状态 JWT 的分水岭。
impl FromRequestParts<AppState> for UserContext {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix(BEARER_PREFIX))
            .ok_or(AppError::Unauthorized)?;

        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(state.config.jwt_secret.expose().as_bytes()),
            &Validation::new(jsonwebtoken::Algorithm::HS256),
        )
        .map_err(|_| AppError::Unauthorized)?;

        let claims = data.claims;
        let row: Option<(i64, bool)> =
            sqlx::query_as("SELECT token_version, is_active FROM users WHERE id = $1")
                .bind(claims.uid)
                .fetch_optional(&state.db)
                .await?;

        match row {
            Some((token_version, true)) if token_version == claims.tv => Ok(UserContext {
                user_id: claims.uid,
                username: claims.sub,
            }),
            _ => Err(AppError::Unauthorized),
        }
    }
}

/// Argon2id 并发闸门：`spawn_blocking` 防止阻塞 Tokio worker，Semaphore 限制同时进行的
/// 内存型哈希次数（Argon2id `m=19456KiB` ≈ 19MiB/次，应用节点整机 512MB）。
/// 调用方仍需在 handler 层做登录/注册限流。具体参数以 VPS 实测为准（`55` D-51）。
#[derive(Clone)]
pub struct PasswordGate {
    semaphore: Arc<Semaphore>,
}

impl PasswordGate {
    pub fn new(permits: usize) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(permits.max(1))),
        }
    }

    pub async fn hash(&self, password: String) -> Result<String, AppError> {
        let _permit: OwnedSemaphorePermit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal(anyhow::anyhow!("password gate closed")))?;

        // `hash_password` 内部使用 argon2 0.6：Argon2id, m=19456, t=2, p=1（从配置读取）。
        tokio::task::spawn_blocking(move || hash_password(&password))
            .await
            .map_err(|_| AppError::Internal(anyhow::anyhow!("password hash task join error")))?
    }
}

fn hash_password(password: &str) -> Result<String, AppError> {
    // 实际实现见 `src/features/auth/`（Argon2id + PHC string）；此处仅示意外部签名。
    let _ = password;
    Err(AppError::Internal(anyhow::anyhow!(
        "placeholder: wire up argon2 hashing in feature module"
    )))
}
