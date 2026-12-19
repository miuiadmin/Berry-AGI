# ORSI M1 实施就绪报告：从 M0 到单 Agent 纵切

Type: plan
Status: draft
Updated: 2026-12-19

一句话说明：把 M1 规格拆成可执行的 crate/模块图、任务 DAG、关键路径、de-risking spike、测试分母与 ADR 门，判定当前 M0 工作树能否作为 M1 起点；本文是实施计划，不是代码实现，也不改变 M1 的已冻结范围。

## 0. 决策摘要

- **当前不具备直接实施 M1 的条件**：M0 代码真实存在，M0 三 crate 有 161 个仓内测试；`packages/`、`Cargo.toml`、`Cargo.lock`、`.cargo/` 自 60c7b23（2026-11-08）起已 tracked，baseline commit 已存在，但仍无 baseline tag/run-manifest、v1 golden、ADR、迁移、checkpoint、单写者锁、FailPoint、性能基线或独立 verifier。
- M1.0 必须先做 T0/T1/T2：冻结 M0 工作树为 baseline commit/tag、导出 3 份 v1 golden、签署 ADR-0/1/2/3/7/10；未完成前不写 Runtime 持久代码。
- **crate 归属先裁决**：候选是保留 `orsi-core` 作为唯一类型/canonical/hash 家，新增 `orsi-runtime`、`orsi-model-fixture`、`orsi-tool-fixture`、`orsi-tool-supervisor`、`orsi-verify`；`orsi-verify` 零 workspace 依赖，或共享 `orsi-types` + Python 第二实现。ADR-0 不签，core/runtime 归属会边写边漂。
- **PlanValidator 必须在 core**：runtime 的 Planner 只产 draft；否则 `ActivatePlan`/`CreateRun` 的校验无法在单事务内完成，会引入 TOCTOU 或 core→runtime 环。
- **M1.0 必须一次冻结完整 schema v2 DDL**：包括每张投影表的列、`chain_checkpoints`/`projection_checkpoints`、migration ledger/journal、`object_refs` 等全部 control 表，以及 ADR-4 的 plan-scoped 决策；G0 后补表只能新增 v3 并重跑 G0/K2，不得修改已发布的 `0002`。
- **隐藏串行依赖必须显式**：M1.2 Model 的 context 超窗 fail-closed 依赖 TokenEstimator/Context preflight；M1.3 Tool 的 path containment 依赖 Workspace root/lease。T16a 必须给出确定性 preflight 合同，T19a1 必须先于 T17；否则“M1.2/M1.3/M1.4 三线并行”不成立。
- **写路径必须封闭**：`store_mut()`/`EventStore::conn()`/`EventStore::append` 现在是 pub，测试直接绕过命令校验；用 `test-util` feature 或 `#[doc(hidden)]` raw API 承接 M0 集成测试，Runtime 只经 `Kernel::execute_batch`/`append_batch_guarded`。
- **崩溃矩阵先注册再引用**：MIG 40（迁移）、R2 60（M1.5 recovery）、R2-R 45（resume 内部崩溃）、R5 135（M1.x-R 9 点）、M1.x-R 20 clean + 20 forced；M1 规格的 40/40 与 ≥38/40 在 4 点冻结前不是可执行 gate。
- **M1 exit 只认 G0-G8**：1 条真实任务 + 2 条 smoke；10 条池/EvalContract 归 M2，ApprovalGrant/Verified sandbox 归 M2x，daemon 归 M2x/M4；M1.x-H/R/E 独立 gate，不计入 M1 exit。
- 估算只给相对量级：M1 core 约 12-18 人周（不含 M1.x），spike 与实现分开计；1/2/3 人方案必须做容量检查，少于 2 人按 M1 规格砍范围。

## 1. 当前状态

- Workspace 有 4 个成员：`orsi-core`、`orsi-cli`、`orsi-adapter-fixture`、`orsi-eval-demo`（M0 内核 crate 仍是前三者；`orsi-eval-demo` 是 RES-1 demo crate）；没有 `[features]`；依赖只有 serde/serde_json/rusqlite/sha2/uuid/thiserror/chrono/clap/anyhow/tempfile；`Cargo.lock` 无 proptest/serde_jcs/fs2/nix。
- `orsi-core` 暴露 14 个模块：adapter/canonical/cas/command/doctor/error/event/home/kernel/projection/schema/state/store/types；没有 `version.rs`、`migrate.rs`、`event_registry.rs`、`lock.rs`、`checkpoint.rs`、`migrations/`。
- M0 三 crate 仓内 `#[test]` 共 161 个：core src 96 + core tests 40 + CLI src 9 + CLI tests 12 + adapter 4；M0 note 自述 2026-11-05 用 cargo 1.99.1/rustc 1.99.1 复跑通过，但本报告未重新运行；无 CI 日志、硬件 digest。
- 持久化表面：8 类 M0 事件、4 张投影表、6 张必需表、单一 schema 版本 1；events 表 13 列。
- Append 路径：每次 append 在同一 IMMEDIATE 事务内先全链 `verify_chain_in`，再在新内存库全量重放投影并比较 digest；单条 O(n)、批量 O(n²)；没有 chain/projection checkpoint。
- 版本机制：唯一常量 `SCHEMA_VERSION=1`；doctor 只有单轴；config.json 另写一份 schema_version，doctor 不读。
- 事件 v2 完全缺失：EventDraft 只有 event_id/event_type/actor + task/run/attempt/step 四个可选 id + 裸 payload + recorded_at；没有 envelope_version/principal/origin/trace_id/plan_id/EventPayload/payload_sha256/size/media_type；proposal_id 仍在 payload。
- 哈希只有 `orsi.event.v1` 单域；None 字段用 `if let Some` 从哈希 map 省略；verify 无版本分派。
- 未知事件 `_ => {}` 静默接受，测试还断言 future/unknown 被接受；M1 fail-closed 是行为反转。
- 迁移：schema 内嵌 `SCHEMA_SQL`，全部 `CREATE TABLE/INDEX IF NOT EXISTS`，meta 用 `INSERT OR IGNORE`，`created_at=Utc::now()`；无 ledger/journal/backup/fingerprint/maintenance_epoch/VACUUM INTO；版本不匹配只抛通用 `OrsiError::Message`。
- 单写者与 checkpoint：没有 `lock.rs`/`write.lock`/flock/pid；两个 Kernel 可同时打开同一 db；并发测试靠 SQLite IMMEDIATE 序列化。
- Plan/Attempt：没有 PlanV1/StepV1/PlanStatus/StepKind/attempts 表/AttemptStatus；Command 只有 M0 8 个变体；attempt_id 是死字段；steps 表 run_id NOT NULL；没有 Running→Ready requeue 边。
- Budget/Lease：没有任何 budget/* 或 lease/* 事件、表、trait、错误类型。
- Context/Model/Tool/Workspace/Artifact/Executor/Replay/Recovery：全部不存在；tool 只是 CreateStep 的字符串 kind；没有 orsi-runtime/model fixture/tool fixture/supervisor/verify crate；唯一雏形是 CLI replay verify/rebuild，但复用 EventStore::append 与同一投影，属同源自证。
- CLI：status/events/doctor/adapter list 直接 pretty-print 裸 JSON；main 把所有错误压成退出码 1；没有 3/4/5/130/143，没有 --dry-run/--idempotency-key/--legacy-json；只有 bin target。
- 写路径不封闭：`Kernel::store()/store_mut()` 与 `EventStore::conn()/append()` 都是 pub；测试直接用 `store_mut().append(forged)` 绕过命令校验。
- 表规模差距：M1 要求 19 张 PROJECTED_TABLES（4 原有 + 15 新增）与 3 张 RUNTIME_TABLES（tool_sessions/leases/workspace_leases），另加 object_refs 控制表；当前 reset 硬编码 4 条 DELETE、state_digest 硬编码 4 张表、REQUIRED_TABLES 硬编码 6 张。
- **M0 代码已 tracked，但仍无 baseline tag**：`packages/`、`Cargo.toml`、`Cargo.lock`、`.cargo/` 自 60c7b23（2026-11-08「升级 Curia 2.4.1，提交 M0 内核与 M1-M3 规格」）起 tracked；`git ls-files packages` 非空（92 个文件）；baseline commit 已存在，但 `git tag` 仍为空。没有 tag 就无法复现 golden、回滚迁移或二分哈希回归。

## 2. 需求映射（R0-R28）

| 需求 | 现状 | 缺口/任务 |
|---|---|---|
| R0 baseline/golden | 代码已 tracked（60c7b23）；无 tag、无 fixtures | T0/T1；改 event.rs 前导出 3 份 v1 golden |
| R1 五轴版本 | 只有 SCHEMA_VERSION=1，doctor 单轴 | T3 `version.rs`、doctor 五轴、config/meta 对齐 |
| R2 事件 v2 信封 | v1 四可选 id + 裸 payload，13 列 | T4 `envelope.rs` + schema 列 + 字段矩阵；补 plan_id/proposal_id/payload_version |
| R3 双哈希域 | 单域、无分派、None 省略 | T5 冻结 v1 函数 + v2 函数 + golden |
| R4 未知事件 fail-closed | `_ => {}` + 测试断言接受 | T4 `event_registry.rs` + Applied::Projected/LogOnly |
| R5 schema v2 迁移 | 内嵌 schema、无迁移、通用错误 | T6 `migrate.rs` + `migrations/` + typed errors + ledger/journal/backup/epoch |
| R6 Append checkpoint | 每次全链+全投影 O(n)/O(n²) | T7 `chain_checkpoint.rs` + tables + AppendPolicy + perf harness |
| R7 投影表单一来源 | 4 DELETE/4 digest/6 required 硬编码 | T7 `projection::tables`；19 PROJECTED + 3 RUNTIME + CONTROL |
| R8 Kernel 批量/幂等 | 只有 execute→Vec<Event>、UUIDv7 | T10 execute_with/execute_batch/append_batch_guarded/event_by_id/dry_run；收紧 pub |
| R9 Plan/Step | 无 Plan 类型、8 命令、steps run-scoped | T11 core plan/* + 7 Plan 命令 + requeue |
| R10 Attempt | 无 attempts 表；attempt_id 死字段 | T12 attempt.rs + 事件 + 投影；早接线 |
| R11 Budget | 全缺；26 命令无 Reserve/Settle/Release | T14 budget.rs + 4 Command 或 append_event 幂等规则 |
| R12 Lease/fencing | 全缺 | T15 lease.rs + Acquire/Renew/Release + RUNTIME_TABLES |
| R13 Context | 无模块/类型 | T16a 合同 + T16b engine |
| R14 Model | 无类型/表/JCS 实现 | T18 runtime model/* + fixture + cassette 决策 |
| R15 Tool/Sandbox | tool 只是字符串 kind | T17 runtime tool/* + supervisor + fixture + containment |
| R16 Workspace | 无表/模块 | T19a1 合同 + T19a manager |
| R17 Artifact/CAS streaming | CAS 只有全量 put/get | T19b artifact/* + put_stream/open_verified + 64 MiB 决策 |
| R18 Executor/Acceptance | 全缺 | T20a executor/* + 三态 Acceptance + no-progress |
| R19 Replay R0/R2 | CLI replay 同源 | T20b replay/* + orsi-verify |
| R20 Recovery | 无 recovery | T20c recovery.rs + FailPoint |
| R21 Verifier 独立性 | orsi-verify 不存在且现有 replay 共享 core | T21 + ADR-11 |
| R22 CLI envelope/退出码 | 裸 JSON、错误统一 1 | T8/T22 + ErrorCode + 退出码矩阵 |
| R23 Doctor | 单轴 + 7 项检查 | T22 五轴 + migration_required + home FS |
| R24 性能 | 无 harness/基线 | T9 perf_append + T22 release 门槛 |
| R25 安全负例 | 无 sandbox/tool | T17/T22；A3 deny；12 类逃逸归 M2 |
| R26 真实任务 M1.6 | 无任务夹具 | T21 + LICENSE/SOURCES.md + vendored bundle |
| R27 M1 exit | 无 gate 证据 | T22 exit review；G0-G8 全过 |
| R28 M1.x | 全部未实现 | TX-H/TX-R/TX-E 独立 gate，不计入 M1 exit |

## 3. Crate 与模块计划

### 3.1 推荐 crate 图（ADR-0 候选）

保留 `orsi-core` 作为唯一共享类型/canonical/hash 家，避免在 M1.0 搬动 14 个模块；新 crate 只按执行层切分：

- `orsi-core`：事件/哈希/canonical/schema/migrate/projection/store/CAS/kernel/doctor/adapter 客户端；依赖 rusqlite。
- `orsi-runtime`：依赖 orsi-core 的只读/写 API（Kernel、ContentStore），不得直接打开 SQLite，不得依赖 rusqlite；承担 planner/scheduler/executor/context/model/tool/workspace/artifact/replay/recovery。
- `orsi-cli`：依赖 orsi-core + orsi-runtime；只做 envelope、命令映射、退出码；新增 lib.rs/output.rs。
- `orsi-model-fixture`、`orsi-tool-fixture`、`orsi-tool-supervisor`：独立进程，只依赖 serde_json/共享 wire DTO；不得依赖 orsi-core，避免把 rusqlite 拉进受监督进程。
- `orsi-adapter-fixture`：保持现状；dev-dependency 才可依赖 core，生产 wire 不依赖。
- `orsi-verify`：零 workspace 依赖，独立实现 canonical/hash/projection；只消费导出的 event range + CAS manifest，不 import orsi-core/orsi-runtime。
- 可选：新增 `orsi-types`（serde/serde_json/sha2，无 rusqlite）作为 ID/canonical/共享值类型的家；core/runtime/cli/fixtures 均依赖它；verify 仍不依赖 core，可依赖 types，但必须补 Python 第二实现。若改用 `orsi-types`，必须在任何事件 v2 代码之前完成机械搬迁。

禁止边（必须机械检查）：`orsi-core` 不得依赖 runtime/cli/fixture/supervisor/verify；`orsi-runtime` 不得依赖 cli/adapters；`orsi-verify` 不得依赖任何 workspace crate；`orsi-tool-supervisor` 不得依赖 orsi-core；fixture 进程不得链接 rusqlite。

Workspace members：M1 固定为 orsi-core、orsi-runtime、orsi-cli、orsi-model-fixture、orsi-tool-fixture、orsi-tool-supervisor、orsi-verify、orsi-adapter-fixture；default-members 只含这些。orsi-adapter-claude、orsi-trace 属 M1.x，单列且不参与 M1 的 cargo test/gate；`cargo test --workspace` 的范围必须在 M1.0 冻结。

Feature flags：orsi-core 增加 `failpoints`（仅 cfg(test)+feature，release 关闭）与 `test-util`（仅测试构造器）；orsi-runtime 增加 `fixtures`（默认关，dev-dependencies 开）；fixture 二进制独立 crate；orsi-verify default=[] 且不拉 rusqlite。CI 增加 `cargo build --release --no-default-features` 断言故障注入代码不进产物。

### 3.2 Public surface 与写路径

core 只公开 `Kernel`（execute_with/execute_batch/append_batch_guarded/append_event/event_by_id/dry_run/status）、`EventStore`（open/open_read_only/snapshot/verify_chain/state_digest/rebuild）、projection 只读查询、migrate/schema_fingerprint、event_registry、ContentStore。`Kernel::store_mut()` 与 `EventStore::conn()` 降为 `pub(crate)` 或 `#[cfg(test)]`；但 M0 integration/CLI tests 直接用它们，必须用 `test-util` feature 或 `#[doc(hidden)]` raw API 承接，否则测试无法编译。

- `EventStore::append` 也要列入收紧清单；CLI replay verify 改走只读 Kernel API。
- 在 G1 前加编译/测试 gate：`cargo test --workspace --features test-util` 全绿；release 构建无 raw API 符号。
- Runtime 不得 import rusqlite；`cargo tree`/architecture test 断言禁止边。

### 3.3 模块计划

core（持久化值类型、校验、事件、投影）：

- `version.rs`：五轴常量 + SCHEMA_VERSION 别名 + MAX_INLINE/MAX_PAYLOAD/CHECKPOINT_INTERVAL/SUFFIX_WINDOW。
- `envelope.rs`：EventDraft/Event/EventPayload/Principal/Origin/TraceId 与字段矩阵；所有命令与 runtime append_event 只能经 EnvelopeBuilder 产生 draft。
- `event.rs`：`compute_v1_event_hash` 原样冻结（保留 None 省略与字段顺序），`compute_v2_event_hash`（显式 null），verify 按 envelope_version 分派。
- `event_registry.rs`：EventTypeMeta/KNOWN_EVENTS/validate_known/validate_scope；先冻结 M0 8 类，再登记 M1 各事件族；删除 `_ => {}`。
- `schema.rs` + `migrations/0001_baseline.sql` + `0002_event_envelope_v2.sql`：0001 去 IF NOT EXISTS/INSERT OR IGNORE；0002 只做 additive DDL。
- `migrate.rs`：Migration/MIGRATIONS/migrate(conn,target,mode)/schema_fingerprint/validate_ledger；journal/ledger/VACUUM INTO/quick_check/maintenance_epoch；SchemaUpgradeRequired/SchemaTooNew；MigrateMode{DryRun,Apply,RestoreBackup{path,into}}；finalize/restore。
- `chain_checkpoint.rs`（不要与 runtime 的 StepCheckpoint 同名）：chain_checkpoints/projection_checkpoints/genesis checkpoint/AppendPolicy。
- `store/` 拆子模块：open/append/verify/meta/snapshot；当前 store.rs 约 1900 行，M1.0 前先拆，否则 diff 不可审。
- `projection/` 拆子模块：apply（apply_event/Applied::{Projected,LogOnly}）、tables（Projected/Runtime/Control 三类，单一来源生成 reset/digest/REQUIRED_TABLES/doctor）、digest（state_digest_v2/envelope 分布）、rows（只读查询）；当前 projection.rs 约 830 行。
- `state/`：task/run/step/proposal/plan/attempt 六台状态机；Step 增加 Running→Ready 仅用于 requeue；Attempt 穷举无终态出边。
- `plan/{types,digest,validate}`：PlanV1/StepV1/PlanStatus/step_id 派生/环/自依赖/悬空/重复 key/未知 kind/A3/预算/acceptance 校验；PlanValidator 必须在 core。
- `attempt.rs`：AttemptStatus/AttemptTrigger/validate_attempt_transition/attempts 表/投影；EventDraft::with_attempt 接线。
- `budget.rs`：BudgetDims/Usage/UsageClass/BudgetScope/Reservation/Settlement/ReleaseReason；余额守恒。
- `lease.rs`：AttemptLease/kernel_epoch/generation/fencing_token/TTL；Acquire/Renew/Release 命令与事件。
- `sandbox.rs`：IsolationProfile/ToolDescriptor 的策略类型（新增；不承载 Verified）。
- `cas.rs`：保留 put/get/verify/scan/cleanup_stale_tmp，增加 put_stream/open_verified；64 KiB 外置规则由 envelope/store 执行。
- `events/{plan,attempt,model,tool,context,budget,workspace,artifact,checkpoint,acceptance,lease}.rs`：每个事件族一个 vertical slice，必须同批含 registry 条目、apply_event 分支、投影表、digest 敏感测试。
- `error.rs`：新增 ErrorCode 骨架与 schema/migration/budget/lease/result_unknown/cassette/provider 变体；OrsiError 保留内部诊断，CLI 只依赖 ErrorCode。

runtime（执行策略，不打开 SQLite）：

- `lib.rs`、`clock.rs`、`planner/{mod,fixture,json}`（只产 draft，不写事件）、`scheduler`（只算 ready，不派发）、`attempt_lifecycle`、`budget`（BudgetBook 门面）、`lease`（LeaseAuthority 实现）。
- `context/{block,estimator,engine,manifest}`：ContextBlock/Authority/Integrity/Taint/TokenEstimatorV1/ContextEngine::build/P0 顺序/预算裁剪/ContextManifest CAS。
- `model/{binding,descriptor,provider,gateway,cassette,usage}`：pinned binding、非流式、最多 3 次、无 fallback、UsageReceipt 四态、cassette key。
- `tool/{descriptor,registry,runtime,spawn,spool,reconcile}`：intent/receipt、幂等、spool/offset、process group/rlimit/output spill、A0-A3、result_unknown。
- `workspace/{spec,manager,marker,containment}`：OrsiOwned+Empty/Copy/GitWorktree、marker 在 root 外、containment、workspace lease、release 不删除。
- `artifact/{manifest,store}`：ArtifactManifest/manifest_digest、CAS put_stream、secret canary 先于 CAS。
- `step_checkpoint.rs`（runtime 侧命名，避免与 core chain_checkpoint.rs 冲突）：StepCheckpointV1 只记录 workspace_id/workspace_manifest_digest，不声称文件级回滚。
- `executor/{run,step,acceptance}`：run_task/run_step/resume_run/cancel_run、ready 谓词、三态 Acceptance、no-progress、单并发。
- `replay/{bundle,r0,r2,divergence}`：ReplayBundle/ReplayReceipt、R0/R2、first_divergence、NeverReplay。
- `recovery.rs`：扫描 attempts/leases、attempt/interrupted、step/requeued、新 Attempt(trigger=resume)、reconcile-only。

归属规则（ADR-0 必须签字）：持久化值类型、事件 payload schema、字段矩阵、全部校验在 core；执行策略、provider/spawn/策略实现在 runtime；CLI 只有 envelope 与命令映射；adapter 只有 wire；core 禁止依赖 runtime。命名冲突：core 用 `chain_checkpoint.rs`，runtime 用 `step_checkpoint.rs`；测试文件名同步为 `append_checkpoint.rs` 与 `step_checkpoint.rs`。PlanValidator 在 core，runtime Planner 只产 draft。

## 4. 任务 DAG

| 任务 | 依赖 | 交付物 | Gate | 主要风险 |
|---|---|---|---|---|
| T0 冻结 M0 基线 | 无 | 代码已 tracked（60c7b23，2026-11-08）；为冻结的 baseline commit 补 tag；保存 cargo/rustc、OS/CPU/FS、命令、起止时间、逐测试结果、硬件 digest 的 run manifest | Pre-G0/K1/K2 | 代码已 tracked 但仍无 tag/run-manifest，基线无法复现/回滚/二分 |
| T1 导出 3 份 v1 golden | T0 | 未改动二进制导出 task/run/step/proposal 生命周期与篡改负例的 3 份 v1 JSONL + expected.json；v2 golden 由独立 canonical 实现生成 | G0/K1 | 当前 0 fixtures；必须在 event.rs 改动前导出 |
| T2 ADR 第一批 | T0 | ADR-0（crate/workspace/feature/public surface）、ADR-1（事件 v2/64KiB）、ADR-2（迁移 forward-only/备份/epoch/restore）、ADR-3（checkpoint/STRICT）、ADR-4（Plan 激活/step 物化/plan-scoped）、ADR-7（批量幂等/event_id）、ADR-10（CLI envelope/legacy）、ADR-11（verifier 独立性）；同时记录 cargo 离线/vendoring、release profile、target 体积预算 | Pre-G0 | 未签就只能边写边改；ADR-4 必须前移到 T6 前 |
| T3 五轴版本 | T2 | version.rs 五轴；schema::SCHEMA_VERSION 作为 DB 轴别名；doctor 五轴；config/meta 版本对齐或废弃 config 版本 | G0 | config/meta 双源；doctor 单轴 |
| T4 信封与 registry 冻结 | T3 | envelope.rs 的 EventDraft/Event/EventPayload/Principal/Origin/TraceId；补 plan_id/proposal_id/payload_version；event_registry.rs 先登记 M0 8 类；future/unknown 改为拒绝；EventDraft 兼容层或一次性迁移全部调用点 | G0/G1 局部 | registry 未冻结就反转 `_ => {}` 会让 M0 replay 失败；payload Value→EventPayload 打断所有调用点 |
| T5 双哈希域 | T1,T4 | compute_v1_event_hash 原样冻结；compute_v2_event_hash 显式 null；verify 按 envelope_version 分派；payload_sha256 inline/external 规则；3 份 golden 逐字节 + 逐字段 tamper | G0/K1 | 任何字段顺序/None 省略差异都会让旧日志不可验证 |
| T6 schema v2 迁移 | T5,T2 | **先冻结完整 v2 DDL 清单**：19 PROJECTED + 3 RUNTIME + CONTROL（chain/projection checkpoints、migration ledger/journal、object_refs）；0001 去 IF NOT EXISTS/INSERT OR IGNORE；0002 additive；migrate.rs 的 Migration/MIGRATIONS/migrate/MigrateMode{DryRun,Apply,RestoreBackup}/schema_fingerprint/validate_ledger/finalize；VACUUM INTO/quick_check/epoch；SchemaUpgradeRequired/SchemaTooNew；fingerprint 排除 meta.created_at | G0/K2 | 用户数据一次性写；G0 后补表只能 v3；半 v2/ledger 不一致/fingerprint 不等不可逆 |
| T7 checkpoint 与表单一来源 | T6,T5 | chain_checkpoint.rs；projection::tables 单一来源（Projected/Runtime/Control）；AppendPolicy Full/Checkpoint；genesis checkpoint；state_digest_v2/reset/REQUIRED_TABLES/doctor 同源 | G0/K7 | checkpoint 前中段篡改 append 不可见；漏表不会被 4 表测试发现 |
| T8 CLI envelope 与 ErrorCode | T3,T4 | core ErrorCode/map_error；orsi-cli lib.rs/output.rs；CliEnvelope；退出码 0/1/2/4/5；--dry-run/--idempotency-key；更新 M0 裸 JSON 契约测试；**补 orsi migrate/--restore、model/tool reconcile、plan reject/withdraw 的 CLI 入口** | G1/CLI | 3/130/143 语义要等 M1.7；--legacy-json 覆盖范围未定 |
| T9 测试支撑 | T0,T2 | 不依赖 crate feature 的 FailPoint 抽象、kill -9 运行器、perf_append.rs（1k/3k/10k，release，median of 5，硬件 digest）、MIG 注入脚手架、golden 导出脚本；failpoint feature 等 ADR-0 后置；加 proptest/tests/architecture.rs/cargo tree 断言 | G0/K2/K5/K7 | 当前无 proptest/FailPoint/性能基线；共享 CI 绝对阈值误报 |
| T10 Kernel 批量 API | T5,T7,T2 | execute_with/execute_batch/append_batch_guarded/append_event/event_by_id/dry_run + CommandContext；event_id=cmd-派生；all-or-none 幂等；store_mut/conn/append 收紧到 test-util/doc-hidden | G1 | append_event 幂等未定义；M0 forged 测试需要 raw API |
| T10b 创建 runtime crate | T2,T10 | 新建 orsi-runtime 骨架，更新 Cargo.toml members/default-members；定义 wire DTO 家（orsi-wire 或 JSON schema）；cargo metadata/依赖方向检查 | Pre-T11 | crate_graph 假定 8 成员，当前只有 4 |
| T11 Plan/Step/requeue | T10b | core plan/{types,digest,validate}；PlanV1/StepV1/PlanStatus；7 个 Plan 命令；step_id 派生；run/plan_bound 单事务物化 N 条 step/created；Step Running→Ready 仅 requeue | G1 | steps.run_id NOT NULL；PlanValidator 必须在 core |
| T12 Attempt | T11,T10 | attempt.rs 的 AttemptStatus/AttemptTrigger/validate；attempts 表/投影；Create/Transition/Interrupt/Reconcile 命令；with_attempt 接线 | G1 | attempt_id 是所有后续事件族 join key，晚接线会全体返工 |
| T13 单写者锁 | T6,T2 | lock.rs/HomeLock；第二写者 WriterBusy；stale 策略由 ADR 定；maintenance_epoch；doctor 报告 lock/home FS | G1 | 两个 Kernel 同时打开；NFS/SMB 必须拒绝 |
| T14 Budget | T12,T10 | budget.rs 的 BudgetDims/Usage/UsageClass/BudgetScope/Reservation/Settlement/ReleaseReason；Reserve/Settle/Release/RecordContextSnapshot 4 个 Command 或 append_event 同等幂等；budget_* 表/事件；余额守恒 | G1/G4 | 26 命令没有 budget/context；Unknown 不得当 0 |
| T15 Lease/fencing | T12,T6 | lease.rs 的 AttemptLease/kernel_epoch/generation/fencing_token；Acquire/Renew/Release 命令与事件；leases/workspace_leases RUNTIME_TABLES；runtime LeaseAuthority | G1/G3 | lease 不进 state_digest；TTL 90s/续租 30s 未实测 |
| T16a 共享 preflight 合同 | T12,T14,T15 | TokenBudget/TokenEstimator trait/TaskPolicy/ContextBlock kind/ContextRequest 形状；**确定性 byte-bound preflight**（至少覆盖 G2 context overflow）；WorkspaceSpec/root/marker/containment 合同**只由 T19a1 定义** | M1.2/M1.3 前置，不是 G1 退出 | 容易误解为提前实现 M1.4/M1.5；不扩 G1，除非 scope-change |
| T16b Context 引擎 | T16a,T14,T12 | runtime context/*；ContextBlock/Authority/Integrity/Taint；TokenEstimatorV1；P0 固定顺序不裁剪；ContextManifest CAS；context 事件/表 | G4 | P0 超预算必须 BudgetExhausted 且零 snapshot；token 估算整数确定性 |
| T17 Tool 运行时与 supervisor | T15,T16a,T19a1 | runtime tool/*；fs.read/write/search/shell.exec；tool/call_dispatched 与 receipt；tool_* 表/事件；core sandbox.rs；orsi-tool-supervisor + orsi-tool-fixture | G3/G8 | path containment 依赖 workspace；无 receipt 只能 ResultUnknown；supervisor 不得依赖 core；M1 不声称 Verified |
| T18 Model | T16a,T14,T10 | runtime model/*；orsi-model-fixture；model 事件/表；最多 3 次、250ms×2^(n-1) cap 4s、无 fallback；UsageReceipt 四态；cassette Off/Record/Replay | G2 | cassette key 写 request_digest_jcs，但无 JCS 实现；必须先冻结 canonicalization；context 超窗 fail-closed |
| T19a1 Workspace root/containment | T15,T12 | WorkspaceSpec 仅 OrsiOwned+Empty/Copy+可选 GitWorktree；root 分配；marker 在 root 外；containment 谓词；禁止 in_place；release 不删除 | Pre-G3/M1.3 前置，不是 G1 退出 | marker 在 root 内会被 containment 误判；自动 rmtree 数据丢失 |
| T19a Workspace 管理 | T19a1 | runtime workspace/*；workspaces 表/事件；workspace lease；partial-write 限制 | G3/G5 | lease 冲突/stale；M1 不做 snapshot/restore |
| T19b Artifact/CAS streaming | T19a,T5 | runtime artifact/*；ArtifactManifest/manifest_digest；artifacts 表/事件；cas.rs put_stream/open_verified；64 MiB 上限与 streaming 决策 | G5/G8 | 64 MiB/streaming 未裁决；secret canary 先于 CAS |
| T20a Executor/Acceptance | T18,T17,T19a,T19b,T16b | runtime executor/*；run_task/run_step/resume_run/cancel_run；ready 谓词；三态 Acceptance；no-progress；attempt/finished 与 step/transitioned 同批 | G5 | executor 易变 god module；Acceptance Unknown 映射 Step Failed(acceptance_unknown)+Run Waiting |
| T20b Replay R0/R2 与 StepCheckpoint | T20a,T18,T17,T19b | step_checkpoint.rs；replay/*；ReplayBundle/ReplayReceipt；R0/R2；first_divergence；NeverReplay | G5/G6 | R2 等价层级未定；依赖 cassette/receipt；不得用 R2 估方差 |
| T20c Recovery | T20a,T15,T19a,T9 | recovery.rs；扫描非终态 Attempt；attempt/interrupted；step/requeued；新 Attempt(trigger=resume)；reconcile-only | G5/K5 | 4 点未枚举；40/40 在 ADR 前不是 gate；无 receipt 自动重试会重复副作用 |
| T21 独立 verifier + CLI + 真实任务 | T20b,T20c,T8,T9 | orsi-verify 零 workspace 依赖；CLI exec/resume/artifacts/trace；1 条真实任务 + 2 条 smoke；LICENSE/SOURCES.md/vendored bundle；外部 verifier receipt | G6 | verifier import core 就是自证；repo/license/tests 不可见未冻结 |
| T22 性能/doctor/安全/exit | T21,T7,T9 | release perf；doctor 五轴+migration_required+home FS；完整退出码；A3 deny/containment/secret canary；G0-G8 证据清单/exit review | G7/G8 | 共享 CI 阈值误报；Verified sandbox/12 类逃逸是 M2 |
| TX-H Claude observe-only | 无 | raw spool/TraceEvent/tool pairing/approval observe/受限 spawn/正负 canary；10 条真实会话字段填充 | M1.x-H 独立，不进 M1 exit | 参考源码 999.0.0-restored 非官方 2.1.311 |
| TX-R 长任务续跑 | T20b | ExtractiveDrop/OmissionMarker/Rehydration/P0 carry-over/compact observe；20 条长任务 | M1.x-R 独立 | boundary 不可检测按 kill criterion |
| TX-E 测量 pilot | T21 | 20-30 条候选 × baseline 3；sd_diff/ICC/flip/coverage/MDE | M1.x-E 独立 | 任务池/license 未就绪；只方向性 |

关键 DAG 修正：

- T6 前必须冻结完整 v2 DDL 与 ADR-4；T7 不得等 M1.1-M1.5 再补表。
- T20a/T20b 补 `T16b`、`T19b`；T20c→T21 补边；T20a 不能缺 Context/Artifact。
- T10b 创建 runtime crate 并更新 workspace；否则 T11 起的 `packages/orsi-runtime/src/*` 无处落。
- T16a/T19a1 只作 M1.2/M1.3 前置合同，不扩 G1；要扩 G1 必须 scope-change。
- T9 的 failpoint feature 等 ADR-0 后置；T9 本身不依赖 crate feature。

## 5. 关键路径与 de-risking spike

主关键路径（修正后）：T0 → (T1 ∥ T2) → T3 → T4 → T5 → T6 → T7 → T10 → T10b → T11 → T12 → T14 → T16a → T18 → T20a → T20b → T21 → T22。

- T5 需要 T1 golden 与 T4 registry；T6 需要 T5 v2 信封与 T2 ADR-2/ADR-4；T7 需要 T6 schema v2；T10 需要 T5/T7 与 ADR-7；T11/T12 需要 T10 事务 API；T14/T15 需要 T12 attempt 作用域；T16a 需要 T14/T15 预算/lease 类型；T18 需要 T16a preflight；T20a 需要 T18/T17/T19a/T19b/T16b；T20b 需要 T20a/T18/T17/T19b；T21 需要 T20b/T20c/T8/T9；T22 需要 T21/T7/T9。
- 第二关键路径：T15 → T19a1 → T19a → T17 → T20a；T17/T18 只有在 T16a 与 T19a1 完成后才可并行；否则实际退化为 T16b→T18 与 T19a→T17 的串行链。
- 并行窗口：T8/T9/T13 在 T3/T4/T6 后可并行；T14/T15 可并行；T19b 在 T19a 后；T20c 在 T20a+T9 后；T16b 在 T16a 后。T1/T2 都只依赖 T0，可并行，但 T5 必须同时等 T1/T4。

| Spike | 问题 | 最小实验 | 退出 | 时间盒/失败 |
|---|---|---|---|---|
| S1 T0/T1 | 已 tracked 工作树（代码自 60c7b23 tracked；tag/run-manifest/golden 仍缺）能否作为可复现 baseline 并导出 3 份 v1 golden | 在冻结的 baseline commit 上打 tag；未改动二进制导出 3 份日志；同二进制重放逐行比较 | 3/3 seq/payload_json/prev_hash/hash 逐行相等；tag checkout 可复跑 161；无未提交代码参与 | 1-2 人日；失败先修 M0，不进 M1.0 |
| S2 T5 | 能否不改 v1 哈希结果新增 v2 | 冻结 v1 map 构造；另写 v2 显式 null；3 golden 逐字节；v2 逐字段 tamper + proptest 差分；v1 draft 带 v2 字段应 InvalidEnvelope | 3/3 byte-exact；11 类信封篡改仍拒绝；v2 null 与缺省不同 | 3-5 人日；K1 停线 |
| S3 T6 | v1→v2 forward-only、崩溃安全、fingerprint 相等 | 0001 去 IF NOT EXISTS/INSERT OR IGNORE；0002 additive；ledger/journal/VACUUM INTO/quick_check；MIG 4 点 ×10；fingerprint 排除 created_at；旧二进制并发写 | 3/3 golden 逐行；fresh/upgraded equal；4/4 kill 点可恢复；0002 幂等；v3 SchemaTooNew；v1 写打开 SchemaUpgradeRequired | 5-8 人日；K2，不发布 v2 |
| S4 T4 | 冻结 M0 8 类后未知事件能否 fail-closed | 登记 8 类；Applied::{Projected,LogOnly}；未知返回 UnsupportedEvent；future/unknown 改拒绝；扫描 3 golden event_type | 8/8 replay；append/rebuild/doctor typed 失败；`_ => {}` 删除 | 2-3 人日；旧日志未登记类型先加 LogOnly allowlist |
| S5 T7 | checkpoint+后缀窗口能否 3000 p95≤25ms 且仍可检测篡改 | 先测 M0 基线（1k/3k/10k，median 5，硬件 digest）；加 checkpoint；默认 Checkpoint(256/64)；STRICT=1 全量；suffix 内外篡改矩阵 | p95≤25ms；10k verify≤2s；digest/head 与全量一致；缺失/不符 fail-closed | 3-5 人日；K7；不静默放宽 |
| S6 T13 | 第二进程能否快速拒绝，崩溃持有者能否自动释放 | HomeLock 非阻塞 flock 或 lockfile+pid+start_time；第二实例 WriterBusy；SIGKILL 后接管；stale 只报告；迁移持 maintenance lock | 两进程恰好一个写者；kill -9 释放；旧二进制 epoch 写入被拒 | 2-3 人日；跨平台不一致则 pid+start_time + 人工 stale |
| S7 T11 | Plan 只激活、step 在 run/plan_bound 物化是否满足 M1 | PlanV1/StepV1/step_id 派生；run/plan_bound 单事务写 N 条 step/created；plan-scoped 需求则 0002 加表 | run binding 全成功或全回滚；step_id 稳定；跨 revision 同 key 不同 id | 2-3 人日；采用 ADR-4 默认 |
| S8 T16a/T16b | P0 集合与确定性 token 估算能否作为 paid call 前置 | P0=Policy/TaskGoal/Plan/Approval/Step/Acceptance；TokenEstimatorV1 整数；ContextBlock 带 authority/integrity/taint；3 次 build digest 相同；P0 超预算 BudgetExhausted 零 snapshot | P0 0 裁剪；超预算 fail-closed；外部/工具/模型内容不能进 system/developer；无 f64 | 3-5 人日；不可信时保守 byte 上界 + calibration |
| S9 T18 | pinned 非流式 provider 能否 cassette 确定性重放 | model fixture + 进程内 provider；20 次 complete conformance；cassette Off/Record/Replay；注入 Auth/Invalid/Content/ContextOverflow/RevisionDrift/usage Unknown | 20/20；最多 3 次仅可重试类；无 fallback；replay calls=0；miss/corrupt fail-closed | 5-8 人日；先冻结 canonicalization |
| S10 T17 | supervisor 能否在进程组/路径约束下保证 100% intent/receipt | tool fixture + supervisor；fs.read/write/search/shell.exec allowlist；dispatch 前 intent、结束后 receipt；timeout kill group；../绝对路径/symlink/secret canary 负例 | 100% intent/receipt/request_digest；effect=1；缺 receipt ResultUnknown retry=0；A3 deny；secret 0 | 5-8 人日；containment 未就绪关闭 fs.write/shell.exec |
| S11 T20b/T20c | 4 个权威崩溃点是什么，能否恢复且 0 重复副作用 | ADR 冻结 FP-01..FP-04；FailPoint+kill -9；R2 60 + R2-R 45；扫描 attempts/leases；attempt/interrupted + step/requeued + 新 Attempt | 每格 expected outcome；0 duplicate/0 silent_false_complete/0 unrecoverable；缺 receipt 只 ResultUnknown | 5-8 人日；4 点未冻结不得宣称 K5 |
| S12 T21 | 独立 verifier 能否仅凭 event range + CAS manifest 重算 | 导出 JSONL range + CAS manifest；新 crate 不依赖 core 实现投影；R0/R2；first_divergence | R0 exact；R2 等价层 exact；provider/tool calls=0；verifier 不 import core | 4-6 人日；导入 core 不许声称独立 |

## 6. 测试策略与 gate 分母

### 6.1 基线与分母

- 当前 161 个 `#[test]` 作为 M0 分母；M1.0 必须发布新分母并逐项标 unchanged/updated/new。不得用“161 项原样全绿”描述 M1.0。
- M0 note 的 2026-11-05 复跑是 doc-confirmed，本报告未复跑；缺日志/硬件 digest 记 NOT_RUN，不得记 PASS。
- 每个 gate 产出 run manifest（commit/tag、cargo/rustc、OS/CPU/FS、命令、起止、逐测试结果、硬件 digest、release profile、seed）；缺 manifest 记 NOT_RUN。

### 6.2 Gate 分母表

| Gate | 分母/用例 | 期望 |
|---|---|---|
| G0 | 3/3 v1 golden 逐行；MIG-01..04 各 10 reps；fresh/upgraded fingerprint；0002 幂等；unknown append/replay；3000 p95≤25ms；10k verify≤2s；STRICT 全绿 | 全过；任一失败不发布 v2 |
| G1 | Plan 8 个 typed reject 具名用例；run binding 原子；Task/Run 启动序列；Attempt 全边；attempt/started 与 running 可区分；CLI 成功/错误恰好一个 envelope；退出码 0/1/2/4/5；WriterBusy；编译/测试 test-util 全绿 | 8/8 reject 零事件零预算；其余全过 |
| G2 | 20 个具名 model conformance case（不是 20 次调用）；最多 3 次仅可重试类；无 fallback；usage Unknown 不关闭；context 超窗 fail-closed；cassette replay provider calls=0；payload 无 f64；每 Attempt 恰好一个 model dispatch | 20/20 场景；非重试类不重试 |
| G3 | 100% mutating tool 有 intent/receipt/request_digest；effect=1；同 key 同 digest 原 receipt；不同 digest Conflict；缺 receipt ResultUnknown retry=0；timeout 杀进程组；A3 deny；path containment/symlink/绝对路径；secret canary 0；backend 缺失 fail-closed | 全部；A2/A3 自动化不在 M1 |
| G4 | P0 0 裁剪；超预算 BudgetExhausted 零 snapshot；3 次 build digest 相同；taint 隔离；Planner 只 draft；预算失败零派发；Unknown settle/release 闭合 | 全部 |
| G5 | 1/1 fake E2E task→plan→run→step→artifact；1/1 R0/R2 exact；崩溃矩阵（冻结后）0 duplicate/0 unrecoverable；acceptance 三态；artifact roundtrip；partial write 有记录 | 全部 |
| G6 | 1/1 真实任务终态+artifact；1/1 R0/R2；2/2 smoke；verifier receipt 可校验；tests 对 agent 不可见 | 全部 |
| G7 | release perf（3000 p95≤25ms、checkpoint≥5×、10k verify≤2s、10k migrate≤30s、R0≤30s、R2≤60s、model p95≤50ms、tool spawn p95≤500ms、RSS≤512MiB）；doctor 五轴+migration_required；完整退出码 | 全部；共享 CI 先测基线、median 5、硬件 digest |
| G8 | A3 deny 100%；path containment 全拒；secret canary 0；negative canary 预期失败；10 个具名负例 | 全部；12 类逃逸/Verified 归 M2 |

- 未列出的 case 记 NOT_RUN；不得用“全拒绝”“100%”这类无分母措辞。
- G2 的 20/20 必须列 test ID；如果只是 20 次重复调用，写 1 个场景 ×20 次，不冒充 20 个场景。
- G1 的 8 个 Plan reject 必须逐条列：环、自依赖、悬空、重复 key、未知 kind、A3、预算、缺 acceptance。
- G8 的 10 个负例按 M1 §4.10 列；未执行记 NOT_RUN。

### 6.3 崩溃矩阵注册表

| 名字 | 内容 | 分母 | 归属 |
|---|---|---|---|
| MIG | 迁移 4 点 | 4 × 10 = 40 | M1.0/G0 |
| R2 | recovery 4 点 × 5 场景 × 3 reps | 60 | M1.5/G5 |
| R2-R | resume 内部崩溃 3 点 × 5 × 3 | 45 | M1.5/G5 |
| R5 | M1.x-R 9 点 × 5 × 3 | 135 | M1.x-R 独立 |
| M1.x-R 任务 | 20 clean + 20 forced | 40 | M1.x-R 独立 |

- M1 规格的“40 次 fake 崩溃”在 4 点冻结前不是可执行 gate；summary 不再引用未冻结的“40 次崩溃”。
- FP-01..FP-04 必须由 ADR 冻结；R2/R2-R 与 MIG 分开统计，不混算。

## 7. 风险登记

| ID | 级别 | 风险 | 触发信号 | 缓解 |
|---|---|---|---|---|
| R-01 | high | 基线不可复现：代码已 tracked（60c7b23），但仍无 tag/run-manifest | `git tag` 为空；无 run manifest | T0 补 baseline tag 与 run manifest；golden 只在 tag 上生成 |
| R-02 | high | v1 哈希回归（K1）：None 省略 vs 显式 null | 3 份 golden 不能逐字节 | T5 冻结 v1 函数；v2 独立；逐字段 tamper |
| R-03 | high | 迁移不可逆（K2）：半 v2/ledger 不一致/fingerprint 不等 | MIG 点不能恢复；fresh≠upgraded | T6 VACUUM INTO/journal/单事务/4 点/epoch；S3 |
| R-04 | high | crate 归属冲突：Plan/Budget/Lease/Checkpoint 同时在 core/runtime | 两套 BudgetDims/LeaseGuard 或 core→runtime 环 | ADR-0 先签所有权表；PlanValidator 在 core |
| R-05 | high | 隐藏串行依赖：Model 等 Context、Tool 等 Workspace | G2/G3 无法按三线并行 | T16a preflight、T19a1 前移；关键路径重算 |
| R-06 | high | 未知事件 fail-closed 是行为反转 | `_ => {}` 仍存在；M0 replay 失败 | T4 先登记 8 类，再反转；LogOnly allowlist |
| R-07 | high | checkpoint 削弱即时篡改检测 | checkpoint 前中段篡改 append 不可见 | T7 区分 append 保证与全链保证；STRICT=1 |
| R-08 | high | Verifier 自证：orsi-verify 不存在，replay 同源 | verifier import core | T21 零 workspace 依赖或 Python 第二实现；ADR-11 |
| R-09 | high | Plan 激活 schema 冲突：steps run_id NOT NULL | ActivatePlan 直接物化不可行 | ADR-4 在 T6 前决定；run/plan_bound 或 plan_steps |
| R-10 | high | 写路径不封闭：store_mut/conn/append 都是 pub | Runtime 可绕过命令校验 | T10 test-util/doc-hidden raw API；收紧 EventStore::append |
| R-11 | high | 单写者锁缺失 | 两个 Executor 打开同一 home | T13 HomeLock；WriterBusy；epoch |
| R-12 | high | budget/context 没有 Command | 26 命令无 Reserve/Settle/Release/RecordContext | T14 补 4 命令或 append_event 幂等规则 |
| R-13 | high | R2 等价层级未定 | 无法判 EXACT/EQUIVALENT | ADR-8 冻结 canonical message+tool-call 层 |
| R-14 | high | 测试证据不足 | 无 CI 日志/硬件 digest；新面测试不存在 | T0/T9 run manifest；161 项复跑记录 |
| R-15 | medium | 性能阈值在共享 CI 波动 | p95/RSS 误报 | release、median 5、硬件 digest、先测基线 |
| R-16 | medium | sandbox 不是安全边界 | 声称 Verified/12 类逃逸 | ADR-6：M1 只 I0/I1、Claimed/Partial、A3 deny |
| R-17 | medium | Artifact 64 MiB/streaming 未裁决 | 超限拒绝/spill 不明 | ADR-10；T19b 先冻结 |
| R-18 | medium | Scope creep | 10 条池/ApprovalGrant/Verified/daemon 提前 | ADR-9；scope-change note |
| R-19 | medium | result_unknown 退化为自动重试 | 缺 receipt 后重派 | retry=0；reconcile-only；负例 |
| R-20 | medium | 迁移锁只对新二进制有效 | 旧二进制迁移窗口写 v1 | stop-the-world；epoch；K2 |
| R-21 | medium | WAL/NFS/Windows | home 放 NFS/SMB；Windows 未验证 | doctor 拒绝网络 FS；Windows unsupported |
| R-22 | medium | M1.x 被误当 M1 exit | 用 M1.x-H 替代 M1 | 独立 gate；K8 不阻塞 M1 |
| R-23 | low | 任务许可证/体积 | vendored repo 含 GPL/AGPL/大二进制 | K9；替换任务；LICENSE/SOURCES.md |

## 8. ADR 清单

| ADR | 时点 | 内容 | 状态 |
|---|---|---|---|
| ADR-0 | T2/T10b 前 | crate 归属、workspace members/default-members、feature flags、public surface；core 唯一类型家 vs orsi-types；verify 零依赖 vs types+Python | blocking，missing |
| ADR-1 | T2/T5 前 | 事件 v2 双哈希域、字段矩阵、payload inline/external、64 KiB 边界、ORSI-CANON-1；v1 分支逐字节冻结 | blocking，missing |
| ADR-2 | T2/T6 前 | schema v2 forward-only、VACUUM INTO、journal/ledger、epoch、旧二进制 stop-the-world、restore 策略 | blocking，missing |
| ADR-3 | T2/T7 前 | append checkpoint 降级与 ORSI_STRICT_APPEND=1；append 成功不等于全链未篡改 | blocking，missing |
| ADR-4 | **T6 前** | Plan 激活只写 plan/activated；step 物化在 run/plan_bound；step_id 规则；是否 plan-scoped step 表 | blocking，missing；必须前移 |
| ADR-5 | T18 前 | 非流式、单 provider、无 fallback、无 PriceBook、无动态路由 | blocking，missing |
| ADR-6 | T17 前 | sandbox 仅 Claimed/Partial、A3 deny、不执行模型生成代码；12 类逃逸/Verified 归 M2 | blocking，missing |
| ADR-7 | T10 前 | 批量事件幂等、event_id 派生、all-or-none、EventIdConflict；budget/context 是否走 Command | blocking，missing |
| ADR-8 | T14/T15 前 | lease 事件/命令、kernel_epoch/generation/fencing、budget unaccounted、R2 等价层；**lease 不进 state_digest** | blocking，missing |
| ADR-9 | T0/T2 前 | M1 范围：10 条池/EvalContract 归 M2；1 条真实任务+2 smoke；ApprovalGrant/Verified/daemon 不进 M1 | blocking，missing |
| ADR-10 | T2/T8 前 | CLI envelope breaking change、ErrorCode、退出码 0/1/2/3/4/5/130/143、--legacy-json、Artifact 64 MiB | blocking，missing |
| ADR-11 | T20b/T21 前 | verifier 独立性：零 workspace 依赖 clean-room，或共享 types+Python 第二实现；禁止 import core 后称独立 | blocking，missing |
| ADR-12 | T6/T20b 前 | 崩溃矩阵注册：FP-01..04、MIG 40、R2 60、R2-R 45、R5 135、M1.x-R 20 clean+20 forced；40/40 与 38/40 的替换 | blocking，missing |

- ADR-8 明确 lease 不进 `state_digest`；若要把 lease TTL/heartbeat 纳入 digest，必须 scope-change 并定义确定性策略，否则 R0 会因心跳漂移。
- ADR-4 必须在 T6 前签；否则 T6 冻结的 DDL 无法覆盖 plan-scoped step，G0 后补表只能 v3。
- ADR-12 必须在 T20b 前签；未签时 G5 只能引用 R2 60/R2-R 45，不得写“40 次崩溃”。

## 9. 里程碑与容量

| 里程碑 | 相对量级 | 内容 | 退出 |
|---|---|---|---|
| M1.0 基线/事件 v2/schema v2 | 1-2 人周 | T0-T9：baseline/tag、3 v1 golden、ADR-0/1/2/3/4/7/10/12、五轴版本、envelope/registry、双哈希、完整 v2 DDL、0001/0002、checkpoint/表单一来源、CLI envelope 骨架、FailPoint/perf harness | G0 全过；只改 core/CLI，不写 Runtime 持久代码 |
| M1.1 Kernel/Plan/Attempt/scheduler | 2-3 人周 | T10/T10b-T16a + T19a1 合同：Kernel 批量/幂等、HomeLock、Plan/Step/Attempt/Budget/Lease 类型与命令、run/plan_bound、ready_steps、CLI envelope/退出码、TokenBudget/TaskPolicy/ContextBlock/WorkspaceSpec 合同 | G1 全过；T16a/T19a1 不扩 G1 |
| M1.2 Model Gateway | 2-3 人周 | T18：binding/descriptor/provider、fixture、request/response/usage、context preflight、最多 3 次、usage 四态、cassette、预算 reserve/settle | G2 20/20 具名场景；无 fallback；provider calls=0 |
| M1.3 Tool Runtime | 2-3 人周 | T17+T19a：descriptor/registry/runtime/session、intent/receipt、幂等、result_unknown、reconcile、spawn/process group/rlimit/output spill、A0-A3、fs.read/write/search/shell.exec、supervisor+fixture | G3 全过；A2/A3 自动化不在 M1；backend 缺失关闭写/exec |
| M1.4 Context/Planner/预算 | 2-3 人周 | T16b：ContextBlock/Authority/Integrity/Taint、TokenEstimatorV1、ContextEngine::build、P0 不裁剪、预算裁剪、ContextManifest CAS、Fixture/JsonPlanner、PlanValidator（core）、BudgetBook | G4 全过；P0 0 裁剪；超预算零 snapshot |
| M1.5 Executor/Workspace/Artifact/Replay/Recovery | 2-3 人周 | T19b/T20a/T20b/T20c：executor、workspace manager、artifact、StepCheckpoint、ReplayBundle/R0/R2、Recovery、CAS put_stream | G5 全过；T16b/T19b 前置已补；崩溃矩阵按 ADR-12 |
| M1.6 真实任务/exit | 约 1 人周 | T21：1 真实任务+2 smoke、orsi-verify、CLI exec/resume/artifacts/trace、LICENSE/SOURCES.md、外部 verifier receipt | G6 全过；不建 10 条池 |
| M1.7 性能/doctor/exit review | 约 1 人周 | T22：release perf、doctor 五轴、完整退出码、A3 deny/containment/secret canary、G0-G8 证据 | G7/G8 全过；12 类逃逸/Verified 归 M2 |
| M1.x-H/R/E | 各约 2 周级 | 独立 gate；不进 M1 exit | K8/长任务/ pilot 各自判定 |

容量检查：

- M1 core 约 12-18 人周（不含 M1.x）；spike 约 9-13 人周，与实现重叠，不是简单相加。
- 3 人 × 13 周 = 39 人周，可覆盖 core + spike；2 人 × 13 周 = 26 人周，必须砍 M1.x 与部分 M1.7 性能项；1 人只保留 M1.0-M1.3。
- 硬件/CI 假设：macOS/Linux 本地文件系统，非 NFS/SMB；共享 CI 允许 release 构建与 8-10 分钟级测试；cargo 离线/vendoring 与 target 体积预算在 T0/T2 记录；性能阈值先测基线，再定绝对值。
- 不写日历日期；所有“周”是相对量级，不是承诺。

## 10. 反模式、开放问题与证据缺口

### 10.1 避免

- 先写 Runtime 持久代码再补 M1.0；v2 哈希/schema/checkpoint/registry 晚到会让所有事件族返工。
- 把 append 成功说成全链未篡改；checkpoint 模式下 checkpoint 前中段篡改 append 时不可见，必须区分 append 保证与 doctor/replay/migrate 全链保证。
- 在 v2 改造中重算旧事件或重写 v1 map；v1 函数原样冻结，3 份 golden 逐字节锁定。
- 保留 `_ => {}` 或给未知事件加静默 catch-all。
- 把 Plan/Budget/Lease/Checkpoint 同时定义在 core 与 runtime；会出现两套类型或 core→runtime 环。
- 把 PlanValidator 放 runtime 却在 core 事务内调用；TOCTOU 或循环依赖。
- core 的 chain checkpoint 与 runtime 的 StepCheckpoint 都叫 checkpoint.rs；用 chain_checkpoint.rs 与 step_checkpoint.rs。
- Runtime 直接用 store_mut/conn/append 写库；只经 Kernel::execute_batch/append_batch_guarded。
- budget/context 全走 append_event 却不定幂等；崩溃重试会重复 reservation/snapshot。
- 先做 CLI envelope/UI 再改事件 v2；envelope 必须排在 version/event v2/ErrorCode 后。
- 先接 Model 再补 Context 预算；没有 TokenBudget/TaskPolicy 不允许调用 ModelGateway。
- 先做 Tool 再补 Workspace containment；path containment 需要 workspace root/lease。
- 把 verifier 留到 M1.6 之后；M1.6 需要外部 verifier receipt，现有 replay 同源。
- 把 40/40 与 ≥38/40 当已冻结 gate；4 点未枚举，只能引用 R2 60/R2-R 45。
- 把 fixture model 通过当模型能力证据；M1.6 验收 runtime 完成度与可重放性。
- 提前 10 条池/EvalContract/ApprovalGrant/Verified sandbox/daemon；需要 scope-change。
- 把 sandbox 当安全边界或声称 Verified；M1 只 I0/I1、Claimed/Partial、A3 deny。
- result_unknown 自动重试；只能 retry=0 + reconcile。
- 照搬 DSH 的“内存先提交、异步持久化”；ORSI 权威日志必须同步持久化。
- 照搬 Codex core 的 god-crate；建议控制在约 15 个子模块。
- 把 Claude restored 源码当结构参考；它只能作行为参考。
- 用绝对性能阈值但无 baseline/硬件 digest；先测基线、release、median 5、只收紧。
- 把 M1.x 计入 M1 exit 或作 M2 替代证据。
- 把 M1.1 出口扩到 TokenBudget/WorkspaceSpec；要扩先 scope-change。
- 把 test-util raw API 留给生产构建；release 必须无 raw 符号。
- 在 G0 后补 schema v2 表；只能 v3 并重跑 G0/K2。
- 用“全拒绝/100%”但无分母；每个 gate 列 test ID 与用例数。

### 10.2 开放问题

保留 M1 规格 §9 原文编号（1-21），本报告不重新编号；以下只列索引与新增：

- 规格 §9 #1-#21 仍是权威；本报告 O1-O22 是索引，不是替代。
- 规格 §9 漏掉但必须补的 4 条：
  - M1.x-H 的版本/字段/live canary owner（§9 #8 附近）。
  - Context compaction 是否提前到 M1.5（§9 #11）。
  - WorkspaceSnapshot/restore 是否进 M1（§9 #13）。
  - sandbox backend 平台矩阵（§9 #14）。
- 规格 §9 #12（Human Step/ApprovalGrant 时机）只部分覆盖：M1 只有 TaskPolicy 与 plan 本地批准，ApprovalGrant 归 M2/M2x。
- 本报告新增：ADR-12 崩溃矩阵、ADR-4 plan-scoped、T16a preflight、T10b crate 创建、T9 failpoint feature 后置。
- 其余开放问题：payload 64/256 KiB、checkpoint 间隔 256/64、锁机制、R2 等价层、Artifact 64 MiB、registry 演进、Step Running→Ready、verifier 独立性、CLI legacy 过渡期、真实任务 repo/license、Windows unsupported。

### 10.3 证据缺口

- not-run：本报告未重跑 cargo test；M0 note 与 2026-11-05/06 复跑记录是 161 项通过，但本报告没有新的 CI 日志/硬件 digest；缺 manifest 记 NOT_RUN。
- not-found：无 baseline tag/run-manifest；packages/Cargo.toml/Cargo.lock/.cargo 自 60c7b23（2026-11-08）起 tracked，`git ls-files packages` 非空（92 个文件），但 `git tag` 为空。
- not-found：无 v1 golden/expected.json/fixtures；G0 的 3/3 逐行相等不可执行。
- not-found：无 v2 golden 哈希向量；v2 由被测实现自产会构成循环证据。
- not-found：无 ADR-0 到 ADR-12 文件。
- not-found：无 FailPoint/kill -9/MIG 注入/R2 60/R2-R 45/40 次矩阵实现。
- not-found：无性能基线；3000 p95、10k verify、R0/R2、RSS、model/tool p95 都未测。
- not-found：无 proptest/quickcheck；Cargo.lock 无 proptest。
- not-found：无 ORSI-CANON-1 实现；M1 cassette key 写 request_digest_jcs，但依赖无 JCS；M2 已冻结 ORSI-CANON-1，规范冲突未裁决。
- not-found：无 orsi-runtime/model fixture/tool fixture/supervisor/verify crate；packages 只有 4 个 crate（core/cli/adapter-fixture/eval-demo）。
- not-found：无 PlanV1/StepV1/Attempt/Workspace/Artifact/Tool/Model/Context 的 Rust 类型、表或投影。
- not-found：无真实 model provider/adapter/API key/usage/cassette。
- not-found：无 sandbox backend 实测；本机无 bwrap，macOS sandbox-exec 弃用。
- not-found：无 orsi-verify 独立实现/Python 第二实现/clean-room 复跑。
- not-found：无 1 条真实任务的 repo/base_sha/LICENSE/SOURCES.md/vendored bundle。
- not-found：无 M1.x-H 的 Claude golden/tool pairing/approval observe/adapter kill -9；参考源码是 999.0.0-restored。
- not-found：无 schema v2 在真实用户数据上的迁移/备份恢复/旧二进制并发写演练。
- not-found：无 10 条池/EvalContract/oracle/nop/统计门；这些归 M2。
- not-found：无 ApprovalGrant/PolicyDecision/SecretBroker/网络策略实现；M1 只有 TaskPolicy/本地 plan 批准。
- not-found：无人员/排期记录；规格假设 2-3 名 Rust 工程师，仓库无记录；本报告不写日期。
- not-found：无 tests/architecture.rs 或 cargo tree 机械检查；分层不变量只靠人工。
- not-found：无 Windows 证据；M1 只支持 macOS/Linux，doctor 在 Windows 返回 unsupported。
- not-found：无 R0/R2 replay receipt/first-divergence/等价判定表/license audit/size。
- correction：Codex core 文件数不要写 154；实测 core/src 约 591 个 .rs/614 个文件，session 目录 62；pi 的 running→pending 在 scheduler.ts:238-253，不是 771-815；L01/L23 行号已按当前文件校正。

## 11. 证据与出处

| 结论/事实 | 主要来源 | 等级 |
|---|---|---|
| M0 3 crate/14 模块/161 测试/8 事件/4 投影/6 required/schema v1 | `packages/orsi-core/src/lib.rs:6-19`、`schema.rs:4-59`、`store.rs:599`、`projection.rs:17-215`、`Cargo.toml:1-25` | code-confirmed |
| M0 事件 v1 形状/单域/None 省略 | `types.rs:210-281`、`event.rs:9-48` | code-confirmed |
| M0 未知事件 fail-open/`_ => {}` | `projection.rs:216,599` | code-confirmed |
| M0 迁移/版本/错误缺口 | `store.rs:382-397,629-642`、`error.rs:3-49`、`schema.rs:6-60` | code-confirmed |
| M0 append O(n)/O(n²) | `store.rs:224-242,645-681` | code-confirmed |
| M0 写路径 pub | `kernel.rs:54-60`、`store.rs:200-201,217-219` | code-confirmed |
| M1 规格 §0-§12 | `.agents/plans/2026-11-03-m1-runtime-implementation.md:12,18,39-53,104-107,118-125,143,151-188,208-222,285-303,309,355-412,435,487-495,555-575,592-596` | ORSI plan |
| M2 schema v3/ORSI-CANON-1/typed capability | `.agents/plans/2026-11-04-m2-host-eval-implementation.md:83-96,186-206,355,375` | ORSI plan |
| M3 边界 | `.agents/plans/2026-11-04-m3-rsi-loop-implementation.md:16,173` | ORSI plan |
| 崩溃矩阵 R2 60/R2-R 45/R5 135/MIG 40 | `.agents/research/2026-11-05-deterministic-fault-injection.md:20,55-68,317-360` | ORSI research |
| M0 161 项复跑 | `.agents/notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md:30`；2026-11-05/06 本地 `cargo test --workspace --offline` | doc-confirmed + 本地执行 |

- 参考项目只读；本文不引用未读的 Codex/pi 计数；locator 以当前工作树为准。

## 12. 适用边界

- 本文是实施计划，不是代码；M1 的字段、状态、阈值、任务 DAG 与估算都是候选，落地前需 ADR 与 owner 签字。
- M0 代码已 tracked（60c7b23，2026-11-08），但仍无 baseline tag/run-manifest；T0 未完成前不能把任何 golden/迁移/性能结论当可复现证据。
- 161 项测试是 M0 基线；本报告未重跑，缺 CI 日志/硬件 digest 记 NOT_RUN。
- M1 只做单 Agent 纵切、1 条真实任务 + 2 条 smoke；10 条池/EvalContract 归 M2，ApprovalGrant/Verified sandbox 归 M2x，daemon 归 M2x/M4。
- M1.x-H/R/E 独立 gate，不计入 M1 exit；M1.x-H 的 999.0.0-restored 不是官方 2.1.311，不能当 live conformance。
- 不承诺性能绝对值、Windows、NFS/SMB、Verified sandbox、12 类逃逸、跨 Agent 行为；这些需要单独 ADR/实验。
- 本文不改变 M1/M2/M3/M4 的已冻结范围；任何新增项按 M1 §1.3 写 scope-change note、owner、预算、验收、回滚。