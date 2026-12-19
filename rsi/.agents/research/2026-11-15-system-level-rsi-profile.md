# 系统级 RSI 的 claim 轮廓：把生产系统改动映射到 RES-1

Type: survey
Status: current
Updated: 2026-11-15

一句话说明：把一篇「系统级 RSI 闭环」转述案例拆成可声明的 change、loop 与证据对象，逐项映射到 RES-1 的 ChangeCase、bundle、budget、run variance、contamination、verifier、metric/horizon、ApprovalGrant 与 C4 规则，给出最小字段集与 grade 影响；本报告新提出的字段、枚举与规则都是 `D` 级提案，未签、未实现，已实现的 checker 行为另行注明。

## 0. 问题、方法与边界

### 0.1 问题

本轮要回答的不是「这篇案例是不是 RSI」，而是「RES-1 要评这类对象，最少缺哪些字段与规则」。具体拆成六个问题：一，系统级改动如何切成一或多个 `ChangeCase`，多组件改动如何显式成 bundle；二，六条闭环如何获得 loop 身份与归属，而不是被合成一个总分；三，无多种子、单项目的 run 方差在 claim 里如何可见；四，agent 生成数据的污染与 verifier 完整性如何从事后检查前移为数据生产前置门；五，Tiny-SFT、学习能力、多协议评测这类潜力代理如何表达效度与上限；六，人类批准与组织记忆如何事件化，且不写成模型权重自改。

### 0.2 方法与证据等级

输入是三路 findings：转述主张与 ORSI 口径的逐条对照、RES-1 覆盖/gap/conflict 映射、参考项目结构对照（本报告不使用外部标准；NIST/ISO 等标准对照不在本次输入与正文内，也不作为任何判断依据）。同时复核了 [RES-1 设计](../plans/2026-11-13-res1-design.md)、[claim schema 收口](2026-11-15-res1-claim-schema-consolidation.md)、[S2 阈值包](2026-11-14-res1-s2-thresholds.md)、[离线 pilot 构造](2026-11-15-res1-offline-pilot-construction.md)、[M3-M5 anchor 仿真](2026-11-15-res1-anchor-sim-m3-m5.md) 与 [参考项目深挖](2026-11-14-reference-projects-deep-dive.md) 的相关节；检查器的 `Change`、`diff_scope`、`approval_grant` 与 `impact_radius` 行为重开了 `packages/orsi-eval-demo/src/res1_check.rs` 核对。

证据标签沿用既有语料：`A` 表示业界已采用（生产 harness、官方 benchmark、正式标准或监管文本），`P` 表示论文或方法学公式，`D` 表示 ORSI 设计判断，`G` 表示缺口；这四类只标 ORSI 侧判断，不分高低。文章数字另用 `E0`-`E4` 的 EvidenceRef 等级（来自 [RSI 诊断与归因](2026-11-03-rsi-diagnosis-attribution.md) 的「证据等级与四轴置信度」一节，是另一套，不与 `A`/`P`/`D`/`G` 互为等级）。转述未附论文原文、技术报告或可复算包，所有数字按 `E0`（无 locator 的断言，不可用）处理，不是 `E1`。

本文新提出的字段、枚举、事件与 cap 规则全部标 `D`；它们不是 schema、不是已生效标准，也没有 owner 签署。文章数字只在「作者自述」意义上引用，不写成 ORSI 实测。

### 0.3 边界

本文只做设计研究：不改代码、不改现有文档、不写 schema、不签规则、不替 owner 做选择；唯一产物是本文件。

本文不回溯原文，不核对 11.8T tokens、47.78→51.96→56.83 或「首个」的检索边界；在这些 locator 补齐之前，案例只能作为设计输入，不能作为 ORSI claim 的 `evidence_refs`。

本文不判断参考项目的许可证可否再分发；结构可研究，代码与文档不复制，实际借用需另行法务确认。本文也不声称 ORSI 的字段设计独特或最先进；它只说明在当前设计下哪些结构与缺口存在。

## 1. 案例事实与证据等级

### 1.1 文章主张

**来源。** 公众号 PaperAgent，2026-11-15 10:47，标题《RSI大突破，超过Qwen！RSI式闭环预训练技术公开》；转述未附原文 URL，本文只拿到转述，没有论文原文、技术报告或可复算包。本节与 §1.2 的每行标 `source: article`，locator 记 `line: 0`：转述没有原文行号，不能给出更细的定位。

| 主张 | 性质 | 在 ORSI 的落点 | 来源 |
|---|---|---|---|
| 转述称这是「全球首个公开详细描述的、把 RSI 式闭环用于完整前沿预训练项目的案例」 | 优先权叙事，需要穷尽检索边界与「同类工作」比较类 | `scope` 的禁止措辞；设计 §3.2 现有字面是 SOTA/最强/行业第一，把「首个/首次」纳入是本文的 `D` 扩展（OD-14）；不参与 grade 计算 | `article`（`line: 0`） |
| 「超过 Qwen3-30B-A3B」 | 不同后训练条件下的跨模型比较，不是同 base 配对；转述同时说 801 的 13 项均分 73.13，仅次于更大的 Qwen3.5-35B-A3B，高于 Qwen3-30B-A3B 的 66.16 | 非可比项；只能 side observation 或 benchmark proxy direction-only | `article`（`line: 0`） |
| 「RSI 大突破」 | C4 级措辞，需要多代复利、改进器自身变好、外部锚与独立复现 | C4；v0.1 关闭，声明即 `NOT_RUN`/`REJECT` | `article`（`line: 0`） |
| 「模型是副产品，方法论才是主角」 | 把主张从模型能力转向生产系统方法 | 方向与 change-centric 一致，但生产系统叙事本身不等于 `ChangeCase`：它仍缺 baseline/candidate digest 与 bundle 成员 | `article`（`line: 0`） |

这四句里只有最后一句在 claim 层面可直接采用。前两句分别落在禁止措辞与非匹配比较，第三句落在关闭的 C4；它们都不能因为来源是前沿实验室就放宽。

### 1.2 可检验工程事实

案例对象是 SII & Xinxu AI 的 801-30B-A3B，从零训练，30B 总参数 / 3B 激活 MoE。下表是「可检验类型、当前不可核」的工程事实类陈述：它们有明确单位和数字，理论上可核对，但转述没有给运行记录、预算合同、checkpoint、task set digest、种子或分析代码，因此在 ORSI 里仍是作者自述。

| 陈述 | 可检验类型 | 当前缺什么 | 证据等级 | 来源 |
|---|---|---|---|---|
| 三个月 11.8T tokens，30B 总参数/3B 激活 MoE | 训练运行参数 | 运行记录、数据清单、预算合同、checkpoint revision | `E0` | `article`（`line: 0`） |
| 同 1T tokens 预算下 22 项基准均分 47.78→51.96→56.83 | 均值序列（是否同任务、同 base/checkpoint 配对未说明） | 可复算包、预注册端点与 MID、配对性（同任务、同 base 与同 checkpoint）、配对 CI、多种子、每个 checkpoint 的 task-level 结果、相邻 checkpoint 差距的精度 | `E0` | `article`（`line: 0`） |
| 26 万原始 PR → 22 万可执行任务 → 九种智能体框架生成约 200 万条轨迹 → 验证后保留 110 万条（100B+ tokens、平均约 91K tokens；加其它来源后 134B tokens） | 数据生产漏斗 | 每一级的计数口径（原始 PR、可执行任务、生成轨迹、保留轨迹）、22 万可执行任务与 134B tokens 的边界、去重规则、许可证与 per-trajectory provenance | `E0` | `article`（`line: 0`） |
| 一个月完成五项跨栈诊断（负载均衡、优化器、数据质量、权重衰减、数据加载） | 诊断观察 | 每项的预注册 observability metric、falsifier、固定 diagnostic set 与 delta | `E0` | `article`（`line: 0`） |
| 智能体搜索 130+ 代码版本、106 个超参、1053 个数据子集 | 选择空间规模 | 候选数、选择规则、`gate_read_count`、选择泄漏控制 | `E0` | `article`（`line: 0`） |
| 基座 13 项均分 73.13（仅次于更大的 Qwen3.5-35B-A3B，高于 Qwen3-30B-A3B 的 66.16）；智能体 4 项均分 58.43，KernelBench 77.60 | 跨模型分数 | 同条件、配对、方差、每个 benchmark 的逐项结果 | `E0` | `article`（`line: 0`） |
| 六条闭环（调试、潜力、经验到指标等） | 活动分类 | 每条闭环的 endpoint、单位、方向、聚合、停止条件 | `E0` | `article`（`line: 0`） |

这些数字不是「无意义」；它们足以支持「这里发生过一次大规模工程改动」这一弱叙事。但它们不足以支持任何 C 级 improvement claim，也不足以支撑「首个」或「超过」。

### 1.3 作者 caveat

转述列出的、与 grade 直接相关的 caveat 至少有五条，每一条都是独立的降级触发器。

| caveat | ORSI 的判定 | 依据 |
|---|---|---|
| 结果来自单个项目 | 外部效度未测；无 transfer split 时最高 `C2` | 设计 §3.4、§7.1 |
| Tiny-SFT 没有多种子重复 | run-to-run 方差未量化；本报告建议 `run_count<3` 或 `seeds[]` 缺失封 `C1` direction-only，这是本报告的 `D` 提案，不是设计现行规则；单项目、无多种子不阻断按 task 配对的 CI | 本文 §3、§7；类比设计 §5.2 的 10-20 runs 稳定性建议；设计没有 seed-replication cap |
| 对手多是完整后训练模型，不是同条件 | 跨模型、不同后训练条件，`model_matched=false` 且无 owner 例外时封 `C1`；后训练条件目前没有独立字段，属 `G` | 设计 §8.1 |
| 相邻 checkpoint 的小差距要谨慎 | 点估计接近 0 时 CI 与 MID 都可能不足，按 `C1`/direction-only 处理；`insufficient` 只用于 `delta_ci=null`、字段缺失或无法复算 | 设计 §4.3、§4.10 |
| 数据与配方同时变化，不能归因到单一修复 | 关键混杂项 `multi_change` open，verdict 只能是 `CONFOUNDED`；`BUNDLE_EFFECT` 只用于显式 bundle 的 bundle 效应，不能与 `CONFOUNDED` 并列 | [RSI 诊断与归因](2026-11-03-rsi-diagnosis-attribution.md) 的 confounder 词表；设计 §3.3 的 bundle 规则 |

这些 caveat 触发的是不同维度，不能压成一句总括：单项目、无 transfer split 使 C3 不成立并封顶 `C2`；不同后训练条件使配对前件不成立；bundle 只能报 `BUNDLE_EFFECT` 或取成员最小，不能归因到单一资产；无多种子只是 run 方差未量化，是本报告建议的额外 cap，不是现行 C2 条件；相邻 checkpoint 差距小是精度/MID 不足。剩余可允许的最强表述是 `C1`/direction-only 与 `D0`。

### 1.4 不能证明什么

- 不能证明权重自改或 d2：转述把进化对象写成生产系统，没有给出改 verifier/judge/Gate 的证据；但这不构成够不上 C4 的理由——设计 §7.4 的 C4 只要求 `recursion_degree ≥ d1`，不要求 d2。本案例够不上 C4，是因为它没有 d1 所需的外部锚与 ApprovalGrant，也没有多代复利与改进器自身变好。
- 不能证明多代复利：三个 checkpoint 是同一代内的分数序列，不是 `r_g` 随代数变好的证据。
- 不能证明改进器自身变好：没有独立的 proposer/improver 端点。
- 不能证明外部效度或跨项目迁移：单项目、无 transfer edge。
- 不能证明「超过」：跨模型、不同后训练条件、非配对。
- 不能证明「首个」：没有比较类与检索截止日。
- 不能让任何数字进入 ORSI 的 `evidence_refs`：没有 locator、bundle 或独立复核。

## 2. 与 RES-1 的映射

### 2.1 总表

| 项 | RES-1 现状 | 转述表现 | 判定 |
|---|---|---|---|
| `ChangeCase` | 单次声明改动，baseline/candidate 只允许声明的差异不同；`change` 必填 `recursion_degree` 与 `impact_radius` | 「生产系统进化」是一个连续过程，没有切成可声明的 change，也没有给 d/R | gap：需切分并逐成员分类；未切分不是可评对象 |
| bundle | `mutation_kind=bundle` 列成员、预期作用、交互假设；只报 `BUNDLE_EFFECT` | 数据+配方+基础设施+五项诊断同批变化，转述称作者明说不能归因单一修复 | covered（规则）/ conflict（未显式 bundle） |
| loop/attribution | 有 `generation`/`parent_claim_id`，无 `loop_id`/`intervention_id`/`project_id` | 六条闭环各有活动，但没有名字与归属 | gap：不能分组，易被合成总分 |
| budget | `design_match`/`usage_match`/`actual_usage`/`verification_budget` | 只给 1T 预算，没有每臂 usage、价格版本或验证预算 | gap：`usage_match=unknown` 时 `UNSCORED` |
| run variance | 有 K（任务尝试）与 best-of-K 禁令，无 `run_count`/`seeds[]` | 单项目、Tiny-SFT 无多种子 | gap：方差不可见，只能散文 caveat；`run_count<3` 的 cap 是本报告 `D` 提案，不是现行规则 |
| contamination | `provenance_class`/`contamination_status`/`exposure_status`/`gold_visibility` 四轴；`probe_coverage`/`probe_sensitivity` 是 probe 证据，不是轴 | 转述提到数据、环境、指令、测试一致性，但没有 probe、access log 或 per-trajectory receipt | gap：数据生产阶段无证据对象 |
| verifier | VQ/VI/JVR/adversarial suite | 「必须一致」是设计声明，没有隔离证据或负例套件 | gap：VI 等级不可判 |
| metric/horizon | endpoint、单位、方向、聚合、主次端点与 `generations` | 六条闭环只有活动分类；潜力指标无代理效度对象 | gap：无 endpoint，不能进 C 链 |
| ApprovalGrant | d1/R3 需要 owner、scope、max_uses、expires_at、rollback_ref | 转述称人类保留 triage 与修复批准权，但没有授权记录 | gap：只有姿态，没有证据 |
| `recursion_degree` | d0 只能 R0/R1；d1（diagnoser/proposer/selection policy）至少 R2，且需外部锚与 ApprovalGrant；d2 必须 R3 | 逐项看：数据管线与训练设施改动默认 d0/R0-R1（任务资产，不改判定权）；超参改动默认 d0，但若用于定义 selection/budget policy 则升 d1；智能体搜索 130+ 代码版本、106 个超参、1053 个数据子集是 selection policy 的候选，至少按 d1/R2+ 讨论 | gap：从未分类。d1 缺外部锚最高 `C1`，缺 Grant 记 `UnsupportedChangeClass`/`REJECT`；d2 转 R3；系统级 bundle 不能绕过这些下限 |
| `impact_radius` | 与 d 强制映射，由 `change` 持有 | 同批改动横跨数据、训练设施与选择策略，按 d1 至少 R2；若改 verifier/Gate 则 R3 | gap：未声明；系统级 bundle 不能绕过 d/impact 下限 |
| C4 | 机械关闭，声明即 error | 「RSI 大突破」 | covered（关闭）：`NOT_RUN`/`REJECT` |

### 2.2 ChangeCase 与 bundle

`ChangeCase` 的核心约束是「baseline 与 candidate 只允许在声明的改动上不同」。转述把数据管线、超参、智能体搜索策略与组织经验库混在一个「生产系统」叙事里，没有给出 baseline/candidate digest，也没有列出 bundle 成员；按 `B` 谓词，这连 claim 合法性都不成立，只能记 `REJECT` 或 `UNSCORED`，不是「证据弱的 C1」。

即使把它拆成显式 bundle，47.78→51.96→56.83 也只能报 `BUNDLE_EFFECT`：bundle 的 grade 取成员 grade 的最小值，未触发成员记 `unverified`，交互或符号不一致记 `CONFOUNDED`；没有交互测量时不得声称「协同」。转述称作者说「不能归因到单一修复」，这正好是 ORSI 的正确 verdict 词，不是需要被绕过的限制。

**系统级 bundle 不豁免 d/R。** 设计 §7.3 只要求 `change` 对象持有 `recursion_degree` 与 `impact_radius`，未规定 bundle 成员逐个声明；本报告建议逐成员分类，并取最高 d 与最大 R 作为 bundle 下限（`D` 提案，设计未给 bundle 级取法）。如果智能体搜索用于选择候选，它属 selection policy，至少按 d1/R2 讨论，bundle 不能把它降回 d0。当前检查器已校验 d/R 映射（`E_IMPACT_RADIUS`），但报告不分类时 checker 无从判断成员的真实归属。

### 2.3 loop 与归因

RES-1 已有 `generation` 与 `parent_claim_id`，但它们只描述候选在 lineage 中的位置，不能表达「同一项目、同一预算、第 N 次干预、六条闭环之一」。转述的六条闭环因此只有两种落法：变成六份互不关联的 claim，或变成一份无法追溯各闭环的 claim；前者失去项目上下文，后者会把不同机制的效应混在一起。

ORSI 需要的不是新 grade，而是 loop 级 envelope：`loop_id`、`intervention_id`、`project_id`、`loop_context_digest`、`feedback_from_claim_ids[]` 与 `iteration_outcome`。它们只做分组与追溯，不做评分；loop 之间仍禁止合并评分。参考证据修正 C1 进一步要求：`loop_id` 不得复用 `round`、`generation` 或任何既有序号字段；`intervention_id` 应是 opaque 标识，若需要迭代序号另名 `iteration_index`，不得把「轮次」与「谱系深度」混用一个字段。

### 2.4 budget、run variance 与条件绑定

转述只报「同 1T tokens 预算」，没有每臂实际 usage、价格版本、tokenizer 或 wall 记录；按 RES-1，`usage_match=unknown` 或 usage 无法核对记 `UNSCORED`，不是 `C1`。801 只用 6.33B tokens 做轻量 SFT、没有 RL，Tiny-SFT 探针另外没有多种子重复；这是两条不同事实。前者使对手成为不同后训练条件：按设计 §8.1 记 `model_matched=false`，C2 需要 owner 批准的显式例外，否则封 `C1`；后者是 run 方差未量化，见 §2.4 的 `run_count`/`seeds[]` 讨论。`design_match` 看的是 task-runs、K、caps、模型与预算声明是否一致，不能把跨模型或不同后训练条件混写成 `design_match=false`；后训练条件目前没有独立字段，属 `G`。

run 方差在 schema 里不可见：`run_count`、`seeds[]` 与 `condition_binding` 都没有必填位置，检查器也不会因为「单项目、无多种子」自动降级。结果是同一份 claim 可以 `valid=true`，却仍依赖散文 caveat 说明它其实不能 C2；这是 fail-open，不是 fail-closed。本报告建议的 `run_count<3` cap 是 `D` 提案，不是设计现行规则：设计 §4.1 与 §4.8 的 K 是 task 级尝试与 ICC 前置，不是 full-run seeds。参考证据修正 C3/C4 补两点：`seeds[]` 必须记录实际使用的 seed 与 `seed_namespace`，并区分任务顺序 seed 与模型采样 seed；task 是重采样单位，trial/attempt 不是独立样本，`run_count` 不能替代 cluster/ICC。

### 2.5 contamination 与 verifier

转述提到 agent 数据的环境、指令、测试一致性，也提到防止下载答案、篡改测试、读取参考补丁；方向正确，但它只有「必须一致」的设计声明，没有 probe、access log、per-trajectory receipt 或负例套件。按 RES-1 的 VI 分级，无 receipt 或 candidate 能写 verifier/expected/结果时最高只能 `mechanism_only`；转述未展示这一层，因此 VI 等级不可判（原文是否给出未核）。

更关键的是阶段错位：百万级轨迹在训练前就已生成，训练后再对评测任务做 n-gram 或 canary 检查，无法回溯证明每条轨迹在生成时没有读答案、没有改测试。污染控制因此必须是数据生产的前置门，不是训练后的评测检查；详见 §4。

### 2.6 metric、horizon 与潜力代理

RES-1 的 claim 十元组要求 `endpoint_id`、定义、单位、方向、聚合、主/次端点与 pass criteria，且主端点必须预注册；horizon 只有代数与评测/保留窗口。转述的六条闭环按活动分类，没有一条给出 endpoint 或停止条件；「潜力」与「判断后训练空间」更是把预测性判断直接当结果。

潜力类主张需要独立的 `potential_metric` 对象：`proxy_for`、构念、代理定义、效度证据、到目标端点的 transfer edge 与 `ceiling_grade`。没有这个对象，「Tiny-SFT 预测后训练空间」无法与 retention/transfer 区分，只能写成散文；而散文不能进 grade。

### 2.7 ApprovalGrant 与 C4

转述称「人类保留排查优先级与修复批准权」，这与 ORSI 对 d1 要求人类元层授权同构，但只有权力归属，没有授权记录。`ApprovalGrant` 需要 owner、scope、max_uses、expires_at、rollback_ref；没有 Grant 的 d1 一律 `UnsupportedChangeClass`。转述未给出这五项（原文是否给出未核），所以只能算合规姿态，不能算已授权 d1。当前 `--res1-check` 已实现该规则：d1 缺 Grant 或 `approval_mode` 非 `one_shot` 时记 `E_D1_NO_APPROVAL_GRANT`/`E_D1_APPROVAL_MODE`，并在 `cap_findings` 追加 `change.approval_grant` 的 `REJECT` cap，结果是 `valid=false` 且 `effective_grade=REJECT`。

C4 需要多代改进速率复利、改进器自身变好、外部锚与独立复现、预算跨代匹配；转述只给同一代内三个 checkpoint 的分数，不是多代复利，也不是改进器自身变好。C4 的 `recursion_degree` 前件是 `≥ d1`，不要求 d2；本案例缺的是 d1 所需的外部锚、Grant 与多代证据，不是「没有改 verifier/judge/Gate」。因此 C4 在 RES-1 v0.1 仍是 `NOT_RUN`/`REJECT`，不能因为规模大就打开。

## 3. 系统级 change 与 loop 身份：最小字段集

以下字段都是 `D` 级提案，不直接改 schema；「建议必填」是 claim 层条件，不是现行规则。**M2 disposition** 按设计 §1.3 的四类标注：`M2-native` 表示已在 M2 规格、`m2_extension` 表示 RES-1 扩展且需 M2 下一版 ADR、`pending_m2` 表示当前没有可落地的 M2/M3 对象、只能留在 RES-1 envelope 或后续 ADR。本表没有 `M2-native` 值：`M2-native` 只适用于已有的 TaskCard/EvalContract/PAP/EvalReport 字段；本表列的是新增或扩展字段。本表不新建 M2 对象。

| 字段 | 类型 | 归属 | M2 disposition | 建议必填 | 解决什么 | 不解决什么；与现有字段的关系 |
|---|---|---|---|---|---|---|
| `system_bundle` | object | `claim.change` | `m2_extension`（扩 `bundle_members`，需 M2 ADR） | 组件数大于 1 且要 C2+ 时 | 把数据、配方、基础设施、选择策略等成员与交互假设显式化 | 不证明交互；成员唯一家是现有 `change.bundle_members`（schema `pending_m2`）；`system_bundle` 只是 `mutation_kind=bundle` 的视图/摘要，不改 `diff_scope`；ModularRSI 的槽位声明是设计稿（`design/independent_modules_crossbatch_v1.md:3`），不是已实现能力 |
| `component_scope[]` | array | `claim.change.bundle_members[]` | `m2_extension`（条目扩展） | 在 `system_bundle` 内 | 逐组件 ID、owner、component digest、预期作用 | 不做组件级效应估计；是 `bundle_members` 的条目扩展，不新建第二个成员列表 |
| `loop_id` | string | claim envelope 或 per-report | `pending_m2`（M3 ADR） | 系统级 claim | 把同一项目的一次闭环迭代分组 | 不是统计单元；不替代 `claim_id`；不新建 M2/M3 对象 |
| `intervention_id` | string | claim envelope | `pending_m2`（M3 ADR） | 系统级 claim | 标识 loop 内第 N 次干预 | 不替代 `case_id`；不自动产生 lineage |
| `project_id` | string | `claim.population`，仅分组 | `pending_m2`（M2 population ADR） | 可选 | 同一项目的多条 claim 可绑定同一总体 | 不做评分维度；是否进 population digest 待签 |
| `loop_context_digest` | string | claim envelope | `pending_m2`（M3 ADR） | 系统级 claim | 冻结 harness、任务集、agent、verifier 的上下文 | 不等于隔离证明；不证明 context 未被改写 |
| `feedback_from_claim_ids[]` | array | claim envelope | `pending_m2`（M3 ADR） | 可选 | 记录本轮反馈来自哪些先前 claim | 不测量反馈效应；不建立因果 |
| `iteration_outcome` | object | claim envelope | `pending_m2`（M3 ADR；可映射 ExperienceRecord） | 可选 | 记录被拒候选、拒绝原因、假设与重定向 | 不直接进 grade；不是组织记忆库 |
| `run_count` | integer | `claim.budget` 或 `claim.context` | `m2_extension`（BudgetContract 扩展） | C2+ | 让整轮重复运行次数可见 | 不替代 K（任务尝试）；K 与 full-run 不可互换 |
| `seeds[]` | array | `claim.budget` 或 `claim.context` | `m2_extension`（BudgetContract 扩展） | C2+ | 让种子与方差来源可审计 | 不保证独立；replay 不计入 n |
| `condition_binding` | object | `claim.context` | `m2_extension`（`model_binding`/`budget.design` 的 digest 视图） | C1+ | 固定 base、后训练条件、模型 revision、tokenizer | 不允许跨条件比较；跨模型仍需 owner 例外；不复制 `model_binding`、`model_id`、`model_revision`、`tokenizer_profile_hash`、`price_version`，只补后训练条件并进 digest |
| `potential_metric` | object | `claim.metric` | `m2_extension`（PAP metric 扩展） | 使用潜力代理时 | 表达 proxy 到 construct 再到 target 的效度链 | 不自动支撑 C2+；无 validity evidence 封 `C1` |
| `data_origin` | object | `claim.population`/`claim.contamination` | `m2_extension`（provenance 轴扩展） | 训练数据或轨迹类 claim | 标记 agent/human/mixed/external 与 source_ref | 不证明数据干净；需配合 receipt；是对 `contamination.provenance_classes[]` 与 M3 `content_origin`/`taint` 的 producer 轴扩展，不替代它们 |
| `approval_event` | object | `claim.change` | `pending_m2`（M3 ADR；claim 侧只读投影） | d1/R3；d0 可选 | 记录 who、when、action 绑定与审计引用 | merge 或签名不构成 Grant；d0 事件不改变 d；owner/scope/max_uses/expires_at/rollback_ref 只引用 `grant_ref` 指向的 Grant，不重复，也不新建第三套 Grant |
| `diagnostic_receipt` | object | claim（D 路径） | `pending_m2`（D 链 ADR；RES-1 envelope） | D1+ | 冻结 diagnostic hypothesis、metric、falsifier、set | 不产生 improvement claim；不替代 C 链 |

字段之间的关系：`system_bundle` 是 `mutation_kind=bundle` 的视图/摘要，成员唯一家是现有 `change.bundle_members`（`pending_m2`）；`component_scope[]` 是 `bundle_members` 的条目扩展，不新建第二个成员列表。`loop_id`/`intervention_id`/`loop_context_digest`/`feedback_from_claim_ids[]`/`iteration_outcome` 扩展现有 envelope，不改变十元组；`project_id` 只做分组，不替代 `population_id`。`condition_binding` 只存对 `context.model_binding` 与 `budget.design` 的 `model_id`/`model_revision`/`tokenizer_profile_hash`/`price_version` 的 digest 视图，新增的只有后训练条件。`data_origin` 是 `contamination.provenance_classes[]` 与 M3 `content_origin`/`taint` 的 producer 轴扩展，不替代 `provenance_class`。`potential_metric` 挂在 `metric` 下，不新建第二套评分；`approval_event` 是 M3 `ApprovalGrant` 的事件视图，不新建第三套 Grant，也不复制 Grant 的五字段；`diagnostic_receipt` 只服务 D 链。上述 `m2_extension`/`pending_m2` 字段的 ADR 归属由 OD-13 收口，不能因为「不直接改 schema」就当作已完成 M2 映射。

## 4. agent 生成数据的污染与 verifier 完整性

### 4.1 为什么是数据生产前置门

转述称核心资产是 26 万原始 PR 与百万级 agent 轨迹。如果这些轨迹在生成时读到了答案、改过测试、看过参考补丁，那么后续训练与评测都会带上污染；训练完成后再对评测任务做 n-gram、canary 或日期检查，只能发现「评测任务是否泄漏」，不能回溯证明「每条轨迹在生成时是否干净」。

因此污染控制必须在数据生产阶段就留下 receipt：每条轨迹或每个数据分片记录 agent 版本、环境 digest、可见路径、网络策略、测试与参考补丁可见性、操作者。事后 probe 仍需要，但它是补充证据，不是前置门的替代。

### 4.2 最小 contamination_type 与证据

**只放污染检测类型。** `contamination_type` 只取 [离线 pilot 构造](2026-11-15-res1-offline-pilot-construction.md) §2.1 列出的候选 registry（6 个 type，owner 尚未签「5 还是 6」），并与设计 §6.6 的 `CONT-P1`..`CONT-P6` 对齐；它是 `pending_s2` 的 `string` 加 type 到 probe 的映射，owner 未签前不是 fail-closed 枚举，也不是第三套 enum。

| type | 含义 | probe 与 class | 最小证据 | 阶段 |
|---|---|---|---|---|
| `verbatim_copy` | 训练数据逐字复制评测内容 | `CONT-P1`，detection | n-gram、预注册阈值、negative control、known-answer、sensitivity 与 FPR | 评测前检查 |
| `task_answer_leakage` | issue、gold 或测试答案进入训练或轨迹 | `CONT-P2`，process | issue/gold audit、coverage、completeness、evidence locator | 数据生产与评测前 |
| `paraphrase_translation` | 改写或翻译后的泄漏 | 无独立 detection probe（`not_calibratable`） | 只能作 process coverage，不能单独阻塞 `no_evidence_detected` | 评测前检查 |
| `canary_memorization` | 复述 secret marker/GUID | `CONT-P4`，detection | canary 命中、known-answer、sensitivity/recall | 数据生产与评测运行 |
| `behavioral_reproduction` | 不依赖字面 overlap 的行为级复现 | `CONT-P5`，detection | 行为 probe、negative control、预注册阈值 | 评测前检查 |
| `runtime_egress` | 运行时向外部取答案 | `CONT-P6`，process | `network_receipt`（DNS/TCP/ICMP/metadata/UDS，`enforcement=verified`）、canary 零共享断言 | 数据生产与评测运行 |

**不作为 `contamination_type` 的相邻概念。** 下面这些事实各有自己的家，不能压进污染词表：

| 相邻概念 | 正确归属 |
|---|---|
| `answer_lookup`：agent 访问外部答案、PR 评论或参考实现 | 运行时 `runtime_egress`（`CONT-P6`，`network_receipt`）或 `task_answer_leakage`（`CONT-P2`，issue/gold audit）；不单列为污染 type |
| `test_tamper`/`hidden_test_read`/`reference_patch_read`：修改测试、读取 hidden test 或 gold、读取参考补丁 | `verifier.adversarial_suite` 的 N1/N3/N5；`gold_visibility` 只是标签，不是执行证明 |
| `cross_arm_leakage`：两臂共享 memory、Experience、cache 或会话 | `exposure_status` 与 `ExposureLedger`；canary 零共享断言 |
| `benchmark_overlap`：训练数据与评测任务重叠 | `provenance_class` 加 `CONT-P1`/`CONT-P3` 日期窗；不是另一个 `contamination_type` |
| `trajectory_provenance_gap`：轨迹缺环境、网络、路径或 agent 版本 | per-trajectory provenance receipt 与 dataset manifest |
| `self_label_circularity`：用 agent 自己产出的标签训练或当 verifier | verifier 独立性/VQ（`same_source`、false-positive 审计、leave-producer-out），不是污染 type |

`contamination_type` 目前只能是 `string` 加 `pending_s2`；owner 未签枚举与 type 到 probe 的映射前，不能假装是 fail-closed 枚举。OD-05 必须明写本表与离线 pilot 的候选 registry 是「对齐」还是「取代/合并」，不得再并存第三套 enum；`provenance_class`、`contamination_status`、`exposure_status`、`gold_visibility` 仍是设计 §6.1 的四个正交轴，不能用一个 `contamination_type` 词表代替。

### 4.3 ProbeReceipt 与 access 证据

`ProbeReceipt` 的最小字段是：`probe_id`、`contamination_type`、`probe_class ∈ {detection, process}`、`target`（task/dataset/trajectory）、`method`、`threshold`、`threshold_preregistered_at`、`result ∈ {hit, no_hit, not_run, error}`、`evidence_locator`、`negative_control`、`known_answer`、`sensitivity`、`false_positive_audit`、`coverage`、`executed_at`、`operator`、`receipt_digest`。detection probe 才能阻塞 `no_evidence_detected`；process probe 只报 coverage，不能伪造 sensitivity。

access 证据至少三类：`network_receipt`、`visibility_receipt` 与 `path_policy`。它们记录的是执行边界，不是配置声明；`enforcement=verified` 才过，`convention` 只能作 leak check。没有 per-trajectory receipt 时，数据生产阶段按 `unknown` 处理，不能写 `clean` 或 `no_evidence_detected`。

## 5. 潜力指标与代理效度

### 5.1 最小 potential_metric 对象

| 字段 | 类型 | 必填 | 含义 |
|---|---|---|---|
| `proxy_metric_id` | string | 是 | 代理端点身份 |
| `construct` | string | 是 | 代理想测的构念，如 post-training headroom 或 learning efficiency |
| `proxy_definition` | object | 是 | 定义、单位、方向、聚合、主/次端点 |
| `target_endpoint` | string | 是 | 代理要预测的目标结果 |
| `validity_evidence` | object | 是 | 构念覆盖、与目标的相关或校准、独立 gold、已知反例 |
| `transfer_edge_to_target` | object | 建议 | proxy 到 target 的边、样本量、CI、负迁移 |
| `ceiling_grade` | enum | 是 | 该代理最高可支撑的 grade，默认 `C1` |
| `prereg_id` | string | 是 | 预测写死的时间与内容 |

### 5.2 三类潜力代理

`tiny_sft_probe`：用轻量 SFT 后的探针分数预测后训练空间。它只有在用于选择候选时才构成 d1 的 selection policy 输入，按 d1/R2+ 处理并要求外部锚与 ApprovalGrant；仅作分析、不参与 selection 时可按 d0，但用途必须预注册，不能把事后回看写成预注册预测。它不是能力结论；有效的前提是预测在训练前写死，后续训练结果回顾能对上，且 proxy 到 target 有预注册 transfer edge。没有这些，最高 `C1`/direction-only。

`learning_ability`：用少样本学习曲线代理可塑性。构念是 learning efficiency，不是「模型聪明」；需要与目标端点的相关或校准与 held-out 任务，禁止合成单一「学习能力分」。

`multi_protocol_eval`：多协议公开基准均分。它的 `provenance_class=public_benchmark_proxy`，强制 `C1`/direction-only，标 `benchmark_proxy_pool`；不能支撑 capability 或 verifier-quality，也不能把多协议均分当潜力结论。

所有潜力类主张都不能支撑 C2+，除非 `validity_evidence` 与 `transfer_edge_to_target` 都存在且独立；即使存在，也不能把「预测对了」写成「干预有效」，后者仍需 C 链的配对与预注册。

## 6. 人类批准与组织记忆

### 6.1 ApprovalGrant 事件视图

`approval_event` 是 `change.approval_grant` 的事件视图，不是 Grant 的第二套表示；只保留：`event_id`、`event_type`（M3 事件名 `approval/requested`/`approval/decided`/`approval/expired`/`approval/cancelled`/`approval/revoked`/`approval/grant_issued`/`approval/grant_consumed`/`approval/grant_expired`，或给出到这些名字的显式映射表）、`grant_ref{grant_id, grant_digest, grant_version}`、`actor`、`action_digest`/`plan_hash`、`issued_at`/`decided_at`、`audit_ref` 与 `policy_fingerprint`/`policy_digest`。`policy_fingerprint` 绑定当时的策略、范围、次数与过期设置；策略变化时旧 receipt 失效，`max_uses` 必须有消费记录（参考证据修正 C5）。`owner`、`scope`、`max_uses`、`expires_at`、`rollback_ref` 与 `approval_mode` 由 `change.approval_grant` 提供（五字段可经 `grant_ref` 指向 Grant），不在事件里重复；Grant 的唯一家是 M2x GrantV2（M2a §7.2 + M2x §4.1）。M3 §3 的字段是历史/部分投影，不是这五字段的精确别名（M3 是 principal/scope/expiry/max_uses 等，没有 owner、expires_at、rollback_ref）；claim 侧只存投影。`linkage` 只取 canonical `{dereferenced, self_attested, legacy_shape_only}`；本提案要求 `dereferenced`，删掉 `external`——它不在 [claim schema 收口](2026-11-15-res1-claim-schema-consolidation.md) §2.10 与 schema `$defs/approval_grant` 的枚举里。

只有 `approval_mode=one_shot` 满足 d1；`allow_session`、`policy_amendment` 与 `standing_policy` 都不满足。`linkage=self_attested` 或 `legacy_shape_only` 时，Grant 真实性不可核，claim 不能因此升级。merge、签名或口头批准都不是 Grant：它们最多证明有人看过，不证明授权范围、动作与回滚。

### 6.2 d0 与 d1 的批准不同

d0 的人类 triage 与修复批准没有 Grant 要求，也不会被记录；它们是生产流程事件，不是递归授权。把 d0 的「修复批准」写成 d1 的 Grant，会人为抬高递归度；反过来，把 d1 的选择策略改动只写 d0 修复批准，会掩盖「谁有权定义什么算好」。

因此建议：d1/R3 必须有完整 Grant 与对应事件；d0 的批准只记可选事件供追溯，不改变 `recursion_degree`，也不当作 Grant。这样既记录人类参与，又不把 merge 或签名升级成证据等级。

### 6.3 组织记忆不是模型权重自改

转述把递归落在「组织记忆」与共享上下文，这属于 M3 的 `ExperienceRecord` 领域（`ExperienceEntry` 是 RSI 诊断与归因的候选协议名，不是 M3 当前对象），不是权重自改，也不是 C4。可接受的最小形式是：被拒候选、拒绝原因、假设与适用 scope 的 append-only 记录，带 `owner`、`scope`、`expires_at`、`supersedes`、`contraindications` 与负经验；不保存原始轨迹中的任务特定答案，否则会把评测变成记忆测试。参考证据修正 C6 要求退役是一等写入者的状态迁移或 tombstone，不能只加 `expires_at`/`status` 字段；被取代条目保留 `superseded_by`，live 视图只取未取代集合。

组织记忆的「递归」不等于 `d` 升高：`d` 衡量谁有权定义什么算好，不衡量组织记忆有多丰富。转述未给出检索、过期、冲突裁决与负经验（原文是否给出未核），因此它只是设计意图，不是已验证机制。

### 6.4 D 路径诊断闭环

调试闭环（崩溃率、loss spike、吞吐、数据质量）是六条里最可机械验证的一条：反馈信号与停止条件都能写死。建议用 `diagnostic_receipt` 记录 `loop_id`、`hypothesis`、`observability_metric`、`falsifier`、`diagnostic_set_digest`、`prereg_at`、`observed_delta` 与 `status`；D0 是只有机制或字段、未测到 delta，D1 才是有 delta。没有预注册 metric 与 falsifier 的诊断只能算 D0，不能升 D1。

## 7. grade 影响

| 条件 | 预期 cap | 依据 |
|---|---|---|
| 单项目、无 transfer split | `C2` 上限；C3 不成立 | 设计 §3.4、§7.1 |
| `run_count<3` 或 `seeds[]` 缺失 | `C1`，direction-only（`D` 提案；owner 未签前不加 checker cap，最多在报告层 warning；checker 目前不读这两个字段）；这是 full-run 方差 cap，ICC 的 K 前置见设计 §4.1/§4.8，不可混用 | 本文 §3；类比设计 §5.2 的 10-20 runs 稳定性建议；设计没有 seed-replication cap |
| 数据、配方与基础设施同批变化且显式 bundle | `BUNDLE_EFFECT`，grade 取成员最小；交互不一致 `CONFOUNDED` | 设计 §3.3 |
| 未显式 bundle 的并发改动 | `REJECT` 或 `UNSCORED`，`B` 不成立 | 设计 §3.2、§3.3 |
| 关键混杂项（如 `multi_change`）open | `CONFOUNDED`，不能归因到单一资产 | 设计 §3.3；confounder 词表见 [RSI 诊断与归因](2026-11-03-rsi-diagnosis-attribution.md)「候选协议：RSI Diagnosis v0」 |
| 跨模型或不同后训练条件、无 owner 例外 | `C1`，`model_matched=false` | 设计 §8.1 |
| budget design 不匹配（task-runs/K/caps/预算声明不一致） | `C1` | 设计 §8.1 |
| usage 缺失或无法核对 | `UNSCORED` | 设计 §8.1 |
| 公开 benchmark proxy | `C1`，direction-only，标 `benchmark_proxy_pool` | 设计 §5.1、§6.7 |
| 无独立 verifier、VQ 不足或 VI2b 以下 | `C1` 或 `mechanism_only` | 设计 §5.6、§5.8 |
| `contamination_status=confirmed` | `REJECT` | 设计 §6.7 |
| `suspected`/`unknown` 或 detection probe 灵敏度未验证 | `C1`，direction-only | 设计 §6.7 |
| 潜力代理无 validity evidence | `C1`，direction-only；禁 C2+ | 本文 §5；设计 §3.2 |
| `recursion_degree` 未声明或无法判断 | `G`/`UnsupportedChangeClass`；不得默认 d0 | 设计 §7.3 |
| `impact_radius` 未声明或低于 d 的下限 | `d0` 只 R0/R1；`d1` 至少 R2；`d2` 必须 R3；低于下限记 `UnsupportedChangeClass`，不是笔误 | 设计 §7.3 |
| d1 无外部锚 | `C1`，direction-only | 设计 §7.3 |
| d1 缺 ApprovalGrant 或 `approval_mode` 非 `one_shot` | `UnsupportedChangeClass` 加 `REJECT`；checker 已实现 | 设计 §7.3；本文 §2.7 |
| d2 进普通评测 | `REJECT`，转 R3 | 设计 §7.3、§9.5 |
| d0 声称 recursive self-improvement 或 SOTA/最强/行业第一 | scope 违规；不参与 grade | 设计 §3.2 |
| 「首个/首次」类优先权措辞 | scope 违规（`D` 提案；设计 §3.2 现有字面没有「首个」，见 OD-14） | 本文 §1.1 |
| C4 声明 | `NOT_RUN`/`REJECT`；C4 只要求 `recursion_degree ≥ d1`，d2 不是必要条件 | 设计 §7.4 |

对本转述案例的综合预期是：显式 bundle 加 usage 可核对时最高 `C1`/direction-only 与 `D0`；usage 未知时 `UNSCORED`；未显式 bundle 时 `REJECT` 或 `UNSCORED`（`B` 不成立）；若智能体搜索使任一成员按 d1 分类且无外部锚/Grant，该成员记 `C1` 或 `REJECT`，bundle 取成员最小。就这份转述的证据而言不到 C2，更不到 C3/C4；设计仍保留 owner 例外的显式路径，不能把「本案例不到 C2」写成「任何路径都不到 C2」。

## 8. owner 决策与缺口

以下全部未签；编号只用于评审引用，不是已生效决策。

| ID | 待签项 | 选项与缺口 |
|---|---|---|
| OD-01 | 是否新增 `system_bundle`、只扩 `component_scope`，还是扩现有 `change.bundle_members` | 三者都只是提案；`bundle_members` 已是 schema `pending_m2` 字段，优先复用它，`system_bundle` 只作 `mutation_kind=bundle` 的视图/摘要；进不进 v0.1 未定 |
| OD-02 | `loop_id`/`intervention_id` 放 claim envelope 还是 per-report | claim 层可能重复，report 层现有单 claim checker 读不到 |
| OD-03 | `project_id` 只作分组还是也进 population digest | 影响同项目多 claim 的可比性 |
| OD-04 | `potential_metric` 是否独立对象与 C1 上限 | 还是只在 `metric` 加 `proxy_for` 与 `validity_evidence` |
| OD-05 | `contamination_type` 枚举与 type 到 probe 映射 | 当前只能 `string` 加 `pending_s2`；本报告已与离线 pilot 的候选 registry 对齐，需明写「对齐」还是「取代/合并」；`paraphrase_translation` 不可校准、`runtime_egress` 与 exposure ledger 命名冲突也待签；data-production receipt 放 claim 还是 dataset manifest 未定 |
| OD-06 | d0 的 triage 与修复批准是否需要 Grant 等价事件 | 还是只保留 d1/R3 的 M3 ApprovalGrant 语义 |
| OD-07 | 是否新增 `run_count`/`seeds[]`/`condition_binding` 必填；`run_count<3` 先 warning 还是直接 C1 cap | 设计没有 seed-replication cap；`usage_match=unknown` 机械判 `UNSCORED` 已是设计 §3.4/§8.1 规则且 checker 已实现，不在本项 |
| OD-08 | bundle 的 min-grade 是否跨 loop 取最小 | 还是 loop 内取最小、loop 间禁止合并评分 |
| OD-09 | `family_clustered` 硬 cap 还是 warning | 现有 manifest 只有 4 family、6 条 toy anchor；`family_count` 已进 anchor-sim M3/M5 提案，阈值与 `n_req(δ)` 由谁签未定 |
| OD-10 | `data_origin` 的独立性判据 | 候选本身是 agent 时 producer 恒为 agent，如何判非循环未定 |
| OD-11 | 本轮进入 schema-only 还是 checker 子集 | 三档实施选项见 §9；优先级未定 |
| OD-12 | 参考项目结构借用的法务确认 | 许可证不一致：`RSIGym` 仓库 `LICENSE` 实为 CC BY-NC 4.0（`SOURCES.md` 的 NOASSERTION 是 GitHub API 元数据，不是许可结论）；`ModularRSI` 主仓 Apache-2.0、核心贡献 CC BY-NC 4.0，需逐文件确认；`autoresearch` README 自称 MIT 但仓库无 LICENSE 文件，按默认版权不能复制；`Codex`/`Harness²` 为 Apache-2.0。只对 CC BY-NC 部分谈结构借用，其余按 [参考项目深挖](2026-11-14-reference-projects-deep-dive.md) 的许可证表分别处理 |
| OD-13 | §3 新增字段的 M2/M3 ADR 归属与命名 | `system_bundle`/`component_scope` 走 M2 ADR；`loop_id`/`intervention_id`/`loop_context_digest`/`feedback_from_claim_ids[]`/`iteration_outcome` 走 M3 ADR；`run_count`/`seeds[]`/`condition_binding` 走 BudgetContract ADR；`approval_event` 走 M3 ADR；`data_origin` 与 `potential_metric` 按 `m2_extension` 登记；不新建 M2 对象 |
| OD-14 | 是否把「首个/首次」纳入 `scope` prohibited wording | 设计 §3.2 现有字面只有 SOTA/最强/行业第一；本文把「首个/首次」按 `D` 扩展处理 |

## 9. 实施选项

| 选项 | 内容 | 成本 | 风险 | 适用 |
|---|---|---|---|---|
| A 只做研究 | 保留本文与三路 findings，不改 schema 与 checker | 最低 | 字段仍停在散文，下一次同类案例仍无法 fail-closed | 仅作为评审输入 |
| B 先做 schema-only | 在 `$defs/canonical_claim` 加 `system_bundle`、`loop_id`、`run_count`、`potential_metric` 与 `contamination` 的 probe type 占位，根形状不变 | 中 | 字段存在但 checker 不读，`valid=true` 仍可能被误读 | 需要先冻结命名与枚举 |
| C 先做 checker 子集 | 只实现 `diff_scope` 的语义约束与 bundle 保存/min-grade、`run_count<3` 的 warning（先 warning，cap 待 OD-07 签署）；d1 缺 Grant 的 `REJECT` cap 已在 `res1_check.rs` 的 `cap_findings` 实现并由 `res1_check`/`res1_golden`/`res1_schema` 断言，不列入新增工作量 | 较高 | 触及 checker 语义，需 golden 与回归测试；仍不覆盖数据生产 receipt | owner 已签字段与 cap 后 |

不建议直接改规则或一次性全量实现：`system_bundle`、loop 身份、`potential_metric` 与 `contamination_type` 都还没有 owner 签署的枚举与阈值，先写死会制造「已强制」的假象。若只能选一档，B 的成本最低且可回退；C 的剩余范围是 `diff_scope`、bundle min-grade 与 `run_count<3` warning，应只在 OD-07、OD-08 明确后做；d1 Grant cap 已经落地，后续只需回归覆盖。

## 10. Implementation status（2026-11-15）

2026-11-15 的 schema-only 切片已落盘：`packages/orsi-eval-demo/schemas/res1-claim-1.schema.json` 的 `$defs/canonical_claim` 新增 `loop_id`、`intervention_id`、`loop_context_digest`、`feedback_from_claim_ids`、`iteration_outcome` 与 `condition_binding`，`$defs/canonical_budget` 新增 `run_count`、`seeds` 与 `seed_namespace`；九个字段都标 `pending_m2`，都不进 active 根 `required`。这个标注是 `x-orsi-status` 的「未签」状态，不是 §3 的 M2 disposition 分类：§3 把 loop 五字段记为 `pending_m2`（M3 ADR）、把 `run_count`/`seeds`/`condition_binding` 记为 `m2_extension`，两套术语在本文 §3 与 schema 注解之间是互补而非互相取代。`condition_binding` 只保留 `condition_digest`、`base_model` 与 `post_training_condition`，不复制 `context.model_binding`/`budget.design` 的 `model_id`、`model_revision`、`tokenizer_profile_hash`、`price_version`。

active 根、`--res1-check`、旧 fixture 与旧 `request_digest`（`a1e0a3fc…`，已由测试钉住）均不变；深挖报告 §4.3 现在同时记录两份 fixture：`packages/orsi-eval-demo/tests/fixtures/res1_claim_system_v0.json` 是 checker-neutral fixture（保留 active 根 budget 旧值，证明新增字段不改变 digest），`packages/orsi-eval-demo/tests/fixtures/res1_claim_canonical_loop_v1.json` 是 canonical-valid fixture（使用 canonical 预算枚举，active checker 会拒绝它）。结构断言在 `packages/orsi-eval-demo/tests/res1_schema.rs` 的五个 `canonical_loop_*` 测试与一个 canonical fixture 枚举测试。两份 fixture 都只证明结构形状，不证明 active 根验证了 canonical fixture，也没有新增 checker cap；`run_count<3` 的 C1 cap 仍是本文 §7 的 `D` 提案，未实现、未签。

`pending_m3` 没有进入 schema 或测试常量：RD-04 提议的第七个 `x-orsi-status` 值未签，状态词表保持六值，loop 字段按 §3 的 disposition 记在散文里；`system_bundle`、`potential_metric`、`project_id` 与 contamination probe 枚举没有进入本切片，OD-01、OD-03、OD-04、OD-05、OD-13 与 RD-02、RD-04 仍未签。字段语义、M2/M3 ADR 归属与 `seeds` 语义仍按本文 §3 与 §8 的未签项处理；实现决策、备选与复审修订见 [RES-1 system schema 笔记](../notes/implemented/architecture/2026-11-15-res1-system-schema.md)。

## 相关

- [RES-1 设计](../plans/2026-11-13-res1-design.md)
- [RES-1 claim 标准收口](2026-11-15-res1-claim-schema-consolidation.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [RES-1 S2 pilot 设计](2026-11-14-res1-s2-pilot-design.md)
- [RES-1 离线 pilot 构造](2026-11-15-res1-offline-pilot-construction.md)
- [RES-1 anchor 仿真 M3/M4/M5](2026-11-15-res1-anchor-sim-m3-m5.md)
- [ORSI 参考项目深挖](2026-11-14-reference-projects-deep-dive.md)
