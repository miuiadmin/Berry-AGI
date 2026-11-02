# 事件源内核与调度控制面：日志、投影、快照、调度、租约、预算、失败分类与恢复

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：只读核对三宿主与五个调度、评测参照的持久化与控制面机制，回答 ORSI Kernel 应自建什么、可借什么、什么只能作约定；本文是候选协议，不是已定决策。

## 问题

ORSI 在 2026-11-01 已扩展为「完整 Agent runtime + RSI 改进层」，[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) 的 §4、§5、§12 与 §14 给出事件日志、调度、租约、预算与恢复的职责句，但这些句子还没有可执行协议。

本轮回答一个工程问题：ORSI v1 的 Kernel 应自建哪些机制、哪些可借用参考实现、哪些只是约定而不能证明。

子问题一：事件日志、投影、快照与迁移如何定义水位、重建与中断恢复。

子问题二：调度如何定义 ready 集、优先级、依赖级联与暂停恢复；租约、心跳与 fencing 如何分工；预算、失败分类与恢复如何落到事件与账本。

去重：dispatch gate、Task/Run/Attempt 与预算层级见[多智能体编排与协作深度研究](2026-11-01-multi-agent-orchestration-deep-dive.md)；eval job store 与四态见[RSI 深度研究](2026-11-01-rsi-deep-dive.md)；SQLite 单写者与 CAS 假设见[长程记忆与上下文管理](2026-11-01-memory-context-deep-dive.md)。本文只引用这些结论，补实现机制与候选协议。

## 方法与来源

- 编排：四个并行分析视角（事件日志与迁移、调度、租约与并发、预算与失败恢复），再由一个综合作者合并，最后红队核对 locator、单位与越界映射。
- 宿主：DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored。
- 参照：Raven 0.2.6、HiRoute 0.3.1、Agno 3.1.12、RSIHub d655429、Harbor 0.25.0。
- 纪律：只读；未运行任何克隆仓库的代码、未安装依赖、未执行脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed（file:line）、doc-confirmed（README 或 docs 章节）、paper 或 benchmark、article-only、practitioner、inference；未找到实现证据时写「未找到实现证据」，不写「没有实现」。
- 统计纪律与 MDE 结论见[P0 协议深研](2026-11-01-p0-protocols.md)，本文不重复。
- 基线：ORSI 的[术语表](../GLOSSARY.md)、[范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)与架构 v1 的 §4、§5、§12、§14。
- 边界：静态阅读，不做故障注入，不测 SQLite 多进程、网络文件系统或时钟回跳；所有数字都是各实现的默认值或配置起点，不是 ORSI 的不变量。

## 结论

### Thesis

四个参照是四类事件或状态事实源，不是同一种事件日志的四种方言：DSH 是每会话 append-only 事件日志加派生投影；Codex 是每 thread 的 rollout JSONL 事实源加 SQLite 投影；Raven 是单文件可变状态、整份 atomic replace；RSIHub 用 EvaluationContractV1、run-plan 与 attempt 目录定义评测，archive.jsonl 与 actions.jsonl 是追加审计流，只有部分机制评测事件带 receipt，不是可重放的事件源。HiRoute 与 Harbor 另是 SQLite journal 加锁文件的持久化模型，不在同一比较轴。

DSH 与 Codex 都有带水位的投影：DSH 是进程内同步 fold 加检查点缓存，检查点可以落后并冷读重折；Codex 是独立持久 SQLite 投影表加 offset 与 ordinal 事务，实时投影失败只告警并让 SQLite 落后，删除投影并从 rollout 全量重放只在迁移恢复路径发生。

没有任何一个参照同时具备 hash 链、事件级幂等键、事件日志快照、迁移中断协议与保留归档。六套调度参照也没有给出可直接复用的执行租约或任务优先级：DSH 与 HiRoute 在满员时拒绝，Raven 在 semaphore 等待，Claude Code 按 readdir 返回序取第一个可 claim，Agno 由 leader 模型选择；priority 字段在调度路径中没有对应物。

因此 Kernel 必须自建：hash 链与段锚点、命令与事件级幂等、事件日志快照、快照与日志的一致性校验、保留与归档、任务级优先级与反饥饿、Step 级 Attempt、持久 dispatched 事件、pause 与 cancel 状态机、四层预算台账与 enforced_by、result_unknown 终态、多 Adapter 单写者边界。

可借的是机制与决策表，不是整段协议：DSH 的事件信封纪律、flush 屏障与投影检查点规则；Codex 的 watermark 与迁移 journal；Raven 的 ready 谓词、依赖级联与回合边界暂停；HiRoute 的准入事务、幂等取消与续跑前置条件；Agno 的 TTL/3 心跳与 attempt fence，但仅在 adapter 提供原子写时成立；RSIHub 的内容身份与 unpriced 阻断；Harbor 的 cause×retry×grade 表结构。

只能作约定、不能在参考实现中证明的是：exactly-once 外部副作用、事件重放等价、SQLite 多进程单写者在网络文件系统上的行为、心跳间隔与 TTL 的充分性、黑盒 Adapter 的活性判定；这些必须落成验收条件，不能写成不变量。

### 关键发现

**1. 四类事实源不能互相冒充；RSIHub 的审计流不是事件源。** DSH 每 Session 一个 append-only JSONL/Zstd 世代，事件是权威记录；Codex 用 rollout JSONL 存 canonical history、SQLite 存 metadata 与投影；Raven 把一个 stint 的全部状态写进单个 JSON，临时文件写完整后原子替换；RSIHub 用 contract、run-plan 与 attempt 目录定义评测，archive.jsonl 与 actions.jsonl 是追加审计流，只有机制评测事件带 receipt（DSH `session-persistence/README.md:12`；Codex `thread-store/README.md:1-30`；Raven `stint/record.py:1-16,463-470`；RSIHub `evaluation/contract.py:71-132`、`run_plan.py:9-26`、`archive.py:193-202`、`agent_driver.py:300-320`）。HiRoute 与 Harbor 是另一类持久化模型，见参考矩阵。

**2. DSH 的 append 不是持久化承诺，flush 才是；信封也没有 actor、event_id、幂等键与 hash。** SessionEvent 只有 type、seq、time、data 与可选 ignorable，seq 连续且缺口拒绝；append 解析后即可见，只有 resolved flush 才跨崩溃存活；live 事件默认 200 ms 批处理，写完整帧后 sync，失败回滚并再次 sync，崩溃只截断 torn tail（`core/session/src/types.ts:494-515`、`session-persistence/README.md:49,85-90`、`session-persistence-jsonl/src/storage.ts:36`、`src/index.ts:1411-1457`）。checkpoint-policy 在三个边界 flush：模型请求前、顶层工具体执行前、每个 `agent/pre-step` 前；checkpoint 失败 fail-closed，未完成的 Assistant 流保持 transient，中断的工具调用以 unknown outcome 恢复而不自动重试（`session-checkpoint-policy/README.md:12,48,50-52`）。

**3. DSH 的投影是进程内同步 fold，检查点有严格水位。** snapshot 返回 `{asOfSeq, values}`，asOfSeq 是所有返回值反映的最后事件 seq；状态携带事件必须携带完整后置状态；检查点顺序是取 cut、flush 日志、写缓存，缓存可以落后但绝不能超前；restore 丢弃越过端点的行，baseSeq>0 时抛错并要求从 seq 0 重折（`session-projection/README.md:36-54,58-69`、`session-projection/src/index.ts:426-436,496-520`、`session-projection-cache/src/index.ts:257-272`）。200 events 与 5000 ms 是示例配置，不是普适阈值。

**4. Codex 的实时投影落后只告警，删除并从 rollout 全量重放只在迁移恢复。** thread_history 以 offset 与 ordinal 在 BEGIN IMMEDIATE 事务推进，apply_projection 发现 offset 不匹配时报错；但实时 `materialize_to_sqlite` 失败只 warn 并让 SQLite 落后；`delete_thread` 加 `project_rollout_in_batches` 只在 `recover_published_migration` 发现投影缺失或 next_byte_offset 不等于文件长度时执行（`thread_history.rs:131-138`、`live_writer.rs:349-364`、`rollout_migration.rs:1023-1031`）。rollout 行只有 timestamp、可选 ordinal 与扁平 RolloutItem，没有 seq、prev_hash、actor 或幂等键；迁移用 `.pending` journal、staged、sync_all、投影校验、原子发布与启动重入；append 只做 userspace flush，未找到 fsync 证据（`history/src/lib.rs:215-233,369-376`、`rollout_migration.rs:1-10,700-780`、`recorder.rs:1763-1778,2107-2113`）。

**5. 迁移与审计链是两件事；hash 链只对四个代码库检索为零命中。** DSH 的格式版本为 4，catalog 要求每个版本恰有一个 codec，迁移只写最终当前世代，已提交世代不可变，未知必需事件拒读（`core/session/src/types.ts:90`、`session-format/src/catalog.ts:45-108`、`known-event-types.ts:17-80`、`session-persistence-jsonl/README.md:87,164`）。对 DSH、Codex、Raven、RSIHub 四个代码库检索 prev_hash 与 hash_chain 无命中；HiRoute、Agno、Harbor 本轮未检索。删除行为：DSH 无删除 API，Codex 直接 remove_file，RSIHub 只有部分事件带 receipt，Harbor 重试路径 rmtree（`session-persistence/README.md:153`、`delete_thread.rs:293-310`、`archive.py:193-202,309-337`、`trial/queue.py:222`）。

**6. 调度可借的是 ready 谓词与依赖级联，不是优先级或持久队列。** Raven 的 ready 为 pending、未被 carry、依赖 completed 且 verdict 落定或 NOT_EXECUTED；exception 不级联，failed 或 skipped 才级联；DSH 每 owner 最多 10 个 running 加 stopping，满员拒绝，子 Agent 池默认 8，根不占槽；HiRoute 准入是 Immediate 事务，同 task Busy、全局容量 CapacityExceeded，默认 10、最大 1000；Claude Code 按 `readdir` 返回序 claim，Agno 由 leader 模型选择（`dag_runner.py:668-675,703-760,1397-1409`、`jobs-local/README.md:53`、`subagent/README.md:53,57`、`acceptance.rs:9-137`、`useTaskListWatcher.ts:197-208`）。六套参照中未找到任务级优先级、抢占或持久 ready 队列的实现证据。

**7. v1 的 Attempt 粒度自相矛盾，状态机也缺少暂停与优先级字段。** v1 同时把 attempt 放在 Run 上，又定义独立 Attempt 对象；Task/Run/Step 没有 paused 或 cancelling，Step 与 Plan 没有 priority 或 deadline，CLI 有 resume 没有 pause（[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):68-72,83,91,201-202）。参考实现给出四种粒度：Raven 是整轮重跑计数，HiRoute 是新 Run 加 continued_from，Agno 是 Step 原地重试，RSIHub 是 attempt 目录 max+1（`stint/record.py:205-246`、`delegation_continue.rs:139-145`、`libs/agno/agno/workflow/step.py:254,1391-1402`、`process.py:201-218`）。候选是把 Attempt 定义为 Step 的一次派发，Run 只保留 generation 与 continued_from；ready 的边满足条件仍是开放问题。

**8. 写权、活性与进度是三套机制。** DSH 的 seam 只保证单实例写权；跨进程无到期 flock 是 shipped JSONL provider 的实现，不是 seam 的普遍保证（`session-persistence/README.md:150`、`session-persistence-jsonl/src/lease.ts:1-13`）。Codex 的 SQLite 只保证写事务串行，每 Session 最多一个 running task；Claude Code 只有 advisory 文件锁与远端 reattach；Raven 的 60 秒心跳、300 秒 stale 只判活，stale 只标 interrupted，不自动 resume；HiRoute 有 lease_id、daemon_epoch、launch_nonce 加 revision CAS 的写权栅栏，但没有续租；Agno 有心跳 `max(1 秒, lock_grace_seconds/3)`，`lock_grace_seconds=60` 即 20 秒，attempt fence 只在 adapter 提供 `update_run_in_session` 时可用，否则退化为无栅栏的 fresh-read 加整会话保存（`session.rs:59`、`record.py:65,71,344-373`、`persistent_journal.rs:189-200,584-591`、`os/job_queue.py:804`、`job_queue/config.py:142`、`status_persist.py:23-39,112-122`）。

**9. 执行中直接终止 turn 的数值预算只有 Codex 与 Claude Code 两处，而且都不是默认能力。** Codex 的 RolloutBudget 受 `Feature::RolloutBudget` 控制，`Stage::UnderDevelopment`、`default_enabled: false`，开启时必须配置 `limit_tokens`；Claude Code 的 `maxBudgetUsd` 只在 `--print` 或 SDK 生效（`features/src/lib.rs:1913-1918`、`config/mod.rs:2949-2976`、`rollout_budget.rs:12-100`、`QueryEngine.ts:971-1002`、`main.tsx:982`）。RSIHub 的五维会话预算与 `exhausted_reasons` 在派发或会话边界拒绝；HiRoute 的 attempt 配额、单调 deadline 与 permit 的 wall-clock 过期也在准入层拒绝；DSH 与 Raven 有上下文或压缩 token 窗口，但不产生预算耗尽事件、不阻断调度。四层与 enforced_by 在参考实现中未找到实现证据（`agent_driver.py:58-75,428-478`、`agent_launcher.py:112-113`、`decision.rs:7-17`、`delegation_continue.rs:126-128`、`domain/delegation/mod.rs:181-182`）。

**10. Harbor 的 cause×retry×grade 表可借，默认策略不可借；RSIHub 的六态与固定分母可借，missing 与 partial_floor 语义不可照抄。** Harbor 的 `RetryConfig.max_retries` 默认 0，默认不重试；开启后由 include 与 exclude 决定，默认 exclude 含 ApiUsageLimitError；UNKNOWN 默认 retry=true、grade=true，是 fail-open；`failure_cause` 与 `reward_valid` 是 Pydantic property，`model_dump_json` 只序列化字段，因此不写 result.json，这一条是 inference。RSIHub 的 score 只在 benchmark_complete 时计算，missing 直接导致 infrastructure_failed；执行路径的 partial_floor 有 0.9 与 1.0 两套默认；Agno 的 approval 声明 expired 与 cancelled，但未找到写入点（`error_policy.py:14-48,50-142`、`models/job/config.py:292-295`、`trial/queue.py:83-110,197-235,200`、`evaluation/results.py:10-16,160-239,174`、`evaluation/execution.py:195,230,253,304`、`models/trial/result.py:117-128`、`trial/trial.py:666`、`db/schemas/approval.py:14,20`）。

**11. 恢复的真相是新 attempt 加 synthetic closers，不是从 checkpoint 继续。** DSH 追加 tool/result error、open step/end 与 turn/end interrupted，没有 partial-turn resume；Raven 的 resume 是新图、attempt+1，已完成的角色写成 satisfied 依赖，checkpoint 只含文件系统状态；HiRoute 要求 prior Run 为 Succeeded 并创建 ordinal+1 的新 Run；RSIHub 与 Harbor 分别用新 attempt 全量重跑和 config 全等判据（`session-persistence/README.md:59-61,155`、`stint.py:938-1010`、`checkpoint.py:1-14`、`delegation_continue.rs:80-145`、`src/evolve/driver.py:963-990`、`job.py:290-330`）。

**12. 相同命令序列重放得到相同状态在并发调度下不成立，除非调度决策入事件日志。** Raven 的 ready 集由 first-completion 唤醒，完成顺序不可预测，这一条是 inference；Codex 的 abort 与 pending 工作重启存在潜在交错，这一条也是 inference，代码只显示 `abort_all_tasks` 后调用 `maybe_start_turn_for_pending_work`，没有失败测试证明竞态。验收必须拆成两条：同一事件序列重放得到同一投影；同一命令序列在同一调度配置下得到同一 dispatched 集合，后者要求 step/dispatched、dispatch_deferred、pause、cancel、attempt_settled 全部入事件（[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):89,98、`dag_runner.py:525-529,668-760`、`tasks/mod.rs:550-577`）。

### 内核机制矩阵

下表按九个内核机制对照参考证据、v1 现状与候选结论；「自建」表示参考实现没有可复用实现，「可借」表示有 code-confirmed 机制但需改造。

| 机制 | 参考实现的可借点与缺口 | v1 现状 | 候选结论 |
|---|---|---|---|
| 事件日志 | DSH 连续 seq、flush 屏障、三个 checkpoint 边界；Codex rollout canonical；两者都没有 hash 链、事件级幂等键与 actor | append-only，seq、prev_hash、hash；无 event_id、schema_version、命令幂等 | 自建 EventEnvelopeV0 与命令层；hash 链、段锚点、append 与 commit 两级语义自建 |
| 投影 | DSH 同步 fold、asOfSeq、检查点可落后冷读；Codex offset+ordinal 水位，实时落后只告警，迁移恢复才删除重放 | 只有「写入与投影同一 SQLite 事务」一句 | 自建投影契约；状态机、预算、租约、outbox 同步投影；搜索、UI、统计走异步 watermark 投影 |
| 快照 | DSH 只有投影快照；Raven 整份可变 JSON；Codex 的 compaction 是 log-only | 「定期快照，重放从快照 + 事件恢复」 | 自建两个对象：EventLogSnapshot 与 ProjectionCheckpoint；resume 只从事件日志快照加尾部重放，这是对 v1 §12 的替换候选 |
| 迁移 | DSH 相邻世代 codec、不可变世代、未知必需事件拒读；Codex .pending journal、staged、sync_all、投影校验、原子发布、启动重入 | §16 只把事件 schema 演进列为 ADR backlog | 自建事件类型级 schema_version 与读时 upcaster；存储迁移按 journal → staged → fsync → 重放校验 → 原子发布 → 清理执行；不支持降级 |
| 调度 | Raven 确定性 ready 谓词与级联；HiRoute 准入事务与幂等取消；DSH 与 HiRoute 满员拒绝；无优先级、无抢占、无持久 ready 队列 | 按依赖、优先级、能力与预算选择 ready step；支持暂停、恢复、取消、超时与重试 | 自建 ready 谓词、选择键、反饥饿、并发域与 deferred；ready 谓词可借 Raven；准入与取消可借 HiRoute；边满足条件待 Plan ADR |
| 租约 | DSH seam 单实例写权；Codex 无任务租约；Claude advisory 文件锁；Raven 心跳只判活；HiRoute 写权栅栏无续租；Agno 续租与 attempt fence 只在 adapter 提供原子写时成立 | 「lease + heartbeat」一句；未定义 fencing、TTL、续租责任与接管 | 自建三层：存储根独占锁、Attempt lease、Step dispatch claim；TTL/3 心跳与 attempt fence 可借 Agno；写权元组可借 HiRoute；pause 语义待 ADR |
| 预算 | Codex feature-gated 单层 token；Claude --print/SDK 的 USD；RSIHub 五维会话预算；HiRoute attempt 配额加死线；DSH/Raven 只有上下文 token 窗口 | 四层预算（step、run、task、day/round），每条记录 enforced_by；只有一句 | 采用 v1 四层，attempt 作为 run 子账；预算台账与 reserve/settle 自建；五维字段与 unpriced 阻断可借 RSIHub；不沿用多智能体深研的 attempt/job/candidate total 命名 |
| 失败分类 | Harbor cause×retry×grade 表结构与 regrade；RSIHub 六态、固定分母与证据认证；Raven 计数阶梯但 judge fail-open；Agno approval 状态不全 | 四态 PASS/FAIL/UNVERIFIED/UNSCORED 与 eval 结论已有；runtime 失败词表未定义 | 自建 owner×cause×flags 词表与 result_unknown 终态；表结构可借 Harbor；六态与固定分母可借 RSIHub；不借 fail-open 默认 |
| 恢复 | DSH synthetic closers；Raven 新 attempt 加 satisfied 依赖；HiRoute 新 Run 加 continued_from；RSIHub 新 attempt 全量重跑；Harbor 删除无 result 的 trial | 「未完成 attempt 标记 interrupted；半成品不计入；resume 从最近 checkpoint 继续」 | 自建 interrupted、result_unknown 与新 attempt 恢复语义；synthetic closers 可借 DSH；satisfied 依赖做法可借 Raven；「从 checkpoint 继续」改为事件日志快照加尾部重放候选 |
| 审计与保留 | DSH、Codex、Raven、RSIHub 未找到 hash 链；DSH 无删除 API；Codex remove_file；RSIHub 双文件追加且只有部分 receipt；Harbor 重试 rmtree | 事件链可导出为审计包 | 自建段锚点、tombstone、retention 事件与导出校验；不照搬 remove_file 或 rmtree |

### 参考实现矩阵

| 系统 | 持久化事实源 | 调度与准入 | 租约与活性 | 预算与失败 | 恢复与取舍 |
|---|---|---|---|---|---|
| DSH 0.2.1-rc.5 | 每 Session append-only JSONL/Zstd 世代加派生投影；无事件日志快照 | 进程内 job 注册表，每 owner 10 个 running 加 stopping，满员拒绝；子 Agent 默认 8，根不占槽 | seam 单实例写权；跨进程无到期 flock 只属 JSONL provider；无 heartbeat 与 fencing | 无 step/run/task 执行预算；有 compaction 与 pruner 的 token 窗口，不产生预算耗尽事件 | synthetic closers，不续跑半成品；可借事件信封、flush、三个 checkpoint 边界与投影检查点 |
| Codex 0.163.0 | rollout JSONL canonical 加 SQLite metadata 与 thread_history 投影；投影有 offset+ordinal 水位 | 每 Session 最多 1 个 running task；spawn 新任务以 Replaced 中止旧任务；无依赖与优先级 | SQLite 写事务串行；rollout writer lock 用 try_lock；无任务租约 | RolloutBudget 单层 token，feature-gated 默认关闭且必须配置 limit_tokens；无 enforced_by | 实时投影落后只告警；迁移恢复才删除重放；迁移 journal 加启动重入；append 未找到 fsync |
| Claude Code 999.0.0-restored | transcript JSONL 用 uuid 与 parentUuid 成树；任务板是独立 JSON 文件；后台任务状态在 AppState | TodoV2 三态加 blockedBy，锁内 claim，readdir 返回序选择；无 attempt、lease 或失败终态 | proper-lockfile 重试 30 次、5 到 100 ms；stall 5 秒检查、45 秒无增长只通知 | --print/SDK 的 USD 预算；后台任务无全局并发上限实现证据 | 只有 remote_agent 有 sidecar reattach；transcript 可删除、截断、丢分支 |
| Raven 0.2.6 | 每 stint 整份可变 JSON，临时文件写完整后原子替换；JOURNAL.md 只服务下一轮提示 | 确定性 ready-set；host gate 8、per-run 5、stint 2；每会话 3600 秒 30 次；满员 semaphore 等待 | 60 秒心跳、300 秒 stale；stale 只标 interrupted；同机 pid 判死 | 无 step/run/task 执行预算；有 context token budget；no-progress 与空响应计数阶梯；judge 普通节点 fail-open | resume 新图、attempt+1、satisfied 依赖；checkpoint 只是 worktree undo stack |
| HiRoute 0.3.1 | SQLite Immediate 事务加 per-run journal；next-seq 与 event_id 幂等 | 准入即事务，同 task Busy、全局容量 CapacityExceeded，拒绝不排队 | lease_id、daemon_epoch、launch_nonce 加 revision CAS；无周期续租 | attempt 配额加单调 deadline 与 permit wall-clock 过期；Unknown 由 prompt_may_have_executed 决定 | 新 Run（ordinal+1，continued_from）；Continue 只允许 prior Succeeded；no recovery replay |
| Agno 3.1.12 | 控制流原语与持久 job queue（默认 durable=False）；run 状态另存 | Steps 顺序、Parallel 无上限 gather、team 模型循环 10 轮；队列 per-session 串行 | claim 写 attempt+1，心跳 max(1 秒, 60 秒/3)=20 秒，终态三元组 CAS；STALE_ATTEMPT；fence 依赖 adapter 原子写 | Team retries 默认 0、Step max_retries 默认 3，原地重跑；approval expired 未找到写入点 | retry 或 reclaim 从原输入整轮重跑，max_attempts 默认 1 |
| RSIHub d655429 | EvaluationContractV1 的 canonical sha256、run-plan 与 attempt 目录；archive.jsonl 与 actions.jsonl 审计流 | eval run plan 的 concurrency；执行时 evaluator n_concurrent 默认 1 | 无 lease、无心跳；attempt 目录独占创建 | AgentLimits 五维预算加 exhausted_reasons；六态、固定分母、partial_floor 0.9 与 1.0 两套默认 | operator 显式新 attempt 全量重跑；missing 记 infrastructure_failed |
| Harbor 0.25.0 | job lock v3 与 trial lock v2 加 result.json；trial 目录是恢复单元 | TrialQueue 全局 semaphore（n_concurrent_trials 默认 4）加 per-agent 子池 | 无 lease、无心跳 | RetryConfig max_retries 默认 0；cause×retry×grade 表；UNKNOWN 默认 retry 与 grade | resume 要求 config 全等；retry 前 rmtree；regrade 只重跑 verifier |

### 对 ORSI v1 的候选协议

以下全部是候选，不是决定；字段名可沿用 v1，但事件信封、Attempt 粒度、暂停语义、快照对象与恢复表述需要 ADR 或决策确认。

**事件**：EventEnvelopeV0 字段：event_id、seq、aggregate_type/id/revision、type、schema_version、occurred_at/recorded_at、actor{kind,id,trust_tier}、command_id、causation_id、correlation_id、idempotency_key、payload_inline 或 payload_ref、payload_sha256、ignorable、prev_hash、hash；hash = sha256(domain_sep || prev_hash || canonical_bytes(envelope_without_hash))，payload 按实际哈希字节存储，避免 SQLite 重序列化导致哈希漂移。

**事件**：命令层带 command_id、expected_revision、idempotency_key 与 request_digest；同 key 同 digest 返回原结果，同 key 不同 digest 返回冲突；命令与事件在同一 BEGIN IMMEDIATE 事务提交；append 只保证单实例可见，commit/flush 才是持久性屏障；torn tail 截断并重写完整记录，committed-prefix corruption 拒读而不是静默修补。

**投影**：投影契约固定为纯 fold(state,event)、state_version、state_schema、as_of_seq 与 state_sha256；检查点缺失、版本不匹配、as_of_seq 超过日志末端或 state_sha256 不匹配时丢弃并从 seq 0 重折。状态机、预算、租约与 outbox 同步投影；搜索、UI、统计走异步 watermark 投影，失败只让缓存落后，不得阻塞提交；写检查点顺序固定为取 cut、flush 日志、写缓存行。

**快照**：拆成两个 schema。EventLogSnapshot 含 snapshot_id、as_of_seq、as_of_hash、created_at、schema_versions、segment_refs 与 segment_sha256；ProjectionCheckpoint 含 projection_name、as_of_seq、state_schema、state_sha256 与 state_ref。resume 只验证事件日志快照并从 as_of_seq 重放尾部，投影检查点只用于读模型，不用于恢复执行状态。这是对 v1 §12「resume 从最近 checkpoint 继续」的替换候选，需 ADR 确认。

**迁移**：按 journal → staged → fsync → 重放校验（事件数、哈希链、状态哈希）→ 原子发布 → 清理执行，启动扫描未完成 journal 并重入；未知必需事件拒读，ignorable 可跳过，已提交段不可变，不支持降级。

**调度**：ready 是由事件推导的谓词，不是持久队列：Step 满足 pending、全部依赖按边策略满足、未暂停或取消、能力可用即 ready；容量不足保持 ready 并写 dispatch_deferred，不创建 Attempt、不扣预算。边策略（完成、verdict 落定、NOT_EXECUTED、artifact 可读）、fan-in、optional edge、skipped predecessor 与 ready_seq 是否重置，仍需 Plan 契约 ADR。

**调度**：选择键用 priority_class 降序、critical_path_rank 降序、ready_seq 升序、step_id；priority_class 由 Plan 声明并受 Task 上限约束；critical_path_rank 由 Kernel 从 Plan DAG 确定性计算；ready_seq 是 Step 首次变为 ready 的事件序号，不使用 wall clock。不做抢占；每个 run 设 max_running_steps，每 K 次派发保留一个槽给全局最老 ready（K 起点 8），防饥饿；并发域按 tree、run、capability、global 固定顺序获取、逆序释放，嵌套 Task 从父 tree 配额划槽。

**租约**：三层对象：存储根独占锁（Kernel 进程持有，无到期，随进程退出释放）、Attempt lease（lease_id、holder_id（boot_id 加 pid 加 start_time）、kernel_epoch、generation、expires_at_ms、heartbeat_seq）、Step dispatch claim（短 TTL，防同一步被两个执行器领取）。续租由持有者用独立线程或独立 runtime task 发送，不能挂在模型循环或工具调用循环上；间隔候选 max(1 秒, TTL/3)，TTL 候选 90 秒；drain 或 graceful stop 时限必须严格小于 TTL。终态写入在同一 BEGIN IMMEDIATE 事务校验 (run_id, attempt_id, generation, kernel_epoch) 与 expected_revision，任一不等返回 StaleLease；迟到写入不得降级为只记审计日志。进程死亡、卡死、租约过期、结果未知拆成四个状态，只有 lease_expired 或显式 revoke 能触发接管；pause 是冻结 expires_at 还是释放 lease，仍需 ADR。

**预算**：四层（step、run 含 attempt 子账、task、day/round）乘五维（token、wall_ms、cost_microusd、concurrency_slots、rounds）台账；字段含 scope、dimension、limit、unit、window、reserved、consumed、usage_status、pricing_version、enforced_by、status。事件族含 budget_declared、budget_reserved、budget_settled、budget_released、budget_denied、budget_exhausted；派发前 reserve，成功写 dispatched，结算 settle 并释放差额；拒绝零成本。执行中耗尽先 pause_intake 再 drain，超硬上限终止并写 budget_exhausted；usage_status=unknown 时禁止把该层标记 closed，必须先对账；成本用整数 micro-USD。

**失败分类**：词表用 owner（candidate、benchmark、evaluator、infrastructure、ambiguous）乘 cause（candidate_failed、infrastructure_failed、result_unknown、cancelled、timeout、budget_exhausted、dependency_failed、policy_denied）加 flags（retryable、gradeable、post_commit）。FAIL 只由 candidate-owned 且 gradeable 的失败触发；infrastructure、unknown、cancel、infra timeout 与 missing 进 UNSCORED；dependency_failed 进 SKIPPED；post_commit 失败不得自动重试。result_unknown 提升为 Attempt 的结果终态，与 interrupted 分开：interrupted 是执行事实，result_unknown 是结果事实。副作用工具执行前先写 intent 事件与幂等键，未拿到回执不得自动重试；评测报告单列 result_unknown_count 与受影响 trial。

**恢复**：未完成 attempt 一律标 interrupted，并追加 synthetic tool/result error、open step/end、turn/end interrupted；resume 创建 attempt+1 与新 lease 与 fencing token，continued_from 指向旧 attempt，旧 attempt 不可改写。satisfied 依赖只收已结算且内容寻址的 step 输出，未结算的半成品丢弃；有新的完整 attempt 后仍按固定分母评分，只有完整证据不足才整次 UNSCORED。

**多 Adapter**：候选之一是唯一 Kernel 进程持有存储根非阻塞独占锁；SQLite journal_mode=WAL、busy_timeout 显式、写事务 BEGIN IMMEDIATE、单写连接加 N 个 WAL 读连接；Adapter 只提交命令与事件，不打开写连接；第二个 daemon 立即失败并返回 StorageOwned；恢复扫描完成前拒绝新命令。多 daemon 是否改用 per-session fencing、外部队列或服务型数据库，仍是开放问题，不是已定方案。

**多 Adapter**：Adapter 通过 JSON-RPC 心跳方法续租；不能在运行中通信的黑盒 Adapter，只能以子进程存活与输出活动作进度证据，不能作写权证据；pause 与 stop 作为候选 capability，不声明 pause 的 Adapter 把 pause 降级为 cancel 加 result_unknown 并向用户披露，协议版本、缺失能力兼容与 conformance 更新需另行定义。宿主 transcript 或 rollout 导入只能是 TraceEvent 证据或资产引用，重新分配 ORSI seq，并保留原生 id、unknown 字段与 provenance；通知走 outbox，承诺 at-least-once，接收端按 event_id 与命令幂等键去重。

**跨边界**：v1 §6.2 的 timeout_policy、missing_policy、partial_floor、reuse_policy 属于 RSI 评测契约，v1 §16 的事件 schema 演进属于 Kernel 交付物；两者不应打包进同一个 M0 决定，应分别立 RSI/schema 提案。GLOSSARY 需补 Kernel、Lease、Fencing、Attempt、Projection、Snapshot、Heartbeat、result_unknown 词条，并消除 Asset 与 Artifact 双词。

**候选验收**：以下参数是待校准起点，不是已定阈值；32 路并发、20 次 kill、K=8 等都没有功效计算，若要求统计结论，按 P0 深研的 MDE 口径另算样本量。

- E1 32 路并发提交：seq 连续、prev_hash 可校验、lost_updates=0。
- E2 在事务前中后、flush 前后、投影写前后 kill -9，重复 20 次：torn_events=0、projection_ahead=0、recovery_state_consistent。
- E3 租约接管后旧写者迟到写必须 100% 被 StaleLease 拒绝，state_regressions=0；拆成心跳继续不接管、心跳停止超过 TTL 接管且旧写者 StaleLease 两例。
- E4 pause 语义待 ADR；在冻结 expires_at 的方案下，pause 超过 2 倍 TTL 后 resume 不判 interrupted、不重复执行，并定义谁替暂停的 Run 续租。
- E5 同一命令 ID 重复提交与同 ID 不同 payload 分别得到同一 receipt 与 Conflict，副作用计数为 1。
- E6 注入 8 类失败，断言 FAIL、UNSCORED、SKIPPED 映射与退出码；EvalContract 先声明 expected_trials 与 partial_floor，分别断言 0.9 等于 floor 与 0.9 小于 floor 两例。

### 避免

- 不把任何单一参考模型的局部机制当通用事件源：Raven 的可变 JSON、RSIHub 的审计流、Claude Code 的 transcript 都不是可校验事件日志。
- 不把 append 当 durable；不把 200 ms、200 events、5000 ms、5 秒、45 秒、60 秒、300 秒等实现默认值写进 ORSI 契约，除非由自己的故障演练校准。
- 不把 lease 与 heartbeat 压成一句；不把 paused 当作可被 sweep 清理的状态；不把「不在我的 active 集合」当死亡证据。
- 不把 checkpoint 当恢复单元；不写「resume 从最近 checkpoint 继续」；不把宿主 transcript 的可删除、截断与分支丢弃当成 append-only。
- 不照搬 Harbor 的 UNKNOWN retry=true 与 grade=true、rmtree 式重试；不照搬 Agno 的 approval expired 声明与整轮重跑；不照搬 Raven 的 judge fail-open。
- 不把 missing trial 静默记 0 后只报平均分；不把 result_unknown 记成 cancelled 或 failed；不把预算耗尽混成 candidate_failed 而不报 per-layer 用量。
- 不在 SQLite 上假设多进程单写者天然成立；不把 advisory flock 当跨网络文件系统的唯一保证；不把无到期锁直接当任务租约。
- 不把四层预算、exactly-once 外部副作用或事件重放等价写成已证明能力；它们目前是候选协议与验收目标。

### 开放问题

1. seq 作用域选全局还是 per-stream；canonical 序列化选 RFC 8785 JCS、deterministic CBOR 还是自定义；occurred_at 与 recorded_at 是否进入 hash 与状态比较。
2. 事件 payload 存内联 JSON 还是内容寻址 blob；大 payload 的阈值与 payload_ref 的 GC、审计保留如何协调。
3. 哪些投影必须在命令事务内同步完成；事务时长上限多少；超时或投影失败时命令是否整体回滚。
4. 事件日志快照的粒度选全局、per-run 还是 per-aggregate；保留几个、何时删除、删除快照是否需要事件；快照缺失、损坏或低于 retention floor 时回退更早快照还是全量重放。
5. 租约粒度放在 Attempt 还是 Step；TTL 与心跳间隔的默认值；工具执行中途如何续租与强杀；存储根锁、Attempt lease、Step claim 的持有者与接管条件如何闭合。
6. 暂停是冻结 expires_at 还是释放 lease；暂停期间 wall-clock 预算是否继续消耗；谁替暂停的 Run 续租。
7. 容量不足时选择 ready 保留还是拒绝；per-session 串行与全局并发上限是多少；deferred 是否需要最大时长与背压指标。
8. result_unknown 落在 Step、Attempt 还是 Run；是否为每个副作用工具单独记录 receipt 与 idempotency key；它与 interrupted 是互斥终态还是正交标志。
9. eval lane 的保留槽比例与借用规则；trial 失败、infrastructure_failed 与 candidate_invalid 如何映射到 Kernel failure_cause。
10. 被拒命令是否写事件；写会产生拒绝风暴，不写则审计缺失；多 daemon 是否需要 per-session fencing，还是改用外部队列或服务型数据库。
11. 保留与归档协议：段大小、段锚点发布与签名、裁剪后 prev_hash 如何校验、快照如何 pinning、导出如何校验、projection 与 snapshot floor 如何定义。
12. outbox 表结构、retention、at-least-once 的重试与死信、接收端按 event_id 与命令幂等键去重的持久化位置。

### 证据缺口

- 静态阅读，无故障注入；丢事件率、重复执行率、孤儿任务率、误杀率、接管后状态回退率都没有实测基线。
- 没有任何参照实现同时具备 hash 链、事件日志快照与 exactly-once；只能证明缺失，不能证明上游其他分支没有实现。
- Codex append 路径只找到 userspace flush；tokio flush 不等于 fsync，其他层或操作系统可能在别处持久化。
- Claude Code 是 999.0.0-restored 还原构建；阈值与路径在该快照内成立，不等于某个发行版的逐行事实。
- Harbor 的 docs 与代码在 reward_valid、默认 exclude 与 grade 轴上不一致；表结构可借，默认策略不可借。
- RSIHub 的 partial_floor 有两套默认值；retry_of、source_attempts、repaired_tasks 在本快照中未找到写入点。
- 四层预算与 enforced_by 没有任何参照实现；预算字段、维度与拒绝语义是候选，未校准。
- SQLite 多进程、WAL 在网络文件系统上的行为、Windows 锁与进程信号均未实测；多 daemon 并发不在证据内。
- 长任务心跳、时钟回跳与暂停数天后的预算窗口未实测；Adapter 的 pause 与 stop 能力也未逐宿主验证。
- 事件族仍不完整：dispatch_deferred、pause、cancel、attempt_settled、step/dispatched、budget_* 只有名字或零散描述，缺 event type、payload schema、aggregate、顺序与重放规则。
- 预算账本缺可执行口径：token 的 input/output/cached/reasoning 类别与权重、wall_ms 是 active 还是 elapsed、pause 期间是否计时、concurrency_slots 与 rounds 的 reserve/release 语义、崩溃后孤儿 reserve 的对账与释放。
- 错误码映射未定义：StaleLease、Conflict、StorageOwned、BudgetDenied、ApprovalRequired 如何映射到 v1 §9 的 CLI 退出码仍需另行定义。
- 参考矩阵部分数值缺 locator 或仍需逐条核对：Raven 8/5/2 与 3600 秒 30 次、HiRoute 10/1000、Harbor 4、DSH 200 events 与 5000 ms、Agno Team retries 与 max_iterations；引用前应回到 source 补证。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| 四类事件或状态事实源并存；RSIHub 有追加审计流 | DSH `packages/session/session-persistence/README.md:12`；Codex `codex-rs/thread-store/README.md:1-30`；Raven `raven/stint/record.py:1-16,463-470`；RSIHub `src/evolve/evaluation/contract.py:71-132`、`run_plan.py:9-26`、`archive.py:193-202`、`agent_driver.py:300-320` | code-confirmed + doc-confirmed |
| DSH append 与 flush 分离、200 ms 批处理、三个 checkpoint 边界 | DSH `session-persistence/README.md:49,85-90`、`session-checkpoint-policy/README.md:12,48,50-52`、`session-persistence-jsonl/src/storage.ts:36`、`src/index.ts:1411-1457` | code-confirmed + doc-confirmed |
| DSH 投影 asOfSeq、restore floor、缓存落后不超前 | DSH `session-projection/README.md:36-54,58-69`、`session-projection/src/index.ts:426-436,496-520`、`session-projection-cache/src/index.ts:257-272` | code-confirmed + doc-confirmed |
| Codex 实时投影落后只告警；删除重放只在迁移恢复 | Codex `thread-store/src/local/thread_history.rs:131-138`、`live_writer.rs:349-364`、`rollout_migration.rs:1023-1031` | code-confirmed |
| Codex 迁移 journal、staged、sync_all、原子发布；append 未找到 fsync | Codex `rollout_migration.rs:1-10,700-780`、`rollout_migration/publish.rs:225-248`、`rollout/src/recorder.rs:1763-1778,2107-2113` | code-confirmed + 未找到实现证据 |
| DSH job 满员拒绝、子 Agent 池 8、根不占槽 | DSH `packages/jobs/jobs-local/README.md:53`、`src/index.ts:34`、`packages/subagent/subagent/README.md:53,57` | code-confirmed + doc-confirmed |
| Codex 单 running task、100 ms 宽限、Replaced 与 Interrupted | Codex `core/src/session/session.rs:59`、`core/src/tasks/mod.rs:71,272-281,550-577,930-1000` | code-confirmed |
| Claude Code 任务板三态、blockedBy、锁内 claim；stall 只通知 | Claude `src/utils/tasks.ts:69-108,443-455,541-613`、`src/hooks/useTaskListWatcher.ts:197-208`、`src/tasks/LocalShellTask/LocalShellTask.tsx:24-26,105-172` | code-confirmed |
| Raven ready 谓词、exception 不级联、60/300 秒心跳只判活 | Raven `raven/agent/subagent/dag_runner.py:525-529,668-675,703-760,1397-1409`、`raven/stint/record.py:65,71,100-133,344-373` | code-confirmed；first-completion 为 inference |
| HiRoute 准入事务、写权栅栏、幂等取消、Unknown 与 Continue 前置条件 | HiRoute `crates/local-storage/src/runtime/delegation/acceptance.rs:9-137`、`events.rs:9-37,184-214`、`crates/daemon/src/delegation/persistent_journal.rs:189-200,584-591`、`crates/daemon/src/control/runtime/delegation_continue.rs:80-145`、`crates/domain/src/delegation/progress.rs:6-15,53-72` | code-confirmed |
| Agno 心跳 20 秒、条件式 attempt fence、approval expired 未找到写入点 | Agno `libs/agno/agno/job_queue/config.py:99,105-120,142-147`、`os/job_queue.py:804`、`run/status_persist.py:23-39,112-122`、`db/schemas/approval.py:14,20` | code-confirmed |
| Codex feature-gated token 预算、Claude USD 预算、RSIHub 五维预算、HiRoute 配额与死线 | Codex `features/src/lib.rs:1913-1918`、`config/mod.rs:2949-2976`、`core/src/rollout_budget.rs:12-100`、Claude `src/QueryEngine.ts:971-1002`、`src/main.tsx:982`、RSIHub `src/evolve/agent_driver.py:58-75,428-478`、HiRoute `crates/gateway-core/src/runtime/driver/decision.rs:7-17` | code-confirmed |
| Harbor cause×retry×grade、max_retries 默认 0、UNKNOWN fail-open | Harbor `src/harbor/models/trial/error_policy.py:14-48,50-142`、`src/harbor/models/job/config.py:292-295`、`src/harbor/trial/queue.py:83-110,197-235` | code-confirmed + doc-confirmed |
| RSIHub 六态、固定分母、missing 与 partial_floor | RSIHub `src/evolve/evaluation/results.py:10-16,160-239,174`、`src/evolve/evaluation/execution.py:195,230,253,304` | code-confirmed |
| ORSI v1 的事件、调度、存储与里程碑现状 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):75,83,89-98,231-233,252-258 | ORSI 文档 |

## 适用边界

- 本文基于 3 个宿主、5 个调度与评测参照、ORSI 文档的静态阅读；未运行任何克隆仓库的代码，未做故障注入。
- 版本钉在任务所列发行版与 commit；上游后续提交可能改变行为；Claude Code 是 999.0.0-restored 还原构建。
- 「未找到实现证据」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 结论适用于本地优先、SQLite 单写者加 CAS 的 ORSI v1；多租户、云端同步、多 daemon 并发不在本轮证据范围。
- 文中协议、字段与默认值均为候选；v1 是 draft，事件 schema、Attempt 粒度、暂停语义与恢复表述仍待决策计划与 ADR 定稿。
- 各项阈值与失败率没有实测基线；E1、E2、E4 的参数是待校准起点，32 路并发、20 次 kill 与 K=8 都没有功效计算；M0 与 M1 的退出标准需要 ORSI 自己的崩溃演练与并发实验给出。