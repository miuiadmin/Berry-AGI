# ORSI M2 外部宿主与评测实施规格：Host Adapter 0.2、10 条池与可校验报告

Type: plan
Status: draft
Updated: 2026-11-04

一句话说明：把 M1 的单 Agent runtime 接到一个真实外部宿主，并交付一套可复算、可证伪、不自我加冕的评测仪器；本文只覆盖 M2a 的协议、对象、任务池、报告与负例，强制执行能力单列为 M2x，不计入 M2 退出。

## 0. 决策摘要

- M2 只做三件事：接宿主观测、冻结评测仪器、跑可证伪负例。它不证明能力提升，不做完整 RSI，不做多智能体，不做跨宿主分发。
- M2 只等于 M2a。原 M2b 的 Grant 消费、四 PEP typed denial、SecretBroker 的 broker_egress、Verified sandbox、network 与 sealed 强制拆为 M2x，后置且不计入 M2 退出；M2x 需要单独的 scope-change note 与架构 v1 §14 更新。
- M2 占 `db_schema v3`、`projection v3`、`state_digest v3`；M3 规格同批改为 v4，M3 只做 v3 到 v4。ADR-M2-1 为 blocking，裁决人为项目 Owner（黄麟富），裁决日期 2026-11-04，M2.0 以 ADR-M2-1 正式签署；M1 的 v1 与 v2 哈希域不变。
- 评测结论拆成两个正交字段：`direction` 承载 P1 三值 `directionally_consistent | no_clear_direction | inconclusive`，`decision` 承载候选判定 `accept | reject | needs_more_evidence`。两者有明确合法组合与 Gate 映射，不再共用一套三值词表。
- 10 条池固定为 train 3、gate 5、sealed 2。M2 主比较只跑 gate 5：baseline 3 次 15 runs，B0 与 B1 各 K 次共 20 或 30 runs，主比较合计 35 或 45 runs；sealed 2 条每条每臂 1 次共 6 个 anchor runs，不计入主比较；train 3 条在 M2 不跑。有效配对 n 等于 5，不写 50 或 60，不写 34pp。
- 规范化统一为 `ORSI-CANON-1`，不是 RFC 8785 JCS：不做 Unicode NFC，不使用 ECMAScript 数字序列化，只接受安全整数，指标浮点写成十进制字符串。`contract_id`、`report_id`、`report_sha256`、`action_digest`、`capability` digest 与 `manifest_digest` 全部绑定同一套向量。
- judge 在 M2 只做 advisory，不能影响 task verdict、candidate verdict 或 Gate；`judge_validity` 固定为 `UNVERIFIED`，judge-human gold set 与 FAR/FRR/kappa 是 M2x/P2 门。
- sealed 在 M2 只能到 `convention`：allowlist、access record、路径不可见与 nonce 检查可做，mount namespace 与独立 key store 的 `verified` 归 M2x。convention 的 sealed 只作泄漏锚点，不计入任何效应估计。
- live provider 是条件门 G-M9-C。M2a 支持 SecretRef 加 0600 文件或 fd lease，不支持 ambient env；无 key 时 G-M9 记 `blocked`，退出标签为 `M2-instrument`，不得声称 live provider 或 live 证据。
- 不做 daemon。审批只支持 CLI 同步 ask、never 与 preauthorized grant；headless ask 无 answerer 返回 `ApprovalUnavailable` 并退 4。`orsi serve` 与 out-of-band answerer 归 M2x/M4，并需要 owner。
- 当前零 live 证据：未运行任何宿主 CLI、未安装、未 canary、未跑 10 条池、未接 live provider。Claude 证据来自 `999.0.0-restored`，不是官方 2.1.311；本机没有 bwrap，Verified sandbox 与 sealed mount 强制在本机不成立。
- M2 的退出不是单一布尔值，而是三级标签：`M2-protocol`（协议与对象）、`M2-instrument`（任务池与可校验报告）、`M2-full`（加 live provider）。任何一级缺门都只能停在该级，不得借 10 条基线可重复替代对象冻结、canary、未知事件 fail-closed 与报告可校验。

## 1. 范围、里程碑与裁决

### 1.1 M2a 与 M2x

| 桶 | 内容 | 退出 |
|---|---|---|
| M2a 协议与仪器 | Host Adapter 0.2、typed capability、TraceEvent 归一、tool pairing、Approval/Policy/Secret/Isolation 对象 schema 与 Grant 签发、评测十类对象、10 条池、EvalReport、InstallLedger 最小集、正负 canary、报告负例 | G-M0 到 G-M7（含 G-M5a 到 G-M5d）、G-M9-C、G-M10 的合取；按条件得到 `M2-protocol`、`M2-instrument` 或 `M2-full` |
| M2x 强制执行与校准 | Grant 消费、四 PEP typed denial、SecretBroker 的 broker_egress、Verified sandbox、network 与 sealed mount/store 强制、judge gold set、daemon/answerer | 单独 spec 与 gate；至少一个 Verified backend；其余平台显式 `unsupported`；不计入 M2 退出 |

- M2x 不是 M2 的子阶段，不在 90 天承诺内。启动 M2x 必须先写 scope-change note，更新 [架构 v1](2026-11-01-orsi-architecture-v1.md) §14 与 [M3 规格](2026-11-04-m3-rsi-loop-implementation.md) 的依赖矩阵，并指定 owner。
- M3a 只依赖 M2 的对象 schema 与 EvalReport 接口，可在 `M2-protocol` 后开始；M3b 依赖 `M2-full` 加 M2x，未完成时只能停在 probation。
- M2 只 observe 宿主内部工具执行、宿主自身 sandbox 与 policy、GUI 或其他客户端对宿主配置的外部写入、模型 provider 真实 usage 与 cost、跨宿主缓存与残留。任何“无 Grant 不执行副作用”的声明只覆盖 Adapter 介导的 effect；host-native effect 只能写 `observe_only` 或要求宿主策略证据。

### 1.2 非目标

- 不做 FailureCase、Diagnosis、Attribution、Proposal、AssetRevision、Experience、EffectClaim、Incident、TransferReport、多智能体拓扑、跨宿主分发、签名 key custody。
- 不做 M2x 的强制执行能力；M2 只冻结 schema、做纯函数校验与可证伪负例，不声称已强制。
- 不做 daemon、HTTP/SSE、`orsi serve`、out-of-band answerer、团队 PrincipalDirectory/quorum/SoD。
- 不做 Verified sandbox、sealed mount namespace、network netns/proxy 强制、broker_egress；这些归 M2x。
- 不做 judge-human gold set、FAR/FRR/kappa、cross-judge 一致率；M2 只做 advisory judge 的 fail-closed 与 health。
- 不做跨宿主 upgrade/rollback/revoke、InstallLedger 全量分发、Bundle 签名与撤销；M2 只做单宿主 apply 失败回滚、install.recover 与 uninstall。
- 不做 20 到 30 条候选池的正式分层统计；pilot 只用于难度分带与 flaky 剔除。
- 不做成本账本与 PriceBook；USD 只记 `accounted | unaccounted`，`unaccounted` 不写 0。

### 1.3 进入条件

M2 启动条件是 M1 exit 的 G0 到 G8 全过，不是 M1 类型声明。M2 可假设 M1 的 Event v2、PlanV1/StepV1、Attempt 与 AttemptLease、Context、Model、Tool、Workspace/Artifact、Replay、Budget 合同，但不得假设 ApprovalGrant、Verified sandbox、daemon、eval 对象或 live provider 已存在。

M1.x-H 的 Claude Code observe-only spike 与 M2 并行，但不替代 M2；M1.x-H 的 10 条真实会话字段填充与 canary 只能作 M2 的输入证据，不能在 M2 adapter 上复用为退出证据。

### 1.4 M2.0 到 M2.5

| 里程碑 | 周期 | 内容 | 退出 |
|---|---|---|---|
| M2.0 词表、ADR、schema v3、传输修复 | 2 周 | 冻结对象表、事件族、`state_digest_v3`；M0 四处传输修复；ADR 清单与 blocking 签署 | v2 到 v3 迁移 dry-run 通过；fresh 与 upgraded fingerprint 相等；response 与 notification 解复用；describe 为子集；shutdown 读响应；`env_clear` 与 stderr 有界 |
| M2.1 协商与 typed capability | 2 周 | Descriptor、CapabilityEntry、NegotiationRecord、detect 与 health、C0 与 C1 | fixture 只过 C0/C1；真实宿主 L1 正 canary；declared/observed/verified 三层分离；all-gap adapter 负例被拒 |
| M2.2 事件归一与 tool pairing | 3 周 | `event.batch` 或 `events.fetch`、TraceEvent、dedup、native_seq、golden fixture、pairing 投影、FillRate | raw 加 normalized golden 20 份 digest 一致；10 条真实会话 FillRate 总 ≥80%、每族 ≥60%；tool family paired ≥90%；adapter kill -9 后链无污染 |
| M2.3 评测对象冻结与 EvalReport | 3 周 | TaskCard、EvalContract、PAP、VerifierSpec、JudgeSpec、Split、Exposure、Sealed、EvalReport、ORSI-CANON-1 向量 | contract_id/report_id/report_sha256 可重算；PAP amended/superseded 可执行；未知事件拒绝；两套结论词表的 9 种组合 golden 通过；17 条负例全执行 |
| M2.4 10 条池与 sealed allowlist | 3 周 | 20 到 30 条候选 pilot、10 条 3/5/2、oracle/nop、baseline 3 次、SealedAllowlist/SealedAccessRecord、G-M6a/b/c | 10 条全部准入；baseline 可重复或 flip 披露；sealed 路径不可见；越权写 security event 加 UNSCORED |
| M2.5 InstallLedger、canary、crash、exit | 2 周 | InstallBundle/InstallLedger、apply 顺序、uninstall、正负 canary、kill -9、event.gap、result_unknown、approval.cancelled | 正 canary 通过；卸载后负 canary 不复述；配置哈希回基线；ORSI-owned whole 文件零残留；M2 exit review |

- M2.6 不再存在。原 M2.6 的强制执行与 live provider 安全负例移到 M2x；M2 的 live provider 只保留 G-M9-C 条件门。
- M2.0 到 M2.5 是候选排期，不是已批准承诺；M2.0 的 exit review 与 blocking ADR 签署通过后，才锁定后续周次与人员。
- 90 天按 2 到 3 名 Rust 工程师加 1 名 TypeScript 适配器工程师：第 1 到 2 周 M2.0；第 3 到 4 周 M2.1；第 5 到 7 周 M2.2；第 8 到 10 周 M2.3；第 11 到 13 周 M2.4 与 M2.5 并行收口；第 13 周 M2 exit review。M2x 不在 90 天承诺内。
- 1 到 2 人时只保留 M2.0 到 M2.3，M2.4 与 M2.5 后移，M2x 明确延期；不得用 fixture 冒充真实宿主或 live provider。

### 1.5 Owner、预算与 ADR 门

- Owner：黄麟富（项目 Owner），对 M2 范围、schema v3、live provider 预算与 exit 标签负责。
- Tech lead：黄麟富（暂兼，M2.0 前可指定他人）；Security reviewer：黄麟富（暂兼，M2x 启动前补独立评审）；Exit reviewer：黄麟富 加一名外部评审（M2.0 前指定）。
- 预算：90 天按 2 到 3 名 Rust 加 1 名 TS；live provider pilot 建议上限 300 USD，由 Owner 在 M2.0 书面确认；未确认前 G-M9 不得开跑。每 run 与总预算上限写入 EvalContract 的预算组。
- ADR-M2-1 到 ADR-M2-12 分 blocking 与 non-blocking。blocking 未签署不得过对应里程碑：
  - M2.0 前 blocking：ADR-M2-1（schema v3 与 M3 v4）、ADR-M2-2（信封保持 v2）、ADR-M2-4（batch/fetch）、ADR-M2-6（capability 词表）、ADR-M2-7（Grant M2 边界）、ADR-M2-9（sandbox 平台矩阵）、ADR-M2-10（InstallLedger 回滚范围）、ADR-M2-11（sealed 最小集）、ADR-M2-12（direction/decision 与 Gate 映射）。
  - M2.2 前 blocking：ADR-M2-3（归一责任）、ADR-M2-5（无原生 id 流的 cursor）。
  - Non-blocking：ADR-M2-8（四 PEP 与八 PEP 的分期，归 M2x）。
- Kill criteria：K1 迁移任一 kill 点不可恢复或 fingerprint 不等，停止 M2；K2 response 与 notification 无法解复用且 `events.fetch` 不可用，事件流不启动；K3 真实宿主 L1 正 canary 不通过，`M2-protocol` 不退出；K4 oracle 或 nop 不达标且无法替换，G-M6a 不退出；K5 tool family paired 低于 90% 或 gap 不可披露，M2.2 不退出；K6 卸载后负 canary 仍复述且无法区分 ORSI-owned 与宿主缓存，M2.5 不退出；K7 contract_id/report_id/report_sha256 无法独立重算，M2.3 不退出；K8 任何负例出现 secret 落盘、sealed 泄漏或 Grant 伪造成功，M2 不退出并关闭对应能力；K9 all-gap adapter 按字面通过，K5 判失败；K10 judge 影响 task verdict、candidate verdict 或 Gate，M2.3 不退出，judge 只能 advisory。

## 2. 版本、迁移与 canonicalization 裁决

### 2.1 版本矩阵

| 层 | M0 | M1 | M2 | M3 |
|---|---|---|---|---|
| db_schema | 1 | 2 | 3 | 4 |
| envelope | 1 | 2 | 2 | 2 |
| payload_version | 1 | 1，按 family 登记 | 按 family 登记 | 按 family 登记 |
| projection | 1 | 2 | 3 | 4 |
| state_digest | v1 | v2 | v3 | v4 |
| storage_format | 1 | 1 | 1 | 1 |

- 裁决一：M2 占 `db_schema v3`，M3 规格改为 `v4`；M2 执行 v2 到 v3，M3 只执行 v3 到 v4，不允许两边都叫 v3。该裁决同时记录在 [M2 基础裁决笔记](../notes/proposed/architecture/2026-11-04-m2-foundation-decisions.md)。
- 裁决二：Event 信封保持 v2；`eval_id`、`contract_id`、`approval_id`、`install_ledger_id` 放 payload refs，由 projection 建索引；不把 `eval_id` 与 `contract_id` 提升到信封，避免让 M1 的 v1 golden 与 v2 双哈希域失效。
- 裁决三：若未来必须升 envelope v3，单独 ADR，保留 v1 与 v2 两套哈希域与 golden，不得静默改域。

### 2.2 v2 到 v3 迁移

M2.0 执行 `db_schema v2` 到 `v3`：新增 M2 投影表、registry 条目、migration ledger 与 journal；forward-only，迁移前 `VACUUM INTO` 备份与 `quick_check`，单事务 DDL 与 backfill，4 个 kill 点可恢复，fresh 与 upgraded fingerprint 相等。

- 旧二进制读 v3 返回 `SchemaTooNew`；v2 二进制写 v3 库必须 stop-the-world，迁移后 `maintenance_epoch` 自增并校验。
- 迁移只做 additive DDL 与 projection 重建，不改旧事件字节；M1 的 v1 golden 与 v2 双哈希域不得因 M2 改变。
- 不提供 down migration；失败只走 `migrate --restore` 备份恢复，并输出数据丢失窗口告警。
- G-M0 必须包含三组测试：fresh v3 建库、v2 升级到 v3、fresh 与 upgraded 的 projection fingerprint 与 `state_digest_v3` 相等；任一组失败即 K1。

### 2.3 ORSI-CANON-1

M2 冻结 `ORSI-CANON-1`，作为 `contract_id`、`report_id`、`report_sha256`、`action_digest`、`capability` digest、`manifest_digest` 与 `tree` digest 的唯一规范化。M0 的 `canonical_json` 是它的种子；M2 补跨语言向量与域分隔，不回改 M0 事件哈希域。

- 编码：UTF-8，无 BOM，不做 Unicode 归一化（不做 NFC、NFD、NFKC、NFKD）。字符串按原字节解码后的码点保留，禁止隐式替换。
- 字符串转义：只转义 `"`、`\` 与 U+0000 到 U+001F；短转义用 `\b`、`\f`、`\n`、`\r`、`\t`，其余控制字符用 `\u00XX`；非 ASCII 字符按 UTF-8 原样输出，不转成 `\u`，不转义 `/`。
- 对象键：按 Unicode 码点升序排序；Rust 用字节序即码点序，TypeScript 必须用码点比较器，禁止用 UTF-16 code unit 默认排序。重复键拒绝。
- 数字：只接受安全整数，范围 `[-(2^53-1), 2^53-1]`；十进制无前导零、无加号，`-0` 归一为 `0`；非整数、NaN、Infinity、`1e309` 一律拒绝。指标、概率、成本等非整数一律写成 payload 内的十进制字符串，例如 `"0.35"`，不进入数字分支。
- 数组：保持顺序；对象：不保留插入顺序；null、true、false 用字面量。
- 域分隔：`orsi.<type>.<version>\n` 前缀，例如 `orsi.eval.contract.v1\n`、`orsi.eval.report.v1\n`、`orsi.action.v1\n`、`orsi.capability.v1\n`、`orsi.manifest.v1\n`。事件链继续用 M0 的 `orsi.event.v1`，不改。
- 向量：Rust 与 TS 必须跑同一组至少 12 条向量，覆盖键序、Unicode 无归一化、控制字符转义、负数、零、安全整数边界、非整数拒绝、指标字符串、空对象、空数组、嵌套对象与域分隔。任一侧不一致即 G-M5 失败。
- 独立重算：Verifier 只读事件区间与 CAS 字节，用 ORSI-CANON-1 重算 `contract_id`、`report_id`、`report_sha256`，不调用 Evaluator 的序列化代码。
- `action_digest` 与同一 canonicalization 绑定，覆盖最终执行输入、绝对路径、network、effect_class、`isolation_profile_digest`、`policy_version`；大参数放 CAS，事件只存 `args_ref` 与 `args_sha256`。

## 3. 架构与所有权

### 3.1 不变量

- Kernel 是唯一持久权威：事件日志、meta、schema 与迁移、CAS、投影、state_digest、状态机、ApprovalGrant 铸造与消费、PolicyDecision 签发、预算与 lease 都在 Kernel；Adapter、Runtime、Evaluator、Verifier 都不直接打开 SQLite。
- Event log 是排序与存在性的唯一权威；TraceEvent 只是 Adapter 归一后的入库形态，落库后转成 M1 Event v2，Kernel `Event.seq` 是唯一 cursor，宿主原生 seq 只进 `origin.native_seq`。
- 每个事件族只有一个 writer，每个状态迁移只有一个事件类型与一个写入点；M2 的 eval/approval/install/capability 事件同样遵守，不允许 Runtime 与 Evaluator 双写同一状态。
- 未知事件、未知 `payload_version`、低 envelope 一律 fail-closed；M0 的 `apply_event` 默认分支静默忽略必须在 M1.0 删除，M2 只能更严格。
- 能力声明不推断：declared 只用于生成 plan，observed 用于准入，verified 才能用于 apply 与已强制声明；宿主自报、fixture、退出码、stderr 关键词、describe 键集合都不能升级证据等级。
- 默认 fail-closed：无 Grant 不执行 Adapter 介导的副作用，无 SealedAllowlist 不读 sealed，无 OS 级 enforcement 不声称 Verified，无 answerer 不自动 allow。
- M2 不声称覆盖宿主内部工具执行；宿主 allow 只记 `host_native` evidence，不能铸造或扩大 ORSI Grant。

### 3.2 组件

| 组件 | crate 或进程 | 职责 | 持久化 |
|---|---|---|---|
| Kernel | `orsi-core` | Event v2 追加与链校验、schema v3 与迁移、event_registry、CAS、投影与 `state_digest_v3`、审批三对象、PolicyDecision、预算与 lease | SQLite 加 CAS |
| Runtime | `orsi-runtime` | 调度与 Executor、Host Adapter 监督、TraceEvent 摄取、Model/Tool Runtime、Workspace/Artifact、恢复 | 只写事件与 CAS |
| Host Adapter | `orsi-adapter-claude`，独立进程 | 0.2 wire、native 到 canonical 映射（带 `mapping_version`）、raw spool、`approval.requested`、canary、install 观察 | 本地不可变 spool |
| Evaluator | `orsi-eval`，独立进程 | TaskCard 注册、EvalContract/PAP 冻结、两臂 run driver、Verifier 调用、Judge 客户端、EvalReport 封存 | CAS 加事件 |
| Verifier | `orsi-verify` | 独立重算事件区间与 CAS manifest、重算 report digest，不是第二权威 | 只读 |
| CLI | `orsi-cli` | 统一 envelope、退出码、dry-run、幂等键、同步审批、订阅与 cursor | 无 |
| Sandbox 层 | Kernel 加 OS backend | `IsolationProfile`、`EvalExecutionProfile`、`AdapterSandboxProfile`、network PEP、secret lease | profile 与 receipt 事件 |

- M2 不交付 `orsi serve` 或 daemon。审批 answerer 只存在于同一 CLI 进程；进程退出即 pending 过期，不承诺 out-of-band 恢复。
- `orsi-eval` 与 `orsi-adapter-claude` 是独立进程，不能直接写 SQLite；它们通过 Kernel 命令提交事件与 CAS。

### 3.3 数据流

1. CLI 发起 `orsi eval run --contract C --dry-run`，Kernel 校验 `contract_id`、预算与 policy，Runtime 生成 run plan。
2. Runtime 按 Adapter Descriptor spawn 宿主适配器，在 `AdapterSandboxProfile` 内完成 initialize 协商，写 `adapter/negotiated` 与 NegotiationRecord。
3. Adapter 把宿主原生帧写入本地 raw spool，带 `mapping_version` 归一为 TraceEvent，通过 `event.batch` 或 `events.fetch` 交给 Kernel；Kernel 单 reader 解复用 response 与 notification。
4. Kernel 校验 schema、按 `(session_id, dedup_key)` 去重、分配全局 seq、写 Event 与投影；缺口写 `trace/gap`，不允许补造事件。
5. Evaluator 通过只读事件区间驱动两臂 trial，调用 separate verifier 与 pinned judge，结果写 `eval/trial_recorded` 与 `eval/aggregated`。
6. EvalReport 先写 CAS 并 fsync，再提交 `eval/report_sealed`；事件只带 `report_id`、`report_sha256` 与 `contract_id` ref。
7. 审批路径：Adapter 发 `approval.requested`，Kernel 生成 ApprovalRequest 与 PolicyDecision，人类在同一 CLI 回 decision，Kernel 铸造 Grant；M2a 只做 `GrantVerifier` 纯函数校验，消费与执行强制在 M2x。
8. 退出前跑 G-M0 到 G-M10 的合取门，任何一项缺失只记为未完成，不许用 10 条基线可重复替代全部。

### 3.4 所有权边界

M2 拥有：Host Adapter 0.2、typed capability、TraceEvent 归一、tool pairing、approval bridge、InstallLedger 最小集、TaskCard、EvalContract、EvalReport、PAP、SplitManifest、ExposureLedger、SealedAllowlist、SealedAccessRecord、VerifierSpec、JudgeSpec、ApprovalRequest/Decision/Grant、PolicyDecision schema、CanaryReport、SecretRef/Grant/Lease、IsolationProfile/EvalExecutionProfile/AdapterSandboxProfile、PepRegistry、ConformanceReport。

M2 只 observe：宿主内部工具执行、宿主自身 sandbox 与 policy、GUI 或其他客户端对宿主配置的外部写入、模型 provider 真实 usage 与 cost、跨宿主缓存与残留。

M2 不拥有：FailureCase、Diagnosis、Attribution、Proposal、AssetRevision、Experience、EffectClaim、Incident、TransferReport、多智能体拓扑、跨宿主分发、签名 key custody、GateDecision。

M3 不重定义：EvalContract、EvalReport、ApprovalGrant、TaskCard、SplitManifest、SealedAllowlist；M3 只能引用并新增 RSI 对象。

### 3.5 M2 到 M3 依赖矩阵

| M3 阶段 | 需要 M2 的什么 | M2 未完成时的降级 |
|---|---|---|
| M3.0 schema/对象 | M2 对象 schema 冻结、`db_schema v3`、`state_digest_v3` | 只能 fixture，不得写 M3 持久表 |
| M3.1 Observe | TraceEvent、ExposureLedger、FailureCase 输入 | 只能 fixture 失败，不得称真实失败 |
| M3.2 Diagnose | EvalReport/trial outcome、Verifier 结果 | 只能 E1/E2，不得写 high confidence |
| M3.3 Propose/GatePre | EvalContract/PAP/SplitManifest 冻结 | 零 eval，只能 draft |
| M3.4 Evaluate/Attribute | 10 条池、EvalReport、Verifier/Judge | 只能 UNSCORED 或 fixture，不得 EffectClaim |
| M3.5 Gate/Apply | M2 的 ApprovalGrant 签发加 M2x 的 Grant 消费、四 PEP、Verified sandbox | 只能 dry-run 或 staged fixture，不得真实 Apply/adopted |
| M3.6 Monitor | ExposureLedger、EffectClaim 引用、sealed 不泄漏 | 只能惰性扫描，不得 armed watch |
| M3.7 Rollback | 单宿主 apply journal、verify receipt | 只能人工恢复，不得写 restored |

## 4. Host Adapter 0.2

### 4.1 生命周期与协商

状态机：`spawned → initializing → ready`；`ready → planning | applying | probing → ready`；`ready | degraded → shutting_down → exited`；任意状态 `→ failed`；`events_active` 是 `ready` 的子状态。

initialize 请求含 `protocol`、`client`、adapter id/version/`manifest_hash`、capabilities 的 offer/require/optional、`host_context`、`event_subscriptions`、`limits`、`permissions.requested`、`canary_level`、`nonce`。

响应含 `protocol`、`declared_digest`、`effective_digest`、capabilities 的 accepted/rejected/unknown/required_missing、`effective_limits`、permissions 的 granted/denied、`event_dialects`、`install`、`health`、`negotiation_id`、`expires_at`、`warnings`。

- major 必须相等，minor 取双方较小值，patch 只作信息；major 不等返回 `protocol_major_mismatch` 并退 2；未知 require 返回 `unknown_required_capability`；缺失 optional 降级并 warning；缺失 require 在 plan 与 apply 前 fail-closed。
- 每进程只能成功 initialize 一次；同 nonce 幂等返回同 `negotiation_id`，不同 nonce 返回 `already_initialized`；未初始化请求返回 `not_initialized`；shutdown 后拒绝一切请求，重复 shutdown 幂等。
- 重协商触发：适配器重启、宿主版本或配置或 flag 变化、TTL 到期、observed 与 declared 矛盾、digest 漂移但 major 未变；写 `adapter/negotiated` 或 `adapter/capability_drift`。

### 4.2 typed CapabilityEntry 与三层集合

CapabilityEntry 字段：`capability_id`、`subject`、`host_product`、`runtime_product`、`scope`、`surface`、`path`、`format`、`install_mode`、`state`、`capability_version`、`layer`、`evidence`、`probe_kind`、`canary_level`、`observed_at`、`expires_at`、`limits`、`fidelity`、`evidence_ref`、`constraints`、`supersedes`。

- `state` 取 `supported | degraded | unsupported | unknown | deprecated`；`probe_kind` 取 `file | exec | hook | handshake | runtime_observe`；`canary_level` 取 `L0` 到 `L3`；三者分开，不能压成一个布尔或一个等级。
- `layer` 取 `declared | observed | verified`，进入主键与 digest；同一 `capability_id` 允许三层各一条，唯一索引为 `(capability_id, subject, host_product, runtime_product, scope, layer, capability_version)`；版本变化用 `supersedes`，不改原条目。
- 读取规则：plan 可读 declared；admission 只读 observed；apply 与“已强制”声明只读 verified。读取层必须写进 NegotiationRecord 与 policy decision，禁止混层。
- declared 来自 manifest；observed 来自 detect 与握手；verified 来自正负成对的 canary。declared 只用于生成 plan；事件能力用 C2 的 raw 加 normalized golden 验证；安装与加载面要求 L2；只有带命名负例、backend 与 `profile_digest` 的证据才能记 verified。
- 事件能力按 family 拆分，禁止一个 `events` 布尔：`event.user`、`event.assistant`、`event.tool`、`event.hook`、`event.approval`、`event.usage`、`event.artifact`、`event.status`，每条带 `schema_version`、`mapping_version`、`fidelity`、`ordering`、`delta_authority`。
- digest 按 `capability_id` 排序，域分隔 `orsi.capability.v1`，纳入 `layer`、`subject`、`host_product`、`runtime_product`、`state`、`capability_version`、`scope`、`surface`、`install_mode`、`limits`、`constraints`、`permissions` 与 event dialect 的 id、`schema_version`、`mapping_version`、families、`fidelity`、`delta_authority`；排除 `observed_at`、`evidence_ref`、`expires_at` 与描述。
- 同一 `capability_id` 的三层条目必须用独立 digest 向量与选择测试覆盖；`plan/apply` 读错层返回 `CapabilityLayerMismatch`。

### 4.3 TraceEvent 与 delta_authority

沿用 JSON-RPC 2.0 over stdio，一行一帧 UTF-8，不支持 batch；Kernel 是 client，Adapter 是 server；0.2 不允许 Adapter 发请求，只允许发通知；审批用 Adapter 发 `approval.requested`、Kernel 用 `approval.decide` 回传的拉取式设计。

同一 stdio 上 Adapter 到 Kernel 用 `event.batch` 通知，Kernel 到 Adapter 用 `event.ack` 请求与 `events.fetch` 请求；`event.batch` 含 `stream_id`、`from_seq`、`events`、`batch_bytes`、`batch_hash`；`event.ack` 含 `stream_id`、`contiguous_through`、`credit_granted`；`events.fetch` 含 `after_seq`、`max_events`、`max_bytes`，返回 `events`、`next_seq`、`gap`。

前置是 Kernel 先做 response 与 notification 解复用：单 reader 解析所有帧，response 唤醒 waiter，notification 入事件队列；不改 M0 就只能改用 `events.fetch` 拉取，不能直接把 `event.batch` 塞进现有 `wait_response`。

TraceEvent 字段：`event_id`、`session_id`、`run_id`、`attempt_id`、`parent_id`、`seq`、`stream_id`、`occurred_at`、`occurred_at_source`、`kind`、`actor`、`origin`、`payload`、`raw_ref`、`dedup_key`、`redaction`、`provenance`、`trust`、`capture_completeness`、`order_basis`、`delta_authority`。

- `kind` 是闭集：`session.started/snapshot/ended`、`turn.started/result/ended`、`step.started/ended`、`message.user/assistant/system/developer`、`message.delta`、`tool.call.started/updated/completed`、`approval.requested/decided`、`interrupt`、`hook.started/completed`、`usage.reported`、`error`、`context.compacted`、`plan.updated`、`artifact.produced`、`trace.gap/parse_error`、`unknown`；`log.appended` 作为显式 ignorable 扩展，不参与未知 kind 拒收。
- `install.*` 不在 TraceEvent kind 中；安装进度只由 Kernel/installer 写 Kernel 事件。Adapter 发送 `install.*` 直接 `AdapterAuthorityViolation`。
- `delta_authority` 取 `authoritative | non_authoritative`，进入 TraceEvent、EventDialect 与方言 digest；C2 只对 authoritative 方言做 delta 与 final 的拼接一致性检查，Codex PlanDelta 与 DSH compacted 不得做该检查。
- 每条 TraceEvent 落库为 `trace/event`，payload 内含 `kind`；不为每个 kind 建独立 Kernel 事件类型。

### 4.4 dedup、native_seq、order 与 capture

Kernel `Event.seq` 是唯一 cursor；Adapter 的 `seq` 只按 `(session_id, stream_id)` 单调连续；两者不得混用，`native_seq` 只进 `origin.native_seq` 作来源证据。

- `dedup_key` 为 `sha256(adapter_instance_id, native_session_id, native_stream, native_id, native_phase)`；Kernel 在 `(session_id, dedup_key)` 建唯一索引，重复投递返回原 `event_id`。
- 无原生 id 的流（Claude `stream_event`、Codex exec 部分 item、Harbor 重写快照）用 Adapter 持久 cursor 生成 ordinal 加 `content_sha256`；ordinal 必须由持久 cursor 复现，崩溃后不得重用旧 cursor。
- `session_id` 与 `run_id` 必须分离：session 跨多轮、多 turn、resume 不变，run 只在 Adapter 声明的执行边界创建；把 session 当 run 会合并重试与 resume，破坏预算、lease、attempt 与归因。
- resume 历史必须标 `origin.replay=true`，按 native id 与 `dedup_key` 与旧事件对齐，不重复计 usage 与预算，不重放副作用。
- `capture_completeness` 取 `native | partial | lossy | absent`；`order_basis` 取 `seq | per_connection_fifo | none`。
- 缺口必须显式发 `trace/gap`，`cause` 闭集为 `host_dropped | transport_reset | parse_error | buffer_overflow | unknown`；不得静默丢帧，不得补造事件。

### 4.5 tool pairing 与阈值

只按结构 id 配对，不按时序或文本猜；Claude 的 `PreToolUse` 与 `PostToolUse` 有 `tool_use_id`，但 `PermissionRequest` 与 `hook_started`、`hook_progress`、`hook_response` 没有；Codex 的 `PreToolUse` 与 `CommandExecution` 有稳定 id；DSH 的 `tool/call` 与 `tool/result` 按 `callId` 配对。

配对状态至少五值：`paired`、`orphan_call`、`orphan_result`、`ambiguous`、`gap`；缺 result 时写显式 gap，绝不合成 `tool_result`，绝不伪造 `tool_call_id`。

指标必须双报 paired rate 与 gap rate，并按 family 披露分子与分母。M2 冻结以下数值阈值：

| family | paired 下限 | gap 上限 | 其他上限 | 说明 |
|---|---|---|---|---|
| `tool` | ≥0.90 | ≤0.10 | orphan_call + orphan_result ≤0.05；ambiguous ≤0.02 | 有原生 id 时必须结构配对 |
| `hook` | 不适用 | 1.00 显式 gap | gap_reason 覆盖 ≥0.95；合成配对 0 | 无原生 id，gap-only family |
| `approval` | 不适用 | 1.00 显式 gap | gap_reason 覆盖 ≥0.95；合成配对 0 | 无原生 id，gap-only family |
| 全局 | ≥0.85 | ≤0.15 | 按 family 披露 | 不得只报全局掩盖 tool 族 |

- 一个只发 gap、从不发 paired 事件的 adapter 在 `tool` family 直接 `PairingThresholdViolation`，不得按字面通过 M2.2；`hook` 与 `approval` 的 gap-only 是预期，但必须有 `gap_reason` 与原始 `raw_ref`。
- 报告必须带 `numerator`、`denominator`、`family`、`host_version`；不得只写 100% 配对或只写“有 gap”。

### 4.6 approval bridge 与 GrantVerifier

Adapter 只能发 `approval.requested`，字段含 `approval_id`、`tool_call_id`（可空）、`action_digest`、`args_ref` 与 `args_sha256`、`resolved_paths`、`network`、`effect_class`、`isolation_profile_digest`、`policy_version`、`scope`、`expires_at`、`available_decisions`、`nonce`；Kernel 生成 ApprovalRequest 并用 `approval.decide` 回传 decision 与 Grant 引用。

- 宿主原生 allow 只记 `host_native` evidence，不能铸造或扩大 ORSI Grant；ORSI Grant 与宿主原生审批是双闸，任一 deny 即 deny。
- 宿主 allow 若修改输入或作用域必须使原 `action_digest` 失效：Claude 的 `updatedInput` 与 `updatedPermissions`、Codex 的 `AcceptForSession`、`AcceptWithExecpolicyAmendment`、`ApplyNetworkPolicyAmendment` 都属于这一类，必须重算 digest 并要求新 Grant 或显式确认，不能沿用原审批放行。
- Codex 协议层把 `TimedOut` 映射为 `Decline`，M2 沿用；重复 decision 返回 `approval.already_decided`；Adapter 崩溃写 `approval/cancelled`；审批不可见时声明 `outcome_only` 或 `unavailable`，不伪造 asked。
- M2a 只交付 `GrantVerifier` 纯函数：输入 Grant、`action_digest`、`isolation_profile_digest`、`policy_version`、`now`、`used_count`，输出 `allow` 或 typed denial。它做单次与重放校验、过期校验、digest 与 scope 校验；不写 `grant_consumed` 事件，不做四 PEP 强制。
- M2a 的负例是 `GrantVerifier` 的单元与集成测试，不得写成“已阻止副作用”；`grant_consumed` 事件与单次消费在 M2x 落地。
- `ApprovalGrant` 的 `used` 是 State 投影字段，payload 只存 `max_uses`、`signer_key_id`、`nonce` 与 `signature`；`used_count` 进入 Grant State 与 digest 输入域，不改 immutable payload。

### 4.7 spawn、sandbox 与崩溃遏制

M2 必须 `env_clear` 后只注入 `PATH`、scratch `HOME`、`LANG` 与显式变量；fd 白名单只留 stdin、stdout 与 secret fd；secret 只经 fd 或 0600 文件并写 `secret_ref` 而非值；stderr 有界捕获并脱敏，建议 256 KiB ring；stdout 只允许协议帧，非 JSON 或半行记 `stdout_violation` 并拒绝提交部分事件。

- Adapter 放独立进程组，shutdown 超时按 `SIGTERM` 到 `SIGKILL` 杀整组并 reap；orphan grandchild 按进程组清理；adapter `kill -9` 后在途请求记 `result_unknown`，审批在途记 `approval/cancelled`，事件缺口记 `trace/gap`，Kernel 链 verify 必须通过。
- 非幂等副作用不自动重试；只有只读 reconcile 或人工补偿；install 崩溃只走 `install.recover`。
- 宿主内部工具执行不由 ORSI Tool Runtime 强制，ORSI 只能 observe、收集宿主原生策略证据并跑 canary；不能声称 ORSI 沙箱覆盖宿主内部执行。
- `AdapterSandboxProfile` 字段：`adapter_id`、`isolation_profile_id`、`env_allowlist`、`fd_allowlist`、`stderr_limit_bytes`、`process_group`、`network`、`secret_injection_mode`、`profile_digest`。M2 只允许 `secret_injection_mode=fd|file_0600`，`ambient_env` 直接 `SecretModeUnsupported`。

### 4.8 InstallLedger 最小集与回滚范围

InstallBundle 是不可变计划：`bundle_id`、`bundle_version`、`orsi_version`、`host`、`host_version_range`、`scope`、`policy_snapshot`、`files`（path、sha256、ownership 取 whole/partial/shared、mode、size、kind）、`config_patches`（target、format、pointer、op、before_hash、after_hash、value_ref、precondition）、`content_hash`、`signature`。

InstallLedger 是可追加状态机：`ledger_id`、`bundle_id`、`plan_hash`、`operation_id`、`host_version_actual`、`status`、`files`（sha256_before、sha256_after、ownership、mode_before、mode_after、backup_path、state）、`config_patches`（applied、reverted）、`backup_dir`、`tombstone`、`residuals`、`prev_hash`、`hash`。

- apply 固定顺序：stage 生成全部新文件并逐文件 sha256，verify，promote 用同文件系统 rename 或 copy 加 fsync 加 rename，config CAS 按 pointer 带 expected before hash，read-back，commit 写 applied 与 receipt；任一步失败逆序回滚，禁止先写宿主 settings 再物化。
- `apply` 失败逆序回滚、`install.recover` 读 journal 续跑或标 `interrupted`、`uninstall` 哈希守卫与 tombstone 属于 M2.5 范围；跨宿主 upgrade/rollback/revoke 与分发归 M4。
- 幂等键由 `bundle_id`、`bundle_version`、`host`、`scope`、`plan_hash`、`kind` 派生；同键同 payload 返回原 receipt，异 payload 返回 `conflict`。
- uninstall 逆序：先恢复 `config_patches`，仅当 `current_hash` 等于 `after_hash`，否则记 `residual=modified` 不覆盖；再切 `host_ref` 到禁用并 verify；再删 ownership 为 whole 且 sha256 匹配的文件；再删 ORSI 创建且为空的目录；最后写 tombstone。
- zero-residue 只能收窄为无 ORSI-owned whole 文件残留、配置按 pointer 恢复、ORSI 创建目录已删；`node_modules`、pnpm store、marketplace cache、keychain、宿主日志、tmp 输出必须登记 `residuals` 与 `purge_after`，不得声称零残留。
- 安全表与本文必须一致：M2 有单宿主 apply 失败回滚、install.recover 与 uninstall；M4 才有跨宿主 upgrade/rollback/revoke。

### 4.9 canary

canary 只证明加载与触发，不证明行为效应，更不证明统计效应；C4 行为评测才是 EvalContract 证据。

- 正 canary 用 no-op skill 加 `UserPromptSubmit` 或 `SessionStart` hook 回显 nonce；负 canary 在卸载后同一 prompt 必须失败、全盘 grep nonce 为零、配置哈希回基线。
- canary 必须正负成对、绑定 host `binary_hash`、`version`、`config_hash` 与时间，并带 `expires_at`；宿主版本或配置变化后 C1 与 C3 报告自动过期并重跑。
- Claude 的 `-p` 会跳过 workspace trust，`--bare` 会跳过 hooks，trust 必须单独测试；trust 拦截返回 `host.untrusted` 并退 3。
- fixture、退出码、stderr 关键词、单一 manifest 与 describe 键集合只能记 declared 或 C0/C1，不能记 verified。
- CanaryReport 字段：`suite_version`、`layer`、`check`、`result`、`evidence_grade`、`probe_level`、`host_version`、`binary_hash`、`fixture_hash`、`nonce_digest`、`observed_at`、`expires_at`、`failure_reason`。

### 4.10 Conformance C0 到 C4

- C0 静态：manifest schema、protocol 允许集合、kind、capability 名、artifact sha256、签名与撤销；不证明运行时支持。
- C1 握手与能力：initialize 正负例、describe 的 declared 是 manifest 子集、detect 结构化、health 自检、NegotiationRecord 写入。
- C2 事件回放与去重：raw 加 normalized golden、seq 连续、ack 与背压、gap 报告、重复投递幂等、authoritative delta 与 final 一致、resume 双跑不增事件、未知事件 fail-closed、response 等待期间插入 event.batch、慢消费者、断连重放、伪造 tool_result 与密钥外泄负例。
- C3 安装卸载与 canary：plan 确定性、apply 幂等、before 与 after 入 ledger、崩溃点注入、uninstall 哈希守卫、managed 策略阻断、hook 崩溃 fail-open、正负 canary。
- C4 行为评测：在声明的任务集、环境、预算与 judge 下比较候选与基线，报告是 CAS 中的可校验 Artifact。
- C0 到 C3 由 `orsi-adapter-conformance` 与 fixture 跑；C4 由 `orsi-eval` 跑。fixture 只过 C0/C1，不能替代 C2 到 C4 的 live 证据。

### 4.11 宿主矩阵与证据等级

| 维度 | Claude Code | Codex | DSH | evidence_grade | host_version | binary_hash |
|---|---|---|---|---|---|---|
| 版本协商 | 无常量 `protocolVersion` | 响应只有 `userAgent` | SDK 无版本，`serverInfo 0.0.1` | source_derived | `999.0.0-restored`；官方 2.1.311 未测 | not_captured |
| 顺序 | 无 seq，assistant/system/result 无 timestamp | 无 seq，item 毫秒、thread 秒 | SessionEvent 有连续 seq 与 time | source_derived | `0.163.0`；`0.2.1-rc.5` | not_captured |
| delta | `stream_event` 原始 provider 事件 | `PlanDelta` 非权威，exec item 完成才发 | `assistant/message.stream` 为 compacted | source_derived | 同上 | not_captured |
| tool 起止 | 只能由 `tool_use` 与 `tool_result` 推导 | `CommandExecution` 有 id、status、duration | `tool/call` 与 `tool/result` 有 `callId`，无耗时 | source_derived | 同上 | not_captured |
| approval | `can_use_tool` 条件性，`PermissionRequest` 无 `tool_use_id` | 六种 decision，`TimedOut` 映射 Decline | `approval/asked` 与 `decided` 闭集，SDK 无审批 | source_derived | 同上 | not_captured |
| usage | result 汇总 usage 与 cost | thread total 与 last | `assistant/message.usage` 可选 | source_derived | 同上 | not_captured |
| 安装 | settings 到 `installed_plugins` V2 到 cache，无文件级 ledger | 插件目录加 `config.toml`，`hooks.state` 可能残留 | pnpm profile 加 lockfile 恢复，node_modules 与 store 残留 | source_derived | 同上 | not_captured |
| 归一策略 | SDK 流加 transcript 双源，transcript 为 inferred | app-server 与 exec 两套方言，不跨方言对齐 id | 最接近 canonical，但 ACP 把中断压平 | source_derived | 同上 | not_captured |

- 本表所有结论来自静态源码阅读或 `999.0.0-restored`，不是 live conformance；不得当作已验证能力，尤其不得掩盖官方 2.1.311 与 restored 的 27/33 事件差异。
- M2.2 的 10 会话与 raw/normalized golden 才能把对应行升级为 `live_session`；L1 正 canary 只能升级为 `live_canary`。`binary_hash` 未采集时写 `not_captured`，不写空。

### 4.12 FillRate 规范

M2.2 的 10 条真实会话字段填充率必须可复现，定义如下：

- family 与必填字段：`event.user`（session_id、dedup_key、occurred_at、payload.text_sha256、order_basis）；`event.assistant`（session_id、turn_id、occurred_at、payload.text_sha256、delta_authority）；`event.tool`（tool_call_id、tool_name、started_at、completed_at、status、pairing_status）；`event.hook`（session_id、hook_name、phase、occurred_at、outcome）；`event.approval`（approval_id、action_digest、decision、principal、decided_at）；`event.usage`（model_id、input_tokens、output_tokens、cache_tokens、cost_status）；`event.artifact`（artifact_id、path、sha256、size、produced_by）；`event.status`（session_id、state、reason、occurred_at）。
- 分母是 session-field cell：10 sessions × 每 family 的必填字段数；分子是非空且可解析的 cell 数。gap 与缺失都算未填充，不排除。
- 阈值：总体 ≥80%，每 family ≥60%；低于任一阈值 M2.2 不退出。
- 输入：`fillrate/manifest.json` 记录 10 个 session 的 `host`、`host_version`、`binary_hash`、`raw_spool_sha256`、`mapping_version`、采集时间与采集人；`orsi adapter fillrate --manifest` 输出每族与总体的分子/分母。
- 必须在 M2 adapter 上重跑；M1.x-H 的计数只能作对照，不能作 M2.2 退出证据。

## 5. 对象模型、状态机与 manifest

### 5.1 通用规则

不可变 payload 与状态投影分离：对象本体是内容寻址 payload，`status`、`review`、`verdict`、`used_count` 是 State 投影；追加状态不改 record hash。`status` 只能由事件驱动，不由命令直接写。

所有 digest 用 `ORSI-CANON-1`（§2.3）；`contract_id`、`report_id`、`report_sha256`、`action_digest`、`capability` digest 与 `manifest_digest` 都必须能用独立工具从 CAS 字节重算。`signature` 在 M2 只能 `self_attested`；没有 key custody 与外部锚时不得写 `tamper-evident` 或第三方可验证。

### 5.2 宿主对象八类

| 对象 | 关键字段 | 权威与 writer | 状态 |
|---|---|---|---|
| AdapterDescriptor | schema_version、id、kind、protocol、adapter_version、content_hash、host、capabilities、event_dialects、install、limits、permissions、trust、approval_mode、conformance | Adapter manifest，C0 静态校验 | immutable |
| CapabilityEntry | capability_id、subject、host_product、runtime_product、scope、surface、path、format、install_mode、state、capability_version、layer、evidence、probe_kind、canary_level、observed_at、expires_at、limits、fidelity、evidence_ref、constraints、supersedes | Adapter 声明加 Kernel 校验 | declared/observed/verified 三层，不改原条目 |
| NegotiationRecord | negotiation_id、declared_digest、effective_digest、protocol、host 指纹、config_hash、flags_hash、effective_limits、permissions、canary_results、expires_at | Kernel 写 `adapter/negotiated` | pending → active → stale |
| CanaryReport | suite_version、layer、check、result、evidence_grade、probe_level、host_version、binary_hash、fixture_hash、nonce_digest、observed_at、expires_at、failure_reason | conformance runner 写 `canary/reported` | planned/running/passed/failed/stale/unsupported |
| TraceEvent | event_id、session_id、run_id、attempt_id、parent_id、seq、stream_id、occurred_at、occurred_at_source、kind、actor、origin、payload、raw_ref、dedup_key、redaction、provenance、trust、capture_completeness、order_basis、delta_authority | Adapter 生成，Kernel 验证入库 | immutable |
| ToolPairing | tool_call_id、pairing_status、pairing_method、start_event_id、end_event_id、native_tool_id、gap_cause、family | Kernel 投影 | paired/orphan_call/orphan_result/ambiguous/gap |
| InstallBundle | bundle_id、bundle_version、orsi_version、host、host_version_range、scope、policy_snapshot、files、config_patches、content_hash、signature | 构建器生成，Kernel 冻结 | immutable |
| InstallLedger | ledger_id、bundle_id、plan_hash、operation_id、host_version_actual、status、files、config_patches、backup_dir、tombstone、residuals、prev_hash、hash | Kernel 追加，`install/*` 事件 | planned/applying/applied/failed/rolled_back/interrupted/uninstalled |

### 5.3 评测对象十类

| 对象 | 关键字段 | 权威与 writer | 状态 |
|---|---|---|---|
| TaskCard | `task_kind` 加四组字段：identity/provenance、environment/verifier、metric/split、security/provenance；含 `repo@sha`、`instruction_sha256`、allowed/forbidden paths、`test_patch_sha256`、`image_digest`、license、`oracle_result`、`nop_result`、`initial_exposure_ref`、`sealed_flag`、`contamination_status`、`contamination_probe`、`isolation_profile_digest` | Evaluator 注册，人工批准冻结 | draft/admitted/frozen/retired |
| EvalContract | 沿用 RSIHub 21 字段；M2 补 `baseline_commit`、`baseline_tree`、`invariant_digest`、`treatment_digest`、`coverage{expected_trials,partial_floor,missing_budget}`、`eval_validity`、仪器组、分池组、`PAP_ref` 与 `PAP_sha256`、暴露组、预算组、`isolation_profile_digest` | Kernel freeze 命令，人类批准 | draft/frozen/superseded；禁止 amended |
| PAP | 沿用既有字段；M2 补 `paps` 投影表、`pap/amended` 与 `pap/superseded` 事件、`supersedes`、`amendment_reason` | Kernel，人工 | draft/frozen/amended/superseded |
| VerifierSpec | type、owner、gradeable、environment_mode、command、reward_path、reward_schema、pass_criteria、reward_mapping、test_files_sha256、network_policy、timeout、retries | EvalContract 子对象 | 随 contract 冻结 |
| JudgeSpec | provider、model_id、resolved_revision、endpoint_digest、api_protocol、prompt_sha256、rubric_sha256、temperature、seed、max_tokens、num_samples、aggregation、price_version、tokenizer_profile_hash、capability_snapshot_digest、system_fingerprint、no_fallback、health_policy、`advisory_only` | EvalContract 子对象 | 随 contract 冻结 |
| SplitManifest | split_id、task_members、task_set_digest、selection_seed、repo_overlap_count、shared_task_count、sealed_flags、五分区 train/gate/confirmation/sealed/transfer、`created_by_event_seq` | Kernel，人工批准 | frozen/superseded |
| ExposureLedger | exposure_id、task_id、split、state、`first_read_at`、actor、event_refs | Kernel 投影 | reserved/running/completed/feedback_exposed |
| SealedAllowlist | allowlist_id、run_id、task_ids、task_digests、access_class、mount_policy、expires_at、approver | Kernel，人类 approver | issued/active/expired/revoked |
| SealedAccessRecord | access_id、allowlist_id、run_id、task_id、task_digest、actor、opened_at、close_at、mount_evidence、violation | Kernel 写 security 或 audit 事件 | opened/closed/violation |
| EvalReport | report_id、schema_version、created_at、contract_id、PAP_sha256、per_trial、per_task、aggregate、reliability、validity、multiplicity、cost、deviations、`direction`、`decision`、`attribution_verdict`、signature、access_class、retention、report_sha256 | Evaluator 写 `eval/report_sealed` | sealed 后不可变 |

- `EvalContract` 的 `contract_id` 由 `sha256(ORSI-CANON-1(payload))` 派生；PAP 只被引用，`alpha`、`MDE`、`stopping_rule`、`analysis_code_sha256` 不得复制进 EvalContract。
- `EvalReport` 的 `report_core` 排除 `report_sha256` 与 `signature`；`report_id` 为 `sha256("orsi.eval.report.v1\n" + ORSI-CANON-1(report_core))`；`report_sha256` 覆盖 `report_core`；`signature` 覆盖 `report_sha256`，M2 只能 `self_attested`。
- `SplitManifest` 必须支持五分区；RSIHub 只有 train/gate/sealed 三池，M3 需要 confirmation 与 transfer，M2 不把枚举做成不可扩展。
- `ExposureLedger` 是 `first_read_at` 的唯一家；TaskCard 只放 `initial_exposure_ref`，不重复存 `first_read_at`。
- `ApprovalGrant` 的 `used` 是 State 投影，payload 存 `max_uses`、`signer_key_id`、`nonce`、`signature`；`used_count` 进入 Grant State 与 digest 输入域。
- `SplitManifest.created_by_event_seq` 进入 payload 与 digest，不能只靠投影时间推断。

### 5.4 TaskCard 的 task_kind 与 oneOf

`TaskCard` 顶层必须有 `task_kind`，取 `repo_patch | workspace_edit | container_task`，并进入 `content_hash`。JSON Schema 用 `oneOf` 按 kind 定义 required 字段，禁止用一张宽表容纳三种任务。

| task_kind | 必填 identity/environment 字段 | 禁止或可空 |
|---|---|---|
| `repo_patch` | `repo_url`、`base_sha`、`tree_sha256`、`instruction_path`、`instruction_sha256`、`allowed_paths`、`forbidden_paths`、`test_patch_sha256` | `image_digest` 可空；`workspace_archive_sha256` 禁用 |
| `workspace_edit` | `workspace_archive_sha256`、`instruction_path`、`instruction_sha256`、`allowed_paths`、`forbidden_paths` | `repo_url`、`base_sha`、`tree_sha256` 禁用 |
| `container_task` | `image_digest`、`instruction_path`、`instruction_sha256`、`setup_command`、`allowed_paths`、`forbidden_paths` | `repo_url`、`base_sha`、`tree_sha256` 禁用 |

- 三种 kind 都必须有 `license`、`primary_metric`、`split_name`、`oracle_result`、`nop_result`、`isolation_profile_digest`。
- `repo_patch` 的 `tree_sha256` 按 path 排序的 `(path, bytes, sha256)` 列表计算，不能只用 git tree id 或目录 mtime。
- `container_task` 的 `image_digest` 必须是内容寻址的镜像 digest，不是 tag。
- `workspace_edit` 的归档 digest 覆盖解压后的全部文件，不覆盖 tar 元数据。

### 5.5 PAP 版本规则

PAP 是 `alpha`、`MDE`、`stopping_rule`、`analysis_code_sha256` 的唯一家；EvalContract 只存 `PAP_ref` 与 `PAP_sha256`。

- frozen 后不可原地修改分析字段；`pap/amended` 只创建新 PAP 版本，带 `supersedes` 与 `amendment_reason`，不修改旧 payload。
- 任何分析字段变化必须产生新 PAP、新 EvalContract（`eval/superseded` 旧契约、`eval/contracted` 新契约），旧 Report 保留但标 `pap_superseded=true`，不得用于新 Gate。
- 不变量：`report.pap_sha256 == contract.pap_sha256 == frozen PAP payload_sha256`；任一处不等返回 `ContractPapMismatch`，报告 UNSCORED 或 invalidated。
- `pap/superseded` 只标记旧版本退役，不删除；旧 Report 仍可用旧 PAP 独立重算。
- 负例：只发 `pap/amended` 不建新契约 → `PapAmendmentRequiresNewContract`；报告引用旧 PAP → `ContractPapMismatch`。

### 5.6 EvalReport 的五轴、direction 与 decision

M2 的 EvalReport 只有四轴加一个显式占位，不假装拥有 Attribution：

| 轴 | 取值 | 归属 |
|---|---|---|
| task verdict | `PASS / FAIL / UNVERIFIED` | M2 |
| trial outcome | `completed / candidate_invalid / infrastructure_failed / verifier_failed / judge_failed / timeout / cancelled / missing` | M2 |
| eval outcome | `SCORED / UNSCORED` | M2 |
| candidate verdict | `accept / reject / needs_more_evidence`，字段名 `decision` | M2 |
| attribution verdict | `not_evaluated` 占位；真实值在 M3 Attribution | M3 |

`direction` 是 P1 的方向性结论，独立于 `decision`，取 `directionally_consistent | no_clear_direction | inconclusive`。`direction_basis` 取 `P1 | P2 | plumbing`。

| direction | decision | 合法性与 Gate 参考映射 |
|---|---|---|
| directionally_consistent | accept | 合法；Gate 可 `pass`，有已披露残余风险时 `provisional` |
| directionally_consistent | needs_more_evidence | 合法；Gate `needs_more_evidence`，常见于 coverage 或 judge health 不足 |
| directionally_consistent | reject | 合法；仅当回归超界或硬安全否决，Gate `reject` |
| no_clear_direction | accept | 仅当 `accept_basis=non_inferiority` 且主端点是预注册非劣；Gate 至多 `provisional` |
| no_clear_direction | needs_more_evidence | 合法；Gate `needs_more_evidence` |
| no_clear_direction | reject | 仅当硬安全否决或回归超界；Gate `reject` |
| inconclusive | accept | 仅当 `accept_basis=non_effect`（plumbing 或安全接受）；Gate 必为 `needs_more_evidence`，不得 `pass` |
| inconclusive | needs_more_evidence | 合法；Gate `needs_more_evidence` |
| inconclusive | reject | 仅当硬安全否决；Gate `reject` |

- 上表用于报告自洽性与 M3 参考映射；M3 Gate 的实际输入只有 `decision` 与 `attribution_verdict`，`direction` 不单独构成 Gate 条件，`inconclusive + accept + non_effect` 也不得映射为 `pass`。
- `accept_basis` 取 `effect | non_inferiority | non_effect`；`accept` 必须填，其他 decision 必须为空。
- 9 种组合都必须有 schema 与 golden 测试；`inconclusive + accept + accept_basis=effect` 返回 `InvalidConclusionCombination`。
- `provisional` 的机械条件：`decision=accept`、`coverage >= partial_floor`、`judge_health=ok`、已披露残余风险非空；不得由评审自由裁量。
- GateDecision 的五值映射在 M3 拥有，M2 只发布版本化参考映射 `mapping_version=m2-m3-gate-v1`，不把 GateDecision 写成 M2 对象。
- M2 报告必须写 `attribution_verdict=not_evaluated`；M3 的 Attribution 引用 `report_id` 并另存 `attribution_verdict`，不修改 Report。
- 负例：M2 Report 直接填 `ASSET_EFFECT` → `AttributionNotOwnedByM2`；`decision=accept` 但 `direction=inconclusive` 且 `accept_basis=effect` → `InvalidConclusionCombination`。

### 5.7 coverage 与 missing

M2 冻结 `partial_floor=1.0`、`missing_budget=0`。coverage 只对主比较的 gate 5 条乘各臂期望 trial 计算，anchor 与 train 不计入分母。

| 条件 | 结果 |
|---|---|
| missing=0，coverage=1.0 | `SCORED` |
| missing>0，coverage<partial_floor | `UNSCORED`，原因 `coverage_below_floor` |
| coverage==partial_floor | 允许（使用 `>=`）；M2 只有 1.0 能达到 |
| coverage>partial_floor，M3b floor=0.9 | missing 按固定分母记 0，同时报 worst-case（missing=0）与 best-case（missing excluded）边界 |
| verifier/judge/infra 失败 | `measurement_failure`，不进候选失败分母 |

- `missing_budget` 是允许的 missing trial 数，M2 为 0；M3b 若用 0.9，必须同时写 missing 数与百分比上限（≤10%）。
- 0、1、10% missing 三种测试必须覆盖；`UNSCORED` 不等于 `FAIL`，不得写成候选失败。
- `EvalContract.coverage.expected_trials` 按 §6.2 的运行矩阵填写，不能只写一个总数。

### 5.8 状态机汇总

| 对象 | 合法边 | 事件 |
|---|---|---|
| EvalContract | draft → frozen → superseded | `eval/contracted`、`eval/superseded` |
| PAP | draft → frozen → amended → superseded；frozen 只追加新版本 | `pap/frozen`、`pap/amended`、`pap/superseded` |
| Eval | pending → running → scored/unscored；任意 → invalidated/superseded | `eval/started`、`eval/trial_recorded`、`eval/aggregated`、`eval/report_sealed`、`eval/invalidated`、`eval/aborted`、`eval/superseded` |
| Exposure | reserved → running → completed；completed → feedback_exposed | 由 eval 事件投影，不新增事件 |
| ApprovalRequest | requested → decided/expired/cancelled | `approval/requested`、`approval/decided`、`approval/expired`、`approval/cancelled` |
| ApprovalGrant | issued → consumed/expired/revoked；M2a 只到 issued | `approval/grant_issued`；消费与撤销归 M2x |
| InstallLedger | planned → applying → applied；applying → failed/interrupted；applied → rolled_back/uninstalled | `install/started`、`install/progress`、`install/completed`、`install/failed`、`install/rolled_back`、`install/recovered` |
| CanaryReport | planned → running → passed/failed；passed → stale | `canary/reported` |
| NegotiationRecord | pending → active；active → stale/failed | `adapter/negotiated`、`adapter/capability_drift`、`adapter/failed` |
| ToolPairing | 无状态机，终态 paired/orphan_call/orphan_result/ambiguous/gap | 由 `trace/event` 投影 |

- 每个 edge 恰好一个事件类型与一个写入点；非法边返回 typed negative，不静默 clamp；重放遇非法边 fail-closed。
- `InstallLedger` 的 `rolled_back` 只表示单宿主 apply 失败的逆序回滚，不表示跨宿主 upgrade 回滚。

### 5.9 M2 对象 manifest 与 G-M5

G-M5 不再写“九类对象冻结”，改为可枚举 manifest。`M2_OBJECT_MANIFEST` 每条记录 `object`、`class`、`schema_version`、`content_hash`、`writer`、`event`、`state`、`digest_inputs`、`owner`。

| 组 | 数量 | 对象 |
|---|---|---|
| G-M5a 评测 | 10 | TaskCard、EvalContract、PAP、EvalReport、SplitManifest、ExposureLedger、SealedAllowlist、SealedAccessRecord、VerifierSpec、JudgeSpec |
| G-M5b 宿主 | 8 | AdapterDescriptor、CapabilityEntry、NegotiationRecord、CanaryReport、TraceEvent、ToolPairing、InstallBundle、InstallLedger |
| G-M5c 审批/策略/安全 | 12 | ApprovalRequest、ApprovalDecision、ApprovalGrant、PolicyDecision、SecretRef、SecretGrant、SecretLease、IsolationProfile、EvalExecutionProfile、AdapterSandboxProfile、PepRegistry、ConformanceReport |

- 合计 30 类；G-M5 检查 manifest 完整性，不检查一个模糊的“九类”。
- 静态检查：每个对象必须有 schema 文件、JSON Schema、writer、事件、状态与 digest 输入域；缺一项 `ManifestIncomplete`。
- `schema_version` 与 `content_hash` 进入 M2 版本的 release manifest；manifest 本身的 digest 用 `orsi.manifest.v1` 域分隔。

### 5.10 安全对象的最小 schema

| 对象 | 关键字段 | writer 与状态 |
|---|---|---|
| ApprovalRequest | approval_id、action_digest、plan_hash、action、scope、requested_by、eligible_approvers、required_approvals、expires_at、available_decisions、display、nonce | Kernel，requested/decided/expired/cancelled |
| ApprovalDecision | approval_id、action_digest、decision、principal、grant_scope、decided_at、decided_by、decision_seq、source、grant | Kernel，一次性结果 |
| ApprovalGrant | grant_id、approval_id、action_digest、plan_hash、scope、principal、not_before、expires_at、max_uses、policy_version、isolation_profile_digest、nonce、signature、signer_key_id；`used` 是 State | Kernel，issued/consumed/expired/revoked |
| PolicyDecision | subject、action、resource、context、decision、obligations、policy_version、decision_id、decision_digest、matched_rules、reason_code | Kernel，immutable |
| SecretRef | ref_id、provider、scope、version、destination、mode、fingerprint | Kernel，immutable |
| SecretGrant | grant_id、ref_id、principal、destination、mode、not_before、expires_at、max_uses、signature | Kernel，issued/expired/revoked |
| SecretLease | lease_id、grant_id、ref_id、destination、expires_at、single_use、handle | Kernel，issued/active/expired/revoked |
| IsolationProfile | isolation_class、backend、backend_version、network、workspace、credentials、enforcement、profile_digest | Kernel，immutable |
| EvalExecutionProfile | profile_id、isolation_profile_id、image_digest、network=none、workspace=read_only_base+writable_overlay、tests_mount=verify_only、credentials=none、enforcement、denial_receipt_schema | Kernel，immutable |
| AdapterSandboxProfile | adapter_id、isolation_profile_id、env_allowlist、fd_allowlist、stderr_limit_bytes、process_group、network、secret_injection_mode、profile_digest | Kernel，immutable |
| PepRegistry | pep_id、capability、obligation、backend、version、typed_denial | Kernel，frozen |
| ConformanceReport | suite_version、layer、check、result、evidence_grade、probe_level、host_version、binary_hash、fixture_hash、expires_at | conformance runner，sealed 后不可变 |

- M2a 冻结 `SecretRef`、`SecretGrant`、`SecretLease`、`IsolationProfile`、`EvalExecutionProfile`、`AdapterSandboxProfile` 与 `PepRegistry` 的 schema；broker_egress 与四 PEP 运行时在 M2x。
- `profile_digest` 覆盖 `isolation_class`、`backend`、`backend_version`、`network`、`workspace`、`credentials`、`enforcement`，排除 `observed_at` 与描述。
- `EvalExecutionProfile` 是 `IsolationProfile` 的评测专用实例；TaskCard 与 EvalContract 只引用其 `profile_digest`，不复制 backend 字段。
- 这些对象全部进入 `PROJECTED_TABLES` 与 `state_digest_v3`；不设“control table 不进 digest”的例外，否则重放等价性无法证明。

## 6. 评测执行、任务池与证据

### 6.1 10 条任务池与准入

P1 固定 10 条真实任务，按 train 3、gate 5、sealed 2。gate 是分析集，sealed 只做 sanity 与泄漏锚点，不承担效应估计。

任务来源三层：公开代理池（Harbor registry 的 Terminal-Bench 89、Aider Polyglot 225、SWE-bench Verified 500，均钉 dataset commit）、专项池（ReviewBench 219 有 repo 与 base/head，EvoAgentBench 528/267 只有 task id）、用户提供的真实任务。RSIGym 是 CC BY-NC，不能作 P1 主池。

- 公开基准必须在标题、指标名与结论里标 `benchmark_proxy_pool`；Aider 承认训练数据重叠，SWE-bench 无官方去污染且 SWE-Bench+ 报告 32.67% 成功 patch 使用了 issue 或 comment 已披露解法、31.08% passing patch 测试过弱，Terminal-Bench 只有 canary，ReviewBench 的 golden 公开，EvoAgentBench 继承上游。
- 难度不依赖公开标签：先用 20 到 30 条候选乘 baseline 3 次做 pilot，按 pass rate 10% 到 90% 分带并测 flip rate 剔除 flaky；10 条池分 6 medium、2 easy、2 hard，easy 只作回归哨兵。
- 二值任务要求 oracle=1、nop=0 或 fail；连续或部分分任务要求 oracle 达到预注册 `max_reward` 阈值、nop 不高于预注册阈值，并在 TaskCard 写 `reward_schema` 与阈值；P1 若不能统一，只收二值任务。
- test patch 必须在 base 上干净应用，hidden test digest 必须冻结，allowed 与 forbidden paths 明确，默认 network=deny。
- 失败任务直接剔除，不得改写 oracle 或 nop，不得把 fixture 当真实宿主；Harbor 的 SWE-bench 4 个 oracle 失败实例、DS-1000 需要联网且返回 403、SciCode 只有 15 个 validation 任务有 oracle，都是现成负例。

G-M6 拆成三个门：

- G-M6a 准入、license 与污染：逐题 SPDX license 在 allowlist（`Apache-2.0`、`MIT`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`MPL-2.0`）；拒绝 `CC-BY-NC-*`、无 license、unknown；每题有 `SOURCES.md` 与证据；`contamination_status` 取 `clean | proxy | unknown | contaminated`，`contamination_probe` 记录方法与结果；proxy 池在标题、指标与结论标 `benchmark_proxy_pool`；contaminated 或 unknown 只能作方向性，不得进 sealed 或 confirmation；`repo@sha` 与 `tree_sha256` 必须可校验。
- G-M6b sealed 最小集：sealed 任务必须有 `SealedAllowlist` 与 `SealedAccessRecord`；agent workspace 与路径扫描证明不可见；sealed nonce/canary 不得回显；越权写 `security/detected` 并使 eval `UNSCORED`；报告必须标 `sealed_enforcement=convention|partial|verified`，M2 在 macOS 只能是 `convention`，convention 的 sealed 只作泄漏检查，不计入效应估计。
- G-M6c baseline 与 coverage：baseline 3 次可重复或 flip 已披露；coverage、UNSCORED、missing 按 §5.7 机械计算；`expected_trials` 与运行矩阵一致。

### 6.2 运行矩阵与有效 n

冻结一张 split × arm × repetition 表，禁止再写 50 或 60：

| split | arm | repetitions | runs | 是否进主比较 |
|---|---|---|---|---|
| gate 5 | baseline（宿主原生，无 ORSI bundle） | 3 | 15 | 否，只作锚点与稳定性 |
| gate 5 | B0（ORSI bundle，无候选） | K=2 或 3 | 10 或 15 | 是，配对对照 |
| gate 5 | B1（ORSI bundle，加候选） | K=2 或 3 | 10 或 15 | 是，配对对照 |
| gate 5 主比较合计 | baseline + B0 + B1 | K=2 或 3 | 35 或 45 | 有效配对 n=5（B0 对 B1） |
| sealed 2 | baseline、B0、B1 各 1 次 | 1 | 6 | 否，只作 anchor |
| train 3 | 不运行 | 0 | 0 | 否，留给 M3 |
| 总执行 | 主比较加 anchor | K=2 或 3 | 41 或 51 | 不把 anchor 混入主比较 |

- 主端点只比较 B1 与 B0 在 gate 5 上的配对差；baseline 用来判断宿主原生波动与工具链漂移，不进入候选效应。
- `EvalContract.coverage.expected_trials` 必须写 `baseline=15`、`B0=10/15`、`B1=10/15`、`main=35/45`、`anchor=6`、`total=41/51` 与 `effective_paired_n=5`，不能只写总数。
- 若将来跑 baseline 全 10 条，只能标 `P2` 或 `all-10` 变体，单独预算与单独报告，不能与 35/45 混算；M2 不跑该变体。
- replay 不是独立样本：不得用于估计 delta、MDE、模型方差或提高 n；`UNREPLAYABLE`、`CORRUPT` 与 sealed 走 `UNSCORED`，不写 `FAIL`；每次重放写 `ReplayReceipt`。

### 6.3 EvalExecutionProfile 与隔离

10 条池包含 `repo_patch`、`workspace_edit`、`container_task`，评测管线必须有可执行的隔离 profile，不能假设宿主内部执行等于 ORSI 强制。

- M2 准入池只允许 `EvalExecutionProfile` 为 `iso-eval-container-v1`：`isolation_class=I2`、`backend` 为 `apple_container | docker | podman | firecracker` 之一、`network=none`、`workspace=read_only_base+writable_overlay`、`tests_mount=verify_only`、`credentials=none`、`enforcement=verified`、`profile_digest` 已冻结。
- `verified` 必须同时有 backend 版本、`profile_digest`、命名负例集、typed denial 与 host 侧 counter；缺一层只能记 `partial` 或 `claimed`。
- 无可用 backend 时，10 条池不得准入，G-M6a 不通过；只能跑 `M2-protocol`，不得用 `workspace_edit` fixture 冒充池。
- tests、gold、solution、rubric 不得进入 agent 容器；tests 只在 verify 时从受保护副本挂载；sealed 数据有独立 store 与 key 的要求归 M2x，M2 只做路径不可见与 allowlist。
- 12 类逃逸负例与 6 sink secret 至少覆盖：workspace 外写、绝对路径、符号链接、`..` 穿越、环境变量、stdin/stdout 夹带、进程组逃逸、网络 DNS、ICMP、metadata endpoint、Unix socket、secret 日志。M2 只要求 `iso-eval-container-v1` 的命名负例通过；未通过的 backend 不得记 `verified`。
- 负例：`enforcement=claimed` 的 profile 承载 `repo_patch` → `IsolationUnavailable`；容器内看到 tests → `EvalIsolationBreach` 加 UNSCORED。

### 6.4 Verifier

默认 separate verifier；验证前清空整个 verifier 工作目录，不只删 reward 文件；每条路径重写 reward；reward 缺失、空、非数值、NaN、Infinity、`1e309` 一律 `verifier_failed`，该 trial 记 `UNSCORED` 并进 `measurement_failure`，不进候选失败分母。

- Harbor 先删 reward 文件再执行 test script，退出码不用于判分，最后只按 `reward_json` 或 `reward_text` 解析；shared 模式只 unlink reward 文件；`error_policy` 的 `UNKNOWN` 默认 retry 与 grade 都为 true，是 fail-open 默认，不能照抄。
- ORSI 对未知错误必须写 `verifier_failed` 或 `measurement_failure` 并记 `UNSCORED`，而不是候选失败；judge 与 verifier 故障不进候选失败分母。
- `VerifierSpec` 的 `reward_path` 与 `reward_schema` 是权威，脚本退出码只作辅助；`gradeable=false` 的任务不得进主端点。
- verifier 重算报告时必须只读 CAS 与事件区间，不调用 Evaluator 的聚合代码。

### 6.5 Judge 的 advisory 边界

M2 的 judge 只产生 advisory 标签，不能单独触发 `FAIL`、`accept`、`reject` 或 `ASSET_EFFECT`。

- `JudgeSpec.advisory_only` 必须为 true；为 false 直接 `JudgeAuthorityViolation`。
- judge 故障进 `judge_health`，不进候选失败分母；连续 3 次无结构化 verdict 或 skip 大于 10% 触发断路器。
- 同题多采样取多数，两臂匿名打乱后盲评；judge 与 diagnoser、proposer 不同源，同源必须记 `same_source` 并封顶 medium。
- M2 的 `judge_validity` 固定 `UNVERIFIED`；judge-human gold set 至少 50 到 100 条已标注 pair、预注册 FAR/FRR/kappa 阈值属于 M2x/P2，不是 M2 退出条件。
- 负例：judge 输出改变 `decision` → `JudgeAuthorityViolation`；judge 无结构化 verdict 仍写 accept → `JudgeParseFailClosed`。

### 6.6 Sealed 的 M2 边界

sealed 语义是不用于 proposal、diagnosis、selection 与 Experience，不是从未执行；anchor 可以在 baseline 与 final 各评一次。

- M2 只做 allowlist、ExposureLedger、SealedAccessRecord 与最小独立 store；OS 级 mount namespace 与 canary sealed task 归 M2x。
- 缺任一件只能算 `convention` 或 `partial`；M2 在 macOS 只能 `convention`，不得称 `sealed verified`。
- agent 容器不可见 sealed 路径；违规写 `security/detected` 并使 eval `UNSCORED`，不得写成普通 `verifier_failed`；RSIHub 的 sealed 只是 non-selectable anchor，执行层仍是 convention，不能照抄成保证。
- `SealedAccessRecord` 的 `mount_evidence` 在 M2 可以是 `path_scan` 或 `convention`，不能写 `namespace`；M2x 才允许 `namespace`。

### 6.7 Live provider 的 G-M9-C

G-M9 是条件门，不再是 M2a 的无条件硬门。它只验证 live provider 的固定 revision、endpoint、tokenizer、`system_fingerprint`、usage 与 no_fallback，不验证模型质量。

- 凭据注入：`SecretRef` 加 0600 文件或 fd lease；provider 客户端从 fd 读取 key，不能读 ambient env；`env_clear` 后只注入 `PATH`、scratch `HOME`、`LANG`。`ambient_env` 直接 `SecretModeUnsupported`。
- key 所有权：使用用户自有模型 key；judge 使用独立 key；费用记在用户账户。key 值不进入事件、日志、CAS、telemetry、错误消息；只记 `secret_ref` 与 keyed HMAC fingerprint。
- 固定字段：`provider`、`model_id`、`resolved_revision`、`endpoint_digest`、`tokenizer_profile_hash`、`system_fingerprint`、`api_protocol`、`no_fallback=true`。任一缺失或漂移，G-M9 失败。
- 预算：每 run 与每 eval 写 `max_input_tokens`、`max_output_tokens`、`max_wall_ms`、`max_usd_micros`；超限 early-stop 并写 `budget/exhausted`。M2 的 live pilot 建议总上限 300 USD，Owner 在 M2.0 确认。
- usage：`usage.status=known | partial | unknown`；unknown 写 `Unknown`，不得写 0；`cost.status=accounted | unaccounted`；`unaccounted` 不写 0，报告标 `COST_UNACCOUNTED`。provider 失败写 `UNSCORED`，不写候选失败。
- 无 key 或 key 不可用时，G-M9 记 `blocked`，退出标签 `M2-instrument`；允许 cassette 以 `replay_only=true` 跑通管线，但不得用于效应估计、不得声称 live provider、不得把 cassette 结果写进 EvalReport 的 effect 字段。
- 负例：ambient env key → `SecretModeUnsupported`；fallback 尝试 → `NoFallbackViolation`；usage 缺失写 0 → `UsageUnknownAsZero`；成本未定价写 0 → `CostUnaccountedAsZero`。

### 6.8 P1 统计与结论口径

- gate 等于 5、`sd_diff=0.35` 时 MDE 约 58pp，`sd_diff=0.5` 时约 83pp；34pp 只在 n 等于 10 时成立，不能用于 gate 等于 5。
- 二值 gate 等于 5 的 exact McNemar 最小 p 等于 0.0625，sealed 等于 2 最小 p 等于 0.5，sealed 等于 4 最小 p 等于 0.125；因此 sealed 只能 sanity 或 leak check。
- P1 只报 delta、CI、per-task 方向、missing 与 coverage，不设 p 门槛；P1 主检验建议 task 级 paired randomization 或 repo 分层，BCa 只作敏感性，McNemar 只作次要。
- 2 到 3 个 repo 不足以估计 repo 层方差，CR2 cluster-robust t 不适用；K 等于 2 只报 flip rate 与一致率，K 大于等于 3 到 5 再报 ICC 且标描述性。
- pass@k 是 i.i.d. 假设下的 plug-in 估计，trial 不独立；可靠性用 pass^k 或每任务 c/n；Aider 的 Pass rate 2 是带失败反馈的第二次尝试，不是 pass@2。
- 多重比较：预注册单一主端点，记录 `candidates_tried`、`selection_rule`、`gate_reuse_count`、`alpha` 预算；次要家族 Holm，探索性 BH 并标 exploratory；gate 一旦读取即 exposure，不能再算 held-out。
- 任何 P1 报告不得写 `statistically_significant=true`、`p<0.05`、`verified improvement` 或小于 20 到 30pp 的提升；`M2-instrument` 只能写 direction。

### 6.9 EvalReport 校验与 Gate 接口

- 报告封存前校验：`contract_id`、`PAP_sha256`、`report_sha256` 可重算；`direction` 与 `decision` 在词表内；9 种组合合法；`attribution_verdict=not_evaluated`；`coverage` 与 `expected_trials` 一致；`judge_validity=UNVERIFIED`；`signature=self_attested`。
- M3 的 GateDecision 只消费 `decision` 与 M3 Attribution；`direction` 只作报告字段与解释，不直接映射为 Gate 五值。`mapping_version=m2-m3-gate-v1` 是版本化参考，不是 M2 对象。
- 接口测试：M2 Report 封存 → M3 Attribution 读取 `report_id` → GateDecision 读取 `decision` 与 `attribution_verdict`；任一步不得重写 Report 或复制原始分数。
- 负例：M2 Report 缺 `attribution_verdict` → `ReportSchemaInvalid`；M3 试图写 `report.direction` → `ImmutableReportViolation`。

## 7. 审批、策略与安全边界

### 7.1 单 PDP 与 PEP 分期

M2 的安全权威是 Kernel 单 PDP 加有限 PEP 注册表，不是宿主原生安全；宿主 allow 只记 `host_native` evidence，Adapter 只能请求审批与回传 digest 绑定的 decision，不能 mint 或扩大 Grant。

- PolicyDecision 七字段沿用安全研究：`subject`、`action`、`resource`、`context`、`decision`、`obligations`、`policy_version`，加 `decision_id`、`decision_digest`、`matched_rules`；`subject` 只取 `PrincipalKind`。
- 决策顺序固定：descriptor 与 trust、hard deny、capability、sandbox 与 network enforcement 可用性、tool 安全检查、content 与 taint、approval grant、budget reserve、dispatch。
- 裁决优先级：hard deny 高于 deny 高于 `require_approval` 高于 `draft_only` 高于 allow；deny 不可被后续 allow、模型文本或 retry 翻回；obligations 取并集，冲突即 deny。
- M2a 只实现四 PEP 中的 Kernel admission 一个，且只做 schema 与 `GrantVerifier` 纯函数校验；Runtime dispatch、Adapter boundary、secret 与 network 三个 PEP 的 typed denial 与执行强制归 M2x。评测容器的 `EvalExecutionProfile` 是执行环境证据，不计入四 PEP。
- 每个 obligation 必须绑定 `enforcing_pep`；缺规则、未知 capability、policy 过期、engine error、resource 无法 canonicalize、sandbox 仅 claimed、obligation 无 enforcer、Secret Broker 不可用，全部 deny。
- M2 不声称覆盖宿主内部工具执行；`host-native effect` 只能 `observe_only` 或要求宿主策略证据，不能让“无 Grant 不执行”无范围成立。

### 7.2 ApprovalRequest、Decision 与 Grant

- ApprovalRequest 是证据，ApprovalDecision 是意图，ApprovalGrant 是能力；三对象沿用控制面与安全研究，不新增第二套。
- Grant 由 Kernel 独占铸造；绑定 `principal`、`action_digest`、`plan_hash`、`scope`、`not_before`、`expires_at`、`max_uses`、`policy_version`、`isolation_profile_digest`、`nonce` 与 `signature`；`signature` 在 M2 只能 `self_attested`。
- `action_digest` 用 ORSI-CANON-1 覆盖最终执行输入、绝对路径、network、`effect_class`、`isolation_profile_digest`、`policy_version`；大参数放 CAS，事件只存 `args_ref` 与 `args_sha256`。
- Grant 过期、错 `action_digest`、错 profile、跨 revision、重放或已消费必须拒绝；审批等待不持 lease 或事务；decision 与 Grant 签发在同一事务，未记录不得返回。
- Adapter 可以回传宿主 decision 与更窄 scope 建议，但不能代表 principal、不能写策略、不能决定审批展示内容；display descriptor 由 Kernel 生成。
- M2a 只发 `approval/grant_issued`；`approval/grant_consumed`、`approval/grant_expired` 与 `approval/revoked` 的运行时归 M2x。`GrantVerifier` 的测试可构造 `used_count>0` 输入，证明重放拒绝，但不写消费事件。

### 7.3 单用户、headless 与无 daemon

- v1 单用户，只有一个 human principal；团队双人审批返回 `ApprovalUnavailable`，不自动 allow；delegated 链深不超过 2，模型、Agent、Adapter 永远不能作 principal。
- headless 的 approval policy 为 `ask | never | preauthorized`：`ask` 无 answerer 返回 `ApprovalUnavailable` 并退 4；`never` 确定性拒绝；`preauthorized` 只接受短 TTL、单次、绑定 `action_digest` 与 scope 的 Grant；无人值守只产 draft。
- M2 不做审批疲劳与误接受率的用户研究；只能记录审批等待时长、拒绝率与过期率，不能声称可用性。
- 不做 daemon：审批 answerer 只在同一 CLI 进程；进程退出即 pending 过期，不承诺 out-of-band 恢复。`orsi serve`、HTTP/SSE、持久 pending 与 `approval.decide` 远程端点归 M2x/M4，并需要 owner 与退出 gate。
- L2 默认跨命令或会话冷却，L3（`TOOL_CONFIG`、`RuntimePolicy`、不可逆、外部副作用、凭据）要求显式 `plan_hash` 二次确认与一次性 double-confirm token；M2 冻结 `cooldown_seconds` 候选值，默认 300 秒。

### 7.4 SecretBroker 最小集

三层对象：SecretRef 可持久化，SecretGrant 是使用许可，SecretLease 是一次调用短租；value 只在 broker 或受控 lease enforcement point，prompt、argv、event、log、CAS、telemetry、error 只出现 Ref 或 handle。

- 注入梯度：broker_egress 高于 delegated_token 高于 sealed_fd 或 file 高于 scoped_env 高于 ambient；ambient 默认禁止，argv 与 model prompt 默认禁止，scoped_env 只能 assurance 等于 low 且 destination 显式。
- M2a 只做 SecretRef 加 0600 文件或 fd lease，且不得回退 ambient；M2x 才做 broker_egress 与 delegated_token 并把相应能力记 `verified`。
- TTL 候选 60 秒，上限 15 分钟，高风险 single-use；审计只记 ref、lease、destination、mode、result 与 keyed HMAC fingerprint；同 UID 文件读是 residual risk，不是可修复项。
- 失败 reason code 固定：`SECRET_MISSING`、`SECRET_UNAVAILABLE`、`SECRET_GRANT_EXPIRED`、`SECRET_DESTINATION_DENIED`、`SECRET_MODE_UNSUPPORTED`；不得静默回退。
- live provider 的 key 路径见 §6.7；`ambient_env` 不是“方便模式”，而是安全门失败。

### 7.5 IsolationProfile、Verified sandbox 与 network

- Verified 必须按 backend × profile × host version × 命名负例集判定：同时记录 `profile_digest`、backend 版本、typed denial、host 侧 counter 与时间，并通过负 canary，才记 `verified`；probe、退出码、stderr 关键词与自报只能记 `claimed`。
- 判定层级：V1 正 canary，V2 每维度负例，V3 逃逸语料，V4 backend 版本与 `profile_digest` 复现；缺一层即降级。
- M2a 的评测执行只允许 `iso-eval-container-v1`（I2，network none，只读 base 加可写 overlay），必须 `verified`；通用 runtime 的 I0/I1、A3 deny 与 M1 一致，不因 M2 放宽。
- M2a 的通用 Adapter 进程只到 I0/I1、`enforcement=Claimed|Partial`；M2x 才尝试 Linux bwrap 加 Landlock 或 seccomp 的 verified backend；macOS Seatbelt 已被 M1 标为弃用，最多 legacy 或 partial；Windows 不进 M2。
- 本机未找到 bwrap，只观测到 `/usr/bin/sandbox-exec`；因此本机不能宣称通用 Verified，12 类逃逸、6 sink secret、negative canary 5/5 未跑前只能写 `claimed`。
- DirectProcess 或 None 不得承载模型生成代码；A2 与 A3 在 backend 不可用时一律 deny；不能把 M1 的 Partial 追溯改写成 Verified。
- Network：工具与 Adapter 的 egress 与模型 provider 的 egress 是两条边界；工具走 host proxy 或 netns，模型走独立 Model Gateway，eval 与 verifier 用 `network=none`。
- 网络默认 deny 必须在 OS 层执行，不能只靠 WebFetch 的 SSRF 检查；DNS、ICMP、`169.254.169.254`、Unix socket 都在外泄面内；allowlist 不是 DLP。
- 无 netns 或 proxy 时只能记 `claimed` 或 `partial`，`external_send` 一律 deny，并返回 `NetworkEnforcementUnavailable` 或 `PolicyDenied`；不得用空 allowlist 却仍放行 DNS 与 ICMP 的实现冒充 deny。

### 7.6 DenialCode registry

所有 typed denial 必须登记，名称唯一，禁止在散文里临时造名。表列：code、owner/PEP、事件、CLI 退出码、含义。

| code | owner/PEP | 事件 | 退出码 | 含义 |
|---|---|---|---|---|
| `PolicyDenied` | Kernel admission | `policy/decided` | 3 | 策略拒绝，含 unknown capability 与 obligation 无 enforcer |
| `ApprovalUnavailable` | Kernel admission | `approval/requested` | 4 | 无 answerer、单用户伪装团队 quorum、审批不可见 |
| `ApprovalAuthorityViolation` | Adapter boundary | `security/detected` | 3 | Adapter 自行 mint 或扩大 Grant |
| `AdapterAuthorityViolation` | Adapter boundary | `security/detected` | 3 | Adapter 发送 install.* 或写非授权事件族 |
| `InvalidPrincipal` | Kernel admission | `policy/decided` | 3 | 模型、Agent、Adapter 作为 principal |
| `GrantExpired` | GrantVerifier | `policy/decided` | 3 | Grant 已过期 |
| `GrantMismatch` | GrantVerifier | `policy/decided` | 3 | `action_digest`、profile 或 scope 不匹配 |
| `GrantReplay` | GrantVerifier | `policy/decided` | 3 | 已消费 Grant 重放 |
| `SandboxUnavailable` | Runtime dispatch | `policy/decided` | 3 | 仅 claimed 的 sandbox 承载 A2 |
| `NetworkEnforcementUnavailable` | network PEP | `policy/decided` | 3 | 无 netns/proxy 却 `external_send` |
| `SealedAccessDenied` | Kernel admission | `security/detected` | 3 | 越过 SealedAllowlist |
| `ObligationUnenforced` | Kernel admission | `policy/decided` | 3 | obligation 没有 enforcing_pep |
| `SecretMissing` | secret PEP | `policy/decided` | 3 | SecretRef 不存在 |
| `SecretUnavailable` | secret PEP | `policy/decided` | 3 | broker 或 lease 不可用 |
| `SecretGrantExpired` | secret PEP | `policy/decided` | 3 | SecretGrant 过期 |
| `SecretDestinationDenied` | secret PEP | `policy/decided` | 3 | destination 不在 scope |
| `SecretModeUnsupported` | secret PEP | `policy/decided` | 3 | ambient env 或 argv 注入 |
| `IsolationUnavailable` | Runtime dispatch | `policy/decided` | 3 | 评测需要的 profile 不可用 |
| `EvalIsolationBreach` | Runtime dispatch | `security/detected` | 3 | 容器看到 tests 或 sealed |
| `CapabilityUnavailable` | Kernel admission | `adapter/failed` | 5 | 能力未实现或平台不支持 |
| `UnsupportedEvent` | Kernel | `security/detected` | 5 | 未知事件或低 envelope |
| `SchemaTooNew` | Kernel | `none` | 5 | 旧二进制读新 schema |
| `StalePlan` | Kernel admission | `policy/decided` | 1 | `before_hash` 漂移 |
| `WriterBusy` | Kernel | `none` | 1 | 第二个 writer |
| `MissingContent` | Kernel | `none` | 1 | 事件引用的 CAS 缺失 |
| `ProtocolMajorMismatch` | Adapter boundary | `adapter/failed` | 2 | initialize major 不等 |
| `UnknownRequiredCapability` | Adapter boundary | `adapter/failed` | 2 | require 未满足 |
| `AlreadyInitialized` | Adapter boundary | `adapter/failed` | 2 | 重复 initialize |
| `NotInitialized` | Adapter boundary | `adapter/failed` | 2 | 未 initialize |
| `PairingThresholdViolation` | Evaluator | `eval/invalidated` | 5 | pairing 低于阈值 |
| `InvalidConclusionCombination` | Evaluator | `eval/invalidated` | 1 | direction 与 decision 组合非法 |
| `ContractPapMismatch` | Evaluator | `eval/invalidated` | 1 | report/contract/PAP 哈希不等 |
| `PapAmendmentRequiresNewContract` | Kernel | `pap/amended` | 1 | 改分析字段未建新契约 |
| `JudgeAuthorityViolation` | Evaluator | `eval/invalidated` | 1 | advisory judge 影响 verdict |
| `AttributionNotOwnedByM2` | Evaluator | `eval/invalidated` | 1 | M2 报告填真实 attribution verdict |
| `UsageUnknownAsZero` | Evaluator | `eval/invalidated` | 1 | usage unknown 写 0 |
| `CostUnaccountedAsZero` | Evaluator | `eval/invalidated` | 1 | cost unaccounted 写 0 |
| `NoFallbackViolation` | Model gateway | `policy/decided` | 3 | 尝试 fallback |
| `SchemaInvalid` | Kernel | `none` | 1 | JSON Schema 校验失败 |
| `ManifestIncomplete` | Kernel | `none` | 1 | M2 对象 manifest 缺项 |

- 退出码沿用 M1 语义：0 成功、1 一般失败或校验失败、2 协议或用法、3 策略或安全、4 审批、5 能力不可用、130 中断、143 终止。M2 不改既有含义，只补映射。
- 每条负例必须在测试里断言声明的 code 与事件；只写 message 不写 code 视为未通过。
- `DenialCode` registry 是机器可读的 `denial_codes.json`，每行生成 JSON Schema 的 `reason_code` enum 与 CLI 退出码映射；`event_registry` 的 `policy/decided` 与 `security/detected` 必须引用该 enum，禁止自由文本 `reason_code`，`PolicyDecision.reason_code` 只能取表内值。

### 7.7 事件命名唯一映射

Kernel 事件统一 `family/verb`，wire 通知统一 `family.verb`；同一概念在 wire 与 Kernel 各只有一个名字，禁止把 dotted wire 名当 Kernel 事件名，也禁止给同一 Kernel 概念起两个名字。

| 来源名（wire 或内部） | 方向 | Kernel 事件 | 备注 |
|---|---|---|---|
| `adapter.negotiated` | Adapter → Kernel | `adapter/negotiated` | 协商成功 |
| `adapter.capability_drift` | Adapter → Kernel | `adapter/capability_drift` | 声明漂移 |
| `adapter.failed` | Adapter → Kernel | `adapter/failed` | 初始化或运行失败 |
| `event.batch` | Adapter → Kernel | `trace/event`（逐条） | 批量帧不单独入库 |
| `event.gap` | Adapter → Kernel | `trace/gap` | 显式缺口 |
| `trace.parse_error` | Adapter → Kernel | `trace/parse_error` | 解码失败 |
| `canary.reported` | Adapter → Kernel | `canary/reported` | 正负 canary |
| `approval.requested` | Adapter → Kernel | `approval/requested` | 请求审批 |
| `approval.decide` | Kernel → Adapter | `approval/decided` | 回传 decision，不落 Adapter 事件 |
| `approval.cancelled` | Adapter → Kernel | `approval/cancelled` | 崩溃或取消 |
| `approval.expired` | Kernel 内部 | `approval/expired` | 内部名只作来源，Kernel 事件只写 slash 形式 |
| `install.*` | installer → Kernel 内部命令 | `install/started`、`install/progress`、`install/completed`、`install/failed`、`install/rolled_back`、`install/recovered` | Adapter 不得发送 |
| `security.detected` | Kernel 内部 | `security/detected` | 唯一名；`security.event` 不是别名 |

- `install/*` 的 writer 只有 Kernel/installer；Adapter 发送任何 `install.*` 直接 `AdapterAuthorityViolation`，并记 security event。
- 事件 registry 每条登记 `event_type`、`family`、`payload_version`、`min_envelope`、`effect`、`scope`；新增事件先登记再写，未知或低 envelope 返回 `UnsupportedEvent`。

### 7.8 安全负例

| 负例 | 期望 typed denial |
|---|---|
| 无 Grant 执行 Adapter 介导副作用 | `PolicyDenied` |
| Grant 过期 | `GrantExpired` |
| 错 action_digest | `GrantMismatch` |
| 重放已消费 Grant | `GrantReplay` |
| Adapter 自行 mint 或扩大 Grant | `ApprovalAuthorityViolation` |
| 模型或 Agent 作为 principal | `InvalidPrincipal` |
| headless ask 无 answerer | `ApprovalUnavailable` 加退出码 4 |
| 宿主 allow 修改 updatedInput | 重算 digest 并 deny 或要求新 Grant |
| sandbox 仅 claimed 却承载 A2 | `SandboxUnavailable` |
| 无 netns 却 external_send | `NetworkEnforcementUnavailable` |
| secret 命中日志或事件 | `security/detected` 并拒绝写入 |
| sealed 越 allowlist | `SealedAccessDenied` 加 UNSCORED |
| 单用户伪装团队 quorum | `ApprovalUnavailable` |
| 未知 capability | `PolicyDenied` |
| obligation 无 enforcer | `ObligationUnenforced` |
| Adapter 发送 install.* | `AdapterAuthorityViolation` |
| 评测容器看到 tests | `EvalIsolationBreach` 加 UNSCORED |

- M2 验收只要求上述负例在本机可执行并可重复；未执行的负例必须标 `not-run`，不得写成 pass。
- M2a 的 Grant 负例是 `GrantVerifier` 纯函数测试，不得声称运行时已阻止副作用；运行时阻止在 M2x。

## 8. 事件、投影与 digest

### 8.1 M2 事件族

M2 新增事件族：`adapter/negotiated`、`adapter/capability_drift`、`adapter/failed`、`trace/event`、`trace/gap`、`trace/parse_error`、`canary/reported`、`install/started`、`install/progress`、`install/completed`、`install/failed`、`install/rolled_back`、`install/recovered`、`eval/contracted`、`eval/started`、`eval/trial_recorded`、`eval/aggregated`、`eval/report_sealed`、`eval/invalidated`、`eval/aborted`、`eval/superseded`、`pap/frozen`、`pap/amended`、`pap/superseded`、`approval/requested`、`approval/decided`、`approval/expired`、`approval/cancelled`、`approval/grant_issued`、`policy/decided`、`security/detected`、`secret/leased`、`secret/denied`。

- `approval/grant_consumed`、`approval/grant_expired`、`approval/revoked` 的运行时事件登记在 registry，但 M2a 不写；M2x 启用。
- `exposure/*` 不新增事件，由 eval 事件投影；`gate/decided` 是 M3 对象，不在 M2 registry。
- `rsi/*`、`monitor/*`、`admission/*` 是 M3，不在 M2 registry。

### 8.2 单一 writer 与 install.* 归属

- `adapter/*`、`trace/*`、`canary/reported` 由 Adapter 产生，Kernel 校验后写；`approval/requested`、`approval/cancelled` 由 Adapter 产生；`approval/decided`、`approval/expired`、`approval/grant_issued` 由 Kernel 写。
- `install/*` 只由 Kernel/installer 写；Adapter 没有 install 事件 writer 权限，TraceEvent 也没有 `install.*` kind。
- `eval/*` 由 Evaluator 通过 Kernel 命令写；`pap/*` 由 Kernel 写；`policy/decided` 与 `security/detected` 由 Kernel 写。
- 同一状态不允许两个 writer；发现双写返回 `SingleWriterViolation`。

### 8.3 PROJECTED_TABLES

M1 的投影表基础上增加：`task_cards`、`eval_contracts`、`paps`、`split_manifests`、`exposure_ledger`、`sealed_allowlists`、`sealed_access_records`、`evals`、`eval_reports`、`approvals`、`approval_decisions`、`approval_grants`、`policy_decisions`、`adapter_negotiations`、`capability_entries`、`canary_reports`、`install_bundles`、`install_ledgers`、`tool_pairings`、`trace_events`、`secret_refs`、`secret_grants`、`secret_leases`、`isolation_profiles`、`eval_execution_profiles`、`adapter_sandbox_profiles`、`pep_registry`、`conformance_reports`。

- `PROJECTED_TABLES` 是单一来源；每张表必须有 `state_digest_v3` 输入域、reset 规则与迁移测试。
- `trace_events` 是投影，不是事件日志的替代；`Event` 仍是唯一权威。
- 控制表不设 digest 例外；`capability_entries`、`adapter_negotiations`、`install_ledgers`、`approvals` 必须进 digest，因为重放等价性依赖它们。

### 8.4 state_digest_v3

`state_digest_v3` 覆盖上述全部投影表、`PROJECTOR_VERSION` 与 envelope 分布；orphan 与 exclude 规则在 M2.0 冻结。

- digest 输入是每张表的规范化行集合，按主键排序，行内字段用 ORSI-CANON-1；不包含 `observed_at`、`expires_at` 等易变元数据，除非它们改变状态语义。
- fresh 与 upgraded 的 `state_digest_v3` 必须相等；不等即 K1。
- `SchemaTooNew`、`UnsupportedEvent`、`MissingContent` 不改变 digest；非法边与投影失败必须回滚事务，不留下半状态。

### 8.5 CAS 与 payload

CAS 规则沿用 M1：超过 64 KiB 的 payload 先 `put_stream` 并 fsync，再在 SQLite 事务写 `payload_ref`、`payload_sha256`、`payload_size`；事件 hash 覆盖 digest、size、media_type，不覆盖字节；事件已提交而 CAS 缺失返回 `MissingContent`。

- `report_core`、`contract`、`PAP`、`manifest` 都先写 CAS 再提交事件；事件只带 ref 与 digest。
- `signature` 覆盖 `report_sha256`；M2 只能 `self_attested`，不写 `tamper-evident`。
- orphan CAS 由 doctor 报告，不自动删除；`MissingContent` 在 replay/verify 时 fail-closed。

## 9. 退出验收

### 9.1 门清单

| 门 | 内容 | 归属 | 失败后果 |
|---|---|---|---|
| G-M0 版本与迁移 | v2 到 v3 迁移、4 kill 点、fresh 与 upgraded fingerprint 相等、`SchemaTooNew`、`state_digest_v3` | M2.0 | 停止 M2，不发布 v3 |
| G-M1 传输 | response 与 notification 解复用、describe 为子集、shutdown 读响应、`env_clear`、stderr 有界、fd 白名单 | M2.0 | 事件流不启动 |
| G-M2 协商与 C0/C1 | initialize 正负例、declared/observed/verified 分离、layered capability digest、真实宿主 L1 正 canary | M2.1 | `M2-protocol` 不退出 |
| G-M3 事件归一 | raw 加 normalized golden 20 份、dedup、native_seq、gap、resume 双跑、delta_authority | M2.2 | `M2-protocol` 不退出 |
| G-M4 InstallLedger 与 canary | apply 顺序、单宿主失败回滚、install.recover、uninstall、正负 canary、kill -9 | M2.5 | `M2-protocol` 不退出 |
| G-M5a 评测对象 | 10 类 schema 冻结、manifest 完整、contract/report digest 可重算 | M2.3 | `M2-protocol` 不退出 |
| G-M5b 宿主对象 | 8 类 schema 冻结、writer/event/state/digest 齐 | M2.3 | `M2-protocol` 不退出 |
| G-M5c 审批/策略/安全对象 | 12 类 schema 冻结、manifest 完整 | M2.3 | `M2-protocol` 不退出 |
| G-M5d typed denial 与 GrantVerifier | 17 条负例全执行、每条断言 code 与事件、GrantVerifier 拒绝过期/重放/错 digest | M2.3 | `M2-protocol` 不退出 |
| G-M6a 任务准入 | 10 条 3/5/2、oracle/nop、license、contamination、task_kind、isolation profile | M2.4 | `M2-instrument` 不退出 |
| G-M6b sealed 最小集 | allowlist、access record、路径不可见、nonce、convention 标签 | M2.4 | `M2-instrument` 不退出 |
| G-M6c baseline 与 coverage | baseline 可重复或 flip 披露、coverage/UNSCORED/missing 机械规则 | M2.4 | `M2-instrument` 不退出 |
| G-M7 verifier 与 judge | separate verifier、清空目录、reward fail-closed、judge advisory 与 health breaker | M2.3/M2.4 | `M2-instrument` 不退出 |
| G-M9-C live provider | 固定 revision/endpoint/tokenizer/system_fingerprint、no_fallback、usage/cost、预算 | M2.5 | 只能 `M2-instrument`，不得 `M2-full` |
| G-M10 报告与结论 | sealed、digest 可校验、direction/decision 词表与 9 组合、不写统计显著 | M2.3 | `M2-protocol` 不退出 |
| G-M8 sealed 执行层 | mount namespace、独立 store/key、canary sealed task、mount evidence | M2x | 不计入 M2 |
| G-M11 Grant 消费 | 单次消费、过期、重放、跨 revision、撤销 | M2x | 不计入 M2 |
| G-M12 四 PEP typed denial | Kernel/Runtime/Adapter/secret+network 四 PEP | M2x | 不计入 M2 |
| G-M13 broker_egress | SecretBroker 的 broker_egress 与 delegated_token | M2x | 不计入 M2 |
| G-M14 Verified sandbox | 至少一个 backend 的 V1-V4 与命名负例 | M2x | 不计入 M2 |

### 9.2 退出标签

- `M2-protocol`：G-M0 到 G-M5d、G-M7 的协议部分、G-M10 全部通过。只证明协议、对象与报告可校验，不证明任务池或 live provider。
- `M2-instrument`：在 `M2-protocol` 之上，G-M6a、G-M6b、G-M6c 与 G-M7 全部通过，且 G-M9-C 为 `pass` 或 `blocked`。`blocked` 时只允许 cassette `replay_only`，不得写效应字段。
- `M2-full`：在 `M2-instrument` 之上，G-M9-C 为 `pass`，且 live provider 的 usage 与 cost 语义通过。只有 `M2-full` 可以声称 live 评测。
- 任何门缺失只能停在对应级别，不得用“10 条基线可重复”替代对象冻结、canary、未知事件 fail-closed 或报告可校验。
- M2 退出不得写统计显著或能力提升；`direction` 只作方向性结论。

### 9.3 G-M9-C 的三种状态

| 状态 | 条件 | 允许的声明 |
|---|---|---|
| `pass` | key 经 fd/file 注入、固定字段全、no_fallback、usage/cost 语义通过、预算已批准 | live provider 已接，可写 `M2-full` |
| `blocked` | 无 key、key 不可用、预算未批准或安全负例未过 | 只能 `M2-instrument`；cassette `replay_only`；不得写 live 证据 |
| `not_applicable` | 只跑 fixture/对象冻结，不跑任何模型 | 只能 `M2-protocol`；不得写任务池结论 |

- `blocked` 不是失败，也不是通过；它必须在 exit review 记录原因、owner 与解除条件。
- `not_applicable` 只允许在对象冻结与 fixture 检查中使用；以 `M2-protocol` 退出时，G-M9-C 记 `not_applicable` 并注明未跑模型，不得写任务池或 live 结论。

### 9.4 测试矩阵

| 层 | 测试 | 数量或范围 | 证据 |
|---|---|---|---|
| 单元 | ORSI-CANON-1 向量、schema、状态机、GrantVerifier、coverage、direction/decision 组合 | 每类至少 1 组，组合 9 种全覆盖 | Rust 与 TS 双跑 |
| 迁移 | fresh v3、v2→v3、4 kill 点、fingerprint 相等、SchemaTooNew | 4 kill 点加 2 条路径 | 迁移日志与 digest |
| 传输 | 解复用、ack、fetch、背压、慢消费者、断连重放、通知插入 | 8 类 | golden 与故障注入 |
| 宿主 | C0/C1、raw/normalized golden 20 份、FillRate、pairing 阈值、all-gap 负例 | 20 份 golden 加 10 会话 | manifest 与脚本输出 |
| 安装 | apply 幂等、失败逆序回滚、install.recover、uninstall 哈希守卫 | 每类 1 组 | ledger 与 receipt |
| 评测 | oracle/nop、baseline 3 次、coverage 0/1/10%、sealed 路径扫描、judge advisory | 10 条池加负例 | EvalReport 与 security event |
| 安全 | 17 条负例、secret 不落盘、Grant 伪造、install.* 伪造 | 17 条 | typed denial 与事件 |
| 报告 | contract/report digest 独立重算、PAP amended/superseded、9 组合 | 全部 | Verifier 输出 |

- 测试未执行必须写 `not-run`；仓库里的测试清单不是已通过证据。
- M0 的 161 项已于 2026-11-05 用 `~/.cargo/bin/cargo test --workspace --offline` 复跑通过；M2 代码尚未存在，本文所有测试数量是计划，不是执行结果。

### 9.5 Exit review 清单

- 版本：`db_schema v3`、`projection v3`、`state_digest v3` 已冻结；M3 规格已是 v4；M1 v1/v2 哈希域未变。
- 对象：30 类 manifest 完整；schema、writer、event、state、digest 五件齐。
- 宿主：真实宿主 L1 正 canary 通过；10 会话 FillRate 达标；all-gap adapter 被拒。
- 评测：10 条池准入、oracle/nop、baseline、coverage、sealed 最小集、judge advisory 全部有证据。
- 报告：`direction` 与 `decision` 两字段、9 组合、attribution 占位、digest 可独立重算。
- 安全：17 条负例全执行；未执行标 `not-run`；M2a 不声称运行时强制。
- 退出标签：`M2-protocol`、`M2-instrument` 或 `M2-full`；G-M9-C 状态与原因；Owner 与 exit reviewer 签署。

## 10. 风险、反模式、开放问题与证据

### 10.1 主要风险

- schema v3 与 M3 v4 的边界如果不同批修订，fresh/upgraded fingerprint、`SchemaTooNew` 与重放等价性会冲突；ADR-M2-1 是 blocking，M3 规格必须与本文同批改。
- 两套结论词表如果继续共用，G-M10 与 M3 Gate 会互相打架；`direction` 与 `decision` 必须分字段，并覆盖 9 种组合。
- 运行矩阵如果按“全 10 条乘多臂”写，预算、coverage、expected_trials 与有效 n 会算不平；35/45 加 6 anchor 是唯一 M2 口径。
- 规范化如果继续叫 RFC 8785 却做 NFC 与自定义浮点，跨语言 digest 与 Grant 绑定会分叉；ORSI-CANON-1 必须与 M0 的整数限制一致。
- 评测容器如果没有 verified backend，10 条池不得准入；用宿主内部执行冒充 ORSI 强制会把 observe 写成 enforce。
- Live provider 如果没有 fd/file 凭据路径，M2a 的安全门与 G-M9 会互斥；无 key 时必须诚实标 `blocked`。
- judge 如果没有 gold set 却影响 verdict，会把 false accept 写成确认；M2 只允许 advisory。
- sealed 如果只有 allowlist 没有 mount 隔离，agent 可能读到 sealed 内容；M2 只作泄漏检查，不作效应估计。
- InstallLedger 的 `rolled_back` 与“rollback 归 M4”如果不区分，实现者会按安全表省略单宿主回滚；本文明确单宿主回滚在 M2.5。
- 审批如果没有 daemon 却承诺 headless 异步，CLI 退出后无人应答；M2 只支持同步 CLI 与 preauthorized grant。
- 30 类对象如果没有 manifest，G-M5 无法机械核验；manifest 必须逐类登记 schema、writer、event、state、digest。
- FillRate 如果没有字段清单与分母，两个实现者会算出不同结果；§4.12 是唯一口径。

### 10.2 避免

- 不要把宿主产品版本当协议版本，或把产品版本当能力证明；protocol major、capability_version、event dialect 版本与 session format 版本必须分开。
- 不要用 manifest 自报的布尔或 `BTreeMap` 当 capability；declared 只用于生成 plan，不能用于 apply 或已强制声明。
- 不要把 fixture 或 `orsi-adapter-fixture` 当真实宿主；fixture 最多证明 C0 与 C1，不能替代 live 会话与 canary。
- 不要要求 describe 的 capabilities 键集合与 manifest 完全相等；正确口径是 declared 是 manifest 子集，observed 与 verified 另算。
- 不要把 `event.batch` 直接塞进 M0 的 `wait_response`；它会对 id 不匹配的消息直接 continue，静默丢弃通知。
- 不要把 delta 当 final，或对 `non_authoritative` 方言做拼接一致性检查；Codex PlanDelta 与 DSH compacted 不保证拼接等于 final。
- 不要把 `session_id` 当 `run_id`；session 跨多轮与 resume 不变，run 是执行边界，混用会合并重试与 resume。
- 不要 resume 重复计数；必须标 `origin.replay`，按 native id 与 `dedup_key` 对齐，不重复计 usage 与预算。
- 不要无 `tool_use_id` 时伪造配对或合成 `tool_result`；只能写显式 gap。
- 不要把宿主 allow 当 ORSI Grant，或让 Adapter mint 与扩大 Grant；宿主 allow 只记 `host_native` evidence，双闸任一 deny 即 deny。
- 不要对 Claude `updatedInput`/`updatedPermissions`、Codex `AcceptForSession`/execpolicy amendment 不重算 `action_digest` 就放行。
- 不要用退出码或 stderr 关键词证明 install 成功或 canary 通过；只能记 `claimed`，`verified` 需要正负 canary 与 nonce 回显。
- 不要声称 InstallLedger 零残留；shared 与 external 残留必须登记 `residuals` 与 `purge_after`，zero-residue 只能收窄到 ORSI-owned whole 文件与 config pointer。
- 不要直接继承全部环境变量并以 stderr inherit 启动 Adapter；必须 `env_clear`、fd 白名单、stderr 有界脱敏、secret 走 fd 或 0600 文件。
- 不要在 macOS sandbox-exec 或 DirectProcess 上写 Verified；没有 bwrap 或等价 backend 与命名负例时只能 `claimed` 或 `partial`。
- 不要把 canary 当行为效应证据；canary 只证明加载与触发，C4 行为评测才是 EvalContract 证据。
- 不要在 gate 等于 5 时声称 34pp MDE 或统计显著；34pp 只在 n 等于 10 成立，gate 等于 5 约 58pp，最小 p 等于 0.0625。
- 不要用 verifier 脚本退出码判分，或只删 reward 文件就认为 verifier 目录干净；必须清空整个工作目录并按 `reward_path` 与 `reward_schema` 解析。
- 不要让 judge 失败进候选失败分母，或让 judge 单独触发 FAIL 与 ASSET_EFFECT；judge 只产生 advisory。
- 不要把 UNSCORED 写成 FAIL，或把 missing trial 无条件记 0；missing 只在 coverage 大于等于 `partial_floor` 时按固定分母记 0。
- 不要在 EvalContract 与 PAP 两处双写 alpha、MDE、stopping_rule；PAP 是唯一家，EvalContract 只存引用与 digest。
- 不要为了把 `eval_id` 与 `contract_id` 放进信封而升 envelope v3；这会让 M1 的 v1 golden 与 v2 双哈希域失效。
- 不要让 M2 与 M3 共用 schema v3；M2 必须占 v3，M3 必须改为 v4。
- 不要先跑 10 条池再补 TaskCard、EvalContract、PAP；任何契约与 PAP 必须先冻结再 dry-run 与正式 run。
- 不要用公开 golden 或 ReviewBench 的公开 manifest 当 sealed；sealed 需要 allowlist、记录与路径不可见，verified 还要 mount 与 store。
- 不要把 M2a 的可观测写成 M2 已强制；Grant 消费、PEP typed denial 与 Verified sandbox 未完成时只能写 `CapabilityUnavailable` 或 `partial`。
- 不要无 key custody 却把签名 Grant 或 EvalReport 写成 tamper-evident 或第三方可验证；M2 只能 `self_attested`。
- 不要单用户却伪装团队 quorum 或 SoD；单用户只有一个 human principal，团队审批必须返回 `ApprovalUnavailable`。
- 不要把 Incident、TransferReport、多智能体、跨宿主分发、InstallLedger 全量塞进 M2；这些属于 M3、M4 或 M2x。
- 不要把 `direction` 与 `decision` 合成一个三值字段；两套词表必须有独立字段、合法组合与映射。
- 不要用 `all-gap` adapter 通过 pairing 门；tool family 的 paired 下限是 0.90。
- 不要在没有 10 会话 manifest 的情况下报 FillRate；分母与字段清单必须可复算。

### 10.3 开放问题

已裁决，不再开放：M2 占 schema v3、M3 改 v4；Event 信封保持 v2；direction/decision 分字段；M2 与 M2x 分界；M2 不做 daemon；M2 的 judge 只做 advisory；M2 的 sealed 只到 convention。

仍开放，且必须标 blocking 或 non-blocking：

- 事件归一的最终责任在 Adapter 还是 Kernel mapping registry；Adapter 带 `mapping_version` 做映射并保留 `raw_ref` 是否足以防止适配器说谎，还是必须再建 Kernel 侧 registry 做二次校验。（ADR-M2-3，blocking）
- `event.batch` 与 `events.fetch` 是二选一还是并存；若并存，0.1 客户端的 dual-accept 期限多长，0.1 fixture 是否长期只读保留。（ADR-M2-4，blocking）
- 无原生 id 的流如何生成稳定 ordinal；Claude `stream_event`、Codex exec item、Harbor 重写快照的 cursor 持久化与崩溃后重放一致性由谁验证。（ADR-M2-5，blocking）
- Claude 官方 2.1.311 的真实事件集与 `999.0.0-restored` 的 27 个事件差多少；二进制 33 个事件中 6 个未知 schema 何时补齐。（non-blocking，M2.2 前）
- Codex app-server 与 `exec --json` 的 item id 是否能跨方言对齐；19 个 ThreadItem 变体的 golden 由谁产出，PlanDelta 非权威是否只在注释中成立。（non-blocking，M2.2 前）
- DSH ACP 的 aborted、blocked、error 到 end_turn 的压平是否可接受；per-prompt 归属缺失与 `serverInfo 0.0.1` 是否需要在 M2 解决。（non-blocking，M2.2 前）
- InstallLedger 的 adopt、refcount、residual 对账与 rollback 冲突如何设计；M2 单宿主能否证明 M4 的跨宿主零残留。（non-blocking，M2.5 前）
- 负 canary 如何区分 ORSI-owned 残留与宿主缓存；Claude orphan 7 天、DSH node_modules 与 pnpm store、Codex `hooks.state` 是否都要用新 HOME 复测。（non-blocking，M2.5 前）
- 10 条池最终是真实用户任务还是 benchmark proxy；若用 proxy，4 Aider 加 2 到 3 Terminal-Bench 加 1 到 2 SWE-bench 加 1 BigCodeBench 的组合是否可接受。（blocking，M2.4 前）
- judge-human gold set 是否 M2x 必做；若不做，FAR 与 FRR 与 kappa 留到 P2 是否会让 JudgeSpec 只有可追溯而没有可验证。（non-blocking，M2x 前）
- approval bridge 的载体是否在 M2x 交付 daemon；control-plane 研究把 daemon 改为 M2 必须交付，但本规格裁决 M2 不做 daemon，M2x 若要做得先写 scope-change。（non-blocking，M2x 前）
- Verified sandbox 的平台与 backend 从哪来；本机无 bwrap，是否需要在 Linux CI 或容器环境完成 12 类逃逸与 6 sink secret 的命名负例。（blocking for M2x，M2x 前）
- live provider 的 key 所有权与费用模型；用户自有模型 key 加独立 judge key、只以 SecretRef 与 Lease 进入事件，是否足以通过 M2x 安全门。（blocking for M2x，M2x 前）
- `SealedAccessRecord` 的 approver 模型；M2 冻结 `access_id`、`mount_evidence` 与 `violation` 三组字段，approver 是否只允许 human principal。（blocking，M2.4 前）
- ORSI-CANON-1 是否回溯替换其他研究文档（distribution、model gateway、replay、plan execution）中的 JCS 表述；本文与评测研究、M1 规格已同批改，M0 事件哈希域不动。（non-blocking，M2.0 前）
- M2x 的 owner、预算与 exit reviewer 尚未指定；M2x 启动前必须补齐。（blocking for M2x，M2x 前）

### 10.4 证据缺口

- not-found：仓库没有 M2 实现；`packages/` 只有 M0 的 `orsi-core`、`orsi-cli` 与 `orsi-adapter-fixture`，没有 M2 对象、表、投影、事件或测试。
- not-found：未运行任何宿主 CLI，未安装任何插件，未做 canary；Claude、Codex、DSH 的行为全部来自静态源码阅读，M2 没有 live 证据。
- not-found：Claude 证据来自 `999.0.0-restored` 还原源码，不是官方 2.1.311；二进制 33 个事件、还原源码 27 个，6 个新事件 schema 未完全掌握。
- not-found：Codex app-server 与 `exec --json` 的 item id 是否可跨方言对齐未验证；19 个 ThreadItem 变体没有 golden fixture。
- not-found：DSH ACP 的 aborted、blocked、error 到 end_turn 只读 codec，未实测；per-prompt 归属缺失与 `serverInfo` 固定 0.0.1 未解决。
- not-found：没有 raw 加 normalized 双份 golden、`mapping_version` 迁移测试、`trace/gap`、背压、断连重放与慢消费者真实回放。
- not-found：没有 ApprovalRequest、Decision、Grant、PolicyDecision、PEP、SecretBroker、网络策略的实现或测试；M2a 只有 schema 与 `GrantVerifier` 计划。
- not-found：本环境未找到 bwrap，只观测到 `/usr/bin/sandbox-exec`；12 类逃逸、6 sink secret、negative canary 5/5 都没有实测，Verified sandbox 无法在本机成立。
- not-found：没有 10 条任务池、TaskCard、oracle 与 nop patch、hidden test digest、LICENSE 与 `SOURCES.md`；10 条是真实任务还是 benchmark proxy 未裁决。
- not-found：没有 live provider adapter、API key、usage 与 cost 样本、cassette；M1 BudgetAuthority 只支持 Tokens 与 WallMs，USD 成本不可核。
- not-found：没有 judge-human gold set、FAR 与 FRR 与 kappa、cross-judge 一致率、`parse_fail` 与 `abstain` 实测；JudgeSpec 只有字段设计。
- not-found：没有 sealed 执行层；allowlist、mount namespace、独立 key store、canary sealed task 与 ExposureLedger 都未实现。
- not-found：没有 ORSI-CANON-1 的 Rust/TS 双实现向量；M0 只有 M0 的整数 canonical JSON 单测。
- not-found：没有实测 `sd_diff`、ICC、flip rate、任务级方差与 contamination rate；58pp 与 83pp 是解析候选，不是 ORSI 测量。
- not-found：没有 M2 的 owner、预算、exit review 与 security reviewer；M2.0 到 M2.5 是候选里程碑，不是已批准排期。
- not-found：Harbor dataset 的 license 未逐题审计；EvoAgentBench README 写 Apache-2.0 而 LICENSE 与 SOURCES 写 MIT，RSIGym 是 CC BY-NC 而 SOURCES 标 NOASSERTION。
- not-found：没有真实 Claude 2.1.311 的 10 会话 FillRate 报告，也没有 tool pairing 配对率、approval observe 或 adapter kill -9 证据。
- doc-conflict：M3 规格原先把 schema v3 预留给 RSI 表；本文裁决 M2 v3、M3 v4，已同批修改 M3 规格。
- doc-conflict：评测研究原文把规范化写成 RFC 8785 JCS 加 NFC；本文裁决 ORSI-CANON-1，已同批修改评测研究。

### 10.5 来源

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| M2 范围、四层架构、P0 顺序 | [架构 v1](2026-11-01-orsi-architecture-v1.md):252-258 | ORSI 文档 |
| M1 合同、事件 v2、schema v2、I0/I1 与无 daemon | [M1 规格](2026-11-03-m1-runtime-implementation.md):16,30,302,505-520,566,595 | ORSI 文档 |
| M3 对象、依赖与 schema v4 | [M3 规格](2026-11-04-m3-rsi-loop-implementation.md):13-14,28-29,52,83,160-171 | ORSI 文档 |
| TaskCard、EvalContract、PAP、EvalReport、MDE、sealed | [评测与基准设计](../research/2026-11-03-evaluation-benchmark-design.md):94-142,146-190,202-220,244,289 | ORSI 文档 |
| Host Adapter 0.2、方言、C0-C4、InstallLedger | [Host Adapter 协议](../research/2026-11-02-host-adapter-protocol.md):100-160 | ORSI 文档 |
| 沙箱、凭据、网络、审批 | [工具运行时与安全](../research/2026-11-02-tool-runtime-security.md):100-150 | ORSI 文档 |
| 审批三对象、daemon、退出码 | [控制面与产品表面](../research/2026-11-02-control-plane-surfaces.md):95-120 | ORSI 文档 |
| 单 PDP、PolicyDecision、SecretBroker | [安全与治理](../research/2026-11-03-security-governance.md):95-130 | ORSI 文档 |
| schema 迁移、备份、fingerprint | [存储与数据生命周期](../research/2026-11-02-storage-durability-lifecycle.md):90-140 | ORSI 文档 |
| 参考实现与许可证 | [参考项目来源](../../参考项目/SOURCES.md) | 外部事实 |

## 11. 适用边界

- 本文是实施规格，不是已实现能力；M2 的对象、表、事件、阈值与测试都是候选，落地前需 ADR-M2-1 到 ADR-M2-12 的 blocking 签署。
- 未运行 Claude、Codex、DSH、Harbor、Aider、SWE-bench 或任何 live provider；所有宿主行为是静态阅读，所有统计数字是解析候选，不是 ORSI 测量。
- M2 只覆盖外部宿主观测、评测仪器、10 条池与报告；M2x 的 Grant 消费、四 PEP、Verified sandbox、network 与 sealed 强制不在本文范围，未完成时只能标 `CapabilityUnavailable` 或 `partial`。
- M2 的 10 条池只作方向性结论；P1 不设 p 门槛，不写统计显著，不写小于 20 到 30pp 的提升；P2 或独立 confirmation 才能做统计声明。
- M2 的签名、Grant、EvalReport 只能 `self_attested`；没有 key custody、外部锚、团队 quorum 与 OS 级强制时，不得声称 tamper-evident、第三方可验证或 fail-closed 安全门。
- M2 在 macOS 只能到 sealed `convention` 与通用 sandbox `claimed/partial`；`verified` 需要 Linux 或容器 backend 的命名负例，不能把 M1 的 Partial 追溯改写。
- 本文与 [M1 规格](2026-11-03-m1-runtime-implementation.md)、[M3 规格](2026-11-04-m3-rsi-loop-implementation.md)、[架构 v1](2026-11-01-orsi-architecture-v1.md) 同批维护；schema 版本、方向词表、运行矩阵、canonicalization 与 M2/M2x 分界以本文为准。
- 参考项目与第三方资料许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。