# Super-agent 第二轮证据与复核

Type: evidence
Status: current
Updated: 2026-11-01

一句话说明：记录 2026-11-01 取得的前文全文的采集事实、它与图解文章的来源关系、原文关键摘录、文章主张与公开原型的 15 项分歧、原型与 DSH 的能力矩阵、实验数字复算，以及第一轮 survey 的逐条复核状态；本文是证据，不是决策。

本文用「准入研判」指原型代码中的 Eval（含准入闸与模型研判），用「准入闸」指其 Gate；RSI 的 Eval 是资产质量评测，Gate 是变更审批，两者不是同一体系。

## 采集内容

| 材料 | 采集信息 |
|---|---|
| A 前文《Super-agent 设计探索：迈向更自主的 Agent 系统》 | DeepSeek 官方知乎专栏（已认证机构号），<https://zhuanlan.zhihu.com/p/2099987320443237060>。系统实现与写作 Yujia Qiao，Huanqi Cao 等 15 位同事具名审阅。页面编辑时间 2026-11-01 10:43・浙江，1961 人赞同。本地转录 16,181 字符、261 行，采集于 2026-11-01。 |
| B 图解文章《动态图解：DeepSeek 的 Super-agent 架构》 | 赛博禅心，2026-10-31 20:48 北京，页面标注修改于 2026-10-31，<https://mp.weixin.qq.com/s/lcIkBMOKHSvkRYELgkduMg>。本地转录为单行转义文本，解码后约 20.6 KB。它是前文的二次解读，不是独立来源。 |
| C 知乎三篇回答 | 问题《如何评价Deepseek Harness发布的super-agent构想？》，<https://www.zhihu.com/question/2099984457524572950/answer/2100203710353781466>。回答 1 酱紫君，回答 2 某科学的仙人仉，回答 3 匿名用户。 |
| D 公开原型 `dsh-superagent-prototype` | commit `6337fc823ce20251c8de8085948165c81aaa701e`，MIT，2026-10-31 20:05:39 +0800，<https://github.com/deepseek-ai/dsh-superagent-prototype>。README 自述 research prototype、非官方产品、发布版经过改编、与内部版本及文章不完全一致、部分设计只是未来方向。 |
| E DSH 宿主参考实现 | 0.2.1-rc.5，`references/deepseek-harness-0.2.1-rc.5`，只读核对宿主能力。 |
| F 第一轮 survey | [DeepSeek Super-agent 架构与原型调研](2026-11-01-deepseek-super-agent-architecture.md)。仅对账作者阅读；独立重推 agent 被明确要求不读。 |

### 来源关系

图解文章是前文的二次解读：它补充了 macOS Electron 双击重命名与正文、代码、终端三行字体两个案例，补充了完整四臂表与「95% 的活做完」表述，结尾没有前文第 258 行的「并非 DeepSeek 的正式产品」免责句。图解发布于 2026-10-31 20:48，前文编辑于 2026-11-01 10:43；图解依据的是哪一版前文、前文是否后来补上免责句，材料内无法确认，属于 inference。

两篇文章重叠的数字是同一来源的转述一致，不构成独立复核。真正独立的材料只有公开原型与 DSH 代码；知乎回答是 practitioner 经验，不是数据。

### 分发边界

前文、图解与知乎全文留在本地临时目录，不随 RSI 仓库分发。本文只保留小节名、稳定行号与每条 1 到 3 句短引；复现需回到 URL 或本地转录。

## 采集方式

- 前文与图解用浏览器只读抓取；微信原文链接触发人工验证码，未绕过；前文的知乎专栏版本可正常读取。采集于 2026-11-01。
- 原型与 DSH 均为只读静态审计：未运行克隆代码、未安装依赖、未执行脚本、未做故障注入、未做多天 soak。
- 证据分级：code-confirmed（file:line）、doc-confirmed（原型 docs 章节）、article-only（前文或图解）、practitioner（知乎）、inference（推断）。未找到实现证据时写「未找到实现证据」，不写「没有实现」。
- 行号口径：前文引用本地转录的行号；图解引用小节名或页面元数据；原型引用仓库相对路径；DSH 引用包相对路径。
- 测试计数：59 个 spec 文件（48 个 `.ts` 与 11 个 `.tsx`），835 处 `it` 或 `test` 声明（`.ts` 729、`.tsx` 106）。静态计数不是性能证据。

## 原文关键摘录

| 主题 | 行号 | 摘录 |
|---|---|---|
| 自我定位 | 前文:1 | 「本文是一篇面向工程实践的架构思路探讨，并非对 DeepSeek Harness 现有产品功能的介绍。」 |
| 注意力瓶颈 | 前文:8 | 「单任务的上限取决于模型能力，多任务的上限取决于人的注意力。」 |
| 五模块 | 前文:28 | 「以下五个模块构成了支撑上述四个基础特征的基本框架」，对应双层架构、事件驱动、面向人的交互、计算状态环境分离与 Watchdog。 |
| Router 工具面 | 前文:53 | 「Router 层在设计上不直接执行具体任务，只负责人类交互与任务分派，甚至可以不配备 Bash 工具。」 |
| Router 轻量模型 | 前文:55 | 「Router 层的任务常常没有想象中复杂，使用较轻量的模型往往就能兼顾速度与效果。」 |
| Worker 模型与交互 | 前文:68,70 | 「Worker Session 直接决定任务结果与代码质量，通常需要配置能力最强的模型。」「Worker 不会直接与人类交互……向 Router 层汇报状态、由 Router 层统一向用户回复。」 |
| Slow Path 可见性 | 前文:102 | 「Router 层仍可观测所有事件以掌握全局状态，但仅负责判断和分派尚未被订阅的新事件。」 |
| Inline 与 Spill | 前文:111,116-117 | 上下文窗口当 Cache 管：Inline 省工具往返，Spill 留引用或摘要；从 ID 与摘要起步，按局部性内联前 50 字、相邻消息与相邻评审评论，超限截断并保留续读入口。 |
| 链式召回 | 前文:119-125 | 为 Trigger、Thread、Worker Session 赋唯一 ID，注入时内联关联对象 ID，形成引用图；示例路径是消息到 Thread 到 Worker Session 到另一个代码评审 Thread。 |
| 全双工 | 前文:144-148 | 耗时工具改为异步 `start()` 与 `stop()`，`start()` 立即返回，后台完成后结果作为新事件投递；「这一异步任务机制已经在 DeepSeek Harness 中实现，但尚未默认开启。」 |
| 多信道与 100 词 | 前文:156-157 | IM 低打扰、只问直接问题、给简短结论；「单次回复不超过 100 词」；GitHub、邮件与文档走结构化、高信息密度交付。 |
| 计算与状态分离 | 前文:164 | 把 Agent Loop 放入云端无状态弹性计算容器，把 Session 等持久状态存入数据库；容器可水平扩展、重启或替换。 |
| 计算与执行环境分离 | 前文:172,174 | Agent Loop 在云端，重状态执行环境留在原地，端侧只部署不保存会话状态的轻量 daemon；支持 BYOM、云端托管机与按需创建环境。 |
| Watchdog | 前文:185,187 | 在主系统外配置独立 Watchdog Session，用定时消息驱动构成外部 Control Loop；由模型判断 Worker 是否有实质进展、方向是否偏离；可在线增删提示词、调整触发规则。 |
| 实验 7.1 | 前文:195-208 | 约 300 条消息、约 20 个工作请求、5 次运行、1/4 缩放、计时器替代编码；p50 与 p95 为 12.4 与 15.7 分钟；去直通后 Router 决定增加约 30%，读缓存 token 从 2323 万到 3177 万、增幅约 37%。 |
| 实验 7.2 | 前文:212,216 | Router 用真实模型、Worker 用 Mock；到达率约 1 到 40 条每分钟；batch 1.0 到 2.8、请求 2.5 到 3.9 秒、每决定 6.4 到 1.6 秒。 |
| 开放问题 | 前文:224-248 | 8.1 扩展与跨月长程记忆；8.2 脱离 Session 后的人机协作；8.3 上下文边界与 A2A；8.4 云端与端侧互信、提示词注入与凭据进入上下文。 |
| 原型声明 | 前文:252,258 | 内部实例持续运行；「本文的部分设计已在 dsh-superagent-prototype 中实现。该插件只是一种为了验证技术路线而提供的原型，并非 DeepSeek 的正式产品。」 |

## 独立重推

独立 agent 被要求在 prompt 中不得读第一轮 survey，只读前文、图解、知乎与公开原型。其重推结果与第一轮在四处不同：Router 不执行是提示词约定而非结构事实；Router 级批处理没有同构实现，原型是 Thread 级准入研判加主 Session inbox；候选卡只对 gate 可受理的批次投递；100 词范围与异步默认状态需要收紧。它与第一轮相同的部分是双层职责分离、订阅直通、窗口化上下文、聚合快照与进程级恢复。报告无法从文本自证独立 agent 未读第一轮；这是方法边界，不是结论强度。

## 文章与公开原型的分歧

| 编号 | 文章主张 | 原型实现 | 性质 | 证据 | 对 RSI 的含义 |
|---|---|---|---|---|---|
| D1 Router 工具面 | Router 不执行具体任务，甚至可以不配 Bash（前文:53）。 | 主 Session 有 14 个应用工具与 7 个 DSH 宿主工具，`tools.restrict` 保留 `skill`、`bash`、`read`、`read_image`、`job_output`、`job_list`、`job_kill`；去掉 write、web、subagent 等；`noWait` 只拒绝 `sleep`、超过 30 秒的 shell 与超过 5 秒的 job wait。不读代码是提示词规则，不是工具限制。 | adaptation | `src/app/sessions.ts:262-264`、`cordis.patch.yml` 的 router preset、`docs/007-architecture.md:507` | Router 的「轻」不靠删 Bash；候选是按 Session 与 Step 声明能力集，并在策略层与 TraceEvent 中执行与记录。 |
| D2 Worker 对外交互 | Worker 不直接与人类交互，由 Router 统一回复（前文:70）。 | `orchestrator_ack` 直接以 acknowledgement 回复源会话；answer、result、attention 仍经主 Session；GitHub skill 指示 worker 用 `gh` 回复 review thread。未找到 lark-cli 直接发消息的实现证据。 | contradiction | `src/app/tools/executor.ts:28-39`、`src/core/replies.ts:55-91`、`skills/dsh-superagent-github/SKILL.md:12`、`prompts/worker.md:6` | 外部副作用需要统一出口、幂等键与回执；worker 直接产生的动作必须进 TraceEvent。 |
| D3 批处理层级 | Router 把上一轮推理期间积压的 Trigger 合并进下一次 LLM 调用，在 Prefill 摊薄（前文:57-60,216）。 | Thread 级 pending 合并，同 Thread 至多一个 Eval；跨 Thread 的 assessment 可并发，上限 4；主 Session 在 turn 下一步合并 relay 与 notice。没有跨 Thread 的自动合并；另有 `orchestrator_route` 一次 1 到 20 条的人工批决策。 | adaptation | `src/core/evals.ts:22,71-119`、`src/app/assessment.ts:96-101`、`docs/007-architecture.md:42,93` | 调度器需要显式 batch policy；评测必须固定批处理与并发，否则延迟不可比。 |
| D4 上下文预算 | Inline 与 Spill 统一管理各类对象，按局部性逐步内联，超限保留续读入口（前文:111-117）。 | 按对象字符常量：评估窗口 Trigger 4000、近邻 1200、其他窗口消息 400、stub 50；assignment 1500、Input Trigger 600；文本页 4000/8000、列表 20/50；依赖宿主 compaction 与 tool-result-pruner；无统一 token 预算。 | adaptation | `src/app/assessment.ts:37`、`src/executor/dsh.ts:112-128`、`src/app/resources.ts:87-92`、`src/app/tools/tool.ts:29-31` | v1 §5.3 已规定 Context Engine 负责预算、来源与可裁剪性；原型把常量散落在工具里，可作实现参照，不是新缺口。 |
| D5 链式召回 | 对象赋唯一 ID，注入下一跳 ID，模型沿引用图逐跳展开（前文:119-125）。 | 资源页内联对象 id 与 `read`/`next_offset` 指针，Session 可从一个对象走到下一个；没有跳数上限、停止判据、命中率或精度指标。 | omission | `src/app/resources.ts:24-55`、`src/app/cards.ts:9-15`、`docs/007-architecture.md:482-484,575` | 引用图与 ID 已存在；缺的是召回策略与可评测的精度，不能只测延迟。 |
| D6 Watchdog | 主系统外独立 Watchdog Session，定时驱动，判断 Worker 实质进展与偏航，并可在线修改规则（前文:179-187）。 | 未找到 Agent 级 Watchdog；HealthBoard 与 RetryHealth 是健康展示，effect 重试只重试队列，hourly check 是外部定时任务、可重启并修复；三者都不判断 worker 进展或偏航。全仓 `watchdog` 命中只在传输、遥测与配置的 idle 或 processor watchdog。 | omission | `src/infra/health.ts:15-35`、`src/app/effects.ts:130-159`、`docs/006-deployment.md:133-141`、全仓检索 | 进程内健康检查无法发现自身死亡；heartbeat 与 out-of-process supervisor 属于 runtime 面，模型巡查更像 RSI 任务。 |
| D7 计算状态环境分离 | 计算上云、状态入库、执行环境留原地、端侧轻量 daemon、BYOM（前文:160-176）。 | 单机单进程：stateDir 进程锁、本地 SQLite WAL、work 目录、tmux 常驻；未找到云端、daemon 或 BYOM 的实现证据。DSH 的 SSH 是反方向：Harness、模型传输与会话存储留在本地，远端机器只提供文件与进程。 | omission | `src/app/runtime.ts:91-104`、`src/app/store.ts:64`、`docs/006-deployment.md:107`、`references/deepseek-harness-0.2.1-rc.5/packages/ssh/ssh/README.md:28,95` | Workspace 已是 v1 §3 对象；ExecutionEnvironment 是候选新增。环境保真与凭据隔离是难点，比把 loop 搬到云上更难。 |
| D8 角色模型 | Router 可用较轻量模型，Worker 通常配最强模型（前文:55,68）。 | `eval.model` 与 `executor.model` 都可配置，默认 null，默认都继承同一 DSH profile 模型；只在新建 Session 且无选择时注入。 | partial 与 adaptation | `src/policy.ts:83-97`、`src/app/role-models.ts:15-20`、`docs/006-deployment.md:26`、`docs/003-execution.md:143` | 角色模型是经验策略；候选是做成可配置、可评测的 Model Gateway 角色策略，不写死默认。 |
| D9 受理链 | 过滤只有两级：程序 Fast Path 与 LLM Slow Path（前文:86-89）。 | 受理形式化为长链：Source scope、admission table、Eval（gate 加 assessment）、Decision、Mandate、Ticket、Assignment、Outbox receipt；Policy version 覆盖规则、accept mode 与 Source 策略。 | extension | `src/policy.ts:116-118,191-240`、`docs/001-domain.md:33-37`、`docs/002-authorization.md:20,56-75,107-141` | 过滤通过不等于授权。v1 §3 已有 12 个对象；Grant/Mandate、Subscription、Delivery/Ownership、policy_version 是候选新增，需架构评审，不是 v1 的既定缺口。 |
| D10 订阅与所有权 | Thread 与 Worker 多对多订阅；后续事件程序直通；所有跨任务信息在 Router 汇总（前文:53,99-105）。 | 订阅是 Ticket 与 Thread 的关系；Intake 按 Thread subscriptions 扇出到 Ticket，明确不授予新权限；只有无人拥有的 Trigger 进 Eval；人员 follow-up 到达 Ticket 后由该 Ticket 的 Executor 决定，主 Session 只能 stop；三个出口是 handback、工单结束或停止时 letGo、面板 Evaluate again；bot 消息不因被订阅而跳过 Eval，仍独立进入。 | adaptation 与 extension | `docs/001-domain.md:37`、`src/core/intake.ts:34-58`、`src/core/tickets.ts:288-308`、`docs/002-authorization.md:19-32,44`、`docs/007-architecture.md:109` | 所有权比路由更难；候选是显式的 Input、Delivery、Ownership 状态机，区分上下文投递与权限。 |
| D11 异步 ReAct | 耗时工具改为异步 `start()` 与 `stop()`，后台完成作为新事件投递（前文:144-148）。 | 未找到名为 `start`/`stop` 的应用工具；依赖 DSH job：worker 与 router preset 的前台 shell 5 秒转后台；`job_output`、`job_list`、`job_kill` 由宿主提供。 | adaptation | `cordis.patch.yml:38-74,168-172`、`src/app/sessions.ts:61-62`、`docs/003-execution.md:31-39`、DSH `packages/jobs/tool-jobs/src/index.ts` | 全双工是宿主能力；RSI 在 Step 边界定义 steering 与 async 语义是候选，待评审，不能假定宿主一致。 |
| D12 投机执行 | 结果未定时按环境信号在后台提前尝试，有价值交付、无价值丢弃（前文:127-133）。 | 只有先研判后接单：observe 记录 would-accept，auto 可自动接单，dropped 报告静默收尾；未找到在被请求前先做后台工作的实现证据。 | omission | `src/policy.ts:55-57`、`docs/002-authorization.md:91-101`、`docs/003-execution.md:95` | 投机 Step 需要独立预算、lease、cancel 与 artifact provenance；被丢弃的后台工作必须计价并纳入评测。 |
| D13 100 词 | IM 单次回复不超过 100 词（前文:156）。 | `IM_WORDS=100`；AcknowledgementSchema 对所有信道的 ack 强制；Feishu reply 在 Outbox 与 channel 两处强制；GitHub 普通评论不受限；中文按 `Intl.Segmenter` 的 word 计数。 | adaptation | `src/infra/text.ts:1-16`、`src/app/tools/tool.ts:16-17`、`src/app/outbox.ts:29`、`src/sources/feishu-channel.ts:22` | 输出策略应按 Channel 与消息类型声明；回复长度合规是可评测指标。 |
| D14 策略即数据 | 语义层由 LLM 按提示词策略判断，提示词是自然语言扩展点（前文:89）。 | 语义层结构化：enabled rules、每条 rule 的 instruction、assessment schema、accept mode；Policy section 由 settings 生成；Policy version 覆盖 rules 与 mode。 | extension | `src/policy.ts:40-61,116-118`、`src/app/assessment.ts:21-34`、`docs/002-authorization.md:91-101`、`docs/004-prompts.md:36,59` | policy 应是版本化数据；rule 与 policy 变更应走资产评测与门禁（候选）。 |
| D15 评测仪表 | 四臂消融给 p50/p95 与读缓存 token；7.2 给 batch、请求耗时与每决定耗时（前文:195-216）。 | 未找到 benchmark、token 记账或分位统计；测试是模拟 host、fake CLI、fake panel API；无真实端到端、负载或多天 soak。 | omission | `docs/007-architecture.md:402-448`、`tests/fixtures/host.ts:1-3`、`tests/fixtures/panel-server.ts:1-4` | RSI 的 Eval 必须先有 token、延迟与成功率的记账和固定负载，否则无法判断改进。 |

## 能力矩阵

| 能力 | 文章 | 原型 | DSH 0.2.1-rc.5 | 综合判定 |
|---|---|---|---|---|
| 双层架构 | §2 Router 与 Worker（前文:33-74） | 结构已实现：master Session 加每 Ticket 一个 Executor Session | 只有通用 Agent、subagent 与 Agent Team 原语 | 结构已实现，Router 不执行仍是提示词与 `noWait` 约定 |
| Thread 与订阅直通 | §3.2（前文:91-105） | 已实现：Thread 是一等对象，Intake 扇出到订阅 Ticket | 未找到 Thread 概念 | 原型已实现 |
| 两级过滤 | §3.1（前文:82-90） | 已实现：SourceScope、policy.gate、MasterAssessor | 只有 GitHub webhook 等局部准入 | 原型已实现，DSH 不承担事件准入 |
| Router 级批处理 | §2.1 与 §7.2（前文:57-62,212-216） | 部分：Thread 级 pending 合并；主 Session inbox 在下一步合并 relay 与 notice | 无 Router 层；只有 Agent inbox 的 next-step 合并 | 原型部分实现，机制与文章不同 |
| Inline 与 Spill | §3.3（前文:109-119） | 部分：字符预算与资源分页；依赖宿主 compaction 与 tool-result-pruner | compaction 默认启用；spill 需配置开启 | 宿主代偿加窗口化 |
| Chain of Recall | §3.3（前文:119-125） | 部分：资源页有 id 与 read 指针；无跳数、停止判据或精度 | session-query 有关系追踪与会话谱系；无 Trigger 引用图 | 两侧都是通用检索，不是文章协议 |
| 投机执行 | §3.4（前文:127-133） | 未找到实现证据；只有 observe/auto 接受模式 | 未找到实现证据；后台 job 需模型显式启动 | 未来方向，两仓均未找到实现证据 |
| 异步 ReAct | §4.1（前文:140-148） | 部分：前台 shell 5 秒转后台，job 工具由宿主提供 | 已实现：tool-jobs 默认装载，后台 job 完成会唤醒 owner | 宿主代偿；无文章命名的 start/stop 工具对 |
| 多信道交互 | §4.2（前文:150-157） | 部分：GitHub 加可选 Feishu；ack 限 100 词；无邮件与文档 | 部分：Web UI 与 GitHub review；无内建 IM、邮件、文档渠道 | 原型覆盖两类信道 |
| 计算与状态分离 | §5.1（前文:162-164） | 未找到实现证据：单机单进程 SQLite | 部分：append-only Session 日志与本地持久化后端 | 只有持久化 seam，无云端无状态计算 |
| 执行环境分离与 BYOM | §5.2（前文:166-177） | 未找到实现证据；work 目录在本机 | 反方向：SSH 让 Harness 留在本地、文件与进程去远端；无自动 provisioning、reconnect 或 replay | 不是端侧 daemon 的同构实现 |
| Watchdog | §6（前文:179-187） | 未找到 Agent 级实现；HealthBoard、RetryHealth 与 hourly check 不等于 Watchdog | 未找到 Agent 级实现；只有 schedule 定时提醒与 guard 重复提醒 | 两仓均未找到实现证据 |
| 长程记忆 | §8.1 开放问题（前文:224-226） | 未找到实现证据；`memory.ts` 是测试用内存仓储 | 未找到内建实现；扩展手册把 Memory 列为 section provider 加 tool 的自建组合（`references/deepseek-harness-0.2.1-rc.5/docs/cookbook/extension-cookbook.md:126`） | 未来方向 |
| Session 持久化与崩溃恢复 | §5.1（前文:162-164） | 已实现（本地）：SQLite WAL 加 resume 中断 Assignment | 已实现（本地）：append-only 日志、单写者、崩溃重建 interrupted turn | 持久化已实现，云端分离未实现 |
| 调度优先级、抢占与预算 | 未直接主张；只讲 Router 批处理与直通 | 部分：maxWorkers 默认 3，人消息可用额外 1 个 slot；launch FIFO；无优先级与抢占；未找到任务级 token 或费用预算 | 部分：每 owner 最多 10 个 job，满额失败；agent loop 有 maxParallelToolCalls 与 cancel/steer；无内建 turn budget | 两侧都只有局部并发控制 |
| 权限、审批与 sandbox | §8.4 提出风险，未给权限模型 | 部分：allowlist、admission、Mandate、revalidation；但两个 preset 以 danger-full-access 与 operator OS 用户运行 | 部分：sandbox 约束文件效果，allow/deny/ask 审批 | 授权逻辑可参照，执行隔离不足 |
| 凭据不进上下文 | §8.4（前文:246-248） | 部分：Setup 移除凭据形状环境变量，worker 用 gh 与 lark-cli shim；但 worker 可读 home 与绝对路径程序 | 部分：credential seam 只存引用，外部内容标 untrusted；无通用 taint 边界 | 都未达到「完全不接触凭据」 |
| 多租户与 A2A | §8.3 开放问题（前文:236-240） | 未找到实现证据；单仓库、单实例、单租户 | 未找到实现证据；subagent 与 Agent Team 是实例内协作 | 两仓都没有租户隔离或跨实例协议 |
| 上下文边界 | §2.2 与 §8.3（前文:68-74,236-240） | 部分：Router 与每 Ticket Executor 各自 Session 与目录；worker 只读自己的 Ticket、Thread、Trigger；context-only 订阅不授 follow-up 权 | 部分：subagent 可 fresh 隔离或 fork；Agent Team 成员有独立上下文但共享工作区 | 原型 Ticket 级读权限最接近文章边界 |

## 数字复核

| 指标 | 前文 | 图解 | 判定 |
|---|---|---|---|
| 四臂配置、约 300 条消息、约 20 个工作请求、5 次、1/4 缩放、计时器替代编码 | 195-203 | 实验小节 | 一致 |
| Super-agent p50 与 p95 | 12.4 / 15.7（206） | 12.4 / 15.7 | 一致 |
| 去直通臂 | 只写「完成时间基本一致」（208） | 12.6 / 15.5 | 前文无具体值 |
| 中性提示单 Session | 只写 p95 29.5、5 次零委派（206） | 20.4 / 29.5 | p50 仅图解 |
| 优先委派单 Session | 只写「有所缩短但整体仍慢」、4/5 委派、1/5 自执行（206） | 13.8 / 29.0 | 具体值仅图解 |
| 读缓存 token | 2323 万到 3177 万（208） | 2323、3177、605、1082 万 | 前两臂一致，单 Session 两臂仅图解 |
| 决定数增幅与 token 增幅 | 约 30%、约 37%（208） | 约 30%、约 37% | 一致；3177/2323 复算为 36.8% |
| 7.2 到达率、batch、请求耗时、每决定耗时 | 1 到 40 条每分钟、1.0 到 2.8、2.5 到 3.9 秒、6.4 到 1.6 秒（212,216） | 同 | 文本一致，但内部算术不一致 |
| 95% 完成 | 无 | 15.7 对 29.0 到 29.5 | 仅图解，是另一口径读数，不能当前文原文；是否为 p95 取决于跨运行聚合方式 |
| 模型名称、版本、温度、上下文窗口 | 无 | 无 | 两文均未披露 |

### 效应量与算术

- 对优先委派臂：p50 12.4 对 13.8，快 1.4 分钟，约 10.1%；p95 15.7 对 29.0，低约 45.9%；读缓存 token 2323 万对 1082 万，约 2.15 倍。
- 对中性臂：p50 12.4 对 20.4，快约 39.2%；读缓存 token 2323 万对 605 万，约 3.84 倍。
- 3177/2323 = 36.8%，与「约 37%」一致。
- 7.2 内部算术不一致：1 条每分钟、batch 1.0、请求 2.5 秒时，2.5/1.0 = 2.5 秒每决定，不是 6.4；40 条每分钟、batch 2.8、请求 3.9 秒时，3.9/2.8 约 1.39 秒每决定，不是 1.6。若 6.4 与 1.6 是另一口径（含排队、多次 LLM 调用或不同运行），该口径未定义。
- 按 1.6 秒每决定，吞吐约 37.5 次每分钟，低于 40 条每分钟的到达率，稳态队列会发散；按 2.8 与 3.9 秒，容量约 43.1 次每分钟，40 条每分钟时利用率约 93%，已接近饱和，不是「远未触及瓶颈」。

### 统计效度

- 每臂 5 次运行、每次约 20 个工作请求；p95 在 n=5 时由第 4、5 次序统计量主导，优先委派臂的 p95 29.0 由 5 次中 1 次自执行决定，中性臂的 p95 29.5 由 0/5 委派决定。
- 没有方差、标准差、置信区间、显著性检验或任务级配对；「显著优于」是修辞，不是统计结论。
- 曲线是 5 次运行均值；跨运行聚合方式未说明：按任务合并最多约 100 个样本，按 run 先算再平均则有效样本接近 5。
- 20 个任务每次时，95% 完成对应 19/20；尾部一个任务即可改变结论。
- 单 Session 两臂的提示词不同，Super-agent 两臂没有提示词变体；没有 plain single-session 基线；架构效应与提示词、模型选择、bundle 调优未分离。
- 编码工作由计时器替代，1/4 缩放让消息间隔与工作时长变小而模型延迟不变，绝对完成时间不能线性外推到 1 倍场景；模型名称与版本未披露；7.2 的 Worker 是 Mock。

### 能支持与不能支持

- 能支持：在该合成、1/4 缩放、计时器替代编码的负载下，完整组合的完成时间低于受测的单 Session 加 subagent 两臂；订阅直通降低 Router 决策与读缓存 token，端到端时间基本不变；Thread 级批处理在 1 到 40 条每分钟、Mock Worker 下提高 Eval 吞吐。
- 不能支持：统计显著性、跨模型普遍性、真实代码质量或生产力；生产规模容量与「一个 Router 够用」；6.4 到 1.6 秒的精确收益；每成功任务成本或美元成本；Watchdog 有效性、Chain of Recall 精度、投机执行价值、存算分离收益；长期稳定、多天 soak、A2A、多租户与安全隐私。

## 第一轮复核状态

| 编号 | 第一轮关键发现 | 第二轮状态 | 说明 |
|---|---|---|---|
| 1 | 原型是改编切片，不是文章实现 | confirmed | README 与前文 258 一致。 |
| 2 | 准入链是原型最完整的控制面切片 | confirmed | 补 14 个应用工具加 7 个宿主工具；并发只有 worker slots、effect FIFO 与 Eval 超时。 |
| 3 | 单常驻 Router 是结构事实 | corrected | 结构事实只覆盖单 Session 与单写者；Router 不执行是提示词与 `noWait` 约定；默认模型未按角色分化。 |
| 4 | 文章 Router 级批处理降级为 Thread 级 | corrected | Thread 级 Eval 批处理为真；主 Session inbox 也会在下一步合并 relay 与 notice；没有跨 Thread 自动合并；文章 7.2 指标不可复现。 |
| 5 | Router 可见性保留但推送摘要 | corrected | 只有 gate 判为可受理的批次才投候选卡；gate 全拒只记 Decision；主 Session 可按需读全部记录；推送限于 candidate、follow_up、worker_report、worker_attention 等有限事件；bot 消息仍独立进 Eval。 |
| 6 | 订阅直通已实现且更硬 | confirmed | 补三个回 Eval 的出口与 bot 例外。 |
| 7 | 上下文没有统一引擎 | confirmed | 补字符常量与无 token 记账。 |
| 8 | Chain of Recall 未找到实现 | confirmed 与 partial | 稳定 ID 与 read 指针存在；缺跳数上限、停止判据与精度指标。 |
| 9 | 状态真相是聚合快照 | confirmed | 九张表、SAVEPOINT、事务内入队、提交后执行。 |
| 10 | 恢复是进程级重启加提示词 | confirmed | 未 settled 的运行中 Assignment 重启并注入 recovery note；已 settled 保留 Session。 |
| 11 | 授权单位是文本 Mandate | confirmed | scope 可经 ticket 读取；explicit assignment 不含 scope 与 intent_evidence。 |
| 12 | 注意力治理是三道代码闸加提示词 | corrected | 准入分强度与 accept mode；Decision 代码含 legacy reopen；100 词范围精确到 ack 与 Feishu；全双工由宿主 job 代偿；异步默认状态可能是版本或口径差异，未定。 |
| 13 | 原型 Eval 与 Gate 和 RSI 同名不同义 | confirmed | 跨文档引用必须加「准入研判/准入闸」或 Admission/Assess 限定。 |

## 未覆盖代码面

| 面 | 第二轮读到的当前实现 | 证据 | 未验证 |
|---|---|---|---|
| sources | GitHub 以轮询为主：notifications、Issue 与 PR、评论、绑定 PR 的 CI、订阅 Thread，用 agent 的 gh CLI，cursor 与 14 天 poll horizon。Feishu 用 lark-cli 事件监听与历史补读，支持图片与成员同步。 | `src/sources/github*.ts`、`src/sources/feishu*.ts`、`src/sources/poll.ts`、`tests/sources.spec.ts` | 真实限流、通知分页、PR 与 CI 竞态、长连接重连、真实 CLI 输出差异。 |
| panel | React client 加 loopback management HTTP API；same-origin 检查；覆盖 overview、source、trigger、eval、execution、thread、ticket、settings、prompts。 | `src/app/http.ts`、`src/client/*`、`docs/007-architecture.md:384-398` | 真实 DSH UI、浏览器 E2E、插件槽位加载。 |
| deployment | Setup 用 DSH subprocess 探测 gh 与 lark、写 worker-bin shim 与 worker-gitconfig；服务脚本用 Python 与 tmux 管理 profile；迁移只支持 schema 10 到 11。 | `src/deployment.ts`、`src/app/setup.ts`、`src/infra/environment.ts`、`scripts/dsh-superagent`、`src/app/migration.ts` | 真实 tmux、PATH 与 shim 竞态、POSIX 假设。 |
| tests | 59 个 spec 文件（48 个 `.ts` 与 11 个 `.tsx`），835 处 `it` 或 `test`；runtime 用模拟 DSH host，sources 用 fake CLI，panel 用 fake API。 | `docs/007-architecture.md:402-448`、`tests/fixtures/*` | 真实 GitHub 与 Feishu 联调、性能基准、多天 soak。 |
| migration | `SCHEMA_VERSION=11`、`OLDEST_SCHEMA=10`；只支持 schema 10 到 11，旧库直接拒绝。 | `src/app/migration.ts`、`tests/migration.spec.ts` | 降级、更老 schema、多版本升级链。 |
| DSH 集成 | engines 是 `^0.2.1-alpha.2`，lock 是 alpha.2，docs 安装 rc.3，参考实现是 rc.5；测试用模拟 host。 | `package.json`、`pnpm-lock.yaml`、`docs/006-deployment.md`、`tests/fixtures/host.ts` | 原型在 rc.5 上真实装载与运行；三者未对齐。 |

## 复核结论

- 第一轮 13 条关键发现没有一条被推翻；8 条确认，4 条需收紧措辞（第 3 条结构事实的范围、第 4 条批处理层级、第 5 条候选卡投递条件与可见性、第 12 条异步默认状态与 100 词范围与准入分类），第 8 条为部分确认（ID 与读取指针存在，召回策略与精度指标缺失）。
- 效应量修正：对优先委派臂 p50 约快一成、p95 约低四成六、token 约 2.15 倍；对中性臂 p50 约快四成、token 约 3.84 倍。7.2 的 6.4 到 1.6 秒与其自身数据不一致，40 条每分钟约 93% 利用率。
- 五个模块不在同一抽象层：第 2 至 4 节是 runtime 结构，第 5 节是部署属性，第 6 节是运维控制回路；公开原型只实现前三类中的一部分，仍能作为产品运行。
- 来源判定：图解文章是二次解读，重叠数字是同源转述一致，不是独立复核；前文是原始措辞来源，但仍是 article-only。
- RSI 映射修正：v1 §3 已有 12 个对象；Grant/Mandate、Subscription、Delivery/Ownership、policy_version、ExecutionEnvironment 是候选新增，需架构评审；Context Engine 已在 v1 §5.3，原型的字符常量是参照不是缺口；RSI 的可版本化资产面包含 prompt 与 skills，但没有 EvalContract、Proposal ledger、Gate 与 Rollback。

## 适用边界

- 本文是证据与复核文档，不是决策文档；对 RSI 的含义均为候选参照，不构成已定选择。
- 前文、图解与知乎是 article-only 与 practitioner 材料；前文数字只说明作者报告了什么，图解数字是二手转述，不升级为事实。
- 前文 URL、作者与编辑时间来自 2026-11-01 的页面读取；全文不随仓库分发，本文只保留短引与行号。
- 图解发布于 2026-10-31 20:48、修改于 2026-10-31；前文编辑于 2026-11-01 10:43；「前文独有」与「图解独有」只对当前文本成立。
- 原型是 commit 6337fc8 的公开改编版，README 明确非官方产品、not identical、部分设计未实现；本文不把「未找到实现证据」写成「内部版没有实现」。
- 原型与 DSH 均为只读静态审计；未运行代码、未安装依赖、未做故障注入、未做多天 soak、未做真实 GitHub 与 Feishu 端到端。
- DSH 事实对 0.2.1-rc.5 有效；原型 engines 为 alpha.2、docs 安装 rc.3，三者未对齐。
- 知乎三答为个人经验或概述，没有任务集、指标、代码或预注册；第二篇的「几乎相同」是定性模式判断，不是数值复现。
- 本文只覆盖前文、图解、知乎、原型 commit 6337fc8 与 DSH rc.5；其他版本、其他宿主与内部实现不在证据面内。