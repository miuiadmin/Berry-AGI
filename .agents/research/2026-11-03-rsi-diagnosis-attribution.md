# RSI 诊断、归因与经验固化：失败分类、证据分级、单变量归因与 Experience 准入

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：只读核对 RSIHub、RSI 框架、skill 优化、记忆/经验系统与宿主轨迹，回答 ORSI 在 Observe 之后、Propose 之前如何记录失败、解释失败、归因到组件、评测诊断质量并把经验写回；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §6 已定义 RSI 闭环：Observe → Diagnose → Propose → Evaluate → Gate → Apply → Monitor → Rollback；Diagnose 做失败分类、归因、置信度，区分提示词缺口、缺技能、工具误用、上下文丢失、验证缺口、流程低效；Propose 生成候选资产变更并记录 hypothesis、predicted_effect、风险与成本；Proposal ledger 记录 component、hypothesis、predicted_effect、diff、cost、verdict、run_id、evidence；Experience library 记录 cue、lesson、evidence、confidence、scope、owner、expires_at、supersedes；单次单类型 mutation 才允许资产级归因，bundle 必须显式标注；每个任务从 H0 重启，库只作参考。已有研究覆盖 RSI 生态、P0 统计、记忆/上下文、评测与回放；本轮只补四个问题：

- 子问题一：失败如何观测与分类，如何区分症状、原因、下游症状与缺失数据，如何避免把症状当根因。
- 子问题二：证据如何分级、置信度如何分轴、LLM 诊断能到哪一级，如何避免把模型自评当证据。
- 子问题三：归因单位如何由 Proposal 结构派生，如何区分单资产、bundle、混杂与有害效应，如何避免把相关当因果。
- 子问题四：经验如何准入、过期、取代、检索与回滚，诊断质量本身如何评测，如何防止 sealed/评测集污染。

## 方法与来源

- 材料：`参考项目/` 中钉版的 RSIHub d655429、ModularRSI ed1e545、RSI-Anything 8ba44cd、RSIAgent 4d7ef43、RSIGym c84f25d、rrsi be50316、Hermit 0.1.0、ReviewBench 228f2a8、EvoOntology c94389b、JevAgentHarness f293219、HarnessOfHarness 077bf42、Life-Harness 4844bbb、agentic-harness-engineering 182ea06、autoresearch 228791f、skillopt 0.2.0、spec-kit 1.2.5、superpowers 7.0.1、skillcorpus 0.4.0、skillsgate 0.1.6、book-to-skill 1.4.0、hindsight 1.1.0、everos 1.5.1、memos 2.0.34、hl_mem 1.1.7、hypermem 15c7009、memorax 0.1.21、everme 0.33.14、evermind-plugins 3318dc1、evermembench e10b3d5、DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、Harbor 0.25.0；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- RSIHub：读 `src/evolve/trace_analysis.py`、`evaluation/{contract,results,diagnostics,evidence,execution,run_plan}.py`、`agent_evidence.py`、`library/analyze/{ahe,failure_patterns,artifact_rubric,trajectory_only}.py`、`library/reflect/credit.py`、`library/rollout/{parent_evaluation,failure_focused}.py`、`library/gate/*`、`tests/test_evaluation_diagnostics.py`、`tests/test_diagnostics_recipe_conformance.py`。
- RSI 框架：读 ModularRSI `self_evo/{router,confirm,editor_memory,review_verdict,clustering}.py`、`trajectory_analysis.py`；RSI-Anything、RSIAgent、RSIGym、rrsi `history.py`、Hermit `trainer/`、ReviewBench `docs/{METHODOLOGY,JUDGING}.md`、EvoOntology `SKILL.md`、JevAgentHarness `research/scripts/stage2_failure_audit.py`、Life-Harness `life_evolve/{profile,SCHEMAS}.md`、Harness² `core/prompts.py`。
- Skill/经验：读 skillopt `optimizer/skill_aware.py`、`evaluation/gate.py`、`docs/sleep/RESULTS.md`；spec-kit `presets/`；superpowers `skills/`；skillcorpus `curate/{quality,safety}.py`；skillsgate catalog/scan；Hindsight `retain/reflect`、`consolidation.py`；hl_mem `010_experience_constraints.sql`、`docs/v0291-behavioral-eval-report.md`；EverOS/EverMem/MemOS 的 experience/lesson 字段。
- 宿主轨迹：读 DSH `packages/core/session/src/types.ts`、Codex `app-server-protocol`（thread/turn/item/error/usage/approval/turn_aborted）、Claude `sessionStorage.ts`/`queryHelpers.ts`/`toolResultStorage.ts`、Harbor `trial/result.json`/ATIF/`exception_info`、RSIHub archive/eval receipt。
- 外部论文：Who&When（https://arxiv.org/abs/2505.00212）、TRAIL（https://arxiv.org/abs/2505.08638）、MAST（https://arxiv.org/abs/2503.13657）、self-correction negative result（https://arxiv.org/abs/2310.01798），访问 2026-11-03。
- 编排：五个并行取证 Agent（RSIHub、RSI 框架、skill 优化、记忆/经验、宿主轨迹）→ 四个分析镜头（失败分类、因果归因、经验固化、诊断质量）→ 综合 → 红队回读 locator/论文、找过度推断、遗漏混杂与冲突。
- 纪律：只读；未运行参考代码、未安装依赖；论文只作外部证据；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、doc-confirmed、doc-external、test-confirmed、paper、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 边界：静态阅读与论文核对，不做诊断准确率、标注一致性、归因实验或 Experience 复用实验；所有字段与阈值是候选。

## 结论

### 论点

本轮读取的参考实现中未找到统一失败词表、逐编辑因果估计、诊断 gold 与置信度校准。RSIHub 同时存在 Harbor case outcome、canonical TrialResult 六态、evaluation diagnostics 的 category+owner+actionable、trace 的 terminal_cause+agent_mechanism+causal_status、AHE 五态 verdict 与 preflight 12 类；跨层只有 owner 与 outcome 可对齐。规则归因是单标签首次命中，`_trace_mechanism` 从不返回 `not_attributed_to_agent`，但 cluster 的 actionable 恰好用该值判断，导致任何失败 cluster 都被标可行动。诊断输入普遍是截断快照：RSIHub 只保留最后 4 条 message、8 次 tool call、8 个 observation、32 个 event；AHE 又丢弃 artifacts/judgments；artifact 引用没有 sha256。缺失字段常被强制映射为 0 或失败：Harbor 缺失 reward 记 0，Claude 为缺失 tool_result 合成 error 占位，artifact_rubric 把没有 judgments 渲染成「没有 rubric judgments」。经验固化多数是追加式清单：RSIHub playbook 只有 id/text/status/credit/gens，没有 cue、scope、owner、expires_at、supersedes，也没有读取方；Harness² 的 cue/lesson/evidence/confidence + NO_ENTRY 最接近准入纪律；hl_mem 的 support/status/reliability 最接近生命周期，但没有 expires_at。

因此 ORSI Diagnosis v0 的候选是五层记录：FailureCase 只记观察，Diagnosis 只记解释与不确定性，ProposalHypothesis 只记可证伪预测，Attribution 只记效应与混杂，ExperienceEntry 只记已被证据支持的 cue→lesson。失败词表固定八类加 `unknown`，另设独立 `fault_domain`；证据分 E0-E4，置信度分 symptom/category/root_cause/attribution 四轴；E3 只允许已执行的单变量干预，匹配成功/失败与 K 次重复最高 E2；task verdict 只由 candidate-owned、gradeable 的确定性检查产出；trial missing 仍按 P0 固定分母记 0，只有 coverage 不足才整次 UNSCORED；Experience 必须有 scope、owner、expires_at、supersedes、contraindications 与负经验；诊断质量必须有 gold set、分轴一致性、校准与人工复核；diagnoser 与 proposer 必须分离。

### 关键发现

1. **RSIHub 的失败词表四层互不对齐，只有 owner 与 outcome 可对齐。**（代码强制）Harbor case outcome 是 passed/failed/agent_error/infra_error/incomplete；canonical TrialResult 是 benchmark_complete/candidate_invalid/infrastructure_failed/timeout/cancelled/missing；evaluation diagnostics 是 category+owner+actionable；trace 另用 terminal_cause+agent_mechanism+causal_status；AHE 五态是变更效果，不是失败原因；preflight 另有 12 类 setup。原因级词表只存在于 trace 正则和 LLM 自由文本，跨层没有共享 cause code（`library/_shared/harbor/evidence.py:126-134`、`src/evolve/evaluation/results.py:10-16`、`evaluation/diagnostics.py:321-332`、`src/evolve/trace_analysis.py:49-116`、`library/analyze/ahe.py:575-585`、`src/evolve/preflight/models.py:24-36`）。

2. **RSIHub 的规则归因是单标签首次命中，且 actionable 分支不可达。**（代码强制）`_failure_cause` 按 timeout→missing_artifact→format_or_parse→test_or_assertion→dependency_or_environment→permission 的固定顺序，对 exception type+message+verifier_output 小写文本做首次 regex 命中，不产出多标签或置信度；`_trace_mechanism` 只产 4 个 causal_status，从不返回 `not_attributed_to_agent`，但 `cluster_failure_patterns` 用 `causal_status != "not_attributed_to_agent"` 定义 actionable，导致 `causality_unresolved` 与 infra-only cluster 也被标可行动（`src/evolve/trace_analysis.py:49-73,76-116,146-187`）。

3. **诊断输入是截断快照，不是完整 TraceEvent。**（代码强制）RSIHub 只保留最后 4 条 agent message、8 次 tool call、8 个 observation、32 个 event；AHE 的 `_normalize` 又只保留 instruction/messages/tool_calls/observations/events/verifier_output/exception/usage/timing，丢弃 artifacts、judgments、metrics、feedback、execution、trajectory_events；artifact 引用只有 kind/path，没有 sha256；debugger 容器只挂 trace-evidence.json，不挂 workspace 或 raw trace（`library/_shared/harbor/evidence.py:34,265-268,371-394`、`library/analyze/ahe.py:222-257`）。

4. **缺失字段常被强制映射为失败或 0，诊断必须区分「未捕获」与「不存在」。**（代码强制）Harbor 多步聚合把缺失 reward key 当 0；Claude 为缺失 tool_result 合成 `[Tool result missing due to internal error]` 并标 `is_error`；DSH 的 `interrupted` 是崩溃后冷读合成；artifact_rubric 把没有 judgments 渲染成「没有 rubric judgments」，无法区分「没有评测」与「全部通过」。诊断输入必须带 capture_completeness，`not_captured` 不能推出 `absent`（`harbor-0.25.0/src/harbor/trial/trial.py:915-942`、`claude-code-999.0.0-restored/src/utils/messages.ts:5320-5326`、`deepseek-harness-0.2.1-rc.5/packages/core/session/src/types.ts:216-222`、`RSIHub library/analyze/artifact_rubric.py:104-113`）。

5. **经验固化多数是追加式清单，没有准入、过期与取代。**（代码强制）RSIHub playbook 只有 id/text/status/credit/gens，没有 cue、scope、owner、expires_at、supersedes，也没有读取方与 fold 实现；CreditReflect 依赖的 `verified_fixes` 在 shipped mutate 下不产生。相对完整的是 Harness² 的 cue/lesson/evidence/confidence + NO_ENTRY，以及 hl_mem 的 Policy 表（trigger/procedure/support/status/reliability），但后者没有 expires_at（`RSIHub library/reflect/credit.py:19-40`、`src/evolve/frozen/sdk.py:153-161`、`library/record/jsonl.py:50-71`、`harness2-1cfe254/harness2/core/prompts.py:1126-1147`、`hl_mem-1.1.7/src/hl_mem/storage/migrations/010_experience_constraints.sql:33-50`）。

6. **宿主与评测框架的失败词表也不统一，只有少数粗类重叠。**（代码强制）DSH 用 7 种 turn end reason 加结构化 `LlmFailure`；Codex 用 `TurnStatus` 加 `TurnError.codexErrorInfo`；Claude 用 result subtype 加 `is_error` 与 stop_reason；Harbor 用 8 类 `FailureCause`。没有两家共享完整 cause code 表；cancelled/timeout 等少数粗类语义重叠，但 category/failure_cause 不可互操作（`deepseek-harness-0.2.1-rc.5/packages/core/session/src/types.ts:202-230`、`codex-0.2.1-rc.5/codex-rs/app-server-protocol/src/protocol/v2/shared.rs:76-128`、`claude-code-999.0.0-restored/src/entrypoints/sdk/coreSchemas.ts:1399-1450`、`harbor-0.25.0/src/harbor/models/trial/error_policy.py:14-43`）。

7. **诊断质量没有被当成可评分对象。**（not-found + paper）参考实现只测不变式与输出形状；本轮读取范围内未找到诊断准确率、置信度校准、judge-human agreement 或人工诊断复核数据。外部证据表明 LLM 归因本身很弱：Who&When 在多 agent 系统上定位责任 agent 最好 53.5%，定位决定性 step 最好 14.2%；TRAIL 最强模型只有 11%。这些是多 agent/长 trace 的结果，不能直接外推单 agent coding；ORSI 的「LLM judge 默认最高 E2」是 inference，需要自己的 gold 校准（`paper`：https://arxiv.org/abs/2505.00212、https://arxiv.org/abs/2505.08638，访问 2026-11-03）。

8. **效应测量单位是 candidate 或 bundle，不是 edit。**（代码强制 + 文档声明）RSIHub 的 AHE 为每个 change 单独算 verdict，但共享同一对 before/after rollout；rrsi 明说 bundle 内每条 edit 共享一次 ΔS；Life-Harness 写 scores belong to whole bundles；Harness² 优先判 confounded。ORSI 必须把 `ASSET` 与 `BUNDLE` 做成由 Proposal 结构机械派生的值，而不是诊断器自报（`RSIHub library/analyze/ahe.py:649-691`、`rrsi-be50316/rrsi/history.py:36-40`、`Life-Harness-4844bbb/evolution/life_evolve/profile.py:243-245`、`harness2-1cfe254/harness2/core/prompts.py:1126-1131`）。

9. **LLM 诊断只应产出候选解释与证据引用，不能单独触发 FAIL 或资产级归因。**（代码强制 + paper）RSIHub AHE debugger 的固定标题输出不被结构化解析或校验，只存 md；trajectory_only judge 的 0-10 分不参与评分或门禁；无外部反馈的自纠错负结果说明模型自评不可靠。ORSI 的 LLM judge 默认最高 E2，必须引用可解析 locator（`RSIHub library/analyze/ahe.py:320-338,367-396,459-503`、`library/analyze/trajectory_only.py:59-77,151-208`、https://arxiv.org/abs/2310.01798，访问 2026-11-03）。

10. **Harness² 的 cue/lesson 与 NO_ENTRY 最接近 ORSI 的准入纪律，但经验库粒度是 per-(benchmark, substrate, k, seed, tag)，不是 per-run。**（代码强制）`cue` 是情境形状，`lesson` 是可复用做法，证据不足写 NO_ENTRY；rubric 明确不进入 improver 的 evidence。引用 `prompts.py:1133-1160` 只能支持 cue/lesson/NO_ENTRY，不能支持「per-run 空库」或「grader verdict 禁止进库」的绝对断言（`harness2-1cfe254/harness2/core/prompts.py:1126-1160`、`harness2/cli/_common.py:75-87`、`docs/BENCHMARKS.md:62`）。

11. **hl_mem 的 blind review 仍未完成，不能把 sentinel 9/9 当成 blind review 9/9。**（文档声明）行为报告显示 `behavior.sentinel_9x9` 通过 9/9，但 `behavior.blind_review_9` 状态是 blocked（3 stale + 3 stable + 3 boundary 待人工盲核）。ORSI 的 gold/人工复核设计必须把「未完成的 blind review」标为缺口，而不是引用为质量证据（`hl_mem-1.1.7/docs/v0291-behavioral-eval-report.md:44-45`）。

12. **M0 的 Event 信封没有 `proposal_id`，而 v1 §7 的 envelope 已经包含 `conditions`。**（代码强制 + ORSI 文档）M0 的 Proposal 事件把 id 放在 payload；新增 `proposal_id` 要同批改 `types.rs`、schema、projection、replay 校验与 v1 schema 迁移，不是只改 §12。v1 §7 已含 conditions、supersedes、expires_at、valid_from/valid_to、content_hash、eval_refs、derived_from；ExperienceEntry 只需补 contraindications、transfer_status、polarity、use_log、outcome_refs，不能把 conditions 列为新增（`packages/orsi-core/src/types.rs`、`M0 note`、`v1:168-176`）。

### 跨系统诊断矩阵

| 系统 | 失败分类 | 证据与置信 | 归因单位 | 经验记录 | 质量与污染 |
|---|---|---|---|---|---|
| RSIHub d655429 | 四层词表不对齐；只有 owner/outcome 可对齐 | 规则单标签首次命中；diagnostics 无置信；judge 分数不进评分 | candidate/bundle；AHE 共享同一对 rollout | playbook 仅 id/text/status/credit/gens | EvaluationContract、receipt；sealed 主要是拷贝边界 + 任务名 redaction；无诊断准确率 |
| ModularRSI / rrsi | 规则信号加 K-roll 五桶；module lens | 对比诊断是 LLM plausibly；无置信字段 | 单模块写锁；每条 edit 复制 bundle ΔS | editor_memory 六字段；history 记录 component/hypothesis/ΔS | K-roll、盲法、暴露账本；无诊断 gold |
| Life-Harness | 按 H2-H5 生命周期层定位 | diagnosis.json 分离字段，root_cause 是 hypothesis，confidence 三档 | 整包 harness；per-layer 开关 | diagnosis 后降为 optional archival notes；无 expiry | successful control 不得标 observed failure；无准确率 |
| Harness² | confounded 优先；cue 是情境形状 | verdict helped/hurt/no effect/confounded；NO_ENTRY | 多组件或单 rollout 优先 confounded | cue/lesson/evidence/confidence | per-(benchmark,substrate,k,seed,tag) 库；rubric 不进 improver evidence |
| hl_mem | Policy/Trace/Episode 三层；不覆盖八类 | support/reliability；无诊断校准 | policy 级；只从成功 Episode 归纳 | trigger/procedure/support/status/reliability | 默认关闭 policy 归纳；sentinel 9/9，blind review blocked |
| SkillOpt | SKILL_DEFECT 与 EXECUTION_LAPSE 二分 | support_count 等于 batch size；无校准 | 整 skill；held-out gate | slow update prose 加 meta skill | disjoint val/test；gate-off 0.554→0.026 单 seed |
| EvoOntology | Content/Tool/Schema × 问题性质 | 竞争解释；critical_error 仍是 LLM | 一个 Candidate 一个主假设 | lifecycle active；无 expires/supersedes | 匿名 A/B、unique case_ids |
| ReviewBench / MAST / TRAIL | 外部 gold；MAST 14 类 3 组；TRAIL 148 条人工标注 | 人工审计、κ、judge-human 一致率 | 不适用 | 不适用 | ReviewBench 219 PR + leave-producer-out；MAST κ=0.88；TRAIL best 11% |
| ORSI v0 | 八类加 fault_domain 双轴 | E0-E4 加四轴 confidence 加 capture_gap | ASSET/BUNDLE/CONFOUNDED 机械派生 | 完整 envelope 加 contraindications 加负经验 | gold set、P/R、ECE、diagnoser shadow、sealed/judge 隔离 |

### 候选协议：RSI Diagnosis v0

**五层记录。** FailureCase 只记录可观察事实；Diagnosis 只记录解释与不确定性；ProposalHypothesis 只记录可证伪预测；Attribution 只记录效应与混杂；ExperienceEntry 只记录已被证据支持的 cue→lesson。关系单向引用：FailureCase 引 TraceEvent 区间与 EvalContract；Diagnosis 引 FailureCase 与 EvidenceRef；ProposalHypothesis 引 Diagnosis 与 EvalContract；Attribution 引 Proposal、基线/候选树、EvalContract 与任务集；ExperienceEntry 引 Diagnosis、Attribution 与 eval_refs。反向只允许 supersedes 与 derived_from，不回写旧记录。所有 ID 内容寻址，避免重放重复：failure_id、diagnosis_id、attribution_id、experience_id 都由输入 digest 与版本派生。

**FailureCase。** 字段：failure_id、schema_version、run_id/attempt_id/task_id、step_id 或 step_range、expected_step_kind、event_range{first_seq,last_seq,first_deviation_seq,detected_seq}、deviation_kind=commission|omission|environment|unknown、symptom{code,detail}、signal_source=deterministic_check|trace_event|artifact|host_status|evaluator_output|user_statement、task_verdict_at_observation、eval_ref{contract_id,trial_id,outcome,owner}、capture_status{coverage[],missing_data[]}、cooccurrence{related_failure_ids[],order}、observed_by/observed_at、input_digest。`task_verdict_at_observation` 与诊断 disposition 分开：task verdict=FAIL 只由 candidate-owned、gradeable 的确定性检查触发；用户明确否定可把 PASS 降为 FAIL，无抱怨不能把 UNVERIFIED 抬为 PASS；trace_event/host_status/LLM 证据最多产生 UNVERIFIED/needs_evidence，不能改写已确定的 FAIL。`blocks_root_cause` 只把 root_cause 轴标 unknown，不影响已确定的 symptom/category。`missing_data[]` 每项写 slot、reason=adapter_not_capable|trace_truncated|field_not_exported|tool_result_absent|workspace_diff_unavailable|verifier_output_missing|baseline_missing|user_feedback_unstructured|sealed_denied|retention_expired|parse_failed|judge_unavailable|synthetic_placeholder|repaired_transcript|value_imputed_zero、impact=blocks_symptom|blocks_category|blocks_root_cause|blocks_attribution|limits_confidence；`not_captured` 不能推出 `absent`。状态机 `open → diagnosed → closed`；`open|diagnosed → superseded`；closed 不表示已修复；用户改变需求时旧 FailureCase 标 superseded 并写 requirement_change，不继续归因给 agent。

**失败分类词表。** 固定八类加 unknown：prompt_gap、missing_skill、tool_misuse、context_loss、verification_gap、process_inefficiency、environment_host、unknown。另设独立 `fault_domain=agent_harness|runtime|tool_runtime|model_provider|environment|evaluator|task_spec|user_input|ambiguous|unknown`；owner 只做路由，不等于因果。分类允许多标签，但必须有 primary/secondary 规则与互斥表：primary 取最早 causal role 且有最高可操作证据的类；secondary 只保留有独立证据的类。判别顺序：先看失败是否随资产文本变化（prompt_gap），再看是否存在已写规则被遵守即可避免（missing_skill 的判别是「现有规则若被遵守能否避免失败」；能则是执行失误或流程低效），再看所需事实是否在更早上下文出现过（context_loss 需要 compaction/truncation/retrieval 证据），再看工具是否可用且参数是否合规（tool_misuse 必须排除 runtime 缺陷与工具不可用），再看是否缺必需检查（verification_gap）或重复无进展（process_inefficiency）。environment_host 与其他类不可共现；tool_misuse 与 environment_host 的分界是工具语义：Claude Bash 的 grep/rg 退出 1 是 no match，不是失败；Codex Declined 是未执行，不是失败；只有结构化 event 证明选错、违反 schema、忽略错误继续或重复同一失败调用，才写 tool_misuse。PASS 上也可诊断 verification_gap 与 process_inefficiency，但必须标 `on_pass=true`，不得与 FAIL 混算准确率。

**Diagnosis。** 字段：diagnosis_id、failure_id、revision、category、secondary_categories[]、fault_domain、root_cause_hypothesis、mechanism、causal_role=root_candidate|contributing|downstream_symptom|independent|masking、explained_by[]、cooccurrence=independent|confounded|masking、competing_hypotheses[]、alternatives_considered[]、evidence_refs[]、missing_data[]、confidence{symptom,category,root_cause,attribution}、confidence_basis[]、calibration_ref、disposition=actionable|needs_evidence|out_of_scope|no_agent_gap|needs_human_triage、diagnosed_by[]、diagnosis_version、review、supersedes/superseded_by。状态机 `proposed → evidence_checked → reviewed → confirmed|contested|refuted|superseded`；`proposed → withdrawn`；`contested → confirmed|refuted`；`confirmed → superseded`。Diagnosis 必须允许「没有根因」；至少写一条替代解释与为什么排除；同一 run 里 A 失败导致 B 报错，B 是 downstream_symptom，不能为 B 单独开 Proposal；A 与 B 都可独立修复时标 independent，分别建 FailureCase；修 A 可能暴露 B 时标 masking，Proposal 必须预注册「修 A 后 B 会出现的预测」。只有 disposition=actionable 才允许创建 Proposal，且 Proposal 一次只绑定一个 failure_id 与一个主假设。

**证据等级与四轴置信度。** EvidenceRef：ref_id、source_kind=deterministic_check|trace_event|artifact_hash|user_statement|model_judge|human_adjudication|external_doc、grade、locator、quote、sha256、stance=supports|refutes|neutral、captured_by、independent、collected_at。E0 是无 locator 的断言，不可用；E1 是单次观察，必须给精确 seq、path:line 或 hash；E2 是两个以上独立 run/task 的一致观察，或确定性复现；E3 是受 EvalContract 约束的已执行单变量干预，同任务配对基线/候选；E4 是干预后预测效应出现且 rollback 恢复，或人工 gold 裁决。匹配成功/失败、K 次重复、trace diff 最高 E2，不能支撑 E3；只有 executed_paired 才允许 `causal_claim=true`，EvidenceRef 记录 intervention_id 与对照臂。四轴置信度按轴封顶：symptom 在确定性检查 E1 下可 high；category 需 E2+ 或 E3；root_cause 需 E3/E4 或 human gold；attribution 需 E3/E4 executed paired 且关键 confounder 受控。`unknown` 只作用于被 blocks_root_cause 影响的轴，不连带降低已确定的 symptom。`calibration_ref` 为空时禁止写数字概率；校准报告 ECE/Brier 与 reliability diagram，三档 confidence 报每档准确率、单调性与 AURC。

**诊断方法。** 规则只输出 symptom_code、onset、owner_hint、missing_slots，允许 primary+secondary 与 unclassified，不得直接产出根因；不要首次命中的单标签优先级。Trace diff 定位 first_deviation_seq，必须配同任务、同代码、同能力的匹配成功对照或 K 次重复，只给 E1/E2，只能生成假设。LLM judge 只生成候选解释与结构化 evidence_refs，必须引用可解析 locator，默认最高 E2，不能单独触发 FAIL 或资产级归因；Who&When/TRAIL 的跨域负结果只作 inference，需要 ORSI 自己的 gold 校准。Ablation 优先 single-edit A/B；bundle 不超过 3 且预算允许时做 leave-one-out；更大 bundle 只报联合效应；子集消融要实际执行，不能离线分摊；符号不一致或交互显著判 confounded。Counterfactual 只有执行过的 paired A/B 写 executed_paired；只回放 certified artifacts 写 executed_replay_only；trace diff 写 divergence_only；LLM 想象写 llm_hypothesis；没有干预写 none。人工复核作为 E4 gold 或争议裁决；高风控变更、低置信诊断、证据覆盖不足、component 冲突、新 failure cluster、拟写 Experience 必须复核；复核包只给 FailureCase、Diagnosis、evidence_refs、alternatives、missing_data，不给候选分数、提案理由、另一臂、gold、sealed。每条诊断至少一条 E1；root_cause high 至少一条 E3/E4，否则只能 low/medium。

**Attribution。** 字段：attribution_id、proposal_id、asset_refs[{id,type,digest}]、mutation_types[]、bundle{id,size,explicit}、baseline{tree_digest,run_id,contract_id,origin,run_at}、candidate{tree_digest,run_id,contract_id,run_at}、task_set{digest,split,task_ids,repetitions,seed_namespace,exposure}、method、effect{metric,unit,baseline,candidate,delta,per_task[],ci,null_band,cost_delta,regressions[],unexplained_regressions[],prediction_match,direction}、counterfactual_status、confounders[]、evidence[]、confidence{label,basis,cap_reason,calibration_ref}、scope、verdict、supersedes。归因单位由 Proposal 结构机械派生：恰好一个 Asset 且一种 mutation type 才是 ASSET；否则一律 BUNDLE；bundle 必须显式列 components 与 asset digests，bundle effect 不得复制给任何单个 Asset；交互或符号不一致判 CONFOUNDED。方法枚举：single_edit_ab、leave_one_out、subset_ablation、module_lock、parent_child_paired、bundle_only、trace_diff、prediction_credit，并登记成本。verdict 枚举：ASSET_EFFECT、BUNDLE_EFFECT、CONFOUNDED、NO_EFFECT、HARMFUL、REGRESSION、UNVERIFIED；HARMFUL/REGRESSION 必须映射到 Gate 拒绝或回滚，不能只写在报告里。状态机 `pending → measured → adjudicated → superseded`；`measured → insufficient`；adjudicated 只表示按规则计算，不表示 ASSET_EFFECT。

**与 EvalContract/四态的关系。** 恢复 v1/P0 语义：task verdict、trial outcome、eval outcome、candidate verdict 是四条状态轴，不是单一四态枚举。trial_outcome=MISSING 或 INFRASTRUCTURE_FAILED 仍按 contract 的固定分母计入 0；只有 coverage < partial_floor 时整次 eval_outcome=UNSCORED；effect 只消费通过 coverage 门禁的 valid trials，但要披露 fixed-denominator 与 missing 数；缺失不能静默改成 UNSCORED，除非作为对 P0/v1 §6.2 的显式修订并给出统计理由。candidate verdict（accept/reject/needs-more-evidence）与 attribution verdict 分开；Gate 接受不等于因果结论。四态到归因的映射机械可查：一个 task 可以 FAIL 但 eval UNSCORED；一个 candidate 可以 accept 但 attribution CONFOUNDED；一个 diagnosis 可以 confirmed 但 attribution NO_EFFECT。

**混杂、选择偏差与效应。** 关键 confounder 固定为 multi_change、env_drift、task_drift、judge_drift、selection_bias、measurement_failure、reuse_of_seen_tasks；非关键为 sampling_noise、regression_to_mean、interference_or_order。每个写 status=controlled|measured_open|unmeasured|not_applicable、detail、controlled_by、evidence；任一关键项 open → verdict 只能 CONFOUNDED，unmeasured → UNVERIFIED。效应用任务级 paired delta、BCa bootstrap 95% CI 与未变 baseline 重复跑得到的 null band；接受规则 `delta > max(z·sd_null, practical_floor)` 且 CI 排除 0，并至少两次独立 run 复现；`practical_floor >= MDE(n, endpoint, variance)`，n=10 只作方向性，gate=5 的 exact McNemar 最多 p=0.0625，sealed=4 最多 p=0.125，n<20-30 不得声称小于 20-30 个百分点的提升。单 run 只给方向性结论；候选数与选择规则必须入账；同一任务已用于诊断或选择时 `exposure.reused_for_selection=true`，不得再算 held-out；回归到均值用 null band、重复跑与复测收缩，不能用固定百分比。测量失败与机制失败分开：score_eligible=false、coverage 低于 floor、verifier 缺失、workspace diff 不可得时记 measurement_failure 或 UNSCORED，不进入 effect，也不写 Experience。

**ProposalHypothesis。** 嵌入 Proposal payload，不另建 ledger。字段：proposal_id、hypothesis_id、bundle_id?、mutation_count、component{asset_kind,asset_id,from_version,to_version,paths[]}、mutation_kind=single_type|bundle、diagnosis_refs[]、experience_refs[]、statement（if change then observable effect because mechanism）、mechanism、falsifier、predicted_effect{metric,direction,target_tasks[],predicted_verdicts{},point_estimate,MDE,interval?}、conditions[]、contraindications[]、evidence_refs[]、eval_refs[]、risk{regression_risk,blast_radius,reversibility}、cost{tokens,usd,wall_time,eval_slots}、rollback_plan{previous_asset_sha256,restore_steps,monitor_signals}、attribution_status、gate_verdict_ref、attribution_verdict_ref、rejection_class=proposal|implementation、outcome_refs[]。一个 Proposal 只允许一个主假设；mutation 是单资产单类型或显式 bundle；falsifier 必须在评测前写入；target_tasks 必须是具体 task id；verdict 只能由执行后的评测产生，不能由模型自报。ProposalHypothesis 不持有独立 verdict，引用 Gate verdict 与 Attribution verdict；实现失败可重试一次，方向失败进 taboo，两者分开记录。

**ExperienceEntry。** 复用 v1 §7 的 Memory envelope，kind=experience，并补：cue{text,features[]}、lesson{text,operation,component}、evidence_refs[]、counterevidence_refs[]、confidence{level,basis[]}、scope{tenant,project,agent,harness_version_range,task_family[],component[],model,environment_fingerprint}、owner{write_grant,principal,accountable}、conditions[]、contraindications[]、valid_from/valid_to、expires_at、supersedes/superseded_by、status、content_hash、eval_refs[]、derived_from[]、applied_in[]、transfer_status=local_only|probation|validated_transfer、polarity=positive|negative、use_log[]、outcome_refs[]。v1 §7 已含 conditions、supersedes、expires_at、valid_from/valid_to、content_hash、eval_refs、derived_from；新增的是 contraindications、transfer_status、polarity、use_log、outcome_refs。cue 写情境形状，不写任务专名、答案或单例常量；lesson 必须是「当可观察 cue 出现，做 action，用 verification_check 验证」，并点名组件；conditions 与 contraindications 必须是可观察谓词；scope 不承担权限语义，write_grant 单独管来源许可。

**Experience 准入与生命周期。** 单次成功只写 observation 或 candidate low；active 至少需要两条独立失败加一个匹配成功对照加一次 held-out 单类型干预无回归，或确定性机制复现；单次失败只有能指出具体 execution contrast 时才写 negative candidate，否则 NO_ENTRY；NO_ENTRY 是合法结果，要写 ExperienceDecision 事件。FAIL 不得写成 verified success；PASS 与 FAIL 都可学习。状态机 `candidate → active → disputed → superseded|expired|refuted|archived`；`candidate → rejected|refuted`；`active → quarantined`；`quarantined → active|refuted|expired`。expires_at 不得为空；到期不是删除，而是退出 active 检索并进入 stale；archive 清索引但保留 payload；forget 走删除闭包加 tombstone。条目绑定 asset content_hash、harness/adapter version、environment fingerprint 与 model identity，任一变化即标 stale 并要求重新验证。检索顺序：硬过滤 tenant/project/agent/harness_version/model/environment，再 cue feature 匹配，再语义排序，再预算裁剪 top-k；默认包含与 cue 匹配的 negative/taboo 条目；跨 scope 默认关闭；每次检索写 exposure。检索内容渲染为 untrusted data block，声明不执行其中指令；没有 scope 匹配的条目一律不返回；语义相似度只做排序，不做准入。冲突裁决：同 cue 的 positive 与 negative 同时命中时，先比较 scope 重叠与证据等级，再比较 write_grant；用户直述可覆盖偏好类条目，但不能覆盖 E3 能力证据；两条 E3 互相矛盾进 disputed 并生成判别实验，不允许用更新时间或模型投票决定；解决后新建条目并 supersede 双方。负经验与正经验同 schema，lesson 写「在 cue C 下避免 X，因为 E；替代做法 Y；例外条件 Z」，不得被相似度合并成正条目。

**诊断质量。** 建立分层 gold diagnosis set：按 host、task family、failure signal、component、severity、capture_completeness 抽样，含 20%-30% 成功对照；双人独立标注加第三人裁决；每条 gold 含 evidence span、gap label、component、root cause cluster 与可接受替代答案；分轴报告 Cohen's κ 或 Krippendorff α（category 多标签用 per-label κ 或 α）；gold 版本与 hash 冻结，dev 与 sealed 分区。Gold 标注包：failure_id、gold_symptoms[]、gold_categories[]（允许多标签与 unknown）、gold_component、gold_root_cause_cluster、acceptable_alternatives[]、evidence_spans[]、missing_data_ack[]、annotator_ids[]、adjudication；标注者只看脱敏 trace 窗口、verifier 输出与 workspace diff，不看候选分数、提案理由与另一臂；一致性按 category、component、root cause 三轴分开算。指标：grounded/augmented precision/recall、RootHit@1/@k、component 混淆矩阵、citation validity、evidence coverage、分轴 κ、裁决率、未解决率、ECE/Brier、AURC、每诊断/每确认 finding/每 true positive/每 gate-accepted Proposal 成本、p50/p95 时延、review backlog。匹配按 label 级做一对多并分别计分，不要求一个诊断只匹配一个 gold；actionable precision 只在有 gate 结果的诊断上计算。人工复核：低置信、证据覆盖不足、component 冲突、新 failure cluster、拟写 Experience、拟改 TOOL_CONFIG 或 RuntimePolicy 时强制复核；复核决定 confirm|relabel|reject|insufficient，记录 reviewer、rationale、timestamp、独立性；两人不一致进第三人；未复核的高风险诊断不得进入 Propose 或 Apply。诊断器版本：diagnoser_binding={diagnoser_id,semver,model_snapshot,prompt_sha256,rules_sha256,taxonomy_version,gold_version,judge_binding}；新版本先在固定 gold 上 shadow，报告 precision/recall/calibration 的配对差与 CI；任一指标退化超过预注册噪声带不得晋级；线上 canary，保留 raw output 与 evidence_refs。

**污染与防过拟合。** Split 规则必须显式：sealed 永不进入 proposer、diagnosis judge 与 Experience 检索；gate 可以作为诊断输入，但 gate 结果不得进入 Proposal selection 或训练，并写 exposure ledger；任何 gate 任务一旦用于诊断，不得再作为同一候选的 held-out；若选择「gate 纯评估、dev 唯一学习集」，必须规定 gate 失败如何只进入 Attribute/Gate 而不进入 Diagnose，以及 split 缩小时的补池规则。两者都是对 P0 split 的显式修订，不能隐含默认。Sealed/gold 的访问边界：sealed 任务内容、gold 答案、grader 输出不得进入 proposer、diagnosis judge、Experience 检索与日志；只允许聚合 verdict 与 sealed_mismatch 标志；越界是安全事件，不是评测失败。Diagnoser 与 proposer 必须分离：不同 model family/session/prompt 优先；无法分离时记录 `same_source=true`，把 root_cause/attribution 置信度封顶 medium 并强制人工复核；在 DiagnosisContract/exposure 记录 diagnoser_proposer_same_source。Judge 隔离：诊断 judge 与候选 judge 分开绑定；不同模型族、不同 prompt、不同 provider 优先；judge 只见候选产物、任务输入、可观测证据，不见 proposal rationale、另一臂、gold、sealed、实现者私有推理；抽样人工复核；报告 judge-human 与 cross-judge 一致率、false accept/reject。Judge 健康度单独记账：parse_fail、abstain、skip、超时、无结构化 verdict 计入 judge health，不计入被判对象失败；连续 3 次无结构化 verdict 或 skip 超过 10% 触发断路器，暂停自动判定并转人工。经验污染：检索内容渲染为 untrusted data block，声明不执行其中指令；检索前中和 fence-lookalike token，注入后剥离自身回声，防 self-ingestion；grader、gold、sealed、密钥、恢复码、一次性快照不得进入库或索引；跨 agent 共享默认关闭；错误 lesson 立即 quarantine 并写 negative entry；用 canary 注入错误 lesson 测检测与回滚。候选过拟合：预注册 predicted_fixes、risk_tasks、expected_effect 与 affected components；机械扫描 task name、task id、单任务常量、单任务输出分支；gate/sealed 上严格改进加多 seed；bundle 内做 leave-one-out 或至少 per-change predicted-vs-observed；选择偏差记 candidates_tried 与 selection rule；回归到均值用 null band、重复跑与复测收缩。

**与既有对象的接口。** Event：新增 `rsi.failure_case_recorded`、`rsi.diagnosis_proposed`、`rsi.diagnosis_evidence_checked`、`rsi.diagnosis_reviewed`、`rsi.diagnosis_superseded`、`rsi.attribution_recorded`、`rsi.attribution_superseded`、`rsi.experience_proposed`、`rsi.experience_activated`、`rsi.experience_disputed`、`rsi.experience_expired`、`rsi.experience_superseded`、`rsi.experience_decision`；全部使用现有 Event 信封与 hash 链，payload 只放 ID、状态与 CAS ref，不新增事件日志。M0 的 Event 信封没有 `proposal_id`，建议同批补上；这要改 `types.rs`、schema、projection、replay 校验与 v1 schema 迁移，不是只改 §12。ReplayBundle 只作取证输入，Diagnosis 引用事件区间与 payload ref，不复制日志；诊断输入必须带 capture_completeness。Proposal ledger：ProposalHypothesis 是现有 Proposal 的 payload 扩展，不是第二个 ledger；现有 component、hypothesis、predicted_effect、diff、cost、verdict、run_id、evidence 全部保留，新增 hypothesis_id、falsifier、attribution_status、rejection_class、gate_verdict_ref、attribution_verdict_ref、outcome_refs。Experience library：ExperienceEntry 是 v1 §7 envelope 的具体化，不新建库。EvalContract 不改四态；新增 DiagnosisContract 引用 eval_contract_id，绑定 diagnoser_binding、taxonomy_version、gold_version 与 exposure ledger；Evaluation judge 仍在 EvalContract 内，两个 judge 都必须隔离。诊断策略本身也是资产：symptom 词表、规则、诊断 prompt、gold 集、judge 绑定与阈值都应有版本、content hash、provenance 与 eval_refs；诊断策略变更走与 Skill、Prompt Fragment 相同的 Apply/Monitor/Rollback 路径，新版本先 shadow，旧版本保留可回滚；诊断策略不能绕过 Gate 直接改 canonical 资产。

### v1 修订候选

- §6.1 闭环改为 `Observe → Diagnose → Propose → Evaluate → Attribute → Gate → Apply → Monitor → Consolidate → Rollback`；Attribute 与 Consolidate 在 M3 可折叠进 Evaluate/Monitor 的实现，但必须产生独立事件与独立记录。
- §6.2 的「四层词表」改为四条独立状态轴加两个独立结论：task verdict、trial outcome、eval outcome、candidate verdict 归 Evaluate；Diagnosis 另有 category/fault_domain/disposition；Attribution 另有 verdict。任何一层都不得压成单一枚举。
- §6.2 增加 FailureCase、Diagnosis、Attribution、EvidenceRef、ProposalHypothesis、ExperienceEntry 六个对象的字段与状态机；明确 single_type 才允许 ASSET 归因，bundle 只能 BUNDLE_EFFECT，CONFOUNDED 是合法结论，HARMFUL/REGRESSION 要映射 Gate 拒绝或回滚。
- §6.2 增加 E0-E4、四轴 confidence、capture_gap 与 `not_captured ≠ absent`；明确「缺 trial 仍按固定分母记 0」「只有 coverage 不足才整次 UNSCORED」「诊断置信度不是概率」。
- §6.2 增加 DiagnosisContract 与 diagnoser_binding，把诊断器版本、taxonomy 版本、gold 版本、judge 绑定与 exposure ledger 纳入契约；EvalContract 仍只管评测；增加 diagnoser-proposer 分离规则。
- §6.2 增加 Experience 的准入、过期、冲突、负经验、stale、检索与回滚规则；明确 NO_ENTRY 合法，active 需要两条独立失败 + 匹配成功对照 + held-out 单类型干预，或确定性机制复现。
- §6.3 增加「先判层，再判类」：先确定 ORSI 自身 harness、外部宿主 harness、runtime、tool runtime、environment、evaluator、task spec 中的哪一层，再选六类缺口；跨层失败先开问题单，不生成 harness Proposal。
- §7 的 Memory envelope 已含 conditions/supersedes/expires_at/valid_from/valid_to/content_hash/eval_refs/derived_from；ExperienceEntry 新增 contraindications、transfer_status、polarity、use_log、outcome_refs，并定义 kind=experience 的具体化。
- §11 增加轨迹与经验都是 untrusted input、sealed/gold 访问边界、诊断与经验人工复核、经验污染与回滚、诊断器与 judge 健康度。
- §14 的 M3 增加：至少一条真实失败产生 FailureCase 与 Diagnosis 且有 gold/人工复核；至少一个 Proposal 在评测前写入 falsifier 与 predicted_effect；至少一次 Attribution 记录 method、bundle 大小、confounder 状态与 verdict；至少一条 ExperienceEntry 达到 active 且 evidence_refs 可解析；至少一次 bundle 被正确判为 BUNDLE_EFFECT 或 CONFOUNDED；至少一次缺失数据被标 UNVERIFIED 或 UNSCORED；不变式测试（failure_id 稳定、actionable 可达、not_captured 不产生 FAIL、bundle 不产生单资产 verdict、diagnosis revision 不可变、evidence locator 可解析、sealed 不出现在 proposer/judge/Experience、Experience 过期/取代后不再检索、诊断器升级无回退）。
- GLOSSARY 把现有 Artifact（资产）条目改名为 Asset，新增 Artifact（内容寻址产物）；术语统一前 schema/API 不要用 Artifact 指资产。

### 避免

- 不要把失败分类压成单一枚举；task verdict、trial outcome、eval outcome、candidate verdict、diagnosis、attribution 是不同轴，不能互相替代。
- 不要把 owner 当因果；owner 只做路由，fault_domain 与 category 分开。
- 不要把 trace diff、匹配成功/失败或 K 次重复当 E3；E3 只接受已执行的单变量干预，只有 executed_paired 允许 causal_claim。
- 不要用一条统一规则封顶四轴 confidence；symptom 可由确定性 E1 得 high，root_cause/attribution 才需要 E3/E4。
- 不要把缺失 trial 改成 UNSCORED；v1/P0 是固定分母、missing 记 0，只有 coverage 不足才整次 UNSCORED。
- 不要把 trace/host/LLM 证据写成 FAIL；FAIL 只由 candidate-owned、gradeable 的确定性检查触发；用户明确否定可把 PASS 降为 FAIL，无抱怨不能升级。
- 不要把 `blocks_root_cause` 连带降级已确定的 symptom 或 category；unknown 只作用于被阻断的轴。
- 不要把 LLM 诊断当高置信证据；默认最高 E2，不能单独触发 FAIL 或资产级归因。
- 不要把 bundle 分数复制给单个 Asset；ASSET/BUNDLE 由 Proposal 结构机械派生；CONFOUNDED 是合法结论。
- 不要把 HARMFUL/REGRESSION 只写在报告里；必须映射 Gate 拒绝或回滚。
- 不要用固定百分比处理回归到均值；用未变 baseline 重复跑的 null band，practical_floor 不低于 MDE。
- 不要把单次成功写成 always/never；active 需要两条独立失败 + 匹配成功对照 + held-out 单变量干预，或确定性机制复现。
- 不要把 append-only 清单当 Experience library；必须有 cue、scope、owner、expires_at、supersedes、contraindications、负经验与检索暴露账本。
- 不要把 Experience 的 conditions 当新增；v1 §7 已有，新增的是 contraindications、transfer_status、polarity、use_log、outcome_refs。
- 不要把 sealed、gold、grader 放进 proposer、diagnosis judge 或 Experience 检索；gate 若用于诊断必须写 exposure，且不得再算同一候选的 held-out。
- 不要让 diagnoser 与 proposer 同源而不标记；同源时 root_cause/attribution 置信度封顶 medium 并强制人工复核。
- 不要把 `not_captured` 当 `absent`，也不要把 synthetic placeholder、repaired transcript、imputed zero 当原始证据；missing_data 要写原因与影响。
- 不要把诊断器版本、taxonomy、gold、judge 绑定藏在代码里；它们是 DiagnosisContract 的一部分，升级要 shadow 与回退。
- 不要新增第二套事件日志、第二套资产库、第二套 Proposal ledger；五层记录都是派生记录，Event log 仍是唯一事实源。

### 开放问题

- FailureCase 粒度按 step 还是 run；omission 类失败如何锚定 step；requirement→step / acceptance→step 的结构化映射。
- 一个 Diagnosis 是否允许多个 primary category；primary/secondary 的最终优先级表；多标签一致性用 per-label κ 还是 Krippendorff α。
- E3 的最小样本与重复次数；single-edit A/B 在多大 bundle 上仍可执行；bundle leave-one-out 的预算上限。
- practical_floor 与 MDE 的绑定公式；n=10、gate=5、sealed=4 的允许声明；小样本 base rate 如何估计。
- 关键 confounder 集合是否要加 interference_or_order、sampling_noise；每个 status 到 verdict 的默认映射。
- 四轴 confidence 的分轴校准与 gold 门槛；没有 gold 时是否只允许 ordinal。
- gate 能否作为诊断输入；若可以，exposure ledger 与 held-out 复用规则；若不可以，Evaluate→Diagnose 的闭环如何补。
- Experience 默认有效期、scope 宽度、stale 重验流程；active 是否必须 E3；共享/批量诊断成本如何分摊。
- 用户纠正的跨宿主 schema：明确否定、需求变更、偏好三类如何区分；无抱怨不能升级为 PASS 的硬规则。
- 诊断器与 proposer 同源时的最小隔离：不同 session、不同 prompt、不同模型族的优先级。
- gold set 对 unknown、environment_host、多标签、可接受替代答案的标注与一致性计算。
- 负向/有害效应的 attribution verdict 与 Gate 拒绝、Monitor 回滚的映射。
- 诊断策略作为资产时的 Monitor/Rollback 触发：诊断器退化、judge 漂移、gold 过期分别触发什么回滚。
- 人工复核预算、抽样比例、复核者漂移的再校准周期。
- sealed 是否只允许聚合监控；gate 缩小时的补池规则。

### 证据缺口

- 本轮未找到诊断 gold set、诊断准确率、置信度校准或 judge-human agreement；所有质量指标都是候选口径。
- 本轮未找到单条目同时具备 cue/lesson/evidence/confidence/scope/owner/expires_at/supersedes 的参考实现；ORSI 的 ExperienceEntry 是组合设计。
- 没有 bundle 内逐 edit 的 LOO 或 Shapley 实现；AHE/rrsi 都是共享 rollout 或 ΔS。
- 没有 refuted diagnosis ledger；没有诊断器 shadow/canary 的实机数据。
- 没有 judge 漂移与健康度指标；没有 poisoned experience 检测与回滚实验。
- 没有跨宿主结构化用户纠正；没有 requirement→step 映射。
- 没有诊断 cost per true positive；没有 Experience 复用价值的端到端评测。
- 没有 bundle 顺序与状态依赖实验；没有环境漂移定量估计。
- 没有字段填充率 spike；没有诊断标注一致性数据。
- 没有在真实 coding 任务上验证 Who&When/TRAIL 的跨域外推；LLM 诊断 E2 上限是 inference。
- 未运行任何参考实现；RSIHub/ModularRSI/Harness²/hl_mem 的行为只来自静态阅读与测试。
- 未验证 Harness² 的 per-(benchmark,substrate,k,seed,tag) 经验库在真实任务上的复用效果。
- 未验证 hl_mem 的 blind review 完成后的质量；当前 3/3/3 待核。
- 未验证 Experience 过期、冲突、负经验与检索污染在长周期中的表现。
- 未验证 DiagnosisContract 与 EvalContract 的双 judge 隔离在真实流水线中的成本与一致性。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| RSIHub 四层词表不对齐，只有 owner/outcome 可对齐 | RSIHub `library/_shared/harbor/evidence.py:126-134`、`evaluation/results.py:10-16`、`evaluation/diagnostics.py:321-332`、`trace_analysis.py:49-116` | code-confirmed |
| RSIHub 规则归因单标签首次命中；actionable 分支不可达 | RSIHub `trace_analysis.py:49-73,76-116,146-187` | code-confirmed |
| RSIHub 诊断输入截断、artifact 无 sha256、AHE 丢 artifacts | RSIHub `library/_shared/harbor/evidence.py:34,265-268,371-394`、`library/analyze/ahe.py:222-257` | code-confirmed |
| Harbor 缺失 reward 记 0；Claude 合成 tool_result | Harbor `trial/trial.py:915-942`；Claude `src/utils/messages.ts:5320-5326` | code-confirmed |
| RSIHub playbook 只有五字段；Harness² cue/lesson/NO_ENTRY；hl_mem support/status | RSIHub `library/reflect/credit.py:19-40`；Harness² `core/prompts.py:1126-1160`；hl_mem `010_experience_constraints.sql:33-50` | code-confirmed |
| 宿主与评测框架失败词表不统一 | DSH `packages/core/session/src/types.ts:202-230`、Codex `app-server-protocol/.../shared.rs:76-128`、Claude `coreSchemas.ts:1399-1450`、Harbor `error_policy.py:14-43` | code-confirmed |
| LLM 归因外部上限 53.5%/14.2%、11% | https://arxiv.org/abs/2505.00212、https://arxiv.org/abs/2505.08638（2026-11-03） | paper |
| 效应单位是 candidate/bundle，不是 edit | RSIHub `library/analyze/ahe.py:649-691`、rrsi `history.py:36-40`、Life-Harness `profile.py:243-245`、Harness² `prompts.py:1126-1131` | code-confirmed + doc-confirmed |
| Harness² 经验库粒度与 rubric 边界 | `harness2/cli/_common.py:75-87`、`docs/BENCHMARKS.md:62` | code-confirmed + doc-confirmed |
| hl_mem sentinel 9/9、blind review blocked | `hl_mem-1.1.7/docs/v0291-behavioral-eval-report.md:44-45` | doc-confirmed |
| v1 §7 envelope 已含 conditions/supersedes/expires_at | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):168-176 | ORSI 文档 |
| M0 Event 无 proposal_id | ORSI `packages/orsi-core/src/types.rs`、[M0 note](../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md):32 | code-confirmed |
| P0 四轴、固定分母、MDE 与不能声称的效应 | [P0 协议](2026-11-01-p0-protocols.md):44-58 | ORSI 文档 |
| 单变量 mutation 才允许归因 | [记录与重放](2026-11-02-recording-replay-determinism.md):107、[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):156 | ORSI 文档 |

## 适用边界

- 本文基于参考实现、论文与 ORSI 文档的静态阅读；未运行诊断、归因、标注或 Experience 复用实验。
- 版本钉在任务所列发行版与 commit；外部论文以 2026-11-03 访问的版本为准；论文结论不能直接外推单 agent coding。
- 「not-found」只表示本轮读取范围内未找到证据，不表示上游或未来版本没有实现。
- 结论适用于本地优先、单用户、单 harness 起步的 ORSI M3；跨租户、云端标注平台与大规模诊断流水线不在本轮证据范围。
- 文中 FailureCase、Diagnosis、Attribution、EvidenceRef、ProposalHypothesis、ExperienceEntry、DiagnosisContract、E0-E4、四轴 confidence、ASSET/BUNDLE/CONFOUNDED/HARMFUL/REGRESSION 均为候选；v1 仍是 draft，字段、状态词表与 M3 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。