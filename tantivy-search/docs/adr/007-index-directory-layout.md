# ADR-007: 索引目录与 generation 隔离

- Status: Accepted
- Date: 2026-12-03
- Deciders: 项目维护者
- Supersedes: 无
- Related: `blueprints/03 §1.2`, `blueprints/06 §4.9`

## Context

Tantivy 通过目录中的 `meta.json` 识别索引：`Index::open_in_dir` 把它当作索引入口，
`Index::create_in_dir` 在目录已有索引时返回 `IndexAlreadyExists`。如果把 metadata、task、
package、日志和临时文件与 Tantivy segment 混在同一目录，会产生三个歧义：

- 打开的是哪个索引；
- 哪些文件由 Tantivy 管理、可由 GC 回收；
- `INDEX_WRITER_LOCK` 属于谁，陈旧锁能否清理。

本项目还需要维护式 rebuild、旧 generation 回滚和崩溃恢复，因此活动 generation 不能靠目录名
或 mtime 猜测。

## Decision

采用 `blueprints/03 §1.2` 的布局：

```text
<data_dir>/
├── indexes/<index_uid>/
│   ├── manifest.json
│   └── generations/
│       ├── <generation_id>/
│       ├── .tmp-<generation_id>/
│       └── <old_generation_id>/
├── tasks/
├── tmp/
└── logs/
```

硬约束：

1. 每个 index 的每个 generation 使用独立目录，不得共用。
2. Tantivy 目录内只允许 Tantivy 自己生成的文件；不得手动编辑 `meta.json` 或复制外部 segment。
3. 活动 generation 只由 metadata store 中的 `manifest.json` 指定。
4. 新 generation 在 `.tmp-<id>/` 构建、校验后原子 rename；不得原地重建活动目录。
5. 只对空目录调用 `create_in_dir`；已有 `meta.json` 走 `open_in_dir` + 版本/schema 校验，不自动修复。
6. 未知文件、符号链接、嵌套索引 fail closed；索引目录必须在本地文件系统，禁止 NFS/SMB。
7. writer 锁由 Tantivy 管理；第二个 writer 必须失败，不得无条件删除锁文件。
8. 旧 generation 在 reader 关闭、task 状态不再引用、回滚窗口结束后删除；Windows mmap 删除失败可重试。

## Alternatives

- **把 Tantivy 指向 `<data_dir>` 根目录**：拒绝。Tantivy 会把根目录的残留文件当作 segment，
  或因缺少 `meta.json` 打开失败。
- **每个 generation 共用一个目录并按文件名区分**：拒绝。GC、锁和回滚边界不清晰。
- **用目录名/mtime 选择活动 generation**：拒绝。不可靠，且与崩溃恢复冲突。

## Consequences

- 备份/迁移必须整目录复制，并用 Tantivy API 重新打开校验；不能只复制单个 segment 文件。
- 新 generation 需要额外临时磁盘；`.tmp` 目录必须在失败后可清理。
- 旧 generation 保留会占用磁盘，需要可重试的 GC 和明确回滚窗口。
- 目录权限只授予服务账号；不得放在 Web 根目录或公开静态目录。

## Verification

- `DIR-001`：两个 index/generation 不能共用目录。
- `DIR-002`：未知文件/符号链接/嵌套索引 fail closed。
- `DIR-003`：tmp 构建 + 原子 rename；失败不改变活动指针。
- `DIR-004`：活动指针只来自 manifest，不来自目录名/mtime。
- `WR-001` / `WR-002`：第二个 writer 失败；陈旧锁不无条件删除。

## References

- `blueprints/03 §1.2`
- `blueprints/06 §4.9`
- `reference-projects/tantivy` 0.27.0 / commit `67889269`：`src/index/index.rs`、
  `src/index/index_meta.rs`、`src/directory/*`
