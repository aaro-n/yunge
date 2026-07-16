-- ============================================
-- 001_init_schema.sql
-- Book Server 初始数据库结构
-- PostgreSQL 16+
-- ============================================

-- --------------------------------------------
-- 1. 用户表
-- --------------------------------------------
CREATE TABLE users (
    id SERIAL PRIMARY KEY,
    email VARCHAR(255) UNIQUE NOT NULL,
    username VARCHAR(100) UNIQUE NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    display_name VARCHAR(100),
    avatar_url VARCHAR(500),
    is_active BOOLEAN DEFAULT true,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    last_login_at TIMESTAMPTZ
);

CREATE INDEX idx_users_email ON users(email);
CREATE INDEX idx_users_username ON users(username);

-- --------------------------------------------
-- 2. 文档表
-- --------------------------------------------
CREATE TABLE documents (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title VARCHAR(255) NOT NULL,
    description TEXT,
    s3_key VARCHAR(500) NOT NULL,
    mime_type VARCHAR(50) DEFAULT 'application/pdf',
    file_hash VARCHAR(64) NOT NULL,
    file_size_bytes BIGINT,
    page_count INTEGER,
    language VARCHAR(10) DEFAULT 'auto',
    koreader_hash VARCHAR(32),
    is_deleted BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(user_id, file_hash)
);

CREATE INDEX idx_documents_user ON documents(user_id);
CREATE INDEX idx_documents_hash ON documents(file_hash);
CREATE INDEX idx_documents_koreader_hash ON documents(koreader_hash);
CREATE INDEX idx_documents_created ON documents(user_id, created_at DESC);

-- --------------------------------------------
-- 3. 文档内容表（用于搜索）
-- --------------------------------------------
CREATE TABLE document_content (
    id SERIAL PRIMARY KEY,
    document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page_num INTEGER NOT NULL,
    raw_text TEXT NOT NULL,
    segmented_text TEXT,
    content_tsv tsvector GENERATED ALWAYS AS
        (to_tsvector('simple', coalesce(segmented_text, ''))) STORED,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(document_id, page_num)
);

CREATE INDEX idx_content_document ON document_content(document_id, page_num);
CREATE INDEX idx_content_tsv ON document_content USING GIN (content_tsv);

-- --------------------------------------------
-- 4. 标注表（W3C Web Annotation 兼容）
-- --------------------------------------------
CREATE TABLE annotations (
    id SERIAL PRIMARY KEY,
    w3c_id VARCHAR(255) UNIQUE,
    w3c_context TEXT DEFAULT 'http://www.w3.org/ns/anno.jsonld',
    document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    page_num INTEGER NOT NULL,
    locator_href TEXT,
    locator_type TEXT,
    locator_locations JSONB,
    locator_text JSONB,
    selector_type TEXT,
    selector_data JSONB,
    text_body TEXT,
    text_body_format VARCHAR(20) DEFAULT 'text/plain',
    context TEXT,
    annotation_type VARCHAR(20) NOT NULL,
    color VARCHAR(9) DEFAULT '#FFFF00',
    opacity REAL DEFAULT 0.3,
    motivation VARCHAR(20) NOT NULL,
    tags TEXT[] DEFAULT '{}',
    contains_spoiler BOOLEAN DEFAULT false,
    metadata JSONB DEFAULT '{}',
    created_iso VARCHAR(35),
    modified_iso VARCHAR(35),
    device_id VARCHAR(64),
    is_deleted BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

CREATE INDEX idx_ann_doc_page ON annotations(document_id, page_num);
CREATE INDEX idx_ann_user ON annotations(user_id);
CREATE INDEX idx_ann_motivation ON annotations(motivation);
CREATE INDEX idx_ann_selector_type ON annotations(selector_type);

-- --------------------------------------------
-- 5. 阅读进度表（Readium Locator 兼容）
-- --------------------------------------------
CREATE TABLE progressions (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    locator_json JSONB NOT NULL,
    locator_href TEXT,
    page_num INTEGER,
    total_progression REAL,
    completed BOOLEAN DEFAULT false,
    device_id VARCHAR(64),
    device_name VARCHAR(100),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(user_id, document_id, device_id)
);

CREATE INDEX idx_progressions_user_doc ON progressions(user_id, document_id);
CREATE INDEX idx_progressions_device ON progressions(device_id);

-- --------------------------------------------
-- 6. S3 签名 URL 缓存表
-- --------------------------------------------
CREATE TABLE presigned_urls (
    s3_key VARCHAR(500) PRIMARY KEY,
    url TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

CREATE INDEX idx_presigned_expires ON presigned_urls(expires_at);

-- --------------------------------------------
-- 7. API Key 表
-- --------------------------------------------
CREATE TABLE api_keys (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key_hash VARCHAR(64) NOT NULL,
    key_prefix VARCHAR(8) NOT NULL,
    name VARCHAR(100) NOT NULL,
    is_active BOOLEAN DEFAULT true,
    expires_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    last_used_ip INET,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(key_hash)
);

CREATE INDEX idx_api_keys_user ON api_keys(user_id);
CREATE INDEX idx_api_keys_active ON api_keys(user_id, is_active);

-- --------------------------------------------
-- 8. Kobo SyncPoint 表（Phase 2）
-- --------------------------------------------
CREATE TABLE kobo_sync_points (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    continuation_token VARCHAR(64) NOT NULL,
    last_synced_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(user_id, continuation_token)
);
