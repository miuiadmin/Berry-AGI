# Agent Note: RES-1 schema 闭合第三批：defeater/re_grade/re_assessment 未知键与三个根字段形状门

Status: implemented — `--res1-check` 把 schema 已声明 `unevaluatedProperties: false` 的 `defeaters[]` 对象项、`re_grade`、`re_assessment` 在 parse 层闭合未知键，并给 schema 已声明但 checker 不消费的根字段 `transfer_edges`/`evidence_refs`/`plan_ref` 加 present 形状门；内容不读、不进 digest，不改 schema、caveat、grade 政策与 owner 未签面

## 背景

[机械加固后实施审计](../../../research/2026-11-16-res1-mechanical-hardening-verification.md) §13.5 登记了两类仍开放的 fail-open：`defeaters`/`re_grade`/`re_assessment` 的未知键未按 schema `unevaluatedProperties: false` 拒绝（拼错的扩展键被静默丢弃，claim 仍 C2 且 digest 与不带该键相同）；schema 声明但 checker 不读的根字段错类型被静默接受（`evidence_refs=5`、`plan_ref=5` 仍 C2，`transfer_edges` 完全不解析）。2026-11-17 收敛修复批次已用同一模式闭合 `verifier.judge`/`judge.calibration` 并给 `jvr`/`visibility_receipt_digest`/`supersedes` 加形状门；本批把该模式延伸到其余已声明容器，仍只做不需要 owner 签署的机械部分。实现见 [res1_check.rs](../../../../packages/orsi-eval-demo/src/res1_check.rs)，验证与计数见审计 §14。

## Decision

- `defeaters[]` 的每个对象项按 schema `$defs/defeater_active` 的八个声明键闭合：`defeater_id`/`kind`/`target_kind`/`target_ref`/`trigger`/`evidence_refs`/`resolution`/`status`。未知键是 parse 层 `CheckError::InvalidClaim`（字典序首个，pointer 按 RFC 6901 转义并带数组下标 `/defeaters/{index}/{key}`），CLI exit 1、只写 stderr、不产出报告与 digest。`status` 虽是 deprecated alias 仍是声明键；canonical target 的 `declared_status` 不在 active schema 声明内，按未知键拒绝。
- `re_grade` 按 `from`/`to`/`rule_version` 三键、`re_assessment` 按 `trigger`/`evidence_refs` 两键同样在 parse 层闭合，pointer 分别为 `/re_grade/{key}` 与 `/re_assessment/{key}`。
- 已知字段的语义校验与非对象形状保持原有 finding 路径不变（`E_DEFEATER_FIELD`/`E_REGRADE_FIELD`/`E_REASSESSMENT_FIELD` 等仍产出报告）：本批只加未知键拒绝，不做 error 级别迁移，避免改变已非法输入的报告面。
- 根字段形状门（present 非 null 才校验，absent 与 null 同 digest）：`transfer_edges` 必须是对象数组（schema `items: {type: object}`，逐项校验对象形状，pointer `/transfer_edges/{index}`）；`evidence_refs` 必须是非空字符串数组（schema `minLength: 1`，刻意不做身份字段的 ECMA-262 `\S` 收紧，纯空白条目合法）；`plan_ref` 必须是对象。三者内容一律不读、不产生 finding/cap、不投影 `request_digest`；`transfer_edges` 的 M2 语义与 `plan_ref` 的 S2 嵌套契约（required/const/ceiling）仍不实现。
- parse 层顺序固定：`supersedes` 门之后依次 `transfer_edges` → `evidence_refs` → `plan_ref` → `defeaters`（数组序）→ `re_grade` → `re_assessment`；多违规时按此顺序报第一个。
- schema 文件不改。`transfer_edges` 描述里的「--res1-check does not read it」与 `jvr` 先例同口径：指内容与语义不读，形状自本批起校验。caveats 保持 10 条、CLI 13 键 shape 不变；合法 claim 的接受面与 digest 不变（`claim()` `0cf90557…`、C2 fixture `92a1891b…` 等 pin 保持，见审计 §14）。

## 备选

- 未知键做成报告内 finding（新 `E_` 码）而不是 typed error：与五个已闭合对象（verifier/approval_grant/grant_ref/judge/calibration）的先例不一致，拼错键仍会产出报告与 digest，身份歧义仍在。否决。
- 同批把 defeater/re_grade/re_assessment 的非对象形状也迁成 typed error：会改变已非法输入的报告面（原有 finding 路径消失），超出最小闭合。否决，留待后续批次统一决定。
- 对 `plan_ref` 做完整 schema 形状校验（required/const/嵌套 ceiling）：S2 契约未签，完整校验等于把未签署的 draft 规则固化成代码；按 `jvr` 先例只做顶层形状。否决。
- 对 `evidence_refs` 条目套用 ECMA-262 `\S` 非空白口径：schema 只声明 `minLength: 1`，`\S` 收紧是身份字段的 checker 侧政策，不是该字段的声明；保持 schema 忠实。否决。
- 同批给 `contamination`/`verification_budget`/`budget_contract` 加形状门：属 owner N2/budget 面，嵌套形状与未签语义纠缠，不在机械批次。延期。

## 后果

- 接受面变化（按批次记录）：`transfer_edges=5`、`evidence_refs=5`、`plan_ref=5` 与三个容器的未知键从「valid 报告 + digest」变为 parse 层 typed error；旧 ledger 中这类输入的 digest 不可复现。合法形状（含空数组、空对象、null）的 digest 逐字节不变。
- `tests/res1_check.rs` 新增 6 项：`defeater_unknown_keys_are_typed`、`re_grade_unknown_keys_are_typed`、`re_assessment_unknown_keys_are_typed`、`transfer_edges_shape_is_typed`、`evidence_refs_shape_is_typed`、`plan_ref_shape_is_typed`；`tests/res1_schema.rs` 的 pending 字段中立测试注释同批改写（形状门不改变其中性断言）。计数与基线单点证据在审计 §14。
- 仍开放、不在本批：§10.2 四个代码 gap（非 anchor exposure/disjoint、anchor 自引用 disjoint、跨 role digest 复用矩阵）的 cap 维度归 owner；§13.5 的日期序扩展、one-shot grant 语义、跨入口重复键 parity、`supersedes` 自引用/digest 投影、外层容器未知键闭合（R1-13/R1-17）与 N2/C3/sealed/budget/contamination/J-09 均未动。`valid=true`/C2 仍是机械结论，不是证据认证或 owner 签署。

## 相关

- [RES-1 机械加固后实施审计（§14 本批验证）](../../../research/2026-11-16-res1-mechanical-hardening-verification.md)
- [RES-1 机械加固 note](2026-11-16-res1-mechanical-hardening.md)
- [RES-1 claim envelope 检查器](2026-11-14-res1-check-validator.md)
- [评测器 README](../../../../packages/orsi-eval-demo/README.md)
- [res1_check 实现](../../../../packages/orsi-eval-demo/src/res1_check.rs)