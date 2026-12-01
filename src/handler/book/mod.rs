//! 书籍/文档 Handler — 按关注点拆分（单文件 ≤400 行，见 `55-ADR` D-24）
//!
//! - `dto`：请求 DTO 与公共常量
//! - `crud`：元数据 CRUD 与搜索
//! - `upload`：multipart 流式落盘 + 魔数校验
//! - `file`：Range 下载 / 在线阅读
//!
//! 所有 Handler 都从 `Extension<Claims>` 读取 `uid`，
//! 并把 `uid` 透传给 Service/Repository —— 数据隔离不依赖任何默认值。

pub mod crud;
pub mod dto;
pub mod file;
pub mod upload;

pub use crud::{create_book, delete_book, get_book, list_books, search_books, update_book};
pub use file::download_book;
pub use upload::{upload_body_limit, upload_book};
