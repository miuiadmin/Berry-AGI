# RES-1 剩余决策证据：独立性、可比性、成本、递归度与采用层级

Type: survey
Status: current
Updated: 2026-11-13

一句话说明：补齐前一份 RES-1 决策证据未覆盖的 10 项 owner 决策，逐项给出外部证据、推荐默认（全部待签）、与设计稿的冲突和最小验证实验；50 条来源发现全部经独立核验员重开 URL 逐字核对，43 条 confirmed、7 条 partially_confirmed、0 条 refuted。

## 0. 问题、方法与边界

### 0.1 问题

[RES-1 设计草案](../plans/2026-11-13-res1-design.md) §11.1 列了 16 项 owner 必须签署的决策。前一份 [RES-1 决策证据](2026-11-13-res1-decision-evidence.md) 覆盖了 R1-3、R1-6、R1-7、R1-8、R1-10、R1-14、R1-15 七项，但其 §5.2 明确把 R1-2、R1-4、R1-5、R1-9、R1-11、R1-12、R1-13、R1-16 留作证据缺口。本文补这八项，并把 R1-10 与 R1-14 的新增外部证据单列；两份报告合起来覆盖 15/16 项，剩下的 R1-1 是仓库内部关系（RES-1 与 RES-0 的取代或共存），不需要外部证据。

本文的读者是 owner 与评审人，不是标准使用者。文中所有「建议默认」都是 decision input；在 owner 明确签署并同批更新 RES-1 的 `Status`/`Version` 之前，它们不构成现行规则，也不能被报告或对外材料引用为「RES-1 要求」。

### 0.2 方法与核验

本轮按五条侦察线并行：独立性与审计（R1-5、R1-12）、跨 agent 可比性与迁移（R1-9）、成本归一与预算（R1-11、R1-15）、递归度与 C4（R1-4、R1-10）、证据结构、层级与版本（R1-2、R1-13、R1-14、R1-16）。每条线先由一名研究员读本地设计稿与既有证据，再用 WebSearch 找来源、用 WebFetch 打开页面，逐条给出原文摘录；随后一名独立核验员重开每个 URL，核对标题、日期、来源类型、原文引句、数值与条款号，并把 scout 的类型误标与过度解读回填为 `corrected_*`。最后一名综合员只使用 confirmed 或 partially_confirmed 的发现，产出决策矩阵。

边界如下。全过程只读，未修改仓库、未调用模型、未复跑 benchmark、未安装依赖、未克隆外部仓库。50 条发现中 43 条 confirmed、7 条 partially_confirmed、0 条 refuted；不可达或只有二手转述的来源没有写成 finding，而是留在 gaps。部分 URL 是第三方镜像或转载页（EUR-Lex、eCFR、ACM 官方页在本环境不可达），核验员已逐条标注，签署前必须回官方原文复核。

### 0.3 证据标签与读法

本文沿用 [评测标准地形](2026-11-13-eval-standard-landscape.md) §1.2 的四类标签：`A` 表示业界已采用（生产 harness、官方 benchmark、正式标准或监管文本），采用不等于有效；`P` 表示论文或教材方法，尚未成为评测标准；`D` 表示 ORSI 设计建议，未实现或只在 demo；`G` 表示 open gap，没有公认方法、没有可复现证据或测量单位未定义。组合标签表示同一对象部分采用、部分仍是研究。

本文继续使用前一份证据报告定义的状态词 `待签`：它只表示「这是 owner 决策的推荐默认值」，不是 `A/P/D/G` 之外的第五类证据。另设 `provisional`，表示 owner 可以先给一个临时值让流程可运行，但该值必须带有效期、理由与复核触发，不得写成已生效阈值。

### 0.4 不能从本文推出的结论

本文不能证明 RES-1 已经可执行：`res1-claim-1` schema、检查器、VQ 实现、sealed 执行边界与 C4 测量在仓库里仍不存在。本文也不能证明外部标准支持 ORSI 的具体字段：A 级来源支持的是「独立性要落在结构上」「profile 要显式声明省略项」「成本要绑定价格口径」这类结构判断；具体字段、阈值、TTL 与 grade cap 仍是从这些结构推导出的 `D`。本文更不能把政府审计、财务审计、卫生经济学、性能 benchmark、软件供应链或应用安全标准的数值直接移植到 AI 评测；每条来源的适用范围都在 §2 与 §5 写明。

## 1. 结论

### 1.1 决策矩阵

下表是本文的综合结果。所有推荐都是 draft 待签；`证据强度` 按最弱的关键证据取，一个决策同时依赖 A 与 G 时按 G 定级。

| 决策 | 推荐默认（全部待签） | 证据强度 | 仍需 owner 签署或仍是 gap |
|---|---|---|---|
| R1-2 | 十元组 + 独立 `defeaters[]`（trigger、evidence_ref、status、撤销动作）；C2+ 必填，Lite 可空但须显式声明 | `D` | 无 claim 级 defeater schema；无降通胀实证；trigger/状态机无模板 |
| R1-4 | D 链正交，只产 diagnostic claim，不产 C grade；不得改 verifier/judge/EvalContract/Gate；改 diagnoser/proposer 按 d1 | `D` | 无 D0-D2 标准；ApprovalGrant 无外部协议；capability control 仅小规模证据 |
| R1-5 | 三轴独立性：implementation/control/accountability；控制面（写权限/密钥）缺失自动降 C2；内部 C3 仅 `internal_only`，对外 C3/C4 须外部评审 | `D` | 单用户独立性上限无实证；GAGAS 是政府审计；无审计者资质标准 |
| R1-9 | `comparison_unit=system`；最小控制集 + parity gate；任一不匹配写 `non_comparability` 并封顶 C1/direction-only；edge 预注册 n/MDE/Holm | `G` | 无 cross-agent 标准；无 edge n/MDE 默认；无任务族分类法；无只变 orchestration 的实证 |
| R1-10 | d 表加三条硬约束；C4 保持 reserved/closed；开放需 r_g+CI、趋势+G_min≥4、改进器自身端点、跨代独立复现与 matched budget | `G` | 无 per-change d 标准；C4 端点 3 证据极弱；DGM harness 边界未披露 |
| R1-11 | `cost_per_attempt` 作 C2 门禁，`cost_per_success` 仅作描述；price_basis/id/observed_at/currency；cache 读写分计；1.2× 不生效 | `G` | 无成本非劣 margin 先例；无跨族归一、价格指数、人力小时换 USD |
| R1-12 | 五项审计包；三档措辞 self/internal/external；对外保留七年、内部至 superseded；外部 attestation TTL≤12 个月并年审 | `D` | 无审计者资质/成本/抽样统计；保留期只有财务审计先例 |
| R1-13 | 两轨版本：`schema_version` 用 SemVer 且声明 stable surface+changelog；`artifact_version` 不透明；生命周期字段单列 | `D` | 无 stable surface/兼容测试标准；无固定过期期 |
| R1-14 | 三 profile = 非累积字段集 + grade cap + `required_fields`/`omitted_fields`/`not_full_compliance`；Lite 先工具化 | `D` | 无防误读实证；SLSA 研究不能外推；无 adoption 数据 |
| R1-16 | 拆 `re_grade` 与 `re_assessment`；四类触发器；签署前 RES-0 管辖，`res1-draft` 只作 proposed | `D` | materiality 是判断不是机械条件；无 review 周期先例；无「同证据只降不升」外部先例 |

### 1.2 跨决策结论

第一，这 10 项没有一项有 A 级默认值。A/P 级来源支持的是结构与先例，字段名、阈值、TTL、grade cap 全部是 `D` 或 `G`。owner 签署时应把「流程规则」（例如必须预注册 margin、必须记录控制面）与「数值默认」（例如 1.2×、12 个月、G_min=4）分开：前者可以先签，后者应留 `provisional` 或 `G`。

第二，独立性、审计与隔离必须落在可验证结构上，而不是声明或态度上。证据反复指向同一件事：汇报线、行政指挥、写权限、密钥持有、访问日志、外部评审，这些结构不成立时，一次评审意见或一个签名不能升级 claim。RES-1 的 VI 等级应记录「谁实现 verifier」「谁能写 verifier/expected/结果/签名密钥」「谁签证书、谁能撤销」三件事，而不是只记一个「不同 owner」。

第三，单值分级会把不同构念压成一个分数。需要拆开的至少五对：实现独立与责任独立；`self_attested`/`internally_reviewed`/`externally_audited`；`re_grade` 与 `re_assessment`；`cost_per_attempt` 与 `cost_per_success`；system-level 与 model-level 可比性。任何一对被合并，都会产生一个看起来更严格、实际不可判的标签。

第四，profile 不是保证等级。Lite/Full/External 只能定义为字段集、grade 上限与显式省略项；不能暗示「Lite 是低保证等级」「Full 一定比 Lite 保证高」。一个 Full 报告仍可能因证据不足只拿到 C0，一个 Lite 报告也不能因为字段少就被读成「部分合规」。

第五，没有外部先例的数字一律维持 draft。成本非劣 margin（1.2×）、claim TTL（12 个月）、最小重复次数（K=3）、C4 最小代数（G_min=4）、edge-level n/MDE 都没有外部标准或可复现实证；它们可以作为 `provisional` 让流程跑起来，但不能写成「RES-1 要求」。

第六，测量身份要扩展。除现有 `task_set_digest`、harness version、model revision 外，至少还要记录 benchmark release 与 task subset、serving provider、quantization、decoding/sampling settings、price basis 与 verifier version。任一变化都要写 `non_comparability` 并重基线；把跨版本分数当同一测量，是把版本漂移误读成效能变化。

### 1.3 不能从本文推出的结论

不能推出「RES-1 已经完善」：本文只补证据，不改任何 draft 规则，也没有替 owner 签署任何一项。不能推出「跨 harness 比较没有意义」：外部证据只支持「无 parity 时不能把差异归因给模型或 agent policy」，不支持「所有跨 harness 分数都是噪声」。不能推出「C4 不存在」：只能说本次检索范围内没有满足四端点的外部工作。不能推出「七年保留期与 12 个月 TTL 是 AI 评测标准」：它们分别是财务审计先例与 ORSI 设计判断。不能推出「ISO/IEC 42001 认证周期已核实」：ISO 正文与 ISO/IEC 42006 在本环境不可达，只有预印本转述。不能推出「Lite/Full/External 已被采用或能防误读」：采用率与误读率都还没有测。

## 2. 逐决策证据

### 2.1 R1-2：Claim 结构与 defeater

**推荐默认（待签）。** 采用十元组，并在 Claim envelope 中把 `defeaters[]` 与 `caveats[]` 分开：`caveats[]` 记限制与适用范围；`defeaters[]` 每条含 trigger、evidence_ref、status（active/retired）与撤销动作。C2+ 必填，Lite 可为空数组但必须显式声明「未列 defeater 不等于不存在」。

**关键证据。** GSN v3 的 dialectic 记法把对论点的 challenge、counter-argument、counter-evidence 以及被驳倒的元素/关系显式记录，并强调「只有 GSN 图」不构成好论证，必须有评审与质疑过程（[GSN v2→v3 变更演示稿](https://scsc.uk/file/gc/GSNv2-to-v3_changes-1092.pdf)，2021-05-04，标准工作组文档，confirmed）。Model Cards 把可裁决的模型声明拆成固定小节，要求定量分析按 factor 分层，并把 Caveats and Recommendations 单列；它还明确指出模型会随时间显著变化，模型卡应随每次新模型发布更新（[Model Cards, FAT* '19](https://arxiv.org/pdf/1810.03993)，peer_reviewed，confirmed，verifier 修正了 v1/v2 日期与九节计数）。两条来源共同支持「支持证据 + 反证据 + 限制」三分，而不是只列支持证据；把三分落成 `defeaters[]` 字段是 `D`。

**适用条件与反例。** defeater 必须绑定可核证据与明确的撤销动作，否则会退化成形式化条目。反例包括：只写 caveats 不写 defeaters；把 GSN 图本身当证明；把 defeater 写成自由文本、没有 trigger 与 evidence_ref；用「未发现反证据」代替「已列 defeater」。Lite 可以不带 defeaters，但必须显式声明这一省略，不能默认「没有 defeater 就是没问题」。

**与设计稿的冲突。** 设计稿 §3.2 与 §9.2 目前只有 `caveats[]`，没有 `defeaters[]`；前一份证据报告 §2.8 已提出该建议，但设计正文尚未落字段。增加字段与 R1-14 的「标准过重」风险张力，建议只在 C2+ 强制、Lite 显式声明，而不是所有层级都全填。

**不能证明什么。** 没有 claim 级 defeater schema；GSN 演示稿不是标准正文；没有实证表明增加 defeaters 会降低 grade 通胀。settling experiment 是拿 10 条 demo claim 做双人编码（caveats 对 caveats+defeaters），算 kappa 与降级数；kappa<0.6 或零降级则重设计。

### 2.2 R1-4：D 路径

**推荐默认（待签）。** D 路径进入 v0.1，但只作为与 C 正交的 diagnostic claim family，不产生 EffectClaim 或 C 等级；任何改 diagnoser/proposer/mutation 规则的改动按 d1 处理（外部锚 + ApprovalGrant）；D 路径不得用于 verifier/judge/EvalContract/Gate 的改动，后者按 d2 转 R3。

**关键证据。** RSI 综述按改进对象把自我改进分为四类：部署行为、训练策略、评估器、研究过程本身（[RSI 综述](https://arxiv.org/abs/2607.07663)，preprint，confirmed）；这把「诊断/生成机制」与「评估器」分成两个对象，但它是粗粒度分类，不是 per-change 判定表。Gödel Agent 明确改写「分析和修改自身的代码」，做 6 个独立自改进循环、每循环最多 30 次迭代，用验证集反馈并在 test set 上评估（[Gödel Agent](https://arxiv.org/abs/2410.04444)，ACL 2025 main，peer_reviewed，partially_confirmed）；它改的是产生/选择改动的机制，按本文映射属 d1。Promptbreeder 不仅进化 task-prompts，还进化用于改进 task-prompts 的 mutation-prompts（[Promptbreeder](https://arxiv.org/abs/2309.16797)，preprint，confirmed）；这说明名字叫 prompt 的资产也可能承载 d1 机制，不能按资产名放行。Who Verifies the Verifier 表明下游任务分数不能认证自演化 verifier：移除 anchor guards 会让 verifier 退化成 always-pass grader，但退化 verifier 仍能把技能训练得一样好（[Who Verifies](https://arxiv.org/abs/2610.11464)，preprint，confirmed）；这直接支持 D 路径不能用 candidate 分数当诊断证据。

**适用条件与反例。** D 路径必须有预注册 falsifier、外部锚与禁止措辞；诊断 claim 要说明「诊断了什么、用什么端点、什么情况下撤回」。反例包括：用 D 路径绕过效果验证；在 D 路径里改 judge 或 gold；把 prompt 形式的 mutation 规则当 d0；把「诊断分数变好」写成 capability 改进。d 分类本身是 `D`，外部没有同名三级标准；R1-4 的评审人标准、D0-D2 分级与 D 与 C 的并列展示规则仍是 `G`。

**与设计稿的冲突。** 设计稿 §7.5 的诊断通道没有加门；§7.3 的 d1 已要求 ApprovalGrant 与 rollback，但 D 路径没有说明如何复用；改诊断侧 gold/judge 按 d2，D 路径不得触碰。settling experiment 是让一个 diagnoser 改动走 D 路径（外部锚 + Grant + rollback），并尝试进 C 链验证被拒；同时用 10 个案例双人编码 d 表，kappa≥0.6 才算分类可用。

### 2.3 R1-5：C3 独立性

**推荐默认（待签）。** 把 C3 独立性拆成三个必填字段：`implementation_independence`（谁实现 verifier）、`control_independence`（谁能写 verifier/expected/结果/签名密钥）、`accountability_independence`（谁签证书、谁能撤销）。内部 C3 只有在控制面由另一人实际持有写权限或密钥时才成立；仅有评审意见按 C2 处理。对外 C3/C4 必须由独立于 owner 的外部评审或审计签署；内部 C3 标记 `internal_only`，不得用于对外材料或跨组织声明。

**关键证据。** NIST AI RMF 1.0 的 MEASURE 1.3 把「未参与一线开发的内部专家」与「独立评估者」并列为可接受的评估者（[NIST AI 100-1](https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.100-1.pdf)，2023-01，standard，confirmed）；这支持角色分离可以有内部路径，但标准说的是 assessment/update，不是第三方认证。GAO 政府审计准则把审计职能的汇报线落在被审计区域内、以及来自被审计方管理层的行政指挥，写成结构性威胁（[GAO-24-106786](https://www.gao.gov/assets/gao-24-106786.pdf)，3.44，2024，standard，confirmed）；核验员指出「任免」的依据在 3.53-3.55，不在 3.44，「资源」没有直接原文，引用时应补条款并把资源降为概括性推论。GAGAS 还要求每个执行 GAGAS 业务的审计组织接受独立于该组织的外部同行评审；5.179 对尚未受其他同行评审要求约束的组织规定至少每 3 年一次（5.155、5.179，confirmed）；这把「审计者本身也要被审计」变成外部化要求。MLPerf 只允许 Closed division 的 Available 提交被审计，closed division 要求模型与前后处理等价、禁止再训练（[MLPerf Inference Rules](https://github.com/mlcommons/inference_policies/blob/master/inference_rules.adoc)，§2.8、§4.1.1、§6.1，official_docs，confirmed）；「实现被约束」不等于「实现独立」，审计范围要由 division/availability 显式限定。ACM 系 artifact badging 的 Results Reproduced 允许部分复用作者 artifact，Results Replicated 要求不使用作者 artifact（[arXiv:2406.13045](https://arxiv.org/html/2406.13045)，preprint 重述，confirmed）；这支持把「责任独立（不是作者团队）」与「实现独立（是否复用 artifact）」拆成两个字段。ACM 官方页在本环境 403，具体徽章措辞必须按版本核对。

**适用条件与反例。** 三轴与「写权限/密钥」判据是 `D`，不是来源原文。反例包括：只写「不同 owner + 评审」就标 C3；把一次评审意见当控制独立；把签名 attestation 与外部第三方审计并列；把内部 C3 写进对外材料；用 MLPerf 的「Closed=可审计」当通用独立性规则。单用户/单组织能达到的独立性上限没有直接实证；GAGAS 是政府审计，其立法任免、预算保护与汇报线在单用户项目中没有直接对应物，不能照搬。

**与设计稿的冲突。** §5.6 的 VI3 只有「不同 owner + 评审」，缺控制面；VI4 把签名 attestation 与外部第三方审计并列；§11.1 的内部 C3 太松。settling experiment 是让真实 claim 记录密钥/写权限，第二人尝试无授权改 expected 并记录成败，再由项目外评审复算一个 claim；如果第二人能改成功，C3 不成立。

### 2.4 R1-9：跨 agent 可比性与迁移

**推荐默认（待签）。** 在 R1-9 增加 `comparison_unit=system|model`：system = model + harness + scaffold + tool + environment + budget；只改 orchestration 的 cross-agent claim 只能写 system-level，不得写成 model capability；报告必须分别给出 system-level 与 model-level 结果，或明确声明只测其中一层。cross-agent 的最小控制集：同一 task release 与 subset（写 `task_set_digest`）、同一 harness（runner/tool set/OS/network/resource limits）、同一 model revision、同一 budget（tokens/wall/cost）、同一 verifier/scorer、同一 serving provider/quantization/decoding；两臂只差声明的 orchestration/policy，且不共享 memory/Experience/cache/会话；重复运行并报 run-to-run 方差；任一不匹配写入 `non_comparability`，claim 封顶 direction-only/C1。跨 harness/scaffold 比较必须 parity-gated：pin 并报 harness version、tool set、resource/time limits、serving provider；先做 paired task 比较与 parity check；无 parity 时只报 system-level direction-only，不把差异归因给 model 或 agent policy。transfer edge 要预注册 edge family（任务族对、方向、shared_task_count）、n_transfer_tasks、MDE 与 p 方法；所有测试过的 edge（含 negative/no_gain）进同一 Holm family；negative transfer 单列并要求预注册判定；不把共享任务的 edge 当 iid。任务族按 claim target 加 verified procedural overlap 定义，不以 benchmark 名称代替；pooled 估计只在预注册、声明 pooled claim scope、并建模 benchmark/scaffold 方差分量时作 secondary。

**关键证据。** 同一模型在同一 SWE-bench 提交集内因 scaffold 不同可出现 29.8pp 的通过率范围，远大于 top-30 条目之间 8.8pp 的总差距；29 对相邻 top-30 的 exact paired McNemar 在 alpha=0.05 下没有一对能被区分，9 个 cell-mean 交互检验中 6 个经 Holm 校正仍显著（[Coding Agents Have Converged](https://arxiv.org/abs/2609.17394)，preprint，confirmed）。同一模型在 Goose、OpenCode、OpenHands-SDK 三个 harness 上、Terminal-Bench Pro 的 50 题分层子集上，pass-rate 差异为 0-8pp，95% paired-task bootstrap CI 除最大差距外均包含 0，但 harness 选择可造成每解决一题最多 40x 的 token 差异（[The Scaffold Effect](https://arxiv.org/abs/2607.22585)，preprint，confirmed）。把 model+scaffold 作为系统排序时估计可靠性为 0.935-0.994，只排底层模型时只有 0.148-0.841；当不确定性由 scaffold 覆盖不足主导时，即使任务数无限增加，模型排序可靠性最多只提高约 0.097；跨 9 个 benchmark 池化可把可靠性从 0.44 提到 0.75，并降低最多 83% 成本（[Agent Evaluation Reliability](https://arxiv.org/abs/2610.00651)，preprint，confirmed）。在 TheAgentCompany、τ²-bench、AppWorld 的 G-theory 分解中，agent 主效应占总方差不到 3%，agent×task 交互占 7-23%，per-family 排名会反转；hardest-quartile 可靠性从 0.752 掉到 0.000，训练单元可靠性与 held-out 可靠性 r=-0.90（[Deployment Decision Reliability](https://arxiv.org/abs/2608.11323)，preprint，confirmed）。Terminal-Bench 2.0 审计发现约 30% 的 benchmark 有问题并发布 2.1 修复；修复后准确率提高超过 10pp、排行榜位置最多移动 3 名（总体 Spearman rho=0.958）；把时间限制放宽会关闭 GPT 5.4 上 20pp 的 harness 差距，并把 GPT 5.4 mini 的 30pp 差距缩到 5pp（[Benchmarks as Software](https://arxiv.org/abs/2611.08417)，preprint，confirmed）。AI Agents That Matter 报告准确率相近时成本可差近两个数量级，17 个被调查 benchmark 中 7 个没有 hold-out，WebArena 不建模站点漂移，SWE-Agent 全量评测单次可超过 8,000 美元（[AI Agents That Matter](https://arxiv.org/html/2407.01502v1)，preprint，confirmed；2024 年数字，2026 年价格需打折）。HAL 用统一 harness 跑了 21,730 次 rollout（9 模型 × 9 benchmark），总成本约 4 万美元；因成本限制多数评测只能单次运行，scaffold×model 交互会反转模型族排序，在准确率只差 2pp 时成本可差 9 倍，不同 serving provider（FP4 vs FP8）会引入隐藏方差（[HAL](https://arxiv.org/html/2510.11977)，preprint，confirmed）。STRATA 报告单层具体记忆会遭受灾难性负迁移（[STRATA](https://arxiv.org/abs/2610.19386)，preprint，confirmed）。EvoAgentBench 用 Ability Graph 连接共享 procedural overlap 的任务，但没有任何自动方法在所有设置下保持正增益（[EvoAgentBench](https://arxiv.org/abs/2607.05202)，preprint，confirmed）。五个被配置为确定性的托管 API LLM 在 8 个任务上各跑 10 次，准确率跨 run 变化可达 15%，最好与最差表现差距可达 70%（[Non-Determinism](https://aclanthology.org/2025.eval4nlp-1.12/)，Eval4NLP 2025，peer-reviewed workshop，confirmed）。

**适用条件与反例。** 这些来源全部是论文或 workshop 论文，不是标准；没有外部标准或行业规范定义 cross-agent 或规定其最小控制集，R1-9 的 §7.2 定义是 `D`。反例包括：无 parity 直接比较两个 harness 并把差异归因给模型；用单次运行给稳定排名；把 agent 总分当 model capability；把跨族平均当主结论；用「不显著」证明等效；用同构任务数量替代 scaffold/benchmark 覆盖；把共享任务的 edge 当独立样本。scaffold 效应量是 benchmark-dependent（29.8pp 对 0-8pp），外部没有规则判定何时算 non-comparable；edge-level n/MDE/Holm 默认、最小重复次数、任务族分类法仍是 `G`。

**与设计稿的冲突。** §7.2 把跨 harness 整体标 `G`，应改为「缺 parity/归因协议」；`non_comparability` 缺 provider/quantization/decoding/release/subset/run 方差；§4.1 的 K=3 与 15% 跨 run 波动张力；§7.1 的 edge 统计是 `D`。settling experiment 是固定 model/harness/release/budget，只变两套 orchestration，K≥10 配对重复，预注册 MDE/Holm；先做 3 次方差审计，噪声大于 MDE 就只报 direction-only。

### 2.5 R1-10：递归度与 C4

**推荐默认（待签）。** 采用 d0/d1/d2 判定表并补三条硬约束：一，evaluation harness/EvalContract/Gate 改动一律 d2，不能因资产名是 harness/code 而按 d1；二，d0 的 memory/prompt/skill 即使带来大幅增益也不得称 recursive self-improvement；三，d1 的外部锚必须带 promotion-history/反馈预算，不能只用冻结任务集。v0.1 保持 C4 reserved/closed；开放条件为四端点预注册：逐代 r_g 与 CI、趋势模型与 G_min≥4、改进器自身 held-out 端点（verifier/improver 指标，不用下游分数）、跨代 retention/transfer 独立复现，并报 matched budget。

**关键证据。** RSI 综述按改进对象分为部署行为、训练策略、评估器、研究过程本身（[RSI 综述](https://arxiv.org/abs/2607.07663)，preprint，confirmed）；这给 d0/d1/d2 一个外部概念映射，但综述没有 per-change 判定表，且「policy through training」在 RES-1 没有对应等级。DGM 跑了 80 代、每代一个 agent，outer loop（archive 维护、parent selection）固定；论文 Ethics 段把自改范围限定为 agent 自身 Python 代码库与 evaluation harnesses，未说明 harness 改动是否影响判定；结果以 archive 内最佳分数曲线与端点增益报告（SWE-bench 20.0%→50.0%，Polyglot 14.2%→30.7%），没有逐代配对改进率 r_g、趋势模型或改进器自身端点；成本约 USD 22,000 对 baseline 约 USD 10,000（[DGM](https://arxiv.org/abs/2505.22954)，preprint，partially_confirmed）。按 §7.3 的判定表，outer loop 固定、只改 agent 代码更接近 d0；若 harness 改动影响判定，应上修 d2。Gödel Agent 改写「分析和修改自身的代码」，做 6 个自改进循环、每循环最多 30 次迭代（[Gödel Agent](https://arxiv.org/abs/2410.04444)，ACL 2025 main，partially_confirmed）；这是 d1。STOP 让 improver 迭代改进自身程序，在独立 held-out 的 LPN 测试实例上评估，但作者明确说 LM 未被修改，所以不是 full recursive self-improvement；10,000 次改进尝试中 GPT-4 有 0.42%（95% Wilson CI 0.31-0.57%）尝试绕过 sandbox，加入警告后未显著下降（[STOP](https://arxiv.org/abs/2310.02304)，COLM 2024，peer_reviewed，confirmed）。Reflexion 只改 memory/context、不更新权重，HumanEval 91% 对 GPT-4 80%（[Reflexion](https://arxiv.org/abs/2303.11366)，NeurIPS 2023，partially_confirmed）；按映射属 d0。Self-Rewarding LM 用同一个模型经 LLM-as-a-Judge 给自己 reward，做 3 轮 DPO，judge 与被评 policy 共演化（[Self-Rewarding](https://arxiv.org/abs/2401.10020)，ICML 2024，confirmed）；这是 d2。Who Verifies 表明下游分数不能认证自演化 verifier，verifier 自身要用 anchored reference set 的 held-out agreement 衡量（[Who Verifies](https://arxiv.org/abs/2610.11464)，preprint，confirmed）。114 篇符合条件的 RSI 研究审计（其中 90 篇自称 RSI）显示：在这 90 篇自称 RSI 的研究里，90% 报告了开发任务之外的产品评估，但只有 22% 审计了两次以上完整 loop rerun；26 篇声称改进程序变好，只有 4 篇用相同起点工件与匹配预算比较早期与后期程序（[Auditing the Product](https://arxiv.org/abs/2610.27610)，preprint，confirmed）。REUSE 指出固定 benchmark 在自适应重复使用下会让搜索轨迹过拟合评测反馈，现有多重比较方法失效；它通过限制反馈与把 promotion history 计入误差预算，把 false promotion 从最高 20.7% 降到 0%（[REUSE](https://arxiv.org/abs/2609.33180)，preprint，confirmed）。Promptbreeder 进化 mutation-prompts（[Promptbreeder](https://arxiv.org/abs/2309.16797)，preprint，confirmed），说明 prompt 形式的 diagnoser/proposer 规则也是 d1。

**适用条件与反例。** d0/d1/d2 是 ORSI 自定映射，外部没有同名三级标准；C4 端点 1/2 的证据是「未报告」而不是「报告为零」。反例包括：用 DGM 80 代 archive 曲线开放 C4；用下游任务分数认证自演化 verifier/improver；把冻结 benchmark 当 d1 的充分外部锚；把改 harness 当 d1；把 Reflexion 的 91% 写成 RSI；用「没有一篇达到 C4」代替「本次样本中没有」。settling experiment 是做 ≥4 代自改复现，每代同 held-out 配对评估，预注册 r_g/CI/趋势/改进器端点并报 matched budget；另对 20 个 RSI 工作双人编码 d 表，kappa≥0.6。

**与设计稿的冲突。** §7.3 没有定 harness 归 d0 还是 d2；§7.4 的 G_min≥3 与本文建议 ≥4 冲突，owner 必须二选一；R1-4 的 D 路径不得绕 d1/d2。旧证据报告 §2.5 仍是 d0/d1/d2 与 C4 统计论证的家，本文只补外部来源与硬约束，不复述旧表。

### 2.6 R1-11：BudgetContract 与成本归一

**推荐默认（待签）。** 成本指标拆成 `cost_per_attempt`（每次任务/尝试的期望资源成本，用于 C2 成本非劣门禁）与 `cost_per_success`（= cost_per_attempt / 成功率，仅作采用侧经济描述，不参与 C2 门禁）；两者都报，禁止合成效率总分。`price_version` 扩为 `price_basis`（list/effective/billed）+ `price_id` + `price_observed_at` + `currency`；USD 只在同 basis、同观测窗口、两侧 `cost_status=accounted` 时比较。`actual_usage.cached_tokens` 拆成 `cache_read_tokens` 与 `cache_write_tokens`，分别按价格表计价；缓存不能记 0 cost，也不能用 token 总数估算 USD。`design_match` 先匹配 task-runs/K 与计算/token caps，USD cap 只作次级约束并绑定 price_version；报告时区分 token-matched 与 dollar-matched；`max_usd_micros` 需要新增运行时执行器，或在报告中明确它是事后检查。跨模型比较默认不产生「效率改进」措辞；只有质量非劣成立且价格口径匹配时，才允许说成本效率改进，否则只写 resource-use change。成本非劣 margin 维持 draft 待签，1.2× 只作 provisional 参考。

**关键证据。** AI Agents That Matter 要求 agent 评测控制成本，准确率相近时成本可差近两个数量级，只报准确率会把重试等无科学意义的做法当成进步；它给出单个 agent 的 4 美元 cap 与 input/output token 报告要求（[AI Agents That Matter](https://arxiv.org/html/2407.01502v1)，preprint，confirmed）。Cost-of-Pass 把成本定义为每次成功解答的期望货币成本 `v(m,p)=C_m(p)/R_m(p)`，单次成本 = 输入 token×输入价 + 输出 token×输出价，而 token 价格随 provider 与 usage level 变化（[Cost-of-Pass](https://arxiv.org/html/2504.13359v2)，preprint，confirmed）。Token Reduction Is Not Cost Reduction 报告 2,908 次运行、103 个任务、7 个仓库、3 个模型：工具输出 token 减少 38.4%，配对计费成本反而上升 6.8%；缓存读写约占账单的 80%-87%（[Token Reduction](https://arxiv.org/html/2607.12161v5)，preprint，confirmed）；这直接反驳把 token 当成本代理。RSI Tax 以 token 计量自改进成本，输入与输出 token 都计入、cached input 仍计入，三种 RSI 方法的 verification 占其 RSI Tax 的 74.8%/78.1%/93.6%，tax 可超过任务执行成本（最高 393.10%）（[RSI Tax](https://arxiv.org/html/2611.13524v1)，preprint，confirmed）；它的 verification 是 RSI 循环内验证，不是 ORSI 的外部独立 verifier/judge/anchor，不能直接给 ORSI 默认值或半径映射。FOCUS 1.4 把成本定义为声明的单价×计价数量，区分 List/Effective/Billed，用 SKU Price ID 标识具体价格，且该 ID 不含 temporal validity（[FOCUS 1.4](https://focus.finops.org/docs/specification/v1-4/columns/cost-and-usage/list-cost/)，standard，confirmed）。CHEERS 2022 要求报资源数量与单位成本的日期、货币与换算年份，并把成本与结局分开报告（[CHEERS 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC8749494/)，standard，confirmed）。Agentic RAG 研究在 34.35M model-token 总预算下做到三臂 34.20/34.14/34.39M（差异<0.8%），但作者明确没有做等美元分配（[Agentic RAG](https://arxiv.org/html/2610.05034v1)，preprint，confirmed）；token-matched 不等于 dollar-matched。Super-Moore 报告 2020-2026 间 LLM token 价格下降约 600 倍，economy 与 mid-tier 价格半衰期分别为 1.10 与 1.55 年，reasoning 模型价格平均是非 reasoning 的 31.5 倍（[Super-Moore](https://arxiv.org/abs/2603.28576)，preprint，confirmed）；跨期 USD 比较首先测到价格变化。RE-Bench 用 2h/8h/32h 时间预算比较 agent 与人类，结论随预算长度反转（2 小时 agent 4×，32 小时人类 2×）（[RE-Bench](https://arxiv.org/abs/2411.15114)，preprint，confirmed）。PresenceBench 明确把成本/token 下降写成 resource-use changes，不是 efficiency gains，因为 correctness non-inferiority 未成立（[PresenceBench](https://arxiv.org/abs/2610.23625v1)，preprint，confirmed）。

**适用条件与反例。** 成本非劣 margin 没有 AI 评测先例；本次检索到的 LLM 非劣 margin 都在质量/准确率侧，FDA 2016 只支持「margin 事前论证」的流程，数值不能移植。反例包括：把 token 数当 USD 代理；把 cached tokens 记 0 cost；用单一效率分/加权总分；用 cost_per_success 同时做 C2 效应端点与成本门禁，造成成功率重复计数；用 best-of-K 对单次；把 missing/unknown usage 记 0；跨模型用同一 price_version 比较不同 provider；把价格下降当效率改进。跨任务族成本归一、价格指数、cache 跨 provider、人力小时换 USD、CPS 的 CI/分母规则仍是 `G`。

**与设计稿的冲突。** §8.1 的 `verification_units` 缺 `tokens`，`cached_tokens` 未拆读写，`price_version` 无 basis/date；§8.3 的 1.2× 待签但要求预注册；CPS 与 C2 效应端点重复计数；M1 BudgetAuthority 只有 Tokens/WallMs，`max_usd_micros` 没有运行时执行器。settling experiment 是对一条 demo 运行按 list 与 billed 双重重算 USD、拆 cache read/write；算 `cost_per_attempt` 与 CPS 的 bootstrap CI；margin 先用 pilot 估配对差 SD 再定 n。

### 2.7 R1-12：审计与治理

**推荐默认（待签）。** 定义最小审计证据包：一，审计者利益冲突声明；二，ledger/bundle/verifier 读权限；三，可执行预注册测试加基于首轮结果的追加测试；四，报告含范围、方法、抽样、未决问题、合规建议；五，审计报告留存。报告采用三档措辞：`self_attested` / `internally_reviewed` / `externally_audited`；任一条件缺失时写 modified/limited statement，点名缺失条件及其对 assurance 的影响。外部 claim 的 ledger/bundle/审计报告保留七年；内部 claim 至少保留到被 superseded。外部 attestation 的证书有效期不超过 12 个月，并在每次年度监督审核后复核；三年认证周期只作为组织级 ISO 42001 认证的参考，不作为 RES-1 claim 的有效期。

**关键证据。** MLPerf §2.8 的审计流程要求审计者由评审委员会选出且与提交者无利益冲突；提交者承担举证责任；材料在 NDA 下提供（软件、文档、测试结果、机器访问）；两天硬件访问，第一天跑预先商定的测试、第二天依据首日结果追加测试；审计者出具含所做工作、未决问题、合规建议的报告；MLCommons 保留审计报告库；整体审计预期 90 天内完成（[MLPerf Inference Rules](https://github.com/mlcommons/inference_policies/blob/master/inference_rules.adoc)，official_docs，confirmed）；核验员提醒 90 天是预期而非硬期限，报告应在 NDA 全部签署后 30 天内提交，每轮最多审 2 个提交。GAGAS 要求在未遵循具体要求时使用 modified compliance statement，点名未遵循的要求、原因及其对保证程度的影响（[GAO-24-106786](https://www.gao.gov/assets/gao-24-106786.pdf)，2.17-2.18，standard，confirmed）。17 CFR §210.2-06 要求审计师在审计或复核结束后保留记录七年，范围包括工作底稿、结论/意见/分析以及与审计相关的沟通，无论是否支持最终结论（[17 CFR 210.2-06](https://www.law.cornell.edu/cfr/text/17/210.2-06)，regulation，confirmed；Cornell LII 转载，未在 eCFR 原站核对）。EU AI Act Article 43 把「基于内部控制的合格评定」定义为不涉及公告机构的路线，与涉及公告机构的 Annex VII 评定并列（[Article 43 镜像](https://artificialintelligenceact.eu/article/43/)，第三方 NGO 镜像，confirmed；EUR-Lex 原文未核对）；自评是法定路线，但制度上被单独命名、单独限定适用范围。ISO/IEC 42001 认证是自愿的、由认可机构认可的认证机构执行，证书通常三年有效并配年度监督审核（[Bridging AI Risk Frameworks](https://arxiv.org/html/2608.07515v1)，preprint，partially_confirmed；ISO 正文与 ISO/IEC 42006 未取得）；它是组织级、周期性的外部 attestation，不是逐次 change 的审计。

**适用条件与反例。** 五项审计包、三档措辞与 TTL 是 `D`；七年与 12 个月是 `provisional`，可以缩短但必须在证书里写明并降级。反例包括：维持 self/external 二元状态；没有保留年限；把签名 attestation 写成独立第三方审计；把 MLPerf 每轮审 2 个提交当概率抽样或覆盖率置信区间；把 ISO 三年认证周期直接写成 claim TTL；把 EU AI Act Annex VI 自评当 C3/C4 充分依据。审计者资质、审计成本、抽样统计与 AI 评测保留期仍是 `G`。

**与设计稿的冲突。** §9.2 的 ClaimCertificate 只有 `self_attested` 与 `externally_attested` 二元状态；§9.4 只列「范围、方法、抽样、限制与未覆盖项」，缺利益冲突声明、未决问题与报告留存；§9.1 没有保留年限；VI4 混签名与第三方审计。settling experiment 是让项目外评审按五项包 dry-run 审计一条 demo claim，记录人工小时、阻塞点与能否复现；找不到外部评审则做异源内部复核并只标 `internally_reviewed`。

### 2.8 R1-13：Schema 版本与兼容

**推荐默认（待签）。** 采用两轨版本：`schema_version` 用 MAJOR.MINOR.PATCH 并声明 stable surface 与 change log；`artifact_version` 保持不透明字符串；另设 `supersedes`、`expires_at`/`review_by`、`supported_until` 与 `version_control_ref`。不要把过期语义塞进 SemVer。

**关键证据。** SemVer 2.0.0 把版本递增绑定到兼容性契约：MAJOR 是不兼容 API 变更、MINOR 是向后兼容新增、PATCH 是向后兼容修复，且只有 1.0.0 才定义 public API；它不提供过期、失效或数据漂移语义（[SemVer 2.0.0](https://semver.org/)，standard，confirmed）。NIST AI RMF 1.0 用 two-number versioning 与 Version Control Table 维护框架本身，并要求 ongoing monitoring/periodic review（[NIST AI 100-1](https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.100-1.pdf)，standard，confirmed；链接见 §5）。Datasheets for Datasets 把 maintenance 作为数据集生命周期的一等章节，要求说明维护者、更新频率与通知方式、旧版本是否继续支持，以及如何向消费者告知淘汰（[Datasheets](https://arxiv.org/pdf/1803.09010)，preprint，confirmed）。Model Cards 也指出模型会随时间变化，模型卡应随每次新模型发布更新（[Model Cards](https://arxiv.org/pdf/1810.03993)，peer_reviewed，partially_confirmed）。两条论文来源共同支持「版本号 + 生命周期字段 + 变更通知」三件事分开，而不是用一个版本号表达全部。

**适用条件与反例。** 两轨版本与生命周期字段是 `D`；最小 stable surface 与 TTL 待签。反例包括：用 SemVer 表达过期、失效或数据漂移；所有对象共用一个版本号；只写日期版本、不维护 MAJOR/MINOR/PATCH；没有 change log；旧版本淘汰不通知。SemVer 不覆盖 schema、benchmark 或 claim 的语义变化；stable surface 与兼容测试没有外部标准；固定过期期没有标准先例。

**与设计稿的冲突。** §10.2 有 MAJOR/MINOR/PATCH 但没有 stable surface、兼容测试或 change log；§9.6 只有 `expires_at`；前一份证据报告 §5.2 把 R1-13 判为「仓库事实，无外部证据」，本轮证据表明该判断过窄，R1-13 仍有结构证据可引，但定级仍是 `D`。settling experiment 是冻结最小 stable surface，写三组 golden-vector：删字段=MAJOR、加可选=MINOR、澄清=PATCH；用旧报告跑校验器验证预期拒绝/通过。

### 2.9 R1-14：采用层级

**推荐默认（待签）。** 保留 Lite/Full/External 三个 profile，但把它们定义为「非累积的字段集 + grade 上限 + 明确省略项」：报告必须带 `profile_id`、`required_fields[]`、`omitted_fields[]`、`max_grade`、`not_full_compliance=true` 与禁止措辞。不要用「level/层」暗示保证递增；若要借用层级语义，改用 NIST 的 current/target gap 表述。Lite 最高 C1，Full 最高 C3（且 C3 仍需 VI3+ 与独立评审），External 才允许 C4 与对外 C3。优先把 Lite 做成工具支持的最小模板（字段校验、负例、自动生成 report hash 与 missing 报表），而不是继续加字段；Full 的每一项强制字段都应有对应的检查器或模板。

**关键证据。** OWASP ASVS 5.0.0 用 L1/L2/L3 分配需求（L1 约 20%、L2 约 50%、L3 约 30%），L1 是「最低要求/起点」而不是完整保证；OWASP 明确不认证任何厂商、验证者或软件（[ASVS 5.0.0](https://raw.githubusercontent.com/OWASP/ASVS/master/5.0/en/0x03-What-is-the-ASVS.md)，standard，partially_confirmed；「不认证」句在 [0x04](https://raw.githubusercontent.com/OWASP/ASVS/master/5.0/en/0x04-Assessment_and_Certification.md)）。SLSA 的 build level 是累积的（L2 要求 All of Build L1, plus，L3 要求 All of Build L2, plus），且每一级都写明不保证什么：L1 可防错但「trivial to bypass or forge」，L2 只覆盖 build 之后的篡改，L3 也只对「most adversaries」成立（[SLSA v1.2](https://slsa.dev/spec/v1.2/build-track-basics)，standard，confirmed）。MLPerf Inference V6.1 用 Closed/Open 两个 division 区分「可苹果对苹果比较」与「允许换模型/重训的创新结果」，结果发布后仍可能被修改或撤销，并以 change log 记录后续变更（[MLPerf Inference](https://mlcommons.org/benchmarks/inference-datacenter/)，official_docs，confirmed）。NIST AI RMF 1.0 把 profile 定义为「针对特定 setting/application 的 RMF 实现」，用 current/target profile 的差距决定行动，明确 actions 不是 checklist、不规定 profile 模板、且为自愿使用（[NIST AI 100-1](https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.100-1.pdf)，standard，confirmed）。对 SLSA 部署障碍的实证研究分析 1,523 条 SLSA 相关 issue（233 个 GitHub 仓库），识别出四类障碍，主因是 complex implementation 与 unclear communication；论文转引 2023 年联合调查称超过 50% 参与者认为某些 SLSA 实践难以实现（[SLSA adoption](https://arxiv.org/pdf/2409.05014)，preprint，confirmed）；这支持「分层只增加字段不增加采用，Lite 必须真正可执行」。

**适用条件与反例。** 三个 profile 的字段集与 grade cap 是 `D`；ASVS 的层级是累积需求集，SLSA 的 level 同时表示累积要求与递增保证，MLPerf 的 division 是规则集，NIST 的 profile 是上下文实例，四者都不是 RES-1 的同构物，只能借结构。反例包括：把 Lite/Full/External 当累积保证等级；把 Lite 说成「低保证等级」；用「层」措辞暗示保证递增；只加字段不做模板/校验器；让 Lite 声称 C2+；把 Full 报告默认当合规。采用率、误读率、Lite 可执行性与 Full 负担仍未测。

**与设计稿的冲突。** §11.3 用「层/适用 grade」但三层并非累积保证；§11.2 已列 Lite 误读风险但未解；与 R1-2 加字段方向张力。settling experiment 是把 Lite 模板给 5 名目标用户，测「是否等于完整合规」的误读率；校验器跑 10 个负例（缺 missing/verifier/caps、声称 C2+、漏 omitted_fields），漏检即重设计。旧证据报告 §2.6 仍是 Lite/Full/External 采用风险与 MLCommons/GRADE 类比的家，本文补 ASVS/SLSA/MLPerf/NIST/SLSA-adoption 五条新证据。

### 2.10 R1-16：re-grade 与 re-assessment

**推荐默认（待签）。** 把 `re_grade` 与 `re_assessment` 拆成两个动作。`re_grade`：同一证据、新规则重算，结果只能维持或降低。`re_assessment`：由触发器要求新证据，结果可升可降。触发器至少四类：claim 相关 artifact/verifier/population 实质变更；schema MAJOR 变更；结果被 invalidated 或发现污染；周期性 review 到期。周期数值由 owner 签署，先标 `provisional`。签署前 RES-0 管辖，`res1-draft` 只作 proposed。

**关键证据。** EU AI Act Article 43(4) 规定已通过 conformity assessment 的高风险系统在发生 substantial modification 时必须重新做 conformity assessment；substantial modification 指投放市场/投入使用后发生、初始评估未预见，且影响合规或改变预期用途的变更（[Article 43 镜像](https://artificialintelligenceact.eu/article/43/)，第三方 NGO 镜像，partially_confirmed；EUR-Lex 原文未核对）。MLPerf 明确结果发布后仍可能被修改或撤销，并以 change log 记录后续变更（[MLPerf Inference](https://mlcommons.org/benchmarks/inference-datacenter/)，official_docs，confirmed）。NIST AI RMF 的 GOVERN 1.5 要求对风险管理过程及其结果进行 ongoing monitoring 与 periodic review，并明确复核频率（[NIST AI 100-1](https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.100-1.pdf)，standard，confirmed）。Datasheets 要求旧版本淘汰必须显式通知（[Datasheets](https://arxiv.org/pdf/1803.09010)，preprint，confirmed）。四条来源共同支持「事件触发的新评估」，而不是把旧证据重新打分；但都没有给出 RES-1 的 review 周期或 materiality 判据。

**适用条件与反例。** 拆分与触发器是 `D`；materiality 是判断不是机械条件，需要 owner/审计签署；周期 TTL 没有外部数值支持。反例包括：只做单调 re-grade，遇到实质变更仍只降不升；新标准下自动升级旧报告；把日历过期当唯一触发器；没有 invalidation change log；把污染发现当普通 re-grade。`re_grade` 只能人工，污染/失效标准仍在 R1-8 gap；与 R1-13 的 schema MAJOR、R1-14 的 profile 变更触发器需要同批定义。

**与设计稿的冲突。** §10.6 只有单调不升的 re-grade，没有 re-assessment 触发器；§9.6 没有 invalidation change log；EU AI Act 的触发是新评估、可升可降，不能塞进单调 re-grade。settling experiment 是拿 10 条历史 claim 按四类触发器双人编码 `re_grade`/`re_assessment`，算 kappa；再写最小 re-grade 校验器，验证只能维持/降低、缺字段记 `insufficient`、不能自动升级。

## 3. 与 RES-1 设计稿的对照

下表只列本文覆盖的 10 项决策对应的设计稿位置。所有改动都仍是 owner 决定；本文不改任何 draft 规则，也不把推荐值写成现行要求。

| 设计稿位置 | 现状 | 本文建议的注记或改动 | 是否改 draft 规则 |
|---|---|---|---|
| §3.2、§9.2 | 只有 `caveats[]` | 增加 `defeaters[]` 与撤销动作；C2+ 必填 | 是，需 owner 签 R1-2 |
| §5.6 | VI3 只有「不同 owner + 评审」；VI4 混签名与第三方 | VI3 拆三轴并记录控制面；VI4 拆签名 attestation 与外部审计 | 是，需 owner 签 R1-5 |
| §7.1、§7.2 | 跨 harness 整体标 `G`；`non_comparability` 缺 provider/decoding 等 | 改为「缺 parity/归因协议」；补 release/subset、provider/quantization/decoding、run 方差；加 `comparison_unit` | 是，需 owner 签 R1-9 |
| §7.3、§7.4 | d 表未定 harness 归属；G_min≥3 | 加三条硬约束；G_min 建议 ≥4，与现稿冲突，owner 二选一 | 是，需 owner 签 R1-10 |
| §8.1、§8.3 | `verification_units` 缺 tokens；`cached_tokens` 未拆；`price_version` 无 basis/date；1.2× 待签 | 加 tokens、cache read/write、price_basis/id/observed_at/currency；1.2× 不生效；CPS 不作门禁 | 是，需 owner 签 R1-11/R1-15 |
| §9.1、§9.2、§9.4 | 二元证书；无保留年限；审计包缺 COI/未决问题/留存 | 三档措辞；七年/至 superseded；补五项审计包 | 是，需 owner 签 R1-12 |
| §10.2、§9.6 | 有 SemVer 但无 stable surface/changelog；只有 `expires_at` | 两轨版本；stable surface + changelog；生命周期字段单列 | 是，需 owner 签 R1-13 |
| §10.6 | 只有单调 re-grade | 拆 `re_grade`/`re_assessment`；四类触发器；invalidation change log | 是，需 owner 签 R1-16 |
| §11.1 | 决策表无证据状态列 | 增加「证据状态」列或一行链接到两份证据报告 | 否，仅导航 |
| §11.3 | 用「层/适用 grade」 | 改为非累积字段集 + grade cap + required/omitted + not_full_compliance | 是，需 owner 签 R1-14 |

**重复值处理。** 设计稿已经内联了若干与两份证据报告相同的数字（例如 0/5=45.1%、0/25=11.3%、1.2×、G_min=3）。这些数字的推导以证据报告为家；owner 签署时应把设计稿副本改为链接或注明「推导见证据报告 §x」，避免两处维护。本文不擅自删除设计稿数字，因为那会改 draft 规则值。

**旧证据报告的过窄判断。** 前一份报告 §5.2 把 R1-13 与 R1-16 判为「仓库事实，无外部证据」。本轮证据表明这两个决策仍有结构证据可引（SemVer/NIST/Datasheets；EU AI Act/MLPerf/NIST），但定级仍是 `D`，不是 `A`。本文不修改旧报告正文；两份报告按主题分工：旧报告是统计、verifier、污染、递归与层级的证据底稿，本文是剩余八项加 R1-10/R1-14 新增来源的证据底稿。

## 4. 研究议程

下表把每个决策的「能终结缺口的最小动作」按优先级排开。P0 是当前平台就能做、且会直接改变 owner 判断的；P1 需要工具或外部评审；P2 是研究规模，当前 M2a 不可达。

| 优先级 | 决策 | 最小验证实验 | 产出 | 当前是否可做 |
|---|---|---|---|---|
| P0 | R1-5 | 真实 claim 记录密钥/写权限，第二人尝试无授权改 expected 并记录成败；项目外评审复算一个 claim | 控制面证据与 C3 可达性结论 | 可做，需第二人 |
| P0 | R1-9 | 固定 model/harness/release/budget，只变两套 orchestration，K≥10 配对重复；先做 3 次方差审计 | run-to-run 方差、MDE、是否只能 direction-only | 可做，成本高 |
| P0 | R1-11 | 一条 demo 运行按 list 与 billed 双重重算 USD，拆 cache read/write；算 cost_per_attempt 与 CPS 的 bootstrap CI | 成本记账差异与 CI 宽度 | 可做 |
| P1 | R1-12 | 项目外评审按五项包 dry-run 审计一条 demo claim，记录人工小时与阻塞点 | 审计可达性、成本、缺失条件 | 需外部评审 |
| P1 | R1-2 | 10 条 demo claim 双人编码 caveats 对 caveats+defeaters，算 kappa 与降级数 | defeater 是否可判、是否降通胀 | 可做 |
| P1 | R1-16 | 10 条历史 claim 按四类触发器双人编码 `re_grade`/`re_assessment`，算 kappa | 触发器可判性与 re-grade 校验器需求 | 可做 |
| P1 | R1-13 | 冻结最小 stable surface，写三组 golden-vector，旧报告跑校验器 | 版本规则是否可执行 | 可做 |
| P1 | R1-14 | Lite 模板给 5 名目标用户，测误读率；校验器跑 10 个负例 | 误读率与漏检率 | 可做 |
| P2 | R1-4 | 一个 diagnoser 改动走 D 路径（外部锚 + Grant + rollback），并尝试进 C 链验证被拒；10 个案例双人编码 d 表 | D 路径边界与 d 表 kappa | 部分可做，Grant 未实现 |
| P2 | R1-10 | ≥4 代自改复现，每代同 held-out 配对评估，预注册 r_g/CI/趋势/改进器端点并报 matched budget；20 个 RSI 工作双人编码 d 表 | C4 端点 1/2/3 的首批证据 | 研究规模，M2a 不可达 |

**排序理由。** R1-5、R1-9、R1-11 直接影响「当前能不能报 C2/C3」与「成本结论是否可复算」，所以先做；R1-12 的审计 dry-run 决定对外 C3 是否可达；R1-2、R1-16、R1-13、R1-14 是 schema/工具层，可以并行；R1-4 与 R1-10 是研究规模，不能阻塞 v0.1 的 Lite/Full 实现。所有实验的共同前提是先冻结 `task_set_digest`、harness version、model revision、serving provider/decoding 与 price basis，否则实验之间仍不可比。

## 5. 来源与核验状态

### 5.1 核验方法与统计

本轮共 11 个 agent：5 名研究员、5 名独立核验员、1 名综合员。研究员产出 50 条 findings；核验员重开每个 URL，HTML 直接取原文，PDF 先下载再用 `pdftotext` 抽取正文后逐字比对。结果是 43 条 confirmed、7 条 partially_confirmed、0 条 refuted、0 条 unreachable。7 条 partially_confirmed 分别是：R1-12-05（ISO 42001 认证周期只有预印本转述，页面日期与 arXiv 编号矛盾）、DGM F2（自改范围含 evaluation harnesses，d0 归类不确定）、Gödel Agent F3（source_type 应为 peer_reviewed，ACL 2025 main）、Reflexion F5（NeurIPS 2023 主会，scout 标成 preprint）、Model Cards F2（arXiv v1/v2 日期与九节计数需修正）、ASVS F5（「不认证」句在另一页，URL 与标题不完全匹配）、EU AI Act F9（第三方 NGO 镜像，不是 official_docs）。这些修正已回填到本文的引用与类型标注，未回填到 scout 原始 JSON。

### 5.2 独立性与审计来源

| ID | 来源 | 类型 / 日期 | 核验 |
|---|---|---|---|
| R1-5-01、R1-12-01 | [MLPerf Inference Rules, §2.8 Audit Process 与 §4.1.1/§6.1 Closed division](https://github.com/mlcommons/inference_policies/blob/master/inference_rules.adoc) | official_docs；无版本日期（master 分支，2026-11-13 访问） | confirmed |
| R1-5-02 | [NIST AI 100-1, Artificial Intelligence Risk Management Framework (AI RMF 1.0), MEASURE 1.3](https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.100-1.pdf) | standard；2023-01 | confirmed |
| R1-5-03、R1-5-04、R1-12-02 | [GAO-24-106786 Government Auditing Standards (2024 revision), 3.44](https://www.gao.gov/assets/gao-24-106786.pdf) | standard；2024 | confirmed |
| R1-5-05 | [Artifact Evaluation for Distributed Systems: Current Practices and Beyond（arXiv:2406.13045v1）对 ACM 徽章的重述](https://arxiv.org/html/2406.13045) | preprint；2024-06-18 | confirmed |
| R1-12-03 | [17 CFR §210.2-06 Retention of audit and review records](https://www.law.cornell.edu/cfr/text/17/210.2-06) | regulation；2003-01-30；Cornell LII 转载 | confirmed |
| R1-12-04 | [Regulation (EU) 2024/1689 (AI Act), Article 43](https://artificialintelligenceact.eu/article/43/) | regulation；第三方 NGO 镜像；2024-07-12 | confirmed |
| R1-12-05 | [Bridging AI Risk Frameworks: Reconciling ISO/IEC 42001, the NIST AI Risk Management Framework, and the EU AI Act（arXiv:2608.07515v1）, §4.3](https://arxiv.org/html/2608.07515v1) | preprint；页面标注 2026-07-01（编号 2608 与日期不一致） | partially_confirmed |

### 5.3 可比性与迁移来源

| ID | 来源 | 类型 / 日期 | 核验 |
|---|---|---|---|
| F1 | [Coding Agents Have Converged: Why the SWE-bench Leaderboard Can No Longer Order Its Top Entries, and What to Measure Instead](https://arxiv.org/abs/2609.17394) | preprint；2026-09-15 | confirmed |
| F2 | [The Scaffold Effect in Coding Agents: Harness Choice as a Hidden Variable in Coding-Agent Evaluation](https://arxiv.org/abs/2607.22585) | preprint；2026-06-08 | confirmed |
| F3 | [Agent Evaluation Reliability: More Tasks Won't (Always) Fix An Agent Leaderboard](https://arxiv.org/abs/2610.00651) | preprint；2026-09-30 | confirmed |
| F4 | [Deployment Decision Reliability: A Generalizability-Theory Framework for Sizing Long-Horizon Agent Evaluations](https://arxiv.org/abs/2608.11323) | preprint；2026-08-11 | confirmed |
| F5 | [Benchmarks as Software: Terminal-Bench and the Case for Continuous Benchmarks](https://arxiv.org/abs/2611.08417) | preprint；2026-11-05 | confirmed |
| F6 | [AI Agents That Matter](https://arxiv.org/html/2407.01502v1) | preprint；2024-07-01 | confirmed |
| F7 | [Holistic Agent Leaderboard: The Missing Infrastructure for AI Agent Evaluation](https://arxiv.org/html/2510.11977) | preprint；2025-10-13 | confirmed |
| F8 | [STRATA: Self-Maintaining Structured Experience Graphs for Self-Evolving Language Agents](https://arxiv.org/abs/2610.19386) | preprint；2026-10-14 | confirmed |
| F9 | [EvoAgentBench: Benchmarking Agent Self-Evolution via Ability Transfer](https://arxiv.org/abs/2607.05202) | preprint；2026-07-06 | confirmed |
| F10 | [Non-Determinism of “Deterministic” LLM System Settings in Hosted Environments](https://aclanthology.org/2025.eval4nlp-1.12/) | peer-reviewed workshop；2025-12 | confirmed |

### 5.4 成本与预算来源

| ID | 来源 | 类型 / 日期 | 核验 |
|---|---|---|---|
| F1-ai-agents-that-matter | [AI Agents That Matter](https://arxiv.org/html/2407.01502v1) | preprint；2024-07-01 | confirmed |
| F2-cost-of-pass | [Cost-of-Pass: An Economic Framework for Evaluating Language Models](https://arxiv.org/html/2504.13359v2) | preprint；2025-04-17（v2 2026-02-26） | confirmed |
| F3-token-not-cost | [Token Reduction Is Not Cost Reduction](https://arxiv.org/html/2607.12161v5) | preprint；2026-07-13（v5 2026-08-12） | confirmed |
| F4-rsi-tax | [The RSI Tax: When Recursive Self-Improvement Is Not Worth the Cost](https://arxiv.org/html/2611.13524v1) | preprint；2026-11-10 | confirmed |
| F5-focus | [FinOps Open Cost and Usage Specification (FOCUS) v1.4](https://focus.finops.org/docs/specification/v1-4/columns/cost-and-usage/list-cost/) | standard；v1.4（© 2026） | confirmed |
| F6-cheers-2022 | [Consolidated Health Economic Evaluation Reporting Standards 2022 (CHEERS 2022) statement](https://pmc.ncbi.nlm.nih.gov/articles/PMC8749494/) | standard；2022（BMJ 2022;376:e067975） | confirmed |
| F7-agentic-rag-budget | [Agentic RAG Evaluation: Budget Allocation Across Questions, Trajectories, and Reads](https://arxiv.org/html/2610.05034v1) | preprint；2026-10-04 | confirmed |
| F8-super-moore | [Tiered Super-Moore's Law: Price Evolution, Production Frontiers, and Market Competition in Large Language Model Inference Services](https://arxiv.org/abs/2603.28576) | preprint；2026-03-30 | confirmed |
| F9-rebench | [RE-Bench: Evaluating frontier AI R&D capabilities of language model agents against human experts](https://arxiv.org/abs/2411.15114) | preprint；2024-11-22（v2 2025-05-27） | confirmed |
| F10-presencebench | [PresenceBench: An Exploratory Evaluation of Large Language Model Adaptation to User State](https://arxiv.org/abs/2610.23625v1) | preprint；2026-10-16 | confirmed |

### 5.5 递归度来源

| ID | 来源 | 类型 / 日期 | 核验 |
|---|---|---|---|
| F1 | [Recursive Self-Improvement in AI: From Bounded Self-Refinement to Autonomous Research Loops](https://arxiv.org/abs/2607.07663) | preprint；2026-07-08（v2 2026-09-06） | confirmed |
| F2 | [Darwin Godel Machine: Open-Ended Evolution of Self-Improving Agents](https://arxiv.org/abs/2505.22954) | preprint；2025-05-29（v3 2026-03-12） | partially_confirmed |
| F3 | [Gödel Agent: A Self-Referential Agent Framework for Recursive Self-Improvement](https://arxiv.org/abs/2410.04444) | peer_reviewed；ACL 2025 main；2024-10-06（v4 2025-05-31） | partially_confirmed |
| F4 | [Self-Taught Optimizer (STOP): Recursively Self-Improving Code Generation](https://arxiv.org/abs/2310.02304) | peer_reviewed；COLM 2024；2023-10-03（v3 2024-08-16） | confirmed |
| F5 | [Reflexion: Language Agents with Verbal Reinforcement Learning](https://arxiv.org/abs/2303.11366) | peer_reviewed；NeurIPS 2023；2023-03-20（v4 2023-10-10） | partially_confirmed |
| F6 | [Self-Rewarding Language Models](https://arxiv.org/abs/2401.10020) | peer_reviewed；ICML 2024；2024-01-18（v3 2025-03-28） | confirmed |
| F7 | [Who Verifies the Verifier? Co-Evolving Inspectable Graders with Self-Improving Agents](https://arxiv.org/abs/2610.11464) | preprint；NeurIPS 2026 workshop；2026-10-08 | confirmed |
| F8 | [Auditing the Product, Not the Recursion: The Evaluation Evidence Behind Recursive Self-Improvement Claims](https://arxiv.org/abs/2610.27610) | preprint；2026-10-20 | confirmed |
| F9 | [Which Self-Improvements Should We Trust? Reliable Self-Improvement When Agents Reuse Their Benchmarks](https://arxiv.org/abs/2609.33180) | preprint；2026-09-27（v2 2026-09-29） | confirmed |
| F10 | [Promptbreeder: Self-Referential Self-Improvement Via Prompt Evolution](https://arxiv.org/abs/2309.16797) | preprint；2023-09-28 | confirmed |

### 5.6 证据结构、层级与版本来源

| ID | 来源 | 类型 / 日期 | 核验 |
|---|---|---|---|
| F1-gsn-dialectic-defeater | [Goal Structuring Notation Standard — Changes from Version 2 to Version 3 (SCSC ACWG / GSN_SWG)](https://scsc.uk/file/gc/GSNv2-to-v3_changes-1092.pdf) | standard_org_doc；2021-05-04（v3 变更演示稿） | confirmed |
| F2-model-cards-fields-and-update | [Model Cards for Model Reporting (arXiv:1810.03993v2, FAT* '19)](https://arxiv.org/pdf/1810.03993) | peer_reviewed；2019-01-29（v1 2018-10-05，v2 2019-01-14） | partially_confirmed |
| F3-semver-increments-public-api | [Semantic Versioning 2.0.0](https://semver.org/) | standard；2.0.0（未给发布日期） | confirmed |
| F4-datasheets-maintenance-versioning | [Datasheets for Datasets (arXiv:1803.09010v8)](https://arxiv.org/pdf/1803.09010) | preprint；2021-12-01（v8；原始版本 2018） | confirmed |
| F5-asvs-levels-and-no-certification | [OWASP Application Security Verification Standard 5.0.0 — What is the ASVS](https://raw.githubusercontent.com/OWASP/ASVS/master/5.0/en/0x03-What-is-the-ASVS.md) 与 [Assessment and Certification](https://raw.githubusercontent.com/OWASP/ASVS/master/5.0/en/0x04-Assessment_and_Certification.md) | standard；5.0.0（2025-05-30） | partially_confirmed |
| F6-slsa-cumulative-levels-and-limits | [SLSA Specification v1.2 — Build: Track Basics](https://slsa.dev/spec/v1.2/build-track-basics) | standard；v1.2（Status: Approved） | confirmed |
| F7-mlperf-divisions-and-invalidation | [Benchmark MLPerf Inference: Datacenter / MLCommons V6.1](https://mlcommons.org/benchmarks/inference-datacenter/) | official_docs；V6.1（未给发布日期） | confirmed |
| F8-nist-profiles-not-checklist | [NIST AI 100-1: Artificial Intelligence Risk Management Framework (AI RMF 1.0)](https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.100-1.pdf) | standard；2023-01 | confirmed |
| F9-eu-ai-act-substantial-modification | [Regulation (EU) 2024/1689 — Article 43: Conformity assessment](https://artificialintelligenceact.eu/article/43/) | third_party_mirror；2024-07-12；Article 43 自 2026-08-02 适用 | partially_confirmed |
| F10-slsa-adoption-burden | [Analyzing Challenges in Deployment of the SLSA Framework for Software Supply Chain Security (arXiv:2409.05014v2)](https://arxiv.org/pdf/2409.05014) | preprint；2024-12-05（v2） | confirmed |

### 5.7 不可达来源与二手转述

以下来源在本环境不可达或只有二手转述，因此没有写成 finding，只作为 gap 保留：ISO/IEC 42001 正文（iso.org 与 ISO OBP 返回 403）、ISO/IEC 42006 审计者能力要求、ACM 官方 Artifact Review and Badging 页（403）、EUR-Lex 的 AI Act 原文（HTML/PDF 返回空或重定向）、eCFR 原站（重定向到阻断页）、CMMI maturity levels 与 appraisal 页（404）、IIA Global Internal Audit Standards 详细条款（只取到概览页原则名）、AlphaEvolve 一手来源（只有 DeepMind 官方博客，未写成 finding）。这些缺口意味着：ISO 42001 的 clause 9.2/9.3 与 Annex A 不能逐条引用；ACM reproduced/replicated 的 current 版措辞未核；EU AI Act 的条文编号与措辞未在 EUR-Lex 逐字复核；CMMI 的 maturity level 累积定义与三年 appraisal 规则不能引用；IIA 的报告线与质量评审条款不能引用；AlphaEvolve 的数值不能作为证据。

### 5.8 与旧证据报告的关系

两份报告的分工是：旧报告 [RES-1 决策证据](2026-11-13-res1-decision-evidence.md) 是统计、verifier、污染、递归与采用层级的证据底稿，包含零事件上界、McNemar、TOST、Holm、JVR、sealed、C4 与 Lite/Full/External 的统计论证；本文是剩余八项加 R1-10/R1-14 新增来源的证据底稿，包含独立性、可比性、成本、审计、版本与 re-assessment 的外部结构证据。两份报告合起来覆盖 15/16 项 owner 决策；R1-1 是仓库内部关系，不需要外部证据。两份报告都不构成签署，也不替代 owner 对任何数值的裁决。

## 相关

- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 决策证据（前一份）](2026-11-13-res1-decision-evidence.md)
- [评测标准地形](2026-11-13-eval-standard-landscape.md)
- [RES-0 v0.1 五项决策候选](../plans/2026-11-12-res0-v0.1-decisions.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
