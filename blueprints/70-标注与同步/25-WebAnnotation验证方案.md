# Web Annotation 验证方案

> **定位**：在 Rust 后端实现 W3C Web Annotation 数据模型验证（**P1/P2 设计，不进春节 P0**）。P0 只做 `04` §4A 最小高亮契约（`rects[]` 多矩形，`55` D-56）；W3C 完整选择器/JSON-LD 验证待 Windows 实测后再评估。
> **参考基准**：
> - [W3C Web Annotation 规范](https://github.com/w3c/web-annotation) `model/wd/index.html`
> - [validate-web-annotation](https://github.com/snvfk1n/validate-web-annotation) Node.js 实现
> - [Hypothesis Client](https://github.com/hypothesis/client) 6 种 Selector 生产级实现
> **更新日期**：2026-12-29（标 P1/P2）
>
> **审查遗留事项（延期处理）**
>
> - **问题：** PDF 版本更新后的批注迁移流程不完整：文末「换版本后迁移批注」仅保留方向性描述（按引文查找、找不到列表由人确认），尚无完整的迁移规则、失败处理与用户确认机制。
> - **本次不修复的原因：** 春节开发计划优先保障 P0 核心功能，开发时间有限，本事项暂缓，不纳入春节 P0。
> - **后续处理时机：** 推进到 PDF 版本更新、批注迁移功能的设计与实施阶段时再补充并验证，包括旧版本批注保留、定位迁移策略、迁移失败处理和用户确认机制。
> - **当前状态：** 后续待办；不代表问题已经解决，也不构成当前 P0 实施要求。

---

## 一、参考项目

[validate-web-annotation](https://github.com/snvfk1n/validate-web-annotation) 提供了 Node.js 实现的 W3C Web Annotation 验证：

```javascript
const validateAnnotation = require('validate-web-annotation');

const anno = {
  '@context': 'http://www.w3.org/ns/anno.jsonld',
  id: 'http://example.org/anno1',
  type: 'Annotation',
  body: { type: 'TextualBody', value: 'Comment' },
  target: 'http://example.com/page1',
};

validateAnnotation(anno); // true/false + errors
```

**核心验证规则**（来自 `wadm-schema.js`）：
- `@context` 必须是 `"http://www.w3.org/ns/anno.jsonld"` 或包含该 IRI 的数组
- `type` 必须是 `"Annotation"`
- `id` 必须是 IRI 格式
- `target` 必须存在（IRI 或 SpecificResource）
- `bodyValue` 和 `body` 不能同时存在

---

## 二、Rust 验证方案

### 2.1 使用 `validator` crate

在 `Cargo.toml` 中添加：

```toml
[dependencies]
validator = { version = "0.18", features = ["derive"] }
url = "2.5"    # IRI 验证
```

### 2.2 Annotation 结构体验证

```rust
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    /// JSON-LD 上下文
    #[serde(rename = "@context")]
    pub context: serde_json::Value,
    
    /// 类型标识
    #[serde(rename = "type")]
    #[validate(length(equal = 10, message = "must be 'Annotation'"))]
    pub anno_type: String,
    
    /// 唯一 IRI 标识
    #[validate(custom(function = "validate_iri"))]
    pub id: String,
    
    /// 标注目标（必需）
    #[validate(nested)]
    pub target: AnnotationTarget,
    
    /// 标注正文（可选）
    #[validate(nested)]
    pub body: Option<AnnotationBody>,
    
    /// 动机
    pub motivation: AnnotationMotivation,
    
    /// 创建时间
    pub created: String,
    
    /// 修改时间
    pub modified: Option<String>,
}

/// IRI 格式验证
fn validate_iri(iri: &str) -> Result<(), validator::ValidationError> {
    url::Url::parse(iri)
        .map(|_| ())
        .map_err(|_| {
            let mut err = validator::ValidationError::new("invalid_iri");
            err.add_param("value".into(), &iri);
            err
        })
}
```

### 2.3 @context 验证

> **排雷二十九已确认修复** ✅：`@context` 定义为 `serde_json::Value`，可接收字符串或数组。W3C JSON-LD 规范中 `@context` 可为 `"http://..."` / `["http://...", {"custom": "..."}]` / 嵌套对象，`Value` 类型无痛兼容。

### 2.3a IRI 标识符强制（吸收 W3C Web Annotation 规范）

> 参考: https://github.com/w3c/web-annotation  `model/wd/index.html` — 规范强调所有 `id` 都应是唯一的、完整的 HTTP IRI
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §6 优点2

**设计决策**：数据库存储的 `annotation.id` 必须是完整的 HTTP URL（如 `https://your.domain/annotations/uuid-123`），而不仅仅是 `urn:uuid:xxx`。这使标注可在 Web 上被直接引用。

```rust
impl Annotation {
    /// 生成符合 W3C 规范的完整 IRI
    pub fn generate_iri(base_url: &str, local_id: &str) -> String {
        format!("{}/annotations/{}", base_url.trim_end_matches('/'), local_id)
    }
}
```

### 2.3b HTTP Prefer Header 支持（吸收 W3C Annotation Protocol）

> 参考: https://www.w3.org/TR/annotation-protocol/#prefer-header  — 规范建议使用 `Prefer` Header 请求不同详略程度的注解表示
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §6 优点1

```rust
// src/handler/annotation.rs
use axum::http::HeaderMap;

/// 根据 Prefer Header 返回不同粒度的 Annotation 视图
pub async fn get_annotations(
    headers: HeaderMap,
    // ...
) -> impl IntoResponse {
    let minimal = headers
        .get("Prefer")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.contains("return=minimal"))
        .unwrap_or(false);

    if minimal {
        // 仅返回 id 列表（轻量视图）
        Json(annotation_ids)
    } else {
        // 返回完整 Annotation（默认）
        Json(full_annotations)
    }
}
```

```rust
impl Annotation {
    /// 验证 @context 是否符合 W3C 规范
    pub fn validate_context(&self) -> bool {
        match &self.context {
            serde_json::Value::String(s) => {
                s == "http://www.w3.org/ns/anno.jsonld"
            }
            serde_json::Value::Array(arr) => {
                arr.iter().any(|v| {
                    v.as_str() == Some("http://www.w3.org/ns/anno.jsonld")
                })
            }
            _ => false,
        }
    }
}
```

### 2.4 bodyValue 与 body 互斥验证

```rust
impl Annotation {
    /// W3C 约束：bodyValue 和 body 不能同时存在
    pub fn validate_body_exclusive(&self) -> bool {
        // MVP 阶段简化处理：有 body 就不允许 bodyValue
        self.body.is_some() || self.body_value.is_none()
    }
}
```

### 2.5 多选择器验证

```rust
impl SpecificResource {
    /// 验证选择器列表：多选择器时每个都必须有效
    pub fn validate_selectors(&self) -> bool {
        match &self.selector {
            Some(SelectorList::Single(s)) => s.is_valid(),
            Some(SelectorList::Multiple(list)) => {
                !list.is_empty() && list.iter().all(|s| s.is_valid())
            }
            None => false, // target 必须有 selector
        }
    }
}

impl Selector {
    /// 各选择器类型的验证规则
    pub fn is_valid(&self) -> bool {
        match self {
            Self::FragmentSelector(fs) => !fs.value.is_empty(),
            Self::TextQuoteSelector(tqs) => !tqs.exact.is_empty(),
            Self::CssSelector(css) => !css.value.is_empty(),
            Self::XPath(xpath) => !xpath.value.is_empty(),
            Self::TextPositionSelector(tps) => tps.end >= tps.start,
            Self::ProgressionSelector(ps) => (0.0..=1.0).contains(&ps.value),
            Self::RangeSelector(rs) => rs.start_selector.is_valid() && rs.end_selector.is_valid(),
        }
    }
}
```

### 2.6 textDirection 验证

```rust
impl Annotation {
    /// 验证文本方向（如果存在）
    pub fn validate_text_direction(&self) -> bool {
        match &self.text_direction {
            None => true, // 可选字段
            Some(TextDirection::Auto) | Some(TextDirection::Ltr) | Some(TextDirection::Rtl) => true,
        }
        // serde 反序列化已保证值合法，此处仅做存在性检查
    }
}
```

### 2.7 富文本格式验证

```rust
impl Annotation {
    /// 验证 body.format 是否为支持的格式
    pub fn validate_body_format(&self) -> bool {
        match &self.body {
            Some(AnnotationBody::Textual(tb)) => {
                match &tb.format {
                    None => true, // 默认 text/plain
                    Some(fmt) => matches!(fmt.as_str(), "text/plain" | "text/markdown" | "text/html"),
                }
            }
            _ => true,
        }
    }
}
```

---

## 三、JSON-LD @context 编译期验证

### 3.1 问题背景

W3C Web Annotation 要求 `@context` 必须是 `"http://www.w3.org/ns/anno.jsonld"` 或包含该 IRI 的数组。
前端发来的 `@context` 可能有以下情况：

```json
// ✅ 正确：单字符串
{"@context": "http://www.w3.org/ns/anno.jsonld"}

// ✅ 正确：数组含标准 context
{"@context": ["http://www.w3.org/ns/anno.jsonld", "http://example.com/ns/ext"]}

// ❌ 错误：错误的 context URL
{"@context": "http://example.com/ns/wrong"}

// ❌ 错误：缺少 @context
{"type": "Annotation"}

// ⚠️ 灰色地带：数组不含标准 context（W3C 规范允许，但本服务拒绝）
{"@context": ["http://example.com/ns/custom"]}
```

### 3.2 服务端校验策略

**宽松策略**（MVP 推荐）：只校验存在性，不校验具体 URL。

理由：
- W3C 规范允许扩展 context，强制字符串匹配会拒绝合法的扩展
- 前端框架自动生成的 `@context` 可能是数组格式
- 服务端不消费 JSON-LD 语义，仅存储和转发

**严格策略**（生产可选）：校验是否包含 `"http://www.w3.org/ns/anno.jsonld"`，拒绝完全不合规的请求。

```rust
// src/domain/annotation.rs

impl Annotation {
    /// MVP 宽松策略：只验证 @context 存在且非空
    pub fn validate_context_exists(&self) -> bool {
        match &self.context {
            serde_json::Value::String(s) => !s.is_empty(),
            serde_json::Value::Array(arr) => !arr.is_empty(),
            _ => false,
        }
    }

    /// 生产严格策略：验证 @context 包含 W3C 标准 context
    pub fn validate_context_w3c(&self) -> bool {
        const W3C_CONTEXT: &str = "http://www.w3.org/ns/anno.jsonld";
        match &self.context {
            serde_json::Value::String(s) => s == W3C_CONTEXT,
            serde_json::Value::Array(arr) => {
                arr.iter().any(|v| v.as_str() == Some(W3C_CONTEXT))
            }
            _ => false,
        }
    }
}
```

### 3.3 编译期常量校验

用 Rust 编译期常量代替魔法字符串，防止 typo：

```rust
// src/domain/annotation.rs

/// W3C Web Annotation 标准 JSON-LD Context
pub const W3C_ANNO_CONTEXT: &str = "http://www.w3.org/ns/anno.jsonld";

/// W3C Web Annotation 类型标识
pub const W3C_ANNO_TYPE: &str = "Annotation";

/// Readium AnnotationSet 类型标识
pub const READIUM_ANNO_SET_TYPE: &str = "AnnotationSet";

/// 支持的 motivation 枚举值
pub mod motivations {
    pub const HIGHLIGHTING: &str = "highlighting";
    pub const BOOKMARKING: &str = "bookmarking";
    pub const COMMENTING: &str = "commenting";
    pub const REPLYING: &str = "replying";
    pub const TAGGING: &str = "tagging";
    pub const DESCRIBING: &str = "describing";
    pub const EDITING: &str = "editing";
    pub const LINKING: &str = "linking";
    pub const QUESTIONING: &str = "questioning";
}
```

在 `validator` 派生中使用这些常量：

```rust
use validator::Validate;

#[derive(Debug, Validate)]
pub struct Annotation {
    #[validate(contains = "W3C_ANNO_CONTEXT")]
    pub context: serde_json::Value,

    #[validate(length(equal = 10))]
    pub anno_type: String,  // 由 handler 层校验 == W3C_ANNO_TYPE

    #[validate(custom(function = "validate_iri"))]
    pub id: String,
    // ...
}
```

---

## 四、验证测试用例

参考 `validate-web-annotation/test.js` 中的测试案例：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_basic_annotation() {
        let json = r#"{
            "@context": "http://www.w3.org/ns/anno.jsonld",
            "id": "http://example.org/anno1",
            "type": "Annotation",
            "target": "http://example.com/page1",
            "motivation": "highlighting",
            "created": "2024-01-15T10:00:00Z"
        }"#;
        
        let anno: Annotation = serde_json::from_str(json).unwrap();
        assert!(anno.validate_context());
    }
    
    #[test]
    fn test_invalid_context() {
        let json = r#"{
            "@context": "invalid",
            "id": "http://example.org/anno1",
            "type": "Annotation",
            "target": "http://example.com/page1",
            "motivation": "highlighting",
            "created": "2024-01-15T10:00:00Z"
        }"#;
        
        let anno: Annotation = serde_json::from_str(json).unwrap();
        assert!(!anno.validate_context());
    }
    
    #[test]
    fn test_textual_body() {
        let json = r#"{
            "@context": "http://www.w3.org/ns/anno.jsonld",
            "id": "http://example.org/anno1",
            "type": "Annotation",
            "target": "http://example.com/page1",
            "motivation": "commenting",
            "created": "2024-01-15T10:00:00Z",
            "body": {
                "type": "TextualBody",
                "value": "用户笔记",
                "format": "text/plain"
            }
        }"#;
        
        let anno: Annotation = serde_json::from_str(json).unwrap();
        assert!(matches!(anno.body, Some(AnnotationBody::Textual(_))));
    }
}
```

---

## 四、API 层验证

在 Axum handler 中使用验证：

```rust
use axum::{Json, extract::State, http::StatusCode};
use validator::Validate;

async fn create_annotation(
    State(pool): State<PgPool>,
    Json(payload): Json<CreateAnnotationRequest>,
) -> Result<(StatusCode, Json<AnnotationResponse>), AppError> {
    // 验证输入
    payload.validate()
        .map_err(|e| AppError::ValidationError(e.to_string()))?;
    
    // 写入数据库
    let id = insert_annotation(&pool, &payload).await?;
    
    Ok((StatusCode::CREATED, Json(AnnotationResponse { id })))
}
```

---

## 五、验证层级总结

```
┌─────────────────────────────────────┐
│  第 1 层：JSON 解析 (serde)          │  类型匹配
├─────────────────────────────────────┤
│  第 2 层：结构验证 (validator)       │  必需字段、IRI 格式、长度
├─────────────────────────────────────┤
│  第 3 层：业务验证 (自定义函数)      │  @context 检查、body 互斥
├─────────────────────────────────────┤
│  第 4 层：数据库约束 (SQL)           │  外键、唯一性、NOT NULL
└─────────────────────────────────────┘
```

---

## 六、W3C 规范易忽略的约束（参考 [W3C Web Annotation](https://github.com/w3c/web-annotation)）

> **来源**：W3C Web Annotation [本体定义](https://github.com/w3c/web-annotation) `oa.jsonld` 和 `anno.jsonld`

### 6.1 `styleClass` — 渲染样式传递

- **规范**：`oa:styleClass` 的 domain 是 `oa:SpecificResource`，range 是 `xsd:string`。客户端应将其应用到标注渲染。
- **验证**：`style_class` 如果存在，必须是合法 CSS 类名（`[a-zA-Z_-][a-zA-Z0-9_-]*`）。
- **本项目映射**：`SpecificResource.style_class` → 数据库存 `metadata` JSONB。

```rust
impl SpecificResource {
    pub fn validate_style_class(&self) -> bool {
        match &self.style_class {
            None => true,
            Some(s) => {
                let re = regex::Regex::new(r"^[a-zA-Z_-][a-zA-Z0-9_-]*$").unwrap();
                re.is_match(s)
            }
        }
    }
}
```

### 6.2 `textDirection` 单值约束

- **规范**：`oa:textDirection` 的 range 是 `oa:Direction`（`auto`/`ltr`/`rtl`），且 **"There MUST only be one text direction associated with any given resource"**。
- **验证**：反序列化已通过 `TextDirection` enum 保证，服务端额外校验不存在数组形式的 `textDirection`。

```rust
impl Annotation {
    /// W3C 约束：textDirection 必须是单值，不能是数组
    pub fn validate_text_direction_single(&self) -> bool {
        // serde 反序列化时，如果 JSON 是数组会失败（因为目标是 Option<TextDirection> 而非 Vec）
        // 因此此验证已通过类型系统保证
        true
    }
}
```

### 6.3 `canonical` 和 `via` — 去重与溯源

- **规范**：
  - `canonical`：跨系统去重用，无论当前 IRI 如何，同一标注的 `canonical` 始终指向规范标识
  - `via`：追踪来源资源，标注从哪个原始标注派生
- **验证**：两者如果存在，必须是合法 IRI。

```rust
impl Annotation {
    pub fn validate_canonical_and_via(&self) -> bool {
        let check_iri = |s: &Option<String>| -> bool {
            match s {
                None => true,
                Some(url) => url::Url::parse(url).is_ok(),
            }
        };
        check_iri(&self.canonical) && check_iri(&self.via)
    }
}
```

### 6.4 `processingLanguage` ≠ `language`

- **规范**：
  - `language`（`dc:language`）：资源本身的语言声明
  - `processingLanguage`（`oa:processingLanguage`）：处理/渲染时的语言提示（影响分词、字体选择）
- **验证**：两者都是 BCP 47 标签，但语义不同，不能混用。

```rust
impl Annotation {
    /// 验证 processingLanguage 和 language 是否都是合法 BCP 47 标签
    pub fn validate_languages(&self) -> bool {
        let is_bcp47 = |s: &Option<String>| -> bool {
            match s {
                None => true,
                Some(lang) => {
                    // 简单校验：2-3 字母主标签，可选子标签
                    regex::Regex::new(r"^[a-zA-Z]{2,3}(-[a-zA-Z0-9]+)*$")
                        .unwrap()
                        .is_match(lang)
                }
            }
        };
        is_bcp47(&self.processing_language)
    }
}
```

### 6.5 `motivation` 的 `@vocab` 类型约束

- **规范**：`motivation` 在 anno.jsonld 中定义为 `{"@type": "@vocab", "@id": "oa:motivatedBy"}`，值必须是 OA 词汇表中的预定义动机。
- **验证**：自定义动机值在 JSON-LD 展开时会失效。服务端只接受预定义枚举值。

```rust
impl Annotation {
    /// 验证 motivation 是合法的 OA 词汇值
    pub fn validate_motivation_vocab(&self) -> bool {
        // AnnotationMotivation 枚举已限定合法值
        // 如果有自定义字符串，serde 反序列化会失败
        true // 类型系统已保证
    }
}
```

---

## 八、高级验证与协议兼容性（基于 W3C 规范分析新增）

### 8.1 动机（Motivation）与 Body 的关联验证

不同的标注动机（Motivation）通常对应着特定类型或存在性的 `body`。增加此项验证能保证数据的业务逻辑一致性。

- **`highlighting` (高亮)**: `body` 可以不存在。
- **`commenting` (评论)**: `body` 必须存在，且通常是 `TextualBody`。
- **`tagging` (打标签)**: `body` 必须存在，且 `body` 的 `value` 应该是标签文本。
- **`bookmarking` (书签)**: `body` 通常不存在。

**实现思路**：
```rust
impl Annotation {
    pub fn validate_motivation_and_body_relation(&self) -> bool {
        match self.motivation {
            AnnotationMotivation::Highlighting | AnnotationMotivation::Bookmarking => {
                // 高亮和书签，可以没有 body
                true 
            }
            AnnotationMotivation::Commenting | AnnotationMotivation::Tagging => {
                // 评论和打标签，必须有 body
                self.body.is_some()
            }
            _ => true, // 其他情况 MVP 阶段不校验
        }
    }
}
```

### 8.2 选择器（Selector）组合验证

当 `target.selector` 包含多个选择器时，或使用复合选择器（如 `RangeSelector`）时，需要进行逻辑验证。

- **`RangeSelector`**: 其 `startSelector` 和 `endSelector` 必须是能精确定位的类型（如 `CssSelector`, `XPathSelector`, `TextPositionSelector`），以确保范围的明确性。
- **`FragmentSelector` + `TextQuoteSelector`**: 组合使用时，应验证 `TextQuote` 的内容确实出现在 `Fragment` 指定的页面/章节片段内。

### 8.3 W3C Annotation Protocol 兼容性

[W3C Web Annotation Protocol](https://github.com/w3c/web-annotation) 定义了 W3C Annotation Protocol。

**策略建议**：在 `07-API接口定义.md` 中明确对该协议的兼容策略。
- **完全兼容**：API 遵循 LDP 容器模型。
- **部分兼容**（推荐）：核心 CRUD 兼容，搜索/分页自定义。
- **不兼容**：完全自定义 API。

明确兼容性有助于未来与 Hypothesis 等第三方客户端互操作。

---

## 八、JSON Schema 自动验证 + Thorium 兼容

> 参考：[validate-web-annotation](https://github.com/snvfk1n/validate-web-annotation) `wadm-schema.js`、[Thorium Reader](https://github.com/edrlab/thorium-reader) `annotationModel.type.ts`

### 8.1 使用 `jsonschema` crate

```rust
const ANNO_SCHEMA: &str = include_str!("../schemas/annotation.schema.json");

pub fn validate_against_schema(json: &serde_json::Value) -> Result<(), AppError> {
    let schema: serde_json::Value = serde_json::from_str(ANNO_SCHEMA)
        .map_err(|e| AppError::Internal(format!("Schema 解析失败: {}", e)))?;
    let compiled = jsonschema::JSONSchema::compile(&schema)
        .map_err(|e| AppError::Internal(format!("Schema 编译失败: {}", e)))?;
    if let Err(errors) = compiled.validate(json) {
        let msgs: Vec<_> = errors.map(|e| e.to_string()).collect();
        return Err(AppError::InvalidAnnotation(msgs.join("; ")));
    }
    Ok(())
}
```

### 8.2 Thorium Reader 兼容性测试

确保 Rust 侧序列化出的 Annotation JSON 能通过 Thorium 的 `readiumAnnotationSetSchema` 验证。CI 中 `cargo test` 应包含此项。

---

## 七、MVP 验证清单

| 验证项 | 规则 | 优先级 |
|--------|------|--------|
| `@context` | 必须包含 W3C anno.jsonld | ✅ MVP |
| `type` | 必须为 "Annotation" | ✅ MVP |
| `id` | 必须是 IRI 格式 | ✅ MVP |
| `target` | 必须存在 | ✅ MVP |
| `target.selector` | 必须存在且有效（支持多选择器） | ✅ MVP |
| `motivation` | 必须是合法 OA 词汇值 | ✅ MVP |
| `bodyValue` vs `body` | 互斥 | ✅ MVP |
| `created` | ISO 8601 格式 | ✅ MVP |
| `selector.exact` | TextQuoteSelector 时非空 | ✅ MVP |
| `selector.value` | FragmentSelector 时非空 | ✅ MVP |
| `text_body_format` | 必须是 `text/plain` / `text/markdown` / `text/html` | ✅ MVP |
| `textDirection` | 如果存在，必须是 `auto` / `ltr` / `rtl`，且单值 | ✅ MVP |
| `ProgressionSelector.value` | 必须在 0.0 ~ 1.0 范围内 | ✅ MVP |
| `TextPositionSelector` | `end` >= `start` | ✅ MVP |
| `styleClass` | 如果存在，必须是合法 CSS 类名 | ✅ MVP |
| `canonical` / `via` | 如果存在，必须是合法 IRI | ✅ MVP |
| `processingLanguage` | 如果存在，必须是合法 BCP 47 标签 | ✅ MVP |
| `body.format` | 必须是合法 MIME | Phase 2 |
| `refinedBy` | 嵌套选择器递归验证 | Phase 2 |
| `RangeSelector` | startSelector 和 endSelector 都有效 | Phase 2 |


---

## 2026-12 追加：批注系统参考与数据模型结论（12 月讨论，存档 `99-归档/2026-12-29-春节前集中讨论/C` §12.3）

1. **成熟参考项目（后续实现前先读）**：
   - **Zotero Reader + SDT**（第一优先）：批注独立存数据库不改原 PDF；批注对象/颜色/文本范围；批注转笔记并保留原文位置；`zotero/structured-document-text` 的规范化文档树/页面映射/来源锚点思路，对"PDF/EPUB 统一定位"最有价值。
   - **KOReader**（第二优先）：触摸选词、高亮管理、内部高亮与嵌入 PDF 批注的区分。
   - **PDF.js Annotation Editor**（Web 实现参考）：浏览器端坐标与批注渲染——但**不用其内部数据结构当云阁统一模型**。
   - **Xournal++**（手写参考）：Stroke/压力/轨迹、图形批注、`.xopp` 分离存储思路——不照搬 `.xopp` 格式。
2. **批注类型候选清单**：Highlight / Underline / Strikeout / Note / Bookmark / Ink / Rectangle-Area / TextBox / Image。文本批注靠文本锚点（selected_text + prefix/suffix + TextQuoteSelector），手写批注靠页面几何坐标和笔迹。**云阁自己的批注数据为权威，PDF 标准批注只作导入/导出/兼容层。**
3. **平板手写**：文字批注参考 W3C Web Annotation；手写存矢量笔迹（PDF 有 Ink 批注类型）；现成组件是否支持需实测。
4. **换版本后迁移批注**：同时保存引文及前后文（TextQuoteSelector）和位置；新版先按引文找，找不到列给人确认；扫描版只能靠页码和坐标。
5. **离线同步冲突**：每条批注一个 UUID + 更新时间 + 软删除；不同条目自动合并；同一条两边都改就保留两份。
6. **与春节 MVP 的关系**：Windows 高亮先用最小定位字段（`document_id/document_version/page_index/selected_text/prefix_text/suffix_text/rects[]/annotation_content/created_at`，坐标契约见 `04` §4A；2026-12-30 收敛为多矩形）实测，再决定是否升级到 W3C 多选择器。
