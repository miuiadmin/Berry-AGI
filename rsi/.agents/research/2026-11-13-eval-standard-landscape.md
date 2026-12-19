# 评测标准地形：框架、统计、verifier 与 RSI 治理

Type: survey
Status: current
Updated: 2026-11-13

一句话说明：把框架、统计、verifier 与 RSI 治理四条侦察线合并成一张可执行地形图，回答外部世界已经有什么、哪些只是论文建议、哪些仍是 open gap，以及 ORSI RES-1 的差异化候选应该落在哪里；本文只做地形与约束，不写 RES-1 正文。

## 结论摘要

- 框架族已经收敛出四件可复用件：固定任务与 harness、版本 pin、多指标/分切片报告、污染控制；但它们评的是模型或 Agent 实例，不是一次改动。
- 统计族提供的是「声明语法」，不是又一个分数：构念效度、泛化理论、配对设计、power/MDE、非劣效、anytime-valid、多重比较、缺失与聚类；LLM 评测普遍只用点估计，很少把这些写进协议。
- verifier 族证明仪器本身是薄弱环节：测试是 falsifier 不是证明，弱测试与答案泄漏会系统性抬高分数，judge 有位置、长度与自我偏好偏差，污染不是标签而是流程。
- RSI 族目前只演示了 bounded self-improvement：DGM、HGM、SIFT 在固定 benchmark 上自改代码，RSIHub 把 evaluator 与 split 冻结，RSIGym 的 final 复用开发任务；open-ended RSI 与 C4 没有可复现证据。
- ORSI 的设计位置不在「再做一个 benchmark」，而在 change-centric 的 claim/evidence 层：ChangeCase、claim grade、影响半径/验证预算、verifier-under-test、meta-evaluation、跨 Agent/harness transfer、recursion degree。这些目前都是设计候选，RES-0 是 draft，RES-1 只有 [design draft](../plans/2026-11-13-res1-design.md)，不是已生效标准。2026-09 至 11 已有直接先例（claim-indexed reporting、benchmark 复用误差控制、verifier-under-test 共演化、RSI 成本核算），因此「空白」必须按 §4.5/§4.6 的窄口径读，不能声称这是无人做过的方向。

## 0. 问题与边界

**问题。** ORSI 要设计 RES-1，必须回答三个问题：外部世界已经有哪些可复用的评测框架、统计方法、verifier 审计与 RSI 治理实践；哪些是业界已采用，哪些只是论文建议，哪些仍是 open gap；ORSI 自己的差异化应该落在哪里，才不会退化成又一个模型排行榜。

**边界。** 本文是地形报告与约束清单，不是 RES-1 规格，也不写 RES-1 正文。它不排名模型、不评价具体产品、不做法律意见、不替代系统综述。所有外部事实按 2026-11-13 访问的官方页面、GitHub 仓库与论文摘要记录；没有调用模型、没有使用 API key、没有复跑任何 benchmark。外部数字是原作者报告，不是本报告复现。

**结论先行。** 框架族提供了「怎么跑、怎么报、怎么防污染」的工程件；统计族提供了「怎么让声明有可辩护含义」的语法；verifier 族提供了「仪器也要被评测」的证据；RSI 族提供了「自改进目前只到 bounded refinement」的边界。四族合起来指向一个窄结论：在本次检索范围内，未检索到以「一次改动」为单位、同时约束 claim grade 与措辞的正式标准；但 claim-indexed reporting（arXiv:2610.27610）、benchmark 复用误差控制（arXiv:2609.33180）、verifier-under-test（arXiv:2610.11464）与 RSI 成本核算（arXiv:2611.13524）已覆盖相邻主张，ORSI RES-1 的候选位置因此比初稿窄，见 §4.6。

## 1. 方法与证据分级

### 1.1 四条侦察线

- 框架与报告线：HELM、BIG-bench、MLCommons AILuminate、OpenAI Evals、Inspect AI、lm-evaluation-harness、OpenCompass、AgentBench、GAIA、SWE-bench、Terminal-Bench、BFCL、tau-bench/tau2-bench、AppWorld、OSWorld、WebArena、WorkArena。
- 统计与测量线：构念效度、泛化理论、IRT/CAT、配对设计、power/MDE、置信区间、非劣效/等效、序贯/anytime-valid、多重比较、预注册/multiverse、因果归因、缺失数据、聚类/分层。
- Verifier 与污染线：LLM-as-judge、judge 元评测、自我偏好、oracle 问题、弱测试与答案泄漏、mutation/differential/metamorphic testing、reward hacking/Goodhart、red teaming、污染检测、时间窗、sealed/held-out、数据 provenance。
- RSI 与治理线：DGM、HGM、SIFT、SICA、AlphaEvolve、Absolute Zero、SEAL、R-Zero、RSIHub、RSIGym、EvoAgentBench、RSI 综述、NIST AI RMF、EU AI Act、model cards/datasheets。

### 1.2 证据标签

| 标签 | 含义 | 使用规则 |
|---|---|---|
| `A` | 业界已采用：出现在生产 harness、官方 benchmark、正式标准或监管文本中 | 采用不等于有效；仍要写 caveat 与适用边界 |
| `P` | 论文提出：论文、预印本或经典方法学文献提出，尚未成为评测标准 | 不得写成「业界标准」或「已实现」 |
| `D` | ORSI 设计建议：ORSI 自己的候选设计 | 当前只在 RES-0 draft、研究文档或 demo 中；不是已生效标准 |
| `G` | open gap：没有公认方法、没有可复现证据，或连测量单位都未定义 | 写进 gap，不用推测补齐 |

组合标签（如 `A/P`、`P/A`）表示同一对象有一部分已被采用、另一部分仍是论文建议；不是「已完全采用」。

### 1.3 访问与复现边界

- 外部事实来自官方页面、GitHub 仓库与论文摘要；未复跑 benchmark、未训练、未调用模型、未安装依赖。
- 官方页面会更新：Terminal-Bench 官网在 2026-11-13 展示 4.1，而 ORSI catalog pin 的是 2.1；OSWorld-Verified 明确说改动过 evaluation signals；BFCL 已到 v4。任何跨版本数字都不应并列。
- 本报告不把「官方页面写了」当成「独立验证」，也不把「benchmark 被采用」当成「构念有效」。
- 统计方法引用的是方法学定义与适用条件，不是具体阈值；阈值必须由 RES-1 预注册并由 owner 签署。

## 2. 地形矩阵

### 2.1 框架与报告族

| 名称 | 状态 | 解决什么 | 强项 | 弱点 | ORSI 可借 | ORSI 应拒绝 | 来源 URL |
|---|---|---|---|---|---|---|---|
| HELM | A | 用统一场景与指标做整体评测，补覆盖矩阵 | 42 场景、30 模型、7 指标；覆盖 17.9% 到 96.0%；多指标并列 | 分类仍有缺口；并非每个场景都有全部指标；静态 benchmark 有污染风险；算力重 | 多指标报告、场景分类、覆盖矩阵 | 单一 holistic 总分；把覆盖率高当成构念有效 | https://arxiv.org/abs/2211.09110 |
| BIG-bench | A（已归档） | 200 多个任务的集合，JSON 与程序化任务，canary 防泄漏 | 204 任务、450 作者、132 机构；canary；程序化多轮任务 | 2026-04-17 归档；任务效度参差；canary 不是污染证明；无统一 verifier | canary、任务元数据、程序化任务 | 把任务数当能力；把 canary 当清洁证明 | https://github.com/google/BIG-bench ；https://arxiv.org/abs/2206.04615 |
| MLCommons AILuminate | A | 共识治理的风险与安全 benchmark；official 与 practice 分层；保密题 | 80 多个组织共识；共享 rulebook；保密题；不用 LLM judge；IRT 更新题目 | 单轮、英文为主；不是认证或审计；多个领域仍在开发 | official/practice 区分、保密题、共识治理、IRT | 把 benchmark 当认证；用 LLM judge 单独判分；把当前范围当全覆盖 | https://mlcommons.org/ailuminate/ ；https://arxiv.org/abs/2404.12241 |
| OpenAI Evals | A | registry 加 YAML/JSON 定义 eval | 低代码 basic 与 model-graded；公开与私有 eval；模板 | 不收 custom code；无统一 schema；依赖 API key 与成本；不是 benchmark 标准 | eval registry、YAML 任务定义、公开与私有分层 | 把 registry 存在当有效性；复用未版本化 eval | https://github.com/openai/evals |
| Inspect AI | A | 代码定义 eval：dataset、solver、scorer、sandbox | 沙箱、日志与 transcript、provider 无关、200 多个 eval | 未明确复现保证；需 API key 与 sandbox 配置；任务版本需自管 | task/solver/scorer/sandbox 分解；transcript 日志；sandbox 一等公民 | 把日志当 attestation；无版本复用任务 | https://inspect.aisi.org.uk/ ；https://github.com/UKGovernmentBEIS/inspect_ai |
| lm-evaluation-harness | A | 统一 few-shot 评测 60 多个 benchmark | 配置化 task、Jinja2 prompt、多输出类型、公开 prompt | 后端 parity 不保证；不支持多节点；缓存 rank 相关；跨论文比较被劝阻 | 配置化 task、prompt 版本、parity caveat | 无 parity 的跨后端比较；prompt 改动不版本化 | https://github.com/EleutherAI/lm-evaluation-harness |
| OpenCompass | A | 端到端平台：100 多个数据集、模型后端、leaderboard | 覆盖广、分布式、judge 与 cascade、CompassRank | 依赖冲突；未讨论污染与效度；leaderboard 方法不透明；pyext 限制 | 数据集与模型适配层、cascade evaluator、配置化运行 | 把 leaderboard 排名当能力；未校准 judge cascade | https://github.com/open-compass/opencompass |
| AgentBench | A | 多环境 Agent 评测 | 8 环境、多轮、Dev/Test split | 指标异构；资源重；未讨论污染；repo 已转向 FC 变体 | 环境适配器、多轮 trace、dev/test | 把异构环境分数汇成一个数；忽略环境版本 | https://github.com/THUDM/AgentBench |
| GAIA | A | 真实世界通用助手题；私藏答案 | 466 题、300 答案私有、三级难度；人类 92% 对 GPT-4 15% | 私藏答案是访问控制不是污染证明；gated；exact answer 评分；题目会老化 | 私藏答案、人类基线、难度分层 | 把 held-out 标签当 sealed 证明；把 exact match 当构念效度 | https://arxiv.org/abs/2311.12983 ；https://huggingface.co/datasets/gaia-benchmark/GAIA |
| SWE-bench | A | 真实 GitHub issue 到 patch，测试判定 | 2,294 题、12 repo、Lite 与 Verified 子集；确定性测试 | 弱测试与答案泄漏；公开污染；Docker 成本；测试补丁覆盖有限 | task card（base commit 与 test patch）、回归测试、Verified 质量过滤 | tests pass 当正确性证明；公开 benchmark 当 sealed；无泄漏审计的原始分 | https://www.swebench.com/ ；https://arxiv.org/abs/2310.06770 ；https://arxiv.org/abs/2410.06992 |
| Terminal-Bench | A | 终端 Agent 容器任务；resolution rate 加 cost/tokens | 容器化、test script、oracle 5 次验证、成本报告 | 版本漂移（官网 4.1 对 catalog 2.1）；公开；无 sealed；oracle 可能环境性 flake | 容器与 test script、oracle、成本与 token 报告、release pin | 跨 release 比较；公开题当 sealed；oracle flake 当模型失败 | https://www.tbench.ai/ ；https://github.com/harbor-framework/terminal-bench |
| BFCL | A | 函数与工具调用准确率 | AST 与 executable、9 个切片、多语言与 REST/SQL、relevance no-call | 类别会变；AST 严格；REST/SQL 不全；公开；checker 子集 | tool-call verifier、AST 与 executable 双轨、类别报告、no-call | BFCL 分当 Agent 能力；derived matcher 当官方 checker；无权重平均 | https://gorilla.cs.berkeley.edu/leaderboard.html ；https://gorilla.cs.berkeley.edu/blogs/8_berkeley_function_calling_leaderboard.html |
| tau-bench / tau2-bench | A | 动态用户对话加工具与政策；DB 状态判定 | 用户模拟器、DB goal、pass^k 可靠性、域政策 | 模拟器依赖；2.0 与 1.x 不可比；pass^k 需多 trial；语音配置复杂 | pass^k、用户模拟、DB 状态验证、域政策 | 单次 pass@1 当可靠性；跨版本比较；模拟器当真实用户 | https://arxiv.org/abs/2406.12045 ；https://github.com/sierra-research/tau2-bench |
| AppWorld | A | 模拟 App 生态；状态测试加 collateral damage | 9 app、457 API、约 100 人；state-based tests；加密 bundle；train/dev/test | test 不是完全 sealed；代码执行非 foolproof；bundle 访问复杂 | collateral damage、state-based、encrypted bundle、split 纪律 | 加密当完全隔离；test instruction 可见当 sealed；忽略 collateral damage | https://github.com/StonyBrookNLP/appworld |
| OSWorld | A | 真实桌面 VM Agent 任务；执行式评估 | 真实 OS、状态检查、多域、人工 verification | VM 与 OAuth 脆弱；Verified 改过 signals；macOS 无 KVM；成本高 | VM 执行、人工 verification、environment fingerprint | 跨版本比较；未验证环境；把人工 verification 当可扩展 | https://github.com/xlang-ai/OSWorld |
| WebArena | A | 自托管 Web Agent 环境 | 812 例、6 站点、accessibility tree、可重置 | 部署与重置重；评分细节不透明（fuzzy match）；公开 gold；站点漂移 | 自托管环境、reset 纪律、per-example config | 公开 gold 当 held-out；未校准 fuzzy match；忽略站点漂移 | https://github.com/web-arena-x/webarena |
| WorkArena | A | ServiceNow 知识工作任务 | 19,912 实例、33 atomic、WorkArena++ 682 compositional、validate() | ServiceNow 依赖；gated；未讨论污染 | validate() 状态检查、compositional 任务、gated 实例 | 厂商平台当中立 benchmark；gated 当 sealed | https://github.com/ServiceNow/WorkArena |

### 2.2 统计与测量族

| 名称 | 状态 | 解决什么 | 强项 | 弱点 | ORSI 可借 | ORSI 应拒绝 | 来源 URL |
|---|---|---|---|---|---|---|---|
| 构念效度（Cronbach & Meehl；Messick） | P | 分数是否真的指向构念；用 nomological network 约束解释 | 迫使先定义构念与理论关系；区分测量与构念；强调具体推断而非整个测试 | 无单一系数；理论负载；难以操作化 | 先写构念定义、nomological network、有效性论证，再选指标 | 把 benchmark 分当能力；用单一系数当效度 | https://psychclassics.yorku.ca/Cronbach/construct.htm ；https://en.wikipedia.org/wiki/Construct_validity |
| 泛化理论（G/D study） | P | 把分数方差分解为测量对象与 facet（任务、评分者、场合） | 同时处理多误差源；可预测替代设计下的可靠性 | 需要 crossed 或 random 设计；方差分量需要足够单元；不是因果模型 | 把 task、family、occasion、judge 当 facet，报 variance components | 单 Cronbach α 当可靠性；忽略 task family facet | https://en.wikipedia.org/wiki/Generalizability_theory |
| IRT 与 CAT | A/P | 用 item 难度与区分度建模；自适应选题 | 精度随 trait level 变；item 参数较样本无关；MLCommons 用 IRT 更新题 | 单维与 local independence 假设；题池校准；自适应 exposure 与污染 | item 难度校准、自适应抽样加 exposure ledger、按 trait level 报精度 | IRT 分当能力；自适应复用不记 exposure | https://en.wikipedia.org/wiki/Item_response_theory ；https://mlcommons.org/ailuminate/ |
| 配对设计加 paired bootstrap | A/P | 同一任务上比较 baseline 与 candidate，估计 paired delta 与 CI | 控制任务难度；效率高；保留配对结构 | 任务样本不是总体；bootstrap 需 exchangeability；任务相关 | 逐任务 paired outcome、paired bootstrap、discordant 计数 | 独立组比较；非配对 bootstrap；把 CI 当确定性 | https://en.wikipedia.org/wiki/Bootstrapping_(statistics) ；https://arxiv.org/abs/2411.00640 |
| power 与 MDE | P | 事前算样本量与最小可检测效应 | 防止 underpowered gate；暴露「不显著等于无效应」谬误 | 需要效应量与方差假设；observed power 有争议 | 预注册 MDE 与 power；报告 gate 能否检测声称效应 | post-hoc power；把不显著当无差异 | https://en.wikipedia.org/wiki/Power_(statistics) |
| 非劣效与等效（TOST） | P | 正向证明差异在 margin 内；回归闸门 | 反转举证责任；margin 必须预设 | margin 选择是实质判断；assay sensitivity；不显著不等于等效 | anchor 非回归用非劣效声明；预注册 margin | 用不显著证明无回归；任意 margin | https://www.govinfo.gov/content/pkg/FR-2016-11-08/html/2016-26931.htm ；https://en.wikipedia.org/wiki/Equivalence_test |
| 序贯与 anytime-valid（e-value、confidence sequence） | P | 允许任意停止与连续监控仍保持推断有效 | 在 adaptive sampling 下有效；可随时停 | 区间更宽；需要 martingale 或 betting 设计；不熟悉 | 自适应或序贯评测用 e-process 与 CS；记录 stopping rule | 反复 peek 用固定样本 p；best-of-k 当单次检验 | https://arxiv.org/abs/2210.01948 |
| 多重比较（Holm 与 BH） | A/P | 控制 FWER 或 FDR | Holm 强 FWER；BH 更有 power；规则清楚 | BH 依赖假设；FWER 保守；family 定义是选择 | 预注册 family；报 raw 与 adjusted p；确认性用 Holm，探索性用 BH | 挑最好 task；多切片不校正；事后定义 family | https://en.wikipedia.org/wiki/Holm%E2%80%93Bonferroni_method ；https://en.wikipedia.org/wiki/False_discovery_rate |
| 预注册、multiverse 与 specification curve | P | 约束 researcher degrees of freedom；展示结果对分析选择的稳健性 | 区分 confirmatory 与 exploratory；暴露脆弱性 | 计划可能太模糊；偏离常不披露；multiverse 也可被选择 | 预注册假设、split、metric、stopping；对 metric 选择做 spec curve | 预注册当证明；单一 specification 当真相 | https://en.wikipedia.org/wiki/Preregistration_(science) ；https://en.wikipedia.org/wiki/Multiverse_analysis |
| 因果归因与混杂 | P | 判断改动是否导致结果；识别 confounder | randomization 与 potential outcomes；敏感性分析 | 不能随机化所有；未测混杂；单实例改动 | 单变量改动、control arm、deviations、negative controls | pre/post 无对照；把多因素改动归给一个因素 | https://en.wikipedia.org/wiki/Causal_inference |
| 缺失数据（MCAR/MAR/MNAR） | A/P | 区分缺失机制；避免 missing 等于 0 | 多重插补与 FIML；敏感性分析 | MAR 不可验证；MNAR 需假设 | missing 与 UNSCORED 跟失败分离；报 missingness；敏感性 | missing 记 0；静默丢弃失败 | https://en.wikipedia.org/wiki/Missing_data |
| 聚类与分层（task family、repo） | P | 处理任务族内相关；ICC 降低有效样本量 | cluster-robust 与 hierarchical 模型；族级报告 | 族数少；ICC 不确定；设计效应 | task family 当 cluster；族级与汇总并报；不把 task 当 i.i.d. | 把所有 task 当独立；忽略 repo 与 family 相关 | https://en.wikipedia.org/wiki/Cluster_randomised_trial |

### 2.3 Verifier 与污染族

| 名称 | 状态 | 解决什么 | 强项 | 弱点 | ORSI 可借 | ORSI 应拒绝 | 来源 URL |
|---|---|---|---|---|---|---|---|
| LLM-as-judge（MT-Bench） | A/P | 用 LLM 打偏好或评分 | 与人类偏好 80% 以上一致；可扩展 | 位置、长度、自我增强偏差；推理有限；非确定 | 只作辅助；记录 provider、model、prompt、temperature；做校准 | judge 单独 PASS/FAIL；单 judge 无校准 | https://arxiv.org/abs/2306.05685 ；https://arxiv.org/abs/2411.15594 |
| Judge 元评测（JudgeBench） | P | 评 judge 在事实与逻辑正确性上的判别力 | 难例、correctness-focused、覆盖多种 judge | 强系统接近 chance；GPT-4o 也只略高 | judge gold set、correctness 对照、above-chance 不算可靠 | 用偏好 judge 当 correctness judge；把略高于 chance 当可靠 | https://arxiv.org/abs/2410.12784 |
| 自我偏好（self-preference） | P | 评 judge 是否偏好自己的输出 | 证明自识别与自偏好的因果链 | 同模型 judge 有系统偏差；跨模型比较失真 | 候选与 judge 不同源；记录 same_source | 同模型 judge 评自己；不报 same_source | https://arxiv.org/abs/2404.13076 |
| Oracle 问题 | A/P | 判定观察行为是否正确；说明测试只是 falsifier | 分类 specified、derived、implicit、human oracle；解释为何 pass 不是 proof | 规格不完整；隐式 oracle 依赖假设；环境敏感 | 负例控制、property 与 metamorphic、人工 oracle 分层 | tests pass 当正确性；无负例的 oracle | https://en.wikipedia.org/wiki/Oracle_problem |
| 弱测试与答案泄漏审计（SWE-bench+） | P | 审计 passed patch 是否因弱测试或泄漏而通过 | 32.67% 泄漏、31.08% 弱测试、12.47% 到 3.97%；94% 题早于 cutoff | 只审计一个 benchmark；依赖人工与规则 | 泄漏审计、弱测试审计、clean subset、cutoff 记录 | 无审计的 raw pass rate；公开 benchmark 当 sealed | https://arxiv.org/abs/2410.06992 |
| Mutation testing | A/P | 用 mutants 测测试套件判别力 | 能发现弱断言；mutation score 可操作 | equivalent mutants；subsumed；成本高；只反映选定算子 | mutation score 作诊断信号；adversarial mutants | mutation score 当 oracle 强度；忽略 equivalent mutants | https://en.wikipedia.org/wiki/Mutation_testing |
| Differential testing | A/P | 同输入比较多个实现，差异当 bug 信号 | 抓 semantic 与 logic bugs；不需完整 oracle | 需要 reference；共享 bug 看不见；path explosion | 与 reference 或独立实现差分；记录 reference | 差分差异当必然错误；无 reference 的差分 | https://en.wikipedia.org/wiki/Differential_testing |
| Metamorphic testing | A/P | 用 metamorphic relations 检查输出一致性 | 无 oracle 时可用；可生成 follow-up tests | MR 必要不充分；MR 需验证；覆盖有限 | MR 作为辅助 verifier；预注册 MR | MR pass 当正确；未验证 MR | https://en.wikipedia.org/wiki/Metamorphic_testing |
| Reward hacking 与 Goodhart | A/P | 代理指标被优化后偏离目标 | 解释 specification gaming；有大量案例 | 理论上难以完全避免；需要对抗测试 | adversarial reward、trip wire、reward 审计 | reward 单独当目标；无对抗测试的接受 | https://en.wikipedia.org/wiki/Goodhart%27s_law ；https://en.wikipedia.org/wiki/Reward_hacking ；https://arxiv.org/abs/1606.06565 |
| Red teaming | A/P | 自动或人工生成攻击性输入找 harm | 可规模化发现失败；覆盖长对话 | 分类器依赖；不完整；成本 | 作为 adversarial suite 的一部分；记录覆盖 | red team 当完整覆盖；只靠分类器判 harm | https://arxiv.org/abs/2202.03286 |
| 基准污染（survey） | P | 定义 BDC；总结检测与缓解 | 明确污染会高估能力 | 检测方法多样；无单一证明 | 污染报告、provenance、fresh benchmark | no n-gram overlap 等于 clean；一次性审计 | https://arxiv.org/abs/2406.04244 |
| 改写与翻译污染 | P | 展示 paraphrase 与 translation 可绕过 n-gram | 8% 到 18% HumanEval overlap；13B 可过拟合到 GPT-4 级 | 检测需 LLM 与人工；仍非证明 | 语义级去污染、fresh one-time exam | exact 或 n-gram 当充分；静态题池 | https://arxiv.org/abs/2311.04850 |
| 时间窗 benchmark（LiveCodeBench） | A/P | 用发布日期切分降低污染 | 400 题、2023-05 到 2024-05；覆盖 self-repair 与 execution | 时间窗不是完美 seal；题量有限；跨 release 不可比 | 时间切分、release pin、按窗口报告 | 时间窗当永久 sealed；跨 release 比较 | https://arxiv.org/abs/2403.07974 |
| Sealed、held-out 与 provenance | P/A | 用私有答案、加密 bundle、访问控制保护测试 | AppWorld 加密 bundle、GAIA 私藏答案、RSIHub sealed split；datasheets 记录来源 | 多数是 convention 或加密，不是隔离证明；无 access log；内部人可读 | sealed 访问流程、exposure ledger、datasheet、加密与隔离 receipt | 加密当隔离；sealed 标签无 access log；datasheet 当验证 | https://github.com/StonyBrookNLP/appworld ；https://huggingface.co/datasets/gaia-benchmark/GAIA ；https://github.com/simple-agent-lab/RSIHub ；https://arxiv.org/abs/1803.09010 |

### 2.4 RSI 与治理族

| 名称 | 状态 | 解决什么 | 强项 | 弱点 | ORSI 可借 | ORSI 应拒绝 | 来源 URL |
|---|---|---|---|---|---|---|---|
| Darwin Gödel Machine（DGM） | P | 自改代码并维护候选 archive，开放式搜索 | SWE-bench 20 到 50、Polyglot 14.2 到 30.7；sandbox 与人工 oversight | 无 split 细节；无匹配预算；benchmark 固定；安全边界有限 | archive 与 tree search、empirical validation、sandbox | benchmark 增益当 RSI 证明；无预算比较 | https://arxiv.org/abs/2505.22954 |
| Huxley-Gödel Machine（HGM） | P | 用后代表现估计 CMP，指导 tree search | SWE-bench Verified 与 Polyglot；更少 CPU 小时；跨数据集与 LLM 转移 | CMP 是估计不是真值；依赖假设；预算细节缺 | CMP 与 metaproductivity、成本感知搜索、transfer 记录 | CMP 估计当真值；跨模型转移当 i.i.d. | https://arxiv.org/abs/2510.21614 |
| SIFT | P | 用 LLM judge pairwise 加 Bradley-Terry 排序候选，减少昂贵评测 | 全量 Polyglot；CPU、wall、API 成本低 | judge 排序不是 verifier；无正式 acceptance threshold；细节缺 | judge 只做 search 信号；昂贵评测留给 promising nodes；成本报告 | judge 排序当 verifier；无 matched budget 的成本声明 | https://arxiv.org/abs/2609.19526 |
| SICA | P | 自改代码的 coding agent | SWE-bench Verified 17 到 53；LiveCodeBench 与合成 agent benchmark | 单次增益；无稳定与保留测量；细节缺 | 自改代码、reflection、跨 benchmark 报告 | 单次增益当稳定改进；自报 benchmark 当独立证据 | https://arxiv.org/abs/2504.15228 |
| AlphaEvolve | P/A | 进化式算法发现，自动 metrics 验证 | Borg 0.7%、TPU Verilog、23% kernel、48 次乘法、50 个开放问题 | 领域特定；无统一 RSI 协议；自动验证只覆盖可量化问题 | 自动 evaluator、evolutionary archive、verified domains | 领域增益当通用 RSI；自动验证当完整效度 | https://deepmind.google/discover/blog/alphaevolve-a-gemini-powered-coding-agent-for-designing-advanced-algorithms/ |
| Absolute Zero | P | 自生成任务加代码执行器 reward，无外部数据 | 编码与数学 SOTA；统一 verifiable reward | 自生成课程有偏；executor 覆盖有限；无 held-out 细节 | 自生成任务、code executor、verifiable reward | 自生成任务当无偏课程；executor 当完整 verifier | https://arxiv.org/abs/2505.03335 |
| SEAL | P | 模型生成 self-edit，RL reward 用更新后模型的下游表现 | 知识注入与 few-shot 泛化；自编辑持久化 | reward 是下游表现，可能 hack；无大规模 held-out | self-edit、RL loop、downstream reward | self-edit reward 当能力；无 held-out 的泛化声明 | https://arxiv.org/abs/2506.10943 |
| R-Zero | P | Challenger 与 Solver 共演化，自生成课程 | 无需人工任务与标签；math 加 6.49、general 加 7.54 | 未描述独立 verifier；共演化可能自洽；无 held-out 细节 | challenger/solver、难度前沿、自生成课程 | 共演化增益当 RSI；无外部 verifier 的接受 | https://arxiv.org/abs/2508.05004 |
| RSIHub | P/A | 受控 agent 自改进 harness：train/gate/sealed、冻结 evaluator、diff 检查 | split 50/19/20 与 50/20/27；evaluator 冻结；archive 与 Git lineage | sealed 是 convention，无 threat model；单一 harness；recipe 有限 | train/gate/sealed、frozen evaluator、diff 检查、archive | sealed 当隔离；framework-owned evaluator 当独立；单 recipe 当通用 | https://github.com/simple-agent-lab/RSIHub |
| RSIGym | P | 预算化 RSI 研究环境；五域 RSI-Index | 五域、500 美元 budget、avg@3、平台服务 | final 复用开发任务；一次 run 每 config；CC BY-NC；服务端 evaluator | RSI-Index、预算化、五域、授权 | dev 任务复用当 held-out；RSI-Index 当能力；NC 许可商用 | https://github.com/evolvent-ai/RSIGym |
| EvoAgentBench | P | 跨域 Agent 自演化与能力迁移 benchmark | 四域、OpenClaw 与 Nanobot、longitudinal growth、transfer efficiency | 页面缺细节；LLM judge 依赖；test 隔离未证 | transfer 设计、growth curve、error avoidance、skill-hit | 四域等权当构念；自演化曲线无对照；transfer 当 i.i.d. | https://github.com/EverMind-AI/EvoAgentBench |
| RSI 综述（2026） | P | 组织 1,250 篇 RSI 论文；按改进对象与 loop closure 分类 | 区分 bounded refinement 与 open-ended RSI；指出 verification hierarchy 与 governance gap | 综述不是实验；分类依赖作者；治理测量仍是空白 | bounded 与 open-ended、verification hierarchy、governance-grade measurement | 综述分类当证据；bounded refinement 当 open-ended RSI | https://arxiv.org/abs/2607.07663 ；https://arxiv.org/abs/2607.13104 |
| NIST AI RMF 与 GenAI Profile | A | 风险管理框架：Govern、Map、Measure、Manage；GenAI 风险与行动 | 自愿框架、跨行业；AI 600-1 列 12 类风险；含 pre-deployment testing | 不是评测协议；不认证；高风险测量科学仍不成熟 | 风险分类、measure 与 manage、pre-deployment testing、文档 | RMF 当认证；风险管理当能力评分 | https://www.nist.gov/itl/ai-risk-management-framework ；https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.600-1.pdf |
| EU AI Act | A | 风险分级监管；高风险系统强制要求 | 风险基础、全生命周期、文档、日志、人工监督、稳健性 | recitals 与 operative articles 分离；合规不等于能力；实施指南仍在演进 | 风险分级、文档与日志、human oversight、post-market monitoring | 合规当评测；文档当复现 | https://eur-lex.europa.eu/eli/reg/2024/1689/oj |
| Model Cards 与 Datasheets | A/P | 标准化模型与数据文档 | 记录预期用途、分组表现、数据来源、组成、采集、用途 | 提案不是认证；静态文档会过时；不证明效度 | 模型卡、datasheet、provenance、分组报告 | 文档当验证；静态卡当现行真相 | https://arxiv.org/abs/1810.03993 ；https://arxiv.org/abs/1803.09010 |

### 2.5 证据分级与 assurance case：本次未系统检索

GRADE（临床指南的证据质量分级与推荐强度）、GSN（Goal Structuring Notation）、UL 4600（自主产品安全论证）、ISO 26262（汽车功能安全）都处理「证据等级 + 论证结构 + 声明不得超出证据」。本报告没有系统检索这些传统，没有把它们列入矩阵，也没有逐条核对它们的适用范围；因此本报告不能声称这些传统中不存在 per-change + grade cap 的结构。这是检索边界（`G`），不是已证明的空白；RES-1 若要引用这些传统，必须另做一次定向检索并回原刊/标准。

## 3. RES-1 设计约束（12 条）

### 3.1 构念先于指标

先写清楚要测的构念与 nomological network，再选指标；指标是构念的证据，不是构念本身。依据是 Cronbach 与 Meehl 的构念效度、Messick 的统一效度观，但在 LLM 评测里普遍缺失，因此这是「论文提出加 open gap」。反例是用 MMLU 涨 2 点声称「Agent 更会推理」，或用 SWE-bench pass rate 声称「软件工程能力提升」。RES-1 应禁止把任何单一 benchmark 分直接映射为「能力」「智能」「RSI」；claim 必须带 construct_id、operationalization、known confounders 与 falsifier。

### 3.2 claim 先于分数

先声明「这次改动允许说什么级别的话」，再跑分；分数只支持 claim，不自动产生 claim。依据是 RES-0 的 C0-C4（ORSI 设计），外部最近邻是 MLCommons 的 official 与 practice 分层，但跨框架的 claim grade 标准不存在。反例是跑完一个 suite 涨分就写「改进成立」，把 C1 写成 C2，或把 demo 的 C3 写成生产 C3。RES-1 应禁止单一总分、分数到结论的自动升级、以及没有 claim scope 的报告；grade 只能降不能升，除非补证据。

### 3.3 配对与预算

baseline 与 candidate 在同一任务上配对；预算必须预注册并按任务族归一；成本是约束不是分数。依据是配对设计与 paired bootstrap、power 与 MDE、Terminal-Bench 与 BFCL 的成本报告，以及 RES-0 的 BudgetContract 决策候选。反例是两臂跑不同任务集、候选多跑几次取最好、把 token 与 wall 与 USD 混成一个效率分、或不同 price version 直接比。RES-1 应禁止非配对比较、best-of-K 对单次、missing 或 unknown usage 记 0、以及预算不匹配的 C2；最小字段应包含 budget_id、K、max_turns、max_tool_calls、token、wall、USD、model_revision、price_version、match_status 与 deviations。

### 3.4 verifier 是对象

verifier 与 judge 不是背景设施，而是被评测的仪器；要报 oracle 强度、负例控制、判别力、隔离与可见性与 network receipt、以及 judge 校准。依据是 oracle 问题、SWE-bench+ 的弱测试与泄漏审计、mutation/differential/metamorphic testing、MT-Bench、JudgeBench 与自我偏好研究，以及 ORSI 的 VerifierQualityReport 研究。反例是只看 pass rate 不看 false accept 与 false reject、用同一模型当 judge、把 hidden test 当隔离证明。RES-1 应禁止没有负例控制的 verifier 产生 PASS 或 FAIL、judge 单独产生 PASS 或 FAIL、以及 verifier 与 candidate 同源却不报 same_source。

### 3.5 污染是可验证流程

污染不是一个标签，而是可审计的流程：provenance、canary、时间窗、保密题、sealed 访问、exposure ledger、泄漏审计。依据是 BIG-bench 的 canary、MLCommons 的保密题、LiveCodeBench 的时间窗、SWE-bench+ 的泄漏审计、改写污染研究，以及 GAIA、AppWorld、RSIHub 的 sealed 实践。反例是写 `contamination_status=clean` 但没有 probe、用 n-gram 零命中当清洁、或把公开 benchmark 标 sealed。RES-1 应禁止把 `clean` 作为无证据状态、一次性审计、sealed 标签无 access log、以及污染状态与 claim grade 脱钩；最小字段应包含 provenance_class、contamination_status、exposure_status、gold_visibility、probe set 与 sealed access log。

### 3.6 转移不是 i.i.d.

跨任务族、跨 Agent、跨 harness 的转移是有结构的图，不是从同一分布抽样的独立样本；要报 transfer edge、non-transfer 与 negative transfer。依据是 EvoAgentBench 的四域与 transfer 设计、HGM 的跨数据集与跨 LLM 转移、AgentBench 的多环境、OSWorld 与 WebArena 的 harness 差异，但公认的 transfer 协议仍是 open gap。反例是把四个域平均当「泛化」、把同一 harness 的模型替换当 cross-agent、或忽略 harness 版本。RES-1 应禁止把 transfer split 当 i.i.d. 样本、跨 harness 直接比较、以及只报正转移；最小字段应包含 task_family_graph、agent 与 harness matrix、matched budget、negative transfer 与 cost per edge。

### 3.7 递归要分级

d0 只改任务资产，evaluator 与 Gate 固定；d1 改产生或选择改动的机制，evaluator 固定；d2 改 verifier、eval contract 或 Gate policy；d2 需要外部锚与人类授权。依据是 DGM、HGM、SIFT 的自改代码、RSIHub 的冻结 evaluator 与 split、RSI 综述对 bounded 与 open-ended 的区分，以及 ORSI 递归之桥研究；d1 的边界仍是 open gap。反例是改 diagnoser prompt 仍标 d0、改 verifier 也标 d0、或把 d 当能力分。RES-1 应禁止没有 `recursion_degree` 的自改进 claim、d1 无外部锚、d2 进入普通评测、以及把 d 当分数。

### 3.8 报告要可审计

报告要能复算：pinned task 与 harness 与 model、budget、split、verifier、judge、provenance、missing、deviations、claim grade、decision、evidence refs。依据是 NIST 与 EU 的文档与日志要求、Inspect 的 transcript、RSIHub 的 archive 与 contract、HELM 的多指标报告；claim certificate 与 evidence ledger 仍是 ORSI 设计建议。反例是只给一个分数和一张图、没有 model revision 与 tokenizer 与 price version、或没有 missing 与 UNSCORED。RES-1 应禁止不可复算的报告、没有 provenance 的分数、以及没有 claim 与 decision 的报告；最小字段应包含 report schema、measurement_id、run_id、provenance、report_sha256、claim certificate 与 repro bundle。

### 3.9 缺失不是失败

measurement_failure、UNSCORED、NOT_RUN 与 candidate fail 必须分开；missing 不记 0；分母要写清楚。依据是缺失数据理论、RES-0 与 `--stats` 的既有实现，以及多数 leaderboard 的不透明现状。反例是 infra timeout 记 reward 0、parser crash 记 fail、missing 从分母消失。RES-1 应禁止 missing 记 0、把 NOT_RUN 排成 C0、以及不报分母；最小字段应包含 n、missing、UNSCORED、measurement_failure、unaccounted_missing 与 denominator。

### 3.10 先证伪再累计

先设计能推翻 claim 的测试与负例，再谈累计增益；negative controls、adversarial cases、anchor regression 是必填。依据是 oracle 问题、mutation 与 differential 与 metamorphic testing、SWE-bench+ 的弱测试审计，以及 RES-0 的 anchor 与回归门。反例是只报成功案例、没有 nop 或 oracle 对照、或没有 anchor。RES-1 应禁止无负例的 verifier、无 anchor 的 C2、以及只报正结果的报告；最小字段应包含 negative_control_set、oracle 与 nop receipt、anchor regression、falsifier 与 adversarial suite。

### 3.11 元评测

评评测本身：task set 是否覆盖构念、verifier 是否有判别力、judge 是否校准、harness 是否复现、report 是否可审计。依据是 JudgeBench 的 judge 元评测、MLCommons 的共识与 IRT，以及 ORSI 的候选设计；eval standard 的 meta-evaluation 标准仍是 open gap。反例是只评模型不评 eval、用同一套题证明题好、或把 audit 字段自洽当真实。RES-1 应禁止没有 meta-eval 的 eval 标准、把 `--audit-report` 当外部审计、以及把 judge 当 ground truth；最小字段应包含 meta_eval_plan、task_validity_evidence、verifier_quality_report、judge_calibration、harness_parity 与 audit_independence。

### 3.12 影响半径不得超过验证预算

改动的影响半径（R0 到 R3）决定最低验证；半径高于预算时拒绝进入评测，而不是事后解释。依据是递归之桥研究的 verifiability budget、NIST 与 EU 的风险分级、以及 RES-0 draft；预算单位如何校准仍是 open gap。反例是改 harness 只跑一个任务、改 verifier 只用自测、或 R3 改动走普通 Gate。RES-1 应禁止半径大于预算的评测、R3 无人类授权、以及把预算当形式字段；最小字段应包含 impact_radius、verification_budget、budget_match、R3 拒绝或授权、以及 GatePre。

## 4. 共识、论文建议与 open gap

### 4.1 业界已采用

以下条目至少在一个主流框架、官方 benchmark 或正式标准中落地，不等于全行业统一；每条都仍有 caveat。

- 固定任务、harness 与版本，并报告版本：HELM 的标准化场景、lm-evaluation-harness 的配置化 task、Terminal-Bench 的 release pin、OSWorld-Verified 的版本说明。
- 多指标与分切片报告，而不是单一总分：HELM 的 7 个指标、BFCL 的 9 个切片、MLCommons 的 12 个风险类别。
- 尽量用确定性或执行式 verifier，judge 只作辅助：SWE-bench 的测试、OSWorld 的 VM 状态、AppWorld 的 state tests、BFCL 的 executable。
- 污染控制的实际手段：BIG-bench 的 canary、MLCommons 的保密题、LiveCodeBench 的时间窗、AppWorld 的加密 bundle、GAIA 的私藏答案。
- judge 偏差与校准是已知问题：MT-Bench 的位置与长度与自我增强偏差、JudgeBench 的 correctness 判别力、self-preference 的自识别与自偏好。
- Agent 评测要报成本、tokens 与时间：Terminal-Bench 的 resolution rate 加 cost 与 tokens、BFCL 的本地模型成本估计、RSIGym 的 500 美元平台预算。
- 文档、日志与风险治理：NIST AI RMF 与 AI 600-1、EU AI Act、Model Cards、Datasheets、Inspect transcript、RSIHub archive。
- 版本化与 archive：RSIHub 的 contract 与 Git lineage、Inspect 的日志、lm-evaluation-harness 的 task 配置。

### 4.2 常被误认为共识

- 「统一报告 schema」：没有跨框架的 adopted 标准；每个 harness 有自己的 schema。arXiv:2610.27610 提出 claim-indexed reporting standard，但仍是论文提案，不是跨框架采用。这是 open gap，不是共识。
- 「公开 benchmark 等于 sealed」：SWE-bench、Terminal-Bench、BFCL、GAIA 都不是 sealed；GAIA 私藏答案只是访问控制。
- 「pass@k 等于可靠性」：pass@k 是 i.i.d. 假设下的 plug-in 估计；pass^k 才是 k 次全成功；tau-bench 用 pass^k 报可靠性。
- 「LLM judge 约等于人类」：只在偏好一致性上 80% 以上；correctness 上 JudgeBench 许多强系统接近 chance；还有位置、长度、自我偏好偏差。
- 「tests pass 等于 correct」：oracle 问题；SWE-bench+ 报告 31.08% 弱测试。
- 「benchmark score 等于 capability」：构念效度缺失；污染、泄漏与弱测试都会抬高分数。
- 「更多 task 等于更好」：BIG-bench 有 204 任务但任务效度参差；task count 不是构念。
- 「sealed 等于 secure」：RSIHub sealed 是 convention；AppWorld 加密不是完全隔离。

### 4.3 论文提出但尚未标准化

- 构念效度与 nomological network：1955 与 1995 的经典方法学；LLM 评测未操作化。状态 P。
- 泛化理论：心理测量学；LLM 评测未用。状态 P。
- IRT 与 CAT：MLCommons 已用 IRT 更新题；CAT 在 LLM 评测未成标准。状态 A/P。
- 配对设计、power 与 MDE、置信区间：Miller 2024 的 error bars；未普遍。状态 P。
- 非劣效与 TOST：临床与统计标准；Agent 评测未用。状态 P。
- anytime-valid 与 e-value：SAVI；未用。状态 P。
- 多重比较：统计标准；LLM 评测少用。状态 A/P。
- 预注册、multiverse 与 specification curve：心理学；LLM 评测少用。状态 P。
- 因果归因与混杂：因果推断；单实例评测未用。状态 P。
- 缺失数据：统计；leaderboard 不透明。状态 A/P。
- 聚类与分层：统计；task family 未建模。状态 P。
- verifier 元评测与 JVR：SWE-bench+ 与 JudgeBench；未标准。状态 P。
- mutation、differential 与 metamorphic testing：软件测试；LLM 评测少用。状态 A/P。
- 自动 red teaming：论文；安全评测用，未标准。状态 P。
- 污染检测：survey 与 rephrased contamination；未标准。状态 P。
- sealed access as process：RSIHub 与 AppWorld 部分实现；未标准。状态 P。
- recursion degree 与 RSI measurement：RSI 综述；未标准。状态 P。
- 证据分级与 assurance case：GRADE、GSN、UL 4600、ISO 26262 在临床指南与安全工程中是成熟实践；本次未系统检索，不能判断它们在 LLM/Agent 评测中的适用性，也不纳入本报告的标准化判断。状态：未检索（`G`）。

### 4.4 ORSI 设计建议（不是已实现）

- ChangeCase：以一次改动为评测单位，baseline 与 candidate 只差声明改动。RES-0 draft 有定义，demo 有 toy、real、shared、isolated suite；生产 EvalContract 未实现。
- claim grade C0 到 C4 加 D0 到 D2：RES-0 draft 有 C0 到 C4；demo 能出 C0 到 C3 的机制值；C4 不开放；D 路径是未签署的决策候选。
- impact radius R0 到 R3 与 verification budget：RES-0 draft 有半径与预算维度；没有生产 GatePre，也没有校准单位。
- verifier-under-test：ORSI 研究提出 VerifierQualityReport 与 AdversarialVerifierSuite；没有 VQ 实现；demo 的 BFCL matcher 是 derived 实现。
- meta-evaluation：ORSI 有 `--audit-report` 的字段自洽检查与 `--stats` 的样本内统计，但两者都不是 meta-evaluation；完整协议未写。
- cross-agent 与 harness transfer：RES-0 有 transfer split；demo 有 synthetic shared-change suite，claim 封顶 C1；没有跨 Agent 实现。
- recursion degree：递归之桥研究建议 `recursion_degree`；不在 RES-0 schema；M3 默认 d0，但诊断策略通道是潜在的 d1。
- evidence ledger 与 claim certificate：ledger 已实现为 demo 归档；claim certificate 目前只是设计候选，仓库中没有实现；两者都不是外部 attestation。
- BudgetContract：RES-0 决策包的第 3 项，未签署；报告 schema 尚无预算字段。
- 报告 schema：`res0-*` 只覆盖 demo 与 tool smoke；生产报告 schema 未定。

一句话：以上都是 ORSI 的设计候选，不是已实现能力，也不是 owner 签署的标准。RES-0 仍是 `Type: spec` / `Status: draft`；RES-1 只有 [design draft](../plans/2026-11-13-res1-design.md)，同样是 draft。

### 4.5 仍是 open gap（按本次检索范围）

- 在本次检索范围内，未检索到以「一次改动」为单位的正式评测标准；现有框架评模型、Agent 或 harness，不评 change。但 §4.6 的四个 2026-09 至 11 先例已覆盖相邻主张，不能再说这是无人做过的空白；临床证据分级与 assurance case 传统未检索（§2.5），也不能声称那里不存在类似结构。
- 没有公认的 RSI 测量；RSI 综述把 governance-grade measurement 称为最空白的区域；C4 没有可复现证据。
- 没有跨 Agent 与跨 harness 的 transfer 协议；EvoAgentBench 与 HGM 只给局部证据。
- 没有 verifier 质量的标准指标；JVR 是研究提案，JudgeBench 只覆盖 correctness 判别。
- 污染无法被证明不存在；canary、时间窗、保密题、加密 bundle 都只是证据，不是证明。
- 小样本统计功效不足；多数 Agent benchmark 没有预注册 MDE，也没有多重比较校正。
- 跨模型与跨任务族的成本归一没有标准；price version、tokenizer、硬件的差异仍未解决。
- sealed 隔离多是 convention 或加密；没有 access log、没有外部 attestation、没有统一 threat model。
- trace、replay、state 与 checkpoint、handoff 没有跨 harness 的验收标准；Inspect 的 transcript 与 RSIHub 的 archive 是单框架实现，不能直接当外部审计或跨 Agent 交接证据。
- 单用户本地工具无法证明组织独立；C3 的「不同团队」在 ORSI 内部不可达。
- eval standard 本身没有 meta-evaluation 标准；`--audit-report` 只查字段自洽。
- benchmark 版本漂移与 harness 差异会改变分数；Terminal-Bench 4.1 与 2.1、OSWorld-Verified、BFCL v4 都是实例。
- 多语言与文化效度覆盖不足；MLCommons 的当前 Safety 1.2.1 是英文单轮，其他框架也以英文为主。
- 数据许可与再分发仍是法律与工程混合问题；SWE-bench 的 issue 文本、BFCL 的再分发、RSIGym 的 CC BY-NC 都未清。
- owner sign-off 未发生；RES-0 的五个决策仍是未签署，RES-1 不能冒充已生效标准。

### 4.6 直接先例（2026-09 至 11）

以下四篇是初稿漏掉的直接先例；它们都是论文（`P`），不是标准，也没有在 ORSI 复现。列出它们是为了把「空白」缩到可辩护的范围，而不是给 RES-1 背书。

| 论文 | 已覆盖的主张 | 仍与 RES-1 不同 | 状态 |
|---|---|---|---|
| [Auditing the Product, Not the Recursion](https://arxiv.org/abs/2610.27610)（Chen 等，2026-10-20） | 提出 claim-indexed reporting standard，把每条 claim 连到检验它所需的评测设计；审计 114 篇 RSI 研究，发现 repeatability 与「改进程序变好」的证据最弱 | 单位是论文级 claim，不是一次 change；没有 per-change digest、grade cap 矩阵或 allowed/prohibited wording | `P` |
| [Which Self-Improvements Should We Trust?](https://arxiv.org/abs/2609.33180)（Sun 等，2026-09-27，方法名 REUSE） | 固定 benchmark 被自适应重复使用时，用反馈限制与 promotion history 预算给出 1−α 的 promotion 保证；报告 false promotion 从最高 20.7% 降到 0% | 不定义 change 单位、split 角色或 claim scope；RES-1 应把它作为 gate 复用的统计基线，而不是只报 `gate_read_count` | `P` |
| [Who Verifies the Verifier?](https://arxiv.org/abs/2610.11464)（Zhang 等，2026-10-08） | 把 verifier 本身作为演化对象；可检查 grader 由小 defect detectors 组成；明确指出「下游任务分数不能认证自演化 verifier」 | 不提供 claim grade、污染/预算/迁移协议；RES-1 的 VQ/VI 分级仍是 `D` | `P` |
| [The RSI Tax](https://arxiv.org/abs/2611.13524)（Zhang 等，2026-11-10） | 量化 self-improvement 的 token 成本；三种 RSI 方法中 verification 占 RSI Tax 的 74.8%–93.6% | 只做成本核算，不把验证成本变成 claim 前置条件；RES-1 的 `verification_budget` 仍是 `D` | `P` |

**对「空白」的影响。** 去掉这四篇覆盖的部分后，本报告能支持的窄结论只剩：在本次检索范围内，未检索到把 per-change 单位、grade caps、allowed/prohibited wording、split/budget/verifier 绑定合在一份正式标准里的工作。这不是「无人研究 claim 与证据的对应」，也不是「无人控制 benchmark 复用误差」。

## 5. ORSI 差异化候选

### 5.1 change-centric

**是什么。** 评测单位是一次改动 `ChangeCase`，不是模型或 Agent 实例；baseline 与 candidate 只差声明的改动；任务是证据，不是排名对象。**外部最近邻。** SWE-bench 的 issue 到 patch、RSIHub 的 recipe 编辑 agent、DGM 与 HGM 的自改代码都接近「改动」，但都没有把 change 形式化为评测单位，也没有 claim scope；arXiv:2610.27610 把 claim 连到评测设计，但单位是论文级 claim，不是一次 change；arXiv:2609.33180 处理固定 benchmark 复用，不定义 change 单位。**ORSI 当前状态。** RES-0 draft 定义了 ChangeCase；demo 有 toy、real、shared、isolated suite；生产 EvalContract 未实现。**尚缺。** 改动分类、资产 revision 与 digest、diff scope、rollback、多改动归因。**风险。** 改动太宽会失去归因，太窄会退化成 prompt 调参。

### 5.2 claim-grade

**是什么。** 不用单一分数，而用 C0 到 C4 加 D0 到 D2 约束「能说什么」；claim 是一个元组，至少包含 change、population、context、metric、horizon、splits、budget、verifier、evidence grade 与 scope。**外部最近邻。** MLCommons 的 official 与 practice 分层、HELM 的多指标、RSI 综述的证据层级；arXiv:2610.27610 提出 claim-indexed reporting standard，但没有跨框架的 claim lattice 或 per-change cap 矩阵。**ORSI 当前状态。** RES-0 draft 有 C0 到 C4；demo 出 C0 到 C3 的机制值；C4 关闭；D 路径未签署；claim audit 与 stats 只是只读伴随物。**尚缺。** 形式化偏序、合取与降级规则、schema 字段。**风险。** grade 通胀；C1 被当营销；C4 定义不清。

### 5.3 impact radius 与 verification budget

**是什么。** 影响半径 R0 到 R3 决定最低验证；验证预算由独立 verifier 数、可执行测试覆盖、anchor 覆盖、任务运行与成本、人工小时组成；半径高于预算时拒绝进入评测。**外部最近邻。** 递归之桥研究的 verifiability budget、NIST 与 EU 的风险分级、RSIHub 的冻结 evaluator；没有机械化的半径与预算规则。**ORSI 当前状态。** RES-0 draft 有半径与预算维度；没有生产 GatePre；没有校准单位。**尚缺。** 验证强度的度量、预算归一、人工小时记账。**风险。** 阈值武断；预算变成形式字段。

### 5.4 verifier-under-test

**是什么。** verifier 与 judge 是被评测的仪器；要报 oracle 强度、负例控制、判别力、隔离与可见性与 network receipt、judge 校准。**外部最近邻。** SWE-bench+ 的弱测试与泄漏审计、JudgeBench、mutation testing、oracle 问题、MLCommons 不用 LLM judge、Inspect 的 sandbox。**ORSI 当前状态。** 研究提出 VerifierQualityReport 与 AdversarialVerifierSuite；demo 的 BFCL matcher 是 derived 实现，其他 suite 的 verifier 是本地 unittest 或合成检查；没有 VQ 实现。**尚缺。** JVR 操作化、adversarial suite、隔离 receipt、judge gold set。**风险。** verifier 元评测变成另一个无界 benchmark；产生虚假信心。

### 5.5 meta-evaluation

**是什么。** 评评测本身：task set 是否覆盖构念、verifier 是否有判别力、judge 是否校准、harness 是否复现、report 是否可审计。**外部最近邻。** JudgeBench 的 judge 元评测、MLCommons 的共识治理、HELM 的覆盖矩阵；没有 eval standard 的 meta-eval 标准。**ORSI 当前状态。** `--audit-report` 只查字段自洽；`--stats` 只描述样本内不确定性；两者都不是 meta-evaluation。**尚缺。** meta-eval 协议、eval 质量 gold set、审计独立性。**风险。** 自指与无限回退；审计者与被审计者同源。

### 5.6 cross-agent 与 harness transfer

**是什么。** 转移是任务族、Agent、harness、模型之间的图，不是 i.i.d. 样本；要报 transfer edge、non-transfer 与 negative transfer。**外部最近邻。** EvoAgentBench 的四域与 transfer 设计、HGM 的跨数据集与跨 LLM 转移、AgentBench 的多环境、OSWorld 与 WebArena 的 harness 差异。**ORSI 当前状态。** RES-0 有 transfer split；demo 有 synthetic shared-change suite，C3 只是机制演示并封顶 C1；没有跨 Agent 实现。**尚缺。** transfer graph schema、跨 Agent 与 harness 的 matched budget、negative transfer 控制。**风险。** 只挑一个域说「迁移」；忽略 harness 效应。

### 5.7 recursion degree

**是什么。** d0 只改任务资产，evaluator 与 Gate 固定；d1 改产生或选择改动的机制，evaluator 固定；d2 改 verifier、eval contract 或 Gate policy；d2 需要外部锚与人类授权。**外部最近邻。** DGM、HGM、SIFT 的自改代码、RSIHub 的冻结 evaluator 与 split、RSI 综述的 bounded 与 open-ended 区分。**ORSI 当前状态。** 递归之桥研究建议 `recursion_degree`；不在 RES-0 schema；M3 默认 d0，诊断策略通道是潜在 d1。**尚缺。** 改动分类表、d1 的外部锚、d2 的禁止或授权规则。**风险。** 把 d 当能力分；误分类；d1 通道被静默打开。

## 6. 对 RES-1 的输入清单（不是 RES-1 正文）

1. claim 对象：ChangeCase 的最小字段、claim 元组、claim lattice 与 scope；哪些声明必须拒绝。
2. 统计协议：配对单位、任务族聚类、MDE 与 power、CI、序贯与 anytime-valid、多重比较 family、missing 与 UNSCORED。
3. verifier 协议：VQ 报告、oracle 与 nop receipt、negative controls、JVR、judge 校准、adversarial suite、隔离 receipt。
4. 污染协议：provenance、canary、时间窗、保密题、sealed 访问、exposure ledger、泄漏审计与状态词表。
5. 转移协议：task family graph、Agent 与 harness matrix、matched budget、negative transfer、跨 harness 的不可比项。
6. 递归协议：d0、d1、d2 的判定表、外部锚、人类授权、d2 的禁止或独立轨道。
7. 成本协议：BudgetContract 字段、跨模型与跨任务族归一、price version、tokenizer、usage 与 cost_status。
8. 报告与治理：evidence ledger、claim certificate、repro bundle、owner sign-off、外部审计与 R3 边界。
9. 与 RES-0 的迁移：保留哪些字段、补哪些字段、schema 版本、哪些结论必须降级、哪些 demo 值不能当生产证据。
10. 可执行顺序：先做最小 change suite 与 VQ 负例，还是先做统计与 schema；每一步的验收 gate 与失败回滚。

## 7. 适用边界与已知缺口

- 本文没有调用模型、没有使用 API key、没有复跑任何 benchmark；外部数字是原作者报告，不是本报告复现。
- 本文不是系统综述；条目选择偏向 ORSI 的 change-centric 目标，可能漏掉其他评测传统，例如 psychometrics 之外的因果推断与计量经济学实践。
- 官方页面会更新，访问日期固定在 2026-11-13；任何引用都必须带版本与日期，不能把本文的页面快照当永久事实。
- 许可与法律问题只登记，不是法律意见；SWE-bench 的 issue 文本、BFCL 的再分发、RSIGym 的 CC BY-NC 都需要单独核对。
- 本文不写 RES-1 正文，也不替 owner 做签署；RES-0 仍是 draft，RES-1 只能是新的 spec draft（当前已有 [design draft](../plans/2026-11-13-res1-design.md)）。
- 本文没有系统检索 GRADE、GSN、UL 4600、ISO 26262 等证据分级与 assurance case 传统；§4.5 的「open gap」只按 §1.1 的四条侦察线与 §4.6 的先例范围读，不能扩展成「这些传统中不存在类似结构」。
- 本文的「共识」指多个独立来源重复出现的做法，不指正式标准化；「论文建议」指有方法学来源但未成为评测标准；「ORSI 设计建议」全部未实现或只到 demo。
- 统计概念的定义性核对主要使用百科条目与经典综述，未逐篇读原刊；RES-1 若要引用这些方法，必须回到原刊、标准或监管文本逐条核对，不能把本文的二手摘要当最终依据。

## 8. 来源

### 框架与报告

- HELM：https://arxiv.org/abs/2211.09110
- BIG-bench：https://github.com/google/BIG-bench ；https://arxiv.org/abs/2206.04615
- MLCommons AILuminate：https://mlcommons.org/ailuminate/ ；https://arxiv.org/abs/2404.12241
- OpenAI Evals：https://github.com/openai/evals
- Inspect AI：https://inspect.aisi.org.uk/ ；https://github.com/UKGovernmentBEIS/inspect_ai
- lm-evaluation-harness：https://github.com/EleutherAI/lm-evaluation-harness
- OpenCompass：https://github.com/open-compass/opencompass
- AgentBench：https://github.com/THUDM/AgentBench
- GAIA：https://arxiv.org/abs/2311.12983 ；https://huggingface.co/datasets/gaia-benchmark/GAIA
- SWE-bench：https://www.swebench.com/ ；https://arxiv.org/abs/2310.06770 ；https://arxiv.org/abs/2410.06992
- Terminal-Bench：https://www.tbench.ai/ ；https://github.com/harbor-framework/terminal-bench
- BFCL：https://gorilla.cs.berkeley.edu/leaderboard.html ；https://gorilla.cs.berkeley.edu/blogs/8_berkeley_function_calling_leaderboard.html
- tau-bench 与 tau2-bench：https://arxiv.org/abs/2406.12045 ；https://github.com/sierra-research/tau2-bench
- AppWorld：https://github.com/StonyBrookNLP/appworld
- OSWorld：https://github.com/xlang-ai/OSWorld
- WebArena：https://github.com/web-arena-x/webarena
- WorkArena：https://github.com/ServiceNow/WorkArena

### 统计与测量

- Cronbach 与 Meehl 的构念效度文本：https://psychclassics.yorku.ca/Cronbach/construct.htm
- Cronbach 与 Meehl 原刊 DOI：https://doi.org/10.1037/h0040957
- Messick 1995 原刊 DOI：https://doi.org/10.1037/0003-066X.50.9.741
- 构念效度与 Messick 综述：https://en.wikipedia.org/wiki/Construct_validity
- 泛化理论：https://en.wikipedia.org/wiki/Generalizability_theory
- IRT：https://en.wikipedia.org/wiki/Item_response_theory
- power 与 MDE：https://en.wikipedia.org/wiki/Power_(statistics)
- 等效与非劣效：https://en.wikipedia.org/wiki/Equivalence_test
- FDA 非劣效指南公告：https://www.govinfo.gov/content/pkg/FR-2016-11-08/html/2016-26931.htm
- 序贯与 anytime-valid：https://arxiv.org/abs/2210.01948
- Holm 与 FWER：https://en.wikipedia.org/wiki/Holm%E2%80%93Bonferroni_method
- FDR 与 BH：https://en.wikipedia.org/wiki/False_discovery_rate
- 预注册：https://en.wikipedia.org/wiki/Preregistration_(science)
- multiverse analysis：https://en.wikipedia.org/wiki/Multiverse_analysis
- 因果推断：https://en.wikipedia.org/wiki/Causal_inference
- 缺失数据：https://en.wikipedia.org/wiki/Missing_data
- 聚类随机试验：https://en.wikipedia.org/wiki/Cluster_randomised_trial
- bootstrap：https://en.wikipedia.org/wiki/Bootstrapping_(statistics)
- error bars 与 eval 统计：https://arxiv.org/abs/2411.00640

### Verifier 与污染

- MT-Bench 与 LLM-as-judge：https://arxiv.org/abs/2306.05685
- JudgeBench：https://arxiv.org/abs/2410.12784
- 自我偏好：https://arxiv.org/abs/2404.13076
- LLM-as-judge 综述：https://arxiv.org/abs/2411.15594
- oracle 问题：https://en.wikipedia.org/wiki/Oracle_problem
- mutation testing：https://en.wikipedia.org/wiki/Mutation_testing
- differential testing：https://en.wikipedia.org/wiki/Differential_testing
- metamorphic testing：https://en.wikipedia.org/wiki/Metamorphic_testing
- Goodhart 定律：https://en.wikipedia.org/wiki/Goodhart%27s_law
- reward hacking：https://en.wikipedia.org/wiki/Reward_hacking
- Concrete Problems in AI Safety：https://arxiv.org/abs/1606.06565
- red teaming：https://arxiv.org/abs/2202.03286
- 基准污染 survey：https://arxiv.org/abs/2406.04244
- 改写与翻译污染：https://arxiv.org/abs/2311.04850
- LiveCodeBench：https://arxiv.org/abs/2403.07974
- Datasheets for Datasets：https://arxiv.org/abs/1803.09010
- Model Cards：https://arxiv.org/abs/1810.03993

### RSI 与治理

- DGM：https://arxiv.org/abs/2505.22954
- HGM：https://arxiv.org/abs/2510.21614
- SIFT：https://arxiv.org/abs/2609.19526
- SICA：https://arxiv.org/abs/2504.15228
- AlphaEvolve：https://deepmind.google/discover/blog/alphaevolve-a-gemini-powered-coding-agent-for-designing-advanced-algorithms/
- Absolute Zero：https://arxiv.org/abs/2505.03335
- SEAL：https://arxiv.org/abs/2506.10943
- R-Zero：https://arxiv.org/abs/2508.05004
- RSIHub：https://github.com/simple-agent-lab/RSIHub
- RSIGym：https://github.com/evolvent-ai/RSIGym
- EvoAgentBench：https://github.com/EverMind-AI/EvoAgentBench
- RSI 综述：https://arxiv.org/abs/2607.07663 ；https://arxiv.org/abs/2607.13104
- NIST AI RMF：https://www.nist.gov/itl/ai-risk-management-framework
- NIST AI 600-1：https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.600-1.pdf
- EU AI Act：https://eur-lex.europa.eu/eli/reg/2024/1689/oj
- pass@k 的 Codex 论文：https://arxiv.org/abs/2107.03374

### 直接先例（2026-09 至 11）

- Auditing the Product, Not the Recursion：https://arxiv.org/abs/2610.27610
- Which Self-Improvements Should We Trust?（REUSE）：https://arxiv.org/abs/2609.33180
- Who Verifies the Verifier?：https://arxiv.org/abs/2610.11464
- The RSI Tax：https://arxiv.org/abs/2611.13524

以上四篇只作为 2026-11-13 的论文摘要与页面记录，未复跑、未复现；标题与日期以 arXiv abs 页面为准。

## 相关

- [RES-0：RSI 评测标准 v0](../plans/2026-11-08-rsi-eval-standard-v0.md)
- [RES-0 v0.1 五项决策候选](../plans/2026-11-12-res0-v0.1-decisions.md)
- [验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)
- [RSI 递归之桥评估](2026-11-08-rsi-recursive-bridge.md)
- [基准组合评测](2026-11-12-benchmark-portfolio-evaluation.md)
- [编码 Agent 评测与基准设计](2026-11-03-evaluation-benchmark-design.md)
- [RSI 评测数据集现状](2026-11-08-rsi-eval-datasets.md)
- [RES-0 统计伴随报告](../notes/implemented/architecture/2026-11-13-res0-stats-companion.md)