# CURRENT.md — 当前任务单

> **保护规则**：本文件的任务目标、任务范围、优先级、维护者决定及授权边界属于 P0（完整清单见 `79` §5）。AI 只能更新「当前状态」和「以后再说」；不得借状态更新改变任务内容、优先级、验收条件、范围或维护者决策。

## 当前阶段

- **Greenfield 重建前准备期**：旧 `src/`、`web/` 已按 `55` D-54 全部废弃；不迁移旧数据、不兼容旧实现，新实现按 `79` 从空白重建。免费准备期至 1/15（`78` §5）。

## 当前任务

> 任务编号沿用原任务单；已完成的任务 1（12 月讨论归档与蓝图对齐）已归档到 `PROGRESS.md`，不再列为当前任务。

1. **任务 2 — P0 前置（Greenfield 重建，`55` D-54）**：旧 `src/`、`web/` 全部废弃、不兼容、不迁移；按 `79` 从空白重建 `src/base/` + `src/api/` + `src/features/` + `src/bin/yunge.rs`；根 `migrations/` 建 PG19 baseline 001–004（表范围按 `55` §7.2 / D-48 / D-60：users/documents/progressions/bookmarks/highlights/upload_intents，不含内容包/搜索/outbox/种子用户）；`sqlx` 只启用 `postgres`；仓储直接 `Pg*`；testcontainers 真实 PG19；CI 加 `postgres:19` 服务（PG16 仅兼容 smoke）。旧代码删除/归档单独立项，不混入重建提交。
2. **任务 3 — 免费准备期（至 1/15，`78` §5）**：完成 12/29–1/4 项目盘点、1/5–1/10 四项技术探针（`spike/` 隔离；Windows 探针用 **Flutter + pdfrx + PDFium**，路线已拍板）、1/11–1/15 资料包与环境准备。
3. **任务 4 — 已拍板待排期**（每个都是独立任务，与重建分开提交）：
   - 新代码直接按 Axum 0.8（`{id}` / `{*rest}` 语法）与 RFC 9457（`55` D-41/D-42/D-65）；不对旧代码做 0.7→0.8 升级。
   - Windows 客户端正式开发（`55` D-43：Flutter + pdfrx + PDFium，探针通过后启动，春节 P0）。

### 做完后我能看到（验收目标）

- `cargo test`（连真实 PG）全绿；服务端能启动、登录、建文档。
- 文档：`AGENTS.md`/`CURRENT.md` 就位，蓝图无互相冲突的口径。
- 文档改动按 `95/90` §11 记录：改结论先查 `90` 排除速查 → 改 `55` → 同步专题并在改动文档补「修订记录」（含复查触发）；新决策在 `90` 对应领域小节补一行、并在 §9 登记复查触发。

### 明确不做

- 不迁移 SQLite 旧数据，也不改造/兼容旧 `src/`、`web/` 实现（`55` D-54）。
- 不新建 xtask / spec.lock / SLOC 状态机。
- 春节 P2 范围（复杂批注、离线双向同步、第三方搜索等）现在不做。
- 缓存架构研究不实施、不写入 `55`、不改计划；维护者确认前不得实施（`78` §4B；`55` 无相关 ADR）。
- 不擅自扩大本阶段范围（`78` §2）。

## 当前状态（实施状态，AI 更新）

状态口径：`78` §2 任务状态（NOT STARTED / IN PROGRESS / IMPLEMENTED / TESTED / VERIFIED / BLOCKED / DEFERRED）+ 研究/决策/文档状态（RESEARCHED 调研完成 / DECIDED 已批准决策 / DOCUMENTED 文档已同步）。研究完成 ≠ 实施完成；决策批准 ≠ 代码实现；文档完成 ≠ 测试通过。

- **任务 1（12 月讨论归档与蓝图对齐）**：DOCUMENTED（2026-12-29/30 文档已同步并归档；历史明细见 `PROGRESS.md`）。
- **任务 2（P0 前置：PG19 baseline + 新服务端基座）**：NOT_STARTED（根 `migrations/` 尚未创建；无 `src/base/`、`src/api/`、`src/features/`、`src/bin/`；当前 `Cargo.toml` 仍为旧代码 Axum 0.7 / `sqlx` `sqlite` 过渡态）。
- **任务 3（免费准备期，至 1/15）**：IN_PROGRESS（准备期已开始；四项技术探针 NOT_STARTED，无 `spike/` 结论；资料包与环境准备未记录完成）。
- **任务 4（已拍板待排期）**：相关决策 DECIDED/DOCUMENTED，代码 NOT_STARTED；缓存架构仅 RESEARCHED（`95/85`、`95/86`、`10/87`、`10/88`、`reference/projects/README.md` §十一/§十二），未写入 `55`、不实施、不改计划。
- **文档治理（2026-12-30）**：审查遗留的文档修正已 DOCUMENTED（`90` 静态链接、`60` MSRV、`53` 46/76 项目统计及本轮契约/边界/故障矩阵等，对应文档与 `90` §10 为准）；实现状态仍以上述任务为准。
- **CI 门禁待补（`79` §2.3 L84；`78` L174 计划 12/29–1/4）**：NOT_STARTED — 5 项：clippy `--all-targets`、第二遍 `--force-warn`（落地前先修 Gemini B-1 三洞）、`cargo deny check` 接入 CI、真 PG 测试服务改 PostgreSQL 19、`Swatinem/rust-cache`；门禁 1（行数锁）已由 `build.rs`（400/800，`scripts/file-size.policy`）与 `scripts/check-file-size.sh` 生效。
- **Git**：本文件不缓存本地分支、HEAD 或工作区状态（这些信息会过期）。每次任务开始必须重新执行 `git status --short --branch`、`git branch --show-current`、`git rev-parse HEAD`、`git diff --stat HEAD --`、`git diff --name-status HEAD --` 核对当前状态（见 `77` §4 第 0 步）；如确需记录状态快照，必须注明观察时间与对应 commit SHA。

## 已批准但尚未实施的关键决策（DECIDED，未 IMPLEMENTED）

- 旧 `src/`、`web/` 废弃、新代码 Greenfield 重建（`55` D-54）；P0 范围与交付（D-44/D-55）。
- RFC 9457 错误体（D-41）；新代码直接 Axum 0.8（D-42/D-65）；`yunge`/`yunge-server` 与 CLI 落位（D-47/D-53）；Argon2id（D-51）；环境变量配置契约（D-52）。
- 高亮 `rects[]` 多矩形（D-56）；JWT `token_version`/`is_active` 每请求 PK 校验 + 首个管理员仅空库可注册 + Argon2 `Semaphore`（D-57）；Flutter 本地库 SQLite + Drift（D-58）；S3 `inbox/` 服务端定时清理（D-59）；P0 `upload_intents` baseline（D-60）；P0 Multipart 上传（D-61）。
- 搜索（P1/P2，不进入 P0）：SeekStorm 为第三方首选候选但 `external` 暂缓启用（D-62/D-63）；`tokens.jsonl` 不进入正式内容包（D-64）。
- 文件保护与授权统一（D-66）：文档已同步；Zed/GitHub 物理权限未执行/未验证。

## 当前阻塞

- 无已确认硬阻塞。前置条件与探针/环境风险按 `78` §5 核对；未记录 ≠ 已完成。

## 下一步

- 按 `78` §5 推进：12/29–1/4 任务 3 项目盘点（STATUS/P0 清单/待决项）→ 1/5–1/10 四项技术探针（`spike/` 隔离）→ 1/11–1/15 资料包与环境。
- 任务 2 的 PG19 baseline（含 `55` D-60 `upload_intents`）与新服务端基座从 12/29 起即可推进，不等 1/25（`78` §5 注）。

## 以后再说（AI 可追加，现在不做）

- ICU4X icu_normalizer 引入 PoC；单书联想 doc_suggest。
- 后续文档修正（需单独授权，不混入当前任务）：新发现的过期表述/冲突另立任务；已完成项记入对应文档与 `90` §10。
- **文件保护物理权限验证（延期处理）**
  - **问题：** Zed 文件保护、GitHub Ruleset/分支保护等物理权限尚未完成实际验证。
  - **延期原因：** 春节开发计划优先保障 P0 核心功能，开发时间有限，本次暂缓，不阻塞 P0 开发。
  - **后续时机：** 在部署治理和文件保护机制实际落地阶段，分别验证本地编辑器保护与 GitHub 远程仓库权限。
  - **当前状态：** 未验证，不得描述为已配置或已生效。
