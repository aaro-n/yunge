# CURRENT.md — 当前任务单

任务：
1. 已完成：12 月讨论归档与蓝图对齐（2026-12-29）；同日二批文档止血（P0/P1 边界、PG19、单 crate base/features、命名定稿 `yunge-server` / `yunge`(`yg`)、RFC 9457、JWT、S3 原始 PDF 优先；历史正文统一移至各文件末尾「历史方案（已弃用，仅作来源）」）。
2. P0 前置（Greenfield 重建，`55` D-54）：旧 `src/`、`web/` 全部废弃、不兼容、不迁移；按 `79` 从空白重建 `src/base/` + `src/api/` + `src/features/` + `src/bin/yunge.rs`；根 `migrations/` 建 PG19 baseline 001–004（users/documents/progressions/bookmarks/highlights，不含内容包/搜索/outbox/种子用户）；`sqlx` 只启用 `postgres`；仓储直接 `Pg*`；testcontainers 真实 PG19；CI 加 `postgres:19` 服务（PG16 仅兼容 smoke）。旧代码删除/归档单独立项，不混入重建提交。
3. 免费准备期（至 1/15）：按 `78` §5 完成项目盘点、四项技术探针（`spike/` 隔离；Windows 探针用 **Flutter + pdfrx + PDFium**，路线已拍板）、资料包与环境准备。
4. 已拍板待排期（每个都是独立任务，与重建分开提交）：
   - 新代码直接按 Axum 0.8（`{id}` 语法）与 RFC 9457（`55` D-41/D-42）；不对旧代码做 0.7→0.8 升级。
   - Windows 客户端正式开发（`55` D-43：Flutter + pdfrx + PDFium，探针通过后启动，春节 P0）。

做完后我能看到：
- `cargo test`（连真实 PG）全绿；服务端能启动、登录、建文档。
- 文档：`AGENTS.md`/`CURRENT.md` 就位，蓝图无互相冲突的口径。
- 文档改动按 `95/90` §11 记录：改结论先查 `90` 排除速查 → 改 `55` → 同步专题并在改动文档补「修订记录」（含复查触发）；新决策在 `90` 对应领域小节补一行、并在 §9 登记复查触发。

明确不做：
- 不迁移 SQLite 旧数据，也不改造/兼容旧 `src/`、`web/` 实现（`55` D-54）。
- 不新建 xtask / spec.lock / SLOC 状态机。
- 春节 P2 范围（复杂批注、离线双向同步、第三方搜索等）现在不做。

当前状态（AI 更新，≤5 行）：
- 2026-12-30：评审收敛（`55` D-56~D-59）：高亮 `rects[]`；JWT `token_version`+`is_active` 每请求 PK 校验 + 首个管理员仅空库可注册 + Argon2 Semaphore；Flutter 本地库 SQLite+Drift；S3 `inbox/` 定时清理。另完成缓存架构**研究**（不实施）：`95/85` 讨论史、`95/86` 调研、`10/87` 长期蓝图研究稿、`10/88` 21 项待选择；`78` 加预留口、`16`/`17` 加注、`reference/projects/README.md` §十一登记 15 个 `cache-*`、`reference-code` 新增 #38-40（REFERENCE_ONLY，未接入）；维护者确认前缀 `yunge:`，缓存架构仍不写 `55`、不实施、不改计划。扩展研究（数据复用/HTTP 其他协议/同步边界）：内容已并入 `95/85` §4A、`95/86` §10–§11、`10/87` §19、`10/88` §9，参考目录 §十二 7 个、`reference-code` #41-42（均仅研究，不写 `55`/不改 `78`；不再保留 `research/` 目录）。同日晚完成 S3 存储架构审查（仅文档、不实施）：新增 `blueprints/20-数据库与存储/17-S3存储架构审查与改进方案.md`，修订 `16`/`07`/`04`/`55` §1C/`15`/`14`/`README`（功能矩阵、逐项差异、上传意图与 GC、待选择登记）；未改代码/迁移、未提交。随后维护者授权拍板 `55` D-60（`upload_intents` 入 P0 baseline）与 D-61（P0 支持 Multipart），已同步 `04`/`16`/`07`/`14`/`15`/`17`/`55` §1D；仍未改代码/迁移、未提交。同日完成搜索文档审查与 SeekStorm 首选候选对齐（仅文档、不实施）：`55` D-62、`60` v7.4（通用契约与 Tantivy 适配层分离）、`71`/`72`/`73`/`89`、README/reference 及现行文档口径；本地 `reference/seacher/SeekStorm` 固定 v5.4.0（ignored）；SeekStorm PoC 未执行、P0/P1 范围未变。同日补成熟搜索项目对照（Tantivy/Meilisearch/Typesense/Groonga/Manticore/Bleve，本地快照）并写入 `89` §3.6/§3.6.1；随后维护者拍板 `55` D-63（`external` 暂缓启用，维持 `60` S-6/S-12，不另立有界候选合同，不启动 SeekStorm PoC/实现）与 D-64（`tokens.jsonl` 不进入正式内容包，只固定 `analyzer_id`/`analyzer_version`/`analyzer_data_version`/`normalizer_version`），已同步 `60` v7.5/`72` v0.4/`73` v0.8/`71` 头部/`89`/README；仍未改代码/迁移、未执行 PoC、P0/P1 范围未变。同日维护者授权在 `AGENTS.md`/`CURRENT.md` 补 `95/90` 入口与文档变更记录规则。
- 2026-12-29：六块讨论已归档；`55` D-44~D-55 生效（春节必须 Windows 基础客户端 + 服务端 API；服务端不要求网页；Web 可选/最好有）；文档收敛（P0/P1 边界、PG19、单 crate `base+api/features`、`yunge-server`/`yunge`/`yg`、RFC 9457、JWT、Argon2id、`YUNGE_*`/`YG_*`、S3 原始 PDF 优先）。
- 历史文档已重排（15/17/03/06/39/47/49/51/38/08/02/09/37/48/19 旧正文/示例标历史）；旧代码按 `55` D-54 全部废弃，仅作历史记录（`cargo test` 57 项为旧结果）。
- 上游参考同步：`reference/projects/` 新增 8 个固定版本部分同步（pdfrx/zotero-reader/pdfjs/pgroonga/icu4x/drift/kavita-upstream/immich-mobile），登记在 `reference/projects/README.md` §十；新增参考代码 #36/#37。
- 搜索/内容包/复杂批注/多设备离线同步保持 P1/P2；PG19 baseline 与重建未开始；本次文档改动**未提交、未推送**。

以后再说（AI 可追加，现在不做）：
- ICU4X icu_normalizer 引入 PoC；单书联想 doc_suggest。
