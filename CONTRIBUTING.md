# 贡献指南

## 许可证

云阁 Yunge 采用 **MIT + Apache-2.0 双协议**。所有贡献者必须签署 [贡献者许可协议 (CLA)](CLA.md)。

## 签署 CLA

首次提交 Pull Request 时，CLA Assistant bot 会自动要求你签署。在 PR 中回复：

```
我已阅读并同意 CLA.md，特此签署贡献者许可协议。
```

即视为签署。**只需签一次**，后续 PR 自动放行。

> [CLA.md](CLA.md) 全文共 8 条，涵盖版权授权、专利授权、重授权权利、不可撤销性。

## 贡献授权声明

**当你向本项目提交 Pull Request 时，即表示你同意：**

1. 你的贡献代码以 MIT + Apache-2.0 双协议授权给本项目，授权范围包括但不限于使用、复制、修改、合并、发布、分发、再许可及销售。

2. 本授权是**永久的、不可撤销的**（perpetual and irrevocable），一旦提交，你在贡献中授予的权利不可收回，防止本项目未来被闭源。

3. 任何 fork 本项目的开发者自动继承上述 MIT + Apache-2.0 双协议授权，无需额外获得你的单独授权。

4. 你保证你贡献的代码是你自己的原创作品，或者你拥有对代码的充分授权以使本授权生效。

5. ★ 项目维护者保留将你的贡献代码以其他许可证（包括商业许可证）另行分发的权利，用于官方闭源增值服务或企业版。**这不会影响任何人的开源使用权**——你的贡献代码仍然以 MIT + Apache-2.0 永远开源，他人仍可 fork、修改、商用。

> 以上声明基于 Apache-2.0 §5「Submission of Contributions」。GitHub Terms of Service §D.6 同样确认：向开源项目提交 Pull Request 即表示同意该项目的许可证条款。

## 开发环境与检查

- 仓库当前处于 Greenfield 重建前准备期（`55` D-54）：旧 `src/`、`web/` 已废弃，新实现按 `blueprints/10-架构/79-基座与门禁规范.md` 从空白重建；旧实现测试结果仅为历史记录，不作为新基线验收依据。
- Rust 工具链：`Cargo.toml` 要求 `rust-version = "1.94"`（SQLx 0.9.0 也要求 Rust 1.94.0）。
- 数据库测试基线：新服务端实现使用 PostgreSQL 19（SQL 兼容 PG16+ 通用子集）；测试连接真实 PostgreSQL，不使用 mock 或 SQLite 冒充（`55` D-03/D-46、`79` §2.3）。数据库连接使用环境变量契约（`DATABASE_URL`，见 `55` D-52）。
- 检查与门禁现状（以当前仓库配置为准）：

  | 类型 | 检查 | 说明 |
  | :-- | :-- | :-- |
  | 当前 CI 自动执行 | `bash scripts/check-file-size.sh`、`cargo fmt --check`、`cargo build`、`cargo test`、`cargo clippy -- -D warnings`（当前工作流仍包含旧 `web/` 的 `npx tsc --noEmit`、`npx eslint src/`、`npx vite build`；旧 `web/` 已废弃，不列入 P0 验收） | 见 `.github/workflows/ci.yml` |
  | 项目门禁要求，CI 尚未接入（本地可选） | `cargo deny check` | 根目录 `deny.toml` 已存在；`79` §2.3 列为门禁并注明 CI 接入为待补项。本地运行需先安装 `cargo-deny`（`cargo install cargo-deny`）；不要求贡献者强制安装 |

- 仅当改动 `web/` 时运行完整前端检查（对应 CI 的 `frontend` job；需先在 `web/` 安装依赖，CI 先执行 `npm ci`；Web 为可选，旧 `web/` 已废弃，不列入 P0 验收）：

  ```bash
  cd web && npx tsc --noEmit && npx eslint src/ && npx vite build
  ```

- 仓库采用 PR 流程：不得直接推送 `main`；新分支提交 PR，检查全绿后由维护者合并。门禁与失败处理见 `blueprints/10-架构/79-基座与门禁规范.md`。

## AI 协作与代码交接

使用 AI 工具参与贡献时，先读根目录 [AGENTS.md](AGENTS.md)（硬规则与文件保护）和 [CURRENT.md](CURRENT.md)（当前任务）；协作流程、任务交接与 Git diff 证据要求见 `blueprints/00-总览/77-AI协作与交付指南.md`。修改受保护文件前必须获得维护者明确授权（保护清单与授权规则以 `blueprints/00-总览/文件保护与修改授权规范.md` 为唯一权威来源；`79` §5 为指向该规范的指针）。

## 如何贡献

```bash
# 1. Fork 本仓库
# 2. 创建功能分支
git checkout -b feature/your-feature

# 3. 确保当前 CI 执行的检查通过（见上节；如改动 web/ 再运行前端检查）
cargo fmt --check
cargo build
cargo test
cargo clippy -- -D warnings
bash scripts/check-file-size.sh

# 若本地已安装 cargo-deny，可额外运行：
# cargo deny check

# 4. 提交你的改动（祈使语气、首字母大写、主题 ≤50 字符、结尾不加标点；不使用项目未决定的 Conventional Commits 前缀）
git commit -m "Add document upload validation"

# 5. 推送到你的 fork 并提交 Pull Request
```
