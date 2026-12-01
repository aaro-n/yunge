-- 搜索后端对照测试 schema。
--
-- 对齐 blueprints/30-搜索/71 §4.1 / §4.2（仅保留本 PoC 需要的列）：
--   * documents：书目、语言/ts_config、内容版本、导入状态
--   * document_chunks：content_nfc / content_norm、坐标、locator、版本
--   * truth：ground truth（朴素子串扫描），不参与被测查询
--
-- 同一份 schema 用于 native 与 pgroonga 两种实例模式；两者只改变索引。
-- pgroonga 模式下 ts_config 为 NULL，因此 content_tsv 生成列也为 NULL，
-- 不维护 GIN；native 模式下 ts_config 为 simple/english，GIN 生效。

CREATE TABLE documents (
    id                     BIGINT PRIMARY KEY,
    user_id                BIGINT NOT NULL DEFAULT 1,
    title                  TEXT NOT NULL,
    author                 TEXT,
    title_norm             TEXT NOT NULL,
    author_norm            TEXT,
    language               VARCHAR(16) NOT NULL DEFAULT 'auto',
    language_source        VARCHAR(20) NOT NULL DEFAULT 'fallback',
    language_confidence    REAL,
    ts_config              REGCONFIG,
    content_version        BIGINT NOT NULL DEFAULT 1,
    active_content_version BIGINT NOT NULL DEFAULT 1,
    import_state           VARCHAR(20) NOT NULL DEFAULT 'ready',
    created_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, id)
);

CREATE TABLE document_chunks (
    chunk_id       BIGINT PRIMARY KEY,
    document_id    BIGINT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    chunk_no       INTEGER NOT NULL,
    content_nfc    TEXT NOT NULL,
    content_norm   TEXT NOT NULL,
    ts_config      REGCONFIG,
    content_tsv    TSVECTOR GENERATED ALWAYS AS
                     (to_tsvector(ts_config, content_norm)) STORED,
    search_backend VARCHAR(20) NOT NULL,
    char_start     BIGINT NOT NULL,
    char_end       BIGINT NOT NULL,
    locator        JSONB NOT NULL,
    content_version BIGINT NOT NULL,
    UNIQUE (document_id, content_version, chunk_no),
    CHECK (chunk_no >= 0),
    CHECK (char_start >= 0),
    CHECK (char_end > char_start),
    CHECK (char_end - char_start = char_length(content_nfc))
);

CREATE INDEX idx_chunks_doc
    ON document_chunks (document_id, content_version, chunk_no);

CREATE TABLE truth (
    qid      INTEGER NOT NULL,
    chunk_id BIGINT NOT NULL,
    PRIMARY KEY (qid, chunk_id)
);
