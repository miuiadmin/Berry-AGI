# ORSI 架构草案

Type: spec
Status: superseded
Superseded-by: [ORSI 架构 v1](2026-11-01-orsi-architecture-v1.md)
Updated: 2026-12-19

一句话说明：本文件 v0 定义 Agent 无关的改进层内核、适配器契约、RSI 闭环与资产模型；2026-11-01 创始人决定扩展为完整 Agent runtime + RSI，以下正文保留为 v0 参考，runtime 架构待 v1 重写。

## 范围变更（2026-11-01）

创始人决定：ORSI 同时实现完整 Agent runtime。本文 v0 的「不接管用户入口、不做编排」假设已被取代；Runtime 层（planner/executor、task/run/session/workspace、调度、多智能体拓扑）需要新增，Host Adapter 仍用于外部 Agent，RSI Core 仍改进资产。

以下正文是 v0 改进层架构，保留作为参考，不作为 runtime 部分的规格。runtime 架构见 [ORSI 架构 v1](2026-11-01-orsi-architecture-v1.md)；决策记录见 [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)。

## 背景

设计原则：Agent 无关的内核加薄适配器；一切改进都是版本化资产；评测是唯一裁判；默认可回滚；本地优先。

ORSI 不修改 Agent 二进制，不接管用户入口，只使用各 Agent 公开、文档化的扩展点。Agent 的差异收敛在 Adapter 与 CapabilitySet 中，Core 不出现任何 Agent 专有分支。

## 范围

### 总览

```text
┌─────────────────────────────────────────────────────────────┐
│                         用户 / 团队                          │
└───────────────┬─────────────────────────────────────────────┘
                │ 继续使用原有 Agent，习惯不变
                ▼
┌─────────────────────────────────────────────────────────────┐
│  现有 Agent：Claude Code / Codex / DSH / Qoder / WorkBuddy   │
│  扩展点：skills / hooks / plugins / MCP / SDK / RPC          │
└───────┬──────────────────────────────────────▲───────────────┘
        │ 事件、轨迹、反馈                     │ 资产注入 / 配置补丁
        ▼                                      │
┌───────────────────────┐        ┌─────────────┴───────────────┐
│      Adapter 层        │◄──────►│        Harness Core          │
│  每个 Agent 一个适配器  │        │  资产库 / 轨迹 / 评测 / 治理  │
└───────────┬───────────┘        └─────────────┬───────────────┘
            │ 归一化事件                        │ 提案 / 验证结果
            ▼                                  ▼
┌─────────────────────────────────────────────────────────────┐
│                         RSI 闭环                            │
│  观察 → 诊断 → 提案 → 评测 → 审批 → 应用 → 监控 → 回滚       │
└─────────────────────────────────────────────────────────────┘
```

一句话：Agent 执行任务，Adapter 采集与注入，Core 存放与评测，RSI 闭环决定改什么。

### Harness Core

| 模块 | 职责 | v0 形态 |
|---|---|---|
| Artifact Store | 版本化存放技能、提示词、工作流、记忆、评测集 | 本地目录 + manifest，内容寻址 |
| Trace Collector | 接收归一化事件，按会话与任务聚合 | JSONL，本地 |
| Evaluator | 重放任务、计算指标、对比基线 | 脚本 + 指标定义 |
| Improver | 诊断失败、生成提案、组织评审 | 规则与启发式起步，逐步引入 LLM 提案 |
| Governor | 审批等级、预算、权限、审计日志 | 配置文件 + 变更记录 |
| Scheduler | 触发评测、监控与回滚 | 本地队列，后期可托管 |

Core 只认 CapabilitySet（该 Agent 支持什么）与 TraceEvent（发生了什么），不感知任何具体 Agent。

### Adapter

适配器只做四件事：

1. 探测：识别 Agent 是否安装、版本与可用扩展点。
2. 注入：把资产写入该 Agent 的原生扩展点（skills 目录、插件包、MCP 配置、AGENTS.md 或 CLAUDE.md 等）。
3. 采集：通过 hooks、SDK、RPC 或日志拿到事件与轨迹，转换成统一的 TraceEvent。
4. 能力申报：声明该 Agent 支持哪些能力，供 Core 做降级与兼容决策。

约束：只使用公开、文档化的扩展接口；采集失败不影响 Agent 正常运行（旁路、可关闭）；注入必须幂等、可回滚，并能区分 ORSI 写入与用户手写；私有轨迹格式只作最后兜底，版本变化时允许失效。

### RSI 闭环

| 阶段 | 输入 | 输出 | v0 做法 |
|---|---|---|---|
| 观察 Observe | 会话、工具调用、结果、用户纠正 | 归一化轨迹 | hooks 与会话结束批量导入 |
| 诊断 Diagnose | 轨迹与失败分类 | 归因报告 | 人工标注与规则初筛 |
| 提案 Propose | 归因报告与现有资产 | 候选变更（patch） | LLM 生成，人工筛选 |
| 评测 Evaluate | 候选变更与任务集 | 指标对比 | 离线重放与回归 |
| 审批 Gate | 评测报告与风险等级 | 批准或拒绝 | 默认人工审批 |
| 应用 Apply | 批准后的变更 | 新资产版本 | 适配器注入 |
| 监控 Monitor | 应用后的真实轨迹 | 回归信号 | 指标看板与阈值告警 |
| 回滚 Rollback | 回归信号 | 恢复上一版本 | 版本化资产自动回退 |

失败分类的第一版标签：提示词缺口（规范或偏好未表达）、缺少技能（同类任务重复手工步骤）、工具使用错误（选错工具或参数错误）、上下文丢失（跨会话遗忘）、验证缺口（没跑测试就交付）、流程低效（多余探索与重复读取）。

变更类型与默认风险：

| 类型 | 例子 | 默认风险 |
|---|---|---|
| SKILL_ADD / SKILL_EDIT | 新增发布前检查技能 | 低 |
| PROMPT_PATCH | 修改项目级 AGENTS.md 或 CLAUDE.md 片段 | 中 |
| WORKFLOW_PATCH | 调整固定流程（先写测试再改代码） | 中 |
| MEMORY_CONSOLIDATE | 合并或删减长期记忆 | 低 |
| TOOL_CONFIG | MCP server 与工具开关 | 高 |
| EVAL_ADD | 把本次失败加入评测集 | 低 |

自治等级：L0 自动（评测通过即应用，限低风险与可逆）、L1 通知（自动应用后通知）、L2 审批（默认，等人批准）、L3 人工（只出提案）。v1 默认 L2，任何 TOOL_CONFIG 默认 L3。

### 能力矩阵

依据 [参考实现](../../参考项目/SOURCES.md) 中钉住版本的源码与文档勘察；闭源产品需另行调研。

| Agent | 参考版本 | 可注入面 | 可观测面 | 关键约束 | 适配难度 |
|---|---|---|---|---|---|
| Claude Code | 999.0.0-restored（约 2.1.x） | skills、hooks、plugins、MCP、subagents、CLAUDE.md 与 settings | hooks 全生命周期、会话记录 | 源码为还原版，需对照已安装 2.1.311 验证 | 低到中 |
| Codex | 0.163.0 | AGENTS.md、skills、lifecycle hooks、MCP、配置层 | hooks、codex exec JSON、TypeScript 与 Python SDK | 沙箱与 execpolicy 限制；hooks 有 managed-only 策略 | 中 |
| DSH | 0.2.1-rc.5 | Cordis 插件树、profile bundle patch、plugin-manager、MCP client、subagent | SDK JSON-RPC、ACP、事件总线 | 插件化最彻底，但要求按 Cordis 模型打包 | 中 |
| Qoder | 待调研 | 待调研 | 待调研 | 闭源，需查官方 rules 与 MCP 文档 | 待评估 |
| WorkBuddy | 待调研 | 待调研 | 待调研 | 闭源，需调研扩展能力 | 待评估 |
| pi（参考） | 1.1.0 | extensions、skills、prompt templates、packages、MCP | RPC、SDK、print 与 JSON 模式、telemetry | 极简可扩展，适合作适配器样板 | 低 |

结论：首批适配优先选择 hooks 与 skills 都成熟、可观测性好的 Agent。Claude Code 与 Codex 均满足；DSH 适合作为深度插件化的第二形态验证；WorkBuddy 与 Qoder 先调研再排期。

### 资产模型

所有改进都是资产，资产都有版本、来源与适用范围。

| 资产类型 | 内容 | 迁移性 |
|---|---|---|
| Skill | 任务方法、步骤、脚本、触发条件 | 高（文本与脚本） |
| Prompt Fragment | 项目或个人规范、偏好 | 中（依赖 Agent 加载机制） |
| Workflow | 固定流程、检查点、验证步骤 | 中 |
| Memory | 长期事实、偏好、项目背景 | 高（需脱敏） |
| Eval Suite | 任务、输入、判定标准 | 高 |
| Tool Config | MCP server、工具权限 | 低（绑定 Agent） |

### 安全、隐私与治理

- 本地优先：轨迹、资产与评测默认落本地；上传需显式 opt-in。
- 不改二进制：只写扩展点文件与配置。
- 最小权限：适配器只申请完成功能所需的 hooks 与命令权限。
- 脱敏：采集时对密钥、令牌、内网地址做模式化擦除。
- 不可变审计：每次提案、评测、应用与回滚都记录变更前后哈希与操作者。
- 预算：为自动评测与提案设置 token、时间与费用上限。
- 可解释：任何应用都必须能展示改了什么、为什么、评测证据。

## 契约

### Adapter 契约

```ts
interface Adapter {
  detect(): Promise<AgentProfile | null>       // 是否安装、版本、扩展点
  capabilities(): CapabilitySet                // skill / hook / mcp / subagent / memory / eval ...
  install(bundle: ArtifactBundle): Promise<ApplyResult>
  uninstall(ref: ArtifactRef): Promise<void>
  events(): AsyncIterable<TraceEvent>          // 事件的唯一来源
}
```

### CLI 契约

```bash
orsi init              # 探测已安装 Agent，选择要接入的目标
orsi status            # 查看适配状态、最近轨迹、待审批提案
orsi eval              # 运行评测或对比基线
orsi diff              # 查看某项改进的具体变更
orsi apply <ref>       # 应用（或批准后应用）
orsi rollback <ref>    # 回滚
orsi adapters          # 列出适配器与能力矩阵
```

### Manifest 契约

```yaml
apiVersion: orsi/v1
kind: Skill
metadata:
  name: pre-release-checklist
  version: 1.2.0
  targets: [claude-code, codex]     # 不支持的字段由适配器降级
  provenance:
    derivedFrom: session-2026-10-30-42
    approvedBy: user
spec:
  description: ...
  triggers: ...
  body: ...
  evals: [eval-007]
```

## 验收标准

1. 任一适配器在不修改 Agent 二进制的前提下完成 detect、install、uninstall 与 events。
2. 任一改进可追溯到提案、评测报告、审批记录与回滚记录。
3. Core 不含 Agent 专有分支；Agent 差异只出现在 Adapter 与 CapabilitySet。
4. 关闭 ORSI 后，Agent 行为与配置恢复到接入前状态。
5. 轨迹采集故障不影响 Agent 正常运行。

## 适用边界

- 只承诺文档化的扩展面，不覆盖闭源 Agent 的私有接口。
- 不承诺跨 Agent 能力完全等价；能力缺口以降级提示呈现。
- 不定义具体评测指标与任务集，归 [决策计划](2026-10-31-orsi-open-decisions.md) 与 [路线图](2026-10-31-orsi-roadmap.md)。
- 不覆盖模型训练、推理服务与 Agent runtime 本身。
- 能力矩阵与契约随 P0 勘察更新，本文件不是最终实现规格。