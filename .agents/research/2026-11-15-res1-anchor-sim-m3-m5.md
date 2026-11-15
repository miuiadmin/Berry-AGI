# RES-1 anchor 仿真 M3/M4/M5：family 聚集、单点灾难与 run 噪声的设计提案

Type: survey
Status: current
Updated: 2026-11-15

一句话说明：在现有 `--res1-anchor-sim` 的共享骨架上给出 M3/M4/M5 的生成过程、参数、范围、anchor 选择、解析极限、schema 扩展、测试与验收，并逐项列出未签的 owner 决策；本文只做设计，没有运行仿真、没有实测数据，也没有签署任何参数。

## 0. 问题、方法与边界

### 0.1 问题

S2 pilot 的 C1 网格把 M1-M5 定义为同一组注入假设里的五个退化机制，但仓内 `--res1-anchor-sim` 只实现 M1 `independent` 与 M2 `fixed_k`（[离线 pilot 构造](2026-11-15-res1-offline-pilot-construction.md) §2.9、[anchor-sim 笔记](../notes/implemented/architecture/2026-11-15-res1-anchor-sim.md)）；M3「family 集中」、M4「单点灾难」、M5「run-noise」目前只有名字，没有生成过程、分布族、参数范围或 anchor 选择语义。现有 request 也只有 `independent(q)` 与 `fixed_k(k)`，没有 universe N、family F、selection、run K 或 aggregation，因此三个模型的定义全部只能作为 inferred 设计提案，不能冒充已签规格。

没有这一层，52+24 golden 无法写、cell 无法解释、M3-M5 也无法与 M1/M2 在同一 `(n, δ, rule)` 网格上比较；更实际的是，现有 replicate 随机流只 keyed on `(seed, n, replicate)`，换 `n` 就换世界，跨 n 的配对曲线本身不成立。

### 0.2 方法与证据

本文合并三路读者对代码与文档的 findings：模型与方法学、代码扩展、统计与测量层；综合时重开了 `packages/orsi-eval-demo/src/res1_anchor_sim.rs`、评测器 README、anchor manifest 笔记、S2 阈值包、S2 pilot 设计、离线 pilot 构造与设计草案的相关节。没有执行任何参考项目代码，没有下载数据，没有运行 `--res1-anchor-sim`，也没有生成任何 MC 比例。

证据标签沿用既有语料：`A` 表示仓内已有实现或明确文档，`P` 表示方法学公式，`D` 表示 ORSI 设计判断，`G` 表示缺口。M3/M4/M5 的生成过程、参数名、kind 字符串与默认范围都是 `D` 级提案；公式部分有标准二项、超几何、随机效应与 design effect 支撑，具体数值代入仍是算术示例，不是阈值。

### 0.3 边界

- 本文不运行仿真、不产生比例、不画曲线；所有「预期」都是解析式或方向判断，不是验收结果。
- 本文不背书任何参数值；`N`、`F`、`π`、`q`、`K`、`ρ`、`aggregation`、`anchor_selection` 与 rule semantics 全部未获 owner 签署。
- 本文不测量真实 ICC、真实退化率或真实 run 噪声；不把声明参数写成估计值，不把 MC 写成 power proof。
- 本文不改变 `--res1-anchor-sim` 的代码、阈值、claim grade 或任何其他文档；实现另开变更，并在同批新增决策笔记。
- exact CP 上界仍是 iid 二项规则；在 M3/M5 的族内或 run 内相关下它不是族级或 run 级退化率的有效上界，本文只要求报告这一偏差，不提供 corrected bound。
- 仿真是注入假设，真实退化可能同时改变 verifier、任务难度与 flake 率；按仿真曲线调阈值会产生 Goodhart，本文不据此推荐任何阈值。

## 1. 三个模型的形式定义

### 1.1 共享估计量骨架

universe `U = {0, …, N-1}` 有 `N` 条任务，按 `family(i) = i mod F` 分成 `F` 个 family；前 `N mod F` 个 family 的大小为 `ceil(N/F)`，其余为 `floor(N/F)`。anchor 集 `A ⊆ U` 有 `n` 条，`k = |A ∩ R|`；估计量固定为 `point = 100·k/n` 与 `upper = 100·CP_upper(k, n, α)`，其中 `CP_upper(k,n,α)` 是现有实现的单侧 exact 二项上界。M3/M4 通过退化集 `R ⊆ U` 定义逐任务 `x_i = 1[i ∈ A ∩ R]`；M5 不定义 `R`，直接由 `K` 个 trial 的 aggregation 定义 `x_i`。三者都不改变 point/upper 定义，也不把 `|R|/N` 当主估计量。

anchor 选择是 anchor 集的属性，不是退化模型的属性，因此放 request 级，三档模式共用同一个 `R`：`round_robin` 取 `A(n) = {0, …, n-1}`，family 组成为 `ceil(n/F)` 或 `floor(n/F)`，且小 n 是大 n 的前缀；`srs` 用 `selection_seed` 做无放回抽样，跨 n 不嵌套；`fixed_ids` 取 request 级 `anchor_order` 的前 `n` 项，也嵌套。模拟器没有 task pool，`family(i) = i mod F` 是结构替身，不等价于 manifest 的族内 hash 排序；需要复现真实 manifest 时，用 `fixed_ids` 把外部映射好的 universe 下标按 manifest 顺序传入，映射本身在工具外记录。

### 1.2 M3 `family_clustered`

**生成过程。** 每个 replicate 先为每个 family `f` 抽 `Z_f ~ Bern(π)`，流 keyed on `(seed, replicate, f)`，与 `n` 无关且跨 family 独立；再为每个 universe 任务抽 `u_i ~ U[0,1)`，流 keyed on `(seed, replicate, i)`。任务 `i` 退化当且仅当 `u_i < q_high`（若 `Z_{family(i)} = 1`）或 `u_i < q_low`（否则）；`R` 是退化集，`k = |A ∩ R|`。以下简写 `q_low` = `family_q_low`、`q_high` = `family_q_high`。受影响 family 数服从 `Bin(F, π)`；固定受影响族数 `m` 的变体不是本模型，见 §4。

**参数与范围。** `kind = "family_clustered"`；`affected_family_prob`（π）在 `[0, 1]`；`family_q_low`、`family_q_high` 在 `[0, 1]` 且 `family_q_low ≤ family_q_high`。全部必填，代码不设默认值。

**派生量与解析极限。** `μ = (1−π)·q_low + π·q_high`；`Var(q_D) = π(1−π)(q_high − q_low)²`；`ρ = Var(q_D)/[μ(1−μ)]`（`0 < μ < 1`，否则记 0）；anchor 侧 design effect 为 `1 + (m_A − 1)·ρ`，`m_A` 是每族 anchor 数，round-robin 下为 `ceil/floor(n/F)`；`n_eff ≈ n/DE`。`π = 0` 或 `q_low = q_high` 时在分布意义下退化为 M1(`q_low`/`q_high`)，`π = 1` 时退化为 M1(`q_high`)；`q_low = 0`、`q_high = 1`、`n = rF`（每族 r 条）时 `point = 100·Z̄`（anchor 内受影响 family 比例），期望 `100π`、方差 `100²·π(1−π)/F`；`F = 1` 时整个 anchor 是一个 cluster，方差为 `n μ(1−μ) + n(n−1)Var(q_D)`。

两点混合并不把「受影响族比例」与 ICC 绑成一个自由度：给定任意 `μ ∈ (0,1)` 与 `ρ ∈ [0,1]`，都可取 `q_low = 0`、`q_high = μ + ρ(1−μ)`、`π = μ/[μ + ρ(1−μ)]` 精确达到；所以 `(π, q_low, q_high)` 能扫出完整的 `(μ, ρ)` 面，而固定受影响族数 `m` 不能。

**与 n/N/F 的关系。** `F` 决定 cluster 数，`n/F` 决定每族 anchor 数；round-robin 下 `represented_families = min(n, F)`，`n ≥ 10` 不等于至少有 10 个 cluster。`n ≤ F` 时 round-robin 下每族至多 1 条 anchor（SRS 不保证，可能同族多条或整族缺席），`Σ_j k_j(k_j−1) = 0` 才成立，族内相关不进入计数方差，M3 在计数层面与 M1(`μ`) 不可区分；M3 的过散需要 `n > F` 的族内重复或 SRS 抽到同族多条。`n < N` 时未选任务不进 `x_i`，只通过选择机制影响结论：round-robin 下是覆盖缺失，SRS 下才谈有限总体抽样；`n = N` 时 `A = U`，estimand 变成 universe 退化率。estimand 始终是「这个冻结 anchor 集的退化率」，不是 `|R|/N`。

**anchor 选择。** family 效应作用在 universe 上，与 `A` 独立生成；round-robin 的均衡组成只改变方差（每族 anchor 数进入 DE），不改变期望 `100μ`；SRS 随机化每族 anchor 数，使 DE 本身随机，且可能整族缺席；fixed_ids 的组成由外部顺序决定，必须按实际每族条数代入方差。

**能回答。** 族级集中退化会不会逃过 5 条 tripwire；过散把有效 n 压到多少；在给定 F 与每族 anchor 数下族级率是否可报；名义 iid 规则在族内相关下的 reject/C1/C2 比例方向。

**不能回答。** 真实族结构是否就是两点混合；`F < 10` 时 ICC 是否可估（设计规定只在至少 10 到 20 个 cluster 才允许 cluster-robust，且 `K < 3` 或族数不足时允许 `not_estimable`）；族级率在少族时是否稳定；family 基线难度与退化聚集是否混杂。

### 1.3 M4 `single_disaster`

**生成过程。** 每个 replicate 先抽 base 退化 `b_i = 1[u_i < base_q]`，流 keyed on `(seed, replicate, i)`，与 M3 的任务残差同一流；再从 disaster 流 keyed on `(seed, replicate)` 抽 `D ~ Bern(disaster_prob)`。`D = 1` 时抽一个位点 `L`：`disaster_unit = "task"` 时 `L` 在 `U` 上均匀，`disaster_unit = "family"` 时 `L` 在 `F` 个 family 上均匀，并把该 unit 内全部任务置为退化（severity 固定 1）。`R = base ∪ disaster unit`，`k = |A ∩ R|`。

**参数与范围。** `kind = "single_disaster"`；`base_q` 在 `[0, 1]`；`disaster_unit` 取 `"task"` 或 `"family"`；`disaster_prob` 在 `[0, 1]`，`0` 表示本 replicate 无灾难、`1` 表示每次都有。全部必填。`disaster_prob = 0` 与 `base_q` 组合可在分布意义下表达 M1；`severity` 作为部分强度参数本轮不发，见 §4。

**解析极限。** `unit = "task"` 时，任意固定 `A` 都有 `P(L ∈ A) = n/N`，故 `base_q = 0` 时 `E[point] = 100/N`（与 `n` 无关），`k ∈ {0, 1}` 且 `P(k=1) = n/N`；`δ < 100/n` 时 `reject_rate = n/N`。`unit = "family"` 且 SRS 时，若 `F` 整除 `N` 且等族大小 `m = N/F`，对 `selection_seed` 取期望的命中率为 `1 − C(N−m, n)/C(N, n)`；族大小不等时按被抽中 family 的 `m_f` 逐族代入。单个 request 的 `A` 由 `selection_seed` 冻结，命中率是条件概率「`A` 覆盖的族数 / F」，不能把 0.8409 当单次运行值；只有对多个 selection seed 求平均才回到超几何期望。round-robin 下 `n < F` 时为 `n/F`，`n ≥ F` 时为 `1`。`n = N` 时 `A = U`，`base_q = 0` 下 `k` 退化为确定值：task 为 `1`、family 为 `m_f`，逐 cell 与 `fixed_k(k=1)` 或 `fixed_k(k=m_f)` 相同；`disaster_prob = 0` 时逐 cell 分布等于 M1(`base_q`)。

**与 n/N/F 的关系。** M4 的新内容就是选择层：命中概率由 `n/N`（task）或 `n/F`（family，round-robin）或超几何式（family，SRS）决定，而不是固定的 degraded 计数。N 只定义 universe 大小与位点池；F 只在 `unit = "family"` 时需要。

**anchor 选择。** 位点 `L` 与 `A` 独立生成，因此命中概率只由 `A` 的大小与选择机制决定，不受 `base_q` 或 `disaster_prob` 影响；同一 `n` 下换 selection 模式只换 `A`，不换灾难位点。

**能回答。** 单点灾难落在 anchor 的概率随 `n/N`、`n/F` 如何变化；5 条 tripwire 作为 coverage-limited 检测器覆盖多少；何时 round-robin 会饱和、SRS 会漏掉整族。

**不能回答。** 真实灾难是否单一位点、是否在 universe 上均匀、是否以 family 为单位、severity 是否可忽略。命中概率是 coverage，不是检测能力；不能把 `n/N` 说成「能查出多少比例的真实事故」。

### 1.4 M5 `run_noise`

**生成过程。** 每个 replicate 有 `K` 个嵌套 run。先为每个 run `k` 抽共同 regime `W_k ~ Bern(ρ)`，流 keyed on `(seed, replicate, k)`，该 regime 被全部 anchor 任务共享；再为每个 anchor 任务 `i` 与 run `k` 抽 trial `v_{i,k} ~ U[0,1)`，流 keyed on `(seed, replicate, i, k)`，`y_{i,k} = 1[v_{i,k} < q_high]`（`W_k = 1`）或 `1[v_{i,k} < q_low]`（否则）；以下简写 `q_low` = `run_q_low`、`q_high` = `run_q_high`。任务观测 `x_i = aggregate_k(y_{i,1..K})`，`k = Σ_{i∈A} x_i`。`aggregation = "any_fail"` 表示至少一次失败，`"all_fail"` 表示全部失败，`"majority_fail"` 表示严格多于 `K/2` 次失败（偶数 K 的平局不算失败）；`K = 1` 时三者重合。

**参数与范围。** `kind = "run_noise"`；`run_count`（K）为 `1..=64` 的整数；`aggregation` 取上述三值；`run_shift_prob`（ρ）在 `[0, 1]`；`run_q_low`、`run_q_high` 在 `[0, 1]` 且 low ≤ high。全部必填。

**解析极限。** `ρ = 0` 或 `q_low = q_high = q` 时，各 run 的 trial iid Bernoulli(q)，`x_i` 仍是逐任务 iid，折成 M1 的变换率 `q'`：any_fail 为 `1 − (1−q)^K`，all_fail 为 `q^K`，majority_fail 为 `P(Bin(K,q) > K/2)`。这三个 `q'` 是可区分的闭式，但都只是 M1 换了个 q，不构成新机制；`ρ = 1` 时把 `q` 换成 `q_high` 再套同一 `q'` 式。`K = 1` 时 `x_i = y_{i,1}`，regime 被全部任务共享，分布上等于 M3(`F = 1, π = ρ, q_low/q_high`)，不是独立模型。逐任务的独立 flip（不共享 regime）在 anchor 端点精确等于 M1(q)，因此不作为一个 kind 发行，只作 alias。

记 `q̄ = (1−ρ)q_low + ρq_high`。`Var(k)` 在 `K = 1` 时为 `n q̄(1−q̄) + n(n−1)ρ(1−ρ)(q_high−q_low)²`，design effect `1 + (n−1)ρ`；`K > 1` 时 regime 向量被所有任务共享，跨任务协方差为 `Var(g(W))`，其中 `g(W) = P(x_i = 1 | W)`，同样会产生过散。

**与 n/N/F 的关系。** M5 的退化机制不依赖 `N` 或 `F`（request 仍要求 universe/selection 字段，以维持共享骨架）；regime cluster 是整个 anchor（大小 `n`）。`K` 只缩小测量方差，不缩小 anchor 抽样误差；`n` 仍是抽样单位。`K` 增大不改变已有 trial 的前缀嵌套关系。

**anchor 选择。** `A` 只决定哪些任务的 `x_i` 被计入 `k`；M5 的 regime 作用在整套 run 上，对每个被选任务都适用，所以同一 `n` 下 round-robin 与 SRS 的期望相同，但任务组成不同、跨 run 的共同 shock 仍会造成任务间相关。

**能回答。** run 间 regime 波动会不会让 reject/C1/C2 比例在重复运行中漂移；有效 n 被压到多少；`K` 与 aggregation 如何放大或压缩假退化率；`K` 要多大才够。

**不能回答。** 真实 harness 噪声是否平稳两 regime；噪声是否与退化独立；`K` 次重复能否替代 anchor `n`；`K = 1` 时无法把 q 与 run 噪声分开。`K < 3` 时不得报 ICC，`K ≥ 3` 到 5 的 ICC 也只是描述性。

### 1.5 可分辨性与别名裁决

M1 与 M3 的区别是 iid 与族级随机效应；在 `n > F` 的族内重复下靠过散与计数分布尾部区分，`n ≤ F` 时两者在计数层不可区分。M2 与 M4 的区别是确定 k 与稀有单点覆盖，M4 的新内容只有 `n/N`、`n/F` 命中概率，`n = N` 且 `base_q = 0` 时退化为 M2。M1 与 M5 的逐任务独立 flip 是精确别名，必须从五模型网格中去重；只有 run-level regime 与 `K`/aggregation 才让 M5 非别名，而 `K = 1` 又退回 M3 的 `F = 1` 特例。M3 与 M5 都是随机效应，但 cluster 不同：M3 的 cluster 是 family（每族 `m_A` 条、最多 F 个），M5 的 cluster 是整个 anchor（大小 n、一个），可用 design effect 与对 `K` 的响应区分。

因此设计上建议同一 `models` 数组里不允许出现「同参数、不同 id」的等价模型，id 应标识参数集而不是只标识机制名；本轮实现未强制这一条（id 仍按不透明字符串处理），owner 若采纳需在 parse 阶段加同 kind+同参数去重规则，并同批改 digest/重复 id 测试。

### 1.6 随机流与 CRN 裁决

新 kind 共用 universe 任务残差流 `(seed, replicate, universe_index)`；M3 另有 family 流 `(seed, replicate, family_index)`，M4 另有 disaster 流 `(seed, replicate)`，M5 另有 run 流 `(seed, replicate, run_index)` 与 trial 流 `(seed, replicate, universe_index, run_index)`。各层用不同 purpose 前缀派生，互不共享，避免 M3 的族效应与 M5 的 run regime 互相 alias，也避免 disaster 位点被 selection 人为拉进 anchor。

所有新 kind 的 `R`、family 效应、regime 与 disaster 位点都与 `n` 无关；只有 `A` 依赖 `selection_seed` 与 `n`。因此在 round-robin 或 fixed_ids 的嵌套选择下，跨 n 曲线是配对比较；SRS 不嵌套，不能按同一条曲线读。selection 模式之间共享同一个 `R`，差异只来自 `A`。

`M3(π = 0)` 与 `M4(disaster_prob = 0)` 共享任务流，若 `q_low = base_q` 则逐 replicate 的 `R` 精确相同，可作为跨模型 golden。除此之外不声称跨模型配对：legacy `independent` 仍按 `(seed, n, replicate)` 抽 n 个 uniform，与新 kind 的任务流不同；M5 的 trial 流也与任务残差不同。模块文档里「Only a different `seed` or `n` yields an independent stream」这句必须在新 kind 语境下改写，否则文档失实。

CRN 不是跨结构不同模型的方差保证；没有显式单调耦合时，只能声明「rule/δ/n/selection 在同一模型内配对」，不能声明「M1 与 M3 配对」。

## 2. schema 扩展

### 2.1 request 级新字段

| 字段 | 类型 | 何时必填 | 范围与一致性 | digest |
|---|---|---|---|---|
| `universe_n` | 整数 | 任一新 kind 存在 | `1..=MAX_COUNT`，且 `>= max(n_values)` | 出现才插入 |
| `family_count` | 整数 | M3 存在，或 M4 的 `disaster_unit = "family"` | `1..=universe_n` | 出现才插入 |
| `anchor_selection` | 枚举 | 任一新 kind 存在 | `round_robin` / `srs` / `fixed_ids` | 出现才插入 |
| `selection_seed` | 非空字符串 | `anchor_selection = "srs"` | 其他模式出现即 typed error | 出现才插入 |
| `anchor_order` | 整数数组 | `anchor_selection = "fixed_ids"` | 元素唯一、`< universe_n`、长度 `>= max(n_values)`；保持给定顺序 | 出现才插入 |

把 universe 与 selection 放 request 级、把退化参数放 model 级，是因为 anchor 集属于一次评测而不是某个退化模型；若 `anchor_selection` 按 model 放，同一矩阵里会出现不同 anchor 共用一个 digest 的不自洽情形。

`universe_n` 与 `fixed_k` 的一致性方向相反：`fixed_k` 要求 `k` 不超过 `n_values` 的最小项（同一 model 覆盖全部 cell），而 `universe_n` 必须覆盖 `n_values` 的最大项，否则会接受 `N < n` 的不可能 disaster 位点。

### 2.2 kind 枚举与每 kind 字段

| kind | 必填字段 | 范围 |
|---|---|---|
| `family_clustered` | `affected_family_prob`、`family_q_low`、`family_q_high` | 均在 `[0, 1]`；`family_q_low <= family_q_high` |
| `single_disaster` | `base_q`、`disaster_unit`、`disaster_prob` | `base_q`、`disaster_prob` 在 `[0, 1]`；`disaster_unit ∈ {task, family}` |
| `run_noise` | `run_count`、`aggregation`、`run_shift_prob`、`run_q_low`、`run_q_high` | `run_count` 在 `1..=64`；`aggregation ∈ {any_fail, majority_fail, all_fail}`；`run_shift_prob`、`run_q_low`、`run_q_high` 在 `[0, 1]` 且 low ≤ high |

新 kind 的字段在 legacy kind 上出现即 typed error；在不同新 kind 之间交叉出现也即 typed error。legacy `independent` 与 `fixed_k` 之间「另一 kind 的 `q`/`k` 被忽略」的旧规则原样保留，因为它是已发布行为且没有旧 request 会携带新字段；新字段不享受这一宽松规则，避免静默忽略错配。

### 2.3 旧 request 兼容

`REQUEST_SCHEMA` 保持 `res1-anchor-sim-request-1`，`SCHEMA_VERSION` 保持 `res1-anchor-sim-1`。不升 request-2 的理由是具体的：现有测试把 `res1-anchor-sim-request-2` 钉成 unsupported（`packages/orsi-eval-demo/tests/res1_anchor_sim.rs:668`），双接受会直接破测试，而单接受会让旧 request 全部失效且没有迁移路径；新增可选字段与 kind 本身是向后兼容的增量。

兼容硬约束有五条。其一，新 request 字段只在 `Some` 时插入 canonical JSON，沿用 `min_anchor_n` 的条件插入模式（`res1_anchor_sim.rs:932`），绝不插入 null 键。其二，`request_digest` 的 model 对象按 kind 只序列化该 kind 自己的字段（`res1_anchor_sim.rs:909`），不序列化整个 `Model`，也不给 `Model` 加 `Serialize`。其三，`SimCell` 与 `SimReport` 不加任何无条件字段；`SimCell` 无 skip 属性，多一个字段就改所有旧 cell 的 JSON。其四，legacy `independent` 仍按任务顺序抽恰好 n 个 uniform，`fixed_k` 仍不抽 PRNG；四个嵌套循环与逐 cell 的 `point_sum`/`upper_sum` 累加顺序不变。其五，未知字段继续忽略，不加 `deny_unknown_fields`；新校验只对已知新字段与不一致组合生效。

README 已冻结的 legacy 报告与 digest `969df6c7...` 必须逐字节保持不变（`packages/orsi-eval-demo/README.md:469`）；现有 CLI shape 测试只查键存在、不查多余键，因此兼容性不能只靠它，必须新增精确键集或整段字节 golden。

### 2.4 digest 规则

request 级新字段出现即改变 digest；缺省即不序列化。model 对象形状固定为：`family_clustered` 为 `{id, kind, affected_family_prob, family_q_low, family_q_high}`；`single_disaster` 为 `{id, kind, base_q, disaster_unit, disaster_prob}`；`run_noise` 为 `{id, kind, run_count, aggregation, run_shift_prob, run_q_low, run_q_high}`。`anchor_order` 是顺序数组，canonical JSON 只排序对象键、不排序数组元素，因此顺序本身进 digest；重复或越界在解析阶段拒绝。

`universe_n` 与 `anchor_order` 是整数，digest 稳定；π、q、ρ 是浮点，沿用 serde_json 现有格式，不额外引入定点缩放或舍入规则。若 owner 要求「受影响族数」而不是概率 π，就必须同时冻结舍入规则；本文不建议走这条线，理由见 §4。

### 2.5 SimCell 与 SimReport 是否变

不变。`SimCell` 仍是 `n`、`delta_pp`、`rule`、`model_id`、`replicates`、三个 rate、三个 CI、`mean_point_pp`、`mean_upper_pp`、`status`；`SimReport` 仍是 `schema_version`、`source`、`request_digest`、`cells`、`caveats`。理由是 `(n, k)` 已经唯一决定 point/upper，`mean_point_pp`/`mean_upper_pp` 与三个 rate 足以表达新模型的机械行为，参数由 request digest 绑定；而新增 per-cell 诊断（`design_effect`、`represented_families`、`n_eff`）会改变所有旧 cell 的字节。

代价要写明：M3 的 ICC/DE 与 M4 的命中概率不会被打印，只能由 request 参数与 cell 的 `n` 解析计算，或在 `δ < 100/n` 等分离条件下从 reject rate 反推；这是一个已记录的报告缺口（§5），不是「已报告」。

`deterministic` 仍严格按 `kind == FixedK` 判定。新 kind 即使在退化参数角落（`π = 0`、`family_q_low = family_q_high`、`disaster_prob = 0`、`run_q_low = run_q_high = 0`）也应得到 Wilson 区间，与 M1(`q = 0`) 的既有处理一致；这些角落的 replicate 比例本身不随机，Wilson 会高估精度，需用 caveat 说明这是 replicate-level MC 区间。

### 2.6 typed error 与组合校验

解析后增加一次统一校验，顺序固定并 fail-closed：一，任一新字段出现但没有任何新 kind，报错；二，任一新 kind 出现但缺 `universe_n` 或 `anchor_selection`，报错；三，`universe_n < max(n_values)` 或超过 `MAX_COUNT`，报错；四，`family_count` 缺失于 M3 或 M4-family，或存在但无 family-based kind，报错；五，`family_count > universe_n`，报错；六，selection 模式与 `selection_seed`/`anchor_order` 不匹配，报错；七，`anchor_order` 长度不足、元素重复或越界，报错；八，各 kind 的必填字段、范围与 low ≤ high 检查，报错；九，新字段出现在错误的 kind 上，报错。所有错误退出 1，不产生报告。

这些校验不改变未知字段忽略、不改变 legacy `q`/`k` 交叉忽略、不改变重复 model id 拒绝；它们只覆盖「新字段 + 新 kind」这一块新面。

### 2.7 caveats

legacy 六条 caveat 的文本与顺序保持原样。仅当 request 含新 kind 时追加：`family_clustered_icc_is_declared_not_estimated`、`single_disaster_is_uniform_single_site`、`run_noise_k_reduces_measurement_variance_only`、`cp_upper_is_iid_rule_under_overdispersion`、`new_kind_intervals_are_replicate_level`、`universe_parameters_are_unsigned_inputs`。含 legacy 与新 kind 混合时再追加 `mixed_kinds_are_not_cross_model_paired`。

条件追加保证旧 request 的 `caveats` 数组逐字节不变；现有 `caveats.len() >= 6` 的测试无法发现新增，因此需要一条精确前缀测试。

## 3. 测试与验收

### 3.1 向后兼容

| 测试名 | 请求 | 期望 |
|---|---|---|
| `legacy_report_matches_readme_golden` | README 的 2 n × 2 rule × 2 model 例子 | digest 等于 `969df6c7...`；8 个 cell 的 reject/c1/c2、mean point/upper、status 全等 |
| `legacy_report_serialization_is_byte_identical` | 同上 | 序列化后的键顺序与字节等于冻结字面量；`schema_version, source, request_digest, cells, caveats` |
| `legacy_cell_keys_are_exactly_documented` | 同上 | 每个 cell 的键集合恰为 14 个，无多余键 |
| `legacy_omits_new_digest_keys_when_absent` | 不含新字段的 request | canonical JSON 无 `universe_n`/`family_count`/`anchor_selection`/`selection_seed`/`anchor_order` |
| `mixed_kinds_keep_legacy_cell_numbers` | 同一 seed/n/δ/rule，models 加一个新 kind | legacy cell 的 rate 与 mean 与纯 legacy request 完全相同；只有 digest 与 caveats 变 |

### 3.2 解析与校验

| 测试名 | 请求 | 期望 |
|---|---|---|
| `new_kind_requires_universe_and_selection` | 含 `family_clustered` 但缺 `universe_n` 或 `anchor_selection` | typed error，退出 1 |
| `new_kind_requires_own_parameters` | 每个新 kind 分别缺一个必填字段 | 每种缺字段各报一条可读错误 |
| `new_fields_on_legacy_and_other_kinds_are_rejected` | `independent` 带 `universe_n`；`fixed_k` 带 `affected_family_prob`；`single_disaster` 带 `run_count` | 均为 typed error |
| `universe_must_cover_largest_n` | `n_values = [5, 29]`，`universe_n = 10` | typed error；`universe_n = 29` 接受 |
| `family_count_bounds_and_requirement` | M3 缺 F；F > N；仅 M5 却给 F | 三种均 typed error |
| `selection_mode_fields_are_consistent` | `srs` 缺 `selection_seed`；`fixed_ids` 缺 `anchor_order` 或长度 < max n；`round_robin` 带 `selection_seed` | 均 typed error |
| `new_kind_ranges_are_enforced` | π 越界、`q_low > q_high`、`disaster_prob` 越界、`run_count = 0` 或 `65`、未知 aggregation/unit | 均 typed error |

### 3.3 解析恒等与边界 golden

| 测试名 | 请求 | 期望 |
|---|---|---|
| `m3_mean_point_matches_mixture_mean` | 任意 `F`、`n`、`π`、`q_low ≤ q_high` | `mean_point_pp` 落在 `100·μ` 的 3 SE 内 |
| `m3_balanced_point_matches_family_fraction` | `N = 12`、`F = 4`、`n = 12`、`q_low = 0`、`q_high = 1` | `mean_point_pp` 落在 `100π` 的 3 SE 内；Var(k) 由模块内测试 `m3_count_variance_matches_design_effect` 复算 |
| `m3_family_composition_is_ceil_floor` | `F = 3, n = 5`；`F = 4, n = 2` | 组成分别为 `2/2/1` 与 `1/1/0/0`；`represented_families = min(n, F)` |
| `m4_task_unit_mean_point_is_100_over_universe` | `base_q = 0`、`disaster_prob = 1`、`unit = task`、`N = 29`，`n = 5` 与 `n = 10` | 两个 cell 的 `mean_point_pp` 都落在 `100/N` 的 3 SE 内；这是 `n` 不变量 |
| `m4_task_unit_reject_rate_is_n_over_universe` | 同上，`δ = 5pp`（`100/n > δ` 对 `n = 5` 与 `n = 10` 都成立） | `reject_rate` 落在 `n/N` 的 3 SE 内 |
| `m4_family_hit_matches_hypergeometric` | `N = 12`、`F = 4`、`n = 5`、`srs`、`base_q = 0`、`unit = family`、`δ = 10pp`（`< 100·m/n`） | 对 400 个 `selection_seed` 的平均 `reject_rate` 落在 `1 − C(9,5)/C(12,5) = 0.8409` 的 3 SE 内；单个冻结 `A` 另断言条件命中率 = `A` 覆盖族数 / `F` |
| `m4_round_robin_family_saturates` | `F = 4`；`n = 3` 与 `n = 4`；`δ = 10pp` | 命中率为 `0.75` 与 `1`；`n = 4` 时逐 cell 确定 |
| `m4_full_universe_matches_fixed_k` | `N = n`、`base_q = 0`、`disaster_prob = 1`；`unit = task`，以及 `F = N` 的 `unit = family` | rate 与 mean 分别等于 `fixed_k(k = 1)`；CI 不比较（M4 报 Wilson） |
| `m4_zero_disaster_matches_base_q` | `disaster_prob = 0`、`base_q = q` | `mean_point_pp` 落在 `100q` 的 3 SE 内 |
| `m5_zero_shift_matches_transformed_independent` | `ρ = 0`、`K = 3`、`q = 0.1`，三种 aggregation | `any_fail` 均值落在 `27.1pp`、`majority_fail` 落在 `2.8pp`、`all_fail` 落在 `0.1pp` 的 3 SE 内 |
| `m5_one_run_matches_single_family` | `K = 1`、`any_fail` | `mean_point_pp` 落在 `100·[(1−ρ)q_low + ρq_high]` 的 3 SE 内；Var(k) 由模块内测试复算 |
| `m5_aggregation_ordering` | 同一 q、K、ρ，三种 aggregation；再比 `K` 与 `K+1` | `mean(any) ≥ mean(majority) ≥ mean(all)`；`mean(any, K+1) ≥ mean(any, K)`，`mean(all, K+1) ≤ mean(all, K)` |
| `m5_majority_tie_rule` | `K = 2`，`majority_fail` | 4 种 trial 组合中只有全失败算失败，等价于 `all_fail` |
| `m5_zero_failure_is_c1` | `q_low = q_high = 0` | `point_only_rejects`、`δ < U(n)` 下 reject 为 0、c1 为 1 |

### 3.4 随机流与确定性

以下除 `new_kinds_replay_identically` 外都是模块内测试，直接调用内部选择、流与逐 replicate 函数；集成测试看不到逐 replicate 的 `k`，因此方差类断言只能在这一层做。

| 测试名 | 断言 |
|---|---|
| `universe_uniforms_are_n_invariant` | 同一 `(seed, replicate, index)` 在 `n = 5` 与 `n = 29` 下取到同一 uniform |
| `nested_anchor_counts_are_monotone_in_n` | 同一 replicate 下 `k(5) ≤ k(10) ≤ k(29)`（round-robin 嵌套） |
| `selection_seed_changes_anchor_not_degradation_set` | 仅改 `selection_seed` 的两个 SRS request，其 universe 退化集逐 replicate 相同 |
| `zero_effect_models_share_degradation_stream` | `M3(π=0, q_low=q)` 与 `M4(disaster_prob=0, base_q=q)` 逐 replicate 的 `k` 相同 |
| `m3_count_variance_matches_design_effect` | 逐 replicate 复算 `Var(k)`，落在 `nμ(1−μ) + Σ_j k_j(k_j−1)ρμ(1−μ)` 的容差内 |
| `m5_count_variance_matches_regime_mixture` | `K = 1` 时逐 replicate 复算 `Var(k)`，落在 `nq̄(1−q̄) + n(n−1)ρ(1−ρ)(q_high−q_low)²` 的容差内 |
| `new_kinds_replay_identically` | 同 request 两次运行，全部 cell 与 digest 相同 |

### 3.5 digest 与报告

| 测试名 | 断言 |
|---|---|
| `new_kind_digest_matches_canonical_reconstruction` | 手工拼 canonical JSON 得到的 SHA-256 与 `request_digest` 相同 |
| `new_kind_fields_change_digest` | 逐字段改值都会改 digest；字段重排与未知字段不改 |
| `new_kind_digest_covers_every_parameter` | 每个新参数单独变化一次，digest 都不同 |
| `new_caveats_are_conditional` | 纯 legacy 报告的 caveats 恰为六条且顺序不变；含新 kind 时在六条之后追加；混合时再追加一条 |
| `schema_versions_stay_pinned` | request-1 接受、request-2 拒绝、输出恒为 `res1-anchor-sim-1` |

### 3.6 CLI

| 测试名 | 断言 |
|---|---|
| `cli_new_kind_json_shape_and_exit_zero` | 成功退出 0；JSON 顶层键与 cell 键集合与 legacy 完全相同 |
| `cli_new_kind_invalid_exit_one` | 缺 `universe_n`、N < max n、selection 字段错配均退出 1 |
| `cli_new_kind_human_one_line_per_cell` | 人类输出每个 cell 一行，字段顺序与 legacy 一致 |
| `cli_new_kind_is_read_only` | 运行前后目录无新增或改动文件 |

### 3.7 验收门槛

现有 34 项集成测试与 5 项模块内测试不改断言即通过；新增测试全部通过；legacy digest `969df6c7...` 与 README 8 行输出逐字节复现；全部解析恒等 golden 在 `replicates = 10_000` 下满足 3 SE 或解析容差；`SimCell`/`SimReport` 键集无变化；`cargo fmt --all -- --check`、`cargo clippy -p orsi-eval-demo --all-targets --offline -- -D warnings`、`cargo test --workspace --offline` 与 `node .agents/tools/check-docs.mjs --strict` 全过。现有 unknown-kind 测试只断言 `unknown kind` 子串，更新 expected 列表不破它；但若改错误文本的该子串本身，必须同批改测试并说明理由。

## 4. owner 决策

以下全部未签；本表只给建议值与理由，不构成签署。代码不设任何默认值，所有新参数必须由 request 显式给出。

| ID | 决策 | 建议 provisional | 为什么不签不能落地 |
|---|---|---|---|
| D-01 | kind 字符串与字段名 | `family_clustered` / `single_disaster` / `run_noise`；字段名见 §2.2 | 冻结进 digest 后改名会改所有 golden 与下游引用 |
| D-02 | M3 分布族 | 两点混合为主 | beta-binomial 有限 `(a,b)` 达不到精确 `q = 0`，零事件 golden 无法表达；如需平滑过散另开 kind |
| D-03 | M3 族效应形式 | `Z_f ~ Bern(π)` 随机效应 | 固定受影响族数 `m` 是另一种有限总体模型，方差与可分辨性不同；不能共用字段 |
| D-04 | M4 `disaster_unit` 主网格 | `family` | `task` 在固定 anchor 下只提供 `n/N` 覆盖，`n = N` 时退化为 M2(k=1)；`family` 才同时覆盖 `n/F` 与饱和 |
| D-05 | M4 灾难频率 | `disaster_prob` 由 request 显式给 | 每 replicate 必发生与稀有事件是两种解释；代码不能替 owner 选 |
| D-06 | M4 是否加 `severity` | 本轮不加 | 加 severity 会把「单点」变成部分强度模型，需要新的效应量层与 golden |
| D-07 | M5 语义 | run-level regime + `K` 次嵌套测量；regime 每个 run 独立抽 | 只做 repeated measurement 或只做 regime 都已在文档里叫过 run-noise，混称会让 caveat 与比例失真；regime 若改为整个 replicate 共享一次，均值与 K 的单调性都会变 |
| D-08 | `K` 与 aggregation | schema 允许 `K = 1`（只用于归约 golden），主网格建议 `K ≥ 2`；`majority_fail` 平局不算失败 | 默认 K 与聚合规则决定假退化率被放大还是压缩；K < 3 不得报 ICC；若 schema 直接禁 `K = 1`，就无法用同一条命令验证与 M1/M3 的归约 |
| D-09 | `anchor_selection` 默认与范围 | 主网格 `round_robin`；SRS 作为对照 | round-robin 不是概率抽样，不能外推 universe；SRS 是否本轮实现影响代码量 |
| D-10 | 参数放 request 级还是 model 级 | universe/selection 在 request；退化参数在 model；M5-only 也要求 universe/selection | 放错层级会让一个 digest 下混多个 anchor 集，或让不同退化模型共用不可能的 universe；若 owner 认为 M5-only 不该要 universe，需同批定义 n-local 语义与跨 n 非配对声明 |
| D-11 | 新模型能否进入 C2 输入 | 不能，只作 C1/direction-only 的敏感性分析 | 仿真不是实测；设计规定 anchor 回归越过 margin 直接 REJECT，仿真曲线不能替代真实 anchor pilot |
| D-12 | 与 T-03 的关系 | 复用同一 `rules` 轴，不新增第三种 rule | `point_only` 与 `point_or_upper` 的语义、以及 `point ≤ δ < upper` 归 C1 还是 REJECT 仍未签；新模型不得偷偷改变判定轴 |
| D-13 | 过散下的上界 | 只报 iid CP 的 anti-conservative caveat | corrected bound 需要 `n_eff` 与至少 10 到 20 个 cluster，F < 10 时不可估；本轮不实现 |
| D-14 | SimCell 是否加 `design_effect`/`represented_families`/`n_eff` | 本轮不加 | 加字段会改所有旧 cell 字节；后续如加必须 `Option` + `skip_serializing_if` 并追加在 `status` 之后 |
| D-15 | 工作上限 | 复用 `MAX_COUNT` 约束 `universe_n`，`run_count <= 64` | 内层工作量是 cell × replicates × n × K；没有总工作量门槛时单看每项合法仍可能跑不动 |
| D-16 | 少族报告 | F < 10 禁止 pooled 显著结论；`represented_families` 由 request 参数在工具外解析，`SimCell` 本轮不输出 | 设计 §4.8 的 cluster 规则与新模型输出必须对齐，否则 M3 会越界报「总体显著」；工具内不打印 per-family 诊断（D-14），不能假装已有 |

### 4.1 参数范围

建议范围已经在 §2.2 与 §3 写成可执行检查：`π`、`family_q_low`/`family_q_high`、`base_q`、`disaster_prob`、`ρ`、`run_q_low`/`run_q_high` 都取 `[0,1]`，`run_count` 取 `1..=64`。这些区间的「建议」只是让实现有 fail-closed 的边界，不是科学结论；owner 若要收窄（例如禁止 `π = 1` 或 `disaster_prob = 0`），同批改校验与 golden。

### 4.2 anchor 选择

`round_robin` 是 manifest 兼容的结构先例（[anchor manifest 笔记](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)），但模拟器的 `family(i) = i mod F` 不是 manifest 的族内 hash 排序，也不是概率抽样；`srs` 是唯一能谈对 universe `μ` 做抽样推断的模式，且跨 n 不嵌套；`fixed_ids` 是把真实 manifest 顺序搬进模拟器的桥，但 task ID 到 universe 下标的映射在工具外，必须单独记录。owner 需要签主网格用哪一档、以及是否允许同一份报告混用两档（当前设计是 request 级只能一档，比较需两次运行）。

### 4.3 是否允许新模型进入 C2 输入

不允许。M3/M4/M5 的输出是注入假设下的机械比例，不是实测，也不是 power proof；它们不能替代真实 anchor pilot，不能用来签非劣 margin，不能把「在 M3 下仍能检出」写成成功率。允许的用途只有两个：一是规划阶段的阈值敏感性分析，二是设计验收（例如「同一 n 下集中或单点退化比 iid 更难检出或更易误拒」的方向性检查）。任何把新模型比例写进 claim grade 或 C2 前件的做法都越界。

### 4.4 与 T-03 的关系

T-03 的 `point_only_rejects` 与 `point_or_upper_rejects` 是两套 REJECT 语义，且 `point ≤ δ < upper` 归 C1 还是 REJECT 仍未签（[S2 阈值](2026-11-14-res1-s2-thresholds.md) T-03）。M3/M4/M5 只改变退化分布，不改变 rule 轴：同一 cell 上必须同时跑两条 rule，保留 rule 作为独立轴，否则无法看小 n 的 FRR 差异。新模型不得引入第三种 rule，也不得在某个 kind 下默认采用某条 rule。

## 5. 缺口

- 没有实测 ICC、q、run 噪声或 σ_d；`π`、`q_low`、`q_high`、`base_q`、`ρ` 全部是声明值，不是拟合或估计值。
- 没有 family 任务池：模拟器的 family 是按 universe 下标取模的结构替身，大小只差 1；仓内只有 4 family、6 条 toy anchor，真实族大小不等且与难度混杂，`F < 10` 时 ICC 不可估。
- 没有 owner 签署：N、F、K、π、q、ρ、aggregation、anchor_selection、rule semantics 与 8 轴定义全部未签。
- 没有 per-family 或 per-selection 的诊断输出：`SimCell` 不带 `design_effect`、`represented_families`、`n_eff`，M3 的族级率与 M4 的命中概率要靠解析计算或特定 δ 反推。
- 没有 corrected bound：exact CP 上界仍是 iid 规则，在 M3/M5 过散下会失去名义覆盖；cluster-robust 方法需要至少 10 到 20 个 cluster，当前不满足。
- 没有 beta-binomial 变体、M4 severity、固定受影响族数变体；它们都只是本文记录的候选，不是已实现能力。
- 没有跨模型 CRN：legacy M1/M2 与新 kind 的随机流不同，不能把 M1 与 M3 的差异读成纯结构差异；M5 的 trial 流也不共享任务残差。
- 没有真实 stochastic harness 来标定 M5；B1 的 σ_run/ICC 实测仍缺，M5 的默认参数无从落地。
- 没有把 `anchor_order` 与真实 task ID 的映射固化；工具只接受 universe 下标，映射与许可证仍需外部记录。
- 仿真是注入假设，不能证明真实退化结构；按仿真曲线调阈值会产生 Goodhart。

## 6. 实施计划

### 6.1 文件级改动

`packages/orsi-eval-demo/src/res1_anchor_sim.rs`：新增 `ModelKind` 三个变体与 `as_str`；`Model` 增加新参数的可选字段；`SimRequest` 增加 `universe_n`、`family_count`、`anchor_selection`、`selection_seed`、`anchor_order`；`parse_request` 解析新字段；`parse_model` 增加三个 kind 分支与各自必填/范围错误，并更新 unknown-kind 的 expected 列表；新增 `validate_models` 做 §2.6 的组合校验；新增 `family_of(index, family_count)`、`anchor_indices(...)`、`universe_uniform(...)`、`family_uniform(...)`、`disaster_uniform(...)`、`run_uniform(...)`、`trial_uniform(...)`；把内层循环抽成 `replicate_degraded(model, request, n, replicate, &anchor) -> usize`，legacy 两个分支保持现有抽签次数与顺序；`request_digest` 增加三个 per-kind 分支与 request 字段条件插入；`caveats` 改为接受 `has_new_kind`/`has_mixed`，legacy 六条原样保留；`deterministic` 保持只按 `FixedK`。

`packages/orsi-eval-demo/tests/res1_anchor_sim.rs`：新增 §3 的测试；不改现有 34 项的断言。

`packages/orsi-eval-demo/README.md`：补新字段、kind、digest 形状、caveat 与新示例；示例的 digest 与输出行要作为新 golden 冻结。

`.agents/notes/implemented/architecture/2026-11-15-res1-anchor-sim.md`：在现有 anchor-sim 笔记追加 M3/M4/M5 状态、取舍与否决项，并互相链接本文；本轮没有新建第二份 note。

`packages/orsi-eval-demo/src/main.rs`：预计不改；flag、退出码与人类输出形状沿用现有 `--res1-anchor-sim` 入口，只有新增字段进入 report 时才需要动，而本设计要求 report 形状不变。

### 6.2 实施顺序

一，冻结 kind 字符串、字段名与范围，先只加 request 字段、校验与 digest 分支，保持 legacy 输出逐字节不变。二，加 selection 与 universe 流工具，落 M3 与它的解析 golden。三，加 M4 与 `fixed_k` 对照 golden。四，加 M5 与 `K = 1`/`ρ = 0` 的归约 golden。五，加条件 caveat、README 示例与新 note。六，跑完整验收。

### 6.3 验收命令

```bash
cargo fmt --all -- --check
cargo clippy -p orsi-eval-demo --all-targets --offline -- -D warnings
cargo test --workspace --offline
node .agents/tools/check-docs.mjs --strict
```

外加手工复算 README 中 legacy 示例的 `request_digest` 与 8 行 cell 输出，以及新示例的 digest；两者都必须与冻结 golden 一致。

## 相关

- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [RES-1 S2 pilot 设计](2026-11-14-res1-s2-pilot-design.md)
- [RES-1 离线 pilot 构造](2026-11-15-res1-offline-pilot-construction.md)
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 anchor-sim 笔记](../notes/implemented/architecture/2026-11-15-res1-anchor-sim.md)
- [RES-1 anchor manifest 笔记](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)
- [评测器 README（`--res1-anchor-sim`）](../../packages/orsi-eval-demo/README.md)
- [res1_anchor_sim 实现](../../packages/orsi-eval-demo/src/res1_anchor_sim.rs)
- [res1_anchor_sim 测试](../../packages/orsi-eval-demo/tests/res1_anchor_sim.rs)