-- 004: 多租户隔离 — documents 归属到具体用户
--
-- 背景：002 创建的 documents 表没有 user_id，任何登录用户都能读写全库书籍。
-- 说明：
--   * 不能直接修改 001/002（sqlx migrate 会校验已应用迁移的 checksum）；
--   * SQLite 的 ADD COLUMN 无法同时加 NOT NULL 约束（除非常量默认值），
--     这里先加可空列 + 回填历史数据，再由应用层强制写入 user_id；
--   * 历史数据统一归属到最早创建的用户（通常是 003 种子的 demo）。

ALTER TABLE documents ADD COLUMN user_id INTEGER REFERENCES users(id) ON DELETE CASCADE;

UPDATE documents
SET user_id = (SELECT id FROM users ORDER BY id LIMIT 1)
WHERE user_id IS NULL;

CREATE INDEX IF NOT EXISTS idx_documents_user_id ON documents(user_id);
-- 书架列表/搜索的主查询是「某用户 + 倒序分页」，复合索引覆盖该模式
CREATE INDEX IF NOT EXISTS idx_documents_user_id_id ON documents(user_id, id DESC);
