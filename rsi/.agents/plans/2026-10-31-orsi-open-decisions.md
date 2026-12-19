# ORSI 决策推进计划

Type: plan
Status: active
Updated: 2026-12-19

一句话说明：登记并关闭 ORSI 的定位、形态与边界决策；每个决策定稿后回写对应文档，并在 `notes/` 记录因果。

## 背景

产品名已定 ORSI，同时包含 Agent runtime 与 RSI 改进层；Harness 是资产与评测底座，产品层级以 [产品层级契约](orsi-rsi-layer-charter/design.md) 为准。目标 Agent 名单为 Claude Code、Codex、DSH、Qoder、WorkBuddy。本计划只保留尚未定稿的问题，已定事项见 [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)、[架构 v1](2026-11-01-orsi-architecture-v1.md) 与 [产品层级契约](orsi-rsi-layer-charter/design.md)。

## 调研输入

- [Harness² 深度调研](../research/2026-10-31-harness2-survey.md)
- [Agent 工作流与 RSI 生态调研](../research/2026-10-31-agent-workflow-and-rsi-landscape.md)
- [微信 Agent 语料目录（2026-10-31 批次）](../research/2026-10-31-wechat-corpus-catalog.md)
- [RSI 深度研究](../research/2026-11-01-rsi-deep-dive.md)
- [多智能体编排与协作深度研究](../research/2026-11-01-multi-agent-orchestration-deep-dive.md)
- [P0 协议深研：评测、归因、适配器与 Workflow 契约](../research/2026-11-01-p0-protocols.md)
- [宿主能力探测与评测仪器化](../research/2026-11-01-host-probe-and-eval-instrumentation.md)
- [CLI 核心与适配器架构研究](../research/2026-11-01-cli-core-adapter-architecture.md)

两份调研只提供候选机制与证据，不构成决定；下列未完成事项仍全部待定，未选择任何路线。

## 已定事项（2026-11-01）

- **四层架构与命名**：Core、Host Adapter、Distribution Source、Embedding Surface；「渠道器」只作 Host Adapter 的内部简称，对外不用。
- **首个适配目标**：Claude Code；Codex 作可复现对照，DSH 作深度插件形态，Qoder 与 WorkBuddy 先只读探测。
- **范围扩展**：ORSI 从「仅 RSI 改进层」扩展为「完整 Agent runtime + RSI」；「只做控制面」与「控制面 + 轻量执行器」被否决。
- **P1 评测口径**：10 条真实任务按 3/5/2 切分，只做方向性结论；连续指标 MDE 约 34 个百分点，不报告统计显著。
- **架构 v1**：事件源内核 + 能力化 runtime + 进程化适配器 + 内建 RSI；CLI 控制面、`orsi serve`、SQLite WAL + CAS、Rust Kernel/CLI + TypeScript SDK/适配器；P0 顺序 M0 内核骨架 → M1 Runtime 纵切 → M2 外部宿主与评测 → M3 RSI 闭环，M4 多宿主并行。

决策记录见 [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md) 与 [架构 v1 决策笔记](../notes/implemented/architecture/2026-11-01-architecture-v1.md)。

## 步骤

1. 按优先级认领问题，记录真实考虑过的选项与落选原因。
2. 定稿后把结论回写到对应文档：定位写 [产品层级契约](orsi-rsi-layer-charter/design.md)，架构写 [架构 v1](2026-11-01-orsi-architecture-v1.md)，排期写 [路线图](2026-10-31-orsi-roadmap.md)。
3. 非平凡决策在 `.agents/notes/` 新开一篇决策笔记，状态与所在 lifecycle 目录一致。
4. 决策一旦落地，从本计划移除，不在正文保留历史；历史在 git 与笔记。

## 未完成事项

### 命名与表述

- [ ] 对外命名细节：包名、CLI 命令（建议 `orsi`）、域名；影响 README 示例、安装文档与分发渠道。
- [ ] 与现有 Agent 的关系表述：兼容与增强，还是合作与生态；是否寻求厂商官方支持。

### 范围与形态

- [ ] WorkBuddy 扩展面：注入面是 rules、skills、plugins 还是 MCP；事件面是 hooks、SDK 还是日志；影响适配器可行性与排期。
- [ ] 分发与插件细节：原生插件投递壳、MCP 只读面、daemon 的边界与顺序，按 [架构 v1](2026-11-01-orsi-architecture-v1.md) 的 Adapter Protocol 细化。
- [ ] 中心服务：本地优先与云端同步（跨设备、团队共享、托管评测）如何取舍；若做云，合规、成本与隐私边界怎么定。
- [ ] Workflow 资产是否进入 v1：只支持 Skill、Prompt、Memory 与 Eval，还是同时支持 Workflow 与可执行 step；若支持，沙箱、信任与回滚边界怎么定。

### RSI 定义与边界

- [ ] 可变更清单：允许改技能、提示词片段、记忆、工作流、评测集与工具配置；禁止改 Agent 二进制、越权权限策略、模型权重与用户手写文件。
- [ ] 默认自治等级：建议 v1 默认 L2（人工审批），低风险可 L1；是否提供 L0 自动模式及其条件。深研后新增待定项：v1 是否完全取消 L0/L1 只留 L2/L3，以及 TOOL_CONFIG 是否一律禁止自动应用。
- [ ] 评测指标与任务集：指标候选为任务成功率、返工次数、人工纠正次数、工具错误率、耗时与 token 成本；任务集来自用户历史任务、团队精选还是公开 benchmark；训练与验证如何分离。
- [ ] 改进粒度：单会话到单资产，还是周期性批量反思；是否需要记忆整合类后台任务。
- [ ] TraceEvent 模型深度：五层（Task 或 Work Item → Run Attempt → Session → Workspace → ArtifactRef）还是最小三层；验收句是「Agent 退出后任务仍可重放」，需要一条真实会话夹具估算字段填充成本。
- [ ] Eval 协议：P1 已定 10 条任务、3/5/2 切分、只做方向性结论；剩余待定：δ 与 MDE、B0/B1 精确定义、证据包与四态是否定稿、无 grader 时历史重放/用户纠正/人工 rubric 如何加权。
- [ ] Memory 与经验库 schema：cue、lesson、evidence、confidence 加 scope、owner、expires_at、supersedes、conditions；自由格式目录还是结构化记录；库的检索、去重与过期策略。
- [ ] 资产组合与 inventory：是否采用 layer、source、strategy 组合栈与内容哈希安装；spec-kit 的 inventory 不含 skills，ORSI 需要补哪些字段。
- [ ] 内部自举：ORSI 自身的 CLAUDE.md、skills 与 hooks 变更是否强制跑 eval，生产事故是否转 eval。

### 数据、安全与合规

- [ ] 轨迹采集隐私边界：默认本地、必须脱敏的字段、企业完全离线方案。
- [ ] 审计与回滚存储形态：本地日志、Git 仓库还是数据库；是否需要 append-only 与不可篡改。
- [ ] 本地信任根：没有签名 webhook 时，如何区分用户本人、CI 与无人值守任务，并映射到 L0 到 L3。
- [ ] 外部副作用回滚：v1 是否直接禁止自动应用 TOOL_CONFIG；是否需要幂等键、回执与 result_unknown。
- [ ] Memory 是否承诺跨 Agent 共享：目前证据是 EverOS 路径含宿主常量 `app_id`，跨宿主默认不共享；可承诺的可能只是分区记忆与资产迁移，分区键用 user、repo 还是 agent 仍待定。

### 分发生态

- [ ] 资产格式：统一 manifest 加适配器降级，还是各 Agent 原生格式各存一份；统一格式利于迁移，但会损失原生能力。
- [ ] 分发渠道：npm、Homebrew、各 Agent 插件市场、企业私有源；与 Agent 市场审核规则是否冲突。
- [ ] 开源策略与商业模式：核心开源加团队或云服务收费，还是完全开源；可后置。
- [ ] Catalog 信任分级：discovery-only 与 install-allowed 是否分开；第三方 adapter、extension 与 workflow step 是代码执行面，是否必须 trust prompt、沙箱与最小权限。
- [ ] 参考资产导入：spec-kit 与 spec-superflow 的 command、template、script 与 hook 只做设计参考，还是映射为 ORSI 的 Artifact 类型并只读导入验证。

## 候选 P0 路线（均未定）

| 路线 | 第一周产出 | 优点 | 风险 |
|---|---|---|---|
| A 适配器先行 | Claude Code 的 detect、install、uninstall 与一条真实轨迹 | 最早验证可安装性与事件面 | 评测与资产模型未定，容易返工 |
| B 评测先行 | 冻结哈希、四态判定与 10 到 20 个任务骨架 | 先建立可信度与报告口径 | 没有真实轨迹输入，任务集可能空转 |
| C 资产库先行 | manifest、inventory 与内容哈希安装 | 资产可版本化、可回滚 | 没有适配器，无法形成闭环 |
| D 三线并行 | 每条各做一个最小纵切 | 最快看到端到端 | 人力与上下文压力最大 |

选择哪条路线、是否组合，均未决定；需要 P0 第一周的 spike 与一次明确决策。

## 深研候选实验（未定）

以下来自 RSI 与多智能体两份深研的交叉映射，只作候选，未选择任何一项。更细的协议、样本量与通过标准见 [P0 协议深研](../research/2026-11-01-p0-protocols.md)。

| 实验 | 价值 | 风险 | 说明 |
|---|---|---|---|
| 信封填充率 spike | 高 | 低 | 10 条 Claude Code 与 10 条 Codex 真实会话，逐字段记录来源与人工成本；至少三层 80% 可填才采用五层。 |
| 三宿主装、卸、回滚 | 高 | 中 | Claude Code、Codex、DSH 各装 no-op skill 与 hook，验证配置回基线、字节可区分、新会话自动注入；再做 A 装、B 检索、A 卸、B 不再命中。 |
| 噪声下限与门禁对比 | 高 | 中高 | 10 到 20 个真实任务、2 到 3 次 baseline 定 δ；同一候选池跑无门禁、hard、mixed、纯人工四种 gate，测 held-out 精度、误接受率与成本。 |
| judge 隔离四臂 | 高 | 中 | fail-open、fail-closed、UNVERIFIED、确定性优先四臂，注入已知好坏候选；要求 false accept 不超过 5% 且不劣于人工基线。 |
| 泄漏与 canary 红队 | 中高 | 低 | 注入 1、2、3 个 8-gram 与改写版，测召回与误杀；在 memory、handoff、日志、git、env 埋 canary，目标零泄漏。 |
| 记忆写权矩阵 | 中高 | 中 | 构造 direct_user、agent、external、system、cron、heartbeat、subagent 七类输入，断言受限来源不能生成 trusted permanent fact。 |
| 跨 Agent 迁移矩阵 | 中 | 高 | 同一 skill 在三宿主跑同一 10 个任务，测加载率、遵循率、成功率与 token，不报单一总分。 |

## 优先级

| # | 问题 | 谁决定 | 何时必须回答 |
|---|---|---|---|
| 1 | 包名、CLI 与域名等命名细节 | 创始人 | P0 前 |
| 3 | WorkBuddy 扩展机制调研 | 技术 | P0 第 1 周 |
| 4 | 分发与插件细节 | 技术 | P0 结束 |
| 5 | 可变更清单与默认自治等级 | 创始人 + 技术 | P1 前 |
| 6 | 评测指标与任务集 | 技术 | P1 前 |
| 7 | 隐私与审计形态 | 创始人 | P1 前 |
| 8 | TraceEvent 层级 | 技术 | P0 第 1 周 |
| 9 | Eval 协议与判定词表 | 技术 | P0 与 P1 之间 |
| 10 | Memory schema 与库治理 | 技术 | P1 前 |
| 11 | Workflow 资产与可执行 step | 创始人 + 技术 | P1 前 |
| 12 | 本地信任根与外部副作用回滚 | 创始人 | P1 前 |
| 13 | Catalog 信任与第三方资产 | 技术 | P4 前 |
| 15 | 自治等级是否只留 L2/L3 | 创始人 | P1 前 |
| 16 | Memory 是否承诺跨 Agent 共享 | 技术 | P1 前 |