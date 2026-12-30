# reference/ 参考材料总索引

> **定位**：`reference/` 下全部参考材料的入口。设计决策请看 `blueprints/95-参考与研究/`，这里只说明源码/提取代码/对比文档在哪。
> **AI 阅读顺序**：先查 `reference-code/README.md`（现成模式，头注释含来源）→ 需要完整源码再查 `projects/README.md` 定位目录 → 项目不明确时看 `blueprints/95-参考与研究/83`。不要直接全读 `projects/` 源码；不要照抄带 🗄️/⚠️ 标记的历史/不完整文件。
> **更新日期**：2026-12-30
> **规则**：参考资料仅提供证据和实现样本，不自动构成云阁技术决策；最终采用与否以 `55` 及相应专题蓝图为准。`projects/` 是项目源码/本地快照（含固定版本部分同步）；`reference-code/` 是提取的模式参考；`comparisons/` 是决策过程记录；仅参考/历史/未固定版本的文件不得当作已采用设计或正式实现。**已有参考名单只是调查入口，不是已核实维护状态/许可证/适用性的推荐清单。**

## 按任务快速跳转（AI 先看这里）

| 我要… | 先看 |
| :-- | :-- |
| 写 Rust 基座/启动/配置/错误/认证/存储 | `reference-code/README.md` §基座模式 #23-35（先看 `base_skeleton.rs`） |
| 找某个参考项目的完整源码 | `projects/README.md` 第七节及其他分类表 |
| 知道某参考项目为什么不用/有什么坑 | `blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md` 或 `81` |
| 查搜索/同步/标注/EPUB 等项目 | `seacher/`（`57`；含固定 `v5.4.0` 的 `SeekStorm`，见 `blueprints/30-搜索/89`）、`joplin/`（`58`）、`projects/` 对应分类 |
| 参考项目删了怎么重建 | `projects/README.md` → 「删除后如何重建 / 从源站获取」 |
| PDF 高亮多矩形/坐标契约 | `reference-code/README.md` #36 + `projects/pdfrx` / `zotero-reader` / `pdfjs`；取证见 `blueprints/95-参考与研究/84` |
| JWT 撤销/首管理员/Argon2 并发 | `reference-code/README.md` #37 + `projects/kavita-upstream`；取证见 `84` |
| 2026-12-29 评审回应新增同步 | `projects/README.md` §十 + `blueprints/95-参考与研究/84` |
| 缓存架构（ETag/条件请求/缓存失效/变更通知/LRU·TinyLFU·Singleflight/Redis-compatible） | `blueprints/95-参考与研究/86-缓存与数据复用参考项目调研.md`（调研，§10–§11 扩展）+ `85-缓存与数据复用讨论史.md` + `10-架构/87-缓存与数据复用长期蓝图.md`（§19 扩展）+ `88-缓存与数据复用待选择事项.md`（§9 扩展）+ `projects/README.md` §十一/§十二 + `reference-code/README.md` #38-42（REFERENCE_ONLY） |

## 目录总览

| 目录/文件 | 内容 | 说明文档 |
| :-- | :-- | :-- |
| `projects/` | 76 个参考项目源码快照/克隆（含 8 个带 `.git` 可锁定版本 + 8 个 2026-12-29 固定版本部分同步见 §十 + 15 个 2026-12-30 缓存研究固定版本部分同步见 §十一 + 7 个 2026-12-30 数据复用/同步研究固定版本部分同步见 §十二） | [`projects/README.md`](projects/README.md)、[`83`](../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md)、[`84`](../blueprints/95-参考与研究/84-2026-12-29-评审回应-上游处理方式调研与参考同步.md)、[`86`](../blueprints/95-参考与研究/86-缓存与数据复用参考项目调研.md)、[`87`](../blueprints/10-架构/87-缓存与数据复用长期蓝图.md) |
| `reference-code/` | 从参考项目抽取的 Rust/TS 模式代码（当前 42 项索引：39 个代码文件 + 3 个对比文档，含 2026-12-29 基座 13 个 + 评审回应 2 个 + 2026-12-30 缓存/数据复用 5 个） | [`reference-code/README.md`](reference-code/README.md)、[`83`](../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md)、[`84`](../blueprints/95-参考与研究/84-2026-12-29-评审回应-上游处理方式调研与参考同步.md)、[`86`](../blueprints/95-参考与研究/86-缓存与数据复用参考项目调研.md)、[`87`](../blueprints/10-架构/87-缓存与数据复用长期蓝图.md) |
| `comparisons/` | 方案对比/决策过程记录（错误处理、幂等、scope） | 各文件头部；注意 `error-handling-comparison.md` 已标历史 |
| `joplin/` | Joplin 源码参考 | [`58-Joplin离线优先与同步机制评估.md`](../blueprints/95-参考与研究/58-Joplin离线优先与同步机制评估.md) |
| `seacher/` | 搜索引擎参考项目（Tantivy/Meilisearch/Typesense/Groonga/Manticore/Bleve/Sonic 等）；其中 `SeekStorm` 已固定到上游 tag `v5.4.0`（commit `96981a3ba8512114ce90c4e9ee7ff79a5bb6b5ae`，Apache-2.0，ignored）；其余为未固定 commit 的本地快照，2026-12-30 的分词/候选枚举做法对照见 `89` §3.6 | [`57-参考项目逐个评估.md`](../blueprints/95-参考与研究/57-参考项目逐个评估.md)、[`89-SeekStorm适配与准入方案.md`](../blueprints/30-搜索/89-SeekStorm适配与准入方案.md) |
| `tantivy-lizi/` | Tantivy 相关实现参考 | [`53-技术吸收与溯源指南.md`](../blueprints/95-参考与研究/53-技术吸收与溯源指南.md)（搜索章节） |

## 完整性/重建说明

- `reference/projects/` 的 76 个目录均已登记在 `projects/README.md`（含 4 个 `pdfjs-express-viewer-*-sample` 单列条目 + §十 8 个评审回应固定版本部分同步 + §十一 15 个缓存研究固定版本部分同步 + §十二 7 个数据复用/同步研究部分同步）；
- 项目能否精确重建见 `projects/README.md` 的「删除后如何重建 / 从源站获取」：8 个带 `.git` 项目记录了 URL + commit；8 个评审回应目录、15 个缓存研究目录与 7 个数据复用/同步研究目录记录了 URL + tag/commit + 同步文件清单（raw 抓取复现）；其余旧快照为 `UNPINNED / HISTORICAL`，只能从源站取最新版或依据本地记录确认；
- 提取代码的每个文件头注释都记录了来源仓库与源码路径；即使删除 `projects/`，仍可据 `reference-code/`、`83`、`84`、`86` 追溯来源，但完整源码需要重新 clone；
- 本项目规则要求：不提交 `.env`/密钥/数据库/电子书二进制；大体积参考项目快照按 `reference/projects/README.md` 按需本地保留，不纳入代码提交。
