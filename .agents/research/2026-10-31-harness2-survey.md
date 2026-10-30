# Harness² 深度调研

Type: survey
Status: current
Updated: 2026-10-31

一句话说明：调研 Google Research 的 Harness² 论文与开源实现，判断其两层递归方法能否作为 ORSI 的核心蓝图，并列出可借鉴项、产品缺口与落地建议。

## 问题

ORSI 的定位是不造 Agent、给现有 Agent 外挂一层 RSI。本调研回答四个问题：

1. 冻结模型、只改 harness 的 RSI 是否已被验证有效？
2. 在没有标准答案的开放任务流里，如何判断一次 harness 改动是否值得保留？
3. 任务级改进如何沉淀为跨任务、跨 Agent 的改进能力？
4. Harness² 的实现有哪些可以直接复用，哪些是研究管线专属、不能照搬？

## 方法与来源

- 论文：Harness²: Recursive Agent Harnessing for an Open World，arXiv 2610.14224v1（2026-10-09）。
- 代码：github.com/google-research/harness2，main@1cfe254（2026-10-14），Apache-2.0，无 tag 与 release；源码克隆在 `参考项目/harness2-1cfe254`，来源与版本见 [SOURCES.md](../../参考项目/SOURCES.md)。
- 阅读范围：`harness2/core/`（spec、tree、context、proposer、recursion、library、selection、prompts、schedule）、`harness2/substrate/`（opencode、codex）、`docs/`、`harness2/demo.py`，以及论文正文与附录。
- 本地验证：复制仓库到临时目录，用 Python 3.12 与 uv 安装，运行 `harness2-demo --output runs/demo --k 2`；两个任务全部完成，28 次执行、32 次编辑器调用，生成经验库与 EXPERIENCE.md。
- 二手材料：微信公众号导读文章（https://mp.weixin.qq.com/s/JQ-kJ96vQHKsHcf2c9JxIw），仅用于定位；本文结论以论文与代码为准。

## 结论

### 1. 总判断

Harness² 是 ORSI 目前最接近的方法论验证：它明确采用 Agent = Model + Harness、冻结模型权重、只改 harness 的设定，并在三个专业基准、四种模型与执行框架组合上取得一致提升。ORSI 的不自建 Agent、做可插拔 RSI 层方向成立。

但它是一个研究管线，不是产品：没有安装器、没有面向真实用户的 Agent 适配器、没有审批与权限、没有用户自有任务评测，也没有跨 Agent 的资产分发。ORSI 应复用其方法与工程分层，补齐产品化缺口，而不是把它的 benchmark 管线包装成产品。

### 2. 两层递归

任务级递归针对当前任务改进执行 harness H，输出后继 harness H'、执行记录 e' 与步骤记录 ξ（论文 Eq.1）。步骤记录包含参考执行、候选 harness 与探针、组合决策与后继执行。

Harnessing 级递归在任务结束后，把采用的 harness 与有证据支持的经验写入改进 harness R，指导后续任务的改进（论文 Eq.4）。

关键设计：每个新任务仍从公共初始 harness H0 出发，过去资产按需复用，不直接继承上一份高度定制的 harness（论文 §2.3）。这条规则解决越改越偏、把上一个任务的假设带进下一个任务的漂移问题，值得 ORSI 原样采用。

### 3. Propose–Probe–Compose

Propose：用当前 harness 先跑一次参考执行 e0，再沿两个方向提出候选。INV 方向处理通用执行问题（规划、工具使用、上下文管理、委派）；DOM 方向处理领域知识、流程与约束。两个候选由不同编辑角色产出，编辑角色在实现中是 Claude Opus 4.8 的 agentic 会话。

Probe：两个候选在同一任务、同一模型与环境配置下各跑一次，与参考轨迹对比行为差异：漏掉的步骤是否补上、工具错误是否减少、是否引入回归。

Compose：读参考执行、候选 harness、diff 与所有任务内证据，选择合并、改写冲突、采用其一或保留原 harness；组合后的 harness 也会实际执行，决策与证据写入步骤记录（论文 §2.2.1）。

关键点：证据是行为对比，不是正确性判定。这正好对应开放世界没有标准答案的约束，但也意味着它证明的是过程变化，不是结果正确。

### 4. 并行与顺序

并行递归：k 个参考执行；k 个 INV 与 k 个 DOM 候选；k 个独立组合会话共享完整证据池，各产出一个最终 harness。实现上一次群体更新，k 控制宽度（论文 §2.2.2）。

顺序递归：k 轮 Propose–Probe–Compose，下一轮基于上一轮 checkpoint 与累计证据继续改进；k 控制深度。

实现规模约为每个任务 4k 次 rollout 与 3k 个改进阶段，包含共享的参考执行（`core/recursion.py` 模块说明）。k=1 时跳过选择器，直接交付唯一最终件（`core/selection.py` 的 `trivial_selection`）。

论文结果：k 从 1 增到 5，并行与顺序都单调提升；并行在 k=5 时略高于顺序（论文 Figure 5）。

### 5. 八组件与运行时成本

| 组件 | 路径（OpenCode 表面） | 激活方式 | 作用 |
|---|---|---|---|
| C1 System prompt | `systemprompt.md` | 每次调用 | 角色与顶层流程 |
| C2 Guardrails | `guardrails.md` | 每次调用 | 跨任务的硬约束 |
| C3 Memory | `LongTermMEMORY.md` | 每次调用 | 域内长期事实 |
| C4 Tool guidance | `tool_descriptions/tool_guidance.md` | 每次调用 | 何时与如何使用工具 |
| C5 Subagents | `sub_agents/<name>/AGENT.md` | 按需委派 | 独立上下文的子任务 |
| C6 Skills | `skills/<name>/SKILL.md` | 按需加载 | 可复用工作流 |
| C7 Scripts | `scripts/<name>.py` | 按需执行 | 确定性操作 |
| C8 Plugin | `plugin/<name>.ts` | 工具循环内 | 无法被模型忽略的中间件 |

关键排序：always-on 文本（C1 到 C4）每次都进上下文，最贵；skills 按需加载；scripts 通过 bash 按需执行；subagents 使用独立上下文；plugin 或 hook 在工具循环内执行，无法被模型忽略且不占 always-on 预算（`core/prompts.py` 的表面说明）。

实证取舍：在已改进 harness 上做组件消融，去掉 skills 平均损失 5.3 分，scripts 损失 3.7 分，prompt 组损失 1.5 分；办公任务去掉 scripts 损失 7.4 分（论文 Table 6）。可执行资产比提示词更值钱。

### 6. 经验库

结构：每个 domain 一个目录；每条 entry 是完整 adopted harness 加 EXPERIENCE.md；INDEX.md 汇总，后续任务先读索引再打开相关条目（`core/library.py`）。

EXPERIENCE.md 字段：cue（情境形状，不是当前任务的具体事实）、lesson（可执行的改进操作，必须点名组件）、evidence（支撑该 lesson 的 edit rows 与执行对比）、confidence。edits 部分记录每个组件的 change、observed 与 verdict（helped、hurt、no observed effect、confounded）。

写入条件：只有执行对比支持时才写；证据不足时写 NO_ENTRY。采用本身不能证明一次编辑有效或可迁移（`core/prompts.py` 的 `experience`）。

作用域：benchmark、executor、mode、k、seed 隔离；任务在域内顺序执行、只读更早条目；每个 sweep 从空库开始（`core/library.py`）。

本地 demo 验证：ledger-1 产出对 `scripts/summarize.py` 的改动，去掉 `amount > 0` 过滤；EXPERIENCE.md 记录了 cue、lesson、evidence、confidence；ledger-2 运行时库中已有 1 条记录（`runs/demo/demo.json`）。

### 7. 工程分层

Method、Substrate、Benchmark 三条轴分离（`core/spec.py` 模块说明）：方法只依赖 `BenchmarkAdapter` 协议；substrate 提供 `SurfaceSpec` 与安装、运行能力；benchmark 只提供任务、执行、轨迹、交付物与评分。

SurfaceSpec 把 Agent 差异变成数据：OpenCode 表面有四个 always-on 文件、skills、subagents、scripts、plugin，always-on 上限 24,000 字符；Codex 表面只有 AGENTS.md、skills、subagents、scripts 与 hooks.json，always-on 硬上限 8,000 字符（`substrate/opencode.py`、`substrate/codex.py`）。

安装模式按 benchmark 适配：workspace_agents_md、home_dir_jinja、workspace_config、codex_root；同一套方法可在不同执行框架上跑（`core/spec.py` 的 `INSTALL_MODES`）。

验证在 rollout 之前：skill 必须有 description 与触发行，脚本必须存在且可编译，hook 必须是合法 JSON 与允许的事件，always-on 不得超限；无效提案重试一次，仍失败则继承起点并记录（`core/tree.py`、`core/recursion.py`）。

证据以文件提供：context/task.md、rollouts、deliverables、harness、library、pool；mission 只是短指针，避免把长轨迹塞进 prompt（`core/context.py`）。

其他工程细节：调用内容寻址缓存、审计留痕（mission、system、response、meta、workspace）、命名空间与 resume、成本账本、候选多样性用 line Jaccard 检测（`core/proposer.py`、`core/schedule.py`、`core/ledger.py`、`core/tree.py`）。

### 8. 实验证据

单步改进在三个基准上均优于各自初始 harness，最大提升为 WorkBuddy-Bench 11.5 分、JobBench 4.5 分、LAB Partial 11.8 个百分点（论文 Table 1、Table 2）。

k=5 并行递归在此基础上再提升 WorkBuddy-Bench 2.9 到 3.9 分、JobBench 3.0 到 4.2 分、LAB 2.6 到 6.7 个百分点。

弱模型受益更大：GLM-5 在 WorkBuddy-Bench 上经一步改进后，超过使用原始 harness 的 Gemini 3.5 Flash。

消融：去掉经验库损失 3.1 与 1.8 分；去掉通用与领域分工损失 2.9 与 3.7 分；去掉组合损失 1.6 与 1.9 分（论文 Table 3）。

直接改 harness 但不提供参考执行、候选探针与经验库时，Code 从 73.4 降到 63.2；k=5 经验库可恢复并带来提升（论文 Figure 7）。

跨 benchmark 经验迁移有小幅正收益：JobBench 库用于 WorkBuddy-Bench 的单步改进，增加 0.6、0.5、2.9 分。同一模型兼任编辑器与执行器时，测试的五个模型在三个基准上均有提升（论文 §4）。

### 9. 失败模式与局限

选择器可能挑到更差交付物：WB-code 上 95 分候选被 55 分候选取代，LAB 上覆盖更窄的候选从 54 降到 26。选择只对匿名交付物比较，不看产生它的 harness（论文 Appendix E.6，Figure 14）。

错误前提会在候选间传播：一条未经验证的键名规则或缓存假设导致多个候选一起出错；编辑器自己写的检查脚本沿用同一假设，反复报告通过。

任务外的编辑可能有效但没有评分收益：某案例写入 PDF 表单技能并验证 33 个值，85/132 步花在这里，但评分标准不读这些 PDF。

评测器崩溃会表现为失败；单次 rollout 的随机性使归因不稳；论文建议重复执行以区分编辑效果与结果波动。

成本是真实代价：需要额外执行与编辑会话，论文只给 token 曲线，没有统一的费用与端到端时延表（论文 Appendix F）。

经验库目前是简单索引，重复、过时内容的清理与按任务检索是未来工作；递归形态与预算预先设定，不能按任务难度自适应（论文 Appendix G）。

无真值保证：行为对比不能证明正确性，跨任务迁移也不是必然；这是方法边界，不是实现缺陷。

### 10. 对 ORSI 的映射

可原样采用的机制：

- 八组件 taxonomy 直接作为 ORSI 的 Artifact 类型与 Adapter 能力矩阵；每个 Agent 的 SurfaceSpec 声明哪些组件可写、何时进入上下文。
- 任务级 contrastive loop 作为 Core 的 RSI 闭环：参考执行、双候选探针、基于行为差异的组合。
- 经验库加 EXPERIENCE.md 作为 Harness 资产库与跨任务学习机制；采用完整 harness 而不是摘要，按 cue 检索。
- 每个新任务从 H0 出发、按需复用，防止把上一个任务的假设继承下来。
- 证据文件化加短 mission，对应 ORSI 的 Trace Collector 与 Context Builder。
- SurfaceSpec 数据化，对应 ORSI 的 Adapter 契约与 CapabilitySet。
- 验证前置与无效重试，对应 ORSI 的 Validator 与 Governor。
- 匿名选择，作为 ORSI 采纳环节的候选排序，最终采纳保留人工门。

ORSI 必须补齐的产品缺口：

- 真实 Agent 适配：Claude Code、Codex、DSH、Qoder、WorkBuddy 的 hooks、SDK、配置注入与真实会话轨迹；Harness² 只覆盖 OpenCode 与 Codex 的研究型 harness，且版本固定。
- 用户自有评测：真实任务没有 grader，需要用历史任务重放、用户纠正信号、交付物检查与人工审批组合。
- 治理：默认人工审批（L2）、预算、审计与回滚；Harness² 是无人工门的自动研究管线。
- 库治理：去重、陈旧经验淘汰、按任务检索与容量控制。
- 安全：密钥脱敏、权限边界、敏感数据不出本地；Harness² 的 grader-verdict tripwire 只是研究防泄漏。
- 分发：安装器、各 Agent 原生插件包、跨 Agent 资产格式与能力降级。

建议的 MVP 路径：

1. 选 Claude Code 作为首个真实适配器，用其 skills 与 hooks 定义 SurfaceSpec。
2. 先做离线回放：采集真实会话，任务级一步改进，人工审批，本地库。
3. 复用 Harness² 的核心数据结构与规则（harness tree、diff、validation、EXPERIENCE schema），按 ORSI 技术栈重写，不直接依赖其 benchmark 管线。
4. 评测先用小型任务集与交付物检查，不追求 grader；早期指标用人工采纳率与回归率。
5. P1 之后再引入并行与顺序预算以及自动选择；选择器只做候选排序，最终采纳保留人工门。

### 11. 不能照搬的部分

- benchmark 与 judge 专用的 prompt、评分逻辑与数据依赖。
- 固定 Claude Opus 编辑器、Vertex、OpenCode 与 Codex 版本绑定。
- Linux、Python 3.12 与大量外部依赖的研究环境。
- 无审批、无预算上限的自动应用。
- 把库当作唯一第二层递归的简化理解；论文实现中阶段指令与决策规则仍然固定，第二层递归主要是库更新（论文 §2.3、Appendix F）。

## 证据与出处

| 结论 | 论文位置 | 代码位置 | 本地验证 |
|---|---|---|---|
| 两层递归定义 | §2.1，Eq.1 与 Eq.4 | `core/spec.py`、`core/recursion.py`、`core/library.py` | demo 产出 library 与 EXPERIENCE.md |
| 八组件与激活方式 | §2.1 Figure 2、Appendix D.3 Table 5 | `core/tree.py` 的 SurfaceSpec、两个 substrate | demo 的 base harness 含 C1 到 C4 与 C7 |
| Propose–Probe–Compose | §2.2.1、Appendix H Prompt 1 到 4 | `core/prompts.py`、`core/recursion.py` | demo 的 inv/dom/agg 执行 |
| 并行与顺序 | §2.2.2、Figure 4 | `core/recursion.py` | demo 同时跑 agg2 与 seq2 |
| 匿名选择 | §2.2.2、Appendix H Prompt 5 | `core/selection.py` | demo 的 `select.*` 调用 |
| 经验库格式 | §2.3、Appendix D.2 | `core/library.py`、`core/prompts.py` 的 `experience` | 实际 EXPERIENCE.md 与 INDEX.md |
| 实验数字 | Tables 1 到 3、Figures 5 到 8 | 无 | 未运行 benchmark |
| 失败模式 | Appendix E.6、Figure 14 | 无 | 未复现 |
| 局限与未来工作 | Appendix F、Appendix G | 无 | 无 |

## 适用边界

- 本文基于论文与代码阅读，加上一次确定性 demo；没有运行需要 Vertex 凭证的 benchmark。
- 论文实验的执行器是 OpenCode 与 Codex 的研究型 harness，不是 Claude Code、DSH、Qoder 或 WorkBuddy 本体；WorkBuddy-Bench 是办公、网页与代码任务基准，不等于 WorkBuddy 产品。
- 代码版本为 1cfe254；上游没有 tag，后续 main 可能变化。
- 论文结论受限于三个专业基准与四种配置；对个人真实工作流的迁移效果未验证。
- Harness² 的自我改进边界是 harness 文件与经验库，模型权重、阶段指令与决策规则固定；不要把它理解为开放式自改代码系统。
- 许可证为 Apache-2.0，方法代码可复用；benchmark 与 third_party 各有自己的许可证，不能一并搬运。