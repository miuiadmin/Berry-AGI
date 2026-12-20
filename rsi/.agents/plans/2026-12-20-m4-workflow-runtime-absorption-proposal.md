# 批 3 后续轨道提案：Durable Runtime、多智能体、Knowledge Wiki 与 CUA

Type: proposal
Status: draft
Updated: 2026-12-20

一句话说明：把 2026-12-20 微信文章吸收计划中不进入 M3 的四类概念整理为未来 scope-change 候选轨道（durable runtime、多智能体编排、Knowledge Wiki 知识层、CUA 权限与任务契约）；本文只是提案，不是已批准范围，不改变 M3 本地单用户闭环边界。

## 背景

[微信文章吸收计划](2026-12-20-wechat-absorption-plan.md) 批 1 已把可立即吸收的 verifier/评测/权限/记忆治理原则写入 RES-1/M3 文档与自检测试；批 2 的 schema/对象字段提案见 [owner 决策提案包](2026-12-20-wechat-absorption-owner-decisions.md)。`_gCP`/`xlvv`/`1JhA`/`Pc-jb`/`Wm1` 中的运行时与多智能体机制超出 M3 当前范围（M3 §1.2 明确不做多智能体、daemon、跨宿主迁移与第二套审批/经验/评测），故在此单列后续候选轨道。

## 候选轨道（每项需单独提案/ADR，不打包进 M3）

### 轨道 A：Durable 执行语义（来自 `_gCP`、`xlvv`）

- 候选机制：持久 Turn/检查点/等待条件/租约接管、`requestId` 幂等、结果 outbox 去重、外部副作用按业务标识核实、Brain–Hands 分离、上下文压缩保留原证据与版本引用。
- 与现有对象映射：M1 Task/Run/Step/Attempt/lease、M3 `result_unknown`/`reconcile`、ApprovalRequest/Grant；不新建第二套事件日志。
- 进入前提：M3b 真实闭环与 M2x Verified sandbox/Grant 消费完成；owner 单独立项。
- 不吸收：文章中的构造案例与 API 名称不作为实现承诺；持久记录不等于 verifier，续跑不等于回滚。

### 轨道 B：多智能体与异步委派（来自 `xlvv`、`1JhA`）

- 候选机制：Router–Worker 独立上下文/工具/权限/工作区、`start/list/get/update(STEER|ENQUEUE)/cancel/await`、结果按子 Turn ID 去重、预注册验收 + CI 外部 verifier 回调、Git+SQL 共享状态表、动态再调度、递归任务树、每 Agent 隔离环境与三层安全。
- 进入前提：轨道 A 的持久语义先成立；单 Agent 闭环与评测统计稳定；单独 scope-change 与预算/权限门禁。
- 不吸收：`1JhA` 的 Lean 数字与单一形式化任务外推；任务树递归不等于自我改进递归；“无阻断=安全”不成立。

### 轨道 C：Knowledge Wiki 式知识层（来自 `Pc-jb`、`N0R4`）

- 候选机制：事实源→派生知识层→只读查询；source/as-of、`valid_from/valid_to`、CONFLICT 双保留、局部未见≠全局不存在；查询期不写回、离线整理受控回流；构建/查询分离、版本化快照、发布门禁、单写者/追加日志/幂等合并；成本/质量/回本观测。
- 与现有对象映射：先复用 `ExperienceRecord`/`ExperienceState` 与研究文档规范；只有当 RSI 知识资产出现高频重复查询且构建摊薄可测时，才考虑独立知识层。
- 不吸收：约 5% 写入丢失作为可接受；21 题基准/成本倍数为独立证据；不直接照搬 Markdown Wiki 结构为生产 schema。

### 轨道 D：CUA/GUI 工具权限与任务契约（来自 `Wm1`）

- 候选机制：插件默认关闭、逐任务授权、scope/duration、最小工作区、系统键鼠默认关；任务契约写清目标/工具/禁止手段/停止点；能力以 MCP/适配器形式复用。
- 与现有对象映射：Adapter capability、ApprovalGrant 的 scope/expiry/max_uses、M2x sandbox；先补权限 checklist 与遥测，再评估 verifier。
- 不吸收：任务级完全权限与最小权限矛盾的做法；单次演示耗时/token 不作基线；GUI verifier 设计仍为开放问题。

## 共同进入条件

1. M3b 本地闭环（probation/adopted、Monitor、Rollback）与 M2x 前置交付，或有 owner 明确的新轨道授权。
2. 每项轨道单独写 proposal/ADR，附预算、回滚、权限与评测计划；不修改 M3 已有事件/对象语义。
3. 任何外部文章数字只作背景，不作为基线或验收阈值。
4. 先小规模 pilot/模拟并标注 `mechanism_demo`，再考虑扩大范围。

## 明确不做

- 不在 M3 内提前实现 durable runtime、多智能体、daemon、Knowledge Wiki 或 CUA adapter。
- 不新建第二套 eval/experience/proposal/approval store；不绕过 owner 签署与 scope-change。
- 不把文章中的 18.8 万状态机、852 题协议、Lean 数字、21 题基准、5% 写入丢失、43min/40M token 等当基线或安全证明。

## 未完成事项

- [ ] 等待 M3b/M2x 完成或 owner 明确授权后，按轨道 A-D 分别拆 proposal/ADR。
- [ ] 轨道 D 先补 CUA/DSH 权限 checklist 与遥测字段设计（不实现工具执行）。
- [ ] 轨道 C 先做知识复用频率与构建成本测量方案，再决定是否立项。
