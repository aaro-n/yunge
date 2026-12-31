# WebDAV 进度同步方案 — KOReader / PocketBook / Kindle 三家兼容

> **定位**：让 KOReader、PocketBook、Kindle 等支持 WebDAV 同步的阅读器把进度直接存到本服务。
> **设计原则**：每本书对应一个 `progress.xml` 文件，每次设备同步时 PUT/GET 整个文件，零协议复杂度。
> **调研结论**：Calibre-Web 完整支持，Komga 不支持，Kavita 不支持。**本项目选择性支持**——只为 KOReader 做。
> **参考基准**：
> - [janeczku/calibre-web](https://github.com/janeczku/calibre-web.git) `cps/webdav.py` — 完整 WebDAV 实现（`GET`/`PUT`/`DELETE`/`PROPFIND`/`MKCOL`）
> - [koreader/koreader-sync-server](https://github.com/koreader/koreader-sync-server) `syncs_controller.lua` — KOReader 官方 progress.xml 格式（Lua/Pluto 序列化）
> - [gotson/komga](https://github.com/gotson/komga) `komga/src/main/kotlin/org/gotson/komga/interfaces/api/kosync/` — KOReader Sync 协议参考实现
> **更新日期**：2026-07-16
>
> **审查遗留事项（延期处理）**
>
> - **问题：** 本文 §六安全要点与 §九相关文档表仍保留 `Session/Key`、`Session + API Key` 等旧认证表述，容易被误读为现行认证实现要求。
> - **本次不修复的原因：** 春节开发计划优先保障 P0 核心功能，开发时间有限，本事项暂缓，不纳入春节 P0；本文历史表述保留不改。
> - **现行认证口径：** 以 `15-认证与安全.md`（§零 P0 现行认证契约）与 `55` D-04 为准：春节 P0 使用 JWT HS256（Bearer），API Key 为 P1 后续能力；旧 Session/`try_session` 路径已废弃，不得按 Session 实现。
> - **后续处理时机：** 推进到 WebDAV/KOReader 兼容功能的设计与实施阶段时再同步认证表述。
> - **当前状态：** 后续待办；不代表问题已经解决，也不构成当前 P0 实施要求。

---

## 一、调研结论

| 阅读器 | 同步方式 | 文档格式 | 是否值得支持 |
|--------|---------|---------|:---:|
| **KOReader** ⭐ | WebDAV | `progress.xml`（Lua/Pluto） | ✅ 必做 |
| PocketBook | WebDAV | `state.json` | 🟡 视需求 |
| Kindle | Whispernet (闭源) | 不支持 WebDAV | ❌ 不可能 |
| Readium LCP | 自有协议 | — | ❌ 不在范围 |

**结论**：本项目**只实现 KOReader WebDAV 同步**（用户量最大），PocketBook 留接口但不写实现。

---

## 二、协议规范（KOReader 视角）

KOReader 的 WebDAV 同步分三步：

```
1. 设备登录 → WebDAV 服务器返回用户根目录
2. 设备检测或创建 koreader/ 目录（MKCOL）
3. 设备 PUT 当前进度 → 写入 koreader/{doc_hash} (无任何后缀)
4. 设备 GET 对端进度 → 读取 koreader/{doc_hash} (解析内部的 Lua Table)
```

### 2.1 WebDAV 端点

🟢 **关键修复**：KOReader 客户端默认会在配置的 WebDAV 根目录下寻找或创建名为 `koreader/` 的文件夹，且同步进度的文件名是无任何后缀的书籍哈希值 `{doc_hash}`。

| 方法 | 路径 | 说明 |
|------|------|------|
| **OPTIONS** | `/webdav/` | 返回 `DAV: 1, 2` |
| **PROPFIND** | `/webdav/` | 列出用户目录 |
| **PROPFIND** | `/webdav/{user_id}/` | 列出文档目录（应含 `koreader/` 文件夹） |
| **PROPFIND** | `/webdav/{user_id}/koreader/` | 列出所有进度文件 |
| **PROPFIND** | `/webdav/{user_id}/koreader/{doc_hash}` | 查询单个文件元数据 |

> ⚠️ **排雷三十四回应**：PROPFIND 必须拒绝 `Depth: infinity`（返回 403），只允许 `Depth: 0` 和 `Depth: 1`。数千本书 + 数万条进度递归遍历会瞬间 OOM。
| **GET** | `/webdav/{user_id}/koreader/{doc_hash}` | 拉取进度 |
| **PUT** | `/webdav/{user_id}/koreader/{doc_hash}` | 推送进度 |
| **MKCOL** | `/webdav/{user_id}/koreader/` | 创建 `koreader/` 目录（首次同步时调用） |
| **DELETE** | `/webdav/{user_id}/koreader/{doc_hash}` | 删除进度 |

### 2.2 认证

```
Authorization: Basic base64(username:password)
```

- `username` = 用户邮箱或用户名
- `password` = 用户明文密码或 **API Key**（推荐用 API Key）

### 2.3 进度文件格式 (Lua Table)

🟢 **关键修复**：KOReader 客户端由 Lua 编写，其 WebDAV 同步格式并不是 XML 格式，而是由 `DataDumper` 插件生成的 **Lua 表（Table）源码文本**。如果返回 XML 或标准 JSON，客户端将完全无法解析并崩溃。

文件名：`{webdav_root}/koreader/{doc_hash}` (例如：`koreader/9f270a316c8713028fbdf8b5b78f6580`，无 `.xml` 后缀)

文件内容真实格式：

```lua
return {
    ["device"] = "KOReader-on-Kindle",
    ["device_id"] = "urn:uuid:a1b2c3d4-...",
    ["document"] = "9f270a316c8713028fbdf8b5b78f6580",
    ["percentage"] = 0.42,
    ["progress"] = "DocFragment[3]",
    ["timestamp"] = 1721037600
}
```

字段含义：

| 字段 | 必填 | 含义 |
|------|:---:|------|
| `device` | ✅ | 设备显示名 |
| `device_id` | ✅ | 设备唯一 ID |
| `document` | ✅ | 文档 partial MD5 哈希 |
| `percentage` | ✅ | 相对进度 0.0 ~ 1.0 (浮点数) |
| `progress` | ✅ | 进度定位描述 (例如页码字符串或 EPUB 的 Fragment 标识符) |
| `timestamp` | ✅ | Unix 秒级整型时间戳 |

---

## 三、参考实现：Calibre-Web

Calibre-Web 本质是通过 WebDAV 文件系统的读写来委托存储进度。我们也可以在 Rust 中通过虚拟或实体文件系统，或者使用专门的处理器拦截对 `koreader/` 目录中无后缀哈希文件的 GET/PUT 请求，并无缝地转换到我们的 PostgreSQL 数据库中，实现极速存储而不需要真正写入物理硬盘。

---

## 四、Rust 极简 Lua 表解析与序列化实现

为了免除在 Rust 中引入庞大的 Lua 虚拟机 (如 rlua / mlua) 并保证性能，可以使用以下极低成本、无安全隐患的字符串手动解析和序列化方案：

```rust
// src/sync/koreader_lua.rs

use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct KoreaderProgressLua {
    pub device: String,
    pub device_id: String,
    pub document: String,
    pub percentage: f64,
    pub progress: String,
    pub timestamp: i64,
}

impl KoreaderProgressLua {
    /// 从 Lua 序列化表（文本）反序列化
    pub fn from_lua_str(s: &str) -> Option<Self> {
        let mut map = HashMap::new();
        for line in s.lines() {
            let line = line.trim();
            // 匹配类似 ["key"] = value 模式
            if line.starts_with("[\"") {
                if let Some(eq_idx) = line.find("] = ") {
                    let key = &line[2..eq_idx - 1];
                    let mut val_part = &line[eq_idx + 4..];
                    if val_part.ends_with(',') {
                        val_part = &val_part[..val_part.len() - 1];
                    }
                    let val = if val_part.starts_with('"') && val_part.ends_with('"') {
                        val_part[1..val_part.len() - 1].to_string()
                    } else {
                        val_part.to_string()
                    };
                    map.insert(key.to_string(), val);
                }
            }
        }

        Some(KoreaderProgressLua {
            device: map.get("device").cloned().unwrap_or_default(),
            device_id: map.get("device_id").cloned().unwrap_or_default(),
            document: map.get("document").cloned().unwrap_or_default(),
            percentage: map.get("percentage").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            progress: map.get("progress").cloned().unwrap_or_default(),
            timestamp: map.get("timestamp").and_then(|v| v.parse().ok()).unwrap_or(0),
        })
    }

    /// 序列化为符合 KOReader 预期的 Lua 格式
    pub fn to_lua_str(&self) -> String {
        let mut s = String::new();
        s.push_str("return {\n");
        s.push_str(&format!("    [\"device\"] = \"{}\",\n", self.device));
        s.push_str(&format!("    [\"device_id\"] = \"{}\",\n", self.device_id));
        s.push_str(&format!("    [\"document\"] = \"{}\",\n", self.document));
        s.push_str(&format!("    [\"percentage\"] = {},\n", self.percentage));
        if self.progress.chars().all(|c| c.is_ascii_digit()) {
            s.push_str(&format!("    [\"progress\"] = {},\n", self.progress));
        } else {
            s.push_str(&format!("    [\"progress\"] = \"{}\",\n", self.progress));
        }
        s.push_str(&format!("    [\"timestamp\"] = {},\n", self.timestamp));
        s.push_str("}\n");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_koreader_lua_roundtrip() {
        let raw = r#"return {
    ["device"] = "KOReader-on-Kindle",
    ["device_id"] = "urn:uuid:a1b2c3d4",
    ["document"] = "9f270a316c8713028fbdf8b5b78f6580",
    ["percentage"] = 0.42,
    ["progress"] = "DocFragment[3]",
    ["timestamp"] = 1721037600
}"#;
        let progress = KoreaderProgressLua::from_lua_str(raw).unwrap();
        assert_eq!(progress.device, "KOReader-on-Kindle");
        assert_eq!(progress.percentage, 0.42);
        assert_eq!(progress.progress, "DocFragment[3]");
        assert_eq!(progress.timestamp, 1721037600);

        let serialized = progress.to_lua_str();
        assert!(serialized.contains("[\"device\"] = \"KOReader-on-Kindle\""));
        assert!(serialized.contains("[\"percentage\"] = 0.42"));
        assert!(serialized.contains("[\"timestamp\"] = 1721037600"));
    }
}
# 或使用 axum 直接实现（更灵活，推荐）
quick-xml = "0.36"
```

**推荐**：用 axum 自己实现 WebDAV 子集（仅 5 个方法），不引入 `webdav-handler`（依赖较重且默认是文件系统后端）。

### 4.2 领域模型

领域模型见上文 `KoreaderProgressLua` 结构体，专用于 KOReader 的 WebDAV 进度管理。所有读取到的 Lua 文本在服务层解析为 `KoreaderProgressLua`，而写入时则重新序列化为 Lua Table 字符串输出。

### 4.3 仓库

```rust
// src/repository/webdav_repo.rs

use async_trait::async_trait;
use crate::sync::koreader_lua::KoreaderProgressLua;
use crate::util::errors::AppError;

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait WebDavRepo: Send + Sync {
    /// 通过文档 partial MD5 查找
    async fn find(&self, user_id: i32, doc_hash: &str) 
        -> Result<Option<KoreaderProgressLua>, AppError>;
    
    /// 写入 / 更新
    async fn upsert(&self, user_id: i32, doc_hash: &str, 
                    progress: &KoreaderProgressLua) -> Result<(), AppError>;
    
    /// 删除
    async fn delete(&self, user_id: i32, doc_hash: &str) -> Result<(), AppError>;
}
```

### 4.4 数据库 Schema

```sql
-- WebDAV 进度表（轻量，1 行 = 1 本书，完美对齐 Lua Table 字段）
CREATE TABLE webdav_progress (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    doc_hash VARCHAR(32) NOT NULL,  -- KOReader partial MD5
    device VARCHAR(200),
    device_id VARCHAR(100),
    percentage REAL,                -- 相对进度 0.0 ~ 1.0
    progress VARCHAR(100),          -- 进度描述（DocFragment[3] 或 页码）
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(user_id, doc_hash)
);

CREATE INDEX idx_webdav_user ON webdav_progress(user_id);

-- 文档表需要补 KOReader partial MD5 字段
ALTER TABLE documents ADD COLUMN koreader_hash VARCHAR(32);
CREATE INDEX idx_documents_koreader_hash ON documents(koreader_hash);
```

### 4.5 Service

```rust
// src/service/webdav_service.rs

use crate::sync::koreader_lua::KoreaderProgressLua;
use crate::repository::webdav_repo::WebDavRepo;
use crate::util::errors::AppError;

pub struct WebDavService<R: WebDavRepo> {
    repo: R,
}

impl<R: WebDavRepo> WebDavService<R> {
    /// 拉取进度并序列化为符合 KOReader 的 Lua Table 格式
    pub async fn get(&self, user_id: i32, doc_hash: &str) 
        -> Result<Option<String>, AppError> {
        match self.repo.find(user_id, doc_hash).await? {
            Some(progress) => Ok(Some(progress.to_lua_str())),
            None => Ok(None),
        }
    }

    /// 接收客户端推送的 Lua Table 进度并写入数据库
    pub async fn put(&self, user_id: i32, doc_hash: &str, 
                     body: &str) -> Result<(), AppError> {
        // 1. 验证 doc_hash 属于该用户（防越权，此处通过 user_id + doc_hash 在 documents 表 JOIN 验证）

        // 2. 解析 Lua Body 为领域模型
        let progress = KoreaderProgressLua::from_lua_str(body)
            .ok_or_else(|| AppError::BadRequest("无效的 KOReader Lua 进度表格式".into()))?;

        // 3. 写入数据库
        self.repo.upsert(user_id, doc_hash, &progress).await
    }
}
```
```

### 4.6 Handler（Axum 实现 WebDAV 子集）

```rust
// src/handler/webdav_handler.rs

use axum::{
    body::Bytes,
    extract::{State, Path},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    Extension,
};
use crate::service::webdav_service::WebDavService;
use crate::util::errors::AppError;

const NS_DAV: &str = "DAV:";
const XML_PROPFIND_RESPONSE: &str = include_str!("propfind_response.xml");

/// OPTIONS — 让客户端知道服务器支持 DAV
pub async fn options() -> Response {
    let mut headers = HeaderMap::new();
    headers.insert("DAV", "1, 2".parse().unwrap());
    headers.insert("Allow", "OPTIONS, GET, HEAD, PUT, PROPFIND, MKCOL, DELETE".parse().unwrap());
    (StatusCode::OK, headers).into_response()
}

/// PROPFIND — 列出目录或文件元数据
pub async fn propfind(
    State(svc): State<Arc<WebDavService>>,
    Extension(user): Extension<UserContext>,
    Path(path): Path<String>,
    headers: HeaderMap,  // ⚠️ 排雷三十四：检查 Depth header
) -> Result<Response, AppError> {
    // 排雷三十四：拒绝 Depth: infinity，防内存雪崩
    let depth = headers.get("Depth").and_then(|v| v.to_str().ok()).unwrap_or("0");
    if depth == "infinity" {
        return Ok((StatusCode::FORBIDDEN, "Depth: infinity not allowed").into_response());
    }
    if depth != "0" && depth != "1" {
        return Ok((StatusCode::BAD_REQUEST, "Depth must be 0 or 1").into_response());
    }
    // 简化：仅支持列出根目录
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<multistatus xmlns="DAV:">
  <response>
    <href>/webdav/{user_id}/</href>
    <propstat>
      <prop>
        <resourcetype><collection/></resourcetype>
        <displayname>{user_id}</displayname>
      </prop>
      <status>HTTP/1.1 200 OK</status>
    </propstat>
  </response>
</multistatus>"#,
        user_id = user.user_id
    );
    Ok((
        StatusCode::MULTI_STATUS,
        [("content-type", "application/xml; charset=utf-8")],
        body,
    ).into_response())
}

/// GET — 读取进度文件（返回 Lua Table 文本，**绝不是 XML**）
pub async fn get(
    State(svc): State<Arc<WebDavService>>,
    Extension(user): Extension<UserContext>,
    Path((user_id, file)): Path<(i32, String)>,
) -> Result<Response, AppError> {
    // 防越权：URL 路径里的 user_id 必须等于当前用户
    if user_id != user.user_id {
        return Err(AppError::Forbidden("无权访问其他用户".into()));
    }
    // KOReader 写入的是 `{doc_hash}.xml`，但内容是 Lua Table；
    // 若客户端省略扩展名也要兼容
    let doc_hash = file.strip_suffix(".xml").unwrap_or(&file);

    match svc.get(user_id, doc_hash).await? {
        Some(lua) => Ok((
            StatusCode::OK,
            // 客户端按文本解析，用 text/plain 避免中间层做 XML 处理
            [("content-type", "text/plain; charset=utf-8")],
            lua,
        ).into_response()),
        // 与 1.3 节一致：文件不存在返回 200 + 空体，不返回 404
        None => Ok((StatusCode::OK, [("content-length", "0")]).into_response()),
    }
}

/// PUT — 写入进度文件（Body 是 Lua Table 文本）
pub async fn put(
    State(svc): State<Arc<WebDavService>>,
    Extension(user): Extension<UserContext>,
    Path((user_id, file)): Path<(i32, String)>,
    body: Bytes,
) -> Result<Response, AppError> {
    if user_id != user.user_id {
        return Err(AppError::Forbidden("无权访问其他用户".into()));
    }
    let doc_hash = file.strip_suffix(".xml").unwrap_or(&file);
    let body_str = std::str::from_utf8(&body)
        .map_err(|_| AppError::InvalidInput("body 不是 UTF-8".into()))?;

    // Service 内部用 KoreaderProgressLua::from_lua_str 解析后落库
    svc.put(user_id, doc_hash, body_str).await?;
    Ok((StatusCode::CREATED, [("content-length", "0")]).into_response())
}

/// MKCOL — 创建用户目录
pub async fn mkcol(
    Extension(user): Extension<UserContext>,
    Path(_path): Path<String>,
) -> Result<Response, AppError> {
    // 实际上不需要物理目录，user_id 已隐含
    Ok((StatusCode::CREATED, [("content-length", "0")]).into_response())
}
```

### 4.7 路由注册

⚠️ **Axum 0.7 使用 `:user_id` 语法**（`{user_id}` 是 Axum 0.8 的语法；本项目锁定 0.7，
写成 `{}` 会导致启动时 panic 或该路由永久 404）。

```rust
// src/handler/mod.rs（Axum 0.7）

// ===== WebDAV 进度同步 =====
let webdav = Router::new()
    .route("/webdav",                 options(webdav_handler::options).propfind(webdav_handler::propfind))
    .route("/webdav/:user_id",        options(webdav_handler::options).propfind(webdav_handler::propfind).mkcol(webdav_handler::mkcol))
    .route(
        "/webdav/:user_id/:file",
        get(webdav_handler::get).put(webdav_handler::put),
    )
    // 整个 webdav 子树用 Basic Auth
    .route_layer(middleware::from_fn_with_state(state.clone(), webdav_auth_middleware));
```

### 4.8 认证中间件

```rust
// src/middleware/webdav_auth.rs

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
    http::header,
};
use base64::{Engine, engine::general_purpose::STANDARD};

pub async fn webdav_auth_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let auth = req.headers().get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Basic "))
        .ok_or_else(|| AppError::Unauthorized("需要 Basic Auth".into()))?;
    
    let decoded = STANDARD.decode(auth)
        .map_err(|_| AppError::Unauthorized("Basic Auth 格式错误".into()))?;
    let cred = String::from_utf8(decoded)
        .map_err(|_| AppError::Unauthorized("Basic Auth 不是 UTF-8".into()))?;
    let (user, secret) = cred.split_once(':')
        .ok_or_else(|| AppError::Unauthorized("Basic Auth 格式错误".into()))?;

    // 1. 试密码登录
    if let Ok(Some(u)) = state.auth_service.verify_password(user, secret).await {
        req.extensions_mut().insert(u);
        return Ok(next.run(req).await);
    }
    // 2. 试 API Key（推荐）
    if let Ok(Some(u)) = state.api_key_service.authenticate(secret, &client_ip(&req)).await {
        // 通过 API Key 反查用户名（user_id → user）
        let user_ctx = state.user_service.find_by_id(u).await?;
        req.extensions_mut().insert(user_ctx);
        return Ok(next.run(req).await);
    }

    Err(AppError::Unauthorized("认证失败".into()))
}
```

---

## 五、KOReader 客户端配置

在 KOReader 中：
1. 设置 → 同步 → WebDAV 同步
2. 服务器地址：`https://your-domain.com/webdav/`
3. 用户名：邮箱
4. 密码：API Key（在 API Key 管理页生成）

KOReader 会自动在 `https://your-domain.com/webdav/{user_id}/` 下创建进度文件。

---

## 六、安全要点

| 风险 | 缓解 |
|------|------|
| 越权访问其他用户进度 | URL 路径 user_id 与 Session/Key 关联用户比对 |
| Basic Auth 明文 | 强制 HTTPS |
| 暴力破解 | 复用 `31-APIKey管理.md` 的限流 |
| XML 注入 | quick-xml 自动转义，不接受外部 DTD |
| 超大 body | Axum 默认 2MB 限制 |

---

## 七、与 KOReader Sync Protocol 的关系

| 协议 | 路径 | 数据 | 实现成本 |
|------|------|------|---------|
| **KOReader Sync Protocol** | `/koreader/syncs/progress/{hash}` | 自有 JSON | 已在 29-第三方阅读器兼容方案.md 实现 |
| **WebDAV 同步** | `/webdav/{user_id}/{hash}.xml` | 通用 WebDAV + progress.xml | 本文档实现 |

两者**并存**：
- **KOReader Sync Protocol**：客户端集成简单，REST API 风格
- **WebDAV 同步**：与其他 WebDAV 客户端（PocketBook 等）兼容

服务端用 `services::webdav_service` 和 `services::koreader_service` 各自实现，最终都写入同一张 `webdav_progress` 表。

---

## 八、测试

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_parse_progress_xml() {
        let xml = r#"<?xml version="1.0"?>
<package>
  <progress device="KOReader" device_id="abc" document="hash123" 
            percentage="0.42" updated="2026-07-14T10:00:00Z">
    <page>42</page>
  </progress>
</package>"#;
        let pkg: ProgressPackage = quick_xml::de::from_str(xml).unwrap();
        assert_eq!(pkg.progress.percentage, 0.42);
        assert_eq!(pkg.progress.page, Some(42));
    }

    #[test]
    fn test_unauthorized_user_blocked() {
        // URL user_id=1 但当前用户 user_id=2 → 403
    }

    #[test]
    fn test_koreader_full_flow() {
        // PUT → GET → 验证一致
    }
}
```

---

## 九、相关文档

| 文档 | 关系 |
|------|------|
| `07-API接口定义.md` | 路由表一致 |
| `15-认证与安全.md` | Session + API Key |
| `29-第三方阅读器兼容方案.md` | KOReader Sync Protocol（JSON 版） |
| `31-APIKey管理.md` | WebDAV 密码推荐用 API Key |
