//! HTTP Handler 模块
//!
//! 阶段 1: 健康检查 + 首页
//! 阶段 3: 认证（注册 + 登录）
//! Phase 2: 书籍 CRUD

pub mod auth_handler;
pub mod book_handler;
pub mod health_handler;
pub mod page_handler;
