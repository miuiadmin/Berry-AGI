# RES-1 遗漏审计：fail-closed 四规则的边界、测试、文档与提交面

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：本报告综合四路只读审计，核对 2026-11-16 fail-closed 加固批次在工作树中的四条规则、测试、文档与提交面，给出已闭合项、仍开放的规则分支、测试与文档漂移、提交前清单，以及需 owner 或外部资源裁决的事项。

## 0. 范围、方法与边界

**审计对象。** 未提交的 RES-1 fail-closed 批次：`git status` 的 12 个已改路径（[checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)、[RES-1 设计草案](../plans/2026-11-13-res1-design.md)、4 份 research、[根 README](../../README.md)、[评测器 README](../../packages/orsi-eval-demo/README.md)、[res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs) 与 3 个 tests）加 3 个未跟踪文件（[RES-1 fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md) 研究稿、本审计报告、`.agents/tools/res1-omission-audit-workflow.js` 一次性脚本）。4 份已改 research 是 claim schema consolidation、judge authority implementation、offline pilot construction 与 comprehensive retrospective。四条规则的设计依据与实现边界见 fail-closed 加固 §1 与 §6；实现入口是 `res1_check.rs` 的 `check_anchor`、`cap_findings`、`normalize_*` 与 `request_digest`。

**方法。** 四路并行只读审计分别覆盖规则边界、测试覆盖、文档状态与仓库/提交面；每一路用 `source_path:line` 与逐字引用记录 finding，并用 `/tmp` 临时 claim 实跑 CLI 交叉验证。本综合者重开关键文件核对行号，用 `rg` 静态计数 `#[test]`，并区分两个基线：HEAD `5fd77bb` 是 workspace 1,012、package 851、`res1_check` 133、`res1_schema` 27、`res1_anchor_manifest` 44、`res1_plan` 68、`res1_anchor_sim` 76、golden 8 个表驱动函数/163 条 vector、RES-1 374；未提交工作树（含本批）是 workspace 1,023、package 862、`res1_check` 144、golden 165 条 vector、RES-1 385。本批实跑 `cargo test -p orsi-eval-demo --offline --test res1_check --test res1_golden --test res1_schema --test res1_anchor_manifest`（144/8/27/44 全部通过），并跑 `node .agents/tools/check-docs.mjs --strict`（117 篇 / 0 告警，含本报告；HEAD 为 115 篇）。

**边界。** 本报告只读，不改代码与现有文档；不认证任何证据真实，不改 owner 签署状态（仍为 0/17）；`valid=true` 仍只表示机械规则没有 error finding。规则 2/3 的输入类型与交叉分支按代码阅读加四路 CLI 探测结论复核，综合阶段未重跑全部探测。测试计数是静态 `#[test]` 计数，与本次实跑的四个目标数一致；全 workspace 单条命令复跑、clippy、fmt 不在综合阶段执行面。

## 1. 执行摘要

**已闭合。** 四条规则的主路径都已在代码落地：C2/C3 improvement 缺顶层 `anchor` 对象追加 `anchor.not_modeled` C1 并保留 `W_ANCHOR_NOT_MODELED`；anchor split 缺省/null `provenance_class` 追加 `W_ANCHOR_PROVENANCE_MISSING` 与 `anchor.provenance_missing` C1，显式 `real_task` 不 cap；`exact_zero_event_upper` 的任何正 `regression_events` 报 `E_ANCHOR_EVENTS` 并追加 `anchor.method` C1，`tost` 忽略该字段；四个身份字段做 present-only/default-aware digest 投影。四个测试目标全绿（144/8/27/44），旧 pin `0cf90557…` 与 `a1e0a3fc…` 保持，CLI 13 键 shape 与 `caveats.len()==10` 不变。设计 §3.3/§5.2/§6.2 的「执行状态」、checker note 的 2026-11-16 段与评测器 README 的 `--res1-check` 主段已同步新行为。

**开放项：政策边界与新实现缺口。** 第一，规则 1 在 `claim.anchor` 缺失时提前返回（`res1_check.rs:2250`），anchor 对象内的回归、事件、覆盖、冻结、provenance、exposure、disjoint、single-arm 检查都不运行；anchor split 的 `selection_eligible`/`feeds_mutation_feedback` 由独立的 `check_anchor_selection`（`res1_check.rs:2151`）检查，不在跳过范围，无顶层 anchor 时仍可报 `E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK` 并 exit 1。删除顶层 anchor 对象可把 REJECT/invalid 洗成 C1/valid，但这是设计 §3.4 固定表与 fail-closed 加固 §1.1「缺 anchor = NOT_RUN → C1」的直接结果，属于 R1-3 的 owner 政策边界，不是本轮新代码遗漏。第二，规则 2 只对 `is_anchor_split` 生效（`res1_check.rs:2329`），非 anchor 的 gate/train/transfer 与不带 `execution_role=anchor` 的 sealed/confirmation 的 `public_benchmark_proxy`/`synthetic`/缺 provenance 完全不 cap，C2/C3 仍 valid；fail-closed 加固 §1.2 明写「本规则先覆盖 anchor split；gate/train 等非 anchor split 的 provenance 仍是未建模缺口，另列」，设计 §6.2 执行状态也只把 provenance cap 绑定到 anchor split，因此这是已知排除项，不是本轮新代码遗漏。第三，规则 4 的四个身份字段只进 digest、不做 schema 级校验（`res1_check.rs:4013`），`grant_ref:{}` 与只含未知键的对象 digest 碰撞，`approval_mode:"bogus"`、空 `verifier_id`、对象形态 `verifier_id` 都被接受；这是本轮真正的新实现缺口（高）。第四，缺省 provenance 与显式 `real_task` 同 digest 但有效等级 C1 与 C2 不同（`res1_check.rs:4106` 与 `:2441`），digest 不再唯一对应效力（中）。第五，规则 4 改了 canonical 输入却没有 `canonicalization_version`（`res1_check.rs:3734`），跨版本 digest 静默不可比（中）。

**政策边界的高影响后果。** 规则 1 的提前返回形成「不报 anchor 比报出 anchor 回归更便宜」的激励：同一 C2 claim 带 anchor 且 `point_estimate_pp=12 > margin_pp=10` 时 `valid=false`、`effective=REJECT`、exit 1；仅删除顶层 `anchor` 对象后 `valid=true`、`effective=C1`、exit 0，findings 只剩 `W_ANCHOR_NOT_MODELED`，caps 仍有既有 `profile`/`verifier.vi_level` cap 与 `anchor.not_modeled` C1。`exact_zero_event_upper` 加 `regression_events=1` 同样由 invalid 变 valid。这不是单条规则的阈值问题，而是 R1-3「缺 anchor = NOT_RUN → C1」政策与「已测量回归」共用同一输入面的结果；当前实现与文档都没有把这一点写成已知边界，需要 owner 在 R1-3 裁决时确认。

**结论。** 四条规则的「主路径 fail-closed」成立，「边界 fail-closed」不完全成立：真正的新实现缺口是规则 4 的输入校验（高）与 `canonicalization_version`（中）；规则 1 的提前返回与规则 2 的非 anchor 范围是 R1-3 政策边界与 fail-closed 加固 §1.2 的已知排除项，需 owner 裁决，不应作为本批代码遗漏计入。再加上一批中危的测试与文档缺口，当前工作树不能把四条规则描述成「已完整闭合」；提交前应先修文档行为句与测试精确断言，规则语义收紧部分交 owner 裁决。

## 2. 规则边界矩阵

下表 `:line` 默认指 [res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs)；测试函数行显式标注 `tests/res1_check.rs`。

| 规则 | 正例（当前断言） | 负例（当前断言） | 遗漏分支（当前行为） |
|---|---|---|---|
| 1 C2/C3 缺 anchor -> C1 | `anchor_missing_c2_caps_c1`、`anchor_missing_c3_caps_c1`（[tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs):2901、:2927）；golden `positive_anchor_not_modeled_caps_c1` | C1 不套该 cap（tests/res1_check.rs:2914）；C4 只由 `E_C4_NOT_OPEN` 处理；带 anchor 对象时走阈值检查 | `:2250` 提前返回跳过 anchor 对象内的回归、`E_ANCHOR_EVENTS`、`E_ANCHOR_TASK_COUNT`、`E_ANCHOR_SPLIT_REF`、coverage、freeze、provenance、exposure、disjoint、single-arm；选择面 `E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK` 由 `check_anchor_selection`（`:2151`）独立运行，不在跳过范围；`anchor:null` 等同缺省但 `anchor:{}` 是 typed error；C4 专属 warning 文案无断言 |
| 2 anchor split 缺 provenance -> C1 | `anchor_missing_provenance_caps_c1`、`anchor_provenance_null_matches_absent_for_the_check`（[tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs):2946、:3002）；显式 `real_task` 不 cap 且同 digest（tests/res1_check.rs:2960）；diagnostic 只 warning（tests/res1_check.rs:2982） | `synthetic`/`public_benchmark_proxy` 各按既有 cap；非 anchor split 不检查 | `:2329` 只处理 anchor split；非 anchor 的 gate/train/transfer 与不带 `execution_role=anchor` 的 sealed/confirmation 的 provenance 完全不被读取（fail-closed 加固 §1.2 已列为已知排除项）；未被 `anchor.split_refs` 引用的 anchor split 仍 cap 整份 claim；缺省与显式 `real_task` 的 digest/grade 分歧无测试 |
| 3 exact 零事件 | events 缺省或 0 合法；`tost` 忽略 99（tests/res1_check.rs:2551） | 1/10/11 都 `!valid` + `E_ANCHOR_EVENTS` + `anchor.method` C1（tests/res1_check.rs:2493） | diagnostic D claim 带 anchor 对象且 exact 正事件时 `valid=false`、`effective=D`、`caps=[]`、`anchor.status=rejected`，与 improvement 的 C1 cap 不对称且无测试；负数/非整数 `regression_events` 的 typed error 无测试；不按 events/count 重算 CP 仍未实现 |
| 4 身份 digest 投影 | 非默认 `approval_mode`、present 非 null 的 `verifier_id`/`calibration_id`/`grant_ref` 改变 digest（tests/res1_check.rs:3652、:3565、:3715）；旧 pin 稳定（tests/res1_check.rs:3779） | 缺省/null/`one_shot` 同 digest；`judge.calibration`/`jvr` 不投影 | 无 `parse_grant_ref`、无 `approval_mode` enum、无 `verifier_id`/`calibration_id` 类型/非空校验；`normalize_grant_ref` 只投影三键，未知键被丢弃；无 `canonicalization_version` |

### 2.1 规则 1：提前返回把回归检查变成可省略项

**已实现。** `cap_findings` 对 `claim_family=improvement`、`declared_grade` 为 C2/C3 且 `claim.anchor.is_none()` 的 claim 追加 `anchor.not_modeled` C1；`check_anchor` 仍发 `W_ANCHOR_NOT_MODELED` 并返回 `None`，报告形状保持 `anchor: None`。C1/C4 不被该 cap 重新分类，C4 仍由 `E_C4_NOT_OPEN` 封死。

**政策边界（R1-3，高影响）。** 因为 `check_anchor` 在 `:2250` 直接返回，anchor 对象内的回归、`E_ANCHOR_EVENTS`、`E_ANCHOR_TASK_COUNT`、`E_ANCHOR_SPLIT_REF`、coverage、freeze、provenance、exposure、disjoint、single-arm 全部不运行；anchor split 的 `selection_eligible`/`feeds_mutation_feedback` 由 `check_anchor_selection`（`:2151`）独立检查，不在跳过范围，实测无顶层 anchor 且 anchor split `selection_eligible=true` 时仍报 `E_ANCHOR_SELECTABLE`、exit 1。四路探测实测：带 anchor 的 C2 claim 在 `point_estimate_pp=12 > margin_pp=10` 时 `valid=false`、`effective=REJECT`、`E_ANCHOR_REGRESSION`；删除顶层 `anchor` 对象后 `valid=true`、`effective=C1`、exit 0。也就是说，一个会被 REJECT 的回归 claim，可以通过不声明 anchor 变成 C1/direction-only。设计 §3.4 固定表把「缺 anchor」解释为 NOT_RUN → C1，fail-closed 加固 §1.1 按此落地；因此当前没有把「已知回归」与「未测量」区分开，是该政策的直接结果，不是本轮新增阈值或新代码遗漏。这是 R1-3 的 owner 政策选择，需 owner 在裁决时确认是否接受这一后果。

**建议。** 对 C2/C3 improvement 的 anchor 缺失改为 UNSCORED/insufficient 或 typed error，或要求显式 anchor NOT_RUN receipt 并与 ledger/digest 交叉核对；至少要把「删除 anchor 可规避 REJECT」写进 README 与 caveat，并加一个断言该行为的回归测试。

**低危边界。** `anchor: null` 经 `parse_anchor` 的 `filter(|value| !value.is_null())` 变成 None（`res1_check.rs:1870`），C2 时得到 `anchor.not_modeled` C1；`anchor: {}` 或只含未知键的对象在缺 `split_refs` 处报 typed error。两条语义上都是「无可用 anchor」，处理不同且都没有 C2+ 测试。C4 的「不加该 cap」只有间接覆盖，没有测试断言 `cap("anchor.not_modeled")==None` 或 warning 中的 C4 文案。

### 2.2 规则 2：只覆盖 anchor split，非 anchor split 的 provenance 仍 fail-open

**已实现。** `SplitEntry` 增加 `provenance_present: bool`；缺省与 null 在规范化/digest 上仍按 `real_task`，但 `check_anchor` 对没有显式 provenance 的 anchor split 发 `W_ANCHOR_PROVENANCE_MISSING` 并追加 `anchor.provenance_missing` C1（`res1_check.rs:2441`）；显式 `real_task` 不 cap。诊断 claim 不落 C 链 cap。`normalize_splits` 仍省略显式 `real_task`（`res1_check.rs:4106`），所以缺省与显式 `real_task` 共享 `request_digest`。

**已知排除项（owner 政策，高影响）。** 逐 split 的 provenance 检查只在 `is_anchor_split(split)` 为真时执行（`res1_check.rs:2329`）。四路探测实测：C2 claim 的 gate split 为 `public_benchmark_proxy`、`synthetic` 或缺失 provenance 时仍 `valid=true`、`effective=C2`、`findings=[]`、无 provenance 相关 cap（仍有 `profile` C3 与 `verifier.vi_level` C2）；C3 的 transfer split 为 `public_benchmark_proxy` 时仍 `valid=true`、`effective=C3`。范围是非 anchor 的 gate/train/transfer 与不带 `execution_role=anchor` 的 sealed/confirmation。fail-closed 加固 §1.2 已明写「本规则先覆盖 anchor split；gate/train 等非 anchor split 的 provenance 仍是未建模缺口，另列」，设计 §6.2 执行状态也只把 provenance cap 绑定到 anchor split；因此这不是本轮新代码遗漏。但相对设计 §6.2「没有 provenance 的分数不能进入 C2+」的全文要求，这仍是未闭合缺口，需 owner 裁决是否把规则 2 扩展到非 anchor split。

**语义分歧（中）。** 缺省 provenance 与显式 `real_task` 同 digest，但前者 C1、后者 C2。四路探测实测 `clean_explicit_real_task`、`clean_missing_provenance`、`clean_null_provenance` 三份 claim 的 `request_digest` 都是 `20e4f2fff6311ccc…`，`effective_grade` 分别为 C2、C1、C1。ledger、defeater 与跨版本审计无法从 digest 看到 provenance presence 差异；这不是规则 2 的 cap 错误，而是 canonicalization 的身份缺口。

**低危边界。** 规则 2 对每个 anchor split 生效，包括没有被 `anchor.split_refs` 引用的 split；探测显示未引用 split 缺 provenance 会在 `/splits/2/provenance_class` 报 warning 并 cap 整份 claim，但 4 个规则 2 测试都只用单个被引用 split。非 anchor split 缺 provenance 不报警的反向 pin 也没有。

### 2.3 规则 3：主路径已闭环，诊断分支不对称

**已实现。** exact 方法的守卫从 `regression_events > count` 改为 `> 0`（`res1_check.rs:2805`）；缺省、null 与显式 0 通过；任何正数（含等于覆盖数）报 `E_ANCHOR_EVENTS`（path `/anchor/non_inferiority/regression_events`）并追加 `anchor.method` C1；`tost` 继续忽略该字段；checker 仍不按 events/count 重算 CP。

**开放边界（低）。** `E_ANCHOR_EVENTS` 没有 family 守卫，diagnostic claim 携带 anchor 对象且 exact 方法带正事件数时也会报 error；`push_anchor_cap` 跳过非 REJECT 的 C cap（`res1_check.rs:2226`），所以 `valid=false`、`anchor.status=rejected`、`effective_grade` 仍是 D 等级、`caps=[]`。探测实测 diagnostic D1 加 `regression_events=1` 得到上述结果，与 improvement 的 C1 cap 不对称，且没有任何测试。owner 需明确 opt-in anchor 对象在 D claim 上出现方法矛盾时是否应 invalidate、是否应给家族中立 cap。

**解析面缺口（低）。** 非字符串 `provenance_class` 与负数/非整数 `regression_events` 都有 typed error 代码路径，但 `anchor_shape_and_range_errors_are_typed_errors`（`tests/res1_check.rs:2779`）的用例表没有它们；规则的失败面只覆盖语义 cap/error，不覆盖输入类型。

### 2.4 规则 4：digest 投影可被 schema-invalid 输入污染，版本缺失

**已实现。** `normalize_verifier` 复制三个既有键，再对 present 非 null 的 `verifier_id`/`calibration_id` 原值写入（`res1_check.rs:3828`）；`normalize_change` 的 approval_grant 投影在五个 grant 字段之外单独插入非默认 `approval_mode`；`normalize_grant_ref` 对 present 对象只投影 `grant_id`/`grant_digest`/`grant_version`（`res1_check.rs:4013`），内层 null 省略、未知键忽略、非对象 present 值原样保留。缺省/null/`one_shot` 不写键，旧 claim digest 逐字节不变；两条 hard pin 保持；规则 4 不改变 grade、findings、caps 或 13 键 shape。

**输入校验缺口（高）。** 四个身份字段只做 digest 投影、不做 schema 级校验：`grant_ref` 没有 parser，缺三键、空对象或只含未知键的对象都被接受并投影；`approval_mode` 只按 `optional_string` 读取、不校验 enum；`verifier_id`/`calibration_id` 不校验类型或空串。四路探测实测：`grant_ref:{}` 与 `grant_ref:{"linkage":"dereferenced"}` 共享 digest（未知键被丢弃），`grant_ref:{"grant_id":"g"}` 也被接受；d0 claim 的 `approval_mode:"bogus"`、`approval_mode:""`、`verifier_id:""`、`verifier_id:{"x":1}` 都 exit 0、`valid=true`；`calibration_id:""` 也 exit 0，但 schema 对 `calibration_id` 没有 `minLength`，两者都接受，不构成 schema 分歧。schema 分别要求 `verifier_id` minLength 1、`grant_ref` 三个非空键、`approval_mode` enum（[schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json):1188、:2240、:2280）。这不是规则 4 独有的问题，但规则 4 首次把这些值写进 digest，放大为「schema-invalid 但 digest 有效」的分叉。

**版本缺口（中）。** 规则 4 改变了 `request_digest` 的 canonical 输入，但报告仍只有 `schema_version=res1-check-1`，没有 `canonicalization_version`。同一份携带四字段的 claim 在升级前后得到不同 digest，旧 ledger 没有版本标记识别不可比；三份 fixture 都不含这些字段，因此 144 项测试只证明「不含四字段的旧 claim 稳定」，不证明「含四字段的跨版本可比」。`canonicalization_version` 的落点（报告字段、常量还是文档）仍是 R1-13/R1-17 的 owner 决定；评测器 README :318 已写明「`request_digest` 只在同一 canonicalization 版本内可直接比较」，缺的是报告字段与 checker note 的显式 caveat/版本标记，不需要再改 README 的可比性声明。

## 3. 测试遗漏

**计数已核对。** 本批实跑四个目标（工作树）：`res1_check` 144、`res1_golden` 8 个函数/165 条 vector、`res1_schema` 27、`res1_anchor_manifest` 44，全部通过。HEAD `5fd77bb` 的静态计数是 workspace 1,012、package 851、`res1_check` 133、golden 163 条 vector、RES-1 374（integration 356 + unit 18）；未提交工作树因本批新增 11 项 `res1_check` 测试与 2 条 golden vector 变为 workspace 1,023、package 862、`res1_check` 144、golden 165 条、RES-1 385（integration 367 + unit 18）。golden 的构成是 17 negative、11 boundary、15 positive、24 profile、74 re-grade、17 S2 anchor、7 judge；negative/boundary/positive/S2/judge 表有 `cases.len()` 断言（`tests/res1_golden.rs`:476、:703、:1011、:1854、:2109），profile 与 re-grade 表没有 `cases.len()` 断言，但分别用 `negatives==12`/`positives==12` 与 `transitions==49`/`==25` 固定 24/74。

### 3.1 golden 的断言强度

本节 `:line` 均指 [tests/res1_golden.rs](../../packages/orsi-eval-demo/tests/res1_golden.rs)。

**只验证「列出的 cap 存在」，不验证完整集合。** `assert_case` 对每个 `case.caps` 条目断言 `cap(&report, dimension)==Some(grade)`（`tests/res1_golden.rs:192`），也断言 `effective_grade`；但从不断言 `report.caps` 的 dimension 列表等于期望集合，也不断言 findings 的 code 多重集。因此多出的 `CapReport` 只有在不改变 `effective_grade` 时才会漏过；负例上多出的 error 只要 `valid=false` 已成立也会漏过。只有 `negative_cap_dimensions_with_digest_error`（`:494-526`）单独钉了精确 dims；`profile_vectors`（`:1123`）逐条断言 `effective_grade` 与 profile cap，并有 12 negative/12 positive 计数，但不检查其余 cap；`assert_regrade`（`:1398`）不断言 grade 或 cap。

**4 条 C2 vector 没列 `anchor.not_modeled`。** `boundary_c2_missing_anchor`（`:685`）、`boundary_duplicate_digest_gate_anchor`（`:669`）、`boundary_gate_execution_role_anchor_ignored`（`:693`）与 `negative_split_overlap_and_anchor_feedback`（`:344`）都触发规则 1 或处于无 anchor 形态，但 caps 列表没有 `anchor.not_modeled`；由于 effective 已由其它 C1 cap 决定，删掉规则 1 它们仍会通过。

**建议。** 让 `assert_case` 接收 `exact_caps` 并对排序后的 `report.caps.iter().map(|c| c.dimension)` 做 `assert_eq`，同时断言 finding code 多重集与期望一致；给上述 4 条 vector 的 caps 加 `("anchor.not_modeled","C1")`；profile/regrade 循环补精确 cap 集合断言（profile 的 `effective_grade` 已断言，无需重复）。

### 3.2 规则 1 的边界测试

**缺 C2/C3 的 `anchor:null` 与空对象。** 唯一的 null-anchor 测试是 `res1_schema` 的 C1 fixture（[tests/res1_schema.rs](../../packages/orsi-eval-demo/tests/res1_schema.rs):1012），规则 1 不在该分支触发，也不比较 digest。应补 C2 的 `anchor:null`（期望与缺省同 digest、同 warning、同 C1 cap）与 `anchor:{}`（期望 typed error）。

**C4 的 no-cap 与文案没有直接断言。** `c4_declaration_is_not_open`（`tests/res1_check.rs`:215）只断言 `!valid`、`E_C4_NOT_OPEN` 与 caveat，没有断言 `cap("anchor.not_modeled")==None`、`effective_grade` 或 C4 版 `W_ANCHOR_NOT_MODELED` message。README 写的「C1 与 C4 不套该 cap」目前依赖其它测试的 grade 算术。

### 3.3 规则 2 的边界测试

**未引用 anchor split 与反向 pin。** 4 个规则 2 测试都只用单个被引用 split；没有双 anchor split（一个在 `split_refs`、一个不在）的用例，没有「未使用 split 也会 cap 整份 claim」的语义 pin，也没有 gate/train 缺 provenance 不应报警的反向断言。

**manifest 集成没有规则 2 的 pin。** [tests/res1_anchor_manifest.rs](../../packages/orsi-eval-demo/tests/res1_anchor_manifest.rs) 的 `anchor_claim()`（`:119`）不写 `provenance_class`，因此每次 manifest round-trip claim 都多出 `W_ANCHOR_PROVENANCE_MISSING` 与 `anchor.provenance_missing` C1；测试既不断言该新 warning/cap，也不断言 effective grade。若规则 2 被移除或 helper 补上 `real_task`，round-trip 测试仍会通过。README 的 manifest 填写契约（`README.md:393`）也没有列 `provenance_class`。

**schema null parity 未覆盖新 cap。** `optional_properties_accept_json_null_like_the_checker`（`tests/res1_schema.rs`:1045）的 anchor split 没有 `provenance_class`，规则 2 落地后该 claim 现在产生 `W_ANCHOR_PROVENANCE_MISSING` 与 `anchor.provenance_missing` C1（另有 freeze/exposure/single_arm 三条 C1 cap）；测试只断言 `valid=true`，既不期待也不排除这条新 warning，也不比较 null 与缺省的 digest。

**解析面。** 非字符串 `provenance_class`（`res1_check.rs:1257` 分支）与未知枚举字符串（`ProvenanceClass::parse` 失败，`res1_check.rs:1258`–`:1267`）的 typed error 都没有直接测试；现有测试只覆盖 real_task/synthetic/public_benchmark_proxy/null/缺省。

### 3.4 规则 3 的边界测试

**tost 第二分支只断言 valid。** `anchor_tost_does_not_require_events` 第一分支断言 `effective_grade=C2`，第二分支（`regression_events=99`，`tests/res1_check.rs:2565`）只 `assert!(report.valid)`；一个只加 cap 不加 error 的 tost 回归会静默通过。应补 `effective_grade=C2` 与 `cap("anchor.method")==None`。

**解析面。** 负数/非整数 `regression_events`（由 `optional_usize` 拒绝）与 exact 的输入类型错误没有用例。

**诊断分支。** D claim 携带 anchor 对象且 exact 正事件数的组合没有任何测试，行为如 §2.3 所述不对称。

### 3.5 规则 4 的测试

**已覆盖。** `grant_ref_projection`（[tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs):3715）覆盖 present 对象、未知键、内层 null、非对象 present 值与缺省/null 的 digest 差异；`judge_fields_change_request_digest`（tests/res1_check.rs:3565）拆出 `verifier_id`/`calibration_id` 改变 digest、`visibility_receipt_digest`/`judge.calibration` 不改变 digest；`legacy_pins_unchanged`（tests/res1_check.rs:3779）钉住 `0cf90557…`。

**未覆盖。** 空 `grant_ref` 对象 `{}`、三键全 null 的对象、非字符串 `verifier_id`/`calibration_id`、`approval_mode:"bogus"` 的 digest 用例都没有。schema 的 `unevaluatedProperties:false` 与三键 required、`verifier_id` minLength 1 与 checker 的接受面分歧没有被任何测试记录。第三份 fixture `res1_claim_canonical_loop_v1.json` 因 active 根不认 canonical 预算值而被 checker 拒绝；`canonical_loop_fixture_is_checker_neutral`（`tests/res1_schema.rs:1730`）只读 `fixture()` 与 `system_fixture()`，不读该文件，该 fixture 只有形状/枚举断言，完全没有 digest 覆盖，应列为待补 pin 或明确不纳入。

### 3.6 组合测试与 fixture 覆盖

**组合行为正确但没有测试固定。** 探测显示 lite + 无 anchor 同时有 `profile` C1 与 `anchor.not_modeled` C1；缺 provenance + same_code 两个 cap 都在 `AnchorReport.caps`；exact events>0 + point regression 同时有 `anchor.regression` REJECT 与 `anchor.method` C1。维度都没有被表驱动断言固定，后续改动删掉某一维仍可全绿。

覆盖加固前快照：**三份 fixture 都是 C1 gate-only。** `res1_claim_v0.json`、`res1_claim_system_v0.json`、`res1_claim_canonical_loop_v1.json` 的 `declared_grade` 都是 C1，规则 1–3 没有任何 fixture 级覆盖；当前新增的仓内唯一 C2+ claim 是合成 C2 anchor fixture，只能验证机械正向路径，不能验证真实旧 claim 迁移。

## 4. 文档遗漏

**结论。** 本批改动覆盖设计 §3.3/§5.2/§6.2 执行状态、checker note 的 2026-11-16 段、评测器 README 主段、复盘 §4.4 的 implementation status，以及 judge authority 实现的 J-12 与 §2.5（改为 2026-11-16 身份投影口径）。文档面要区分两类。一是已有限定的快照句：复盘 §4.4 的旧 fail-open 清单由同文 :180 的 2026-11-16 implementation status 明确限定（四条已修，1,012/851/133 是 `9a4e2b9` 快照），属于快照/清理项，不是未加限定的 current 漂移；checker note 与 anchor manifest note 是 `Status: implemented`，设计是 `draft`，也不属于 `Status: current`。二是仍以 `Status: current`、缺同等限定的文档：readiness、C2 anchor readiness、claim schema consolidation、offline pilot、J1 judge calibration 等 survey 与两份 README，仍有多处物理旧句需要逐条清理。计数基线见 §4.2：HEAD `5fd77bb` 是 133/163/374，未提交工作树是 144/165/385。`check-docs --strict` 当前是 117 篇 / 0 告警（含本报告；HEAD 为 115 篇），默认面不扫两份 README，也不检查计数与行为句。

### 4.1 旧行为句子（按文档）

表中复盘行来自 §4.4、§1、§5.2、§9/§10 等不同段落；只有 §4.4 的旧 fail-open 清单由同文 :180 的 implementation status 明确限定为 `9a4e2b9` 快照，其余段落的旧句并没有同等限定，列在这里是清理项；fail-closed 加固 §1 的「当前实现」与同文 §6 的 implementation status 是 before 快照与 after 状态的关系，需在 §1 标 before 快照，不是自相矛盾。其余行没有同等限定，属于现行文档的旧句。

| 文档 | 行 | 旧句 | 现行行为（对照） |
|---|---|---|---|
| [全面复盘](2026-11-16-res1-comprehensive-retrospective.md) | 51 | 缺 anchor 只发 warning、exact 不要求零事件、provenance 缺省 real_task、身份字段不进 digest | 这四项都已被规则 1–4 改写；仍开放的是 `min_anchor_n` 自报、sealed/verification_budget/VQ-VI receipt、CP 重算 |
| 同上 | 154 | 无 anchor 对象只发 `W_ANCHOR_NOT_MODELED`、`effective_grade` 不变 | C2/C3 现在追加 `anchor.not_modeled` C1 |
| 同上 | 158 | exact 只要求 `>count`、10/10 可通过 | 任何正数都报 `E_ANCHOR_EVENTS` + `anchor.method` C1 |
| 同上 | 162 | `provenance_class` 缺省/null 解析为 `real_task`、不受 cap | anchor split 缺省/null 现在 C1 cap；规范化默认仍是 real_task |
| 同上 | 166 | 四个身份字段不进 digest | 四个字段都做 present-only 投影 |
| 同上 | 216-220 | §5.2 表把 1,012/851/133/163/115 写成 HEAD 实测 | 这些正是 HEAD `5fd77bb` 值；工作树（含本批）为 1,023/862/144/165/117；§5.2 的 114 才是 `9a4e2b9` 值，需与 115 区分 |
| 同上 | 291 | `exact_zero_event_upper` 不要求零事件；测试断言 10/10 valid | 测试现在断言 `!valid`、`E_ANCHOR_EVENTS`、`anchor.method` C1 |
| 同上 | 441、460 | P0 缓解仍列 `regression_events=0` 与 provenance 必填；下一步仍列四个身份字段入 normalize | 这些已实现；未做的是 receipt 绑定、`canonicalization_version`、coverage 去重、阈值版本化 |
| [fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md) | 7、41、51、61、71 | 一句话说明仍写「只做调研，不改代码」；§1.1–§1.4「当前实现」逐字描述加固前行为 | §6 已写四条落地（144/862），同文自相矛盾；§1 应标 before 快照 |
| 同上 | 23、96 | §0.2 写 133 项 / 163 条 vector；§2.1 写 `claim()` 是 133 项基线 | §6 写 144 项；当前 S2 17、总 165 |
| [checker note](../notes/implemented/architecture/2026-11-14-res1-check-validator.md) | 37 | `tests/res1_check.rs` 增至 116 项、S2 新增 15 条 | 同 note 的 31、43 行已写 144 与 15→17；37 行是同一 `Status: implemented` note 内的旧批次计数 |
| 同上 | 32 | S1 golden 段只列 17/11/15+24+74 | 还需补 S2 17 与 judge 7，合计 165 |
| [readiness review](2026-11-14-res1-readiness-review.md) | 48、46 | S2 anchor 行（:48）写「缺 anchor 只 warning、effective_grade 不变」；`--res1-check` 行（:46）写 115 测试 | 规则 1 后缺 anchor 的 C2/C3 是 C1；checker 144 项 |
| [C2 anchor readiness](2026-11-15-res1-c2-anchor-readiness.md) | 23、46、54、218、220 | 零签署可报 C2；provenance 默认 real_task 不 cap；缺 anchor 只 warning；provenance 仍在待改清单 | 规则 1/2 已改写这些机械路径；仍开放的是 schema 条件必填与其余 C2 前件 |
| [claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md) | 399 | 用「checker 对缺 anchor 只 warning」支撑 schema 不做条件必填 | 前提已假；schema 条件必填仍未签，但决策理由需重写 |
| [offline pilot](2026-11-15-res1-offline-pilot-construction.md) | 134、185 | `exact_zero_event_upper` 不强制 zero events | checker 已要求 0；仍不重算 CP |
| [J1 judge 校准](2026-11-15-res1-judge-calibration.md) | 295、484 | `verifier_id`/`calibration_id` 不进入 digest | 规则 4 后 present 非 null 值进入 digest（仍不参与 finding/cap） |
| [anchor manifest note](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md) | 18 | 不带 anchor 对象时只报 `W_ANCHOR_NOT_MODELED`、不跑 anchor 检查 | C2/C3 还会追加 `anchor.not_modeled` C1；per-split 检查仍不运行 |
| [评测器 README](../../packages/orsi-eval-demo/README.md) | 768 | 15 条 S2 anchor vector | 实际 17（`tests/res1_golden.rs:1854`）；总 vector 165 |
| 同上 | 775 | 「不带 anchor 对象时只报 `W_ANCHOR_NOT_MODELED` 不跑 anchor 检查的反例」 | 同一 manifest 反例现在也应断言 C1 cap |
| [根 README](../../README.md) | 29 | `--res1-check` 概述只列 pre-S5 的机械检查；另一句称 1,023 项测试已在 2026-11-16 复跑通过 | 已实现 lineage、judge authority、opt-in anchor 与三条新 cap 都未列出；1,023 计数可核，但没有 transcript/CI 可核「复跑通过」 |
| [设计草案](../plans/2026-11-13-res1-design.md) | 830 | §10.2 写 `RES-1 spec Version: 0.1` | 头块是 `Version: 0.2`；若 0.1 指目标 schema 版本，应显式区分 |

### 4.2 计数与版本

**计数口径。** 需要区分两个基线：HEAD `5fd77bb` 的静态计数是 workspace 1,012、package 851、`res1_check` 133、golden 163 条 vector、RES-1 374（integration 356 + unit 18）；fail-closed 批次快照（2026-11-16）：workspace 1,023、package 862、`res1_check` 144、golden 165 条、RES-1 385（integration 367 + unit 18）。复盘 §1 执行摘要（:47）的 163/374、§2（:80）、§3（:93）与 §5.2 表（:216-220）写的 1,012/851/133/163 正是 HEAD 值，且同文 :180 已声明为 `9a4e2b9` 快照，不应按「旧值漂移」处理，只需在表头注明快照口径；真正需要改的是把工作树批次值写成 current 的文档（如 fail-closed 加固 §6 与根 README）。checker note 的 37 行仍写 116/15，31 与 43 行写 144/17；评测器 README 768 写 15 条 S2，实际 17；fail-closed 加固 §0.2 仍写 133/163，§6 写 144/17。根 README 的 1,023 与本次工作树静态计数一致，但「复跑通过」缺可核对记录。当前计数（2026-11-17 收敛修复后）：`tests/res1_check.rs` 172、package 892、workspace 1,053。

**版本日期。** 设计头块 `Version: 0.2` 与 §10.2 的 0.1 冲突；[judge authority 实现](2026-11-15-res1-judge-authority-implementation.md) 的 J-12 与 §2.5 在 2026-11-16 被改写，但头块 `Updated` 仍是 2026-11-15。检查脚本不查 `Updated` 新鲜度，这类漂移只能靠评审。

### 4.3 导航与 caveat

**导航漏链。** 设计 §11.1 已加入 fail-closed 加固，但仍漏 [claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md)；该文被 claim-schema-decision 当作 profile/budget/anchor/G_min 的 current disposition。段落仍写「十七份报告都只提供 decision input」；加入后应为 18 份 research。

**caveat 清单不全。** `full RES-1 cap matrix not implemented` caveat（`res1_check.rs:4232`）说只列 checker 实际应用的 dimensions，但括号清单没有 `anchor.not_modeled`/`anchor.provenance_missing`/`anchor.method`（连同既有 anchor.* 维度都缺）；`anchor_checks_opt_in=true`（`:4238`）虽描述了这些 cap，但读者从主 caveat 会以为它们未建模。保持 `caveats.len()==10` 与 CLI 13 键 shape 不变的前提下，应把 anchor.* 维度补进括号清单或显式指向前一条 caveat。

### 4.4 check-docs 覆盖盲区

**默认面。** [check-docs.mjs](../tools/check-docs.mjs):727 的默认根是 `.agents/` 与 `docs/`，不扫根 README 与 package README；即使显式传入两份 README，也只查编码与链接，不查计数、行为句或能力清单。因此 README:768 的 15/17、README:775 的旧描述、根 README:29 的能力快照与 1,023 声明都不会被 `--strict` 发现。当前 117 篇 / 0 告警（含本报告；HEAD 为 115 篇）只证明默认面内部结构干净，不证明两份 README 与实现同步。

## 5. 仓库与提交前检查

**工作树事实。** `git status --short` 是 12 个已改路径加 3 个未跟踪路径（fail-closed 研究稿、本审计报告、一次性脚本）；`git diff --stat` 合计 751 insertions / 199 deletions；`git diff --check` 干净（四路审计）。未发现 `.playwright-mcp`、`*.tmp`/`*.log`/`*.bak`/`*.orig` 或 stash；`target/` 与 `参考项目/` 在 `.gitignore`。

**未跟踪文件。** [fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md) 已被设计 §11.1、checker note 与复盘链接，应随本批提交；评测器 README 没有指向它的链接。`.agents/tools/res1-omission-audit-workflow.js`（268 行）是一次性 workflow 脚本，`.agents/README.md` 规定该目录的配套机器脚本只有 `check-docs.mjs`，提交前应删除或移出仓库。本审计报告也是未跟踪文件，提交时必须显式决定纳入还是不进提交。

**范围扩展。** 本批同时改代码、测试与 8 份文档，`git diff --stat` 合计 950 行（751 insertions / 199 deletions），其中 checker 与三个测试文件约 892 行、文档约 58 行；review 时容易把 digest 变化误读成 cap 变化，或把文档行为句当作代码事实。建议至少把「规则 4 digest 投影」与「规则 1–3 cap」在提交说明里分开，把「文档状态同步」作为独立提交或至少在提交说明里单列。

**MSRV。** [Cargo.toml](../../Cargo.toml):14 声明 `rust-version = "1.85"`，但代码使用 1.88 才稳定的 let-chains（`res1_check.rs:1070` 与 `:3834`）和 1.87 才稳定的 `is_multiple_of`（`:3725`）；`packages/*/Cargo.toml` 都没有继承 `rust-version.workspace = true`。按 1.85 构建会失败，README 的 toolchain 说明也未更新。这是 P2，但会让「仓库可在声明 MSRV 构建」成为假声明。

**提交清单。**
1. 删除或移出 `.agents/tools/res1-omission-audit-workflow.js`；确认 fail-closed 研究稿与本审计报告的取舍。
2. 修 §4.1 的现行 survey 旧句（复盘等快照项只加限定）与 §4.2 的计数，或把整篇标为 9a4e2b9 快照并让当前状态只引用 fail-closed 加固 §6。
3. 给 golden 加精确 cap 集合断言，补 §3 列出的边界测试。
4. `cargo fmt --all --check`；`cargo clippy -p orsi-eval-demo --all-targets --offline -- -D warnings`。
5. `cargo test -p orsi-eval-demo --offline`（862）与 `cargo test -p orsi-core -p orsi-cli -p orsi-adapter-fixture --offline`（161），或单条 `cargo test --workspace --offline` 串行复跑；本次只复跑四个 RES-1 目标（144/8/27/44）。
6. `node .agents/tools/check-docs.mjs --strict`（117/0，含本报告；HEAD 为 115 篇），并对两份 README 单独跑显式路径。
7. `git diff --check`；只精确暂存自己的路径，提交带显式路径，禁 `git add -A`/`git add .`。

## 6. 复盘跟进

**说明。** 对照 [全面复盘](2026-11-16-res1-comprehensive-retrospective.md) §9 的 P0/P1/P2 风险登记与 §10 下一步，逐项给出本批后的状态。表内「已闭合」指本批代码或文档已落地且测试可核；「部分」指主路径已修但边界仍开；「开放」指本批未动。

| 级别 | 项 | 本批后状态 | 证据与剩余 |
|---|---|---|---|
| P0 | 机械 C2/C3 被当证据 | 部分 | 规则 1–3 已封无 anchor、缺 provenance、exact 正事件；`mechanical_only`/`planning_only`/`threshold_source` 机读字段仍未加；C3 sealed/verification_budget/VQ-VI receipt 仍开放 |
| P0 | C3 sealed 与 verification_budget 未建模 | 开放 | `SplitEntry`/`Budget` 仍不读 `sealed_enforcement`/`sealed`/access log/`verification_budget`；R1-8/R1-15 未签 |
| P0 | VQ/VI 未 verified | 开放 | checker 仍只读自报三字段；VQ-G5/G6、no-write/no-read receipt 与独立 verifier receipt 未建模 |
| P0 | anchor 自报与 exact 方法漏洞 | 部分 | exact 零事件已闭合；`min_anchor_n` 仍由 claim 自报、coverage 仍嵌套 `measured_n` 求和、阈值表未版本化、CP 未重算 |
| P0 | 阈值冲突未签 | 开放 | §3.3 与 §5.2 的 5 条/10pp 冲突、T-03 `point_or_upper` 读法、`G_min` 3 vs 4 仍由 owner 裁决 |
| P0 | C2 anchor 为 0 且无许可任务池 | 开放 | 外部资源与法务事项；本批不产生 C2 证据 |
| P1 | schema 与 checker 漂移 | 开放 | 规则 2 的 provenance C1 语义未在 schema 注记；judge `same_source` 全 family、defeater `minLength`、`design_match_exception` 仍不一致 |
| P1 | 文档 current 快照与计数漂移 | 开放且新增 | §4.1 的多处旧句（含已限定的快照清理项）与 §4.2 的计数；check-docs 仍不覆盖两份 README |
| P1 | digest 身份缺口 | 部分 | 四个身份字段已投影；`canonicalization_version` 仍缺，provenance presence 不进 digest，`freeze_receipt.digest` 未与 task/selection digest 绑定 |
| P1 | one-shot grant 语义被绕过 | 开放 | `max_uses` 仍只要求 >0，`expires_at` 不与 `measured_at` 或当前日期比较 |
| P1 | 仿真与 manifest 无聚合上限 | 开放 | `target_sizes`/`tasks`/`other_splits` 与 sim 的乘积无界 |
| P1 | judge 未校准、JVR 延后 | 开放 | 仍 advisory；J-09 未签，JVR 不读 |
| P1 | 单用户结构性限制 | 开放 | C3/C4、human-human κ、独立复现与第三方审计不可达 |
| P1 | 数据与法务许可未清 | 开放 | 逐 task license、NC 数据边界、法务意见仍未做 |
| P2 | MSRV 声明与实现不符 | 开放 | 1.85 声明 vs let-chains/`is_multiple_of`；package 未继承 |
| P2 | 慢测试成本 | 开放 | 两个 8000-replicate M5 测试仍在 |
| P2 | 重复统计/digest helper | 开放 | `is_leap_year` 与 Wilson 各有副本 |

**遗漏分类（含政策边界与已知排除项）。** N1 规则 1 提前返回可规避 REJECT（R1-3 政策边界，高影响，§2.1）——这是设计 §3.4 与 fail-closed 加固 §1.1「缺 anchor = NOT_RUN → C1」的直接结果，不是本批新代码遗漏，需 owner 裁决。N2 规则 2 不覆盖非 anchor split（已知排除项，高影响，§2.2）——fail-closed 加固 §1.2 明写另列，范围是非 anchor 的 gate/train/transfer 与不带 `execution_role=anchor` 的 sealed/confirmation，不是本批新代码遗漏。N3 规则 4 接受 schema-invalid 身份值并写入 digest，`grant_ref` 未知键碰撞（高，§2.4）；N4 规则 4 缺 `canonicalization_version`（中，§2.4）；N5 golden 不验证完整 cap 集合、4 条 vector 缺 `anchor.not_modeled`（中，§3.1）；N6 规则 2 的 manifest/README/anchor note/schema 注记未同步（中低，§3.3、§4）；N7 check-docs 不覆盖两份 README（中，§4.4）；N8 设计 §11.1 漏 consolidation 且「十七份」未更新（中，§4.3）；N9 根 README 能力清单过期、1,023「复跑通过」缺 transcript（中低，§4.1）；N10 设计 §10.2 版本 0.1 vs 头块 0.2（中，§4.2）；N11 judge authority 的 `Updated` 未随 2026-11-16 改动（低，§4.2）；N12 三份 fixture 全是 C1、规则 1–3 无 fixture 级覆盖（低，§3.6）；N13 diagnostic anchor、C4 文案、组合 cap、typed error 无测试（低，§2.1、§2.3、§3）。

## 7. 优先级与下一步

### 7.1 现在能修（无需 owner 裁决）

**文档状态同步。** 修 §4.1 列出的旧句（快照项只加限定或清理，不改 HEAD 值）与 §4.2 的计数；把复盘 §5.2 表头标为 `9a4e2b9`/HEAD `5fd77bb` 快照（1,012/851/133/163/374），并另列工作树 1,023/862/144/385/165；修 checker note 37/32、评测器 README 768/775、anchor manifest note 18、根 README 29 的能力清单与 1,023 声明；在设计 §11.1 补 consolidation 链接并把「十七份」改为 18；修 §10.2 的版本句；把 judge authority 的 `Updated` 改为 2026-11-16。

**测试精确化。** 给 `assert_case` 加完整 cap 集合与 finding 多重集断言；4 条 C2 vector 补 `anchor.not_modeled`；补 C2 `anchor:null`、`anchor:{}`、未引用 anchor split、非 anchor provenance 反向 pin、manifest provenance 断言、`grant_ref:{}`/全 null/非字符串 identity、tost 第二分支 C2、diagnostic anchor 分支、负数/非整数 typed error、C4 no-cap 文案；加 lite+无 anchor、缺 provenance+same-code、exact+point regression 的表驱动组合测试；在 `res1_anchor_manifest.rs` 的 `anchor_claim()` 补 `provenance_class:"real_task"`、`exposure_status:"sealed_read"` 与 `evaluation_points`，并断言 C2。

**文档与 caveat 的单点修补。** 把 anchor.* 维度补进 `full RES-1 cap matrix not implemented` 的括号清单，保持 caveats.len()==10；给 schema 的 `provenance_class` 加 `x-orsi` 注记（缺省/null -> C1 cap），或明确声明 schema-valid 与 checker-C2 的分叉；评测器 README 的 15 改为 17 并补总 vector 165。

**仓库卫生。** 删除或移出 `.agents/tools/res1-omission-audit-workflow.js`；确认 fail-closed 研究稿与本审计报告的提交取舍；按 §5 的清单串行跑 fmt/clippy/tests/check-docs，并补一份提交说明或 transcript 支撑根 README 的 1,023「复跑通过」。

**输出契约。** 给 `--res1-check` 加 additive `mechanical_only=true` 与 `threshold_source="claim"`，给 plan/manifest/sim 加 `planning_only=true`；这需要同批改 README 的 13 键 shape 测试与 CLI/golden 断言，但与四条规则分开评审。若暂时不做，至少把「输出没有机读 mechanical_only 字段」写进 README 的 caveat。

### 7.2 需 owner 裁决

**规则 1 的政策。** 缺 anchor 的 C2/C3 improvement 是保持 C1，还是改 UNSCORED/insufficient 或 typed error；是否要求显式 anchor NOT_RUN receipt 并与 digest/ledger 绑定；是否给 C4 之外的所有 C2+ 声明统一「无 anchor = 不可评分」。这直接决定 §2.1 的规避是否被关闭，属于 R1-3。

**规则 2 的范围。** 非 anchor split（gate/train/transfer/confirmation/sealed）的 provenance 是否也应 cap；未被 `split_refs` 引用的 anchor split 是否应影响整份 claim；缺省 provenance 与显式 `real_task` 的 digest/grade 分歧是否接受。涉及 §6.2 的「分数」定义与 canonicalization。

**规则 4 的输入契约。** checker 是否校验 `grant_ref` 三键、`approval_mode` enum、`verifier_id`/`calibration_id` 非空，还是明确保持 digest-only 投影并接受 schema-invalid 输入；`grant_ref.linkage` 是否投影；`canonicalization_version` 落在报告字段、模块常量还是文档；J-12 的旧口径如何改写。涉及 R1-13/R1-17。

**diagnostic 与 anchor。** D claim 携带 opt-in anchor 对象时，`E_ANCHOR_EVENTS` 等 error 是否应 invalidate；anchor 回归与方法 cap 是否需要家族中立版本。

**one-shot grant。** 是否要求 `max_uses=1`，`expires_at` 是否必须晚于 `measured_at` 或当前日期。

**阈值与 schema。** R1-3 的 5/10/29/59、R1-6 的统计默认值、T-03 读法、`G_min`；schema 是否条件必填 `anchor`/`plan_ref`/`verification_budget`/`contamination`。

### 7.3 需外部资源

**C2 证据池。** 足够的 post-cutoff `real_task` + `sealed_read` + 许可清楚的 anchor 任务；没有就保持 `blocked`/`NOT_RUN`，不用公开源凑数。

**独立性与审计。** 第二/第三标注者、独立 verifier receipt、独立审计者与第二 principal；否则 C3/C4 与 judge 校准仍不可达。

**数据与法务。** 逐 task license、NC 数据边界、对外材料使用的书面意见。

## 8. 覆盖限制

**已读。** `res1_check.rs` 的四条规则区域（`parse_anchor`、`check_anchor`、`cap_findings`、`normalize_*`、`request_digest`、caveats），`tests/res1_check.rs` 的规则 1–4 测试与计数，`tests/res1_golden.rs` 的 8 个表驱动函数与 7 张 vector 表的计数断言，`tests/res1_schema.rs` 的 null parity，`tests/res1_anchor_manifest.rs` 的 `anchor_claim` 与 round-trip，schema 的 `verifier_id`/`calibration_id`/`grant_ref`/`approval_mode`/`provenance_class`，设计 §10.2/§11.1/§3.3/§5.2/§6.2 的执行状态，README 的两段 `--res1-check` 与测试清单，根 README 的当前状态段，复盘 §1/§4.4/§5.2/§6.3/§9/§10，fail-closed 加固全文，以及 5 份 current survey 的相关行。

**未逐行读。** `src/res1_check.rs` 全文（约 4,300 行）只读了规则相关区段；`src/res1_anchor_sim.rs`、`src/res1_anchor_manifest.rs` 未重读；`tests/res1_plan.rs` 与 `tests/res1_anchor_sim.rs` 只核计数；`schemas/res1-claim-1.schema.json` 只读相关定义；`docs/` 与 117 篇默认面文档（含本报告）未逐篇审计。

**未跑。** 综合阶段未重跑四路审计的 `/tmp` CLI 探测；未跑全 workspace 单条 `cargo test --workspace --offline`、`cargo clippy`、`cargo fmt --check`（这些结果来自四路审计）；未跑 `--res1-plan`/`--res1-anchor-sim` 测试目标；未检查 git stash、历史提交与远端状态；未做法务或数据许可核查。

**计数口径。** `#[test]` 静态计数与实跑目标数一致；golden 165 由各表断言固定：negative/boundary/positive/S2/judge 用 `cases.len()`，profile 用 `negatives==12`/`positives==12`，re-grade 用 `transitions==49`/`==25`；profile 与 re-grade 只是没有 `cases.len()` 形式的单一断言，24/74 仍有机器计数。

## 9. Implementation status（2026-11-16，身份校验批次）

**N3 已关闭。** 四个身份字段现在在 `parse_claim`/`parse_approval_grant` 内做 schema 级校验，全部落成 `CheckError::InvalidClaim`（message 以 JSON Pointer 开头，CLI exit 1、只写 stderr、不产出 `res1-check-1` 报告与 `request_digest`），不新增 `E_` 码。`approval_mode` present 非 null 时必须落在四值 enum；`grant_ref` present 非 null 时必须是闭合对象，`grant_id`/`grant_digest`/`grant_version` 按 schema 顺序拒绝缺失、非字符串与空串，未知键取字典序首个；兄弟键 `linkage` 只校验 enum、不投影；`verifier_id` 必须非空字符串，`calibration_id` 必须是字符串但空串合法。`approval_grant` 与 `verifier` 顶层也按 `$defs` 的 `unevaluatedProperties: false` 拒绝未知键（字典序首个，path 按 RFC 6901 转义 `~`/`/`），因此 `approvalMode`/`grantRef`/`verifierId`/`calibrationId` 这类拼写错误是 typed error，不再被静默忽略。§2.4 的「输入校验缺口（高）」条目及其「四路探测实测」描述是本次实现前的快照，不再是现行行为。本报告 §2/§3 的 1,023/862/144 是 fail-closed 批次快照；身份校验后为 1,034/873/154/28（2026-11-16 实测），详见 [身份字段校验](2026-11-16-res1-identity-validation.md)。

**N4 仍开放。** `canonicalization_version` 未引入；malformed 身份输入从「valid 报告 + digest」变为 typed error，旧 ledger 中由这些输入产生的 digest 不可复现，本批只在 checker note 与 README 记录该行为变化。

**兼容与计数。** 合法值的 present-only/default-aware 投影不变，`claim()` 的 `0cf90557…`、两份 fixture 的 `a1e0a3fc…` 与四身份字段齐全的新硬 pin `53327f12…` 保持；`tests/res1_check.rs` 154 项（本报告 §3.5 列的「未覆盖」身份用例已补，另加 `approval_grant`/`verifier` 未知键与 RFC 6901 转义 pointer 负例），`tests/res1_schema.rs` 28 项（身份字段 parity），`tests/res1_golden.rs` 165 条 vector 不变（`check()` 在 typed error 上 panic，`ExpectCase` 无 pre-report 形态）。`grant_ref.linkage` 投影、`calibration_id` 收紧、身份字段改 required 与 d1 语义写进 schema 条件仍待 owner。fail-closed 加固 §3.4/§5.7/§6.1 的「未知键与内层 null 不改变 digest」表述在本批次后不再成立，是 pre-identity 快照，需该文同批更新。

**提交面与范围扩展。** `tests/res1_schema.rs` 的身份 parity 测试（`identity_fields_parity_with_the_parser`）超出 `.agents/tools/res1-identity-validation-workflow.js` 原始 allowlist；本轮按显式批准的范围扩展保留该测试并随身份批次审查，workflow 脚本的 allowlist 未同步，登记为已知漂移。身份批次的 fail-closed 前序改动与文档按 fail-closed 加固 §6 另行评审，不混入本批提交。

## 10. Implementation status（2026-11-16，覆盖加固批次）

**已落地。** 新增 `packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json`（`claim_id=res1-c2-anchor-fixture-001`），固定 C2 anchor-backed 正向路径：`valid=true`、`effective_grade=C2`、`findings=[]`、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`、`anchor.status=ok`、`anchor.caps=[]`、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、`caveats.len()==10`。它是合成测试数据，`evidence_level=production` 只为避开 `mechanism_demo` 的 C1 cap，不能发布、采纳或引用为 C2 证据。`tests/res1_check.rs` 154→157（lite C2 双 C1 cap、缺 provenance + same-code 双 C1 cap、exact 正事件 + point 回归双 error/双 cap、diagnostic exact 正事件 invalid 但无 C cap 四条组合断言，配 `cap_pairs` 完整集合与 `finding_triples` 顺序断言）；`tests/res1_schema.rs` 28→29（C2 fixture 根 shape、嵌套键声明、checker 往返与 digest pin）；`tests/res1_golden.rs` boundary 11→12、vector 165→166。checker 语义、active schema、CLI 13 键 shape 与旧 pin 不变；主 caveat 的已实现维度补 `anchor.not_modeled`/`anchor.provenance_missing`/`anchor.method`，未实现侧保留 `anchor thresholds outside the opt-in anchor object`。

**正文快照登记（本批关闭但未改正文）。** 本批可改范围限定为 fixture、三个测试、checker caveat、评测器 README、checker note、设计 §3.3 状态句与本审计。下列正文仍保留批次前口径，按「覆盖加固批次前快照」读取，关闭证据见上段与对应测试：§2.3:62（diagnostic exact 正事件「没有任何测试」）、§3.6:120/122（组合行为「没有测试固定」与「规则 1–3 没有任何 fixture 级覆盖；仓内也没有 C2+ claim」）、§4.2:159（工作树 144/165）与 §4.1:152-154（评测器 README:768 的 15 条 S2 anchor vector / 总 vector 165、根 README 1,023 与能力快照）。当前计数：`tests/res1_check.rs` 157、`tests/res1_schema.rs` 29、golden 166 条 vector、`cargo test -p orsi-eval-demo --offline` 877 项；根 README 已在本批后续同步为 1,038 项，workspace 当前静态计数为 1,038 项（877 + 其他包 161；本批新增 4 项）。全面复盘、C2 anchor readiness、readiness review、claim schema consolidation、身份字段校验与 fail-closed 加固中的旧句（仍写「缺 anchor 只 warning / grade 不变」或「只有三份 C1 fixture」）同样不在本批 allowlist；本批已更新 checker note/identity/readiness/coverage/mutation/second-pass 的指定行，仍保留的批次前快照以各文标注为准。当前计数（2026-11-17 收敛修复后）：`tests/res1_check.rs` 172、package 892、workspace 1,053。

**延期与 caveat 措辞。** `tests/res1_anchor_manifest.rs` 的 `anchor_claim()` 仍不写 `provenance_class`/`exposure_status`/`evaluation_points`，manifest round-trip 的 claim 仍是 C1（N6）；该文件不在本批 allowlist，补字段与 `effective_grade=C2` 断言登记为后续批次。评测器 README 的 manifest 填写契约（README:393）已补这三个字段与对应 `anchor.provenance_missing`/`anchor.exposure`/`anchor.single_arm` C1 的说明。主 caveat 已改为区分 `anchor.not_modeled`（缺顶层 anchor 对象）与对象内的 `anchor.provenance_missing`/`anchor.method`，并点名其余已实现的 `anchor.*` 维度；`caveats.len()==10` 与 CLI 13 键 shape 不变。

## 相关

- [RES-1 fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)：四条规则的依据、兼容影响、digest 投影与排除项。
- [RES-1 全面复盘](2026-11-16-res1-comprehensive-retrospective.md)：P0/P1/P2 风险登记、陈旧计数与下一步。
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)：§3.3 上限矩阵、§5.2 零事件上界、§6.2 provenance、§10.2 版本、§11.1 决策导航。
- [checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)：`--res1-check` 的当前实现状态与旧 digest pin。
- [评测器 README](../../packages/orsi-eval-demo/README.md)：`--res1-check` 输入输出、cap 规则、测试清单。
- [res1_check 实现](../../packages/orsi-eval-demo/src/res1_check.rs) 与 [res1_check 测试](../../packages/orsi-eval-demo/tests/res1_check.rs)、[res1_golden 测试](../../packages/orsi-eval-demo/tests/res1_golden.rs)、[res1_schema 测试](../../packages/orsi-eval-demo/tests/res1_schema.rs)、[res1_anchor_manifest 测试](../../packages/orsi-eval-demo/tests/res1_anchor_manifest.rs)：本报告引用的代码与断言。
- [claim schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)：四个身份字段与 provenance 的已声明形状。
- [check-docs.mjs](../tools/check-docs.mjs)：默认扫描面与检查能力。
- [根 README](../../README.md) 与 [Cargo.toml](../../Cargo.toml)：能力清单、测试声明与 MSRV。
- [C2 anchor readiness](2026-11-15-res1-c2-anchor-readiness.md)、[claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md)、[offline pilot](2026-11-15-res1-offline-pilot-construction.md)、[J1 judge 校准](2026-11-15-res1-judge-calibration.md)、[readiness review](2026-11-14-res1-readiness-review.md)：§4.1 的旧行为句来源。