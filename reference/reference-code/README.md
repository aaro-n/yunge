# Rust 参考代码索引

> **定位**：本目录包含从 `reference/projects/` 下参考项目中提取的核心设计模式，用 **Rust/Axum/SQLx** 重写（前端/规范类为 TypeScript/文档）。每个文件头注释中包含原始 Git 仓库地址和源码位置，便于在本地参考项目删除后仍可精确溯源。路径均以仓库根目录为准。
> **基座调研**：[`83-基座参考项目复核与调整建议.md`](../../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md)；早期溯源见 [`53-技术吸收与溯源指南.md`](../../blueprints/95-参考与研究/53-技术吸收与溯源指南.md)。
>
> **更新日期**：2026-12-30（新增 13 个基座模式文件：来自 `realworld-axum-sqlx` / `clean-axum` / `task-list.rs` / `stump` 的 8 个 + `realworld-go` / `modular-monolith-reference` / `kasbuunk-monolith` / `zino` 的 4 个 + 基座启动骨架整合 1 个；2026-12-29 评审回应新增 PDF 高亮多矩形坐标契约、JWT 撤销/Argon2 并发闸门 #36-37，见 `blueprints/95-参考与研究/84-2026-12-29-评审回应-上游处理方式调研与参考同步.md`；2026-12-30 缓存研究新增 3 个最小参考模式 #38-40（Moka `get_with`/Singleflight、PG LISTEN/NOTIFY 状态机、Redis tracking 边界）；同日扩展数据复用研究新增 #41-42（HTTP 条件请求/缓存策略边界、服务端响应缓存命中流程）；均 REFERENCE_ONLY、未编译、未接入、不引入依赖；机制与证据见 `blueprints/95-参考与研究/86` 与 `blueprints/10-架构/87` §19）
>
> **AI 查法**：先看下方「按任务选文件」→ 只打开需要的 1-2 个文件并读头部来源注释 → 需要完整源码去 `../projects/README.md` 定位。带 🗄️/⚠️ 的文件（见「已知问题」）不得照抄。
> **使用前必读**：参考代码是研究材料，不是云阁的正式实现；可能未编译、与当前 Axum/Rust/SQLx 版本或 `55`/`79` 契约不完全一致。使用前检查：原始来源、版本、许可证、当前版本兼容性、与 `55`/`79` 契约一致性、已知问题。REFERENCE_ONLY/历史文件不得当作已采用方案，也不得自动升级为 ADOPTED；采用状态口径见 `../projects/README.md` §项目状态与选型记录（**ADOPTED 决策不等于参考代码已接入**）。

## 按任务选文件（AI 先看这里）

| 我要写什么 | 先打开 |
| :-- | :-- |
| 基座整体怎么拼起来 | `base_skeleton.rs`（#35）+ `thin_app_state_bootstrap.rs`（#23） |
| 配置加载/生产密钥校验 | `env_config_failfast.rs`（#24） |
| AppState / PgPool / 启动迁移 | `thin_app_state_bootstrap.rs`（#23）、`single_repo_struct.rs`（#33） |
| 错误处理（RFC 9457 / 5xx 脱敏 / DB 约束） | `rfc7807_error_mapping.rs`（#26）、`db_constraint_error_mapping.rs`（#25） |
| 路由组合 / 请求中间件 / JWT 提取 | `router_composition_root.rs`（#27）、`request_id_middleware.rs`（#31）、`jwt_auth_extractor.rs`（#28） |
| S3 存储边界 | `storage_accessor_boundary.rs`（#34） |
| 启动关闭 / 压缩白名单 | `graceful_shutdown_cleanup.rs`（#29）、`compression_predicate.rs`（#30） |
| feature 间边界（只走 contracts） | `module_contracts_boundary.rs`（#32） |
| PDF 高亮多矩形/跨引擎坐标 | `pdf_highlight_rects_model.rs`（#36）+ `projects/pdfrx` / `zotero-reader` / `pdfjs` |
| JWT 撤销 / 禁用账号 / Argon2 并发限制 | `jwt_security_stamp_check.rs`（#37）+ `projects/kavita-upstream` |
| 缓存未命中合并 / PG 变更通知 / Redis tracking 边界（仅研究参考） | `cache_moka_get_with_singleflight.rs`（#38）、`cache_pg_notify_state_machine.rs`（#39）、`cache_redis_tracking_boundary.rs`（#40）；见 `blueprints/95-参考与研究/86` |
| 数据复用/HTTP 条件请求/响应缓存命中流程（仅研究参考） | `http_cache_conditional_policy.rs`（#41）、`data_reuse_response_cache_flow.rs`（#42）；见 `blueprints/10-架构/87` §19 与 `88` §9 |
| 旧方案（已取代/不完整） | 先看本文「已知问题 / 未完整提取清单」，不要直接照抄 |

---

## 文件清单

| # | 文件 | 对应蓝图 | 来源项目 | 核心模式 | 状态 |
|---|------|---------|----------|----------|:---:|
| 1 | `service_transactional_outbox.rs` | `37-事件总线与副作用.md` | [axum-harness](https://github.com/openclosed-org/axum-harness) `packages/outbox/` | 事务性 Outbox 模式 | 🔲 |
| 2 | `middleware_idempotency.rs` | `17-缓存与安全策略.md` | [axum-harness](https://github.com/openclosed-org/axum-harness) `servers/` | Idempotency-Key 幂等性 | 🔲 |
| 3 | `error_handling.rs` | `43-错误处理策略.md` | [clean-axum](https://github.com/kigawas/clean-axum) `api/error.rs` + `app/error.rs` | 两级错误处理 (ServiceError + ApiError) — **历史方案，已被 `rfc7807_error_mapping.rs` 取代**（`55` D-41 / `79` 单一 `AppError`） | 🗄️ |
| 4 | `extractor_valid.rs` | `43-错误处理策略.md` | [clean-axum](https://github.com/kigawas/clean-axum) `api/extractor/valid.rs` | Valid\<T\> 自定义验证 Extractor（旧 Axum 0.7 `FromRequest` 写法，需改 0.8） | ⚠️ |
| 5 | `config_loader.rs` | `48-配置管理实现.md` | [axum-harness](https://github.com/openclosed-org/axum-harness) `packages/config/` + [Dub.co](https://github.com/dubinc/dub) `env.mjs` | figment/config 分层加载 — **历史方案，与 `55` D-52/`48` 环境变量唯一契约冲突，以 `env_config_failfast.rs` 为准** | 🗄️ |
| 6 | `middleware_scope_check.rs` | `15-认证与安全.md` | [Tauri](https://github.com/tauri-apps/tauri) ACL + `allowlist` | API Key 细粒度 Scope 权限检查（旧 Axum 0.7 `async_trait` 写法；P1/P2，不在 P0） | ⚠️ |
| 7 | `domain_models_komga.rs` | `20-数据模型实现.md` | [Komga](https://github.com/gotson/komga) `domain/model/` | Locked\<T\> / TSID / R2Locator / 双重哈希 | 🔲 |
| 8 | `opds_models.rs` | `12-OPDS扩展协议.md` | [OPDS 2.0 Spec](https://github.com/opds-community/specs) `opds-2.0.md` | Link Relations enum / Grouped Feeds / Price | 🔲 |
| 9 | `kavita_user_permissions.rs` | `15-认证与安全.md` | [Kavita](https://github.com/Kareadita/Kavita) `AppUser.cs` | AgeRestriction / 库级权限 / UserSettings | 🔲 |
| 10 | `koreader_sync_protocol.rs` | `24-同步策略对齐.md` | [koreader-sync-server](https://github.com/koreader/koreader-sync-server) `syncs_controller.lua` | 版本化 MIME / LWW 冲突解决 | 🔲 |
| 11 | `readium_streamer_parser.rs` | `34-EPUB处理实现.md` | [swift-toolkit](https://github.com/readium/swift-toolkit) `Streamer/Parser/` + [r2-streamer-js](https://github.com/edrlab/r2-streamer-js) `parser/` | CompositeParser / PublicationAsset trait / 三级合规 | 🔲 |
| 12 | `iiif_storage_trait.rs` | `16-S3存储方案.md` | [iiif](https://github.com/jefferywang/iiif) `src/image.rs` | Storage trait 抽象 / IIIF URL 解析 / Redis 缓存层 | 🔲 |
| 13 | `tus_upload_embed_search.rs` | `14-导入CLI工具.md` | [filebrowser](https://github.com/filebrowser/filebrowser) `tus_handlers.go` + `cmd/root.go` | TUS 断点续传 / 单二进制 embed / 搜索 DSL | 🔲 |
| 14 | `jwt_error_kind_match.rs` | `15-认证与安全.md` | [jsonwebtoken](https://github.com/Keats/jsonwebtoken) `src/errors.rs` + `Cargo.toml` | ErrorKind 精确匹配 / 加密后端 feature（旧实现曾用；旧 `src/` 已按 D-54 废弃，重建时按 `43` 重新评估） | 🔲 |
| 15 | `utoipa_security_aliases.rs` | `46-OpenAPI规范生成.md` | [utoipa](https://github.com/juhaku/utoipa) | #[aliases] / SecurityAddon / Modify trait | 🔲 |
| 16 | `w3c_annotation_audience_prefer.rs` | `25-WebAnnotation验证方案.md` | [web-annotation](https://github.com/w3c/web-annotation) `model/wd/` | audience / Prefer Header / IRI 生成 | 🔲 |
| 17 | `epub_fallback_smil_overlay.rs` | `34-EPUB处理实现.md` | [epub-specs](https://github.com/w3c/epub-specs) + [Readium Architecture](https://readium.org/architecture/navigator/) | EPUB 容错解析 / SMIL / Media Overlays | 🔲 |

## 前端参考代码（TypeScript）

| # | 文件 | 对应蓝图 | 来源项目 | 核心模式 | 状态 |
|---|------|---------|----------|----------|:---:|
| 18 | `frontend_api_hooks.ts` | `18-Web前端MVP方案.md` | [openapi-typescript](https://github.com/openapi-ts/openapi-typescript) | openapi-fetch + React Query 封装 | 🔲 |
| 19 | `frontend_wasm_worker.ts` | `18-Web前端MVP方案.md` | [jieba-rs](https://github.com/messense/jieba-rs) WASM | 前端 WASM 分词 Worker（历史；`55` D-08 已排除 Jieba WASM Worker，不重建） | 🗄️ |

## 代码对比文档（决策过程记录）

| # | 文件 | 对应蓝图 | 内容 | 状态 |
|---|------|---------|------|:---:|
| 20 | `../comparisons/error-handling-comparison.md` | `43-错误处理策略.md` | 单一 AppError vs 两级 ServiceError/ApiError 决策（**历史决策记录；现行 `55` D-41 已定单一 `AppError` + RFC 9457**） | 🗄️ |
| 21 | `../comparisons/idempotency-comparison.md` | `17-缓存与安全策略.md` | axum-harness 幂等性 vs 本项目实现对比 | 🔲 |
| 22 | `../comparisons/scope-check-comparison.md` | `15-认证与安全.md` | Tauri ACL vs API Key Scope 检查对比 | 🔲 |

## 基座模式（2026-12-29 新增，来自新参考项目）

| # | 文件 | 对应蓝图 | 来源项目 | 核心模式 | 状态 |
|---|------|---------|----------|----------|:---:|
| 23 | `thin_app_state_bootstrap.rs` | `79` §2.1/§2.1a | `realworld-axum-sqlx` (`src/main.rs`, `http/mod.rs`) + `clean-axum` (`app/src/state.rs`, `api/src/init.rs`) | 显式薄 `AppState` + 启动 `PgPool`/`sqlx::migrate!` + 组合根 | 🔲 |
| 24 | `env_config_failfast.rs` | `79` §2.1 / `48` | `clean-axum` (`app/src/config.rs`) + `realworld-axum-sqlx` (`src/config.rs`) + `task-list.rs` (`infrastructure/src/config.rs`) | 环境变量解析返回 `Result`、无 `expect`、`Secret` 包装、`YUNGE_*`/`YG_*` 冲突报错 | 🔲 |
| 25 | `db_constraint_error_mapping.rs` | `79` §2.1 / `43` | `realworld-axum-sqlx` (`src/http/error.rs`, `users.rs`) | `ResultExt::on_constraint` 把 SQLx 唯一约束冲突转为 4xx 业务错误 | 🔲 |
| 26 | `rfc7807_error_mapping.rs` | `79` §2.1 / `43` | `task-list.rs` (`api/src/error.rs`) | RFC 9457 Problem Details、`application/problem+json`、5xx 脱敏 | 🔲 |
| 27 | `router_composition_root.rs` | `79` §2.1a / `55` D-53 | `task-list.rs` (`api/src/lib.rs`, `routes/mod.rs`) + `realworld-axum-sqlx` (`src/http/mod.rs`) | `build_router` 组合根、feature `router()` 合并、`/api` 404 与 SPA 回退 | 🔲 |
| 28 | `jwt_auth_extractor.rs` | `79` §2.1/§2.1a / `15` | `realworld-axum-sqlx` (`src/http/extractor.rs`) | Axum `FromRequestParts` 提取并验签，handler 只消费 `UserContext` | 🔲 |
| 29 | `graceful_shutdown_cleanup.rs` | `79` §2.1a | `stump` (`apps/server/src/utils/signal.rs`, `http_server.rs`) | Ctrl-C/SIGTERM、`with_graceful_shutdown`、后台任务/资源清理顺序 | 🔲 |
| 30 | `compression_predicate.rs` | `79` §2.1a / `16` | `stump` (`apps/server/src/http_server.rs`) | 压缩层白名单：排除 PDF/EPUB/ZIP/二进制流 | 🔲 |
| 31 | `request_id_middleware.rs` | `79` §2.1/§2.1a / `43` | `realworld-go` (`middleware/request_id.go`, `logging.go`) | UUIDv4 Request-ID、请求扩展/响应头、tracing span、错误体扩展字段 | 🔲 |
| 32 | `module_contracts_boundary.rs` | `79` §4 / `55` D-45 | `modular-monolith` (`modules/src/orders/mod.rs`, `contracts/`, `catalog_public_api.rs`) | feature 只暴露 `contracts` 公开接口，禁止跨 feature 直接查表（单 crate 静态分发改写） | 🔲 |
| 33 | `single_repo_struct.rs` | `79` §2.1 / `55` D-45 | `kasbuunk-monolith` (`src/main.rs`, `src/repository.rs`) | 单 crate 组合根 + 单 `Repo { PgPool }` 具体结构体，不按表拆 trait | 🔲 |
| 34 | `storage_accessor_boundary.rs` | `79` §2.1 / `16` / `55` D-38 | `zino` (`crates/zino-storage/src/accessor/mod.rs`, `lib.rs`) | 对象存储薄边界（参考 zino-storage，但只保留 S3、移除全局单例/opendal 多云） | 🔲 |
| 35 | `base_skeleton.rs` | `79` §2.1/§2.1a / `55` D-45/D-52/D-53 | 上述 8 个基座项目整合（realworld-axum-sqlx / clean-axum / task-list.rs / stump / realworld-go） | 基座启动骨架整合：Config fail-fast → tracing → PgPool + migrate → Storage → AppState → Router + request_id + UserContext extractor →优雅关闭 | 🔲 |

> **状态口径**（采用状态含义见 `../projects/README.md` §项目状态与选型记录）：
> - 🔲 = `REFERENCE_ONLY`（已提取参考；未编译、未接入，待重建/后续评估）
> - 🗄️ = `HISTORICAL`（历史方案或已被新决策取代，不要照此实现）
> - ⚠️ = `REFERENCE_ONLY` 且有已知问题/旧语法，见下方「已知问题」
> - ✅ = 仅表示**曾被旧实现吸收**；旧 `src/`/`web/` 已按 `55` D-54 废弃，**不代表当前 `ADOPTED`**（重建按 `79` 重新评估/落地）；当前文件清单已无 ✅ 项
> - **所有参考代码文件均未接入当前实现**；即使某契约/行为已被 `ADOPTED`（如 #36/#37 对应的 D-56/D-57），参考代码本身仍为 `REFERENCE_ONLY`（未编译/未接入），不等于已实现
> - 明确排除的参考方案不列为待实现；理由见 `blueprints/95-参考与研究/90` 排除速查

## 评审回应新增（2026-12-29，REFERENCE_ONLY）

> 来源与取证见 `blueprints/95-参考与研究/84`；参考源码登记见 `../projects/README.md` §十。两项均为 **REFERENCE_ONLY（未编译/未接入）**；2026-12-30 维护者已拍板：#36 坐标契约 `55` D-56、#37 JWT/Argon2 `55` D-57（已采纳，代码仍未接入）。

| # | 文件 | 对应蓝图 | 来源项目 | 核心模式 | 状态 |
|---|------|---------|----------|----------|:---:|
| 36 | `pdf_highlight_rects_model.rs` | `04` §4A / `55` D-56 / `78` §4 / `23` / `11` | `pdfrx` (MIT, `pdfrx-v3.9.1`) + `zotero/reader` (AGPL-3.0, 仅数据模型) + `pdf.js` (Apache-2.0, `v6.5.438`) + Readium Locator | `rects[]` 多矩形坐标契约（**PDF 用户空间未旋转、左下原点 Y 向上，归一化到有效 CropBox**，0..1，4 位小数；0-based `page_index`；旋转不烘焙；数组顺序 = 展示页视觉阅读顺序；跨页 P0 拆分）——2026-12-30 契约已冻结（D-56） | 🔲 |
| 37 | `jwt_security_stamp_check.rs` | `15` §零 / `79` §2.1 / `55` D-04/D-48/D-51/D-57 | `Kavita` (GPL-3.0, 行为参考，不复制代码) + 评审意见 | 验签后 DB 校验 `token_version`/`is_active`（Kavita `SecurityStamp` 模式）实现改密/禁用即时失效；首个管理员仅零用户时开放；Argon2 `spawn_blocking` + Semaphore 并发闸门——2026-12-30 已采纳（D-57） | 🔲 |

## 缓存研究新增（2026-12-30，REFERENCE_ONLY）

> 来源与取证见 `blueprints/95-参考与研究/86`（调研）、`85`（讨论史）、`10-架构/87`（蓝图研究稿）、`88`（待选择）；参考源码登记见 `../projects/README.md` §十一。三项均为 **REFERENCE_ONLY（未编译、未接入、未引入依赖）**；不代表已选型/已实施/已写 `55`。

| # | 文件 | 对应蓝图 | 来源项目 | 核心模式 | 状态 |
|---|------|---------|----------|----------|:---:|
| 38 | `cache_moka_get_with_singleflight.rs` | `87` §4/§12 / `88` #6 | `moka`（commit `661777ee0d7aeffc8b05c019fa1c558457f01ef6`）+ `golang/sync`（commit `1f920df1e8fcf601d1aaf0f2ea500e1d2ccce105`） | Moka `get_with`/`try_get_with` per-key 原子初始化 + singleflight 语义（并发 miss 合并；超时/取消/错误/panic 边界；不自研淘汰算法） | 🔲 |
| 39 | `cache_pg_notify_state_machine.rs` | `87` §6 / `88` #17/#18 | `postgres` `REL_19_0`（trigger/notify/listen/logicaldecoding 文档，`cache-postgres`） | Trigger + LISTEN/NOTIFY 非持久队列；`Coherent/Uncertain/Resyncing` 状态机；启动/重连先 Resync 再信通知；Payload 精简 | 🔲 |
| 40 | `cache_redis_tracking_boundary.rs` | `87` §4/§9/§12 / `88` #3/#5 | `redis`（commit `3e14ddad960a2a723c627213a90282323c12d03a`）+ `valkey`（commit `9987e2bd6ee2ffa4283f68f968e117a78406ce93`） | client-side caching/tracking 只负责 Redis key 失效，不是 PG 权威通知；失效消息只清 L1 可重建缓存，不确定即回 PG；P0 不启用 Redis | 🔲 |

## 数据复用扩展研究新增（2026-12-30，REFERENCE_ONLY）

> 来源与取证见 `blueprints/10-架构/87` §19（数据复用/HTTP/同步扩展）与 `blueprints/95-参考与研究/86` §10–§11；参考源码/RFC 登记见 `../projects/README.md` §十二。两项均为 **REFERENCE_ONLY（未编译、未接入、未引入依赖）**；不代表实现/选型/写入 `55`。

| # | 文件 | 对应蓝图 | 来源项目 | 核心模式 | 状态 |
|---|------|---------|----------|----------|:---:|
| 41 | `http_cache_conditional_policy.rs` | `87` §19.2 / §5.3 / §10；`88` §9 | RFC 9110/9111（`cache-rfcs`）+ GitHub API 文档 + Microsoft API Guidelines + Cloudflare 文档 | 条件 GET（If-None-Match→304）、If-Match 写并发、Cache-Control/private/no-store/Vary/stale 边界；明确 304 必须基于服务端已缓存字节/可信版本，鉴权先于缓存 | 🔲 |
| 42 | `data_reuse_response_cache_flow.rs` | `87` §19.1 / §3–§6/§12；`88` #1/#2/#6/#7、§9 | 本仓库研究稿（综合 87 §19、RFC 9110/9111、#38/#39） | 服务端响应缓存命中流程：鉴权后按用户/版本/表示 Key 查缓存，`Coherent`+版本匹配时直接返回已存字节/304（0 业务 SQL/0 计算/0 序列化）；写入提交后失效；Uncertain→回源/重同步 | 🔲 |

---

## 已知问题 / 未完整提取清单（2026-12-29 审计）

### 旧提取文件中的历史/不完整项

| 文件 | 问题 | 处理 |
| :-- | :-- | :-- |
| `error_handling.rs`、`../comparisons/error-handling-comparison.md` | 两级错误（`ServiceError` + `ApiError`）与现行 `55` D-41 / `79` 单一 `AppError` + RFC 9457 冲突；文件内还引用旧 `book-server-service`/`book-server-api` crate | 以 `rfc7807_error_mapping.rs` 为准；旧文件保留作决策史（🗄️） |
| `config_loader.rs` | `config` crate + YAML/文件分层加载，与 `48`/`55` D-52 的「环境变量唯一契约」冲突 | 以 `env_config_failfast.rs` 为准；不引入 `config` crate/YAML（🗄️） |
| `middleware_idempotency.rs` | 仅示意流程：命中缓存直接返回 409，未真正缓存响应；用内存 `Mutex` 非持久化 | **不完整**，不得直接作为生产实现；P0 不需要幂等中间件（P1/P2 再按真实需求设计） |
| `extractor_valid.rs`、`middleware_scope_check.rs` | 使用旧 Axum 0.7 `async_trait`/`FromRequest` 写法；scope 检查属 API Key 管理（P1/P2） | 若要复用，先按 Axum 0.8 `FromRequestParts` 改写；P0 不实现 API Key scope |
| `service_transactional_outbox.rs` | Outbox 模式属 P1/P2（`55` D-33/D-49），P0 不实现 | 仅作 P1/P2 参考；P0 不建 outbox 表/任务 |
| `koreader_sync_protocol.rs` | 进度响应含 `placeholder`，非完整 KOReader 兼容实现 | 仅作 P1/P2 协议参考，不得直接宣称兼容 |
| `frontend_wasm_worker.ts` | 源项目为 N/A（来自设计文档），不是从参考项目提取；`55` D-08 已排除 Jieba WASM Worker 路线 | 历史设计，仅留档；不重建、不作为 P1 参考实现 |

### 已调查但未做代码提取的项目（有意或范围外）

| 项目/目录 | 未提取原因 |
| :-- | :-- |
| `zino`（完整框架） | 整体不采用（`83`）；仅提取了 `storage_accessor_boundary.rs`（存储边界思想） |
| `clean-axum` 的 prefork / SeaORM / Clean Architecture | 已明确不采用（`83`）；只提取 `thin_app_state_bootstrap.rs`、`env_config_failfast.rs` |
| `task-list.rs` 的 Ports/Repository trait 全覆盖、4-crate Workspace | 反例，不提取（`83`）；已提取 RFC 9457 与组合根 |
| `stump` 的 apalis 任务队列、GraphQL、SeaORM、多协议 | 超出 P0 范围/不采用；只提取优雅关闭与压缩白名单 |
| `modular-monolith-reference` 的 outbox/inbox、RabbitMQ、architecture-tests | P0 不引入；仅提取 `module_contracts_boundary.rs`（P1 可再评估轻量架构测试） |
| `automerge` / `automerge-rs`、PouchDB 离线类 | CRDT/多设备离线同步为 P1/P2（`55` D-09/D-49） |
| `polar-bookshelf`、`xournalpp`、`NoteSelf`、`annotator-pouchdb` | 复杂批注/手写/离线属 P1/P2；P0 只有书签与最小高亮 |
| `readium-js-viewer`、`thorium-reader`、`kotlin-toolkit`、`swift-toolkit` | 客户端阅读器与标注属后续；P0 Windows 用 Flutter + pdfrx + PDFium |
| UI 参考项目（`ui`、`react-ui`、`react-complex-tree`、`css`、`api`、`client`、`md`、`news-ui`） | Web 为 P1（`55` D-44）；仅 `frontend_api_hooks.ts` 作为类型安全 API 客户端参考 |
| `Kavita`、`Komga`、`calibre-web`、`filebrowser` | 本地为早期不完整快照，仅按旧蓝图模式提取（如 `domain_models_komga.rs`、`tus_upload_embed_search.rs`），未做新基座源码复核 |

> 结论：**P0 基座所需模式已覆盖**（#23-34）；上述历史/不完整文件不影响 P0，但 AI 不得把它们当作现行完整实现照抄。

---

## 使用方式

### 编码时参考模式（不是未经审查直接复制）

每个文件是可独立编译但**不完整**的参考代码，只作为模式/结构参考。先按上方「使用前必读」核对来源、版本、许可证与契约，再按目标路径改写：

```bash
# 仅作示意：核对后再复制/改写（目标路径按 55 D-45/79 §4 的单 crate 结构）
cp reference-code/db_constraint_error_mapping.rs src/features/documents/error.rs
cp reference-code/rfc7807_error_mapping.rs src/base/error.rs
cp reference-code/thin_app_state_bootstrap.rs src/main.rs
```

不要整文件盲抄：按项目具体情况改写 `use`、类型、错误处理、Axum 0.8 语法与模块集成，并以测试验证。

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
| **设计背景和决策理由** | `../../blueprints/95-参考与研究/53-技术吸收与溯源指南.md`（附录二：检查表） |
| **目录/基座落地位置** | `../../blueprints/10-架构/79-基座与门禁规范.md`（单 crate `src/base` + `src/api` + `src/features`） |
| **基座参考项目复核** | `../../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md` |
| **Rust 数据结构定义** | `../../blueprints/20-数据库与存储/20-数据模型实现.md` |
| **可复制的示例代码** | **本目录** `*.rs` 文件 |
| **为何选择某个方案而非另一个** | 本目录 `*.rs` 文件头部注释 + `../comparisons/` |

---

> **📋 完整性确认**：本目录覆盖了核心参考项目的可代码化设计模式；2026-12-29 起已补齐 `realworld-axum-sqlx` / `clean-axum` / `task-list.rs` / `stump` 的 8 个基座模式、`realworld-go` / `modular-monolith-reference` / `kasbuunk-monolith` / `zino` 的 4 个模式，以及整合基座启动骨架 `base_skeleton.rs`（§基座模式 #23-35）；同日评审回应新增 #36-37（PDF 高亮多矩形坐标、JWT 撤销/Argon2 并发）；**2026-12-30 缓存架构研究新增 #38-40；数据复用扩展研究新增 #41-42（均 REFERENCE_ONLY、未编译/未接入、不引入依赖）**。其余项目仍按旧提取结果保留；新需求出现时再补。
> 每个文件包含：
> - ✅ 原始 Git 仓库地址
> - ✅ 具体的源码文件路径
> - ✅ 本项目的适配说明
> - ✅ 可运行（或仅需少量调整）的 Rust 代码
