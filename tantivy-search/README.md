# Tantivy Search Engine

> **独立项目工作区。** 目标是构建一个可独立开发、构建、部署和发布的 Rust 搜索引擎。长期产品方向是提供类似 Meilisearch 的易用性和完整索引/API/任务/运维能力；不承诺 API 兼容，也不会在首版照搬所有功能。
>
> 本项目首发范围是一个可复用的**书籍正文子串搜索 profile**。本目录内的蓝图完整定义它的语义、API、数据和验收，不依赖其他仓库或父目录中的代码/文档。首发需求从一个真实书库项目中提炼；来源映射见 `blueprints/05`，仅用于追溯，实施不需要打开来源项目。首发业务场景只是需求基线，不是引擎的领域模型或技术依赖。

## 阅读顺序

1. [`AGENTS.md`](AGENTS.md)：独立项目协作和实现边界。
2. [`blueprints/01-首发书籍搜索需求与契约.md`](blueprints/01-首发书籍搜索需求与契约.md)：首发 profile 的功能、查询语义、字段、版本、安全与资源验收。
3. [`blueprints/02-产品愿景与阶段路线图.md`](blueprints/02-产品愿景与阶段路线图.md)：独立产品定位、长期能力和分期范围。
4. [`blueprints/03-系统架构与API设计.md`](blueprints/03-系统架构与API设计.md)：引擎组件、索引、任务、独立 REST API 与候选召回模式。
5. [`blueprints/04-实施、测试与验收.md`](blueprints/04-实施、测试与验收.md)：TDD 顺序、实现切片、故障测试、性能门槛和 DoD。
6. [`blueprints/06-测试方案与用例清单.md`](blueprints/06-测试方案与用例清单.md)：测试 ID 登记、fixture 契约、L1–L6 分层、512 MiB 测量协议与 CI 门。
7. [`blueprints/05-首发需求来源与独立化说明.md`](blueprints/05-首发需求来源与独立化说明.md)：来源背景、抽取映射与独立项目边界；仅供追溯。

## 工程规范

- [`docs/standards/README.md`](docs/standards/README.md)：外部标准与 `reference-projects/` 的采纳登记、L1–L4 冲突规则、AI 执行边界和待决事项。未获批准前不构成契约。
- [`docs/engineering-standards.md`](docs/engineering-standards.md)：单文件代码规模门禁、例外登记和 CI 执行顺序。
- `tantivy-requirements/`：Tantivy 集成要求的原始提案；相关内容已于 2026-12-03 吸收进 `blueprints/03`、`blueprints/06` 和 ADR-007/008，该目录仅作历史追溯，不再单独构成契约。
- [`docs/adr/`](docs/adr/)：架构决策记录。ADR-001/002/004/007/008/009 已 Accepted；ADR-003/005/006 仍为 Proposed。
- [`docs/openapi.yaml`](docs/openapi.yaml)：S1-C shell 的 health/version 契约；业务端点随 S2 扩展，工具链校验仍待 D5。
- [`reference-projects/README.md`](reference-projects/README.md)：只读参考库的 provenance、固定版本与使用边界。

## 独立性约定

- 运行、构建、测试和发布只依赖本目录自己的项目文件与蓝图。
- 不读取或修改其他项目的源代码、配置、数据库、蓝图或发布流程；不要求与某个应用同仓、同 crate、同数据库。
- 外部业务系统通过公开且有版本的 API 集成。引擎不直接连接业务方数据库，也不内置任何特定应用的认证或领域模型。
- 当前目录为 S1-A + S1-C 并行：`normalize()`、`grams()`、`book-substring-v1` schema、scalar tokenizer、单 writer、manual reload reader 和 scope 优先的候选召回已实现（`src/tantivy/`）；S1-C 服务壳基座已落地 `serve`/`version`、`GET /health/live`、`GET /health/ready`、`GET /version` 和 RFC 9457 错误体（`src/server/`、ADR-009）。100k/512 MiB kill-gate、generation/rebuild、认证与持久任务仍在。fixture 未批准前 `NORM-012`/`REC-001` 按设计为红，阻塞点仍是 fixture 抽取（`blueprints/06 §2 D1`）。
