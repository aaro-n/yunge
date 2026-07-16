//! 认证服务 — 用户注册
//!
//! 参考: 52-MVP 阶段 2

use std::sync::Arc;
use crate::domain::User;
use crate::repository::UserRepo;
use crate::util::AppError;

pub struct AuthService {
    user_repo: Arc<dyn UserRepo>,
}

impl AuthService {
    pub fn new(user_repo: Arc<dyn UserRepo>) -> Self {
        Self { user_repo }
    }

    /// 注册新用户（阶段 2: 明文密码，阶段 3 加 bcrypt）
    pub async fn register(
        &self,
        username: &str,
        password: &str,
    ) -> Result<User, AppError> {
        // 检查用户名是否已存在
        if self.user_repo.find_by_username(username).await?.is_some() {
            return Err(AppError::Conflict(format!("用户名已存在: {username}")));
        }

        // 阶段 2: 明文存储（阶段 3 改为 bcrypt）
        let user = User::new(username.into(), password.into());
        self.user_repo.create(&user).await
    }
}
