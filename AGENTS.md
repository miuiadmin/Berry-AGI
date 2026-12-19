# AGENTS.md — Berry-AGI

- 仓库概览与目录布局见 [README.md](README.md)。
- `rsi/` 是独立子项目：在 `rsi/` 内工作或修改文档时，以其 `rsi/AGENTS.md` 与 `rsi/.agents/README.md` 为准，并在 `rsi/` 下运行 `node .agents/tools/check-docs.mjs`。
- `rsi/crates/`、`rsi/docs/`、`rsi/.agents/` 入库；`rsi/target/`、`rsi/references/*/` 与 `rsi/datasets/` 是本地统一管理的大文件/参考源码/评测集数据，不入 Git，不要 `git add -f`。
