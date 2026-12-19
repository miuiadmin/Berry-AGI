# Agent Note: RES-1 system schema-only 切片

Status: implemented — 在 `$defs/canonical_claim` 与 `$defs/canonical_budget` 登记九个 pending 字段，新增 checker-neutral 与 canonical-valid 两份 system fixture、六个结构测试与旧 fixture 的 pinned digest；状态词表保持六值，active 根、checker 与旧 digest 不变，字段语义与 ADR 归属仍未签

## 背景

[系统级 RSI 参考证据深挖](../../../research/2026-11-15-system-rsi-reference-deep-dive.md) §4 给出最小 schema-only 切片：loop 身份、iteration outcome、condition binding 与 run variance 在 claim schema 里不可见，只能写散文；[系统级 RSI profile](../../../research/2026-11-15-system-level-rsi-profile.md) §3 同时把 `system_bundle`、`potential_metric` 与 contamination probe 枚举列为未签或与现有共享定义冲突。本轮按报告 §4 只做 canonical-only 字段，不切根、不加 checker cap。

## Decision

- 在 `packages/orsi-eval-demo/schemas/res1-claim-1.schema.json` 的 `$defs/canonical_claim.properties` 新增 `loop_id`、`intervention_id`、`loop_context_digest`、`feedback_from_claim_ids`、`iteration_outcome`、`condition_binding`，在 `$defs/canonical_budget.properties` 新增 `run_count`、`seeds`、`seed_namespace`；九个字段全部可选，都不进 active 根 `required`。
- 九个字段与 `$defs/iteration_outcome`、`$defs/condition_binding` 都标 `x-orsi-status: pending_m2`。状态词表保持六值；报告 RD-04 提议的第七值 `pending_m3` 未签，因此不进入 schema 与测试常量，M2/M3 ADR 归属只写在系统级 profile §3 的 disposition 表里。新增闭合 `$defs/iteration_outcome`（`outcome` 六值，`reason`/`hypothesis`/`superseded_by` 可选）与 `$defs/condition_binding`（`condition_digest` 必填，`base_model`/`post_training_condition` 可选）。`condition_binding` 只存 digest 视图与后训练条件，不复制 `model_id`/`model_revision`/`tokenizer_profile_hash`/`price_version`，这些字段的唯一家仍是 `$defs/design` 与 `context.model_binding`。
- 新增两份 fixture。`packages/orsi-eval-demo/tests/fixtures/res1_claim_system_v0.json` 保留 active 根的 budget 旧值（布尔 `design_match`、`usage_match: known`），只证明新增字段不改变 `request_digest`，是 checker-neutral fixture；`packages/orsi-eval-demo/tests/fixtures/res1_claim_canonical_loop_v1.json` 使用 canonical 预算枚举（`design_match: not_checked`、`usage_match: not_checked`）并补 `base_model`，用于 canonical target 的结构与枚举断言，active 根 checker 会拒绝它。两份 fixture 顶层都是 18 键、budget 都是 5 键。
- `tests/res1_schema.rs` 新增六个结构测试：五个 `canonical_loop_*` 断言字段声明与 optional、active 根不含新字段、共享 `change`/`context` 键集不变、checker-neutral fixture 形状与 checker 中立、状态词表与 pending 标记；另加 `canonical_fixture_uses_canonical_budget_enums_and_declared_shape`，断言 canonical fixture 的 `design_match`/`usage_match` 取 canonical 枚举值且不在 active 枚举内，并断言 active checker 拒绝它。
- `fixture_digest_is_lowercase_hex_and_ignores_schema_only_fields` 现在显式钉住 `res1_claim_v0.json` 的 `request_digest` 为 `a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80`；fixture 值改动不能再同时通过形状测试与相对 digest 相等测试。
- fixture 复用现有 `claim_id=res1-c1-fixture-001` 与全部已知字段；checker 忽略 schema-only 字段，因此 `valid=true`、`effective_grade=C1`、`caps` 只有 `profile -> C3`、`defeater_summary` 为默认值、`lineage.generation=0` 且 `request_digest` 与旧 fixture 相同。

## 备选

- 同时切 active 根：会把未签的 M3 loop 身份、iteration outcome 枚举与 BudgetContract run 方差字段变成现行接受语言；切根是独立的 MINOR/MAJOR 变更。否决。
- 先加 `run_count<3` 的 C1 cap 或 `seeds` 缺失 cap：阈值与生效范围未签，且报告 §4.5 明确本批不加 cap。否决。
- 把 `system_bundle`、`potential_metric`、`project_id` 一起写入 canonical：`system_bundle`/`component_scope` 要改被两个根共用的 `$defs/change`，`potential_metric` 没有参考实现，`project_id` 的 population digest 语义未签，contamination probe 枚举属 S2。否决。
- 新建第二套成员列表或第三套 Grant 来表达 loop 与批准：`change.bundle_members`、`$defs/approval_grant` 与 `contamination` 已是唯一家；本批只加 canonical 视图字段，不复制这些结构。否决。
- 把新字段标 `pending_m3`：会引入 RD-04 未签的第七个状态值，且 profile §3 的 disposition 表已用 `pending_m2`（M3 ADR）记录同一归属；未签前不扩词表。否决。

## 后果

- active 根 `required`/`properties`、`profile` enum、`budget_active` 与 `verifier` 形状不变；`--res1-check` 不读新字段，旧 `res1_claim_v0.json` 的 digest `a1e0a3fc…` 与报告行为不变，该 digest 已被测试钉住。
- `res1_claim_system_v0.json` 能通过 `--res1-check`，但这只证明 checker 中立，不证明 active 根 schema 验证了它；`res1_claim_canonical_loop_v1.json` 只证明 canonical target 的字段形状与枚举，active checker 会拒绝它。测试注释、README 与 profile §10 都按此口径写。
- `loop_id`/`intervention_id` 等字段仍无 owner 签署的语义：RD-01 的命名形状、RD-02 的 ADR 归属、RD-06 的 `seeds` 语义与 RD-07 的 `run_count<3` cap 都未签；本切片只登记结构，不产生强制规则。
- 九个字段都标 `pending_m2`；状态词表仍是六值，`pending_m3` 没有进入 schema 或测试常量。M3 ADR 签署前，这些字段都不是 fail-closed 标准。

## 复审修订

两位审查者指出：原 fixture 被称作 canonical system fixture，却使用 active 根的 budget 旧值，按 `$defs/canonical_budget` 会失败；`condition_binding` 复制了 `model_revision` 与 `tokenizer_profile_hash`；`pending_m3` 是未签的第七个状态值；旧 fixture digest 没有 pinned 常量；报告 §4.3 的 fixture 路径在仓库里不存在。本批按以下方式闭合：

- fixture 拆成 checker-neutral 的 `res1_claim_system_v0.json` 与 canonical-valid 的 `res1_claim_canonical_loop_v1.json`；后者使用报告 §4.3 已写的文件名，报告路径不再是死链。
- `condition_binding` 只保留 `condition_digest`、`base_model`、`post_training_condition`，不再复制 `model_revision`/`tokenizer_profile_hash`。
- 状态词表回到六值，九个字段统一 `pending_m2`；profile §3 的 `pending_m2`（M3 ADR）与 `m2_extension` 是 disposition 分类，不是 `x-orsi-status` 值，二者在 profile §10 交叉说明。
- `res1_claim_v0.json` 的 `request_digest` 写进 `LEGACY_FIXTURE_REQUEST_DIGEST` 常量并由测试断言。

## 相关

- [系统级 RSI 参考证据深挖](../../../research/2026-11-15-system-rsi-reference-deep-dive.md)
- [系统级 RSI 的 claim 轮廓](../../../research/2026-11-15-system-level-rsi-profile.md)
- [RES-1 设计](../../../plans/2026-11-13-res1-design.md)
- [schema](../../../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)
- [system fixture（checker-neutral）](../../../../packages/orsi-eval-demo/tests/fixtures/res1_claim_system_v0.json)
- [canonical fixture](../../../../packages/orsi-eval-demo/tests/fixtures/res1_claim_canonical_loop_v1.json)
- [结构测试](../../../../packages/orsi-eval-demo/tests/res1_schema.rs)
- [RES-1 claim envelope 检查器笔记](2026-11-14-res1-check-validator.md)
- [评测器 README](../../../../packages/orsi-eval-demo/README.md)
