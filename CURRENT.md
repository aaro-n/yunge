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

明确不做：
- 不迁移 SQLite 旧数据，也不改造/兼容旧 `src/`、`web/` 实现（`55` D-54）。
- 不新建 xtask / spec.lock / SLOC 状态机。
- 春节 P2 范围（复杂批注、离线双向同步、第三方搜索等）现在不做。

当前状态（AI 更新，≤5 行）：
- 2026-12-29：六块讨论已归档（历史）；78/AGENTS/CURRENT/79 已落地；55 D-44~D-55 生效（D-55：春节必须 Windows 基础客户端 + 服务端 API；服务端不要求网页；Web 网页可选/最好有）。
- 文档收敛完成：P0/P1 边界（Windows 基础客户端 + 服务端 API P0；服务端可无网页；Web 可选/最好有，不进 P0 验收）、PG19、单 crate `base+api/features`、二进制 `yunge-server` + CLI `yunge`（短别名 `yg`）、RFC 9457、JWT、Argon2id、环境变量配置（`YUNGE_*`/`YG_*`）、S3 原始 PDF 优先已统一。
- 历史文档已重排：15/17/03/06/39/47/49/51/38/08/02/09/37/48/19 的旧正文/旧示例已统一放到文件末尾或标明历史。
- 密码哈希已切 Argon2id（`argon2 0.6`，移除 bcrypt）；命名定稿（服务端 `yunge-server`、CLI `yunge`/`yg`，根 `Cargo.toml` 已设 `autobins=false`，CLI 代码尚未编写）；`cargo test` 57 项通过；**这些旧代码已按 `55` D-54 全部废弃，仅作历史记录**；PG19 baseline 与重建均未开始。
- 搜索/内容包/复杂批注/多设备离线同步保持 P1/P2，不进入春节 P0。

以后再说（AI 可追加，现在不做）：
- ICU4X icu_normalizer 引入 PoC；单书联想 doc_suggest。
