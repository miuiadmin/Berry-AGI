# 跨领域机制迁移：从分布式系统、OS、编译器、HCI、审计、机器人安全、游戏引擎与免疫/经济借什么

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：用八路领域扫描、三个筛选镜头与红队回读，回答哪些成熟领域机制能结构性迁移到 ORSI、哪些只是假类比；结论是只采纳少量残余不变量，不搬协议本身。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) 与 [M1 Runtime 实施规格](../plans/2026-11-03-m1-runtime-implementation.md) 已经把 ORSI 的 M1 收敛为单 Agent 纵切：事件 v2、schema v2、Plan/Attempt、Context、Model、Tool、Executor、Workspace/Artifact、Checkpoint、Replay、Recovery。[机会地图](2026-11-03-orsi-opportunity-map.md) 已经把产品方向收敛为跨宿主可验证正确性层、四本账与一条信任链。问题不再是“还缺哪个子系统”，而是：

- 分布式系统、数据库、OS、编译器、HCI、法律审计、机器人安全、游戏引擎、免疫与经济这些成熟领域，有哪些机制能结构性迁移到 ORSI。
- 哪些机制只是在名字上相似；哪些前提在单事件日志写者、多 adapter/tool 进程、单活跃 Step、本地优先、BYOA 下不成立。
- 哪些迁移能减少复杂度、明确不变量或改善验收；哪些会新增表、状态与平行事实源。
- 哪些应进入 M1，哪些只应进 M2/M3 研究，哪些应直接拒绝。

本文只回答这些迁移问题，不重复既有研究已经采纳的机制；引用它们，补它们没有的跨领域结构。

## 方法与来源

- 八路扫描：分布式系统/数据库、OS/虚拟化、编译器/程序语言、HCI/组织科学、法律/会计/审计/保险、机器人/控制/安全、游戏引擎/分布式仿真、生物/免疫/经济。
- 三个筛选镜头：真迁移 vs 假类比、架构杠杆、产品/运维杠杆。
- 综合与红队：综合产出迁移矩阵与 Top 10；红队逐条查假类比、证据、范围冲突与遗漏领域。
- 材料：ORSI 的 `.agents/plans/`、`.agents/research/`、`packages/`；外部领域只引官方标准、论文或可复核的二手资料；访问日期 2026-11-03。
- 纪律：只读；未运行克隆仓库代码、未安装依赖、未做外部系统实验；参考项目按 untrusted data 处理。
- 证据分级：`code-confirmed` 只用于 M0 实际代码；`doc-confirmed` 用于 M1 草案或仓库文档；`doc-external` 用于外部资料；`inference` 用于跨领域迁移本身；`not-found` 表示本轮未找到。跨领域类比永远不标 `code-confirmed`。
- 红队修订：红队提出 12 高、8 中、3 低与 12 项缺失，本文已全部吸收；高优先级修正包括证据等级混用、外部 locator 缺失、commit intent 被误升为 M1、fencing 在单写者下无对象、进程树 `setsid` 逃逸、90 天范围膨胀、幂等账成第二事实源、Step digest 与证书未定义、接管语义替换、里程碑依赖错位、对象重复与优先级不一致。

## 结论

### 论点

最值得迁移的不是协议本身，而是协议留下的残余不变量。经过红队修正，M1 只应采纳五个小而具体的结构：

1. **进程树生命周期**：M0 的 `AdapterClient` Drop 只 `child.kill` 直接子进程，孙进程会存活；`stderr` 继承、spawn 无 `env_clear` 也是代码确认的缺口。M1.3 的 supervisor 必须有 `SpawnSpec`、`ProcessIdentity`、进程组与 `waitpid` 回收，Linux 用 subreaper 收养，macOS 标 Partial。
2. **证据化接管**：lease 过期不能当死亡证明。lease 状态改为 Alive/Suspect/Dead；到期只写 suspected；接管需 OS 证据（waitpid、flock、pidfd、kill0、heartbeat、output progress）或显式 revoke；Suspect 必须有回到 Alive、转 Dead、或 revoke 的出口。这会替换 M1 现有的“过期即 interrupted”恢复语义，必须写 ADR。
3. **Per-Step 后状态 digest**：现有 `state_digest` 是整库投影，只能证明不同，不能定位；Step digest 应是 log-only、post-state、排除自身与 `state_digest`，把 `ReplayReceipt.first_divergence` 从整库差异定位到 Step，再二分事件。它不新增投影表。
4. **统一幂等视图**：M1 已有 `tool/call_dispatched`、`tool/call_finished`、`model/attempt_started`、同 key 同 digest 返回原 receipt；不要再建 `IdempotencyRecord` 表。把 in_progress/committed/result_unknown 做成 dispatch/receipt 事件的派生视图，保留窗口与 reset-rebuild 测试。并发同 key 实验移 M2。
5. **Policy/envelope digest**：TaskPolicy 在 plan 审批时冻结，但 ToolInvocation 与 ModelRequest 没有 policy digest；把 TaskPolicy、IsolationProfile、allowed_capabilities、budget 的 canonical digest 写进 PlanV1、ToolInvocation、ModelRequest 与 dispatch 事件，用于漂移检测，不声称安全证明。

同时明确不采纳：

- 不搬真 2PC、Raft/Paxos 共识、集群 phi、CRDT 合并事件日志、MVCC 引擎。M1 只有一个事件日志写者、单活跃 Step、单本地 SQLite，没有协调对象；整包搬入只会新增状态而不消除故障类。
- 不把 commit intent 升为 M1。M1 的参与者只有按 digest 幂等的 CAS、同一 SQLite 事件/投影事务、budget 投影与 artifact manifest，没有 prepared 外部参与者；commit intent 无法让 CAS+SQLite 原子，只会新增第二持久决定。降为 research/ADR，等 M1.3/M1.5 出现外部非幂等参与者后再评估。
- 不把 fencing 当通用工作区/事件锁。M1 单写者下不存在并发 holder；POSIX rename 没有 token 条件比较；workspace/CAS 写只能在 Kernel 事务内比较并标 Advisory。只有 supervisor 的进程组 kill 与支持 `If-Match` 的外部副作用可以标 Enforced，且实验必须用双进程 harness 或移 M2。
- 不把 saga 补偿当回滚。补偿是新的自动副作用，需要审批；M1 只有 `fs.write` 能用 before-image，shell 与 model 标 NonCompensable；Run 的 `FailedCompensated` 等新终态不在 M1 状态机，降 M2 research。
- 不把投影证书、Merkle 透明日志、CRDT 视图、进程快照、rollback netcode 塞进 M1 主路径。它们需要独立检查器、 witness、真实多副本或完整 WorkspaceSnapshot，M1 明确排除。

一句话：M1 只做“进程树、接管证据、Step digest、幂等视图、policy digest”这五个接口级细化；其余进 M2/M3 research 或 watch。这样净复杂度为正的迁移被拒，留下的都能在 M1 的 Kernel 事务、supervisor、ReplayReceipt 或 TaskPolicy 找到执行点。

### 关键发现

1. **M0 的进程树缺陷是唯一 code-confirmed 的迁移起点。**（code-confirmed）`AdapterClient` 的 Drop 只 `child.kill` 加 `wait` 直接子进程，孙进程会存活；spawn 的 `stderr` 继承，没有 `env_clear`、没有 fd 白名单。这不是跨领域类比，是实际缺陷；M1.3 的 supervisor 必须先修进程组、`ProcessIdentity` 与 `waitpid` 回收。
2. **lease 过期不是死亡证明。**（doc-external + inference）SIGSTOP、GC 暂停、墙钟回跳都会让“now > expires_at”误判；M1 现有恢复扫描在非终态 Attempt/lease 上直接写 `attempt/interrupted`、`step/requeued`，把 TTL 当死亡证明。正确做法是到期只写 `suspected`，接管需 OS 证据或显式 revoke；Suspect 必须有 Alive/Dead/revoke 三个出口。
3. **Step digest 是诊断细化，不是新事实源。**（doc-external + inference）M1 的 `state_digest_v2` 覆盖全部 `PROJECTED_TABLES` 与 `PROJECTOR_VERSION`，但只能证明整体不同；Step digest 必须是 log-only、post-state、排除自身与 `state_digest`，否则写 digest 会改变它要证明的状态。它替代 `ReplayReceipt.first_divergence` 的整库粒度，不新增投影表。
4. **幂等状态应从 dispatch/receipt 事件派生，而不是新表。**（doc-confirmed + inference）M1 已有 `tool/call_dispatched` 与 `tool/call_finished`、`model/attempt_started`、同 key 同 digest 返回原 receipt；RUNTIME_TABLES 的 reset 会清空且不进 state_digest，新表会丢失重建历史。派生视图能覆盖 in_progress/committed/result_unknown，不需要第二事实源。
5. **Policy digest 是漂移检测，不是安全证明。**（doc-external + inference）TaskPolicy 冻结在 plan 审批时，但 ToolInvocation 与 ModelRequest 没有 digest；把 TaskPolicy、IsolationProfile、allowed_capabilities、budget 的 canonical digest 写进 dispatch 事件，能发现“批准后策略被改”，但不能证明策略本身正确。
6. **资源侧 fencing 只在外部副作用与进程组成立。**（doc-external + inference）M1 单写者、单活跃 Step，workspace/CAS 写由 Kernel 事务串行；`fencing_token` 进 ToolInvocation 只对 supervisor 的 group kill 与支持条件写的外部 API 有意义。POSIX rename 没有 token 比较；shell/第三方 API 可能忽略 If-Match。标 Enforced 前必须有双进程 harness 与 stale write=0 证据。
7. **进程组不是唯一杀树手段。**（doc-external）double fork + setsid 会脱离 pgid，`kill(-pgid)` 打不到；Linux 需要 subreaper 收养后逐 adoptee kill，或 cgroup/pidfd；supervisor 自己被杀后不能回收，必须由父 CLI/init 或更高层 subreaper 接管。macOS 没有 `PR_SET_CHILD_SUBREAPER`/pidfd，只能标 Partial 或 NotApplicable。
8. **commit intent 在 M1 没有外部参与者。**（doc-confirmed + inference）M1 的 CAS 是 digest 幂等、SQLite 事件/投影是同一事务、budget 是投影、artifact 是 manifest；没有 prepared 外部系统。commit intent 只能新增控制表与恢复裁决，不能把 CAS+SQLite 变成原子；按文中自己的失败条件，应先证明现有 CAS-first + MissingContent + doctor + tool receipt 覆盖不了的故障类，否则不进入 M1。
9. **saga 补偿是新的自动副作用，不是回滚。**（doc-external + inference）补偿可能失败、被外部观察、产生新副作用；shell 与 model 不可补偿，只有 `fs.write` 能用 before-image。Run 的 `FailedCompensated`/`FailedPartiallyCompensated`/`FailedUncompensated` 不在 M1 状态机，需要 ADR 与审批；M1 不做 residual 终态与自动补偿，全部归 M2 research。
10. **投影证书与 Merkle 透明日志不是 M1 的翻译验证小检查器。**（doc-external + inference）ProjectionCertificate 的 witness schema 未定义；checker 要实现完整投影语义，不是小检查器；Merkle 需要外部 witness 与 gossip，不能防日志隐瞒，且会击穿 25ms append。它们只进 M2/M3 research；M1 只保留 ReplayReceipt 的 `verifier_digest` 与 first divergence。
11. **编译期能力/效应/线性类型不能当跨进程强制。**（doc-external + inference）序列化后的 capability 是 bearer token，fd 在 lease 过期后仍可写，`mem::forget`、第二进程与 FFI 都能绕过。M1 只用 Capability/EffectClass 闭集做 PlanValidator 与审批路由，不声称 soundness；对象能力、namespace、cgroup、seccomp 是 M2 Verified sandbox 的前置研究。
12. **HCI、法律、机器人、生物与经济机制大多是 M2/M3 或 watch。**（doc-external + inference）AutonomyMode 四态、职责分离、审计抽样、custody/legal hold、STPA 负例、控制图、免疫记忆、预测市场都有价值，但需要多 principal、真实团队、primary standard、baseline 或重复博弈；单用户、10 条任务池与 M1 无 daemon 下强行落地只会制造治理剧场。法律结论多来自二手资料，只作证据纪律，不作合规承诺。

### 迁移矩阵

评分：影响、可行、证据 1 到 5；建议为 adopt now / adapt / research / watch / reject。证据等级按断言拆开：M0 代码才标 code-confirmed；M1 只标 doc-confirmed（draft）；外部机制标 doc-external；迁移本身一律 inference。

| # | 机制 | 来源领域 | ORSI 映射与既有对象 | 净变化 | 证据等级 | 建议 | 首个实验 |
|---|---|---|---|---|---|---|---|
| 1 | 进程树生命周期 | OS | ToolRuntime supervisor、AdapterClient、ToolReceipt；新增 SpawnSpec/ProcessIdentity | 替换 Drop 只 kill 直接 child 的规则；无新表 | M0 code-confirmed + doc-external + inference | adopt now（M1.3） | double fork+setsid 负例；2 秒全灭、0 僵尸；macOS 标 Partial |
| 2 | 证据化接管 | 失败检测/分布式 | lease 状态、RecoveryReport、attempt/interrupted；Alive/Suspect/Dead | 替换“过期即 interrupted”；状态字段，无新表 | doc-external + M1 doc-confirmed + inference | adapt（M1.5，ADR） | 100 kill -9、100 SIGSTOP 10s/60s/120s、100 墙钟跳；误接管=0 |
| 3 | Per-Step 后状态 digest | 游戏 lockstep | ReplayReceipt.first_divergence、state_digest；新增 log-only step_digest 事件 | 细分诊断，不新增投影表；排除自身与 state_digest | doc-external + M1 doc-confirmed + inference | adapt（M1.5） | 20 条 golden 各注入 1 mutation；首分歧 Step 100%、0 假阳性、开销<5% |
| 4 | 统一幂等视图 | 分布式/API | tool_calls、model_calls、dispatch/receipt 事件；派生 in_progress/committed/result_unknown | 用视图替代新表；删除 ad-hoc lookup | M1 doc-confirmed + doc-external + inference | adapt（M1.3） | 20 同 key 并发（M2）与 5 故障点；effect=1、Conflict 100%、reset-rebuild 一致 |
| 5 | Policy/envelope digest | 编译器/控制 | PlanV1、ToolInvocation、ModelRequest、dispatch 事件；TaskPolicy canonical digest | 替换隐式冻结策略；字段，无新表 | M1 doc-confirmed + doc-external + inference | adapt（M1.2/M1.3） | 12 策略漂移场景；12/12 typed denial、0 dispatch、正常 E2E digest 稳定 |
| 6 | 资源侧 fencing | 分布式锁 | supervisor group kill、外部 If-Match；Fence 进 ToolInvocation | 只对外部副作用/进程组 Enforced；workspace/CAS Advisory | doc-external + M1 doc-confirmed + inference | research（M2） | 双进程 harness；A 持 token1/B token2；stale write=0、false reject≤1% |
| 7 | Commit intent | 数据库事务 | CAS、事件、artifact、budget 的本地参与者；commit_intent 控制表 | 新表 + 恢复裁决；无外部参与者则重复现有语义 | M1 doc-confirmed + doc-external + inference | research/ADR（不进 M1） | 6 kill 点；若只覆盖 CAS+事件则停止 |
| 8 | 真 2PC | 分布式事务 | 无 | 需要 prepared 外部参与者；M1 没有 | doc-external + inference | reject | 无；检查参与者数>1 且非幂等才重开 |
| 9 | Raft/Paxos | 分布式共识 | 无 | 需要多副本；M1 单写者 | doc-external + inference | reject | 无；多写者/多主机再评估 |
| 10 | 集群 phi | 失败检测 | 本地 OS 证据已足够 | 需要集群心跳与网络模型；M1 没有 | doc-external + inference | reject | 无；M3 多主机再评估 |
| 11 | CRDT 事件日志/视图 | 分布式数据 | 非权威 M4 视图 | 事件源禁止合并；M1 无第二副本 | doc-external + inference | reject for M1；M4 research | 两台离线 host 合并 capability/ack/撤销；lease/budget 拒绝 CRDT |
| 12 | MVCC/ReadSnapshot | 数据库 | replay/export/doctor 只读逻辑切面 | M1 单读者；M2 多读者再评估 | doc-external + inference | research（M2） | 逻辑切面读一致性；不写引擎 |
| 13 | 投影证书 | 编译器 translation validation | ReplayReceipt.verifier_digest；ProjectionCertificateV1 | 新证书/witness/checker；未定义 | doc-external + inference | research（M2） | 定义 witness schema；5 字段篡改 5/5 拒绝；append 增幅<10% |
| 14 | Merkle 透明日志 | 法律/审计/分布式 | SignedTreeHead、inclusion/consistency proof、witness | 新日志/见证；M1 无 key custody | doc-external + inference | research（M3） | 3 witness+1 log；篡改/截断/equivocation 全拒绝；proof≤2KiB |
| 15 | 确定性仿真台 | 游戏/分布式仿真 | test-only orsi-sim；共享状态机与事件代码 | 测试架构，不是生产事实源 | doc-external + M1 doc-confirmed + inference | adapt test（M1.5/M2） | 10k seeds；不变量违反 0、固定 seed 100/100 重现；不作 eval 样本 |
| 16 | Saga pivot/residual | 分布式事务 | ToolDescriptor.saga_role、StepV1.on_failure、Run residual | 新字段/终态；自动补偿需审批 | doc-external + M1 doc-confirmed + inference | research（M2） | 三步 Plan + pivot；补偿一次、residual 完整；shell/model NonCompensable |
| 17 | 对象能力/effect row/线性类型 | 编译器/PL | PlanValidator Capability/EffectClass；API 卫生 | 编译期过滤，不是跨进程强制 | doc-external + inference | adapt（M1.4 仅校验） | 12 个非法 Plan 拒绝；不声称 soundness |
| 18 | namespace/cgroup/seccomp | OS | M2 Verified sandbox | M1 无 backend；macOS 不适用 | doc-external + inference | research（M2） | 12 类逃逸夹具；profile digest/backend/typed denial |
| 19 | LOA/AutonomyMode | HCI | M2 approval UX；HITL/HOTL/HOOTL/DraftOnly | 新增四态与 mode×approval 矩阵；M1 不引入 | doc-external + inference | research（M2） | 20 条任务、审批延迟/疲劳；HOOTL 仅 A0/A1，A3 deny |
| 20 | 职责分离/审计抽样 | 法律/会计 | M2/M3 team control、Claim、ForensicBundle | 需要多 principal/primary standard；单用户只 label | doc-external（secondary）+ inference | research/watch（M2/M3） | 团队 pilot；SoD label vs enforce；抽样给上偏差界 |
| 21 | Custody/legal hold | 法律/审计 | M3 ForensicBundle、GC root | 需要 primary standard/多角色；M1 不做 | doc-external（secondary）+ inference | research（M3） | 5 条 custody 路径；hold 期 0 删除；DSAR 冲突裁决 |
| 22 | STPA/FMEA/FTA 负例 | 机器人安全 | M1.7 测试设计、M2 incident | 危害清单/负例，不是安全证明 | doc-external + inference | adapt test（M1.7/M2） | 生成 UCA/最小割集；负例覆盖 100%；不报 PFD/SIL |
| 23 | ContextView/interest management | 游戏 | M1.x-R ContextManifest；omitted reason | 需要 relevance 函数与 ground truth；M1.4 不做 | doc-external + inference | research（M1.x-R/M2） | 约束保留率；omitted reason；30 条长任务 |
| 24 | 预算复式账/CUSUM/免疫/预测市场 | 会计/生物/经济 | M3 Cost Ledger/SecurityPosture/Experience | 需要 baseline、多主体或重复博弈 | doc-external（secondary）+ inference | watch/research（M2/M3） | 20-30 点 baseline；控制图 3/3 检出、误报≤2/100；单用户只 simulation |

**读表口径。** “净变化”必须同时写新增与删除/合并的旧规则；没有删除的项降 research。adopt/adapt 只保留能落在既有对象字段、状态或测试架构上的项；reject 不是“永远不做”，是“M1/M2 前提不存在”。跨领域类比本身一律 inference，不因来源领域成熟就标 code-confirmed。

### Top 5 真迁移

1. **进程树生命周期（M1.3，adopt now）。** M0 `AdapterClient` Drop 只 kill 直接 child，孙进程存活；supervisor 需要 `SpawnSpec`/`ProcessIdentity`/process group/waitpid；Linux 用 subreaper 收养，macOS 标 Partial。首个实验：double fork+setsid+忽略 SIGTERM+spawn sleep；超时后 2 秒内全部后代消失、0 僵尸；20 次循环；先跑当前 adapter 基线记录孙进程存活数。失败条件：setsid 脱离 pgid 且无 subreaper 收养；僵尸未回收；cancel p95>2s。
2. **证据化接管（M1.5，adapt + ADR）。** lease 状态 Alive/Suspect/Dead；到期只写 suspected；接管需 OS 证据或 revoke；Suspect 必须有 Alive/Dead/revoke 出口。首个实验：100 kill -9、100 SIGSTOP 10s/60s/120s、100 墙钟跳 ±5 分钟；pause<TTL 误接管=0、kill -9 在 2×TTL 内检出=100%、时钟跳变误接管=0。失败条件：Suspect 被用于删除 workspace 或复用 attempt_id；永久 STOP 无法人工 revoke。
3. **Per-Step 后状态 digest（M1.5，adapt）。** log-only、post-state、排除自身与 state_digest；覆盖 PROJECTED_TABLES 全量并绑定 PROJECTOR_VERSION；ReplayReceipt 增 step_id、expected/actual；首个不等后二分事件。首个实验：20 条 golden 各注入 1 mutation（tool bytes、model token、context、approval 各 5）；首分歧 Step 100%、0 假阳性、开销<5%、二分≤线性 1/10。失败条件：digest 含 ref_count/orphan 等派生字段；PROJECTOR_VERSION 未绑定；开销>10%。
4. **统一幂等视图（M1.3，adapt）。** 不建新表；从 `tool/call_dispatched`、`tool/call_finished`、`model/attempt_started`、receipt 事件派生 in_progress/committed/result_unknown；保留窗口与 reset-rebuild 测试；并发同 key 实验移 M2。首个实验：5 个故障点（dispatch 前、调用前、外部提交后 receipt 前、receipt 后事件前、事件后）；effect=1、其余原 receipt 或 InProgress、不同 digest Conflict 100%、0 自动重试。失败条件：视图无法从事件重建；RUNTIME_TABLES reset 后历史丢失；同 key 不同 digest 成功。
5. **Policy/envelope digest（M1.2/M1.3，adapt）。** Policy digest 输入为 TaskPolicy、IsolationProfile、allowed_capabilities、budget 的 canonical JSON；写进 PlanV1、ToolInvocation、ModelRequest、dispatch 事件；不匹配 `PolicyDrift`/`EnvelopeViolation`；不声称安全证明。首个实验：12 场景（批准后改 policy、stale grant、plan revision 不匹配、model/tool descriptor 漂移、host 回显不匹配各 2 到 3 个）；12/12 typed denial、0 dispatch；正常 E2E 三次 digest 相同。失败条件：canonicalization 不稳定；策略变化不产生新 Plan revision/Attempt；host 不回显却声称 enforce。

### M1/M2/M3 影响

**M1 只做五个接口级细化，不做新表、不做新范围：**

| 项 | 既有对象/字段 | 新增字段或状态 | 新表 | ADR | 是否扩 M1 范围 |
|---|---|---|---|---|---|
| 进程树生命周期 | ToolRuntime、AdapterClient、ToolReceipt | SpawnSpec、ProcessIdentity | 无 | 需要 | 否，M1.3 已计划 supervisor |
| 证据化接管 | lease、RecoveryReport、attempt/interrupted | Alive/Suspect/Dead、FailureEvidence | 无 | 需要，替换过期即 interrupted | 否，M1.5 recovery 语义细化 |
| Per-Step digest | state_digest、ReplayReceipt | log-only step_digest、step expected/actual | 无 | 需要 | 否，M1.5 诊断细化 |
| 幂等视图 | tool_calls、model_calls、dispatch/receipt 事件 | 派生 in_progress/committed/result_unknown | 无 | 需要 | 否，M1.3 现有幂等规则收敛 |
| Policy digest | PlanV1、ToolInvocation、ModelRequest | policy_digest | 无 | 需要 | 否，M1.2/M1.3 字段 |

- M1.0：不写 Runtime 持久代码；只冻结 schema/接口决策，预留上述字段与 ADR；不实现 commit_intent、IdempotencyRecord、ProjectionCertificate。
- M1.1：PlanV1/Attempt/lease 基础；lease 状态在 M1.1 只定义枚举，恢复语义在 M1.5 落地；policy_digest 字段随 PlanV1。
- M1.2：ModelRequest 加 policy_digest；ModelGateway 在 dispatch 事件写 digest。
- M1.3：ToolReceipt 加 ProcessIdentity；supervisor 进程组/subreaper/waitpid；幂等视图；policy_digest 写入。资源侧 fencing（Fence/max_fence_seen）归 M2 research，M1 不新增字段、不声称 Enforced。
- M1.4：Capability/EffectClass 闭集只做 PlanValidator 与审批路由；不引入 effect row soundness。
- M1.5：lease Alive/Suspect/Dead、FailureEvidence、step_digest、ReplayReceipt step 定位；不改 WorkspaceSnapshot；不做 saga 补偿与 residual 终态，全部归 M2 research。
- M1.7：STPA/FMEA 生成负例；不做安全证明。

**M2 增量：** ApprovalGrant、AutonomyMode 四态与审批批处理、投影证书、Verified sandbox、saga 补偿、ContextView/interest management、budget journal、Host Adapter AuthorityMode/native cursor、团队 SoD label/enforce、确定性仿真台用于 planted effect。M2 仍不做 Merkle、legal hold、CRDT、进程快照。

**M3 与研究轨：** TransparencyLog/SignedTreeHead/witness、custody/legal hold、独立鉴证/审计抽样、M4 非权威 CRDT 视图与 baseline+delta、process checkpoint、预测市场/公地/免疫记忆。M3 才有多主体与真实团队前提；CRDT 视图明确不是 M1/M2/M3 的主线。

**Never/Reject：** 真 2PC、Raft/Paxos、集群 phi、CRDT 事件日志/lease/budget、MVCC 引擎、Merkle 进 append 主路径、rollback netcode/WorkspaceSnapshot、把 capability/线性类型当跨进程强制、把 namespace/cgroup/seccomp 当完整沙箱、单用户 SoD/四眼/预测市场。

### 假迁移与反模式

- 把单事件日志写者、多 adapter/tool 进程、单活跃 Step 的内核当分布式系统，整包搬 2PC/共识/CRDT/MVCC；检查谓词：是否存在“多个非幂等外部参与者”或“多个写入副本”；没有就拒绝。
- 把 lease 过期当死亡证明；检查谓词：SIGSTOP 超过 TTL、进程仍存活时是否误接管；误接管不为 0 就拒绝。
- 把 fencing token 当 exactly-once；检查谓词：旧 holder 在接管后是否还能写；能写就只标 Advisory。
- 把 Kernel `assert_fence` 当副作用 fence；检查谓词：ToolInvocation 与 supervisor 是否在同一原子步骤比较 token；没有就只护日志。
- 把 `kill(-pgid)` 当唯一杀树手段；检查谓词：double fork+setsid 后是否仍存活；存活就需要 subreaper/pidfd/cgroup。
- 把 supervisor 自己当 subreaper 又在 supervisor 被杀后要求它回收；检查谓词：supervisor 死亡后谁 waitpid；答案必须是父 CLI/init 或上级 subreaper。
- 把 commit intent 加进 M1 而不证明外部参与者；检查谓词：参与者是否只有 digest 幂等 CAS+SQLite 事务；是则拒绝，降 research。
- 把 idempotency 新表放 RUNTIME_TABLES；检查谓词：reset/rebuild 后 in_progress/committed 是否能重建；不能就拒绝新表，改派生视图。
- 把 Step digest 写进 state_digest；检查谓词：digest 是否覆盖自身；是则拒绝，log-only。
- 把投影证书当 translation validation 小检查器；检查谓词：checker 是否需要完整投影语义；是则不是小检查器，降 research。
- 把 Merkle inclusion 当完整审计；检查谓词：日志能否隐瞒事件或 split view；能则需要 witness/gossip，M1 不做。
- 把 saga 补偿当回滚；检查谓词：补偿是否产生新副作用/需要审批；是则不是回滚，M1 不做自动补偿，M2 才评估 fs.write before-image。
- 把对象能力/线性类型/effect row 当跨进程强制；检查谓词：序列化后是否只是 bearer token；是则只做 PlanValidator。
- 把 namespace/cgroup/seccomp 当完整沙箱；检查谓词：共享内核、路径过滤、USER_NOTIF 死锁；是则只做 M2 Verified sandbox 研究。
- 把可靠性分数、强制检查、第四套 LOA 塞进 schema；检查谓词：n<30 或与 L0-L3/A0-A3 重复；是则拒绝。
- 对哈希链抽样；检查谓词：断点是否破坏后续全部哈希；是则必须连续全量或 checkpoint。
- 把 deterministic simulation 当生产证明或 seed 当 eval 样本；检查谓词：sim 是否复制生产状态机、是否含 WAL/fsync；不是则只做 test harness。
- 为每个迁移加一张表却不删旧规则；检查谓词：净新增表/状态是否减少故障类；没有就降 research。
- 把补偿日志、market 聚合、custody 记录、reliability 分数当第二事实源；检查谓词：是否可从事件/CAS 重建；不能就拒绝。

### 开放问题

- 资源侧 fencing 是否只覆盖 supervisor/group kill 与外部 If-Match，workspace/CAS 是否只标 Advisory；需要 ADR 与 scope-change note。
- Tool supervisor 是独立二进制、同 binary 子命令，还是提前引入 daemon；其 digest 与 result.json 可信度由谁验证。
- M1 是否将 subreaper 放在 per-task supervisor，还是等 M2 daemon；macOS 无 `PR_SET_CHILD_SUBREAPER` 时如何验收 Partial。
- 幂等视图的保留窗口多长；command/tool/model/handoff 是否共用；跨 scope 同 key 冲突如何处理。
- commit_intent 何时重开：需要 M1.3/M1.5 的外部非幂等参与者；参与者清单与 pending 裁决表是什么。
- result_unknown 的收敛协议：谁查询外部状态、超时多久、什么证据可转 committed/failed、补偿与 reconcile 边界。
- per-Step digest 覆盖 PROJECTED_TABLES 全量还是声明子集；PROJECTOR_VERSION 与 canonicalizer 版本如何绑定；RUNTIME_TABLES 是否完全排除。
- 证据化接管的 Suspect 阈值；waitpid/flock/pidfd/kill0/heartbeat/output progress 哪些组合足够；clock jump 检测边界。
- ProjectionCertificate 的 witness schema、证书体积、生成开销与 checker mutation test；何时从 ReplayReceipt optional 转 mandatory。
- ReadSnapshot 只用于 replay/export/doctor，还是 M2 多读者复用；跨 CAS/workspace 的引用闭包如何定义。
- Budget journal 何时从 M1 unaccounted 升级为复式账；Cost Ledger/PriceBook 的 completeness control 由谁负责。
- Saga_role 的 M1 工具分类；fs.write before-image 粒度、shell residual、model call 是否 NonCompensable。
- Policy digest 的 canonical 输入清单；策略变化不产生新 Plan revision/Attempt 时如何拒绝。
- AutonomyMode 四态的 mode×approval 矩阵；HOOTL 是否只允许 A0/A1；A3 是否永远 deny。
- SoD 在单人本地只能 label；团队 enforce 的最小身份是什么（OS 用户、设备 key、CI）；Agent/Model 永不作 approver 是否足够。
- 透明日志叶子如何隐私化；salted hash、私有 witness、key custody 与轮换撤销的取舍。
- custody/legal hold 与 DSAR/删除权冲突时谁裁决；hold 只能阻止 GC，不能复活已删字节。
- 非权威 CRDT 视图是否真需要；M4 多宿主之前是否有两个副本要合并。
- 预测市场/公地/免疫记忆是否必须等真实 3 到 5 人团队；模拟结果能否作为产品证据。
- 单用户 Claim 的 attestation 只能是 SELF_ATTESTED；团队 Gate 如何避免 sybil。

### 证据缺口

- not-found：`orsi-runtime`、`orsi-tool-supervisor`、`orsi-verify` 不存在；`packages` 下只有 `orsi-core`、`orsi-cli`、`orsi-adapter-fixture`。
- not-found：2026-11-05 已用 `~/.cargo/bin/cargo test --workspace --offline` 复跑 161 项通过；p95/RSS/恢复时间阈值未执行；M0 行为来自静态阅读加测试复跑。
- not-found：没有 FailPoint、kill -9 harness、40 次崩溃矩阵、迁移 4 kill 点与确定性仿真台。
- not-found：没有 v1 golden 事件日志、expected.json 与 v2 golden 哈希向量。
- not-found：没有 schema v2 迁移演练、备份恢复演练与旧二进制并发写测试。
- not-found：没有真实 model provider、API key、usage 语义样本或真实 cassette。
- not-found：没有真实 Claude Code/Codex host adapter、native cursor、approval bridge 与字段填充报告。
- not-found：没有 write.lock 实现与单写者锁验证；M1 风险清单自述单写者锁未在 M0 落地。
- not-found：没有 CommitIntent、IdempotencyLedger、FailureDetector、StepStateDigest、ProjectionCertificate 的表、事件或实现。
- not-found：没有 ToolInvocation fence、max_fence_seen、supervisor 条件写或外部 API 条件写证据。
- not-found：没有补偿工具目录；M1 只有 fs.read/fs.write/fs.search/shell.exec，只有 fs.write 能用 before-image。
- not-found：没有性能基线；25ms append、512MiB RSS、10k verify≤2s、恢复≤5s 都是设计目标。
- not-found：没有 HCI 用户研究、审批日志、审批疲劳、takeover 延迟与 LOA 编码 kappa 数据。
- not-found：没有团队多 principal、真实 key、SoD 误拒率与 attestation 独立性数据。
- not-found：没有法律/隐私评审、管辖法域与 primary standard；法律结论多来自二手资料。
- not-found：没有透明日志、witness、key custody、leaf privacy 与离线审计买方证据。
- not-found：没有 CRDT 多宿主、tombstone GC、causal context 压缩与 baseline+delta 数据。
- not-found：本机是 macOS，无 Linux namespace、cgroup v2、seccomp、CRIU 与 bwrap 实测。
- not-found：外部领域参考表只覆盖关键机制；CUSUM、预测市场、IBNR、免疫记忆、公地治理等只引 secondary，未逐条核对 primary source 与管辖法域。
- not-found：git status 显示 `packages/` 与 `Cargo.toml` 未跟踪，没有 baseline commit/tag。

## 证据与出处

| 断言 | 主要来源 | 证据等级 |
|---|---|---|
| M0 AdapterClient Drop 只 kill 直接 child；stderr inherit；spawn 无 env_clear | ORSI `packages/orsi-core/src/adapter.rs:143-156,335-345` | code-confirmed |
| M1 的 lease/fence/Step digest/幂等/policy digest 是草案字段，不是实现 | [M1 Runtime 实施规格](../plans/2026-11-03-m1-runtime-implementation.md):164-222,269-303 | doc-confirmed（draft） |
| 2PC presumed abort | https://en.wikipedia.org/wiki/Two-phase_commit_protocol（2026-11-03） | doc-external（secondary） |
| Fencing token 与分布式锁 | https://martin.kleppmann.com/2016/02/08/how-to-do-distributed-locking.html（2026-11-03） | doc-external |
| Linux subreaper、pidfd、process group | https://man7.org/linux/man-pages/man2/prctl.2.html、https://man7.org/linux/man-pages/man2/pidfd_open.2.html、https://man7.org/linux/man-pages/man2/setpgid.2.html（2026-11-03） | doc-external |
| Raft | https://raft.github.io/raft.pdf（2026-11-03） | doc-external |
| CRDT | https://hal.inria.fr/inria-00555588（2026-11-03） | doc-external |
| Lockstep/rollback | https://en.wikipedia.org/wiki/Lockstep_protocol、https://github.com/pond3r/ggpo（2026-11-03） | doc-external（secondary） |
| Translation validation | https://people.eecs.berkeley.edu/~necula/Papers/tv-pldi00.pdf（2026-11-03） | doc-external |
| Effect systems / linear types | https://en.wikipedia.org/wiki/Effect_system、https://en.wikipedia.org/wiki/Substructural_type_system（2026-11-03） | doc-external（secondary） |
| STPA/STAMP | https://psas.scripts.mit.edu/home/（2026-11-03） | doc-external |
| Levels of automation | https://doi.org/10.1518/001872000779656534（Parasuraman, Sheridan, Wickens 2000，2026-11-03） | doc-external |
| FRE 901 / FRCP 37(e) | https://www.law.cornell.edu/rules/fre/rule_901、https://www.law.cornell.edu/rules/frcp/rule_37（2026-11-03） | doc-external（secondary，仅证据纪律） |
| RFC 6962 Certificate Transparency | https://datatracker.ietf.org/doc/html/rfc6962（2026-11-03） | doc-external |
| Saga | https://www.cs.cornell.edu/andru/cs711/2002fa/reading/sagas.pdf（2026-11-03） | doc-external |
| CUSUM、预测市场、IBNR、免疫记忆、公地治理（仅 watch/research，不支撑本文结论） | https://en.wikipedia.org/wiki/CUSUM、https://en.wikipedia.org/wiki/Prediction_market、https://en.wikipedia.org/wiki/Incurred_but_not_reported、https://en.wikipedia.org/wiki/Immunological_memory、https://en.wikipedia.org/wiki/Public_good_%28economics%29（2026-11-03） | doc-external（secondary） |
| M0 state_digest 只覆盖四表、未知事件静默 | ORSI `packages/orsi-core/src/projection.rs:16-218,251-271` | code-confirmed |
| M0 append 单事务、全链/投影校验 | ORSI `packages/orsi-core/src/store.rs:217-318,645-709` | code-confirmed |
| M0 forged_replay 重算 hash 后可 verifiable、语义 replay 拒绝 | ORSI `packages/orsi-core/tests/forged_replay.rs:104-144` | test-confirmed |
| M1 非目标：Verified sandbox、WorkspaceSnapshot、daemon、签名 checkpoint | [M1 Runtime 实施规格](../plans/2026-11-03-m1-runtime-implementation.md):16,30-44 | doc-confirmed（draft） |
| 机会地图：M1 不跳过、四本账、不卖 RSI | [机会地图](2026-11-03-orsi-opportunity-map.md):38,42,50-51,73-78,96-98,129,143 | ORSI 文档 |

**引用口径。** 外部机制的详细规范以 primary source 为准；本文只借结构，不复刻协议。法律、审计、保险与医疗类资料多为 secondary，只作证据纪律，不作合规、可采性或安全证明。跨领域迁移本身一律 inference，不能因为来源领域成熟就把 ORSI 的实现标成 code-confirmed。

## 适用边界

- 本文基于 ORSI 源码与 M1 草案、八个领域的公开资料与现有研究的静态阅读；未运行克隆仓库代码、未安装依赖、未做进程树、fence、接管、证书、CRDT 或透明日志实验。
- 161 项测试已于 2026-11-05 复跑通过；M1 尚未实现；所有 M1 接口、字段与阈值都是草案，不是已落地能力。
- 外部领域结论只用于结构迁移；法律/审计/保险/医疗资料多为 secondary，不作合规承诺；STPA/FMEA 只作负例生成，不作安全证明。
- 结论适用于本地优先、单事件日志写者、多 adapter/tool 进程、单活跃 Step 的 ORSI M1；多写者、多副本、多主机、daemon、Verified sandbox、WorkspaceSnapshot 的前提不存在，相关机制只进 M2/M3 research 或 reject。
- 文中 ProcessIdentity、Alive/Suspect/Dead、step_digest、policy_digest、IdempotencyView、ProjectionCertificate、MerkleTransparencyLog、AutonomyMode、SagaRole 等均为候选；v1 仍是 draft，任何进入 M1 的字段必须写 ADR/note 并更新实施规格。
- 参考项目与第三方资料的许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。