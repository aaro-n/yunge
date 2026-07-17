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

> 预计 `0.1.0` 在以下功能完成后发布：文件上传、EPUB/PDF 解析、OPDS Feed。

## 发布流程

```
1. 所有测试通过 (cargo test && cd web && npx tsc --noEmit && npx eslint src/)
2. 更新 CHANGELOG.md（把 [Unreleased] 移到新版本）
3. 更新版本号:
   - Cargo.toml: version = "x.y.z"
   - web/package.json: version = "x.y.z"
4. git tag vx.y.z
5. git push --tags
6. GitHub Releases 自动生成
```

## 版本号同步

| 文件 | 字段 |
|------|------|
| `Cargo.toml` | `version` |
| `web/package.json` | `version` |
| `CHANGELOG.md` | 新版本标题 |
| Git tag | `vx.y.z` |

所有版本号必须保持一致。
