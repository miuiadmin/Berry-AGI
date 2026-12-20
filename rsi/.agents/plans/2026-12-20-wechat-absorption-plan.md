# 微信 Agent/RSI/Workflow 文章吸收计划

Type: plan
Status: active
Updated: 2026-12-20

一句话说明：把 2026-12-20 第二批 7 篇微信文章的可用机制映射到 RSI 的 RES-1/M3 现有对象与 `rsi-eval-demo` 测试，分四批吸收；不改变 M3 本地单用户闭环边界，也不把文章中的自述/转述数字当作证据。

## 背景与来源

- 调研报告：[2026-12-20 微信 Agent/RSI/Workflow 文章研究](../research/2026-12-20-wechat-workflow-rsi-articles.md)（7 篇，全部量化声明已按【事实·文本】/【自述】/【转述】/【主张/推测】/【轶事】分级）。
- 现行契约：[RES-1 设计草案](2026-11-13-res1-design.md)、[M3 本地 RSI 闭环实施规格](2026-11-04-m3-rsi-loop-implementation.md)、[M2 外部宿主与评测实施规格](2026-11-04-m2-host-eval-implementation.md)。
- 本计划只把文章作为**设计输入与外部案例**；不把它们作为 benchmark、模型能力或 RSI 有效性证据。

## 吸收原则

1. **先协议与评测，后运行时**：优先吸收 verifier 自检、预注册内容契约、证据包、权限与写权限隔离、记忆治理原则；durable runtime、多智能体、Knowledge Wiki、CUA 适配等留到后续 scope-change。
2. **复用现有对象**：落点是 RES-1 的 Claim/统计/Verifier 协议与 M3 的 `FailureCase`、`Diagnosis`、`ProposalHypothesis`、`EvalContract`/`EvalReport`、`Attribution`、`GateDecision`、`ApplyRecord`、`ExperienceRecord`；不新建第二套 eval/experience/proposal store。
3. **数字一律降级**：文章中的内部实验数字、转述基准、单次演示耗时与 token 均只作背景，不得写进基线、claim 或 gate 阈值。
4. **未签项保持未签**：涉及 schema/owner 决策的字段只登记为吸收条款与待办，不在机械检查器中单方面实现。

## 吸收矩阵

| 文章 | 吸收内容 | 落点 | 批次 | 不吸收/边界 |
|---|---|---|---|---|
| `yeEJO`《算法、数据与 Infra 的年终思考：可规模化的 Verifier 是 RSI 的核心》 | verifier 自身是评测对象；实现侧变异测试；独立参照穷举 + 跨版本旧域零差分；换尺子双口径重评；预注册内容契约（预测改善切片/竞争解释/放弃判据）；高代价误判非对称风险红线；以平台运行记录核验实际执行 | RES-1 §4.2/§4.10/§5.1/§5.3/§9.7；M3 §4.1；`rsi-eval-demo` 自检测试 | 批 0/1（文档与自检） | 不采用其 18.8 万状态机、852/878 题协议与任何内部数字；不把它称为已签署标准 |
| `_gCP`《为什么 Durable Runtime 正在成为 Agent 运行基础设施？》 | 持久任务语义：幂等 requestId、检查点/等待条件、租约接管、结果 outbox 去重、外部副作用按业务标识核实、Brain–Hands 分离、上下文压缩保留原证据与版本引用 | M3 §4.1 作为未来映射；现有 event-sourced kernel、`result_unknown`/`reconcile`、ApprovalGrant 的语义参照 | 批 2 设计参照 / 批 3 scope-change | M3 不做 daemon、不做多智能体、不引入第二套审批；持久记录不是 verifier，续跑不是回滚 |
| `xlvv`《AgentScope Durable 把 Super-agent 架构带到企业级分布式场景》 | Router–Worker 异步委派、`start/list/get/update(STEER|ENQUEUE)/cancel/await`、结果按子 Turn ID 去重、预注册验收 + CI 外部 verifier 回调 | 同 `_gCP`；异步 Job 与预注册验收作为未来 M4/多智能体提案输入 | 批 2 设计参照 / 批 3 scope-change | 不在 M3 实现多智能体；文章构造案例与离线演示不构成性能/可靠性证据 |
| `Pc-jb`《Anthropic 开源官方知识库 Knowledge Wiki 架构设计剖析》 | 事实源/派生知识层/只读查询分层；source+as-of、`valid_from/valid_to`、CONFLICT 双保留、局部未见≠全局不存在；查询期不写回；单写者/追加日志/幂等合并；验证工作流真实执行 | `ExperienceRecord`/`ExperienceState`、研究文档规范、M3 §4.1 Consolidate 条款 | 批 0/1 原则吸收 | 不新建 Wiki 系统；不采纳约 5% 写入丢失为可接受；21 题基准与成本均为第三方转述 |
| `N0R4`《企业 AI 研发的闭环架构：Context Layer／Verify Loop／Team Memory》 | 交付证据包六要素；验证环境可操作/可观察/可恢复；Team Memory 人工评审 + 普适性过滤；人工门禁与事件驱动协作原则 | M3 Gate/Apply/Experience 条款；M2x 验证环境检查清单 | 批 0/1 原则吸收 | 不采用其定性乘法公式为量化模型；不把课程推广与无实证主张当证据 |
| `1JhA`《Anthropic分享内部1000个Agent攻破复杂长任务的最佳实践》 | 机器可验证目标、Git+SQL 共享状态、动态调度、递归任务树、独立无网络 VM、三层安全 | 未来多智能体/大规模编排提案 | 批 3 scope-change | 不进入 M3；单一形式化任务、预置 60 命题/47 引理、二手编译，不可外推到开放编码任务 |
| `Wm1`《5步打通DeepSeek新模GUI Agent，真绝了》 | CUA/工具权限 checklist：插件默认关闭、逐次授权、scope/duration、最小工作区；任务契约写清目标/工具/禁止手段/停止点 | Adapter/工具权限与任务契约条款；DSH/CUA 能力登记 | 批 0/1 checklist | 不采纳“任务级完全权限”与最小权限矛盾的做法；单次演示无对照，不作为能力基准；不含 RSI/多智能体/评测内容 |

## 批次与状态

### 批 0（已完成）

- 调研报告与证据分级：[微信文章研究](../research/2026-12-20-wechat-workflow-rsi-articles.md)。
- 本吸收矩阵与批次边界。
- 调研报告末尾补“对 RSI 的吸收映射（摘要）”。

### 批 1（本批已落地，不改变 M3 scope）

- RES-1 文档补充：预注册内容契约、换尺子双口径规则、非对称风险红线、实现侧变异与独立参照/旧域零差分、元评测执行核验。
- M3 文档补充吸收条款：预注册内容契约、证据包与执行回执、换尺子、非对称风险红线、经验/知识治理、未来 scope-change 边界。
- `rsi-eval-demo` 新增 `tests/verifier_selfcheck.rs`：旧域 fixture digest 快照、根必填字段删除 fail-closed 扫描、canonical 字段变更必须改 digest 或报错（并验证非投影字段不改 digest），以及独立参照（serde 自定义 visitor）对 duplicate-key scanner 的生成语料穷举对照。
- 提供可复现的 verifier 实现侧变异审计脚本 `crates/rsi-eval-demo/scripts/verifier_mutation_audit.py`；2026-12-20 执行结果为 4/4 killed（仅 `mechanism_demo`/`diagnostic_only`，不等于 oracle 强）。
- `rsi-eval-demo` README 补自检说明与文件登记。

### 批 2（待 M2/M3 实现，需 owner 签署）

- 已整理 owner 决策提案包：[微信文章吸收批 2 owner 决策提案包](2026-12-20-wechat-absorption-owner-decisions.md)（AD-1..AD-8，待逐项签署/退回/改选）。
- 按 owner 签署后的 schema 变更，把预注册内容契约、证据包、执行回执、非对称风险红线、记忆治理字段落到 `ProposalHypothesis`、`GateDecision`、`Attribution`、`ExperienceRecord`、`ApplyRecord`。
- 复用现有 M2/M3 对象；不建第二套 eval/experience/proposal store。
- 任何 schema 字段新增先走 ADR/owner 决策，不把批 1 的文档条款直接当作已实现。

### 批 3（M3 之后，另行 scope-change）

- 已整理候选轨道提案：[批 3 后续轨道提案](2026-12-20-m4-workflow-runtime-absorption-proposal.md)（轨道 A-D，待 M3b/M2x 或 owner 授权后分别拆 ADR）。
- Durable Runtime、Router–Worker 异步委派、Brain–Hands、Knowledge Wiki 构建/查询分离、CUA adapter、多智能体编排。
- 每项单独提案、单独评估与回滚；先完成 M3b 真实闭环与 M2x 前置。

## 明确不吸收（no-go）

- 不把 `yeEJO` 的 18.8 万状态机/852 题、`1JhA` 的 Lean 数字、`Pc-jb` 的 21 题基准/5% 写入丢失、`Wm1` 的 43min/40M token 当基线或证据。
- 不把 `1JhA` 的任务树递归当自我改进递归；不把 durable 记录/续跑当 verifier 或回滚。
- 不采纳 `Wm1` 的“任务级完全权限”；不照搬 `Pc-jb` 的并发覆盖模型。
- 不在 M3 中引入多智能体、daemon、第二套审批/经验/评测体系。

## 未完成事项

- [ ] 批 2：等待 owner 对 [批 2 提案包](2026-12-20-wechat-absorption-owner-decisions.md) AD-1..AD-8 的签署后，按签署结果落 schema/字段与测试。
- [ ] 批 3：M3b/M2x 完成或 owner 授权后，按 [后续轨道提案](2026-12-20-m4-workflow-runtime-absorption-proposal.md) 的轨道 A-D 分别拆 proposal/ADR。
