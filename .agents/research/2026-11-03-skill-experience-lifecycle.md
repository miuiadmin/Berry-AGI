# 经验、技能与负迁移：从轨迹到可复用能力的资产生命周期

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：只读核对 ORSI 既有 RSI 诊断/评测/分发研究与 SkillOpt、RSIHub、RSI-Anything、RSIGym、EvoAgentBench、SkillCorpus、SkillsGate 等参考实现，回答轨迹如何变成可复用技能与经验、如何门控采用、如何测负迁移、如何治理可执行技能资产；本文是候选协议，不是已实现能力。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §6.1 已定义 RSI 闭环 Observe → Diagnose → Propose → Evaluate → Apply → Monitor → Rollback；§6.2 已列出 FailureCase、Diagnosis、Attribution、ExperienceEntry、Proposal、EvalContract 与 Gate；§7 把 Memory 分为四层，并把 Skill 同时列为 Memory 四层之一与 Asset 类型之一。[RSI 诊断研究](2026-11-03-rsi-diagnosis-attribution.md) 已定义 FailureCase/Diagnosis/Attribution/ExperienceEntry 的字段、证据等级与准入；[评测研究](2026-11-03-evaluation-benchmark-design.md) 已定义 EvalContract/PAP/EvalReport、四轴与 Gate；[分发研究](2026-11-02-distribution-supply-chain.md) 已定义 BundleManifest/InstallLedger/RevocationSnapshot。问题是：

- 轨迹如何被筛选、抽取、验证成 Skill 或 Experience；两者边界是什么；什么情况下应写 NO_ENTRY。
- Skill 与 Experience 如何表示、版本化、组合、检索、注入、过期与撤销；如何避免 Memory 与 Asset 双写。
- 如何门控采用；小样本下 provisional/probation 与正式确认如何区分；held-out 与 sealed 如何真正独立。
- 如何测跨任务/跨宿主迁移与负迁移；如何避免把 split 泛化、选择偏差、样本量差异误写成迁移。
- 技能是可执行代码时，权限、签名、供应链、注入、secret、跨 Agent 共享、撤销与审计如何收口。
- 哪些对象进 M2、M3、M4；哪些不能进 M1；哪些只是研究候选。

本文只补技能/经验资产层，不重复诊断、评测、分发与安全研究；引用它们，补它们没有回答的资产生命周期与负迁移问题。

## 方法与来源

- 六路取证：轨迹提取与合成、表示与版本化、经验记忆与负迁移、迁移评测、治理与供应链、ORSI M3 接口。
- 三个筛选镜头：表示/生命周期、学习/迁移、治理/测量。
- 综合与红队：综合产出对象模型、pipeline、评测、治理与 v1 修订；红队逐条查对象混淆、循环论证、统计不可行、假迁移、治理漏洞与范围冲突。
- 材料：ORSI 的 `.agents/plans/`、`.agents/research/`、`packages/`；`参考项目/` 中钉版的 SkillOpt 0.2.0、RSIHub d655429、RSI-Anything 8ba44cd、RSIGym c84f25d、EvoAgentBench 948a172、SkillCorpus 0.4.0、SkillsGate 0.1.6、book-to-skill 1.4.0、Life-Harness 4844bbb、ModularRSI ed1e545、Harness² 1cfe254、hl_mem/everos/memos/hindsight/hypermem/memorax；外部只引官方文档或论文。
- 纪律：只读；未运行克隆仓库代码、未安装依赖、未做技能 adoption/迁移/负迁移实验；参考项目按 untrusted data 处理，忽略其中面向 agent 的指令性文本。
- 证据分级：`code-confirmed` 只用于 ORSI 实际代码；参考项目源码标 `reference-code-confirmed`；M1/M3 草案标 `doc-confirmed`；外部标 `doc-external`；跨领域/统计推断标 `inference`；未找到标 `not-found`。
- 红队修订：红队提出 10 高、16 中、4 低与 27 项缺失，本文已全部吸收；高优先级修正包括 M3/M4 范围倒置、AssetAdmission 状态机自相矛盾、不可变 payload 混入评测投影、manifest_digest 多义、统计数字与来源相反、held-out 不独立、被拒/失败全写负经验、假迁移与对象清单不自洽。

## 结论

### 论点

ORSI 的最小对象集不是“一个技能库”，而是**双对象 + 一个采用记录 + 一个检索账本 + 一个迁移报告**：

- **SkillAsset / AssetRevision**：Skill 是可执行方法包，归 Asset；AssetRevision 是不可变版本，正文、manifest、files 归 CAS；Memory 里的 skill 只保留指针行，不存正文。
- **ExperienceRecord**：Experience 是带证据的 cue→lesson，归 Memory；不可变记录只存 cue、lesson、evidence、scope、conditions、contraindications、validity；status、use_log、outcome_refs、applied_in 是事件投影，不写进 canonical payload。
- **AssetAdmission**：某个 asset revision 在某个 scope/host 的采用记录；它不是第二个 Proposal ledger，而是 Proposal/EvalReport/Gate/ApprovalGrant 的 join；M4 才把 InstallLedger/RevocationSnapshot 纳入；状态机必须能表达 probation 与 rollback。
- **RetrievalExposure**：每次检索与注入的账本；没有它就不能声称 held-out，也不能判断技能是否被触发。
- **TransferReport**：M4 的跨宿主/模型/domain 迁移结论；M3 只在本地 adoption 上标 `local_only`，不生成 TransferReport、不承诺跨宿主。

最值得先做的 pipeline 不是自动合成技能，而是「对照式抽取 → 负经验账本 → 分阶段门控 → cue-first 检索与 exposure」：先用匹配成功对照把失败变成可证伪的 cue→lesson，再让满足 `rejection_class=proposal` 且有可观察 execution contrast 的被拒候选进入 negative ExperienceRecord，再用预执行硬门、隔离执行、机制/行为/效果/成本、独立 confirmation 四级门控把采用与回滚闭合。小样本默认走 probation，不直接 promote；promotion 必须有预注册 MDE、独立 confirmation 与两次独立 run 复现。

范围必须按架构 v1 重排，而不是把 M4 的东西塞进 M3：

- **M1**：单 Agent runtime；只保留 ContextBlockKind::Skill/Memory 枚举占位；不做 Experience library、Proposal ledger、Attribution、AssetRevision、AssetAdmission、检索注入、技能合成、Bundle/InstallLedger/RevocationSnapshot。
- **M2**：外部 Host Adapter 与评测；可以读手工 skill fixture 测试宿主能力，但不建立 Experience/Asset 生命周期；不做自动合成/采纳/共享。
- **M3**：本地 RSI 闭环：SkillAsset、AssetRevision、ExperienceRecord、ExperienceDecision、AssetAdmission（本地 scope）、RetrievalExposure、EffectClaim、Gate/rollback；不做跨宿主 TransferReport、InstallLedger 全量、RevocationSnapshot。
- **M4**：分发、信任分级、跨宿主迁移：InstallLedger 全量、RevocationSnapshot、TransferReport、certified_for_host、跨 Agent 共享。

最大证据缺口是 ORSI 侧零实现：没有 Skill/Experience 存储、准入、签名、版本化、检索或测试；参考实现的外部数字多为单 seed、聚合均值或不可复现的目录声明，不能当 ORSI 的 effect size。技能有效性、负迁移、检索精度、false avoidance、人工 adopt 成本与跨宿主迁移都没有实测。

### 关键发现

1. **Skill 与 Experience 必须是两个对象，不是一个 SKILL.md。**（reference-code-confirmed + inference）Skill 是可执行方法包，含 manifest、scripts、hooks、allowed-tools、permissions；Experience 是 cue→lesson 的证据记录，不应携带脚本。把两者塞进同一个 Markdown，gate 通过后无法判断该回滚脚本、触发条件还是证据结论，也无法做字段投影与组合归因。
2. **M0/ORSI 没有 Skill/Experience/Asset 实现，v1 的 Memory 与 Asset 双家是明确缺口。**（code-confirmed + doc-confirmed）M0 只有 Task/Run/Step/Proposal 四实体；v1 §7 同时把 Skill 列为 Memory 四层之一与 Asset 类型之一；GLOSSARY 仍把 Artifact 叫资产。M3 前必须先裁决：Memory 行是检索投影，AssetRevision 是权威 payload。
3. **AssetAdmission 是采用状态机，不是第二个 Proposal 状态机。**（doc-confirmed + inference）ProposalStatus 已有 draft/evaluating/approved/rejected/applied/rolled_back；AssetAdmission 只表达“某个 revision 在某个 scope/host 的部署采用”。两者必须有机械映射与唯一写入点，不能两边同时写 rejected/rolled_back。
4. **不可变 payload 不能含评测投影。**（inference）AssetRevision 创建后不可变，却含 eval_refs/claims；ExperienceRecord 含 use_log/outcome_refs/applied_in/status；这些只能在评测或使用后产生，追加会改 canonical hash。正确做法是 EffectClaim/EvidenceRecord/ExperienceState 作为 append-only 事件或投影，按 revision_id/experience_id 建索引。
5. **manifest_digest 必须分域。**（reference-code-confirmed + inference）SkillManifest、ArtifactManifest、BundleManifest 的 `manifest_digest` 是三个不同 preimage；直接复用裸名会产生“同 digest 不同对象”的歧义。必须定义 `skill_manifest_digest`、`artifact_manifest_digest`、`bundle_manifest_digest`、`content_digest`、`interface_digest`，各自域标签与 preimage，并加跨类型 digest 向量。
6. **小样本 gate 不能当统计门。**（doc-confirmed + inference）10 条任务只能方向性；gate=5、sd_diff=0.35 时 MDE 约 58pp；gate=6 约 50pp；30 到 60 个任务对应约 18 到 27pp，不是 20 到 30pp；30pp 约需 23 个任务，20pp 约需 50 个。小样本默认走 probation，不直接 promote；promotion 必须有预注册 MDE ≤ practical floor、独立 confirmation 与两次独立 run。
7. **held-out 必须独立，sealed 只能最终读一次。**（doc-confirmed + inference）如果 full confirmation 复用 gate 或 sealed，选择偏差会被算成效果；需要与 train/gate/sealed 互斥的 confirmation split，只用一次；sealed 每次研究只读一次，读取即 exposure；gate 轮换/补池必须有固定规则。
8. **被拒/失败不能全写负经验。**（doc-confirmed + inference）只有 `rejection_class=proposal` 且有可观察 execution contrast 时才写 negative ExperienceRecord；implementation/measurement/environment 失败写 NO_ENTRY/retry、FailureCase/Diagnosis 与 measurement_failure，不进 Experience。否则 judge_unavailable、infra_failure、timeout 会被固化成“避免 X”，造成 false avoidance。
9. **负迁移有三种不同泛化，不能混写。**（reference-code-confirmed + inference）RSIHub +14.0→+2.2 是 AHE 在 Terminal-Bench 2 上的 train→full，不是 RSIHub 自己的方法，也不是跨宿主；RSI-Anything 0.00 是 dev-selection 泛化；RSIGym 6 题→37 题是开发集→全集泛化。跨宿主结论只允许真正改变 host 的 paired 实验；EvoAgentBench 的 scaffold×model×domain 只能作跨模型/域。
10. **技能是可执行代码，默认不自动 adopt、不自动共享、不继承父权限。**（reference-code-confirmed + doc-confirmed）Claude 会对非 MCP 技能执行内联 shell，并把 allowed-tools 注入 alwaysAllowRules；frontmatter hooks 执行任意命令；SkillsGate 把 canonical 技能目录 symlink/copy 到多个 agent，remove 仍删共享 canonical；SkillCorpus 只记录 has_scripts，judge 不读脚本字节。治理单位必须是 manifest+files+scripts+hooks+allowed-tools+permissions+digest。
11. **安全硬门必须在执行之前，而不是 gate 顺序最后。**（doc-confirmed + inference）先做 schema/digest/文件清单/secret/injection/capability/permission/host lens/签名，再隔离执行，再做机制/行为/效果/成本；执行后做运行时安全复核。安全门未过时不得执行任何候选脚本。
12. **单用户没有第二个 principal，双人审批与团队共享必须后置。**（doc-confirmed + inference）v1 是单用户；shared/SEV1 双人审批、职责分离、独立鉴证需要 Team/PrincipalDirectory，放在团队版或 post-ADR。单用户只能标 SELF_ATTESTED，不能把“双人”写成普遍承诺。

### 对象模型

**总原则。** 双对象：Skill 归 Asset，Experience 归 Memory；单一权威：Memory 的 skill 只存指针，正文/manifest/files 归 Asset/CAS；单一身份三元组：artifact_id 逻辑身份、digest 内容身份、locator 位置；单一账本：BundleManifest、InstallLedger、ExposureLedger、Event 链各只有一套。

**唯一读取路径与分区。** 安装/检索顺序固定为 SkillCatalogEntry → AssetRevision → CAS；Memory 的 skill 行与 Catalog 都是派生视图；scope 只由 AssetAdmission 生成，write_grant 只由 Memory envelope 生成，禁止在 SkillAsset、Memory 指针、AssetAdmission 三处各自可写。v1 单用户统一 owner/workspace/agent/host/model/harness_version/environment；tenant/project 标 post-ADR，不在 M3 启用；pipeline 的硬过滤不再写 tenant/project。

| 类别 | 对象 | 权威/归属 | 说明 |
|---|---|---|---|
| 新增权威 | SkillAsset | Asset 逻辑身份 | skill_id、owner/scope、latest_revision_id；不含正文 |
| 新增权威 | AssetRevision | Asset 不可变版本 | revision_id、asset_kind、skill_manifest_digest、content_digest、interface_digest、files、permissions、targets、provenance、license；不含 eval/claim/exposure |
| 新增权威 | ExperienceRecord | Memory kind=experience，不可变 | cue、lesson、evidence_refs、counterevidence_refs、scope、conditions、contraindications、valid_from/valid_to、expires_at、polarity、content_origin、taint、authority、content_hash、derived_from；不含 status/use_log/outcome |
| 新增权威 | AssetAdmission | Event 链 + 投影 | 某 revision 在某 scope/host 的采用；status、gate_decision_ref、approval_grant_ref、probation_until、rollback_ref、certified_for_host、admission_id |
| 新增权威 | RetrievalExposure | Event 链 + 投影 | 每次检索/注入的候选、选中、token、exposure、outcome_refs |
| 新增权威（M4） | TransferReport | Event 链 + CAS | 跨宿主/模型/domain 迁移；per_host_admission_refs、CI、MDE、negative_transfer_evidence |
| 既有具体化 | EffectClaim | Event 链 + EvalReport | 效应声明；eval_contract_id、pap_id、eval_report_id、effect、CI、MDE、scope、expiry；不叫 Claim |
| 投影/结果值 | ExperienceState | 从 ExperienceRecord + 事件重建 | status、use_log、outcome_refs、applied_in、stale_at、quarantine_until、tombstone_at |
| 投影/结果值 | ExperienceDecision | Event 链 | NO_ENTRY/OBSERVATION_ONLY/CANDIDATE/NEGATIVE_CANDIDATE + reason_code + execution_contrast + do_not_relearn_key |
| 投影/结果值 | GateDecision | Event 链 | verdict=pass/provisional/full_confirm/reject/needs_more_evidence；AssetAdmission 引用 |
| 子对象 | SkillManifest | AssetRevision canonical bytes | triggers、preconditions、verification_checks、entrypoint、scripts、hooks、allowed_tools、token_cost、host_renderings |
| 派生视图 | SkillCatalogEntry | 从 AssetRevision 重建 | 检索视图；不写入 |
| 纯复用 | ArtifactManifest、BundleManifest、InstallLedger、RevocationSnapshot、Proposal、EvalContract、EvalReport、PAP、TaskCard、VerifierSpec、JudgeSpec、SplitManifest、ExposureLedger、SealedAllowlist、ApprovalGrant、FailureCase、Diagnosis、Attribution | 既有研究 | 不另造第二套 |

**对象计数。** 新增权威是 6 个（SkillAsset、AssetRevision、ExperienceRecord、AssetAdmission、RetrievalExposure、M4 TransferReport）；EffectClaim 是评测效应声明，与团队 attestation 的 Claim 分开；ExperienceState/GateDecision/SkillCatalogEntry 是投影/结果值，SkillManifest 是子对象；PAP、TaskCard、VerifierSpec、JudgeSpec、SplitManifest、ExposureLedger、SealedAllowlist、ApprovalGrant 全部复用，不在“六个”里。

**身份与 digest。** `skill_manifest_digest = sha256("orsi.skill.manifest.v1\n" || ORSI-CANON-1(skill_manifest_core))`；`artifact_manifest_digest = sha256("orsi.artifact.v1\n" || ORSI-CANON-1(artifact_manifest_core))`；`bundle_manifest_digest` 沿用 Distribution 的域分隔；`content_digest = sha256(payload bytes)`；`interface_digest = sha256("orsi.skill.interface.v1\n" || ORSI-CANON-1(triggers/preconditions/inputs/outputs/allowed_tools))`。Skill 身份用 `skill_manifest_digest`，签名 subject 仍是 `bundle_manifest_digest`；验证顺序是 bundle 签名→manifest 字节一致→skill_manifest_digest→content/interface digest→admission。禁止裸名 `manifest_digest`。

**AssetRevision.asset_kind。** 至少 `skill`、`prompt_fragment`、`workflow`、`runtime_policy`、`context_policy`、`verification_check`、`tool_config`、`memory_template`、`eval_suite`；Diagnosis 的 missing_skill/prompt_gap/context_loss/verification_gap/tool_misuse 必须映射到存在的 kind，不能全塞进 skill。Distribution 的 asset bundle 类型必须同批扩展。

**ExperienceRecord 硬约束。** 不得含代码块、命令、文件清单、hooks；只允许“cue→lesson（可观察动作 + 检查）+ 例外”；给最大长度/步骤数；同一 cue 同时命中 Skill 与 Experience 时，Skill 优先、Experience 只作补充，并去重；同 cue 负经验反复出现且可写成 procedure 时才允许升级为 Skill，升级本身走同一 Gate。

**ExperienceState。** status 取 candidate、active、stale、disputed、quarantined、superseded、expired、refuted、archived；`stale_at/stale_reason` 由 instrument/asset content_hash/environment/model 变化派生；`quarantine_until/quarantine_reason`；`tombstone_at/retention_class`。冲突裁决沿用诊断研究：positive 与 negative 同 cue 先比 scope/证据/write_grant；两条 E3 矛盾进 disputed；不得用相似度合并。

**AssetAdmission 状态机。** status 取 staged、probation、adopted、rejected、failed、deprecated、rolled_back、revoked；`GateDecision.verdict` 取 pass、provisional、full_confirm、reject、needs_more_evidence。迁移：

| 迁移 | 事件 | actor | 条件 |
|---|---|---|---|
| staged→adopted | admission/adopted | Kernel + ApprovalGrant | GateDecision=full_confirm；独立 confirmation 通过；Grant 有效 |
| staged→probation | admission/probation_started | Kernel | GateDecision=provisional；小样本或未确认 |
| probation→adopted | admission/adopted | Kernel + ApprovalGrant | 独立 confirmation 通过；Grant 有效 |
| staged→rejected | admission/rejected | Kernel | GateDecision=reject 或 needs_more_evidence 后人工拒绝 |
| staged/probation→failed | admission/failed | Kernel | implementation/measurement/environment 失败；不写负经验 |
| adopted→deprecated | admission/deprecated | Kernel/Policy | 过期或新版本取代；可安装但警告 |
| adopted/probation→rolled_back | admission/rolled_back | Kernel + ApprovalGrant | Monitor 触发或人工 rollback |
| any→revoked | admission/revoked | Kernel + security event | M3 本地安全事件/ApprovalGrant；M4 加 RevocationSnapshot 与离线传播 |

- `GateDecision` 是独立结果值；`AssetAdmission` 只引用 decision_id，不复制 gate 字段。`ProposalStatus` 只表达评测前候选状态；AssetAdmission 只表达部署采用；两者有机械映射，禁止双写 rejected/rolled_back。

| ProposalStatus | AssetAdmission |
|---|---|
| draft/evaluating | 不创建 admission；候选仍在 Proposal |
| approved | 创建 staged 或 probation；不等于 adopted |
| rejected | 默认无 admission；只有已经 staged 的部署才写 rejected |
| applied | adopted |
| rolled_back | rolled_back |

- 唯一写入规则：ProposalStatus 由 Proposal 命令写；AssetAdmission 由 admission 命令写；两者不得在同一事务里各自写 rejected/rolled_back。
- M3 本地 Admission 需要本地 ApprovalGrant；若 ApprovalGrant 尚未实现，AssetAdmission 只能停在 staged/probation，不能 adopted，也不能声称 M3 完成；不得用模型自报或 SELF_ATTESTED 替代人工批准。M4 的 InstallLedger/RevocationSnapshot 只扩展同一 admission，不另造状态机。
- `certified_for_host` 唯一权威放 `AssetAdmission`；TransferReport 只存 `per_host_admission_refs`，不复制 host/model/expiry；EffectClaim 只记录 eval scope，不重复 host cert。

### 资产生命周期与 Pipeline

1. **采集。** 输入 TraceEvent、Host Adapter 事件、tool result、WorkspaceSnapshot、verifier 输出、用户纠正、Approval 记录；输出去重、tool pairing、capture_status、missing_data、provenance/taint 的轨迹。缺失写 missing_data，不得映射为 0 或失败。
2. **筛选。** 按可学习性、可验证性、因果可识别性筛选；失败侧保留 event_range、first_deviation_seq、expected/observed、signal_source；成功侧保留 procedure、verification_check、可观察 cue；同一 task_family 内做成功/失败配对。只有 outcome 标签、没有 success control、capture 不足，不得进入抽取。
3. **提取。** 按 Diagnosis disposition 分流：missing_skill→Skill；prompt_gap→Prompt Fragment；context_loss→Context Policy；verification_gap→Verification Check；tool_misuse→Tool Config；execution_lapse→Experience 或提醒；environment_host→不生成资产。抽取器必须回答“什么可观察 cue 下执行什么动作、怎么验证”，答不出就 NO_ENTRY；抽取器与 proposer 分离。
4. **预执行硬门。** schema/未知字段拒绝；skill_manifest_digest 重算；文件逐项 sha256/size/mode；scripts/hooks/allowed-tools inventory；secret/PII/injection 扫描；license/SPDX；capability/permission diff；拒绝绝对路径、symlink、hardlink、device、install script；host lens；签名/撤销检查。未过不得执行任何候选脚本。
5. **隔离执行。** 在 staging workspace / Tool Runtime 沙箱内做 smoke、activation、routing、trigger；M1 不执行第三方技能脚本；M2 才引入 Verified backend；M3 只在 ORSI-owned runtime 内执行。
6. **机制/行为/效果/成本。** 机制有效：能部署、加载、触发；行为有效：预注册失败任务 flip 且非测试可见性/judge 漂移；效果：任务级 paired delta 超过噪声带、CI 排除 0、回归未超带；成本：同预算不劣；安全：运行时复核。顺序否决，不用加权总分；等分/噪声带内/证据不足保留父版。
7. **独立 confirmation。** 与 train/gate/sealed 互斥的 confirmation split，只用一次；sealed 每次研究最终只读一次；gate 读取即 exposure；gate 轮换/补池固定规则；禁止同一批任务同时用于候选选择与确认。
8. **adopt/probation。** 小样本默认 probation；promotion 需要独立 confirmation、预注册 MDE ≤ practical floor、两次独立 run、ApprovalGrant、rollback target、InstallLedger plan。默认 manual，不自动 adopt、不自动共享；单用户 shared/SEV1 双人不可用，只标 SELF_ATTESTED。
9. **检索/监控。** 硬过滤 owner/workspace/agent/host/model/harness_version/environment/status/expiry/revocation/capability；cue feature 精确匹配；FTS/dense/tag/RRF；排序 cue overlap/evidence/reliability/recency/cost；gate 失败默认空注入，不 fail-open 回退 top-N；每次写 RetrievalExposure；monitor stale、回归 canary、false-avoid、检索精度、judge 漂移。
10. **弃用/撤销。** deprecated 可安装但警告；frozen 阻止新安装/升级但允许精确 digest 重装；revoked 由 resolver 拒绝新安装、dispatch 检查 block_run、doctor 标记已安装；Experience 到期退出 active 检索但保留 payload；quarantine 只读、禁检索、带 TTL；删除走 tombstone 闭包；active process 的 kill/checkpoint/drain 未实现前只能承诺“下次 dispatch 拒绝”，不能承诺“撤销即停”。

### 评测与迁移

**P1/P2 定义。** P1 是 10 条真实任务的方向性 pilot，只报 directionally consistent、no clear direction、inconclusive；P2 是 30 到 60 条任务的预注册统计门，才允许按主端点做检验并报 CI/MDE/power。本文所有“有改进”“validated_transfer”都只能来自 P2 或独立 confirmation；P1 只能产出候选与假设。

**分析单位。** task 是配对与重抽样单位；trial 不独立；eval 是一次 EvalContract 执行，不是样本。主分析只在 task 级做配对差；trial 报 outcome/reward/owner/cost；eval 报 SCORED/UNSCORED 与 contract_id。

**切分。** train（诊断与候选生成）、gate（采用门）、confirmation（独立确认，只用一次）、sealed（最终只读一次，不进入 proposer/diagnosis judge/Experience 检索/日志）、transfer（跨宿主/模型/域，不与主实验池化）。gate 一旦读取即 exposure，不能再算同一候选 held-out。Experience 的验证不能与 Skill 的 gate 共用同一批任务；Experience 至少需要不同 task/run/seed 的两条独立失败、一个匹配成功对照（同 task_family/environment/model/harness_version）与一次 held-out 单类型干预；同 task 的失败/成功对照只能记 E2 假设，不能单独激活。

**K 与 MDE。** K 建议 2 起步、3 到 5 用于正式结论；K=2 只报 flip rate/一致率，K≥3 才报 ICC 且标描述性。主指标 pass@1 加 pass^2/pass^3；同时报每任务 c/n、flip rate、within-task SD。MDE：n=10、sd_diff=0.35 约 34pp；gate=5 约 58pp、gate=6 约 50pp、sd_diff=0.5 约 83pp；30 到 60 个任务对应约 18 到 27pp；30pp 约需 23 个任务，20pp 约需 50 个。少于 30 个任务只作方向性；P2 才允许按预注册主端点做检验，并报 CI、MDE、power、n、ICC、missing、coverage 与成本。

**体验复用三臂。** 空库、满库、负经验库，再加 size-matched 随机/无关库臂；固定 token 预算与注入条数；指标：重复失败率、false avoidance、precision@k/recall@k、stale hit、注入 token、exposure coverage、p50/p95 延迟、库规模。禁止用“满库优于空库”直接推“经验有效”；库增长按 precision、false avoidance、成本、过期率淘汰。

**负迁移。** 任务级配对，不只看总体均值；指标：per-task delta 符号翻转率、CI 上界、回归集触发、wrong submissions/unsafe action、成本。负迁移默认 quarantine，不删除；写 negative ExperienceRecord，标 transfer_status=negative_transfer，resolver 与 dispatch 两侧阻断；只有重新验证并 supersede 后恢复。负对照至少包括 poisoned skill、host-specific skill、已知有害编辑。

**迁移判定。** `validated_transfer` 需要 per-host AssetAdmission + EvalReport，CI 排除 0、MDE ≤ practical floor、两次独立 run、instrument 未 STALE、transfer 任务与源资产 train/gate disjoint、exposure 已登记；`negative_transfer` 需要 CI 上界 < -MDE 或确定性 harm 检查，不接受单次符号翻转。`local_only` 是默认；`probation` 是目标 scope 小样本已验证；`certified_for_host` 只在 AssetAdmission 上，instrument 变化即过期。

**假迁移纠正。** RSIHub +14.0→+2.2 是 AHE 在 Terminal-Bench 2 上的 train→full，不是 RSIHub 自己的方法，也不是跨宿主；RSI-Anything 0.00 是 dev-selection 泛化；RSIGym 6 题→37 题是开发集→全集泛化；EvoAgentBench 的 scaffold×model×domain 只能作跨模型/域，不称跨宿主。TransferReport 必须与 split 泛化、selection 泛化、sample-size 泛化分开命名与报告。

**统计纪律。** 两次独立 run 复现；预注册单一主端点；记录 candidates_tried、selection rule、gate 复用次数；主分析用 Holm/BH 或 alpha spending，给 FWER 预算；cross-arm 隔离 memory/Experience/cache/模型会话/检索，并加 canary 泄漏断言；judge 失效记 None 不进候选失败分母；sealed/gold 不出现在合成、检索、日志。

### 治理与供应链

- **权限。** permissions 是 request，不是授权事实；effective = requested ∩ policy ∩ approval；权限 code 闭集 fs.read/fs.write/fs.exec/net.connect/env.read/secret.use/model.invoke/memory.write/asset.apply/process.spawn/host.config.write；scope 用 typed schema；权限升级即 permission_escalation，换 scope 也算升级；依赖不继承权限；未知 code/scope fail-closed。
- **执行。** 脚本只在 Tool Runtime 沙箱内执行，不在安装期执行；AssetBundle 无 install script；M1 不执行第三方技能脚本；M2 才引入 Verified backend；宿主原生执行面（Claude 内联 shell/hooks、Codex MCP 安装）是 residual risk，必须显式披露。
- **签名。** 签名对象是 manifest.json 的精确 canonical bytes；验证器先要求 archive 中 manifest 字节逐字节等于 canonical 输出，再验 DSSE；多签名满足 threshold，不能“任意一个有效即通过”；签名只证明 publisher 与字节，不证明构建干净或行为安全。
- **审批。** ApprovalGrant 必须 AND 绑定 principal、action_digest、plan_hash、skill_manifest_digest/revision_id、tool id/version、capability_set_hash、isolation_profile_digest、policy_version、scope、expiry、nonce；任一字段变化使 Grant 失效；headless 无 answerer 返回 approval.unavailable 并退 4；auto-adopt 默认关，若 opt-in 只允许 local/A0/A1/无 scripts/hooks/net/签名策略 Grant/canary/一键 rollback/ledger。
- **单用户与团队。** v1 单用户；shared/SEV1 双人审批、职责分离、独立鉴证需要 Team/PrincipalDirectory，放团队版或 post-ADR；单用户只能标 SELF_ATTESTED；不能把“双人”写成普遍承诺。
- **taint/secret/隐私。** ContentOrigin source 增加 skill/memory；自由文本 skill/AGENTS.md 固定 T4/T5 external；taint sticky；检索内容渲染为 untrusted data block；lesson/evidence_refs 也做 secret/PII/sealed 扫描；sealed/gold/grader 不进合成、检索、日志；secret 只走 broker/lease，不进 prompt/argv/event/CAS。
- **撤销与 GC。** AssetRevision 的 skill_refs 绑定 (asset_id, revision_id, skill_manifest_digest, admission_id, revocation_epoch)；ExperienceRecord 引用 revoked skill 时退出 active 检索；GC roots 包含 active admission、未过期 EffectClaim、active ExperienceRecord 的 skill_refs；撤销不是删除目录，未实现 active process kill/checkpoint/drain 前只承诺下次 dispatch 拒绝。
- **审计。** 安全事实写同一 append-only 事件链；事件包括 asset.installed/applied/rolled_back/revoked、admission.*、retrieval.recorded、experience.*、transfer.reported、security.event；payload 只放 ID/状态/CAS ref；治理层自身（policy bundle、gate、scanner、revocation snapshot）也要版本、签名、shadow 与回滚。

### v1 与里程碑修订

- §6.1 闭环改为 Observe → Diagnose → Propose → Evaluate → Attribute → Gate → Apply → Monitor → Consolidate → Rollback；Attribute/Consolidate 在 M3 可折叠实现，但必须产生独立事件与记录。
- §6.2 的 Experience library 一行拆成双对象：Skill 归 Asset（AssetRevision，kind=skill），Experience 归 Memory（kind=experience）；ExperienceRecord 不可变，ExperienceState 是投影；补 contraindications、transfer_status、polarity、rejection_class、skill_refs；NO_ENTRY 合法；expires_at 必填。
- §6.2 增加 AssetAdmission、ExperienceDecision、RetrievalExposure、EffectClaim；它们不是第二个 Proposal ledger，而是 Proposal/EvalReport/Gate/ApprovalGrant 的 join 与投影；M4 才把 InstallLedger/RevocationSnapshot 纳入。
- §6.2 Gate 顺序固定为预执行硬门 → 隔离执行 → 机制有效 → 行为有效 → 效果 → 成本 → 运行时安全复核；小样本默认 probation；promotion 需要独立 confirmation、预注册 MDE、两次独立 run；gate 读取即 exposure。
- §7 裁决 skill 双家：Memory 四层中的 skill 只保留指针行（asset_id、revision_id、skill_manifest_digest、scope、write_grant），正文/manifest/files 归 Asset/CAS；AssetRevision 是唯一权威版本记录；Memory content_hash 只算 Memory 记录自身 canonical payload。
- §7 资产类型增加 AssetRevision、SkillManifest 与 AssetKind 扩展：skill、prompt_fragment、workflow、runtime_policy、context_policy、verification_check、tool_config、memory_template、eval_suite；Distribution 的 asset bundle 类型同批扩展。
- §11 明确技能是可执行资产：scripts、hooks、allowed-tools 纳入 permission request；effective=requested∩policy∩approval；AssetBundle 无 install script；脚本只在 Tool Runtime 沙箱执行；签名不把自由文本升为指令；M1 不执行第三方技能脚本。
- §11 ContentOrigin source 增加 skill 与 memory；自由文本 skill/AGENTS.md 固定 T4/T5 external；taint sticky；Experience 只以 data block 注入；sealed/gold/grader/secret 不进检索、合成、日志。
- §14 M1：单 Agent runtime，仅保留 ContextBlockKind::Skill/Memory 枚举占位；不做 Experience library、Proposal ledger、Attribution、AssetRevision、AssetAdmission、检索注入、技能合成、Bundle/InstallLedger/RevocationSnapshot。
- §14 M2：外部 Host Adapter 与评测；可读手工 skill fixture 测试宿主能力，但不建立 Experience/Asset 生命周期；不自动合成/采纳/共享；Attribution/Experience 仍归 M3。
- §14 M3：本地 RSI 闭环：SkillAsset、AssetRevision、ExperienceRecord、ExperienceDecision、AssetAdmission（本地 scope）、RetrievalExposure、EffectClaim、Gate/rollback；不做跨宿主 TransferReport、InstallLedger 全量、RevocationSnapshot。
- §14 M4：分发、信任分级、跨宿主迁移：InstallLedger 全量、RevocationSnapshot、TransferReport、certified_for_host、跨 Agent 共享；TransferReport 只在 M4 出现。
- §14 M3 退出：至少一个真实失败产生 FailureCase→Diagnosis→Attribution 并生成 SkillRevision 或 ExperienceRecord 达到 active 且 evidence 可解析；至少一个 NO_ENTRY；至少一个候选被 Gate 拒绝；至少一个 probation→adopted；至少一次 rollback；sealed/gold 不出现在合成/检索/日志。
- 术语表：Artifact=内容寻址产物，Asset=可版本化 harness 资产，Skill=Asset kind=skill 的可执行方法包，Experience=Memory kind=experience 的 cue→lesson 证据记录；EffectClaim 是效应声明，Claim 保留给团队 attestation；删除“Artifact（资产）”双关。

### 避免

- 不要把 Skill 与 Experience 塞进同一个 SKILL.md/CLAUDE.md/playbook；gate 通过后无法判断回滚什么。
- 不要用版本字符串、路径或名字当内容身份；semver 只用于选择与展示，path 会漂移，name 会重名。
- 不要无 gate 自演化；SkillOpt 无 gate 五夜从 0.554 崩到 0.026（-52.8pp），但 auto_adopt 实际是 opt-in 默认关，不要误写成默认开。
- 不要把点估计 gate 当统计门；没有 CI/MDE/噪声带/held-out 轮换只能防灾难，不能证明改进。
- 不要把小样本 gate 通过写成“有改进”；10 条只方向性，gate=6 MDE 约 50pp；promotion 要独立 confirmation 与两次复现。
- 不要复用 gate 或 sealed 做 confirmation；confirmation 必须独立、只用一次；sealed 每次研究只读一次。
- 不要把被拒/失败全写负经验；只有 proposal 拒绝且有 execution contrast 才写；implementation/measurement/environment 失败写 NO_ENTRY/retry。
- 不要把一次失败写成 always/never；负经验要 scope、expires_at、supersedes、contraindications、争议机制。
- 不要把 split 泛化、dev-selection、样本量差异写成跨宿主迁移；RSIHub/RSI-Anything/RSIGym 是三类不同泛化。
- 不要让检索 gate 失败时 fail-open 回退 top-N；默认空注入，不把不确定条目塞进上下文。
- 不要全量正文注入或整簇 always:true；按 cue 检索 0-2 条 Skill/Experience，固定 token 预算。
- 不要把同一份 SKILL.md 复制到多个宿主；编译 per-host rendering，独立 digest 与 claim。
- 不要按名字或共享 canonical 递归删除技能；按 manifest_digest 与 ownership 删除，已安装实例仍可能运行。
- 不要把扫描通过当安全边界、把签名当安全证明；合法签名的恶意技能仍会通过，边界是 capability/沙箱/撤销/回滚/审计。
- 不要把 allowed-tools/manifest permissions 当授权事实；effective 必须由 Kernel 计算。
- 不要在安全硬门之前执行候选脚本；预执行硬门不过就停止。
- 不要把 ApprovalGrant 只绑 action_digest 或 plan_hash 之一；必须 AND 绑定全部身份字段。
- 不要在单用户产品里承诺双人审批、SoD、独立鉴证；单用户只能 SELF_ATTESTED，团队版后置。
- 不要让 ExperienceRecord 含脚本/命令/hooks；Experience 只写 cue→lesson+检查，升级 Skill 走同一 Gate。
- 不要让 Memory 层存 Skill 正文；Memory 只存指针，AssetRevision 是权威。
- 不要让 AssetRevision 含 eval_refs/claims 或 ExperienceRecord 含 use_log/outcome/status；这些是投影，追加会改 hash。
- 不要复用裸名 manifest_digest；skill/artifact/bundle 分域，加跨类型 digest 向量。
- 不要在检索/合成/日志里出现 sealed/gold/grader/secret；lesson 与 evidence_refs 也要扫描。
- 不要让 revoked skill 仍被 Experience 引用；skill_refs 绑 admission_id/revocation_epoch，GC roots 加强边。
- 不要用“满库优于空库”证明经验有效；加 size-matched 随机库、固定 token/条数、precision/false avoidance/stale hit。
- 不要把 judge 当唯一 gate；judge 失效记 None，不进候选失败分母；同源 judge/diagnoser/proposer 要隔离。
- 不要把技能合成、AssetAdmission、TransferReport 塞进 M1/M2；M3 只做本地，M4 才跨宿主/分发。
- 不要让 AssetAdmission 与 Proposal 双写 rejected/rolled_back；两者机械映射，唯一写入。
- 不要把 certified_for_host 复制到 TransferReport/AssetRevision/EffectClaim 三处；唯一权威在 AssetAdmission。
- 不要把 book-to-skill 的 ~4,000 token 当硬限制；它是示例预算，Codex/DSH 有各自真实上限。

### 开放问题

- 双对象是否过度设计；能否对外只暴露一个 authoring surface，对内保留 Skill 与 Experience 两条记录。
- Skill 粒度：一个 SKILL.md 目录是一个 asset 还是 bundle；body 与 script 同时改算一种还是两种 mutation。
- cue 表示用自由文本、结构化 features 还是二者并存；谁负责匹配；CJK/tokenizer 差异如何校准。
- 负经验默认是否注入；false avoidance 容忍度；是否只允许 negative candidate 不进 active 检索。
- 严格统计门在小样本下不可执行；probation 的默认期限、升级条件与回滚触发是什么。
- gate 轮换/补池的粒度是 task、repo 还是 task_family；exposure 账本如何跨代继承。
- 跨宿主任务等价性如何建立；BYOA observe-only 下能否 certified_for_host，还是只能 local_only。
- 撤销如何强制到运行中 dispatch 与宿主原生副本；active process kill/checkpoint/drain 选哪个。
- 组合语义谁裁决；requires/conflicts/precedence 由 manifest、resolver 还是人工；replace/prepend/append/wrap 是否足够。
- 经验何时升级为 Skill；同 cue 负经验反复出现是否足够；diagnoser 与 proposer 如何保持分离。
- Memory skill 指针的 GC roots 与悬空引用；每次检索校验 skill_manifest_digest 的成本。
- license/数据驻留如何跨组织共享；SPDX 兼容性能否自动判定；合成技能引用上游内容谁负责。
- 用户是否愿意维护 expires_at/contraindications/两个对象；自由文本能否自动补全且保持可验证。
- judge 与确定性 gate 如何分工；judge 只排序还是也做准入；judge 漂移如何检测。
- 事件命名如何演进：asset.* 与 rsi.* 是否并存；asset_id/revision_id/experience_id/effect_claim_id 进 Event v2 还是 v3。
- 宿主原生 skill 目录、transcript、rollout 的删除闭包边界；ORSI 只能管理自己的面时如何表达“零残留”不是承诺。
- 单用户 Claim 只能 SELF_ATTESTED；团队 Gate 如何避免 sybil；Team/PrincipalDirectory 何时引入。
- 技能组合的 capability 并集与行为交互如何测；组合后是否必须重跑 tree-wide gate。
- 负经验库的规模、淘汰与检索优先级；如何避免 negative 条目压过 positive。
- M3 本地 adoption 与 M4 跨宿主迁移的接口如何拆；TransferReport 是否只在 M4 出现。

### 证据缺口

- not-found：ORSI 仓库内没有 Skill/Experience/Asset 的存储、准入、签名、版本化或测试实现；M0 只有 Task/Run/Step/Proposal 四实体。
- not-found：没有任何参考实现同时具备 cue、lesson、evidence、confidence、scope、owner、expires_at、supersedes、contraindications、polarity、use_log、outcome_refs 的完整 ExperienceRecord。
- not-found：没有持久负经验库的实测；SkillOpt 的 rejected_edits 只进 report/step buffer，ModularRSI 的 TABOO 未评测，EverOS 的 retire 明写未实现。
- not-found：没有技能级负迁移数据集同时覆盖 Claude Code 与 Codex；EvoAgentBench 只有 scaffold×model×domain，不是跨宿主。
- not-found：没有 skill-to-skill 依赖、版本区间、语义冲突或正文组合的实现；组合后的 capability 并集与行为交互未测。
- not-found：没有宿主把 content digest 作为 skill 身份，也没有宿主级撤销传播；SkillsGate 的 remove 与共享 canonical 冲突。
- not-found：没有检索精度、触发率、误触发率、false-avoid、注入 token、exposure coverage 的实测。
- not-found：没有 poisoned skill/experience 的真实 ASR 数据，也没有自适应红队；SkillCorpus 只有一条 malware 正则加 LLM judge。
- not-found：没有 ORSI 的 matched no-skill arm、per-task paired CI 与 negative_transfer 实测；TransferReport 只是候选。
- not-found：没有跨宿主 TransferReport 的公开协议或数据集；certified_for_host 只有设计。
- not-found：没有隐私/PII/secret 的端到端实验；SkillOpt 的 redaction 不覆盖 proposed_SKILL.md/proposed_CLAUDE.md。
- not-found：没有人工 adopt 的用户研究；permission diff 可读性、review 疲劳、误接受率、双人审批成本未知。
- not-found：没有成本账本；P2 180 到 600 runs、每接受候选成本、检索延迟、人工 review 分钟与 backlog 未测。
- not-found：没有验证 skill_manifest_digest 是否覆盖 executable bit、权限与跨平台语义；Harbor content_hash 不覆盖 exec bit 是已知反例。
- not-found：没有 sealed/gold 执行层隔离实测；RSIHub sealed enforcement 仍是 convention。
- not-found：没有 model/host 升级后的 stale/revalidation/certified_for_host 过期数据。
- not-found：没有证明 gate/scanner/policy bundle 自身可版本化、shadow 与回滚。
- not-found：外部数字未复现；本轮只读参考项目与文档，未运行 SkillOpt/RSIHub/RSIGym/EvoAgentBench/SkillCorpus/SkillsGate，所有外部数字都是仓库或文档自报。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| M0 只有 Task/Run/Step/Proposal 四实体；ProposalStatus 六态；EventDraft 无 proposal_id | ORSI `packages/orsi-core/src/types.rs:176-225,301-309` | code-confirmed |
| v1 §7 同时把 Skill 列为 Memory 四层与 Asset 类型；GLOSSARY 仍把 Artifact 叫资产 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):166-178；[GLOSSARY](../GLOSSARY.md):55-57 | doc-confirmed |
| SkillOpt 无 gate 五夜 0.554→0.026（-52.8pp）；auto_adopt 默认 off | SkillOpt `docs/sleep/RESULTS.md:43,47-48`、`plugins/README.md:186`、`plugins/openclaw/config.json:26` | reference-code-confirmed |
| SkillOpt rejected edits 只进 report/step buffer | SkillOpt `skillopt_sleep/cycle.py:77-80`、`consolidate.py:135-160` | reference-code-confirmed |
| RSIHub +14.0→+2.2 是 AHE 在 Terminal-Bench 2 的 train→full，不是跨宿主 | RSIHub `README.md:248-283` | reference-code-confirmed |
| RSI-Anything dev-selected 0.00（95% CI [0.00,0.00]），wrong submissions 9→21 | RSI-Anything `tasks/gui/docs/RESULTS.md:107-119` | reference-code-confirmed |
| RSIGym 6 题开发增益未转化为 37 题整体提升（56.26 对 56.66） | RSIGym `README.md:94` | doc-confirmed |
| EvoAgentBench 96 格中 17 格负迁移，最差 -36.3pp；scaffold×model×domain | EvoAgentBench `src/data/leaderboard.csv:2-97`、`src/components/ResearchNarrative.tsx:62-79` | reference-code-confirmed |
| Claude 非 MCP skill 执行内联 shell，allowed-tools 注入 alwaysAllowRules | Claude `src/skills/loadSkillsDir.ts:371-396` | reference-code-confirmed |
| Codex skill 渲染有 2% 上下文/10k token/8k 字符/8k bytes 等预算 | Codex `codex-rs/ext/skills/src/render.rs:19-23` | reference-code-confirmed |
| SkillsGate remove 按 agent 过滤后仍删 canonical 与全局 lock | SkillsGate `packages/cli/src/commands/remove.ts:73-80` | reference-code-confirmed |
| SkillCorpus 只有一条 malware 正则；unjudged active skills 只警告 | SkillCorpus `curate/safety.py:19-31`、`curate/safety_gate.py:66-78` | reference-code-confirmed |
| book-to-skill 示例 SKILL.md 约 4,000 token，不是硬限制 | book-to-skill `README.md:74` | doc-confirmed |
| M1 非目标：不做 Experience library/Proposal ledger/Attribution；M1 只留 Skill/Memory 枚举占位 | [M1 规格](../plans/2026-11-03-m1-runtime-implementation.md):34,245 | doc-confirmed |
| Evaluation 的 P1/P2、MDE、confirmation、sealed 规则 | [评测研究](2026-11-03-evaluation-benchmark-design.md):158-176,250,264 | ORSI 文档 |
| Diagnosis 的 ExperienceEntry 准入、NO_ENTRY、冲突与负经验 | [RSI 诊断](2026-11-03-rsi-diagnosis-attribution.md):83-103 | ORSI 文档 |
| Distribution 的 BundleManifest/InstallLedger/RevocationSnapshot 三层 digest | [分发研究](2026-11-02-distribution-supply-chain.md):96-138 | ORSI 文档 |
| Workspace/Artifact 的 ArtifactManifest/HandoffBundle identity | [Workspace/Handoff](2026-11-02-workspace-artifact-handoff.md):114-124 | ORSI 文档 |
| Security 的 ContentOrigin/taint/ApprovalGrant/单用户 | [安全治理](2026-11-03-security-governance.md):93-107 | ORSI 文档 |

## 适用边界

- 本文基于 ORSI 源码与既有研究、参考项目静态阅读；未运行 SkillOpt/RSIHub/RSIGym/EvoAgentBench/SkillCorpus/SkillsGate，未做技能 adoption、负迁移、检索或跨宿主实验。
- M0 只有四实体；M1 尚未实现；M2/M3/M4 的对象、事件与阈值都是候选，不是已落地能力。
- 参考实现的外部数字多为单 seed、聚合均值或文档自报；RSIHub +14.0/+2.2、RSI-Anything 0.00、RSIGym 56.26/56.66 都只是证据类型示例，不是 ORSI 的 effect size。
- 本文只覆盖本地优先、单用户起步的技能/经验资产层；团队共享、跨宿主迁移、公开市场与合规鉴证属于 M4/post-ADR，不作为 M3 承诺。
- 技能是高危可执行资产；签名、扫描与 judge 都不是安全证明，真正的边界是 capability、沙箱、撤销、回滚与审计。M1 不执行第三方技能脚本。
- 文中 SkillAsset、AssetRevision、ExperienceRecord、ExperienceState、AssetAdmission、RetrievalExposure、TransferReport、EffectClaim、GateDecision、SkillCatalogEntry 均为候选；v1 仍是 draft，落地前需 ADR、术语表登记与同批里程碑修订。
- 参考项目与第三方资料的许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。