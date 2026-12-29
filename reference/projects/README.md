# 参考项目索引

> **定位**：本目录存放从 GitHub 克隆的行业标杆项目，为云阁 Yunge 的设计提供参考。
>
> **溯源蓝图**：[`blueprints/95-参考与研究/53-技术吸收与溯源指南.md`](../../blueprints/95-参考与研究/53-技术吸收与溯源指南.md) — 各项目的技术闪光点和吸收方式。
> **基座调研**：[`blueprints/95-参考与研究/81-架构参考项目调研与云阁基座方案验证.md`](../../blueprints/95-参考与研究/81-架构参考项目调研与云阁基座方案验证.md)（初版）・[`83-基座参考项目复核与调整建议.md`](../../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md)（2026-12-29 复核，含源码行号证据）。
> **已提取代码**：[`reference-code/README.md`](../reference-code/README.md) — 关键设计模式已提取为独立 Rust/TS 参考代码。
>
> **更新日期**：2026-12-29（新增基座调研项目条目与 13 个 reference-code 模式；补充重建/锁定版本说明）
>
> **⚠️ 提取状态说明**：2026-12-29 新 clone 的 `realworld-axum-sqlx`、`clean-axum`、`task-list.rs`、`stump` 已完成源码复核（见 `blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md`），并已提取基座模式到 `reference-code/`；同时补齐既有 `realworld-go`、`modular-monolith-reference`、`kasbuunk-monolith`、`zino` 的参考模式，加上基座启动骨架整合 `base_skeleton.rs`，共 13 个（见 `reference-code/README.md` §基座模式 #23-35）。
>
> **AI 查找方式**：先看下方「按问题找项目」表定位分类，再查对应行；不要全读 46 个目录。提取模式先查 `../reference-code/README.md`；不采用原因/证据看 `../../blueprints/95-参考与研究/83`。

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
| 删除后重建/锁定 commit | 下方「删除后如何重建 / 从源站获取」 |

---

## 项目分类索引

### 一、全书库系统（主要竞品对标）

| 目录 | 来源 | 吸收内容 | 对应蓝图 |
|------|------|---------|---------|
| `komga/` | [gotson/komga](https://github.com/gotson/komga) (Kotlin) | 领域模型 (Book/Series/R2Locator)、双重哈希、Metadata Lock、OPDS、Session 认证 | `04`, `12`, `15`, `20`, `23` |
| `Kavita/` | [Kareadita/Kavita](https://github.com/Kareadita/Kavita) (C#) | AgeRestriction 分级、库级权限、SignalR 实时事件 | `04`, `15`, `55`（不采用事件总线，见 D-19） |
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
| `pdfjs-express-viewer-angular-sample/` | [pdfjs-express/pdfjs-express-viewer-angular-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-angular-sample) | Angular 集成示例 | `35` |
| `pdfjs-express-viewer-blazor-sample/` | [pdfjs-express/pdfjs-express-viewer-blazor-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-blazor-sample) | Blazor 集成示例 | `35` |
| `pdfjs-express-viewer-svelte-sample/` | [pdfjs-express/pdfjs-express-viewer-svelte-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-svelte-sample) | Svelte 集成示例 | `35` |
| `pdfjs-express-viewer-vue-sample/` | [pdfjs-express/pdfjs-express-viewer-vue-sample](https://github.com/pdfjs-express/pdfjs-express-viewer-vue-sample) | Vue 集成示例 | `35` |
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

## 目录大小

| 大小 | 目录 |
|------|------|
| >100MB | `ui/` (105M)、`stump/` (111M)；`readium/`、`news-ui/` 等注意体积 |
| 50-100MB | `css/`, `iso/`, `news-ui/`, `readium/` |
| 10-50MB | `api/`, `react-ui/`, `smoke-tests/` |
| 1-10MB | `client/`, `thorium-reader/`, `xournalpp/`, `komga/`, `swift-toolkit/`, `react-complex-tree/`, `workspace/`, `shopping-list-vanillajs-pouchdb/`, `NoteSelf.github.io/` |
| <1MB | 其余目录 |

> 总计约 618MB（2026-12-29 实测）。多数为旧快照，只有部分模式已提取到 `reference-code/`；保留便于追溯完整源码，重建方式见下。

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

> **现状结论**：本索引**不能完整无损地重建全部快照**。
> - 本目录共 46 个项目目录，均已登记（4 个 `pdfjs-express-viewer-*-sample` 已单列）；索引另含 1 行提取代码记录。
> - 其中仅 8 个带 `.git` 且可锁定到具体 commit；其余为早期无 `.git` 快照，**没有记录 commit/tag**，且有 15 行索引（14 个项目目录 + 1 行提取代码）没有上游 URL。
> - `reference/joplin/`、`reference/seacher/`、`reference/tantivy-lizi/` 是独立顶层目录，不在本索引内（分别见 `57`/`58`/`53`）。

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
- 索引中无 URL 的 15 行：`shopping-list-vanillajs-pouchdb`、`annotator-pouchdb`、`validate-web-annotation`、`react-complex-tree`、`css`、`api`、`client`、`md`、`workspace`、`smoke-tests`、`iso`、`cops`、`workbox`、`NoteSelf.github.io`（以上 14 个目录）+ `tus_upload_embed_search.rs`（提取代码行）。重建前需从本地目录/历史记录确认来源；不要把猜测的仓库当成已核验来源。
- **提取代码可独立溯源**：`reference-code/*.rs` 头注释记录了来源仓库与源码路径，即使 `reference/projects/` 删除，仍可依据 `reference-code/` 与 `blueprints/95-参考与研究/83` 定位参考来源；但旧快照中的完整代码需重新 clone 源站。
