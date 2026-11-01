# Agent Note: ORSI 扩展为完整 Agent runtime

Status: implemented

## Problem

ORSI 原始定位是「给现有 Agent 外挂 RSI 改进层」，明确不做新的 Agent runtime、不接管用户任务编排。2026-11-01 创始人重新判断：只做改进层无法覆盖用户任务的编排、状态、workspace 与多 Agent handoff；ORSI 需要同时拥有用户任务 runtime，才能把「编排」与「自我改进」放在同一个闭环里。

## Decision

- **范围扩展**：ORSI 从「仅 RSI 改进层」扩展为「完整 Agent runtime + RSI 改进层」。Runtime 自己实现 planner/executor 循环、任务、运行、会话、workspace、调度与多智能体拓扑；现有 Agent 可以作为工具或子进程使用，BYOA 保留为兼容模式，不再是唯一形态。
- **四层架构确认**：Core、Host Adapter、Distribution Source、Embedding Surface 四层成立；「渠道器」只作为 Host Adapter 的内部简称，对外不使用。
- **首个适配目标**：Claude Code 作为 P0 第一个真实 Host Adapter；Codex 作可复现对照；DSH 作深度插件形态；Qoder 与 WorkBuddy 先只读探测。
- **P1 评测口径**：10 条真实任务按 3/5/2 切分，只做方向性结论；连续指标 MDE 约 34 个百分点，不报告统计显著。
- **否决项**：不接受「只做控制面编排」与「控制面 + 轻量执行器」两种折中；ORSI 要拥有完整 runtime。

## Alternatives considered

- **只做改进层**：实现最轻、与现有 Agent 不竞争，但无法拥有用户任务编排、状态与 handoff，RSI 闭环只能看到片段轨迹；否决。
- **控制面编排现有 Agent**：保留 BYOA、风险较低，但模型循环仍在外部，ORSI 无法控制任务边界与工具执行；与「完整 runtime」的选择不符；否决。
- **控制面 + 轻量执行器**：折中方案，但边界模糊，容易同时承担两套语义；否决。
- **完整 Agent runtime**：拥有 planner/executor、任务状态、workspace 与多智能体拓扑，可把编排与改进放在同一闭环；选择。

## Consequences

- 原提案、架构草案、路线图里的「不做 Agent runtime」「不接管用户入口」「不做编排」假设全部失效，需要 v1 重写；旧文档保留为历史，并加范围变更说明。
- Runtime 成为一等模块：CLI 仍是控制面，但长任务、事件流与恢复可能需要 `orsi serve` 或 daemon；Host Adapter 仍负责外部 Agent 的注入与事件采集。
- RSI 闭环要同时作用于 ORSI 自己的 runtime 与外部 Agent 的 harness；资产模型、TraceEvent、EvalContract 仍可复用，但需要新增 runtime 侧的任务、运行、会话与 workspace 语义。
- P0 范围可能变化：原计划「单宿主 canary + 评测契约」仍是基础，但需要增加 runtime 的最小纵切；首个 runtime 里程碑与外部 Host Adapter 的关系必须重新排。
- 风险上升：与 Agent 厂商正面竞争、维护面扩大、职责边界模糊；需要用明确的 runtime 边界、评测与回滚控制范围。

## Open questions

- Runtime 的最小范围：planner/executor、工具循环、模型路由、子 Agent、workspace、调度、恢复，哪些进 P0，哪些后置。
- BYOA 是否仍是一等模式，还是只作为 runtime 的外部执行器适配。
- Runtime 的第一个真实任务类型：编码任务、研究任务还是通用办公任务。
- RSI 闭环如何同时改进内部 runtime 与外部 Agent，是否需要两套 TraceEvent。
- `orsi serve` 与 daemon 的边界；CLI 是否只做控制面。
- P1 评测的 10 条任务是否包含 runtime 自己执行的任务，还是只评外部 Agent。

## Related

- [ORSI 立项提案](../../../plans/2026-10-31-orsi-proposal.md)
- [ORSI 架构草案](../../../plans/2026-10-31-orsi-architecture.md)
- [ORSI 路线图](../../../plans/2026-10-31-orsi-roadmap.md)
- [决策计划](../../../plans/2026-10-31-orsi-open-decisions.md)
- [CLI 核心与适配器架构研究](../../../research/2026-11-01-cli-core-adapter-architecture.md)
- [多智能体编排与协作深度研究](../../../research/2026-11-01-multi-agent-orchestration-deep-dive.md)