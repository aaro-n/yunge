//! 参考代码：EPUB 容错解析 + SMIL/Media Overlays 有声书支持
//!
//! - **来源**:
//!   - https://github.com/w3c/epub-specs `epub34/rs/` — EPUB 3.4 Reading System 规范
//!   - https://readium.org/architecture/navigator/ — Media Overlays 架构描述
//!   - https://github.com/w3c/sync-media-pub — W3C 同步多媒体规范
//! - **核心模式**:
//!   1. **容错解析策略** — nav.xhtml 缺失 → NCX 降级；OPF 格式错误 → 宽容解析
//!   2. **SMIL 解析** — 提取时间戳与文本片段的映射，支持有声书同步高亮
//!   3. **Locator fragments 时间片段** — `"#t=120,180"` 格式

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

// ============================================================
// 1. EPUB 容错解析策略
// ============================================================
/// 来源: https://github.com/w3c/epub-specs `epub34/rs/`
///    + https://github.com/readium/swift-toolkit Fault-Tolerant Parsing
///
/// 遇到不规范文件时的降级处理顺序：
/// 1. 标准 EPUB 3.x 解析（nav.xhtml + OPF）
/// 2. nav.xhtml 缺失 → 从 NCX (toc.ncx) 恢复目录
/// 3. OPF 格式错误 → 尝试宽容解析（跳过损坏字段）
/// 4. 全面失败 → 返回错误（不 panic）

#[derive(Debug, Clone)]
pub struct EpubParseResult {
    pub metadata: EpubMetadata,
    pub toc: Vec<EpubTocItem>,
    pub spine: Vec<EpubSpineItem>,
    pub fallbacks_used: Vec<String>,  // 记录使用了哪些降级策略
}

#[derive(Debug, Clone)]
pub struct EpubMetadata {
    pub title: String,
    pub identifier: String,
    pub language: Option<String>,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EpubTocItem {
    pub title: String,
    pub href: String,
    pub play_order: Option<i32>,
    pub children: Vec<EpubTocItem>,
}

#[derive(Debug, Clone)]
pub struct EpubSpineItem {
    pub idref: String,
    pub href: String,
    pub media_type: String,
    pub linear: bool,  // true = 线性阅读, false = 非线
}

/// 容错解析入口
pub fn parse_epub_fault_tolerant(epub_path: &str) -> Result<EpubParseResult, String> {
    let mut fallbacks = Vec::new();

    // 1. 尝试标准解析
    let result = parse_epub_standard(epub_path);
    if result.is_ok() {
        return result;
    }

    // 2. 降级：尝试 NCX 恢复
    fallbacks.push("标准解析失败，尝试 NCX 降级".to_string());
    let result = parse_epub_ncx_fallback(epub_path);
    if let Ok(mut r) = result {
        r.fallbacks_used = fallbacks;
        return Ok(r);
    }

    // 3. 降级：宽容解析
    fallbacks.push("NCX 降级失败，尝试宽容解析".to_string());
    let result = parse_epub_lenient(epub_path);
    if let Ok(mut r) = result {
        r.fallbacks_used = fallbacks;
        return Ok(r);
    }

    Err("所有 EPUB 解析策略均失败".into())
}

fn parse_epub_standard(_path: &str) -> Result<EpubParseResult, String> {
    // 1. 解析 META-INF/container.xml → OPF 路径
    // 2. 解析 OPF → metadata + spine + manifest
    // 3. 解析 nav.xhtml → TOC
    Err("not implemented")
}

fn parse_epub_ncx_fallback(_path: &str) -> Result<EpubParseResult, String> {
    // nav.xhtml 缺失时从 toc.ncx 恢复 TOC
    // ncx: <navMap><navPoint><navLabel><text>Chapter 1</text>...
    Err("not implemented")
}

fn parse_epub_lenient(_path: &str) -> Result<EpubParseResult, String> {
    // OPF 损坏时跳过不可解析的字段，仅提取基本信息
    Err("not implemented")
}

// ============================================================
// 2. SMIL / Media Overlays 解析（有声书支持，Phase 2）
// ============================================================
/// 来源: https://readium.org/architecture/navigator/
///    + https://github.com/w3c/sync-media-pub
///
/// EPUB3 Media Overlays 使用 SMIL 文件描述文本与音频的同步关系：
/// <par>
///   <text src="chapter1.xhtml#para1"/>
///   <audio src="audio/chapter1.mp3" clipBegin="0:00:00" clipEnd="0:00:05.5"/>
/// </par>

/// SMIL 解析结果：一个同步点
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmilSyncPoint {
    /// 文本锚点：章节文件 + 元素 ID
    pub text_ref: String,
    /// 音频文件路径
    pub audio_src: String,
    /// 音频片段开始时间（秒）
    pub clip_begin_seconds: f64,
    /// 音频片段结束时间（秒）
    pub clip_end_seconds: f64,
}

/// 完整的 Media Overlay（一本书的 SMIL）
#[derive(Debug, Clone)]
pub struct MediaOverlay {
    pub smil_file: String,
    pub duration_seconds: f64,
    pub sync_points: Vec<SmilSyncPoint>,
}

/// 解析 SMIL XML 文件
pub fn parse_smil(xml_content: &str) -> Result<MediaOverlay, String> {
    // SMIL 结构:
    // <smil>
    //   <body>
    //     <seq>
    //       <par id="p1">
    //         <text src="chapter1.xhtml#para1"/>
    //         <audio src="audio/ch1.mp3" clipBegin="0.00s" clipEnd="5.50s"/>
    //       </par>
    //       <par id="p2">...</par>
    //     </seq>
    //   </body>
    // </smil>

    // 简化示例（生产中使用 quick-xml 解析）
    let sync_points = vec![
        SmilSyncPoint {
            text_ref: "chapter1.xhtml#para1".into(),
            audio_src: "audio/chapter1.mp3".into(),
            clip_begin_seconds: 0.0,
            clip_end_seconds: 5.5,
        },
    ];

    Ok(MediaOverlay {
        smil_file: "overlay.smil".into(),
        duration_seconds: sync_points.last().map(|p| p.clip_end_seconds).unwrap_or(0.0),
        sync_points,
    })
}

/// 从 SMIL 同步点生成 Locator fragment（时间片段格式）
impl MediaOverlay {
    /// 根据当前播放时间找到对应的文本锚点
    pub fn find_current_text(&self, elapsed_seconds: f64) -> Option<&SmilSyncPoint> {
        self.sync_points.iter().find(|p| {
            elapsed_seconds >= p.clip_begin_seconds && elapsed_seconds < p.clip_end_seconds
        })
    }

    /// 根据文本锚点找到对应的音频时间范围
    pub fn find_audio_time(&self, text_ref: &str) -> Option<(f64, f64)> {
        self.sync_points.iter()
            .find(|p| p.text_ref == text_ref)
            .map(|p| (p.clip_begin_seconds, p.clip_end_seconds))
    }
}

// ============================================================
// 3. Locator 时间片段扩展
// ============================================================
/// 有声书定位使用 `fragments: ["#t=120,180"]` 格式
/// 单时间点: "#t=67"    — 播放位置
/// 时间段:   "#t=120,180" — 高亮区域

#[derive(Debug, Clone)]
pub struct AudiobookLocator {
    pub href: String,
    pub media_type: String, // "audio/mpeg"
    pub fragments: Vec<String>,
    pub progression: Option<f64>,
}

impl AudiobookLocator {
    /// 从秒数生成 fragment
    pub fn from_seconds(href: &str, seconds: f64, total_seconds: f64) -> Self {
        Self {
            href: href.to_string(),
            media_type: "audio/mpeg".into(),
            fragments: vec![format!("#t={:.1}", seconds)],
            progression: Some(seconds / total_seconds),
        }
    }

    /// 从时间段生成 fragment
    pub fn from_range(href: &str, start: f64, end: f64, total_seconds: f64) -> Self {
        Self {
            href: href.to_string(),
            media_type: "audio/mpeg".into(),
            fragments: vec![format!("#t={:.1},{:.1}", start, end)],
            progression: Some(start / total_seconds),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smil_find_current_text() {
        let overlay = parse_smil("dummy").unwrap();
        let text = overlay.find_current_text(2.0);
        assert!(text.is_some());
        assert_eq!(text.unwrap().text_ref, "chapter1.xhtml#para1");
    }

    #[test]
    fn test_smil_find_audio_time() {
        let overlay = parse_smil("dummy").unwrap();
        let time = overlay.find_audio_time("chapter1.xhtml#para1");
        assert_eq!(time, Some((0.0, 5.5)));
    }

    #[test]
    fn test_audiobook_locator_fragments() {
        let loc = AudiobookLocator::from_seconds("chapter1.mp3", 120.0, 3600.0);
        assert_eq!(loc.fragments[0], "#t=120.0");
        assert!((loc.progression.unwrap() - 0.033).abs() < 0.01);
    }
}
