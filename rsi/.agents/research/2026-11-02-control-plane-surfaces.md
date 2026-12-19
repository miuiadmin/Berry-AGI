# 控制面与产品表面：CLI、Daemon、SDK、MCP、流式事件与审批

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对五个参考实现如何暴露 CLI、daemon、SDK、MCP、流式事件、多客户端、审批与审计，回答 ORSI Control Plane v0 应如何在同一方法表上承载多种表面；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §9 已定义四个 Surface：CLI、Daemon（`orsi serve`，提供长任务、事件流、审批与多客户端）、SDK（TypeScript 薄客户端，同一协议）、MCP（只读工具面，不承担安装、评测门禁与审批）。CLI 契约已定 stdout 单 envelope、流式 JSONL、日志 stderr、退出码 0/1/2/3/4/5/130/143，写操作有 dry-run、幂等键与 before/after 哈希。M0 已实现 CLI 的 `init/version/doctor` 与实验性实体命令，以及事件链、CAS、只读 replay；还没有 daemon、SDK、MCP、统一流式事件与审批。已有[CLI 核心与适配器架构](2026-11-01-cli-core-adapter-architecture.md)定了四层边界与「CLI 主契约、MCP 只读、SDK 同契约」；[Host Adapter Protocol](2026-11-02-host-adapter-protocol.md)定了适配器事件流与 approval.requested/decide。本轮只补控制面自身的四个 wire-level 问题：

- 子问题一：五套参考的 CLI/daemon/SDK 表面、机器输出、退出码与版本握手分别是什么，哪些可借。
- 子问题二：长任务、流式事件、cursor、重连、多客户端与取消如何设计，CLI 与 daemon 如何共用一套方法表。
- 子问题三：审批如何从工具回调升级为 request/decision/grant 三对象，如何处理 principal、超时、quorum、headless 与审计。
- 子问题四：SDK、MCP、可观测性与审计导出的边界在哪里，M0 到 v0 要改什么。

## 方法与来源

- 材料：`参考项目/` 中钉版的 Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5、RSIHub d655429、Harbor 0.25.0；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- Claude Code：读 `src/entrypoints/cli.tsx`、`src/main.tsx`、`src/cli/print.ts`、`src/cli/structuredIO.ts`、`src/cli/remoteIO.ts`、`src/cli/transports/`、`src/server/`、`src/remote/`、`src/entrypoints/sdk/`、`src/entrypoints/mcp.ts`、`src/services/mcp/`、`src/utils/streamJsonStdoutGuard.ts`、`src/utils/gracefulShutdown.ts`、`src/utils/sessionStorage.ts`、`src/services/api/sessionIngress.ts`、`src/utils/telemetry/`。
- Codex：读 `codex-rs/app-server/`、`app-server-protocol/`（client requests、server notifications、thread/turn、approval、config）、`app-server-transport/`（stdio/UDS/WS/off、startup lock、daemon recovery）、`codex-rs/exec/`、`codex-rs/cli/`、`codex-rs/mcp-server/`、`codex-rs/tui/`、`codex-rs/core/src/codex.rs`、`codex-rs/websocket-auth/`。
- DSH：读 `packages/sdk/server`、`client`、`protocol`、`packages/api/session-controller`、`job-controller`、`remote-access`、`gateway`、`workspace-controller`、`packages/acp`、`packages/host`、`packages/client`、`packages/session/session-log-deepseek`、`packages/session/session-telemetry-otel`；文档读 `docs/architecture.md`、`docs/subsystems/approval.md`、`packages/sdk/README.md`、`packages/api/remote-access/README.md`。
- RSIHub：读 `src/evolve/cli.py`、`agent_driver.py`、`agent_queue.py`、`viewer/app.py`、`archive.py`、`tests/`。
- Harbor：读 `src/harbor/cli/main.py` 与命令组、`src/harbor/viewer/server.py`、`src/harbor/auth/`、`src/harbor/hosted/submit.py`、`src/harbor/traces/`、`docs-mintlify/hosted-harbor/submitting-jobs.mdx`。
- ORSI 现状：读 `packages/orsi-core/src/store.rs`、`adapter.rs`、`doctor.rs`、`packages/orsi-cli/src/cli.rs` 与 M0 note，核对事件链、CLI 输出与 Adapter 0.1 行为。
- 编排：四个并行取证 Agent（Claude Code、Codex、DSH、RSIHub + Harbor）→ 四个分析镜头（命令契约、传输多客户端、审批、SDK/MCP/观测）→ 综合 → 红队回读 locator、找过度推断、遗漏与冲突。
- 纪律：只读；未运行宿主 CLI、未安装依赖、未执行克隆仓库脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、doc-confirmed、test-confirmed、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 边界：静态阅读五个钉版与 M0 源码，不做实机 daemon、SSE、审批或跨主机实验；所有协议字段与阈值为候选。

## 结论

### 论点

五套参考没有一个可以整体照搬。Claude Code 表面最全，但协议是历史增长：单入口下 `-p`、`server`、`remote-control`、`mcp serve` 并列，stream-json 是 NDJSON union，退出码只有 0/1 与 143/129，审批没有超时与 principal，`claude server` 默认 `0.0.0.0` 且 token 进 argv，`mcp serve` 暴露全部工具且无鉴权。Codex 的 app-server 最接近本地 daemon：stdio/UDS/WS/off、UDS 0700/0600、startup lock、thread 订阅、60/300 秒 grace、`app-server proxy` 与 `loaded-threads.json` 恢复；但通知没有 seq，审批广播且 first-wins、无 timeout，exec --json 是第二套方言。DSH 的协议最干净：SDK 7 request/4 notification、SessionEvent 连续 seq、opening snapshot、approval asked/decided 闭集；但没有 headless daemon，SDK 没有 per-session cancel，ACP 是最接近自动化控制面的部分但 stdio-only、无 auth、无 replay。RSIHub 与 Harbor 是评测/实验管理系统，不是 Agent 控制面：RSIHub 有 action_id 幂等与单写者 flock；Harbor 的 viewer 是可写控制面且无鉴权，默认 PostHog，拒绝 host env 还退 0。

因此 ORSI v0 的候选是：一套方法表、多种传输；CLI one-shot 进程内调用，流式输出 JSONL；daemon 以 UDS 为主传输，HTTP+SSE/WS 为网络与只读绑定；SDK 同时提供进程内绑定与 wire 客户端；MCP 只读 allowlist。`Event.seq` 是唯一 cursor，在 TraceEvent 上显式暴露为 `event_seq`，适配器原生序号放 `origin.native_seq`；`OrsiEnvelope` 是唯一机器输出；退出码只由错误码命名空间派生；审批是 Kernel 一等对象，request/decision/grant 三分离；审计只从 Event 链导出，产品遥测默认关闭。

### 关键发现

1. **Claude Code 的控制面是单入口加 feature 门控的多形态，不是契约优先。**（代码强制）默认 TUI，`-p` 非交互；首参数 fast-path 在加载主 CLI 前分流 `--version`、`--daemon-worker`、`remote-control`、`daemon`、`ps|logs|attach|kill` 等；`claude server` 有 `--port/--host/--auth-token/--unix/--workspace/--idle-timeout/--max-sessions`，默认绑定 `0.0.0.0`、token 自动生成并进 argv、max-sessions 32、idle 600 秒，单实例靠 lockfile probe。`stream-json` 是唯一逐事件机器流，stdout guard 把非 JSON 行改写到 stderr；退出码实际只有 0/1 与 143/129，`-p` 模式 SIGINT 走 `gracefulShutdown(0)`，没有 2/3/4/5（`src/entrypoints/cli.tsx:33-42,95-180`、`src/main.tsx:3966-4042`、`src/cli/print.ts:971-1034`、`src/utils/streamJsonStdoutGuard.ts:49-91`、`src/utils/gracefulShutdown.ts:256-276`）。

2. **Codex 的 app-server 最接近本地 daemon，但事件与审批语义不足。**（代码强制）app-server 支持 stdio、UnixSocket、WebSocket、Off 四种传输；UDS 目录 0700/套接字 0600，startup lock 在 bind 前获取；关停有 60/300 秒 grace、drain 与第二次信号强制退出；`app-server proxy` 可把 stdio 转发到运行中的控制 socket，managed daemon 用 `loaded-threads.json` 记录 loaded threads 与 interrupted turn，重启后只在 local environment 与 permission profile 匹配时续跑。通知只有 `emittedAtMs`，没有 seq；审批是 server→client request，广播给 thread 的全部订阅连接，第一个响应取走 callback，其余只 warn，不记录 decided_by，且 `rx_approve.await` 无限等待。`exec --json` 是第二套方言，TS SDK 走它、Python SDK 走 app-server，两套 wire（`codex-rs/app-server-transport/src/transport/mod.rs:81-120`、`app-server-transport/src/transport/unix_socket.rs:50-118`、`app-server/src/lib.rs:218-310,976-1054`、`app-server/src/outgoing_message.rs:336-449`、`codex-rs/exec/src/event_processor_with_jsonl_output.rs:343-351`）。

3. **DSH 的协议最干净，但没有 headless daemon，SDK 的控制面不完整。**（代码强制 + 文档声明）SDK 是 7 个请求加 4 个通知的 stdio JSON-RPC；SessionEvent 有连续 seq、time、type、data、ignorable，follow 开局先发 opening snapshot，seq 跳号在 `surface.ts:519` 硬拒绝，session-controller 又用 tail page 修复重连缺口；approval 有 `approval/asked` 与 `approval/decided` 事件对、closed outcome、allowed-once 与 fail-closed，但没有 durable grant、allow-always 或 revocation。SDK 没有 per-session cancel 或 approval，`client.close()` 只关整个 runtime；Web 是 GUI 绑定，用 launch token 换 `SameSite=Strict` cookie 并校验 Host/Origin；ACP 有 session/new/list/resume/close/cancel/request_permission，是最接近自动化控制面的部分，但 stdio-only、无 auth、无 replay（`packages/sdk/protocol/README.md:120-122`、`packages/sdk/client/README.md:52-60`、`packages/api/session-controller/README.md:30-69`、`packages/core/session/src/surface.ts:519`、`docs/subsystems/approval.md:5-88`、`packages/acp/acp/README.md:2,49-80`）。

4. **RSIHub 与 Harbor 不是 Agent 控制面，只能借局部机制。**（代码强制）RSIHub 是 Typer 单 app 加 `evolve view`，stdout 混 `[evolve]` 进度行，退出码 0/1/2/3，`actions.jsonl` 的 seq 是行号，viewer 每次全量 snapshot，`flock` 单写者、第二个客户端立即失败；`action_id` 幂等、terminal/pending 检查、eval receipt 值得借。Harbor 是 Typer 资源组加 viewer，rich 文本为主，局部 `--json`；viewer 的数据路由没有 `Depends/Security`，同时暴露 POST `/api/run`、DELETE `/api/run/{job}`、POST/DELETE jobs、upload/summarize 等写端点，是可写控制面且无鉴权；OAuth 只服务 Hub 身份，默认 PostHog，host env 拒绝甚至 `raise SystemExit(0)`；`traces export`、JobStats 与 hosted Idempotency-Key 思路可借（`RSIHub-d655429/src/evolve/cli.py:206-235`、`src/evolve/viewer/app.py:78-84`、`action_driver.py:262-336`；`harbor-0.25.0/src/harbor/viewer/server.py:1016-1047,1128,1442,1525,1613`、`src/harbor/cli/jobs.py:311-312`、`src/harbor/telemetry.py:35-46`）。

5. **cursor 分裂是五套参考的通病，ORSI 必须把 Kernel 的 Event.seq 定为唯一游标。**（代码强制）Claude 的 SSE 用 `sequence_num`、WebSocket 用 message uuid、REST 历史用 `before_id`，三套没有共享类型；Codex 的通知 envelope 只有 `emittedAtMs`，没有 seq，历史分页是 opaque cursor；DSH 有 SessionEvent seq 但 SDK 没有 replay；RSIHub 把行号当 seq；Harbor 只有 `page/page_size` 轮询。ORSI 的 `Event.seq` 已经是权威，必须在 TraceEvent 上暴露 `event_seq = Event.seq`，`--after-seq`、`next_cursor`、SSE `Last-Event-ID` 都只比较它；适配器原生序号放 `origin.native_seq`，不得混用。

6. **审批没有一家同时具备 request/decision/grant、principal、超时、quorum 与审计。**（代码强制 + 文档声明）Claude 的 `can_use_tool` 没有 timeout、principal 或 action digest，allow 响应还能 `updatedInput` 与 `updatedPermissions`；Codex 的审批广播 first-wins、不记录 decided_by、无限等待；DSH 有 asked/decided 闭集与 fail-closed，但没有 durable grant 与 revocation；RSIHub 是程序化 GateOperator；Harbor 只有 CLI `Y/n` 与 `--yes`。ORSI 必须把 ApprovalRequest 当证据、ApprovalDecision 当意图、ApprovalGrant 当能力，并区分 `eligible_approvers`（任一可决定）与 `required_approvals`/quorum（n-of-m），否则 first-wins 会系统性少批。

7. **版本握手普遍缺失，不能用产品版本推断协议或能力。**（代码强制）Claude 的 initialize 只有 commands/agents/output_style/models/account/pid/fast_mode_state 与 `available_output_styles`，没有 protocolVersion 或 schema version；Codex 的 `InitializeResponse` 只有 userAgent、codexHome、platformFamily、platformOs；DSH 的 `serverInfo.version` 固定 0.0.1 且客户端不校验；RSIHub 与 Harbor 没有 wire 握手。ORSI 必须拆五轴：product_version、protocol_version、envelope_schema_version、event_schema_version、adapter_protocol_version。

8. **退出码语义在各家不一致，必须由错误码命名空间集中派生。**（代码强制）Claude 是 0/1、143/129，`-p` SIGINT=0；Codex 是 0/1、clap 2、转发子进程 128+signal；DSH 是 0/1/130，plugin 原样透传 pnpm 退出码；RSIHub 是 0/1/2/3；Harbor 拒绝 host env 退 0。同一数字在不同产品表示不同含义，脚本无法移植。ORSI 固定 0 成功、1 负结果、2 用法/版本、3 宿主缺失/不信任、4 需审批、5 可重试/result_unknown、130/143 信号，并让 `ok == (exit == 0)` 成为 conformance 断言。

9. **长任务 detach 不能脱离 daemon；这是 CLI 契约与 daemon 契约的交界。**（推断）草案若说「CLI one-shot 不要求 daemon」又说「run 非 TTY 默认 detach」，两者矛盾：CLI 进程退出后 detach 的 run 没有执行者。v0 必须写死：detach 必须有可达 daemon；无 daemon 时要么自动拉起 per-user daemon 并写 `daemon.started`，要么返回 `retryable.daemon_unavailable` 并提示 `orsi serve start`；`--follow` 是唯一 in-process 路径。参考 Codex 的 `app-server proxy` 与 managed-daemon 恢复、Claude server 的 SessionManager 状态与 idle/max-sessions，都是为了让「客户端退出后任务还在」。

10. **可观测性必须区分产品遥测与审计。**（代码强制）Claude 有 transcript、OTel 与遥测；Codex 有 rollout、log DB、OTel 与 analytics；DSH 的 `session-log-deepseek` 默认 `enabled=true`、单请求 8 MiB、at-least-once，shipped profiles 默认挂载；Harbor 默认 PostHog。这些是产品数据外发路径，不是审计。ORSI 的 audit bundle 必须只从 Kernel Event 链生成，产品遥测默认关闭、永不携带 event payload 或审批证据，`doctor` 检查上传开关。

11. **MCP 只读边界不能靠「删几个工具」实现。**（代码强制）Claude 的 `claude mcp serve` 只声明 tools、没有 auth，ListTools 用空权限上下文返回所有 enabled 工具（含 Bash、FileEdit、FileWrite），CallTool 直接 `tool.call`，Bash/FileEdit/FileWrite 的 call 实现忽略传入的 `canUseTool`。ORSI 必须自建 allowlist，只暴露 status/trace/events/assets list/assets show/eval report/doctor/version/trace verify；`orsi_doctor` 只能是 `mcp_safe` 静态 profile，不能 spawn adapter 或 probe 宿主。MCP 规范也要区分：2026-07-28 已取消 initialize 握手，改为每请求携带版本加 `server/discover`；2025-11-25 及更早才是 legacy。

12. **M0 的 CLI 与 v0 契约差距集中在输出与生命周期，不是事件链。**（代码强制）M0 已有 Event.seq、prev_hash/hash、append_guarded、CAS、只读 replay 与 Adapter 0.1 握手；但 CLI 是逐命令 `--json`、`status` 返回 `{id,kind,status}` 或 `{id,found:false}`、`events --json` 返回裸数组、`doctor --json` 返回另一种形状、错误统一退 1；没有 daemon、SDK、MCP、approval、audit export。v0 不需要推翻事件链，需要在其上加 OrsiEnvelope、`exit_for`、cursor 区间查询、run 生命周期与 approval 事件。

### 控制面横评矩阵

| 系统 | 表面与传输 | 机器输出 | 退出码 | 事件 cursor | 审批 wire | 多客户端 |
|---|---|---|---|---|---|---|
| Claude Code | 单入口，`-p`、`server`、`remote-control`、`mcp serve` 并列；stdio/HTTP+WS/SSE | `stream-json` NDJSON union；其余人类文本 | 0/1、143/129；`-p` SIGINT=0 | SSE `sequence_num`、WS uuid、REST `before_id` 三套；stdio 无 | `control_request{can_use_tool}`，allow/deny；无 timeout/principal/digest | 直连单 WS；server fan-out 实现未找到 |
| Codex | clap 子命令加 `app-server`；stdio/UDS/WS/off | `exec --json` 8 种 ThreadEvent；app-server 请求/通知，无 `jsonrpc` 字段 | 0/1；clap 2；子进程 128+signal | 通知只有 `emittedAtMs`；历史 opaque cursor；remote-control 有 seq/ack | server→client request，decision 枚举；无 timeout，广播 first-wins | thread 订阅加多连接；审批广播全部订阅者 |
| DSH | web/headless/sdk/acp；SDK 与 ACP 仅 stdio，Web 为 HTTP POST 加单 WS mux；无 headless daemon | headless NDJSON 投影；SDK 7 request/4 notification；Web `RemoteResult` | 0/1；SIGINT 130；plugin 透传 | SessionEvent seq 加 opening snapshot；SDK 无 cursor/replay | 进程内 waterfall，allowed-once/rejected/cancelled/unavailable；SDK 无 approval | owner peer 共享，每客户端独立队列，无 client 身份 |
| RSIHub | Typer 单 app 加 `evolve view`；无 daemon | 裸文本或裸 JSON；stdout 混进度行 | 0/1/2/3 | `actions.jsonl` 行号当 seq；viewer 全量 snapshot | `GateOperator` 程序化 accept/reject；无审批协议 | `flock` 单写者，第二个客户端失败 |
| Harbor | Typer 资源组加 viewer；无 daemon | rich 文本；局部 `--json` | 0/1/2；拒绝 host env 退 0 | `page/page_size` 轮询；无事件 cursor | CLI `Y/n`、`--yes`、hosted 403；无审批协议 | viewer 可写且无 authn/authz；多客户端只是轮询 |
| ORSI v0 候选 | CLI one-shot/stdio；`serve` UDS 加 HTTP+SSE/WS；SDK 进程内与 wire；MCP 只读 | 一个 `OrsiEnvelope` 加 JSONL；`event_seq` 唯一游标 | 0/1/2/3/4/5/130/143 | `event_seq` 唯一；snapshot 加 `after_seq` 加 `gap` | request/decision/grant，含 timeout、principal、quorum、action_digest/plan_hash | `client_id` 加 scope 订阅加 approver 定向 |

### 候选协议：Control Plane v0

**与既有决策的差异。**（决策变更，需登记）既有 CLI 研究写「Daemon 延后」与「SDK 是同一契约的进程内绑定」；v1 §1 又写「内核只暴露一种协议；CLI、daemon、SDK、MCP 都是同一种协议的客户端」。本轮把 daemon 从「延后」改为「M2 开头必须交付」，因为 Host Adapter 的 approval bridge、长任务 detach 与多客户端审计都需要常驻载体；SDK 改为两种绑定：`@orsi/sdk` 进程内绑定与 `@orsi/remote-client` wire 客户端，二者共享同一方法表与同一 `OrsiEnvelope`。CLI one-shot 仍是进程内绑定，不要求 daemon；`run --follow` 可进程内执行，`run` 默认 detach 则必须有 daemon。这个变更必须同批修订 v1 §1 与 CLI 研究的「进程内绑定」表述，不能静默反转。

**协议分层与三种表面。** Wire 采用严格 JSON-RPC 2.0，一行一帧 UTF-8，显式 `"jsonrpc":"2.0"`，请求 id 用字符串 ULID。CLI one-shot 直接调用同一 `KernelService` 方法表，不经过 wire，stdout 恰好一个 `kind:"result"` envelope；CLI 流式（`run --follow`、`status --watch`、`trace read --follow`）输出 JSONL，每行一个 envelope；日志、进度、诊断一律 stderr。Daemon 本地默认 `unix://$ORSI_HOME/run/orsi.sock` 的 NDJSON JSON-RPC；网络绑定 `POST /v1/rpc` 与 `GET /v1/events?after_seq=N` SSE，可选 WebSocket 双向复用同一帧格式。SDK 是同一方法表的薄客户端，只做 transport、decode、typed error、幂等 helper 与订阅迭代器，不复制状态机。MCP 是独立进程 `orsi serve --mcp` 或 `orsi mcp serve` 的只读 allowlist，不实现写方法，不承载审批。同一协议指同一方法名、参数 schema、返回类型、错误码与 cursor 语义，不是同一段 JSON 文本。

**版本轴与 initialize。** 版本拆五轴：`product_version` 用 SemVer；`protocol_version` 用 major.minor；`envelope_schema_version` 用整数 major；`event_schema_version` 独立整数 major；`adapter_protocol_version` 继续精确 0.1。`version --json` 一次返回五轴、`build_hash` 与 `supported_ranges`，且不打开 home 或数据库。`initialize` 是每个连接的第一帧，交换 `client{name,version,instance_id}`、`protocol{major,minor}`、`capabilities{offer,require,optional}`、`limits{max_frame_bytes,max_inflight,max_subscriptions,event_queue_events,event_queue_bytes}`、`last_seen_seq`；响应返回 `client_id`、`negotiated`、`server{product_version,build_hash,protocol,envelope_schema,event_schema}`、`capabilities{accepted,rejected,unknown,required_missing}`、`effective_limits`、`head_seq`、`read_only`。major 不等返回 `version.protocol_mismatch` 并关闭连接，CLI 退出 2；minor 取双方较小值并 warning；未知 optional 忽略，未知 require 返回 `version.unknown_required_capability`；缺失 require 在首个写操作前 fail-closed。重复 initialize 返回 `protocol.already_initialized`，未 initialize 请求返回 `protocol.not_initialized`；这两个是协议状态错误，不是 `version.*`，不能退 2 误导脚本去修命令行。

**命令 taxonomy。** 冻结 15 个动词优先命令：`init`、`run`、`resume`、`status`、`cancel`、`trace`、`assets`、`eval`、`propose`、`apply`、`rollback`、`adapters`、`doctor`、`serve`、`version`。语法固定 `orsi [global flags] <command> [subcommand] [flags] [args]`；全局 flag 用 clap `global = true`，`--` 之后不再解析。envelope 的 `command` 用稳定点号路径（`run.start`、`run.status`、`trace.read`、`assets.import`），不写 argv 原样。`trace` 是命令组：`trace read RUN_ID`、`trace export`、`trace verify`，避免 `trace RUN_ID` 与 `trace export` 的解析歧义；`events` 作为 `trace read --raw` 的 deprecated 别名保留一个 minor。M0 的 `task/run/step/proposal create|transition` 实体 CRUD 移到隐藏的 `orsi debug entity …`，不承诺兼容。MCP 入口计入 `serve --mcp`，不新增第 16 个顶层命令；如果作者坚持独立 `mcp` 命令，必须在 v1 §9 显式登记。

**副作用分类。** 读：`status`、`trace read`、`assets list|show`、`adapters list`、`version`。probe（执行外部代码但不改持久状态）：`adapters check|describe`、`doctor --profile`，必须显式 `--allow-exec` 或 sandbox profile，MCP 只暴露 static 子集。本地写：`init`、`propose create`、`resume`（以 `(run_id, attempt_id)` 幂等）。长任务：`run`、`resume`、`eval start`，默认 detach 返回 `{run_id,state,cursor}`，`--follow`/`--wait` 才流式等待。控制写：`cancel`，幂等且不要求审批。外部写：`apply`、`rollback`、`assets import|prune`、`adapters install|uninstall`，强制 dry-run、幂等键、before/after 哈希与审批。`serve` 是常驻控制面。

**OrsiEnvelope 与流式 JSONL。** 非流式成功：stdout 恰好一个对象，字段固定 `{schema_version,kind:"result",ok,command,request_id,data,warnings,next_cursor,usage,error}`；成功时 `ok=true`、`error=null`；失败时 `ok=false`、`error` 非空、`data` 可带部分结果或 dry-run 计划；`warnings` 是 `{code,message,details}` 数组，不改变退出码；`usage` 为 `{input_tokens,output_tokens,cached_tokens,cost_usd,wall_ms}` 或 null。流式每行一个 `kind:"event"` envelope，字段 `{schema_version,kind,ok:true,command,request_id,event_seq,event:{event_id,type,occurred_at,actor,payload},next_cursor,warnings}`；`event_seq` 是 Kernel 的 `Event.seq`，不是适配器原生 seq；`next_cursor` 等于 `event_seq`。终帧改为 `kind:"result"` 且 `terminal:true`，其 `ok` 必须等于进程退出码是否为 0。禁止空行、裸日志、非 envelope 行；日志只走 stderr。stdout 纯净要技术强制：Rust CLI crate 加 `#![deny(clippy::print_stdout)]`，只有 `output.rs` 能写 stdout；panic hook 在 json 模式且尚未输出终帧时补发 `internal.panic` envelope 并退出 1；测试覆盖 EPIPE 与写命令提交后才输出终帧。

**错误码与退出码。** 退出码固定：0 成功；1 负结果或运行错误；2 用法或版本不匹配；3 宿主缺失、不可信或能力缺失；4 需审批、拒绝、过期或不可用；5 可重试失败或 `result_unknown`；130 SIGINT；143 SIGTERM。命名空间映射：`negative.*` 与 `protocol.*` 映射 1，`usage.*` 与 `version.*` 映射 2，`host.*` 映射 3，`approval.*` 映射 4，`retryable.*` 与 `internal.*` 映射 5（或为 `internal.*` 新增独立码，但不能与 `negative.*` 同码）。`ok` 严格等于 `exit == 0`。失败 envelope 的 `error` 为 `{code,message,retryable,details}`；`exit_code` 只在 CLI 边界派生进进程状态，不写进 SDK 业务错误对象。初始码表至少含 `usage.invalid_argument`、`usage.missing_idempotency_key`、`usage.missing_value`、`version.protocol_mismatch`、`version.schema_mismatch`、`version.unknown_required_capability`、`protocol.already_initialized`、`protocol.not_initialized`、`host.missing`、`host.untrusted`、`host.capability_missing`、`approval.required`、`approval.denied`、`approval.expired`、`approval.unavailable`、`approval.already_decided`、`approval.stale_turn`、`approval.mismatch`、`retryable.lock_busy`、`retryable.daemon_unavailable`、`retryable.daemon_draining`、`retryable.backpressure`、`retryable.result_unknown`、`negative.doctor_unhealthy`、`negative.eval_failed`、`negative.replay_mismatch`、`negative.idempotency_conflict`、`negative.stale_plan`、`negative.not_found`、`internal.unexpected`、`internal.panic`。

**写操作状态机与 receipt。** 所有写命令走 `validate → plan(dry-run) → approve → apply → verify`。`plan` 返回 `{plan_id,plan_hash,before_hash,after_hash,changes[],requires_approval,approval_id?}`；`--dry-run` 零写入，判定标准是数据库 `event_count/head_hash` 与目标文件树哈希均不变。`apply` 必须带 `--plan <plan_id|plan_hash>`，并校验 `before_hash`；计划或目标漂移返回 `negative.stale_plan`，不覆盖；approval 绑定 `plan_hash`，不是只绑定最终 `action_digest`。`rollback` 引用 `ApplyRecord`（`apply_id`、`proposal_id`、`plan_hash`、`before_hash`、`after_hash`、files、config_patches、status、receipt），v1 §3 需新增该对象或复用 InstallLedger entry，不能引用未定义的 `APPLY_ID`。receipt 状态机：只有 `committed`/`succeeded` 的 receipt 可重放且返回 0；`failed`、`result_unknown`、`approval_pending` 是 attempt，不是终态 receipt，重试应重新执行或进入显式 reconcile；`apply.result_unknown` 必须携带可对账的 before/after 哈希与已写清单，重放不得伪装成成功。幂等键作用域 `(command,target,key)`；同键同 `request_hash` 且原终态为 committed 才返回 `data.receipt.replayed=true` 与 0；同键不同 hash 返回 `negative.idempotency_conflict`。幂等键只强制于有外部副作用的写；`init` 以 home 状态幂等、`propose` 以内容哈希幂等、`resume` 以 `(run_id, attempt_id)` 幂等，不要求审批键。事件入库另用 `(session_id/run_id, prev_seq/prev_hash, event_id)` 的 CAS：冲突时读取服务端 head 并对账，重复投递返回原 event_id；Claude 的 `Last-Uuid` 乐观并发与 409 后采纳 `x-last-uuid` 重试是这一模式的正例，RSIHub 的 action_id 是写命令幂等的正例，两者不要混用。

**Daemon 生命周期与传输。** `orsi serve start|stop|restart|status`。单实例三层：`$ORSI_HOME/run/` 0700、`orsi.sock` 0600、启动锁在 bind 前获取；数据库写 lease 保证同一个 home 只有一个写者。`serve.json` 只记录 `pid/socket/protocol_version/build_hash/started_at`，存活判定用 connect + initialize + health，2 秒超时，不用 pid 文件。启动顺序：state-dir lock → DB open/schema verify → socket bind → 原子写 endpoint/pid → `daemon.ready`；任何一步失败在该步回滚。`serve` 选项：`--listen <url>`（`unix://`、`http://`、`https://`、`ws://`、`wss://`、`stdio://`）、`--auth-token-file`、`--idle-timeout`（默认 600 秒）、`--max-clients`（默认 64）、`--max-sessions`（默认 32）、`--shutdown-grace`（默认 60 秒、上限 300 秒）、`--state-dir`。非 loopback 必须同时 TLS 与 token；`ws://` 只允许 loopback，非 loopback 必须 `wss://` 并配 `--tls-cert/--tls-key`，否则拒绝启动。Origin 不能无条件拒绝：浏览器发起 WebSocket/HTTP 一定带 Origin。默认只接受 loopback 同源与显式 `--allow-origin` 白名单，未知 Origin 拒绝；如果 v0 不承诺浏览器场景，就删除「浏览器」表述，只保留 CLI/SDK/远程脚本，不能一边承诺浏览器一边拒绝所有 Origin。关停：第一次 SIGINT/SIGTERM 进入 drain，停止接收新 run，广播 `daemon.draining`，等待在途 step 到 grace；第二次信号强制退出；SIGHUP 只 graceful。所有子进程放独立进程组，先终止子进程组并 reap；Windows 用 Job object 或等价机制。

**Attach 与恢复。** 增加 `orsi serve proxy`（或 CLI 自动 attach）把 stdio 转发到运行中的 UDS，避免每次 CLI 调用都新建 daemon。daemon 关停时写 `loaded-runs.json`：run/attempt、最后事件 seq、checkpoint、environment/permission profile digest；重启后恢复 run 状态，只在 local environment 与 permission profile 匹配时续跑，否则标 `interrupted` 并等待人工。参考 Codex 的 `app-server proxy` 与 `loaded-threads.json`/interrupted turn continuation；没有这两项，「客户端退出后任务还在」就没有契约。

**多客户端、cursor、replay、背压与取消。** `initialize` 分配不可伪造的 `client_id`；`subscribe {client_id,scope:{all|task|run|step},after_seq,types[]}` 只收该范围事件；`client.connected|disconnected|subscribed|unsubscribed|lagged` 写审计事件。唯一 cursor 是 `Event.seq`，在流式帧上叫 `event_seq`；`subscribe` 先在一个读事务里取 `head_seq`、`head_hash` 与 `after_seq..head_seq` 的事件页，发 `snapshot`，再注册实时队列，从 `head_seq+1` 发送；快照与注册之间的新事件按 seq 去重；`after_seq` 过旧返回 `cursor_expired`，跳号返回 `cursor_gap`，客户端用 `trace read --after-seq` 反查，绝不静默截断或补造事件。durable 的 `Event`/`TraceEvent` 从 SQLite 按 seq 重放；`stream_delta` 带 `attempt_id/revision/index`，只由 snapshot 重置；`approval.requested`/`decided` 持久化并在新客户端订阅时重投；`status` 若 best-effort 必须带 `head_seq` 水位。背压每连接独立有界队列（建议 1024 事件或 4 MiB，按 task/run 分桶），溢出发 `stream_lagged {last_seq,head_seq}` 并断开或要求重新 subscribe；内核只做 append + try_send，慢客户端不能阻塞 append。取消 `cancel {run_id|step_id,reason,idempotency_key}` 写 `cancel/requested`，协作式取消模型与工具，工具进程组 kill；重复 key 返回同一 receipt；已终态返回 `ok=true,data.cancelled=false`；断线默认不取消，`--stop-on-disconnect` 显式开启并写审计事件；SIGINT 130/SIGTERM 143 只表示 CLI 自身被信号打断，不表示 run 已取消。

**审批 request/decision/grant。** ApprovalRequest 是证据，ApprovalDecision 是意图，ApprovalGrant 是能力。请求字段：`{schema_version,approval_id:"apr_<ULID>",action_digest,plan_hash,action:{action_kind,tool:{id,version},args_ref,args_sha256,resolved_paths[],network:{host,port,method},effect_class,risk_class,isolation_profile_digest,policy_version},scope:{task_id,run_id,step_id,attempt_id},requested_by:{kind,id},eligible_approvers:[{role|principal}],required_approvals:{n,of},created_at,expires_at,available_decisions[],display:{canonicalization,digest_alg,summary_sha256},nonce,audit:{correlation_id,causation_id,request_event_id,request_seq}}`。`eligible_approvers` 表示任一可决定；`required_approvals` 表示 n-of-m quorum，必须全到；first-wins 只适用于 eligible 集合，quorum 未满足时到期按 `approval.expired` fail-closed。`action_digest` 用 ORSI-CANON-1，覆盖最终执行输入、绝对路径、network、effect_class、isolation_profile_digest、policy_version；大参数放 CAS，事件只存 `args_ref` 与 `args_sha256`。决策必须回传 `displayed_action_digest`；`display_hash` 改为对 canonical display descriptor（字段、摘要、renderer version、locale）做 hash，headless 下允许为 null 并由 `source` 说明，不强求渲染文本 hash。决策字段：`{approval_id,action_digest,decision:"allow_once"|"allow_session"|"allow_policy"|"deny"|"cancel"|"expire"|"unavailable",principal:{kind,id,auth_method,delegated_by?},grant_scope:{kind,rule_digest,uses,expires_at},decided_at,decided_by,decision_seq,expires_at,source,reason,grant:{grant_id,decision_digest,not_before,expires_at,max_uses,used,policy_version,isolation_profile_digest,signature,signer_key_id},audit:{decision_event_id,decision_seq,decision_hash,client_id,idempotency_key,displayed_action_digest}}`。`expire`/`unavailable` 只能由 Kernel 生成；客户端只能发 allow_*、deny、cancel。`allow_once` 只放行本次；`allow_session` 只覆盖带 `rule_digest` 的规范化规则，并带 `max_uses`、`expires_at`、`policy_version`；`allow_policy` 不得藏在工具审批响应里。Grant 只能由 Kernel 铸造与消费；Adapter 只能请求和回传与 digest 绑定的 decision，不能 mint 或扩大 scope，但可以在 grant 下执行并回传 evidence；Kernel 记录 `approval.grant_consumed`。Adapter Protocol 0.2 的 approval bridge：Adapter `approval.requested` → Kernel ApprovalRequest（带 native origin 元数据）；Kernel `approval.decide` 回传 decision + grant 引用；Adapter 执行后回传 evidence；宿主原生 allow 只记 `host_native` evidence，双闸任一 deny 即 deny。

**审批超时、principal 与 headless。** 请求 `expires_at`、决策 `expires_at`、grant `expires_at` 分开；pending 到期写 `approval.expired` 并 fail-closed；grant 到期未消费写 `approval.grant_expired`；绝不因超时自动 allow。人类审批默认 300 秒，L3 可更短，策略可配，但不能 0。`principal.kind = human|ci|service|delegated`；`auth_method = local_trust_root|oidc|mtls|token_file`；delegated 带 `delegated_by` 与 `delegation_grant_id`，链深不超过 2；模型、Agent、Adapter 永远不能作 principal。Kernel 自己推导 `source`，不信任 Adapter 自报的 decisionClassification。多客户端 `approval.decide` 带 `approval_id + idempotency_key + client_id`；`decision_id` 由 `sha256(approval_id || decision || grant_scope || principal.id || nonce)` 派生；第一个合法 decision 生效并广播 `approval.resolved`，其他返回 `approval.already_decided`（含原决定与决策者）并写 `approval.decision_rejected`；可选 `approval.claim` 30 秒 lease，claim 客户端断线则 lease 过期回 pending，是否 deny 由 policy 的 `on_client_loss` 决定，不能静默 allow。请求带 `attempt_id` 与 `kernel_epoch`，不匹配返回 `approval.stale_turn`；attempt 中断或 Adapter 崩溃写 `approval.cancelled`。headless `--approval-policy ask|never|preauthorized`；`ask` 没有 answerer 返回 `approval.unavailable` 并退 4；`never` 确定性拒绝；`preauthorized` 只接受短 TTL、单次、绑定 `action_digest` 与 scope 的签名 grant，CI principal 用 OIDC subject。无人值守只产 draft，L3 与不可逆写永远需要人类。

**审批 token 与审计。** ApprovalGrant 用 Ed25519 签名字段 `{grant_id,approval_id,action_digest,plan_hash,scope,principal,not_before,expires_at,max_uses,policy_version,isolation_profile_digest,nonce,signature,signer_key_id}`。CLI 只接受 `--approval-token-fd <n>` 或 `--approval-token-file <path>`（0600、owner 校验、拒绝 symlink、读后 unlink），绝不 `--approval-token <value>`，绝不 env、URL、日志或事件。审批事件族 `approval.requested|decided|expired|cancelled|revoked|grant_consumed|decision_rejected|mismatch` 全部带 `seq/prev_hash/hash/approval_id/action_digest/principal/source/expires_at/grant_id/policy_version`；decision append 与 grant 签发在同一事务，未记录不得返回。
**SDK 边界。** `@orsi/protocol` 由 Rust 类型生成 JSON Schema 与 TS 类型；`@orsi/sdk` 提供进程内绑定，`@orsi/remote-client` 提供 `connect(transport) → initialize → request(method,params,{idempotencyKey,signal}) → subscribe({scope,afterSeq,types}) → approvals.decide → close`。一元调用返回 `OrsiEnvelope`，流式返回 `AsyncIterable<OrsiEnvelope>`；错误类 `OrsiError {code,message,retryable,details,request_id}`。SDK 不做私有执行模式、不默认接受审批、不内部重试或 cursor 逻辑、不复制 schema。连接选择：长任务连 daemon（UDS 或 HTTP）；嵌入式可连 stdio，但 stdio 只服务单客户端，并在 `limits.single_client=true` 声明。SDK 校验 protocol major，失败抛 `version.protocol_mismatch`。

**MCP 只读面。** 工具 allowlist：`orsi_status`、`orsi_trace`、`orsi_events`、`orsi_assets_list`、`orsi_assets_show`、`orsi_eval_report`、`orsi_doctor`、`orsi_version`、`orsi_trace_verify`；资源 `orsi://runs/{id}`、`orsi://traces/{id}`、`orsi://artifacts/{sha256}`。不暴露 `run`、`apply`、`rollback`、`install`、`approve`、`config.set`，不实现 prompts 或只提供静态无动作文档。`orsi_doctor` 只允许 `mcp_safe` 静态 profile，不能 spawn adapter 或 probe 宿主；`adapters check` 与 `doctor --profile` 属于 probe，不进 MCP。事件类工具用 `after_seq`；资产/评测类用 opaque pagination cursor，不能用一个 `cursor` 同时表达两种语义。MCP 规范按 2026-07-28 的 per-request `protocolVersion` 加 `server/discover`；若要兼容 2025-11-25 及更早，显式走 legacy initialize。stdio 继承 OS 用户；HTTP MCP 用 reader token，不设 cookie，不允许写。每次调用写 `mcp.call` 事件，记录 client、tool、args_digest、result_code 与 latency；响应有大小与速率上限。

**可观测性与审计导出。** 唯一事实源是 Kernel Event。TraceEvent 是 Adapter 归一后的入库形态，落库为 Event；`orsi trace read` 默认返回 TraceEvent，`--raw` 返回 Event；TraceEvent 字段沿用 Host Adapter 研究，但必须增加 `event_seq = Event.seq`，并把原生 seq 放 `origin.native_seq`。审计导出 `orsi trace export --from-seq A --to-seq B --out DIR [--include events,approvals,assets] [--redact POLICY] [--sign KEY]`，输出 `events.jsonl`、`approvals.jsonl`、`assets.jsonl`、`policy.json`、`manifest.json` 与 `signature.json`；manifest 含 `schema_version/orsi_version/exported_at/first_seq/last_seq/event_count/source_head_hash/bundle_head_hash/export_hash/filters/redactions`。无脱敏导出保留原始 hash，可直接对原始链验证；`--redact` 生成新的脱敏链与新的签名，manifest 记录原始 `source_head_hash`、脱敏规则版本与 redaction manifest，明确它只证明脱敏链与签名，不证明原始 payload；`trace verify` 对两种模式分别校验。`forget` 必须做成 tombstone：保留 `payload_sha256`/盐化 commitment，并把 hash 域改为对 commitment 计算，或把 forgotten 区间标 `redacted` 并让 verify 只校验 commitment 与 prev/hash 链；M0 的 hash 覆盖 payload，不能承诺「删 payload 后还能重算全链」而不同时改 hash 域。

**日志、指标与 trace。** 日志只进 stderr，结构化字段至少 `level/event/code/request_id/client_id`；OTel 以 task 为根，span 层级 `task → run → step → model.call|tool.call|approval.wait|artifact.write`，属性用 `orsi.*` 与 `gen_ai.*`；metrics 只从事件投影，标签限 `tenant/project/agent/model/tool/status`，`task_id/run_id` 只做 exemplar；OTLP 默认关闭，显式开启。产品遥测默认关闭、永不携带 event payload 或审批证据，`doctor` 检查上传开关；审计只从 Kernel Event 生成，绝不走产品遥测通道。参考 DSH 的 `session-log-deepseek` 默认 `enabled=true`、单请求 8 MiB、at-least-once，shipped profiles 默认挂载；Harbor 默认 PostHog；这两条都是反例，不是 ORSI 默认。

**与 M0 的差距与迁移。** 保持：事件信封与 hash 域、`append_guarded` 单事务、CAS、只读快照、Adapter 0.1 握手与 conformance、`init/version/doctor` 的命令名。修改：逐命令 `--json` 改全局 `--output`；所有 JSON 输出改 `OrsiEnvelope`；`main` 的 `Err → 1` 改 `exit_for(code)`；`version` 的两行文本改五轴 JSON（命令名保留，输出与行为变更）；`status` 的 `found:false` 包成 `negative.not_found`；`events --limit` 改 `trace read --after-seq/--limit/--follow`；`replay verify` 的验证逻辑保留，命令改 `trace verify` 并输出 envelope；`adapter list` 改 `adapters list`。新增：`OrsiEnvelope`、Emitter、`exit_for`、JSON Schema、`EventStore` 的 seq 区间查询、run/resume/status/cancel 持久生命周期、approval 事件与 `approval.decide`、daemon、SDK、MCP、audit export。移出：`task/run/step/proposal` 实体 CRUD 到隐藏的 `orsi debug entity …`，保留一个 minor，不作为稳定契约。迁移顺序：envelope/exit map → 只读命令（doctor、status、trace、adapters、version）→ 写命令 dry-run/幂等/hash → run 生命周期 → serve → SDK → MCP；每一步同批加 golden envelope 快照与 conformance。

### v1 修订候选

- §1 明确「一套方法表、多种传输」：CLI one-shot 进程内、daemon wire、SDK 进程内与 wire 双绑定、MCP 只读投影；同批修订 CLI 研究的「Daemon 延后」与「SDK 进程内绑定」。
- §9 展开为十项：协议版本、envelope、命令 taxonomy、流式 JSONL、退出码映射、daemon 传输、cursor/重放、approval、MCP allowlist、audit export；`trace` 改为命令组；`serve --mcp` 计入 `serve`；probe 单独分类。
- §11 增加 `action_digest`、`plan_hash`、`principal`、`expires_at`、`delegated_by`、`ApprovalGrant`、审批事件族、headless `ask|never|preauthorized`、token 只走 stdin/fd/0600 文件、多客户端 quorum 与 decided_by、超时 fail-closed；Adapter 只能请求/回传 decision，不能 mint/扩大 grant。
- §12/§13：`Event.seq` 是唯一 cursor，`trace export` 产 audit bundle；daemon 改为「UDS 主传输，HTTP+SSE 为网络/只读绑定，WS 可选」；OTel 日志/指标只从事件投影。
- §14：M1 至少包含 envelope + `exit_for` + `event_seq` cursor + approval 事件；M2 增加 approval bridge、`apply/rollback` 的 dry-run/幂等/before_hash 漂移、同一场景在 in-process/stdio/UDS 产生同一事件序列、`trace export` 跨机 `trace verify`；M4 增加跨宿主 install/eval、approval principal/action_digest 不混用、audit bundle 跨宿主校验、Windows 对端身份/信号/退出码/socket conformance。
- §3 新增 `ApplyRecord`（或复用 InstallLedger entry），`rollback` 引用 `apply_id` 并校验 plan_hash/before_hash/files/config_patches；GLOSSARY 把 Artifact（资产）改名为 Asset，新增 Artifact（内容寻址产物）。

### 避免

- 不要把产品版本当协议版本，也不要把版本号当能力；五轴必须分开。
- 不要把适配器原生 seq 当 Kernel cursor；TraceEvent 必须暴露 `event_seq = Event.seq`，原生序号放 `origin.native_seq`。
- 不要在 `trace` 上同时做叶子命令和子命令组；`trace read/export/verify` 必须显式。
- 不要让 `apply` 只有 `PROPOSAL_ID` 而没有 `plan_id/plan_hash`；审批必须绑定人看到的那份 plan。
- 不要把 `result_unknown` 或 `approval_pending` 当 committed receipt 重放为 0；只有 committed/succeeded 可幂等重放。
- 不要让 `run` 在无 daemon 时默认 detach；detach 必须有可达 daemon，否则 `retryable.daemon_unavailable`。
- 不要在 `forget` 删除 payload 后仍承诺重算完整 hash 链；必须用 commitment/tombstone 或标 redacted 区间。
- 不要在脱敏导出后仍声称 head 等于原链 head；区分 `source_head_hash` 与 `bundle_head_hash`。
- 不要把 `eligible_approvers` 与 `required_approvals` 混成一个 `approvers` 数组；first-wins 只适用于任一可决定，quorum 必须全到。
- 不要让 Agent、Adapter 或模型作审批 principal；principal 只能是 human/ci/service/delegated。
- 不要把宿主 turn/session scope 写进 Kernel 对象；放 `origin.native_*`，Kernel 只用 task/run/step/attempt。
- 不要让 `internal.*` 与 `negative.*` 同退 1；内部错误应可重试或用独立码。
- 不要让 `protocol.already_initialized`/`protocol.not_initialized` 走 `version.*` 退 2；它们是协议状态错误。
- 不要把 `adapters check`/`doctor --profile` 归为纯读；它们是 probe，会执行外部代码。
- 不要把 `orsi_doctor` 放进 MCP 的 `mcp_safe` 之外；MCP 不允许 spawn adapter 或 probe 宿主。
- 不要把 MCP 2026-07-28 的 per-request 版本模型与 legacy initialize 混写；明确目标版本与降级。
- 不要用 `cursor` 同时表达资产分页与事件 after_seq；两个字段分开命名。
- 不要让非 loopback 的 `ws://` 启动；必须 `wss://` + TLS + token。
- 不要把产品遥测当审计；audit 只从 Kernel Event 生成，遥测默认关闭。
- 不要让 Claude `bypassPermissions`、Codex `AskForApproval::Never`、Harbor approve-all 成为 ORSI 默认。

### 开放问题

- daemon 是否在 M1 还是 M2 开头交付；如果 M2，Host Adapter 的 approval bridge 在 M1 如何临时承载。
- SDK 的双绑定是否长期保留，还是最终只保留 wire；进程内绑定如何保证与 daemon 方法表不漂移。
- `trace read` 默认返回 TraceEvent 还是 Event；`event_seq` 与 `origin.native_seq` 在 UI 上如何呈现。
- 事件入库的幂等 CAS 具体键：`(session_id/run_id, prev_seq/prev_hash, event_id)` 还是 EventStore 的 `append_guarded` 扩展；Claude Last-Uuid/409 模式如何映射。
- 审批 quorum 的默认值与风险分级；L2/L3 是否强制多审批人；first-wins 与 claim lease 的交互。
- headless/CI 的 `preauthorized` grant 由谁签发、TTL 多长、OIDC subject 如何绑定；无人值守的 draft 边界。
- daemon 恢复的 profile 匹配粒度：environment、permission profile、model route 还是全部；不匹配时 interrupted 的人工恢复路径。
- 慢消费者与 cursor 恢复的组合：`stream_lagged` 后自动 snapshot 还是要求显式 subscribe；`cursor_expired` 的保留窗口。
- audit bundle 的签名密钥来源、轮换、离线校验与信任根；`--sign KEY` 是否改为 `--sign-key-file`。
- MCP 2026-07-28 与 2025-11-25 的兼容策略；是否只支持新规范，legacy 只读降级。
- Harbor viewer 式可写控制面是否需要在 ORSI 中出现；如果出现，如何鉴权与审计。
- DSH ACP 是否作为 ORSI 的一个 transport 参考；其 stdio-only、无 auth、无 replay 是否可接受。
- Windows 的 UDS/Job object/退出码/信号语义；daemon 单实例锁与 socket 权限如何等价。
- 产品遥测与 OTel 的默认值；`doctor` 如何检测上传开关而不泄露 payload。

### 证据缺口

- 未运行任何宿主 CLI、daemon 或 canary；Claude `claude server` 的 HTTP/WS 端点、SessionManager 状态与 fan-out、Codex app-server 的真实事件序列、DSH Web/ACP 的运行时行为都只有源码或文档证据。
- Claude 是还原构建，server/daemon/SDK 运行时部分被 feature 裁剪或为桩；`claude server` 的 `startServer`/`SessionManager` 实现不在钉版树内。
- Codex app-server 的 175 request/86 notification 只做了 schema 计数，未逐项审计；`app-server proxy` 与 `loaded-threads.json` 的恢复边界未实测。
- DSH SDK 的 7 request/4 notification 与 ACP 的 session/request_permission 未做真实交互；`session-controller` 的 tail page 与 `surface.ts` 硬拒绝的组合未实测。
- RSIHub 与 Harbor 的 viewer 写端点只读代码，未做鉴权与 CSRF 实测；Harbor 的 OAuth 只覆盖 Hub 身份，不是 viewer 鉴权。
- 未评估 SSE/WS 在高事件量下的背压、断线重连、Last-Event-ID 与 snapshot 竞态；所有阈值是候选。
- 未评估 daemon 在 kill -9、磁盘满、SQLite 锁争用、权限漂移下的恢复；`loaded-runs.json` 只是候选。
- 未评估 approval grant 的签名、密钥轮换、撤销、离线校验与跨主机时钟偏差。
- 未评估 audit bundle 在脱敏、压缩、签名、跨机校验下的格式与性能。
- 未评估 MCP 2026-07-28 与 2025-11-25 的客户端兼容性；也没有 ORSI MCP 实现。
- 未评估 product telemetry 的默认关闭对诊断与支持的影响；DSH/Harbor 的默认开启是反例，不是基准。
- 未评估 Windows 的 UDS、Job object、退出码与信号映射；M0 也没有 daemon。
- 未评估 `run` 生命周期与现有 Task/Run/Attempt/Step 状态机的映射；M0 只有实体 CRUD。
- 未评估 `trace export` 在事件量大时的分片、压缩与签名；M0 只有内存内 replay。
- 未评估多客户端审批的 quorum、claim lease、断线与超时组合；参考实现都没有完整实现。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| Claude 单入口多形态，stream-json NDJSON，stdout guard，退出码 0/1/143/129 | Claude `src/entrypoints/cli.tsx:33-42,95-180`、`src/cli/structuredIO.ts:465-467`、`src/utils/streamJsonStdoutGuard.ts:49-91`、`src/utils/gracefulShutdown.ts:256-276` | code-confirmed |
| Claude server 默认 0.0.0.0、token 进 argv、max-sessions 32、idle 600s | Claude `src/main.tsx:3966-4042` | code-confirmed |
| Claude stream-json union 与 result envelope | Claude `src/entrypoints/sdk/coreSchemas.ts:1407-1455,1854-1881`、`src/cli/print.ts:917-957` | code-confirmed |
| Claude mcp serve 暴露全部工具、无 auth、CallTool 绕过权限回调 | Claude `src/entrypoints/mcp.ts:47-188`、`src/tools/BashTool/BashTool.tsx:624` | code-confirmed |
| Codex app-server 四种传输、UDS 权限、startup lock、60/300 grace | Codex `codex-rs/app-server-transport/src/transport/mod.rs:81-120`、`unix_socket.rs:50-118`、`app-server/src/lib.rs:218-310` | code-confirmed |
| Codex app-server proxy 与 loaded-threads 恢复 | Codex `codex-rs/cli/src/main.rs:626-702`、`app-server-transport/src/daemon_recovery.rs:12-35`、`app-server/src/lib.rs:976-1054` | code-confirmed |
| Codex 审批广播 first-wins、无 timeout、不记 decided_by | Codex `app-server/src/outgoing_message.rs:336-449`、`core/src/session/mod.rs:3006,3048` | code-confirmed |
| DSH SDK 7 request/4 notification、SessionEvent seq、opening snapshot | DSH `packages/sdk/protocol/README.md:32-50,120-122`、`packages/api/session-controller/README.md:30-69`、`packages/core/session/src/types.ts:494-517` | doc-confirmed + code-confirmed |
| DSH approval asked/decided、fail-closed，无 durable grant | DSH `docs/subsystems/approval.md:5-88`、`packages/interaction/user-approval/README.md:150-155` | doc-confirmed |
| DSH 无 headless daemon；Web 用 launch token→cookie + Host/Origin | DSH `packages/client/connection/README.md:41-51`、`packages/acp/acp/README.md:2,49-80` | doc-confirmed |
| RSIHub action_id 幂等与 flock 单写者 | RSIHub `src/evolve/agent_driver.py:262-336`、`src/evolve/viewer/app.py:78-84` | code-confirmed |
| Harbor viewer 可写且无 authn/authz；默认 PostHog | Harbor `src/harbor/viewer/server.py:1016-1047,1128,1442,1525,1613`、`src/harbor/telemetry.py:35-46` | code-confirmed |
| M0 的逐命令 JSON、裸数组、统一退 1、无 daemon/SDK/MCP/approval | ORSI `packages/orsi-cli/src/cli.rs:316-341,438-474`、M0 note | code-confirmed |
| v1 §9 四个 Surface 与 CLI 契约 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):199-206 | ORSI 文档 |
| 既有 CLI 四层边界与「Daemon 延后」 | [CLI 核心与适配器架构](2026-11-01-cli-core-adapter-architecture.md):34,52-110,131 | ORSI 文档 |
| Adapter 0.2 的 event.batch/approval.requested/decide | [Host Adapter Protocol](2026-11-02-host-adapter-protocol.md):113-115 | ORSI 文档 |

## 适用边界

- 本文基于五个钉版与 ORSI M0 源码的静态阅读；未运行宿主 CLI/daemon、未做 SSE/WS/审批实机、未做 Windows 验证。
- 版本钉在任务所列发行版与 commit；Claude Code 是还原构建，server/daemon/SDK 运行时部分可能被 feature 裁剪或为桩；RSIHub 是无 tag 浅克隆。
- 「未找到」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 结论适用于本地优先、单机 daemon、SQLite 单写者加 CAS 的 ORSI v0；多租户、云端同步、跨主机 daemon 不在本轮证据范围。
- 文中 Control Plane v0、OrsiEnvelope、ApprovalRequest/Decision/Grant、ApplyRecord、`event_seq`、`trace export/verify`、daemon UDS/HTTP+SSE/WS 均为候选；v1 仍是 draft，字段、状态词表与 M2/M4 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。