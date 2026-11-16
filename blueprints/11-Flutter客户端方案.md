# Flutter + Rust 客户端方案 — 跨平台离线 PDF 阅读器

> **更新日期**：2026-11-16
>
> **状态**：方案文档；Flutter 客户端尚未实现。
>
> **定位**：Flutter 负责 UI 跨平台；在线搜索提交原始查询给 Rust API；离线同步 `raw_text` 后用 **Dart bigram 纯函数**建 SQLite FTS5 索引，提供与在线一致的短语检索。
>
> **⏸ 搜索部分冻结（2026-11-16）**：仍有 3 项待拍板（服务端层级、bigram vs unigram、标点编码），决策单见 `54-搜索架构ADR与PoC.md` **§14**。本文第 5 章为实现目标契约，**拍板前不写客户端索引代码**。
>
> **参考基准**：[tauri-apps/tauri](https://github.com/tauri-apps/tauri) — Tauri 是桌面端高质量备选方案。其 `ARCHITECTURE.md` 分层 IPC 设计（InvokeHandler → tauri-runtime → WRY → TAO）、`ipc/authority.rs` ACL 权限系统、`tauri-bundler` 跨平台打包、`tauri-plugin` 插件接口均为 Rust+WebView 混合架构的权威参考。见 `53-技术吸收与溯源指南.md` #46。

> **✅ 搜索分工（2026-11-16 二次修订，D51/D55）**：默认语义 = **短语/词组**（连续字符匹配）；索引格式 = **重叠 bigram**。在线由 Rust API 做 bigram 化后交给 PG `phraseto_tsquery`；离线由客户端本地 bigram 化后写入 SQLite FTS5，**可复用同一个纯函数**保证一致。
>
> **jieba 在两端都已移除**（D51）：Rust 侧不装 jieba、不用任何词典，客户端同样不需要。但客户端仍需一段约 40 行的 Dart bigram 函数。离线**不再使用 `LIKE` 作为默认**。详见 `54-搜索架构ADR与PoC.md` **D51 / D55** / §5.10 / §6 / §5.22。
>
> ⚠️ **在线可升级**：若 L1（Rust bigram + 原生 PG）召回不足，服务端可升级到 L2（PG 插件）或 L3（第三方引擎）——届时切分在 PG 进程/独立服务里，**Rust 二进制仍不含词典，客户端完全无感**。

## 一、客户端与搜索职责

| 场景 | 客户端行为 | 搜索处理方 |
|---|---|---|
| Web/Flutter/OPDS 在线 | 提交原始查询（或结构化的多框请求），**不在客户端做词级分词** | Rust API 校验权限 → bigram 化（**无 jieba**）→ PG `phraseto_tsquery` + GIN；升级 L2/L3 时只换 adapter |
| 高级搜索 | 多框输入，每框一个短语串，框间 AND | 同上；请求 `POST /api/v1/search` 结构化体 |
| Flutter 离线 | 从 `raw_text` 本地 bigram 化 → 写 FTS5 → 查询也用同一 bigram（Dart 实现可与 Rust 对拍，D55） | SQLite FTS5 `MATCH '"a b c"'` |
| 单字查询（1 个汉字） | 回落 `LIKE '%字%'`，仅扫已缓存书，`LIMIT 100` | SQLite 无索引，UI 标注「粗略匹配」 |
| 0 结果 | 不自动放宽；提供「查看部分匹配」入口 | — |

Flutter 客户端不应持有搜索引擎管理密钥，也不应直接连接 PG/搜索引擎。

## 二、整体架构

```text
Flutter UI
  ├─ 在线搜索：raw query ──HTTPS──> Rust API
  │                                  ├─ 认证与文档权限过滤
  │                                  ├─ bigram normalizer（Rust 侧同源，D55）
  │                                  └─ PG phraseto_tsquery + GIN
  │                                     （L2/L3 升级时换 adapter，客户端无感）
  ├─ 内容同步：raw_text + locator + contentRevision ──> SQLite
  ├─ 本地索引：raw_text → Dart bigram → FTS5（后台批量，断点续建）
  └─ 离线搜索：同一 bigram → FTS5 MATCH '"…"'

Rust FFI（可选）：本地 PDF/文件处理等；**不用于搜索分词**。
```

客户端内部可按 UI、状态管理、平台能力、持久化和网络同步分层。阅读器、标注面板、书库和搜索页面通过状态层访问服务，不直接访问数据库或搜索后端。FFI 不是网络搜索链路的一部分。

```text
┌──────────────────────────────────────────────────────────────┐
│ Flutter UI：书库 / PDF 阅读器 / 标注面板 / 搜索 / 设置         │
├──────────────────────────────────────────────────────────────┤
│ 状态管理：认证状态 / 文档状态 / 阅读进度 / 标注 / 同步状态     │
├──────────────────────────────────────────────────────────────┤
│ 应用服务：API client / 本地数据库 / 文件缓存 / 同步队列        │
│   ├─ 在线搜索：raw query → HTTPS → Rust API                   │
│   ├─ 离线搜索：bigram → FTS5 MATCH（短语）                     │
│   └─ Rust FFI：按需提供本地 PDF/文件/加密能力                  │
├──────────────────────────────────────────────────────────────┤
│ 本地存储：SQLite（内容、标注、书签、进度、同步游标）/ 文件系统 │
│ 安全存储：会话凭据及平台允许保管的设备秘密                    │
└──────────────────────────────────────────────────────────────┘
```

网络层负责 REST API 通信、超时、重试和上传下载；离线队列负责暂存需要同步的用户操作；冲突处理服从服务端版本与数据类型级策略。UI 层不持有 PG/第三方搜索引擎连接信息或管理密钥。

### 2.1 本地批量写入

同步的内容量可能较大，应后台写入 SQLite 并使用事务。该建议适用于原文表，不代表必须创建 FTS5 索引。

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
| PDF 阅读 | `syncfusion_flutter_pdfviewer` 或替代库 | 需验证平台覆盖、许可及标注能力 |
| 本地数据库 | `package:sqlite3` 3.x（+ `drift` 可选） | 原文、标注、书签、进度及同步游标；**FTS5 + bigram 为默认离线搜索** |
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
│   ├── local_search_service.dart  # bigram + FTS5 短语查询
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
| 离线搜索 | Web 本地缓存能力有限 | 本地数据库 | FTS5 短语 | FTS5 短语 |
| 前端复用 | 当前 Web MVP | 可复用 React 组件 | 需使用 Dart 重写 UI | 需使用 Dart 重写 UI |
| Rust 集成 | HTTP API | Tauri IPC | 按需 FFI | `flutter_rust_bridge` |

客户端框架不改变搜索职责：在线请求均提交原始查询到 Rust API；离线对已同步原文做 **bigram + FTS5 短语检索**。客户端不承担在线分词，但需要一份 Dart bigram 纯函数。

### Flutter 侧技术栈详解

| 组件 | 选择 | 说明 |
|------|------|------|
| **框架** | Flutter stable | 版本以实际实现时的 stable 版本和平台矩阵为准 |
| **状态管理** | Riverpod | 管理认证、文档、阅读器和同步状态 |
| **PDF 渲染** | `syncfusion_flutter_pdfviewer` 或替代库 | 需验证平台覆盖、许可和标注能力 |
| **本地数据库** | `package:sqlite3` 3.x + `drift` | 原文、标注、书签、进度及同步游标；离线搜索用 FTS5 + bigram |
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

以下为原方案的版本基线草图，版本号较旧，仅用于追踪原有技术栈意图；实际实现应升级到经过目标平台验证的版本并提交 lockfile。

```yaml
dependencies:
  flutter:
    sdk: flutter

  flutter_riverpod: ^2.5
  riverpod_annotation: ^2.3
  syncfusion_flutter_pdfviewer: ^25.1
  sqlite3: ^3.9        # hooks 自带含 FTS5 的 SQLite；勿用 sqflite/sqlite3_flutter_libs
  drift: ^2.18
  sqlite3_flutter_libs: ^0.5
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
  drift_dev: ^2.18
  build_runner: ^2.4
```

版本基线不等同于当前推荐版本；尤其 PDF SDK 的许可、平台覆盖和标注能力应在选型时重新确认。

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

### 本地内容写入约束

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

## 四、同步内容契约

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

## 五、离线搜索实现（FTS5 + bigram，✅ 已定）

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

在线搜索由 Flutter 网络层调用 Rust API。**搜索分词全部在 Dart 侧用纯函数完成，不需要 Rust FFI。**

Rust FFI 仍可用于确有必要的本地文件/PDF 处理、加密或计算密集功能；SQLite 由 Dart 还是 Rust 访问可按工程需要决定，不改变搜索契约。

> 若将来采纳 54 号 ADR 的 D35（词表补全 + 同步 `word_text`），也只需消费服务端产出的 token，仍不需要客户端词典。

## 七、安全与隐私

- 服务端在搜索和内容同步时均按当前用户执行权限过滤，不能依赖客户端过滤。
- 搜索引擎管理密钥不得下发到客户端；客户端只访问 Rust API。
- 本地缓存按设备安全策略保护；退出账号、撤销设备授权或删除文档时，按策略清理本地内容。

## 八、开发阶段与验收

1. 搭建客户端、认证、书库列表和 PDF 阅读基础。
2. 实现受权限保护的内容同步 API，SQLite 保存原文；测试游标、删除和中断恢复。
3. 实现 Dart `bigramTokens()` 并与 Rust 实现 golden 对拍。
4. 实现 FTS5 建索引（后台、批量、断点续建）与短语查询；单字回落 `LIKE`。
5. 在线搜索通过 Rust API 发送原始查询；高级搜索用多框结构化请求。

验收至少包括：断网时对已同步原文能做**短语**检索；2 字中文词能命中（走索引）；1 字查询受控回落；特殊字符（`C++`、`foo-bar`、引号）不报语法错误；空格分段 = 段间 AND；更新/删除/重导入/同步失败可恢复；normalizer 版本变化触发重建；用户间内容严格隔离；**同一查询在在线与离线返回的命中集合差异可解释**。

## 九、备选方案：Tauri 桌面客户端

Tauri 可作为桌面端复用 React Web 的备选，移动端覆盖和 PDF 体验需另行评估。无论 Flutter 或 Tauri，在线都发送原始查询给 Rust API，离线都用 **bigram + SQLite FTS5**；搜索分词归属不随客户端框架变化。

---

## 附录：客户端详细实现方案（恢复原有非搜索内容）

本附录保留原方案中 PDF 阅读、标注、同步、数据模型、构建发布和路线图等仍适用的内容。搜索部分以本文第四、五章为准（**短语语义 + bigram + FTS5**，2026-11-16 定稿）；附录 I 的早期方案说明保留为决策留档。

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

### C. 离线操作队列与同步

用户创建标注、书签或阅读进度时，先提交本地事务，再将操作写入持久化待同步队列。网络可用时按顺序发送；成功后记录远端 ID/版本并确认队列项，失败项保留并使用退避策略重试。队列必须跨进程重启恢复，不能只放在内存列表中。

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

性能验收应覆盖冷启动、书库加载、PDF 首屏、翻页、缩放、长文档内存峰值、本地内容同步写入、**离线 FTS5 建索引耗时与短语查询延迟**及同步队列积压恢复。测试数据需包含真实大小和不同文本语言分布。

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

| 阶段 | 周期参考 | 工作内容 | 验收重点 |
|---|---:|---|---|
| 客户端基础 | 1–2 周 | Flutter 工程、认证、书库、路由、主题和 API 客户端 | 登录状态安全；错误和加载状态完整 |
| 阅读器 | 2–3 周 | PDF 渲染、翻页、缩放、页面跳转、本地缓存 | 目标平台阅读体验和文件恢复验证 |
| 标注与同步 | 2–3 周 | 高亮、笔记、书签、阅读进度、本地事务与队列 | 离线编辑、重试、冲突和撤销测试 |
| 搜索与内容缓存 | 1–2 周 | 在线原始查询经 Rust API（bigram → PG 短语）；原文同步 + 本地 bigram → FTS5 | 两端命中集合差异可解释；删除一致性 |
| 稳定性与发版 | 2 周 | 多平台测试、性能优化、隐私/许可检查和打包 | 发布构建可复现，数据迁移和回滚有验证 |

工期是规划参考，不构成承诺。端到端同步、PDF 插件能力和应用商店审核可能改变排期。

### F. 风险与缓解

| 风险 | 等级 | 缓解措施 |
|---|---|---|
| `flutter_rust_bridge` 生成或跨平台链接失败 | 中 | 仅在必要时引入；锁定工具链；CI 覆盖目标平台 |
| PDF 插件的平台行为不一致 | 中 | 先做平台验证原型；准备替代插件和降级体验 |
| 大量内容同步造成 UI 卡顿或数据库膨胀 | 中 | 后台任务、事务、分页同步、缓存上限和性能基准 |
| FTS5 索引体积过大 | **高** | 只索引已下载/最近阅读的书；容量上限 + LRU；实测 detail/full 体积 |
| bigram 索引写入耗时（移动端） | 中 | 后台 isolate + 批量事务 + 断点续建 |
| 设备丢失导致缓存暴露 | 中 | 按设备安全能力保护存储；支持登出清理和远端设备撤销 |
| 离线操作与云端版本冲突 | 中 | 持久化队列、幂等处理、数据类型级冲突策略和可观测日志 |
| 跨平台发布凭据或签名泄漏 | 高 | 使用 CI 受保护环境和最小权限秘密管理，不写入仓库 |

### G. 与后端的职责划分

```text
┌──────────────────────────────────────────────────────┐
│                   Rust API / 服务端                    │
│                                                      │
│  • 用户认证、会话校验和资源授权                        │
│  • 文档元数据、上传/删除和对象存储                     │
│  • PDF/EPUB 内容提取及内容同步 API                    │
│  • 在线搜索：接收原始查询、授权并适配所选后端          │
│  • 所选 PG 扩展/第三方引擎处理索引、tokenizer 和查询   │
│  • 标注权威存储、同步游标、版本与冲突处理              │
└──────────────────────────┬───────────────────────────┘
                           │ HTTPS / REST API
┌──────────────────────────┴───────────────────────────┐
│                    Flutter 客户端                      │
│                                                      │
│  • PDF 展示、本地缓存、阅读进度                        │
│  • 标注/书签本地存储、离线操作队列和同步               │
│  • 在线搜索提交原始 query，不做客户端分词              │
│  • 离线搜索已同步 raw_text，Dart bigram → FTS5 短语      │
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

统一格式和扩展字段策略见 `04-数据库设计.md`、`07-API接口定义.md`、`25-WebAnnotation验证方案.md`。同步冲突处理见 `13-同步方案研究.md` 和 `42-CRDT冲突解决.md`。

#### H.3 标注内容与搜索

标注文本可在服务端按用户授权纳入在线搜索：服务端对标注文本做**同一份 bigram** 后建索引，查询用短语匹配。客户端离线对已同步并获准缓存的标注文本用同一 bigram 做 FTS5 检索（与正文同一张表或独立表均可，但 normalizer 版本必须一致）。图形标注不需要索引数据。隐私或权限受限的标注不应被导出到不受信任的搜索索引。

### I. 早期客户端 Jieba/FTS5 搜索草案（历史、非默认）

> **⚠️ 定位变更（2026-11-16）**：本节原记为「历史、非默认」。定稿后实际情况是：**FTS5 已成为默认离线检索**，但**不引入 jieba**——而是用确定性 bigram 纯函数（见本文第五章与 54 号 ADR §6）。因此下面「不得默认引入 FTS5」的结论**已不成立**，保留本节仅用于说明「jieba + 词典」那条路为何被放弃。

早期草案曾提出服务端预先生成空格分隔的 `segmented_text`，客户端将其写入 SQLite FTS5，并在查询时通过 `jieba-rs` 处理用户查询。该方案依赖服务端内容规范化与本地 tokenizer 完全兼容，还带来词典版本、索引迁移、包体积和平台 FFI 等维护成本，因此不作为默认实现。

```text
已放弃路径（jieba + 词典，成本过高）：
服务端 segmented_text -> SQLite FTS5 -> 客户端 jieba 分词 -> MATCH

当前路径（2026-11-16 定稿）：
在线 raw query -> Rust API 授权 -> bigram -> PG phraseto_tsquery
同步 raw_text -> 客户端 bigram 纯函数 -> SQLite FTS5 -> MATCH '"a b c"'
```

> **仍成立的部分**：不得引入 **jieba 或任何词典型分词器**到客户端——那会带来词典版本、索引迁移、包体积和平台 FFI 成本。
> **已被推翻的部分**：「不得默认引入 FTS5」——FTS5 + **确定性 bigram**（无词典）是当前默认方案，成本可控。
> 引入 FTS5 时必须明确的清单仍然有效：normalizer 规则、索引字段、版本标识、增量更新/删除、重建流程、包体积、数据隐私与性能基准。

### J. Tauri 桌面备选方案补充

Tauri 2.x 可用于复用 React Web 组件的桌面应用；其 IPC 权限、插件边界和打包能力应按官方文档及实际应用权限模型验证。移动端覆盖、PDF 渲染和系统集成不能仅根据桌面能力推断。

| 维度 | Flutter + Rust | Tauri + React |
|---|---|---|
| UI 复用 | Dart UI，通常需单独实现 | 可复用部分 React Web UI |
| 移动端 | Flutter 主要优势 | 需单独验证移动端支持和插件成熟度 |
| PDF 渲染 | Flutter PDF 插件 | WebView 中的 PDF.js 或其他方案 |
| 本地能力 | 按需 FFI | Rust 命令与受控 IPC |
| 在线搜索 | 原始查询交给 Rust API | 原始查询交给 Rust API |
| 离线搜索 | FTS5 + bigram 短语 | FTS5 + bigram 短语 |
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
在线：客户端原始查询 → Rust API 认证/授权 → bigram → PG phraseto_tsquery
离线：已授权同步的 raw_text → Dart bigram → FTS5 MATCH '"…"' → 书级聚合
阅读：Flutter PDF 插件 + 本地缓存 + 标注/进度同步
```

主要权衡：Dart 与 Flutter 带来独立客户端技术栈；**bigram 双端实现需 golden 对拍**；FTS5 索引在移动端占用较大（只索引已缓存书）。不需要词典、不需要 Rust FFI 用于搜索。
