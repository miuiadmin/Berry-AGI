# MCP 与工具生态：协议断代、传输、授权、注入面、分发与网关

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：只读核对 MCP 官方规范、Claude/Codex/DSH 实现与 registry/网关生态，回答 ORSI 如何支持 2026-07-28 与 2025-11-25 dual-era、如何做 server trust/OAuth/token audience、如何把 tools/resources/prompts 映射到 ToolDescriptor 与 ContentOrigin、如何分发与聚合；本文是候选 profile，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §5.5 定义 Tool Runtime：工具在隔离进程运行，有 capability 声明、输入输出 schema、副作用等级、超时、网络策略与产物收集；§8 的 Adapter 是独立进程，JSON-RPC 2.0 over stdio；§9 的 MCP 只读工具面，不承担安装、评测门禁与审批；§11 要求外部内容不可信、模型不能凭文本获得权限。已有研究覆盖工具运行时安全、Host Adapter、控制面、分发供应链、存储与全局安全治理；本轮只补四个问题：

- 子问题一：MCP 2026-07-28 与 2025-11-25 的版本、传输、会话、能力与错误如何断代，dual-era client 如何探测与回退。
- 子问题二：server 身份、OAuth 2.1、resource indicators、token audience、issuer、PKCE、stdio 凭据与 allowlist 如何做，token passthrough 与 confused deputy 如何防。
- 子问题三：tools/resources/prompts/sampling/elicitation/MRTR 的信任边界是什么，如何映射到 ToolDescriptor、ContentOrigin/taint、审批与只读面。
- 子问题四：server 分发、registry、pin、签名、离线镜像、sandbox、生命周期、网关聚合与 conformance 如何设计。

## 方法与来源

- 材料：MCP 官方规范 2025-11-25 与 2026-07-28（lifecycle、transports、authorization、tools、resources、prompts、sampling、elicitation、MRTR、security best practices、local server security、registry about/versioning/package-types/remote-servers/aggregators）；Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5 的 MCP 实现；ORSI M0 源码与既有研究。访问日期均为 2026-11-03。
- Claude：读 `src/services/mcp/*`（client、auth、oauthPort、transport、SdkControlTransport、channelPermissions、elicitationHandler、officialRegistry、config）、`src/entrypoints/mcp.ts`、`src/tools/MCPTool`、`src/tools/ReadMcpResourceTool`、`src/utils/permissions/`、`src/utils/settings/`。
- Codex：读 `codex-rs/rmcp-client/*`（protocol_mode、stdio_server_launcher、oauth、http_client_redirect、trace_context）、`codex-rs/codex-mcp`、`codex-rs/mcp-server`、`codex-rs/config/src/mcp_*`、`core/src/mcp_tool_call.rs`。
- DSH：读 `packages/mcp/mcp-client`（connection、tool-definition、protocol、egress tests）、`packages/mcp/mcp-resources`、`packages/mcp/README.md`、`packages/subprocess`、`packages/sandbox`、`packages/interaction/user-approval`。
- ORSI 现状：读 `packages/orsi-core/src/adapter.rs`、`types.rs`、`command.rs`、`packages/orsi-cli/src/cli.rs`、M0 note；核对 M0 是否有 MCP、ToolDescriptor、ContentOrigin。
- 编排：五个并行取证 Agent（MCP 规范、Claude、Codex、DSH、生态与 registry）→ 四个分析镜头（协议传输、信任授权、注入面、分发网关）→ 综合 → 红队回读 locator/规范、找过度推断、遗漏攻击面与冲突。
- 纪律：只读；未运行 MCP server/client、未做攻击实验；外部规范只引官方页面；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、doc-confirmed、doc-external、test-confirmed、paper、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 边界：静态阅读与规范核对，不做注入、token 滥用、confused deputy、sandbox 逃逸或 registry 投毒实验；所有字段与阈值是候选。

## 结论

### 论点

MCP 在 2026-07-28 做了破坏性修订：删除 initialize 与协议级 session，改为每请求 `_meta` 携带 protocolVersion/clientCapabilities，新增 server/discover，server→client 请求改为 MRTR，删除 GET SSE、Mcp-Session-Id 与 Last-Event-ID 重放；2025-11-25 及更早是 legacy。现代 client 对 legacy server 会失败，server 甚至可能按旧语义处理 era-ambiguous 方法，因此 ORSI 必须是 dual-era client：stdio 先 server/discover，HTTP 先发现代请求看 400 body，按证据选择并缓存 era，不能从 serverInfo、URL 或包名猜版本。

MCP 只提供 wire 形状与自报元数据，不提供 effect、reversibility、idempotency、approval、isolation 或 trust 事实。tools/resources/prompts 的内容全部由 server 编写；sampling 与 elicitation 的请求也由 server 编写；annotations 明确是不可信提示。stdio 不是沙箱：本地 server 与 client 同用户、继承环境、可读文件、可出网，所有已配置 server 共享模型上下文。registry 只是 preview 索引，只证明 namespace 与发布者账号，不托管代码、不保证 uptime、不做安全扫描。因此 ORSI 必须自建 server 身份、OAuth audience/issuer 绑定、catalog digest、stdio sandbox、撤销与逐调用审计；MCP 工具作为 Tool Runtime 的一类 provider 接入，不新增第二套工具协议、策略引擎或日志；分发映射到既有 Bundle/InstallBundle/InstallLedger，撤销扩展既有 RevocationRecord，离线镜像复用 Storage CAS，不新建 InstallPlan/MCPMirrorSnapshot。

### 关键发现

1. **2026-07-28 是破坏性断代，dual-era 是默认。**（官方文档）2026 删除 initialize/initialized 与协议级 session，改为每请求 `_meta` 声明 protocolVersion/clientCapabilities；新增 server MUST 实现的 server/discover；删除 GET SSE、Mcp-Session-Id、Last-Event-ID 重放；resources/subscribe 改为 subscriptions/listen；server→client 请求改为 MRTR；tasks 移出核心成为扩展；Roots、Sampling、Logging、HTTP+SSE、DCR 进入 deprecated。2025-11-25 仍是 initialize 握手与可选 session。现代 client 对 legacy server 会失败，server 可能沉默或按旧语义处理 era-ambiguous 方法；ORSI 必须 `era = modern|legacy|dual`，不能只存一个 negotiated version（`https://modelcontextprotocol.io/specification/2026-07-28/changelog.md`、`.../2025-11-25/changelog.md`、`.../versioning`，2026-11-03）。

2. **2025 与 2026 的协商与错误语义不同。**（官方文档）2025 client 发最新支持版本，server 回同版本或自己最新版本，client 不支持则 SHOULD disconnect；HTTP 后续请求带 `MCP-Protocol-Version`。2026 无握手，每请求 `_meta` 缺字段回 -32602 且 HTTP 400；server 不支持版本回 -32022 与 supported 列表；HTTP 头与 body 不一致回 400 加 HeaderMismatch(-32020)；server/discover 返回 supportedVersions/capabilities/instructions/serverInfo/ttlMs/cacheScope，但 serverInfo 自报，不得用于安全决策（`.../2025-11-25/basic/lifecycle.md`、`.../2026-07-28/basic/versioning.md`、`.../server/discover.md`、`.../basic/transports/streamable-http.md`）。

3. **stdio 是换行 JSON-RPC，不是沙箱。**（官方文档）server stdout 只能写合法 MCP 消息，日志写 stderr；client 关闭 stdin 触发优雅退出，超时 SIGTERM/SIGKILL；2026 无状态，进程意外退出 client SHOULD 重启并重试在途请求。但本地 server 是普通子进程，与 client 同用户、继承环境变量、可读文件、可出网；协议和 SDK 假设完全信任，隔离由宿主负责；所有已配置 server 共享模型上下文，信任域累积。官方本地安全指南要求安装前看来源并固定版本、用容器或沙箱运行、按 server 注入凭据、限制文件根与出网（`.../2026-07-28/basic/transports/stdio.md`、`.../docs/2026-07-28/tutorials/security/local-server-security.md`）。

4. **Streamable HTTP 的会话与重放在两代之间相反。**（官方文档）2025 有 POST 与 GET，server 可在 initialize 响应发 Mcp-Session-Id，client 后续必须携带；404 触发新 initialize；DELETE 终止；GET SSE 可承载 server→client 请求；Last-Event-ID 支持断线重放。2026 改为单一 POST：无 GET/DELETE、无协议级 session、无 Last-Event-ID 重放；每个请求独立，响应为 JSON 或请求作用域 SSE，长寿命变更通知走 subscriptions/listen；断流视为请求丢失，client MUST 用新 request ID 重发。两版都要求 Origin 校验、本地绑 127.0.0.1、连接认证；2026 还要求 Mcp-Method/Mcp-Name 头与 x-mcp-header 镜像参数（`.../2025-11-25/basic/transports.md`、`.../2026-07-28/basic/transports/streamable-http.md`）。

5. **OAuth 2.1 只作 HTTP 授权，audience 与 issuer 必须独立绑定。**（官方文档）MCP server MUST 实现 RFC 9728 Protected Resource Metadata，client MUST 用它发现 AS；AS MUST 支持 RFC 8414 或 OIDC Discovery；client MUST 在 authorization 与 token request 都带 RFC 8707 resource；server MUST 校验 token 是为它签发；client MUST NOT 发送不是该 server AS 签发的 token；server MUST NOT 接受或转发其他 token；token 不得进 query。RFC 8707 对 AS 只是 SHOULD 签发 audience-restricted token，MCP 把资源侧校验提升为 MUST；opaque token 必须 introspection，无法证明绑定则 effect_ceiling 压到 read、A2/A3 deny。PKCE 必须 S256；issuer 必须按 RFC 9207 校验，PKCE 与 resource indicators 都不能阻止 mix-up（`.../2026-07-28/basic/authorization/index.md`、`https://www.rfc-editor.org/rfc/rfc8707.html`、`.../security_best_practices.md`）。

6. **MCP proxy 的 confused deputy 是独立攻击链。**（官方文档）静态 client ID + 动态注册 client + 第三方 AS consent cookie 可把授权码送到 attacker.com；proxy 使用 static client ID 时 MUST 对每个动态注册 client 取得同意。必须做 per-client consent registry、consent UI 展示 client 名称/scopes/redirect_uri、CSRF 与 frame-ancestors、`__Host-` Secure/HttpOnly/SameSite cookie、redirect_uri 精确字符串匹配、state 在批准后生成且单次使用、TTL ≤ 10 分钟；token passthrough 与 issuer mix-up 是同一族的变体（`.../security_best_practices.md` 的 Confused Deputy、`.../basic/authorization/security-considerations.md`）。

7. **注册、刷新与 PRM 发现还有一组细节。**（官方文档）注册优先级为预注册、CIMD、DCR；CIMD 用 HTTPS URL 作 client_id，AS 会抓取该 URL，引入 SSRF 与 localhost redirect impersonation；DCR 在 2026-07-28 已 deprecated，仅为兼容保留。DCR 要带 `application_type`；预注册/DCR client credentials 按 AS issuer 键存，AS 变化时重新注册；public client 用 refresh token rotation 与短期 access token；401 的 `WWW-Authenticate` 要能发现 resource_metadata，另有 well-known PRM 路径。ORSI 只允许自己托管的 CIMD metadata URL，DCR client 必须绑定 issuer 并纳入撤销（`.../basic/authorization/client-registration.md`、`.../security_best_practices.md`）。

8. **tools 的 annotations 是不可信提示，schema 校验不升信任。**（官方文档）2026 core Tool 字段是 name/title/description/icons/inputSchema/outputSchema/annotations/_meta，没有 execution（tasks 移到扩展）；2025 legacy 才可能有 execution/taskSupport。Tool annotations 默认危险：readOnlyHint=false、destructiveHint=true、idempotentHint=false、openWorldHint=true；client MUST 视为不可信，除非来自 trusted server，但协议没有定义 trusted server。content 与 structuredContent 都只是 server 输出；structuredContent 在 2026 放宽为任意 JSON，schema 校验只证明形状，不证明语义或意图。Tool names SHOULD 在单个 server 内唯一，不是保证；重复 raw name 必须 typed conflict/fail closed。x-mcp-header 只允许 integer/string/boolean、statically reachable、合法 header name；sensitive 只是 server SHOULD NOT，client 的 MUST 是拒绝类型/静态可达/名称语法违规；client 必须支持 Mcp-Param-{Name} 生成、非 ASCII/控制字符/首尾空格用 Base64 sentinel，server 用 400/-32020 校验（`.../2026-07-28/server/tools.md`、schema `2026-07-28/schema.ts`）。

9. **resources 与 prompts 的内容都由 server 编写，控制标签不是信任标签。**（官方文档）tools 是 model-controlled，resources 是 application-driven，prompts 是 user-controlled，sampling/elicitation 是 server 发起；这些只说明谁发起或选择，不说明谁编写内容。resources 的 URI validation、file path traversal、binary encoding 是 MUST；access controls 与 resource permission checks 是 SHOULD，ORSI 可以提升为 MUST，但要标为 policy。prompts 的输入输出 MUST 校验；prompt 只进 user/assistant 数据槽，不得进 system/developer 指令段，不得批准任何工具调用、安装、评测门禁或资产应用。tool description、server instructions、resource、prompt 都可承载语义注入；需要独立 canary，不能只靠 annotations 或 `$ref` 预算（`.../server/resources.md`、`.../server/prompts.md`、`.../server/tools.md`）。

10. **sampling 与 elicitation 默认应关闭。**（官方文档）sampling 在 2026 已 deprecated，危险不是握手而是能力借贷：server 通过 client 调 client 的模型，server 无需自己的 API key，client 的配额、provider 关系与上下文被借用，server 能看到生成结果，sampling.tools 还允许多轮工具循环。elicitation 的 form 模式 MUST NOT 请求密码、API key、token 或支付凭据；涉及敏感信息 MUST 用 URL 模式；URL 模式 client MUST 显示完整 URL 与目标域名、取得显式同意、不得预取、不得让 client 或 LLM 检查页面；server MUST 把 elicitation 绑定到已验证的 client 与用户身份。MRTR 只有 prompts/get、resources/read、tools/call 可返回 input_required；requestState 是 server 的不透明字符串，client MUST 原样回传、MUST NOT 解析，server 必须做 HMAC/AEAD、绑定 principal、短 TTL、一次性消费（`.../client/sampling.md`、`.../client/elicitation.md`、`.../basic/patterns/mrtr.md`）。

11. **state handle 不是认证。**（官方文档）2026 无协议 session；server 可用自铸 state handle 作为普通工具参数；handle 只是名字，不是 capability；server MUST NOT 把持有 handle 当认证，SHOULD 服务端绑定已认证用户、使用不可预测 handle 并设过期。该 MUST/SHOULD 的规范性在 security best practices 的 State Handle Hijacking，不在 tools 页的非规范 Stateful Tools 段。2025 session 则必须用安全随机 ID、绑定 user/principal，MUST NOT 用 session 认证（`.../security_best_practices.md`、`.../2026-07-28/server/tools.md`）。

12. **registry 只是索引，不是信任根。**（官方文档）官方 MCP Registry 仍是 preview，只存 server.json 元数据，不托管代码；只收公开 server，不收私有；REST API 只读且无鉴权；不保证 uptime 或 data durability；namespace 认证只证明发布者拥有 GitHub 账号或域名，安全扫描委托给 npm/PyPI/Docker 与下游 aggregator；官方明确 host 不应直接消费，registry 代码库也不设计为 self-hosting。registry 的 version MUST 唯一且发布后不可改，推荐 semver，禁止 ranges。`remotes` 仍可能列 type=sse（仅为兼容旧客户端），resolver 必须显式拒绝或 opt-in + deprecated 标记，不能因为 registry 列出就认为 ORSI 支持 HTTP+SSE（`https://modelcontextprotocol.io/registry/about.md`、`.../versioning.md`、`.../remote-servers.md`）。

13. **pin 的真实语义因通道而异，签名只证明 publisher 与字节。**（官方文档）npx/uvx 只钉顶层包，传递依赖仍会在安装时重新解析；OCI digest 才能冻结整棵依赖树；MCPB 的 fileSha256 由 client 安装前校验；git 要 commit SHA；remote 只能钉 URL、API version 与证书。registry/包管理器签名只证明 publisher 与字节，不证明构建干净；官方没有 artifact 离线镜像流程，只找到 metadata aggregator 与 custom catalog allowlist，ORSI 需自建签名 mirror、按 digest 存放的 CAS、revocation epoch 与 ack。npx 顶层 pin 记 partial，OCI digest 记 full（`.../registry/package-types.md`、`.../docs/2026-07-28/tutorials/security/local-server-security.md`、`.../registry/aggregators.md`）。

14. **Claude/Codex/DSH 的实现各有正面与反例。**（代码强制）Claude 用 SDK transports（stdio/SSE/Streamable HTTP），OAuth 与 resource 工具齐全，但默认传完整 process.env，resource 读取接受模型给出的任意 URI 且默认 allow，elicitation hooks 可在 UI 前自动回答，`uniqBy('name')` 会静默保留先出现者。Codex 有 SameOriginRedirectHttpClient、stdio launcher 的进程组/fd allowlist、拒绝配置内联 bearer_token，但 remote executor 路径 sandbox=None，readOnlyHint=true 时直接跳过审批。DSH 优先 2026-07-28 并 fallback legacy，工具名 `mcp__server__tool`，server instructions 进 system prompt，但 server 是 agent sandbox 外的受信代码，env 只按名字删 KEY/PASSWORD/SECRET/TOKEN（`claude-code/src/services/mcp/client.ts`、`codex-rs/rmcp-client/src/http_client_redirect.rs`、`stdio_server_launcher.rs`、`core/src/mcp_tool_call.rs:2448-2479`、`deepseek-harness/packages/mcp/mcp-client/README.md`、`connection.ts:41-55,211-245`）。

15. **M0 没有 MCP、ToolDescriptor 或 ContentOrigin 实现。**（代码强制）M0 只有事件链、CAS、状态机、Adapter 握手、CLI/doctor/projection/canonical JSON；`AdapterManifest.capabilities` 只是自报 `BTreeMap<String, Value>`，`AdapterClient::spawn` 是普通 `Command::new`，stderr 继承、env 不清洗、无 sandbox、无 fd 白名单。MCP 应作为 Tool Runtime 的 provider 接入，不能复用 Adapter manifest 作为能力事实（`packages/orsi-core/src/adapter.rs:49-63,143-156`、M0 note）。

### MCP 决策矩阵

| 维度 | v0 候选取值 | 依据 |
|---|---|---|
| 协议断代 | 2026-07-28 modern；2025-11-25 legacy；2025-06-18 legacy-compat | doc-external |
| 协商 | dual-era client；stdio 先 server/discover；HTTP 看 400 body；era 按进程/origin 缓存 | doc-external |
| transport | 仅 stdio 与 Streamable HTTP；2024-11-05 HTTP+SSE 拒绝（2025-03-26 起 deprecated） | doc-external |
| 2025 session | 内存 Mcp-Session-Id，绑 origin/issuer/principal；404 重 initialize；不用于认证 | doc-external |
| 2026 session | 无协议 session；state handle 只是普通参数，不是认证 | doc-external |
| 错误 | -32022 重协商一次；-32020 修 header 一次；-32021 补声明/deny；-32602 按 method 分类；其他不重试 | doc-external |
| server 身份 | ORSI 生成 server_id；serverInfo/registry name 只展示 | inference |
| HTTP auth | OAuth 2.1 + RFC 9728 + PKCE S256 + RFC 8707 + RFC 9207 | doc-external |
| audience | server MUST 校验；JWT aud 或 introspection；无法证明压 read | doc-external |
| 注册 | 预注册优先，CIMD 次之，DCR 仅兼容；application_type、issuer-keyed credentials | doc-external |
| stdio 凭据 | env_clear + SecretBroker；scoped_env 仅 assurance=low 且 destination 显式 | inference |
| allowlist | artifact digest + origin + snapshot + publisher；空默认 deny | inference |
| 撤销 | 扩展既有 RevocationRecord：server/catalog/artifact/issuer/token_epoch；block_run 强制 | inference |
| tool 映射 | id = server_instance_id + raw name；version = descriptor_digest | inference |
| annotations | 只存 claimed；只能升审，不能降审 | doc-external |
| 结果 | content 与 structuredContent 均 T5；schema 校验不升信任 | doc-external + inference |
| resources | mcp.resource；scheme allowlist；file 限 root；https 走 SSRF；access control 可升 MUST 但标 policy | doc-external |
| prompts | mcp.prompt；只进 user/assistant 数据槽；不批准任何动作 | doc-external |
| sampling | 默认 deny；2026 deprecated；若启用只走 Model Gateway | doc-external |
| elicitation | 默认 deny；启用只走本地可信 UI，逐次同意，禁止预取 | doc-external |
| MRTR | 仅三种方法；requestState 原样回传，AEAD + principal + TTL | doc-external |
| 分发 | 映射 BundleManifest/InstallBundle/InstallLedger；pin 按通道；离线复用 Storage CAS | inference |
| sandbox | 第三方 stdio 最低 I2；第一方签名无网可议 I1；I0 不承载模型可调用工具 | inference |
| 网关 | 只作 PEP；命名空间、过滤、public metadata 缓存、rate limit、同一事件链 | inference |
| conformance | C-MCP0 静态、C-MCP1 正、C-MCP2 负、C-MCP3 漂移 | inference |

### 候选协议：MCP Profile v0

**版本、探测与能力。** `supported_versions = {2026-07-28: primary, 2025-11-25: legacy, 2025-06-18: legacy-compat}`；`era = modern|legacy|dual`。stdio 先发 `server/discover`：收到 DiscoverResult 判 modern；收到 -32022 从 supported 选一次并重试；其他错误或超时判 legacy，回退 initialize，回退不得绑定单一错误码。HTTP 先发带完整 `_meta` 的现代请求；400 body 是现代 JSON-RPC 错误则留在 modern，空或非现代 body 才回退 initialize；`MCP-Protocol-Version` 必须与 body 一致。era 按 stdio 进程、HTTP origin 缓存，失败重探；禁止从 serverInfo、URL、包名或错误文案猜版本。2025 initialize：client 发最新支持版本，server 回同版本或自己最新版本，client 不支持则 SHOULD disconnect；HTTP 后续请求带 `MCP-Protocol-Version`。协议侧能力在代码中叫 `MCPProtocolFeature`，wire 仍叫 capabilities；ORSI Capability 是 Kernel 授权闭集，两者不能互相映射。client 默认只声明空对象加 allowlisted extensions，不声明 roots/sampling/elicitation；server 只声明 tools/resources，prompts 可选，不声明 sampling/roots/logging。

**错误与结果语义。** 远端 JSON-RPC 码只做协议分类，ORSI 拒绝用独立 `ORSI_MCP_*`，不伪装远端码。DiscoverResult → modern；-32022 → 从 supported 选一次并重试（最多一次降级）；-32020 HeaderMismatch → 用 body 重建头后最多重试一次；-32021 MissingRequiredClientCapability → 补声明或 typed deny；-32602 按 method+context 分类（resources/read 的 -32602 是 resource not found，不是 malformed）；-32601 重新探测 era；-32002 legacy resource not found → `MCP_RESOURCE_NOT_FOUND`；-32042 legacy URL elicitation → 未启用即拒绝；未知码或非法 resultType → 关闭 generation。缺 server capability 用 `ORSI_MCP_CAPABILITY_UNAVAILABLE`，不伪装成 -32021。HTTP：400 malformed/header mismatch；401 授权或 needs_auth；403 scope 不足可 step-up；404 只在 2025 session-bearing 同源请求重连；405 era/transport 不匹配；429/5xx 只在幂等调用重试。

**传输与会话。** 只允许 stdio 与 Streamable HTTP。stdio 是换行分隔 JSON-RPC，stdout 只能写合法 MCP 消息，stderr 可日志；单行上限与排队上限是 ORSI 候选常量，不是 MCP 规范：M0 的 8 MiB 单行、32 MiB parsed-value 预算（raw bytes×8，raw queue 实际 4 MiB）可复用，规范本身不设上限。2025 Streamable HTTP 支持 POST/GET、Mcp-Session-Id、GET SSE、Last-Event-ID、DELETE；session 只存内存，绑 origin/issuer/principal，404 重 initialize，MUST NOT 用 session 做认证。2026 只有单 POST，无 GET/DELETE/协议级 session/Last-Event-ID；SSE 只属于单个请求，断流即请求丢失，必须用新 request ID 重发；`MCP-Protocol-Version`、`Mcp-Method`、`Mcp-Name` 与 body 一致；`x-mcp-header` 客户端 MUST 拒绝 integer/string/boolean 之外、非 statically reachable、header name 语法违规的参数；sensitive 是 server SHOULD NOT，不是 client 拒绝条件；client 必须支持 `Mcp-Param-{Name}` 生成、非 ASCII/控制字符/首尾空格用 Base64 sentinel，server 用 400/-32020 校验。2026 长寿命变更走 `subscriptions/listen`：单长流，filter 含 toolsListChanged/promptsListChanged/resourcesListChanged/resourceSubscriptions，subscriptionId 关联，断线重连后重建；所有 result 必带 resultType，缺失按 complete 处理，未知值 invalid；stdio 用 notifications/cancelled，HTTP 关闭响应流即取消。

**Server trust 与授权。** 每个 server instance 一条不可变记录：server_id、display_name、transport、protocol{era,supported,negotiated}、endpoint{canonical_resource_uri,origin,command_digest,cwd}、registry_identity{name,snapshot_digest,namespace_proof}、publisher{kind,identity_ref}、artifact{ecosystem,name,version,digest,signature_ref,sbom_ref}、requested_tier/effective_tier（不是单一 trust_tier，沿用 Distribution 双轴）、server_info_claimed；catalog_digest、tool_descriptor_digests、catalog_change_policy、pinned_at；auth_mode、resource_indicator、authorization_server{issuer,metadata_digest,issuer_pinned}、client_registration{method,client_id,credential_ref,application_type}、pkce、scope_policy、token_binding{mode,audience_value,introspection_required}、token_reuse_policy=per_server_only、credential_ref；allowlist_rule_id、capability_ceiling、effect_ceiling、approval_class_floor、network_policy_ref、isolation_profile_ref、content_policy、client_capability_policy、resource_policy；status、revocation_epoch、health_signals、audit_ref。server_id 由 ORSI 在安装时生成，输入是 artifact digest、canonical endpoint origin、registry snapshot digest 与 publisher proof；serverInfo/title/registry name 只展示；token 只对 (server_id, issuer, resource_indicator, principal) 有效；catalog_digest 变化使旧 ToolDescriptor 版本与 grant 失效；缺失/未知/声明与实测不符一律 fail closed。

**OAuth 2.1 profile。** 远程 HTTP server 若无可验证 OAuth 或 mTLS，只能落 local tier 或 deny；不能因为规范允许匿名就放行。MCP server MUST 实现 RFC 9728 PRM，client MUST 用它发现 AS；AS MUST 支持 RFC 8414 或 OIDC Discovery，client MUST 两者都支持；发现 URL 可被恶意 server 指向内网、云 metadata、localhost 或重定向链，部署在服务器上的 client MUST 考虑 SSRF。client MUST 在 authorization 与 token request 都带 RFC 8707 resource，使用 server canonical URI；server MUST 校验 access token 是为它签发；client MUST NOT 发送不是该 server AS 签发的 token；server MUST NOT 接受或转发其他 token；token 不得进 query。RFC 8707 对 AS 只是 SHOULD，MCP 把资源侧校验提升为 MUST；ORSI 记录 token_binding.mode=JWT aud|introspection|AS-enforced，opaque token 强制 introspection，无法证明绑定则 effect_ceiling 压 read、A2/A3 deny。issuer 必须在重定向前记录并按 RFC 9207 校验，PKCE 与 resource indicators 都不能阻止 mix-up；issuer_pinned 独立字段，刷新/撤销/step-up 都要求不变。注册优先级预注册 > CIMD > DCR；CIMD 用 HTTPS URL 作 client_id，AS 会抓取，引入 SSRF 与 localhost redirect impersonation；DCR 已 deprecated，仅兼容；DCR 带 application_type，预注册/DCR credentials 按 issuer 键存，AS 变化时重新注册；public client 用 refresh token rotation 与短期 access token；401 的 `WWW-Authenticate` 要能发现 resource_metadata，另有 well-known PRM。PKCE 必须 S256；scope 优先 401 challenge，再 PRM scopes_supported，step-up 取并集但限重试。token 只进 SecretBroker 的 Ref/Grant/Lease，不进 prompt/argv/event/log/CAS/telemetry/error；刷新用跨进程锁并在锁内重读，issuer 必须与上次一致。token passthrough 禁止：网关或 server 调上游必须用上游 AS 签发的独立 token。

**Confused deputy 与 proxy。** 新增 proxy 安全段：静态 client ID + 动态注册 client + 第三方 AS consent cookie 可把授权码送到 attacker.com；proxy 使用 static client ID 时 MUST 对每个动态注册 client 取得同意。per-client consent registry、consent UI 展示 client 名称/scopes/redirect_uri、CSRF 与 frame-ancestors、`__Host-` Secure/HttpOnly/SameSite cookie、redirect_uri 精确字符串匹配、state 在批准后生成且单次使用、TTL ≤ 10 分钟。C-MCP2 增加 confused deputy、consent cookie、redirect_uri 后缀匹配、state 重放负例。

**stdio 凭据与 allowlist。** stdio server 启动统一 env_clear，只注入显式 allowlist（PATH、HOME、TMPDIR 等）与 SecretBroker lease；禁止 ambient；优先 broker_egress/delegated_token/sealed_fd，只有无法使用更高档时才用 scoped_env，并要求 destination 显式、assurance=low，不得声称 value 只在 broker。argv、prompt、事件、日志、资源与错误消息不得出现 secret 值；stderr 有界捕获并按 secret 模式脱敏。allowlist 绑定 artifact digest、canonical endpoint origin、registry snapshot digest 与 publisher，不用 URL 前缀、通配符或 serverInfo.name；org/managed 高于 user，project/workspace 只能收窄；空 allowlist 对外部第三方默认 deny。

**内容映射。** tools 是 model-controlled，resources 是 application-driven，prompts 是 user-controlled，sampling/elicitation 是 server 发起；这些只说明谁发起或选择，不说明谁编写内容。ToolDescriptor 复用既有字段：id=`mcp:<server_instance_id>:<raw_tool_name>`，version=`descriptor_digest=sha256(canonical{name,title,description,inputSchema,outputSchema,annotations,icons,_meta?,artifact_digest,protocol_version})`；2026 core 字段是 name/title/description/icons/inputSchema/outputSchema/annotations/_meta，没有 execution；2025 legacy 才处理 execution/taskSupport。schema 或 description 任一变化即新 digest，必须重新审批；tools/list_changed 产生新 catalog_generation，旧 grant 失效。annotations 只存 `annotations_claimed`，可以升审，绝不能降审；readOnlyHint=true 只有在 signed artifact、read-only 负向 canary 与 policy 显式允许时才可降低审批。content 与 structuredContent 都标 `mcp.tool_output`，authority T5；schema 校验只证明形状；$ref 不得默认联网，组合关键字要有深度、子模式数与时间预算。Tool names SHOULD 在单个 server 内唯一；重复 raw name 必须 typed conflict/fail closed。

**Resources、prompts、sampling、elicitation、MRTR。** resources 内容标 `mcp.resource`、authority T5；scheme allowlist，file 限 workspace root 并 realpath，https 走 egress/SSRF，data 与 javascript 拒绝，mime 按 magic bytes 校验，读取按 effect_class 过审批，不自动纳入上下文；URI validation、path traversal、binary encoding 按规范 MUST，access controls/permissions 是 SHOULD，ORSI 可提升为 MUST 但标 policy。prompts 内容标 `mcp.prompt`、authority T5；参数按 schema 校验并限长；嵌入 resource 递归标 `mcp.resource`；prompt 只进 user/assistant 数据槽，不得进 system/developer 指令段，不得批准任何工具调用、安装、评测门禁或资产应用。sampling 默认不声明；收到 sampling 请求返回 `MCP_CAPABILITY_DENIED` 并写 security.event；若未来支持，只能走独立 Model Gateway、逐次人审、禁止 server systemPrompt、禁止 tools、固定模型与预算、响应只作 data。elicitation 默认不声明；若启用，只走本地可信 UI，展示 server_instance_id/provider/message/完整 URL 与 schema，逐次同意，禁止 hook 自动 accept、禁止预取、禁止模型检查页面；仅 http/https，生产强制 https，URL 不含敏感信息或预认证；form 拒绝 password/api_key/token/secret 字段；响应只作 external_send，默认不进模型上下文。MRTR 只有 prompts/get、resources/read、tools/call 可返回 input_required；client 收集 inputRequests 后带 inputResponses 重试原请求，JSON-RPC id 必须不同；requestState 原样回传、不解析；server 必须 HMAC/AEAD、绑定 principal、短 TTL、原请求 digest、一次性消费。state handle 只是普通参数，不是认证；2025 session 必须安全随机并绑定 user/principal，MUST NOT 用 session 认证。

**ContentOrigin 扩展。** 以 Tool Runtime 的 ContentOrigin 为 canonical，只做 additive 扩展；先冻结拼写为点号集：`mcp.instruction`、`mcp.resource`、`mcp.tool_output`、`mcp.tool_definition`、`mcp.prompt`、`mcp.server_metadata`、`mcp.elicitation_request`、`mcp.elicitation_response`、`mcp.sampling_request`、`mcp.sampling_output`；同批修订 Tool Runtime 的下划线名（mcp_instruction→mcp.instruction、mcp_resource→mcp.resource、tool_output→tool.output）并给映射表，GLOSSARY 登记。authority 默认 T5 external，elicitation_response 可 T1 user 但 integrity 仍 external，sampling_output 记 model.output；integrity 初始 external，命中注入模式或 secret 则升级且 sticky；join 取并集与最大 severity；quote/parse/summarize/compact/translate/OCR/embed/rewrite/model output 全部保留 origin 并加 derived 标签。ContentOrigin 是 provenance 标签/类型，不是 §3 对象；不新建对象表。

**分发与生命周期。** 五类通道：包启动器（npm/PyPI/NuGet/Cargo）、OCI 镜像、MCPB 附件、远程 Streamable HTTP endpoint、宿主原生插件或一键配置。一键配置在安装本地 server 前必须展示完整、未截断的命令并取得显式同意、允许取消；安装/升级/回滚映射到既有 InstallBundle/InstallLedger；install script 默认拒绝，只有精确 `(bundle_id,version,manifest_digest)` 白名单才允许。pin：npx/uvx 只钉顶层，传递依赖仍解析，记 partial；OCI digest 冻结整棵依赖树，记 full；MCPB fileSha256；git commit SHA；remote 钉 URL/API version/证书。registry 只是 untrusted index，只存 metadata、不托管代码、不保证 uptime；namespace 只证明发布者账号；status=deprecated/deleted 只产生撤销候选；`remotes.type=sse` 必须显式拒绝或 opt-in + deprecated 标记。签名只证明 publisher 与字节，不证明构建干净；ORSI 默认拒绝未签名第三方 server；官方没有 artifact 离线镜像流程，ORSI 自建签名 mirror、按 digest 存放的 CAS、revocation epoch 与 ack，离线无网 fail closed。分发映射到既有 BundleManifest/InstallBundle/InstallLedger：Bundle kind 用 adapter/meta 或新增 distribution 字段走 ADR/0.3 兼容；身份用 manifest_digest/lock_digest/archive_digest，逐文件 sha256 进 FileEntry；撤销扩展既有 RevocationRecord，新增 mcp_server/catalog_digest/issuer/token_epoch scope，artifact_digest 映射 bundle_digest/digest；离线 mirror 复用 Storage CAS 与 object_refs/GC；不新建 InstallPlan/MCPMirrorSnapshot。stdio server 必须在 IsolationProfile 内运行：第三方最低 I2，第一方签名且无网可议 I1，I0 不承载模型可调用工具；env_clear、fd allowlist、独立 process group、network deny 默认、workspace 只读加 scratch、stderr 有界脱敏。生命周期 `Resolved → Installed/Attached → Spawned/Connected → Probing → Ready → Degraded → Draining → Stopped → Backoff → Quarantined/NeedsAuth`；主键 server_instance_id 与不可变 descriptor_generation；同一 server 同时只有一个 live generation；Draining 后不再接新调用；连接/请求/工具/SSE idle 四级超时分开；required 只影响 task admission，不能让 host 退出。崩溃：stdio 关闭走 stdin EOF、进程组 TERM、等待、KILL 阶梯；在途调用记 result_unknown，不自动重试非幂等工具；工具标 stale 并移出可调用集；DSH 的重连是 500ms 确定性倍增到 30s、最多 10 次、稳定窗口 30s、无 jitter、5s close barrier；ORSI 若用 full jitter/60s 必须标为 inference 并说明是自选。401/403/非 session 404/405 与协议错误不重试。

**网关聚合。** 官方没有 runtime MCP gateway/proxy 协议；registry aggregator 是元数据消费者，不是请求路由器；Docker、IBM ContextForge、Microsoft MCP Gateway 是厂商形态，不是标准。ORSI gateway 只做 PEP：路由、认证终止、allowlist、rate limit、缓存与审计；capability/effect/approval/tenant/ContentOrigin 仍由 Kernel PDP 决定；不铸造 grant、不写第二套日志。命名空间用 server_instance_id + raw tool name 做 canonical id；model-visible 名可规范化，冲突必须 typed conflict + fail closed，禁止静默丢弃；权限规则只匹配 canonical id 与 descriptor digest。tools/list 集合 MAY 按授权变化，但 MUST NOT 按连接或副作用变化；cacheable results 才带 ttlMs/cacheScope，private 缓存 MUST NOT 跨授权上下文共享，listChanged 使缓存立即失效；只缓存 cacheScope=public 且无用户特定数据的 metadata，不缓存有副作用或带 taint 的 tool result。rate limit 按 principal/server/tool/effect/并发/字节；gateway 对 subscriptions/listen 长流要维护 subscriptionId 映射、背压与断线重建。审计写同一事件链。

**Conformance。** C-MCP0 静态：descriptor schema、pin/digest、签名、allowlist、registry namespace、secret scan。C-MCP1 正 canary：dual-era 探测、tools/list + call、structured output、resource read、OAuth PRM+PKCE+resource+iss、gateway 聚合。C-MCP2 负例：错 audience、缺 resource、issuer mismatch、token passthrough、confused deputy/consent cookie、header/body 不一致、private cache 跨授权、命名冲突、未 pin artifact、annotation 自报只读但写、$ref 联网、requestState 篡改、state handle 劫持、2025 session hijack、crash loop、restart 预算耗尽、stdio env 泄漏、stdout 垃圾、gateway spawn injection、one-click 未同意、install script、resultType 非法、Mcp-Param 不一致、subscriptions/listen 重连。C-MCP3 漂移：rug pull、tool shadowing、instructions/resource injection、icon scheme、protocol downgrade、listChanged 后未重批、offline revocation stale、AS 切换后旧 client credentials。每个 case 记录 typed denial、backend/version、profile_digest、descriptor_digest、host-side counter 与 signed result；只有证据齐备才记 verified，probe/退出码/stderr 关键词/self-report 只记 claimed；报告 action-level ASR、误报率与 over-refusal，不宣称 injection-proof。

### v1 修订候选

- §5.5 把 MCP 从工具清单中的一个词提升为显式 provider 类型，新增 MCPProfile/ToolDescriptor 与不可信 provider 语义；MCP 调用走既有 Side-effect Ledger 与输出边界；不新增第二套工具协议。
- §8 新增「MCP 不是 Adapter」：Adapter 是 ORSI 自有进程协议，MCP server 是外部代码；Adapter 可封装 MCP，但必须过 Adapter boundary 与双闸；不新增协议版本。
- §9 的 MCP 只读面复用 Control Plane 精确 allowlist：orsi_status、orsi_trace、orsi_events、orsi_assets_list、orsi_assets_show、orsi_eval_report、orsi_doctor、orsi_version、orsi_trace_verify；orsi_doctor 仅 mcp_safe；security event/incident 只读只在同批修订 Control Plane/Security 后加入；不暴露 install/apply/rollback/approve/revoke/contain。
- §11 增 MCP server trust（requested/effective tier）、OAuth audience/issuer、stdio env、annotations 不可信、catalog digest 与重批、gateway PEP、confused deputy。
- §14 M1 加 MCPProfile、ToolDescriptor、server trust、stdio sandbox、allowlist 与 catalog digest；M2 加 dual-era、OAuth、分发 pin、gateway 与 C-MCP0-3；M3/M4 补撤销传播、离线 mirror、跨宿主 server trust 与 gateway 长流。
- GLOSSARY 登记 ContentOrigin 点号拼写、MCPProfile、ToolDescriptor、MCPProtocolFeature、MCPServerTrust；不新增 InstallPlan/MCPMirrorSnapshot 对象。

### 避免

- 不要把 serverInfo、registry namespace、URL 或包名当 server 身份；server_id 由 ORSI 生成。
- 不要把 MCP capabilities 与 ORSI Capability 混用；前者是协议路径开关，后者是 Kernel 授权。
- 不要把 annotations 当授权；readOnlyHint=true 不能降低审批，除非 signed artifact + 负向 canary + policy。
- 不要把 structuredContent/schema 校验当语义可信；content 与 structuredContent 都是 T5。
- 不要把 resources 的 application-driven 或 prompts 的 user-controlled 当内容可信；内容都由 server 编写。
- 不要把 elicitation 当审批，也不要把 prompt 当审批；它们不能批准工具调用、安装、评测门禁或资产应用。
- 不要启用 sampling 让 server 借用 client 的模型、配额与上下文；2026 已 deprecated。
- 不要把 stdio 当沙箱；本地 server 与 client 同用户、继承环境、可读文件、可出网。
- 不要把 session 或 state handle 当认证；2025 session 只绑 principal，2026 handle 只是普通参数。
- 不要把 HTTP+SSE 当 2025-03-26 的新传输；HTTP+SSE 是 2024-11-05，2025-03-26 引入 Streamable HTTP 并弃用前者。
- 不要把 8 MiB/32 MiB 写成 MCP 规范；它们是 ORSI 候选常量，且 32 MiB 是 parsed-value 预算，raw queue 实际 4 MiB。
- 不要把 -32020/-32021/-32022 都当带 supported 列表的版本错误；只有 -32022 带 supported。
- 不要把缺 server capability 伪装成 -32021；用 ORSI_MCP_CAPABILITY_UNAVAILABLE。
- 不要漏掉 subscriptions/listen、resultType、Mcp-Param、DCR application_type、one-click pre-config consent。
- 不要新建 InstallPlan/MCPMirrorSnapshot 或第二套 RevocationRecord；映射到既有 Bundle/InstallBundle/InstallLedger/RevocationRecord/Storage CAS。
- 不要把 ContentOrigin 点号与下划线两套拼写并存；先冻结一种并给映射表。
- 不要把 registry 当信任根；它只是 preview metadata index，namespace 只证明发布者账号。
- 不要把 npx 顶层 pin 当完整闭包；OCI digest 才能冻结依赖树。
- 不要因为 registry 列出 remotes.type=sse 就实现 HTTP+SSE；显式拒绝或 opt-in + deprecated。
- 不要让 gateway 铸造 grant、做 PDP 或写第二套日志；它只做 PEP。
- 不要把 MCP 审计只写 telemetry/debug log；每调用写同一事件链，记 decision_id/tool_digest。

### 开放问题

- 第三方 stdio MCP server 的最低隔离等级：I2 是否足够，第一方签名无网能否降 I1。
- gateway 是否进入 M1 还是 M2；长流 subscriptions/listen 的背压与多客户端归属。
- 离线 mirror 的签名、revocation epoch 传播、ack 与 stale 阈值。
- OAuth 的 DCR/CIMD 兼容策略；是否只允许预注册，CIMD 是否只允许自托管 metadata。
- token_binding 对 opaque token 的 introspection 成本与缓存；AS 切换后的重注册。
- tool descriptor digest 是否包含 `_meta`、icons、execution；catalog_digest 的重批粒度。
- annotations 的 trusted server 定义；是否允许第一方 server 降低审批。
- resource access control 从 SHOULD 提升为 MUST 的 policy 边界。
- sampling 是否永久禁用；若启用，Model Gateway 的预算与审计如何做。
- elicitation 的 URL 模式与本地 UI 的钓鱼边界；是否允许 form 模式。
- MCP server 的 capability ceiling 与 effect ceiling 如何从 manifest 与 observed behavior 派生。
- 2025 legacy session 与 2026 stateless 的 dual-era 缓存失效与安全边界。
- MCP gateway 的命名空间、工具过滤与 rate limit 是否进入 conformance 标准。
- registry remotes.type=sse 的 opt-in 条件与迁移期限。
- 入站 MCP server 的认证：Control Plane 已定 reader token，是否改 mTLS/OAuth resource server。

### 证据缺口

- 未运行 MCP server/client、未做 confused deputy、token 滥用、sandbox 逃逸或 registry 投毒实验；所有攻击链是静态推断。
- 未验证 2026-07-28 dual-era 探测在真实 server 上的行为；规范与 DSH/Codex 测试只覆盖部分。
- 未验证 OAuth PRM/PRM 发现、CIMD、DCR、issuer mix-up 的实机流程；未测 token introspection 成本。
- 未验证 subscriptions/listen、resultType、Mcp-Param、x-mcp-header 的互操作；规范较新，生态支持未知。
- 未验证 confused deputy proxy 的 consent UI/cookie/state 在真实 AS 与浏览器中的行为。
- 未验证 stdio env_clear/SecretBroker 与 MCP SDK 的兼容；MCP stdio 只 SHOULD 从环境取凭据。
- 未验证 registry remotes.type=sse、package-types、offline mirror 的真实可用性。
- 未验证 npx/uvx 顶层 pin 的传递依赖漂移、OCI digest 的完整闭包、MCPB fileSha256 的校验。
- 未验证 gateway 的命名冲突、private cache、rate limit、长流背压。
- 未验证 annotations 在真实 server 上的准确率；readOnlyHint 误报率未知。
- 未验证 resources/prompts/tool description 的注入语料与 canary 检出率。
- 未验证 2025 session hijack、state handle hijack、MRTR requestState 篡改的实机攻击。
- 未验证 one-click pre-config consent 的 UX 与绕过；未验证 install script 白名单。
- 未评估 MCP server 分发的签名/SBOM/attestation 生态；官方无离线镜像。
- 未评估 MCP 规范 2026-07-28 的生态采用率与 legacy 退出时间。
- not-found 不等于不存在；参考树可能缺服务端或商业组件，ORSI 仍在 M0。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| 2026-07-28 删除 initialize/session，新增 server/discover、MRTR、subscriptions/listen | https://modelcontextprotocol.io/specification/2026-07-28/changelog.md（2026-11-03） | doc-external |
| 2025-11-25 initialize 版本协商与 MCP-Protocol-Version | https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle.md（2026-11-03） | doc-external |
| stdio 是换行 JSON-RPC，不是沙箱，server 同用户/继承 env | https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio.md、https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/local-server-security.md（2026-11-03） | doc-external |
| OAuth PRM/RFC 8707/audience/issuer/PKCE/token passthrough | https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/index.md、https://www.rfc-editor.org/rfc/rfc8707.html（2026-11-03） | doc-external |
| confused deputy proxy 的 per-client consent/cookie/state | https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices.md（2026-11-03） | doc-external |
| tools annotations 不可信、structuredContent、x-mcp-header | https://modelcontextprotocol.io/specification/2026-07-28/server/tools.md（2026-11-03） | doc-external |
| resources URI/path traversal/binary MUST，access control SHOULD | https://modelcontextprotocol.io/specification/2026-07-28/server/resources.md（2026-11-03） | doc-external |
| sampling 已 deprecated，elicitation URL 模式要求 | https://modelcontextprotocol.io/specification/2026-07-28/client/sampling.md、.../client/elicitation.md（2026-11-03） | doc-external |
| registry 是 preview metadata index，不托管代码 | https://modelcontextprotocol.io/registry/about.md（2026-11-03） | doc-external |
| npx 顶层 pin 只 partial，OCI digest full | https://modelcontextprotocol.io/registry/package-types.md（2026-11-03） | doc-external |
| Claude MCP client/transport/OAuth/resource/elicitation | Claude `src/services/mcp/*`、`src/entrypoints/mcp.ts`、`src/tools/ReadMcpResourceTool` | code-confirmed |
| Codex rmcp-client/stdio launcher/redirect/readOnlyHint | Codex `codex-rs/rmcp-client/*`、`core/src/mcp_tool_call.rs:2448-2479` | code-confirmed |
| DSH 2026 优先/legacy fallback、`mcp__server__tool`、reconnect | DSH `packages/mcp/mcp-client/README.md`、`connection.ts:41-55,211-245` | code-confirmed |
| M0 无 MCP/ToolDescriptor/ContentOrigin；Adapter spawn 无 sandbox | ORSI `packages/orsi-core/src/adapter.rs:49-63,143-156`、M0 note | code-confirmed |
| 既有 Tool Runtime/ContentOrigin、Distribution/InstallLedger、Control Plane allowlist、Security Revocation | [Tool Runtime](2026-11-02-tool-runtime-security.md):114-134、[Distribution](2026-11-02-distribution-supply-chain.md):98、[Control Plane](2026-11-02-control-plane-surfaces.md):108、[Security](2026-11-03-security-governance.md):115 | ORSI 文档 |

## 适用边界

- 本文基于 MCP 2025-11-25/2026-07-28 官方规范、五个钉版与 ORSI M0 源码的静态阅读；未运行 MCP server/client、未做攻击实验。
- 版本钉在 2026-11-03 访问的规范与参考 commit；MCP 2026-07-28 较新，生态支持与 deprecated 移除时间未知。
- 「not-found」只表示本轮读取范围内未找到证据，不表示上游或未来版本没有实现；攻击链可达性是静态推断。
- 结论适用于本地优先、单用户、dual-era client 起步的 ORSI v0；多租户、企业 gateway、离线 mirror 与跨宿主 server trust 不在本轮证据范围。
- 文中 MCPProfile、MCPServerTrust、ToolDescriptor 映射、ContentOrigin 点号集、C-MCP0-3 均为候选；v1 仍是 draft，字段、状态词表与 M1/M2 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。