# RES-1 P0 协议：配对比较、成本非劣、控制面、Schema 与 C4 的可执行设计

Type: survey
Status: current
Updated: 2026-11-13

一句话说明：把前两份 RES-1 决策证据留下的 P0 缺口转成五张可执行实验卡，逐项给出设计、分析单位、样本量、端点、判定规则、停止规则、产物与 owner 决策；所有数值阈值仍是 pilot-driven 或 provisional，不是已生效标准。

## 0. 问题、方法与边界

### 0.1 问题

前两份证据报告已经回答「每个 owner 决策有什么外部证据、推荐默认是什么」，但没有回答「签之前先跑什么、跑完看什么、什么条件下停」。结果是：RES-1 有 15/16 项决策的证据输入，却没有任何一项经过 ORSI 自己的 pilot 校准；`--res1-plan` 只能做规划算术，不能替代实测。本文补这一层，把五个最影响 C2/C3 可达性的缺口做成实验卡：编排-only 配对比较、成本记账与非劣校准、控制面独立性与轻量审计、Schema/defeater/re-assessment 校验器、C4 证据审计。

本文不是实施记录：五张卡都没有执行，仓库里没有新增实验数据。文中的 sample_size、MDE、K、G_min、1.2×、kappa 阈值等，全部是规划值或设计判断；owner 未签署前只能作 `provisional`，不能写成「RES-1 要求」。

### 0.2 方法与核验

本轮按五条线并行：配对与聚类设计、成本非劣与成本效果、独立性控制面与轻量审计、Schema/defeater/版本、C4 证据审计。每条线先由一名研究员读本地设计稿与两份证据报告，再用 WebSearch 找来源、用 WebFetch 打开页面，逐条留下原文摘录；随后一名独立核验员重开每个 URL，核对标题、日期、类型、引句、数值与条款号；最后一名综合员只使用 confirmed 或 partially_confirmed 的发现，产出五张实验卡。

结果为 50 条 findings：42 confirmed、8 partially_confirmed、0 refuted、0 unreachable。8 条 partial 的原因集中在标题/类型/口径：empirical Bayes 的 James-Stein 句在所引页面无依据；FOCUS 的三种成本口径与 billing currency 不在被引 SKU 页；审计抽样论文的 exact recursion 是双侧边界；defeasible logic 来源被标成 AAAI 2000 而实际是 NMR 2000 workshop；AlphaEvolve、审计论文、REUSE、RSI 综述四条用了博客或框架名而不是 arXiv 实际标题。核验员已回填 `corrected_*`；本文引用时使用修正后的标题与口径。

边界如下。全过程只读，未修改仓库、未调用外部模型、未复跑 benchmark、未安装依赖。没有 ORSI pilot 数据：配对差 SD、discordance rate、run 方差、family ICC、scaffold 方差、`sigma_logratio`、成功率与成本分布全部缺失。因此五张卡的样本量都是规划算术，不是 powered 证明；需要 pilot 的组件在卡内逐项标了 `pilot-driven` 或 `G`。

### 0.3 证据标签与读法

沿用前两份报告的四类标签：`A` 表示业界已采用的标准、官方指南或生产实践；`P` 表示同行评审或预印本方法；`D` 表示 ORSI 设计判断；`G` 表示证据缺口。`待签` 表示 owner 决策的推荐默认值；`provisional` 表示可以先给临时值让流程可运行，但必须带有效期、理由与复核触发。任何 `A` 级来源只支持结构，不支持 ORSI 的具体数值；例如 FDA 非劣指导支持「margin 事前固定」，不支持把临床 M1/M2 数值搬到 agent 成本。

### 0.4 不能从本文推出的结论

不能推出「按卡执行就能得到 C2/C3」：五张卡只校准协议与工具，不产生 capability claim。不能推出「样本量已经够」：所有 n 都是规划值，pilot 之前没有 power。不能推出「C4 不存在」：本文只支持「本次检索范围内没有单一工作同时满足四端点」，不支持「C4 不可能」。不能推出「Schema 校验器能降低 grade 通胀」：没有任何实证表明 defeater 字段或结构化攻击图会提高裁决一致性；这必须由 EXP-04 的编码实验测。不能推出「7 年保留、12 个月 TTL、1.2×、G_min=4 是标准值」：它们仍是 provisional 或 `G`。

## 1. 结论

### 1.1 五张实验卡

| 卡 | 决策 | 目标 | 最小设计 | 主端点 | 关键判定 | 前置/成本 |
|---|---|---|---|---|---|---|
| EXP-01 | R1-6、R1-9 | 校准配对分析单位、K、任务族聚类与 direction-only 触发 | 同 task 配对，K≥3，至少 2 个任务族，pilot 估方差 | 逐 task 配对 delta、b/c、MDE | b+c<6、run SD>0.5×MDE、<10 族且符号相反、单 scaffold、CI 含 0 任一成立即 direction-only | 需 pilot；单 harness 无法估 scaffold 方差 |
| EXP-02 | R1-11、R1-15 | 成本记账、margin 与非劣检验 | task-attempt 配对，price provenance 四分 token | cost_per_attempt 对数比值 CI、NMB | 同 basis/id/date/currency 才比 USD；δ 由 NMB 反推；零成功用 exact 上界 | 需 pilot σ_logratio；M1 无 USD 执行器 |
| EXP-03 | R1-5、R1-12 | 控制面独立性与轻量审计 | 3 时点×3 路径×3 次 canary，N≤30 全查 | 三轴 pass/fail、exact hypergeometric 上界 | 任一 canary 成功即 fail；blocked 无 alert 封顶 C2；无第二 principal 则 C3 不可达 | 需第二 principal 与 admin token |
| EXP-04 | R1-2、R1-13、R1-16 | Schema、defeater、版本与 re-grade 校验 | JSON Schema + 确定性 checker，golden vectors | 负例检出、error_code 匹配、kappa | 15/15 负例、0/15 误拒；defeater kappa≥0.60；74/74 无升级 | 最便宜；可先做 JSON Schema default pilot |
| EXP-05 | R1-10、R1-4 | C4 四端点与 d 分类可测性 | 8 代×3 seeds×n≥59，三臂 matched budget | 逐代 r_g+CI、趋势、改进器端点、独立复现 | 四端点同时满足才开 C4；否则 NOT_RUN | 研究规模；E4 需第三方 |

### 1.2 跨实验共同前置

一，测量身份必须绑定成同一个 `measurement_id`：`task_set_digest`、`base_sha`、`image_digest`、`verifier_digest`、`policy_digest`、`model_revision`、`tokenizer_profile_hash`、`budget_digest`、`price_version`。任一变化即新建 `measurement_id`，不得把不同身份的运行合并成同一 n 或同一成本比。

二，预注册必须冻结：PAP、主端点、方向、alpha/MDE/MID/power、n、K 与 K-run 聚合规则、stopping rule、missing policy、multiplicity family、analysis code sha256。任务集/ split、verifier、anchor set、BudgetContract、价格快照、schema stable surface 与快照规则同批冻结；任何改动只创建新版本并带 `supersedes`/`amendment_reason`，旧报告标 `pap_superseded`。

三，单位层级必须分开：trial 是一次执行、task 是配对与重抽样单位、eval 是一次 EvalContract 执行、claim 是声明。trial 永不进入 n，eval 不是样本，claim 不是统计单元；任务族是 cluster，跨族汇总只在预注册、cluster-aware 且作为 secondary 时允许。

四，missing 与分母必须四分：`NOT_RUN`、`measurement_failure`、`UNSCORED`、`candidate_fail` 分开；missing 不是 0，`UNSCORED` 不是 FAIL，`NOT_RUN` 不是 C0。pair-level missing 从配对分析排除并按臂报率；best/worst-case 必须两臂同向 impute；`unaccounted_missing` 记报告级 caveat；`delta_ci=null` 且无法重抽样时记 `insufficient`，不记 `NO_EFFECT`。

五，配对与盲法必须执行：baseline/candidate 同 task、同 `base_sha`、同干净 workspace、同预算；ABBA 或预注册随机化；两臂匿名后由 verifier 判定；禁止跨臂共享 memory/Experience/cache/会话；跨臂共享要写 exposure ledger 并用 canary 断言零共享；best-of-K 对单次运行直接拒绝。

六，证据账本与 provenance 必须落盘：所有实验写入 append-only EvidenceLedger，记录 `report_sha256`、`run_id`、`measurement_id`、`contract_id`、PAP hash、verifier/VQ、budget、decision 与 caveats。本地 ledger 只能 `self_attested`，除非有外部 monitor 与 inclusion/consistency proof；不得把 `report_sha256` 当签名或防篡改证明。

七，证据强度只按最弱一环取：五张卡只消费 confirmed 或 partially_confirmed 的 findings；使用 partial 条目时必须带 corrected claim。预印本一律 `P`；FDA/IIA/MLPerf 等非约束性指南只借结构不借数值；所有无外部依据的阈值标 `D`/`G` 或 `provisional`。

八，报告最小字段必须齐全：`n_tasks`、`K`、`n_families`、per-family n、b/c、paired delta 与 CI 方法、naive 与 cluster-aware 区间、MDE 与 power 来源、stopping rule/`analysis_type`、multiplicity family 与 adjusted p、run 方差成分、per-arm missing/UNSCORED、cost provenance 与 `verification_budget`、`non_comparability[]`。缺字段记 `insufficient`，不猜。

九，owner 签署闸门必须保留：五张卡都只产出 decision input，不产出 claim、不代签。R1-6/R1-9/R1-11/R1-15/R1-5/R1-12/R1-2/R1-13/R1-16/R1-10/R1-4 的默认值、margin、lambda、审计阈值与 C4 开放条件必须由 owner 逐项签署；签署前报告标 `res1-draft`/`proposed`，不得对外引用。

十，外部证据与内部事实必须分开：论文报告的数字（0.935-0.994、0.097、20.7%、74.8%-93.6%、USD 22,000 等）只作方向性证据，不是 ORSI 复现值；仓库内 M1 BudgetAuthority 只有 Tokens/WallMs 属内部事实，需在成本报告中显式标 `usd_enforcement=post_hoc`。

### 1.3 不能从本文推出的结论

不能把五张卡当成「RES-1 已可执行」：它们只定义实验；仓库已有 `--res1-check` 的机械子集，但完整 schema、sealed 执行边界与 C4 仍未实现。不能把 exact McNemar 当唯一主检验：它在小样本下保守，ORSI 的协议把它降为预注册次要检验，mid-p 或 asymptotic 只作确认性候选。不能把 10-20 个 cluster 当 CRVE 安全线：Cameron & Miller 明确没有正式规则，few 可指少于 20 至少于 50；少于 10 族只报族级。不能把成本非劣的 1.2× 当默认 margin：它没有 AI/agent 先例，必须由 NMB 的 lambda 与质量效应下界反推。不能把 C4-F06/F07 的单研究局部端点拼成 C4：它们分别缺 E4 或逐代 r_g。不能把 Schema 校验器当 grade 通胀的解药：它只保证结构一致，不保证证据真实。

## 2. 实验卡

### 2.1 EXP-01：编排-only 配对比较协议校准

| 项 | 内容 |
|---|---|
| 目标 | 在只改编排/策略、其余测量身份一致的条件下，校准配对分析单位、K 与运行方差、任务族聚类、多重比较与 direction-only 触发规则；产出 owner 可签署的统计默认值候选，不产出能力 claim。 |
| 设计 | 同一 task、同一 `base_sha`、同一干净 workspace、同一 model revision、同一 harness/tool set/network/OS、同一 BudgetContract 下运行 baseline 与 candidate，两臂只差声明的编排改动；顺序用 ABBA 或每任务预注册随机化，两臂匿名后由 verifier 判定，禁止跨臂共享 memory/Experience/cache/会话。设计为 task×K runs×臂的配对设计；若有两个 scaffold/harness 则加一层，否则 scaffold 方差不可估，cross-agent 结论封顶 C1。先跑 pilot 估配对差 SD、discordance rate、run 方差与 ICC，再按公式定 n；主分析只在 task 级做 paired delta，报告 b/c，不把 trial 或 EvalContract execution 当样本。 |
| 分析单位 | task pair（同一 task 内 baseline-candidate 配对）；trial 嵌套于 task，永不进入 n；EvalContract execution 不是样本；任务族是聚类单位；claim 是声明，不是统计单元。 |
| 因子 | 臂（组内配对）、task family（cluster）、run K（方差成分）、scaffold/harness（有则估计，无则记 `not_estimable`）、顺序/ABBA、task difficulty（由配对吸收）；禁止把 task 当 i.i.d.，禁止把 K runs 当独立 task。 |
| 样本量 | 无外部依据，pilot-driven。连续端点：`n=(z_{1-alpha/2}+z_{1-beta})^2*sigma_d^2/Delta^2`，`sigma_d` 为配对差 SD，`Delta` 为目标差；n<30 用 t 分位数，并报 `t-based MDE=(t_{1-alpha/2,df}+t_{1-beta,df})*sigma_d/sqrt(n)`。聚类校正 `n_tasks=n*deff`，`deff=1+(m-1)*rho`（等簇大小 m，rho 为族内 ICC；rho 不可估时不校正、也不报总体显著）。二值端点：先定所需 discordant 对数 `n_d`，使 `Bin(n_d,0.5)` 的双侧尾概率达到 alpha、`Bin(n_d,pi)` 的 power≥1-beta，再除以 pilot 的 discordance rate `p_d` 得 `n_tasks=n_d/p_d`；b+c<6 时双侧 p 不可能小于 0.05，只能 direction-only。K 先取 3 估运行方差，需要报 ICC 时取 5；运行方差对配对差方差的贡献降到 10% 以下即停止加 run；10% 和 0.5×MDE 均为设计判断，需 pilot 校准。 |
| 端点 | 主端点：逐 task 配对 delta 及 95% CI；b（baseline pass/candidate fail）与 c（baseline fail/candidate pass）；两臂边际通过率。次端点：每族 delta 与每族 n、`n_families`、ICC/design effect（可估时）、between-run SD、MDE 与 power 来源、`gate_read_count` 与 alpha 预算、direction-only 触发标志、per-arm missing/UNSCORED。 |
| 分析 | 配对 delta 用 paired bootstrap（10,000 次，固定 seed），BCa 作敏感性；二值主端点用 exact McNemar 作预注册次要检验，mid-p 或 asymptotic 作确认性候选；任务族聚类用 cluster bootstrap 或 CR2，仅在至少 10-20 个 clusters 时使用；少于 10 族只报族级。若允许多次查看，预注册 alpha spending 或 e-process/confidence sequence，否则禁止 peeking。趋势与多重比较只在预注册 family 内做，探索性 BH 必须标 exploratory。 |
| 判定规则 | 协议可签署需同时满足：b/c、cluster-aware 与 naive 区间、MDE/power 来源、K 与运行方差全部可复算；naive 与 cluster-aware 区间符号不一致时 claim 封顶 C1/direction-only；任一 direction-only 触发条件成立即不得写「改进成立」。具体默认值（alpha、power、MID、K、missing floor、family 定义、聚合规则）由 owner 签署；签署前只作 provisional。 |
| 停止规则 | 达到预注册 n 或 MDE 目标即停；出现以下任一即停并记 direction-only：(a) b+c<6；(b) between-run SD>0.5×MDE；(c) 少于 10 个任务族且族间 delta 符号相反；(d) 只有 1 个 scaffold/harness 而 claim 需要 cross-agent；(e) 预注册配对区间含 0。出现 (b)/(d) 时下一笔预算投 runs 或 scaffolds，不投同类 task。序贯停必须按预注册 look schedule 与 alpha spending 执行，不接受反复 peek 到显著。 |
| 产物 | PAP（主端点、方向、alpha、MDE、power、n、K、聚合规则、missing policy、multiplicity family、stopping rule、analysis code sha256）；冻结 `task_set_digest`、split 与 scaffold 清单；pilot 方差成分表（`sigma_d`、discordance、run variance、ICC）；逐 task 报告（b/c、CI、per-family、MDE）；`--res1-plan` 只读 feasibility 输出；决策备忘录与 owner 签署记录。 |
| 威胁 | ORSI 无 `sigma_d`、discordance rate、ICC、run variance、scaffold variance 的 pilot 值；所有数值阈值是规划算术或 `D`。exact McNemar 保守，mid-p/asymptotic 在小样本可能超名义错误率；cluster 数不足使 CRVE 反保守；单 harness 无法估 scaffold 方差。F10 的「相邻条目不可分」只限 SWE-bench Verified top-30，同文 Test split 能分开 14/23。F3 的 0.85/0.90 目标与 judges/steps 映射是单篇预印本的作者选择与类比。 |
| owner 决策 | 签署 R1-6 的 alpha、power、MDE/MID、K 与 run 方差阈值、missing floor、K-run 聚合规则、任务族与 multiplicity family；签署 R1-9 的 `comparison_unit=system`、cross-agent 控制集，以及系统级与模型级措辞边界。未签署前本卡只产出 provisional 默认值。 |

**关键证据。** 精确条件 McNemar 在小样本下严重保守、损失 power，mid-p 是更好的替代，asymptotic 在可接受小样本名义错误率时可用（[Fagerland 等 2013](https://www.ebi.ac.uk/europepmc/webservices/rest/PMC3716987/fullTextXML)，BMC Medical Research Methodology 13:91，peer_reviewed，confirmed）。cluster 数很少时 cluster-robust 方差向下偏，Wald 检验过度拒绝，名义 0.05 的真实 size 可达 0.10，且没有正式的 cluster 数门槛（[Cameron & Miller 2015](https://cameron.econ.ucdavis.edu/research/Cameron_Miller_JHR_2015.pdf)，JHR 50(2):317-372，peer_reviewed，confirmed）。G-theory 把观察方差分解为 agent、task、checkpoint 与交互成分，D-study 以 `E-rho^2>=0.85`（相对排序）或 `Phi>=0.90`（绝对阈值）反推最小 task/step/judge 数（[Deployment Decision Reliability](https://arxiv.org/html/2608.11323v1)，preprint，confirmed）；同一文报告 agent 主效应 <3%、agent×task 交互 7-23%。system 排序可靠性 0.935-0.994，底层模型只有 0.148-0.841；scaffold 覆盖主导时，无限增加同构 task 最多提高 0.097（[Agent Evaluation Reliability](https://arxiv.org/abs/2610.00651)，preprint，confirmed）。重复 interim look 需要显式 type I 控制：O'Brien-Fleming 要求更强早期证据、Pocock 更早停、Lan-DeMets alpha spending 允许灵活时点（[FDA 2019 adaptive designs](https://www.fda.gov/media/78495/download)，official_guidance，confirmed）；always-valid 方法在所有停止时刻保持有效，但通常区间更宽（[Ramdas 等 2022](https://arxiv.org/abs/2210.01948)，preprint，confirmed）。Holm 在无独立性假设下控制 FWER，且一致优于 Bonferroni（[Holm-Bonferroni](https://en.wikipedia.org/wiki/Multiple_comparisons_problem)，reference，confirmed）。hosted「确定性」LLM 在 5 模型×8 任务×10 runs 上跨 run 准确率变化可达 15%，最好最差差 70%（[Non-Determinism](https://aclanthology.org/2025.eval4nlp-1.12/)，Eval4NLP 2025，peer_reviewed，confirmed）。SWE-bench top-30 的 29 对相邻条目在 exact paired McNemar 下没有一对可区分（[Coding Agents Have Converged](https://arxiv.org/abs/2609.17394)，preprint，confirmed）。

**与设计稿的冲突。** §4.1 的 K=3 只够估方差，不足以给稳定排名；§7.1 的 edge 统计未规定 exact McNemar 的 b+c<6 下限；§7.2 的 `non_comparability` 未列 serving provider/quantization/decoding 与 run 方差。EXP-01 的建议是把这些写成预注册字段，不改 draft 规则；owner 签署前仍按 §4 的现行文本执行。

### 2.2 EXP-02：成本记账与成本非劣校准

| 项 | 内容 |
|---|---|
| 目标 | 把成本端点从原则落成可复算的配对记账，校准 `cost_per_attempt` 的成本非劣 margin 与 `verification_budget` 的单位、比例和强制点；产出 owner 可签署的成本协议，不把成本优势写成能力结论。 |
| 设计 | 以 task-attempt 为记账单位，在配对 task 上比较两臂；每条成本记录必须带 `price_basis in {list,effective,billed}`、`price_id`、`price_observed_at`、`currency` 与 `cost_status in {accounted,estimated,unknown}`，token 按 input/output/cache_read/cache_write 四分记账。成本非劣 margin 在首次 trial 前预注册为比值 delta（candidate/control）：用 owner 签署的单一 lambda 与质量效应的置信下界 `DeltaE_L`，取满足 `lambda*DeltaE_L-DeltaC>=0` 的最大成本增幅作为 delta；无 lambda 时只能标 provisional，不得当已证标准。跨模型/provider 分四层（token-matched、USD-matched、price-index、PPP），ORSI 最小可行方案是 token 加同口径 USD，其余写 `non_comparability`。BudgetContract 在运行前冻结；token/wall 由 BudgetAuthority 强制，USD 有计价器则逐步强制，无计价器则 `max_usd_micros` 事后核对并标 `usd_enforcement=post_hoc`；token 与 USD 冲突时取交集、先触顶者停，记录 `first_bound`。`verification_budget` 用多单位对象并单列 `verification_cost_ratio`。 |
| 分析单位 | 成本分析单位是 task-attempt；成本比是 task 配对；`cost_per_success` 的分母是成功率，属派生描述量；verification 成本的单位是 claim 或验证事件，不混入 candidate 的 task-attempt 分母，避免把验证开销伪装成候选成本。 |
| 因子 | 臂（组内）、task family、provider/price_basis（必须分层，不得混合）、cache regime（cache_read/write）、retry policy、K、verification intensity（independent verifier 数、anchor 覆盖、adversarial runs、judge calibration runs）、排序/ABBA。 |
| 样本量 | 无外部依据，pilot-driven。`sigma_logratio` 用 pilot 的配对 log cost 差估计；单侧非劣 `n=(z_{1-alpha}+z_{1-beta})^2*sigma_logratio^2/(log delta)^2`，TOST `n=(z_{1-alpha}+z_{1-beta/2})^2*sigma_logratio^2/(log delta)^2`；条件为每臂成本>0、log 差近似正态，n<30 用 t 分位。零成本使 log 无定义时改用 paired bootstrap 的 cost ratio（10,000 次）或把主分析换成 NMB。NMB 设计：`Var(DeltaNMB)=sigma_DeltaC^2+lambda^2*sigma_DeltaE^2-2*lambda*sigma_DeltaC,DeltaE`，`n=(z_{1-alpha/2}+z_{1-beta})^2*Var(DeltaNMB)/(lambda*DeltaE-DeltaC)^2`；正态只作设计工作模型，成本右偏/重尾必须用 bootstrap 或 GLM 做分析敏感性。无 pilot 时不得写 powered。 |
| 端点 | 主端点：`cost_per_attempt`（USD-micros/task-attempt）及其配对 log 比值 CI；共同主端点：token 四分使用量。次端点：`cost_per_success`（仅描述，含零成功单侧界）、`DeltaNMB` 与 95% CI、`verification_cost_ratio`（token 与 USD 两个口径）、`first_bound`、`usd_enforcement`、`cost_status`、per-arm missing/unknown、`non_comparability` 清单。 |
| 分析 | 成本非劣用配对 log-ratio 的 TOST 或单侧非劣检验；零成本或重尾用配对 bootstrap 的比值，报 BCa 敏感性。NMB 逐 task 计算 `lambda*1(success)-cost`，主分析为 paired bootstrap 的 mean `DeltaNMB` 与 95% CI，BCa 作敏感性。CEAC 只作描述性 bootstrap 比例，标 `bootstrap proportion`，绝不写 `probability of cost-effectiveness`，也不作阈值。零成功时 `p_U=1-alpha^(1/n)`（单侧 exact 上界），得 `cost_per_success>=cost_per_attempt/p_U`；beta-binomial 加 Jeffreys 先验只作敏感性并写明先验。报 skew/重尾诊断，不以正态 NMB 作为分析模型。 |
| 判定规则 | 协议可签署需：每条成本有完整 price provenance；delta 有 NMB 推导（`lambda*DeltaE_L-DeltaC>=0` 的最大成本增幅）或明确标 provisional；USD 只在同 `price_basis`、同 `price_id`、同观测窗口、同 `currency` 且 `cost_status=accounted` 下比较；成本非劣只用 TOST/单侧 CI，不用「不显著」代替；`verification_budget` 必须覆盖 `impact_radius`，否则评测前记 `VerificationBudgetExceeded`。claim 级：两臂各至少 1 次成功且 CI 排除 margin，才允许 cost-per-success 非劣措辞；否则只报 NMB 或单侧界，或记 `insufficient`。 |
| 停止规则 | 达到预注册 n 或预算 cap 即停，记录 `first_bound in {token,usd,wall}`，截断运行记 `UNSCORED`；价格、provider、model revision、quantization 任一变化即停，两臂重跑 baseline，旧成本 claim 标 stale；pilot 无法界定 `sigma_logratio`，或零成本比例使 log 主分析不可定义时，降级为 NMB/bootstrap 描述；仍不可定义则成本 claim 记 `UNSCORED`。中途缺价目快照时停止成本比较，不用事后价格补齐。 |
| 产物 | BudgetContract digest、price snapshot（basis/id/date/currency）、逐 attempt usage ledger、margin 推导备忘录（owner 签署）、TOST/NMB/零事件界分析代码与 hash、verification cost ledger、`non_comparability` 清单、成本报告模板。 |
| 威胁 | AI/agent 领域没有成本非劣 margin 或 lambda 的 A 级先例；成本右偏/重尾使正态 NMB 公式只是设计工作模型；M1 BudgetAuthority 目前只有 Tokens/WallMs，缺少逐 token 计价器时 USD cap 只能事后核对；cache creation/read 可能主导账单，token 与 USD 会给出相反排名；RSI Tax 的 74.8%-93.6% 不是 ORSI 的 verification 口径，不能当默认值。 |
| owner 决策 | owner 必须签署单一 lambda、delta 的推导与基线参照、`verification_budget` 的单位/默认值/半径映射，以及 USD 与 token 谁是经济结论主口径、冲突时如何硬停。1.2× 只是待签参考，不是默认阈值；未签 lambda 时成本非劣只能标 provisional 或只报描述量。 |

**关键证据。** FDA 2016 非劣指导要求 margin 在试验前固定，用历史证据估计 M1、用临床判断取 M2，M1 不能在试验内测量，只能借既往对照效果并假设 constancy，样本量按排除 M2 来定（[FDA NI guidance](https://www.fda.gov/media/78504/download)，official_docs，confirmed）；ORSI 没有 placebo 对应物，delta 只能锚在 NMB。CHEERS 2022 要求成本报告写明计价方法、资源数量与单位成本的日期、货币与换算年份，并把不确定性/分布假设作为分析输入（[CHEERS 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC8749494/)，standard，confirmed）。FOCUS 1.4 区分 list/effective/billed 与 billing currency，但 SKU Price ID 有意不含 effective dates（[FOCUS 1.4 SKU Price ID](https://focus.finops.org/docs/specification/v1-4/columns/cost-and-usage/sku-price-id/)，standard，partially_confirmed；三种口径的规范正文不在被引页）。Cost-of-Pass 把成本定义为 `v=C/R`（[Cost-of-Pass](https://arxiv.org/html/2504.13359v2)，preprint，confirmed）。Token Reduction 报告 2,908 次运行、103 个任务、7 个仓库、3 个模型上 token 降 38.4% 而计费成本升 6.8%，cache 读写约占账单 80%-87%（[Token Reduction](https://arxiv.org/html/2607.12161v5)，preprint，confirmed）。RSI Tax 以 token 计量，cached input 仍计入，verification 占 74.8%/78.1%/93.6%，tax 可超过任务执行成本（最高 393.10%）（[RSI Tax](https://arxiv.org/html/2611.13524v1)，preprint，confirmed）。NMB 把效果与成本放到同一货币尺度，CI 可用非参数 bootstrap；CEAC 是 bootstrap 中 NMB>0 的比例，更像单侧 bootstrap p 值且不含 magnitude（[Net benefit separation](https://arxiv.org/html/1912.00039v2)，preprint，confirmed）。成本效果样本量由 INMB 方差决定，方差含成本、效果与协方差项，成本常右偏重尾（[CEA sample size](https://arxiv.org/pdf/2603.19051)，preprint，confirmed）。稀疏/零事件比例用 beta-binomial 加 Jeffreys 惩罚与 profile penalized likelihood 可改善稳定性（[beta-binomial rare events](https://arxiv.org/abs/2607.25320v2)，preprint，confirmed）。AI Agents That Matter 要求成本控制，给出 USD 4/task cap 与 input/output token 报告（[AI Agents That Matter](https://arxiv.org/html/2407.01502v1)，preprint，confirmed）。

**与设计稿的冲突。** §8.1 的 `verification_units` 缺 `tokens`，`cached_tokens` 未拆读写，`price_version` 无 basis/id/date；§8.3 的 1.2× 待签但要求预注册；CPS 与 C2 效应端点会重复计数；M1 BudgetAuthority 只有 Tokens/WallMs，`max_usd_micros` 没有运行时执行器。EXP-02 把这些写成实验卡，不改 draft 规则。

### 2.3 EXP-03：控制面独立性与轻量审计校准

| 项 | 内容 |
|---|---|
| 目标 | 验证 RES-1 的控制面独立性测试（写权限、admin、密钥保管、审计账本）与轻量 claim 审计能否执行、能支持到哪一级证书，并测量审计成本；不把 self-attested 字段当外部证明。 |
| 设计 | 每个 claim batch 采集 3 次 `ControlPlaneEvidence` 快照（t0、t0+24h、t0+7d），每次由非 candidate owner 的第二个 principal 持 admin token 读回；检查 branch protection/ruleset 的 `required_reviews`、`dismiss_stale_reviews`、`enforce_admins`、`bypass_actors`、`required_status_checks`，以及 verifier source、expected outputs、results、ledger、签名密钥的 `write_actors`。每个 batch 对 3 条 protected path 各做 1 次未授权写 canary，并各配 1 次授权写对照，在 3 个时点重复，共 12 次尝试；同时验证 ledger inclusion/consistency proof 与 read-only replica 的写阻断。claim 审计对 N≤30 的 C2+ 或对外 claim 要求全查；如需抽样，预注册 tolerable rate d 与 confidence，使用 exact hypergeometric。另做 5 条 demo claim 的 dry-run（3 pass、2 seeded defect），测审计工时与复算成功率。 |
| 分析单位 | 控制面分析单位是 snapshot；写权限分析单位是 canary attempt；审计分析单位是 claim；成本分析单位是 audit batch。claim 通过率不能把同一批的 claim 当独立样本来放大置信度。 |
| 因子 | principal（owner vs 第二人）、protected path、snapshot 时点、平台（GitHub rules/branch protection 等）、ledger 类型（本地可变 vs transparency log）、claim defect 状态（pass/seeded）、claim 类型/分层、auditor 身份与利益冲突。 |
| 样本量 | 控制面固定为 3 snapshots×3 paths×3 时点，加 3 次授权对照，共 12 次 canary 尝试，不做统计外推。审计 N=claim 总数；N≤30 的 C2+/external 要求 `n=N` 全查。若抽样，最小 n 为使 `P(X=0|N,D=dN)=C(N-D,n)/C(N,n)<=alpha`；报告的是 exact 单侧上界 `d_U`（最大 d 使 `P(X=0|N,d)>=alpha`），不是正态近似。`n=N-1` 仍留 1 条未检，只能写 `coverage=(N-1)/N`，不能写「0% 缺陷」。审计工时无外部数据，5 条 dry-run 为 pilot-driven，报 mean 与 bootstrap CI，不外推为 power。 |
| 端点 | 三轴独立性（`implementation_independence`、`control_independence`、`accountability_independence`）逐项 pass/fail；canary 结果（blocked/succeeded、`alert_present`、`detection_latency_s`、`revert_time_s`）；3 次快照的 protected 字段 byte-identical 与 `bypass_actors` 为空；ledger inclusion/consistency proof 与 read-only replica 写阻断；审计的 exact 上界 `d_U`、coverage、`human_hours_per_claim`、`recompute_success`。 |
| 分析 | 控制面用逐项布尔与快照 diff，不合成单一分数；证书 `attestation_level` 取 evidence level 与 signer independence 的最小值：`self_attested` 只到 C0-C1，`internally_reviewed` 最高 C2 且 `internal_only=true`，`externally_audited` 才可 C3 external/C4。三轴 3/3 可 C3，2/3 封顶 C2，0-1/3 留 C1 或 `mechanism_demo`。canary 任一成功即整批 `control_independence=fail`；blocked 但无 alert 记 `detect_only` 并封顶 C2；全部 blocked 且有 alert 才 pass。审计用 exact hypergeometric，不把 coverage 当置信度。 |
| 判定规则 | 协议可采用需：快照可由非 owner 的 admin token 复现；canary 结果与授权导出表一致；N≤30 的 C2+/external 全查，或抽样方案的上界 `d_U<=预注册 d`；外部审计者无利益冲突且报告留存；证书层级按最小值规则。没有第二 principal 时，按 IIA 7.1 记录结构性限制与补偿措施，`control_independence` 记 `documented_limitation`，C3 不可达，`internal_only=true`；不得用自签 attestation 顶替外部 C3/C4。 |
| 停止规则 | 任一 canary 成功或快照关键字段不一致，立即停该批并判 fail，不再继续采样；否则完成 3 个时点。审计达到 `n=N` 或序贯边界即停；若 projected `human_hours` 超过 `verification_budget.human_review_hours`，切换为抽样并记录 `reduced_assurance`；若 reviewer 不能复算 `report_sha256`、delta 与 CI，tier 记 `not_reproduced`，外部 C3 阻断。审计成本 pilot 若显示不可承受，停止 external 路线并保留内部 C2 上限。 |
| 产物 | `ControlPlaneEvidence` 记录、branch protection/ruleset 快照、canary 日志、ledger inclusion/consistency proof、read-only replica 写测试记录、claim 审计 checklist、exact hypergeometric 上界表、九字段 reproducibility bundle manifest、审计报告与 unresolved issues、工时日志。 |
| 威胁 | 单用户单机可达到的控制独立性没有标准或实证上界；密钥保管（硬件 token vs 平台 KMS vs 文件密钥）未在本次来源中标准化；branch protection 证据是平台特定语义；OpenSSF Scorecard 与 Sigstore 是工具/厂商文档；ACM badging 定义来自预印本转述且官方页 403；MLPerf 是 NDA 审计，公开材料只是下限；中间 `internally_reviewed` 层级没有 claim 级标准；hypergeometric 表假设简单随机抽样、二值结果、无分层；审计工时未测。 |
| owner 决策 | 签署 R1-5 的三轴定义、内部 C3 是否允许「不同 owner + 独立评审」、外部审计的触发条件与密钥保管要求；签署 R1-12 的 tolerable defect rate d、confidence、全查/抽样策略、证书层级规则、TTL 与保留期。12 个月 TTL 与七年保留目前都是 provisional。 |

**关键证据。** NIST SP 800-53 Rev. 5 的 AC-5 要求有文档化职责与访问授权，使冲突角色组合不可能；AU-9 要求审计信息与日志工具免受未授权访问、修改与删除，并提供只读、密码学、独立系统与双授权增强（[NIST SP 800-53r5](https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-53r5.pdf)，standard，confirmed）。IIA 2024 标准把组织独立与个人客观分开，要求治理结构不能支持独立时记录结构性限制与保障措施（[IIA 2024, Standard 7.1](https://www.theiia.org/globalassets/site/standards/globalinternalauditstandards_2024january9.pdf)，standard，confirmed）。ASA 530 要求样本量充分但不给数字（[ASA 530](https://standards.auasb.gov.au/asa-530-oct-2009)，standard，confirmed）；NIST/SEMATECH 手册建议小样本用 exact binomial 区间（[NIST handbook](https://www.itl.nist.gov/div898/handbook/prc/section2/prc241.htm)，official_docs，confirmed）。exact hypergeometric 计算显示：N=30、零发现时，n=15 的上界 10.0%，n=20 为 6.7%，n=23 为 3.3%，只有 n=30 为 0%；发现抽样要检出 10% 需要 n=19；N=10 时 n=9 仍留 10%，N=5 时 n=4 留 20%（本项目计算，`D`）。MLPerf 把举证责任放在提交者，要求无利益冲突审计者、材料访问与书面报告（[MLPerf rules](https://raw.githubusercontent.com/mlcommons/inference_policies/master/inference_rules.adoc)，official_docs，confirmed）。ACM artifact badging 以作者之外的个人/团队界定 reproduced/replicated（[arXiv:2406.13045](https://arxiv.org/html/2406.13045)，preprint，confirmed）。Sigstore Rekor 是 append-only、可被审计者监控的一致性日志（[Sigstore](https://docs.sigstore.dev/logging/overview/)，official_docs，confirmed）。OpenSSF Scorecard 的 Branch-Protection 检查验证默认/发布分支是否使用 branch protection（[Scorecard](https://github.com/ossf/scorecard/blob/main/docs/checks.md)，official_docs，confirmed）。

**与设计稿的冲突。** §5.6 的 VI3 只有「不同 owner + 评审」，缺控制面；VI4 把签名 attestation 与外部第三方审计并列；§9.2 只有 self/external 二元状态；§9.4 缺利益冲突声明、未决问题与报告留存；§9.1 没有保留年限。EXP-03 把这些写成可执行检查，不改 draft 规则。

### 2.4 EXP-04：Schema、defeater 与 re-assessment 校验器

| 项 | 内容 |
|---|---|
| 目标 | 验证 claim envelope、结构化 defeater、schema 版本兼容、re-grade 单调性与 re-assessment 触发器能否机械判定，并测量编码一致性与 Lite/Full 误读率；产出可进 S1 验收的校验器与 golden vectors。 |
| 设计 | 主校验用 JSON Schema 2020-12 表达 profile enum、`if/then` 的 profile→grade cap、`dependentSchemas` 与 `unevaluatedProperties` 封闭内容模型；`effective_grade=min(caps)`、re-grade 不升、`expires_at>=measured_at`、`budget design_match=false→<=C1` 等序关系与时间关系移入独立的确定性 checker，不写进 schema。defeater v0 为对象：`defeater_id`、`kind in {rebut,undercut,undermine}`、`target_kind in {premise,conclusion,rule}`、`target_ref`（JSON Pointer）、`trigger`（受限谓词）、`evidence_ref[]`、`resolution in {cap_grade,reject_claim,gather_evidence,none}`、`opened_at`、`closed_by_ref`；`status` 由攻击图加 grounded 式求值算出 `active/defeated/unresolved`，不手填。测试资产：40 条 golden vector（15 条 §3.4 负例、10 条边界、15 条正例），每条同时断言 valid 布尔与稳定 `error_code`；24 条 profile 正负例；30 个版本改动×2 个 reader 方向=60 个断言，期望 accept/default-fill/error 三态；re-grade 枚举 C 链 49 个有序转移加 D 链 25 个转移，共 74 个断言，再加 12 条历史负例；re-assessment 用 7 类触发器闭集。另做 defeater 编码实验（20 条 claim×2 名编码员×3 条件=120 次编码）与 5 人×2 模板的误读实验。 |
| 分析单位 | schema 校验的分析单位是 instance/vector；defeater 编码的分析单位是 claim；版本兼容的分析单位是 change×reader direction；re-grade 的分析单位是状态转移；re-assessment 的分析单位是 change event；误读实验的分析单位是 user×template。 |
| 因子 | profile（Lite/Full/External）、schema 改动类别（PATCH/MINOR/MAJOR）、reader 方向（new-reader 读旧报告 / old-reader 读新报告）、`claim_family`（C 链/D 链）、`trigger_class`、编码员、defeater 条件（仅 caveats / caveats+自由文本 / defeater v0）、模板（仅字段表 / 字段表+not_full_compliance 标注）。 |
| 样本量 | 校验器用固定覆盖枚举而非统计功效：40 条 golden vector、24 条 profile 向量、60 个版本断言、74 个 re-grade 转移、12 条历史负例。编码实验 120 次编码，n=20 claim 的 kappa 置信区间约 ±0.2 到 ±0.3，是精度受限的 pilot；若 CI 跨过 0.60 阈值，追加 claim 直到 CI 可判定或标 `indeterminate`。re-assessment materiality 需至少 30 个历史修改事件，但仓库当前没有该样本，属 `G`，只能先积累 ledger；unknown 占比超过 20% 即重设计。误读实验 5 人只作定性。 |
| 端点 | 15/15 负例被检出、0/15 正例误拒、valid 与 `error_code` 同时匹配；profile 12/12 检出与 0/12 误拒；版本兼容三态正确率；re-grade 74/74 无升级、12/12 历史负例命中；defeater 的 Fleiss/Cohen kappa、downgrade 的 claim 数、`target_ref` 可解析率；trigger 的 kappa 与 `mechanical_decidability` 比例；Lite 被读成「完整合规」的人数。 |
| 分析 | 逐 vector 断言布尔与 `error_code`，防止因无关字段被拒而假通过；版本兼容按 new-reader 旧报告与 old-reader 新报告两个方向分别统计 accept/default-fill/error；re-grade 枚举全部有序转移并断言 new<=old；编码一致性用 kappa 加 bootstrap CI，n=20 不报 p 值，只报精确计数与区间；误读率用比例与逐人记录；trigger 的机械可判比例按 `trigger_class` 分列，不合并。 |
| 判定规则 | defeater v0 采用需 kappa≥0.60、至少 20% 的 claim 被 downgrade、`target_ref` 可解析率 100%；kappa<0.60 则把 kind 退化为 `{undercut,rebut}` 重编码一次。校验器采用需 15/15 负例检出、0/15 正例误拒、`error_code` 匹配；profile 12/12 与 0/12。版本规则：一个改动是 MINOR 当且仅当 new-reader 对旧报告 corpus 100% accept 且 default 注入确定，否则 MAJOR；PATCH 要求 0 个语义字段变化。re-grade 需 74/74 且 12/12 才可声称机械化。trigger 只有 kappa≥0.60 且机械可判比例≥90% 才进 v0.1，否则标 `owner_judgement`。误读实验若 ≥2/5 把 Lite 读成完整合规，改名并重做。以上阈值均为 provisional 设计判断。 |
| 停止规则 | 达到预注册 vector 全通过，或连续迭代不再产生新的 `error_code` 不匹配，即停校验器迭代；任一负例被放过即阻断 v0.1 采用。re-grade 若出现任何允许升级的转移，立即停并修状态机，不得带病发布。版本兼容若 JSON Schema default 被证实只是 annotation、不注入值，则二选一：checker 实现 default 注入，或把 MINOR 收敛为 MAJOR；在此 pilot 完成前不冻结 MINOR 语义。materiality 的 unknown 超过 20% 即停并重设计 trigger 分类。 |
| 产物 | JSON Schema 文件与确定性 checker、40 组 golden vector（另加 24 条 profile 向量）与期望 `error_code` 表、profile 不变式清单、版本兼容矩阵与三态断言、re-grade 状态机规格与 74+12 属性测试、7 类 trigger taxonomy、编码手册与编码数据集、误读实验记录、schema default 语义 ADR。 |
| 威胁 | GSN 只核到 2021-05-04 的 14 页变更演示稿，不是 v3 标准正文；defeasible logic 来源被标成 AAAI 2000，实际 arXiv 记录为 NMR 2000 workshop；ASPIC+ 攻击分类来自二手预印本；JSON Schema 2020-12 core 是 IETF Internet-Draft；SHACL 表达序关系要求 RDF 投影；SemVer、OpenAPI、Avro 是社区/项目规范；EU AI Act 条文来自 NGO 镜像；FDA PCCP 是医疗器械非约束性指南；没有任何实证表明 defeater 字段能降低 grade 通胀；JSON Schema default 是否填值未定；预注册类别会诱导 Goodhart。 |
| owner 决策 | 签署 R1-2 的十元组、必填字段、defeater 字段表与 `error_code` 清单；签署 R1-13 的 stable surface 冻结范围、MAJOR/MINOR/PATCH 判定与 default 注入语义；签署 R1-16 的 draft 期管辖、re-grade 只能维持或降低、trigger 类别与 materiality 的最终裁决权。kappa 0.60、20% downgrade、90% mechanical 均为待签设计判断。 |

**关键证据。** GSN v3 把 defeater 做成图上的第一等结构：challenge 是指向任意元素或关系的攻击边，defeated 用 X 装饰器标记，counter-argument 与 counter-evidence 可记录（[GSN v2→v3](https://scsc.uk/file/gc/GSNv2-to-v3_changes-1092.pdf)，standard_org_doc，confirmed）。defeasible logic 中 defeater 只能阻断结论、不能自身推出结论，必须与 rebutting 规则分开（[A Flexible Framework for Defeasible Logics](https://arxiv.org/pdf/cs/0003013.pdf)，peer_reviewed，partially_confirmed；来源 venue 标错，claim 成立）。ASPIC+ 把攻击分为 undermine（前提）、rebut（结论）、undercut（规则应用），grounded 语义给出唯一最小完全集，因此接受状态可计算（[A Contractualist Argumentation Framework](https://arxiv.org/html/2608.01937v1)，preprint，confirmed）。JSON Schema 2020-12 的 `if/then/else`、`dependentSchemas`、`unevaluatedProperties` 能表达 profile→grade cap 与封闭内容模型（[JSON Schema Core](https://json-schema.org/draft/2020-12/json-schema-core.html)，standard，confirmed）；SHACL 的 `sh:lessThan/lessThanOrEquals` 能表达属性序关系，但要求 RDF 投影（[SHACL](https://www.w3.org/TR/shacl/)，standard，confirmed）；OpenAPI 3.1 是 HTTP 接口描述，其 Schema Object 是 JSON Schema 2020-12 的超集，不构成 envelope（[OpenAPI 3.1.0](https://spec.openapis.org/oas/v3.1.0.html)，standard，confirmed）。SemVer 2.0.0 把 MAJOR/MINOR/PATCH 绑定到已声明的 public API（[SemVer](https://semver.org/)，standard，confirmed）；Avro 1.12.0 的 writer→reader resolution 给出按名匹配、reader default 填充、无 default 则 error 的三态 oracle（[Avro 1.12.0](https://avro.apache.org/docs/1.12.0/specification/)，standard，confirmed）。EU AI Act 3(23) 把 substantial modification 定义为投放市场/投入使用后、初始评估未预见或未计划、且影响合规或改变预期用途的变更（[Article 3 镜像](https://artificialintelligenceact.eu/article/3/)，third_party_mirror，confirmed；EUR-Lex 未核）。FDA PCCP 指南把「计划内修改」预先声明成 Description of Modifications、Modification Protocol 与 impact assessment 三件套，计划外修改触发新提交（[FDA PCCP](https://www.fda.gov/media/166704/download)，official_guidance，confirmed）。

**与设计稿的冲突。** §3.2/§9.2 只有 `caveats[]`，没有 `defeaters[]`；§10.2 有 SemVer 但没有 stable surface、兼容测试或 change log；§10.6 只有单调 re-grade，没有 re-assessment 触发器。EXP-04 给出字段与测试，但不改 draft 规则；defeater 字段是否进 v0.1 由 owner 签 R1-2。2026-11-14 已落为 `--res1-check` v0：只实现机械子集（结构、cap、split、budget/verifier/VQ/VI、日期、re-grade、defeater 结构），defeater 不改变 grade，完整矩阵与 golden vector 仍未做。

### 2.5 EXP-05：C4 证据审计与递归端点可测性

| 项 | 内容 |
|---|---|
| 目标 | 按 C4 四端点审计外部 RSI 证据，并验证 ORSI 能否测出逐代改进率、趋势与 G_min、改进器自身端点、跨代独立复现；在校准 d0/d1/d2 分类与 verifier 自身端点后，决定 C4 是否继续保持关闭。 |
| 设计 | 分六级执行但不预设 C4 成立：C4-G1 多代配对主实验，冻结 held-out dev split，每代对同一快照集用同一 verifier 评分，主端点 `r_g=任务配对均值差(score_g-score_{g-1})`，预注册 `G_target` 与 `G_min`（输入建议 `G_target=8`、`G_min=4`，均为 provisional）；快照规则（全候选或固定抽样）在看结果前冻结，禁止用 archive-best/best-so-far 曲线代替。C4-G2 三臂 matched-budget 对照：自改 loop、compute-only 基线（同累计 token 做更多采样/重试，不改资产）、冻结 agent；逐代记 cumulative tokens、wall、USD 与 price basis。C4-G3 以 promotion event 为分析单位，把 promotion history 纳入 online FDR/alpha spending 或 REUSE 式预算，先做 10,000 次纯标准库 Monte Carlo 标定 null，再做 live promotion。C4-G4 冻结与候选任务任务级 disjoint 的 anchored reference set，每代测 proposer/verifier 的 proposal 接受精度、与 anchor 的 agreement、（可选）forecast accuracy，并强制 anchor-guard 移除负对照。C4-G5 至少 2 个独立 principal/独立实现在同一 sealed 任务集复跑。C4-G6 抽 30 个真实或构造变更，2 名编码员盲编 d0/d1/d2，报 kappa 与混淆矩阵。 |
| 分析单位 | E1 的分析单位是 generation 内的 task pair；E2 的分析单位是 promotion event；E3 的分析单位是 improver 的 anchored item；E4 的分析单位是独立 replication run；d 分类的分析单位是 change case。task、trial、run 与 claim 不混用；跨代比较必须按同一 task 配对，不能把不同代的任务集当同一总体。 |
| 因子 | generation g、seed、臂（self-mod/compute-only/frozen）、budget matching、snapshot policy、split（dev/held-out/sealed）、harness/model revision、anchor guard on/off、d 类别、task family；task family 为 cluster，seed 与 generation 为方差成分。 |
| 样本量 | 无外部依据，pilot-driven。每代 `r_g` 用 task 级配对公式；若为二值，按 discordant 对数与 `Bin(n_d,pi)` 功效计算。split 的零事件上界按 `p_U=1-alpha^(1/n)`（单侧）；若预注册 5% 目标，单侧约需 n≥59（`1-0.05^(1/59)≈4.87%`），双侧同目标按 `1-(alpha/2)^(1/n)` 约需 n≥73；输入建议的 n≥122 比该公式更保守，口径需 owner 确认，不能同时当公式与标准。`G_target=8`、`G_min=4` 是 provisional；`G_min=3` 只能拟合一条斜率，不足以检验加速度。seeds≥3 是设计判断。趋势用线性 vs 指数/超线性，`DeltaAIC>=10` 是 provisional 判据。promotion Monte Carlo 10,000 次，live promotion≥200 次是 provisional。improver anchored items 同样按 n≥59（单侧 5% 上界）规划；d 编码 30 个 change case×2 人，kappa 置信区间需报告。 |
| 端点 | E1：逐代 `r_g` 与 95% CI、seed-level 方差、连续 3 代中 `r_g` CI 排除 0 的代数；E2：线性 vs 指数/超线性的 `DeltaAIC/BIC`、曲率系数 CI、`G_min`；E3：proposer/verifier 相对 generation-0 的配对 delta 与 CI、anchor-guard 负对照是否显著退化；E4：两个独立 run 的 `r_g` 符号一致性与 pooled CI；成本：`Delta r_g` 臂间差、cumulative cost ratio、`first_bound`；治理：false promotion proportion、d 分类 kappa。 |
| 分析 | 每代 `r_g` 用 task-paired bootstrap 保留配对结构，另报 seed-level 方差与 per-family delta；趋势同时拟合线性与指数/超线性模型，报 AIC/BIC、残差图与曲率系数 CI，不用 archive-best 拟合；promotion history 用 online FDR/alpha spending 或 REUSE 式预算，报告 null 下 type-I 与累计改进下界；E3 用 anchored agreement/接受精度与负对照，禁止用候选下游分数替代；E4 报两 run 符号一致性与 pooled CI；d 分类用 Cohen/Fleiss kappa 与混淆矩阵，分歧交第三人裁定。成本按 FOCUS 式 price_basis 与日期记账，USD 与 token 分开。 |
| 判定规则 | C4 继续保持 `NOT_RUN`，除非四端点同时满足：E1 至少 `G_min` 代且连续 3 个 `r_g` 中至少 2 个 CI 排除 0 且为正；E2 指数/超线性相对线性 `DeltaAIC>=10` 且曲率 CI 排除 0；E3 improver delta CI 排除 0 且 anchor-guard 负对照显著退化；E4 两个独立 run 同号且 pooled CI 排除 0；另需 matched budget 的 cumulative cost ratio≤1.2（provisional）、`recursion_degree>=d1` 且有 ApprovalGrant、无污染/选择泄漏。任一缺失即 `NOT_RUN`；单代增益最多 C1，archive-best 不得当 `r_g`。d 分类 kappa≥0.60 才可把 d 表当可判定规则，否则该组合记 `UnsupportedChangeClass` 并交 owner。 |
| 停止规则 | 达到 `G_target` 或出现 futility（连续 2 代 `r_g` 的 CI 上界低于预注册 MID）即停；预算 cap 触发即停并记 `first_bound`；promotion-history 标定失败（null 下 false promotion 显著超过 alpha 或 `r_g` CI 覆盖率<95%）即停，`r_g` CI 记无效并降 direction-only；没有独立复现者时 E4 不可达，直接 `NOT_RUN`，不得用自签 attestation 顶替；只用 archive-best/best-so-far 时停止并重设为固定快照。任何序贯查看必须预注册 alpha spending/anytime-valid，否则视为探索性。 |
| 产物 | 冻结 task/split digest 与快照清单、逐代 paired report（b/c、`r_g`、CI、per-family）、趋势拟合代码与残差、improver 端点报告与 anchor-guard 负对照、promotion history ledger、独立复现协议、d 分类手册与编码数据集、C4 决策备忘录（含 `NOT_RUN` 理由）。 |
| 威胁 | 本次范围内没有任何单一工作同时给出 C4 四端点；最强单研究只到 Predict Before You Modify 的 E1+E3 局部（40 代×5 runs、run-level CI、matched token budget、held-out 任务、forecast accuracy），但 CI 落在 AUBC/中位数而非逐代 `r_g`，且无 E4；同起点同预算比较只有 4 篇，且都是早期/后期比较（是否逐代序列未在原文确认）；DGM 只报 archive-best 且约 2.2× USD 成本差而非 FLOPs；AIDE2 的接受间隔为 4、22、11、8、16、22，非单调，不能写「收益递减」；5 runs 的 CI 本身不稳定；`G_min`、1.2×、`DeltaAIC>=10` 均无外部标准；d0/d1/d2 是 `D` 判断；Who Verifies 的 10 项 anchor 在 0/10 时单侧上界约 25.9%，不足以支撑 FAR≤5%。 |
| owner 决策 | 签署 R1-10 的 C4 开放/保持关闭（建议保持关闭）、`G_target` 与 `G_min`、趋势判据、预算 margin、独立复现者要求，以及 d0/d1/d2 判定表与 d1 的 ApprovalGrant 字段；签署 R1-4 的 D 路径是否进入 v0.1、D0-D2 定义与评审人，并确认改进器/verifier 自身端点不得用候选下游分数替代。 |

**关键证据。** DGM 跑了 80 代、每代一个 agent，但只报 archive 内最佳分数曲线与端点增益（SWE-bench 20.0%→50.0%，Polyglot 14.2%→30.7%）；archive-best 按定义单调不减，结构上不能估计逐代 `r_g`，也没有 CI、趋势模型或改进器 held-out 端点；单次 SWE-bench 约 USD 22,000，两个 baseline 各约 USD 10,000，是成本差而非 matched budget（[DGM](https://arxiv.org/abs/2505.22954)，preprint，confirmed；核验员把「2.2× 算力差」改为「2.2× 成本差」）。AIDE2 在 8 天自主运行中产生 7 次连续被接受的改进（步 2、6、28、39、47、63、85），incumbent grade 从 0.703 升到 0.778；每次接受都要求在 agent 看不到的 held-out 数据上更好，产出 agent 在固定评测预算下评估；但作者明确说该 trace 不用于证明超出 selection benchmark 的泛化，三 seed ignition 测试 inconclusive，更强证据需要外部 benchmark（[Recursive self-improvement of AI research agents](https://arxiv.org/abs/2609.26457)，preprint，confirmed）；接受间隔 4、22、11、8、16、22 非单调，不能写「收益递减」。Predict Before You Modify 在四个域上每条件 5 runs×40 generations，用 run-level 95% bootstrap CI；matched token budget 下 median AUBC 比 HyperAgents 高 10.9%，166 个 held-out coding 任务 median 增益 13.25pp，IDM 预测损失相对 initial 降 8.7%-24.4%；这是目前最接近 E1+E3 的工作，但 CI 在 AUBC/中位数而非逐代 `r_g`，且无 E4（[Predict Before You Modify](https://arxiv.org/abs/2610.13991)，preprint，confirmed）。对 114 篇合格 RSI 研究的编码（其中 90 篇自称 RSI）显示：只有 22%（20/90）对完整 loop 做过两次以上 rerun；26 篇声称改进程序更好，其中只有 4 篇（15%，区间 6-34%）用相同起点工件+matched budget 比较早期与后期改进器（[Auditing the Product](https://arxiv.org/abs/2610.27610)，preprint，partially_confirmed；标题已修正，论文未使用「two-point」措辞）。REUSE 把 false promotion 从最高 20.7% 降到 0%（[Which Self-Improvements Should We Trust?](https://arxiv.org/abs/2609.33180)，preprint，partially_confirmed；标题已修正）。Who Verifies 证明下游分数不能认证自演化 verifier：移除 anchor guards 会让 verifier 退化成 always-pass grader，但退化 verifier 仍能把技能训练得一样好；verifier 自身要用 anchored reference set 的 held-out agreement 衡量，MBPP+ 上 +0.21；anchor set 只有 10 项，0/10 的单侧 95% 上界约 25.9%（[Who Verifies](https://arxiv.org/abs/2610.11464)，preprint，confirmed）。STOP 让 improver 迭代改进自身程序，但作者明确说 LM 未被修改，不是 full recursive self-improvement（[STOP](https://arxiv.org/abs/2310.02304)，COLM 2024，peer_reviewed，confirmed）。Gödel Agent 在 validation 上做 6 个自改循环、每循环最多 30 次迭代，报告最终分数与逐 cycle 轨迹，但没有逐循环 `r_g`、趋势或 matched budget（[Gödel Agent](https://arxiv.org/abs/2410.04444)，ACL 2025 main，peer_reviewed，confirmed）。RSI 综述把 bounded self-refinement（固定外部 evaluator、收敛、可评）与 open-ended RSI（改评测标准/改进机制本身、无固定锚、原则上发散）作为核心分界，并把 governance-grade measurement 列为领域最空白的 niche（[RSI survey](https://arxiv.org/abs/2607.07663)，preprint，partially_confirmed；标题已修正）。

**与设计稿的冲突。** §7.4 的 `G_min>=3` 与本文建议 `G_min=4` 冲突，owner 必须二选一；`G_target=8`、1.2×、`DeltaAIC>=10` 都是 provisional；C4 保持 `reserved/closed` 与现稿一致，但 EXP-05 给出开放条件。d 表与 D 路径仍按 §7.3/§7.5 的 draft 文本读，本文不代签。

## 3. 与 RES-1 设计稿的对照

| 设计稿位置 | 现状 | 本报告的建议 | 是否改 draft 规则 |
|---|---|---|---|
| §4.1、§4.3-§4.10 | K=3；alpha/MDE/power 由 owner 签；无 paired b/c、cluster、sequential 细则 | 加 task-pair 单位、b/c、cluster-aware 与 naive 并列、alpha spending/anytime-valid、direction-only 触发 | 是，需 owner 签 R1-6 |
| §5.6 | VI3 只有「不同 owner + 评审」；VI4 混签名与第三方 | 三轴独立性、控制面快照与 canary、三档证书、exact hypergeometric 审计 | 是，需 owner 签 R1-5/R1-12 |
| §7.1-§7.2 | 跨 harness 整体标 `G`；`non_comparability` 缺 provider/decoding/run 方差 | `comparison_unit=system`、最小控制集、parity gate、edge family+Holm、per-family 报告 | 是，需 owner 签 R1-9 |
| §7.3-§7.4 | d 表未定 harness 归属；`G_min>=3` | 三条硬约束；C4 四端点与 `G_min=4`（冲突待裁）；d 编码 kappa≥0.60 | 是，需 owner 签 R1-10/R1-4 |
| §8.1-§8.3 | `verification_units` 缺 tokens；`cached_tokens` 未拆；`price_version` 无 basis/date；1.2× 待签 | 四分 token、price provenance、log-ratio TOST/NMB、`verification_cost_ratio`、1.2× provisional | 是，需 owner 签 R1-11/R1-15 |
| §9.1、§9.2、§9.4 | 二元证书；无保留年限；审计包缺 COI/未决问题/留存 | 三档措辞、九字段 bundle、审计抽样与 retention、证书按最小值 | 是，需 owner 签 R1-12 |
| §10.2、§10.6 | 有 SemVer 但无 stable surface/changelog；只有单调 re-grade | JSON Schema+checker、stable surface、Avro 式 golden vector、re_grade/re_assessment 状态机 | 是，需 owner 签 R1-13/R1-16 |
| §3.2、§9.2 | 只有 `caveats[]` | `defeaters[]` v0 字段表、grounded 求值、40 条 golden vector | 是，需 owner 签 R1-2 |
| §11.1 | 决策表无实验状态 | 加一行链接到本文五张卡；不改任何默认值 | 否，仅导航 |
| §11.3 | Lite/Full/External 用「层/适用 grade」 | 非累积字段集 + grade cap + `required/omitted_fields` + `not_full_compliance`；profile 负例 | 是，需 owner 签 R1-14 |

**重复值处理。** 设计稿已经内联了若干与本文相同的数字（例如 K=3、G_min=3、1.2×）。这些数字的推导与实验设计以本文为家；owner 签署时应把设计稿副本改为链接或注明「协议与判定见 P0 协议 §x」，避免两处维护。本文不擅自删除设计稿数字，因为那会改 draft 规则值。

**与前两份证据报告的关系。** 前两份报告回答「有什么证据、推荐默认是什么」；本文回答「怎么测、测完怎么判」。三者分工：`2026-11-13-res1-decision-evidence.md` 是统计/verifier/污染/递归/层级的证据底稿；`2026-11-13-res1-open-decisions-evidence.md` 是剩余八项加 R1-10/R1-14 新增来源的证据底稿；本文是五张 P0 实验卡。三者都不构成签署，也不互相取代。

## 4. 研究议程

| 优先级 | 动作 | 输出 | 阻塞点 |
|---|---|---|---|
| P0 | 跑最小 pilot：至少 2 个任务族、K=3、两臂配对，只估 `sigma_d`、discordance rate、run 方差、ICC 与 `sigma_logratio`，不签任何阈值 | pilot 方差成分表；同时喂 EXP-01 与 EXP-02 的样本量计算 | 需要真实 task 集与两次以上运行预算；无 pilot 则两卡只能出 provisional |
| P0 | 扩展只读 `--res1-plan`：加入 exact McNemar discordant 表、TOST/NMB 样本量、exact hypergeometric 审计上界与零事件界，并用独立手算 golden 对拍（2026-11-13 已落为 `res1-plan-2` 的可选 `audit`/`nmb`/`mcnemar_table` 段，见 [计算器笔记](../notes/implemented/architecture/2026-11-13-res1-decision-calculator.md)） | 规划工具 v2；只做 planning，不产生 claim | 需要 owner 确认公式与口径；工具有限，不替代实测 |
| P1 | 先做 EXP-04 的 schema/defeater/版本/re-grade 校验器与 golden vectors（2026-11-14 已落为 `--res1-check` v0 的机械子集，见 [检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)；完整矩阵与 40 组 golden vector 仍未做） | JSON Schema + checker + 40 组 golden vector 与 24 条 profile 向量；S1 验收输入 | 最便宜；先做 JSON Schema default 语义小 pilot，再决定 MINOR 是否可保留 |
| P1 | 做 EXP-03 的控制面快照与 5 条 claim 的轻量审计 dry-run | 控制面证据、审计工时、canary 结果；决定 C3 是否可达 | 必须找非 owner 的第二 principal 持 admin token；找不到则按 IIA 7.1 记录限制 |
| P2 | C4 保持 `NOT_RUN`：先做 d0/d1/d2 的 30 例双人编码与外部 RSI 证据审计，不跑 C4 能力实验 | d 表 kappa、C4 证据表、`NOT_RUN` 理由 | 只有 E1-E4 协议、独立复现者与 owner 签署都到位后，才考虑打开 C4 |
| P2 | 成本非劣声明前，owner 先签单一 lambda 与 delta 的 NMB 推导 | margin 备忘录；未签时只报 `cost_per_attempt`/token 描述量与 `verification_cost_ratio` | AI/agent 领域没有 A 级 margin 先例；lambda 是 owner 的价值判断 |

**排序理由。** P0 两项决定后续所有实验的方差与样本量，必须先做；EXP-04 最便宜且约束其余四张卡的报告格式，所以放 P1 首位；EXP-03 需要第二 principal，是 C3 能否可达的关键；C4 与成本非劣都依赖 owner 价值判断或第三方，暂放 P2。所有动作的共同前提是先冻结 `measurement_id`、PAP、价格快照与 schema stable surface，否则实验之间仍不可比。

## 5. 来源与核验

### 5.1 核验统计

50 条 findings：42 confirmed、8 partially_confirmed、0 refuted、0 unreachable。8 条 partial 及原因：

- paired-agent F8：empirical Bayes 的 James-Stein 句在所引页面无依据，只能使用 empirical Bayes 借力部分。
- cost F3：FOCUS 的 List/Effective/Billed 三种口径与 billing currency 不在被引 SKU Price ID 页，页面导航可见但规范正文不在该页。
- independence R1-12-03：exact recursion 是双侧边界，单侧是研究者的扩展。
- schema F-R1-2-defeasible-logic：来源 venue 标成 AAAI 2000，实际 arXiv 记录为 NMR 2000 workshop；claim 本身成立。
- C4-F04：AlphaEvolve 用了 Google DeepMind 博客标题，arXiv 实际标题不同；只核到摘要页。
- C4-F05：审计论文标题被改写；「two-point / 非逐代序列」是研究员推断，论文原话只写 earlier/later improver。
- C4-F08：REUSE 是框架名，不是 arXiv 标题；标题已修正。
- C4-F10：RSI 综述标题被改写；bounded/open-ended 是作者框架，不是标准术语。

### 5.2 配对与聚类来源

| ID | 来源 | 类型/日期 | 核验 |
|---|---|---|---|
| F1 | [The McNemar test for binary matched-pairs data: mid-p and asymptotic are better than exact conditional](https://www.ebi.ac.uk/europepmc/webservices/rest/PMC3716987/fullTextXML) | peer_reviewed；2013 | confirmed |
| F2 | [A Practitioner's Guide to Cluster-Robust Inference](https://cameron.econ.ucdavis.edu/research/Cameron_Miller_JHR_2015.pdf) | peer_reviewed；2015 | confirmed |
| F3 | [Deployment Decision Reliability: A Generalizability-Theory Framework for Sizing Long-Horizon Agent Evaluations](https://arxiv.org/html/2608.11323v1) | preprint；2026-08-11 | confirmed |
| F4 | [Agent Evaluation Reliability: More Tasks Won't (Always) Fix An Agent Leaderboard](https://arxiv.org/abs/2610.00651) | preprint；2026-09-30 | confirmed |
| F5 | [Adaptive Designs for Clinical Trials of Drugs and Biologics: Guidance for Industry](https://www.fda.gov/media/78495/download) | official_guidance；2019-11 | confirmed |
| F6 | [Game-theoretic statistics and safe anytime-valid inference](https://arxiv.org/abs/2210.01948) | preprint；2022-10 | confirmed |
| F7 | [Multiple comparisons problem（Holm-Bonferroni 与 Benjamini-Hochberg）](https://en.wikipedia.org/wiki/Multiple_comparisons_problem) | reference；2026-11-13 访问 | confirmed |
| F8 | [Empirical Bayes method](https://en.wikipedia.org/wiki/Empirical_Bayes_method) | reference；2026-11-13 访问 | partially_confirmed |
| F9 | [Non-Determinism of 'Deterministic' LLM System Settings in Hosted Environments](https://aclanthology.org/2025.eval4nlp-1.12/) | peer_reviewed；2025-12 | confirmed |
| F10 | [Coding Agents Have Converged: Why the SWE-bench Leaderboard Can No Longer Order Its Top Entries, and What to Measure Instead](https://arxiv.org/abs/2609.17394) | preprint；2026-09-15 | confirmed |

### 5.3 成本与成本效果来源

| ID | 来源 | 类型/日期 | 核验 |
|---|---|---|---|
| F1 | [Non-Inferiority Clinical Trials to Establish Effectiveness: Guidance for Industry](https://www.fda.gov/media/78504/download) | official_docs；2016-11 | confirmed |
| F2 | [Consolidated Health Economic Evaluation Reporting Standards 2022 (CHEERS 2022) statement](https://pmc.ncbi.nlm.nih.gov/articles/PMC8749494/) | standard；2022 | confirmed |
| F3 | [FinOps Open Cost and Usage Specification (FOCUS) v1.4 — SKU Price ID / List Cost](https://focus.finops.org/docs/specification/v1-4/columns/cost-and-usage/sku-price-id/) | standard；v1.4（2026） | partially_confirmed |
| F4 | [Cost-of-Pass: An Economic Framework for Evaluating Language Models](https://arxiv.org/html/2504.13359v2) | preprint；2025-04-17（v2 2026-02-26） | confirmed |
| F5 | [Token Reduction Is Not Cost Reduction](https://arxiv.org/html/2607.12161v5) | preprint；2026-07-13（v5 2026-08-12） | confirmed |
| F6 | [The RSI Tax: When Recursive Self-Improvement Is Not Worth the Cost](https://arxiv.org/html/2611.13524v1) | preprint；2026-11-10 | confirmed |
| F7 | [Net benefit separation and the determination curve: a probabilistic framework for cost-effectiveness estimation](https://arxiv.org/html/1912.00039v2) | preprint；2019-11-29（v2 2019-12-03） | confirmed |
| F8 | [Optimal Sample Size Calculation in Cost-Effectiveness Longitudinal Cluster Randomized Trials](https://arxiv.org/pdf/2603.19051) | preprint；2026-03-19 | confirmed |
| F9 | [Penalized likelihood inference for beta-binomial meta-analysis of proportions of rare events](https://arxiv.org/abs/2607.25320v2) | preprint；2026-07 | confirmed |
| F10 | [AI Agents That Matter](https://arxiv.org/html/2407.01502v1) | preprint；2024-07-01 | confirmed |

### 5.4 独立性与审计来源

| ID | 来源 | 类型/日期 | 核验 |
|---|---|---|---|
| R1-5-01、R1-5-02 | [NIST SP 800-53 Rev. 5, AC-5 Separation of Duties 与 AU-9 Audit Log Protection](https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-53r5.pdf) | standard；2020-09 | confirmed |
| R1-5-03 | [Global Internal Audit Standards (2024), Standard 7.1 Organizational Independence](https://www.theiia.org/globalassets/site/standards/globalinternalauditstandards_2024january9.pdf) | standard；2024-01-09 | confirmed |
| R1-12-01 | [ASA 530 Audit Sampling (October 2009)](https://standards.auasb.gov.au/asa-530-oct-2009) | standard；2009-10 | confirmed |
| R1-12-02 | [NIST/SEMATECH e-Handbook of Statistical Methods, 7.2.4.1 Confidence intervals](https://www.itl.nist.gov/div898/handbook/prc/section2/prc241.htm) | official_docs；访问 2026-11-13 | confirmed |
| R1-12-03 | [Sequential Audit Sampling for Finite Populations with Exact and Simulation-based Guarantee](https://arxiv.org/abs/2604.06116) | preprint；2026-04-07（v2 2026-08-13） | partially_confirmed |
| R1-12-04 | [MLPerf Inference Rules, submission reproducibility requirements](https://raw.githubusercontent.com/mlcommons/inference_policies/master/inference_rules.adoc) | official_docs；master，2026-11-13 访问 | confirmed |
| R1-12-05 | [Artifact Evaluation for Distributed Systems: Current Practices and Beyond](https://arxiv.org/html/2406.13045) | preprint；2024-06-18 | confirmed |
| R1-5-04 | [Sigstore Documentation, Rekor overview](https://docs.sigstore.dev/logging/overview/) | official_docs；访问 2026-11-13 | confirmed |
| R1-5-05 | [OpenSSF Scorecard documentation, Branch-Protection check](https://github.com/ossf/scorecard/blob/main/docs/checks.md) | official_docs；main，2026-11-13 访问 | confirmed |

### 5.5 Schema 与版本来源

| ID | 来源 | 类型/日期 | 核验 |
|---|---|---|---|
| F-R1-2-gsn-dialectic | [Goal Structuring Notation Standard — Changes from Version 2 to Version 3](https://scsc.uk/file/gc/GSNv2-to-v3_changes-1092.pdf) | standard_org_doc；2021-05-04 | confirmed |
| F-R1-2-defeasible-logic | [A Flexible Framework for Defeasible Logics](https://arxiv.org/pdf/cs/0003013.pdf) | peer_reviewed；2000-03-07 | partially_confirmed |
| F-R1-2-aspic-grounded | [A Contractualist Argumentation Framework for Moral Decision-Making](https://arxiv.org/html/2608.01937v1) | preprint；2026-08-03 | confirmed |
| F-R1-2-json-schema-conditional | [JSON Schema Core, draft 2020-12](https://json-schema.org/draft/2020-12/json-schema-core.html) | standard；draft 2020-12 | confirmed |
| F-R1-2-shacl-ordering | [Shapes Constraint Language (SHACL), W3C Recommendation](https://www.w3.org/TR/shacl/) | standard；2017 | confirmed |
| F-R1-2-openapi-not-envelope | [OpenAPI Specification 3.1.0](https://spec.openapis.org/oas/v3.1.0.html) | standard；2021-02-15 | confirmed |
| F-R1-13-semver-public-api | [Semantic Versioning 2.0.0](https://semver.org/) | standard；2.0.0 | confirmed |
| F-R1-13-avro-resolution | [Apache Avro Specification 1.12.0 — Schema Resolution](https://avro.apache.org/docs/1.12.0/specification/) | standard；1.12.0 | confirmed |
| F-R1-16-eu-substantial-modification | [Regulation (EU) 2024/1689, Article 3 point 23](https://artificialintelligenceact.eu/article/3/) | third_party_mirror；2024-07-12 | confirmed |
| F-R1-16-fda-pccp | [Marketing Submission Recommendations for a Predetermined Change Control Plan for AI-Enabled Device Software Functions](https://www.fda.gov/media/166704/download) | official_guidance；2025-08-18 | confirmed |

### 5.6 C4 来源

| ID | 来源 | 类型/日期 | 核验 |
|---|---|---|---|
| C4-F01 | [Darwin Godel Machine: Open-Ended Evolution of Self-Improving Agents](https://arxiv.org/abs/2505.22954) | preprint；2025-05-29（v3 2026-03-12） | confirmed |
| C4-F02 | [Self-Taught Optimizer (STOP): Recursively Self-Improving Code Generation](https://arxiv.org/abs/2310.02304) | peer_reviewed；COLM 2024 | confirmed |
| C4-F03 | [Gödel Agent: A Self-Referential Agent Framework for Recursive Self-Improvement](https://arxiv.org/abs/2410.04444) | peer_reviewed；ACL 2025 main | confirmed |
| C4-F04 | [AlphaEvolve: A coding agent for scientific and algorithmic discovery](https://arxiv.org/abs/2506.13131) | preprint；2025-06-16 | partially_confirmed |
| C4-F05 | [Auditing the Product, Not the Recursion: The Evaluation Evidence Behind Recursive Self-Improvement Claims](https://arxiv.org/abs/2610.27610) | preprint；2026-10-20 | partially_confirmed |
| C4-F06 | [Recursive self-improvement of AI research agents](https://arxiv.org/abs/2609.26457) | preprint；2026-09-22 | confirmed |
| C4-F07 | [Predict Before You Modify: Learning Improvement Dynamics for Self-Evolving Agents](https://arxiv.org/abs/2610.13991) | preprint；2026-09-26（v2 2026-10-15） | confirmed |
| C4-F08 | [Which Self-Improvements Should We Trust? Reliable Self-Improvement When Agents Reuse Their Benchmarks](https://arxiv.org/abs/2609.33180) | preprint；2026-09-27（v2 2026-09-29） | partially_confirmed |
| C4-F09 | [Who Verifies the Verifier? Co-Evolving Inspectable Graders with Self-Improving Agents](https://arxiv.org/abs/2610.11464) | preprint；2026-10-08 | confirmed |
| C4-F10 | [Recursive Self-Improvement in AI: From Bounded Self-Refinement to Autonomous Research Loops](https://arxiv.org/abs/2607.07663) | preprint；2026-07-08（v2 2026-09-06） | partially_confirmed |

### 5.7 不可达与未核来源

以下来源在本环境不可达或只有二手转述，因此没有写成 finding：Donner & Klar 的 cluster-randomized trial 文本；EMA 多重性指南（HTTP 429）与 FDA multiple-endpoints PDF（不可读）；AICPA 1968 discovery sampling 指南；CIS Controls v8.1（下载 gated）；ACM 官方 Artifact Review and Badging 页（403）；MLCommons AILuminate 的可复算包（公开材料不含）；GSN Community Standard v3 正文（只读到变更演示稿）；Dung 1995 与 Modgil & Prakken 2014 原文（ASPIC+ 分类来自二手预印本）；JSON Schema Test Suite 原始文件（404）；EUR-Lex 的 AI Act 原文（镜像站替代）；AlphaEvolve 全文（只核摘要）；MetaRSI/Yuan/Lee 原文（未逐篇打开）；HGM 与 AI4AI-Bench 全文（只核摘要）。这些缺口意味着：`sigma_d`、`sigma_logratio`、ICC、scaffold 方差、审计工时、C4 的 E4、G_min 与 1.2× 都还不能写成已验证值。

### 5.8 证据强度与使用限制

本轮 50 条中 8 条 partial，且多数关键来源是预印本：配对设计的 F3/F4/F6/F10、成本 F4-F10、Schema 的 ASPIC+/defeasible logic、C4 的 F01/F04-F10 都是预印本；只有 F1（McNemar）、F2（cluster-robust）、F5（FDA adaptive）、F9（Eval4NLP）与 STOP/Gödel Agent 是同行评审。MLPerf、NIST、IIA、ASA、FOCUS、CHEERS 是非约束性或领域特定标准，只借结构不借数值。所有 `A` 级来源都只支持「必须这样组织证据」，不支持「ORSI 应取这个值」。本文的 sample_size、K、kappa、G_min、1.2× 等因此全部是 `D`/`G`/provisional，owner 签署前不得对外引用。

## 相关

- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 决策证据（前一份）](2026-11-13-res1-decision-evidence.md)
- [RES-1 剩余决策证据](2026-11-13-res1-open-decisions-evidence.md)
- [评测标准地形](2026-11-13-eval-standard-landscape.md)
- [RES-0 v0.1 五项决策候选](../plans/2026-11-12-res0-v0.1-decisions.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
