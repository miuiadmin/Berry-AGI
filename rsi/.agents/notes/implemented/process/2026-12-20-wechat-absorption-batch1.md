# Agent Note: 吸收 2026-12-20 微信文章批次的 verifier 与评测纪律条款

Status: implemented — 批 0/1 已落为吸收计划、RES-1/M3 文档条款、verifier 自检测试与变异审计脚本；批 2/3 留待 M2/M3 与 scope-change

## Problem

7 篇微信文章提供了一套与 RSI 相关的工业实践与 workflow 叙事，但其中大量数字为内部自述、二手转述或单次演示；同时 M3 明确是本地单用户闭环，不做多智能体、daemon 或第二套评测/经验/提案体系。若直接照搬，会把文章中的未核验数字和运行时/多智能体范围带进现有规格，或产生重复对象。

## Decision

- 以 [微信文章吸收计划](../../../plans/2026-12-20-wechat-absorption-plan.md) 做分层映射：批 0 调研与矩阵；批 1 只落协议条款与 verifier 自检，不改 M3 scope、不新增 schema；批 2 等 M2/M3 实现与 owner 签署；批 3 将 durable runtime、多智能体、Knowledge Wiki、CUA adapter 留作单独 scope-change。
- 批 1 在 RES-1 补：预注册内容契约（预测改善切片/竞争解释/放弃判据）、换尺子双口径规则、非对称风险红线、实现侧变异与独立参照/旧域零差分、元评测执行核验；在 M3 §4.1 补对应吸收条款与未来映射边界。
- 在 `rsi-eval-demo` 新增 `tests/verifier_selfcheck.rs`（旧域 digest 快照、根必填字段删除 fail-closed 扫描、canonical 字段变异扫描、非投影字段不改 digest、独立参照 duplicate-key 语料对照）与 `scripts/verifier_mutation_audit.py`（4 个源码单点变异，2026-12-20 实测 4/4 killed，标 `mechanism_demo`/`diagnostic_only`）。
- 批 2 前置准备：新增 [批 2 owner 决策提案包](../../../plans/2026-12-20-wechat-absorption-owner-decisions.md)（AD-1..AD-8），未签前不改 schema/checker。
- 批 3 前置准备：新增 [后续轨道提案](../../../plans/2026-12-20-m4-workflow-runtime-absorption-proposal.md)（durable runtime/多智能体/Knowledge Wiki/CUA 四轨道，待 M3b/M2x 或 owner 授权后单独拆 ADR）。

## Alternatives considered

- 直接把文章中的 durable runtime/多智能体/Knowledge Wiki 纳入 M3：违反 M3 非目标与本地单用户边界，也缺少 M2/M2x 前置；排除。
- 只写调研报告不落规则与测试：无法形成可验证吸收；排除。
- 在机械检查器里直接实现未签字段：越过 owner 决策与 schema 冻结；排除。

## Consequences

- 现有 RES-1/M3 的 scope 与机械检查行为不变；新增测试与脚本均为只读/可复算，脚本会临时改源码并在 finally 恢复。
- 批 2/3 仍需 owner 签署与单独 scope-change；文章数字继续按证据等级降级，不作为基线。
- `tests/verifier_selfcheck.rs` 把旧域 fixture digest 与 mutation 扫描变成常驻回归，后续改 checker 若破坏这些不变式会直接失败。
