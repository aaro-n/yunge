# Tantivy 要求与审查（只读边界）

本目录是 `tantivy-search/` 内新建的独立目录，只存放：

- 对 `tantivy-search` 的 Tantivy 集成要求；
- 对 `tantivy-search` 的审查意见、错误指出和参考文档吸收记录；
- 待对方项目采纳的测试 ID、未决项。

**本目录只提出要求/审查意见；不得修改本目录之外的 `tantivy-search/` 现有代码、文档或配置。**
需要变更时，只在本目录提出要求或补丁建议，由 `tantivy-search` 维护者执行。

- **单文件代码行数：L1 明确不是硬性质量门槛**（`blueprints/04 §1`）；父项目 400/800 仅作
  参考/可选提案，见 [CODE-FILE-SIZE.md](CODE-FILE-SIZE.md)。
- [TANTIVY-REQUIREMENTS.md](TANTIVY-REQUIREMENTS.md)：Tantivy 0.27 集成要求、单文件/单输入上限、
  目录隔离、参考文档吸收清单与只读审查意见。
- [CODE-FILE-SIZE.md](CODE-FILE-SIZE.md)：可选提案：若维护者决定引入，按父项目
  `scripts/file-size.policy` + `build.rs` + `scripts/check-file-size.sh` 机制落地。
