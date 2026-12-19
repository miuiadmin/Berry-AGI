# RES-1 fail-closed 加固：四条机械规则、兼容影响与 digest 投影

Type: survey
Status: current
Updated: 2026-11-16

一句话说明：本报告把三路只读审计的 fail-closed 候选收敛为四条已有设计依据、无需新增 owner 阈值的机械规则——C2+ improvement 缺顶层 `anchor` 对象、anchor split 缺 `provenance_class`、`exact_zero_event_upper` 带正事件数、四个身份字段的 digest 投影——并给出逐条实现边界、测试与兼容影响、旧 digest 稳定性，以及必须留给 owner 或外部资源的排除项；本报告是实施前设计审计，2026-11-16 已按本报告落地（见 §6）。

## 0. 问题、方法与边界

### 0.1 问题

[RES-1 全面复盘](2026-11-16-res1-comprehensive-retrospective.md) §4.4 把 2026-11-14 至 2026-11-15 的 RES-1 实现面拆成 fail-open 清单：anchor 检查 opt-in、`exact_zero_event_upper` 不要求零事件、`provenance_class` 缺省按 `real_task`、`verification_budget`/sealed/VQ receipt 未建模，以及 `approval_mode`/`verifier_id`/`calibration_id`/`grant_ref` 不进 `request_digest`。

本报告只回答其中一类问题：哪些条目是 [RES-1 设计草案](../plans/2026-11-13-res1-design.md) 已经规定、加固前实现漏掉的机械规则，可以在不新增 owner 阈值、不改 schema 的前提下落成代码与测试；哪些条目必须等 owner 签署或外部资源。

三路 findings 的共同结论是四条候选：规则 1 缺顶层 `anchor` 对象的 C2+ improvement 应落 C1，而不是只 warning；规则 2 anchor split 缺 provenance 不得默认为 `real_task`；规则 3 `method=exact_zero_event_upper` 必须 `regression_events=0`；规则 4 `approval_mode`、`verifier_id`、`calibration_id`、`grant_ref` 应做 present-only 的 digest 身份投影。

### 0.2 方法

本报告只做静态核对：读取 `packages/orsi-eval-demo/src/res1_check.rs`、`tests/res1_check.rs`、`tests/res1_golden.rs`、`tests/res1_schema.rs`、`schemas/res1-claim-1.schema.json`、[评测器 README](../../packages/orsi-eval-demo/README.md)、[checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)、设计草案与全面复盘；没有改代码、没有跑 `cargo test`、没有改 schema。

测试计数是静态 `#[test]` 计数：`tests/res1_check.rs` 133 项、`tests/res1_golden.rs` 8 个表驱动测试函数、`tests/res1_schema.rs` 27 项；golden 主 vector 为 17 negative / 11 boundary / 15 positive，另有 24 条 profile vector、74 条 re-grade 转移、15 条 S2 anchor vector 与 7 条 judge vector，合计 163 条 vector。报告里的「会失败」是按断言与 cap 逻辑推得的兼容影响，不是测试运行结果。

行号与文件路径来自 2026-11-16 的工作树；实现落地时以当时的代码为准，不能把本报告的计数当成新的 pin。

### 0.3 边界

本报告不是标准、不是 owner 签署、不是验收记录；§6 只登记本批实现状态，规则语义仍按设计草案与 owner 签署状态理解。

规则 1 至规则 3 是补齐设计 §3.3/§3.4/§5.2/§6.2 的既有 cap，不新增阈值；规则 4 是 canonicalization 的身份补全，不改变 grade，只改变携带新字段的 claim 的 digest。

本报告不认证任何证据真实；`valid=true` 仍只表示机械规则没有 error finding，`effective_grade` 仍不是已挣得的证据等级。

## 1. 规则范围

本节记录 2026-11-16 加固前的实现（before snapshot）；四条规则落地后的当前行为见 §6。以下各小节的「加固前实现」都只描述该时点。

### 1.1 规则 1：C2+ improvement 缺顶层 `anchor` 对象落 C1

**设计依据。** 设计 §3.3 的 C2 行要求 `anchor measured/frozen/≥5` 且无超过预注册非劣边界的回归；§3.4 固定表把「anchor NOT_RUN、少于 5 条、未冻结、same-code 或 direction-only」封到 C1。缺顶层 `anchor` 对象在语义上就是 anchor NOT_RUN；加固前实现让 C2 claim 不满足 C2 的定义却保留 C2，是 fail-open。

**加固前实现（before snapshot）。** `check_anchor` 在 `claim.anchor` 为 `None` 时只推 `W_ANCHOR_NOT_MODELED`，message 明说 `effective_grade is unchanged`，然后返回 `None`，不产生任何 cap；`caveat anchor_checks_opt_in=true` 也把这条写成 opt-in 边界；`anchor_missing_c2_warns_without_grade_change` 断言 `effective_grade=C2`，golden `positive_anchor_not_modeled_warns_only` 期望 C2。

**最小修复。** 在 `cap_findings` 增加一个独立维度：`claim_family=improvement`、`declared_grade` 为 C2 或 C3、且 `claim.anchor.is_none()` 时，追加 `CapReport{dimension:"anchor.not_modeled", cap:"C1"}`；保留原 warning 与报告中 `anchor: None` 的形状。不要读取 `min_anchor_n`，不要用 REJECT 或 UNSCORED，不要合成 `AnchorReport`。维度名建议 `anchor.not_modeled`，与 warning code 对齐，并与「缺 anchor split role」的 `splits.roles` 固定 cap、以及对象存在但覆盖不足的 `anchor.underpowered` 保持区分。

**是否需 owner。** 否。这是补实现设计 §3.4 的固定 cap，不是新增阈值；缺 anchor 的 C2 claim 从 C2 降到 C1 是设计已要求的 fail-closed 行为。C4 不在本规则范围：C4 已由 `E_C4_NOT_OPEN` 封死，本轮不把 C4 重新分类成 C1，也不让该 cap 改写 C4 测试的固定 grade。

### 1.2 规则 2：anchor split 缺 `provenance_class` 落 C1

**设计依据。** 设计 §6.2 明文规定「没有 provenance 的分数不能进入 C2+」；§3.2 的 split 字段也把 provenance 作为每条任务的来源记录。该条只给出 C2+ 上限，没有要求硬 error，因此最小实现是 C1 ceiling，而不是 REJECT 或 invalid。

**加固前实现（before snapshot）。** 解析器把 `provenance_class` 的 `None`/`null` 映射为最宽松的 `ProvenanceClass::RealTask`；`check_anchor` 只对显式 `synthetic` 与 `public_benchmark_proxy` 加 cap，缺省值直接走 `RealTask` 分支，没有任何 finding 或 cap。于是没有记录 provenance 的 anchor 可以和真实任务 anchor 一样支撑 C2。

**最小修复。** 解析时单独记录 presence（例如给 `SplitEntry` 加 `provenance_present: bool`，或把字段改成 `Option<ProvenanceClass>` 并在消费处取默认），但保留 `RealTask` 作为规范化与 digest 的语义默认；在 `check_anchor` 的逐 anchor split 检查里，对缺省或 `null` 的 provenance 推 `W_ANCHOR_PROVENANCE_MISSING` 并追加 `anchor.provenance_missing` 的 C1 cap。显式 `real_task` 不生成该 cap，且与缺省在 digest 上仍相同；不改变 `normalize_splits`。本规则先覆盖 anchor split；gate/train 等非 anchor split 的 provenance 仍是未建模缺口，另列。

**是否需 owner。** 否。设计只要求「不能进入 C2+」，C1 cap 是满足该要求的最小机械修复；硬 error 会超出设计文本，也会打穿 `res1_schema` 的 null parity 测试，不建议。缺省与显式 `real_task` 共享 digest 是已知身份缺口；是否把 provenance presence 纳入 digest 需要单独的 canonicalization 决策，不在本规则内顺手做。

### 1.3 规则 3：`exact_zero_event_upper` 必须零事件

**设计依据。** 设计 §5.2 规定零事件单侧上界只在零事件样本上定义，C2 必须用预注册非劣 margin + TOST 或 exact upper bound，并报告上界；若 anchor 数或方差不足以把上界压到 margin 以下，C2 不成立，最高 C1/direction-only。`method=exact_zero_event_upper` 带正事件数时，上界不再是该方法的定义域，不能支撑 C2。

**加固前实现（before snapshot）。** `check_anchor` 只在 `method=exact_zero_event_upper` 且 `regression_events > count` 时报 `E_ANCHOR_EVENTS`；`events == count`（例如 10/10）仍 `valid=true`，可以声明 `upper_bound_pp=5` 并通过 C2。测试 `anchor_exact_events_above_coverage_is_error` 明确把 events=10、count=10 的边界断言为 valid；golden `boundary_anchor_exact_events_at_coverage` 期望 valid、C2，`negative_anchor_exact_events_over` 虽为 error 但仍期望 effective C2。

**最小修复。** 把 exact 方法的守卫改为 `regression_events > 0`（缺省或显式 0 都通过）；`>0` 时推 `E_ANCHOR_EVENTS`（path `/anchor/non_inferiority/regression_events`）并追加 `anchor.method` 的 C1 cap。不要因为方法不成立就 REJECT：REJECT 仍保留给 `point`/`upper` 越过预注册 margin 的回归；也不要按 events/count 重算 CP，那需要 R1-6 签署统计方法。保留 events 不超过 coverage 的不变量（它现在被零事件守卫包含，但 typed error 语义仍可保留给 `events > count` 的更具体 message）。TOST 分支继续忽略 `regression_events`。

**是否需 owner。** 零事件要求本身不需要 owner：它执行的是方法定义与 §5.2 的 C2 前件，不是新阈值。唯一兼容选择是 error+cap 还是 cap-only；本报告选 error+cap，因为正事件数的零事件上界是自相矛盾的输入，且现有 `>count` 路径已经用 `E_ANCHOR_EVENTS` 的 error 风格。若 owner 要求保留旧 claim 的 `valid=true`，可退为 cap-only，cap 级别仍是 C1；这是兼容决策，不是阈值决策。

### 1.4 规则 4：四个身份字段的 digest 投影

**设计依据。** 设计 §3.2 的 verifier 行把 `verifier_id` 与 `calibration_id` 列为 verifier 内容；§7.3 的 ApprovalGrant 映射列 `owner`、`scope`、`max_uses`、`expires_at`、`rollback_ref`；§9.2/§9.3 要求 certificate/bundle 绑定 claim 及其 hash 输入。设计没有定义 `request_digest` 的具体投影，所以这四个字段的 canonical 规则是实现定义；schema 已经把 `approval_mode`（默认 `one_shot`，`pending_m2`）、`verifier_id`/`calibration_id`（`string|null`）与 `grant_ref`（对象，`grant_id`/`grant_digest`/`grant_version`，`pending_m2`）声明为可选字段，本轮不需要改 schema。

**加固前实现（before snapshot）。** `normalize_verifier` 只复制 `vq_status`/`same_source`/`vi_level`；`normalize_change` 的 `approval_grant` 投影只列五个字段；`approval_mode` 被 d1 规则读取并决定 valid/REJECT，但不进 digest；`verifier_id`/`calibration_id` 在解析层没有建模；`grant_ref` 在解析与规范化两层都没有被读取。其后果是只在审批模式、verifier 身份或 grant 身份上不同的 claim 可以共享 `request_digest`。

**最小修复。** 按 §3 的 present-only / default-aware 规则把四个字段插入现有规范化函数；不改 grade、不改 findings、不改 `CheckReport` 的键集、不改 schema。不含这四个字段的旧 claim 逐字节不变；携带这些字段的 claim 会得到新 digest。该规则与规则 1 至 3 分开一批，避免 cap 语义与 canonicalization 语义混在同一次评审。

**是否需 owner。** 实现层不需要新阈值；但 J-12（2026-11-15）的研究结论是 `verifier_id`/`calibration_id` 不读、不进 digest，本规则把「不读」保留、把「不进 digest」改成「只做身份投影」，需要在同一批更新 checker note、README 与 J-12 口径；`canonicalization_version` 是报告字段还是常量/文档，需 owner 在 R1-13/R1-17 下决定，不能静默改 canonical 规则。

### 1.5 四条规则一览

| 规则 | 触发 | 产物 | 是否改 digest | 是否需 owner |
|---|---|---|---|---|
| 1 | improvement 声明 C2/C3 且无顶层 `anchor` 对象 | `anchor.not_modeled` C1 + 保留 `W_ANCHOR_NOT_MODELED` | 否 | 否 |
| 2 | 顶层 `anchor` 存在但 anchor split 缺 `provenance_class` | `W_ANCHOR_PROVENANCE_MISSING` + `anchor.provenance_missing` C1 | 否（规范化不变） | 否 |
| 3 | `method=exact_zero_event_upper` 且 `regression_events>0` | `E_ANCHOR_EVENTS` + `anchor.method` C1 | 否 | 否（零事件部分）；R1-6 仅约束重算 |
| 4 | claim 携带 `approval_mode`/`verifier_id`/`calibration_id`/`grant_ref` | digest 身份投影，无 finding/cap | 是（仅携带字段的 claim） | 版本落点需 owner |

## 2. 兼容影响

### 2.1 规则 1 的破坏面

规则 1 破坏面最大：17 个 `res1_check` 测试的 C2/C3 grade 断言会从 C2/C3 掉到 C1，13/65 条 golden 主 vector 需要更新。

会失败的 `res1_check` 测试包括 `valid_c2_claim_with_gate_and_anchor`、`valid_c3_claim_with_gate_anchor_and_transfer`、`external_profile_c3_is_capped_by_profile_only_at_c4`、`full_c3_missing_transfer_is_capped_c2`、`anchor_execution_role_on_sealed_or_confirmation_satisfies_anchor`、`transfer_digest_overlap_caps_c2`、`vi2a_caps_c2_and_vi3_caps_c3`、`d1_without_external_anchor_caps_c1` 的 external-anchor 分支、`d1_approval_mode_must_be_one_shot` 的合法模式分支、`defeaters_are_summarized_without_changing_the_grade`、`generation_one_with_parent_is_valid`、`anchor_selection_eligible_true_is_error`、`anchor_feeds_mutation_feedback_true_is_error`、`anchor_missing_c2_warns_without_grade_change`、`judge_absent_regression` 与 `cli_valid_claim_exits_0_with_json_shape`。

会失败的 golden 主 vector 是 `positive_full_c2`、`positive_external_c3`、`positive_canonical_v1_root`、`positive_anchor_non_selectable`、`positive_unknown_fields_ignored`、`positive_full_c3`、`positive_confirmation_anchor`、`positive_regrade_c3_to_c2`、`negative_anchor_selectable`、`boundary_anchor_flags_explicit_false`、`boundary_sealed_anchor_execution_role`、`positive_anchor_not_modeled_warns_only`、`positive_judge_compliant_c2`。

迁移策略不是把 `claim()` 改成带 anchor：`claim()` 是 133 项测试与两条 hard pin 的基线，给它加 `anchor` 对象会改变 `request_digest`，破坏 `0cf90557…` 的稳定性。正确做法是保留 `claim()` 作为「无 anchor 对象」的负例基线，在需要 C2/C3 覆盖的测试里复用已有的 `anchor_claim()`/`anchor_object()`/`modeled_anchor_split()` 注入通过的 anchor 对象与 modeled anchor split；只保留 2 至 3 个 `claim()` 用例改期望 C1，并显式断言 `anchor.not_modeled`。`cli_valid_claim_exits_0_with_json_shape` 应保留一个「无 anchor 对象 -> C1」的 CLI 用例，另加一个「带 anchor 对象 -> C2」的 CLI 用例，避免 CLI shape 只剩负例。

`missing_split_roles_use_fixed_caps` 的 C2/C3 分支本来已在 C1，新增 cap 不改变 grade；C4 分支按 §1.1 排除，不受影响。`anchor_default_flags_are_valid_and_match_explicit_false_digest` 等只比较 digest 的测试也不受规则 1 影响。

旧 claim 中 C2 降 C1 是设计 §3.4/§6.2 已要求的 fail-closed 行为，不是迁移事故；仓库内三份 C1 gate-only fixture 加一份合成 C2 anchor fixture（`res1_claim_c2_anchor_v0.json`），后者 gate split 没有 `measured_n`/`task_count`，只作机械正向基线，不是 C2 证据，也不能验证真实旧 claim 迁移。仓外 ledger 若已记录 C2/C3 grade，需要按 `res1-check-1` 新行为重跑并保留旧 digest/旧输出的版本标记，不能静默重写。

### 2.2 规则 2 的兼容面

规则 2 若只在 `check_anchor` 内加 cap，现有测试 0 个新增失败：`minimal_anchor_claim`、`anchor_defaults_match_absent_digest_and_non_defaults_change_it` 只比较 digest，不检查 grade；`res1_schema` 的 `optional_properties_accept_json_null_like_the_checker` 构造的 anchor split 没有 `provenance_class`，但它只断言 `valid=true`，C1 cap 不影响 valid。若改成全局 parser error，默认 `claim()` 的 anchor split 与 schema null parity 会大面积失败，因此不采用。

规则 2 会改变语义的地方只有「带 `anchor` 对象且 anchor split 缺 provenance」的 claim：其 `effective_grade` 从 C2/C3 降到 C1，并新增 `W_ANCHOR_PROVENANCE_MISSING`。旧 claim 的 digest 不变，缺省与显式 `real_task` 仍同 digest；诊断 claim 不接收 C 链 cap，只保留 warning。

### 2.3 规则 3 的兼容面

规则 3 按 error+cap 实现时，破坏 1 个 `res1_check` 测试与 2 条 golden vector：`anchor_exact_events_above_coverage_is_error` 的 events=10、count=10 边界从 `valid=true` 翻成 `!valid` 并新增 `E_ANCHOR_EVENTS`、`anchor.method` C1；golden `boundary_anchor_exact_events_at_coverage` 从 valid/C2 翻成 invalid/C1；golden `negative_anchor_exact_events_over`（events=11）原本已是 error 但 effective 仍为 C2，现在也因正事件数获得 `anchor.method` C1，effective 变成 C1。`anchor_tost_does_not_require_events` 不受影响。

若 owner 选 cap-only，两个 golden vector 都只改 expected，`valid` 仍为 true，`res1_check` 的 boundary 断言只改 effective；两种实现的 cap 级别相同。旧 claim 中 `method=exact_zero_event_upper` 且 `regression_events>0` 的会在 error+cap 下 `valid=false`、`effective_grade=C1`；这是本轮唯一会让旧 claim `valid` 翻转的规则。仓库内没有这种 fixture，仓外 claim 需要按新规则重跑或改用 TOST/重算 CP。

合并计算：规则 1 的 13 条加规则 3 的 2 条，合计 15/65 条既有 golden 主 vector 需要更新；规则 2 与规则 4 对既有 golden 为 0 条，只新增 vector。

### 2.4 规则 4 的兼容面

规则 4 只破坏 `judge_fields_change_request_digest` 中「`verifier_id`/`calibration_id`/`visibility_receipt_digest` 不进 digest」的 `assert_eq`，必须拆成两个断言：`verifier_id`/`calibration_id` 现在改变 digest，`visibility_receipt_digest` 与 `judge.calibration` 仍不改变 digest。三份 fixture 都不含四个字段，`0cf90557…`（`legacy_fixture_request_digest_is_stable`，也在 `judge_absent_regression` 重复 pin）与 `a1e0a3fc…`（`res1_schema`）保持逐字节不变；`res1_golden` 的 8 个函数、163 条 vector 都不含这四个字段，0 条 golden 需要因规则 4 更新。规则 4 不改变 grade、findings、caps 或 `CheckReport` 的 13 键 CLI shape。

### 2.5 迁移期 warning 与文档同步

规则 1 保留 `W_ANCHOR_NOT_MODELED` 作为诊断 warning；规则 2 新增 `W_ANCHOR_PROVENANCE_MISSING`；规则 3 新增 `E_ANCHOR_EVENTS` 的零事件分支；规则 4 不新增 finding，只改 digest。为保持 `caveats.len()==10` 与 `lineage_caveats_are_appended_after_the_existing_ones` 的前缀断言，应改写现有 `anchor_checks_opt_in=true` caveat 的正文，而不是新增第 11 条 caveat。

同批文档更新必须覆盖：`packages/orsi-eval-demo/README.md` 的 `--res1-check` 段（`provenance_class` 默认、`exact_zero_event_upper` 事件要求、缺 anchor 对象的 grade 变化、digest 投影）、[checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md) 的 S2/judge 状态段、设计 §3.3 的「执行状态」句与 §6.2 的实现状态、复盘 §4.4 的 implementation status。设计矩阵本身不改，只改执行状态与实现说明；owner 签署仍为 0/17，不能把本报告的规则写成已签标准。

## 3. digest 投影

### 3.1 共同规则

四个字段都按 present-only / default-aware 投影：字段缺省或显式 `null` 不写键；字段显式等于语义默认值时也不写键；只有偏离默认的 present 值才进入 canonical JSON。`serde_json` 没有启用 `preserve_order`，`Map` 序列化按 BTreeMap 键排序，因此「不写新键」就保证不含这些字段的旧 claim 逐字节不变。

投影只作用于 `request_digest` 的规范化视图，不改变 `Claim` 的语义解析、grade、cap、finding 或报告键集；未知键在 2026-11-16 身份校验批次后由 parse 拒绝（见 [身份校验实现状态](2026-11-16-res1-identity-validation.md)）。

### 3.2 `approval_mode`

位置是 `change.approval_grant.approval_mode`，类型是 string，语义默认是 `one_shot`（schema 的 `default` 与 checker 的 `is_none_or(|mode| mode == "one_shot")` 一致）。投影规则：缺省、`null`、显式 `one_shot` 都省略；`allow_session`、`policy_amendment`、`standing_policy` 以及其他非默认字符串按原值写入 `approval_grant` 对象。实现上不能把 `approval_mode` 加进现有五键白名单，因为那会让缺省与显式 `one_shot` 产生不同 digest；应在五键 `project_object` 之后单独插入非默认值。

### 3.3 `verifier_id` 与 `calibration_id`

位置是 `verifier.verifier_id` 与 `verifier.calibration_id`，类型是 `string|null`，无默认值。投影规则：缺省或 `null` 省略；存在且非 `null` 时按原值写入 `verifier` 对象。它们是身份绑定，不是 checker 语义消费字段；本规则不读取它们做 cap/grade，也不把它们变成 verifier receipt。非字符串的 present 值继续按原值写入，以保持 identity 的 fail-closed；类型合法性仍归 schema/后续 typed 校验，不在 digest 层静默合并。

### 3.4 `grant_ref`

位置是 `change.approval_grant.grant_ref`，类型是 object 或 `null`，schema 要求 `grant_id`/`grant_digest`/`grant_version` 三个非空字符串，并标 `pending_m2`。2026-11-16 身份校验后，未知键、缺键、空串、内层 `null` 与非对象均在 parse 层被拒绝；合法对象仍只投影 `grant_id`/`grant_digest`/`grant_version` 三个非 `null` 键。不做 grant dereference、不校验真实 Grant、不消费 `linkage`；`linkage` 仍留到 M2 签署。

### 3.5 旧 digest 稳定性

两条 hard pin 必须保持：`tests/res1_check.rs` 的 `0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8` 与 `tests/res1_schema.rs` 的 `a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80`。`claim()`、`minimal_anchor_claim()` 与三份 fixture 都不含四个字段，present-only 投影下逐字节不变；`anchor_defaults_match_absent_digest_and_non_defaults_change_it` 的「缺省 == 显式 `real_task`」断言继续成立。

会变 digest 的只有本来就携带 `approval_mode` 非默认值、`verifier_id`、`calibration_id` 或 `grant_ref` 的 claim；这些 claim 没有仓内 fixture，仓外 ledger 需要按 canonicalization 版本重算。`canonicalization_version` 本轮不进入 digest，也不进入 `CheckReport`（后者会破坏 CLI 13 键 shape）；至少在 checker 模块注释、README 与 note 写明「digest 只在同一 canonicalization 版本内可比」，版本字段的落点留给 owner。

### 3.6 四字段投影表

| 字段 | 位置 | 语义默认 | canonical 规则 | digest 影响 |
|---|---|---|---|---|
| `approval_mode` | `change.approval_grant.approval_mode` | `one_shot` | 缺省/null/one_shot 省略；非默认原值写入 | 仅非默认审批模式改变 |
| `verifier_id` | `verifier.verifier_id` | 无 | 缺省/null 省略；present 非 null 原值写入 | 仅携带该字段的 claim 改变 |
| `calibration_id` | `verifier.calibration_id` | 无 | 缺省/null 省略；present 非 null 原值写入 | 仅携带该字段的 claim 改变 |
| `grant_ref` | `change/approval_grant/grant_ref` | 无 | 缺省/null 省略；合法对象投影三键；畸形对象/缺键/未知键/内层 null parse 拒绝 | 仅携带合法该字段的 claim 改变 |

## 4. 实施顺序与测试清单

### 4.1 实施顺序

第一批先做规则 1：它是设计违反最大、破坏面最大的一条，先迁移测试基线，后续规则 2/3 的测试可以在带 anchor 对象的基线上写。规则 1 的测试迁移必须先于实现落地，否则无法区分「新 cap 正确」与「旧断言碰巧通过」。

第二批做规则 2：在规则 1 已阻断「无 anchor 对象」路径后，规则 2 只需覆盖「有 anchor 对象但缺 provenance」的剩余缺口；解析层只加 presence 记录，不改 canonical form。

第三批做规则 3：它是独立的 exact 方法守卫，改动局部；按 error+cap 实现并翻转 boundary 测试与 golden vector。

第四批做规则 4：独立 canonicalization 批次，先写 digest 测试再改 normalize，最后同批更新 README、note、J-12 口径与复盘 implementation status。规则 4 不应与规则 1 至 3 混在一次提交，避免 review 把 digest 变化误读成 cap 变化。

可另批安排（不计入本报告四条规则）：给 `--res1-check` 输出加 additive `mechanical_only: true`，给 `--res1-plan`/`--res1-anchor-manifest`/`--res1-anchor-sim` 加 `planning_only: true`；以及 anchor coverage 按唯一 `task_set_digest` 去重。前者是输出契约，后者是设计未明确的嵌套 anchor 语义，均应与四条规则分开评审。

### 4.2 测试清单

规则 1 的新增或改写测试：

- `anchor_missing_c2_caps_c1`：`check(&claim())`，断言 `valid=true`、`W_ANCHOR_NOT_MODELED`、`effective_grade=C1`、`cap("anchor.not_modeled")==Some("C1")`、`report.anchor.is_none()`。
- `anchor_missing_c1_has_no_not_modeled_cap`：`declared_grade=C1` 且只有 gate split，断言没有 `anchor.not_modeled`，保持 C1。
- `anchor_missing_c3_caps_c1`：声明 C3、有 gate+anchor+transfer split 但无 anchor 对象，断言 `anchor.not_modeled` C1 与 `splits.roles` 维度并存时仍取 C1。
- `cli_valid_claim_exits_0_with_json_shape`：改为断言 `effective_grade=C1`、`findings.len()==1`（仍是 `W_ANCHOR_NOT_MODELED`）、`caps` 含 `anchor.not_modeled`；另加带 `anchor_claim()` 的 CLI 用例断言 C2 与 `anchor` 段存在。

规则 2 的新增测试：

- `anchor_missing_provenance_caps_c1`：`anchor_claim()` 删除 `splits[1].provenance_class`，断言 `valid=true`、`W_ANCHOR_PROVENANCE_MISSING`、`anchor.provenance_missing` C1、`effective_grade=C1`。
- `anchor_explicit_real_task_is_not_missing`：同一 claim 显式写 `provenance_class="real_task"`，断言没有 `W_ANCHOR_PROVENANCE_MISSING`、没有 `anchor.provenance_missing`，且两者 `request_digest` 相同。
- `anchor_missing_provenance_diagnostic_has_no_c_cap`：诊断 claim 带 anchor 对象、缺 provenance，断言 warning 存在但 `anchor.provenance_missing` cap 不存在（C 链 cap 对 diagnostic 不适用）。
- `anchor_provenance_null_matches_absent_for_the_check`：`provenance_class=null` 与缺省同样触发 C1 cap，digest 与缺省相同。

规则 3 的新增或改写测试：

- `anchor_exact_events_above_coverage_is_error`：保留 events=11、count=10 的 error；把 events=10、count=10 的 boundary 改为 `!valid`、`E_ANCHOR_EVENTS`、`effective_grade=C1`、`anchor.method` C1。
- `anchor_exact_zero_events_is_valid`：events 缺省与显式 0 都 `valid=true`、`effective_grade=C2`、无 `anchor.method` cap。
- `anchor_tost_ignores_events`：保留现有 TOST 用例，events 任意值都不触发 `E_ANCHOR_EVENTS`。
- golden `boundary_anchor_exact_events_at_coverage`：改为 `valid=false`、`effective=C1`、`caps` 含 `profile` C3 与 `anchor.method` C1、`expect_error=Some(("E_ANCHOR_EVENTS","/anchor/non_inferiority/regression_events"))`；golden `negative_anchor_exact_events_over` 的 `effective` 改为 `C1` 并新增 `anchor.method` cap。

规则 4 的新增或改写测试：

- `judge_fields_change_request_digest`：拆成 `verifier_id`/`calibration_id` 改变 digest、`visibility_receipt_digest` 不改变 digest、`judge.calibration` 不改变 digest 三组断言。
- `approval_mode_default_parity`：缺省、`null`、显式 `one_shot` 三者 digest 相同；`allow_session`、`policy_amendment`、`standing_policy` 各自改变 digest。
- `verifier_identity_changes_digest`：`verifier_id` 与 `calibration_id` 分别改变 digest；缺省与 `null` digest 相同；其他 verifier 字段不变。
- `grant_ref_projection`：合法对象改变 digest；只投影 `grant_id`/`grant_digest`/`grant_version`；缺键、未知键、内层 `null` 与非对象在 2026-11-16 身份校验后改为 typed error；缺省与 `null` digest 相同。
- `legacy_pins_unchanged`：`claim()` 的 `0cf90557…`、fixture 的 `a1e0a3fc…` 与三份 fixture 的 digest 全部保持不变。

golden 侧：规则 1 的 13 条 vector 按 §2.1 处理；规则 2 建议新增 1 条 S2 vector（anchor 缺 provenance -> C1），规则 3 新增 1 条 negative vector（events=1 -> E_ANCHOR_EVENTS），S2 表 15→17，如把 exact-at-coverage 移入 negative 表则同步 negative 计数；规则 4 0 条 golden 变化。`tests/res1_schema.rs` 27 项不需要新增或修改；`tests/res1_check.rs` 133 项预计净增 8 至 12 项，更新约 19 项。

## 5. 明确排除

以下条目不是本轮机械修复，必须等 owner 签署或外部资源；实现时不得顺手读取字段、加 cap 或加 finding。

### 5.1 C3 sealed 与污染（R1-8）

不读取或 cap `splits[].sealed_enforcement`、`splits[].sealed`、`sealed_access_log_digest`、`sealed_allowlist_digest`、`self_attested`；不因为 `sealed_enforcement=convention` 或没有 access log 就把 C3 降到 C2。设计 §6.4 说 convention sealed 永不支撑 C3，但执行边界与签署规则是 R1-8（未签）；先落 cap 会把未签政策变成代码事实。

### 5.2 `verification_budget`（R1-15）

不读取 `budget.verification_budget`，不实现 `VerificationBudgetExceeded`，不按预算缺失 cap C2/C3。设计 §8.1 明确单位、默认值与「半径—预算」映射待 owner 签署（R1-15）；当前 `Budget` 结构只有 `design_match`/`usage_match`。设计 §8.1 的「缺 `verification_budget` 记 insufficient，补不齐则 UNSCORED」虽然可机械实现，但会改变所有省略该对象的旧 C2+ claim，必须与 R1-15 一起签，不能半执行。

### 5.3 VQ/VI receipt（R1-7/M2x）

不实现 VQ-G5/G6 verified、no-write/no-read 执行边界、独立 verifier receipt，也不为 `ADMITTED`+`VI2a`+`same_source=false` 加临时 C1/UNSCORED cap。设计 §5.1/§5.8 要求 C2 的 VQ/VI 有 verified receipt，但 receipt schema 与 M2x 验证边界不存在，R1-7 也未签；当前 checker 只读自报的 `vq_status`/`vi_level`/`same_source`，本报告只要求文档继续写明 `valid=true` 不等于 VQ/VI verified。

### 5.4 anchor 最低条数与 T-03（R1-3）

不把 `min_anchor_n` 硬编码成 5/10/29/59，不因为 `min_anchor_n=1` 就拒绝 claim；不在本批改变 `point≤margin<upper` 的 C1/insufficient 与 REJECT 读法。规则 1 的 `anchor.not_modeled` cap 不读 `min_anchor_n`，正是为了与 R1-3 解耦。T-03 与 anchor 分档必须由 owner 签署。

### 5.5 统计重算与 R1-6

不按 `events/count` 重算 exact CP，不实现 TOST 的默认 alpha/MDE/MID/CI/multiplicity/missing floor。规则 3 只执行 `exact_zero_event_upper` 的零事件定义；重算路径要等 R1-6 签署统计方法。

### 5.6 C4、`G_min`、d2 与 R3

不实现 C4 的多代复利、改进器自身变好、外部锚与独立复现，不给 `horizon.g_min` 写默认值（R1-10 未签）；d2 继续 REJECT/转 R3，不产生 improvement claim。规则 1 不把 C4 重新分类成 C1；C4 仍由 `E_C4_NOT_OPEN` 处理。

### 5.7 schema、canonicalization 根与 `grant_ref.linkage`（R1-13/R1-17）

不改 `res1-claim-1` schema，不切换 canonical 根，不把 `grant_ref` 的三个键之外的内容（包括 `linkage`）写入 digest，不把 `canonicalization_version` 加进 `CheckReport`。规则 4 只是现有可选字段的投影；schema 收口与版本规则仍归 R1-17，`grant_ref` 仍标 `pending_m2`。

### 5.8 外部资源与法务

不解决 C2-eligible `real_task` anchor 池为 0、逐 task license 未清、独立审计者/第二 principal 缺失的问题；这些是项目 owner 与法务/外部资源的事项。本报告的规则只防止「无证据 C2」继续输出，不产生真实 C2 证据。

## 6. Implementation status（2026-11-16）

四条规则已落地，active schema、checker 的 CLI 13 键 shape 与 `caveats.len()==10` 不变：C2/C3 improvement 缺顶层 `anchor` 对象 → `anchor.not_modeled` C1；anchor split 缺省/null `provenance_class` → `anchor.provenance_missing` C1（显式 `real_task` 不 cap，且与缺省同 digest）；`exact_zero_event_upper` 正事件 → `E_ANCHOR_EVENTS` + `anchor.method` C1；`approval_mode`/`verifier_id`/`calibration_id`/`grant_ref` 做 present-only/default-aware digest 投影，旧 pinned digest `0cf90557…` 与 `a1e0a3fc…` 保持。

测试：`res1_check` 144、`res1_golden` 8（主 vector 更新 15 条，S2 anchor 15→17）、`res1_schema` 27、`res1_anchor_manifest` 44；包内 862。`tests/res1_anchor_manifest.rs` 的一个旧断言从「无 anchor 不改变 grade」改为断言 `anchor.not_modeled` C1，这是规则 1 的必要结果，文件已纳入本批审查范围。仍排除：C3 sealed/`verification_budget`、VQ/VI receipt、anchor 5/10/29/59 与 T-03、按 events/count 重算 CP、C4/G_min、schema/canonical 根、外部 anchor 池/许可/审计；这些仍需 owner 或外部资源。规则 1–3 的 error/cap 映射是设计已规定的机械补全，但 owner 签署仍为 0/17，不能把本报告写成已签标准。

## 相关

- [RES-1 全面复盘](2026-11-16-res1-comprehensive-retrospective.md)：fail-open 清单、P0/P1 风险登记与下一步。
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)：§3.3 上限矩阵与 C2 前件、§3.4 固定降级表、§5.2 零事件上界、§6.2 provenance、§6.7 污染对 claim 的上限。
- [RES-1 checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)：S2 anchor 与 judge authority 的当前状态、旧 digest pin。
- [评测器 README](../../packages/orsi-eval-demo/README.md)：`--res1-check` 的输入字段、cap 规则与 caveat 文本。
- [claim schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)：`approval_mode`、`verifier_id`、`calibration_id`、`grant_ref` 的已声明形状。
- [res1_check 测试](../../packages/orsi-eval-demo/tests/res1_check.rs)、[res1_golden 测试](../../packages/orsi-eval-demo/tests/res1_golden.rs)、[res1_schema 测试](../../packages/orsi-eval-demo/tests/res1_schema.rs)：本报告引用的测试与 pin。
