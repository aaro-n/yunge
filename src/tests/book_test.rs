//! 书籍接口集成测试 — 覆盖鉴权、多租户隔离、上传与流式下载

use axum::http::{header, StatusCode};

use super::common::TestApp;

fn pdf_bytes() -> Vec<u8> {
    // 一个小而合法的 PDF 头 + 尾部，足够通过魔数校验
    b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\ntrailer\n%%EOF\n".to_vec()
}

#[tokio::test]
async fn documents_require_auth() {
    let client = TestApp::new().await;
    let (status, json) = client.get("/api/v1/documents").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(json["type"], "unauthorized");
}

#[tokio::test]
async fn create_list_and_get_book() {
    let client = TestApp::with_user("reader1").await;

    let (status, created) = client
        .post_json(
            "/api/v1/documents",
            serde_json::json!({ "title": "Rust 权威指南", "author": "Steve" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().expect("id");
    assert_eq!(created["title"], "Rust 权威指南");
    // DTO 必须回传 metadata_json，前端写入后可读回
    assert_eq!(created["metadata_json"], "{}");
    assert_eq!(created["has_file"], false);

    // Axum 0.7 的 `:id` 路由真正生效
    let (status, detail) = client.get(&format!("/api/v1/documents/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["id"], id);

    let (status, list) = client.get("/api/v1/documents?page=1&limit=10").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 1);
    assert_eq!(list["books"][0]["id"], id);
}

#[tokio::test]
async fn update_book_can_read_back_metadata() {
    let client = TestApp::with_user("reader2").await;
    let (_, created) = client
        .post_json("/api/v1/documents", serde_json::json!({ "title": "旧名" }))
        .await;
    let id = created["id"].as_i64().expect("id");

    let (status, updated) = client
        .put_json(
            &format!("/api/v1/documents/{id}"),
            serde_json::json!({ "title": "新名", "metadata_json": "{\"isbn\":\"123\"}" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "新名");
    assert_eq!(updated["metadata_json"], "{\"isbn\":\"123\"}");
}

#[tokio::test]
async fn invalid_metadata_json_is_rejected() {
    let client = TestApp::with_user("reader3").await;
    let (_, created) = client
        .post_json("/api/v1/documents", serde_json::json!({ "title": "书" }))
        .await;
    let id = created["id"].as_i64().expect("id");

    let (status, json) = client
        .put_json(
            &format!("/api/v1/documents/{id}"),
            serde_json::json!({ "metadata_json": "{not json" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["type"], "invalid_request");
}

#[tokio::test]
async fn users_cannot_access_each_others_books() {
    // 同一个 Router / 同一个内存库上注册两个用户
    let mut client = TestApp::new().await;
    let token_alice = client.register("alice").await;
    let token_bob = client.register("bob").await;

    client.login_as(&token_alice);
    let (status, created) = client
        .post_json(
            "/api/v1/documents",
            serde_json::json!({ "title": "alice 的书" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().expect("id");

    // bob 既看不到列表，也读不到详情，更不能改/删
    client.login_as(&token_bob);
    let (status, list) = client.get("/api/v1/documents").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 0);

    let (status, _) = client.get(&format!("/api/v1/documents/{id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = client
        .put_json(
            &format!("/api/v1/documents/{id}"),
            serde_json::json!({ "title": "被篡改" }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = client.delete(&format!("/api/v1/documents/{id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // alice 的数据完好
    client.login_as(&token_alice);
    let (status, detail) = client.get(&format!("/api/v1/documents/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["title"], "alice 的书");
}

#[tokio::test]
async fn upload_then_download_supports_range() {
    let client = TestApp::with_user("uploader").await;

    let (status, book) = client.upload("guide.pdf", &pdf_bytes()).await;
    assert_eq!(status, StatusCode::CREATED, "upload failed: {book}");
    let id = book["id"].as_i64().expect("id");
    assert_eq!(book["mime_type"], "application/pdf");
    assert_eq!(book["has_file"], true);
    assert_eq!(book["title"], "guide");

    // 全量下载
    let (status, headers, body) = client
        .raw(
            "GET",
            &format!("/api/v1/documents/{id}/file"),
            None,
            None,
            &[],
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::ACCEPT_RANGES], "bytes");
    assert_eq!(body, pdf_bytes());

    // 单段 Range（PDF.js 依赖）
    let (status, headers, body) = client
        .raw(
            "GET",
            &format!("/api/v1/documents/{id}/file"),
            None,
            None,
            &[("range", "bytes=0-7")],
        )
        .await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"%PDF-1.7");
    assert!(headers[header::CONTENT_RANGE]
        .to_str()
        .expect("content-range")
        .starts_with("bytes 0-7/"));
}

#[tokio::test]
async fn upload_rejects_fake_extension() {
    let client = TestApp::with_user("uploader2").await;

    // 扩展名是 pdf，内容却是纯文本
    let (status, json) = client.upload("fake.pdf", b"not a pdf at all").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["type"], "invalid_request");

    // 不支持的扩展名
    let (status, _) = client.upload("book.txt", b"hello").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn delete_book_removes_record() {
    let client = TestApp::with_user("deleter").await;
    let (_, created) = client
        .post_json("/api/v1/documents", serde_json::json!({ "title": "待删" }))
        .await;
    let id = created["id"].as_i64().expect("id");

    let (status, _) = client.delete(&format!("/api/v1/documents/{id}")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = client.get(&format!("/api/v1/documents/{id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn search_only_returns_own_books() {
    let client = TestApp::with_user("searcher").await;
    client
        .post_json(
            "/api/v1/documents",
            serde_json::json!({ "title": "深入理解计算机系统", "author": "Bryant" }),
        )
        .await;

    let (status, hits) = client.get("/api/v1/documents/search?q=计算机").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(hits["total"], 1);

    // `%` 被转义，不会命中全部
    let (status, miss) = client.get("/api/v1/documents/search?q=%25").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(miss["total"], 0);

    // 空关键词直接 400
    let (status, _) = client.get("/api/v1/documents/search?q=").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
