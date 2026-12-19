# Agent Note: workspace clippy 清理

Status: implemented — 用真实重构消掉 orsi-core 三处与 orsi-cli 四处 clippy 错误，未用 `#[allow]`，`cargo clippy --workspace --all-targets --offline -- -D warnings` 全 workspace 通过，行为与公开 API 不变

## Problem

Rust 1.99 工具链下 `cargo clippy --workspace --all-targets --offline -- -D warnings` 先报 orsi-core 三处错误；修掉这三处后，orsi-cli 的四处既有错误才暴露出来——此前 orsi-core 编译失败，依赖它的 crate 根本没被检查到。

- [cas.rs](../../../../packages/orsi-core/src/cas.rs) `read_verified`：`collapsible_if`，`if let Some(size) = expected_size` 里嵌套 `if opened.len() != size`。
- [home.rs](../../../../packages/orsi-core/src/home.rs) `discover`：`collapsible_if`，`if let Some(root) = std::env::var_os("ORSI_HOME")` 里嵌套 `if !root.is_empty()`。
- [projection.rs](../../../../packages/orsi-core/src/projection.rs) `checked_transition`：`too_many_arguments`，8 个参数超过 7 个的上限。
- [cli.rs](../../../../packages/orsi-cli/src/cli.rs) `limited`：`needless_lifetimes`，输入输出共用同一生命周期，标注可省略。
- [tests/cli.rs](../../../../packages/orsi-cli/tests/cli.rs) 三处：一处 `while_let_loop`（`loop` 包 `match`，`Err` 分支直接 `break`），两处 `needless_borrows_for_generic_args`（`&home.join("orsi.db")`）。

## Decision

- cas/home 按 clippy 建议改用 `Option::filter` 合并嵌套 if：`expected_size.filter(|size| opened.len() != *size)` 与 `std::env::var_os("ORSI_HOME").filter(|root| !root.is_empty())`。两处都是 `None` 时短路，条件求值顺序与原来一致，不依赖 Rust 1.88 的 let-chain，保留 `rust-version = "1.85"`。
- projection 新增私有结构 `TransitionTarget<'a, T>`，收拢描述目标投影行的 `kind`、`lookup_sql`、`id`、`parse`、`name` 五个字段；`checked_transition` 从 8 参降为 4 参（tx、payload、target、validate），4 个调用点（task/run/step/proposal）改为构造该结构。函数体先把结构解构回同名局部变量，校验逻辑与报错文案逐字保留。
- orsi-cli 四处按 clippy 建议原地改写：`loop` 加 `match` 改成 `while let Ok(value) = row.get::<_, String>(index)`；两处去掉多余的 `&`；`limited` 省略可推导的生命周期标注。改写都在测试代码与 bin 私有函数内，行为不变。
- 上述七处都没有使用 `#[allow]`。
- 不改 README 等入口文档：改动不改变对外的使用方式与目录结构。

## Consequences

- `cargo clippy --workspace --all-targets --offline -- -D warnings` 通过，零告警。
- `cargo test --workspace --offline` 295 项通过、0 失败；`cargo fmt --all` 无 diff；`node .agents/tools/check-docs.mjs --strict` 通过。
- 行为不变：cas 的对象大小校验、home 的 `ORSI_HOME` 发现顺序、projection 的 `from` 校验与 `IllegalTransition` 报错都保持原样；`checked_transition` 是 crate 私有函数，`limited` 是 bin 私有函数，公开 API 不受影响。
- 本次用 `Option::filter` 而不使用 let-chain，避免把实际语法门槛抬到 Rust 1.88；workspace 的 `rust-version = "1.85"` 仍只在 `[workspace.package]` 声明、各 package 未继承，属于既有配置问题，未在本轮扩大处理。

## Related

- [cas.rs](../../../../packages/orsi-core/src/cas.rs)
- [home.rs](../../../../packages/orsi-core/src/home.rs)
- [projection.rs](../../../../packages/orsi-core/src/projection.rs)
- [orsi-cli 命令实现](../../../../packages/orsi-cli/src/cli.rs)
- [orsi-cli 集成测试](../../../../packages/orsi-cli/tests/cli.rs)
