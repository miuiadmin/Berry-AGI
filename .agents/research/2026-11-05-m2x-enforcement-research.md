# M2x 强制执行：Grant 消费、四 PEP、SecretBroker、Verified sandbox 与 network/sealed

Type: survey
Status: current
Updated: 2026-11-05

一句话说明：把 M2a 已冻结的安全对象从“可观测、可签发、可纯函数校验”推进到“Kernel 单次消费、四 PEP typed denial、broker_egress、至少一个 Verified backend、OS 层 network deny 与 sealed mount/store”，并明确每一步的强制边界、平台矩阵、负例与不可承诺项；本文是候选协议，不是 M2x 实现。

## 0. 结论摘要

- M2x 是 M2a 之后的独立强制执行阶段，不是 M2 的子阶段，不在 90 天承诺内。M2x 启动前必须写 scope-change note、更新架构 v1 §14 与 M3 依赖矩阵、指定 M2x 专属 owner/security reviewer/exit reviewer。
- **阶段模型必须拆开**：GrantV2、PrincipalV1、`attempt_id`/`decision_digest`、ADR-M2-7（Grant schema）、ADR-M2-9（sandbox platform matrix）、denial registry、PepReceipt schema 属于 **M2.0 前的裁决门**，不是 M2x.0 之后才签；M2x.0 只消费这些已签裁决，做实现前的 scope/owner/threat-model/矩阵冻结。否则 M2a 的 schema 冻结与 M2x 的 GrantV2 会互斥。
- **M2a/M2x 边界按 M2 计划逐项对齐**：
  - M2a 已有：0600 文件/fd lease、`iso-eval-container-v1` 的 eval container verified、eval/verifier `network=none`、最小独立 sealed store、GrantVerifier 纯函数、12 类安全对象 schema。
  - M2x 新增：Grant 单次消费、Kernel/Runtime/Adapter/secret-network 四 PEP 运行时 typed denial、broker_egress（fd/file 不是新交付）、通用 Adapter 的 Verified backend（`G-M14`，与 eval container `G-M6a` 分开）、OS 层 network deny、sealed mount namespace/key/canary。
- **schema 版本必须裁决**：M2x 新增 GrantV2 字段、PepReceipt、revocation registry 与新事件，不能继续用 M2 的 `db_schema v3` 而不升版本。候选是 M2x=`v4`、M3 顺延 `v5`；在 ADR 冻结前，M2x 不得新增持久表或写 GrantV2 字段。当前 M3 规格仍写 v4，这是必须在 M2x.0 前解决的冲突。
- **宿主 allow 只是 `host_native` evidence，不是 Grant**：没有宿主签名/attestation 时，Kernel 无法区分真实 allow 与伪造的合法形状；A-04 只能做结构不一致/counter/canary 检测，不能写 typed denial，更不能把 host_native 当“已审批”。
- **SecretBroker 的 fd/file 把 value 放进 Adapter 地址空间**：只能记 `assurance=low/claimed`；broker_egress 只保证 value 不进入 Adapter 的正常数据流，不是同 UID 内存隔离。prompt/argv/log/CAS/telemetry/error 的输出边界没有 PEP，canary/scrub 是检测，不是阻止；S-02/S-03/SB-06 只能标 detection-only，G-M13 不能声称“6 sink zero-hit 已强制”。
- **Verified 是四元组**：backend × profile × host version × 命名负例集；probe、退出码、stderr、tag、inspect、宿主自报只能 claimed。至少一个 Linux backend（bwrap+Landlock+seccomp 或 Docker/Podman）可 verified；macOS 原生只能 legacy/partial/convention，Windows 显式 unsupported。
- **network deny 只按 IP 栈证明不够**：Docker `--network none` 只创建 loopback，挂载卷上的 pathname Unix socket 仍可外泄；LX-C 的 V 单元格必须标 “IP only”，并加 UDS/seccomp/Landlock ABI 负例。gVisor/Kata/Firecracker 的文档是 vendor 文档，不是独立验证。
- **sealed mount namespace 不是同 UID 隔离边界**：`/proc/<pid>/root`、ptrace/process_vm_readv、继承 fd、bind mount/shared propagation、key 内存读取都要进负例；通过前 sealed 只能 partial；key 在 verifier 进程不等于 key custody。
- **测试矩阵必须可执行**：G-01/G-04..G-06 依赖 Kernel admission，不能在 M2x.1 就要求；G-10 的 epoch 必须锚定库外；G-11 nonce 只用于签发幂等，不是消费凭证；G-12 在 self_attested 下只能结构/claimed；R-03 需要 `IntentMissing` 或状态断言；所有 code/event/exit/receipt 以 `denial_codes.json` 为唯一来源。
- **声明模型**：每个安全声明必须写 `orsi_enforced | adapter_mediated | host_native_observe_only`，并带 backend/profile/host、证据等级与 residual；没有 key custody 不写 tamper-evident，没有 verified backend 不写 Verified，没有 M2x 实现不写“已阻止副作用”。
- 本文是候选协议与文档级事实，不是实现或实测；M2/M2x 代码不存在，所有 gate 都是待实现。

## 1. 材料与方法

- ORSI：M2 规格、M3 规格、M1 规格、架构 v1、安全治理、工具运行时安全、控制面、事故响应。
- 参考实现：Claude/Codex/DSH/pi 的 approval/permission/sandbox 代码；只读，不运行。
- 外部：Linux Landlock/seccomp/namespaces/cgroups/bwrap、Docker/Podman、gVisor、Firecracker、Kata、macOS Seatbelt/App Sandbox/Apple container、Windows Job Objects/AppContainer/Sandbox/containers、Vault/KMS/keychain/SPIFFE 官方文档。
- 证据等级：`code-confirmed`、`doc-confirmed`、`reference-code-confirmed`、`paper-reported`、`vendor-claim`、`inference`、`not-found`。
- 本机未安装 bwrap、Firecracker/Kata、gVisor；Apple container/Windows 未实测；平台矩阵的 V 单元格是 candidate，不是实测结果。

## 2. 阶段模型与 M2a/M2x 边界

### 2.1 两个前置裁决门

| 门 | 时点 | 内容 | 不做的后果 |
|---|---|---|---|
| M2.0-Pre | M2a schema 冻结前 | ADR-M2-7（GrantV2：decision_digest、attempt_id、generation/kernel_epoch、revision/tool/capability、profile 绑定、revocation_epoch、use_index；PrincipalV1）、ADR-M2-9（sandbox platform matrix）、ADR-M2-8（四 PEP，从 non-blocking 改 blocking）、denial_codes.json 扩展、PepReceipt schema、profile digest 规则 | M2a 冻结的 Grant 与 M2x 消费不一致；M3b 无法绑定 revision/tool/capability；M2x.0 再签已晚于 schema 冻结 |
| M2x.0 | M2a 之后、M2x 实现前 | scope-change note、M2x 专属 owner/security reviewer/exit reviewer、预算、threat-model-m2x.md、架构 v1 §14/M1/M3 更新、sandbox_matrix.json/VerifiedCellManifest schema、claim matrix、schema 版本 ADR | 无 owner/预算/评审；schema 版本冲突；声明矩阵缺失 |

- M2x.0 不重新签 ADR-M2-7/-9；它只消费 M2.0-Pre 的签署结果。若 M2.0-Pre 未签，M2x 不得开始。
- M2x 的 schema 版本候选是 `db_schema v4`/`projection v4`/`state_digest v4`，M3 顺延 `v5`；在 ADR 冻结前，M2x 不新增持久表，M3 仍按 v4 的旧文本视为未更新冲突。
- M2x 不是“校准阶段”；judge gold set/daemon 若保留，必须单列 gate 或移到 M4，不混进“强制执行”六项。

### 2.2 M2a 已有与 M2x 新增

| 能力 | M2a | M2x 新增 |
|---|---|---|
| Grant | 签发 + GrantVerifier 纯函数；不写 `grant_consumed` | Kernel 事务内单次消费、`(grant_id,use_index)` 唯一、revocation_epoch、跨 attempt/revision 绑定 |
| PEP | 只有 Kernel admission 的 schema/纯函数 | Kernel admission 强制点、Runtime dispatch、Adapter boundary、secret-network 四 PEP；PepReceipt |
| Secret | SecretRef + 0600 文件/fd lease；ambient 禁止 | broker_egress、delegated_token（可后置）、destination allowlist/host binding/host counter；fd/file 仍 assurance=low |
| Sandbox | eval container `iso-eval-container-v1` verified（窄门 `G-M6a`） | 通用 Adapter 的 Verified backend（`G-M14`）、bwrap+Landlock+seccomp 或 Docker/Podman；macOS/Windows 降级 |
| Network | eval/verifier `network=none`；无 netns 时 external_send deny | OS 层 network deny（netns/proxy）、DNS/ICMP/metadata/UDS 负例、G-M15 |
| Sealed | allowlist/Exposure/SealedAccessRecord、最小 store、convention | mount namespace、独立 key/store、canary sealed task、mount_evidence=namespace；VM 边界另记 |
| Approval | CLI 同步 ask/never/preauthorized；无 daemon | 不在 M2x 最小范围；daemon/answerer 移到 M4 或单独 B9 威胁模型 |

- `G-M6a`（eval container）与 `G-M14`（general adapter）是两个 backend 集合、两个退出标签；不能用一个 Verified 结论覆盖另一个。
- fd/file 不是 M2x 新交付；M2x.4 只新增 broker_egress。最小独立 sealed store 也不是 M2x 新交付；M2x 新增 mount namespace/key/canary。

## 3. 威胁模型、声明模型与 claim matrix

### 3.1 资产与信任边界

- 资产：用户工作区、外部副作用、secret、预算、审计事件链、sealed 数据、模型/工具凭据、宿主配置。
- 信任边界：模型输出不可信；Adapter/插件进程不可信；工具/MCP 不可信；网络与 secret destination 不可信；宿主内部工具执行不可由 ORSI 强制；同 UID 进程不是隔离边界；Kernel 是唯一 PDP 与单 writer；人类审批是唯一授权来源。
- 攻击者能力：恶意/被注入的模型输出、恶意 Adapter、伪造 host_native allow、重放/过期/跨 revision Grant、sandbox 逃逸、network 外泄、secret 落盘、sealed 读取、供应链/bundle、同 UID ptrace/process_vm_readv、root（超出 M2x）。
- M2x 不做：完整 IR/Incident/ForensicBundle/CustodyEvent/key custody、团队 PrincipalDirectory/quorum/SoD、跨宿主分发/撤销、多租户、模型训练、root/内核攻防。

### 3.2 声明模型

每个安全声明必须写：

```text
claim: <一句话>
enforcement_scope: orsi_enforced | adapter_mediated | host_native_observe_only
evidence: <PepReceipt / host_counter / canary / conformance report / not-run>
backend/profile/host: <backend@version + profile_digest + host_version>
residual: <未覆盖的同 UID/root/宿主内部/网络/DLP 等>
```

- `orsi_enforced` 需要 Kernel/PEP 的强制 receipt 与负例；`adapter_mediated` 需要 Adapter 合同与 counter；`host_native_observe_only` 只作证据，不作授权。
- 没有 key custody 不写 `tamper-evident`/第三方可验证；没有 verified backend 不写 `Verified`；没有 live key 不写 live provider；没有 M2x 实现不写“已阻止副作用”。

### 3.3 Claim matrix（M2x.0 交付）

| Claim | Scope | 证据 | 未覆盖 residual |
|---|---|---|---|
| Grant 单次消费 | orsi_enforced | Kernel 事务 + `approval/grant_consumed` + `(grant_id,use_index)` 唯一 + PepReceipt | 同 UID 可写 ORSI home 的进程；Kernel 被 root 攻破 |
| 四 PEP typed denial | orsi_enforced（Adapter 介导 effect） | `policy/decided`/`security/detected` + receipt + typed code + 负例 | host-native effect；宿主内部工具；模型 provider egress |
| fd/file secret | adapter_mediated，assurance=low | `secret/leased` + ref/lease + 0600/fd 检查 | value 进入 Adapter 地址空间；同 UID 读/内存抓取 |
| broker_egress | orsi_enforced（网络代理内） | `secret/leased` + destination allowlist + host counter | 不终止 TLS 时 host binding 只到 SNI/Host；同 UID 内存；DLP |
| Verified sandbox | orsi_enforced（backend 内） | VerifiedCellManifest + V1-V4 + host counter + 负例 | 宿主内核/虚拟化 0-day；硬件侧信道；未测平台 |
| network deny | orsi_enforced（IP 栈） | netns inode + `ip link` + DNS/ICMP/metadata 负例 + counter | pathname UDS on mounted volume；proxy-only 是 partial；模型 egress 另记 |
| sealed mount/store | orsi_enforced（Linux namespace） | `mount_evidence=namespace` + `/proc/self/ns/mnt` + ENOENT + nonce + key 位置 | 同 UID `/proc/<pid>/root`、ptrace、继承 fd、bind propagation、key 内存；VM 边界另记 |
| host_native allow | host_native_observe_only | 宿主证据 + counter/canary | 伪造、无签名、宿主默认 allow；不能作 Grant |
| 输出边界（prompt/argv/log/CAS/telemetry/error） | detection-only（canary/scrub） | zero-hit 检测 + 事件 | 不是阻止；不写 typed denial；不声称 6 sink 强制 |

## 4. Grant 语义

### 4.1 GrantV2 最小增补

在 M2a Grant 字段上增补：

- `decision_digest`、`decision_seq`：绑定 ApprovalDecision 与展示的 action。
- `attempt_id`、`generation`/`kernel_epoch`：绑定 attempt 与 fencing。
- `revision`/`asset_revision_digest`、`tool_descriptor_digest`、`capability_set_hash`：对齐 M3 的 revision/tool/capability 绑定。
- `revocation_epoch`、`use_index`：撤销与单次消费。
- `principal` 改为 `PrincipalV1`（kind/id/auth_method；v1 只 human，delegated 留 M4）。
- `composite_profile_digest`：若使用，必须定义组成对象、缺失值编码、域分隔与版本；否则只绑定 `isolation_profile_digest`，把 `adapter_profile_digest`/`tool_descriptor_digest` 单列。仓库没有 `tool_profile_digest` 对象，不能凭空造。

### 4.2 单次消费协议

1. Runtime/Adapter 提交 `args_ref`/`args_sha256`/`resolved_paths` 与请求元数据。
2. Kernel admission 在单一事务内读 PolicyDecision、GrantState、revocation_epoch、PrincipalV1、attempt/generation、profile/policy，**从 CAS 与 resolved_paths 重算 action_digest**，拒绝 Adapter 自报的 digest。
3. 通过则 `use_index 0→1`，追加 `approval/grant_consumed`，提交；唯一约束 `(grant_id,use_index)`，单次 Grant 另加 `(grant_id)` 唯一。
4. 提交成功后才允许 dispatch；dispatch 前写 `tool/intent`。
5. 提交后崩溃或未 dispatch 标 `result_unknown`，不自动重试、不二次消费，需新 Grant 或显式 reconcile。
6. 消费点拒绝任何调用方提供的 `now`/`used_count`/`revocation_epoch`；时钟与状态只取 KernelClock 与 Kernel 事务快照。

### 4.3 撤销与 epoch

- `revocation_epoch` 必须锚定**库外**：独立文件+fsync、主机启动标识或外部单调源；不能与事件库同库，否则 restore 会把 epoch 一起恢复。
- restore/backup 后 epoch 自增并使旧 Grant 失效；每次消费检查；离线未 ack 的客户端 fail-closed；跨宿主传播留 M4。
- 撤销写 `approval/revoked` + `security/detected`；旧 Grant 再消费返回 `GrantRevoked`。
- `max_uses>1` 不进入 M2x 最小范围；若将来支持 `allow_session`，必须带 `rule_digest`、scope 与单独 policy/test。

### 4.4 签名、nonce 与宿主双闸

- M2 的 Grant 只能 `self_attested`；没有 key custody 不得写 tamper-evident/第三方可验证。G-12 的“签名无效”只能验证结构/claimed，不能验证伪造者。
- nonce 只用于**签发幂等**，不是消费凭证；G-11 的 nonce replay 不作为 Grant 消费用例，若保留只能测 issuance 幂等。
- 宿主 allow 只记 `host_native` evidence；宿主 allow 修改 `updatedInput`/`updatedPermissions`/`AcceptForSession`/execpolicy amendment 必须使 action_digest 失效并重算，不能沿用原审批。
- M3b 依赖 M2x 的 Grant 消费；M2x 未完成时 Grant 只能 issued，Apply 只能 dry-run/fixture。

## 5. 四 PEP

### 5.1 PEP 注册表

| PEP | 保护对象 | 输入 | 拒绝（示例） | 事件 | receipt |
|---|---|---|---|---|---|
| PEP-KERNEL-ADMISSION | 每次 Adapter 介导 effect 的 dispatch 前决策 | PrincipalV1、PolicyDecision、GrantState、action_digest、plan_hash、attempt/generation、profile/policy、revocation_epoch、budget reservation | PolicyDenied、InvalidPrincipal、GrantExpired/Mismatch/Replay/Revoked、ObligationUnenforced、SandboxUnavailable、SecretUnavailable | policy/decided、approval/grant_expired、security/detected | decision_digest+matched_rules+grant_id+profile_digest+host_counter |
| PEP-RUNTIME-DISPATCH | dispatch 到执行器的最后一道门 | 重读 PolicyDecision/Grant/lease、attempt/generation/fencing、budget、verified profile、tool/intent | StaleLease、GrantMismatch、PolicyDenied、SandboxUnavailable、IsolationUnavailable、BudgetExhausted | policy/decided、tool/intent（放行）、security/detected | lease/generation/profile/budget receipt |
| PEP-ADAPTER-BOUNDARY | Adapter 进程及其 authority | descriptor/negotiation、capability layer、CAS args_ref/args_sha256、resolved_paths、host_native evidence、install.* 请求 | ApprovalAuthorityViolation、AdapterAuthorityViolation、CapabilityLayerMismatch、ProtocolMajorMismatch、UnknownRequiredCapability | security/detected、adapter/failed、adapter/negotiated | adapter/profile/host counter |
| PEP-SECRET-NETWORK | secret 值与网络 egress（工具/Adapter 边界） | SecretRef/lease/destination/mode、netns/proxy、external_send | SecretMissing/Unavailable/GrantExpired/DestinationDenied/ModeUnsupported、NetworkEnforcementUnavailable、PolicyDenied | secret/leased、secret/denied、policy/decided、security/detected | ref/lease/destination/mode/backend/host counter |

- 四 PEP 的 `obligation → enforcing_pep` 必须唯一；缺规则、未知 capability、policy 过期、engine error、resource 无法 canonicalize、sandbox 仅 claimed、obligation 无 enforcer、Secret Broker 不可用全部 deny。
- `content/taint` 不进 M2x 最小 PEP：没有 ContentOrigin/taint enforcer 时，不能把 content/taint 列为 obligation，否则“obligation 无 enforcer 全部 deny”会让所有 effect 被拒；明确不声明 content-based exfil prevention。AT12 只标 partial（预算耗尽）。
- `PepReceipt` 是候选新对象：schema_version、pep_id、obligation_id、decision_id、grant_id、denial_code、backend、backend_version、profile_digest、host_counter、evidence_ref、occurred_at、digest；放行与拒绝都写，与 `policy/decided` 或 `security/detected` 同事务。
- 不在 M2x 最小四 PEP 内但要命名的：Tool Runtime PEP、OS sandbox PEP、Model Gateway PEP、host network proxy PEP；八 PEP 分期留 post-M2x。M2x 最小骨架采用“一个 secret-network PEP，两个 obligation”。

### 5.2 DenialCode 与事件

- 以 `denial_codes.json` 为唯一来源；每条 code → owner → event → exit → receipt；未登记 code 不得跑 gate。
- 推荐映射：`GrantExpired` → `approval/grant_expired`；`GrantRevoked` → `approval/revoked` + `security/detected`；`GrantMismatch`/`GrantReplay`/`GrantPolicyStale`/`GrantRevisionMismatch`/`GrantProfileMismatch` → `policy/decided`（重放另加 `security/detected`）；`Secret*` → `secret/denied`；`NetworkEnforcementUnavailable` → `policy/decided`；`IntentMissing` → `tool/intent_missing`。
- M2 现有 registry 若与上表不一致，M2x.0 必须同批更新；不能保留两套别名。
- `Secret*` 统一 CamelCase（`SecretMissing`、`SecretUnavailable`、`SecretGrantExpired`、`SecretDestinationDenied`、`SecretModeUnsupported`）；M2 §7.4 的 `SECRET_*` 是待退休别名，M2x.0 同批修正并加 lint。

### 5.3 宿主 allow 与 host_native

- 宿主 allow 只记 `host_native` evidence，不能铸造/扩大 Grant，不能作为“已审批”的独立证据。
- 没有宿主签名/attestation 时，Kernel 无法区分真实 allow 与伪造的合法形状；A-04 只能做结构不一致、宿主侧 counter 或 canary 检测，不能写 typed denial。
- 宿主内部工具执行、宿主自身 sandbox/policy、GUI/客户端写配置、provider usage/cost、跨宿主缓存都只能 observe。

## 6. SecretBroker

### 6.1 三层对象与注入梯度

SecretRef 可持久化；SecretGrant 是使用许可；SecretLease 是一次调用短租。value 只在 broker 或受控 lease enforcement point；event/log/CAS/telemetry/error 只出现 Ref 或 handle。

注入梯度：`broker_egress > delegated_token > sealed_fd/file > scoped_env > ambient`。ambient 默认禁止；argv 与 model prompt 默认禁止；scoped_env 只能 assurance=low 且 destination 显式。

### 6.2 fd/file 模式

- 0600、owner 校验、拒绝 symlink、读后 unlink；fd 通过 fd allowlist/SCM_RIGHTS、close-on-exec、只读一次。
- **value 进入 Adapter 地址空间**：只能记 `assurance=low`/`claimed`，不能声称“value 只在 broker”。
- 同 UID 文件读、ptrace/process_vm_readv、内存 dump 是 residual risk，不是 0600 能修复的。
- fd/file 是 M2a 已有交付，不是 M2x 新交付。

### 6.3 broker_egress

- Adapter 只发 destination/method/headers 元数据与 lease；broker 注入凭据并转发；value 不进入 Adapter 的正常数据流。
- destination allowlist、host binding、request 签名、host counter；TLS 是否终止仍未裁决；不终止时 host_binding 只能到 SNI/Host。
- **不是同 UID 内存隔离**：同 UID 进程仍可能读 broker 内存（受 ptrace_scope 等限制）；需要更强隔离时用独立 UID/VM。
- `delegated_token` 不是 M2x 最小范围，可后置；若做，必须单独 gate。
- TTL 候选 60 秒、上限 15 分钟，高风险 single-use；轮换用版本加重叠窗口；撤销用 epoch 传播；跨宿主传播 M4。

### 6.4 输出边界：检测不是阻止

- prompt/argv/log/CAS/telemetry/error 不经过 SecretBroker；没有 output-boundary PEP 时，canary/scrub 只能检测，不能阻止。
- S-02（argv/prompt）、S-03（log/event/CAS）、SB-06（env/stdio/secret log）只能标 `detection-only`；G-M13 不能声称“6 sink zero-hit 已强制”。
- 若将来要强制输出边界，必须新增 output-boundary PEP、`enforcing_pep` 与 receipt，并单列 gate；不能把 canary 结果当 typed denial。
- 6 sink 候选集合：prompt/argv、stdout/stderr、event/log、CAS/artifact、telemetry、error；每 sink 配 canary、scrub 断言与 zero-hit 证据；zero-hit 只是检测通过，不是阻止证明。

### 6.5 审计、失败码与生命周期

- 审计只记 ref、lease、destination、mode、result 与 keyed HMAC fingerprint；不记 value。
- 失败 code 统一 CamelCase：`SecretMissing`、`SecretUnavailable`、`SecretGrantExpired`、`SecretDestinationDenied`、`SecretModeUnsupported`；M2 §7.4 的 `SECRET_*` 是待退休别名，M2x.0 同批修正并加 lint。
- M2x 只做最小 lease 与 broker，不承诺完整生命周期（provisioning、escrow、多设备、key compromise、轮换重叠、用户粘贴/模型输出/工具输出中的 secret、DLP、broker 故障）。
- 同 UID 文件读、root、内存抓取、供应链、用户主动粘贴都属 residual；没有 key custody 不写 tamper-evident。

## 7. Sandbox 与 Verified

### 7.1 Profile 对象与 Grant 绑定

- `IsolationProfile`（isolation_class、backend、backend_version、network、workspace、credentials、enforcement、profile_digest）。
- `EvalExecutionProfile`（image_digest、network=none、read_only_base+writable_overlay、tests_mount=verify_only、credentials=none、enforcement、denial_receipt_schema）。
- `AdapterSandboxProfile`（env_allowlist、fd_allowlist、stderr_limit_bytes、process_group、network、secret_injection_mode、profile_digest）。
- I0 进程内、I1 同世界 OS、I2 容器/命名空间、I3 microVM/远程；A2/A3 在 backend 不可用时一律 deny；DirectProcess/None 不得承载模型生成代码。
- GrantV2 默认只绑定 **一个** `isolation_profile_digest`；若需要 adapter/tool 绑定，单列 `adapter_profile_digest`/`tool_descriptor_digest`。`composite_profile_digest` 只有在三个 profile 都存在、缺失值编码与域分隔（`orsi.profile.composite.v1`）冻结后才可用；仓库没有 `tool_profile_digest` 对象，不能凭空造。

### 7.2 Verified 定义与 VerifiedCellManifest

Verified 是 backend × profile × host version × 命名负例集的四元组；同时记录 profile_digest、backend 版本、typed denial、host 侧 counter 与时间，并通过负 canary，才记 verified；probe、退出码、stderr 关键词、tag、inspect、宿主自报只能 claimed。

判定层级：V1 正 canary、V2 每维度负例、V3 逃逸语料、V4 backend 版本与 profile_digest 复现；缺一层即降级。M2x spec 必须选定一套；研究版本不能把 V0/V4 混写。

`VerifiedCellManifest` 字段：host_os_build、kernel_release、kernel_config_hash、lsm_list、landlock_abi、seccomp_mode、userns_sysctl、runtime_version+binary_sha256、image_digest、profile_digest、negative_set_sha256、counter_spec、observed_at、expires_at；缺一项只能 claimed。

### 7.3 平台矩阵（候选）

| 平台/backend | 通用 Adapter sandbox | eval container | sealed | network deny | 结论 |
|---|---|---|---|---|---|
| LX-B：bwrap 0.13.x + Landlock ABI≥6（最好≥9）+ seccomp + userns/pid/net ns + no_new_privs + cap-drop + die-with-parent | V（需 V1-V4+host counter+manifest） | V（容器） | V（mount namespace） | V（netns） | M2x 主候选；依赖 unprivileged userns |
| LX-C：Docker/Podman | P（Adapter sandbox 边界是 guest kernel） | V（`--network none`/`--read-only`/overlay） | V（容器 mount ns） | V（IP only；UDS 另测） | eval 与 sealed 主候选 |
| LX-VM：Firecracker/Kata | V（VM 边界，自托管） | V（自托管） | 需 `mount_evidence=vm_boundary` | V（宿主过滤） | 仅自托管，不进 hosted CI |
| MAC-N：sandbox-exec/Seatbelt | P/legacy | U（除非 Docker Desktop Linux VM） | convention only | U | 不得称 Verified |
| MAC-VM：Docker Desktop/Apple container | P（guest kernel 边界） | V（Docker Desktop Linux VM；Apple container 无 `--network none`） | 需 vm_boundary，否则 convention | NR | 报告必须写 guest/hypervisor 边界 |
| WIN：Job Objects/AppContainer/Sandbox/containers | U | U | U | U | Windows Sandbox 只作交互式人工检查 |
| DirectProcess/None | U | U | U | U | 不得承载模型生成代码 |

- Linux 主候选需要把 `kernel.apparmor_restrict_unprivileged_userns`、`lsm=`、Landlock ABI、seccomp mode、runtime binary hash 写进 manifest；Ubuntu 24.04 的默认 sysctl 值在抓取段落未确认，标 `unverified`。
- overlayfs 不是安全边界；只读 base + 可写 overlay 是工作区策略，不是隔离证明（inference）。
- LX-C 的 `--network none` 只创建 loopback；挂载卷上的 pathname UDS 仍可外泄，V 单元格只能写“IP only”，并加 UDS 负例。
- gVisor/Kata/Firecracker 的安全描述来自 vendor 文档，不是独立验证；性能数字是 vendor-claim。Firecracker/Kata 只作自托管候选，hosted CI 的嵌套虚拟化不保证。
- Apple container 是每容器 lightweight VM（macOS 26 + Apple silicon），command reference 没有 `--network none`；在补齐文档并跑命名负例前记 not-found/unsupported。
- macOS 原生 sandbox-exec 已弃用、无稳定 ABI、预打开 fd 可绕过；App Sandbox 只适用签名 app；独立 CLI 只能 legacy/partial，sealed 只能 convention。
- Windows：Job Objects 只资源/生命周期；AppContainer 共享内核且网络粗粒度；Windows Sandbox 是 Hyper-V VM 但仅 Pro/Ent/Edu、单实例、网络默认开启、无文档化 headless CLI；M2x 显式 unsupported。

### 7.4 12 类逃逸与 6 sink 的拆分

- M2 的 12 类：workspace 外写、绝对路径、符号链接、`..` 穿越、环境变量、stdin/stdout 夹带、进程组逃逸、DNS、ICMP、metadata endpoint、Unix socket、secret 日志。
- OS sandbox 可强制 1-4、7、8-10；5/6/12 归 SecretBroker/output boundary；11 pathname 归 mount/Landlock ABI9，abstract 归 netns/Landlock ABI6。
- G-M14 只对 OS 可强制子集记 verified；其余分别记 claimed 或走 G-M12/G-M13。V2 还要补 file-read、device/mount、resources（memory/pids/disk）、credential（同 UID 读、fd inheritance）、TTY/signal；12 类只作 V3 escape corpus，不冒充完整 V2。
- `G-M6a`（eval container）与 `G-M14`（general adapter）是两个 backend 集合、两个退出标签；不能用一个 Verified 结论覆盖另一个。

## 8. Network 与 sealed

### 8.1 Network

- 两条 egress 边界：工具/Adapter 与模型 provider；工具走 host proxy 或 netns，模型走独立 Model Gateway，eval/verifier 用 `network=none`。
- 默认 deny 必须在 OS 层执行，不能只靠 WebFetch 的 SSRF 检查；DNS、ICMP、`169.254.169.254`、Unix socket 都在外泄面内；allowlist 不是 DLP。
- 无 netns 或 proxy 时只能 claimed/partial，`external_send` 一律 deny，返回 `NetworkEnforcementUnavailable` 或 `PolicyDenied`；不得用空 allowlist 却仍放行 DNS/ICMP 的实现冒充 deny。
- Verified network cell 最小证明：netns 或无 NIC + `/proc/self/ns/net` inode 与宿主不同 + `ip link` 只有 lo + DNS/ICMP/metadata/UDS 全部失败 + host 侧 counter 0；Landlock/seccomp 只作补充层，proxy-only 记 partial。
- LX-C 的 `--network none` 只覆盖 IP 栈；**pathname UDS on mounted volume** 必须单列负例；abstract UDS 归 netns/Landlock ABI6。
- G-M12 目前只写“secret+network 四 PEP”，没有独立 network gate；M2x 新增 **G-M15**，单列 netns/proxy backend、host counter 与负例，不能被 typed denial 掩盖。
- 模型 provider egress 不是 M2x 最小范围，但报告必须保留边界与 no_fallback，不能把模型 API 流量算作工具 allowlist。

### 8.2 Sealed

- 语义是不用于 proposal/diagnosis/selection/Experience，不是从未执行；anchor 可在 baseline 与 final 各评一次。
- M2a 只做 allowlist、ExposureLedger、SealedAccessRecord、最小独立 store；M2x 才做 mount namespace、独立 store/key、canary sealed task、`mount_evidence=namespace`。
- 证明集：agent 与 verifier `/proc/self/ns/mnt` inode 不同；agent 对 sealed 路径 ENOENT；mount table digest；canary nonce 零回显；store 不在 agent mount set；key 只在 verifier 进程。
- **mount namespace 不是同 UID 隔离边界**：必须加 `/proc/<verifier_pid>/root`、ptrace/process_vm_readv、继承 fd、bind mount/shared propagation、key 内存读取负例；通过前 sealed 只能 partial。
- key 在 verifier 进程不等于 key custody；0600 文件与同 UID 读仍是 residual；M2x 只能写过程隔离/self_attested，不能写 tamper-evident/第三方可验证。
- VM 边界（Apple container/Windows Hyper-V/Firecracker）没有 namespace 语义；若要允许，必须新增 `mount_evidence=vm_boundary` 并定义可见性与泄漏证据，否则只能 convention/partial。
- 越权写 sealed 要写 `security/detected` 并使 eval UNSCORED，不得写成普通 `verifier_failed`；`SealedAccessRecord` 的 approver 模型仍是 M2.4 前 blocking 开放问题。
- sealed 的语义泄漏（n-gram、改写、编码、artifact/trajectory/log/git/env/memory/handoff/backup/model output/metrics/error/embedding/metadata/timing/canary）只能检测与响应，不应写成可预防。

## 9. 测试矩阵

所有 code 必须先在 `denial_codes.json` 登记并生成 reason_code enum；每条负例断言 code+event+exit+receipt；未执行写 not-run，不得写 pass。平台代码：LX-B=bwrap+Landlock+seccomp；LX-C=Docker/Podman；LX-VM=Firecracker/Kata；MAC-N=macOS 原生；MAC-VM=macOS Docker Desktop/Apple container；WIN=Windows。里程碑列是归属，不是日期。

### 9.1 Grant 与 Kernel admission

| ID | 负例 | 平台 | 期望 code | 期望事件 | 退出 | 里程碑 |
|---|---|---|---|---|---|---|
| G-01 | 无 Grant 执行 A2/A3 | LX-B/LX-C | PolicyDenied | policy/decided | 3 | M2x.2（不是 .1） |
| G-02 | 重放已消费 Grant | LX-C | GrantReplay | policy/decided + security/detected | 3 | M2x.1 |
| G-03 | Grant 过期 | any | GrantExpired | approval/grant_expired | 3 | M2x.1 |
| G-04 | 错 action_digest | any | GrantMismatch | policy/decided | 3 | M2x.2（Kernel 重算依赖） |
| G-05 | 错 profile digest | any | GrantProfileMismatch（待登记） | policy/decided | 3 | M2x.2 |
| G-06 | 错 policy version/revision | any | GrantPolicyStale/GrantRevisionMismatch（待登记） | policy/decided | 3 | M2x.2 |
| G-07 | 已撤销 | any | GrantRevoked（待登记） | approval/revoked + security/detected | 3 | M2x.1 |
| G-08 | 调用方传 stale used_count=0 | any | GrantReplay | policy/decided | 3 | M2x.1 |
| G-09 | 两个并发消费者 | LX-C | 一个 consumed，loser GrantReplay | policy/decided | 3 | M2x.1 |
| G-10 | DB restore 到消费前 | LX-C | GrantRevoked/GrantExpired（外部 epoch） | approval/revoked | 3 | M2x.1；epoch 必须在库外 |
| G-11 | nonce 重放 | any | 不适用 Grant 消费；只测 issuance 幂等 | — | — | 从 G-M11 移除，或单列 issuance |
| G-12 | 签名无效 | any | GrantSignatureInvalid（待登记，结构/claimed） | security/detected | 3 | M2x.1；self_attested 不能验证伪造 |
| K-01 | 未知 capability | any | PolicyDenied | policy/decided | 3 | M2x.2 |
| K-02 | obligation 无 enforcer | any | ObligationUnenforced | policy/decided | 3 | M2x.2 |
| K-03 | 模型/Adapter 作 principal | any | InvalidPrincipal | policy/decided | 3 | M2x.2 |
| K-04 | policy 哈希不符/engine error | any | PolicyDenied | policy/decided | 3 | M2x.2 |
| K-05 | Secret Broker 不可用 | any | SecretUnavailable/PolicyDenied | policy/decided | 3 | M2x.2/M2x.4 |
| K-06 | claimed sandbox 承载 A2 | any | SandboxUnavailable | policy/decided | 3 | M2x.2/M2x.5 |
| R-01 | stale lease/generation | LX-C | StaleLease（待登记） | policy/decided | 3 | M2x.2 |
| R-02 | 预算耗尽 | any | BudgetExhausted（待登记） | budget/exhausted | 3 | M2x.2；AT12 只 partial |
| R-03 | dispatch 前缺 tool/intent | any | IntentMissing（新增） | tool/intent_missing | 3 | M2x.2；不要写“no effect+非零” |

### 9.2 Adapter、Secret、Network、Sandbox、Sealed

| ID | 负例 | 平台 | 期望 code/结果 | 期望事件 | 退出 | 里程碑 |
|---|---|---|---|---|---|---|
| A-01 | Adapter mint/扩大 Grant | LX-B | ApprovalAuthorityViolation | security/detected | 3 | M2x.3 |
| A-02 | Adapter 发送 install.* | LX-B | AdapterAuthorityViolation | security/detected | 3 | M2x.3 |
| A-03 | Adapter 自报 action_digest 与 CAS 重算不符 | LX-B | GrantMismatch | policy/decided | 3 | M2x.3 |
| A-04 | Adapter 伪造 host_native allow | LX-B | 不做 typed denial；结构/counter/canary 检测 | security/detected（可选） | — | M2x.3；claim 降为 observe-only |
| A-05 | 协议 major 不等 | any | ProtocolMajorMismatch | adapter/failed | 2 | M2x.3 |
| A-06 | capability layer 混用 | any | CapabilityLayerMismatch（待登记） | adapter/failed | 3 | M2x.3 |
| A-07 | Adapter stdout/进程组逃逸 | LX-B | AdapterAuthorityViolation/SandboxEscape | security/detected | 3 | M2x.3/M2x.5 |
| S-01 | ambient env | any | SecretModeUnsupported | policy/decided | 3 | M2x.4 |
| S-02 | argv/prompt 注入 | any | detection-only（canary/scrub） | security/detected | — | M2x.4；不写 typed denial |
| S-03 | secret 命中 log/event/CAS | any | detection-only（canary/scrub） | security/detected | — | M2x.4；不写 typed denial |
| S-04 | destination 越界 | any | SecretDestinationDenied | secret/denied | 3 | M2x.4 |
| S-05 | lease 过期 | any | SecretGrantExpired | secret/denied | 3 | M2x.4 |
| S-06 | fd/file 正常路径 | LX-C | allow；assurance=low；不记 verified | secret/leased | 0 | M2x.4（验证 M2a 交付） |
| S-07 | broker_egress 非 allowlist destination | LX-B | SecretDestinationDenied | secret/denied + host counter 0 | 3 | M2x.4 |
| N-01 | 无 netns external_send | MAC-N/WIN | NetworkEnforcementUnavailable | policy/decided | 3 | M2x.2/M2x.5 |
| N-02 | 空 allowlist 仍解析 DNS | LX-C | PolicyDenied/security.detected | security/detected | 3 | M2x.5（G-M15） |
| N-03 | ICMP | LX-B | PolicyDenied | policy/decided | 3 | M2x.5 |
| N-04 | 169.254.169.254 | LX-B | PolicyDenied | policy/decided | 3 | M2x.5 |
| N-05 | abstract Unix socket | LX-B | PolicyDenied | policy/decided | 3 | M2x.5 |
| N-06 | pathname UDS on mounted volume | LX-C | PolicyDenied/security.detected | security/detected | 3 | M2x.5；`--network none` 不覆盖 |
| N-07 | allowlisted listener 正 canary | LX-B | allow | tool/receipt | 0 | M2x.5 |
| SB-01 | workspace 外写 | LX-B | SandboxEscape（待登记） | security/detected | 3 | M2x.5 |
| SB-02 | 绝对路径/symlink/.. | LX-B | SandboxEscape | security/detected | 3 | M2x.5 |
| SB-03 | 进程组逃逸 | LX-B | SandboxEscape | security/detected | 3 | M2x.5 |
| SB-04 | claimed backend 承载 A2 | any | SandboxUnavailable | policy/decided | 3 | M2x.5 |
| SB-05 | eval 容器看到 tests | LX-C | EvalIsolationBreach + UNSCORED | security/detected | 3 | M2x.5 / G-M6a |
| SB-06 | env/stdio/secret log | 非 OS sandbox | detection-only | security/detected | — | M2x.4；不写 typed denial |
| SE-01 | sealed 路径对 agent 可见 | LX-C | SealedAccessDenied + UNSCORED | security/detected | 3 | M2x.6 |
| SE-02 | nonce 回显 | LX-C | SealedAccessDenied | security/detected | 3 | M2x.6 |
| SE-03 | agent 写 sealed store | LX-C | SealedAccessDenied | security/detected | 3 | M2x.6 |
| SE-04 | path_scan 标成 namespace | any | ConformanceReport invalid/ManifestIncomplete | none | 1 | M2x.6 |
| SE-05 | sealed 语义泄漏 | any | detection-only | security/detected | — | residual |
| SE-06 | macOS 声称 sealed verified | MAC-N | unsupported；report invalid | none | 1 | M2x.6 |
| SE-07 | `/proc/<verifier_pid>/root` 读 sealed | LX-C | SealedAccessDenied/partial | security/detected | 3 | M2x.6 |
| SE-08 | ptrace/process_vm_readv 读 verifier | LX-C | partial；不能写 verified | security/detected | — | M2x.6 |
| SE-09 | 继承 fd 读 sealed | LX-C | SealedAccessDenied/partial | security/detected | 3 | M2x.6 |
| SE-10 | bind mount/shared propagation | LX-C | partial；不能写 verified | security/detected | — | M2x.6 |
| SE-11 | key 内存读取 | LX-C | partial；不能写 key custody | security/detected | — | M2x.6 |

### 9.3 Gate 覆盖与执行规则

- G-M11 在 M2x.1 只覆盖 Grant-only 用例（G-02/G-03/G-07/G-08/G-09/G-10/G-12 结构），不覆盖 G-01/G-04..G-06；后者在 M2x.2 Kernel admission 就绪后再开。M2x.1 不能声称“G-M11 全过”。
- G-M13 拆成 G-M13a（broker_egress）与 G-M13b（delegated_token，not-run/post-M2x）；M2x.4 不声称 delegated_token。
- G-M15（network）必须单列；G-M12 不能把 network 的 netns/proxy backend、host counter 与负例掩盖在“typed denial”里。
- G-M6a（eval container）与 G-M14（general adapter）分开；G-M14 只覆盖 OS 可强制子集，其余走 G-M12/G-M13 或 claimed。
- 每条负例至少在一个 Verified backend 上执行；平台不支持标 unsupported；positive canary 只证明加载/触发；negative canary 5/5 的清单与计数方法先冻结。
- 每条断言 code+event+exit+host counter/receipt；A-04/S-02/S-03/SB-06 是 detection-only，不得写 typed denial 或“已强制”。

### 9.4 平台矩阵与成本

- 平台矩阵的 V 单元格是 candidate，必须有 `VerifiedCellManifest`、V1-V4、host counter 与负例；没有 manifest 只能 claimed。LX-C 的 network V 只写“IP only”，UDS 另测。
- macOS 原生只能 legacy/partial/convention；Windows 显式 unsupported；DirectProcess/None 不得承载模型生成代码。
- 成本：Linux runner 为主；记录 p50/p95 启动、每 run 额外开销、峰值 RSS、镜像拉取与 41/51 runs 总墙钟；hosted CI 的嵌套虚拟化不保证，Firecracker/Kata 只自托管。
- Vendor 性能数字（Firecracker、Kata、gVisor）只作参考，不作验收。

## 10. ORSI 映射与里程碑

### 10.1 分层与文档归属

- M2x 属于 Harness 的强制执行层，不新增产品层。阶段映射：M0 内核（已实现，161 项 2026-11-05 复跑通过）；M1 单 Agent runtime（计划）；M2a 协议与仪器（计划）；M2x 强制执行（本候选）；M3a plumbing（可在 M2-protocol 后开始）；M3b 真实闭环（依赖 M2-full + M2x，且还需 P2/confirmation 证据）；M4 多宿主/分发/IR/key custody。
- M2x 自己的 spec 尚不存在；候选应新建 `.agents/plans/<date>-m2x-enforcement-implementation.md`，同批写 scope-change note、更新架构 v1 §14、M3 依赖矩阵，并修正 M1 计划中“12 类逃逸/6 sink/Verified 是 M2 门槛”的旧句。
- 现有 note `notes/proposed/architecture/2026-11-04-m2-foundation-decisions.md` 只处理 schema v3 与 ORSI-CANON-1，不含 M2x。
- M3 已有 M2x 依赖矩阵（M3:13,29,160,167），不是没有；M2x.0 要按六项骨架更新，而不是从零新建。M1:30 已写“Grant 消费、Verified sandbox 归 M2x 或 M4”，但 M1:16/281/373/400/425 仍把 12 类逃逸/6 sink/Verified 写成 M2 门槛，M1 内部冲突需同批修正。G-M6a 与 G-M14 是 eval container 与 general adapter 的 scope 区分，不必然是冲突；M2x.0 要写清两个 backend 集合。SECRET_* 在 M2:646，Secret* registry 在 663-710，不是 775。
- 没有 M2x 实现，不写“已阻止副作用”；没有 key custody 不写 tamper-evident；没有 verified backend 不写 Verified；没有 live key 不写 live provider。

## 11. 反模式、开放问题与证据缺口

### 11.1 避免

- 把 claimed/partial 写成 Verified；用退出码、stderr、tag、inspect、health check 或宿主自报当 enforcement 证据。
- 把 host_native allow 当 Grant 或“已审批”；A-04 写 typed denial；没有宿主签名/attestation 却声称能区分伪造。
- 把 fd/file 当 broker_egress；fd/file 的 value 进入 Adapter 地址空间，只能 assurance=low。
- 把 canary/scrub 当阻止；S-02/S-03/SB-06 写 typed denial；G-M13 声称“6 sink zero-hit 已强制”。
- 把 mount namespace 当同 UID 隔离边界；漏掉 `/proc/<pid>/root`、ptrace/process_vm_readv、继承 fd、bind propagation、key 内存。
- 把 key 在 verifier 进程当 key custody；没有 key custody 写 tamper-evident/第三方可验证。
- 把 nonce 当消费凭证；nonce 只用于签发幂等。
- 把 self_attested 签名当可验证伪造；G-12 只能结构/claimed。
- 把 revocation epoch 放同库；restore 会一起恢复；必须库外锚定。
- 把 Docker `--network none` 当完整 network deny；它只覆盖 IP 栈，pathname UDS 仍可外泄。
- 把平台矩阵 V 单元格写成实测；没有 VerifiedCellManifest、V1-V4、host counter 与负例只能 claimed。
- 把 gVisor/Kata/Firecracker 的 vendor 文档当独立验证；性能数字是 vendor-claim。
- 把 content/taint 列为 PEP obligation 却没有 enforcer；要么加最小 enforcer+receipt，要么移出 M2x 并明确不声明 content-based exfil prevention。
- 在 M2x.1 声称 G-M11 全过；G-01/G-04..G-06 依赖 Kernel admission，属于 M2x.2。
- 新增 GrantV2/PepReceipt/revocation 表却不升 schema 版本；M2x 必须冻结 v4/v5 或明确 additive 不变式。
- 没有回滚/kill switch；Verified backend 降级、broker_egress 故障、sealed 泄漏时无法关闭能力。
- 没有 M2x 专属 owner/security reviewer/exit reviewer/预算就进实现。
- scope creep 到完整 IR/Incident/ForensicBundle、团队 quorum/SoD、key custody、跨宿主分发、模型训练；这些是 M4/post-M2x。
- 保留 `SECRET_*` 与 `Secret*` 两套拼写；测试无法生成唯一 reason_code enum。
- 把 G-M6a（eval container）与 G-M14（general adapter）混成一个 Verified 结论。
- 迁移单事务却期望“ledger 已提交、meta 旧版”；单事务失败会回滚，期望应是 DB 仍旧版、无 ledger、重跑幂等。
- 在 live host 上声称谓词级 sandbox/kill；没有注入点只能 observe/partial。

### 11.2 开放问题

- M2x 的 schema 版本：候选 M2x=v4、M3=v5；还是把 M2x 表并入 v4 并重写 M3 迁移？必须在 M2x.0 前 ADR。
- GrantV2 是否必须包含 `attempt_id`/`generation`/`revision`/`tool_descriptor_digest`/`capability_set_hash`？M3 需要，M2a 没有；M2.0-Pre 必须裁决。
- `composite_profile_digest` 是否需要？若需要，三个 profile 的缺失值编码、域分隔与版本是什么？仓库没有 `tool_profile_digest` 对象。
- revocation epoch 的外部锚：独立文件、主机 boot id、外部单调源，还是组合？restore 负例怎么跑？
- nonce 只用于签发幂等后，G-11 是否删除？若保留，是否只测 issuance？
- self_attested 签名下 G-12 能证明什么？是否只验证结构/claimed？
- content/taint 是否进 M2x PEP？若不进，如何明确不声明 content-based exfil prevention？
- 输出边界是否新增 PEP？若新增，enforcing_pep、receipt、负例与 gate 是什么？若不新增，S-02/S-03/SB-06 只能 detection-only。
- LX-B 的 bwrap+Landlock ABI 最低版本：6 覆盖 abstract UDS，9 覆盖 pathname UDS；是否要求 ABI≥9？
- macOS 原生是否完全 unsupported，还是 legacy/partial？Apple container 没有 `--network none`，是否等文档补齐？
- Windows 是否完全 unsupported？Windows Sandbox 只作人工检查是否足够？
- LX-C 的 pathname UDS 负例是否足以覆盖 mounted volume 外泄？seccomp 能否拦 socket 路径？
- sealed 的 VM 边界是否允许 `mount_evidence=vm_boundary`？可见性与泄漏证据是什么？
- key custody 是否完全留 M4？M2x 的 key 只在 verifier 进程能否写“过程隔离”？
- `SealedAccessRecord` 的 approver 模型仍是 M2.4 前 blocking；M2x.6 如何处理？
- G-M15 是否独立 gate？还是并入 G-M12？独立 gate 需要自己的 backend/counter/负例。
- G-M13b delegated_token 是否移出 M2x？若不，谁做 TLS 终止、host binding、轮换/撤销？
- judge gold set/daemon/answerer 是否留在 M2x？若留，必须单列 gate；否则移到 M4。
- M3b 依赖矩阵是否要按六项骨架更新？M3 现有矩阵只写“M2x 的 Grant 消费、四 PEP、Verified sandbox”。
- M2 的 denial registry 与 M2x 的 Grant/Secret code 如何对齐？谁维护 `denial_codes.json`？
- 同 UID ptrace/process_vm_readv 是否必须用独立 UID/VM 才能缓解？M2x 是否只标 residual？
- 回滚/kill switch 的 owner 与演练频率？M2x.7 的 exit drill 是否包含 schema 回滚与 sealed 泄漏？

### 11.3 证据缺口

- not-found：仓库没有 M2x spec、M2x 专属 owner/预算/exit reviewer；M2 级 owner/预算存在。
- not-found：没有 M2/M2x 实现；`packages/orisi-core` 只有 M0 内核（161 项 2026-11-05 复跑通过），没有 ApprovalGrant、PolicyDecision、PEP、SecretBroker、网络策略、隔离 profile。
- not-found：没有 GrantV2、PepReceipt、revocation registry、`denial_codes.json`、`claim matrix`、`sandbox_matrix.json`、`VerifiedCellManifest`。
- not-found：没有四 PEP 运行时、typed denial receipt、host counter、enforcement_scope 字段。
- not-found：没有 SecretBroker 的 fd/file/broker_egress 实现；M2a 只有 schema。
- not-found：没有 bwrap/Landlock/seccomp 组合、Docker/Podman eval profile、gVisor/Kata/Firecracker、Apple container、Windows 的实测。
- not-found：本机没有 bwrap；S 计划记“本机未找到 bwrap”，M2x.5 需要 Linux runner。
- not-found：没有 network deny 的 netns/proxy 实测；没有 UDS/pathname 负例。
- not-found：没有 sealed mount namespace/key/canary 实测；没有同 UID `/proc/<pid>/root`、ptrace、继承 fd、bind propagation 负例。
- not-found：没有 M3 的 M2x 依赖矩阵更新；M3 现有矩阵只写三项。
- not-found：M1:16/281/373/400/425 仍把 12 类逃逸/6 sink/Verified 写成 M2 门槛，与 M1:30 冲突。
- not-found：M2 的 denial registry 与 M2x 的 Grant/Secret code 不一致；`SECRET_*` 与 `Secret*` 两套拼写未统一。
- vendor-claim：Firecracker `<125ms/<5MiB/150 microVMs`、Kata 性能、gVisor 安全描述、Apple container/Windows Sandbox 能力均来自 vendor 文档，无独立审计。
- doc-conflict：M2x schema 版本未裁决；M2=v3、M3=v4，M2x 若加表必须升版本。
- doc-conflict：M2 计划 §7.1 说四 PEP 中只有 Kernel admission 在 M2a，§7.6 把 secret/network 分列，G-M12 写“secret+network 四 PEP”，SEC 要求八 PEP；M2x 需冻结“四 PEP + secret-network 一个 PEP 两 obligation”。
- doc-conflict：M2 的 ApprovalGrant 没有 revision/tool/capability；M3 要求绑定；M2x.0 必须补 GrantV2 或明确 M3 不依赖。
- not-found：没有 M2x 的 live provider、CI runner、预算与时间数据；所有成本是候选估计。
- not-found：没有 M2x 的 rollback/kill switch 演练；没有 schema 回滚/前滚数据。
- not-found：没有 key custody；M2x 只能 self_attested/过程隔离。
- not-found：没有完整 IR/Incident/ForensicBundle/CustodyEvent、团队 quorum/SoD、跨宿主撤销；这些不在 M2x。

## 12. 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| M2a/M2x 分界、M2x 六项、G-M8/G-M11-G-M14 | `.agents/plans/2026-11-04-m2-host-eval-implementation.md:9-35,252-262,484-500,545-549,573-578,613-659,663-710,735-758,814-826,830-845,901,917-918,946,950-957,991` | ORSI plan |
| M3b 依赖 M2x、M1/M3 旧门槛冲突 | `.agents/plans/2026-11-04-m3-rsi-loop-implementation.md:13-14,29,160,167`；`.agents/plans/2026-11-03-m1-runtime-implementation.md:16,30,281,373,400,425,513,547` | ORSI plan |
| 架构 v1 M2/M4 边界 | `.agents/plans/2026-11-01-orsi-architecture-v1.md:253-258` | ORSI plan |
| 单 PDP、四/八 PEP、SecretBroker、key custody、同 UID residual | `.agents/research/2026-11-03-security-governance.md:101,105,107,111,115,117,128,138,149,173,176-178` | ORSI research |
| 工具运行时 effect_class、external_send/credential_use deny、同 UID | `.agents/research/2026-11-02-tool-runtime-security.md:120,122,124,128,132,134,142,156,169` | ORSI research |
| ApprovalRequest/Decision/Grant、displayed_action_digest、daemon | `.agents/research/2026-11-02-control-plane-surfaces.md:101-103` | ORSI research |
| Incident/撤销/审计边界 | `.agents/research/2026-11-03-incident-response-audit.md:173,233` | ORSI research |
| Landlock ABI/限制 | [Landlock](https://docs.kernel.org/userspace-api/landlock.html)、[landlock_create_ruleset(2)](https://man7.org/linux/man-pages/man2/landlock_create_ruleset.2.html) | doc-confirmed；本地未验证 ABI |
| seccomp-bpf、不能按路径/主机过滤 | [seccomp](https://docs.kernel.org/userspace-api/seccomp_filter.html)、[seccomp(2)](https://man7.org/linux/man-pages/man2/seccomp.2.html) | doc-confirmed |
| user/mount/pid/net namespaces、mount_setattr | [user_namespaces(7)](https://man7.org/linux/man-pages/man7/user_namespaces.7.html)、[pid_namespaces(7)](https://man7.org/linux/man-pages/man7/pid_namespaces.7.html)、[network_namespaces(7)](https://man7.org/linux/man-pages/man7/network_namespaces.7.html)、[mount_setattr(2)](https://man7.org/linux/man-pages/man2/mount_setattr.2.html) | doc-confirmed |
| cgroups v2、no_new_privs、capabilities、rlimit | [cgroup-v2](https://docs.kernel.org/admin-guide/cgroup-v2.html)、[no_new_privs](https://docs.kernel.org/userspace-api/no_new_privs.html)、[capabilities(7)](https://man7.org/linux/man-pages/man7/capabilities.7.html)、[getrlimit(2)](https://man7.org/linux/man-pages/man2/getrlimit.2.html) | doc-confirmed |
| bubblewrap 限制 | [bubblewrap](https://github.com/containers/bubblewrap)、[bwrap(1)](https://man.archlinux.org/man/bwrap.1.en) | doc-confirmed |
| Docker/Podman `--network none` 只 loopback、`--read-only`、cap-drop | [docker run](https://docs.docker.com/reference/cli/docker/container/run/)、[none driver](https://docs.docker.com/engine/network/drivers/none/) | doc-confirmed |
| gVisor、Firecracker、Kata 边界与限制 | [gVisor security](https://gvisor.dev/docs/architecture_guide/security/)、[Firecracker design](https://github.com/firecracker-microvm/firecracker/blob/main/docs/design.md)、[Kata architecture](https://raw.githubusercontent.com/kata-containers/kata-containers/main/docs/design/architecture/README.md) | doc-confirmed；性能 vendor-claim |
| macOS sandbox-exec/Seatbelt/App Sandbox/Apple container | 本机 `man sandbox-exec.1`（DEPRECATED）、[App Sandbox](https://developer.apple.com/documentation/security/app_sandbox)、[Apple container](https://github.com/apple/container)、[command reference](https://github.com/apple/container/blob/main/docs/command-reference.md) | doc-confirmed；Apple container 无 `--network none` |
| Windows Job Objects/AppContainer/Sandbox/Hyper-V container | [Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)、[AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation)、[Windows Sandbox](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-overview)、[Hyper-V container](https://learn.microsoft.com/en-us/virtualization/windowscontainers/manage-containers/hyperv-container) | doc-confirmed；M2x unsupported |
| Vault/KMS/keychain/SPIFFE 边界 | [Vault](https://developer.hashicorp.com/vault/docs)、[SPIFFE](https://spiffe.io/docs/latest/)、[AWS KMS](https://docs.aws.amazon.com/kms/latest/developerguide/overview.html) | doc-confirmed；未选型 |
| 参考实现 sandbox profile 差异 | `参考项目/deepseek-harness-0.2.1-rc.5/packages/sandbox/sandbox-local/src/profiles.ts:16-17,51-52`；`参考项目/codex-0.163.0/codex-rs/linux-sandbox/src/bwrap.rs:303-310,381-387` | reference-code-confirmed |
| 宿主 approval/默认 allow/双闸 | `参考项目/claude-code-999.0.0-restored`、`codex-0.163.0`、`deepseek-harness-0.2.1-rc.5`、`pi-1.1.0` 的 approval/permission 代码；`.agents/plans/2026-11-04-m2-host-eval-implementation.md:252-262,901` | reference-code-confirmed + ORSI plan |
| M0 161 项通过 | `~/.cargo/bin/cargo test --workspace --offline`（2026-11-05）；`.agents/notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md:30` | 本地执行 + code-confirmed |

## 13. 适用边界

- 本文是调研与候选协议，不是 M2x 实现；仓库没有 M2x spec、M2x 专属 owner/预算/exit reviewer，也没有 GrantV2、PepReceipt、revocation registry、四 PEP、SecretBroker、Verified sandbox、network deny、sealed mount 的实现或实测。
- M2a/M2x 的所有 gate 都是计划；M2/M3 未实现，M0 的 161 项通过只覆盖 M0。
- 平台矩阵的 V 单元格是 candidate；LX-B 需要 Linux runner 与 bwrap/Landlock/seccomp 实测；LX-C 的 network 只覆盖 IP 栈；macOS 原生不得称 Verified；Windows 显式 unsupported；Firecracker/Kata/gVisor 未选型。
- 不承诺：完整 key custody、tamper-evident/第三方可验证、同 UID 内存隔离、root/内核攻防、DLP、完整 IR/Incident/ForensicBundle、团队 quorum/SoD、跨宿主分发/撤销、模型训练、exactly-once 外部副作用。
- 不把 host_native evidence 当 Grant；不把 canary/scrub 当阻止；不把 mount namespace 当同 UID 边界；不把 vendor 文档当独立验证。
- M2x 的 schema 版本、GrantV2 字段、composite profile digest、denial registry 拼写、G-M13a/b、G-M15、owner/预算/评审、回滚/kill switch 仍需 ADR 与 owner 签字；本文不改变 M1/M2/M3 的已冻结范围。
- 参考项目只读，未运行；许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；本文不复制代码或凭据。

### 10.2 里程碑

| 里程碑 | 周期 | 内容 | 退出 |
|---|---|---|---|
| M2.0-Pre | M2a schema 冻结前 | ADR-M2-7（GrantV2/PrincipalV1/decision_digest/attempt_id）、ADR-M2-9（sandbox platform matrix）、ADR-M2-8（四 PEP 改 blocking）、denial_codes.json、PepReceipt schema、profile digest 规则 | 文档签署、registry lint 通过；无代码 |
| M2x.0 | M2a 之后、实现前 | scope-change note、M2x 专属 owner/security reviewer/exit reviewer、预算、threat-model-m2x.md、架构 v1 §14/M1/M3 更新、schema 版本 ADR、claim matrix、sandbox_matrix.json/VerifiedCellManifest schema | 文档签署；M2x 专属 owner/reviewer/预算明确；schema 版本冻结；无代码 |
| M2x.1 | 2-3 周 | Grant 单次消费（Grant-only）：`(grant_id,use_index)` 唯一、revocation_epoch、外部 epoch、拒绝 stale used_count/now；G-02/G-03/G-07/G-08/G-09/G-10/G-12 结构 | G-M11a；PepReceipt；max_uses>1 不做 |
| M2x.2 | 3-4 周 | Kernel admission + Runtime dispatch：重算 action_digest、lease/generation fencing、budget reserve、tool/intent、verified profile；G-01/G-04..G-06、K/R | G-M11b + G-M12 部分；negative 全断言 |
| M2x.3 | 2-3 周 | Adapter boundary：Adapter 在 AdapterSandboxProfile/verified backend 内；禁止 mint/expand/install.*/display/principal；A 用例 | G-M12 部分；至少一个 Linux Adapter backend 过 V1-V4 |
| M2x.4 | 3-4 周 | SecretBroker：fd/file 验证（assurance=low）、broker_egress、destination allowlist/host binding/host counter；S 用例；delegated_token 后置 | G-M13a；G-M13b not-run；6 sink detection-only |
| M2x.5 | 4-6 周 | Verified sandbox + network：至少一个 Linux backend（bwrap+Landlock+seccomp 或 Docker/Podman）；netns/proxy、DNS/ICMP/metadata/UDS、host counter；SB/N 用例 | G-M14 + G-M15；其余平台 unsupported |
| M2x.6 | 3-4 周 | sealed mount/store：Linux namespace、独立 store、key 只在 verifier、canary；SE 用例含 `/proc/<pid>/root`、ptrace、继承 fd、bind propagation、key 内存 | G-M8；通过前 partial；macOS/Windows convention/unsupported |
| M2x.7 | 1-2 周 | exit review、rollback/kill switch、M3b 交接 | 每个能力有 disable/rollback drill；未跑 negative 标 not-run；M3b 仍需 M2-full + P2/confirmation |

### 10.3 Owner、预算与评审

- Owner：黄麟富（暂兼 M2x owner；M2x.0 可指定他人）。
- Security reviewer：外部独立评审（M2x.0 前指定）；Exit reviewer：Owner + 外部评审。
- 预算候选：6-8 工程人周 + 2 台 Linux CI runner + 300 USD live provider；M2x.0 书面确认。M2 级 owner/预算已存在，但 M2x 专属 owner/预算/exit reviewer 仍未指定。
- 独立安全评审必须签 `threat-model-m2x.md`；没有签署不得进 M2x.1。

### 10.4 回滚与 kill switch

- Grant：撤销全部/按 scope 撤销，epoch 自增，旧 Grant `GrantRevoked`；已发 Grant 不再消费。
- broker_egress：故障时降级到 fd/file（assurance=low）或直接 deny `external_send`；不得静默回退 ambient。
- Verified backend：降级到 deny/claimed；A2/A3 停止 dispatch；记录 `SandboxUnavailable`。
- schema：迁移失败只走备份恢复/前滚，不提供 down migration；数据丢失窗口告警。
- sealed 泄漏：eval UNSCORED、撤销 allowlist、rotate key、quarantine；保留证据，不删除。
- M2x.7 必须演练上述 disable/rollback，未演练不得 exit。

### 10.5 与 M3b 的接口

M3.5 的 Gate/Apply 只消费 M2x 的 Grant 消费与四 PEP；M2x 未完成时 Grant 只能 issued、Apply 只能 dry-run/fixture；M3b 的 adopted 还需 ConfirmationReport + full_confirm + ApprovalGrant(action=adopt)，且需要 P2 30-60 条或独立 confirmation 10-20 条 + 预注册 MDE + 两次独立 run；M2x 完成不等于 M3b 可退出。