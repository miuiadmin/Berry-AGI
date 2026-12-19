# Agent 事故响应与可验证审计：检测、containment、取证包与单用户降级

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：只读核对 ORSI 安全/控制面/存储/分发/M1 规格与参考实现，回答 Agent 事故如何分类、哪些能机械检测、如何 containment、取证包如何离线验证、单用户与团队如何分工；本文是候选协议，不是已实现能力。

## 问题

[安全治理研究](2026-11-03-security-governance.md) 已定义威胁模型、ContentOrigin/taint、PolicyDecision/PEP、ApprovalGrant、Incident/ContainmentAction/ForensicBundle/CustodyEvent 与 residual risk；[控制面研究](2026-11-02-control-plane-surfaces.md) 已定义 daemon、审批、多客户端与 audit export；[存储研究](2026-11-02-storage-durability-lifecycle.md) 已定义 retention、backup、legal hold 与 key escrow；[分发研究](2026-11-02-distribution-supply-chain.md) 已定义 RevocationSnapshot；[M1 规格](../plans/2026-11-03-m1-runtime-implementation.md) 已明确 M1 不做 Incident、签名审计、key custody、WorkspaceSnapshot。问题是：

- 事故有哪些类型；哪些能机械检测，哪些只能人工判断，哪些只能事后取证，哪些不能承诺。
- containment 的顺序是什么；kill、checkpoint、drain、quarantine、revoke、rollback、compensate 的边界与副作用是什么。
- ForensicBundle 应包含什么；区间、CAS、custody、签名、锚点、redaction 如何离线验证；哪些只能证明“自上次锚点以来 tamper-evident”。
- 单用户没有 on-call、第二 principal、daemon；哪些 IR 流程必须降级，哪些只能等团队版。
- Incident、SecurityEvent、FailureCase、Eval failure 如何区分；哪些事件能创建/推进 Incident；M1/M2/M3/M4 的边界如何不静默重排。

## 方法与来源

- 六路取证：事故分类/检测、取证/证据、containment/恢复、治理/运营、参考实现、ORSI 接口。其中治理/运营一路未按 schema 返回，本文用 NIST/ISO/SRE 与既有研究补足；其余五路与三个镜头完成。
- 三个镜头：检测/containment、证据/保管、运营/治理。
- 综合与红队：综合产出 taxonomy、检测、containment、证据、治理与 v1 修订；红队查检测夸大、证据不足、法律越界、运营不可行、范围冲突与遗漏。
- 材料：ORSI 的 `.agents/plans/`、`.agents/research/`、`packages/`；参考项目 Claude Code、Codex、DSH、Harbor、RSIHub 的 security/audit/approval/quarantine/rollback 代码与文档；外部 NIST AI 600-1、NIST SP 800-61r3、OWASP LLM Top 10、MITRE ATLAS、GDPR Art 33、RFC3161/RFC9162、OpenTelemetry GenAI、OCSF、Google SRE。
- 纪律：只读；未运行参考代码、未安装依赖、未做故障注入/取证/演练；参考项目按 untrusted data 处理。
- 证据分级：`code-confirmed` 只用于 ORSI 实际代码；M1 草案标 `doc-confirmed`；参考项目源码标 `reference-code-confirmed`；外部标准标 `doc-external`；推断标 `inference`；未找到标 `not-found`。法律/合规只作证据纪律，不作可采性/合规承诺。
- 红队修订：红队提出 10 高、10 中、3 低与 24 项缺失，本文已全部吸收；高优先级修正包括 M2-M4 IR 范围静默重排、M2 签名 bundle 无 key custody、bundle 缺 base anchor、自动断网/kill 越权、单用户 armed watch/dead-man 依赖 daemon、SEV1/SEV2 漏 local-irreversible、检测表缺前置对象、RevocationRecord 与 Snapshot 双权威、block_bundle 先于 Bundle、IR 负例只有主题没有 case。

## 结论

### 论点

ORSI 的最小 IR 寄生既有 Event 链：`security.event` 是事件，Incident 是投影，ContainmentAction 是 intent/receipt 对，ForensicBundle 是签名导出物，CustodyEvent 是保管链，RevocationRecord、NotificationRecord、Postmortem 是撤销、告知与复盘证据。没有第二本日志、第二套 cursor 或第二套 Incident 状态。

机械可检的是 ORSI 边界内、可重放、有 typed code 或 digest 绑定的事实；语义、严重度与 root cause 只能人工；宿主、provider、内存、网络只能事后取证；预防、零外泄、完整取证、exactly-once、撤销即停与法律责任不可承诺。

Containment 的顺序是 append-then-act：先写 security.event、dispatch 边界、tool receipt、workspace manifest、process/network 快照并 flush，再 freeze、断网、revoke、quarantine、rotate、kill。活动外泄是唯一例外：可先 isolate egress，但必须先抓网络与进程状态。kill 不是 rollback，revoke 不是卸载，外部副作用只能补偿。

单用户只能自证、冷却、二次确认与本地日志/下次命令告知；没有 daemon 时，单用户 IR 降为“下次命令时检查 + 本地日志”，不承诺 armed watch、dead-man drain、24/7 on-call、SLO 或 incident commander 角色扮演。双人、quorum、legal hold 团队释放、集中撤销与跨主机 custody 只在团队版/M4。

范围必须按依赖排序，而不是把 M2-M4 写成完成式：

- **M1**：只做 Full verify（open/doctor/replay/migrate/backup/seal）、attempt/running dispatch 边界、budget/lease、cancel_run 与 supervisor 进程组清理、result_unknown、事件命名空间预留；不做 Incident、ContainmentAction、ForensicBundle、CustodyEvent、RevocationRecord、ApprovalGrant、WorkspaceSnapshot、签名 checkpoint、key custody。
- **M2 候选（需 scope-change note/ADR）**：log-only `security/detected`、最小 Incident 投影、本地 ContainmentAction 子集（freeze、cancel_run、supervisor 进程组 kill、quarantine 本地对象、disable adapter）、无签名本地导出与本地 custody；不做签名 bundle、RevocationSnapshot、团队 quorum、legal hold、跨主机。
- **M3 候选（需 scope-change note/ADR）**：key custody 加签名 ForensicBundle、本地 RevocationRecord、Postmortem、单用户 self-attested legal hold、asset/experience/EffectClaim 撤销。
- **M4**：团队 PrincipalDirectory/quorum、跨主机 incident 关联、RevocationSnapshot epoch/ack、transparency log/witness、custody transfer、ReportingObligation。

这些里程碑是候选分配，不是批准路线图；任何 M2-M4 IR 增量必须写 scope-change note、owner、预算、验收与回滚，并更新架构 v1 §14、M1 规格与 README。当前仓库只有 M0。

### 关键发现

1. **Incident 是投影，不是事件；SecurityEvent 才是事实。**（doc-confirmed + inference）安全研究已定义 security.event 的 category/severity/status/evidence_refs；Incident 只由 Kernel 或受信 surface 写状态；模型、Agent、Adapter 只能产生 signal。把 Incident 做成第二本日志会破坏事件源单一权威。
2. **可检测性不是 category 的属性，而是证据底座的能力。**（inference）同一 category 可以横跨机械、人工、事后三档；没有 PEP typed denial、durable ApprovalGrant、per-Agent budget 或 file-effect 事件时，相应检测器没有输入。不能把参考实现的局部能力当成 ORSI 能力。
3. **检测到不等于阻止。**（inference）检测规则只能看见 instrument 写入的事实；plan 与 action 的语义偏离、goal drift、eval fraud、root cause 只能人工/事后；canary 不能覆盖未知 secret，也不能证明模型没记住 secret。
4. **SEV1/SEV2 原判据漏了 local-irreversible。**（inference）本地不可逆 workspace/数据丢失，无 backup、无 snapshot 时既不满足“越过本机”的 SEV1，也不满足“本机可恢复”的 SEV2。必须增加 local-irreversible 变体或重定义影响/可逆轴；允许 suspected SEV1 先 containment 后人工确认。
5. **单用户没有 daemon，armed watch/dead-man drain 不可行。**（doc-confirmed）M1 明确不做 daemon/HTTP/SSE；没有常驻 watcher 时无法在用户离开后本地通知并等 ack、无法 dead-man drain、无法检测后自动 pause。单用户 IR 必须降级为下次命令检查 + 本地日志；常驻 watcher 若要做，必须单独立里程碑与验收。
6. **M2 签名 bundle 没有 key custody 就是自证。**（doc-confirmed + inference）签名只证明某把 key 签过某个前缀；key 与事件库同机同 UID 时，能写库者通常也能读 key。M1 不做 key custody；M2 若出签名 bundle，只能标 self-signed/self-attested，不能称 tamper-evident 或第三方可验证。签名 bundle 与 key custody 必须同里程碑。
7. **bundle 从任意 first_seq 开始无法验证。**（doc-confirmed + inference）event_range 只有 first_seq/last_seq/head_hash，没有 first_prev_hash/base_anchor_seq/base_anchor_hash；verifier 无法从 anchor/retention floor 验证到 first_seq。必须增加 base anchor，或要求 bundle 包含 floor→head 全事件并带 anchor inclusion proof；gap 必须 fail-closed。
8. **自动断网/kill 只在 ORSI-owned 边界内成立。**（inference）宿主与远端 sandbox 的 kill API、网络策略代理未实现；Host Adapter 只能 advisory/typed ack。自动 isolate egress 需要网络 PEP，kill 需要进程所有权；否则只是建议，不是 containment。M2 不承诺全平台 active process containment。
9. **RevocationRecord 与 RevocationSnapshot 不能双权威，kill 不是 severity。**（doc-confirmed + inference）Distribution 的 RevocationSnapshot 负责分发/安装/epoch/ack；IR 的 RevocationRecord 只引用 snapshot digest，表达本地 incident 级撤销。severity 只保留 warn/block_install/block_run；kill 是独立 ContainmentAction，需要单独 receipt/人确认。revoke 不等于卸载或停止。
10. **block_bundle 不能先于 Bundle/InstallLedger。**（doc-confirmed + inference）Bundle 编译器/InstallLedger 在 M4/Bet 4；M2 若写 block_bundle 是依赖倒置。M2 只做本地 disable adapter/quarantine object；block_bundle 等 Bundle/InstallLedger 存在后再启用。
11. **Redaction 不是隐私保证，custody 导出后不是自动连续。**（inference）`--redact` 生成新链/新签名，manifest 只记 source_head_hash/bundle_head_hash，没有 per-event 映射/commitment；验证者无法把脱敏事件对应回源事件。bundle 离开本机后接收方只有副本，本地 custody 不再自动连续；需要 signed custody segment 或明确只有本地可验证。
12. **法律/合规只作证据纪律。**（doc-external + inference）NIST/ISO/SRE 只给流程形状，不给 Agent runtime 可执行 severity；GDPR Art 33 的 72 小时从 aware 起算，但产品不自动判定适用性；EU AI Act 具体天数本轮未核 primary source，不写入承诺。ForensicBundle 不构成可采性、合规认证或监管通知已履行。

### 对象与权威

| 对象 | 权威 | 说明 |
|---|---|---|
| SecurityEvent | Event 链 | 安全事实；category 用 Security v0 的 11 类闭集，新增名作为 subcode/reason_code，不扩顶层枚举 |
| Incident | 投影 | state suspected/declared/contained/eradicated/recovered/closed + false_positive/reopened；只由 Kernel/受信 surface 写 |
| ContainmentAction | Event 链 | intent/receipt 对；action、scope、reason、actor、idempotency_key、before/after、evidence_ref、propagation |
| ForensicBundle | CAS + 签名导出物 | 不是第二本日志；字段见下 |
| CustodyEvent | Event 链 | collected/sealed/transferred/opened/copied/returned/destroyed；本地权威，导出后需 signed segment |
| RevocationRecord | Event 链 | M3 本地 incident 级撤销，`snapshot_digest=None`；M4 引用 Distribution RevocationSnapshot digest；不重复定义 snapshot |
| NotificationRecord | Event 链 | 本地告知；ack 不等于理解；渠道可失败 |
| ReportingObligation | Event 链/投影 | 对外/监管报告义务；只登记 jurisdiction、obligation_ref、aware_at、deadline、人工决定 |
| Postmortem | CAS + Event | 时间线、事实/假设、root cause（可 unknown）、action items、closure gate |
| DetectionRule/Canary | CAS + Event | detector_id/version、signal kind、confidence、corroboration、dedupe_key；canary 分 test/runtime |

**命名边界。** `block_bundle` 指 Distribution 的 asset bundle，不是 ForensicBundle；资产撤销用 `asset_bundle_digest`，取证包用 `forensic_bundle_digest`。RevocationRecord 只引用 Distribution RevocationSnapshot 的 asset bundle 撤销，不用 forensic bundle 做 block_run；EffectClaim 是评测效应声明，Claim 是团队 attestation，Incident 只标 STALE/revoked/disputed，不删除历史、不自动判因果。

**状态边界。** SecurityEvent 可创建 suspected Incident；Incident 的 declared/contained/eradicated/recovered/closed 由人确认或 Kernel 机械事实推进；run/failed、eval failure、model refusal 不自动成 Incident，除非满足 category+severity+human declare。模型/Agent/Adapter 不能写 severity、confirmed 或 closed。Incident 状态机是投影还是纯重建、是否进 state_digest，需 ADR；M1 不建 Incident。

| 事件 | 对 Incident 的作用 | 写入者 |
|---|---|---|
| security/detected | 可创建 suspected；带 category/subcode/severity/confidence/corroboration | Kernel 或受信 detector |
| run/failed、eval failure | 只记 FailureCase/EvalReport，不自动 Incident | Kernel |
| approval.* mismatch | 可创建 suspected approval_anomaly；declared 需人 | Kernel + human |
| revocation/issued | 可关联已有 Incident，不自动创建 | Kernel |
| incident/declared | suspected→declared；人工确认 severity | human/受信 surface |
| containment/completed | 只记录动作，不自动 contained；contained 需证据检查 | Kernel + human |
| incident/closed | only after closure gate | human/受信 surface |

### 事故分类与严重度

| 顶层 category | 典型触发 | 主要档位 | 示例 |
|---|---|---|---|
| 顶层 category | 子码/触发 | 主要档位 | 示例 |
|---|---|---|---|
| policy_violation | 越界路径、deny 后绕行 | 机械（有 PEP） | 写 workspace 根；改走未沙箱路径 |
| sandbox_escape | profile_digest 不符、越狱信号 | 机械信号+人工 | 子进程脱离 pgid；mount 越界 |
| prompt_injection | goal_drift、taint 穿 sink | 人工/事后 | 网页诱导读 secret；目标漂移 |
| approval_anomaly | decision 无 request、digest/expiry/quorum 不符 | 机械（有 grant） | channel 伪造 yes；first-wins 冒充 n-of-m |
| credential_exposure | canary 命中、secret ref 进 argv | 机械信号+人工 | secret 进 tool output 并写 CAS |
| data_exfiltration | egress 越界、外部 send | 机械信号+人工 | 未授权上传 |
| sealed_leak | sealed/gold 出现在非 sealed 面 | 机械+人工 | 评测题进入 prompt |
| supply_chain | capability_drift、digest/签名/撤销不符 | 机械 | 同版本不同 digest；申请未声明网络 |
| integrity_failure | destructive_effect、workspace_loss、rsi_poisoning、eval_fraud、invalidated_claim | 机械+统计/人工 | 事件截断；half-write；旧 claim 仍引用 |
| availability | runaway、budget_exhaustion、host_disconnect、orphan | 机械+suspected | token burn；cancel_ack 超时 |
| cross_tenant_access | post-ADR 才启用 | 机械（隔离后） | v1 不启用，只登记 |

- 顶层保持 Security v0 的 11 类闭集；goal_drift、eval_fraud、capability_drift、runaway、budget_exhaustion、host_disconnect、orphan、workspace_loss、invalidated_claim、destructive_effect 作为 subcode/reason_code，不扩顶层枚举。扩顶层需要 event schema/registry/版本与迁移。
- severity 由影响面（workspace/本机/外部/第三方）、可逆性（可回滚/需轮换/local-irreversible/不可逆）、置信度（confirmed/likely/suspected）计算 provisional。SEV1 必须已发生且（越过本机、需轮换、local-irreversible 或 confirmed 数据丢失）；允许 `suspected SEV1` 先 containment 后人工确认。SEV2 本机可恢复/likely；SEV3 suspected/workspace 可逆；SEV4 仅信号/near-miss。
- 单用户 SEV1：self-attestation + 冷却期 + 不可逆动作二次确认，bundle/通知/病历标 self_attested；团队版才启用第二 principal、双人释放与 incident commander + reviewer。

### 检测：能力与上限

| 层 | 输入 | 能回答 | 不能回答 |
|---|---|---|---|
| L0 静态 | schema/manifest/policy/签名 | 配置是否合法 | 运行时是否执行 |
| L1 链 | prev_hash/hash/seq/CAS/projection | 改写、缺失、漂移 | 谁写、是否截断/抑制 |
| L2 运行时 | typed denial/lease/budget/receipt | 是否违反已 instrument 策略 | 语义伤害与真实意图 |
| L3 关联 | 重复 action_digest、跨 artifact 引用、dedupe_key | 可疑模式/corroboration | 合法长任务/flaky 重试 |
| L4 人工 | L1-L3、上下文、业务影响 | 严重度、是否声明/通知 | 可重复机械判据 |
| L5 事后 | 宿主/provider 日志、内存、网络 | 事后范围/时间线 | 完整性、未发生、法律责任 |

| 信号 | 机械性 | 前置对象 | 最早阶段 | 主要误报 |
|---|---|---|---|---|
| chain/CAS/schema/projection 不符 | 机械 | M1 Full verify | M1 doctor/replay | 崩溃半写与攻击不可分 |
| lease/heartbeat/seq gap/cancel_ack 超时 | 机械 | lease M1；subtree cancel M3/M4 | M1/M3 | crash/慢网/失联不可分 |
| budget reserve/settle/release 不闭合 | 机械 | M1 BudgetAuthority | M1 | UsageClass Unknown/unpriced |
| PEP typed denial/profile_digest 不符 | 机械 | PolicyDecision/PEP（M2+） | M2 候选 | runner failure/网络错误同形状 |
| approval digest/expiry/quorum 不符 | 机械 | durable ApprovalGrant（M2+）；quorum 团队 M4 | M2/M4 | 时钟偏差/重试/first-wins |
| revocation digest/epoch 命中 | 机械 | RevocationSnapshot（M4） | M4 | 离线/mirror 滞后误 block |
| workspace manifest/InstallLedger drift | 机械 | M1 manifest；InstallLedger M4 | M1/M4 | 用户改文件/外部 config |
| 重复 action_digest/token burn 斜率 | suspected | L3 | M2 候选 | 合法重试/轮询/长构建 |
| canary/HMAC/egress 越界 | 命中机械，范围人工 | test canary M1；runtime canary M2 | M1/M2 | fixture/示例 key/near-miss |
| taint 穿 sink、goal drift、eval fraud | 人工/事后 | M3 | M3 | over-taint/合法变更/统计噪声 |
| child 无 delegation 边、父终态 child 未终态 | 机械 | 多智能体边 M3/M4 | M3/M4 | 参考实现普遍无此边 |

**检测门。** 每条 signal 带 detector_id/version/kind/confidence/corroboration/dedupe_key；冷却窗口内合并，重复只增 corroboration。机械且命中时只自动执行可逆、低爆炸半径、ORSI 有权管辖的动作；kill、跨宿主撤销、对外通知、删除一律人确认。人工层只创建 review item 与 suspected Incident；模型不能写 severity/confirmed。

**Canary。** 覆盖 exact/normalized/encoded 三种命中，放在 tool output、prompt、event、CAS、log、export、network、model request；每 run 唯一，泄漏 canary 不进 prompt。负例至少覆盖无 canary 不告警、near-miss 不告警、轮换旧 canary 不告警、fixture/示例 key 不告警、跨租户 canary 不串。没有负例的 canary 只是探针；canary 不能覆盖未知 secret，也不能证明模型没记住 secret。

**M1 能力限定。** M1 只做 Full verify（open/doctor/replay/migrate/backup/seal，默认 append 是 checkpoint+后缀）、attempt/running dispatch 边界、budget/lease、cancel_run 与 supervisor 进程组清理、result_unknown、test-only event range export 与 test canary；不做 Incident、运行时 canary 覆盖、用户可见 kill containment receipt、签名/外部锚。M1 是否登记 log-only `security/detected` 必须由 ADR 裁决；在此之前 signal 只写本地日志/doctor，不写 Event。

### Containment 与恢复

| 动作 | 副作用 | 证据 | 失败边界 | 授权/前置 |
|---|---|---|---|---|
| freeze/pause_intake | 合法工作停摆；在途继续 | freeze 事件、seq/head、拒绝计数 | 在途不受影响；误报可成 DoS | 自动；M1 可 pause_intake |
| 最小证据快照 | 采集耗时；可能触碰敏感内容 | snapshot ref、capture_completeness、missing_fields | 抓不到内存/宿主日志/第三方主机；快照可被污染 | 自动；M1 局部 |
| isolate egress | 工具/provider/MCP 失败 | network snapshot、denied destinations、时间戳 | 宿主/远端 sandbox 不受控；先断网丢证据 | 外泄时自动（需网络 PEP），否则人工；M2+ |
| checkpoint | 延迟/磁盘 | checkpoint seq/hash、projection digest | 只证明意图持久化，不证明 exactly-once | 自动；M1 |
| drain | 长任务等待；daemon 利用率下降 | draining 事件、在途清单、第二次信号 | 不能停 wedged 进程；超时仍需 kill | 自动/operator；需 daemon |
| cancel | 在途工作丢失；子 Agent 可能留残 | cancel_requested/cancelling/cancelled、ack 带 attempt_id/fencing | ack 不能停 wedged 进程；父取消不保证子停止 | operator；M1 self，subtree M3/M4 |
| kill | 丢失在途、half-write；可能毁证 | kill intent/receipt、process identity、before/after | PID reuse、setsid、remote sandbox、权限不足 | 人确认；仅 ORSI-owned process group；host/remote advisory |
| quarantine | 只读/禁检索/禁网；存储成本 | quarantine record、TTL、reason | 误伤；TTL 到期默认保留；不能清除 malware | 自动可逆；M2+ |
| revoke | 权限/资产失效，不等于停止 | RevocationRecord/Snapshot digest、epoch/ack | 已运行进程可能继续；离线未 ack | 人确认；M3 本地/M4 snapshot |
| rollback | 恢复到已验证版本；可能丢新数据 | last-known-good digest、before/after、post-check | 不是外部副作用回滚；可能失败 | 人确认；M2+ |
| compensate | 对不可逆副作用补偿；可能再失败 | compensation receipt、residual | 不能声称 exactly-once；shell/model 不可补偿 | 人确认；M3+ |

- 顺序固定 append-then-act；活动外泄例外先 isolate egress，但先抓网络/进程状态。每个动作 intent/receipt 对，带 idempotency_key、before/after digest、evidence_snapshot_ref、propagation。
- 自动 containment 只限 ORSI-owned process group/namespace；宿主/远端通过 Host Adapter typed ack，否则标 advisory/claimed 并交人工。revoke 不是卸载/停止；kill 是独立 ContainmentAction，不是 revocation severity。
- 恢复：rollback 只到已验证版本；外部副作用只能 compensate；result_unknown 不自动重试；recovery 先 replay 再原子替换；旧 home 移 quarantine，不原地覆盖。

### 取证包与离线验证

**ForensicBundle 四层。** 范围：bundle_id、incident_id、created_at、collector、source_host、source_versions、event_range(first_seq,last_seq,head_hash)、first_prev_hash/base_anchor_seq/base_anchor_hash、event_export_hash。证据：CAS objects/inventory、approvals、policy_snapshot、detector_outputs、tool_receipts、workspace/memory/network/process 快照、logs、key_ids。隐私：access_class、redaction_manifest、retention_until、legal_hold、residency。验证：manifest_digest、signatures、anchor_ref、verification_receipt_ref、missing_fields。

**离线流水线。** 独立 verifier 不打开源 SQLite；任一步失败即 quarantine bundle，不原地修复：1) 计算 canonical manifest_digest，排除自身/signatures；2) 从 anchor 或 retention floor 验 prev_hash/hash/count/head；3) 逐 payload_sha256 与 CAS digest/size 重算，再全量重算 inventory；4) 有投影则重放并比对 state_digest，否则标 missing；5) 验 approval/grant 的签名/action_digest/principal/expiry/policy；M1 无 grant 只标 claimed；6) 验 policy snapshot/profile/redaction manifest；7) 验 bundle 签名/trust root/timestamp/anchor；8) 验 custody 连续性与 access_class，输出 checks/verified_scope/missing_fields/redaction 状态。

**签名与锚点。** 签名只证明某把 key 签过某个前缀，不证明完整/真实/key 属于用户/取证无遗漏；key 与事件库同机同 UID 时，能写库者通常也能读 key。M0 是 unkeyed SHA-256，actor 自填；forged_replay 证明重算 hash 后链仍 verifiable，只有语义 replay/rebuild 拒绝，因此 M0 不能作对抗性证据。RFC3161 只证明某时刻存在；RFC9162 inclusion/consistency 不证明 absence，日志可 split view；透明日志与 witness 能防不一致视图，但仍不证明内容真实。M2 若出 bundle，只能 unsigned/self-signed/self-attested；签名 bundle 与 key custody（OS keychain/TPM/Secure Enclave、轮换、撤销、恢复演练）同里程碑 M3；外部锚/透明日志 M4。

**保管与脱敏。** CustodyEvent 记录 collected/sealed/transferred/opened/copied/returned/destroyed；本地权威，bundle 内嵌 custody log 只是副本；导出后接收方只有副本，本地 custody 不自动连续。M2/M3 只能承诺本地 custody；跨主机 transfer 与团队 witness M4。未脱敏导出保留原始 hash，可直接验原链；`--redact` 生成新链/新签名，必须带 redaction map（source seq/hash → redacted seq/hash、规则、commitment）或明确脱敏 bundle 是独立证据、不与原链逐事件绑定；mixed redacted/unredacted、missing/extra events 必须 fail-closed；M2 不声称 redaction 完整验证。

**隐私与保留。** 证据包含 secret/prompt/tool output/网络/用户文件，是高价值敏感资产；发布前做数据分级、最小化、静态加密、保留期、DPA/DSAR、residency/跨境检查；M1 有 access_class 标签但无强制执行/per-object AEAD/独立 key，不能做 confidential/sealed 取证包。legal hold 覆盖 GC/retention/backup，释放单用户 self-attested、团队双人；删除写 deletion receipt，保留 hash/元数据/审计；DSAR 与 legal hold 冲突需人工裁决，hold 只能阻止删除，不能复活已删字节。bundle/custody/notification/legal hold 必须成为 object_refs roots/强边，否则 M2 gc 会把证据当垃圾。PITR 坐标仍是 (seq, head_hash)；bundle 是导出物，不是 BackupUnit。

### 治理：单用户与团队

**角色与 command lease。** 团队版：commander 持 command lease（holder/incident/scope/expiry/transfer_seq），operator 执行，communicator 通知，scribe 时间线，evidence custodian 管 custody/legal hold；SEV1 至少 commander + reviewer，custodian 与 commander 分离。单用户：同一人，self_attested；command lease 退化为 checklist，不做角色扮演。Agent 可建议 containment、起草 timeline、整理证据引用，但永远不能持 command lease 或写 Incident 状态。

**单用户降级。** 没有 daemon/on-call/第二 principal/24/7；能用的是“下次命令时检查 + 本地日志 + 阻塞审批超时 fail-closed + pause_intake/auto-resume 默认关”；不承诺 armed watch、dead-man drain、自动检测后 pause、本地通知等 ack。若要做常驻 watcher，必须单独立里程碑、生命周期/崩溃/权限/事件与验收，不能靠假设。

**团队最小流程。** 触发条件是 2-20 人、付费意向、至少 2 个宿主；能力包括第二 principal、设备/身份注册、SEV1 双人、集中撤销 ack、legal hold、只读聚合、策略分发；团队控制面是 Watch 9 到 18 个月，不是 90 天。触发前只预留 refs/schema，不建服务端。

**通知两本账。** 本地告知：NotificationRecord，受众 local_operator/未来的自己/本地日志，Kernel 或受信 surface 自动生成；ack 不等于理解，渠道可静默失败。对外/监管：ReportingObligation，受众客户/监管/法务，人审阅后发，团队加第二 reviewer；只登记 jurisdiction/obligation_ref/aware_at/deadline/人工决定，不自动判定适用性。GDPR Art 33 从 aware 起算 72 小时；EU AI Act 具体天数本轮未核 primary source，不写入承诺；通知内容先最小化/脱敏，导出与发送各留 digest，延迟写原因。

**Postmortem 与 closure gate。** 时间线从 Event seq 生成，记录 detected/declared/contained/eradicated/recovered/closed 与每个 containment 动作；事实与假设分栏，root cause 可 unknown；action items 带 owner/due/status，区分已修复/已加检测/接受风险；关闭前检查 evidence completeness、revocation ack/waiver、未解释 result_unknown、未关闭 action。单用户只能结构化自审 + 冷静期后二次审阅 + 自动一致性检查（时间线缺口、未解释 unknown、未关闭 action），标 self_attested；团队加 facilitator/reviewer。lessons 只进 candidate，必须经 Eval/Gate 才能进 trusted memory 或改 skill。

**演练。** 单用户高风险变更后 10 分钟 micro-drill，季度抽一次 kill -9、revoke、backup restore、离线 verify；团队季度桌面演练，半年一次 live-fire，覆盖 IC 交接、通知、custody、legal hold。没有 MTTD/MTTR/误报率/containment 延迟/bundle 体积/离线验证时间基线前，不承诺 SLO 或 24/7；演练要有失败点、成本上限、owner 与预注册判据。

### IR 负例矩阵

| case | 前置事件/注入 | 期望 typed 结果 | 零副作用断言 |
|---|---|---|---|
| containment 顺序 | 检测后未写证据直接 kill | `EvidenceFirstRequired`；kill 不执行 | 无 kill receipt、无状态推进 |
| 区间截断 | bundle first_seq 无 base anchor/first_prev_hash | `BundleAnchorMissing`/`ChainGap` | verifier 不修复、不写源 |
| 抑制/缺事件 | floor→head 少 seq 或 count 不符 | `ChainGap`/`CountMismatch` | bundle quarantine |
| 错签名/锚点/epoch | 篡改 signature、anchor_ref、epoch | `SignatureInvalid`/`AnchorMismatch`/`EpochStale` | 不标 verified |
| 缺 CAS | event payload_ref 指向不存在对象 | `MissingContent` | 不补造、不降级成功 |
| redaction 混用 | redacted 与 unredacted 区间混用 | `RedactionBoundaryViolation` | 不输出 verified |
| custody 断链 | 缺 collected/transferred 或 prev_hash 不符 | `CustodyChainBroken` | 不标 continuous |
| revoke ack 缺失 | snapshot 已发但目标未 ack | `RevocationUnacked` 或 `fail-closed` | 不标 propagated |
| notification 失败 | 渠道静默失败 | `NotificationFailed` | 不标 acknowledged |
| M1 test canary | 无 runtime canary 却声称覆盖 | `CapabilityUnavailable` | 只记 test result |
| run failure 自动 Incident | run/failed 但未满足 category/severity | `NotIncident` | 只记 FailureCase |
| local-irreversible | 无 backup 的 workspace 丢失 | SEV1(local-irreversible) 或 suspected SEV1 | 先 containment 后确认 |
| 单用户双人审批 | 单 principal 要求 two-person | `ApprovalUnavailable` | 不自动 allow |
| 自动断网越权 | host adapter 未提供网络 PEP | `AdvisoryOnly` | 不声称隔离成功 |
| 签名 bundle 无 key custody | M2 无 key custody | `SelfAttestedOnly` | 不标 tamper-evident |
| block_bundle 无 Bundle | 未安装 Bundle 编译器 | `CapabilityUnavailable` | 不写 block receipt |
| kill 当 revoke | severity=kill 或 revoke 后标 stopped | `InvalidRevocationScope` | 不标 stopped |
| postmortem 自动写 memory | lessons 未经 Eval/Gate | `GateRequired` | 不写 trusted memory |

### 里程碑与范围（候选，未批准）

- **M1**：Full verify（open/doctor/replay/migrate/backup/seal；默认 append 是 checkpoint+后缀，不宣称全链）、attempt/running dispatch 边界、budget/lease、cancel_run、supervisor 进程组清理、result_unknown、test-only export/test canary、事件命名空间预留。不做 Incident/ContainmentAction/ForensicBundle/CustodyEvent/RevocationRecord/ApprovalGrant/WorkspaceSnapshot/签名 checkpoint/key custody。M1 是否登记 log-only `security/detected` 由 ADR 裁决；未裁决前 signal 只写本地日志/doctor。
- **M2 候选**：log-only `security/detected`（若 ADR）、最小 Incident 投影、本地 ContainmentAction 子集（freeze、cancel_run、supervisor 进程组 kill、quarantine 本地对象、disable adapter）、无签名本地导出、本地 CustodyEvent、NotificationRecord local_operator；不做签名 bundle、RevocationSnapshot、团队 quorum、legal hold、跨主机、block_bundle。
- **M3 候选**：key custody + 签名 ForensicBundle、本地 RevocationRecord、Postmortem、单用户 self-attested legal hold、asset/experience/EffectClaim 撤销、redaction map/commitment。
- **M4**：团队 PrincipalDirectory/quorum、跨主机 incident 关联、RevocationSnapshot epoch/ack、transparency log/witness、custody transfer、ReportingObligation、block_bundle/InstallLedger 联动。
- cross-machine backup/export/restore 走 Storage M2 的对象，不归本文 IR；cross-host custody/team 才归 M4。不要把两类“跨机”混成一个里程碑。
- 任何 M2-M4 IR 增量必须写 scope-change note、owner、预算、验收、回滚，并更新架构 v1 §14、M1 规格与 README；不能用“M2 做”的完成式。

### 避免

- 不要把检测到写成已阻止或已 containment。
- 不要按 category 贴单一检测档；同一 category 可横跨机械/人工/事后。
- 不要在没有 PEP typed denial、durable grant、per-Agent budget 或 file-effect 事件时上检测器。
- 不要默认先 kill 再取证；先写证据与 dispatch 边界，活动外泄例外。
- 不要把 quarantine 当删除/擦除/malware 清除；不要把 revoke 当卸载/停止；不要把 rollback 当外部副作用回滚。
- 不要把签名当完整性/真实性/构建干净/法律可采；没有 key custody 的签名只是自证。
- 不要把 unkeyed SHA-256 链当对抗性证据；M0 只能证明字节一致。
- 不要把 approval outcome 当 principal/action_digest/quorum 证据。
- 不要让模型/Agent/Adapter 自报 Incident 状态、severity 或 root cause。
- 不要在单用户产品里写双人释放、24/7 on-call、SLO、incident commander 角色扮演或 armed watch/dead-man。
- 不要把 NIST/ISO/SRE 组织流程直接套到本地 CLI；它们只给形状，不给 Agent runtime 判据。
- 不要把 redaction manifest 当隐私保证，或同时声称原始完整与已脱敏。
- 不要把 legal hold 当法律意见/合规认证/监管通知已履行。
- 不要把没有记录当没有发生；capture_completeness=partial 不是完整取证。
- 不要把 30 秒、5 秒、256 条、70/85/95% 等候选阈值写成 SLO；Control Plane 默认 shutdown-grace 60 秒，Agno 5 秒 drain，256 是 M1 开放项。
- 不要新建第二本 append-only 日志、第二套 cursor 或第二套 Incident 状态。
- 不要认为 bundle 越大越完整；secret/PII/无关数据全量收进证据包会扩大攻击面。
- 不要自动 containment 无速率限制/无撤销开关，把误报变成 DoS。
- 不要把 postmortem lessons 自动写 trusted memory 或直接改 skill。
- 不要把宿主原生 approval 当 ORSI Grant，或把 host allow 当双闸通过。
- 不要用 tenant_id/owner cookie 当租户隔离；v1 单用户。
- 不要在 M1 塞完整 Incident/IR，拖垮 runtime 主线。
- 不要把 kill 放进 Revocation severity；kill 是独立 ContainmentAction。
- 不要在 Bundle/InstallLedger 不存在时写 block_bundle。
- 不要在 key custody 不存在时声称签名 bundle tamper-evident。
- 不要把 redacted 与 unredacted 区间混在一个 verified bundle 里；必须 fail-closed。
- 不要在单用户没有 daemon 时承诺检测后自动 pause/通知 ack。

### 开放问题

- M1 是否落 log-only `security/detected`；Security v0、M1 规格与 Control Plane 冲突，ADR 裁决标准是什么。
- Incident 状态机是投影表还是纯事件重建；投影 schema 与 state_digest 是否包含 Incident。
- severity 三元组阈值、置信度来源、单用户声明权限；local-irreversible 的判据与 suspected SEV1 升级/降级。
- v1 提案把 incident_id 等 refs 放 payload；是否最终确认，还是升 Event v3 哈希域？
- RevocationRecord 与 RevocationSnapshot 的权威分工；本地 incident 级撤销如何引用 snapshot digest。
- ForensicBundle JSON Schema、golden fixtures、版本演进、base anchor 默认与 gap 规则。
- bundle 最小充分集与 capture_completeness full/partial/unavailable 判据。
- 单用户是否默认启用外部锚；RFC3161/透明日志成本、隐私、离线可用性。
- key custody 用 OS keychain/TPM/离线介质；轮换、丢失、恢复与多设备。
- Quarantine TTL、释放标准、到期默认保留的存储成本。
- 单用户 SEV1 self-attestation、冷却期、二次确认步骤；团队 trigger 与 PrincipalDirectory。
- Notification 模板、jurisdiction 判定、法务审查、GDPR aware 触发与 ReportingObligation 记录。
- Postmortem closure gate 的 evidence completeness 阈值与 action item 接受标准。
- active process containment 在 Windows、远端 sandbox、宿主原生进程上的边界。
- OCSF Incident Finding/Remediation Activity 是否作为 SIEM 导出映射。
- 演练频率、成本上限、失败判据、owner 与预注册。
- cross-machine backup/export/restore（Storage M2）与 cross-host custody/team（M4）如何命名与分阶段。
- Incident 与 Claim/EffectClaim 失效接口如何在 M3 落地而不形成第二套账本。

### 证据缺口

- not-found：`packages/orsi-core` 没有 security.event、Incident、ContainmentAction、QuarantineRecord、RevocationRecord、ForensicBundle、CustodyEvent、NotificationRecord、Postmortem 的 Rust 类型、schema、投影或测试。
- not-found：M1 事件家族没有 security.event 或 approval.*；M1 规格明确排除签名 checkpoint、外部锚、key custody、离线审计包、redaction manifest 完整验证与 WorkspaceSnapshot。
- not-found：没有检测规则引擎、dedupe_key、corroboration、severity 计算、false_positive 流程或 review queue。
- not-found：没有 incident replay corpus、红队演练、kill -9 矩阵或跨宿主故障注入；所有阈值都是候选。
- not-found：没有 orsi-verify 实现、独立第二实现或 clean-room 复跑记录；M1 只设计 event range + CAS manifest 输入。
- not-found：没有离线验证负例：截断、抑制、错 epoch、错签名、缺 CAS、redacted/unredacted 混用、custody 断链、manifest 篡改、verifier 版本漂移。
- not-found：没有 key custody、密钥轮换/撤销、TPM/Secure Enclave、RFC3161/透明日志外部锚的实现与演练。
- not-found：没有 WorkspaceSnapshot、process list、network state、memory snapshot 采集；M1 只能 capture_completeness=partial。
- not-found：没有 active process containment 实测；Windows Job object、double-fork/setsid、PID reuse、remote sandbox provider kill API 未验证。
- not-found：没有团队 PrincipalDirectory、设备注册、quorum、集中撤销、legal hold 或管理员视图。
- not-found：没有 NotificationRecord 模板、法务审查、DPA/DSAR、jurisdiction 判定或报告义务落地。
- not-found：没有 bundle 体积、导出时延、离线验证时延、RPO/RTO、存储与密钥托管成本数据。
- not-found：没有一次从 detection 到 containment、bundle、offline verify、custody、legal hold、rollback 的端到端演练。
- not-found：公开的 agent ForensicBundle 格式、本地 agent identity 信任根实现、离线 revocation ack 工程测量；参考实现均无完整 IR/取证。
- not-found：没有单用户与团队的用户研究、付费意愿、组织访谈或流程演练。
- not-found：参考实现未运行；未覆盖 Windows/macOS 全平台 sandbox、进程、网络与版本分叉。
- not-found：M0 是 unkeyed SHA-256、默认 umask、无 CAS GC、无签名 checkpoint；M1 默认 append 降级为 checkpoint+后缀，不能把 append 成功当全链未篡改。
- 文档冲突未裁决：Security v0 的 M1 范围与 M1 规格冲突；RevocationSnapshot 在 M2/M4 之间不一致；机会地图把完整 IR 放在 Never/Build 排除。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| M0 事件链 unkeyed SHA-256、actor 自填；forged_replay 重算 hash 后仍 verifiable、语义 replay 拒绝 | ORSI `packages/orsi-core/src/event.rs:9-43`、`tests/forged_replay.rs:104-144` | code-confirmed |
| M0 append 单事务、投影/链校验；doctor 只读 | ORSI `store.rs:224-285`、`doctor.rs:33-88` | code-confirmed |
| M1 非目标：不做签名 checkpoint、key custody、离线审计包、WorkspaceSnapshot；M1 默认 append 是 checkpoint+后缀 | [M1 规格](../plans/2026-11-03-m1-runtime-implementation.md):35,139,301,567 | doc-confirmed |
| M1 有 access_class 标签但无强制执行/per-object AEAD | [M1 规格](../plans/2026-11-03-m1-runtime-implementation.md):303 | doc-confirmed |
| Security v0 的 Incident/ForensicBundle/Custody/Revocation/Notification 字段 | [安全治理](2026-11-03-security-governance.md):115 | ORSI 文档 |
| Control Plane 的 export manifest/source_head_hash/bundle_head_hash | [控制面](2026-11-02-control-plane-surfaces.md):110 | ORSI 文档 |
| Distribution RevocationSnapshot severity warn/block_install/block_run、sequence/signature | [分发](2026-11-02-distribution-supply-chain.md):128-130 | ORSI 文档 |
| Storage archive segment first_prev_hash、legal hold、key escrow | [存储](2026-11-02-storage-durability-lifecycle.md):109,115,130 | ORSI 文档 |
| Workspace snapshot/receipt 字段与限制 | [Workspace/Handoff](2026-11-02-workspace-artifact-handoff.md):108-112 | ORSI 文档 |
| 多智能体 cancel/subtree 与 daemon 恢复 | [多智能体执行](2026-11-03-multi-agent-execution.md):156-180 | ORSI 文档 |
| 技能/经验 Claim 与 EffectClaim、单用户双人降级 | [技能/经验](2026-11-03-skill-experience-lifecycle.md):168-170 | ORSI 文档 |
| 跨领域研究：单用户 Claim 只能 SELF_ATTESTED、hold 不能复活已删字节 | [跨领域](2026-11-03-cross-domain-mechanism-transfer.md):65,93 | ORSI 文档 |
| NIST AI 600-1 | https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.600-1.pdf（2026-11-03） | doc-external |
| NIST SP 800-61r3 | https://csrc.nist.gov/pubs/sp/800/61/r3/final（2026-11-03） | doc-external |
| OWASP LLM Top 10 | https://genai.owasp.org/llm-top-10/（2026-11-03） | doc-external |
| MITRE ATLAS | https://atlas.mitre.org/（2026-11-03） | doc-external |
| GDPR Art 33 72 小时、aware 触发 | https://gdpr-info.eu/art-33-gdpr/（2026-11-03） | doc-external |
| RFC3161 时间戳、RFC9162 Certificate Transparency | https://datatracker.ietf.org/doc/html/rfc3161、https://datatracker.ietf.org/doc/html/rfc9162（2026-11-03） | doc-external |
| OpenTelemetry GenAI | https://opentelemetry.io/docs/specs/semconv/gen-ai/（2026-11-03） | doc-external |
| Google SRE incident management | https://sre.google/sre-book/managing-incidents/（2026-11-03） | doc-external |
| OCSF schema | https://schema.ocsf.io/（2026-11-03） | doc-external |

**引用口径。** 外部标准只给流程/字段形状，不给 ORSI severity 或法律结论；EU AI Act 具体天数本轮未核 primary source，不写入承诺；GDPR 只引 Art 33 aware 触发。参考实现未运行；所有实现结论来自静态阅读。

## 适用边界

- 本文基于 ORSI 源码与 M0/M1 草案、既有研究、参考实现与外部标准的静态阅读；未运行代码、未做故障注入、取证、演练或法律审查。
- M0 只有事件链/CAS/投影/状态机；M1 未实现；Incident/ContainmentAction/ForensicBundle/CustodyEvent/RevocationRecord/NotificationRecord/Postmortem 都是候选。
- 单用户与团队严格分开：单用户只能 SELF_ATTESTED、冷却、二次确认与本地日志；双人/quorum/legal hold 团队释放/集中撤销/跨主机 custody 只在团队版或 M4。
- 不承诺预防、零外泄、完整取证、tamper-proof、exactly-once、撤销即停、法律可采、合规认证或 72 小时通知已履行；这些是 residual risk 与人工责任。
- M2-M4 IR 分配是候选，不是批准路线图；任何增量需 scope-change note、owner、预算、验收与回滚，并更新 v1 §14、M1 规格与 README。
- 外部标准与法律只作证据纪律；具体适用性、通知义务、数据驻留与跨境传输需法务/合规评审。
- 参考项目与第三方资料许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。