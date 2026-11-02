# ORSI

> 给编码 Agent 装上自我改进与编排的一层。
>
> 项目与产品名：ORSI ｜ 核心能力：RSI + Agent runtime ｜ 工程底座：Harness

## 一句话

ORSI 是一个面向编码任务的 Agent runtime 与 RSI 改进层。它既可以自己编排用户任务与多智能体协作，也可以适配 Claude Code、Codex、DSH、Qoder、WorkBuddy 等现有 Agent，把运行轨迹变成可评测、可回滚、可跨 Agent 迁移的 harness 资产。

## 为什么同时做 runtime 与改进层

- 市面上的 Agent 已经很好，ORSI 直接复用它们的模型、工具与生态，而不是从零造一个模型或聊天产品。
- 但用户任务需要跨 Agent 编排、状态、workspace 与 handoff，单靠插件层无法控制任务边界与执行语义。
- 经验、技能与评测需要跨 Agent 携带；只有把 runtime 与 RSI 放在同一闭环里，才能让「编排」和「改进」互相验证。
- 现有 Agent 的扩展面（skills、hooks、plugins、MCP、SDK、RPC）仍然重要，用于 Host Adapter 与外部执行器。

## 边界

| 做 | 不做 |
|---|---|
| Agent runtime 与用户任务编排 | 模型训练、权重与推理服务 |
| 多智能体拓扑、状态、workspace、handoff | 修改第三方 Agent 二进制、逆向破解 |
| 可插拔 RSI 层、资产、评测与回滚 | 静默自我修改、无法审计的自动应用 |
| 适配现有 Agent 作为外部执行器 | 把用户锁死在单一 Agent 或单一模型 |

## 当前状态

构思期（Pre-alpha）：文档先行，尚无代码。已定：四层架构（Core、Host Adapter、Distribution Source、Embedding Surface）、首个适配 Claude Code、范围扩展为完整 Agent runtime + RSI、P1 评测先做 10 条任务的方向性结论、架构 v1（事件源内核 + 能力化 runtime + 进程化适配器 + 内建 RSI，P0 顺序 M0 到 M3）。待定：runtime 的具体实现细节、形态组合与评测参数，见 [范围决策笔记](.agents/notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md) 与 [架构 v1](.agents/plans/2026-11-01-orsi-architecture-v1.md)。

## 文档入口

本项目使用 Curia 2.2 管理文档。放东西之前先读 [Curia 规范](.agents/README.md)。

- [ORSI 立项提案](.agents/plans/2026-10-31-orsi-proposal.md)：v0 定位、目标与范围变更记录（runtime 扩展已取代原始「不做 Agent」假设）。
- [ORSI 架构 v1](.agents/plans/2026-11-01-orsi-architecture-v1.md)：事件源内核、能力化 runtime、进程化适配器与内建 RSI。
- [ORSI 架构草案](.agents/plans/2026-10-31-orsi-architecture.md)：v0 改进层内核、适配器契约、RSI 闭环与资产模型；runtime 架构见 v1。
- [ORSI 路线图](.agents/plans/2026-10-31-orsi-roadmap.md)：P0 到 P5 的 RSI 与适配器阶段；runtime 阶段待补充。
- [ORSI 决策计划](.agents/plans/2026-10-31-orsi-open-decisions.md)：尚未定稿的问题与优先级。
- [Harness² 深度调研](.agents/research/2026-10-31-harness2-survey.md)：最接近 ORSI 的已发表方法，及其可复用机制与产品缺口。
- [Agent 工作流与 RSI 生态调研](.agents/research/2026-10-31-agent-workflow-and-rsi-landscape.md)：四篇微信文章与五个项目的核验结论。
- [RSI 深度研究](.agents/research/2026-11-01-rsi-deep-dive.md)：40 个参考仓库上的 RSI 工程骨架、保留规则、记忆与评测协议。
- [多智能体编排与协作深度研究](.agents/research/2026-11-01-multi-agent-orchestration-deep-dive.md)：编排契约、角色分权、裁判隔离、跨 Agent 分发与协作。
- [P0 协议深研](.agents/research/2026-11-01-p0-protocols.md)：评测统计、资产归因、适配器矩阵与 Workflow 契约的候选协议与实验。
- [宿主能力探测与评测仪器化](.agents/research/2026-11-01-host-probe-and-eval-instrumentation.md)：Qoder/WorkBuddy 产品线、五宿主证据等级、canary 与 TaskPool/Eval Runner。
- [CLI 核心与适配器架构研究](.agents/research/2026-11-01-cli-core-adapter-architecture.md)：CLI 控制面、Host Adapter、分发源与产品嵌入面的四层切分。
- [DeepSeek Super-agent 架构与原型调研](.agents/research/2026-11-01-deepseek-super-agent-architecture.md)：五个模块到 dsh-superagent 原型的实现状态、证据审计与 ORSI runtime/RSI 候选映射。
- [Super-agent 第二轮证据与复核](.agents/research/2026-11-01-super-agent-evidence-review.md)：前文采集、文章与原型分歧表、能力矩阵、实验数字复算与第一轮逐条复核。
- [长程记忆与上下文管理](.agents/research/2026-11-01-memory-context-deep-dive.md)：三宿主、六个记忆系统与 EverMemBench 的写入、检索、巩固、遗忘与 ORSI 候选协议。
- [事件源内核与调度控制面](.agents/research/2026-11-01-kernel-scheduler-control-plane.md)：事件日志、投影、快照、调度、租约、预算、失败分类与恢复的参考实现矩阵与 ORSI 候选协议。
- [工具运行时与执行安全](.agents/research/2026-11-02-tool-runtime-security.md)：沙箱、权限、凭据、网络、审批、注入与副作用边界的参考实现矩阵与 ORSI 候选协议。
- [Plan 表示与执行语义](.agents/research/2026-11-02-plan-execution-semantics.md)：Step 类型、依赖边、验收、重规划与人工门的参考实现矩阵与 ORSI 候选协议。
- [微信 Agent 语料目录（2026-10-31 批次）](.agents/research/2026-10-31-wechat-corpus-catalog.md)：47 篇文章、42 个项目、26 个已克隆仓库的检索目录。
- [术语表](.agents/GLOSSARY.md)：ORSI、RSI、Harness、Adapter 等统一叫法。
- [参考项目来源](参考项目/SOURCES.md)：四个参考实现的版本、tag 与注意事项。

## 仓库结构

```text
orsi/
├── README.md           # 本文件
├── AGENTS.md           # 工作区规则；CLAUDE.md 是其符号链接
├── .agents/            # 制度与过程：plans / research / notes / skills / archive / tools
├── docs/               # 外部事实与知识（当前无登记）
├── packages/           # 代码（待建）
└── 参考项目/           # 只读参考实现（四个钉住版本的源码）
```

## 参考源码

`参考项目/` 钉住了与本机已安装 CLI 版本一致的参考实现（`deepseek-harness-0.2.1-rc.5/`、`pi-1.1.0/`、`codex-0.163.0/`），以及 44 个研究参考（方法论、RSI、记忆、评测、工作流与适配器，完整清单见 [参考项目/SOURCES.md](参考项目/SOURCES.md)），外加指向本机还原源码的软链接 `claude-code-999.0.0-restored`。这些目录只读，不受 Curia 管理；逐篇来源与入库状态见 [微信 Agent 语料目录](.agents/research/2026-10-31-wechat-corpus-catalog.md)。

## 文档管理

Curia 的四句口诀决定文档归属：没做的进 `plans/`，做完的进 `research/`，为什么进 `notes/`，过时的翻状态或归档；可复用的干法进 `skills/`，外部事实进 `docs/`。改动文档后在仓库根运行：

```bash
node .agents/tools/check-docs.mjs
```

提交把关用 `--strict`，安装钩子的方法见 [AGENTS.md](AGENTS.md) 规则 8。