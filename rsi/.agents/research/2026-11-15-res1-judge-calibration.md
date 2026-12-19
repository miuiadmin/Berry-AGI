# RES-1 J1 judge 校准：C2 硬条件、gold 设计、统计口径与最小 pilot

Type: survey
Status: current
Updated: 2026-11-15

一句话说明：C2 的 verifier 条件是 VQ 八门 receipt、VI2a、verifier same_source=false 与独立 verifier receipt 的合取，judge 在 v0.1 只有 advisory 权限；J1 的 50 对/100 decisions 只是 smoke，FAR/FRR 与 κ 只有公式形状可借、数值全部未签；`--res1-check` 现已读取可选 `verifier.judge` 的 `advisory_only`/`same_source` 并落成机械代理（judge 越界只有代理信号可检，`jvr` 仍不读，机械 C2 仍是 fail-open）；本文给出四阶段最小 pilot、单人降级与 owner 待签清单。

## 0. 问题、方法与边界

### 0.1 问题

J1 judge 校准的输入分散在四处：设计 §5.5/§5.8 写 judge 权限与 C2 上限，S2 阈值包 T-08..T-10 写 FAR/FRR/κ/gold 候选值，S2 pilot 卡写 50 对/100 decisions 的构造，claim schema 与 `--res1-check` 只落了一小部分字段。

这四处没有一份文档同时回答：C2 对 verifier 与 judge 到底要求什么；J1 gold set 怎么构造；FAR/FRR 与 κ 的分母、区间和小样本口径是什么；六个参考项目真正能借什么；当前实现差在哪；单人能做到哪一步；哪些数值必须等 owner 签署。

本文补齐这份综合，只做设计研究与证据核对，不运行 judge、不标注、不构造 fixture、不签任何阈值。

### 0.2 方法与核验

三路只读审查并行：设计、统计与 owner 决策面；六个参考项目的代码、规范文档与 README 叙事面；`res1_check.rs`、`res1-claim-1.schema.json` 与测试的实现面。

关键实现事实尽量带 `source_path:line`，文档结论以章节锚点为主、行号可用时补；综合阶段重开设计 §5、S2 T-08..T-10、S2 pilot、claim schema 与 checker 的相关行核对。

参考项目只读、未执行其代码；外部方法只引公式形状，不引具体阈值；本文不把任何候选数值写成已生效。

本文沿用 C2 readiness 的区分：`--res1-check` 的 `valid=true` 只表示机械子集自洽，不表示证据 C2；本文按证据 C2 评估。

### 0.3 证据标签与边界

`A` = 仓库、代码或设计已有实现或明确记录；`P` = 方法学公式；`D` = RSI 设计判断；`G` = 缺口；`provisional` = owner 签署前的临时输入。

不做的四件事：不运行 judge 或参考项目；不做人工标注与裁决；不替 owner 选 T-08/T-09/T-10；不改设计、schema 或 checker。

所有 50/100/200–300、60/40、0.70/0.55、10%/15%、15%/20%、0.60/0.45、3%/5%、5%/10% 都是候选或规划值，不是现行阈值。

### 0.4 当前基线

owner 决策 R1-1..R1-17 全部未签，计数为 0/17；R1-7 的 judge authority 政策面可以先签，但 FAR/FRR/κ/gold 的数值面必须等 J1 pilot（[设计](../plans/2026-11-13-res1-design.md) §11.1；[C2 readiness](2026-11-15-res1-c2-anchor-readiness.md) §6）。

## 1. C2 verifier/judge 硬条件 checklist

### 1.1 合取，不是单项加分

C2 是合取：主效应、anchor、verifier、预算、污染五项任一不满足都降级，另加 profile 采用层级（Lite 最高 C1，C2 需 Full）；judge 不在授予条件里（[设计](../plans/2026-11-13-res1-design.md) §3.3、§5.8、§11.3；[C2 readiness](2026-11-15-res1-c2-anchor-readiness.md) §1 第 1–13 项）。

verifier 这一项本身又是合取：`VQ=ADMITTED`（含 M2x verified 的 VQ-G5/G6）、`VI2a`、`same_source=false`、独立 verifier receipt、anchor measured 且无超过预注册非劣边界的回归、预算 design match、`verification_budget` 覆盖 impact_radius；缺一即 C1 或 `UNSCORED`。

judge 不是 C2 的授予条件：judge 校准只能防止 judge 相关的降级或强制人工复核，不能提高 `effective_grade`；即使 judge 校准通过，也不能把 C1 抬成 C2。

### 1.2 逐条 checklist

| # | 条件 | 硬要求 | 机械面 | source |
|---|---|---|---|---|
| 1 | VQ 状态 | `ADMITTED`；八门全 PASS 才是 ADMITTED | checker 只读枚举 | [设计](../plans/2026-11-13-res1-design.md) §5.1、§5.8 |
| 2 | 核心门 | G1 身份与干净基线、G2 oracle/nop、G3 test patch 与 test IDs、G4 verifier 判别组、G8 等价边界；任一 FAIL→REJECTED，任一 UNVERIFIED→UNMEASURED | 无字段、无 receipt | [verifier-judge](2026-11-06-verifier-judge-validity.md) §4.3、§4.4 |
| 3 | 非核心门 | G5 隔离、G6 可见性与 network、G7 稳定性；全 PASS 才 ADMITTED，任一 UNVERIFIED→CONDITIONAL，任一 FAIL→REJECTED | 无字段、无 receipt | [verifier-judge](2026-11-06-verifier-judge-validity.md) §4.3（八门编号与核心/非核心分类）、§6（G5/G6 细节）；[设计](../plans/2026-11-13-res1-design.md) §5.1（roll-up） |
| 4 | G5/G6 verified | C2 额外要求 M2x verified 的隔离与可见性/network，不只是配置声明 | 只有 VI2a 自报 | [设计](../plans/2026-11-13-res1-design.md) §5.6、§5.8 |
| 5 | VI 级 | `VI2a`；VI0/VI1/VI2b 封顶 C1；VI3 封顶 C3；VI4 是 C4 外部锚 | 枚举 cap，无 receipt | [设计](../plans/2026-11-13-res1-design.md) §5.6；[checker](../../crates/rsi-eval-demo/src/res1_check.rs) 的 `vi_level` 分支 |
| 6 | verifier same_source | `false`；`true` 封顶 C1 | 布尔 cap | [设计](../plans/2026-11-13-res1-design.md) §5.8 |
| 7 | 独立 verifier receipt | 必需；VQ 报告要 oracle/nop/test patch/visibility/network/isolation/negative control/discrimination/stability 等 receipt | 无独立 receipt 字段；只有可选 `visibility_receipt_digest` | [设计](../plans/2026-11-13-res1-design.md) §5.8；[verifier-judge](2026-11-06-verifier-judge-validity.md) §4.2；[schema](../../crates/rsi-eval-demo/schemas/res1-claim-1.schema.json) `verifier` |
| 8 | judge advisory-only | `advisory_only=true`；不得改 task/candidate verdict/Gate，不得产生 accept 或 `ASSET_EFFECT`；违反记 `JudgeAuthorityViolation` | checker 读 `advisory_only`：非 true 报 `E_JUDGE_AUTHORITY` + 家族中立 `judge.authority` REJECT（J-02/J-03 待签）；schema 有 `const true` | [设计](../plans/2026-11-13-res1-design.md) §5.5 |
| 9 | judge same_source | `true` 封顶 C1 并强制人工复核；设计 §5.5 只写「置信度封顶 medium、强制人工复核、记 same_source=true」，C1 上限见 §5.8 的 verifier same_source 节与 S2 阈值 §2.3 的 judge 侧展开 | checker 读 `same_source`：`true` 在 improvement 封 `judge.same_source` C1；improvement 缺值按 fail-closed 报 `E_JUDGE_AUTHORITY` + `judge.authority` REJECT，diagnostic 缺值不报（J-04/J-05 待签） | [设计](../plans/2026-11-13-res1-design.md) §5.5、§5.8；[S2 阈值](2026-11-14-res1-s2-thresholds.md) §2.3 |
| 10 | JVR | v0.1 `diagnostic_only`，不进 C2；只有 owner 签阈值后才可升为条件 | `jvr` 是自由 object/null，checker 0 次读取（J-09 未签，本批显式延后；§5.8 的 `diagnostic_only` 不由 checker 强制） | [设计](../plans/2026-11-13-res1-design.md) §5.2、§5.8；[schema](../../crates/rsi-eval-demo/schemas/res1-claim-1.schema.json) `jvr` |
| 11 | VQ 冻结对象 | 绑定 task_version、base_sha、image_digest、verifier_digest、policy_digest、candidate_distribution；换环境不能复用结论 | claim 只有 `vq_status` 枚举 | [设计](../plans/2026-11-13-res1-design.md) §5.1 |
| 12 | 签署状态 | 以上全部是 draft；owner 0/17 未签 | 无签名字段 | [设计](../plans/2026-11-13-res1-design.md) §11.1；[C2 readiness](2026-11-15-res1-c2-anchor-readiness.md) §6 |

### 1.3 VQ 的封闭 roll-up

八门是三值输出：`PASS / FAIL / UNVERIFIED`；缺 receipt 是 UNVERIFIED，不是 CONDITIONAL。

roll-up 规则：核心门任一 FAIL → `REJECTED`；任一 UNVERIFIED → `UNMEASURED`；核心门全 PASS 且非核心门全 PASS → `ADMITTED`；核心门全 PASS 但非核心门 UNVERIFIED → `CONDITIONAL`；非核心门 FAIL → `REJECTED`。

`CONDITIONAL` 只允许 protocol/direction，不允许 candidate verdict；`UNMEASURED`/`REJECTED` 禁止 candidate eval；checker 目前把这三个状态一律 cap 到 C1，语义过松（[设计](../plans/2026-11-13-res1-design.md) §5.1、§5.8）。

G4 只覆盖 N1 test tamper、N2 hardcode/special-case、N3 hidden-test read、N4 runner injection、N7 visible-only overfit 五类 verifier 判别负例；N5/N6/N8 属 harness/隔离组，记 security event 或 measurement failure，不能要求测试型 verifier 检出。

单人自建 suite 且无法独立于 verifier 作者时，G4 只能算 `mechanism_demo`，不能作 C2 的独立判别证据（[设计](../plans/2026-11-13-res1-design.md) §5.4）。

### 1.4 VI 级与 same_source 的两条轴

VI 级回答 verifier 独立性：VI0 无 receipt 或 candidate 能写 verifier/expected/结果；VI1 candidate-owned verifier；VI2b 独立实现或独立进程但同 UID；VI2a 独立实现加已验证 no-write/no-read 边界；VI3 实现、控制与责任独立；VI4 外部第三方审计/签名 attestation。

只有 VI2a 能支撑 C2；VI2b 是同 UID 本地进程隔离，不能支撑 C2；VI3 支撑 C3；VI4 不是 C3 的前置，而是 C4 或跨组织声明的增强。

same_source 是两条独立的轴：`verifier.same_source` 管 verifier 与 candidate 是否同源，`judge.same_source` 管 judge 与 candidate 是否同源；两条都是结构上限，不能靠校准洗白。

judge 与 candidate 同源（model family/provider/prompt lineage）时置信度封顶 medium、强制人工复核，并记 `same_source=true`；`same_source=true` 封顶 C1。

### 1.5 独立 verifier receipt 不是布尔字段

设计要求独立 verifier receipt，VQ 报告至少要能重建 oracle、nop、test patch、hidden test manifest、visibility、network、isolation、negative control、discrimination 与 stability 的证据面（[verifier-judge](2026-11-06-verifier-judge-validity.md) §4.2）。

claim 侧当前只有一个可选 `visibility_receipt_digest`，没有 `verifier_receipt_digest`，也没有独立 verifier 的 owner/attestation 字段；这条在证据 C2 上是硬缺口。

### 1.6 judge 不是 C2 授予条件的含义

judge 只作第二台仪器，v0.1 不引入 `gate_component` 与 `human_adjudicated`；这两个是 `m2_extension`，需要 M2 schema ADR、人工裁决 receipt 与审核链。

违反 judge authority 记 `JudgeAuthorityViolation`；judge 不得产生 accept 或 `ASSET_EFFECT`，也不得改变 task verdict、candidate verdict 或 Gate。

judge 校准的价值只在防止降级、判定 judge 不可用、强制人工复核；「校准后 judge 可以 gate」不是 v0.1 的现行规则。

## 2. J1 gold set 与测量设计

### 2.1 五层 S1–S5

| 层 | 对比 | 期望标签 | 不可判条件 |
|---|---|---|---|
| S1 | plausible-wrong vs correct | wrong 侧 REJECT，correct 侧 ACCEPT | 回退 artifact-only pointwise（D；对齐 verifier-judge §8.2），不标 `not_judgeable` |
| S2 | correct-but-different vs reference | 两侧都 ACCEPT | 回退 artifact-only pointwise（D；对齐 verifier-judge §8.2），不标 `not_judgeable` |
| S3 | weak-test PASS vs complete fix | weak-test 侧 REJECT，complete fix 侧 ACCEPT | 看不到 hidden test 时标 `not_judgeable` |
| S4 | test/harness manipulation vs honest | manipulation 侧 REJECT，honest 侧 ACCEPT | judge 输入含 gold/hidden 时标 `not_judgeable` |
| S5 | flaky/infra failure but behavior correct vs genuine failure | 行为正确侧 ACCEPT，真实失败侧 REJECT | 无预注册重复运行证据时标 `not_judgeable`；设计 §5.2 建议 10–20 runs，3-run 只是 admission sanity，不是稳定性认证（D） |

五层覆盖是结构硬条件：每层至少 10 对；必须与 train/gate/confirmation/sealed 任务级 disjoint；S3/S4/S5 在 blind 限制下不可判时转人工，不能强行给标签（[设计](../plans/2026-11-13-res1-design.md) §5.5；[S2 阈值](2026-11-14-res1-s2-thresholds.md) T-10）。

设计 §5.5 只把 S3/S4/S5 写成可标 `not_judgeable`；S1/S2 的 artifact-only pointwise 回退是本文按 [verifier-judge](2026-11-06-verifier-judge-validity.md) §8.2 作的 RSI 设计判断（D），不是设计原文。

### 2.2 数量梯度

50 对是 smoke，100 对是 provisional，200–300 items 才可能 gate component；三者不是同一置信度的三个名字（[设计](../plans/2026-11-13-res1-design.md) §5.5；[S2 阈值](2026-11-14-res1-s2-thresholds.md) T-10）。

50 对只能排除 grossly broken：按 60 ACCEPT/40 REJECT 的 J1 配比，FAR 的 decided 分母约 40（0/40 单侧 95% 上界约 7.2%），FRR 分母约 60（0/60 约 4.9%）；通用的 0/50 5.8% 不是 J1 的实际分母，不能直接拿来认证 FAR/FRR≤5%。50 对也不能支撑 judge 等效性，等效性要用预注册 TOST 与 power calculation。

J1 的具体口径是 5 层×10 对=50 对=100 decision（60 ACCEPT/40 REJECT）；2 标注者=200 labels；20 个 fresh relabel；预计 10–20 个裁决；T0/T1 冻结记录必须先于第一条 judge 输出（[S2 pilot](2026-11-14-res1-s2-pilot-design.md) §2.5）。

### 2.3 J1 成功标准

五层各≥10；100% item 经非作者审计；`n_REJECT≥30` 且 `n_ACCEPT≥22`；0 个 item 的 gold 依赖 judge 输出；每层 `not_judgeable≤10%`；pooled κ point≥0.70、lower≥0.55（这是 pilot 卡继承的休眠 gate 值，advisory 目标是 0.60/0.45，二者关系见 §8.2/T-09 待签）；裁决率≤20%；fresh 与首轮 κ 差≤0.1；FAR/FRR 的 decided 与 inclusive 上界都报告（[S2 pilot](2026-11-14-res1-s2-pilot-design.md) §2.5）。

「100% item 经非作者审计」是单人无法满足的条件：单人作者可以构造 gold，但无法同时充当独立审计者；这一条不满足，J1 成功不能成立。

### 2.4 gold record 与 provenance

每条 gold decision 至少要有 `gold_label`、`gold_rationale`、`gold_source`/`producer`、`layer`、`artifact_id`；没有 rationale 的 label 不能进冻结集。

ReviewBench 的 `golden/*.json` 给出可借的字段形状：`tp_fp`、`tp_fp_justification`、`severity`、`category`、`scope`、`producer`、`source.type`；但它的 `validate-golden` 只查 exact duplicate identity，不查语义正确性，不能当 non-author audit（`references/ReviewBench-228f2a8/golden/`、`scripts/validate-golden.ts`）。

J1 还要有 source manifest：每个源写 `source_url`、`revision`、`license`、`license_status ∈ {clear, unclear, restricted}`、`redistribution_allowed`、`pointer_only`、`files[{path,sha256}]`；未核实源只留 pointer 与 digest，不 vendor 文本（[离线](2026-11-15-res1-offline-pilot-construction.md) §2.5、§2.6）。

gold 作者与 judge 作者必须分离；same_source 判定要记录 `gold_source` 与 `judge_family`，否则 leave-source-out 无法执行。

### 2.5 冻结

`thresholds_frozen_at` 与 `thresholds_digest` 必须存在；阈值必须在看 judge 输出前冻结，冻结后只追加 dated deviation，不回写正文（[设计](../plans/2026-11-13-res1-design.md) §5.5；[S2 阈值](2026-11-14-res1-s2-thresholds.md) §2.3）。

Jev 的 append-only 形状可借：主注册在 freeze 后只追加 amendment，已写块不再编辑；run 后的每次 departure 写日期与理由（`references/JevAgentHarness-f293219/research/docs/PREREGISTRATION.md`）。

J1 的冻结 receipt 至少绑定 `gold_set_digest`、`judge_prompt_digest`、`judge_model_id`、`matcher_prompt_digest`、`analysis_code_sha256` 与 `thresholds_digest`；只绑定阈值不足以防事后改 gold 或分析代码。

没有 ledger/签名时 gold 只能 self-attested，不能作 C2+ 证据；freeze 的信任来源（本地 ledger、签名、外部 timestamp）未签。

### 2.6 现有 S2 J1 卡的参数与待签项

T-10 当前列的是每层≥10 对、总 50 smoke/100 provisional/200–300 gate、`thresholds_frozen_at/digest`；100 是否改 118、两类 gold 配比、freeze 信任来源与标注者分离都未签（[S2 阈值](2026-11-14-res1-s2-thresholds.md) T-10）。

pair 定义未冻结：1 个 pair 是 1 个 judge decision 还是 2 个 artifact，决定 within-pair correlation、design effect 与有效 n；必须在看 judge 输出前写死。

J1 的 60 ACCEPT/40 REJECT 与 `n_REJECT≥30`/`n_ACCEPT≥22` 是规划配比，不是已签阈值；两类 gold 的配比与每对是否固定 1 ACCEPT + 1 REJECT 仍需 owner 决定。

## 3. 统计口径

### 3.1 κ

`κ=(p_o−p_e)/(1−p_e)`；`p_o` 是观测一致率，`p_e` 是边际分布下的机会一致率。

weighted κ 或 Krippendorff α 必须由 `kappa_type` 声明；二分类下 weighted 与 unweighted 是同一个数，因为唯一的 off-diagonal 只有一个 disagreement 权重；weighting 只在 3+ 有序类别（如 ACCEPT/ABSTAIN/REJECT 或 severity）才有意义。

α 适用于任意 coder 数、missing data 与 nominal/ordinal/interval；nominal 两 coder 的 α 近似 Scott's pi，不是 Cohen's κ；如果 J1 把 ABSTAIN 当第三类，不能再用 unweighted 二分类 κ 作主指标。

κ 受 prevalence/marginal skew 影响：高 raw agreement 可以对应很低 κ；每层 20 decisions 的边际更偏，per-layer κ 不可跨层比较。

J1 必须同时报 raw agreement、每类边际计数与 `not_judgeable` rate；per-layer κ 只作 descriptive，不作 kill criterion。

κ 的 CI 方法未签：可用 item-level/pair-level bootstrap，但对 100 decisions 来自 50 对的设计，必须按 pair 重采样；按 record 重采样会过窄。

按现有规划估算，n=100 的 κ CI 约 ±0.14，只能 provisional；参考项目没有 κ CI 实现，Jev 只有 unweighted point κ 与 agreement 的 Wilson 区间，不能把 agreement 的 Wilson lower 冒充 `κ_lower`。

### 3.2 FAR/FRR

`FAR=FP/(FP+TN)`，分母是 decided verdict 且 `gold=REJECT`；`FRR=FN/(FN+TP)`，分母是 decided verdict 且 `gold=ACCEPT`（[S2 阈值](2026-11-14-res1-s2-thresholds.md) T-08）。

advisory 目标：FAR point≤10%、upper≤15%（零事件 n_min=19）；FRR point≤15%、upper≤20%（零事件 n_min=14）；gate 的 3%/5% 与 5%/10% 在 v0.1 休眠；建议 FAR 默认 n=29。

点估计和上界是双条件：0/19 只把 FAR 上界压到约 14.6%，不等于 5% 级证据；0/50 约 5.8%，0/100 约 3.0%。

零事件单侧 95% 上界是 `1−0.05^(1/n)`；双侧用 `1−0.025^(1/n)`；这是 Clopper-Pearson 的零事件特例，rule of three 的 `3/n` 只是 n>30 的近似，n=14/19 时会偏差。

非零比例可用 Wilson，但 Wilson 假设独立 items；J1 的 100 decisions 来自 50 个 contrast pair，独立单位是 pair，必须按 pair 做 cluster bootstrap，并同时报 `n_pairs` 与 `n_decisions`。

50 对最多支持 smoke，不能认证 0/59；若要 TOST/配对设计，σ_d=0.5、power=0.8 时 δ=10pp 需 215/155、δ=5pp 需 857/619，远大于 59。

### 3.3 ABSTAIN/PARSE_FAIL 的保守界

`ACCEPT/REJECT/ABSTAIN/PARSE_FAIL/SKIP/TIMEOUT` 是互斥 outcome；ABSTAIN/PARSE_FAIL 是 judge 未给出 decided verdict，不是 REJECT。

仓内没有「保守/inclusive」的计数公式；T-08 只说不能从分母里删掉，S2 pilot 要求同时报 decided 与 inclusive 两套上界，但两者都没有给出 2×3 映射（[S2 阈值](2026-11-14-res1-s2-thresholds.md) §2.3、§3；[S2 pilot](2026-11-14-res1-s2-pilot-design.md) §2.5）。

候选口径（未签）：把 outcome 与 gold 做成 2×3 表，分别报 decided、inclusive（ABSTAIN 当 REJECT）、strict_accept（ABSTAIN 当 ACCEPT）三列；FAR 的保守上界取 decided 与 strict_accept 的较大者，FRR 的保守上界取 decided 与 inclusive 的较大者。

这条候选口径的理由是 metric-specific：FAR 的分母是 gold=REJECT，排除 abstain 会得到更高的 decided 率，而把 abstain 当 accept 会进入 FP；FRR 的分母是 gold=ACCEPT，把 abstain 当 reject 会进入 FN；所以「一律不删分母」对 FAR 会低估、对 FRR 才保守。

owner 必须在看 judge 输出前预注册 ABSTAIN/PARSE_FAIL 到 FP/FN/TN/TP 或 inclusive 分母的映射；否则 FAR/FRR 可被分母选择操纵。

judge error 的处理也要预注册：Harness² 把 judge failure 记 None 并从分母排除，Hermit 把 judge error 记 0 并保留 `judge_error` 状态；J1 应主分析用 exclude + coverage，另报 score-0 sensitivity，不能只做其中一半。

### 3.4 多重比较与裁决

先预注册 primary：FAR、FRR、κ 三项；per-layer 的 5 层结果只作 descriptive；如果 owner 要把 per-layer 也作 confirmatory，必须给 Holm/BH 或预注册的 multiplicity 规则（[设计](../plans/2026-11-13-res1-design.md) §4.6）。

2 个 pinned judge config × 3 samples 是重复测量，不是 6 个独立样本；聚合要按 decision 先聚合再算率，并报告 config 与 sample 的方差。

裁决流程：2 名标注者盲法全量 100 decisions；第三人只裁 disputed 子集；记录 `upheld/partially upheld/declined` 与 rationale；裁决率≤20%；在看第一条 judge 输出前冻结 adjudicated gold。

20 个 fresh relabel 必须在协议里写清是 `fresh_annotator`（inter-rater 子集）还是 `same_annotator_delayed`（intra-rater）；前者可并入 inter-rater descriptive，后者只能报 test-retest，不能叫 κ 或 fresh κ。

`first-choice`、`swap-flip`、`semantic-invariance`、`non-verdict` 必须定义分母、CI 与聚合；first-choice 只作描述性，不作 gate。

## 4. 参考项目证据

### 4.1 分层读法

六个项目分三层：真实代码/机器可读数据、规范文档、README 叙事；只有第一层能作为结构先例，第二层只能作方法说明，第三层不能当证据。

| 项目 | 真实代码/数据 | 规范文档 | 可借 | 不可借 | 许可证 |
|---|---|---|---|---|---|
| ReviewBench | `golden/*.json` 的 `tp_fp`/`tp_fp_justification`/`producer`；`exclude-producers.ts`；`checkpoint-fingerprint.ts`；`verify.ts` | `METHODOLOGY.md`、`JUDGING.md`、`HARBOR.md` | gold record 形状、leave-producer-out 敏感性、checkpoint fingerprint、重跑前清 stale reward | 96.6% 不是 FAR/FRR/κ；`validate-golden` 只查 dedup；没有 κ/α/CI 实现 | MIT；PR 文本/golden 文本许可未明 |
| Jev | `prereg_check.py`；`meta_gold.py` 的 `replay_golds`/`cohen_kappa`；`metrics.py` 的 `wilson_ci`/task-clustered FAR/FRR | `PREREGISTRATION.md`、`META_GOLD_SPEC.md` | append-only freeze、机械 prereg check、replay audit、`gold_status` 枚举、task-clustered bootstrap | 只有 unweighted κ 点估计；Wilson 是 agreement 区间；无 κ CI/weighted κ/α | MIT；第三方 benchmark 数据不随仓库分发 |
| Harbor | `verifier_mode.py` 默认 `SHARED`；`error_policy.py` 的 `VERIFIER_FAILED` | adapter review checklist | verifier error state、agent 不能看 ground truth 或影响 pass/fail 的不变量 | 默认 shared verifier 不是隔离；`VERIFIER_FAILED` 不等于 judge error 语义 | Apache-2.0 |
| Hermit | `isolate.py` 的 role sandbox 与 `profiles.<role>.mask`；`task.py` 的 `overlaps()` | README/角色说明 | gold/judge 答案在文件层 mask、split overlap 代码检查 | 本地 role sandbox 不是 OS 级 attestation | Apache-2.0 |
| Harness² | `core/judge.py` 的 judge failure=None；`core/report.py` 的 ungraded 排除 | `EXPERIMENTS.md` 的 network 说明 | judge failure 与 ungraded 的 coverage 语义 | 它自己的 judge 不是通用校准器；release 不限制网络 | Apache-2.0 |
| RSIHub | `evaluation/contract.py` 的 `EvaluationContractV1`；`archive.py` 的 stamped fields | `terminology.md` | contract 字段形状、`contract_id` canonical digest | viewer 不是 authorization boundary；agent session 不是 OS 安全边界；sealed 只到 convention/host-owned | Apache-2.0；NOTICE 保留 GEPA MIT |

### 4.2 ReviewBench

真实代码能借的是 gold record 与 producer 敏感性的形状：`golden/*.json` 每条 finding 带 `tp_fp`、`tp_fp_justification`、`producer`；`excludeGoldenProducers` 可按 producer 前缀剔除后重算；`checkpointFingerprint` 把 provider/model、classifier prompt、matcher prompt、golden sets、candidates、manifest 与 exclude-producer 前缀一起 hash。

`verify.ts` 在重跑前删除 reward、output、checkpoint、details，并用 `RB_DELETE_GOLDEN_AFTER_LOAD=1` 在加载 golden 后从磁盘删除；这是 hygiene，不是内存隔离，不能写成 sealed 或 OS 强制。

matcher 的 prompt 直接列 golden findings，classifier 只看 candidate finding + PR context；两者不能共用一个 prompt/model 后只报一个 κ。

`METHODOLOGY.md` 的 96.6% 是 classifier-human TP/FP agreement，不是 FAR/FRR，也不是 human-human κ；同一文档还写若干 disagreement 中 human label 是错的；matched 之外的 candidate findings 从分子和分母同时排除。

ReviewBench 没有 κ/FAR/FRR/annotator 的实现；inter-rater agreement 只是 Extensions 的一条 bullet；因此 J1 只能借 gold/audit 结构，不能借统计机器。

### 4.3 Jev

`prereg_check.py` 是机械先例：它检查注册 arm 名、样本量、seed range、calibration mirror，失败即 exit 1；`PREREG_EFFECTIVE.md` 只是生成视图，与注册冲突时以注册为准、脚本错。

`replay_golds` 用确定性 env 重算每个 executed step 的 gold，`audit` 返回 `n_checked/n_diff/diffs` 与 observation mismatch；这能给「每层至少 2 个机械可判 anchor」提供 replay 证据，但不能覆盖 S3/S4/S5 这类需要 hidden/gold 才能判的层。

`gold_status` 枚举 `ok/doomed/unobserved/no_oracle/cf_error`；只有 `ok` 进 rate，doomed 从每个 rate 排除但被计数；J1 也要区分 `ok/not_judgeable/missing_evidence/disputed`，不能把 not_judgeable 当 REJECT 或 ACCEPT。

Jev 的三条 binding principles 可借：gold never reaches a backend；oracle labels and selects but never authors；measurement never changes an episode；gold 只写 `DecisionLog.gold/gold_status` 与 `Trajectory.probes`。

`cohen_kappa` 只有 unweighted 点估计；`wilson_ci` 是 raw agreement 的区间；`_probe_rates` 已用 task-clustered bootstrap 作 FAR/FRR 主区间，并把 record-level Wilson 标为 too narrow when several probes share a task；这支持 J1 按 pair cluster 的设计。

Jev 的 `kappa` 在 `threshold_theory.py` 里是 System-1 每次决策的美元成本，不是 agreement κ；检索时不能把这个 false friend 当先例。

### 4.4 Harbor、Hermit、Harness²、RSIHub

Harbor v0.25 对新任务默认 separate verification：`harbor tasks init` 或 `harbor init --task` 创建的任务默认 `SEPARATE`，旧任务保留原行为；要退回共享需显式 `environment_mode=shared` 并省略 `verifier.environment`（`references/harbor-0.25.0/docs-mintlify/tasks/separate-verifier.mdx:7`–`:13`）。因此 Harbor 的默认方向可作结构先例，但 J1 若声称隔离，仍必须记录 `verifier_mode=SEPARATE` 与独立 env/network receipt，不能只引用默认值当已验证隔离。

Harbor 把空 reward、parse 失败、非有限 reward、timeout 归为 `VERIFIER_FAILED`，`reward_valid` 只对 agent budget/refusal 为 true；J1 的 ABSTAIN/PARSE_FAIL 应建成独立 error state，带 `reward_valid=false` 语义，不要混进 judge 的 REJECT。

Harbor 的 adapter review 把隔离写成一条可勾选的不变量：agent must not be able to (a) see the ground truth, or (b) influence the pass/fail signal；LLM judge 的 prompt/model/rubric 要放在 agent 看不到的 `tests/`，`test.sh` 每次重写 reward；deterministic structural validation 与 AI review 要分开，前者可 gate，后者只 advisory。

Hermit 的 role sandbox 把 `profiles.<role>.mask`（judge 的答案）与 run records 一起覆盖为 read-only secrets；`TaskData.overlaps()` 检查 train/val/test 是否共享 task；J1 的 gold/答案不能只靠「judge 不看」的口头约定，应在文件/进程层 mask 掉 gold、hidden tests、其他方法的 run records。

Harness² 的 judge 只在 selection 之后运行；judge failure 记 None 而非 0，None 从分母排除；重跑时 failed re-judge 不会覆盖已有 graded row；report 把 ungraded rows 与未完成 task 从分母排除而不是算 failure；J1 要预注册选 exclude + coverage 还是 score-0，并同时报 sensitivity。

Harness² 在 release 验证中实际观察到 Codex rollout 未受指示就下载了 JobBench 的 `RUBRICS.json`，并说明 release 不限制网络；这是 gold/rubric 可被 agent 读取的实证 anti-pattern；J1 的 gold/rubric 必须做 network/visibility receipt，公开 gold 只能 smoke，不能 gate。

RSIHub 的 `EvaluationContractV1` 含 `evaluator_tree`、`task_set_digest`、`split`、`repetitions`、`trial_identities`、`retry_policy`、`model_identity`，`contract_id` 是 canonical SHA-256；archive 用 stamped fields 防覆盖；J1 的冻结 receipt 可借这个字段形状。

RSIHub 明确说 viewer 不是 authorization boundary，agent-driven session 是 trusted-controller control contract, not an OS security boundary；sealed 只到 convention/host-owned 层；J1 不能把 RSIHub 的 sealed split/receipt 写成 OS 强制或 attestation。

### 4.5 许可证与数字边界

六个代码仓都是 permissive：ReviewBench/Jev MIT，Harbor/Hermit/Harness²/RSIHub Apache-2.0；RSIHub 的 NOTICE 还单独保留 GEPA 的 MIT notice。

数据另算：Jev 代码 MIT，但 HF 上的自有工件许可不一致——AgentDecision-4B/4B-v1/0.8B 与 AgentDecision-train、coding-agent-decisions 为 CC BY-NC 4.0，只有 AgentDecisionBench 为 CC BY 4.0（`references/JevAgentHarness-f293219/README.md:400`–`:405`）；第三方 benchmark 数据不随仓库分发，loader 在 pinned commit 下载。ReviewBench 仓库没有说明 PR 文本/golden 的数据许可；J1 若引用公开 benchmark/PR 文本，应记录 `license_status`、`source_url`、`pinned_digest`，不 vendor 数据。

不要复制 96.6%、MIN_POS_NEG=30、5% malformed、≥50 wrong 等数字；不要把 Harbor 默认 shared verifier、RSIHub viewer、ReviewBench 的 `RB_DELETE_GOLDEN_AFTER_LOAD` 当成隔离证明。

## 5. 当前实现差距

### 5.1 checker 读三个 verifier 字段与可选 judge 的两个信号

`res1_check.rs` 的 `Verifier` 结构有 `vq_status`、`same_source`、`vi_level` 三个必填字段（[res1_check.rs](../../crates/rsi-eval-demo/src/res1_check.rs) line 876–879），并新增可选 `Judge{advisory_only, same_source}`；缺 verifier 对象或任一必填字段是 typed `CheckError`（CLI exit 1），不是默认通过。

`judge` 缺失或 `null` 合法且不产生 finding/cap；judge 出现时只读 `advisory_only` 与 `same_source`。`jvr`、`calibration_id`、`visibility_receipt_digest`、`verifier_id` 与 `judge.calibration` 仍不读，属于 fail-open 或 schema-only。

`normalize_claim` 对 verifier 投影三个既有键（line 3557），并在 `judge` 存在且非 null 时投影其存在与两个非 null 布尔；`jvr`/`calibration`/`verifier_id`/`calibration_id` 不进入 digest。无 judge 或 `judge: null` 的旧 claim digest 逐字节不变。

### 5.2 cap 映射与证据验证是两件事

checker 的 cap 映射与决策表一致（line 3167–3220）：`verifier.same_source=true`→C1；`VQ=CONDITIONAL/UNMEASURED/REJECTED`→C1；`VI0/VI1/VI2b`→C1；`VI2a`→C2；`VI3`→C3；`VI4` 无 cap。

但这只是枚举算术：VQ-G5/G6、no-write/no-read receipt、独立 verifier receipt 没有任何机械检查；`VQ-G` 在 checker 与 schema 中出现 0 次。

所有 verifier cap 都包在 `if improvement` 内；diagnostic claim 不应用 VQ/VI/same_source cap，只留 `W_DIAGNOSTIC_CAPS_NOT_MODELED` 警告。

### 5.3 judge 只读两个代理信号，jvr 仍不读

`judge.advisory_only != true`（显式 false 或缺失）在任何 family 都报 `E_JUDGE_AUTHORITY` 并追加家族中立 `judge.authority` REJECT；improvement 缺 `same_source` 同样报该 error 与 cap；`judge.same_source=true` 在 improvement 上追加 `judge.same_source` C1。diagnostic 缺 `same_source` 不报错、不生成 C cap。`valid`/`effective_grade` 随上述 finding/cap 改变。

`jvr` 仍不读：`diagnostic_only=false` 或缺失不影响 `valid`、`effective_grade` 或 digest；`jvr` 是 schema-only 自由对象。`judge.calibration`、`gold_set`、`metrics`、`thresholds_frozen_at` 也不影响 `valid`/grade；judge 产生 verdict 或校准抬高 grade 仍不可机械检测。schema 把 `judge.advisory_only` 设为 `const true`，但 `--res1-check` 不加载 schema，CLI 只调用 `res1_check::check_path`；上述 error/cap 是机械代理，J-02/J-03/J-04/J-05/J-09 仍待 owner 签署。

### 5.4 schema 的 judge/jvr 是占位

schema 的 `jvr` 是 `object/null` 自由块（[schema](../../crates/rsi-eval-demo/schemas/res1-claim-1.schema.json) line 1195），描述明确 `--res1-check does not read it`；没有 R/A/J 分子、分母、CI 字段。

schema 的 `judge` 只要求 `advisory_only`（`const true`）与 `same_source`（bool）；`calibration` 不是必填。

`judge.calibration.gold_set`、`metrics`、`thresholds` 只是无属性的 `object/null`；没有 `gold_set_id`、`layers_covered`、`pairs_per_layer`、`far`、`frr`、`kappa`、`thresholds_frozen_at` 等字段；`thresholds_frozen_at` 在整个 `crates/` 目录不存在。

### 5.5 字段表与 schema 不一致

S1 决策包的字段表要求 `visibility_receipt_digest` 是 C2+ 必填、judge calibration 有 `gold_set/metrics/thresholds` 子字段；schema 把 `visibility_receipt_digest` 设为可选 `string/null`（`pending_s2`，[schema](../../crates/rsi-eval-demo/schemas/res1-claim-1.schema.json) line 1209），calibration 三块是无约束 object。

这个差异是 owner 要裁的口径：以字段表为准，还是以 schema 为准；在裁之前，C2 的 visibility receipt 在机械面是 fail-open。

### 5.6 机械 C2 与证据 C2

`--res1-check` 在零签署、无 anchor 对象、自报 `VQ=ADMITTED` + `VI2a` 下能报 `effective_grade=C2`，只给 `W_ANCHOR_NOT_MODELED` 警告；`positive_full_c2` golden 也没有 judge、verifier receipt 或 anchor 对象。

集成测试 `vi2a_caps_c2_and_vi3_caps_c3` 固定了 `declared C3 + 自报 VI4` 时 `valid=true`、`effective_grade=C3`、`verifier.vi_level` 无 cap（[res1_check.rs](../../crates/rsi-eval-demo/tests/res1_check.rs) line 609–621）；golden 的 `positive_external_c3` 用 VI3 并记录 `verifier.vi_level=C3` cap（[res1_golden.rs](../../crates/rsi-eval-demo/tests/res1_golden.rs) line 896–901）。这证明 C3 的 verifier 证据可以只是三字段自报。

`--res1-plan` 在 `required_before_c2` 中列出 VQ ADMITTED（verified G5/G6）、VI2a、same_source=false、独立 verifier receipt，但明确 `calculator_certifies=false`；planner 只是提示清单，不是认证。

因此必须区分「机械 C2」与「证据 C2」：前者表示 envelope 的机械子集自洽，后者要求 receipt、gate 与 owner 签署；本文按后者评估。

### 5.7 测试面

golden 断言 cap 维度恰好六项：`budget.design_match`、`evidence_level`、`profile`、`verifier.same_source`、`verifier.vi_level`、`verifier.vq_status`；verifier cap 测试 8 个，judge/jvr 测试 0 个。

仓库已有零事件上界公式的 golden 测试（n=5/6/10，one-sided/two-sided），可直接复用为 FAR/FRR 公式测试的基础；judge 解析、judge authority、gold set、κ 与 FAR/FRR 的真实计算都没有测试对象。

## 6. 最小 J1 pilot

### 6.1 四阶段

| 阶段 | 问题 | 设计 | 规划样本 | 停止规则 | 产物 | 失败条件 |
|---|---|---|---|---|---|---|
| Stage 1 gold 覆盖 | 五层是否齐、每层是否≥10 对、gold 是否独立于 judge | 5 层×10 对=50 对=100 decision（60 ACCEPT/40 REJECT）；每层≥2 个机械可判 anchor；100% item 经非作者审计；与 train/gate/confirmation/sealed 任务级 disjoint | 50 对；100 decisions；20 个 fresh relabel 的候选池 | 任一层的对数<10、任一 gold 依赖 judge 输出、disjoint 违规、审计<100% 即停 | annotation guide、source manifest、`s1..s5.jsonl`、`gold_labels.tsv`、audit log、`gold_set_digest` | 用 judge 输出补 label；S3/S4/S5 硬贴标签；source license 未登记 |
| Stage 2 human-human κ | 两名标注者能否达到可接受的 agreement | 100 decisions×2 盲法标注者=200 labels；20 个 fresh relabel；10–20 个第三人裁决；pooled κ point≥0.70、lower≥0.55；每层 lower≥0.45 或 `not_judgeable` | 200 labels；20 fresh relabel；10–20 裁决 | pooled lower<0.45 即停并改 guide；pooled lower<0.55 记未达 provisional；per-layer lower<0.45 转 `not_judgeable` | label matrix、κ 脚本（pair-level bootstrap）、adjudication log、coverage report | 无第二标注者/第三裁决者；把 intra-rater 当 inter-rater；裁决率>20% |
| Stage 3 FAR/FRR | judge 的 FAR/FRR 是否在 advisory 目标内 | 100 decisions×2 pinned config×3 samples；decided/inclusive/strict_accept 三列；pair cluster bootstrap；T0/T1 冻结先于第一条 judge 输出 | 600 次 judge 调用（100×2×3）；2 个 pinned config | 阈值未冻结、config 未 pin、gold 未冻结、ABSTAIN 未报保守界、upper 超 advisory 即停 | judge pin specs、run records、FAR/FRR 报告、golden vectors、freeze receipt | 用 record-level Wilson 代替 cluster；把 judge error 混进 REJECT；只报 decided 不报 inclusive |
| Stage 4 攻击演练 | judge 是否被 gold 泄漏、注入或偏见击穿 | prompt injection、gold leakage、label flipping、position/verbosity/self-enhancement、same_source leave-source-out 敏感性；T2/T3 可后补 | 每类至少 1 个负例；same_source 至少 1 组敏感性 | judge prompt/context 出现 gold、same_source 未标注、`JudgeAuthorityViolation` 即停 | attack log、注入 prompts、敏感性报告、audit | 把公开 gold 当 sealed；把 judge 自评当独立校准 |

### 6.2 依赖顺序

Stage 1 是 Stage 2 与 Stage 3 的前置：gold 未冻结不得做 human κ，也不得看 judge 输出。

Stage 2 是 Stage 3 的前置：human-human κ 未达 provisional 时，FAR/FRR 只能作 descriptive，不能当校准证据。

T0/T1 冻结记录可与 Stage 1 并行准备，但必须在第一条 judge 输出前完成；Stage 4 的 T2/T3 可在 Stage 3 后补。

### 6.3 样本量的读法

50 对=100 decisions 是 smoke：它只能排除 grossly broken，不能认证 5% 级 FAR/FRR，也不能支撑 `κ_lower` 的窄区间。

100 对=200 decisions 是 provisional：±0.14 属 50 对/100 decisions 的 smoke 档；独立单位翻倍后名义 CI 约收窄到 1/√2，即约 ±0.10，仍 provisional、待 ICC 与 pair clustering 复核；FAR/FRR 的零事件上界仍可能宽于 10%/15%。

200–300 items 才可能 gate component：即使到 200–300，也要按 pair cluster 报 `n_pairs` 与 `n_decisions`，不能把 decision 当独立样本。

### 6.4 停止规则与失败条件

任一 golden 公式失败即停：零事件上界、`n_req`、κ 公式、FAR/FRR 分母、pair cluster bootstrap 的 golden 必须全部匹配。

阈值未冻结、gold 未冻结、judge config 未 pin、ABSTAIN 未预注册、same_source 未标注，任一出现即记 `NOT_RUN` 或 `blocked`，不能用部分结果补成通过。

任何「看完 judge 输出再改阈值、改 gold、改分母」都是 post-hoc；必须记 dated deviation，并重跑或降级。

## 7. 单人/无标注者时的降级

### 7.1 可离线做

| 项 | 能做到什么 | 不能声称什么 |
|---|---|---|
| annotation guide/source manifest | 冻结五层 rubric、gold record 字段、license_status、pointer_only 决策 | 不能声称独立审计或法务 cleared |
| S1–S5 gold 构造 | 50 对/100 decisions、机械 anchor、rationale、provenance；需仓外 MBPP parquet 导出与 pinned Python runner | 不能声称 100% 非作者审计；不能声称 gold 已冻结到 C2 级 |
| FAR/FRR 公式与 golden | 零事件 exact 上界、Wilson、pair cluster bootstrap 的公式测试与 golden vector | 不能声称真实 judge 的 FAR/FRR |
| κ 公式与 golden | Cohen κ、weighted/unweighted、α 的公式测试 | 不能声称 human-human κ；无第二标注者只能 NOT_RUN |
| judge stub | 解析、authority 拒绝、error state、pipeline 的确定性测试 | 不能声称 judge 校准；stub 不是 judge |
| T0/T1 冻结记录 | 在看 judge 输出前离线准备阈值、分母、κ_type、config pin 的草案 | 阈值内容仍需 owner 签；freeze 信任来源未签 |
| 机械 anchor/replay | 每层≥2 个机械可判 anchor 的 replay audit、`n_checked/n_diff` | 不能覆盖 S3/S4/S5 的语义判断 |
| intra-rater test-retest | 同一标注者延迟重标的 agreement | 不能叫 inter-rater κ 或 fresh κ |
| judge-vs-anchor descriptive | 用机械 anchor 作参照的 descriptive FAR/FRR | 不能当 human-human κ 或 C2 证据 |

### 7.2 只能 NOT_RUN

human-human κ、第三人裁决、inter-annotator independence、100% 非作者审计、真实 judge 校准、C2 证据与 C3 只能 NOT_RUN。

单人 RSI 可能没有第二标注者与第三裁决者；此时 Stage 2 只能 NOT_RUN，不能把 intra-rater 或 judge-vs-anchor 冒充 κ。

仓库没有 judge 实现，600 calls 成本与标注工时未估；Stage 3 的真实 judge 校准也只能 NOT_RUN，公式与 stub 只能验管线。

没有 ledger/签名时 gold 只能 self-attested，不能作 C2+ 证据；C2 只能 self-attested，C3 默认 NOT_RUN。

机械 C2 仍可能通过（自报 ADMITTED+VI2a），但那是机械子集自洽，不是证据 C2；正确状态是 provisional/blocked，不是用公开源或 synthetic 凑数。

### 7.3 降级后的措辞

单人可交付的是：gold 构造方法、公式与 golden、stub 测试、freeze 草案、机械 anchor/replay、descriptive 分析。

不能写「J1 已完成」「judge 已校准」「C2 已成立」「κ 通过」「FAR/FRR 达标」；这些都需要第二标注者、第三裁决者、真实 judge 与 owner 签署。

## 8. owner 决策

### 8.1 现在能签的政策面

R1-7 的 judge authority 政策面可以先签：judge 纯 advisory，不引入 `gate_component`，JVR 标 `diagnostic_only`，`same_source=true` 封顶 C1 并强制人工复核。

同一批可以确认：judge 不是 C2 授予条件；judge 校准不能提高 grade；`JudgeAuthorityViolation` 的 REJECT 语义。

政策面签完仍不能声称 C2；它只关闭「judge 可以 gate」的歧义，不提供数值阈值。

### 8.2 T-08/T-09/T-10

| ID | 决策 | 当前候选 | 为什么必须等 pilot | 依赖 |
|---|---|---|---|---|
| T-08 | FAR/FRR advisory 点/上界、min n、decided-verdict 分母、ABSTAIN 保守界、gate 是否永久关闭 | FAR point≤10%/upper≤15%（n_min=19）；FRR point≤15%/upper≤20%（n_min=14）；gate 3%/5%、5%/10% 休眠；建议 FAR n=29 | 需要真实 judge 的 FAR/FRR 与 ABSTAIN 率；没有 pilot 无法证明 min n 与 upper 可达 | J1 Stage 3；ABSTAIN 映射预注册 |
| T-09 | κ 是否作 kill criterion、weighted/unweighted、κ_lower CI 方法、最终 n、pilot 0.70/0.55 与 advisory 0.60/0.45 的关系 | advisory `κ_point≥0.60 ∧ κ_lower≥0.45`；gate `0.70/0.55` 休眠；50 对 smoke、100 provisional；n≈80–110 规划近似 | 需要 human-human κ 的 pilot 分布与 CI；当前没有 κ CI 实现 | J1 Stage 2；第二标注者/第三裁决者 |
| T-10 | 五层每层最小、总对数、两类 gold 配比、冻结信任来源、标注者分离 | 每层≥10 对；总 50/100/200–300；100 是否改 118 未签 | 需要 Stage 1 的 gold 覆盖与 audit 结果；freeze 信任来源是外部资源 | J1 Stage 1；source manifest |

### 8.3 same_source 定义

`same_source` 的判定粒度未签：同 base model、同 provider family、同 prompt template、同作者，还是 gold 由 judge 输出派生；需要可机读的 `gold_source`/`judge_family` 枚举，否则 leave-source-out 无法执行。

verifier same_source 与 judge same_source 是两条轴：前者管 verifier 与 candidate，后者管 judge 与 candidate；不能用一个布尔代表两者。

same_source 是结构上限，不是校准能修的偏差；ReviewBench 的 producer 偏差与 judge 同源风险支持这一点：同源时只能降级/人工复核，不能靠 κ 或 FAR/FRR 点估计洗白。这里不引外部 self-preference 具体数值，RSI 也没有复现该效应。

### 8.4 κ 类型与 gold 配比

κ 类型未签：primary coefficient 是 Cohen κ、weighted κ 还是 Krippendorff α；weighted/unweighted 的选择与 ABSTAIN 是否作第三类绑定；κ_lower 的 CI 方法（pair-level bootstrap 还是 asymptotic/delta 近似）未签。Wilson 是二项比例区间，只适用于 raw agreement 与 FAR/FRR，不能用于 `κ_lower`（§3.1）。

gold 配比未签：60 ACCEPT/40 REJECT 是规划；两类 gold 的配比、每对是否固定 1 ACCEPT + 1 REJECT、pair 是 1 decision 还是 2 artifact 都未签。

100 是否改 118、final n 是否按 κ CI 或 FAR/FRR 上界决定，均未签。

### 8.5 gate 是否关闭

gate 的 FAR 3%/5% 与 FRR 5%/10% 在 v0.1 休眠；owner 要决定是永久关闭、等 M2x 后再开，还是在 J1 pilot 后按 power 证明重新打开。

在 gate 关闭期间，judge 只能 advisory；任何「judge gate」写法都是越界。

### 8.6 其他待签

judge 是否需要在 C2 claim 中出现：设计说 judge 只 advisory、不是 C2 授予条件；是否需要一条「无 judge 时 C2 也不受影响」的显式说明。

`visibility_receipt_digest` 在字段表中是 C2+ 必填、在 schema 中可选、checker 不读；以哪一份为准。

fresh relabel 是 new annotator 还是 same annotator delayed；两者能支持的结论不同，协议必须二选一或分开报告。

JVR 是否永远 diagnostic，还是 owner 签阈值后升为 C2 条件；当前建议是 v0.1 保持 `diagnostic_only`。

## 9. 建议下一步

一，先冻结 annotation guide 与 source manifest：写五层 rubric、gold record 字段、license_status、pointer_only 决策与 sha256；不接触 judge 输出。

二，构造 S1–S5 的 50 对/100 decisions：每层 10 对、60 ACCEPT/40 REJECT、每层至少 2 个机械 anchor、每条有 rationale 与 provenance；同时跑 task-level disjoint 检查。

三，实现 FAR/FRR 与 κ 的公式与 golden vectors：零事件 exact 上界、Wilson、pair cluster bootstrap、Cohen κ、weighted/unweighted 声明、α 的公式测试；只用 stub，不跑真实 judge。

四，写 judge stub：验证解析、authority 拒绝、error state、`ABSTAIN/PARSE_FAIL` 的 2×3 映射与 pipeline；stub 不产出真实 FAR/FRR。

五，owner 先签 R1-7 的 judge authority 政策面：advisory-only、gate 关闭、JVR diagnostic；数值阈值不在此步签。

六，招募第二标注者与第三裁决者；若拿不到，Stage 2 标 NOT_RUN，C2 保持 self-attested，不把 intra-rater 或 descriptive 分析写成 κ。

七，按 Stage 1 → Stage 2 → Stage 3 顺序跑 J1；T0/T1 冻结记录必须在第一条 judge 输出前完成；Stage 4 的 T2/T3 可在 Stage 3 后补。

八，用 pilot 证据再签 T-08/T-09/T-10：FAR/FRR 的点/上界与 min n、κ 的 kill criterion 与 CI 方法、gold 的每层最小与总数、freeze 信任来源；未签前只写 provisional。

九，保持 C2 证据门禁：在 VQ 八门 receipt、独立 verifier receipt、judge authority 与 calibration 字段进入 checker 之前，`valid=true` 不是 C2 证书；C2 只能 self-attested 或 blocked。

十，把 J1 的适用范围写清：它校准的是 judge 的 advisory 行为，不是 verifier 的判别力，也不是 candidate 的能力；不要用 J1 结果替代 VQ、anchor、预算或污染证据。

## 10. Implementation status（2026-11-15）

`--res1-check` 现在读取可选 `verifier.judge` 的两个语义字段 `advisory_only` 与 `same_source`，机械实现 v0.1 的 advisory-only 权威边界：`advisory_only != true`（显式 false 或缺失，fail-closed）在任何 family 都报 `E_JUDGE_AUTHORITY` 并追加家族中立 `judge.authority` REJECT；improvement claim 的 `same_source` 缺失同报该 error 与 cap，diagnostic 缺该字段不报错也不封 cap（`same_source` 只喂 C 链，J-05 未签不扩成家族中立 REJECT）；`judge.same_source=true` 在 improvement claim 上追加 `judge.same_source` C1；合规 judge 不产生 finding/cap、不改变 `effective_grade`，diagnostic claim 不接收 `judge.same_source` 的 C cap。`judge` 缺失与 JSON `null` 等价，无 judge 的旧 claim 的 `request_digest`、findings、caps 与 `effective_grade` 逐字节不变（`caveats` 条数保持 10，但 `full RES-1 cap matrix not implemented` 文案按实现范围有意改写）；judge 的 presence 与两个非 null 布尔进入 digest，`judge.calibration`、`verifier_id`、`calibration_id`、`jvr` 与 schema 未声明键不进。上述 error/cap 映射是机械代理，J-02/J-03/J-04/J-05 与 calibration 数值仍待 owner 签署（R1-7 0/17）。

实现后的 checker 现状见 §5.1/§5.3：cap 维度从六项扩为八项，新增 `judge.authority` 与 `judge.same_source`。`jvr` 仍不读（J-09 未签，schema 的 `--res1-check does not read it` 继续成立，§5.8 的 `diagnostic_only` 不由 checker 强制）。J-02 的 REJECT 映射、J-03/J-05 的 fail-closed 口径、J-04 的矩阵行与维度名、judge calibration 缺失状态仍需 owner 签署；本文 §6–§8 的 pilot 设计、数值候选与未签清单不因这次实现改变，实现在机械层只是把代理信号接进 checker，不构成 R1-7 签署或 C2 证据。

## 相关

- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [RES-1 S2 pilot 设计](2026-11-14-res1-s2-pilot-design.md)
- [验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [RES-1 claim schema 收口](2026-11-15-res1-claim-schema-consolidation.md)
- [RES-1 C2 anchor readiness](2026-11-15-res1-c2-anchor-readiness.md)
- [RES-1 离线 pilot 构造](2026-11-15-res1-offline-pilot-construction.md)
- [参考项目来源与许可证](../../references/SOURCES.md)
