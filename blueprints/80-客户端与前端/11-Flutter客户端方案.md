# Flutter + Rust 客户端方案 — 跨平台离线 PDF 阅读器

> 🔴 **2026-12-30 拍板（跟随成熟方案，`55`）**：客户端本地数据库统一为 **SQLite + Drift**（`drift_flutter` + `drift`）：由 Drift 负责类型化 schema、迁移与查询，SQLite 仍是底层数据库；本地库是**可重建缓存**（服务端 PG 权威），P0 `schemaVersion=1`，不做离线写入队列/离线双向同步（P1/P2）。详见本文 §三“本地数据库与缓存契约”。
>
> 🔴 **2026-12-29 拍板（`55` D-43）**：Windows 客户端路线定为 **Flutter + pdfrx + PDFium 自研**，从 Phase 3 升级为**春节 P0**（先做 Windows pdfrx 探针，通过后再正式开发）。本文第五章及附录中的 Dart bigram/FTS5 离线搜索方案仍为历史候选，不构成当前实现。
>
> 🔴 **春节 MVP 客户端范围（`78` §2）**：登录、查看书库、打开/渲染/翻页 PDF、阅读进度保存恢复、基础书签 CRUD、基础文本高亮、核心数据同步。复杂批注、离线全文搜索、手写不在春节 P0。**五端推进顺序**：Windows → Android（平板+手机）→ macOS/Linux → iOS；Web 独立并行。批注参考项目与类型清单见 `70-标注与同步/25` 尾部追加节。
>
> **阶段边界（2026-12-31）**：春节 P0 客户端范围以 `78` §2/§4 为准；客户端同步按 `55` D-49/D-58（服务端权威、SQLite + Drift 仅为可重建缓存），P0 不做离线写入队列、离线双向同步、多设备冲突或 CRDT。本文 §二、§四及附录中标注 P1/P2 的离线队列、冲突处理与内容同步设计均不属于春节 P0；P0 读写语义见 §三「本地数据库与缓存契约」。
>
> **更新日期**：2026-12-31
>
> **状态**：方案文档；Flutter 客户端尚未实现。
>
> **当前搜索边界**：在线客户端提交原始查询给 Rust API；服务端按实例级三模式处理（`55` D-37/D-62：`native` 默认 / `pgroonga_full` 可选 / `external` 第三方首选 SeekStorm，需 PoC 准入；Tantivy/Groonga 历史/备选）。PG 始终是 metadata、版本与 ACL 权威；客户端显示服务端返回的语义模式。**搜索/内容包属 P1/P2，春节 P0 不实现**；MVP 不承诺离线正文搜索。
>
> **Windows pdfrx 探针要求（2026-12-29；2026-12-30 补充坐标双向一致；2026-12-31 补充加密 PDF 样本）**：评估 `pdfrx 3.9.1`（Flutter 3.50+/Dart 3.14+，Windows 需 Developer Mode + C 工具链，PDFium 自动集成），先验证中文文本选择、多行/跳页选择、旋转/裁剪、缩放坐标一致、异常文字顺序、高亮保存重开位置；并验证同一 PDF 在 PDFium 与 PDF.js 的坐标转换一致（`55` D-13 坐标契约：PDF 用户空间归一化 `rects[]`，详见 `04` §4A）；并加入一个**密码保护（加密）PDF** 样本，验证：能识别为加密文件、未提供密码时显式失败、错误密码稳定失败、不崩溃/不卡死（**不要求春节 P0 支持解密或密码管理**，只记录实际行为）。
>
> **架构决策权威**：`55` D-30 与 `60`。本文第五章及附录中的 Dart bigram/FTS5 方案仅为离线搜索历史候选，不构成当前实现或在线 token 契约。
> **客户端/PDF/批注选型演进**：Flutter 与 Compose Multiplatform / Tauri / GPUI 的对比、pdfrx+PDFium 与 flutter_pdfview / Hayro / Syncfusion / pdfx 的取舍、批注参考项目与排除项，见 `95-参考与研究/90-决策演进索引.md` §3（非 ADR）。
>
> **参考基准**：[tauri-apps/tauri](https://github.com/tauri-apps/tauri) — Tauri 是桌面端高质量备选方案。其 `ARCHITECTURE.md` 分层 IPC 设计（InvokeHandler → tauri-runtime → WRY → TAO）、`ipc/authority.rs` ACL 权限系统、`tauri-bundler` 跨平台打包、`tauri-plugin` 插件接口均为 Rust+WebView 混合架构的权威参考。见 `53-技术吸收与溯源指南.md` #46。

> ⚠️ 正文搜索尚未实现；默认 `native`（PG 原生 FTS），`pgroonga_full`/`external` 待用户自装/启用后再验收（`55` D-37）。Flutter 不直连 PG/搜索引擎、不持有其管理密钥。

## 一、客户端与搜索职责

| 场景 | 客户端行为 | 搜索处理方 |
|---|---|---|
| Web/Flutter/OPDS 在线 | 提交原始查询；不在客户端预切在线 tokens | Rust SearchService 按所选后端召回（`native` PG FTS / `pgroonga_full` / `external`），再由 PG 校验 ACL、版本和原文；语义见 `60`（P1/P2） |
| 高级搜索 | 传递 API 定义的结构化查询条件 | 由 Rust API 与所选 backend adapter 校验、转换和执行 |
| Flutter 离线正文搜索 | MVP 暂不承诺；若后续加入，独立评估本地索引和 tokenizer | 不预设必须采用 SQLite FTS5 或 bigram，也不要求与在线结果相同 |
| 元数据搜索 | 在本地缓存的书名、作者、标签等元数据上搜索 | 由本地数据库/客户端实现，具体字段按产品范围确定 |

Flutter 客户端不应持有搜索引擎管理密钥，也不应直接连接 PG/搜索引擎。

## 二、整体架构

```text
Flutter UI
  ├─ 在线搜索：raw query ──HTTPS──> Rust API
  │                                  ├─ 认证与文档权限过滤
  │                                  └─ 所选 PostgreSQL 搜索能力/第三方引擎
  ├─ 内容同步（P1/P2）：raw_text + locator + contentRevision ──> SQLite
  └─ 离线：阅读已缓存内容 + 本地元数据搜索

Rust FFI（可选）：本地 PDF/文件处理等；**不用于搜索分词**。
```

客户端内部可按 UI、状态管理、平台能力、持久化和网络同步分层。阅读器、标注面板、书库和搜索页面通过状态层访问服务，不直接访问数据库或搜索后端。FFI 不是网络搜索链路的一部分。

```text
┌──────────────────────────────────────────────────────────────┐
│ Flutter UI：书库 / PDF 阅读器 / 标注面板 / 搜索 / 设置         │
├──────────────────────────────────────────────────────────────┤
│ 状态管理：认证状态 / 文档状态 / 阅读进度 / 标注 / 同步状态     │
├──────────────────────────────────────────────────────────────┤
│ 应用服务：API client / 本地数据库 / 文件缓存（同步队列 P1/P2）        │
│   ├─ 在线搜索：raw query → HTTPS → Rust API                   │
│   ├─ 离线正文搜索：MVP 暂不承诺                               │
│   └─ Rust FFI：按需提供本地 PDF/文件/加密能力                  │
├──────────────────────────────────────────────────────────────┤
│ 本地存储：SQLite（P0：高亮/书签/进度；内容、同步游标 P1/P2）/ 文件系统 │
│ 安全存储：会话凭据及平台允许保管的设备秘密                    │
└──────────────────────────────────────────────────────────────┘
```

网络层负责 REST API 通信、超时、重试和上传下载。**P0 不做离线队列、离线双向同步或冲突处理引擎**（范围见 §三「本地数据库与缓存契约」、`55` D-49/D-58 与 `78` §4）；离线队列与冲突处理属于 P1/P2 设计（未实现）。UI 层不持有 PG/第三方搜索引擎连接信息或管理密钥。

### 2.1 本地批量写入

同步的内容量可能较大，应后台写入 SQLite 并使用事务。该建议适用于原文表，不代表必须创建 FTS5 索引。P0 统一通过 Drift 的类型化 DAO/事务访问本地库，不在各 feature 手写 SQL 映射；下方示例仅为概念示意。原文表/页内容同步属 P1/P2（P0 只缓存原始 PDF）。

```dart
Future<void> savePages(Database db, String documentId, List<PageContent> pages) async {
  await db.transaction((txn) async {
    for (final page in pages) {
      await txn.insert(
        'document_content',
        {
          'document_id': documentId,
          'page_num': page.pageNum,
          'raw_text': page.rawText,
        },
        conflictAlgorithm: ConflictAlgorithm.replace,
      );
    }
  });
}
```

## 三、建议技术栈

| 组件 | 候选 | 说明 |
|---|---|---|
| UI | Flutter stable + Material 3 | 跨平台界面 |
| 状态管理 | Riverpod | UI、账户和同步状态 |
| PDF 阅读 | **pdfrx + PDFium**（`55` D-43 已拍板） | Windows 探针先行；Syncfusion 仅商业备选（见 `03`） |
| 本地数据库 | **SQLite + Drift**（`drift_flutter` + `drift`，2026-12-30 拍板） | 高亮、书签、进度（P0）；原文、同步游标为 P1/P2 预留；本地可重建缓存；未来离线全文搜索需另行选型 |
| HTTP | `dio` | 鉴权、超时、重试、上传下载 |
| 路由 | `go_router` | 声明式路由 |
| Rust 桥接 | `flutter_rust_bridge` v2（按需） | 不为在线 tokenizer 引入 FFI |

依赖版本以实际实现时的 lockfile 和各平台验证为准。

### 建议项目结构

```text
lib/
├── app/
├── features/
│   ├── auth/
│   ├── documents/
│   ├── reader/
│   └── search/
├── services/
│   ├── api_client.dart
│   ├── local_db_service.dart
│   ├── local_search_service.dart  # 本地元数据搜索；正文离线索引待后续决策
│   └── sync_service.dart
└── models/

rust/                              # 仅在确需本地 Rust 能力时添加 FFI
```

### 客户端候选方案比较

| 维度 | React Web | Tauri/Electron | Flutter（纯 Dart） | Flutter + Rust |
|---|---|---|---|---|
| 平台覆盖 | Web | 桌面；移动端能力需核实 | 移动与桌面 | 移动与桌面 |
| 离线模式 | 受浏览器存储限制 | 可实现 | 可实现 | 可实现 |
| PDF 渲染 | PDF.js | WebView/浏览器内核 | 原生插件 | 原生插件 |
| 中文在线搜索 | 原始查询交给 Rust API | 原始查询交给 Rust API | 原始查询交给 Rust API | 原始查询交给 Rust API |
| 离线正文搜索 | MVP 暂不承诺 | MVP 暂不承诺 | MVP 暂不承诺 | MVP 暂不承诺 |
| 前端复用 | 当前 Web MVP | 可复用 React 组件 | 需使用 Dart 重写 UI | 需使用 Dart 重写 UI |
| Rust 集成 | HTTP API | Tauri IPC | 按需 FFI | `flutter_rust_bridge` |

客户端框架不改变在线搜索职责：在线请求提交原始查询到 Rust API，客户端不承担在线分词，也不直接连接数据库/搜索引擎。离线正文检索目前不在 MVP 承诺范围内。

### Flutter 侧技术栈详解

| 组件 | 选择 | 说明 |
|------|------|------|
| **框架** | Flutter stable | 版本以实际实现时的 stable 版本和平台矩阵为准 |
| **状态管理** | Riverpod | 管理认证、文档、阅读器和同步状态 |
| **PDF 渲染** | **pdfrx + PDFium**（`55` D-43 已拍板） | 六平台同一引擎；Windows 探针先行，备选见 `03` |
| **本地数据库** | **SQLite + Drift**（`drift` + `drift_flutter`） | 本地可重建缓存（服务端权威），`schemaVersion=1`；离线正文索引未纳入当前 MVP 决策 |
| **HTTP 客户端** | `dio` | 拦截器、超时、重试、上传下载 |
| **路由** | `go_router` | 声明式路由和深度链接 |
| **Rust 桥接** | `flutter_rust_bridge` v2（按需） | 仅用于确定需要的本地 Rust 能力 |
| **图标/组件** | Material 3 | Flutter 内置组件体系 |
| **安全存储** | `flutter_secure_storage` | 保存会话凭据等客户端秘密；不得存放搜索引擎管理密钥 |

### Rust 侧技术栈

| 组件 | 选择 | 说明 |
|------|------|------|
| **本地文件/PDF 处理** | 按需求选型 | 例如 `pdf-extract`；应以实测的版面、字体和平台兼容性为准 |
| **加密** | `ring` + `aes-gcm`（按需） | 仅在本地缓存加密方案确定后引入 |
| **JSON 序列化** | `serde` / `serde_json` | 与 Flutter 侧交换结构化数据 |
| **错误处理** | `anyhow` / `thiserror` | 供本地 Rust 模块使用，不替代 API 错误契约 |

在线搜索不需要把 `jieba-rs`、Tantivy 或任何搜索引擎客户端依赖放进 Flutter FFI。离线增强若将来采用 FTS5 或 Tantivy，必须作为独立决策，明确索引文本、tokenizer 版本、迁移与重建策略。

#### Rust 依赖清单示例（仅为按需模块的历史草案）

以下清单来自早期 Flutter + Rust 草案，不是当前默认搜索依赖；实际项目应删除未使用依赖并锁定经过验证的版本。

```toml
[package]
name = "pdf_reader_core"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib", "staticlib"]

[dependencies]
flutter_rust_bridge = "2"
pdf-extract = "0.12"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
ring = "0.17"
aes-gcm = "0.10"
anyhow = "1"
thiserror = "2"
# 不引入 jieba-rs（D51：Rust 侧零词典，bigram/unigram 为纯函数）
```

#### `pubspec.yaml` 依赖清单示例

以下为原方案的版本基线草图，版本号较旧，仅用于追踪原有技术栈意图；实际实现应升级到经过目标平台验证的版本并提交 lockfile。本地数据库按 2026-12-30 拍板固定为 `drift_flutter` + `drift`（移除旧的 `sqlite3` / `sqlite3_flutter_libs` 直接依赖）。

```yaml
dependencies:
  flutter:
    sdk: flutter

  flutter_riverpod: ^2.5
  riverpod_annotation: ^2.3
  pdfrx: ^3.9.1      # `55` D-43 拍板：Flutter + PDFium；Windows 需 Developer Mode + C 工具链；先跑探针
  drift: ^2.34        # 2026-12-30 拍板：类型化本地库/迁移/查询
  drift_flutter: ^0.3.1  # 提供 SQLite 原生库与打开辅助；勿用 sqflite/sqlite3_flutter_libs 双栈
  dio: ^5.4
  go_router: ^14.0
  flutter_rust_bridge: ^2.0
  path_provider: ^2.1
  flutter_secure_storage: ^9.2
  google_fonts: ^6.2
  flutter_colorpicker: ^1.1

dev_dependencies:
  flutter_test:
    sdk: flutter
  flutter_rust_bridge_codegen: ^2.0
  drift_dev: ^2.34
  build_runner: ^2.4
```

版本基线不等同于当前推荐版本；尤其 PDF SDK 的许可、平台覆盖和标注能力应在选型时重新确认。

### 本地数据库与缓存契约（P0 现行，2026-12-30 拍板）

- **权威关系**：服务端 PostgreSQL 是唯一权威；客户端 SQLite + Drift 只是**可重建缓存**，所有数据均可从服务端重新拉取恢复。
- **Schema 管理**：由 Drift 管理类型化 schema 与迁移，P0 `schemaVersion=1`；清空本地库后可重新从服务端恢复，不得依赖本地数据作为唯一来源。
- **读写语义（P0）**：

| 操作 | P0 行为 |
|---|---|
| 书库读取 | 优先服务端，允许先展示已缓存数据 |
| 阅读 PDF | 优先本地文件缓存 |
| 阅读进度更新 | 服务端成功后确认 |
| 书签/高亮新增 | 服务端成功后确认 |
| 网络断开 | 明确提示未同步，不假装成功 |
| 客户端重启 | 从本地缓存恢复展示，再与服务端对账 |
| 清空本地数据库 | 能重新从服务端恢复权威数据 |

- **明确边界**：本地缓存 ≠ 离线写入队列；P0 不做离线写入队列/完整离线双向同步/CRDT（P1/P2）。不同 feature 不各自维护一套本地数据库访问体系。

### 建议项目结构（功能模块）

```text
pdf-reader/
├── lib/
│   ├── main.dart
│   ├── app/
│   │   ├── app.dart
│   │   ├── router.dart
│   │   └── theme.dart
│   ├── features/
│   │   ├── auth/
│   │   │   ├── login_page.dart
│   │   │   ├── register_page.dart
│   │   │   └── auth_provider.dart
│   │   ├── documents/
│   │   │   ├── document_list_page.dart
│   │   │   ├── document_detail_page.dart
│   │   │   └── document_provider.dart
│   │   ├── reader/
│   │   │   ├── reader_page.dart
│   │   │   ├── highlight_panel.dart
│   │   │   ├── bookmark_panel.dart
│   │   │   └── reader_provider.dart
│   │   └── search/
│   │       ├── search_page.dart
│   │       ├── search_results_page.dart
│   │       └── search_provider.dart
│   ├── services/
│   │   ├── api_client.dart
│   │   ├── local_db_service.dart
│   │   ├── local_search_service.dart
│   │   ├── sync_service.dart
│   │   └── rust_bridge_service.dart
│   ├── models/
│   │   ├── user.dart
│   │   ├── document.dart
│   │   ├── highlight.dart
│   │   ├── bookmark.dart
│   │   └── search_result.dart
│   └── widgets/
│       ├── loading_indicator.dart
│       ├── error_widget.dart
│       └── color_picker.dart
├── rust/
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── api/
│       ├── pdf/
│       └── sync/
├── assets/
│   ├── dict/                 # 仅可选本地分词方案需要
│   └── fonts/
├── test/
├── integration_test/
├── ios/
├── android/
├── macos/
├── windows/
├── linux/
├── pubspec.yaml
├── analysis_options.yaml
└── Makefile
```

### 本地内容写入约束（P1/P2 内容同步，非 P0）

> **阶段边界（2026-12-31）**：本节针对 P1/P2 内容同步中的页文本、原文批量写入（与 §四一致）；春节 P0 只上传/缓存原始 PDF，不做页文本/原文及相关批量写入，也不使用本节的 `document_content` 示例作为 P0 要求（`55` D-27/D-44/D-50、`78` §2）。P0 的本地元数据/高亮/书签/进度缓存读写见 §三「本地数据库与缓存契约」。

内容同步可能涉及大量页文本，应在后台任务中批量写入并使用事务，避免 UI 阻塞和逐条提交。此约束适用于本地原文及元数据写入，并不意味着必须建立 FTS5 索引。

```dart
Future<void> savePages(
  Database db,
  String documentId,
  List<PageContent> pages,
) async {
  await db.transaction((txn) async {
    for (final page in pages) {
      await txn.insert(
        'document_content',
        {
          'document_id': documentId,
          'page_num': page.pageNum,
          'raw_text': page.rawText,
        },
        conflictAlgorithm: ConflictAlgorithm.replace,
      );
    }
  });
}
```

---

## 四、同步内容契约（P1/P2）

> **阶段说明**：本节为 P1/P2 内容提取/搜索数据同步设计；P0 只上传/缓存原始 PDF，不做正文提取或页文本同步（`55` D-27/D-44/D-50、`78` §2）。

内容同步至少包含文档 ID、页/章节定位、原文和 schema 版本。在线 tokenizer 的规范化文本是可选导出数据：只有选定 backend 提供稳定导出接口，或有独立且版本化的导出处理器时才发送。

```json
{
  "contentSchemaVersion": 1,
  "documentId": 101,
  "pages": [
    {
      "pageNum": 5,
      "rawText": "人工智能正在改变世界",
      "normalizedText": "人工 智能 正在 改变 世界",
      "normalizer": {
        "id": "backend-or-exporter-id",
        "version": "implementation-defined",
        "configVersion": 1,
        "language": "zh"
      }
    }
  ]
}
```

`normalizedText` 和 `normalizer` 可省略。PG `tsvector`/GIN、Meilisearch 或其他搜索服务内部倒排索引不是 SQLite 同步格式；不能导出时只同步原文。

增量同步使用服务器游标/版本，覆盖文档更新、删除、重导入和 schema 变化。客户端在事务中替换对应文档的本地页内容，并记录同步游标和内容版本；失败时可重试。具体 API 以 `41-同步API标准.md` 为准。

## 五、离线搜索候选：FTS5 + bigram（历史方案，非当前承诺）

> **状态（2026-11-18）**：以下内容记录 2026-11-16 的离线正文搜索 PoC 草案。当前 MVP 不承诺离线正文搜索，也未选定 bigram、unigram 或 FTS5。若未来将离线搜索纳入范围，须先评估产品需求、设备资源、数据范围和本地索引方案；不得把以下示例视为既定契约。

### 5.1 索引文本生成（Dart 纯函数，可与 Rust 同源）

```dart
/// 见 54 号 ADR §6.2 / §2.3.1。与 Rust 实现可共用 golden vectors 对拍（D55）。
///
/// 🔴 关键不变式（D44）：**n-gram 绝不跨 run 生成**。
///   标点/空白只是 run 边界，绝不产生 token，也绝不被跳过（跳过=位置塌陷）。
List<String> bigramTokens(String raw) {
  final s = _nfkc(raw)          // 1. NFKC：全角→半角
      .toLowerCase()             // 2. 大小写折叠
      .replaceAll(RegExp(r'\s+'), ' ');
  final out = <String>[];
  for (final run in _splitRuns(s)) {        // 3. 按【字符类别】分块
    // run.kind: cjk / latin / digit / punctuation / space
    switch (run.kind) {
      case RunKind.punctuation:
      case RunKind.space:
        continue;                            // ❗不产生 token，只做边界
      case RunKind.cjk:
        if (run.text.length == 1) { out.add(run.text); }
        else {
          for (var i = 0; i + 2 <= run.text.length; i++) {
            out.add(run.text.substring(i, i + 2));   // 重叠 bigram
          }
        }
      case RunKind.latin:
      case RunKind.digit:
        out.add(run.text);                   // 整词（PDF、2024 不切）
    }
  }
  return out;
}
```

> ⚠️ **易错点**：若把标点当成「拉丁整词」输出（`out.add('：')`），FTS5/PG 会在
> 索引时丢弃它，位置随即塌陷——这就是 D44 假命中的来源。**标点必须 `continue`，
> 且不得在 run 之间拼接字符**。

#### 5.1.1 D44 强制验收用例

| 原文 | 查询 | 期望 |
|---|---|---|
| `他说：走吧` | `说走` | ❌ 不命中 |
| `他说：走吧` | `说：走` | ✅ 命中 |
| `人工智能` | `人工` | ✅ 命中 |
| `人工 智能` | `人工智能` | ❌ 不命中（跨空格） |

> 若将来改用 **unigram**（D39 备选），标点**必须占一个位置**（sentinel token），
> 否则上表前两行必然失败。详见 `05` §2.3.1。

### 5.2 表结构

```sql
CREATE TABLE pages (
  id        INTEGER PRIMARY KEY,      -- rowid
  book_id   TEXT NOT NULL,
  locator   TEXT NOT NULL,            -- 页码或章节+块
  raw_text  TEXT NOT NULL             -- 唯一持久化的正文
);
CREATE UNIQUE INDEX pages_book_loc ON pages(book_id, locator);

-- contentless + delete：不在 FTS 表里重复保存 search_text
CREATE VIRTUAL TABLE pages_fts USING fts5(
  search_text,
  content = '',
  contentless_delete = 1,             -- 需 SQLite >= 3.43
  detail = 'full',                    -- bigram 短语必需
  tokenize = "unicode61 remove_diacritics 0"
);
```

**建索引**：`bigramTokens(raw_text).join(' ')` → `INSERT INTO pages_fts(rowid, search_text)`，写完后丢弃该串（不落盘）。

> 若改用 external content（需要 FTS5 原生 `snippet()`/`highlight()`），则必须在 `pages` 表持久保存 `search_text` 列（约 +1.5–2× 存储）。**高亮一律基于 `raw_text`**，因此 contentless 足够。

### 5.3 查询构造（关键）

```dart
/// 空格 = 段间 AND，空格内 = 短语（D28）
String buildFtsQuery(String rawQuery) {
  final groups = rawQuery
      .trim()
      .split(RegExp(r'\s+'))
      .where((g) => g.isNotEmpty);

  final phrases = <String>[];
  for (final g in groups) {
    final toks = bigramTokens(g);
    if (toks.isEmpty) continue;
    if (toks.length == 1) {
      phrases.add('"${toks.first.replaceAll('"', '""')}"');
    } else {
      // ❗整段必须是一个短语，否则退化为 AND，精度全丢
      phrases.add('"${toks.join(' ').replaceAll('"', '""')}"');
    }
  }
  return phrases.join(' AND ');
}
```

> ⚠️ **常见错误**：写成 `"人工" "工智" "智能"` —— FTS5 中这是三个独立短语做 AND，不检查相邻性与顺序，正是 bigram 假阳性的来源。必须是一整个带空格的短语字符串。

### 5.4 执行查询

```dart
Future<List<PageHit>> searchOffline(Database db, String rawQuery) async {
  final q = rawQuery.trim();
  if (q.isEmpty || q.runes.length < 2) return _searchByLike(db, q); // 单字回落

  final match = buildFtsQuery(q);
  if (match.isEmpty) return [];

  final rows = await db.rawQuery('''
    SELECT p.book_id, p.locator, p.raw_text, bm25(pages_fts) AS rank
    FROM pages_fts JOIN pages p ON p.id = pages_fts.rowid
    WHERE pages_fts MATCH ?
    ORDER BY rank ASC, p.book_id, p.locator
    LIMIT 500
  ''', [match]);

  return _aggregateByBook(rows);   // 书级聚合，每书取最佳块
}
```

- `bm25()` 返回负值，**越小越相关** → `ORDER BY rank ASC`。
- contentless 表**不能**用 `snippet()`；命中后回 `pages.raw_text`，在 Dart 中按偏移计算高亮片段。
- **单字查询**（1 个字符）：`bigramTokens` 只产出 1 个 token，无索引价值 → 回落 `LIKE '%字%'`，`LIMIT 100`，UI 标注「粗略匹配」。

### 5.5 索引生命周期

| 项 | 规定 |
|---|---|
| 范围 | 仅「已下载」+「最近阅读 N 本」；不为搜索而下载 |
| 构建 | 独立 isolate；每 200 页或 4 MB 一次批量事务；可暂停 |
| 断点续建 | `index_state(book_id, status, last_locator, normalizer_version, error)` |
| 重建触发 | `normalizer_version` 或 `offline_index_version` 变化 |
| 容量 | 默认上限 300 MB；超限按 LRU 淘汰并删 FTS 行 |
| 一致性 | 删书/退出账号 → 事务内删 `pages` + `pages_fts` + `index_state` |
| 可观测 | 记录索引页数、耗时、失败次数、DB 大小 |

### 5.6 不做的事

- ❌ 不打包 jieba / 不引入词典 / 不引入 Rust FFI 用于分词
- ❌ 不建 unigram 索引（体积翻倍，收益仅覆盖低频单字查询）
- ❌ 不做「自动 OR 降级」（会让「人工智能方向盘」错误命中）

## 六、Rust FFI 边界

在线搜索由 Flutter 网络层提交原始查询给 Rust API；SearchService 按 `55` D-30 选择默认或显式搜索模式，并向客户端返回模式标识。PG 负责正文、版本和 ACL 权威；外部候选由 PG 复核。客户端不生成在线 tokens，也不需要为在线搜索引入 Rust FFI。若未来加入离线正文搜索，其本地处理方案另行选型。

Rust FFI 仍可用于确有必要的本地文件/PDF 处理、加密或计算密集功能；SQLite 由 Dart 还是 Rust 访问可按工程需要决定，不改变搜索契约。

> 若将来采纳 54 号 ADR 的 D35（词表补全 + 同步 `word_text`），也只需消费服务端产出的 token，仍不需要客户端词典。

## 七、安全与隐私

- 服务端在搜索和内容同步时均按当前用户执行权限过滤，不能依赖客户端过滤。
- 搜索引擎管理密钥不得下发到客户端；客户端只访问 Rust API。
- 本地缓存按设备安全策略保护；退出账号、撤销设备授权或删除文档时，按策略清理本地内容。

## 八、开发阶段与验收

> **阶段说明（2026-12-31）**：本节为跨阶段开发路线；春节 P0 只执行 `78` §2 范围的基础客户端与 API 能力，内容同步（含原文入库、游标/删除/中断恢复）与正文搜索属 P1/P2（`55` D-27/D-33/D-50、`78` §2/§4），离线正文搜索为待决/后续规划。

1. （P0）搭建客户端、认证、书库列表和 PDF 阅读基础（依据 `78` §2）。
2. （P1/P2）实现受权限保护的内容同步 API，SQLite 保存原文；测试游标、删除和中断恢复。
3. （P1/P2）在线搜索通过 Rust API 发送原始查询；API 与后端负责授权和搜索分析。
4. （P0/MVP）仅实现所需的本地元数据搜索（本地缓存元数据，不属于正文搜索）；离线正文搜索另行决策后再规划索引（待决/后续规划）。

验收至少包括：
- **通用要求（P0 适用，不随搜索延期）**：认证、授权与权限过滤；用户间内容严格隔离。
- **正文搜索（P1/P2）**：在线原始查询经 Rust API 认证和权限过滤，并由选定后端返回可定位结果；正文搜索不可用/索引构建中的状态可解释。
- **离线正文搜索（待决/后续规划）**：**离线正文全文检索不属于当前 MVP 验收项**。若后续纳入，另立本地索引、断网检索、特殊字符、更新/删除/重建及设备容量验收。

## 九、备选方案：Tauri 桌面客户端

Tauri 可作为桌面端复用 React Web 的备选，移动端覆盖和 PDF 体验需另行评估。无论 Flutter 或 Tauri，在线都发送原始查询给 Rust API；离线正文搜索暂不属于 MVP，若未来纳入须另行选择本地索引方案。

---

## 附录：客户端详细实现方案（恢复原有非搜索内容）

本附录保留原方案中 PDF 阅读、标注、同步、数据模型、构建发布和路线图等仍适用的内容。搜索部分的当前边界见本文开头及 `54-搜索架构ADR与PoC.md` §15；本文件中第五章与附录 I 的 bigram/FTS5 内容仅作历史/候选技术记录。

### A. PDF 阅读器实现要点

#### A.1 渲染与文本选择

PDF 阅读器需支持分页/连续滚动、缩放、页面跳转、文本选择、加载与错误状态，以及网络 PDF 与本地缓存文件两种数据源。具体 API 以最终选定的 PDF 插件版本为准，以下仅展示 Flutter 侧结构草图：

```dart
class ReaderPage extends ConsumerStatefulWidget {
  final int documentId;

  const ReaderPage({super.key, required this.documentId});

  @override
  ConsumerState<ReaderPage> createState() => _ReaderPageState();
}

class _ReaderPageState extends ConsumerState<ReaderPage> {
  final PdfViewerController _pdfController = PdfViewerController();

  @override
  Widget build(BuildContext context) {
    final document = ref.watch(documentProvider(widget.documentId));

    return Scaffold(
      appBar: AppBar(title: Text(document.title)),
      body: Stack(
        children: [
          SfPdfViewer.network(
            document.pdfUrl,
            controller: _pdfController,
            onTextSelectionChanged: _onTextSelected,
          ),
          HighlightOverlay(
            highlights: ref.watch(highlightsProvider(widget.documentId)),
          ),
        ],
      ),
      bottomSheet: ReaderToolbar(
        onHighlight: _addHighlight,
        onBookmark: _addBookmark,
        onSearch: _openSearch,
      ),
    );
  }

  void _onTextSelected(PdfTextSelectionChangedDetails details) {
    final selectedText = details.selectedText;
    if (selectedText == null || selectedText.isEmpty) return;

    showModalBottomSheet<void>(
      context: context,
      builder: (_) => HighlightPanel(
        selectedText: selectedText,
        pageNum: _pdfController.pageNumber,
        bounds: details.globalSelectedRegion,
      ),
    );
  }

  void _addHighlight() {}
  void _addBookmark() {}
  void _openSearch() {}
}
```

> 阅读器插件的控制器、选择回调、坐标系和离线文件支持各有差异，正式实现需以锁定版本文档为准，并在 iOS、Android、桌面端分别验证。

#### A.2 标注覆盖层

标注坐标应采用稳定的页面坐标或规范化坐标保存，再根据当前页面缩放和视口变换绘制；不能假设 PDF 页面坐标等于 Flutter 屏幕坐标。覆盖层应避免拦截阅读器手势，并仅在相关标注变化时重绘。

```dart
class HighlightOverlay extends StatelessWidget {
  final List<Highlight> highlights;

  const HighlightOverlay({super.key, required this.highlights});

  @override
  Widget build(BuildContext context) {
    return IgnorePointer(
      child: CustomPaint(
        painter: HighlightPainter(highlights),
        size: Size.infinite,
      ),
    );
  }
}

class HighlightPainter extends CustomPainter {
  final List<Highlight> highlights;

  HighlightPainter(this.highlights);

  @override
  void paint(Canvas canvas, Size size) {
    for (final highlight in highlights) {
      // 页面坐标到视口坐标的变换由 reader layout/controller 提供。
      final rect = highlight.viewportRect;
      final color = Color(
        int.parse(highlight.color.replaceFirst('#', '0xFF')),
      );
      canvas.drawRect(
        rect,
        Paint()..color = color.withOpacity(0.3),
      );
    }
  }

  @override
  bool shouldRepaint(covariant HighlightPainter oldDelegate) {
    return oldDelegate.highlights != highlights;
  }
}
```

标注渲染还需处理页面旋转、裁剪框、设备像素比、不同 PDF 渲染器的页面尺寸差异、跨页文本选择和文档版本变化。标注数据的权威格式及跨端兼容要求见 `04-数据库设计.md`、`07-API接口定义.md` 和 `25-WebAnnotation验证方案.md`。

### B. Rust ↔ Flutter 本地数据模型

Rust FFI 仅为确有必要的本地处理能力服务。若项目采用桥接类型，应对跨边界数据显式定义、校验和版本演进规则；不能由模型字段推断搜索 tokenizer 或索引实现。

```rust
// rust/src/api/models.rs
#[derive(Clone, Debug)]
pub struct LocalDocument {
    pub id: i64,
    pub title: String,
    pub page_count: i32,
    pub cached_path: Option<String>,
    pub content_schema_version: i32,
}
```

```dart
class LocalDocument {
  final int id;
  final String title;
  final int pageCount;
  final String? cachedPath;
  final int contentSchemaVersion;

  const LocalDocument({
    required this.id,
    required this.title,
    required this.pageCount,
    required this.cachedPath,
    required this.contentSchemaVersion,
  });
}
```

若模型由 `flutter_rust_bridge` 生成，生成文件不应手工编辑；应通过源 Rust 类型及代码生成配置维护。

### C. 离线操作队列与同步（P1/P2 设计，非 P0）

> **阶段说明（2026-12-31）**：本节为 P1/P2 离线队列、双向同步与冲突处理设计，不是春节 P0 要求；P0 按 `55` D-49/D-58 与 `78` §4 执行（服务端权威、SQLite + Drift 仅为可重建缓存，不做离线写入队列/双向同步/CRDT）。以下内容与代码示例保留作后续设计参考，不得作为 P0 实施依据（`24` §二-B 亦为 P1/P2 设计）。

用户创建标注、书签或阅读进度时，先提交本地事务，再将操作写入持久化待同步队列。网络可用时按顺序发送；成功后记录远端 ID/版本并确认队列项，失败项保留并使用退避策略重试。队列必须跨进程重启恢复，不能只放在内存列表中。

> **约束来源**：`outbox` / `sync_state` 的表结构与 5 条不变量以 `24-同步策略对齐.md` §二-B 为准；游标 `410` 重拉与分页上限见同节 §二-B.4/§二-B.5。本节的 Dart 代码是该设计的示意实现，不是独立方案。

```dart
class SyncService {
  final ApiClient _api;
  final LocalDbService _localDb;

  SyncService(this._api, this._localDb);

  Future<void> createHighlight(HighlightInput input) async {
    final operation = await _localDb.transaction(() async {
      final localId = await _localDb.insertHighlight(input);
      return _localDb.enqueue(
        SyncOperation.createHighlight(input, localId),
      );
    });

    if (await hasNetwork()) {
      await flushQueue();
    }
  }

  Future<void> flushQueue() async {
    while (true) {
      final operation = await _localDb.firstPendingOperation();
      if (operation == null) return;

      try {
        switch (operation.type) {
          case SyncType.createHighlight:
            final remoteId = await _api.createHighlight(operation.data);
            await _localDb.markSynced(operation.id, remoteId: remoteId);
          case SyncType.updateHighlight:
            await _api.updateHighlight(operation.data);
            await _localDb.markSynced(operation.id);
          case SyncType.deleteHighlight:
            await _api.deleteHighlight(operation.data);
            await _localDb.markSynced(operation.id);
        }
      } catch (_) {
        await _localDb.recordRetry(operation.id);
        return;
      }
    }
  }

  Future<void> pullFromCloud() async {
    final cursor = await _localDb.getSyncCursor();
    final page = await _api.getUpdatesSince(cursor);

    await _localDb.transaction(() async {
      for (final update in page.items) {
        await _localDb.applyRemoteUpdate(update);
      }
      await _localDb.updateSyncCursor(page.nextCursor);
    });
  }
}
```

同步实现应遵循 `41-同步API标准.md` 和 `42-CRDT冲突解决.md`。需要考虑幂等键、重复投递、删除墓碑、服务端版本冲突、撤销操作、部分失败、游标过期和设备撤销。具体的冲突策略按数据类型确定，不能把“最后写入胜出”当成所有标注的通用规则。

### D. 构建与发布

#### D.1 本地构建步骤

```bash
# 依赖锁定后生成 Rust ↔ Dart 绑定（仅项目启用 FFI 时）
flutter_rust_bridge_codegen generate

# 获取 Dart/Flutter 依赖
flutter pub get

# Android
flutter build apk --release

# iOS
flutter build ios --release

# macOS
flutter build macos --release

# Windows
flutter build windows --release

# Linux
flutter build linux --release
```

发布构建前需检查签名、隐私清单、平台权限、许可证、崩溃上报策略、最小系统版本、应用商店要求以及第三方 PDF SDK 的许可范围。版本号和构建元数据应由统一发布流程管理。

#### D.2 包体积与性能评估

包体积不得沿用未经实际构建验证的固定估值。按平台生成 release 包后记录基线，并区分 Flutter 运行时、PDF 插件、Rust 动态/静态库、资源和字体。对可选字典或模型资源按需拆分下载；不得因历史 tokenizer 方案继续默认携带词典。

性能验收应覆盖冷启动、书库加载、PDF 首屏、翻页、缩放、长文档内存峰值；本地内容同步写入和同步队列积压恢复属 P1/P2，不在春节 P0 验收范围。离线全文索引耗时/查询延迟仅在未来决定支持离线正文搜索后，按所选本地方案补充基准。

#### D.3 CI/CD 草图

```yaml
name: Flutter Client Build

on:
  push:
    tags: ['v*']
  pull_request:

jobs:
  analyze-and-test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: subosito/flutter-action@v2
        with:
          channel: stable
      - run: flutter pub get
      - run: dart format --output=none --set-exit-if-changed .
      - run: flutter analyze
      - run: flutter test

  rust-core:
    if: ${{ hashFiles('rust/Cargo.toml') != '' }}
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cd rust && cargo test --locked
      - run: cd rust && cargo clippy --locked -- -D warnings

  flutter-desktop:
    needs: analyze-and-test
    strategy:
      matrix:
        include:
          - os: macos-latest
            platform: macos
          - os: windows-latest
            platform: windows
          - os: ubuntu-latest
            platform: linux
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: subosito/flutter-action@v2
        with:
          channel: stable
      - run: flutter pub get
      - run: flutter build ${{ matrix.platform }} --release
```

CI 草图需要按实际 Flutter/Rust 工具链、平台构建依赖和签名方式调整；iOS 与 Android 发布通常还需独立的 macOS/Android 环境及受保护的签名凭据。

### E. 开发路线图

> **阶段说明**：本表为长期规划参考，不构成 P0 范围承诺；春节 P0 客户端范围以 `78` §2 为准（在线同步，不做离线队列/冲突处理）。表中离线队列、离线编辑、冲突与撤销测试均属 P1/P2。

| 阶段 | 周期参考 | 工作内容 | 验收重点 |
|---|---:|---|---|
| 客户端基础 | 1–2 周 | Flutter 工程、认证、书库、路由、主题和 API 客户端 | 登录状态安全；错误和加载状态完整 |
| 阅读器 | 2–3 周 | PDF 渲染、翻页、缩放、页面跳转、本地缓存 | 目标平台阅读体验和文件恢复验证 |
| 标注与同步（队列/离线冲突 P1/P2） | 2–3 周 | 高亮、笔记、书签、阅读进度、本地事务与队列（队列 P1/P2） | 离线编辑、重试、冲突和撤销测试（P1/P2）；P0 仅在线同步 |
| 搜索与内容缓存（P1/P2） | 待后端选型后排期 | 在线原始查询经 Rust API 调用所选搜索后端；同步书籍正文供阅读 | 权限、索引状态、结果定位和删除一致性；离线全文搜索另行决策 |
| 稳定性与发版 | 2 周 | 多平台测试、性能优化、隐私/许可检查和打包 | 发布构建可复现，数据迁移和回滚有验证 |

工期是规划参考，不构成承诺。端到端同步、PDF 插件能力和应用商店审核可能改变排期。

### F. 风险与缓解

| 风险 | 等级 | 缓解措施 |
|---|---|---|
| `flutter_rust_bridge` 生成或跨平台链接失败 | 中 | 仅在必要时引入；锁定工具链；CI 覆盖目标平台 |
| PDF 插件的平台行为不一致 | 中 | 先做平台验证原型；准备替代插件和降级体验 |
| 大量内容同步（P1/P2）造成 UI 卡顿或数据库膨胀 | 中 | 后台任务、事务、分页同步、缓存上限和性能基准 |
| 未来离线正文索引资源过高 | 待评估 | 若决定支持离线搜索，先选型再按设备测量索引体积、耗时和容量策略 |
| 设备丢失导致缓存暴露 | 中 | 按设备安全能力保护存储；支持登出清理和远端设备撤销 |
| 离线操作与云端版本冲突（P1/P2，非 P0） | 中 | P1/P2：持久化队列、幂等处理、数据类型级冲突策略和可观测日志；P0 不做离线队列/冲突处理 |
| 跨平台发布凭据或签名泄漏 | 高 | 使用 CI 受保护环境和最小权限秘密管理，不写入仓库 |

### G. 与后端的职责划分

```text
┌──────────────────────────────────────────────────────┐
│                   Rust API / 服务端                    │
│                                                      │
│  • 用户认证、会话校验和资源授权                        │
│  • 文档元数据、上传/删除和对象存储                     │
│  • PDF/EPUB 内容提取及内容同步 API（P1/P2）                    │
│  • 在线搜索：接收原始查询、授权并适配所选后端          │
│  • 所选 PG 扩展/第三方引擎处理索引、tokenizer 和查询   │
│  • 标注权威存储；同步游标/版本/冲突处理（P1/P2 预留）              │
└──────────────────────────┬───────────────────────────┘
                           │ HTTPS / REST API
┌──────────────────────────┴───────────────────────────┐
│                    Flutter 客户端                      │
│                                                      │
│  • PDF 展示、本地缓存、阅读进度                        │
│  • 高亮/书签本地缓存（P0）；离线操作队列和同步（P1/P2）               │
│  • 在线搜索提交原始 query，不做客户端分词              │
│  • 本地元数据搜索；离线正文全文搜索未纳入 MVP            │
│  • 客户端不连接 PG/搜索引擎，不持有其管理密钥           │
└──────────────────────────────────────────────────────┘
```

### H. 标注能力路线图

#### H.1 三阶段能力

```text
Phase 1（常用文本标注）
  • 多色高亮
  • 下划线、波浪线、删除线
  • 文字笔记
  • 书签

Phase 2（手写与图形）
  • 手写/自由绘制
  • 圆形、矩形、箭头
  • 便签
  • 图章或自定义标签

Phase 3（审阅与校对）
  • 页面任意位置文字框
  • 多边形/折线
  • 文档内跳转链接
  • 遮盖/涂黑（需明确权限、导出和不可逆语义）
```

#### H.2 跨端兼容原则

| 客户端 | 创建能力 | 展示能力 | 说明 |
|---|---|---|---|
| Flutter | 按阶段逐步覆盖 | 支持服务端允许的类型 | 坐标转换与 PDF 插件能力需验证 |
| Web | MVP 优先支持文本型 | 可逐步支持所有可渲染类型 | 图形类可通过 SVG/Canvas 只读呈现 |
| OPDS/其他客户端 | 由协议能力决定 | 按 API 提供的数据降级 | 不得丢弃未知扩展字段 |

统一格式和扩展字段策略见 `04-数据库设计.md`、`07-API接口定义.md`、`25-WebAnnotation验证方案.md`。同步冲突处理见 `13-同步方案研究.md` 和 `42-CRDT冲突解决.md`（P1/P2；P0 不做同步冲突处理）。

#### H.3 标注内容与搜索

标注文本是否纳入在线搜索，应在选定 backend 后按用户权限、隐私边界和索引生命周期单独决定。若未来支持离线标注检索，也应与离线正文搜索一并评估本地实现；当前不规定 bigram、FTS5 或与在线索引共用 tokenizer。图形标注通常按页码和类型过滤，不必建立文本索引。

### I. 早期客户端 Jieba/FTS5 搜索草案（历史）

> **历史方案说明**：本附录及 2026-11-16 的 bigram/FTS5 离线方案仅为研究记录；MVP 不承诺离线正文搜索。在线模式与路由以 `55` D-30 / `60` 为准；PG 始终负责正文、版本与 ACL 权威。

早期草案曾提出服务端预先生成空格分隔的 `segmented_text`，客户端将其写入 SQLite FTS5，并在查询时通过 `jieba-rs` 处理用户查询。该方案依赖服务端内容规范化与本地 tokenizer 完全兼容，还带来词典版本、索引迁移、包体积和平台 FFI 等维护成本，因此不作为默认实现。

```text
早期路径（jieba + 词典，未采用）：
服务端 segmented_text -> SQLite FTS5 -> 客户端 jieba 分词 -> MATCH

当前职责边界（2026-11-18）：
在线 raw query -> Rust API 授权 -> 选定的 PostgreSQL 搜索能力/第三方引擎
离线正文搜索 -> MVP 暂不承诺；未来另行选型
```

> 若未来评估 FTS5 或其他离线搜索，应明确 tokenizer/normalizer、索引字段、版本标识、增量更新/删除、重建流程、包体积、数据隐私和性能基准；不默认复用本附录的 bigram 设计。

### J. Tauri 桌面备选方案补充

Tauri 2.x 可用于复用 React Web 组件的桌面应用；其 IPC 权限、插件边界和打包能力应按官方文档及实际应用权限模型验证。移动端覆盖、PDF 渲染和系统集成不能仅根据桌面能力推断。

| 维度 | Flutter + Rust | Tauri + React |
|---|---|---|
| UI 复用 | Dart UI，通常需单独实现 | 可复用部分 React Web UI |
| 移动端 | Flutter 主要优势 | 需单独验证移动端支持和插件成熟度 |
| PDF 渲染 | Flutter PDF 插件 | WebView 中的 PDF.js 或其他方案 |
| 本地能力 | 按需 FFI | Rust 命令与受控 IPC |
| 在线搜索 | 原始查询交给 Rust API | 原始查询交给 Rust API |
| 离线正文搜索 | MVP 暂不承诺 | MVP 暂不承诺 |
| 安全边界 | API 权限 + OS 安全存储 | IPC allowlist/capability + API 权限 |

```text
tauri-desktop/
├── src-tauri/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs
│   │   └── commands/
│   └── tauri.conf.json
├── src/                 # React UI，可按需求复用 Web 组件
├── package.json
└── README.md
```

选择 Tauri 时仍需为 IPC 命令配置最小权限；禁止将管理密钥打包到前端。Flutter 与 Tauri 的框架选择不会改变服务端搜索职责和原始查询契约。

### K. 方案结论

Flutter 适用于希望以一套 UI 覆盖移动端和桌面端、并优先获得本地 PDF 阅读体验的客户端阶段；Rust 桥接按本地功能需要采用，不因在线中文搜索而预先引入 tokenizer。桌面端若更重视复用 React Web 组件，可评估 Tauri，但需单独验证移动端、PDF 和 IPC 权限边界。

```text
在线：客户端原始查询 → Rust API 认证/授权 → 选定的 PG 搜索能力/第三方引擎
离线：MVP 暂不承诺正文全文检索
阅读：Flutter PDF 插件 + 本地缓存 + 标注/进度同步
```

主要权衡：Dart 与 Flutter 带来独立客户端技术栈；在线搜索依赖服务端所选后端及其可用性；离线正文搜索将带来额外索引、存储与同步成本，须单独决策。
