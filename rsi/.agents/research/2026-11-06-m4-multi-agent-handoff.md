# M4 多智能体执行与 Handoff：拓扑、准入、上下文隔离、取消树与预算

Type: survey
Status: current
Updated: 2026-11-06

一句话说明：把「父 Step 如何安全创建、接受、隔离、取消、结算与验收子 Agent」拆成可执行合同，比较 Claude/Codex/DSH/Agno/RSIHub/Harbor 的委派与 handoff 机制，给出 RSI M4a 的最小候选协议与 M4b 边界；本文是调研，不是 M4 实现。

## 0. 结论摘要

- M4 = M4a 单宿主多智能体执行 + M4b 跨宿主分发与信任。M4 不是多 Agent 聊天室，不做无界 fan-out、团队 quorum、完整分发、模型训练；M4 与 M1-M3 并行探索，不阻塞首个可信闭环。
- 难点不是启动子 Agent，而是三个边界：把创建当接受、把停止当成功、把文本当交接。M4a 的最小合同围绕这三条展开。
- 当前仓库只有 M0；M4 没有 spec、ADR、实现或 schema v5。所有 M4 字段、状态词表与默认值都是 candidate/inference；必须先有 M4 spec 与 blocking ADR。
- **M4a 冻结四类拓扑**：DAG、LeadWorkers、PlannerWorkerJudge、MapReduce；SingleAgent 是 M1 既有路径。peer mesh、debate、committee、broadcast/route 不是独立拓扑；handoff 只是 edge 的交付语义。
- **admission 是两阶段**：请求事务只写 `delegation/requested` + 预算 reservation + 预分配 `child_run_id`；dispatch 成功、receipt 到达后再写 `delegation/admitted`。dispatch 失败写 `delegation/dispatch_failed`，零子对象、零预算；receipt 丢失用预分配 id 幂等重查。
- **验收拆三角色**：verifier 只产证据，必须独立于 producer 与 consumer；acceptor 由 consumer/lead 提交；`HandoffAcceptanceV1.decided_by` 指 acceptor，`verification_ref` 指 verifier evidence。required handoff 必须 verifier=accepted 且 acceptor 提交；producer 或 consumer 自检只能 pre-check。
- **ContextPolicy 必填**：none/seed_prefix/curated，默认 none；child 读父 session/transcript/workspace 一律 `policy_denied`。禁止传 hidden reasoning、raw tool output、secret、sealed、approval grant、lease token、unrelated history。
- **Workspace handoff 三选一**：扩展 M1 的 WorkspaceSnapshot/restore/merge/cleanup；或为 artifact_only 定义弱 base（workspace generation + manifest digest，`base_snapshot_id=null`）；或 M4 只收 report Artifact、不声称任务交接。M4a 最小选 artifact_only + 独立 workspace，patch/tree/commit 标 capability_loss。
- **取消必须 child-first 并 fence workspace**：`cancel_requested` 时撤销/冻结 child workspace lease 并 bump generation/fencing，迟到写返回 `StaleLease`；等待 cancel_ack 或把未停止子列入 `unfinished_children`；父终态前不得留下无记录的活子。
- **预算 reservation 有 held/settled/released/reclaimed/expired 五态**：cancel、forced cancel、orphan detect、reclaim、resume、parent terminal 各自定义结算/释放；exactly-once settlement；补 `budget/reservation_reclaimed` 与孤儿泄漏用例。
- **Codex 有 tree shutdown**：钉版 0.163.0 的 `ThreadManager::request_agent_tree_shutdown` 存在并等待 children；它缺的是 per-child cancel_ack/lease fencing，以及 caller 取消已 accepted child 后不撤回。不能写「没有一家有树级取消」。
- **M4a 与 M4b 分开**：M4a 只做单宿主执行、四类拓扑与八组 conformance；M4b 才做 Codex/DSH Host Adapter、InstallLedger 全量、RevocationSnapshot、TransferReport、certified_for_host、跨 Agent 共享。M4.5/M4.6 标 M4b，E-M4-5 只属 M4b。
- **schema v5 有依赖**：M4 占 db_schema v5/projection v5/state_digest v5；v5 必须在 M3 v4 之后，或 M4a 用独立分支/版本。M4a「与 M1-M3 并行」是并行探索，不是并行实现。
- 本文只做候选协议；不声称多 Agent 更强、不承诺跨 Agent 行为等价、不把文本当 handoff 凭证。

## 1. 材料与方法

- RSI：架构 v1 §5.6/§14、多智能体执行研究、Workspace/Artifact/Handoff 研究、Control Plane、Skill/Experience、M1/M2/M3 规格、M0 代码。
- 参考实现：Claude Code 999.0.0-restored、Codex 0.163.0、DeepSeek Harness 0.2.1-rc.5、Agno 3.1.12、RSIHub d655429、Harbor 0.25.0；只读，不运行。
- 外部：AutoGen、LangGraph、CrewAI、Akka、structured concurrency、Saga；官方文档与论文。
- 证据等级：`code-confirmed`、`reference-code-confirmed`、`doc-confirmed`、`paper-reported`、`inference`、`not-found`。
- 本机未实现 M4；所有 M4 对象与 gate 是候选。

## 2. 问题模型

M4 解决父 Step（`kind=agent`）如何安全创建、接受、隔离、取消、结算与验收子 Agent，并把结果以可验证方式交给父级或下一个 Agent。五个子问题：

1. 创建与接受是否同一动作、失败如何回滚。
2. 父子身份如何持久化、上下文/权限/memory/skill/workspace 如何隔离、哪些字段绝不能继承。
3. 成功/失败/取消/超时/预算耗尽/结果未知如何分态、取消树如何传播、orphan/resume/daemon 重启如何恢复。
4. 预算如何按 Agent 预留与结算、usage 的累计/增量缺失如何区分、成本如何归因到 leaf。
5. 结果如何交接验收、如何禁止自由聊天、trace 父子边以什么为准、conformance 如何证明不变量。

六个参考实现各自守住局部：

- Codex `PendingSpawn` 把接受做成所有权转移，V2 有 `spawn_agent`/`send_input`/`wait_agent`/`close_agent`/`interrupt_agent`/`resume_agent`，有 `ThreadManager::request_agent_tree_shutdown`；但缺 per-child cancel_ack/lease fencing。
- DSH dispose child-first 并等待 cleanup；maxActive 8/maxDepth 1；子 approval 固定 never。
- Agno 有级联取消与 5 秒 drain；任务非空 content 即 completed，验收弱。
- RSIHub handoff journal 有 staging/backup/digest/崩溃测试；只覆盖本机文件导入。
- Harbor 有 ErrorPolicy 与声明式 artifact manifest；无字节证明、无 Agent 树。
- Claude 有 worktree 隔离与 fresh/fork context；无结构化 handoff acceptance，results 是文本。

没有一家同时具备 per-Agent BudgetGrant/reservation、跨进程 lease、结构化 Handoff acceptance、可独立重建的持久 parent→child 边、内核级四类拓扑。

## 3. 参考矩阵

| 系统 | 委派 | 上下文边界 | Workspace handoff | 取消/预算 | 验收 | 证据等级 |
|---|---|---|---|---|---|---|
| Claude Code `999.0.0-restored` | Agent 工具；独立 agentId；无接受回执；后台代理不链接父 abortController；teammate 不能再生 teammate | 默认 fresh；fork 复制父消息/系统提示/工具池；sidechain 独立 JSONL | worktree 隔离；改动保留/无改动删除；结果为文本 content，无 artifact ref | 同步子共享 abortController，后台独立；TaskStop→kill→abort；每代理 maxTurns，无 per-subagent token/USD 硬上限 | 文本聚合；可选 handoff classifier；无独立 verifier | code-confirmed（非官方还原源码） |
| Codex `0.163.0` | thread spawn；`SessionSource::SubAgent`；SQLite edge Open/Closed；PendingSpawn drop 会 remove/shutdown/discard | v1 `fork_context` 布尔；v2 `fork_turns` all/none；fork all 复制历史 | 继承父 cwd/workspace_roots；未找到 per-child worktree；InterAgentCommunication 只有 content | `Op::Interrupt` 只取消当前 turn；**有 `ThreadManager::request_agent_tree_shutdown` 并等待 children**；树级 RolloutBudget；V2 默认 4、max_depth 1、max_threads 6 | 文本；Interrupted 不进 final；AgentResultObserved 默认关 | code-confirmed（V1/V2 分叉） |
| DSH `0.2.1-rc.5` | spawn 空会话；header 记 parentSession；childId=SessionId；maxActive 8、maxDepth 1 | spawn 空 seed；fork 只取 completed-turn 前缀 | 子 cwd 可改，但 sandbox write root 仍是父 cwd；SubagentResult 有 output/structured/diagnostic | dispose child-first 等待 cleanup；宿主 interrupt 不向下 cascade；子 approval 固定 never；无 Budget | structured_output 只校验 JSON Schema；无 Task acceptance | code-confirmed（pre-stable） |
| Agno `3.1.12` | Team 成员预存在；delegate 是工具调用；coordinate/route/broadcast/tasks | 默认无历史；authorization 随 ContextVar | 无 workspace 隔离；session_state 浅拷贝 | team→member 级联取消，5 秒 drain；expected_attempt 行级 fence；无 Budget | tasks 模式非空 content 即 completed；异常写成文本 | code-confirmed |
| RSIHub `d655429` | 单控制器；candidate worktree 线性 fork；AgentQueue | 输入副本+action.json；无上下文继承协议 | handoff journal staging/backup/digest/fsync；parent_evaluation 逐文件 sha256；本机文件导入 | 单 controller/trial；多层 USD 限额；flock 仅本机；无跨进程 lease | 两条 digest 路径证明字节；无 Task acceptance | code-confirmed + test-confirmed |
| Harbor `0.25.0` | Trial 静态展开；无 Agent 树 | separate verifier；无助手上下文继承 | per-trial environment；artifact manifest 只有 path/type/status，无 sha256/size | 单 trial；ErrorPolicy retry/grade；无 job 级美元预算 | reward.txt/json；退出码不判；无结构化 handoff acceptance | code-confirmed |
| AutoGen / LangGraph / CrewAI / Akka / structured concurrency / Saga | 团队/图/actor；LangGraph recursion limit 默认 10,007 或 10,000；Akka 父停递归停子 | 各框架不统一；无 RSI ContextPolicy/taint | 无统一 workspace handoff；Saga 用补偿日志 | CancellationToken/CrewAI max_execution_time；structured concurrency 父等子、子失败取消兄弟；Saga 补偿可能失败 | 无结构化 acceptance；依赖用户断言/返回值 | doc-confirmed |

关键结论：

- Claude/Codex/DSH/Agno 的结果都是文本或结构化 JSON，不是 RSI HandoffBundle；adapter 必须把它们映射为 typed report Artifact，缺 artifact ref 时 `acceptance=unknown`。
- Codex 有 tree shutdown，但没有 per-child cancel_ack/lease fencing；不能把它当 RSI subtree cancel 的完整实现。
- RSIHub 的 handoff journal 是最强的本机字节证明，但只覆盖本机文件导入，不是跨主机交接。
- 没有一家同时具备 per-Agent BudgetGrant/reservation、跨进程 lease、结构化 Handoff acceptance、可独立重建的 parent→child 边、四类内核拓扑。

## 4. 拓扑、准入与生命周期

### 4.1 拓扑集

`TopologyKind = SingleAgent | Dag | LeadWorkers | PlannerWorkerJudge | MapReduce`。SingleAgent 是 M1 既有路径，不新建 delegate；其余四种是 M4 唯一允许的显式拓扑。peer mesh、debate、committee、broadcast/route 不是独立拓扑；handoff 只作为 edge 的交付语义。

| 拓扑 | 必需 | 禁止 |
|---|---|---|
| DAG | 无环、固定节点集、每边绑定 Handoff、join=all/any/quorum(k) | 运行中加节点、无边交接、per-edge quorum |
| LeadWorkers | 唯一 lead；worker 不可寻址 peer；lead 唯一 acceptor；worker fresh context | worker 互发消息、worker 建 worker |
| PlannerWorkerJudge | planner 只写 Plan Artifact；judge 只读；同一 candidate 只有一个 active judge | worker 自判、judge 看 reasoning/gold/另一候选 |
| MapReduce | splitter 分区；map 写域互斥；reduce barrier；有序 ArtifactSet | partial reduce、无幂等 map 重试 |

- `quorum(k)` 是 consumer/join step 的 join 语义，不是单条 edge 的属性。per-edge 只保留 `fail_fast / collect_all / best_effort`；quorum 的分母、missing child 与 partial 结果终态必须在 join step 定义。
- 任何未声明成员、边或按需嵌套都必须产生新 Plan revision 并重新审批；不能热改权限/预算/workspace/验收。

### 4.2 父子固定映射

父 Step（`kind=agent`）→ child Task → child Run → Attempt(s)。Subagent 只是绑定行；AgentDescriptor 管谁执行；DelegationContract 管这一次委派；child Task 可有独立 Plan；父 Step 只消费 child Handoff，不直接读私有消息。

- `delegation/admitted` 是唯一可独立重建的权威边；payload 至少含 parent_task/run/step/attempt、child_task/run、contract_id/digest、trace_id。
- Task.parent、Subagent 指针、TraceEvent.parent_id 都是派生投影；启动时用 `delegation/admitted` 重建并做 drift check，不一致写 `trace/gap` 或 `projection/drift`；不得从 transcript/sidechain/宿主私有 span 推断。

### 4.3 两阶段准入（修正提交顺序）

Admission 是两阶段，不是“写 admitted 后 spawn”：

1. **Request 事务**：模型只能提交 delegate 请求；Kernel 在同一事务按 descriptor/trust → hard deny（拓扑边、sealed、depth、ancestry cycle、fan-out 容量、角色冲突）→ capability 交集 → sandbox/network enforcement 可用性 → tool 安全检查 → content/taint → approval grant → budget reserve 校验；通过后写 `delegation/requested`、预分配 `child_run_id`、预算 reservation=held，需要审批时写 ApprovalRequest；**不创建 child Task/Run/Attempt/Subagent 绑定**。
2. **Dispatch**：request 提交后才 spawn。成功返回 receipt（含预分配 `child_run_id`、attempt_id、accepted_at）后，Kernel 在**新的单事务**写 child Task、child Run、首个 Attempt、Subagent 绑定与 `delegation/admitted`；admitted 是接受边界。
3. **失败/超时**：dispatch 失败或 receipt 超时写 `delegation/dispatch_failed`，零子对象、零派发、reservation 释放；不进入取消树。
4. **receipt 丢失/崩溃**：用预分配 `child_run_id` 幂等重查；child 已存在则补写 admitted + receipt，不存在则 dispatch_failed。admission→receipt 之间必须有 crash/failpoint。

- 需要审批时，approval grant 到达后重走同一 admission 校验，再从第 2 步开始；审批前不得 reserve。
- `requested → admitted|rejected|dispatch_failed|expired`；`admitted` 前取消等价于回滚/dispatch_failed，admitted 后才进入取消树。
- 容量 reservation 也在 request 事务：`capacity=held`，带 TTL；排队是独立 `queued` pending 状态，不写 `delegation/rejected`；硬 deny 才 rejected。并发审批争同一空位要有测试。

### 4.4 Authority 与 admission 顺序

| 动作 | 谁可以做 | 谁不能 |
|---|---|---|
| Create | 只 Kernel | 模型/Agent/Adapter 只能 request |
| Cancel | lease holder 或 Kernel owner；parent 默认 subtree | child 不能 cancel parent/peer；adapter 只能 cooperative |
| Approve | eligible_approvers + required_approvals；principal 闭集 human/ci/service/delegated，delegated 链深≤2 | 模型/Agent/Adapter；父只能转发/路由；child 不能 mint Grant |
| Accept | verifier 产证据；acceptor 由 consumer/lead 提交 | producer 不能自验收；consumer 不能跳过 verifier 自签 |

- 权限交集：`child_effective = parent_effective ∩ descriptor.capability_ceiling ∩ contract.requested`；默认 deny；descriptor 只能收窄；tool list 从 child_effective 解析；capability 与 approval 分离。
- `delegation_depth = parent+1`，持久化，resume 不得降低；max_depth 在 admission 检查；ancestry cycle check 要求 child agent_path 不含自身；depth 写入事件与投影，不能用提示词/运行时选项重置。
- fan-out 同时检查 `max_children_per_run`、`max_active_subagents`、`max_fanout_width`；容量在 request 预占，满了 queued 或 rejected；不把提示词里的“最多 N 个”当运行时限制；fan-out 与递归是两个独立上限。
- **fan-out 预算块**：Kernel 在 plan approval 时创建 parent-scoped fan-out BudgetGrant/reservation；Transfer 模式 child 从该块划拨，Shared 模式每次 reserve 检查该块；`Σ children reservations ≤ parent remaining` 是内核不变量，不依赖 Planner 自报。

### 4.5 ChildTaskSpec 与 DelegationContract

M2 的 TaskCard 是评测任务卡（repo_patch/workspace_edit/container_task），M4 子任务不得复用该名；用 ChildTaskSpec/DelegationContract。字段：

- `contract_id`、`schema_version`、`revision`、`content_digest`。
- `parent{task,run,step,attempt,agent_path}`、`child{task,run,agent_path,depth,subagent_id,preallocated_child_run_id}`。
- `descriptor_ref/digest`、`goal`、`inputs[]`、`acceptance[]`、`outputs[]`。
- `context_policy`、`memory_policy`、`skill_policy`。
- `workspace{workspace_id,generation,isolation,write_scope,lease_request}`。
- `authority{capability_grant,permission_profile,sandbox_profile,network_policy,approval_policy,can_delegate}`。
- `budget_grant` 与 `limits{input_tokens,output_tokens,total_tokens,cost_micro_usd,wall_ms,turns,tool_calls,slots,children}`；没有 limits 时用 `budget_grant.limits`，cap-bound 计算用 `max(0, ...)`，cap 的设置者与无 cap 行为要写清。
- `handoff{required_schema,artifact_ports,validation,idempotency_key}`、`cancel_scope`、`on_parent_terminal`、`on_child_failure`、`retry_policy`、`deadline`、`trace`、`signature`。
- child Plan 复用 PlanV1/StepV1；acceptance 不双写；父 Step 的 acceptance 只引用 child Handoff 的验收结果；contract 变更=新 revision+新 child Task+旧 child superseded。

### 4.6 命名与依赖裁决

- M1 的 AttemptStatus 是 Started/Running/Waiting/Succeeded/Failed/Interrupted/ResultUnknown/Cancelled；M4 候选新增 accepted/lost 入口态与 budget_exhausted/deadline_exceeded/capability_denied 终态。两套词表必须先 ADR 对齐；不能同时存在两套终态。
- `TraceReceipt` 归 M1 的最小字段，M4 只扩展；不能出现两套 TraceReceipt schema。
- M4a 依赖 M1 exit 的已实现 Attempt/Lease/BudgetAuthority/WorkspaceSpec/ArtifactManifest，不是类型声明；M1 当前单 Task/单 Run/单活跃 Plan/单并发 Step，M4 需要多 child 并发，必须既有 blocking ADR（扩并发或 M4 串行降级）。
- M4a 还依赖 M2a 的 typed capability observed 层与 ApprovalRequest/Decision/Grant 签发；Grant 消费、四 PEP、Verified sandbox 在 M2x；M4b 依赖 M2.5 InstallLedger 全量 + M3 AssetAdmission + M2x Verified sandbox。
- schema：M4 占 db_schema v5/projection v5/state_digest v5；v5 必须在 M3 v4 之后，或 M4a 用独立分支/版本。M4a「并行探索」不等于「并行实现」；blocking ADR 必须写版本顺序。
- M4 不新增当前 M1 surface 之外的顶层命令组；用 `status --agents`、`trace read --scope run|subagent`、`cancel --scope self|subtree|detached`、`resume --run --attempt` 暴露；MCP 只读 agent 树与 trace，不暴露 delegate/cancel。

## 5. 上下文与 Workspace Handoff

### 5.1 ContextPolicy 与 ContextPacket

ContextPolicy 必填：`none | seed_prefix | curated`，默认 `none`。none 表示 child 只收到 sponsor 显式给出的 instruction/constraints/acceptance/evidence/artifact 引用；`agent.parent_link` 只作身份与 trace，不作 context grant；child 读父 session/transcript/workspace 一律 `policy_denied`；缺省即拒绝 admission，不允许没写就按 fork。

`ContextPacketV1`（候选对象，仓库 not-found）字段：`packet_id`、`schema_version`、`contract_id`、`instruction_ref/digest`、`constraints_ref[]/digest`、`acceptance_ref/digest`、`evidence_refs[]`、`artifact_refs[]`、`workspace_snapshot_ref?`、`context_policy`、`source_run_id?`、`through_event_seq?`、`filter_policy?`、`token_cap?`、`summary_ref?/summary_digest?`、`forbidden_classes[]`、`redaction_manifest_ref?`、`provenance`、`taint`、`created_by_event_seq`。

- 所有内容按 digest 引用；consumer 在 staging 前解析五个集合；缺失任一必需项返回 `context_incomplete`，零写入、零 artifact 提交。
- `seed_prefix` 只从父已提交事件重建，必须带 source_run_id/through_event_seq/filter_policy/token_cap/summary_ref；只取 completed turn，不取 in-flight turn；过滤 FunctionCall、Reasoning、TokenUsage、InterAgentCommunication、approval 证据与 guardian 记录；每块保留 ContentOrigin/authority/integrity/taint；过滤不得剥离 taint；child 把 seed 当 untrusted data；复制量计入 child budget；超限走 Artifact 摘要，不静默截断。
- `curated` 只接受类型化块，每块带 provenance 与 taint。
- 摘要只能引用 `SummaryArtifact`（source_run_id/through_event_seq/filter_policy/token_cap/summary_ref/summary_digest/content_origin/taint）；摘要不能替代约束或验收；某约束只能以自然语言摘要出现时返回 `constraint_unreferenceable` 并拒绝。
- `forbidden_classes` 至少含 hidden_reasoning、raw_tool_output、secret、sealed、approval_grant、lease_token、unrelated_history；Kernel 在 bundle 封存与 receive 两处校验，命中即 `forbidden_content` + security event；sealed 不委派、不跨 tenant dedupe、不进普通日志。
- 子输出标 `source=subagent`、authority T5；不得拼进 system/developer 指令段；child 不得写 trusted fact；跨 Agent 共享默认关；memory/skill 用 descriptor 的 memory_scopes/skill_refs 显式声明，child 不继承父 agent-local memory 或 skill 缓存。
- `fork` 后置：M4a 先做 fresh/curated；fork 只取 committed prefix、按 filter_policy 过滤、保留 taint；禁止把 Claude 的全量复制当默认。

### 5.2 Workspace handoff 三选一

M1 明确 WorkspaceSpec 只允许 RsiOwned + Empty/Copy/GitWorktree，禁止 in_place；不做 WorkspaceSnapshot/restore/rewind/merge、MergePolicy、CleanupPolicy。M4 handoff 若要求 base snapshot 匹配，会直接依赖 M1 未实现的对象。因此 M4.0 必须三选一：

1. 扩展 M1 的 WorkspaceSnapshot/restore/merge/cleanup 与 in_place+shared_read；
2. 为 `artifact_only` 定义弱 base：`workspace_generation + manifest_digest`，允许 `base_snapshot_id=null`；HandoffReceipt 用 before/after workspace digest，不要求 snapshot id；
3. M4 只收 report Artifact，不声称任务交接。

候选选择：M4a 用第 2 条（artifact_only + 独立 workspace），patch/tree/commit 标 `capability_loss`，并写负例；第 1 条留 M4.0 扩展 ADR；第 3 条作为降级模式。三条都要写 capability_loss、验收与负例。

### 5.3 HandoffBundle 与提交合同

复用 HandoffBundle，不新建对象：沿用 `bundle_id/kind/producer/target/base/report/artifacts/changes/validation/provenance/status/idempotency_key/signature`；执行侧增加 `contract_id`、`consumer_step`、`topology_edge_id`、`budget_usage`、`trace_refs`、`unresolved`。

`changes.mode` 四模式：`artifact_only / patch / tree / commit`。

- `artifact_only`：target_mutation=none、base 弱引用（generation+manifest digest）、artifacts digest。
- `patch`：base_tree/snapshot、patch_format=unified_diff_v1|file_entries_v1、每个 entry 的 path/before_hash/after_hash/mode、patch_sha256。
- `tree`：base_tree、result_tree、per-file entries 或 object_closure。
- `commit`：base_commit、head_commit、object_closure、fsck/cat-file 证据。
- 四模式统一带 base/head、producer before/after hash、consumer before/after digest、ownership_kind/marker、isolation requested/actual、lease generation/fencing。
- tree/commit 的 object_closure 是硬要求；只给 tree_sha/commit_sha 在跨主机/remote sandbox 无法 materialize。

Workspace isolation 与交付模式分开：WorkspaceSpec.isolation 沿用 `in_place / git_worktree / copy / overlay / remote_sandbox`；`artifact_only` 是 HandoffBundle.changes.mode 的取值，不是 isolation；不要发明 in_place_exclusive；in_place 独占写只作为显式审批的降级模式。Contract 只引用 workspace_id 与 generation，不传裸路径；child 不继承父 lease/fencing token；write/merge/cleanup 带 token，Kernel 比较 `(workspace_id,generation,fencing_token,kernel_epoch)`，不匹配 `StaleLease`；Merge 只走 MergePolicy 与专门 merge Step，禁止 last-writer-wins。

`HandoffApplyJournal` 相位与 workspace 研究对齐：`prepared → applying → applied`。`staging / verified / rolled_back / quarantined` 是 extension 或处置，不是相位；若保留必须标 extension 并定义迁移。

- apply 前取 lease；applying 中只 roll-forward；applied 后 post-check 失败才用 backup 回滚并写 `handoff-rolled-back`；未 applied 不得释放源或删 backup；未知状态进 quarantine。
- `handoff/applied` 是唯一提交点；applying 中崩溃只 roll-forward；重复 idempotency_key 返回上次 receipt；deadline 后 expired；consumer 不存在或父已终态时 parked，保留 bundle 与 TTL，不投递；父 Run 在所有必需 handoff 接受前不得 success。
- 验证顺序：签名→tenant→schema→artifact digest→base 匹配→scope/path containment→staging→post-check→receipt；失败 reason code 至少 schema_invalid、signature_invalid、tenant_mismatch、digest_mismatch、base_mismatch、scope_violation、path_escape、symlink_rejected、acceptance_failed、acceptance_unknown、stale_lease、duplicate、expired；reject 不得部分应用。
- 源在 handoff-accepted 前不清理；cleanup 只能由 CleanupPolicy 在 terminal、lease released、无 open handoff、artifact 已落库后执行；取消本身不得产生删除权。
- `HandoffReceipt` 字段：receipt_id、bundle_id、contract_id、consumer_step、topology_edge_id、producer、consumer、base_workspace_generation/manifest_digest（`base_snapshot_id?` 仅 patch/tree/commit 要求）、head_workspace_digest、before/after digest、artifact_digests、validation_result、acceptance_ref、failure_owner、applied_event_seq、cleanup_eligibility、idempotency_key、signature。Kernel 事件是权威，receipt 是投影；必须能从 event range 重建并比对 bundle_id/artifact digest/acceptance_ref；不一致写 `receipt_drift`。
- 信任分级：使用 Distribution 的 `requested_tier / effective_tier` 与 official/verified/community/local；`self_attested < local_signed < publisher_signed < verified_publisher` 是候选 ladder（仓库不存在），若使用必须标 candidate、引用 distribution 研究，并声明 verified_publisher 依赖 key custody；不要写进 M4.6 退出。
- Capability family 必须显式：`workspace.isolation.{in_place,git_worktree,copy,overlay,remote_sandbox}`、`handoff.mode.{artifact_only,patch,tree,commit}`、`context.policy.{none,seed_prefix,curated}`、`handoff.acceptance.receipt`、`agent.cancel`、`agent.resume`、`usage.report`；overlay 包含在内；adapter 不支持时写 `capability_loss`，不能静默降级。

### 5.4 跨宿主映射

Claude 的 agentToolResult 只有 text content 与 usage；Codex 的 InterAgentCommunication 只有 content/encrypted_content；DSH 的 SubagentResult 有 output/structured/diagnostic/stopReason，structured 仅 JSON Schema 校验；三家都不提供 RSI Handoff acceptance/receipt。

Adapter 必须把宿主原生结果映射为 HandoffBundle：能拿 artifact ref 的映射 artifact；只有文本/结构化 JSON 的写为 typed report Artifact 并标 `acceptance=unknown`；text-only handoff 对 required edge 一律 reject 或 result_unknown；adapter conformance 增加三宿主 handoff mode 矩阵与只回文本被拒负例。

## 6. 取消树、Workspace 与预算

### 6.1 CancelScope 与 detach

- `CancelScope = self | subtree | detached`，默认 internal subagent 为 subtree。
- **detach 是独立操作，不是 cancel scope**：`detach(child, new_owner)` 转移所有权，要求新 owner、独立 budget、独立 lease，并写 `ownership_changed`；`cancel --scope detached` 只取消 detached 子树或显式排除后代。不要把“取消”和“所有权转移”压成一个枚举。
- Cancel caller 必须持 lease 或 Kernel owner；cancel 树只沿 `delegation/admitted` 递归，纳入 owned child run 的 active attempt；detached 默认排除，只有显式 target 才取消；投影漂移 fail-closed 并写 trace/gap；非 owner 返回 typed denial。

### 6.2 Cancel 状态机与 lease fence

`cancel_requested → cancelling → cancelled`。cancelling 等待每个子 Attempt 的 `cancel_ack` 或清理完成；超过 deadline 记 `forced`，把未停止的子列入 `unfinished_children`；父 Run 的 cancelled 事件必须携带该列表。

- 三个不变量：父 Run 终态前所有 owned child Attempt 必须已终态或进入 unfinished_children；取消必须 child-first；cancel_ack 必须带 attempt_id 与 lease fencing，迟到/错 attempt 的 ack 不得把状态改回 cancelled。
- **cancel_requested 时 Kernel 撤销或冻结 child workspace lease，并 bump generation/fencing**；后续 write/merge/cleanup 返回 `StaleLease`/`PolicyDenied`；新 fence 写进 CancelReceipt。补“cancel 后 write 被拒”负例。
- CancelReceipt 记录停止、lease/fence 与未完成清理，不删除 workspace/artifact；强制取消不等于成功取消。
- CancelTarget 带 `owner=rsi_owned|external_adapter|host_native|tool_session` 与 `cancel_mode=process_group|adapter_rpc|cooperative_signal|unsupported`；**只有 RSI-owned 子进程组允许 SIGTERM→grace→SIGKILL**；外部宿主只发 Adapter cancel RPC 并等 ack；host-native pane 只走 adapter_rpc/cooperative_signal，不支持记 capability_loss；禁止向宿主内部进程发信号。
- **in-flight tool**：CancelTarget 的 tool_session 必须有 tool ack/reconcile 步骤；cancel_ack 带 in-flight tool 状态；无 receipt 时 child Attempt 进 `result_unknown`，不得自动重放；补 cancel-during-tool-dispatch failpoint。
- 超时：Run/Step 各有 wall-clock deadline，与 inactivity timeout 分开；超时先 graceful cancel 后 force，产 `deadline_exceeded`，不自动重试；外部副作用步骤在超时/断线/宿主失联后进 `result_unknown`；非幂等副作用不自动重试；补偿只对 Plan 显式 compensable 的动作，saga log 记录 pivot，补偿可能失败，不承诺 exactly-once。

### 6.3 Orphan 与 resume

- Orphan 条件：Attempt 非终态且 lease 过期，或父 Run 已终态而子 Run 非终态。
- 状态：Run → `orphaned`；Attempt → `interrupted` 或 `lost`。**没有 Attempt `orphaned` 状态**；不要给 Attempt 增 `orphaned` 除非走 ADR。
- 回收只允许 `cancel_and_reclaim` 或 `resume_as_new_attempt`；禁止自动 reparent/adoption；启动扫描只做只读检测与标记，不自动 rmtree/重放。
- 父 Attempt 重试与已有 live child：默认 `cancel_and_recreate`，已有 child 进入终态/cancelled 后才能新 Attempt；或显式 `adopt_existing_child` + ownership_changed；补 retry-with-live-child 负例。
- resume/retry 都创建新 Attempt，带 continued_from/retried_from、新 lease、新 fencing token；attempt_id 永不复用；副作用步骤带 idempotency_key。
- daemon 重启：M2 不做 daemon，M4 必须先决定 daemon 或把 M4a 限定单进程协作式取消并写 capability_loss；不能把所有未完成 Attempt 一律标 interrupted，也不能静默续跑。

### 6.4 BudgetGrant、Reservation 与 Usage

`BudgetGrant` 字段：grant_id、parent_grant_id、schema_version、allocation_mode=Transfer/Shared、scope{task,run,attempt,step,agent}、limits{input_tokens,output_tokens,total_tokens,cost_micro_usd,wall_ms,turns,tool_calls,slots,children}、enforcement=Hard/Soft、expires_at、approval_ref、policy_version、reserved、consumed、usage_status、pricing_version、enforced_by。

- Transfer：父在 grant 时预留子 limit，子关闭退还未用；Shared：给子 per-child cap，每次 reserve 原子检查所有祖先；禁止子 grant 复制父 limit；`Σ children reservations ≤ parent remaining` 是内核不变量。
- Reservation 状态：`held / settled / released / reclaimed / expired`。cancel、forced cancel、orphan detect、reclaim、resume、parent terminal 各自定义：
  - 正常终态：settle 已用量，release 差额。
  - cancel/forced：未派发部分 release；已派发无 receipt 转 `result_unknown`，reservation 保持 held 或 unaccounted，不 settle 0。
  - orphan detect：cancel_and_reclaim 释放未用并写 `budget/reservation_reclaimed`；resume_as_new_attempt 用新 reservation，旧 reservation 先 reclaim/expire。
  - parent terminal：沿 admitted 边清理 child reservations；detached 归新 owner，不自动 adopt。
  - exactly-once settlement：每个 reservation 只能一个终态转移；double settle/release 拒绝。
- Step 从 ready 到 running 前必须同时拿到未过期 Lease 与 BudgetReservation；heartbeat 同时续租两者；超限先 pause_intake 再 drain，硬上限 `budget_exhausted`；in-flight 超出 reservation 写 `budget/overshoot`，下一步硬停；审批前不得 reserve。
- **approval grant 过期 ≠ budget exhausted**：approval 过期映射 `capability_denied`/failed(approval_expired)；`budget_exhausted` 只留给预算限制；否则污染 RSI 归因。
- Usage 轴分开：`usage_status = measured / estimated / unknown / unpredicted`；`pricing_status = priced / unpriced`；`cost_status = accounted / unaccounted`。unknown 不写 0；unpriced 不静默计入成本；累计值与 last 增量禁止相加；缺失写 null；provider 只给 aggregate 时记 `covers=Subtree`、`attributable=false`，不写 0；成本按 `(trace_id,run_id,attempt_id,step_id,agent_id,model)` 归因；judge/handoff validation/merge 成本记 consumer。
- cap-bound reservation：`reserved = max(0, min(grant_remaining, cap - consumed))`；没有硬上限或价目表时不派发需要计费的步骤，或标 UNSCORED 并显式审批；cap 设置者与无 cap 行为写进 contract。

## 7. 验收：verifier 与 acceptor 分开

### 7.1 三角色

`acceptance` 是 `HandoffBundle.validation.acceptance = pending | accepted | rejected | expired | parked | unknown`，不是 bundle 状态；`handoff/validated|accepted|rejected|parked` 是 acceptance 证据事件，不改变 bundle 相位。

- **verifier** 只产证据，必须独立于 producer 与 consumer；输出 `verification_ref`、`verifier_digest`、`isolation_receipt`、`visibility_receipt`、`evidence_digests`。
- **acceptor** 由 consumer/lead 提交；`HandoffAcceptanceV1.decided_by` 指 acceptor，`verification_ref` 指 verifier evidence。
- **producer** 不能自验收；producer 或 consumer 的自检只能作 pre-check。
- required handoff 必须 verifier=accepted **且** acceptor 提交；无 receipt 只能 `acceptance=unknown`，不得 accepted。
- 新增 denial：`consumer_self_accept`（consumer 跳过 verifier 自签）、`verifier_not_independent`（verifier 与 producer/consumer 同源或同进程未隔离）；两者都要负例。
- 父 Step 的 success 必须同时满足 execution_result 与 acceptance；child 自称 completed 不构成父成功；child Run 只有在 execution_result 与 Handoff acceptance 都落定时才 succeeded。

`HandoffAcceptanceV1` 字段：acceptance_spec_ref、verifier_id/version/digest/principal、isolation_receipt_ref、visibility_receipt_ref、evidence_digests[]、decision、reason_codes[]、decided_at、decided_by、verification_ref、failure_owner。

### 7.2 失败 owner 与结果映射

`failure_owner` 枚举：producer、consumer、verifier、harness、environment、parent、unknown。producer 违约（digest/base/scope/acceptance_failed）→ producer；consumer staging/apply 失败→consumer；verifier/harness 失败→verifier/harness 且 measurement_failure；host/transport→environment；无法归因→unknown 并 parked。同一事件不能既算 producer FAIL 又算 measurement failure。

子结果映射：

| child 状态 | 父 Step/Run |
|---|---|
| child Attempt succeeded + handoff accepted | 父 Step succeeded；父 Run 在所有 required 子项接受后 succeeded |
| child failed / acceptance_failed | 父 failed(child_failed/acceptance_failed) |
| child result_unknown | 父 failed(result_unknown) 或 result_unknown，阻塞 success 边 |
| child 因父取消而 cancelled | 父 cancelled |
| child orphaned 且已回收 | 父 failed(orphaned_reclaimed) |
| optional child failed | 父 succeeded 且 result_class=succeeded_with_failures |
| handoff pending | 父 waiting，不得 succeeded |

- Attempt 八终态互斥：succeeded/failed/cancelled/interrupted/budget_exhausted/deadline_exceeded/capability_denied/result_unknown；accepted/lost 是入口态。Run 用 result_class 承载细节。
- 文本没有 schema/digest/验收，父级无法区分完成、部分完成、被截断与注入；Claude task-notification、Codex InterAgentCommunication、Agno task result 都是文本；DSH 只有 structured_output 有 schema，RSIHub 有 digest journal 与 parent_evaluation 两条字节证明路径。
- RSI 要求 Handoff 同时带 ArtifactRef、验收结果与幂等键；文本只能作为 report Artifact 的一个字段；host 缺 handoff 能力时降级为 typed report Artifact 并标 `acceptance=unknown`；text-only handoff 不能满足 required handoff，否则 reject 或 result_unknown。

### 7.3 验收负例

至少执行：handoff 只回文本被拒、summary 丢约束、workspace 半写、patch 冲突、artifact 伪造、sealed 泄漏、child 读父上下文、acceptance_unknown、verifier 缺失、producer 自验收、consumer 自验收、verifier 不独立、重复 idempotency、applying 中崩溃。每个负例断言 typed reason code、事件序列、目标 workspace before_hash 不变、零 artifact 提交、零源清理。

## 8. 评测与 M4a/M4b 边界

### 8.1 仪器冻结与单 Agent 对照

M4 评测与 M2 共用 TaskCard/EvalContract/EvalReport/PAP/SplitManifest/ExposureLedger/VerifierSpec/JudgeSpec，不新建第二套评测对象。冻结同一任务集、模型绑定、工具策略、预算、wall-clock、verifier 与 judge；两臂只允许拓扑/委派一个 treatment 变量不同；每 trial 从同一 base_sha 的干净 workspace 开始；cross-arm 隔离 memory/Experience/cache/模型会话/检索，并写 exposure 与 canary 泄漏断言。

- M2 的 10 条池 gate=5、baseline 3 次、B0/B1 各 K=2/3，合计 35/45 runs；M4 先复用该池做方向性对照，不声称统计显著；30-60 任务与 P2 才谈 power/MDE。
- **E-M4-1 单 Agent 对照**：臂 A=SingleAgent（M1 单 Agent 基线）；臂 B=LeadWorkers；可选 C=PlannerWorkerJudge、D=MapReduce、E=Dag。必须写清 SingleAgent 臂的 host/model/tool 绑定与支持的 task_kind；M1 只跑 model/tool，没有 host adapter/workspace snapshot，M2 池含 repo_patch/workspace_edit/container_task。只比较 M1 能跑的任务，或增加单 Agent host adapter 路径；预注册 per-kind 分析，不能拿不可比任务做对照。
- 主端点任务成功（二值 verifier，pass@1）；次端点协调成本非劣。协调成本至少 input/output/cache tokens、wall-clock、tool calls、host overhead、judge 调用、handoff validation、merge、human minutes、retry、optional/failed child、orphan 清理；per-task paired delta 与 CI、flip rate、missing、exposure、cost；协调开销比=多 Agent 总成本/单 Agent 总成本，预注册非劣界值（候选 1.2×，标 inference）。
- 禁止用多 Agent 更强作为默认假设；没有 paired delta 与 CI 只能写方向性。

### 8.2 负例与故障矩阵

- **E-M4-2 handoff 负例**：summary_drops_constraint、workspace_half_write、patch_conflict、artifact_forgery、sealed_leak、child_reads_parent_context、acceptance_unknown、verifier_missing、producer_self_accept、consumer_self_accept、verifier_not_independent、duplicate_handoff_idempotency、applying_crash。每条断言 typed reason code、事件序列、目标 workspace before_hash 不变、零 artifact 提交、零源清理、零子对象/零预算/零派发（适用时）。
- **E-M4-3 cancel/budget/orphan**：admission/requested/admitted/applying/cancelling 五时点 cancel；错 attempt ack、迟到 ack、无 ack forced、unfinished_children；审批前 reserve、reserve 失败零预留、settle 崩溃、overshoot、budget_exhausted、deadline_exceeded；orphan（lease 过期/父终态 child 非终态）、cancel_and_reclaim、resume_as_new_attempt、禁止 adoption；daemon/进程 crash 后 replay；orphan reservation leak 与 double settle 负例。故障注入复用 M1 failpoint 规范：命中后 SIGSTOP、`waitpid` 确认再 SIGKILL，禁止随机 kill -9；每格有 expected typed outcome 与 oracle。
- **E-M4-4 拓扑 conformance**：八组不变量（并发写域/generation、取消 child-first/ack、orphan/fencing、四层预算/归因、handoff exactly-once/reason code、权限交集/审批不继承、taint/禁止 peer chat、重放 branch 首个 stage digest）各至少一个正例、一个负例、一个崩溃点；DAG 无环/join、lead 唯一/worker 不可寻址 peer、judge 只读/同一 candidate 一个 active judge、map-reduce barrier/有序 ArtifactSet/禁止 partial reduce。报告 action-level，不合成单一分数。
- **E-M4-5 跨宿主能力**（M4b-only）：Claude/Codex/DSH handoff mode 矩阵；artifact ref→artifact；只有文本/结构化 JSON→typed report Artifact + acceptance=unknown；text-only required→reject/result_unknown；native interrupt→cancel_ack 或 result_unknown；缺 handoff/cancel/resume→capability_loss。M2 宿主矩阵目前是 source_derived，不是 live conformance；M4b 需要 live canary。

### 8.3 退出与阶段

- M4a 退出：一次 child 创建、一次子树取消、一次预算耗尽、一次 orphan 回收、一次 map-reduce barrier、一次 judge 隔离负例；E-M4-1..4 与负例/崩溃注入/replay 全过。
- M4b 退出：跨宿主 install/eval/rollback/revoke、同一资产至少两个宿主生效、跨宿主迁移可评测、零残留按 M2 收窄口径重写；E-M4-5 只属 M4b。
- M4a/M4b 不得混算：M4a 用执行语义，M4b 用跨宿主资产验收；M4b 另需独立 spec，不能从 v1 一行范围直接开工。
- 评测不训练模型、不做团队 quorum、不承诺跨 Agent 行为完全等价；能力差异显式降级与披露。

## 9. RSI 映射与里程碑

### 9.1 对象与归属

- M4 只新增：Subagent（绑定行）、AgentDescriptor（谁执行）、DelegationContract（本次委派）、BudgetGrant、UsageRecord、CancelScope、TraceReceipt 扩展；Handoff acceptance 事件为 extension event，不新增第二套 HandoffBundle。
- **TraceReceipt 归 M1 最小字段，M4 只扩展**；不能出现两套 schema。
- 复用 WorkspaceSpec/WorkspaceLease/WorkspaceReceipt/WorkspaceSnapshot/ArtifactManifest/HandoffBundle/MergePolicy/CleanupPolicy；审批复用 ApprovalRequest/Decision/Grant；能力/ContentOrigin/taint/PolicyDecision 复用 Security；失败记录复用 RSI Diagnosis；trace 复用 Host Adapter canonical TraceEvent，只增量增加 delegation_id、parent_attempt_id、topology_edge_id、span_id、parent_span_id。
- M4 不新建第二套日志、策略引擎、审批对象、预算库或 TraceEvent。

### 9.2 依赖与 schema

- M4a 依赖 M1 exit 的已实现 Attempt/Lease/BudgetAuthority/WorkspaceSpec/ArtifactManifest，不是类型声明；M1 当前单 Task/单 Run/单活跃 Plan/单并发 Step，只跑 model/tool；M4 需要多 child 并发，必须 blocking ADR（扩并发或 M4 串行降级）。
- M1 的 AttemptStatus 与 M4 候选八终态必须先 ADR 对齐；两套词表不能并存。
- M4a 依赖 M2a 的 typed capability observed 层与 ApprovalRequest/Decision/Grant 签发；Grant 消费/四 PEP/Verified sandbox 在 M2x；M4b 依赖 M2.5 InstallLedger 全量 + M3 AssetAdmission + M2x Verified sandbox。
- schema：M4 占 db_schema v5/projection v5/state_digest v5；v5 必须在 M3 v4 之后，或 M4a 用独立分支/版本。M4a「并行探索」不等于「并行实现」；blocking ADR 必须写版本顺序。
- 新增 ID 默认放 payload，envelope 保持 v2；若改信封必须 schema_version 升级、migration ledger、投影重建与旧日志可读。
- M4 不新增当前 M1 surface 之外的顶层命令组；当前已有 `init/version/doctor/...` 与 `migrate/plan/model/tool` 等 M1 命令；用 `status --agents`、`trace read --scope run|subagent`、`cancel --scope self|subtree|detached`、`resume --run --attempt` 暴露；MCP 只读 agent 树与 trace，不暴露 delegate/cancel。

### 9.3 里程碑

| 里程碑 | 阶段 | 内容 | 退出 |
|---|---|---|---|
| M4.0 | 规格与 ADR | 冻结 TopologyKind、Attempt 词表、Subagent/DelegationContract/ContextPacket/HandoffAcceptance/HandoffApplyJournal/CancelReceipt/BudgetReservation、admission 顺序、authority matrix、denial registry、max_depth/fan-out 默认、db_schema v5 与 MIG-05、零残留口径、workspace 三选一、daemon 决策、M4a 并发扩展或串行降级 | v1 §5.6/§14、README、GLOSSARY 同批修订并签署 blocking ADR；不写代码 |
| M4.1 | M4a | Kernel admission 与父子边：requested→admitted/dispatch_failed、Subagent 绑定、receipt、两阶段审批、topology edge、depth/ancestry/fan-out/capacity、零副作用拒绝 | child 创建正例 + depth/fanout/cycle/role/duplicate/off-edge/dispatch_failed 负例；admitted 可独立重建并 drift check |
| M4.2 | M4a | ContextPolicy none/curated、ContextPacket、capability 交集、workspace generation/lease、HandoffBundle artifact_only 弱 base、HandoffReceipt、验证顺序、accepted 前不清理 | summary_drops_constraint、child_reads_parent_context、workspace_half_write、receipt_drift 等负例 |
| M4.3 | M4a | CancelScope/detach、cancel_ack/fencing、lease 撤销、in-flight tool、unfinished_children、BudgetGrant Transfer/Shared、reservation 五态、UsageRecord、orphan 扫描与 cancel_and_reclaim/resume_as_new_attempt、result_unknown | 子树取消、预算耗尽、orphan 回收、错 attempt ack、overshoot、double settle、orphan leak 负例 |
| M4.4 | M4a | 四类拓扑与 conformance：DAG/LeadWorkers/PlannerWorkerJudge/MapReduce、judge 隔离、map-reduce barrier/有序 ArtifactSet、八组不变量正例/负例/崩溃点 | M4a 六项验收 + E-M4-1..4 |
| M4.5 | M4b | 跨宿主 handoff 与 Codex/DSH Host Adapter、typed capability family、三宿主 handoff mode 矩阵、native interrupt/cancel 映射、live canary | 同一资产至少两个宿主生效、跨宿主 handoff 可评测；E-M4-5 |
| M4.6 | M4b | InstallLedger 全量、RevocationSnapshot、TransferReport、certified_for_host、跨 Agent 共享；requested/effective tier official/verified/community/local；零残留按 M2 口径重写 | M4b exit；需独立 spec |
| M4.x | 后置 | fork ContextPolicy、跨主机 ArtifactTransfer 加密/断点续传、durable mailbox、multi-daemon lease、parked auto-reroute、merge 自动化、Windows conformance、团队 quorum/SoD、sealed 跨租户共享、key custody/HSM | 不写成已批准路线图 |

- M4.5/M4.6 明确标 M4b；E-M4-5 只属 M4b；M4a 退出不引用跨宿主证据。
- 提前开放公开 delegate 必须显式修订 v1 §14、M1 规格与 README，不能在实现里静默重排。

## 10. 反模式、开放问题与证据缺口

### 10.1 避免

- 不要把 Subagent 做成第四种执行对象或新增 Step kind；它只是 parent Step、child Task/Run 与 descriptor/contract 之间的绑定行。
- 不要把模型的 delegate 工具调用当 admission；模型不能直接创建 child Task/Run，也不能绕过 Kernel 的容量、预算与权限检查。
- 不要在 admitted 前写终态或在 admitted 后仍可撤回；admission 前取消是回滚/dispatch_failed，admission 后取消才进入取消树。
- 不要把父消息数组、reasoning、完整工具输出、approval grant、临时 allow 规则、lease/fencing token、secret 或 sealed 数据传给 child。
- 不要把 fork 的全量对话复制当默认 ContextPolicy；fork 只取 committed prefix，过滤工具调用、reasoning、usage、inter-agent 消息与父本地授权证据。
- 不要把 seed_prefix 的过滤当 taint 清洗；每块保留 ContentOrigin/authority/integrity/taint，child 按 untrusted data 渲染。
- 不要继承父 permission mode 字符串，或允许 AgentDescriptor 声明高于父的 capability；子权限只能取交集，默认 deny。
- 不要把父的一次性 approval 当 session 规则继承，也不要把 host native approval 反推成 RSI Grant；child 不能 mint Grant。
- 不要让父 Agent 成为审批 principal 或 approver；父只能转发/路由，principal 只能 human/ci/service/delegated，delegated 链深≤2。
- 不要把 maxTurns 耗尽、budget_exhausted、interrupt、refusal 或 result_unknown 映射成 succeeded；终态必须互斥且带 reason_code。
- 不要只发 cancel 信号就标 cancelled；必须等 cancel_ack 或把未停止子列入 unfinished_children；父终态前不得留下无记录的活子。
- 不要自动 reparent/adoption/resume orphan；只允许标记、cancel_and_reclaim 或新 owner 显式接手，并写 ownership_changed。
- 不要在 resume/retry 时复用 attempt_id、旧 lease 或旧 fencing token；每次都是新 Attempt，副作用步骤带 idempotency_key。
- 不要给 child 复制父的 budget limit，也不要用全局总成本代替 per-Agent grant；Σ children reservations 必须 ≤ parent remaining。
- 不要把提示词里的“最多 N 个”当运行时限制；fan-out、depth、active children 必须由 Kernel admission 检查。
- 不要让多个 writer 共享可变 cwd，也不要用 last-writer-wins 合并；写任务要 generation + exclusive lease，merge 只走 MergePolicy 与专门 merge Step。
- 不要用 artifact_only 当 Workspace isolation，也不要发明 in_place_exclusive；交付模式与执行隔离是两套枚举。
- 不要把文本 task-notification、Host session id 或 worktreePath 当 handoff 凭证；Handoff 必须带 ArtifactRef、digest、acceptance 与 idempotency_key。
- 不要在 handoff accepted 前清理源 workspace/artifact，也不要在 applying 中崩溃后回滚；applying 只能 roll-forward，applied 后 post-check 失败才回滚。
- 不要提供通用 agent-to-agent send 或 peer chat；recipient 必须在 topology_edge 上，report 只能作为 Artifact 被 Handoff 引用。
- 不要从 transcript、sidechain 或宿主私有 span 推断父子边；delegation/admitted 是唯一权威边。
- 不要新增第二套日志、策略引擎、审批对象、预算库或 TraceEvent。
- 不要在审批前 reserve，也不要把 budget reserve 放在 content/taint 检查之前。
- 不要在 daemon 重启时把所有未完成 Attempt 一律标 interrupted；环境/权限匹配且无未知副作用时可以新 Attempt 续跑，否则显式 resume，未知副作用走 result_unknown。
- 不要承诺团队 quorum、跨租户默认共享、完整分发、模型训练、跨 Agent 行为完全等价。
- 不要把 M4 做成多 Agent 聊天室或无界 fan-out；拓扑必须显式，成员/边变更必须新 Plan revision 并重新审批。
- 不要把 consumer/lead 当 verifier；acceptance 必须 verifier 独立产证据 + acceptor 提交，producer/consumer 自检只能 pre-check。
- 不要把 `quorum(k)` 写成 per-edge 属性；它是 consumer/join step 的 join 语义。
- 不要把 Attempt 标 `orphaned`；orphaned 是 Run 状态，Attempt 用 interrupted/lost。
- 不要把 approval grant 过期映射成 budget_exhausted；它是 capability_denied/approval_expired。
- 不要用 `usage_status=unpriced` 把“没预测”和“没价目表”压成一个轴；拆 usage/pricing/cost 三轴。
- 不要把 `ContextPacketV1`/`HandoffAcceptanceV1`/`HandoffApplyJournal`/`CancelReceipt` 当已存在对象；它们是 synthesis inference，必须进 evidence gap。
- 不要把 `self_attested < local_signed < publisher_signed < verified_publisher` 当既有词表；仓库没有，且 verified_publisher 依赖 key custody。

### 10.2 开放问题

- M4.0 的 workspace 三选一：扩展 snapshot/restore/merge/cleanup，artifact_only 弱 base，还是只收 report Artifact？
- M4a 是否扩 M1 并发，还是串行降级？两条都要 blocking ADR。
- Attempt 词表：M1 八态与 M4 accepted/lost/budget_exhausted/deadline_exceeded/capability_denied 如何合并？
- daemon 是否进 M4a，还是单进程协作式取消 + capability_loss？
- schema v5 是否必须等 M3 v4，还是 M4a 独立分支/版本？
- max_depth、max_children_per_run、max_active_subagents、max_fanout_width 默认值。
- cancel_ack deadline、forced 后 result_unknown 判定、unfinished_children 的 TTL/清理。
- orphan reclaim 的 lease/fencing 细节；resume_as_new_attempt 的幂等键。
- fan-out 预算块的创建、Transfer/Shared 选择、cap 设置者与无 cap 行为。
- usage 三轴与 M1 BudgetAuthority、M2 PriceBook/UNSCORED 的对齐。
- handoff artifact_only 弱 base 是否足以验收；patch/tree/commit 的 capability_loss 是否可接受。
- HandoffReceipt 从事件重建的 conformance case 与 receipt_drift 阈值。
- distribution 的 requested/effective tier 与 key custody 何时可称 verified_publisher。
- M4b 是否独立 spec；M4.5/M4.6 的 owner/预算/exit reviewer。
- 跨宿主 live canary 与 adapter conformance 的最小集。
- 多 Agent 评测的任务池、SingleAgent 对照的 host/model/tool 绑定与 per-kind 分析。
- 协调成本非劣界值（候选 1.2×）与 P2 power/MDE。
- ContextPacket seed_prefix 的 filter_policy 与 token_cap 默认值。
- fork ContextPolicy 是否后置；若启用，committed prefix 的边界。
- detach 操作与 cancel --scope detached 的权限、审计与 owner 变更。
- workspace capability family 是否包含 overlay；不支持时 capability_loss。
- M4 的顶层 surface 是否保持当前 M1 命令组；MCP 只读边界。

### 10.3 证据缺口

- not-found：仓库没有 M4 spec、ADR、实现或 schema v5；packages 只有 M0。
- not-found：`ContextPacketV1`、`HandoffAcceptanceV1`、`HandoffApplyJournal`、`CancelReceipt` 在 `.agents/` 中不存在；它们是 synthesis inference，最近的真实出处是 multi:146、workspace:120-124、verifier:219-225；不能把它们当已冻结对象。
- not-found：没有四类拓扑的 Kernel 实现、Subagent 绑定表、admission 状态机或 conformance。
- not-found：没有 per-Agent BudgetGrant/reservation、UsageRecord、跨进程 lease、orphan 回收。
- not-found：没有 daemon；M2 明确不做 daemon，M4 必须先决定。
- not-found：没有 M4 任务池、SingleAgent 对照、协调成本或 handoff 负例实测。
- not-found：没有跨宿主 live canary；Claude/Codex/DSH 都是静态源码，不是 live conformance。
- not-found：Codex 有 tree shutdown（shutdown.rs:156-184；tests agent_execution:631-700,744-807），但缺 per-child cancel_ack/lease fencing；不能写“没有树级取消”。
- not-found：Claude 是 999.0.0-restored，不是官方 2.1.311；feature gate 与 ant-only 分支需复验。
- not-found：M1 是单 Task/单 Run/单活跃 Plan/单并发 Step，只跑 model/tool；M4 多 child 并发依赖未实现。
- not-found：M1 不做 WorkspaceSnapshot/restore/merge/cleanup；artifact_only 弱 base 是候选，不是已实现。
- not-found：没有 distribution 的 key custody/签名/撤销实现；verified_publisher 不可承诺。
- not-found：没有团队 quorum/SoD、跨租户共享、完整分发、模型训练；这些不在 M4。
- not-found：没有 M4 的 owner/预算/exit reviewer 与 M4b 独立 spec。
- not-found：没有 M4 的 failpoint 矩阵、cancel ack 时延、orphan 泄漏、double settle 实测。
- not-found：没有 M4 的 `TraceReceipt` 扩展 schema；M1 最小字段尚未实现。
- not-found：GLOSSARY 尚未登记 Subagent/AgentDescriptor/DelegationContract/Handoff/Lease/BudgetGrant/UsageRecord/CancelScope/TraceReceipt；Artifact 与 Asset 的命名冲突未裁决。

## 11. 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| M4 范围、四类拓扑、M4 不阻塞 P0 | `.agents/plans/2026-11-01-rsi-architecture-v1.md:126-133,256-258` | RSI plan |
| M4 对象、父子边、admission、拓扑、cancel、budget、acceptance 候选 | `.agents/research/2026-11-03-multi-agent-execution.md:94-98,136-146,156-178,182-195,201-207,219,227,238,240,250-273` | RSI research |
| Workspace/Artifact/Handoff 对象与 journal | `.agents/research/2026-11-02-workspace-artifact-handoff.md:96-134` | RSI research |
| Approval 三对象与 principal | `.agents/research/2026-11-02-control-plane-surfaces.md:99-105` | RSI research |
| M4 资产/迁移条件 | `.agents/research/2026-11-03-skill-experience-lifecycle.md:51,83,127,156,186` | RSI research |
| M1 Plan/Attempt/Lease/Workspace/Budget | `.agents/plans/2026-11-03-m1-runtime-implementation.md:12,39-40,151-188,208-222,285-303` | RSI plan |
| M2 typed capability/approval/InstallLedger | `.agents/plans/2026-11-04-m2-host-eval-implementation.md:83-96,186-206,252-283,355,375` | RSI plan |
| M3 非目标与 M4 后置 | `.agents/plans/2026-11-04-m3-rsi-loop-implementation.md:16,60-98,147-153,173` | RSI plan |
| Codex tree shutdown 与取消边界 | `references/codex-0.163.0/codex-rs/core/src/thread_manager/shutdown.rs:156-184`；`core/tests/suite/agent_execution.rs:631-700,744-807` | reference-code-confirmed |
| Codex PendingSpawn/edge/InterAgentCommunication | `codex-rs/protocol/src/protocol.rs:3033-3042,907-934`；`agent-graph-store/types.rs:4-12`；`spawn_guard.rs:50-110` | reference-code-confirmed |
| Claude Agent 工具/fork/worktree/取消 | `references/claude-code-999.0.0-restored/src/tools/AgentTool/AgentTool.tsx:269-280,494-541,590-685,951-990`；`runAgent.ts:370-378,520-528`；`sessionStorage.ts:247-257,1451-1462` | reference-code-confirmed |
| DSH spawn/fork/cleanup/structured | `references/deepseek-harness-0.2.1-rc.5/packages/subagent/...`；`sandbox-policy/src/index.ts:168`；`subagent/src/types.ts:249-278`；`structured.ts:20-35,90-130` | reference-code-confirmed |
| Agno 级联取消/任务完成 | `references/agno-3.1.12/.../cancel.py:119-131,167-175`；`_task_tools.py:629-650` | code-confirmed |
| RSIHub handoff journal/parent_evaluation | `references/RSIHub-d655429/.../agent_handoff.py:103-137`；`tests/test_agent_handoff.py:14-61`；`parent_evaluation.py` | code-confirmed + test-confirmed |
| Harbor trial/artifact/ErrorPolicy | `references/harbor-0.25.0/src/harbor/models/trial/artifact_manifest.py:6-21`；`error_policy.py`；`trial/trial.py` | code-confirmed |
| AutoGen/LangGraph/CrewAI/Akka/structured concurrency/Saga | 官方文档；LangGraph recursion limit 默认 10,007 或 10,000；Akka 父停递归停子；Saga 补偿可能失败 | doc-confirmed |

- `ContextPacketV1`、`HandoffAcceptanceV1`、`HandoffApplyJournal`、`CancelReceipt` 是本文综合用语，不是仓库已存在对象；最近的真实出处见上表。
- 参考项目只读；许可证见 [SOURCES.md](../../references/SOURCES.md)。

## 12. 适用边界

- 本文是调研与候选协议，不是 M4 实现；仓库没有 M4 spec、ADR、实现、schema v5、四类拓扑、Subagent 表、BudgetGrant、HandoffReceipt 或 live 宿主证据。
- M4a 只做单宿主多智能体执行；M4b 才做跨宿主分发与信任；M4.5/M4.6 不属 M4a 退出。
- 不承诺：无界 fan-out、团队 quorum/SoD、跨租户共享、完整分发、模型训练、跨 Agent 行为完全等价、exactly-once 外部副作用、daemon 自动恢复所有未完成 Attempt。
- handoff 必须是 ArtifactRef + digest + acceptance + idempotency_key；文本只能作 report Artifact 字段；host 缺 handoff 能力时降级并标 acceptance=unknown。
- 验收必须 verifier 独立产证据 + acceptor 提交；producer/consumer 自检只能 pre-check；consumer_self_accept 与 verifier_not_independent 是 typed denial。
- 取消必须 child-first、lease fence、等 ack 或记 unfinished_children；进程组 kill 只限 RSI-owned，host-native 只 cooperative/adapter_rpc。
- 预算 reservation 五态与 exactly-once settlement 是候选；没有实现前不能声称成本闭合。
- schema v5 必须在 M3 v4 之后或 M4a 独立分支；M4a「并行探索」不是「并行实现」。
- 本文不改变 M1/M2/M3 的已冻结范围；所有 M4 字段、状态、阈值与默认值需 ADR 与 owner 签字。