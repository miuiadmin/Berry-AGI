# ORSI

> 给任何编码 Agent 装上「自我改进」的一层。
>
> 项目与产品名：ORSI ｜ 核心能力：RSI ｜ 工程底座：Harness

## 一句话

ORSI 不造 Agent。它把 RSI（Recursive Self-Improvement，递归自我改进）做成一层可安装的 Harness，适配你已经在用的 Claude Code、Codex、DSH、Qoder、WorkBuddy 等 Agent。装上去之后，Agent 在真实任务中积累经验，持续改进自己的提示词、技能、工作流与记忆，并且每一处改动都可评估、可审计、可回滚。

## 为什么不做 Agent

- 市面上的 Agent 已经很好，且由厂商快速迭代；再造一个 Agent 投入大、很难被广泛采用。
- 用户不想换工具，切换 Agent 的成本远高于给现有 Agent 加一层能力。
- 真正缺的不是又一个 Agent，而是跟着用户走、跨 Agent 的经验沉淀与自我改进。
- 现有 Agent 的扩展面（skills、hooks、plugins、MCP、SDK、RPC）已经足够成熟，可以承载一层独立的 harness。

## 边界

| 做 | 不做 |
|---|---|
| 可插拔的 RSI 层 | 新的 Agent 或聊天界面 |
| 适配现有 Agent 的扩展点 | 修改 Agent 二进制、逆向破解 |
| 经验、技能、评测、演进 | 模型训练、权重与推理服务 |
| 本地优先、可审计、可回滚 | 静默自我修改 |

## 当前状态

构思期（Pre-alpha）：文档先行，尚无代码。产品名、目标 Agent 名单与命名层级已定；形态组合、首个适配目标与评测方案仍在决策中。

## 文档入口

本项目使用 Curia 2.2 管理文档。放东西之前先读 [Curia 规范](.agents/README.md)。

- [ORSI 立项提案](.agents/plans/2026-10-31-orsi-proposal.md)：定位、目标、成功判据、形态选项与风险。
- [ORSI 架构草案](.agents/plans/2026-10-31-orsi-architecture.md)：内核分层、适配器契约、RSI 闭环、能力矩阵与资产模型。
- [ORSI 路线图](.agents/plans/2026-10-31-orsi-roadmap.md)：P0 到 P5 的阶段与退出标准。
- [ORSI 决策计划](.agents/plans/2026-10-31-orsi-open-decisions.md)：尚未定稿的问题与优先级。
- [Harness² 深度调研](.agents/research/2026-10-31-harness2-survey.md)：最接近 ORSI 的已发表方法，及其可复用机制与产品缺口。
- [Agent 工作流与 RSI 生态调研](.agents/research/2026-10-31-agent-workflow-and-rsi-landscape.md)：四篇微信文章与五个项目的核验结论。
- [RSI 深度研究](.agents/research/2026-11-01-rsi-deep-dive.md)：40 个参考仓库上的 RSI 工程骨架、保留规则、记忆与评测协议。
- [多智能体编排与协作深度研究](.agents/research/2026-11-01-multi-agent-orchestration-deep-dive.md)：编排契约、角色分权、裁判隔离、跨 Agent 分发与协作。
- [P0 协议深研](.agents/research/2026-11-01-p0-protocols.md)：评测统计、资产归因、适配器矩阵与 Workflow 契约的候选协议与实验。
- [宿主能力探测与评测仪器化](.agents/research/2026-11-01-host-probe-and-eval-instrumentation.md)：Qoder/WorkBuddy 产品线、五宿主证据等级、canary 与 TaskPool/Eval Runner。
- [CLI 核心与适配器架构研究](.agents/research/2026-11-01-cli-core-adapter-architecture.md)：CLI 控制面、Host Adapter、分发源与产品嵌入面的四层切分。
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