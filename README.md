# Berry-AGI

AGI 研究仓库，按研究方向划分独立子项目。

## 目录结构

```text
Berry-AGI/
├── README.md
├── AGENTS.md
└── rsi/                  # RSI 研究方向：独立 Cargo workspace + Curia 文档树
    ├── crates/           # Rust crates：rsi-core / rsi-cli / rsi-adapter-fixture / rsi-eval-demo
    ├── docs/             # 现行标准与外部事实
    ├── .agents/          # 计划、调研、决策笔记、技能与工具
    ├── datasets/         # 本地评测集数据（gitignored）
    ├── references/       # 本地参考源码（gitignored；SOURCES.md 入库）
    └── target/           # Rust 构建产物（gitignored）
```

- [`rsi/`](rsi/README.md)：RSI（Recursive Self-Improvement）项目，入口见其 README 与 `AGENTS.md`。

## 约定

- `rsi/` 是独立的 Cargo workspace 与文档树，规则见 [`rsi/AGENTS.md`](rsi/AGENTS.md)；文档检查在 `rsi/` 下运行 `node .agents/tools/check-docs.mjs`。
- `rsi/crates/`、`rsi/docs/`、`rsi/.agents/` 入库；`rsi/target/`、`rsi/references/*/`、`rsi/datasets/` 仅本地保留，由 `.gitignore` 排除，不入 Git。
