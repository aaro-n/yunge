# reference/ 参考材料总索引

> **定位**：`reference/` 下全部参考材料的入口。设计决策请看 `blueprints/95-参考与研究/`，这里只说明源码/提取代码/对比文档在哪。
> **AI 阅读顺序**：先查 `reference-code/README.md`（现成模式，头注释含来源）→ 需要完整源码再查 `projects/README.md` 定位目录 → 项目不明确时看 `blueprints/95-参考与研究/83`。不要直接全读 `projects/` 源码；不要照抄带 🗄️/⚠️ 标记的历史/不完整文件。
> **更新日期**：2026-12-29

## 按任务快速跳转（AI 先看这里）

| 我要… | 先看 |
| :-- | :-- |
| 写 Rust 基座/启动/配置/错误/认证/存储 | `reference-code/README.md` §基座模式 #23-35（先看 `base_skeleton.rs`） |
| 找某个参考项目的完整源码 | `projects/README.md` 第七节及其他分类表 |
| 知道某参考项目为什么不用/有什么坑 | `blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md` 或 `81` |
| 查搜索/同步/标注/EPUB 等项目 | `seacher/`（`57`）、`joplin/`（`58`）、`projects/` 对应分类 |
| 参考项目删了怎么重建 | `projects/README.md` → 「删除后如何重建 / 从源站获取」 |

## 目录总览

| 目录/文件 | 内容 | 说明文档 |
| :-- | :-- | :-- |
| `projects/` | 46 个参考项目源码快照/克隆（含 8 个带 `.git` 可锁定版本） | [`projects/README.md`](projects/README.md)、[`83`](../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md) |
| `reference-code/` | 从参考项目抽取的 Rust/TS 模式代码（当前 35 项索引：32 个代码文件 + 3 个对比文档，含 2026-12-29 新增 13 个基座模式） | [`reference-code/README.md`](reference-code/README.md)、[`83`](../blueprints/95-参考与研究/83-基座参考项目复核与调整建议.md) |
| `comparisons/` | 方案对比/决策过程记录（错误处理、幂等、scope） | 各文件头部；注意 `error-handling-comparison.md` 已标历史 |
| `joplin/` | Joplin 源码参考 | [`58-Joplin离线优先与同步机制评估.md`](../blueprints/95-参考与研究/58-Joplin离线优先与同步机制评估.md) |
| `seacher/` | 搜索引擎参考项目（Tantivy/Meilisearch/Sonic 等） | [`57-参考项目逐个评估.md`](../blueprints/95-参考与研究/57-参考项目逐个评估.md) |
| `tantivy-lizi/` | Tantivy 相关实现参考 | [`53-技术吸收与溯源指南.md`](../blueprints/95-参考与研究/53-技术吸收与溯源指南.md)（搜索章节） |

## 完整性/重建说明

- `reference/projects/` 的 46 个目录均已登记在 `projects/README.md`（含 4 个 `pdfjs-express-viewer-*-sample` 单列条目）；
- 项目能否精确重建见 `projects/README.md` 的「删除后如何重建 / 从源站获取」：仅 8 个带 `.git` 的项目记录了 URL + commit，其余旧快照只能从源站取最新版或依据本地记录确认；
- 提取代码的每个文件头注释都记录了来源仓库与源码路径；即使删除 `projects/`，仍可据 `reference-code/` 与 `83` 追溯来源，但完整源码需要重新 clone；
- 本项目规则要求：不提交 `.env`/密钥/数据库/电子书二进制；大体积参考项目快照按 `reference/projects/README.md` 按需本地保留，不纳入代码提交。
