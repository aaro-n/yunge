-- 003_seed_default_user.sql — 首次启动时创建默认用户
-- 密码: demo1234  (bcrypt cost=12)
-- 使用 INSERT OR IGNORE，重复运行安全（已存在则跳过）

INSERT OR IGNORE INTO users (username, password_hash, role, created_at, updated_at)
VALUES ('demo', '$2b$12$OyM/krkItBVsrvjAE0.ag.7P.kV40y6xFBJyz8kUkUiNJGTxZjrVe', 'user', datetime('now'), datetime('now'));
