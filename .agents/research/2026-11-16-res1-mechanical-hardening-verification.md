# RES-1 机械加固后实施审计：五项落地的验证、空白 `split_id` 与日期序规避路径、文档计数核对

Type: survey
Status: current
Updated: 2026-12-19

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
- 文档准确性项已改：全面复盘 §6.3:293 已改为只有 11 分支断言 `anchor.status=rejected`，10 分支另断言 `effective_grade=C1`，1 分支只断言 invalid、`E_ANCHOR_EVENTS` 与 `anchor.method` C1；第二轮遗漏审计 §4.2:156、claim schema consolidation :446、offline pilot :136 的旧计数已标为 2026-11-16 机械加固后/后审计修复前快照并补当前 169/889/1,050（README、checker note 与机械加固 Follow-up 同批更新）；§1:53 与 §5.2 的 1,012/851/133/27/8/114 仍是 5fd77bb HEAD 快照。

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

## 9. Post-push recheck（2026-11-17）

**范围与结论。** 本节综合三路只读结果，复核 `dfc06d7` 推送后的仓库状态、计数与基线、§8.4 机械项的当前状态、owner 边界与文档残余；只追加本节，不改 §0-§8、代码、schema、README 或其它文档。结论：`dfc06d7` 已推送并与 `origin/main` 同 hash，25 个提交路径全部属于 RES-1 代码、fixture、测试、设计/研究与两份 README；审计时工作树还有未跟踪的 `.agents/tools/res1-post-push-recheck-workflow.js`，该脚本已在审计后删除，当前唯一变化是本报告 §9 的未提交追加。计数 169/29/8/166/44、包内 889、workspace 1,050、docs 123/0 与 C2 基线 `92a1891b…`、caveats=10 均复核成立。§8.4 的可直接机械项全部仍开放，未发现被误写成已修复；owner 未签项也未被实现或写成已签；零重叠静默与 N1 删除 anchor 回归仍是只读 pin，不是修复。§0-§8 里「当前未提交工作树」的表述按推送前批次快照读取。

### 9.1 仓库状态、计数与基线

**推送与工作树。** `git rev-parse HEAD` 与 `git rev-parse origin/main` 都是 `dfc06d7f7c51e171058eaf9aaf44288d4be21aa9`，`git log --oneline origin/main..HEAD` 为空；提交含 25 个路径（根 README、评测器 README、设计、十三份 research、三份 note、`res1_check.rs`、C2 fixture 与四个测试文件），没有 workflow 脚本，根目录没有临时目录或临时 claim。`git status --short` 在审计时有 `?? .agents/tools/res1-post-push-recheck-workflow.js`，另有本报告 §9 的未提交追加；该脚本已在审计后删除，当前 `.agents/tools/` 只剩 `check-docs.mjs`，`git status` 只剩本报告的 ` M` 追加。

**计数与工具。** `cargo test -p orsi-eval-demo --offline -- --list` 得 `res1_check` 169、`res1_schema` 29、`res1_golden` 8 个测试函数/166 条 vector（negative 17、boundary 12、positive 15、profile 24、regrade 49+25、S2 anchor 17、judge 7）、`res1_anchor_manifest` 44、包内 889；`cargo test --workspace --offline -- --list` 为 1,050。文档路已实跑 `cargo test --workspace --offline`（1,050 passed / 0 failed）与 `cargo fmt --all --check`（退出 0）；本综合步骤复核 `--list`、`res1_golden` suite 与 `node .agents/tools/check-docs.mjs --strict`（123 篇/0 告警，含本报告）。设计 §11.1 的 24 个 research 链接目标全部存在。

**基线。** C2 fixture `res1_claim_c2_anchor_v0.json` 仍 exit 0、valid=true、effective_grade=C2、findings=[]、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、caveats=10、`anchor.status=ok`、`anchor.count=29`，caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`；gate-1 已含显式 `provenance_class=real_task`（fixture:28），显式、缺省与 `null` 三者同 digest。

### 9.2 可直接做的机械缺口（复核仍开放）

**caveats[5] 无文本断言。** `lineage_caveats_are_appended_after_the_existing_ones`（`tests/res1_check.rs:2440`）只断言 `caveats.len()==10` 与 caveats[0]/[6]/[7]/[8]/[9] 的前缀（:2442-2447），从未读取 caveats[5]；从该条删除 `anchor.not_modeled`、`anchor.provenance_missing`、`anchor.method` 或 judge 措辞仍会通过。修法是在该测试补 `let caveat = &report.caveats[5];`，对已实现维度、`contamination`/`verification_budget`/main-effect 等未建模关键词与 `judge.calibration` 措辞做 contains 断言；保持 10 条 caveat 与 CLI shape 不变。

**`verifier.jvr` 与 `verifier.visibility_receipt_digest` 形状未校验。** 两键在 `VERIFIER_KEYS`（`src/res1_check.rs:1438`）白名单内，但 parse 只检查 `verifier_id`/`calibration_id`（:1411-1432）；schema 声明 `jvr` 为 `[object,null]`（schema:1195-1205）、`visibility_receipt_digest` 为 `[string,null]`（:1209-1215）。实测 `jvr:"not-an-object"`、`jvr:[]`、`visibility_receipt_digest:5`、`visibility_receipt_digest:{}` 与两者同时错误都 exit 0、valid=true、C2、findings=[]、digest `92a1891b…`。补 present-non-null 类型检查是机械项：`jvr` 只接受 `None`/`Null`/`Object`，`visibility_receipt_digest` 只接受 `None`/`Null`/`String`；null 与缺省保持合法且 digest 不变，只做 schema 形状，不涉及 J-09 的 `diagnostic_only` 语义，也不把 `jvr` 投影进 digest。严重度两路不同（MECH 记 medium、OWNER 记 low），共同点是只影响 parse 层形状。

**golden N5 只做存在性断言。** `assert_case`（`tests/res1_golden.rs:173`）对 `case.caps` 只断言每个列出的 cap 存在（:190），不检查缺失或额外 cap；vector `boundary_profile_lite_c2_missing_anchor`（:709-715）列出 `profile:C1` 与 `anchor.not_modeled:C1`，而 `profile:C1` 单独已使 effective_grade=C1，删掉 `anchor.not_modeled` 期望仍会通过。修法是对该 vector 增加 caps 精确集合断言（或给 `ExpectCase` 加 `exact_caps` 标志）；若全局升级 `assert_case`，先审计 12 个 boundary vector 与其它表的额外 cap，保底是新增专用精确断言。专用测试 `lite_declared_c2_caps_profile_and_anchor_not_modeled`（`tests/res1_check.rs:297`）已有精确集合断言，所以不是覆盖丢失，但该 golden vector 的声明未被执行。

**主 caveat 措辞未归位。** `src/res1_check.rs:4627` 仍写 `anchor.provenance_missing and anchor.method inside the opt-in anchor object`；实际 `anchor.provenance_missing` 来自 `splits[].provenance_class`，只在顶层 anchor 对象存在时运行，`anchor.method` 来自 `anchor.non_inferiority.method`。维度枚举含 `anchor.freeze`/`same_code`/`exposure`/`single_arm`/`regression`/`proxy`/`overlap.*`，未点名已实现的 `anchor.underpowered`/`anchor.synthetic`/`anchor.upper_bound`；结尾 `judge.calibration contents are never read` 也与 parse 会读 `calibration` 对象与三个成员形状不一致。按 coverage/split/non-inferiority 三组改写、点名这三个维度并保留 catch-all `remaining anchor.* dimensions` 是机械项，保持 `caveats.len()==10`；`judge.calibration` 宜统一为 `contents never enter a finding, cap or digest`。

**§8.4 已列的空白项复核不变。** `anchor.split_refs=[" "]` 仍是 parse 接受后在报告层 `E_ANCHOR_SPLIT_REF` + `anchor.underpowered` C1、valid=false、`anchor.status=rejected`；`disjoint_from[].split_id=" "` 在 overlap=0 时仍静默 C2（digest `5454a84d…`），overlap=1 时才 `W_ANCHOR_DISJOINT_REF` + C1；空串与重复条目仍是 typed error。

**新增 schema 空白。** `disjoint_from[].checked_digest` 与 `freeze_receipt.kind`/`freeze_receipt.digest` 的纯空白仍被接受，且未出现在 §2.2:57 的 minLength-only 既有清单：空白 `checked_digest` 在 overlap=0 时 exit 0、valid=true、C2、findings=[]、digest `b93e02c9…`，overlap=1 时才产生 `W_ANCHOR_DISJOINT_STALE`/`W_ANCHOR_OVERLAP` 与两个 C1 cap；空白 `freeze_receipt.kind` 与 `digest` 均 exit 0、valid=true、C2、findings=[]（digest 分别为 `5cb40cca…` 与 `b567d42c…`）。schema 对应字段只有 `minLength: 1`（schema:743-746、:680-687），parse 用 `field_non_empty_string`（`src/res1_check.rs:1912-1913`、:1948）。是否补 ECMA `\S` 的 `pattern` 属 schema 决策；当前行为只是被接受或被接受后报告层 fail-closed，不得读成已收紧。

### 9.3 文档计数与快照残余

**计数残余。** [checker note](../notes/implemented/architecture/2026-11-14-res1-check-validator.md):37 与 :47 仍把「覆盖加固快照」写成 163 项；覆盖加固实为 157（154→157），163 是机械加固再加 6 项后的值，:47 应写 157 并另列 163。[身份字段校验](2026-11-16-res1-identity-validation.md):121 仍写 golden 165 条 vector 与「总 165」，当前是 8 个函数/166 条（boundary 11→12，positive 15 不变）。本报告 :160 把补当前 169/889/1,050 的句子引到第二轮遗漏审计 §4.2:158，实际在 :156（:158 是「阶段差」）。

**readiness 计数。** [readiness 审查](2026-11-14-res1-readiness-review.md):7、:31 与 :44 仍写 16 项 owner 决策 0 签署、R1-1..R1-16、0/16；设计 §11.1 现有 R1-1..R1-17 共 17 项且全部未签，应写 0/17，或把摘要与 verdict 明确标为 2026-11-14 快照；:27 已把矩阵其余行标为 2026-11-14 快照，但摘要与 verdict 没有。

**快照不一致。** [覆盖加固](2026-11-16-res1-coverage-hardening.md):28 的 §1.2 单行 JSON 中 gate-1 仍只有 `split_id`/`role`/`task_set_digest`，缺 `provenance_class:"real_task"`（fixture:28 已有第四键）；[变异审计](2026-11-16-res1-mutation-audit.md):15 仍说 gate-1 只有三键；[第二轮遗漏审计](2026-11-16-res1-omission-audit-second-pass.md):41 仍称 §1.2 与 fixture 逐字段相等，因缺该键当前不成立。三处应补该键（`real_task` 是默认省略值，digest 不变），或统一标为机械加固前快照并改 :41 的措辞。

**fail-closed 快照与 note 状态。** [遗漏审计](2026-11-16-res1-omission-audit.md):159 仍以现在时写「未提交的 fail-closed 工作树…1,023/862/144」，:278 仍称六份文档的旧句「仍待对应 owner/批次清理」；这些内容的主体已在 `dfc06d7` 更新或标快照（readiness 0/16、identity :121 等残余另列），应改为 fail-closed 批次快照并补当前 169/889/1,050。[checker note](../notes/implemented/architecture/2026-11-14-res1-check-validator.md):45 仍称 fail-closed 加固 §3.4/§5.7/§6.1 的「未知键与内层 null 不改变 digest」是 pre-identity 快照、需同批更新，但该文 §3.4/§3.5/§3.6 与 §6 已同批更新且没有 §6.1，应删改该句。

### 9.4 owner 与 schema 残余（不得单方面改）

**外层容器未知键未闭合（R1-13/R1-17）。** root、change、split、budget、anchor、non_inferiority、prereg、disjoint_from entry 与 freeze_receipt 的未知键仍被静默丢弃且不进 digest；实测 `bogus_root`、`change.parentClaimId`、`splits[1].measuredN`、`budget.hint`、`anchor.minAnchorN`、`non_inferiority.regressionEvents=5`、`prereg.bogus`、`disjoint_from[0].bogus` 与 `freeze_receipt.bogus` 全部 exit 0、valid=true、C2、findings=[]、digest `92a1891b…`。schema 已声明 `unevaluatedProperties: false` 的容器未被 checker 闭合；闭合范围、`canonicalization_version` 落点与未知键是否进 digest 归 R1-13/R1-17，签署后才实现。`unknown_fields_are_ignored_in_the_digest`（`tests/res1_check.rs:1207`）与 golden `positive_unknown_fields_ignored`（`tests/res1_golden.rs:980-987`）把当前忽略行为写成正向期望且未标 `PIN, NOT A FIX`；owner 签署闭合时应同批替换这些 pin。

**生命周期与 bundle 未读（owner/M2）。** `status=revoked` 仍 exit 0、valid=true、C2、findings=[]、digest `92a1891b…`；`Claim` 结构没有 `status`，`normalize_claim` 不投影，schema 标 `Schema-only`。`change.bundle_members` 在 `mutation_kind=bundle` 时缺省、`[]`、单成员与非数组都 exit 0、valid=true、C2、findings=[]、digest `08c835f1…`；设计 §3.3 的成员契约与无成员时的 grade 契约归 owner/M2。签署前 valid=true/C2 不得读作未撤销，也不得把无成员 bundle 当完整 C2 证据。

**disjoint 重复与零重叠。** 重复 `disjoint_from` entry 仍被接受（schema 无 `uniqueItems`）；overlap=0 的重复只改 digest，overlap=1 的重复产生两条 `W_ANCHOR_OVERLAP` 但只保留一个 `anchor.overlap.gate` C1。零重叠未解析目标（ghost 或空白 `split_id`）仍在目标解析前跳过、静默 C2；`disjoint_from_zero_overlap_unresolved_target_is_silent_c2` 是固定当前行为的只读 pin，README:326 已写 `task_overlap_count>0` 前提，这不是修复。是否先解析再跳过、是否在 parse 层拒绝重复归 owner/schema。

**其它未建模项（owner）。** N2 非 anchor provenance、C3 sealed `sealed_enforcement`/access log/allowlist、`verification_budget`、contamination、gate 主效应（`measured_n`/gain/CI/MID）与 digest canonicalization 均未实现；`verification_budget={}` 或 `{status:below_required}`、`contamination.status=confirmed`、gate 无 `measured_n` 或 `measured_n=0` 都仍 exit 0、valid=true、C2、findings=[]、digest `92a1891b…`。`jvr` 的 J-09 `diagnostic_only` 语义未签，checker 仍不读 `jvr`；`jvr_is_still_not_read` 是 no-op pin，不是实现。judge/calibration 只做了 parse 层形状闭合（未知键、非对象、三成员形状），calibration 内容不进 finding/cap/digest，也没有 `E_JVR_*` 或 `jvr.*` finding。N1 缺顶层 anchor 的 C1 政策、NOT_RUN receipt、`min_anchor_n` 5/10/29/59、嵌套 anchor 覆盖去重与 `verification_budget` 的默认值仍归 R1-3/R1-6/R1-8/R1-15；删除 anchor 的 C1 结果与日期序擦除由回归 pin 固定，pin 不是政策变更。

### 9.5 归属划分与覆盖限制

**可直接做（机械项）。** caveats[5] 的 contains 断言、主 caveat 措辞、`verifier.jvr`/`visibility_receipt_digest` 的 present-non-null 类型检查、golden `boundary_profile_lite_c2_missing_anchor` 的精确 cap 断言，以及 §9.3 的文档计数与快照同步；这些都保持 CLI shape、digest 与 grader 行为不变。未跟踪 workflow 脚本的清理同属收尾卫生，不是代码改动。

**必须由 owner/schema 决策。** 外层容器未知键闭合与 digest 归属（R1-13/R1-17）、`status=revoked` 生命周期语义、`bundle_members` 的必填形状与 grade 契约（M2）、重复 `disjoint_from` 的拒绝方式、零重叠目标的解析顺序、`anchor.split_refs`/`disjoint_from[].split_id`/`checked_digest`/`freeze_receipt.kind`/`digest` 与 §2.2:57 既有 minLength-only 字段的 `\S` 收紧，以及 N2/C3/budget/contamination/gate 主效应/canonicalization/J-09；签署前不得把这些项的实现或 pin 读成已签行为。

**覆盖限制。** 结论只对当前 `dfc06d7` 工作树与 `target/debug/orsi-eval-demo` 成立；未引入 JSON Schema validator，未做外部 anchor 池、真实 sealed/M2x receipt、模型调用、跨版本 digest canonicalization 或 owner 签署。`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。

## 10. Convergence audit（2026-11-17）

**范围与结论。** 本节综合三路只读结果（状态核验、未知未知扫描、仓库与文档审计），只追加本节，不改 §0-§9、代码、schema、README 或其它文档。已知机械项全部仍开放且没有被写成已修复；owner 项仍全部未签且未被实现；§9.3 的文档残余逐行复核仍在。未知未知扫描在 §2-§9 之外新发现 6 个代码/解析 gap 与 1 条 low 文档计数快照项，因此「收敛：未发现新 gap」不成立，审计尚未收敛。仓库与计数状态复核成立：HEAD 与 `origin/main` 同为 `dfc06d7`，计数 169/29/8/166/44、包内 889、workspace 1,050、docs 123/0，C2 基线 `92a1891b…`、caveats=10。当前工作树在审计时还有本轮 workflow 脚本 `.agents/tools/res1-convergence-audit-workflow.js`，该脚本已在审计后删除；当前只有本报告的 ` M` 追加。§9.1 的「只剩 `check-docs.mjs`」只对上一轮收尾时点成立。

### 10.1 已知项状态（复核仍开放）

**机械项。** caveats[5] 无文本断言（`tests/res1_check.rs:2440`）；`verifier.jvr` 与 `visibility_receipt_digest` 形状未校验（`src/res1_check.rs:1438`）；golden N5 只做存在性断言（`tests/res1_golden.rs:190`）；主 caveat `src/res1_check.rs:4627` 措辞未归位；空白 `disjoint_from[].checked_digest` 与 `freeze_receipt.kind`/`digest` 仍被接受。五项全部实测仍开放，§9.2 未把它们写成已修。

**owner/schema 项。** `status=revoked`、`bundle_members`、外层容器未知键、重复 `disjoint_from`、零重叠解析顺序、N2/C3/`verification_budget`/contamination/gate 主效应/canonicalization/J-09 均未实现或未签；实测仍 exit 0、valid=true、C2、findings=[]、digest `92a1891b…`（bundle 为 `08c835f1…`）；设计 §11.1 的 R1-1..R1-17 共 17 项全部未签。§9.4 与 §9.5 的归属不变。

**文档残余。** checker note :37/:45/:47、identity :121、本报告 :160、readiness :7/:31/:44、coverage :28、mutation :15、second-pass :41、omission :159/:278 的旧句与计数逐行复核仍在；:160 的 §4.2:158 仍应为 :156，:45 仍引 §3.4/§5.7/§6.1 而该文没有 §6.1、§5.7 也不含该旧句（§3.4/§3.5/§3.6/§5.7/§6 均已无该表述）。§9.3 的定性不变。

### 10.2 未知未知扫描（§2-§9 之外的新 gap）

**非 anchor `exposure_status` 不参与判定（high）。** `exposure_status` 只在 anchor 循环内检查（`src/res1_check.rs:2907`，循环入口 :2718 跳过非 anchor）；gate-1 声明 `feedback_exposed` 仍 exit 0、valid=true、C2、findings=[]、caps 仍为 `profile:C3` 与 `verifier.vi_level:C2`（digest `6114e23f…`），`not_exposed` 与 `gate_read` 同样被接受。设计 §4.6/§6.5 写明「gate 复用即 exposure」，feedback 污染的 gate/transfer 仍可支撑 C2/C3。最低修法是按 split 遍历（不限于 anchor）对 `feedback_exposed` 记 warning 并 cap C1，角色矛盾的 exposure 值另行提示；cap 维度归 owner 确认。

**非 anchor `disjoint_from` 不参与判定（high）。** `disjoint_from` 只在 anchor 循环内求值（`src/res1_check.rs:2718` 的 `if !is_anchor_split(split) { continue; }`）；gate-1 声明与 anchor-1 的 `task_overlap_count=5` 仍 C2、findings=[]（digest `117fe671…`），ghost 目标与 stale `checked_digest` 同样静默；transfer 侧在 C3 场景同样不影响 grade（X04-X06 均 C3、findings=[]）。同一重叠声明在 anchor 侧会 cap C1/C2，声明方向不对称。修法是按 `split_id` 索引全部声明并双向求值。

**anchor 自引用 `disjoint_from` 被嵌套 anchor 豁免跳过（medium）。** `src/res1_check.rs:2968-2970` 对任何 anchor 目标直接 continue；anchor-1 声明与自身 `task_overlap_count=5` 仍 C2、`anchor.status=ok`（digest `bd390301…`），stale digest 同样静默（S05 `25ccc6c2…`）。自重叠不可能是嵌套 anchor 共享，应在嵌套豁免之前按 `entry.split_id == split.split_id` 报 typed error 或 warning + C1。

**跨 role `task_set_digest` 复用矩阵不完整（high）。** 代码只覆盖 gate↔anchor、transfer↔gate/anchor 与 anchor↔train/confirmation/sealed（`src/res1_check.rs:3825-3875`）；gate/transfer 与 train/confirmation/sealed 同 digest 不 cap：C2 fixture 增加 `train-1` 并与 gate-1 同 digest 仍 C2、findings=[]（digest `f6905ce6…`），C3 场景实测 gate=train/confirmation/sealed 与 transfer=train/confirmation/sealed 均 C3、findings=[]。设计 §3.2 把「gate 当 held-out 复用」列为禁例、§6.5 要求 confirmation 与 train/gate/sealed 任务级 disjoint。修法是扩展 overlap 矩阵并对必 disjoint 分区加 C1/C2 cap，例外对归 owner 确认。

**顶层 `supersedes` 未解析、未类型校验、不进 digest（medium）。** schema:173 声明 `string|null` 且 `minLength: 1`，但 `Claim` 无该字段、`normalize_claim` 不投影；空串、对象、自引用与任意 claim id 都 exit 0、C2、digest `92a1891b…`。应按 schema 解析并拒绝空白与非字符串；是否拒绝自引用及是否投影进 `request_digest` 属 canonicalization（R1-13/R1-17）。`defeaters[].target_ref` 当前也无法解析 `/supersedes`。

**重复 JSON 对象键 last-wins（low）。** `serde_json::from_slice`（`src/res1_check.rs:962`）静默保留后出现的键：`declared_grade` 先 C1 后 C2 被当 C2 接受（digest `92a1891b…`），重复 `claim_id` 丢弃首个；BOM 已拒绝，重复键未拒。应在 parse 前做重复键检测并报 typed error，避免两个读取者对 claim_id/declared_grade 的理解不一致。

**文档计数快照（low）。** 机械加固 note :16 写「package 885、workspace 1046」且未标批次快照，同文 Follow-up 已给当前 169/889/1,050；§9.3 未列此项。应把 :16 标为 2026-11-16 批次快照或指向 Follow-up。

**收敛结论。** 未知未知扫描在 §2-§9 之外新发现 6 个代码/解析 gap 与 1 条 low 文档项，不重复 §2-§9 的已知项；「收敛：未发现新 gap」不成立，审计在补齐这些新 gap 之前不算收敛。

### 10.3 仓库与计数状态

**仓库。** `git rev-parse HEAD` 与 `origin/main` 同为 `dfc06d7f7c51e171058eaf9aaf44288d4be21aa9`，`git log origin/main..HEAD` 为空；`dfc06d7` 的 25 个路径仍是根 README、评测器 README、设计、十三份 research、三份 note、`res1_check.rs`、C2 fixture 与四个测试文件，无 workflow 脚本。当前 `git status --short` 只有报告 ` M`（§9 与本轮 §10 追加）；审计时的 `.agents/tools/res1-convergence-audit-workflow.js` 已在审计后删除。§9.1 的「`.agents/tools/` 只剩 `check-docs.mjs`、`git status` 只剩报告 M」是上一轮收尾时点。

**计数。** `res1_check` 169、`res1_schema` 29、`res1_golden` 8 个测试函数/166 条 vector、`res1_anchor_manifest` 44、包内 889、workspace 1,050 复核成立；`node .agents/tools/check-docs.mjs --strict` 为 123 篇/0 告警；设计 §11.1 的 24 个 research 链接目标全部存在。

**基线。** C2 fixture 仍 exit 0、valid=true、effective_grade=C2、findings=[]、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、caveats=10、`anchor.status=ok`、`anchor.count=29`，caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`。

### 10.4 剩余项清单（direct mechanical / owner / schema）

**可直接机械做。** caveats[5] 的 contains 断言；主 caveat 措辞与 `judge.calibration contents never enter a finding, cap or digest`；`verifier.jvr`/`visibility_receipt_digest` 的 present-non-null 类型门；golden `boundary_profile_lite_c2_missing_anchor` 的精确 cap 断言；`supersedes` 的 present 形状拒绝（非字符串、空白）；重复 JSON 键检测；§9.3 与 §10.2 的文档计数/快照同步。这些保持 CLI shape 与 grader 行为不变；`supersedes` 的 digest 投影与重复键拒绝会改变接受面或 digest，需按批次记录。

**owner 决策。** 非 anchor exposure/disjoint 的 cap 维度与角色范围；自引用 disjoint 的拒绝形态；跨 role digest 复用矩阵的必 disjoint 分区与例外；`supersedes` 是否拒绝自引用、是否进 `request_digest` 及与 `parent_claim_id` 的关系；外层容器未知键闭合与 digest 归属（R1-13/R1-17）；`status=revoked` 生命周期；`bundle_members` 必填形状与 grade 契约（M2）；重复 `disjoint_from` 的拒绝方式；零重叠目标解析顺序；`anchor.split_refs`/`disjoint_from[].split_id`/`checked_digest`/`freeze_receipt.kind`/`digest` 的 `\S` 收紧；N2/C3/`verification_budget`/contamination/gate 主效应/canonicalization/J-09。

**schema 决策。** `disjoint_from` 是否加 `uniqueItems`；`checked_digest`/`freeze_receipt.kind`/`digest` 是否加 `pattern: "\\S"`；`jvr`/`visibility_receipt_digest` 的 present-non-null 形状是否同时由 schema 与 checker 固定；`supersedes` 的 `minLength: 1` 已在 schema，checker 未实现。

**收尾卫生。** `.agents/tools/res1-convergence-audit-workflow.js` 已在审计后删除；当前 `.agents/tools/` 只剩 `check-docs.mjs`，`git status` 只有本报告 ` M`。

### 10.5 覆盖限制

**边界。** 结论只对当前 `dfc06d7` 工作树与 `target/debug/orsi-eval-demo` 成立；未跑 workspace 全量测试（只用 `--list` 与调试二进制），未引入 JSON Schema validator，未做外部 anchor 池、真实 sealed/M2x receipt、模型调用或跨版本 digest canonicalization；新 gap 的变异文件全部在 `/tmp`。`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。

## 11. Convergence fixes（2026-11-17）

**范围与结论。** 本节由文档实现在收敛修复批次之后追加，记录本批已落地的机械项、仍开放项、计数与基线，保留 §0-§10 的审计时点。代码只改 `res1_check.rs`、`tests/res1_check.rs` 与 `tests/res1_golden.rs`（两个测试文件，`tests/res1_schema.rs` 未改）；不改 schema、不改 owner 策略，也不声称审计已收敛或 owner 已签署。

### 11.1 已落地的机械项

**`verifier.jvr` 形状门。** `jvr` 缺省、`null` 或对象合法，其它 JSON 类型是 parse 层 typed error（pointer `/verifier/jvr`，CLI exit 1、stdout 为空、不产出报告与 digest）；对象内容与 J-09 的 `diagnostic_only` 语义仍不读，`jvr` 不进 `request_digest`。测试 `jvr_shape_is_typed` 断言任意对象不改变 caps/findings/digest，`null` 与缺省同 digest。

**`verifier.visibility_receipt_digest` 形状门。** 缺省、`null` 或任意字符串合法（schema 无 minLength，空串合法），其它类型是 `/verifier/visibility_receipt_digest` 的 typed error；值不进 digest。测试 `visibility_receipt_digest_shape_is_typed`。

**顶层 `supersedes` 形状门。** 缺省或 `null` 合法；present 非 null 必须是非空白字符串（ECMA-262 `\S` 口径，checker 比 schema 的 `minLength: 1` 更严，空串与纯空白是 `/supersedes` 的 typed error）。值不存储、不投影进 `request_digest`，自引用不拒绝，规范化视图没有 `/supersedes` 键，defeater 指向 `/supersedes` 仍是 `E_DEFEATER_TARGET_UNRESOLVED`。测试 `supersedes_shape_is_typed`。

**`caveats[5]` 措辞与断言。** 主 caveat 按来源重写：点名 `anchor.underpowered`（coverage 低于 claim 的 `min_anchor_n`）、`anchor.synthetic`（`provenance_class=synthetic`）、`anchor.upper_bound`（`point_only_rejects` 下 upper 越过 margin）与 `anchor.method`（`anchor.non_inferiority.method`），把 `anchor.provenance_missing` 归到 `splits[].provenance_class`，结尾统一为 `judge.calibration contents never enter a finding, cap or digest`；仍为 10 条 caveat、顺序不变。`lineage_caveats_are_appended_after_the_existing_ones` 增加 contains 断言并断言旧措辞 `contents are never read` 消失。

**golden 精确 cap 断言。** `boundary_profile_lite_c2_missing_anchor` 增加单 vector 精确集合断言 `[anchor.not_modeled:C1, profile:C1]`；其余 boundary vector 与 `assert_case` 的存在性语义不变，166 条 vector 不变。

**重复 JSON 对象键拒绝（2026-11-17 重复键批次）。** `check_path` 在 `fs::read` 之后、`serde_json::from_slice` 之前对原始字节做单遍递归下降扫描（`DuplicateObjectKey`/`DuplicateKeyScan`/`DuplicateKeyScanner`/`scan_duplicate_object_keys`，对象层用 `HashSet<String>` 跟踪 key）：任意对象层级（含数组内对象与未知字段）的重复 key 都是 `CheckError::InvalidClaim` typed error，pointer 按 RFC 6901 指向后一次出现（对象键转义 `/` 与 `~`，数组元素用十进制下标），message 在 pointer 前缀之后以 `duplicate object key` 加反引号解码 key 开头，CLI exit 1、只写 stderr、不产出报告。key 按 JSON 解码后的字符串比较（`a` 与 `\u0061` 重复，`a`/`A` 与 NFC/NFD 变体不重复）；扫描器只回答「是否有对象重复 key」，整份文档仍须由 serde 解析成功才报重复键，语法、数字范围（`1e999`）与递归深度错误优先，无法识别或超过 127 层的输入回退 `Unscannable`（serde 默认 128 remaining-depth 只接受至多 127 层）。合法且无重复的 JSON 接受面、报告 shape 与 `0cf90557…`/`92a1891b…` digest 不变。测试 `duplicate_object_keys_are_typed`（root `claim_id`/`declared_grade`、嵌套 `anchor.non_inferiority.min_anchor_n`、数组内 `splits/0/split_id`、`\u0063laim_id` 转义重复、未知键 `/`/`~` pointer、合法 pretty claim 的 CLI digest pin）与 `duplicate_key_scan_does_not_preempt_serde_errors`（尾随逗号、`1e999`、BOM、200 层嵌套都保持 serde Parse 错误且不报重复键）；`src/res1_check.rs` 另有 2 个 scanner 单元测试（`duplicate_key_scan_finds_duplicates_across_value_forms`、`duplicate_key_scan_defers_malformed_and_deep_input`，含 127/128 深度边界、NFC/NFD 不折叠、转义等价与 `1e999` 扫描行为）。

### 11.2 仍未修与延期

**重复 JSON 对象键（low）已于 2026-11-17 重复键批次闭合，见 §11.1。** §10.2 的其余代码 gap 未闭合：非 anchor `exposure_status`/`disjoint_from`、anchor 自引用 disjoint、跨 role `task_set_digest` 复用矩阵仍按 §10.2 的归属开放。

**owner/schema 项保持开放。** 外层容器未知键闭合（R1-13/R1-17）、`status=revoked` 生命周期、`bundle_members`（M2）、重复 `disjoint_from` 的拒绝方式、零重叠目标解析顺序、`anchor.split_refs`/`disjoint_from[].split_id`/`checked_digest`/`freeze_receipt.kind`/`digest` 的 `\S` 收紧、`supersedes` 是否拒绝自引用或进入 digest、N2/C3/`verification_budget`/contamination/gate 主效应/canonicalization/J-09 均未实现或未签。`valid=true`/C2 仍是机械结论，不是证据认证、生产 C2 证据或 owner 签署。

### 11.3 计数与基线（2026-11-17 实跑）

**测试。** `cargo test -p orsi-eval-demo --offline -- --list`：`res1_check` 174（169→172→174；收敛修复批次新增 `jvr_shape_is_typed`、`visibility_receipt_digest_shape_is_typed`、`supersedes_shape_is_typed` 三项，`caveats[5]` 断言并入既有测试函数；重复键批次新增 `duplicate_object_keys_are_typed` 与 `duplicate_key_scan_does_not_preempt_serde_errors` 两项 CLI 测试，`src/res1_check.rs` 的 lib 单元测试 55→57，新增两个 scanner 测试）、`res1_schema` 29、`res1_golden` 8 个测试函数/166 条 vector（17/12/15/24/74/17/7，不变）、`res1_anchor_manifest` 44、`res1_anchor_sim` 76、`res1_plan` 68；package 896（889→892→896）、workspace 1,057（1,050→1,053→1,057）。`cargo test --workspace --offline` exit 0，`cargo fmt --all --check` exit 0。

**基线与工具。** `claim()` 的 `0cf90557…`、C2 fixture 的 `92a1891b…`（含 `caveats.len()==10`、`anchor.status=ok` 与 caps `[profile:C3, verifier.vi_level:C2]`）、v0/system fixture 的 `a1e0a3fc…` 与身份硬 pin `53327f12…` 全部保持；CLI 对三个新形状违规均 exit 1、stdout 为空、stderr 为 typed message、不产出报告。`node .agents/tools/check-docs.mjs --strict` 为 123 篇/0 告警（含本节），`git diff --check` 干净。

**文档。** 评测器 README 已同步 `res1_check` 174、golden 166 条 vector、jvr/visibility/supersedes 形状门、`caveats[5]` 措辞与重复键 parse 前字节扫描的 typed error/pointer 规则；根 README 已同步 workspace 1,057 与 jvr/visibility/supersedes 三个形状门及重复键扫描描述；`res1_schema` 29 已在评测器 README:776 与两篇 note 记录；package 896 出现在 §11.3、§12.2 与两篇 note 记录，两份 README 未单列 package 896；checker note、机械加固 note 与 §9.3/§10.2 的文档残余（identity :121、本报告 :160、coverage §1.2、mutation :15、second-pass :41、readiness :7/:31/:44、omission :159/:278）同批更新。

### 11.4 性质声明

收敛修复批次闭合 §10.4「可直接机械做」中除重复 JSON 键检测外的代码项（`caveats[5]` 断言、主 caveat 措辞、`jvr`/`visibility_receipt_digest` 形状门、golden 精确 cap、`supersedes` present 形状门），并同步 §9.3/§10.2 的文档计数与快照；2026-11-17 重复键批次随后闭合重复键检测。全部 owner/schema 项保持开放，因此审计仍不算收敛：§10.2 的 6 个代码/解析 gap 中 `supersedes` 形状门与重复 JSON 键检测已闭合（digest 投影与自引用仍归 owner），其余四项未修。

## 12. Duplicate-key scanner audit（2026-11-17）

**范围与结论。** 本节综合三路只读结果（scanner 对抗测试、计数与文档复核、收敛 gap 复核），只追加本节，保留 §0-§11 的审计时点，不改代码、schema、README 或 §11.3。scanner 对工作树构建的 `--res1-check`（`CARGO_TARGET_DIR=/tmp/orsi-audit-target`，仓库未写入）共约 2,336 次调用：169 个定向用例（97 duplicate、51 serde-invalid、21 clean）、1,300 个合法随机文档（650 含单一重复、650 无重复）、840 个变异/非法字节输入、26 个边界/集成用例，另加 1 次 `--res1-plan` 交叉探针。**未发现 scanner 差异**：无任何可复现的 false positive、false negative、pointer 错误或抢占 serde 错误。

### 12.1 对抗测试覆盖

**定向与随机差分。** 定向套件覆盖根对象、嵌套对象、数组内对象、任意深度未知字段、根数组与数组套数组的重复，数组下标取 0/2/10/12；随机差分分别用 150+500 个合法含单一注入重复文档、150+500 个合法无重复文档与 240+600 个变异字节输入，生成器随机选择原文/`\uXXXX`/`\/`/代理对拼写并注入任意 RFC 空白，独立计算期望 pointer。

**转义与规范化。** 转义与原文拼写按解码后 key 比较：`a` 与 `\u0061`、`é` 与 `\u00e9`、大小写十六进制、`/` 与 `\/`、`~` 与 `\u007e`、反斜杠与引号的原文/转义拼写、代理对转义与直接 UTF-8（U+1F600）均判为重复并回显解码 key；大小写与 Unicode 规范化不折叠（`a`/`A` 与 NFC `é` 对 NFD `e`+组合符均为 Clean）。

**Pointer。** RFC 6901 pointer 在 97 个定向与 650 个 fuzz 重复用例中全部指向后出现项：`~`→`~0`、`/`→`~1` 且转义顺序正确（`~1`→`~01`、`~01`→`~001`、`a~/b`→`a~0~1b`），祖先 key 含 `/`/`~` 或为空时同样转义，数组元素用十进制下标（`/a/10/k`、`/arr/5000/k`、4999 层路径），空 key 为 `/`，含 NUL/换行/制表/引号/反引号/DEL/emoji/NEL/ZWJ 的 key 均正确。

**位置与顺序。** 重复覆盖根对象、嵌套对象、数组内对象、任意深度未知字段与数组套数组，以及合法 `res1-claim-1` fixture 内未知/嵌套 `change`/`splits[0]`/已知 `change.case_id` 重复；5,000 成员对象与 5,001 元素数组的尾部重复也正确；首个重复按文档扫描顺序选取，根 `a` 的第二次出现先于其子树中的 `x` 重复（`{"a":1,"a":{"x":1,"x":2}}`→`/a`）。

**serde 错误优先。** 51 个定向非法文档与 600 个变异输入对尾随逗号、多根、BOM、1e999/1e309/-1e999、400 位整数、孤立代理、NaN/Infinity、坏转义、裸控制字符、非法 UTF-8、FF/VT/NBSP 空白、未加引号 key 与截断均返回 invalid JSON claim 而非 duplicate；无 panic、无退出码 101/信号，全部 exit 0 或 1。

**深度边界。** 127 个容器（纯数组、纯对象、63+63 混合）仍报重复；128 个容器由 serde 报 recursion limit exceeded 且不报重复（D01-D04、C05-C07、X1/X2、Y8），与 `MAX_SCAN_DEPTH=127`（`src/res1_check.rs:997`）及 serde_json 1.0.154 默认 128 remaining-depth 对齐。

**合法输入与优先级。** 合法无重复输入的 `res1_claim_v0.json`、其 minify 形式与 `claim_id` 转义拼写变体均 exit 0（`--json` valid=true），无重复的非 claim JSON 只报 claim typed error、从不报 duplicate；重复错误优先于 claim 形状/schema typed error（`schema_version` 非字符串重复、`claim_id` 非法类型重复、合法 fixture 注入重复均 exit 1、stdout 为空、pointer 精确）。

### 12.2 通过项与计数

**未发现 scanner 差异。** 重复判定与 Python `object_pairs_hook` 逐案一致，1,300 个合法 fuzz 文档与 169 个定向用例中零分歧、无 false positive 或 false negative；孤立代理/NaN/BOM/数字溢出等 Python 与 serde 的已知接受面差异均按 serde 判 Parse，符合文档声明的优先级；`check_value` 按文档不检测重复且仅被测试调用（grep 确认无运行时代码调用），该边界无额外运行风险。

**合法 JSON digest 不变。** scanner 只改 `check_path`（`src/res1_check.rs:1254-1277`），在 `fs::read` 后、`serde_json::from_slice` 前扫描原始字节；合法且无重复的 JSON 接受面、报告 shape 与 digest 不变：`claim()` `0cf90557…`、C2 fixture `92a1891b…`、v0/system fixture `a1e0a3fc…` 全部保持。

**计数。** 实跑 `res1_check` 174、`res1_schema` 29、`res1_golden` 8 个测试函数/166 条 vector（17/12/15/24/74/17/7）、`res1_anchor_manifest` 44，package 896、workspace 1,057；`node .agents/tools/check-docs.mjs --strict` 为 123 篇/0 告警，`git diff --check` 与 `cargo fmt --all --check` 干净，与 §11.3 一致。

**C2 基线。** C2 fixture exit 0、valid=true、effective_grade=C2、findings=[]、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、caveats=10、`anchor.status=ok`、`anchor.count=29`，caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`。

### 12.3 剩余 gap 与 owner/schema 项

**§10.2 仍开放的代码 gap（非新项）。** 非 anchor `exposure_status`、非 anchor `disjoint_from`、anchor 自引用 `disjoint_from`、跨 role `task_set_digest` 复用矩阵四项仍按 §10.2 的归属开放，本次复测仍为 C2、findings=[]（digest 与 §10.2 一致）；§10.2 的 `supersedes` 形状门与重复 JSON 键检测已按 §11.1/§11.4 闭合，`supersedes` 的 digest 投影与自引用拒绝仍归 owner。

**§11.2 owner/schema 项（仍开放，非新 gap）。** 外层容器未知键闭合（R1-13/R1-17）、`status=revoked` 生命周期、`bundle_members`（M2）、重复 `disjoint_from` 拒绝、零重叠目标解析顺序、`anchor.split_refs`/`disjoint_from[].split_id`/`checked_digest`/`freeze_receipt.kind`/`digest` 的 `\S` 收紧、`supersedes` 自引用/进 digest、N2/C3/`verification_budget`/contamination/gate 主效应/canonicalization/J-09 均未实现或未签；`valid=true`/C2 仍是机械结论，不是证据认证、生产 C2 证据或 owner 签署。

**scanner 边界（不属于本扫描器违约）。** 兄弟入口 `--res1-plan`（`src/res1_plan.rs:577`）、`--res1-anchor-manifest`（`src/res1_anchor_manifest.rs:301`）与 `--audit-report`（`src/claim_audit.rs:169`）仍用裸 `serde_json::from_slice`，重复 key 静默 last-wins（一个 plan 请求含 `"endpoint":"bogus","endpoint":"binary"` 时 `--res1-plan --json` 退出 0、`endpoint=binary`）；文档把重复键保证明确限定在 `check_path`/`--res1-check`，故这是跨入口缺口而非本扫描器违约。重复 key 含反引号/换行/NUL 时，`duplicate object key` 错误消息的边界有歧义（pointer 本身仍正确）；`MAX_SCAN_DEPTH=127` 与 serde_json 默认 remaining-depth 128 版本耦合，依赖升级改变默认上限时会走 `Unscannable` 并静默漏报。

### 12.4 非 scanner 观察

**§11.3 记录位置不一致（low，已修）。** 原句曾写「`res1_schema` 29 与 package 896 只在本节记录，两份 README 都未单列这两个数字」；评测器 `README.md:776` 明确写「共 29 项」，checker note:49 与机械加固 note:42 也记录 29/896，因此该记录位置声明至少对 `res1_schema` 29 不成立。§11.3 现已改为承认这些记录位置，本条保留审计时点观察。

**d1 外部锚自报（新增观察，非 scanner 差异）。** `change.external_anchor=true` 是纯自报布尔，代码只在 `src/res1_check.rs:4244` 用它免除 d1 的 C1 cap，不读外部锚 receipt 或独立证据；d1 + `impact_radius=R2` + 完整 ApprovalGrant 在 true 时 exit 0、C2、findings=[]（以 `anchor_claim()` 基座为 `a886d11b…`，以 C2 fixture 基座为 `ca81dafe…`），改 false 即 C1（同两基座分别为 `c509aa62…`、`ec8f7ee1…`）。该 fail-open 不在 §2-§11，属 R1-10 的 owner 项/披露缺口。

**已知项复述（非新 gap）。** mutation audit 已记录、§2-§11 尚未承接的三项是已知覆盖缺口而非新代码回归：整项删除 `splits[1].disjoint_from` 仍 C2（`04f07920…`，A34/Y06）；`method=exact_zero_event_upper` 带正 `regression_events` 被 cap，改 `method=tost` 后同一组数值 C2（`9318c196…`，A15/A16）；anchor `measured_n` 自报即得 `anchor.count`（`a19c6052…`）。

**覆盖限制。** 结论只对当前工作树（含未提交的重复键批次）与 `target/debug/orsi-eval-demo` 成立；未验证跨版本 digest canonicalization、真实 external anchor 或 d1 外部锚的存在性；fuzz/变异文件全部在 `/tmp/orsi-dup-audit`。

## 13. Entry-point parser parity audit（2026-11-17）

**范围与结论。** 本节综合三路只读结果（入口实测、文档与计数复核、剩余 gap 与 owner/schema 复核），只追加本节，保留 §0-§12 的审计时点，不改代码、schema、README 或 §0-§12。结论：任意对象深度、以 typed duplicate-key error 拒绝的只有 `--res1-check`/`check_path`（`Catalog::cli` 与 `--predictions`/`--bfcl-data` 的 struct 反序列化只对重复已知字段报 `duplicate field`，`--verify-datasets` 降级为 `manifest_warning`，其余 value-based 入口 last-wins）；`--res1-plan`、`--res1-anchor-manifest`、`--res1-anchor-sim`、`--audit-report`、`--stats` 与 `--history`/`--compare` 的 ledger JSONL 仍全部 last-wins，且已实测可翻转判定与退出码（`--res1-plan` 的 `anchor_n` 29→5 把 `max_claim_grade` 从 C2 翻到 C1；`--audit-report` 的 `claim_grade` C3→C1 把 exit 1/violation 翻成 exit 0/clean）。BOM、尾随逗号与多根在所有单文档入口一致以 typed parse error exit 1 拒绝；`--verify-datasets` 按其文档把 MANIFEST 解析错误降级为 `manifest_warning`/exit 0。未知键在所有 value-based 入口被静默丢弃，`--res1-check` 只在 verifier、approval_grant、grant_ref、verifier.judge 与 judge.calibration 五个闭合对象拒绝。894 次对抗/fuzz 调用无 panic、无 exit 101。计数 174/29/8/166/44、package 896、workspace 1,057、docs 123/0 与 C2 基线 `92a1891b…`、caveats=10 复核成立；设计 §11.1 的 24 个 research 链接全部可解析。

**方法。** 入口实测一路对全部读取本地 JSON 的 CLI 入口逐项注入重复键、BOM、尾随逗号、多根、未知键、`null` 与错类型：`--res1-check`、`--res1-plan`、`--res1-anchor-manifest`、`--res1-anchor-sim`、`--audit-report`、`--stats`、`--history`/`--compare`、经 `ORSI_EVAL_DATASET_CATALOG_PATH` 的 `--list-datasets`/`--fetch-*` 与 `--verify-datasets` 的 MANIFEST，以及 `orsi-adapter-fixture` 的 JSON-RPC；每份记录 exit code、stdout、stderr 与报告字段。文档路用 `cargo test --list`、`node .agents/tools/check-docs.mjs --strict`、`rg` 与逐文件阅读复核计数、C2 基线、README/note 口径与设计 §11.1；gap 路用当前调试二进制复测 §10.2/§12.3 与 owner/schema 项，并在 §2-§12 之外补测日期序、grant 语义与 digest 矩阵。

### 13.1 解析行为矩阵

| 入口（解析点） | 重复键 | BOM、尾随逗号、多根 | 未知键 | `null` 或类型 |
|---|---|---|---|---|
| `--res1-check`（`check_path`，[res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs):1261） | 任意对象深度 typed error，pointer 指后出现项，让位于 serde 语法/数字/深度错误 | typed parse error，exit 1 | root/change/splits/anchor/non_inferiority/prereg/budget 静默忽略且 digest 不变；verifier、approval_grant、grant_ref、verifier.judge、judge.calibration 五个闭合对象拒绝，exit 1 | 必填字段 typed error，exit 1 |
| `--res1-plan`（`plan_path`，[res1_plan.rs](../../packages/orsi-eval-demo/src/res1_plan.rs):577） | last-wins；`anchor_n` 29→5 得 C1、5→29 得 C2，exit 0；嵌套 `audit.sample_n` 10→20 输出 20；重复键先出现的 null 被后值覆盖 | typed parse error，exit 1 | root 与嵌套 audit 静默忽略（README:233 声明「未知字段允许但忽略」） | 必填 `schema_version` 缺失或 null 是 typed error（`plan request has no string schema_version`）；可选字段 null 等同缺省 |
| `--res1-anchor-manifest`（`manifest_path`，[res1_anchor_manifest.rs](../../packages/orsi-eval-demo/src/res1_anchor_manifest.rs):301） | last-wins；`frame_id` 与嵌套 `tasks[].task_id` 取后值，digest 与选集改变，exit 0 | typed parse error，exit 1 | 静默忽略（模块文档声明 `Unknown fields are ignored`） | 必填字段 null/类型错误 typed error；可选字段 null 等同缺省（如 `other_splits:null` 退出 0） |
| `--res1-anchor-sim`（`sim_path`，[res1_anchor_sim.rs](../../packages/orsi-eval-demo/src/res1_anchor_sim.rs):421） | last-wins；`seed` 与嵌套 `models[].id` 取后值，`request_digest` 改变，exit 0 | typed parse error，exit 1 | 静默忽略（模块文档声明） | 必填字段 null/类型错误 typed error；可选字段 null 等同缺省（如 `min_anchor_n:null` 退出 0） |
| `--audit-report`（`audit_path`，[claim_audit.rs](../../packages/orsi-eval-demo/src/claim_audit.rs):169） | last-wins；`claim_grade` C3→C1 把 exit 1/violation 翻成 exit 0/clean | typed parse error，exit 1 | root 与嵌套静默忽略（未声明） | `claim_grade`/`decision` 为 `null` 或数字成 `claim_grade="<missing>"`、violation、exit 1 |
| `--stats`（`stats_path`，[stats.rs](../../packages/orsi-eval-demo/src/stats.rs):205） | last-wins；`candidate_id` 与 `results[].passed` 取后值，判定依后值 | typed parse error，exit 1 | 静默忽略（未声明） | `claim_grade`/`decision` 的 `null` 或错类型被完全忽略，exit 0 |
| `--history`/`--compare`（`ledger::read_records`，[ledger.rs](../../packages/orsi-eval-demo/src/ledger.rs):594） | 先 `Value` 再 `from_value`，重复键已折叠，last-wins；重复键先出现的 null 被后值覆盖 | typed parse error，exit 1 | 静默忽略（README:133 声明 `--history --json` 重新序列化时丢弃未知字段） | `schema_version` 缺失或 null 记为 `<missing>` 并按 unsupported schema exit 1；可选字段按 struct 缺省处理 |
| `--list-datasets`/`--fetch-*`（`Catalog::cli`，[dataset_catalog.rs](../../packages/orsi-eval-demo/src/dataset_catalog.rs):259） | 直接 struct 反序列化，重复已知字段报 `duplicate field`，exit 1 | BOM、尾随逗号 typed parse error，exit 1（多根未单列） | 静默忽略 | 类型错误 typed parse error |
| `--verify-datasets` 的 MANIFEST | `duplicate field` 产生 `manifest_warning`，byte status 不变，exit 0（文档声明） | 重复键、BOM、尾随逗号同为 `manifest_warning`，exit 0 | 静默忽略 | `manifest_warning` |
| `orsi-adapter-fixture` | JSON-RPC `id` last-wins，回显后值 | BOM、尾随逗号回 code `-32700` parse error，继续循环，进程 exit 0（协议声明） | 静默忽略 | 按 JSON-RPC 错误 |
| `--predictions`/`--bfcl-data`（[tool_suite.rs](../../packages/orsi-eval-demo/src/tool_suite.rs):2540，仅代码核对） | 直接 typed `from_str`，拒绝重复已知字段 | typed parse error | 静默忽略 | typed error |

### 13.2 文档声明差异与未声明不一致

**文档已声明的差异。** `--res1-anchor-manifest` 与 `--res1-anchor-sim` 的模块文档写明未知字段被忽略；`--verify-datasets` 的 MANIFEST 解析错误按文档降级为 `manifest_warning` 且 exit 0；`orsi-adapter-fixture` 的 JSON-RPC 循环按协议对 parse error 回 `-32700` 并继续；`--res1-check` 的重复键保证明确限定在 `check_path`/CLI，`check_value` 接收已解析 `Value` 不提供该保证（运行时代码无 `check_value` 调用）。README 与 checker note 未把该保证外推到其它入口：评测器 README 的重复键段落在 `## --res1-check` 节内（:314–336），根 README 的句子位于 `--res1-check` 特性从句内（:29），checker note 点名 `check_path`（:37/:49）。

**未声明的不一致。** 第一，重复键保证只在 `--res1-check`，其余 value-based 入口全部 last-wins，其中 plan/audit/manifest/sim/stats/ledger 的模块文档均未声明重复键策略。第二，同一 workspace 的 JSON 读取者对重复已知字段判定相反：ledger 先折叠为 `Value` 再反序列化（last-wins），`Catalog::cli` 直接 struct 反序列化报 `duplicate field`，`--verify-datasets` 再按文档降级为 warning。第三，未知键容忍在 manifest/sim 的模块文档、plan（README:233「未知字段允许但忽略」）与 ledger（README:133 声明 `--history --json` 重新序列化时丢弃未知字段）都有声明，只有 audit/stats 未声明。第四，`--audit-report` 与 `--stats` 对同一报告字段的 `null`/错类型行为相反：audit 把 `claim_grade`/`decision` 当 `<missing>` 并 exit 1，stats 直接忽略并 exit 0；`--res1-check`/`--res1-plan`/`--res1-anchor-manifest`/`--res1-anchor-sim` 对必填字段的 `null`/类型错误统一 typed error。第五，`--res1-check` 对 root/change/splits/anchor/non_inferiority/prereg/budget 的未知键静默忽略（`verifier`、`approval_grant`、`grant_ref`、`verifier.judge` 与 `judge.calibration` 五个闭合对象除外），而这些容器的 schema 已声明 `unevaluatedProperties: false`；这是 §9.4 已记录的 owner/schema 项（R1-13/R1-17），不是本节新增。

**§12.3 清单的当前延伸。** §12.3 把跨入口重复键缺口限定为 `--res1-plan`（`res1_plan.rs:577`）、`--res1-anchor-manifest`（`res1_anchor_manifest.rs:301`）与 `--audit-report`（`claim_audit.rs:169`）；当前实测同一缺口还包括 `--res1-anchor-sim`（`res1_anchor_sim.rs:421`）、`--stats`（`src/stats.rs:205`）与 ledger JSONL（`src/ledger.rs:594`，`--history`/`--compare`）。这是同一已知缺口的清单补全，不是新缺口类别；§12.3 的三入口表述按本节矩阵读。

**共同拒绝面。** BOM、尾随逗号与多根在 `--res1-check`、`--res1-plan`、`--res1-anchor-manifest`、`--res1-anchor-sim`、`--audit-report`、`--stats` 与 `--history` 都 exit 1、stderr 为 typed parse error、stdout 为空；所有 894 次对抗/fuzz 调用只出现 exit 0/1，无 panic、exit 101 或信号。

### 13.3 计数、C2 基线与设计 §11.1

**计数。** `cargo test -p orsi-eval-demo --offline -- --list` 为 `res1_check` 174、`res1_schema` 29、`res1_golden` 8 个测试函数/166 条 vector（17/12/15/24/74/17/7）、`res1_anchor_manifest` 44、`res1_anchor_sim` 76、`res1_plan` 68、lib 单元测试 57、package 896；`cargo test --workspace --offline -- --list` 为 1,057。`node .agents/tools/check-docs.mjs --strict` 为 123 篇/0 告警（含本节），`git diff --check` 与 `cargo fmt --all --check` exit 0。

**C2 基线。** C2 fixture `res1_claim_c2_anchor_v0.json` 仍 exit 0、valid=true、effective_grade=C2、findings=[]、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、caveats=10、`anchor.status=ok`、`anchor.count=29`，caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`。

**设计 §11.1。** 该节有 24 个唯一 research 链接且全部可解析，正文写「二十四份报告」；该节总共 26 个链接，另两份是评测器 README 与 system schema note。R1-1..R1-17 共 17 项仍全部未签。

**文档口径。** 评测器 README 已同步 `res1_check` 174、golden 166 条 vector、jvr/visibility/supersedes 形状门、`caveats[5]` 措辞与重复键 parse 前字节扫描；根 README 已同步 workspace 1,057 与三个形状门及重复键扫描描述；两份 README 未把重复键保证外推到 `--res1-check` 之外的入口。

### 13.4 剩余 §10.2/§12.3 与 owner/schema 项（已知项，非新 gap）

**§10.2 仍开放的四个代码 gap。** 非 anchor `exposure_status`（gate 声明 `feedback_exposed` 仍 exit 0、valid=true、C2、findings=[]，digest `6114e23f…`）、非 anchor `disjoint_from`（gate 声明与 anchor 重叠 5 仍 C2，digest `117fe671…`）、anchor 自引用 `disjoint_from`（自重叠 5 仍 C2、`anchor.status=ok`，digest `bd390301…`）与跨 role `task_set_digest` 复用矩阵（train-1 与 gate-1 同 digest 仍 C2，digest `f6905ce6…`）全部仍开放；§10.2 的 `supersedes` 形状门与重复 JSON 键检测已闭合，`supersedes` 的 digest 投影与自引用拒绝仍归 R1-13/R1-17。

**d1 外部锚自报。** `change.external_anchor=true` 仍是纯自报布尔，只免除 d1 的 C1 cap，不读外部锚 receipt 或独立证据；true 时 C2（以 C2 fixture 为基座 digest `ca81dafe…`），false 时 C1（`ec8f7ee1…`）。该 fail-open 归 R1-10，属披露缺口。

**owner/schema 项仍全部未实现或未签。** 外层容器未知键闭合（R1-13/R1-17；root/change/split/budget/anchor/non_inferiority/prereg/disjoint_from/freeze_receipt 的未知键静默丢弃且不进 digest）；`status=revoked` 生命周期；`bundle_members`（M2）；重复 `disjoint_from` 与零重叠目标解析顺序；`anchor.split_refs`/`disjoint_from[].split_id`/`checked_digest`/`freeze_receipt.kind`/`digest` 的 `\S` 收紧；`supersedes` 自引用/进 digest；N2 非 anchor provenance、C3 sealed、`verification_budget`、contamination、gate 主效应、canonicalization 与 J-09。`valid=true`/C2 仍是机械结论，不是证据认证、生产 C2 证据或 owner 签署；设计 §11.1 的 R1-1..R1-17 全部未签。

### 13.5 本轮新登记与报告状态

**§2-§12 未承接的当前 fail-open（本轮登记，非已修）。** one-shot grant 的 `max_uses=100` 与 `expires_at=2000-01-01` 在 d1 仍 C2（digest `c49a4156…`/`38a4c028…`），第二轮遗漏审计已登记，本报告此前未承接；`anchor.non_inferiority.prereg.frozen_at`（2026-10-15）晚于 anchor split 的 `frozen_at`（2026-10-01）但早于 `measured_at` 仍 C2（`931e1252…`），日期序现只比较 prereg 与 measured_at；`freeze_receipt.recorded_at`（2026-09-01）早于 split `frozen_at`（2026-10-01）仍 C2（`835009e8…`）；confirmation 与 train/sealed 共用 `task_set_digest` 在 C3 下不 cap（`75a77698…`/`019c8ff5…`），两个 transfer split 共用 digest 也不 cap（`572e9a1f…`），§10.2 只覆盖跨 role；`transfer_edges` 不解析、不类型校验，`[{bogus:1}]` 与 `5` 均 C3、digest `88265efc…`；`defeater`/`re_grade`/`re_assessment` 的未知键未按 schema `unevaluatedProperties: false` 拒绝，均 C2；schema 声明但 checker 不读的根字段错类型被静默接受，`evidence_refs=5`、`plan_ref=5` 仍 C2、digest `92a1891b…`。以上均为 owner/schema 或机械决策项，不是入口 parity 修复，也不改变 §10.2 的定性。

**报告内文档状态（当前）。** 第一，§11.3:365 原写「package 896 只在 §11.3 与两篇 note 记录」，同报告 §12.2:397 也记录 package 896；本次修订已把 §11.3 改为「package 896 出现在 §11.3、§12.2 与两篇 note 记录」，两份 README 未单列 package 896。第二，§12.4:411 原引用 §11.3 的旧句；§11.3 已改为承认评测器 README:776 与两篇 note 记录 `res1_schema` 29，§12.4 也已标为“low，已修”，不再是指向现行句的 finding。第三，审计时工作树有 14 个已修改文件与未跟踪的 `.agents/tools/res1-entrypoint-parity-audit-workflow.js`（9,429 字节）；该脚本已在审计后删除，当前 `git status` 只剩 14 个已修改文件（本批未提交），`.agents/tools/` 只剩 `check-docs.mjs`。

### 13.6 覆盖限制

**边界。** 结论只对当前工作树与 `target/debug/orsi-eval-demo` 成立；未引入 JSON Schema validator，未做外部 anchor 池与许可、真实 sealed/M2x receipt、模型调用、跨版本 digest canonicalization 或 owner 签署；`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。入口变异文件全部在 `/tmp/orsi-parity13`，重复键 fuzz 与扫描证据在 `/tmp/orsi-dup-audit`；`--predictions`/`--bfcl-data` 的 JSONL 行为来自代码核对，未实跑。§12.1/§12.2 的 scanner 结论经抽样复核仍成立；除 `--res1-check` 外，value-based 入口仍 last-wins（`Catalog::cli` 与 `--predictions`/`--bfcl-data` 只拒绝重复已知字段，`--verify-datasets` 降级 warning），因此同一份输入可被不同读取者读出不同判定，这是当前状态而非已修项。

## 14. 2026-12-19 复验与 schema 闭合第三批

**范围与结论。** 本节先复验未提交的 2026-11-17 批次（收敛修复 + 重复键 + §11-§13 审计）在当前工作树仍成立，再记录 2026-12-19 schema 闭合第三批的落地与实测。第三批把 schema 已声明 `unevaluatedProperties: false` 的 `defeaters[]` 对象项、`re_grade`、`re_assessment` 在 parse 层闭合未知键，并给 schema 已声明但 checker 不消费的根字段 `transfer_edges`/`evidence_refs`/`plan_ref` 加 present 形状门；决策与备选见 [schema 闭合第三批 note](../notes/implemented/architecture/2026-12-19-res1-schema-closure-shape-gates.md)。不改 schema、caveat、grade 政策与 owner 未签面。

### 14.1 未提交批次复验（2026-12-19）

**测试与基线。** `cargo test --workspace --offline` exit 0：`res1_check` 174、`res1_schema` 29、`res1_golden` 8 个测试函数/166 条 vector、`res1_anchor_manifest` 44、`res1_anchor_sim` 76、`res1_plan` 68、lib 单元测试 57、package 896、workspace 1,057，与 §11.3/§12.2/§13.3 一致；`cargo fmt --all --check` exit 0。C2 fixture 仍 exit 0、valid=true、effective_grade=C2、findings=[]、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、caveats=10。工具链已升级到 cargo/rustc 1.100.0（§11.3 时点为 1.99.1），计数与基线不受影响。

**文档计数 123→122。** `node .agents/tools/check-docs.mjs --strict` 现为 122 篇/0 告警。差异来源是已提交的 Curia 2.7.1 升级（`7179c02`，2026-11-30）删除了 `.agents/skills/prose-standard/SKILL.md`；§10.3/§11.3/§12.2/§13.3 的「123 篇」是 2026-11-17 审计时点快照，不是当前计数。本节与第三批 note 落盘后回到 123 篇（新增 1 篇 note）。

### 14.2 第三批落地与实测

**实现。** 只改 `src/res1_check.rs`（parse_claim 与模块文档）、`tests/res1_check.rs`（+6 项）与 `tests/res1_schema.rs`（pending 字段中立测试的注释改写，断言不变）。parse 层顺序：`supersedes` 门之后依次 `transfer_edges` → `evidence_refs` → `plan_ref` → `defeaters`（数组序）→ `re_grade` → `re_assessment`。闭合键集：defeater 八键（含 deprecated `status`；canonical 的 `declared_status` 按未知键拒绝）、re_grade 三键、re_assessment 两键；未知键取字典序首个，pointer 按 RFC 6901 转义并带数组下标。形状门：`transfer_edges` 对象数组（逐项校验）、`evidence_refs` 非空字符串数组（schema `minLength: 1`，不做 `\S` 收紧）、`plan_ref` 对象；三者内容不读、不进 finding/cap/digest。已知字段语义与非对象形状保持原有 finding 路径（`E_DEFEATER_FIELD`/`E_REGRADE_FIELD`/`E_REASSESSMENT_FIELD`），不做 error 级别迁移。§13.1/§13.2 的「五个闭合对象」是审计时点状态，本批后闭合对象为八个（新增 defeater 对象项、`re_grade`、`re_assessment`），§13 矩阵按本节读。

**测试。** `tests/res1_check.rs` 174→180（新增 `defeater_unknown_keys_are_typed`、`re_grade_unknown_keys_are_typed`、`re_assessment_unknown_keys_are_typed`、`transfer_edges_shape_is_typed`、`evidence_refs_shape_is_typed`、`plan_ref_shape_is_typed`）；`res1_schema` 29、`res1_golden` 8 函数/166 vector、`res1_anchor_manifest` 44、`res1_anchor_sim` 76、`res1_plan` 68、lib 57 不变；package 896→902、workspace 1,057→1,063，`cargo test --workspace --offline` exit 0，`cargo fmt --all --check` exit 0（cargo/rustc 1.100.0）。

**CLI 与基线。** 变异探针（`/tmp/orsi-batch3`）：C2 fixture 注入 `transfer_edges=5` 与 `re_grade` 未知键 `extra` 均 exit 1、stdout 为空、stderr 为 typed message（pointer 分别 `/transfer_edges` 与 `/re_grade/extra`）。合法 claim 的 digest 不变：`claim()` `0cf90557…`、C2 fixture `92a1891b…`（valid=true、C2、findings=[]、caveats=10）复验保持；三个根字段的合法形状（空数组/空对象/null/任意内容）caps/findings/digest 与缺省相同，由新测试逐项断言。

**文档面。** 评测器 README 的 `--res1-check` 契约段、退出码段与测试清单同步第三批（`res1_check` 180）；根 README 同步 workspace 1,063、工具链 1.100.0 与第三批特性从句，并把 Curia 版本引用从 2.5/2.5.0 改为 2.7/2.7.1（与 CLAUDE.md 和 `.agents/README.md` 对齐，属 Curia 升级遗留的文档准确性修复）；checker note 追加 2026-12-19 状态条。`node .agents/tools/check-docs.mjs --strict` 123 篇/0 告警（含本节与新 note），`git diff --check` 干净。

### 14.3 剩余项与覆盖限制

**仍开放（归属不变）。** §10.2 四个代码 gap（非 anchor `exposure_status`/`disjoint_from`、anchor 自引用 disjoint、跨 role digest 复用矩阵）的 cap 维度归 owner；§13.5 的日期序扩展、one-shot grant 语义、跨入口重复键 parity（§13 矩阵）、`supersedes` 自引用/digest 投影、外层容器未知键闭合（R1-13/R1-17）、N2/C3/sealed/budget/contamination/gate 主效应/J-09 与 d1 外部锚自报（R1-10）均未动。schema 的 `transfer_edges`/`jvr` 描述「does not read it」按先例解释为内容与语义不读，形状自本批起校验；schema 文本本身未改。

**边界。** 结论只对当前工作树与 `target/debug/orsi-eval-demo` 成立；未引入 JSON Schema validator，未做模型调用、真实 sealed/M2x receipt、跨版本 digest canonicalization 或 owner 签署；变异探针在 `/tmp/orsi-batch3`。`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。

## 15. 2026-12-19 根字段形状门补全批次

**范围与结论。** 本节记录 schema 闭合第三批之后的根字段形状门补全批次：给 schema 已声明但 checker 不消费的其余 11 个根字段（`evidence_grade`/`standard`/`status`/`prereg_id`/`caveats`/`population`/`context`/`metric`/`horizon`/`scope`/`contamination`）加 present 非 null 顶层形状门。§10.2/§13.5 登记的「schema 声明但 checker 不读的根字段错类型被静默接受」fail-open 至此对 active root 全部已声明字段闭合（第三批 3 个 + 本批 11 个）。决策与备选见 [根字段形状门补全 note](../notes/implemented/architecture/2026-12-19-res1-root-gate-completion.md)。不改 schema、caveat（仍 10 条）、CLI 13 键 shape、grade 政策与 owner 未签面。

### 15.1 实现与门边界

**实现。** 只改 `src/res1_check.rs`（`parse_claim` 与模块文档）与 `tests/res1_check.rs`（+11 项）。11 个门插在 `plan_ref` 门之后、`defeaters` 闭合块之前，按 schema 声明序固定：`evidence_grade` → `standard` → `status` → `prereg_id` → `caveats` → `population` → `context` → `metric` → `horizon` → `scope` → `contamination`；旧门 `supersedes` → `transfer_edges` → `evidence_refs` → `plan_ref` 顺序不动，旧+新同时违规仍先报旧指针（新测试逐项断言）。门形态：7 个对象门（缺省/null/任意对象合法）、2 个字符串门（`standard`/`status`，缺省/null/任意字符串合法）、`prereg_id` 经 `field_non_empty_string`（schema `minLength: 1`，不做 `\S` 收紧，纯空白合法、空串 typed）、`caveats` 字符串数组逐项校验（items 无 minLength，空串条目合法，pointer `/caveats/{index}`）。内容一律不读、不进 finding/cap/digest，不新增 helper、不改 `Claim`/`normalize_claim`/`caveats()`/`CheckReport`。

**刻意放宽的边界（相对草案 schema）。** `standard`/`status` 的 enum、default 与生命周期语义（`revoked`、draft-posture）整体 `pending_owner_signature`，只做 JSON 类型门，空串与非 enum 串保持合法；`contamination` 只做顶层对象门（`plan_ref` 先例），四个 required 键、status enum、probes 结构与 `provenance_digest` 不强制，`contamination: {}` 保持合法；`horizon.g_min`（R1-10 未签）与 `generations` 的 minimum、`scope.expires_at` deprecated alias、五个 M2 对象的内部键类型与闭合一律不读；`evidence_grade` 无 properties 声明，任意对象合法且绝不读作 grade/evidence 来源。同名被消费字段（`defeaters[].status`、`anchor.non_inferiority.prereg.prereg_id`、`change.approval_grant.scope`、报告 `status`/`caveats`）不触碰；根未知键与 canonical_claim-only 字段仍静默忽略（R1-13/R1-17 归 owner，v0/system digest pin 依赖此忽略）。第三批 note 备选第 5 条曾把 `contamination` 整体延期；本批顶层-only 门与 `plan_ref` 机械同构、不触未签语义，故纳入，若 owner 把延期读作覆盖顶层门则单独移除该门（见 note 备选）。2026-12-19 owner 已裁定保留顶层门，归属张力闭合；N2 语义仍归 owner。

### 15.2 测试、计数与基线（2026-12-19 实跑）

**测试。** `tests/res1_check.rs` 180→191（每字段一个 `<field>_shape_is_typed`：坏顶层类型/坏 items 的 pointer 与 message、合法形状含空对象/空数组/空串/任意内容的 valid+caps+findings+digest 与 base 全等、null 与缺省同 digest；特例合法面 `contamination: {}`、非 enum 串、纯空白 `prereg_id`、`caveats: [""]`；另含旧门优先级、新门声明序逐项推进、`evidence_grade` 对象不替代缺失 `/declared_grade`、报告 caveats 恒 10 条的断言）。`res1_schema` 29、`res1_golden` 8 函数/166 vector、`res1_anchor_manifest` 44、`res1_anchor_sim` 76、`res1_plan` 68、lib 57 不变；package 902→913、workspace 1,063→1,074。`cargo test -p orsi-eval-demo --offline --test res1_check --test res1_schema --test res1_golden` 与 `cargo test --workspace --offline` 均 exit 0；`cargo fmt --all --check` exit 0；package `cargo clippy --all-targets --offline -- -D warnings` exit 0（cargo/rustc 1.100.0）。既有断言零破坏：`res1_schema` 的扩展 fixture（standard/status/population/contamination/caveats 合法形状）、`nested_evidence_grade_without_top_level_grade_is_rejected` 与 pending 字段中立测试全部原样通过，成为新门的回归守卫。

**CLI 与四个硬 pin。** 变异探针在 `/tmp/orsi-root-gate-recon`（`probe.py` + 40 个 claim，只写 /tmp）。改码前用既有二进制复现全部 pin，改码后用重建二进制逐项复验：`claim()` `0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8`、C2 fixture `92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`（exit 0、valid=true、C2、findings=[]、caveats=10、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`）、v0 与 system fixture `a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80`、四身份字段 `53327f12156ee913f9ff39e113b3b535b08dfc7486e1ceab830fce5ac2d2c24c`，全部逐字节不变。

**接受面变化（按批次记录）。** 11 字段注入 `=5` 从改前的 exit 0/valid/C2/digest 不变（fail-open 实锤）变为 exit 1、stdout 为空、stderr 带 `/<field>:` typed message；`caveats` 混入 `1`/`null`/`{}` 在 `/caveats/1` typed；`prereg_id=""` 从 valid 变为 `/prereg_id` non-empty typed。旧 ledger 中这类输入的 digest 不可复现。合法面保持：11 字段的合法形状（空对象、`contamination: {}` 缺 required、非 enum 串、空串 standard、纯空白 prereg_id、`caveats: [""]`、任意 evidence_grade 对象）与 null 注入全部 exit 0、valid/C2/findings=[]/caveats=10、digest `92a1891b…` 逐字节不变。无 anchor 报告的 13 键 shape 复验不变。

### 15.3 文档面、剩余项与覆盖限制

**文档面。** 模块文档「shape-checked only」段扩列 11 字段、放宽边界与固定门序；评测器 README 的 `--res1-check` 契约段、退出码段与测试清单同步本批（`res1_check` 191）；根 README 同步 workspace 1,074 与本批特性从句；checker note 追加 2026-12-19 根字段补全状态条并把快照链延至 191。`node .agents/tools/check-docs.mjs --strict` 125 篇/0 告警（含本节与新 note；改前基线 124 篇）。

**仍开放（归属不变）。** §10.2 四个代码 gap 的 cap 维度归 owner；日期序扩展、one-shot grant 语义、跨入口重复键 parity（§13 矩阵）、`supersedes` 自引用/digest 投影、根未知键闭合与 `x-orsi-*` 扩展（R1-13/R1-17）、N2/C3/sealed/budget/J-09 与 `horizon.g_min`（R1-10）均未动。`contamination` 自此只有顶层形状被校验，其 required/enum/probes/provenance_digest 语义仍归 owner N2 面；`standard`/`status` 的 enum/default/生命周期仍 `pending_owner_signature`，checker 接受面刻意宽于草案 enum。§13 的闭合对象计数（八个）不受本批影响：本批只加类型门，未新增未知键闭合。

**边界。** 结论只对当前工作树与重建后的 `target/debug/orsi-eval-demo` 成立；未引入 JSON Schema validator，未做模型调用、真实 sealed/M2x receipt、跨版本 digest canonicalization 或 owner 签署。`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。

## 16. 2026-12-19 跨入口重复键 parity 批次

**范围与结论。** 本节记录根字段形状门补全批次（§15）之后的跨入口重复键 parity 批次：把 `DuplicateKeyScanner` 及其辅助类型从 `src/res1_check.rs` 提取为共享模块 `src/json_dup_keys.rs`，并给其余读取本地 JSON 的 path/CLI 入口加 parse 前重复键拒绝。§13.1/§13.2 登记的「重复键保证只在 `--res1-check`，其余 value-based 入口 last-wins」缺口至此对全部 path/CLI 入口闭合（文档化例外除外）。决策与备选见 [跨入口重复键 parity note](../notes/implemented/architecture/2026-12-19-res1-dup-key-parity.md)。不改 schema、caveat（仍 10 条）、CLI 13 键 shape、grade 政策与 owner 未签面。§13 矩阵是审计时点快照，按本节读；本节只追加，不改 §0-§15。

### 16.1 实现与 hook 边界

**扫描器提取。** 新增 `src/json_dup_keys.rs`（`lib.rs` 按字母序在 `isolated_suite` 与 `ledger` 之间声明 `pub mod json_dup_keys;`）。逐字迁移 `DuplicateObjectKey`/`DuplicateKeyScan`/`MAX_SCAN_DEPTH=127`/`DuplicateKeyScanner` impl/`scan_duplicate_object_keys`/`escape_pointer_token`，类型与字段改 `pub`；新增 `pub fn duplicate_key_message(key)` 返回与原 `check_path` 内联 `format!` 逐字节相同的尾巴。`res1_check.rs` 删除迁移块、改 `use crate::json_dup_keys::{DuplicateKeyScan, duplicate_key_message, escape_pointer_token, scan_duplicate_object_keys}`（`escape_pointer_token` 仍供 `reject_unknown_keys` 用），`check_path` 结构不变（scan 缓存于 `from_slice` 前、serde Parse 优先、解析成功后才报重复），内联 `format!` 改调 `duplicate_key_message`（字符串逐字节相同）；`PointerError`/`pointer_tokens`/`resolve_pointer`/`unescape_pointer_token` 留在 `res1_check`（defeater target_ref 解析，非 scanner）。两个 scanner 单元测试随模块迁移，另加 `duplicate_key_message_is_the_shared_error_tail` 钉住 message 尾巴。`--res1-check` 的 report bytes/digest/stderr/exit code 提取前后逐字节不变（191 项与四个硬 pin 复验）。

**各入口 hook（4 行 check_path 模式：scan → parse → 报缓存重复）。** `res1_plan::plan_path`（`PlanError::InvalidRequest`）、`res1_anchor_manifest::manifest_path`（`ManifestError::InvalidFrame`）、`res1_anchor_sim::sim_path`（`SimError::InvalidRequest`）经各自既有 `invalid()`；`claim_audit::audit_path` 新增 `AuditError::InvalidReport{path,message}`（镜像 `StatsError::InvalidReport`，Display `{path}: invalid report: {message}`，`with_path` 的 `other => other` 透传、构造时带真实 path）；`stats::stats_path` 复用既有 `StatsError::InvalidReport`；`ledger::read_records` 逐行新增 `LedgerError::DuplicateKeyLine{line,pointer,key}`（Display `line {line}: {pointer}: {message}`），一个 hook 覆盖 `--history` 与 `--compare`（后者经 `CompareError::Ledger` exit 1）；`dataset_catalog::Catalog::from_json_str` 新增 `CatalogError::DuplicateKey{pointer,key}`（覆盖 bundled/override/测试注入）；`tool_suite::parse_lines` 逐行复用既有 `BadJsonLine`（覆盖 questions/answers/predictions、四 category 与 `--run-all` tool 成员）。各入口 message 形如 `{pointer}: {duplicate_key_message(key)}`（ledger 前置行号），serde 语法/数字/深度错误仍优先。

**ledger 顺序决策（已 pin）。** 重复键检查在该行 `from_slice` 成功后、`schema_version` 检查之前（镜像 check_path 的 duplicates-before-semantics）：旧版本行带重复键报 `DuplicateKeyLine` 而非 `UnsupportedSchema`；`TrailingIncompleteLine` 与 serde 语法错误仍优先。`ledger_duplicate_key_is_reported_before_schema_version` 与 `ledger_trailing_incomplete_line_wins_over_duplicate` 钉住该顺序。

**catalog/tool_suite 的两种 message 形态（拒绝面 parity，非 message parity）。** serde 仍拒绝重复**已知**字段并保持 `duplicate field` message（无 pointer）；扫描器补拒 serde 会跳过的重复**未知**键（带 pointer）。两类都 exit 1。tool_suite 复用 `BadJsonLine`，重复键错误共享 `invalid JSONL` 前缀，测试断言 pointer 子串而非仅前缀。

**文档化例外（保持原口径）。** `--verify-datasets` 的 `MANIFEST.json`：`manifest_warnings` 在 serde 解析成功后检查缓存 scan，重复未知键返回同前缀 `manifest_warning: cannot parse MANIFEST.json: {pointer}: {message}`（此前静默忽略），重复已知字段保持 serde `duplicate field` warning 文本不变；exit 0、byte-derived status 不变。`previous_fetched_at` 在 `from_str().ok()?` 后对重复键返回 `None`（与解析失败同回退）。`orsi-adapter-fixture` JSON-RPC 不动（协议 parse error 回 `-32700` 继续循环，重复 id last-wins 回显是协议行为）。value-based `*_value` 入口（check_value/plan_value/manifest_value/sim_value/audit_value/stats_value）不提供保证，模块文档已声明 path/CLI-only。

### 16.2 测试、计数与基线（2026-12-19 实跑）

**测试增量（按文件）。** lib 57→58（2 个 scanner 测试从 res1_check 迁至 json_dup_keys，净 0；+1 message pin）；`tests/res1_plan.rs` 68→70、`tests/res1_anchor_manifest.rs` 44→46、`tests/res1_anchor_sim.rs` 76→78、`tests/claim_audit.rs` 69→71、`tests/stats.rs` 44→46（各 +2：`duplicate_object_keys_are_typed` + `duplicate_key_scan_does_not_preempt_serde_errors`）；`tests/ledger.rs` 27→32（+5：行号+pointer、顺序 pin、trailing 优先、serde 优先、clean round-trip）；`tests/dataset_catalog.rs` 64→69（+5：from_json_str 未知/已知键、CLI override、MANIFEST 未知键降级、MANIFEST 已知键 warning 不变、fetch 重置 fetched_at）；`tests/tool_call.rs` 95→97（+2：load_predictions 未知/嵌套/已知键、CLI questions/answers/predictions）。`tests/res1_check.rs` 191 不变（提取零破坏）。每入口测试覆盖 root 已知键、嵌套对象键、数组内对象键、转义拼写、未知键 `/`/`~` 的 RFC 6901 pointer、serde 优先（尾随逗号/`1e999`/BOM/200 层嵌套）与合法输入 digest/输出不变。

**计数。** package 913→936（+23），workspace 1,074→1,097（+23）；`cargo test -p orsi-eval-demo --offline` 与 `cargo test --workspace --offline` 均 exit 0，`cargo fmt --all --check` exit 0（cargo/rustc 1.100.0）。`res1_schema` 29、`res1_golden` 8 函数/166 vector 不变。

**四个硬 pin 复验。** `claim()` `0cf90557ad4d60fb2f82328b35773315a46214821f6db7ba9b739a859c01b0a8`、C2 fixture `92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`（CLI exit 0、valid=true、effective_grade=C2、findings=[]、caveats=10、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`）、v0/system `a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80`、四身份字段 `53327f12156ee913f9ff39e113b3b535b08dfc7486e1ceab830fce5ac2d2c24c`，全部逐字节不变；`--res1-check` 13 键 shape 与 10 条 caveats 不变。

**接受面变化（按批次记录，全部 probe/audit 核实）。** 重复键注入从改前 exit 0 last-wins 变为 exit 1 typed error、stdout 空、stderr 带 pointer：`--res1-plan` 的 `anchor_n` 29→5（原把 `max_claim_grade` C2→C1）、`--res1-anchor-manifest` 的 `frame_id`/`tasks[].task_id`（原改 digest+选集）、`--res1-anchor-sim` 的 `seed`/`models[].id`（原改 request_digest）、`--audit-report` 的 `claim_grade`（双向 verdict flip）、`--stats` 的 `candidate_id`/`results[].passed`、`--history`/`--compare` 任意行重复键（旧 ledger 含重复键行变为不可读）、catalog override 重复未知键（原静默忽略）、`--predictions`/`--bfcl-data` 根层与嵌套 `arguments` 重复未知键（原 nested base 6→7 把 grade C1→C0）。MANIFEST 未知键重复：exit 不变（仍 0），+1 `manifest_warning`（此前静默）。无重复键输入：任何 digest/报告 shape/退出码零变化。

### 16.3 文档面、剩余项与覆盖限制

**文档面。** 新增 `src/json_dup_keys.rs` 模块文档（共享保证、path/CLI-only、MANIFEST/adapter 例外）；plan/manifest/sim/audit/stats/ledger/catalog/tool_suite 模块文档补重复键策略句；评测器 README 新增「重复 JSON 对象键：跨入口 parse 层保证」节（各入口 typed error 形态、例外、value-based 不保证、四 pin 不变），`--res1-check` 段加跨入口指针，`--verify-datasets`/catalog override 段补降级/拒绝口径，测试清单同步各文件增量与 lib 58；根 README 同步 workspace 1,097 与跨入口保证从句。`node .agents/tools/check-docs.mjs --strict` 通过（含本节与新 note）。

**仍开放（归属不变）。** §10.2 四个代码 gap 的 cap 维度归 owner；日期序扩展、one-shot grant 语义、`supersedes` 自引用/digest 投影、根未知键闭合与 `x-orsi-*` 扩展（R1-13/R1-17）、N2/C3/sealed/budget/J-09 与 `horizon.g_min`（R1-10）均未动。`MAX_SCAN_DEPTH=127` 与 serde 默认 remaining-depth 128 耦合（§12.3 已登记）：serde 升级改该默认会经 `Unscannable` 静默少报，提取后常量集中在单一模块。含反引号/换行/NUL 的 key 使 message 边界歧义（pointer 仍正确），本批不新增 escaping 政策，共享 `duplicate_key_message` 保持措辞统一。

**边界。** 结论只对当前工作树与重建后的 `target/debug/orsi-eval-demo` 成立；变异探针在 `/tmp/orsi-dup-parity`；未引入 JSON Schema validator，未做模型调用、真实 sealed/M2x receipt、跨版本 digest canonicalization 或 owner 签署。`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。

## 17. 2026-12-19 彻底实施批次收尾：对抗验证、生命周期处置与计数单点

**范围与结论。** 本节是两个彻底实施批次（§15 根字段形状门补全、§16 跨入口重复键 parity）的收尾：记录两路独立对抗验证的结论、合并树的实测计数（单点）、生命周期处置结果与覆盖限制。本节只追加，不改 §0-§16；收尾任务规格原要求追加「§15」，但 §15/§16 已被两个实施批次占用（parity 实施报告已登记该冲突），故收尾记于本节。两篇 implemented 决策笔记已随实施批次落盘，收尾只补互链与机械加固 note 链接，不重写决策。

### 17.1 对抗验证结论（两路独立只读验证）

**形状门验证（254 探针，pass-with-notes）。** `/tmp/orsi-verify-shapes` 用重建的 `target/debug/orsi-eval-demo` 跑 254 次只读变异探针，全部通过、零实现缺陷：11 个 present-only 门按 schema 声明序固定，错类型 typed error（exit 1、stdout 空、pointer/message 与既有门对齐），null 与缺省同 digest，合法面（空对象/空数组/空串、`contamination: {}` 缺 required、非 enum 串、`caveats: [""]`、任意 `evidence_grade` 对象）caps/findings/digest 逐字节稳定，四个硬 pin 不变，旧门优先级与新门声明序确定性成立，重复键扫描正交（pre-parse 先赢、任意深度含门内对象），同名被消费嵌套字段不受影响，schema parity 无过度拒绝（每个被拒形状都违反声明的 type/items/minLength）。三条 note 均为治理/记账项而非代码缺陷：(1) 实施报告计数（package 913/workspace 1,074）是 root-gate 批次时点快照，合并树为 936/1,097（§17.2）；(2) contamination 批次归属张力（§15.1，owner 知悉项）；(3) 「大数不改 digest」边界对 JSON 可解析数成立——`10**400` 在任何字段（含未知根键）都被 serde 拒绝，是字段无关的既有 parse 限制，不是门回归。

**parity + 回归验证（118 探针，pass）。** `/tmp/orsi-verify-parity` 的 118 条独立探针断言全部通过、零实现缺陷：扫描器提取是逐字迁移（233 行代码，仅归一 pub 可见性后 0 diff），`duplicate_key_message` 尾巴与旧内联 `format!` 逐字节相同，res1_check 191 项与四个硬 pin 不变；深度扫描（120-132 层嵌套容器）确认 `MAX_SCAN_DEPTH=127` 与 serde 接受限精确对齐——serde 接受至 127 层容器、扫描器扫至 127 层，任何 serde 可接受深度都没有静默 last-wins 缺口，128 层由 serde 递归错误先赢；含反引号/换行/NUL/斜杠/波浪号的 key 仍被拒绝且 RFC 6901 pointer 正确（message 边界歧义是已披露的措辞问题，不是正确性缺陷）；audit「双向 verdict flip 闭合」属实——重复键检查先于 `audit_value`，含重复键的报告从不进入 verdict 计算（clean 与 violation 两个方向的基线都实测确认）。初始 7 个探针失败全部是探针自身伪影（MANIFEST fixture 路径不匹配、把可选 anchor 键计入 13 键基线、数嵌套深度时漏掉外层 request 对象），修正后全绿。

### 17.2 合并树实测计数（单点，2026-12-19 收尾复跑）

**全量回归。** `cargo test --workspace --offline` exit 0：workspace 1,097 项 = package orsi-eval-demo 936 + 其余 crate 161（orsi-core 136、orsi-cli 21、orsi-adapter-fixture 4）。逐二进制：lib 58、res1_check 191、res1_plan 70、res1_anchor_manifest 46、res1_anchor_sim 78、claim_audit 71、stats 46、ledger 32、dataset_catalog 69、tool_call 97、res1_schema 29、res1_golden 8 个测试函数/166 条 vector、demo 58、compare 38、report 13、provenance 6、bfcl_fetch 21、run_all_tool 5。

**批次增量与快照口径。** root-gate 批次 package 902→913、workspace 1,063→1,074（§15.2）；parity 批次 package 913→936、workspace 1,074→1,097（§16.2）。§14.2 的「902/1,063」与 root-gate 实施报告的「913/1,074」都是批次时点快照；合并树以本节为准。其他文档的既有计数句已就地更新（根 README 1,097、评测器 README res1_check 191/lib 58/manifest 46/sim 78），新增计数只在本节与 §15.2/§16.2 单点记录。

**工具链与门禁。** cargo/rustc 1.100.0；`cargo fmt --all --check` exit 0；`cargo clippy -p orsi-eval-demo --all-targets --offline -- -D warnings` exit 0（仅既有的 workspace `rust-version` manifest 警告，与本批无关）；`node .agents/tools/check-docs.mjs --strict` 126 篇/0 告警、`--health` exit 0；`git diff --check` 干净；schema 文件 `res1-claim-1.schema.json` diff 0 行。四个硬 pin 中 C2 fixture `92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`（exit 0、valid=true、C2、findings=[]、caveats=10、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`）与 v0 fixture `a1e0a3fc8fb3b6637bbb11e72ab5181c515542bc3dba4ce546dabe08b0fa9e80`（13 键 shape、无 anchor 段）由收尾侧 CLI 直接复验；`claim()` `0cf90557…` 与四身份字段 `53327f12…` 由测试钉住并随 1,097 项通过，验证侧另有 CLI 复验。13 键指无 anchor 的基线 shape，带 anchor 对象时另加可选 `anchor` 键（C2 fixture 为 14 键）。

### 17.3 生命周期处置（0 翻态）

**审查范围与结论。** 只读治理审查覆盖 13 篇（12 篇 plan + 1 篇 proposed note），全部 no-action、0 翻态：draft/active/proposed 状态均由文档自述、代码事实与链接图三方证实。收尾抽查复验：`orsi-core/src/schema.rs` 仍 `SCHEMA_VERSION=1`、workspace 4 成员无 orsi-runtime（M1/M2/M3 规格未实施，draft 成立）；全树仅 2 篇 superseded（2026-10-31-orsi-proposal→charter active、2026-10-31-orsi-architecture→architecture-v1 draft，链终点均合法），`--strict` 组 3 0 告警，无现行 plan 指向 superseded。

**owner 签署面不变。** m1-adr-package 五份 ADR 全待签（文档自带「全签后才改 active」规则）；RES-0 仍是唯一评测标准 draft，res0-v0.1-decisions 五项全未签，res1-design R1-1..R1-17 全未签——已落地的只是 res1-claim-1 机械子集，valid=true/C2 是机械结论不是签署，不构成翻态依据；四篇模块 design（core/cli/adapter-fixture/charter）是已落地模块的 active 活规格；m2-foundation note 的 proposed 成立（决策已在规格层吸收，但无 implemented 笔记覆盖、ADR-M2-1 正式签署与实现验证未发生）。

**未来连带清单（仅在 owner 签署触发翻态时执行）。** RES-0 翻 superseded 时，现行 draft 中指向它的链接需同批改指取代者：res0-v0.1-decisions L8/L178 与 res1-design L15/L411/L575/L955/L988（行号为审查时点；审查原引 res0-v0.1-decisions「L205-209」不存在——该文件仅 183 行——已按实测链接位置修正）。m2-foundation note 翻 implemented 并移目录时，M2 规格 L94 的 `../notes/proposed/...` 链接需同批改到 implemented 路径。

**记账项（非翻态）。** charter 的 Updated 未在 9d8bc4d（2026-11-30）两行链接修订时递增，--health 因此把它计入超 30 天滞留，下次实质修订时补正；m1-readiness 的过期事实（「3 成员」「M0 代码 untracked」）属下次修订的内容刷新项；m2-foundation 的 Proposal「M2.0 正式签署」与 Status「等待签署」的表述张力留 owner 在 M2.0 澄清。

### 17.4 剩余 owner 项（归属不变）与覆盖限制

**仍开放。** §10.2 四个代码 gap 的 cap 维度归 owner；日期序扩展、one-shot grant 语义、`supersedes` 自引用/digest 投影、根未知键闭合与 `x-orsi-*` 扩展（R1-13/R1-17）、N2/C3/sealed/budget/contamination 语义、J-09 与 `horizon.g_min`（R1-10）均未动；`MAX_SCAN_DEPTH=127` 与 serde 默认 remaining-depth 128 的耦合（§12.3）与 message 边界 escaping 政策不变。治理项：contamination 批次归属张力已由 owner 2026-12-19 裁定保留顶层门而闭合（§15.1；N2 语义仍归 owner，移除路径仍自包含——一个 match 块加对应测试）、RES-0/R1 owner 签署、M2.0 ADR 签署。

**覆盖限制。** 结论只对当前工作树与 `target/debug/orsi-eval-demo` 成立；变异探针在 `/tmp/orsi-verify-shapes`、`/tmp/orsi-verify-parity`、`/tmp/orsi-root-gate-recon`、`/tmp/orsi-dup-parity`（只读验证不改仓内文件）；未引入 JSON Schema validator，未做模型调用、真实 sealed/M2x receipt、跨版本 digest canonicalization 或 owner 签署。`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。

**文档面。** 两篇 implemented note（根字段形状门补全、跨入口重复键 parity）随实施批次落盘，收尾补互链与机械加固 note 链接；checker note 已含两条 2026-12-19 状态条与 191 快照链；评测器 README 的 `--res1-check` 契约/退出码段、跨入口重复键节、各受影响入口的重复键策略声明与测试清单（含补上的 `tests/dataset_catalog.rs` 条目）同步；根 README 特性从句与 1,097 计数句同步。本节是合并树计数的单点。

## 18. 2026-12-19 机械收尾与 owner 决策提案包

**范围与结论。** 本节记录彻底实施批次收尾（§17）之后的机械收尾轮。owner 口径：只实施「设计/schema 已确定修法、不发明新政策」的纯机械项；真正需 owner 选择的（cap 维度、例外对、自引用拒绝形态、digest 投影、阈值、语义）只产出决策提案。本轮落地两项纯机械改动（serde 深度对齐回归 pin、m1-readiness 过期事实刷新），产出 [RES-1 owner 决策提案包](../plans/2026-12-19-res1-owner-decision-dossier.md)（41 项待签），完成独立验证与文档收尾；不实施任何 owner 政策。本节只追加，不改 §0-§17；§17.2 的「合并树以本节为准」是当时快照口径，收尾后合并树计数以本节为准。决策与备选见 [机械收尾 note](../notes/implemented/architecture/2026-12-19-res1-mechanical-closeout.md)。

### 18.1 机械项落地

**深度对齐回归 pin（纯测试）。** [json_dup_keys.rs](../../packages/orsi-eval-demo/src/json_dup_keys.rs) 的 `tests` 新增 `serde_default_depth_boundary_matches_max_scan_depth`，把 serde_json 1.0.154（Cargo.lock 实测版本）默认接受边界与 `MAX_SCAN_DEPTH=127` 双向钉住：127 层数组/对象/混合嵌套（63 数组 + 64 对象）parse 成功且 scan Clean，128 层 serde 报 Syntax 类「recursion limit exceeded」且 scan Unscannable；边界处（126 层数组 + 重复键对象，共 127 容器）parse 成功且 scan 报精确 RFC 6901 pointer（`/0`×126+`/a`），128 容器 serde 递归错误先赢，无静默 last-wins 缺口。所有文档从 `MAX_SCAN_DEPTH` 常量构造、不写死深度：serde 升级改默认或单边改常量都会红。这是提案包 SCANNER-BOUNDARY 选项 (a)（实施前置条件无、纯测试），给 §12.3 登记的耦合风险一个仓内机械守卫；不改接受面/digest/shape/caveats。

**m1-readiness 过期事实刷新（纯文档）。** [M1 实施就绪报告](../plans/2026-11-06-m1-implementation-readiness.md) 就地更正：M0 代码自 60c7b23（2026-11-08）起 tracked（`git ls-files packages` 92 文件、`git tag` 为空，本轮复核）、workspace 4 成员、R0 行现状/T0/S1/R-01/§10.3/§12 措辞同步，Updated 2026-11-06→2026-12-19。门禁保持开放：T0/S1 不标完成，tag/run-manifest/golden 仍缺，R-01 仍 high，「T0 未完成前不能把 golden/迁移/性能结论当可复现证据」保留；M0 内部事实（14 模块、161 分母、依赖清单与 Cargo.lock 排除项）不动。

### 18.2 合并树实测计数（单点，2026-12-19 机械收尾复跑）

**全量回归。** `cargo test --workspace --offline` exit 0：workspace 1,098 项 = package orsi-eval-demo 937 + 其余 crate 161（orsi-core 136、orsi-cli 21、orsi-adapter-fixture 4）。相对 §17.2 基线（workspace 1,097 / package 936 / lib 58）唯一增量是 lib 58→59（+1 即 18.1 深度对齐测试，回归日志确认 `serde_default_depth_boundary_matches_max_scan_depth ... ok`）；其余逐文件计数与 §17.2 一致（res1_check 191、res1_schema 29、res1_golden 8 函数/166 vector、res1_plan 70、manifest 46、sim 78、claim_audit 71、stats 46、ledger 32、dataset_catalog 69、tool_call 97、demo 58、compare 38、report 13、provenance 6、bfcl_fetch 21、run_all_tool 5）。复跑日志在 `/tmp/orsi-closeout-regression.log`。

**工具链与门禁。** cargo/rustc 1.100.0；`cargo fmt --all --check` exit 0；`cargo clippy -p orsi-eval-demo --all-targets --offline -- -D warnings` exit 0（仅既有 workspace `rust-version` manifest 警告，与本批无关）；`node .agents/tools/check-docs.mjs --strict` 128 篇/0 告警（基线 127 + 机械收尾 note 1）、`--health` exit 0；`git diff --check` 干净；schema 文件 diff 0 行。四个硬 pin 逐字节不变，由测试钉住并随 1,098 项通过（断言单点：tests/res1_check.rs `legacy_pins_unchanged` :5296 覆盖 claim()/v0+system/身份三组，tests/res1_schema.rs `c2_anchor_fixture_matches_active_root_and_checker` :1914/:2072 覆盖 C2 fixture pin 捆绑）；验证侧另有 CLI 逐字节复验（§18.3）。13 键 shape 与 10 条 caveats 不变。

**文档面。** 新增机械收尾 note 与本节；评测器 README 测试清单补 lib 深度对齐测试句（lib 58→59）、跨入口重复键节补耦合 pin 句、标准节补提案包指针；根 README workspace 总数句就地更新（1098）并补提案包条目；checker note 追加 2026-12-19 机械收尾状态条（res1_check 191 快照链不变）。提案包两处精度同步：pin 单点指针补 tests/res1_schema.rs 的 C2 bundle 断言位置（§18.3 minor 修复），§4 候选 2 与 SCANNER-BOUNDARY 选项 (a) 标已落地（提案包撰写与机械实施并行，原文「本轮未实施」对候选 2 已过期）。新增计数只在本节单点记录。

### 18.3 owner 决策提案包与独立验证结论

**提案包。** [RES-1 owner 决策提案包](../plans/2026-12-19-res1-owner-decision-dossier.md)（plan/draft）：41 项待 owner 裁定 = §2 标准级 R1-1..R1-17 共 17 项 + §3 代码级 24 项（含 §10.2 四个代码 gap CG-1..CG-4，gap 与决策按同一项计不重复计数）；每项含实施影响、pin 风险、依赖与保守推荐、签署位（签/退/改）。breaksDigestPin=true 共 6 项（R1-13/R1-15/R1-17/ROOT-1/VBUDGET/CANONVER），三个实测陷阱（根闭合/canonical 根切换、verification_budget 缺失惩罚、canon 版本落点）与 DATE-2 次级陷阱见提案包 §1。§17.4 所列剩余 owner 项全部转入提案包 §2/§3 待签；warning-only 披露与 `\S` 收紧在提案包 §4 列为候选，待 owner 确认，本轮未实施。提案包不是签署、不是现行规则；签署前 checker 只跑已落地机械子集，`valid=true`/C2 仍是机械结论。

**独立验证（pass-with-notes，43 探针）。** `/tmp/orsi-verify-closeout` 的 43 条独立只读 CLI 探针全部通过：深度边界 CLI 级对齐（根对象占 serde 128 预算中的 1 层，126 层嵌套 parse + digest 不变、127 层 serde 递归错误；127 总容器重复键报精确 pointer、128 serde 先赢）、反引号/换行/NUL/斜杠/波浪号重复键拒绝且合法单现保持 digest `92a1891b…`、22 条政策中立探针确认 CG-1..CG-4/N2/VBUDGET/CONTAM/REVOKED/ROOT-1/J09/GMIN/DATE-1/DATE-2/GRANT-1/SUPERSEDES/WHITESPACE 保持 fail-open/未签原状。全量回归 1,098 通过、四 pin CLI 逐字节复验（C2 fixture exit 0/valid/C2/findings=[]/caveats=10/caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`）、fmt/clippy/check-docs 干净。初始 2 个探针失败均为探针侧伪影（脚本签名 bug；`splits[].split_id` 自 2026-11-16 批次已非空白门，提案包 WHITESPACE 清单正确排除它），修正后全绿。

**验证记账项（非缺陷）。** (1) minor：提案包 §0/§6 pin 单点指针原只指 `legacy_pins_unchanged`（3/4 pin），漏 tests/res1_schema.rs 的 C2 bundle 断言——本轮已修（§18.2 文档面）。(2) 提案包引用的 §17.2 计数相对收尾后树过期——已知同步项，由本节承接。(3) C3-SEALED 决策数据行号（res1_plan.rs:1148/:1600-1614）是 2026-11-16 二轮快照，当前位置 :1184-1186/:1650，实质准确、决策数据已标转引、提案包正文用符号名。(4) GATEMAIN/CONTAM 标 breaksDigestPin=false 在提案包「自然实现」口径下成立，但强制缺失→insufficient/缺省→unknown 路径会破 C2 pin，提案包 prose 已标明，owner 须读 pin 风险文本而非只看布尔。

### 18.4 新登记 owner 项与覆盖限制

**新发现（本轮机械摸底，code-confirmed）：orsi-core AdapterManifest 重复键 last-wins。** [adapter.rs](../../packages/orsi-core/src/adapter.rs) 的 `AdapterManifest::load`（:66-70）对本地 manifest 文件 `fs::read_to_string` 后裸 `serde_json::from_str`，无重复键扫描；运行时被 `orsi-cli adapter list`（cli.rs `collect_adapters` :612）与 `adapter check`（经 core `conformance` :459-460）使用，重复 manifest 键静默 last-wins。该读取者不在 §13.1 入口矩阵（矩阵只覆盖 eval-demo 入口 + adapter-fixture JSON-RPC），也未登记于 RES-1 加固 lineage。共享扫描器在 orsi-eval-demo（core 不依赖它；eval-demo→core 依赖会把 rusqlite 拉进独立 demo crate），hook 它须 owner 裁决扫描器 crate 落点（移入 core/复制/新建共享 crate）、文档化保证范围扩到另一 crate 的 CLI 面、typed-error/message 形态（`OrsiError::InvalidManifest` 还是新变体）——跨 crate 架构+范围+措辞政策，本轮不实施；不在提案包 41 项（RES-1 范围）内，登记于此待 owner 裁定或后续提案包修订。adapter stdout JSON-RPC 通道与 isolated_suite `parse_worker_output` 属进程通道（类比已文档化的 fixture 例外），是另一范围问题，非本地文件读取者。

**治理项（归属不变）。** m2-foundation note 的 Proposal/Status 张力仍留 owner 在 M2.0 澄清（§17.3，不能机械翻 implemented：无签署/验证）；RES-0/R1 owner 签署、M2.0 ADR 签署不变。

**覆盖限制。** 结论只对当前工作树与重建后的 `target/debug/orsi-eval-demo` 成立；验证探针在 `/tmp/orsi-verify-closeout`、收尾复跑日志在 `/tmp/orsi-closeout-regression.log`（只读验证不改仓内文件）；未引入 JSON Schema validator，未做模型调用、真实 sealed/M2x receipt、跨版本 digest canonicalization 或 owner 签署。提案包 41 项全部未签，本文不代签；`valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署。

## 相关

- [RES-1 变异审计](2026-11-16-res1-mutation-audit.md)
- [RES-1 第二轮遗漏审计](2026-11-16-res1-omission-audit-second-pass.md)
- [RES-1 机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md)
- [RES-1 schema 闭合第三批 note](../notes/implemented/architecture/2026-12-19-res1-schema-closure-shape-gates.md)
- [RES-1 根字段形状门补全 note](../notes/implemented/architecture/2026-12-19-res1-root-gate-completion.md)
- [RES-1 跨入口重复键 parity note](../notes/implemented/architecture/2026-12-19-res1-dup-key-parity.md)
- [RES-1 机械收尾 note](../notes/implemented/architecture/2026-12-19-res1-mechanical-closeout.md)
- [RES-1 owner 决策提案包](../plans/2026-12-19-res1-owner-decision-dossier.md)
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 claim envelope 检查器](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [M1 实施就绪报告](../plans/2026-11-06-m1-implementation-readiness.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
- [C2 anchor fixture](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json)