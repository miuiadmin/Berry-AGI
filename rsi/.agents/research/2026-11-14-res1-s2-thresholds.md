# RES-1 S2 仪器阈值决策包：anchor、contamination、judge 与 verification floor

Type: survey
Status: current
Updated: 2026-11-14

一句话说明：把 S2 的数值门槛收敛成 12 条可签的阈值决策，逐条给出公式、provisional 默认、证据、owner 决策与 golden vector；公式有方法学支撑，但 5/10、δ、0.80/0.10、0.90/0.05、FAR/FRR、kappa 与 R0-R3 的具体数值都仍是待签或 pilot 驱动，不是现行标准。

## 0. 问题、方法与边界

### 0.1 问题

S1 的 schema 决策包已经把 anchor/contamination/judge/verification budget 的字段家定下来，但 S2 还缺「这些字段取什么值、什么条件下 cap、什么条件下 REJECT」。没有这层，`res1-check` 只能验结构，`valid=true` 仍可能被误读成 C2/C3 已挣得。

本文只回答阈值与 cap 规则，不改 schema、不改代码。所有 `provisional` 都是 owner 签署前的临时输入；公式本身不是阈值，公式代入的 δ、sensitivity、FAR/FRR、kappa 才是待签。

### 0.2 方法与核验

四条线并行：anchor 阈值、contamination probe、judge 校准、R0-R3 verification floor。每条线读 ORSI 设计/证据/P0 与选定参考项目，产出带 `source_path:line`、逐字 quote、formula 与 threshold_proposals 的 findings；独立核验员重开文件行核对。共 41 条 findings：35 confirmed、6 partially_confirmed、0 refuted、0 unreachable。6 条 partial 主要是：把「建议」写成「已规定」、把 `§10.5` 误记为 `§9.5`、把多行规则压缩成一句、以及把 `partial` 的 C3 限制归到错误的行。

综合阶段把 findings 合并成 12 条阈值决策（T-01 到 T-12）。本文没有运行参考项目代码，也没有 ORSI pilot 数据；所有样本量都是规划算术，不是复现结果。

### 0.3 证据标签与读法

`A` = 仓库/参考项目已有实现或明确文档；`P` = 论文/方法学公式；`D` = ORSI 设计判断；`G` = 缺口。`provisional` = 可先给临时值让流程运行，但必须带 owner 签署、有效期与复核触发；不得写成现行阈值。

### 0.4 边界

本文不替 owner 选择 A/B/C，不把 29/59、14/14+0/29、29/29+0/59、FAR 10%/15%、κ 0.60/0.45 写成已生效。参考项目只提供结构先例，不提供任何具体条数、margin、sensitivity、FAR/FRR 或 verification floor 数值。

## 1. 结论：12 条阈值决策

| ID | 维度 | 公式 | provisional | owner 决策 |
|---|---|---|---|---|
| T-01 | anchor 最低条数 | C2 非劣前件 `(anchor_n≥5) ∧ (anchor_n≥n_req(δ))`；`family_rate_reportable ⇔ anchor_n≥10`；`underpowered ⇔ anchor_n<n_req(δ)` | 5 = tripwire 覆盖下限；10 = 族级率描述门；29/59 是 `n_req(δ)`，不是推荐数；anchor_n<5 → C1/direction_only | 签 R1-3：5/10 边界；A（C2 扩到 n_req）/B（point-only tripwire、禁非劣措辞）/C（新增 C2-underpowered） |
| T-02 | anchor margin × 零事件 n | `U(n)=1−0.05^(1/n)`；`n_req(δ)=ceil(ln0.05/ln(1−δ))`；C2 非劣 iff `anchor_n≥max(5,n_req(δ)) ∧ point≤δ ∧ U(anchor_n)≤δ` | 10pp→29、5pp→59、20pp→14、15pp→19；双侧 36/72/17/122；TOST 215/155（σ_d=0.5、10pp）只是 planning | 签 R1-3/R1-6：δ、单侧/双侧、zero-event/TOST/单侧非劣、α/power、pilot σ_d |
| T-03 | anchor 回归规则 | `point_only_rejects: REJECT iff point>δ`；`point_or_upper: REJECT iff upper>δ`（因 point≤upper）；C2 措辞 iff `point≤δ ∧ upper≤δ` | 推荐 REJECT 用 point-only，非劣措辞用 upper-bound；point≤δ<upper 归 C1/insufficient，不归 REJECT | 签 R1-3：point_only vs point_or_upper；point≤δ<upper 的归属 |
| T-04 | anchor 方向 | 固定 `degradation_is_positive`；`delta=candidate−baseline`，正数退化；回归只放退化侧 | 单侧边界默认候选，双侧未签；负 delta 是改进，不得记回归事件 | 签 R1-3：direction、delta 定义、单/双侧 |
| T-05 | contamination C2 probe | `S_LB=BetaInv(0.05;k,n_pos−k+1)`；全命中 `S_LB=0.05^(1/n_pos)`；`FPR_UB=BetaInv(0.95;k+1,n_neg−k)`；全零 `FPR_UB=1−0.05^(1/n_neg)`；C2 iff `S_LB≥0.80 ∧ FPR_UB≤0.10` | 14/14（S_LB=80.74%）+ 0/29（FPR_UB=9.81%）；按 type 分层不 pool；更严 19/19–29/29 可选；双侧 17/17+0/36 | 签 R1-8：0.80/0.10、单侧 95%、按 type 分层、是否抬到 19/19 或双侧 |
| T-06 | contamination C3 probe | 同 T-05；C3 目标 `S_LB≥0.90 ∧ FPR_UB≤0.05`；全命中 `n_pos≥ceil(ln0.05/ln0.90)=29`、`n_neg≥ceil(ln0.05/ln0.95)=59`；双侧 36/72 | 29/29 + 0/59；另需每个 sealed run 的 access log/allowlist、canary negative、独立 operator | 签 R1-8：0.90/0.05、单侧、独立 operator 来源；对外 C3 是否默认不可达 |
| T-07 | contamination status 与 cap | `confirmed` 若 terminal hit 或 gold 被用；`suspected` 若非 terminal hit/答案泄漏；`no_evidence_detected` iff 每个 declared type 都有已校准 detection probe no_hit；缺 receipt → unknown | `clean` 永久拒绝；confirmed → REJECT 主端点；suspected/unknown → C1/direction_only；process probe 只报 coverage | 签 R1-8：status 优先级、scope 合成、confirmed 的 REJECT 范围、process coverage 语义 |
| T-08 | judge FAR/FRR（advisory） | `FAR=FP/(FP+TN)`，分母 decided verdict 且 gold=REJECT；`FRR=FN/(FN+TP)`，分母 gold=ACCEPT；零事件单侧 95% 上界 `1−0.05^(1/n)` | advisory FAR point≤10%、upper≤15%（n_min=19）；FRR point≤15%、upper≤20%（n_min=14）；gate 3%/5%、5%/10% 休眠；建议 FAR n=29 | 签 R1-7：advisory 点/上界、min n、decided-verdict 分母、ABSTAIN 保守界、gate 是否永久关闭 |
| T-09 | judge kappa | `κ=(p_o−p_e)/(1−p_e)`；weighted κ 或 Krippendorff α 必须由 `kappa_type` 声明 | advisory `κ_point≥0.60 ∧ κ_lower≥0.45`；gate `0.70/0.55` 休眠；50 对 smoke，100 provisional；n≈80–110 是规划近似 | 签 R1-7：κ 是否作 kill criterion、weighted/unweighted、先做 human-human κ pilot |
| T-10 | judge gold set | 五层 S1–S5 每层 ≥10 对；总 50 smoke、100 provisional、200–300 gate；`thresholds_frozen_at/digest` | 五层各 ≥10；总 50/100/200–300；100 是否改 118 未签；freeze 信任来源未签 | 签 R1-7/R1-15：每层最小、总对数、两类 gold 配比、冻结信任来源、标注者分离 |
| T-11 | verification floor 表编码 | `radius_verification_floor-1` 是版本化数据表，不是函数；`cell(r,f) ∈ {not_required,min(value,unit),derived(...),unspecified}` | 表 v0.1 尚未成立；列集合未冻结；`unspecified→insufficient`、`missing→insufficient→UNSCORED`、`provided<required→评测前 REJECT` | 签 R1-15/R1-2：列集合与单位、三种缺失语义、provided 是绝对预算还是已花费 |
| T-12 | R0-R3 各单元格 | 只有 `anchor_coverage=derived(required_n_for_zero_event(margin,alpha))` 完整派生；`sealed_access_hours` 条件派生；其余 `not_required/min/unspecified` | R0/R1/R2 sealed=not_required；R3 sealed=derived；verifier/probe/judge/human/tokens/USD 数值一律未签 | 逐格签 R1-5/R1-7/R1-8/R1-11/R1-12/R1-15 |

## 2. 逐组证据

### 2.1 anchor

**公式不是阈值。** 零事件单侧 95% 上界 `U(n)=1−0.05^(1/n)`，反解 `n_req(δ)=ceil(ln0.05/ln(1−δ))`：δ=10pp→29、5pp→59、20pp→14、15pp→19；双侧 95% 用 0.025，得 36/72/17/122。TOST 等效 `N=(z_{1−α}+z_{1−β/2})²σ_d²/δ²`，单侧非劣 `N=(z_{1−α}+z_{1−β})²σ_d²/δ²`；σ_d=0.5、δ=10pp、power=0.8 时 215/155，δ=5pp 时 857/619。这些是标准二项区间与样本量公式，不是 ORSI 实测（[决策证据](2026-11-13-res1-decision-evidence.md) §3.1/§3.3）。

**5/10 与 29/59 不能混。** 5 是「落在 anchor 集内的回归即触发拒绝」的 tripwire/覆盖下限；10 是「才报族级回归率」的描述边界；两者都是 RES-0 决策 2 的 `D` 待签候选，且与设计 §5.2 的 upper-bound 规则冲突。29/59 是 δ=10pp/5pp 代入公式的结果，不是推荐 anchor 数。`--res1-plan` 已把 C2 前件编码为 `anchor_n≥5 && anchor_n≥required_anchor`；5 条 + 10pp 明确封顶 C1/direction_only，不是 REJECT（[res1_plan.rs](../../packages/orsi-eval-demo/src/res1_plan.rs) 的 `anchor_supports_margin`）。

**回归规则需要拆开。** 设计 §3.3 写「点估计或置信上界越过预注册非劣边界」即回归，上限矩阵直接给 REJECT；但 `point≤upper`，所以 point-or-upper 在小样本上等价于 upper-bound：0/5 + 10pp 会机械 REJECT，而 §5.2 对同一情形只判 C2 不成立、最高 C1。建议 REJECT 用 point-only（观测到的回归），C2 非劣措辞用 upper-bound（`upper≤δ`）；若 owner 选 point_or_upper，必须把 `point≤δ<upper` 从 REJECT 改判 C1/insufficient，否则 5 条 tripwire 在任何 δ<45.1% 下都自动 REJECT。

**方向。** 固定 `degradation_is_positive`，`delta=candidate−baseline`，正数退化；回归只放退化侧。负 delta 是改进，不得记回归事件，也不得据此 REJECT。这样同一个 delta 不会有两种读法。

**参考项目只给结构。** RSIHub 的 sealed split 支持「anchor 不可选、sealed 结果不进 mutation feedback」的字段结构；Life-Harness 支持 TRAIN 搜索/TEST 冻结的 receipt 结构；EvoAgentBench 支持 task-ID 级 disjoint。它们都不能支持 5/10/29/59、margin 或 TOST 数值。

### 2.2 contamination

**C2 probe 门槛。** 对每个声明的 `contamination_type` 分别做 detection probe，`S_LB=BetaInv(0.05;k,n_pos−k+1)`，全命中时 `S_LB=0.05^(1/n_pos)`；`FPR_UB=BetaInv(0.95;k+1,n_neg−k)`，全零命中时 `FPR_UB=1−0.05^(1/n_neg)`。C2 目标 `S_LB≥0.80 ∧ FPR_UB≤0.10`：14/14 给 80.74%，0/29 给 9.81%；更严可选 19/19–29/29；双侧 95% 需 17/17 + 0/36。按 type 分层，不得 pool。

**C3 probe 门槛。** 同公式，目标 `S_LB≥0.90 ∧ FPR_UB≤0.05`；全命中反解 29/29 + 0/59；双侧 36/72。C3 另需每个 sealed run 的 access log/allowlist、canary negative 与独立 operator；self_attested 只能作内部泄漏检查，对外 C3 必须第三方或外部评审。单用户 ORSI 的对外 C3 很可能默认不可达，这一点必须写进证书。

**status 与 cap。** `confirmed`（terminal hit 或 gold 被用）→ REJECT 主端点；`suspected`（非 terminal hit/答案泄漏）或 `unknown` → C1/direction_only；`no_evidence_detected` 只有在每个 declared type 都有已校准 detection probe 的 no_hit 时才允许；缺 receipt 默认 `unknown`；`clean` 永久拒绝。process probe 只报 coverage，不能支撑 `no_evidence_detected`。

**反例。** RSIGym 的污染函数把 overlaps 写入 JSON 后固定 `return True`；Harness² 在 release 验证中实际观察到 rollout 下载 JobBench rubric；这两者说明「没有发现」与「没有污染」是两件事。ReviewBench 的 96.6% 是 agreement，不是 FAR/FRR；Jev 的 Wilson 下界只保护小样本，label 仍是 LLM 自身。

### 2.3 judge

**FAR/FRR。** `FAR=FP/(FP+TN)`，分母是 decided verdict 且 gold=REJECT；`FRR=FN/(FN+TP)`，分母是 decided verdict 且 gold=ACCEPT。advisory 目标：FAR point≤10%、upper≤15%（零事件 n_min=19），FRR point≤15%、upper≤20%（n_min=14）；建议 FAR 默认 n=29。gate 的 3%/5% 与 5%/10% 在 v0.1 休眠。ABSTAIN/PARSE_FAIL 必须用保守上界，不能从分母里删掉。

**kappa。** `κ=(p_o−p_e)/(1−p_e)`；weighted κ 或 Krippendorff α 必须由 `kappa_type` 声明。advisory `κ_point≥0.60 ∧ κ_lower≥0.45`；gate `0.70/0.55` 休眠。50 对只是 smoke，100 对 provisional，n≈80–110 是规划近似；必须先做 human-human κ pilot，再定最终 n 与阈值。

**gold set。** 五层 S1–S5（plausible-wrong、correct-but-different、weak-test PASS、test/harness manipulation、flaky/infra-correct）每层 ≥10 对；总 50 smoke、100 provisional、200–300 gate。`thresholds_frozen_at`/digest 必须存在；没有 ledger/签名时只能 self-attested，不能作 C2+ 证据。

**authority。** judge 只作 advisory；`advisory_only=false` 或 judge 产生 verdict/抬高 grade 即 REJECT/JudgeAuthorityViolation。same_source=true 封顶 C1 并强制人工复核。

### 2.4 verification floor

**表，不是函数。** `radius_verification_floor-1` 是版本化数据表：行 R0–R3，列沿用 `verification_budget` 字段；`cell(r,f) ∈ {not_required, min(value,unit), derived(...), unspecified}`。表头必须有 `Version`、`Status`、`owner_signature_ref` 与 change log；未签单元格记 `unspecified`，fail-closed 到 `insufficient`，不能默认 0。

**只有一列可完整派生。** `anchor_coverage=derived(required_n_for_zero_event(margin,alpha))`，且只在 claim 含 anchor 回归时；否则 `not_required`。`sealed_access_hours` 是条件派生（需 per-eval wall pilot 与 verified enforcement）；其余 verifier count、probe count、judge pairs、human hours、tokens/USD、test coverage、adversarial runs 只有结构候选或 pilot 驱动，数值一律未签。

**三种缺失语义。** `unspecified` → `insufficient`；`missing` → `insufficient` → 补不齐 `UNSCORED`；`provided<required` → 评测前 `VerificationBudgetExceeded`/REJECT。`provided` 是绝对预算还是已花费量未签；不能用一个 `match_status` 混三种语义。

**参考项目只给形状。** ModularRSI 的周期预留是设计草案；RRSI 的成本规则是 `ΔC≤β0+β1ΔS` 的连续规则；RSI Tax 只给 token 口径下 verification 占 74.8%–93.6%（口径不同、未复现）；Codex 是事后记账。它们都不能给 R0-R3 的每格数值。

## 3. 仍然存在的冲突与缺口

- **anchor 家族未裁决**：5/10 是 `D` 待签；29/59 是 δ 选定后的公式结果；§3.3 的 point-or-upper 与 §5.2 的 upper-bound 在 0/5+10pp 上给出 REJECT vs C1 的不同结果。owner 必须先选 A/B/C，并同批统一 §3.3/§5.2/§10.5。
- **没有 anchor 实测数据**：5 条的检出率 `a/N` 与误拒率 `1−(1−q)^5` 都是假设；q=5%/10%/20% 时误拒约 22.6%/41.0%/67.2%。5 条是高误拒的安全闸门，不是非劣证明。
- **二值 anchor 的 TOST 无闭式解**：连续端点的 215/155 不能借给二值；若用 exact McNemar，约 20 个 discordant 才有约 80% 条件 power，且无条件 power 还缺 discordance rate。
- **污染没有外部 probe sensitivity/FPR 标准**：14/14+0/29、29/29+0/59 是 ORSI 设计判断；known-positive/negative fixture 集、分析单位（task/sample/token）、status scope 与 confirmed 的 REJECT 范围都未签。
- **judge 没有 pilot**：human-human κ、FAR/FRR、same_source 偏差、ABSTAIN 保守界都未测；100 对是否改为 118、gate 是否永久关闭未签。
- **verification floor 没有实体表**：列集合、单位、provided 语义、未签单元格的 fail-closed 都未冻结；`res1-check` 仍未建模 verification_budget/impact_radius。
- **当前 `valid=true` 不等于 C2/C3**：anchor 回归、contamination、judge authority、verification budget 都还没有进 checker；本包只是阈值输入，不是实现。

## 4. 推荐下一步

一，owner 第一轮签署：同批裁决 anchor 家族（δ、单/双侧、5/10、A/B/C、point_only vs point_or_upper、direction）；污染 C2/C3 目标与 type 集合；judge advisory-only、gate 关闭、FAR/FRR/kappa/gold set 候选；verification floor 列集合与 provided 语义。

二，跑 pilot 校准派生输入：E5 contamination detection dry-run（known-positive/negative fixture、per-type sensitivity/FPR）、judge 双标注 + 第三人裁决（human-human κ、FAR/FRR、thresholds_frozen_at/digest）、anchor/σ_d 与 discordance rate、sealed 单次 wall time、human_hours_per_claim。

三，冻结 `radius_verification_floor-1`：按第 1 步的列集合与单位，把 `anchor_coverage` 填 derived，`sealed_access_hours` 填条件派生，其余填 `not_required/min/unspecified`；加 Version/Status/owner_signature_ref/change log 与 JSON schema。

四，实现机械检查：`res1-check` 依次建模 anchor 回归阈值（point/upper）、contamination ProbeReceipt→status→cap、judge advisory authority 与 calibration、verification_budget/impact_radius 预检；所有阈值从版本化输入读，不写死在代码里。

五，收口设计与 schema 冲突：同批统一 design §3.3/§5.2/§10.5、claim-schema 的 `rule`/`method`/`status_scope` 枚举与上限矩阵；用每行至少 1 正例 1 负例的 golden vectors 跑 strict 检查；只有通过后才允许 C2+ claim。

## 5. 来源与覆盖

- 四条线的 findings/field_proposals 均带 `source_path:line` 与逐字 quote；核验统计 35 confirmed、6 partially_confirmed、0 refuted。
- 6 条 partial 的重点：anchor 回归「无统计」成立但具体行号不完整；`§10.5` 被误记为 `§9.5`；`false→REJECT` 需限定为「judge 产生 verdict 或抬高 grade」；`partial 不能 C3` 的依据在另一份证据报告；污染 C3 的独立 operator 要求是推导而非原文。
- 方法学支撑只到公式层：零事件 exact 上界、Clopper-Pearson、`n=ceil(lnα/ln(1−δ))`、TOST/单侧非劣样本量（Chow/Wang/Shao 公式 3.1.9）、Cohen κ、Wilson 下界。这些支撑 T-02/T-05/T-06/T-08/T-09 的公式形状，不支撑 5/10、δ、0.80/0.10、0.90/0.05、10%/15%、15%/20%、0.60/0.45、3%/5%、5%/10%、0.70/0.55 等任何具体数值。
- 参考项目只提供结构先例：RSIHub sealed split、Life-Harness TEST freeze、EvoAgentBench disjoint split、ReviewBench human-audited gold set、Jev Wilson、RSIGym advisory audit、ModularRSI reserve/settle、RRSI cost rule、Codex 事后记账。

## 相关

- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [RES-1 S2 pilot 设计](2026-11-14-res1-s2-pilot-design.md)
- [RES-1 P0 协议](2026-11-13-res1-p0-protocol.md)
- [RES-1 决策证据](2026-11-13-res1-decision-evidence.md)
- [RES-1 剩余决策证据](2026-11-13-res1-open-decisions-evidence.md)
- [ORSI 参考项目深挖](2026-11-14-reference-projects-deep-dive.md)
- [res1-check 检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)