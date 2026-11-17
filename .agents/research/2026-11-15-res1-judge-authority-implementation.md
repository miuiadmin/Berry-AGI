# RES-1 judge authority 实现规格：解析、digest、cap 与旧 claim 兼容

Type: survey
Status: current
Updated: 2026-11-16

一句话说明：`--res1-check` 已按本文落地可选 `verifier.judge` 的机械检查——只读 `advisory_only` 与 `same_source`、只让它们进入 digest、advisory 违规产出 `E_JUDGE_AUTHORITY` 与家族中立 `judge.authority` REJECT、improvement 上 `same_source=true` 产出 `judge.same_source` C1，并保证无 judge 的旧 claim 的 digest/findings/caps/effective_grade 不变；`jvr` 与 judge calibration 的数值与状态语义仍待 owner 签署，本批不实现。

## 0. 问题、方法与边界

**问题。** 设计 §5.5 规定 judge 在 v0.1 只有 advisory 权限：`JudgeSpec.advisory_only` 必须为 true，judge 不得改变 task verdict/candidate verdict/Gate，也不得产生 accept 或 `ASSET_EFFECT`，违反记 `JudgeAuthorityViolation`；设计 §5.8 补充 judge `same_source=true` 封顶 C1，JVR 在 v0.1 只能是 `diagnostic_only`、不进 C2 条件。规格撰写时（2026-11-15 实现前），`res1_check.rs` 的 `Verifier` 只有 `vq_status`/`same_source`/`vi_level` 三个字段（`res1_check.rs:876`），解析入口只读这三个键（`res1_check.rs:1257`–`1274`），`normalize_claim` 也只把这三个键投影进 `request_digest`（`res1_check.rs:3557`）；因此 schema 合法的 `verifier.judge` 对 `valid`、`caps`、`effective_grade` 与 `request_digest` 全部透明，`--res1-check` 实测接受 `judge.advisory_only=false`（[J1 报告](2026-11-15-res1-judge-calibration.md) §5.3）。该缺口已由后续实现批次修复；实际落地与本文的差异见文末 Implementation status。

**方法。** 三路只读 findings 的交叉收敛：一路从 `res1_check.rs` 的解析、cap、digest 实现给出最小落点；一路从设计、S2 阈值包与 claim schema 决策包核对每条规则的依据与签署状态；一路从测试、fixture 与 schema 结构断言核对兼容面。综合阶段重开了 `res1_check.rs`、`res1-claim-1.schema.json`、`res1_check.rs`/`res1_golden.rs`/`res1_schema.rs` 测试、设计 §1.3/§3.2/§3.3/§3.4/§5.5/§5.8/§8.1/§11.1 与 [J1 报告](2026-11-15-res1-judge-calibration.md) §1、§5、§8。本文原为规格；撰写时不运行 checker、不构造 fixture、不改任何代码或既有文档，实现批次另按本文落地。

**边界。** 本批只实现设计已经写明的 judge authority 规则，不新增未签阈值、不新增 judge calibration 数值、不打开 gate、不引入 `judge_authority` 字段。`jvr` 明确不在本批实现范围：J-09 未签，且实现需要同批增加 schema 的 `diagnostic_only` 并改写 `--res1-check does not read it` 描述，本批不允许动 schema；因此 §5.8 的 v0.1 `diagnostic_only` 要求在本批只由 schema/文档约束，checker 不强制。旧 claim 的 `valid`、`caps`、`effective_grade`、`findings` 与 `request_digest` 必须保持不变；`caveats` 条数必须保持 10，但 `full RES-1 cap matrix not implemented` 文案按实现范围有意改写（旧 claim 的 caveat 文本随之变化，这是本批唯一破例，不影响 digest）。不改 schema、不改 fixture、不新增顶层报告段、不新增 caveat（`caveats.len()==10` 的断言在 `tests/res1_check.rs:1976`）。

## 1. 规则矩阵

判据约定：`judge` 位于 `verifier` 下，是可选对象；「缺失」包括键不存在与显式 JSON `null`，二者等价（与 `execution_role` 的 null 约定一致，`tests/res1_check.rs:1182`–`1189`）。cap 的 `cap` 字段只能是 `Grade::parse` 认识的等级字符串（`C1`/`REJECT` 等），错误码只放 finding，因为 `effective_grade` 会对 cap 字符串做 `expect`（`res1_check.rs:3450`）。

- **J-01 judge 缺失。** 合法，不产生 finding、不产生 cap，digest 不含 judge；任何 grade 都不要求 judge。**设计已规定**（schema 的 `verifier.required` 只有 `vq_status`/`same_source`/`vi_level` 三项，`judge` 是 optional，`res1-claim-1.schema.json:1159`–`1163`；设计 §3.2 的 verifier 字段行也未把 judge 列为必填，`2026-11-13-res1-design.md:208`）。

- **J-02 judge 出现且 `advisory_only=false`。** 产出 error `E_JUDGE_AUTHORITY`（path `/verifier/judge/advisory_only`），并追加家族中立 `judge.authority` REJECT cap；`valid=false`，CLI exit 1。**设计已规定（义务）；REJECT 映射需 owner 追签**：设计 §5.5 明文要求 `advisory_only` 为 true、违反记 `JudgeAuthorityViolation`（`2026-11-13-res1-design.md:544`），§3.3 上限矩阵有 judge 行且记 REJECT（`2026-11-13-res1-design.md:269`），但该行触发条件写的是「judge 产生 verdict 或校准被用来抬高 grade」，`advisory_only=false` 不在字面触发条件里；把它映射到 REJECT 是机械推断，S2 阈值包同向但不构成签署（`2026-11-14-res1-s2-thresholds.md:80`）。

- **J-03 judge 出现但缺 `advisory_only`。** 按 fail-closed 记同一 `E_JUDGE_AUTHORITY`（message 明确 missing）与 `judge.authority` REJECT；`valid=false`，CLI exit 1。**需 owner 签**：schema 把 `advisory_only` 列为 judge 的 required 且固定 `const true`（`res1-claim-1.schema.json:1221`–`1229`），但设计没有写该字段缺失时的错误码与级别，且 `--res1-check` 不加载 schema；把「schema 缺字段」升级为 checker error 是新增口径。

- **J-04 judge 出现且 `same_source=true`。** 只在 improvement claim 上追加 `judge.same_source` C1 cap；`valid` 保持 true，CLI exit 0；「强制人工复核」只写进 cap reason 与文档，checker 无法机械验证。**设计已规定（§5.8）；矩阵行需 owner 追签**：§5.8 明文「`same_source=true` 封顶 C1」（`2026-11-13-res1-design.md:579`），但 §3.3 声明自己是完整维度表、其他章节不得另写一套（`2026-11-13-res1-design.md:242`），而该表没有 `judge.same_source` 行；落地需要 owner 把这一维补进 §3.3 并确认全限定名。

- **J-05 judge 出现但缺 `same_source`。** 按 fail-closed 记 `E_JUDGE_AUTHORITY`（path `/verifier/judge/same_source`）与 `judge.authority` REJECT；`valid=false`，CLI exit 1。实现只在 improvement claim 上执行该 fail-closed（diagnostic 缺值不报、也不封 cap，见 Implementation status）。**需 owner 签**：设计 §3.2 只把 verifier 的「same-source 未报」列为违规（`2026-11-13-res1-design.md:208`），没有给 judge 侧缺字段的同等级规则；schema 虽要求该字段（`res1-claim-1.schema.json:1221`–`1224`），但 checker 不跑 schema。

- **J-06 judge 产生 verdict/grade 或用校准抬高 grade。** 设计规定 REJECT；**设计已规定但机械不可检测**：设计 §3.3 judge 行与 §3.4 拒绝清单都写 REJECT（`2026-11-13-res1-design.md:269`、`:301`），但 v0.1 不引入 `judge_authority` 字段（`2026-11-13-res1-design.md:66`），schema 也没有 verdict/authority 字段，checker 只能读 `advisory_only` 与 `same_source` 这类代理信号；报告必须保留这一盲区说明，不能声称已检出 judge 越权产生 verdict。

- **J-07 judge 合规（`advisory_only=true` 且 `same_source=false`）。** 不产生 finding、不产生 cap、不改变 `effective_grade`；只有 presence 与两个字段进入 digest。**设计已规定**：judge 不改变 cap（`2026-11-13-res1-design.md:269`），校准不能提高 grade（`:544`）；合规 judge 不能反向降低 grade。

- **J-08 `judge.calibration` 缺失或内容任意。** 不产生 error、不产生 cap、不进入 digest；只能在文档与报告措辞里记 judge 校准 UNVERIFIED/insufficient，不能当 C2 证据。**设计已规定「校准不能提高 grade」；缺失状态语义需 owner 签**：设计只说校准只能防止 judge 相关降级（`2026-11-13-res1-design.md:544`），JudgeSpec 默认 `judge_validity=UNVERIFIED`（[verifier-judge 研究](2026-11-06-verifier-judge-validity.md):411）；记 `UNVERIFIED` 还是 `insufficient` 未签，本文建议不把该状态放进 checker 报告，只在文档说明。

- **J-09 `jvr` 出现且 `diagnostic_only` 不是 true（false 或缺失）。** 本批不实现：不解析、不产生 finding、不产生 cap、不进入 digest。**需 owner 签**：设计只说 JVR 在 v0.1 是 `diagnostic_only`、不进 C2 条件（`2026-11-13-res1-design.md:580`），没有给越界的 error/cap 级别；schema 的 `jvr` 是自由 object/null，且描述明文写 `--res1-check does not read it`（`res1-claim-1.schema.json:1195`–`1201`）。若 owner 签署，候选规则是 `E_JVR_NOT_DIAGNOSTIC`（path `/verifier/jvr/diagnostic_only`）加家族中立 `jvr.diagnostic_only` REJECT，并同批修改 schema（增加 `diagnostic_only` 属性、更新描述），否则 checker 与 schema 文档互斥。

- **J-10 `jvr` 缺失或 null。** 等同缺省，无任何效果。**设计已规定**：JVR 在 v0.1 只是可选诊断块，不是 v0.1 必填（`2026-11-13-res1-design.md:208`、`:580`）。

- **J-11 judge 形状错误。** `judge` 非 object、`advisory_only`/`same_source` 非 bool 时是 typed `CheckError`，不产出报告，CLI exit 1。**设计已规定**：schema 要求 `judge` 为 object/null、两个字段为 bool（`res1-claim-1.schema.json:1213`–`1231`），且这与 `anchor` 的「null 当缺省、非对象是 typed error」解析范式一致（`res1_check.rs:1762`–`1771`）。

- **J-12 `verifier_id`、`calibration_id` 与 calibration 内部字段。** checker 仍不把 `calibration` 内容当作判据；但 2026-11-16 的 digest identity hardening 已把 present 且非 null 的 `verifier_id`/`calibration_id` 投影进 `request_digest`（与 `approval_mode`、`grant_ref` 同批），所以“身份字段不进 digest”的旧说法已被取代。`calibration` 的 gold_set/metrics/thresholds 仍不进 digest、不产生 finding/cap；`calibration` 标 `pending_s2`，没有签署阈值（`res1-claim-1.schema.json` judge 的 `x-orsi-status`）。

**严重度。** `judge.authority` 的 REJECT 在 C 链与 D 链都取 rank 6，`judge.same_source` 的 C1 在 improvement 取 rank 3、对 diagnostic 返回 `None` 被 `effective_grade` 忽略（`res1_check.rs:397`–`408`、`:3443`–`3458`）；因此前两个 REJECT 家族中立、后一个 C1 只对 improvement 生成。

## 2. checker 集成

**2.1 数据模型。** 在 `Verifier`（`res1_check.rs:876`）上新增 `judge: Option<Judge>`；`Judge` 定义为 `#[derive(Debug, Clone, Copy)] struct Judge { advisory_only: Option<bool>, same_source: Option<bool> }`，因为 `Option<bool>` 是 Copy，`Verifier` 的 `#[derive(Debug, Clone, Copy)]`（`:875`）保持不变，所有按值使用 `claim.verifier` 的代码不需要改。`Option<bool>` 而不是 `bool` 是关键：`optional_bool` 把 null/缺省映射成 false（`res1_check.rs:1430`–`1447`），会丢失「缺省 vs false」区分；使用 `optional_bool_value`（`:1449`–`1465`）保留三态。`jvr` 本批不建模；若签署后新增 `struct Jvr { diagnostic_only: Option<bool> }`，同样可以保持 Copy。

**2.2 解析点。** 在 `parse_claim` 的 `vi_level` 解析之后（`res1_check.rs:1257`–`1274`）从同一个 `verifier_object` 读取 `judge`：用 anchor 的条件读取模式，`None`/`Value::Null` 返回 `None`，非 object 返回 `invalid(path, "/verifier/judge", "field `judge` must be a JSON object")`（`res1_check.rs:1763` 是同一范式）；对象内部用 `optional_bool_value(path, judge, "/verifier/judge", "advisory_only")` 与同签名的 `same_source`，非 bool 是 typed error。`Claim` 构造处（`res1_check.rs:1312`）补 `judge` 字段。不使用 `field_object`，因为它把缺键当错误，judge 是可选对象。

**2.3 check 层 findings。** 在 `check_value_with_path` 里、`valid` 计算（`res1_check.rs:1014`）之前、与 d1 ApprovalGrant 的 error 同一段（`:951` 附近）加入 judge 检查：`Some(judge)` 且 `advisory_only != Some(true)` 时 push `E_JUDGE_AUTHORITY`，message 区分显式 false 与缺省；`claim.family == Improvement && same_source.is_none()` 时再 push `E_JUDGE_AUTHORITY`，path 指向 `/verifier/judge/same_source`，diagnostic claim 缺该字段不产生 finding（`same_source` 只喂 C 链，J-05 未签，不扩成家族中立规则）。任意 error 自动令 `valid=false`（`:1014`），`run_res1_check` 在 `!valid` 时 exit 1（`main.rs:2426`）。合规 judge 不产生 finding。`jvr` 本批不产生 finding（J-09）。

**2.4 cap 层。** 在 `cap_findings`（`res1_check.rs:3132`）里加两处：第一，家族中立区（与 d2 的 REJECT 同级，`res1_check.rs:3356` 附近、`if improvement` 块外）在 `advisory_only != Some(true)`，或 improvement claim 的 `same_source.is_none()` 时 push `cap("judge.authority", "REJECT", ...)`（advisory-only 违规家族中立；缺 `same_source` 只对 improvement 生效），reason 说明 advisory-only 违规/同源未报与「v0.1 judge 不得产生 verdict」；同一 claim 的多条 authority 违规只生成一条 `judge.authority` cap。第二，improvement 块内、紧邻 `verifier.same_source` 的 C1（`res1_check.rs:3167`–`3172`）加 `if claim.verifier.judge.is_some_and(|judge| judge.same_source == Some(true))`，push `cap("judge.same_source", "C1", ...)`；不得复用 `verifier.same_source` 维度，否则 golden 的 `cap()` 按 dimension 取第一条匹配（`tests/res1_golden.rs:153`–`159`）会把两台仪器的 cap 混成一条并隐藏另一条。

**2.5 digest。** 把 `normalize_claim` 的固定 verifier 投影（`res1_check.rs:3557`）替换为 `normalize_verifier`：先 `copy_known` 复制 `vq_status`/`same_source`/`vi_level`，再在 `judge` 存在且非 null 时插入一个只含「存在且非 null」的 `advisory_only`/`same_source` 的 `judge` 对象；绝不写 `judge: null` 或默认 judge 对象。`serde_json` 未开 `preserve_order`（workspace `Cargo.toml:18` 只用默认 feature），`Map` 序列化按键排序，缺席时不新增键，所以无 judge 的旧 claim 的规范化 JSON 与 digest 逐字节不变；两条硬编码 pin 必须继续成立：checker 测试的 `0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8`（`tests/res1_check.rs:1952`–`1956`）与 fixture 的 `a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80`（`tests/res1_schema.rs:35`–`37`）。不进 digest 的字段：`judge.calibration` 全部内容、`jvr`（本批不读）、judge 下 schema 未声明的键；`verifier_id`/`calibration_id` 自 2026-11-16 起在 present 且非 null 时进入 digest。显式 `judge: null` 与缺省同 digest（照 `execution_role` 的 null 约定与 anchor 的 present-only 投影，`res1_check.rs:3584`）；合规 judge 因 presence 与两个字段进入 digest，所以「合规 judge」与「无 judge」digest 不同，这是 present-only 投影的直接结果，需要写进 README 与测试。

**2.6 报告形状与旧 claim 兼容。** 不新增顶层报告段：`CheckReport` 的 CLI key 列表被精确断言为 13 个固定键（`tests/res1_check.rs:1384`–`1405`），judge 状态只通过 `caps`/`findings` 表达；若日后要回显 judge，必须是 `Option` 加 `skip_serializing_if = "Option::is_none"`（照 `re_grade`/`anchor`，`res1_check.rs:210`–`216`），并同批改该测试。不新增 caveat，只改 `res1_check.rs:3931` 那句把 judge authority 列为未建模的文案（`caveats.len()==10` 不变）。无 judge 的旧 claim 走「`None` → 不解析、不 finding、不 cap、不进 digest」路径，所有既有 pinned digest、findings 数与 caps 顺序保持不变；diagnostic claim 上 `judge.authority` 仍生效（家族中立），`judge.same_source` 不生成 C cap；新旧 claim 的 defeater `target_ref` 都按同一份规范化 claim 解析，新 claim 因此可寻址 `/verifier/judge/advisory_only`，旧 claim 行为不变。

## 3. 测试

**回归基线。** 保留并显式新增断言「无 judge 时没有 `judge.*` cap、没有 `E_JUDGE_*` finding」：继续钉住 `tests/res1_check.rs:1954` 的 digest、`:1422` 的 C2 恰好一条 `W_ANCHOR_NOT_MODELED`、`:1976` 的 10 条 caveat、`:1388` 的 13 键 CLI shape，以及 `tests/res1_schema.rs:784` 的 fixture `findings.is_empty()`；fixture 的 `verifier.len()==3`（`tests/res1_schema.rs:721`）与 root 12 键（`:660`）不动，judge 只在测试体内联构造。

**四个负例。** 一，`judge_advisory_only_false_is_authority_violation`：`advisory_only=false` → `E_JUDGE_AUTHORITY` at `/verifier/judge/advisory_only`、`judge.authority` REJECT、`valid=false`、`effective_grade=REJECT`、CLI exit 1。二，`judge_advisory_only_absent_fails_closed`：judge 只有 `same_source` → 同 code（message 含 missing）与同一 REJECT cap；测试以「机械代理、待 J-03 签署」的状态启用，不设为 `#[ignore]`。三，`judge_same_source_absent_fails_closed`：improvement judge 只有 `advisory_only=true` → `E_JUDGE_AUTHORITY` at `/verifier/judge/same_source` 与 `judge.authority` REJECT；J-05 未签，实现只按 improvement 收口，diagnostic 缺值由 `judge_same_source_absent_on_diagnostic_is_lenient` 钉为不报错、不封 cap。四，`judge_shape_errors_are_typed`：`judge` 为字符串、`advisory_only` 为字符串、`same_source` 为数字三种输入均返回 typed `CheckError`，CLI exit 1 且不产出报告。

**正向与组合。** `judge_same_source_true_caps_c1_without_invalidating`：C2 claim 加 `judge.same_source=true` → `judge.same_source=C1`、`valid=true`、`effective_grade=C1`、CLI exit 0。`judge_compliant_adds_no_cap_or_finding`：`advisory_only=true` 且 `same_source=false` → 无 `judge.*` cap、findings 与无 judge 时一致、grade 不变。`judge_and_anchor_combination`：C2 + opt-in anchor + 合规 judge → anchor 决定 grade、judge 不授予也不过早降低；同 claim 把 `advisory_only` 改为 false → REJECT 覆盖 anchor 结果。`judge_and_verifier_same_source_caps_coexist`：`verifier.same_source=true` 与 `judge.same_source=true` 同 claim → `caps` 中两条独立维度并存，`cap()` 不会互相遮蔽。`judge_authority_is_family_neutral`：diagnostic + `advisory_only=false` → `judge.authority` REJECT、`valid=false`；diagnostic + `judge.same_source=true` → 无 C cap、`valid=true`。`judge_authority_and_same_source_cap_coexist`：improvement + `advisory_only=false` + `same_source=true` → `judge.authority` REJECT 与 `judge.same_source` C1 两条 cap 并存、`effective_grade=REJECT`，证明 authority error 与 C1 cap 相互独立。

**CLI 与 digest。** `judge_false_exits_1_and_caps_only_exits_0`：advisory 违规 exit 1，纯 `judge.same_source` cap exit 0。`judge_fields_change_request_digest`：同一 claim 的 `advisory_only=true` 与 `false` digest 不同；`judge.calibration` 任意内容不改变 digest；`judge: null` 与缺省同 digest（照 `tests/res1_check.rs:1182`）。`jvr_is_still_not_read`：`jvr` 带 `diagnostic_only=false` 时 digest、findings、caps、grade 全部不变，作为 agreed no-op 的现状钉；J-09 未签且实现需同批改 schema，因此本批明确不实现，§5.8 的 `diagnostic_only` 不由 checker 强制；owner 签署后把它翻成 `E_JVR_NOT_DIAGNOSTIC` + `jvr.diagnostic_only` REJECT 的负例。

**golden。** 单开 `golden_judge_vectors()` 表（沿用 `golden_s2_anchor_vectors` 的先例，`tests/res1_golden.rs:1553`），不要把 judge 负例塞进 17 条 negative 表（`:477` 钉死计数），也不要让一条 `ExpectCase` 同时断言两个 error（`:164` 的 `expect_error` 只能是单个 code/path）。实际落地 7 条：合规 judge、`same_source=true` C1、`advisory_only=false` REJECT、缺 `advisory_only` REJECT、improvement 缺 `same_source` REJECT、judge 与 verifier 双 same_source 并存、diagnostic 缺 `same_source` 不报错也不封 cap。

**不动项。** schema 的 verifier required 三键（`tests/res1_schema.rs:404`–`406`）、fixture 三键（`:721`）、根 12 键（`:660`）、可选属性 null parity（`:992`）与 `res1_claim_v0.json` 本身都不改；judge 保持 optional，不进入 verifier required。

## 4. 文档同步

**checker note。** 在 [checker note](../notes/implemented/architecture/2026-11-14-res1-check-validator.md) 的 Decision 段补 judge 解析、`E_JUDGE_AUTHORITY`、`judge.authority` REJECT 与 `judge.same_source` C1；把 Consequences 里「contamination、judge、…未建模」（第 32 行）改为「contamination、…未建模，judge authority 已机械实现」；更新第 30 行的 116 项计数为实际值，并顺带修正第 38 行 `tests/res1_schema.rs` 的 21 项旧计数（实际当前是 27 项）；append 一条实现状态，不删除旧句。

**README。** 修改 [评测器 README](../../packages/orsi-eval-demo/README.md) 的第 3 行总述、`--res1-check` 小节简介（约第 316 行）、第 318 行输入字段清单（补「可选 `verifier.judge` 的 `advisory_only`/`same_source`」与旧 claim 兼容说明）、第 332 行 cap 规则边界（把 judge 从「不含」名单移出并写 judge 两维）、第 377 行边界陈述，以及第 760 行以后的 `src/res1_check.rs`/`tests/res1_check.rs`/`tests/res1_golden.rs` 清单与计数。

**设计 §3.3。** 把执行状态（`2026-11-13-res1-design.md:271`）里的 judge 从「未建模」名单移到已实现列表，写明只实现了 `advisory_only` 与 `same_source` 两个可读信号、judge 产生 verdict 仍不可机械检测；若 owner 同意 `judge.same_source` 的 cap，同批补 §3.3 矩阵行与维度名，否则 README 只描述 §5.8 的规则而不声称矩阵完整。

**J1 报告。** 在 [J1 报告](2026-11-15-res1-judge-calibration.md) 末尾追加 implementation status，取代第 7 行与 §5.1/§5.3/§5.7 的「checker 完全不读 judge/jvr」「judge/jvr 测试 0 个」现状陈述，并更新 cap 维度清单（当前六项，新增 `judge.authority`/`judge.same_source`）；J1 的数值结论与未签清单不因实现改变。

**schema 与 S2。** 本批不改 schema：`jvr` 的描述 `--res1-check does not read it`（`res1-claim-1.schema.json:1201`）在 jvr 延后期间仍是真陈述；`judge` 已声明 `advisory_only`/`same_source` 与 `unevaluatedProperties:false`（`:1221`–`1261`），checker 实现与之一致。若 owner 签署 jvr 规则，schema 必须同批增加 `diagnostic_only` 并更新描述。设计 §5.5/§5.8 的正文规则不变，只在状态句上标记实现范围。

## 5. 仍未签

- judge calibration 的数值面：FAR/FRR/κ 点与上界、最小 n、ABSTAIN 保守界、阈值冻结与 `thresholds_digest`，对应 T-08/T-09/T-10，必须等 J1 pilot（[J1 报告](2026-11-15-res1-judge-calibration.md) §8.2）。
- gold set：五层每层最小对数、总对数、ACCEPT/REJECT 配比、与 train/gate/confirmation/sealed 的任务级 disjoint、gold 冻结与审计来源（J1 §6.1、§8.4）。
- `same_source` 的定义粒度：同 base model、同 provider family、同 prompt template、同作者还是 gold 由 judge 输出派生；checker 只读 bool，判定规则仍在文档与 PAP（J1 §8.3）。
- gate 是否重开：`gate_component` 与 `human_adjudicated` 是 `m2_extension`，v0.1 不引入；gate 的 FAR/FRR 候选值休眠，owner 要决定永久关闭、等 M2x 后重开还是等 power 证明（J1 §8.5；`2026-11-13-res1-design.md:544`）。
- `advisory_only=false` 映射到 `judge.authority` REJECT 的级别本身（设计只写 JudgeAuthorityViolation，矩阵行不写该触发条件）。
- judge 缺 `advisory_only`/`same_source` 的 fail-closed 口径与复用 `E_JUDGE_AUTHORITY` 的 code（仍未签）；实现按最小机械代理只在 improvement 上对缺 `same_source` 施加 REJECT，diagnostic 是否也要收紧仍待 owner 决定。
- `judge.same_source` 的 C1 是否补进 §3.3 矩阵、维度名是否用全限定 `judge.same_source`、以及强制人工复核是否需要固定 caveat 或 finding（新增 caveat 会破 `caveats.len()==10`）。
- `jvr` 非 `diagnostic_only` 的 error code 与 cap 级别，以及是否同批改 schema（当前 schema 明文说 checker 不读 jvr）；本批明确不实现，§5.8 的 v0.1 `diagnostic_only` 不由 checker 强制。
- judge calibration 缺失在报告状态的落点：`UNVERIFIED`、`insufficient` 还是完全静默；三者对 `valid`/`effective_grade` 的影响不同。
- 合规 judge 是否应与无 judge 共享 digest：本文选 present-only 投影（presence 进入 digest）；若 owner 要求「digest=语义身份」，合规 judge 需要规范化为缺省，并同批改 README 与 digest 测试。
- 是否需要顶层 judge 回显段：当前建议不加，保持 13 键 CLI shape；若要加，必须 `Option` + `skip_serializing_if` 并改精确 key 列表测试。
- R1-7 整体仍是未签（0/17）；本次实现只落机械可读信号，不构成政策签署，也不把「judge 纯 advisory、JVR diagnostic_only」变成已生效标准。

## Implementation status（2026-11-15）

实现已按本文落地到 `packages/orsi-eval-demo/src/res1_check.rs` 与两个测试文件：judge 可选解析（`judge: null` 等同缺省）、`E_JUDGE_AUTHORITY` findings、`judge.authority` REJECT 与 `judge.same_source` C1 caps、present-only digest 投影、defeater `target_ref` 对 `/verifier/judge/advisory_only` 的可寻址性，以及无 judge 旧 claim 的 pinned digest（`0cf90557…`）与 fixture digest（`a1e0a3fc…`）回归。

与规格的差异与边界：

- J-05 只对 improvement claim 生效：`same_source` 只喂 C 链，diagnostic 缺值不报错也不封 cap；新增 `judge_same_source_absent_on_diagnostic_is_lenient` 与一条 golden vector 钉住该范围。家族中立的缺 `same_source` REJECT 不再实施，因为 J-05 未签，且 diagnostic claim 没有可封的 C 链。
- 新增 `judge_authority_and_same_source_cap_coexist`：improvement + `advisory_only=false` + `same_source=true` → `judge.authority` REJECT 与 `judge.same_source` C1 两条 cap 并存，证明 authority error 与 C1 cap 相互独立。
- J-02/J-03/J-05 的映射仍是待 owner 签署的机械代理（R1-7 0/17）；对应测试以 provisional 状态启用，README、checker note 与设计 §3.3/§5.5 状态句同批标注。
- `jvr` 本批明确不实现（J-09 未签，且实现需同批改 schema）；`jvr_is_still_not_read` 记录 agreed no-op，不代表 §5.8 的 `diagnostic_only` 已由 checker 强制。若编排脚本仍写「`jvr` 非 `diagnostic_only` → `E_JVR_NOT_DIAGNOSTIC` + REJECT」的验收条件，该条件在本批被本文的 J-09 延后边界显式覆盖；owner 签署后由独立批次同时改 checker 与 schema。
- `caveats.len()` 保持 10；`full RES-1 cap matrix not implemented` 文案有意改写，旧 claim 的 `request_digest`/findings/caps/effective_grade 不变，caveat 文本变化是本批唯一兼容例外。
- schema、fixture、`tests/res1_schema.rs` 与其它模块未改；实现不允许同批修改 schema，因此 jvr 规则留待 owner 签署后的独立批次。

## 相关

- [RES-1 设计草案 §5.5 Judge 校准](../plans/2026-11-13-res1-design.md)
- [RES-1 设计草案 §5.8 Verifier 对 claim 的上限](../plans/2026-11-13-res1-design.md)
- [RES-1 设计草案 §3.3 上限矩阵与执行状态](../plans/2026-11-13-res1-design.md)
- [J1 judge 校准报告](2026-11-15-res1-judge-calibration.md)
- [RES-1 claim envelope 检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [res1-claim-1 schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)
- [checker 源码](../../packages/orsi-eval-demo/src/res1_check.rs)
- [checker 测试](../../packages/orsi-eval-demo/tests/res1_check.rs)
- [golden 测试](../../packages/orsi-eval-demo/tests/res1_golden.rs)
- [schema 测试](../../packages/orsi-eval-demo/tests/res1_schema.rs)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
- [S2 阈值包](2026-11-14-res1-s2-thresholds.md)
- [claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [验证器与 Judge 有效性研究](2026-11-06-verifier-judge-validity.md)
