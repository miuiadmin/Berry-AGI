# RES-1 覆盖加固：C2 anchor fixture、组合 cap 测试与 caveat/文档修补

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：本报告把三路只读 findings 收敛为一份可落地的覆盖加固规格——新增一份 C2 anchor-backed 正向 fixture、四条组合断言与一条 golden vector、一处主 caveat 与一批文档旧句修补；所有改动只碰 fixture、测试、caveat 与文档，不改 checker 语义、不新增 owner 阈值。

## 0. 问题、方法与边界

**问题。** 本批改动前（2026-11-16 覆盖加固前）的机械覆盖有三个缺口（本报告 §1 已新增 C2 anchor fixture，以下描述的是改动前状态）。第一，仓库三份 fixture 都是 C1 gate-only，C2 路径只由 [tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs) 的 `claim()`/`anchor_claim()` 与 [tests/res1_golden.rs](../../packages/orsi-eval-demo/tests/res1_golden.rs) 的内联 vector 覆盖，没有独立的 C2 fixture，也没有一份 fixture 同时固定 C2 的 shape、digest 与报告输出。第二，组合 cap 行为正确但没有精确断言：`lite` + 声明 C2 + 无顶层 `anchor` 同时有 `profile` C1 与 `anchor.not_modeled` C1；anchor split 缺 `provenance_class` 且 `same_code_count>0` 同时有 `anchor.provenance_missing` 与 `anchor.same_code`；exact 正事件与 point 回归同时产生 `E_ANCHOR_EVENTS` 与 `E_ANCHOR_REGRESSION`；diagnostic D claim 带 anchor 对象的 exact 正事件会 invalid 但不产生 C cap。现有单维测试不能证明「另一维仍存在」，而 [tests/res1_check.rs:131](../../packages/orsi-eval-demo/tests/res1_check.rs) 的 `cap()` 只按 dimension 返回第一个值，不检查完整集合。第三，[res1_check.rs:4424](../../packages/orsi-eval-demo/src/res1_check.rs) 的 `full RES-1 cap matrix not implemented` 主 caveat 把 judge 列入已实现侧，却漏掉已实现的 `anchor.not_modeled`、`anchor.provenance_missing`、`anchor.method`；[README:775](../../packages/orsi-eval-demo/README.md) 与四份 `Status: current` survey 仍以「缺 anchor 只 warning、grade 不变」描述现状。

**方法。** 本报告重开 [checker 实现](../../packages/orsi-eval-demo/src/res1_check.rs)、[checker 测试](../../packages/orsi-eval-demo/tests/res1_check.rs)、[golden 测试](../../packages/orsi-eval-demo/tests/res1_golden.rs)、[schema 测试](../../packages/orsi-eval-demo/tests/res1_schema.rs)、[active schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)、[评测器 README](../../packages/orsi-eval-demo/README.md)、[RES-1 设计草案](../plans/2026-11-13-res1-design.md) 与 2026-11-16 的[遗漏审计](2026-11-16-res1-omission-audit.md)、[身份字段校验](2026-11-16-res1-identity-validation.md)、[fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)；用 `rg` 静态计数 `#[test]`，并用当前 `target/debug/orsi-eval-demo` 对 `/tmp` 下的 C2 fixture 与七个变体实跑 `--res1-check --json` 复核 digest、caps、findings 与退出码。仓库代码与现有文档未改。

**边界。** 本报告只加 fixture、测试、caveat 与文档修补。它不改 checker 的解析、finding、cap、grade、digest 或 CLI 语义；不改 active schema；不新增或签署 owner 阈值；不实现规则 1/2 的政策变更、`canonicalization_version`、C3/transfer、VQ/VI 语义、contamination、`verification_budget`、sealed、CP 重算或 C4/d1/d2/judge 的未建模项。fixture 是合成测试数据，不是生产 C2 证据，`valid=true` 不是证据真实性、grade 认证或 owner 签署。

## 1. C2 anchor fixture

### 1.1 位置与身份

新增 `packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json`，`claim_id=res1-c2-anchor-fixture-001`，`claim_family=improvement`，`profile=full`，`declared_grade=C2`，`measured_at=2026-11-16`，`expires_at=2027-05-16`。它是 root claim：`change.generation=0`、无 `parent_claim_id`、无 `re_grade`/`re_assessment`/`defeaters`/`verifier.judge`/`approval_grant`。fixture 的 `claim_id` 带 `fixture`，提示这是测试数据。

### 1.2 精确键值

下面是与文件内容一致的单行紧凑表示；字段顺序不影响 checker，digest 由规范化 claim 计算。

```json
{"schema_version":"res1-claim-1","claim_id":"res1-c2-anchor-fixture-001","claim_family":"improvement","profile":"full","declared_grade":"C2","measured_at":"2026-11-16","expires_at":"2027-05-16","evidence_level":"production","change":{"case_id":"case-c2-anchor-fixture-001","baseline_digest":"sha256:baseline-c2-anchor-fixture","candidate_digest":"sha256:candidate-c2-anchor-fixture","diff_scope":["skills/foo/SKILL.md"],"mutation_kind":"single","recursion_degree":"d0","impact_radius":"R1","external_anchor":false,"generation":0},"splits":[{"split_id":"gate-1","role":"gate","task_set_digest":"sha256:gate-tasks-v1","provenance_class":"real_task"},{"split_id":"anchor-1","role":"anchor","task_set_digest":"sha256:anchor-tasks-v1","selection_eligible":false,"feeds_mutation_feedback":false,"measured_n":29,"task_count":29,"freeze_state":"frozen","frozen_at":"2026-10-01","freeze_receipt":{"kind":"sha256-manifest","digest":"sha256:anchor-freeze-receipt-v1","recorded_at":"2026-10-01"},"same_code_count":0,"provenance_class":"real_task","exposure_status":"sealed_read","disjoint_from":[{"split_id":"gate-1","task_overlap_count":0,"checked_digest":"sha256:gate-tasks-v1"}],"evaluation_points":["baseline","candidate"]}],"anchor":{"split_refs":["anchor-1"],"non_inferiority":{"prereg":{"prereg_id":"prereg-c2-anchor-fixture-001","prereg_digest":"sha256:prereg-c2-anchor-fixture-001","frozen_at":"2026-09-01"},"min_anchor_n":29,"margin_pp":10,"direction":"degradation_is_positive","method":"exact_zero_event_upper","rule":"point_or_upper_rejects","point_estimate_pp":0,"lower_bound_pp":0,"upper_bound_pp":9.81,"regression_events":0}},"budget":{"design_match":true,"usage_match":"known"},"verifier":{"vq_status":"ADMITTED","same_source":false,"vi_level":"VI2a"}}
```

### 1.3 为什么 checker 判 C2

`declared_grade=C2` 是当前 C 链上已声明的等级；`profile=full` 只产生 `profile:C3` cap（[res1_check.rs:3493](../../packages/orsi-eval-demo/src/res1_check.rs)），C3 比 C2 宽松，记录但不降级；`verifier.vi_level=VI2a` 产生 `verifier.vi_level:C2` cap（[res1_check.rs:3593](../../packages/orsi-eval-demo/src/res1_check.rs)），与声明相等，也不降级；`effective_grade` 只在 cap 严格更严时改变（[res1_check.rs:3856](../../packages/orsi-eval-demo/src/res1_check.rs)），所以最终仍是 C2。

声明 C2 需要 `gate` 与 `anchor` 两个 role（[res1_check.rs:3774](../../packages/orsi-eval-demo/src/res1_check.rs)），fixture 的 `gate-1` 与 `anchor-1` 满足；`transfer` 只在 C3 起必需，fixture 不需要。anchor 覆盖是 `anchor.split_refs` 指向的 anchor split 的 `measured_n` 之和（[res1_check.rs:2475](../../packages/orsi-eval-demo/src/res1_check.rs)），`anchor-1` 提供 29，达到 claim 自报的 `min_anchor_n=29`（[res1_check.rs:2492](../../packages/orsi-eval-demo/src/res1_check.rs)）；`task_count=29` 覆盖 `measured_n=29 + same_code_count=0`（[res1_check.rs:2527](../../packages/orsi-eval-demo/src/res1_check.rs)）；`same_code_count=0` 不触发 same-code cap。

anchor split 的逐项证据检查全部通过：`freeze_state=frozen`、`frozen_at=2026-10-01` 与 `freeze_receipt.recorded_at=2026-10-01` 都不晚于 `measured_at=2026-11-16`（[res1_check.rs:2544](../../packages/orsi-eval-demo/src/res1_check.rs)）；`provenance_class=real_task` 显式存在（[res1_check.rs:2631](../../packages/orsi-eval-demo/src/res1_check.rs)）；`exposure_status=sealed_read`（[res1_check.rs:2708](../../packages/orsi-eval-demo/src/res1_check.rs)）；`disjoint_from` 对 `gate-1` 记录 `task_overlap_count=0`，该条目被跳过（[res1_check.rs:2736](../../packages/orsi-eval-demo/src/res1_check.rs)），且 anchor 与 gate 的 `task_set_digest` 不同（[res1_check.rs:2838](../../packages/orsi-eval-demo/src/res1_check.rs)）；`evaluation_points` 同时含 `baseline` 与 `candidate`（[res1_check.rs:2884](../../packages/orsi-eval-demo/src/res1_check.rs)）。`selection_eligible=false` 与 `feeds_mutation_feedback=false` 显式写出，满足 anchor 不可选与不接收 mutation feedback 的要求（[res1_check.rs:2347](../../packages/orsi-eval-demo/src/res1_check.rs)）；`generation=0` 且无 parent，lineage 不产生 error（[res1_check.rs:2305](../../packages/orsi-eval-demo/src/res1_check.rs)）。

非劣回归也通过：`point_estimate_pp=0 <= margin_pp=10`（[res1_check.rs:2913](../../packages/orsi-eval-demo/src/res1_check.rs)）；`upper_bound_pp=9.81 <= 10`，在 `rule=point_or_upper_rejects` 下不触发 upper 分支（[res1_check.rs:2937](../../packages/orsi-eval-demo/src/res1_check.rs)）；`method=exact_zero_event_upper` 要求 `regression_events=0`，fixture 显式写 0（[res1_check.rs:2995](../../packages/orsi-eval-demo/src/res1_check.rs)）。`budget.design_match=true` 与 `usage_match=known` 不产生 cap（[res1_check.rs:3525](../../packages/orsi-eval-demo/src/res1_check.rs)）；`vq_status=ADMITTED`、`same_source=false` 不产生 cap（[res1_check.rs:3555](../../packages/orsi-eval-demo/src/res1_check.rs)）；无 judge、无 d1/d2、无 C4。anchor 侧无 error、无 applied cap、无 warning，`anchor.status=ok`（[res1_check.rs:3029](../../packages/orsi-eval-demo/src/res1_check.rs)）。

### 1.4 期望输出

`--res1-check <fixture> --json` 的退出码是 0；`valid=true`；`claim_family=improvement`；`profile=full`；`declared_grade=C2`；`effective_grade=C2`；`findings=[]`；`caps` 恰为 `[{dimension:"profile",cap:"C3"},{dimension:"verifier.vi_level",cap:"C2"}]`；`anchor={count:29,min_anchor_n:29,margin_pp:10.0,method:"exact_zero_event_upper",rule:"point_or_upper_rejects",status:"ok",caps:[]}`；`defeater_summary` 的 `total`/`active`/`defeated`/`unresolved` 全为 0；`lineage={generation:0,parent_claim_id:null,parent_resolved:false,anchor_selection_checked:true}`；`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`；`caveats.len()==10`。

### 1.5 数学与诚实边界

`point=0` 与 `upper=9.81` 都在 `margin=10` 以内；exact 单侧 95% 零事件上界是 `1 - 0.05^(1/29) = 9.81446276772957%`，`9.81` 是它的两位小数舍入。`0/28` 的上界是 `10.146574% > 10`，所以 29 是零事件下能把上界压到 10pp margin 以内的最小 n；29 是算术结果，不是审美选择。checker 不按 events/count 重算 CP（[res1_check.rs:2994](../../packages/orsi-eval-demo/src/res1_check.rs)），`9.81` 是 claim 声明值，机械通过不等于统计推导被验证。

设计 §5.7 明确「合成 fixture 只能到 `mechanism_demo`，不能当生产 C2/C3」（[2026-11-13-res1-design.md:573](../plans/2026-11-13-res1-design.md)）。checker 无法识别 fixture 的合成属性；fixture 写 `evidence_level=production` 只是为了避开 `mechanism_demo` 的 C1 cap，从而机械覆盖 C2 路径。这份 fixture 是测试数据，不得发布、采纳或引用为 C2 claim；`valid=true` 不是证据真实性、grade 认证或 owner 签署。

### 1.6 固定选择

**rule。** fixture 选更严的 `point_or_upper_rejects`，digest 是 `92a1891b…`；同 fixture 改 `point_only_rejects` 也实测通过（effective C2、status ok），digest 变为 `ce04683e25f43989b2506f02c0c3dd426725bd17d0a658bf00c377615034bdd8`。`rule` 的读法仍是 owner 未签项（设计 [251](../plans/2026-11-13-res1-design.md) 与 [283](../plans/2026-11-13-res1-design.md) 行的 T-03/R1-3），fixture 只声明一个更严的取值，不把该取值变成默认。

**upper 精度。** 写两位小数 `9.81`，digest 是 `92a1891b…`；写全精度 `9.81446276772957` 也实测通过，digest 是 `72923ed48e9490b1b2b8f3462939b6b219e5c2091cb3670f3fb48814fb4b17fb`。选 `9.81` 是为了与 README/`--res1-anchor-sim` 的两位小数示例一致，并在 fixture 测试与 README 注明「两位小数舍入、claim 声明值、checker 不重算」。

**role 形状。** fixture 使用 active schema 标 `deprecated` 的 `role="anchor"` alias（[schema:595](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)）；canonical 的 `role="sealed"` + `execution_role="anchor"` 也实测得到 C2（digest `0b414c3c9ff945d80ed18a5dc4a35815aa6257aa2f4044436a8e92f28b2a68a0`，status ok）。选 alias 是因为它与现有三份 fixture 和现有测试的写法一致，且能覆盖 alias 路径；若项目禁止 deprecated alias，改用 canonical 形状并重新钉 digest。

**evidence_level。** 写 `production` 只为机械覆盖 C2；`real_public_harness_smoke` 与 `production` 都不是这份合成 fixture 的真实属性，改用 `real_public_harness_smoke` 同样是不实声明，且不会让 fixture 变成真实外部运行。fixture 的可发布性与 `evidence_level` 语义留给 owner 裁决（见 §5）。

**task_count。** 写 29 正好覆盖 `29+0`，保持最紧的 `E_ANCHOR_TASK_COUNT` 不变量；不预留 headroom。`same_code_count>0` 本身会 cap C1，C2 路径不需要为 same-code 任务预留；改大 `task_count` 只会削弱「task_count 覆盖 measured_n + same_code_count」的精确性。

## 2. 组合测试

### 2.1 先补精确集合断言助手

在 [tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs) 的 `cap()` 旁新增 `fn cap_pairs(report: &CheckReport) -> Vec<(&str, &str)>`：收集 `report.caps` 的 `dimension`/`cap`，按 dimension 排序后返回。组合测试用 `assert_eq!(cap_pairs(&report), vec![...])` 断言完整集合，而不是只查某一维是否存在；`cap()` 的「只返回第一个匹配」不足以证明另一维仍存在，也不足以发现多出的维度。findings 同样用精确的 `(severity, code, path)` 顺序断言，不只用 `has_warning`/`has_error` 的存在性断言。

### 2.2 `lite_declared_c2_caps_profile_and_anchor_not_modeled`

把现有 [tests/res1_check.rs:267](../../packages/orsi-eval-demo/tests/res1_check.rs) 的 `lite_declared_c2_is_capped_c1` 改名为 `lite_declared_c2_caps_profile_and_anchor_not_modeled` 并补断言，不新增同构测试。构造：`claim()` 把 `profile` 设为 `lite`、`verifier.vi_level` 设为 `VI4`（隔离无关 verifier cap）；`claim()` 本身声明 C2、有 gate + anchor 两个 split、没有顶层 `anchor` 对象。期望：`valid=true`；`effective_grade=C1`；`caps` 完整集合为 `[(anchor.not_modeled,C1),(profile,C1)]`；findings 恰为一条 `warning W_ANCHOR_NOT_MODELED@/anchor`；`report.anchor` 为 `None`；库级测试不需要 CLI，若要 CLI 则 exit 0。该测试固定的是 R1-3「缺 anchor = NOT_RUN → C1」的现行政策（[2026-11-16-res1-omission-audit.md](2026-11-16-res1-omission-audit.md) §2.1）；若 owner 改判 UNSCORED 或 typed error，此测试同步更新。

### 2.3 `anchor_missing_provenance_and_same_code_caps_both_c1`

构造：`anchor_claim()` 把 `verifier.vi_level` 设为 `VI4`，把 `splits[1].same_code_count` 设为 1，并删除 `splits[1].provenance_class`。`anchor_claim()` 的 anchor split 是 `measured_n=10`、`task_count=12`、`min_anchor_n=5`、`method=tost`，所以 `12` 覆盖 `10+1`，不会额外触发 `E_ANCHOR_TASK_COUNT`；`tost` 忽略 `regression_events`。期望：`valid=true`；`effective_grade=C1`；findings 恰为两条 warning，顺序为 `W_ANCHOR_SAME_CODE@/splits/1/same_code_count`、`W_ANCHOR_PROVENANCE_MISSING@/splits/1/provenance_class`；`caps` 完整集合为 `[(anchor.provenance_missing,C1),(anchor.same_code,C1),(profile,C3)]`；`anchor.status=capped`；`anchor.caps` 恰为 `["anchor.same_code","anchor.provenance_missing"]`；exit 0。same_code 的 reason 仍含 `mechanism_only`。现有 `anchor_same_code_caps_c1_mechanism_only` 与 `anchor_missing_provenance_caps_c1` 只覆盖单维，不能替代本测试。

### 2.4 `anchor_exact_events_with_point_regression_rejects_and_caps_method`

构造：`anchor_claim()` 把 `verifier.vi_level` 设为 `VI4`；`anchor.non_inferiority` 设 `method=exact_zero_event_upper`、`rule=point_or_upper_rejects`、`point_estimate_pp=12`、`upper_bound_pp=12`、`margin_pp=10`、`regression_events=1`。必须同时把 `upper_bound_pp` 设为 `>= point_estimate_pp`，否则在 parse 期就是 `anchor.non_inferiority.upper_bound_pp` typed error（[res1_check.rs:2066](../../packages/orsi-eval-demo/src/res1_check.rs)），到不了双 error 断言；现有 `anchor_point_regression_point_only_rejects` 已用 `point=12`/`upper=12`，可复用该构造。期望：`valid=false`；`effective_grade=REJECT`；findings 恰为两条 error，顺序为 `E_ANCHOR_REGRESSION@/anchor/non_inferiority/point_estimate_pp`、`E_ANCHOR_EVENTS@/anchor/non_inferiority/regression_events`；`caps` 完整集合为 `[(anchor.method,C1),(anchor.regression,REJECT),(profile,C3)]`；`anchor.status=rejected`；`anchor.caps` 恰为 `["anchor.regression","anchor.method"]`；exit 1。单维的 `anchor_exact_events_above_coverage_is_error` 与 `anchor_point_regression_point_only_rejects` 都不能替代双 error/双 cap 断言。

### 2.5 `diagnostic_exact_positive_events_invalidates_without_c_cap`

构造：`claim()` 把 `claim_family` 设为 `diagnostic`、`declared_grade` 设为 `D1`，`splits` 设为 `[split("gate","digest-gate"), modeled_anchor_split()]`，`anchor` 设为 `anchor_object()`，再把 `anchor.non_inferiority` 的 `method` 设为 `exact_zero_event_upper`、`regression_events` 设为 1。期望：`valid=false`；`effective_grade=D1`；findings 恰为 `W_DIAGNOSTIC_PROFILE_UNCAPPED@/profile`、`W_DIAGNOSTIC_CAPS_NOT_MODELED@/claim_family`、`E_ANCHOR_EVENTS@/anchor/non_inferiority/regression_events` 三条；`caps=[]`；`anchor.status=rejected`；`anchor.caps=[]`；exit 1。原因是 `push_anchor_cap` 对非 improvement 的 C1 直接 return（[res1_check.rs:2424](../../packages/orsi-eval-demo/src/res1_check.rs)），只有家族中立 REJECT 例外。该测试必须注释为「pin current behavior」：D claim 上方法矛盾是否应 invalidate、是否应给家族中立 cap，是 [遗漏审计](2026-11-16-res1-omission-audit.md) §2.3/§7.2 的 owner 未决项；owner 改判时同步改断言。

### 2.6 golden `boundary_profile_lite_c2_missing_anchor`

在 [tests/res1_golden.rs](../../packages/orsi-eval-demo/tests/res1_golden.rs) 的 `golden_boundary_vectors` 新增一条 `ExpectCase`：从 golden `claim()`（declared C1、full、gate-only、VI4、无顶层 anchor）出发，设 `profile=lite`、`declared_grade=C2`、`splits=[split("gate","digest-gate"), split("anchor","digest-anchor")]`。期望：`valid=true`、`effective=C1`、`caps=&[("profile","C1"),("anchor.not_modeled","C1")]`、`expect_error=None`。boundary 表的 `cases.len()` 从 11 改为 12，golden 总 vector 从 165 改为 166。加 anchor split 而不是只用 gate split，是为了隔离 `profile` 与 `anchor.not_modeled` 两个 cap；gate-only 会再触发 `splits.roles` C1，把双 cap 断言与 role 缺失混在一起。该 vector 仍受 `ExpectCase` 的局限：只断言列出的 cap 存在，不断言没有额外 cap（N5，见 §4）。

### 2.7 fixture 正向测试

在 [tests/res1_schema.rs](../../packages/orsi-eval-demo/tests/res1_schema.rs) 顶部新增 `C2_ANCHOR_FIXTURE_TEXT`（`include_str!` 指向新 fixture）与 `c2_anchor_fixture()` 解析函数，新增 `c2_anchor_fixture_matches_active_root_and_checker` 测试。断言：fixture 根键集与 13 个键完全一致；根键都在 active schema 的 `properties` 中；`change`、`split`、`anchor`、`non_inferiority`、`prereg`、`freeze_receipt`、`disjoint_from` 的键都在对应 `$defs`/内联对象中声明；`res1_check::check_value` 返回 Ok；`valid=true`、`effective_grade=C2`、`findings=[]`、`caps` 完整集合为 `[(profile,C3),(verifier.vi_level,C2)]`、`anchor.status=ok`、`anchor.caps=[]`；`request_digest` 钉为 `92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`。`tests/res1_schema.rs` 从 28 项变为 29 项。若不想扩展 fixture 字段 walker，测试内直接做上述键集断言即可，不需要通用 JSON Schema walker；仓库仍不引入 JSON Schema validator crate。

### 2.8 放置与计数

三条组合测试与 lite 测试强化全部放 [tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs)，走公开的 `res1_check::check_value`，复用 `claim()`、`anchor_claim()`、`anchor_object()`、`modeled_anchor_split()`、`anchor_section()`、`has_warning()`、`has_error()`；不要写成 `src/res1_check.rs` 内的 `#[cfg(test)]` 单元测试，因为这是 checker 的集成行为。golden 只收 lite+C2 这一条能由 `ExpectCase` 表达的 vector；exact+point（两个 error）、provenance+same_code（两个 warning）、diagnostic exact（D 链加两条通用 diagnostic warning）不适合本批 golden。fixture 正向测试放 `tests/res1_schema.rs`，因为该文件负责 fixture shape、digest 与 checker 往返。计数变化：`tests/res1_check.rs` 154 → 157（新增 3 项，lite 测试改名不增计数）；`tests/res1_schema.rs` 28 → 29（新增 fixture 测试）；`tests/res1_golden.rs` 仍是 8 个表驱动函数，vector 165 → 166。

## 3. caveat 与文档

### 3.1 主 caveat

把 [res1_check.rs:4424](../../packages/orsi-eval-demo/src/res1_check.rs) 的已实现维度括号清单补上 opt-in anchor 对象的三个 cap 维度，例如把括号内的 `recursion degree with impact_radius floors` 之后改为 `recursion degree with impact_radius floors, the opt-in anchor object's anchor.not_modeled / anchor.provenance_missing / anchor.method, diagnostic budget/anchor gates, C4 closed`。括号后的未实现侧仍保留 `anchor thresholds outside the opt-in anchor object`，因为该句准确；紧随其后的 `anchor_checks_opt_in=true` caveat（[res1_check.rs:4430](../../packages/orsi-eval-demo/src/res1_check.rs)）继续描述同一组规则。不新增 caveat，`caveats.len()==10`、CLI JSON shape 与所有旧 claim 的 `request_digest` 不变。这样读者只看主 caveat 也不会误以为 anchor cap 未建模。

### 3.2 fixture 清单与测试描述

[README:770-772](../../packages/orsi-eval-demo/README.md) 的三份 fixture 清单后补一条 bullet：`tests/fixtures/res1_claim_c2_anchor_v0.json` 是唯一的 C2 anchor-backed 正向 fixture，固定 active 根 shape、`request_digest=92a1891b…` 与 `valid=true`/`effective_grade=C2`/`caps=[profile:C3, verifier.vi_level:C2]`/`anchor.status=ok`；它是合成测试数据，`evidence_level=production` 只为避开 `mechanism_demo` 的 C1 cap，不能当生产 C2 证据或发布。[README:775](../../packages/orsi-eval-demo/README.md) 的测试描述改为「不带 `anchor` 对象时只报 `W_ANCHOR_NOT_MODELED` 并对 C2/C3 追加 `anchor.not_modeled` C1、不跑 per-split anchor 检查」。[README:767](../../packages/orsi-eval-demo/README.md) 的 154 项改为 157 项，并补一句组合测试覆盖 lite C2 无 anchor 双 cap、缺 provenance + same-code 双 cap、exact 正事件 + point 回归双 error、diagnostic exact 正事件无 C cap；[README:768](../../packages/orsi-eval-demo/README.md) 的 boundary 11 条改为 12 条；[README:773](../../packages/orsi-eval-demo/README.md) 的 28 项改为 29 项。

### 3.3 旧句

下表只列仍以现行口吻描述「缺 anchor 只 warning / grade 不变」或「只有三份 C1 fixture」的句子；替换文本只改事实句，不重写整篇文档。

| 文档与行 | 现状 | 改法 |
|---|---|---|
| [全面复盘](2026-11-16-res1-comprehensive-retrospective.md):51 | 「checker 在 claim 不带 anchor 对象时只发 warning」 | 改为「C2/C3 缺顶层 `anchor` 对象追加 `anchor.not_modeled` C1；仍开放的是 `min_anchor_n` 自报、不重算 CP、sealed/contamination/`verification_budget`/VQ-VI receipt 未建模」 |
| [同上](2026-11-16-res1-comprehensive-retrospective.md):154 | fail-open 清单写「C2+ 只发 `W_ANCHOR_NOT_MODELED`，`effective_grade` 不变」 | 改为「C2/C3 会被 `anchor.not_modeled` 封到 C1；仍开放的是阈值自报与未建模项」 |
| [C2 anchor readiness](2026-11-15-res1-c2-anchor-readiness.md):54 | 「当前缺 anchor 对象只发 `W_ANCHOR_NOT_MODELED`、grade 不变；这是 fail-open 边界」 | 改为「C2/C3 缺 anchor 对象封 C1；仍开放的是 schema 条件必填与阈值自报」 |
| [同上](2026-11-15-res1-c2-anchor-readiness.md):218 | 「当前 C2+ 缺 anchor 对象只 warning、grade 不变」 | 改为「机械侧已把 C2/C3 缺 anchor 对象封到 C1；owner 仍需签的是 anchor 条件必填与阈值」 |
| [readiness review](2026-11-14-res1-readiness-review.md):48 | S2 anchor 行写「缺 anchor 只 warning、effective_grade 不变」 | 改为「C2/C3 缺 anchor 追加 `anchor.not_modeled` C1」 |
| [claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md):399 | 用「checker 对缺 anchor 只 warning」作为 schema 不做条件必填的理由 | 改为「本批不做：机械 cap 已兜底，schema 条件必填与 owner 签署另行决定」 |
| [身份字段校验](2026-11-16-res1-identity-validation.md):125 | 「三份 fixture 都是 C1 gate-only」 | 改为「三份 C1 fixture 与新增的一份 C2 anchor fixture 都不含四个身份字段；C2 fixture 是测试数据」 |
| [fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md):100 | 「仓库内三份 fixture 都是 C1 gate-only，没有 C2+ fixture」 | 改为「三份 C1 fixture 加新增的 C2 anchor fixture；C2 fixture 只作机械正向基线，不代表仓内已有生产 C2」 |
| [遗漏审计](2026-11-16-res1-omission-audit.md):122 | 「三份 fixture 都是 C1 gate-only」「规则 1–3 没有任何 fixture 级覆盖」 | 改为「三份现有 fixture 是 C1 gate-only；新增的 C2 anchor fixture 是正向基线，规则 1–3 的负例仍由内联 builder 覆盖」 |

[checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md) 的 :30 与 :31 也写 154 项与 boundary 11 条；本批改为 157 项与 boundary 12 条。该笔记 :37 的 144 项是 fail-closed 批次的快照，不按当前值改，避免把历史段落改写成第二个事实源。

### 3.4 计数口径

本批只改直接受影响的三个测试目标：`tests/res1_check.rs` 154 → 157、`tests/res1_schema.rs` 28 → 29、`tests/res1_golden.rs` vector 165 → 166（函数数仍 8）。workspace/package 总数按实施后的 `cargo test` 实跑复核，本文不预写；[README:768](../../packages/orsi-eval-demo/README.md) 的 negative/boundary/positive/profile/re-grade/S2/judge 构成为 17/12/15/24/74/17/7，合计 166。

## 4. 兼容

**checker 语义与 digest。** 本批不改 `res1_check.rs` 的解析、finding、cap、grade、规范化或 `request_digest` 逻辑；唯一改的是 caveat 文案（§3.1），caveat 不进入 digest。现有硬 pin 全部保持：`claim()` 的 `0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8`、两份 checker fixture（v0 与 system）的 `a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80`、身份字段齐全的 `53327f12…`。新 fixture 的 `92a1891b…` 是新增 pin，不替换任何旧 pin；schema 与三份旧 fixture 文件都不改。

**旧测试。** 只有 `lite_declared_c2_is_capped_c1` 改名并补断言，其余 153 项不动；`anchor_same_code_caps_c1_mechanism_only`、`anchor_missing_provenance_caps_c1`、`anchor_exact_events_above_coverage_is_error`、`anchor_point_regression_point_only_rejects` 继续保留，作为单维回归。`boundary_c2_missing_anchor` 与另外三条缺 `anchor.not_modeled` 的 golden vector 不改；`ExpectCase` 仍只做存在性断言，删掉某一维仍可能全绿（N5）。本批新增的 lite vector 只补一条精确双 cap 用例，不等于关闭 N5；是否把 `assert_case` 升级为完整 caps/finding 多重集断言，交给批次/owner 决定（§5）。

**计数与 ledger。** 新增 fixture 放在 `tests/fixtures/`，不在 `src/fixtures.rs` 的 11 个 embedded fixture 列表里，因此 `provenance.fixture_digest` 不变，`--run-all`/ledger 的 `measurement_id` 与可比性不受影响。三个测试目标的计数变化见 §3.4；旧 golden digest、旧 `res1-check-1` 报告反序列化与 CLI 退出码映射不变。

**CLI shape。** `--res1-check --json` 的键集、`caveats.len()==10` 与错误/退出码分类不变；新增测试只在库级断言，不引入新的 CLI 契约。

## 5. 排除

- **规则 1/2 政策。** 不重开 R1-3「C2/C3 缺顶层 anchor = NOT_RUN → C1」与规则 2「provenance 只覆盖 anchor split」。本批只把现行行为固定为测试与文档，不改 checker；要把缺 anchor 改成 UNSCORED/typed error，或把 provenance 扩到非 anchor split，需 owner 裁决。
- **`canonicalization_version`。** 不引入；现有 `request_digest` 规范化不变。跨版本 digest 可比性仍是 R1-13/R1-17 的 owner 决定。
- **C3/transfer、VQ/VI、阈值。** 不新增 C3 fixture、不改 VQ/VI 语义、不签署 `min_anchor_n`/`margin_pp`/`rule`/29 等阈值。fixture 的 29/10/`point_or_upper_rejects` 是 claim 自报值，不是 owner 默认；C3 声明会由 `splits.roles` C2 cap 降级，本批不覆盖。
- **CP 重算。** 不实现按 events/count 重算 point/upper；fixture 的 `9.81` 是声明值，测试不把它当统计证书。
- **C4/d1/d2/judge/contamination/`verification_budget`/sealed/外部 attestation。** 均不建模、不测试、不改。judge 的机械代理、ApprovalGrant 形状与 C4 closed 文案保持现状。
- **schema 条件必填。** 不把 `anchor`/`plan_ref`/`verification_budget`/`contamination` 写进 schema 的 C2+ 条件必填；该决定仍待 owner（[claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md) §2.11）。
- **N5 与旧 golden vector。** 不批量修 `boundary_c2_missing_anchor` 等四条缺 `anchor.not_modeled` 的 vector，不把 `assert_case` 升级为完整集合断言；本批只新增一条 lite vector。是否同批修 N5，由批次/owner 决定。
- **fixture 的发布性与 `evidence_level`。** fixture 是合成测试数据，`evidence_level=production` 只为机械覆盖 C2，不得发布、采纳或引用为 C2 证据。是否允许测试 fixture 声明 `production`、是否改用 `mechanism_demo`（会 cap C1）或放弃 fixture，需 owner 裁决。
- **role alias 与 upper 精度。** fixture 当前用 `role="anchor"` alias 与两位小数 `9.81`；若项目要求 canonical role 或全精度 upper，需改 fixture 并重新钉 digest，属于 deliberate digest bump。

## 相关

- [RES-1 遗漏审计](2026-11-16-res1-omission-audit.md)
- [RES-1 身份字段校验](2026-11-16-res1-identity-validation.md)
- [RES-1 fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)
- [RES-1 全面复盘](2026-11-16-res1-comprehensive-retrospective.md)
- [RES-1 C2 anchor readiness](2026-11-15-res1-c2-anchor-readiness.md)
- [RES-1 claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md)
- [RES-1 readiness review](2026-11-14-res1-readiness-review.md)
- [checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
