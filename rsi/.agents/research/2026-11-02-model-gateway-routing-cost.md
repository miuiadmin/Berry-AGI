# 模型网关与模型策略：描述、路由、回退、用量账本与策略评测

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对六个钉版参考实现如何描述模型、路由请求、回退失败、记录用量与评测模型策略，给出 RSI v1 Model Gateway 的候选协议与不可证边界；本文是候选，不是已定决策。

## 问题

RSI 在 2026-11-01 已扩展为「完整 Agent runtime + RSI 改进层」，[架构 v1](../plans/2026-11-01-rsi-architecture-v1.md) §5.4 只有一句「统一模型调用：provider、model、capability、context window、tool calling、streaming、cost、latency、retry、fallback」，§4 的能力注册表与 §6.2 的 EvalContract 也没有模型绑定字段。

本轮回答一个工程问题：RSI v1 的 Model Gateway 应自建什么、可委托 Adapter 什么、哪些只是配置或提示词约定而不能证明。

子问题一：模型描述与能力证据如何分级，哪些字段能进硬门。

子问题二：同 binding 重试、跨模型 fallback、上下文溢出与结构化输出失败如何分层。

子问题三：用量与成本如何记账，未知价格与未知用量如何阻断。

子问题四：模型策略如何作为 RSI 资产被评测、失效与回滚。

去重：四层预算台账、reserve/settle 与 result_unknown 见[内核与调度控制面](2026-11-01-kernel-scheduler-control-plane.md)；模型凭据与审批边界见[工具运行时与安全](2026-11-02-tool-runtime-security.md)；Step 类型与 Step retry 见[Plan 执行语义](2026-11-02-plan-execution-semantics.md)；token 口径见[长程记忆与上下文](2026-11-01-memory-context-deep-dive.md)；统计纪律与四态见[P0 协议](2026-11-01-p0-protocols.md)。本文只引用这些结论，补模型描述、路由、回退、用量账本与模型策略评测。

## 方法与来源

- 材料：`references/` 中钉版的 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、Agno 3.1.12、HiRoute 0.3.1、RSIHub d655429；来源与版本见 [SOURCES.md](../../references/SOURCES.md)。
- 编排：四个并行分析视角（模型能力注册与路由、回退与可靠性、成本与用量、模型策略与 RSI 评测），再由一个综合作者合并，最后红队核对 locator 与越界映射。
- 纪律：只读；未运行任何克隆仓库的代码、未安装依赖、未执行脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed（file:line）、doc-confirmed、配置默认、提示词约定、inference；未找到实现证据时写「未找到实现证据」，不写「没有实现」。正文中的「未找到」限定为这六个钉版快照，不是对上游或其他版本的断言。
- 基线：[术语表](../GLOSSARY.md)、[范围决策笔记](../notes/implemented/architecture/2026-11-01-rsi-scope-decisions.md)、架构 v1 的 §4、§5.4、§6、§7、§11、§12 与[决策计划](../plans/2026-10-31-rsi-open-decisions.md)。

## 结论

### 论点

在这六个钉版快照中，未找到一套同时具备可路由的 ModelDescriptor、能力证据分级、价格版本、确定性路由与模型策略评测。DSH 证明 adapter 拥有 exact-route 事实与显式路由；Codex 与 Claude 证明目录和默认策略可以放在宿主，但会把价格、能力与可见性拆散；Agno 证明错误分类 fallback 的形状，但不能当作能力门禁；HiRoute 提供能力三态枚举形状、冻结报价与纯函数 route ledger，但 catalog 路径实际只产出两态，证据等级也未分级；RSIHub 证明 host broker 的未知成本闭包。

候选的 RSI v1 Model Gateway 是：自建版本化 ModelDescriptor 与 ModelRoute/ModelPolicy，把硬门（准入、能力、上下文、预算、数据与区域、审批与安全）与软排序（成本、延迟、质量、缓存亲和）分开；Kernel 只保留准入、预算、审批与策略版本的权威，Adapter 只提供 wire、认证、发现与 usage 事实，用户与 Plan 只做 pin、allowlist 与偏好。catalog 可见性、描述、rating、配置默认与提示词都不能当强制证明。

### 关键发现

1. **这六个钉版中未找到统一的 ModelDescriptor。**（code-confirmed）DSH 的 `LlmModelInfo` 只有 provider、id、name、description、inputModalities 五个字段，`LlmResolvedModelInfo` 追加 context、defaultMaxTokens、reasoning、systemPromptUpdate、toolUpdate（`packages/llm/llm/src/types.ts:348-359,428-439`）；Codex 的 `ModelInfo` 覆盖 slug、reasoning levels、visibility、priority、service tiers、upgrade、context、max_context、effective percent、auto compact、input modalities，但没有价格（`codex-rs/protocol/src/openai_models.rs:408-515`）；Claude 是 11 个模型在 firstParty/bedrock/vertex/foundry 四套 provider ID 的编译期表（`src/utils/model/configs.ts:9-99`）；Agno 的 `Model` dataclass 除 id/name/provider/model_type 外还有 system_prompt、instructions、tool_choice、cache_response/ttl/dir、retries、delay、backoff、retry_with_guidance 等字段，身份、重试、缓存与提示词混在同一对象，缺 context、price、evidence（`libs/agno/agno/models/base.py:133-187`）；HiRoute 把 ModelDefinitionV1、rating、offer、price_rates 拆成独立 slice（`crates/domain/src/compute/model_data.rs:12-106`）；RSIHub 没有 descriptor，provider/model 由 host handler 自持（`src/evolve/runtime/model_broker.py:21-41`）。六者都未把身份、能力证据、上下文、价格、质量与生命周期收进同一个可路由对象。

2. **能力三态枚举只在 HiRoute 出现，但 catalog 路径实际只产出两态；declared/probed/verified 阶梯是 RSI 自建。** HiRoute 的 `ReferenceCapabilityStateV1` 有 KnownSupported、KnownUnsupported、Unknown 三态，但 `model_reference_view` 只产出 KnownSupported 与 Unknown，审阅代码中没有 KnownUnsupported 的生产路径；catalog 的 false 只映射 Unknown 并标注 catalog_reference，`evidence_kind` 是自由文本 `String`，没有 declared/probed/verified 等级（`crates/domain/src/compute/ratings/reference.rs:8-18,37-53`）。DSH 的 inputModalities 缺失表示 unknown、显式省略才是 negative capability，但 adapter 声明没有 probe 分级；Codex 的 `ProviderCapabilities::default` 把 image_generation、web_search、external_web_access 置 true，未知 slug 兜底 272k context、95% effective、text+image；Claude 的 1M 与 fast 是硬编码谓词，`[1m]` 后缀优先于 `modelSupports1M`，另有 ant/first-party 的 `model-capabilities.json` 动态缓存可覆盖 max_input_tokens 与 max_tokens（`src/utils/model/modelCapabilities.ts:44-77`）；Agno 只有类级布尔。乐观兜底是共同失败模式。

3. **catalog 成员、picker 可见性与 supported_in_api 不是路由或执行证明，但 listed model 仍可能受 client-version 与 account gate 约束。** DSH 文档写 core resolution 与 streaming 接受未列出 id，只有 GUI 要求 catalog membership；但 account/API-key 路由对 listed model 有 `admit`、`refuseListedModel`、`CLIENT_UPGRADE_REQUIRED` 与 `MODEL_UNSUPPORTED`，client-version gate 在网络 I/O 前拒绝，只有未列出 id 才 passthrough（`packages/llm/llm-deepseek-account/README.md:30-36`、`packages/llm/llm-deepseek/README.md:121`）。Codex 的 `show_in_picker` 只由 visibility==List 决定，`get_model_info` 不检查 visibility 或 supported_in_api，隐藏模型仍可按 slug 使用；Claude 的 picker 过滤只影响展示，`isModelAllowed` 才在用户指定模型、`/model` 与 `validateModel` 处生效，空 availableModels 阻止所有用户指定模型，但内置默认模型仍然可用。真正可路由性来自 availability 与 policy gate，不是目录成员。

4. **上下文、价格与质量最多两两相邻，未把三者放进同一个版本化对象。** Codex 的 models.json 有 context_window、max_context_window、auto_compact_token_limit、effective_context_window_percent，但没有 price 键，成本来自后端 thread_usage 的 estimated/native USD micros；Claude 的 200k 与 1M 是上下文窗口，32k、64k、128k 是输出上限，不能都称上下文，且 `model-capabilities` 动态缓存可覆盖；HiRoute 的 capability bundle、rating snapshot、price snapshot 各为独立 slice；DSH 只有 context 与 token 测量；Agno 与 RSIHub 未找到 context 或价格对象。descriptor 的候选是以引用绑定 price_ref、quality_refs 与 tokenizer_profile，而不是把快照值复制进模型条目。

5. **重试不在同一层，错误分类跨实现分歧。** DSH 在 durable agent-step 边界重试，normal 模式默认 5 次、direct `ctx.llm.stream()` 始终单次；Codex 分 HTTP 请求层（默认 4 次、429 默认不重试、5xx 与 transport 重试）与流式响应层（默认 5 次），另有 feature-gated 的无上限连接重试；Claude 单循环默认 10 次；Agno 的 `Model.retries` 默认 0、guidance retry 默认 1；HiRoute 在冻结候选与 max_attempts/deadline 上执行；RSIHub 不重试。同一 429 在 Codex HTTP 层默认不重试、流层可重试，在 HiRoute 需 Quota 或 BindingOverload 标注才分类，在 Agno 统一归 rate limit。RSI 需要 canonical 错误码加 Adapter 映射加明确优先级，不能按 message 或单一 status 路由。

6. **上下文溢出与结构化输出失败不是普通重试。** 上下文溢出：DSH 压缩后授权重试，`maxOverflowRetries` 默认 1 且独立预算；Codex 把 ContextWindowExceeded 归为请求层不可重试，交给 previous-model compaction；Claude 先调 max_tokens，可用输出低于 FLOOR_OUTPUT_TOKENS=3000 即失败；Agno 先折叠再重试同模型再 fallback。结构化输出要分三层：wire 投影——DSH 的 subagent `structured_output` tool 加提示词（`packages/subagent/subagent/src/structured.ts:1-80`）、Claude 的 synthetic output tool、Codex 的 native output_schema、HiRoute 的 `structured_output.rs` 把 JSON Schema 投影到 `text.format` 与 `response_format`、Agno 的 provider 级布尔与 `response_format`；能力状态——本轮未找到统一的三态表达；失败与修复——Claude 默认 5 次修复上限，Codex 的 ResponseIncomplete 非重试，其余未找到统一契约。三者都必须作为独立失败类与有界修复预算。

7. **一般化的跨模型 fallback 只在这六个钉版中的 Agno 与 HiRoute 出现；Claude 与 Codex 只有窄条件或 compaction 特例。** Agno 的 `FallbackConfig` 分 on_error/on_rate_limit/on_context_overflow，非重试 4xx 不被 on_error 掩盖，但 fallback 列表没有 capability、价格或预算检查，粒度是整次 `model.response`（含内部工具循环）；HiRoute 的 `select_groups` 生成有序 group，候选先过 protocol/tool/reasoning/context/static-cost gate，再受 max_attempts 与 overall deadline 约束；Claude 默认在连续 3 次 529、主模型为特定 Opus 且提供 `--fallback-model` 时触发，另有 `FALLBACK_FOR_ALL_PRIMARY_MODELS` 与订阅/自定义模型分支；Codex 只有 compaction model fallback；DSH 与 RSIHub 未找到跨模型 fallback 实现证据。

8. **模型切换会改变安全与审批策略，不能只按能力等价替换。** Codex 的 `step_activation` 拒绝改变 admitted approval policy、auto review requirement、prefix-rule policy 或 cyber classification 的目标模型，并拒绝用 `used_fallback_model_metadata` 的模型作为切换目标（`codex-rs/core/src/session/step_activation.rs:38-110`）；Claude 在 firstParty 且 remap 开启时把 legacy Opus 4/4.1 静默替换成当前默认。fallback 与 pin 必须把 security_class/approval_profile 纳入 descriptor 与 ModelBinding，并在每次切换重新准入；候选协议里的 descriptor 组必须显式包含这两个字段。

9. **用量账本完整度差异大，HiRoute 的定价证据是可借先例。** DSH 的四桶互斥（input 只含未缓存输入、cache read/write 单列、reasoning 含在 output）并有 per-attempt turn usage 与 replay fold；HiRoute 的 `UsageAndCache` 每维是 `Option<u64>` 且带独立 provenance，另有 effective_cost_micros、cost_class、billable_tokens 与 cache_status，并在 attempt_started 冻结 `ExecutionPricingEvidenceV1`（含 usage_semantics、request_generation、quote、reference_quote、unknown_reason、attempt_execution_at_ms），因此「HiRoute 没有价格推导」不成立；RSIHub 的回执只有 total_tokens 与 float cost_usd，但 unaccounted 会阻断后续请求；Claude 按 model 聚合 input/output/cache/web search/costUSD；Codex 只有六字段 token 与 turn 级后端成本；Agno 在 response_usage 为 None 时直接 return，失败 attempt 的 usage 不进账。

10. **未知价格有三种策略，只有两种 fail-closed。** HiRoute 的 `TokenRateV1::Unknown{reason}` 与 `FrozenPriceQuoteV1` 带 generation_ref/digest/schedule/unknown_reasons，RSIHub 的 cost None 直接拒绝后续请求并阻止 budget closure；Claude 对未收录模型回退默认主循环模型价目并只打标记，仍输出具体 USD；Codex 的 turn cost 轮询 5 次失败即丢弃，omitted 结果被定义为 unavailable 而非 0；DSH 无价格模型；Agno 只有 provider 自报 cost 与 `ModelMetrics.cost`，没有本地 PriceBook。字段名对齐不能代替未知语义对齐。

11. **模型策略评测在这六个钉版中未找到实现证据；模型生命周期只是元数据或警告。** HiRoute 的 rating 是静态 snapshot，`ResolveModelRatingsV1` 只做 lookup，且 `PlannerCandidateFactsV1.overall_score_tenths` 把 Reference 与 Estimated 压成 Option<i32>；DSH benchmarks 是性能回归报警，不是通过依据；Codex 的 priority 是 picker 排序；Claude 的 description 是展示文本；未找到任何模型选择策略的 A/B、回放或 benchmark 实现证据。生命周期：Codex 的 retirement_at 是 informational，Claude 只给 deprecation warning 并在 firstParty 静默重映射，HiRoute 的 lifecycle 是自由文本且 planner 不读取，DSH、Agno 与 RSIHub 未找到实现证据。

12. **职责切分有清晰候选。**（inference）Kernel 只做准入、预算 reserve/settle、审批与策略版本审计；Gateway 做 descriptor 快照、路由、fallback、报价与回执；Adapter 提供 wire、认证、原生发现、tokenizer、usage 原始字段、错误映射与健康探测；用户与 Plan 只给 pin、allowlist、偏好与是否允许 fallback；RSI 只能提案 ModelPolicy 资产并走 Eval/Gate/Rollback，不得改 descriptor 与在途 Run。这是设计推断，不是参考实现的显式契约。

### 模型能力与路由矩阵

下表按十个维度对照六个钉版；「未找到」表示本轮未找到对应对象或实现证据，不表示上游没有。

| 维度 | DSH | Codex | Claude Code | Agno | HiRoute | RSIHub |
|---|---|---|---|---|---|---|
| 模型描述 | LlmModelInfo 五字段，catalog advisory；listed 受 account gate | ModelInfo 最宽，但无价格 | 11 个模型乘四套 provider ID 的编译期表 | Model dataclass 混身份、重试、缓存与提示词；无 context/price/evidence | ModelDefinitionV1 加独立 rating/offer/price slice | 无 descriptor，handler 自持 |
| 能力证据 | 声明；缺失等于未知 | 默认全 true；未知 slug 272k 兜底 | 硬编码谓词加动态缓存；[1m] 优先 | 类级布尔 | 三态枚举形状；catalog 路径只两态；evidence_kind 未分级 | 无 |
| 工具与结构化输出 | subagent structured_output 工具加提示词；无原生 response_format | native output_schema（strict）；ResponseIncomplete 非重试 | synthetic output tool 加 5 次修复；能力谓词门 | provider 级布尔加 response_format；无统一失败契约 | structured_output.rs wire 投影；无能力状态与失败契约 | 未找到 |
| 上下文与输出 | exact-route context 与 defaultMaxTokens | context/max_context/effective percent | 200k/1M 上下文；32k/64k/128k 输出上限 | 无对象 | context gate 与 unknown estimator | 无 |
| 价格 | 无 | 无本地价目；后端 USD micros | 本地 per-Mtok 常量，未知回退默认价 | provider 自报 cost，无本地 PriceBook | 四类费率整数 micros 加 FrozenPriceQuote 与 per-attempt 证据 | 无；handler 自报 float cost |
| 可见性与可选性 | catalog advisory；listed 有 client-version gate | picker 由 visibility；supported_in_api 只过滤 preset | allowlist 只过滤用户输入；默认模型可绕过 | 无 | catalog query 只读 reference | 无 |
| 路由 | 调用方显式 provider 加 model | priority、auth 过滤与 picker 默认；另有 approval review、memory extraction/consolidation 角色模型 | 订阅等级加配置优先级；teammate 硬编码默认 | 错误类型选表 | 纯函数 gate 后 rank，输出 frozen ledger | 无 |
| 回退 | 同 route retry | compaction 特例 | 529 特例加 fallback-model；有环境变量旁路 | on_error/on_rate_limit/on_context_overflow | route/group 顺序加 attempts/deadline | 不重试 |
| 用量 | 四桶互斥加 per-attempt | 六字段 token；turn 聚合 | per-model 聚合 ledger | 宽字段但 total 语义不一致；缺失 usage 丢弃 | 逐维 Option 加 provenance、billable tokens、cache status | total_tokens 加 cost_usd |
| 生命周期 | 无 | upgrade/retirement 元数据，不消费 | 硬编码 retirement date 加静默 remap | 无 | lifecycle 自由文本，无 gate | 无 |

### 参考实现矩阵

| 系统 | 描述与能力 | 路由与回退 | 成本与用量 | 模型策略评测 | 可借与不可借 |
|---|---|---|---|---|---|
| DSH 0.2.1-rc.5 | adapter 拥有的 exact-route 元数据，catalog advisory；listed 受 account/client-version gate | 调用方显式 provider/model；同 route 重试；无跨模型 fallback | 四桶 token 加 per-attempt；明确不是 billing record | 无 | 可借 exact-route 字段形状、错误码路由与 attempt 级计量；不可借 catalog advisory 的边界误读与四字符估算 |
| Codex 0.163.0 | 宽 ModelInfo 加 provider capabilities；未知乐观兜底；角色模型偏好 | priority/auth/visibility 选默认；双层 retry；仅 compaction fallback | 后端 USD micros；feature-gated 加权 token 预算；轮询失败丢弃 | 无 | 可借目录缓存分区与负向测试思路；不可借 272k 兜底、丢弃成本与 informational retirement |
| Claude Code 999.0.0-restored | 编译期模型表加硬编码能力谓词与动态缓存 | 订阅等级与配置优先级；529 特例；allowlist 只过滤用户输入；teammate 硬编码 | 本地 per-Mtok 常量；未知价目 fail-open；消息后检查 USD 预算 | 无 | 可借 allowlist 形状、账单先于产物；不可借默认价目、[1m] 信任与静默 remap |
| Agno 3.1.12 | provider 类层次加类级布尔；Model dataclass 混多种字段 | 错误类 fallback 列表；整次 response 重跑；无 gate | provider 自报 cost 与 ModelMetrics.cost；缺失 usage 静默丢弃 | eval suite 有 pass rate 与 p50/p95，但不是模型策略 A/B | 可借错误分类纪律与拒绝掩盖 4xx；不可借无门禁 fallback 与 None 丢弃 |
| HiRoute 0.3.1 | ModelDefinitionV1 加三态枚举形状与静态 rating | 纯函数 gate 后按 Manual/QualityFirst/CheapestWithRatingGuard 排序，输出 frozen ledger | 四类费率、Unknown(reason)、FrozenPriceQuote、per-attempt ExecutionPricingEvidence、整数 micros | 无；rating 是静态 snapshot | 可借 gate 顺序、冻结报价、usage semantics 与 reason ledger；不可借 network/health 自适应 |
| RSIHub d655429 | host-owned broker，无 descriptor | handler 自持 provider/model；不重试 | 每请求 receipt；unaccounted 与 unpriced 阻断 budget closure | EvaluationContractV1 绑定 model_identity，但不含 revision/价格/tokenizer | 可借未知成本闭包与 request digest 幂等；不可借单桶 total 与 float cost |

### 对 RSI v1 的候选协议

以下全部是候选，不是决定；字段名与事件名需 ADR 冻结，并与 v1 draft 与决策计划保持一致。对 §4、§5.4、§6.2、§11、§12、§14 的改动都是建议，不能由研究稿直接替代架构文档。

**ModelDescriptorV1。** 不可变、内容寻址、按 revision 发布。identity 组含 model_id、provider_id、adapter_id/version、endpoint_profile_ref、upstream_model_id、upstream_revision_kind（pinned_snapshot、dated_alias、floating_alias）、family_id、descriptor_revision 与 descriptor_digest；display_name 与 description 只做展示，不参与 gate。

capabilities 组是能力数组：capability_id、version、state（supported、unsupported、unknown）、evidence（declared、probed、verified、observed）、evidence_ref、checked_at、expires_at 与 conditions；capability 必须是枚举并版本化，不能是自由文本。declared/probed/verified 阶梯是 RSI 自建，不归因于 HiRoute。

capacity 组含 context_window（max_input_tokens、max_combined_tokens、effective_input_tokens、counting_basis、headroom_tokens）、max_output（default_tokens、max_tokens）与 tokenizer_profile（id、revision、encoding、message_overhead_tokens、tool_schema_overhead_tokens、cjk_calibration_factor、calibration_corpus_digest、error_bound、calibrated_at、status）。

economics 组含 price_ref（唯一价格权威，引用版本化 PriceBook 条目）、quality_refs（task_class、证据类型、rating 或 EvalContract 结果）、currency、region、valuation_kind、trust_tier（official、verified、community、local）、rate_limits（concurrency、rpm、tpm、scope、source、checked_at）与 latency_ref。不要同时内联四类费率与 price_ref，避免双写价格。

security 组含 security_class 与 approval_profile_ref，用于 fallback 与 pin 的重新准入。availability 组含 regions、plans、api_surface、picker_visible、user_selectable、routable、release_channel、client_precondition、checked_at 与 expires_at；三个可见性状态必须分开。lifecycle 组含 lifecycle_state（active、preview、deprecated、retired）与 deprecation（announced_at、retirement_at、replacement_model_ref、migration_eval_ref、pin_policy）。每个 routing-relevant fact 带 provenance 与 freshness；硬要求必须 supported 且证据不低于 probed，安全、数据边界与计费相关建议 verified；unknown 在硬要求下 fail-closed，catalog 或 README 的 false 只能记 unknown，只有显式省略才是 negative capability。

**PriceBook。** 版本化价格表，字段含 price_generation_id、digest、currency、region、valuation_kind、四类费率（input_uncached、output、cache_read、cache_write）、schedule、effective_from/to、source（official、contract、invoice、estimate）与 unknown_reasons；ModelDescriptor 只引用 price_ref，不复制费率。M1 若要做 cost reserve/settle，需要最小 PriceBook；否则 M1 只结算 token 与 wall，cost 留到 M3。

**ModelRouteV1 与 ModelPolicy。** route 字段含 route_id、route_revision、policy_digest、input_digest 与 route_digest；requirements 含 step_kind、role、purpose、required_capabilities（带 min evidence）、context_demand（estimated input 加 requested output 加 headroom 加 tokenizer_profile_ref）、cost_policy 与 ceiling（currency 加 price_generation_id）、latency_ceiling、quality_floor 与 task_class、data_class 与 allowed_regions、approval_class、security_class、modality、tool_schema_digest 与 structured_output_schema_ref。

硬门顺序固定：admissibility（policy epoch、trust_tier、allowlist 与 deny、entitlement、availability）→ pin 兼容 → capability 加 protocol/tool schema/reasoning → context fit（estimated input 加 requested_output 加 headroom 不超过 effective_input_tokens）→ price 与 budget → data class/region/approval/security_class → quality floor。quality floor 只在存在 matching task_class 的证据时启用；unknown quality 记 UNVERIFIED 并不 deny，除非策略显式把该 task_class 的 quality 设为 hard requirement。任一硬门 deny 即 no_match deny，不能被 allow、重试或 fallback 翻回；软排序只用 quality（证据类型与 task_class 匹配时）、cost、latency p95/TTFT、cache affinity 与 provider priority（priority 必须有来源、版本与证据等级），最后用 descriptor_id 做确定性 tie-break，未知 quality 或 latency 不参与排序，除非策略显式允许。

**FrozenRouteLedger。** 每次路由输出 frozen ledger：candidates（declared order、exclusion code、ranking reason、tie-break）、input_digest、policy_digest、route_digest 与 generated_at；同 digest 与同输入必须得到同 ledger。这是从 HiRoute 的 frozen candidate ledger 借来的核心机制，不是可选日志。

**FallbackChainV1。** 字段含 chain_id、policy_version、applies_to（step_kind、role、task_class）、triggers[]、candidates[]、capability_floor、budget（cost_micros_max、currency、price_generation_id、attempts_max、deadline_ms）、commit_policy、approval_ref 与 disclosure_level；每个候选是完整 ModelBinding（provider_route、model_id、model_revision、endpoint_digest、protocol_profile、credential_ref、price_version、tokenizer_profile_ref、capability_evidence、context_window、max_output、data_class、security_class、approval_profile）。

触发分类候选：同 binding 有界重试 CONNECT、TRANSPORT、IDLE_TIMEOUT、HTTP_5XX、EMPTY_RESPONSE、未提交的 STREAM_DISCONNECT 与有 Retry-After 且在预算内的 RATE_LIMIT；切换候选 RATE_LIMIT 重试耗尽、QUOTA、SERVER_OVERLOADED、CONTEXT_OVERFLOW 压缩后仍超、CAPABILITY_MISMATCH 与 MODEL_UNAVAILABLE_OR_RETIRED；必须失败 AUTH_INVALID、INVALID_REQUEST_OR_SCHEMA、CONTENT_POLICY_OR_SAFETY、BUDGET_EXHAUSTED、APPROVAL_MISSING、POST_COMMIT、CANCELLED、结构化修复耗尽与 CAPABILITY_FLOOR_VIOLATION。fallback 是同一 Step 内的新 Attempt（attempt_kind=model_fallback，parent_attempt_id 指向失败 attempt），不是新 Step 或新 Run；每次切换重跑全部硬门并写事件披露。

**ModelUsageReceipt 与 CostLedgerEntry。** 两本账，以 call_id 与 attempt_ordinal 关联。ModelUsageReceipt 记录 usage 事实与估算来源：provider、model_id、model_revision、route_binding_digest、usage_semantics（frame_kind、input_meaning、output_meaning、cache_buckets_exclusive）、tokens（input_uncached、output、cache_read、cache_write、reasoning、provider_total）、source（provider_usage、adapter_estimate、local_tokenizer）、usage_status（complete、partial、unknown）、provider_request_id、raw_usage_sha256、ttft_ms 与 duration_ms。CostLedgerEntry 记录价格推导：price_generation_id 与 digest、price_version、currency、valuation_kind、billing_unit、四类 rates（Known 或 Unknown(reason)）、applied_override_refs 与 schedule、amount_micros、coverage、missing_reasons、cost_source（frozen_quote、provider_reported、estimated）、confidence 与 status（reserved、settled、unaccounted）。术语统一为 ModelUsageReceipt，不再同时使用 UsageReceipt。

预算接法：派发前按 tokenizer_profile 估算 prompt 加 max_output 上界，reserve token 与 cost；每次 attempt（含重试与 fallback）独立 reserve 与 settle；实际超预留时结算实际值并写 budget_overrun；usage 或价格 unknown 时保持 unaccounted，该层不得 closed，后续 paid 派发默认拒绝。Gateway 只发 usage 与 cost 事件，Kernel 是预算表唯一写者，沿用[内核轮](2026-11-01-kernel-scheduler-control-plane.md)的四层台账与 enforced_by。

**事件族。** 除 model/attempt_started、model/attempt_finished、model/fallback_selected、model/fallback_exhausted、model/lifecycle_changed 外，候选增加 model/usage_recorded、model/cost_reserved、model/cost_settled、model/cost_unaccounted，并给出 ModelUsageReceipt 与 CostLedgerEntry 投影；无这些事件，两本账与 Kernel 预算表无法闭合。

**按 Step kind 分派。** model Step 走完整 ModelRoute；agent Step 的内部子 Agent 走同一 Gateway，外部 Host Adapter 的模型选择不可见时只记录 host 声明并把 usage 标 unknown 或 partial；eval Step 的 judge 模型必须 pin 并进 EvalContract；planner、compaction、session-title、approval review、memory extraction/consolidation 用 role 与 purpose 走独立 ModelPolicy，purpose 只作 attribution，不是自动路由；workflow Step 自身不直接建模型绑定，由子 Step 继承分派；tool 与 human Step 不经模型网关。

**Adapter 边界。** Adapter manifest 增加 model descriptor 与 usage semantics 的声明字段、capability probe 入口与错误码映射表；Adapter 只能提供 discovery、exact-route facts、tokenizer 与原始 usage，不能声明价格、质量或审批权威；Adapter 可转报 provider-reported cost，但只能作为 quote/usage 事实并带 trust 标记，不能作为 PriceBook 权威；Adapter 返回的 usage 至少标 self_reported，并与 provider 账单或独立查询对账。

**模型策略评测。** ModelPolicy 是 Runtime Policy 资产，manifest 含 route_rules、fallback_chain、model_pins、role_assignments、cost_ceiling、latency_ceiling、provider_allowlist 与 policy_version。EvalContract 增加 model_binding（provider、model_id、resolved revision/alias、endpoint_digest、api_protocol、price_version、tokenizer_profile_hash、capability_snapshot_digest、judge_binding、instrument_binding）与 binding_digest，并增加正交的 eval_validity（VALID、STALE、SUPERSEDED、INVALIDATED）与 reason；四层词表是 task verdict（PASS/FAIL/UNVERIFIED）、eval outcome（SCORED/UNSCORED）、trial outcome（completed/invalid/infrastructure）、candidate verdict（accept/reject/needs-more-evidence），与 v1 §6.2 和 P0 轮一致。

评测端点至少含 task success、cost/success、p95 TTFT 与完成延迟、fallback/retry/cache/refusal/UNSCORED 率、capability mismatch 与 denial；n=10 只作方向性结论，按 [P0 轮](2026-11-01-p0-protocols.md)的 MDE 纪律报告，不报告统计显著。task model policy 是普通 RSI 候选；RSI instrument model 与 judge model 是评测仪器，变更走独立 re-baseline，不能由被评测的 Proposal 修改。模型 revision、别名目标、价格、provider 漂移、judge 与 prompt 变化都按影响面触发分级重评，旧 PASS 自动标 STALE，不能作为 gate 证据。

**v1 修订候选（建议，不是研究稿可替代的规格）。** §5.4 建议分层职责句，新增 ModelDescriptor、ModelRoute 与 ModelPolicy、Call/Attempt 与 PriceBook/UsageReceipt、可见性不等于可路由、生命周期与弃用、与 §4 的分工。§4 的能力注册表与 Gateway descriptor 的权威边界需要 ADR：候选是 Kernel 只持 capability taxonomy、requirement schema 与 policy index，模型 exact facts 的权威是 Gateway descriptor snapshot，避免双写。§12 建议新增上述 model/* 事件、ModelUsageReceipt 投影与模型响应 Artifact（重放读取 Artifact，不重新调用模型）。§6.2 建议增加 model_binding 与 eval_validity。§11 补 provider allowlist、数据区域与模型 egress 边界；模型 API 是否走独立 Model Gateway、是否不计入工具 egress，需要安全评审。§14 建议 M1 单 provider、pinned model、exact descriptor、receipt/retry/settle；跨 provider fallback 与模型策略评测放 M3/M4。§16 增加 model identity/alias resolution、capability probe 与模型弃用迁移 ADR。

**里程碑映射。** M0 只在 Adapter Protocol manifest 预留 kind=model、descriptor schema_version、PriceBook 最小 schema 与 model/* 事件类型；M1 单 provider、pinned model、exact descriptor、streaming、tool calling、context preflight、usage receipt、transient retry、token/wall settle，以及最小 PriceBook 后的 cost reserve/settle；若 M1 不做 PriceBook，则 cost settle 推到 M3，不能只写「budget settle」而不定义价格来源。M2 EvalContract 绑定被测模型、judge 模型与 price version，外部 Host 模型用量不可见时标 unknown 或 partial；M3 完整 descriptor、PriceBook、route policy、fallback、deprecation 与策略评测；M4 之后多 provider 动态路由属于 future research，learned router 不放进 v1 里程碑。

### 避免

- 不把 catalog 成员、picker 可见性、description、editorial priority、rating 分数、config 默认与 adapter 自报 usage/cost 当强制证明；只有带 evidence_ref 的 probe、negative canary 或 EvalContract 结果能进硬门。
- 不照搬 Codex 的 272k/text+image 未知兜底、Claude 的 `[1m]` 信任与 legacy Opus 静默重映射；未知模型必须显式 unknown，退役模型必须 fail-closed。
- 不把 Claude 的默认价目 fail-open、Codex 的轮询丢弃与 Agno 的 usage 缺失静默跳过当成本处理；未知价格与未知用量都不得写成 0。
- 不把 Agno 的错误类 fallback 当安全回退；fallback 候选必须重跑全部硬门，安全策略拒绝不得通过 fallback 规避。
- 不把「丢弃失败 attempt 的 assistant 与 tool 消息」当「没有外部副作用」；模型输出的 tool call 在 attempt 完成前一律不执行，post-commit 失败不自动重试。
- 不把 plan 时的 cost gate 当 attempt 级 reserve/settle；不把 provider 余额或订阅额度当单次调用成本。
- 不把模型策略评测与 harness 评测混在一臂；模型变化不能被记成 harness 改进，harness 变化也不能被记成模型升级。
- 不把 judge 或 instrument 模型变更交给被评测 Proposal；不把 vendor benchmark 或 rating 当 gate。
- 不把「未找到实现证据」写成「没有实现」，也不把本文候选协议写成已定决策。
- 不把 rate limit 当纯网络错误：429 与 529 要区分 quota、binding overload 与临时容量，否则会把供应商配额问题重试成成本问题。
- 不把 picker 默认排序或 priority 当质量证据；用户可见的默认模型只是配置默认。

### 开放问题

1. ModelDescriptor 的 canonical 序列化与 digest 范围：用 RFC 8785 JCS、deterministic CBOR 还是自定义；display-only 字段与 provenance 是否进入 semantic_digest；字段级证据如何做增量 revision。
2. 能力证据的最低门槛：哪些能力可 declared-only（例如 text input），哪些必须 probed 或 verified（tool calling、structured output、vision、prompt cache）；probe 的成本、频率、缓存与失效窗口如何定。
3. context_window 的权威口径：provider 声明、tokenizer preflight 与 negative canary 谁优先；max_combined 与 max_input 如何换算；未校准 tokenizer 的保守因子取多少。
4. PriceBook 的权威来源与治理：provider 官方价、客户合同、发票对账与用户覆盖谁优先；多币种、税率、折扣、区域差价与长上下文/批处理档位如何表达；cache 费率未知时如何计算付费上界。
5. 路由策略引擎的归属：Kernel 内的确定性 policy engine 还是 Gateway 持有的 Runtime Policy 资产；同一 policy_digest 与同一输入是否必须得到同一 ledger；时钟、观测 freshness 与 provider 健康如何进入 digest 而不破坏确定性。
6. latency 与 quality 观测的窗口、样本量、冷启动与尾部分布如何处理；观测是否允许进入 route digest；生产观测回灌是否会造成模型自我强化；未知 latency 能否用于硬 SLO。
7. quality rating 的 scale、task_class 分层与校准方式；vendor benchmark、RSI EvalContract 与生产成功率如何分开记账；n=10 时哪些 quality floor 可以启用。
8. pin 与 alias 语义：Plan pin 是否允许 fallback；alias 在何时解析并冻结；模型 revision 变化是否自动使已有 Run 失效；pinned 模型退役是 fail closed 还是按策略显式切换。
9. fallback 的披露与批准：自动 fallback 改变成本、数据区域或 security_class 时是否必须重新审批；fallback 是同一 Attempt 的 route change 还是新 Attempt；与 Step retry、budget settle、result_unknown 的账本关系如何定义。
10. 同一上游模型经不同 provider 或 gateway 的身份与定价：model_id 是否跨 provider 唯一；capability、price 与 usage 是否必须按 route 绑定；prompt cache 能否跨 route 复用。
11. 本地模型与零价格：price=0 应表达为 Known zero 还是 Unknown；本地推理是否纳入 Model Gateway；若纳入，与 §15 不做推理服务的边界如何写。
12. 模型策略应归入 v1 §7 的 Runtime Policy 还是单列资产类型；role_assignments 覆盖 planner、executor、judge、compaction、session-title、approval review、memory extraction/consolidation 时，如何避免互相混淆。
13. 多模态与文件输入的能力与计费：image 与 file token 如何计价；provider 视觉 token 与 `imageRequestPricing` 如何进入 PriceBook；structured output 用原生 JSON schema 还是工具模拟，三态能力如何表示。
14. rate limit 与并发：descriptor 的 rate_limits 是 provider 声明还是 probe 结果；与 Kernel concurrency_slots 的 reserve/release 如何衔接；per-provider 并发配额如何跨 Run 共享。
15. RSI 对 ModelPolicy 的权限：哪些路由、排序与 fallback 字段可被 RSI 自动改；Gate 等级与回滚粒度；在途 Run 是否固定 policy_digest；descriptor、价格与证据是否完全禁止 RSI 修改。
16. provider priority 的归属：写在 descriptor、policy 还是独立排序表；如何携带来源、版本与证据等级，避免 editorial priority 被误当质量。

### 证据缺口

- 静态阅读六个钉版快照，未运行任何克隆代码，未做故障注入；重试成功率、fallback 收益与模型策略评测效果都没有实测基线。
- 「未找到实现证据」只表示本轮审阅的克隆与文档中没有，不表示上游或托管版没有实现；Codex 未消费的 minimal_client_version 与 available_in_plans 不代表服务端不按 client_version 过滤。
- HiRoute 的三态能力只覆盖 tool、vision、streaming；context 与 max_output 是 `Option<u64>`，native reasoning 另有独立 capability 对象；Verified 只覆盖单模型文本测试（`crates/application-api/src/model_connections.rs:371-391`），不覆盖 tool calling 或 structured output。
- Claude Code 是 999.0.0-restored 还原构建；`maxBudgetUsd` 的 CLI 约束是 only --print，交互模式没有等价的金额预算证据；modelCapabilities 的动态缓存未做行为矩阵。
- Codex 的 turn cost 丢账与 150 秒、5 次轮询是当前实现常量，不是 RSI 阈值；服务端 turn-costs 的计算口径未审阅。
- 六套参考实现都没有 RSI 形状的 per-attempt ModelUsageReceipt 与模型策略 A/B；DSH 与 HiRoute 有 attempt 级 token 或 usage 事实，HiRoute 还有 per-attempt 价格证据，但没有统一 token+price 账本与 reserve/settle。
- 价格常量、rating 与 benchmark 都是文档值或静态快照，不是发票；任何 cost/success 结论都需要 RSI 自己的价格版本与对账。
- 模型响应 Artifact 的存储成本、raw usage 的隐私边界与模型调用 trace 的保留期未评估。
- 多模态与文件输入的 token 计价、structured output 的原生 JSON schema 与工具模拟差异、tool_choice 与 stop 的能力枚举仍未闭合。
- 外部 Host Adapter 的模型可见性未知：能否要求宿主导出 request envelope、model id、usage 与 provider request id，直接决定 receipt 记 complete 还是 partial。
- prompt cache 的记账与路由未闭合：cache read/write 的四类费率如何进入成本、cache hit 能否作为排序软约束、跨模型 cache 失效如何归因，本轮六套都没有完整实现。
- 价格的多币种、区域差价、税率、折扣与长上下文/批处理档位如何表达，没有参考实现给出可审计的完整口径；HiRoute 只提供 source-scoped 的本地快照。
- RSIHub 的 `EvaluationContractV1.fixed_identity()` 只投影 evaluator fingerprint、task_set_hash 与 runtime_fingerprint，不含 model_identity；模型变化不一定使跨代评测身份失效，这一风险未闭合。
- 角色模型分配证据只在 Codex、Claude 与 DSH 的局部分支出现；没有一套把它作为可评测策略对象。

## 证据与出处

下表路径相对 RSI 仓根；同一单元格内后续路径沿用首个路径的项目，RSI 文档用相对链接。

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| 六个钉版未找到统一 ModelDescriptor，价格/质量/生命周期最多是旁表 | DSH `references/deepseek-harness-0.2.1-rc.5/packages/llm/llm/src/types.ts:348-359,428-439`；Codex `references/codex-0.163.0/codex-rs/protocol/src/openai_models.rs:408-515`；Claude `references/claude-code-999.0.0-restored/src/utils/model/configs.ts:9-99`；Agno `references/agno-3.1.12/libs/agno/agno/models/base.py:133-187`；HiRoute `references/HiRoute-0.3.1/crates/domain/src/compute/model_data.rs:12-106`；RSIHub `references/RSIHub-d655429/src/evolve/runtime/model_broker.py:21-41` | code-confirmed |
| HiRoute 三态枚举形状、catalog 两态与未分级 evidence_kind | HiRoute `crates/domain/src/compute/ratings/reference.rs:8-18,37-53`；DSH `packages/llm/llm/src/types.ts:343-358` | code-confirmed |
| Codex 未知 slug 272k/text+image 兜底；ProviderCapabilities 默认全 true | Codex `codex-rs/models-manager/src/model_info.rs:97-149`；`codex-rs/model-provider/src/capabilities.rs:19-53` | code-confirmed |
| picker 可见性与 supported_in_api 不约束执行；隐藏模型仍可按 slug 使用 | Codex `codex-rs/protocol/src/openai_models.rs:982,1025-1029`；`codex-rs/models-manager/src/manager.rs:462-480`；Claude `src/utils/model/model.ts:72-75`、`src/utils/model/modelAllowlist.ts:100-108` | code-confirmed |
| DSH listed model 受 account/client-version gate，unlisted passthrough | DSH `packages/llm/llm-deepseek-account/README.md:30-36`、`packages/llm/llm-deepseek/README.md:121` | doc-confirmed |
| 上下文与输出、价格分离；Claude 32k/64k/128k 是输出上限 | Codex `codex-rs/models-manager/models.json:1-45`；`codex-rs/backend-client/src/client/thread_usage.rs:13-37`；Claude `src/utils/context.ts:149-210`、`src/utils/modelCost.ts:27-87` | code-confirmed |
| 重试分层与错误分类分歧 | DSH `packages/llm/llm-retry/README.md:12,72,131-135`、`packages/llm/llm/src/retry-policy.ts:14-24`；Codex `codex-rs/model-provider-info/src/lib.rs:454-460,499-509`、`codex-rs/protocol/src/error.rs:410-456`；Claude `src/services/api/withRetry.ts:52-55,326-351`；Agno `libs/agno/agno/models/base.py:176-187`、`libs/agno/agno/exceptions.py:133-158`；HiRoute `crates/gateway/src/attempt_outcome/mod.rs:205-235`；RSIHub `src/evolve/runtime/model_bridge.py:62-72` | code-confirmed |
| 上下文溢出与结构化输出是独立失败类；HiRoute 有 wire 投影 | DSH `packages/compaction/compaction-basic/README.md:74,113`、`packages/subagent/subagent/src/structured.ts:1-80`；Codex `codex-rs/protocol/src/error.rs:421,428`、`codex-rs/core/src/client_common.rs:36-52`；Claude `src/services/api/withRetry.ts:388-425`、`src/QueryEngine.ts:1004-1044`；Agno `libs/agno/agno/models/fallback.py:219-227`；HiRoute `crates/gateway/src/adapters/structured_output.rs:1-55` | code-confirmed |
| 一般化跨模型 fallback 只在 Agno 与 HiRoute；Claude/Codex 窄条件 | Agno `libs/agno/agno/models/fallback.py:22-46,121-156,203-242`；HiRoute `crates/gateway/src/planner.rs:750-885`、`crates/gateway/src/planning/eligibility.rs:19-45`；Claude `src/services/api/withRetry.ts:326-351`；Codex `codex-rs/core/src/compact_model_fallback.rs:10-33` | code-confirmed |
| 模型切换改变审批策略；Claude 静默 remap | Codex `codex-rs/core/src/session/step_activation.rs:38-110`；Claude `src/utils/model/model.ts:472-483,538-554` | code-confirmed |
| 用量账本差异：四桶互斥、逐维 provenance、per-attempt 价格证据、unaccounted | DSH `packages/llm/llm/src/types.ts:167-189`、`packages/llm/token-meter/src/usage-projection.ts:110-125`；HiRoute `crates/gateway/src/observation/schema.rs:202-220`、`crates/domain/src/observation/pricing.rs:10-20,49-54`；Claude `src/cost-tracker.ts:258-276`；Agno `libs/agno/agno/metrics.py:632-645`；RSIHub `src/evolve/runtime/model_broker.py:131-177` | code-confirmed |
| 未知价格的多种策略 | HiRoute `crates/domain/src/compute/source_price/mod.rs:57-170,242-286`；RSIHub `src/evolve/runtime/model_broker.py:67-72,111-119`；Claude `src/utils/modelCost.ts:144-173`；Codex `codex-rs/app-server/src/turn_cost_worker.rs:470-527`、`codex-rs/backend-client/src/client/thread_usage.rs:71` | code-confirmed |
| 静态 rating 不是路由权威；planner 纯函数 | HiRoute `crates/domain/src/compute/ratings/mod.rs:1-2,77-118`、`crates/gateway/src/planning/types.rs:275-298,459-476`、`crates/gateway/src/planner.rs:1-5` | code-confirmed |
| 生命周期只有元数据或警告；DSH benchmarks 是报警 | Codex `codex-rs/protocol/src/openai_models.rs:810-823`、`codex-rs/models-manager/models.json:757-763`；Claude `src/utils/model/deprecation.ts:33-61,88-101`；HiRoute `crates/domain/src/compute/model_metadata.rs:245-283`；DSH `docs/defensive-patterns/general.zh.md:184` | code-confirmed 与 doc-confirmed |
| 模型策略评测未找到实现证据；RSIHub 只绑定 model_identity | RSIHub `src/evolve/evaluation/contract.py:71-132,249-253`；Agno `libs/agno/agno/eval/agent_as_judge.py:66-150` | code-confirmed 与未找到实现证据 |
| v1 的 §4、§5.4、§6、§12 只有职责句与字段名 | [架构 v1](../plans/2026-11-01-rsi-architecture-v1.md):92-94,118-120,146-155,178,229-234 | RSI 文档 |

## 适用边界

- 本文基于 6 个参考实现与 RSI 文档的静态阅读；未运行克隆代码，未做故障注入、provider 漂移测试或模型策略 A/B。
- 版本钉在任务所列发行版与 commit；Claude Code 是 999.0.0-restored 还原构建，其路径与行为不等于某个发行版的逐行事实。
- 「未找到实现证据」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 结论适用于本地优先、SQLite 单写者加 CAS、单 provider 起步的 RSI v1；多 provider 动态路由、多租户、发票对账与多模态计价不在本轮证据范围。
- 文中 ModelDescriptor、ModelRoute、ModelPolicy、FallbackChain、ModelUsageReceipt、CostLedgerEntry、PriceBook、eval_validity 与事件名均为候选；v1 仍是 draft，字段、digest 范围与策略权限需 ADR 与决策计划定稿。
- 新术语（ModelDescriptor、ModelRoute、ModelPolicy、FallbackChain、ModelUsageReceipt、CostLedgerEntry、PriceBook、eval_validity）应在定稿时登记[术语表](../GLOSSARY.md)，避免与 Artifact、Asset 与 Runtime Policy 混用。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../references/SOURCES.md)；本文只引用机制，不复制代码。