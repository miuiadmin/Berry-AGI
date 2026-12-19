# RES-1 遗漏审计（第二轮）：覆盖加固后的残余缺口、owner 边界与仓库卫生

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：本报告综合三路只读 findings，复核 2026-11-16 覆盖加固批次的 C2 fixture、组合测试、caveat、计数、文档与仓库面，列出已闭合项、仍需 owner 裁决的边界、可直接实现的下一批、提交前卫生清单与最危险的误读；它增补第一轮遗漏审计，并纠正第一轮把部分设计已有规则误归 owner 的表述。

## 0. 范围、方法与边界

**审计对象。** 当前未提交的 RES-1 覆盖加固工作树：`git status` 的 14 个已改路径为 2 份实现笔记（checker 与 anchor manifest）、设计草案、4 份 research、根 README、评测器 README、`res1_check.rs` 与 4 个 tests，另有覆盖加固后的未跟踪文件（[覆盖加固](2026-11-16-res1-coverage-hardening.md)、[fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)、[身份字段校验](2026-11-16-res1-identity-validation.md)、[第一轮遗漏审计](2026-11-16-res1-omission-audit.md)、`.agents/tools/res1-omission-second-pass-workflow.js`、C2 fixture `packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json`）；本报告是第 5 份未跟踪 research 稿。

**方法。** 三路并行 findings 分别覆盖最新批次回归、owner/design 边界与仓库/文档卫生；综合阶段重开 checker、四个测试文件、schema、设计、五份 2026-11-16 研究稿与两份 README，核对行号与逐字引用；用当前 `target/debug/orsi-eval-demo --res1-check --json` 在 `/tmp` 构造 12 份 claim 复核 C2 fixture、非 anchor provenance、C4、`anchor:null` 与 anchor 回归删除后的输出；用 `rg` 静态计数 `#[test]`，并用 `~/.cargo/bin/cargo test ... --list` 核对 157/29/8/44/877/1,038；跑 `cargo fmt --all --check`、`cargo test --workspace --offline` 与 `node .agents/tools/check-docs.mjs --strict`。

**计数基线（审计时，机械加固前）。** 工作树实测：`tests/res1_check.rs` 157 项、`tests/res1_schema.rs` 29 项、`tests/res1_golden.rs` 8 个测试函数/166 条 vector（17 negative、12 boundary、15 positive、24 profile、74 re-grade、17 S2 anchor、7 judge）、`tests/res1_anchor_manifest.rs` 44 项；包内 `cargo test -p orsi-eval-demo --offline -- --list` 877 项，workspace 1,038 项（877 + orsi-core 136 + orsi-cli 21 + orsi-adapter-fixture 4）；默认文档面 120 篇/0 告警（含本报告；不含本报告时为 119 篇，见 §4.4）。机械加固后为 `res1_check` 163、`res1_schema` 29、包内 883、workspace 1,044（见 [机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md)）。

**边界。** 本报告只读并只新增本文件，不改代码与现有文档；不做 owner 签署，不认证任何证据真实；`valid=true` 与 `effective_grade=C2` 仍只表示机械规则没有 error finding 且未被更严 cap 降级。CLI 探测使用当前工作树的调试二进制，结论只对当前 tree 成立；未做外部 anchor 池、许可以及独立审计核查。

**与第一轮的关系。** [第一轮遗漏审计](2026-11-16-res1-omission-audit.md) 仍是 fail-closed 批次的完整记录；本报告不复制其规则矩阵，只处理覆盖加固后的残余面，并明确纠正三点：规则 1 的 C1 是设计 §3.3/§3.4 已有结论（owner 只在改判或要求 NOT_RUN receipt 时介入）；规则 2 的非 anchor provenance 不能仅按设计正文判为可自由实现（设计执行状态把它与 sealed 一起留待 R1-8 与 owner 签署）；C3 sealed 的负向结论虽是设计明文，但读取 `sealed_enforcement` 与 access log 同样被设计执行状态留给 R1-8，不是本轮可直接落地的实现缺口。

## 1. 执行摘要

**已闭合。** C2 anchor fixture 机械有效：`--res1-check` 返回 exit 0、`valid=true`、`effective_grade=C2`、`findings=[]`、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`、`anchor.status=ok`/`anchor.caps=[]`、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、`caveats.len()==10`，fixture 自洽性与报告 §1.2 的单行 JSON 逐字段一致；三条组合测试用 `cap_pairs`/`finding_triples` 断言完整 caps 与 findings 顺序，diagnostic 一条用 `report.caps.is_empty()` 与 `finding_triples`，四条均通过；主 caveat 已补 `anchor.not_modeled`/`anchor.provenance_missing`/`anchor.method`；计数 157/29/8/44/877/1,038/166 与编译 `--list` 全部吻合；身份字段校验的 N3 已由 typed error 关闭；设计 §10.2 已改为 `Version: 0.2`、§11.1 在第二轮时已含 22 篇（含本报告）并补入 claim schema 收口、judge authority 头块 `Updated` 已改 2026-11-16；`res1_anchor_manifest.rs` 的 helper 注释已明确其 round-trip claim 是 C1、不是 C2 fixture；`cargo fmt --all --check` 通过，`cargo test --workspace --offline` 在当前 tree 实跑通过 1,038 项。

**仍是 owner。** 规则 1 的 C1 本身已闭合，但「删除顶层 `anchor` 对象可把已测 REJECT 洗成 C1/valid」的规避语义要改判 UNSCORED/typed error 或要求显式 anchor NOT_RUN receipt，属 R1-3；阈值 5/10/29/59、T-03 的 `point≤margin<upper` 读法与 `G_min` 属 R1-3/R1-10；`verification_budget` 的单位、默认值、缺失→insufficient→UNSCORED 属 R1-15；VQ/VI verified receipt 与 no-write/no-read 边界属 R1-7 + M2x；C3 sealed 的 `sealed_enforcement`/access log/allowlist 读取属 R1-8 + M2x；`canonicalization_version` 的落点（报告字段、常量还是文档）、具体版本串与 digest domain 属 R1-13/R1-17；provenance presence 入 digest 与全量 `provenance_digest` 记录分别属 R1-13/R1-17 与 `pending_s2`；schema 条件必填、身份字段改 required、`calibration_id` 收紧与 d1 的 `one_shot`/`max_uses`/`expires_at` 条件属 owner schema 决定；唯一 C2 fixture 的 `evidence_level=production` 与 deprecated `role=anchor` alias 是否保留也需 owner 裁决。

**仍可实现。** N5 的 golden 精确断言、4 条 boundary/negative vector 缺 `anchor.not_modeled`、C4 与 `anchor:null` 的完整 caps/findings 断言是可做的测试加固；主 caveat 未点名 `anchor.underpowered`/`anchor.synthetic`/`anchor.upper_bound` 且把 split 级 `anchor.provenance_missing` 写成「inside the anchor object」，是可直接改的 caveat 文案；规则 1 规避行为的披露与一条回归 pin 不需改政策；`canonicalization_version` 只有在 owner 允许时才做占位/`unversioned` 常量与 caveat，不钉具体版本串、不声称跨版本可比；fixture 测试的合成属性注释、`claim_id` fixture 标记断言、manifest helper 的新 warning/cap 断言与 schema 的 `provenance_class` 注记都可做。

**最危险的误读。** 第一，唯一 C2 fixture 的 `evidence_level=production`、`valid=true`、`effective_grade=C2` 与硬 pin 会被读者当成生产 C2 证据或已签阈值；README:773、覆盖加固 §1.5 与 checker 的三条 caveat 有免责，但 fixture 文件与 `tests/res1_schema.rs:1936`/`:2025`–`:2029` 的 pin 旁没有本地注释，且 `claim_id` 虽含 `fixture` 却没有测试断言禁止把它当普通 claim 使用。第二，旧文档仍写「缺 anchor 只 warning、grade 不变」，读者会以为 C2/C3 缺 anchor 仍可保留 C2。第三，覆盖加固 §2.6/§4 把新增 lite vector 称为「精确双 cap 用例」，但 `ExpectCase` 只做存在性断言，读者会高估 golden 的闭合度。

**最危险的实际缺口。** 规则 2 目前只在 `is_anchor_split` 为真时检查 provenance（`res1_check.rs:2519` 的循环条件，实际检查在 `:2631`–`:2654`）。实测：C2 fixture 把 gate split 改为 `synthetic` 或删除 `provenance_class`，仍 `valid=true`、`effective_grade=C2`、`findings=[]`；把 transfer split 改为 `public_benchmark_proxy` 并声明 C3，仍 `valid=true`、`effective_grade=C3`。相对设计 §6.2「没有 provenance 的分数不能进入 C2+」与 §3.3 的公开 benchmark → C1 行，这是真实的证据通胀路径；但设计执行状态 `:652` 又把「gate/train 等非 anchor split 的 provenance」与 sealed 一起写明「留待 R1-8 与 owner 签署」，因此它是 owner 范围裁决，不是本轮可自行落地的实现项。

**结论。** 覆盖加固把「C2 正向路径、组合 cap、主 caveat 三维度、计数」这一层闭合了，但没有把「边界 fail-closed」闭合：非 anchor provenance 仍 fail-open，golden 仍存在性断言，C4/null 没有完整集合断言，主 caveat 仍有维度遗漏，多个 `Status: current` 文档仍写旧行为。当前工作树不能描述成「RES-1 机械检查已完整闭合」；下一批应先拿 owner 对 N2 范围的裁决，再并行做 N5、N1 披露、caveat 与文档卫生。

## 2. 最新批次回归

### 2.1 C2 anchor fixture

**位置与接线。** fixture 在 `packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json`，由 `tests/res1_schema.rs:33` 的 `include_str!` 引入；正向测试是 `c2_anchor_fixture_matches_active_root_and_checker`（`tests/res1_schema.rs:1906`–`:2041`），断言 13 个根键、schema 声明、`valid=true`、`effective_grade=C2`、`findings=[]`、完整 cap 集 `[profile:C3, verifier.vi_level:C2]`（`:2017`–`:2023`）、`anchor.status=ok`/`anchor.caps=[]`、`anchor.count=29` 等字段（`:2024`–`:2031`）、`caveats.len()==10`（`:2036`）与 digest `92a1891b…`（`:2037`–`:2040`）。

**机械自洽。** 实测输出与报告 §1.2 一致；`measured_n=29` 等于 `min_anchor_n=29`，`task_count=29=29+same_code_count(0)`，`point_estimate_pp=0`、`lower_bound_pp=0`、`upper_bound_pp=9.81` 满足 `0≤0≤9.81` 且 `9.81≤margin_pp=10`；`9.81` 是 exact 单侧 95% 零事件上界 `1-0.05^(1/29)=9.81446276772957%` 的两位小数舍入；`prereg.frozen_at=2026-09-01`、anchor `frozen_at=2026-10-01`、`measured_at=2026-11-16`、`expires_at=2027-05-16` 有序；gate 与 anchor 的 `task_set_digest` 不同，`disjoint_from` 对 gate-1 的 `task_overlap_count=0`；2026-11-17 补 gate `provenance_class=real_task` 后，报告 §1.2 的单行紧凑 JSON 与 fixture 逐字段相等。

**诚实边界。** fixture 是合成测试数据；`evidence_level=production` 只为避开 `mechanism_demo` 的 C1 cap，不能发布、采纳或引用为 C2 证据。这层 fixture 专属免责只写在 README:773 与覆盖加固 §1.5/§5；checker 的 caveats[0]/[2]/[9] 只是一般性免责（mechanical-only、非签署、阈值来自 claim），没有说明 fixture 是合成数据，也没有说明 `production` 只为避开 `mechanism_demo` 的 C1 cap。`tests/res1_schema.rs:1936` 与 `:2025`–`:2029` 只做字面 pin，测试头 `:1906` 没有本地注释解释 `production` 与 29/10/`point_or_upper_rejects` 是 claim 自报值；`:1932` 只 pin 了 `claim_id=res1-c2-anchor-fixture-001`，没有断言其含 `fixture` 的语义用于阻止误用。这属于残余误读风险，不是机械错误。

### 2.2 组合测试与 golden 断言强度

**四条组合测试。** `lite_declared_c2_caps_profile_and_anchor_not_modeled`（`tests/res1_check.rs:297`）、`anchor_missing_provenance_and_same_code_caps_both_c1`（`:3200`）、`anchor_exact_events_with_point_regression_rejects_and_caps_method`（`:2646`）、`diagnostic_exact_positive_events_invalidates_without_c_cap`（`:3070`）都断言 `effective_grade`、`anchor.status`/`anchor.caps`、CLI exit 与 JSON 字段，实测四条全绿；其中前三条用 `cap_pairs`（`:142`）与 `finding_triples`（`:155`）断言完整 caps 与 findings 顺序，diagnostic 一条用 `report.caps.is_empty()` 与 `finding_triples`。它们把「另一维仍存在」固定住了，是覆盖加固最实的增量。

**golden 仍是存在性断言。** `assert_case`（`tests/res1_golden.rs:173`–`:209`）只逐条断言列出的 `(dimension, cap)` 存在、`valid` 与 `effective_grade`，从不断言 `report.caps` 的完整集合或 finding 多重集。实测 `boundary_c2_missing_anchor`（`:693`，期望 caps 在 `:697`）实际输出 `[profile:C3, anchor.not_modeled:C1, splits.roles:C1]`；`boundary_gate_execution_role_anchor_ignored`（`:701`，期望在 `:705`）同样漏 `anchor.not_modeled`；`boundary_duplicate_digest_gate_anchor`（`:677`，期望在 `:681`）实际还含 `anchor.not_modeled`；`negative_split_overlap_and_anchor_feedback`（`:344`，期望在 `:348`）实际还含 `anchor.not_modeled`。由于 effective 已由其它 C1 cap 决定，删掉规则 1 这些 vector 仍会通过。

**报告措辞。** 覆盖加固 §2.6 明确写了「仍受 `ExpectCase` 局限：只断言列出的 cap 存在」，§4 也把 N5 列为未关闭；这层是诚实的。但 §4 又称新增 lite vector 是「一条精确双 cap 用例」，而该 vector 同样只做存在性断言，`精确` 一词与 `ExpectCase` 的能力不符，读者会把它当成完整集合断言。

**C4 与 null 的残余。** `c4_declaration_is_not_open`（`tests/res1_check.rs:254`）已断言 `!valid`、`E_C4_NOT_OPEN`、`cap("anchor.not_modeled")==None` 与 warning 含 `C4 stays closed`/`this cap is not applied`，比第一轮描述更完整；但它不断言完整 caps、findings 或 `effective_grade`。实测该 claim 输出 `caps=[profile:C4, verifier.vi_level:C2]`、findings 为 `E_C4_NOT_OPEN` + `W_ANCHOR_NOT_MODELED`、`effective_grade=C2`、`valid=false`；任何新增 cap 或 finding 不会失败。`anchor_null_matches_absent_but_empty_object_is_a_typed_error`（`:3137`）只断言 null 与 absent 同 digest、同 effective、`anchor.not_modeled` 存在，不断言完整 caps。实测两者 caps 均为 `[profile:C3, anchor.not_modeled:C1, verifier.vi_level:C2]`，findings 均为一条 `W_ANCHOR_NOT_MODELED@/anchor`，`report.anchor` 为 `None`（CLI JSON 省略该键）；`anchor:{}` 在 `/anchor/split_refs` 报 typed error。这些都可直接补精确断言。

**manifest helper。** `tests/res1_anchor_manifest.rs:114`–`:117` 的注释已明确 `anchor_claim()` 是 C1、不是 C2 evidence fixture，`provenance_class`/`exposure_status`/`evaluation_points` 被有意省略；但 round-trip 测试仍不 assert `W_ANCHOR_PROVENANCE_MISSING`/`anchor.provenance_missing` 及其他新 warning/cap，`effective_grade=C1` 的断言在 `:1152`。helper 补上 `real_task` 或规则 2 被移除时，测试仍会通过。

### 2.3 主 caveat 与 caveat 测试

**已实现维度核对。** 任务点名的 `anchor.regression`（`:2930`/`:2980`）、`anchor.freeze`（`:2593`）、`anchor.same_code`（`:2618`）、`anchor.exposure`（`:2725`）、`anchor.single_arm`（`:2900`）与 `anchor.overlap.*`（`:2760`、`:2792`、`:2801`–`:2805`、`:2849`–`:2853`）都有实现字面量，配套测试覆盖在 `tests/res1_check.rs` 与 S2 golden vector 中；`anchor.proxy`（`:2697`）也有实现。它们不是遗漏，主 caveat 也点名了这些维度。

**维度清单。** 主 caveat（`res1_check.rs:4424`）当前列出 `anchor.not_modeled`、`anchor.provenance_missing`、`anchor.method` 与 `anchor.freeze`/`same_code`/`exposure`/`single_arm`/`regression`/`proxy`/`overlap.*`；未点名 `anchor.underpowered`（实现于 `:2508`，anchor coverage 不足→C1）、`anchor.synthetic`（实现于 `:2673`，synthetic→C1/mechanism_only）、`anchor.upper_bound`（实现于 `:2957`，`point_only_rejects` 下 upper>margin→C1/direction_only）；主 caveat 末尾有 `the remaining anchor.* dimensions described by the anchor_checks_opt_in caveat, such as ...` 的 catch-all，`anchor_checks_opt_in` 又覆盖 coverage/provenance/non-inferiority，因此这是未枚举而非语义遗漏。这三个维度已实现并有测试/代码，主 caveat 作为「checker 实际应用的 dimensions」清单仍不完整。

**未实现侧。** C4 不在主 caveat 的未实现清单里：主 caveat 把 C4 单列为 closed，checker 读取 `declared_grade=C4` 后报 `E_C4_NOT_OPEN`，未建模的是 C4 前置条件。主 caveat 的未实现清单本身仍准确：`anchor thresholds outside the opt-in anchor object`、contamination、main-effect precision、horizon、safety gates、`verification_budget` 与独立 D2 recheck 都没有被 checker 读取或建模；这与 §3.1/§3.4 的 owner/deferred 分类一致，不需要改写。

**位置错误。** 主 caveat 写 `anchor.provenance_missing and anchor.method inside the opt-in anchor object`；`anchor.method` 来自 `anchor.non_inferiority`，确在对象内；但 `anchor.provenance_missing` 来自 `splits[].provenance_class` 的 presence（`:2631`–`:2654`，实测 path `/splits/1/provenance_class`），是 split 级检查，只是在 anchor 对象存在时才运行。`anchor_checks_opt_in` caveat（`:4430`）的 `Inside the anchor object an anchor split that omits provenance_class` 同样把 split 字段写成对象内字段。应改为「anchor coverage 级检查（underpowered）、split 级检查（freeze/same_code/provenance_missing/exposure/single_arm/overlap.*/synthetic）与 `non_inferiority` 级检查（method/regression/upper_bound）」，并补三个未点名维度；保持 `caveats.len()==10` 与 CLI 13 键 shape 不变。

**阈值与测试。** `anchor_thresholds_from_claim=true`（`:4432`）仍准确写明 `min_anchor_n`/`margin_pp`/`method`/`rule`/`regression_events` 是 claim 自报、不是 owner 默认。`lineage_caveats_are_appended_after_the_existing_ones`（`tests/res1_check.rs:2106`–`:2114`）只断言 `len()==10` 与 caveats[0]/[6]/[7]/[8]/[9] 的 prefix；caveats[5]（主 caveat）没有任何文本断言，删除 `anchor.provenance_missing`/`anchor.method` 或整段 anchor family 仍会全绿。

### 2.4 计数与全量测试

**静态与编译一致。** `tests/res1_check.rs` 157、`tests/res1_schema.rs` 29、`tests/res1_golden.rs` 8/166、`tests/res1_anchor_manifest.rs` 44；`cargo test -p orsi-eval-demo --offline -- --list` 877、`cargo test --workspace --offline -- --list` 1,038；无 ignored 测试与 doctest 干扰。golden 的 166 由 17/12/15/24/74/17/7 组成，negative/boundary/positive/S2/judge 各有 `cases.len()` 断言（`:476`、`:718`–`:722`、`:1027`、`:1870`、`:2125`），profile 由 `negatives==12`/`positives==12` 固定 24，re-grade 由 `transitions==49`/`==25` 固定 74。

**全量命令。** 当前 tree 的 `cargo fmt --all --check` 返回 0；`cargo test --workspace --offline` 实跑通过 1,038 项，工具链为 cargo 1.99.1 / rustc 1.99.1，与根 README:29 的声明一致。包 README:767/768/773/774 的 157/166/29 与 fixture 描述也与当前值一致。

**旧计数段落。** 第一轮遗漏审计 §4.2（`:159`）把 1,023/862/144 写成「未提交的 fail-closed 工作树（含本报告批次）」；全面复盘 `:180` 的「加固后 workspace 1,023、包内 862、`res1_check` 144」同样停在 fail-closed 之后、身份与覆盖加固之前。当前值已是 1,038/877/157（身份批次为 1,034/873/154/28），这两处需要补阶段标签或更新。第一轮 §10（`:278`）已把 §4.2:159 登记为「覆盖加固批次前快照」，但 §4.2 的正文仍以现在时写「未提交工作树」，对只读该节的读者仍会造成口径误判。

## 3. 剩余 P0/P1 分类

### 3.1 owner-blocked

| 项 | owner 决策 | 级别 | 依据与理由 | 当前动作 |
|---|---|---|---|---|
| N2 非 anchor split 的 provenance | R1-8 范围确认 + owner | P0 行为 | 设计正文 §6.2（`:609`）要求「没有 provenance 的分数不能进入 C2+」，§3.3（`:259`）给公开 benchmark → C1；但设计执行状态 `:652` 明确把 gate/train 等非 anchor provenance 与 sealed 一起「留待 R1-8 与 owner 签署」；`:652` 是本批新增的现行口径 | 先请 owner 确认执行状态是否覆盖正文；确认后按现成规格实现，未签前不自行加 cap |
| N1 缺 anchor 的语义与规避 | R1-3 | P0 行为 | 设计 §3.3 C1 行（`:233`）与 §3.4 固定表（`:283`）已把「anchor 未测/NOT_RUN」定为 C1；改判 UNSCORED/typed error，或要求 anchor NOT_RUN receipt 与 ledger/digest 绑定，才需 owner | 保持 C1；只做规避披露与回归 pin |
| 阈值 5/10/29/59、T-03、`G_min` | R1-3/R1-10 | P0 政策 | 设计 `:238` 写明 `point≤margin<upper` 读法未签，`:709` 写明 `G_min` 无默认值；checker 必须继续按 claim 自报值运行 | 不写默认，不因 `min_anchor_n=1` 拒绝 claim |
| `verification_budget` 缺失/超限 | R1-15 | P0 行为 | 设计 `:739` 明确单位、默认值与半径—预算映射待签；「缺失→insufficient→UNSCORED」会改变所有省略该对象的旧 C2+ claim | 保持 caveat「not modeled」；签后一次性实现 |
| VQ/VI verified receipt | R1-7 + M2x | P0 能力 | 设计 `:562`–`:569` 要求 C2 的 VI2a 配 VQ-G5/G6 verified 与独立 verifier receipt；当前 checker 只读自报 `vq_status`/`vi_level`/`same_source` | 文档继续声明 `valid=true` 不等于 verified |
| C3 sealed 的 `sealed_enforcement`/access log | R1-8 + M2x | P0 能力 | 设计 `:621` 写明 convention 永不支撑 C3、`:648` 写明无 access log 不能当 held-out 证明；但 `:652` 把读取本身留给 R1-8/owner；`--res1-plan` 在 `res1_plan.rs:1148` 发 warning，并在 `:1600`–`:1614` 把 `sealed_enforcement` 计入 `sealed_blocks_c3`/`max_claim_grade`（非 verified 封 C2，verified+transfer 才 C3）；`--res1-check` 仍不读取这些字段 | 不在 checker 读取字段；先定 `--res1-check` 是否承担 C3 gate |
| `canonicalization_version` 落点、版本串与 digest domain | R1-13/R1-17 | P1 身份 | 设计 `:779` 要求报告与 hash 输入都带 `canon_version`；落点（报告字段、常量还是文档）、具体版本串与是否进入 canonical 输入都是 owner 契约 | 仅 owner 允许时可加明确标注占位/`unversioned` 的常量与 caveat，不钉版本串、不声称跨版本可比；报告字段与 digest 变更等签 |
| provenance presence 入 digest、全量 `provenance_digest` | R1-13/R1-17 + `pending_s2` | P1 身份 | `normalize_splits` 省略显式 `real_task`（`res1_check.rs:4296`–`:4304`），缺省与显式同 digest 但 grade 可不同；设计 §6.2 要求逐任务记录 source/license/gold/test patch/date/transformation/pinned digest | 扩 cap 时只登记该分歧，不改 canonical |
| schema 条件必填与身份字段 required | owner schema | P1 契约 | schema 条件必填 `anchor`/`plan_ref`/`verification_budget`/`contamination` 未签；`verifier_id`/`calibration_id` 改 required、`calibration_id` 加 minLength、d1 的 `one_shot`/`max_uses=1`/`expires_at` 条件同样是 breaking change | 维持 active 根与 present-only parse 校验 |
| C2 fixture 的 `evidence_level=production` 与 `role=anchor` alias | owner | P1 证据边界 | 覆盖加固 §1.5/§1.6/§5 与 README:773 已说明合成属性；是否允许测试 fixture 声明 `production`、是否切 canonical `sealed+execution_role=anchor` 需 owner | 当前保留并加测试注释；切换需 deliberate digest bump |
| one-shot grant 语义 | owner | P1 安全 | `max_uses` 仍只要求 >0，`expires_at` 不与 `measured_at` 或当前日期比较；设计 `:701`/`:789` 只给字段，不给 checker 的日期/次数判据 | 不改语义；登记为未签 |

### 3.2 design-implementable

| 项 | 级别 | 依据 | 下一批动作 |
|---|---|---|---|
| N5 golden 精确断言 | P1 测试 | `assert_case` 只查存在（`tests/res1_golden.rs:173`–`:209`）；4 条 vector 期望漏 `anchor.not_modeled`（`:348`、`:681`、`:697`、`:705`） | 升级为完整 caps 排序集合与 finding code 多重集；4 条 vector 补期望；重跑 golden |
| C4 与 `anchor:null` 完整集合 | P2 测试 | C4 实测 `[profile:C4, verifier.vi_level:C2]` + 2 findings，effective 由 VI2a 封到 C2；null/absent 实测三条 caps + 一条 warning；测试只部分断言（`tests/res1_check.rs:254`、`:3137`） | 用 `cap_pairs`/`finding_triples` 精确断言，并断言 `report.anchor.is_none()`；C4 显式 pin `C2` 或注释 VI2a 的来源 |
| 主 caveat 维度与措辞 | P2 文案 | 未点名 `anchor.underpowered`/`synthetic`/`upper_bound`（catch-all 仍覆盖）；`provenance_missing` 被写成对象内字段（`res1_check.rs:4424`/`:4430`） | 补三维度；改成 coverage 级、split 级与非劣级三组描述；保持 10 条与 13 键 shape |
| caveat 测试 | P2 测试 | `tests/res1_check.rs:2106`–`:2114` 不测 caveats[5] | 加 caveats[5] 的 `anchor.not_modeled`/`provenance_missing`/`method` 与未实现侧 substring 断言 |
| N1 规避披露 + 回归 pin | P1 文档/测试 | 实测带 anchor 回归 `valid=false`/REJECT/exit 1，删除 anchor 后 `valid=true`/C1/exit 0；设计 `:283` 决定 C1，无需改语义 | README 与一条 caveat 写明「删 anchor 会把已测 REJECT 降为 C1」；加一条断言该行为的回归测试 |
| fixture 测试注释与 `claim_id` 护栏 | P2 文档/测试 | `tests/res1_schema.rs:1936`/`:2025`–`:2029` 无合成属性注释；`claim_id` 只 pin 原值 | 在 `production` 与 29/10/rule pin 旁注明合成用途与 claim 自报；断言 `claim_id` 含 `fixture` |
| manifest helper 新 warning/cap 断言 | P2 测试 | `tests/res1_anchor_manifest.rs:114`–`:117` 有意省略字段；round-trip 不 assert 新 warning/cap | 断言 `W_ANCHOR_PROVENANCE_MISSING`/`anchor.provenance_missing` 与 `effective_grade=C1`；或补字段后升 C2 并说明 |
| schema `provenance_class` 注记 | P2 契约 | schema `:694` 只声明枚举，未说明缺省/null 的 cap 语义 | 加 `x-orsi` 注记或 README 声明 schema-valid 与 checker-C2 的分叉 |

### 3.3 external

**C2 证据池。** 足够的 post-cutoff `real_task` + `sealed_read` + 许可清楚的 anchor 任务仍是外部资源事项；没有就保持 `blocked`/`NOT_RUN`，不能用公开源或合成 fixture 凑数。

**独立性与审计。** 第二/第三标注者、独立 verifier receipt、独立审计者与第二 principal 不存在；C3/C4、human-human κ 与对外 claim 仍不可达。

**数据与法务。** 逐 task license、NC 数据边界、对外材料使用的书面意见未做；这属于法务/外部资源，不是代码缺口。

### 3.4 deferred

**污染建模。** `contamination_status` 与 probe sensitivity（R1-8）未签，checker 不读 contamination 字段。

**anchor coverage 去重与 CP 重算。** 嵌套 `task_set_digest` 去重设计未明确，按 `events/count` 重算 exact CP 归 R1-6；当前只求和 `anchor.split_refs` 的 `measured_n`，不重算统计。

**judge 校准与 JVR。** judge 仍 advisory-only，`judge.calibration`/`jvr` 不读；J-09 未签，calibration 不能抬 grade。

**C4/d2/R3。** C4 仍 reserved/closed，d2 转 R3，R3 独立轨道需外部审计与人类授权。

**split 级硬错误与顶层 anchor 解耦。** `check_anchor` 在 `claim.anchor` 缺失时提前返回（`res1_check.rs:2440`–`:2456`），跳过 `E_ANCHOR_TASK_COUNT`、freeze/provenance/exposure/disjoint/single-arm 等 split 级检查；`check_anchor_selection`（`:2341`）独立运行，仍可报 `E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK`。把硬错误抽成独立检查不需要 R1-3 的 cap 政策，但会改变「无 anchor 对象但 anchor split 内部不一致」的 claim 从 valid/C1 变 invalid；属兼容性行为变更，需批次决定，不进本轮最小项。

### 3.5 下一批最小项

**排序原则。** 行为风险优先于测试与文案；owner 未签项不得用「先实现再补签」绕过。N2 是当前最高的真实 fail-open，但其范围已由设计执行状态交给 R1-8/owner，因此正确顺序是「先拿 owner 裁决，再实现」，而不是把它列进可直接写代码的批次。

**最小批一（owner 裁决包）。** 向 owner 提交 N2 范围问题与现成规格：gate/anchor/transfer 的缺省/null 与 `public_benchmark_proxy`/`synthetic` 至少封 C1：设计 §6.2（`:609`）写明「没有 provenance 的分数不能进入 C2+」，§3.3（`:259`）把公开 benchmark 定为 C1，transfer 不能例外。若 owner 要让 transfer 的缺省 provenance 留在 C2，必须显式重开 §6.2/§3.3，不能当作现成规格；transfer 未测或质量未达预注册 MDE/CI 含 0 时仍按 §3.3 固定表留 C2/direction-only 并阻断 C3。train/confirmation 先只 warning。同批说明设计正文 §6.2/§3.3 与执行状态 `:652` 的冲突，请 owner 选择「执行状态收窄」或「正文生效」。若 owner 选择正文生效，实现只需在 `check_anchor` 之外加一个逐 split provenance 检查，并给测试 helper 与 C2 fixture 的 gate split 补显式 `real_task`（`normalize_splits` 省略该默认值，digest 不变）。

**最小批二（测试精确化）。** 升级 `assert_case` 为完整 caps 排序集合与 finding code 多重集，补 4 条 vector 的 `anchor.not_modeled`，补 C4 与 null 的完整集合断言、caveats[5] 断言与 manifest helper 断言；这是零行为变更、可直接落地的最大风险削减。

**最小批三（规则 1 披露）。** 在 README 与一条 caveat 写明「删除顶层 anchor 对象可把已测 REJECT 降为 C1/valid」，加一条回归测试 pin 该行为；不改 C1 政策，等 R1-3 决定是否改判。

**最小批四（caveat 与 fixture 文案）。** 补 `anchor.underpowered`/`synthetic`/`upper_bound`（按 coverage/split/non-inferiority 分组），修正 `provenance_missing` 的 split 级措辞，给 fixture 测试加合成属性注释与 `claim_id` 护栏，给 schema 的 `provenance_class` 加注记；不改 digest/报告 shape。

**最小批五（文档状态与卫生）。** 修第一轮 §4.2/§4.3/`:272`、全面复盘 `:180`、旧行为句与 fixture 清单句、身份/fail-closed 的「只做调研」一句话说明；删除 workflow 脚本；按 §5 跑检查。

## 4. 仓库卫生

### 4.1 未跟踪文件与临时产物

**工作树。** `git status --short` 是 14 个已改路径加 6 个未跟踪路径（4 份 research、1 个 workflow 脚本、1 个 C2 fixture）；本报告加入后未跟踪为 7。`git diff --check` 干净；未发现 `*.tmp`/`*.bak`/`*.log`/`*.orig`/`.playwright-mcp`；`target/` 与 `参考项目/` 被 `.gitignore` 排除。

**一次性脚本。** `.agents/tools/res1-omission-second-pass-workflow.js` 是本轮编排脚本，`.agents/README.md:323` 规定该目录的配套机器件只有 `check-docs.mjs`；它的目标产物就是本报告，产物已生成，脚本已在第三轮审计后删除。`res1-identity-validation-workflow.js` 已不存在，但第一轮遗漏审计 `:272` 仍把它当作已存在文件引用，应改为「当时的脚本（已删除）」。

**保留项。** 4 篇 research 稿均由设计 §11.1 链接；checker note 只链 fail-closed（`:43`），根 README 与评测器 README 没有这四篇新增研究稿的链接（根 README 有其它 research 链接；评测器 README 只在 :773 描述 C2 fixture），保留依据是设计导航与各稿自身的审计产物属性。C2 fixture 被 `tests/res1_schema.rs:33` 的 `include_str!` 引用，应保留；本报告是否随批提交必须显式决定，不能用 `git add -A` 顺手带入。

**scope 扩展。** `tests/res1_schema.rs` 的 `identity_fields_parity_with_the_parser` 超出身份 workflow 的原始 allowlist；[身份字段校验](2026-11-16-res1-identity-validation.md):184 与第一轮遗漏审计 §9（`:272`）已登记为必要 scope 扩展；checker note 没有 allowlist/范围扩展文本（身份报告的旧句已在本轮修正）。本报告审计同一 worktree，提交该测试时需显式复核，不能把它当作隐式带入的顺手改动。

### 4.2 计数与阶段标签

**审计时（机械加固前）值。** workspace 1,038、包内 877、`res1_check` 157、`res1_schema` 29、`res1_golden` 8/166、`res1_anchor_manifest` 44、默认文档面 120 篇（不含本报告 119 篇）；根 README:120 的「44 个研究参考」与 `参考项目/` 的 47 个目录减 3 个已装 CLI 一致。审计时这些值与当时的根 README、评测器 README 与 checker note 一致；机械加固后的最终值为 `res1_check` 163、`res1_schema` 29、包内 883、workspace 1,044（后审计修复前快照，见 [机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md)）；2026-11-17 机械项收尾后为 `res1_check` 169、包内 889、workspace 1,050（见后实施审计 §7.2），三处文档已更新到当前值。

**阶段差。** 第一轮 §4.2:159 的 1,023/862/144 是 fail-closed 批次后、身份与覆盖加固前；全面复盘 `:180` 同值（本轮已标为 fail-closed 批次，并补机械加固后的 1,044/883/163；该计数句现在位于全面复盘 §4.4 Implementation status 的 `:182`，行号随快照段落漂移，按小节名引用更稳）；身份报告 Implementation status 已给 1,034/873/154/28 与覆盖后 1,038/877/157/29。第一轮 §10:278 把 §4.2:159 登记为「覆盖加固批次前快照」，但正文仍以「未提交工作树」现在时呈现，需改为 `fail-closed 批次快照` 或更新成当前值。

### 4.3 导航、版本与第一轮自相矛盾

**第二轮时已闭合。** 设计 §11.1 当时写「二十二份报告」、已含 [claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md) 与覆盖加固/身份/fail-closed/遗漏审计四篇及本报告；第三轮加入变异审计后为「二十三份」。设计 §10.2 已是 `Version: 0.2`；[judge authority 实现](2026-11-15-res1-judge-authority-implementation.md) 头块 `Updated: 2026-11-16`。这三项由本批 diff 修好。

**仍滞后。** 第一轮遗漏审计 `:161`（版本与 judge `Updated`）与 `:165`（§11.1 漏 consolidation、「十七份」）仍按修复前口径写，且不在其 `:278` 的快照登记清单内；`:272` 仍引用已删除的 identity workflow。应把 §4.2:161、§4.3:165、:272 直接改写为「已闭合」，或补入 :278 的快照登记并改时态。

**旧行为句仍以 current 存在。** 全面复盘 `:51`、`:154`，C2 anchor readiness `:54`、`:218`，readiness review `:48`，claim schema consolidation `:399` 仍写「缺 anchor 只 warning/grade 不变」；fail-closed 加固 `:100` 仍写「没有 C2+ fixture」；身份字段校验 `:125` 仍只列三份 C1 fixture；遗漏审计 `:122` 仍写「仓内也没有 C2+ claim」（`:278` 已登记为覆盖加固前快照）。这些文件都是 `Status: current`，读者不读 §10 时会得到与当前 checker 相反的结论。

**一句话说明冲突。** fail-closed 加固 `:7` 与身份字段校验 `:7` 仍写「本报告只做调研，不改代码与现有文档」，但同文 §6/Implementation status 已写规则落地；应按「实施前设计审计，已落地」改口径。fail-closed `:100` 的「没有 C2+ fixture」需改成「三份 C1 fixture 加一份合成 C2 anchor fixture，C2 只作机械正向基线」；`:118`/`:148`/`:204` 的「三份 fixture」作为仓内清单也应补上这份 C2 fixture 的独立用途，不能只按旧三份枚举。

### 4.4 README 与 check-docs 覆盖

**默认面。** `check-docs.mjs:727` 的默认根是 `.agents/` 与 `docs/`，不扫根 README 与包 README；当前 `--strict` 120 篇/0 告警（含本报告；不含本报告时为 119 篇）只证明默认面内部结构干净。

**显式 README。** 显式传两份 README 时只跑编码预检与链接组，结构组不执行（扫描面内无 `.agents/` 子树），且从不检查计数或能力清单。根 README:29 的 1,038 与包 README:767/768/773/774 的 157/166/29 只能人工核对；本次已用 `cargo --list` 与实跑核对，但这不改变工具覆盖缺口。长期可给 check-docs 加轻量计数断言或把 README 纳入默认面，需 owner 决定投入。

## 5. 提交前清单

1. `.agents/tools/res1-omission-second-pass-workflow.js` 已在第三轮审计后删除；显式决定本报告与 4 份 research 稿、C2 fixture 的提交取舍；设计 §11.1 在第二轮时为「二十二份」，第三轮加入变异审计后为「二十三份」；按精确路径暂存，禁 `git add -A`/`git add .`。
2. 修第一轮 §4.2:159、§4.3:165、:272 与 §10:278 的快照口径；修全面复盘 `:180` 的阶段计数；修 fail-closed/identity 的一句话说明与 fixture 清单。
3. 修旧行为句（全面复盘 `:51`/`:154`、C2 readiness `:54`/`:218`、readiness `:48`、consolidation `:399`、fail-closed `:100`、identity `:125`、omission `:122`），或把这些段落翻 historical/superseded 并在段首标快照。
4. 做 §3.5 的最小批二至四：golden 精确断言、C4/null/caveat/manifest 断言、caveat 维度与措辞、fixture 注释与 `claim_id` 护栏、N1 披露与回归 pin；N4 若要动，仅限 owner 允许的占位/`unversioned` 常量，不钉版本串、不声称跨版本可比。
5. 跑 `~/.cargo/bin/cargo fmt --all --check`、`~/.cargo/bin/cargo clippy --workspace --all-targets --offline -- -D warnings`、`~/.cargo/bin/cargo test --workspace --offline`（当前 1,038 已通过，改动后重跑）。
6. 跑 `node .agents/tools/check-docs.mjs --strict`（本报告后 120 篇/0）与显式 `README.md packages/orsi-eval-demo/README.md`；人工核对两份 README 的计数与能力清单。
7. `git diff --check`；确认无临时脚本/临时 claim；提交说明把「checker 语义变化」与「测试/文档变化」分开；覆盖加固批本身无 checker 语义变化，不应把 digest 未变误读成覆盖已闭合。

## 6. 下一批 workflow 建议

**优先级一：owner 裁决 N2 范围。** 这是唯一仍能让 C2/C3 claim 在 synthetic/missing gate provenance 或 proxy transfer provenance 下 `valid=true` 的真实证据通胀路径；把设计正文 §6.2/§3.3 与执行状态 `:652` 的冲突交给 owner，附上现成实现规格与「explicit `real_task` 不改 digest」的迁移结论。owner 签前不写代码。

**优先级二：golden 与边界测试精确化。** 升级 `assert_case` 为完整 caps/finding 多重集，补 4 条 `anchor.not_modeled`，补 C4/null/caveat/manifest 的完整集合断言；这是零行为变更、能在 N2 等待期立即降低回归盲区的工作。

**优先级三：规则 1 规避披露与回归 pin。** 用一条 caveat/README 句与一条测试固定「带 anchor 回归 REJECT/exit 1，删除 anchor 后 C1/exit 0」，不改 C1 政策；为 R1-3 裁决保留可核证据。

**优先级四：caveat 与 fixture 文案。** 补 `anchor.underpowered`/`synthetic`/`upper_bound`，修正 `provenance_missing` 位置，给 C2 fixture 测试加合成属性注释与 `claim_id` 护栏；N4 只有在 owner 允许时才加明确标注占位/`unversioned` 的常量与 caveat，不钉版本串、不声称跨版本可比。均不改 digest/报告 shape。

**优先级五：文档状态批与仓库卫生。** 修第一轮与多份 current 文档的旧句/计数/时态，删除 workflow 脚本，跑 §5 全量检查；与代码/测试批分开提交，避免 review 把文案变化当行为变化。

## 7. 覆盖限制

**已读。** 三路 findings 全文；[第一轮遗漏审计](2026-11-16-res1-omission-audit.md)、[fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)、[身份字段校验](2026-11-16-res1-identity-validation.md)、[覆盖加固](2026-11-16-res1-coverage-hardening.md)、[anchor manifest 实现笔记](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)；设计 §3.3/§3.4/§5.2/§6.2/§6.4/§8.1/§9.3/§11.1 与执行状态；`res1_check.rs` 的 `check_anchor`、`check_anchor_selection`、`cap_findings`、`normalize_splits`、`caveats` 区域；`tests/res1_golden.rs` 的 `assert_case` 与四类 vector 表；`tests/res1_check.rs` 的 C4/null/四条组合/caveat 测试；`tests/res1_schema.rs` 的 C2 fixture 正向测试；`tests/res1_anchor_manifest.rs` 的 helper 与 round-trip；schema 的 provenance/sealed/verification_budget/身份字段；两份 README；`check-docs.mjs` 的默认根与显式面。

**未逐行读。** `res1_check.rs` 全文（约 4,500 行）只读规则相关区段；`res1_plan.rs` 只读 sealed 前件；`res1_anchor_sim.rs`/`res1_anchor_manifest.rs` 未重读；21 篇 research 没有逐篇重读；`docs/` 未逐篇审计。

**未跑或未核。** 未跑 `cargo clippy`（§5 清单要求）；未做法务、许可、外部 anchor 池与独立审计核查；未检查 git stash、历史提交与远端；未重跑第一轮的四路 `/tmp` 探测全集（本轮只重跑与 findings 直接相关的 12 份 claim）；`check-docs` 不检查 README 计数，1,038/157/166 是人工与 `cargo --list` 核对。

**计数口径。** `#[test]` 静态计数与 `cargo test --list` 的 157/29/8/44/877/1,038 一致；golden 166 由各表 `cases.len()` 与 profile/re-grade 的循环计数固定；默认文档面为 120 篇（含本报告），提交前以实际 `--strict` 结果为准。

## 相关

- [RES-1 遗漏审计（第一轮）](2026-11-16-res1-omission-audit.md)：fail-closed 批次的规则矩阵、测试与文档审计。
- [RES-1 fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)：四条规则的依据、兼容影响与排除项。
- [RES-1 身份字段校验](2026-11-16-res1-identity-validation.md)：N3 的 schema 契约、typed error 与落地状态。
- [RES-1 覆盖加固](2026-11-16-res1-coverage-hardening.md)：C2 fixture、组合测试与 caveat/文档修补规格。
- [RES-1 全面复盘](2026-11-16-res1-comprehensive-retrospective.md)：P0/P1/P2 风险登记与陈旧计数。
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)：§3.3/§3.4 上限矩阵、§6.2 provenance、§6.4 sealed、§8.1 预算、§9.3 canon、§11.1 导航。
- [checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)：`--res1-check` 当前实现状态、计数与旧 digest pin。
- [评测器 README](../../packages/orsi-eval-demo/README.md)：`--res1-check` 输入输出、cap 规则、测试清单与 manifest 契约。
- [res1_check 实现](../../packages/orsi-eval-demo/src/res1_check.rs)、[res1_check 测试](../../packages/orsi-eval-demo/tests/res1_check.rs)、[res1_golden 测试](../../packages/orsi-eval-demo/tests/res1_golden.rs)、[res1_schema 测试](../../packages/orsi-eval-demo/tests/res1_schema.rs)、[res1_anchor_manifest 测试](../../packages/orsi-eval-demo/tests/res1_anchor_manifest.rs)：本报告引用的代码与断言。
- [C2 anchor fixture](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json)、[claim schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)、[check-docs.mjs](../tools/check-docs.mjs)、[根 README](../../README.md)。
- [readiness review](2026-11-14-res1-readiness-review.md)、[C2 anchor readiness](2026-11-15-res1-c2-anchor-readiness.md)、[claim schema consolidation](2026-11-15-res1-claim-schema-consolidation.md)、[judge authority 实现](2026-11-15-res1-judge-authority-implementation.md)：§4.3 的旧行为句来源。