# Agent Note: RES-1 机械加固：非空白身份、prereg 日期序、重复 split_id 与 N1 披露

Status: implemented — `--res1-check` 把 `claim_id`/`case_id` 与 `parent_claim_id` 收紧为 ECMA-262 `\S` 非空白、给 `prereg.frozen_at` 加 claim 级日期序、在解析层拒绝重复 `split_id`，并在 caveat/README 披露 N1 删除 anchor 规避路径及限定条件、用回归 pin 固定当前 C1 政策；同批后审计修复继续把 `split_id` 收紧为非空白（与 schema `pattern: "\\S"` 对齐）、把日期序删除 anchor 路径纳入 caveat/README 披露并加回归 pin、让 `anchor.status` 计入 anchor-scoped 日期序 error、补 `parent_claim_id` 的 U+0085 接受断言；不触碰 owner 未签的 N2/C3/sealed/budget/contamination 面

## 背景

[RES-1 变异审计](../../../research/2026-11-16-res1-mutation-audit.md) 把「删除顶层 `anchor` 可把已测 REJECT 洗成 `valid=true`/C1」「`claim_id`/`change.case_id` 纯空白仍可通过」「`prereg.frozen_at` 晚于 `measured_at` 仍 C2」「重复 `split_id` 无法在报告里唯一命名」列为可直接落地的机械项，并明确前两项的改判与语义变化分别归 owner R1-3 与 R1-13/R1-17。本批只做不需要 owner 签署的部分：输入身份收紧、日期序 error、解析层唯一性、披露与回归 pin，以及给唯一 C2 fixture 补显式 gate provenance。实现见 [res1_check.rs](../../../../packages/orsi-eval-demo/src/res1_check.rs)，CLI 契约见 [评测器 README](../../../../packages/orsi-eval-demo/README.md)。

## Decision

- `claim_id` 与 `change.case_id` 改为非空白：新 `field_non_blank_string` 要求至少含一个不在 ECMA-262 `\s` 集合中的字符（与 schema 的 `pattern: "\\S"` 对齐；U+FEFF 算空白、U+0085 不算），纯空白是 `CheckError::InvalidClaim`（typed error，无报告、无 digest）；字符串原样保存、不 trim，带前后空格但含非空白字符的 ID 仍合法且与去空格版本 digest 不同。同一 ECMA-262 `\S` 口径也用于 `parent_claim_id` 的 lineage 检查（`E_LINEAGE_PARENT`）。`field_non_empty_string` 的全局语义不变，其余 minLength 字段不受影响。
- `anchor.non_inferiority.prereg.frozen_at` 在日期格式校验之外增加 claim 级顺序：晚于顶层 `measured_at` 记 `E_DATE_ORDER`（error，`valid=false`，path `/anchor/non_inferiority/prereg/frozen_at`），不改 cap、grade 或 digest。split 级 `frozen_at`/`freeze_receipt.recorded_at` 晚于 `measured_at` 仍是 `W_ANCHOR_UNFROZEN` + `anchor.freeze` C1，两条规则不合并。
- `splits[]` 的 `split_id` 同时要求非空白与唯一：非空白复用 `field_non_blank_string`（与 `claim_id`/`case_id` 同 ECMA-262 `\S` 口径，U+FEFF 算空白、U+0085 不算），纯空白是 parse 层 typed error、无报告与 digest；唯一性仍在解析层检查，重复时返回 typed error，pointer 指向后出现的 `/splits/{index}/split_id`，message 回指首次使用。判重是 exact-string，不做大小写、Unicode 或首尾空白归一化。理由是所有下游检查按 `position()` 解析 split id，重复会让报告无法唯一命名；这条与重复 `anchor.split_refs`/`evaluation_points` 的 parse 层约定一致。
- N1 披露：`caveats` 保持 10 条、顺序与前缀不变，`anchor_checks_opt_in=true` 的正文新增「删除顶层 `anchor` 可把已测 `E_ANCHOR_REGRESSION`/REJECT 洗成 `valid=true`/C1，且 `request_digest` 与从未带 anchor 相同；checker 不保留 NOT_RUN/regression receipt」；并限定该 C1 结果只在 anchor 回归是该 claim 唯一 error 且无更严重 cap 的 pinned 场景下成立，若还有 `budget.usage_match=unknown` 则得到 `valid=true`/`UNSCORED`，若还有 `E_CANDIDATE_DIGEST_SAME` 等 error 则仍 `valid=false`。评测器 README 新增同内容段落并链到变异审计 §3.2。新增回归 pin `anchor_regression_deleted_anchor_is_valid_c1_with_clean_digest` 固定当前行为：删除 anchor 后 C1、digest 等于干净删除、不同于回归 claim。删除顶层 `anchor` 也会擦掉 anchor-scoped 的 `/anchor/non_inferiority/prereg/frozen_at` `E_DATE_ORDER`：future prereg 的 claim 带 anchor 时 `valid=false`、`effective_grade` 不变，删除后 `valid=true`/C1 且 digest 等于干净删除；回归 pin `anchor_prereg_date_order_deleted_anchor_is_valid_c1_with_clean_digest` 固定这条路径。政策归属拆开：缺 anchor 的 C1 政策与 NOT_RUN receipt 改判归 owner R1-3；把 anchor 存在性本身写入 `request_digest` 属 R1-13/R1-17 的 canonicalization；本批只披露并加 pin，不改政策。
- C2 fixture `res1_claim_c2_anchor_v0.json` 的 `gate-1` 显式声明 `provenance_class=real_task`，并补 `res1_schema` 断言：fixture 仍标为合成数据（`claim_id` 含 `fixture`）、gate split 不带 `measured_n`/`task_count`（不声称 gate 测量）。显式 provenance 只是声明值，checker 不读非 anchor provenance、不施加 cap，`request_digest` pin 仍为 `92a1891b…`。
- 测试计数（2026-11-16 机械加固批次快照）：`tests/res1_check.rs` 157 → 163（原批次新增 6 项：`blank_claim_id_is_a_typed_error`、`blank_case_id_is_a_typed_error`、`ids_with_surrounding_whitespace_are_valid`、`duplicate_split_id_is_a_typed_error`、`anchor_prereg_frozen_at_after_measured_at_is_an_error`、`anchor_regression_deleted_anchor_is_valid_c1_with_clean_digest`）→ 165（后审计修复再加 2 项：`blank_split_id_is_a_typed_error`、`anchor_prereg_date_order_deleted_anchor_is_valid_c1_with_clean_digest`）；`tests/res1_schema.rs` 维持 29 项；package 885、workspace 1046。当前计数见 Follow-up（2026-11-17）。

## 备选

- 把 `claim_id`/`case_id` 的空白检查做成 finding 而不是 typed error：纯空白身份仍会进入报告与 digest，报告无法稳定引用；parse 层拒绝更干净。否决。
- 把 `prereg.frozen_at` 晚于 `measured_at` 做成 cap：设计未给该维度 cap，且日期序是输入自洽问题，不是证据强度问题；用 `E_DATE_ORDER` 与其他日期序错误一致。否决。
- 让重复 `split_id` 只发 warning 并绑定首个匹配：下游 `position()` 已静默绑定首个，warning 无法消除歧义，且报告不能唯一命名后被引用的 split。否决。
- 本批直接改判 N1（删除 anchor 报 `UNSCORED`/typed error 或保留 NOT_RUN receipt）：会改变 ownership 与既有 claim 的 grade，R1-3 未签，超出机械批次。否决。
- 把 anchor 对象折进 `request_digest` 让删除可见：属于 canonicalization/R1-13 变更，会破坏旧 digest 与 ledger 可比性，owner 未签。否决。

## 后果

- 身份与日期序的错误面从「报告内 finding」前移到「parse 层 typed error」：`claim_id`/`case_id` 纯空白、重复 `split_id` 不再产出 `res1-check-1` 报告，也不再产生可复现 digest；CLI 仍 exit 1、只写 stderr。`prereg.frozen_at` 顺序是唯一新增的报告内 error，grade 不变。
- N1 仍是已知限制，不是已修：在 anchor 回归是该 claim 唯一 error 且无更严重 cap 的 pinned 场景下，删除顶层 `anchor` 依旧能把已测 REJECT 洗成 valid/C1；本批只把路径与限定条件写进 caveat/README 并用回归 pin 固定，R1-3 裁决前不改行为。
- `split_id` 纯空白从可产出 `valid=true` 报告变为 parse 层 typed error；判重仍是 exact-string，不做归一化。`anchor.status` 的 `rejected` 归属只影响报告字符串，不改 valid/grade/caps/digest，日期序 error 仍不 cap。
- 未触碰的 owner/后续项：N2 非 anchor provenance（gate/transfer 的 `synthetic`/`proxy`/缺省）、C3 sealed 字段、transfer 质量阈值、`verification_budget`、contamination、gate 主效应测、digest canonicalization 与未知键闭合。这些仍在变异的 fail-open 清单里，本批没有用披露替代 cap。
- 文档面：checker note 的计数与规则清单、评测器 README 的输入契约/caveat/测试清单、根 README 的 workspace 计数同批更新；设计 §3.3 的缺 anchor C1 政策不变，故未改设计正文。

## Follow-up（2026-11-17）

2026-11-17 机械项收尾批次在同一 checker 上补三项机械能力，不改 owner/schema 面：

- `parse_judge` 现在按 schema 的 `unevaluatedProperties: false` 与类型声明闭合 `verifier.judge` 与 `judge.calibration` 两级对象：`judge` 只接受 `advisory_only`/`same_source`/`calibration`，`calibration` 非 null 时必须是对象且只接受 `gold_set`/`metrics`/`thresholds`，三个声明键 present 非 null 时也必须是对象（schema `type: [object, null]`）；两级未知键与非对象形状都是 parse 层 `CheckError::InvalidClaim`（字典序首个，pointer 按 RFC 6901 转义），`calibration:null`/缺省/空 calibration 仍合法且 digest 与不带 calibration 的合规 judge 相同；calibration 内容仍不进 finding/cap/digest。测试 `judge_unknown_keys_are_typed` 与 `judge_calibration_shape_is_typed`。
- `parent_claim_id` 的空白口径补逐字符矩阵 `parent_claim_id_whitespace_matrix`：16 个 ECMA-262 空白代表逐字符报 `E_LINEAGE_PARENT`（path `/change/parent_claim_id`）并原样回显，NEL/ZWSP/WJ/ZWNJ/ZWJ/LRI 六个非空白字符接受，U+200B-only parent 在 anchor claim 上仍 C2 且 `parent_resolved=false`。
- `disjoint_from` 零重叠未解析目标是只读 pin `disjoint_from_zero_overlap_unresolved_target_is_silent_c2`：`task_overlap_count=0` 的 entry 在目标解析前被跳过，ghost 或空白 `split_id` 静默、不报 warning、不 cap，保持 C2；`task_overlap_count=1` 才报 `W_ANCHOR_DISJOINT_REF` 与 `anchor.overlap.unresolved` C1。第三项是 pin 已知缺口而非修复：零重叠先跳过再解析的行为未改；「重复 `disjoint_from` 拒绝」与「零重叠未解析目标改为报错/先解析」都仍未做，改报告面仍归 owner/schema。

计数（2026-11-17 重复键批次后）：`tests/res1_check.rs` 174、`tests/res1_schema.rs` 29、package 896、workspace 1,057；文档面仍 123 篇、0 告警。本批增量：三个 parse 层形状门（`verifier.jvr` 对象、`visibility_receipt_digest` 字符串、顶层 `supersedes` 非空白字符串，均不投影 digest）、`caveats[5]` 措辞与 contains 断言、golden `boundary_profile_lite_c2_missing_anchor` 精确 cap 断言。重复键批次（2026-11-17）闭合重复 JSON 对象键缺口：`check_path` 在 `serde_json::from_slice` 前按原始字节扫描拒绝，任意对象层级、key 按 JSON 解码后比较、RFC 6901 pointer 指向后出现键；整份文档仍须 serde 解析成功，语法/数字范围/递归深度错误优先；`src/res1_check.rs` 另有 2 个 scanner 单元测试。

## 相关

- [RES-1 变异审计](../../../research/2026-11-16-res1-mutation-audit.md)
- [RES-1 schema 闭合第三批 note（2026-12-19 后续批次）](2026-12-19-res1-schema-closure-shape-gates.md)
- [RES-1 机械加固后实施审计](../../../research/2026-11-16-res1-mechanical-hardening-verification.md)
- [RES-1 fail-closed 加固研究](../../../research/2026-11-16-res1-fail-closed-hardening.md)
- [RES-1 身份字段校验研究](../../../research/2026-11-16-res1-identity-validation.md)
- [RES-1 claim envelope 检查器](2026-11-14-res1-check-validator.md)
- [RES-1 设计草案](../../../plans/2026-11-13-res1-design.md)
- [评测器 README](../../../../packages/orsi-eval-demo/README.md)
