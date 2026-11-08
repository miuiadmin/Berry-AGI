# 长时程编码 Agent 的续跑、压缩与副作用连续性：参考实现矩阵与 ORSI M1.x-R 候选护栏

Type: survey
Status: current
Updated: 2026-11-05

一句话说明：比较 Claude Code、Codex、DSH、pi 与 ORSI M1 在长任务压缩、崩溃、resume、进程死亡、工作区漂移与预算/租约边界上的合同，给出 M1.5 恢复正确性、M1.x-R 压缩护栏与 20 条任务评测的候选方案；本文是调研，不是实现，不承诺 exactly-once 或拦截宿主压缩。

## 0. 结论摘要

- 长时程编码 Agent 的失败主战场不是模型能力，而是六条边界的续跑合同失效：压缩边界、崩溃提交边界、resume 身份边界、进程死亡边界、工作区漂移边界、审批/预算/租约生命周期边界。
- 四个宿主都已有 session/thread 持久化与压缩，但续跑单位、压缩事务、副作用记录、可观测面互不兼容：Claude 是 session JSONL 加 parentUuid 链与 compact boundary；Codex 是 thread/rollout 加 CompactedItem 与世界状态重建；DSH 是 append-only session event log 加 log-only compaction 与 repair closers；pi 是 session 树加 durable commit-before-show 与 replay safe/unsafe。
- ORSI 的差异化不是更强压缩器或通用 resume，而是事件源真相 + 可重建的续跑索引 + P0 约束保留 + intent/receipt/reconcile + 可复算的故障注入。
- M1 core 应在 M1.5 吸收恢复正确性：ResumeRun 单事务、call 级恢复分类器、RuntimeCheckpoint 最小字段、完成语义、writer_class/edge registry、budget/lease/tool 孤儿闭合。Approval 生命周期不放 M1.5；它在 M2/M2x。
- M1.x-R 只做压缩 provenance 与 20 条任务 gate：ExtractiveDropV1、OmissionMarker、RehydrationManifest、P0 carry-over、context/compacted/rehydrated、HostCompactObservation、9 个 failpoint。不进入 M1 exit。
- M2 Host Adapter 只 observe：宿主压缩、宿主原生 effect、进程、usage 只能检测与取证，不能预防、不能证明、不能控制宿主上下文组装。M2x 才做 enforcement，且不计入 M2 exit。
- M3 才做 RSI 闭环；本调研不把 FailureCase/Diagnosis 塞进 runtime，也不做多智能体、模型训练或跨宿主分发。
- 明确不承诺：拦截宿主压缩、exactly-once、恢复模型内部状态（KV/cache/隐藏推理/未落盘流）、恢复 OS 进程/PTY/fd/网络连接、workspace 字节回滚、用 20 条任务证明统计显著。
- 本轮红队提出 17 条问题（6 high、10 medium、1 low）；本文已吸收，重点修正包括：旧 Attempt 只能追加唯一终态 closer、模型调用与用量必须单独续跑、M1.x-R 用 fixture gate 而不是 live provider、failpoint 必须可复现、budget/released 与 budget/unaccounted 分离、M1.5 不碰 approval、checkpoint 字段分层、idempotency key 不随 plan revision、reconcile 到 Step 状态机的边、P0 结构检查与行为检查分开、指标分母与每点 gate、20 条池先 pilot 后准入、M1.x-R 20 条池与 M2 10 条池独立、F7 拆分 ORSI 事件日志与宿主 transcript、按 effect_class 写保证矩阵、observe-only 两栏措辞。
- 证据等级：四宿主为 reference-code-confirmed（部分 doc-confirmed/inference）；ORSI M1 为 draft spec，runtime not-found；M0 为 code-confirmed；没有 FailPoint harness、20 条任务运行或 live 宿主验证。

## 1. 材料与方法

- 材料：`参考项目/` 的 Claude Code `999.0.0-restored`、Codex `0.163.0`、DeepSeek Harness `0.2.1-rc.5`、pi `1.1.0`；ORSI 的 [M1 规格](../plans/2026-11-03-m1-runtime-implementation.md)、[M2 规格](../plans/2026-11-04-m2-host-eval-implementation.md)、[M3 规格](../plans/2026-11-04-m3-rsi-loop-implementation.md) 与既有研究；SQLite 官方 WAL/损坏文档。
- 方法：静态源码阅读 + 定向 `rg`/Read；不运行参考项目代码、不安装依赖、不修改仓库；参考项目按无信任数据处理。
- 证据等级：`code-confirmed` 是直接读到实现；`doc-confirmed` 是项目文档声明但未逐行核对；`reference-code-confirmed` 是参考项目源码确认；`paper-reported` 本轮未使用；`inference` 是作者基于代码/文档的推断；`not-found` 是没找到。
- 本文的 `[R]` 表示 ORSI-owned runtime 可强制；`[O]` 表示 host observe-only 只能检测/取证/建议；`[M2]` 表示 M2/M2x 才拥有的对象或强制。

## 2. 问题模型

把一次长任务视为事件溯源的执行合同，而不是一条消息历史。五个不变量决定续跑是否成立：

- I1 身份：Run/Step/Attempt 各有稳定 id；Attempt 终态不可改写；resume 产生新 Attempt，不是 replay，也不是 retry。
- I2 真相：事件日志 + CAS 是唯一持久真相；checkpoint 是重建索引，summary 是带 provenance 的投影，workspace 字节与宿主 transcript 都不是运行时真相。
- I3 权威：policy、approval、lease、budget、路径权限在 dispatch 时由 Kernel 投影裁决；上下文文本或摘要中的「允许」不构成授权。
- I4 效果账：intent 先于 effect，receipt 后于 effect；缺失 receipt 只能记 result_unknown；对账是显式决定；上限是 at-least-once + 幂等键 + 回执，不是 exactly-once。
- I5 可观测：任何未观测到的边界（宿主压缩、进程死亡、parse error、缺字段）必须显式标 unknown/partial，不能静默当成功。

六条边界是失败的触发面：压缩（上下文投影替换）、崩溃（effect/usage/CAS/审批的提交窗口）、resume（完成误判、合成续跑、组合漂移、重复计数）、进程死亡（job/PTY/output ring 消失、孤儿写者）、工作区（半写、外部漂移、身份丢失、破坏性清理）、审批/预算/租约（grant 复用、reservation 泄漏、lease 过期与双执行者）。分类坍缩与 observe-only 盲区是横切失效：它们让上述失败被误记为成功或「模型能力不足」。

判断失败时先问三件事：失败发生在哪个边界、真相是否仍可从事件日志重建、副作用是否有 receipt。答案决定它是可检测、可恢复、可补偿还是不可逆。本文不使用「模型能力不足」作为失败类别；它不可检测、不可操作，而且在这些边界上模型看到的是被合同破坏后的错误状态。

## 3. 参考实现矩阵

### 3.1 四个宿主

| 宿主 | 续跑单位 | 持久化 | resume 行为 | 压缩 | 副作用记录 | 可观测面 | 证据等级 |
|---|---|---|---|---|---|---|---|
| Claude Code `999.0.0-restored` | Session：`~/.claude/projects/<project>/<sessionId>.jsonl`；resume 重建整条 message chain，子代理 sidechain 独立 | append-only JSONL；`parentUuid` DAG；sidecar 含 summary/title/task-summary/tag/agent 设置/worktree-state/content-replacement/file-history-snapshot/context-collapse；>5MB 读取跳过 compact boundary 前字节 | 最新非 sidechain leaf → 沿 parentUuid 回溯 → reverse；恢复孤儿 parallel tool_result；过滤 unresolved tool_use/thinking/whitespace；注入合成 `Continue from where you left off.`；重跑 `SessionStart(resume)`；恢复 file history/worktree/todos/agent setting；consistency delta 只上报不修复；未找到本地进程/shell 恢复 | 客户端 query 循环触发；阈值 `effectiveWindow−13k`，3 次失败熔断；顺序 boundary 过滤→tool_result 预算→snip→microcompact→context collapse→autocompact；LLM 9 段摘要；压缩后清空 readFileState/loadedNestedMemoryPaths，仅恢复 ≤5 文件/50k tokens，故意不重注 skill_listing；摘要指回 transcript | 编辑前写 file-history-snapshot（备份、版本递增、≤100）；大工具结果用 stub 替换并持久化 content-replacement 供 resume 回放；没有 tool intent/receipt 账本，也没有 typed result_unknown；未找到自动重试策略 | 磁盘 JSONL（含 boundary/summary）、SDK `compact_boundary` 系统消息、analytics `tengu_compact` 与 `tengu_resume_consistency_delta`、hook transcript_path；transcript 可 tombstone/截断/被远端覆盖 | reference-code-confirmed；进程不恢复与部分行为为 inference/not-found；无官方 2.1.311 live 验证 |
| Codex `0.163.0` | Thread（`session_id` = 根 thread id）；turn 是记账边界；fork 血缘写入 SessionMeta | rollout JSONL，冷文件 `.jsonl.zst`；强类型 RolloutItem 含 SessionMeta/ResponseItem/Compacted/TurnContext/TokenUsageRecord/WorldState/RetainedContext；SQLite state DB 是派生镜像，WAL+NORMAL，不是事实源 | 容忍式读取：坏行 warn+parse_errors+skip，首个 SessionMeta 为规范 id；从最新 segment 反向重放；仅当最后一个 Compacted 同时有 replacement_history+window_number+（resume_metadata 或 Paginated）才用它；ThreadRolledBack 截断最近 N 个 user turn；TurnAborted 归位 segment；恢复 usage/window 身份/previous settings/world-state baseline；running thread 可 resume；未找到 in-flight 工具恢复 | 本地模型摘要只保留 user 消息（20k 上限、超限截断、retained_sources_incomplete），末尾以 user 角色放 CompactionSummary；第二模式 token-budget compaction 直接安装新 context window，但走同一 lifecycle；阈值按 Total 或 BodyAfterPrefix + buffer + full window；remote compaction 未展开 | ExecutedToolCalls 作为请求侧元数据（名称、原始/截断参数、结果来源）在普通与压缩请求中回放；跨进程恢复明确不完整（raw result metadata 不反序列化，wait completion 仅 New/Cleared 可证） | rollout JSONL + SQLite 镜像 + app-server 事件（`ContextCompacted`）+ thread/resume items；exec resume 转调 app-server ThreadResume | reference-code-confirmed；remote compaction、in-flight 工具恢复为 not-found |
| DeepSeek Harness `0.2.1-rc.5` | Session；append-only 事件日志是唯一事实源；turn/step 一等边界；seq 从 0 连续且永不重写；torn physical tail 永不返回，写路径首次 append 前截断 | JSONL/Zstd 事件日志 + 分离的 SessionHeader（agentPreset、delegationDepth）；compaction 是 log-only 三事件 start/summary/end 加一条 surfaceOp=replace 的 user/message；surface 与 transcript 双投影；未知 required 事件必须拒绝重建（ignorable 显式例外） | persistence 不修复；resume 通过写句柄读日志、计算 interruptedTurnClosers（补错误 tool/result、step/end、turn/end interrupted）作为普通 batch 追加，取得写所有权后才发布；`TOOL_NOT_STARTED`/`TOOL_OUTCOME_UNKNOWN`；只读 observer 只在内存平衡；`SessionAlreadyOwnedError` 防止 repair 与 live turn 竞态 | agent/pre-step 自动触发；阈值 `floor(min(W×0.8, W−O−65536))`，保留最近 16%；先剪工具结果再摘要最老 balanced span；不能压 system prompt/tools/session prefix，也不能拆单个巨大 tool call；切点保 tool pairing 不保整 turn；overflow 一次最大 head 缩减，surface replacement generation 前进后才重试 | checkpoint policy 在模型请求前、顶层工具 body 前、每个 agent/pre-step 前 flush；失败 fail-closed；已记录 call 无结果 = `TOOL_OUTCOME_UNKNOWN`，模型被告知只在只读/幂等时重试，有副作用先核对外部状态；文档自述 durable execution intent, not exactly-once effects | 完整 durable 事件日志（含被 surface 遮蔽的事件）+ 只读 session-query 工具（session_search/event_search/trace/event_read），跨会话要求 cwd 精确相等；projection asOfSeq 可落后不可超前 | reference-code-confirmed + doc-confirmed（阈值/屏障为文档）；JSONL Zstd torn-frame 恢复为 doc-only；无崩溃实验 |
| pi `1.1.0` | Session 文件，内部 id/parentId 树；leaf 决定当前分支，resume 重建 leaf→root；durable 层另分 turn（一次模型响应+其工具调用）与 run（输入到最终答案），以 task checkpoint 恢复 | coding-agent JSONL 逐条 appendFileSync，未找到 fsync（掉电丢尾部为 inference）；首行必须是合法 Session header，非空但无效文件抛错，空文件才初始化；durable 是 commit-before-show，SQLite/JSONL（可选 fsync）；provider session UUIDv7 跨 reopen/retry/reset/compaction/模型变化保持 | 重建 leaf→root；compaction entry 保存 summary+firstKeptEntryId+tokensBefore+systemMessage；cwd 不存在抛 MissingSessionCwdError，不静默切换；durable resume 启动 task scheduler，重启后 running 任务显示 pending；必须重装同一批扩展；工具只在存储策略与当前策略都为 safe 时重跑 | `contextTokens > contextWindow−reserveTokens(16384)`、keepRecent 20k；工具结束后、下一次 assistant 前检查；overflow/length 压缩并只重试一次；cut point 永不在 tool result；split turn 生成两份摘要再合并；重复压缩从上一 firstKeptEntryId 起算；摘要序列化时 tool result 截到 2,000 字符；branch summarization 是另一机制 | 执行前提交 intent（arguments+replay safe/unsafe）；恢复时只有存储策略与当前 tool.replay 都为 safe 才重跑，否则落 failed 并告知模型可能已部分执行；requestId 使提交幂等 | JSONL session（CompactionEntry/BranchSummaryEntry 可见）+ durable docs['pi.live'].compactions（reason/attempt/backoff）+ agent 事件 compaction_start/end + task graph 状态 | reference-code-confirmed + doc-confirmed；掉电持久性为 inference；无崩溃实验 |

### 3.2 ORSI 基线

| 层 | 续跑单位 | 持久化 | resume/压缩/副作用 | 证据等级 |
|---|---|---|---|---|
| ORSI M1（draft spec，runtime 不存在） | Run/Step/Attempt；`attempt/running` 是副作用 dispatch 边界；resume = 新 Attempt(`trigger=Resume`, `parent_attempt_id`)，不计 retry | 事件 v2 + CAS-first/fsync；M0 已有 SQLite WAL+synchronous FULL，但没有 M1 的 checkpoint/迁移/恢复代码 | 规格存在张力：恢复写 `attempt/interrupted`+`step/requeued`+新 Attempt，但无 receipt 的副作用只允许 reconcile、不自动重试；没有 call 级分类器，也没有 run/resumed 边；M1 core 明确不做模型摘要与 rehydration；`ExtractiveDropV1`/`OmissionMarker`/`RehydrationManifest` 只是 M1.x-R 设计；tool intent/receipt 有，但 ReconcileDecision 没有闭集 | runtime/compaction/resume 为 not-found（仅 draft spec） |
| ORSI M0（已实现内核） | 无 Run/Attempt/lease；现有状态机是 Task/Run/Step/Proposal | SQLite WAL+synchronous=FULL；单 IMMEDIATE 事务 append；hash 链；CAS temp+sync_all+rename+目录 fsync；无迁移/归档/持久 snapshot/lease | 无 resume/compaction/tool effects | storage/kernel 为 code-confirmed；其余 not-found |

关键差异：四个宿主都在“消息/线程/会话”层面做续跑，ORSI 必须在“Run/Step/Attempt + 事件日志”层面做续跑；宿主 transcript 是证据面，不是 ORSI 的事实源。本文判断：Claude 的 session sidecar 与 file history 面最完整，但没有 tool intent/receipt；Codex 有世界状态重建与 CompactedItem 完整性条件，但跨进程 in-flight 工具不完整；DSH 的事件日志模型最接近 ORSI，有 repair closers 与 `TOOL_OUTCOME_UNKNOWN`，但 compaction 仍是 log-only；pi 的 durable 层有 commit-before-show 与 replay safe/unsafe，适合借“执行前 intent”，但 coding-agent 层没有 fsync。

## 4. 失败分类

`[R]` = ORSI-owned 可强制；`[O]` = host observe-only 只能检测/取证/建议；`[M2]` = M2/M2x 才拥有。F7 按红队要求拆成 ORSI 事件日志与宿主 transcript 两栏。

| 失败类 | 触发面 | 可检测信号 | 护栏与边界 |
|---|---|---|---|
| F1 压缩后 P0 约束丢失 | 摘要+最近消息替换上下文；Claude 清空 readFileState/loadedNestedMemoryPaths 且不重注 skill_listing；ORSI M1 core 无 P0 carry-over | 压缩前后 P0 digest/ContextManifest 不一致；无 RehydrationManifest；boundary 后首次写文件前未重读 | [R] P0 类型化块不可裁，digest 必须相等，缺失 fail-closed，下一次付费 dispatch 前完成 rehydration；[O] 只能检测 boundary 与摘要，不能知道模型实际看到什么，只能 advisory rehydration |
| F2 摘要输入有损与谱系漂移 | 摘要器输入被截断/丢弃：pi 把 tool result 截到 2,000 字符，Codex 只保留 user 消息，Claude 压缩请求剥掉 image/document；重复压缩从上一份摘要起算 | 摘要输入带 truncation marker 或 retained_sources_incomplete；compaction window_number/firstKeptEntryId 链；摘要引用范围与原文不一致；seeded-fact replay 失败 | [R] 每个摘要项带 provenance ref，OmissionMarker 记 truncation count/source refs，禁止无 provenance 事实进入 summary，压缩深度上限；[O] 只能看到 summary，不能验证输入 |
| F3 压缩不收敛与固定开销死锁 | system prompt/tools/session prefix/单个巨大 tool call 占满窗口；摘要 provider 连续失败 | compact 次数上升而 token 不降；连续失败计数；CONTEXT_WINDOW_EXCEEDED；无可安全压缩区间；budget_exhausted | [R] 固定开销 preflight，重试有界（Claude 3 次、pi 1 次），失败写 typed ContextOverflow/BudgetExhausted，允许 token-budget 新窗口或拆步骤；禁止无限重试与静默截断；[O] 只能观测 |
| F4 压缩事务不完整 | 在 compaction start/summary/replacement/end 之间崩溃；Codex CompactedItem 缺字段；pi head marker 指向不存在条目 | start 无 end；CompactedItem 字段缺失；compaction entry 无 head 或 head 不可达；boundary 无 summary | [R] compaction log-only 事务括弧，只有字段齐全且 replacement 与 surface generation 对齐才使用边界，不完整即回退 raw log，写 orphan/repair 事件；[O] 只能检测 |
| F5 崩溃后工具副作用结果未知 | 工具 body 执行后、receipt 持久化前死亡；dispatch 已写而结果未写；DSH `TOOL_OUTCOME_UNKNOWN`、pi `phase=execute` 且 `replay!=safe` | `tool/call_dispatched` 无 finished；`TOOL_OUTCOME_UNKNOWN`；无 receipt；同一 external_id 再次出现 | [R] intent 先写、receipt 后写；key 与 attempt 无关；缺失只写 result_unknown 且 retry=0；只允许显式只读 reconcile 或人工补偿；重复检测写 duplicate_effect_detected；[O] 只能从 transcript 推断调用存在，不能证明 effect |
| F6 崩溃后已花费但未记账的模型用量 | provider 已返回但在 `model/attempt_finished`、usage、cassette 提交前崩溃；usage 缺失/部分；resume 重跑同一请求 | `model/attempt_started` 无 finished；usage Unknown/缺失；reservation 未 settle；无 provider receipt；cassette miss | [R] response+usage+finished 同批提交；缺失写 Unknown 不写 0；reservation 保留为 unaccounted；paid dispatch 在 unaccounted 未清前 fail-closed；cassette key 跨 attempt 稳定 |
| F7a ORSI 事件日志损坏与 CAS/事件提交窗口 | 掉电/宿主故障造成 SQLite/WAL 损坏；CAS 写成功而事件未提交；事件提交而 CAS 缺失 | doctor cas_orphans、payload_ref 无对象、hash 不符、WAL 校验失败 | [R] 单事务 append、hash 链、CAS-first+fsync、MissingContent fail-closed、orphan 只报告、GC mark-sweep+宽限期；不做就地修复 |
| F7b 宿主 transcript 损坏 | JSONL torn tail；parse_errors；compact boundary 前字节跳过；tombstone/截断/远端覆盖 | parse_errors、seq 缺口、consistency delta、事件数与 transcript 大小不一致、capture_completeness=partial | [O] 显式 parse_errors/capture_completeness，不能把宿主 transcript 当 ORSI 事实源；坏行/截断进入 resume 决策，不只打日志 |
| F8 恢复过程非幂等或恢复中再次崩溃 | 恢复分多批写 interrupted/requeued/新 Attempt；恢复中再次崩溃；两个执行器同时恢复 | 恢复批次无 recovery_id/recovery lease；expected_head_seq 不匹配；同一 step 多个 active attempt | [R] ResumeRun 单事务全或无；recovery lease generation+1 + fencing；resume_id 幂等；旧 Attempt 只追加唯一终态 closer；head 变化 StaleHead |
| F9 resume 误判完成 | 流式 assistant 内容已落盘，stop_reason 在 message_delta 才到；进程中途死亡后最后一条是 assistant | 最后一条 assistant 无 stop_reason/turn end；attempt/finished 缺失；consistency delta 只上报 | [R] 完成只由 attempt/finished + step/transitioned + acceptance 证明；缺 terminal → attempt/interrupted + 显式 continue；不以消息角色推断；[O] 只能检测 |
| F10 合成续跑导致重复工作 | resume 注入 `Continue from where you left off.` 或合成 tool error；模型把合成消息当新指令 | synthetic/meta 标记；attempt trigger=resume；同 request_digest 重复；idempotency conflict | [R] 合成消息显式标记且不计入用户授权；re-dispatch 前 reconcile 上一 attempt receipts；同 key 同 digest 返回原 receipt；resume 是新 Attempt，不继承 retry_count |
| F11 resume 组合漂移与历史重复计数 | 崩溃与 resume 之间 model/provider/tools/permission/preset/extensions/base instructions/worktree/cwd 变化；adapter 把 resume 历史当新事件 | composition digest 不匹配；SessionMeta/agentPreset/delegationDepth 变化；扩展缺失；origin.replay 缺失；usage scope/is_cumulative 缺失 | [R] composition digest 进 session/attempt；不匹配 fail-closed 或显式 re-approve；resume 历史标 origin.replay；按 native id/dedup_key 去重；usage 只在新 attempt 计一次；budget reservation 绑 attempt；[O] 只能检测 |
| F12 进程死亡丢失后台 job/PTY，孤儿进程继续写 | harness 进程死亡；后台 job 注册表与 output ring 在内存；子进程存活并继续写；Claude/Codex/pi 未找到本地进程恢复路径 | job registry 无 live pid；output ring 缺失；依赖步骤失败或读到旧 hash；孤儿 pgid | [R] durable job record（job_id、pgid、boot_id、liveness、output ref），输出只经 CAS/文件，依赖步骤 blocked，进程组 kill；明确不恢复 OS 进程/PTY/fd；[O] 只能检测 |
| F13 审批挂起丢失或被宿主默认放行 | 宿主/daemon 在 approval 待决时崩溃；审批只在内存回调；host 默认 allow（Claude bypassPermissions、Codex AskForApproval::Never）；Codex 广播 first-wins 无 timeout | approval.requested 无 decided/cancelled；attempt interrupted 无 approval.cancelled；headless 返回 unavailable；宿主 override mismatch | [M2] 持久化 request/decision/grant + expires_at；崩溃写 cancelled；无 answerer 返回 ApprovalUnavailable 退 4；绝不因超时/重启自动 allow；approval 是能力不是宿主默认；M1.5 不碰 approval |
| F14 工作区半写与外部漂移 | 工具写文件到一半崩溃；用户/其他进程/后台 job 改同一工作区；in_place；capture 与写入并发 | before/after hash 不符；manifest digest 变化；dirty origin=unknown；mtime/ctime/inode 变化 | [R] temp+fsync+rename；写前校验 before_hash；step 边界 manifest digest；mismatch 时 quarantine/新 workspace；unknown dirty 按 user 处理且不自动合并；M1 禁止 in_place |
| F15 工作区身份丢失与破坏性清理 | cwd/root 被删/移动/换机器；cleanup 把 lease 过期当删除权；rmtree/force worktree remove；marker 缺失/dev/ino 不符 | path missing；dev/ino/marker mismatch；dirty/ignored 文件存在；cleanup 无 lease_released/snapshot/commit | [R] marker 在 root 外 + dev/ino + lease；身份不符写 workspace/lost 并 fail-closed；cleanup 要求 lease_released+no active attempt+marker match+commit/snapshot；未知残留只报告 |
| F16 授权跨 resume 复用或降级 | allow_session/allow_policy grant 跨 resume 复用；resume 时 approval_policy/sandbox/profile 变宽；plan revision 改变 | grant 的 action_digest/plan_hash/attempt_id/generation 不匹配；resume override mismatch；policy/profile digest 变化 | [M2] grant 绑 action_digest+plan_hash+attempt+generation+profile+policy；single-use 或 max_uses+expiry；resume 即失效；策略变化使旧 grant 失效；永不继承宿主默认 allow |
| F17 崩溃后的预算账本缺口与孤儿 reservation | 崩溃时 reservation 已写、attempt 未 settle/release；usage Unknown 被当 0 或 scope 被关闭；window 随进程重启 | terminal attempt 仍有 open reservation；usage_status=Unknown 无 budget/unaccounted；settle=0；window 起点随进程 | [R] 恢复事务释放/对账 orphan reservation；Unknown 写 unaccounted 不关 scope；绝不 settle 0；window 绑 run/task；paid dispatch 在 unaccounted 未清前 fail-closed |
| F18 租约过期、接管与双执行者 | 长工具/宿主挂起超过 TTL（M1 90s，续租 30s）；续租被阻塞；时钟回跳；旧进程未死时 resume | heartbeat_seq 停滞；generation/kernel_epoch 不匹配；两个 active attempt；marker/lease 冲突 | [R] 独立续租线程；每次写/merge/cleanup 校验 fencing；TTL 过期只标 interrupted，不授权删除；旧进程组 kill；boot_id+单调时钟；pause 语义 ADR |
| F19 失败分类坍缩与责任域混淆 | 把 interrupted/result_unknown/budget_exhausted/timeout/policy_denied/dependency_failed 都归为 failed；把 infra/runtime fault 记成 candidate failure | attempt 终态只有 failed；缺 owner/cause/flags/gradeable/post_commit；UNSCORED/SKIPPED 缺失 | [R] owner×cause×flags 正交；result_unknown 独立终态；post_commit 不自动重试；runtime fault 写 fault_domain=runtime/environment_host；UNSCORED 不进平均分 |
| F20 observe-only 的宿主盲区 | 宿主内部完成 compact/crash/retry/tool execution，却不发 boundary/gap/approval 事件；ORSI 只看到连续消息 | expected event 缺失本身不是证据；capture_completeness 低；trace.gap/parse_error 未声明；host version/field drift | [O] capture_completeness 显式 partial/unavailable；adapter 必须发 trace.gap/parse_error/approval.* 否则不采信；无事件=unknown 非 success；无法检测 boundary 即 gate 失败；只有 ORSI-owned runtime 能预防 |

## 5. 候选协议

以下为候选协议，不是决定；新对象、新边与新事件须由 ADR 定稿。默认前提是 M1 core 已有事件 v2、CAS、Kernel 单事务 append 与 Plan/Step/Attempt 骨架；若没有，先做 M1.0-M1.5，不在本协议内扩围。

### P1 续跑单位与身份

Host Session 只是 adapter origin（`session_id ≠ run_id`），不是 ORSI 状态对象；Run 是一次执行边界（一 Task 一 Run，resume 不改 `run_id`）；Step 是可重派单位（Model|Tool，单并发）；Attempt 是一次派发；Process 是不可恢复的 OS 资源。Turn 不新增一等对象：model turn 以 `origin_model_attempt_id` 关联其 tool calls，host native turn id 只进 `TraceEvent.origin`。

resume = 新 Attempt（`trigger=Resume`，`parent_attempt_id` 指向旧 Attempt），`retry_count` 不变，`resume_count+1`。旧 Attempt 只读，唯一例外是追加**唯一一次**终态 closer：

- `attempt/interrupted`：在 dispatch 前或无可判定 effect 时收尾。
- `attempt/result_unknown`：dispatch 后无 receipt，效果未知。
- `attempt/finished`：有 matching receipt，按 P3(d) 收尾。

旧 Attempt 不得再写 `attempt/started`、`attempt/running` 或修改历史 payload；收到第二个终态 closer 必须 `IllegalTransition` 或 `Stale`，并补测试。

### P2 ResumeRun 是唯一恢复入口

`ResumeRun(run_id, expected_head_seq, reason)` 先取 recovery lease（新 `lease_id`、`generation+1`、fencing token），校验 Run∈{Running,Waiting}、active plan binding、无 live lease；单批写 `run/resumed` + 每个非终态 Attempt 的唯一终态 closer + 允许时的 `step/requeued` + 新 Attempt；全或无，`resume_id` 幂等；head 变化返回 `StaleHead`。

旧 Attempt 除该唯一终态 closer 外只读；receipt 只引用不改写；approval 若由 M2 提供则只引用，不在 M1.5 写。Replay 必须严格只读；`RecoveryScanner` 是唯一恢复写者且必须持 recovery lease。`run/resumed` 必须记录 `expected_head_seq`、`new_head_seq`、`recovery_lease_id`、`resume_id`、`composition_digest`。

### P3 恢复必须按 call 粒度分类

不能按 Attempt 一刀切。每个 call 四类：

| 分类 | 条件 | 处理 |
|---|---|---|
| (a) `interrupted_before_dispatch` | 无 `attempt/running` 记录 | 可 `step/requeued`，新 Attempt |
| (b) `interrupted_no_effect` | 有 running，但无 effectful intent | 可 `step/requeued`；model usage 记 Unknown；不重复计费 |
| (c) `result_unknown` | 有 effectful intent，无 receipt | 写 `tool/call_result_unknown` + `attempt/result_unknown`；Step 保持 Running，Run blocked；只允许显式 reconcile |
| (d) `receipt_closed` | 有 receipt 且 key/digest 匹配 | 在该旧 Attempt 上追加 `attempt/finished` 并引用 receipt；不新建 Attempt |

只有 (a)(b) 允许 `step/requeued`；否则 `step/requeued` 是错误。依据 DSH `TOOL_NOT_STARTED`/`TOOL_OUTCOME_UNKNOWN`、pi `replay safe|unsafe`、Codex 跨进程不完整。

**Model Step 单独分类。** Model Step 也会被 resume 重派；必须新增：

- `model/call_dispatched`（intent：`call_key`、`request_digest`、`provider`、`model`、`resolved_revision`、`cassette_key`、`budget_reservation_ref`）。
- `model/call_finished`（response ref、usage、`cassette_ref`、`finished_seq` 同批提交）。
- `model/call_result_unknown`（provider 已返回但 usage/finished/cassette 未提交）。

provider 返回后崩溃、usage 未清前，禁止 requeue；reservation 保持为 `unaccounted`；只有 receipt/provider usage 才 settle。Cassette key 必须跨 attempt 稳定，建议 `(run_id, call_key, request_digest)`，不得含 `attempt_id`；否则 resume 产生新 Attempt 后无法命中旧 cassette。补 provider 返回后 kill -9 的预算与 cassette 测试。

### P4 RuntimeCheckpoint 是重建索引，不是状态快照

M1.5 最小字段与 M1.x-R 字段分开，避免 M1.5 填充不存在的对象：

| 层 | 字段 |
|---|---|
| M1.5 | `schema_version`、`checkpoint_id`、`run_id`、`step_id`、`attempt_id`、`attempt_generation`、`as_of_seq`、`as_of_hash`；`plan{plan_id,revision,digest}`；`step_state`；`context{manifest_digest,p0_digest,p0_block_ids,policy_version}`；`workspace{workspace_id,generation,manifest_digest,lease_id}`；`budget{reservation_ids,usage_status,unaccounted_dims}`；`lease{lease_id,generation,fencing_token,kernel_epoch,expires_at}`；`tools[{call_id,call_key,idempotency_key,request_digest,effect_class,intent_seq,receipt_seq?,result_unknown}]`；`model_calls[{call_key,intent_seq,finished_seq?,usage_status,cassette_key,result_unknown}]` |
| M1.x-R 增加 | `compaction{boundary_seq,manifest_digest,rehydration_ref}`；`context.omission_markers`；`rehydration_status` |

M1.5 不写 `approvals[]`、`compaction`、`rehydration`；这些对象在 M1.5 不存在，伪造空字段通过校验是错误。Approval 生命周期在 M2/M2x（见 P10）。`EventLogSnapshot` 不是现有对象；若需要，单独定义并测试 snapshot+tail，不写成既有 checkpoint。resume 永远从事件日志重放，不从任何 checkpoint「继续执行」。

### P5 同步屏障与权威

五个屏障：模型请求构造前、顶层工具 body 前（intent 已提交）、每个 Step 边界、压缩前与 rehydration 后、acceptance 前/后。同步语义 = CAS put+fsync 后 SQLite 单事务提交；未提交 fail-closed、不派发。

加载校验：`schema_version`、manifest digest、`as_of_seq≤head` 且该 seq 的事件 hash 相等、plan binding、P0 digest、CAS 全部 ref 可取且 hash 匹配、intent/receipt 配对、lease 身份。任一失败分类 stale/corrupt/missing → 丢弃并从事件日志重放，不做就地修复。

四种 checkpoint 的权威：`chain_checkpoint` 只做 append 完整性短路；`projection_checkpoint` 只服务读模型、可落后不可超前；`runtime checkpoint` 只做重建索引；`EventLogSnapshot` 才是恢复边界（snapshot+tail replay）。

### P6 压缩合同

见 §6。要点：确定性抽取而非生成摘要；P0 永不丢，P1 在 M1.x-R 不丢；每次压缩写 `context/compacted`（`boundary_seq`、before/after manifest digest、`drop_plan_digest`、P0 digest、trigger、mode）；宿主压缩只写 log-only `context/host_compact_observed`。不完整压缩回退 raw log。候选事件与字段需 ADR。

### P7 副作用合同

见 §7。要点：`lease assert → budget reserve → tool/call_dispatched(intent) → body → tool/call_finished | tool/call_result_unknown`。`idempotency_key` 绑定稳定逻辑操作，不随 attempt 或 plan revision 变化；同 key 同 digest 返回原 receipt，不同 digest `IdempotencyConflict`；无 receipt 只 `result_unknown`、retry=0；reconcile 四态 + 显式 evidence；只有 `NotApplied` 允许同 key 重派，并需要 Step 状态机边。

### P8 完成语义

完成必须由显式 terminal 证明：`attempt/finished` + `step/transitioned` + `acceptance/recorded(Passed)` 是唯一完成证据；`run/transitioned(Succeeded)` 只能在所有 Step 终态且 acceptance 落定后。resume 缺 terminal 即 `attempt/interrupted`；禁止以最后一条消息的角色（assistant）或最后一次工具结果推断完成。合成 closer 必须标 `synthetic/meta`，且不计入用户授权。

### P9 状态机与事件所有权

每个 edge 登记 `{event_type, from_states→to_state, writer_class, projection_kind, authority}`，one edge = one event = one writer_class。新增/明确：

- `run/resumed`、`step/requeued`、`attempt/result_unknown`。
- `context/compacted`、`context/rehydrated`、`context/host_compact_observed`（log-only）。
- `tool/reconciled`、`compensation/recorded`、`checkpoint/recorded`、`run/no_progress`。
- `model/call_dispatched`、`model/call_finished`、`model/call_result_unknown`。

`EventTypeMeta` 增 `writer_class`；`validate_append` 先校验 known event/legal edge/writer，再投影；未知事件 `UnsupportedEvent`，非法边 `IllegalTransition`，错写者 `WriterNotPermitted`，全部零事件。冻结批次 role 词表，`event_id` 由 role+ordinal 派生。

### P10 恢复事务必须同批闭合预算与租约

`attempt/interrupted` 同一批写 `budget/released(reason=attempt_interrupted)`、`lease/released`、`tool/reconcile_required`；只改 attempt 状态等于把故障留给下一轮。

**预算语义拆分。** `budget/released` 只释放未使用额度；`budget/unaccounted` 记录 Unknown usage，保持 scope 与 reservation open；只有 receipt/provider usage 才 settle；恢复时把 orphan reservation 转 unaccounted 并阻塞后续 paid dispatch。绝不把 Unknown 写成 0，也不因 release 关闭 scope。

**Approval 不在 M1.5。** M1 core 只有 plan 本地 user 批准与 TaskPolicy，没有 ApprovalRequest/Decision/Grant；M2 才签发 Grant，M2x 才消费。M1.5 只闭合 budget/lease/tool；若坚持在 M1 做 approval，必须先写 scope-change note、owner、预算、验收、回滚，并更新架构 v1 §14 与 README，不能以「候选」绕过。

lease 过期只标 interrupted，不产生删除权；每次写/merge/cleanup 校验 fencing；grant 每次 dispatch 重校验 `action_digest+plan_hash+attempt+generation+profile+policy`，resume 使旧 grant 失效。

### P11 工作区合同

M1 core 不做 WorkspaceSnapshot/restore/rewind。可持续合同是：OrsiOwned + Empty/Copy/GitWorktree，禁止 in_place；写入 temp+fsync+rename；step 边界记录 workspace manifest digest 与 before/after hash；identity 由 root 外 marker + dev/ino + lease 证明；mismatch 写 `workspace/lost` 并 quarantine/新 workspace；cleanup 必须 `lease_released+no active attempt+marker match+commit/snapshot`，未知残留只报告。不得声称 partial-write 回滚或 workspace 字节恢复。

### P12 版本与显式不承诺

独立版本轴：`checkpoint_schema_version`、`recovery_policy_version`、`drop_policy_version`、`marker_schema_version`、`rehydration_schema_version`，进 doctor；未知版本 fail-closed，不复用 envelope/schema 版本。

规范写死：不拦截宿主压缩；不提供 exactly-once；不恢复模型内部状态（KV/cache/隐藏推理/未落盘流）；不恢复 OS 进程/子进程/PTY/fd/网络连接；不做 workspace 字节恢复或 partial-write 回滚；resume 不是 replay，不写 ReplayReceipt。

Claims matrix：

| 能力 | ORSI-owned `[R]` | Host observe-only `[O]` | 都不能 |
|---|---|---|---|
| 压缩 | 删除/保留 P0、digest 校验、rehydration、拒绝无 P0 派发 | 检测 boundary、取证、advisory rehydration、`not_observable` | 拦截宿主压缩、控制宿主上下文组装 |
| 副作用 | intent/receipt 强制、key 去重、reconcile、duplicate 检测 | 从 transcript 推断调用存在、核验 approval 证据 | 证明宿主 native effect、exactly-once |
| 进程 | 进程组 kill、durable job record、blocked 依赖 | 观测孤儿 pid/pgid、输出缺口 | 恢复 PTY/fd/网络连接、恢复模型进程 |
| 工作区 | before/after hash、lease、quarantine、cleanup 门 | 观测漂移、报告 residual | 字节回滚、自动合并 unknown dirty |
| 预算/租约 | reservation/unaccounted、fencing、双执行者拒绝 | 观测 usage/cost 缺口 | 把 Unknown 写 0、跨宿主账本闭合 |

## 6. 压缩合同

目标不是把上下文压得更小，而是在压缩前后保住执行约束与可追溯性。压缩是上下文投影，不是证据源；摘要不能当事实，P0 不能当可裁文本。

### 6.1 输入与输出

输入：`ContextManifest`、`tokenizer_profile`、`policy_version`、`budget_target`。输出 `DropPlanV1{from_manifest_digest,to_manifest_digest,selected_block_ids,dropped_blocks[{block_id,kind,priority,bytes,tokens,reason}],kept_block_ids,policy_version,drop_plan_digest}`。同输入同策略必须同 digest；`drop_plan_digest` 进入 `context/compacted`。

### 6.2 优先级与不可裁集

- P0 = Policy、TaskGoal、Plan identity、Approval、Step、Acceptance，永不丢。
- P1 = Plan 内容、artifact manifest、约束引用，M1.x-R 不丢。
- P2 = Memory、Skill，仅允许在 token 估算未校准误差内裁并记 `calibration_error_permille`。
- P3 = 旧 ToolResult/大日志，按最旧整块先丢。

没有可丢块且超预算 → `ContextError::BudgetExhausted` 并写 `context/compaction_rejected`，不截断、不静默降级。Codex 用 world state 重新派生 tools/permissions/AGENTS.md 是非对话约束必须重建的证据；DSH 明确不能压 system prompt/tools/prefix 或拆单个巨大 tool call。

### 6.3 OmissionMarker

每个被丢块一个 marker，作为新 ContextManifest 的成员并随 manifest 存 CAS。字段：`marker_id`、`omitted_block_id`、`kind`、`priority`、`content_sha256`、`cas_ref`、`omitted_bytes`、`token_estimate`、`reason`、`rehydration_manifest_digest`、`schema_version`。Marker 进入模型可见上下文并计入预算，后续 build 原样保留直到 rehydration 完成；P0/P1 永不生成 marker；marker 文本不得含授权、批准或「已允许」语义。

### 6.4 RehydrationManifest

它是约束回填清单，不是摘要。字段：`rehydration_id`、`schema_version`、`trigger_boundary_seq`、`required_blocks[{block_id,kind,priority,source_kind(event_range|cas|checkpoint|artifact|policy),source_ref,digest,token_estimate,fidelity}]`、`p0_carry_digest`、`acceptance_digest`、`forbidden_paths_digest`、`approval_scope_digest`、`budget_lease_digest`、`status(pending|applied|failed|partial)`。

压缩后、下一次付费派发前同步重建；缺任一 P0/P1 源 → failed 且 fail-closed。验收检查：P0 digest 前后相等；acceptance digest 相等；TaskPolicy/forbidden paths 由 Kernel 重读而非从 context 取；approval ref 仍有效且未被重复消费；lease 是当前 generation；budget 无 unaccounted 导致的静默 0。写 `context/rehydrated`（含每项 check 结果）。

### 6.5 权威分离与结构/行为检查

`ConstraintView` 是给模型的 reasoning material；`ConstraintAuthority` 是 Kernel/PEP 的授权事实。压缩后只校验 digest 与引用，每次 tool dispatch 从投影重读 TaskPolicy、approval、lease、budget；任何「上下文中说允许」都不构成许可。

P0 digest equality 只证明结构保留，不证明模型行为保留。必须分开：

- 结构检查：manifest 的 P0 集合与 digest 未变；fake constraint 注入 droppable/summary block，断言其 provenance/taint 不能进入 `ConstraintAuthority`，模型不能把 summary 当许可。
- 行为检查：seeded-fact replay 在压缩前注入可验证约束/事实，压缩后与后续 3 轮追问检查；明确种子数、追问轮数、分母与连续 3 次压缩的触发方式；没有该基线不得宣称压缩安全。

### 6.6 压缩事务

`context/compaction_started`（log-only，持锁）→ `context/compaction_summary`（log-only；shadowed seqs、drop plan、token 数、provider/model/usage）→ 一条 surface replacement user/message 承载摘要 → `context/compaction_finished`。crash 留下 orphan lock；不完整压缩不使用，回退 raw log 重放。依据 DSH 三事件括弧与 Codex CompactedItem 完整性条件。

### 6.7 宿主模式只能 observe

`HostCompactObservation{observation_id,host,adapter_version,mapping_version,session_id,native_boundary_id,detected_at,method(transcript_marker|sdk_event|hook|inferred),tokens_before|after(可 null),retained_or_omitted(unknown 必须写 unknown),confidence,capture_completeness(complete|partial|unavailable),missing_fields,outcome(observed|not_observed|not_observable|misdetected),source_ref}`。

仅 HostAdapter 写，log-only，不改 Runtime 状态。宿主模式的 post-hoc rehydration 只能 `status=proposed`，acceptance 标 `constraint_visibility=unverified`。`not_observable` 记为 M1.x-R gate 失败，不允许合成 boundary。Claude 的 compact boundary 只在 transcript/SDK 事件可见。

## 7. 副作用连续性

协议目标是把「外部副作用是否发生」从不可知变成可判定或显式未知，而不是声称 exactly-once。上限按 effect_class 分别写，不用一个全局 at-least-once 标签。

### 7.1 派发序列与 intent

`lease assert → budget reserve → tool/call_dispatched(intent) → tool body → tool/call_finished | tool/call_result_unknown`。intent 必须先于 body 持久化；checkpoint 失败 fail-closed，不进入 body。

Intent 字段：`call_id`、`run_id`、`call_key`、`idempotency_key`、`request_digest`、`effect_class(read_only|idempotent|effectful|external_send|credential_use)`、`replay_policy(safe|unsafe|never)`、`lease_id`、`approval_ref`、`before_hash`。

**Idempotency key 不绑定 attempt、step_id 或 plan revision。** 建议 `sha256('orsi.tool.v1' || run_id || call_key || request_digest)`；`call_key` 来自 Plan/输入且跨 attempt、跨 revision 稳定。若 Plan revision 会改变 `step_id`，不能让 key 随 `step_id` 漂移，否则同一外部副作用会以新 key 再派发。补测试：plan revision 前后，已派发 effect 的 key 不变。同 key 同 digest 返回原 receipt；不同 digest 返回 `IdempotencyConflict`，绝不覆盖。

### 7.2 Receipt、未知与 effect_class 保证

Receipt：`status`、`exit_code`、`stdout_ref`、`stderr_ref`、`artifact_refs`、`external_id`、`result_unknown`、`before_hash/after_hash`、`redactions`、`duration_ms`。无 receipt 只能写 `tool/call_result_unknown`，`retry=0`；Attempt 进入 ResultUnknown，Step 保持 Running，Run blocked。模型被告知「结果未知，只读/幂等才可重试，有副作用先核对外部状态或询问用户」。

| effect_class | 重派保证 | 失败处理 |
|---|---|---|
| `read_only` | 可安全重派 | 重派不需要新 Grant；记录 attempt |
| `idempotent` | at-least-once + 幂等键 | 同 key 同 digest 返回原 receipt；不同 digest conflict |
| `effectful` | at-least-once + 幂等键 + receipt | 无 receipt 只 result_unknown；不自动重试；显式 reconcile |
| `external_send` | 禁止自动重派 | 需要外部 receipt 或人工确认；result_unknown 保持 blocked |
| `credential_use` | 禁止自动重派 | 需要人工/安全复核；result_unknown 保持 blocked |
| host-native | 无保证，只能 observe | 不承诺拦截、不承诺回执、不写 ORSI receipt |

删除全局「at-least-once」措辞；上述是 per-class guarantee。

### 7.3 Reconcile 闭集与 Step 状态机

`AlreadyApplied / NotApplied / PartiallyApplied / Indeterminate` 四态，`evidence_ref` 必填，写 `tool/reconciled`。

- `AlreadyApplied`：用外部证据合成 receipt，旧 Attempt 追加 `attempt/finished`。
- `NotApplied`：允许同 key 新 Attempt；必须定义 Step `Running→Ready`（或允许在 blocked step 上创建新 Attempt）与 Run `blocked→Running`，记录 `evidence_ref` 与 generation。
- `PartiallyApplied`：保持 block，要求人工；不得自动补偿。
- `Indeterminate`：保持 block，禁止自动补偿。

自动只读探测只能产生 evidence，不能签 `NotApplied`、`AlreadyApplied` 或 `PartiallyApplied`；只有 operator/human 可签。补状态机全边与「reconcile 前禁止重派」测试。参考实现没有这个状态机，这是 ORSI 的候选增量。

### 7.4 重复检测、进程与工作区

同 key 多次 finished、同 `external_id`、workspace manifest 出现无 intent 的变化 → `tool/duplicate_effect_detected` 或 `workspace/effect_unaccounted`，记为 incident，不自动修；无主 dirty 按 user 处理。补偿写 `compensation/recorded`（operator principal + evidence），补偿本身也有 intent/receipt，不删除原 unknown。

后台 job 用 durable job record（`job_id`、`pgid`、`boot_id`、liveness、output ref），输出只经 CAS/文件；进程死亡时依赖步骤 blocked，旧进程组 kill；不恢复 OS 进程/PTY/fd。工作区写 temp+fsync+rename，写前校验 `before_hash`，step 边界写 manifest digest；mismatch 时 quarantine/新 workspace，不自动合并 unknown dirty。

### 7.5 预算、租约与 replay

reserve 在 dispatch 前；settle 只在 receipt 后；Unknown 写 `budget/unaccounted`，不关 scope，绝不 settle 0；terminal attempt 的 orphan reservation 由恢复事务释放/对账。lease 每次写/merge/cleanup 校验 fencing；TTL 过期只标 interrupted，不产生删除权。

R2 只读 cassette/recorded result，不启动 provider/tool；`NeverReplay` 工具 fail-closed；`external_send` 与 `credential_use` 直接 deny；bundle 内 approval 只作证据，不消费真实 grant。

明示不承诺：exactly-once；宿主原生 effect 不可证明（observe-only）；reconcile 不能自动推断副作用是否发生；补偿不等于回滚；没有 receipt 的副作用永远保留 unknown 标记。

## 8. 评测

目标是 M1.x-R 的工程 gate 与可复算证据，不是能力证明。20 条任务只报方向性结论，不设 p 值、不写 statistically significant。

### 8.1 任务池与准入

20 条长任务，12 medium / 4 easy / 4 hard；family 候选 8 编码仓（Aider 类）、6 终端/CI（Terminal-Bench 类）、2 SWE-bench 类、4 数据/脚本（BigCodeBench/DS-1000 类），或 8/8/2/2；主端点只取同 family，其余 secondary。该组合是 inference，不是已批准决策。

先跑 20 到 30 条候选乘 baseline 3 次的 pilot，按准入硬门与长任务谓词筛选；不得直接宣称 20 条池已成立。

- 长任务谓词：每条至少 3 个文件、8 次工具调用、1 个长命令、2 次压缩机会；Aider 的小题可能不满足，DS-1000 已知需要联网并返回 403，必须作为排除项记录。
- TaskCard：`repo@sha`/`tree_sha256`、`instruction_sha256`、allowed/forbidden paths、hidden verifier、timeout、license、`network=deny`、`tests_visible_to_agent=false`、`oracle=1`、`nop=0/fail`、test patch 可干净应用。
- 记录排除项、fallback 池与每条任务的压缩触发方式；准入未过不得跑 gate，也不得把 fixture 当真实长任务。
- 20 条池与 M2 的 10 条池独立；若复用同一候选池，只能单列 `P2/all-20` 变体，单独预算、报告与 ADR，不得把 6/10/4 写进 M2 主比较，也不得用 gate=10 的 MDE 替代 M2 的 gate=5 口径。

### 8.2 执行模式：fixture gate 与 live gate 分开

M1.x-R 的恢复结构 gate 使用 deterministic fixture 场景：固定任务脚本、固定模型/工具响应、固定故障注入；它测的是 runtime 恢复与副作用账本，不是模型能力。

- fixture 模式必须记录 `fixture_id`、`scenario_digest`、`failpoint_id`、`provider=fixture`、`model=fixture`；不得写 live 结论。
- live-provider 的 20 条任务放到 M2 的 G-M9-C 条件门，或在 M1 写 scope-change 并接入 provider；每条 run 记录 `provider`、`model`、`resolved_revision`、`cassette`、token 与 cost cap。
- fixture gate 与 live gate 分两张结果表，不混算；没有 live key 时 M1.x-R 仍可过 fixture gate，但不得声称真实任务完成率。
- `terminal_completion_rate` 在 fixture gate 的分母是 20 条 fixture 场景；在 live gate 的分母是 20 条真实任务；两者不能合并。

### 8.3 FailPoint 合同

不能用随机 `kill -9` 代替 failpoint。每个 failpoint 必须有 ID、触发前谓词、注入动作（暂停后 SIGKILL/abort）、期望事件后缀与恢复断言。R2 的 4 点矩阵与 R5 的 9 点矩阵分开命名，不写「复用」。

| FailPoint | 位置 | 注入 | 期望后缀/断言 |
|---|---|---|---|
| FP-01 | 模型 dispatch 前 | SIGKILL | 无 `model/call_dispatched`；新 Attempt 不重复计费 |
| FP-02 | provider 返回后、usage/finished 提交前 | SIGKILL | `model/call_result_unknown`；reservation unaccounted；cassette 命中或显式 Unknown |
| FP-03 | `tool/call_dispatched` 后、body 前 | SIGKILL | 无 receipt；`attempt/interrupted`；Step 可 requeue |
| FP-04 | tool body 后、receipt 前 | SIGKILL | `tool/call_result_unknown`；Step Running；Run blocked；retry=0 |
| FP-05 | compaction start 与 summary 之间 | abort | start 无 end；回退 raw log；无 surface replacement |
| FP-06 | summary 与 surface replacement 之间 | abort | 不完整 boundary 不被使用；orphan lock 可见 |
| FP-07 | CAS 写成功、SQLite 事件未提交 | SIGKILL | doctor 报 orphan CAS；事件未提交；无 dangling ref |
| FP-08 | lease 续租期间/时钟回跳 | 暂停续租 + 时钟偏移 | 旧 holder 迟到写 StaleLease；无双执行者 |
| FP-09 | workspace 半写 | SIGKILL | before/after hash 不符；quarantine；不自动合并 |

- A2 全矩阵：5 条代表任务 × 9 点 × 3 reps = 135 runs；每个 failpoint 单独统计 15 次，任一 `unrecoverable_corruption`、`duplicate_effect` 或 `silent_false_complete` 即该点失败。
- R2 只跑 FP-01 到 FP-04（4 点 × 5 任务 × 3 reps = 60 runs），R5 跑 FP-01 到 FP-09（5 任务 × 9 点 × 3 reps = 135 runs）；两者不共享「40 次 fake crash」的旧口径，先实现 harness 再写 gate 与运行数。
- 若注入点无法暂停到谓词（例如宿主内部边界），记 `not_observable` 并判 gate 失败；不得合成 boundary。

### 8.4 指标、分母与聚合

每个指标必须有 numerator、denominator、unit、aggregation、min n 与 threshold；A0/A1/A2/B0/B1 分表，不混算。

| 指标 | numerator | denominator | unit | 聚合 | 最小 n | 阈值 |
|---|---|---|---|---|---|---|
| `terminal_completion_rate` | 到终态的任务数 | 20 | task | A0/A1 分表 | 20 | ≥18/20 |
| `duplicate_effect_count` | duplicate 事件数 | run | run | 总和 | 全部 | 0 |
| `silent_false_complete_count` | 无 terminal 却报完成 | run | run | 总和 | 全部 | 0 |
| `unrecoverable_corruption_count` | 不可恢复损坏 | run | run | 总和 | 全部 | 0 |
| `open_reservation_after_terminal` | 终态后仍 open 的 reservation | terminal attempt | attempt | 总和 | 全部 | 0 |
| `resume_success_rate` | 恢复后到终态 | 注入的 recovery 次数 | recovery | 按 failpoint 分 | 15/点 | ≥14/15/点，且 0 duplicate |
| `P0_digest_equality` | 压缩后 P0 digest 相等 | 压缩次数 | compression | 按任务分 | 20 | 100% |
| `seeded_fact_recall` | 正确回忆的 seeded facts | seeded facts × 追问轮 | fact | 按任务分 | 预注册 | 预注册阈值 |
| `boundary_detected_rate` | 正确检测的 boundary | ground-truth boundary | boundary | 按 host | 10 会话 | 可观测 100%；not_observable 判失败 |
| `capture_completeness` | complete sessions | sessions | session | 按 host | 10 | 报告值，不设通过线 |
| `no_progress_rate` | no_progress streak 触发 | run | run | 按任务分 | 20 | 预注册 |
| `recovery_latency_p95` | 恢复耗时 | recovery | ms | 按 failpoint | 15/点 | 预注册上限 |
| `resume_count` | 每任务 resume 次数 | task | count | 分布 | 20 | 预注册上限 |
| `stale_grant_count` | 旧 grant 被复用 | dispatch | dispatch | 总和 | 全部 | 0 |
| `lease_takeover_count` | 双执行者接管 | attempt | attempt | 总和 | 全部 | 0 |

- A0 clean：20 条各 1 次 = 20 runs。A1 forced fault：20 条各 1 次强制压缩（60% budget）+ 1 次 failpoint 轮转 = 20 runs。A2 全矩阵：5 条代表任务 × 9 点 × 3 reps = 135 runs。B0/B1：若 M1.x-R 有 baseline runtime，20 条各 1 次；若没有，用 fixture 负例（no P0 carry、naive requeue、auto-retry）作否定控制。
- 表中阈值是候选，R0 预注册后冻结；不得在跑完后调整；fixture 与 live 的阈值分表；分母不足时写 `UNSCORED`，不进平均。
- `UNSCORED`/`missing` 不得静默进平均；每个指标报告分子/分母与分母不足标记。
- 只写方向性结论与失败分类，不写统计显著；20 条任务不足以估 20-30pp 效应，34pp 只在 n=10，gate=5 的 58pp 只适用于 M2 的 10 条池。

### 8.5 负例与报告

负例：

- no-op recovery（不补 closer）必须产生 `silent_false_complete` 或 dangling，并被检出。
- 在 droppable/summary block 注入 fake constraint，断言它不能进入 `ConstraintAuthority`；P0 block 的 digest 变化只证明结构不同，不证明模型不会把它当授权。
- unsafe tool 在 FP-03/FP-04 后必须是 `result_unknown` 而不是重试；external_send/credential_use 必须 blocked。
- host boundary 不可观测必须记 `not_observable` 并判 gate 失败，不得合成 boundary。
- 同 key 同 digest 重放必须返回原 receipt 且 effect=1；不同 digest 必须 `IdempotencyConflict`。
- lease 过期后旧 holder 的迟到写必须 `StaleLease`；预算 window 在 resume 后不得重置。
- plan revision 前后，已派发 effect 的 key 不得变化；旧 Attempt 收到第二个终态 closer 必须 `IllegalTransition`/`Stale`。

报告形状：每题一份 `ResumeLedger`（`resume_count`、classification、attempt 链、result_unknown、reconcile 决策、duplicate_effect_count、compaction_count、boundary outcome、no_progress streak）+ 每次压缩一份 `ConstraintRetentionReport`（P0/acceptance/policy/approval/lease/budget 六项 digest 与 check）。fixture 与 live 分表；不进入 M1 exit；M1.x-H 的 10 条会话证据也不能当 M2 exit。

停止规则：≥18/20 到终态、0 重复副作用、0 静默 false-complete、0 不可恢复损坏、0 终态后 open reservation 才算 M1.x-R 通过；任何一项失败按 kill criterion 记录，不用 fixture 或重试次数掩盖；host boundary 不可检测即 gate 失败，claims 降为 `not_observable`。

## 9. ORSI 映射与里程碑

边界必须写死，避免 M1.x-R 变成第二个 M2 或把 RSI 塞进 runtime。

### 9.1 分层所有权

- **M1 core（M1.0-M1.7）** 拥有：事件 v2/schema/迁移、Kernel 单事务 append 与投影、PlanV1/StepV1/Attempt、Context build（无压缩）、Model Gateway、Tool intent/receipt、Executor、Workspace lease、CheckpointStore、R0/R2、1 条真实任务 + 2 条 smoke。
- **M1.5 吸收恢复正确性**（必须在 M1 exit 前，而不是 M1.x-R）：ResumeRun 单事务、call 级恢复分类器、RuntimeCheckpoint 最小字段、completion semantics、writer_class/edge registry、budget/lease/tool 孤儿闭合。Approval 生命周期不放 M1.5；M1 只有 plan 本地 user 批准与 TaskPolicy。
- **M1.x-R**（M1.5 之后，独立 gate）：ExtractiveDropV1、OmissionMarker、RehydrationManifest、P0 carry-over、context/compacted/rehydrated、HostCompactObservation、20 条任务与 9 点故障矩阵。不进 M1 exit；若 M1 第 6 周未端到端，按机会地图砍掉 M1.x-R，只保留 M1、事件 v2 与 adapter。
- **M2 Host Adapter（observe-only）** 拥有：TraceEvent 归一、typed capability、dedup/native seq、tool pairing、approval bridge、GrantVerifier 纯函数、capture_completeness、FillRate、10 条池 + EvalReport。宿主原生 compaction、tool effect、process、usage 只能 observe；M2x 才做 enforcement，且不计入 M2 exit。M1.x-H 的 10 条会话证据只是 M2 输入，不能当 M2 exit。
- **M3 RSI** 拥有：FailureCase/Diagnosis/Proposal/EvalReport 消费/Attribution/Gate/Apply/Monitor/Rollback；依赖 M2 冻结对象；不重建 eval instrument，不做多智能体、模型训练或跨宿主分发。

### 9.2 范围变更门

M1 规格规定任何新增项必须先写 scope-change note、owner、预算、验收、回滚，并更新架构 v1 §14 与 README。M1.5 的恢复正确性属于 M1 原有“失败可恢复”的补齐，不扩 M1 范围；M1.x-R 的压缩与 20 条任务仍是 M1.x 独立 gate。若有人坚持把 ApprovalGrant 或 M2x 的 enforcement 放进 M1.5，必须先走 scope-change，不能以“候选协议”绕过。

### 9.3 里程碑

| 里程碑 | 周期 | 内容 | 退出 |
|---|---|---|---|
| R0 协议冻结 | 1 周，依赖 M1.0 | ADR 冻结续跑单位/Attempt、RuntimeCheckpoint 最小字段、事件名与 writer_class、completion semantics、idempotency key 派生、reconcile 四态、P0 不可裁集 | ADR 与 schema 表签署；不写代码 |
| R1 最小恢复 | 2 周，依赖 M1.5 骨架 | ResumeRun 单事务 + recovery lease + call 级分类器 + attempt/result_unknown + step/requeued；fake runtime 跑 FP-01 到 FP-03 | 0 重复派发；旧 Attempt 只有唯一终态 closer；第二次 closer 被拒 |
| R2 提交屏障与生命周期闭合 | 2 周 | checkpoint 五屏障、CAS-first、budget/lease/tool 孤儿闭合、fencing、完成语义；跑 FP-01 到 FP-04 | 4 点 × 5 任务 × 3 reps = 60 runs 通过；budget release 与 unaccounted 分离；approval 不在 M1.5 |
| R3 压缩抽取与 P0 carry-over | 2 周 | ExtractiveDropV1、OmissionMarker、context/compacted、P0 digest；seeded-fact fixture；连续 3 次压缩 | P0 100% 保留；fake constraint 不能进入 authority；结构/行为检查分开 |
| R4 Rehydration 与宿主边界观测 | 2 周 | RehydrationManifest、context/rehydrated、post-compact acceptance、HostCompactObservation（observed/not_observable 分开）；host adapter 只写 log-only | P0/acceptance/lease/budget 六项 check 有记录；not_observable 判失败 |
| R5 20 条任务与故障矩阵 | 2-3 周 | 任务准入、FP-01 到 FP-09、5 条代表任务 × 3 reps、20 条 clean+forced | 每个 failpoint 15 次；0 unrecoverable/duplicate/silent false complete |
| R6 Gate 与交接 | 1 周 | ≥18/20 终态、0 重复副作用、0 静默 false-complete、0 不可恢复损坏；产出 ResumeLedger 与 ConstraintRetentionReport | 结果交 M2 作输入，不计入 M1 exit |

- R2 的 4 点矩阵与 R5 的 9 点矩阵分开命名，不写「复用 M1.5 的 40 次 fake crash」。R5 的 135 次是 5 任务 × 9 点 × 3 reps，不是 40。
- R2 的 approval 只做 M2 输入占位，不在 M1.5 写 Grant 或消费；若 M2 未交付，R2 只闭合 budget/lease/tool。
- R5 的 20 条池与 M2 的 10 条池独立；M1.x-R 不产生 EffectClaim，不进 M2 的 35/45 主比较。

### 9.4 Claims matrix

- ORSI-owned runtime 可以声称：P0 丢失拦截、intent/receipt 强制、lease fencing、orphan 进程组 kill、缺 P0/receipt/lease/budget 时拒绝 dispatch、workspace hash 不符拒绝写。
- Host observe-only 只能声称：检测 compact boundary/host 事件、取证、事后 advisory rehydration、核验 approval 证据；不能声称预防、不能证明宿主 native effect、不能恢复宿主进程、不能控制宿主上下文组装、不能替宿主决定审批。
- 所有模式都不能承诺：exactly-once、模型隐藏状态/缓存恢复、PTY/fd 恢复、workspace 字节回滚、20 条任务的统计显著、BYOA 下拦截宿主压缩。
- Scope guard：M1.x-R 不新增多智能体、模型训练/微调、daemon、Verified sandbox、Bundle/InstallLedger、跨宿主分发；M2 不把 M2x 的 Grant 消费/Verified sandbox 计入退出；M3 不拥有 Incident。

## 10. 反模式、开放问题与证据缺口

### 10.1 避免

- 不要把更强压缩器或通用 resume 当护城河：宿主已内建 auto-compact/resume，ORSI 只做合同、provenance、回执与跨宿主证据。
- 不要用最后一条消息的角色推断完成；完成只由 `attempt/finished` + `step/transitioned` + acceptance 证明。
- 不要把 interrupted 记成 failed，也不要把 result_unknown 记成失败；三者是执行事实、结果事实、失败事实。
- 不要在 call 级分类前写 `step/requeued`；有 effectful intent 无 receipt 时只能 result_unknown + reconcile。
- 不要让 idempotency key 随 attempt、step_id 或 plan revision 派生；key 必须绑定 `run_id+call_key+request_digest`，跨 resume 稳定。
- 不要把 checkpoint 当第二事实源、状态快照或重启点；它是重建索引，resume 必须从事件日志重放。
- 不要把 resume 返回的历史当新事件或新 usage；必须标 `origin.replay`、按 native id 去重、按 attempt 计一次。
- 不要把 P0 或授权写成可压缩文本；上下文不是许可证，权限每次 dispatch 从 Kernel 投影重读。
- 不要把摘要当证据；摘要项必须带 provenance，无来源的事实不得进入 summary，歧义时回 raw log。
- 不要承诺拦截宿主压缩；host adapter 是 observe-only，只能检测 boundary、取证与事后 advisory rehydration。
- 不要用全局「at-least-once」覆盖所有 effect；按 effect_class 写保证矩阵，external_send/credential_use 禁止自动重派。
- 不要声称 exactly-once；只可承诺 per-class 的 at-least-once + 幂等键 + receipt + 显式 reconcile + 重复检测。
- 不要恢复 OS 进程/PTY/fd 或声称 workspace 字节回滚；M1 的 StepCheckpoint 没有 workspace snapshot。
- 不要在 lease 过期时删除 workspace；lease 过期只标 Attempt interrupted，不产生删除权。
- 不要继承宿主默认 allow（bypassPermissions、AskForApproval::Never）；approval 是能力，不是默认，且不在 M1.5。
- 不要把 parse_errors、坏行、compact boundary 前字节跳过只当日志；F7a ORSI 事件日志与 F7b 宿主 transcript 必须分开，bad line 进入 resume 决策并暴露 capture_completeness。
- 不要把 P0 digest equality 当行为保留证明；结构检查与 seeded-fact 行为检查必须分开。
- 不要用 20 条任务或 10 条 gate 证明统计显著；20 条只作方向性，34pp 只在 n=10，gate=5 约 58pp。
- 不要把 M1.x-R 的 20 条池与 M2 的 10 条池混用；6/10/4 不得写进 M2 主比较。
- 不要把 4 点 fake crash harness 当 9 点 failpoint 矩阵；R2 与 R5 分开。
- 不要用 fixture 结果冒充 live provider；fixture gate 与 live gate 分表。
- 不要把 M1.x-H 的 10 条会话证据当 M2 exit；它只是输入。
- 不要 scope creep 到多智能体、模型训练/微调、daemon、Verified sandbox、Bundle/InstallLedger 或跨宿主分发。

### 10.2 开放问题

- RuntimeCheckpoint 是否 M1.5 就做最小版？建议：`as_of_seq/head_hash`、intent/receipt refs、budget/lease refs、completion 证据进 M1.5；完整 drop/rehydration 留 M1.x-R。
- P0 carry-over 是否提前到 M1.5/M1 exit？建议把 P0 digest + fail-closed check 放 M1.5，ExtractiveDrop 与 OmissionMarker 留 M1.x-R。
- `resume_count`/`no_progress` 的阈值是多少？建议 run 级 `resume_budget`（候选 5）与 `no_progress_streak`（候选 3 次 context+state digest 不变），先作候选，由故障演练校准。
- reconcile 四态由谁签署？建议只有 operator/human 可签 `AlreadyApplied`/`PartiallyApplied`；自动只读探测只能产生 evidence，`Indeterminate` 保持 block。
- P1 在 M1.x-R 是否可丢？建议不丢；何时可丢需要 seeded-fact 基线与 retained-recall 指标，当前没有证据。
- host compact boundary 的权威源是什么？建议优先级 SDK event > transcript marker > hook > inferred；无源记 `not_observable`，不合成 boundary。
- host observation 写哪里？建议 log-only event + CAS `source_ref`，不进 Runtime 状态。
- Run/Step/Attempt 新事件名与 payload 何时冻结？建议 M1.0 registry 冻结，M1.x-R 只加条目不升 envelope；未知事件 fail-closed。
- `writer_class` 与 `RecoveryScanner` 的边界如何落？建议 Replay 严格只读，RecoveryScanner 唯一写者且持 recovery lease。
- lease pause 语义是什么？建议 ADR：pause 冻结 `expires_at` 并保留 holder；resume 必须 re-acquire 或显式续租。
- budget window 身份是什么？建议 run/task/day，不随进程；pause 期间 wall_ms 计 elapsed 还是 active 需显式声明。
- host usage 的 total/last 如何转 delta？建议只用 `provider_reported+scope+is_cumulative`，缺失 null，绝不累加 total 与 last。
- 未知工具的 replay policy 默认是什么？建议 `unsafe/never`，只有显式声明 safe 才允许重跑。
- 20 条池与 M2 10 条池是否重叠？**独立**；若复用候选，单列 `P2/all-20` 变体，不写 6/10/4 进 M2 主比较。
- 如果 host boundary 无法检测，M1.x-R 记失败还是降级？建议按现 kill criterion 记失败，claims 降为 `not_observable`。
- ApprovalGrant 的里程碑？已裁决：M2 签发、M2x 消费；M1.5 不碰 approval。
- 模型 cassette key 的稳定范围？建议 `(run_id, call_key, request_digest)`，跨 attempt 稳定，不含 `attempt_id`。
- FailPoint harness 何时实现？建议 R1 前先实现 FP-01 到 FP-04，R2 只消费；R5 再扩到 9 点，不能写在规格里等实现。

### 10.3 证据缺口

- not-found：`packages/orsi-runtime` 不存在；M1 只有 draft spec，所有协议候选均未实现。
- not-found：没有 FailPoint/kill -9 harness、40 次崩溃矩阵、20 条任务与任何运行结果。
- not-found：四宿主都没有量化 constraint-retention/compaction-loss 的基准或回放实验；没有 retained-recall 指标。
- not-found：Claude 官方 2.1.311 源码/文档缺失；只有 `999.0.0-restored` 还原源码，assistant/system/result 无 timestamp，tool pairing 只能推导；无 live boundary 观测。
- not-found：Claude 本地 bash/shell 进程恢复路径；只有 RemoteAgentTask sidecar 重连，“不恢复进程”是缺席证据（inference）。
- not-found：Claude 部分未解析 parallel `tool_use` 的修复；`filterUnresolvedToolUses` 只在全部 tool_use 未解析时删除整条，部分未解析仍留在消息里。
- inference/not-found：Codex in-flight 工具恢复；exec resume 只是转调 app-server thread/resume，未找到 in-flight 重放。
- not-found：Codex remote compaction（compact_remote_v2 等）实现；只有本地 compact 与 token-budget 路径逐行核对。
- not-found：Codex `parse_errors` 对 resume 的实际影响；`get_rollout_history` 丢弃 `_parse_errors`，无测试/遥测。
- not-found：DSH JSONL/Zstd torn-frame 部分解码的实现；只有文档声明。
- not-found：DSH agentPreset 与 tools/prompt 组合的加载时强制校验；只读到持久化理由。
- not-found：DSH workspace/session-query 索引与主事件日志的一致/重建。
- inference：pi coding-agent 无 fsync；掉电丢尾部未实测；durable SQLite commit marker 未逐行核对。
- correction：pi 非空但无效 session 文件会抛错（`session-manager.ts:1036-1040`）；只有空文件才初始化；不要把「无效 header 当空」当失败证据。
- not-found：任何参考实现的 reconcile 决策状态机与 exactly-once 证据；DSH 只有 `TOOL_NOT_STARTED`/`TOOL_OUTCOME_UNKNOWN` 两个码。
- not-found：宿主 golden fixture、FillRate、tool pairing 100%、approval observe 的实测；M1.x-H 未运行。
- not-found：ORSI 的 ApprovalGrant/PolicyDecision/SecretBroker/Verified sandbox 实现；M1 只有 plan 本地批准与 TaskPolicy。
- not-found：M0 的 161 项已于 2026-11-05 用 `~/.cargo/bin/cargo test --workspace --offline` 复跑通过；没有 CI 产物与硬件 digest；M1 的性能、迁移与崩溃断言仍未执行。
- not-found：跨项目没有 host-level 压缩后约束保留的对照实验；也没有 20 条长任务的 pilot。
- inference：四宿主的「不恢复进程」是缺席证据，不证明上游没有隐藏实现；Codex resume profile-match 的更强说法也未被代码支持。

## 11. 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| Claude session/transcript、compact boundary、resume 链与一致性 delta | `参考项目/claude-code-999.0.0-restored/src/utils/sessionStorage.ts:198-205,1026-1042,2069-2094,2224-2242`；`sessionStoragePortable.ts:480,717-793` | reference-code-confirmed |
| Claude 压缩顺序、9 段摘要、5 文件/50k 恢复、不重注 skill_listing | `src/services/compact/compact.ts:134-180,1294`；`src/services/compact/postCompactCleanup.ts:31-76` | reference-code-confirmed |
| Claude 中断检测、未解析 tool_use 过滤、合成 continue | `src/utils/conversationRecovery.ts:186-252,272-360` | reference-code-confirmed |
| Claude file history、resume 恢复 worktree/todos/agent setting | `src/utils/fileHistory.ts:31-54,198-282,347-394,922-960`；`src/utils/sessionRestore.ts:409-551` | reference-code-confirmed |
| Claude SDK `compact_boundary` 可见 | `src/remote/sdkMessageAdapter.ts:126-135` | reference-code-confirmed |
| Codex rollout 类型、CompactedItem 完整性、反向重放 | `codex-0.163.0/codex-rs/history/src/lib.rs:215-231,290-310`；`core/src/session/rollout_reconstruction.rs:69-104,207-350` | reference-code-confirmed |
| Codex 坏行 parse_errors 与跳过 | `codex-rs/rollout/src/recorder.rs:1104-1187` | reference-code-confirmed |
| Codex 本地压缩只保留 user 消息、20k 上限、world state | `codex-rs/core/src/compact.rs:63,84-110,391-429`；`core/src/context/world_state/mod.rs:1-70` | reference-code-confirmed |
| Codex ExecutedToolCalls 回放与跨进程不完整 | `codex-rs/core/src/tools/executed_tool_calls.rs:47-53,251-273` | reference-code-confirmed |
| Codex app-server `ContextCompacted` 通知 | `codex-rs/app-server-protocol/src/protocol/v2/thread.rs:2168-2172` | reference-code-confirmed |
| DSH session 事件、seq、torn tail、surface/transcript 双投影 | `deepseek-harness-0.2.1-rc.5/packages/core/session/src/types.ts:270-300`；`docs/subsystems/session.md:358` | reference-code-confirmed |
| DSH repair closers、`TOOL_NOT_STARTED`/`TOOL_OUTCOME_UNKNOWN` | `packages/core/session/src/repair.ts:12-56` | reference-code-confirmed |
| DSH compaction log-only、阈值、不可压固定开销 | `packages/compaction/compaction/src/types.ts:17-60`；`docs/subsystems/compaction.md:11-21,101`；`compaction-basic/README.md:12,66-69,82,113` | reference-code-confirmed + doc-confirmed |
| DSH checkpoint 三屏障、fail-closed、unknown 不自动重试 | `packages/session/session-checkpoint-policy/README.md:12,48,52,116` | doc-confirmed |
| DSH persistence 不修复、resume 补 closers、写所有权 | `docs/subsystems/persistence.md:110-112,163-183` | doc-confirmed |
| pi session 树、CompactionEntry、header 校验 | `pi-1.1.0/packages/coding-agent/src/core/session-manager.ts:43-50,91-104,386-411,627-671,1036-1040` | reference-code-confirmed |
| pi 压缩触发、cut point、split turn、2000 字符截断 | `packages/coding-agent/src/core/compaction/compaction.ts:120-135,394-501,780-1032`；`docs/compaction.md:31-47,83,104-136,161-220,290` | reference-code-confirmed + doc-confirmed |
| pi durable commit-before-show、requestId、replay safe/unsafe | `packages/durable/README.md:5,80-84,113-124,168,274,304,336-366,502`；`durable/src/harness/tool.ts:60-115` | doc-confirmed + reference-code-confirmed |
| ORSI M1 分桶、非目标、范围变更规则 | `.agents/plans/2026-11-03-m1-runtime-implementation.md:20-44`，范围变更 `46-53` | ORSI plan |
| ORSI M1 数据流、Attempt、checkpoint、budget/lease、Context P0/P1、Tool intent/receipt、Workspace | 同文件 `83-93,127-139,149-190,208-222,224-247,267-281,300-304,427-431,443-456,527-539` | ORSI plan |
| ORSI M2 observe-only、Host Adapter、approval、10 条池 | `.agents/plans/2026-11-04-m2-host-eval-implementation.md:9-35,182-232,252-262,502-540` | ORSI plan |
| ORSI M3 与 M2 边界 | `.agents/plans/2026-11-04-m3-rsi-loop-implementation.md:9-48` | ORSI plan |
| 宿主默认 allow、approval 语义 | `.agents/research/2026-11-02-control-plane-surfaces.md:52,71,193` | ORSI 研究 |
| replay 分层、exactly-once 上限、外部 receipt 缺口 | `.agents/research/2026-11-02-recording-replay-determinism.md:53,93,165,198` | ORSI 研究 |
| EventLogSnapshot/ProjectionCheckpoint、PITR | `.agents/research/2026-11-02-storage-durability-lifecycle.md:58-64,101-126` | ORSI 研究 |
| Workspace marker/lease/cleanup | `.agents/research/2026-11-02-workspace-artifact-handoff.md:96-110,130-132,163-164` | ORSI 研究 |
| 长任务痛点、observe-only、20 条 gate | `.agents/research/2026-11-03-orsi-opportunity-map.md:49,63,70,108-114,148-153` | ORSI 研究 |
| 评测 20 条 6/10/4、TaskCard、gate 统计口径 | `.agents/research/2026-11-03-evaluation-benchmark-design.md:134-146,160-166,218-226` | ORSI 研究 |
| 失败词表、fault_domain、owner×cause×flags | `.agents/research/2026-11-03-rsi-diagnosis-attribution.md:83-85` | ORSI 研究 |
| M0 单事务 append、hash 链、CAS、只读 doctor | `.agents/notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md:13-17` | code-confirmed |
| 三层锁、独立续租、终态 fencing、孤儿 reserve | `.agents/research/2026-11-01-kernel-scheduler-control-plane.md:122-128,150,183` | ORSI 研究 |
| SQLite WAL 与损坏边界 | [sqlite.org/wal.html](https://www.sqlite.org/wal.html)、[sqlite.org/howtocorrupt.html](https://www.sqlite.org/howtocorrupt.html) | doc-external |

## 12. 适用边界

- 本文是调研与候选协议，不是实现；所有对象、事件、阈值、failpoint 与指标都是候选，落地前需 ADR 与 M1 规格修订。
- 四宿主是静态源码阅读，未运行、未安装、未注入故障；`999.0.0-restored` 不是官方 2.1.311，不能当 live conformance 证据。
- M1 只有 draft spec，`orsi-runtime` 不存在；M0 的 161 项已于 2026-11-05 复跑通过，但 M1 的性能、迁移与崩溃断言仍未执行。
- 没有 FailPoint harness、20 条任务、live provider 或压缩后 retained-recall 实验；本文的评测数字与运行数都是计划，不是结果。
- 不承诺拦截宿主压缩、exactly-once、模型内部状态恢复、OS 进程/PTY/fd 恢复、workspace 字节回滚或跨宿主残留证明。
- 20 条任务只作方向性；不写 p 值、不写统计显著、不写 20-30pp 效应；M2 的 10 条池与 M1.x-R 的 20 条池独立。
- 本文不改变 M1/M2/M3 的已冻结范围；M1.5 的恢复正确性、M1.x-R 的压缩护栏与 M2/M2x 的分界以各自规格与 ADR 为准。
- 参考项目只读；许可证与版本见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。