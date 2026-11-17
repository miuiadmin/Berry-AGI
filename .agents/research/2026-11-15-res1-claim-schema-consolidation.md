# RES-1 claim 标准收口：`res1-claim-1` 字段契约、fixture 与 d1 Grant cap

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：把 RES-1 claim 标准中仍互相矛盾的 profile、budget、verification_units、§3.7 示例、anchor 规则、G_min 与 contamination/judge/plan_ref/Grant/defeaters 收敛成一张「现状 → canonical → 是否 owner 待签」表，给出 `res1-claim-1` 的可执行字段契约、能同时通过 schema 与 `--res1-check` 的 C1 fixture，以及把 d1 缺 Grant 封到 REJECT 的最小修复；所有 canonical 选择仍是 `D` 级建议，owner 未签前不得当现行标准。

## 0. 问题、方法与边界

### 0.1 问题

到 2026-11-15，RES-1 claim 标准仍没有单一事实源：同一件事在散文、字段表、cap 矩阵、示例与检查器里有四到五种写法，任何一份下游实现只要照着其中一处写就会与另外三处冲突。

具体冲突是：profile 有「三层」与 `res1-draft` 两套值域；budget 有 §8.1 字符串枚举、§3.3 布尔、§3.7 `matched`、checker `bool` + `known`/`unknown` 四套，§10.5 还残留第五套旧写法；`verification_units` 缺 tokens、cached 未拆读写、价格溯源无家；§3.7 示例与 checker 有六处硬冲突；anchor 回归在 §3.3 无条件 REJECT、在 §5.2 只到 C1；`G_min` 在 §7.4 写 ≥3、在 P0 写 4；d1 缺 Grant 在设计里是 REJECT、在 checker 里只有 error。

### 0.2 方法与核验

本轮三路只读审查并行：标准一致性（design §3/§8.1/§10.2/§11.1/§11.3 与两份决策包）、checker 实际面（`res1_check.rs` 的解析器、`cap_findings`、`check_value` 与两份测试）、JSON Schema 2020-12 契约（`$id`、`unevaluatedProperties`、`$defs`、pattern 锚定）。

三方结论在十个点上收敛，本文按收敛结果写成一份决策输入；分歧只在「schema 根是 active 形状还是 canonical 形状」，本文选择「单文件两层」并给出理由（见 §2.1）。

本轮的代码事实用既有 debug 二进制在 `/tmp` 输入上复核过四条：最小 C1 claim 得 `valid=true`、`effective_grade=C1`、`caps` 仅 `profile→C3`；`profile=res1-draft` 在解析期就是 typed error；向 `budget` 加入 `design`/`actual_usage`/`verification_budget` 等键不改变 `request_digest`；d1 缺 `approval_grant` 时 `valid=false` 但 `effective_grade` 仍是声明值。没有运行参考项目代码，没有改仓库文件。

### 0.3 边界

本文只做标准收口，不替 owner 签署，也不把 schema 写成已生效标准：所有 canonical 字段、枚举与迁移都是 `D` 级建议，owner 签署前只能当评审对象。

本文不写 schema 文件、不改代码、不改其它文档；实施项列在 §7，由后续批次执行。

## 1. 冲突表与 canonical 选择

### 1.1 总表

| 项 | 现状 | canonical | owner 待签 | 迁移级别 |
|---|---|---|---|---|
| profile | §10.2 要求 `res1-draft`；§11.3 与 checker 只有三层 | `profile ∈ {lite, full, external}`；draft 由 `standard=res1-draft` + `status=proposed` 表达 | 是（R1-13/R1-16） | MINOR |
| budget | 四套并存，另有 §10.5 的第五套旧写法 | 一个对象：`design` + `actual_usage` 为数值真源，`design_match`/`usage_match` 由 checker 重算 | 是（MAJOR） | MAJOR |
| verification_units | 缺 tokens、cached 未拆、价格无溯源 | 逐项 `Quantity`，10 列 + `required_minimum` + `status`；`verification_units` 降为空对象 deprecated | 是（R1-15） | MAJOR |
| §3.7 示例 | 嵌套 grade、有 `jvr`、budget 字符串、缺顶层字段 | 扁平 `declared_grade`/`evidence_level`，`jvr` 标 diagnostic_only，budget 按 active 形状 | 是（grade 迁移） | MINOR |
| anchor rule | §3.3 无条件 REJECT vs §5.2 只到 C1 | schema 保留双值 `rule`，结论写成条件式，不选边 | 是（R1-3 / T-03） | 不迁移 |
| G_min | §7.4 写 ≥3，P0 写 4 | 预注册输入 `horizon.g_min`，无默认值，状态 `pending_owner`，只登记两个候选 | 是（R1-10） | 不改语义 |
| contamination/judge | 有字段表，无实现 | 最小必填形状进 schema，cap 与阈值不进 v0.1 | 是（R1-7/R1-8） | MINOR |
| plan_ref | C2+ 需要，但无 M2 对象 | C2+ 必填内联 request；无 M2 落点，记 `pending_m2` | 是 | MINOR |
| Grant | M3 五字段 vs M2x GrantV2 | canonical = M2x GrantV2；claim 只存投影，M3 字段是别名 | 是 | MINOR/MAJOR |
| defeaters | 设计稿无家，checker 已实现 8 字段 | v0.1 optional structural-only；最小 4 字段，`status` 改名 `declared_status` | 是 | MINOR |
| d1 无 Grant | 设计 REJECT，checker 只发 error | 让 checker 追加 REJECT cap（§4） | 否（按设计落地） | PATCH |

### 1.2 profile 与 standard

现状：design §10.2 要求声明按 RES-1 评估的报告标 `profile=res1-draft`，而 §11.3 的三层矩阵与 checker 的 `Profile::parse` 都只有 `lite`/`full`/`external`；`profile=res1-draft` 在解析期直接是 typed error，不产生报告。

canonical：`profile` 只表示采用层级与 grade cap，值域保持三层；新增 envelope 字段 `standard ∈ {res0, res1-draft, res1-0.1}`，缺省 `res0`，承载「按哪版标准评估」；draft 姿态由 `status=proposed` 承担。`res1-draft` 不归 profile、不归 family、也不作 `status` 的枚举值。

`standard` 与 `status` 都是 schema-only 字段：checker 不读、不进 `request_digest`，所以旧 claim 的 digest 与 grade 都不变。owner 签署前，`standard` 缺省 `res0` 保证「没声明的旧 claim 仍按 RES-0 读」。

### 1.3 budget

现状：五套写法并存——§8.1 用 `matched`/`unmatched` 与三值 `usage_match`；§3.3 的 cap 行写成 `design match=false` 布尔；§3.7 示例写 `matched`/`within_tolerance`；checker 用必填 `design_match: bool` 与 `usage_match: known|unknown`；§10.5 左列还留着已废弃的 `budget_matched=true`/`match_status=matched`。

canonical：一个对象，`budget{ budget_id, budget_digest, design, actual_usage, design_match, usage_match, deviations[], normalization_basis, normalization_reference, verification_budget_id, verification_budget_digest, verification_budget, verification_coverage, design_match_exception }`。`design` 与 `actual_usage` 是数值真源，C2+ 必填；`design_match ∈ {matched, unmatched, not_checked}`、`usage_match ∈ {within_tolerance, outside_tolerance, unknown, not_checked, checked_unclassified}` 均必填，由 checker 从两段数值重算，自报值与重算不一致报 `E_BUDGET_MATCH_DISAGREES`；`deviations[]` 在 `unmatched`/`outside_tolerance` 时必填。

兼容映射固定为：checker 的 `true`/`false` → `matched`/`unmatched`，字段缺失 → `not_checked`（因此该字段在 canonical 下必须改为可选）；`usage_match=known` 只能映射 `checked_unclassified`，绝不自动升 `within_tolerance`；`unknown` → `unknown`（仍 UNSCORED）；`within_tolerance`/`outside_tolerance` 是新 canonical 值，checker 要先改解析器才接受。`budget_matched`/`match_status` 明确标为 legacy，不再出现在任何新写法里。

active 根 schema 不能同时表达 bool 与枚举，所以 v0 根保留 checker 今天接受的 `design_match: boolean` + `usage_match: known|unknown`，canonical 对象放进不被根引用的 `$defs/canonical_claim`（见 §2.1）。

### 1.4 verification_units 与价格

现状：§8.1 的 `verification_units` 只给 `runs`/`hours`/`USD`/`count` 四值，列表缺 `verification_tokens`；`actual_usage` 只有一个 `cached_tokens`；`price_version` 只有版本号，没有 id、basis 与观测时间；`required_minimum`/`provided` 只活在散文里。

canonical：`verification_budget` 的每一列都是 `Quantity{value, unit, status}`，列集合 10 项——`independent_verifier_count`、`anchor_coverage`、`executable_test_coverage{covered,total,count}`、`contamination_probe_count`、`adversarial_suite_runs`、`judge_calibration_runs`、`sealed_access_hours`、`human_review_hours`、`verification_tokens`、`verification_usd_micros`，外加 `required_minimum` 与 `status ∈ {sufficient, below_required, unresolved}`；单位集合 `{count, runs, hours, tokens, USD_micros}`。`sealed_access_minutes` 改名 `sealed_access_hours`。

`actual_usage` 的 `cached_tokens` 必须拆成 `cache_read_tokens` + `cache_write_tokens`；旧单字段不能静默拆分，记 `cost_status=unaccounted`。新增 `price_basis{price_id, price_version, basis, observed_at}`，此前它只在 S1 的 golden vector 出现过，字段表漏了，是本轮第六处预算漂移。

v0.1 只进 schema、不强制校验的列：`verification_tokens`、`verification_usd_micros`、`price_basis`、`adversarial_suite_runs`、`judge_calibration_runs`、`executable_test_coverage`、`human_review_hours`、`sealed_access_hours`——当前没有运行时美元/人工执行器，写死会造出「已强制」的假象。待 `verification_budget` 进 `cap_findings` 时，第一批可机械检查的只有 `independent_verifier_count` 与派生 `anchor_coverage`。

`verification_units` 保留字段名不删除，降级为空对象：非空即 `E_VERIFICATION_UNITS_DEPRECATED`。

### 1.5 §3.7 示例与 checker

现状：示例与 `--res1-check` 有六处硬冲突。一，示例用嵌套 `evidence_grade{claim_grade,evidence_level}`，checker 读顶层 `declared_grade`/`evidence_level`。二，示例的 `verifier.jvr` 在 checker 里出现 0 次。三，示例的 `budget.design_match` 是字符串 `matched`、`usage_match` 是 `within_tolerance`，checker 要 bool 且只认 `known`/`unknown`。四，示例缺顶层 `profile`、`declared_grade`、`evidence_level`、`measured_at`，`expires_at` 塞在 `scope` 内。五，§3.2 的 `verifier` 必填表列了 JVR 与 `calibration_id`，却漏了 checker 必填的 `vi_level`。六，示例 split 用 `family_disjoint`/`repo_overlap_count`，canonical 是 `disjoint_from[]`。

canonical fixture 的顶层字段是：`schema_version, claim_id, claim_family, profile, standard, status, declared_grade, evidence_level, measured_at, expires_at, change, population, context, metric, horizon, splits, budget, verifier, contamination, anchor, scope, defeaters?, plan_ref?, supersedes?`，其中 `?` 为可选。`standard`/`status`/`population`/`context`/`metric`/`horizon`/`scope`/`contamination`/`plan_ref` 是 schema-only，checker 忽略。

### 1.6 anchor rule

现状：§3.3 的 cap 行把「点估计或上界越过预注册非劣 margin」无条件映射为 REJECT；§5.2 对同一 0/5 + 10pp 情形只判 C2 不成立、最高 C1/direction-only；S2 T-03 指出 point≤δ<upper 不应归 REJECT。

canonical：schema 同时保留 `rule ∈ {point_only_rejects, point_or_upper_rejects}` 与 `method ∈ {tost, exact_zero_event_upper}`，两值等权、无 default、无 deprecated；文档把结论写成条件式而不是选边：`REJECT iff (rule=point_only_rejects ∧ point>margin) ∨ (rule=point_or_upper_rejects ∧ upper>margin)`；`point≤margin<upper` 在 T-03 建议下归 `C1/insufficient`（非 REJECT），并标 owner 待签。

这样写法与 checker 现有行为一致：`point>margin` 两种 rule 都 REJECT，`point<=margin` 且 `upper>margin` 时才按 rule 分叉。§3.3 line 251 那句无条件 REJECT 必须改成引用 `rule` 的条件式，否则 0/5+10pp 在 `point_or_upper_rejects` 下会机械 REJECT；这处改动涉及 §3.3/§5.2，不在本批允许段落内，登记为 §6 的待签收口。

### 1.7 G_min

现状：§7.4 写 `G_min`（建议 ≥3，待签），P0 的 EXP-05 写 `G_min=4` 并给出「3 只能拟合一条斜率、不足以检验加速度」的理由；同一份仓库里两个数都像设计规则。

canonical：本轮不统一，保留为 owner 决策 R1-10，因为它是 C4 门槛值且 C4 当前 closed，改动属于签署范畴。文档写法改为：`G_min` 是 `horizon.g_min`（或 `c4.g_min`）预注册输入，无默认值，状态 `pending_owner`；§7.4 与 P0 只登记两个候选并写出理由——3 是「拟合一条斜率的最小代数」，4 是「能检验加速度」——并明写「任一未签值都不得当作现行阈值」。

### 1.8 contamination、judge、plan_ref、Grant 与 defeaters

`contamination`：C1+ 必填 `{status, status_scope, provenance_classes[], probes[]}`，C2+ 追加 `provenance_digest`、`probes[].calibration`、`threshold_preregistered_at`；`probe_class`/`probe_type`/`contamination_type`/`result` 在 S2 阈值包给出值域前只能 `type: string` 加 `pending_s2`，禁止猜 enum。

`judge`：挂在 `verifier.judge`，不建顶层第二份；出现时必填 `{advisory_only=true, same_source}`，`calibration{gold_set, metrics, thresholds}` 可选。顶层 `judge` 会与 `verifier.judge` 形成双家，不采用。

`plan_ref`：C2+ 必填 `{schema_version, request_schema, request, request_digest, canon_version, ceiling, anchor_split_refs, prereg_ref}`；`request` 必须内联，只存路径则单文件 checker 无法重算 digest，C2+ 只能判 `insufficient`。`plan_ref` 没有 M2 对应对象，属 `pending_m2` 候选。

`Grant`：canonical 是 M2x GrantV2（M2a §7.2 + M2x §4.1），M3 §3 的五字段是别名，不另建第三套；claim 侧只存投影 `approval_grant{grant_ref{grant_id,grant_digest,grant_version}, linkage, owner, scope, max_uses=1, expires_at, rollback_ref, approval_mode}`，其中 `approval_mode` 默认 `one_shot`，只有 `one_shot` 满足 d1。

`defeaters`：v0.1 optional、structural-only；最小必填 `{defeater_id, kind, target_ref, declared_status}`，`target_kind` 由 `kind` 派生并可选，`trigger`/`evidence_refs`/`resolution` 可选，`status` 改名 `declared_status`，`cap_grade`/`reject_claim` 只作意图并给 warning；defeater 属 RES-1 envelope，不改 `effective_grade`。

字段状态归属：`budget.verification_budget`、`transfer_edges[]`、`recursion_degree` 为 `pending_m2`；`budget.budget_contract`、`impact_radius`、`contamination`、`judge`、`jvr`、`evidence_grade` 为 `m2_extension`；`plan_ref` 为 `pending_m2` 候选；`defeaters` 为 RES-1 envelope。

### 1.9 d1 Grant 的 cap 语义

现状：design §3.3 line 264 规定无 ApprovalGrant → `REJECT`；checker 对 d1 缺 Grant 只发 `E_D1_NO_APPROVAL_GRANT`（severity=error），不追加任何 cap，`effective_grade` 仍是声明值。

canonical：按设计落地——checker 除 error 外追加一条 `change.approval_grant` 的 `REJECT` cap，`effective_grade` 封到 `REJECT`；`valid` 仍由 findings 决定，所以该 claim 是 `valid=false` + `effective=REJECT`。这是实现缺口而不是语义选择，不需要 owner 新签；具体改动见 §4。

## 2. `res1-claim-1` 字段契约

### 2.1 分层：active 根与 canonical target

schema 文件 `packages/orsi-eval-demo/schemas/res1-claim-1.schema.json` 的**根**是今天 `--res1-check` 能接受的 active 形状：`required` 只放 checker 硬要求的字段，枚举钉住 checker 的解析器，`budget` 仍是 bool + `known`/`unknown`。canonical 目标形状放在 `$defs/canonical_claim`，不被根引用——`$defs` 本身不影响校验结果，因此它可被测试读取、被 owner 审阅，但不会让今天的 fixture 或旧 claim 失败。

owner 签署后把根切到 canonical 是一次独立的 schema MINOR/MAJOR 变更，不在本批。

### 2.2 顶层字段

| 字段 | 类型与约束 | 必填 | 枚举/pattern |
|---|---|---|---|
| `schema_version` | string | 是 | const `res1-claim-1` |
| `claim_id` | string | 是 | 非空，`\S` |
| `claim_family` | string | 是 | `improvement`/`diagnostic` |
| `profile` | string | 是 | `lite`/`full`/`external` |
| `declared_grade` | string | 是 | `REJECT`/`UNSCORED`/`C0`-`C4`/`D0`-`D2` |
| `evidence_level` | string | 是 | `mechanism_demo`/`real_public_harness_smoke`/`production` |
| `measured_at` | string | 是 | date pattern |
| `expires_at` | string | 是 | date pattern |
| `change` | object | 是 | 见 2.3 |
| `splits` | array | 是 | 见 2.4，不设 `minItems` |
| `budget` | object | 是 | 见 2.5 |
| `verifier` | object | 是 | 见 2.6 |
| `anchor` | object | 否 | 见 2.7 |
| `defeaters` | array | 否 | 见 2.8 |
| `re_grade` | object | 否 | 见 2.8 |
| `re_assessment` | object | 否 | 见 2.8 |
| `evidence_grade` | object | 否 | deprecated，仅兼容旧 claim；checker 不读 |
| `standard` | string | 否 | `res0`/`res1-draft`/`res1-0.1`，default `res0`，`pending_owner_signature` |
| `status` | string | 否 | `proposed`/`measured`/`adjudicated`/`active`/`stale`/`expired`/`superseded`/`revoked`，default `proposed`，`pending_owner_signature` |
| `supersedes` | string | 否 | 非空 claim_id |
| `population`/`context`/`metric`/`horizon`/`scope` | object | 否 | `pending_m2` |
| `contamination` | object | 否 | 见 2.9，`pending_s2` |
| `plan_ref` | object | 否 | 见 2.9，`pending_s2` |
| `x-orsi-*` | 任意 | 否 | 唯一合法扩展前缀 |

`declared_grade` 与 `claim_family` 用 `if/then` 绑定：`improvement` 不含 `D0`-`D2`，`diagnostic` 不含 `C0`-`C4`；`REJECT`/`UNSCORED` 两族都可。这与 checker 的 `E_GRADE_FAMILY` 同构，但 schema 只做结构层，checker 保留稳定错误码与路径。

design §3.1 的 envelope 还列了 `prereg_id`、`evidence_refs[]`、`caveats[]`：三者在 schema 里保留为可选（string / 字符串数组 / 字符串数组），都是 schema-only，checker 不读也不进 digest。

### 2.3 `change`

必填：`case_id`（非空）、`baseline_digest`、`candidate_digest`（非空）、`diff_scope`（非空字符串数组，`minItems: 1`）、`mutation_kind`（`single`/`bundle`）、`recursion_degree`（`d0`/`d1`/`d2`）、`impact_radius`（`R0`-`R3`）。

可选：`external_anchor`（bool，default false）、`generation`（integer 0..=1000000，default 0）、`parent_claim_id`（string 或 null）、`approval_grant`（对象，见 2.10）、`bundle_members`（数组，`pending_m2`）。

`baseline_digest` 与 `candidate_digest` 在根只用「非空字符串」，不用严格 `sha256:<64 hex>`：现有 golden 语料与示例使用 `sha256:baseline` 一类占位值，严格化会同时打掉 fixture 与旧 claim；严格 pattern 放进 canonical target 与 receipt/digest 类字段。

`candidate != baseline`、`parent != claim_id`、`generation=0` 不带父——前两条是跨字段关系，标准 JSON Schema 无法表达（没有 `$data`），留在 checker 并以 fixture 正例钉住；第三条可以表达。

### 2.4 `splits[]`

每项必填：`split_id`（非空）、`role`、`task_set_digest`（非空）。`role` 六值：`train`/`gate`/`anchor`/`transfer`/`confirmation`/`sealed`；`anchor` 作为 legacy 别名标 `deprecated: true`，canonical 形态是 `sealed`/`confirmation` + `execution_role=anchor`。

可选：`execution_role`（`anchor` 或 null）、`selection_eligible`（bool）、`feeds_mutation_feedback`（bool）、`measured_n`/`task_count`/`same_code_count`（integer ≥0）、`freeze_state`（`declared`/`frozen`）、`frozen_at`（date）、`freeze_receipt{kind,digest,recorded_at}`（前两者非空字符串）、`provenance_class`、`exposure_status`、`disjoint_from[{split_id,task_overlap_count,checked_digest}]`、`evaluation_points`（`baseline`/`candidate` 子集，`uniqueItems`）。`sealed`/`sealed_enforcement`/`sealed_*_digest`/`self_attested` 标 `pending_s2`。

`checked_digest` 是不透明非空字符串，不用严格 `sha256:<64 hex>`：manifest 把 frame 的声明值原样回显，不保证该形状；同一 `disjoint_from` 里只有 `task_overlap_count` 与 `checked_digest` 参与 overlap 判定。

`execution_role` 的语义限制（只有落在 `sealed`/`confirmation` 上才算 anchor）留在 checker：checker 对 `train`/`gate` 是忽略而不是报错，schema 用 `if/then` 收紧会把 checker 接受的值排除。

### 2.5 `budget`

根（active）：必填 `design_match`（boolean）、`usage_match`（`known`/`unknown`）；可选 `budget_id`、`budget_version`、`budget_digest`。

`$defs` 的 canonical 形状：`design`（对象）、`actual_usage`（数组，每臂 `input_tokens`/`output_tokens`/`cache_read_tokens`/`cache_write_tokens`/`tool_calls`/`wall_ms`/`usd_micros`/`usage_status`/`cost_status`）、`design_match`（`matched`/`unmatched`/`not_checked`）、`usage_match`（五值）、`deviations[]`、`normalization_basis`（`task_family_median`/`preregistered_unit`/`none`）、`normalization_reference`（`baseline_family_median`/`not_applicable`）、`verification_budget_id`、`verification_budget_digest`、`verification_budget`、`verification_coverage{required_minimum,provided,status}`、`design_match_exception`、`price_basis{price_id,price_version,basis,observed_at}`。

### 2.6 `verifier`

必填：`vq_status`（`ADMITTED`/`CONDITIONAL`/`UNMEASURED`/`REJECTED`）、`same_source`（boolean）、`vi_level`（`VI0`/`VI1`/`VI2a`/`VI2b`/`VI3`/`VI4`）。

可选：`verifier_id`、`jvr`（`pending_m2`，`diagnostic_only`）、`calibration_id`（string 或 null）、`visibility_receipt_digest`（`pending_s2`）、`judge{advisory_only, same_source, calibration{gold_set,metrics,thresholds}}`（`pending_s2`）。

`vi_level` 是 C2/C3 独立等级的载体，checker 已必填；§3.2 的散文表必须补上它，否则 prose 无法解释 checker 的 cap 来源。

### 2.7 `anchor`

可选顶层对象。必填 `split_refs`（非空、去重字符串数组）与 `non_inferiority`。

`non_inferiority` 必填：`prereg{prereg_id,prereg_digest,frozen_at}`、`min_anchor_n`（integer ≥1）、`margin_pp`（number，开区间 0..100）、`method`（`tost`/`exact_zero_event_upper`）、`rule`（`point_only_rejects`/`point_or_upper_rejects`，两值等权 `oneOf`，无 default、无 deprecated）、`point_estimate_pp`、`upper_bound_pp`（各 [-100,100]）。

可选：`direction`（const `degradation_is_positive`，即缺省值）、`lower_bound_pp`（[-100,100]）、`regression_events`（integer ≥0，default 0）。

`lower <= point <= upper` 是写成 typed error 的跨字段关系，schema 只给数值范围；`split_refs` 到 splits 的解析、coverage 求和、freeze/exposure/provenance/disjoint 的阈值判定全部留在 checker。

### 2.8 `defeaters`、`re_grade`、`re_assessment`

`defeaters[]` 的 active 形状跟随 checker：必填 `defeater_id`、`kind`、`target_kind`、`target_ref`、`trigger`、`evidence_refs`、`resolution`、`status`；`kind` 取 `rebut`/`undercut`/`undermine`，`target_kind` 取 `premise`/`conclusion`/`rule` 并用 `if/then` 绑定 `kind`，`resolution` 取 `cap_grade`/`reject_claim`/`gather_evidence`/`none`，`status` 取 `active`/`defeated`/`unresolved` 并标 `deprecated`（canonical 名为 `declared_status`）。canonical target 只要求 `{defeater_id, kind, target_ref, declared_status}`，其余可选。

`re_grade` 必填 `from`/`to`/`rule_version`；`re_assessment` 必填 `trigger` 与 `evidence_refs`（`minItems: 1`）；两者互斥，用 `not: {required: [re_grade, re_assessment]}` 表达，checker 保留 `E_REGRADE_CONFLICT`。

### 2.9 pending 块

`contamination`：必填 `{status, status_scope, provenance_classes, probes[]}`；`status` 四值 `no_evidence_detected`/`suspected`/`confirmed`/`unknown`；`probe_*` 与 `result` 只写 `type: string` 加 `x-orsi-status: pending_s2`。

`verification_budget`：`verification_budget_id` 与 `status` 必填，10 列 `Quantity` 可选，`required_minimum` 对象，`verification_units` 用 `maxProperties: 0` + `deprecated: true`。

`plan_ref`：必填 8 字段，`schema_version` const `res1-plan-2`、`canon_version` const `res1-plan-canon-1`、`request` 为对象、`request_digest` 为 non-empty，`ceiling{max_claim_grade, claim_scope, sealed_blocks_c3}`。

### 2.10 `approval_grant`

必填 `owner`、`scope`、`rollback_ref`（非空字符串）、`max_uses`（integer ≥1；不要写成 `const: 1`——checker 只要求 >0，写死会把 checker 接受的值排除）、`expires_at`（date）。

可选 `grant_ref{grant_id, grant_digest, grant_version}`、`linkage`（`dereferenced`/`self_attested`/`legacy_shape_only`）、`approval_mode`（`one_shot`/`allow_session`/`policy_amendment`/`standing_policy`，default `one_shot`），三者都标 `pending_m2`。

### 2.11 条件必填

一，`generation >= 1` 时 `parent_claim_id` 必填且为非空字符串；`generation` 缺省或 0 时 `parent_claim_id` 只能是 null 或缺省。二，`claim_family=improvement` 时 `declared_grade` 不得为 D 链，反之亦然。三，`claim_family=improvement` 且 `change.recursion_degree=d1` 时 `change.approval_grant` 必填——这条与 checker 的 `E_D1_NO_APPROVAL_GRANT` 同向，但注意它会让「d1 缺 Grant」在 schema 层就 invalid，因此该负例只走 checker，不走 schema 正例断言。四，`re_grade` 与 `re_assessment` 互斥。五，C2+ 是否在 schema 里条件必填 `anchor`/`plan_ref`/`verification_budget`/`contamination` 尚未签，本批不做（见 §6）。

### 2.12 闭合与扩展

根与所有对象用 `unevaluatedProperties: false`（纯 `properties` 对象可用 `additionalProperties: false`）。理由是 checker 明确忽略未知字段、`normalize_claim` 也只复制已知键，拼写错误（如 `profil`）不会被 checker 发现，schema 闭合是唯一的 typo 闸门。

扩展逃生口只有 `patternProperties: {"^x-orsi-[a-z0-9-]+$": true}`。根有 `allOf`（family/grade、d1 grant、lineage、re_grade 互斥），此时不能用 `additionalProperties: false`——它只认同层 `properties`/`patternProperties`，会把 `if/then` 里声明的字段误判为额外字段。

`$comment` 只作维护者备注，不承载状态（2020-12 要求实现不得把它收集为 annotation、也不得展示给最终用户）；机器可读状态用 vendor 关键字 `x-orsi-status`，五值：`active_required`、`opt_in_s2`、`pending_m2`、`pending_owner_signature`、`deprecated_alias`。pending 字段绝不进根 `required` 或根 `allOf.then.required`。

`deprecated: true` 只是 annotation，不会让实例无效；它只用于「仍被接受、且有明确替代」的 legacy 表示：`evidence_grade`、`role=anchor`、`budget.design_match` 布尔、`budget.usage_match=known`、`verification_units`、`sealed_access_minutes`、`cached_tokens`、`defeaters[].status`、`scope.expires_at`、`approval_grant` 五字段旧形。

所有 `pattern` 必须自己写 `^...$`，ECMA-262 正则不隐式锚定；日期用 `^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$` 加 `format: date`，真实日历与 `expires_at >= measured_at` 留在 checker；`format` 在 2020-12 默认只是 annotation，词法强制来自 pattern。

### 2.13 `$id` 与文件位置

`$schema` 固定 `https://json-schema.org/draft/2020-12/schema`；`$id` 用绝对 HTTPS URI、不带 fragment，建议 `https://raw.githubusercontent.com/miuiadmin/ORSI/main/packages/orsi-eval-demo/schemas/res1-claim-1.schema.json`，与仓库 remote 一致；同一 `$id` 不得复用于不兼容契约，MAJOR 时换文件名 `res1-claim-2.schema.json`。

落点统一为 `packages/orsi-eval-demo/schemas/`（复数）：2026-11-14 决策包写的是 `schema/`（单数），与 workflow 及本批实施路径不一致，须同批修正文档。当前该目录不存在，实施时新建。

`title` 建议 `ORSI RES-1 claim envelope (res1-claim-1)`；`description` 必须写明「结构校验，不是证据认证，不是 owner 签署；cap、digest、日历与排序留在 `--res1-check`」。

## 3. fixture 与 checker 映射

### 3.1 C1 fixture 精确形态

文件 `packages/orsi-eval-demo/tests/fixtures/res1_claim_v0.json`，内容就是今天 checker 的最小合法 C1：

```json
{
  "schema_version": "res1-claim-1",
  "claim_id": "res1-c1-fixture-001",
  "claim_family": "improvement",
  "profile": "full",
  "declared_grade": "C1",
  "measured_at": "2026-11-01",
  "expires_at": "2027-11-01",
  "change": {
    "case_id": "case-c1-fixture-001",
    "baseline_digest": "sha256:baseline",
    "candidate_digest": "sha256:candidate",
    "diff_scope": ["skills/foo/SKILL.md"],
    "mutation_kind": "single",
    "recursion_degree": "d0",
    "impact_radius": "R1",
    "external_anchor": false
  },
  "splits": [
    {"split_id": "gate-1", "role": "gate", "task_set_digest": "sha256:gate-digest"}
  ],
  "budget": {"design_match": true, "usage_match": "known"},
  "verifier": {"vq_status": "ADMITTED", "same_source": false, "vi_level": "VI4"},
  "evidence_level": "production"
}
```

### 3.2 期望结果

`check_value` 必须返回 `valid=true`、`effective_grade=C1`、`findings=[]`、`caps` 只有一条 `profile → C3`（`full` 的 cap，非约束）。`defeater_summary` 全 0，`lineage.parent_resolved=false`。

C1 必须含 `role=gate` 的 split：缺 gate 是 cap 到 `UNSCORED`，不是 error，仍 `valid=true`；这就是为什么 fixture 需要显式 gate。

`profile` 选 `full` 而不是 `lite`：两者都得到 `effective=C1`，但 `full` 的 cap C3 是非约束项，与现有 golden base 一致；`lite` 会多一条真正的 C1 cap，改变 caps 断言。

### 3.3 checker 忽略、schema 可声明的字段

顶层 `standard`、`status`、`supersedes`、`evidence_grade`（嵌套，deprecated）、`scope`、`contamination`、`plan_ref`、`population`、`context`、`metric`、`horizon`；`budget` 里除 `design_match`/`usage_match` 以外的全部键；`verifier.judge`、`verifier.visibility_receipt_digest`、`verifier.jvr`；`splits[]` 的 `sealed*`、`self_attested`；`approval_grant.grant_ref`/`linkage`/`approval_mode`。

这些字段既不校验也不进 `request_digest`：实测向 `budget` 加入 `design`/`actual_usage`/`verification_budget`/`budget_id` 后 digest 完全相同。因此 fixture 可以带它们（只要 schema 声明），但不能依赖它们满足 checker；反过来，不能为了过 checker 删掉 schema 必填字段。

### 3.4 checker 仍要求、canonical 想改的字段

反向缺口有三处，必须在本批保持 checker 旧行为：`defeaters[]` 仍强制 `target_kind`/`trigger`/`evidence_refs`/`status` 四个字段（canonical 想改为可选并改名 `declared_status`）；`budget` 仍是 bool + `known`/`unknown`（canonical 是枚举）；`evidence_grade` 嵌套对象在 checker 里完全不被读取，只给嵌套 grade 会报 `/declared_grade` 缺失。

因此 schema 的 active 根必须钉住 checker 形状；canonical 改名与 optional 化放进 `$defs/canonical_claim`，等同一批改 checker 时再切根。

### 3.5 digest 稳定性

`request_digest` 来自规范化 claim，只保留 8 个已知顶层键加 `change`/`splits`/`budget`/`verifier`/`defeaters`/`re_grade`/`re_assessment`/`anchor` 的投影。所以新增 schema-only 字段、加删语义默认值、调换输入顺序都不改变 digest；只有非默认的 `generation`、`parent_claim_id`、split 可选性或 S2 anchor 证据才会改变它。

测试可以断言：fixture 的 digest 是 64 位 hex；加入 schema-only 字段后 digest 不变；把 `external_anchor` 显式写 false 与省略同 digest。

### 3.6 负例

- `profile=res1-draft`：checker 在解析期就是 typed error，退出 1，错误文本含 `/profile: unknown value`；schema 也不允许该值。这条同时钉住「draft 不是 profile」。
- 嵌套 `evidence_grade` 且缺顶层 `declared_grade`：checker 报 `/declared_grade` 类型错误；schema 因根 `required` 也 invalid。
- d1 缺 `approval_grant`：checker 报 `E_D1_NO_APPROVAL_GRANT` 且（修复后）`effective_grade=REJECT`；schema 因条件必填也 invalid。
- `budget.usage_match=within_tolerance`：checker 报 unknown value；schema active 根也不允许——只有 canonical target 允许。这条用于说明 canonical 值在根上不可用。

## 4. d1 Grant cap

### 4.1 现状

`check_value_with_path` 在 improvement 且 `recursion_degree=d1` 且无 `approval_grant` 时只 push 一条 error finding（`E_D1_NO_APPROVAL_GRANT`，path `/change/approval_grant`），不碰 caps；`effective_grade` 只由 `cap_findings` 的 caps 决定，所以声明 C2 的 d1 claim 实测是 `valid=false` + `effective_grade=C2`，与设计 §3.3 的 REJECT 不一致。

### 4.2 最小修复

在 `cap_findings` 的 improvement 分支、现有 `d1 && !external_anchor` 那段之后加一条：`recursion_degree=d1 && !approval_grant` 时 push `cap("change.approval_grant", "REJECT", ...)`。

不要在 `check_value_with_path` 里改 `effective_grade`：该函数不持有 caps；也不要复用 `change.recursion_degree` 作为 dimension——修好后同一维度会出现 C1 与 REJECT 两条，测试里的 `cap()` 取第一条，会读到 C1。

仓库里没有 `check_d1` 函数，d1 规则内联在 `check_value_with_path`（error 分支）与 `cap_findings`（C1/REJECT 分支），实现时不要新建函数。

### 4.3 测试断言

`tests/res1_check.rs::d1_without_approval_grant_is_rejected`（当前只断言 `valid=false` 与 error）追加 `cap("change.approval_grant") == Some("REJECT")` 与 `effective_grade == "REJECT"`。

`tests/res1_golden.rs` 的 `negative_recursion_d1_no_approval` 把 `effective` 从 `C1` 改为 `REJECT`，并在 `caps` 里加 `("change.approval_grant", "REJECT")`；现有的 `("change.recursion_degree", "C1")` 保留（该 vector 的 `external_anchor` 缺省 false，C1 cap 仍触发）。

加正向对照：d1 + 完整 grant + `external_anchor=true` 时 `effective=C2`、没有 `change.approval_grant` cap（现有 `d1_without_external_anchor_caps_c1` 的第二段已覆盖无 cap，补一条显式断言即可）。

加不受影响对照：d0 带 `approval_grant=null` 仍 `valid=true`（现有测试最后一段已覆盖）。

诊断 d1（`claim_family=diagnostic`）本来就走 `E_DIAGNOSTIC_D1`，不进入 improvement 分支，不需要为它加 cap；补一条断言确认它没有新增 REJECT cap。

### 4.4 不改的东西

`check_path`/`check_value`/`effective_grade` 的严重度全序都不改：`REJECT` 已是最严重项，`CapReport{cap:"REJECT"}` 的表达方式与 d2 一致（d2 是 `valid=true` + `REJECT`）。

d1 缺 Grant 的最终形态是 `valid=false` + `effective=REJECT`，比 d2 多一个 error；这与「结构缺失是 error、语义越界是 cap」的现有划分一致，不需要把 error 改成 cap。

## 5. 文档改动

### 5.1 design §3.7 最小 JSON 形态

把示例换成 fixture 的精简版：顶层补 `profile`、`declared_grade`、`evidence_level`、`measured_at`、`expires_at`（`expires_at` 从 `scope` 移到顶层）；`verifier` 补 `vi_level`，`jvr` 标 `diagnostic_only`（或写成「不在 v0.1」）；`budget` 改成 `design_match: true` + `usage_match: "known"`；split 用 `disjoint_from[]` 取代 `family_disjoint`/`repo_overlap_count`。

在示例前写明它指向 `packages/orsi-eval-demo/tests/fixtures/res1_claim_v0.json` 与 `packages/orsi-eval-demo/schemas/res1-claim-1.schema.json`，并写明 schema 校验结构、checker 校验 cap/digest/日历/排序。保留「示意、不是完整 schema」的免责声明，但改成「fixture 可通过 schema 与 checker」。

### 5.2 design §8.1 BudgetContract

`actual_usage` 把 `cached_tokens` 拆成 `cache_read_tokens` 与 `cache_write_tokens` 并注明旧值记 `cost_status=unaccounted`；补 `price_basis{price_id, price_version, basis, observed_at}`。

「验证预算对象」段把 `verification_units` 改成「空对象 deprecated」；列集合补 `verification_tokens`、`verification_usd_micros`，`sealed_access_minutes` 改 `sealed_access_hours`，并写明每项是 `Quantity{value,unit,status}`、单位集合五值。

补一句状态说明：本轮只进 schema，`verification_budget` 仍未进 `cap_findings`，`valid=true` 不表示验证预算已满足。

### 5.3 design §10.2 Schema 版本

把「声明按 RES-1 的报告必须标 `profile=res1-draft`」改成「必须标 `standard=res1-draft`（`profile` 仍填 `lite`/`full`/`external` 之一），`status=proposed`，grade 是 proposed，不产生现行 claim，也不能用于对外材料」。

同一节若还有 `profile=res1-draft` 的复述（§10.6 re-grade 段），一并改成 `standard=res1-draft`。

### 5.4 design §11.1 Owner 必须签署的决策

给决策表加一列「签署状态」，全部填「未签」；把 `G_min` 的表述改成 `pending_owner` 输入并写出 3 与 4 两个候选（候选理由见 §1.7）；若新增 schema 收口这一项，编号续在 R1-16 之后，写明「schema 落文件不等于签署」。

### 5.5 claim-schema 决策包

在文末追加一节「实施状态（2026-11-15）」：schema 文件路径统一为 `schemas/`（复数），不再写 `schema/`；§1.2 十项选择仍全部未签；profile/standard、budget canonical、§3.7 fixture、anchor rule 与 G_min 的当前处置指向本文 §1；写明「canonical 字段仍未进 checker，`valid=true` 只覆盖 active 根」。

### 5.6 checker note

追加本次状态：d1 缺 Grant 现在除 error 外追加 `change.approval_grant` 的 REJECT cap，`effective_grade` 为 REJECT，`valid` 仍 false；新增 schema 文件与 fixture 的路径、`tests/res1_schema.rs` 的存在与覆盖范围；说明 schema 根是 active 形状、canonical 目标在 `$defs`、owner 签署后才切根。

### 5.7 评测器 README

`--res1-check` 段的 cap 规则那句「d1 improvement claim 缺 `approval_grant` 是 `E_D1_NO_APPROVAL_GRANT`（`UnsupportedChangeClass`）」补上「并追加 `change.approval_grant` 的 REJECT cap，`effective_grade=REJECT`」；caveat 清单同步。

源/测试清单加三条：`schemas/res1-claim-1.schema.json`、`tests/fixtures/res1_claim_v0.json`、`tests/res1_schema.rs`；说明新增测试只做结构断言与 fixture 过 checker，不引入 JSON Schema validator 依赖。

## 6. 仍未签

- `G_min` 取 3 还是 4：R1-10 owner 决策，本轮只把两处写成 `pending_owner` 输入，不选边。
- 已在本轮补齐的批外文档缺口：design §3.1 envelope 清单已补 `profile`/`standard`/`declared_grade`/`evidence_level`/`measured_at`；§3.2 `verifier` 必填表已补 `vi_level`、把 `jvr` 降为可选 `diagnostic_only`；§3.3/§3.4/§5 的 anchor 回归已改为按 `rule` 的条件式并标 T-03 待签。
- anchor `rule`（point_only vs point_or_upper）、`method`（TOST vs exact zero-event upper）、`margin_pp`、单/双侧、`direction`、`min_anchor_n`：全部待 R1-3；`point≤margin<upper` 归 C1 还是 insufficient 也未签。§3.3 line 251 与 §5.2 line 566 的无条件 REJECT 与 C1 对立，须在 owner 选 rule 后同批改 §3.3/§3.4/§5.2/§10.5。
- budget canonical 是 MAJOR 迁移：`design` + `actual_usage` 两段、五值 `usage_match`、由 checker 重算，owner 未签；`known` 是否只映射 `checked_unclassified` 未签。
- budget 的运行时强制：`verification_budget`、`impact_radius` 与 `VerificationBudgetExceeded` 仍未进 checker，`provided` 是绝对预算还是已花费量未签。
- verification runtime：没有 USD/人工/token 执行器，`verification_tokens`、`verification_usd_micros`、`price_basis` 只能留在 schema。
- contamination 与 judge 的实现：`no_evidence_detected` 的 known-positive/negative、sensitivity、样本量与预注册时间未签；judge 的 FAR/FRR/kappa、gold set、`thresholds_frozen_at` 未签；两者都还没有 cap。
- `plan_ref` 是否内联完整 PlanRequest：只存路径则 C2+ 只能 `insufficient`。
- Grant canonical 是否定为 M2x GrantV2、d1 是否强制 `max_uses=1`、`rollback_ref` 留 claim 侧还是移出 Grant。
- defeaters 是否改名 `declared_status` 并把 `target_kind`/`trigger`/`evidence_refs` 降为可选：这会与 checker 现有 8 字段硬要求冲突，须同批改 checker。
- C2+ 是否在 schema 里条件必填 `anchor`/`plan_ref`/`verification_budget`/`contamination`：本批不做；checker 现在对缺 anchor 发 `W_ANCHOR_NOT_MODELED` 并追加 `anchor.not_modeled` C1，但 schema 条件必填仍未签，C2+ 是否在 schema 层强制仍待 owner。
- `$id` 的权威 URI：raw.githubusercontent 依赖 main 分支；若改用自持域名或 `urn:`，必须在首次发布前决定。
- 根 schema 是否接受全对象闭合：闭合能抓 typo，但每个新字段都成为一次 schema MINOR，且非 `x-orsi-` 前缀的扩展会被拒绝。
- 单一枚举事实源：是否在 `res1_check.rs` 加 `pub const` 的 profile/grade/role/verifier 枚举表，让 schema 测试与解析器比对有唯一来源；否则测试只能硬编码第二份清单。

## 7. 实施计划

### 7.1 文件级改动

新增 `packages/orsi-eval-demo/schemas/res1-claim-1.schema.json`（draft 2020-12，根 active，`$defs/canonical_claim` 不被引用）。

新增 `packages/orsi-eval-demo/tests/fixtures/res1_claim_v0.json`（§3.1 的 C1 fixture）。

新增 `packages/orsi-eval-demo/tests/res1_schema.rs`（结构不变量 + fixture 过 checker + 负例）。

修改 `packages/orsi-eval-demo/src/res1_check.rs`（§4.2 的 REJECT cap；可选：把 `caveats()` 里 `ApprovalGrant shape only` 那条补上 cap 语义）。

修改 `packages/orsi-eval-demo/tests/res1_check.rs` 与 `tests/res1_golden.rs`（§4.3）。

修改 design §3.7/§8.1/§10.2/§11.1、claim-schema 决策包、checker note、评测器 README（§5）。

### 7.2 测试清单

`tests/res1_schema.rs` 至少覆盖：schema 文件可解析、`$schema` 与 `$id` 正确、根 `required` ⊆ `properties`、根 `required` 恰为 checker 硬要求的 12 项、`profile` enum 恰为三值、`declared_grade` 与 `evidence_level` enum 与解析器一致、`claim_family` 两值、`splits.items.required` 三项、`budget.required` 为 `design_match`/`usage_match`、`verifier.required` 三项、`additionalProperties`/`unevaluatedProperties` 策略、`x-orsi-status` 只出现在声明过的 pending 字段、pending 字段不在 `required`、`$ref` 闭包可解析。

fixture 断言：读 fixture 调 `check_value`，断言 `valid`、`effective_grade`、`caps` 三条。

漂移闸门：对根 `required` 的每一项从 fixture 删除后调 `check_value`，断言 `Err(CheckError::InvalidClaim)` 或 `Err(CheckError::MissingSchemaVersion)`——这证明 schema 的 required 没有超出 checker 的硬要求。

负例：`profile=res1-draft` 被 checker 拒；嵌套 `evidence_grade` 不带顶层 grade 被拒；d1 缺 Grant 得 `REJECT`；`usage_match=within_tolerance` 在 active 根上不被接受。

### 7.3 验收命令

`cargo test -p orsi-eval-demo --offline --test res1_check`

`cargo test -p orsi-eval-demo --offline --test res1_schema`

`cargo test -p orsi-eval-demo --offline --test res1_golden`

`cargo test -p orsi-eval-demo --offline`

`cargo fmt --all -- --check`

`cargo clippy -p orsi-eval-demo --all-targets --offline -- -D warnings`

`node .agents/tools/check-docs.mjs --strict`

前三条必须全绿；`check-docs --strict` 必须 0 告警。当前基线（2026-11-17 机械项收尾后）为 `res1_check.rs` 169 项、`res1_schema.rs` 29 项与 golden 的 8 个表驱动测试（golden 的期望值按 §4.3 改），全包 889、workspace 1,050；d1 cap 落地批次当时是 133/27/851/1,012，2026-11-16 机械加固后、后审计修复前快照是 163/29/883/1,044。

## 相关

- [RES-1：change-centric RSI/Agent 评测标准（设计草案）](../plans/2026-11-13-res1-design.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [RES-1 readiness 审查](2026-11-14-res1-readiness-review.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [res1-check 检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
