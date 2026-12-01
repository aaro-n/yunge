# EPUB 进度容错算法 — 三重定位 + 位置插值

> **定位**：当 EPUB 内容变更（章节增删）后，如何恢复用户的阅读进度。
> **参考基准**：
> - [gotson/komga](https://github.com/gotson/komga) `komga/src/main/kotlin/org/gotson/komga/domain/model/R2Locator.kt` — R2Locator 结构体 + `analyzeAndPersist` 前后最近位置插值算法
> - [readium/kotlin-toolkit](https://github.com/readium/kotlin-toolkit) `readium/shared/src/main/kotlin/org/readium/shared/PositionsService.kt` — 1024 字节静态对齐算法：`PositionCount = ceil(ArchiveEntryLength / 1024)`
> - [readium/architecture](https://github.com/readium/architecture) `models/locators/README.md` — Locator 规范（`href` + `type` + `locations` + `text`）
> - [opds-community/drafts](https://github.com/opds-community/drafts.git) `opds-progression-1.0.md` — OPDS Progression 草案（进度交换格式）
> - **[53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md)** — 电子书"1024 字节静态无重绘"对齐计算（ArchiveEntryLength）在容错定位中的应用
> **更新日期**：2026-07-16

---

## 一、问题场景

> ⚠️ **排雷三十一回应**：明确边界——后端只负责"文档级"容错（整体阅读进度插值），不做 DOM 级标注重锚定。
> 后端不解析、不渲染 EPUB DOM 树，无法知道 `<p id="para-3">` 距离章节开头多远。
> 标注失效时后端只打 `position_changed=true` 标记，真正的重锚定交给前端 epub.js 用 `TextQuoteSelector` 上下文匹配。

```
用户在 EPUB 第 3 章读了 35%
      │
      ▼
用户重新上传了同一 EPUB 的新版本
（章节增删/重排，总章节数从 20 变为 25）
      │
      ▼
旧的进度数据：{ href: "chapter3.xhtml", progression: 0.35, position: 3 }
新版本中 "chapter3.xhtml" 可能已不存在或位置已变
      │
      ▼
如何恢复用户的阅读位置？
```

---

## 二、三重定位

EPUB 进度存储三个维度的位置信息，任一维度匹配即可恢复：

```rust
// src/domain/progression.rs

use serde::{Deserialize, Serialize};

/// EPUB 进度的多重定位
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpubProgression {
    /// 维度1：资源 href（章节文件名）
    /// 最精确：如果新版本中此文件仍存在，直接恢复
    pub href: String,           // "chapter3.xhtml"

    /// 维度2：资源内进度 0.0 ~ 1.0
    /// 中等精确：即使 href 变了，章节内进度比例通常不变
    pub progression: f64,      // 0.35

    /// 维度3：出版物全局位置索引（从 1 开始）
    /// 最粗略：章节序号，用于 href 和 progression 都失败时的兜底
    pub position: u32,          // 3

    /// 🟢 关键修复：加入记录进度时的出版物总章节数，用于重新上传版本后的等比插值计算
    pub total_positions: u32,   // 20
}
```

| 维度 | 精确度 | 适用场景 | 失败条件 |
|------|--------|---------|---------|
| `href` | ⭐⭐⭐ | 章节文件名未变 | 文件被重命名/删除 |
| `progression` | ⭐⭐ | 章节内进度比例 | 章节内容大幅重写 |
| `position` | ⭐ | 章节序号 | 章节增删导致序号偏移 |

---

## 三、匹配算法

### 3.1 匹配流程

```
旧进度: { href: "chapter3.xhtml", progression: 0.35, position: 3 }
新版本: 25 个章节，href 列表 = ["ch1.xhtml", "ch2.xhtml", ..., "ch25.xhtml"]

1. href 精确匹配
   ├─ "chapter3.xhtml" 在新列表中？ → ✅ 成功 → 恢复到该章节 35% 处
   └─ 不在 → ↓

2. position 插值匹配
   ├─ 旧 position=3, 旧总数=20, 新总数=25
   ├─ 新 position = round(3 * 25 / 20) = 4
   ├─ 取新列表第 4 个章节
   └─ 恢复到该章节 35% 处（confidence=0.7）

3. progression 模糊匹配
   ├─ 旧 progression=0.35, 新总数=25
   ├─ 新 position = round(0.35 * 25) = 9
   ├─ 取新列表第 9 个章节
   └─ 恢复到该章节 35% 处（confidence=0.5）

4. 全部失败 → 重置到第 1 章
```

### 3.2 Rust 实现

```rust
// src/sync/progression.rs

/// EPUB 进度匹配结果
#[derive(Debug, Clone)]
pub enum ProgressionMatchResult {
    /// href 精确匹配
    ExactMatch {
        href: String,
        progression: f64,
    },
    /// position 插值匹配
    InterpolatedMatch {
        href: String,
        progression: f64,
        confidence: f64,
        match_type: MatchType,
    },
    /// 匹配失败，重置
    Reset,
}

#[derive(Debug, Clone)]
pub enum MatchType {
    Position,
    Progression,
}

/// 在新的 EPUB 资源列表中匹配旧进度
///
/// # 参数
/// - `old`: 旧的进度数据
/// - `new_resources`: 新版本的章节 href 列表（按阅读顺序）
/// - `new_total_positions`: 新版本的总章节数
pub fn match_epub_progression(
    old: &EpubProgression,
    new_resources: &[String],
    new_total_positions: u32,
) -> ProgressionMatchResult {
    if new_resources.is_empty() {
        return ProgressionMatchResult::Reset;
    }

    // 1. href 精确匹配
    if new_resources.contains(&old.href) {
        return ProgressionMatchResult::ExactMatch {
            href: old.href.clone(),
            progression: old.progression,
        };
    }

    // 2. position 插值匹配
    if old.position > 0 && old.total_positions > 0 {
        // 🟢 关键修复：等比插值比例应是旧位置除以旧总章节数，而不是除以新总章节数
        let ratio = old.position as f64 / old.total_positions as f64;
        let new_position = (ratio * new_total_positions as f64).round() as u32;
        let new_position = new_position.min(new_total_positions).max(1);
        let idx = (new_position - 1) as usize;
        if idx < new_resources.len() {
            return ProgressionMatchResult::InterpolatedMatch {
                href: new_resources[idx].clone(),
                progression: old.progression,
                confidence: 0.7,
                match_type: MatchType::Position,
            };
        }
    }

    // 3. progression 模糊匹配
    let target_position = (old.progression * new_total_positions as f64).round() as u32;
    let target_position = target_position.min(new_total_positions).max(1);
    let idx = (target_position - 1) as usize;
    if idx < new_resources.len() {
        return ProgressionMatchResult::InterpolatedMatch {
            href: new_resources[idx].clone(),
            progression: old.progression,
            confidence: 0.5,
            match_type: MatchType::Progression,
        };
    }

    // 4. 兜底重置
    ProgressionMatchResult::Reset
}
```

---

## 四、单元测试

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exact_href_match() {
        let old = EpubProgression {
            href: "chapter3.xhtml".into(),
            progression: 0.35,
            position: 3,
            total_positions: 25,
        };
        let new_resources: Vec<String> = (1..=25)
            .map(|i| format!("chapter{}.xhtml", i))
            .collect();

        let result = match_epub_progression(&old, &new_resources, 25);
        match result {
            ProgressionMatchResult::ExactMatch { href, progression } => {
                assert_eq!(href, "chapter3.xhtml");
                assert!((progression - 0.35).abs() < 0.001);
            }
            _ => panic!("Expected ExactMatch"),
        }
    }

    #[test]
    fn test_position_interpolation() {
        let old = EpubProgression {
            href: "old_chapter3.xhtml".into(), // 不在新列表中
            progression: 0.35,
            position: 3,
            total_positions: 20, // 🟢 关键修复：指定旧总章节数为 20
        };
        let new_resources: Vec<String> = (1..=25)
            .map(|i| format!("chapter{}.xhtml", i))
            .collect();

        let result = match_epub_progression(&old, &new_resources, 25);
        match result {
            ProgressionMatchResult::InterpolatedMatch {
                href, confidence, match_type, ..
            } => {
                assert_eq!(href, "chapter4.xhtml"); // round(3 * 25 / 20) = 4
                assert!((confidence - 0.7).abs() < 0.001);
                assert!(matches!(match_type, MatchType::Position));
            }
            _ => panic!("Expected InterpolatedMatch"),
        }
    }

    #[test]
    fn test_progression_fallback() {
        let old = EpubProgression {
            href: "missing.xhtml".into(),
            progression: 0.35,
            position: 0, // position 无效
            total_positions: 0,
        };
        let new_resources: Vec<String> = (1..=25)
            .map(|i| format!("chapter{}.xhtml", i))
            .collect();

        let result = match_epub_progression(&old, &new_resources, 25);
        match result {
            ProgressionMatchResult::InterpolatedMatch {
                href, confidence, match_type, ..
            } => {
                assert_eq!(href, "chapter9.xhtml"); // round(0.35 * 25) = 9
                assert!((confidence - 0.5).abs() < 0.001);
                assert!(matches!(match_type, MatchType::Progression));
            }
            _ => panic!("Expected InterpolatedMatch"),
        }
    }

    #[test]
    fn test_reset_when_all_fail() {
        let old = EpubProgression {
            href: "missing.xhtml".into(),
            progression: -1.0, // 无效
            position: 0,
            total_positions: 0,
        };
        let new_resources = vec!["ch1.xhtml".to_string()];

        let result = match_epub_progression(&old, &new_resources, 1);
        assert!(matches!(result, ProgressionMatchResult::Reset));
    }
}
```

---

## 五、与进度同步 API 的集成

```rust
// src/service/sync_service.rs

/// 文档重新导入后，尝试迁移旧进度
pub async fn migrate_progression(
    pool: &PgPool,
    doc_id: i32,
    user_id: i32,
    old_progression: &EpubProgression,
    new_resources: &[String],
) -> Result<ProgressionMatchResult> {
    let new_total = new_resources.len() as u32;
    let result = match_epub_progression(old_progression, new_resources, new_total);

    match &result {
        ProgressionMatchResult::ExactMatch { href, progression } => {
            // 更新进度表
            update_progression(pool, doc_id, user_id, href, *progression).await?;
        }
        ProgressionMatchResult::InterpolatedMatch { href, progression, confidence, .. } => {
            // 更新进度表 + 标记置信度
            update_progression(pool, doc_id, user_id, href, *progression).await?;
            // 在 metadata 中记录置信度，前端可提示"位置可能已变化"
            set_progression_metadata(pool, doc_id, user_id, "match_confidence", confidence).await?;
        }
        ProgressionMatchResult::Reset => {
            // 重置到第 1 章
            if let Some(first) = new_resources.first() {
                update_progression(pool, doc_id, user_id, first, 0.0).await?;
            }
        }
    }

    Ok(result)
}
```

---

## 六、进度存储优化（参考 komga）

> **参考**：[Komga ReadProgressDao.kt](https://github.com/gotson/komga) `ReadProgressDao.kt`
>
> Komga 将 Locator JSON **GZIP 压缩后存储**，因为 Locator 包含大量重复的字段名（`href`, `type`, `fragments`, `progression` 等），压缩率通常可达 60-80%。

### 6.1 压缩方案

```rust
// src/repository/progression_repo.rs

use flate2::{write::GzEncoder, Compression};
use flate2::read::GzDecoder;
use std::io::{Read, Write};

/// 压缩 Locator JSON（返回 Base64 编码的压缩数据）
pub fn compress_locator(locator: &Locator) -> Result<String, AppError> {
    let json = serde_json::to_vec(locator)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&json)?;
    let compressed = encoder.finish()?;
    Ok(base64::encode(compressed))
}

/// 解压缩 Locator JSON
pub fn decompress_locator(data: &str) -> Result<Locator, AppError> {
    let compressed = base64::decode(data)?;
    let mut decoder = GzDecoder::new(&compressed[..]);
    let mut json = Vec::new();
    decoder.read_to_end(&mut json)?;
    Ok(serde_json::from_slice(&json)?)
}
```

### 6.2 存储方案对比

| 方案 | 存储大小（示例） | 优点 | 缺点 |
|------|---------------|------|------|
| 纯 JSON | ~500 字节 | 可读、易调试 | 字段名重复冗余 |
| JSON + GZIP | ~150 字节 | 压缩率高、CPU 开销低 | 不可读 |
| JSONB (PostgreSQL) | ~400 字节 | PG 原生支持、可查询 | 无压缩 |

**本项目推荐**：JSONB + 可选 GZIP 列（混合方案）
- 短期/高频查询 → JSONB（利用 PG 索引）
- 长期归档/大量历史进度 → GZIP 压缩列

### 6.3 数据库表设计（压缩版）

```sql
CREATE TABLE progressions (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,

    -- 方案 A：JSONB（快速查询，用于最近 30 天）
    locator_json JSONB,

    -- 方案 B：GZIP 压缩（长期存储，用于 30 天前的历史进度）
    locator_compressed TEXT,  -- Base64(GZIP(JSON))

    page_num INTEGER,
    total_progression REAL,
    completed BOOLEAN DEFAULT false,
    device_id VARCHAR(64),
    device_name VARCHAR(100),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(user_id, document_id, device_id)
);
```

---

## 七、前端提示

当进度匹配使用了插值（`InterpolatedMatch`），前端应显示提示：

```
┌──────────────────────────────────────────────┐
│ ℹ️ 位置已自动调整                              │
│                                              │
│ 此文档的新版本与旧版本有差异，                   │
│ 您的阅读位置已从"第 3 章"调整到"第 4 章"。       │
│ 如果位置不对，请手动翻到正确页面。               │
│                                              │
│ [知道了]                                      │
└──────────────────────────────────────────────┘
```
---

## 七、PDF 进度调整（页数变化场景）

> **场景**：用户重传 PDF，新版总页数发生变化（删页/补页/重排）。
> **参考**：Komga `analyzeAndPersist` — 页面变更时自动调整进度。
> **与 EPUB 区别**：PDF 用整型页码定位，没有 href 维度的匹配，进度调整更简单。

### 7.1 问题场景

```
用户读到 PDF 第 80 页（旧版 100 页，已读 80%）
        │
        ▼
用户重新上传同一 PDF 的新版本（总页数从 100 变到 90）
        │
        ▼
旧进度：{ page: 80, total_pages: 100, total_progression: 0.80 }
新版本只有 90 页
        │
        ▼
第 80 页在新版中可能已不存在 → 需要映射到新页码
```

### 7.2 匹配算法

```rust
// src/sync/progression.rs (续)

/// PDF 进度数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfProgression {
    /// 当前页码（1-based）
    pub page: u32,
    /// 旧版本总页数
    pub total_pages: u32,
    /// 整书进度 0.0 ~ 1.0（冗余字段，可由 page / total_pages 推算）
    #[serde(default)]
    pub total_progression: Option<f64>,
}

/// PDF 进度匹配结果
#[derive(Debug, Clone)]
pub enum PdfProgressionMatchResult {
    /// 页码在合理范围内，直接保留
    InRange {
        page: u32,
        total_pages: u32,
        confidence: f64,
    },
    /// 通过总进度插值得到新页码（原 page 已超出新总页数）
    Interpolated {
        page: u32,
        total_pages: u32,
        confidence: f64,
    },
    /// 已读完的书，重置到末页
    ResetToEnd {
        page: u32,
        total_pages: u32,
    },
    /// 新版本页数为 0（异常）
    Invalid,
}

/// 在新的 PDF 页数下匹配旧进度
///
/// # 参数
/// - `old`: 旧进度
/// - `new_total_pages`: 新版本总页数
pub fn match_pdf_progression(
    old: &PdfProgression,
    new_total_pages: u32,
) -> PdfProgressionMatchResult {
    if new_total_pages == 0 {
        return PdfProgressionMatchResult::Invalid;
    }

    // 计算旧进度
    let old_total = if old.total_pages > 0 {
        old.total_pages
    } else {
        return PdfProgressionMatchResult::Invalid;
    };
    let old_progression = old.total_progression
        .unwrap_or_else(|| old.page as f64 / old_total as f64);

    // 1. 原页码在合理范围内（小于新总页数），直接保留
    if old.page <= new_total_pages && old.page > 0 {
        // 置信度：新旧总页数差异越小越确定
        let confidence = 1.0 - ((new_total_pages as f64 - old_total as f64).abs()
            / old_total.max(new_total_pages) as f64);
        return PdfProgressionMatchResult::InRange {
            page: old.page,
            total_pages: new_total_pages,
            confidence: confidence.clamp(0.5, 1.0),
        };
    }

    // 2. 原页码超出新范围，按总进度插值
    //    边界处理：已读 100% 视为完成
    if old_progression >= 0.99 {
        return PdfProgressionMatchResult::ResetToEnd {
            page: new_total_pages,
            total_pages: new_total_pages,
        };
    }

    let new_page = (old_progression * new_total_pages as f64).round() as u32;
    let new_page = new_page.max(1).min(new_total_pages);

    PdfProgressionMatchResult::Interpolated {
        page: new_page,
        total_pages: new_total_pages,
        confidence: 0.6,
    }
}
```

### 7.3 单元测试

```rust
#[cfg(test)]
mod pdf_tests {
    use super::*;

    #[test]
    fn test_pdf_page_in_range() {
        let old = PdfProgression {
            page: 80,
            total_pages: 100,
            total_progression: Some(0.80),
        };
        let result = match_pdf_progression(&old, 95); // 总页数微变
        match result {
            PdfProgressionMatchResult::InRange { page, confidence, .. } => {
                assert_eq!(page, 80);
                assert!(confidence > 0.9); // 页数差异小，置信度高
            }
            _ => panic!("Expected InRange"),
        }
    }

    #[test]
    fn test_pdf_page_interpolated() {
        // 旧 100 页读到 80 页，新版只有 50 页 → 应插值到 40 页
        let old = PdfProgression {
            page: 80,
            total_pages: 100,
            total_progression: Some(0.80),
        };
        let result = match_pdf_progression(&old, 50);
        match result {
            PdfProgressionMatchResult::Interpolated { page, .. } => {
                assert_eq!(page, 40); // round(0.80 * 50) = 40
            }
            _ => panic!("Expected Interpolated"),
        }
    }

    #[test]
    fn test_pdf_completed_resets_to_end() {
        // 已读 100%，新版页数变少 → 仍视为读完，定位末页
        let old = PdfProgression {
            page: 100,
            total_pages: 100,
            total_progression: Some(1.0),
        };
        let result = match_pdf_progression(&old, 90);
        assert!(matches!(result, PdfProgressionMatchResult::ResetToEnd { page: 90, .. }));
    }

    #[test]
    fn test_pdf_invalid_zero_pages() {
        let old = PdfProgression {
            page: 10,
            total_pages: 100,
            total_progression: None,
        };
        let result = match_pdf_progression(&old, 0);
        assert!(matches!(result, PdfProgressionMatchResult::Invalid));
    }
}
```

### 7.4 与同步 API 集成

```rust
/// 文档重新上传后，迁移旧进度
pub async fn migrate_pdf_progression(
    pool: &PgPool,
    doc_id: i32,
    user_id: i32,
    old: &PdfProgression,
    new_total_pages: u32,
) -> Result<PdfProgressionMatchResult> {
    let result = match_pdf_progression(old, new_total_pages);
    match &result {
        PdfProgressionMatchResult::InRange { page, total_pages, confidence } => {
            update_progression(pool, doc_id, user_id, *page, *total_pages).await?;
            set_match_confidence(pool, doc_id, user_id, *confidence).await?;
        }
        PdfProgressionMatchResult::Interpolated { page, total_pages, confidence } => {
            update_progression(pool, doc_id, user_id, *page, *total_pages).await?;
            set_match_confidence(pool, doc_id, user_id, *confidence).await?;
            // 前端应提示用户"位置已自动调整"
        }
        PdfProgressionMatchResult::ResetToEnd { page, total_pages } => {
            update_progression(pool, doc_id, user_id, *page, *total_pages).await?;
            mark_completed(pool, doc_id, user_id).await?;
        }
        PdfProgressionMatchResult::Invalid => {
            warn!("PDF {} has 0 pages, skipping progression migration", doc_id);
        }
    }
    Ok(result)
}
```

### 7.5 跨格式统一接口

为统一 PDF / EPUB / 音频 的进度匹配，可抽象 trait：

```rust
/// 进度匹配器统一接口
pub trait ProgressionMatcher: Send + Sync {
    type Input;
    type Output;

    /// 在新资源列表中匹配旧进度
    fn match_progress(
        &self,
        old: &Self::Input,
        new_resources: &[String],
        new_total: u32,
    ) -> Self::Output;
}
```

各格式实现此 trait 后，service 层通过 `Box<dyn ProgressionMatcher<...>>` 统一调度，
避免在业务代码中写 `match format { Pdf => ..., Epub => ..., Audio => ... }`。

---

## 六、documentFingerprint — 文档指纹

> 参考：[Hypothesis Client](https://github.com/hypothesis/client) `pdf-metadata.ts`
>
> `content_hash`（SHA256）不仅是去重依据，更应作为"文档指纹"对外暴露。

### 6.1 用途

| 场景 | 说明 |
|------|------|
| **标注关联** | 不同文件名/路径的相同 PDF，标注自动关联到同一 hash |
| **跨设备同步** | 设备 A 上传的标注，设备 B 下载同一 PDF 后自动同步（KOReader 用 partial MD5 做同样的事） |
| **内容去重** | 防止重复上传 |

### 6.2 API 暴露

```json
// GET /api/v1/documents/{id}
{
  "id": 101,
  "title": "深入理解计算机系统",
  "content_hash": "sha256:a1b2c3d4e5f6...",
  "fingerprint": "urn:hash:sha256:a1b2c3d4e5f6..."
}
```
