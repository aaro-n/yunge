//! S1-C HTTP shell contract tests (`docs/openapi.yaml`).

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tantivy_search::server::{app, AppState, BuildInfo};
use tower::ServiceExt;

fn test_app() -> axum::Router {
    app(AppState {
        build: Arc::new(BuildInfo::current()),
    })
}

async fn get(uri: &str) -> (StatusCode, HeaderMap, Value) {
    let response = test_app()
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("run request");
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    let json = serde_json::from_slice(&body).expect("parse JSON body");
    (status, headers, json)
}

#[tokio::test]
async fn health_live_is_ok() {
    let (status, headers, json) = get("/health/live").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    assert_eq!(json["status"], "ok");
}

#[tokio::test]
async fn health_ready_fails_closed_until_an_index_is_loaded() {
    let (status, headers, json) = get("/health/ready").await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
    assert_eq!(json["code"], "index_not_ready");
    assert!(json["request_id"].as_str().is_some());
}

#[tokio::test]
async fn version_reports_the_pinned_contract() {
    let (status, headers, json) = get("/version").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    assert_eq!(json["api_version"], "v1");
    assert_eq!(json["profile_id"], "book-substring-v1");
    assert_eq!(json["normalizer_version"], "nfc-v1");
    assert_eq!(json["tantivy_version"], "0.27.x");
    assert!(json["engine_version"].as_str().is_some());
}

#[tokio::test]
async fn unknown_route_uses_the_same_problem_envelope() {
    let (status, headers, json) = get("/does-not-exist").await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
    assert_eq!(json["code"], "not_found");
    assert!(json["request_id"].as_str().is_some());
}
