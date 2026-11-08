# GLOSSARY — 术语表

本表统一工作区术语：**一概念一词**，用新词前先查、写进正文前先登记。条目格式：`**术语（英文）**：定义。_Avoid_: 易混叫法`；`_Avoid_` 只作命名指引，机器不查。

## 制度

**Curia（枢机院）**：本套文档管理制度的总称——两根布局、10 类文档、四句口诀与轻量自检脚本；定位为可移植到任何项目的文档管理方案。_Avoid_: 文档平台、知识库系统

**两根（two roots）**：受管文档的封顶布局——`.agents/` 装过程与过程产物，`docs/` 装外部事实、自由知识与现行标准。_Avoid_: 双目录方案

**四句口诀**：放哪的最后裁决——没做的→`plans/`、做完的→`research/`、为什么→`notes/`、过时的→翻状态或归档。_Avoid_: 目录规范

**家（home）**：类型对应的固定归属目录——`.agents/` 下五个（`plans/`、`research/`、`notes/`、`skills/`、`archive/`）；`docs/` 是 `standard` 的家。_Avoid_: 分类目录

**类型化文档（typed doc）**：带 `Type:` / `Status:` / `Updated:` 三行头块、按 10 类之一定义、住对应家或 `docs/` 的文档；`docs/` 只允许 `standard`，目录说明文件、笔记、`skill` 与 `docs/` 自由知识不适用。_Avoid_: 正式文档

**头块（header block）**：文档开头的固定字段行块——类型化文档三行固定（`standard` 另加 `Version:`），笔记两行（标题与 `Status:`），`skill` 用 frontmatter；`docs/` 自由知识无头块。_Avoid_: frontmatter（只有技能用）

**标准（standard）**：`docs/` 下带 `Type: standard`、`Version:` 与 `Status:` 的现行契约——设计规范、UI 设计系统、API/数据契约、编码约定、写作与排版约定；状态取 `current` / `historical` / `superseded`。_Avoid_: 规格（`spec` 住 `plans/`）、普通说明

**docs 自由知识（free-form docs）**：`docs/` 下没有 `Type:` 的文档——外部事实、接入说明、架构导览与 FAQ；无状态机，当前文件即真相。_Avoid_: 把所有 `docs/` 文档都叫无头文档

**契约版本（contract version）**：模块设计文档与 `docs/` 标准头块里的 `Version: MAJOR.MINOR.PATCH`——记这份文档自己的契约演进；与包版本、取代链各管一件事。_Avoid_: 文档版本、发布版本

**笔记（note）**：`notes/` 下的决策因果记录，头块两行，取值与所在 lifecycle 目录一致。_Avoid_: 日记、流水账

**桥（bridge）**：把 `.agents/` 暴露给各 CLI 的入口（`CLAUDE.md`、`.claude/skills`、`.codex/skills`）——`init` 在目标路径空闲时建符号链接，被占用时保留原物并打印手工命令。_Avoid_: 适配层、同步脚本

**技能（skill）**：`skills/<name>/SKILL.md`——按需加载的工作流；frontmatter 的 `description` 决定触发时机。_Avoid_: 提示词模板、脚本

**归档四步**：移动、加 `Archived:` 行、重写自身相对链接、修入链；第 3、4 步缺一步都会留下断链或静默错链。_Avoid_: 备份、冷存储

**取代（superseded）**：文档被取代后的终态；必须带 `Superseded-by:` 指向取代者，不得迁出。_Avoid_: 废弃、作废

**取代链（superseded chain）**：从 `Superseded-by:` 逐跳读到现行版本的单向指针链；必须终结在类型化、现行态、未归档文档上，断链/成环/指向笔记或 `docs/` 自由知识（无 `Type`/`Status`）/指向归档件都算错。_Avoid_: 版本树、引用图

**现行态（current status）**：某一类型在当前仍可作为依据的状态口径——`proposal`/`plan` 的 `draft`/`active`，`spec` 的 `draft`/`active`/`done`，`survey`/`evidence`/`reference`/`postmortem` 的 `current`，`runbook` 的 `current`，`standard` 的 `current`。_Avoid_: 最新版、有效

**模块设计文档（module design）**：模块总体设计的固定落点 `plans/<模块>/design.md`，`Type: spec`，头块带 `Version: MAJOR.MINOR.PATCH`，标题含模块标识；原地演进，拆分/改名/整体重做才新建并取代。_Avoid_: 架构文档、模块 README

**存量树只读纳管**：采用本规范时存量文档保持原样、规则不回溯、下次实质修改时自然补齐。_Avoid_: 迁移、批量修复

**原始语料豁免（raw marker）**：目录内放空标记文件 `.agents-raw` 即整目录免检，用于外部镜像等批量采集物。_Avoid_: 白名单、忽略目录

## 评测

**RES-0（RSI Evaluation Standard v0）**：ORSI 的 RSI 评测合同草案——固定 baseline/candidate、dev/gate/anchor/transfer 四 split、五轴报告与 C0-C4 claim grade。_Avoid_: 排行榜、通用 benchmark

**claim grade（声明等级）**：RES-0 对系统级改进声明的分级——C0 单例、C1 单轮增益、C2 匹配预算加保留、C3 迁移加独立验证、C4 复利保留；与诊断 EvidenceRef E0-E4 不同名不同义。_Avoid_: 单一分数、E0-E4

**anchor set（锚集）**：冻结、不参与 proposal/diagnosis/selection、只用于验收的任务集；RES-0 复用 sealed/confirmation，不新建第二池。_Avoid_: gate、普通测试集

## 写作

**slop 清单**：写作自查的九类脏东西（重复规则、状态注解、推理记录等），见 [prose-standard](./skills/prose-standard/SKILL.md)。_Avoid_: 检查表

**三档示例法**：校准写作规则的方法——每条规则配「过度裁剪 / 平衡 / 过度展开」对照。_Avoid_: 正反例

## ORSI 项目

**ORSI**：项目与产品名，同时包含完整 Agent runtime 与 RSI 改进层。_Avoid_: Agency、把 Harness 当产品名

**RSI（Recursive Self-Improvement）**：递归自我改进；基于真实运行轨迹，持续改进 Harness 的闭环。_Avoid_: 自动进化、自我训练

**Harness**：围绕模型的工程脚手架——提示词、技能、记忆、工作流、工具编排、验证与评测；是 RSI 改进的对象与底座。_Avoid_: Agent 框架、模型服务

**Agent**：能规划并执行多步任务的编码智能体，如 Claude Code、Codex、DSH、Qoder、WorkBuddy；ORSI 自己实现 Agent runtime，同时复用现有 Agent 作为外部执行器。_Avoid_: 助手、模型

**Runtime（运行时）**：ORSI 的 planner/executor 循环、任务/运行/会话/workspace、调度与多智能体拓扑；与 Harness、RSI Core 并列。_Avoid_: Harness（两者不同层）、Agent 框架

**Adapter（适配器）**：某个 Agent 的适配层，负责探测、注入资产、采集事件与申报能力。_Avoid_: 插件、驱动

**CapabilitySet**：某个 Agent 支持的能力集合（skill、hook、mcp、subagent、memory、eval 等），用于降级与兼容决策。_Avoid_: 能力矩阵（矩阵是文档，不是运行时对象）

**Artifact（资产）**：可版本化的改进资产，包括 Skill 资产、Prompt Fragment、Workflow、Memory、Eval Suite 与 Tool Config。_Avoid_: 文件、配置

**Skill 资产**：完成某类任务的方法、步骤与脚本，可被 Agent 按触发条件加载；与制度层的「技能（skill）」同词不同义。_Avoid_: 提示词、插件

**Trace（轨迹）**：一次任务或会话的运行记录，包括输入、工具调用、结果与用户纠正。_Avoid_: 日志、会话记录

**TraceEvent**：归一化后的轨迹事件，屏蔽各 Agent 的私有格式；适配器的输出与 Core 的输入。_Avoid_: 原始日志

**Eval（评测）**：对资产变更的离线或在线评测，包括任务集、指标与回归门禁；是判断变好了的唯一裁判。_Avoid_: 测试、跑分

**Gate（门禁）**：变更上线前的审批与检查，按风险等级执行 L0 到 L3。_Avoid_: 审批流

**Rollback（回滚）**：把资产恢复到上一版本。_Avoid_: 撤销

**Proposal（提案）**：RSI 闭环产出的一次候选变更（patch），需经过评测与审批。_Avoid_: 建议、改动

**自治等级（autonomy level）**：L0 自动、L1 通知、L2 审批、L3 人工；风险越高等级越高，v1 默认 L2。_Avoid_: 权限级别

**BYOA（Bring Your Own Agent）**：用户继续使用自己选择的 Agent；在 ORSI 完整 runtime 下作为外部执行器兼容模式，不再是唯一形态。_Avoid_: 自带助手
