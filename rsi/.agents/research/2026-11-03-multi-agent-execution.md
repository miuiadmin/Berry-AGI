# 多智能体执行：委派、取消、预算、交接与持久父子边

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：只读核对六个参考实现与外部并发模型，回答 ORSI 的父 Step 如何创建、接受、取消、结算与观测子 Agent；本文是候选协议，不是已定决策，也不重定义既有 Workspace、Handoff、Approval、Trace 与安全对象。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §5.6 已规定 Agent step 有两种执行器：同一 Runtime 的嵌套 Task/Run，以及外部 Host Adapter；多智能体拓扑只允许 DAG、lead + workers、planner / worker / judge、map-reduce 四种，禁止自由聊天，Agent 之间只通过 Artifact、Task 与 Event 交接。§3 已有 Task、Run、Attempt、Step、Workspace、Artifact、Event 等对象，但只有最小状态机，没有说明子 Agent 的创建边界、取消树、预算归属与结果验收。前序研究已经回答角色分权、契约字段、审批 principal、安全策略、Host Adapter 能力、Workspace/Handoff 字段与 RSI 诊断；本轮只补执行语义。

- 子问题一：父 Step 如何创建子 Agent；创建与接受是否是同一个动作；失败时如何回滚；外部 Host Adapter 如何映射。
- 子问题二：父子身份如何持久化；上下文、权限、memory、skill 与 workspace 如何隔离；哪些字段绝不能继承。
- 子问题三：成功、失败、取消、超时、预算耗尽与结果未知如何分态；取消树如何传播；orphan、resume 与 daemon 重启如何恢复。
- 子问题四：预算如何按 Agent 预留与结算；usage 的累计、增量与缺失语义如何区分；成本如何归因到 leaf 而不是 rollup。
- 子问题五：结果如何交接与验收；如何禁止自由聊天；trace 的父子边以什么为准；conformance 如何证明这些不变量。

本文的边界是执行语义，不重复契约层研究已经回答的“有哪些角色、哪些分权、哪些契约字段”，也不重新定义 HandoffBundle、ApprovalGrant、WorkspaceSpec 或 TraceEvent 的既有字段。遇到冲突时以既有研究为准；本文只增加执行侧的引用、事件与不变量。

## 方法与来源

- 材料：`参考项目/` 中钉版的 Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5、Agno 3.1.12、RSIHub d655429、Harbor 0.25.0；ORSI M0 源码与既有研究；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- Claude Code：读 `src/tools/AgentTool/*`、`src/utils/swarm/*`、`src/tasks/{LocalAgentTask,InProcessTeammateTask}/*`、`src/tools/{SendMessageTool,TaskStopTool,TeamCreateTool}/*`、`src/utils/{sessionStorage,forkedAgent,worktree,permissions}/*`、`src/query.ts`、`src/bootstrap/state.ts`。
- Codex：读 `codex-rs/core/src/agent/*`、`thread_manager.rs`、`thread_spawn.rs`、`tools/handlers/multi_agents{,_v2}/*`、`tasks/*`、`agent_communication.rs`、`rollout-trace/*`、`app-server/*`、`config/mod.rs`。
- DSH：读 `packages/subagent/subagent/src/*`、`subagent-fork-in-process`、`subagent-spawn-in-process`、`tool-subagent*`、`docs/subsystems/{subagent,agent-team}.md`、`sandbox/sandbox-policy`、`session/session-telemetry-otel`。
- Agno：读 `libs/agno/agno/team/{mode,team,_run,_task_tools}.py`、`run/{cancel,concurrency,authorization,status_persist}.py`、`workflow/*`、`session/*`、`metrics.py`。
- RSIHub/Harbor：读 RSIHub `agent_driver.py`、`agent_queue.py`、`agent_handoff.py`、`agent_isolation.py`、`agent_observability.py`、`library/rollout/parent_evaluation.py`；Harbor `trial/{trial,queue,artifact_handler}.py`、`models/trial/{error_policy,artifact_manifest}.py`、`models/trajectories/*`、`job.py`。
- ORSI 现状：读 `packages/orsi-core/src/{types.rs,event.rs,schema.rs,store.rs,kernel.rs,projection.rs,state.rs,command.rs}`、`packages/orsi-cli/src/cli.rs`、M0 note 与既有研究，核对 Event 信封、schema、状态机与可扩展点。
- 外部对照：AutoGen AgentChat teams/termination、LangGraph graph API 与 recursion limit、CrewAI processes/tasks、Akka actor lifecycle、structured concurrency、Saga；官方文档，访问日期 2026-11-03。
- 编排：五个并行取证 Agent（Claude、Codex、DSH、Agno、RSIHub+Harbor）→ 四个分析镜头（委派与上下文、生命周期与取消、预算与审批、并发与观测）→ 综合 → 红队回读 locator、找过度推断、遗漏与跨文档冲突。
- 纪律：只读；未运行参考代码、未安装依赖、未跑多 Agent 实验；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、test-confirmed、doc-confirmed、doc-external、inference、not-found；未找到实现证据写 not-found，不写“没有实现”。
- 红队修订：红队提出 25 条（7 高、14 中、4 低），本文已全部吸收；其中高优先级修正涉及第二套 TraceEvent、Workspace isolation 与 handoff 模式混用、父 Agent 作审批 principal、第二套 HandoffBundle 身份、admission 顺序、daemon 重启与崩溃恢复、seed_prefix 丢 taint。

## 结论

### 论点

多智能体执行的难点不在“如何启动一个子 Agent”，而在三个边界：把创建当接受、把停止当成功、把文本当交接。参考实现各自守住了局部：Codex 的 PendingSpawn 把接受做成所有权转移，DSH 的 dispose 是 child-first 并等待 cleanup，Agno 有级联取消与 5 秒 drain，RSIHub 的 handoff journal 有 staging、backup、digest 与崩溃测试。但没有一家同时具备 per-Agent 预算预留、跨进程 lease、结构化 Handoff acceptance 与可独立重建的持久父子边；Claude 的 async 子 Agent 在父取消后继续运行，Codex 的 accepted child 在 caller 取消后不撤回，Agno 的 tasks 模式把异常写成普通文本，都是具体反例。

因此 ORSI Multi-Agent Execution v0 的候选是：父 Step（kind=agent）经 Kernel admission 创建一个 child Task、child Run 与首个 Attempt；Subagent 只是绑定行，不是第四种执行对象；AgentDescriptor 管“谁执行”，DelegationContract 管“这一次委派”；上下文默认 fresh，权限取父、descriptor 与 contract 的交集并默认 deny；预算用 BudgetGrant 在 dispatch 前 reserve、在终态 settle；取消用 CancelScope 做 child-first 两阶段传播；结果只经既有 HandoffBundle 交接并带 acceptance；delegation/admitted 是唯一权威父子边，trace 只是事件的投影。

这条管线全部是候选，未实现、未运行实验。最强的证据是 Codex 的接受边界与 fork 过滤、DSH 的 child-first dispose、Agno 的级联取消、RSIHub 的 handoff journal 与 Harbor 的 ErrorPolicy；最弱的是 Claude 的运行时行为（非官方还原源码）与所有 not-found 判断。字段名、状态词表与默认值需要 ADR；事件顺序、接受边界、终态互斥与恢复语义不能改，否则同一份轨迹无法重放。

### 关键发现

1. **创建不是接受，只有 Codex 把接受做成所有权转移。**（代码强制）Codex 的 `PendingSpawn` 在返回 receipt 前被 drop 会 remove/shutdown/discard 并关 edge，receipt 返回后 caller 取消不撤回（`spawn_guard.rs:50-110`、`api.rs:55-68`）。Claude 先 `registerAsyncAgent` 再 fire-and-forget，没有接受回执；DSH 在首条 inbox 消息后才发布；Agno 的成员在 Team 构造时就存在。后果是父级创建后立刻失败时，前者回滚，后者继续运行并消耗预算；ORSI 必须在 admission 事务里区分 admitted 与 rejected，receipt 前 child 不可见。
2. **上下文默认不共享隐藏对话是共识，但 fork 的过滤强度差异很大。**（代码强制）Claude 为 prompt cache 复制父完整消息链与 rendered system prompt（`AgentTool.tsx:479-545`）；Codex 用 allowlist/denylist 丢弃 FunctionCall、Reasoning、AgentMessage、TokenUsage 与 InterAgentCommunication（`spawn.rs:81-120`）；DSH 只取最后一个 turn/end 之前的 completed-turn 前缀（`subagent-fork-in-process/src/index.ts:38-78`）。过滤器的选择直接决定 taint 与授权证据是否进入子；ORSI 取 DSH 的一次性前缀与 Codex 的过滤，不接受 Claude 的全量复制作为默认。
3. **权限继承是结构性收窄与策略覆盖的分界，不是“父子模式相同”。**（代码强制 + 测试约束）Codex 在 role 之后再次写入父 authority（`child_config.rs:179-201`），DSH 把子 approval 固定为 never（`child-agent.ts:249-271`），Agno 只把调用方 authorization 随 ContextVar 传播（`run/authorization.py:1-10`）。Claude 允许 AgentDefinition 覆盖父模式，但仅在父模式不是 bypassPermissions、acceptEdits、auto 时生效（`runAgent.ts:412-434`）；即使覆盖，也是策略覆盖而不是 capability 交集。ORSI 用交集、默认 deny、grant 不继承三条同时封住。
4. **取消树只有局部实现，没有跨进程 fencing。**（代码强制）Agno 用 team_run_id 到 member_run_ids 级联，并在 5 秒内 drain（`cancel.py:119-131,167-175`，级联执行在 `team/_run.py`）；DSH 的 dispose 是 child-first 且等待 cleanup（`manager.ts:1094-1143`）。Claude 的 async 子 Agent 故意不链接父 controller（`AgentTool.tsx:688-697`），Codex 的 accepted child 在 caller 取消后继续（`api.rs:55-68`）。三者都没有“父终态前所有子已有终态或列入 unfinished_children”的 ack 证明；ORSI 要求 ack 带 attempt_id 与 lease fencing，迟到或错 attempt 的 ack 不得改状态。
5. **预算没有一家同时做到树级上限与 per-Agent 归属。**（代码强制）Codex 是整棵树共享一个 RolloutBudget（`runtime.rs:184-245`）；RSIHub 是 session/controller/attempt 多层限额，且 unpriced 阻塞（`agent_driver.py:417-479`）；Claude 只有 maxTurns 加全局 USD，签名没有 agentId（`state.ts:557-568`）；DSH 只有容量池，未找到 Budget；Agno 只有计数上限；Harbor 未找到 job 级美元预算。共享池防超总预算但不能回答哪个子花了多少，per-agent cap 能归因但可能让兄弟互相饿死；ORSI 的 BudgetGrant 用 Transfer 与 Shared 两种分配模式分别覆盖，是新增能力，不是参考实现的复刻。
6. **独立上下文不等于写隔离。**（代码强制）Claude 默认子 Agent 与父同 cwd，只有显式 worktree 才隔离（`AgentTool.tsx:590-685`）；Codex 子线程继承父 environment/cwd/workspace_roots（`spawn.rs:739-746`），未找到 per-child worktree；DSH 子 cwd 可改，但 sandbox write root 仍是父 `header.cwd`（`sandbox-policy/src/index.ts:168`）；Agno 的 Parallel 在 run_context 下共享 session_state 引用；只有 RSIHub 的 child worktree 与 Harbor 的 per-trial environment 提供可写边界。写隔离必须由 workspace generation 与 exclusive lease 表达，不能靠“子 Agent 有自己的上下文”推断。
7. **Handoff 有字节证明或形状证明，但没有任务级 acceptance。**（代码强制 + 测试约束）Claude 的 task-notification 与 Agno 的 task result 都是文本，Agno 在 tasks 模式把非空 content 置 completed（`_task_tools.py:629-650`）；DSH 的 structured_output 只校验 JSON Schema（`structured.ts:94-126`）；RSIHub 的 handoff journal 有 staging、backup、old/new digest、fsync 与崩溃测试（`agent_handoff.py:103-137`、`tests/test_agent_handoff.py:14-61`），`parent_evaluation` 也逐文件记录 path/bytes/sha256 并拒绝多余文件；Harbor 的 artifact manifest 有 source/destination/type/status/service/exclude，但没有 sha256/size/media_type（`artifact_manifest.py:6-21`），ATIF 有 trajectory 引用但不绑定 Task acceptance。字节证明不等于任务验收；ORSI 把签名、digest、schema、acceptance 串成一条链。
8. **持久父子边在参考实现里不完整，且部分结论只能记 inference。**（代码强制 + inference）Codex 的 rollout trace 有 AgentResultObserved，但默认关闭（`rollout-trace/src/thread.rs:107-176`）；Agno 的 parent_run_id 是运行内对象；Claude 的 sidechain transcript 接口接受可选 `startingParentUuid`，但普通子 Agent 的调用点是否保存父 tool_use 边，本轮未证实（`sessionStorage.ts:1451-1462`）；DSH 的 runId 在 observer 中生成，是否落盘未在 session log schema 中证实（`lifecycle.ts:96-115`）。因此“五套均无持久 parent→child 边”只能写 not-found，不能写 code-confirmed 的“不存在”。ORSI 的 delegation/admitted 在执行前落盘，正是为了不依赖 transcript 重建。
9. **Resume 与 orphan 必须显式，不能靠自动 adoption。**（代码强制）Claude 从 sidechain transcript 重建并复用原 agentId；Codex V2 冷恢复要求父仍加载（`thread_manager.rs:1280-1311`）；DSH 冷恢复需要 persistence、sessionQuery 与版本匹配的 descriptor，且不自动恢复；Agno 的 queue 用 `expected_attempt` 做行级 fence（`status_persist.py:261-334`）；Harbor 的 Job resume 删除没有 result.json 的 trial 目录（`job.py:316-324`）。没有一家把 resume 建成独立 Attempt；ORSI 的 attempt_id 永不复用，resume/retry 都创建新 Attempt、新 lease、新 fencing token，orphan 只允许标记、cancel_and_reclaim 或新 owner 显式接手。
10. **四类拓扑在参考实现里大多是工具可选或提示词约束，不是 Kernel 准入。**（代码强制 + not-found）Claude 的 SendMessage 与 Codex V2 的 send_message 都允许模型选择同树已注册目标（`SendMessageTool.ts`、`message_tool.rs:42-90`）；Agno 的 TeamMode 只有 coordinate/route/broadcast/tasks，没有 collaborate（`mode.py:6-26`）；没有一家有内核级 DAG、lead + workers、planner/worker/judge、map-reduce 执行器。提示词只能建议，不能拒绝；ORSI 因此在 admission 校验 topology_edge，未声明的 recipient 直接拒绝。
11. **能力位不能是布尔，必须是带证据等级的 CapabilityEntry。**（代码强制 + 推断）Host Adapter 研究已经否定布尔能力推断，使用 `capability_id`、`state=supported/degraded/unsupported/unknown/deprecated`、`evidence=declared/doc/static/handshake/canary/observed`、`fidelity`、`limits`（[Host Adapter](2026-11-02-host-adapter-protocol.md):105-107,143）。草稿的六个 `supports_*` 布尔无法表达 degraded、unknown 与证据等级；本文改用命名空间化的 `agent.parent_link`、`usage.report`、`agent.cancel`、`approval.delegate`、`handoff.bundle`、`agent.resume`。
12. **最强证据集中在接受、取消与 handoff journal，最弱的是 Claude 运行时与所有 not-found。**（综合）Codex 的 PendingSpawn、DSH 的 dispose、Agno 的级联、RSIHub 的 journal 与 Harbor 的 ErrorPolicy 都有明确代码路径；Claude 是非官方还原源码，含 feature gate 与 ant-only 分支，二进制 2.1.311 与源码可能不一致；Codex V1 与 V2 语义分叉；DSH 是 pre-stable。跨系统的“Run”“Session”“Thread”“Activation”不是同构对象，矩阵按执行语义对齐，不按字段名对齐。

### 多智能体执行矩阵

比较 Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5、Agno 3.1.12、RSIHub d655429 与 Harbor 0.25.0，最后一列是 ORSI v0 候选。每格尾注：C=code-confirmed，T=test-confirmed，D=doc-external，I=inference，N=not-found；同一格可同时有 C 与 N。

| 维度 | Claude Code | Codex | DSH | Agno | RSIHub / Harbor | ORSI v0 候选 |
|---|---|---|---|---|---|---|
| 创建与接受 | 先注册后启动，无接受回执（C） | PendingSpawn 接受前 drop 回滚，接受后不撤回（C） | 首条 inbox 后发布（C） | 成员预构造，delegate 是工具调用（C） | RSIHub 单控制器；Harbor Trial 静态展开（C） | admission 事务，receipt 后可见（I） |
| 身份与父子边 | agentId；sidechain 父起点未证实（C/I） | AgentPath 加 parent_thread_id（C） | childId 等于 SessionId，header 记 parentSession（C） | run_id 与 parent_run_id（C） | generation 与 worktree（C） | Subagent 绑定行加 delegation/admitted（I） |
| 上下文继承 | fresh，或 fork 复制父全量（C） | fresh，或 fork allowlist 过滤（C） | spawn 空 seed；fork 取 completed-turn 前缀（C） | 默认无历史，可选注入（C） | 输入副本加 action.json（C） | none、seed_prefix、curated（I） |
| 权限继承 | descriptor 可覆盖父模式，父为 bypass/acceptEdits/auto 时例外（C） | 父 authority 强制，role 只收窄（C） | 子 approval 固定 never（T） | ContextVar 授权传播（C） | typed action schema（C） | 交集加默认 deny（I） |
| 终态与失败 | maxTurns 后仍 completed（C） | Interrupted 非 final（C） | stopReason 明确（C） | 非空 content 即 completed（C） | ErrorPolicy 的 retry/grade（C） | Attempt 八态互斥，Run 另有 result_class（I） |
| 取消树 | sync 共享，async 不链接（C） | turn 级 interrupt；树 shutdown 未接线（C/N） | interrupt 不向下，dispose 子树（C） | 级联取消加 5 秒 drain（C） | 单 Trial 或单 action（C） | CancelScope 加两阶段 ack（I） |
| 预算 | maxTurns 加全局 USD（C） | 树级共享 token（C） | 容量池（C）；未找到 Budget（N） | 计数上限（C）；未找到 Budget（N） | RSIHub 多层 USD（C）；Harbor 未找到美元预算（N） | BudgetGrant 的 reserve 与 settle（I） |
| 并发与深度 | concurrency-safe，未找到全局上限（C/N） | V2 默认 4，effective 3（C） | maxActive 8、maxDepth 1（C） | 未找到默认并发上限（N） | semaphore 4（D）；单控制器（C） | 四维限制加 ancestry（I） |
| 写隔离 | worktree 可选，默认同 cwd（C） | 继承父 environment/cwd（C）；未找到 per-child worktree（N） | cwd 可改，sandbox root 仍父（C） | session_state 浅拷贝或直接引用（C） | RSIHub 单 child worktree；Harbor per-trial env（C） | Workspace isolation 加 writer lease（I） |
| Handoff 验证 | 文本 task-notification（C） | InterAgentCommunication 文本（C） | structured_output 有 schema（C） | 文本；非空即完成（C） | RSIHub 两条 digest 路径（C/T）；Harbor manifest 无 sha256（C） | HandoffBundle 加 acceptance（I） |
| Trace 父边 | ALS/agentId；持久父边未证实（C/I） | rollout trace 与 AgentResultObserved（C） | header、catalog、descriptor（C） | parent_run_id（C） | ATIF trajectory（C） | 既有 TraceEvent 加 delegation 字段（I） |
| Resume 与 orphan | 复用 agentId（C） | V2 要求活父（C） | 冷恢复需 descriptor（C）；不自动（N） | queue attempt fence（C） | Harbor 删除无 result 的 trial（C） | 新 Attempt；禁止自动 reparent（I） |

**读表口径。** 矩阵按“谁创建谁、谁取消谁、谁付钱、谁证明结果”对齐，不按对象名对齐；C 只表示“这份源码如此”，不表示 shipped binary 一定如此。N 只表示本轮读取范围未找到，不表示其他 host、插件或未来版本没有等价机制。Claude 为非官方还原源码，Codex V1 与 V2 分叉，DSH 为 pre-stable，任何跨版本结论都要重新验证。

**创建与上下文。** 只有 Codex 把 acceptance 做成所有权转移；其余参考都没有“是否已接受”的统一回执。上下文方面，默认不共享隐藏对话是共识，但 Claude 的 fork 为 prompt cache 复制完整消息链，Codex 显式丢弃工具调用、reasoning 与 inter-agent 消息，DSH 只取 committed 前缀；过滤强度直接决定 taint 与授权证据是否进入子。ORSI 因此不接受 Claude 的全量复制作为默认。

**权限、预算与写隔离。** Codex 与 DSH 是结构性收窄，Claude 是策略覆盖但有父模式例外，Agno 只传播调用方 authorization。预算方面，共享池能防总超支但不能归因，per-agent cap 能归因但可能饿死兄弟；没有一家同时做到两者。写隔离方面，Claude、Codex、DSH 与 Agno 都存在“子有独立上下文但与父共享可变 cwd 或 session_state”的情况，只有 RSIHub 的 child worktree 与 Harbor 的 per-trial environment 提供可写边界。

**取消、handoff 与 trace。** Agno 与 DSH 有真正的子树取消，但都没有跨进程 fencing；Claude 的 async 子 Agent 不链接父 controller，Codex 的 accepted child 在 caller 取消后继续。Handoff 方面，RSIHub 的两条 digest 路径证明字节，DSH 的 schema 证明形状，Harbor 的 manifest 只有路径、类型、状态等元数据；这些证据都不证明任务要求，ORSI 因此把 acceptance 作为独立字段。Trace 方面，Codex 的 rollout trace 默认关闭，Claude 的 sidechain 父起点未证实，DSH 的 runId 落盘未证实，日志不能单独重建完整树；delegation/admitted 必须在执行前落盘。

**证据强度。** 最强的是 Codex 的 acceptance 与 fork 过滤、DSH 的 child-first dispose、Agno 的级联取消、RSIHub 的 handoff journal 与 Harbor 的 ErrorPolicy；最弱的是 Claude 的运行时行为与所有 not-found。ORSI 候选中的字段、状态机与默认值全部是 inference，需要 spec 评审、状态机测试、崩溃注入与 replay 实验验证，不能当作已实现能力。

### 候选协议：Multi-Agent Execution v0

**权威与复用。** Event log 仍是排序、因果与存在性的唯一权威。Workspace、Artifact、Handoff、Merge、Cleanup 沿用前序 Workspace 研究的 WorkspaceSpec、WorkspaceLease、WorkspaceReceipt、WorkspaceSnapshot、ArtifactManifest、HandoffBundle、MergePolicy、CleanupPolicy；审批沿用 Control Plane 研究的 ApprovalRequest、ApprovalDecision、ApprovalGrant；能力、ContentOrigin、taint 与 PolicyDecision 沿用 Security 研究；失败记录沿用 RSI Diagnosis 研究。本节只新增 Subagent、AgentDescriptor、DelegationContract、BudgetGrant、UsageRecord、CancelScope 与 TraceReceipt，不新增第二套日志、策略、审批、预算库或 TraceEvent。

**1. 对象与映射。** 固定映射是父 Step（kind=agent）→ child Task → child Run → Attempt(s)。Subagent 不是第四种执行对象，而是一行绑定记录，连接父侧与子侧；AgentDescriptor 描述“谁执行”，DelegationContract 描述“这一次委派”。child Task 可以有独立 Plan；父 Step 只消费 child 的 Handoff，不直接读取 child 的私有消息。绑定字段含 `subagent_id`、`schema_version`、`parent_task_id/run_id/step_id/attempt_id`、`parent_agent_path`、`child_task_id/run_id`、`descriptor_ref/digest`、`contract_id/digest`、`spawn_mode=fresh|fork|in_process|external`、`depth`、`agent_path`、`native_refs`、`status`、`created_by_event_seq`；绑定在 admission 事务中写入，之后只允许状态迁移，不允许改父子指针。

**AgentDescriptor。** 字段含 `descriptor_id`、`schema_version`、`kind=internal_subagent|external_host_adapter`、`provider` 与 `adapter_id/version`、`role`、`spawn_mode` 白名单、`model_policy_ref`、`instructions_ref/digest`、`skill_refs`、`memory_scopes`、`tool_policy`、`capability_ceiling`、`sandbox_profile_ref`、`approval_ceiling`、`budget_defaults`、`max_depth`、`max_children`、`output_contract`、`trace_policy`。Descriptor 不可变、内容寻址、由 Kernel 注册；它不含本次任务输入，也不含可变 cwd。Descriptor 是执行者定义，不是权限来源；它声明的 capability_ceiling 只是上限，最终仍要与父能力、policy 与 contract 取交集。外部 adapter 的 descriptor 来自签名 manifest，项目自定义 descriptor 只能收窄；任何 descriptor 都不能把模型、Agent 或 Adapter 变成 principal。

**DelegationContract。** 字段含 `contract_id`、`schema_version`、`revision`、`content_digest`、`parent{task_id,run_id,step_id,attempt_id,agent_path}`、`child{task_id,run_id,agent_path,depth,subagent_id}`、`descriptor_ref/digest`、`goal`、`inputs[]`、`acceptance[]`、`outputs[]`、`context_policy`、`memory_policy`、`skill_policy`、`workspace{workspace_id,generation,isolation,write_scope,lease_request}`、`authority{capability_grant,permission_profile,sandbox_profile,network_policy,approval_policy,can_delegate}`、`budget_grant`、`handoff{required_schema,artifact_ports,validation,idempotency_key}`、`cancel_scope`、`on_parent_terminal`、`on_child_failure`、`retry_policy`、`deadline`、`trace{trace_id,parent_span_id,redaction}`、`signature`。Contract 在 admission 后不可变；任何字段变化产生新 revision 与新 child Task，旧 child Task/Run 标 superseded，不允许热改权限、预算、workspace 或验收。

**状态机与终态。** Task 沿用 v1 的 created、planning、running、waiting、succeeded、failed、cancelled，只新增 cancelling；Run 沿用 started、running、waiting、succeeded、failed、cancelled，新增 cancelling 与 orphaned；Attempt 新增 accepted 与 lost，终态为 succeeded、failed、cancelled、interrupted、budget_exhausted、deadline_exceeded、capability_denied、result_unknown；Step 保持 pending、ready、running、succeeded、failed、skipped、cancelled 七态，不新增 unverified。`succeeded_with_failures` 不是第九个状态，而是 succeeded Run 上的 result_class，表示 optional 子项失败；任何 required 子项失败都不得 succeeded。Run 的 `result_unknown` 用 result_class 表达，不新增独立状态。

| 对象 | 状态 | 说明 |
|---|---|---|
| Task | created、planning、running、waiting、cancelling、succeeded、failed、cancelled | waiting 是 v1 既有状态；只新增 cancelling |
| Run | started、running、waiting、cancelling、orphaned、succeeded、failed、cancelled | 终态由 Attempt 与 acceptance 派生；result_class 单独 |
| Attempt | accepted、running、succeeded、failed、cancelled、interrupted、budget_exhausted、deadline_exceeded、capability_denied、result_unknown、lost | 八态互斥终态，lost 表示 lease 丢失且未进入执行 |
| Step | pending、ready、running、succeeded、failed、skipped、cancelled | 不新增 unverified；验收未落定映射 failed(acceptance_unknown) |

| 子结果 | 父 Step | 父 Run |
|---|---|---|
| child Attempt succeeded 且 handoff accepted | succeeded | 所有 required 子项接受后 succeeded |
| child failed 或 acceptance_failed | failed(child_failed/acceptance_failed) | required 子项失败则 failed |
| child result_unknown | failed(result_unknown) | failed 或 result_unknown，阻塞 success 边 |
| child 因父取消而 cancelled | cancelled | owned children 全部 cancelled 后 cancelled |
| child orphaned 且已回收 | failed(orphaned_reclaimed) | failed，并保留回收证据 |
| optional child failed | succeeded，结果含 optional 失败 | succeeded_with_failures result_class |
| handoff pending | waiting | waiting，不得 succeeded |

| 迁移 | 命令或事件 | guard |
|---|---|---|
| 创建 child | `delegate` → `delegation/admitted` | PolicyDecision allow；topology edge 存在；depth/fan-out/ancestry 通过；approval grant 已到；budget reserve 成功 |
| 拒绝 child | `delegate` → `delegation/rejected` | 上述任一失败；零子对象、零预留、零派发 |
| Attempt 开始 | `attempt/started` 或 `attempt/continued` | Plan active、依赖满足、Lease 有效、BudgetReservation 有效 |
| 取消请求 | `cancel` → `cancel/requested` | 调用者持有 lease 或 Kernel owner；scope=self/subtree/detached 合法 |
| 取消确认 | `cancel/ack` → `attempt/cancelled` | ack 的 attempt_id 与 fencing_token 匹配；child-first 完成或超时列入 unfinished_children |
| 强制取消 | deadline → `attempt/cancelled(forced)` | 清理 deadline 到期；记录 forced 与未停止子 |
| Handoff 接受 | `handoff-validated` → `handoff-accepted` | 签名、tenant、schema、digest、base、scope、staging post-check 全通过 |
| Handoff 拒绝 | `handoff-rejected` | 上述任一失败；不得部分应用 |
| Attempt 终态 | `attempt/finished` → settle | 终态属于八态；budget settle 与 lease 释放同事务 |
| Orphan 检测 | `orphan/detected` | lease 过期或父 Run 已终态；只读标记，不自动删除 |
| Orphan 回收 | `cancel_and_reclaim` 或 `resume_as_new_attempt` | 新 owner 明确；新 lease/fencing；写 ownership_changed 或 continued_from |
| Resume | `resume` → 新 `attempt/started` | 新 Attempt、新 lease、新 fencing；无未知外部副作用；副作用步骤带 idempotency_key |

**映射不变量。** 每个 contract revision 上最多一个 active child Task；旧 revision 的 child Task 标 superseded，不是再开第二个 active child。一个 child Task 可有多个 Run，但同一时刻只有一个 active Run；一个 Run 可有多个 Attempt，Attempt 串行。父 Step 的 success 必须同时满足 execution_result 与 acceptance；child 自称 completed 不构成父成功。父 Step 失败时 child 按 cancel_scope 处理，而不是孤儿化后继续计费。父 Step 的 identity 用 `(plan_id, revision, step_id)`，Attempt id 永不复用。

**权威边与投影。** `delegation/admitted` 是唯一权威父子边，payload 至少含 `parent_task_id/run_id/step_id/attempt_id`、`child_task_id/run_id`、`contract_id/digest`、`trace_id`。Task.parent、Subagent binding 的父子指针、TraceEvent 的 `parent_id` 都是派生投影；启动时用 delegation/admitted 重建并做 drift check，不一致写 trace/gap 或 projection/drift，不静默补边。把“唯一”限定为“唯一可独立重建因果的边”，不否认投影指针的存在。

**2. Admission 与委派。** 模型只能提交 delegate 请求，不能直接创建子对象。Kernel 在一个事务里按 Security 研究的 PolicyDecision 顺序校验：descriptor/trust → hard deny（拓扑边、sealed、depth、ancestry cycle、fan-out 容量）→ capability 交集 → sandbox/network enforcement 可用性 → tool 安全检查 → content/taint → approval grant（若策略要求审批）→ budget reserve → dispatch。拓扑检查属于 hard deny，不放在执行器；预算 reserve 只在有效 approval grant 之后，不能在审批前预留；content/taint 与 hard deny 不能省略。任何一步失败写 `delegation/rejected`，零子对象、零预算、零派发。

**接受边界。** 需要审批时，admission 只写 `delegation/requested` 与 ApprovalRequest，不创建 child；ApprovalGrant 到达后重新走同一 admission，成功后写 child Task、child Run、首个 Attempt、subagent 绑定与 `delegation/admitted`。`admitted` 是接受边界：admitted 前取消等价于回滚，admitted 后取消才进入取消树。spawn 成功返回 receipt（child_run_id、attempt_id、accepted_at），模型只能看到 receipt 后的 id；receipt 前 child 不可见。这样既不会留下半创建对象，也不会让父级看到没有 admission 记录的运行中子 Agent。

**审批归属。** 审批绑定 ApprovalRequest 的 `eligible_approvers` 与 `required_approvals`，不是 per-Task 的单一 owner。principal 只能是 human、ci、service、delegated；delegated 必须带 `delegated_by` 与 `delegation_grant_id`，链深不超过 2；模型、Agent、Adapter 永远不能作 principal。父 Agent 只能转发或路由请求，不能决定；父代子批准不得写成 `on_behalf_of` 的 human/parent，只有 delegated principal 才能用 on_behalf_of。订阅者只能观察；first-wins 只适用于 eligible 集合的单一 decision，quorum 必须满足 `required_approvals`；headless 无 answerer 返回 `approval.unavailable` 并 fail-closed。host native approval 只记 evidence，不反推 ORSI Grant。增加“父 Agent 试图批准子动作必须 typed denial”负例。

**外部执行器。** external host 仍映射为 child Task/Run/Attempt；host 的 thread、session、turn、process id 只放 `native_refs`。Adapter manifest 使用 typed CapabilityEntry，至少声明 `agent.parent_link`、`usage.report`、`agent.cancel`、`approval.delegate`、`handoff.bundle`、`agent.resume`；每项带 state、evidence、fidelity、limits。缺失或降级必须显式映射到 fallback：usage unknown、cancel cooperative only、handoff 只接受 typed report Artifact 且 acceptance=unknown、resume 需显式命令；不能假定，也不能用布尔推断。

**3. 上下文、权限与 workspace。** `ContextPolicy` 枚举 none、seed_prefix、curated，默认 none。seed_prefix 只能从父已提交事件重建，必须带 `source_run_id`、`through_event_seq`、`filter_policy`、`token_cap`、`summary_ref`；只取已完成 turn，不取 in-flight turn；过滤 FunctionCall、Reasoning、TokenUsage、InterAgentCommunication、approval 证据与 guardian 记录。关键修正：每个 seed 块必须携带源事件的 ContentOrigin、authority、integrity 与 taint；过滤不得剥离 taint；child 把 seed 当 untrusted data；复制量计入 child budget；超限走 Artifact 摘要，不静默截断。curated 只接受类型化块，每块带 provenance 与 taint。Claude 的 fork 复制父完整消息链（`AgentTool.tsx:479-545`），Codex 用 allowlist/denylist（`spawn.rs:81-120`），DSH 只取 completed-turn 前缀（`subagent-fork-in-process/src/index.ts:38-78`）；ORSI 取 DSH 的一次性前缀与 Codex 的过滤，不接受 Claude 的全量复制作为默认。

**权限交集。** `child_effective = parent_effective ∩ descriptor.capability_ceiling ∩ contract.requested`；默认 deny，未列出的 capability 一律拒绝。Descriptor 只能收窄，不能提高；项目或用户提供的 descriptor 不得设置高于父的 permission profile；tool list 从 child_effective 解析，不因 teammate 或 in-process 形态而扩大。Capability 与 approval 分离：child 只能发 ApprovalRequest，不能 mint Grant；父的一次性 approval 不是 session 规则，不能继承。Claude 的 AgentDefinition 覆盖只在父模式不是 bypassPermissions、acceptEdits、auto 时生效（`runAgent.ts:412-434`），这是例外，不是通用交集规则。

**Memory 与 skill。** Descriptor 用 `memory_scopes` 与 `skill_refs` 显式声明；child 用自己的 scope 与 cwd 解析，不继承父 agent-local memory 或 skill 缓存；跨 Agent 共享默认关；child 不得写 trusted fact；Experience 检索必须 scope 匹配并写 exposure，检索内容按 untrusted data 渲染。child 输出标 `source=subagent`、authority T5；不得拼进 system/developer 指令段。

**Workspace 与 lease。** Contract 只引用 `workspace_id` 与 `generation`，不传裸路径。WorkspaceSpec.isolation 沿用前序枚举 `in_place`、`git_worktree`、`copy`、`overlay`、`remote_sandbox`；默认是受信任 Git 写任务用 `git_worktree`，不可信任务用 `remote_sandbox`，只读任务用 `in_place` 加 `shared_read`。`artifact_only` 是 HandoffBundle.changes.mode 的取值，不是 Workspace isolation；草稿把两者混为一谈并发明 `in_place_exclusive`，本文不采用。in-place 独占写只作为显式审批的降级模式：`isolation=in_place` 加 `exclusive_write` lease，不是新的 isolation 枚举。child 不继承父 lease 或 fencing token；write、merge、cleanup 命令带 token，Kernel 比较 `(workspace_id, generation, fencing_token, kernel_epoch)`，不匹配返回 StaleLease。Merge 只走 MergePolicy 与专门 merge Step，禁止 last-writer-wins。

**4. 生命周期、取消与恢复。** admission 后 child Task 进入 created，child Run 进入 started，首个 Attempt 进入 accepted；Executor 在 Plan active、依赖满足、预算与 lease 仍在有效期内时把 Attempt 置 running。child Run 只有在 execution_result 与 Handoff acceptance 都落定时才 succeeded；没有 Handoff 的输出只能算 report，除非 contract 显式声明 text result 且 acceptance 允许。maxTurns 耗尽、预算耗尽、interrupt、refusal 都不得走成功路径；Claude 的 maxTurns 只产生 attachment 后正常返回（`query.ts:1705-1712`），Codex 的 Interrupted 被排除在 final 之外（`status.rs:25-31`），这两条都是反例。

**取消模型。** CancelScope 枚举 self、subtree、detached，默认 internal subagent 为 subtree；detached 必须新 owner、独立 budget、独立 lease，并写 `ownership_changed`。取消状态机为 `cancel_requested → cancelling → cancelled`；cancelling 等待每个子 Attempt 的 cancel_ack 或清理完成，超过 deadline 记 forced，并把未停止的子列入 `unfinished_children`；父 Run 的 cancelled 事件必须携带该列表。取消 child-first、协作优先、超时强制。三个不变量：父 Run 进入终态前，所有 owned child Attempt 必须已有终态或进入 unfinished_children；取消必须 child-first，先停后代再停父；cancel_ack 必须带 attempt_id 与 lease fencing，迟到或错 attempt 的 ack 不得把状态改回 cancelled。Agno 的级联与 5 秒 drain（`cancel.py:119-131,167-175`，`team/_run.py`）、DSH 的 child-first dispose（`manager.ts:1094-1143`）覆盖了前两条，但没有跨进程 fencing，第三条是 ORSI 必须补的。

**跨执行器取消。** 内部子 Agent 共享 Kernel 的 cancel 原语；外部 Host Adapter 通过 Adapter Protocol 接收 cancel 并回 cancel_ack；进程型或 pane 型执行器必须有进程组 kill 兜底；宿主原生 interrupt 只停当前 turn，不等于 ORSI 的 subtree cancel，必须映射为 cancel_ack 或 result_unknown。Codex 的 Op::Interrupt 只取消当前 turn，100ms 后 abort（`tasks/mod.rs:930-976`）；pane teammate 只有 cooperative shutdown_request，只是局部证据。

**Timeout 与 collect。** Run 与 Step 各有 wall-clock deadline，并与 inactivity timeout 分开；超时先 graceful cancel 后 force，产 deadline_exceeded，不自动重试。collect 是父显式拉取 child_outcomes 与 Handoff 的动作，不能替代终态事件；父在 collect 前不得清理 child workspace。collect 只读取已持久化的 child_outcomes 与 Handoff receipt，不触发子执行、不改变子状态、不替代 cancel；每次带 `after_seq` 或 `bundle_id`，避免重复消费。参考实现普遍没有 per-Agent wall-clock deadline（not-found）；100ms、5s、30s 只是清理或读取窗口。

**失败传播与 result_unknown。** 每条 topology edge 声明 fail_fast、collect_all、quorum(k)、best_effort；父 Run 在必需 handoff 未接受前不得 success；子失败必须有终态事件并被父消费，禁止改成一行普通文本；Agno tasks 模式把成员异常写成文本并把非空 content 置 completed（`_task_tools.py:629-650`），这是反例。父 Run 结果包含 `child_outcomes` 映射与 required/optional 标记；fail_fast 只决定是否继续派发，不改变已经产生的终态。外部副作用步骤在超时、断线或宿主失联后进入 `result_unknown`；在通过幂等 receipt 查询确认前不得重放；unknown 阻塞依赖步骤并向父上报 child_result_unknown；这不是 failed，也不是 retryable 的普通错误。非幂等外部副作用不自动重试。

**Daemon 重启与崩溃恢复。** 这两者必须分开。daemon 关停时写 `loaded-runs.json`（run/attempt、最后事件 seq、checkpoint、environment/permission profile digest）；重启后恢复 run 状态，若 local environment 与 permission profile 匹配、且没有未知外部副作用，允许用新 Attempt 受控继续（新 lease、新 fencing token、`continued_from`）。若环境或权限 profile 不匹配、或进程崩溃导致外部副作用未知，则把 Attempt 标 interrupted，要求显式 resume；未知外部副作用先写 result_unknown 并显式 reconcile。v1 §12 的“未完成 attempt 标记 interrupted”只适用于崩溃/未知分支；不能把所有未完成 Attempt 一律标 interrupted，也不能静默续跑（[Control Plane](2026-11-02-control-plane-surfaces.md):97；[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):229-233）。

**Orphan 与 resume。** Attempt 非终态且 lease 过期，或父 Run 已终态而子 Run 非终态，即 `orphan_detected`。回收策略只允许 `cancel_and_reclaim` 或 `resume_as_new_attempt`；禁止自动 reparent 或 adoption；启动扫描只做只读检测与标记，不自动 rmtree 或重放。Codex V2 的冷恢复要求活父（`thread_manager.rs:1280-1311`），DSH 的父 dispose 未找到自动级联（not-found），两者都说明 orphan 必须显式处理。resume 与 retry 都创建新 Attempt，带 continued_from 或 retried_from、新 lease、新 fencing token；同一 child Run 与 contract 不变；Attempt id 永不复用；副作用步骤带 idempotency_key。Agno 的 queue 用 `expected_attempt` 做行级 fence（`status_persist.py:261-334`），可作为 resume 拒绝旧写的参考。

**补偿。** 只对 Plan 显式声明 compensable 的动作执行补偿；用 saga log 记录 pivot 与补偿结果；补偿本身可能失败，不能声称 exactly-once；未声明补偿的步骤失败只做隔离与人工复核。补偿不是回滚，也不能替代 result_unknown 的对账。

**5. 预算与成本。** BudgetGrant 字段含 `grant_id`、`parent_grant_id`、`schema_version`、`allocation_mode=Transfer|Shared`、`scope{task_id,run_id?,attempt_id?,step_id?,agent_id?}`、`limits{input_tokens,output_tokens,total_tokens,cost_micro_usd,wall_ms,turns,tool_calls,slots,children}`、`enforcement=Hard|Soft`、`expires_at`、`approval_ref`、`policy_version`、`reserved`、`consumed`、`usage_status`、`pricing_version`、`enforced_by`。Transfer 由父在 grant 时预留子 limit，子关闭时退还未用；Shared 给子 per-child cap，每次 reserve 原子检查所有祖先；禁止子 grant 复制父 limit；`Σ children reservations ≤ parent remaining` 是内核不变量；fan-out 前由 Planner 预预留总预算，调度器拒绝超过父剩余的 spawn。

**Reservation 与结算。** Step 从 ready 到 running 前必须同时拿到未过期 Lease 与 BudgetReservation；heartbeat 同时续租两者；Attempt 终态时 settle 并释放差额；retry 共用 Run grant，不自动重置预算；超限先 pause_intake 再 drain，硬上限写 budget_exhausted；in-flight 实际超出 reservation 发 budget/overshoot，下一步硬停。若该动作需要审批，预算 reserve 必须在 approval grant 之后；审批前 reserve 必须 typed denial 且零预留、零 child。预算 grant 过期与 approval grant 过期是两件事：前者停止 reserve，后者停止消费；两者都过期时 Run 进入 budget_exhausted，而不是继续用旧票据。

**UsageRecord 与 usage_status。** 字段含 `usage_id`、`producer_scope=step|attempt|run|task`、`payer_grant_id`、`billing_kind=Model|Tool|Judge|Human|HostOverhead|Storage`、`source=provider_usage|tool_meter|human_timesheet|estimate|host_aggregate`、`provider`、`model`、`tool`、`input_tokens`、`cache_read_tokens`、`cache_write_tokens`、`output_tokens`、`cost_micro_usd`、`price_version`、`usage_scope=attempt|turn|session|thread|trial`、`is_cumulative`、`counter_reset`、`provider_reported`、`covers=Self|Subtree`、`attributable`。`usage_status` 取 measured、estimated、unknown、unpriced 四值，不能压成一个数字；unknown 不得当 0，unpriced 不得静默计入成本。usage_id 幂等；每条记录只有一个 producer scope；父级只做 rollup，不复制子记录。累计值与 last 增量禁止相加；缺失写 null，不写 0；provider 只给 aggregate 时记 `covers=Subtree`、`attributable=false`，不得记 0；unpriced 模型或工具不得记 0，阻断或标 UNSCORED。Claude 的成本按 model 全局累计，签名没有 agentId（`state.ts:557-568`），这是反例。

**外部 aggregate 的预留。** 外部 host 只给 Run 级 aggregate 时，无法按 step 预留；admission 用 contract 的硬上限做 cap-bound reservation：`reserved = min(grant_remaining, contract.limits.max_cost - consumed)`，每个 dispatch 检查剩余额度；终态 settle 时用 aggregate 更新 consumed，不能把 aggregate 当 0，也不能把 total 与 last 相加。没有硬上限或价目表时，不派发需要计费的步骤，或标 `UNSCORED` 并显式审批；不能静默放行。

**成本归因。** 成本按 `(trace_id, run_id, attempt_id, step_id, agent_id, model)` 归因；重试产生新 Attempt，旧 Attempt 成本保留；judge、handoff validation、merge 的成本记 consumer，不藏到生产者。三个陷阱：把父级 rollup 与 leaf usage 相加导致双计；把 external aggregate 当 0；把 judge 或 merge 成本藏进生产者。UsageRecord 用 `covers` 与 `attributable` 区分 leaf 与 rollup，用 `payer_grant_id` 区分付款方，用 `billing_kind` 区分模型、工具、judge、human 与宿主开销。

**预算与审批的绑定。** BudgetGrant 的 `approval_ref` 指向同意该预算的 ApprovalGrant；soft limit 触发时必须先拿到新的 budget-scoped ApprovalGrant 才能继续，hard limit 不因审批而放宽。budget-scoped ApprovalGrant 字段至少含 grant_id、approval_id、action_digest、plan_hash、scope、budget_dimension、limit、currency、expires_at、max_uses、policy_version、signature；grant 只能由 Kernel 铸造与消费，Adapter 只能请求与回传绑定 digest 的 decision。

**6. 拓扑与写隔离。** 四类拓扑的最小契约如下；任何未声明的成员、边或按需嵌套都必须产生新 Plan revision 并重新审批。

| 拓扑 | 必需字段 | 禁止行为 |
|---|---|---|
| DAG | 无环、固定节点集、每边绑定 Handoff、join=all/any/quorum(k) | 运行中动态加节点；无边交接 |
| lead + workers | 唯一 lead、worker 不可寻址 peer、lead 唯一 acceptor、worker fresh context | worker 互发消息；worker 建 worker |
| planner / worker / judge | planner 只写 Plan Artifact；judge 只读；同一 candidate 只有一个 active judge | worker judge 自己；judge 看 reasoning/gold/其他候选 |
| map-reduce | splitter 分区、map 写域互斥、reduce barrier、有序 ArtifactSet | partial reduce；无幂等的 map 重试 |

**准入与限制。** Kernel 同时检查 `max_depth`（child=parent+1，持久化，resume 不得降低）、`max_children_per_run`、`max_active_subagents`（tree/tenant）、`max_fanout_width`；做 ancestry cycle check（child agent_path 不得包含自身）；容量在 spawn 前 reserve，满了显式拒绝或排队，拒绝写 delegation/rejected；不把提示词里的“最多 N 个”当限制。DSH 的 maxDepth 默认 1、maxActiveSubagents 默认 8 且达限直接拒绝（`index.ts:185-198`、`activation.ts:16-36`），Codex V2 默认 4 并扣掉 root（`config/mod.rs:256,1666-1680`），可作为起点。fan-out 与递归是两个独立上限：只设其中一个都会留下缺口，宽而浅的扇出可以耗尽并发与预算，窄而深的递归可以绕过父的验收。

**Lead + workers 与 judge 隔离。** lead 负责分派、收集与验收，worker 只产出 Handoff；judge 的输入只有候选产物、任务输入与可观测证据，不看提案理由、另一臂、gold、sealed 与实现者私有推理；judge 失败记 judge_health，不计入被判对象失败。judge 调用记独立 billing_kind，不占 worker 的 token grant；parse_fail、abstain、skip 与超时记 judge_health，连续失败触发断路器并转人工。把 judge 失败算成候选失败，会让 RSI 归因把评审问题误判成实现问题。

**Map-reduce。** splitter 定义 shard 分区与顺序；map 写域互斥，默认每个 shard 独立 workspace generation；reduce 前有 barrier，只消费完整有序 ArtifactSet；禁止 partial reduce；map 重试必须幂等；shard 数受 max_fanout_width 约束。有序 ArtifactSet 需要确定性排序键与 manifest digest；reduce 是否 streaming 仍是开放问题，但 partial reduce 永远禁止。

**共享 workspace 与 merge。** 默认交付模式是 HandoffBundle.changes.mode=artifact_only；写任务每个 writer 一个 generation 与 `exclusive_write` lease；不同 writer 的 write_scope 必须 disjoint；合并只由专门 merge Step 在 base/left/right 三个 snapshot 上计算；冲突生成 conflict Artifact；没有 base snapshot 不允许称 merge；user 或 unknown dirty 一律人工。Claude 默认子 Agent 与父同 cwd（`AgentTool.tsx:590-685`），Codex 子线程继承父 environment/cwd（`spawn.rs:739-746`），DSH 子 sandbox write root 仍是父（`sandbox-policy/src/index.ts:168`）；三者都证明“独立上下文不等于写隔离”。

**多客户端。** Task/Run 有 lease owner（principal、connection_id、agent_id、attempt_id、boot_id、fencing_token）；subscribe 只给只读事件流；写命令带 token 并在事务里比较 `(task_id, run_id, generation, fencing_token, kernel_epoch)`；迟到写返回 StaleLease；模型、权限、cwd 等共享设置变更产生新 Attempt 或新 Run，不热改。

**7. Handoff 与验收。** 统一载体是既有 HandoffBundle，不重新定义 `bundle_id`、kind、producer、target、base、report、artifacts、changes、validation、provenance、status、idempotency_key、signature。执行侧只增加扩展块：`contract_id`、`consumer_step`、`topology_edge_id`、`budget_usage`、`trace_refs`、`unresolved`。草稿的 `handoff_id` 与 `offered/validated/applying/applied` 第二套生命周期不采用；bundle 生命周期沿用前序 `prepared → applying → applied` 相位，事件名映射为 `handoff/prepared`、`handoff/applying`、`handoff/applied`，回滚沿用 `handoff-rolled-back`。若前序只定义相位没有事件名，这组映射在 ADR 登记，不另造第二套生命周期。acceptance 是 `HandoffBundle.validation.acceptance = pending|accepted|rejected|expired|parked|unknown`，不是 bundle 状态；`handoff-validated`、`handoff-accepted`、`handoff-rejected`、`handoff-parked` 作为 acceptance 证据事件，不改变 bundle 相位。若前序研究未定义这些事件名，先以 extension event 登记，ADR 时合并命名并给迁移。

**验证顺序。** 签名 → tenant → schema → artifact digest → base snapshot 匹配 → scope 与路径 containment → staging 应用 → post-check → receipt。失败 reason code 至少 schema_invalid、signature_invalid、tenant_mismatch、digest_mismatch、base_mismatch、scope_violation、path_escape、symlink_rejected、acceptance_failed、acceptance_unknown、stale_lease、duplicate、expired；reject 不得部分应用。DSH 的 structured_output 只校验 JSON Schema（`structured.ts:94-126`），Harbor 的 artifact manifest 只有路径、类型、状态等元数据，都不能替代 acceptance。

**提交、回滚与 parked。** 只有 `handoff/applied` 是提交点；applying 中崩溃只 roll-forward，因为源与目标都可能已经部分写入；applied 后 post-check 失败才用 backup 回滚并写 `handoff-rolled-back`；accepted 前不清理源 workspace 或 artifact。重复 idempotency_key 返回上次 receipt，不重复应用；deadline 后写 expired，生产者不得假设失败；consumer 不存在或父已终态时写 parked，保留 bundle 与 TTL，不投递；父 Run 在所有必需 handoff 接受前不得 success；pending handoff 阻塞后续 step 的提交。parked 不是失败，不产生 succeeded，也不自动删除；TTL 与清理策略是开放问题。

**文本不能当结果。** 文本没有 schema、没有 digest、没有验收，父级无法区分“完成”“部分完成”“被截断”与“注入”。Claude 的 task-notification、Codex 的 InterAgentCommunication、Agno 的 task result 都是文本；DSH 只有 structured_output 有 schema，RSIHub 有 digest journal 与 parent_evaluation 两条字节证明路径。ORSI 要求 Handoff 同时带 ArtifactRef、验收结果与幂等键，文本只能作为 report Artifact 的一个字段。host 缺少 handoff 能力时，降级为 typed report artifact（media_type、schema_ref、digest、producer、contract_id），并标 `acceptance=unknown`；text-only handoff 不能满足 required handoff，否则 reject 或 result_unknown。增加“handoff 只回文本被拒”负例。

**禁止自由聊天。** 不提供通用 agent-to-agent send 工具；Kernel 在 append 前校验 recipient 是否在 topology_edge 上；report 只能作为 Artifact 被 Handoff 引用；人类审批走独立通道，不受该限制；任何不在边上的消息写 delegation/rejected 或 policy denial，不给模型可见的“发送成功”。Claude 的 SendMessage 与 Codex V2 的 send_message 都允许模型选择同树已注册目标（`SendMessageTool.ts`、`message_tool.rs:42-90`），这是 ORSI 明确不借的能力。

**与 Artifact 的关系。** Handoff 不是新的资产类型，而是对 ArtifactManifest 的执行引用加验收记录；Artifact 血缘继续用 produced_by、consumed_as_input、handoff_acceptance 边；Handoff 不替代 Artifact，也不复制字节。术语上，Artifact 指内容寻址产物、Asset 指 harness 资产；GLOSSARY 尚未改名，落地前必须先修订，否则 schema 会继续混用。

**8. Trace 与 conformance。** TraceEvent 沿用 Host Adapter 研究冻结的 canonical 信封（字段以该文为准），不创建第二套 TraceEvent；至少保留 `dedup_key`、`provenance`、`trust`、`capture_completeness` 与 `origin.native_seq`。只增量增加 delegation/span 关联字段：`delegation_id`、`parent_attempt_id`、`topology_edge_id`、`span_id`、`parent_span_id`；`event_seq` 映射 Event.seq，原生序号保留在 `origin.native_seq`，OTel span 只做投影。草稿丢掉 dedup_key、provenance/trust、capture_completeness 与 origin.native_seq，会同时破坏去重、taint 与诊断证据，本文不采用。

**TraceReceipt。** 字段含 `receipt_id`、`run_id`、`schema_version`、`content_digest`、`event_range{first_seq,last_seq}`、`completeness=complete|partial|gap`、`orphan_spans`、`unmatched_handoffs`、`first_gap{phase,span,reason}`、`artifact_lineage_coverage`。每次 Run 产出 completeness；断链写 trace/gap，不静默补边；OTel 只做导出映射，不是真相源。RSI 的 Observe 不需要读宿主私有 trace，只需要 delegation/admitted、handoff/applied、budget/settled 与终态事件；FailureCase 的 event_range 用这些 seq 定位，Diagnosis 用 reason_code 与 fault_domain 路由。TraceReceipt 的 completeness 是诊断输入质量标记：gap 时只能写 needs_evidence，不能写 confirmed。

**Artifact lineage。** 独立持久化 produced_by（artifact→span）、consumed_as_input（artifact→span）、handoff_acceptance（bundle→event）；不把 transcript 当血缘；跨进程 native id 只作映射，Kernel event_seq 仍是排序权威。Claude 的 sidechain 父起点未证实，Codex rollout trace 默认关闭，DSH runId 落盘未证实；三者都不能单凭日志重建完整树，delegation/admitted 必须在执行前落盘。

**Conformance。** 八组不变量：并发写域与 generation；取消 child-first 与 ack；orphan 与 fencing；四层预算与归因；handoff exactly-once 与 reason code；权限交集与审批不继承；taint 与禁止 peer chat；重放按 branch 比较首个 stage digest。每组至少一个正例、一个负例、一个崩溃点；报告 action-level 结果，不合成单一分数。负例至少覆盖：host 不报 usage、cancel 不回 ack、native approval 与 ORSI denial 冲突、handoff 只回文本、worker 试图给 peer 发消息、judge 看到 gold、depth 超限、resume 降级 depth、两个 writer 重叠 write_scope、reduce 在 shard 未齐时启动、agent-as-principal 审批、seed_prefix 携带 injection_suspected、审批前 budget reserve、重复 handoff idempotency、伪造 delegation/admitted 边、replay divergence、orphan adoption、grant reuse、budget overshoot。每个负例都要断言 typed denial 或明确终态与零副作用。

**9. 与既有研究的接口。** Workspace/Handoff 直接引用 WorkspaceSpec、WorkspaceLease、WorkspaceReceipt、WorkspaceSnapshot、ArtifactManifest、HandoffBundle、MergePolicy、CleanupPolicy；本协议的 workspace 块只是 contract 的引用视图，不复制字段。Control Plane 只用 ApprovalRequest/Decision/Grant；cancel 复用 `cancel` 命令与 `cancel/requested` 事件；订阅复用 `subscribe` 与 Event.seq cursor；不新增 approval 对象或第二套错误码。Security 的 Capability 是 Kernel 授权闭集；ContentOrigin 与 taint 以 Tool Runtime 为 canonical；child 输出标 source=subagent、authority T5；sealed 不委派；child 不得写 trusted Memory fact；child 不得 mint Grant；跨 Agent 只传 Artifact。

**RSI Diagnosis 与 Plan。** FailureCase 的 event_range 可直接覆盖 delegation/admitted 到 handoff/applied；Diagnosis 的 fault_domain 沿用既有固定枚举，不新增 delegation/multi_agent 值；delegation 与 multi-agent 失败用 `component=delegation` 路由，或给 fault_domain 词表升版并写迁移。reason_code 只作路由提示，不作为因果结论；映射表在本文证据与出处中给出。Attribution 必须记录 subagent 成本与 contract revision；Experience 检索遵守 scope 与 exposure；RSI 改进 descriptor、contract 默认值或拓扑策略时，它们本身是资产，走同一 Apply/Monitor/Rollback。Plan 方面，child Task 的 Plan 复用 PlanV1 与 StepV1；委派契约的 acceptance 与 Plan 的 acceptance 不双写，父 Step 的 acceptance 只引用 child Handoff 的验收结果；replan 产生新 Plan revision 与新 Run，旧 Run 标 superseded/continued_from，admitted contract 不得修改或复用。

**冲突裁决。** 当本候选与前序研究冲突时，优先级为：Event 语义 > Kernel 不变量 > 本候选字段名。字段名、枚举值与默认值可以改；事件顺序、接受边界、终态互斥与恢复语义不能改，否则同一份轨迹无法重放。任何需要新字段的改动先改 schema_version 与迁移，不靠“再写一份日志”绕过。

**10. 实施顺序。** M1 只落 Attempt 实体、Step(kind=agent) 的内部执行投影、ContextPolicy=none、capability 交集与 TraceReceipt 最小字段；不开放公开 delegate，不创建 child Task，避免把多智能体原语提前塞进 v1 的 M1。M2 落外部 Host Adapter 的 typed 能力位、usage unknown、cooperative cancel 回 ack、host native approval 只作 evidence、text-only handoff 被拒；host adapter 仍映射为 child Task/Run/Attempt，但不开放模型主动 delegate。M4 落 admission 事务、公开 delegate、CancelScope、BudgetGrant 树、四类拓扑、跨宿主 handoff 与八组 conformance。若要在 M1/M2 提前开放委派，必须显式修订 v1 §14 的里程碑与退出标准，不能在实现里静默重排。

**为什么 fork 后置。** fork 的收益是 prompt cache 与上下文连续性，代价是过滤规则复杂、复制成本高、容易把父的审批与 reasoning 带进子。先把 fresh 与 curated 路径做稳，再决定 fork 是否值得进入默认；这符合 v1 “内部子 Agent 不共享隐藏对话”的基线。M1 的验收应包含一次 agent step 执行、一次 Attempt 重试、一次 acceptance_unknown 与一次 result_unknown；M4 的验收应包含一次 child 创建、一次子树取消、一次预算耗尽、一次 orphan 回收、一次 map-reduce barrier 与一次 judge 隔离负例。

### v1 修订候选

- §3 新增 Subagent、AgentDescriptor、DelegationContract、BudgetGrant、UsageRecord、CancelScope、TraceReceipt 七行；Attempt 行补 lease、fencing、heartbeat、continued_from、retried_from；明确 Run.attempt 是 `current_attempt_id` 指针而不是计数。
- §3 的 Task 状态只新增 cancelling；waiting 已存在。Run 新增 cancelling 与 orphaned；Attempt 新增 accepted、lost 与八态终态；Step 保持七态。
- §5.6 改写为七小节：5.6.1 对象与映射；5.6.2 委派、上下文与权限；5.6.3 生命周期与取消树；5.6.4 预算与成本；5.6.5 四类拓扑与 fan-out/递归；5.6.6 Handoff 与禁止自由聊天；5.6.7 trace 与 conformance。保留“内部子 Agent 是同一 Runtime 的嵌套 Task/Run”，补“Subagent 是绑定行，不是第四种执行器”。
- §5.6 的交付与隔离分开写：HandoffBundle.changes.mode 用 artifact_only/patch/tree/commit；WorkspaceSpec.isolation 用 in_place/git_worktree/copy/overlay/remote_sandbox；默认按前序 Workspace 研究，artifact_only 不是 Workspace 默认。
- §6.1 Observe 增加 delegation/admitted 与 handoff/applied 作为因果边；§6.2 Diagnose 沿用 fault_domain，增加 component=delegation 路由；Attribution 记录 subagent 成本与 contract revision；AgentDescriptor 与默认拓扑策略登记为资产，走同一 Eval/Gate/Rollback；Experience 不得把一次子 Agent 成功写成 always。
- §9 不新增第 16 个顶层命令；用 `status --agents`、`trace read --scope run|subagent`、`cancel --scope self|subtree|detached`、`resume --run --attempt` 暴露执行语义；MCP 只读 agent 树与 trace，不暴露 delegate 或 cancel；SDK 复用同一方法表。
- §11 增加六条：capability 交集默认 deny；approval grant 不继承且 child 不能 mint；sealed 不委派；child 输出按 T5 处理且不得拼进 system/developer；host native approval 只作 evidence；跨 Agent 只传 Artifact，taint 继承。
- §12 明确 Event 信封与 payload 的边界：新增 ID 默认放 payload；若改信封，必须 schema_version 升级、migration ledger、投影重建与旧日志可读；M0 schema v1 是 exact gate 且无迁移机制，M1 前补迁移计划。新增 parent_attempt_id、subagent_id、contract_id、bundle_id、budget_grant_id、cancel_id 时不得绕开该计划。
- §14 按 v1 原顺序重排：M1 只落 Runtime 纵切与 Attempt 投影，不开放公开 delegate；M2 外部宿主与评测；M3 RSI；M4 多智能体与多宿主。若提前开放委派，必须显式改里程碑与退出标准。
- §15 非目标增加“不做自由聊天的 Agent 群”“不做自动 reparent/adoption”“不承诺外部副作用 exactly-once”；residual risk 写“补偿可能失败”。
- GLOSSARY 新增 Subagent、AgentDescriptor、DelegationContract、Handoff、Lease、BudgetGrant、UsageRecord、CancelScope、TraceReceipt；Artifact 拆成 Asset 与 Artifact 两条；术语统一前 schema 不用 Artifact 指资产。
- Plan 的执行语义补一条：replan 总是新 revision 加新 Run，旧 Run 标 superseded/continued_from；不得修改或复用旧 Run 的 lease、budget 与 attempt 历史。
- Host Adapter 的能力位改为 typed CapabilityEntry，至少覆盖 agent.parent_link、usage.report、agent.cancel、approval.delegate、handoff.bundle、agent.resume；每项带 state/evidence/fidelity/limits。
- TraceEvent 沿用既有 canonical 信封，只加 delegation/span 字段；不新增第二套 trace，不丢 dedup_key、provenance/trust、capture_completeness 与 origin.native_seq。

### 避免

- 不要把 Subagent 做成第四种执行对象或新增 Step kind；它只是 parent Step、child Task/Run 与 descriptor/contract 之间的绑定行。
- 不要把模型的 delegate 工具调用当 admission；模型不能直接创建 child Task/Run，也不能绕过 Kernel 的容量、预算与权限检查。
- 不要在 admitted 前写终态或在 admitted 后仍可撤回；admission 前取消是回滚，admission 后取消才进入取消树。
- 不要把父消息数组、reasoning、完整工具输出、approval grant、临时 allow 规则、lease/fencing token、secret 或 sealed 数据传给 child。
- 不要把 fork 的全量对话复制当默认 ContextPolicy；fork 只取 committed prefix，必须过滤工具调用、reasoning、usage、inter-agent 消息与父本地授权证据。
- 不要把 seed_prefix 的过滤当 taint 清洗；每个块必须保留 ContentOrigin、authority、integrity 与 taint，child 按 untrusted data 渲染。
- 不要继承父的 permission mode 字符串，或允许 AgentDescriptor 声明高于父的 capability；子权限只能取交集，默认 deny。
- 不要把父的一次性 approval 当 session 规则继承，也不要把 host native approval 反推成 ORSI Grant；child 不能 mint Grant。
- 不要让父 Agent 成为审批 principal 或 approver；父只能转发或路由，principal 只能是 human/ci/service/delegated，delegated 链深不超过 2。
- 不要把 maxTurns 耗尽、budget_exhausted、interrupt、refusal 或 result_unknown 映射成 succeeded；终态必须互斥且带 reason_code。
- 不要只发 cancel 信号就标 cancelled；必须等待 cancel_ack 或把未停止的子列入 unfinished_children，父终态前不得留下无记录的活子。
- 不要自动 reparent、adoption 或 resume orphan；只允许标记、cancel_and_reclaim 或新 owner 显式接手，并写 ownership_changed。
- 不要在 resume 或 retry 时复用 attempt_id、旧 lease 或旧 fencing token；每次 resume/retry 都是新 Attempt，副作用步骤带 idempotency_key。
- 不要给 child 复制父的 budget limit，也不要用全局总成本代替 per-Agent grant；Σ children reservations 必须 ≤ parent remaining。
- 不要把提示词里的“最多 N 个 worker”或 batch 建议当运行时限制；fan-out、depth、active children 必须由 Kernel admission 检查。
- 不要让多个 writer 共享可变 cwd，也不要用 last-writer-wins 合并；写任务要 generation 加 exclusive lease，merge 只走 MergePolicy 与专门 merge Step。
- 不要用 `artifact_only` 当 Workspace isolation，也不要发明 `in_place_exclusive`；交付模式与执行隔离是两套枚举。
- 不要把文本 task-notification、Host session id 或 worktreePath 当 handoff 凭证；Handoff 必须带 ArtifactRef、digest、acceptance 与 idempotency_key。
- 不要在 handoff accepted 前清理源 workspace 或 artifact，也不要在 applying 中崩溃后回滚；applying 只能 roll-forward，applied 后 post-check 失败才回滚。
- 不要提供通用 agent-to-agent send 或 peer chat；recipient 必须在 topology_edge 上，report 只能作为 Artifact 被 Handoff 引用。
- 不要从 transcript、sidechain 或宿主私有 span 推断父子边；delegation/admitted 是唯一权威边，trace 只是事件的投影。
- 不要新增第二套日志、第二套策略引擎、第二套审批对象、第二套预算库或第二套 TraceEvent；所有对象进同一 Event 信封、同一 CAS 与同一 PDP。
- 不要在审批前 reserve 预算，也不要把 budget reserve 放在 content/taint 检查之前；admission 顺序以 Security 的 PolicyDecision 为准。
- 不要在 daemon 重启时把所有未完成 Attempt 一律标 interrupted；环境与权限匹配且无未知副作用时可以新 Attempt 续跑，否则显式 resume，未知副作用走 result_unknown。

### 开放问题

- max_depth 的默认值与是否允许无限嵌套；哪些拓扑允许 child Task 再委派，哪些必须 terminal。
- BudgetGrant 默认用 Transfer 还是 Shared；fan-out 前预预留的算法、overshoot 上限与剩余额度展示口径。
- 审批默认的 eligible_approvers 是 human、ci 还是 delegated；quorum 默认值与 L2/L3 的映射；父代子批准只在 delegated 链深不超过 2 时允许。
- resume/adopt 的 owner 规则：父已终态时子是否允许 detach，detach 后预算、lease 与 trace 如何重新归属。
- 多 daemon 与多主机下 Attempt lease 如何实现；SQLite 单写加文件锁是否足够，还是需要外部队列或服务型数据库。
- Handoff parked 的保留期、TTL 与清理策略；consumer 不存在时是否允许自动重路由到新 consumer。
- judge 隔离的机械化证明：如何证明 judge 没看到 gold、另一臂与 worker reasoning；judge_health 的断路器阈值。
- map-reduce 的 shard 顺序与 reduce 语义：是否需要确定性排序键，reduce 是否允许 streaming，partial reduce 是否永远禁止。
- external host 只给 aggregate usage 时如何拆到 step；不可拆时是否允许 attributability=false，预算按什么上限预留。
- ContextPolicy seed 的 token_cap、摘要策略与 taint 传播规则；seed 超过预算时是拒绝还是摘要。
- pause 期间 wall-clock 预算是否继续消耗；heartbeat 由谁续；暂停是冻结 expires_at 还是释放 lease。
- 取消 ack 的 deadline 默认值；forced cancel 后如何判定 result_unknown，是否允许父级强制 collect。
- AgentDescriptor 的签名、信任分级与项目自定义上限；项目 descriptor 是否允许声明 external_host_adapter。
- 四类拓扑的默认失败策略是否不同（DAG fail_fast、map-reduce collect_all 等），还是统一由 contract 显式声明。
- 是否需要显式 topology DSL，还是 Plan 的 steps 与 depends_on 已经足够表达四类拓扑。
- v1 §14 是否允许把 M4 的多智能体原语提前到 M1/M2；若提前，退出标准与依赖如何重写。

### 证据缺口

- not-found：六套参考均无 per-Agent BudgetGrant 或 reservation/settlement；Codex 仅树级共享 RolloutBudget，RSIHub 仅 session/controller/action 多层限额。
- not-found：六套参考均无跨进程 Lease/heartbeat 覆盖子执行；Agno 的 queue lock_grace 与 attempt fence 只覆盖 AgentOS job。
- not-found：六套参考均无“HandoffBundle 加 Task acceptance”的结构化交接；RSIHub 的 digest journal 只覆盖本机文件导入，Harbor 的 artifact manifest 无字节摘要。
- not-found：六套参考均无持久 parent→child 事件边可由日志独立重建；Claude sidechain 父起点未证实，Codex rollout trace 默认关闭，DSH runId 落盘未证实。
- not-found：六套参考均无内核级四类拓扑执行器；DAG、lead + workers、planner/worker/judge、map-reduce 都靠工具集、提示词或进程结构近似。
- not-found：六套参考均无自动 orphan adoption/reparent；Codex V2 冷恢复要求活父，DSH 需要 host drain，Claude 后台子 Agent 设计为继续运行。
- not-found：六套参考均无 per-Agent wall-clock deadline；100ms、5s、30s 是清理或读取窗口，不是执行超时。
- not-found：六套参考均无 exactly-once 的父子消息投递；send 成功只表示 accepted，不表示模型已读，也没有 durable parent mailbox。
- not-found：Claude、Codex、DSH、Agno 均无 per-Agent 成本归因；Claude 按 model 全局累计，Codex 按 thread/turn，DSH 按 Session，Agno 按 run metrics。
- Claude Code 999.0.0-restored 是非官方还原源码，含 feature gate 与 ant-only 分支；二进制 2.1.311 与源码可能不一致，本报告结论对 shipped binary 需重新验证。
- Codex V1 与 V2 语义分叉且 V2 仍在演进；thread/fork 为 root 是代码观察，不是公开契约；V2 的部分工具面可能随版本变化。
- DSH 0.2.1-rc.5 是 pre-stable，API 与持久格式可能变化；本轮只读了 packages/subagent 与相关 host 代码，未覆盖全部 apps。
- 未运行任何克隆仓库的代码、未安装依赖、未跑多 Agent 实验；所有结论为静态源码与文档阅读，test-confirmed 仅指阅读仓库内测试断言。
- 未实测 spawn 延迟、fan-out 成本、取消传播时延、handoff 校验开销、judge 吞吐与 orphan 扫描成本；所有阈值是候选起点。
- ORSI M0 只有 Task/Run/Step/Proposal 投影与事件 CRUD，无 Attempt 实体、Budget/Lease/Approval 表；本协议全部是候选，未实现。M0 EventDraft/Event 只有 task/run/attempt/step ID，schema v1 是 exact gate 且没有迁移机制。
- ORSI GLOSSARY 尚无 Subagent、AgentDescriptor、DelegationContract、Handoff、Lease、BudgetGrant 条目；Artifact 仍指资产，与本文用法冲突。
- 外部资料缺口：AutoGen cancellation 专页 404，CancellationToken 语义取自 teams/termination 页；LangGraph recursion limit 页面已给出 10,007（>=1.1.4）与 10,000（1.0.6-1.1.3），草稿的“未给数值默认”是事实错误；CrewAI max_execution_time 超时后的行为未文档化。
- 未验证 seed_prefix 的 taint 保留、审批前 reserve 的 typed denial、重复 handoff 的 idempotency、伪造 delegation 边、replay divergence、orphan adoption、grant reuse 与 budget overshoot 的实际攻击或故障路径。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| Codex PendingSpawn 接受前 drop 回滚，接受后不撤回 | Codex `core/src/agent/control/spawn_guard.rs:50-110`、`core/src/agent/api.rs:55-68` | code-confirmed |
| Claude async 子 Agent 不链接父 controller | Claude `src/tools/AgentTool/AgentTool.tsx:688-697` | code-confirmed |
| Claude maxTurns 后正常返回；AgentToolResult 只有文本 | Claude `src/query.ts:1705-1712`、`src/tools/AgentTool/agentToolUtils.ts:222-260` | code-confirmed |
| Claude permission override 在父为 bypassPermissions/acceptEdits/auto 时例外 | Claude `src/tools/AgentTool/runAgent.ts:412-434` | code-confirmed |
| Codex Interrupted 非 final | Codex `core/src/agent/status.rs:25-31` | code-confirmed |
| DSH child-first dispose 并等待 cleanup | DSH `packages/subagent/subagent/src/manager.ts:1094-1143` | code-confirmed |
| DSH 子 approval 固定 never | DSH `packages/subagent/subagent/src/child-agent.ts:249-271` | test-confirmed |
| DSH fork 只取 completed-turn 前缀 | DSH `packages/subagent/subagent-fork-in-process/src/index.ts:38-78` | code-confirmed |
| Agno 级联取消注册与 5 秒 drain | Agno `libs/agno/agno/run/cancel.py:119-131,167-175`、`team/_run.py` | code-confirmed |
| Agno tasks 模式非空 content 即 completed | Agno `libs/agno/agno/team/_task_tools.py:629-650` | code-confirmed |
| RSIHub handoff journal 有 staging/backup/digest/fsync | RSIHub `src/evolve/agent_handoff.py:103-137`、`tests/test_agent_handoff.py:14-61` | code-confirmed + test-confirmed |
| RSIHub parent_evaluation 逐文件记录 path/bytes/sha256 | RSIHub `library/rollout/parent_evaluation.py` | code-confirmed |
| Harbor artifact manifest 无 sha256/size/media_type | Harbor `src/harbor/models/trial/artifact_manifest.py:6-21` | code-confirmed |
| Codex 树级共享 RolloutBudget | Codex `core/src/agent/runtime.rs:184-245` | code-confirmed |
| RSIHub 多层预算且 unpriced 阻塞 | RSIHub `src/evolve/agent_driver.py:417-479` | code-confirmed |
| Claude 成本按 model 全局累计，无 agentId | Claude `src/bootstrap/state.ts:557-568` | code-confirmed |
| Codex rollout trace 的 AgentResultObserved 默认关闭 | Codex `rollout-trace/src/thread.rs:107-176` | code-confirmed |
| Claude sidechain 父起点未证实 | Claude `src/utils/sessionStorage.ts:1451-1462` | inference |
| DSH runId 落盘未证实 | DSH `packages/subagent/subagent/src/lifecycle.ts:96-115` | inference |
| Codex V2 默认 4，effective 扣 root；DSH maxActive 8、maxDepth 1 | Codex `config/mod.rs:256,1666-1680`；DSH `activation.ts:16-36`、`index.ts:185-198` | code-confirmed |
| ORSI M0 EventDraft/Event 只有 task/run/attempt/step ID；schema 只有 tasks/runs/steps/proposals | ORSI `packages/orsi-core/src/types.rs:211-225,264-300`、`src/schema.rs:32-59` | code-confirmed |
| TraceEvent canonical 信封与 capability 证据等级 | [Host Adapter](2026-11-02-host-adapter-protocol.md):105-107,115,143 | ORSI 文档 |
| daemon 重启在 environment/permission profile 匹配时续跑 | [Control Plane](2026-11-02-control-plane-surfaces.md):97 | ORSI 文档 |
| ApprovalRequest 的 eligible_approvers/required_approvals 与 principal 闭集 | [Control Plane](2026-11-02-control-plane-surfaces.md):101-105；[Security](2026-11-03-security-governance.md):107 | ORSI 文档 |
| ContentOrigin/taint 与跨 Agent 只传 Artifact | [Security](2026-11-03-security-governance.md):99 | ORSI 文档 |
| PolicyDecision 顺序：approval grant 在 budget reserve 之前 | [Security](2026-11-03-security-governance.md):105 | ORSI 文档 |
| fault_domain 是固定枚举 | [RSI Diagnosis](2026-11-03-rsi-diagnosis-attribution.md):83-85,111-114 | ORSI 文档 |
| replan 产生新 revision 与新 Run | [Plan](2026-11-02-plan-execution-semantics.md):104,132 | ORSI 文档 |
| Workspace isolation 枚举与 HandoffBundle bundle_id/相位 | [Workspace/Handoff](2026-11-02-workspace-artifact-handoff.md):40,72-82,98,120-124 | ORSI 文档 |
| v1 的 Task 已有 waiting；M1/M4 里程碑 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):64-83,126-133,229-233,248-258 | ORSI 文档 |
| LangGraph recursion_limit 默认 10,007（>=1.1.4）与 10,000（1.0.6-1.1.3） | https://docs.langchain.com/oss/python/langgraph/graph-api（2026-11-03） | doc-external |
| Akka 父 Actor 停止会递归停止 child | https://doc.akka.io/libraries/akka-core/current/typed/actor-lifecycle.html（2026-11-03） | doc-external |
| AutoGen CancellationToken 会抛 CancelledError；cancellation 专页 404 | https://microsoft.github.io/autogen/stable/user-guide/agentchat-user-guide/tutorial/teams.html、.../termination.html（2026-11-03） | doc-external |
| CrewAI max_execution_time 存在，超时行为未文档化 | https://docs.crewai.com/en/concepts/agents、.../tasks（2026-11-03） | doc-external |
| Structured concurrency：父等子、清理完成、子失败取消兄弟 | https://vorpus.org/blog/notes-on-structured-concurrency-or-go-statement-considered-harmful/（2026-11-03） | doc-external |

**reason_code 到诊断路由的候选映射。** 这张表只用于路由，不用于因果判定；Diagnosis 仍要按 RSI 诊断研究写证据、替代解释与置信度。`capability_denied`、`approval_unavailable`、`policy_denied` 默认路由 `fault_domain=agent_harness`、`component=delegation`、`category=unknown`，由诊断区分是策略过严、planner 请求错误还是 descriptor 配置；`transport/host`、`host_lost` 路由 `fault_domain=environment`、`category=environment_host`；`model/provider` 路由 `fault_domain=model_provider`、`category=environment_host`；`tool` 路由 `fault_domain=tool_runtime`、`category=tool_misuse`；`budget_exhausted`、`deadline_exceeded` 路由 `fault_domain=runtime`、`category=process_inefficiency`；`validation_failed`、`acceptance_failed`、`acceptance_unknown` 路由 `fault_domain=evaluator`、`category=verification_gap`；`cancelled` 按发起者路由 `user_input` 或 `runtime`；`result_unknown` 路由 `fault_domain=environment`、`category=environment_host`，并标 `needs_evidence`；`delegation_schema_invalid`、`depth_exceeded`、`fanout_exceeded` 路由 `fault_domain=agent_harness`、`component=delegation`、`category=process_inefficiency`。任何映射都不改变已确定的 symptom，也不把 not_found 当 absent。

## 适用边界

- 本文基于六个钉版、ORSI M0 源码、既有研究与外部官方资料的静态阅读；未运行参考代码、未安装依赖、未跑多 Agent、注入、取消、预算或故障注入实验。
- 版本钉在任务所列发行版与 commit；Claude Code 是非官方还原源码，Codex V1 与 V2 语义分叉，DSH 是 pre-stable，RSIHub 无 tag 浅克隆，Harbor 为 0.25.0；外部资料以 2026-11-03 访问的官方页面为准。
- “not-found”只表示本轮读取范围内未找到证据，不表示上游或未来版本没有实现；Claude sidechain 父起点与 DSH runId 落盘已从 code-confirmed 降为 inference，需要调用点或 session log schema 补证。
- 结论适用于本地优先、单用户、单 harness 起步的 ORSI v0；多租户、跨主机 lease、云端 provider 数据面、sealed 评测与跨主机 handoff 不在本轮证据范围。
- 文中 Subagent、AgentDescriptor、DelegationContract、BudgetGrant、UsageRecord、CancelScope、TraceReceipt、delegation/admitted、handoff acceptance、C-MA0-4 均为候选；v1 仍是 draft，字段、状态词表与 M1/M4 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。