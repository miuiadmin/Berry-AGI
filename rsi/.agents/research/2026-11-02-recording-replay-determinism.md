# 记录与重放：ReplayBundle、重放模式、副作用安全与差异归因

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对五个钉版参考实现如何记录模型流、工具结果、环境、时间、随机性与外部副作用，回答 RSI v1 的 ReplayBundle 应自建什么、可借什么、哪些只是日志回放而不能证明确定性；本文是候选协议，不是已定决策。

## 问题

RSI 在 2026-11-01 已扩展为「完整 Agent runtime + RSI 改进层」，[架构 v1](../plans/2026-11-01-rsi-architecture-v1.md) §3 定义 Event、Artifact、Run 与 Attempt，§6.2 固定 EvalContract 与四态，§12 写「定期快照；重放从快照 + 事件恢复」，§14 把「一个真实任务从 task 到 artifact 全事件可重放」列为 M1 退出标准。这些句子没有回答四个工程问题：记录到什么粒度才算够；Run 如何在不重新调用模型的情况下重放；重放时如何避免真实副作用；差异如何分类与归因。

- 子问题一：记录范围如何分层，哪些事实必须冻结、哪些可以按需部分记录、哪些只是日志副本。
- 子问题二：重放模式如何分档，每档能声称什么等价、不能声称什么。
- 子问题三：重放时如何隔离模型、工具、网络、文件与审批，避免把旧副作用再执行一次。
- 子问题四：差异如何按阶段定位与归因，replay 结果如何与四态和 trial outcome 映射。

本轮只补记录范围、重放模式、副作用安全、确定性边界与差异分类。事件日志、快照、租约与恢复沿用[内核与调度控制面](2026-11-01-kernel-scheduler-control-plane.md)；模型响应 Artifact、Usage 与 Cost 沿用[模型网关与模型策略](2026-11-02-model-gateway-routing-cost.md)；Run/Attempt/Step 与验收沿用[Plan 执行语义](2026-11-02-plan-execution-semantics.md)；EvalContract 与四态沿用[RSI 深度研究](2026-11-01-rsi-deep-dive.md)；统计纪律沿用[P0 协议](2026-11-01-p0-protocols.md)。本文不重复这些结论。

## 方法与来源

- 材料：`references/` 中钉版的 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、RSIHub d655429、Harbor 0.25.0；版本与许可证见 [SOURCES.md](../../references/SOURCES.md)。
- DSH：读 session types、session-persistence、session-projection、session-projection-cache、session-query、session-format、llm assistant-stream、llm-replay、session-snapshot、workspace-changes、user-approval、session-log-deepseek。
- Codex：读 rollout recorder 与 policy、history、thread-store、rollout-trace、session rollout_reconstruction、protocol 的 SessionMeta/TurnContext/WorldState、exec resume 测试与 app-server thread resume。
- Claude Code：读 sessionStorage、sessionStoragePortable、conversationRecovery、fileHistory、toolResultStorage、VCR、resume 与 crossProjectResume 路径。
- RSIHub：读 evaluation 的 contract、run_plan、results、execution、evidence、diagnostics、parent_evaluation、model_broker、archive 与 harbor_artifacts。
- Harbor：读 trial 的 regrade、artifact_manifest、TrialLock/JobLock、TrialResult、ATIF step、retry/resume 与 artifact sync。
- 编排：四个并行分析视角（记录范围、重放模式与副作用安全、确定性与差异分类、RSI 评测与归因），再由一个综合作者合并，最后红队逐条回读核对 locator。
- 纪律：只读；未运行任何克隆仓库的代码、未安装依赖、未执行脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed（file:line）、doc-confirmed（README 或 docs 章节）、paper 或 benchmark、article-only、practitioner、inference；未找到实现证据时写「未找到实现证据」，不写「没有实现」。
- 区分：正文逐条标注「代码强制」「配置默认」「提示词约定」「文档声明」或「推断」；未标注的候选协议一律是推断。
- 基线：[术语表](../GLOSSARY.md)、[范围决策笔记](../notes/implemented/architecture/2026-11-01-rsi-scope-decisions.md)、架构 v1 的 §3、§6.2、§12、§14 与[决策计划](../plans/2026-10-31-rsi-open-decisions.md)。
- 边界：静态阅读，不做故障注入、不测并发、不做跨宿主重放；所有阈值都是各实现默认值或配置起点，不是 RSI 不变量。

## 结论

### 论点

五个钉版参考记录的不是「完整 Run」，而是各自可见面的事实：DSH 最接近可运行的模型 cassette，Codex 最接近可校验的 canonical history，Claude Code 最接近对话树与文件 rewind，RSIHub 与 Harbor 记录到评测身份、ATIF 轨迹或用例结果与 artifact 覆盖，但没有模型请求与响应的内部证据和工具账本。没有一家同时冻结模型、工具、环境、时间、随机性、调度与外部副作用，因此在这五个钉版中未找到完整 Run 确定性的证明；这是 absence of evidence，不是对所有实现或上游分支的普遍否定。

候选的 RSI v1 记录与重放协议是：Event log 仍是排序、元数据与完整性的唯一权威；ReplayBundle 是 manifest 加冻结层引用加完整性索引，只引用事件区间与 payload ref，不复制日志；Event payload 的字节存 CAS，提交协议必须单写；capture_completeness、integrity、access_class 与 replay_outcome 四个字段正交；重放拆成投影、取证、模型 cassette、全确定与反事实五档；M1 只建议承诺投影重建与模型 cassette，不承诺全 Run 确定性。

### 关键发现

1. **五个钉版没有记录完整 Run，记录范围由各自「谁需要看见」决定，而不是由重放需要决定。**（代码强制 + 推断）DSH 记录模型可见的 surface 事件、每次模型尝试的 compact stream 与 usage，但不记录 workspace 前后内容；Codex 记录 canonical model-visible history，但把 Error、审批请求、命令输出 delta 等标为 transient；Claude 记录对话树与 provider response，但不记录 system prompt、tool schema 或请求字节；RSIHub 记录评测契约、run-plan、task vector、case 结果与 artifact 索引；Harbor 记录 trial 编排、ATIF step、artifact manifest 与 result。每套都足以服务自己的主用途（快照测试、恢复、浏览、重评），不足以单独支撑 Run 级重放（DSH `packages/core/session/src/types.ts:342-386`；Codex `codex-rs/rollout/src/policy.rs:127-226`；Claude `src/utils/sessionStorage.ts:128-156`；RSIHub `src/evolve/evaluation/contract.py:71-132`、`src/evolve/evaluation/evidence.py:19-89`；Harbor `src/harbor/models/job/lock.py:175-244`、`src/harbor/models/trajectories/step.py:14-63`）。

2. **全序性不同：只有 DSH 与 Codex 的记录面可直接按序折叠，Claude 是树，RSIHub 与 Harbor 是目录与集合。**（代码强制 + 推断）DSH 的 `SessionEvent` 有连续 `seq`，缺口拒读；Codex 的 rollout 以物理行顺序追加，另有可选 `ordinal`；Claude 用 `uuid` 与 `parentUuid` 成树，需从最新非 sidechain leaf 回溯并补偿并行 tool_result；RSIHub 用 `attempt-N` 目录与 task vector 序号；Harbor 用随机 ShortUUID 的 trial 目录（`config.py:580-588`）。重放前必须显式定义排序、去重与分支选择规则，不能假定目录或树天然等价于事件序列（DSH `types.ts:494-517`；Codex `codex-rs/history/src/lib.rs:369-376`；Claude `src/types/logs.ts:221-231`；RSIHub `src/evolve/runtime/process.py:201-205`；Harbor `src/harbor/models/trial/config.py:580-588`）。

3. **DSH 的 assistant settlement 是五者中最完整的模型流记录；请求侧有 header 与 context，但仍无 wire bytes。**（代码强制）`assistant/message` 在同一条事件中写入 assembled message、compact timed stream、可选 `TokenUsage` 与 `interrupted`；`assistant/attempt` 保留失败、重试、取消或流错误的尝试，且不进入模型历史；`request/header` 有 config、adapterDefaults、tools 与 reason，`request/context` 另有 provider、model、contextWindow 与 systemPromptUpdate，`system?: never`；仍未找到 adapter digest、endpoint、序列化版本或 provider request body（`types.ts:235-264,342-356`；`packages/llm/llm/src/assistant-stream.ts:13-44`）。因此 R2 可以按逻辑输入替换模型流，不能声称 wire-level 字节等价。

4. **Codex 的 rollout 是 canonical model-visible history，rollout-trace 是离线 reducer；两者都不是 player。**（代码强制 + 文档声明）`persisted_event_msg` 明确把 Error、ExecApprovalRequest、ApplyPatchApprovalRequest、ExecCommandBegin/OutputDelta/End、StreamError、HookStarted/Completed 与各类 delta 标为 transient；command 聚合输出与 MCP 结果超过 64 KiB 被截断。rollout-trace 先写 payload 再写引用事件，按 `seq` 离线归约成语义图，response payload 只存 completed output items 与 usage，不存 stream delta；本轮未找到把 payload 再发给 provider 或重跑工具的路径，这是 absence + inference。websocket reuse 时 request 可能只是 logical request，文档明确 runtime payload 不能证明模型看到同样字节（`codex-rs/rollout/src/policy.rs:16-17,127-226,254-271`；`codex-rs/rollout-trace/README.md:3-14,61-69,199-214`；`src/inference.rs:80-92,169-175`）。

5. **Claude 的 transcript 是对话树，resume 是「过滤 + 注入 + 重跑 hooks」，不是重放。**（代码强制）只有 user、assistant、attachment、system 参与 `parentUuid` 链，progress 明确不入链；assistant 消息保存 provider response、requestId、uuid 与 timestamp。resume 过滤 unresolved tool_use、orphan thinking 与 whitespace-only assistant，注入 synthetic assistant sentinel 或「Continue from where you left off.」，再执行 SessionStart hooks、复制 plan 与 file history。`checkResumeConsistency` 只上报 expected/actual/delta；单条消息可 tombstone（`sessionStorage.ts:871-914`）、文件可截断、可被远端日志覆盖（`1596-1611`）（`src/utils/sessionStorage.ts:128-156,871-914,1596-1611`；`src/utils/conversationRecovery.ts:186-247,546-568`）。

6. **环境与 workspace 只有部分上下文，没有可重建的执行世界。**（代码强制）DSH 的 header 只有 cwd、createdAt、parentSession、agentPreset 等字段；`workspace/changes` 事件只带 turn，summary 与 diff 写在 Host 本地临时对象目录，Session dispose 即删，Host 重启后不可用；tool/result 的 meta 可携带单文件 contextual diff，但没有完整 before/after（`packages/deliverables/workspace-changes/README.md:12,44,48`、`types.ts:372-374`）。Codex 的 SessionMeta 与 TurnContext 记录 cwd、git、cli_version、model_provider、base_instructions、dynamic_tools、approval/sandbox/permission、model 与 effort；持久化 TurnContextItem 没有 timezone，运行时 TurnContext 每 turn 计算并注入，未作为稳定环境身份冻结；未找到 OS/arch、依赖版本、env allowlist、locale 或 seed。Claude 每条消息 stamp cwd/version/gitBranch，file history 最多 100 个快照，只覆盖 file-history 跟踪的已编辑文件，不是 git tracked files。RSIHub 与 Harbor 的 lock 记录配置，未找到 image digest 或 container ID。EnvironmentManifest 必须自建（DSH `types.ts:95-132`；Codex `codex-rs/protocol/src/protocol.rs:3245-3320,3417-3457`、`codex-rs/core/src/session/turn_context.rs:360-361,1088,1116-1117`；Claude `src/utils/fileHistory.ts:31-54`；Harbor `src/harbor/models/job/lock.py:175-244`）。

7. **时间与随机性没有被冻结，快照比较还主动把时间归零。**（代码强制）DSH 的事件 `time` 取 `Date.now()`，消息 id 用 `randomUUID()`，采样字段只有 reasoningEffort、temperature、maxTokens、stop，`LlmCallConfig` 另有 provider/model，均无 seed；snapshot normalize 删除 `seq`/`time`/`seq0`/`time0`，把 createdAt、stream time/dt 与 hook durationMs 置 0（`README.md:73`、`normalize.ts:31-36,385-410`）。Codex 有 TimeProvider seam，但默认取 `Utc::now()`，current_date/timezone 每 turn 重算。Claude 用 `randomUUID()` 与 `new Date().toISOString()`。RSIHub 的 TrialIdentity 固定 `seed_supported=False, seed=None`；Harbor 的 TrialLock/TrialConfig 没有 per-trial seed，Tinker LLM backend 有 seed 参数，但未进入 trial lock 或 replay binding。因此「exact timed model stream」不进入回归等价类，时间一致性不能被快照相等证明（DSH `packages/core/session/src/index.ts:819-820`、`packages/llm/llm/src/message.ts:226`、`packages/llm/llm/src/call-config.ts:16-34`、`packages/test-support/session-snapshot/src/normalize.ts:31-36,385-410`；Codex `codex-rs/core/src/session/turn_context.rs:927-932`；Claude `src/services/api/claude.ts:2203-2204`；RSIHub `src/evolve/evaluation/contract.py:222-226`；Harbor `src/harbor/models/trial/config.py` 与 `src/harbor/llms/tinker.py:66`）。

8. **审批记录只有 outcome，没有 principal；参考实现都无法支撑 R3/R4 的审批重放与审计。**（代码强制）DSH 的 `approval/asked` 记录 id、toolName、callId、reason，`approval/decided` 只记录 allowed-once、rejected、cancelled、unavailable，不记录 answerer 身份、认证方式或 action digest；displayReason 明确不持久化。Codex 把 ExecApprovalRequest 与 ApplyPatchApprovalRequest 标为 transient。Claude 的 teammate 计划由 team-lead inbox 直接写 `approved: true`，说明宿主里的 approve 不等于人工。ApprovalGrant 的 principal、scope、action_digest 与 policy_version 必须自建（DSH `packages/interaction/user-approval/src/types.ts:32-58,73`；Codex `codex-rs/rollout/src/policy.rs:160-226`；Claude `src/hooks/useInboxPoller.ts:600-656`）。

9. **副作用安全最接近的机制是 DSH 的 checkpoint policy，但它记录 intent 而不是 effect。**（代码强制 + 文档声明）三个 barrier 分别是模型请求前 flush、顶层工具 body 前 flush、每个 `agent/pre-step` 前 flush；checkpoint 失败 fail-closed，adapter 或工具 body 不运行。崩溃后持久化的未答调用恢复为 `TOOL_OUTCOME_UNKNOWN`，不自动重试；只读或幂等操作才允许模型自行重试。文档明确「durable execution intent, not exactly-once effects」，idempotency key 只是建议。session-log 上传在 HTTP 2xx 后写 delivery-accepted，崩溃窗口选择 at-least-once。这是 RSI 副作用账本的形状来源，不是 exactly-once 证据（DSH `packages/session/session-checkpoint-policy/README.md:48,114-116`；`packages/session/session-log-deepseek/README.md:44-49`）。

10. **参考实现的「replay」至少是六种不同操作；模型 cassette 只有 DSH llm-replay 与 Claude VCR，后者只在测试或内部路径。**（代码强制 + 文档声明）DSH `readSession` 只是用 `Session.create` 校验整份日志；Codex `rollout_reconstruction` 注释明确「Replays stored history without starting a session」；rollout-trace 是离线 reducer；Harbor regrade 用 NopAgent 只重跑 verifier；RSIHub certified replay 只校验 artifact 索引并重算 cases；RSIHub evaluation attempt 是 eval.sh 全量重跑。DSH llm-replay 安装 replay-only LLM adapter 或 `llm/stream` waterfall，固定模型流但真实执行 agent loop 与工具，因此是 R2 而不是全 Run 重放；Claude VCR 也固定模型响应，但只在测试或内部 `FORCE_VCR` 路径，不能作为产品重放机制（DSH `packages/session-query/session-query/README.md:35,106,114`、`packages/test-support/llm-replay/README.md:12,70`；Claude `src/services/vcr.ts:23-34`；Codex `codex-rs/core/src/session/rollout_reconstruction.rs:207`、`codex-rs/rollout-trace/src/reducer/mod.rs:44-85`；Harbor `src/harbor/trial/regrade.py:1-14`；RSIHub `library/rollout/parent_evaluation.py:174-235`、`src/evolve/evaluation/execution.py:424-476`）。

11. **重放差异没有现成的 first-divergence 分类器；参考实现只有相等或覆盖检查。**（未找到实现证据 + 推断）DSH 只做 normalize 后的结构相等；Codex reducer 只保证内部不变量；RSIHub 只校验 task vector 类型、reward 与 artifact 索引；Harbor regrade 只报 artifact coverage 问题；Claude 只上报 resume delta。没有一个实现回答「第一个不同的阶段在哪、为什么、是否可归因」。RSI 必须按 stage digest 的首个不等点定位，并区分 record gap、version drift、model/tool/environment nondeterminism、scheduling difference、normalization 与 real defect（DSH `packages/test-support/session-snapshot/src/normalize.ts:31-36`；Codex `codex-rs/rollout-trace/README.md:199-214`；RSIHub `src/evolve/evaluation/evidence.py:19-89`；Harbor `src/harbor/trial/regrade.py:435-563`；Claude `src/utils/sessionStorage.ts:2224-2243`）。

12. **重放不是独立样本，不能用于估计模型方差或提高统计功效。**（推断，方法论）DSH llm-replay 与 Claude VCR 固定模型输出；RSIHub certified replay 固定 artifact 字节并重算 cases；Harbor regrade 只重跑 verifier。它们证明「固定输入下其余管线不引入新差异」，不证明模型或工具本身会重复。把同一 bundle 的多次重放当作重复实验，会系统性低估方差、虚增功效，直接违反 P0 的 n=10 与 MDE 纪律；模型方差必须来自重复 live 执行，重放只作仪器负控与回归（DSH `packages/test-support/llm-replay/README.md:12`；Claude `src/services/vcr.ts:23-34`；RSIHub `library/rollout/parent_evaluation.py:1-30`；Harbor `src/harbor/trial/regrade.py:1-14`；[P0 协议](2026-11-01-p0-protocols.md):51-56）。

### 记录范围矩阵

下表按记录层对照五个钉版参考实现；「未找到」表示本轮未找到实现证据，不表示上游没有。

| 记录层 | DSH 0.2.1-rc.5 | Codex 0.163.0 | Claude Code 999.0.0-restored | RSIHub d655429 | Harbor 0.25.0 |
|---|---|---|---|---|---|
| 模型请求 | `request/header` 加 `request/context`；无 wire bytes、adapter digest、endpoint | ResponseItem 与 turn context；rollout-trace 存 logical request | 无 system prompt、tool schema 或原始请求字节 | model broker 存 request.body（仅隔离 controller） | 未找到 raw request |
| 模型响应流 | assembled message + compact timed stream + usage + interrupted 同事件 | ResponseItem 与 completed output items；trace 不存 delta | provider response 对象、requestId、usage；VCR 固定响应（测试或内部） | broker response.json | ATIF step 的 message、reasoning、observation |
| 工具调用与结果 | raw arguments、model-facing result、error、meta；无完整 before/after 世界状态 | function call/output；command 与 MCP 结果超 64 KiB 截断 | tool_use/tool_result；大结果存 sidecar，模型见 2 KB 预览 | 无通用工具账本 | ATIF tool_calls 与 observation；artifact manifest 无内容哈希 |
| Workspace 前后 | 事件只带 turn；summary/diff 在 Host 临时对象目录，dispose 即删 | TurnDiff 为 transient；PatchApplyEnd 仅 Legacy 持久化 | file-history 最多 100 个快照，只覆盖 file-history 跟踪的已编辑文件 | 只认证声明的 artifact 文件 | artifact manifest 只记路径/类型/状态 |
| 环境身份 | cwd、createdAt、agentPreset | cwd、git、cli_version、model_provider、base_instructions、dynamic_tools；持久化 TurnContextItem 无 timezone | 每条消息 cwd/version/gitBranch | contract 有 runtime/dataset/candidate digest，无 image | TrialLock 有 task/agent/environment/verifier 配置，无 image digest |
| 时间与时钟 | `Date.now()`；比较层归零 | timestamp + TimeProvider；current_date/timezone 每 turn 重算 | timestamp；resume 不还原 | `time.monotonic()` 的 wall_s | started_at/finished_at 与阶段 TimingInfo |
| 随机性与 seed | `randomUUID()`；无 seed | 无 seed 字段 | `randomUUID()`；无 seed | `seed_supported=False, seed=None` | TrialLock/TrialConfig 无 per-trial seed；Tinker backend 有 seed 参数 |
| 审批主体 | 只有 outcome；无 principal | 审批请求 transient | teammate 自动批准；无 plan digest | 未找到通用审批记录 | 未找到通用审批记录 |
| 全序与不可变性 | 连续 seq；历史世代不可变；无删除 API | 追加顺序 + 可选 ordinal；`delete_thread` 可删 | parentUuid 树；单条可 tombstone、文件可截断、可被远端覆盖 | attempt 目录 + 逐文件 sha256 索引；archive 会合并重写 | trial 目录；retry 会 rmtree trial 目录，resume 删除行为未找到实现证据 |

记录范围的候选判定规则：任何进入模型上下文或调度决策的事实不得丢弃，包括 synthetic sentinel、closers 与 continuation 消息，必须记录并标 synthetic/source；任何能改变外部世界的事实必须记录 intent 与 receipt；派生投影、UI progress、重复 artifact 以及不属于该 Run 的 synthetic benchmark/corpus 可以丢弃，但必须由 RecordingPolicy 声明并进入等价类，不能默认丢弃。

### 参考实现矩阵

| 系统 | 记录面与全序 | 重放或恢复能力 | 不能证明什么 | 可借与不可借 |
|---|---|---|---|---|
| DSH 0.2.1-rc.5 | 每 Session append-only 事件日志，连续 seq；surface 事件派生模型历史 | llm-replay 固定模型流，真实运行 loop 与工具；readSession 只重折校验 | 工具、环境、时钟、随机性未冻结；无 wire bytes；并发 sibling 绑定不确定 | 借事件信封、compact stream、attempt/message 分离、synthetic closers、asOfSeq 与 model cassette 纪律；不借「日志完整即可重放」 |
| Codex 0.163.0 | rollout JSONL canonical history；SQLite 可重建投影；trace 是 opt-in bundle | rollout_reconstruction 反向查找最新可用 compaction，截取 suffix 后向前重放，不启动 session；trace 离线 reduce | 无 player；transient 与 64 KiB 截断丢证据；无完整工具输出与环境快照 | 借 SessionMeta/TurnContext/WorldState、offset/ordinal 水位、payload-before-event 与 model-visible 测试；不借 transient 丢弃与截断 |
| Claude Code 999.0.0-restored | parentUuid 消息树；provider response；file-history 快照 | resume 过滤、注入、重跑 hooks；VCR 是测试/内部模型 cassette | 无请求字节；树可分支；transcript 可 tombstone/截断/远端覆盖；file history 上限 100 | 借 exact content replacement、compact boundary、drift telemetry 与 leaf 回溯；不借 resume 当重放 |
| RSIHub d655429 | EvaluationContractV1 + run-plan + task vector + attempt 目录 + 逐文件 sha256 索引 | certified replay 校验 artifact 并重算 cases；evaluation attempt 全量重跑 | 不调用模型、不重跑 verifier；无 seed、judge 版本、image digest、事件全序 | 借 contract_id、run-plan、artifact index、coverage 账本与 unaccounted 阻断；不借「认证证据即重放」 |
| Harbor 0.25.0 | TrialLock/JobLock + result.json + ATIF step + artifact manifest | regrade 用 NopAgent 只重跑 separate verifier | manifest 无 bytes/sha256；不比较新旧结果；retry 删除 trial 目录 | 借 resolved-input lock、declared-input coverage、symlink-safe copy 与 error policy；不借 artifact manifest 当字节证明 |

### 对 RSI v1 的候选协议（ReplayBundle、重放模式、副作用安全、差异分类、ReplayContract）

以下全部是候选，不是决定；字段名、分层与状态词表需 ADR 与决策计划定稿，不能由研究稿直接替代架构文档。

**ReplayBundleV0。** Bundle 是 manifest 加冻结层引用加完整性索引，不是日志副本；Event log 仍是排序、元数据与完整性的唯一权威，bundle 只引用 `{run_id, attempt_id, step_id, from_seq, to_seq, head_hash}` 与内容寻址 payload ref，不另存一份日志。候选分层：L0 身份与覆盖（bundle_id、schema_version、replay_mode、capture_completeness、event range/head_hash、event_count、harness_composition_digest、eval_contract_id）；L1 模型（descriptor/route digest、canonical request 或 request_digest + ref、response stream/settlement ref、usage receipt、price version、ttft/duration、status）；L2 工具（call/name/version/schema digest、raw arguments、result ref、exit/status、effect intent、idempotency key、external receipt、result_unknown、workspace before/after ref、approval ref）；L3 环境（os/arch、runtime/deps、env allowlist hash、locale/timezone、cwd/workspace root、sandbox/network policy、tool registry、asset versions、model endpoint、image digest）；L4 非确定性（clock policy、wall/monotonic readings、RNG seed/seed_supported、UUID map、dispatch/lease/fencing decisions、concurrency config）；L5 审批与策略（asked/decided、principal/auth_method、scope/action_digest、policy version、expiry）；L6 完整性与隐私（artifact index 的 path/bytes/sha256/media_type/role、redaction_manifest、access_class、retention/signature）；L7 replay receipt 与 diff report。bundle 内的记录不沿用 GLOSSARY 的 Artifact（资产），用「内容寻址产物」。

**Event 与 CAS 的单一提交协议。** 如果 Event payload 需要内容寻址，候选协议是：payload 先写 CAS 并 fsync，再在 SQLite 事务中提交带 `payload_ref` 与 `payload_sha256` 的 Event，事件 hash 覆盖 payload hash；ReplayBundle 只引用事件区间与该区间内的 payload ref，不再另存摘要副本。CAS 是事件 payload 与 artifact 的字节存储，Event log 是排序、元数据与完整性的权威；崩溃窗口是 CAS 写成功但 SQLite 未提交时留下孤儿对象，由启动扫描或定期 GC 清理，Event 先提交而 payload 缺失则必须 fail-closed。该协议需与内核轮的 EventEnvelope 合并，不能同时保留内联 payload 与独立 CAS 双写。

**Capture、integrity、access 与 replay outcome。** 四个字段正交：capture_completeness（complete、partial、unavailable）、integrity（valid、corrupt）、access_class（open、sealed、redacted）、replay_outcome（EXACT、EXPLAINED_DIVERGENCE、UNEXPLAINED_DIVERGENCE、FAILED）。mandatory 字段缺失使 bundle 对该 mode 无效；unknown 不得写成 0 或空；corrupt 必须拒绝而非静默修补；sealed 是访问控制属性，不是完整度，不得进入 proposer、judge、memory 或 candidate 可见反馈。记录失败本身写 capture_degraded、capture_failed、capture_redacted 事件，使「缺失」也可审计。

**重放模式。** 候选五档：R0 投影重放，输入 EventLogSnapshot 加尾部事件加投影 schema，只做纯 fold，不调用模型或工具，seq/prev_hash/schema/state_sha256 任一不匹配即 fail-closed；R1 取证重放，输入认证 artifact 与索引，只校验字节并重收集或重评，不执行 agent，若重评调用 LLM judge，judge 必须走独立 binding 并披露；R2 模型 cassette，输入模型 response ref、录制的工具结果账本与环境 manifest，模型只读 cassette，工具默认 stub 到 recorded result，只有声明为 pure/read-only 且输入已 pin 的工具才允许在 sandbox 中重执行；工具结果与录制不同时，下一次请求不再匹配 cassette，必须以 canonical request digest 为键 fail-closed 并记 divergence，不得静默继续播放；R3 全确定重放，模型、工具结果、环境、时钟、RNG 与调度决策全部冻结，参考实现未找到；R4 反事实重放，base bundle 加单变量 mutation，默认 sandbox 内执行且工具与外部发送 stub，单变量才允许归因，多 stage 差异判 confounded。resume 与 live continuation 不是重放：它重建历史后继续实时执行，产生新 Attempt、新 lease 与新副作用，不写 replay receipt。

**等价层级。** R2 的「语义等价」必须落到一个可判定层级，候选是：流字节（byte-exact stream）、canonical message（消息与内容块规范化后相等）、tool-call 序列（call 名称、顺序与参数 digest）、effect/receipt（副作用 intent、receipt 与外部 ID）、verdict（验收与最终判定）。R2 默认只声称 canonical message 加 tool-call 序列；只有全冻结的 R3 才可声称 effect/receipt 与 verdict。判定由确定性比较器执行；需要模型判定的层级必须写 judge_binding 与 false accept 预算，不得把模型判定藏在「语义等价」里。

**副作用安全。** Kernel 在 dispatch 前按 replay_mode 与 effect_class 拒绝；Replay executor 未命中 recorded result 时不回退真实工具。Replay sandbox 默认 network=none、无 secret、read-only rootfs、workspace overlay；external_send 与 credential.use 直接 deny；模型 cassette 路径不产生 provider egress。bundle 内的 approval 只作证据，不消费真实 grant，也不把旧批准映射为新权限。副作用工具在 dispatch 前写 tool/intent 与 idempotency key，完成后写 receipt；缺失 receipt 记 result_unknown，post_commit 不自动重试，只允许显式只读 reconcile 或补偿事件。ToolDescriptor 增加 replay_policy（replayable_pure、replayable_readonly_pinned、stub_only、never_replay）与 dry_run_supported；Conformance 至少断言 external_side_effect_count=0、network listener 与 provider egress 计数为零、sandbox 内写只落在 workspace overlay 且 overlay 外写被拒、cassette 缺失 fail-closed。

**差异分类。** 按固定 stage 顺序比较 canonical digest：bundle 完整性 → 事件区间与 head hash → context → request → response → tool invocation → tool result → workspace before/after → environment → policy/approval → scheduling → projection → artifact → verdict/judge。每条 digest 带 canonicalizer_version；首个不等点定位 stage，后续差异不重复归因；并行分支与嵌套 Step 必须按 branch 分别报首个不等点，不能用一个全局 stage 顺序掩盖早期分支差异。cause 候选为 recording_gap、version_drift、model_nondeterminism、tool_nondeterminism、environment_drift、scheduling_difference、normalization、real_defect、confounded、unknown；attribution 取 identified、confounded、insufficient_evidence。single stage 且与候选声明的 treatment 对应才标 identified；两个以上 stage 判 confounded；只涉及 seq、time、createdAt、stream clock 或随机 id 的差异标 normalization/explained；缺字段记 CAPTURE_GAP；real_defect 要求所有声明冻结层相等、无 capture gap，且同一 bundle 可复现。

**ReplayReceipt。** 每次重放写 receipt：replay_id、bundle_digest、mode、scope、frozen_layers、equivalence_class、replay_outcome、capture_completeness、integrity、access_class、first_divergence{stage, branch, seq/step/call_ordinal, field, expected_digest, actual_digest}、cause_class、attribution、confidence、missing_fields、external_side_effect_count、executor/version、report_ref。confidence 取证据等级与校准说明，不写成概率；replay 成本记 replay_overhead，并区分 recorded_cost 与 replay_cost。receipt 是证据，不改写源事件；同一 bundle 的两跑 receipt 不一致时，优先怀疑记录面或执行器版本，而不是任务结果。

**ReplayContract。** 把 binding 拆成两组：invariant_binding（task_set_digest、model_binding、judge_binding、environment_digest、time_rng_policy、normalization_policy、sealed_access）与 treatment_digest（harness_composition_digest、tool_digest、prompt_asset_digest）。baseline 与 candidate 只需共享 invariant_binding；treatment 必须恰好一个变量不同，且该变量就是候选声明的 mutation；只有 invariant 变化才置 eval_validity=STALE 并要求重新 baseline，treatment 多变量判 confounded，不做单变量归因。每次 baseline 录制后跑负控重放：未改动 harness 重放同一 bundle，内容 stage 零 unexplained divergence 才允许进入 candidate 比较；失败按 record/instrument 归类并整次 UNSCORED。replay_outcome 与四态是独立轴加显式映射：FAIL 只由 candidate-owned 且 gradeable 的确定性检查触发；UNSCORED 用于 UNREPLAYABLE、coverage 不足与仪器问题，并配 trial outcome CANDIDATE_INVALID 或 INFRASTRUCTURE_FAILED；UNVERIFIED 用于模型或环境的随机差异；sealed 泄漏走 access-control incident 加 UNSCORED，不写成 FAIL。成本分账：cost_by_stage 覆盖 model、tool、env、judge、human 与 replay_overhead，同时记录 recorded_cost 与 replay_cost；δ 与 MDE 只用 live 重复，replay 不进入方差估计。

**RecordingPolicy 与 synthetic 区分。** RecordingPolicy 是版本化策略，声明哪些层 mandatory、哪些可 partial、哪些可 redact、哪些 synthetic 可丢弃；owner 是 Kernel，执行点在事件 append 与 CAS put，Adapter 只能申报 capture 能力，不能私自截断。synthetic 分两类：进入模型上下文的 sentinel、closers、continuation 消息必须记录并标 synthetic/source；不属于该 Run 的 benchmark 语料、fixture 与临时测试数据可以丢弃。没有这个区分，「声明丢弃」会与「任何进入模型上下文的事实不得丢弃」冲突。

**v1 修订候选（建议，不是研究稿可替代的规格）。** §3 如果新增 ReplayBundle、ReplayReceipt、EnvironmentManifest 与 RecordingPolicy，必须先把 event_id、occurred_at/recorded_at、payload_ref/payload_sha256 与现有 seq、hash、time、payload 的映射写清，避免两套身份与两套时间；Event log 与 CAS 的提交协议需与内核轮合并。§12 把「定期快照；重放从快照 + 事件恢复」拆成 EventLogSnapshot（恢复）与 ReplayBundle（重放），ProjectionCheckpoint 只用于读模型，并补 payload CAS 提交、环境 manifest、workspace CAS ref 与 bundle seal。§14 的 M1「全事件可重放」需要先澄清是事件源恢复还是模型确定性；研究稿只能建议「声明覆盖内 R0 与 R2 通过」，不能直接替换里程碑门槛。上述改动都需 ADR，不是本文结论。

### 避免

- 不把 projection replay、rollout reduce、resume、regrade 或 attempt 重跑叫「Run 重放」；每处必须写清 replay_mode、capture_completeness、replay_outcome 与 coverage。
- 不把日志完整当行为确定；append 成功、seq 连续或 reduce 成功都只证明记录面，不证明模型、工具、环境、时钟与随机性可重复。
- 不把 ReplayBundle 写成日志副本或第二事实源；bundle 只引用事件区间与 payload ref，Event log 仍是排序与完整性权威。
- 不把 Event payload 同时内联与进 CAS 双写；必须先定义单一提交协议、事件 hash 与 payload hash 的关系、崩溃窗口与孤儿清理。
- 不只保存模型可见投影，也不只保存完整工具结果；两者都要，否则无法同时验证模型看到的字节与工具真实返回。
- 不把 64 KiB 截断、2 KB 预览或 spill 路径当策略；任何截断必须配 sidecar、hash 与覆盖声明，否则记 partial。
- 不把 Date.now、randomUUID 或当前时区从日志抹掉后声称确定性；时间与随机性要么冻结为可替换输入，要么显式标 not-frozen。
- 不把 approval 的 outcome 当 principal，不把 bundle 内旧批准当新 grant，不把 teammate 或 hook 的自动批准当人类审批。
- 不把 exactly-once 写成已实现；外部副作用上限是 at-least-once 加幂等键、回执与只读对账，result_unknown 不得自动重试。
- 不把 Harbor regrade 或 RSIHub certified replay 当确定性证明；它们只证明记录产物可被声明的 verifier 重评或 artifact 字节未变。
- 不用 replay 估计 δ、MDE 或模型方差；replay 不是独立样本，不能增加 n。
- 不把 UNREPLAYABLE、CORRUPT 或 sealed 写成 FAIL、0 或「无改进」；它们进 UNSCORED 并配 trial outcome，sealed 另走访问控制事件。
- 不把单一 bundle 哈希当归因结论；没有 stage digest 与 first divergence，只能说明「不同」，不能说明「哪一层不同」。

### 开放问题

1. ReplayBundle 的粒度选 Attempt、Run 还是 Task；跨 Step 的 workspace 变化、父子 Agent 与失败 Attempt 的归属如何切分。
2. 模型 cassette 的键与编号：用 canonical request digest 还是 `(run, attempt, step, call_ordinal)`；同 step 多 attempt、fallback、retry 如何编号；并发 sibling 是否必须显式 ordinal。
3. Provider exact request bytes 能否拿到；拿不到时 logical request 加 request/context、descriptor 与 adapter version 是否足以支撑 R2，request_digest 应标 reconstructed 还是 wire。
4. 模型流保存到什么程度：完整 delta、compact timed run，还是只存 final settlement 加 usage；成本、隐私与回放精度如何权衡。
5. 通用 tool cassette 是否存在：recorded-result 复用还是真正重放执行；只读、幂等、副作用三分类的权威是谁；result_unknown 与 post_commit 如何映射到 Step/Attempt 终态。
6. Workspace 用什么表示：git tree 加 dirty/untracked manifest 加 CAS，还是完整文件系统快照；大文件、二进制、未跟踪文件、网络文件系统与临时目录如何处理。
7. EnvironmentManifest 的字段与权威：OS/arch、依赖 lock、env allowlist hash、locale/timezone、sandbox/network policy、tool registry、model endpoint 哪些必须；谁生成、谁签名、多久失效。
8. Seeds/RNG：provider 是否支持 seed；不支持时能否声明 R2 但非 R3；UUID 映射、jitter 与并发顺序是否进 bundle；如何检测未记录的随机性。
9. 调度与租约：dispatch order、lease/fencing、deferred、pause/cancel 哪些必须入 bundle 才能做 R3；并发 sibling 如何绑定 model cassette。
10. 审批 principal：headless、CI 与无人值守任务如何认证 principal；审批是否绑定 action_digest 与 plan revision；跨 revision 能否复用。
11. capture_completeness、integrity、access_class 与 replay_outcome 的精确枚举、优先级与映射；redacted 是否允许 R0，sealed 是否算 capture 完整，谁有权把 bundle 标为 unavailable。
12. Canonical 序列化用 RFC 8785 JCS、deterministic CBOR 还是自定义；如何避免 SQLite 重序列化导致 hash 漂移；normalizer 版本如何绑定。
13. occurred_at 与 recorded_at 的区别、wall clock 与 monotonic 的排序规则、事件时间与调度顺序冲突时以谁为准；v1 目前只有一个 time 字段。
14. ReplayBundle 的可移植性：bundle 只引用本地事件区间，导出、跨主机或保留期后事件被裁剪时如何自洽；是否需要可选的 self-contained 导出格式，以及它和「不复制日志」如何共存。
15. 保留与成本：bundle TTL、压缩、分片、导出、删除闭包与审计保留如何定；sealed bundle 的访问控制与 canary 如何做。
16. 外部 Host Adapter 只能提供 transcript/rollout 时，能否作为 model cassette 的 partial evidence；capture_completeness 如何降级；host 与 RSI 的 seq/id 如何重映射。
17. M1 的量化门槛：多少真实任务、哪些故障注入、哪些 hash 校验、什么 diff report 样例；如何避免把一次成功重放当统计结论。

### 证据缺口

- 静态阅读五个钉版，未做故障注入、并发实验与跨宿主重放；重放成功率、first-divergence 分类准确率与副作用隔离强度都没有实测基线。
- 在这五个钉版中未找到完整 Run 的确定性重放；只能证明局部层可重复，不能证明上游其他分支没有更完整实现。
- DSH 的 concurrent sibling 绑定在源码与 README 中自述为非确定；本轮未做并发场景复现。
- Codex 的 rollout/README.md 在快照中不存在，rollout 行为只能从 recorder.rs、thread-store README 与测试取证；transient 事件与 64 KiB 截断的 sidecar 契约未找到统一实现证据。
- Claude Code 是 999.0.0-restored 还原构建；transcript 的 tombstone、截断、远端覆盖与 VCR 路径只在快照内成立，不等于某个发行版的逐行事实。
- RSIHub 的 model broker 只覆盖隔离 controller，不覆盖评测 agent 的模型流；未找到 per-trial seed、judge 版本、image digest 与 wall-clock 起止的完整绑定。
- Harbor 的 artifact manifest 无 bytes/sha256，regrade 只查存在、类型与状态；ATIF 是 native log 经转换后的产物，不是原始字节证据；跨主机复制是否字节一致没有证据。
- 事件级 hash 链在五个参考中均未找到实现证据；DSH 的 sha256 只用于文件锁与世代指纹，RSIHub 的 receipt 无密钥且 archive 会合并重写。
- 记录失败状态的精确枚举与优先级没有参考实现；DSH 的 torn tail/committed-prefix corruption、RSIHub 的 unaccounted 与 Harbor 的 ok/failed/empty/skipped 都只是一部分。
- 重放成本、bundle 体积、保留期与隐私边界没有实测数据；模型流与工具输出的存储成本未评估。
- DSH 的 `workspace/changes` 只在 Host 临时对象目录保留 summary/diff，Session dispose 即删；本轮未评估其保留期与跨主机可用性。
- RSIHub/Harbor 的 artifact 索引与 manifest 在跨主机复制、压缩与清理后的可用性未测；source trial 被 retry 删除的风险未量化。
- R3/R4 没有任何参考实现，等价类、允许的副作用集合与失败阈值都是候选，不是已校准参数。
- 外部 Host Adapter 的模型调用可见性未知；能否导出 request envelope、model id、usage 与 provider request id，直接决定 capture_completeness 记 complete 还是 partial。
- 模型请求的完整重建输入仍未闭合：除 request/header 与 request/context，还必须包括 system/developer 消息、工具 schema 与上下文裁剪结果；这些如何进入 request_digest 尚未定义。
- 部分或中断模型流的重放规则未定义：未完成前缀、重复 delta、断流重连与 `assistant/attempt` 的关系没有参考实现可借。
- 外部 receipt 的对账状态机未定义：result_unknown、post_commit 与 at-least-once 下，只读 reconcile 如何判断 effect 是否发生、超时与补偿如何记账。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| 五套参考各自只记录可见面；在这五个钉版中未找到完整 Run | DSH `packages/core/session/src/types.ts:241-252,342-386,494-517`；Codex `codex-rs/rollout/src/policy.rs:127-226`；Claude `src/utils/sessionStorage.ts:128-156`；RSIHub `src/evolve/evaluation/contract.py:71-132`；Harbor `src/harbor/models/job/lock.py:175-244` | code-confirmed + inference |
| DSH 模型流与 usage 同 settlement；attempt 保留失败尝试 | DSH `packages/core/session/src/types.ts:342-356`；`packages/llm/llm/src/assistant-stream.ts:13-44` | code-confirmed |
| DSH 请求有 header 与 context；无 wire bytes | DSH `packages/core/session/src/types.ts:235-264` | code-confirmed |
| DSH 持久性屏障、torn tail、corrupt 拒读、无删除 API | DSH `packages/session/session-persistence/README.md:49,61,67,86-89,153,155` | doc-confirmed |
| DSH 三个 checkpoint 边界、fail-closed、intent 非 effect | DSH `packages/session/session-checkpoint-policy/README.md:48,114-116` | doc-confirmed |
| DSH llm-replay 固定模型流、真实工具、first-call-order 限制 | DSH `packages/test-support/llm-replay/README.md:12,70,74-80,149-150` | doc-confirmed |
| DSH 快照比较归零时间与 seq | DSH `packages/test-support/session-snapshot/src/normalize.ts:31-36,385-410`；`README.md:73` | code-confirmed |
| Codex rollout 只持久化 canonical 项，transient 与 64 KiB 截断 | Codex `codex-rs/rollout/src/policy.rs:16-17,127-226,254-271` | code-confirmed |
| Codex rollout-trace 是离线 reducer，不存 delta；未找到重发 provider 路径 | Codex `codex-rs/rollout-trace/README.md:3-14,61-69,199-214`；`src/reducer/mod.rs:44-85`；`src/inference.rs:80-92,169-175` | code-confirmed + inference |
| Codex resume 反向查找 compaction，截取 suffix 后向前重放 | Codex `codex-rs/core/src/session/rollout_reconstruction.rs:60-90,207,231-239` | code-confirmed |
| DSH 投影 asOfSeq、检查点水位与缓存落后不超前 | DSH `packages/session/session-projection/README.md:58,69,94`；`session-projection-cache/README.md:65` | doc-confirmed |
| Codex SessionMeta/TurnContext 的环境字段；持久化 TurnContextItem 无 timezone | Codex `codex-rs/protocol/src/protocol.rs:3245-3320,3417-3457`；`codex-rs/core/src/session/turn_context.rs:360-361,1088,1116-1117`；`codex-rs/rollout/src/recorder.rs:1995` | code-confirmed |
| RSIHub attempt 目录唯一与 run-plan 身份 | RSIHub `src/evolve/runtime/process.py:201-205`；`src/evolve/evaluation/run_plan.py:9-36` | code-confirmed |
| Harbor TrialResult timing 与 ATIF step | Harbor `src/harbor/models/trial/result.py:75-102`；`src/harbor/models/trajectories/step.py:14-63` | code-confirmed |
| Claude progress 不入链；resume 过滤与 synthetic 注入 | Claude `src/utils/sessionStorage.ts:128-156`；`src/utils/conversationRecovery.ts:186-247,546-568` | code-confirmed |
| Claude 单条 tombstone、截断、远端覆盖与 5 MB pre-compact skip | Claude `src/utils/sessionStorage.ts:871-914,1596-1611,2215-2243`；`src/utils/sessionStoragePortable.ts:470-480` | code-confirmed |
| Claude file history 上限与 tool result replacement | Claude `src/utils/fileHistory.ts:31-54`；`src/utils/toolResultStorage.ts:465-479` | code-confirmed |
| Claude VCR 是测试或内部模型 cassette | Claude `src/services/vcr.ts:23-34` | code-confirmed |
| RSIHub contract、seed 固定、artifact 逐文件 sha256 与索引闭包 | RSIHub `src/evolve/evaluation/contract.py:71-132,222-226`；`scaffolds/evaluators/harbor/harbor_artifacts.py:447-461`；`library/rollout/parent_evaluation.py:174-235` | code-confirmed |
| Harbor regrade 是 verifier-only；manifest 无字节哈希；retry 删除 trial 目录 | Harbor `src/harbor/trial/regrade.py:1-14,435-563`；`src/harbor/models/trial/artifact_manifest.py:6-14`；`src/harbor/trial/queue.py:222` | code-confirmed |
| Harbor TrialLock 无 per-trial seed；Tinker backend 有 seed 参数 | Harbor `src/harbor/models/job/lock.py:175-244`；`src/harbor/llms/tinker.py:66` | code-confirmed |
| RSI v1 的对象、EvalContract、存储与 M1 现状 | [架构 v1](../plans/2026-11-01-rsi-architecture-v1.md):64-83,152-158,227-234,248-256 | RSI 文档 |

## 适用边界

- 本文基于 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、RSIHub d655429、Harbor 0.25.0 与 RSI 文档的静态阅读；未运行克隆代码，未做故障注入。
- 版本钉在任务所列发行版与 commit；Claude Code 是还原构建，其路径与行为不等于某个发行版的逐行事实。
- 「未找到实现证据」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 结论适用于本地优先、SQLite 单写者加 CAS、单 provider 起步的 RSI v1；多租户、云端同步、多 daemon 并发与跨宿主重放不在本轮证据范围。
- 文中 ReplayBundle、ReplayReceipt、EnvironmentManifest、RecordingPolicy、capture_completeness、integrity、access_class、replay_outcome、replay_mode、equivalence_class 与 stage digest 均为候选；v1 仍是 draft，字段、状态词表与 M1 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../references/SOURCES.md)；本文只引用机制，不复制代码。