# 版本管理

本项目严格遵循 [Semantic Versioning 2.0.0](https://semver.org/lang/zh-CN/)。

## 版本号规则

```
MAJOR.MINOR.PATCH   示例: 1.2.3
  │     │     │
  │     │     └─ PATCH: 向后兼容的 bug 修复
  │     └─────── MINOR: 向后兼容的新功能
  └───────────── MAJOR: 不向后兼容的 API 变更
```

## 当前 0.0.x 阶段（活跃开发）

在 `0.0.x` 阶段，API 尚未稳定，随时可能变更。

| 版本变更 | 含义 | 触发条件 |
|---------|------|---------|
| `0.0.1` → `0.0.2` | PATCH | 小改进 / 修复 |
| `0.0.1` → `0.1.0` | MINOR | **首个功能完整的可用版本**（MVP 里程碑） |

> 当前 `0.1.0` 的候选范围对齐 `blueprints/00-总览/78-2027春节开发计划与现行口径.md` §2 已批准的春节 P0 目标（Windows 基础客户端 + 服务端 API，最低交付 12 项与 10 步 MVP 验收）。服务端 EPUB/PDF 解析、OPDS Feed、内容包/正文搜索等不属于当前 `0.1.0` 门槛（属于后续阶段/P1/P2，见 `78` §2）；旧 MVP 功能清单不再作为发布条件。
>
> 阶段目标不等于发布事实：P0 是否完成以代码、测试、`PROGRESS.md` 和真实运行验收为准，不得把目标功能写成已实现；`0.1.0` 正式发布仍需满足下方「发布流程」中的质量要求，并由维护者确认发布范围。

## 发布流程

```
1. 发布前检查（以当前仓库实际配置为准）：
   - 当前 CI 自动执行（.github/workflows/ci.yml）：bash scripts/check-file-size.sh、cargo fmt --check、cargo build、cargo test、cargo clippy -- -D warnings（backend job）；另有独立 frontend job 运行旧 web/ 的 npm ci、npx tsc --noEmit、npx eslint src/、npx vite build。
     frontend job 失败会使整个 CI 工作流失败，且 main 上的 artifacts job（needs: [backend, frontend]）不会运行；旧 web/ 已按 55 D-54 废弃，不作为当前 0.1.0 的必需发布组件。
     仓库级只读核对（2026-12-30）：main 未配置分支保护、仓库规则集为空（无强制 Required Status Checks）；是否以 CI 结果（含旧 web/ 检查）阻塞合并/发布由维护者确认；仓库外强制策略 UNCERTAIN。
   - 项目门禁要求但 CI 尚未接入：cargo deny check（deny.toml 已存在；79 §2.3 标注 CI 接入为待补项），不得写成已通过或已由 CI 执行。
   - 新基线尚未实现前，不得把目标检查或测试写成已运行、已通过；发布拦截以 CI 实际结果和实际执行的检查为准，并由维护者最终确认发布范围。
2. 更新 CHANGELOG.md（把 [Unreleased] 移到新版本）
3. 更新版本号：
   - Cargo.toml: version = "x.y.z"
   - web/package.json: 仅当发布物仍包含旧 web/ 时同步（当前 Web 可选，不列入 P0 发布门槛）
4. git tag vx.y.z
5. git push --tags
6. 创建 GitHub Releases（发布说明由维护者确认；当前仓库未配置自动生成发布的工作流）
```

## 版本号同步

| 文件 | 字段 | 说明 |
|------|------|------|
| `Cargo.toml` | `version` | 服务端/CLI 主版本 |
| `web/package.json` | `version` | 仅当发布物包含旧 `web/` 时同步；当前 P0 不以旧 `web/` 为发布组件 |
| `CHANGELOG.md` | 新版本标题 | |
| Git tag | `vx.y.z` | |

所有当前发布组件的版本号必须保持一致。
