# 云阁 Yunge

> 📚 个人云端书库 — Rust/Axum 服务端 + Flutter 客户端（Windows P0；Web 可选）
>
> 希望让阅读中的重点、疑问和感悟能够留下来、同步起来，并在需要时重新找回。

---

## 🤖 AI 协作入口（先读这里）

> ⚠️ **Greenfield 声明（`55` D-54）**：仓库当前 `src/` 与 `web/` 为旧实现，已决定全部废弃，**不构成新架构基线**；新实现按 `blueprints/10-架构/79-基座与门禁规范.md` 从空白重建。下文“快速开始 / 项目结构”仅描述旧代码现状，AI 不得基于旧代码继续扩展或兼容。当前处于重建前准备期（新 `src/base/` + `src/api/` + `src/features/` 尚未实现，PG baseline 未建立）；实际可用的构建、测试和启动命令以现行实现为准；尚未实现的目标不得写成已交付能力；当前阶段与计划见 `78` 与 `CURRENT.md`。

| 文件 | 作用 |
| :-- | :-- |
| [`AGENTS.md`](AGENTS.md) | AI 硬红线（三句话、受保护路径、审查规则）；项目规则入口 |
| [`blueprints/00-总览/文件保护与修改授权规范.md`](blueprints/00-总览/文件保护与修改授权规范.md) | 文件保护等级、完整保护清单、修改授权、重要决策审批与 AI 任务启动确认的唯一权威来源（P0；`55` D-67）；每轮新对话必读 |
| [`CURRENT.md`](CURRENT.md) | 当前任务单，只做里面写的任务 |
| [`blueprints/00-总览/78-2027春节开发计划与现行口径.md`](blueprints/00-总览/78-2027春节开发计划与现行口径.md) | 当前执行权威：春节 **Windows 基础客户端 + 服务端 API P0**（服务端不要求网页）；Web 网页可选（最好有，不进 P0 验收） |
| [`blueprints/10-架构/55-全局架构收敛决议.md`](blueprints/10-架构/55-全局架构收敛决议.md) | 架构唯一事实源（SSOT） |

> **规则加载说明**：`AGENTS.md` 是云阁项目规则入口，不是所有 AI 工具自动遵守规则的技术保证。支持项目指令文件的客户端可以自动加载；不确定客户端是否支持或无法确认是否加载时，执行前必须显式读取；即使已读取也不能保证模型一定遵守。重要约束应尽可能通过 CI、脚本、权限等可验证机制落实。（Zed 全局规则是跨项目通用规则，项目 `AGENTS.md` 是云阁项目特定规则。）

**全项目默认三句话**：这是新项目，不要考虑旧数据；不要考虑兼容处理；失败了要抛异常而不是兜底。

---

## 项目初心

云阁源于一个朴素的愿望：重新拾起小时候学过、却难以长期坚持的阅读笔记习惯。希望书和笔记能轻便地跟随读者，在不同设备间延续，并能整理、导出和打印。现阶段项目从书库服务和软件阅读体验起步；一台可随身携带、能用笔书写的电子纸书是长期愿景，不是当前已交付的功能。完整的项目故事与愿景见[项目概述](blueprints/00-总览/01-项目概述.md#项目初心与产品愿景)。

## ⚠️ 国内用户：首次构建前必读

**crust.io 官方源在国内极慢或被墙。**

此项目自带 `.cargo/config.toml`，已配置**中科大（USTC）稀疏索引**，自动生效：

```toml
# .cargo/config.toml（项目级，cargo 自动读取，无需额外配置）
[source.crates-io]
replace-with = 'ustc'

[source.ustc]
registry = "sparse+https://mirrors.ustc.edu.cn/crates.io-index/"
```

| 场景 | 操作 |
|------|------|
| 国内开发 | **无需任何操作**，项目 `.cargo/config.toml` 自动生效 |
| 海外开发 | 删除或注释 `.cargo/config.toml` 中的 `[source]` 段 |
| 想换其他镜像 | 编辑 `.cargo/config.toml`，已内置 4 家镜像备选 |

> 详情见 `.cargo/config.toml` 文件头部注释。

---

## 快速开始

> ⚠️ 以下命令对应**已废弃的旧实现**（`55` D-54），仅保留作历史记录；重建完成后按 `CURRENT.md` 新任务更新，当前不要据此验证新功能。

```bash
# 1. 配置（首次）
cp .env.example .env

# 2. 构建前端
cd web && npm install && npm run build && cd ..

# 3. 启动
cargo run

# 浏览器打开 http://localhost:3000
# 旧实现说明：密码哈希已切 Argon2id；旧 SQLite 种子 demo/demo1234（bcrypt）不再适用；新基线不创建种子用户（55 D-48）
# 生产/目标配置：PG19 baseline 不创建任何演示用户
```

> 以上为**本地开发**流程。生产节点（1 vCPU / 512 MB）**不得编译**，见下方「生产部署约束」。

## ⚠️ 生产部署约束（1 vCPU / 512 MB 独占）

应用节点资源受限且独占；主库在**独立 VPS** 上。权威定义见 [55-ADR §0.2 / D-23 / §9](blueprints/10-架构/55-全局架构收敛决议.md)。

| 约束 | 说明 |
|------|------|
| **禁止在节点上编译** | `cargo build --release` 峰值 3–4 GB、`npm run build` 需 0.5–1 GB，必 OOM；二进制与 `web/dist` 由 CI 产出 |
| **不用 Docker** | daemon 常驻 ~100 MB；用 systemd 直接运行二进制 |
| **主库不在本机** | PostgreSQL 19 在独立 VPS（SQL 兼容 PG16+ 子集）；应用节点不跑 PG / Redis / 搜索引擎 |
| **内存护栏** | `MemoryHigh=320M` / `MemoryMax=400M` + 1 GB swap（`vm.swappiness=10`） |
| **上传与解析** | 应用节点处理上限 50 MiB；P1 内容包上限 64 MiB；P0 只上传原始 PDF（不解析）；密码哈希 Argon2id（`55` D-51） |

部署单元与发布流程见 [08-部署和配置](blueprints/90-测试与运维/08-部署和配置.md) §生产运行环境。

## 技术栈

| 层 | 技术 |
|----|------|
| 后端 | Rust 1.94+（最低版本；`Cargo.toml` `rust-version = "1.94"`；SQLx 0.9.0 要求 `rust-version = 1.94.0`；不等同于 PostgreSQL 19 兼容性已完成探针验证）/ SQLx 0.9 / PostgreSQL 19（主库；SQL 兼容 PG16+ 子集，见 `blueprints/10-架构/55-全局架构收敛决议.md`） |
| Axum（目标基线） | 已批准目标：重建后的新代码直接使用 Axum 0.8（路由语法示例 `/{id}` / `/{*rest}`；`55` D-42/D-65 拍板）。该目标尚未落地：0.8 路由语法尚未在当前代码中实现或验证 |
| Axum（当前实际依赖） | 当前 `Cargo.toml` 仍为 `axum = "0.7"`（已废弃旧代码的历史过渡依赖；不对旧代码做 0.7→0.8 升级）；新基线尚未实现 |
| 当前实现状态 | 旧 `src/`、`web/` 已按 `55` D-54 废弃，仍为 SQLite + Axum 0.7 过渡态；新基线（`79` 单 crate 目录、Axum 0.8、PG19 baseline）尚未实现 |
| 客户端 | Windows P0：Flutter + pdfrx + PDFium（`55` D-43；尚未实现）；Web 可选/最好有：React 19 / TypeScript 5.7 / Vite 8 / Tailwind CSS 4（旧 `web/` 已废弃，不列入 P0 验收） |
| 认证 | JWT HS256（claims `uid`/`sub`/`tv`，`55` D-57）+ Argon2id（`55` D-51；默认 `m=19456 KiB, t=2, p=1`） |
| 质量 | color-eyre / tracing-error / clippy (deny unwrap) |
| 版本 | [SemVer 2.0](https://semver.org/lang/zh-CN/) (当前 [0.0.1](CHANGELOG.md) 活跃开发) |

## 版本管理

本项目严格遵循 [语义化版本 2.0.0](https://semver.org/lang/zh-CN/) 和 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。变更记录见 [CHANGELOG.md](CHANGELOG.md)，版本规范见 [VERSIONING.md](VERSIONING.md)。

## Rust 环境说明

本机采用 **rustup proxy** 机制管理 Rust 工具链，这是社区 99% 开发者的标准方式：

```
你敲 cargo build
    ↓
/usr/bin/cargo (6 字节软链) → /usr/bin/rustup (proxy)
    ↓                              ↓
   判断当前激活工具链: stable-x86_64-unknown-linux-gnu
    ↓
转发到 ~/.rustup/toolchains/stable-.../bin/cargo (42MB 真身)
```

| 组件 | 来源 | 位置 |
|------|------|------|
| **rustup** | Debian `apt` 仓库 | `/usr/bin/rustup` |
| **rustc** | Rust 官方 (rustup 下载) | `~/.rustup/toolchains/stable-.../bin/rustc` |
| **cargo** | Rust 官方 (rustup 下载) | `~/.rustup/toolchains/stable-.../bin/cargo` |
| **clippy** | Rust 官方 (rustup 下载) | `~/.rustup/toolchains/stable-.../bin/clippy-driver` |
| **rustfmt** | Rust 官方 (rustup 下载) | `~/.rustup/toolchains/stable-.../bin/rustfmt` |

**为什么用这种两层结构？**

- **多版本切换**：`rustup default nightly` 一秒切，`rustup default 1.80` 复现老版本 bug
- **交叉编译**：`rustup target add aarch64-unknown-linux-gnu` 一条命令加 ARM 目标
- **组件管理**：`rustup component add clippy` 自动匹配工具链版本，不会版本错配
- **升级简便**：`rustup update` 全部更新，不依赖发行版包管理器的更新节奏

```bash
rustup update              # 升级到最新 stable
rustup toolchain list      # 查看已装工具链
rustup component list      # 查看已装组件
rustup show                # 当前激活状态
```

## 开发

> 以下为仓库当前（旧实现）可执行命令；新基线重建后按 `CURRENT.md` / `79` 更新。旧实现测试数量记录已过期且彼此不一致（README 27 / PROGRESS 43 / CURRENT 57，均为旧结果），以实际命令输出为准，不代表新基线已验证。

```bash
cargo build          # 编译（build.rs 检查单文件行数：超 400 告警、超 800 失败，D-24）
cargo test           # 旧实现测试；重建后以实际输出为准
cargo clippy         # 静态检查（0 warning）
bash scripts/check-file-size.sh  # 免编译快检（与 build.rs 共用同一份阈值）
cargo run            # 启动服务

# 旧前端开发（HMR 热更新；Web 可选，不列入 P0 验收）
cd web && npm run dev
```

## 项目结构

> **目标目录（`55` D-45/D-53 / `79` §4）**：单 crate + `src/base/` + `src/api/` + `src/features/`；服务端二进制 `yunge-server`，CLI 为 `src/bin/yunge.rs`（`yunge`，短别名 `yg`）；不引入 Workspace、事件总线。下列为**当前代码过渡态结构**，迁移时按 `79` 收敛。

```
├── src/                # Rust 后端（当前过渡态；目标见 79 §4）
│   ├── main.rs         # 入口
│   ├── config/         # 配置加载
│   ├── domain/         # 领域实体
│   ├── repository/     # 数据访问（旧 SQLite 过渡态；目标 Pg*Repo，不建通用 trait）
│   ├── service/        # 业务编排
│   ├── handler/        # HTTP 处理
│   ├── middleware/      # JWT 认证中间件
│   ├── db/migrations/  # 旧 SQLite 迁移（目标为根 migrations/）
│   └── util/           # 工具（JWT/错误）
├── web/                # React 前端
├── blueprints/         # 设计蓝图；架构决议以 55-全局架构收敛决议.md 为准
├── reference/          # 参考代码
├── AGENTS.md           # ★ AI 硬规则（项目规则入口；必读）
├── CURRENT.md          # ★ 当前任务单
├── .cargo/config.toml  # ★ 镜像加速
├── .env.example        # 配置模板
└── Cargo.toml
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

### 贡献授权

提交 Pull Request 即表示你同意将你的贡献以 MIT + Apache-2.0 双协议授权给本项目。该授权是**永久的、不可撤销的**。

项目维护者保留将贡献代码以其他许可证（包括商业许可证）另行分发的权利，用于官方闭源增值服务。这不会影响开源版本——社区版永远以 MIT + Apache-2.0 开源。详见 [CONTRIBUTING.md](CONTRIBUTING.md)。

### 商业化

本项目协议支持多种商业模式：打包发售、上架应用商店（App Store / Google Play）、官方闭源企业版、第三方闭源客户端（无需授权）、第三方 SaaS 等。详见 [COMMERCIAL.md](COMMERCIAL.md)。

> ⚠️ **商标声明**：代码可以自由使用，但 "云阁 Yunge" 名称和 logo 受商标保护。第三方上架应用商店**必须改名**，不能冒用官方名称。详见 [TRADEMARK.md](TRADEMARK.md)。

## 安全

发现安全漏洞请**不要公开报告**——提交 [私密安全通告](https://github.com/aaro-n/yunge/security/advisories/new)。详见 [SECURITY.md](SECURITY.md)。
