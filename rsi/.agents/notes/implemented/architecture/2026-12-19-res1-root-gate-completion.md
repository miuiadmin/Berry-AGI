# Agent Note: RES-1 根字段形状门补全：11 个 schema 已声明根字段的 present 顶层形状门

Status: implemented — `--res1-check` 给 schema 已声明但 checker 不消费的其余 11 个根字段（`evidence_grade`/`standard`/`status`/`prereg_id`/`caveats`/`population`/`context`/`metric`/`horizon`/`scope`/`contamination`）加 present 非 null 顶层形状门；内容不读、不进 digest，不改 schema、caveat、报告 shape、grade 政策与 owner 未签面

## 背景

[机械加固后实施审计](../../../research/2026-11-16-res1-mechanical-hardening-verification.md) §10.2/§13.5 登记了 schema 声明但 checker 不读的根字段错类型被静默接受的 fail-open。[schema 闭合第三批](2026-12-19-res1-schema-closure-shape-gates.md)已给 `transfer_edges`/`evidence_refs`/`plan_ref` 加 present 形状门；本批把同一模式补全到其余 11 个已声明根字段。摸底（只读变异探针 `/tmp/orsi-root-gate-recon`，40 个 claim）核实：11 字段全部不被 `Claim`/`parse_claim`/`normalize_claim` 消费、不投影 `request_digest`，错类型全部 fail-open（注入 `=5` 仍 valid/C2/digest 不变），null 全部 digest 中性。实现见 [res1_check.rs](../../../../packages/orsi-eval-demo/src/res1_check.rs)，验证与计数见审计 §15。

## Decision

- 11 个门全部插在 `parse_claim` 的 `plan_ref` 门之后、`defeaters` 闭合块之前，按 schema 声明序固定：`evidence_grade` → `standard` → `status` → `prereg_id` → `caveats` → `population` → `context` → `metric` → `horizon` → `scope` → `contamination`。旧门 `supersedes` → `transfer_edges` → `evidence_refs` → `plan_ref` 顺序不动，旧+新同时违规仍先报旧指针；顺序写入模块文档。
- 对象门（`evidence_grade`/`population`/`context`/`metric`/`horizon`/`scope`/`contamination`）：缺省/null/任意对象合法，其它类型是 typed `InvalidClaim`（pointer `/<field>`，message "field `<field>` must be a JSON object or null"）。对象内容一律不读：不闭合、不校验内部键类型。`evidence_grade` 是 deprecated alias 且 schema 未声明 properties，任意对象合法，绝不读作 grade/evidence 来源。
- 字符串门（`standard`/`status`）：缺省/null/任意字符串合法（含空串与非 enum 串）。enum、default 与生命周期语义（`revoked`、draft-posture）整体 `pending_owner_signature`，刻意不强制；checker 接受面相对草案 enum 刻意放宽，边界写入模块文档。
- `prereg_id`：缺省/null 合法，present 非 null 经 `field_non_empty_string`（schema 忠实 `minLength: 1`）；空串是 typed error，纯空白合法——刻意不做 `supersedes` 式 ECMA-262 `\S` 收紧（`evidence_refs` 先例）。
- `caveats`：缺省/null 合法，present 非 null 必须是字符串数组，逐项校验（pointer `/caveats/{index}`）；items 无 minLength，空串条目合法。与报告静态 10 条 caveats 无关，后者不动。
- `contamination` 只做顶层对象门（`plan_ref` 先例：同 `pending_s2`、`$defs` 同样带 required）：四个 required 键、status enum、probes 结构、`provenance_digest` 一律不强制，`contamination: {}` 保持合法。
- 同名被消费字段不触碰：`defeaters[].status`、`anchor.non_inferiority.prereg.prereg_id`、`change.approval_grant.scope`、报告 `status`/`caveats` 输出。根未知键与 `x-orsi-*` 扩展仍静默忽略（无根闭合，R1-13/R1-17 归 owner）；canonical_claim-only 根字段仍忽略，v0/system fixture digest pin 依赖此行为。
- schema 文件不改、caveats 保持 10 条、CLI 13 键 shape 不变、`Claim`/`normalize_claim`/`caveats()`/`CheckReport` 不动。合法 claim 的接受面与 digest 逐字节不变（四个硬 pin 保持，见审计 §15）。

## 备选

- 对 `standard`/`status` 强制 enum 与 default、对 `contamination` 强制 required/嵌套契约、对 `horizon.g_min`/`generations` 校验 minimum：把未签草案（`pending_owner_signature`/`pending_s2`/R1-10）固化成代码，与 `jvr`/`plan_ref` 先例不一致。否决。
- 对 `prereg_id` 套用身份字段的 `\S` 非空白收紧：schema 只声明 `minLength: 1`，收紧是 checker 侧政策而非该字段声明；保持 schema 忠实（`evidence_refs` 先例、helper 文档明示其余 minLength-only 字符串走 `field_non_empty_string`）。否决。
- 按第三批 note 备选第 5 条把 `contamination` 继续整体延期：该延期理由是 owner N2/budget 面、嵌套形状与未签语义纠缠；本批顶层-only 门与已落地的 `plan_ref` 机械同构，不触任何未签语义，故纳入。若 owner 把该延期读作连顶层门也覆盖，只需移除 `contamination` 一个 match 块与对应测试，其余 10 门不受影响。**2026-12-19 owner 已裁定保留顶层门**（机械同构 `plan_ref`、不触未签语义），归属张力闭合；`contamination` 的 required/enum/probes/provenance_digest 等 N2 语义仍归 owner，移除路径仍自包含。
- 同批做根未知键闭合（R1-13/R1-17）：owner 项，且会破坏 canonical_claim-only 字段的静默忽略与 v0/system digest pin。否决。

## 后果

- 接受面变化（按批次记录）：11 字段的错顶层类型、`caveats` 非字符串条目（`/caveats/{index}`）与 `prereg_id=""` 从「valid 报告 + digest」变为 parse 层 typed error（exit 1、只写 stderr、无报告无 digest）；旧 ledger 中这类输入的 digest 不可复现。合法形状（含空对象/空数组/空串、`contamination: {}`、非 enum 串、纯空白 `prereg_id`）的 caps/findings/digest 逐字节不变，null 与缺省同 digest。
- `tests/res1_check.rs` 新增 11 项（每字段一个 `<field>_shape_is_typed`），含旧门优先级与新门声明序的确定性断言；`res1_schema`/`res1_golden`/lib 单元测试不变。计数与基线单点证据在审计 §15。
- 仍开放、不在本批：§10.2 四个代码 gap 的 cap 维度归 owner；日期序扩展、one-shot grant 语义、跨入口重复键 parity、`supersedes` 自引用/digest 投影、根未知键闭合（R1-13/R1-17）、N2/C3/sealed/budget/contamination 语义/J-09 与 `horizon.g_min`（R1-10）均未动。`valid=true`/C2 仍是机械结论，不是证据认证或 owner 签署。

## 相关

- [RES-1 机械加固后实施审计（§15 本批验证）](../../../research/2026-11-16-res1-mechanical-hardening-verification.md)
- [RES-1 schema 闭合第三批 note](2026-12-19-res1-schema-closure-shape-gates.md)
- [RES-1 跨入口重复键 parity note](2026-12-19-res1-dup-key-parity.md)
- [RES-1 机械加固 note](2026-11-16-res1-mechanical-hardening.md)
- [RES-1 claim envelope 检查器](2026-11-14-res1-check-validator.md)
- [评测器 README](../../../../packages/orsi-eval-demo/README.md)
- [res1_check 实现](../../../../packages/orsi-eval-demo/src/res1_check.rs)
