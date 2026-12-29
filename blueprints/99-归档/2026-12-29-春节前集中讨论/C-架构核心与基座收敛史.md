# 存档 C — 架构、基座与治理讨论的完整收敛史（2026-12-23 → 12-28）

> **性质**：历史存档。本文件记录一个月内架构讨论的完整演化链与最终收敛结论；冲突已被后续轮次取代的旧方案一律保留记录但不作为实施依据。
> **来源**：框架讨论存档（12-23）、审查补充（12-23 三份）、仓库对齐版（12-26）、基座实测复查（12-28）、架构总评与纠偏批阅（Gemini，12-28）、基座定义与对话记录（12-28）。
> **执行版结论**已摘入 `55-全局架构收敛决议.md`（2026-12-29 修订）与根目录 `AGENTS.md` / `CURRENT.md`。

---

## 1. 五大阶段（整段讨论的真实演化）

1. **画大图**（12-23 框架讨论）：分层、原则、大量未决项；"内核"混了三件事。
2. **加治理框架**（补充1）：拆核心、否决对内万能转换口（God Hub）、最小切片。
3. **堆模板与锁**（补充6/7 + 定稿 v2）：行数状态机、spec.lock、四阶段流程、违规处理总表。
4. **实测拆穿虚火**（12-28 基座实测复查）：按 v2 搭建后第一条命令就失败，证明"定稿"未被运行过。
5. **砍回最小闭环**（12-28 二次收敛）：基座 = 公共代码 + 样板功能 + 四道门禁 + 两页纸。

**病根总结（后续 AI 必须记住）**：
- 问什么答什么，很少有人先问"要不要做"；AI 看不到仓库就默认从零开始设计。
- "定稿""无盲区"是语气，不是验证；每轮只加不删，规则体系本身长成了"钛合金轮子"。
- 新对话之间不记得，于是重复且冲突。

---

## 2. 逻辑架构（保留的正确部分）

五层逻辑模型：**客户端层 → 服务端业务层 → 基础能力层（DB / 对象存储 / API / 认证）→ 扩展服务层（可选）→ 架构内核（只做开发期约束，不进生产）**。

- 浏览器前端 = 运行在浏览器里的客户端程序（HTML/CSS/JS + PDF 阅读器），与后端通过公开 API 通信；
- 后端内部模块默认**同进程 Rust 模块**直接互调，不搞内部 HTTP、不搞微服务；
- 数据库与 S3 互不直接依赖，由业务模块协调（上传流程：建记录 → 传对象 → 更新状态）；
- 一级基础能力先建最小稳定契约，不提前实现全功能清单。

---

## 3. 桶 A–E 归位模型（保留的决策工具）

| 桶 | 位置 | 内容 |
| :-- | :-- | :-- |
| A | 编译期（0 自研脚本） | 编译器/Cargo/Clippy 原生硬规则：私有可见性、crate 边界、`disallowed-methods` 禁读环境变量、禁 `print_stdout`/`unwrap` 等 |
| B | 开发/CI 期门禁 | build.rs 行数锁、`cargo fmt`/`clippy`、测试、`cargo-deny`、受保护路径守卫（不进生产二进制） |
| C | 生产期纯基座 | 极薄公共代码：`Config`/`AppError`/`CurrentUser`/`telemetry`/`state`（装配入口按单 crate 归 `base/`） |
| D | 生产期实现 | `db`/`storage`/业务模块/可选扩展/`server` 装配入口 |
| E | 文档与人工治理 | 任务范围、是否过度设计、依赖审批、规则变更授权——机器判不了，靠人 |

**4 问秒判法**（新规则/新功能落位）：1. 编译器能否拦？→ 桶 A；2. 开发/CI 期能否脚本明确判过/不过且不进生产？→ 桶 B；3. 上线后所有模块都必须共用的"语言/格式/标准"且不含业务？→ 桶 C；4. 需要连外部资源/存数据/做业务/接 HTTP？→ 桶 D；否则 → 桶 E。

**复杂度止损 4 问**（往"核心"加东西前）：解决的是眼前真实风险吗？原生能力为何不行？开发者 5–10 分钟能否看懂？任一否定即拒绝入核。

---

## 4. 明确否决的机制（永久禁止清单，后续对话不得重启）

> 每一项都必须写明**为什么排除**——否则新对话的 AI 会把它们当"好主意"重新加回来。当前执行版见 `../../10-架构/79-基座与门禁规范.md`。

| 排除项 | 为什么排除（证据/理由） |
| :-- | :-- |
| 对内万能转换口（God Hub） | 废掉 Rust 编译期类型检查（字符串/`Value` 路由编译全过、线上才爆）；违背"新增业务不改内核"；变相引入被禁的事件总线/模块注册中心；排障与 Token 成本暴增。正确做法：业务模块直调 `db`/`storage` 强类型函数 |
| 无第二个真实实现前的通用 Repository / 存储 `trait` | 提前抽象放大泛型/生命周期报错（AI 易死循环）；维护无人使用的空壳；未来按需重构成本低于长期背负过度抽象。已有的不为此重构，新增禁止 |
| 通用插件系统、动态库加载、WASM 运行时、事件总线、服务发现、分布式事务框架、通用工作流引擎、DI 容器、模块注册中心、复杂权限引擎、通用消息系统、AI Agent 管理平台 | 都是"听起来先进"但与当前真实需求无关的机制；每加一项就多一个常驻组件/运维面/失败模式，违背 512 MB 与单人维护基线。出现第二个真实需求前一律不建 |
| 黑盒 ORM 自动同步表结构 | 表结构不可审计，十年数据存活要求纯 SQL 顺序迁移；`sqlx-cli` 的 `_sqlx_migrations` 自带校验和防篡改 |
| 三方互嵌 SHA 锁（蓝图/测试/代码互嵌哈希） | 改 1 行代码动 3 个文件；防不住 AI 顺手重刷哈希拿绿灯；破坏 TDD 节奏；Git 本身就是内容哈希树，重复造轮子 |
| `scripts/spec.lock` + `check-spec.sh` | 锁文件 AI 同样能改，假绿灯；对非科班维护者增加额外手工流程，收益低于成本（12-28 收敛结论） |
| 150 行 SLOC 状态机（替代 `wc -l`） | 过度工程：正确率高但为排除注释/空行写状态机不值；保持 `wc -l` + "禁删注释凑行数"即可（AI补充6 结论 + 12-28 收敛） |
| `xtask/`（绝不新建） | 12-28 沙箱实测：缺 `.cargo` 别名第一步就跑不通；自身过不了 clippy；`forbid` 卡死 tokio 宏；且现有 build.rs/scripts/CI 已覆盖需要的能力。用现有四道门禁 |
| `SPLIT-001`（基准/业务同 PR 禁令） | 实测会锁死：新模块一次提交被拦、孤立 crate 无法解析、依赖升级被误拦；用"维护者看文件清单"代替 |
| `allow-baseline`/`allow-no-test` 标签门禁 | 标签会一直留在 PR 上，AI 之后推送同类改动自动放行；且有绕过面（`.cargo` cap-lints 等）。用权限隔离（不给 AI 标签/合并权限）代替 |
| 按路径判断的守卫脚本 / OpenAPI 路径文本匹配 / `grep tracing::` | 文本匹配可被注释/字符串/换行绕过（12-28 实测假测试与多行空测试都能过）；验收靠看测试 diff 而非正则 |
| 把治理工具塞进生产运行时 | 架构检查器/文档生成器/CI gate 只存在开发和 CI 阶段；生产二进制不加常驻治理组件，不增内存与启动面 |
| 预建"统一索引包"之外的预埋抽象（为未实现功能写空接口） | 未来需求今天写 0 行；真要做时开新文件夹，只依赖基座公共代码 |

> **被排除 = 永久排除**：后续任何 AI 重新提出上述方案时，先看本表与 `79`，不重新论证、不重新拉回。

---

## 5. 定稿 v2 的实测问题（12-28 沙箱验证，证明其不可用）

| # | 问题 | 后果 |
| :-- | :-- | :-- |
| 1 | 缺 `.cargo/config.toml` 别名 | `cargo xtask check` 第一步就报 no such command |
| 2 | `unwrap_used/expect_used = "forbid"` | `#[tokio::main]`/`#[tokio::test]` 宏展开无法编译，服务起不来、测试写不了 |
| 3 | xtask 自身过不了 `clippy -D warnings` | 门禁在自己身上红灯 |
| 4 | `cargo fmt` 把 `#[expect]` 折行 | xtask 只认单行字符串，合法代码报 LINT-001 |
| 5 | `cargo deny check` 本身失败且 xtask/CI 从不运行它 | `deny.toml` 是摆设 |
| 6 | 工作区成员没有 `server` | 没有可运行程序 |
| 7 | SPLIT-001 | 新模块一次提交被拦；拆开后孤立 crate 无法解析；依赖升级也误拦 |

**可绕过的四个洞**：`.cargo/config.toml` 加 `--cap-lints=allow` 关掉全部 lint；改 `deny` 后用 `#[cfg_attr(all(), allow(...))]` 绕过；crate 漏写 `[lints] workspace = true`；写多行"空测试"冒充 TDD。结论：**不存在"无盲区"的文本守卫**。

**两处"以为强制了其实没有"**：`clippy.toml` 只设 `too-many-lines-threshold` 不生效，必须把 lint 本身打开；`#[cfg(standalone)]` 共享 build.rs 写法会触发 `unexpected_cfgs`（已确认不采用）。

---

## 6. 12-28 最终收敛：v3 可执行基座 + 两页纸（现行执行版）

### 6.1 基座 = 四样

1. **公共代码（`src/base/`）**：`config.rs`（唯一读环境变量处，Fail-Fast）/ `error.rs`（唯一错误类型，RFC 9457 结构化，内部细节不外泄）/ `auth.rs`（当前用户身份）/ `log.rs`（日志与 request_id）/ `state.rs`（连接池与对象存储只在装配入口创建一次）。准入规则：第二个功能真正要用时才移入；业务规则、为未来准备的抽象不进。
2. **一个样板功能**（第二个功能照抄它）：路由 + 处理 + SQL + ≤30 行 README + 日志 + 统一错误 + 按用户过滤。**4 条标配测试：正常流程、越权返回 404、失败不留脏数据、超限被拒**（不适用的写明原因）。
3. **门禁（4 道 + 1 提醒 + 权限隔离）**：
   - `build.rs` 行数限制（保留现有 `wc -l` 400/800 双阈值）；
   - `cargo fmt --check` + `clippy -D warnings` + 第二遍 `--force-warn`（修掉 Gemini B-1 的三个洞：必须 `set -euo pipefail` 保住 clippy 退出码；测试目标单独处理；只对 `build.rs` 已登记的打印例外放行，另堵 `panic!()`/`todo!()`/`unimplemented!()`/裸切片）；
   - `cargo test`（连真实 PostgreSQL）；
   - `cargo deny check`（接进 CI）；
   - `scripts/size-warning.sh`：超过 10 个文件 / 400 行 / 新增依赖只**提醒不拦截**（`::warning::` + STEP_SUMMARY）；
   - GitHub Ruleset + 权限隔离（防 AI 自改规则，详见第 7 节）。
4. **两页纸**：根 `AGENTS.md`（≤40–50 行硬红线）+ `CURRENT.md`（任务单：任务 / 做完后我能看到 / 明确不做 / 当前状态 ≤5 行 / 以后再说）。

### 6.2 目录形态

```
src/main.rs           装配：读配置、连库、挂路由
src/base/             config.rs error.rs auth.rs log.rs state.rs
src/features/         每个功能一个文件夹（documents/、bookmarks/…）
src/tests/            每个功能一个测试文件
migrations/           纯 SQL
AGENTS.md  CURRENT.md
```

新增功能 = 新文件夹 + 一行路由 + 一个迁移 + 一个测试文件；删掉一个功能其余测试仍通过（依赖它的除外）。"Linux 内核式稳定接口"只适用于**对外 API、数据库结构、对象键规则、导出格式**，内部函数与 trait 不承诺稳定。

### 6.3 网页端 AI 固定指令（放入网页 AI 项目指令）

1. 开始前先读 `AGENTS.md` 和 `CURRENT.md`；读不到就直说，不要猜进度。
2. 只讨论 `CURRENT.md` 里的任务，其他想法记到"以后再说"。
3. 审查先看是否超出 `CURRENT.md` 范围，超出就指出。
4. 只分 BLOCKER / UNCERTAIN / PASS，只报能指出文件和行号的实际问题。
5. 提到库、版本、功能时给链接；没查到写 UNCERTAIN。
6. 我的要求可能不合理时直接说，并给一个更简单的做法。

### 6.4 基座合格性检验（不看代码）

1. 新开对话只说一句任务，AI 是否：先说出当前任务和不做什么 → 照样板放文件 → 想扩大范围时停下来问 → 结束给可亲手操作的验证步骤。
2. 演示两件事：新增功能只多一个文件夹一行路由一个迁移一个测试；用户 B 访问用户 A 的书返回 404。

---

## 7. 防 AI 偷改规则的物理手段（优于贴标签）

- **权限隔离优先于事后检查**：给本地 AI 细粒度/机器账号 token，只授予仓库 Contents 写权限，**不给** Workflows / Pull requests / Administration；WSL 里不要登录维护者本人账号。
- **Zed 工具权限**（对 Zed 内置 agent 生效）：`edit_file`/`write_file`/`delete_path` 的 `always_deny` 覆盖 `.github/`、`.cargo/`、`AGENTS.md`、`Cargo.toml`、`Cargo.lock`、`clippy.toml`、`deny.toml`、`build.rs`、`scripts/file-size.*`、`scripts/check-file-size.sh`、历史 `migrations/*.sql`；`terminal` 对 `git push`/`gh` 命令 `always_confirm`。（终端命令仍可能改文件，GitHub 权限是最终兜底。）
- **受保护路径全量清单**（Gemini B-2 补全版，与 Zed 权限一致）：`.github/`、`.cargo/`、`AGENTS.md`、`CURRENT.md`（任务内容部分）、根 `Cargo.toml`、`Cargo.lock`、`clippy.toml`、`deny.toml`、`build.rs`、`scripts/file-size.policy`、`scripts/file-size.allowlist`、`scripts/check-file-size.sh`、历史 `migrations/*.sql`。
- **日常 3 步验收**：`git diff --stat` 盯受保护路径 → 跑唯一验收命令（fmt/clippy/测试/deny）→ 契约/表结构/依赖变更时才把对应 diff 发给网页 AI。

---

## 8. CF 冲突清单的最终建议（12-28 收敛，未拍板项已在 78 登记）

| 编号 | 冲突 | 最终建议（12-28） | 仓库现状 |
| :-- | :-- | :-- | :-- |
| CF-1 | 单 crate / 多 crate | **保持单 crate，按功能分文件夹** | 与 D-01 一致 ✅ |
| CF-2 | 是否写通用 trait | 不新增；已有的不为此重构 | 与现有代码相容 ✅ |
| CF-3 | 错误体格式 | 尚未有第三方客户端则一次改为 **RFC 9457** | ✅ **2026-12-29 已拍板**（`55` D-41） |
| CF-4 | OpenAPI / Zod | 两者互补；开放 API 时再生成 openapi.json | 与 46 蓝图一致 ✅ |
| CF-5 | 分页 | 保持 `since_version`，不加 page/page_size | 与 D-11 一致 ✅ |
| CF-6 | xtask | **不新建**，用现有脚本和 CI | 仓库从未建 ✅ |
| CF-7 | 根 AGENTS.md | **加** | 本次已补 ✅ |
| CF-8 | SQLite | 服务端只支持 PG；SQLite 只在客户端 | 与 D-03 一致 ✅ |
| CF-9 | Axum 0.7 → 0.8 | 单独开一个小任务升级（0.8 用 `{id}` 语法，0.7 用 `:id`） | ✅ **2026-12-29 已拍板**（`55` D-42） |
| CF-10 | 先试用现成软件 | 先试用 Readest 等两周，再决定自研多少 | ✅ **2026-12-29 已拍板：Flutter + pdfrx 自研**（`55` D-43；试用现成软件仅作可选参考） |

---

## 9. 追加对话的有效增量（12-28 后半段）

- **基座四样**（公共代码 / 样板功能 / 门禁 / 两页纸）与 `CURRENT.md` 模板（含"以后再说"段落）——已并入第 6 节。
- **改动超限只提醒不拦截**：`scripts/size-warning.sh`（>10 文件或 >400 行或新增依赖 → warning）。实测：小改动不提醒、13 文件 601 行提醒、只加依赖提醒、只锁版本不提醒。
- **AI 输出审查纪律**：`AGENTS.md` 增加两条——"需求不合理或有更简单的做法时，先说，再动手"；"`CURRENT.md` 里只能改『当前状态』和『以后再说』，任务内容只有开发者能改"。
- **免费 AI 配合**：ChatGPT Free Projects 单 Project 5 个文件上限 → 合并成 3 个包（AGENTS+STATUS / openapi+migrations / adr 汇总）；粘贴前脱敏域名/IP/邮箱/密钥。

---

## 10. AI补充2（12-23）：日志与 6 个落地决策点

### 10.1 app_core 是否放日志 —— 结论：放基础设施，不放业务日志

- **放**：request_id 生成/提取约定、统一字段命名、`init_telemetry(&config)` 初始化（`server` 启动调一次）、带 request_id 的 request span 薄辅助。落位 `crates/app_core/src/telemetry.rs`（现行单 crate 为 `src/base/log.rs`）。
- **不放**：业务模块具体日志内容、复杂日志路由/多目的地/告警/采样、依赖 DB/S3 的日志代码、`println!`/调试宏。
- **红线**：`app_core` 整体保持极薄，日志只做基础设施。

### 10.2 落地前 6 个决策点（默认值及其后续演变）

| # | 决策点 | 当时建议默认值 | 后续演变（截至 12-29） |
| :-- | :-- | :-- | :-- |
| 1 | 数据库选型 | 第一版只支持 PostgreSQL | ✅ 与 D-02/D-03 一致 |
| 2 | ID 类型 | 统一 `uuid::Uuid`（对外序列化字符串） | 仓库现行仍以 `i64` chunk_id 为主（`71` R1），UUID 只作参考，不强制 |
| 3 | 分页方式 | `page` + `page_size` | ❌ 被 CF-5 否决：保持 `since_version`（D-11）与搜索 `offset/limit`（`71` S-D） |
| 4 | 上传方式 | 第一切片先做后端中转 | ❌ 被 S3 v5 取代：预签名 PUT + `inbox/` 先行 + 服务端 CopyObject 校验（`55` D-38） |
| 5 | documents 模块位置 | 先放 `server` 子模块 | ✅ 单 crate 下即 `src/features/` 按功能分文件夹 |
| 6 | app_core 日志 | 只放初始化 + request_id 约定 | ✅ 采用 |

---

## 11. 12-26 仓库对齐版：A/B/C 分界要点（执行分层总表）

> 完整版见讨论原文；此处只保留每类强制项的落点清单（与现行仓库对照）。

### A. 开发/编译期强制（机器阻断，0 Token，不进生产）

- 单文件行数双阈值（`build.rs` + `scripts/file-size.policy` + allowlist + CI 快检）——✅ 仓库已有。
- 禁 `unwrap`/`expect`/`dbg!`/`print_stdout`（workspace lints `deny`，勿用 `forbid` 卡死 tokio 宏）——✅ 已有 + CI 二遍 `--force-warn`（待补）。
- `cargo fmt --check` + `clippy -D warnings`（CI 须补 `--all-targets`）。
- `clippy.toml` 函数阈值：**仅设阈值不生效，必须打开对应 lint**（12-28 实测结论）。
- 禁业务代码私读环境变量（`disallowed-methods`）；禁 `panic = "abort"`；`deny.toml` 供应链拦截（须接入 CI）；重型库 `default-features = false`；防偷加 `#[allow(`；历史迁移只增不改；前端 `tsc --noEmit` + ESLint（`no-restricted-imports` 防 feature 互直引）。
- 契约一致性：启用 `utoipa` 后 CI 比对 `openapi.json`（CF-4 互补口径）。

### B. 生产期基座强制（极薄运行基座）

- Config 唯一入口 + Fail-Fast + 硬预算（上传 50 MiB / 搜索包 64 MiB / 解析并发 1 / bcrypt 10 / PG 池 5）。
- AppError 唯一出口 + 5xx 脱敏（格式已拍板 RFC 9457，D-41）。
- telemetry + request_id；统一原语（`TIMESTAMPTZ`、NFC 禁 NFKC、`since_version`、`clamp_page`）。
- `CurrentUser` 身份上下文；仓储签名强制带 `user_id`；他人资源 404；响应 DTO 禁泄露 `file_path`。
- DB/S3 解耦 + 文件表最小状态机（`pending → ready → deleting`）+ `Idempotency-Key`。
- 纯 SQL 迁移（禁黑盒 ORM）；`/healthz`/`/readyz`（含 DB 可达）；畸形文件 `catch_unwind`；前端 Zod 校验；扩展模块 `Option<...>` 挂载、故障降级不拖累核心。
- **基座准入铁律**：任何类型如果不是"所有已实现模块都必须共用"，一律不进基座。

### C. 文档/人工治理（机器判不了）

- 受保护路径清单（`AGENTS.md`）；任务范围与授权；过度设计判断（网页 AI 审查 + 无第二实现不写通用 trait）；依赖审批；API breaking change（审 openapi diff）；失败一致性取舍（ADR）；C-3 分级送审预算；Small CL + 连错 2 轮回滚；BLOCKER/UNCERTAIN/PASS；规则变更顺序（先 `55` → 再 `scripts/file-size.policy`）。

---

## 12. 总体架构 0.3 版技术选型（12-28 讨论稿，与现行决议的关系）

> 状态：讨论稿，非执行版；与现行 `55`/`71`/D-43 冲突处以现行决议为准。

| 领域 | 0.3 版选型 | 现行决议（12-29） |
| :-- | :-- | :-- |
| 五端 UI | Flutter（基准） | ✅ Windows 已拍板 Flutter + pdfrx（D-43）；其余平台后推 |
| Web | 独立 TypeScript 前端（非 Flutter Web 发布） | ✅ 与仓库 Web MVP 一致 |
| 五端 PDF | pdfrx + PDFium（六平台同一引擎） | ✅ 首选候选，Windows 探针验证中 |
| Web PDF | PDF.js | ✅ 一致（1 MB Range 块参数见存档 E） |
| Flutter-Rust 通信 | flutter_rust_bridge | 候选，客户端开发时再定 |
| 本地 DB | SQLite（+ FTS5） | ✅ Phase 2（`71` S-B） |
| 云中文搜索 | PGroonga | ✅ 用户自装可选（D-32） |
| CJK 分词 | Lindera 候选；Unicode 用 ICU4X 研究 | 待 PoC；现有 nfc-v1 不重写（D-37） |
| Rust 搜索对照 | Tantivy | ✅ 推迟（external） |
| API 契约 | OpenAPI + JSON Schema + utoipa/schemars | ✅ 与 `46` 一致（CF-4） |
| 文档包 | JSONL + Manifest（`cloudge-index-v1`） | ✅ 已收敛为 `72` 内容包契约 |
| 任务调度 | PostgreSQL Outbox + Task API | ✅ 与 D-33 outbox 方向一致 |
| 消息队列 | NATS / RabbitMQ 暂缓 | ✅ 一致 |
| AI Provider | 可插拔 Adapter、可关、不依赖 | 暂不实现 |
| WASM/动态库插件 | 暂缓 | ✅ 一致（永久否决清单） |
| 参考客户端 | Compose Multiplatform 备选 / Tauri 2 备选 / GPUI 研究 | 不采纳为路线 |

### 12.1 三级抽象原则（多平台架构原则，保留为通用原则）

优先级：**平台专项实现 > 次级抽象 > 核心抽象**；不要求每个模块建三级结构。

- 平台专项：输入方式、文件系统、窗口、性能优化，允许平台独立实现；
- 次级抽象：重复且接口稳定的能力（PDF 阅读接口、本地存储、搜索、同步）适度抽象，同一接口允许多平台实现；
- 核心抽象：用户权限、文档身份/版本、书签/高亮/批注数据模型、批注定位协议、阅读进度、同步协议——不依赖 OS/UI/PDF 引擎；保持精简，不提前设计。

### 12.2 PDF 阅读候选与备选（原讨论）

- **主候选**：pdfrx + PDFium（同一引擎六平台构建产物；组件划分：pdfrx_engine 底层 / pdfrx Flutter UI / PDFium 引擎）。
- **备选**：flutter_pdfview/Hayro（多平台各自原生引擎，批注定位一致性风险）、Syncfusion PDF Viewer（商业备选）、pdfx（轻量备选）、Hayro（Rust 长期观察）。
- **批注数据模型建议字段**：`document_id / page / normalized_page_coordinates / selected_text / context_anchor / text_snapshot / annotation_type / content / created_at / updated_at`（与春节计划的最小定位字段一致，实测后细化）。
- **职责边界**：PDF 阅读器负责显示与坐标转换；云阁核心负责批注数据、定位规则和同步；不以 PDF 内部注释为唯一批注存储。

### 12.3 批注系统参考项目（后续开发时先读）

| 参考 | 优先级 | 借鉴 | 禁抄 |
| :-- | :-- | :-- | :-- |
| Zotero Reader + SDT | 第一 | 批注对象/颜色/文本范围；批注独立存库不改原 PDF；批注转笔记；结构化文档树/页面映射/来源锚点 | 不照搬其数据库与整体架构 |
| KOReader | 第二 | 触摸选词、高亮管理、内部高亮与嵌入 PDF 批注的区分 | — |
| PDF.js Annotation Editor | Web | 浏览器端坐标与批注渲染 | 不用其内部数据结构当云阁统一模型 |
| Xournal++ | 手写 | Stroke/压力/轨迹、图形批注、`.xopp` 分离存储思路 | 不照搬 `.xopp` 格式与外部 PDF 路径依赖 |

- **批注类型候选清单**：Highlight / Underline / Strikeout / Note / Bookmark / Ink / Rectangle-Area / TextBox / Image。文本批注靠文本锚点，手写批注靠页面几何坐标和笔迹。**云阁自己的批注数据为权威，PDF 标准批注只作导入/导出/兼容层。**

---

## 13. Gemini 评审补充（12-28，U-1～U-5）

- **U-1**：机器账号方案隐含公开仓库假设（classic token `public_repo` 只对公开仓库生效）；且 token 权限防不住 AI 在 `src/`/`tests/` 内删越权过滤或改弱断言——盯 diff 永远省不掉。
- **U-2**：512 MB 拓扑必须写明 PG 与后端是否同机——已定：**PG 在独立 VPS**（`55` §0.2/D-23），本项已闭环。
- **U-3**："锁版本不追新"与推荐 Axum 0.8/sqlx 0.9/PG 19 存在张力；拍板升级前先核实仓库实际版本；已定：Axum 0.8 单独任务（D-42），其余不追新。
- **U-4**：运维三个洞：① DB+S3 状态机缺孤儿清理口径（最小：一个月一次的排查 SQL/CLI 子命令，不造定时任务框架）；② 无状态 JWT 登出后 24h 内仍有效，单人自用明确接受"登出只清前端"，不建黑名单表/Redis；③ 补最小导出与恢复验证标准（PG 逻辑备份 + 对象校验和 + 批注导出 JSON/Markdown 约定）。
- **U-5**：免费网页端审查退路未闭合——GitHub 插件可用性 UNCERTAIN 时，保留 C-3 分级送审预算（≤400 行 ≤10 文件、只审契约 diff）。
- **B-4 追加执行**：历史存档只增不改导致互相矛盾的口径并存，因此本文档集采用"整理版归档 + 唯一现行口径（`78`/`55` §1A）"两层结构，旧讨论原文不再逐字搬入，防止上下文污染。
