# Berry-AGI

AGI 研究仓库，按研究方向划分子目录。

## 目录结构

| 目录 | 说明 |
|---|---|
| [`rsi/`](rsi/README.md) | RSI（Recursive Self-Improvement）方向：原 ORSI 项目全量迁入，含 Rust workspace、Curia 文档、评测、本地参考项目、评测集数据与构建产物 |

## 约定

- `rsi/` 是独立的 Cargo workspace 与文档树，规则见 [`rsi/AGENTS.md`](rsi/AGENTS.md)；文档检查在 `rsi/` 下运行 `node .agents/tools/check-docs.mjs`。
- `rsi/target/`、`rsi/参考项目/*/`、`rsi/datasets/` 是本地大文件/参考源码/评测集数据，随仓库目录统一管理，但已由 `.gitignore` 排除，不入 Git。
