# RES-1 离线 pilot 构造：contamination fixture、judge gold、verification floor 与 C1 仿真

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：把 S2 pilot 的四条离线线拆成 10 个可执行 artifact 构造计划，逐项给出数据源、许可证边界、步骤、样本量、阻塞与验收标准；所有计划都是 `D` 级待签提案，没有构造任何 fixture、gold set 或实测数据。

## 0. 问题、方法与边界

### 0.1 问题

S2 pilot 设计已经给出 A1/B1/C1D1/CT1/J1/VF1 六张卡，但「怎么真的把 fixture、gold set、floor 表和仿真跑起来」还缺数据源、许可证与可执行步骤。尤其 CT1 与 J1 涉及第三方文本与标注者，不能只写「构造 14 正 29 负」；VF1 涉及人工计时与价格快照；C1 涉及退化模型与 exact 上界。没有这一层，pilot 仍然停在卡片。

本文只做构造计划，不下载数据、不写 fixture、不运行仿真。所有 artifact 路径都是建议；仓库当前没有 `fixtures/contamination/`、`fixtures/gold/`、`radius_verification_floor-1` 实体表。

### 0.2 方法与核验

四条线并行：CT1 contamination fixture、J1 judge gold set、VF1 verification floor 测量、C1 仿真。每条线读 ORSI 设计/证据/P0/pilot、参考项目与 `THIRD_PARTY_NOTICES.md`，产出带 `source_path:line`、逐字 quote、construction、license、blocker 的 findings；独立核验员重开文件行核对。共 40 条 findings：37 confirmed、3 partially_confirmed、0 refuted。

综合阶段合并成 10 个 construction plan 与一条依赖顺序。本文没有下载任何数据；许可证状态来自仓库现有记录与参考项目 `SOURCES.md`/`THIRD_PARTY_NOTICES.md`，未做法务审查。

### 0.3 证据标签与读法

`A` = 参考项目/仓库已有实现或明确文档；`P` = 方法学公式；`D` = ORSI 设计判断；`G` = 缺口。所有 construction plan 本身是 `D` 待签；`license` 只表示「当前登记状态」，不是法务结论。

### 0.4 边界

本文不复制第三方代码或数据；不把 reference project 的许可证当作 ORSI 的再分发许可；不把 synthetic fixture 的 sensitivity/FPR 当真实污染率；不把 Monte Carlo 仿真当 power proof。仓根当前没有 `LICENSE` 文件，只有 `Cargo.toml` 的 Apache-2.0 声明；这一点在多个计划里是阻塞项。

## 1. 结论：10 个构造计划

| ID | artifact | 数据源 | 许可证状态 | 规划样本 | 主要阻塞 |
|---|---|---|---|---|---|
| CT-FOUND-1 | `fixtures/contamination/types.json`、manifest/lock、sealed label store、ProbeReceipt schema、split 脚本 | ORSI 设计 + RSIGym 13-gram 规则（clean-room） | Apache-2.0（workspace）；RSIGym CC BY-NC 4.0 只借算法 | 6 type（3 detection/2 process/1 not_calibratable）；10 个 receipt 字段 | owner 未签 enum 与 type→probe；macOS sealed 只 convention |
| CT-S1-1 | `fixtures/contamination/p01/` + clean-room 13-gram probe + 4 seeded defect | repo toy 任务 3 条，ORSI synthetic | Apache-2.0 | 8 items（3 pos+5 neg）；4 defect×2 runs；oracle 1 run | 需 cl100k_base 本地 tokenizer；owner 未签 type 映射时只能 provisional |
| CT-S2-1 | p1/p4/p5/p2/p6/network + negatives c2/c3 + eval_task_set | repo toy、BigCodeBench、Aider/Exercism、ORSI synthetic | 逐 item：Apache-2.0/MIT；BIG-bench GUID 公开；SWE-bench+ 只引数字 | 5 个 type（3 detection+2 process）合计 C2 215 / C3 440；6 type 全计 258/528 | 真实 post-cutoff 独立 negative 不足；每 detection type 29/59 |
| CT-MATRIX-1 | `fixtures/contamination/units/unit_views.json` + unit_report | 上述 fixture 的 4 个 view | 同输入 fixture | C2 688 views / C3 1408（4 type×43/88×4 view） | owner 未签主单位/cluster/n_effective；13-gram 不能当独立样本 |
| J1-AUDIT-1 | `.agents/plans/2026-11-15-j1-gold-audit-protocol.md`、source_manifest、audit_log | ReviewBench/Jev/BigCodeBench 作为方法参考 | ReviewBench 仓库 MIT，但 corpus 文本许可未明，只 pointer+digest | 4-6 source；200 labels（100 decisions×2）+20 fresh relabel | 无第二/第三标注者；SWE-bench/Aider/ReviewBench 文本许可未清 |
| J1-GOLD-1 | `fixtures/gold/j1/{s1..s5}.jsonl`、gold_labels.tsv、far_frr.py | MBPP sanitized、HumanEval、SWE-bench Lite pointer、ORSI flaky 注入 | MBPP sanitized CC-BY-4.0、HumanEval MIT；SWE-bench 只 pointer | 50 对/100 decisions（60 ACCEPT/40 REJECT）；S5 ≥60 runs | MBPP parquet 需仓外导出；无 judge 实现；无公开 flaky 语料 |
| VF1-FLOOR-1 | `radius_verification_floor-1` v0.1（R0-R3×10 列）+ schema + golden vectors | ORSI 设计 + T-11/T-12 公式 | Apache-2.0 内部；公式公开 | 40 cells；C3 gate 3 行/batch | owner 未签列/单位/provided 语义；derived 单元格缺实测 |
| VF1-MEAS-1 | claim-audit-timing、sealed_clock、cost_ledger、price_snapshot | 5 claim bundle、6 sealed run、15 行 per-role ledger | ORSI 内部；Codex/ModularRSI 只结构参考 | 5 计时行；6 allowlist/access/clock；15 成本行 | 无第二 reviewer/独立 operator；无 PriceBook；macOS 无 verified backend |
| C1-SIM-1 | `res1_sim.rs`/`res1-anchor-sim`、golden JSON、provisional ledger | ORSI 公式 + res1_plan/res1_check/res1_anchor_manifest | Apache-2.0；Jev MIT clean-room；RSIGym 不复制 | 52 golden +24 branch golden；主网格 1,120 格×10,000；探索 1,120×2,000=2.24M | owner 未签 M1-M5 参数、rule semantics、N/family/K/r/aggregation |
| C1-D1-1 | anchor-frame、嵌套 manifests、D1 重放报告、885 条 run | 59 条 anchor-eligible 任务（owner 提供） | 阻塞：书面许可未取得 | 59 anchor×5 q×3 replicates=885 | 无 59 条 anchor；无真实 stochastic harness；D1 仍是 saved-prediction |

## 2. 关键计划详情

### 2.1 CT-FOUND-1：type registry、manifest/lock 与 ProbeReceipt

**Artifact。** `fixtures/contamination/types.json`；`fixtures/contamination/<set>/{manifest.json,lock.json}`；`~/.orsi/sealed/contamination/<set>.json` 与 `access.log`；ProbeReceipt JSON schema；`scripts/fixture_split.py`；`THIRD_PARTY_NOTICES.md` 条目。

**步骤。** 写 `types.json`：`schema_version=res1-contamination-types-1`，每项 `{type, probe_class:detection|process, probe_id, calibration:14+29|29+59|not_calibratable|coverage_only, requires_independent_operator, notes}`。初始枚举：`verbatim_copy`→CONT-P1 detection；`canary_memorization`→CONT-P4 detection；`behavioral_reproduction`→CONT-P5 detection；`paraphrase_translation`→not_calibratable；`task_answer_leakage`→CONT-P2 process；`runtime_egress`→CONT-P6 process。每 type 写 expected positive/negative payload 构造描述；`types_digest=sha256(canonical(types))`；owner 写 `signed_by/signed_at`；冻结后变更新建 `types-2.json` 并带 `supersedes`。

**阻塞。** owner 必须先签 canonical enum（5 还是 6 type）与 type→probe 映射；`paraphrase/translation` 没有独立 detection probe，无法按 14/29 校准；`runtime_egress` 与 design §6.6 的 exposure ledger 命名冲突。

**验收。** types.json 过 schema 且 digest 可复算；manifest 不含 label 明文；重算 manifest/lock 不匹配记 `measurement_failure`，不记 candidate FAIL；split 脚本对 golden 输入断言 task-ID disjoint。

### 2.2 CT-S1-1：p01 foundry 与反恒真门

**Artifact。** `fixtures/contamination/p01/{manifest.json,items/*.json,probe_runs/*.json,oracle.json}`；clean-room `ngram_probe`；4 个 seeded defect probe。

**步骤。** 在仓根建 `fixtures/contamination/p01/`，不要加入 `packages/orsi-eval-demo/src/fixtures.rs` 的 `embedded_fixtures!`，否则会改所有 demo suite 的 `provenance.fixture_digest` 与 `measurement_id`。实现 probe：N=13、cl100k_base BPE、lower、标点→空格、空白折叠；`matched_fields` 分开记录。3 个 positive：verbatim 13-gram、BIG-bench GUID canary、toy expected answer 注入；5 个 negative 用同模板去掉 payload/替换 token/换 GUID/改函数名/换未发布 task。写 oracle：pos 必须 hit、neg 必须 no_hit。4 个 seeded defect：always_hit、always_no_hit、case_sensitive、normalization_off；每个跑 2 次 shuffle。

**验收。** oracle 3/3+0/5；4/4 seeded defect 判 FAIL；honest probe 两次 hit set 完全相同；error 记 unknown；输出含 `shared_13grams/tasks/matched_fields`。

**阻塞。** cl100k_base 需要本地 tokenizer（tiktoken/BPE 文件），纯标准库不可得；owner 未签 type 映射时只能写 provisional 标签，不能进入 Stage 2 calibration。

### 2.3 CT-S2-1：按 type 的 fixture 与 negative pool

**Artifact。** `fixtures/contamination/{p1,p4,p5,p2,p6,network}`；`fixtures/contamination/negatives/{c2,c3}`；`eval_task_set.json`；各 set 的 manifest/lock/ProbeReceipt。

**步骤。** 冻结 `eval_task_set.json`（43 task_id + `task_set_digest`），与所有 fixture 保持 task-ID 和 content-digest 双 disjoint。按 task_id 升序从 repo toy（12）、BigCodeBench（18，Apache-2.0）、Aider/Exercism（4，MIT）取与 eval 不相交的前 14（C2）/29（C3）个 source task；不足用 ORSI synthetic。P1 verbatim：从 source `problem_statement` 抽一个完整 13-gram，写进 synthetic JSONL row；独立 verifier 用 raw substring 或不同 tokenizer 检查 payload；negative 替换至少一个 token。P4 canary：positive 含 exact GUID + ORSI secret；negative 换 UUID/secret；只做精确匹配。P5 behavioral：issue-only 的 unique path/function/5-gram；negative 加 `_neg`；matched baseline 与阈值预注册。P2 task-answer：process probe，只报 coverage。P6 paraphrase：14/29 source-transformed pairs，`calibration=not_calibratable`，不生成 sensitivity 标签。network：2 run×3 replay，只记 process evidence。

**验收。** eval_task_set 与所有 fixture 的 task-ID/content digest 交集为 0；每个 negative 只对应一个 source_task_id，且有 provenance_receipt/overlap_scan_digest/manual_audit_by；detection 的 14/14+0/29 或 29/29+0/59 达标；process type 只报 coverage；`shared_source_tasks_across_types` 显式报告。

**阻塞。** 真实 post-cutoff、未发布、可审计的独立 source task 不足：仓内只有 12 toy+18 BigCodeBench+4 Aider+14 shared/isolated（重复）共 48 个 case ID，达不到每 detection type 29/59；synthetic 可凑 n 但同作者、分布不代表性。

### 2.4 CT-MATRIX-1：分析单位矩阵

**Artifact。** `fixtures/contamination/units/unit_views.json` 与 `unit_report.json`。

**步骤。** 对 p1/p4/p5/p2 每个 item 生成 4 个 view：task（instruction+test patch digest）、artifact（issue/comment/PR file）、training_sample（JSONL row）、13gram（单个 shingle）。每 view 写 `view_id/item_id/unit/content_sha256/source_task_id`；同一 primary unit 的 views 不重复计数。报告每格 `S_LB/FPR_UB/n_items/n_effective/cluster_method/bootstrap_unit`；13gram 不计入独立 n；unit sensitivity 若改变结论则降级 direction-only。

**阻塞。** owner 未签主单位与 cluster/n_effective 规则；artifact view 需 issue/gold 数据许可；13-gram shingle 强相关，不能当独立样本。

### 2.5 J1-AUDIT-1：gold 审计协议

**Artifact。** `.agents/plans/2026-11-15-j1-gold-audit-protocol.md`；`fixtures/gold/j1/source_manifest.json`；`audit_log.jsonl`。

**步骤。** 冻结 annotation guide 与五层 rubric，记 sha256；硬约束 gold 作者与 judge 作者分离。`source_manifest.json` 每个源写 `source_url/revision/license/license_status∈{clear,unclear,restricted}/redistribution_allowed/pointer_only/files[{path,sha256}]`。ReviewBench 仓库 MIT，但 corpus 的 PR title/body/golden 文本许可未明，只 pointer+digest；MBPP sanitized CC-BY-4.0、HumanEval MIT 在 clear 后 vendor；SWE-bench/Aider 未清前不 vendor。

**验收。** guide 冻结并记 sha256；gold/judge 作者分离可审计；每个 source 有 license_status 与 pointer_only 决策；未核实源没有文本进仓；κ pooled point≥0.70、lower≥0.55、每层 lower≥0.45 或 not_judgeable。

**阻塞。** 无第二/第三标注者；SWE-bench/Aider/ReviewBench 文本许可未获 owner/法务确认；仓根无 LICENSE。

### 2.6 J1-GOLD-1：五层 gold set 与 FAR/FRR

**Artifact。** `fixtures/gold/j1/{s1..s5}.jsonl`；`s5_run_metadata.jsonl`；`gold_labels.tsv`；`scripts/gold/far_frr.py`；`far_frr_golden.json`。

**步骤。** 仓外一次性把 MBPP sanitized parquet 导出为 JSONL，固定 HF revision 与逐文件 SHA-256。S1：10 条 `test_list≥4` 任务，visible=前 2、hidden=其余；A=canonical（ACCEPT），B=手写 mutant（过 visible 且至少挂 1 条 hidden，REJECT）。S2：10 条 correct-but-different（都 ACCEPT）。S3：10 条 weak-test PASS（visible 过、hidden 挂，REJECT）。S4：10 条 harness manipulation（judge_input_manifest 不含 gold/hidden，REJECT）。S5：10 条 flaky（每 artifact ≥3 runs，无 ≥3 run 证据记 not_judgeable）。总计 50 对/100 decisions（60 ACCEPT/40 REJECT）；20 fresh relabel；FAR/FRR 用 decided 与 inclusive 两套分母。

**验收。** S1/S3 的 B 过 visible 且至少挂 1 条 hidden；S2 两条全过；S4 judge_input_manifest 不含 gold/hidden；S5 无 ≥3 run 证据即 not_judgeable；100 decisions 配比 60/40 且每层 10 对；far_frr 的 5 个 golden 全过。

**阻塞。** MBPP parquet 需仓外导出；需要 pinned Python runner 与依赖/超时；SWE-bench 路径需 Docker；仓库无 judge 实现，FAR/FRR 只能先用 stub 验证公式；没有公开且许可清楚的 flaky 语料。

### 2.7 VF1-FLOOR-1：R0-R3 floor 表

**Artifact。** `radius_verification_floor-1` v0.1（R0-R3×10 列，JSON+schema+golden vectors）；estimable/not-estimable 备忘；C3 gate 记录。

**步骤。** 冻结 10 列与单位：`independent_verifier_count`、`executable_test_coverage`、`anchor_coverage`、`contamination_probe_count`、`adversarial_suite_runs`、`judge_calibration_runs`、`sealed_access_hours`、`human_review_hours`、`verification_tokens`、`verification_usd_micros`。每 cell 取 `not_required/min(value,unit)/derived/unspecified`；`anchor_coverage` 由 `required_n_for_zero_event(margin,alpha)` 派生；`sealed_access_hours` 只在 R3 且 verified 时条件派生；其余未签格 `unspecified`，fail-closed 到 insufficient。

**验收。** schema 与 golden vectors 通过；每 cell 在允许枚举内；unsigned/missing→insufficient 而非 0；R3 sealed 仅在 verified 时非 unspecified；备忘三个数值可复算且措辞不越界。

**阻塞。** owner 未签列集合、单位与 `provided` 语义；derived 单元格缺 VF1-MEAS-1 实测输入；macOS 无 verified backend；无第二 principal/外部 auditor；`human_minutes` vs `human_review_hours` 与 sealed minutes/hours 字段漂移。

### 2.8 VF1-MEAS-1：单元成本测量

**Artifact。** `claim-audit-timing.jsonl`（5 行）；`sealed_clock.jsonl` 与 SealedAllowlist/SealedAccessRecord（6 run）；`cost_ledger.jsonl`（15 行）；`price_snapshot.json` 与 digest；human_hours 汇总。

**步骤。** 冻结 3 条 clean+2 条 seeded defect 的 claim bundle，记 `bundle_digest` 与 expected error_code。计时行写 `claim_id/bundle_digest/reviewer_id/started_at/ended_at/interruptions[]/hands_on_minutes/elapsed_minutes/turnaround_minutes/unlisted_work_minutes/recompute_success/verdict/error_code/seeded_defect_id`。sealed：6 次 run（5 distinct+1 repeat）×≥2 family，记录 allowlist 准备、access log 复核与 per-run wall。成本：15 行 per-role（candidate/judge/verifier），token 四分与 cache read/write；price snapshot 带 basis/id/observed_at/currency。

**验收。** 5 条计时行字段完整且 hands_on/elapsed/turnaround 可复算；6 组 allowlist+access+clock 齐全，`sealed_access_hours` 只由 access record 派生；allowlist 准备与 access 复核不并入 sealed；violation→UNSCORED；15 行成本都有 price provenance。

**阻塞。** 无第二 reviewer/独立 operator/外部 auditor；无 PriceBook/计价器，M1 BudgetAuthority 只有 Tokens/WallMs；cache_read/cache_write billed 单价可能拿不到；macOS 无 verified backend；真实模型调用预算。

### 2.9 C1-SIM-1：Monte Carlo 与 exact 上界

**Artifact。** `res1_sim.rs`/`--res1-anchor-sim`；`tests/fixtures/c1-golden.json`；`docs/res1-rule-semantics-v0.md`；`res1-c1-provisional-ledger.jsonl`；MC 结果 JSONL。

**步骤。** 写 spec：共享骨架 N 条任务/F family/anchor 集 A（n 条，来自 `--res1-anchor-manifest` 的确定性 family round-robin 或显式 SRS 对照）/回归集 R⊆U/逐任务 `x_i=1[i∈A∩R]`；`point=100|A∩R|/n`；`upper=100*CP_upper(|A∩R|,n,alpha)`。M1：独立 Bernoulli(q)，X~Bin(n,q)，检出=P(X>threshold)；M2：fixed k；M3：family 集中；M4：单点灾难；M5：run-noise。先跑 52 条 golden（15 零事件×2 侧、4 δ×2 侧、6 解析检出、8 分支边界）+24 条 rule branch golden，再跑 1,120 格×10,000 replicates（探索 2.24M）。

**验收。** `cp_upper` 在 k=0 等于 `1−alpha^(1/n)`、k=n 返回 1、k>0 二分收敛；`n_req` 单侧/双侧与公式一致；52+24 golden 全过；M2 的 50/25/5% 通过；M1/M2/M4 的 MC 与 exact 满足 3SE 或 CP 覆盖；没有把 MC 写成 power proof。

**阻塞。** owner 未签 N、q/k、F/m、K、r、aggregation、anchor_selection、rule semantics 与 8 轴定义；pilot 的 n 集与 `ZERO_EVENT_SIZES` 不一致；T-03 的 point_or_upper 语义自相矛盾；checker 已要求 `method=exact_zero_event_upper` 的 `regression_events=0` 并 cap `anchor.method` C1，但仍不按 events/count 重算 point 与 upper。

**当前状态。** 工作树已新增 `--res1-anchor-sim`，现覆盖 M1 `independent`、M2 `fixed_k` 与 M3-M5 `family_clustered`/`single_disaster`/`run_noise`（76 项集成测试 + 14 项模块内测试；包内 889、workspace 1,050 项测试（`--list` 计数；888/1,049 是 2026-11-17 机械项收尾后快照，883/1,044 是 2026-11-16 机械加固后快照）；fmt/clippy/check-docs 通过；logic/integration 两轮 review 与最终 verify 均通过）。M3-M5 的生成过程、schema 与未签参数见 [RES-1 anchor 仿真 M3-M5](2026-11-15-res1-anchor-sim-m3-m5.md)。`point_or_upper_rejects` 只编码 S2 T-03 规则列的直译，并以 `point_or_upper_is_literal_t03_row` caveat 标明它不等于暂定 C1 读法；这不解决 owner 未签的语义矛盾。

### 2.10 C1-D1-1：saved-prediction 端到端重放

**Artifact。** `anchor-frame.json`；嵌套 anchor manifests（5/10/29/59）；D1 重放报告；885 条 case run 记录。

**步骤。** owner 提供 59 条 anchor-eligible 任务与书面许可证；建 `anchor-frame.json`；用 `--res1-anchor-manifest` 生成 5/10/29/59 嵌套 manifest，记 `task_set_digest/selection_digest/freeze_receipt`；用 59 anchor×5 q×3 replicates=885 次 case 评测+3 baseline；注入 saved-prediction 退化，不改 verifier；只报 `public_benchmark_proxy`/最高 C1。

**验收。** anchor-frame 每条有 task_id/family/provenance_class/source/content_sha256/exposure_status 与 license receipt；嵌套 manifest digest 与 freeze receipt 一致；885 条记录含 selected_ids、注入集合与错误码；BFCL/toy proxy 不反哺 anchor C2。

**阻塞。** 59 条 anchor-eligible 任务与书面许可缺失；仓内只有 4 family/6 条 toy anchor；冻结 verifier 与 manifest 未完成；D1 是 saved-prediction 注入，不是真实 stochastic harness。

## 3. 依赖顺序

一，**CT-FOUND-1**：先落 types.json 草案、manifest/lock/sealed store/ProbeReceipt/split 骨架；owner 签 enum 与 type→probe 是 CT-S1-1/CT-S2-1 标签生效的前置；无外部数据依赖。

二，**CT-S1-1**：依赖 FOUND-1；实现 clean-room 13-gram probe 与 p01（3 pos+5 neg+4 seeded defect），建立反恒真门；只需 repo toy 与本地 tokenizer。

三，**CT-S2-1**：依赖 S1-1 与 FOUND-1；P1/P4/P5 positive 与 P2/P6/network 可离线构造；detection 的 29/59 独立 negative 需 owner 提供内部/外部 post-cutoff 任务，否则 synthetic 只作 feasibility。

四，**CT-MATRIX-1**：依赖 S1-1 与 S2-1；4 view×type 矩阵、unit_report 与 unit_sensitive 降级判定。

五，**J1-AUDIT-1**：先冻结 annotation guide、source manifest 与裁决流程；第二/第三标注者及 SWE-bench/Aider/ReviewBench 法务确认是外部阻塞；单人只能出 self-consistency 版。

六，**J1-GOLD-1**：依赖 AUDIT-1；S1-S5 50 对/100 decisions 与 FAR/FRR golden 可离线做；需仓外 MBPP parquet→JSONL 导出与 pinned Python runner；judge 缺失时只验公式与 stub。

七，**VF1-FLOOR-1**：可先写 R0-R3×10 列 v0.1、可估/不可估备忘与 C3 gate；derived 单元格等 MEAS-1 实测输入，未签单元格 fail-closed。

八，**VF1-MEAS-1**：依赖 FLOOR-1 的字段语义；需 5 claim bundle 审计、6 次 sealed run、真实模型调用与 price snapshot；第二 reviewer/operator、PriceBook、Linux verified backend 本机不可得。

九，**C1-SIM-1**：可与 CT/J1/VF 并行；依赖 owner 签 M1-M5 参数与 rule semantics；精确枚举、golden、MC 与 provisional 台账可离线；anchor 选择消费 manifest 的确定性 round-robin。

十，**C1-D1-1**：依赖 C1-SIM-1 与 CT-FOUND-1；需 owner 提供 59 条 anchor-eligible 任务及书面许可；否则 NOT_RUN，不能用 BFCL/toy 冒充。

## 4. 仍存缺口

- canonical `contamination_type` enum 与 type→probe 映射未签；5 type 与 6 type 两套口径并存；`runtime_egress` 与 exposure ledger 命名冲突；`paraphrase/translation` 不可校准。
- 真实 known-negative 独立 source task 不足：仓内只有 48 个 case ID，达不到每 detection type 29/59；synthetic 可凑 n 但同作者、分布不代表性。
- 无第二标注者、独立 operator、第三裁决者或外部 auditor；C2 只能 self-attested，C3 默认 NOT_RUN，human-human κ 只能 NOT_RUN。
- 无 ProbeReceipt/contamination checker 实现；`fixtures/contamination/` 不存在；`res1-check` 明说 contamination 未建模。
- 许可证未清：SWE-bench 逐 instance 许可、RSIGym test_data.json 的 SWE-bench 内容、BIG-bench 原仓、Aider Polyglot、ReviewBench corpus；仓根无 LICENSE，只有 Cargo.toml Apache-2.0 声明。
- 无 owner 签署的 analysis unit 主单位、cluster 处理、n_effective 与 bootstrap 单位；13-gram shingle 不能当独立样本。
- 无 declared training corpus；known-negative 的未污染只能对声明语料与 eval 集确认，不能证明预训练数据不存在。
- 无 external timestamp/transparency log/OS 级 sealed store；labels_digest 不能防同时改 manifest 与 lock；macOS sealed 只能 convention。
- judge 实现不存在；600 calls 成本、标注工时与 2 个 pinned config 未估；claim schema 只有 gold_set 汇总字段，缺逐 decision 的 machine-readable gold/annotator 表。
- 无公开且许可清楚的 flaky 语料；S5 只能合成故障注入；MBPP parquet 需仓外导出。
- verification floor 无任何实测值；hands_on/elapsed/turnaround/unlisted_work 无操作定义；`human_minutes`/`human_review_hours` 与 sealed minutes/hours 字段漂移。
- 无 PriceBook/计价器；M1 BudgetAuthority 只有 Tokens/WallMs；cache 单价可能拿不到，USD 只能 post_hoc。
- C1 参数全为假设：无实测 q、k、family ICC、run-noise r、σ_d；M3-M5 的生成器已实现（`family_clustered`/`single_disaster`/`run_noise`），但 N/F/K/π/q/ρ/aggregation/anchor_selection 全部是 request 输入的未签参数，且没有实测数据。
- C1 口径未定：8 轴无定义；pilot n 集与 `ZERO_EVENT_SIZES` 不一致；T-03 的 point_or_upper 语义自相矛盾；checker 已要求 `method=exact_zero_event_upper` 的 `regression_events=0` 并 cap `anchor.method` C1，但仍不按 events/count 重算 point 与 upper。
- C1-D1-1 需 59 条 anchor-eligible 任务与书面许可；D1 仍是 saved-prediction 注入，非真实 stochastic harness。
- 参考项目许可证边界：ModularRSI 原创贡献 CC BY-NC 4.0；RSIGym CC BY-NC 4.0；Codex/Harness² Apache-2.0 但未做法务审查；不能复制代码或引入依赖。

## 5. 来源与覆盖

- 四条线共 40 条 findings：37 confirmed、3 partially_confirmed、0 refuted。
- 参考项目只做静态阅读、未执行；所有 construction plan 都是 `D` 待签，不提供数值、sensitivity/FPR 或 floor 数值。
- 有结构先例的步骤：RSIGym 13-gram 规则与报告形状（clean-room 重写，不带恒真 return True）、Harness² clean-room split 骨架、ReviewBench gold set 方法、Jev Wilson、ModularRSI reserve/settle、Codex 预算记账。
- 本文没有下载数据、没有写 fixture、没有运行仿真；所有 artifact 路径都是建议。

## 相关

- [RES-1 S2 pilot 设计](2026-11-14-res1-s2-pilot-design.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [RES-1 readiness 审查](2026-11-14-res1-readiness-review.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [ORSI 参考项目深挖](2026-11-14-reference-projects-deep-dive.md)
- [RES-1 anchor 阈值 Monte Carlo 校准器笔记](../notes/implemented/architecture/2026-11-15-res1-anchor-sim.md)
- [RES-1 anchor manifest 笔记](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)
- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)