# RES-1 机械加固后实施审计：五项落地的验证、空白 `split_id` 与日期序规避路径、文档计数核对

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：本报告综合三路只读结果，复核 2026-11-16 机械加固批次五项改动的落地、198 次后实施变异、文档与计数，确认基线、计数、N1 回归 pin 与 C2 digest 成立；当时记录的三个新暴露机械缺口（`split_id` 纯空白仍被接受、`E_DATE_ORDER` 在删除 anchor 后可洗成 C1、`anchor.status` 与日期序 error 不一致）已在同批后审计修复中处理（`split_id` 非空白、日期序删除 anchor 路径披露并加回归 pin、`anchor.status` 计入 anchor-scoped 日期序 error），仍属 owner 的 N1 政策与 digest canonicalization 保持未闭合；当时记录的文档漂移（全面复盘 §1 与 §6.3、覆盖加固 §0）也已按当前行为改写或标快照。

## 0. 范围、方法与边界

**审计对象。** 当前未提交工作树上的机械加固批次：[机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md) 记载的五项改动——`claim_id`/`change.case_id` 与 `parent_claim_id` 的 ECMA-262 `\S` 非空白口径、`anchor.non_inferiority.prereg.frozen_at` 的日期序 `E_DATE_ORDER`、重复 `split_id` 的解析层 typed error、N1 删除 anchor 规避路径的 caveat/README 披露与回归 pin、C2 fixture 的显式 gate provenance——对应实现见 [res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs) 与 [tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs)，契约见[评测器 README](../../packages/orsi-eval-demo/README.md) 与 [checker note](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)。

**方法。** 三路只读结果分别覆盖后实施变异、文档与计数、实现 diff：变异面共 198 次 CLI 运行（`run.py` 84、`run2.py` 25、ECMA 字符矩阵 44、parent/minLength 16、追加 29），全部用当前 `target/debug/orsi-eval-demo --res1-check <path> --json`，临时 claim 位于 `/tmp/res1-audit2/cases`；文档面用 `cargo test --workspace --offline -- --list`、`node .agents/tools/check-docs.mjs --strict`、`rg` 静态计数与逐文件阅读；diff 面逐段重开 `res1_check.rs` 的 `is_ecma_whitespace`/`is_blank_identity`/`field_non_blank_string`、`check_dates`、`check_lineage`、`parse_claim`、`check_anchor`、`cap_findings`、规范化与 caveat 代码，并实跑 `cargo test -p orsi-eval-demo --offline` 与 `cargo fmt --check`。综合阶段重跑基线 fixture、空白 `split_id`、prereg 日期序及其删除 anchor 版本，并核对 schema 与实现行号。

**基线。** C2 fixture `res1_claim_c2_anchor_v0.json` 输出 exit 0、`valid=true`、`effective_grade=C2`、`findings=[]`、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、`caveats.len()==10`、`anchor.status=ok`、`anchor.count=29`、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`；gate split 显式 `provenance_class=real_task` 与缺省、`null` 三者同 digest。

**计数基线。** `tests/res1_check.rs` 165 项、`tests/res1_schema.rs` 29 项、`tests/res1_golden.rs` 8 个测试函数/166 条 vector、`tests/res1_anchor_manifest.rs` 44 项；包内 `cargo test -p orsi-eval-demo --offline -- --list` 885 项，workspace 1,046 项；默认文档面 123 篇/0 告警（含本报告；不含本报告为 122 篇，§1/§3 同口径）；`cargo clippy --workspace --all-targets --offline -- -D warnings` 与 `cargo fmt --check` 均 exit 0。

**边界。** 初版审计只读并只新增本文件，不改代码、不改现有文档；同批后审计修复随后改动了 `res1_check.rs`、`tests/res1_check.rs`、`tests/res1_schema.rs`、评测器 README、设计 §11.1、全面复盘、覆盖加固与两篇 note（见 §2.1 状态与 §5），因此「不改代码、不改现有文档」只描述初版审计阶段。`valid=true` 与 `effective_grade=C2` 只表示机械规则没有 error finding 且未被更严 cap 降级，不证明证据真实、统计有效或 grade 应得。fixture 是合成测试数据；变异只证明机械接受/拒绝面，不做外部 anchor 池、真实 sealed 平台、模型调用或 suite 重跑。所有 CLI 结论只对当前工作树的调试二进制成立；schema 本身没有 JSON Schema validator，`pattern` 口径以 ECMA-262 为准。

**与既有报告的关系。** [变异审计](2026-11-16-res1-mutation-audit.md) 记录机械加固前的 fail-open 清单与 owner 边界；[第二轮遗漏审计](2026-11-16-res1-omission-audit-second-pass.md) 记录覆盖加固后的残余缺口与仓库卫生；[fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)、[身份字段校验](2026-11-16-res1-identity-validation.md) 与 [覆盖加固](2026-11-16-res1-coverage-hardening.md) 是三个更早批次。本报告只处理机械加固批次落地后的验证与残余，不重复前文的完整矩阵。

## 1. 已落地与验证

**身份字段非空白。** `claim_id` 与 `change.case_id` 现在经 `field_non_blank_string` 要求至少一个不属于 ECMA-262 `\s` 的字符：空串、空格、TAB、U+FEFF 都是 `CheckError::InvalidClaim`，CLI exit 1、stdout 为空、不产出报告与 digest；U+0085（NEL）与 U+200B 被接受。`split_id` 的 22 字符矩阵（16 拒绝 + 6 接受）逐项与 node 的 `/\S/` 一致：TAB、LF、VT、FF、CR、SP、NBSP、OGHAM、EN QUAD、HAIR SPACE、LS、PS、NNBSP、MMSP、IDEOGRAPHIC SPACE、U+FEFF 拒绝；NEL、ZWSP、WJ、ZWNJ、ZWJ、LRI 接受；`claim_id` 与 `case_id` 共用同一 helper，测试只固定代表性空白与 U+0085 接受分支。带前后空格但仍含非空白字符的 ID 合法、字符串不 trim，digest 与去空格版本不同；这条由 `ids_with_surrounding_whitespace_are_valid` 固定。

**`parent_claim_id` 同口径。** lineage 检查改用 `is_blank_identity`：`generation>0` 时空串、空格、TAB、U+FEFF 记 `E_LINEAGE_PARENT`、`valid=false`；U+0085-only 与 U+200B-only 被接受；`generation=0` 带字符串仍记 `E_LINEAGE_ROOT_PARENT`；self-parent 记 `E_LINEAGE_PARENT`；测试只固定代表性 parent 字符（空串、空格、U+FEFF 拒绝；U+0085 接受），没有逐字符 parent 矩阵，实现与 schema 的 `\S` 口径由 `is_blank_identity` 共用。

**prereg 日期序。** `anchor.non_inferiority.prereg.frozen_at` 晚于顶层 `measured_at` 时记 `E_DATE_ORDER`，path 为 `/anchor/non_inferiority/prereg/frozen_at`，`valid=false`，`effective_grade` 仍为 C2 且无新增 cap；相等与更早均 `valid=true`/C2。无效日期、缺 `prereg`、缺 `frozen_at`、`prereg:null` 都是 typed error（exit 1、无报告），这些路径不能绕过日期序。

**重复 `split_id`。** 非空白重复仍由 duplicate 分支报 typed error 并回指首次使用；纯空白 ID 现在先命中断言空白 typed error（仍 exit 1、无报告），不再进入重复判定。gate 与 anchor 内的重复、跨 role 重复都 exit 1、typed error、无报告；pointer 指向后出现项 `/splits/{later}/split_id`，message 回指首次使用 `/splits/{first}`，实测 `later=2`/`first=0`、`later=2`/`first=1`、`later=1`/`first=0` 三组均正确；唯一 ID 不误伤；`anchor.split_refs` 与 `evaluation_points` 的重复也仍是 typed error。

**N1 披露与回归 pin。** `anchor_checks_opt_in` caveat 保持第 9 条、caveats 总数仍 10、顺序与前缀不变；正文写明删除顶层 `anchor` 可把已测 `E_ANCHOR_REGRESSION`/REJECT 洗成 `valid=true`/C1，digest 与从未带 anchor 相同，并限定该 C1 只在回归是唯一 error 且无更强 cap 时成立；评测器 README:328 有同内容段落。回归 pin `anchor_regression_deleted_anchor_is_valid_c1_with_clean_digest` 断言的是库级 `check_value` 报告事实：回归 claim `valid=false`、REJECT、`E_ANCHOR_REGRESSION` 且 `anchor.status=rejected`；删除后 `valid=true`、C1、`W_ANCHOR_NOT_MODELED`；digest 等于干净删除、不同于回归版。digest 前缀 `ededef50576f…`/`afbc4539ac89…` 来自 §2.5 的 CLI 变异复跑；「回归版 exit 1」来自本轮 CLI 复跑（§2.5 只记录 digest 与 valid/UNSCORED，未记录退出码），不是该 pin 的断言。叠加 `budget.usage_match=unknown` 删除后为 `valid=true`/UNSCORED；再叠加 `E_CANDIDATE_DIGEST_SAME` 仍 `valid=false`/C1。

**C2 fixture provenance。** `gate-1` 显式 `provenance_class=real_task`；checker 只遍历 anchor split 的 provenance，非 anchor provenance 不读、不施加 cap；规范化把 `real_task` 视为默认值省略，digest pin 仍为 `92a1891b…`。fixture 的 `claim_id` 含 fixture、gate split 不带 `measured_n`/`task_count`，`res1_schema` 的 29 项测试固定这些声明与报告输出。

**计数与工具。** 静态 `#[test]` 计数 165/29/8/44 与 `--list` 一致；golden 8 个函数内的 166 条 vector 分项为 17 negative、12 boundary、15 positive、24 profile、74 re-grade、17 S2 anchor、7 judge；包内 885、workspace 1,046；后审计修复批次复跑 `cargo test -p orsi-eval-demo --offline` 与 `cargo test --workspace --offline` 均 exit 0；package clippy `--all-targets -D warnings` 与 `cargo fmt` 干净；`node .agents/tools/check-docs.mjs --strict` 为 123 篇/0 告警（含本报告；不含本报告 122 篇）；`res1_claim_v0.json` 与 `res1_claim_system_v0.json` 复跑仍 `valid=true`/C1/digest `a1e0a3fc8fb3…`/caveats 10，canonical loop fixture 仍按设计不是 `--res1-check` 输入（schema-only）。

## 2. 后实施变异矩阵

以下只列后实施变异暴露的差异与关键 notable pass；digest 为实测前缀，`…` 表示省略。

### 2.1 新暴露的回归与新 fail-open（`split_id` 与 `anchor.status` 已修；日期序路径只披露 + pin）

**新遗漏一：`split_id` 纯空白仍被接受（medium，已修）。** 修复前 `res1_check.rs:1228` 对 `split_id` 仍调用 `field_non_empty_string`，而 active schema 的 `$defs/split.properties.split_id`（`schemas/res1-claim-1.schema.json:571`–`:575`）要求 `minLength: 1` 加 `pattern: "\\S"`；checker 与 schema 不一致，且与本批 `claim_id`/`case_id` 的收紧口径不一致。实测 gate split `split_id=" "` → exit 0、`valid=true`、C2、`findings=[]`、digest `b16307bc8653…`；`split_id=U+FEFF` → `valid=true`/C2/findings 空；anchor split `split_id=" "` 且 `anchor.split_refs=[" "]` → 有效 C2；两个视觉空白的 anchor split（`" "` 与 TAB）可同时存在，合计 `anchor.count=29` 后仍 C2/findings 空。矩阵中的 16 个 ECMA whitespace-only 字符全部被接受；同一矩阵下 `claim_id` 全部拒绝。修复方向是把 `split_id` 改用 `field_non_blank_string`（与 claim/case 同口径），补 22 字符矩阵与 schema parity 断言，并把 README:318 的「非空且唯一」改为「非空白且唯一」。已修：`split_id` 已改用 `field_non_blank_string`，22 字符矩阵与 schema parity 断言已加，README:318 已改为「非空白且唯一」；以下保留原始实测（16 个纯空白字符曾被接受、两个视觉空白 anchor split 可共存）作为修复前证据。

**新规避路径二：`E_DATE_ORDER` 可被删除 anchor 洗掉（medium，已披露 + 回归 pin，行为未改；改判归 R1-3）。** 新增日期序检查位于 `check_dates`，只在 `claim.anchor` 存在时执行。实测 prereg `frozen_at=2026-12-01`、`measured_at=2026-11-16`：带 anchor 时 exit 1、`valid=false`、唯一 finding 为 `E_DATE_ORDER`（path `/anchor/non_inferiority/prereg/frozen_at`）、`effective_grade` 仍 C2、digest `6e285dd43d1a…`；删除顶层 `anchor` 或置 `anchor:null` 后 exit 0、`valid=true`、C1、digest `afbc4539ac89…`，与干净删除完全相同，且无 `E_DATE_ORDER`。修复前 caveats 仍 10 条，`anchor_checks_opt_in` 与 README:328 只披露 `E_ANCHOR_REGRESSION`/REJECT 这一路径，没有这条日期序路径的披露，也没有相应回归 pin。本批已完成最小修复：该路径已写进 `anchor_checks_opt_in` caveat 与 README N1 段，并加回归 pin `anchor_prereg_date_order_deleted_anchor_is_valid_c1_with_clean_digest`（只披露，不改政策）。Owner 归属拆开：缺 anchor 的 C1 政策与 NOT_RUN receipt 改判归 R1-3；把 anchor 存在性本身写入 `request_digest` 属 R1-13/R1-17 的 canonicalization；把日期序 error 改成 typed error 是 checker 输入契约选择，不是 R1-3 的阈值/政策项。

**报告不一致三：`anchor.status` 仍为 `ok`（low，已修）。** `E_DATE_ORDER` 由 `check_dates` 在 `check_anchor` 之外追加，而 `anchor.status` 只汇总 `check_anchor` 内的 findings/caps：`seen_error` → `rejected`、有 cap → `capped`、仅 warning → `warned`、否则 `ok`（`res1_check.rs:3132`–`:3141`）；`check_dates` 的 anchor-scoped error 不进入这个 status。同一个 future prereg claim 的唯一 error path 在 `/anchor/...` 下，但报告给出 `anchor.status="ok"`、`anchor.caps=[]`；`check_anchor` 内的回归或覆盖 error 则会把 status 置为 `rejected`。已修：选择让 `check_dates` 返回标志、`check_anchor` 把 anchor-scoped `E_DATE_ORDER` 计入 `status=rejected`，因为该 error 的 path 在 `/anchor/...` 下，`status=ok` 会与 findings 自相矛盾；无 cap/grade/digest 变化，已在日期序测试中断言。未选「只文档化 status 只覆盖 `check_anchor`」的路径。原 `res1_check.rs:3132`–`:3141` 的固定行号引用改为按 `check_anchor` 的 status 聚合描述。

### 2.2 ID 空白口径

**claim/case/parent 已按 ECMA 口径闭合。** `is_ecma_whitespace` 的集合与 ECMA-262 `\s` 一致（TAB 至 CR、SP、NBSP、U+1680、U+2000–U+200A、LS、PS、NNBSP、MMSP、IDEOGRAPHIC SPACE、U+FEFF），刻意排除 U+0085；`is_blank_identity` 与 schema 的 unanchored `\S` 语义等价。`field_non_blank_string` 只用于 `claim_id`、`change.case_id` 与 `split_id`（后审计修复后），没有误用到其它 minLength-only 字段；字符串原样保存、不 trim。

**`split_id` 曾是唯一的 schema parity 缺口，现已闭合。** checker 与 schema 的 `minLength: 1` + `pattern: "\\S"` 已对齐；22 字符矩阵由 `blank_split_id_is_a_typed_error` 对 `split_id` 逐项执行（16 个 whitespace-only 拒绝，NEL/ZWSP/WJ/ZWNJ/ZWJ/LRI 接受）；`claim_id` 与 `case_id` 共用 `field_non_blank_string`，测试只覆盖代表性空白与 U+0085 接受分支。`README:318` 已改为「非空白且唯一」。其它 minLength-only 字段仍是既有范围，不在本批。

**其它 minLength-only 字段属既有范围。** `baseline_digest`、`candidate_digest`、`prereg_id`、`prereg_digest`、`grant_id`、`grant_digest`、`grant_version`、`task_set_digest`、`diff_scope` 条目与 `disjoint_from[].split_id` 的纯空格仍被接受；active schema 对这些字段只有 `minLength: 1`、无 `pattern: "\\S"`，checker 与 schema 一致，因此不是本批新增的 `\S` 遗漏。是否收紧是 owner/schema 决策，不由 checker 单方面改。

### 2.3 日期序

`frozen_at` 晚于 `measured_at` 报 `E_DATE_ORDER`；相等与更早合法；invalid date、缺 `prereg`、缺 `frozen_at`、`prereg:null` 都是 typed error，无法通过畸形 prereg 绕过。删除 anchor 的规避见 §2.1；本批已披露并加回归 pin，政策（error-not-cap 与缺 anchor 的 C1）未改，改判归 R1-3。`measured_at` 仍可自报为未来日期，使 `prereg <= measured_at` 轻易成立；时间戳/receipt 锚定属更后的设计。日期序 error 不 cap 与 split 级 `frozen_at` 晚于 `measured_at` 得 `anchor.freeze` C1 存在口径不对称，只读 `effective_grade` 的消费者可能把 post-measurement prereg 的 C2 看得比 late-freeze 的 C1 更可信；保持 error-not-cap 需在 caveat 写明 grade 必须与 valid 一起读，改 cap 属 owner。

### 2.4 重复 `split_id`

重复在解析层拒绝，pointer 指向后出现项、message 回指首次使用；gate/anchor 内、跨 role 的非空白重复均覆盖；纯空白 ID 现在由空白断言拒绝，不再进入重复判定。唯一 ID 不误伤。判重仍是 exact-string：大小写、Unicode 归一与首尾空白变体视为不同 ID，是否需要归一化属设计/owner。判重在 role 解析之前执行，因此「第二个 split 既重复又 role 非法」先报 duplicate；两种都是 typed error，行为确定。`disjoint_from` 的重复 entry 仍被接受（overlap=0 时无效果，>0 时同 cap 去重），是否在 parse 层拒绝属低风险机械项。

### 2.5 N1

回归 claim 与删除 anchor 的三方 digest 对照成立：回归 `ededef50576f…`、删除 `afbc4539ac89…`、干净删除同 `afbc4539ac89…`；`usage_match=unknown` 删除后 UNSCORED；`E_CANDIDATE_DIGEST_SAME` 叠加后仍 `valid=false`。caveats 数量与披露文本由测试钉住。N1 仍是已知限制，不是已修；改判属 R1-3。

### 2.6 owner 项未被误实现

gate provenance `synthetic`/`public_benchmark_proxy`/absent/null 均 C2；transfer `synthetic`/absent/`measured_n=0` 均 C3；C3 base 加 `sealed_enforcement=unverified` 与 `=verified` 同 digest `977eabee19cc…`、均 C3（该字段不读、不进 digest）；`verification_budget={}` 与 `{status:below_required}` 均 C2、digest `92a1891b…`；`contamination.status=confirmed` 均 C2、digest `92a1891b…`；gate 无 `measured_n` 与 `measured_n=0` 均 C2；root/anchor/split/budget 未知键均 C2、digest 不变；`status=revoked`、`plan_ref`、`scope`/`horizon` 不改 digest；gate provenance `synthetic` 会改 digest（`64992bfc…`）但不改 grade，显示 digest canonicalization 与 cap 面仍不一致。以上全部仍未被误实现，也全部仍未闭合。

## 3. 文档与计数

**计数一致。** 静态 `#[test]` 与文件内断言均为 `res1_check` 165、`res1_schema` 29、`res1_golden` 8 个函数/166 条 vector、`res1_anchor_manifest` 44；包内 885、workspace 1,046 与 `--list` 一致；`cargo test --workspace --offline` 实跑 exit 0；`check-docs --strict` 为 123 篇/0 告警（含本报告；不含本报告 122 篇）；`git diff --check` 干净。

**README 与笔记。** 根 [README](../../README.md) 已改 1,046 项测试，`--res1-check` 概述把「畸形身份、空白或重复 `split_id`」列为 parse 层 typed error，与当前实现一致；[评测器 README](../../packages/orsi-eval-demo/README.md) 的输入契约、N1 已知限制（:328）、C2 fixture 免责（:775）与测试清单（:769）已同批更新：:318 改为「非空白且唯一」并补 schema pattern 说明，测试清单与计数改为 165。`res1-check-validator` note 与[机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md) 已记录后审计修复、165/885/1,046 计数与 `split_id`/`anchor.status`/日期序行为，链接均可解析。

**文档漂移（大部分已修，仍有遗留）。** 修复前，全面复盘 §1:51 以现在时保留 fail-closed 前的旧行为句（缺 anchor 只 warning、exact 不要求零事件、provenance 缺省不 cap），§6.3:293/:297/:305 同样按现在时描述加固前行为；覆盖加固 §0:11 以「当前工作树」说仓库没有独立 C2 fixture，而同一报告已新增该 fixture。§1:51 与 §6.3:297/:305、覆盖加固 §0:11 已按当前行为改写或标 `9a4e2b9`/覆盖加固前快照；§6.3:293 仍把 `anchor_exact_events_above_coverage_is_error` 写成 11/10/1 三种事件数都断言 `anchor.status=rejected`，而测试只在 11 分支断言 status（10 与 1 只断言 invalid、`E_ANCHOR_EVENTS` 与 `anchor.method` C1），该句留作 open doc fix（见 §7.3 文档准确性项），本清单保留为修复前证据。

**七份旧行为句。** C2 anchor readiness :54/:218、readiness review :48（:27 已明标 2026-11-14 快照）、claim schema consolidation :399、第一轮遗漏审计 :122 均已改或已标快照；fail-closed 加固的 §1 已明标「加固前实现（before snapshot）」并在 §6:248 给出当前行为，身份字段校验的 :182「Implementation status」已记三项闭合，但 :73 的「未知键是否一律拒绝…需要 owner 裁决」与 :101 的「当前在所有层级被忽略」仍是旧口径（见 §7.3 文档纠正项）；本报告旧引用 `fail-closed :100` 与 `身份 :125` 指向的现文分别是迁移影响段与 fixture 段，不再作为旧行为句的锚点。全面复盘的 §4.4 清单已标 `e245eaa..HEAD` 快照，§1:51 已带「9a4e2b9 前快照」标签（该标签把快照点前移，旧行为在 9a4e2b9 时点仍存在，应读作 fail-closed 加固前快照）；§1:53 与 §5.2 的 1,012/851/133/27/8（114 篇）是 5fd77bb 的 HEAD 快照，不是当前工作树计数。

**设计导航。** 设计 §11.1 已补本报告链接并从「二十三份报告」改为「二十四份报告」，24 个唯一 research 链接全部可解析。

**owner 项未被写成已闭合。** 新 note :30、设计 :271/:652 与评测器 README 的 caveats 仍把 N2 非 anchor provenance、C3 sealed、transfer 质量阈值、`verification_budget`、contamination、gate 主效应、digest canonicalization 与未知键闭合写成未建模/未触碰。

**C2 fixture 的诚实边界。** `res1_claim_c2_anchor_v0.json` 是合成测试数据，`claim_id` 含 fixture、gate split 无 gate 测量、`evidence_level=production` 只为避开 `mechanism_demo` 的 C1 cap；`--res1-check` 的 `valid=true`/C2 只固定机械正向路径，不是生产 C2 证据，也不是 owner 签署。

## 4. 实现 diff 边界

**没有过度实现。** 本批没有新增 N2 非 anchor provenance cap、C3 sealed 读取、`verification_budget`、contamination、gate 主效应或 digest canonicalization；`CheckReport` 键集与 digest 计算未因本批规则改变（`prereg_frozen_at` 只进内部 struct），旧合法 claim 的 digest 保持不变。N1 没有用披露替代 cap，也没有改判 owner 政策；日期序保持既有「error 不 cap」策略；`field_non_empty_string` 的全局语义未变，minLength-only 字段未被误收紧。

**owner 语义未被误改。** `parent_claim_id` 的口径变化与 schema 的 `pattern: "\\S"` 对齐：U+FEFF 由旧 trim 的接受变为拒绝，U+0085 由旧 trim 的拒绝变为接受，属于有意的 schema parity 修复，不是新增阈值。日期序只比较 `prereg > measured`，相等与更早合法；`measured_at` 非法时跳过比较。重复 `split_id` 只在解析层拒绝，不改变下游 `position()` 语义。C2 fixture 的 `provenance_class=real_task` 只是声明值，checker 不读非 anchor provenance，digest pin 不变。

**测试质量可用。** 三项 typed-error 测试（`blank_claim_id_is_a_typed_error`、`blank_case_id_is_a_typed_error`、`duplicate_split_id_is_a_typed_error`）断言 `CheckError::InvalidClaim` 变体并检查 pointer/message；`ids_with_surrounding_whitespace_are_valid` 断言合法报告、不 trim 与 digest 不同；`anchor_prereg_frozen_at_after_measured_at_is_an_error` 与 N1 pin 走报告 finding 断言；N1 pin 覆盖回归、删除、与干净删除同 digest 三事实；没有发现把 mechanical 测试改弱来掩盖失败；golden 的 C2→C1 等期望变更属于更早的 fail-closed 批次，不是本批掩盖失败。

**两条低危残余（已处理）。** 第一，claim 级日期序 error 不 cap 与 split 级 freeze 的 C1 cap 不对称（§2.3）：`anchor_checks_opt_in` caveat 与评测器 README:326/:328 已写明 `effective_grade` 只在 `valid=true` 时可读；是否改成 cap 仍归 owner。第二，`generation_one_with_parent_is_valid` 已补 `generation>0` + `parent_claim_id="\u{0085}"` 的接受断言（`valid=true`、无 `E_LINEAGE_PARENT`），`generation_positive_blank_parent_is_error` 仍覆盖空格与 U+FEFF 的拒绝。原 `tests/res1_check.rs:1869`–`:1882` 的固定行号引用改为按测试函数名引用。

## 5. 剩余缺口与下一批

**owner 未闭合项。** R1-3 持有 N1 缺 anchor 政策与 NOT_RUN receipt 改判、`min_anchor_n` 5/10/29/59、T-03 读法与 `margin_pp` 自报；R1-13/R1-17 持有 anchor 存在性入 digest、`canonicalization_version`、digest canonicalization 与 `verifier` 顶层/`approval_grant` 顶层/`grant_ref` 之外的未知键闭合（嵌套 `verifier.judge`/`judge.calibration` 的 schema 闭合（未知键与 `[object,null]` 形状）已由 2026-11-17 机械项收尾实现，见 §7.3）；`anchor.status` 不再是 owner 项（本批已按机械报告口径定为：anchor-scoped `E_DATE_ORDER` 使 status=rejected）。R1-8 持有非 anchor provenance、C3 sealed 与 contamination；R1-15 持有 `verification_budget`；R1-6 持有 gate 主效应；transfer 质量阈值、VQ/VI verified receipt 与时间戳锚定分别属 R1-7 + M2x 与更后设计。这些在变异下仍 fail-open，披露不产生 cap。

**可直接做的机械项。**
1. 已完成：`split_id` 已改用 `field_non_blank_string`，空白 typed error、22 字符矩阵与 schema parity 断言已加，README:318 已改为「非空白且唯一」。
2. 已完成（只披露，不改政策）：`E_DATE_ORDER` 的删除 anchor 规避路径已写进 `anchor_checks_opt_in` caveat 与 README N1 段，并加回归 pin `anchor_prereg_date_order_deleted_anchor_is_valid_c1_with_clean_digest`。
3. 已完成：选择让 `check_dates` 的 anchor-scoped error 把 `anchor.status` 置为 `rejected` 并加断言；未选「只文档化 status 只覆盖 `check_anchor`」，因为 status=ok 会与 `/anchor/...` 下的 error 自相矛盾。
4. 已完成：`generation_one_with_parent_is_valid` 已扩展 U+0085 接受分支。
5. 已完成：全面复盘 §1:51 与 §6.3:297/:305、覆盖加固 §0:11 已按当前行为改写或标 `9a4e2b9`/覆盖加固前快照；§6.3:293 的测试断言描述已改为只在 11 分支断言 `anchor.status=rejected`（2026-11-17 收尾，见 §7.3）。
6. 已完成：设计 §11.1 已从 23 份改 24 份并补本报告链接。
7. 低风险可选：`disjoint_from` 重复 entry 是否在 parse 层拒绝；空白口径是否随 schema 收紧——`anchor.split_refs` 的空白在报告层已 fail-closed（`E_ANCHOR_SPLIT_REF`、`valid=false`、`anchor.underpowered` C1），`disjoint_from[].split_id` 的空白只在 `task_overlap_count>0` 时记 `W_ANCHOR_DISJOINT_REF` 并 cap C1，`task_overlap_count=0` 时因目标在解析前被跳过而静默 C2（见 §7.3）；改变零重叠解析顺序或补 `pattern` 需 owner/schema 决策。

**最危险的误读。** 第一，把 `valid=true`/C2 或 C2 fixture 当成生产 C2 证据或已签阈值；fixture 是合成数据，C2 路径没有 gate 测量、没有 sealed 证据、没有 `verification_budget` 或实际预算执行证据（fixture 的 `budget` 只有 `design_match: true` 与 `usage_match: known` 两条声明）。第二，把「caveat 已披露 N1」当成「N1 已修」；删除 anchor 仍比报告回归便宜，且现在同样能洗掉 `E_DATE_ORDER`（该路径已披露并加回归 pin，但行为未变，改判归 R1-3）。第三，把 `split_id` 的旧「非空且唯一」当成与 schema 的 `pattern \S` 等效；当前实现已按 `\S` 拒绝纯空白，纯空白 ID 不能再产出 `valid=true`/C2 报告，但判重仍是 exact-string，不做归一化。

## 6. 覆盖限制

本审计的变异只证明机械接受/拒绝面，不证明证据真实、统计有效、anchor 覆盖合格或 grade 应得；fixture 是合成数据，`production` 只为避开 `mechanism_demo` 的 C1 cap。198 次运行只对当前工作树的 `target/debug/orsi-eval-demo` 与当前 schema/测试成立；未引入 JSON Schema validator，`pattern` 的 ECMA-262 口径只在 checker 内实现。未做外部 anchor 池、数据许可、真实 sealed 平台、模型调用或 suite 重跑；未做 owner 签署；`valid=true` 不是批准、采纳或证书。跨版本 digest 可比性仍无 `canonicalization_version` 保障。初版审计只新增本文件；同批后审计修复改动了代码与文档，设计 §11.1 已为 24 份；默认文档面仍 123 篇（本批未新增文档，不含本报告 122 篇，与 §0/§1/§3 同口径）。

## 7. Post-fix recheck（2026-11-16；含 2026-11-17 收尾子段）

**范围与结论。** 本节是三路只读复核（后实施变异、文档与计数、实现 diff）在 2026-11-16 当前未提交工作树上的汇总；复核对象是本报告 §0-§6 所记后审计修复之后的代码、schema 与文档。本轮只新增本节，并对 §0-§6 做 §7.4 列出的最小修正，不改代码、schema、README 或其它文档。三项修复的实际状态：`split_id` 非空白已闭合；`anchor.status` 已把 anchor-scoped `E_DATE_ORDER` 计入并置 `rejected`；`E_DATE_ORDER` 删除 anchor 路径只是披露与回归 pin，行为未改，改判归 R1-3。`parent_claim_id` 的 U+0085 接受分支由实现与测试共同覆盖。

**7.1 三项修复与 parent 的实际状态**

**`split_id` 非空白（已闭合）。** split 解析使用 `field_non_blank_string`（[res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs) 的 `parse_claim`），与 `claim_id`、`change.case_id` 共用 `is_blank_identity` 的 ECMA-262 `\s` 口径。实测 16 个 ECMA-262 `\s` 代表字符与 U+2001/U+2003/U+2009 都是 typed error（exit 1、stdout 空、pointer 为 `/splits/{i}/split_id`）；NEL、ZWSP、WJ、ZWNJ、ZWJ、LRI 被接受；带前后空格的 ` gate-1 ` 合法且不 trim，digest 与 `gate-1` 不同；重复非空白 `split_id` 仍是 typed error，pointer 指向后出现项并回指首次使用；两个视觉空白（ECMA `\s`）split 不能共存，第一个已先被空白断言拒绝。残余是 NEL/ZWSP 等非 ECMA 空白 ID 仍可作两个 anchor split 并合计覆盖，见 §7.3。

**`E_DATE_ORDER` 删除 anchor（已披露 + 回归 pin，行为未改）。** future prereg 复核（`frozen_at=2026-12-01`、`measured_at=2026-11-16`）带顶层 `anchor`：exit 1、`valid=false`、唯一 error 是 `/anchor/non_inferiority/prereg/frozen_at` 的 `E_DATE_ORDER`、`effective_grade=C2`、`anchor.status=rejected`、`anchor.caps=[]`、digest `6e285dd43d1a…`。删除 `anchor` 或置 `null` 后：exit 0、`valid=true`、C1、`W_ANCHOR_NOT_MODELED` 与 `anchor.not_modeled` C1、digest `afbc4539ac89…` 与干净删除相同，`E_DATE_ORDER` 消失。caveat 第 9 条 `anchor_checks_opt_in` 与评测器 README:326/:328 已写明该路径；回归 pin `anchor_prereg_date_order_deleted_anchor_is_valid_c1_with_clean_digest` 覆盖报告事实、CLI exit 1/0、删除后 C1 与 digest 相等。缺 anchor 的 C1 政策与 NOT_RUN receipt 仍是 R1-3 的 owner 决策（R1-3 同时持有 `min_anchor_n`、T-03 与 margin）；把日期序 error 改成 typed error 属 checker 输入契约选择，不是 R1-3 的阈值/政策项（与 §2.1、§5 一致）；披露不是行为修复。

**`anchor.status`（已闭合）。** `check_dates` 返回 anchor-scoped `E_DATE_ORDER` 标志，`check_anchor` 仅在 status 判定中使用它；优先级 `rejected` > `capped` > `warned` > `ok`，该 error 不加 cap、不改 `effective_grade`、不改 digest。实测 future prereg 为 `rejected`；相等与更早日期为 `ok`；缺 anchor provenance 为 `capped`；`exact_zero_event_upper` 正事件为 `rejected`；diagnostic underpowered 为 `warned` 且不施加 C cap。

**`parent_claim_id` U+0085（已覆盖）。** `is_blank_identity` 排除 NEL，`generation=1`、`parent_claim_id=U+0085` 的 claim `valid=true`、无 `E_LINEAGE_PARENT`、lineage 原样回显 NEL；space-only 与 U+FEFF 仍报 `E_LINEAGE_PARENT`，`generation=0` 带 parent 报 `E_LINEAGE_ROOT_PARENT`。测试 `generation_one_with_parent_is_valid` 固定 U+0085 接受分支，`generation_positive_blank_parent_is_error` 固定空格与 U+FEFF 拒绝；没有逐字符 parent 矩阵（§7.4 已修正 §1:27）。

**7.2 计数、基线与工具**

复核时（2026-11-16）：`cargo test -p orsi-eval-demo --offline -- --list` 885 项；`cargo test --workspace --offline -- --list` 1,046 项；四个 RES-1 suite 实跑 `res1_check` 165、`res1_schema` 29、`res1_golden` 8 个函数（166 条 vector）、`res1_anchor_manifest` 44，全部 0 failed；`node .agents/tools/check-docs.mjs --strict` 为 123 篇/0 告警（含本报告；不含本报告 122 篇）。2026-11-17 机械项收尾新增 3 项后：`res1_check` 168、包内 888、workspace 1,049；本轮再补 `judge_calibration_shape_is_typed` 后为 `res1_check` 169、包内 889、workspace 1,050，`res1_schema` 29、`res1_golden` 8/166、`res1_anchor_manifest` 44 不变，文档面仍 123 篇/0 告警。文档路复核实跑 `cargo test --workspace --offline` exit 0；本综合步骤重跑 `--list` 计数与四个 RES-1 suite，未再重跑 workspace 全量。§0:17、§1:37、§3:77 的 165/885/1,046 是 2026-11-16 复核快照。

C2 fixture 基线不变：exit 0、`valid=true`、`effective_grade=C2`、`findings=[]`、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、`caveats.len()==10`、`anchor.status=ok`、`anchor.count=29`、`anchor.caps=[]`；全局 caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`。gate split 的 `provenance_class=real_task` 显式、缺省与 `null` 三者同 digest `92a1891b…`。

**7.3 新发现与残余（按归属分）**

**owner 未闭合（不得写成已修）。**
- 未知键闭合（R1-13/R1-17，未闭合的是外层容器）：root/change/split/anchor/non_inferiority/prereg/disjoint_from/budget 等容器的未知键仍被静默丢弃且不进 digest。实测 `root.foo`、`change.parentClaimId`、`splits[1].measuredN`、`anchor.minAnchorN`、`non_inferiority.regressionEvents=5`、`budget.hint` 都 exit 0、`valid=true`、C2、findings 空、digest `92a1891b…`；拼错的策略字段可留在默认值而不触发对应规则。`verifier` 顶层、`approval_grant` 顶层与 `grant_ref` 的未知键拒绝已由 schema 的 `unevaluatedProperties: false` 规定并在 parse 层实现（`reject_unknown_keys`，CLI 报 `unknown field ... in verifier`，测试 `verifier_unknown_keys_are_typed`；设计 §271 记录为已实现），不是未决 owner 项；嵌套 `verifier.judge`/`judge.calibration` 的 schema 闭合（未知键与 `[object,null]` 形状）已由 2026-11-17 机械项收尾实现（`judge_unknown_keys_are_typed`、`judge_calibration_shape_is_typed`），不再是缺口。
- `bundle_members`（pending_m2）：`mutation_kind=bundle` 在无 `bundle_members`、`[]`、`[{id:m1}]` 三种形态下都 exit 0、`valid=true`、C2、findings 空、digest `08c835f1…` 相同；member 内容不参与校验或 digest。设计 §3.3 要求 bundle 列出全部成员、预期作用与交互假设；members 必填字段与无 members 时的 UNSCORED/C1/REJECT 契约归 owner。
- `status=revoked`（schema-only）：schema 明确 `status` 为 schema-only，`normalize_claim` 不投影；实测 revoked 与 active 同 digest `92a1891b…`、`valid=true`、C2。生命周期/撤销是否进 digest 或阻断 claim 归 owner；在此之前 `valid=true`/C2 不得读作未撤销。
- 视觉空白 `split_id` 与嵌套 anchor 覆盖（R1-6）：NEL、ZWSP、WJ、ZWNJ、ZWJ、LRI 都非 ECMA `\s`，仍是合法 ID；实测两个 anchor split（`split_id` 分别为 U+0085 与 U+200B、同一 `task_set_digest`、`measured_n` 14+15）合计 `anchor.count=29`、exit 0、C2、findings 空、`anchor.status=ok`。若「视觉空白不能合计覆盖」是目标不变量，需要 owner/schema 定义 visible-content predicate；嵌套 anchor 共享 `task_set_digest` 的覆盖去重仍归 R1-6。
- `disjoint_from` 零重叠未解析目标：`task_overlap_count=0` 的 entry 在目标解析前被跳过，`split_id=ghost-1` 或空白时静默 C2（digest 分别为 `eb47b699…`/`5454a84d…`）；同一目标在 `task_overlap_count=1` 时得到 `W_ANCHOR_DISJOINT_REF` 与 `anchor.overlap.unresolved` C1。README:326 的「目标 id 解析不到记 `W_ANCHOR_DISJOINT_REF` 并 cap C1」没有写 `task_overlap_count>0` 前提；改代码（先解析再跳过）或限定 README 归 owner/文档决策。2026-11-17 已加只读回归 pin `disjoint_from_zero_overlap_unresolved_target_is_silent_c2`，并在 README:326 补 `task_overlap_count>0` 前提；行为未改，零重叠静默仍是已知缺口，改报告面归 owner/schema。
- N1 缺 anchor 的 C1 政策与 NOT_RUN receipt 仍是 R1-3；`min_anchor_n` 5/10/29/59、T-03、margin 与时间戳锚定仍未闭合；把日期序 error 改成 typed error 属 checker 输入契约选择，不归 R1-3。披露与 pin 不产生 cap。

**schema-only 或 owner/schema 联合决策。**
- `anchor.split_refs` 空白：schema items 只有 `minLength: 1`、无 `pattern: "\\S"`，checker 只检查条目是非空字符串（`as_str` 加 `is_empty` 判断）。实测 `split_refs=[" "]` 在报告层 fail-closed（`E_ANCHOR_SPLIT_REF`、`valid=false`、`anchor.underpowered` C1），但不是 typed error；是否补 `pattern` 属 schema/owner 决策，当前路径已 fail-closed，无需急改。
- `disjoint_from[].split_id` 空白：schema items 同样只有 `minLength: 1`；实测空白在 `task_overlap_count=1` 时 `W_ANCHOR_DISJOINT_REF` 与 C1，在 `0` 时静默。收紧 schema 或改变零重叠解析顺序归 owner/schema（零重叠静默分支已由 `disjoint_from_zero_overlap_unresolved_target_is_silent_c2` pin 固定，行为未改）。
- 重复 `disjoint_from` entry：schema 未声明 `uniqueItems`，实测重复 entry 仍 exit 0、C2、findings 空，digest 从 `92a1891b…` 变为 `55ff115c…`；overlap>0 时同 cap 维度去重。是否在 parse 层拒绝属 schema/owner，当前不是本批缺口。

**2026-11-17 收尾：三项已做，重复 `disjoint_from` 仍未做。**
- `parent_claim_id` 逐字符矩阵已做（`parent_claim_id_whitespace_matrix`：16 个 ECMA-262 空白逐字符拒绝并原样回显、NEL/ZWSP/WJ/ZWNJ/ZWJ/LRI 接受、U+200B-only parent 在 anchor claim 上仍 C2 且 `parent_resolved=false`；当前实现本就接受，测试只是补固定）。
- `disjoint_from` 零重叠未解析目标只读 pin 已做（`disjoint_from_zero_overlap_unresolved_target_is_silent_c2`），固定当前静默策略，行为未改；若要改变报告面，先由 owner/schema 决策。
- 重复 `disjoint_from.split_id` 的 parse 层拒绝仍未做（不规划）；schema 未禁止重复，属低风险可选。
- `verifier.judge` 与 `judge.calibration` 的未知键与形状闭合已做：`parse_judge` 按 schema `unevaluatedProperties: false` 与 `type: [object, null]` 拒绝两级未知键、非对象 `calibration` 与非对象 `gold_set`/`metrics`/`thresholds`（`judge_unknown_keys_are_typed`、`judge_calibration_shape_is_typed`，typed error、字典序首个、RFC 6901 pointer；`calibration:null`/缺省/空/全声明/成员为 null 仍合法且 digest 不变，内容仍不进 finding/cap/digest）。身份字段校验报告 :73 与 :101 的旧句已同批改为「顶层与嵌套两级均已按 `unevaluatedProperties: false` 拒绝」并引用设计 §271；仍属 owner 的只有 `grant_ref.linkage` 是否作为已签例外与 `grant_ref` 在 d1/有 grant 时是否条件必填。
- 文档准确性项已改：全面复盘 §6.3:293 已改为只有 11 分支断言 `anchor.status=rejected`，10 分支另断言 `effective_grade=C1`，1 分支只断言 invalid、`E_ANCHOR_EVENTS` 与 `anchor.method` C1；第二轮遗漏审计 §4.2:158、claim schema consolidation :446、offline pilot :136 的旧计数已标为 2026-11-16 机械加固后/后审计修复前快照并补当前 169/889/1,050（README、checker note 与机械加固 Follow-up 同批更新）；§1:53 与 §5.2 的 1,012/851/133/27/8/114 仍是 5fd77bb HEAD 快照。

**owner 项总状态。** R1-3、R1-6、R1-8、R1-13、R1-15、R1-17 及 transfer/M2x 相关项都仍未闭合；本批的披露、回归 pin 与 status 修复不构成 owner 签署，也不产生 cap。`valid=true`/C2 仍是机械结论，不是证据认证或生产 C2 证据。

**7.4 对 §0-§6 的最小修正**

1. §1:25 与 §2.2:55：22 字符矩阵只由 `blank_split_id_is_a_typed_error` 对 `split_id` 逐项执行；`claim_id`/`case_id` 共用 `field_non_blank_string`，测试只固定代表性空白与 U+0085 接受分支。
2. §1:27：删除「7 字符 parent 矩阵与 `/\S/` 一致」，改为代表性 parent 字符测试，并注明实现与 schema 口径共用 `is_blank_identity`。
3. §1:33：digest 前缀保留归因 §2.5；「回归版 exit 1」改归本轮 CLI 复跑，并注明 §2.5 未记录退出码。
4. §2.1:43 标题与 :47 标签：日期序路径改为「已披露 + 回归 pin，行为未改；改判归 R1-3」，与 :69、:107 的「只披露，不改政策」一致；`split_id` 与 `anchor.status` 仍为已修。
5. §3:83：§1:51 已带快照标签（标签写「9a4e2b9 前」，旧行为在 9a4e2b9 时点仍存在，应读作 fail-closed 加固前快照）；§1:53 与 §5.2 的 1,012/851/133/27/8/114 是 5fd77bb 的 HEAD 快照，不是当前工作树计数。
6. §5:103：未知键 owner 项限定为 `verifier` 顶层/`approval_grant` 顶层/`grant_ref` 之外的容器，避免把已实现的三处拒绝读成未闭合；嵌套 `verifier.judge`/`judge.calibration` 另列为机械项。

**7.5 本轮未覆盖**

本综合步骤未重跑 workspace 全量测试（文档路复核已重跑 `cargo test --workspace --offline`，exit 0；见 §7.2）；未引入 JSON Schema validator；未做外部 anchor 池、真实 sealed/M2x receipt、模型调用或 suite 重跑；digest 结论只对当前 canonicalization 成立，跨版本可比性仍无 `canonicalization_version` 保障。CLI 结论只对当前 `target/debug/orsi-eval-demo` 与当前工作树成立。

## 8. Nested unknown hardening recheck（2026-11-17）

**范围与结论。** 本节是三路只读复核（变异、文档与计数、实现 diff）在当前未提交工作树上的汇总，对象是 2026-11-17 嵌套未知键收尾批次：`verifier.judge`/`judge.calibration` 两级未知键与形状闭合、`parent_claim_id` 逐字符矩阵、`disjoint_from` 零重叠只读 pin 与同批计数更新。本节只追加自身，不改 §0-§7、代码、schema、README 或其它文档。结论：judge/calibration 两级未知键与非对象形状是 parse 层 typed error；`calibration:null`、缺省、空、成员 null 与全声明对象仍合法且 digest 中性；parent 16 字符矩阵与 disjoint 零重叠 pin 与测试一致；计数 169/29/889/1,050/123 与 C2 digest 不变。外层容器未知键、`status=revoked`、`bundle_members`、`anchor.split_refs` 空白与重复 `disjoint_from` 仍未闭合；零重叠 pin 是已知缺口的固定，不是修复。

**方法。** 用当前 `target/debug/orsi-eval-demo` 对 C2 fixture 生成 59 份变体（`/tmp/res1sec8/cases`），逐份记录 exit code、stdout 长度、stderr、`valid`/`effective_grade`、`request_digest`、findings、caps 与 `anchor.status`；读 [res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs) 的 `parse_judge`、`reject_unknown_keys`、`escape_pointer_token`、`parse_anchor`、`parse_disjoint_from`、`parse_freeze_receipt`、`check_anchor` 与规范化函数，对照 active schema 与测试；实跑四个 RES-1 suite、`cargo test --workspace --offline` 与 `node .agents/tools/check-docs.mjs --strict`。

### 8.1 judge 与 calibration 的实际状态

**两级未知键已闭合（parse 层）。** `parse_judge` 只闭合 `verifier.judge` 与 `judge.calibration` 两级对象，allowed keys 恰为 schema 的 `advisory_only`/`same_source`/`calibration` 与 `gold_set`/`metrics`/`thresholds`。实测 `verifier.judge.bogus`、`judge.verifierId` 与 `calibration.bogus` 都是 `CheckError::InvalidClaim`：exit 1、stdout 为空、不产出报告与 `request_digest`，stderr pointer 分别为 `/verifier/judge/bogus`、`/verifier/judge/verifierId`、`/verifier/judge/calibration/bogus`；未知键同时出现时按字典序取首个（`zeta` 与 `alpha` 报 `alpha`），键 `a/b~c` 的 pointer 为 `/verifier/judge/a~1b~0c`（RFC 6901 的 `~0`/`~1` 顺序）。`judge` 本身非对象同样是 typed error。

**非对象形状已闭合。** `calibration` 为 `"x"`、`[]`、`1` 都是 `/verifier/judge/calibration` 的 typed error；`gold_set:1`、`metrics:[]`、`thresholds:"x"` 分别报 `/verifier/judge/calibration/gold_set`、`/verifier/judge/calibration/metrics`、`/verifier/judge/calibration/thresholds`；未知键先于成员形状报错（`{zeta:1,gold_set:1}` 报 `zeta`）。这与 schema 的 `[object, null]` 一致，只做形状闭合，不做 J-09 的 `diagnostic_only` 语义。

**null、缺省与合法内容 digest 中性。** 合规 judge `{advisory_only:true,same_source:false}` 无 calibration 时 exit 0、valid=true、C2、findings=[]、digest `aa31b4f5c096…`；`calibration:null`、`{}`、三成员全 null、三成员全声明对象四种形态 digest 完全相同，说明 calibration 内容不进 `request_digest`。`judge:null` 回到无 judge 基线 `92a1891b…`；judge 仅存在本身改变 digest（`92a1891b…` → `aa31b4f5…`）。合规 judge 需显式 `same_source:false`；improvement 缺该字段仍按 J-05 的机械代理报 `E_JUDGE_AUTHORITY`/`judge.authority` REJECT，不是本批新增。judge 的 finding/cap/grade 面未改，calibration 内容不进 finding、cap 或 digest。

### 8.2 parent 矩阵与 disjoint 零重叠 pin

**`parent_claim_id` 逐字符矩阵已固定。** `parent_claim_id_whitespace_matrix` 对 16 个 ECMA-262 `\s` 代表字符（TAB、LF、VT、FF、CR、SP、NBSP、OGHAM SPACE MARK、EN QUAD、HAIR SPACE、LS、PS、NNBSP、MMSP、IDEOGRAPHIC SPACE、U+FEFF）逐字符断言 `valid=false`、`E_LINEAGE_PARENT` at `/change/parent_claim_id` 与原样回显；NEL、ZWSP、WJ、ZWNJ、ZWJ、LRI 接受；U+200B-only parent 在 anchor claim 上仍是 C2 且 `parent_resolved=false`。补测的 Zs U+2001–U+2009 也拒绝，但未被测试逐字符 pin，属覆盖深度残余而非行为缺口。

**`disjoint_from` 零重叠只读 pin。** `disjoint_from_zero_overlap_unresolved_target_is_silent_c2` 固定当前静默策略：`split_id=ghost-1` 或 `' '`、`task_overlap_count=0` 时 exit 0、valid=true、C2、findings=[]、`anchor.status=ok`、无 cap；同一目标 `task_overlap_count=1` 时得到 `W_ANCHOR_DISJOINT_REF` at `/splits/1/disjoint_from/0` 与 `anchor.overlap.unresolved` C1，`anchor.status=capped`；空串 `split_id` 仍是 parse 层 typed error。评测器 README:326 已补 `task_overlap_count>0` 前提。该 pin 只固定已知缺口，零重叠目标仍在解析前被跳过，行为未改，不是修复；改变报告面归 owner/schema。

### 8.3 计数、基线与工具

**计数。** `cargo test --workspace --offline` 实跑 exit 0、1,050 passed / 0 failed / 0 ignored；包内 `--list` 889；四个 RES-1 suite 为 `res1_check` 169、`res1_schema` 29、`res1_golden` 8 个函数/166 条 vector（17/12/15/24/74/17/7）、`res1_anchor_manifest` 44；静态计数与 `--list` 一致。`node .agents/tools/check-docs.mjs --strict` 为 123 篇/0 告警（含本报告），`git diff --check` 干净。

**基线。** C2 fixture 仍 exit 0、valid=true、effective_grade=C2、findings=[]、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、caveats=10、`anchor.status=ok`、`anchor.count=29`，caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`。gate split 的 `provenance_class=real_task` 显式、缺省与 null 三者同 digest。

### 8.4 新发现与残余（按归属分）

**owner 未闭合（不得写成已修）。**
- 外层容器未知键（R1-13/R1-17）：root、change、split、budget、anchor、non_inferiority、prereg、disjoint_from entry 与 freeze_receipt 的未知键仍被静默丢弃且不进 digest。实测 `bogus_root`、`change.parentClaimId`、`splits[1].measuredN`、`budget.hint`、`anchor.bogus`、`anchor.minAnchorN`、`non_inferiority.regressionEvents=5`、`prereg.bogus`、`disjoint_from[0].bogus` 与 `freeze_receipt.bogus` 全部 exit 0、valid=true、C2、findings=[]、digest `92a1891b…`；拼错的策略字段留在默认值而不触发规则。闭合范围与未知键是否进 digest 归 R1-13/R1-17，签署后实现是机械的。
- `status=revoked`（owner）：schema 声明 `status` 为 schema-only，`normalize_claim` 不投影；实测 revoked 仍 exit 0、valid=true、C2、digest `92a1891b…`。生命周期是否阻断、cap 或进 digest 归 owner；在此之前 valid=true/C2 不得读作未撤销。
- `bundle_members`（owner/M2，pending_m2）：`mutation_kind=bundle` 无 members 与 `[{claim_id:"member-1"}]` 都是 valid=true/C2/findings=[] 且同 digest `08c835f1c448…`；member 内容不校验、不进 digest。设计 §3.3 要求列出全部成员、预期作用与交互假设，必填形状与无成员时的 grade 契约归 owner/M2。
- 零重叠未解析目标（owner/schema）：当前静默 C2 已由只读 pin 固定，README 已写 `task_overlap_count>0` 前提；是否先解析目标再跳过、是否改报告面归 owner/schema。
- R1-3、R1-6、R1-8、R1-15 与 transfer/M2x 相关项仍未闭合：N1 缺 anchor 的 C1 政策与 NOT_RUN receipt、嵌套 anchor 覆盖、非 anchor provenance/contamination、`verification_budget`、`min_anchor_n` 5/10/29/59 与时间戳锚定都不在本批。本批披露与 pin 不产生 cap，也不构成 owner 签署。

**schema 或 owner/schema 联合决策。**
- `anchor.split_refs` 空白：schema items 只有 `minLength: 1`、无 `pattern: "\\S"`；实测 `[' ']` 被 parse 接受后 fail-closed 为 `E_ANCHOR_SPLIT_REF` at `/anchor/split_refs/0`、valid=false、C1、`anchor.underpowered` C1 与 `W_ANCHOR_UNDERPOWERED`，`anchor.status=rejected`；`''` 与重复条目仍是 typed error。补 `pattern` 是 schema 变更，当前路径已 fail-closed。
- `disjoint_from[].split_id` 空白与重复条目：schema 同样只有 `minLength: 1` 且无 `uniqueItems`；空白目标在 overlap>0 时 `W_ANCHOR_DISJOINT_REF` 加 C1，在 0 时静默；重复未解析条目（overlap=1）产生两条 `W_ANCHOR_DISJOINT_REF` 与一个 C1 cap，重复 gate 条目产生两条 `W_ANCHOR_OVERLAP` 与 `anchor.overlap.gate` C1，零重叠重复条目静默但改变 digest。收紧 schema 或在 parse 层拒绝归 schema/owner，本轮未做。

**可直接做的机械项。**
- `caveats[5]` 无文本断言：`lineage_caveats_are_appended_after_the_existing_ones` 只断言 `len()==10` 与 caveats[0]/[6]/[7]/[8]/[9] 的前缀，caveats[5]（`full RES-1 cap matrix not implemented`）在本批被改写却无任何文本断言；其结尾「judge.calibration contents are never read」与模块文档「never enter a finding, cap or digest」也不一致。补 contains 断言并对齐措辞是机械项，保持 10 条 caveat 与 CLI shape 不变。
- `verifier.jvr` 与 `verifier.visibility_receipt_digest` 形状未闭合：两键在 `VERIFIER_KEYS` 白名单内但无类型检查；实测 `jvr:"not-an-object"` 与 `visibility_receipt_digest:5` 都 exit 0、C2、digest `92a1891b…`，而 schema 声明 `[object,null]` 与 `[string,null]`。补 present-non-null 形状校验是机械项，只做 schema 形状，不涉及 J-09 语义。
- golden vector `boundary_profile_lite_c2_missing_anchor` 只做存在性断言：`assert_case` 只检查列出的 cap 存在，不检查缺失或额外 cap；该 vector 同时有 `profile:C1` 与 `anchor.not_modeled:C1`，删掉后者仍会以 C1 通过。升级为完整 cap 集合断言（N5）或改写 vector 是机械项。
- caveat 位置措辞：主 caveat 把 `anchor.provenance_missing` 与 `anchor.method` 写成「inside the opt-in anchor object」，而 `anchor.provenance_missing` 来自 `splits[].provenance_class`，只是 anchor 对象存在时才运行；主 caveat 的枚举也未点名已实现的 `anchor.underpowered`/`anchor.synthetic`/`anchor.upper_bound`。按 coverage/split/non-inferiority 三组改写是机械项，保持 caveats=10。
- 文档计数残余（low）：checker note :37 与 :47 把「覆盖加固快照」写成 163 项（覆盖加固实为 157，163 是机械加固后）；身份报告 :121 仍写 golden 165 条 vector（当前 166）；本节所属报告 :160 引「第二轮遗漏审计 §4.2:158」，补当前 169/889/1,050 的句子实际在 :156；覆盖加固 §1.2 的 gate-1 快照仍缺 `provenance_class:"real_task"`，变异审计 :15 与第二轮遗漏审计 :41 仍按三键/逐字段相等表述。这些是文档同步项，不影响 digest 与 checker 行为。

### 8.5 关系与覆盖限制

**与 §7 的关系。** §7.3 已把 judge/calibration 闭合、parent 矩阵与零重叠 pin 列为 2026-11-17 收尾已做项，本节补实测矩阵、null/形状边界、计数复跑与残余归属，不改写 §7 的历史结论；§7.3 对外层未知键、`bundle_members`、`status`、`split_refs`、零重叠与重复 disjoint 的定性全部仍成立，其中零重叠的「只读 pin、行为未改、已知缺口」定性在本节保持不变。

**覆盖限制。** 结论只对当前工作树与 `target/debug/orsi-eval-demo` 成立；未引入 JSON Schema validator，未做外部 anchor 池、真实 sealed/M2x receipt、模型调用或 suite 重跑；`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。本轮全量 `cargo test --workspace --offline` 通过；早前一次高负载复跑在 `report::out_with_isolated_writes_single_report` 上出现与本批无关的 C3/C1 flake，该测试单独与 report 测试二进制均通过，不影响本节计数结论。

## 相关

- [RES-1 变异审计](2026-11-16-res1-mutation-audit.md)
- [RES-1 第二轮遗漏审计](2026-11-16-res1-omission-audit-second-pass.md)
- [RES-1 机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md)
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 claim envelope 检查器](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
- [C2 anchor fixture](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json)