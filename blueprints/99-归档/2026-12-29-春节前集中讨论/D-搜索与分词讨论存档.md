# 存档 D — 搜索与分词讨论的完整收敛史（2026-12-23 → 12-27）

> **性质**：历史存档。记录搜索/分词方向近一个月的完整讨论；与执行口径冲突的讨论结论一律标注"未采纳 / 待拍板"。
> **来源**：搜索技术架构基线（12-23）、追加存档一～三（Q1–Q37，DeepSeek）、补充存档四、追加存档五～六（Q38–Q47）、追加存档七（Q48–Q49，Claude 独立复核）。
> **开发者最终口径（2026-12-29 确认）**：**项目分词优先使用 PG 数据库，第三方搜索可以推迟。**
> **执行版结论**已摘入 `55-全局架构收敛决议.md`（2026-12-29 修订）与 `30-搜索/71-搜索实施决议.md` 的头部标注。

---

## 1. 执行口径（与仓库现状一致，继续生效）

| 层 | 执行口径 | 来源 |
| :-- | :-- | :-- |
| 服务端主召回 | PG 原生 FTS（`native` 默认）；用户自行安装 PGroonga 后可选全库切换（`pgroonga_full`）；`external` 推迟 | `71` S-A ~ S-E，12 月再次确认 |
| 归一化 | 仓库已有 `nfc-v1` normalizer（NFC、禁 NFKC、207 条 golden vectors），**保留，不重写** | `55` D-25、`src/search/normalizer.rs` |
| 分词位置 | 重活全在**使用者本地 CLI**（提取 → 归一化 → chunk → 语言检测）；服务端只校验和导入 | `55` D-27/D-33 |
| 内容包 | 私有 S3 不可变版本化内容包为单一导入源；PG 管 metadata/ACL/active version | `55` D-33、`72` |
| 第三方 | Tantivy / SeekStorm / Groonga 全部**推迟**，MVP 不实现 | `71` S-09 |
| 客户端离线搜索 | SQLite FTS5，Phase 2，不在春节 P0 | `71` S-B |

## 2. 讨论中确认有效、值得保留的结论

1. **AI 不接主分词**：AI 全文逐词切分有七类问题（输出成本数倍于预估：原文 100 万字若按 JSON 对象输出约 500 万 Token ≈ $3/本；模型换代漂移；漏虚词导致偏移对齐失稳；导入/查询切词不一致 0 命中；快照不可复现）。**AI 只做旁路增强**（术语/同义词/跨语言），关掉即不影响主链路。
2. **CLI 确定性分词为主**：切分规则必须"建库怎么切、查询就怎么切"（对称），才能保证召回一致。命令形态（Q37 结论）：**`yunge-cli ingest`**（一次性确定性产包，$0）与 **`yunge-cli enrich`**（可选增强：词典/统计/AI，重跑只覆盖 `suggest.tsv`/`expansions.jsonl`/manifest，**不改主包、不重提 PDF、用户高亮永不失效**）解耦。
3. **ICU4X 结论**：`icu_normalizer`（~0.1 MB，严格 NFC）价值明确；`icu_segmenter`（默认 `auto` 约 3–5 MB `.rodata`）属于"本地 CLI 可带、服务端默认不带"（服务端热路径禁跑东南亚语 LSTM，慢 60–70×）。**是否引入由 PoC 决定；现有 normalizer 不为此重写（CF-2 精神）**。
4. **PG 侧避坑清单**：单条 `tsvector` 上限 1 MB / 16,383 位置；`'simple'` 会把 `C++`/`MR-J4`/`CVE-2026-4100` 拆碎；`pg_trgm` 救不了 2 字中文；PGroonga 4.1.1 必须 `normalizers=''` 关默认 NFKC；云托管首选 `pg_bigm`；SQLite `unicode61` 停在 Unicode 6.1 且漏 `Mn/Mc`（泰语/印地语被切碎）。
5. **多语言承诺改用阈值分档**：不对"UTF-8 全语言"做等质承诺。T1 ≈ 10 种核心语言（英、简/繁中、日、韩、法德西葡意俄）进黄金回归门禁；其余按需补规则或降级为字素簇/子串兜底；**不白名单拒收**。
6. **1 字中文搜索可放宽**：2 字 CJK 必命中不能动；输 1 字优先走联想/限流，不做全局 1 字秒回（省 1 vCPU）。
7. **单书联想（`doc_suggest`）**：与主索引解耦的可选功能，PG 用 `COLLATE "C"` + 前缀区间扫描、SQLite 用 `WITHOUT ROWID` + `COLLATE BINARY`；上界用 Unicode 标量 `next_prefix_bound`（防 `U+4EBF` 尾字节 0xBF+1 非法 UTF-8）。**不是 P0**。
8. **成本数据（截至 2026-12 公开价，使用前须复核）**：DeepSeek Flash 离峰 $0.15/$0.60 每百万 Token；索引期切词若要做 AI 增强，只喂"目录+标题+候选词+摘要"（约 $0.01–$0.03/本），并强制回查正文防幻觉。

## 3. 讨论中被否决 / 未采纳的路线（防止新对话重新提起）

| 路线 | 结论 | 原因 |
| :-- | :-- | :-- |
| AI 切主倒排索引 / 每次搜索把书丢给 AI | 否决 | 输出上限（384K）、无索引的 Token 税约为检索方案 26 倍、破坏 chunk 偏移与 ACL |
| 整书 1M 上下文一次处理 | 否决 | 长文本中部召回衰减 >20%；不可增量、断网全重跑 |
| 全书全套 Token 分片传输 | 否决 | 同上 |
| `charabia`（Meilisearch 分词器） | 否决 | 默认 NFKC 破坏技术符号、繁体缺陷、中文吞吐约 5 MiB/s |
| `vaporetto`、`budouy`、LLM `tokenizers` | 否决 | 上下文切法不稳定 / 排版用途 / LLM 子词向不适用 |
| `rime-ice` 词库、`Signal-FTS5-Extension` | 否决 | GPL-3.0 / AGPL-3.0 传染 |
| 手动魔改 ICU4X 内部 `cjdict` | 否决 | 链路极重且上游格式已换代（V1→V2）；应外层叠加 |
| 独立纯文本 Git 词典仓（切主索引用） | 否决原形态 | 主索引整词 vs 查询单字会 0 命中漏召回；仅可单向喂扩展词/联想 |
| 三方互嵌 SHA 锁、`spec.lock` | 否决 | 循环依赖、假绿灯，见存档 C |
| 服务端热路径跑 LSTM / 重索引 | 否决 | 60–70× 慢查询拖垮 1 vCPU；重活全部推 CLI |
| 追加存档七的"删层方案"（服务端与离线端统一 SQLite FTS5、分词移到建库时、删 `terms.jsonl` 等 D-D1~D-D10） | **未采纳（待拍板）** | 与开发者"PG 优先"口径冲突；其提出的 P1–P12 硬错误（大小写折叠缺口、中文部首码位、行框对齐、SeekStorm 可见性矛盾等）在今后 PG 路线上逐项自查即可，不必换架构 |

## 4. 第三方搜索的进一步排查结论（留作远期选型依据）

- 独立 512 MB 节点下主流三家仍淘汰：Meilisearch（易 OOM、无法关内置分词）、Typesense（内存 2–3×）、OpenSearch/ES（JVM）。
- 可上桌仅 **SeekStorm**（Rust、Apache-2.0、`Whitespace` 分词器直吃预分词、`Mmap`；缺硬内存预算需主后端慢速导入节流）与 **Groonga HTTP / Manticore**（GPL-3.0、42 字节词元截断等）——均为**推迟项**，不进入当前开发。
- 若未来上 SeekStorm：主后端持 apikey 转发、Nginx 绑 127.0.0.1、`--force_shard_number=1`、小批推送 + 手动 commit、查询失败快速降级——细节见讨论存档，启用前重新核实版本。

## 5. 与仓库现状的衔接记录

- 仓库 12-02 已按 PG 优先落地了搜索决议（`71`/`60`/`72`/`73`），本次讨论**不改主线**，只追加两点新证据：① 用户再次口头确认"PG 优先、第三方推迟"；② ICU4X / `doc_suggest` / T1 语言分档等作为可选增强进 BACKLOG。
- `72` 的内容包契约与讨论中的 `index-package/` 形态同源；执行仍以 `72` v0.2 为准，不做字段改名。

---

## 6. 决策编号清单（讨论中形成的全部决策点，便于追溯）

### 6.1 D-A1～D-A12（Q15–Q30，ICU4X 阶段）

| 编号 | 决策 |
| :-- | :-- |
| D-A1 | 主召回 `body_tokens` 用 `icu_normalizer`（严格 NFC）+ `icu_segmenter::new_for_non_complex_scripts()` + CJK 单字/重叠 bigram（含拆片假名 WB13）；零 OOV、无词典漂移 |
| D-A2 | CLI 一次性 AI 仅限 `expanded_tokens` 旁路（术语/同义/跨语言，无偏移、可关） |
| D-A3 | 不引入 `charabia`/`vaporetto`；禁抄 AGPL-3.0 的 `Signal-FTS5-Extension`、GPL-3.0 的 `rime-ice` |
| D-A4 | 拆 `search-core` / `search-analyzer-icu4x` / 薄后端适配 + Query AST；过滤词元不单信 `is_word_like()`（绕 #8321/#8738） |
| D-A5 | 「谁连库查询，谁带同版本 analyzer」：网页不打包 WASM ICU4X；服务端与离线 SQLite 客户端共享同版本裁剪规则 |
| D-A6 | `vocab.txt`/`doc_vocab` 从必需降为可选 |
| D-A7 | PG 插件与第三方引擎选型名单不变；`SeekStorm Whitespace` 抹平其日/韩分词缺失短板 |
| D-A8 | 服务端按需可编入 ICU4X `auto`（约 3–5 MB 只读页），但主召回仍显式 `new_for_non_complex_scripts()` 且热路径限长 |
| D-A9 | 服务端性能足够时可接管 CLI 文字版 PDF 导入流水线；独立沙箱 Worker、不占 PG 连接、归档 `index-package/` 供离线端复用 |
| D-A10 | 新增单书联想 `doc_suggest`（`suggest.tsv` 共享）与主索引解耦；双源生成（`cjdict` + 统计短语） |
| D-A11 | PG `COLLATE "C"` / SQLite `COLLATE BINARY` 前缀区间扫描；上界 `next_prefix_bound` 按 Unicode 标量递增 |
| D-A12 | 保留超轻非 Rust 离线端退路（几行等价规则，不强制编译 Rust） |

### 6.2 D-B1～D-B8（Q38–Q42，帕累托阶段）

| 编号 | 决策 |
| :-- | :-- |
| D-B1 | 停止分词库横向调研，五约束下已到帕累托前沿，转入真书实测 |
| D-B2 | 分层处理 NFC/NFKC：`content_nfc`/`terms.jsonl` 死守 NFC + 符号完整；NFKC 连字/全角别名（`ﬁle`/`ＡＰＩ`）移入 `expansions.jsonl` |
| D-B3 | 严守 2 字 CJK 必命中；放宽「1 字 CJK 全局全文必秒回」（1 字走联想/限流） |
| D-B4 | 放宽服务端热路径复杂语种词界：**禁跑 LSTM**（慢 60–70×）；欧系词干在 CLI 单向写入 `expansions.jsonl` |
| D-B5 | `icu_segmenter` 从服务端默认剥离，仅留 CLI（预留 feature flag）；服务端只留 `icu_normalizer`（~0.1 MB） |
| D-B6 | `yunge-cli` 在使用者本地可接重工具；重工具只准单向写 `suggest.tsv`/`expansions.jsonl`，不得改主索引切分口径 |
| D-B7 | 预留「CLI 直出只读预构索引」进阶形态（单书 FTS5 `.db` / 已合并 Tantivy segment） |
| D-B8 | Cargo Workspace 三层切分（`search-core`/`yunge-cli`/`server`）及服务端上传校验红线（哈希/版本/大小/偏移） |

### 6.3 D-C1～D-C6（Q43–Q47，独立搜索节点阶段）

| 编号 | 决策 |
| :-- | :-- |
| D-C1 | 允许 `seekstorm_server` 作为「最少代码」独立部署候选（与自建只读 Tantivy 壳并列，均为推迟项） |
| D-C2 | 即便用 SeekStorm，`doc_suggest` 与 PDF 精确偏移高亮仍保留在主后端/PG/SQLite |
| D-C3 | 公网调用三层防线：外部防火墙 IP 白名单 + Nginx TLS + 分层 apikey（可选 mTLS）；Docker 严格绑 `127.0.0.1:8000` |
| D-C4 | 主后端调用短超时（连接 2–3s、查询 3–5s）+ 快速失败降级，不拖垮主库连接池 |
| D-C5 | 导入用主后端单并发慢速节流（20–100 条/批 + 休眠 + `include_uncommitted: false` + 批量 hard commit + 断点续传） |
| D-C6 | Nginx 与主后端显式兼容 HTTP `QUERY` 方法（加固模板 `limit_except` 会误拦） |

### 6.4 D-D1～D-D10（Q48–Q49，Claude 独立复核的"删层"方案，未采纳）

| 编号 | 建议（未采纳，与 PG 优先口径冲突，仅存档备查） |
| :-- | :-- |
| D-D1 | 切词移到建索引处执行（不预分词） |
| D-D2 | 显示层与匹配层分离，匹配层统一折叠（大小写/部首/连字/全角） |
| D-D3 | 服务端与离线端统一 SQLite FTS5，PG 仍作数据权威 |
| D-D4 | `icu_segmenter` 两端共用（不开 `auto`） |
| D-D5 | 索引包增加页边界与行框 |
| D-D6 | 批注主锚改 PDF 侧（source_sha256/page/rects/exact-prefix-suffix），删除词项映射 |
| D-D7 | 删除 `body_tokens`/`terms.jsonl`/`vocab.txt` |
| D-D8 | 联想下发到前端（内存过滤） |
| D-D9 | 服务端不接收预构二进制索引 |
| D-D10 | 单字中文查询可直接走索引 |

> 备注：D-D5（行框/页边界）与 D-D6（批注主锚以 PDF 侧为主、派生偏移可重算）两条**对 PG 路线同样有价值**，做高亮定位时参照，不改变架构。

---

## 7. Q20 自查纠偏清单（版本/命名勘误，引用前以此为准）

| 项目 | 纠正 |
| :-- | :-- |
| `language-tokenizer` | 正确名 `savannstm/language-tokenizer`（连字符），0.4.2，WTFPL |
| `daachorse` | 最新 5.1.0（2026-10-18；非 3.0.3） |
| `jieba-rs` | 0.12.1（2026-12-14），MIT |
| `vchord_bm25` | 1.3.0（PG 15–19），AGPL-3.0 |
| `paradedb pg_search` | v0.28.3（2026-12-20），AGPL-3.0 |
| `sudachi.rs` | 主仓 Cargo.toml 0.7.1-a1，README CLI 示例 0.8.2 |
| `pg_textsearch` | 1.6.1（2026-12-04），PostgreSQL License，1.5+ 支持 zhparser |
| `wangfenjin/simple` | MIT/GPL 双协议；#109 含空格偏移小坑 |
| `fts5-cjk` | `Ray0907/fts5-cjk`，MIT，已新增 unigram 选项 |
| `whoosh-compat` | `stumpylog/whoosh-compat` 0.1.0 |

---

## 8. 追加存档七（Claude 独立复核）的 P1～P12 硬错误清单

> 这些是**逐项自查清单**，不是换架构的理由；PG 路线上同样要逐条堵。

| # | 级别 | 问题 | 自查方向 |
| :-- | :-- | :-- | :-- |
| P1 | 阻断 | 匹配层缺大小写折叠（PGroonga `normalizers=''` 只原值匹配、`Whitespace` 不折叠大小写） | 显示层与匹配层分离，匹配层统一折叠 |
| P2 | 阻断 | 中文 PDF 抽取混入康熙部首（`⽤` U+2F64 等），NFC 不变、NFKC 才转 | 匹配层对部首/连字/全角做兼容映射，`content_nfc` 不动 |
| P3 | 阻断 | 建库与查询不对称（CLI `icu_segmenter` vs 服务端"几十行纯规则"不一致） | 两端调用同一套切词函数 |
| P4 | 阻断 | 搜索命中无法映射到 PDF 页面坐标（清洗重排后的文本对不上 PDF.js 文本层） | 索引包记页码/行框（bbox + 字节区间） |
| P5 | 高 | 批注锚在派生数据上；幂等键缺提取版本 | manifest 增加 `extraction_version` |
| P6 | 高 | SeekStorm "导完才可见" 与中途 commit 矛盾 | 由主后端按"已就绪版本"在召回阶段过滤 |
| P7 | 中 | Nginx 模板混入 Markdown 链接语法 | `proxy_pass http://127.0.0.1:8000;` |
| P8 | 中 | 扩展词示例未切分（整词查单字永远 0 命中） | 扩展词存原文，导入时经切词器处理 |
| P9 | 中 | 接收用户电脑生成的二进制索引 = 不可信输入 | 服务端只接收文本包，自己建索引 |
| P10 | 中 | 按 PDF 哈希跨用户共享内容缺信任机制 | 跨用户共享前需另有验证 |
| P11 | 中 | 跨语言搜索在默认路径没有实现 | V1 可选 AI 翻译/扩展，默认关；V2 待测向量 |
| P12 | 低 | SeekStorm 分词器加入日期有误 | `Whitespace`/`WhitespaceLowercase` 于 0.12.23（2025-04-28）加入，非 2026-09 |

---

## 9. `doc_suggest` 单书联想契约细节（可选功能，非 P0）

- `suggest.tsv`：4 列无表头 UTF-8 NFC（`term_norm \t display_term \t freq \t kind`）；CJK 2–6 字、拉丁/技术词 2–20 字符、单条 ≤64 字节；每书按 freq 留 Top 5,000–20,000 条；`kind`: 0=通用词典、1=统计短语、2=标题/术语加权、3=AI 增强（回查正文确认存在）。
- PG：`doc_suggest(user_id, document_id, version_id, term_norm COLLATE "C", display_term, freq)`，前缀区间扫描 `>= $p AND < next_prefix_bound($p)`，按 freq DESC 排序；SQLite：`WITHOUT ROWID` + `COLLATE BINARY` 同构。
- `next_prefix_bound`：Unicode 标量值递增（防 `U+4EBF` 尾字节 0xBF+1 产生非法 UTF-8）。
- 前端：`compositionend`/100–150 ms 防抖；`document_id` + `request_id` 防切书串台；缺 `suggest.tsv` 的老书静默返回 `[]`。

---

## 10. AI 成本估算（2026-12-23 记录，DeepSeek 公开价，使用前须复核）

| 模型 | 离峰输入 / 1M | 离峰输出 / 1M |
| :-- | --: | --: |
| DeepSeek Flash | $0.15 | $0.60 |
| DeepSeek Pro | $0.66 | $1.98 |

- **首次导入（若全量 AI 切词，不推荐）**：100 万汉字输出约 500 万 Token（JSON 对象格式）≈ $3.00/本；压缩为紧凑数组可大幅降低；**AI 只做旁路增强时每本约 $0.01–$0.03**。
- **日常查询**：普通查询约 1,000 输入 / 300 输出 ≈ $0.00033/次（Flash 离峰）；每日 100 次约 $0.99/月。
- **降低成本**：普通查询 Flash；明确关键词优先本地规则；缓存查询结果；记录真实 `prompt_tokens`/`completion_tokens`；本地 SQLite 搜索 $0；DeepSeek 默认开 Thinking 模式会额外按输出计费，CLI 调用必须显式关闭。
