# rsi-layer-charter（RSI 产品层级契约）总体设计

Type: spec
Status: active
Updated: 2026-11-12
Version: 1.0.0

一句话说明：这份设计固定 RSI 作为产品的层级（RSI ⊃ Harness ⊃ Adapter × N）、这一层级的术语，以及 `crates/` 与 `references/` 两条产品契约。

## 背景

RSI 是给现有编码 Agent 加递归自我改进（Recursive Self-Improvement）能力的项目，范围是完整 Agent runtime 加 RSI，而不是一组适配器；首个适配的宿主是 Claude Code。

产品层级与这一层级的专名属于本模块的内部契约：它们描述 RSI 自身由哪几层构成、每层叫什么，不描述任何一项功能如何排期，也不回答某个功能用哪几个对象实现。

分层与术语的来由见 [架构 v1](../../notes/implemented/architecture/2026-11-01-architecture-v1.md) 与 [范围决策](../../notes/implemented/architecture/2026-11-01-rsi-scope-decisions.md) 两份决策笔记；那两份笔记解释为什么，本设计是这些层级与术语的现行承载点。

工作区制度（受管面、写作规则、链接与检索、状态解析）由总规格管辖，本设计只在需要处引用，不重写：[总规格](../../README.md)。制度术语分两层承载：Curia 制度层概念见 [总规格](../../README.md)，本设计的「术语」节管 RSI 产品层级专名，以及种子表未收但仍被总规格正文使用的三条制度词（取代链、现行态、模块设计文档）——它们在本仓必须有落点，丢了就没有依据可查。两层各管一段，不互为替代。

## 范围

本设计管辖四件事：产品层级与各层职责；术语，含 RSI ⊃ Harness ⊃ Adapter × N 分级的 20 条产品专名与上游种子表未收但总规格正文仍在用的 3 条制度词；`crates/` 与 `references/` 两条产品契约；本仓 Git 提交门禁。

本设计不管辖：各模块的对象与状态机（见各模块自己的 `plans/<模块>/design.md`）；里程碑排期（见 [路线图](../../plans/2026-10-31-rsi-roadmap.md)）；RES-0 评测合同的条款与实现（本设计只定 RES-0、claim grade 与 anchor set 三个名字，口径以 RES-0 自己的规格为准）；受管面的登记、桥与写作规则（见总规格）。

## 契约

### 1. 产品层级

层级自上而下是 RSI（项目与产品，含 RSI 改进层）⊃ Harness（工程底座）⊃ Adapter × N。

- RSI 是唯一的对外产品名；Recursive Self-Improvement（RSI）是核心能力名，Harness 是底座名，Adapter 是扩展名，三者都不单独当产品名卖。
- RSI 的改进对象是 Harness，不是 Agent 本身；Agent 是执行载体，不进入层级。
- N 个 Adapter 是并排展开的扩展位，接入一个新宿主只新增一个 Adapter，不改上层。
- 本仓当前是早期实现（Pre-alpha）：M0 内核骨架已落地，M1 与 M2 尚未开始，规格已起草。

### 2. 术语

**RSI（RSI Project）**：项目与产品名，一个完整 Agent runtime 加一层内建 RSI 改进层；层级顶端的唯一产品标识。_Avoid_: 把 Harness 或 Adapter 当产品名、Agency

**RSI（Recursive Self-Improvement，递归自我改进）**：基于真实运行轨迹持续改进 Harness 的闭环，改进作业与用户任务跑在同一 runtime、同一事件日志上。_Avoid_: 自动进化、自我训练

**Harness（Harness）**：围绕模型的工程脚手架——提示词、技能、记忆、工作流、工具编排、验证与评测；既是 RSI 的改进对象，也是 Agent 的执行底座。_Avoid_: Agent 框架、模型服务

**Agent（Agent）**：能规划并执行多步任务的编码智能体，如 Claude Code、Codex、DSH、Qoder、WorkBuddy；RSI 自己实现 Agent runtime，同时把现有 Agent 当外部执行器复用。_Avoid_: 助手、模型

**Runtime（运行时）**：RSI 的 planner/executor 循环、任务/运行/会话/workspace、调度与多智能体拓扑；与 Harness、RSI Core 并列。_Avoid_: Harness（两者不同层）、Agent 框架

**Adapter（适配器）**：某个 Agent 的适配层，负责探测、注入资产、采集事件与申报能力；进程化、JSON-RPC 2.0 over stdio，核心不 import 其代码。_Avoid_: 插件、驱动

**CapabilitySet（能力集合）**：某个 Agent 支持的能力集合（skill、hook、mcp、subagent、memory、eval 等），用于降级与兼容决策。_Avoid_: 能力矩阵（矩阵是文档，不是运行时对象）

**Artifact（资产）**：可版本化的改进资产，包括 Skill 资产、Prompt Fragment、Workflow、Memory、Eval Suite 与 Tool Config。_Avoid_: 文件、配置

**Skill 资产（Skill asset）**：完成某类任务的方法、步骤与脚本，可被 Agent 按触发条件加载；与制度层的[技能（skill）](../../README.md)同词不同义。_Avoid_: 提示词、插件

**Trace（轨迹）**：一次任务或会话的运行记录，包括输入、工具调用、结果与用户纠正。_Avoid_: 日志、会话记录

**TraceEvent（轨迹事件）**：归一化后的轨迹事件，屏蔽各 Agent 的私有格式；适配器的输出与 Core 的输入。_Avoid_: 原始日志

**Eval（评测）**：对资产变更的离线或在线评测，包括任务集、指标与回归门禁；是判断变好了的唯一裁判，评测口径见下一组评测专名。_Avoid_: 测试、跑分

**RES-0（RSI Evaluation Standard v0）**：RSI 的 RSI 评测合同草案——固定 baseline/candidate、dev/gate/anchor/transfer 四 split、五轴报告与 C0-C4 claim grade；实现现状见 [RES-0 玩具评测器](../../../crates/rsi-eval-demo/README.md)。_Avoid_: 排行榜、通用 benchmark

**claim grade（声明等级）**：RES-0 对系统级改进声明的分级——C0 单例、C1 单轮增益、C2 匹配预算加保留、C3 迁移加独立验证、C4 复利保留；与诊断 EvidenceRef E0-E4 不同名不同义。_Avoid_: 单一分数、E0-E4

**anchor set（锚集）**：冻结、不参与 proposal/diagnosis/selection、只用于验收的任务集；RES-0 复用 sealed/confirmation，不新建第二池。_Avoid_: gate、普通测试集

**Gate（门禁）**：变更上线前的审批与检查，按风险等级执行 L0 到 L3。_Avoid_: 审批流

**Rollback（回滚）**：把资产恢复到上一版本。_Avoid_: 撤销

**Proposal（提案）**：RSI 闭环产出的一次候选变更（patch），需经过评测与审批。_Avoid_: 建议、改动

**自治等级（autonomy level）**：L0 自动、L1 通知、L2 审批、L3 人工；风险越高等级越高，v1 默认 L2。_Avoid_: 权限级别

**BYOA（Bring Your Own Agent）**：用户继续使用自己选择的 Agent；在 RSI 完整 runtime 下作为外部执行器兼容模式，不再是唯一形态。_Avoid_: 自带助手
**取代链（superseded chain）**：从 `Superseded-by:` 逐跳读到现行版本的单向指针链；必须终结在类型化、现行态、未归档文档上，断链、成环、指向笔记或 `docs/` 自由知识（无 `Type`/`Status`）、指向归档件都算错。_Avoid_: 版本树、引用图

**现行态（current status）**：某一类型当下仍可作为依据的状态口径——`proposal`/`plan` 的 `draft`/`active`，`spec` 的 `draft`/`active`/`done`，`survey`/`evidence`/`reference`/`postmortem` 的 `current`，`runbook` 的 `current`，`standard` 的 `current`。_Avoid_: 最新版、有效

**模块设计文档（module design）**：模块总体设计的固定落点 `plans/<模块>/design.md`，`Type: spec`，头块带 `Version: MAJOR.MINOR.PATCH`，标题含模块标识；原地演进，只有拆分、改名或整体重做才新建并取代。_Avoid_: 架构文档、模块 README


### 3. 产品契约

1. 产品命名层级以本设计的「产品层级」为准；术语以本设计的「术语」为准，不再另立术语表承载这一层级。
2. 代码住 `crates/`，是 Rust workspace，当前四个 crate：rsi-core（事件链、SQLite 投影、CAS、Task/Run/Step/Proposal 状态机、Adapter 客户端）、rsi-cli（init/version/doctor 与实验性生命周期命令）、rsi-adapter-fixture（握手 conformance 夹具）、rsi-eval-demo（RES-0 评测标准的玩具评测器）。本文只管「代码住哪」，模块设计的落点与 `docs/` 标准的用法以[总规格](../../README.md)为准；四个模块的设计文档现已齐全。
3. `references/` 是对上游安装包的打包镜像，只读：钉版目录按「项目名-版本号」钉住，含嵌套 Git 仓；只读参考，不修改、不提交；它不在受管扫描面内，扫描面本身以[总规格](../../README.md)为准。
4. `references/` 的来源与版本登记在其自己的 [SOURCES.md](../../../references/SOURCES.md)。
5. `references/` 与 `crates/` 都不在受管扫描面内；默认扫描面只有 `.agents/` 与 `docs/` 两根，据此排除哪些目录以[总规格](../../README.md)的「存量树只读纳管」为准。
6. 受管面的登记、桥、写作规则与状态解析归总规格管辖，本设计不重复：确需纳入新根时按 [总规格](../../README.md) 的做法，先改工作区规则再执行。

### 4. 工程约束（Git 门禁）

本仓已启用 Git 提交拦截，`.git/hooks/pre-commit` 执行 `node .agents/tools/check-docs.mjs --strict`，告警即拦提交。钩子归采用方，规范只给检查器与退出码，挂法与可复制的脚本见 [总规格](../../README.md) 的钩子节。

- 本仓 Git 门禁下，工作区规则的第 7、8 条（精确暂存、提交带显式路径、改完跑检查）是硬约束，提交把关走 `--strict`。
- 未挂钩子的工作区仍可完整使用检查器：`node .agents/tools/check-docs.mjs` 读工作树、无需 `git add`，只是少了提交时的自动拦截。

## 验收标准

- 层级链在本设计内只有一处定义，正文其余位置只引用它。
- 每一条术语在本设计内只有一处定义，且保持 `**术语（英文）**：定义。_Avoid_: 易混叫法` 形态。
- 产品契约中的每条都可追到具体位置（目录或登记件），没有悬空的「某处」。
- 总规格、术语表与工作区规则在 1:1 升级后不需要为本设计改动。
- 工程约束里的钩子命令与总规格钩子节一致，已挂钩子与未挂钩子两种工作区都有明确做法。

## 适用边界

机器只校验头块的 `Type:`、`Status:`、`Updated:`、`Version:` 与标题含模块标识；术语是否齐全、层级是否一致、契约是否被别处重写，靠评审与纪律保证。

本设计不定义任何对象字段或状态机取值：需要字段与状态时，以对应模块的设计文档或 `docs/` 标准为准，不从本文推导。受管面、桥与写作规则完全归[总规格](../../README.md)管辖，本设计只链接、不复述。
