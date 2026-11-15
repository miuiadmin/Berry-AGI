# Agent Note: RES-1 anchor 阈值确定性 Monte Carlo 校准器 `--res1-anchor-sim`

Status: implemented — 新增只读 `--res1-anchor-sim <path>`，读本地 `res1-anchor-sim-request-1` 输出 `res1-anchor-sim-1`，用 std-only splitmix64 与按 `(seed, n, replicate)` 派生的 SHA-256 seed 模拟 anchor 退化事件，按单侧 exact 二项上界套用 `point_only_rejects`/`point_or_upper_rejects` 规则，给每个 `(n, delta_pp, rule, model)` 的 reject/C1/C2 比例、Wilson 95% 区间（`fixed_k` 为退化区间）与 mean point/upper；不调用模型、不联网、不写文件、不测量、不签署阈值。2026-11-15 同批扩展 M3/M4/M5：新增 `family_clustered`/`single_disaster`/`run_noise` 三个 kind 与 request 级 universe/anchor selection 字段，legacy 行为、digest 与 JSON shape 逐字节不变。

## 背景

[RES-1 设计草案](../../../plans/2026-11-13-res1-design.md)、[S2 pilot 设计](../../../research/2026-11-14-res1-s2-pilot-design.md)与 [S2 阈值研究](../../../research/2026-11-14-res1-s2-thresholds.md) 里的 anchor 非劣阈值（如 29 条 anchor 配 10pp margin）目前只有 planning 侧的 exact 上界与手算，没有工具回答「在这些阈值与这些退化假设下，reject/C1/C2 的比例大约是多少」。`--res1-plan` 只算单点 planning 数值，`--res1-anchor-manifest` 只生成确定性 task 集合，`--res1-check` 只做 claim 结构检查；缺一个可复算、离线、不依赖外部统计包的阈值行为模拟入口，导致实验卡里的阈值比较只能靠口头推演，也无法比较不同模型假设下的敏感度。

## Decision

- 新增 `--res1-anchor-sim <path>`，只读一份本地 `res1-anchor-sim-request-1` request，输出 `res1-anchor-sim-1`。它不跑 suite、不调用模型、不联网、不写文件。必填 `schema_version`、`seed`（非空）、`replicates`（1..=100000）、`alpha`（开区间 (0, 0.5]；单侧水平高于 0.5 时 exact 上限可能低于点估计，不再构成上界，因此拒绝）、`n_values`（非空、严格升序、每项 1..=100000）、`delta_pp`（非空、严格升序、每项开区间 (0,100)）、`rules`（非空、去重，值 `point_only_rejects`/`point_or_upper_rejects`）与 `models`（非空）。每个 model 必填 `id`（非空且唯一）与 `kind`（`independent`/`fixed_k`）：`independent` 必填 `q`，`fixed_k` 必填 `k`（0..=n；因同一 model 覆盖全部 cell，要求 `k` 不超过 `n_values` 的最小项）。可选 `min_anchor_n`（>=1）只做输出提示。未知字段忽略；缺必填、类型、枚举、重复 rule/model id、非法范围都是 typed error（退出 1）。
- `q` 的接受范围是 `[0, 1]` 而不是字面上的 `(0, 1]`：验收用例要求 `q=0` 能表达「从不退化」并据此复算 `1 - alpha^(1/n)`，而 `q=0` 在 Bernoulli 模拟里语义明确。`q=0` 永不退化、`q=1` 全部退化，两者与 seed 无关；`fixed_k` 由构造确定，不消耗 PRNG。
- 确定性：每个 replicate 的 splitmix64 seed 只由 `sha256(seed + "\n" + n + "\n" + replicate_index)` 派生，取 digest 前 8 字节大端作为初始 state。不用系统随机、时间或进程熵，因此同一 request 与同一二进制逐字节复现；不引入任何新依赖。对 legacy `independent`/`fixed_k`，seed 不依赖 `delta_pp`、`rule` 或 model，所以同一 `n` 下所有 cell 复用同一组 uniform（common random numbers）：规则与阈值的差异是配对比较，同 `n` 的不同 `q` 模型也看到同一组 uniform（更小的 `q` 只退化更大 `q` 退化任务的子集）；只有换 `seed` 或 `n` 才换独立流。M3-M5 的流分层与 CRN 条件见 §M3/M4/M5 扩展，不能把这句话外推到新 kind。
- 每个 replicate 生成 `n` 个 anchor 任务的退化事件：`independent` 逐个 Bernoulli（每次一个 53-bit uniform），`fixed_k` 固定 `k` 个；point estimate 为 `100 * degraded / n` 百分点。单侧 exact 上界取「满足 `P(X <= k; n, p) >= alpha` 的最大 `p`」：`k=0` 用闭式 `1 - alpha^(1/n)`，`k=n` 返回 1，其余用 log-space 二项 CDF（log-sum-exp 累加）加二分求根，不用正态近似；`P == alpha` 的平局用相对对数容差按 `>=` 通过。
- 决策按请求规则逐 replicate 计数：`point_only_rejects` 下 `point > delta_pp` 记 reject，否则 `upper > delta_pp` 记 C1，否则 C2-eligible；`point_or_upper_rejects` 下 `upper > delta_pp` 记 reject，否则 C2-eligible，它是 S2 T-03 规则列的直译（REJECT iff upper > δ），没有 C1 分支，因此该规则下 `c1_rate` 恒为 0，`c2_rate` 也不是 T-03 暂定列把 `point <= δ < upper` 记 C1 的读法；两种读法都未获 owner 签署。比例用 `count/replicates`，另报 `mean_point_pp`、`mean_upper_pp` 与比例的 Wilson 95% 区间（`z=1.959963984540054`，与 `--stats` 同式，边界 1e-12 内吸附到 0/1）；`fixed_k` 的 replicate 完全确定且相同，不是独立 Bernoulli 试验，其区间直接给退化 `[rate, rate]`，不报 Wilson 伪重复。
- cell 按 `n_values`、`delta_pp`、`rules`、`models` 的输入顺序嵌套排列，key 为四元组。`request_digest` 是规范化 request（只保留已知字段、键排序的紧凑 canonical JSON、`min_anchor_n` 缺省时不序列化）的 SHA-256，因此字段重排、JSON 空白与未知字段都不改变 digest。`seed`、`replicates`、`alpha`、`n_values`、`delta_pp`、`rules` 与 `models` 的规范化值（`id`/`kind`，以及该 kind 对应的 `q` 或 `k`；另一 kind 的字段与未知字段不参与）任一变化都会改变 digest，`min_anchor_n` 的出现或变化也会改变 digest。
- `min_anchor_n` 是标注而不是门槛：`n < min_anchor_n` 的 cell 记 `status=below_min_anchor_n`，否则 `ok`；它不改变任何模拟事件、比例或决策，也不让命令失败。这样既能让输出提示「这个 n 低于 claim 侧最小 anchor 要求」，又不把模拟结果伪装成阈值裁决。
- CLI 只允许 `--json` 同伴；缺值、多余 positional 与任何其他 flag 混用退出 2；文件缺失、坏 JSON、未知 schema、非法字段退出 1；成功退出 0，`status=below_min_anchor_n` 不影响退出码。人类摘要每个 cell 一行，给 n/delta/rule/model、reject/c1/c2、mean point/mean upper 与 status。
- 报告固定 caveats：`simulation_not_measurement`、`models_are_injected_assumptions`、`thresholds_are_inputs_not_signed`、`not_a_power_proof`、`point_or_upper_is_literal_t03_row`，另加 `min_anchor_n_is_display_only`。这些措辞是输出契约的一部分，测试断言其 token 存在。

## 备选

- 用系统随机或时间种子：不可复算，同一 request 两次运行会给出不同比例，也破坏实验卡的可审计性。否决。
- 引入外部统计库（如 rand/statrs）做 PRNG 或 Clopper-Pearson：增加依赖与供应链面，且 exact 上界只需 log-space 二项 CDF 与二分。否决。
- 把 `q=0` 按字面 `(0,1]` 拒绝：会让验收要求的零事件基线无法用 `independent` 模型表达，只能借 `fixed_k k=0`，与设计意图（比较两种模型假设）冲突。选择接受 `[0,1]` 并在文档中写明边界语义。
- 让 `min_anchor_n` 改变模拟（例如低于门槛直接记 reject）：会把一个纯展示提示变成未签署的阈值判决，超出本轮「校准」范围。选择只改 status。
- 用正态近似算上界：小 n 与极端 k 下误差不可控，且 RES-1 既有工具明确使用 exact 方法。否决。
- 把 `rule`/`delta_pp`/model 绑定进每个 cell 的随机流：会让规则与阈值的差异混入独立 Monte Carlo 噪声，无法做配对比较。选择只按 `(seed, n, replicate_index)` 派生，使同一 `n` 下所有 cell 共享 common random numbers；代价是每个 cell 不再有“私有”随机流，但单 cell 仍可由 request 完整复算。
- 对 `point_or_upper_rejects` 采用 T-03 暂定列的 C1 读法（`point <= δ < upper` 记 C1）：S2 的规则列与暂定列本身矛盾，owner 未签署；本轮选择直译规则列并加 `point_or_upper_is_literal_t03_row` caveat，不擅自替 owner 选边，也不新增第三套规则变体。

## 后果

- 仓库现在可以用 `--res1-anchor-sim` 在本地复算 anchor 阈值在各注入模型下的 reject/C1/C2 比例与 exact 上界均值；初版 `tests/res1_anchor_sim.rs` 34 项与模块内 5 项单元测试覆盖零事件基线（n=5→45.07pp、n=29→9.81pp）、`fixed_k` 边界与 exact 上界（含 k=2/n=5、k=10/n=29、k=999/n=1000 与下溢路径）、PRNG 金标计数/均值、`mean_point` 对 `q` 的 3 SE 统计检查、同一 `n` 的 common random numbers、Wilson 参考值、q=1 全 reject、同 seed 复现、不同 seed 计数不同但比例接近、输出顺序、`fixed_k` 退化区间、`min_anchor_n` 只改 status、digest 的规范化与稳定性、全部 typed error、CLI 退出码/JSON shape/人类输出/不写文件；M3-M5 扩展后为 76+14，见下节。
- 它不测量任何真实模型或任务集：`q` 与 `fixed_k` 是注入假设，不是拟合参数，比例只描述模拟集合；`independent` 的 Wilson 区间把同一 cell 的 replicates 当作独立试验，不建模任务间相关性，区间可能偏窄；`fixed_k` 的区间是退化 `[rate, rate]`，不表示抽样不确定性。它不是 power calculation，不能保证真实效应会被检出，也不能充当 claim grade 证据。
- `alpha`、`delta_pp`、`n_values`、`rules` 与 `min_anchor_n` 都是 request 输入，不是 owner 签署的 RES-1 阈值；本命令不签署、不批准、不改变阈值，也不改变任何 claim/grade。
- 运行时间随 cell 数 × `replicates` × `n` 增长；exact 上界按 `(n, degraded)` 在本次运行内缓存，`fixed_k` 不消耗 PRNG，但大 `n` 配大 `replicates` 的 `independent` 矩阵仍会很慢。这是模拟语义的直接代价，本轮不额外加总工作量上限。

## M3/M4/M5 扩展（2026-11-15）

设计与证据标签见 [RES-1 anchor 仿真 M3/M4/M5 设计提案](../../../research/2026-11-15-res1-anchor-sim-m3-m5.md)；本节只记实现取舍与落地结果。

- 保持 `REQUEST_SCHEMA=res1-anchor-sim-request-1` 与 `SCHEMA_VERSION=res1-anchor-sim-1`，不升 request-2：现有测试把 `res1-anchor-sim-request-2` 钉成 unsupported，新增可选字段与 kind 本身是向后兼容增量，旧 request 的 canonical JSON、`request_digest` 与 8 行输出必须逐字节不变，README 的 legacy digest `969df6c7...` 继续作为 golden。新请求级字段 `universe_n`、`family_count`、`anchor_selection`、`selection_seed`、`anchor_order` 全部只在出现时插入 canonical JSON，沿用 `min_anchor_n` 的条件插入模式，绝不插 null。
- universe 与 anchor selection 放 request 级而不是 model 级：anchor 集属于一次评测，若按 model 放，同一矩阵会出现不同 anchor 共用一个 digest 的不自洽情形。`round_robin` 取 `{0..n-1}`，`fixed_ids` 取 `anchor_order` 前 n 项，二者跨 n 嵌套；`srs` 用 `selection_seed` 做无放回抽样，跨 n 不嵌套。因此同一 `selection_seed` 的 SRS anchor 是冻结的，单个请求只能观察条件命中率；设计提案里 `m4_family_hit_matches_hypergeometric` 的 0.8409 是跨 SRS anchor 的期望，集成测试用「条件期望 0.75 + 400 个 selection seed 平均」两步验证，而不是把单个冻结 anchor 当成重复抽样。
- 三个新 kind 的生成过程按提案实现：`family_clustered` 为族级 `Bern(affected_family_prob)` 两点混合（`family_q_low`/`family_q_high`），`single_disaster` 为 `base_q` 逐任务退化加一次均匀单点灾难（`disaster_unit=task|family`，severity 固定 1），`run_noise` 为每 run 共享 `Bern(run_shift_prob)` regime 的 `run_count` 次嵌套 trial 加 `any_fail`/`majority_fail`/`all_fail` 聚合（majority 严格多于半数，偶数平局不算失败）。参数全部必填、范围校验、无默认值；不实现 beta-binomial、固定受影响族数、severity 或第三种 rule，这些仍是未签候选。
- 随机流：新 kind 使用 `universe-task`、`family`、`disaster`、`run`、`trial` 五条按 purpose 前缀派生的 n-invariant 流，anchor 选择另用 `anchor-selection` 流 keyed on `selection_seed` 与 n；legacy `independent`/`fixed_k` 保持 `(seed, n, replicate)` 旧流与旧抽签次数。`family_clustered` 与 `single_disaster` 都从 universe-task 流抽任务残差，因此仅在 `family_q_low == base_q` 时，`family_clustered` 的 `affected_family_prob=0` 与 `single_disaster` 的 `disaster_prob=0` 逐 replicate 共享退化集，可作跨模型 golden；阈值不同则不共享。`run_noise` 只用 run/trial 流、不读 universe-task，与 M3/M4 也不共享。legacy 与新 kind、M3 与 M5、M3 与 M4（除上述零效应角落）、SRS 跨 n 或跨 selection_seed、以及 legacy 跨 n 都不是 CRN 配对；混合请求不构成跨模型配对，CRN 也不是跨结构不同模型的方差保证。
- 解析后统一 `validate_request` 做 fail-closed 组合校验，顺序固定：新字段但无新 kind、新 kind 缺 `universe_n`/`anchor_selection`、`universe_n` 越界或小于最大 n、`family_count` 缺失/多余/越过 `universe_n`、selection 模式与 `selection_seed`/`anchor_order` 错配、`anchor_order` 重复/越界/长度不足；各 kind 的必填与范围在 `parse_model` 内校验。新字段出现在 legacy kind、别的 kind 或 `q`/`k` 出现在新 kind 上都是 typed error；legacy `independent`/`fixed_k` 之间的 `q`/`k` 交叉忽略规则只保留在这两者之间。unknown-kind 的 expected 列表更新为五个 kind，现有测试只断言 `unknown kind` 子串。
- `SimCell` 与 `SimReport` 形状不变：cell 仍是 14 键，report 仍是五个顶层键，不输出 `design_effect`/`represented_families`/`n_eff`；新 kind 的 ICC、命中概率与有效 n 只能由 request 参数解析计算，这是已记录的缺口。`deterministic` 仍只对 `fixed_k` 为 true，新 kind 一律 Wilson（含退化参数角落），并用 `new_kind_intervals_are_replicate_level` caveat 声明是 replicate 级 MC 摘要。caveats 在 legacy 六条原样保留的前提下按 request 条件追加六条新 caveat，混合时再追加 `mixed_kinds_are_not_cross_model_paired`。
- 同批更新评测器 README 的 `--res1-anchor-sim` 段，新增混合示例的 digest `b019d570...`、8 行输出与 legacy 示例一并冻结为 golden：`mixed_example_matches_readme_golden` 复现 README 的请求并断言 digest 与 8 个 cell 的全部数值。测试从 34 项集成 + 5 项模块内扩展到 76 项集成 + 14 项模块内，覆盖新旧 JSON shape、旧 digest 逐字节 golden、解析校验、解析极限、随机流 n 不变量与可复现性、digest 与 caveat 条件性、CLI 退出码，以及 M4 `base ∪ disaster unit` 并集语义（含 `base_q=1` 与 `base_q, disaster_prob>0` 的 task/family 回归）、M5 每 run regime 的闭式均值、M3 `π=1`/`q_low=q_high` 归约与不等族大小 `N=13,F=4`。包 README 的源/测试清单已同步为 76/14。
- 未实现 `models` 数组的「同参数、不同 id」等价去重：设计提案 §1.5 提出 id 必须标识参数集，但本轮仍只校验 id 唯一；现有 `same_n_cells_share_common_random_numbers` 用两个同 `q` 的 independent 模型证明 CRN 位级相同，若改为 typed error 需同批修改 request 契约与测试。该限制在 owner 决定是否把 §1.5 落为 request 规则前不收紧。
- 仍未签署（D-01 至 D-16）：kind 字符串与字段名、分布族、族效应形式、`disaster_unit` 主网格、灾难频率、severity、M5 语义、K 与 aggregation、selection 默认、参数层级、能否进入 C2、与 T-03 的关系、过散上界、per-cell 诊断、工作上限与少族报告口径。仿真是注入假设，比例不是实测、不是 power proof，也不能用于签非劣 margin；本轮没有把任何新模型写进 claim grade 或 C2 前件。

## 相关

- [RES-1：change-centric RSI/Agent 评测标准（设计草案）](../../../plans/2026-11-13-res1-design.md)
- [RES-1 S2 pilot 设计](../../../research/2026-11-14-res1-s2-pilot-design.md)
- [RES-1 S2 阈值研究](../../../research/2026-11-14-res1-s2-thresholds.md)
- [RES-1 anchor 仿真 M3/M4/M5 设计提案](../../../research/2026-11-15-res1-anchor-sim-m3-m5.md)
- [RES-1 决策计算器笔记](2026-11-13-res1-decision-calculator.md)
- [RES-1 anchor manifest 笔记](2026-11-14-res1-anchor-manifest.md)
- [评测器 README（`--res1-anchor-sim` 输入输出与示例）](../../../../packages/orsi-eval-demo/README.md)
- [res1_anchor_sim 实现](../../../../packages/orsi-eval-demo/src/res1_anchor_sim.rs)
- [res1_anchor_sim 测试](../../../../packages/orsi-eval-demo/tests/res1_anchor_sim.rs)