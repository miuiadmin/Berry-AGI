# Plan 表示与执行语义：Step 类型、依赖边、验收、重规划与人工门

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对八个参考实现的 Plan/Step 表示、验收、版本化、重规划与人工介入机制，回答 ORSI v1 的 Plan 应自建什么、可借什么、哪些只是提示词约定；本文是候选协议，不是已定决策。

## 问题

ORSI 在 2026-11-01 已扩展为「完整 Agent runtime + RSI 改进层」，[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) 的 §3 给出 Plan 与 Step 的字段名，§5.1 要求 Planner 输出强类型 Plan，§5.2 要求 Executor 只执行已授权的 step，§5.6 规定 Agent step 的两种执行器，§14 把可重放与可恢复列为 M1 退出门槛。

这些句子还没有可执行契约：Plan 的 schema、状态、身份与版本规则未定，Step 的验收、预算、审批与边语义未定，重规划与人工介入的事件与权限未定。

本轮回答一个工程问题：ORSI v1 的 Plan 应自建哪些机制、哪些可借参考实现、哪些只是提示词约定而不能证明。

子问题一：Plan 与 Step 用什么表示，Step 类型、依赖边与输入输出如何声明。

子问题二：验收、版本化与重规划如何定义，失败如何分类与恢复。

子问题三：计划审批与运行中人工介入发生在哪一步、绑定什么、能否改写。

本文的范围是 Plan 作为运行工件，不是宿主 Plan mode 的产品行为；宿主计划文件的恢复、编辑与 UI 只作为审批形状参照。

去重：ready 谓词的基础形式、Task/Run/Attempt 粒度、事件日志与租约见[内核与调度控制面深研](2026-11-01-kernel-scheduler-control-plane.md)；拓扑与角色分权见[多智能体编排深研](2026-11-01-multi-agent-orchestration-deep-dive.md)；A0 到 A3 调用审批与 ApprovalGrant 字段见[工具运行时与安全深研](2026-11-02-tool-runtime-security.md)；统计纪律与四态见[P0 协议深研](2026-11-01-p0-protocols.md)。本文只引用这些结论，补 Plan/Step 表示、验收、重规划与人工门。

## 方法与来源

- 材料：Raven 0.2.6、HiRoute 0.3.1、Agno 3.1.12、HarnessOfHarness 077bf42、DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、RSIHub d655429；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- 编排：四个并行分析视角（表示与 Step 类型、验证与版本化、人工审批、计划质量），再由一个综合作者合并，最后红队核对 locator 与语义。
- 纪律：只读；未运行任何克隆仓库的代码、未安装依赖、未执行脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed（file:line）、doc-confirmed、paper 或 benchmark、article-only、practitioner、inference；未找到实现证据时写「未找到实现证据」，不写「没有实现」。
- 阅读范围：Raven 的 DAG 图、runner、verdict、replan 与 stint；HiRoute 的 agent_plan、plan_authoring、planner 与 delegation；Agno 的 Step、workflow 与 HITL；HoH 的 planner、tester 与 verifier；RSIHub 的 run plan 与 execution；DSH、Codex、Claude Code 的 Plan 与审批路径。宿主能力矩阵不重复。
- 基线：[术语表](../GLOSSARY.md)、[范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)、架构 v1 的 §3、§5.1、§5.2、§5.6、§14 与[决策推进计划](../plans/2026-10-31-orsi-open-decisions.md)。
- 边界：静态阅读；不做故障注入，不测并发或崩溃恢复；所有阈值都是各实现默认值或配置起点，不是 ORSI 不变量。

## 结论

### 论点

钉住版本的样本只能证明三件事：派发前的结构校验（Raven、HoH、RSIHub）、不可变内容加摘要与 CAS 的版本化（HiRoute）、以及运行内的暂停、重试与替换（Agno、Raven）；它们都不能证明计划语义正确、验收可靠或重规划原子，Codex、DSH 与 Claude Code 的 Plan 仍是文本、清单或 Markdown 文件。

候选的 ORSI v1 Plan/Step 契约是：Plan 是不可变、内容寻址、schema 版本化的数据工件，Plan 工件状态与 Run 结果分层；重规划总是新 revision 加新 Run；ready 的边必须等验收落定；计划审批 fail-closed 且绑定内容摘要；UNSCORED 只用于 eval 覆盖不足，SKIPPED 永不等于成功。

可借的是表示骨架与决策表，不是整段协议：Raven 的类型化 DAG、派发前校验、outcome 枚举与依赖级联；HiRoute 的 draft → preview → apply → 不可变版本 → head 生命周期；Agno 的 StepRequirement 形状与拒绝/超时策略表；RSIHub 的 schema 版本、自校验不变量与原子写。

### 关键发现

**1. 样本中的 Plan/编排表示有五类，只有 Raven 同时具备 Step 级 DAG、依赖边与派发前静态校验。** 类型化 Plan 工件是 Raven 的 `SubAgentDagSpec` 与 `DagNodeSpec`（`raven/agent/subagent/dag_graph.py:55-197`）、HiRoute 的 `PlanVersionV1`（`crates/domain/src/agent_plan/version.rs:33-134`）与 RSIHub 的 `EvaluationRunPlan`（`src/evolve/evaluation/run_plan.py:8-36`）；可序列化对象图是 Agno 的 `Workflow`/`Step`，`to_dict` 只序列化可执行配置而没有 plan 身份或版本（`libs/agno/agno/workflow/workflow.py:1228-1330`）；可执行代码是 DSH workflow 的 JavaScript 脚本（`packages/workflow/workflow/README.md:12,36`）；受限 Markdown 是 HoH 的 development document；纯文本是 Codex 的 `<proposed_plan>` 块（`codex-rs/collaboration-mode-templates/templates/plan.md:96-128`）与 Claude Code 的 Markdown 计划文件（`src/utils/plans.ts:119-144`）。Agno Workflow 与 DSH workflow 是可执行编排，不是带身份、版本与验收的 Plan 工件；宿主 Plan mode 不能作为 ORSI 的执行契约参照。Raven 的 `planning.py` 还明确写着「Raven has no global planner」，其 DAG 是模型通过工具参数提交的契约，不能证明存在全局 Planner（`raven/agent/harness/planning.py:1-15,30-37`）。

**2. Raven 的 Step 只有 subagent 一种执行者，节点 schema 没有 kind、验收、预算、审批或隔离字段。** `DagNodeSpec` 的字段固定为 id、subagent、node_summary、prompt_template、depends_on、skills、mcps、inputs、instance、routes、select、when，`extra=forbid`（`raven/agent/subagent/dag_graph.py:55-171`）；整图只有 task_summary、nodes、confirm，且 docstring 明确说节点级 confirm 被刻意移除，因为 runner 不能中途暂停审批（`dag_graph.py:174-197`）。ORSI 的六类 Step、Step 级验收、预算、审批与隔离字段不能从 Raven 推导。

**3. Raven 的 validate_and_order 是最接近 Kernel 校验器的参照，但只覆盖结构合法性。** 它检查唯一 id、依赖可解析、无环、`{{ dep.output }}` 必须对应声明依赖（default-deny）、文件引用受 root confinement、routes/select/when 只读依赖，并返回拓扑序（`raven/agent/subagent/dag_graph.py:409-461`）；校验在 confirm 与 charge 之前，被拒图零派发、零预算（`dag_tool.py:1695-1732`）。它不校验 capability 存在、预算合计、验收存在性、I/O schema 兼容、审批或隔离下限，这些要由 ORSI 补。

**4. Raven 的边满足用 outcome 枚举而不是 completed 布尔，且验收未落定会阻塞下游；这为内核深研的开放边语义提供候选，不是把它补上。** 内核深研已给出 ready 的基础形式，并把边策略、fan-in、optional edge、skipped predecessor 与 ready_seq 是否重置列为待 Plan ADR 的开放项；本条只补一个可借形状：`_satisfied` 要求依赖 completed 且 verdict 已落定，或 `NOT_EXECUTED`（`raven/agent/subagent/dag_runner.py:1412-1414`）；failed/skipped 使 pending 后继 skipped，exception 刻意不级联（`dag_runner.py:1397-1482`）。因此 ORSI 的候选边条件应是 outcome 枚举（completed、verdict_passed、artifact_ready、any_terminal），而不是单一 completed 布尔；fan-in 与 exception 的默认行为仍是开放问题。

**5. Raven 的重规划是新 Run 加新图，不是原地改图；旧图只写入一条 replan 记录，且没有 Plan revision 或 digest。** `prepare_replan` 重新校验替换图、问审批、扣预算并铸造新 run_id，`start_replan` 在旧 `graph.json` 写入一条 replan 记录（同键覆盖，不是追加），含 run_id、from_node、reason、decided_at、started 与 error（`raven/agent/subagent/dag_tool.py:1916-2093`、`dag_store.py:807-821`）；旧 run 的 pending/running/exception 映射为 skipped/cancelled/failed，completed/failed/skipped 保留原终态（`dag_runner.py:973-1021`）。节点 id 是 session 级唯一，未完成节点必须换新 id（`dag_control_tools.py:224-225`）。`graph.json` 本身可被读回后重写，不是严格不可变内容。stint 的 `RoundRecord` 另有 attempt、status、verify、violations、heads 与 finished，resume 会把 finished 节点当作已满足依赖（`raven/stint/record.py:207-246,249-300`）。

**6. Raven 的验收是每节点通用模型 judge，不是 Step 作者声明的验收；普通节点默认 fail-open，但 TypeError 签名错误是 fail-closed 例外。** 节点返回后立即 `status[node.id] = "completed"`，随后才调用 `_apply_verdict`（`dag_runner.py:2278-2298`）；judge 超时、异常或未调用 report_verdict 时返回 `Verdict(accomplished=True)`（`dag_verdict.py:1-20,588-602`），但 `_apply_verdict` 对 judge 调用签名不匹配的 TypeError 会把普通节点置 failed（`dag_runner.py:1213-1236`）；decision 节点因路由不确定而 fail-closed（`dag_verdict.py:500-504`）。stint 的确定性 judge 是另一套：先做 git 边界测量与 verify，再决定 handback，但 handback 用尽后仍返回 accomplished=True 并把 violation 记入 round（`raven/playbook/stint_round.py:172-201`）。completed 不等于验收通过。

**7. Agno 的 Step 是执行器包装器，重试是进程内原地重跑，HITL 是组件级状态机。** Step 字段是 name、agent/team/executor/workflow、step_id、description、max_retries=3、skip_on_failure、strict_input_validation、human_review（`libs/agno/agno/workflow/step.py:239-267`），没有 depends_on、output_schema 或 Step 执行超时字段；`HumanReview.timeout` 存在，但只在 continue 时惰性检查（`libs/agno/agno/workflow/types.py:105-106`、`utils/hitl.py:332`）。重试是 `for attempt in range(max_retries + 1)`（`step.py:1177`），`StepOutput.success` 默认 True，只有 executor status 为 cancelled/error 才置 False（`step.py:2779-2823`、`types.py:573`）。HITL 覆盖 Step、Steps、Loop、Router、Condition，`StepRequirement` 覆盖 confirmation、user input、output review 与 route selection，`continue_run` 要求 run 为 paused 且 active requirement 已解析（`workflow.py:6667-6705`），`HumanReview.on_reject` 默认 skip 与 `StepRequirement.on_reject` 默认 cancel 不一致（`types.py:65-106,824-940`）。

**8. HiRoute 有最强的 Plan 版本化信封，但 Plan 内容是模型路由与发布配置，不是任务分解。** `crates/gateway/src/planner.rs:1-38` 是确定性路由选择器，`crates/application-api/src/work_plans.rs:1-40` 是计划发现视图。authoring 流程是 draft revision → preview 返回 change_digest 与 expected_revisions → apply 必须带 accept_digest、expected_revisions 与 idempotency_key，并重跑 preview 拒绝 stale → 不可变 `PlanVersionV1` 由 content_digest 固定 → `PlanHeadV1` 有 head_revision 与 Enabled/Disabled/Deleted（`crates/application-api/src/plan_authoring.rs:31-159`、`crates/domain/src/agent_plan/version.rs:33-134`、`crates/domain/src/agent_plan/draft.rs:8-81`、`crates/application/src/control_plane/plan_content.rs:60-140`）。delegation 工单只有 goal/context/constraints/acceptance_criteria 四段自由文本，acceptance_criteria 只被格式化进 prompt，没有 steps 或 depends_on（`crates/application-api/src/delegation_tasks.rs:48-94`）。`RunStateV1::Succeeded` 只表示 ACP prompt completed（`crates/domain/src/delegation/progress.rs:98-105`）。worker continuation 检查 prior 为 Succeeded 并创建 ordinal+1 的新 Run，还要求 `expected_latest_run_id`、`resume_until_ms`、native history/session 与 `workspace_releasable`（`crates/daemon/src/control/runtime/delegation_continue.rs:80-100,139-168`）；同快照的 `DelegationContinueRequestV1` 路径返回 CapabilityUnavailable（`delegation_tasks.rs:205-211`），不能与 worker continuation 混称 Continue。

**9. DSH、Codex 与 Claude Code 的 Plan 是文本、清单或文件，不能作为可校验、可恢复的执行契约。** DSH 的 plan mode 是 Markdown 字符串，`plan/mode` 只有 boolean（`packages/plan/plan-mode/src/index.ts:52,280-359`）；`exit_plan_mode` 要求 plan 参数是以 `#` 标题开头的 Markdown，Approve/Keep planning 由 userQuestions 提供，无通道时 fail-closed（`README.md:61-63,184-185`）；DSH workflow 明确没有 journaling/resume 与 token budget（`packages/workflow/workflow/README.md:127-129`）。Codex 的 `<proposed_plan>` 按 turn 完整替换，`update_plan` 只有 step 与 pending/in_progress/completed 三态，且在 Plan mode 被代码拒绝（`codex-rs/core/src/tools/handlers/plan_spec.rs:7-47`、`plan.rs:87-91`）；Codex 另有持久化 thread goal，状态含 active、paused、blocked、usage_limited、budget_limited、complete，并带 token/time 预算（`codex-rs/ext/goal/src/spec.rs:9-93`、`codex-rs/state/goals_migrations/0001_thread_goals.sql:1-18`、`core/src/context/user_goal.rs:13-23`）；Plan mode 还有 `request_user_input` 工具，仅在 Plan 模式可用且阻塞（`core/src/tools/handlers/request_user_input.rs:83`）。Claude Code 的计划是每 session 一个 `{slug}.md`，subagent 另有 `{slug}-agent-{agentId}.md`（`src/utils/plans.ts:119-144,127-128`），ExitPlanMode 的 inputSchema 只有 allowedPrompts，plan 由 normalizeToolInput 从磁盘注入（`src/tools/ExitPlanModeTool/ExitPlanModeV2Tool.ts:77-125`）；resume/fork 会复制计划文件（`plans.ts:164-255`）；VerifyPlanExecution 在本快照只有常量与条件 require，提示指令是 `undefined === 'true'` 的死代码（`ExitPlanModePermissionRequest.tsx:367`）。

**10. 未找到样本把任务计划审批绑定到任务 Plan 的 content_digest 或 version；缺审批通道时行为不一致。** HiRoute 的 `accept_digest` 绑定的是 publication change 与 RevisionSet，`PlanVersionV1.content_digest` 是内容校验，不是 human principal 对任务计划的审批（`plan_authoring.rs:79-95`、`plan_content.rs:79-95`、`version.rs:57-77`）。DSH 在无 userQuestions 通道时 fail-closed 抛错，但批准只写 boolean；Claude 的 ExitPlanMode 走 ask 且用户可编辑回写，但 inputSchema 没有 plan digest/revision（`ExitPlanModeV2Tool.ts:221-261`）；Codex 没有计划审批工具；Raven 的 confirm 是图级 bool，`_ask is None` 时记录 info 并直接返回 True（`raven/agent/subagent/dag_tool.py:2199-2241`）；HiRoute 的 accept_digest 不是任务 Plan 审批。ORSI 的候选是复用并扩展[工具运行时深研](2026-11-02-tool-runtime-security.md)的 ApprovalGrant，在 scope 或独立 plan 子对象中加入 plan_id、revision、content_digest、expected_revision 与 validator_version，principal 放顶层，single_use 与 max_uses 放 limits。

**11. 只有 Agno 提供机械的组件级 HITL；运行中编辑计划或人类接管运行中 Step 在样本中未找到实现证据。** Agno 用 paused run 加 `StepRequirement` 持久化暂停，continue 时校验并执行 on_reject=skip/cancel/else/retry（`libs/agno/agno/workflow/types.py:824-940`、`workflow.py:6667-6705`）；Claude 与 DSH 的审批都在执行前，Codex 只能切模式，HiRoute 用不可变版本加新 Run，Raven 的裁决入口是主 Agent 可调用的 `resolve_dag_node` 工具，没有独立 human principal 或审批对象（`raven/agent/subagent/dag_control_tools.py:173-230`）。Claude 的 teammate 计划由 team-lead inbox 直接写 `approved: true`（`src/hooks/useInboxPoller.ts:600-656`），说明宿主里的 approve 不等于人工。

**12. 没有样本给出任务级 Plan 质量指标，也没有计划质量与任务成功的联合报告。** HiRoute 的 PlanQuality 给 routing plan 的 execution stage 打胜任度分（`crates/domain/src/observation/plan_quality.rs:40-100`）；Claude Code 的 `tengu_plan_exit` 记录 planLengthChars、outcome 与 hasFeedback（`src/components/permissions/ExitPlanModePermissionRequest.tsx:282-287,355-362`），`planModeV2.ts:66-95` 只给 baseline 注释：p50 4,906 字符、p90 11,617，拒绝率随长度上升，<2K 约 20%，20K+ 约 50%；HoH 的 planner 格式门要求标题、1 到 3 个优先级、最少 300 字符与模板相似度不低于 0.90（`hoh-lite/src/gameloop/adapters/gamecraft_bench/planner.py:34-103`），另有确定性 verifier 写 build_check 与 requirement 的 passed/failed（`hoh-lite/src/gameloop/verifier.py:23-40`）。这些都不是任务计划质量，结构校验只能证明 well-formed。

### 计划表示矩阵

下表的「Step 类型」指该实现能否声明每步的执行者与语义类型；「版本」指 Plan 是否有可校验的内容身份；「重规划」指运行中失败后是否支持替换计划。

| 来源 | 表示形态 | Step 类型 | 依赖 | 验收 | 版本 | 重规划 |
|---|---|---|---|---|---|---|
| Raven 0.2.6 | 类型化 Pydantic 数据，由工具参数提交并落 graph.json | 只有 subagent 一种执行者 | depends_on 构成 DAG，派发前静态校验 | 节点通用模型 judge；completed 先于 judge；默认 fail-open，TypeError 例外 | 只有 run_id；无 revision/digest，graph.json 可重写 | 新 run 加新图，旧图写一条 replan 记录（同键覆盖）；节点 id 会话级唯一 |
| HiRoute 0.3.1 | 领域对象加不可变版本，内容寻址 | 无任务 Step；Plan 是模型路由与发布配置 | 无任务依赖图 | acceptance_criteria 只进 prompt；Succeeded 只表示 prompt completed | draft revision → preview digest → apply CAS → PlanVersion content_digest → PlanHead head_revision 与 Enabled/Disabled/Deleted | 无任务重规划；worker continuation 只允许 prior Succeeded，创建 ordinal+1 的新 Run |
| Agno 3.1.12 | Python 对象图，可 to_dict/from_dict 但无身份 | agent、team、executor、嵌套 workflow | 无显式 depends_on；steps 顺序加 previous_step_outputs | StepOutput.success 默认 True；HITL output review 是人工复核 | 无 Plan 身份或版本；save 的 version 是部署配置版本 | 无 replan；Step 原地重试 max_retries=3 |
| HoH 077bf42 | 受限 Markdown development document 加确定性 scaffold | 固定 Planner、Developer、Tester 角色循环 | 无依赖图；角色顺序由 FSM 固定 | 模型 tester checklist 加确定性 build/requirement verifier；runner 解析 pass/partial/fail/blocked | 无 Plan 版本；planner status 只记格式与尝试 | 有界修复循环与 scaffold 回退，不是 Plan 替换 |
| RSIHub d655429 | 冻结 dataclass 加 JSON，临时文件原子替换 | 评测运行清单，无执行 Step | 无 | 读时校验 schema_version 与计数不变量，不验任务 | schema_version 加 fingerprint | 无 replan；每次 EvaluationRunPlan 是一次独立评测调用，attempt 目录在 execution.py |
| DSH 0.2.1-rc.5 | plan mode 是 Markdown 字符串；workflow 是 JavaScript 脚本 | workflow 内 agent/parallel/pipeline/phase/log | 无声明式依赖 | 人工 Approve/Keep planning；无执行后验收 | plan/mode 只有 boolean；无 digest 或 revision | workflow 无 journaling/resume；plan 无重规划 |
| Codex 0.163.0 | `<proposed_plan>` 文本块；update_plan 扁平 checklist；另有持久 thread goal | plan item 只有 step 文本与三态 status | 无 | 无 Plan 验收；checklist 自报；goal 有 active/paused/blocked/budget_limited 等状态 | 无版本或摘要；按 turn 完整替换 | 无 replan；Plan mode 拒绝 update_plan；goal 状态可持久化 |
| Claude Code 999.0.0-restored | 每 session 一个 Markdown 计划文件，subagent 另有文件 | TodoWrite 三态清单；无 Step 类型 | 无 | VerifyPlanExecution 未找到实现证据，提示指令是死代码 | 无 digest/version；resume/fork 复制文件 | 无 replan；重进 plan mode 改文件 |

### 参考实现矩阵

| 系统 | Plan 身份与版本 | Step 与依赖 | 验收与完成 | 重规划与恢复 | 人工介入 |
|---|---|---|---|---|---|
| Raven 0.2.6 | 只有 run_id 与 graph.json；无 Plan 对象 | 类型化节点、depends_on、派发前校验；节点只有 subagent | 通用模型 judge；默认 fail-open；completed 先于 verdict；TypeError 例外 | 新 run 加新图；旧 run 未完成节点映射 skipped/cancelled/failed；RoundRecord 记录 attempt 与 violations | 模型提交图 confirm 默认 false；playbook 默认 true；无 ask 通道时放行；裁决入口是主 Agent 的 resolve_dag_node |
| HiRoute 0.3.1 | PlanVersion content_digest 加 PlanHead head_revision 与 Enabled/Disabled/Deleted | 无任务 Step；delegation 只有四段自由文本 | acceptance_criteria 不进验证器；Succeeded 只表示 prompt completed | worker continuation 只允许 prior Succeeded，新 Run 绑定 exact plan；无任务 replan | preview/apply 绑定 change_digest 与 expected_revisions；无 human approval 对象 |
| Agno 3.1.12 | 无 Plan 对象；workflow 是可执行对象图 | Step 包装 agent/team/executor/workflow；无 depends_on | StepOutput.success 默认 True；HITL output review 可编辑输出 | 进程内原地重试；无 replan；无持久 Attempt | 组件级 HITL；continue_run 要求 paused 且 requirement 已解析；timeout 惰性 |
| HoH 077bf42 | Markdown 文档无版本；planner status 记录尝试 | 固定三角色循环，无 DAG | 模型 tester checklist 加确定性 verifier；runner 解析状态标签 | 最多 2 次 planner 尝试，失败回退 scaffold | 无运行中人工门 |
| DSH 0.2.1-rc.5 | plan/mode boolean；计划文本只在调用日志 | 无结构化 Step；workflow 是脚本 | 人工审阅计划；无执行后验收 | workflow 无 journaling/resume；plan 无 replan | exit_plan_mode 的 Approve/Keep planning；无 userQuestions 时 fail-closed |
| Codex 0.163.0 | 无 Plan 对象与版本；proposed_plan 是文本；thread goal 有持久状态与预算 | update_plan 只有 step 与三态 status | 无验收；checklist 自报；goal 有 complete/blocked 等状态 | 无 replan；无执行清单恢复；goal 可恢复 | 用户或 recovery turn 切换 Plan mode；Plan mode 有 request_user_input；无审批工具 |
| Claude Code 999.0.0-restored | 每 session Markdown 文件；subagent 另有文件；无 digest/version | TodoWrite 三态清单；无 Step 类型或依赖 | VerifyPlanExecution 未找到实现证据；提示指令是死代码 | resume/fork 复制计划文件；无 replan | ExitPlanMode 默认 ask，可编辑回写；teammate 由 team-lead 自动批准 |

### 对 ORSI v1 的候选协议

以下全部是候选，不是决定；字段名可压缩，状态与事件必须由 ADR 定稿。对 v1 §3 的改动是建议，不是研究稿可以替代的架构改版。

**PlanV1 与 PlanHead**：PlanV1 是不可变、内容寻址、schema 版本化的数据工件，字段为 schema_version、plan_id、task_id、revision、content_digest、supersedes、origin{kind, model, prompt_asset_digest, planner_run_id}、defaults{budget, approval_class, isolation_profile, retry, timeout}、plan_acceptance[]、covers[] 与 steps[]。PlanHead 只做投影：plan_id、active_revision、content_digest、status（draft、validated、approved、rejected、active、superseded、withdrawn）、approval_ref 与 updated_at。Plan 本身不含 status，Step 本身也不含 status，二者都由 Kernel 从事件投影；这是对 v1 §3 Plan 行与 Step 行的候选修订，Plan.dependencies 降为派生读模型，`steps[].depends_on` 是唯一边事实源。

**Plan 生命周期事件**：候选事件类型为 plan/drafted、plan/validated、plan/rejected、plan/approval_requested、plan/approved、plan/activated、plan/superseded 与 plan/withdrawn。Kernel 只在 `plan/approved` 之后写 `plan/activated`；`plan/rejected` 投影到 rejected，不是无落点事件。修改权是 Planner 只提交 draft，Kernel 校验，人工批准或拒绝，Executor 与 Adapter 只读。建议 M0 预留 plan/* 类型与 schema_version，以保持前向兼容；这是建议，不是 M0 硬约束。

**StepV1**：字段为 step_id、step_key、kind（model、tool、agent、human、workflow、eval）、capability{name, version_req}、inputs[]、outputs[]、depends_on[]、join（all、any、quorum(k)）、acceptance[]、covers[]、budget、approval_class（A0 到 A3）、isolation_profile、retry{max_attempts, retry_on, backoff, non_retryable}、timeout{attempt_ms, step_ms, idle_ms}、priority_class、optional、fan_out?、human? 与 subplan?。kind 保持六类白名单；Agno 的 Steps、Condition、Parallel、Router、Loop 只能作为 workflow Step 的内部结构或子 Plan，不新增第七类。

**输入输出与边**：输入绑定为 literal、task_input、step_output、artifact、file 或 subplan_output，带 schema_ref、required、default 与 copy（by_ref 或 by_value）；输出端口带 name、schema_ref、media_type、artifact_role（deliverable、intermediate、evidence）与 persist。边字段为 from、on（completed、verdict_passed、artifact_ready、any_terminal）、required 与 on_skipped（cascade、satisfy、block）。`step.depends_on` 是唯一边事实源，Plan 级 dependencies 只作派生读模型，避免双写与边语义漂移。

**ready 与边策略**：在内核深研的 ready 谓词上补三点候选：Run 的 plan_binding 必须有效且 Plan 为 active；入边按类型满足，不只 completed 布尔；验收未落定的 Step 不满足 success 边。required 边遇 failed/skipped/cancelled/interrupted 使下游 skipped，遇 not_executed 使下游 not_executed；optional 边视为满足但要求 default 或 nullable 绑定。ready_seq 在新 revision 或新 Run 重置，同一 run 内单调；fan-in、optional edge、skipped predecessor 与 exception 的默认行为仍是开放问题。

**Kernel 校验**：以 Raven 的 validate_and_order 为骨架，补六类候选校验：capability 存在且版本兼容；预算合计不超 task 与 day 上限；acceptance checker 受支持，且副作用 Step 至少有一个确定性检查；输入输出 schema 兼容、无悬空引用；approval_class 与 isolation_profile 不低于 capability 与策略下限；fan_out 与 subplan 的深度、环与基数在上限内。校验放在审批与预算扣减之前，拒绝写 plan/rejected 事件，零派发、零预算，并记录 validator_version。

**验收**：acceptance 是类型化检查列表，字段为 check_id、kind（command、artifact_schema、artifact_hash、eval_contract、human_verdict）、target、spec、evidence、on_fail、on_unknown 与 timeout。确定性检查优先，模型 verdict 只作辅助且必须 fail-closed，human_verdict 只作例外裁决或显式复核。验收结果与 execution_result 分开记录，Step 的成功判定要求两者都落定；不得沿用 Raven 的 completed 先于 judge 与普通节点 fail-open。

下表是失败原因到终态与边行为的候选映射；词表沿用内核深研的 owner×cause 与四态，并新加「层级」列，避免把 Step 终态与 Attempt 结果混为一谈。v1 §3 的 Step 状态只有 pending、ready、running、succeeded、failed、skipped、cancelled，没有 interrupted 或 unverified；`unverified` 是否新增仍是开放问题，暂映射为 failed(acceptance_unknown)。

| 层级 | 失败原因 | 终态 | 下游默认 | 重试与人工 |
|---|---|---|---|---|
| Step | execution_failed | failed | required 边级联 skipped | 按 retry 策略，耗尽后 failed |
| Step | dependency_failed | skipped | 级联 skipped | 不重试 |
| Step | acceptance_failed | failed | required 边级联 skipped | 可重试但必须新 Attempt，不自动放宽验收 |
| Step | acceptance_unknown | failed(acceptance_unknown)，或待 ADR 新增 unverified | 不满足 success 边，下游保持 pending | 不自动重试，升级人工或补证据 |
| Step | operator_cancelled | cancelled | 按 Task 策略级联 cancelled 或 skipped | 不自动重试 |
| Step | budget_exhausted | failed | 按 Task 策略 | 执行中先 pause_intake 再 drain，写 budget_exhausted，不自动重试 |
| Step | policy_denied | failed | 按 Task 策略 | 立即 deny，不 pause_intake 或 drain；是否取消按 Task 策略 |
| Attempt | interrupted | Attempt interrupted，Step 可重派 | 不满足 success 边 | 新 Attempt 需幂等键与对账；旧 Attempt 只读 |
| Attempt | result_unknown | Attempt result_unknown，Step 可重派 | 不满足 success 边 | 副作用 Step 不自动重试，先查询外部状态 |

**版本与重规划**：结构变化一律产生新 revision 与新 Run；旧 Plan 标 superseded，旧 Run 写 continued_from 或 superseded_by；已完成输出只能经 Artifact sha256 引用为 satisfied 依赖，未完成 step 在新 revision 重新声明或删除。replan 范围候选三类：retry（同 revision 新 Attempt）、repair_subgraph 或 append（新 revision，保留已完成产物）、regenerate（回 Planner）。Executor 只能写 replan_requested，不能改 Plan。Step 身份用 (plan_id, revision, step_id)，避免 Raven 的 session-global id 强制换号。

**人工门**：plan approval 是 Kernel 一等事件，复用[工具运行时深研](2026-11-02-tool-runtime-security.md)的 ApprovalGrant 结构，不重定义 scope 布局：grant_id、decision、principal{kind,id,auth_method}、scope（含 task/run/step/call/action_digest/plan{plan_id,revision,content_digest,expected_revision,validator_version}/policy_version）、limits{single_use,not_before,expires_at,max_uses}、risk_class、issuer 与 signature。无审批通道时保留 draft，不派发。计划批准不自动授予工具权限：A2 只能在 plan version、capability set 与上限内预授权，A3 每次独立 grant，TOOL_CONFIG 与策略变更按 L3。门层候选是 Plan 默认 L2、高风险 L3、无人值守只产 draft，Step 前置门只留 A3 与 human Step。展示包至少含摘要、与上一批准版本的 diff、类型化验收、风险与成本；material change 必须重审。

**运行中介入**：pause 默认 pause intake，不杀 running Step；需要硬停时取消 running Step 并记 result_unknown。pause 持久化；resume 创建新 Attempt 加新 lease 加新 fencing token，旧 Attempt 只读；generation 属于 lease/fencing 字段，不是 Attempt 的替代。cancel 幂等，running 记 result_unknown 或 cancelled，pending 记 skipped。edit plan 只产生新 revision；takeover 先 cancel 或 fence 旧 Attempt，再由 human principal 的新 Attempt 执行并记 takeover 事件。样本没有运行中编辑或人类接管 Step 的实现证据，这些必须自建。pause 是冻结 expires_at 还是释放 lease 仍是开放问题。

**评测**：Plan 质量拆三层：结构有效性由 Kernel 确定性门禁，按错误码计数、不合成单一分数；需求覆盖与可验收性用 step.covers 加 typed acceptance 计算 declared coverage 与 verified coverage；执行经济性从事件日志计算 replan、人工与成本。任务成功仍是主端点，Plan 指标只作次级端点与失败归因。PlanEvaluationContract 绑定 plan hash 与 revision、planner asset hash、acceptance policy hash、executor config hash 与 task card hash；A/B 以 task 为配对单位、预注册并冻结 plan artifact，n=10 只作方向性结论；plan judge 先校准，false accept 目标不高于 5% 且不劣于人工基线。

### 避免

- 不把文本 Plan、扁平 checklist 或 Markdown 文件当执行契约；Codex、DSH 与 Claude Code 只提供审阅面，不提供依赖、验收或版本。
- 不把 Agno Workflow 或 DSH workflow 脚本当 Plan 工件；它们是可执行编排，没有 plan 身份、版本与验收。
- 不把 Step.status 写进 Plan，也不把 Plan 终态与 Run 终态混成一个 enum；两者混用会把「计划被取代」与「执行失败」写成同一事实。
- 不采用 Raven 的 fail-open confirm、completed 先于 judge、节点 id 会话级唯一与可变 graph.json。
- 不把 HiRoute 的 routing plan 当任务 Plan，也不把 accept_digest 当任务 Plan 审批；Succeeded 不是验收通过。
- 不照搬 Agno 的进程内原地重试、惰性 timeout、默认 skip 与 self-reported success。
- 不把 plan/validated 或结构校验通过报告为计划质量结论；不把 plan 长度、step 数或模板相似度当质量目标。
- 不把 UNSCORED 记成 0 或成功，不把 SKIPPED 当成功，不把 missing trial 静默并入均值。
- 不把 plan approval 当 acceptance；批准只授权执行，不证明结果。
- 不把 teammate、team lead 或 hook 的自动批准当人类 principal；审批主体必须显式记录。
- 不把 fan-out、subplan 或 human 门作为新增 Step 类型，也不把动态 fan-out 写成样本已实现能力。
- 不把 Plan 的 canonical 序列化交给 SQLite 重序列化；digest 必须按实际存储字节计算，这是内核深研已给的纪律。

### 开放问题

1. Plan digest 的 canonical 序列化选 RFC 8785 JCS、deterministic CBOR 还是自定义；origin 与 provenance 是否进入 digest，还是另算 semantic_digest。
2. Plan 身份用稳定 plan_id 加单调 revision，还是每个 revision 生成新 plan_id；两种方案对 head 指针、Step 引用与历史隔离的影响不同。
3. Plan 状态放 PlanHead 投影还是 Task 状态机；是否需要单列七态（draft、validated、approved、rejected、active、superseded、withdrawn），还是把 Run 的 completed、failed、cancelled 也作为派生视图单列。
4. 边类型如何枚举与组合，fan-in 是全 AND 还是 any-of；skipped、not_executed 与 exception predecessor 的默认行为表如何定。该项沿用内核深研的开放项，本文只给候选。
5. AcceptanceCheck 的表达力边界：shell 命令、typed predicate 与 eval contract 各允许什么；谁在哪个隔离层执行、证据如何存。
6. 验收无法判定时新增 unverified 或 blocked Step 状态，还是映射为 failed(acceptance_unknown)；这会影响依赖边、重试与 Plan 成功判定。
7. replan 的触发权限：Planner、Executor、Kernel 与人类分别能触发哪种 replan；预算与已完成 Attempt 如何结转，是否允许健康 Run 中主动 replan。
8. plan approval 的 principal 与委托：用户、CI 与无人值守任务如何区分，能否跨 revision 复用，material change 的阈值是什么。
9. pause 语义：冻结还是释放 lease；暂停期间 wall-clock 预算是否继续消耗；谁替暂停的 Run 续租。
10. 运行中 edit 与 takeover：旧 Attempt 如何 fence，step id 如何重映射，已完成产物如何合法复用。
11. 动态 fan-out 的基数上限、实例 id 规则、失败聚合（fail_fast、collect、quorum）与预算划拨。
12. Plan 质量指标如何与 P0 的任务卡、MDE 与 n=10 纪律结合；requirement 列表由谁写，如何避免 gold plan 泄漏与评审者偏差。
13. plan/* 事件与 Plan artifact 写入如何在同一事务内提交；payload_ref 与 content_digest 如何校验。SQLite 重序列化的哈希漂移已由内核深研的「按实际哈希字节存储」处理，不再是本文开放问题。

### 证据缺口

- 静态阅读，未运行任何克隆仓库的代码，未做故障注入；验收失败率、重规划成功率与人工接管成本都没有实测基线。
- 没有任何样本同时具备类型化 Step、声明式验收、Plan 版本与审批绑定；这四件是 ORSI 的自建契约，不是可借能力。
- 没有任务级 Plan 质量指标，也没有计划质量与任务成功关系的报告；plan/validated 不能报告为质量结论。
- Raven 的 `planning.py` 明确说没有全局 Planner；DAG 是模型提交的工具参数，不能当 Planner 存在证据。RoundRecord 的持久化轮次、verify、violations 与 resume 只在本轮部分记录，未做行为矩阵。
- Codex 的 thread goal（active、paused、blocked、usage_limited、budget_limited、complete，含 token/time 预算）只按 spec、migration 与 user_goal 记录；它与 Plan/Task 的状态分层未形成契约。Plan mode 的 `request_user_input` 只按代码入口记录，未与 ExitPlanMode/DSH 审批形状做行为对比。
- HiRoute 的 `planner.rs` 确定性路由与 `work_plans.rs` 计划发现视图只作背景；PlanVersion 是发布配置，不是任务分解。worker continuation 与 DelegationContinueRequestV1 是两条路径，后者在本快照返回 CapabilityUnavailable。
- HoH 的确定性 verifier 只按 verifier.py 与 runner 解析记录，未覆盖全部 requirement 类型；模型 checklist 与 verifier 的优先级未实测。
- Claude Code 是 999.0.0-restored 还原快照；VerifyPlanExecution 只有常量与条件 require，提示指令是死代码，缺失文件不等于发行版没有；计划文件有 per-session 与 per-agent 两种，resume/fork 复制只按 plans.ts 记录。
- Agno 的 approval expired 状态未找到写入点，timeout 只在 continue 时检查；Workflow.steps 未找到运行中增删 API；HITL 覆盖 Step、Steps、Loop、Router、Condition，但未逐组件做行为矩阵。
- Codex 与 DSH 的 Plan mode 只读限制是提示词约定；本轮未找到对写工具的完整 Plan mode 过滤证据。
- Raven 的重规划记录是同键覆盖，不是 append；submission 内部取消窗口可能漏记，replan 计数是下界；stint 的 PASS 可带未修复 violation。
- HiRoute 的 TaskFeedbackOutcome 只有契约、未找到消费者；PlanQuality 是 routing 计划的胜任度，不是任务计划质量。
- plan/*、step/*、attempt/* 事件族仍不完整：只有候选名字，缺 event type、payload schema、aggregate 与重放规则。
- ApprovalGrant 的签名密钥生命周期、Plan approval 的展示完整性与撤销传播，沿用工具运行时深研的未决项，本文没有新增证据。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| Plan 有类型化数据、对象图、可执行编排、受限 Markdown 与纯文本五类表示；只有 Raven 同时有 DAG、边与派发前校验 | Raven `raven/agent/subagent/dag_graph.py:55-197`；HiRoute `crates/domain/src/agent_plan/version.rs:33-134`；Agno `libs/agno/agno/workflow/workflow.py:1228-1330`；DSH `packages/workflow/workflow/README.md:12,36`；Codex `templates/plan.md:96-128`；Claude `src/utils/plans.ts:119-144`；RSIHub `src/evolve/evaluation/run_plan.py:8-36`；HoH `hoh-lite/README.md` | code-confirmed + doc-confirmed |
| Raven 没有全局 Planner，DAG 是模型提交的工具参数 | Raven `raven/agent/harness/planning.py:1-15,30-37`；`raven/agent/subagent/dag_graph.py:55-197` | code-confirmed |
| Raven 节点字段与图级 confirm；无节点级审批 | Raven `raven/agent/subagent/dag_graph.py:55-197`；`dag_tool.py:449-515`；`playbook/types.py:142` | code-confirmed |
| Raven 派发前静态校验，拒绝零派发零预算 | Raven `raven/agent/subagent/dag_graph.py:409-461`；`dag_tool.py:1695-1732` | code-confirmed |
| Raven ready 用 outcome 枚举，验收未落定阻塞下游 | Raven `raven/agent/subagent/dag_runner.py:668-674,1397-1414,1435-1482` | code-confirmed |
| Raven completed 先于 judge，默认 fail-open，TypeError 例外 | Raven `raven/agent/subagent/dag_runner.py:1213-1236,2278-2298`；`dag_verdict.py:1-20,500-504,588-602` | code-confirmed |
| Raven replan 是新 Run 加新图，旧图写一条 replan 记录 | Raven `raven/agent/subagent/dag_tool.py:1916-2093`；`dag_runner.py:973-1021`；`dag_store.py:807-821` | code-confirmed |
| Raven RoundRecord 持久化 attempt、verify、violations 与 finished | Raven `raven/stint/record.py:207-246,249-300`；`raven/playbook/stint_round.py:172-201` | code-confirmed |
| Agno Step 字段、原地重试、success 默认 True；HumanReview.timeout 存在但惰性 | Agno `libs/agno/agno/workflow/step.py:239-267,1177,2779-2823`；`types.py:105-106,573`；`utils/hitl.py:332` | code-confirmed |
| Agno HITL 组件级 StepRequirement、拒绝与超时策略 | Agno `libs/agno/agno/workflow/types.py:65-106,824-940`；`workflow.py:6667-6705` | code-confirmed |
| HiRoute 的 draft、preview、apply、不可变版本与 head 生命周期 | HiRoute `crates/application-api/src/plan_authoring.rs:31-159`；`crates/domain/src/agent_plan/version.rs:33-134`；`draft.rs:8-81`；`crates/application/src/control_plane/plan_content.rs:60-140` | code-confirmed |
| HiRoute 的 planner 是确定性路由，work_plans 是计划发现 | HiRoute `crates/gateway/src/planner.rs:1-38`；`crates/application-api/src/work_plans.rs:1-40` | code-confirmed |
| HiRoute delegation 是自由文本，acceptance_criteria 不进验证器；worker continuation 前置条件 | HiRoute `crates/application-api/src/delegation_tasks.rs:48-94`；`crates/domain/src/delegation/progress.rs:98-105`；`crates/daemon/src/control/runtime/delegation_continue.rs:80-100,139-168` | code-confirmed |
| DSH plan mode 是 Markdown 加 boolean，workflow 无 journaling 与预算 | DSH `packages/plan/plan-mode/src/index.ts:52,280-359`；`README.md:61-63,184-185`；`packages/workflow/workflow/README.md:127-129` | code-confirmed + doc-confirmed |
| Codex 的 proposed_plan 文本、三态 update_plan、Plan mode 拒绝与 request_user_input | Codex `codex-rs/collaboration-mode-templates/templates/plan.md:96-128`；`core/src/tools/handlers/plan_spec.rs:7-47`；`plan.rs:87-91`；`core/src/tools/handlers/request_user_input.rs:83` | code-confirmed + prompt-convention |
| Codex thread goal 的持久状态与预算 | Codex `codex-rs/ext/goal/src/spec.rs:9-93`；`codex-rs/state/goals_migrations/0001_thread_goals.sql:1-18`；`core/src/context/user_goal.rs:13-23` | code-confirmed |
| Claude Code 的计划文件、per-agent 文件、ExitPlanMode ask、resume/fork 复制与死代码 | Claude `src/tools/ExitPlanModeTool/ExitPlanModeV2Tool.ts:77-125,221-313,367`；`src/utils/plans.ts:119-144,127-128,164-255`；`src/utils/planModeV2.ts:66-95` | code-confirmed + 未找到实现证据 |
| Claude Code 的 teammate 计划自动批准 | Claude `src/hooks/useInboxPoller.ts:600-656` | code-confirmed |
| HoH 的 planner 格式门、tester checklist 与确定性 verifier | HoH `hoh-lite/src/gameloop/adapters/gamecraft_bench/planner.py:34-103,255-370`；`prompts.py:61-94`；`hoh-lite/src/gameloop/verifier.py:23-40` | code-confirmed |
| RSIHub 的 schema_version、计数不变量、原子写与 attempt 目录 | RSIHub `src/evolve/evaluation/run_plan.py:8-71`；`src/evolve/evaluation/execution.py:114-151` | code-confirmed |
| ORSI v1 的 Plan/Step 字段与状态机缺口 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):66-83,104-112,250-258；[决策推进计划](../plans/2026-10-31-orsi-open-decisions.md):110-126；[内核深研](2026-11-01-kernel-scheduler-control-plane.md):118 | ORSI 文档 |

## 适用边界

- 本文基于 3 个宿主（DSH、Codex、Claude Code）、5 个参照（Raven、HiRoute、Agno、HoH、RSIHub）与 ORSI 文档的静态阅读；未运行任何克隆仓库的代码，未做故障注入。
- 版本钉在任务所列发行版与 commit；Claude Code 是 999.0.0-restored 还原构建，其路径与行为不等于某个发行版的逐行事实。
- HiRoute 的 Plan 是路由与发布配置，不是任务计划；本文只借它的版本化信封，不外推任务语义。
- 「未找到实现证据」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 结论适用于本地优先、SQLite 单写者加 CAS 的 ORSI v1；多租户、云端同步与多 daemon 并发不在本轮证据范围。
- 文中 PlanV1、StepV1、边类型、审批字段、门层与评测协议均为候选；v1 仍是 draft，Plan 生命周期、边语义、验收契约与审批绑定仍待 ADR 与决策计划定稿。