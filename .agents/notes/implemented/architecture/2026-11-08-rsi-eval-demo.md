# Agent Note: RES-0 评测标准与玩具评测器

Status: implemented — 已在 `packages/orsi-eval-demo` 跑通 C0/C2/C3/Reject 四类结果

## Problem

RSI 领域有 benchmark 和协议，但没有一套可比的评测合同：任务集、预算、验证器、split 与报告字段各不相同，单一分数会把选择偏差、污染和 judge 噪声藏起来。ORSI 的 M2 EvalContract 与 M3 Gate 已经能表达一次评测，但没有回答「这次改动能声称到哪一级」；M3 的 fixture 与单条真实任务也容易被误读成 RSI 证据。

## Decision

- 新增 [RES-0 标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md)：`C0` 单例、`C1` 单轮增益、`C2` 匹配预算加保留、`C3` 迁移加独立验证、`C4` 复利保留不开放；四个 split 为 dev/gate/anchor/transfer；五轴报告为 gain/retention/transfer/cost/attribution。
- 新增 `packages/orsi-eval-demo` Rust crate：12 个确定性分类任务，baseline 为 8 条关键词规则；四个候选补丁分别得到 good=C3、gate-only=C2、harmful=Reject、placebo=C0。
- demo 增加 `--real` smoke：跑 BigCodeBench v0.1.4 的 `BigCodeBench/0`（Apache-2.0），baseline 函数桩 FAIL、candidate canonical solution PASS；只有一个 case、没有 anchor/transfer，最高 C1。
- demo 只做确定性 verifier，不调用模型、不联网、不写用户数据；目的是证明标准能拒绝「gate 涨了但 anchor 坏了」的改动，而不是证明某个 Agent 更强。
- 不占用 `packages/orsi-eval`；正式 evaluator 仍按 M2 规格独立实现，demo 稳定后再晋升。
- demo 的 C1 与 C4 不实现：所有候选都跑 anchor，C1 的「未测保留率」分支没有对象；C4 需要多轮复利证据，v0 不开放。
- 同批更新 README 的 workspace 描述、测试数（167）与文档入口。

## Alternatives considered

- 先做 Python 脚本：否决。仓库是 Rust workspace，demo 需要与后续 `orsi-eval` 同语言；Rust 版的规则引擎与报告结构可以直接搬。
- 直接做真实 Claude Code 任务：否决。真实任务慢、贵、噪声大，第一版无法区分「标准有问题」与「模型波动」；先用玩具任务验证标准，再加一条真实 smoke。
- 做单一分数排行榜：否决。分数会把 anchor 回归、预算差异和 judge 偏差藏起来；RES-0 用 claim grade 与顺序否决。
- 直接把文章 E0-E4 搬进 ORSI：否决。ORSI 诊断已有 E0-E4，系统级声明用 C0-C4，避免同名不同义。

## Consequences

- `cargo test --workspace --offline` 169 项通过；demo 自身 8 项测试固定四个候选的期望结果与 BigCodeBench 单任务 smoke。
- demo 是标准的可执行说明书，不是 M3 证据：它没有真实模型、没有统计功效、没有外部副作用；任何对外结论仍按 M2/M3 的 EvalReport 与 Gate。
- `orsi-eval-demo` 进入 workspace members；后续若晋升为 `orsi-eval`，demo 的 fixture 与报告字段应作为迁移测试保留。
- RES-0 的 C1/C4、anchor 最小条数、匹配预算归一与诊断性改动路径仍是开放问题，见标准文档。

## Related

- [RES-0 标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md)
- [RSI 递归之桥评估](../../../research/2026-11-08-rsi-recursive-bridge.md)
- [M2 外部宿主与评测实施规格](../../../plans/2026-11-04-m2-host-eval-implementation.md)
- [M3 本地 RSI 闭环实施规格](../../../plans/2026-11-04-m3-rsi-loop-implementation.md)
- [验证器与 Judge 有效性](../../../research/2026-11-06-verifier-judge-validity.md)