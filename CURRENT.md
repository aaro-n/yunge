# CURRENT.md — 当前任务单

任务：
1. 已完成：12 月讨论归档与蓝图对齐（2026-12-29）；同日二批文档止血（P0/P1 边界、PG19、单 crate base/features、yunge-cli、RFC 9457、JWT、S3 原始 PDF 优先；历史正文统一移至各文件末尾「历史方案（已弃用，仅作来源）」）。
2. P0 前置：按 `55` §7（D-46/D-48）完成 PostgreSQL 19 baseline 迁移（sqlx 切 postgres、全新 P0 001–004 迁移，不含内容包/搜索/outbox/种子用户；仓储改名 Pg*、testcontainers 测试、CI 加 postgres:19 服务，PG16 仅兼容 smoke）。
3. 免费准备期（至 1/15）：按 `78` §5 完成项目盘点、四项技术探针（`spike/` 隔离；Windows 探针用 **Flutter + pdfrx + PDFium**，路线已拍板）、资料包与环境准备。
4. 已拍板待排期（每个都是独立任务，与 PG 迁移分开提交）：
   - Axum 0.7 → 0.8 升级（`55` D-42：`:id` → `{id}`、`*rest` → `{*rest}`，全仓代码与蓝图示例统一改）。
   - 错误体改为 RFC 9457（`55` D-41：后端 `AppError` → `application/problem+json`，`web/src/api/` Zod 同步改，不做旧格式兼容）。
   - Windows 客户端正式开发（`55` D-43：Flutter + pdfrx + PDFium，探针通过后启动，春节 P0）。

做完后我能看到：
- `cargo test`（连真实 PG）全绿；服务端能启动、登录、建文档。
- 文档：`AGENTS.md`/`CURRENT.md` 就位，蓝图无互相冲突的口径。

明确不做：
- 不迁移 SQLite 旧数据（三句话第 1 条）。
- 不新建 xtask / spec.lock / SLOC 状态机。
- 春节 P2 范围（复杂批注、离线双向同步、第三方搜索等）现在不做。

当前状态（AI 更新，≤5 行）：
- 2026-12-29：六块讨论已归档（历史）；78/AGENTS/CURRENT/79 已落地；55 §1A D-34~D-50 生效。
- 文档收敛完成：P0/P1 边界、PG19、单 crate `base/features`、`yunge-cli`、RFC 9457、JWT、S3 原始 PDF 优先已统一。
- 历史文档已重排：15/17/03/06/39/47/49/51/38/08/02/09/37 的旧正文已统一放到文件末尾「历史方案（已弃用，仅作来源）」。
- 代码状态未变：仍为 SQLite 过渡态，PG19 baseline 001–004 未开始；下一步按任务 2 执行。
- 搜索/内容包/复杂批注/多设备离线同步保持 P1/P2，不进入春节 P0。

以后再说（AI 可追加，现在不做）：
- ICU4X icu_normalizer 引入 PoC；单书联想 doc_suggest。
