# 参考项目索引

> **定位**：本目录存放从 GitHub 克隆的 37 个行业标杆项目，为云阁 Yunge 的设计提供参考。
>
> **溯源蓝图**：[`blueprints/95-参考与研究/53-技术吸收与溯源指南.md`](../../blueprints/95-参考与研究/53-技术吸收与溯源指南.md) — 各项目的技术闪光点和吸收方式。
> **已提取代码**：[`reference-code/README.md`](../reference-code/README.md) — 关键设计模式已提取为独立 Rust/TS 参考代码。
>
> **更新日期**：2026-07-17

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

| 目录 | 来源 | 语言 | 吸收内容 | 对应蓝图 |
|------|------|------|---------|---------|
| `workspace/` | clean-axum + axum-harness + task-list-rs | Rust | Ports 模式、分层架构、Outbox、幂等性 | `06`, `37`, `43`, `51` |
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
| >100MB | `ui/` (105M) — shadcn/ui 含 v4 Registry |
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
