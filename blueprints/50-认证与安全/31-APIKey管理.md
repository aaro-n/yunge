# API Key 管理 — 端点 + UI 状态机 + 安全细节

> **定位**：补完 `15-认证与安全.md` 中只占 6 行的 API Key 设计。覆盖 Komga / Kavita 都有的完整 Key 管理界面。
> **设计原则**：明文 Key 只展示一次，服务端只存哈希；Key 可命名、可撤销、可设置过期；权限可绑定到用户。
> **参考基准**：
> - [Komga](https://github.com/gotson/komga) `ApiKeyController`（Kotlin）
> - [Kavita](https://github.com/Kareadita/Kavita.git) `AuthKey`（C#）
> - Calibre-Web 无 API Key 体系（不学）。
> **更新日期**：2026-07-14
>
> **历史/阶段说明（2026-12-31）**：本文为旧版 API Key 设计草案；文中 Session 鉴权、`try_session` 及旧 `src/...` 分层示例均已废弃（`55` D-04/D-45/D-54），不代表现行实现。现行认证以 `15-认证与安全.md`（§零 P0 现行认证契约）与 `55` 为准：春节 P0 使用 JWT Bearer（JWT HS256，按 `uid` 校验 `token_version`/`is_active`）；API Key 属 P1 后续能力（`15` §零：API Key 为 P1，P0 只使用 JWT）。不得按本文 Session 示例实现。

---

## 一、调研结论

| 项目 | Key 形态 | 存储 | 命名 | 撤销 | 过期 | 权限 |
|------|---------|------|------|------|------|------|
| **Komga** ⭐ | UUID 去横线 32 字符 | SHA256 | ✅ name | ✅ | ✅ expires_at | 绑定用户 + 角色 |
| **Kavita** | UUID 带横线 36 字符 | SHA256 | ✅ name | ✅ | ✅ expires_at | 绑定用户 + 可限定 IP |
| Calibre-Web | ❌ 无 | — | — | — | — | — |
| **本项目** | UUID 去横线 32 字符 | SHA256 | ✅ | ✅ | ✅ | 绑定用户 |

**唯一关键决策**：明文只展示一次。

---

## 二、API 端点（与 15-认证与安全.md 对齐）

### 2.1 端点清单

| 方法 | 路径 | 鉴权 | 说明 |
|------|------|------|------|
| **GET** | `/api/v1/auth/api-keys` | Session | 列出当前用户的所有 Key（仅元数据，不含明文） |
| **POST** | `/api/v1/auth/api-keys` | Session | 创建新 Key，**响应包含完整明文（仅此一次）** |
| **DELETE** | `/api/v1/auth/api-keys/{id}` | Session | 撤销 Key（软删除：is_active=false） |
| **PATCH** | `/api/v1/auth/api-keys/{id}` | Session | 重命名 / 设置过期 |
| **GET** | `/api/v1/auth/api-keys/{id}/usage` | Session | 查看使用统计（最近 100 次调用） |

### 2.2 创建 Key 响应

```json
{
  "id": 42,
  "name": "我的 KOReader",
  "key": "a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6",
  "key_prefix": "a1b2c3d4",
  "created_at": "2026-07-14T10:00:00Z",
  "expires_at": "2027-07-14T10:00:00Z",
  "warning": "请妥善保存，刷新页面后无法再查看完整明文"
}
```

### 2.3 列表 Key 响应（不含明文）

```json
{
  "items": [
    {
      "id": 42,
      "name": "我的 KOReader",
      "key_prefix": "a1b2c3d4****",
      "last_used_at": "2026-07-14T09:30:00Z",
      "last_used_ip": "192.168.1.100",
      "expires_at": "2027-07-14T10:00:00Z",
      "is_active": true,
      "created_at": "2026-07-14T10:00:00Z"
    }
  ]
}
```

---

## 三、Rust 实现

### 3.1 领域模型

```rust
// src/domain/api_key.rs

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// API Key 完整记录（含哈希，明文不出数据库）
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: i32,
    pub user_id: i32,
    /// SHA256(明文) → 64 字符
    pub key_hash: String,
    /// 明文前 8 字符（用于 UI 展示）
    pub key_prefix: String,
    /// 用户命名
    pub name: String,
    pub last_used_at: Option<DateTime<Utc>>,
    pub last_used_ip: Option<String>,
    /// NULL = 永不过期
    pub expires_at: Option<DateTime<Utc>>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

/// 创建请求
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiKeyInput {
    pub name: String,
    /// 可选过期时间，None = 永不过期
    pub expires_at: Option<DateTime<Utc>>,
}

/// 列表响应（不含 hash 和明文）
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyView {
    pub id: i32,
    pub name: String,
    pub key_prefix: String,
    pub last_used_at: Option<DateTime<Utc>>,
    pub last_used_ip: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

impl From<ApiKey> for ApiKeyView {
    fn from(k: ApiKey) -> Self {
        Self {
            id: k.id,
            name: k.name,
            key_prefix: format!("{}****", &k.key_prefix),
            last_used_at: k.last_used_at,
            last_used_ip: k.last_used_ip,
            expires_at: k.expires_at,
            is_active: k.is_active,
            created_at: k.created_at,
        }
    }
}

/// 创建响应（一次性含明文）
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyCreated {
    #[serde(flatten)]
    pub view: ApiKeyView,
    /// 完整明文（仅此一次）
    pub key: String,
    pub warning: &'static str,
}
```

### 3.2 仓库 trait

```rust
// src/repository/api_key_repo.rs

use async_trait::async_trait;
use crate::domain::api_key::ApiKey;
use crate::util::errors::AppError;

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ApiKeyRepo: Send + Sync {
    /// 通过明文查找（认证用）
    async fn find_by_plain_text(&self, plain: &str) -> Result<Option<ApiKey>, AppError>;

    /// 列出用户的所有 Key
    async fn list_by_user(&self, user_id: i32) -> Result<Vec<ApiKey>, AppError>;

    /// 插入新 Key
    async fn create(&self, key: &ApiKey) -> Result<ApiKey, AppError>;

    /// 软删除（撤销）
    async fn revoke(&self, id: i32, user_id: i32) -> Result<(), AppError>;

    /// 记录使用情况
    async fn record_usage(&self, id: i32, ip: &str) -> Result<(), AppError>;

    /// 重命名 / 更新过期
    async fn update(&self, id: i32, user_id: i32,
        name: Option<String>, expires_at: Option<Option<DateTime<Utc>>>
    ) -> Result<ApiKey, AppError>;
}
```

### 3.3 生成 Key 明文 + 哈希

```rust
// src/util/api_key.rs

use rand::Rng;
use sha2::{Sha256, Digest};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

/// 生成 32 字符 Key 明文
pub fn generate_api_key() -> String {
    let mut bytes = [0u8; 24]; // 24 字节 → 32 字符 base64
    rand::thread_rng().fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// 计算 SHA256 哈希（存数据库）
pub fn hash_api_key(plain: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(plain.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// 提取前 8 字符用于 UI 展示
pub fn key_prefix(plain: &str) -> String {
    plain.chars().take(8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_length_32() {
        let key = generate_api_key();
        assert_eq!(key.len(), 32);
        assert!(key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn test_hash_deterministic() {
        let plain = "abc123";
        let h1 = hash_api_key(plain);
        let h2 = hash_api_key(plain);
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64); // SHA256 hex
    }
}
```

### 3.4 Service 层

```rust
// src/service/api_key_service.rs

use crate::domain::api_key::*;
use crate::repository::api_key_repo::ApiKeyRepo;
use crate::util::api_key::{generate_api_key, hash_api_key, key_prefix};
use crate::util::errors::AppError;

pub struct ApiKeyService<R: ApiKeyRepo> {
    repo: R,
    user_repo: Box<dyn UserRepo>,
}

impl<R: ApiKeyRepo> ApiKeyService<R> {
    /// 创建 Key
    pub async fn create(&self, user_id: i32, input: CreateApiKeyInput) -> Result<ApiKeyCreated, AppError> {
        if input.name.trim().is_empty() {
            return Err(AppError::BadRequest("name 不能为空".into()));
        }
        if input.name.len() > 100 {
            return Err(AppError::BadRequest("name 长度 ≤ 100".into()));
        }

        let plain = generate_api_key();
        let prefix = key_prefix(&plain);
        let hash = hash_api_key(&plain);

        let key = ApiKey {
            id: 0, // 由 DB 分配
            user_id,
            key_hash: hash,
            key_prefix: prefix,
            name: input.name.trim().to_string(),
            last_used_at: None,
            last_used_ip: None,
            expires_at: input.expires_at,
            is_active: true,
            created_at: chrono::Utc::now(),
        };
        let saved = self.repo.create(&key).await?;

        Ok(ApiKeyCreated {
            view: saved.into(),
            key: plain,
            warning: "请妥善保存，刷新页面后无法再查看完整明文",
        })
    }

    /// 验证 Key（中间件调用）
    pub async fn authenticate(&self, plain: &str, ip: &str) -> Result<Option<i32>, AppError> {
        let key = match self.repo.find_by_plain_text(plain).await? {
            Some(k) => k,
            None => return Ok(None),
        };

        if !key.is_active {
            return Ok(None);
        }
        if let Some(exp) = key.expires_at {
            if chrono::Utc::now() > exp {
                return Ok(None);
            }
        }
        // 异步记录使用（不阻塞）
        let repo = self.repo.clone();
        let id = key.id;
        let ip = ip.to_string();
        tokio::spawn(async move {
            if let Err(e) = repo.record_usage(id, &ip).await {
                tracing::debug!(error = %e, "api_key_usage_record_failed");
            }
        });
        Ok(Some(key.user_id))
    }

    /// 撤销
    pub async fn revoke(&self, user_id: i32, key_id: i32) -> Result<(), AppError> {
        self.repo.revoke(key_id, user_id).await
    }

    /// 列出
    pub async fn list(&self, user_id: i32) -> Result<Vec<ApiKeyView>, AppError> {
        let keys = self.repo.list_by_user(user_id).await?;
        Ok(keys.into_iter().map(Into::into).collect())
    }
}
```

### 3.5 Handler

```rust
// src/handler/api_key_handler.rs

use axum::{extract::State, Json, Extension, http::StatusCode};
use crate::service::api_key_service::ApiKeyService;
use crate::domain::api_key::*;
use crate::util::errors::AppError;

pub async fn create_api_key(
    State(svc): State<Arc<ApiKeyService>>,
    Extension(user): Extension<UserContext>,
    Json(input): Json<CreateApiKeyInput>,
) -> Result<(StatusCode, Json<ApiKeyCreated>), AppError> {
    let created = svc.create(user.user_id, input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn list_api_keys(
    State(svc): State<Arc<ApiKeyService>>,
    Extension(user): Extension<UserContext>,
) -> Result<Json<Vec<ApiKeyView>>, AppError> {
    let keys = svc.list(user.user_id).await?;
    Ok(Json(keys))
}

pub async fn delete_api_key(
    State(svc): State<Arc<ApiKeyService>>,
    Extension(user): Extension<UserContext>,
    axum::extract::Path(id): axum::extract::Path<i32>,
) -> Result<StatusCode, AppError> {
    svc.revoke(user.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_api_key(
    State(svc): State<Arc<ApiKeyService>>,
    Extension(user): Extension<UserContext>,
    axum::extract::Path(id): axum::extract::Path<i32>,
    Json(input): Json<UpdateApiKeyInput>,
) -> Result<Json<ApiKeyView>, AppError> {
    let updated = svc.update(user.user_id, id, input).await?;
    Ok(Json(updated.into()))
}
```

---

## 四、中间件集成

与 `15-认证与安全.md` 的 auth 中间件互补：

```rust
// src/middleware/auth.rs 中的认证优先级

pub async fn require_auth(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    // 1. 优先 Session
    if let Some(user) = try_session(&state, &req).await? {
        req.extensions_mut().insert(user);
        return Ok(next.run(req).await);
    }

    // 2. 再试 X-API-Key
    if let Some(key) = req.headers().get("X-API-Key").and_then(|v| v.to_str().ok()) {
        if let Some(user_id) = state.api_key_service
            .authenticate(key, client_ip(&req)).await?
        {
            let user = state.user_service.find_by_id(user_id).await?;
            req.extensions_mut().insert(user);
            return Ok(next.run(req).await);
        }
    }

    // 3. 兜底：URL 路径 API Key（OPDS/KOReader/Kobo）
    if let Some(user_id) = try_url_api_key(&state, &req).await? {
        let user = state.user_service.find_by_id(user_id).await?;
        req.extensions_mut().insert(user);
        return Ok(next.run(req).await);
    }

    Err(AppError::Unauthorized("需要登录".into()))
}
```

---

## 五、安全细节

### 5.1 哈希存储

| 字段 | 内容 | 用途 |
|------|------|------|
| `key_hash` | SHA256(明文) | 认证时比对 |
| `key_prefix` | 明文前 8 字符 | UI 展示，让用户识别"是哪把钥匙" |
| ❌ **不存** | 完整明文 | 数据库泄露也不影响 |

**为什么用 SHA256 而不是 bcrypt？**
- API Key 是 192 位随机（24 字节 base64）→ 已具备足够熵
- SHA256 计算快（<1μs），适合每次请求都验证
- bcrypt 适合低熵密码（人类密码）

### 5.2 限流保护

API Key 认证失败也要限流，防止暴力枚举：

```rust
// src/util/api_key.rs

pub async fn check_brute_force(redis: &mut Connection, ip: &str) -> Result<(), AppError> {
    let key = format!("rate:apikey:{}", ip);
    let attempts: u32 = redis.incr(&key, 1).await?;
    if attempts == 1 {
        redis.expire(&key, 900).await?; // 15 分钟
    }
    if attempts > 20 {
        return Err(AppError::TooManyRequests("API Key 验证失败次数过多".into()));
    }
    Ok(())
}
```

### 5.3 撤销与失效

| 场景 | 处理 |
|------|------|
| 用户主动撤销 | `is_active = false`（软删除，保留审计） |
| 过期 | 中间件检查 `expires_at > now()`，过期则视为不存在 |
| 数据库泄露 | 用户撤销所有 Key + 重新创建（无需轮换，因为 SHA256 单向） |

### 5.4 审计日志

```rust
// 每次使用都记录（脱敏后）
tracing::info!(
    user_id = key.user_id,
    key_id = key.id,
    key_name = %key.name,
    ip = %ip,
    endpoint = %req.uri().path(),
    "api_key_used"
);
```

---

## 六、前端 UI 规范（参考 Komga）

```
┌──────────────────────────────────────────────────┐
│ API Keys                                          │
├──────────────────────────────────────────────────┤
│ [+ 创建新 Key]                                    │
│                                                   │
│ 我的 KOReader        a1b2c3d4****  [重命名][撤销]  │
│ 最后使用: 2 小时前 (192.168.1.100)                  │
│ 过期: 2027-07-14                                  │
│ ─────────────────────────────────────────         │
│ 备份脚本            f9e8d7c6****  [重命名][撤销]  │
│ 最后使用: 1 天前 (10.0.0.5)                        │
│ 永不过期                                            │
└──────────────────────────────────────────────────┘
```

创建后弹窗：

```
┌──────────────────────────────────────────────────┐
│ 您的 API Key                                      │
│                                                   │
│ a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6                │
│ ┌──────────────────────────────────────────┐     │
│ │ 复制                                      │     │
│ └──────────────────────────────────────────┘     │
│                                                   │
│ ⚠️ 请妥善保存。刷新页面后无法再查看完整明文。        │
│                                                   │
│ [我已保存]                                         │
└──────────────────────────────────────────────────┘
```

---

## 七、数据库 Schema

```sql
-- 与 15-认证与安全.md 一致，此处补充索引

CREATE INDEX idx_apikeys_user ON api_keys(user_id);
CREATE INDEX idx_apikeys_hash ON api_keys(key_hash);
CREATE INDEX idx_apikeys_active ON api_keys(user_id, is_active) WHERE is_active = true;

-- 可选：使用统计表（如果需要详细审计）
CREATE TABLE api_key_usage_log (
    id BIGSERIAL PRIMARY KEY,
    api_key_id INTEGER NOT NULL REFERENCES api_keys(id) ON DELETE CASCADE,
    ip VARCHAR(45),
    endpoint VARCHAR(200),
    called_at TIMESTAMPTZ DEFAULT NOW()
);
CREATE INDEX idx_usage_log_key_time ON api_key_usage_log(api_key_id, called_at DESC);

-- 定期清理：每天删除 30 天前的日志
-- DELETE FROM api_key_usage_log WHERE called_at < NOW() - INTERVAL '30 days';
```

---

## 八、测试

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_response_contains_plain_text() {
        // 模拟创建流程，验证响应中含明文
    }

    #[test]
    fn test_list_strips_hash_and_plain() {
        // 验证列表响应不含 key_hash
    }

    #[test]
    fn test_expired_key_rejected() {
        // expires_at 过期时 authenticate 返回 None
    }

    #[test]
    fn test_revoked_key_rejected() {
        // is_active=false 时 authenticate 返回 None
    }

    #[test]
    fn test_brute_force_limit() {
        // 同一 IP 失败 20 次后返回 429
    }
}
```

---

## 九、与现有文档的关系

| 文档 | 关系 | 备注 |
|------|------|------|
| `15-认证与安全.md` | 父文档，本文档是其 API Key 部分的完整展开 | |
| `07-API接口定义.md` | 路由表与本文件一致 | |
| `06-Rust项目结构.md` | 仓库 `src/repository/api_key_repo.rs`、Service `src/service/api_key_service.rs`、Handler `src/handler/api_key_handler.rs` | — |
| `51-模块化切割方案.md` | — | repository/service/handler 模块权威归属 |
| `19-测试策略.md` | L2 服务层测试 + L3 API 集成测试 | |
