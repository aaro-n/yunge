# 参考项目索引

> **定位**：本目录存放从 GitHub 克隆的行业标杆项目，为云阁 Yunge 的设计提供参考。
>
> **溯源蓝图**：[`blueprints/95-参考与研究/53-技术吸收与溯源指南.md`](../../blueprints/95-参考与研究/53-技术吸收与溯源指南.md) — 各项目的技术闪光点和吸收方式。
> **基座调研**：[`blueprints/95-参考与研究/81-架构参考项目调研与云阁基座方案验证.md`](../../blueprints/95-参考与研究/81-架构参考项目调研与云阁基座方案验证.md)（初版）・[`83-基座参考项目复核与调整建议.md`](../../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md)（2026-12-29 复核，含源码行号证据）。
> **已提取代码**：[`reference-code/README.md`](../reference-code/README.md) — 关键设计模式已提取为独立 Rust/TS 参考代码。
>
> **更新日期**：2026-12-29（新增基座调研项目条目；新 clone 项目只做源码复核，未提取 reference-code）
>
> **⚠️ 提取状态说明**：2026-12-29 新 clone 的 `realworld-axum-sqlx`、`clean-axum`、`task-list.rs`、`stump` **尚未在 `reference-code/` 新增提取文件**，目前只有源码复核记录（见 `blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md`）。后续如需要，再按需提取为 `reference-code/*.rs`（例如 `realworld-axum-sqlx` 的 DB 约束错误映射、`task-list.rs` 的 RFC 7807 错误映射等）。

---

## 项目分类索引

### 一、全书库系统（主要竞品对标）

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `komga/` | [gotson/komga](https://github.com/gotson/komga) (Kotlin) | 领域模型 (Book/Series/R2Locator)、双重哈希、Metadata Lock、OPDS、Session 认证 | `04`, `06`, `12`, `15`, `20`, `23` |
| `Kavita/` | [Kareadita/Kavita](https://github.com/Kareadita/Kavita) (C#) | AgeRestriction 分级、库级权限、SignalR 实时事件 | `04`, `15`, `37` |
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
| `md/` | Markdown 渲染参考 | — | — |
| `news-ui/` | [dubinc/dub](https://github.com/dubinc/dub) + [Azure/fetch-event-source](https://github.com/Azure/fetch-event-source) | 生产级 UI / SSE / SWR | `18` |

### 六、PDF / EPUB 处理与上传

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `pdfjs-express/` | [pdfjs-express](https://www.pdftron.com/) | PDF 阅读器商业参考 | `21`, `35` |
| `pdfjs-express-viewer-*-sample/` | pdfjs-express 各框架示例 | Angular/Blazor/Svelte/Vue 集成 | `35` |
| `filebrowser/` | [filebrowser/filebrowser](https://github.com/filebrowser/filebrowser) (Go) | TUS 断点上传 / 单二进制部署 | `14` |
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
| `realworld-go/` | [AngusGMorrison/realworld-go](https://github.com/AngusGMorrison/realworld-go) | Go | 路由/中间件集中装配、领域错误与 HTTP 错误分离、`request_id` | `81` |
| `workspace/` | clean-axum + axum-harness + task-list-rs 旧快照 | Rust | 旧快照（保留）；以根目录新 clone 的完整版为准 | `06`（历史） |
| `tauri/` | [tauri-apps/tauri](https://github.com/tauri-apps/tauri) | Rust | Tauri ACL 模型 / API scope 控制 | `15`, `31` |
| `smoke-tests/` | Tauri 生态系统测试 | 多框架 | 测试策略参考 | `19` |

### 八、规范与标准

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `iso/` | W3C / OPDS / Readium 规范 | EPUB 3.4 + OPDS 2.0 + IIIF + Web Annotation 规范原文 | `04`, `12`, `16`, `25`, `36` |

### 九、其他辅助项目

| 目录 | 内容 | 用途 |
|------|------|------|
| `cops/` | OPDS 服务器 PHP 参考 | OPDS 实现对比 |
| `workbox/` | Service Worker 离线缓存 | PWA 离线策略 |
| `NoteSelf.github.io/` | 离线笔记 PWA | 离线标注架构 |

---

## 目录大小

| 大小 | 目录 |
|------|------|
| >100MB | `ui/` (105M)、`stump/` (111M)；`readium/`、`news-ui/` 等注意体积 |
| 50-100MB | `css/`, `iso/`, `news-ui/`, `readium/` |
| 10-50MB | `api/`, `react-ui/`, `smoke-tests/` |
| 1-10MB | `client/`, `thorium-reader/`, `xournalpp/`, `komga/`, `swift-toolkit/`, `react-complex-tree/`, `workspace/`, `shopping-list-vanillajs-pouchdb/`, `NoteSelf.github.io/` |
| <1MB | 其余 21 个 |

> 总计约 480MB。蓝图 53 指出"可安全删除"—但建议保留，参考代码已提取到 `reference-code/`。

---

## 使用方式

```
你需要实现 EPUB 解析
    → 看 blueprint/34-EPUB处理实现.md 了解设计
    → 看 reference-code/readium_streamer_parser.rs 了解实现模式
    → 看 projects/swift-toolkit/ 了解 Readium 的行业级实现
```

三个层级：**蓝图**（设计）→ **reference-code**（模式）→ **projects**（行业实现）。
