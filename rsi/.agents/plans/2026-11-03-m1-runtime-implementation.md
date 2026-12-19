# ORSI M1 Runtime 实施规格：事件 v2、单 Agent 纵切与恢复

Type: plan
Status: draft
Updated: 2026-11-03

一句话说明：把 M0 事件源内核推进到第一个可验证的单 Agent Runtime 纵切，固定事件 v2、schema v2、迁移、未知事件 fail-closed、Plan/Attempt、Context、Model、Tool、Executor、Replay 与恢复的最小合同；本文是实现规格，不是已实现能力。

## 0. 决策摘要

- M1 的目标是“一个真实任务从 `task/created` 到 `artifact/created` 全事件可重放；失败可恢复”，不是完整 RSI、不是多智能体、不是完整评测平台。
- M1 固定为单 Task、单 Run、单活跃 Plan、单并发 Step，只执行 `model` 与 `tool` 两类 Step；单 provider、非流式、无 fallback、无 PriceBook、无动态路由。
- M1 的核心实现范围是 M1.0 到 M1.5：版本与迁移、事件 v2、Plan/Attempt、Context、Model、Tool、Executor、Workspace/Artifact、Checkpoint、R0/R2、Recovery；M1.6/M1.7 是退出验证，不新增 Runtime 能力。
- M1 的退出验收只要求 1 条真实任务加 2 条 smoke；10 条真实任务池、EvalContract、四态判定与统计门属于 M2。若坚持把 10 条任务放进 M1，必须先写 scope-change note 并更新架构 v1 §14 与 README，不能静默扩围。
- Claude Code 真实适配器是 M1.x-H 的 observe-only spike，与 M1 并行但独立 gate；它不阻塞 M1，也不是 M2 的替代证据。InstallLedger 从 M1.x-H 删除，归 M2/M4。
- M1 不做 Verified sandbox。M1 只允许 I0/I1、`enforcement=Claimed|Partial`，A3 一律 deny，不执行模型生成代码；12 类逃逸、6 sink secret 与 Verified backend 的负例移到 M2。
- 事件 v2、schema v2 与迁移是硬前置；没有 v1 golden 哈希兼容、迁移回滚与未知事件 fail-closed，不允许写 Runtime 持久代码。
- 90 天排期按 2 到 3 名 Rust 工程师的假设；实际人数未知，若更少只保留 M1.0 到 M1.3，M1.4/M1.5 后移。

## 1. 范围与阶段

### 1.1 M1 core、M1.x 与 M2

| 桶 | 内容 | 退出证据 |
|---|---|---|
| M1 core | M1.0 版本/迁移/事件 v2；M1.1 Kernel/Runtime 合同、Plan/Attempt、scheduler；M1.2 Model fixture；M1.3 Tool fixture/supervisor；M1.4 Context/Planner/预算；M1.5 Executor/Workspace/Artifact/Checkpoint/Replay/Recovery；M1.6 单条真实任务；M1.7 性能/CLI/doctor | G0 到 G8 全过；1 条真实任务加 2 条 smoke |
| M1.x-H | Claude Code observe-only 适配器：raw spool、TraceEvent 归一、tool pairing、approval observe、受限 spawn、正负 canary | 10 条真实会话字段填充 ≥80%；不进入 M1 exit |
| M1.x-R | 长任务续跑：ExtractiveDropV1、OmissionMarker、RehydrationManifest、compact boundary observe | 20 条长任务，≥18/20 终态，0 重复副作用；不进入 M1 exit |
| M1.x-E | 测量 pilot：20 到 30 条候选任务乘 baseline 3 次，估 sd_diff/ICC/flip/MDE | 只作方向性，不设统计门；不进入 M1 exit |
| M2 | 外部宿主与评测：Host Adapter 0.2、canary、EvalContract、10 条任务池、报告与负例；Grant 消费、Verified sandbox 与 Streaming 归 M2x 或 M4 | 按 [M2 规格](2026-11-04-m2-host-eval-implementation.md) 另行验收 |

### 1.2 非目标

- 不做完整 RSI：不做 Claim Ledger、EvalContract/EvalReport、Experience library、Proposal ledger、Attribution。
- 不做签名 checkpoint、Merkle anchor、外部锚、key custody、离线审计包、redaction manifest 完整验证。
- 不做 Bundle 编译器、InstallLedger 全量、RevocationSnapshot、跨宿主分发。
- 不做跨宿主成本账本、PriceBook、FrozenRouteLedger。
- 不做多 provider 路由、fallback、流式、动态模型选择、质量/成本排序。
- 不开放公开多智能体 delegate；不执行 `agent`、`workflow`、`eval`、`human` Step。
- 不做 WorkspaceSnapshot/restore/rewind/merge、MergePolicy、CleanupPolicy、Artifact GC。
- 不做 daemon、HTTP/SSE、TypeScript SDK、MCP 工具面、TUI/Web UI。
- 不做 SQLCipher、per-object AEAD、多租户、Secret Broker、网络策略代理、Windows parity。
- 不做 Verified sandbox；不把 DirectProcess/None 当作隔离证明。
- 不做 10 条真实任务池与 EvalContract；这些属于 M2。

### 1.3 范围变更规则

任何新增项必须同时写：scope-change note、owner、预算、验收、回滚策略，并更新架构 v1 §14 与 README。以下情况直接拒绝进入 M1：

- 把 10 条任务、EvalContract、四态判定、统计门放进 M1。
- 把 Claude adapter、长任务续跑或测量 pilot 当成 M1 核心退出必要条件。
- 把 Claim/Audit/Bundle/Cost 塞进 90 天。
- 把 Verified sandbox、模型生成代码执行、A2/A3 自动化放进 M1。

## 2. 架构与所有权

### 2.1 分层

- Kernel（`orsi-core`）是唯一持久权威：事件日志、meta head/count、schema v2 与迁移账本、v1/v2 哈希链、投影表、状态机、命令校验、CAS、事件注册表、chain/projection checkpoint、doctor、Adapter 0.1 客户端与受限 spawn。
- Runtime（`orsi-runtime`）是执行编排层：Plan 资产与校验、Planner trait、ready 调度、Attempt/Executor、Context Engine、Model Gateway、Tool Runtime、Workspace/Artifact、BudgetBook、Checkpoint、Replay/Recovery。Runtime 不直接打开 SQLite；所有写入经 `Kernel::execute_batch` 或 `Kernel::append_batch_guarded`。
- Adapters 是独立进程：`orsi-model-fixture`、`orsi-tool-fixture`、`orsi-tool-supervisor`；M1.x 的 `orsi-adapter-claude` 只 observe。Adapter 崩溃不得污染事件链，Kernel 不 import Adapter 代码。
- CLI（`orsi-cli`）只做表面：统一 envelope、稳定错误码与退出码、`--dry-run`、`--idempotency-key`；stdout 只输出一个 envelope，日志只走 stderr。
- Verifier（`orsi-verify`）独立重算链与投影；输入是导出的 event range 加 CAS manifest，不直接打开源 SQLite；不依赖 `orsi-core`，不是第二权威。

### 2.2 组件矩阵

| 层 | 组件 | 职责 | 持久化 |
|---|---|---|---|
| Kernel | EventStore/Projection | 事件追加、链校验、投影、state_digest、checkpoint | SQLite |
| Kernel | Schema/Migrate | 五轴版本、ledger、journal、备份、fingerprint | SQLite/文件 |
| Kernel | CAS | Plan/Context/Model/Tool/Artifact/Checkpoint 字节存储 | 文件系统 |
| Kernel | State/Command | Task/Run/Step/Proposal/Plan/Attempt 状态机与引用校验 | 投影 |
| Runtime | Planner/Validator | PlanV1 draft 与结构校验，只产 draft | Plan 资产 |
| Runtime | Scheduler/Executor | ready 谓词、Attempt 生命周期、单 Agent 循环 | 事件 |
| Runtime | ContextEngine | 类型化块、固定顺序、预算裁剪、bundle 摘要 | CAS + 事件 |
| Runtime | ModelGateway | binding、preflight、provider 调用、usage、cassette | CAS + 事件 |
| Runtime | ToolRuntime | descriptor、intent/receipt、幂等、spool、sandbox | CAS + 事件 |
| Runtime | Workspace/Artifact | 所有权 marker、lease、artifact manifest | 文件 + CAS + 事件 |
| Runtime | Replay/Recovery | R0/R2、first divergence、resume 扫描 | 只读，写 receipt |
| Adapter | model/tool/host | wire、认证、执行、原始 spool；不写 Kernel DB | 独立进程 |
| CLI | output/commands | envelope、退出码、dry-run、幂等键 | 无 |

### 2.3 数据流与状态迁移

1. `orsi exec --task T --plan P`：Task 不存在则写 `task/created`；Plan 必须已 `plan/approved` 与 `plan/activated`；Run 启动批次原子写 `task/transitioned(Planning)`、`task/transitioned(Running)`、`run/created`、`run/transitioned(Running)`、`run/plan_bound` 与 N 条 `step/created`。不能从 `task/created` 直接写终态，也不能从 `run/started` 直接写终态。
2. Scheduler 按 active Plan 与依赖计算 ready Step；批次写 `step/ready` 与 `attempt/started`，Attempt 进入 Started，Step 进入 Running。
3. Executor 写 `context/snapshot_created`、`budget/reserved`、`attempt/running`。`attempt/running` 是副作用 dispatch 边界；尚未 running 的 Attempt 崩溃按未派发处理。
4. Model Step：ModelGateway 在同一 batch 写 `model/attempt_started` 并调用 provider；response、usage、cassette 写 CAS；写 `model/attempt_finished`。Tool Step：ToolRuntime 在同一 batch 写 `tool/call_dispatched` 并执行，stdout/stderr 写 spool 并 finalize 到 CAS；写 `tool/call_finished` 或 `tool/call_result_unknown`。每个 dispatch 事件只有一个写者：ModelGateway 写 model 事件，ToolRuntime 写 tool 事件，Executor 不重复写。
5. AcceptanceGate 执行 `Command` 或 `Artifact` 检查，结果三态 Passed/Failed/Unknown，Unknown 绝不成功；`acceptance/recorded` 与 `checkpoint/recorded` 同批落事件。
6. `attempt/finished` 与 `step/transitioned` 同批提交；Step 终态后 scheduler 继续；全部终态后写 `run/transitioned` 与 `task/transitioned`。
7. ArtifactStore 在 CAS fsync 后写 `artifact/created`；最终 patch、测试报告、失败证据都通过 ArtifactManifest 引用。
8. Replay 只读事件区间、CAS 与 cassette：R0 重放投影并比较 head/state_digest/artifact digest；R2 额外按 request digest 命中模型 cassette，工具返回录制 receipt，不启动 provider/tool，不写源日志。
9. 崩溃恢复扫描 `attempts` 与 `leases` 的非终态 Attempt：写 `attempt/interrupted`、`step/requeued`，创建新 Attempt(trigger=resume, parent_attempt_id)；没有 receipt 的副作用 step 只允许显式 reconcile，不自动重试。

## 3. 版本、事件 v2 与迁移

### 3.1 五轴版本

- 新增 `packages/orsi-core/src/version.rs`：`DB_SCHEMA_VERSION=2`、`SUPPORTED_SCHEMA_MIN=1`、`ENVELOPE_VERSION_MAX=2`、`PAYLOAD_VERSION=1`、`PROJECTION_VERSION=2`、`STORAGE_FORMAT_VERSION=1`、`CHAIN_CHECKPOINT_INTERVAL=256`、`APPEND_SUFFIX_WINDOW=64`、`MAX_INLINE_PAYLOAD_BYTES=65536`、`MAX_PAYLOAD_BYTES=64MiB`。
- `schema::SCHEMA_VERSION` 保留为 `DB_SCHEMA_VERSION` 的别名；doctor 输出 `database_version`、`envelope_version`、`projector_version`、`storage_format_version`、`pending_migrations` 五轴。禁止把 envelope_version 混入 schema_version，也禁止用单一 schema_version 代替迁移状态。

### 3.2 事件 v2

- `EventDraft` 增加 `envelope_version:u16`、`principal:Option<Principal>`、`origin:Option<Origin>`、`trace_id:Option<TraceId>`、`plan_id:Option<Id>`、`payload:EventPayload`；`Event` 增加 `payload_sha256`、`payload_size`、`payload_media_type`。`proposal_id` 从 payload 提升到信封（v2）。
- `PrincipalKind` 只允许 Human/Ci/Service/Delegated；`ActorKind` 保留 M0 的 User/Agent/Kernel/Adapter/System。Agent、Adapter、Model 可以作为 actor，但永远不能作 principal；delegated 必须带 `delegated_by` 与 `delegation_grant_id`，链深不超过 2。
- `EventPayload` 为 `Inline(Value)` 或 `External(PayloadRef{sha256,size,media_type})`；v2 哈希覆盖所有信封字段，可选字段显式写 null；external payload 只覆盖 `PayloadRef`，不覆盖字节。
- v1 分支独立函数 `compute_v1_event_hash`，逐字段复刻 M0 的 map 构造；v2 分支 `compute_v2_event_hash` 使用 `orsi.event.v2`；`verify_event_hash` 读取存储的 `envelope_version` 分派。v1 旧哈希必须逐字节不变，用 3 份 golden v1 日志锁定。
- 字段矩阵：`task/*` 必须有 `task_id`；`run/created` 必须有 `task_id` 与 `run_id`；`step/created` 必须有 `run_id` 与 `step_id`；`plan/*` 必须有 `task_id` 与 `plan_id`；`attempt/*` 必须有 `attempt_id`、`run_id`、`step_id`；`model/*`、`tool/*`、`context/*`、`budget/*` 必须有 `run_id`、`step_id`、`attempt_id`；`proposal/*` 必须有 `proposal_id`；`workspace/*`、`artifact/*` 必须有 `task_id` 与 `run_id`。缺字段、多字段、父子不一致一律 `InvalidEnvelope/CorruptContent`。
- `context/*` 与 `proposal/*` 必须进入字段矩阵；P0 增加 `Acceptance` block kind；`ContextRequest` 必须带 `attempt_id`。

### 3.3 Payload 与 CAS

- 超过 64 KiB 的事件 payload 必须外置；顺序固定为 `ContentStore::put_stream` 写 CAS 并 fsync，再在 SQLite 事务中写 `payload_ref`、`payload_sha256`、`payload_size`。事件 hash 覆盖 digest/size/media_type，不覆盖字节。
- `payload_sha256` 的定义：inline 为 `sha256(canonical_json(payload))`，external 为 `sha256(bytes)`；v1 backfill 必须用同一规则生成并测试。
- `PlanV1` 的 64 KiB 上限定义在 canonical bytes 上；`plan/drafted` 默认内联，但允许在超过 inline 上限时外置；CAS 始终写一份副本。不能出现“PlanV1 正好 64 KiB 但信封开销导致必须外置，而规格又说必须内联”的冲突。
- CAS 写成功而事件未提交允许 orphan，只报告不自动 GC；事件已提交而 CAS 缺失返回 `MissingContent`，doctor 失败。

### 3.4 迁移

- 新增 `migrate.rs`：`Migration{version,name,sql,checksum}`、`MIGRATIONS`、`migrate(conn,target,mode)->SchemaState`、`schema_fingerprint`、`validate_ledger`；`MigrateMode{DryRun,Apply,RestoreBackup{path,into}}`。
- 把当前 schema 改写为 `0001_baseline.sql`（去掉 `IF NOT EXISTS` 与 `INSERT OR IGNORE`），新增 `0002_event_envelope_v2.sql` 只做 additive DDL。
- `EventStore::open` 不迁移：旧版本返回 `SchemaUpgradeRequired` 并提示 `orsi migrate`；只有 `orsi migrate` 执行迁移；版本高于当前返回 `SchemaTooNew`。
- 迁移流程：只读 plan 与全链/投影校验 → `VACUUM INTO` 备份并 `quick_check` → 单事务 DDL/backfill/ledger/meta/checkpoint → 失败在 meta bump 前中止。迁移前写 journal，记录 version/name/checksum/prev_version/applied_at/orsi_version/schema_fingerprint/backup_sha256/state。
- M1 不提供 down migration。回滚只恢复到空 home 的已验证备份，会丢弃备份之后的事件；必须暴露 `orsi migrate --restore`、二次确认与数据丢失窗口告警。旧二进制不认新 write.lock/maintenance_epoch，迁移前必须 stop-the-world；迁移后 epoch 自增，append 校验 epoch；补 old-binary 并发写测试。
- fresh DB 到 v2 与 v1 库到 v2 的 normalized fingerprint 必须相等；迁移 4 个 kill 点（after_backup、after_ddl、before_meta_bump、after_meta_bump，命名 MIG-01..04；单事务下 after_ddl/before_meta_bump 的期望是回滚，见 [确定性故障注入研究](../research/2026-11-05-deterministic-fault-injection.md)）必须可恢复。

### 3.5 未知事件与注册表

- 新增 `event_registry.rs`：`EventTypeMeta{event_type,family,payload_version,min_envelope,effect,scope}`、`KNOWN_EVENTS`、`event_meta`、`validate_known`、`validate_scope`。
- `projection::apply_event` 返回 `Applied::{Projected,LogOnly}`；未知 event_type、未知 payload_version、低 envelope 一律 `UnsupportedEvent{seq,event_type,envelope_version}`；删除 `_ => {}`。
- M1.0 先登记 M0 的 8 类事件与 M1 计划事件；M1.2/3/4 新增事件必须预留命名空间并在 registry 冻结；旧二进制遇到新事件 fail-closed 是预期行为，迁移前扫描 event_type 分布，registry 版本进入 doctor。
- M0 的 future/unknown 测试改为断言拒绝；`PROJECTED_TABLES`、`state_digest`、`reset`、`REQUIRED_TABLES`、doctor 由单一来源生成。

### 3.6 Append 与 checkpoint

- 新增 `chain_checkpoints(seq,event_hash,event_count,projection_digest,projector_version,updated_at)` 与 `projection_checkpoints(as_of_seq,event_hash,state_digest,projector_version,created_at)`。
- `AppendPolicy{chain:Full|Checkpoint, projection:Full|Checkpoint}`；M1 默认 `Checkpoint`：只校验 meta head/count、最近 checkpoint 与 `seq>checkpoint` 的后缀；`open/doctor/replay/migrate/backup/seal` 强制 `Full`；`ORSI_STRICT_APPEND=1` 恢复 M0 全链+全投影。
- 空库首次 append 必须写 genesis checkpoint 或从 seq 1 全链验证；checkpoint 缺失/哈希不符 fail-closed；补 fresh DB、缺失 checkpoint、checkpoint 哈希不符三类测试。
- 这是显式保证降级，必须写 ADR 并 owner 签字；不能把 append 成功说成全链未篡改。验收目标：3000 事件 append p95≤25ms，10k 全链 verify≤2s；25ms 到 50ms 不达标，必须调优，不得宣称通过。

### 3.7 投影与控制表

- `PROJECTED_TABLES` 为 tasks/runs/steps/proposals/plans/plan_heads/run_plan_bindings/attempts/step_checkpoints/acceptance_results/workspaces/artifacts/tool_calls/tool_reconciliations/model_calls/model_reconciliations/context_snapshots/budget_balances/budget_reservations；`RUNTIME_TABLES` 为 tool_sessions/leases/workspace_leases，reset 清空但不进 state_digest。
- `object_refs` 移出 `PROJECTED_TABLES` 与 `state_digest`，作为独立控制表，由事件 refs 加 CAS scan 重建；`ref_count`、`first_seq` 不参与投影等价性。补 orphan 场景测试。
- `state_digest_v2` 覆盖全部 `PROJECTED_TABLES`、`PROJECTOR_VERSION`、envelope 分布；每张表新增/删除/单行改动都必须改变 digest；`reset` 从同一常量生成 DELETE。

## 4. 核心接口

### 4.1 Plan、Step 与 Attempt

```rust
pub struct PlanV1 {
    pub schema_version: u16,
    pub plan_id: Id,
    pub task_id: Id,
    pub revision: u32,
    pub supersedes_revision: Option<u32>,
    pub origin: PlanOrigin,
    pub defaults: PlanDefaults,
    pub steps: Vec<StepV1>,
    pub plan_acceptance: Vec<AcceptanceCheckV1>,
}

pub struct StepV1 {
    pub step_id: Id,          // 显式生成，不能只有 step_key
    pub step_key: String,
    pub kind: StepKind,       // M1 只允许 Model/Tool
    pub capability: Capability,
    pub effect_class: EffectClass,
    pub depends_on: Vec<StepId>,
    pub join: Join,           // M1 只允许 All
    pub inputs: Vec<InputBinding>,
    pub outputs: Vec<OutputPort>,
    pub acceptance: Vec<AcceptanceCheckV1>,
    pub budget: StepBudget,
    pub retry: RetryPolicy,
    pub timeout: TimeoutPolicy,
    pub priority_class: PriorityClass,
    pub approval_class: ApprovalClass,
    pub isolation_profile: IsolationProfile,
    pub optional: bool,       // M1 只允许 false
}
```

- `step_id = "stp_" + sha256("orsi.step.v1" || plan_id || revision || step_key)`；Planner 生成，Validator 校验唯一与稳定；`depends_on` 引用 `step_id`，`ready_steps` 返回 `step_id`。跨 revision 同 `step_key` 的 `step_id` 不同；`MAX_INLINE_PAYLOAD_BYTES` 不适用于 `step_id`。
- `PlanStatus{Draft,Validated,Approved,Active,Superseded,Rejected}`；增加 `RejectPlan` 与 `WithdrawPlan` 命令/事件；Plan 只激活，step 物化在 `run/plan_bound` 同批完成；这是显式设计裁决，需要 ADR，不引用不存在的“审计 D11”。
- `Command` 在 M0 八命令基础上增加 `DraftPlan`、`ValidatePlan`、`ApprovePlan`、`RejectPlan`、`WithdrawPlan`、`ActivatePlan`、`SupersedePlan`、`CreateAttempt`、`TransitionAttempt`、`InterruptAttempt`、`ReconcileAttempt`、`CreateWorkspace`、`SealWorkspace`、`ReleaseWorkspace`、`CreateArtifact`、`RecordToolIntent`、`RecordToolReceipt`、`RecordModelCall`、`RecordCheckpoint`、`RecordAcceptance`、`ResumeRun`、`AcquireLease`、`RenewLease`、`ReleaseLease`、`RecordModelReconciliation`、`RecordToolReconciliation`；每个命令在 4.8 的 CLI 表中有对应入口或内部调用点。
- `AttemptStatus{Started,Running,Waiting,Succeeded,Failed,Interrupted,ResultUnknown,Cancelled}`；`AttemptTrigger{Initial,Retry,Resume}`；`validate_attempt_transition` 穷举：Started→Running/Interrupted/Cancelled，Running→Waiting/Succeeded/Failed/Interrupted/ResultUnknown/Cancelled，Waiting→Running/Interrupted/Cancelled，终态无出边。
- 重试语义：中间 Attempt 失败只写 `attempt/finished` 并累加 `retry_count`，Step 保持 Running；只有重试耗尽或不可重试时才写 `step/transitioned(Failed)`。不新增 `Failed→Ready`；备选方案是新增 `retry_requested` 边，但 M1 不采用。补 `retry_resume` 测试。
- Acceptance Unknown 映射 `step/transitioned(Failed, failure_cause=acceptance_unknown)`，同时写 `run/blocked(acceptance_unknown)`，Run Waiting，下游 Pending；不新增 Step unverified 状态。

### 4.2 Kernel 与批量

```rust
impl Kernel {
    pub fn execute_with(&mut self, ctx: &CommandContext, cmd: Command) -> Result<Vec<Event>>;
    pub fn execute_batch(&mut self, ctx: &CommandContext, cmds: Vec<Command>) -> Result<Vec<Event>>;
    pub fn append_event(&mut self, cas: Option<&ContentStore>, policy: AppendPolicy, draft: EventDraft) -> Result<AppendResult>;
    pub fn event_by_id(&self, id: &str) -> Result<Option<Event>>;
    pub fn dry_run(&self, ctx: &CommandContext, cmd: Command) -> Result<Vec<ProjectedChange>>;
}
```

- `append_batch_guarded(cas,policy,build)->Vec<AppendResult>` 单事务内按顺序分配 seq/hash、应用投影、更新 meta，任一条失败整批回滚。
- 批量幂等：每个事件的 `event_id = "cmd-" + sha256("orsi.cmd.v1" || idempotency_key || command_digest || role || ordinal)`；同一批任一事件已存在时，只有全部事件都存在且内容一致才返回幂等成功；部分存在返回 `EventIdConflict`。补 batch 重放测试。
- `CommandContext{principal,origin,trace_id,idempotency_key,dry_run}`；无 key 用 UUIDv7。

### 4.3 预算与 lease

```rust
pub struct BudgetAuthority { /* task/run/step/day scopes */ }
impl BudgetAuthority {
    pub fn reserve(&mut self, scope: BudgetScope, dims: BudgetDims) -> Result<Reservation, BudgetError>;
    pub fn settle(&mut self, reservation: Reservation, actual: Usage) -> Result<Settlement, BudgetError>;
    pub fn release(&mut self, reservation: Reservation, reason: ReleaseReason) -> Result<(), BudgetError>;
    pub fn can_reserve(&self, scope: BudgetScope, dims: BudgetDims) -> bool;
}
```

- M1 只允许 Tokens/WallMs；Cost 在 Plan 校验期 `BudgetUnsupported`。`UsageClass{Measured,Estimated,Unknown,Unpredicted}`；Unknown 不关闭 scope，但必须写 `budget/unaccounted`，后续 paid dispatch fail-closed；reserve/settle/release 必须闭合余额。
- Lease 增加 `lease/acquired`、`lease/renewed`、`lease/released` 事件与 `AcquireLease/RenewLease/ReleaseLease` 命令；`AttemptLease{lease_id,attempt_id,run_id,step_id,holder_id,kernel_epoch,generation,fencing_token,expires_at_ms,heartbeat_seq,status}`；TTL 90s，续租 30s；`StaleLease` 测试覆盖过期、错 generation、错 kernel_epoch。
- `LeaseAuthority` trait 提供 `acquire/renew/release/assert_fence`；Runtime 只通过 trait 访问，不直接写表。

### 4.4 Context

```rust
pub struct ContextRequest {
    pub task_id: Id,
    pub run_id: Id,
    pub attempt_id: Id,
    pub step_id: Id,
    pub plan_digest: Digest,
    pub blocks: Vec<ContextBlock>,
    pub effective_input_limit: u64,
    pub max_output_tokens: u64,
    pub tokenizer_profile: TokenizerProfile,
    pub policy_version: String,
}

impl ContextEngine {
    pub fn build(&self, cas: &ContentStore, req: &ContextRequest, budget: &TokenBudget) -> Result<ContextManifest, ContextError>;
}
```

- `ContextBlockKind{Policy,TaskGoal,Plan,Approval,Step,Acceptance,Artifact,ToolResult,Memory,Skill}`；P0 为 Policy、TaskGoal、Plan identity、Approval、Step、Acceptance；P0 超预算返回 `ContextError::BudgetExhausted`，不截断、不静默降级；P3 最旧优先整块裁剪，P2 只在未校准误差范围内裁剪。
- `ContextBlock` 带 `authority`、`integrity`、`taint`、`provenance`；外部/工具/模型内容不能进 system/developer；`BlockContent{Inline(String),Cas(ContentRef)}`，单块≤8 MiB，inline≤8 KiB；`ContextManifest` 写 CAS，事件只写 digest/size/计数。
- M1 core 不做模型摘要、不做宿主 observe、不做 rehydration；extractive drop 与 rehydration 归 M1.x-R。

### 4.5 Model

```rust
pub trait ModelProvider: Send + Sync {
    fn provider_id(&self) -> &str;
    fn complete(&self, req: &ProviderRequest, deadline: Deadline) -> Result<ProviderResponse, ProviderFailure>;
}

impl ModelGateway {
    pub fn call(&self, kernel: &mut Kernel, cas: &ContentStore, req: CallRequest) -> Result<ModelCallOutcome, GatewayError>;
}
```

- `ModelBinding` 必须 pin provider、model、revision、endpoint profile、descriptor digest、tokenizer profile、security class、role；拒绝 FloatingAlias；reported revision 不同 `RevisionDrift`，不重试、不 fallback。
- `ModelRequest`/`ModelResponse` 全部整数化，禁止 f64；`ModelUsageReceipt` 四态 Measured/Estimated/Unknown/Unpredicted，缺失写 Unknown 不写 0；cost 一律 Unaccounted。
- 同 binding 最多 3 次，250ms×2^(n-1)，cap 4s，无 jitter；Auth/Invalid/Content/ContextOverflow/RevisionDrift 不重试；无 fallback；cassette `Off|Record|Replay`，key 为 `(run_id,step_id,attempt_id,call_ordinal,request_digest_jcs)`，miss/corrupt fail-closed。
- `model/attempt_started` 由 ModelGateway 写，Executor 不写；每个 Attempt 恰好一个 model dispatch 事件。

### 4.6 Tool

```rust
pub trait ToolRuntime {
    fn invoke(&self, kernel: &mut Kernel, cas: &ContentStore, inv: &ToolInvocation, desc: &ToolDescriptor) -> Result<ToolReceipt, ToolError>;
    fn reconcile(&self, kernel: &mut Kernel, call_id: &Id, decision: ReconcileDecision, evidence: &EvidenceRef) -> Result<ToolReceipt, ToolError>;
    fn sweep(&self, now_ms: u64, apply: bool) -> Result<SweepReport, ToolError>;
}
```

- `ToolDescriptor` 含 `tool_id/version/provider/capabilities/effect_class/idempotency/approval_class/isolation_profile/output_policy/timeout/input_schema/output_schema/replay_policy`；M1 只做 `fs.read`、`fs.write`、`fs.search`、`shell.exec`。
- `ToolInvocation` 含 call_id/run/step/attempt/tool/request_digest/idempotency_key/effect_summary/approval_ref/lease_id；`ToolReceipt` 含 status/exit_code/stdout_ref/stderr_ref/artifact_refs/external_id/result_unknown/before_hash/after_hash/redactions/duration_ms。
- 副作用调用 dispatch 前写 `tool/call_dispatched`，结束后写 `tool/call_finished`；无 receipt 只能写 `tool/call_result_unknown`，绝不自动重试；同 key 同 digest 返回原 receipt，不同 digest `IdempotencyConflict`。
- `IsolationProfile{class:I0|I1,backend:DirectProcess|MacSandboxExec|LinuxBubblewrap|None,enforcement:Claimed|Partial,profile_digest,network,writable_roots,read_only_roots}`；M1 不声称 Verified；A3 一律 deny；`DirectProcess/None` 不承载模型生成代码；`shell.exec` 只允许预注册 allowlist，且 `network=deny`。
- 12 类逃逸、6 sink secret、Verified backend 的负例移到 M2；M1 只测 path containment、symlink、绝对路径、A3 deny、secret canary、idempotency、result_unknown、stale lease。

### 4.7 Executor、Acceptance、Workspace、Artifact

```rust
pub trait AcceptanceGate {
    fn evaluate(&self, req: &AcceptanceRequest, ctx: &AcceptanceContext) -> Result<AcceptanceOutcome, AcceptanceError>;
}

pub struct AcceptanceOutcome; // Passed{evidence} | Failed{check_id,evidence} | Unknown{check_id,reason,evidence}

impl Executor {
    pub fn run_task(&mut self, task_id: &Id) -> Result<RunOutcome, RuntimeError>;
    pub fn run_step(&mut self, step_id: &Id) -> Result<StepOutcome, RuntimeError>;
    pub fn resume_run(&mut self, run_id: &Id) -> Result<RunOutcome, RuntimeError>;
    pub fn cancel_run(&mut self, run_id: &Id) -> Result<(), RuntimeError>;
}
```

- `ready_steps` 只支持 `join=All`、`optional=false`、单并发；排序 priority 降序、ready_seq 升序、step_id 升序；依赖边要求前驱 succeeded 且 acceptance Passed；acceptance Unknown 不 ready。
- `StepCheckpointV1` 删除 `workspace_snapshot_id`；M1 明确只保证 workspace 持久化与 lease，不做 partial-write 回滚；checkpoint 记录 `workspace_id` 与 `workspace_manifest_digest`，不声称可恢复文件级半成品。补 partial write 崩溃测试并记录限制。
- `WorkspaceSpec` 只允许 OrsiOwned + Empty/Copy/GitWorktree，禁止 in_place；marker 在 root 外，release 不删除目录；`ArtifactManifest` 的 `manifest_core` 排除 manifest_digest/signature/locator，`manifest_digest=sha256("orsi.artifact.v1"||ORSI-CANON-1(manifest_core))`，规范化定义见 [M2 规格](2026-11-04-m2-host-eval-implementation.md) §2.3。
- `ReplayBundle` 增加 `access_class`、`redaction`、`signature`、`missing_fields`、`attribution`、`confidence`、`scope`；`ReplayReceipt` 增加 `integrity`、`capture_completeness`、`first_divergence`、`cause_class`、`external_side_effect_count`、`verifier_digest`；`ToolDescriptor.replay_policy` 为 `Replayable|NeverReplay`，R2 对 NeverReplay fail-closed。

### 4.8 CLI、错误码与 verifier

- 统一 `CliEnvelope<T>{ok,command,envelope_version,data,error}`；stdout 只一个 envelope；日志走 stderr；退出码 0/1/2/3/4/5/130/143。
- `ErrorCode` 覆盖 storage/schema/migration/budget/approval/policy/result_unknown/cassette/provider；`ContextError`、`ToolError`、`WorkspaceError`、`ReplayError`、`GatewayError` 各自定义，并通过单一 `map_error` 映射到 `ErrorCode` 与退出码；每个 code 至少一个测试。
- 命令补 `model reconcile`、`tool reconcile`、`migrate --restore`、`plan reject/withdraw`；`status`/`events` 也输出 envelope，`--legacy-json` 只保留一个发布周期并明确覆盖范围。
- `orsi-verify` 输入为导出的 event range + CAS manifest，不直接打开源 SQLite；独立实现投影规范；可选 Python 第二实现；不得声称只依赖 serde_json/sha2 又读 SQLite。

### 4.9 共享类型与 trait

```rust
pub trait Planner {
    fn draft(&self, task: &TaskView, budget: &TokenBudget) -> Result<PlanV1, PlannerError>;
}

pub trait Scheduler {
    fn ready(&self, plan: &PlanV1, steps: &[StepView]) -> Result<Vec<ReadyStep>, SchedulerError>;
}

pub trait LeaseAuthority {
    fn acquire(&mut self, req: LeaseRequest) -> Result<LeaseGuard, LeaseError>;
    fn renew(&mut self, guard: &LeaseGuard, now_ms: u64) -> Result<LeaseGuard, LeaseError>;
    fn release(&mut self, guard: LeaseGuard) -> Result<(), LeaseError>;
    fn assert_fence(&self, guard: &LeaseGuard) -> Result<(), LeaseError>;
}

pub struct TokenBudget {
    pub input_limit: u64,
    pub output_limit: u64,
    pub reserved_output: u64,
    pub p0_limit: u64,
    pub calibration_error_permille: u16,
}

pub struct TaskPolicy {
    pub policy_version: String,
    pub allowed_capabilities: BTreeSet<Capability>,
    pub approval_class_max: ApprovalClass,
    pub isolation_profile: IsolationProfile,
    pub network_policy: NetworkPolicy,
    pub budget: BudgetDims,
}

pub enum ContextError { BudgetExhausted { p0_tokens: u64, limit: u64 }, InvalidBlock, CasMissing, TaintViolation, Internal }
pub enum ToolError { NotFound, Denied, IdempotencyConflict, MissingIdempotencyKey, Timeout, ResultUnknown, StaleLease, SandboxUnavailable, OutputTooLarge, Internal }
pub enum GatewayError { RevisionDrift, ContextOverflow, AuthInvalid, RateLimited, BudgetExhausted, CassetteMiss, CassetteCorrupt, ProviderFailure, Internal }
pub enum WorkspaceError { MarkerMismatch, ContainmentViolation, LeaseConflict, StaleLease, ReleaseDenied, Internal }
pub enum ReplayError { MissingPayload, MissingCassette, CorruptCassette, FirstDivergence, NeverReplay, Internal }
```

- `Planner` 只产 draft，不写事件；`Scheduler` 只计算 ready，不派发；`LeaseAuthority` 是 Runtime 访问 lease 表的唯一入口；`TaskPolicy` 由 plan 审批时冻结，Executor 不热改。
- 每个 error enum 通过单一 `map_error` 映射到 `ErrorCode` 与退出码；`ContextError::BudgetExhausted` 映射 4/5 需按场景区分（审批前 4，执行中 5），并在测试中固定。
- `TokenBudget` 与 `TaskPolicy` 必须进入 Plan 校验与 Context preflight；没有定义就不允许调用 ContextEngine/ModelGateway/ToolRuntime。

### 4.10 M1 安全负例

| 负例 | 期望 typed denial | 执行面 |
|---|---|---|
| 路径穿越 `../` 或绝对路径越界 | `WorkspaceError::ContainmentViolation` / `ToolError::Denied` | runtime |
| symlink 指向 workspace 外 | `WorkspaceError::ContainmentViolation` | runtime |
| A3 外部发送或凭据使用 | `ToolError::Denied` / `PolicyDenied` | runtime |
| `shell.exec` 不在 allowlist | `ToolError::Denied` | runtime |
| 无 idempotency_key 的副作用调用 | `ToolError::MissingIdempotencyKey` | runtime |
| 同 key 不同 request_digest | `ToolError::IdempotencyConflict` | runtime |
| 无 receipt 的副作用调用 | `ToolError::ResultUnknown`，retry=0 | runtime |
| 过期或错 generation 的 lease | `ToolError::StaleLease` / `LeaseError` | runtime |
| 工具输出中 secret canary | `ToolError::Denied`，输出不落 CAS | runtime |
| DirectProcess/None 承载模型生成代码 | `ToolError::SandboxUnavailable` | runtime |

- 12 类逃逸、6 sink secret、Verified backend 与 negative canary 5/5 是 M2 门槛，不是 M1；M1 只对这些可执行负例负责，且每个负例记录 backend、profile_digest、typed code 与时间戳。

## 5. 里程碑与依赖

### 5.1 M1.0 基线、事件 v2、schema v2 与迁移

- 目标：冻结 M0 工作树并复跑测试；导出 3 份 v1 golden 日志与 expected.json；实现五轴版本、v2 双哈希域、unknown fail-closed、schema v2 additive DDL、migration ledger/journal/backup/fingerprint、checkpoint append、projection 表清单。
- 改动：`packages/orsi-core/src/{version.rs,event.rs,types.rs,event_registry.rs,schema.rs,migrate.rs,store.rs,projection.rs,state.rs,error.rs,home.rs,lock.rs,checkpoint.rs,doctor.rs}`、`migrations/{0001_baseline.sql,0002_event_envelope_v2.sql}`、`packages/orsi-cli/src/{output.rs,cli.rs}`、`Cargo.toml` workspace members。
- 测试调整：M0 的 `cli.rs` 中 `schema_version == 1`、`status` 裸 JSON、`events` 裸数组属于契约测试，必须更新为新 envelope/schema v2；哈希、链、幂等、状态机测试保持不可变。M1.0 明确更新清单与新测试总数，不能宣称“161 项原样全绿”。
- 退出：3/3 v1 日志迁移前后 `seq/payload_json/prev_hash/hash` 逐行相等；空库到 v2 与 v1 库到 v2 的 normalized fingerprint 相等；0002 幂等；4 个 kill 点可恢复；v3 `SchemaTooNew`；v1 写打开 `SchemaUpgradeRequired`；未知事件 append/replay `UnsupportedEvent`；3000 事件 append p95≤25ms，10k 全链 verify≤2s；strict append 全绿。

### 5.2 M1.1 Kernel/Runtime 合同、Plan/Attempt 与 scheduler

- 目标：新增 `orsi-runtime` 骨架；实现 `Kernel::execute_with/execute_batch/append_batch_guarded/append_event/event_by_id/dry_run`、HomeLock；实现 PlanV1/StepV1、validator、Plan 生命周期、Attempt 状态机与表、run/plan_bound 批次、ready_steps、预算/lease 基础类型、CLI envelope。
- 改动：`packages/orsi-core/src/plan/*`、`attempt.rs`、`budget.rs`、`lease.rs`、`kernel.rs`、`store.rs`、`lock.rs`、`error.rs`、`events/`、`packages/orsi-runtime/src/{lib.rs,planner,scheduler,budget,clock}.rs`、`packages/orsi-cli/src/{output.rs,cli.rs}`、`Cargo.toml`。
- 退出：Plan digest 稳定；环/自依赖/悬空/重复 key/未知 kind/A3/预算超限/缺 acceptance 全 reject 且零事件零预算；Plan 生命周期投影正确；run/plan_bound 全成功或全回滚；Task/Run 启动序列合法；Attempt 全边；`attempt/started` 与 `attempt/running` 可区分；CLI envelope 成功/错误恰好一个；退出码 0/1/2/4/5；第二写者 `WriterBusy`。

### 5.3 M1.2 Model Gateway 与 fixture

- 目标：ModelBinding/Descriptor/pinned revision、ModelProvider trait、FixtureModelProvider、FixtureModelAdapter、request/response/usage、context preflight、同 binding 有界重试、usage 四态、cassette、预算 reserve/settle、model 事件与 `model_calls` 投影。
- 改动：`packages/orsi-runtime/src/model/*`、`packages/orsi-model-fixture/`、`packages/orsi-core/src/events/model.rs`、projection/registry/tests、`Cargo.toml`。
- 退出：fixture 握手与 20 次 complete conformance；同 binding 最多 3 次；Auth/Invalid/Content/ContextOverflow/RevisionDrift 不重试；无 fallback；usage 缺失 Unknown 且 budget 不关闭；context 超窗 fail-closed；cassette replay provider 调用 0；payload 无 f64；每个 Attempt 恰好一个 model dispatch 事件。

### 5.4 M1.3 Tool Runtime、supervisor 与 fixture

- 目标：ToolDescriptor/Registry/Runtime/Session、spool/offset cursor、intent/receipt、幂等键、result_unknown、reconcile、orphan sweep、受限 spawn、process group、rlimit、output spill、A0-A3 策略；内置 fs.read/fs.write/fs.search/shell.exec；实现 tool-supervisor 与 tool-fixture。
- 改动：`packages/orsi-runtime/src/tool/*`、`packages/orsi-core/src/{sandbox.rs,events/tool.rs}`、`packages/orsi-tool-supervisor/`、`packages/orsi-tool-fixture/`、projection/registry/tests、`Cargo.toml`。
- 退出：100% 副作用调用有 intent/receipt/request_digest；同 key 同 digest 返回原 receipt 且 effect=1，不同 digest Conflict；缺 receipt result_unknown 且 retry=0；timeout 杀进程组；A3 deny；path containment/symlink/绝对路径拒绝；secret canary 0 命中；backend 缺失 shell fail-closed。M1 不要求 12 类逃逸与 Verified backend；这些移到 M2。

### 5.5 M1.4 Context、Planner 与预算执行

- 目标：ContextBlock、ContextSourceKind、Authority/Integrity/Taint、TokenEstimatorV1、ContextEngine::build、固定顺序、P0 不可裁、预算裁剪、ContextManifest CAS、context/snapshot_created、FixturePlanner/JsonPlanner、PlanValidator、BudgetBook reserve/settle/release。
- 改动：`packages/orsi-runtime/src/context/*`、`src/planner/*`、`src/budget.rs`、`packages/orsi-core/src/events/{context,budget}.rs`、projection/registry/tests、`Cargo.toml`。
- 退出：同一 ContextRequest 三次 build digest 相同；P0 永不裁剪，P0 超预算 `BudgetExhausted` 且零 snapshot 事件；P3 最旧优先裁剪并记录 trimmed；外部/工具/模型内容不能进 system/developer；token 估算整数确定性；Planner 只产 draft；预算失败零派发；Unknown settle/release 闭合。

### 5.6 M1.5 Executor、Workspace、Artifact、Checkpoint、Replay 与 Recovery

- 目标：Executor::run_task/run_step/resume_run/cancel_run、ready/acceptance/progress/resume、WorkspaceManager/ownership marker/lease、ArtifactStore/manifest、CheckpointStore、ReplayBundle/R0/R2、RecoveryReport/ResumePlan、CAS put_stream/open_verified。
- 改动：`packages/orsi-runtime/src/executor/*`、`workspace/*`、`artifact/*`、`checkpoint.rs`、`replay/*`、`recovery.rs`、`packages/orsi-core/src/cas.rs`、`events/{workspace,artifact,checkpoint,acceptance}.rs`、projection/registry/tests、`Cargo.toml`。
- 退出：fixture model+tool 跑通 task→plan→run→step→artifact；R0 head/state_digest/event_count/artifact digest exact；R2 canonical message+tool-call 序列 exact 且 provider/tool 调用 0；40 次 fake 崩溃（4 个点×10；4 点尚未枚举，long-horizon 研究建议 R2 60 + R2-R 45，见 [确定性故障注入研究](../research/2026-11-05-deterministic-fault-injection.md)）40/40 安全、≥38/40 自动终态、0 重复副作用；acceptance 三态正确；artifact manifest roundtrip；partial write 限制有测试记录。

### 5.7 M1.6 单条真实任务与 M1 exit

- 目标：1 条真实任务加 2 条 smoke；任务来自 1 个 repo family，固定 base_sha、instruction_sha256、allowed_paths、verifier、timeout；用 FixturePlanner/FixtureModel/FixtureTool 执行，不接真实 provider；不建 10 条池，不做 oracle/nop 统计门。M1.6 验收的是 runtime 完成度与可重放性，不是模型能力。
- 改动：`packages/orsi-runtime/tests/{one_real_task,two_smoke_tasks}.rs`、`tests/fixtures/tasks/`、`packages/orsi-verify/`、`packages/orsi-cli/src/cli.rs` 的 exec/resume/artifacts/trace、`Cargo.toml`。
- 退出：1/1 真实任务终态且至少 1 artifact；1/1 R0 EXACT；1/1 R2 声明等价层 EXACT 且 provider/tool 调用 0；2/2 smoke 终态；外部 verifier receipt 可校验；任务 tests 对 agent 不可见；不写统计显著。
- 10 条任务池、oracle/nop、EvalContract、四态判定移到 M2；若坚持 M1 做 10 条，必须先写 scope-change note 并更新架构 v1 §14 与 README。

### 5.8 M1.7 性能、CLI/doctor 与 exit review

- 目标：release 性能门槛、CLI envelope/退出码、doctor 五轴与 migration 检查、A3 deny、path containment、secret canary、negative canary。
- 改动：`packages/orsi-runtime/tests/{perf_runtime,security_boundaries}.rs`、`packages/orsi-core/tests/perf_append.rs`、`packages/orsi-cli/tests/cli_envelope.rs`、`packages/orsi-core/src/doctor.rs`、`packages/orsi-cli/src/cli.rs`。
- 退出：3000 事件 append p95≤25ms，checkpoint 相对全量重放≥5×；10k 全链 verify≤2s；10k 迁移≤30s；R0 1 任务≤30s，R2≤60s；model 额外开销 p95≤50ms；tool spawn p95≤500ms；峰值 RSS≤512MiB；A3 deny 100%；path containment 负例全拒绝；secret canary 0；negative canary 按预期失败；退出码 0/1/2/3/4/5/130/143；doctor 只读并输出五轴与 migration_required。12 类逃逸与 Verified backend 移到 M2。

### 5.9 并行 M1.x

- M1.x-H：Claude Code observe-only；raw spool、TraceEvent 归一、tool pairing、approval observe、受限 spawn、正负 canary；删除 InstallLedger。退出：10 条真实会话聚合字段填充≥80%、每族≥60%；tool pairing 100% 配对或显式 gap；raw+normalized golden 20 份 digest 一致；adapter kill -9 后 kernel 链无污染；canary L2 nonce 回显；不合成 allow。它不阻塞 M1，也不是 M2 替代证据。
- M1.x-R：M1.5 后实现 ExtractiveDropV1、OmissionMarker、RehydrationManifest、P0 carry-over、compact boundary observe；20 条长任务 kill -9/强制压缩，≥18/20 到终态，0 重复副作用；无法检测 boundary 按 kill criterion 记录失败。
- M1.x-E：20 到 30 条任务乘 baseline 3 次，报告 sd_diff、ICC、flip rate、coverage、UNVERIFIED 率与 MDE 可复算；不设统计门，不写 p 值。

### 5.10 90 天排期与人员假设

- 排期按 2 到 3 名 Rust 工程师的假设；实际人数未知。若少于 2 人，只保留 M1.0 到 M1.3，M1.4/M1.5 后移；若 M1.0 未完成，不写 Runtime 持久代码。
- 第 0-1 周：冻结 M0、复跑测试并保存日志、导出 3 份 v1 golden、写 ADR（事件 v2、迁移、append checkpoint、Plan 激活、非流式、sandbox enforcement、batch 幂等、lease 语义、M1 范围）。
- 第 1-3 周：M1.0；M1.1；M1.x-H 源码盘点并行。
- 第 3-6 周：M1.2/M1.3/M1.4 三线并行；M1.x-H 2 周 spike；第 6 周端到端检查，未过则按 kill criteria 砍 M1.x、流式与非必要 provider 功能，保留 M1 加事件 v2 加 adapter。
- 第 6-9 周：M1.5；fake E2E、40 次崩溃、R0/R2、artifact manifest。
- 第 9-11 周：M1.6 单条真实任务加 2 条 smoke；M1.7 性能/CLI/doctor；M1.x-R/E 启动但不计入 90 天 M1 exit。
- 第 11-13 周：只修 bug 与补证据，不加范围；M1 exit 或明确延期。10 条任务池与 EvalContract 进入 M2。

## 6. 状态机、重试与验收映射

| 对象 | 合法边 | 备注 |
|---|---|---|
| Task | Created→Planning→Running→Succeeded/Failed/Cancelled；Created/Planning→Cancelled | `run` 启动批次必须写 Planning 与 Running，不能从 Created 直接终态 |
| Run | Started→Running→Succeeded/Failed/Cancelled；Started/Running→Cancelled | `run` 启动批次必须写 Running；`run/blocked` 进入 Waiting |
| Step | Pending→Ready→Running→Succeeded/Failed/Skipped/Cancelled；Running→Ready（仅 requeue）；Pending→Skipped | 中间 Attempt 失败不写 Step Failed；重试耗尽才写 |
| Attempt | Started→Running→Succeeded/Failed/Interrupted/ResultUnknown/Cancelled；Running→Waiting→Running；终态无出边 | `attempt/running` 是副作用 dispatch 边界 |
| Acceptance | Pending→Passed/Failed/Unknown | Unknown 映射 Step Failed(acceptance_unknown) + Run Waiting |

- 重试：中间 Attempt 失败只写 `attempt/finished` 并累加 `retry_count`，Step 保持 Running；耗尽或不可重试写 `step/transitioned(Failed)`；resume 是新 Attempt，不计 retry。
- 批量：`run/plan_bound` 物化 N 条 `step/created`；每个事件 `event_id` 由 idempotency key、command digest、role/index 派生；部分已存在返回 `EventIdConflict`。
- 启动序列测试：空 home 到 `task/created`→`task/transitioned(Planning)`→`task/transitioned(Running)`→`run/created`→`run/transitioned(Running)`→`run/plan_bound`→`step/created` 全链合法；任何跳步被状态机拒绝。
- 终态测试：`task/transitioned(Succeeded)` 只能在 Run Succeeded 且 acceptance 落定后；Run 不能从 Started 直接 Succeeded。

## 7. 测试与验收

### 7.1 测试层级

- 单元：canonical、hash、事件矩阵、状态机、Plan validator、token estimator、路径 containment、预算整数、重试分类、幂等。
- 属性：proptest 覆盖 canonical roundtrip、哈希逐字段 tamper、状态机全边、DAG 环/悬空、路径穿越、预算守恒、token estimator 单调性。
- 集成：Plan 生命周期、run binding、fake E2E、model/tool、context、workspace/artifact、budget/lease、CLI envelope。
- Golden replay：3 份 v1 日志、2 份 v2 日志、1 份真实任务 bundle；R0/R2。
- Crash injection：FailPoint 加 kill -9；迁移 4 点；fake 40 次矩阵；live 1 条真实任务。
- 负例：伪造事件、未知事件、stale lease、重复 key conflict、审批缺失、path escape、secret canary、lying model、cassette corrupt、missing payload、partial write。
- 真实宿主 spike：M1.x-H 10 条 Claude 会话字段填充、tool pairing、observe-only、adapter crash、canary。

### 7.2 关键测试文件

- `packages/orsi-core/tests/event_v2.rs`：3/3 v1 日志 verify 且 hash 不变；v2 字段篡改失败；v1 draft 带 v2 字段 `InvalidEnvelope`；external payload CAS-first；删除 CAS 后 `MissingContent`；未知事件 append/replay `UnsupportedEvent`。
- `packages/orsi-core/tests/migration_v1_to_v2.rs`：3 份 v1 日志迁移前后 seq/payload_json/prev_hash/hash 逐行相等；fresh/upgraded fingerprint 相等；0002 幂等；4 kill 点可恢复；v3 `SchemaTooNew`；v1 写打开 `SchemaUpgradeRequired`；restore backup 字节等价；old-binary 并发写被 maintenance epoch 拒绝。
- `packages/orsi-core/tests/append_checkpoint.rs`：checkpoint append 与全量重放 state_digest/head 一致；最近 64 条篡改拒绝；checkpoint 之前中段篡改 append 可能通过但 doctor/replay 全链 `ChainBroken`；strict 模式拒绝；checkpoint 缺失/哈希不符 fail-closed；fresh DB 首次 append；3000 事件 p95≤25ms。
- `packages/orsi-core/tests/event_registry.rs`：每张 `PROJECTED_TABLES` 表 reset 后为空；state_digest 对每表单行改动敏感；未知事件不写投影；projector_version 变化改变 digest；M0 future/unknown 改为拒绝；object_refs 不进入 digest。
- `packages/orsi-core/tests/{plan_digest,plan_validate,plan_lifecycle,run_binding,attempt_state_machine,budget_lease,cas_stream}.rs`：Plan digest 稳定；环/悬空/重复/未知 kind/A3/预算超限/缺 acceptance 零事件；Plan 生命周期；run/plan_bound N 条 step 原子；Attempt 全边；budget reserve/settle/release；lease 获取/续租/释放/stale；CAS put_stream/open_verified。
- `packages/orsi-runtime/tests/{context_conformance,ready_steps,acceptance,executor_fake_e2e,retry_resume,crash_recovery,no_progress,artifact_workspace,model_gateway_conformance,tool_runtime_conformance}.rs`：见 7.3 阈值。
- `packages/orsi-tool-supervisor/tests/supervisor.rs`：kernel 控制管道 EOF 后 2 秒内杀进程组；result.json 原子；下次 open 能 adopt 结果；恶意 result 不伪造成功。
- `packages/orsi-verify/tests/independent_replay.rs`：verifier 读导出 event range + CAS manifest；独立投影与 core 的 head/state_digest 一致；Python 第二实现可选；不直接打开源 SQLite。
- `packages/orsi-runtime/tests/{one_real_task,two_smoke_tasks}.rs`：1/1 真实任务终态+artifact；1/1 R0；1/1 R2；2/2 smoke；verifier receipt；tests 不可见。
- `packages/orsi-cli/tests/cli_envelope.rs`：所有 `--json` 成功/失败恰好一个 envelope；error.code 稳定、retryable 正确；退出码 0/1/2/3/4/5/130/143；`--dry-run` 零写入；`--idempotency-key` 重放不重复追加；`status`/`events` 也走 envelope；`--legacy-json` 覆盖范围明确。

### 7.3 验收矩阵

| Gate | 证据 | 阈值 |
|---|---|---|
| G0 事件 v2/迁移 | 3 份 v1 golden、4 kill 点、fingerprint、append p95 | 3/3 exact；4/4 可恢复；p95≤25ms |
| G1 合同/Plan/Attempt | Plan validator、run binding、启动序列、Attempt 全边、CLI envelope | 全部 typed reject；零事件泄漏；0/1/2/4/5 覆盖 |
| G2 Model | fixture conformance、usage 四态、cassette、无 fallback | 20/20 调用；Unknown 不关闭；provider replay=0 |
| G3 Tool | intent/receipt、幂等、result_unknown、path containment、A3 deny | 100% 账；effect=1；retry=0；A3 deny；secret canary 0 |
| G4 Context/Planner | P0、预算、digest、Planner 只 draft | P0 0 裁剪；超预算 fail-closed；3 次 digest 相同 |
| G5 Executor/Artifact/Replay/Recovery | fake E2E、R0/R2、40 次崩溃 | 1/1 R0/R2；40/40 安全；≥38/40 自动终态 |
| G6 真实任务 | 1 条真实任务加 2 条 smoke、verifier | 1/1 终态+artifact；1/1 R0/R2；receipt 可校验 |
| G7 性能/CLI | release perf、doctor、envelope | 五轴；p95≤25ms；RSS≤512MiB；退出码稳定 |
| G8 安全边界 | A3 deny、path containment、secret canary、negative canary | 全拒绝；0 泄漏；负例按预期失败 |

- M1 exit 要求 G0 到 G8 全过；任何门失败不得宣称 M1 完成；M1.x 不计入 G0 到 G8。
- M0 的 161 项已于 2026-11-05 用 `~/.cargo/bin/cargo test --workspace --offline` 复跑通过（cargo 1.99.1 / rustc 1.99.1）；以下性能/迁移/恢复目标仍是设计断言，必须在实现环境执行并记录硬件 digest、release profile 与测试日志；161 项通过不等于 M1 目标通过。

## 8. 风险与 kill criteria

### 8.1 风险

- Append Checkpoint 削弱即时篡改检测：checkpoint 之前的中段篡改 append 时看不到，只有 doctor/replay/migrate/backup/seal 全链校验能发现；必须写 ADR 并 owner 签字，不能把 append 成功说成全链未篡改。
- 事件 v2 双哈希域容易出微妙 bug：v1 分支必须逐字段复刻 M0 map 构造，任何 null/字段顺序差异都会让旧日志不可验证；3 份 golden v1 日志逐字节断言，v1 分支独立函数。
- schema v2 迁移是用户数据上的一次性写操作：半途失败、ledger 与 DDL 不一致、fresh/upgraded fingerprint 不同都会造成不可逆损坏；VACUUM INTO 备份、journal、单事务、4 kill 点、失败不推进 meta。
- 未知事件 fail-closed 改变 M0 兼容行为：registry 漏登记会让升级后 rebuild/doctor 失败；迁移前扫描 event_type 分布，registry 冻结，M0 8 类全部登记。
- 投影摘要与 reset 表覆盖是隐蔽缺口：只改 reset 不改 digest 会让重建“成功”但状态不可比；PROJECTED_TABLES 单一来源，每表单行改动敏感。
- CAS 与事件提交之间有崩溃窗口：CAS 成功而 SQLite 未提交留 orphan，事件提交而 CAS 缺失留 dangling ref；CAS-first、hash 覆盖 digest/size、MissingContent fail-closed、doctor 报告 orphan。
- 单写者锁未在 M0 落地：两个 Executor 同时打开同一 home 可能各自派发同一 Step；`write.lock` flock，第二实例 `WriterBusy`，stale lock 只报告不自动删除，M1 单进程/单线程。
- 迁移锁只对新二进制有效：旧二进制不认 write.lock/maintenance_epoch，可能在迁移窗口写 v1 事件；迁移前 stop-the-world，home 独占维护锁，迁移后 epoch 自增，append 校验 epoch。
- WAL 只支持本机文件系统：home 放 NFS/SMB 会让迁移、checkpoint、CAS fsync 失效；doctor 报告 home 文件系统，拒绝网络文件系统，M1 单机本地。
- Sandbox 不是安全边界：M1 只有 env_clear+cwd+process group+rlimit+输出上限；macOS sandbox-exec 已弃用，Linux bwrap 在本环境未找到；M1 只允许 I0/I1、`Claimed|Partial`，A3 deny，不执行模型生成代码；12 类逃逸与 Verified backend 移到 M2。
- Tool result_unknown 容易退化成自动重试：缺 receipt 时若自动重试会重复副作用；intent 先写、receipt 后写、缺失只 ResultUnknown、只允许只读 reconcile 或人工补偿。
- Model 重放不是确定性重放：单 provider、非流式、无 fallback 仍可能返回不同内容；response 存 CAS、R2 cassette、声明等价层级为 canonical message+tool-call 序列，不声称 R3，不用 replay 估计方差。
- Workspace 所有权与清理有数据丢失风险：M1 只允许 OrsiOwned + Empty/Copy/GitWorktree，禁止 in_place；marker 在 root 外，删除前校验 marker/dev/ino/lease；任何自动 rmtree 禁止，残留只报告。
- CLI envelope 是 breaking change：M0 的 status/events/doctor 裸 JSON 会失效；统一 envelope、稳定错误码、`--legacy-json` 保留一个发布周期、note 标 breaking；M1.0 更新契约测试。
- Scope creep 是 M1 最大项目风险：机会地图 Bet 1 同时列 M1、事件 v2、Claude adapter、续跑与 pilot，但 M1 core 只能做单 Agent 最小纵切；M1.0-M1.7 为 exit，M1.x 独立 gate，任何新增项先写 scope-change note。
- M0 的 161 项已于 2026-11-05 复跑通过；M1 的性能、迁移与崩溃断言尚未实现；实现环境第 0 步仍要保存日志与指纹，之后每阶段跑 workspace 测试；不得把本规格测试清单当已通过证据。
- 性能阈值在共享 CI 上波动：p95 25ms、RSS 512MiB 等绝对值可能误报；release、median of 5、记录硬件 digest、先测基线再定阈值、只收紧不静默放宽。
- 10 条真实任务样本太小：不能证明能力提升；M1 只用 1 条真实任务加 2 条 smoke，10 条池与 EvalContract 归 M2。
- Claude host 证据来自 999.0.0-restored 还原源码，不是官方 2.1.311；assistant/system/result 无 timestamp、tool pairing 只能推导；M1.x-H 只 observe、live canary 复核、raw transcript 不提交、字段填充报告只存哈希与计数。
- 任务池许可证与体积风险：vendored repo 可能含 GPL/AGPL 或大二进制；M1 只收 1 个小 repo 加 2 个 smoke，license allowlist 测试、每个 fixture 带 LICENSE/SOURCES.md、CI 检查总大小。
- 自证风险仍有残留：independent verifier 与 core 可能共享错误假设；verifier 读导出 event range + CAS manifest，独立投影规范，Python 第二实现可选，oracle/nop 与 negative canary 归 M2。
- Windows 不在 M1 范围：路径、进程组、rlimit、WAL、sandbox 未验证；M1 只支持 macOS/Linux，doctor 在 Windows 返回 unsupported，Windows parity 留后续 ADR。

### 8.2 Kill criteria

- K1：v1 golden 哈希无法逐字节复现，立即停止 M1，先修哈希兼容；不得重算旧事件。
- K2：迁移 4 个 kill 点任一不可恢复，或 fresh/upgraded fingerprint 不等，不发布 schema v2，M1 停止。
- K3：第 6 周 M1 仍未端到端跑通，按机会地图砍 M1.x、流式与非必要 provider 功能，保留 M1、事件 v2 与 adapter；若仍无法端到端，明确延期，不用 fixture 伪装。
- K4：1 条真实任务未到终态或 R0/R2 不 EXACT，M1 未完成；不把 1 条任务说成能力证明。
- K5：40 次崩溃矩阵（4 点未枚举；在 ADR 冻结前 40/40 不是可执行 gate，见 [确定性故障注入研究](../research/2026-11-05-deterministic-fault-injection.md)；建议 R2 60 + R2-R 45）少于 40/40 安全、少于 38/40 自动终态，或出现任何重复副作用，M1 未完成。
- K6：A3 deny 失效、path containment 失效或 secret canary 命中，关闭 Tool Runtime 的副作用能力，M1 不得宣称工具执行完成。
- K7：3000 事件 append p95 大于 25ms 且 checkpoint 调优无效，性能门失败；25 到 50ms 不达标，不得宣称通过；需重新设计 append 或降低事件数。
- K8：M1.x-H 字段填充低于 80% 或无法检测 compact boundary，M1.x-H 失败，但不阻塞 M1；不得用该 spike 替代 M1 exit。
- K9：任务许可证不干净或 smoke fixture 不合格，替换任务；不得用不合规 fixture 跑 M1.6。
- K10：任何新范围没有 owner、预算、验收与 scope-change note，直接拒绝进入 M1。

### 8.3 ADR 与范围变更清单

- ADR-1：事件 v2 双哈希域、字段矩阵、payload inline/external 与 64 KiB 边界。
- ADR-2：schema v2 迁移 forward-only、备份恢复、维护 epoch、旧二进制 stop-the-world。
- ADR-3：append checkpoint 降级与 `ORSI_STRICT_APPEND=1`，owner 签字。
- ADR-4：Plan 激活只写 `plan/activated`，step 物化在 `run/plan_bound`；`step_id` 生成规则。
- ADR-5：非流式、单 provider、无 fallback 的 M1 范围；同步更新模型网关研究的 M1 映射。
- ADR-6：sandbox enforcement 仅 Claimed/Partial；A3 deny；12 类逃逸与 Verified backend 归 M2。
- ADR-7：批量事件幂等与 `event_id` 派生；all-or-none 语义。
- ADR-8：lease 事件/命令与 budget unaccounted 语义。
- ADR-9：M1 范围变更：10 条任务池/EvalContract 归 M2；M1 只做 1 条真实任务加 2 条 smoke。
- ADR-10：CLI envelope breaking change 与 `--legacy-json` 过渡期。

## 9. 开放问题

- M1.0 的基线提交/tag 由谁负责，161 项复跑日志如何进 CI 产物（而不只是本地终端输出）。
- 事件 v2 外置 payload 阈值最终是 64 KiB 还是 256 KiB，`content_refs` 是否应该进信封而不是 payload；当前选择 64 KiB + payload-level。
- Plan 激活与 run binding 的边界是否接受：Plan 只激活，step 物化在 `run/plan_bound`；如果坚持 `ActivatePlan` 物化 step，需要引入 plan-scoped step 表。
- Attempt 是否保留独立 `attempt/running` 事件，还是把 Started 与 Running 合并以减少事件数；当前选择保留，因为它定义副作用 dispatch 边界。
- Acceptance Unknown 是否接受 Step Failed(acceptance_unknown) + Run Waiting 的映射，还是新增 unverified/waiting 状态？当前选择不改 M0 Step 状态机。
- Append checkpoint 间隔 256 与后缀窗口 64 是否合适，projection state_digest 是否只在 checkpoint 周期计算；需要 100k 事件基准后定稿。
- 单写者锁用 flock 还是 lockfile+pid+start_time，stale lock 的恢复策略是什么，跨 macOS/Linux 是否一致。
- M1.x-H 的真实 Claude Code 版本、transcript/hook 字段、tool pairing 规则与 live canary 由谁冻结；M1 core 不依赖它。
- M1 的 1 条真实任务 repo、license、base_sha 与 vendored git bundle 方案是否冻结；tests 对 agent 不可见如何实现。
- R2 的等价层级是否只到 canonical message + tool-call 序列，usage、finish_reason、timing 是否参与比较；EXACT 与 EQUIVALENT 的判定表由谁批准。
- M1 core 不做 Context compaction 是否可接受，还是必须把 ExtractiveDropV1/P0 carry 提前到 M1.5；当前放在 M1.x-R。
- Human Step 与审批：M1 core 拒绝 human Step，只用 plan 本地 user 批准与 TaskPolicy；何时引入 ApprovalGrant、A2/A3 与 human resolve。
- WorkspaceSnapshot/restore 是否 M1 必需；当前只做 OrsiOwned workspace + lease + 磁盘持久化，不做 partial-write 回滚。
- Sandbox backend 的平台矩阵与 verified 证据：macOS sandbox-exec 已弃用，Linux bwrap 本环境不可用；M1 只声称 Claimed/Partial，M2 再选 Verified backend。
- CLI breaking change 的过渡期多长，`--legacy-json` 覆盖哪些命令，何时删除；status/events/doctor 的 envelope 字段是否冻结。
- Tool supervisor 是独立二进制还是同一 binary 子命令，如何校验 supervisor digest 与 result.json 可信度；签名是否必须 M2 做。
- Artifact 64 MiB 上限与 CAS streaming 是否满足真实任务；超过上限拒绝还是 spill/分片；模型响应与工具输出上限是否一致。
- 事件注册表如何演进：M1.x trace/context 事件是否在 M1.0 预留名字，还是 M1.x 单独加 registry 条目而不升 schema；未知事件 fail-closed 如何避免误伤。
- 迁移 restore 策略：只有 event_count 未增长才允许恢复到空 home，若旧二进制在迁移后写入事件，如何处理；是否需要 --force 与二次确认。
- `PROJECTED_TABLES` 是否包含 `tool_reconciliations` 与 `model_reconciliations`；object_refs 已移出 digest，是否还需要独立重建报告。
- 10 条任务池与 EvalContract 的 M2 入口条件：M1 exit 后是否直接进入 M2，还是先做 1 条真实任务的 live provider 复跑。

## 10. 证据缺口

- not-found：仓库内没有 CI 运行日志、测试报告或硬件 digest；M0 的 161 项已于 2026-11-05 用 `~/.cargo/bin/cargo test --workspace --offline` 本地复跑通过（cargo 1.99.1 / rustc 1.99.1）。
- not-found：`packages/orsi-runtime`、`orsi-model-fixture`、`orsi-tool-fixture`、`orsi-tool-supervisor`、`orsi-verify`、`orsi-trace`、`orsi-adapter-claude` 均不存在。
- not-found：没有 `version.rs`、`migrate.rs`、`event_registry.rs`、`lock.rs`、`checkpoint.rs` 与 `packages/orsi-core/migrations/`。
- not-found：没有 PlanV1/StepV1/Attempt/Workspace/Artifact/Tool/Model/Context 的 Rust 类型、表或投影。
- not-found：没有 v1 golden 事件日志夹具与 expected.json，也没有 v2 golden 哈希向量。
- not-found：没有 TaskCard、任务池、oracle/nop patch、LICENSE/SOURCES.md 与真实任务夹具。
- not-found：没有真实 model provider adapter、API key、usage 语义样本或真实 cassette；只有 fixture 设计。
- not-found：没有 FailPoint、kill -9 harness、40 次崩溃矩阵或迁移 4 点故障注入实现。
- not-found：没有 `orsi-verify` 独立 verifier、Python 第二实现或 clean-room 复跑记录。
- not-found：没有性能基线；本规格的 25ms/2s/30s/512MiB 等都是设计目标，不是已测结果。
- not-found：没有官方 Claude Code 2.1.311 源码/文档；只有 999.0.0-restored 参考实现，且没有 live canary 或真实 10 会话字段报告。
- not-found：没有 Claude transcript/stream/hook golden fixtures，也没有 tool pairing 配对率、approval observe 或 adapter kill -9 证据。
- not-found：本环境未找到 bwrap；只观测到 `/usr/bin/sandbox-exec`，没有负向 canary、平台矩阵或 enforcement verified 证据。
- not-found：没有 R0/R2 replay receipt、first-divergence 样本、等价性判定表或 external_side_effect_count=0 证明。
- not-found：没有 schema v2 在真实用户数据上的迁移演练、备份恢复演练或旧二进制并发写测试。
- not-found：`git status` 显示 `packages/` 与 `Cargo.toml` 全部未跟踪，没有基线 commit/tag；M0 代码尚未进入提交。
- not-found：没有 ApprovalGrant/PolicyDecision/SecretBroker/网络策略的实现或测试；M1 只有 TaskPolicy 与本地 plan 批准的设计。
- not-found：没有任务 repo 的许可证审计结果，也没有 vendored bundle 的体积/许可证检查。
- not-found：没有 M1.x-H/R/E 的任何实现或实验；它们只是并行轨道设计。
- not-found：没有 10 条任务池、EvalContract、四态判定与统计门；这些明确归 M2。

## 11. 与既有文档的接口

- [架构 v1](2026-11-01-orsi-architecture-v1.md) §3/§4/§14：M1 的退出标准原为“一个真实任务从 task 到 artifact 全事件可重放；失败可恢复”。本规格保持该标准，并把 10 条任务池/EvalContract 归 M2；若项目坚持 10 条，必须写 scope-change note 并更新 §14。
- [M0 实现笔记](../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)：M0 的事件哈希、单事务 append、只读 doctor、CAS、状态机与 Adapter 握手不可回退；M1 的 v1 兼容与 golden 日志以此为准。
- [事件源内核与调度](../research/2026-11-01-kernel-scheduler-control-plane.md)、[Plan 执行语义](../research/2026-11-02-plan-execution-semantics.md)、[模型网关](../research/2026-11-02-model-gateway-routing-cost.md)、[工具运行时安全](../research/2026-11-02-tool-runtime-security.md)、[记录与重放](../research/2026-11-02-recording-replay-determinism.md)、[Workspace/Handoff](../research/2026-11-02-workspace-artifact-handoff.md)、[评测](../research/2026-11-03-evaluation-benchmark-design.md)、[机会地图](../research/2026-11-03-orsi-opportunity-map.md)：本规格引用其接口，不复制全文；冲突时以 Event 语义与 Kernel 不变量优先。
- [术语表](../GLOSSARY.md)：M1 新增 PlanV1、StepV1、Attempt、ContextBlock、ModelBinding、ToolDescriptor、ToolReceipt、ContextManifest、StepCheckpoint、ReplayBundle、ReplayReceipt、LeaseAuthority；落地前登记。

## 12. 第一步

1. M0 的 161 项已于 2026-11-05 复跑通过；进入 M1.0 前保存日志、硬件 digest 与 CI 产物；如果后续改动导致失败，先修 M0，不进入 M1.0。
2. 冻结 M0 工作树为 baseline commit/tag，导出 3 份 v1 golden 事件日志与 expected.json。
3. 写 ADR-1 到 ADR-10，特别是事件 v2、迁移、append checkpoint、Plan 激活、非流式、sandbox enforcement、批量幂等、lease/budget、M1 范围与 CLI envelope。
4. 只做 M1.0：五轴版本、v2 双哈希、schema v2、migration ledger/journal/backup、unknown fail-closed、checkpoint append、projection 表清单；不写 Runtime 持久代码。
5. M1.0 全绿后再开 M1.1；M1.2/M1.3/M1.4 可并行，但都必须经 `Kernel::execute_batch`，不得直接写 SQLite。
6. M1.5 完成后先跑 fake E2E、40 次崩溃、R0/R2；M1.6 只做 1 条真实任务加 2 条 smoke；M1.7 做性能/CLI/doctor；M1.x 独立 gate，不计入 M1 exit。