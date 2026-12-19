# Agent Note: 全仓命名统一为 RSI，并按代码/文档/本地数据分层排布目录

Status: implemented — 项目标识、包名、CLI、schema 字段、文档路径与目录布局统一改用 RSI 命名

## Problem

子项目迁入 `Berry-AGI/rsi/` 后，内部仍保留旧的项目标识：crate 名、二进制名、环境变量、SQLite 文件名、adapter 清单名、报告字段、x- 前缀与文档文件名都使用旧命名；同时顶层目录混用 `packages/` 与中文 `参考项目/`，代码、文档和本地数据边界不够直观。

## Decision

- 全仓统一改用 `RSI` / `rsi` 命名：crate 与二进制为 `rsi-core`、`rsi-cli`、`rsi-adapter-fixture`、`rsi-eval-demo`，CLI 主命令为 `rsi`；同步更新环境变量（`RSI_HOME`、`RSI_BUILD_COMMIT`、`RSI_EVAL_DATASET_CATALOG_PATH`）、数据文件（`.rsi/`、`rsi.db`、`rsi-adapter.json`）、报告字段（`rsi_version`）与相关 schema/测试。
- 目录按职责分层：
  - `crates/`：Rust workspace 源码（所有 crate 入库，Rust 惯例复数目录名）；
  - `docs/` 与 `.agents/`：Curia 两根受管文档树；
  - `datasets/`、`references/`、`target/`：本地数据、只读参考源码与构建产物，统一放在项目顶层并由 `.gitignore` 排除；
  - `references/SOURCES.md` 作为来源登记入库。
- 同时修正文档中被机械替换后失真的产品层级表述：RSI 作为项目/产品，层级为 `RSI ⊃ Harness ⊃ Adapter × N`，能力名 Recursive Self-Improvement 仍称 RSI。

## Alternatives considered

- 只改目录名、不改内部标识：会留下 crate、CLI、环境变量与 schema 字段的旧命名，无法满足全仓统一；排除。
- 保留 `packages/` 与 `参考项目/` 两个旧目录名：会让中英文目录与 Rust 惯例长期混用；排除。
- 把 `datasets/`、`references/` 纳入 Git：第三方数据与参考源码体积大且有再分发许可边界，排除。

## Consequences

- 外部脚本若仍引用旧二进制名、旧环境变量或旧报告字段，需要按新命名迁移；当前仓库处于 Pre-alpha，不做双写兼容。
- 内嵌 fixture 的 provenance / anchor manifest 摘要随名称变更而更新，`isolated_suite.lock.json` 与 golden fixture digest 已同步刷新。
- 本地大文件仍由 `.gitignore` 保护，`git status` 保持干净；`datasets/` 继续受 `repo_guard` 的顶层本地数据例外放行。
