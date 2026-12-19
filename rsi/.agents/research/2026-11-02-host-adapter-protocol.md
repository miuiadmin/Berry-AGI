# Host Adapter Protocol 与事件方言：嵌入面、能力协商、事件归一、安装与 conformance

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对五个宿主真实暴露的嵌入面、事件 schema、能力声明、安装通道与 conformance 证据，回答 ORSI Adapter Protocol 0.2 应如何从 M0 的五个握手方法扩展为可用的 Host Adapter wire contract；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §8 已规定 Adapter 是独立进程、JSON-RPC 2.0 over stdio、manifest 声明 id/kind/protocol/version/capabilities/limits/permissions/artifacts，生命周期为 initialize/describe/detect/plan/apply/probe/events/health/shutdown；Host Adapter 额外提供 CapabilitySet、install/uninstall、canary、配置补丁与事件方言。M0 已实现 0.1 的 initialize/describe/detect/health/shutdown 与 conformance，但没有事件流、install/uninstall、能力矩阵与正式的事件归一。已有研究确定了四层边界、CapabilityProbe、canary 分层与 InstallLedger 的抽象，但没有回答四个 wire-level 问题：

- 子问题一：五个宿主实际暴露哪些可编程嵌入面，握手、版本与能力声明分别能拿到什么，哪些只能 canary。
- 子问题二：如何把宿主原生事件归一为 canonical TraceEvent，如何处理 delta 与 final、session 与 run、排序、去重、resume 与 usage。
- 子问题三：install/uninstall/upgrade 在各宿主可写到哪一层，如何做幂等、账本、回滚与零残留。
- 子问题四：conformance 与 trust 应该验证什么，M0 0.1 到 0.2 要改哪些字段与行为。

本轮只补 Host Adapter 的 wire contract 与事件方言，不重复[CLI 核心与适配器架构](2026-11-01-cli-core-adapter-architecture.md)、[宿主能力探测与评测仪器化](2026-11-01-host-probe-and-eval-instrumentation.md)、[多智能体编排](2026-11-01-multi-agent-orchestration-deep-dive.md)与[记录与重放](2026-11-02-recording-replay-determinism.md)已确立的结论。

## 方法与来源

- 材料：`参考项目/` 中钉版的 Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5、RSIHub d655429、Harbor 0.25.0；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- Claude Code：读 `src/cli/structuredIO.ts`、`src/cli/print.ts`、`src/cli/remoteIO.ts`、`src/main.tsx`、`src/entrypoints/sdk/controlSchemas.ts`、`src/entrypoints/sdk/coreSchemas.ts`、`src/schemas/hooks.ts`、`src/utils/hooks.ts`、`src/services/mcp/SdkControlTransport.ts`、`src/entrypoints/mcp.ts`、`src/utils/queryHelpers.ts`、`src/tools/AgentTool/agentToolUtils.ts`。
- Codex：读 `codex-rs/app-server`、`app-server-protocol`（thread/turn/item/delta/approval/config）、`codex-rs/exec` 的 JSONL 事件处理器、`codex-rs/exec-server-protocol`、`codex-rs/protocol`、`codex-rs/core/src/codex.rs`、`codex-rs/mcp-server`、`codex-rs/plugins`、`codex-rs/hooks`。
- DSH：读 `packages/sdk`、`packages/acp`、`packages/core/session`、`packages/api/session-controller`、`packages/api/workspace-controller`、`packages/boot/plugin-manager`、`packages/preset`、`packages/bundle`、`packages/extensions`、`packages/subagent`、`packages/skill`、`packages/mcp`；文档读 `docs/architecture.md`、`docs/subsystems/`、`docs/cordis-primer.md`、`docs/session-format-status.md`。
- RSIHub：读 `src/evolve/agent_driver.py`、`agent_handoff.py`、`agent_queue.py`、`runtime/`、`scaffolds/workspace/AGENTS.md`、`skills/evolve-agent/references/workspace-contract.md`、`tests/test_agent_handoff.py`、`library/_shared/runners/harbor.py`。
- Harbor：读 `src/harbor/agents/base.py`、`agents/installed/`、`models/agent/`、`models/trajectories/`、`trial/`、`trial/artifact_handler.py`、`cli/main.py`；文档读 `docs-mintlify/jobs/handoff.mdx`。
- ORSI 现状：读 `packages/orsi-core/src/adapter.rs`、`src/doctor.rs`、`src/store.rs` 与 M0 测试，核对 0.1 的实际行为。
- 编排：四个并行取证 Agent（Claude Code、Codex、DSH、RSIHub + Harbor）→ 四个分析镜头（能力协商、事件归一、安装账本、conformance/trust）→ 综合 → 红队回读 locator、找过度推断、遗漏与与既有文档的冲突。
- 纪律：只读；未运行宿主 CLI、未安装依赖、未执行克隆仓库脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、doc-confirmed、test-confirmed、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 边界：静态阅读五个钉版与 M0 源码，不做实机 canary、不做跨宿主安装、不做性能基准；所有协议字段与阈值为候选。

## 结论

### 论点

五个宿主都提供了可编程嵌入面，但没有一家在握手时返回完整的 CapabilitySet、协议版本、统一 TraceEvent 或 InstallLedger。Claude Code 是自定义 NDJSON 控制流加 hooks/plugin/MCP 的多入口；Codex 是 app-server 的 thread/turn/item JSON-RPC 变体加 exec --json 的第二套方言；DSH 的 SessionEvent 最接近规范，但 SDK 无版本协商、ACP 会压平中断；RSIHub 是文件 action 协议；Harbor 是进程内 BaseAgent 加事后 ATIF。因此 ORSI 0.2 必须自建 wire contract，并把不可映射字段显式标为 partial/unknown，不能从产品版本或布尔能力推断。

候选协议的核心是：保留 JSON-RPC 2.0 over stdio；Descriptor 与 typed CapabilitySet 取代任意 map；initialize 用 offer/require/optional 与 declared/effective digest；事件走同一 stdio 的 `event.batch` 通知加 `event.ack` 与 `events.fetch`，但 Kernel 必须先有 response/notification 解复用；Adapter 负责带 `mapping_version` 的 native→canonical 映射并保留 raw spool，Kernel 负责 schema 校验、去重、全局 seq、入库与不可信字段隔离；InstallBundle/InstallLedger 记录文件、配置、备份、策略快照与残差；conformance 分 C0-C4，trust 绑签名、沙箱、env allowlist、secret fd 与 approval_mode。

### 关键发现

1. **Claude Code 有五个独立嵌入面，控制协议是自定义 NDJSON 而不是 JSON-RPC 2.0。**（代码强制）`-p/--print` 的 stream-json、`--sdk-url` 的 WebSocket/SSE、hooks、plugin/marketplace、MCP 双向各自有生命周期；stdin 行解析为 user、control_request、control_response、assistant/system 历史、keep_alive 或 update_environment_variables，stdout 统一 NDJSON 并有 stdout guard。控制帧是 `{type:'control_request', request_id, request}` 与 `{type:'control_response', response:{subtype,request_id,...}}`，没有 `jsonrpc`、`method`、`params`；只有嵌在 `mcp_message` 里的 MCP 消息才是 JSON-RPC 2.0。`initialize` 每进程只能成功一次，交换 hooks、agents、systemPrompt、sdkMcpServers、jsonSchema 等配置与 commands、models、output_styles、account 等清单，但没有 protocolVersion 或统一 CapabilitySet（`src/cli/structuredIO.ts:135-187,333-467`、`src/entrypoints/sdk/controlSchemas.ts:57-95,552-636`、`src/cli/print.ts:2863-2917`）。

2. **Codex 的 app-server 是 JSON-RPC 变体，exec --json 是第二套方言；两者 item 语义不同。**（代码强制）app-server 有 thread/turn/item 层级与 delta 通知族，但响应只有 userAgent，没有协议版本；`item/started` 对 AgentMessage/Reasoning 在 app-server 上照常发出，只有 `exec --json` 的 JSONL 投影会在完成时才发。`ThreadItem` 有 19 个变体（16 个 struct 加 WebSearch、Sleep、ImageGeneration 三个 tuple）。审批是 server→client request，decision 包含 Accept、AcceptForSession、AcceptWithExecpolicyAmendment、ApplyNetworkPolicyAmendment、Decline、Cancel。resume 返回完整 Thread 与历史 turns/items，但源码没有 replay 标记（`codex-rs/app-server-protocol/src/protocol/v2/item.rs:236-433,1443-1541`、`src/bespoke_event_handling.rs:1077-1105`、`codex-rs/exec/src/event_processor_with_jsonl_output.rs:343-351`、`protocol/v2/thread.rs:354-500`）。

3. **DSH 的 SessionEvent 最接近 canonical envelope，但 SDK 无版本协商，ACP 会丢失中断语义。**（代码强制）`SessionEvent` 有连续 seq、time、type、data 与 ignorable 标记；assistant/message 携带 assembled message、compact timed stream、可选 usage 与 interrupted。SDK 只交换 cwd/provider/model，`serverInfo.version` 固定为 0.0.1，没有协议协商；ACP 把 aborted、blocked、error 压平成 end_turn，且不提供 per-prompt 归属。SESSION_FORMAT_VERSION 为 4，header 位置与 ignorable 读取规则是版本化契约的一部分（`packages/core/session/src/types.ts:282-429,486-517`、`packages/sdk/protocol/src/types.ts:148`、`packages/acp/acp/src/content.ts:76-83`）。

4. **RSIHub 是文件 action 协议，Harbor 是进程内 BaseAgent 加事后 ATIF；两者都不是实时事件流。**（代码强制 + 文档声明）RSIHub 的 `actions.jsonl` 有 started/completed/failed 三相位，`action_id` 是幂等键，phase 只是状态；同 action_id 同 payload 返回原终态 receipt，异 payload 报错，未终态 started 必须先 resolve-interrupted。`agent_handoff` 用 staging、backup、新旧 digest、symlink 拒绝、fsync 与原子 rename，是五者中最完整的文件导入 journal。Harbor 的 BaseAgent 用 14 个静态 `AgentCapabilities` 字段声明能力，ATIF 接受 v1.0 到 v1.8 但文档只写 v1.7，artifact manifest 只有 source/destination/type/status/service/exclude，没有 sha256；其 AcpRunner 通过 ACP initialize 握手，但 BaseAgent 本身没有宿主 wire 握手（`src/evolve/agent_driver.py:262-278,340-369`、`src/evolve/agent_handoff.py:27-137`、`harbor/src/harbor/agents/base.py`、`agents/installed/acp_runner.py:690-707`、`models/trial/artifact_manifest.py:6-21`）。

5. **没有一家提供完整 CapabilitySet；能力必须由 declared、observed、verified 三层合成。**（代码强制 + 推断）Claude 的 initialize 返回配置与模型清单，但没有 control subtype、hook 事件或 partial 支持列表；Codex 只有客户端 opt-in 与 userAgent；DSH 的 SDK 没有版本协商；Harbor 的 14 个静态 bool 把「未探测」与「不支持」合并；RSIHub 的 12 个 action 字段只描述文件协议。`probe_kind`（file/exec/hook/handshake/runtime_observe）与 `canary_level`（L0-L3）、`evidence_grade` 必须分开，不能压成一个 L0-L3 字段。

6. **事件归一没有共同 envelope，五家的排序、id、delta 与 usage 语义都不同。**（代码强制）只有 DSH 有连续 seq 与 time；Codex 无 seq，item 毫秒、thread 秒，慢连接会被断开；Claude 的 assistant/system/result 无 timestamp，只有 user 可选 timestamp；Harbor 的 ATIF 是事后转换且每 2 秒重写；RSIHub 的 seq 是写入位置，可能不连续。delta 权威性也不同：Codex 的 PlanDelta 注释明确不能假设拼接等于 completed plan；DSH 的 assistant/message.stream 是 compacted，不保证拼接等于 final；Claude 的 stream_event 是原始 provider 事件。只有明确 `delta_authority=authoritative` 的方言才做拼接一致性检查。

7. **session_id 与 run_id 必须分离，resume 历史必须标 replay。**（代码强制 + 推断）Claude 的 session_id 跨多轮 ask 不变，Codex 的 threadId 跨 turn 不变，DSH 的 sessionId 跨 resume 不变；把 session 当 run 会合并多次执行、重试与 resume，破坏预算、lease、attempt 与归因。Codex `thread/resume` 返回 Thread 与可选历史页，DSH `session/resume`、Claude `--resume` 都恢复历史；适配器必须把历史事件标 `origin.replay=true`，按 native id/dedup_key 与旧事件对齐，不重复计数、不重放副作用、不重算 usage/预算。Codex 源码没有 replay 字段，标注属于 inference（`codex-rs/app-server-protocol/src/protocol/v2/thread.rs:354-500`、`packages/sdk/protocol/src/types.ts:148`）。

8. **usage 有累计快照、last 增量与缺失三种语义，不能统一相加。**（代码强制）Claude 的 result 带 usage 与 total_cost_usd；Codex 的 thread/tokenUsage/updated 同时有 total 与 last；DSH 的 assistant/message.usage 可选，assistant/attempt 无 usage；Harbor 的 Metrics 全可选，部分 cost 为 null；RSIHub 缺失写 0。TraceEvent 必须带 scope（attempt/turn/session/thread/trial）、is_cumulative、counter_reset、provider_reported 与 price_version；缺失写 null，不写 0，禁止同时累加 total 与 last。

9. **安装通道与可逆性差异很大，但没有一家有文件级 InstallLedger。**（代码强制 + 文档声明）Claude 先写 settings 再物化插件，失败不回滚，managed settings 只读且有 allowManagedHooksOnly、strictPluginOnlyCustomization、marketplace allow/block；Codex 只删插件根与 config 表项，hooks.state 可能残留；DSH 的 plugin-manager 有 install-state/cancel 与 profile package.json/pnpm-lock.yaml 恢复，但没有文件级 ledger/rollback，node_modules/store/logs 会残留；RSIHub 只有 handoff journal；Harbor 用 environment.delete 与可选 checksum，没有通用 uninstall。GUI 或其他客户端可能在 ORSI 之外写 settings，apply 必须带 expectedVersion/before_hash，漂移记 state_drift 而不是覆盖。

10. **Conformance 与 trust 没有现成可借的统一套件。**（代码强制 + not-found）Claude 没有 wire schema 产物；Codex 有 schema fixture 与预计算导出；DSH 有构建期 schema/typecheck；RSIHub 没有 adapter conformance；Harbor 有 trajectory validator 但没有 adapter 套件。五家的进程隔离也不同：DSH 插件在宿主进程内、沙箱外运行；Harbor 的 Claude Code 默认 bypassPermissions；Codex exec 默认无审批；适配器继承用户环境变量会把密钥带进子进程。0.2 必须自建 C0-C4，并把 hook 崩溃 fail-open、版本漂移、stdout 半行、orphan grandchild、重复 shutdown 纳入负例。

11. **M0 0.1 有四处必须修正，否则 0.2 事件流会被静默丢弃。**（代码强制）`describe` 要求 capabilities key 集合完全相等，与「declared ⊆ manifest」冲突；`shutdown` 只发送请求后等进程退出，不读响应也不检查退出码；stderr 直接 inherit，可能污染或泄漏；spawn 继承全部环境变量。更关键的是 M0 的 `wait_response` 只接受 id 匹配的消息，其他消息直接 continue，因此 `event.batch` 通知在等待任何 response 时会被丢弃。0.2 若采用同 stdio notification，必须先改 Kernel 的 response/notification 解复用；否则应改为 `events.fetch` 拉取（`packages/orsi-core/src/adapter.rs`、`src/doctor.rs`）。

12. **术语冲突仍然存在：GLOSSARY 把 Artifact 叫「资产」，而 v1 §3 用 Artifact 表示内容寻址输出、Asset 表示可版本化 harness 资产。**（ORSI 文档）事件里的 `artifact.produced` 必须按 v1 §3 定义 payload，不能沿用 GLOSSARY 的旧义；否则 Host Adapter、安装包与 RSI 资产会继续混用（[术语表](../GLOSSARY.md):55、[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):73-76）。

### 五宿主能力与事件矩阵

| 维度 | Claude Code | Codex | DSH | RSIHub | Harbor |
|---|---|---|---|---|---|
| 嵌入面 | -p stream-json、--sdk-url、hooks、plugin、MCP | app-server JSON-RPC 变体、exec --json、exec-server | SDK stdio、ACP、HTTP/WS、Cordis | action JSON 文件协议 | 进程内 BaseAgent、ACP、trial |
| 握手/版本 | initialize 配置清单；无 protocolVersion | 客户端 opt-in；响应只有 userAgent | SDK 无版本；ACP 有 protocolVersion 与能力 | 无握手 | BaseAgent 无 wire 握手；AcpRunner 有 ACP 握手 |
| 能力载体 | plugin manifest + settings；无运行时 CapabilitySet | 客户端 opt-in、exec-server 11 bool、JSON Schema | DshManifest、Config schema、ACP capabilities | 12 action 字段表、AgentLimits | 14 个静态 AgentCapabilities |
| 事件族 | 24 类 SDKMessage 加 3 个内部类型加 control | thread/turn/item 加 19 个 ThreadItem 加 delta 加 hook | SessionEventMap 加 approval/hook/compaction | actions.jsonl 三相位 | TrialEvent 7 加 LogEntry 加 ATIF |
| 顺序/时间 | 无 seq；仅 user 可选 timestamp | 无 seq；item 毫秒、thread 秒 | 连续 seq 加 time | seq 为写入位置，可能不连续 | 事后转换，2 秒重写 |
| 消息/delta | stream_event 原始 provider 事件，条件开启 | item/started 在 exec 滞后；PlanDelta 非权威 | assistant/message.stream 为 compacted | 无消息/delta | 无 delta；converter 聚合 |
| 工具生命周期 | tool_use/tool_result 推导；无通用 progress | CommandExecution/McpToolCall 有 status/exit/duration | tool/call 加 tool/result；无耗时/退出码 | action 级；无 tool 细节 | ATIF ToolCall 无耗时/退出码 |
| 审批/中断 | can_use_tool 条件性；hook/SDK 竞速 | server→client request；decision 集合 | approval/asked|decided 闭集；SDK 无审批 | 无审批/中断事件 | 无宿主审批；agent 默认 bypass |
| usage/cost | result 汇总 usage/cost/modelUsage | thread total/last；exec 用 total | assistant/message.usage 可选；ACP 条件 usage_update | action cost；缺失写 0 | Metrics 全可选；部分 cost 为 null |
| 子 agent | parent_tool_use_id；transcript subagents | parentThreadId；独立 thread | header.parentSession；fork 误报 | fork genid；无事件父子 | subagent_trajectories |
| 安装 | settings→installed_plugins V2→cache | plugin/install 加目录加 config.toml | pnpm profile 加 bundle patch | Docker image/command | install/setup；ACP 安装 |
| 卸载/残留 | orphan 7 天；data/secrets 删除 | 删根加 config 表；hooks.state 残留 | node_modules/store/logs 残留 | 容器清理；workspace 备份 | environment.delete；无通用 uninstall |
| 账本/回滚 | 无 ledger/rollback | 无 ledger；reconcile 非 readiness | 快照 package.json/lock；无 ledger | handoff digest/backup/rename | 无 ledger；无 rollback |
| 信任/沙箱 | 进程 trust、plugin policy；无签名 | 无签名；providerId 非证明 | 进程内受信插件；Web token/Cookie；无签名 | trusted host；Docker 沙箱 | 无签名；可选 checksum；容器隔离 |
| conformance | 无 wire schema 产物 | schema fixture 加预计算导出 | 构建期 schema/typecheck | 无 adapter conformance | trajectory validator；无 adapter 套件 |

### 归一缺口矩阵

| 字段 | Claude Code | Codex | DSH | RSIHub | Harbor |
|---|---|---|---|---|---|
| 连续 seq | 缺 | 缺 | 有 | 写入位置，可能不连续 | 缺 |
| 父事件 id | parent_tool_use_id（部分） | parentThreadId（thread 级） | surface sourceEventSeqs | 缺 | subagent 轨迹 |
| tool 起止时间 | 只能推导 | CommandExecution 有 durationMs | 缺 | 缺 | ATIF 无耗时 |
| approval principal | 缺 | decision 有，但无人类身份 | 缺 | 缺 | 无宿主审批 |
| artifact sha256 | 缺 | 缺 | 缺 | handoff digest 有 | manifest 无 |
| delta 权威性 | stream_event 原始 | PlanDelta 非权威 | stream compacted | 无 | 无 |
| usage 语义 | result 汇总 | total/last | 可选/缺失 | 缺失写 0 | 可空 |
| resume 标记 | 无 replay 字段 | 无 replay 字段 | resume 恢复 | 无 | 无 |

### 候选协议：Adapter Protocol 0.2

**Wire 与权威。** 保留 JSON-RPC 2.0 over stdio，一行一帧，UTF-8，不支持 batch；Kernel 是 client，Adapter 是 server。0.2 不允许 Adapter 发请求，只允许发通知；审批采用 Adapter 发 `approval.requested`、Kernel 用 `approval.decide` 回传的拉取式设计，避免在 Kernel 引入 server→client request 调度。stdout 只允许协议帧，非 JSON 行记 `stdout_violation` 并失败；stderr 由 Kernel 有界捕获（建议 256 KiB ring）并脱敏，不直通。请求超时返回 `result_unknown`；非幂等方法不自动重试，幂等方法用 `operation_id` 重试并返回原 receipt。限额在 manifest.limits 声明，Kernel 取较小值并在 `effective_limits` 回显；候选默认 request 10 秒、shutdown 5 秒、单行 8 MiB、未消费预算 32 MiB、max_inflight 32、event credit 256 条/1 MiB。

**Descriptor 与 CapabilitySet。** Descriptor 是 manifest 扩展：schema_version、id、kind、protocol{name,major,minor,patch}、adapter_version、content_hash、host{product,runtime,min_version,max_version,surfaces}、capabilities、event_dialects、install、limits、permissions、artifacts、trust、approval_mode、conformance、compatibility、extensions。CapabilityEntry 字段：capability_id（命名空间点号，如 asset.skill、event.hook、approval.delegated、install.ledger）、subject、host_product、runtime_product、scope、surface、path、format、install_mode、state（supported/degraded/unsupported/unknown/deprecated）、capability_version、evidence（declared/doc/static/handshake/canary/observed）、probe_kind（file/exec/hook/handshake/runtime_observe）、canary_level（L0-L3）、observed_at、expires_at、limits、fidelity、evidence_ref、constraints。`probe_kind` 与 `canary_level` 必须分开，不能把「如何探测」和「证据强度」压成一个字段。

**三层能力集合。** declared 来自 manifest，observed 来自 detect/握手，verified 来自 canary；declared 只用于生成 plan，apply 至少用 L2 证据。事件能力按 family 拆分，禁止一个 events 布尔：event.user/assistant/tool/hook/approval/usage/artifact/status/install，每条带 schema_version、mapping_version、fidelity（native/projected/inferred/lossy/absent）、ordering（seq/per_connection_fifo/none）。digest 按 capability_id 排序，域分隔 `orsi.capability.v1`，ORSI-CANON-1 键排序、拒绝非整数、不做 Unicode 归一化；纳入 state/version/scope/surface/install_mode/limits/constraints/permissions 与 event dialect 的 id/schema_version/mapping_version/families/fidelity，排除 observed_at/evidence_ref/expires_at/描述。签名覆盖 declared_digest 与 artifacts，不覆盖 observed/verified；签名证明来源与完整性，不证明能力。

**Lifecycle 与版本。** 保留 initialize/describe/detect/health/shutdown，新增 plan/apply/probe/events 与 Host Adapter 的 install.*。initialize 请求含 protocol 对象、client、adapter{id,version,manifest_hash}、capabilities{offer,require,optional}、host_context、event_subscriptions、limits、permissions{requested}、canary_level、nonce；响应含 protocol{major,minor,negotiated_minor}、declared_digest、effective_digest、capabilities{accepted,rejected,unknown,required_missing}、effective_limits、permissions{granted,denied}、event_dialects、install、health、negotiation_id、expires_at、warnings。major 必须相等，minor 取双方较小值，patch 只作信息；major 不等返回 protocol_major_mismatch 并退出码 2。未知 offer 忽略并记录；未知 require 返回 unknown_required_capability；缺失 optional 降级并 warning；缺失 require 在 plan/apply 前 fail-closed。describe 只校验 declared ⊆ manifest，不要求 key 集合相等；detect 必须返回结构化的 host/trust/evidence/limitations；health 返回自检对象；shutdown 必须读响应与退出码，再按 SIGTERM → SIGKILL → reap 回收。

**状态机与 drift。** 状态机：spawned → initializing → ready → planning → applying → probing → ready；ready/degraded → shutting_down → exited；任意 → failed；events_active 是 ready 的子状态。每进程只能成功 initialize 一次；同 nonce 幂等返回同 negotiation_id，不同 nonce 返回 already_initialized；未初始化请求返回 not_initialized；shutdown 后拒绝一切请求，重复 shutdown 幂等。重协商触发：适配器重启、宿主版本/配置/flag/模型路由变化、TTL 到期、observed 与声明矛盾、digest 漂移但 major 未变；写 `adapter.negotiated` 或 `adapter.capability_drift` 事件。negotiation record 记录 negotiation_id、adapter_id/version/content_hash、manifest_hash、declared/effective digest、协议版本、宿主指纹、config_hash、flags_hash、model_route、effective_limits、permissions、evidence、canary_results、status、created_at、last_verified_at、expires_at。

**事件流。** 不另开 fd 或 socket；同一 stdio 上 Adapter→Kernel 用 `event.batch` 通知，Kernel→Adapter 用 `event.ack` 请求与 `events.fetch` 请求。`event.batch` 含 stream_id、from_seq、events、batch_bytes、batch_hash；`event.ack` 含 stream_id、contiguous_through、credit_granted；`events.fetch` 含 after_seq、max_events、max_bytes，返回 events、next_seq、gap。关键前提是 Kernel 必须先改 response/notification 解复用：单 reader 解析所有帧，response 唤醒 waiter，notification 入事件队列；M0 0.1 的 `wait_response` 只接受 id 匹配消息，会把 `event.batch` 静默丢弃，0.2 不能直接复用。若不愿改 M0 客户端，0.2 应改为 `events.fetch` 拉取。seq 按 (session_id,stream_id) 单调连续，由适配器分配；Kernel 的 Event.seq 是全局权威，入库时重新分配，两者不得混用。缺口必须显式发 `event.gap`，cause 闭集 host_dropped/transport_reset/parse_error/buffer_overflow/unknown；不得静默丢帧，不得补造事件。

**TraceEvent 信封。** 字段：event_id、session_id、run_id、attempt_id、parent_id、seq、stream_id、occurred_at、occurred_at_source（host/adapter_receive/kernel_record）、kind、actor{type,id,name,model}、origin{adapter_id,adapter_version,host,host_version,surface,native_type,native_session_id,native_turn_id,native_item_id,native_seq,replay}、payload、raw_ref、dedup_key、redaction、provenance、trust、capture_completeness、order_basis。`event_id` 由适配器生成 UUIDv7，不可变；`dedup_key=sha256(adapter_instance_id,native_session_id,native_stream,native_id,native_phase)`；Kernel 在 (session_id,dedup_key) 建唯一索引，重复投递返回原 event_id。无原生 id 的流（Claude stream_event、Codex exec 部分 item、Harbor 重写快照）用适配器持久 cursor 生成 ordinal 加 content_sha256，ordinal 必须由持久 cursor 复现。

**Kind 闭集。** session.started/snapshot/ended、turn.started/result/ended、step.started/ended、message.user/assistant/system/developer、message.delta、tool.call.started/updated/completed、approval.requested/decided、interrupt、hook.started/completed、usage.reported、error、context.compacted、plan.updated、artifact.produced、trace.gap/parse_error、install.started/progress/completed/failed/rolled_back、unknown。`log.appended` 作为显式 ignorable 扩展，不参与未知 kind 拒收；新增 kind 走 minor。未知 kind 默认拒收（显式 ignorable 例外）。注意 §7 的 RSIHub action.* 不再新增独立 kind，统一映射到 tool.call.* 或 step.*；approval 使用 decided 而不是 settled；turn.result 与 turn.ended 分开，result 带 usage/stop_reason，ended 只表示边界。

**session 与 run、delta 与 final。** session_id 与 run_id 必须分离：Claude 的 session_id 跨多轮 ask 不变，Codex 的 threadId 跨 turn 不变，DSH 的 sessionId 跨 resume 不变；run_id 只在适配器声明的 run 边界创建。delta 带 message_ref/block_index/delta_kind；final 带 finalizes_event_id 与 content_sha256。每个方言声明 `delta_authority=authoritative|non_authoritative`：Codex PlanDelta 与 DSH compacted stream 是 non_authoritative，final 权威，不做拼接一致性检查；只有 authoritative 才写 delta_final_mismatch，且不覆盖 final。

**usage、approval 与 interrupt。** usage.reported 带 scope（attempt/turn/session/thread/trial）、is_cumulative、counter_reset、provider_reported、price_version；缺失写 null 不写 0；禁止同时累加 total 与 last。approval.requested 带 approval_id、tool_call_id（可为 null）、available_decisions、action_digest、expires_at；approval.decided 带 decision_source（user/policy/hook/auto）、scope（once/session）、decision（allow/deny/cancel/timeout/unavailable）；审批不可见时声明 approval_visibility=outcome_only|unavailable，不伪造 asked。interrupt 是结果事件，不是请求：turn/interrupt 的结果、宿主 SIGINT、DSH turn/end aborted 都映射到它并保留 native reason；不要把请求本身当事件。

**raw_ref 与 CAS 归属。** Adapter 先把自己收到的原始帧写入本地不可变 spool（路径、digest、size、retention），事件只带 spool 的 sha256/media_type/offset/length；Kernel 通过有界 upload/fetch 把需要的原始帧写入自己的 CAS，并返回 receipt，事件最终只带 Kernel CAS digest。Adapter 不直接写 Kernel CAS，也不直接写 Kernel 数据库；Kernel 是唯一持久状态权威。redaction 在写 spool 前执行，secret 不进事件、日志、prompt、argv；raw_ref 缺失时 capture_completeness=partial。

**归一责任。** 0.2 明确二选一并写进 v1 §8：Adapter 负责 native→canonical 的带版本映射（mapping_version + raw_ref），Kernel 负责 schema 校验、去重、全局 seq、入库与不可信字段隔离；或 Adapter 只发 native envelope，Kernel 持有 mapping registry。推荐前者，因为适配器最了解宿主方言；但 Kernel 必须保留 mapping_version 与 golden fixture 的校验权，不能完全信任适配器。每个方言必须有 raw + normalized 两份 golden fixture；只回放归一后事件不算 conformance。

**逐宿主映射要点。** Claude：24 个 SDKMessage 加 3 个内部类型；assistant→message.assistant、user→message.user、stream_event→message.delta、system/init→session.snapshot、result→turn.result、hook_*→hook.*、can_use_tool→approval.requested；tool 起止只能从 tool_use/tool_result 推导并标 derived；assistant/system/result 无 timestamp；hook 遥测无 tool_use_id；init 每轮重复。Claude 的 hook 采集必须记录 27 个 HOOK_EVENTS 的名称、command/prompt/http/agent 四类实现、command hook 的 stdin JSON（session_id、transcript_path、cwd、tool_*）、exit 0/2 语义、HookJSONOutput、hook_started/progress/response 字段，以及 `--include-hook-events` 与 `--sdk-url` 的门控；拿不到 tool_use_id 时不要伪造关联。Claude 归一是双源：SDK 流负责实时性，JSONL transcript 负责 DAG、timestamp 与完整消息；transcript 是 inference，缺失或截断时降 capture_completeness，不写「唯一全保真来源」。Codex：thread/started→session.started、turn/started|completed→turn.*、item/started|completed→tool.call.* 或 message.*、thread/tokenUsage/updated→usage.reported、ServerRequest→approval.requested、serverRequest/resolved→approval.decided；app-server 的 item/started 是真实开始，exec --json 的 AgentMessage/Reasoning 在完成时才发；app-server 无 seq。Codex delta 映射要覆盖 agentMessage/delta、plan/delta、reasoning summaryTextDelta/textDelta/summaryPartAdded、commandExecution/outputDelta、fileChange/patchUpdated、terminalInteraction 与 mcpToolCall/progress；PlanDelta 明确非权威，commandExecution outputDelta 按 UTF-8 lossy 处理并保留 raw_ref。DSH：SessionEvent 的 {type,seq,time,data,ignorable} 最接近规范；assistant/message→message.assistant（stream 展开为 delta）、tool/call|result→tool.call.*、approval/asked|decided→approval.*、hook/invoked|result→hook.*；ACP 是派生子集，aborted/blocked/error 被压平成 end_turn。RSIHub：actions.jsonl 的 started/completed/failed→tool.call.* 或 step.*；action_id 是幂等键，phase 只是状态；handoff journal 的 digest/backup/rename→artifact.produced 与 trace.*；没有 assistant/tool/hook/approval 事件。Harbor：TrialEvent 7 个生命周期→run/trial；LogEntry→log.appended（ignorable 扩展）；ATIF 的 Step/ToolCall/Observation/Metrics 是事后转换，step_id 连续但原始顺序丢失，tool 无耗时/退出码，错误在 TrialResult.exception_info。

**Artifact 事件。** `artifact.produced` 的 payload 必须含 artifact_id、sha256、media_type、size、provenance、source_event_id、refs、capture_completeness；sha256 缺失时写 null 并标 unknown，不补默认值；Harbor manifest 无 sha256、Claude/Codex/DSH 无 artifact 事件，都要显式降级而不是伪造。Artifact 是内容寻址输出，Asset 是可版本化 harness 资产，两者不能混用。

**InstallBundle 与 InstallLedger。** InstallBundle 是不可变计划：bundle_id、bundle_version、orsi_version、host{id,kind,channel}、host_version_range、scope、policy_snapshot（managed allow/block、plugin-only、marketplace allowlist）、files[{path,sha256,ownership:whole|partial|shared,mode,size,kind}]、config_patches[{target,format,pointer,op,before_hash,after_hash,value_ref,precondition}]、requires、permissions、content_hash、signature、signer、trust_tier、distribution_bundle_hash。InstallLedger 是可追加状态机：ledger_id、bundle_id/version、orsi_version、plan_hash、operation_id、host、host_version_actual、version_source、evidence_grade、scope、channel、status、files[{path,sha256_before,sha256_after,ownership,mode_before,mode_after,backup_path,state}]、config_patches[{target,pointer,before_hash,after_hash,backup_ref,applied,reverted}]、backup_dir、rollback、tombstone、residuals、adapter_version、prev_hash、hash。v1 已要求 ledger 记录 orsi_version，0.2 必须保留，不能只放在 bundle 里。

**安装方法族与顺序。** install.plan/apply/verify/uninstall/rollback/list/recover；事件 install.started/progress/completed/failed/rolled_back，统一带 operation_id、ledger_id、seq、host_refs。apply 固定顺序：stage（backup_dir/staging/<plan_hash>/ 生成全部新文件并逐文件 sha256）→ verify → promote（同文件系统 rename；跨文件系统 copy+fsync+rename）→ config CAS（按 pointer，带 expected before hash 或宿主 expectedVersion）→ read-back（逐文件与逐配置）→ commit（写 applied 与 receipt）。任何一步失败按逆序回滚，禁止先写宿主 settings 再物化。幂等键由 (bundle_id,bundle_version,host,scope,plan_hash,kind) 派生；同键同 payload 返回原 receipt，异 payload 返回 conflict；in-flight 同键 attach；崩溃后 install.recover 读 journal，续跑或标 interrupted。

**Uninstall 与残留。** 逆序：先恢复 config_patches（仅当 current_hash==after_hash，否则记 residual modified，不覆盖），再把 host_ref 切到禁用/注销并 verify，再删 ownership=whole 且当前 sha256 匹配的文件，再删 ORSI 创建且为空的目录，最后写 tombstone。路径必须 realpath 且不得逃逸 install_root，拒绝 symlink 组件；backup_dir 必须在宿主安装根之外。zero-residue 收窄为「无 ORSI-owned whole 文件残留、配置按 pointer 恢复、ORSI 创建的目录已删」；shared/external（node_modules、pnpm store、marketplace cache、keychain、宿主日志、/tmp task output）登记 residuals 并给 reason 与 purge_after，不得声称零残留。已存在的非 ORSI 安装先 adopt/observe：Claude 用 `claude plugin list --json`，Codex 用 `codex plugin list --json`，DSH 用 plugin-manager 的 list_bundles action（不是 CLI 命令），Harbor 用 `harbor agent schema` 或 trial result/BaseAgent capabilities；不存在的入口标 not-found，不写虚构命令。

**Managed 策略与外部写入。** install.plan 必须先做 policy gate：Claude 的 managed settings 只读、allowManagedHooksOnly、strictPluginOnlyCustomization、strictKnownMarketplaces/blockedMarketplaces、isPluginBlockedByPolicy；Codex 的 configRequirements/read allowed* 策略；DSH 插件页/plugin_manager 启停。apply 记录 writer/actor 与 expectedVersion/before_hash，检测 GUI 或其他客户端在 ORSI 之外写 settings，漂移记 state_drift，不覆盖；adopt 覆盖 GUI 已有安装，只观察不接管删除。

**Conformance C0-C4。** C0 静态：manifest schema、protocol 允许集合、kind、capability 名、artifact sha256、detached signature、撤销状态；不证明运行时支持、宿主存在、安装可逆或第三方代码安全。C1 握手与能力：initialize 正负例（major 不匹配、minor 较新、未知 optional、未知 require、重复 initialize、digest 不匹配）、describe 的 declared ⊆ manifest、detect 结构化、health 自检、negotiation record 写入；不证明能力真实、限额被执行、宿主可用。C2 事件回放与去重：raw+normalized golden fixture、seq 连续、ack/backpressure、gap 报告、重复投递幂等、delta/final 一致、resume 双跑不增事件、未知事件 fail-closed、response 等待期间插入 event.batch、慢消费者、断连重放、注入负例（伪造 tool_result、additionalContext 指令、密钥外泄）。C3 安装/卸载/canary：plan 确定性、apply 幂等、before/after 入 ledger、崩溃点注入后的 roll-forward/rollback、uninstall 哈希守卫与 pointer 恢复、managed/protected blocked、hook 崩溃 fail-open、正 canary（no-op skill 与 hook nonce 被复述）与负 canary（卸载后不复述）；canary 绑定 host 版本、binary hash 与时间，过期重跑。C4 行为评测：在声明的任务集、环境、预算与 judge 下比较候选与基线；四态 PASS/FAIL/UNVERIFIED/UNSCORED 加 coverage 与泄漏检查；报告是可校验 Artifact。报告字段：suite_version、layer、check、result、evidence_grade、probe_level、host_version、binary_hash、fixture_hash、observed_at、expires_at、effective_digest、failure_reason、untested；布尔 ok 无法区分不支持、未探测、探测失败与说谎。C1/C3 在宿主版本/配置 hash 变化后必须重跑，旧报告自动过期。

**退出码与进程回收。** 0 成功、1 负结果、2 用法或协议版本不匹配、3 宿主缺失或不信任、4 需审批、5 可重试失败、130/143 中断。宿主退出码必须映射：Claude -p 的 result.is_error?1:0 与 SIGINT 的 gracefulShutdown(0)、Codex 无 health/shutdown、DSH 的 -32601/-32603 都要转换。stdout 纯净：conformance 断言每一行都是协议帧；非 JSON、id 不匹配的响应、未声明通知类型都算违规。进程回收：适配器放独立进程组，shutdown 超时按 SIGTERM → SIGKILL 杀整组并 reap；测试 orphan grandchild、忽略 SIGTERM、shutdown 后 exit 1、重复 shutdown、stdout 半行、二进制垃圾、非法 UTF-8。

**Trust。** manifest 增加 trust{tier,signature,key_id,alg}，签名覆盖 declared_digest 与 artifacts；tier 为 official/verified/community/local；未签名第三方默认拒绝；撤销列表在 C0 与 doctor 检查。即使 verified 也沙箱：AdapterSandboxProfile 默认 network deny、只读 workspace 加 scratch、env allowlist、no inherited fds、rlimit/cgroup、process group kill；平台实现待 ADR。spawn 必须 env_clear 后只注入最小环境（PATH、scratch HOME、LANG、显式变量）；secret 用 fd 3 或 600 文件注入并写 secret_ref 而非值；stderr 有界捕获并 redact；TraceEvent 做密钥模式扫描，命中即拒绝写入 memory/experience/asset。approval 是能力，不是宿主默认；manifest 的 Descriptor 必须声明 approval_mode（none/delegate/observe）与 decision 集合；无委派通道时副作用 step 默认 deny，不能沿用 Claude bypassPermissions、Codex AskForApproval::Never、Harbor approve-all。宿主事件是 untrusted data：所有文本带 provenance 与 trust（trusted/untrusted/quarantined），只作数据进入 Context；权限、路径、命令只由结构字段驱动；未知事件默认 fail-closed（显式 ignorable 例外）；tenant/project/run scope 绑定 adapter 实例，跨租户默认不共享；sealed 评测用独立 adapter 进程、独立 namespace、network deny、只读 sealed corpus，结束后做残留扫描与泄漏 canary。

### M0 0.1 到 0.2 的差距

- **保持**：JSON-RPC 2.0 over stdio；manifest 八字段；五个握手方法；10 秒请求超时、5 秒 shutdown 超时、8 MiB 单行、32 MiB 未消费预算；有界通道；append_guarded 的 event_id 幂等与 prev_hash/hash；CAS；conformance 骨架。
- **修改**：protocol 从字符串改对象并保留 0.1 legacy 解析；capabilities 从 BTreeMap<String,Value> 改 typed CapabilityEntry；initialize 的 capabilities:{} 改真实 offer/require/optional 与 host_context；describe 的 key 全等改 declared ⊆ manifest；detect 的任意 object 改结构化；health 的单一 status 改自检对象；shutdown 增加响应读取与退出码检查；stderr 从 inherit 改有界捕获；spawn 从继承 env 改 env_clear 加 allowlist；Kernel 增加 response/notification 解复用。
- **新增**：declared/effective digest；negotiation record 与 adapter.negotiated/capability_drift；plan/apply/probe/events；event.batch/event.ack/events.fetch 与 event.gap/parse_error；install.* 与 InstallLedger；canary；签名与 trust tier；AdapterSandboxProfile；approval_mode 与审批事件；C0-C4 报告字段。
- **删除/禁止**：capability key 集合完全相等；stderr 直通；继承全部环境变量；把 system/init 当会话开始；把 delta 当 final；把 session_id 当 run_id；把未探测的 false 当不支持；把 adapter 本地 raw spool 当 Kernel CAS。
- **迁移顺序**：Descriptor/CapabilitySet 与 digest → initialize 协商与 negotiation record → Kernel 事件解复用与事件流 golden fixture → install ledger → trust 与 sandbox；每一步保留 0.1 fixture 回归，0.2 适配器必须能用 legacy 0.1 客户端跑只读。

### v1 修订候选

- §8 改为 wire contract + Descriptor + Lifecycle 状态机 + events 流 + install.* + conformance C0-C4；保留七类 Adapter 与 Host Adapter 额外职责；明确归一责任：Adapter 做带 mapping_version 的 native→canonical 映射并保留 raw_ref，Kernel 做 schema 校验、去重、全局 seq、入库与不可信字段隔离。
- §10 把 InstallLedger 扩为 InstallBundle/InstallLedger 两对象与状态机，明确 zero-residue 收窄、backup 在宿主根之外、adopt/observe、签名与撤销绑 declared_digest；ledger 保留 orsi_version。
- §11 增加 AdapterSandboxProfile、secret broker 的 wire 形式、approval_mode 传播、provenance/trust 与 injection 负例；§14 的 M2 增加 C0-C3、正负 canary、10 条任务重复、事件填充率、残留扫描与审批传播；M0 改为 0.2 握手 + C0/C1。
- GLOSSARY 把当前 Artifact（资产）条目改名为 Asset（资产），新增 Artifact（产物）为内容寻址输出；术语统一前，schema 与 API 不要用 Artifact 指资产。

### 避免

- 不要把宿主产品版本当协议版本，也不要把产品版本当能力证明；协议 major/minor、capability_version、event dialect 版本、session format 版本必须分开。
- 不要把 `describe` 的 capabilities key 集合要求完全相等；declared ⊆ manifest，observed/verified 另算。
- 不要把未探测的 false 当不支持；必须区分 supported/degraded/unsupported/unknown/deprecated，并写 evidence 与 probe_kind。
- 不要把 `probe_kind` 与 `canary_level` 压成一个 L0-L3 字段；一个回答「怎么探测」，一个回答「证据多强」。
- 不要把 `event.batch` 直接塞进 M0 的同 stdio 客户端；先改 response/notification 解复用，否则通知会被静默丢弃，或改用 `events.fetch` 拉取。
- 不要把 delta 当 final；Codex PlanDelta 与 DSH compacted stream 明确不保证拼接等于 final，只有 authoritative 才做一致性检查。
- 不要把 session_id 当 run_id；session 跨多轮/多 turn/resume 不变，run 是执行边界。
- 不要把 resume 返回的历史事件重复计数；标 origin.replay，按 native id/dedup_key 对齐，不重放副作用、不重算 usage/预算。
- 不要把 usage 的 total 与 last 同时累加；缺失写 null 不写 0，必须带 scope 与 is_cumulative。
- 不要把 approval 的 outcome 当 principal；approval.requested 的 tool_call_id 可为 null，不可见时声明 outcome_only/unavailable。
- 不要把 turn/interrupt 请求本身当事件；事件是 TurnAborted/TurnCompleted(status=Interrupted) 或等价的 interrupt 结果。
- 不要把 raw spool 当 Kernel CAS；Adapter 只写本地不可变 spool，Kernel 通过有界 upload/fetch 写入自己的 CAS 并返回 receipt。
- 不要把安装的 zero-residue 说成绝对零残留；shared/external 残留必须登记 residuals 与 purge_after。
- 不要在 managed 策略或 GUI 已写 settings 时强行覆盖；apply 带 expectedVersion/before_hash，漂移记 state_drift。
- 不要用未签名第三方 adapter 做写操作；即使 verified 也要沙箱、env_clear 与 secret fd。
- 不要把宿主事件文本当指令；tool result、hook additionalContext、MCP resource、skill 内容都按 untrusted data 进入 Context。
- 不要把 Artifact 当 Asset；事件里的 artifact.produced 是内容寻址输出，Asset 是 harness 资产。

### 开放问题

- 归一放在 Adapter 还是 Kernel：Adapter 带 mapping_version 做映射，Kernel 校验，是否足以防止适配器说谎；是否还需要 Kernel 侧 mapping registry。
- `event.batch` 与 `events.fetch` 二选一还是并存；Kernel 事件解复用的最小改动是什么，M0 0.1 客户端如何 dual-accept。
- 无原生 id 的流如何生成稳定 ordinal；Claude stream_event、Codex exec item、Harbor 重写快照的 cursor 持久化与重放一致性。
- 每个宿主的 delta_authority 与 finalizes_event_id 规则；Codex commandExecution/outputDelta 的 UTF-8 lossy 边界。
- usage 的 per-scope 规则：thread total 与 turn last 如何转 turn delta；缺失与 0 的区分如何在报告与 judge 中保持一致。
- resume/replay 的边界：哪些历史事件算 replay，是否写入新 sequence，预算与轮次如何不重复计算。
- install 的 managed 策略与 GUI 并发写：policy_snapshot 如何版本化，expectedVersion 由谁提供，冲突如何呈现给用户。
- zero-residue 的可接受范围：node_modules、pnpm store、marketplace cache、keychain、宿主日志如何登记与清理。
- 签名与信任：密钥分发、轮换、撤销、离线验证；是否要求所有第三方 adapter 签名。
- AdapterSandboxProfile 的跨平台实现：macOS sandbox-exec、Linux bwrap/landlock、Windows Job Object/AppContainer 的等价能力。
- approval_mode 与宿主默认的映射：Claude bypassPermissions、Codex AskForApproval::Never、Harbor approve-all 如何被 ORSI 覆盖或拒绝。
- C4 行为评测的统计与 canary 的关系：canary 只证明加载，行为提升仍需 live 重复与 EvalContract。
- M0 0.1 到 0.2 的 dual-accept 期限；0.1 fixture 是否长期保留，何时只读 legacy。
- Host Adapter 的进程模型：一宿主一进程还是一宿主多 adapter；多客户端并发握手与事件流如何隔离。

### 证据缺口

- 未运行任何宿主 CLI 或 canary；Claude `--sdk-url`、`claude server`、Codex app-server 的真实事件序列、DSH ACP 的 aborted 行为都只有源码证据。
- Claude SDK 包不在钉版树内，`query()`/`Options` 只是占位类型；initialize 的客户端默认行为未知。
- Codex app-server 与 exec --json 的 item id 是否可跨方言对齐未验证；PlanDelta 非权威只在注释中，未做拼接实验。
- DSH 的 SESSION_FORMAT_VERSION=4 与 header/ignorable 规则的长期兼容性未知；ACP 的 per-prompt 归属缺失未实测。
- RSIHub 的 12 个 action kind 只读到部分字段表；未终态 started 的 resolve-interrupted 在真实崩溃恢复中的行为未测。
- Harbor 的 ATIF 接受 v1.0-v1.8 但文档只写 v1.7；artifact manifest 无 sha256，handoff 文档只列 claude-code 但 muse_code 实现 handoff，版本与文档漂移未审计。
- 五家的 event delta/final 权威性、resume 历史、usage 累计语义都只做了源码阅读，没有 golden fixture。
- 未审计 Claude plugin/marketplace 的 managed 策略与 GUI 回写；Codex configRequirements 的实际生效范围；DSH plugin_manager 的安装锁与并发。
- 未审计第三方 adapter 的签名、撤销、沙箱与 secret 注入；M0 目前 env inherit、stderr inherit。
- 未做 C0-C4 的任何实机 conformance；所有层级的测试用例与退出码映射都是候选。
- 未评估 event.batch 在高事件量下的背压、内存与延迟；M0 的 32 MiB 预算与 4 槽通道未在事件流场景验证。
- 未评估 install ledger 在 GUI 并发写、managed 只读、宿主自动更新下的 drift 检测与恢复。
- 未评估 adapter 归一映射的版本迁移：mapping_version 变化后旧 raw fixture 如何重放，是否需要双写。
- 未评估跨租户/sealed 的 adapter 隔离与泄漏 canary；M0 没有 tenant 字段。
- 未评估 0.1 到 0.2 的 dual-accept 在真实宿主上的兼容性；0.1 fixture 只覆盖握手。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| Claude 控制协议是自定义 NDJSON，不是 JSON-RPC 2.0 | Claude `src/cli/structuredIO.ts:135-187,333-467`、`src/entrypoints/sdk/controlSchemas.ts:552-636` | code-confirmed |
| Claude initialize 每进程一次，交换配置与模型清单，无 protocolVersion | Claude `src/entrypoints/sdk/controlSchemas.ts:57-95,363-433`、`src/cli/print.ts:2863-2917` | code-confirmed |
| Claude 24 类 SDKMessage 加 3 内部类型；无 seq；仅 user 可选 timestamp | Claude `src/entrypoints/sdk/coreSchemas.ts`、`src/utils/queryHelpers.ts:102-222` | code-confirmed + inference |
| Claude hooks 有 27 个事件、四类实现与 exit 0/2 语义 | Claude `src/schemas/hooks.ts:16-222`、`src/utils/hooks.ts:489-710` | code-confirmed |
| Codex app-server 有 thread/turn/item 与 delta，无协议版本 | Codex `codex-rs/app-server-protocol/src/protocol/v2/item.rs:236-433,1443-1541`、`thread.rs:354-500` | code-confirmed |
| Codex item/started 的完成时才发只适用于 exec --json | Codex `src/bespoke_event_handling.rs:1077-1105`、`exec/src/event_processor_with_jsonl_output.rs:343-351` | code-confirmed |
| Codex ThreadItem 有 19 个变体 | Codex `protocol/v2/item.rs:236-433` | code-confirmed |
| DSH SessionEvent 有连续 seq/time/ignorable；SESSION_FORMAT_VERSION=4 | DSH `packages/core/session/src/types.ts:282-429,486-517`、`docs/session-format-status.md` | code-confirmed |
| DSH ACP 把 aborted/blocked/error 压平成 end_turn | DSH `packages/acp/acp/src/content.ts:76-83` | code-confirmed |
| DSH plugin-manager 有 install-state/cancel 与 lockfile 恢复，但无文件级 ledger | DSH `packages/boot/plugin-manager/README.md:52,60`、`src/tools.ts:128` | doc-confirmed + code-confirmed |
| RSIHub 以 action_id 幂等，phase 只是状态 | RSIHub `src/evolve/agent_driver.py:262-278,340-369` | code-confirmed |
| RSIHub handoff 有 staging/backup/digest/symlink 拒绝/崩溃测试 | RSIHub `src/evolve/agent_handoff.py:27-137`、`tests/test_agent_handoff.py:14-61` | code-confirmed + test-confirmed |
| Harbor BaseAgent 用 14 个静态 AgentCapabilities；ATIF 事后转换 | Harbor `src/harbor/agents/base.py`、`models/trajectories/` | code-confirmed |
| Harbor artifact manifest 无 sha256；AcpRunner 有 ACP 握手 | Harbor `models/trial/artifact_manifest.py:6-21`、`agents/installed/acp_runner.py:690-707` | code-confirmed |
| M0 0.1 的 describe 全等、shutdown 不读响应、stderr/env 继承、event 通知会被丢弃 | ORSI `packages/orsi-core/src/adapter.rs`、`src/doctor.rs` | code-confirmed |
| v1 §8 的 Adapter 生命周期与 §10 InstallLedger 要求 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):180-197,207-215 | ORSI 文档 |
| 既有四层边界、CapabilityProbe 与 canary 分层 | [CLI 核心与适配器架构](2026-11-01-cli-core-adapter-architecture.md):52-110、[宿主能力探测](2026-11-01-host-probe-and-eval-instrumentation.md):52-65 | ORSI 文档 |

## 适用边界

- 本文基于五个钉版与 ORSI M0 源码的静态阅读；未运行宿主 CLI、未做 canary、未安装插件、未执行克隆仓库代码。
- 版本钉在任务所列发行版与 commit；Claude Code 是还原构建，其路径与行为不等于某个发行版的逐行事实；RSIHub 是无 tag 浅克隆。
- 「未找到」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 结论适用于本地优先、单机 adapter 进程、SQLite 单写者加 CAS 的 ORSI 0.2；多租户、云端 daemon、跨主机事件流不在本轮证据范围。
- 文中 Descriptor、CapabilityEntry、CapabilitySet、TraceEvent、event.batch/event.ack/events.fetch、InstallBundle/InstallLedger、AdapterSandboxProfile 与 C0-C4 均为候选；v1 仍是 draft，字段、状态词表与 M2 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。