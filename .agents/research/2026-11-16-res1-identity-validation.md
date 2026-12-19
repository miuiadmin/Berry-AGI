# RES-1 身份字段校验：schema 契约、接受面与最小修复

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：本报告把三路只读审计的四个身份字段 findings 收敛为 active `res1-claim-1` schema 已经写明、无需新增 owner 阈值的 parse 级校验规格，逐字段给出 schema 约束、当前 checker 接受面、错误码与 path、兼容影响与测试清单，并列出必须留给 owner 或后续批次的排除项；本报告是实施前设计审计，2026-11-16 已按本报告落地（见文末 Implementation status）。

## 0. 问题、方法与边界

### 0.1 问题

[遗漏审计](2026-11-16-res1-omission-audit.md) 把「四个身份字段只做 digest 投影、不做 schema 级校验」列为高严重度新实现缺口 N3：`grant_ref` 没有 parser，空对象、缺键、只含未知键的对象都被接受；`approval_mode` 不校验 enum，d0 与 d2 的未知字符串 exit 0、`valid=true`；`verifier_id` 与 `calibration_id` 不校验类型或空串。规则 4 把 present 非 null 的值投影进 `request_digest` 后，schema-invalid 值仍能获得合法 digest，使 ledger 无法区分畸形身份与合法身份。

本报告只回答一个问题：在不改 schema、不改 grade/finding 面、不新增 owner 阈值的前提下，哪些校验是 schema 已经规定、可以直接落成 checker 的；哪些必须留给 owner 签署。

### 0.2 方法

静态核对 [claim schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json) 的 `$defs/verifier`、`$defs/approval_grant` 与根闭合规则，读取 [res1_check 实现](../../packages/orsi-eval-demo/src/res1_check.rs) 的 `parse_approval_grant`、`parse_verifier`、`normalize_*` 与 `request_digest`，并对照 [tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs)、[tests/res1_golden.rs](../../packages/orsi-eval-demo/tests/res1_golden.rs)、[tests/res1_schema.rs](../../packages/orsi-eval-demo/tests/res1_schema.rs)、[评测器 README](../../packages/orsi-eval-demo/README.md)、[checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)、[RES-1 设计草案](../plans/2026-11-13-res1-design.md) 与 [fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)。

行为探测用当前 `target/debug/orsi-eval-demo` 对 `/tmp` 下的 claim 副本执行 `--res1-check --json`，仓库代码与文档未改。探测确认：`grant_ref` 为 `{}`、三键全 null、只含 `linkage` 三种形态在 v0 fixture 上同 digest；`grant_ref` 缺一键、字符串形态都被接受；d0 的 `approval_mode:"bogus"` 与 `approval_mode:""` 都 exit 0、`valid=true`；`verifier_id:""`、`verifier_id:{}`、`calibration_id:""`、`calibration_id:{}` 都被接受；`approval_mode:true` 与 `max_uses:1.0` 是 typed error；d1 的 `approval_mode:"allow_session"` 产出 `E_D1_APPROVAL_MODE` 与 `change.approval_grant` REJECT cap，但 report 与 digest 仍输出。

### 0.3 边界

本报告只补 schema 已规定的身份校验。它不改变规则 1（缺顶层 `anchor` 的 C2+ 政策）与规则 2（非 anchor split 的 provenance 范围），不新增 owner 阈值，不实现规则 3 的统计重算，不引入 `canonicalization_version`，不改 schema 根与 canonical 根。

本报告不是标准、不是 owner 签署；本文是实施前的设计审计，2026-11-16 已按本报告落地（见文末 Implementation status）；`valid=true` 仍只表示机械规则没有 error finding。

## 1. 字段契约

### 1.1 缺省语义

四个字段的 schema 类型都含 `null`，active 根把「可选字段的显式 JSON null」视为等同缺省。`parse` 层沿用同一口径：absent 与显式 `null` 都是语义缺省，不进入校验，也不写 digest 键；只有 present 且非 null 才校验形状。字段非法时的拒绝必须发生在 `normalize_claim` 之前，否则畸形值继续被 `request_digest` hash。

### 1.2 逐字段约束

`verifier_id` 位于 `$defs/verifier.properties`（schema:1188），`type: [string, null]` 且 `minLength: 1`；它不是 `verifier.required` 的成员，缺省或 null 合法。

`calibration_id` 位于同一对象（schema:1203），`type: [string, null]`，没有 `minLength`；空串在 schema 合法，缺省或 null 合法。

`grant_ref` 位于 `$defs/approval_grant.properties`（schema:2240），`type: [object, null]`，`required` 为 `grant_id`、`grant_digest`、`grant_version`，三键各为 `string` 且 `minLength: 1`，并带 `unevaluatedProperties: false`；对象闭合，缺省或 null 合法，`x-orsi-status: pending_m2`。

`approval_mode` 位于同一对象（schema:2280），`type: [string, null]`，`enum` 为 `one_shot`、`allow_session`、`policy_amendment`、`standing_policy` 与 `null`，`default: one_shot`，`x-orsi-status: pending_m2`；缺省、null 与显式 `one_shot` 在 checker 的 digest 上等价。

`approval_grant` 与 `verifier` 两个外层对象也都带 `unevaluatedProperties: false`（schema:2297、:1265）。若实现未知键拒绝，允许键集必须用 schema 声明的完整集合：`verifier` 放行 `vq_status`、`same_source`、`vi_level`、`verifier_id`、`jvr`、`calibration_id`、`visibility_receipt_digest`、`judge`；`approval_grant` 放行 `owner`、`scope`、`rollback_ref`、`max_uses`、`expires_at`、`grant_ref`、`linkage`、`approval_mode`。根另有 `patternProperties "^x-orsi-[a-z0-9-]+$"` 逃生口（schema:298），但该逃生口没有下放到 `verifier` 与 `approval_grant`。

`grant_ref.linkage` 是 `grant_ref` 的兄弟键，不是 `grant_ref` 内部键；它有自己的 enum（`dereferenced`、`self_attested`、`legacy_shape_only`、`null`），标 `pending_m2`，当前 checker 既不校验也不投影。

### 1.3 d1 条件

schema 的 d1 条件只要求 `change.approval_grant` 存在且非 null（schema:401-416），没有把 `approval_mode` 限制为 `one_shot`。`one_shot` 规则当前只存在于 checker：d1 improvement 的 `allow_session`、`policy_amendment`、`standing_policy` 报 `E_D1_APPROVAL_MODE` finding 并追加 `change.approval_grant` REJECT cap，`valid=false`、`effective_grade=REJECT`，但 report 与 digest 仍输出。这是 schema 与 checker 的双向分歧：schema 放行三个枚举值，checker 在 d1 上拒绝。

## 2. 当前接受面与最小修复

### 2.1 错误形态与落点

身份字段的畸形是 parse 阶段 typed error，用 `CheckError::InvalidClaim` 表达：CLI exit 1，只写 stderr，不产出 `res1-check-1` report 与 `request_digest`。message 以 JSON Pointer 开头；不新增 `E_` 码，因为 `E_` 属于 finding 层，新增 `E_IDENTITY_*` 会改变 `valid=false` 的报告面并与「schema 非法输入先报错」的既有口径冲突。

`parse_claim`（`res1_check.rs:948`）早于 `normalize_claim`（:1078）与 `request_digest`（:1092），因此把校验放在 parse 层天然满足「校验失败不进入 digest」。不能把它做成 finding：finding 路径仍会计算 digest，schema-invalid 值会继续被 hash，当前 d1 的 bogus mode 就是这种情况。

错误消息的 path 固定：`/change/approval_grant/grant_ref`、`/change/approval_grant/grant_ref/{grant_id|grant_digest|grant_version}`、`/change/approval_grant/approval_mode`、`/verifier/verifier_id`、`/verifier/calibration_id`；未知键指向键本身，如 `/change/approval_grant/grant_ref/linkage`。schema-valid 但违反 d1 语义的值保留 `E_D1_APPROVAL_MODE`，path 为 `/change/approval_grant/approval_mode`。

校验顺序必须确定：先过 present 且非 null 门；再校验类型（对象或字符串）；再按 schema 顺序找第一个缺失的 required 键（`grant_id`、`grant_digest`、`grant_version`）；最后按字典序取第一个未知键。这样同一畸形输入在不同 Map 迭代顺序下得到同一 pointer。

### 2.2 `grant_ref`

schema 约束：object|null、三键 required、各 minLength 1、闭合、pending_m2。

当前 checker：`parse_approval_grant`（`res1_check.rs:2030`）只校验 `owner`/`scope`/`rollback_ref`、`max_uses`、`expires_at` 与 `approval_mode` 的类型，完全没有读取 `grant_ref`；`normalize_grant_ref`（:4012）只投影三个非 null 键，未知键丢弃、内层 null 省略、非对象原样保留。实测 `{}`、三键全 null 与只含未知键的对象投影成同一个空对象，共享 digest；缺一键与字符串形态各自产生 digest；数组与数字同样被接受。

最小修复：在 `parse_approval_grant` 内新增 `parse_grant_ref`。present 且非 null 时必须是对象，按 schema 顺序检查三个 required 键为非空字符串，再拒绝未知键。这样 `normalize_grant_ref` 只会看到合法三键，投影可保持现状且不再产生碰撞；非对象分支与内层 null 分支在严格校验后不可达，保留时需注释说明 parse 已先行拒绝。

是否需要 owner：三键 required、类型与非空是 schema 已写明的，可直接实现。未知键已按 schema `unevaluatedProperties: false` 在 parse 层拒绝（设计 §271）；仍属 owner 的只有 `grant_ref.linkage` 是否作为已签例外与 `grant_ref` 的 d1/有 grant 时是否条件必填。

### 2.3 `approval_mode`

schema 约束：string|null、四值 enum 加 null、default `one_shot`、pending_m2。

当前 checker：`parse_approval_grant` 只用 `optional_string` 读取（`res1_check.rs:2068`），不校验 enum；d0 与 d2 的 `"bogus"`、`""` 都 exit 0、`valid=true` 并按 present 非 null 非 `one_shot` 写入 digest；d1 上它们产生 `E_D1_APPROVAL_MODE` finding 与 REJECT cap，但 report 与 digest 仍保留；非字符串是 typed error。

最小修复：在同一函数内做 enum 校验。present 非 null 的值必须是四个字符串之一；`"bogus"`、`""` 报 typed error `/change/approval_grant/approval_mode`；`null`、缺省、四个合法值继续通过。d1 上三个 enum 合法但非 `one_shot` 的值继续走 finding 与 REJECT cap，保持报告面与 digest；`"bogus"` 与 `""` 在 d1 上也改为 typed error，不再产生 finding。

是否需要 owner：enum 本身不需要，schema 已给出。d1 的 `one_shot` 规则与 `max_uses=1` 是否写进 schema 条件，需要 owner 签署；当前 checker 的语义 finding 不应被升级成 typed error。

### 2.4 `verifier_id` 与 `calibration_id`

schema 约束：`verifier_id` 为 string|null 且 minLength 1；`calibration_id` 为 string|null，无 minLength。

当前 checker：`parse_verifier`（`res1_check.rs:1334-1352`）只读取 `vq_status`、`same_source`、`vi_level` 与可选 `judge`，两个身份字段从未被读取；`normalize_verifier`（:3828）把 present 非 null 的原值直接写入 digest，不保证是字符串。实测 `verifier_id:""`、`verifier_id:{}`、`verifier_id:0`、`calibration_id:{}` 都被接受并各自产生 digest；`calibration_id:""` 也合法，与 schema 一致。

最小修复：在 verifier 的 parse 块补字段校验。`verifier_id` 与 `calibration_id` present 且非 null 时必须是字符串；`verifier_id` 空串报 typed error `/verifier/verifier_id`；`calibration_id` 空串按 schema 接受，不擅自加 minLength。只校验不存储即可满足本批，后续 finding/cap 不需要读取这两个值。

是否需要 owner：类型校验与非空（仅 `verifier_id`）可直接实现。`calibration_id` 是否收紧为空串非法、两个字段是否从 optional 改为 required，需要 owner 签署；设计 §3.2 把二者列在 verifier「必填内容」里，但 active schema 的 `required` 只有三项，改 required 是 breaking change，会拒绝所有现有无身份字段的 claim 与 fixture。

### 2.5 相邻分歧

`max_uses` 的 schema 是 `type: integer`、`minimum: 1`，JSON Schema 的 integer 接受数学整数 `1.0`；checker 用 `Value::as_u64`（`res1_check.rs:2050`）拒绝浮点形态。实测 `1.0` 是 typed error、`2` 被接受。这是 approval_grant parse 的另一处 schema/checker 分歧，虽不在四个字段内但同属「接受面一致」目标；严格对齐需接受整值浮点，或由 owner 明确 checker 更严是预期行为。

`approval_grant.linkage` 的 enum 未校验：schema 声明的四个值当前既不校验也不投影，三个非 null 值与 null 同 digest。enum 校验可在本批实现；是否投影进 digest 需 owner 签署。

`verifier`/`approval_grant` 顶层与 `verifier.judge`/`judge.calibration` 嵌套两级已按 `unevaluatedProperties: false` 在 parse 层拒绝，`judge.calibration` 及其三个声明键同时按 schema 的 `[object, null]` 校验形状（设计 §271；嵌套两级自 2026-11-17）；忽略策略只适用于 schema 未闭合的其它容器。

## 3. 兼容影响

### 3.1 digest 与旧 pin

合法值的投影已经是 present-only/default-aware：`verifier_id` 与 `calibration_id` 仅 present 非 null 写入；`approval_mode` 仅非 `one_shot` 写入；`grant_ref` 仅 present 非 null 投影三键。parse 层只拒绝非法值，不改这些投影，因此合法值的 digest 与旧 claim 逐字节不变。

两条 hard pin 保持不变：`claim()` 的 `0cf90557…` 与 fixture 的 `a1e0a3fc…`。`legacy_pins_unchanged` 同时 include `res1_claim_v0.json` 与 `res1_claim_system_v0.json`，两份都不含四个身份字段，parse-only 校验不影响它们。

malformed 输入的行为会变：当前它们产生 `valid=true` 的报告与 digest，收紧后变成 typed error，不再有 report 与 digest。旧 ledger 中这类 digest 将不可复现；`canonicalization_version` 仍缺（遗漏审计 N4），本批不引入，需要在笔记或报告 caveat 中记录这一行为变化，不能把版本标记写进 normalized claim，否则会同时打破两条 pin。

### 3.2 现有测试与 golden

`grant_ref_projection`（tests/res1_check.rs:3715）有四个子形态会打破：带未知键 `linkage` 的对象、内层 null 的 `grant_version`、缺少 `grant_version` 的对象、非对象字符串 `"raw-grant-ref"`。它们当前被当作合法输入并断言 digest 相等或不同；新校验让 `check()` 提前返回 typed error，测试会 panic。必须把这些子用例改成 typed error 断言，只保留「合法三键对象改变 digest」与「outer null 等同缺省」的断言。

`approval_mode_default_parity`（:3652）与 `verifier_identity_changes_digest`（:3683）使用的 `allow_session`/`policy_amendment`/`standing_policy`、`verifier-1`/`calibration-1` 都在 schema 合法面内，无需改写；enum 校验不能把允许集合收窄为只有 `one_shot`。

`d1_approval_mode_must_be_one_shot`（:712）继续覆盖三个 enum 合法但非 `one_shot` 的值与 `E_D1_APPROVAL_MODE`；其非字符串 `approval_mode:true` 断言只检查 path 子串，不受影响。需要另加 d0 上的 `"bogus"`、`""` 与 d1 上的 typed error 用例。

golden 侧 0 条变化：`res1_golden.rs` 的 `check()` 在 typed error 上直接 panic（:106），`ExpectCase`（:164）无法表达 pre-report typed error，身份批次快照为 165 条 vector（positive 15），也没有任何四字段用例。身份负例放 `tests/res1_check.rs`，schema parity 断言放 `tests/res1_schema.rs`；若给 golden 加合法身份正例，会移动 positive 15 与当时的 165 计数并牵动 README 与 checker note。截至 2026-11-17 当前为 166 条 vector（8 个测试函数；boundary 11→12 由覆盖加固批次引入，positive 15 不变）。

### 3.3 fixture

三份 C1 gate-only fixture（`res1_claim_v0.json`、`res1_claim_system_v0.json`、`res1_claim_canonical_loop_v1.json`）与一份合成 C2 anchor fixture（`res1_claim_c2_anchor_v0.json`）都不含四个身份字段。校验落地后三份 C1 fixture 继续通过，pin 不变；C2 fixture 只作机械正向基线，不能当身份校验的 fixture 级 C2 正例。新增身份 fixture 不是必需，若要新增则须同时钉新 pin 并说明这是 deliberate digest bump，且第三份 canonical fixture 本来就不经 checker。

### 3.4 CLI

身份字段 typed error 的 CLI 行为是 exit 1、stdout 为空、stderr 含 `RES-1 check failed: <path>: invalid claim: <pointer>...`；exit 2 仅保留给参数错误。现有 `cli_invalid_claim_exits_1_and_reports_valid_false`（tests/res1_check.rs:1448）走的是日期 finding 路径，仍会产出 JSON report，不能复用于身份字段；新增独立 CLI 测试，仿照 `cli_missing_file_bad_json_and_unknown_schema_exit_1` 的 stderr 断言。

### 3.5 文档同步点

[评测器 README](../../packages/orsi-eval-demo/README.md):318 的「未知键与内层 null 省略，非对象 present 值原样保留」在严格校验后是错误陈述；:767 的「共 144 项」与同段 digest/校验描述需补 enum、三键形状、typed error 与测试计数。[checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md):43 的规则 4 段仍写「不改 grade/finding/`CheckReport` 键集/schema，旧 claim digest 逐字节不变」，需追加 2026-11-16 身份校验段。[设计草案](../plans/2026-11-13-res1-design.md) §3.2 的 verifier「必填内容」与 §7.3 的 ApprovalGrant 映射需区分「schema/canonical 必填」与「active checker 可选但 present 时 typed 校验」。[遗漏审计](2026-11-16-res1-omission-audit.md) 的 N3 由本批关闭、N4 保留；同文 :36、:116、:238 三处需同批更新。[fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md) §5.7 的「不把 grant_ref 三键之外的内容写入 digest」仍是本批边界，但「未知键与内层 null 不改变 digest」的表述在拒绝策略落地后会漂移。

## 4. 测试清单

### 4.1 身份负例

1. `grant_ref_shape_errors_are_typed`（新增）：表驱动覆盖 `{}`、缺一键、缺两键、三键全 null、空串键、非字符串键、字符串、数字、数组；逐条断言 `CheckError::InvalidClaim`，缺失键的 pointer 精确到 `/change/approval_grant/grant_ref/<第一个缺失键>`，类型错指向实际子路径，非对象指向 `/change/approval_grant/grant_ref`。
2. `grant_ref_unknown_keys_are_typed`（新增，取决于 strict 决策）：三键合法再加 `linkage` 或其他未知键，断言 pointer 指向该键；若 owner 选择保留忽略，则改为断言 digest 与合法三键对象相同。
3. `grant_ref_projection`（改写）：保留「合法三键对象改变 digest」与「outer null 等同缺省」；把未知键、内层 null、缺键、非对象四个子用例改成 typed error，并删除「非对象原样保留」的 doc 与断言。
4. `approval_mode_enum_errors_are_typed`（新增）：d0 claim 上 `"bogus"` 与 `""` 各自报 `/change/approval_grant/approval_mode` 的 typed error；四个 enum 值、null 与缺省仍合法；d1 + `"bogus"` 也断言 typed error，不再产生 `E_D1_APPROVAL_MODE`。
5. `verifier_identity_shape_errors_are_typed`（新增）：`verifier_id:""`、`verifier_id:{}`、`verifier_id:0`、`calibration_id:{}`、`calibration_id:0` 各自断言精确 pointer；`verifier_id` 非字符串与空串都拒绝。
6. `calibration_id_has_no_min_length`（新增）：`calibration_id:""` 仍 `valid=true`，且 digest 与缺省不同，防止实现者过度约束。
7. `legacy_pins_unchanged`（改写）：追加一条四身份字段齐全且合法的 claim 硬 pin，取值在改 parser 前采集；原有的 `0cf90557…` 与 `a1e0a3fc…` 保持不变。
8. `identity_typed_errors_exit_1_without_a_report`（新增）：CLI 用一条代表 claim 加 `--json`，断言 exit 1、stdout 为空、stderr 含 pointer；不期待 `valid=false` 的 JSON。
9. `identity_fields_parity_with_the_parser`（新增，`tests/res1_schema.rs`）：断言 `approval_mode` enum 为四值加 null、`grant_ref.required` 恰为三键且对象闭合、`verifier_id.minLength == 1`；`calibration_id` 是否断言 minLength 由 owner 决策决定。

### 4.2 同批小范围组合测试

10. `anchor_null_matches_absent_but_empty_object_is_a_typed_error`（新增）：C2 claim 的 `anchor:null` 与缺省同 digest、同 `W_ANCHOR_NOT_MODELED`、同 `anchor.not_modeled` C1、同 `effective_grade=C1`；`anchor:{}` 报 `/anchor/split_refs` 的 typed error。这是纯断言，不改规则 1 政策。
11. `c4_does_not_get_the_not_modeled_cap`（改写 `c4_declaration_is_not_open`）：增加 `cap("anchor.not_modeled") == None` 与 warning message 含 `"C4 stays closed"` 和 `"this cap is not applied"` 两条断言；不断言 `effective_grade`，因为现有 fixture 的 effective 来自 verifier `vi_level`。

### 4.3 测试落点

身份负例全部放 `tests/res1_check.rs`，schema parity 放 `tests/res1_schema.rs`；golden 本批 0 条新增。若后续要把 4 条 C2/C3 golden vector 补上 `anchor.not_modeled` 并把 `assert_case` 改成精确 cap 集合断言，应另开规则 1 测试批，不并入身份校验批次。测试计数会从 `tests/res1_check.rs` 144 项上移，README:767 与 checker note 的计数需同批更新。

## 5. 明确排除

规则 1 的缺顶层 `anchor` 政策（R1-3）：不改变 `check_anchor` 的提前返回或 `cap_findings`，不给缺失 anchor 加新 cap 或阈值；本批只允许纯断言测试。

规则 2 的非 anchor provenance：不把 provenance 检查从 `is_anchor_split` 扩到 gate/train/transfer；该扩展需 owner 裁决。

规则 3 的统计重算：不按 `events/count` 重算 exact CP，不实现 TOST 的 alpha/MDE/MID/CI，不改 anchor 阈值表。

`canonicalization_version`：不加入 `CheckReport` 字段、模块常量或 normalized claim；本批只记录「malformed 拒绝导致旧 digest 不可复算」这一行为变化，落点仍归 owner。

schema 根与 canonical 根：不改 `res1-claim-1`、不切换 canonical 根、不把 `verifier_id`/`calibration_id` 改为 required、不给 `calibration_id` 加 minLength；这些是 schema 变更，超出「只补 checker 校验」的边界。

`grant_ref.linkage` 投影：本批只做 enum 校验；是否写入 digest、是 present-only 还是含默认值，需 owner 签署 R1-13/R1-17。

`max_uses` 的 `1.0`：本批保留 `as_u64` 的严格行为，是否按 JSON Schema integer 语义接受整值浮点由 owner 决定。

C3 sealed 与污染（R1-8）、`verification_budget`（R1-15）、VQ/VI receipt（R1-7）、C4/G_min（R1-10）、d2 与 R3 独立轨道：不读取、不 cap、不加 finding，仍然排除。

纯空白字符串：schema 的 `verifier_id` 只有 minLength 1、`grant_ref` 三键同样；本批不引入 `pattern: \S`，是否拒绝 `" "` 由 owner 决定。

canonical-only 的 `design_match_exception.grant_ref`（schema:3386，仅 `type: object`、无 required）：本批不统一到 `parse_grant_ref`；若将来切为 active 根，需先统一两份 schema 约束。

## Implementation status（2026-11-16）

四个身份字段的 parse 校验已落地，全部为 `CheckError::InvalidClaim`，message 以 JSON Pointer 开头，CLI exit 1、只写 stderr、不产出报告与 `request_digest`。`grant_ref` 必须是闭合对象，按 schema 顺序检查三键缺失/类型/非空，未知键取字典序首个并做 RFC 6901 转义；`approval_mode` 必须是四值 enum，d1 非 `one_shot` 的合法值仍走 `E_D1_APPROVAL_MODE` finding；`verifier_id` 必须非空字符串，`calibration_id` 为字符串且空串合法；`approval_grant` 与 `verifier` 也按 `unevaluatedProperties: false` 拒绝未知键，拼写错误不再被静默忽略。合法值的 digest 投影不变：`0cf90557…`、`a1e0a3fc…` 与四身份字段齐全的 `53327f12…` 保持。

测试：身份批次为 `res1_check` 154、`res1_schema` 28、包内 873、workspace 1,034；覆盖加固后（含组合测试与 C2 anchor fixture）为 157/29/877/1,038（2026-11-16 实测）；`res1_golden` 8 个函数/166 vector。`tests/res1_schema.rs` 新增 `identity_fields_parity_with_the_parser`，该文件超出本 workflow 原始允许清单，属于必要 scope 扩展，已在遗漏审计 §9 登记；checker note 只记录该测试的计数与行为，不含 allowlist/范围扩展文本。仍排除：`grant_ref.linkage` 是否投影、`calibration_id` 是否收紧、`verifier_id`/`calibration_id` 是否改为 required、d1 的 `one_shot`/`max_uses`/`expires_at` schema 条件、`canonicalization_version`、C3/VQ/阈值；这些需 owner 或外部资源。

## 相关

- [遗漏审计](2026-11-16-res1-omission-audit.md)：N3/N4 与测试覆盖缺口。
- [fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)：规则 4 的 digest 投影与 §5.7 的排除边界。
- [claim schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)：四个身份字段与对象闭合的声明。
- [checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)：规则 4 与 2026-11-16 状态段。
- [评测器 README](../../packages/orsi-eval-demo/README.md)：`--res1-check` 的输入输出与 digest 投影描述。
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)：§3.2 verifier 必填内容与 §7.3 ApprovalGrant 映射。
- [res1_check 实现](../../packages/orsi-eval-demo/src/res1_check.rs)：parse、normalize 与 request_digest。
- [tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs)、[tests/res1_golden.rs](../../packages/orsi-eval-demo/tests/res1_golden.rs)、[tests/res1_schema.rs](../../packages/orsi-eval-demo/tests/res1_schema.rs)：身份负例、golden 边界与 schema parity 的落点。