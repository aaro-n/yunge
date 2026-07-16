//! 参考代码：W3C Web Annotation — audience/Prefer Header/IRI 标识符
//!
//! - **来源**: https://github.com/w3c/web-annotation
//!   - 数据模型: `model/wd/index.html` §3.2.4 audience
//!   - HTTP Prefer: https://www.w3.org/TR/annotation-protocol/#prefer-header
//!   - IRI 标识符: 规范要求所有 `id` 为完整的 HTTP IRI
//! - **核心模式**:
//!   1. **audience 字段** — 控制标注的可见范围（私密/群组/公开）
//!   2. **HTTP Prefer Header** — 请求不同详略程度的注解表示
//!   3. **IRI 标识符生成** — 完整 HTTP URL（非 urn:uuid）

use axum::{
    extract::Query,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

// ============================================================
// 1. Annotation 含 audience 字段
// ============================================================
/// 来源: https://github.com/w3c/web-annotation `model/wd/` §3.2.4
/// audience 用于实现私密笔记（仅自己可见）、群组讨论（指定群组可见）

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    #[serde(rename = "@context")]
    pub context: serde_json::Value,

    #[serde(rename = "type")]
    pub anno_type: String,  // "Annotation"

    /// 唯一标识符 — 完整 HTTP IRI
    /// 例如: https://your.domain/annotations/uuid-123
    /// 来源: W3C 规范强制要求 IRI，非 urn:uuid
    pub id: String,

    pub target: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<serde_json::Value>,

    pub motivation: String,
    pub created: String,

    /// ★ audience: 控制标注的可见范围
    /// [{"id": "urn:user:42", "type": "Person"}] — 仅用户 42 可见（私密笔记）
    /// [{"id": "urn:group:editors", "type": "Group"}] — 编辑群组可见
    /// None — 公开可见
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audience: Option<Vec<AnnotationAgent>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<AnnotationAgent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationAgent {
    pub id: String,
    #[serde(rename = "type")]
    pub agent_type: String,  // "Person", "Organization", "Group"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

// ============================================================
// 2. HTTP Prefer Header 支持
// ============================================================
/// 来源: https://www.w3.org/TR/annotation-protocol/#prefer-header
///
/// 请求: GET /api/v1/annotations
///   Prefer: return=minimal
/// 响应: [{"id": "https://.../1"}, {"id": "https://.../2"}]  -- 仅 ID
///
/// 请求: GET /api/v1/annotations
///   Prefer: return=representation;include="http://www.w3.org/ns/ldp#PreferMinimalContainer"
/// 响应: {"@context": "...", "type": "AnnotationCollection", "items": [...]}  -- 完整

#[derive(Debug)]
pub enum AnnotationView {
    /// 仅返回 ID 列表（轻量视图）
    Minimal,
    /// 返回完整 JSON-LD（默认）
    Full,
}

/// 从 Prefer Header 解析视图偏好
pub fn parse_prefer_header(headers: &HeaderMap) -> AnnotationView {
    headers
        .get("Prefer")
        .and_then(|v| v.to_str().ok())
        .map(|v| {
            if v.contains("return=minimal") || v.contains("PreferMinimalContainer") {
                AnnotationView::Minimal
            } else {
                AnnotationView::Full
            }
        })
        .unwrap_or(AnnotationView::Full)
}

/// GET /api/v1/annotations — 支持 Prefer Header 的标注列表端点
pub async fn get_annotations(
    headers: HeaderMap,
    Query(params): Query<AnnotationQuery>,
) -> impl IntoResponse {
    let view = parse_prefer_header(&headers);

    match view {
        AnnotationView::Minimal => {
            // 仅返回 id 列表
            let ids: Vec<serde_json::Value> = vec![
                serde_json::json!({"id": "https://book-server.dev/annotations/1"}),
                serde_json::json!({"id": "https://book-server.dev/annotations/2"}),
            ];
            let mut response = Json(ids).into_response();
            response.headers_mut().insert(
                header::PREFERENCE_APPLIED,
                "return=minimal".parse().unwrap(),
            );
            response
        }
        AnnotationView::Full => {
            // 返回完整 Annotation 对象
            let annotations = vec![];
            let response_body = serde_json::json!({
                "@context": "http://www.w3.org/ns/anno.jsonld",
                "type": "AnnotationCollection",
                "total": 0,
                "items": annotations,
            });
            Json(response_body).into_response()
        }
    }
}

#[derive(Deserialize)]
pub struct AnnotationQuery {
    pub document_id: Option<i64>,
    pub motivation: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

// ============================================================
// 3. IRI 标识符生成器
// ============================================================
/// 来源: W3C 规范要求所有 annotation.id 为完整 HTTP IRI
/// 不是 urn:uuid:xxx，而是 https://your.domain/annotations/uuid-123

pub struct AnnotationIri;

impl AnnotationIri {
    /// 从 base_url + local_id 生成完整 IRI
    pub fn generate(base_url: &str, local_id: &str) -> String {
        format!(
            "{}/annotations/{}",
            base_url.trim_end_matches('/'),
            local_id
        )
    }

    /// 验证是否为有效 IRI（至少是可解析的 URL）
    pub fn validate_iri(iri: &str) -> Result<(), String> {
        url::Url::parse(iri)
            .map(|_| ())
            .map_err(|e| format!("无效的 IRI: {} ({})", iri, e))
    }

    /// 从完整 IRI 提取 local_id
    /// "https://your.domain/annotations/uuid-123" → "uuid-123"
    pub fn extract_local_id(iri: &str) -> Option<&str> {
        iri.rsplit('/').next()
    }
}

// ============================================================
// 4. 可见性过滤（audience 驱动）
// ============================================================

impl Annotation {
    /// 检查指定用户是否可以看到此标注
    pub fn is_visible_to(&self, user_id: &str) -> bool {
        match &self.audience {
            None => true, // 无 audience = 公开
            Some(audiences) => {
                let user_iri = format!("urn:user:{}", user_id);
                audiences.iter().any(|a| a.id == user_iri)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iri_generation() {
        let iri = AnnotationIri::generate("https://books.dev/api/v1", "uuid-abc123");
        assert_eq!(iri, "https://books.dev/api/v1/annotations/uuid-abc123");
    }

    #[test]
    fn test_iri_validation() {
        assert!(AnnotationIri::validate_iri(
            "https://book-server.dev/annotations/uuid-123"
        ).is_ok());
        assert!(AnnotationIri::validate_iri("not-a-url").is_err());
    }

    #[test]
    fn test_annotations_visibility_public() {
        let anno = Annotation {
            context: serde_json::json!("http://www.w3.org/ns/anno.jsonld"),
            anno_type: "Annotation".into(),
            id: "https://books.dev/annotations/1".into(),
            target: serde_json::json!("https://books.dev/docs/1"),
            body: None,
            motivation: "highlighting".into(),
            created: "2024-01-01T00:00:00Z".into(),
            audience: None, // PUBLIC
            creator: None,
        };
        assert!(anno.is_visible_to("user-42"));
    }

    #[test]
    fn test_annotations_visibility_private() {
        let anno = Annotation {
            audience: Some(vec![AnnotationAgent {
                id: "urn:user:42".into(),
                agent_type: "Person".into(),
                name: Some("Alice".into()),
                email: None,
            }]),
            ..create_test_annotation()
        };
        assert!(anno.is_visible_to("42"));
        assert!(!anno.is_visible_to("99"));
    }

    fn create_test_annotation() -> Annotation {
        Annotation {
            context: serde_json::json!("http://www.w3.org/ns/anno.jsonld"),
            anno_type: "Annotation".into(),
            id: "https://books.dev/annotations/1".into(),
            target: serde_json::json!("https://books.dev/docs/1"),
            body: None,
            motivation: "highlighting".into(),
            created: "2024-01-01T00:00:00Z".into(),
            audience: None,
            creator: None,
        }
    }
}
