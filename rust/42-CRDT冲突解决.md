# CRDT 冲突解决 — automerge-rs 选型与 W3C Annotation 整合

> **定位**：`24-同步策略对齐.md` 已确立 LWW 为主、CRDT 为演进目标。本文档补完 CRDT 选型分析和与 Annotation 数据模型的整合设计。
> **参考基准**：
> - [automerge/automerge](https://github.com/automerge/automerge) `rust/automerge/src/` — 官方上游 v0.10.0（Ink & Switch），核心模块：`sync/`（同步协议）、`change.rs`（变更表示）、`op_set/` + `op_tree/`（CRDT 数据结构）、`transaction/`（事务）、`query/`（查询）、`patches/`（差异补丁）、`storage/`（存储抽象）、`columnar/`（列式编码）、`text_diff/`（文本差异）
> - [Traverse-Research/automerge-rs](https://github.com/Traverse-Research/automerge-rs) — Fork v0.5.9（⚠️ 注意：此 fork URL 与官方不同）
> - [y-crdt/y-crdt](https://github.com/y-crdt/y-crdt) — Yjs Rust 移植（备选方案）
> - [w3c/web-annotation](https://github.com/w3c/web-annotation) `model/wd/index.html` — W3C Web Annotation 数据模型（用于 Annotation-CRDT 整合）
> **设计原则**：CRDT 是 Phase 3 的增强特性，MVP 先跑通 LWW，但架构上预留 CRDT 切换空间。
> **更新日期**：2026-07-16

---

## 一、为什么需要 CRDT？

### 1.1 LWW 的局限

`24-同步策略对齐.md` 的 LWW 策略：

```
设备 A                   设备 B
  │                        │
  │ 修改高亮颜色 → yellow   │ 修改高亮颜色 → red
  │ modified: 10:01         │ modified: 10:00
  │                        │
  └──────── 同步 ──────────┘
           │
           ▼
      LWW：谁的 modified 新就用谁的
      结果：yellow（B 的 red 丢失）
```

| 场景 | LWW 行为 | 用户体验 |
|------|---------|:---:|
| 两台设备改同一高亮颜色 | 丢一个 | 😐 可接受 |
| 两台设备给同一高亮加不同笔记 | 丢一个 | 😡 不可接受 |
| 两台设备在同一页加新高亮 | 各存各的 | ✅ 正常 |
| A 删高亮、B 改高亮颜色 | 取决于时间戳 | 😡 可能误删 |

**核心问题**：LWW 在**并发修改同一字段**时一定有数据丢失。对标注场景，`body.value`（笔记）和 `tags`（标签）是容易并发冲突的字段。

### 1.2 CRDT 的承诺

CRDT 保证：**任意顺序合并，结果确定且无数据丢失**。

```
设备 A                    设备 B
  │                         │
  │ put("body.value", "好")  │ put("body.value", "棒")
  │ put("color", "yellow")  │ put("tags", ["重要"])
  │                         │
  └────────── 合并 ─────────┘
              │
              ▼
     CRDT 结果：
     body.value = "棒"（最后写入胜出，但两值都可见）
     color = "yellow"
     tags = ["重要"]
     — 没有任何数据丢失
```

---

## 二、三大 CRDT 库对比

### 2.1 概览

| 维度 | **automerge** | **yrs** | **diamond-types** |
|------|:---:|:---:|:---:|
| **Rust 版本** | 0.10.0 (Hexane) ★ | 0.21 | 0.2 |
| **成熟度** | ⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐ |
| **数据模型** | JSON-like (Map/List/Text/Counter) | Yjs 兼容 (YMap/YArray/YText) | JSON-like |
| **同步协议** | ✅ 内置 sync v1/v2 | ✅ Yjs sync protocol | ⚠️ 早期 |
| **二进制格式** | ✅ 列式压缩 | ✅ Yjs 编码 | ✅ 列式压缩 |
| **serde 集成** | ⚠️ Serialize only (AutoSerde) | ❌ 需手动 | ❌ 需手动 |
| **JS/WASM** | ✅ @automerge/automerge 2.x | ✅ yjs (原生 JS) | ❌ |
| **文件大小** | ~200KB (wasm) | ~50KB (wasm) | ~100KB (wasm) |
| **社区活跃度** | ⭐⭐⭐⭐⭐ (Ink & Switch) | ⭐⭐⭐⭐ (yjs 生态) | ⭐⭐ |
| **许可证** | MIT | MIT | MIT |

### 2.2 核心差异

| 场景 | automerge-rs | yrs |
|------|-------------|-----|
| **文本编辑** | Text 对象 + splice_text + mark | YText + Y.UndoManager 内置 |
| **JSON 存储** | 直观：Map → Key → Value | 需嵌套 YMap/YArray 包装 |
| **从 JSON 初始化** | 需逐字段 put | 需逐字段 set |
| **导出为 JSON** | AutoSerde 一行搞定 | 需递归遍历 |
| **冲突值获取** | `get_all()` 返回所有并发值 | `YMapEntryChange` 事件 |

### 2.3 选型结论

**✅ 选择 automerge**（官方 upstream v0.10.0），理由：

1. **JSON-like 数据模型** — W3C Annotation 本身就是 JSON，automerge 的 Map/List/Text 映射最自然
2. **`AutoSerde` 序列化** — 一行代码导出为 `serde_json::Value`，与现有 API 无缝衔接
3. **Ink & Switch 背书** — 作者来自 local-first 研究先驱，同步协议经过严格设计
4. **JavaScript SDK 成熟** — Flutter 端可通过 `flutter_rust_bridge` 直接调 Rust，Web 端用 WASM
5. **WASM 体积可接受** — 200KB gzipped ≈ 70KB

---

## 三、automerge-rs 核心 API

> **源码位置**：https://github.com/automerge/automerge `rust/automerge/src/`
> **版本**：0.5.9
> **关键类型**：`AutoCommit`（推荐）、`Automerge`（底层）、`Value`、`ScalarValue`

### 3.1 文档管理

```rust
use automerge::{AutoCommit, ReadDoc, Transactable, ROOT};

// === 创建文档 ===
let mut doc = AutoCommit::new();
// 每个 doc 自动分配 ActorId，用于标识变更来源

// === 构建 JSON 结构 ===
doc.put(ROOT, "title", "我的笔记")?;               // 标量
let tags = doc.put_object(ROOT, "tags", ObjType::List)?; // 列表
doc.insert(&tags, 0, "重要")?;
doc.insert(&tags, 1, "考试")?;
let body = doc.put_object(ROOT, "body", ObjType::Map)?;  // 嵌套对象
doc.put(&body, "value", "这是一条复习笔记")?;
doc.put(&body, "format", "text/plain")?;

// === 读取 ===
let (title_val, _) = doc.get(ROOT, "title")?.unwrap();
// title_val → Value::Scalar(Cow::Owned(ScalarValue::Str("我的笔记")))

// 获取所有并发值（冲突检测）
let all = doc.get_all(ROOT, "title")?;
// all.len() > 1 → 存在并发冲突

// === 序列化为 JSON ===
use automerge::AutoSerde;
let json = serde_json::to_string(&AutoSerde::from(&doc))?;
// → '{"title":"我的笔记","tags":["重要","考试"],"body":{"value":"...","format":"text/plain"}}'

// === 持久化（二进制） ===
let binary: Vec<u8> = doc.save();

// === 从二进制恢复 ===
let mut doc2 = AutoCommit::load(&binary)?;

// === 合并两个文档（CRDT 核心操作） ===
doc.merge(&mut other_doc)?;
// 合并后，所有并发修改都被保留，冲突通过内部算法解决
```

### 3.2 数据模型

```
automerge::Value
├── Object(ObjType)
│   ├── Map    → 对应 JSON Object（键值对）
│   ├── List   → 对应 JSON Array（有序列表）
│   └── Text   → 文本（支持协同编辑）
└── Scalar(ScalarValue)
    ├── Str(SmolStr)     → 字符串
    ├── Int(i64)         → 有符号整数
    ├── Uint(u64)        → 无符号整数
    ├── F64(f64)         → 浮点数
    ├── Boolean(bool)    → 布尔值
    ├── Null             → null
    ├── Bytes(Vec<u8>)   → 二进制数据
    ├── Counter(i64)     → CRDT 计数器（合并时求和）
    └── Timestamp(i64)   → 毫秒时间戳
```

### 3.3 冲突解决策略

| 类型 | 并发操作 | 合并结果 |
|------|---------|---------|
| **Map key** | A: put("color","red"), B: put("color","yellow") | LWW（最后写入胜出），通过 `get_all()` 可获取所有并发值 |
| **List 插入** | A: insert(0,"a"), B: insert(0,"b") | 两值都保留，顺序确定（按 ActorId + 操作序号） |
| **List 删除+插入** | A: delete(0), B: insert(0,"x") | 并发删除优先，插入保留 |
| **Counter** | A: incr("count",1), B: incr("count",2) | 求和 = 3 |
| **Text** | 类似 List，有专门的 `splice_text` 和 `mark` API | — |

---

## 四、与 W3C Annotation 的整合设计

### 4.1 存储映射：Annotation → automerge Document

```
W3C Annotation (JSON)              automerge Document
───────────────────────────        ────────────────────
{                                  ROOT (Map)
  "@context": "...",     ──→        ├─ "@context": "http://..."
  "type": "Annotation",  ──→        ├─ "type": "Annotation"
  "id": "urn:uuid:...",  ──→        ├─ "id": "urn:uuid:..."
  "motivation": "...",   ──→        ├─ "motivation": "highlighting"
  "created": "...",      ──→        ├─ "created": "2026-..."
  "modified": "...",     ──→        ├─ "modified": "2026-..."
  "target": {            ──→        ├─ "target" (Map)
    "source": "...",                  │  ├─ "source": "..."
    "selector": [...]                 │  ├─ "selector" (List)
  },                                  │  │  ├─ {FragmentSelector} (Map)
  "body": {              ──→          │  │  └─ {TextQuoteSelector} (Map)
    "type": "TextualBody",            │  └─ ...
    "value": "笔记内容"    ──→        ├─ "body" (Map)
  }                                   │  ├─ "type": "TextualBody"
}                                     │  └─ "value": "笔记内容"  ← 冲突热点
```

### 4.2 Rust 实现草图

```rust
// src/sync/crdt.rs (Phase 3)

use automerge::{AutoCommit, ReadDoc, Transactable, ROOT, ObjType};

/// 将 Annotation 序列化为 automerge 文档
pub fn annotation_to_doc(anno: &Annotation) -> Result<AutoCommit, AppError> {
    let mut doc = AutoCommit::new();

    // 标量字段（LWW 足够）
    doc.put(ROOT, "@context", &anno.context_str())?;
    doc.put(ROOT, "type", &anno.anno_type)?;
    doc.put(ROOT, "id", &anno.id)?;
    doc.put(ROOT, "motivation", &anno.motivation.to_string())?;
    doc.put(ROOT, "created", &anno.created)?;

    // 🟢 关键修复：W3C 规范允许多 Body（高亮+评论），故在此处映射到 Automerge 时，
    // 应创建 ObjType::List。并且由于 AnnotationBody 为 Enum，应通过模式匹配来访问，以防止并发修改 notes 时多 body 覆盖或类型不匹配 Bug。
    if let Some(body) = &anno.body {
        let body_list = doc.put_object(ROOT, "body", ObjType::List)?;
        for (i, body_item) in body.iter().enumerate() {
            match body_item {
                AnnotationBody::Textual(textual) => {
                    let body_item_obj = doc.insert_object(&body_list, i, ObjType::Map)?;
                    doc.put(&body_item_obj, "type", &textual.tb_type)?;
                    doc.put(&body_item_obj, "value", &textual.value)?;
                    if let Some(format) = &textual.format {
                        doc.put(&body_item_obj, "format", format)?;
                    }
                }
                AnnotationBody::Iri(iri) => {
                    doc.insert(&body_list, i, iri.as_str())?;
                }
            }
        }
    }

    // 冲突热点：tags（用 List，支持并发增删标签）
    if !anno.tags.is_empty() {
        let tags_list = doc.put_object(ROOT, "tags", ObjType::List)?;
        for (i, tag) in anno.tags.iter().enumerate() {
            doc.insert(&tags_list, i, tag.as_str())?;
        }
    }

    // selector 一般是只读的，用 Map 足够
    // ...（省略 target/selector 的嵌套构建）

    Ok(doc)
}

/// 从 automerge 文档恢复 Annotation
pub fn doc_to_annotation(doc: &AutoCommit) -> Result<Annotation, AppError> {
    let json = serde_json::to_value(AutoSerde::from(doc))?;
    let anno: Annotation = serde_json::from_value(json)?;
    Ok(anno)
}
```

### 4.3 同步流程

```
设备 A                    服务器（中央权威）              设备 B
  │                           │                           │
  │ 1. 本地修改 annotation     │                           │
  │    doc.put(ROOT, ...)     │                           │
  │                           │                           │
  │ 2. doc.save() → binary    │                           │
  │                           │                           │
  │ 3. POST /sync/crdt/push   │                           │
  │    body: binary bytes     │                           │
  │    ───────────────────►   │                           │
  │                           │ 4. 加载服务端 doc          │
  │                           │    server_doc.load(&data)?│
  │                           │                           │
  │                           │ 5. 合并                    │
  │                           │    doc.merge(&mut server_doc)?│
  │                           │                           │
  │                           │ 6. doc.save() → binary    │
  │                           │    持久化到 PG BYTEA      │
  │                           │                           │
  │                           │ 7. 返回当前 heads         │
  │    ◄───────────────────   │    (给 client 做增量依据) │
  │                           │                           │
  │                           │              8. GET /sync/crdt/pull?since=heads
  │                           │    ◄───────────────────   │
  │                           │                           │
  │                           │ 9. generate_sync_message  │
  │                           │    ───────────────────►   │
  │                           │                           │
  │                           │             10. receive_sync_message
  │                           │                 doc.merge(&mut delta)
```

---

## 五、冲突场景演练

### 场景 1：并发修改笔记

```
初始状态: body.value = "复习重点"

设备 A (10:01)              设备 B (10:00)
  put(body, "value",         put(body, "value",
    "考试必考")                 "要记住")
         │                        │
         └──────── 合并 ──────────┘
                  │
                  ▼
    LWW 结果：body.value = "考试必考"（A 的修改时间更新，B 的内容丢失）
    CRDT 结果：body.value = "考试必考"（LWW within CRDT）
              get_all(body, "value") → ["考试必考", "要记住"]
              **UI 策略**：
              1. **自动化合并尝试**：客户端可利用三向合并（3-way merge）算法，将两个版本与共同祖先版本进行比较，如果无冲突则自动合并文本。
              2. **用户决策**：如果自动合并失败（如修改了同一行），则弹窗展示冲突，让用户手动选择或编辑最终结果。
```

### 场景 2：并发修改标签

```
初始状态: tags = ["复习"]

设备 A                      设备 B
  insert(tags, 1, "考试")     delete(tags, 0) → 删除 "复习"
         │                        │
         └──────── 合并 ──────────┘
                  │
                  ▼
    LWW 结果：取决于谁先同步（可能丢标签或丢删除）
    CRDT 结果：tags = ["考试"]（并发删除优先，插入保留）
              但 "复习" 的删除和 "考试" 的插入都在历史中可追溯
```

### 场景 3：A 删除、B 修改

```
初始状态: annotation exists

设备 A                      设备 B
  删除 annotation             修改 body.value
         │                        │
         └──────── 合并 ──────────┘
                  │
                  ▼
    CRDT 结果：annotation 被删除（删除操作优先），
              但 body.value 的修改记录仍在 doc 历史中，
              可通过 get_at(ROOT, "body", old_heads) 找回
```

---

## 六、分阶段实施计划

### Phase 1 (MVP)：纯 LWW（`24-同步策略对齐.md` 已定义）

```
annotations 表: modified_iso TIMESTAMPTZ → LWW
sync API: ?since= 增量拉取
冲突: 无处理，后写覆盖先写
```

### Phase 2：CRDT 字段级试点

只对**已知冲突热点**用 CRDT：

| 字段 | Phase 1 (LWW) | Phase 2 (CRDT) |
|------|:---:|:---:|
| `body.value` | LWW | CRDT Map → 支持并发笔记 |
| `tags` | LWW | CRDT List → 支持并发增减 |
| `color` | LWW | LWW |
| `page_num` | LWW | LWW (不可变) |
| `selector` | LWW | LWW (不可变) |
| `target.source` | LWW | LWW (不可变) |

```sql
-- annotations 表新增列
ALTER TABLE annotations ADD COLUMN crdt_data BYTEA;
-- 仅 body.value 和 tags 存为 automerge 二进制
-- 其他字段仍然走 LWW
```

### Phase 3：全文档 CRDT（可选）

整个 `Annotation` JSON 存为一个 automerge document：

```sql
ALTER TABLE annotations ADD COLUMN crdt_doc BYTEA;
-- 完整 automerge 二进制，替代 JSONB locator_locations 等字段
-- 同步 API 切换为 CRDT push/pull 协议
```

---

## 七、与 `24-同步策略对齐.md` 的关系

> **本文档是 `24` 的演进补充，不是替代。**

| 文档 | 覆盖范围 |
|------|---------|
| `24-同步策略对齐.md` | ✅ **当前方案**：LWW 同步 API + `?since=` 增量 + `modified` 时间戳 |
| `42-CRDT冲突解决.md` | 🔮 **演进方案**：automerge-rs 选型 + Annotation 映射 + 冲突演练 |

`24` 中的 API 设计（`GET /api/v1/sync/annotations?since=`）在 Phase 1 保持不变。
Phase 3 新增 `/api/v1/sync/crdt/*` 端点，与旧 API 共存。

---

## 八、参考资源

| 资源 | 位置 |
|------|------|
| automerge-rs 源码 | https://github.com/automerge/automerge `rust/automerge/` |
| automerge 二进制格式规范 | https://automerge.org/automerge-binary-format-spec |
| local-first 理念 | https://www.inkandswitch.com/local-first/ |
| Rust API 参考 | https://github.com/automerge/automerge `lib.rs` |
| autosurgeon (serde 双向) | https://github.com/alexjg/autosurgeon |

---

## 八、automerge 版本升级备忘（v0.5.9 → v0.10.0 Hexane）

> **来源**：`53-技术吸收与溯源指南.md §40`。官方上游 [automerge/automerge](https://github.com/automerge/automerge) 已迭代至 v0.10.0，底层采用全新 **Hexane** 存储引擎，由 Ink & Switch 全职维护。

### 8.1 关键差异

| 维度 | Fork (v0.5.9) | 官方上游 (v0.10.0 Hexane) |
|------|:---:|:---:|
| **底层存储** | op_set + op_tree | Hexane（新列式编码引擎） |
| **AutoCommit API** | 稳定 | 可能有小幅变更 |
| **WASM 包** | `automerge-wasm` | `@automerge/automerge` stable |
| **文档结构** | 列式编码 (columnar/) | Hexane 重构 |
| **维护状态** | 社区 Fork | **全职团队维护** |
| **Cargo 包名** | `automerge` | `automerge`（crates.io 由官方控制） |

### 8.2 升级建议

*   **Phase 1 (MVP)**：继续使用 crates.io 上的 `automerge` 0.5.x（当前 Cargo.toml 已声明），不做 CRDT 同步
*   **Phase 2 (LWW → 字段级 CRDT)**：**升级到官方 upstream v0.10.0**，验证 `AutoCommit` API 兼容性
*   **Phase 3 (全文档 CRDT)**：基于 Hexane 的新能力，实现 W3C Annotation 的全文档 CRDT 映射

### 8.3 代码迁移要点

```rust
// v0.5.9 用法（当前代码基准）
use automerge::{AutoCommit, ReadDoc, Transactable, ROOT};
let mut doc = AutoCommit::new();
doc.put(ROOT, "title", "我的笔记")?;

// v0.10.0 迁移 (API 可能变化，需验证)
// AutoCommit 是否仍为推荐 API？
// put_object / insert 签名是否变化？
// 建议：升级前先在测试中跑通所有 automerge API 调用
```

> **行动**：Phase 2 启动时，先阅读 [automerge Changelog](https://github.com/automerge/automerge/blob/main/rust/CHANGELOG.md) 确认 API 变更范围，再迁移。
