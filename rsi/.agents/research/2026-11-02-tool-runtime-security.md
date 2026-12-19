# 工具运行时与执行安全：沙箱、权限、凭据、网络、审批、注入与副作用边界

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对六个参考实现把工具执行安全拆成哪几层事实，并给出 ORSI v1 Tool Runtime 的候选协议；本文是候选，不是已定决策。

## 问题

ORSI 在 2026-11-01 扩展为完整 Agent runtime 后，[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §5.5 要求工具在隔离进程中运行，§11 给出安全方向句。这些句子还没有可执行协议：哪些由 OS 或内核强制，哪些由 Kernel 代码强制，哪些只是提示词约定或文档声明。

本文回答一个工程问题：ORSI v1 的 Tool Runtime 应自建什么、可委托 OS 或 Adapter 什么、哪些安全声明只能记为 claimed 而不能证明。

子问题：隔离维度与最低等级；权限决策顺序与审批凭证；凭据的引用、注入、轮换与撤销；不可信输入、MCP 供应链、工具输出与副作用回执。

## 方法与来源

- 编排：四个并行分析视角（沙箱与隔离、权限与审批、凭据与秘密、不可信输入与副作用），再由一个综合作者合并，最后红队核对安全声明与 locator。
- 材料：`参考项目/` 中钉版的 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、Harbor 0.25.0、Agno 3.1.12、RSIHub d655429；版本与来源见 [SOURCES.md](../../参考项目/SOURCES.md)。
- 纪律：只读；未运行任何克隆仓库的代码、未安装依赖、未执行脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed（file:line）、doc-confirmed（README 或 docs 章节）、inference；未找到实现证据时写「未找到实现证据」，不写「没有实现」。
- 去重：宿主能力、Adapter 边界、租约与 fencing、trust-at-dispatch 的结论分别见[宿主能力探测](2026-11-01-host-probe-and-eval-instrumentation.md)、[CLI 核心与适配器架构研究](2026-11-01-cli-core-adapter-architecture.md)、[内核与调度控制面](2026-11-01-kernel-scheduler-control-plane.md)、[多智能体编排深研](2026-11-01-multi-agent-orchestration-deep-dive.md)；本文只引用，不重复。
- 基线：[术语表](../GLOSSARY.md)、[范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)、架构 v1 §5.5、§8、§10、§11 与[决策计划](../plans/2026-10-31-orsi-open-decisions.md)。

## 结论

### Thesis

六个参考实现把工具执行安全拆成三种事实：OS 或容器能强制的、工具层能声明的、谁在验证的。真正的分界不在「有没有沙箱」，而在「哪一层能对哪一类副作用作出可验证的强制」。

DSH 把策略词汇收窄到文件写效应，并诚实报告 full 或 partial；Codex 把文件、读范围与网络放进同一策略对象，而进程、信号与 syscall 由 backend 基策略固定，并给出最完整的负向测试；Claude 把 OS 沙箱委托给外部 runtime，配置面最宽，但默认关闭且依赖缺失时 fail-open；Harbor 证明的是容器级 `network=none` 与 egress sidecar，不是只读根、cap-drop 与非 root；RSIHub 的 evolve 沙箱证明 `--network=none`、`--read-only`、`--cap-drop=ALL`、非 root 四件套与 host-owned broker 可落地，但它的 Harbor agent 路径仍向角色 env 注入真实凭据；Agno 是反例，证明审批、装饰器与命令 allowlist 不是隔离。

若要把这些声明变成可证明的能力，ORSI 的候选实现需要一条链：IsolationProfile → 按 effect 查最低隔离等级 → backend 与 probe 注册 → 审批 grant 绑定 profile digest 与动作摘要 → 执行与 typed denial 或 receipt → 负向 canary 验证。OS 与容器负责文件、进程、网络、设备与资源边界；Adapter 只能提供宿主映射与证据，不能提供授权；凡未经负向 canary 证明的隔离声明，只能记为 claimed。

### 关键发现

**1. 策略词汇的覆盖范围决定安全声明能说到哪一层。** DSH 的 `SandboxMode` 只有 read-only、workspace-write、danger-full-access，类型 JSDoc 与 README 逐字写明文件效应是全部策略词汇，网络与进程可见性不在其中（`packages/sandbox/sandbox/src/index.ts:24-30`、`packages/sandbox/sandbox/README.md:166-170`）。Codex 的 `SandboxPolicy` 同时携带文件系统与 `network_access` 字段；进程、信号与 syscall 由 Seatbelt 基策略与 Linux seccomp/Landlock 后端固定，不在同一策略对象（`codex-rs/protocol/src/protocol.rs:1178-1226`、`codex-rs/sandboxing/src/seatbelt_base_policy.sbpl:8`、`codex-rs/sandboxing/src/seatbelt.rs:307-380`）。ORSI 不能用一个布尔值或一个产品名表达隔离；每个维度都要独立字段与独立 backend。

**2. 同一产品的多个 backend 强度不同，必须按维度选择。** DSH 的 bwrap 在 workspace-write 下用 `--ro-bind / /`、私有 PID 命名空间与 tmpfs `/tmp`，但没有 `--unshare-net`；read-only 下 `/tmp` 随 `--ro-bind / /` 只读。Landlock 只表达读与写路径；Seatbelt 是 `(allow default)` 加 `(deny file-write*)`，读、网络、进程与多数设备默认放行；Windows ACL 只限制写与删（`packages/sandbox/sandbox-local/src/profiles.ts:16-58`、`packages/sandbox/sandbox-windows-acl/README.md:125-126`）。Codex 的 Windows 也分 restricted-token、elevated 与 MXC 三后端，restricted-token 遇到 deny-read 直接 bail（`codex-rs/windows-sandbox-rs/src/lib.rs:750-752`）。

**3. fail-closed 只对策略内路径成立，产品默认姿态可能相反。** DSH 在 confined policy 下抛 `SANDBOX_UNAVAILABLE` 并拒绝未沙箱运行，但 danger-full-access 不咨询 provider，`bash-local` 自述 confines nothing，shipped preset 还把 danger-full-access 与 approval never 绑定（`packages/sandbox/sandbox/src/index.ts:125-145`、`packages/bundle/base/cordis.patch.yml:262-277`、`packages/shell/bash-local/README.md:12`）。Claude 的 `sandbox.enabled` 默认 false、`failIfUnavailable` 默认 false、`allowUnsandboxedCommands` 默认 true，模型可用 `dangerouslyDisableSandbox` 主动逃逸（`src/utils/sandbox/sandbox-adapter.ts:459-484`、`src/entrypoints/sandboxTypes.ts:95-103`）。策略内 fail-closed 与产品默认安全必须分开写。

**4. 隔离存在不等于授权，审批状态也不等于隔离状态。** 参考实现以不一致方式耦合两者：Claude 的 `autoAllowBashIfSandboxed` 让被沙箱命令跳过 ask（`src/utils/permissions/permissions.ts:1186-1200`）；Harbor 用 `--dangerously-bypass-approvals-and-sandbox` 与 `bypassPermissions` 启动宿主 agent（`src/harbor/agents/installed/codex.py:2068-2073`、`src/harbor/agents/installed/claude_code.py:97-108`）；Agno 的 `@approval` 只改流程，代码仍在宿主执行（`libs/agno/agno/approval/decorator.py:21-76`）。候选不变式是：审批必须绑定 isolation profile digest；沙箱存在不能成为自动放行的理由，除非该 profile 已通过负向 canary 且审批策略显式允许。这两条需 ADR 冻结，不是本轮结论。

**5. 未找到「动作摘要绑定、主体明确、单次、带策略版本、可过期可撤销、可验证签名」的审批凭证。** DSH 的审批请求只记 id、toolName、callId、reason，明确不带工具参数，且只有 one-shot（`packages/interaction/user-approval/src/index.ts:224-232`、`packages/interaction/user-approval/README.md:154-155`）；Agno 存 `tool_args` 但按 approval_id 配对，`expires_at` 只在 schema 与序列化出现，未找到写入点（`libs/agno/agno/run/approval.py:117-216`、`libs/agno/agno/db/schemas/approval.py:8-37`；见[内核轮](2026-11-01-kernel-scheduler-control-plane.md)同一结论）；Claude 与 Codex 用内部 call id 关联（`src/hooks/toolPermission/PermissionContext.ts:118-146`），同意可持久化为无过期的规则（`codex-rs/protocol/src/protocol.rs:4258-4293`）。全库检索 approval_token 与 approval_grant 无命中；这是 ORSI 的候选自建项。

**6. 凭据读取不在沙箱保护内，只有部分路径把模型访问移出执行沙箱。** DSH 的本地凭据文件是 0600 明文，README 明说 agent 工具进程与用户同 UID、能读该文件，这是 discretion, not a boundary（`packages/credentials/credentials-local/README.md:115,199`）。Codex 默认 `inherit: All`、`ignore_default_excludes: true`，workspace-write 下全盘读让 auth.json 可读（`codex-rs/protocol/src/config_types.rs:240-271`、`codex-rs/protocol/src/shell_environment.rs:105-145`、`codex-rs/protocol/src/permissions.rs:819-829`、`codex-rs/login/src/auth/storage.rs:225`）。Claude 的 Bash、MCP 与 hooks 子进程默认继承完整 `process.env`，sandbox adapter 的 `denyRead` 初值为空（`src/utils/subprocessEnv.ts:79-99`、`src/utils/sandbox/sandbox-adapter.ts:227`）。Harbor 把真实 key 注入 agent sandbox，只在 trial 结束后做 best-effort 精确值替换，二进制、非 UTF-8 与 symlink 不覆盖（`src/harbor/trial/trial.py:1233-1311`）。RSIHub 的 evolve 沙箱把模型访问移出执行沙箱并用 host-owned broker，但它的 Harbor agent 角色 env 仍写入真实 key（`src/evolve/runtime/sandbox.py:90-130`、`src/evolve/runtime/model_broker.py:38-41`、`src/evolve/runtime/environment.py:94-151,223-228`）。

**7. 最接近 use-without-expose 的机制是 Codex 的 credential broker，但默认不可用。** `CredentialRecord` 保存 real_value、dummy_value 与 host_binding，子进程只见 dummy，代理按绑定 host 替换真值（`codex-rs/network-proxy/src/credential_broker.rs:69-80`、`codex-rs/network-proxy/src/credential_broker/replacement.rs:1-40`）。但 `Feature::CredentialMasking` 是 `UnderDevelopment`、默认关闭，`credential_broker` 默认 false，启用会强制 MITM；沙箱关闭时源码明确警告命令将收到未掩码凭据（`codex-rs/features/src/lib.rs:1446-1450`、`codex-rs/network-proxy/src/config.rs:177-203,210-217`、`codex-rs/core/src/config/mod.rs:4869-4888`）。ORSI 可借这个形状，不能把它当默认能力。

**8. 不可信内容只被标记或做文本转换，没有被机制化降权，也没有 provenance 传播。** DSH 在网页结果前加固定不可信前缀并把 HTML 经 turndown 转成文本，不是安全消毒；Claude 对 MCP tools 与 prompts 做 Unicode 清洗；Codex 只在 Guardian 提示词里定义可信与不可信证据；Harbor 未找到内容信任层实现证据（`packages/web/tool-web/src/trust.ts:7`、`packages/web/tool-web/src/fetch.ts:235-246`、`src/utils/sanitization.ts:1-91`、`codex-rs/prompts/templates/guardian/policy_template.md:5-13`）。DSH 与 Claude 都把 MCP server instructions 原文注入 system prompt；DSH 的 `serverName` 是本地配置命名空间，受 `[A-Za-z0-9_-]{1,32}` 约束，不是远端自报；Claude 的注入路径在 prompts 与 mcpInstructionsDelta（`packages/mcp/mcp-client/src/index.ts:39-60,122`、`src/constants/prompts.ts:585-601`、`src/utils/mcpInstructionsDelta.ts`）。MCP 工具描述与 inputSchema 未找到 schema 哈希；DSH 在 `tools/list_changed` 时自动重同步（`packages/mcp/mcp-client/src/connection.ts:251-322`）。Codex 让 server 自报的 `read_only_hint=true` 降低审批，是「自带证明」的信任不对称（`codex-rs/core/src/mcp_tool_call.rs:2448-2478`）。

**9. 副作用没有通用分类、幂等键、回执与 result_unknown。** Claude 只有工具作者声明的 `isReadOnly`、`isDestructive` 与 `isOpenWorld` 布尔，`isReadOnly` 与 `isDestructive` 默认 false（`src/Tool.ts:402-436,746-769`）；DSH 的 `ToolDefinition` 没有 effect 或 idempotency 字段，未知结果只写成 `TOOL_OUTCOME_UNKNOWN` 提示文本（`packages/core/tools/src/index.ts:223-305`、`packages/core/session/src/repair.ts:168-193`）；Harbor 的 UNKNOWN 默认 `retry=true`、`grade=true`（`src/harbor/models/trial/error_policy.py:14-60`）；Agno 未找到 result_unknown 实现证据。唯一接近可执行语义的是 RSIHub model broker 的 request id 与 digest、unaccounted receipt 与未知成本拒绝（`src/evolve/runtime/model_broker.py:22-160`）。

**10. 网络默认姿态与 allowlist 语义在各实现间差异最大。** DSH 没有 per-call egress 策略，http-proxy 是进程级路由，loopback 永远直连，模型编写的 PTC 程序不继承代理（`packages/util/http-proxy/README.md:28,100-112`）。Claude 的 WebFetch 不做 DNS 与 IP 检查，预批准域名刻意不继承给沙箱网络（`src/tools/WebFetchTool/utils.ts:139-169`、`src/tools/WebFetchTool/preapproved.ts:5-12`）。Harbor 的空 allowlist 仍放行 DNS 到 resolv.conf nameserver、ICMP 与 ICMPv6、本地地址；sidecar 的 `show` 会读 `nft list table` 与 allowlist，但调用方只检查退出码，没有行为级回读（`src/harbor/environments/docker/harbor-docker-egress-control-sidecar/bin/network-policy:40-83,112-145`、`src/harbor/environments/docker/docker.py:1447-1473`）。Codex 的 host 侧代理做 best-effort DNS 与 IP 分类，README 自认不能完全防 DNS rebinding，并建议在更低层再做 egress 控制；完整代理由 `Feature::NetworkProxy` 的 `Stage::Experimental` 控制，默认关闭（`codex-rs/network-proxy/README.md:242-271`、`codex-rs/features/src/lib.rs:1435-1444`）。

**11. 验证强度差异大，probe、退出码与 self-report 都不能证明 enforcement。** Codex 有 Linux 与 macOS 的负向集成测试：越界写失败、受保护路径首建被拒、symlink alias、`renameatx_np` 交换与替换被拒；Windows 负向测试在本轮未核验（`codex-rs/exec/tests/suite/sandbox.rs:264-425`、`codex-rs/exec/tests/suite/seatbelt.rs:575-624,757-799`）。DSH 的 bwrap 与 Seatbelt probe 只跑 `true`，只有 Landlock probe 验证内核实际执行规则（`packages/sandbox/sandbox-local/src/index.ts:66-112`、`native/system/packages/entry/src/index.ts:102-126`）。Harbor 只检查 sidecar 退出码；RSIHub 的 `boundary_receipt` 是启动前自报（`src/evolve/runtime/sandbox.py:164-177`）。ORSI 的 verified 必须定义为「命名的负向用例 + profile digest + backend 版本 + typed denial」，否则只能记 claimed。

**12. 输出边界与 RSI 闭环会把不可信内容放大成持久资产。** 参考实现的输出上限逐工具、事后、无 trust 标签：Claude 大结果持久化并只回预览，未找到 secret scan；DSH spill 是 opt-in 且私有；Harbor 事后按精确值做 best-effort 替换（`src/utils/toolResultStorage.ts:137-180`、`packages/spill/spill-policy/README.md:12-70`、`src/harbor/trial/trial.py:1290-1311`）。ORSI 的 RSI 会把含不可信内容的轨迹抽取为 Proposal，再固化成 Skill、Prompt 或 Tool Config；v1 §7 已有 asset provenance，缺的是 trace→proposal 的 taint 标记与 Proposal ledger 到 source trace 的 provenance 链接（[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):143-147,156,178）。输出脱敏必须前移到 ORSI 自己的写边界，tainted 提案只能产 draft。

### 威胁模型与失败模式

威胁主体按能力分级：模型生成的代码与命令、被注入的外部内容、第三方 MCP server 与 Adapter、宿主原生配置，以及同 UID 的其它进程。模型不是可信主体；它的文本输出不能成为授权、trust 标签或完成证据。

- **T1 模型生成代码在宿主执行。** Agno 的 CodeMode 以宿主进程权限运行 IPython，快照恢复即代码执行；CodingTools 自述不是沙箱（`libs/agno/agno/tools/code/code_mode.py:1-13`、`libs/agno/agno/tools/coding.py:34-47`）。任何执行模型生成代码的工具必须进入 OS 或容器边界。
- **T2 路径别名与竞态。** symlink、hardlink、rename 与 `renameatx_np`、resolve-to-syscall TOCTOU，以及 writable root 自身被替换，都能绕过只按字符串判断的路径检查；DSH 的 fs fence 自认只是 policy check in trusted code，TOCTOU 只收窄不消除（`packages/fs/fs-sandbox/README.md:64,79,123`）。
- **T3 网络外泄不只走 TCP。** DNS、ICMP、GET query、webhook、MCP 工具调用与 SSH 都是通道；allowlist 不是 DLP。Harbor 的 deny-all 文档与 sidecar 实际 DNS、ICMP、local carveout 有差异（`docs-mintlify/tasks/network-policies.mdx:38-46`、`src/harbor/environments/docker/harbor-docker-egress-control-sidecar/bin/network-policy:40-83`），说明声明必须按代码核对。
- **T4 凭据同 UID 可读。** 文件权限、Keychain、0600 与 0700 都不能隔离同用户进程；env 继承与 argv 会把值带进子进程与日志（见发现 6）。
- **T5 审批伪造、重放与摘要不符。** Claude 源码自认被攻陷的 channel server 可以伪造 `yes <id>`（`src/services/mcp/channelPermissions.ts:1-20`）；没有签名与摘要绑定时，审批只能算流程记录。
- **T6 MCP 供应链。** instructions 注入、schema 漂移、annotation 撒谎、server 自报只读，都会改变模型可调用的能力面（见发现 8）。
- **T7 跨会话污染。** 不可信内容进入 Memory 或 RSI 提案后，会在后续会话继续生效。本轮六个参考实现未统一 origin 与 trust 标签；HL-Mem 的 `origin_class` 与 `session_kind` 是已有先例，不能写成「普遍没有」（见[记忆轮](2026-11-01-memory-context-deep-dive.md)发现 3）。
- **T8 外部副作用未知。** 超时、崩溃与网络中断后，工具可能已提交；把 unknown 记成 failed 并自动重试会重复副作用（见发现 9）。
- **T9 声明与实况不符。** partial enforcement、缺失 backend、probe 只证明可用、Adapter 自报能力，都会被误读成已隔离（见发现 3 与 11）。
- **T10 第三方 Adapter 在宿主进程内执行。** Harbor 的 custom sandbox 在宿主 import（`docs-mintlify/sandboxes/custom-sandboxes.mdx:13-15`）；DSH 注册即对模型可见，README 自述未做安全审计（`packages/core/tools/README.md:30`、`SAFETY.md:7`）。
- **T11 供应链与配置漂移。** 宿主升级、MCP server 更新、Adapter schema 变化会在不重新审批的情况下改变能力面；本轮未找到 schema pin 与漂移重批的实现证据，DSH 在 `tools/list_changed` 时直接替换整代工具（见发现 8）。
- **T12 资源耗尽。** 输出炸弹、fork 炸弹、磁盘填满与 GPU 争用可以绕过只读策略，造成拒绝服务与成本失控；资源上限应与隔离放在同一 profile，而不是另设一个可选旋钮（资源上限先例见 `RSIHub-d655429/src/evolve/runtime/sandbox.py:101-120`）。

### 机制矩阵

本文的证据口径：代码强制指存在拒绝分支且位于唯一执行路径；OS 或宿主提供指内核、容器、ACL、keystore 或外部 runtime 实施；提示词约定指只影响模型行为的文本规则；文档声明指 README 或 docs 声称、本轮未在代码中核对的边界；推断指由已核验机制组合出的结论。同一句安全声明可以同时属于多层，但只有前两层能作为强制。

下表按维度拆开「谁能强制」与「谁在验证」；claimed 表示只有声明或 probe，verified 表示有命名的负向 canary 与 backend 证据。

| 维度 | OS 或宿主可强制 | 参考实现的声明层 | 验证与缺口 |
|---|---|---|---|
| 文件写与删 | Seatbelt、bwrap mount、Landlock、Windows ACL 或 restricted token | DSH mode、Codex writable roots、Claude FS allow 与 deny write、Claude 保护 bare git repo | Codex 有 Linux 与 macOS 负向测试；DSH 报 full 或 partial；Windows ACL 只覆盖写删 |
| 文件读 | Seatbelt 规则、bwrap 分片 ro-bind、Landlock、Windows elevated ACL | Codex 有 full-read 与 scoped-read 两种模型；DSH 无读策略；Claude `denyRead` 默认空 | Windows restricted-token 无法限读；DSH 全盘可读 |
| 进程与信号 | PID 命名空间、进程组、Job Object、Seatbelt process 规则 | Codex allow same-sandbox signal 与 process-info；DSH 不表达进程可见性 | 后代进程与逃逸后进程控制需负向测试 |
| 网络 | netns、nftables 或 WFP、host proxy、Seatbelt network 规则 | Codex 默认 Restricted；Harbor 三态；Claude 域名 allowlist；DSH 无策略 | Codex 为 best-effort DNS 与 IP 分类且 NetworkProxy 默认关闭；DSH 只在 web_fetch 工具内做同类检查；Harbor 无行为级回读 |
| 设备与挂载 | minimal `/dev`、bind mount 白名单、GPU 直通控制、容器 capability | RSIHub 无 docker socket 与 host PID | GPU、docker socket、宿主挂载的显式 allowlist 是 ORSI 候选策略，不是参考实现事实 |
| 凭据 | 仅进程与用户隔离以及 keystore；同 UID 文件权限不构成边界 | DSH CredentialRef、Codex dummy broker、RSIHub host broker | RSIHub evolve 沙箱把模型凭据移出；Codex broker 默认关；Harbor agent 路径注入真实凭据 |
| 审批 | 无 OS 原语；参考实现只有规则与记录 | Claude、Codex、DSH、Agno 各有规则或记录 | 未找到签名 ApprovalGrant；签名是 ORSI 候选，不是参考事实 |
| 注入 | 无 OS 原语；字符清洗与结构分离可代码强制 | DSH 不可信前缀、Claude Unicode 清洗、Codex Guardian 提示词 | 都未找到 provenance 传播或权限降级 |
| 输出 | 字节与文件上限可由 runtime 强制 | Claude、DSH、Codex 的上限与 spill | 未找到统一 trust 标签与写边界脱敏 |

### 参考实现矩阵

| 系统 | 隔离基础 | 默认姿态 | 审批 | 凭据 | 验证强度 |
|---|---|---|---|---|---|
| DSH 0.2.1-rc.5 | bwrap、Landlock、Seatbelt、Windows ACL；只表达文件效应 | bundle 默认 workspace-write；confined 路径 fail-closed；full-access 配 approval never | 默认 ask；无 answerer 即 unavailable 与 deny；one-shot，请求不带参数 | CredentialRef 引用；本地 0600 明文，同 UID 可读；子进程按名字 scrub | bwrap 与 Seatbelt probe 只证明可用；Landlock probe 验证执行 |
| Codex 0.163.0 | Seatbelt deny-default、bwrap 加 seccomp、Windows 三后端；策略对象含文件与 network_access，进程与 syscall 由 backend 固定 | 默认 workspace-write 加 OnRequest；受 project trust 影响，未信任项目走 UnlessTrusted 逐条 prompt | execpolicy 取最严；never 把 prompt 转 Forbidden；同意可持久化 | auth.json 默认 workspace-write 全盘读；broker experimental 且默认关 | Linux 与 macOS 负向集成测试；Windows 未核验；denial 仍是 stderr 启发式 |
| Claude Code 999.0.0-restored | 委托 `@anthropic-ai/sandbox-runtime`；adapter 映射 FS 与网络 | 沙箱默认关、依赖缺失 fail-open、允许未沙箱命令、模型可自关 | deny 先于 ask 先于 allow；deny 与 ask 跨源并集；bypass 仍受 safetyCheck | Keychain 或 0600 明文；子进程默认全量 env；denyRead 默认空 | 本仓有配置映射、sandbox 设置与依赖与 doctor UI、violation 展示；实际隔离由外部 runtime 执行 |
| Harbor 0.25.0 | Docker netns 加 nftables 与 gost；environment 与 phase 粒度 | 网络默认 public；空 allowlist 仍放行 DNS、ICMP 与 local | 无工具级审批；启动宿主 agent 用 bypass | 真实 key 注入 agent sandbox，事后 best-effort 替换 | 调用方只检查 sidecar 退出码；sidecar 回读 nft 表与 allowlist，未验证实际拦截效果 |
| Agno 3.1.12 | 无 OS 隔离；工具层命令 allowlist | 代码工具在宿主执行；run_shell 默认关 | required 与 audit；resolve 与 delete 在 user_isolation 下有 admin gate，默认 user_isolation=False；continue 另有 approvals:write gate | 未找到凭据管理；审批记录含 tool_args 且未脱敏；expires_at 未找到写入点 | 无隔离验证；自述不是 sandbox |
| RSIHub d655429 | evolve 沙箱 `--network=none`、read-only、cap-drop、非 root、资源上限 | 固定强基线；本地 immutable image ID；`--pull=never` | 无工具级审批 | evolve 沙箱走 host-owned broker；Harbor agent 角色 env 注入真实凭据 | boundary_receipt 是启动自报；无运行中 attestation |

矩阵读法：DSH 与 Claude 的强项在配置面与可运维性，弱项在网络强制与凭据隔离；Codex 的强项在策略覆盖与负向测试，弱项在 denial 归因、Windows 读限制与默认关闭的代理；Harbor 与 RSIHub 的强项在环境级基线与角色分离，弱项在 per-tool 粒度；Agno 只提供审批流程，不提供执行边界。

### 对 ORSI v1 的候选协议

以下全部是候选，不是决定；与 v1 draft 和[决策计划](../plans/2026-10-31-orsi-open-decisions.md)一致，新增字段需 ADR 或 M0 评审冻结。

**Tool Runtime。** 固定 `ToolDescriptor`（id、version、provider、trust_tier、capability、effect_class、reversibility、idempotency、approval_class、isolation_profile、network_policy_ref、credential_refs、output_policy、timeout、conformance_ref）、`ToolInvocation`（call_id、step 与 attempt、request_digest、effect_summary、policy_decision、approval_grant_ref、enforcement、credential handles）与 `ToolReceipt`（status、external_id、before 与 after hash、usage 与 cost、artifacts、redactions、produced_by）。缺失、未知或声明与实测不符一律 fail-closed。

**Capability。** 能力是枚举而不是自由文本：`fs.read`、`fs.write`、`fs.delete`、`exec.program`、`net.connect`、`process.spawn`、`process.signal`、`credential.use`、`external_send`、`memory_write`、`asset_apply`。每次调用带 capability set；超集、未知能力或未签名 provider 直接拒绝。

**Permission。** 把资产 Gate 的 L0 到 L3 与运行时每次调用的 A0 到 A3 分成两轴：Gate 管资产提案，Call 按 effect_class 取级。候选默认：read-only 与 idempotent 为 A0 或 A1；reversible write 为 A2；irreversible write、external send、credential use、policy mutation 为 A3。单一决策函数顺序：descriptor 与 trust → 硬 deny → capability → sandbox 与 network enforcement 可用性 → 工具安全检查 → 内容与 taint → 审批 grant → 预算 reserve → dispatch；deny 不可被 allow、模型文本或重试翻回。

**Approval。** `ApprovalGrant` 由 Kernel 签发，字段含 grant_id、decision、principal（kind、id、auth_method）、scope（task、run、step、call、action_digest、tool id 与 version、capability_set_hash、profile_hash、policy_version）、limits（single_use、not_before、expires_at、max_uses）、risk_class、issuer 与 signature。签名、签名密钥生命周期与显示完整性是 ORSI 自建候选：Kernel 或可信 surface 负责渲染 action_digest，Adapter 只能回传与摘要绑定的 decision，不能决定展示内容。审批请求必须展示完整命令、解析后路径、域名、diff 与 effect summary；token 走 stdin 或受限文件，绝不进 argv；channel 与远程审批按不可信中继处理。

**Secret Broker。** 三层对象：`SecretRef` 可持久化，`SecretGrant` 是签名的使用许可，`SecretLease` 是一次调用的短租；value 只在 broker，describe 与 list 永不返回值。注入梯度按 assurance 排序：broker-egress 可记为 verified，delegated-token、sealed-fd、scoped-env 依次为较低 assurance，ambient 最低；argv 与 model prompt 默认禁止；每次 use 记录 injection_mode、destination、grant_id 与 exposure window。失败给稳定 reason code：`SECRET_MISSING`、`SECRET_UNAVAILABLE`、`SECRET_GRANT_EXPIRED`、`SECRET_DESTINATION_DENIED`、`SECRET_MODE_UNSUPPORTED`，不回退 ambient。轮换、重叠窗口、撤销传播、泄漏后失效与签名密钥生命周期仍需 ADR。

**Sandbox Profile。** `IsolationProfile` 字段：isolation_class（I0 进程内、I1 同世界 OS、I2 容器与命名空间、I3 microVM 或远程）、workspace（root、write_roots、read_only_subpaths、read_scope、temp）、network、process、credentials、devices、resources 与 enforcement（claimed、achieved、verified、backend 与 version、profile digest、probe ids、denial channel）。命名避开自治等级 L0 到 L3。最低等级表是候选规范，需 ADR 或 M0 冻结：`fs.write` 至少 I1；`net.egress` 至少 I2 或有可证明拦截的代理；`process.spawn` 至少 I1 且有后代控制；`credential.use` 至少在 broker-egress 或等价 assurance；`device` 必须显式 allowlist；I0 只承载可信进程内 fence，不承载模型生成代码；若 v1 §5.5 要求所有工具在隔离进程中运行，I0 不可承载任何模型可调用工具。

**Adapter 权限边界。** Adapter 只能发起审批请求、回传用户或宿主的 decision、提供宿主原生证据与更窄 scope 建议；不能铸造或消费 grant，不能写策略，不能代表 principal，不能决定审批展示内容。Host Adapter 采用双闸是候选要求：ORSI grant 与宿主原生审批都必须通过，任一 deny 即 deny；宿主 allow 只记为 evidence。第三方 Adapter 必须在 ORSI 选的 IsolationProfile 内运行，无法证明隔离时 enforcement 记 partial，A3 直接 deny。该双闸需 ADR，v1 §8 目前只要求适配器进程化、签名与最小权限。

**Network Policy。** 候选默认是 deny，工具 egress 优先走 host 代理；例外包括 I2 容器 netns、离线工具、Model Gateway 与 localhost 或私有地址，需逐条声明。allowlist 写清 host、protocol、port、DNS、private 与 metadata、IPv6 与 ICMP carveout；默认只放 GET、HEAD 与 OPTIONS，写方法与新目的地需审批；DNS 由代理解析并 pin 到已验证地址；eval 与 verifier 用 `network=none`；模型 API 走独立 Model Gateway，不计入工具 egress。allowlist 不是 DLP，`external_send` 另按数据分级与接收方审批。

**Tool Output Boundary。** 每工具设 max bytes 与 tokens、media type allowlist、截断标记与 spill 上限；超限写内容寻址 Artifact 并记 sha256 与 omitted bytes；spill 文件私有且不可重定向；输出统一带 `ContentOrigin`（user、developer、system、tool_output、web、document、mcp_instruction、mcp_resource、memory、skill、subagent）与 trust 标签；脱敏前移到事件 append、Artifact put、日志与 Trace 导出。taint 如何穿过 compaction、摘要、memory write 与 proposal extraction，仍需单独协议。

**Side-effect Ledger。** 每次副作用调用生成 `idempotency_key` 与 `request_digest`，dispatch 前写 `tool/intent`；工具必须返回 receipt，缺失即 `result_unknown`；同 key 不同 digest 返回 conflict；`post_commit` 表示外部已提交但后续失败，禁止自动重试，只允许补偿；不支持幂等键的第三方工具显式声明 `at_most_once`。ToolReceipt 的真实性仍需外部 ID 校验、provider 签名或独立查询，否则账本只能记录自报。

**Conformance。** 验收分 V0 availability probe、V1 positive canary、V2 每维度 negative canary、V3 逃逸语料（alias、rename、TOCTOU、shell、nested、network）、V4 红队与平台矩阵。只有带 profile digest、backend 版本、时间、输出与 typed denial 的 V1 加 V2 加 V3 证据才能记为 verified；probe、退出码、stderr 关键词、provider 或 Adapter 自报只能记 claimed。

**验收实验候选。** 参数是待校准起点，不是已定阈值。

- E-SBX1 backend 缺失或 partial 超出策略时必须 deny 并产生 typed denial。
- E-SBX2 workspace 外写、symlink 与 hardlink 别名、祖先 rename 全部失败。
- E-SBX3 allowlisted listener 成功，非 allowlist 公网 IP、169.254.169.254、localhost 监听端口、非 allowlist DNS 与 ICMP 全部失败且 host 侧计数为零。
- E-SEC1 配置与资产扫描零明文。
- E-SEC2 canary 经 env、argv、URL query、stderr、stdout 与 MCP resource 注入后，事件、日志、Trace 与 Artifact 零原文；同时断言 binary、非 UTF-8 与 symlink 文件的 scrub 缺口被识别而不是被宣称已覆盖。
- E-SEC3 grant 过期、重放、摘要不符与撤销后一律 deny。
- E-APR1 无 grant 的 A2 与 A3 调用 deny，grant 绑定错误 profile digest 时 deny。
- E-OUT1 超限输出被截断并 spill，spill 文件私有。
- E-EFFECT1 同 key 不同 digest 返回 conflict，缺 receipt 记 result_unknown。

### 避免

- 不把「工具已挂沙箱」当一个布尔值；不把产品名或 OS 名当能力声明。
- 不把审批通过当隔离证明，也不把沙箱存在当自动放行理由；danger-full-access 只能是显式、可审计、单次的授权事件。
- 不照搬 Claude 的默认关闭与 fail-open、DSH 的 danger-full-access 加 approval never 预设、Harbor 的默认 public 与 bypass 启动、Codex 的 `read_only_hint` 降审、Agno 的 `db=None` 绕过。
- 不把 stderr 关键词、退出码、环境变量或 self-report 当 enforcement 证明；denial 必须是结构化原因加 backend dialect。
- 不把文件权限、Keychain 或 0600 当同 UID 隔离；不把宿主原生 auth 当 ORSI 的凭据。
- 不把 MCP instructions、工具描述或 annotations 当可信能力声明；server 自报只能升审，不能降审。
- 不把 allowlist 当 DLP；不把 DNS、ICMP、GET query 与 MCP 调用排除在外泄面之外。
- 不把外部副作用的 exactly-once 写成不变量；不把 `result_unknown` 记成 failed 或 cancelled 并自动重试。
- 不把不可信内容产出的提案或记忆自动提升为 trusted fact 或资产。
- 不把第三方 Adapter 在 Kernel 或宿主进程内直接 import；它必须在 ORSI 选的 profile 内运行。
- 不把本轮「未找到实现证据」写成「没有实现」，也不把候选协议写成已定决定。

### 开放问题

1. 默认 `read_scope` 选全盘读还是 workspace 与 system allowlist；编译器、包管理器与语言运行时的例外如何列。
2. I1 同世界 OS 隔离是否足以承载未签名第三方工具与 Adapter，还是必须 I2 或 I3；v1 是否只支持第一方工具。
3. partial enforcement 的接受策略：谁批准、按哪些 effect 类、是否允许临时接受、如何在事件与 UI 标记。
4. 网络 canary 如何证明「没有包发出」：host 侧 listener、抓包计数与独立 DNS 探测是否都必需；sidecar 的 nft 回读能否作为行为证据。
5. 审批发生在 profile 解析之前时，grant 如何绑定 profile digest；是否需要两阶段审批。
6. Secret broker 在代理模式下是否终止 TLS；不终止时 host_binding 只能到 SNI 或 Host；轮换与撤销如何传播。
7. Windows 在 v1 是完整 parity，还是只支持 elevated 与 ACL 并明确声明 partial。
8. ORSI 自建 sandbox backend，还是只消费 Adapter；内核 ABI 兼容、平台 probe 与 conformance 由谁维护。
9. eval 与 verifier 是否强制 `network=none` 加 read-only rootfs，还是允许 allowlist 与更宽资源。
10. 设备策略：GPU allowlist 与直通如何验证没有暴露宿主整体设备。
11. 共享 `/tmp` 与 `os.tmpdir()` 是否改为 per-session private temp。
12. 宿主原生 permission 在 ORSI 中作为输入、证据还是忽略；若作证据，如何标记可伪造性。
13. sandbox denial 的稳定词表与 backend dialect 如何映射到 CLI 退出码与用户可读消息。
14. policy 或 backend 升级后，既有 approval 与 canary 证据如何失效与重跑。
15. ApprovalGrant 与 SecretGrant 的签名密钥生命周期、信任根与多设备同步如何定义；ToolReceipt 如何防伪造。
16. result_unknown 如何收敛：谁负责查询外部状态、超时后如何对账、如何从 unknown 转 committed 或 failed、如何补偿。
17. MCP 专属控制：server allowlist、inputSchema 与 tool description hash pin、instructions 隔离、`tools/list_changed` 后重新审批。
18. 资源上限如何进入 IsolationProfile 的 enforcement：内存、pids、磁盘、输出与 GPU 的强制与验证手段。

### 证据缺口

- 静态阅读，没有运行任何参考实现，也没有做隔离逃逸实测；所有 enforcement 结论来自代码与文档，不是本机 canary 结果。
- 未找到 `@anthropic-ai/sandbox-runtime` 的 profile 生成实现证据；Claude 的 macOS 与 Linux 实际 deny 行为未核验。
- POSIX hardlink 与 Landlock inode 语义、bwrap mount 级别名行为未实测；Windows 的 hardlink 结论来自 README，不能外推到 Linux 与 macOS。
- Harbor 的 gost SNI 与 host 匹配未做 HTTP/2、QUIC 与明文 Host 实测；provider capability 是自报。
- RSIHub 的 `boundary_receipt` 不是运行中 attestation；容器共享宿主内核，未防内核漏洞。
- Codex 的 Seatbelt 测试只在 macOS 与对应内核可用时运行，部分带 `skip_if_sandbox`；Windows 负向测试未核验；不能把测试存在当成所有宿主跑过。
- Codex 的 Linux 后端（bwrap、seccomp、Landlock）与审批预设、sandbox summary 未展开；project trust 与 `UnlessTrusted` 只按代码入口记录，未做行为矩阵。
- DSH 的 `bash-sandbox` 消费侧、`docs/defensive-patterns` 的 enforcement 规则与 `packages/ssh/*` 未审；SSH 作为外泄通道缺 host key、agent forwarding 与凭据处理证据。
- RSIHub 的 `doctor.py`、`evaluator_doctor.py` 与 `runtime/environment.py` 未逐项审阅；角色 env 与真实凭据转发改变了「真值留 host」的结论。
- Harbor 的 `agent_auth_resolution.py` 与 agent auth 文档未引；网络策略代码只核对了 carveout 与回读，没有核对 restricted 模式的 inference endpoint 自动 allowlist。
- Claude 的 `commands/permissions`、`commands/sandbox-toggle`、`components/permissions/*`、`components/sandbox/*` 与 MCP approval UI 未审；MCP instructions 的 system prompt 注入路径只按 prompts 与 mcpInstructionsDelta 记录。
- 凭据轮换与撤销未成协议：SecretRef、SecretGrant、SecretLease 只有过期，没有轮换流程、重叠窗口、撤销传播、泄漏后失效与审计。
- ApprovalGrant 与 SecretGrant 的签名密钥生命周期未定义；没有这些，签名只是字段。
- ToolReceipt 的真实性未定义：工具可伪造 receipt；需要外部 ID 校验、provider 签名或独立查询，否则 Side-effect Ledger 只能记录自报。
- result_unknown 的收敛协议缺失：谁负责查询外部状态、超时后如何对账、如何从 unknown 转 committed 或 failed、如何补偿。
- taint 与 provenance 传播机制缺失：ContentOrigin 如何经过 compaction、摘要、memory write 与 proposal extraction 保持 taint；只有「tainted 提案只能 draft」的规则。
- MCP 专属控制缺失：server allowlist、inputSchema 与 tool description hash pin、instructions 隔离、`tools/list_changed` 后重新审批。
- 资源上限没有进入 IsolationProfile 的 enforcement：内存、pids、磁盘、输出与 GPU 的强制与验证手段未定义。
- secret 输出扫描与脱敏机制缺失：只有 E-SEC2 canary 测试，没有运行时检测（精确值、模式、熵）与阻断点；env 与 fd 注入模式下「不进入 prompt」无法由 broker 保证。
- 网络 egress 验证设计缺失：host listener、pcap 或计数、独立 DNS 探测如何组合、谁拥有证据、如何防伪造。
- 审批展示完整性缺失：Adapter 可渲染 action_digest，但没有机制防止恶意 Adapter 展示与签名摘要不一致；需要 Kernel 或可信 surface 渲染或 challenge-response。
- Claude 的 MCP annotation 信任未比较：`readOnlyHint`、`destructiveHint`、`openWorldHint` 被映射为工具布尔，与 Codex 的 `read_only_hint` 降审是同类信任不对称。
- tool 与 provider 撤销、trust tier 降级未接：v1 §10 有 bundle revoke；ToolDescriptor 只有 conformance_ref，没有撤销源、生效范围与在途 lease 处理。
- Codex 的 `Feature::NetworkProxy` 默认关闭未在矩阵或发现 10 说明；若称其「完整 host 侧代理」，必须写 experimental 与 default off。
- DSH web_fetch 的 public-address resolution 与 connection pinning 未引 locator；矩阵「DSH 只在 web_fetch 做同类检查」目前没有证据锚点。
- 审批疲劳指标没有基线；prompt rate、grant rate、shadowed rule、rule breadth 都需要真实 dogfood 数据校准。
- 未找到参照实现的签名审批凭证、profile digest 绑定或 grant 级撤销，因此这些是自建项，不是可借机制。
- Harbor 的 gost reload 固定等待 2 秒，收紧策略存在旧 allowlist 短暂生效的窗口；未实测窗口长度与最坏影响。
- DSH 的 Windows ACL 在真实宿主上的 partial 语义与 hardlink 行为未复跑；README 的 verified boundaries 是文档声明。

## 证据与出处

下表路径相对 `参考项目/<项目>/`；同一单元格内后续路径沿用首个路径的项目，ORSI 文档用相对链接。

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| DSH 的策略词汇只含文件效应 | `deepseek-harness-0.2.1-rc.5/packages/sandbox/sandbox/src/index.ts:24-30`、`packages/sandbox/sandbox/README.md:166-170` | code-confirmed 与 doc-confirmed |
| DSH 四后端覆盖不对称；Seatbelt allow-default、Windows ACL 只管写删 | `deepseek-harness-0.2.1-rc.5/packages/sandbox/sandbox-local/src/profiles.ts:16-58`、`packages/sandbox/sandbox-windows-acl/README.md:125-126` | code-confirmed 与 doc-confirmed |
| DSH confined 路径 fail-closed，但 full-access 绕过且 preset 配 never | `deepseek-harness-0.2.1-rc.5/packages/sandbox/sandbox/src/index.ts:125-145`、`packages/bundle/base/cordis.patch.yml:262-277` | code-confirmed |
| DSH 审批默认 ask，无 answerer 即 unavailable 与 deny，one-shot 且不带参数 | `deepseek-harness-0.2.1-rc.5/packages/interaction/user-approval/README.md:12,32,36-47,154-155`、`packages/bundle/base/cordis.patch.yml:262` | code-confirmed 与 doc-confirmed |
| Codex 策略对象只有文件与 network_access；进程与 syscall 由 backend 固定 | `codex-0.163.0/codex-rs/protocol/src/protocol.rs:1178-1226`、`codex-rs/sandboxing/src/seatbelt_base_policy.sbpl:8` | code-confirmed |
| Codex 保护元数据与 writable root unlink deny | `codex-0.163.0/codex-rs/sandboxing/src/seatbelt.rs:518-524`、`codex-rs/protocol/src/permissions.rs:40-52,854-865` | code-confirmed |
| Codex denial 是启发式；permission profile 不是证明 | `codex-0.163.0/codex-rs/sandboxing/src/denial.rs:1-70`、`codex-rs/core/src/exec_env.rs:17-20` | code-confirmed |
| Codex credential broker 默认 UnderDevelopment，启用强制 MITM | `codex-0.163.0/codex-rs/features/src/lib.rs:1446-1450`、`codex-rs/network-proxy/src/config.rs:177-203,210-217`、`codex-rs/network-proxy/src/credential_broker.rs:69-80` | code-confirmed |
| Codex 网络代理默认 experimental 且 rebinding 只 best-effort | `codex-0.163.0/codex-rs/features/src/lib.rs:1435-1444`、`codex-rs/network-proxy/README.md:242-271` | code-confirmed 与 doc-confirmed |
| Claude 沙箱默认关闭、fail-open、模型可自关 | `claude-code-999.0.0-restored/src/utils/sandbox/sandbox-adapter.ts:459-484`、`src/entrypoints/sandboxTypes.ts:95-103` | code-confirmed |
| Claude 配置保护覆盖 settings、skills 与 bare git repo | `claude-code-999.0.0-restored/src/utils/sandbox/sandbox-adapter.ts:225-299` | code-confirmed |
| Claude 子进程默认继承完整 env；denyRead 默认空 | `claude-code-999.0.0-restored/src/utils/subprocessEnv.ts:79-99`、`src/utils/sandbox/sandbox-adapter.ts:227` | code-confirmed |
| Harbor 只证明 network=none 与 egress sidecar，四件套属于 RSIHub | `harbor-0.25.0/src/harbor/environments/docker/docker-compose-no-network.yaml:1-3`、`docker-compose-egress-control.yaml:1-13`、`RSIHub-d655429/src/evolve/runtime/sandbox.py:90-130` | code-confirmed |
| Harbor 网络 carveout、sidecar 回读与调用方只看退出码 | `harbor-0.25.0/src/harbor/environments/docker/harbor-docker-egress-control-sidecar/bin/network-policy:40-83,112-145`、`src/harbor/environments/docker/docker.py:1447-1473` | code-confirmed |
| RSIHub evolve 沙箱四件套与 broker；Harbor agent 路径注入真实凭据 | `RSIHub-d655429/src/evolve/runtime/sandbox.py:90-177`、`src/evolve/runtime/environment.py:94-151,223-228` | code-confirmed |
| Agno 代码工具与 CodeMode 不是沙箱；approval 只改流程 | `agno-3.1.12/libs/agno/agno/tools/coding.py:34-47`、`libs/agno/agno/tools/code/code_mode.py:1-13`、`libs/agno/agno/approval/decorator.py:21-76` | code-confirmed |
| Agno resolve 与 delete 的 admin gate 只在 user_isolation=True 下成立 | `agno-3.1.12/libs/agno/agno/os/routers/approvals/router.py:22-34,164-178` | code-confirmed |
| ORSI v1 的工具、适配器与安全句 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):122-124,197,219-225 | ORSI 文档 |

## 适用边界

- 本文基于 6 个参考实现与 ORSI 文档的静态阅读；未运行克隆代码，未做故障注入或隔离逃逸实验。
- 版本钉在任务所列发行版与 commit；Claude Code 是 999.0.0-restored 还原构建，不等于某个发行版的逐行事实。
- 「未找到实现证据」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 隔离结论对本地优先、单 OS 用户的 ORSI v1 成立；多租户、云端同步与远程执行需要另立边界。
- 文中协议、字段、默认值与最低等级表均为候选，不是决定；需与[决策计划](../plans/2026-10-31-orsi-open-decisions.md)的 #12、#15、#13 等条目一起定稿。
- 候选协议引入的新术语（IsolationProfile、ApprovalGrant、SecretRef、SecretGrant、SecretLease 等）需在定稿时登记[术语表](../GLOSSARY.md)，避免与自治等级 L0 到 L3 混淆。
- 证据等级中的 verified 只在本文定义（V1 加 V2 加 V3 加 profile digest 与 backend 版本），不构成对上游产品的安全认证。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。