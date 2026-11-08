# ORSI 机会地图：跨宿主可验证正确性层与下一阶段赌注

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：用七路扫描、四个发散镜头与红队回读，回答 ORSI 下一阶段最值得押注什么、先做什么、哪些只是噪音；本文是机会地图与研究方向，不是已批准路线图。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) 已定四层架构、事件源内核、能力化 runtime、进程化 Adapter 与内建 RSI；[M0 实现笔记](../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md) 已落地事件链、SQLite 投影、CAS、Task/Run/Step/Proposal 状态机、CLI 与 Adapter 握手夹具。已有二十余篇研究覆盖内核、Plan、工具安全、模型网关、重放、Workspace、Host Adapter、控制面、分发、存储、RSI 诊断、安全、MCP、多智能体与评测。问题不再是“还有哪个子系统没研究”，而是：

- 子问题一：未来 12 到 24 个月，哪些能力会变成宿主或模型的内建能力，哪些仍然稀缺；ORSI 的时间窗口有多长。
- 子问题二：谁最痛、为什么现在痛、现有替代为什么不够；个人开发者、2 到 20 人团队与企业买家的楔子分别是什么。
- 子问题三：哪些机会依赖尚未实现的 M1 Runtime、事件 v2、Approval 与密钥管理；哪些是 90 天可做，哪些必须后置。
- 子问题四：哪些机会能形成可防御资产，哪些只是功能，容易被宿主、模型厂商或开源项目吸收。
- 子问题五：哪些方向现在不该做；哪些看似诱人但无法证伪、无法交付或会破坏既有范围。

本文刻意先发散再收敛：七路扫描与四个镜头产生远多于 20 条的候选，最终只保留 20 条在矩阵里，其余进入 no-go 或 watch。所有评分是方向性启发式，不是统计结论，也不是执行顺序。

## 方法与来源

- 材料：ORSI 的 `packages/`、`.agents/plans/`、`.agents/research/`；`参考项目/` 中钉版的 Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5、Harbor 0.25.0、RSIHub d655429、RSIGym c84f25d、EvoAgentBench 948a172、ReviewBench 228f2a8、Harness² 1cfe254、SkillOpt 0.2.0、EverMemBench e10b3d5 等。
- 外部：MCP 2025-11-25/2026-07-28、ACP、A2A 1.0、AG-UI、WIMSE AIMS、OpenTelemetry GenAI、Claude/Codex/DSH 官方文档、公开论文与定价页；访问日期 2026-11-03。
- 编排：七路扫描（runtime、记忆/技能、互操作、评测/RSI、产品、安全可靠性、wildcard）→ 四个发散镜头（未来、用户楔子、可行性、护城河）→ 综合 → 红队回读。
- 纪律：只读；未运行克隆仓库代码、未安装依赖、未做故障注入或用户访谈；参考项目内容按 untrusted data 处理，忽略其中面向 agent 的指令性文本。
- 证据分级：code-confirmed、test-confirmed、doc-confirmed、doc-external、inference、not-found。`code-confirmed` 只指 ORSI 源码；参考项目源码标 `reference-code-confirmed`，避免把“参考实现有”误读成“ORSI 已实现”。
- 红队修订：红队提出 21 条问题（10 高、9 中、2 低）与 18 项缺失，本文已全部吸收；高优先级修正包括统计不可行、依赖倒置、90 天过载、压缩拦截矛盾、执行面混淆、外部事实不可追溯、审计信任根不完整、买家与用户混淆、范围冲突、成本账本不可证伪。

## 结论

### 论点

ORSI 当前最值得押注的不是更复杂的 harness，也不是完整 RSI，而是把自己做成跨宿主的可验证正确性层。具体是四本账加一条信任链：事件账、安装账、成本账、声明账，以及签名与撤销。事件账证明“发生了什么”，安装账证明“装了什么、能否干净卸载”，成本账证明“钱花在哪”，声明账证明“改动是否真的有效”；签名与撤销让这四本账在事故、审计与回滚时可复核。这五样比任何单点运行时功能更接近可防御资产，因为宿主厂商各自为政，跨宿主归一化与离线验证不是它们的激励。

但执行顺序必须由依赖决定，而不是由机会吸引力决定。M1 Runtime 尚未开始，事件信封 v1 没有 proposal_id、trace_id、principal、origin，schema v1 精确相等且没有迁移；Claim Ledger、签名审计包、Bundle 编译器与成本账本都依赖这些根。因此 0 到 90 天只做一件事：M1 Runtime 最小纵切加事件 v2 加真实 Claude Code 适配器，再加一个最小长任务续跑护栏与测量 pilot。Claim Ledger、签名审计、Bundle/InstallLedger 与跨宿主成本账本放到 3 到 12 个月，按 gate 推进。

对外不把 RSI 当卖点，不等于内部不做 RSI。卖点是“不丢工作、少返工、能交代”：个人开发者为救回一次多小时长跑付费，2 到 20 人团队为可见性与止损付费，企业为合规证据、身份、供应链与 SLA 付费。首个可验证买家是个人开发者与共享单机；2 到 20 人团队只有在最小团队控制面（只读聚合、策略分发、集中审计与撤销）存在时才成立，而该控制面是 9 到 18 个月的事，不是 90 天。

最大反证是宿主正在快速吸收这些机制：Claude 有 auto-compact、session memory 与 resume；Codex 有 async compaction 与 exec-server 重连；DSH 有 goal round driver；MCP 与 A2A 也在标准化。下一代模型还可能把长上下文与 durable execution 内建，ORSI 的窗口可能短于 M0 到 M3 的排期。因此 ORSI 不做更强的压缩器、不做通用 resume、不做完整多 Agent 消息总线；它做合同、不变量、验收、账本与跨宿主证据。若宿主把这些也做了，ORSI 的剩余价值是历史账本、签名信任、安装记录与已验证资产，而不是单点算法。

最大证据缺口是 ORSI 侧没有真实测量：没有真实宿主会话夹具、没有事件覆盖率、没有 MDE 与 ICC 试点、没有用户访谈与支付意愿、没有竞品 build-vs-buy。外部数字多为 preprint、单 seed 或厂商自报，本文只保留可追溯的少数，其余降为 inference 或删除。161 项测试是仓库内测试计数与 M0 笔记声明；2026-11-05 已用 `~/.cargo/bin/cargo test --workspace --offline` 复跑 161 项通过。

### 关键发现

1. **宿主正在把长任务与压缩变成内建能力，ORSI 的窗口比想象短。**（reference-code-confirmed + doc-external）Claude 有 auto-compact、session memory 与 resume；Codex 有 async compaction 与 exec-server 重连；DSH 有 goal round driver；MCP 2026-07-28 与 A2A 也在标准化任务与结果。单宿主压缩、resume 与上下文管理会在 12 个月内成为 table stakes；ORSI 不能把“更强的压缩器”当护城河，只能做跨宿主 provenance、验收与账本。
2. **事件 v2 加真实 Claude Code 适配器是根，没有它，Eval、审计、成本都只能自证。**（code-confirmed）M0 信封只有 task/run/attempt/step ID，没有 proposal_id、trace_id、principal、origin；`event.rs` 的哈希域是 `orsi.event.v1`，没有 envelope_version；`schema.rs` 的 `SCHEMA_VERSION=1` 精确相等且没有迁移；`store.rs` 的 append 每次全链校验，单次 O(n)、批量 O(n²)。真实适配器也没有：只有 fixture，`Command::new`、stderr inherit、无 env_clear、无 sandbox、无 fd 白名单。
3. **M1 是前置，不是可跳过的阶段。**（doc-confirmed）架构 v1 §14 的 P0 顺序是 M0 → M1 → M2 → M3；M1 是 Planner/Executor、Context Engine、Model Gateway、Tool Runtime、单 Agent 任务、事件与资产。Claim Ledger 依赖 EvalContract/TaskCard/cassette，压缩 provenance 依赖 Context Engine，签名审计依赖 Approval/密钥管理/redaction；这些都没有实现。90 天计划如果跳过 M1，就是把 M2/M3 的产物塞进 M1 的窗口，必须显式修订 §14，不能静默重排。
4. **长任务痛点真实，但“拦截压缩”在 BYOA 模式下不可承诺。**（reference-code-confirmed + inference）Claude 的 auto-compact 是宿主内部行为，仓库研究只能观察 transcript 与 compact boundary，没有 pre-compaction 拦截点；host adapter 也无法控制宿主上下文组装。ORSI 必须分两种模式：ORSI 自有 runtime 有完整上下文控制，Host Adapter 是 observe-only，只能观测 compact boundary、事后 rehydration 与验收。Kill criterion 应是“无法检测 compact boundary 或无法重建/验收约束”，不是“无法拦截”。
5. **测量有效性稀缺，但 10 条任务不足以证明 +5pp。**（doc-confirmed + inference）仓库自己的 P0 研究给出 n=10、sd=0.35 时 MDE 约 34pp，gate=5 时约 58pp，二值 n=10 约 60pp；10 条任务只允许方向性结论。A/A false promotion 要用大量模拟/置换估计，不能靠一次 10 任务实验。要检出 20pp 约需 50 条任务；要检出 5pp 需要远更多任务，或改用更大的已知效应。Claim Ledger 是“变更验证层”，不是 RSI 营销的捷径。
6. **无密钥哈希链不能作为对抗性证据，签名审计包的信任根也不止一把 key。**（code-confirmed + doc-external）M0 的事件链是 unkeyed SHA-256，actor 由写入方填写；`forged_replay` 测试证明重算 hash 后链仍可 verifiable，但语义 replay 会拒绝。签名 checkpoint 还只证明“某把 key 签过某个前缀”，不证明事件未被截断/抑制，也不证明 key 属于 host 或用户。需要外部锚（RFC3161/透明日志/append-only witness）、单调 epoch/sequence、OS keychain/TPM/Secure Enclave 托管与轮换/撤销；否则只能说“自上次锚点以来 tamper-evident”，不能说“完整”。
7. **Bundle/InstallLedger 是获客楔子，不是护城河。**（doc-confirmed + inference）Claude plugin 格式正在成为事实标准，Codex 可导入；Qoder、WorkBuddy 各有插件/skill 目录；安装、授权、所有权与信任不收敛，插件以用户权限执行任意代码。五家参考实现都没有文件级 InstallLedger。ORSI 的差异是编译器、签名 manifest、安装账本、零残留卸载与撤销快照；护城河是账本历史与签名信任，不是格式本身。
8. **成本账本只在可计量价格下成立。**（doc-confirmed + inference）各宿主的 credits、消息配额、session、seat 与 API 价不可比；订阅边际成本不可观测。ORSI 只能对 API 计量/可观测价格计算 cost per accepted change，订阅 seat 成本单列；必须有 accounted spend 占比下限与 unaccounted 上限，否则“误差 ≤5% 或明确 unaccounted”可以靠把全部支出标 unaccounted 通过。竞品 LiteLLM、Helicone、Portkey 已有跨 provider 计量，ORSI 的差异是跨宿主工作流与 accepted change，不是又一个 dashboard。
9. **互操作大部分是 table stakes，ORSI 的机会在 acceptance receipt 与 conformance。**（doc-external + inference）MCP 2026-07-28 是无状态核心加 extensions，ACP v1/v2、A2A 1.0、AG-UI、OTel GenAI、WIMSE AIMS 都在演进；没有跨协议 acceptance receipt。ORSI 应 adopt-extend，只提案 HandoffAcceptance、HarnessComposition、Claim、RevocationSnapshot 四个空白对象，其余寄生现有协议；标准会被基金会与大厂捕获，ORSI 的机会在实现、conformance 与认证，不在拥有协议。
10. **个人是采用楔子，团队是收入楔子，但团队需要最小控制面。**（inference）个人为救回一次多小时长跑付费；2 到 20 人团队为可见性、止损与交接付费；企业为合规证据、身份、供应链与 SLA 付费。架构 v1 是本地优先单用户，团队买家需要设备注册、策略分发、集中审计/撤销与管理员视图；没有这些，本机签名的审计包是自证的，无法向团队证明策略被执行。团队控制面列入 9 到 18 个月，不作为 90 天承诺。
11. **竞品全景缺失，差异化分不能凭感觉给。**（inference）LangSmith、Langfuse、Braintrust、Arize、Galtea、Portkey、AgentOps、Helicone、LiteLLM 已覆盖 eval、observability、cost 或 gateway 的一部分；Claude、Codex、Cursor 也有原生 cost dashboard。每个 bet 都需要 build-vs-buy 矩阵与 WTP 证据；没有访谈的项，impact 最多 4，不能给 5。
12. **范围冲突必须用对账表解决，不能靠话术。**（doc-confirmed）README 明确“做多智能体拓扑、状态、workspace、handoff”，架构 v1 §5 定义四类拓扑，M4 是多智能体与多宿主，RSI 是一等任务。地图说“不卖自我改进”“不做完整多 Agent 编排”时，必须区分：对外不把 RSI 当卖点，不等于不做 RSI；不重造宿主已有的通用编排与消息总线，不等于放弃 ORSI-owned runtime 的拓扑、handoff 与 cancel scope。

### 主题与机会矩阵

六主题：T1 长程执行与上下文可信层；T2 本地信任根、审计与治理；T3 测量有效性与可撤销 RSI；T4 跨宿主资产护照与分发；T5 协议互操作与生态位置；T6 单位经济、采用与团队买家。

评分：I=影响，F=可行性，D=差异化，R=风险，C=置信度，均为 1 到 5；I/F/D/C 越高越好，R 越高越危险。没有用户访谈的项 I 最多 4。时段是依赖驱动的建议，不是承诺。执行面分五类：runtime（ORSI 自有 runtime 可强制）、host+approval（宿主 adapter 加原生审批双闸）、observe-only（只能检测与取证）、installer（ORSI 安装器可强制）、eval（ORSI 评测器）、protocol（标准/互操作）。

| 机会 | 主题 | 痛点与现有替代 | ORSI 机制 | 执行面 | 首个实验 | 时段 | I | F | D | R | C | 证据与状态 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| M1 Runtime 最小纵切 | T1 | M1 未开始；单 Agent 任务无法端到端跑；宿主各有自己的 loop | Context Engine、Tool Runtime、Model Gateway、单 Agent 任务、事件与资产 | runtime | 10 条真实任务从 task 到 artifact 全事件可重放；失败可恢复 | 0-90d | 4 | 4 | 2 | 3 | 4 | 机制：v1 §14；状态：none |
| 事件信封 v2 与迁移 | T1 | 信封无 proposal_id/trace_id/principal/origin；schema v1 无迁移；append O(n) | envelope_version 进哈希域；v1/v2 双读；迁移 dry-run、checkpoint、回滚；字段白名单 | runtime | 3 份合成 v1 日志 v2 verify/replay；新字段不改旧哈希；161 项测试不回归 | 0-90d | 4 | 5 | 2 | 2 | 4 | 机制：types/event/schema/store；状态：none |
| Claude Code 真实适配器 | T1 | 只有 fixture；Claude assistant/system/result 无 timestamp、无连续 seq，user 可选，transcript 有 timestamp；spawn 无 env_clear/sandbox | declared/observed/verified；native_seq 映射；tool pairing；approval 桥；正负 canary | observe-only | 10 条真实会话字段填充 ≥80%；adapter 崩溃不污染内核；卸载负 canary | 0-90d | 4 | 4 | 3 | 3 | 3 | 机制：adapter/host-adapter 研究；状态：fixture only |
| 长任务续跑护栏 | T1 | 长任务压缩/崩溃/中断后停半途；DSH 只数轮次；Codex 只有 token 预算；Claude resume 不恢复进程/副作用 | checkpoint、P0 typed carry-over、压缩后验收、resume 新 Attempt、no-progress blocker | runtime / observe-only | 20 条长任务 kill daemon 或强制压缩；完成率、token/费用、重复副作用、resume 成功 | 0-90d | 4 | 3 | 4 | 3 | 3 | 机制：kernel/plan/replay；状态：none |
| ContextBlock 与压缩 provenance | T1 | 压缩会丢约束与审批语义；宿主压缩不可拦截；替代是 Codex world state、DSH surface、Claude 文件回注 | 类型化 ContextBlock；P0 不可摘要；role-typed 序列化；rehydration manifest；seeded-constraint acceptance | runtime / observe-only | 30 条长任务连续 3 次压缩；约束保留、可桥接宿主 false approval 为零、tool pairing balanced | 3-9m | 4 | 3 | 4 | 3 | 3 | 机制：memory/context、host adapter；状态：none |
| ToolSession 进程租约 | T1 | 长命令断连/超时/孤儿进程；duplicate side effects；宿主只管自己的进程 | process-range lease、PTY/pipe、offset cursor、heartbeat、orphan sweep、reconnect receipt | runtime | 50 条长命令 kill -9/断连；重连成功、输出缺口、重复副作用、orphan、result_unknown | 3-9m | 4 | 3 | 4 | 3 | 3 | 机制：tool runtime/workspace；状态：none |
| Claim Ledger 与 A/A | T3 | 改进声明无 CI/MDE/null band；RSIHub hillclimb 只比裸分，虽 EvaluationContract 有 repetitions但 gate 无统计门；替代是排行榜与人工 review | Claim 绑 EvalContract/PAP/EvalReport digest、effect、CI、MDE、scope、expiry；instrument 变即 STALE；A/A 模拟；撤销不删历史 | eval | 10 条任务方向性 pilot 测方差；A/A 用模拟/置换估计 false promotion；20-30pp 需 30-60 任务 | 3-9m | 4 | 4 | 4 | 2 | 3 | 机制：eval/RSI 研究；状态：none |
| Meta-eval 与 planted effects | T3 | evaluator 未被验证；judge 漂移、false accept/reject、MDE/CI 覆盖未知 | deterministic mock agent + cassette 构造已知效应；跑 EvalContract/PAP/Gate；测 FAR/FRR、CI 覆盖 | eval | 30 条合成任务 × 3 效应 × 2 臂 × K=3；alpha=0.05 测 false promotion 与 CI coverage | 3-9m | 4 | 4 | 4 | 2 | 3 | 机制：eval 研究；状态：none |
| 诊断证据契约与弃权 | T3 | 诊断输入被截断；缺失被当 0；Who&When 类定位弱 | FailureCase capture_status、EvidenceRef E0-E4、四轴 confidence、needs_evidence | eval | 20 条真实失败双人标注；测 kappa、citation validity、abstention | 3-9m | 3 | 3 | 4 | 2 | 3 | 机制：RSI 诊断研究；状态：none |
| InterventionReceipt 与 LOO | T3 | bundle 内多条 edit 共享一次 rollout；per-change verdict 让同一 transitions 被共享 | 每个 edit 生成 receipt；paired placebo；LOO/Monte Carlo Shapley；交互显著判 CONFOUNDED | eval | 3 条 edit（有效、null、有害）× 5 任务 × 3 reps × 2 臂；符号恢复与成本 | 3-9m | 3 | 3 | 4 | 3 | 3 | 机制：RSI 诊断/归因；状态：none |
| Transfer Gauntlet | T3 | train +14.0pp 到 full 只剩 +2.2pp；跨宿主/模型迁移无协议；负迁移有实例 | TransferContract；源/目标/回归任务集；matched no-skill 臂；per-task paired；certified for host X | eval | 3 技能 × 2 仓库族 × 2 宿主，每格 20 任务；预注册 MDE；poisoned skill 负对照 | 3-9m | 3 | 3 | 4 | 3 | 2 | 机制：RSIHub/RSIGym；状态：none |
| 签名 checkpoint 与离线审计 | T2 | 厂商审计面覆盖不一致；M0 无密钥链不抗伪造；事故取证缺跨宿主 | host key + 外部锚、epoch/sequence、key custody、signed bundle、offline verify、CustodyEvent、redaction | runtime / observe-only | 恶意 MCP fixture 导出；第二台机离线验签；篡改/伪造/截断/错 epoch 全拒绝 | 3-9m | 4 | 3 | 5 | 3 | 3 | 机制：security/storage；状态：none |
| 审批完整性 | T2 | 宿主审批可伪造/广播 first-wins/不带参数；M0 只有 Proposal 状态机，无 Request/Decision/Grant | 三分离；principal、action_digest、policy_version、expiry、quorum；Kernel 铸 grant | runtime / host+approval | 伪造 yes、广播、参数不符、过期 grant 四类攻击；正常对照；延迟/误杀 | 3-9m | 4 | 4 | 3 | 2 | 4 | 机制：security/control-plane；状态：none |
| Taint-aware PEP | T2 | MCP/web/issue 注入；lethal trifecta；prompt filter 在自适应攻击下失效 | ContentOrigin + sticky taint；PDP/PEP；external_send approval/DLP/allowlist；schema pin | runtime / host+approval | 10 个恶意 MCP fixture；action-level ASR、canary 外发为零、typed denial、over-refusal | 3-9m | 4 | 2 | 4 | 4 | 2 | 机制：security/tool runtime；状态：none |
| Bundle 编译器与 InstallLedger | T4 | 同一 skill/hook/MCP 要维护 N 套；安装不可逆、卸载残留、升级漂移 | canonical BundleManifest；编译到宿主布局；InstallLedger；零残留卸载；config 反向恢复 | installer | no-op skill+hook+MCP 编译到 Claude Code 与 Codex；正负 canary；卸载哈希回基线 | 6-12m | 4 | 4 | 4 | 3 | 3 | 机制：distribution；状态：none |
| 签名 Bundle 与离线撤销 | T4 | 插件以用户权限执行任意代码；合法 provenance 也可能带恶意载荷；无法回答版本是否被撤销 | manifest_digest 身份；DSSE 双签；RevocationSnapshot epoch/ack；block_install/block_run 在 dispatch 强制 | installer | 12 fixture：篡改、错 signer、恶意 payload、revoked digest、过期快照、install script、dependency confusion | 6-12m | 4 | 3 | 5 | 3 | 2 | 机制：distribution/security；状态：none |
| 门控技能合成与负经验 | T4 | SkillOpt 无 gate 五夜从 0.554 崩到 0.026（-52.8pp）；被拒编辑不记录；共享技能不重验 | held-out 轮换 + strict gate；negative ExperienceEntry；AssetAdmission；默认关闭共享、人工 adopt | runtime / asset | 20 条重复任务按 8/6/6 切分，3 晚 × gate on/off × 2 seeds；secret/注入检出 | 6-12m | 3 | 3 | 4 | 3 | 2 | 机制：SkillOpt/RSI 诊断；状态：none |
| 跨宿主成本账本 | T6 | 各宿主 credits/消息配额/session/seat 与 API 价不可比；订阅边际成本不可见；月底才知道超支 | PriceBook；reserve/settle；两本账；self_reported 与 unaccounted；预算到限拒绝派发 | gateway / runtime | 10 任务 × Claude/Codex API 计费；accounted ≥70%，unaccounted ≤30%，误差 ≤5% | 6-12m | 3 | 3 | 4 | 3 | 1 | 机制：model-gateway；状态：none |
| 多 Agent 体检与首跑向导 | T6 | N 个安装器/登录/配置根；不知道谁已登录、谁版本漂移、谁插件冲突 | init/detect/capabilities/doctor；declared/observed/verified；dry-run 零写入；统一退出码 | installer / CLI | 干净 macOS 预装 Claude/Codex；dry-run 记录宿主、版本、认证、配置根；time-to-first-run | 3-9m | 3 | 5 | 2 | 1 | 4 | 机制：control-plane/host-probe；状态：none |
| HandoffAcceptance 跨协议回执 | T5 | A2A 有 taskId/artifacts，MCP Tasks 有 result，ACP 有 stop reason，但没有 artifact digest、验收、幂等、接收方签名对齐 | bundle_id、digests、verdict、idempotency、receiver signature、instrument/contract digest；映射 A2A/MCP/ACP | protocol | 只读 A2A server 暴露一个任务类型；SUBMITTED/WORKING/COMPLETED；INPUT_REQUIRED 触发 approval；重复投递验幂等 | watch | 3 | 2 | 5 | 3 | 1 | 机制：interop 研究；状态：none |

**读表口径。** I/F/D/R/C 是方向性评分，不是效用函数；没有用户访谈的项 I 最多 4，没有 ORSI 原型的项 C 最多 3。执行面决定承诺强度：runtime 与 installer 可以声称预防，host+approval 只能在宿主配合时声称双闸，observe-only 只能声称检测与取证。痛点证据在“痛点与现有替代”列，默认是 doc-external 或 inference；机制证据在“证据与状态”列，参考项目源码标 reference-code-confirmed，ORSI 源码才标 code-confirmed，ORSI 实现状态明确 none/prototype/tested。所有 D=5 的项必须在 30 天内补竞品矩阵（LangSmith、Langfuse、Braintrust、Arize、Galtea、Portkey、AgentOps、Helicone、LiteLLM）与 build-vs-buy，否则降一档；没有 WTP 证据的项 I 不超过 4。

### Top 5 bets

每个 bet 在 30/60/90 天做 kill review，指标、阈值、观察窗口、owner 与 decision 必须预注册；没有 owner 的指标不算 kill criteria。Top 5 不是五个并行 90 天项目：Bet 1 是 0 到 90 天的唯一主线，Bet 2 到 Bet 5 是 3 到 12 个月的 gate，依赖 Bet 1 的事件 v2、adapter 与测量底座。

**Bet 1（0 到 90 天）：可验证运行时纵切。** M1 最小纵切（Context Engine、Tool Runtime、Model Gateway、单 Agent 任务）加事件 v2 加 Claude Code 真实适配器加最小长任务续跑护栏加测量 pilot。为什么现在：M0 已有事件链、状态机、SQLite 投影与 CAS；改 schema 的最佳窗口是没有外部用户数据；Claude Code 是长任务密度最高的宿主，hooks 与 transcript 有文档面；宿主压缩与 resume 已存在但没有 provenance 验收。为什么是 ORSI：事件源、单写者、CAS 与状态机天然适合 checkpoint、replay 与验收；宿主做不了跨宿主证据归一。90 天证明：10 条真实会话字段填充 ≥80%；20 条长任务强制压缩与 kill -9；约束保留、可桥接宿主上的 false approval 为零、重复副作用为零、ORSI-owned runtime 上的 resume 成功率与返工分钟可复现；测量 pilot 给出 sd_diff、ICC、flip rate 与成本；只作方向性结论，不作统计显著。Kill criteria：字段覆盖 <80%；无法检测 compact boundary 或无法重建/验收约束；用户不跑多小时任务；adapter 维护成本超过价值；M1 纵切在第 60 天仍未端到端跑通。若第 6 周 M1 未端到端，缩到事件 v2 加 adapter，把续跑移到 Research next，不把整个 90 天赌在压缩拦截上。

**Bet 2（3 到 9 个月）：Claim Ledger 与变更验证层。** Claim 绑 EvalContract/PAP/EvalReport digest、effect、CI、MDE、scope、expiry；instrument 变即 STALE；A/A 用模拟/置换估计 false promotion；先做 10 条方向性 pilot 测方差，再做 20 到 30 条 pilot 与 power，20 到 30pp 需要 30 到 60 条任务。对外它是“变更验证层”，不要求买家相信 RSI；内部它服务于 RSI。Bet 2 的前 90 天不做统计门，只做 schema、A/A 模拟与方向性 pilot。Kill criteria：没有真实任务池；A/A 门过保守导致无 claim 可通过；用户不愿为验证付费；judge 无法校准；目标效应低于 MDE。

**Bet 3（3 到 9 个月）：签名 checkpoint 与离线审计包。** host key 或 Merkle root 签名；外部锚（RFC3161/透明日志/append-only witness）；单调 epoch/sequence；OS keychain/TPM/Secure Enclave 托管与轮换/撤销；bundle 带 event range、CAS、approvals、policy、tool receipts、redaction manifest、CustodyEvent；离线 verify。必须区分“自上次锚点以来 tamper-evident”与“完整”；Bet 3 的前 90 天原型必须包含截断/抑制负例。审计包发布前必须通过数据分级与最小化、静态加密、保留与 legal hold、DPA/DSAR、数据驻留与 redaction 验证负例；redaction manifest 不是保证。Kill criteria：append 开销不可接受；没有团队买家；密钥托管与轮换成本超过价值；合规买方只接受云 SIEM；隐私影响评估不通过。

**Bet 4（6 到 12 个月）：跨宿主 Bundle 编译器与 InstallLedger 加签名撤销。** canonical BundleManifest 编译到 Claude Code 与 Codex（Qoder 作为 discovery/stretch）；InstallLedger 记 before/after 哈希、config 反向恢复、ownership、backup、tombstone；卸载只删哈希匹配且 ownership=whole 的文件；RevocationSnapshot epoch/ack。为什么是 ORSI：内容寻址 CAS、manifest、CapabilitySet 与事件链天然适合做安装账本；ORSI 不站队宿主。Kill criteria：宿主格式或 ToS 阻断；只能覆盖 1 个宿主；用户不愿为安装器付费；宿主自带 ledger。

**Bet 5（6 到 12 个月）：跨宿主成本账本。** PriceBook、FrozenRouteLedger、reserve/settle、两本账、self_reported 与 unaccounted；只对 API 计量/可观测价格计算 cost per accepted change，订阅 seat 成本单列；accounted spend ≥70%，unaccounted ≤30%，否则降级为 dashboard/research。竞品 LiteLLM、Helicone、Portkey 已有跨 provider 计量，ORSI 的差异是跨宿主工作流与 accepted change。Kill criteria：accounted <70%；unaccounted >30%；用户只想要免费 dashboard；厂商把跨宿主账单做成免费功能。

### 研究议程

**Build now（0 到 90 天）**

1. M1 Runtime 最小纵切：Context Engine、Tool Runtime、Model Gateway、单 Agent 任务、事件与资产。依赖：M0 内核；产出：真实任务从 task 到 artifact 全事件可重放；验收：10 条任务，失败可恢复，161 项测试不回归（2026-11-05 已复跑 161 项通过）。
2. 事件信封 v2 与迁移工具：envelope_version 进哈希域；v1/v2 双读；迁移 dry-run、checkpoint、逐段校验、可回滚；字段白名单；未知字段保留。验收：3 份合成 v1 日志 verify/replay；旧哈希不变；带 checkpoint 的 append p95 下降。
3. Claude Code 真实适配器与 TraceEvent 归一：三层能力探测、native_seq 映射、tool pairing、approval 桥、正负 canary、受限 spawn（env_clear、cwd、rlimit、kill 树）。验收：10 条真实会话字段填充 ≥80%；adapter 崩溃不污染内核；卸载负 canary 不复述。
4. 长任务续跑护栏最小纵切：checkpoint、P0 typed carry-over、压缩后验收、resume 新 Attempt、no-progress blocker；resume 与 fork 默认 disarmed。先做 2 周 compact boundary 可行性 spike，确认 observe-only 能检测与重建，再决定是否承诺 provenance。验收：20 条长任务 kill -9/强制中断；完成率、token/费用、重复副作用、rearm 次数。
5. 测量 pilot：20 到 30 条候选任务乘 baseline 3 次，测 sd_diff、ICC、flip rate、任务级方差与成本；不设统计门，只用于后续 power 与任务池筛选。验收：coverage、UNVERIFIED 率、MDE 可复算。

这五项是 90 天的最大包。若 M1 到第 6 周仍未端到端，只保留 M1、事件 v2 与 adapter，续跑与 pilot 移到下一个 90 天；任何一项没有 owner、预算与验收，不算 Build now。不能把 Claim Ledger、签名审计、Bundle 或成本账本塞进这个包。

**Research next（3 到 12 个月）**

Claim Ledger、签名审计、ContextBlock/ToolSession 3 到 9 个月；Bundle、成本账本、门控技能 6 到 12 个月。每项有独立 gate，不与 Bet 1 并行挤占 90 天。

1. Claim Ledger、A/A 模拟与 meta-eval：Claim 对象、instrument identity、STALE/revoked、A/A 报告、judge None 规则；deterministic mock agent + cassette 构造已知效应。验收：A/A false promotion 用模拟估计；方向性 pilot 可复现；20 到 30pp 的 power 可复算。
2. 签名 checkpoint、离线审计包与 Approval 完整性：外部锚、epoch、key custody、redaction、CustodyEvent、离线 verify；ApprovalRequest/Decision/Grant 三分离。验收：恶意 MCP fixture、截断/抑制、伪造签名、错 epoch 全拒绝；正常审批对照。
3. ContextBlock 与 ToolSession：类型化 ContextBlock、P0 不可摘要、rehydration manifest、seeded-constraint acceptance；process-range lease、offset cursor、heartbeat、orphan sweep、reconnect receipt。验收：30 条长任务压缩；50 条长命令断连；重复副作用、orphan、result_unknown 收敛。
4. Bundle 编译器、InstallLedger 与签名撤销：canonical manifest、编译到 Claude Code 与 Codex、正负 canary、零残留卸载、RevocationSnapshot。验收：4 个负例 fail-closed；配置哈希回基线；Codex 导入路径。
5. 跨宿主成本账本：PriceBook、两本账、accounted/unaccounted、预算闸门。验收：10 任务 × Claude/Codex API 计费；accounted ≥70%；预算到限拒绝；未知价格不写 0。
6. 门控技能合成与负经验：held-out gate、negative ExperienceEntry、AssetAdmission、默认关闭共享、人工 adopt。验收：20 条重复任务 × 3 晚 × gate on/off × 2 seeds；重复失败率、false-avoid、secret/注入检出。

**Watch（9 到 18 个月，不投入主线）**

1. 最小团队控制面：只读聚合、策略分发、集中审计/撤销、管理员视图；触发条件是 2 到 20 人团队有付费意向与至少 2 个宿主，否则不做。
2. Skills over MCP、Server Card 与 AI Catalog：至少 2 个主流宿主支持 Skills 扩展或 client matrix 填满；否则只做安装器回退。
3. A2A HandoffAcceptance、ACP v2 与 WIMSE：有真实跨组织接收方或企业 IdP 需求；否则只保留 JSON Schema 草案。
4. OTel GenAI 与 Agent SLO：schema URL 定稿、verified task success 语义；否则只预留 trace_id 与 span_id。
5. 世界模型与模拟器评测：代码语义相关性证据达到预设阈值；否则放弃。
6. IDE/CI 分发面、Windows parity、远程/移动审批、eval awareness：等个人楔子验证后再排期。

### 范围对账

| 桶 | 包含 | 不包含 |
|---|---|---|
| Build（M1-M3） | Runtime、事件 v2、Claude/Codex Adapter、长任务续跑、Eval/Claim、Audit/Approval、Bundle/InstallLedger、Cost Ledger、ORSI-owned 多智能体拓扑与 handoff | 宿主已有的通用编排与消息总线、完整 IR 平台、SLO 引擎 |
| Sell（对外话术） | 不丢工作、少返工、能交代；跨宿主可见性、长任务续跑、审计/Claim、成本；个人（先）与团队（最小控制面就绪后） | 不把“自我改进”当主卖点；不承诺 exactly-once 或完整取证 |
| Watch（触发条件） | A2A/ACP/WIMSE/OTel/Skills over MCP/AI Catalog/世界模型/Agent OS/IDE/CI/Windows/远程审批/eval awareness | 未触发前不投入主线 |
| Never（原因） | 通用压缩器/resume 重造、完整 Incident Ledger/IR、Agent SLO 引擎、AI Catalog、WIMSE/SPIFFE、A2A 跨组织、完整多 Agent 消息总线、世界模型、自动 adopt 技能、共享技能漫游、订阅制按任务精确计价、20 席以上企业控制面、自创 plugin 格式、OTel exporter、自举 RSI 主线、speculative compaction、通用长期记忆 | 会被宿主吸收、无法证伪、依赖未定标准、或与本地优先单用户冲突 |

**范围说明。** “不卖 RSI”是信息策略，不是架构删除；RSI 仍是一等任务。“不做完整多 Agent 编排”指不重造宿主已有的通用编排与消息总线；ORSI-owned runtime 仍保留 v1 的四类拓扑、handoff、cancel scope 与 budget。若地图要改变架构范围，必须写 scope-change note 并更新 README 与架构 v1，不能只在研究文档里改。

### 避免

- 不要做更强的通用压缩器或通用 resume；宿主已在做，ORSI 只做 provenance 验收、回执与跨宿主证据。
- 不要在 BYOA 模式下承诺“拦截宿主压缩”；host adapter 只能 observe-only，检测 compact boundary、事后 rehydration 与验收。
- 不要把 observe-only 的检测说成预防；只有 ORSI-owned runtime 与 installer 可以声称强制，host+approval 只能声称双闸。
- 不要在 M1 未完成时把 Claim Ledger、签名审计、Bundle 或成本账本放进 90 天；先 M1，再事件 v2，再适配器与续跑。
- 不要用 10 条任务证明 +5pp；10 条只允许方向性结论，20 到 30pp 需要 30 到 60 条任务，A/A 用模拟而不是单次实验。
- 不要把 Claim Ledger 当 RSI 营销捷径；对外它是变更验证层，内部才服务 RSI。
- 不要用无密钥哈希链做对抗性证据；签名之外还要外部锚、epoch、key custody 与截断/抑制负例。
- 不要把“自上次锚点以来 tamper-evident”说成“完整”；不要把签名当成来源或身份证明。
- 不要假设宿主会提供完整事件、审批桥或压缩拦截；先做 10 条真实会话的字段填充率。
- 不要把“合法 provenance”当安全；供应链事件表明签名链也可能被滥用，必须做 runtime 撤销与 block_run。
- 不要把安装器当护城河；Bundle 是获客楔子，护城河是账本历史、签名信任与已验证资产。
- 不要用“误差 ≤5% 或明确 unaccounted”通过成本验收；必须设 accounted ≥70%、unaccounted ≤30%，订阅 seat 成本单列。
- 不要在订阅制下计算 per-task 边际成本；只有 API 计量/可观测价格能算 cost per accepted change。
- 不要把个人买家和团队买家混在一起；团队需要最小控制面，个人先验证 WTP。
- 不要在没有用户访谈时给 impact 5；没有竞品 build-vs-buy 时不要给差异化 5。
- 不要把外部 preprint、单 seed、厂商自报的数字当先验；本文已删除无法追溯的具体数字，保留的必须带来源与日期。
- 不要重造宿主已有的通用多 Agent 消息总线；ORSI-owned runtime 的拓扑与 handoff 仍保留。
- 不要把“不卖 RSI”写成“不做 RSI”；不要把“不做完整编排”写成“放弃多智能体”。
- 不要在没有 ToS/许可证审查时承诺 Claude/Codex/Qoder 跨宿主行为；Qoder/WorkBuddy 扩展面未公开，先做 discovery。
- 不要在没有隐私影响评估时导出含 prompt/代码/diff/tool receipts 的审计包；redaction manifest 不是保证。
- 不要忽略 Windows parity、远程审批、IDE/CI 分发面与 eval awareness；它们可能阻断团队采用。
- 不要先跑再补契约；M1、事件 v2、TaskCard/EvalContract/PAP 必须先冻结，再 pilot 与正式 run。

### 开放问题

- 目标用户是否真的同时使用 2 个以上 Agent，且每周跑多小时任务；这个切片有多大。
- 首个收入楔子是个人开发者、共享单机，还是 2 到 20 人团队；ACV、采购周期与付费触发点是什么。
- 2 到 20 人团队是否愿意为本地审批、预算与审计付费；最小团队控制面要包含哪些能力。
- 宿主 hooks 与 SDK 能拿到多少事件；压缩事件是否可检测；审批是否可桥接。
- 工具所有权归宿主还是 ORSI；这决定 ToolSession、Cost 与 Compaction 三条线。
- 事件 v2 的字段集：proposal_id、attempt_id、trace_id、principal、origin 哪些进哈希域；如何双读与迁移。
- 签名密钥放在哪里；如何轮换、撤销与多设备同步；本地信任根被盗的爆炸半径多大。
- 压缩 P0 不可摘要集如何按任务类型校准；过宽与过窄的代价如何量化。
- Claim Ledger 的 instrument identity 包含哪些字段；模型 revision、host adapter、judge 与 price 变化如何触发 STALE。
- A/A 门的 alpha 与 MDE 如何预注册；20 到 30 条任务能否检出有意义的效应。
- judge 与 proposer 如何隔离；judge 失效记 None 还是 0；分母规则是什么。
- 负 ExperienceEntry 的 scope 与 TTL 如何设；false avoidance 如何测。
- 跨宿主 handoff 是否违反厂商 ToS；session 能否暂停；认证态能否迁移。
- MCP Skills over MCP 的 server identity 与 URI 如何与 ORSI asset id 对齐；文件变更审批失效如何映射。
- ORSI 的开源与闭源边界：事件 schema、adapter、EvalContract 开放，团队控制面闭源，是否足够。
- 如果宿主推出官方跨宿主 ledger 或 audit，ORSI 的应急定位是什么。
- 如何把 HandoffAcceptance、Claim 与 RevocationSnapshot 推进标准而不被大厂拿走定义权。
- 单用户本地优先与跨用户数据飞轮如何并存；联邦校准是否可行。
- Windows parity、远程/移动审批、IDE/CI 分发面何时进入主线。
- eval awareness / sandbagging 如何进入 Claim Ledger 与 Gate；是否需要独立 canary 任务。
- 竞品 LangSmith、Langfuse、Braintrust、Arize、Galtea、Portkey、AgentOps、Helicone、LiteLLM 的 build-vs-buy 边界。
- 真实任务池的获取、同意、隐私、repo 许可证与 sealed 数据保管。
- 开源/标准治理、专利、conformance 认证与社区策略。

### 证据缺口

- 没有 ORSI 侧真实宿主会话夹具：字段填充率、事件缺口、工具配对与审批可见性都未实测。
- 2026-11-05 已用 `~/.cargo/bin/cargo test --workspace --offline` 复跑 161 项通过；此前会话未执行，161 是仓库内测试计数与 M0 笔记声明。
- 没有做 kill -9、断连与并发故障注入；所有恢复能力来自静态阅读。
- 没有事件 append 与迁移成本、checkpoint 收益、typed context token 开销、审计 bundle 大小的 benchmark。
- 没有统计功效试点：n=10 的 MDE 约 34pp 来自既有决策文档，未做本地方差、ICC 与 flip rate。
- 没有 judge-human gold set：false accept/reject、Cohen kappa、cross-judge 一致率未知。
- 没有用户访谈、问卷、支付意愿、ACV 与采购周期数据；买家判断来自定价页与文档推断。
- 没有竞品全景：LangSmith、Langfuse、Braintrust、Arize、Galtea、Portkey、AgentOps、Helicone、LiteLLM 未逐项比对。
- 没有许可证与合规审查：Apache-2.0 边界、RSIGym 的 CC BY-NC、benchmark 数据许可、MCP/ACP/A2A 规范许可都未评估。
- 没有宿主 ToS 与 plugin 政策验证；Qoder 与 WorkBuddy 的扩展面未公开。
- 没有真实 MCP 2026、ACP 与 A2A 握手；client matrix 空白不等于不支持。
- 没有跨用户联邦校准的隐私与合规设计；差分隐私与校准价值的权衡未测。
- 没有 ORSI 自己的注入 ASR、沙箱逃逸、审批伪造与供应链撤销传播实验。
- 没有团队控制面、Windows parity、远程审批、IDE/CI 分发面、eval awareness 的实现或实验。
- 没有数据分级、静态加密、保留/legal hold、DPA/DSAR、数据驻留与 redaction 验证。
- 没有 IR 消费方工作流：谁读 ForensicBundle、如何导出 SIEM/工单、legal hold、监管通知、演练频率。
- 没有支持/运维模型：2 到 20 人团队的升级、故障、SLA、on-call、数据迁移与成本。
- 没有开源/标准治理方案：Claim、HandoffAcceptance、RevocationSnapshot 如何避免被大厂拿走定义权。
- 外部论文数字未复现：Compact-Bench、Async-RBench、Compaction Laundering、SkillOpt、RSIHub 多为单 seed、preprint 或厂商自报；本文已删除无法追溯的具体数字。
- not-found：公开的 agent ForensicBundle 格式、本地 agent identity 信任根实现、离线 revocation ack 的工程测量。
- not-found：A2A、MCP Tasks、ACP 与 AG-UI 的跨协议 acceptance receipt。
- not-found：WorkBuddy 公开定价与套餐；Continue 被 Cursor 收购的官方公告与交易条款。
- 没有 Agent SLO ground truth；OTel GenAI 没有 verified task success 语义。
- 没有企业采购准备度：SOC 2、ISO 27001、DPA、渗透测试与安全问卷都未开始。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| M0 事件信封只有 task/run/attempt/step ID；哈希域 orsi.event.v1；schema v1 精确相等；append O(n) | ORSI `packages/orsi-core/src/{types.rs,event.rs,schema.rs,store.rs}` | code-confirmed |
| forged_replay 重算 hash 后链仍 verifiable，但语义 replay 拒绝 | ORSI `packages/orsi-core/tests/forged_replay.rs:104-144` | test-confirmed |
| Adapter spawn 用 Command::new、stderr inherit、无 env_clear/sandbox/fd 白名单 | ORSI `packages/orsi-core/src/adapter.rs:149-154` | code-confirmed |
| M1 尚未开始；M0 已有事件链、投影、CAS、状态机、CLI、fixture | [M0 实现笔记](../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)；[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):248-258 | doc-confirmed |
| Claude 有 auto-compact/session memory/resume；Codex 有 async compaction 与 exec-server 重连；DSH 有 goal round driver | Claude `src/services/compact/autoCompact.ts`；Codex `core/src/session/async_compaction.rs`、`exec-server/src/client/accepted.rs:37,67-113`；DSH `packages/goal/goal-round-driver/src/index.ts`；[记忆与上下文](2026-11-01-memory-context-deep-dive.md) | reference-code-confirmed + doc-confirmed |
| Codex 可导入 .claude-plugin manifest 与 marketplace | Codex `core-plugins/src/manifest.rs:685`、`marketplace.rs:23`、`external-agent-migration/src/source_cla.rs:6,21` | reference-code-confirmed |
| 宿主压缩与 resume 各解决一段，没有跨宿主 provenance/验收合同 | [Host Adapter](2026-11-02-host-adapter-protocol.md):127；[记录与重放](2026-11-02-recording-replay-determinism.md):53,93 | ORSI 文档 |
| RSIHub hillclimb gate 只比裸分，EvaluationContract 有 repetitions 但 gate 无 CI/MDE；train +14.0pp 到 full +2.2pp | RSIHub `library/gate/hillclimb.py`、`README.md:272-273`；[评测研究](2026-11-03-evaluation-benchmark-design.md) | reference-code-confirmed + doc-confirmed |
| SkillOpt 无 gate 五夜 0.554→0.026（-52.8pp） | SkillOpt `docs/sleep/RESULTS.md:43,47-48`、`skillopt_sleep/gate.py` | reference-code-confirmed + doc-confirmed |
| M0 只有 Proposal 状态机，没有 ApprovalRequest/Decision/Grant | ORSI `packages/orsi-core/src/types.rs:176-207` | code-confirmed |
| 厂商审计面覆盖不一致；Qoder/WorkBuddy 扩展面未公开 | [Security](2026-11-03-security-governance.md):115；[Host Probe](2026-11-01-host-probe-and-eval-instrumentation.md):109 | inference + not-found |
| 签名/撤销/供应链证据层；合法 provenance 也可能带恶意载荷 | [Distribution](2026-11-02-distribution-supply-chain.md):35,55,114；[Security](2026-11-03-security-governance.md):107 | ORSI 文档 + doc-external |
| Harbor 是 cause×retry×grade，不是三级 fallback；verifier 以 reward 文件为准 | Harbor `src/harbor/models/trial/error_policy.py`、`src/harbor/verifier/verifier.py:69-124,245-310` | code-confirmed |
| Claude resume 会过滤/注入/重跑 hooks 并复制 plan/file history，不恢复进程/副作用 | [记录与重放](2026-11-02-recording-replay-determinism.md):53,93；[Host Adapter](2026-11-02-host-adapter-protocol.md):127 | ORSI 文档 |
| Claude assistant/system/result 无 timestamp，user 可选，transcript 有 timestamp | [Host Adapter](2026-11-02-host-adapter-protocol.md):54 | ORSI 文档 |
| MCP 2026-07-28 无状态核心与 extensions；ACP、A2A、AG-UI、WIMSE、OTel GenAI 在演进；无跨协议 acceptance receipt | https://modelcontextprotocol.io/specification/2026-07-28/changelog.md、https://agentclientprotocol.com/llms.txt、https://a2a-protocol.org/latest/specification/、https://datatracker.ietf.org/doc/draft-ietf-wimse-aims/、https://raw.githubusercontent.com/open-telemetry/semantic-conventions-genai/main/docs/gen-ai/gen-ai-agent-spans.md（2026-11-03） | doc-external |
| M0 测试 161 项是仓库内计数与笔记声明，2026-11-05 已复跑通过 | [M0 实现笔记](../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md) | doc-confirmed + 本地执行 |
| P1 MDE 34pp（n=10）/58pp（gate=5）；20pp 约需 50 条任务 | [P0 协议](2026-11-01-p0-protocols.md):55；[评测研究](2026-11-03-evaluation-benchmark-design.md):42,57,164 | ORSI 文档 |
| Who&When 类诊断定位弱；诊断输入截断与缺失当 0 | [RSI 诊断](2026-11-03-rsi-diagnosis-attribution.md):83-95；[评测研究](2026-11-03-evaluation-benchmark-design.md):314-330 | ORSI 文档 |
| SWE-Bench+ 32.67% 解法泄漏、31.08% 弱测试、12.47%→3.97% | https://arxiv.org/abs/2410.06992（2026-11-03） | doc-external |
| RSIHub 21 字段、partial_floor 调用点、sealed convention | [评测研究](2026-11-03-evaluation-benchmark-design.md):331-370 | ORSI 文档 |
| 模型网关的 model_binding、price_version、usage 语义 | [模型网关](2026-11-02-model-gateway-routing-cost.md):131；[评测研究](2026-11-03-evaluation-benchmark-design.md):101-107 | ORSI 文档 |
| 多智能体拓扑、handoff、cancel scope、budget 仍是 ORSI-owned runtime 范围 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):126-133；[多智能体执行](2026-11-03-multi-agent-execution.md):90-230 | ORSI 文档 |

**数字口径。** 外部基准、宿主行为与供应链事件以固定版本/日期为准；本文删除了无法追溯的 Qoder/Codex/Claude audit 细节、TanStack/s1ngularity/Shai-Hulud 具体计数、TelemetrySuffBench/SWE-Bench Illusion/Compact-Bench 具体百分比。保留下来的 RSIHub +14.0/+2.2、SkillOpt 0.554→0.026、SWE-Bench+ 32.67/31.08/12.47→3.97 都有本地或外部来源；仍应视为待复现证据，不是 ORSI 实测。

## 适用边界

- 本文基于 ORSI 源码与既有研究、七个钉版参考项目、公开标准与少量外部论文的静态阅读；未运行基准、未安装依赖、未做用户访谈、未做故障注入、未做竞品实测。
- 161 项测试已于 2026-11-05 复跑通过；M1 尚未开始；事件 v2、Claude adapter、Claim Ledger、签名审计、Bundle、成本账本都未实现。
- 外部数字与厂商能力可能随版本变化；Qoder/WorkBuddy 扩展面、MCP/ACP/A2A 采用率、OTel GenAI 状态、定价页都需要在决策前复核。
- 评分是方向性启发式，不是统计结论，也不是预算或排期承诺；执行顺序由依赖决定，尤其是 M1 → 事件 v2 → 真实 adapter → Claim/Audit/Bundle/Cost。
- 结论适用于本地优先、单用户/共享单机起步的 ORSI；2 到 20 人团队需要最小控制面，企业 20 席以上控制面暂不做。
- 文中事件 v2、Claim Ledger、InstallLedger、RevocationSnapshot、HandoffAcceptance、Transfer Gauntlet、Team Control Plane 等均为候选；v1 仍是 draft，任何范围变更需 scope-change note、ADR 与[术语表](../GLOSSARY.md)登记。
- 参考项目与第三方 benchmark 的许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；RSIGym 是 CC BY-NC 4.0，商用需另行许可；本文只引用机制，不复制代码。