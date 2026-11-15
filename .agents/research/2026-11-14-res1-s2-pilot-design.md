# RES-1 S2 pilot 设计：anchor、contamination、judge 与 verification floor

Type: survey
Status: current
Updated: 2026-11-14

一句话说明：把 S2 的 12 条阈值从「公式/待签」落成 6 张可执行 pilot 卡，逐张给出问题、设计、分析单位、样本量、产物、成功标准、owner 决策与风险；所有 pilot 都未运行，样本量是规划值，参考项目只提供结构先例，不提供数值。

## 0. 问题、方法与边界

### 0.1 问题

[RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md) 已经给出 12 条阈值（T-01–T-12），但阈值要变成可签署的默认值，还缺「先跑什么、跑完看什么、什么条件下停」。没有 pilot，5/10/29/59、14/14+0/29、29/29+0/59、FAR/FRR、kappa、R0-R3 floor 都只是公式或设计判断。

本文把阈值拆成 6 张 pilot 卡：anchor 选样/冻结、配对方差管线、anchor 阈值仿真、contamination fixture foundry、judge 校准链、verification floor 单元成本。每张卡都只做「测量输入」的准备，不产生 C2/C3/C4 claim。

### 0.2 方法与核验

四条线并行：anchor pilot、contamination pilot、judge pilot、verification floor pilot。每条线读 ORSI 设计/证据/P0 与选定参考项目，产出带 `source_path:line`、逐字 quote、protocol 与 pilot_proposals 的 findings；独立核验员重开文件行核对。共 38 条 findings：33 confirmed、5 partially_confirmed、0 refuted、0 unreachable。5 条 partial 的重点：RSIHub 的 anchor 只在起点/终点评，不是每个候选；Life-Harness 的冻结可被 `--fresh` 删除；RSIGym 的许可证是 CC BY-NC 4.0；task 单位是 ORSI 推论；judge 的 fresh re-label 是可选扩展。

本文没有运行任何参考项目代码，也没有 ORSI pilot 数据；所有 sample_size 都是规划算术。综合阶段把四条线合并成 6 张 pilot 卡与一条依赖顺序。

### 0.3 证据标签与读法

`A` = 参考项目/仓库已有实现或文档（静态读到）；`P` = 方法学公式；`D` = ORSI 设计判断；`G` = 缺口。`provisional` = 可先给临时值让流程运行，但必须带 owner 签署、有效期与复核触发。

### 0.4 边界

本文不替 owner 选择 A/B/C，不把任何 pilot 结果写成已验证。参考项目只提供结构先例：RSIHub 的 sealed anchor/receipt、Life-Harness 的冻结状态机、EvoAgentBench 的 task-ID disjoint、RSIGym 的 audit 形状、ReviewBench 的 gold set、Jev 的 Wilson、ModularRSI 的 reserve/settle。它们不提供 5/10/29/59、δ、sensitivity/FPR、FAR/FRR、kappa 或 floor 数值。

## 1. 结论：6 张 pilot 卡

| ID | 标题 | 先解决什么 | 分析单位 | 规划样本 | 成功标准（摘要） |
|---|---|---|---|---|---|
| S2-P-A1 | Anchor 选样、冻结 manifest 与 task-ID disjoint 离线试运行 | 不调用模型，产出可复算的 anchor manifest、freeze receipt 与零交集报告 | anchor split manifest / task ID | 4 个嵌套 anchor 集（5/10/29/59）×3 个来源=12 个 manifest；每 manifest 20 条漂移断言=240；同 seed 重放 3 次 | 12/12 digest 可复算；与 gate/transfer 交集=0；`selection_eligible`/`feeds_mutation_feedback` 负例 100% 命中 |
| S2-P-B1 | 配对方差与测量管线：σ_d、discordance、run 方差与 ICC | 把 res1-plan 的样本量从规划算术变成实测输入 | task pair（K runs 嵌套于 task） | B0 15 tasks×2 臂×K=3=90 trials；B1 30 tasks×2×3=180；若 run 方差>10% 扩到 30×K=5=300 | σ_d/p_d/σ_run/ICC 每项有点估计与 bootstrap CI；不可估写 `not_estimable` 而非 0 |
| S2-P-C1D1 | Anchor 阈值校准：已知退化 Monte Carlo 与 saved-prediction 端到端对齐 | 在 n∈{5,10,14,19,29,59,122}、δ∈{5,10,15,20}pp 下测检出率/误拒率 | Monte Carlo replicate；D1 为 anchor task | C1 主网格 7×4×8×5×10,000；探索 R=2,000；D1 59×5×3=885 次 | 11/11 零事件界与 4/4 n_req golden 匹配；主网格全格有 CI；至少 1 格显示 point_or_upper 在 n=5、δ≤20pp 时 FRR=100% |
| S2-P-CT1 | 污染 fixture foundry、按类型 C2 calibration 与分析单位对照 | 先证明 probe harness 不是恒真，再做 14/14+0/29 | fixture item=distinct source task | Stage 1 3 pos+5 neg=8；Stage 2 每 type 14+29=43（5 type=215）；C3 另做 29+59=88/type | oracle 3/3+0/5；4/4 seeded defect 被拒；14/14 hits、0/29 false positive；S_LB≥0.80、FPR_UB≤0.10 |
| S2-P-J1 | Judge 校准链：五层 gold、human-human κ、FAR/FRR 与阈值冻结 | 50 对对比对能否给出可复核的 κ/FAR/FRR，并证明阈值先冻结 | gold decision（构造单位=contrast pair） | 50 对=100 decision（5 层×10，60 ACCEPT/40 REJECT）；2 标注者=200 labels；20 fresh relabel | 五层各≥10；100% item 经非作者审计；pooled κ point≥0.70、lower≥0.55；FAR/FRR 用 decided/inclusive 两套上界 |
| S2-P-VF1 | Verification floor：human/sealed/token 单元成本、R0-R3 表与 ledger | 测出 human hours/claim、sealed eval hours、per-role token/USD，装 fail-closed 表 | claim audit session / sealed run / ledger row / table cell | Stage 1 5 claim（3 clean+2 seeded）×1 reviewer；Stage 2 6 次 sealed run；Stage 3 15 行成本 | 5 条都有完整计时四元组；2/2 seeded defect 检出；mean/median human_hours_per_claim + bootstrap CI；floor 表每格 `not_required/min/derived/unspecified` |

## 2. Pilot 卡详情

### 2.1 S2-P-A1：Anchor 选样、冻结 manifest 与 task-ID disjoint

**问题。** 不调用模型时，ORSI 能否产出可复算、同 seed 可复现、与 gate/train/confirmation/transfer 零 task-ID 交集的 anchor manifest 与 freeze receipt，并让 `--res1-check` 稳定拒绝可被选为 parent 或喂 mutation feedback 的负例？

**设计。** 建 `anchor-frame.json`：`{task_id, family, provenance_class, source, content_sha256, exposure_status}`。Phase 1 用仓内 4 family、6 条 anchor 任务；Phase 2 加外部 task-ID 池使 family 数达到 10。四个嵌套 anchor 集 n=5/10/29/59 来自 20-40 条仓内任务，另加 2 个外部 frame×4 集=8 个 manifest，共 12 个。每个 manifest 写 `task_set_digest=sha256(canonical(sorted [{task_id, content_sha256}]))`（纯任务集身份，frame/n/顺序无关）与 `selection_digest=sha256(canonical({frame_digest,n,selected}))`（绑定 frame 与请求 n）；`freeze_receipt` 同时绑定两者。`other_splits[]` 必须带 `task_set_digest`，manifest 原样回显为 `disjointness[].checked_digest`，这样 claim 侧 `splits[].disjoint_from[].checked_digest` 才能比较；旧 selected-ids 摘要改名 `selected_ids_digest`。评测前重算 selected tasks 的 digest；任一 mismatch 记 `measurement_failure`，不改记 candidate FAIL。

**成功标准。** 12/12 manifest 的 task_set_digest/selection_digest 可独立复算；每个 manifest 与其他 split 的 task-ID 交集=0；`anchor_n<5` 的 claim 记 C1/direction_only；`selection_eligible=true` 与 `feeds_mutation_feedback=true` 两条负例 100% 命中 `E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK`；同 seed 重放 3 次 digest 相同；manifest→claim→`--res1-check` 端到端不出现 `W_ANCHOR_DISJOINT_STALE`（target 变化时出现）。

**Owner 决策。** anchor 选样策略（family×难度带分层、每族至少 1 条、嵌套 superset 是否接受）；外部 anchor 任务源与授权；C2 是否接受 self-attested freeze receipt（无签名、无外部 timestamp、无 transparency log）；确认 5 只是 tripwire 覆盖下限。

**风险。** freeze 仍 self-attested；macOS 的 `sealed_enforcement` 只能到 convention；仓内没有 59 条 anchor-eligible 任务；嵌套 superset 是设计选择；anchor 池若已被 gate 读过，task-ID 交集为 0 仍可能已泄漏。

### 2.2 S2-P-B1：配对方差与测量管线

**问题。** 在确定性 plumbing 与（若可得）真实随机 harness 上，paired delta、discordance rate、run 间方差与族内 ICC 是多少，能否把 `res1-plan` 的样本量变成实测输入？

**设计。** 冻结 PAP：主端点 binary，次端点 continuous；α=0.05、power=0.8、δ 网格 {5,10,15,20}pp、K=3、初始 15 tasks、seed。Stage B0 用 shared/isolated suite 15 条任务×4 候选跑 baseline/candidate，预计 σ_run=0；Stage B1 用真实 stochastic harness（若 owner 给预算）跑 15 tasks（3 族×5）×2 臂×K=3=90 trials；扩样 30 tasks（10 族×3）×2×3=180；若 run 方差>10%，30 tasks×K=5=300。σ_d 相对 SE 约 19%（n=15）、13%（n=30）、9%（n=59）。

**成功标准。** σ_d、p_d、σ_run、ICC 每项有点估计与 bootstrap CI；不可估写 `not_estimable` 而非 0；`res1-plan` 输出由实测 σ_d 生成且 3/3 重跑 analysis 同值；扩样/K 决定能逐条对照 10% 与 0.5×MDE 规则；B0 必须写明 σ_run=0 是确定性套件性质。

**Owner 决策。** 是否投入真实 stochastic harness（model/host/预算）与 K、扩样规则、10% 与 0.5×MDE 停止常数；若 B1 无预算，owner 须决定接受 B0-only 并把 anchor C2 输入标 provisional/blocked，还是暂停 anchor C2 路线。

**风险。** 仓内 toy/real/shared/isolated 全部确定性，σ_run=0；真实运行需预算与外部 host；15 tasks 的 σ_d 不稳；family 与 difficulty 混杂；K=3 的 ICC CI 很宽；单 harness 无法估 scaffold 方差。

### 2.3 S2-P-C1D1：Anchor 阈值校准

**问题。** 在 anchor_n∈{5,10,14,19,29,59,122}、δ∈{5,10,15,20}pp 与 point_only/point_or_upper 规则下，检出率与 q=0 误拒率各是多少；用现有评测管线注入已知 saved-prediction 退化能否复现仿真预测？

**设计。** Stage C1 用纯标准库、固定 seed 模拟器，输入 `{n, delta_pp, alpha=0.05 单侧, rule, degradation_model, R}`；退化模型 M1–M5 覆盖 q 同质、固定 k、family 集中、单点灾难、run-noise。主网格 7×4×8×5×10,000 replicates；探索跑 R=2,000。Stage D1 用 59 条 anchor×5 个 q×3 replicates=885 次 case 评测，加 3 个 baseline 对照；注入 saved predictions，不改 verifier。

**成功标准。** 11/11 零事件界与 4/4 n_req golden 匹配到 1e-12；3/3 解析检出 cell 与二项闭式解一致；主网格全格产出并带 CI；至少 1 格显示 point_or_upper 在 n=5、δ≤20pp、q=0 时 FRR=100%（U(5)=45.07%）；至少 1 格显示 29/59 在 q=5% 检出不足 30%；任一 golden 失败即停。D1 18/18 运行成功且 selected_ids 与注入集合一致。

**Owner 决策。** 在 A（C2 扩到 n_req）、B（point-only tripwire、禁非劣措辞）、C（新增 C2-underpowered）之间选；签 δ 网格、单/双侧、point_only vs point_or_upper 与方向；确认注入仿真能否作为阈值决策输入（还是只作 provisional 参考），以及 BFCL proxy 是否允许进入 anchor 证据（当前最高 C1）。

**风险。** M1–M5 是注入假设，真实退化可能同时改变 verifier、任务难度与 flake 率；仿真不能替代真实 anchor pilot；按仿真曲线调阈值会产生 Goodhart；q 同质假设高估 5 条 tripwire 效果；模拟器代码必须留 hash 与 golden 防事后改。

### 2.4 S2-P-CT1：污染 fixture foundry 与 C2 calibration

**问题。** ORSI 能否先证明 contamination probe harness 不是恒真，再用按 contamination_type 分层的 14/14+0/29 得到 sensitivity/FPR 的 exact 界，并证明 task/artifact/training sample/13-gram 四种分析单位不会改变结论？

**设计。** Stage 1 foundry 与反恒真门：建 `fixtures/contamination/p01/`，3 pos+5 neg=8 items，4 seeded probes×2 shuffled runs=8 probe runs，oracle 1 run；oracle 必须 3/3+0/5，4/4 seeded defect 被正确拒绝，honest probe 两次 hit set 相同。Stage 2 每 type 14+29=43 items（5 type=215）；Stage 3 用 14+29 tasks 对照 task/artifact/training sample/13-gram 四种单位；Stage 4 process coverage 单独跑。

**成功标准。** oracle 3/3+0/5；4/4 seeded defect 被拒；14/14 hits、0/29 false positive；S_LB≥0.80、FPR_UB≤0.10；`threshold_preregistered_at≤executed_at`；同一 fixture 重跑 hit set 不变；未过的 type 记 unknown，不得写 no_evidence_detected。

**Owner 决策。** 冻结 contamination_type canonical enum 与 type→probe 映射（paraphrase/translation 没有独立 detection probe；task-answer leakage 只有 process probe）；签 analysis unit（task/source task 为主）与 cluster 处理、n_effective 报告规则；签 14/29、0.80/0.10 与 C3 的 29/59、0.90/0.05。

**风险。** synthetic positives 太容易使 sensitivity 虚高；fixture 可能与 eval task 意外重叠；单人无法真正独立构造；RSIGym 为 CC BY-NC 4.0，只能重写逻辑不可复制代码；29 个真正 known-negative 的独立 source task 很难找；source task 聚集会缩小 effective n。

### 2.5 S2-P-J1：Judge 校准链

**问题。** 50 个对比对（约 100 个 gold decision）能否在五层覆盖、双盲 human-human κ 与 decided/inclusive 两套上界下给出可复核的 FAR/FRR，并证明阈值在看 judge 输出前已冻结？

**设计。** Stage 1 gold 覆盖：5 层×10 对=50 对（100 decision，60 ACCEPT/40 REJECT）；每层至少 2 个机械可判 anchor，100% item 经非作者审计。Stage 2 human κ：100 decision×2 标注者=200 labels，20 个 fresh relabel，预计 10-20 个裁决；pooled κ point≥0.70、lower≥0.55，每层 lower≥0.45 或标 not_judgeable。Stage 3 FAR/FRR：100 decision×2 config×3 samples；decided 与 inclusive 两套上界；T0/T1 冻结记录必须先于第一条 judge 输出。Stage 4 攻击演练（T2/T3 可后补）。

**成功标准。** 五层各≥10；100% item 经非作者审计；n_REJECT≥30 且 n_ACCEPT≥22；0 个 item 的 gold 依赖 judge 输出；每层 not_judgeable≤10%；pooled κ point≥0.70、lower≥0.55；裁决率≤20%；fresh 与首轮 κ 差≤0.1；FAR/FRR 的 decided 与 inclusive 上界都报告。

**Owner 决策。** 签 pair 定义（1 个 judge decision 还是 2 个 artifact）；确认五层每层 10 对是覆盖下限而非充分样本；签 T-09（κ 是否作 kill criterion、weighted 还是 unweighted、最终 n）与 T-10（100 是否改 118、两类 gold 配比、freeze 信任来源与标注者分离要求）；签 FAR/FRR 10%/15% 与 15%/20% 是否 provisional。

**风险。** 单人 ORSI 可能没有第二标注者与第三裁决者，只能 NOT_RUN；κ 受 prevalence 影响；n=100 的 κ CI 约 ±0.14，只能 provisional；仓库没有 judge 实现，600 calls 成本与标注工时未估；gold 作者与 judge 作者必须分离。

### 2.6 S2-P-VF1：Verification floor 单元成本与表装配

**问题。** ORSI 能否测出 human hours/claim、sealed eval hours、per-role token/USD 等单元成本，并把 `radius_verification_floor-1` 装成 fail-closed 数据表，同时用一个可回填 ledger 表达 reserve/settle、角色与 cache 分账？

**设计。** Stage 1 human audit dry-run：冻结 5 条 claim 及其 bundle，3 clean+2 seeded defect，1 reviewer；记录 `hands_on_minutes`/`elapsed_minutes`/`turnaround_minutes`/`unlisted_work_minutes`、recompute_success、verdict、error_code。Stage 2 sealed eval：6 次 run（5 不同+1 重复），至少 2 族；记录 per-run wall、allowlist 准备、access log 复核。Stage 3 token/USD：15 行成本，per-role、cache read/write 分账。Stage 4 floor 表：行 R0-R3，列 `verification_budget`，每格 `not_required/min/derived/unspecified`。Stage 5 ledger 回填；Stage 6 C3 readiness。

**成功标准。** 5 条都有完整计时四元组；每个 clean claim recompute_success；2/2 seeded defect 被检出且 error_code 匹配；产出 mean/median human_hours_per_claim 与 bootstrap 95% CI；明确 5 条与 2 缺陷不能估灵敏度（2/2 单侧 95% 下界仅 22.4%，90% 需 29 条）。Stage 2 6 次都有完整时钟与两个 digest；Stage 3 15 行都有 price_basis/price_id/date/currency；Stage 4 每格有状态，`unspecified` 不被当 0。

**Owner 决策。** 冻结 canonical 列集合与单位（design §8.1 的 8+1 还是 claim-schema 2.3 的 10 个 Quantity；human_minutes 还是 human_review_hours）；签 `provided` 语义（绝对预算还是已花费）、human_review_hours cap、R0-R3 到最低验证强度映射、每个 `min(value,unit)`；确认对外 C3 是否默认不可达。

**风险。** 没有任何实测值；5 条 dry-run 的 t(df=4) CI 很宽；2 条缺陷无法估计检出灵敏度；wall 含 queue/模型延迟，不是人工成本；单 operator 不能独立；allowlist 准备在小样本里可能占主导；cache_read/cache_write 单价与 billed 金额可能拿不到，USD 只能 post_hoc。

## 3. 依赖顺序

一，先跑 S2-P-A1（anchor 选样与冻结）：离线、无模型，产出 12 个 manifest、freeze receipt 与 task-ID 交集报告；它是 Pilot C1D1 的 D1 重放与所有 anchor 声明的前置，且 `--res1-check` 已实现 `E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK`。

二，与 A1 并行启动两条离线基础设施：S2-P-CT1 Stage 1（fixture foundry 反恒真门）和 S2-P-J1 Stage 4 的 T0/T1 冻结记录。前者 seeded defect 门未过不得进入 14/29 calibration；后者阈值未冻结不得看 judge 输出。

三，S2-P-B1 的 Stage B0（确定性 plumbing）可与 A1 并行，但 B1 需要真实 model/host/预算；未获预算前标 blocked，只交付 B0，并把 σ_d/p_d/ICC 标 provisional。

四，S2-P-C1D1 先跑 C1 仿真：只依赖公式、固定 seed 与 golden，可在 A1/B1 完成前先做 R=2,000 探索网格；C1 的 11/11 零事件界与 4/4 n_req golden 必须先通过，否则不进入 D1。

五，C1D1 的 D1 端到端重放排在 A1 之后并尽量在 B1 之后；它只能在 C1 golden 通过后运行，且 BFCL 结果固定 `public_benchmark_proxy`/最高 C1，不能反哺 anchor C2。

六，S2-P-CT1 Stage 2 必须等 Stage 1 通过且 owner 冻结 contamination_type enum 与 type→probe 映射；Stage 3 复用 Stage 2 的 14+29 source task；Stage 4 可在 coverage 语义签署后独立跑。

七，S2-P-J1 内部严格顺序：Stage 1 gold 覆盖 → Stage 2 human κ（pooled lower<0.45 即停并改 guide）→ Stage 3 FAR/FRR（等 gold 冻结与 2 个 pinned config）→ Stage 4 攻击演练。

八，S2-P-VF1 的 Stage 1-3 可在 claim bundle 与价格快照冻结后独立启动；Stage 4 floor 表必须等 owner 冻结列集合/单位与 Stage 1-3 实测输入；Stage 5 ledger 依赖 Stage 3 的 15 行成本与 Stage 1 的 5 行人工行回填。

## 4. 仍存缺口

- 全文无 ORSI pilot 数据：σ_d、p_d、ICC、run 方差、sealed 单次 wall、human_hours_per_claim、per-role token/USD 全部缺失。
- 仓内任务族与 anchor 池不足：只有 4 family、6 条 toy anchor；没有 10 family frame，也没有 59 条 anchor-eligible 任务，需要 owner 决定外部任务源与许可。
- 没有可离线执行的随机 agent harness：toy/real/shared/isolated 全部确定性，σ_run=0；BFCL saved predictions 是 public_benchmark_proxy，最高 C1。
- freeze_receipt 的信任模型未定：本地 receipt self-attested、无签名、无外部 timestamp/transparency log；macOS 的 sealed_enforcement 只能到 convention。
- anchor 阈值与规则未签：A/B/C、δ、单/双侧、point_only vs point_or_upper、direction、K、10%/0.5×MDE 停止常数、1.2× 成本 margin 均待签。
- contamination_type canonical enum 未冻结：设计稿与 probe 集不是一一映射；analysis unit（task/artifact/training sample/13-gram）未签；fixture 数据源与许可证缺口。
- judge pair 定义未冻结：1 个 pair 是 1 个 judge decision 还是 2 个 artifact；单人可能没有第二标注者与第三裁决者，只能 NOT_RUN。
- verification floor 数值全部未签：只有 `anchor_coverage` 可完整派生；列集合、单位、`provided` 语义不一致；M1 BudgetAuthority 只有 Tokens/WallMs，USD 只能 post_hoc。
- C3 可达性未决：T-06 要求 29/29+0/59、独立 operator/verifier、每 run access log/allowlist；单用户 ORSI 的对外 C3 很可能默认不可达。
- C4/EXP-05 不在本 pilot 范围：anchor 回归 pilot 不产生逐代 r_g、改进器自身端点或独立复现，不能用于打开 C4。

## 5. 来源与覆盖

- 四条线共 38 条 findings：anchor 10、contamination 10、judge 10、verification floor 10；核验后 33 confirmed、5 partially_confirmed、0 refuted。
- 参考项目只做静态阅读、未执行任何参考代码；所有先例都是结构/机制先例，不提供数值、阈值、sensitivity/FPR 或 floor 数值。
- 有结构先例的步骤：RSIHub sealed anchor/receipt、Life-Harness 冻结状态机、EvoAgentBench task-ID disjoint、RSIGym audit 形状、ReviewBench gold set、Jev Wilson、ModularRSI reserve/settle、RRSI cost rule、Codex 事后记账。
- 所有 sample_size 都是规划算术，不是 power 证明；所有阈值在 owner 签署前都是 provisional。

## 相关

- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [RES-1 P0 协议](2026-11-13-res1-p0-protocol.md)
- [ORSI 参考项目深挖](2026-11-14-reference-projects-deep-dive.md)
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [res1-check 检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)