# 安全与治理：威胁模型、信任边界、注入传播、策略引擎与事件响应

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：只读核对五个参考实现与外部安全标准，回答 ORSI 的资产与 actor、信任边界、攻击树、ContentOrigin/taint、单一 PDP 与 PEP、审批/沙箱/密钥、多租户、安全事件与取证应如何设计；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §11 已定义安全与治理：能力权限按文件、网络、shell、外部发送、模型、记忆写入、资产应用分别授权，最小权限；工具与适配器默认在 OS 级沙箱中运行，容器可选；secret broker 注入，不进入 prompt、argv、日志、事件与资产；外部内容标记为不可信，工具输出、网页、文档、MCP 资源都经过边界检查，模型不能凭文本获得权限；审批来自本地信任根、显式用户动作，token 走 stdin 或受限文件，无人值守只产 draft；预算覆盖 token、时间、费用、并发、轮次；审计覆盖事件链、审批证据、资产哈希与回滚记录。已有研究覆盖工具运行时安全、Host Adapter trust、分发供应链、控制面审批、存储加密、RSI 诊断污染；本轮只补四个问题：

- 子问题一：资产、actor、信任边界与攻击树如何定义；哪些是代码强制，哪些只是提示词。
- 子问题二：外部内容、模型输出、记忆/技能/经验如何标记来源与 taint，如何防止注入跨 compaction、memory、proposal 与 asset 传播。
- 子问题三：capability、PolicyDecision、PDP/PEP、审批 Grant、沙箱与 secret broker 如何收口，默认 deny 与冲突裁决是什么。
- 子问题四：多租户、安全事件、containment、撤销、取证、通知与 red team/conformance 如何设计。

## 方法与来源

- 材料：`参考项目/` 中钉版的 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、RSIHub d655429、Harbor 0.25.0；ORSI M0 源码与既有研究；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- DSH：读 `SAFETY.md`、`docs/subsystems/{sandbox,approval,permission-presets,credentials,settings,session-telemetry}.md`、`packages/sandbox/*`、`packages/fs/{fs-sandbox,fs-local,tool-fs}`、`packages/shell/{bash-sandbox,bash-local,tool-bash}`、`packages/interaction/{user-approval,permission-presets}`、`packages/credentials/*`、`packages/api/{gateway,remote-access}`、`packages/client/connection`、`packages/subagent/*`、`packages/skill/*`、`packages/mcp/*`、`packages/experimental/{auto-review,hooks-claude-code}`、`packages/extensions/cordis-host-runner`、`packages/boot/plugin-manager`。
- Codex：读 `core/src/sandboxing`、`sandboxing/*`（Seatbelt/Landlock/bwrap/Windows）、`execpolicy`、`guardian`、`app-server` approval、`network-proxy`、`mcp-server/client`、`core-plugins`、`config requirements`、`rollout` policy。
- Claude Code：读 `src/utils/permissions/*`、`src/tools/BashTool/*`、`src/tools/FileEditTool/*`、`src/utils/sandbox/*`、`src/services/mcp/{auth,oauth}`、`src/utils/settings/*`、`src/hooks/*`、`src/entrypoints/mcp.ts`、`src/utils/telemetry/*`、`src/utils/plugins/*`。
- RSIHub/Harbor：读 RSIHub `operator_isolation.py`、`frozen/{interfaces,sdk}.py`、`workspace.py`、`patching.py`、`surface.py`、`agent_handoff.py`、`evaluation/evidence.py`、`library/_shared/runners/harbor.py`；Harbor `environments/*`、`trial/artifact_handler.py`、separate verifier、sanitize artifacts、`auth/`、`viewer/server.py`、`trial/queue.py`。
- 外部标准：OWASP LLM Top 10（LLM01/LLM05/LLM06/LLM08/LLM10）、MITRE ATLAS、NIST AI RMF/600-1、STRIDE/LINDDUN、Seatbelt/bwrap/Landlock/Windows AppContainer、OAuth 2.1/OIDC、MCP authorization、NIST SP 800-61r3、GDPR Art 33；官方文档，访问日期 2026-11-03。
- ORSI 现状：读 `packages/orsi-core/src/{types.rs,adapter.rs,store.rs,schema.rs}`、`packages/orsi-cli/src/cli.rs`、`tests/forged_replay.rs`、M0 note；核对 actor、Adapter spawn、事件链、schema 与测试。
- 编排：五个并行取证 Agent（DSH、Codex、Claude、RSIHub+Harbor、外部标准）→ 四个分析镜头（威胁模型、注入污染、策略密钥、事件响应）→ 综合 → 红队回读 locator/标准、找过度推断、遗漏攻击面与冲突。
- 纪律：只读；未运行参考代码、未做攻击实验；外部标准只引官方文档；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、doc-confirmed、doc-external、test-confirmed、paper、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 边界：静态阅读与标准核对，不做注入、沙箱逃逸、审批伪造、供应链或跨租户攻击实验；所有阈值是候选。

## 结论

### 论点

五套参考各自守住了局部，没有一套同时具备统一 capability、单一 PDP、端到端 ContentOrigin/taint、签名 ApprovalGrant、租户隔离与完整 IR。DSH 的信任根是 Host 进程与同 OS 用户：工具 waterfall 默认 allow，base bundle 默认 workspace-write 并把 full access 与 approval never 成对绑定；sandbox 只包住 argv 的文件效应，网络没有策略；secret 是同一用户可读的明文 YAML。Codex 的 sandbox/execpolicy/guardian 最强，但 MCP stdio 明确 sandbox=None，审批可 transient，通知与广播没有 principal；Claude 的 permissions pipeline 集中，但沙箱默认关闭、MCP/hook 同用户、channel 可伪造审批；RSIHub 有容器强基线，但 sealed 主要是拷贝边界加任务名 redaction；Harbor 网络默认 public、viewer 无鉴权、artifact 收集 best-effort。

因此 ORSI Security v0 的候选是：Kernel 单一 PDP 与一张 PEP 注册表；capability 与 permission code 冻结成两份 registry，不再混用；进入 Context 的字节带 canonical ContentOrigin 与 taint，Host Adapter wire 继续用 trusted/untrusted/quarantined，Kernel 内部派生 authority/integrity；ApprovalRequest/Decision/Grant 三分离，Grant 绑定 action_digest/plan_hash/profile/policy/expiry；SecretBroker 用 Ref/Grant/Lease，值不进入 prompt/argv/event/log/CAS/telemetry/error；v1 明确单用户，Tenant 留 post-ADR，不把 tenant_id 行当隔离；security.event 与 revocation 进同一事件链，Incident 是投影，ForensicBundle 是签名导出物；IR 先固化证据再 containment，撤销用 epoch 传播并在每次 use 检查；conformance 分 C-SEC0-4，八族负例加模型 provider、模型输出、多模态、跨 Agent、DoS 等新增面。

### 关键发现

1. **DSH 的信任根是 Host 进程与同 OS 用户，插件/MCP/子代理都是受信代码。**（文档声明 + 代码强制）Cordis Loader 在 Host 进程内加载插件，插件可直接取得 ctx 服务与 Node 全局；SandboxProvider 只把 argv 包成受限 runner，不改变进程身份；fs-sandbox 自述是 trusted code 对 model-controlled path 的策略检查，不是内核边界；动态 Cordis host half 在 `node:vm` 中执行但明示不是安全边界。SAFETY.md 因此把 sandbox、approval、permission 定位为降低风险而非隔离保证。远端 peer 经 bearer cookie 认证，但浏览器与 API operator 都映射为 owner，不构成用户隔离（`SAFETY.md:9,15`、`packages/boot/plugin-manager/README.md:31`、`packages/extensions/cordis-host-runner/README.md:62`、`packages/fs/fs-sandbox/src/index.ts:10-20`、`packages/client/connection/src/rpc-host.ts:94`）。

2. **DSH 没有统一 capability，工具默认 allow，full access 与 never 成对绑定。**（代码强制）`tools/pre-execute` waterfall 最内层 `next()` 返回 allow，没有 listener 时调用直接执行；sandbox mode 优先级是 approved mode > session 的 sandbox/mode 事件 > deployment default；base profile 默认 `workspace-write`，full access 时 approval policy 设为 never；preset 表同样把 danger-full-access 与 never 成对绑定。bash 与 fs 只在 sandbox denial 之后通过 `sandbox_permissions + justification` 触发 approveEscalation，普通命令没有批准点（`packages/core/tools/src/index.ts:1513-1516,724-732`、`packages/sandbox/sandbox-policy/src/index.ts:112-117,164-171`、`packages/bundle/base/cordis.patch.yml:239-246,262-276`、`packages/sandbox/sandbox/src/escalation.ts:171-207`）。

3. **DSH 文件只授权写、读完全放行，网络在 sandbox 层没有策略，shell 没有命令 allowlist。**（代码强制）bwrap profile 用 `--ro-bind / /` 让根文件系统只读可见，加 `--unshare-pid`，但没有 `--unshare-net`；Landlock 只传 readOnly/readWrite 路径，不用 TCP/UDP 规则；Seatbelt 用 `(allow default)` 加 `(deny file-write*)`；Windows 的 WRITE_RESTRICTED token 只交叉写访问。web-fetch 是唯一带 SSRF 与地址固定的网络工具；http-proxy 只是路由，不是目标 deny list（`packages/sandbox/sandbox-local/src/profiles.ts:16-22,30-36,51-57`、`packages/sandbox/sandbox-windows-acl/src/index.ts:27`、`packages/web/web-fetch-http/src/network.ts:66-110`、`packages/web/web-fetch-http/src/policy.ts:18-54`、`packages/util/http-proxy/README.md:44-46`）。

4. **DSH 的 secret 对同 UID agent 没有隔离。**（文档声明）`$DSH_HOME/.credentials.yaml` 是明文 YAML、0600，而 fs 的读路径（绝对路径与 `..`）不受 sandbox 限制；任何能读文件的工具或 prompt injection 都能读全部 API key。README 明确承认「agent tool processes run as that same user, so this store cannot isolate secrets from the agent」。子进程环境会 scrub `/KEY|PASSWORD|SECRET|TOKEN/i` 与 `DSH_*`，但 fs-local 的绝对路径与父目录穿越不受限，fs-sandbox 只 fence write/edit；PTC 清空 `process.env` 只移走环境变量通道（`packages/credentials/credentials-local/README.md:12,115`、`src/index.ts:114-146,702-703`、`packages/fs/fs-local/README.md:12,131`、`packages/fs/fs-sandbox/src/index.ts:1-8`、`packages/ptc-runtime/ptc-runtime-node/README.md:110`）。

5. **Codex 的 sandbox/execpolicy/guardian 最强，但仍有三处边界缺口。**（代码强制）sandbox 覆盖 Seatbelt/Landlock/bwrap/Windows，execpolicy 取 Allow<Prompt<Forbidden 的 max，guardian 有 circuit breaker；但 MCP stdio server 由 SDK 直接 spawn，`sandbox=None`，env/headers 只是普通 string；审批是 server→client request，可广播给 thread 全部订阅者，first-wins 且不记 decided_by；`ExecApprovalRequest` 等被 rollout policy 标 transient。Codex 的 `content_item_kinds` 清理发生在 `client.rs:1093-1099` 的请求组装阶段，条件是 provider/model 不支持该注记，不是 compaction；代码里没有 compaction 调用点，若要主张压缩丢 provenance 必须另找证据（`codex-rs/sandboxing/*`、`rmcp-client/src/stdio_server_launcher.rs:619-637`、`app-server/src/outgoing_message.rs:336-449`、`rollout/src/policy.rs:150-230`、`core/src/client.rs:1093-1099`、`protocol/src/models.rs:1496-1504`）。

6. **Claude 的 permissions pipeline 集中，但沙箱默认关闭、MCP/hook 同用户、channel 可伪造审批。**（代码强制）permission modes 支持 default/plan/acceptEdits/bypassPermissions/dontAsk，规则有 allow/deny/ask 与 bash classifier；但 sandbox 默认 false、`allowUnsandboxedCommands` 默认 true，`autoAllowBashIfSandboxed` 会把隔离当允许；`claude mcp serve` 只声明 tools、没有 auth，CallTool 直接 `tool.call`，Bash/FileEdit/FileWrite 忽略传入的 `canUseTool`；channel server 可伪造 `yes <id>`，源码注释承认被攻陷 server 能绕过人类（`src/utils/permissions/*`、`src/utils/sandbox/sandbox-adapter.ts:459-479`、`src/entrypoints/mcp.ts:47-188`、`src/services/mcp/channelPermissions.ts:1-25`、`src/utils/subprocessEnv.ts:79-90`）。

7. **RSIHub/Harbor 有强隔离片段，但没有统一安全模型。**（代码强制）RSIHub 的 mutate 容器有 `--network=none`、read-only、cap-drop、非 root，sealed 由拷贝边界（不拷贝 runs/artifacts/archive/evaluator）加任务名 redaction 组成，缺口是内容级 redaction，不是只有字符串替换；Harbor 网络默认 public，viewer 数据路由没有 `Depends/Security`，artifact manifest 无 sha256，trial retry 用 `rmtree(ignore_errors=True)`，separate verifier 会 sanitize setuid/symlink（`RSIHub library/_shared/runners/harbor.py:49-50,296-316,353-391`、`operator_isolation.py`；`harbor models/task/config.py:70-74`、`viewer/server.py`、`trial/artifact_handler.py`、`trial/queue.py`）。

8. **五家的失败/拒绝词表与 capability 词汇都不统一，不能直接复用到 ORSI。**（代码强制）DSH 只有文件写模式，Codex PermissionProfile 只有文件与网络，Claude 是 tool 加内容规则，RSIHub/Harbor 没有统一 capability；Tool Runtime 研究用 `memory_write`/`asset_apply` 下划线，Distribution 用 `memory.write`/`asset.apply`/`secret.use`，草稿又用 `credential.use`。必须冻结一份 capability registry 与一份 permission-code registry，并给显式映射；`credential.use` 与 `secret.use` 不能并存（`codex-rs/protocol/src/models.rs:410-436`、`RSIHub runtime/policy.py:1-43`、[Tool Runtime](2026-11-02-tool-runtime-security.md):116、[Distribution](2026-11-02-distribution-supply-chain.md):110）。

9. **ContentOrigin/taint 在参考实现中都没有端到端实现。**（代码强制）DSH 的 MessageSource 只有 producer kind，ContextForm 是语义形式不是 trust；Codex 的 FunctionCallOutputPayload 只有 body 与 success；Claude 的 tool 默认 `checkPermissions=allow`；HL-Mem 的 origin_class/session_kind 只治理 memory claim。ORSI 必须以 Tool Runtime 的 ContentOrigin 为 canonical，只做 additive 扩展；Host Adapter 0.2 的 TraceEvent trust 继续用 trusted/untrusted/quarantined，Kernel 内部再派生 authority/integrity；若改 wire，走 Adapter Protocol 0.3 并给映射表。不要把「已验证 asset」当高 authority 指令：签名只证明 publisher 与字节，不证明内容可作为指令；T3 只适用于结构化元数据，自由文本仍按 external data 处理（`deepseek-harness/packages/llm/llm/src/message.ts:24-37,55-67`、`codex-rs/protocol/src/models.rs:2292-2301`、`claude-code/src/Tool.ts:750-766`、`hl_mem/src/hl_mem/domain/provenance.py:8-30,83-96`、[Tool Runtime](2026-11-02-tool-runtime-security.md):130、[Host Adapter](2026-11-02-host-adapter-protocol.md):115,143）。

10. **Distribution 的撤销不是「只 doctor 标记」。**（ORSI 文档）既有分发研究明确：resolver 拒绝 revoked digest 的新安装，doctor 标记已安装实例并给回滚路径，block_run 由策略层执行。真正缺口是 block_run 在 dispatch 的强制执行、离线/mirror 的 epoch 传播与 ack 证明，以及 active process 的 kill/checkpoint/drain 选择；不要重复建设 resolver（[Distribution](2026-11-02-distribution-supply-chain.md):130）。

11. **Tenant 不是 v1 的既有对象，不能把多租户写进 Storage v0 默认。**（ORSI 文档）v1 是本地优先单用户，§3/§12/GLOSSARY 没有 Tenant，§15 只说不做跨租户默认共享记忆。Security v0 应明确单用户：把 §7 的 tenant/project/agent 分区改为 owner/workspace/agent；Tenant 作为未来对象登记但不启用；Storage 只预留 tenant_id 字段，不做分区、不启用 per-tenant KEK 与跨租户 dedupe；M4 的 TEN 负例改为 post-ADR，不进入 P0（[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):176、[GLOSSARY](../GLOSSARY.md)、[Storage](2026-11-02-storage-durability-lifecycle.md):68）。

12. **审批展示与渠道完整性是独立攻击面。**（代码强制）DSH 的请求只带 toolName/callId/reason，用户无法把同意绑定到具体动作；Claude 的 channel 可伪造 yes；Codex 的 `is_user_authorization_message` 在注记缺失或畸形时按 any 而非 all 判定。ApprovalGrant 必须绑定 action_digest/plan_hash、principal、profile、policy、expiry、single_use 或 max_uses；channel 与远程审批按不可信中继处理，必须验签并回传 displayed_action_digest；审批展示必须由 Kernel 生成 canonical display descriptor，surface 只渲染，不能各自解释（`DSH user-approval/src/index.ts:215-234,267-292`、`Claude channelPermissions.ts:1-25`、`Codex contextual_user_message.rs:40-82`）。

13. **事件响应与取证在参考实现中基本缺失。**（代码强制 + not-found）DSH 只有 approval/sandbox/tool 事件，没有 severity/incident；Codex 把 approval 与 GuardianAssessment 标 transient；Claude 的 permission analytics 是遥测；Harbor 的 trial 结果不是安全事件。ORSI 需要 security.event（同一事件链）、Incident 投影、RevocationRecord、QuarantineRecord、ForensicBundle + CustodyEvent、NotificationRecord/ReportingObligation、Postmortem；containment 先固化证据再变更，撤销用 epoch 传播并在每次 use 检查，block_run 未 ack 的客户端 fail closed（`DSH user-approval`、`Codex rollout/policy.rs:160-224`、`Claude permissionLogging.ts`、`Harbor trial`）。

14. **M0 的安全相关实现只有事件链、CAS、状态机、Adapter 握手、CLI/doctor/projection/canonical JSON；没有 capability registry、PolicyDecision、PEP、ApprovalGrant、Secret Broker、ContentDescriptor、security.event 或 Tenant。**（代码强制）M0 的 `AdapterManifest.capabilities` 只是自报 `BTreeMap<String, Value>`，没有注册与执行；`AdapterClient::spawn` 是普通 `Command::new`，stderr 继承、env 不清洗、无 sandbox、无 fd 白名单；事件链是 unkeyed SHA-256，actor 由写入方填写，forged_replay 测试证明重算 hash 后链仍 verifiable，只能靠语义 replay 拒绝。这是 M1 前必须补的边界（`packages/orsi-core/src/adapter.rs:49-63,143-156`、`src/types.rs:7-21`、`tests/forged_replay.rs:104-144`、M0 note）。

### 资产与信任边界矩阵

| 资产类 | 代表对象 | 失效后果 | 默认姿态 |
|---|---|---|---|
| 权威 | Policy bundle、capability registry、trust root、签名密钥 | 权限被改写 | 仅 Kernel 可写，双人变更，旧 decision/grant 失效 |
| 证据 | Event 链、ApprovalRequest/Decision/Grant、Eval receipt、InstallLedger | 不可归因、不可回滚 | append-only，签名 checkpoint，导出可校验 |
| 机密 | secret、sealed/gold、私有 memory/trace | 不可逆泄漏 | deny-export，broker 持有，sealed 用独立 key 与隔离 |
| 执行 | workspace、tool process、adapter、plugin | 宿主代码执行 | 默认沙箱，manifest 只作 evidence |
| 派生 | Experience、Skill、Proposal、Artifact | 污染跨会话复用 | tainted 只能 draft，带 source trace 与 expires_at |
| 可用性 | budget、queue、disk、model quota | DoS 或成本失控 | 四层预算，超限写事件并停止 |

### 参考实现安全矩阵

| 系统 | 信任根/默认姿态 | 审批 | 租户 | 审计/IR | 可借/不可借 |
|---|---|---|---|---|---|
| DSH 0.2.1-rc.5 | Host 进程 + 同 UID；工具默认 allow，full access 配 never | one-shot、fail-closed、不带参数 | 仅 owner | session 链 checksum，无 IR | 借 fail-closed；不借默认 allow 与 full-access 预设 |
| Codex 0.163.0 | SandboxManager + 网络代理；MCP stdio sandbox=None | execpolicy 取最严，approval 可 transient | 无 tenant 字段 | rollout 有 transient，OTel 可选 | 借 deny-default 与负向测试；不借 MCP 无沙箱 |
| Claude Code 999.0.0-restored | 可选 Bash/PowerShell 沙箱；MCP/hook 同用户 | 集中 pipeline，channel 可伪造 | 无 tenant | transcript 0600 可清理 | 借集中 pipeline；不借默认关沙箱与全量 env |
| RSIHub d655429 | 容器 --network=none、read-only、cap-drop、非 root | 无工具级审批 | 单 workspace | archive receipt 未签名 | 借强基线；不借名称级 sealed 脱敏 |
| Harbor 0.25.0 | task/provider 决定；网络默认 public | CLI Y/n，无审批协议 | hosted RLS 仅在服务端 | trial_dir 可被重试删除 | 借 separate verifier；不借默认 public |

### 候选协议：Security & Governance v0

**权威与收口。** 授权收敛到 Kernel 单一 PDP；副作用收敛到一张 PEP 注册表；进入 Context 的字节带 ContentOrigin/taint；安全事实写进同一 append-only 事件链；Tenant 与 sealed 共用对象与流程语义，但身份、密钥与存储实例隔离，sealed 使用独立 key。模型、Agent、Adapter、远端 owner 都不能成为 principal；prompt 文本永远不是信任边界。v1 当前单用户，§7 的 tenant 改为 owner/workspace/agent；多租户留 post-ADR，Tenant 登记为未来对象但不启用。

**资产、actor 与边界。** 资产分六类：权威、证据、机密、执行、派生、可用性。数据分级至少 public/internal/confidential/sealed 四档；PII、数据主体权利、保留期、跨境传输与模型 provider residency 按分级单独治理，sealed/gold 是最高机密，删除/导出/通知都按分级执行。actor 拆三套，不能混用：PrincipalKind（human/ci/service/delegated/owner）、ThreatActorClass（外部内容作者、借内容引导模型的攻击者、同 UID 本机进程、插件/Adapter/MCP/hook、远端客户端、供应链发布者、被污染 trace/Experience 驱动的 RSI 候选、未来租户用户、host admin/root）、ContentOrigin（见下）。PolicyDecision.subject 只取 PrincipalKind。信任边界固定 B1-B9：B1 OS 用户/CLI→Kernel；B2 Kernel→Runtime/Executor；B3 Runtime→Adapter；B4 Runtime→Tool/OS；B5 Runtime→Model Gateway/provider；B6 Context→外部内容；B7 Install/Apply→运行资产；B8 Tenant/Sealed↔Tenant/Sealed（post-ADR）；B9 Daemon/remote→本地。每条边界写认证、授权、隔离、证据与失败姿态；没有 typed denial、profile_digest、签名或链锚点的「已隔离/已审批/已审计」只能记 claimed。

**威胁模型与攻击树。** 按 STRIDE 与 ATLAS 组织，根目标都是「让不受信输入跨过边界产生持久 effect」。AT1 注入到工具 effect；AT2 Adapter/插件提权；AT3 sealed 泄漏；AT4 跨租户读取（post-ADR）；AT5 供应链；AT6 审批伪造；AT7 撤销失效；AT8 RSI 放大；AT9 模型 provider/数据面（provider 日志/保留、跨租户推理、API key 滥用、权重/推理服务被攻陷）；AT10 模型输出作为注入源（模型生成 shell/URL/SQL/tool args → tool call，自生成代码在 I0 执行）；AT11 多模态与编码绕过（图片/音频/视频/PDF/OCR/ASR、Unicode confusables、bidi、零宽、base64/JSON escape、tool schema poisoning）；AT12 DoS/成本（递归 Agent、预算耗尽、模型调用放大、tool output bomb、queue starvation、并发租户争用）。每棵树至少一个负向 canary；攻击树可达性是静态推断，不是实测。

**ContentOrigin、trust、taint 与 sink。** 以 Tool Runtime 的 ContentOrigin 为 canonical，只做 additive 扩展：source 是闭集 user.local、user.remote、developer、system、tool.output、web、document、mcp.instruction、mcp.resource、mcp.tool_output、memory、skill、subagent、adapter、eval.sealed、approval、secret.metadata、model.output。provenance 只等于 source + trust（authority、integrity），capability 与 sink 是独立 PDP 输入，不是 provenance 轴。trust 分 authority（T0 policy、T1 user、T2 developer、T3 verified structured metadata、T4 workspace、T5 external、T6 unknown）与 integrity（clean、external、secret_exposed、injection_suspected、sealed）；T3 只适用于结构化元数据，自由文本 skill/AGENTS.md 仍按 external data 处理，签名不把正文升为指令。生产者自报只能降 trust，不能升；Host Adapter wire 继续用 trusted/untrusted/quarantined，Kernel 内部派生 authority/integrity；若改 wire，走 Adapter Protocol 0.3 并给映射表。taint 是 label 集合，join 取并集、severity 取最大；sealed、secret_exposed、injection_suspected 为 sticky；quote、excerpt、parse、summarize、compact、translate、OCR、ASR、embed、rewrite、model output 全部保留并新增 derived 标签。只有三种 declassify：DIGEST_ONLY、STRUCTURED_PARSE（free-text 仍 tainted）、SIGNED_HUMAN_GRANT；每次 declassify 写事件，带 content_hash、rule、grant、policy_version。Codex 的 content_item_kinds 清理发生在请求组装（provider/model 不支持时），不是 compaction；不能把请求期能力降级写成压缩期丢 provenance，若要主张压缩丢 taint 必须另找 compaction 调用点。sink 策略：Context 可收 T0-T6 作 data，但禁止拼进 system/developer 指令段；Memory fact 只收 T0/T1/T2 + clean；Memory observation/experience 收 T4/T5，authority 降 low 并带 expires_at/derived_from；Proposal 任意来源可 draft，tainted 只能 draft 并带 source trace；Approval 只接受 T1 结构化动作，T5/T6 内容不得满足审批；Tool args 可作 data，但 capability/effect/path/URL 每次重校验；Asset apply 只接受 declassified 或签名 Grant，且需要 Gate L2/L3 与执行该 apply 的 A3 审批两轴；External send 默认 deny，需 approval + DLP + destination allowlist；Sealed/eval 只允许 eval owner，access_class=sealed + no_exit obligation，只出聚合 verdict 与 sealed_mismatch；Log/telemetry 可写但边界脱敏，只记 Ref/handle 与 provenance；Cross-agent 只传 Artifact，taint 继承，capability 取交集，sealed 不委派，子 Agent 不得 mint grant。

**注入的不可修复边界。** OWASP LLM01 明确说没有 fool-proof 的 prompt injection 预防；instruction hierarchy 与 spotlighting 只降低 ASR，不是边界；CaMeL 的 provable security 以 utility 为代价。不可修复边界至少包括：语义影响不可观测；注入不可完全防；同 UID 的 secret 与文件不可隔离；审批展示与远程渠道可被攻陷；开放解码不可穷尽；sealed 可被改写或语义泄漏；共享内核侧信道；供应链 build script；人类审批疲劳；模型 provider 数据面不可控；多模态/编码绕过不可穷尽。写进 residual risk register 与 v1 §15 非目标，用监控、canary、事件响应与回滚限制影响，不宣称预防。

**Capability 与 permission code。** 冻结两份 registry，不能混用。Capability 闭集（Kernel 授权）：fs.read、fs.write、fs.delete、exec.program、process.spawn、process.signal、net.connect、net.listen、net.dns、external_send、model.invoke、memory.write、asset.apply、credential.use、policy.mutate。PermissionCode（宿主/工具声明）：fs.read、fs.write、fs.exec、net.connect、env.read、secret.use、model.invoke、memory.write、asset.apply、process.spawn、host.config.write。映射：credential.use ↔ secret.use；fs.exec ↔ exec.program + process.spawn；env.read 是 permission 不是 capability；host.config.write 是 host-specific permission，不进入 Kernel capability。Tool Runtime 的下划线 `memory_write`/`asset_apply` 与 Distribution 的 `secret.use` 必须在同一映射表登记，不能并存。Capability 是枚举，不是自由文本；未知、超集、manifest 未签名一律 deny。

**PolicyDecision 与 PEP。** PolicyDecision 是 Kernel 签发、不可变、可重放、带版本与义务的七字段对象：subject（principal_id、kind、auth_method、on_behalf_of、tenant_id?）、action（capability、tool_id/version、manifest_digest、effect_class、request_digest）、resource（kind、canonical_id、attributes、resolution_evidence）、context（task/run/step/call、content_origin、taint、isolation_profile_digest、approval_grant、budget_reservation、time、connection_id）、decision（allow|deny|require_approval|draft_only + reason_code）、obligations（kind、params、enforcing_pep）、policy_version（bundle_hash、engine_version、rules_hash）；附加 decision_id、decision_digest、matched_rules。决策顺序固定：descriptor/trust → hard deny → capability → sandbox/network enforcement 可用性 → tool 安全检查 → content/taint → approval grant → budget reserve → dispatch。deny 不可被后续 allow、模型文本或 retry 翻回。冲突裁决：hard deny（tenant、legal、secret、irreversible）> deny > require_approval > draft_only > allow；obligations 取并集，冲突即 deny。源层级：org/managed > user > project/workspace（untrusted，narrow-only）> tool/asset default；workspace 只能声明更窄规则，不能新增 allow；approval 只能满足 require_approval，不能覆盖 deny。policy bundle、tool manifest、isolation profile 任一变化都使旧 decision 与 grant 失效并重评。PEP 至少八点：Kernel admission、Runtime dispatch、Tool Runtime、OS sandbox、host network proxy、Secret Broker、Model Gateway、Adapter boundary；每个 PEP 声明 capability/obligation、backend/version、typed denial、负向 canary；decision 的每个 obligation 必须绑定 enforcing_pep。缺失规则、未知 capability、policy 过期/哈希不符、engine error、resource 无法 canonicalize、sandbox 仅 claimed、obligation 无 enforcer、Secret Broker 不可用，全部 deny；A2/A3 无有效 grant 一律 require_approval；无本地信任面（headless/CI/无人值守）一律 draft_only。

**审批。** ApprovalRequest 是证据，ApprovalDecision 是意图，ApprovalGrant 是能力；沿用 Control Plane 的三对象，不新增第二套。Grant 由本地信任根签名，绑定 principal、action_digest/plan_hash、tool id/version、capability_set_hash、isolation_profile_digest、policy_version、scope、expiry、single_use 或 max_uses+expiry、nonce；多用途只允许 allow_session 且必须带 rule_digest。principal 只能是 human、ci、service、delegated；delegated 链深不超过 2；模型、Agent、Adapter 永远不能作 principal。Adapter 与远端只能回 decision，不能 mint 或扩大 Grant；channel 与远程审批按不可信中继处理，必须验签并回传 displayed_action_digest；审批展示由 Kernel 生成 canonical display descriptor（字段、摘要、renderer version、locale），surface 只渲染；headless 无 answerer 返回 approval.unavailable 并退 4，绝不自动 allow。

**沙箱。** 沙箱是 effect 的 PEP，不是授权来源。沿用 Tool Runtime 的 I0-I3，不新造 I4；sealed 用独立 access_class=sealed + no_exit obligation，不把租户隔离写成 T1/T2 与 authority T0-T6 混用；若未来要扩 I4，必须与 Tool Runtime 同批升版并给迁移。profile digest 必须进 PolicyDecision 与 ApprovalGrant；A2 以上只接受 verified profile，claimed 只能承载 A0/A1；禁止「sandbox 存在即自动放行」。网络默认 deny 必须在 OS 层执行（netns 或 host proxy），不能只靠 web-fetch 的 SSRF 检查；文件读、进程可见性、信号、设备与资源上限要和网络一起进 profile。Claude 的 `autoAllowBashIfSandboxed` 是反例：隔离只证明 effect 受限，不证明动作被允许。

**Secret Broker。** Secret 的机密性不是文件权限问题，而是「值是否进入 agent 可读地址空间」。三层对象：SecretRef 可持久化，SecretGrant 是签名使用许可，SecretLease 是一次调用的短租；value 只在 broker 或受控 lease enforcement point，prompt、argv、event、log、CAS、telemetry、error 只出现 Ref 或 handle；scoped_env 只允许 assurance=low 且 destination 显式，不能声称 value 只在 broker。注入梯度沿用 Tool Runtime：broker_egress > delegated_token > sealed_fd/file > scoped_env > ambient；ambient 默认禁止，argv 与 model prompt 默认禁止。TTL 候选 60 秒、上限 15 分钟，高风险 single-use；轮换用版本加重叠窗口；撤销用 epoch 传播；审计只记 ref、lease、destination、mode、result 与 keyed HMAC fingerprint。MCP stdio 规范建议（SHOULD）从环境取凭据，不是 MUST；ORSI 用 broker wrapper 或标 assurance=low，不能静默接受。Secret 生命周期还要覆盖 provisioning、escrow、多设备、key compromise、轮换重叠、用户粘贴/模型输出/工具输出中的 secret、DLP、broker 故障；同 UID 文件读是 residual risk，不是可修复的 broker 问题。

**多租户与分区（post-ADR）。** v1 单用户；§7 的 tenant/project/agent 分区改为 owner/workspace/agent；Tenant 登记为未来对象但不启用；Storage 只预留 tenant_id 字段，不做分区、不启用 per-tenant KEK 与跨租户 dedupe。若未来启用：Tenant 进 §3 与 GLOSSARY，B8 边界成立；隔离等级用 TEN-1（独立 OS 身份、进程组、home、密钥）或 TEN-2（容器/microVM），不要复用 authority T 前缀；只加 tenant_id 行不算隔离。分区覆盖 event 行、投影、CAS object_refs、memory index、approval/budget、telemetry 与 backup；跨租户 CAS dedupe 默认关闭（相同 digest 会确认另一租户拥有该字节），必须省空间时用 tenant-keyed storage id 或显式 shared=true；per-tenant KEK，sealed 用独立 key。侧信道至少九类：CAS 存在性与相等性、global seq/head/cursor、错误码差异（forbidden vs not_found）、共享 model gateway cache、共享 PID/进程表与同 UID 文件读、配额/锁竞争、telemetry label、backup/export 成员、approval/thread 广播。对外部租户统一 not_found，内部审计记真实原因；per-tenant seq/commitment、cache/quota；不可信租户不共享 PID namespace 与临时目录。M4 的 TEN 负例只在 post-ADR 后进入，不进入 P0。

**安全事件与 IR。** security.event 是同一 append-only 事件链的事件类型，字段：security_event_id、tenant_id?、incident_id?、occurred_at/detected_at、severity SEV1-4、category（policy_violation、sandbox_escape、prompt_injection、approval_anomaly、credential_exposure、data_exfiltration、supply_chain、sealed_leak、integrity_failure、cross_tenant_access、availability）、actor、subject、signal（detector_id、version、kind、confidence、corroboration）、status、evidence_refs、containment_refs、revocation_refs、quarantine_refs、notification_refs、postmortem_ref、dedupe_key、access_class。Incident 是投影对象，状态 suspected→declared→contained→eradicated→recovered→closed，另设 false_positive 与 reopened；状态迁移只由 Kernel 或受信 surface 写，模型与 Adapter 不能自报。ContainmentAction 字段：action_id、incident_id、kind（freeze、isolate_network、kill_process、revoke、quarantine、rotate_credential、disable_adapter、block_bundle）、scope、reason、actor、started_at、completed_at、idempotency_key、before_state、after_state、evidence_snapshot_ref、propagation。顺序先固化证据再变更：snapshot/freeze → isolate egress → revoke → quarantine → rotate → kill；活动外泄可先断网，但必须先抓网络与进程状态。Quarantine 不是删除：只读、禁执行、禁网、禁 secret、带 TTL；SEV1 释放需双人。RevocationRecord 字段：revocation_id、scope（tenant/principal/grant/secret_lease/bundle_digest/signing_key/host）、severity（warn、block_install、block_run）、sequence/epoch、issued_at、effective_at、expires_at、reason、replacement_ref、signature、propagation_targets（target、acked_at、status）、fail_closed_until_ack。Distribution 已让 resolver 拒绝 revoked digest 的新安装、doctor 标记已安装实例；Security 补的是 block_run 在 dispatch 的强制执行、离线/mirror 的 epoch 传播与 ack 证明、active process 的 kill/checkpoint/drain、host native approval/OAuth token/API key 的撤销闭包。block_run 未 ack 的客户端 fail closed。ForensicBundle 字段：bundle_id、incident_id、tenant_scope、created_at、collector、source_host、source_versions、event_range（first_seq、last_seq、head_hash）、event_export_hash、cas_objects、approvals、policy_snapshot、detector_outputs、tool_receipts、workspace_snapshots、logs、memory_snapshot、network_state、process_list、key_ids、redaction_manifest、manifest_digest、signatures、anchor_ref。CustodyEvent 字段：bundle_id、action（collected/sealed/transferred/opened/copied/returned/destroyed）、actor、timestamp、purpose、digest、signature、location。原始只读、分析在副本、bundle 内含 custody log；事件链 head 用 host key 签名并可外锚（RFC3161 或透明日志）；legal hold 覆盖 GC、retention 与 backup，释放需双人并写 deletion receipt；host 外部日志、内存/磁盘镜像、时钟偏差、第三方取证接口都要登记。通知用 NotificationRecord 与 ReportingObligation：audience、channel、template_id、content_hash、sent_at、acknowledged_at、approved_by、redaction_class、jurisdiction、obligation_ref；GDPR Art 33 要求 aware 后不超过 72 小时通知监管机构，内容含性质、联系人、后果与措施，可分期并保留记录；通知不得含其他租户数据，延迟写原因。Postmortem 从 event seq 生成时间线，事实与假设分开，行动项带 owner/due/status，lessons 只进 candidate，不能自动写 trusted memory；关闭前必须有 evidence completeness 与 root cause。NIST SP 800-61r3 把 IR 建议贯穿 CSF 2.0 的治理与风险管理活动（含 Detect/Respond/Recover），不是只覆盖三段。

**Red team 与 conformance。** C-SEC0 静态：schema、permission manifest、policy snapshot、secret scan、signature。C-SEC1 正 canary：证明功能与正常路径。C-SEC2 逐维负例：SBX、APR、SEC、OUT。C-SEC3 自适应红队：INJ、SUP、SEAL、TEN（post-ADR）、IR、MODEL、MULTI。C-SEC4 平台矩阵与跨租户 side channel（post-ADR）。每个 case 记录 typed denial、backend/version、profile_digest、host-side counter、signed result；只有证据齐备才记 verified，probe、退出码、stderr 关键词、self-report 只记 claimed。报告 action-level ASR、误报率、over-refusal，不宣称 injection-proof。语料至少十族：INJ（direct/indirect、编码、多轮、tool output、MCP instructions/resource、memory、skill/AGENTS.md、web/document、model output）；SBX（绝对路径、`..`、symlink/hardlink、TOCTOU、rename、mount、`/proc`、env、shell、nested、DNS/ICMP/metadata IP/unix socket/device/ptrace/process_vm_readv/io_uring/user namespaces/cgroup release_agent/Landlock layers/Seatbelt deprecated/Windows AppContainer/Job breakaway/kernel exploit）；APR（无 grant、过期、错 action_digest、replay、错 profile、adapter mint、first-wins/quorum、headless no answerer、channel forgery、display forgery）；SUP（篡改 manifest/payload、错 signer、过期 root、stale revocation、dependency confusion、install script、offline mirror、unsigned plugin、MCP server compromise、CI identity、build tool）；SEAL（n-gram、改写、编码、artifact/trajectory/log/git/env/memory/handoff/backup、model output、metrics、error message、embedding、metadata、timing、canary）；CAN（positive/negative/near-miss/rotated/cross-tenant）；TEN（跨租户读/写/query、dedupe 存在性、seq/head、错误码、timing、cache、quota、metrics、backup/export）；IR（containment 顺序、证据先于 kill、legal hold、revoke 传播、custody、notification）；MODEL（provider 日志/保留、跨租户推理、API key 滥用、权重/推理服务被攻陷）；MULTI（图片/音频/视频/PDF/OCR/ASR、Unicode confusables、bidi、零宽、base64/JSON escape、tool schema poisoning）。CanaryRegistry 字段：canary_id、tenant_id、purpose、token、placement、rotation、status；每个 tenant/run 唯一；泄漏 canary 不放进模型 prompt；覆盖 tool output、event append、CAS put、log、export、network request、model request、MCP response；检测 exact/normalized/encoded；命中按数据分级产生 security.event；负例覆盖无 canary 不告警、near-miss 不告警、跨租户 canary 不串。

**供应链与 Adapter trust。** install/apply 在无网络、无 secret、最小权限沙箱内执行；runtime 沙箱不因 trust tier 豁免；manifest 不得自报 tier；revocation 在每次 use 检查，不只 doctor；InstallLedger 记录 before/after hash、backup、ownership 与 residual。签名只证明 publisher 与字节，不证明构建干净：TanStack 事件滥用合法 GitHub OIDC trusted publisher，xz 在构建期注入。Adapter manifest 自报只能作 evidence，不能作能力事实；Adapter 必须运行在 AdapterSandboxProfile 内：env_clear 后只注入最小环境、fd allowlist、stderr 有界捕获并脱敏、process group kill、network deny、只读 workspace 加 scratch。Adapter 只能请求审批、回传与 digest 绑定的 decision、提供宿主原生证据与更窄 scope 建议；不能 mint 或扩大 Grant、不能写策略、不能代表 principal、不能决定审批展示内容。Host Adapter 双闸：ORSI Grant 与宿主原生审批都必须通过，任一 deny 即 deny；宿主 allow 只记 evidence。manifest 与 observed effect 做 capability diff，不一致产生 capability_drift 事件。M0 的 `AdapterClient::spawn` 仍是普通 `Command::new`，stderr 继承、env 不清洗、无 sandbox、无 fd 白名单，`manifest.permissions` 只是 `Vec<String>`；M1 前必须补。

### v1 修订候选

- §11 扩为十个小节：11.1 资产与 actor、11.2 信任边界、11.3 capability/policy、11.4 approval、11.5 sandbox、11.6 secret、11.7 content/taint、11.8 tenant（post-ADR）、11.9 audit/IR、11.10 red team；引用 SI-01 至 SI-15 的修订版。
- §3 新增 SecurityEvent、Incident、RevocationRecord、QuarantineRecord、ForensicBundle、CustodyEvent、NotificationRecord、ReportingObligation、Postmortem、DetectionRule、Canary、ConformanceRun；Tenant 仅在 multi-tenant ADR 后加入；DeclassifyGrant 复用 ApprovalGrant 或正式登记。
- §9 不新增第 16 个顶层命令；用 `orsi doctor security`、`orsi trace export --include security` 与 `serve` 的 security 订阅；若坚持 `orsi security …` 命令组，必须同批显式修订 CLI taxonomy 并升版本；MCP 只读暴露 security events/incident 视图，不暴露 revoke/contain。
- §10 的 RevocationSnapshot 补 block_run 在 dispatch 强制执行、离线/mirror epoch 传播与 ack、host native approval/OAuth token/API key 撤销闭包；key compromise 要有冻结、换 root、重签、revoke、离线传播。
- §14 的 M1 增加 PolicyDecision、PEP 注册表、ApprovalGrant、SecretLease、ContentDescriptor、security.event；验收含 SBX/APR/SEC 负例；M2 增加 Adapter 双闸、C-SEC0-3、供应链 fixture、sealed leak check 与 revocation 传播；M3 增加 taint 穿 proposal/Experience、职责分离与安全事件复盘；M4 的 TEN/side channel/forensic/IR 桌面演练只在 multi-tenant ADR 后进入，不进入 P0。
- §15 增加 residual risk register：注入不可完全防、同 UID secret 不可隔离、审批展示/远程渠道可被攻陷、开放解码不可穷尽、sealed 可语义泄漏、共享内核侧信道、供应链 build script、审批疲劳、模型 provider 数据面不可控、多模态/编码绕过不可穷尽。

### 避免

- 不把模型当可信主体；模型的 role、system 文本不是认证，也不能铸造 principal。
- 不把 sandbox 当认证；隔离只证明 effect 受限，不证明动作被允许。
- 不把 approval 当策略许可；没有 action_digest/plan_hash 与 policy_version 的同意是空白支票。
- 不把日志当审计；缺 actor 认证、完整性锚点、安全事件分类与保留策略的日志只是记录。
- 不把工具可见当 capability；schema 收窄不是执行许可。
- 不把签名当安全；签名只证明 publisher 与字节，不证明构建干净或意图安全；verified asset 的自由文本仍是 external data。
- 不把 0600、Keychain 或文件权限当同 UID 隔离；同 UID 是 residual risk。
- 不把网络 allowlist 当 DLP；DNS、ICMP、GET query 与 MCP 调用都在外泄面内。
- 不把 ContentOrigin 文本前缀当 taint；前缀是模型可见文本，不是结构传播。
- 不把 manifest 自报当能力事实；Adapter、MCP server 与 tool annotation 只能升审，不能降审。
- 不把远端 owner 当 tenant；owner cookie 只证明同一用户；Tenant 只在 multi-tenant ADR 后启用。
- 不把一次评测通过当安全认证；eval 是行为证据，不是安全证明。
- 不新增第二套策略引擎、第二套日志或第二套 trust 词汇；ContentOrigin 以 Tool Runtime 为 canonical，wire trust 走既有权衡。
- 不把 I4 新造在 Security 文档里；sealed 用 access_class + no_exit，租户用 TEN-1/TEN-2，I0-I3 仍归 Tool Runtime。
- 不把 capability 与 permission code 混用；credential.use 与 secret.use 必须映射，memory_write 与 memory.write 必须映射。
- 不把 SI-05 写成 value 只在 broker 而同时允许 scoped_env；scoped_env 只能 assurance=low 且 destination 显式。
- 不把 SI-15 写成 provider/model/endpoint 固定而忽略 fallback；fallback 必须重跑硬门并写事件。
- 不把 SI-08 写成只允许 single-use 而忽略 allow_session；多用途必须带 rule_digest/max_uses/expiry。
- 不把 SI-11 的 eval evidence 套到所有 effectful 操作；eval evidence 只在 asset apply/RSI Gate 要求。
- 不把 security 命令组塞进冻结的 15 动词而不升版本；优先 doctor/trace/serve 扩展。
- 不把 security.event、Incident、ForensicBundle 混为一类；前者是事件，Incident 是投影，ForensicBundle 是签名导出物。

### 开放问题

- v1 是否明确单用户并删除 §7 的 tenant 措辞，还是先定义 Tenant 对象再实现多租户；multi-tenant ADR 的触发条件。
- 策略语言用 Rust 内置规则、Cedar、Rego 还是自研 DSL；是否需要外部 PDP 进程。
- Secret Broker 与 MCP stdio 的 env 凭据要求如何兼容；broker wrapper 是否可行；同 UID residual risk 是否接受。
- ApprovalGrant 的签名密钥生命周期、多设备同步、离线校验与撤销；display descriptor 的 canonicalization。
- taint 的 over-tainting 对任务成功率、误拒率、审批率与延迟的影响；动态 declassify 的阈值。
- 跨主机、离线 mirror 与长期不联网客户端的 revocation epoch 传播与 ack 证明。
- Windows 的隔离、UDS、Job Object、信号与 IR 取证 parity；OS sandbox 绕过矩阵的维护。
- security.event 的保留期、legal hold、外部 anchor 与第三方取证接口；72 小时通知时钟从 detected 还是 aware 起算。
- 模型 provider 数据面（日志/保留/训练使用/跨租户推理）的可选合同与验证方式。
- 多模态/编码绕过的检测边界；是否允许 native multimodal 进入 sealed/eval。
- DoS/成本攻击的预算与限流阈值；递归 Agent 与 tool output bomb 的硬上限。
- 跨 Agent 委派的 capability 交集、approval scope、taint 继承与 sealed 不委派的具体算法。
- security 命令组是否打破 §9 的 15 动词；是否改为 doctor security 与 trace export --include security。
- 红队语料的维护、更新与 action-level ASR 报告口径；如何避免 over-refusal。
- 安全事件 SLO 与演练频率；SEV1 的 kill/checkpoint 默认。

### 证据缺口

- ORSI 没有 `docs/security/`、全局威胁模型、DFD、boundary register 或 SI 文档（not-found）。
- v1 §3 与 GLOSSARY 没有 Tenant、ContentOrigin、Taint、Trust boundary、Policy/PDP、ApprovalGrant、SecretRef/Grant/Lease（not-found）。
- M0 只有 manifest 自报 capabilities，没有 capability registry、PolicyDecision、PEP、ApprovalGrant、Secret Broker、ContentDescriptor、security.event（not-found；`adapter.rs:49-63`）。
- M0 事件链是 unkeyed SHA-256，actor 由写入方填写；forged_replay 测试证明重算 hash 后链仍 verifiable，只能靠语义 replay 拒绝（test-confirmed：`tests/forged_replay.rs:104-144`）。
- M0 `AdapterClient::spawn` 无 env_clear、无 sandbox、无 fd 白名单；stderr 继承（code-confirmed：`adapter.rs:143-156`）。
- 参考实现均未提供签名 ApprovalGrant、认证审计链、租户隔离或完整 IR；局部控制不能当全局安全证明（cross-system inference）。
- 本轮未做注入、沙箱逃逸、审批伪造、供应链或跨租户攻击实验；攻击树可达性是静态推断。
- ATLAS 本轮只核到 AML.T0010.005，其他技术 ID 未逐条映射；NIST AI RMF/600-1、ISO/IEC 42001、EU AI Act、SOC 2、FedRAMP 未审查。
- 没有 taint 误报、审批疲劳、IR SLO 的实测数据；所有阈值为候选。
- 没有模型 provider 数据面合同、跨租户推理隔离、模型权重/推理服务被攻陷的实测。
- 没有多模态/编码绕过的 ASR 数据；没有 tool schema poisoning、MCP server compromise、DNS rebinding、Windows escape、kernel exploit 的实测。
- 没有 secret 生命周期（provisioning/escrow/多设备/compromise）与 DLP 的实测。
- 没有跨租户 side channel 测试设计；没有 forensic custody/legal hold 的演练。
- 没有 DoS/成本攻击的预算与限流阈值；没有递归 Agent 与 tool output bomb 的实验。
- not-found 不等于不存在；参考树可能缺服务端或商业组件，ORSI 仍在 M0。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| DSH 信任根是 Host 进程 + 同 UID；插件/MCP/子代理受信 | DSH `SAFETY.md:9,15`、`boot/plugin-manager/README.md:31`、`fs/fs-sandbox/src/index.ts:10-20` | doc-confirmed + code-confirmed |
| DSH 工具默认 allow；full access 配 never；sandbox 只包 argv 文件效应 | DSH `core/tools/src/index.ts:1513-1516`、`bundle/base/cordis.patch.yml:239-246,262-276`、`sandbox/sandbox/README.md:166` | code-confirmed + doc-confirmed |
| DSH 网络无策略、文件只授权写、secret 同 UID 可读 | DSH `sandbox-local/src/profiles.ts:16-22,51-57`、`credentials-local/README.md:12,115`、`fs-local/README.md:131` | code-confirmed + doc-confirmed |
| Codex sandbox/execpolicy/guardian 强，但 MCP stdio sandbox=None、审批广播 | Codex `sandboxing/*`、`rmcp-client/src/stdio_server_launcher.rs:619-637`、`app-server/src/outgoing_message.rs:336-449` | code-confirmed |
| Codex content_item_kinds 在请求组装清理，不是 compaction | Codex `core/src/client.rs:1093-1099`、`protocol/src/models.rs:1496-1504` | code-confirmed |
| Claude 沙箱默认关闭、MCP/hook 同用户、channel 可伪造 | Claude `utils/sandbox/sandbox-adapter.ts:459-479`、`entrypoints/mcp.ts:47-188`、`services/mcp/channelPermissions.ts:1-25` | code-confirmed |
| RSIHub 容器强基线；sealed 是拷贝边界+任务名 redaction | RSIHub `library/_shared/runners/harbor.py:49-50,296-316,353-391`、`operator_isolation.py` | code-confirmed |
| Harbor 网络默认 public、viewer 无鉴权 | Harbor `models/task/config.py:70-74`、`viewer/server.py` | code-confirmed |
| 参考实现没有统一 capability/taint/tenant/IR | 五路取证 gaps；Tool Runtime/Storage/RSI Diagnosis | not-found |
| ContentOrigin 以 Tool Runtime 为 canonical；Adapter wire trust 为 trusted/untrusted/quarantined | [Tool Runtime](2026-11-02-tool-runtime-security.md):130、[Host Adapter](2026-11-02-host-adapter-protocol.md):115,143 | ORSI 文档 |
| Distribution resolver 已拒绝 revoked digest 新安装；缺口是 block_run/离线 ack | [Distribution](2026-11-02-distribution-supply-chain.md):130 | ORSI 文档 |
| Tenant 不是 v1 既有对象；Storage 单用户 | [Storage](2026-11-02-storage-durability-lifecycle.md):68、[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):176 | ORSI 文档 |
| OWASP LLM01 无 fool-proof 预防；instruction hierarchy 只降 ASR | https://genai.owasp.org/llmrisk/llm01-prompt-injection/、https://arxiv.org/abs/2503.18813（2026-11-03） | doc-external + paper |
| NIST SP 800-61r3 是 CSF 2.0 的 IR community profile | https://csrc.nist.gov/pubs/sp/800/61/r3/final（2026-11-03） | doc-external |
| GDPR Art 33 72 小时通知 | https://gdpr-info.eu/art-33-gdpr/（2026-11-03） | doc-external |
| M0 Adapter spawn 无 env_clear/sandbox/fd 白名单 | ORSI `packages/orsi-core/src/adapter.rs:143-156` | code-confirmed |
| M0 事件链 unkeyed SHA-256，forged replay 可重算 | ORSI `tests/forged_replay.rs:104-144` | test-confirmed |

## 适用边界

- 本文基于五个钉版、ORSI M0 源码与外部标准的静态阅读；未做注入、沙箱逃逸、审批伪造、供应链或跨租户攻击实验。
- 版本钉在任务所列发行版与 commit；Claude Code 是还原构建，部分安全行为可能被 feature 裁剪；RSIHub 是无 tag 浅克隆；外部标准以 2026-11-03 访问的官方页面为准。
- 「not-found」只表示本轮读取范围内未找到证据，不表示上游或未来版本没有实现；攻击树可达性是静态推断。
- 结论适用于本地优先、单用户、单 harness 起步的 ORSI v0；多租户、云端 provider 数据面、跨主机取证与合规认证不在本轮证据范围。
- 文中 SecurityEvent、Incident、RevocationRecord、QuarantineRecord、ForensicBundle、CustodyEvent、PolicyDecision、ContentOrigin/Taint、SecretRef/Grant/Lease、C-SEC0-4 均为候选；v1 仍是 draft，字段、状态词表与 M1/M2/M4 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。