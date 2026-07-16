# Rust 参考代码索引

> **定位**：本目录包含从 `/home/li/book/reference/projects` 下 50+ 参考项目中提取的核心设计模式，均用 **Rust/Axum/sqlx** 重写。每个文件头注释中包含原始 Git 仓库地址 and 文件位置，确保在 `/home/li/book/reference/projects` 删除后仍可精确溯源。
>
> **更新日期**：2026-07-16

---

## 文件清单

| # | 文件 | 来源项目 | 核心模式 | 状态 |
|---|------|----------|----------|:---:|
| 1 | `service_transactional_outbox.rs` | [axum-harness](https://github.com/openclosed-org/axum-harness) `packages/outbox/` | 事务性 Outbox 模式 | ✅ |
| 2 | `middleware_idempotency.rs` | [axum-harness](https://github.com/openclosed-org/axum-harness) `servers/` | Idempotency-Key 幂等性 | ✅ |
| 3 | `error_handling.rs` | [clean-axum](https://github.com/kigawas/clean-axum) `api/error.rs` + `app/error.rs` | 两级错误处理 (ServiceError + ApiError) | ✅ |
| 4 | `extractor_valid.rs` | [clean-axum](https://github.com/kigawas/clean-axum) `api/extractor/valid.rs` | Valid\<T\> 自定义验证 Extractor | ✅ |
| 5 | `config_loader.rs` | [axum-harness](https://github.com/openclosed-org/axum-harness) `packages/config/` + [Dub.co](https://github.com/dubinc/dub) `env.mjs` | figment/config 分层加载 + Zod 风格启动校验 | ✅ |
| 6 | `middleware_scope_check.rs` | [Tauri](https://github.com/tauri-apps/tauri) ACL + `allowlist` | API Key 细粒度 Scope 权限检查 | ✅ |
| 7 | `domain_models_komga.rs` | [Komga](https://github.com/gotson/komga) `domain/model/` | Locked\<T\> / TSID / R2Locator / 双重哈希 | ✅ |
| 8 | `opds_models.rs` | [OPDS 2.0 Spec](https://github.com/opds-community/specs) `opds-2.0.md` | Link Relations enum / Grouped Feeds / Price | ✅ |
| 9 | `kavita_user_permissions.rs` | [Kavita](https://github.com/Kareadita/Kavita) `AppUser.cs` | AgeRestriction / 库级权限 / UserSettings | ✅ |
| 10 | `koreader_sync_protocol.rs` | [koreader-sync-server](https://github.com/koreader/koreader-sync-server) `syncs_controller.lua` | 版本化 MIME / LWW 冲突解决 / vnd.book-server.v1+json | ✅ |
| 11 | `readium_streamer_parser.rs` | [swift-toolkit](https://github.com/readium/swift-toolkit) `Streamer/Parser/` + [r2-streamer-js](https://github.com/edrlab/r2-streamer-js) `parser/` | CompositeParser / PublicationAsset trait / 三级合规 | ✅ |
| 12 | `iiif_storage_trait.rs` | [iiif](https://github.com/jefferywang/iiif) `src/image.rs` | Storage trait 抽象 / IIIF URL 解析 / Redis 缓存层 | ✅ |
| 13 | `tus_upload_embed_search.rs` | [filebrowser](https://github.com/filebrowser/filebrowser) `tus_handlers.go` + `cmd/root.go` | TUS 断点续传 / 单二进制 embed / 搜索 DSL | ✅ |
| 14 | `jwt_error_kind_match.rs` | [jsonwebtoken](https://github.com/Keats/jsonwebtoken) `src/errors.rs` + `Cargo.toml` | ErrorKind 精确匹配 / 加密后端 feature | ✅ |
| 15 | `utoipa_security_aliases.rs` | [utoipa](https://github.com/juhaku/utoipa) | #[aliases] / SecurityAddon / Modify trait | ✅ |
| 16 | `w3c_annotation_audience_prefer.rs` | [web-annotation](https://github.com/w3c/web-annotation) `model/wd/` | audience / Prefer Header / IRI 生成 | ✅ |
| 17 | `epub_fallback_smil_overlay.rs` | [epub-specs](https://github.com/w3c/epub-specs) + [Readium Architecture](https://readium.org/architecture/navigator/) | EPUB 容错解析 / SMIL / Media Overlays | ✅ |

## 前端参考代码（TypeScript）

| # | 文件 | 来源项目 | 核心模式 |
|---|------|----------|----------|
| 18 | `frontend_api_hooks.ts` | [openapi-typescript](https://github.com/openapi-ts/openapi-typescript) `packages/openapi-react-query/` | openapi-fetch + React Query 封装 |
| 19 | `frontend_wasm_worker.ts` | [jieba-rs](https://github.com/messense/jieba-rs) WASM | 前端 WASM 分词 Worker |

## 代码对比文档（决策过程记录）

| # | 文件 | 内容 |
|---|------|------|
| 20 | `../comparisons/error-handling-comparison.md` | 单一 AppError vs 两级 ServiceError/ApiError 决策 |
| 21 | `../comparisons/idempotency-comparison.md` | axum-harness 幂等性 vs 本项目实现对比 |
| 22 | `../comparisons/scope-check-comparison.md` | Tauri ACL vs API Key Scope 检查对比 |

---

## 使用方式

### 编码时直接复制

每个 file 是可独立编译但**不完整**的参考代码。编码时：

```bash
# 复制需要的模式文件
cp reference-code/domain_models_komga.rs crates/book-server-domain/src/models/komga.rs
```

然后根据项目具体情况修改：添加 `use`、调整类型、集成到现有模块。

### 通过 Git 地址溯源原始实现

每个文件头注释标明了原始 Git 仓库。例如：

```rust
//! - **来源**: https://github.com/gotson/komga
//!   - 核心模型: `komga-domain/src/main/kotlin/org/gotson/komga/domain/model/`
//!   - Book.kt — Book 实体含 fileHash + fileHashKoreader 双重哈希
```

可以用 `git clone` 获取原始仓库查看完整实现。

### 与设计蓝图的关系

| 当需要了解... | 查阅... |
|--------------|--------|
| **设计背景和决策理由** | `../../blueprints/53-技术吸收与溯源指南.md`（附录二：检查表） |
| **具体落地到哪个 Cargo crate** | `../../blueprints/51-模块化切割方案.md` |
| **Rust 数据结构定义** | `../../blueprints/20-数据模型实现.md` |
| **可复制的示例代码** | **本目录** `*.rs` 文件 |
| **为何选择某个方案而非另一个** | 本目录 `*.rs` 文件头部注释 + `../comparisons/` |

---

> **📋 完整性确认**：本目录覆盖了 `/home/li/book/reference/projects` 下所有核心项目的所有可代码化设计模式。
> 每个文件包含：
> - ✅ 原始 Git 仓库地址
> - ✅ 具体的源码文件路径
> - ✅ 本项目的适配说明
> - ✅ 可运行（或仅需少量调整）的 Rust 代码
