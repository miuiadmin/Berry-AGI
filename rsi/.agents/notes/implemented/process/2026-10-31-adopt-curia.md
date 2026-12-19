# Agent Note: 采用 Curia 2.2 管理文档

Status: implemented

## Problem

文档此前散落在根 `README.md` 与 `docs/`，没有固定归属、统一头块与生命周期；人和 Agent 各写各的，链接与格式只能靠人工检查，容易漂移。

## Decision

采用 Curia 2.2 管理本仓文档。用 `create-curia` 生成两根布局 `.agents/` 与 `docs/`、三条桥（`CLAUDE.md`、`.claude/skills`、`.codex/skills`）与自检脚本 `check-docs.mjs`。

迁移原则：pre-Curia 的四篇内部文档迁入 `.agents/plans/`，按 9 类文档补充 3 行头块与对应骨架；术语表并入 [GLOSSARY](../../../GLOSSARY.md)，旧文件移入 [archive](../../../archive/2026-10-31-rsi-glossary-pre-curia.md)；`references/` 是只读参考实现，不纳入 Curia 受管面，目录契约现由 [charter 设计文档](../../../plans/rsi-layer-charter/design.md) 承载。

## Alternatives considered

- **自建文档规范**：需要同时维护规范、脚本与评审，成本高于直接采用成熟方案，否决。
- **沿用 `docs/` 单目录**：无法区分过程文档与外部事实，计划、调研与决策会混在一起，否决。
- **只采用文本约定、不装脚本**：链接与头块没有机械检查面，漂移不可发现，否决。
- **把 `references/` 纳入受管面**：其中是钉住版本的只读源码与嵌套 Git 仓，纳入会引入大量无关告警，否决。

## Consequences

- 新文档必须先按四句口诀定家：没做的进 `plans/`、做完的进 `research/`、为什么进 `notes/`、过时的翻状态或归档。
- `node .agents/tools/check-docs.mjs` 可检查头块、家、命名与相对链接；提交拦截需等仓库 `git init` 后自行安装钩子。
- 根 `README.md` 只保留入口与概览，事实归属到 `.agents/` 下的文档，避免双写。
- `references/` 与根 `README.md` 不在默认扫描面，修改它们不受 Curia 检查约束。

## Related

- [Curia 2.2 规范](../../../README.md)
- [RSI 立项提案](../../../plans/2026-10-31-rsi-proposal.md)
- [RSI 架构草案](../../../plans/2026-10-31-rsi-architecture.md)
- [RSI 路线图](../../../plans/2026-10-31-rsi-roadmap.md)