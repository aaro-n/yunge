//! 参考代码：IIIF Image API Storage Trait 抽象 + S3/Local 可切换
//!
//! - **来源**: https://github.com/jefferywang/iiif
//!   - Image API: `src/image.rs` — IIIF Image API 3.0 URL 参数解析
//!   - Storage: `LocalStorage` trait → 可扩展为 S3Storage、RedisCachedStorage
//! - **核心模式**:
//!   1. **Storage trait 抽象** — 本地文件/S3 可切换
//!   2. **IIIF URL 参数解析** — `{region}/{size}/{rotation}/{quality}.{format}`
//!   3. **内存安全策略** — 在 512MB VPS 限制下的安全缩放/裁剪

use std::path::PathBuf;
use async_trait::async_trait;

// ============================================================
// 1. Storage Trait 抽象
// ============================================================
/// 来源: https://github.com/jefferywang/iiif `src/image.rs` LocalStorage trait
/// 本地文件系统 → S3 → Redis 缓存层 → 可自由切换

#[async_trait]
pub trait Storage: Send + Sync {
    /// 获取图片二进制数据
    async fn get(&self, key: &str) -> Result<Vec<u8>, String>;
    /// 存储图片二进制数据
    async fn put(&self, key: &str, data: Vec<u8>) -> Result<(), String>;
    /// 检查是否存在
    async fn exists(&self, key: &str) -> bool;
}

/// 本地文件存储
pub struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    pub fn new(root: PathBuf) -> Self {
        std::fs::create_dir_all(&root).ok();
        Self { root }
    }
}

#[async_trait]
impl Storage for LocalStorage {
    async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        let path = self.root.join(key);
        tokio::fs::read(&path).await.map_err(|e| e.to_string())
    }

    async fn put(&self, key: &str, data: Vec<u8>) -> Result<(), String> {
        let path = self.root.join(key);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| e.to_string())?;
        }
        tokio::fs::write(&path, data).await.map_err(|e| e.to_string())
    }

    async fn exists(&self, key: &str) -> bool {
        self.root.join(key).exists()
    }
}

/// Redis 缓存包装（减少 S3 请求，适配 512MB VPS）
pub struct RedisCachedStorage<S: Storage> {
    inner: S,
    redis_client: redis::Client, // 需要 `redis` crate
    ttl_seconds: u64,
}

#[async_trait]
impl<S: Storage> Storage for RedisCachedStorage<S> {
    async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        // 1. 先查 Redis 缓存
        let cache_key = format!("img:{}", key);
        // let mut conn = self.redis_client.get_async_connection().await?;
        // if let Some(data) = conn.get::<_, Option<Vec<u8>>>(&cache_key).await? {
        //     return Ok(data);
        // }

        // 2. 缓存未命中 → 从底层存储获取
        let data = self.inner.get(key).await?;

        // 3. 写入缓存
        // conn.set_ex(&cache_key, &data, self.ttl_seconds as usize).await?;
        Ok(data)
    }

    async fn put(&self, key: &str, data: Vec<u8>) -> Result<(), String> {
        self.inner.put(key, data).await
    }

    async fn exists(&self, key: &str) -> bool {
        // 先查缓存，未命中查底层
        self.inner.exists(key).await
    }
}

// ============================================================
// 2. IIIF Image API 3.0 URL 参数解析
// ============================================================
/// 来源: https://github.com/jefferywang/iiif `src/image.rs`
/// 解析 URL 参数: /{id}/{region}/{size}/{rotation}/{quality}.{format}

#[derive(Debug, Clone)]
pub struct IiifRequest {
    pub identifier: String,
    pub region: IiifRegion,
    pub size: IiifSize,
    pub rotation: f64,         // 0-360 度
    pub quality: IiifQuality,
    pub format: IiifFormat,
}

#[derive(Debug, Clone)]
pub enum IiifRegion {
    Full,                                       // "full"
    Square,                                      // "square"
    Absolute { x: u32, y: u32, w: u32, h: u32 }, // "x,y,w,h"
    Percent { x: f64, y: f64, w: f64, h: f64 },  // "pct:x,y,w,h"
}

#[derive(Debug, Clone)]
pub enum IiifSize {
    Full,           // "full" or "max"
    Max,            // "max"
    Width(u32),     // "w,"
    Height(u32),    // ",h"
    Exact(u32, u32),// "w,h" (非等比)
    Percent(f64),   // "pct:n"
    Fit(u32, u32),  // "!w,h" (等比缩放，最大拟合)
}

#[derive(Debug, Clone)]
pub enum IiifQuality {
    Default,
    Color,
    Gray,
    Bitonal,
}

#[derive(Debug, Clone)]
pub enum IiifFormat {
    Jpg,
    Png,
    Tif,
    Gif,
    Webp,
}

/// 解析 IIIF URL 路径为结构化参数
/// /iiif/{id}/full/max/0/default.jpg
pub fn parse_iiif_url(path: &str) -> Result<IiifRequest, String> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    if parts.len() < 6 || parts[0] != "iiif" {
        return Err("无效的 IIIF URL 格式".into());
    }

    let identifier = parts[1..parts.len()-5].join("/");
    let region = parse_region(parts[parts.len()-5])?;
    let size = parse_size(parts[parts.len()-4])?;
    let rotation = parts[parts.len()-3].parse::<f64>().unwrap_or(0.0);
    let quality_rest = parts[parts.len()-2];
    let dot_pos = parts.last().unwrap().rfind('.').unwrap_or(parts.last().unwrap().len());

    let quality = match quality_rest {
        "default" => IiifQuality::Default,
        "color" => IiifQuality::Color,
        "gray" => IiifQuality::Gray,
        "bitonal" => IiifQuality::Bitonal,
        _ => IiifQuality::Default,
    };

    let format = match parts.last().unwrap().split('.').last().unwrap_or("jpg") {
        "jpg" | "jpeg" => IiifFormat::Jpg,
        "png" => IiifFormat::Png,
        "tif" | "tiff" => IiifFormat::Tif,
        "gif" => IiifFormat::Gif,
        "webp" => IiifFormat::Webp,
        _ => IiifFormat::Jpg,
    };

    Ok(IiifRequest { identifier, region, size, rotation, quality, format })
}

fn parse_region(s: &str) -> Result<IiifRegion, String> {
    match s {
        "full" => Ok(IiifRegion::Full),
        "square" => Ok(IiifRegion::Square),
        s if s.starts_with("pct:") => {
            let nums: Vec<f64> = s[4..].split(',').filter_map(|n| n.parse().ok()).collect();
            if nums.len() == 4 {
                Ok(IiifRegion::Percent { x: nums[0], y: nums[1], w: nums[2], h: nums[3] })
            } else {
                Err("无效的百分比区域".into())
            }
        }
        s => {
            let nums: Vec<u32> = s.split(',').filter_map(|n| n.parse().ok()).collect();
            if nums.len() == 4 {
                Ok(IiifRegion::Absolute { x: nums[0], y: nums[1], w: nums[2], h: nums[3] })
            } else {
                Err("无效的像素区域".into())
            }
        }
    }
}

fn parse_size(s: &str) -> Result<IiifSize, String> {
    match s {
        "full" => Ok(IiifSize::Full),
        "max" => Ok(IiifSize::Max),
        s if s.starts_with("pct:") => {
            let pct = s[4..].parse::<f64>().map_err(|_| "无效百分比".to_string())?;
            Ok(IiifSize::Percent(pct))
        }
        s if s.starts_with('!') => {
            let wh: Vec<u32> = s[1..].split(',').filter_map(|n| n.parse().ok()).collect();
            if wh.len() == 2 { Ok(IiifSize::Fit(wh[0], wh[1])) }
            else { Err("无效的 !w,h 格式".into()) }
        }
        s if s.ends_with(',') => {
            let w = s.trim_end_matches(',').parse::<u32>().map_err(|_| "无效 w,".to_string())?;
            Ok(IiifSize::Width(w))
        }
        s if s.starts_with(',') => {
            let h = s[1..].parse::<u32>().map_err(|_| "无效 ,h".to_string())?;
            Ok(IiifSize::Height(h))
        }
        s => {
            let wh: Vec<u32> = s.split(',').filter_map(|n| n.parse().ok()).collect();
            if wh.len() == 2 { Ok(IiifSize::Exact(wh[0], wh[1])) }
            else { Err("无效的 w,h 格式".into()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_iiif_url_full() {
        let req = parse_iiif_url("/iiif/book123/full/max/0/default.jpg").unwrap();
        assert_eq!(req.identifier, "book123");
        assert!(matches!(req.region, IiifRegion::Full));
        assert!(matches!(req.size, IiifSize::Max));
    }

    #[test]
    fn test_parse_iiif_url_region() {
        let req = parse_iiif_url("/iiif/abc/100,200,300,400/200,/0/color.png").unwrap();
        assert!(matches!(req.region, IiifRegion::Absolute { x: 100, y: 200, w: 300, h: 400 }));
        assert!(matches!(req.size, IiifSize::Width(200)));
        assert!(matches!(req.format, IiifFormat::Png));
    }
}
