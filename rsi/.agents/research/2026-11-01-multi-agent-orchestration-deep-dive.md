# 多智能体编排与协作深度研究

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：基于 40 个参考仓库与 47 篇语料，研究多智能体编排、角色分权、跨 Agent 资产分发与协作，并给出 ORSI 的边界与候选设计，不是已定决策。

> 范围变更（2026-11-01）：创始人决定 ORSI 同时实现完整 Agent runtime。本文「ORSI 不做用户任务编排器」的边界结论已被取代；编排模式、角色分权与裁判隔离的机制证据仍然有效。见 [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)。

## 问题

ORSI 的第二重点是多智能体编排与协作。本调研回答：

1. 多智能体系统的可迁移部分是什么：拓扑、运行时，还是围绕模型决策的机械契约？
2. 计划、调度、判定、恢复、预算、人类 gate 分别应放在哪一层？
3. 角色如何分权，裁判如何隔离，失败如何关闭？
4. 跨 Agent 的 skills、rules、hooks、MCP 与 memory 如何分发、降级、卸载？
5. ORSI 应做编排层，还是只做改进层；边界在哪里？

## 方法与来源

- 编排：Workflow 运行 15 个 agent。多智能体方向 3 个子课题各一个深度分析 agent 与一个独立核验 agent；M1 与 M2 首轮以结构化 schema 完成，M3 因 schema 解析失败改用 Markdown 补跑；最后做主题综合与 ORSI 交叉映射。
- 材料：`参考项目/` 当前 40 个克隆仓库，版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；47 篇语料见 [微信 Agent 语料目录](2026-10-31-wechat-corpus-catalog.md)；RSI 方向见 [RSI 深度研究](2026-11-01-rsi-deep-dive.md)，背景见 [Agent 工作流与 RSI 生态调研](2026-10-31-agent-workflow-and-rsi-landscape.md)。
- 证据等级：code-confirmed、paper、article-only、inference；核验 agent 会尝试推翻分析，标出代码路径不存在、文档不支持或把研究代码当产品的地方。
- 未运行任何克隆仓库的代码，未在真实用户任务上验证；本文是候选设计与证据清单，不是效果结论。

## 结论

### Thesis

多智能体编排中真正可迁移的部分，是围绕模型决策的一层机械契约，而不是系统拓扑或运行时实现：模型产出计划、任务与判定，运行时用类型化工单、冻结账本、独立裁决、失败关闭门禁、预算与并发闸、人类 gate，把这些输出约束成可恢复、可审计的运行事实。

四套编排系统没有一套把并发、配额、许可、状态转移交给模型，但也没有一套把计划与判定完全移出模型：Raven 的 DAG 由宿主模型提交，judge 是模型调用且默认继承同模型；Agno 的 TaskList 与 goal_complete 由 leader 模型声明；HiRoute 的难度与胜任度由决策模型判定。

因此 ORSI 的候选结论是：不做用户任务的编排器，但内置一个只读的运行事实信封和一个把宿主当黑盒的评测驱动；Workflow 与 Skill 是被评测的资产，不是 ORSI 的运行时。M1 原 thesis「六个职责都不在模型里」已撤回：硬控制在运行时，计划与判定内容仍由模型产出，再由契约约束。

### 编排模式与职责

- **计划**：Raven 用类型化 DAG 工单与派发前校验；HoH 用 Planner、Developer、QA 角色 FSM；HiRoute 用 Task、Run、Attempt 与每轮路由；Agno 用控制流原语与团队模式。计划内容是模型产物，但节点 id、路由、预算与权限由运行时约束。
- **调度**：并发、配额、许可、状态转移在调度边界，不交给模型。Raven 共享 dispatch gate 默认 8，每会话滚动小时 30 次派发；HiRoute worker 10 到 1000、depth 1；HoH 与 Agno 几乎没有 token 或费用预算。
- **判定**：判定与执行分离，但 judge 仍是模型调用。Raven 普通节点 judge 超时、异常或未调工具时 fail-open 为 accomplished，只对 TypeError 与决策节点 fail-closed；Agno 的 goal_complete 由模型自报。判定受契约约束不等于判定可靠。
- **恢复**：恢复能力来自记录，不来自 Agent 记忆。Raven 把整份已填 spec 快照写入 JSON 原子替换，60 秒心跳、300 秒判 stale，跨进程可 resume；HiRoute 的 Run 记录 ordinal、continued_from、幂等键、admission、permit、deadline；HoH 的 resume 只取最近一个 returncode 0、trial_valid 的 loop。新 attempt 不得复用旧节点 id，半成品不计入。
- **预算**：四层预算（attempt、job、day 或 round、candidate total）应在调度边界执行，每条记录 `enforced_by`，被拒提案与未执行图零成本。
- **人类 gate**：Agno 显式定义 on_reject、on_timeout、on_error 与 max_retries；步骤级 gate 过密会造成 gate 疲劳。候选做法是只在资产应用、评测作业启动、高风险 TOOL_CONFIG 三处设 gate。

### 角色分权、评估与安全

- **角色可见性矩阵是设计提案，不是跨项目事实。** RSIAgent 是最强的机械隔离样本：用 `hide_actor_memory` 与 `private_paths` 隐藏 Actor 私有记忆与日志，Verifier 只读，effect isolation 与 rollback mirror 回滚自身副作用，Actor 独占写记忆，Host 只搬运、归档与审计，波次内 fresh VM 互不可见，全部 valid verify 后串行提交。
- **反例同样重要。** Raven 的 owns 与 appends 是停止后按 diff 还原，不是写前拒绝；HoH 的 public-only 只在 `policy.py` 定义而未被引用；AGENTS.md 文字只算提示，不算边界。角色分权只有机械强制才成立。
- **裁判白名单与隔离是第二道防线。** Judge 只应拿候选产物、任务输入、可观测证据；排除提案理由、其他候选、实现者私有推理、gold 与 evaluator 源。同源模型是默认风险，异构只是增强；同模型时必须 fresh context 加人工 L2，并记录 model、version、prompt hash。
- **失败关闭与四态判定。** PASS、FAIL、UNVERIFIED、UNSCORED 四态；基础设施错误与候选失败分开，UNSCORED 不进均值、不算 0；门禁 fail-closed；确定性检查优先于 LLM judge。
- **trust-at-dispatch 是候选实现，不是普遍事实。** eve 模板从本地显式信任源盖章，不从模型可读文本推导；无人值守只产 draft；predicate 返回 not-applicable、user-approval、denied；TOOL_CONFIG 默认 L3。ORSI 需要自己的本地信任根，不能假设签名 webhook 或云身份。
- **改进层可作为独立消费者，但有不可变内核。** Raven Evolver 是独立工具，把 Raven 当库消费，评估 benchmark 候选人，`path_guard` 把 memory_engine 与 skill_hub 标为 immutable。这是 ORSI 最接近的结构先例，也是最清晰的边界警告。

### 跨 Agent 资产分发与协作

跨 Agent 分发的真正难点不在「把文件写进目录」，而在三件事：同一份内容要被多个异构 harness 各自承认；做不到时显式降级而不是猜；卸载时只删自己写过的字节、不碰用户改过的字节。

本轮样本给出四类机制，不能合并成一种范式：

- **中央库加链接**：SkillsGate 先写 canonical，再给每个 agent 目录建 symlink，失败回退 copy，全局 `.skill-lock.json` 记来源与时间；覆盖面主要是 skills。
- **共享根加自注册**：SkillCorpus 让宿主共读共享根，各宿主启动时把绝对路径写进 `registry.json`，`enabled` 归用户，读写失败 fail-open；它已有 host-e2e 覆盖「A 安装、B 检索、A 卸载、B 不再命中」，ORSI 不应重复这个实验，应补并发写与中途崩溃。
- **中立源加渲染器**：teamai 只存工具无关的 Markdown，pull 时按目标渲染（Cursor `.mdc`、Qoder `trigger: glob`、Kiro steering、Copilot `.instructions.md`），push 时只回写正文；交付账本用 sha256 判断成员编辑。
- **每宿主原生清单或工件**：superpowers 把 per-harness manifest 提交在仓库里，不修改用户 home；spec-kit 用 Python integration 子包声明 config、registrar、事件映射；Hermit 把 adapter 导出成 `CLAUDE.md`、`AGENTS.md`、`.mcp.json` 与 roles 工件。三者机制不同，ORSI 要选的是分歧，不是把它们当成同一种。

修正后的分发矩阵如下；`?` 表示源码只到 assumed、source 或 unknown，不能当 verified：

| 资产 | Claude Code | Codex | DSH | Qoder | WorkBuddy |
|---|---|---|---|---|---|
| skills | `.claude/skills` | `.codex/skills` 与 `.agents/skills` | `.dsh/skills` 与 `.agents/skills` | Qoder Desktop 0.4.11 已装；skills 根待手测；IDE/CLI 未装 | 待实机；5.7+ 用 `.workbuddy-ai/` |
| rules | `.claude/rules` | 用户级 `AGENTS.md`；项目级走 hook | 用户级 `AGENTS.md`；项目级 session-start hook | `.qoder/rules` | `.workbuddy/rules`（assumed） |
| hooks | `.claude/settings.json` | `.codex/hooks.json` | `dsh-hooks` 适配器 | `.qoder/settings.json` | `.workbuddy/settings.json`（assumed） |
| MCP | `.mcp.json` 或 `.claude.json` | `.codex/config.toml` | `dsh-mcp-client` | Qoder settings（Claude 格式） | 首存在读三个候选文件（buddy） |
| memory | native memdir：`MEMORY.md`、`~/.claude/projects/<slug>/memory/` | `memories.use_memories` 默认 true，可关 | 第三方 memory MCP，不是内建子系统 | 待核实 | 待核实 |

需要特别记住的校正：

- teamai 的 `NONE` 表示「teamai 不在此构建」，表示工具本身没有该能力的是 `—`。DSH 有 `packages/subagent/*` 与 `packages/mcp/mcp-client`，不能把 `dsh.agents: NONE` 与 `dsh.mcp: NONE` 读作能力缺失。
- 只有 teamai 与 spec-kit 用内容哈希判断卸载；SkillsGate 按名字递归删除，SkillCorpus 按 identity marker `rmtree`。把「字节账本」说成四者共同点是错的。
- `.agents/skills` 已是事实上的跨 harness 共享目录：Muse、Codex、spec-kit 的 DSH 都读它。它只是发现路径，不是跨 Agent 记忆。
- superpowers 的 manifest 是提交在仓库里的，不是安装时生成；只有 Muse 枚举 15 个 skill，Claude plugin 既无 skills 也无 hooks；Muse 的 session-start 输出嵌套 `hookSpecificOutput.additionalContext`，与 Claude Code 同形，只有 Copilot 或未知平台走顶层 `additionalContext`。
- Qoder 要分 Desktop、IDE 与 CLI：本机 0.4.11 是 Qoder Desktop（`com.qoder.app`），不是 IDE 或 CLI；Desktop 的 skills 根与 hook 投递待手测，IDE 与 CLI 均未安装。WorkBuddy 5.7+ 有新根 `.workbuddy-ai/`，旧矩阵只写 `.workbuddy/settings.json` 会漏掉升级迁移面。
- EverOS 的路径是 `<app_id>/<project_id>/users/<uid>/`，`app_id` 是宿主常量；同一仓库的 worktree 共享 project，但跨宿主默认不共享记忆。Raven 0.2.6 源码里找不到「共享组记忆」，不能把它当已实现机制。
- HL-Mem 对 `config.version` 有窄范围 latest-wins；默认冲突是 `l0_only` 与 `manual_required`，内置 LLM conflict judge 已退役。把「灰区默认交给 LLM 审计」当仲裁层是错的。

协作方面，任务上下文不共享，只共享产物：Raven 的 DAG 里 agent 之间不对话，只通过「节点等于工单加输入绑定加输出落文件」交换；一次调用流动工件与异步记忆记录，记忆不阻塞下游。仲裁分四层：文件层用哈希判归属，命名层用 `NamespaceConflict` 或「一个 stage 只能有一个属主」，任务层用独立 judge，记忆层用不可变 Event 加可 supersede 的 Claim。

### 项目对比

| 项目 | 机制 | 证据强度 | 对 ORSI 的契合度 |
|---|---|---|---|
| Raven | 类型化 DAG、独立 judge、stint 快照、evolver 基线/回放/sealed | 高 | 高：运行事实与恢复；不做编排 |
| HarnessOfHarness | Planner、Developer、QA 角色 FSM、冻结快照验收、证据包 | 高 | 高：角色分权与证据；运行时不可搬 |
| HiRoute | Task、Run、Attempt、幂等键、permit、精确续跑、路由与胜任度 | 高 | 高：运行信封与预算；不做路由层 |
| Agno | 控制流原语、团队模式、HITL 状态机 | 高 | 中：gate 设计；不引入框架 |
| RSIAgent | Actor、Verifier、Curriculum、波次屏障、冻结记忆 | 高 | 高：评测协议；VM 运行时不可搬 |
| spec-superflow | 评审范围 base..head、报告 sha256、verified 与 accepted-risk | 高 | 高：Gate 与证据；状态机不进 Core |
| spec-kit | integration 子包、manifest SHA-256、ownership、catalog | 高 | 高：Adapter 与卸载 |
| Harbor | FailureCause、error_policy、retry/grade/reward 分离、regrade | 高 | 高：评测可信度 |
| teamai-cli | 能力矩阵证据等级、中立源渲染、交付账本、版本探测 | 高 | 高：CapabilitySet 与卸载 |
| SkillsGate / SkillCorpus | canonical + symlink、共享根 + 自注册 + fail-open | 高 | 中：分发与注册 |
| superpowers | per-harness manifest、session-start 注入、技能 TDD | 高 | 高：清单与注入 |
| Hermit | adapter spec、host deploy、global settings 不改 | 高 | 高：适配器生命周期 |
| Vercel/eve 模板 | trust-at-dispatch、approval predicates、artifact ID、draft 上限 | 中高 | 高：Governor 设计；运行时不可搬 |
| Anthropic SDLC Playbook | intent/spec/plan/diff/review 产物链、20 到 50 条 eval 进 CI | 中（方法稿） | 高：评测触发与产物；非实现 |

### 对 ORSI 的采纳建议

- **两层边界（候选）**：用户任务平面交给宿主；ORSI 只拥有自己的评测、提案、监控作业，可在隔离命名空间内持有状态、重试与一次性 workspace，但不得写回宿主任务状态。
- **TraceEnvelope v0（候选）**：先落 RunAttempt、Session、ArtifactRef 三层，TaskRef 与 Workspace 按填充率证据增加；原生 ID 原样透传，缺失字段标 unknown 与 confidence，禁止铸造 ORSI 主 run id；另加 isolation_level 与 provenance。
- **Eval job store**：整份 spec 快照、attempt 目录、四态状态、心跳与 stale、幂等键、continued_from；resume 不复用旧 attempt id；半成品不计入。
- **四态与 UNSCORED**：PASS、FAIL、UNVERIFIED、UNSCORED；基础设施与候选失败分开；UNSCORED 不进均值、不算 0；门禁 fail-closed；确定性检查优先于 LLM judge。
- **证据包**：候选树与基线树 sha256、任务集版本、eval run id、环境指纹、judge 三元组；报告只读、非空普通文件、可校验。
- **内部角色 charter**：Improver 可写候选不可写 Canonical；Evaluator 只读候选与证据；Governor 只审批；Applier 独占 canonical 写入；charter 只能收窄不能扩权。
- **trust-at-dispatch 与事务化 apply**：从本地显式信任源盖章；无人值守只产 draft；TOOL_CONFIG 默认 L3，v1 禁止自动应用；apply 走 stage、validate、atomic swap、rollback，内容哈希区分受管与手写文件，审计 append-only。
- **Workflow 资产模板**：Raven 三问（独立性、交接、专长）、迭代即串联多图、节点 id 会话唯一、优先传路径、决策节点 routes 由 judge 选、brief 三规则；v1 只做声明式，可执行 step 单列 primitive。
- **资产分发**：每宿主原生清单加中性源渲染，中性源为真相；`.agents/skills` 作为发现路径纳入探测，但不承诺跨 Agent 共享记忆。
- **Memory 写入治理**：单 writer、NO_ENTRY 证据门槛、owner、scope、expires_at、supersedes、conditions；草稿丢弃，完成的学习才提升。

### 避免

- 在 Core 里做 DAG、team、workflow 运行时、node 或 step 执行器、任务队列或 workspace 管理器。
- 照搬 spec-superflow 的 schema v2 加 receipt 加 guard 加 legacy 整套状态机，或 RSIAgent 的 QEMU/VM 隔离与 research benchmark 管线。
- 把 prompt 与 AGENTS.md 规则当强制边界；对门禁使用 fail-open judge 或模型自报完成；用 ORSI 主 run id 覆盖宿主身份。
- 把五层信封、四态、Workflow v1 当成已定决策（分别对应决策 #8、#9、#11）；假设一定有异构 judge 或云沙箱；自动应用 TOOL_CONFIG 或不可回滚的外部副作用。
- 用 Raven MAOB、HoH 52.25%、HiRoute 91.69% 等二手或厂商数字作为 ORSI 效果证据；同一资产跨 Agent 只报一个总分；对每一步加人类 gate。
- 把可执行脚本混入声明式 Workflow v1 分发；把市场或中心化 SkillHub 写成已决定不做，路线图 P4 仍包含它们。

### 实验

1. 信封填充率 spike：10 条 Claude Code 加 10 条 Codex 真实会话，逐字段记录来源、填充率与人工成本；通过标准为至少三层 80% 可填。
2. 三宿主装、卸、回滚：Claude Code、Codex、DSH 各装 no-op skill 与 hook，验证配置回基线、ORSI 与用户字节可区分、新会话自动注入；再做 A 装、B 检索、A 卸、B 不再命中，补并发写与中途崩溃。
3. Workflow 资产 A/B：baseline、角色分权提示、DAG 与交接提示三臂，10 到 20 个用户任务配对跑两遍，双宿主各一次，预注册并报告 CI。
4. Judge 策略实验：fail-open、fail-closed、UNVERIFIED、确定性优先四臂，注入已知好坏候选，要求 false accept 不超过 5% 且不劣于人工基线。
5. 可见性泄漏测试：在 memory、handoff、日志、git 历史、env 植入 canary，grep judge 输入输出，目标零泄漏。
6. 崩溃恢复演练：中途 kill，验证心跳 stale、从最近有效 attempt 续跑、半成品不计入、宿主 run 如实记为 unknown。
7. Regrade 实验：只改 evaluator 重评 recorded trials，确认 agent 不重跑、分数变化可归因。
8. Artifact red-team：setuid、symlink escape、hardlink、graded file 内 prompt injection，目标零逃逸。
9. 跨宿主可移植：同一资产注入双宿主，比较行为矩阵与方差，要求可安装且卸载无残留。

### 开放问题

- 两层边界是否成立：ORSI 只拥有自己的评测、提案、监控作业与只读信封，不碰宿主任务状态？若成立，架构的 Scheduler 与监控/回滚要收窄，并牵动决策 #4 与 #8。
- 评测协议是否按证据包五元组与四态判定定稿（决策 #9）？无 grader 时 PASS 的代理信号如何组合。
- 自治等级是否重划：v1 是否完全取消 L0/L1 只留 L2/L3？TOOL_CONFIG 是否在 v1 一律禁止自动应用？
- Memory 是否承诺跨 Agent 共享，还是只做分区记忆与资产迁移？分区键用 user、repo 还是 agent（决策 #10）。
- 资产格式取每宿主原生清单加渲染层，还是统一 manifest 加降级（决策 #11）？Workflow 是否进 v1、可执行 step 是否单列 primitive？
- 共享记忆与多 Agent 协作是否进 v1：Raven 0.2.6 找不到「共享组记忆」，EverOS 跨宿主默认不共享，目前没有可信效果证据。
- WorkBuddy 与 Qoder 的 hooks、MCP、memory 面证据最弱；实机探测结果见 [宿主能力探测与评测仪器化](2026-11-01-host-probe-and-eval-instrumentation.md)。

### 证据缺口

- 多智能体方向总体置信度 medium：M1、M2、M3 均已完成并核验，但 M3 的若干原始判断被核验推翻，分发矩阵已按源码更正。
- M1 原 thesis「六个职责都不在模型里」应撤回；正确说法是硬控制在运行时，计划与判定内容仍由模型产出、由契约约束。
- M2 的五角色可见性矩阵是 ORSI 的设计提案，不是跨项目事实；RSIAgent 是唯一实现较完整的样本，其余系统只覆盖一部分。
- M3 的「七项目没有基线、回放、回滚」被 Raven evolver 与 Hermit eval 推翻；ORSI 的差异应改为资产级 provenance、匹配基线评测与跨 Agent 降级/回滚的组合。
- 编排效果数字（Raven MAOB、HoH 52.25%、HiRoute 91.69%）来自二手文章或厂商口径，不能作为 ORSI 自身效果证据；且没有一套系统评过自己编排提示或角色配置对用户任务的因果效果。
- 多智能体综合在 M3 补跑前生成，交叉映射曾按「M3 缺失」标注；本文已把 M3 核验结果并入，但交叉映射的置信度仍为 medium。
- ORSI 的五层信封、四态、Workflow v1、市场与分发渠道全部仍在 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 中待定；本文是候选方案，不是仓库结论。

## 证据与出处

| 结论 | 主要来源 | 核验状态 |
|---|---|---|
| 编排的可迁移部分是机械契约，不是拓扑 | Raven `raven/agent/subagent/*`、HoH `hoh-lite/`、HiRoute `crates/`、Agno `libs/agno` | code-confirmed，M1 thesis 已修正 |
| 运行事实与恢复 | Raven stint JSON、HiRoute DelegationTask/Run、HoH resume | code-confirmed |
| 角色分权与裁判隔离 | RSIAgent `explore/commit.py`、`hide_actor_memory`、spec-superflow review range、Harbor error_policy | code-confirmed；五角色矩阵为设计提案 |
| 分发矩阵与证据等级 | teamai `src/tools.ts`、spec-kit `integrations/*`、superpowers plugin manifests、Hermit hosts | 核验后更正了 `NONE`、memory、Qoder、WorkBuddy 等行 |
| 字节账本与卸载 | teamai `delivered-copies.ts`、spec-kit `manifest.py` | code-confirmed；仅这两家 |
| 共享记忆与仲裁 | EverOS `docs/storage_layout.md`、HL-Mem `state_latest_wins.py`、SkillCorpus `registry.json` | code-confirmed；跨宿主共享不成立 |
| 效果数字 | Raven MAOB、HoH、HiRoute、Anthropic Playbook | 二手或厂商口径，不能作为 ORSI 效果证据 |

## 适用边界

- 本文基于 40 个参考仓库、47 篇语料与 15 个研究 agent 的静态阅读；没有运行多智能体系统，也没有在真实用户任务上验证。
- 多数参考实现是研究代码或厂商模板，不是产品；许可证与商用边界见 [SOURCES.md](../../参考项目/SOURCES.md)。
- 分发矩阵中的 assumed、source、unknown 不能当 verified；WorkBuddy 与 Qoder 的 hooks、MCP、memory 面需要实机探测，最新探测见 [宿主能力探测与评测仪器化](2026-11-01-host-probe-and-eval-instrumentation.md)。
- 编排效果数字来自二手文章或厂商口径，不能作为 ORSI 自身效果证据；ORSI 必须用自己的匹配基线实验证明。
- 本文的建议与 schema 均为候选，不是决定；五层信封、四态、Workflow v1、市场与分发渠道仍待 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 定稿。