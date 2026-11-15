# RES-1 claim schema 决策包：canonical 字段、迁移与 golden vectors

Type: survey
Status: current
Updated: 2026-11-14

一句话说明：把 `res1-claim-1` 从「四套 budget、两套 profile、§3.7 示例与 checker 不兼容、defeater/anchor/verification_budget 只有散文」收敛成一份可交给 owner 签署、随后可落 JSON Schema 的 canonical 决策包；本文只给建议与迁移，不改代码、不代签。

## 0. 问题、方法与边界

### 0.1 问题

S5 完成后，`--res1-check` 已经有结构、cap、defeater、re-grade、lineage/anchor 的机械子集，但 schema 本身还没有单一事实源：budget 有四种写法，profile 有两个值域，§3.7 的最小 JSON 无法通过 checker，`anchor` 覆盖/回归与 `verification_budget` 只有散文，ApprovalGrant 在 RES-1/M2x/M3 之间字段不互操作。S1 如果要冻结 schema，必须先回答「哪个字段是 canonical、旧字段怎么迁移、哪些值必须由 owner 签」。

本文就是这份决策包。它不执行 S1，也不把任何建议写成现行标准；owner 签署前，所有 canonical 字段都只是 `D` 级建议。

### 0.2 方法与核验

本轮按六条线并行：budget canonical、profile/envelope/defeater、anchor 仪器、contamination/judge、verification budget/plan_ref、ApprovalGrant 别名。每条线读 ORSI 设计/代码与选定参考项目，产出 `source_path:line`、逐字 quote 与 `field_proposals`；随后独立核验员重开文件行核对。共 60 条 findings：51 confirmed、9 partially_confirmed、0 refuted、0 unreachable。9 条 partial 的原因集中在：把「建议」写成「已规定」、把「cm」当成「协议」、把多行规则压缩成一句、以及 §3.7 示例的「9 处不合规」少算一项。

综合阶段的原始 workflow 因 StructuredOutput schema 重试上限失败（synthesis agent 未返回 required 字段），本文由主会话基于六条线已核验的 findings 与 field_proposals 综合。六条线的 scout/verifier 结果都已落盘；没有新增外部来源，也没有运行参考项目代码。

### 0.3 证据标签与读法

沿用前几份报告：`A` 表示仓库/参考项目已有实现、测试或明确文档（静态读到）；`P` 表示设计/论文/草案；`D` 表示 ORSI 设计判断；`G` 表示缺口。本文的 canonical 字段表整体是 `D`（待签），只有被 `A` 支持的字段名/结构才有外部先例；`source` 列写的是先例出处，不是签署依据。

### 0.4 边界

本文不修改任何文件，也不把 `res1-claim-1` 冻结成 JSON Schema。它只回答「如果 owner 现在要签，签哪些字段、哪些枚举、哪些迁移、哪些 golden vector」。代码层面的 `--res1-check` 与 `--res1-plan` 行为保持不变；S1 实施必须另做一次变更。

## 1. 结论

### 1.1 十条 canonical 决策

| 决策 | 建议 | 依据 | 待签 |
|---|---|---|---|
| profile 值域 | `profile ∈ {lite, full, external}`，只表示采用层级与 grade cap；draft 状态改由 `status=proposed` + `standard=res1-draft` 表达 | §11.3 与 checker 的唯一实现；§10.2 把 draft 塞进 profile 造成两套值域 | 是：profile 是否只保留三层 |
| grade/evidence | 扁平顶层 `declared_grade` + `evidence_level`；`evidence_grade` 嵌套对象在 v0.1 废弃 | §3.2/§3.7 用嵌套，checker 读顶层；两套写法 | 是：是否接受 MAJOR 迁移 |
| split role | canonical 五值 `{train, gate, confirmation, sealed, transfer}` + `execution_role=anchor`；`role=anchor` 仅作 legacy 别名 | 设计 §1.3 明确 anchor 是执行角色；checker 已接受两种形态 | 是：是否把 `role=anchor` 一次性迁移为 `sealed + execution_role=anchor` |
| budget | canonical 用 `design` + `actual_usage` 两段；`design_match ∈ {matched, unmatched, not_checked}`、`usage_match ∈ {within_tolerance, outside_tolerance, unknown, not_checked, checked_unclassified}` 由 checker 从数值重算，自报值不一致报 error | §8.1 字符串枚举 + §3.3 bool + §3.7 matched + checker bool 四套写法；RRSI/ModularRSI 的 reserve/settle 结构 | 是：是否以 §8.1 扩展为 canonical，以及 `known` 是否只映射为 `checked_unclassified` |
| verification_budget | 独立对象，每项 `Quantity {value, unit, status}`；单位 `{count, runs, hours, tokens, USD_micros}`；C2+ 必填，缺 `required_minimum`/`provided` 记 insufficient，`provided < required_minimum` 记 `VerificationBudgetExceeded` | §8.1/§8.4；EXP-02 指出缺 tokens、cache 未拆；RSI Tax 只给 token 口径 | 是：九类字段的最小值、单位默认与半径映射 |
| anchor | split 级存原始证据（`measured_n`/`task_count`/`freeze_state`/`frozen_at`/`freeze_receipt`/`same_code_count`/`provenance_class`/`exposure_status`/`sealed*`/`disjoint_from`/`evaluation_points`）；claim 级只存 `anchor.split_refs[]` 与 `anchor.non_inferiority`（prereg、min_anchor_n、margin_pp、direction、method、rule、点估计/上界/回归事件） | §3.3 anchor 行与 §5.8；RSIHub sealed anchor、Life-Harness TEST freeze、EvoAgentBench task-ID disjoint | 是：anchor 最少条数、margin、方向、point-only vs upper-bound 规则 |
| contamination/judge | claim 存 `contamination{status,status_scope,provenance_classes[],provenance_digest,probes[]}`；split 存 `exposure_status`/`sealed_enforcement`/`sealed_access_log_digest`/`sealed_allowlist_digest`/`self_attested`；verifier 存 `visibility_receipt_digest` 与 `judge{advisory_only,same_source,calibration{gold_set,metrics,thresholds}}` | §6.1/§6.4/§6.7、§5.5；RSIGym 恒真审计、Harness² rubric 下载、ReviewBench agreement、Jev Wilson | 是：`no_evidence_detected` 的 probe 门槛、judge FAR/FRR/kappa 门槛 |
| plan_ref | C2+ claim 增加 `plan_ref{schema_version,request_schema,request,request_digest,canon_version,ceiling,anchor_split_refs,prereg_ref}`；checker 重算 digest 与 ceiling | `res1-plan-2` 已能算 C2/C3 ceiling；claim 无法携带 anchor_n/margin/sealed 前提 | 是：是否接受内联 request 的 digest 绑定 |
| Grant | canonical Grant = M2x GrantV2（M2a §7.2 + M2x §4.1）；M3 §3 字段是别名；claim 侧只存投影 `approval_grant{grant_ref{grant_id,grant_digest,grant_version}, linkage, owner, scope, max_uses, expires_at, rollback_ref, approval_mode}` | M3 §3 是压缩别名；M2x 单次消费 `(grant_id,use_index)`；DSH allowed-once、Codex standing approval 反例 | 是：canonical 归属 M2x、d1 `max_uses=1`、`rollback_ref` 是否移出 Grant |
| defeater | v0.1 optional、structural-only；最小必填 `{defeater_id, kind, target_ref, declared_status}`；`target_kind` 可选并由 kind 派生；`trigger/evidence_refs/resolution` 可选；`status` 改名 `declared_status`；`cap_grade/reject_claim` 只记意图并 warning | 检查器已实现但设计稿没有；GSN/ASPIC+ 支持结构，grounded 语义未实现 | 是：defeater 是否进 v0.1、是否接受改名 |

### 1.2 Owner 必须签署的选择

一，profile 是否只保留 `{lite, full, external}`，并把 draft 状态移到 `status`/`standard`；这决定 §10.2 与 §11.3 的冲突怎么解。

二，`declared_grade`/`evidence_level` 是否改为扁平顶层，`evidence_grade` 是否废弃；这决定 §3.2/§3.7/§9.1/§9.2 是否同批改。

三，`role=anchor` 是否一次性迁移为 `role=sealed` 或 `role=confirmation` + `execution_role=anchor`；这是 MAJOR，会影响所有旧 claim 的 digest。

四，budget 是否以「§8.1 值域扩展 + design/actual 重算」为 canonical；`known` 是否只映射为 `checked_unclassified`，而不自动成为 `within_tolerance`。

五，`verification_budget` 九类字段的最小值、单位默认、`impact_radius`→最低验证强度的表；`provided < required_minimum` 是评测前 REJECT 还是 claim 检查时 insufficient。

六，anchor 的最少条数、margin、方向、point-only vs point-or-upper 规则；5/10/29/59 与 1.2× 都不是现行默认。

七，contamination 的 `no_evidence_detected` 门槛：detection probe 的 known-positive/negative、sensitivity、样本量、预注册时间；judge 的 FAR/FRR/kappa 门槛。

八，defeater 是否进 v0.1，以及 `status` 是否改名 `declared_status`、`cap_grade/reject_claim` 是否降级为意图。

九，Grant canonical 是否定为 M2x GrantV2，claim 是否只存投影；d1 是否强制 `max_uses=1`，`rollback_ref` 是否留在 claim 侧。

十，`plan_ref` 是否内联完整 PlanRequest；如果只存路径，单文件 checker 无法重算 digest，C2+ 只能 insufficient。

### 1.3 不能从本文推出的结论

不能推出「schema 已冻结」：本文只是决策包，owner 未签。不能推出「canonical 字段都有外部先例」：profile/status/defeater 的结构来自草案与检查器，anchor 的部分字段来自参考项目，verification_budget 的数值映射没有任何外部标准。不能推出「迁移是自动的」：`role=anchor`、budget 字符串、`evidence_grade` 嵌套都涉及 MAJOR 或至少 MINOR，旧 claim 需要显式迁移或 typed error。不能推出「res1-check 的 `valid=true` 已经等于 C2/C3」：本包新增的 anchor/contamination/judge/verification budget 字段仍需 S2 实现 cap。

## 2. Canonical 字段表

下表是建议的 `res1-claim-1` canonical 形态。`required` 取值：`always`、`C1+`、`C2+`、`C3+`、`optional`。所有字段在 owner 签署前都只是 `D`。

### 2.1 Envelope 与 grade

| 字段 | 类型/约束 | required | 说明 |
|---|---|---|---|
| `schema_version` | 常量 `res1-claim-1` | always | 版本仍可保持 1；canonical 化本身不强制升 2，但迁移规则必须写清 |
| `claim_id` | 非空字符串 | always | 唯一身份 |
| `claim_family` | `improvement` / `diagnostic` | always | C/D 不可比 |
| `profile` | `lite` / `full` / `external` | always | 只表示采用层级与 cap；draft 不放这里 |
| `standard` | `res0` / `res1-draft` / `res1-0.1` | optional，缺省 `res0` | 把「按哪版标准评估」与 profile 分开 |
| `status` | `proposed` / `measured` / `adjudicated` / `active` / `stale` / `expired` / `superseded` / `revoked` | optional，缺省 `proposed` | draft 期用 `proposed` |
| `declared_grade` | `REJECT` / `UNSCORED` / C0-C4 / D0-D2 | always | 作者声明；必须与 family 同链 |
| `evidence_level` | `mechanism_demo` / `real_public_harness_smoke` / `production` | always | 扁平顶层；不再嵌套 `evidence_grade` |
| `measured_at` | 真实 `YYYY-MM-DD` | always | 测量时点 |
| `expires_at` | 真实 `YYYY-MM-DD`，≥ `measured_at` | always | 生命周期唯一家 |
| `supersedes` | 非空 claim_id，不等于自身 | optional | 取代关系 |
| `defeaters` | 对象数组 | optional | v0.1 structural-only，见 2.5 |
| `re_grade` | `{from,to,rule_version}` | optional | 与 `re_assessment` 互斥 |
| `re_assessment` | `{trigger,evidence_refs[]}` | optional | 与 `re_grade` 互斥 |

### 2.2 change 与 splits

| 字段 | 类型/约束 | required | 说明 |
|---|---|---|---|
| `change.case_id` | 非空字符串 | always | |
| `change.baseline_digest` / `candidate_digest` | 非空且不同 | always | 相同即无改动可归因 |
| `change.diff_scope` | 非空字符串数组 | always | |
| `change.mutation_kind` | `single` / `bundle` | always | bundle 要列成员与交互假设 |
| `change.recursion_degree` | `d0` / `d1` / `d2` | always | d1 需 Grant；d2 转 R3 |
| `change.impact_radius` | `R0`-`R3` | always | d0≤R1、d1≥R2、d2=R3 |
| `change.external_anchor` | bool，默认 false | optional | d1 无外部锚 cap C1 |
| `change.generation` | 整数 0..=1000000，默认 0 | optional | lineage 位置，不是 `horizon.generations` |
| `change.parent_claim_id` | 非空、trim 后非空、≠自身 | generation>0 必填 | 父 claim 不加载 |
| `change.approval_grant` | 投影对象（见 2.6） | d1 improvement 必填 | d1 缺 Grant 即 UnsupportedChangeClass |
| `splits[].split_id` | 非空 | always | |
| `splits[].role` | `train`/`gate`/`confirmation`/`sealed`/`transfer` | always | canonical 五值；`anchor` 仅 legacy 别名 |
| `splits[].execution_role` | `anchor` | optional | 可落在 sealed/confirmation 上 |
| `splits[].task_set_digest` | 非空 | always | gate 与 anchor/transfer 不得相同 |
| `splits[].selection_eligible` | bool，语义默认 train=true，其余=false | optional | anchor 显式 true 是 error |
| `splits[].feeds_mutation_feedback` | bool，默认 false | optional | anchor 显式 true 是 error |
| `splits[].measured_n` | 整数 ≥0，≤ `task_count` | C2+ anchor | 排除 same-code 与 measurement_failure |
| `splits[].task_count` | 整数 ≥ measured_n + same_code_count | optional | missing/UNSCORED 的分母 |
| `splits[].freeze_state` | `declared` / `frozen` | C2+ anchor | 只有 frozen 才有资格 C2 |
| `splits[].frozen_at` | 日期 ≤ measured_at | C2+ anchor frozen | |
| `splits[].freeze_receipt` | `{kind,digest,recorded_at}` | C2+ anchor | 不接受自报布尔 |
| `splits[].same_code_count` | 整数 ≥0 | C2+ anchor | >0 → C1/mechanism_only |
| `splits[].provenance_class` | `real_task`/`public_benchmark_proxy`/`synthetic` | C2+ anchor | synthetic → mechanism_only |
| `splits[].exposure_status` | `not_exposed`/`gate_read`/`feedback_exposed`/`sealed_read` | C2+ anchor | anchor 必须是 sealed_read |
| `splits[].sealed` | bool，默认 false | optional | role=sealed 时 true |
| `splits[].sealed_enforcement` | `convention`/`partial`/`verified` | C3+ sealed | C3 需 verified |
| `splits[].sealed_access_log_digest` | sha256 | C2+ sealed | 无 log 只是标签 |
| `splits[].sealed_allowlist_digest` | sha256 | C2+ sealed | |
| `splits[].self_attested` | bool，默认 true | C2+ | true 只作内部 leak check |
| `splits[].disjoint_from` | `[{split_id,task_overlap_count,checked_digest}]` | C2+ anchor | task-ID 级零重叠 |
| `splits[].evaluation_points` | `[baseline,candidate]` | C2+ anchor | 单臂只能 C1 |

### 2.3 budget 与 verification_budget

| 字段 | 类型/约束 | required | 说明 |
|---|---|---|---|
| `budget.budget_id` | 非空 | always | |
| `budget.budget_version` | `res1-budget-1` 或 semver | optional | 进入 digest |
| `budget.budget_digest` | sha256 | always | 规范化 BudgetContract 的 hash |
| `budget.design` | 预注册 caps/K/model binding/normalization | C2+ | `design_match` 的数值真源 |
| `budget.actual_usage` | 每臂 usage，token 四分、cost_status | C2+ | `usage_match` 的数值真源 |
| `budget.design_match` | `matched`/`unmatched`/`not_checked` | always | checker 重算；自报不一致 error |
| `budget.usage_match` | `within_tolerance`/`outside_tolerance`/`unknown`/`not_checked`/`checked_unclassified` | always | `known` 只映射 `checked_unclassified` |
| `budget.deviations` | 对象数组 | optional | unmatched/outside 时必填 |
| `budget.normalization_basis` | `task_family_median`/`preregistered_unit`/`none` | C2+ | 跨族比较必需 |
| `budget.normalization_reference` | `baseline_family_median`/`not_applicable` | C2+ | 禁止每臂各归一 |
| `budget.verification_budget_id` | 非空 | C2+ | 独立对象引用 |
| `budget.verification_budget_digest` | sha256 | C2+ | 防事后改预算 |
| `budget.verification_budget` | 内联对象或引用 | C2+ | 见下 |
| `budget.verification_coverage` | `{required_minimum,provided,status}` | C2+ | status `covered`/`below_minimum`/`unknown` |
| `budget.design_match_exception` | `{owner,scope,grant_ref,expires_at}` | optional | owner 例外必须可核 |
| `verification_budget.verification_units` | 空对象（deprecated） | optional | 非空是 typed error |
| `verification_budget.independent_verifier_count` | Quantity `{value,unit:count}` | C2+ | C2 至少 1 |
| `verification_budget.anchor_coverage` | Quantity `{value,unit:count}` | C2+ | 与 plan_ref anchor_n 对齐 |
| `verification_budget.executable_test_coverage` | `{covered,total,unit:count}` | C2+ | |
| `verification_budget.contamination_probe_count` | Quantity `{value,unit:count}` | C2+ | |
| `verification_budget.adversarial_suite_runs` | Quantity `{value,unit:runs}` | C2+ | |
| `verification_budget.judge_calibration_runs` | Quantity `{value,unit:runs}` | optional | 用 judge 时必填 |
| `verification_budget.sealed_access_hours` | Quantity `{value,unit:hours}` | C3+ | 旧 minutes /60 |
| `verification_budget.human_review_hours` | Quantity `{value,unit:hours}` | C2+ | |
| `verification_budget.verification_tokens` | Quantity `{value,unit:tokens}` | C2+ | 旧单位表缺 tokens |
| `verification_budget.verification_usd_micros` | Quantity `{value,unit:USD_micros}` | C2+ | 同 price_basis 才可比 |
| `verification_budget.required_minimum` | 与 provided 同键同单位 | C2+ | 由 impact_radius 表派生 |
| `verification_budget.status` | `sufficient`/`below_required`/`unresolved` | C2+ | below → VerificationBudgetExceeded |
| `plan_ref` | 对象（见 2.7） | C2+ | 绑定 res1-plan-2 |

### 2.4 verifier、contamination 与 judge

| 字段 | 类型/约束 | required | 说明 |
|---|---|---|---|
| `verifier.vq_status` | `ADMITTED`/`CONDITIONAL`/`UNMEASURED`/`REJECTED` | always | 后三者 cap C1 |
| `verifier.same_source` | bool | always | true → C1 |
| `verifier.vi_level` | `VI0`-`VI4` | always | VI0/VI1/VI2b→C1、VI2a→C2、VI3→C3 |
| `verifier.visibility_receipt_digest` | sha256 | C2+ | gold/rubric 可见性 receipt |
| `verifier.judge.advisory_only` | bool，必须 true | always（有 judge 时） | false → REJECT |
| `verifier.judge.same_source` | bool | always（有 judge 时） | true → C1 + 人工复核 |
| `verifier.judge.calibration.gold_set` | `{gold_set_id,gold_set_digest,layers_covered,pairs_per_layer,n_pairs,human_audited}` | optional | 五层每层 ≥10 对 |
| `verifier.judge.calibration.metrics` | `{far,frr,far_ci,frr_ci,denominator,kappa,kappa_type}` | optional | agreement 不能填 FAR/FRR |
| `verifier.judge.calibration.thresholds` | `{thresholds_frozen_at,thresholds_digest,threshold_values,fitted_on}` | optional | 未冻结不能作 C2 证据 |
| `contamination.status` | `no_evidence_detected`/`suspected`/`confirmed`/`unknown` | C1+ | scope 内最差 |
| `contamination.status_scope` | `{applies_to,task_set_digest?,task_ids?}` | C1+ | 污染状态必须绑定范围 |
| `contamination.provenance_classes` | 非空、去重枚举数组 | C1+ | 一个 claim 可覆盖多来源 |
| `contamination.provenance_digest` | sha256 | C2+ | 无 provenance 不进 C2+ |
| `contamination.probes[]` | `{probe_id,probe_class,probe_type,contamination_type,result,calibration,threshold_preregistered_at,executed_at,receipt_digest}` | C1+ | detection/process 分层 |
| `contamination.probes[].calibration` | `{known_positive_count,known_positive_hits,known_negative_count,known_negative_hits,sensitivity,ci_method}` | C2+ | no_evidence_detected 的准入 |
| `contamination.probes[].threshold_preregistered_at` | date-time ≤ executed_at | C2+ | 防事后调阈值 |

### 2.5 anchor 与 defeater

| 字段 | 类型/约束 | required | 说明 |
|---|---|---|---|
| `anchor.split_refs` | 非空、去重 split_id 数组 | C2+ improvement / D1+ diagnostic | 每项解析到 is_anchor_split |
| `anchor.non_inferiority.prereg` | `{prereg_id,prereg_digest,frozen_at}` | C2+ | 单文件 checker 不能加载 PAP |
| `anchor.non_inferiority.min_anchor_n` | 整数 ≥1 | C2+ | owner 签；不写死 5/10/29/59 |
| `anchor.non_inferiority.margin_pp` | (0,100) | C2+ | owner 签 |
| `anchor.non_inferiority.direction` | `degradation_is_positive` | C2+ | 固定符号，避免同一 delta 两读 |
| `anchor.non_inferiority.method` | `tost` / `exact_zero_event_upper` | C2+ | 两种统计含义不同 |
| `anchor.non_inferiority.rule` | `point_only_rejects` / `point_or_upper_rejects` | C2+ | 把 §3.3 与 §5.2 的冲突显式化 |
| `anchor.non_inferiority.point_estimate_pp` | [-100,100] | C2+ | |
| `anchor.non_inferiority.upper_bound_pp` | [-100,100] | C2+ | |
| `anchor.non_inferiority.lower_bound_pp` | [-100,100] | optional | 等效措辞才需要 |
| `anchor.non_inferiority.regression_events` | 整数 ≥0 | C2+ exact 方法 | 零事件上界的 k |
| `defeaters[].defeater_id` | 非空、唯一 | 元素内 always | |
| `defeaters[].kind` | `rebut`/`undercut`/`undermine` | 元素内 always | |
| `defeaters[].target_ref` | RFC 6901 pointer，可解析 | 元素内 always | 不能指向外部证据 |
| `defeaters[].declared_status` | `active`/`defeated`/`unresolved` | 元素内 always | 改名，明确是作者声明 |
| `defeaters[].target_kind` | `premise`/`conclusion`/`rule` | optional | 由 kind 派生，出现时须一致 |
| `defeaters[].trigger` | 非空字符串 | optional | v0.1 自由文本 |
| `defeaters[].evidence_refs` | 字符串数组 | optional | 缺省 [] |
| `defeaters[].resolution` | `gather_evidence`/`none` | optional | `cap_grade`/`reject_claim` 降为意图 + warning |

### 2.6 ApprovalGrant 投影

| 字段 | 类型/约束 | required | 说明 |
|---|---|---|---|
| `approval_grant.grant_ref.grant_id` | 非空 | d1 | 与 canonical Grant 同一实例 |
| `approval_grant.grant_ref.grant_digest` | sha256 | d1 | 绑定 exact Grant |
| `approval_grant.grant_ref.grant_version` | `grant-v1`/`grant-v2` | d1 | M2a vs M2x |
| `approval_grant.linkage` | `dereferenced`/`self_attested`/`legacy_shape_only` | d1 | C2+ 需 dereferenced |
| `approval_grant.owner` | 非空 | d1 | principal 的人读别名 |
| `approval_grant.scope` | 非空 | d1 | 防 scope 扩张 |
| `approval_grant.max_uses` | 1（v0.1 d1） | d1 | >1 需 allow_session + rule_digest |
| `approval_grant.expires_at` | 日期 ≥ measured_at | d1 | |
| `approval_grant.rollback_ref` | 非空 | d1 | 可解析到 rollback plan |
| `approval_grant.approval_mode` | `one_shot`/`allow_session`/`policy_amendment`/`standing_policy` | optional，默认 one_shot | 只有 one_shot 满足 d1 |

**canonical Grant（M2x GrantV2）字段。** `grant_id`、`grant_version`、`principal{kind,id,auth_method}`、`action`、`action_digest`、`plan_hash`、`scope`、`not_before`、`expires_at`、`max_uses`、`policy_version`、`isolation_profile_digest`、`nonce`、`signature{mode,key_id,value}`、`decision_digest`、`revocation_epoch`、`asset_revision_digest`、`tool_descriptor_digest`、`capability_set_hash`。M3 的 `expiry`/`policy`/`isolation_profile`/`revision`/`tool` 分别是 `expires_at`/`policy_version`/`isolation_profile_digest`/`asset_revision_digest`/`tool_descriptor_digest` 的别名；不另建第三套对象。

### 2.7 plan_ref 与 radius 表

| 字段 | 类型/约束 | required | 说明 |
|---|---|---|---|
| `plan_ref.schema_version` | `res1-plan-2` | C2+ | |
| `plan_ref.request_schema` | `res1-plan-request-2` 或 legacy `-1` | C2+ | |
| `plan_ref.request` | 规范化 PlanRequest | C2+ | 必须能重算 digest |
| `plan_ref.request_digest` | sha256 | C2+ | 与 `res1-plan-2` 输出一致 |
| `plan_ref.canon_version` | `res1-plan-canon-1` | C2+ | digest 域分隔 |
| `plan_ref.ceiling` | `{max_claim_grade,claim_scope,sealed_blocks_c3}` | C2+ | 必须等于重算值 |
| `plan_ref.anchor_split_refs` | 非空 split_id 数组 | C2+ | 与 anchor.split_refs 对齐 |
| `plan_ref.prereg_ref` | 非空 | C2+ | 解析到含同 margin/alpha 的 PAP |

`radius_verification_floor-1` 是版本化数据表，不是函数：行 `R0`-`R3`，列沿用 `verification_budget` 的九类字段；每个单元格取 `not_required`、`min(value,unit)` 或 `derived(anchor_n=required_n_for_zero_event(margin,alpha))`。表必须带 `Version`、`Status`、`owner_signature_ref` 与 change log；未签单元格记 `unspecified` 并 fail-closed 到 `insufficient`，不能默认 0。

## 3. Legacy 迁移

| 旧表示 | canonical | 动作 | 版本影响 |
|---|---|---|---|
| `profile="res1-draft"` | `standard="res1-draft"` + `status="proposed"` | 自动映射；`profile` 必须补 lite/full/external | MINOR（旧字段语义变化） |
| `evidence_grade.claim_grade` | 顶层 `declared_grade` | 自动读取；嵌套对象废弃 | MINOR |
| `evidence_grade.evidence_level` | 顶层 `evidence_level` | 自动读取 | MINOR |
| `scope.expires_at` | 顶层 `expires_at` | 自动读取；scope 不再存副本 | PATCH/MINOR |
| `budget.design_match=true/false` | `matched`/`unmatched` | 自动映射 | MINOR |
| `budget.design_match` 缺失 | `not_checked` | 不默认 matched | PATCH |
| `budget.usage_match="known"` | `checked_unclassified` | **不得**自动映射 `within_tolerance` | MINOR |
| `budget.usage_match="within_tolerance"/"outside_tolerance"` | 同名枚举 | 原样保留 | MINOR |
| `budget.usage_match="unknown"` | `unknown` | 原样保留 → UNSCORED | PATCH |
| `verification_units` 非空 | typed error `E_VERIFICATION_UNITS_DEPRECATED` | 要求改每项 `Quantity` | MAJOR |
| `sealed_access_minutes` | `sealed_access_hours` | minutes/60，unit=hours | MINOR |
| `cached_tokens` 单字段 | `cache_read_tokens` + `cache_write_tokens` | 不能静默拆；旧值记 `cost_status=unaccounted` | MINOR |
| `role="anchor"` | `role=sealed/confirmation` + `execution_role=anchor` | 一次性 MAJOR；legacy reader 接受别名 | MAJOR |
| `anchor_frozen=true` | `freeze_state=frozen` + `freeze_receipt` | 旧布尔不足以 C2；缺 receipt → insufficient | MAJOR |
| `anchor_regressions[]` | `anchor.non_inferiority.regression_events` + margin/rule | 旧列表不能直接当统计 | MAJOR |
| `approval_grant` 五字段 | 投影 + `grant_ref`/`linkage` | 旧对象 → `legacy_shape_only`；C2+ 需 dereferenced | MINOR/MAJOR |
| `defeaters[].status` | `declared_status` | 自动读取；手填不再被当 computed | MINOR |
| `defeaters[].resolution=cap_grade/reject_claim` | 记录意图 + warning | 不改变 grade | PATCH |
| 无 `plan_ref` 且声明 C2+ | `insufficient` | 不拒绝整份 claim | MINOR |
| 旧 `res1-check-1` 报告缺 `lineage` | serde 默认 | 可反序列化；`checks_run[]` 建议新增 | MINOR |

**版本规则。** MAJOR = 新增必填字段、枚举增删/改名、默认值变更、规范化或 `request_digest` 变更、cap 算术变更、把可选改必填；MINOR = 新增带确定性默认值的可选输入字段且旧 claim digest 稳定；PATCH = 文档/描述澄清、error code 文本。`role=anchor` 迁移、budget 枚举重算、`verification_units` 废弃属 MAJOR；`plan_ref`、`anchor.non_inferiority`、`contamination` 块属 MINOR 但只能在 S1 schema 冻结后生效。

## 4. Golden vector 计划

### 4.1 Negative（15）

实际落地的 `tests/res1_golden.rs` 为 **17 negative / 11 boundary / 15 positive**（40 条基线 + 3 条补覆盖：anchor `selection_eligible=true`、`re_assessment` 空 evidence、`execution_role=anchor` 落在 gate 应被忽略）。下面仍按原计划 15/10/15 列，实际计数以 golden 文件为准。

1. `profile=res1-draft` → 必须改用 `standard=res1-draft` + `status=proposed`，否则 `E_PROFILE_ENUM`。
2. `budget.design` 与 `actual_usage` 都存在但 `design_match` 自报 `matched` → `E_BUDGET_MATCH_DISAGREES`。
3. `budget.usage_match=known` → 只允许 `checked_unclassified`，C2 记 insufficient。
4. C2 缺 `budget.verification_budget` → `insufficient`，不得 `valid=true` 当 C2。
5. `verification_budget.provided` 低于 `required_minimum` → `VerificationBudgetExceeded` / decision reject。
6. `anchor.measured_n < min_anchor_n` → cap C1。
7. `anchor.same_code_count > 0` → cap C1 + `mechanism_only`。
8. `anchor.freeze_state=declared` 却声明 C2 → cap C1。
9. `anchor.non_inferiority.upper_bound_pp > margin_pp` 且 `rule=point_or_upper_rejects` → REJECT。
10. `contamination.status=confirmed` → REJECT 主端点。
11. `contamination.status=no_evidence_detected` 但没有 detection probe 的 known-positive/negative → 按 unknown，cap C1。
12. `judge.advisory_only=false` → `JudgeAuthorityViolation` / REJECT。
13. judge calibration 用 agreement 填 `far/frr` → `E_JUDGE_METRIC_MISMATCH`。
14. `approval_grant.max_uses>1` 且 `approval_mode=one_shot` → `UnsupportedChangeClass`。
15. `plan_ref.request_digest` 与 `request` 重算不一致 → `E_PLAN_DIGEST_MISMATCH`。

### 4.2 Boundary（10）

1. `anchor.measured_n == min_anchor_n` 且零事件上界恰好等于 margin → 按 `rule` 判 pass/insufficient，不自动 REJECT。
2. `usage_match=outside_tolerance` 且 `deviations[]` 非空 → 不直接改 grade，进入成本非劣门禁。
3. detection probe known-positive 全命中、sensitivity 恰好 0 → `no_evidence_detected` 不成立。
4. `sealed_enforcement=partial` 且 C2 sealed anchor 有 owner 例外 → 可 C2 但不得 C3。
5. `role=anchor` legacy 别名 + `execution_role` 缺省 → 迁移后 digest 与 canonical 形态一致。
6. `generation=0` 且 `parent_claim_id=null` → 与缺省同 digest。
7. `defeaters=[]` 与缺省 → 同 digest。
8. `expires_at == measured_at` → 合法（不早于）。
9. `budget.usage_match=unknown` 但 `design_match=matched` → UNSCORED 优先。
10. `plan_ref.ceiling.max_claim_grade=C3` 但 checker 重算为 C2 → `E_PLAN_CEILING_MISMATCH`。

### 4.3 Positive（15）

1. Lite C1，最小字段齐全，VQ=`UNMEASURED`/VI1。
2. Full C2，design/actual 匹配，anchor measured/frozen、VI2a、VQ ADMITTED。
3. C3，transfer split 与 gate/anchor disjoint，sealed_enforcement=verified。
4. d1 improvement 带 canonical Grant 投影，max_uses=1，rollback_ref 可解析。
5. diagnostic D1，带 anchor split 与 D 路径 gate。
6. 旧 `res1-check-1` 报告（无 lineage）反序列化为默认值。
7. 旧 v1 claim（无新字段）digest 保持不变。
8. `no_evidence_detected` 带 detection probe 的 known-positive/negative 与预注册阈值。
9. judge advisory-only + 独立 gold set + FAR/FRR/kappa + thresholds_frozen_at。
10. `usage_match=within_tolerance` 且 price_basis/price_id/date 一致。
11. `anchor.measured_n=29`、margin=10pp、TOST 上界 ≤ margin，C2 非劣措辞。
12. C2 sealed anchor 带 access log/allowlist digest、self_attested=false。
13. `defeaters` 三条，kind/target_ref 合法，declared_status 计数正确。
14. `re_grade` C3→C2 合法，`re_assessment` 带 evidence_refs。
15. `plan_ref` 的 request/ceiling 与 `res1-plan-2` 输出一致，anchor_split_refs 与 splits 对齐。

## 5. 仍然存在的冲突

- **budget 四套写法**：§8.1 字符串、§3.3 bool、§3.7 matched、checker bool/known-unknown；本包建议 §8.1 扩展为 canonical，但 owner 未签。
- **profile 两套值域**：§10.2 `res1-draft` vs §11.3 Lite/Full/External；本包建议 `profile` 只留三层，draft 移到 `standard`/`status`。
- **§3.7 示例**：至少 10 处不合规（含缺顶层 `expires_at`），不能作为 fixture；S1 必须重写。
- **defeaters**：检查器已实现，设计 §3.1/§3.2/§9.1/§9.2 没有家；本包建议 optional + structural-only。
- **anchor**：§3.3 anchor 行与 §5.8 的回归规则没有字段；本包建议 split 级证据 + claim 级 non_inferiority。
- **verification_budget**：§3.3/§8.1 要求但 checker 没有；本包建议独立对象 + coverage + plan_ref。
- **G_min**：§7.4 `G_min>=3` vs P0 `G_min=4`；本包不裁决，owner 二选一。
- **Grant**：RES-1/M3/M2x 字段不互操作；本包建议 canonical = M2x GrantV2，M3 用别名，claim 只存投影。
- **状态句漂移**：根 README 的测试计数仍是旧值（README 写 966，2026-11-15 实测 workspace 988、包内 827），本节不再声称它已修正；设计 §3.7 与检查器笔记的旧计数已在本轮同步。`checks_run[]`/`canon_version` 仍未进报告。

## 6. 推荐下一步

一，owner 先签 1.2 的十项选择，至少签 profile/status、budget canonical、defeater v0.1、anchor min_n/margin、verification_budget 默认、Grant 归属。

二，按本包写唯一一份 JSON Schema 2020-12（`packages/orsi-eval-demo/schemas/res1-claim-1.schema.json`），序关系/时间关系/derived match 留在 checker；§3.7 示例改成能通过 schema+checker 的 fixture。

三，先落 43 条 golden vector（40 基线 + 3 补覆盖，实际 17 负例 / 11 边界 / 15 正例），再落 24 条 profile 与 74 条 re-grade 转移；每条断言 `valid` 与稳定 `error_code`，不只断言 status。

四，S2 按 anchor → contamination → judge → verification_budget 的顺序进 `cap_findings`；阈值全部作为预注册输入，缺字段记 `insufficient`，不写死 5/10/29/59 或 1.2×。

五，S3/S4/S6 在 S1/S2 之后；S5 已完成单 claim 身份检查，跨 claim 链/环检测仍是 gap。

## 7. 来源、核验与覆盖

- 六条线的 findings/field_proposals 均带 `source_path:line` 与逐字 quote；核验统计 51 confirmed、9 partially_confirmed、0 refuted。
- 9 条 partial 的重点：anchor 回归字段「无统计」成立但具体行号不完整；§3.7 不合规至少 10 处而非 9；`false→REJECT` 需限定为「judge 产生 verdict 或抬高 grade」；`partial 不能 C3` 的依据在另一份证据报告；M3 Grant 字段映射是别名而非完全等价。
- 参考项目只用于结构先例，不用于数值：RSIHub sealed anchor/archive、Life-Harness TRAIN/TEST、EvoAgentBench disjoint split、RSIGym 恒真审计、Harness² rubric 下载、ReviewBench agreement、Jev Wilson、ModularRSI reserve/settle、RRSI cost rule、DSH/Codex/Claude Code/Agno 的 approval/sandbox。
- 没有运行参考项目代码；没有修改仓库；没有 owner 签署。所有 canonical 字段在签署前都只是 `D`。

## 8. 实施状态（2026-11-15）

本节只登记落盘状态，不改变 §1.2 的签署结论：十项选择仍全部未签。

**路径统一。** schema 落点统一为 `packages/orsi-eval-demo/schemas/`（复数，`schemas/` 不是 `schema/`），文件是 [res1-claim-1.schema.json](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)；本包 §6 二已按该路径改写。正例 fixture 是 [res1_claim_v0.json](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_v0.json)，结构断言在 `packages/orsi-eval-demo/tests/res1_schema.rs`。

**各决策的当前处置。** profile/standard、budget canonical、§3.7 fixture、anchor rule 与 G_min 的处置以 [RES-1 claim 标准收口](2026-11-15-res1-claim-schema-consolidation.md) §1 为准：`profile` 保持三层、draft 移到 `standard=res1-draft` + `status=proposed`；budget canonical 是 `design` + `actual_usage` 两段与五值 `usage_match`；anchor rule 两值等权、不选边；`G_min` 只写成 `pending_owner` 输入。这些仍是 `D` 级建议，owner 未签前不得当现行标准。

**schema 只覆盖 active 根。** schema 的根是 `--res1-check` 今天接受的形状（`budget.design_match: boolean` + `usage_match ∈ {known, unknown}`），可选字段的显式 JSON null 与缺省同义；canonical 目标放在不被根引用的 `$defs/canonical_claim`。因此 `valid=true` 只覆盖 active 根的结构自洽，不覆盖 canonical 字段：`design`/`actual_usage`、五值 `usage_match`、`declared_status`、`anchor`/`plan_ref`/`verification_budget`/`contamination` 的强制条件都还没进 checker。切换根是 owner 签署后的另一次 MINOR/MAJOR 变更。

**2026-11-15 复审后的落盘状态。** canonical target 已补齐 active 根的全部 envelope 字段与同族条件规则（family/grade、d1 Grant、re_grade/re_assessment 互斥），并为 C2+ 增加 `budget.design`/`budget.actual_usage` 必填；`canonical_defeater` 同时接受 `declared_status` 与 legacy `status`。`budget_active` 与 `canonical_budget` 共用 `normalization_basis`/`normalization_reference`/`verification_coverage`/`design_match_exception`/`price_basis` 五个 `$defs`。`contamination` 增加 `provenance_digest`（`pending_s2`），`verification_budget` 增加 deprecated 别名 `sealed_access_minutes`。checker 对 d1 的 Grant 追加 `approval_mode` 规则：缺省或 `one_shot` 才满足 d1，其它值是 `E_D1_APPROVAL_MODE` 并同样封 `change.approval_grant` 的 REJECT cap。测试面为 workspace 988、包内 827，其中 `tests/res1_check.rs` 116、`tests/res1_schema.rs` 21、`tests/res1_golden.rs` 7。这些仍是结构与实现状态，不改变 §1.2 的签署结论。

## 相关

- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 P0 协议](2026-11-13-res1-p0-protocol.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [ORSI 参考项目深挖](2026-11-14-reference-projects-deep-dive.md)
- [RES-1 剩余决策证据](2026-11-13-res1-open-decisions-evidence.md)
- [res1-check 检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [评测器 README（`--res1-check`/`--res1-plan`）](../../packages/orsi-eval-demo/README.md)