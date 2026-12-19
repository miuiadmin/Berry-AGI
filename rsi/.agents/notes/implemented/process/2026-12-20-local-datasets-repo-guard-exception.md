# Agent Note: 本地忽略目录 `datasets/` 纳入仓库目录统一管理

Status: implemented — 评测集迁入 `rsi/datasets/`（不入 Git），`repo_guard` 仅放行仓库顶层 `datasets/` 数据目录

## Problem

23 条 direct 评测集原先放在仓外 `/Users/80417957/Documents/datasets/orsi-eval`，与仓库分离管理。迁入 `Berry-AGI/rsi/datasets/` 后，路径同时落在 `Berry-AGI/.git` 与 `rsi/Cargo.toml` 的祖先下，原 `repo_guard` 会将其判为仓库内目标，导致 `--fetch-dataset`、`--fetch-all-datasets`、`--verify-datasets`、`--fetch-bfcl` 与 `--tool-suite` 无法读取这份本地数据。

## Decision

- 评测集统一放在仓库顶层 `rsi/datasets/`，由 `rsi/.gitignore` 排除，不入 Git；不再维护仓外副本。
- `repo_guard::containing_repository` 在判定仓库根前，先检查解析后的路径是否位于任一已发现仓库根（含构建 checkout）的顶层 `datasets/` 下；是则视为本地忽略数据目录并返回 `None`。其余仓内路径（含 `..` 穿越、符号链接解析后落回源码树）仍按仓库内目标拒绝。
- `rsi/packages/orsi-eval-demo/README.md` 的路径示例改为 `datasets/...`，并标注 `datasets/` 例外；其余拒绝语义与报告 schema 不变。

## Alternatives considered

- 保留仓外 `/Users/80417957/Documents/datasets/orsi-eval`：无法满足「全部迁入仓库目录统一管理」，排除。
- 将数据纳入 Git：第三方数据体积与再分发许可边界不适合入库，排除。
- 在仓外保留符号链接指向仓内：`repo_guard` 会 canonicalize 到仓内路径，仍无法通过，且与统一管理目标不符，排除。

## Consequences

- 本地评测数据与项目目录同处 `rsi/datasets/`，而源码树其他位置仍受仓库内目标保护。
- 需要依赖 `rsi/.gitignore` 中的 `datasets/` 规则避免数据被误提交；禁止 `git add -f`。
- 既有依赖仓外数据的验收记录保留原路径作为历史证据；现行操作示例使用 `datasets/` 相对路径。
