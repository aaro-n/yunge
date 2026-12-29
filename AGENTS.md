# 云阁 Yunge — AI 协作硬规则（每轮对话先读本文件）

## 三句话（全项目默认口径）

1. **这是新项目，不要考虑旧数据** —— 不迁移历史数据，按全新基线开发。
2. **不要考虑兼容处理** —— 不写向后兼容分支，不为旧版本保留双路径。
3. **失败了要抛异常而不是兜底** —— 出错显式失败（`Result`/抛错），不吞错误、不做静默降级掩盖问题。

## 开始工作的顺序

1. 先读 `CURRENT.md`，**只做里面写的任务**；读不到就先问，不要猜。
2. 架构冲突时以 `blueprints/10-架构/55-全局架构收敛决议.md` 为准；基座与门禁以 `blueprints/10-架构/79-基座与门禁规范.md` 为准；执行计划以 `blueprints/00-总览/78-2027春节开发计划与现行口径.md` 为准。
3. 蓝图描述的是目标，不代表已实现；实现状态以代码、测试和 `PROGRESS.md` 为准。
4. 找依据：蓝图总索引 `blueprints/README.md`（按主题/编号查）；参考实现先查 `reference/reference-code/README.md`，需要源码再查 `reference/README.md` / `reference/projects/README.md`；基座/调研依据看 `blueprints/95-参考与研究/83`。改功能前先读对应蓝图与参考，不要凭空设计。

## 施工红线

- 严禁直推/强推 `main`；每个任务开新分支、提 PR，全绿后由维护者合并。
- 推送前本地跑通验收命令（fmt / clippy / 测试 / deny）；半成品不要反复推云端试错。
- 写代码前说明打算改哪些文件；**遇到新功能先列 2 个现成开源库或项目说明为什么不用**（先查 `reference/reference-code/README.md` 与 `reference/projects/README.md`，不够再联网）。
- 超过 10 个文件、400 行或需要新增依赖：停下来先问维护者。
- 发现任务之外的问题只报告，不顺手改；不因风格偏好重构；不把可选优化升级为必须修复。
- 需求不合理或有更简单的做法时，先说再动手；拿不准的先问，不要猜。
- 同一错误连修 2 轮仍失败：停下汇报，等待回退重置，任务拆小重开。
- 不写：通用插件系统、动态库、WASM 运行时、事件总线、分布式事务、通用工作流引擎、DI 容器、万能转换口；无第二个真实实现前不写通用 trait。
- 主库只有 PostgreSQL 19（SQL 兼容 PG16+ 通用子集，不写版本分支）；搜索优先用 PG（native 默认、PGroonga 可选），第三方搜索推迟。

## 受保护路径（未经明确允许不得修改）

`.github/`、`.cargo/`、`AGENTS.md`、`CURRENT.md`（任务部分）、根 `Cargo.toml`、`Cargo.lock`、`clippy.toml`、`deny.toml`、`build.rs`、`scripts/file-size.policy`、`scripts/file-size.allowlist`、`scripts/check-file-size.sh`、历史 `migrations/*.sql`

禁止用 `#[allow(...)]`、删测试、删注释、改门禁规则来让检查变绿。禁止提交 `.env`、密钥、数据库、电子书二进制文件。

## 审查与验收

- 审查结论只分 **BLOCKER / UNCERTAIN / PASS**；每个问题必须给出文件名、行号和证据。
- 验收只回答：是否符合已批准的设计契约？功能是否正确？相关测试是否通过？都满足即 PASS。
- 修改后给出维护者能**亲手操作验证**的步骤；真实运行通过才算交付。
- `CURRENT.md` 中只能改「当前状态」和「以后再说」，任务内容只有维护者能改。

详细协作流程见 `blueprints/00-总览/77-AI协作与交付指南.md` 与 `blueprints/00-总览/02-AI编程规范.md`。
