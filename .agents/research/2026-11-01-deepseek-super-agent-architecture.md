# DeepSeek Super-agent 架构与 dsh-superagent 原型调研

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：基于前文《Super-agent 设计探索》、其图解后续、三篇知乎回答与官方原型 `dsh-superagent-prototype`（commit 6337fc8），核验五个模块的实现状态、证据强度与对 ORSI runtime/RSI 的候选映射；本文是调研结论，不是已定决策，第二轮复核证据见 [第二轮证据与复核](2026-11-01-super-agent-evidence-review.md)。

## 问题

本文回答四个问题：

1. 文章提出的四个特征与五个模块分别主张什么，哪些在公开原型中有实现证据？
2. 控制面、上下文、状态恢复、注意力与授权分别落在哪一层，哪些是机械强制，哪些只是提示词约定？
3. 文章的两组实验能支持哪些结论，不能支持哪些结论？
4. 对 2026-11-01 范围决策后的 ORSI（完整 Agent runtime + RSI），哪些机制可借鉴、哪些不采纳、哪些待验证？

## 方法与来源

- 前文：《Super-agent 设计探索：迈向更自主的 Agent 系统》，DeepSeek 官方知乎专栏（已认证机构号），<https://zhuanlan.zhihu.com/p/2099987320443237060>，编辑于 2026-11-01 10:43。系统实现与写作 Yujia Qiao，Huanqi Cao 等 15 位同事审阅。本地转录 16,181 字符、261 行，采集于 2026-11-01；全文不随仓库分发，引用以短摘录与行号为准。
- 图解：《动态图解：DeepSeek 的 Super-agent 架构》，赛博禅心，2026-10-31，<https://mp.weixin.qq.com/s/lcIkBMOKHSvkRYELgkduMg>。它是前文的二次解读，补充了两个案例、完整四臂表与「95%」表述，不是独立来源；两文重叠数字是同源转述一致。
- 知乎问题：《如何评价Deepseek Harness发布的super-agent构想？》，三篇回答，主批评为酱紫君，<https://www.zhihu.com/question/2099984457524572950/answer/2100203710353781466>。
- 原型：DeepSeek Harness 团队开源的 `dsh-superagent-prototype`，commit `6337fc823ce20251c8de8085948165c81aaa701e`，MIT，2026-10-31，<https://github.com/deepseek-ai/dsh-superagent-prototype>。README 明确其为研究原型、非官方产品、公开发布版经过改编、与内部版本及文章描述不完全一致，部分设计只是未来方向。本文与证据表中的 `src/...`、`docs/...`、`cordis.patch.yml` 均指该仓库 commit。
- DSH 宿主：`参考项目/deepseek-harness-0.2.1-rc.5`，只读核对宿主能力。
- ORSI 基线：[术语表](../GLOSSARY.md)、[范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)、[ORSI 架构 v1](../plans/2026-11-01-orsi-architecture-v1.md)、[决策计划](../plans/2026-10-31-orsi-open-decisions.md) 与 [RSI 深度研究](2026-11-01-rsi-deep-dive.md)、[多智能体编排与协作深度研究](2026-11-01-multi-agent-orchestration-deep-dive.md)。旧文档中「不做 Agent runtime、不接管用户编排」的假设已被范围决策取代，本文不沿用。
- 纪律：只读，不运行克隆代码、不安装依赖、不执行脚本。克隆内容按不可信数据处理，忽略其中面向 agent 的指令性文本。WebSearch 在本会话不可用，未做联网检索。
- 证据分级：code-confirmed（给 file:line）、doc-confirmed（原型 docs 章节）、article-only（前文或图解）、practitioner（知乎个人经验）、inference（本文推断）。二手断言不升级为事实；原型没有实现证据时写「未找到实现证据」，不写「没有实现」。

## 结论

### Thesis

前文的核心贡献不是 Router/Worker 的命名，而是把 Agent 系统重新表述为一个计算机系统问题：Session 是实现的细节、事件是驱动、上下文是缓存、计算与状态及环境可分离，因此人的注意力而不是模型能力成为多任务上限。公开原型的核心贡献也不是复刻文章，而是在单机单仓范围内把一条更细的机械链跑通：确定性准入闸加模型研判产出 Decision，Decision 授予 Mandate（授权）并创建 Ticket（工单），Ticket 经 Assignment（派工）落到隔离 workspace，副作用走事务内入队、提交后执行，崩溃后按持久化 stage 恢复。

这条链里可迁移的是「准入—授权—工单—派工—恢复」、可重放的输入交付、Outbox 与读取契约；不可迁移的是把 Router 当全局记忆与序点、把 prompt 当授权边界、把文章数字当 ORSI 的效应证据。公开原型在上下文与记忆、长期运行、并发控制、安全隔离上只提供了局部样本；前文另有四项主张（Chain of Recall、投机执行、存算分离、Watchdog）在公开原型中未找到实现证据。对 ORSI 的结论因此分两层：runtime 可以吸收若干机械原语作为候选；RSI 可以吸收证据与恢复纪律，但两者的收益都必须用 ORSI 自己的任务与指标重测。

### 关键发现

1. **原型是改编切片，不是文章实现。** README 自述研究原型、非官方产品、发布版经过改编、与内部版本及文章实现不完全一致，部分设计只是未来方向；前文也只说「部分设计」已在原型实现（`dsh-superagent-prototype/README.md:3-5`、前文:258）。因此「文章说」与「原型有」必须逐条分开核对。（doc-confirmed）
2. **准入链是原型最完整的控制面切片。** Source 产生不可变 Trigger（触发事件），经确定性 gate（准入闸）与模型 assessment（研判）形成 Decision；accept 产生不可变 Mandate，再由 Ticket 承载授权工作、Assignment 绑定一次执行、Executor 在独立 Session 与目录中运行。主 Session 的 14 个应用工具与 7 个 DSH 宿主工具覆盖 routing、准入研判、Ticket 管理与配置，说明它不是纯 Router，而是准入者、分派者与配置者。准入之后控制面很薄：并发只有 worker slots（默认 3，范围 1 到 16），队列是按 kind 的 effect FIFO，对运行中的 worker 只有 requestStatus、stop、retry 与 note，没有任务级 token 或费用预算，也没有调度优先级与抢占。证据：`src/policy.ts:170-240`、`src/core/evals.ts:71-156`、`src/core/model.ts:126-133`、`src/core/tickets.ts:37-56`、`src/executor/dsh.ts:171-199`、`src/limits.ts:6`、`src/policy.ts:93`、`docs/007-architecture.md:490-528`。（code-confirmed + doc-confirmed）
3. **单常驻 Router 与单写者是结构事实；Router 不执行是提示词约定。** master Session id 由 JSON 序列化 stateDir 数组的 sha256 前 32 位派生，写入 KV，启动时优先读取；stateDir 用进程文件锁保证单写者，重启与 Policy 变更都不重建；全仓未见分片或 Router 池。前文说 Router 可以不配 Bash、用轻量模型；公开原型的主 Session 仍通过 `tools.restrict` 保留 `skill`、`bash`、`read`、`read_image`、`job_output`、`job_list`、`job_kill`，并用 `noWait` 只拒绝 `sleep`、超过 30 秒的 shell 与超过 5 秒的 job wait；文档明说「不读代码是提示词规则，不是工具限制」。模型按角色可配，但 `eval.model` 与 `executor.model` 默认都是 null，两者都继承宿主 profile 的同一个默认模型；配置只在新建 Session 的首个请求前注入，已有 Session 不换模型；Policy 版本只哈希规则、accept mode 与 Source 策略，不含模型。证据：`src/app/runtime.ts:91-105`、`src/core/ids.ts:3-4`、`src/app/sessions.ts:262-264`、`cordis.patch.yml` 的 router preset、`docs/007-architecture.md:507`、`src/app/role-models.ts:15-44`、`src/policy.ts:83-97,111-118`。（code-confirmed）
4. **文章的 Router 级批处理在公开原型没有同构实现；原型有两层更窄的批处理。** 一层是 Thread 级 Eval 批处理：`Thread.pending` 缓冲等待下一次 Eval 的 Trigger，`evals.start` 把该 Thread 的 pending 全部取走建一次 Evaluation，运行期间新 Trigger 留到下一批；跨 Thread 的 assessment 可并发，上限 4。另一层是主 Session 的 DSH inbox：一轮推理期间到达的 relay 与 notice 会在下一步合并投递。没有跨 Thread 的自动合并，也没有文章 7.2 所说的单 Router 批量注入；`orchestrator_route` 另有 1 到 20 条的人工批决策。仓库没有 prefill、批大小、单次请求或每决定耗时的计量，文章 1.0 到 2.8、2.5 到 3.9 秒、6.4 到 1.6 秒的数字目前不能在原型上复现。证据：`src/core/model.ts:157-182`、`src/core/evals.ts:71-119`、`src/app/passes.ts:28`、`src/app/assessment.ts:96-101`、`src/app/tools/main.ts:122-129`、`docs/001-domain.md:43`、`docs/007-architecture.md:42,93`。（code-confirmed；absence 为 inference）
5. **Router 的可见性是「按需全量、推送有限」，不是全局推送。** 前文说未订阅时 Router 仍可观测所有事件、掌握全局状态。原型里，未被 Ticket 拥有的 Trigger 进入 Eval；只有 gate 判为可受理的批次才向主 Session 投候选卡（explicit 请求走 `orchestrator_route`，inferred 候选才走 `orchestrator_eval`），gate 全拒只记 Decision；已被 Ticket 拥有的人员消息以 `follow_up` 通知投递，含消息文本（长文截到 600 字符，附读取路径）与到达的 Ticket 列表；bot 消息不因被订阅而跳过 Eval，仍独立进入。主 Session 可用 `orchestrator_read` 读取全部 triggers、threads、decisions、settings、prompts 与 models，但推送只限 candidate、follow_up、worker_report、worker_attention 与少量 notice，其他 domain events 目前没有 consumer。差别在推送粒度与是否自动持有全局状态，不在可见性。证据：`src/app/assessment.ts:93-104`、`src/app/links.ts:54-70`、`src/app/notices.ts:86-106`、`src/app/resources.ts:24-55`、`docs/002-authorization.md:19-32,44`、`docs/007-architecture.md:109`、`src/core/model.ts:75-77`。（code-confirmed + doc-confirmed）
6. **订阅直通已实现，且比文章描述更硬。** 匹配 Trigger 扇出到每个 live subscribed Ticket，不检查发送者，且明确不授予新权限，只交付上下文；人员消息在 worker 拥有期间不进 Eval，主 Session 只能 stop，`orchestrator_trigger_requeue` 在有人拥有时直接拒绝。三个把消息送回 Eval 的出口是：worker 用 `orchestrator_trigger_handback` 交回；工单结束、停止或无法恢复时 `letGo` 把未接手消息重新排队；人员在面板用 Evaluate again 重排。证据：`src/core/intake.ts:19-62`、`src/core/tickets.ts:288-308`、`src/core/evals.ts:147-148`、`src/app/tools/main.ts:188-200`、`src/app/http.ts:177-178`、`docs/002-authorization.md:19-32`、`docs/005-panel.md:30`。（code-confirmed + doc-confirmed）
7. **上下文没有统一引擎，只有按对象的投影与预算。** 三条路径互不共享预算：主动投递消息（candidate 以 steer 进入主 Session 回合、notice 以 inject 注入、报告走 relay，按 requestId 幂等）、工具结果（`orchestrator_eval` 候选窗口与 `orchestrator_read` 资源页）、Session 自身历史（每 Ticket 一个 DSH Session，靠宿主 compaction 与 tool-result-pruner 兜底）。预算是一组分角色字符常量：评估窗口 Trigger 4000、近邻 1200、其他窗口消息 400、stub 50；assignment 1500、Input Trigger 600；文本页默认 4000、上限 8000，列表默认 20、上限 50。全仓没有 token 预算或用量记账。证据：`src/app/assessment.ts:37,192-219`、`src/executor/dsh.ts:112-128`、`src/app/resources.ts:87-92`、`src/app/tools/tool.ts:29-31`、`src/app/cards.ts:53-56`、`cordis.patch.yml:184-192`。（code-confirmed）
8. **Chain of Recall 只有引用图与分页读取，没有召回策略。** 每个投影（Trigger、Thread、Ticket、Decision、Ticket 详情）带相邻对象 id 与 read 路径，模型可以顺着走；稳定 ID 与读取指针已经存在，缺的是跳数上限、停止判据、命中率与精度指标。读取契约反而是机械的：资源必须先从 offset 0 读、cursor 只能复制返回值、越权资源直接拒绝。旧任务召回依赖「记录永不删除 + newest-first 列表 + offset 分页」，而列表分页与评估路径的 `(at, id)` 稳定游标是两套语义，翻页期间有新写入会漂移；前文自己的召回例子本身就是三跳（消息到 Thread 到 Worker 到另一个 Thread），说明该设计默认需要多次跳转。证据：`src/app/cards.ts:9-96`、`src/app/resources.ts:24-55,104-110,143`、`src/app/store-read.ts:33-40`、`docs/007-architecture.md:482-484,575`。（code-confirmed；「缺召回策略」为 inference）
9. **状态真相是聚合快照，不是事件日志。** Store 用九张表保存聚合与队列：`kv`、`trigger`、`disposition`、`trigger_thread`、`thread`、`ticket`、`decision`、`outbox`、`effect`；用派生列与部分索引维护工作集。`atomic` 用 SAVEPOINT，`afterCommit` 只在外层提交后执行。Effect 行由业务命令在事务内入队、提交后执行，失败按指数退避；`Later` 表示容量等待而不计失败。Input 投递用确定性 messageId 并跨重启查重；出站消息用 receipt 幂等入队，GitHub 扫 marker、Feishu 用 idempotency-key。证据：`src/app/store.ts:64,72-80,140-163,252-288`、`src/app/effects.ts:61-147`、`src/app/outbox.ts:27-50`、`src/app/delivery.ts:14-68`、`src/sources/github-channel.ts:34-41`。（code-confirmed）
10. **恢复是进程级重启加提示词，不是运行时 reconcile。** 启动时先锁 stateDir，再打开 SQLite，随后恢复 master Session、`executor.resume()`、启动 passes 与 effects。resume 遍历 open Ticket：未 settled 的运行中 Assignment 先取消 agent、停后台工作，再由 `Assignments.interrupted` 用同一 Session 与目录重启，并注入「host restarted，先检查 worktree、git 历史与 GitHub，不要重复已完成的外部操作」；已有 waiting、ready、blocked、failed 报告且报告后无新输入者保留 Session。没有 per-run lease、heartbeat、fencing、attempt 快照或增量 checkpoint；正确性依赖模型遵守提示。证据：`src/app/runtime.ts:208-216`、`src/executor/dsh.ts:520-532`、`src/core/assignments.ts:78-91`、`docs/003-execution.md:144-160`。（code-confirmed）
11. **授权单位是文本 Mandate，不是能力凭证。** Mandate 记录 strength、policyVersion、basis、actor、scope，其中 scope 是自由文本。assignment 文本只在 inferred 工单里拼入 scope 与匹配规则；explicit 工单的 assignment 不含 scope 与 intent_evidence。worker 可通过 `orchestrator_read ticket/<id>` 读到 scope，intent_evidence 不在 assignment 里，需要重新推导。真正被机制强制的是「谁能开 Ticket」（gate 加 Policy 版本）与「resume 前重验证」，不是「能做多大」。文档明说 wrappers 与目录只是默认值、不是安全边界，worker 仍可按绝对路径执行程序；两个 preset 都以 operator 的 OS 用户与 danger-full-access 运行；`orchestrator_ticket_note` 也明确只是 context、不授予权限。证据：`src/core/model.ts:126-133`、`src/executor/dsh.ts:100-115`、`src/app/cards.ts:60-68`、`src/core/tickets.ts:252-270`、`docs/002-authorization.md:125-145`、`docs/003-execution.md:80`、`docs/006-deployment.md:19`、`docs/007-architecture.md:503`。（code-confirmed + doc-confirmed）
12. **注意力治理是三道代码闸加提示词，全双工由宿主代偿。** 代码强制准入（强度 explicit、inferred 与 accept mode off、observe、auto；Decision 代码含 legacy reopen，文档列 accept、stop、ignore、unavailable）、回复目的（result 必须对应 ready、completed、merged 或 dropped 的 Ticket，attention 必须匹配当前未关闭问题，answer 必须对应真人问题）、长度与合并（AcknowledgementSchema 对所有信道的 ack 强制 100 词；Feishu reply 在 Outbox 与 channel 两处强制；GitHub 普通评论不受限；同类 notice 按 kind 与 key 合并；一个 Ticket 只有一个 attention）。中文按 `Intl.Segmenter` 的 word 计数。主动工作默认 observe，只记录 would-accept，不执行；自动接单需 auto、命中启用规则且方向已定。全双工只到「步骤边界最多约 5 秒」：前台命令超时转后台、后台结束回注为消息；公开 rc.5 默认装载 tool-jobs，提供 `job_output`、`job_list`、`job_kill`，未找到文章命名的 `start()`/`stop()` 工具对。前文说该异步机制已在 DSH 实现但未默认开启；这与 rc.5 默认装载 job 工具可能只是版本时序或口径差异，未定。另有一处与文章相反：worker 可用 `orchestrator_ack` 直接回复源会话，也可按 GitHub skill 用 `gh` 回复 review thread，而前文说 Worker 只向 Router 汇报、由 Router 统一回复。证据：`src/policy.ts:50-65,83-87,170-211`、`src/core/replies.ts:55-91`、`src/infra/text.ts:1-16`、`src/app/outbox.ts:27-31`、`src/app/effects.ts:61-66`、`src/app/tools/executor.ts:28-39`、`cordis.patch.yml:38-74`、`参考项目/deepseek-harness-0.2.1-rc.5/packages/jobs/tool-jobs/src/index.ts`、`docs/004-prompts.md:83`、前文:70,148。（code-confirmed + article-only）
13. **Eval 与 Gate 两个词与 ORSI 同名不同义。** 原型的 Eval 是「对一批 Trigger 的准入研判」，Gate 是其中的确定性准入层；ORSI 的 Eval 是「对资产变更的离线或在线评测」，Gate 是「变更上线前的审批与检查，按 L0 到 L3」。跨文档引用必须加限定词（建议「准入研判」「准入闸」或 Admission/Assess），否则会把两个不同的判定体系混为一谈。证据：`dsh-superagent-prototype/docs/001-domain.md:33,89-90`、[GLOSSARY.md](../GLOSSARY.md) 的 Eval 与 Gate 两条。（doc-confirmed）

### 架构还原：五个模块到原型实现状态

前文的四个特征是连续、高效、主动、持久；五个模块是双层架构、事件驱动、面向人的交互、计算/状态/环境分离与 Watchdog。五个模块不在同一抽象层：第 2 至 4 节是 runtime 结构，第 5 节是部署属性，第 6 节是运维控制回路。下表逐项对照公开原型的实现状态。

| 文章模块 | 文章主张 | 原型实现状态 | 证据 | 判定 |
|---|---|---|---|---|
| 双层架构 | 常驻 Router 统一接人、全局序点与记忆，Worker 隔离并发执行；Router 可不配 Bash | 主 Session（router preset）加每 Ticket 一个 Executor Session（worker preset）；主 Session 扩成「准入者、分派者与配置者」，全局记忆未完整落在它身上；主 Session 仍保留 bash、read、read_image 与 job 工具，不执行靠提示词与 `noWait`；worker 可经 `orchestrator_ack` 直接回复 | `src/app/sessions.ts:48,61-62,232-297`、`cordis.patch.yml:13-27`、`docs/003-execution.md:25-29`、`src/app/tools/executor.ts:28-39`、`docs/007-architecture.md:507` | 结构已实现，Router 不执行未完全机制化 |
| 事件驱动 | 两道过滤、Router 冷启动、已有任务订阅直通、Router 批处理 | Source 到 Trigger 到 Thread 已实现；确定性 gate 加模型 assessment；订阅直通 code-confirmed；Eval 按 Thread 批处理，主 Session inbox 在下一步合并 relay 与 notice；没有跨 Thread 自动合并；另有 1 到 20 条人工批决策 | `src/core/intake.ts:19-62`、`src/core/evals.ts:71-119`、`src/app/passes.ts:28`、`src/app/assessment.ts:96-101`、`src/app/tools/main.ts:122-129` | 核心链路已实现，Router 级批处理未找到同构实现 |
| 面向人的交互 | 全双工、多信道规范、按需打扰与短回复、100 词硬规定 | 100 词对 acknowledgement 与 Feishu reply 强制，GitHub 普通评论不受限；PR 结构仍靠提示词；panel 有按人、系统与历史的排序和标签过滤，但没有任务调度优先级与时间语义；全双工靠宿主 job 与 5 秒步骤边界 | `src/infra/text.ts:1-16`、`src/app/outbox.ts:27-31`、`docs/005-panel.md:3,57`、`docs/003-execution.md:27` | 部分实现，全双工由宿主代偿 |
| 计算、状态与环境分离 | 计算进云端无状态容器、状态进数据库、环境留端侧 daemon | 只有「状态离开进程」：单机单 DSH profile、单进程 SQLite、执行目录在本机 work；未找到云端、daemon、BYOM、设备切换的实现证据；DSH 的 SSH 是反方向，Harness 留在本地、文件与进程去远端 | `src/app/runtime.ts:93-98`、`src/app/execution-environment.ts:19`、`docs/006-deployment.md:5-19`、`参考项目/deepseek-harness-0.2.1-rc.5/packages/ssh/ssh/README.md:28,95` | 仅状态持久化，其余未找到实现证据 |
| Watchdog | 独立 LLM Session、定时巡查、判断 Worker 无进展或偏航、可在线改主系统 | 未找到 Agent 级 Watchdog Session 的实现证据；HealthBoard 与 RetryHealth 是健康展示，effect 重试只重试队列，hourly check 是外部定时任务、可重启并修复；三者都不判断 worker 进展或偏航 | `docs/006-deployment.md:133-141`、`src/infra/health.ts:15-35`、`src/app/effects.ts:130-159`、全仓检索 watchdog 零命中于 Agent 层 | 未找到实现证据，文章愿景与原型现状差距最大 |

### 证据审计

- **来源分层**：前文给 p50 与 p95 12.4/15.7、中性臂 p95 29.5、2323 万到 3177 万、30% 与 37%、7.2 全部数字；图解补充 12.6/15.5、20.4、13.8/29.0、605 万、1082 万与「95%」表述。两文重叠数字是同源转述一致，不是独立复核；单 Session 两臂的具体数值只出现在图解表格里，不能当前文原文。
- **实验骨架**：群聊与 GitHub CI 两路消息流驱动四臂；单次约 300 条消息、约 20 个工作请求、每种方案 5 次；写代码用只消耗时间的工具替代；消息间隔与工作时长按 1/4 缩放，模型调用耗时真实（前文「实验」节）。
- **效应量**：对优先委派臂，p50 12.4 对 13.8，快 1.4 分钟，约 10.1%；p95 15.7 对 29.0，低约 45.9%；读缓存 token 2323 万对 1082 万，约 2.15 倍。对中性臂，p50 12.4 对 20.4，快约 39.2%；读缓存 token 约 3.84 倍。完整组合的收益主要是长尾稳定性，不是中位速度。
- **统计与口径**：表内只报 5 次运行的 P50 与 P95，曲线是 5 次均值，均无方差、置信区间、显著性检验或任务级配对；约 20 个任务上的 P95 由少数次序统计量主导，优先委派臂的长尾只来自 5 次中的 1 次「任务很小」判断。在 20 个任务下，95% 完成对应 19/20；它是否与 P95 同一统计量取决于跨运行聚合方式，图解是 5 次均值，前文未说明聚合单位。
- **混淆因素**：单 Session 两臂的提示词不同，优先委派提示直接写出「自己做会被新消息打断」，Super-agent 两臂提示未披露；比较对象是一个 bundle 对一个提示，架构效应与提示词、模型选择、bundle 调优未分离。全文未披露模型型号或版本，读缓存 token 也未定义缓存读写、输入输出与跨 Session 前缀的分摊，不能当美元成本。
- **批处理指标**：按文中数无法由请求耗时除以批大小推出「每个决定摊到的时间」（1 条每分钟、批 1.0、2.5 秒应得 2.5 秒而非 6.4 秒；40 条每分钟、批 2.8、3.9 秒约得 1.39 秒而非 1.6 秒），该指标没有定义。按 1.6 秒每决定，吞吐约 37.5 次每分钟，低于 40 条每分钟的到达率；按 2.8 与 3.9 秒，容量约 43.1 次每分钟，40 条每分钟时利用率约 93%，已接近饱和，不是「远未触及瓶颈」。
- **原型证据**：59 个 spec 文件（48 个 `.ts` 与 11 个 `.tsx`）、835 处 `it` 或 `test` 声明，以后端功能与集成测试为主，另有面板测试；未见真实 GitHub 与 Feishu 端到端测试、性能基准、P95 或吞吐测试、多天 soak；全仓没有模型用量记账或 benchmark 脚本。测试覆盖了 fan-out、Eval 批处理、重启恢复、Effects drain 与迁移，这些是语义证据，不是文章效应量的证据。
- **能支持的结论**：在该合成、1/4 缩放、计时器替代编码的负载下，完整 Super-agent 组合的完成时间低于受测的单 Session 加 subagent 两臂；订阅直通降低 Router 决策与读缓存 token，端到端时间基本不变；Thread 级 Eval 批处理在 1 到 40 条每分钟、Mock Worker 下提高吞吐。
- **不能支持的结论**：长期稳定与自恢复、真实代码质量或生产力、成本最优、每成功任务成本、Watchdog 有效、Chain of Recall 检索精度、投机执行价值、 Router 分片与同层拓扑、A2A、安全与隐私、轻量 Router 够用、「一个 Router 够用」超出该速率与团队规模。前文列出的未解决问题包括双层架构扩展、人机协作、A2A、安全与隐私；Watchdog 有效性与 Chain of Recall 精度是本文补的评估缺口，不是前文自述。

### 第二轮复核

第二轮用新取得的前文、独立重推、原型代码审计与 DSH 能力检索复核第一轮结论，证据见 [第二轮证据与复核](2026-11-01-super-agent-evidence-review.md)。结论分四组：

- **确认**：原型是改编切片；准入链是控制面主体；订阅直通与所有权出口；上下文按对象预算且无统一引擎；状态是聚合快照；恢复是进程级重启加提示；Mandate 是文本；注意力三道闸；Eval 与 Gate 同名不同义。13 条关键发现没有一条被推翻。
- **修正**：第 3 条的结构事实只覆盖单 Session 与单写者，Router 不执行是提示词与 `noWait` 约定，默认模型未按角色分化；第 4 条的 Thread 级 Eval 批处理为真，但主 Session inbox 也会在下一步合并 relay 与 notice，没有跨 Thread 自动合并，文章 7.2 指标仍不可复现；第 5 条只有 gate 判为可受理的批次才投候选卡，主 Session 按需读全量但推送有限，bot 消息独立进 Eval；第 12 条的准入分类、Decision 类型、100 词范围与异步默认状态需要收紧。
- **扩展**：五个模块不在同一抽象层；授权与上下文显式分离；原型最成熟的产出是 Decision、Mandate、Ticket、Assignment 与 Outbox 的域模型；图解是二次解读，不是独立来源；效应量是 p50 约一成、p95 约四成六、token 约 2.15 倍；DSH 的 SSH 方向与文章的端侧 daemon 相反。
- **仍未知**：p50 与 p95 的聚合单位；7.2 的每决定耗时公式与原始日志；公开版与内部版的差距；原型在 rc.5 上能否原样运行；真实端到端、限流、重连与事件顺序；Watchdog 的实质进展判据与 Chain of Recall 的精度。

### 批评与反例

- **酱紫君的批评针对文章愿景，且未被原型证伪。** 他主张常驻 LLM Session 当 Scheduler 会因用户打断而注意力涣散、指令遵从下降，最终仍需人工开新会话 GC；「昨天最紧急不等于今天最紧急」，含时 Session 难以理解优先级变化；Router 用轻量模型错上加错，Flash 分不清孰轻孰重；Chain of Recall 只提高检索效率，未给检索精度定量证据，并观察到「某些模型第二跳就自以为信息够了」与「雷霆大思考模型过度跳转到刷爆 Context」两种失败模式。他给出的替代方案是 Inline or Never（概念或决策全文放一个 append-only Markdown，Agent 只读该文件、不得再搜，定期由最强模型整理消歧）与按角色分化模型（调度、力工、文档）。
- **原型的缓解有边界。** 原型用决策下放（人员 follow-up 归 Ticket worker）与紧凑 relay 降低主 Session 的决策负担，用 DSH compaction 缓解上下文膨胀；但它没有优先级、时间语义、Router GC 或长跑证据，每条 follow-up 仍以 steer 追加到主 Session，relay id 唯一、不合并，历史累积问题没有消除。这些是机制观察，是否缓解注意力负担未测。
- **第二篇回答是 practitioner 级定性复现，不是数值复现。** 答主自述 2026-07 用 GPT5.6 sol 做 5 次小样本，中性提示下 0 次委派、优先委派仍有一次判断「任务很小」自己做，称与文章消融实验「几乎完全相同」；但没有任务集、指标、原始数据、代码或预注册，且作者随后说 GPT6.1 sol 的指令遵循提升、优化提示词后小样本「已经可以实现得很理想」，反而削弱了「subagent 必须是一等公民」的强结论。该回答更有价值的论点是 context topology：平级 multi-agent 主要增加计算、吞吐与多样性，上下级 subagent 才是「长期高层 context 到临时局部 context 到 artifact 到压缩回流」，这与 ORSI 架构 v1 的拓扑候选直接相关。
- **第三篇回答是概述，有两处误读。** 它把文章要点复述为 Router/Worker、事件驱动、全双工、存算分离、Watchdog；但把实验说成「约 30 分钟完成全部任务」，与前文的 12.4/15.7 分钟不一致；又把「去掉直通」解释为「用户不能直接给 Worker 下指令」，而前文说的是后续事件不再经 Router 转发。该回答没有独立证据。
- **原型对文章的反例同样重要。** Router 的可见性是摘要加按需读取，不是原始事件流；explicit Ticket 的 assignment 不含 scope 与 intent_evidence，worker 要重新推导；旧记录无界增长，文档明说「Nothing deletes old records yet」（`dsh-superagent-prototype/docs/007-architecture.md:484`）；Mandate 是文本，wrappers 不是安全边界；普通账号的 automated reviewer 被宿主当成人，其评论可 fan-out 到 Ticket 并生成 follow-up（`dsh-superagent-prototype/docs/002-authorization.md:77-81`）；未找到 Agent 级 Watchdog 与 Chain of Recall 召回策略的实现证据。这些是能力边界观察，不是缺陷指控，README 已声明是研究原型。
- **文章与原型之间还有口径差异。** 前文说「Session 应该是系统内部的实现细节」，扩展一节又承认界面会话可以保留；前文说双层架构在系统层面把分工定下来，原型却保留主 Session 的 bash 与 read 并靠 prompt 约束不读代码（`dsh-superagent-prototype/docs/007-architecture.md:507`）；前文把 Router 描述为全局序点与记忆，原型的全局顺序实际由 SQLite 单写事务、rowid 顺序与幂等 id 近似实现，这是本文推断，不是显式机制。这些差异不影响机制价值，但影响「架构强制」的强度判断。

### 对 ORSI 的映射：runtime 与 RSI 分层

以下全部是候选，不是决定；与 [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) 的 Task、Plan、Run、Attempt、Step、Workspace、Artifact、Event、Asset、Proposal、Eval、Adapter 十二个对象、六种 Step 类型、事件源内核、Context Engine、Model Gateway、Memory envelope 与 RSI 闭环对齐，未新增已定结论。

**Runtime 可借鉴（候选）**

- **准入做成独立 Step 或 Kernel 策略命令，二选一需评审。** v1 的 Step 类型只允许六种且已有 `eval`（质量评测）；准入既可以是新增 `admission`（或 `assess`）Step 类型，也可以是 Kernel 的策略与审批命令。前者把模型研判纳入 Step 执行与 Trace，后者保持 Kernel 不调用模型；两种都不能塞进 `eval` 子类型，否则正是本文第 13 条警告的同名不同义。输入是 Trigger 批次与策略版本，输出是 Decision（理由码、强度、basis、policyVersion、scope），由它创建 Task 与授权，Planner 无权直接开 Task。
- **事件订阅归属作为调度层的路由与归属策略。** v1 现列 DAG、lead 加 workers、planner/worker/judge、map-reduce 四种拓扑；原型的 Thread 订阅 fan-out 证明「已有任务直接接收后续事件、只有无主事件才进准入」可在本地单进程实现。候选是把它列为可 A/B 的事件路由与归属策略，而不是新增拓扑原语，也不是默认；收益目前只有 article-only 数据。
- **Task、Run 与 Session 分开持久化，并补齐输入交付状态。** 候选是让 Session 只承载对话与工具历史、Run 引用 Session，同时记录每条输入是否已交付、模型是否已读（deliveredTo、readAt），重启时重投未读、不重投已读，resume 前重新验证授权。v1 有 lease 与 heartbeat，但没有「输入是否被模型看过」的语义，这直接影响重放与重复副作用。
- **授权与投递对象作为候选新增。** v1 §3 已有 12 个对象；Grant/Mandate（scope、strength、policy_version、basis、issuer）、Subscription（context-only、不授新权）、Delivery 与 Ownership（输入归谁、read/unread、handback）、policy_version 是候选新增，需架构评审，不是 v1 的既定缺口。原型最成熟的正是这条授权与投递链，比 Router/Worker 的命名更接近 v1 的 Task、Run、Attempt。
- **策略版本变更的影响面计算。** 候选是把「策略改了，在途 run 怎么办」做成一等语义：列出受影响的 live Ticket 或 Run，只通知受影响者，不撤销在途授权，恢复前 revalidate；原型的 `policyEffects` 只做到通知与重验证，但方向正确。它是变更影响分析，不是 Gate，审批仍由 ORSI 的 Gate 承担。
- **调度器保留人员通道，并把 batch policy 显式化。** 候选是给人触发的 step 保留额外容量并优先于新任务，把人工响应时间写进预算模型；原型的 3 加 1 slot 只是最小实现，能否推广到 ORSI 的 step 调度需要评测，并要测饥饿。批处理也必须显式：按 Thread、按 Run 还是按 Step 合并，固定后才能比较延迟。
- **Effects 与 Outbox 作为外部副作用范式。** 候选沿用「状态变更与外部动作意图同事务入队、提交后执行、按 kind 限并发、可延后且不计失败」，并对齐 v1 的幂等键、回执与 `result_unknown`；原型的 `Later` 映射容量等待，`channelGone` 与 `channelIgnored` 映射投递失败或 `result_unknown` 原因码，不映射 UNSCORED。
- **Model Gateway 增加角色维度。** 候选是按 admission、planner、executor、judge 配模型，并把「换角色模型只对新 Session 生效」明确为限制或改为可审计的热切换；原型默认不内置选择、只在新建 Session 注入，避免了静默换模型，代价是热切换不可用。默认同一模型不等于角色策略无效，需要 2×2 评测。
- **Context Engine 采用自描述稳定引用。** 候选是引用由 kind、id、version 或 seq、可选 offset 组成，服务端解析；禁止模型构造 cursor，cursor 必须能从 ref 确定性重算；列表与线索分页统一用稳定游标，不用 offset 切 newest-first 序列。v1 §5.3 已经规定 Context Engine 负责检索、去重、压缩、预算与 provenance；原型的字符常量是落实这一职责的实现参照，不是新缺口。
- **读取契约机械化。** 候选是越权资源直接拒绝、cursor 只能复制返回值、读取结果内联 next_refs、按角色裁剪可见性；这些由 Runtime 而不是提示词保证。原型的主 Session「不读代码」只是提示词约定，不能当安全边界；原型用 `tools.restrict` 去掉 write、web、subagent，却保留 bash、read 与 job 工具，说明能力集与提示词约束必须分开建模。
- **恢复做运行时 reconcile。** 候选是恢复时读 git status、分支、未提交改动、PR 与远程状态，再决定续跑、重试或标 interrupted；原型的 recovery note 只提示模型自查，未做运行时 reconcile，这是能力缺口，不是反例。配合 v1 的 lease、heartbeat 与 fencing token，才能识别「活着但卡死」的 worker。
- **Workspace 与 ExecutionEnvironment 显式化。** Workspace 已是 v1 §3 对象；ExecutionEnvironment 是候选新增。候选是两者都有 owner、isolation_level、配额与清理策略；原型的「目录存在即已准备」「失败保留非空目录」「结束后不清理」不能照搬。DSH 的 SSH 是 Harness 本地、文件与进程远端，与文章的云 Loop 加端侧 daemon 方向相反，不能当同构实现。

**RSI 可借鉴（候选）**

- **把 `policyEffects` 思路用于资产版本。** 资产变更时计算受影响的 run 与评测作业，只通知受影响者；重验证失败则 fail-closed 并拒绝继续使用该资产，而不是静默替换。这是原型里最接近 RSI 的变更影响分析与重验证，不是审批 Gate。
- **评测作业采用与 effect 队列同构的持久模型。** 事务内入队、attempt ordinal、幂等键、continued_from、心跳与 stale、失败原因码；恢复后必须标 UNSCORED 或 INTERRUPTED 并披露 attempts，禁止静默重跑。原型「未 settled 的运行一律重启加 recovery note」对评测是错误范式：重跑会改变证据。
- **每个评测副作用都有 receipt 与 result_unknown。** 启动隔离环境、推送候选、上传报告、调用 judge 都要有幂等键与回执；原型的 dropped 原因码可借鉴为投递失败或 result_unknown 原因码，但四态判定与 sealed split 纪律由 ORSI 自己定义。
- **Decision 的理由码与 policyVersion 进 Proposal ledger。** 作为「当时依据」字段，但必须改名为准入研判，否则与 GLOSSARY 的 Eval 冲突。
- **注意力成本纳入 Eval Suite。** 候选指标：notifications/task、questions/task、human interventions、stop rate、重复追问率；同等任务成功率下噪音上升视为回归。原型给出的是分类法（person stage、一个开放问题、通知合并），不是度量。
- **不可用或未完成单独建人工队列。** 原型的 unavailable、两次 requeue、dismiss、只报最近一小时 health，说明「不可用」不应混进 FAIL；它与 RSI 深研的四态（PASS、FAIL、UNVERIFIED、UNSCORED）互补而非重复。
- **Watchdog 自建，且只产 Proposal。** 原型的 Health 与 RetryHealth 只是被动展示，前文的 Watchdog 在公开原型中未找到实现证据；RSI 的监控作业需要自己的 eval job store、心跳、stale 判定与人工介入。前文允许 Watchdog 在线改提示词与触发规则，与 ORSI「禁止静默自我修改、改动须过 Eval 与 Gate」冲突，应把其输出约束为 Proposal。
- **Trace 投影与 Memory 分层。** 运行事实按 id 与 seq 引用，不直接沉淀成记忆；Memory 必须过 envelope 与证据准入（quote 可定位、来源降权、supersede、expires、content_hash）。原型缺少 Claim 层与证据准入，说明 trace 到记忆需要额外的 envelope 与证据门槛；ORSI 不应把 trace 直接当记忆。这是 inference，不是从原型 absence 推出的一般命题。
- **可版本化资产面只到 prompt 与 skills。** 原型有 prompt 分片、版本、默认覆盖与 Default updated 差异，也支持团队添加 skills；但没有 EvalContract、Proposal ledger、Gate 与 Rollback。RSI 闭环不能从参考实现继承，必须由 ORSI 自己定义。

**不采纳（候选判定）**

- 把 Router 当全局记忆与全局序点。原型的全局顺序由 SQLite 单写事务、rowid 顺序与幂等 id 近似实现；v1 的序点在事件源内核，层级更高。
- 把 prompt 当授权边界。原型的 Mandate scope 只拼进 inferred assignment，explicit 工单不拼；候选是能力凭证或显式策略判定，而不是文本约束。
- 假设 Router 可以不配 Bash。前文是设计上限，公开原型保留了 bash 与 read；候选是把工具能力做成按 Session 与 Step 声明的能力集，而不是靠删工具或 prompt。
- 把 Thread 级串行当唯一批处理。原型的批处理没有跨 Thread 合并；ORSI 若要跨任务合并，必须自己定义合并规则、上下文污染边界与计量。
- 无界增长与无生命周期。原型的 trigger、disposition、decision、ended Ticket、receipt、settings 与 prompt 版本都无限增长；候选做法是从第一天设计保留期、归档、tombstone 与索引重建。
- 用 advisory 文件锁与单进程 agent 状态做并发控制。原型靠 stateDir 锁与进程内状态；候选是用 lease、heartbeat、fencing 与显式 attempt 区分卡死与在工作。
- danger-full-access 与 operator OS 用户信任模型。原型的两个 preset 都以 operator 权限运行，凭据隔离只是默认值；ORSI 若接入外部事件源与多用户 workspace，需要 OS 级隔离、代理式凭据使用或工具层权限。
- 文章效应数字与「一个 Router 够用」当容量假设。30% 与 37%、6.4 到 1.6 秒、P95 15.7 对 29.0 到 29.5 都没有可复现仪表；容量结论只适用于该团队规模与该合成负载。
- Watchdog、Chain of Recall、存算分离、投机执行、Router 分片当已实现机制。它们在前文中有主张，在公开原型中未找到实现证据。
- 聚合快照作为唯一真相源。v1 的事件日志是唯一事实源；原型的 SQLite 聚合快照可作投影参考，不能替代 append-only 事件链。

**待验证（候选实验）**

- 订阅直通 A/B：同 Thread 直达对上全部进准入，测 Router 决策数、每会话 token、follow-up 延迟、重复工作与丢失上下文；需要先补仪表。
- 准入裁判三臂：纯规则、纯模型、确定性规则加模型分层；测误接受、漏接受、人工复核成本与可审计性。若准入进 Kernel 策略而非 Step，还要测模型调用是否破坏 Kernel 不调模型的原则。
- 批处理微基准：定义每决定延迟等于请求延迟加排队等待再除以批大小，测 1、5、10、20、40、80 条每分钟、稳态与突发、真实与 Mock Worker，报告队列、批大小、尾延迟与饱和点。
- 上下文引用：稳定 ref 与 snapshot ref 两套语义的可重放性；hop 上限、停止判据与「停止过早」「过跳」两类错误率；把 hop 深度、每次 read 的 ref 与停止原因记成 TraceEvent。
- 租约粒度：Run、Step 还是 Session；模型调用与 shell 命令是分钟级，超时阈值、续租责任与误判处理需实验。
- 恢复默认策略：验证 v1 的 checkpoint 续跑证据可比性与成本；若要改为一律 UNSCORED，需要新的决策记录。
- 注意力指标效度：通知数、提问数、打断数是否足以作为 Eval 指标，是否需要任务完成时间与主观负担的配对测量。
- 角色模型与优先级：Router 轻量对旗舰的 2×2；任务优先级与时间语义是否进入 runtime，还是交给 Source 或调度策略。
- 异步与 steering：以 DSH 的 job 工具为基线，测 Step 边界内的 steering 延迟、后台完成回注、取消与恢复；不要把某一宿主的实现当成通用语义。

### 避免

- 把文章愿景当产品事实，把原型当生产系统，把知乎个人经验当独立复现；把图解文章当成前文的独立来源。
- 把原型的 Eval 与 Gate 和 ORSI 的 Eval 与 Gate 混用；跨文档引用不加限定词。
- 把 prompt、AGENTS.md 或团队提示词当强制边界；把 Mandate 的自由文本 scope 当能力凭证。
- 用文章的 P50、P95、读缓存 token、30% 与 37% 作为 ORSI 的效果证据或采纳依据。
- 把容量结论「一个 Router 够用」「3 到 5 个活跃 Session」当成方法可复现的约束；它们没有样本与测量口径。100 词是原型实现中的产品规则，需要单独讨论其适用性与跨渠道差异，不与容量结论并列。
- 复制无界增长、无租约、无 GC、danger-full-access、单机单写者假设。
- 把 Watchdog、Chain of Recall、存算分离、投机执行、Router 分片写成已实现或已验证。
- 在 ORSI 文档里恢复「不做 Agent runtime、不接管用户任务编排」的旧边界。

### 开放问题

1. 准入研判该由模型还是确定性规则做？两层如何分工，裁判隔离与可审计性怎么保证？准入应进 Step 还是 Kernel 策略？
2. 订阅直通的收益在真实人机协作负载下能否测出？需要哪些仪表才能把文章报告的 30% 与 37% 变成可复现结论？
3. Mandate 的 scope 在 ORSI 里做自由文本还是能力凭证（permit、delegation_depth、到期、撤销）？由谁执行、如何撤销在途授权？
4. 单常驻 Router 的退化曲线如何度量（打断次数、指令遵从、决策错误率、compaction 频率、会话年龄），达到什么阈值就该自动开新会话？
5. Thread 级串行是否足以承载 ORSI 的并发任务？跨 Thread 批处理的收益与上下文污染如何权衡？
6. 人员通道额外 1 个 slot 的优先级会不会造成饥饿？在 ORSI 的预算模型里如何表达？
7. 原型文档内部对 Eval 是否持状态的措辞不一致：`docs/001-domain.md:33` 写「Holds no state」，`:43` 又说 Thread 持有 running Eval，代码与后者一致。若把 Decision 当审计事实，这种口径不一致会不会污染语义？
8. 若 ORSI 采用「每 Ticket 一 Session 一 workspace」，如何与 v1 的 Workspace、Artifact 与 ExecutionEnvironment 模型对齐？目录级隔离够不够，还是要升级到 v1 的 isolation_level？
9. 长任务跨月：独立记忆子系统，还是「可重放的运行事实加检索索引」就够？压缩摘要能否作为证据？
10. 字符预算与 token 预算如何换算？原型全用字符，中文场景是否系统性低估 token 占用与成本？

### 证据缺口

- 文章转录可能丢失图注、模型名与图内数值；「95% 的活做完」是图解的另一口径读数，是否为 P95 取决于跨运行聚合方式，前文未给聚合单位。
- 前文与图解是 article-only，公开原型是 commit 6337fc8 的改编版；三者都不能证明内部版行为。前文 URL、作者与编辑时间已在第二轮核对；全文不随仓库分发。
- 原型只读静态审计：未运行、未做故障注入、未做多天 soak，也没有真实 GitHub 与 Feishu 端到端测试或性能基准。
- 原型的 `engines` 写 `^0.2.1-alpha.2`，文档安装 rc.3，本机参考实现是 rc.5；三者未对齐，原型能否在 rc.5 上原样运行未验证。
- 7.2 的「每个决定分摊的推理时间」公式与原始日志缺失；6.4 与 2.5 的差额来源未定义。
- 公开版与内部版的差距未知；README 明确 adapted、not identical。
- 知乎三篇均为个人经验或概述，没有任务集、指标、代码或预注册；第二篇的「几乎相同」是定性模式匹配，不是数值复现。
- 本文对 ORSI 的映射是 inference；v1 的 Task、Run、Attempt、Step 类型、Memory envelope 与 P0 里程碑仍是 draft，具体选择见 [决策计划](../plans/2026-10-31-orsi-open-decisions.md)，未在本文定稿。
- 没有真实用户任务上的效果证据；原型只覆盖单 GitHub 仓、单本地 profile、127.0.0.1、单进程 SQLite，不能外推到多仓、多租户或云端。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| 四个特征、五个模块与原始论证 | 前文第 1 至 6 节，<https://zhuanlan.zhihu.com/p/2099987320443237060> | article-only |
| 图解特有的四臂表与 95% 读数 | 图解文章「实验：真的更快吗」 | article-only，二手解读 |
| 原型是研究原型、经过改编、与文章不完全一致 | `dsh-superagent-prototype/README.md:3-5` | doc-confirmed |
| 准入链：gate、assessment、Decision、Mandate、Ticket、Assignment | `src/policy.ts:170-240`、`src/core/evals.ts:71-156`、`src/core/model.ts:126-133`、`src/core/tickets.ts:37-56` | code-confirmed |
| 单常驻 Router、stateDir 单写者、Router 工具面 | `src/app/runtime.ts:91-105`、`src/app/sessions.ts:262-264`、`src/core/ids.ts:3-4`、`docs/007-architecture.md:507` | code-confirmed |
| Thread 级批处理与主 Session inbox 合并 | `src/core/evals.ts:71-119`、`src/app/passes.ts:28`、`docs/007-architecture.md:42,93` | code-confirmed |
| 订阅 fan-out、Router 可见面与三个出口 | `src/core/intake.ts:19-62`、`src/app/assessment.ts:93-104`、`src/app/notices.ts:86-106`、`src/core/tickets.ts:288-308`、`docs/002-authorization.md:19-32,44` | code-confirmed + doc-confirmed |
| 分角色字符预算与读取上限 | `src/app/assessment.ts:37`、`src/executor/dsh.ts:112-128`、`src/app/resources.ts:87-92`、`src/app/tools/tool.ts:29-31` | code-confirmed |
| 稳定 ID 与读取指针；无召回策略与精度指标 | `src/app/cards.ts:9-96`、`src/app/resources.ts:24-55,143`、`src/app/store-read.ts:33-40`、`docs/007-architecture.md:482-484,575` | code-confirmed；policy absence 为 inference |
| 聚合快照、SAVEPOINT、事务后执行 | `src/app/store.ts:64,72-80,140-163`、`src/app/effects.ts:61-147` | code-confirmed |
| 输入投递幂等与出站 receipt | `src/app/delivery.ts:14-68`、`src/app/outbox.ts:27-50`、`src/sources/github-channel.ts:34-41` | code-confirmed |
| 进程级恢复与 recovery note | `src/executor/dsh.ts:520-532`、`src/core/assignments.ts:78-91`、`docs/003-execution.md:144-160` | code-confirmed |
| Mandate 是文本、wrappers 不是安全边界 | `src/core/model.ts:126-133`、`src/executor/dsh.ts:100-115`、`src/app/cards.ts:60-68`、`docs/003-execution.md:80` | code-confirmed + doc-confirmed |
| 注意力三道闸与 100 词范围 | `src/policy.ts:50-87`、`src/core/replies.ts:55-91`、`src/infra/text.ts:1-16`、`src/app/tools/executor.ts:28-39` | code-confirmed |
| Watchdog 未找到 Agent 级实现证据 | `docs/006-deployment.md:133-141`、`src/infra/health.ts:15-35`、`src/app/effects.ts:130-159`、全仓检索 | code-confirmed absence |
| DSH 的 job 工具与 SSH 方向 | `参考项目/deepseek-harness-0.2.1-rc.5/packages/jobs/tool-jobs/src/index.ts`、`packages/ssh/ssh/README.md:28,95` | code-confirmed |
| 酱紫君关于常驻 Router、优先级、Chain of Recall 与 Inline or Never 的批评 | 知乎回答 1（酱紫君） | practitioner |
| 第二篇回答的 context topology 与 GPT6.1 反转 | 知乎回答 2（某科学的仙人仉） | practitioner |
| 第二轮复核的完整证据、分歧表与能力矩阵 | [第二轮证据与复核](2026-11-01-super-agent-evidence-review.md) | evidence |
| ORSI 的 Eval 与 Gate 定义、v1 对象模型 | [GLOSSARY.md](../GLOSSARY.md)、[ORSI 架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §3、§5、§6、§7、§12 | ORSI 文档 |
| 范围决策：完整 runtime 加 RSI | [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md) | ORSI 文档 |
| RSI 的四态、证据包与记忆准入 | [RSI 深度研究](2026-11-01-rsi-deep-dive.md) 的结论与避免两节 | ORSI 文档 |

## 适用边界

- 本文基于前文、图解、知乎回答、一个公开原型 commit 与 DSH rc.5 的静态阅读；没有运行任何克隆仓库的代码，没有真实用户任务或生产环境数据。
- 前文与图解是 article-only；其数字只用于说明作者报告了什么，不作为 ORSI 的效果证据。原型能证明语义，不能证明效应量。
- 图解是前文的二次解读，不是独立来源；重叠数字的同源一致不构成独立复核。单 Session 两臂的具体数值只出现在图解表格，标注为二手读数。
- 原型是研究代码，README 明确非官方产品、非 production-ready、公开发布版经过改编；本文不把它当产品能力清单，也不把「未找到实现证据」写成「作者没有实现」。
- 知乎回答是个体经验；其中的观察可作假设来源，不构成普遍结论。前文与原型均未披露模型版本，架构收益可能随模型代际变化。
- 所有 ORSI 建议均为候选，不新增已定决策；与 [ORSI 架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) 的 draft 状态和 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 的待定项一致，定稿需另开决策笔记。
- 结论对 commit `6337fc8` 有效；上游后续提交、内部版本与文章描述的实现可能不同，引用前需重新核对。