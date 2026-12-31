# 参考项目索引

> **定位**：本目录存放从 GitHub 克隆的行业标杆项目，为云阁 Yunge 的设计提供参考。
>
> **状态口径**：分类表「吸收内容」仅为参考资料点，**不等于 `ADOPTED` 或云阁当前架构**；采用状态（`ADOPTED`/`REFERENCE_ONLY`/`REJECTED`/`DEFERRED`/`HISTORICAL`/`待核实`）见下方 §项目状态与选型记录「逐项目采用状态清单」（2026-12-30，覆盖全部 76 个目录），最终以 `55` 与专题蓝图为准。
>
> **溯源蓝图**：[`blueprints/95-参考与研究/53-技术吸收与溯源指南.md`](../../blueprints/95-参考与研究/53-技术吸收与溯源指南.md) — 各项目的技术闪光点和吸收方式。
> **基座调研**：[`blueprints/95-参考与研究/81-架构参考项目调研与云阁基座方案验证.md`](../../blueprints/95-参考与研究/81-架构参考项目调研与云阁基座方案验证.md)（初版）・[`83-基座参考项目复核与调整建议.md`](../../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md)（2026-12-29 复核，含源码行号证据）。
> **评审回应**：[`84-2026-12-29-评审回应-上游处理方式调研与参考同步.md`](../../blueprints/95-参考与研究/84-2026-12-29-评审回应-上游处理方式调研与参考同步.md) — 2026-12-29 按 Greenfield 评审逐项检索上游，并固定版本部分同步（§十）。
> **缓存研究**：[`86-缓存与数据复用参考项目调研.md`](../../blueprints/95-参考与研究/86-缓存与数据复用参考项目调研.md) — 2026-12-30 缓存/数据复用上游机制调研与固定版本部分同步（§十一 15 个 `cache-*`、§十二 7 个数据复用/同步目录）；讨论史见 `85`，研究稿见 `87`、待选择见 `88`、长期蓝图 §19 为数据复用/HTTP/同步扩展。
> **已提取代码**：[`reference-code/README.md`](../reference-code/README.md) — 关键设计模式已提取为独立 Rust/TS 参考代码。
>
> **更新日期**：2026-12-30（新增缓存架构研究 15 个固定版本部分同步目录，见 §十一；新增数据复用/同步研究 7 个固定版本部分同步目录，见 §十二；2026-12-29 新增基座调研项目条目与 13 个 reference-code 模式、补充重建/锁定版本说明、同日评审回应新增 8 个固定版本部分同步目录见 §十）
>
> **⚠️ 提取状态说明**：2026-12-29 新 clone 的 `realworld-axum-sqlx`、`clean-axum`、`task-list.rs`、`stump` 已完成源码复核（见 `blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md`），并已提取基座模式到 `reference-code/`；同时补齐既有 `realworld-go`、`modular-monolith-reference`、`kasbuunk-monolith`、`zino` 的参考模式，加上基座启动骨架整合 `base_skeleton.rs`，共 13 个（见 `reference-code/README.md` §基座模式 #23-35）。
>
> **AI 查找方式**：先看下方「按问题找项目」表定位分类，再查对应行；不要全读 76 个目录。提取模式先查 `../reference-code/README.md`；不采用原因/证据看 `../../blueprints/95-参考与研究/83`，评审回应取证看 `84`，缓存/数据复用调研取证看 `86`，研究稿见 `../../blueprints/10-架构/87`。

## 按问题找项目（AI 先看这里）

| 我要找… | 看分类 |
| :-- | :-- |
| Rust 基座/服务端架构/启动/配置/错误 | 七、Rust 参考模板 & 工具 |
| 电子书书库产品（Komga/Kavita/calibre-web） | 一、全书库系统 |
| EPUB/Readium 阅读系统 | 二、Readium 生态；六、PDF/EPUB 处理 |
| 同步/离线/CRDT | 三、同步协议与离线存储 |
| 标注/Web Annotation | 四、标注与 Web Annotation |
| Web 前端/UI/PDF 查看器 | 五、前端工程化 & UI；六、PDF/EPUB 处理 |
| 规范（EPUB/OPDS/IIIF/W3C） | 八、规范与标准 |
| PDF 高亮多矩形/跨引擎坐标（PDFium/PDF.js） | 六、PDF/EPUB 处理与上传 + 十、评审回应新增（`pdfrx` / `zotero-reader` / `pdfjs`）；对照见 `84` §9.1 |
| JWT 撤销/首个管理员（Kavita/Stump/Zino 行为对照） | 七、Rust 参考模板（`stump` / `zino`）+ 十、评审回应新增（`kavita-upstream`）；对照见 `84` §9.2 |
| Flutter 本地 SQLite（Drift）/ PGroonga / ICU4X | 十、评审回应新增（`drift` / `immich-mobile` / `pgroonga` / `icu4x`）；对照见 `84` §9.3 |
| 缓存/ETag/条件请求/缓存失效/变更通知/LRU·TinyLFU·Singleflight/Redis-compatible | 十一、缓存架构研究新增（`cache-*`）；调研结论见 `86`，研究稿 `87`/待选择 `88`，讨论史 `85` |
| 服务端数据复用/HTTP 条件请求/缓存库对比/客户端同步对照 | 十二、数据复用与同步研究新增（`cache-mini-moka` / `cache-quick-cache` / `sync-*` / `data-reuse-rfcs`）；研究见 `10-架构/87` §19、调研 `86` §10–§11、待选择 `88` §9 |
| 对象存储上传/删除/GC/备份的一致性与故障处理对照（成熟项目，只读） | 十三、2026-12-31 成熟项目对照研究（未同步到本目录）+ `04` §2.1.5、`16` S-4/S-5、`07` §6 |
| 删除后重建/锁定 commit | 下方「删除后如何重建 / 从源站获取」 |

---

## 项目分类索引

### 一、全书库系统（主要竞品对标）

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `komga/` | [gotson/komga](https://github.com/gotson/komga) (Kotlin) | 领域模型 (Book/Series/R2Locator)、双重哈希、Metadata Lock、OPDS（参考）；Session 认证不采用（`55` D-04 已改 JWT） | `04`, `12`, `15`, `20`, `23` |
| `Kavita/` | [Kareadita/Kavita](https://github.com/Kareadita/Kavita) (C#) | AgeRestriction 分级、库级权限；SignalR 实时事件仅作参考，不采用事件总线（`55` D-19） | `04`, `15`, `55`（不采用事件总线，见 D-19） |
| `calibre-web/` | [janeczku/calibre-web](https://github.com/janeczku/calibre-web) (Python) | Kobo Sync 认证流程、WebDAV 进度同步 | `15`, `29`, `32` |

### 二、Readium 生态

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `readium/` | [readium/architecture](https://github.com/readium/architecture) | 三层模型 (Streamer→Navigator→Server)、Locator 规范、WebPub Manifest | `03`, `20`, `36` |
| `readium-js-viewer/` | [edrlab/readium-js-viewer](https://github.com/edrlab/readium-js-viewer) | TypeScript EPUB 渲染引擎 | `35` |
| `r2-streamer-js/` | [edrlab/r2-streamer-js](https://github.com/edrlab/r2-streamer-js) | CompositeParser / 解析器 chain | `34` |
| `thorium-reader/` | [edrlab/thorium-reader](https://github.com/edrlab/thorium-reader) (Electron) | 桌面端全面参考 | `11` |
| `swift-toolkit/` | [readium/swift-toolkit](https://github.com/readium/swift-toolkit) (Swift) | iOS 原生解析器/Navigator | `11` |
| `kotlin-toolkit/` | [readium/kotlin-toolkit](https://github.com/readium/kotlin-toolkit) (Kotlin) | Android Locator 实现 | `11` |

### 三、同步协议与离线存储

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `koreader-sync-server/` | [koreader/koreader-sync-server](https://github.com/koreader/koreader-sync-server) (Lua) | 版本化 MIME / LWW 冲突解决 | `13`, `24`, `29`, `41` |
| `automerge/` | [automerge/automerge](https://github.com/automerge/automerge) | CRDT 数据结构 | `42` |
| `automerge-rs/` | [automerge/automerge-rs](https://github.com/automerge/automerge-rs) (Rust) | Rust 原生 CRDT | `42` |
| `shopping-list-vanillajs-pouchdb/` | CouchDB/PouchDB 示例 | 离线优先架构模式 | `13`, `42` |
| `annotator-pouchdb/` | PouchDB 标注 | 客户端离线标注存储 | `25`, `27` |

### 四、标注与 Web Annotation

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `validate-web-annotation/` | W3C 验证工具 | Web Annotation 格式校验 | `25` |
| `polar-bookshelf/` | [polar-bookshelf](https://github.com/burtonator/polar-bookshelf) (TypeScript) | PDF + 标注管理系统 | `21`, `25` |
| `xournalpp/` | [xournalpp/xournalpp](https://github.com/xournalpp/xournalpp) (C++) | 手写标注 / PDF 标注 | `21`, `30` |

### 五、前端工程化 & UI 组件

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `ui/` | [shadcn-ui/ui](https://github.com/shadcn-ui/ui) | shadcn/ui Registry + CLI 工具 | `18` |
| `react-ui/` | [react-ui-org/react-ui](https://github.com/react-ui-org/react-ui) | Design Tokens 最佳实践 | `18` |
| `react-complex-tree/` | 可拖拽树组件 | 书架侧边栏层级树 | `18` |
| `css/` | CSS 框架参考 | 响应式布局参考 | `18` |
| `api/` | 前端 API 封装参考 | TanStack Query / SWR 模式 | `18`, `40` |
| `client/` | 客户端 API SDK 参考 | openapi-fetch 类型安全模式 | `18`, `40` |
| `md/` | [glynnbird/md](https://github.com/glynnbird/md) (Node.js + PouchDB) | 离线 Markdown 应用（PouchDB 离线参考） | — |
| `news-ui/` | [dubinc/dub](https://github.com/dubinc/dub) + [Azure/fetch-event-source](https://github.com/Azure/fetch-event-source) | 生产级 UI / SSE / SWR | `18` |

### 六、PDF / EPUB 处理与上传

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `pdfjs-express/` | [pdfjs-express](https://www.pdftron.com/) | PDF 阅读器商业参考 | `21`, `35` |
| `pdfjs-express-viewer-angular-sample/` | [pdfjs-express/pdfjs-express-viewer-angular-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-angular-sample) | Angular 集成示例 | `35` |
| `pdfjs-express-viewer-blazor-sample/` | [pdfjs-express/pdfjs-express-viewer-blazor-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-blazor-sample) | Blazor 集成示例 | `35` |
| `pdfjs-express-viewer-svelte-sample/` | [pdfjs-express/pdfjs-express-viewer-svelte-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-svelte-sample) | Svelte 集成示例 | `35` |
| `pdfjs-express-viewer-vue-sample/` | [pdfjs-express/pdfjs-express-viewer-vue-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-vue-sample) | Vue 集成示例 | `35` |
| `filebrowser/` | [filebrowser/filebrowser](https://github.com/filebrowser/filebrowser) (Go) | TUS 断点上传 / 单二进制部署 | `14` |
| `pdfrx/` | [espresso3389/pdfrx](https://github.com/espresso3389/pdfrx) (Dart, `pdfrx-v3.9.1`) | PDFium 封装、页面/文本坐标、旋转、文本选择、搜索多矩形 | `11`, `21`, `84` |
| `zotero-reader/` | [zotero/reader](https://github.com/zotero/reader) (JS, `bd8fdb86`, AGPL) | `{pageIndex, rects[]}` 标注位置模型、跨页 `nextPageRects`、`sortIndex`（仅模型参考） | `21`, `25`, `84` |
| `pdfjs/` | [mozilla/pdf.js](https://github.com/mozilla/pdf.js) (JS, `v6.5.438`) | `PageViewport`（viewBox/userUnit/rotation）与文本层坐标变换 | `21`, `35`, `84` |
| `tus_upload_embed_search.rs` → 已提取 | 参考代码 | TUS + embed + 搜索 DSL | `14` |

### 七、Rust 参考模板 & 工具

| 目录 | 来源 | 语言 | 吸收内容 | 对应文档 |
|------|------|------|---------|---------|
| `realworld-axum-sqlx/` | [launchbadge/realworld-axum-sqlx](https://github.com/launchbadge/realworld-axum-sqlx) | Rust | 薄 `ApiContext { config, db }`、启动 `PgPool` + `sqlx::migrate!`、handler 内 SQLx、统一错误 + DB 约束映射 | `79`, `83` |
| `clean-axum/` | [kigawas/clean-axum](https://github.com/kigawas/clean-axum) | Rust | 极小 `AppState`、启动初始化集中；反例：Workspace/Clean Architecture/SeaORM/prefork、`from_env` 直接 `expect` | `79`, `83` |
| `task-list.rs/` | [microsoft/task-list.rs](https://github.com/microsoft/task-list.rs) | Rust | RFC 7807 错误映射（5xx 不泄露）、`build_router` 组合根、`ExitCode` 退出语义；反例：4-crate Workspace + `Arc<dyn Trait>`/`async_trait` 全覆盖 | `79`, `83` |
| `stump/` | [stumpapp/stump](https://github.com/stumpapp/stump) | Rust | 书库服务端 core/server 边界、启动失败即退出、关闭时清理后台任务、压缩白名单排除 PDF/EPUB；反例：多 crate/SeaORM/apalis/多套错误/重型配置 | `83` |
| `zino/` | [zino-rs/zino](https://github.com/zino-rs/zino) | Rust | 组合式应用与存储能力边界的思想（仅参考）；不采用 `Cluster` 框架/opendal 多后端 | `81`, `83` |
| `kasbuunk-monolith/` | [kasbuunk/monolith](https://github.com/kasbuunk/monolith) | Rust | 单 crate 组合根（池 → Repo → App）；不采用 RON 配置/多 transport | `81`, `83` |
| `modular-monolith-reference/` | [m-jovanovic/modular-monolith](https://github.com/m-jovanovic/modular-monolith) | Rust/Go/TS/Python/.NET/Java/Kotlin | 模块 `contracts` + 公开接口协作、架构测试思想（P1 再评估）；不采用 Workspace/outbox/RabbitMQ | `81`, `83` |
| `realworld-go/` | [AngusGMorrison/realworld-go](https://github.com/AngusGMorrison/realworld-go) | Go | 路由/中间件集中装配、领域错误与 HTTP 错误分离、`request_id` | `79`, `81`, `83` |
| `workspace/` | clean-axum + axum-harness + task-list-rs 旧快照 | Rust | 旧快照（保留）；以根目录新 clone 的完整版为准 | `79`（旧结构 `06` 为历史） |
| `tauri/` | [tauri-apps/tauri](https://github.com/tauri-apps/tauri) | Rust | Tauri ACL 模型 / API scope 控制 | `15`, `31` |
| `smoke-tests/` | Tauri 生态系统测试 | 多框架 | 测试策略参考 | `19` |

### 八、规范与标准

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `iso/` | W3C / OPDS / Readium 规范 | EPUB 3.4 + OPDS 2.0 + IIIF + Web Annotation 规范原文 | `04`, `12`, `16`, `25`, `36` |

> **编号说明**：表中编号均为 `blueprints/` 现存文档编号（按目录搜索如 `blueprints/20-数据库与存储/04-数据库设计.md`）；`42`（CRDT）属 P2 历史/远期方案，`06`/`37` 已被 `55`/`79` 取代，不作为 P0 实现依据。

### 九、其他辅助项目

| 目录 | 内容 | 用途 |
|------|------|------|
| `cops/` | OPDS 服务器 PHP 参考 | OPDS 实现对比 |
| `workbox/` | Service Worker 离线缓存 | PWA 离线策略 |
| `NoteSelf.github.io/` | 离线笔记 PWA | 离线标注架构 |

---

## 十、2026-12-29 评审回应新增（固定版本部分同步，不 clone 全库）

> 同步方式：按固定 commit/tag 用 raw 文件抓取**最小相关文件集**到本地（不保留 `.git`、不 clone 全库）；均为本地缓存、已被 `.gitignore` 忽略。复现地址：`https://raw.githubusercontent.com/<owner>/<repo>/<固定版本>/<相对路径>`。
> 取证与吸收结论见 [`84`](../../blueprints/95-参考与研究/84-2026-12-29-评审回应-上游处理方式调研与参考同步.md)；对应 `reference-code/` 模式 #36-37。

| 目录 | 上游 | 固定版本 | 许可证 | 本地同步文件 | 解决的困难 / 提取结论 |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `pdfrx/` | https://github.com/espresso3389/pdfrx | tag `pdfrx-v3.9.1` (`7fe0013ac6d86aca9e1ff6a341ec8e5c26bc4197`) | MIT | `LICENSE`、`doc/{Coordinate-Conversion,Text-Selection,Text-Search}.md`、`packages/pdfrx_engine/lib/src/{pdf_rect,pdf_point,pdf_text,pdf_page,pdf_annotation}.dart`、`packages/pdfrx/lib/src/widgets/internals/{pdf_viewer_text_selection,text_selection_index}.dart`、`packages/pdfrx/lib/src/widgets/pdf_text_searcher.dart`、`packages/pdfrx_CHANGELOG_head.md` | 四套坐标系/旋转/Y 轴翻转；`PdfPageText` charRects/fragments；`PdfTextSearchResult.rects[]` 多矩形；selection char index 语义 → `pdf_highlight_rects_model.rs` |
| `zotero-reader/` | https://github.com/zotero/reader | commit `bd8fdb86dc88fbce38fc4496195f0b67a6643470`（master，2026-12-20） | AGPL-3.0（**仅数据模型/行为参考，不复制代码**） | `COPYING`、`src/pdf/lib/{coordinates,text-annotation}.js`、`src/pdf/native-text-selection.js`、`src/common/annotation-manager.js`、`src/common/sdt/pdf-position-mapper.ts` | 标注位置 `{pageIndex, rects:[[x1,y1,x2,y2],...]}`、多页 `nextPageRects`、`sortIndex` 必填 → 多矩形与排序契约参考 |
| `pdfjs/` | https://github.com/mozilla/pdf.js | tag `v6.5.438` (`0a4153349dc473ba950fc17941c5ca7eda43c1de`) | Apache-2.0 | `LICENSE`、`src/display/{page_viewport,text_layer,annotation_storage}.js`、`src/display/editor/highlight.js`、`src/display/editor/{draw.js,drawers/highlight.js}` | `PageViewport`（`viewBox`/`userUnit`/`scale`/`rotation`）与 `convertToPdfPoint`；highlight 存储为多 `quadPoints` + 归一化 boxes（y 翻转）+ `rotation`；Web 端 PDF.js 坐标一致性探针依据 |
| `pgroonga/` | https://github.com/pgroonga/pgroonga | tag `4.1.1` (`58dabc3f1c544df780a3cf67d4470ef6d99c991c`) | PostgreSQL License | `COPYING`、`README.md`、`pgroonga.control` | 4.1.1（2026-12-10）PG19 支持包与 `enable_plugins`/crash_safer/PITR/reindex 修复事实（详见 `84`） |
| `icu4x/` | https://github.com/unicode-org/icu4x | tag `icu@2.4.0` (`031d9e89f6a3fd26a14491e090729d46094328fd`) | Unicode-3.0 | `LICENSE`、`README.md`、`normalizer_Cargo.toml`、`segmenter_Cargo.toml` | `icu_normalizer`（Unicode Normalization Forms）与 `icu_segmenter`（grapheme/word/line/sentence）边界；不属于中文词典分词 |
| `drift/` | https://github.com/simolus3/drift | commit `32fa2df6d29c82a57871503de739a2affedbcbd6`（develop，2026-12-28） | MIT | `LICENSE`、`README.md`、`drift_flutter_README.md` | Flutter SQLite 本地缓存访问层候选：`driftDatabase(name:)`、`@DriftDatabase`、事务/schema migration/类型安全/isolate |
| `kavita-upstream/` | https://github.com/Kareadita/Kavita | commit `7acdd6beb24dac96c775f9f88b48868234e19efe`（develop v0.9.2.2，2026-12-28） | GPL-3.0（**仅行为参考，不复制代码**） | `LICENSE`、`Kavita.Server/Controllers/AccountController.cs`、`Kavita.Server/Helpers/JwtBearerEventsHelper.cs`、`Kavita.Services/TokenService.cs` | 首个管理员只在无 Admin 时开放注册；禁用/锁定；`SecurityStamp` claim + DB 校验实现改密/禁用即时失效（无需 Redis）→ `jwt_security_stamp_check.rs` |
| `immich-mobile/` | https://github.com/immich-app/immich | commit `9fb8ce76f51f86d7d84e876dc7628e8fc3f00278`（main，2026-12-26） | AGPL-3.0（**仅依赖/架构事实参考，不复制代码**） | `LICENSE`、`pubspec.yaml` | 生产 Flutter 大应用使用 `drift: ^2.34.0` + `drift_sqlite_async` + `sqlite_async` 组合（本地 SQLite 缓存/多 isolate）→ 问题 4 参考 |

---

## 十一、2026-12-30 缓存架构研究新增（固定版本部分同步）

> 同步方式：按固定 commit/tag 做**浅克隆/部分同步**（`--depth 1 --filter=blob:none` 后仅检出相关文件）或按 `raw.githubusercontent.com/<owner>/<repo>/<固定版本>/<相对路径>` 抓取（RFC 为 rfc-editor.org 正式文本）；均为本地缓存、已被 `.gitignore` 忽略，**不提交参考源码**。部分文件为线上核对、未落盘（详见 `86` §0/§9），不冒充已同步源码。
> 对应研究文档：`blueprints/95-参考与研究/86-缓存与数据复用参考项目调研.md`（机制/证据/提取结论）、`85`（讨论演进）、`10-架构/87-缓存与数据复用长期蓝图.md`（长期蓝图研究稿）、`10-架构/88-缓存与数据复用待选择事项.md`（待选择）。**仅研究，不实施；未写入 `55`。已提取 3 个最小参考模式 #38-40（Moka `get_with`/Singleflight、PG LISTEN/NOTIFY 状态机、Redis tracking 边界；均 REFERENCE_ONLY、未编译/未接入）**，见 `../reference-code/README.md`。

| 目录 | 上游 | 固定版本 | 许可证 | 本地同步文件 | 解决的困难 / 提取结论 |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `cache-microsoft-api-guidelines/` | https://github.com/microsoft/api-guidelines | commit `1c58ca7f1eb51768cb4e21facd6ce0154ee4db64` | CC-BY-4.0 | `license.txt`、`Guidelines.md`、`azure/Guidelines.md`、`azure/ConsiderationsForServiceDesign.md`、`azure/VersioningGuidelines.md` | API 条件请求/`If-Match`/ETag 计算策略（hash vs version）、强弱 ETag 边界 → `87` §5/§10、`88` #1/#9 |
| `cache-github-docs/` | https://github.com/github/docs | commit `4810584fb4e8cbac9a162cda0bdcad0b35de0dea` | 文档 CC-BY-4.0 / 代码 MIT | `content/rest/using-the-rest-api/best-practices-for-using-the-rest-api.md` | ETag/`If-None-Match`/304 落地与限制（POST/PUT/PATCH/DELETE 不支持条件请求）→ `87` §5.3/§10 |
| `cache-rfcs/` | RFC Editor（非 Git 仓库） | RFC 9110 / RFC 9111 正式文本（2026-12-30 抓取） | IETF 文档版权（仅参考） | `rfc9110.txt`、`rfc9111.txt` | 条件请求/强 ETag/304/412 与 HTTP 缓存语义 → `87` §10、`88` #9 |
| `cache-cloudflare-docs/` | https://github.com/cloudflare/cloudflare-docs | commit `6bed3cec3e3182a895b2d48cd8cd3a4d85fe4f94` | CC-BY-4.0 | `LICENSE`、`src/content/docs/cache/concepts/{cache-behavior,revalidation,retention-vs-freshness,vary}.mdx`、`cache/how-to/cache-keys.mdx`、`cache/how-to/purge-cache/purge-by-tags.mdx` | Cache Key/Vary/Cache Tags/Purge/Stale 机制 → `87` §7/§10、`88` #12/#16 |
| `cache-varnish/` | https://github.com/varnishcache/varnish-cache | commit `0038dd19804fd92cd8bd4bfe92e5a515a57d5e8e` | BSD-2-Clause | `LICENSE`、`README.rst`、`doc/sphinx/users-guide/vcl-grace.rst`、`doc/sphinx/reference/{vmod_purge,vcl}.rst`、`bin/varnishd/builtin.vcl`、`bin/varnishd/cache/{cache_ban.c,cache_expire.c,cache_hash.c}` | 前置响应缓存、purge/ban/grace 与定向失效 → `87` §7/§10、`88` #16 |
| `cache-couchdb/` | https://github.com/apache/couchdb | commit `bdbcec44cf9ad4266b19648fd357989473fa8d3a` | Apache-2.0 | `LICENSE`、`NOTICE`、`src/docs/src/replication/{protocol,replicator}.rst`、`src/docs/src/api/database/changes.rst`、`src/docs/src/api/document/common.rst`、`src/docs/src/intro/consistency.rst`、`src/couch/src/{couch_changes,couch_db_updater,couch_doc,couch_db_engine}.erl`、`src/couch_replicator/src/{couch_replicator_changes_reader,couch_replicator_scheduler_job,couch_replicator_worker}.erl` | 文档 revision/`_changes` since/checkpoint 思路；**不照搬** `_rev`/复制协议 → `87` §5/§6、`88` #1/#17 |
| `cache-postgres/` | https://github.com/postgres/postgres | 文件按 tag `REL_19_0`（`5c839a2a08b9b87a349be97371fac6c5a2873b10`）抓取；浅克隆 HEAD `bd97ae1a9c2a3ac788eeb2c432009e1501f29af4` | PostgreSQL License | `COPYRIGHT`、`doc/src/sgml/{trigger,logicaldecoding}.sgml`、`doc/src/sgml/ref/{notify,listen}.sgml` | Trigger + LISTEN/NOTIFY（非持久队列）、逻辑解码/WAL 边界 → `87` §6、`88` #17/#18 |
| `cache-redis/` | https://github.com/redis/redis | commit `3e14ddad960a2a723c627213a90282323c12d03a` | Redis 8 tri-license（RSALv2 / SSPLv1 / AGPLv3） | `LICENSE.txt`、`README.md`、`redis.conf`、`src/tracking.c`、`src/commands/client-tracking.json`、`tests/unit/tracking.tcl` | L2 候选；`maxmemory`/LRU-LFU、client-side caching/tracking 失效消息；许可需评估 → `87` §4/§9、`88` #3/#5 |
| `cache-valkey/` | https://github.com/valkey-io/valkey | commit `9987e2bd6ee2ffa4283f68f968e117a78406ce93` | BSD-3-Clause | `COPYING`、`README.md`、`valkey.conf`、`src/tracking.c`、`docs/topics/{client-side-caching,lru-cache}.md`、`docs/commands/{client-caching,client-tracking,client-trackinginfo}.md`、`tests/unit/tracking.tcl` | L2 候选；BSD-3 许可、tracking/invalidation table/广播、LRU/LFU 近似 → `88` #5 |
| `cache-dragonfly/` | https://github.com/dragonflydb/dragonfly | commit `c607b2df7c9c6905b688ddcb92b5e5c4af8aca5b` | DSAL（source-available） | `LICENSE.md`、`README.md` | 备用 L2 候选；shared-nothing/`cache_mode`；许可非 OSI、资源假设需谨慎 → `88` #5 |
| `cache-debezium/` | https://github.com/debezium/debezium | commit `bf7718a82ff2c3373f354ba7f218dd0cdfd0343e` | Apache-2.0 | `LICENSE.txt`、`README.md`（PostgreSQL connector 文档仅线上核对） | PG CDC/logical decoding/replication slot 机制与边界；**当前不引入** → `87` §6.3、`88` #18 |
| `cache-materialize/` | https://github.com/MaterializeInc/materialize | commit `778d84e9eb29730814837fa05d3c2a3dfd69acd4` | BSL 1.1 | `LICENSE`、`README.md`（视图/增量维护文档仅线上核对） | 增量视图维护/复杂查询依赖的思路；**不引入** → `87` §7、`88` #16 |
| `cache-moka/` | https://github.com/moka-rs/moka | commit `661777ee0d7aeffc8b05c019fa1c558457f01ef6` | MIT OR Apache-2.0（部分文件 Apache-2.0） | `README.md`、`Cargo.toml`、`LICENSE-MIT`、`LICENSE-APACHE` | Rust L1 候选库：TinyLFU+LRU、TTL/TTI、`get_with` 原子初始化（singleflight 备选）→ `88` #6 |
| `cache-lru-rs/` | https://github.com/jeromefroe/lru-rs | commit `bb5faae7b9a1ec7df29bb797905331d54d2b1029` | MIT | `README.md`、`Cargo.toml`、`LICENSE`、`src/lib.rs` | 极简 bounded LRU（O(1)、无 TTL/异步）→ `88` #6 |
| `cache-golang-sync/` | https://github.com/golang/sync | commit `1f920df1e8fcf601d1aaf0f2ea500e1d2ccce105` | BSD-3-Clause | `LICENSE`、`singleflight/singleflight.go`、`singleflight/singleflight_test.go` | Singleflight 并发未命中合并/错误与取消语义 → `87` §12、`88` #6 |

---

## 十二、2026-12-30 数据复用/同步研究新增（固定版本部分同步）

> 同步方式：对小型 Rust 库做 `--depth 1 --filter=blob:none --no-checkout` 浅克隆后仅检出关键文件；对较大/网络不稳定项目采用同 commit 的 `raw.githubusercontent.com` 抓取（不保留完整历史/工作树，详见各目录）；RFC 为 rfc-editor.org 正式文本。均为本地缓存、已被 `.gitignore` 忽略，**不提交参考源码**。
> 对应研究文档：`10-架构/87` §19（数据复用/HTTP/同步扩展）、`10-架构/88` §9（扩展待选择）、`95-参考与研究/86` §10–§11（调研）、`85` §4A（历史状态）；提取模式见 `../reference-code/README.md` #41-42（REFERENCE_ONLY，不接入）。**仅研究，不实施；未写入 `55`。**

| 目录 | 上游 | 固定版本 | 许可证 | 本地同步文件 | 解决的困难 / 提取结论 |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `cache-mini-moka/` | https://github.com/moka-rs/mini-moka | commit `a4305fa54c4f65e783a5b32cbb4bd60209b8ab82` | MIT OR Apache-2.0 | `README.md`、`Cargo.toml`、`LICENSE-MIT`、`LICENSE-APACHE` | 轻量 L1 候选（版本 0.11.0，rust-version 1.76）：LFU+LRU、TTL/TI、加权容量；无 per-key 原子初始化（按 README/上游对比）→ `05`/`88` #6 |
| `cache-quick-cache/` | https://github.com/arthurprs/quick-cache | commit `b053f83b1b18860085eaafb7bdf2cda85dafd6cc` | MIT | `README.md`、`Cargo.toml`、`LICENCE.md` | 低开销并发缓存（版本 1.0.0，rust-version 1.95）：S3-FIFO、权重、`get_or_insert_with`/`get_value_or_guard` 合并加载；TTL/事件部分未实现，需核对 MSRV → `05`/`88` #6 |
| `sync-powersync-dart/` | https://github.com/powersync-ja/powersync.dart（任务书旧 URL `powersync-ja/powersync` 已 404） | commit `167600ea11ca4e152af9c8a42e7649a922dd5470` | Apache-2.0（`packages/powersync/LICENSE`） | `README.md`、`packages/powersync/{README.md,pubspec.yaml,LICENSE}` | PowerSync Flutter/Dart 客户端 SDK 2.6.5：SQLite 同步/离线；需配套 PowerSync Service；多平台含 Windows/Web；→ `06`（不引入，仅工程量对照） |
| `sync-powersync-service/` | https://github.com/powersync-ja/powersync-service | commit `934685d69037b0233620a1c1897692a94daa6006` | Apache-2.0 | `README.md`、`package.json`、`LICENSE`、`docs/modules/postgres/README.md`、`docs/replication/README.md`、`docs/specs/README.md` | PowerSync 服务端 monorepo（TypeScript）：复制源/checkpoint/bucket storage/sync rules；需独立服务/Docker/复制配置 → `06`（不引入；说明成熟同步成本） |
| `sync-electric/` | https://github.com/electric-sql/electric | commit `3f9809fb0bd894cb74470d434749673492ad7acf` | Apache-2.0 | `README.md`、`LICENSE`、`package.json`（因网络超时以同 commit raw 抓取补充） | ElectricSQL（Elixir/Phoenix）：Postgres 读路径同步引擎，需 logical replication + 额外服务 + HTTP API/Shapes → `06`（不引入；读路径/运维成本对照） |
| `sync-watermelondb/` | https://github.com/Nozbe/WatermelonDB | commit `5c463222ecd79928861385bac94b486fcc7623d4` | MIT | `README.md`、`package.json`、`LICENSE`、`docs-website/docs/docs/Sync/{Intro,Backend}.md` | React Native/React 本地 SQLite 响应式 DB + 同步原语（created/updated/deleted、列变化），需自备后端；非 Flutter → `06`（不引入；参考同步原语） |
| `data-reuse-rfcs/` | RFC Editor（非 Git 仓库） | RFC 9530 / 6902 / 7396 / 6578 正式文本（2026-12-30 抓取） | IETF 文档版权（参考） | `rfc9530.txt`、`rfc6902.txt`、`rfc7396.txt`、`rfc6578.txt` | Digest（完整性）、JSON Patch/Merge Patch（局部写）、WebDAV Collection Sync（同步 token）分类与边界 → `01`/`06` |

---

## 十三、2026-12-31 成熟项目对照研究（只读；未同步源码到本目录）

> 来源：架构遗留问题「成熟项目实现对照专项研究」。**本目录未新增子目录、未复制任何文件**；上游仅本地临时克隆/官方文档读取（不进入本仓库）。本节只登记“参考了什么、结论是什么、采用状态如何”，不改变下方 76 个目录的清单与统计。
> 采用状态口径同下节（`ADOPTED`/`REFERENCE_ONLY`/`REJECTED`/`DEFERRED`/`HISTORICAL`）；**本次新增/未同步项目一律 `REFERENCE_ONLY`**，只有写入 `55` 或专题现行契约的规则才算 `ADOPTED`。推断或未核实项保留证据等级（`UNCERTAIN`/待复核）。许可证列以各上游仓库 LICENSE 为准，未逐一复核处标“待复核”。

| 上游 | 核实版本 | 许可证 | 同步状态 | 参考范围与结论 | 采用状态 | 证据等级 |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| `immich-app/immich` | commit `9fb8ce7`（2026-12-26） | AGPL-3.0（仅行为/架构参考，不复制代码） | 未同步（`immich-mobile/` 仅 Flutter 依赖参考，见 §十） | 上传 `asset_upload`/完成提交/清理/完整性报告/备份顺序；借鉴：取消先删文件后删行、完整性只报告不自动删；不采用：Redis 锁、队列、`unlink` 失败静默、上传即落最终路径 | `REFERENCE_ONLY` | 源码 + 官方备份文档；ML 故障行为为 **UNCERTAIN**（基于 compose/job 结构推断） |
| `tus/tusd` + tus 1.0 协议 | tusd commit `d7c3658`（2026-12-29） | 待复核（以仓库 LICENSE 为准） | 未同步 | offset 冲突 409 不改资源、`FinishUpload` 校验总字节、`Terminate` 幂等；用于对照 `07` §6/`16` S-4 的分片核对（`ListParts` 与提交清单核对；ETag 非内容校验）；不采用 offset 协议与 `.info` 对象 | `REFERENCE_ONLY` | 源码 + tus 1.0 规范；`.info` 写失败是否留 MPU 为 **UNCERTAIN** |
| `nextcloud/server` | commit `0c9580f`（2026-12-30） | AGPL-3.0（仅行为/架构参考） | 未同步 | 对象键=fileid、`.part`→正式行、`rmObject` 先删对象后删行、404 幂等；孤儿对象长期未恢复（Issue #34509；PR #68639/#68743）作为反例；memcache 可选、DB 锁默认 | `REFERENCE_ONLY` | 源码 + 官方文档 + Issue/PR |
| `gitlabhq/gitlabhq`（镜像）+ 官方 handbook/docs | 镜像 commit `d7b9a61`（2026-10-23）；handbook 2026-12 | 待复核（社区版以仓库 LICENSE 为准） | 未同步 | 边界声明 + 静态检查 + 只拦新增（`bounded_contexts.yml`、RuboCop cop、`dependency_cruiser` 基线）；Redis 为必需组件（session/后台任务）；对象存储迁移 `rclone sync` 需停机、备份不含桶内对象——规模不同，**不套用到云阁** | `REFERENCE_ONLY`（治理思路参考） | 源码 + 官方文档；Sidekiq 默认重试次数未在本仓库核实（不引用） |
| `microsoft/rust-guidelines`（Pragmatic Rust Guidelines） | commit `28f8306`（2026-11-30），Version 2026.6 | MIT | 未同步 | 模块/依赖注入/重导出/测试位置条款（`M-NO-GLOB-REEXPORTS`、`M-INTEGRATION-TESTS` 等）；`M-SMALLER-CRATES` 不适用于云阁单 crate（D-45/D-53） | `REFERENCE_ONLY` | 官方指南在线全文 |
| `Aider-AI/aider` | commit `5dc9490`（2026-05-22 最后提交）；2094 open issues | Apache-2.0 | 未同步 | AI 上下文：符号地图（`repomap.py`）+ 人工指定 chat files；约定文件只读 `--read`；用于复核 `90` §7.1 的 DEFERRED 结论 | `REFERENCE_ONLY`（不引入工具） | 源码 + 官方文档 |
| `continuedev/continue` | commit `5522c6f`（2026-07-20 提交；2026-12-28 pushed） | Apache-2.0 | 未同步 | AI 上下文：根 `AGENTS.md`/`.continue/rules`/目录就近 `rules.md` + globs/regex；检索按 contextLength 预算；规则不进 autocomplete/apply；用于复核 `90` §7.1 | `REFERENCE_ONLY`（不引入工具） | 源码 + 官方文档 |

> 已登记项目不重复新增：`stump`/`clean-axum`/`realworld-axum-sqlx`/`kasbuunk-monolith`/`filebrowser` 等已列入 §七与逐项目采用状态清单（2026-12-30），本轮只补充核对结论，不改其状态。

---

## 项目状态与选型记录（2026-12-30 标准与逐项目采用状态清单）

> 目的：76 个目录不是“都推荐采用”。**本索引只是调查入口，不是已核实维护状态/许可证/适用性的推荐清单**；引用前必须按下方模板核实版本、许可证、维护状态与最终结论。每个参考项目应能回答：为什么值得研究、借鉴哪一部分、哪部分不适合、为什么不直接用整个项目、对应哪个蓝图、版本是否可复验；被否/被取代的也要留痕，避免复查时重新拿不合适的方案。

**版本/同步状态**（描述来源是否可复现）

| 状态 | 含义 |
| :-- | :-- |
| `PINNED` | 已固定 commit/tag，可复现 |
| `PARTIAL` | 固定版本但只同步了部分文件（§十–§十二） |
| `UNPINNED` | 旧快照，无固定 commit，仅历史参考 |
| `HISTORICAL` | 历史材料/旧快照，不作为现行依据（可与 `UNPINNED` 叠加） |

**采用状态**（描述云阁是否采用其行为/设计/标准，不等于复制代码或采用其架构）

| 状态 | 含义 |
| :-- | :-- |
| `ADOPTED` | 明确采用某个行为/设计/标准（不等于采用整个项目或复制代码） |
| `REFERENCE_ONLY` | 仅作参考（如 `reference-code` #38-42），不接入 |
| `REJECTED` | 已评估并排除（理由见 `95-参考与研究/90` 或 `57`/`56`） |
| `DEFERRED` | 方向认可但暂缓/待条件 |
| `HISTORICAL` | 历史材料或已被取代的旧方案，不作现行依据 |
| `SUPERSEDED` | 曾考虑/采用，后被其他方案取代（归入历史） |
| `NEEDS_RECHECK` | 版本或结论已过期，使用前必须重核 |

> 分类表中的「吸收内容」列只表示参考资料点，**不等于 `ADOPTED`，也不代表云阁当前架构**；最终采用以 `55` 与专题蓝图为准。逐项目采用状态见下方清单；新增或引用项目时按下方模板登记依据。

### 逐项目采用状态清单（2026-12-30；覆盖全部 76 个目录）

> 判定口径：`ADOPTED` = 明确采用某行为/设计/标准（不等于采用整个项目或复制代码）；`REFERENCE_ONLY` = 仅参考、未接入；`DEFERRED` = 方向认可但暂缓/待条件；`REJECTED` = 已明确排除或不引入；`HISTORICAL` = 历史材料或已被取代的旧方案；`待核实` = 证据不足。版本/同步状态另见下方「删除后如何重建」（旧快照多为 `UNPINNED`）。

| 目录 | 采用状态 | 依据 / 说明 |
| :-- | :-- | :-- |
| `annotator-pouchdb/` | `REFERENCE_ONLY` | 离线标注/PouchDB 同步模式参考；复杂批注与离线同步为 P1/P2（`55` D-49），未采用 |
| `api/` | `REFERENCE_ONLY` | 前端 API 封装参考（TanStack Query/SWR）；Web 可选，未采用 |
| `automerge/` | `DEFERRED` | CRDT 暂缓至多端并发编辑成为真实痛点（`55` D-09/D-49）；P0 不做 |
| `automerge-rs/` | `DEFERRED` | 同上；Rust 原生 CRDT 仅留作 P1/P2 候选 |
| `cache-cloudflare-docs/` | `REFERENCE_ONLY` | 缓存机制研究参考（`86`/`87`）；未写入 `55`、不实施 |
| `cache-couchdb/` | `REFERENCE_ONLY` | 文档 revision/`_changes` 研究参考；不照搬 `_rev`/复制协议（§十一） |
| `cache-debezium/` | `REJECTED` | PG CDC/logical decoding 研究；§十一明确「当前不引入」（`87` §6.3、`88` #18） |
| `cache-dragonfly/` | `REFERENCE_ONLY` | Redis 兼容 L2 候选研究；许可非 OSI、资源假设需谨慎；不实施 |
| `cache-github-docs/` | `REFERENCE_ONLY` | ETag/`If-None-Match`/304 研究参考；未形成现行契约 |
| `cache-golang-sync/` | `REFERENCE_ONLY` | Singleflight 参考（#38）；未引入依赖 |
| `cache-lru-rs/` | `REFERENCE_ONLY` | 极简 LRU 候选对比（`88` #6）；未引入 |
| `cache-materialize/` | `REJECTED` | 增量视图维护研究；§十一明确「不引入」（`87` §7、`88` #16） |
| `cache-microsoft-api-guidelines/` | `REFERENCE_ONLY` | API 条件请求/ETag 计算研究参考（`87` §5/§10、`88` #1/#9）；未写入 `55` |
| `cache-mini-moka/` | `REFERENCE_ONLY` | 轻量 L1 候选对比（`88` #6）；未引入 |
| `cache-moka/` | `REFERENCE_ONLY` | Rust L1 候选参考（#38）；未引入依赖 |
| `cache-postgres/` | `REFERENCE_ONLY` | Trigger + LISTEN/NOTIFY 研究参考（#39）；非持久队列未采用 |
| `cache-quick-cache/` | `REFERENCE_ONLY` | 并发缓存候选对比；TTL/事件未实现、MSRV 需核对；未引入 |
| `cache-redis/` | `REFERENCE_ONLY` | client-side caching/tracking 研究参考（#40）；Redis 仅 P1/P2 可选、不承载登录态（`55` D-04/D-23） |
| `cache-rfcs/` | `REFERENCE_ONLY` | RFC 9110/9111 条件请求/HTTP 缓存语义研究参考；未形成现行契约 |
| `cache-valkey/` | `REFERENCE_ONLY` | Redis 兼容 L2 候选研究（#40）；未引入 |
| `cache-varnish/` | `REFERENCE_ONLY` | 前置响应缓存/purge 机制研究参考；未引入 |
| `calibre-web/` | `REFERENCE_ONLY` | Kobo Sync 认证流程、WebDAV 进度同步参考（`29`/`32`）；未采用实现 |
| `clean-axum/` | `REFERENCE_ONLY` | 基座参考（`83`）：薄 AppState/初始化集中；Workspace/Clean Architecture/SeaORM/prefork 明确不采用 |
| `client/` | `REFERENCE_ONLY` | 前端 API SDK/openapi-fetch 参考；Web 可选，未采用 |
| `cops/` | `REFERENCE_ONLY` | OPDS 服务器 PHP 参考；仅对比 |
| `css/` | `REFERENCE_ONLY` | CSS/响应式布局参考；Web 可选，未采用 |
| `data-reuse-rfcs/` | `REFERENCE_ONLY` | RFC 9530/6902/7396/6578 研究参考（`87` §19）；未写入 `55` |
| `drift/` | `ADOPTED` | 客户端本地 SQLite 访问采用 Drift（`drift_flutter` + `drift`，`55` D-58）；本地库为可重建缓存 |
| `filebrowser/` | `REFERENCE_ONLY` | TUS 断点上传/单二进制参考；P0 上传走 S3 `inbox/`（`55` D-38/D-50），不采用 TUS 为 P0 契约 |
| `icu4x/` | `DEFERRED` | `icu_normalizer` 是否引入留待 PoC（`55` D-37）；当前 `nfc-v1` 不重写 |
| `immich-mobile/` | `REFERENCE_ONLY` | 仅依赖/架构事实参考（Drift 在生产 Flutter 的使用；AGPL 不复制代码）；项目本身未采用 |
| `iso/` | `ADOPTED` | EPUB 3 / OPDS 2 / W3C Web Annotation 标准依据（`34`/`07`/`41`/`25`）；IIIF 仅参考、未采用 |
| `kasbuunk-monolith/` | `REFERENCE_ONLY` | 基座参考（`83`）：单 crate 组合根/单 Repo 结构体；不采用 RON 配置/多 transport |
| `Kavita/` | `HISTORICAL` | 早期不完整快照（UNPINNED，`83` 未作为证据）；当前固定版本行为参考为 `kavita-upstream/` |
| `kavita-upstream/` | `ADOPTED` | `55` D-57 采用 `SecurityStamp` 思路（`token_version`/`is_active` 每请求 PK 校验；GPL 仅行为参考，不复制代码） |
| `komga/` | `REFERENCE_ONLY` | 领域模型/双重哈希/Metadata Lock/OPDS 参考；Session 认证已排除（`55` D-04）；旧快照 UNPINNED |
| `koreader-sync-server/` | `ADOPTED` | KOReader 兼容路由与阶梯哈希行为（`55` D-14/D-15；P1/P2，不复制实现） |
| `kotlin-toolkit/` | `REFERENCE_ONLY` | Android/Readium Locator 参考；客户端路线为 Flutter + pdfrx（D-43），未采用 |
| `md/` | `REFERENCE_ONLY` | 实际 README 为 glynnbird/md（Node.js + PouchDB 离线 Markdown 编辑器）；`53` §44 记「PouchDB 离线应用参考」；未发现现行采用决策 |
| `modular-monolith-reference/` | `REFERENCE_ONLY` | 基座参考（`83`）：contracts/公开接口协作、架构测试思想；不采用 Workspace/outbox/RabbitMQ |
| `news-ui/` | `REFERENCE_ONLY` | 生产 UI/SSE/SWR 参考；Web 可选，未采用 |
| `NoteSelf.github.io/` | `REFERENCE_ONLY` | 离线笔记 PWA 参考；未采用 |
| `pdfjs/` | `ADOPTED` | Web PDF 使用 PDF.js + Range（`55` D-12 / `03`）；D-56 坐标一致性探针依据 |
| `pdfjs-express/` | `REFERENCE_ONLY` | 商业 PDF.js 封装参考；未采用 |
| `pdfjs-express-viewer-angular-sample/` | `REFERENCE_ONLY` | Angular 集成示例参考；未采用 |
| `pdfjs-express-viewer-blazor-sample/` | `REFERENCE_ONLY` | Blazor 集成示例参考；未采用 |
| `pdfjs-express-viewer-svelte-sample/` | `REFERENCE_ONLY` | Svelte 集成示例参考；未采用 |
| `pdfjs-express-viewer-vue-sample/` | `REFERENCE_ONLY` | Vue 集成示例参考；未采用 |
| `pdfrx/` | `ADOPTED` | `55` D-43：Windows P0 客户端采用 Flutter + pdfrx + PDFium；D-56 坐标契约参考 |
| `pgroonga/` | `ADOPTED` | `55` D-32/D-37：可选 PG 插件（用户自装后 `pgroonga_full`）；默认 `native`，非强制依赖 |
| `polar-bookshelf/` | `REFERENCE_ONLY` | PDF + 标注管理参考；复杂批注 P1/P2，未采用 |
| `r2-streamer-js/` | `REFERENCE_ONLY` | 解析器链/Publication Server 参考；未采用其实现 |
| `react-complex-tree/` | `REFERENCE_ONLY` | 书架侧边栏树组件参考；Web 可选，未采用 |
| `react-ui/` | `REFERENCE_ONLY` | Design Tokens 参考；未采用 |
| `readium/` | `ADOPTED` | Readium Architecture/Locator/Positions/WebPub Manifest 规范模型采用（`55` D-16/D-17、`03`）；不采用完整服务实现 |
| `readium-js-viewer/` | `REFERENCE_ONLY` | TypeScript EPUB 渲染引擎参考；客户端路线 Flutter + pdfrx（D-43），未采用 |
| `realworld-axum-sqlx/` | `REFERENCE_ONLY` | 基座参考（`83`）：薄 AppState/启动迁移/DB 约束错误映射；仅借鉴模式，不采用整个项目 |
| `realworld-go/` | `REFERENCE_ONLY` | 基座参考（`83`）：路由/中间件集中装配、错误分层、request_id；仅借鉴模式 |
| `shopping-list-vanillajs-pouchdb/` | `REFERENCE_ONLY` | 离线优先示例参考；P0 无离线 outbox（`55` D-49），未采用 |
| `smoke-tests/` | `REFERENCE_ONLY` | 测试策略参考；未采用 |
| `stump/` | `REFERENCE_ONLY` | 基座参考（`83`）：启动失败退出/关闭清理/压缩白名单；多 crate/SeaORM/apalis/多套错误不采用 |
| `swift-toolkit/` | `REFERENCE_ONLY` | iOS/Readium Parser 参考；客户端路线 Flutter + pdfrx，未采用 |
| `sync-electric/` | `REJECTED` | §十二明确「不引入」；仅读路径/运维成本对照（P0 无离线同步，D-49） |
| `sync-powersync-dart/` | `REJECTED` | §十二明确「不引入，仅工程量对照」；需配套 PowerSync Service |
| `sync-powersync-service/` | `REJECTED` | §十二明确「不引入」；仅说明成熟同步成本 |
| `sync-watermelondb/` | `REJECTED` | §十二明确「不引入」；仅参考同步原语（非 Flutter） |
| `task-list.rs/` | `REFERENCE_ONLY` | 基座参考（`83`）：RFC 7807/组合根/ExitCode；4-crate Workspace/Ports trait 覆盖不采用 |
| `tauri/` | `REFERENCE_ONLY` | ACL/scope 参考；桌面客户端路线为 Flutter + pdfrx（D-43），Tauri 仅桌面备选（`90` §3.1），未采用 |
| `thorium-reader/` | `REFERENCE_ONLY` | 桌面阅读器参考；未采用 |
| `ui/` | `REFERENCE_ONLY` | shadcn/ui 参考；Web 可选，未采用 |
| `validate-web-annotation/` | `REFERENCE_ONLY` | W3C Web Annotation 校验工具参考；完整标注模型为 P1/P2（D-44/D-49），未采用 |
| `workbox/` | `REFERENCE_ONLY` | PWA Service Worker 离线策略参考；Web 可选，未采用 |
| `workspace/` | `HISTORICAL` | 旧不完整快照（UNPINNED），以根目录新 clone 完整版为准；相关旧结构 `06` 已为历史 |
| `xournalpp/` | `REFERENCE_ONLY` | 手写标注/PDF 标注参考；手写与复杂批注 P1/P2，未采用 |
| `zino/` | `REFERENCE_ONLY` | 基座参考（`83`）：存储能力边界思想；Cluster 框架/opendal 多后端不采用 |
| `zotero-reader/` | `REFERENCE_ONLY` | 标注位置模型参考（`{pageIndex, rects[]}` 影响 D-56 共识）；AGPL 仅模型参考、不复制代码；非整项目 ADOPTED |

使用要求：新引用一个参考项目时，在对应主题文档的修订记录里写清「借鉴什么 / 禁抄什么 / 为何不直接用整个项目 / 版本或 commit」；大规模引用或新增目录同步到本索引并注明版本。

**许可证**：参考项目不等于可以直接复制代码；借鉴设计思想、参考数据结构、参考协议行为与复制源代码不同。许可证不合适时只能在合法范围内参考行为与设计，不得直接复制代码。

### 重要技术选型的轻量调查记录模板

用于数据库/存储/同步/搜索/缓存/认证等**重要技术选型**；简单局部功能不要求为每个小任务创建完整记录。没有证据时不要编造项目特性或维护情况（完整调查规则见 `blueprints/00-总览/77` §2.2）。

```text
项目：
官方地址：
固定版本：
许可证：
维护状态：
解决的问题：
值得参考的设计：
不采用的设计：
与云阁的差异：
最终结论：ADOPTED / REFERENCE_ONLY / REJECTED / DEFERRED（历史材料标 HISTORICAL，不作现行候选）
对应的云阁决策文档：
```

---

## 目录大小

| 大小 | 目录 |
|------|------|
| >100MB | `ui/` (105M)、`stump/` (111M)；`readium/`、`news-ui/` 等注意体积 |
| 50-100MB | `css/`, `iso/`, `news-ui/`, `readium/` |
| 10-50MB | `api/`, `react-ui/`, `smoke-tests/` |
| 1-10MB | `client/`, `thorium-reader/`, `xournalpp/`, `komga/`, `swift-toolkit/`, `react-complex-tree/`, `workspace/`, `shopping-list-vanillajs-pouchdb/`, `NoteSelf.github.io/` |
| <1MB | 其余目录 |

> 总计约 618MB（2026-12-29 实测；§十 8 个评审回应部分同步目录合计 < 1MB，未计入）。2026-12-30 新增 §十一 15 个 `cache-*` 部分同步目录合计约 10MB（含少量浅克隆 `.git`），同样未计入 618MB；§十二 7 个数据复用/同步研究部分同步目录合计约数 MB（含浅克隆元数据/少量 `.git`），同样未计入。多数为旧快照，只有部分模式已提取到 `reference-code/`；保留便于追溯完整源码，重建方式见下。

---

## 使用方式

```
你需要实现 EPUB 解析
    → 看 blueprints/60-内容处理与导入/34-EPUB处理实现.md 了解设计
    → 看 reference-code/readium_streamer_parser.rs 了解实现模式
    → 看 projects/swift-toolkit/ 了解 Readium 的行业级实现
```

三个层级：**蓝图**（设计）→ **reference-code**（模式）→ **projects**（行业实现）。

---

## 删除后如何重建 / 从源站获取

> **现状结论**：本索引**不能完整无损地重建全部旧快照**。
> - 本目录共 76 个目录（原有 54 个 + 2026-12-30 缓存研究 15 个 `cache-*` + 数据复用/同步研究 7 个（`cache-mini-moka` / `cache-quick-cache` / `sync-*`×4 / `data-reuse-rfcs`），均已登记；4 个 `pdfjs-express-viewer-*-sample` 已单列）；索引另含 1 行提取代码记录。
> - 其中 8 个带 `.git` 且可锁定到具体 commit；8 个为 2026-12-29 评审回应新增的**固定版本部分同步**（见 §十）；15 个为 2026-12-30 缓存研究新增的**固定版本部分同步**（见 §十一）；7 个为 2026-12-30 数据复用/同步研究新增的**固定版本部分同步**（见 §十二）；其余旧快照为早期无 `.git` 快照，**没有记录 commit/tag**，版本状态标记 `UNPINNED`；采用状态按上方逐项目清单（多数为 `REFERENCE_ONLY`，`Kavita`/`workspace` 为 `HISTORICAL`），不得当作当前上游实现，且有 14 行索引（13 个项目目录 + 1 行提取代码）没有上游 URL。
> - `reference/joplin/`、`reference/seacher/`、`reference/tantivy-lizi/` 是独立顶层目录，不在本索引内（分别见 `57`/`58`/`53`；其中 `joplin` 为 commit `58fbd837cac2f9ea8fb9a1edbcb7f0f5b0d3d6aa` 的本地克隆）。

### 可精确重建的 8 个项目（URL + commit 已锁定）

```bash
git clone https://github.com/kigawas/clean-axum.git                reference/projects/clean-axum
# 然后 git -C reference/projects/clean-axum checkout 5c3e9c66bfeeb00fa8cd13b79e9e56b4ea9ebf16
```

| 目录 | 上游 | commit |
| :-- | :-- | :-- |
| `realworld-axum-sqlx/` | https://github.com/launchbadge/realworld-axum-sqlx | `f1b25654773228297e35c292f357d33b7121a101` |
| `clean-axum/` | https://github.com/kigawas/clean-axum | `5c3e9c66bfeeb00fa8cd13b79e9e56b4ea9ebf16` |
| `task-list.rs/` | https://github.com/microsoft/task-list.rs | `d76d28b16dec88f5df91eb756b49acdcb827ccd8` |
| `stump/` | https://github.com/stumpapp/stump | `5e0d290efc60504e6c5f76d68713e601b1739fda` |
| `zino/` | https://github.com/zino-rs/zino | `ed4357b80ffba5a4672bcc3350efcc6952d175b9` |
| `kasbuunk-monolith/` | https://github.com/kasbuunk/monolith | `363d67bc55cc2d398486494cf818322037af5612` |
| `modular-monolith-reference/` | https://github.com/m-jovanovic/modular-monolith | `102598a9089d4257f92c6fbaa00fe497f0ede4ba` |
| `realworld-go/` | https://github.com/AngusGMorrison/realworld-go | `1db7b98643519a261f179eb27aedb7e0a12f640e` |

恢复命令模板：

```bash
git clone <上游URL> reference/projects/<目录>
git -C reference/projects/<目录> checkout <commit>
```

### 无 `.git` 的旧快照（只能从源站取最新，可能漂移）

- 有上游 URL 的（如 `Kavita`、`komga`、`calibre-web`、`filebrowser`、`readium`、`tauri`、`ui`、`workbox` 等）：按对应行的 GitHub 链接重新 `git clone`；但**无法保证恢复当年的版本**，只能取当前上游。
- 索引中无 URL 的 14 行：`shopping-list-vanillajs-pouchdb`、`annotator-pouchdb`、`validate-web-annotation`、`react-complex-tree`、`css`、`api`、`client`、`workspace`、`smoke-tests`、`iso`、`cops`、`workbox`、`NoteSelf.github.io`（以上 13 个目录）+ `tus_upload_embed_search.rs`（提取代码行）。重建前需从本地目录/历史记录确认来源；不要把猜测的仓库当成已核验来源。
- **提取代码可独立溯源**：`reference-code/*.rs` 头注释记录了来源仓库与源码路径，即使 `reference/projects/` 删除，仍可依据 `reference-code/` 与 `blueprints/95-参考与研究/83` 定位参考来源；但旧快照中的完整代码需重新 clone 源站。

### 2026-12-30 数据复用/同步研究的部分同步目录（7 个，固定版本，§十二）

- 每个目录的上游 URL 与固定 commit 均记录在 §十二；可按 `git clone <URL>` + `git checkout <commit>` 重建，或按 `raw.githubusercontent.com/<owner>/<repo>/<commit>/<path>` 重新抓取本地同步文件（RFC 从 rfc-editor.org 获取）。
- 这些目录为浅克隆/部分同步或最小文件集；`sync-electric` 的 README/package 因网络超时以同 commit raw 抓取补充；其余未落盘文件未同步，不代表完整源码。

### 2026-12-30 缓存研究的部分同步目录（15 个，固定版本，§十一）

- 每个目录的上游 URL 与固定 commit/tag 均已记录在 §十一；可按 `git clone <URL>` + `git checkout <commit>` 重建，或按 `raw.githubusercontent.com/<owner>/<repo>/<commit>/<path>` 重新抓取本地同步文件（RFC 从 rfc-editor.org 获取）。
- 这些目录多数是 `--depth 1 --filter=blob:none` 的部分同步或仅含最小文件集；未落盘文件仅线上核对（见 `86` §9），重建后请以 `86` 的取证记录为准。
