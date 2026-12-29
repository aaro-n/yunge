//! 测试工具：复用生产路由装配 + 提供带鉴权的请求助手
//!
//! 关键点：测试与生产复用同一套迁移 + 同一个 `build_api_router`，
//! 避免「测试通过、线上 404」这类结构性偏差。

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use serde_json::Value;
use sqlx::SqlitePool;
use tower::util::ServiceExt;

use crate::config::AppConfig;
use crate::{build_api_router, build_state};

/// 测试用的临时书库目录（每个 App 独立，避免污染仓库）
pub fn temp_data_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yunge-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create temp data dir");
    dir
}

/// 构建测试用的 App，返回 Router + 共享 pool
pub async fn setup_test_app() -> (Router, SqlitePool) {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(crate::db::connect_options("sqlite::memory:").expect("valid sqlite options"))
        .await
        .expect("connect in-memory sqlite");

    crate::db::run_migrations(&pool)
        .await
        .expect("run migrations");

    let mut config = AppConfig::from_env().expect("load config");
    config.data_dir = temp_data_dir().to_string_lossy().into_owned();
    // 测试用低 Argon2id 参数，避免拖慢集成测试；生产默认见 55 D-51
    config.argon2.memory_kib = 4 * 1024;
    config.argon2.iterations = 1;
    config.argon2.parallelism = 1;

    let state = build_state(config, pool.clone());
    (build_api_router(state), pool)
}

/// 带可选 Bearer Token 的测试客户端
pub struct TestApp {
    app: Router,
    pub token: Option<String>,
}

impl TestApp {
    pub async fn new() -> Self {
        let (app, _pool) = setup_test_app().await;
        Self { app, token: None }
    }

    /// 注册用户并返回 Token（不修改当前客户端的 token）
    pub async fn register(&self, username: &str) -> String {
        let (status, json) = self
            .post_json(
                "/api/v1/auth/register",
                serde_json::json!({ "username": username, "password": "password123" }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "register failed: {json}");
        json["token"].as_str().expect("token").to_owned()
    }

    /// 注册用户并将客户端切换为该用户
    pub async fn with_user(username: &str) -> Self {
        let mut client = Self::new().await;
        client.token = Some(client.register(username).await);
        client
    }

    /// 切换当前用户
    pub fn login_as(&mut self, token: &str) {
        self.token = Some(token.to_owned());
    }

    pub async fn post_json(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        self.send(
            "POST",
            uri,
            Some(Body::from(body.to_string())),
            Some("application/json"),
        )
        .await
    }

    pub async fn put_json(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        self.send(
            "PUT",
            uri,
            Some(Body::from(body.to_string())),
            Some("application/json"),
        )
        .await
    }

    pub async fn get(&self, uri: &str) -> (StatusCode, Value) {
        self.send("GET", uri, None, None).await
    }

    pub async fn delete(&self, uri: &str) -> (StatusCode, Value) {
        self.send("DELETE", uri, None, None).await
    }

    /// multipart 上传
    pub async fn upload(&self, filename: &str, bytes: &[u8]) -> (StatusCode, Value) {
        const BOUNDARY: &str = "----yunge-test-boundary";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());

        self.send(
            "POST",
            "/api/v1/documents/upload",
            Some(Body::from(body)),
            Some(&format!("multipart/form-data; boundary={BOUNDARY}")),
        )
        .await
    }

    /// 原始响应（用于校验状态码/响应头，如 Range 请求）
    pub async fn raw(
        &self,
        method: &str,
        uri: &str,
        body: Option<Body>,
        content_type: Option<&str>,
        extra: &[(&str, &str)],
    ) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(ct) = content_type {
            builder = builder.header(header::CONTENT_TYPE, ct);
        }
        if let Some(token) = &self.token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        for (k, v) in extra {
            builder = builder.header(*k, *v);
        }

        let req = builder
            .body(body.unwrap_or_else(Body::empty))
            .expect("build request");
        let res = self.app.clone().oneshot(req).await.expect("send request");
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .expect("read body")
            .to_vec();
        (status, headers, bytes)
    }

    async fn send(
        &self,
        method: &str,
        uri: &str,
        body: Option<Body>,
        content_type: Option<&str>,
    ) -> (StatusCode, Value) {
        let (status, _, bytes) = self.raw(method, uri, body, content_type, &[]).await;
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, json)
    }
}
