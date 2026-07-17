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

## 如何贡献

```bash
# 1. Fork 本仓库
# 2. 创建功能分支
git checkout -b feature/your-feature

# 3. 确保质量检查通过
cargo build
cargo test
cargo clippy
cd web && npx tsc --noEmit && npx eslint src/ && cd ..

# 4. 提交你的改动
git commit -m "feat: your feature description"

# 5. 推送到你的 fork 并提交 Pull Request
```
