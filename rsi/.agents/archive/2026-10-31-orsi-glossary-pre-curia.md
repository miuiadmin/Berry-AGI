# 05 术语表

> 状态：v0.1 ｜ 项目内统一用词，避免「Agent / Harness / RSI」混用。

| 术语 | 定义 | 备注 |
|---|---|---|
| **ORSI** | 项目/产品名。整体指「给现有 Agent 加自我改进层」这件事 | 仓库：`miuiadmin/ORSI` |
| **Agent** | 能规划并执行多步任务的编码智能体，如 Claude Code、Codex、DSH、Qoder、WorkBuddy | 我们不造 Agent |
| **Harness** | 围绕模型的工程脚手架：提示词、技能、记忆、工作流、工具编排、验证、评测 | 是 RSI 的作用对象与底座 |
| **RSI** | Recursive Self-Improvement，递归自我改进。基于真实运行轨迹，持续改进 Harness 的闭环 | 本项目核心能力 |
| **Adapter** | 某个 Agent 的适配器：负责探测、注入资产、采集事件、申报能力 | 每个目标 Agent 一个 |
| **Artifact** | 可版本化的改进资产：Skill、Prompt Fragment、Workflow、Memory、Eval Suite、Tool Config | 统一 manifest 管理 |
| **Skill** | 完成某类任务的方法/步骤/脚本，可被 Agent 按触发条件加载 | 跨 Agent 迁移性最高的资产 |
| **Trace** | 一次任务/会话的运行轨迹：输入、工具调用、结果、用户纠正 | 诊断与评测的原料 |
| **TraceEvent** | 归一化后的轨迹事件，屏蔽各 Agent 的私有格式 | 适配器输出、Core 输入 |
| **Eval** | 对资产变更的离线/在线评测：任务集、指标、回归门禁 | 「变好了」的唯一裁判 |
| **Gate** | 变更上线前的审批与门禁，按风险等级执行 L0–L3 | 默认 L2 |
| **Rollback** | 将资产恢复到上一版本 | 默认可回滚 |
| **CapabilitySet** | 某 Agent 支持的能力集合（skill/hook/mcp/subagent/memory/eval…） | 用于降级与兼容决策 |
| **Proposal** | RSI 闭环产出的一次候选变更（patch） | 需评测与审批 |
| **Autonomy Level** | 自治等级：L0 自动 / L1 通知 / L2 审批 / L3 人工 | 风险越高等级越高 |
| **BYOA** | Bring Your Own Agent：用户继续使用自己选择的 Agent | 产品定位关键词 |

## 命名层级（已定）

```
ORSI（项目/产品）
└── RSI（核心闭环：观察→诊断→提案→评测→应用→回滚）
    └── Harness（底座：资产库、轨迹、评测、治理）
        └── Adapter × N（各 Agent 适配）
```