# Agent Note: RES-1 claim envelope 检查器 `--res1-check`

Status: implemented — 新增只读 `--res1-check <path>`，读 `res1-claim-1` 输出 `res1-check-1`，把 RES-1 设计 §3.3 的机械子集（必填结构、profile/grade cap、split role 与 digest 重叠、budget/verifier/VQ/VI、evidence_level、递归 d1/d2、日期、re-grade 方向与 defeater 结构）变成可复算的检查结果；不认证证据真实、不证明 grade 已挣得、不替代 owner 签署

## 背景

[RES-1 设计草案](../../../plans/2026-11-13-res1-design.md) §3.3 的 cap 矩阵此前只是设计规则，§3.3「执行状态」与 §10.2 明确写 `res1-claim-1` schema 与检查器尚未实现。`--res1-plan` 只算 planning 数值，`--audit-report` 只查 `res0` 报告字段自洽，都不能判断一份 `res1-claim-1` 的结构、cap、defeater 与 re-grade 是否机械自洽。P0 协议 EXP-04 把 schema/defeater/version/re-grade 校验器列为最便宜、且会约束其余实验卡报告格式的下一步。

## Decision

- 新增 `--res1-check <path>`，只读一份本地 `res1-claim-1` claim envelope，输出 `res1-check-1`。它不跑 suite、不调用模型、不联网、不写文件。
- 必填顶层：`schema_version`（必须 `res1-claim-1`）、`claim_id`、`claim_family`（`improvement`/`diagnostic`）、`profile`（`lite`/`full`/`external`）、`declared_grade`（`REJECT`/`UNSCORED`/C0-C4/D0-D2）、`measured_at`/`expires_at`（真实 `YYYY-MM-DD`）。必填对象 `change`（`case_id`、`baseline_digest`、`candidate_digest`、`diff_scope`、`mutation_kind`、`recursion_degree`、`impact_radius`、可选 `external_anchor` 与 `approval_grant`）、`splits[]`（`split_id`、`role`、`task_set_digest`、可选 `execution_role`）、`budget`（`design_match`、`usage_match`）、`verifier`（`vq_status`、`same_source`、`vi_level`）与 `evidence_level`。可选 `defeaters[]`、`re_grade`、`re_assessment`。
- Grade 全序按设计 §3.3：C 链 `REJECT ≻ UNSCORED ≻ C0 ≻ C1 ≻ C2 ≻ C3 ≻ C4`，D 链 `REJECT ≻ UNSCORED ≻ D0 ≻ D1 ≻ D2`；C 与 D 不可比，混写是 error。`effective_grade` 取 declared 与所有适用 cap 的最严重项，`caps[]` 逐项记录 dimension/cap/reason。
- 已实现的 cap：profile（Lite C1、Full C3、External C4，仅 improvement）；`evidence_level=mechanism_demo` C1；budget `design_match=false` C1、`usage_match=unknown` `UNSCORED`；verifier `same_source` C1、`vq_status=CONDITIONAL/UNMEASURED/REJECTED` C1、`vi_level=VI0/VI1/VI2b` C1、`VI2a` C2、`VI3` C3；split 缺 gate `UNSCORED`、缺 anchor C1、缺 transfer C2，gate/anchor 同 digest C1，transfer 与 gate/anchor 同 digest C2；`recursion_degree=d1` 无 external anchor 时 C1，d1 improvement 缺 `approval_grant` 是 `E_D1_NO_APPROVAL_GRANT`，`approval_mode` 非 `one_shot` 是 `E_D1_APPROVAL_MODE`，两者都追加 `change.approval_grant` 的 `REJECT` cap（`valid=false`、`effective_grade=REJECT`），`d2` `REJECT`。
- `claim_family=diagnostic` 不套任何 C 链 cap；`effective_grade` 只由 D 链与家族中立的 `REJECT`/`UNSCORED` 决定，并给 `W_DIAGNOSTIC_CAPS_NOT_MODELED`。这避免把 C1/C2 与 D0/D1/D2 做不可比的 min。
- `defeaters[]` 本轮只做结构：字段、枚举、重复 id、`target_ref` 的 RFC 6901 语法与可解析性、`kind`/`target_kind` 交叉校验、空字符串 evidence 拒绝。`defeater_summary` 统计 active/defeated/unresolved；defeater 不改变 `effective_grade`，报告固定写 `structural_only=true`。
- `re_grade` 必须同 family 且 `to` 不能高于 `from`；`re_assessment` 的 `evidence_refs` 必须是非空字符串数组；二者不能同时出现。
- CLI 只允许 `--json` 同伴；缺值、多余 positional 与任何其他 flag 混用退出 2；文件缺失、坏 JSON、未知 schema、必填/类型/枚举错误与 `valid=false` 退出 1；`valid=true` 退出 0。人类摘要给 valid、declared/effective、caps 数与 findings 数。
- 报告固定 caveats：`mechanical_only`、`defeater structural_only=true`、`not an owner signature`、`full RES-1 cap matrix not implemented`。`valid=true` 只表示本轮机械规则没有 error finding，不代表证据真实或 grade 已挣得。

## 备选

- 用 JSON Schema 2020-12 或 SHACL 做完整校验：需要引入依赖或 RDF 投影，且序关系/时间关系仍要外置检查器；本轮用 Rust 手写检查器，保持离线、确定性与零新依赖。否决。
- 一次实现完整 §3.3 矩阵：contamination、judge、`verification_budget`/`impact_radius`、C4、M2 映射都还没有稳定的输入字段；一次做完会把未签署的 draft 规则固化成代码。先做机械子集，其余留 caveat。否决完整版。
- 只在库内提供函数、不加 CLI：无法被实验卡和人工复核直接使用；CLI 与 `--res1-plan` 同构，成本低。否决。
- 让 defeater 直接改变 grade：没有实现 grounded 语义，任何简化都会发明一套未签署的规则；本轮只做结构并明确 structural-only。否决。

## 后果

- 仓库现在可以用 `--res1-check` 对一份 `res1-claim-1` 做机械检查，并得到 declared/effective、caps、findings、defeater 计数与 re-grade 方向；`tests/res1_check.rs` 116 项覆盖合法 C1/C2/C3、各 cap、日期、re-grade、defeater、lineage/anchor、CLI 退出码与 JSON shape。
- S1 golden 资产已落在 `tests/res1_golden.rs`：7 个表驱动测试，17 negative / 11 boundary / 15 positive 主 vector、24 条 profile vector、74 条 re-grade 有序转移；它只固定当前 mechanical checker 的行为，不等于 S1 canonical schema 已冻结。
- 它仍不是完整 §3.3 矩阵：contamination、judge、`verification_budget`/`impact_radius`、C4、population/context/metric/horizon/scope 的十元组字段与 M2 映射未建模；`valid=true` 不能当 C2/C3 证据，也不能当 owner 签署。
- 设计稿 §3.3/§3.7/§10.2 的「尚未实现」表述已按机械子集更新；完整 schema 与检查器仍待后续 S1 验收。
- 检查器不改变任何 grade、ledger 或报告；它只回答「这份 claim envelope 在本轮机械规则下是否自洽」。
- S5 状态：`--res1-check` 现已追加单 claim 内的 lineage/generation 身份检查与 anchor 不可选检查（`E_LINEAGE_PARENT`/`E_LINEAGE_ROOT_PARENT`/`E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK`，可选 `change.generation`/`change.parent_claim_id`/`splits[].selection_eligible`/`splits[].feeds_mutation_feedback`），报告新增 `lineage` 段并追加 `lineage_parent_not_resolved=true`、`anchor_selection_checked=true` 两条 caveat；父 claim 不加载（`parent_resolved=false`），这些规则只做 mechanical check，不改变 `effective_grade`、不打开 C4。规范化只序列化偏离语义默认值的字段（`generation=0`、`feeds_mutation_feedback=false`、`selection_eligible` 的 role 默认），因此不含新字段的旧 claim 的 `request_digest` 保持不变；S5 仍只是单 claim 身份检查，不是跨代链或父 claim 审计。
- S2 anchor 状态：`--res1-check` 已加入 opt-in 的 anchor 阈值切片。claim 可选顶层 `anchor`（`split_refs` + `non_inferiority`：prereg、`min_anchor_n`、`margin_pp`、固定 `direction=degradation_is_positive`、`method`、`rule`、point/upper/lower、`regression_events`），split 可选 `measured_n`/`task_count`/`freeze_state`/`frozen_at`/`freeze_receipt`/`same_code_count`/`provenance_class`/`exposure_status`/`disjoint_from`/`evaluation_points`。阈值全部从 claim 读取，代码不写死 5/10/29/59；`anchor` 存在时按 claim 阈值做覆盖（`count < min_anchor_n` → C1）、冻结（`freeze_state`/`frozen_at`/`freeze_receipt.recorded_at` 缺失或晚于 `measured_at` → C1）、`task_count` 覆盖不变量（`E_ANCHOR_TASK_COUNT`）、same-code、provenance、exposure、disjoint（gate/train/confirmation/非 anchor sealed → C1，transfer → C2；未解析目标 → `W_ANCHOR_DISJOINT_REF` + C1，stale `checked_digest` → `W_ANCHOR_DISJOINT_STALE` + C1；anchor 之间允许互相重叠）、anchor 与 train/confirmation/非 anchor sealed 共享 `task_set_digest`（即使没有 `disjoint_from`）→ C1、单臂与 point/upper 回归检查（解析期要求 `lower_bound_pp <= point_estimate_pp <= upper_bound_pp`，`point>margin` 或 `point_or_upper_rejects` 下 `upper>margin` → `E_ANCHOR_REGRESSION` + REJECT；`point_only_rejects` 下仅 upper 越界 → C1/direction_only），exact 方法的 `regression_events` 不得超过覆盖数（`E_ANCHOR_EVENTS`）。`anchor` 缺失且声明 C2+ 时只加 `W_ANCHOR_NOT_MODELED` warning、不改变 `effective_grade`；这是 owner 签署前的 opt-in 边界。诊断 claim 不接收 C 链 anchor cap，anchor warning 会注明 C cap 未应用、只作 scope 说明。报告新增可选 `anchor` 段（count/min/margin/method/rule/status/caps）并追加 `anchor_checks_opt_in=true`、`anchor_thresholds_from_claim=true` 两条 caveat；新字段只在偏离语义默认时进入规范化，旧 claim 的 `request_digest` 保持不变。`tests/res1_check.rs` 增至 116 项，`tests/res1_golden.rs` 新增 15 条 S2 anchor vector。它仍只是机械检查，`prereg`/receipt/digest 的真实性、非劣检验本身与 owner 签署都未验证。

- 2026-11-15 claim schema 落盘状态：`--res1-check` 的 d1 缺 Grant 或 `approval_mode` 非 `one_shot` 现在除 `E_D1_NO_APPROVAL_GRANT`/`E_D1_APPROVAL_MODE` error 外，还在 `cap_findings` 的 improvement 分支追加 `change.approval_grant` 维度的 `REJECT` cap；`valid` 仍为 false，`effective_grade` 封到 `REJECT`（`CapReport{cap:"REJECT"}` 与 d2 同形）。dimension 刻意不复用 `change.recursion_degree`：同一 claim 里该维度已有一条 C1 cap，复用会让 `.find()` 读到 C1。schema 文件是 `packages/orsi-eval-demo/schemas/res1-claim-1.schema.json`（draft 2020-12，根 active、`$defs/canonical_claim` 不被引用），正例 fixture 是 `packages/orsi-eval-demo/tests/fixtures/res1_claim_v0.json`，结构断言在 `packages/orsi-eval-demo/tests/res1_schema.rs`（`$schema`/`$id`、根 12 项 required、profile 三值、各嵌套 required、对象闭合、`$ref` 闭包、pending 字段不进 required、fixture 过 checker 与 digest 稳定、根 required 漂移闸门、四个原始负例，以及 null parity、canonical 覆盖、budget 共享定义与 pending 字段声明）。schema 只校验结构，cap/digest/真实日历/排序仍由 checker 负责；根是 checker 今天接受的 active 形状（可选字段的显式 null 等同缺省），canonical 目标在 `$defs` 并已补齐 active 根全部 envelope 字段、同族条件规则与 C2+ `design`/`actual_usage` 必填，owner 签署后才切根。`tests/res1_schema.rs` 现有 21 项，新增可选字段 null 与 checker 的 parity、canonical 覆盖、budget 共享 `$defs` 与 pending 字段声明。

## 相关

- [RES-1：change-centric RSI/Agent 评测标准（设计草案）](../../../plans/2026-11-13-res1-design.md)
- [RES-1 P0 协议](../../../research/2026-11-13-res1-p0-protocol.md)
- [RES-1 决策计算器笔记](2026-11-13-res1-decision-calculator.md)
- [评测器 README（`--res1-check` 输入输出与示例）](../../../../packages/orsi-eval-demo/README.md)
- [res1_check 实现](../../../../packages/orsi-eval-demo/src/res1_check.rs)
- [res1_check 测试](../../../../packages/orsi-eval-demo/tests/res1_check.rs)
