# OneOrMany<T> 完整实现 — W3C JSON 单值/数组的 Serde 处理

> **定位**：W3C Web Annotation 规范中多个字段（`body`、`target`、`creator`、`audience` 等）允许是单对象或数组。本文档给出 `OneOrMany<T>` 的完整 Rust 实现。
> **参考基准**：[Kotlin Toolkit Locator.kt](https://github.com/readium/kotlin-toolkit)（JSON `"fragment"` vs `"fragments"` 兼容处理）、W3C Web Annotation Model §3.2.1。
> **核心难点**：`#[serde(untagged)]` 在 `Vec<T>` 场景下的反序列化歧义。
> **更新日期**：2026-07-14

---

## 一、为什么需要 OneOrMany？

### W3C 规范中的典型场景

```json
// ✅ 单个 body
{ "body": { "type": "TextualBody", "value": "好" } }

// ✅ 数组 body（多 body 模式，如高亮+注释）
{ "body": [
    { "type": "TextualBody", "value": "考试重点", "purpose": "commenting" },
    { "type": "TextualBody", "value": "好", "purpose": "tagging" }
  ]
}

// ✅ 单个 target
{ "target": "http://example.com/page1" }

// ✅ 数组 target（标注跨多页/多资源）
{ "target": ["http://example.com/page1", "http://example.com/page2"] }
```

如果 Serde 只定义为 `Vec<T>`，则**单值 JSON 反序列化会失败**；只定义为 `T`，则**数组 JSON 反序列化会失败**。

---

## 二、实现方案对比

| 方案 | 优点 | 缺点 |
|------|------|------|
| **A: `#[serde(untagged)]` enum** | 标准 Serde，一行宏 | `Vec<T>` 与 `T` 之间有歧义 |
| **B: 自定义 `Deserialize`** | 完全控制 | 代码量 ≈ 100 行 |
| **C: `serde_with` crate** | 社区维护，久经考验 | 增加一个依赖 |
| **D: 总是发数组** | 零代码 | 不符合 W3C 规范，损害互操作性 |

### 结论：选 B（自定义 Deserialize）

理由：
- `serde_with::OneOrMany` 确实省事，但为这一个类型新增依赖不划算
- 自定义 `Deserialize` + `Serialize` 约 80 行代码，完全可控
- 避免了 `#[serde(untagged)]` 的歧义陷阱

---

## 三、完整实现

```rust
// src/domain/one_or_many.rs

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::ops::{Deref, DerefMut};

/// W3C Web Annotation 单值或数组容器
///
/// 序列化时：如果只有 1 个元素，序列化为单个对象；多个元素则为数组。
/// 反序列化时：自动处理单个值和数组两种格式。
///
/// # Examples
///
/// ```ignore
/// // 反序列化：自动适配单值/数组
/// let json1 = r#""hello""#;
/// let v: OneOrMany<String> = serde_json::from_str(json1).unwrap();
/// assert_eq!(v.len(), 1);
/// assert_eq!(v[0], "hello");
///
/// let json2 = r#"["hello", "world"]"#;
/// let v: OneOrMany<String> = serde_json::from_str(json2).unwrap();
/// assert_eq!(v.len(), 2);
///
/// // 序列化：1 个元素 → 单值，多个 → 数组
/// let v = OneOrMany::one("hello");
/// let json = serde_json::to_string(&v).unwrap();
/// assert_eq!(json, r#""hello""#);
///
/// let v = OneOrMany::from_vec(vec!["hello".into(), "world".into()]);
/// let json = serde_json::to_string(&v).unwrap();
/// assert_eq!(json, r#"["hello","world"]"#);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneOrMany<T>(Vec<T>);

impl<T> OneOrMany<T> {
    /// 从单个元素创建
    pub fn one(value: T) -> Self {
        Self(vec![value])
    }

    /// 从 Vec 创建（至少 1 个元素）
    ///
    /// # Panics
    /// 如果 vec 为空则 panic（W3C 规范不允许空数组）
    pub fn from_vec(vec: Vec<T>) -> Self {
        assert!(!vec.is_empty(), "OneOrMany 不允许空容器");
        Self(vec)
    }

    /// 获取第一个元素
    pub fn first(&self) -> &T {
        &self.0[0]
    }

    /// 获取第一个元素（可变引用）
    pub fn first_mut(&mut self) -> &mut T {
        &mut self.0[0]
    }

    /// 元素数量
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// 是否只有一个元素
    pub fn is_empty(&self) -> bool {
        false  // OneOrMany 永远至少有一个元素
    }

    /// 消费并返回内部 Vec
    pub fn into_inner(self) -> Vec<T> {
        self.0
    }

    /// 迭代所有元素
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }
}

// Deref 到内部 Vec，支持所有 Vec 方法
impl<T> Deref for OneOrMany<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T> DerefMut for OneOrMany<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

// From 实现：T → OneOrMany<T>
impl<T> From<T> for OneOrMany<T> {
    fn from(value: T) -> Self {
        Self::one(value)
    }
}

// From 实现：Vec<T> → OneOrMany<T>
impl<T> From<Vec<T>> for OneOrMany<T> {
    fn from(vec: Vec<T>) -> Self {
        Self::from_vec(vec)
    }
}

// ===== Serde 序列化 =====

impl<T: Serialize> Serialize for OneOrMany<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.len() == 1 {
            // 单元素：序列化为单个值
            self.0[0].serialize(serializer)
        } else {
            // 多元素：序列化为数组
            self.0.serialize(serializer)
        }
    }
}

// ===== Serde 反序列化 =====

impl<'de, T: Deserialize<'de>> Deserialize<'de> for OneOrMany<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // 使用 serde_json::Value 作为中间表示，区分单值和数组
        let value = serde_json::Value::deserialize(deserializer)?;

        match value {
            serde_json::Value::Array(arr) => {
                if arr.is_empty() {
                    return Err(serde::de::Error::custom("OneOrMany 不允许空数组"));
                }
                let vec: Vec<T> = serde_json::from_value(serde_json::Value::Array(arr))
                    .map_err(serde::de::Error::custom)?;
                Ok(Self(vec))
            }
            single => {
                let item: T = serde_json::from_value(single)
                    .map_err(serde::de::Error::custom)?;
                Ok(Self(vec![item]))
            }
        }
    }
}

// ===== 测试 =====

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_single() {
        let json = r#""hello""#;
        let v: OneOrMany<String> = serde_json::from_str(json).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v.first(), "hello");
    }

    #[test]
    fn test_deserialize_array() {
        let json = r#"["a", "b", "c"]"#;
        let v: OneOrMany<String> = serde_json::from_str(json).unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[1], "b");
    }

    #[test]
    fn test_serialize_single() {
        let v = OneOrMany::one("hello");
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(json, r#""hello""#);
    }

    #[test]
    fn test_serialize_array() {
        let v = OneOrMany::from_vec(vec!["a".into(), "b".into()]);
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(json, r#"["a","b"]"#);
    }

    #[test]
    fn test_roundtrip_single() {
        let json = r#"{"type":"TextualBody","value":"hello"}"#;
        #[derive(Debug, Serialize, Deserialize, PartialEq)]
        struct Body { r#type: String, value: String }
        let v: OneOrMany<Body> = serde_json::from_str(json).unwrap();
        let out = serde_json::to_string(&v).unwrap();
        assert_eq!(out, json);
    }

    #[test]
    fn test_roundtrip_array() {
        let json = r#"[{"type":"TextualBody","value":"a"},{"type":"TextualBody","value":"b"}]"#;
        #[derive(Debug, Serialize, Deserialize, PartialEq)]
        struct Body { r#type: String, value: String }
        let v: OneOrMany<Body> = serde_json::from_str(json).unwrap();
        assert_eq!(v.len(), 2);
        let out = serde_json::to_string(&v).unwrap();
        assert_eq!(out, json);
    }

    #[test]
    #[should_panic(expected = "不允许空数组")]
    fn test_panic_on_empty_vec() {
        OneOrMany::<String>::from_vec(vec![]);
    }

    #[test]
    fn test_reject_empty_array_json() {
        let json = r#"[]"#;
        let result: Result<OneOrMany<String>, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    #[test]
    fn test_deref() {
        let v = OneOrMany::from_vec(vec![1, 2, 3]);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0], 1);
    }

    #[test]
    fn test_into_inner() {
        let v = OneOrMany::from_vec(vec![1, 2]);
        let inner = v.into_inner();
        assert_eq!(inner, vec![1, 2]);
    }
}
```

---

## 四、在 Annotation 中的使用

### 4.1 字段声明

```rust
// src/domain/annotation.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    // ...

    /// 标注正文（支持单值或数组）
    /// 
    /// 单 body:  {"body": {"type": "TextualBody", "value": "好"}}
    /// 多 body:  {"body": [{"type": "TextualBody", ...}, {"type": "TextualBody", ...}]}
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<OneOrMany<TextualBody>>,

    /// 标注目标（支持单值或数组）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<OneOrMany<AnnotationTarget>>,

    /// 创建者（支持单值或数组）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<OneOrMany<Agent>>,

    // ...
}
```

### 4.2 使用示例

```rust
// 创建单 body 标注（高亮无笔记）
let anno = Annotation {
    body: Some(OneOrMany::one(TextualBody {
        body_type: "TextualBody".into(),
        value: Some("".into()),  // 高亮不需要正文
        format: Some("text/plain".into()),
        ..Default::default()
    })),
    // ...
};

// 创建多 body 标注（高亮 + 笔记）
let anno = Annotation {
    body: Some(OneOrMany::from_vec(vec![
        TextualBody { /* 笔记 */ },
        TextualBody { /* 标签 */ },
    ])),
    // ...
};

// 访问第一个 body
if let Some(body) = &anno.body {
    let first_body = body.first();
    println!("body value: {:?}", first_body.value);
}
```

---

## 五、与 `validator` crate 的配合

`OneOrMany<T>` 配合 `validator` 的嵌套验证（见 `25-WebAnnotation验证方案.md`）：

```rust
use validator::Validate;

#[derive(Debug, Validate)]
pub struct Annotation {
    #[validate(nested)]  // validator 自动遍历 Vec<T> 中的每个元素
    pub body: Option<OneOrMany<TextualBody>>,

    #[validate(nested)]
    pub target: Option<OneOrMany<AnnotationTarget>>,
}

#[derive(Debug, Validate)]
pub struct TextualBody {
    #[validate(length(min = 1))]
    pub body_type: String,       // "type" 字段
}
```

---

## 六、与 Readium Kotlin Toolkit 的对照

| Kotlin (`Locator.kt`) | Rust (`OneOrMany<T>`) |
|---|---|
| `"fragment": "page=1"`（单值） | `#[serde]` 自动适配单值 |
| `"fragments": ["page=1"]`（数组） | `#[serde]` 自动适配数组 |
| `fromJSON` 中手动处理 | `Deserialize` 中 `Value::Array` 分支 |
| `warnings.log()` 记录兼容性警告 | 无警告（静默适配，更宽松） |

Kotlin 版的 `Locations.fragments` 支持 `"fragment"`（单值）和 `"fragments"`（数组）两个不同的 JSON 键名。本项目不需要兼容这种旧格式——只接受标准 W3C 的"单值或数组"模式。

---

## 七、文件位置

```
src/
├── domain/
│   ├── one_or_many.rs    ← OneOrMany<T> 实现（本文档）
│   ├── annotation.rs     ← 使用 OneOrMany<TextualBody> 等
│   ├── locator.rs
│   ├── mod.rs
│   └── ...
```
