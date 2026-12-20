# RSI M3 本地 RSI 闭环实施规格：从 FailureCase 到 Rollback

Type: plan
Status: draft
Updated: 2026-12-20

一句话说明：把 M2 的 EvalContract/EvalReport 与 RSI 诊断、技能/经验、事故审计接成一条本地单用户闭环：一次真实失败如何变成可证伪提案、冻结评测、归因、Gate、受控 Apply、Monitor 与 Rollback；本文是实施规格，不是已实现能力。

## 0. 决策摘要

- M3 是本地单用户 RSI 闭环，不是独立服务；每次改进是普通 Task，所有状态写入同一条 Event 链，不新建 RSI 日志、Proposal ledger 或 Experience store。
- 四权分离：Proposal 被接受、Gate 通过、Attribution 成立、EffectClaim 成立互不推导。Gate 通过只表示可进入采用流程；adopted 还需独立 ConfirmationReport、full_confirm GateDecision 与本地 ApprovalGrant；EffectClaim 只能从 Attribution/EvalReport 派生。
- 拆成 M3a 与 M3b。M3a 是协议/状态机 plumbing（M3.0-M3.4），退出只要求 schema、状态机、幂等、审计、负例与 UNSCORED，不要求 adoption/EffectClaim；M3b 是真实闭环（M3.5-M3.7），依赖 M2 的 10 条池、EvalContract/EvalReport 与 ApprovalGrant 签发，以及 M2x 的 Grant 消费、四 PEP typed denial 与 Verified sandbox；M2 或 M2x 未交付时只能停在 M3a 或 probation。
- M3 硬依赖 M2 已冻结的 TaskCard/EvalContract/EvalReport/PAP/SplitManifest/ExposureLedger/SealedAllowlist/VerifierSpec/JudgeSpec 与 ApprovalGrant；M3.0 不重定义这些对象，只引用。M2 spec 未冻结时，M3a 用 fixture，不能声称证据；M2x 未完成时，M3b 的 Apply 只能到 staged/probation。
- M3 不拥有 Incident。security block 在 M2/M3 Incident 未实现时返回 `CapabilityUnavailable`，不得声称 fail-closed 安全门；Incident/ForensicBundle/Custody/Postmortem/legal hold/key custody 按事故研究另行 scope-change，不进 M3 核心。
- M3 不引入多智能体、跨宿主、TransferReport、certified_for_host、InstallLedger 全量、RevocationSnapshot、团队 PrincipalDirectory/quorum/SoD、auto-adopt/auto-share、完整分发。
- 成本维只用 M1 的 Tokens/WallMs 做预注册非劣检验；USD 成本标 `UNVERIFIED`，GateDecision 记 `COST_UNVERIFIED`，不得写 0 或 cost/success；token/wall 非劣即可过成本维，但不能声称成本效率。
- 不可变记录与状态投影分离：FailureCase/Diagnosis/Attribution/AssetRevision/ExperienceRecord/EffectClaim/ApplyRecord 是内容寻址 payload；status/review/verdict/use_log/outcome 是 `*State` 投影或结果值，追加状态不改 record hash。
- 单用户只有一个 human principal，只能 self_attested；Gate 与 Apply 是两次独立人类动作，L2 冷却、L3 显式 plan_hash 二次确认；headless ask 无 answerer 退 4，never 拒绝，无人值守只产 draft。
- 90 天按 2 到 3 名 Rust 工程师：1-2 周 M3.0；3-4 周 M3.1；5-6 周 M3.2；7-8 周 M3.3；9-10 周 M3.4；11-12 周 M3.5/M3.6 并行；13 周 M3.7 与 exit review。1 到 2 人只保留 M3.0-M3.4；M2 未就绪时 M3.5 只做 staged/probation fixture，不进入 M3b。

## 1. 范围

### 1.1 M3a 与 M3b

| 桶 | 内容 | 退出 |
|---|---|---|
| M3a plumbing | M3.0 词表/事件/schema v4（从 M2 的 v3 升级）/registry；M3.1 Observe；M3.2 Diagnose/NO_ENTRY；M3.3 Propose/GatePre；M3.4 Evaluate/Attribution fixture | schema/状态机/幂等/审计/负例；至少 1 FailureCase、1 Diagnosis、1 Proposal/Contract、1 EvalReport（SCORED 或 UNSCORED）；若有 SCORED，1 Attribution（可 UNVERIFIED），否则 Attribution 标 not_run；不要求 adoption/EffectClaim |
| M3b evidence | M3.5 GateFinal/Grant/Apply；M3.6 Monitor/Consolidate；M3.7 Rollback/Exit | 依赖 M2 的 10 条池、EvalContract/EvalReport 与 ApprovalGrant 签发，以及 M2x 的 Grant 消费、四 PEP 与 Verified sandbox；P2 或 confirmation 达到预注册 MDE；至少 1 次 probation/adopted、1 次 Monitor、1 次 Rollback；否则只能停在 probation，不得声称 M3 完成 |

- M3a 的 P1 只用于 plumbing；不得用 P1 正 verdict 生成 EffectClaim 或 adopted。
- M3b 若没有独立 confirmation 池（至少 10-20 条新任务，与 train/gate/sealed 互斥），adoption 只能到 probation；M3.7 不得把 P1/BUNDLE_EFFECT/CONFOUNDED 当真实改进证据。
- 真实闭环的证据要求：P2（30-60 条）或独立 confirmation + 预注册 MDE + 两次独立 run；否则只写 direction-only，不得写 adopted/EffectClaim。

### 1.2 非目标

- 不做多智能体、跨宿主迁移、TransferReport、certified_for_host、团队 Claim。
- 不做 InstallLedger 全量、BundleManifest/签名分发、RevocationSnapshot、跨主机 custody。
- 不做团队 PrincipalDirectory/quorum/SoD、Tenant 分区、团队审批。
- 不做 Incident/ForensicBundle/CustodyEvent/NotificationRecord/ReportingObligation/Postmortem/legal hold/key custody；这些按事故研究另立 scope-change。
- 不做 auto-adopt/auto-share、跨 scope 检索、公开市场。
- 不做 PriceBook/成本账本；USD 成本只标 Unaccounted/UNVERIFIED。
- 不做 daemon；Monitor 只能下次命令扫描 + 本地日志，不承诺 armed watch/dead-man/24x7。
- 不做 second EvalContract/EvalReport/ApprovalGrant/Experience store/Proposal ledger。
- 2026-12-20 吸收外部文章概念不改变本范围：durable runtime、多智能体 Router–Worker、Brain–Hands、Knowledge Wiki、CUA adapter 仍不是 M3 实现目标；仅作为后续 scope-change 设计输入（见 [微信文章吸收计划](2026-12-20-wechat-absorption-plan.md)）。

### 1.3 M2 前置

M3.0 开始前必须冻结 M2 implementation spec：TaskCard、EvalContract、EvalReport、PAP、SplitManifest、ExposureLedger、SealedAllowlist、VerifierSpec、JudgeSpec、ApprovalRequest/Decision/Grant。M3 只引用，不重定义。M2 未冻结时，M3a 可以用 fixture 跑 plumbing，但不得生成 EffectClaim/adopted，也不得声称 M3b。

## 2. 架构与权威

- Kernel：事件 v2、schema v4（M2 v3 的增量）、event_registry、未知事件 fail-closed、状态机、CAS、投影与 state_digest_v4、ApprovalRequest/Decision/Grant、BudgetAuthority、LeaseAuthority、security/detected 投影（若 M2 已提供）；不调用模型、不执行候选脚本。
- Runtime：RSI Task 的 Planner/Executor、TraceEvent 归一、Diagnose/Propose、Eval driver、Attribution 计算、Apply/Rollback journal、Monitor 惰性扫描、Consolidate 索引；不直接打开 SQLite。
- Evaluator：M2 的测量仪器层，M3 只消费 TaskCard/EvalContract/PAP/SplitManifest/ExposureLedger/SealedAllowlist/VerifierSpec/JudgeSpec/EvalReport；不重建第二套 EvalContract。
- Asset：AssetRevision（不可变版本）、AssetAdmission（采用投影）、ApplyRecord/ApplyState（文件级执行/回滚）；Experience：ExperienceRecord（不可变）、ExperienceState（投影）、ExperienceDecision、RetrievalExposure、EffectClaim。
- CLI：统一 envelope、退出码 0/1/2/3/4/5/130/143、--dry-run、--idempotency-key；写操作显示 canonical display descriptor 与 action_digest。
- 事件信封只引用 M1 Event v2；M3 专用 incident_id/asset_id/revision_id/experience_id/effect_claim_id/retrieval_id 放 payload refs，不提升到信封；payload_version 的权威在 event_registry，不在信封。新增事件先登记 payload_version/min_envelope/effect/scope；未知事件 `UnsupportedEvent`。
- 同步屏障只有 EvalReport sealed、ApprovalGrant issued、Apply commit、Rollback commit；trial、审批等待、Monitor 窗口、Consolidate 索引异步；事务与 lease 不跨等待。

## 3. 对象模型：不可变记录与状态投影

| 对象 | 不可变 payload | 状态投影/结果 |
|---|---|---|
| FailureCase | failure_id、run/attempt/task、step/event_range、deviation_kind、symptom、signal_source、task_verdict_at_observation、eval_ref、capture_status、cooccurrence、input_digest | FailureCaseState open→diagnosed→closed/superseded；closed 不代表修复；logical_failure_key 支持复发聚类 |
| Diagnosis | diagnosis_id、failure_id、revision、category/secondary、fault_domain、root_cause_hypothesis、mechanism、causal_role、alternatives、evidence_refs(E0-E4)、missing_data、四轴 confidence、disposition(actionable/needs_evidence/out_of_scope/no_agent_gap/needs_human_triage)、diagnosis_contract_ref、supersedes | DiagnosisState proposed→evidence_checked→reviewed→confirmed/contested/refuted/superseded；proposed→withdrawn；contested→confirmed/refuted |
| ProposalHypothesis | hypothesis_id、statement、mechanism、falsifier、predicted_effect、target_tasks、conditions/contraindications、risk、cost、rollback_plan、mutation_kind(single_type/bundle)、bundle components、diagnosis/experience refs、candidate_revision_refs、contract_planned_ref、content_origin/taint | ProposalStatus draft→evaluating→approved/rejected→applied→rolled_back；Gate/Attribution/EffectClaim 独立，不写回 payload |
| EvalContract | M2 冻结对象；M3 只引用 | EvalState pending→running→scored/unscored/invalidated/superseded；frozen 只新建版本，不改 amended；eval/aborted 映射 invalidated/unscored |
| EvalReport | M2 唯一证据；sealed 不可变 | 五轴、coverage、cost、deviations、decision、report_sha256 |
| Attribution | attribution_id、proposal_id、asset_refs、mutation_types、bundle、两臂、task_set/exposure、method、effect/CI/null band/regressions/prediction_match、counterfactual_status、confounders、verdict、supersedes | AttributionState pending→measured→adjudicated/insufficient→superseded；adjudicated 不等于 ASSET_EFFECT |
| GateDecision | decision_id、proposal_id、eval_report_id、attribution_id、phase(preliminary/confirmatory)、policy_version、risk_class、verdict(pass/provisional/full_confirm/reject/needs_more_evidence)、reason_codes、confirmation_report_ref(optional)、budget_settlement_ref | immutable result；不写 ProposalStatus/AssetAdmission；approval_request_ref 可空，Grant 不在输入 |
| Approval | Request（证据）→Decision（意图）→Grant（能力）；Grant 绑定 principal/action_digest/plan_hash/revision/tool/capability_set_hash/isolation_profile/policy/scope/expiry/max_uses/nonce | Request requested→decided/expired/cancelled；Grant issued→consumed/expired/revoked；approval/revoked/grant_expired 事件 |
| AssetRevision | asset_id、asset_kind、revision_id、skill_manifest/content/interface digest、files、permissions、targets、provenance、license、content_origin/taint；不含 eval_refs/claims/exposure | immutable；状态由 AssetAdmission/分发投影 |
| AssetAdmission | admission_id、revision_ref、scope、gate_decision_ref、approval_grant_ref、confirmation_report_ref、apply_record_ref、rollback_ref、admission_status | staged/probation/adopted/rejected/failed/deprecated/rollback_pending/rolled_back/revoked；Apply 只到 staged/probation，adopted 需 ConfirmationReport+full_confirm+Grant |
| ApplyRecord | apply_id、plan_hash、before/after、files、dry_run、receipt、external_side_effect_count、post_apply/rollback_state_digest | ApplyState planned→approved→applying→applied/failed/rolled_back/result_unknown→reconciling；result_unknown 只 reconcile，不自动重试 |
| ExperienceRecord | cue、lesson、evidence_refs、counterevidence_refs、scope、owner、conditions/contraindications、valid_from/to、expires_at、polarity、content_origin/taint、authority、content_hash、derived_from、supersedes | ExperienceState candidate→active→disputed/stale/expired/superseded/refuted/archived；active→quarantined；quarantined→active/refuted/expired；stale→active 需重验 ADR |
| EffectClaim | effect_claim_id、attribution_id、eval_report_id、eval_contract_id、pap_id、asset_revision_ref、effect、scope、expiry | EffectClaimState draft→issued→active→stale/expired/superseded/revoked；issued→revoked；只从 Attribution/EvalReport 派生 |
| RetrievalExposure | exposure_id、asset/experience ref、run/task、query_digest、filters、candidates、top_k、injected_ids、token_count、selected_reason、outcome_refs、policy_version | 只记资产/经验检索；eval task/split 读取走 ExposureLedger；sealed 访问走 SealedAccessRecord |
| ConfirmationManifest/Report | manifest_id、task_members、disjointness_proof、pre_registered_mde、report_id、per_task_paired、CI、missing_by_arm、instrument_digest | 独立 confirmation 池只用一次；与 train/gate/sealed 互斥；报告 sealed 不可变 |
| MonitorPlan | monitor_plan_id、signals、window、thresholds、stop、pre_registered_at、content_digest | Apply 前冻结；只读；不允许事后改阈值；MonitorScanCursor 记录扫描 watermark |
| SelectionLedger | candidates_tried、selection_rule、gate_reuse_count、alpha_spent/alpha_budget、tested_endpoints、digest | GateDecision 引用；报告输出 FWER 预算 |
| Deletion/Redaction | DeletionRequest、DeletionReceipt、Tombstone、RedactionManifest | tombstone 保留 salted commitment/元数据/审计，删除 payload；DSAR/legal hold 人工裁决；与“永不删除”调和为不物理删审计 |

**统一规则。** 每个状态迁移由命令触发、事件确认；每个 edge 恰好一个事件类型和一个写入点；非法边 typed negative，不静默 clamp；重放遇非法边 fail-closed；投影可重建，事件不可改写；修正走新 revision/supersede。`state_digest_v4` 覆盖 failure_cases、diagnoses、proposals、eval_contracts、eval_reports、attributions、gate_decisions、confirmation_manifests、confirmation_reports、asset_revisions、asset_admissions、apply_records、experiences、experience_states、effect_claims、retrieval_exposures、monitor_plans、monitor_scan_cursors、selection_ledger、deletion_tombstones；orphan/exclude 规则与 PROJECTOR_VERSION 在 M3.0 冻结。

## 4. 十阶段管线

十阶段是偏序；GatePre 在 Propose 与 Evaluate 之间，Gate 指 GateFinal，Rollback 横切。合法短路：非 actionable→NO_ENTRY；GatePre 失败→零 eval；UNSCORED→新 contract 回 Evaluate；GateFinal reject→Consolidate 跳过 Apply/Monitor。

1. **Observe→FailureCase。** 输入 M1 事件区间/TraceEvent、M2 失败 trial、artifact/workspace、用户纠正、capture_status；输出不可变 FailureCase、EvidenceRef E1+、State=open；前置事件 v2/fail-closed、CAS 可取回、sealed/gold 不在输入、只读；事件 rsi/failure_case_recorded|transitioned；状态 ∅→open→diagnosed，open|diagnosed→closed|superseded；人工门用户否定 PASS→FAIL、需求变更 supersede、隐私删除、Incident declare；失败边界 not_captured≠absent、trace 截断只 needs_evidence、CAS 缺失 MissingContent、本阶段不写根因/candidate FAIL。
2. **Diagnose。** 输入 FailureCase/EvidenceRef/DiagnosisContract/taxonomy-gold/预算；输出 Diagnosis、review、disposition；非 actionable 写 NO_ENTRY；前置 E1+、diagnoser/proposer 分离（同源封顶 medium）、sealed/gold 不可见、复核队列可用；事件 rsi/diagnosis_recorded|transitioned；状态 proposed→evidence_checked→reviewed→confirmed|contested|refuted|superseded；proposed→withdrawn；contested→confirmed|refuted；人工门 root_cause=high（post-eval revision）、低置信、覆盖不足、component 冲突、新 cluster、拟写 Experience/改 TOOL_CONFIG 必须复核；失败边界 LLM judge 最高 E2、pre-proposal 只用 E1/E2、无 E3/E4 不写 high、disposition≠actionable 不 Proposal、environment_host/task_spec 只 out_of_scope、downstream_symptom 不单独开 Proposal。
3. **Propose→Contract/PAP 冻结→GatePre。** 输入 actionable Diagnosis、Experience 只读、baseline AssetRevision、M2 模板、预算；输出 ProposalHypothesis、候选 AssetRevision、falsifier/predicted_effect、冻结 Contract/PAP、GatePre、reservation、扫描 receipt；前置单 failure_id、单主假设、single_type 或显式 bundle（max 3）、预测先于结果、预执行硬门全过、sealed/gold 不进 proposer；事件 proposal/created、rsi/proposal_hypothesis_recorded、eval/contracted、pap/frozen、gate/decided(phase=preliminary)、budget/reserved、security/scan_recorded；状态 Proposal draft→evaluating、Contract draft→frozen、GatePre pending→pass|reject|needs_more_evidence；人工门合同/PAP 冻结、bundle 超限、TOOL_CONFIG/RuntimePolicy、高 blast radius、headless 退 4；失败边界缺 falsifier/predicted_effect 不建合同、GatePre 失败零 eval 不写 candidate FAIL、预算不足零派发、sealed 进入 proposer 是 security event、禁止先跑再补合同。
4. **Evaluate→EvalReport。** 输入冻结 Contract/PAP、两臂 tree、TaskCard/split、Verifier/Judge、sandbox、Exposure/Sealed、预算；输出 trial/per-task 记录、EvalReport（SCORED/UNSCORED、coverage/missing/judge_health/cost/deviations/decision）、ReplayReceipt、Exposure；前置 digest 未变、两臂仅 treatment 不同且 memory/Experience/cache/会话隔离、tests/gold/rubric 不在 agent 容器、judge health、sealed allowlist、预算已 reserve；事件 eval/started|trial_recorded|aggregated|report_sealed|invalidated|aborted|superseded、budget/settled|exhausted；状态 pending→running→scored/unscored/invalidated/superseded；report sealed 不可变；人工门 judge 连续 3 次无结构化 verdict 或 skip>10%、coverage<partial_floor、sealed 访问、instrument/model 变更；失败边界 infra/verifier/judge=measurement_failure 不进候选失败分母、missing trial 固定分母记 0 只在 coverage≥floor、UNSCORED≠FAIL、replay 不增 n、sealed 泄漏=security event+UNSCORED。
5. **Attribute。** 输入仅 SCORED Report、Proposal 结构、两臂、task set/exposure、confounder、predicted_effect、LOO 预算；输出 Attribution（method、ASSET/BUNDLE、effect/CI/null band/regressions/prediction_match、counterfactual、confounders、verdict）、EffectClaim draft；前置 ASSET/BUNDLE 机械派生、E3=executed paired、confounder 有 status、样本预注册；事件 rsi/attribution_recorded|transitioned|superseded、rsi/effect_claim_drafted；状态 pending→measured→adjudicated|insufficient→superseded；adjudicated 不等于 ASSET_EFFECT；人工门 HARMFUL/REGRESSION、confounder 争议、EffectClaim 发布、gold 裁决；失败边界 UNSCORED 不归因、bundle 只 BUNDLE_EFFECT、CI 含 0 或低于 MDE=NO_EFFECT/UNVERIFIED、confounder open=CONFOUNDED、unmeasured=UNVERIFIED、measurement failure 不进 effect、单次 run 只方向性。
6. **GateFinal→Approval→Apply→Admission。** 固定顺序：GateDecision(phase=preliminary, pass/provisional/reject/needs_more_evidence) → ApprovalRequest → Decision → Grant → Apply（dry-run/原子 swap）→ AssetAdmission staged/probation。GateDecision 不消费 Grant；approval_request_ref 可空；Grant 不在 Gate 输入。Apply 只到 staged/probation，不自动 adopted。后来若做 M3b：ConfirmationReport → GateDecision(phase=confirmatory, full_confirm) → AdoptionDecision/Grant → admission/adopted。前置：Gate 顺序否决（机制→行为→效果→成本，安全状态由 M2 提供或 CapabilityUnavailable）、Attribution 非 HARMFUL/REGRESSION、rollback plan 完整、Grant 绑定字段齐、预算 settle；事件 gate/decided、approval/requested|decided|expired|cancelled|revoked|grant_issued|grant_consumed|grant_expired|already_decided|mismatch、proposal/transitioned、asset/staged|applied、apply/recorded、admission/staged|probation_started|adopted|rejected|failed；状态 Gate immutable、Approval 三对象、ApplyState planned→approved→applying→applied|failed|rolled_back|result_unknown→reconciling、Admission staged/probation；人工门默认 L2、TOOL_CONFIG/RuntimePolicy/不可逆/高 blast radius=L3、单用户 self_attested+冷却+二次确认、headless 退 4、never 拒绝；失败边界 pass≠因果≠adopted、provisional 只能 probation、无 Grant 不 Apply、HARMFUL/REGRESSION 必须 reject/rollback、Grant 过期/错 digest/重放/跨 revision 拒绝、预算未 settle 或 rollback plan 缺失→needs_more_evidence、不得加权总分。
7. **Apply。** 输入 GateDecision、Grant、候选 AssetRevision、active revision、before/after、rollback target、WriteLease、scan policy；输出 ApplyRecord、apply receipt、AssetAdmission staged/probation；前置 dry-run 零写入、Grant 的 action_digest/plan_hash/revision 匹配、before_hash 一致、WriteLease fencing、rollback target 已验证、RSI-owned scope、无 security block（或 CapabilityUnavailable 披露）；事件 asset/staged|applied、apply/recorded|result_unknown|reconciled|failed、admission/staged|probation_started|failed、approval/grant_consumed；状态 Apply planned→approved→applying→applied/failed/rolled_back/result_unknown→reconciling；人工门 Apply 与 Gate 两次独立动作、L2 冷却、L3 显式 plan_hash、默认不 auto-adopt、模型不能 mint/扩大 Grant；失败边界 before_hash 漂移 stale_plan、部分写按 before_hash 恢复并标 failed、result_unknown 只 reconcile、同 key 不同 digest conflict、post-verify 失败 rollback、用户改动不覆盖、apply 失败不改 Report/不写负经验、M3 不写外部宿主。
8. **Monitor。** 输入 applied/probation admission、冻结 MonitorPlan、真实轨迹/canary、instrument/model/asset digest、用户反馈、预算；输出 observations、regression_detected/asset_stale、rollback_requested、必要时新 FailureCase、EffectClaim/Experience stale；前置指标/窗口/阈值/早停 Apply 前预注册、不复用 confirmation/held-out、telemetry/capture 已知、canary 可用、无 daemon 时下次命令扫描；事件 monitor/window_opened|sample_recorded|regression_detected|inconclusive|closed、rsi/asset_stale、rsi/rollback_requested、security/detected（若 M2）；状态 observing→passed|regressed|inconclusive，Admission 通常不变，EffectClaim/Experience active→stale，probation 超时→inconclusive/rolled_back；人工门回归/危害确认与 rollback 默认人工，只有预注册、可逆、本地、无外部副作用的动作可自动，不承诺 armed watch/dead-man/自动 pause/24x7；失败边界 monitor 不是因果、telemetry 缺失=unknown 不是成功、不得事后改阈值、false positive 保留证据、低流量需 max window、rollback 触发不等于证明效应方向。
9. **Consolidate。** 输入 confirmed Diagnosis、Attribution/EffectClaim、counterevidence、eval_refs、scope/owner、用户纠正、rejection_class、预算；输出 ExperienceDecision、ExperienceRecord、ExperienceState、EffectClaim、RetrievalExposure、索引；前置 evidence 可解析、active 需两条独立失败+匹配成功对照+held-out 干预或确定性机制、negative 仅 rejection_class=proposal 且有 execution contrast、scope/owner/expires_at 已定、人工批准、sealed/gold 不入库；事件 rsi/experience_decision|recorded|activated|disputed|stale|expired|superseded|quarantined|refuted|archived、rsi/effect_claim_issued|active|stale|expired|revoked|superseded、retrieval/recorded；状态 candidate→active→disputed/stale/expired/superseded/refuted/archived，candidate→rejected|refuted，active→quarantined，quarantined→active/refuted/expired；人工门 active/negative candidate/scope/expiry、单次成功只能 observation、NO_ENTRY 可机械、默认不共享不跨 scope；失败边界 implementation/measurement/environment 失败→NO_ENTRY/retry、无 counterevidence 不 active、同 cue 正负冲突→disputed、expires_at 空拒绝、过期退出检索但保留 payload、检索 gate 失败空注入、Record 不含脚本/hooks。
10. **Rollback。** 输入回归/security/人工触发、Admission、上一已验证 revision、rollback_plan/journal、before/after、Grant 或预注册策略、副作用分类、预算；输出 rolled_back、restored revision、rollback receipt、Experience quarantine、EffectClaim revoked、失败证据保留、必要时新 FailureCase；前置 target 可取回、before/after 已记录、Grant/策略有效、无 in-flight apply lease、副作用已分类、post-rollback state_digest 可校验；事件 admission/rollback_requested|rolled_back|rollback_failed、asset/rolled_back|restored、rsi/effect_claim_revoked、rsi/experience_quarantined、rsi/cycle_closed|superseded、security/detected（若 M2）；状态 adopted|probation→rollback_pending→rolled_back|rollback_failed，Proposal applied→rolled_back，EffectClaim active→revoked，Experience active→quarantined/refuted，cycle applied|monitoring→rolled_back→closed|superseded；人工门除预注册、可逆、本地、无外部副作用外均人工，L3/不可逆/外发/凭据/SEV 必须人工，单用户 self_attested+冷却+二次确认，模型不能自报成功；失败边界 rollback 失败写 rollback_failed 绝不标 restored、部分恢复不是成功、外部副作用只能 compensate、崩溃按 hash+idempotency 重入、state_digest 不一致重开、旧版本只 supersede、revoke≠停止进程、kill≠severity、rollback≠重评。

### 4.1 吸收条款（2026-12-20，不改现有 schema 冻结）

以下条款来自 [微信文章吸收计划](2026-12-20-wechat-absorption-plan.md) 批 1；在 M2/M3 schema 正式纳入前只是设计约束，不得在检查器/实现中单方面改字段或伪造已实现：

- **预注册内容契约**：`ProposalHypothesis`/PAP 在现有 `falsifier`/`predicted_effect`/`conditions`/`contraindications` 外，须能写清预期改善的具体切片、可观测竞争解释与放弃/停止判据；缺项不得进入确认性解释，只能 `direction_only`/`insufficient`。GatePre 以 PAP 为唯一家，预注册冻结后不得原地改分析字段。
- **证据包与执行回执**：GateFinal/Apply/Attribution 的证据必须能回答“为何改、改哪、怎么验证、请求/日志/状态变化、最终状态、未覆盖风险”；实际执行以平台运行记录/回执核验，不以 Agent 自报为准；缺失执行记录按未测量/`UNSCORED`，不能按成功。
- **换尺子双口径**：verifier/rubric/judge/runner/image 变更必须产生新 `measurement_id`，旧报告不直接比较；需要对比时在冻结的新旧共有样本上双口径重评并同时保留两套分数与差异披露；换尺子不改变 `measurement_id` 不可比语义。
- **非对称风险红线**：高置信误判、张冠李戴、越权/不可逆副作用等高风险错误必须在预注册中单列 redline 指标与阈值，作为独立否决项；不能加权平均或整体涨分抵消。
- **经验/知识治理**：`ExperienceRecord` 遵守来源+as-of、`valid_from/valid_to`、反证与 scope；冲突不删除，标 `disputed`/CONFLICT 双保留；否定性结论限定“此文档未披露”而非全局不存在；晋升 active 仍须人工评审与普适性过滤，临时处理不固化；查询/推理阶段不得写回长期记忆。
- **未来映射**：`_gCP`/`xlvv` 的持久 Turn/检查点/租约接管/outbox 去重/外部副作用核实/Brain–Hands/Router–Worker 只作为未来 runtime 与多智能体 scope-change 参考，M3 不实现；`1JhA` 的共享状态表/任务树/三层安全与 `Pc-jb` 的 Knowledge Wiki 构建/查询分离、`Wm1` 的 CUA 权限门控同理。

## 5. 状态机与事件矩阵

| 对象 | 状态 | 事件 | 写入者 |
|---|---|---|---|
| FailureCase | open→diagnosed→closed/superseded | rsi/failure_case_recorded、rsi/failure_case_transitioned | Kernel |
| Diagnosis | proposed→evidence_checked→reviewed→confirmed/contested/refuted/superseded；proposed→withdrawn | rsi/diagnosis_recorded、rsi/diagnosis_transitioned | Kernel + reviewer |
| Proposal | draft→evaluating→approved/rejected→applied→rolled_back | proposal/created、proposal/transitioned | Kernel |
| EvalContract/Eval | draft→frozen→superseded；pending→running→scored/unscored/invalidated/superseded | eval/contracted、eval/started、eval/trial_recorded、eval/aggregated、eval/report_sealed、eval/invalidated、eval/aborted、eval/superseded | Kernel/Evaluator |
| Attribution | pending→measured→adjudicated/insufficient→superseded | rsi/attribution_recorded、rsi/attribution_transitioned、rsi/attribution_superseded | Kernel |
| GateDecision | immutable result | gate/decided(phase=preliminary/confirmatory) | Kernel |
| Approval | requested→decided/expired/cancelled；grant issued→consumed/expired/revoked | approval/requested、decided、expired、cancelled、revoked、grant_issued、grant_consumed、grant_expired、already_decided、mismatch | Kernel |
| AssetAdmission | staged→probation→adopted；staged→rejected/failed；probation→rollback_pending→rolled_back；adopted→deprecated/rollback_pending→rolled_back/revoked | admission/staged、probation_started、adopted、rejected、failed、deprecated、rollback_requested、rolled_back、revoked | Kernel |
| Apply | planned→approved→applying→applied/failed/rolled_back/result_unknown→reconciling | apply/recorded、result_unknown、reconciled、failed、rolled_back | Kernel/Runtime |
| Experience | candidate→active→disputed/stale/expired/superseded/refuted/archived；candidate→rejected/refuted；active→quarantined；quarantined→active/refuted/expired | rsi/experience_decision、recorded、activated、disputed、stale、expired、superseded、quarantined、refuted、archived | Kernel |
| EffectClaim | draft→issued→active→stale/expired/superseded/revoked；issued→revoked | rsi/effect_claim_drafted、issued、active、stale、expired、revoked、superseded | Kernel |
| Monitor | observing→passed/regressed/inconclusive | monitor/window_opened、sample_recorded、regression_detected、inconclusive、closed | Runtime |
| Incident | M2/M3 外部对象；M3 不拥有 | security/detected 等由 M2；M3 只 CapabilityUnavailable | M2 |

- 每个 edge 恰好一个事件与一个写入点；M3.0 加自动 conformance 测试：每个 state edge 有 event，每个 event 有合法 from/to；未知事件 fail-closed。
- ProposalStatus 与 GateDecision 解耦：Gate pass 只写 GateDecision，不写 ProposalStatus；ProposalStatus 由 proposal/transitioned 单独写。Apply 只写 admission staged/probation；adopted 需 ConfirmationReport + full_confirm + ApprovalGrant(action=adopt)。
- 不可变记录不写 status/review/verdict/use_log/outcome；这些在 `*State` 投影。状态迁移不改 record hash；补测试。

## 6. 评测、Attribution、Gate 与 Adoption

- 五轴不可压成一个枚举：task verdict、trial outcome、eval outcome、candidate verdict、attribution verdict；M2 EvalReport 只有前四轴加 `attribution_verdict=not_evaluated` 占位，真实 attribution 在 M3 Attribution；trial 失败不等于 task FAIL，candidate accept 可与 CONFOUNDED 并存。
- P1 只方向性：10 条 3/5/2、gate=5 sd_diff=0.35 MDE 约 58pp、0.5 约 83pp；34pp 只在 n=10；gate=5 exact McNemar 最小 p=0.0625，sealed=2/4 最小 p=0.5/0.125；P1 只报 delta/CI/方向/missing/coverage，结论只能 directionally consistent/no clear direction/inconclusive。
- Coverage/bundle：M3a 用 `partial_floor=1.0`，缺 trial 即 UNSCORED；M3b 可预注册 `partial_floor=0.9`，missing≤10%，同时报 worst-case（missing=0）与 best-case（missing excluded）边界；bundle 最多 3 个 component，超限 needs_more_evidence。partial_floor、missing 预算与 bundle max 在 M3.0 冻结。
- P2 才允许统计：30-60 任务约 18-27pp；30pp 约需 23 条、20pp 约需 50 条；task 级 paired randomization，repo 分层；CR2 ≥10-20 repo；BCa 敏感性、McNemar 次要、Holm/BH、OBF/always-valid；独立 confirmation 只开一次。
- split 五分区：train/gate/confirmation/sealed/transfer；confirmation 与 train/gate/sealed 互斥；gate 读取即 exposure；sealed 不进 proposer/diagnosis judge/Experience/日志；sealed=2/4 只 sanity/leak anchor；repo overlap 记录并降级 sealed。
- ConfirmationManifest/Report：独立池至少 10-20 条新任务，预注册 MDE，证明与 train/gate/sealed disjoint；没有独立池时 adoption 只能 probation，M3.7 不得写 adopted/BUNDLE_EFFECT。
- SelectionLedger：candidates_tried、selection_rule、gate_reuse_count、alpha_spent/alpha_budget、tested_endpoints；GateDecision 引用 digest；报告输出 FWER 预算。
- Gate 顺序否决：GatePre 做 schema/digest/文件/secret/PII/injection/capability/permission/license/host lens；签名/撤销若未实现返回 `signature=unsupported/self_attested`，不作 hard gate。然后隔离执行、机制有效、行为有效、效果（配对差超 null band/MDE、回归不超界）、成本（Tokens/WallMs 预注册非劣；USD Cost UNVERIFIED + `COST_UNVERIFIED`，不得写 0）、安全复核（M2 可用则调用；否则 CapabilityUnavailable）。任一段 fail 即拒绝；等分/噪声带内/证据不足保留父版；不用加权总分。
- 四权分离表：

| 决定 | 含义 | 不推出 |
|---|---|---|
| ProposalStatus approved | 候选可进入评测/采用流程 | 不等于 Gate pass、adopted、因果 |
| GateDecision pass/provisional | 可进入 Apply/probation | 不等于 adopted、EffectClaim、统计显著 |
| GateDecision full_confirm | 独立 ConfirmationReport 通过 | 不等于因果、跨宿主、零回归 |
| Attribution verdict | 效应/归因结论 | 不等于 adopted 或 EffectClaim 已发布 |
| EffectClaim issued | 评测效应声明 | 不等于 adopted、安全、泛化 |
| AssetAdmission adopted | 部署采用 | 不等于 EffectClaim 成立或跨宿主有效 |

- 负例：Gate pass 不推出因果/统计显著/泛化/零回归/无泄漏/Experience active/adoption 安全/成本闭合；P1 通过不写 verified improvement；UNSCORED≠FAIL；judge 失败≠候选失败；missing trial 固定分母只在 coverage≥floor；bundle 不产生单资产 verdict；CONFOUNDED 不改写 ASSET_EFFECT；replay 不增 n；trial 池化不显著；gate=5/sealed=2/4 不显著；10-30 条不能声称小于 20-30pp。

## 7. 审批、预算、lease、安全与回滚

- Approval Request（证据）→Decision（意图）→Grant（能力）；Grant 由 Kernel 独占铸造/消费，绑定 principal、action_digest、plan_hash、revision、tool id/version、capability_set_hash、isolation_profile_digest、policy_version、scope、expiry、max_uses、nonce。单用户只有一个 human principal，只能 self_attested；模型/Agent/Adapter 不能作 principal。
- Gate 与 Apply 是两次独立人类动作；L2 默认跨命令/会话+冷却（M3.0 冻结 `cooldown_seconds`，默认 300 秒），L3（TOOL_CONFIG/RuntimePolicy/不可逆/外部副作用）要求显式 plan_hash 二次确认与一次性 double-confirm token；默认不 auto-adopt；headless ask 无 answerer 退 4，never 拒绝，preauthorized 只接受短 TTL、单次、绑定 action_digest 的签名 Grant；无人值守只产 draft。M3.5 加过期、重放、错 digest、headless 四类负例。
- 可逆性三级：可逆（RSI-owned asset 备份+原子替换，before/after 可校验）、可补偿（外部副作用，只能 compensate 并登记 residual）、不可逆（凭据轮换、外发、删除数据、kill 活动进程、释放 legal hold、已发生 sealed 泄漏）。M3 自动只允许第一级；第二级人确认并接受残余风险；第三级默认拒绝，只有二次确认+冷却才执行。
- 预算：dispatch 前 reserve，耗尽写显式事件并 fail-closed，不跨阶段挪用、不先跑后补；M1 BudgetAuthority 只支持 Tokens/WallMs；USD Cost 标 Unaccounted/UNVERIFIED；M3 的 eval_slots/human_minutes/candidates 是候选扩展，未实现前不写 0。
- Lease/WriteLease：M1 AttemptLease TTL 90 秒、续租 30 秒、fencing_token；M3 Apply/Rollback 使用 WriteLease（复用 lease 机制，resource=asset/apply、scope、generation、fencing_token、kernel_epoch）；stale/错 generation/错 kernel_epoch 拒绝；审批等待不持 lease/事务。
- Incident：M3 不拥有；security block 在 M2/M3 Incident 未实现时返回 CapabilityUnavailable，不声称 fail-closed；run/failed、eval failure、model refusal 不自动成 Incident；不写 severity/confirmed/closed。
- Rollback：journal 化，before/after、action_digest、idempotency_key、原子 swap、post_rollback_state_digest 缺一不可；失败写 rollback_failed 绝不标 restored，部分恢复算失败；外部副作用只能 compensate，不承诺 exactly-once；revoke≠停止活动进程、kill≠severity、quarantine≠delete；旧版本只 supersede。回滚后 state_digest 不一致重开；检测 user_modified/state_drift，只回滚可识别范围，无法恢复写 residual。
- Taint：ProposalHypothesis 与 AssetRevision 带 content_origin/taint；tainted 只能 draft_only/probation，declassify 必须写事件；GatePre 拒绝 tainted 直接 Apply；补 poisoned skill 负例。
- 隐私/删除：DeletionRequest/DeletionReceipt/Tombstone/RedactionManifest；tombstone 保留 salted commitment/元数据/审计，删除 payload；DSAR/legal hold 人工裁决；与“永不删除”调和为“不物理删审计元数据，payload 可 tombstone”；补 DSAR/legal hold 冲突测试。
- 审计/exposure：唯一审计源是 Event 链+CAS，payload 只放 ID/状态/CAS ref/digest；资产/经验检索写 RetrievalExposure；eval task/split 读取写 ExposureLedger；sealed 访问写 SealedAccessRecord；sealed/gold/grader/secret 不进 proposer/diagnoser/judge/Experience/日志。M0 是 unkeyed SHA-256、actor 自填；M3 只能声称 byte integrity 与状态机自洽，不能声称 tamper-evident/第三方可验证/对抗性归属；没有 key custody 的签名只是自证。

## 8. 里程碑与 90 天

依赖硬性：M1 exit → M2 验收 → M3a；M3b 另需 M2x。M1 交付事件 v2、schema v2、迁移账本、registry fail-closed、BudgetAuthority（Tokens/WallMs）、AttemptLease、R0/R2、单 Agent runtime；M2 交付 TaskCard/EvalContract/EvalReport/PAP/VerifierSpec/JudgeSpec/SplitManifest/ExposureLedger/SealedAllowlist、10 条池与 ApprovalGrant 签发；M2x 交付 Grant 消费、四 PEP typed denial 与 Verified sandbox。M3 增加 FailureCase、Diagnosis、ProposalHypothesis、Attribution、AssetRevision、AssetAdmission、ApplyRecord、ExperienceRecord、RetrievalExposure、EffectClaim 与阶段语义。缺前置只能做 plumbing。

- **M3.0（1-2 周）**：M3 exit ADR、对象词表、事件命名、ProposalStatus 扩展、ExperienceRecord 命名、AssetRevision/Artifact/Asset 术语 ADR；schema v4 新增 failure_cases、diagnoses、attributions、asset_revisions、asset_admissions、apply_records、experiences、experience_states、retrieval_exposures、effect_claims、gate_decisions、confirmation_manifests、confirmation_reports、selection_ledger、monitor_plans、monitor_scan_cursors、deletion_requests、deletion_receipts、redaction_manifests、deletion_tombstones；registry 登记 payload_version/min_envelope/effect/scope；state_digest v4 覆盖表冻结；补 unknown event fail-closed 与 fresh/upgraded fingerprint 相等测试。退出：v3→v4 迁移（M2 的 v3 必须已落地；forward-only + `migrate --restore` 备份恢复与数据丢失窗口告警，不提供 down migration）、未知事件拒绝、ID 内容寻址、transition table 齐、无 RSI 行为。
- **M3.1（1 周）Observe**：接 TraceEvent 与失败 trial，写 FailureCase/EvidenceRef；capture_status/missing_data、not_captured≠absent、用户否定 PASS→FAIL、requirement_change supersede；退出至少 1 条真实失败且 locator 可解析、重复幂等、fixture 不当真实失败。
- **M3.2（1-2 周）Diagnose**：DiagnosisContract、diagnoser/proposer 分离、E1 最低证据、四轴 confidence、disposition、复核队列、NO_ENTRY；退出至少 1 条 Diagnosis 经复核、至少 1 条 NO_ENTRY、pre-proposal 只用 E1/E2、root_cause=high 只在 post-eval revision、LLM judge 不单独触发 FAIL。
- **M3.3（1-2 周）Propose/GatePre**：ProposalHypothesis、候选 AssetRevision、Contract/PAP 冻结、安全扫描、预算 reserve；退出 falsifier/predicted_effect 先于结果、GatePre 拒绝零 eval、sealed/gold 不进 proposer、bundle 显式列成员且 ≤3、合同不可原地改、签名/撤销 unsupported/self_attested 显式记录。
- **M3.4（2 周）Evaluate/Attribute**：五轴、trial outcome、judge health、coverage/partial_floor、UNSCORED、ReplayReceipt、ASSET/BUNDLE、CI/MDE/null band、confounder、verdict；退出至少 1 份 SCORED Report、1 次 Attribution、1 次 BUNDLE_EFFECT 或 CONFOUNDED（仅 fixture/plumbing）、1 次 missing 判 UNVERIFIED/UNSCORED、replay 不增 n。M3a 不要求 adoption。
- **M3.5（2 周，M3b 前置）GateFinal/Grant/Apply**：GateDecision、Approval 三对象、ApplyRecord、dry-run、before/after、原子 swap、staged/probation；M2x 未完成时 Grant 只能 issued，消费与四 PEP 不可用，Apply 只能 dry-run 或 fixture，不得写真实副作用；退出至少 1 次 Gate 拒绝、1 次 pass/provisional、1 次 provisional→probation；headless 退 4；同 key 不同 digest conflict。M3b 的 adopted 需 ConfirmationReport + full_confirm + ApprovalGrant(action=adopt) 加 M2x 的 Grant 消费与 Verified sandbox。
- **M3.6（1-2 周）Monitor/Consolidate**：冻结 MonitorPlan、惰性扫描、regression/stale、Experience 三对象、RetrievalExposure、EffectClaim、过期/取代/quarantine；退出至少 1 条 Experience active 且 evidence 可解析、1 次 NO_ENTRY、检索 gate 失败空注入、sealed/gold 不入检索、过期退出检索保留 payload。
- **M3.7（1-2 周）Rollback/Exit**：journal、before/after、post_rollback_state_digest、rollback_failed、compensation、quarantine、revoke、cycle close/supersede。M3a exit 只要求 plumbing checklist；M3b exit 才要求 P2/confirmation、adopted、EffectClaim、Monitor、Rollback；无独立 confirmation 池则停在 probation，不写 adopted/BUNDLE_EFFECT。

90 天按 2-3 名 Rust 工程师：1-2 周 M3.0；3-4 周 M3.1；5-6 周 M3.2；7-8 周 M3.3；9-10 周 M3.4；11-12 周 M3.5/M3.6 并行；13 周 M3.7 与 exit review。1-2 人只保留 M3.0-M3.4；M2 未就绪或 M2x 未完成时 M3.5 只做 staged/probation fixture，不进入 M3b。90 天内不承诺 P2 统计、adopted 或 EffectClaim；M3b 是后续阶段。

后置 M4：TransferReport、certified_for_host、InstallLedger 全量、RevocationSnapshot、BundleManifest/签名分发、跨宿主迁移评测、多智能体、团队 PrincipalDirectory/quorum/SoD、key custody、签名 ForensicBundle、CustodyEvent、NotificationRecord、ReportingObligation、Postmortem、legal hold、PriceBook/成本账本、auto-adopt/auto-share、跨 Agent 共享。提前进入必须写 scope-change note 并更新 v1 §14、M1 规格与 README。

## 9. 负例与验收

| case | 期望 |
|---|---|
| Gate pass 直接 adopted | `AdoptionRequiresConfirmation`；不写 admission/adopted |
| Apply 成功自动 adopted | `AdoptionRequiresDecision`；只到 staged/probation |
| P1 正 verdict 生成 EffectClaim | `EffectClaimRequiresP2OrConfirmation`；不写 issued |
| 无独立 confirmation 池 | adoption 只能 probation；M3b exit 不通过 |
| confirmation 复用 gate/sealed | `ConfirmationNotDisjoint`；不写 ConfirmationReport |
| cost USD 未定价 | `COST_UNVERIFIED`；token/wall 非劣才过成本维，不写 cost/success |
| 同一 task 先诊断后确认 | `CircularEvaluation`；换独立任务 |
| UNSCORED 进 Attribution | `AttributionRequiresScored`；不写 measured |
| judge 失败进候选分母 | `MeasurementFailure`；不进候选失败 |
| missing trial 无条件当 0 | `CoverageGateFailed`；按 partial_floor |
| bundle 分数复制单资产 | `BundleEffectOnly`；CONFOUNDED 不改写 |
| 签名/撤销 unsupported | `CapabilityUnavailable`；不声称 fail-closed |
| Apply before_hash 漂移 | `StalePlan`；不执行 |
| Apply 崩溃 result_unknown | `apply/result_unknown`；只 reconcile，不自动重试 |
| rollback 部分恢复 | `RollbackFailed`；不写 restored |
| rollback 后 state_digest 不一致 | `PostRollbackDigestMismatch`；重开 |
| revoked asset 仍被 Experience 引用 | `RevokedReference`；退出检索 |
| DSAR/legal hold 冲突 | `DeletionConflict`；人工裁决，tombstone |
| 单用户双人审批 | `ApprovalUnavailable`；不自动 allow |
| Monitor 事后改阈值 | `MonitorPlanFrozen`；拒绝 |
| 无 daemon 承诺 armed watch | `CapabilityUnavailable`；只下次命令扫描 |
| 未知事件 | `UnsupportedEvent`；fail-closed |
| legacy Proposal rejected/rolled_back 双写 | `SingleWriterViolation`；拒绝 |

## 10. 避免

- 不要单一全局 RSIStatus，迫使 EvalReport/AssetAdmission 向 Proposal 回写。
- 不要 Gate 加权总分掩盖否决项；顺序否决，不用分数和。
- 不要 Gate pass 写成因果成立或改进已验证；不要 pass/provisional 写成 adopted。
- 不要 Proposal 生成、Apply 成功或 adopted 写成 EffectClaim 成立。
- 不要 UNSCORED 写成 FAIL，或把 judge/verifier/infra 失败算候选失败。
- 不要 judge 失败写 0；missing trial 无条件当 0；not_captured 当 absent。
- 不要 replay 增 n、估 MDE/方差或替代 executed paired。
- 不要 bundle 效应复制给单资产；CONFOUNDED 改写成 ASSET_EFFECT。
- 不要同一批 gate 任务做 confirmation，或多次读取 sealed。
- 不要 10-30 条任务声称统计显著或小于 20-30pp 的提升；M3a 不要求 positive verdict。
- 不要不记 candidates_tried/selection rule/gate 复用/alpha 预算。
- 不要单次成功写 Experience active，单次失败写 negative candidate。
- 不要检索 gate 失败 fail-open 回退 top-N。
- 不要 Monitor 当对照实验，在线信号直接升级为 EffectClaim。
- 不要无 daemon 却承诺 armed watch/dead-man/自动 pause/24x7。
- 不要 Rollback 当 undo：不写 before/after、不校验 post_rollback_state_digest、部分恢复标 restored。
- 不要回滚失败不写 rollback_failed；删除旧版本而非 supersede。
- 不要 revoke 当停止活动进程；kill 当 severity；quarantine 当 delete。
- 不要审批等待持事务/lease，90 秒 lease 先于 300 秒审批过期。
- 不要同 idempotency_key 不同 digest 覆盖；重复消费 ApprovalGrant。
- 不要预算跨阶段挪用、先跑后补、Unknown 写 0。
- 不要未知事件静默忽略；旧二进制读新事件不 fail-closed。
- 不要第二套事件日志/Proposal ledger/Experience store；双写 rejected/rolled_back。
- 不要模型/Agent/Adapter 自报 severity/confirmed/closed、自批或扩大 Grant。
- 不要 sealed/gold/grader/secret 进入 proposer/diagnoser/judge/Experience/日志。
- 不要 unkeyed SHA-256 称 tamper-evident 或对抗性证据。
- 不要 auto-adopt/auto-share、跨 scope 检索、单用户伪装团队 quorum/SoD。
- 不要 M3 重实现 M2 的 EvalContract/EvalReport/ApprovalGrant，或塞入 M4 TransferReport/分发。
- 不要 10 条 P1 结果当 M3b 退出证据，或用 fixture 替代真实失败。
- 不要把 Incident 塞进 M3；security block 未实现只标 CapabilityUnavailable。
- 不要把 signed bundle/key custody/Postmortem/legal hold 放进 M3。
- 不要把 certified_for_host 留在 M3 schema；它只登记/M4。
- 不要把 Apply 成功写 adopted；adopted 必须有 ConfirmationReport + full_confirm + ApprovalGrant(action=adopt)。
- 不要在一个 immutable record 里写 status/review/verdict/use_log/outcome。
- 不要让 EvalContract frozen→amended；新版本用 superseded/new contract_id。
- 不要用 M3 信封重列 Event v2 字段；只引用 M1 Event v2，M3 refs 放 payload。

## 11. 开放问题

- ProposalHypothesis 是 Proposal payload 扩展还是独立表/事件；冻结后结果引用如何不改 canonical hash。
- ProposalStatus 是否增加 withdrawn/superseded/needs_more_evidence，还是保持六态由 GateDecision/Eval outcome 承载。
- 已裁决（2026-11-04）：ApprovalGrant schema 与签发在 M2，消费与四 PEP 在 M2x；M3.0 只引用 M2 approvals 表，不重定义。
- M3a/M3b 的退出标准与 v1 §14 的改写；P1 是否只做 plumbing。
- ApplyRecord 是新对象还是 InstallLedger entry；M3 是否只改 RSI-owned asset；WriteLease 是否复用 AttemptLease。
- Monitor 自动 rollback 的预授权边界、信号、资产范围与 residual risk 责任人。
- Experience active 是否必须 E3/E4，还是确定性机制复现即可；10 条池是否可达。
- EffectClaim 是否保留；若保留，如何零独立字段、只引用 Attribution/Report，并定义 stale/revoke。
- FailureCase 用纯内容寻址还是 logical_failure_key+revision；如何统计同一失败复发。
- 事件命名用 rsi.* 还是 family/verb；payload_version/min_envelope 何时冻结。
- partial_floor：M3a 用 1.0 还是 M3b 0.9；missing 预算、bundle max=3 是否足够。
- M2 10 条池与独立 confirmation 池如何分配；confirmation 10-20 条从哪来；sealed 执行层成本。
- eval_slots/human_minutes 是否进入 M1 BudgetAuthority；USD Cost/PriceBook 是否进 M3b。
- Incident 最小投影归 M2 还是 M3；签名 ForensicBundle/key custody/Postmortem 是否进 M3。
- 单用户冷却期多长、二次确认形式、审批疲劳/误接受率如何测。
- state_digest v4 覆盖哪些投影；orphan 规则；Deletion/Redaction/Tombstone 是否进 digest。
- 永不删除与 redaction、DSAR、legal hold、quarantine、expiry 如何调和；tombstone 语义。
- ConfirmationManifest/Report 的 schema、disjointness 证明与预注册 MDE。
- SelectionLedger 的 alpha budget 与 FWER 报告格式。
- M3b 需要 P2 30-60 条还是只允许 confirmation 10-20 条；两者是否可替代。

## 12. 证据缺口

- not-found：`crates/` 无任何 M3 对象类型、表、投影、事件或测试；只有 Task/Run/Step/Proposal 四实体。
- not-found：M1 未实现；事件 v2/schema v2/迁移/registry fail-closed/BudgetAuthority/Lease/R0R2 只有规格。
- not-found：M2 未实现；TaskCard/EvalContract/EvalReport/PAP/Verifier/Judge/Split/Exposure/Sealed 与 ApprovalGrant 无实现或夹具。
- not-found：FailureCase/Diagnosis/Attribution/AssetRevision/AssetAdmission/ApplyRecord/ExperienceRecord/EffectClaim/RetrievalExposure 无类型、表、投影、事件或测试。
- not-found：无 ApprovalRequest/Decision/Grant/PolicyDecision/PEP 实现或测试；M3 不拥有 Incident。
- not-found：无 PriceBook/price_version；Cost 只能 Unaccounted，M1 BudgetAuthority 只有 Tokens/WallMs。
- not-found：无 pilot；sd_diff/ICC/flip/MDE/跨臂相关/contamination 未实测。
- not-found：无 judge-human gold set；κ/FAR/FRR/cross-judge/parse_fail/abstain 未知。
- not-found：无 sealed 执行层；allowlist/mount namespace/独立 key-store/canary sealed task/Exposure 未实现。
- not-found：无 candidates_tried/selection rule/gate 复用/alpha budget 的 schema 或账本。
- not-found：无 confirmation 分配算法、task/repo 级 disjoint 证明、gate 轮换/补池规则。
- not-found：无负迁移/Experience 三臂 harness 与 poisoned skill 负对照。
- not-found：无 Apply/Rollback 崩溃注入、journal roll-forward、result_unknown reconcile、post_rollback_state_digest、partial write 实测。
- not-found：事件级幂等已有 M0 测试；批量 all-or-none、内容寻址重入、grant 消费、approval first-valid-decision 无测试。
- not-found：无 daemon；Monitor 只能下次命令扫描+本地日志，armed watch/dead-man/自动 pause/24x7 未实现。
- not-found：无 single-user approval 用户研究；冷却/二次确认/审批疲劳/误接受率/复核成本无数据。
- not-found：无 key custody/签名 checkpoint/外部锚/离线 verifier/redaction manifest 强制；M0 是 unkeyed SHA-256、actor 自填、同 UID。
- not-found：参考实现均未运行；RSIHub/Life-Harness/ModularRSI/SkillOpt/RSI-Anything/Harness2/EvoAgentBench 的 code-confirmed 只是静态阅读。
- doc-conflict：Incident M2/M3 范围、ExperienceEntry/Record 字段、AssetRevision eval_refs、事件命名、v1 四态 vs 五轴未裁决；ApprovalGrant 里程碑已裁决为 M2 签发、M2x 消费。

## 13. 证据与出处

| 结论/事实 | 主要来源 | 证据等级 |
|---|---|---|
| M0 只有 Task/Run/Step/Proposal 四实体；ProposalStatus 六态；未知事件静默 | RSI `crates/rsi-core/src/types.rs:176-225`、`projection.rs:200-219`、`schema.rs:4,32-59` | code-confirmed |
| M0 事件链 unkeyed SHA-256、forged_replay 重算 hash 仍 verifiable | RSI `event.rs:9-43`、`tests/forged_replay.rs:104-144` | code-confirmed |
| M1 非目标：Incident/Eval/Claim/Experience/ApprovalGrant/签名/daemon | [M1 规格](../plans/2026-11-03-m1-runtime-implementation.md):30,34,41 | doc-confirmed |
| 诊断的五层记录、EvidenceRef E0-E4、四轴 confidence、NO_ENTRY | [RSI 诊断](../research/2026-11-03-rsi-diagnosis-attribution.md):83-105,109,117,122 | RSI 文档 |
| 评测五轴、P1/P2、MDE、confirmation/sealed、Gate 顺序 | [评测](../research/2026-11-03-evaluation-benchmark-design.md):94-132,146-176,186-190,202-220,254 | RSI 文档 |
| Skill/Experience 双对象、AssetAdmission、EffectClaim、M3/M4 边界 | [技能/经验](../research/2026-11-03-skill-experience-lifecycle.md):36-51,79-103,126-127,137-160,185-187 | RSI 文档 |
| Incident 是投影、M3 不含完整 IR、单用户降级 | [事故响应](../research/2026-11-03-incident-response-audit.md):39,52,56,114,147-165,181-183,216-224 | RSI 文档 |
| ApprovalRequest/Decision/Grant、principal、Grant 字段 | [控制面](../research/2026-11-02-control-plane-surfaces.md):101-105；[安全](../research/2026-11-03-security-governance.md):105-115,127 | RSI 文档 |
| ReplayContract/R0/R2、first divergence | [记录与重放](../research/2026-11-02-recording-replay-determinism.md):101-117 | RSI 文档 |
| 跨领域 commit intent/fence/step digest/逐级恢复 | [跨领域](../research/2026-11-03-cross-domain-mechanism-transfer.md):39,57,105,128 | RSI 文档 |
| RSIHub driver/contract/gate | RSIHub `src/evolve/driver.py:310-313,418-441`、`evaluation/contract.py:71-124`、`library/gate/hillclimb.py:14-35` | reference-code-confirmed |
| Life-Harness screen/full confirm/batch rollback | Life-Harness `evolution/life_loop.py:15-17,575-610,731-771,847-850` | reference-code-confirmed |
| ModularRSI confirm/promotion/online_evo | ModularRSI `self_evo/confirm.py:1-20,63-102`、`promotion.py:1-55`、`online_evo.py:1639-1674` | reference-code-confirmed |
| SkillOpt gate/consolidate/staging；无 gate 0.554→0.026 | SkillOpt `skillopt_sleep/gate.py:37-50`、`consolidate.py:111-159`、`staging.py:131-157`、`docs/sleep/RESULTS.md:43-48` | reference-code-confirmed |
| RSI-Anything workflow/GUI | RSI-Anything `workflow/runner.py:86-127,139-182`、`tasks/gui/.../rsi.py:45-72` | reference-code-confirmed |
| Harness² judge/report | Harness² `core/judge.py:15-18,46-53`、`report.py:15-18,86-110` | reference-code-confirmed |
| EvoAgentBench transfer | EvoAgentBench `benchmark/src/skill_evolution/README.md:3-15`、`data/splits/README.md:20` | doc-confirmed |

## 14. 适用边界

- 本文基于 RSI 源码与 M1/M2 草案、既有研究与参考实现静态阅读；未运行 RSIHub/Life-Harness/ModularRSI/SkillOpt/RSI-Anything/Harness²/EvoAgentBench，未做真实闭环、评测、审批或回滚实验。
- M0 只有四实体；M1/M2 未实现；M3 对象、事件、状态与阈值都是候选，不是已落地能力。
- M3a 是 plumbing，M3b 才可能产生证据；没有 M2 的 10 条池、EvalContract/EvalReport 与 ApprovalGrant 签发，或没有 M2x 的 Grant 消费、四 PEP 与 Verified sandbox 时，只能停 probation，不得写 adopted/EffectClaim。
- 10-30 条任务只方向性；P2 30-60 条或独立 confirmation 才允许统计声明；不承诺跨宿主、团队审批、完整 IR、成本账本或法律合规。
- 单用户只能 self_attested；Gate/Apply 两次独立人类动作；无 daemon 不承诺 armed watch/dead-man/24x7；不可逆动作人确认。
- 文中 FailureCase、Diagnosis、ProposalHypothesis、EvalContract/EvalReport、Attribution、GateDecision、AssetRevision、AssetAdmission、ApplyRecord、ExperienceRecord/State、EffectClaim、RetrievalExposure、SelectionLedger、MonitorPlan 均为候选；v1 仍是 draft，落地前需 ADR、术语表与 M2 规格冻结。
- 参考项目与第三方资料许可证见 [SOURCES.md](../../references/SOURCES.md)；本文只引用机制，不复制代码。
