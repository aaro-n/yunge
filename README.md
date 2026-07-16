# 云阁 Yunge

> 📚 个人云端书库服务器 — Rust/Axum + React SPA

---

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

```bash
# 1. 配置（首次）
cp .env.example .env

# 2. 构建前端
cd web && npm install && npm run build && cd ..

# 3. 启动
cargo run

# 浏览器打开 http://localhost:3000
# 默认账号: demo / demo1234
```

## 技术栈

| 层 | 技术 |
|----|------|
| 后端 | Rust 1.80+ / Axum 0.7 / SQLx 0.8 / SQLite |
| 前端 | React 19 / TypeScript 5.7 / Vite 6 / Tailwind CSS 3 |
| 认证 | JWT HS256 + bcrypt cost=12 |
| 质量 | color-eyre / tracing-error / clippy (deny unwrap) |

## 开发

```bash
cargo build          # 编译
cargo test           # 12 个测试
cargo clippy         # 静态检查（0 warning）
cargo run            # 启动服务

# 前端开发（HMR 热更新）
cd web && npm run dev
```

## 项目结构

```
├── src/                # Rust 后端
│   ├── main.rs         # 入口
│   ├── config/         # 配置加载
│   ├── domain/         # 领域实体
│   ├── repository/     # 数据访问 (trait + SQLite)
│   ├── service/        # 业务编排
│   ├── handler/        # HTTP 处理
│   ├── middleware/      # JWT 认证中间件
│   ├── db/migrations/  # SQL 迁移
│   └── util/           # 工具（JWT/错误）
├── web/                # React 前端
├── blueprints/         # 54 份设计蓝图
├── reference/          # 参考代码
├── .cargo/config.toml  # ★ 镜像加速
├── .env.example        # 配置模板
└── Cargo.toml
```

## License

MIT
