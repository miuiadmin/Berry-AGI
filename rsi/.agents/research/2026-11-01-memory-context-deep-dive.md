# 长程记忆与上下文管理：写入、检索、巩固与宿主边界

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：基于三个宿主、六个记忆系统、两个参照实现与一个基准的只读审阅，给出 ORSI v1 Memory 与 Context Engine 的自建、委托与评测边界；本文是调研结论，不是已定决策。

## 问题

ORSI 在 2026-11-01 已扩展为「完整 Agent runtime + RSI 改进层」，Memory 与 Context Engine 都进入 v1 范围，但 [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) 只给了职责句与字段清单。本文回答四个工程问题：

1. 跨会话记忆的写入、检索、巩固、遗忘，哪些语义必须自建，哪些可委托宿主或 Adapter？
2. 单次请求的上下文如何生成候选、排序、裁剪、注入、停止与归因？
3. 参考实现里哪些是可复用构件，哪些只是产品默认值或默认关闭的实验？
4. 现有基准能证明什么，ORSI 应如何分层评测记忆与上下文？

## 方法与来源

- 编排：Workflow 运行四个并行分析视角（写入治理、读取与上下文组装、长程巩固与跨 Agent 迁移、评测与证据），再由一个综合作者合并，最后红队核对 locator 与越界映射。
- 宿主：Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5。
- 记忆系统：HL-Mem 1.1.7、EverOS 1.5.1、MemOS 2.0.34、HyperMem 15c7009、Hindsight 1.1.0、EverMe 0.33.14；Memorax 0.1.21 与 EverMind 插件 3318dc1 作参照实现；基准 EverMemBench e10b3d5。版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- 纪律：只读，未运行任何克隆仓库的代码，未安装依赖，未执行脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed（file:line）、doc-confirmed（README 或 docs 章节）、benchmark（基准说明与评测代码）、article-only、practitioner、inference；未找到实现证据时如实标注，不写「没有实现」。
- 去重：写权阶梯与证据准入的既有结论见 [RSI 深度研究](2026-11-01-rsi-deep-dive.md) 关键发现 6；Inline 与 Spill、Chain of Recall 的既有批评见 [Super-agent 架构调研](2026-11-01-deepseek-super-agent-architecture.md)。本文只引用并补本轮新增：去重、冲突案卷、版本与审计、删除闭包、上下文组装与评测。
- ORSI 基线：[GLOSSARY](../GLOSSARY.md)、[范围决策](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)、[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §5.3、§6、§7、§12、[决策计划](../plans/2026-10-31-orsi-open-decisions.md) 决策 #10。
- 全文严格区分两件事：记忆是跨会话的长期语义资产；上下文是单次请求窗口内的组装结果。

## 结论

### Thesis

Memory 与 Context Engine 的边界按「事实源—资产—投影」划分：记忆以不可变事件与原始轨迹为证据，由确定性内核单事务提交，是跨会话资产；上下文是单次请求内按 token 预算组装的类型化块投影，可由 ContextSnapshot 重放。宿主只提供 transcript、rollout 或 session log、turn 边界与注入面；宿主压缩摘要只能作降级线索，不能作记忆证据。参考实现没有可直接继承的产品默认值，只有可验证构件与调参起点；评测必须分检索、治理、任务、上下文四层，现有基准只能作外部参照。

在候选协议里，记忆记录有 evidence、valid time、status 与 partition，跨会话存活；上下文块有 token estimate、priority、truncatable 与 render hint，只活在一次请求或一个 ContextSnapshot 里。把工作状态写进记忆会污染检索与生命周期，把摘要当证据会丢掉原始事件。

### 关键发现

1. **记忆读取没有可移植的宿主服务，而且三家默认状态都被 feature gate 或配置限制。** Claude Code 默认只加载 `MEMORY.md` 索引；按文件名与 description 选记忆的 Sonnet 选择器受 `tengu_moth_copse` 控制，默认 false（`claude-code-999.0.0-restored/src/utils/attachments.ts:2361-2370`、`src/utils/claudemd.ts:979-989`）；`MEMORY.md` 有 200 行与 25,000 字节双上限，扫描上限 200 个文件、每轮 5 条、每文件 4 KB、每会话 60 KB（`src/memdir/memdir.ts:34-38`、`src/memdir/memoryScan.ts:21-22`、`src/utils/attachments.ts:269-289`）；更老的记忆不会被选择器自动选中，grep 兜底受 `tengu_coral_fern` 控制。Codex 的记忆 feature 是 `Feature::MemoryTool`，默认 false（`codex-0.163.0/codex-rs/features/src/lib.rs:1280-1284`）；`use_memories=true` 与 `generate_memories=true` 只在 feature 开启后生效（`codex-rs/config/src/types.rs:383`）；`memory_summary` 上限 2,500 token（`codex-rs/ext/memories/src/lib.rs:16`），V2 分片上限 8,900 字节（`codex-rs/ext/memories/src/extension.rs:82`），专用 memory 工具默认不挂载。DSH 只有 SQLite FTS5 字面检索，长期记忆靠第三方 MCP（`deepseek-harness-0.2.1-rc.5/packages/session-query/session-query-sqlite/README.md:43-63`）。三者的检索单元、排序与预算互不兼容，ORSI 不能把候选生成与排序委托给宿主。

2. **写权与证据准入已有结论；本轮新增的缺口是去重、冲突案卷、版本与审计、删除闭包。** 写权阶梯与 `admit_claim` 的 quote、数字、 secret 检查见 [RSI 深度研究](2026-11-01-rsi-deep-dive.md) 关键发现 6，不在这里重复。本轮补到：HL-Mem 的冲突是案卷制，一个开放案卷独占候选，只有窄的确定性 L0 规则可改 Claim（`hl_mem-1.1.7/src/hl_mem/domain/governance.py:236-302`、`src/hl_mem/workers/auto_resolve_conflicts.py:304-313`）；删除先写 tombstone，闭包覆盖 claim、专属证据、关系、冲突、派生引用与无引用事件（`src/hl_mem/application/deletion.py:27-34`）；restore 先 replay tombstone 再原子替换（`src/hl_mem/application/restore.py:14-40`）。EverOS 给的是 markdown 可重建真相与软归档，本仓未找到确定性准入、quote 校验或写入去重的实现证据（`everos-1.5.1/docs/how-memory-works.md:105-147`）。MemOS 有 history 与 version 结构，但 `reorganize` 默认 false，冲突回退按 updated_at 硬删旧节点（`memos-2.0.34/src/memos/configs/memory.py:175`、`src/memos/memories/textual/tree_text_memory/organize/handler.py:114-146`）。EverMe 只是客户端，服务端治理不可审（`everme-0.33.14/plugins/agent-sdk/src/client.js:268-275`）。v1 §7 的 envelope 仍是字段清单，缺准入函数、去重语义、冲突案卷、审计事件与墓碑闭包（`../plans/2026-11-01-orsi-architecture-v1.md:168-176`）。

3. **来源与分区必须拆成独立轴；v1 的 `write_grant` 混写了写权限与来源等级。** HL-Mem 的 `origin_class` 与 `session_kind` 由宿主或工具的结构化元数据推导，聚合取最保守值；受限来源被降为 `source_authority=low`、`assertion_kind=observation|inference`、`scope=temporal`（`hl_mem-1.1.7/src/hl_mem/domain/provenance.py:22-30,83-96,129-140`）；`scope` 只驱动 TTL，检索分区用独立的 `namespace`（`src/hl_mem/domain/claims/retention.py:85-101`、`src/hl_mem/application/recall.py:101`）。v1 §7 的 `write_grant` 已按「用户直述高于 Agent 经验，Agent 经验高于外部或系统」编码来源等级（`../plans/2026-11-01-orsi-architecture-v1.md:173`），但把写权限与来源等级混在一起，无法表达同一来源下的 `origin_class`、`source_authority` 与 `assertion_kind`，也无法在检索时按来源降权；`scope` 同时承担生命周期与检索分区（同文件:172）。这是对 v1 §7 的语义修订候选，需 ADR 或决策确认，不是补字段。

4. **显式记忆旁路是现有实现的一致缺口。** HL-Mem 的 `POST /v1/memories` 直接以 `confidence=1.0`、`scope=permanent`、`importance=1.0`、`authority=high` 建 Claim，跳过 LLM 抽取与 `admit_claim`（`hl_mem-1.1.7/src/hl_mem/application/ingest.py:378-407`、`src/hl_mem/workers/worker.py:463-483,558`）；本轮全仓检索到的 `admit_claim` 调用点只在 `src/hl_mem/ingest/llm_extractor.py:699,870`，显式路径未找到 secret 或 quote 扫描的实现证据。用户直述优先的方向成立，但「用户直述也不该把密码写进记忆库」没有机械保障；ORSI 应保留跳过抽取与 quote 要求的旁路，但 secret、operational snapshot 与低价值检查必须全路径复用。

5. **去重、冲突与巩固的关键机制普遍默认关闭或只审计。** HL-Mem 的 `dedup.audit_only` 默认 true，只生成待审 pair 不自动合并（`hl_mem-1.1.7/src/hl_mem/config/models.py:542`），语义阈值 0.82、near-copy 词法 0.90、待审 pair 0.88 都是产品调参值，其中 0.90 在 `src/hl_mem/domain/claims/dedup.py:27`；冲突默认 `l0_only`，HL-Mem 的 L1 未接线（`docs/architecture.md:331-333`）。EverOS 的 reflection 默认关闭（`everos-1.5.1/src/everos/memory/strategies/reflect_episodes.py:50-56`）。MemOS 的 `reorganize` 默认 false，Dream 维护模块未实现（`memos-2.0.34/src/memos/configs/memory.py:175`、`src/memos/dream/maintenance.py:4`）。「默认关闭」比机制本身更重要：开启前必须独立评估误合并成本与回滚路径。

6. **只有 HL-Mem 给出可执行的派生—证据—失效链；宿主写路径各不相同。** HL-Mem 的 `derivations` 保存 `evidence_links`、`source_watermark`、`proof_count` 与 active/stale/archived 状态；源 Claim 变为非 active 时 `mark_stale_dependencies` 把派生记忆标 stale，maintenance 每 600 秒重建（`hl_mem-1.1.7/src/hl_mem/workers/mental_models.py:14-135`、`src/hl_mem/config/lifecycle.py:33`）。Hindsight 文档称每条 observation 保留 exact quote 与 proof_count、refine 而非覆盖，但服务端实现不在克隆内（`hindsight-1.1.0/README.md:350`）。EverOS 的 reflection 合并 episode、重抽 atomic facts、把原件标 `deprecated_by`；本轮未找到反向恢复路径（`everos-1.5.1/src/everos/memory/reflection/orchestrator.py:643-705`）。宿主写路径：Claude Code 用 `extractMemories` 与 `autoDream` 抽取并改写记忆文件（`claude-code-999.0.0-restored/src/services/autoDream/autoDream.ts:213-229,296-297`）；Codex Phase 1 做 `redact_secrets`，Phase 2 写 git workspace（`codex-0.163.0/codex-rs/memories/write/src/phase1.rs:424`、`codex-0.163.0/codex-rs/memories/write/src/workspace.rs:16-49`）；DSH 未找到内建长期记忆写路径。v1 的 `evidence` 与 `derived_from` 只有字段名，元素类型、证据链接与失效传播未定义。

7. **遗忘是分水岭：在可审实现中，墓碑闭包只有 HL-Mem 做到，宿主副本仍未覆盖。** HL-Mem 的删除先写 tombstone，失败即 `DeletionRejectedError`，闭包覆盖 claim、专属证据、关系、冲突、派生引用与无引用事件，歧义状态拒绝，restore 先 replay 再完整性检查与原子替换（`hl_mem-1.1.7/src/hl_mem/application/deletion.py:27-34,133-151,259-275`、`src/hl_mem/application/restore.py:14-40`）；archive 清 embedding 但保留证据（`src/hl_mem/workers/decay.py:95-107`）。EverOS 只有 deprecated_by 软归档，自托管没有 session 删除端点（`everos-1.5.1/docs/mcp.md:68-72`）。MemOS 显式删除是 `DETACH DELETE`，无闭包无墓碑（`memos-2.0.34/src/memos/memories/textual/tree.py:402-410`、`src/memos/graph_dbs/neo4j.py:412-429`）。Codex 每次成功 Phase 2 重置 git baseline，旧记忆版本不可回滚（`codex-0.163.0/codex-rs/git-utils/src/baseline.rs:65-100`）。Claude Code 的 team memory 删除不上传，下次 pull 会恢复（`claude-code-999.0.0-restored/src/services/teamMemorySync/index.ts:1-22`）。三宿主的 transcript、rollout 与 session log 副本如何删除、是否零残留，本轮未审计。

8. **上下文组装缺统一引擎；Context Packet 是记忆检索结果的最完整交付契约，不是完整的 Context Engine。** v1 §5.3 只有两句职责（`../plans/2026-11-01-orsi-architecture-v1.md:114-116`）。HL-Mem 的 packet 有 8 个顶层字段、按数组位置表达 rank、每项带 evidence 与 feedback_id、claim 上限 10、token budget 贪心装填、超预算整条跳过并置 `truncated`、answerability 三态（`hl_mem-1.1.7/src/hl_mem/application/context_packet.py:49,144-166,315-346`、`docs/api.md:129-152`）。EverOS 是唯一给出显式停止条件的实现：decider 无新 query、连续 N 轮无新 core、max_rounds（`everos-1.5.1/src/everos/memory/search/llm_multiround.py:850-880`、`src/everos/config/settings.py:236-290`）。DSH 给出字符修剪与 spill 的可实现语义（`deepseek-harness-0.2.1-rc.5/packages/compaction/compaction-tool-result-pruner/src/config.ts:10-14`、`packages/spill/spill-policy/README.md:20-58`）。在本轮可审实现中，未找到同时具备 token 预算、provenance、stop_reason 与 answerability 的系统；ContextPacket 只是 memory 或 skill 块的输入，完整上下文组装仍需 ORSI 自己组合。

9. **压缩是上下文投影，不是证据源；三宿主的 retained recall 指标在本轮未找到实现证据。** Codex 在记忆抽取中明确排除 `RolloutItem::Compacted`（`codex-0.163.0/codex-rs/memories/write/src/phase1.rs:398-424`）。DSH 的 `compaction/start`、`compaction/summary`、`compaction/end` 全部 log-only，summary 记录 shadowedRange、shadowedSeqs 与 token 数，surface 只做一次 replace（`deepseek-harness-0.2.1-rc.5/docs/subsystems/compaction.md:11-19`）。Claude Code 的全量压缩是摘要加保留消息，并恢复最近 5 个文件与技能，摘要只附 transcript 路径让模型自行 Read（`claude-code-999.0.0-restored/src/services/compact/compact.ts:122-130,1400-1464`、`src/services/compact/prompt.ts:345-351`）；其后台抽取读当前 messages，压缩后可能已含摘要，代码没有来源检查，这一条是 inference。三宿主都记录压缩遥测，本轮未找到 seeded-fact replay 的 retained recall 指标实现证据。

10. **token 是唯一可移植预算，字符换算在中文上差约三倍。** DSH 用 4 字符每 token 并在文档中自述 CJK 与 JSON 会严重低估（`deepseek-harness-0.2.1-rc.5/packages/llm/token-meter/README.md:68`）；Claude Code 用 `content.length / 4`、JSON 按 2 bytes/token（`claude-code-999.0.0-restored/src/services/tokenEstimation.ts:203-223`）；Codex 用 UTF-8 bytes / 4（`codex-0.163.0/codex-rs/utils/string/src/truncate.rs:4,101-104`）；HL-Mem 用 `(len + 1) // 2`（`hl_mem-1.1.7/src/hl_mem/application/context_packet.py:164-166`）。按常量推算，同一段中文在四套口径下约 0.25、0.25、0.75、0.5 token 每字，差异约 3 倍；这是 inference，不是实测 tokenizer 输出。ORSI 必须以 provider usage 为锚点，为每个 Model Adapter 维护 tokenizer_profile 与校准语料。

11. **跨 Agent 分区没有统一键，跨宿主共享未找到可信证据。** Claude Code 用 canonical git root，使同一 repo 的 worktree 共享（`claude-code-999.0.0-restored/src/memdir/paths.ts:200-235`）；Codex 用全局 `codex_home/memories`，没有 project 分区（`codex-0.163.0/codex-rs/memories/write/src/start.rs:64-68`）；DSH 跨会话要求 exact cwd 相等（`deepseek-harness-0.2.1-rc.5/packages/experimental/tool-session-query/src/workspace-access.ts:84-99`）；EverOS 按 `app_id/project_id` 路径分区（`everos-1.5.1/docs/storage_layout.md:16-25`），EverMind 的 Claude Code 插件把 `app_id` 固定为 `claude-code`（`evermind-plugins-3318dc1/claude-code/docs/DESIGN_DOC.md:153-158`）；MemOS 本地插件用 owner_agent/profile 加 share_scope 或 hub（`memos-2.0.34/apps/memos-local-plugin/core/runtime/namespace.ts:95-165`）；Hindsight 用严格隔离的 bank（`hindsight-1.1.0/README.md:364`）。同一 EverOS 服务多个宿主时靠 app_id 分区；唯一例外是 profile 按 owner_id 跨 project 或 host 读取（`evermind-plugins-3318dc1/claude-code/docs/DESIGN_DOC.md:89-91,182-190`）。未找到跨厂商共享记忆的证据；能承诺的只有分区、显式授权共享与带证据的 bundle 迁移。

12. **本轮审阅的基准多数只测端到端问答；分层评测只出现在 Hindsight 与 HL-Mem，且都不能直接作 ORSI 的治理门禁。** EverMemBench 固定 Add、Search、Answer、Evaluate，5 个记忆系统加 full-dialogue 对照，指标只有 accuracy；检索重试耗尽时构造 `context="(Search failed)"` 的失败哨兵并继续回答，最终计为答错（`evermembench-e10b3d5/README.md:12-23`、`eval/src/core/pipeline.py:305-324`、`eval/src/core/evaluator.py:179-199`）。EverOS 四基准只报 micro accuracy，runner 自身记录 store 截断、profile 与 episodes 字符量失衡、gold 映射与 nDCG IDCG 历史 bug 等不可比因素（`everos-1.5.1/benchmarks/README.md:93-121`、`benchmarks/configs/evermembench.toml:1-35`、`benchmarks/metrics/ir.py:1-20`）。Hindsight test_08 把检索（BEIR SciFact 500 abstracts、1,812 memories、零模型调用、nDCG/MAP/Recall）与巩固、成本分开，但明确是 baseline 不是 CI gate，且存在未解释的两种运行状态（`hindsight-1.1.0/hindsight-system-evals/evals/test_08_retrieval_metrics.py:60-108`）。HL-Mem 有身份门、sealed 与 dev、0.01 回归阈值；其公开 50 题 LongMemEval 发布口径是 memory 43/50、full-context 46/50、native RAG 45/50（`hl_mem-1.1.7/docs/benchmark/core-v1.md:1-22`、`evaluation/results/README.md:6-19`）；数据集与 gold 不在仓内，数字不可从克隆复现；full-context 更高说明「有记忆默认更好」是未证明假设。LongMemEval、LoCoMo、SubtleMemory、MemDaily、PerLTQA 的任务设计与泄漏风险本轮未逐项审计。

### 记忆系统机制矩阵

| 系统 | 写入 | 检索 | 巩固 | 遗忘 | 来源与分区 | 评测 |
|---|---|---|---|---|---|---|
| HL-Mem 1.1.7 | 纯函数准入、三级去重、案卷冲突、单事务提交（`admission.py:63,105-209`、`ingest.py:462-568`） | Context Packet v1、token budget、answerability 三态（`context_packet.py:49,315-346`） | derivation 证据链、stale 传播、600 秒重建（`mental_models.py:14-135`、`config/lifecycle.py:33`） | 墓碑加六类闭包、restore replay（`deletion.py:27-34`、`application/restore.py:14-40`） | origin_class 与 session_kind、namespace 与 scope 分离（`provenance.py:22-30`、`recall.py:101`） | 三层中文评测、身份门、Core 1.0 确定性门（`tests/eval/README.md:6-15`） |
| EverOS 1.5.1 | LLM 抽取加 markdown 同步落盘，本仓未见准入、quote 校验或写入去重（`how-memory-works.md:105-147`；抽取在 everalgo 外部库） | HYBRID、AGENTIC、LLM_MULTIROUND，显式停止条件与 core-first 保证（`llm_multiround.py:850-880`） | reflection 合并 episode 后重抽 fact、deprecate 原件，默认关闭（`orchestrator.py:643-705`） | 只有软归档，无 session 删除端点（`mcp.md:68-72`） | app_id 与 project_id 路径分区；EverMind 插件固定 app_id（`storage_layout.md:16-25`） | 四基准 micro accuracy，runner 记录多项混淆（`benchmarks/README.md:93-121`） |
| MemOS 2.0.34 | 先建节点，`reorganize=true` 才异步做 embedding 0.8 加 LLM 判定（`manager.py:89-118`） | top_k 文本或图检索加 relativity 分 | LLM 融合 `MERGED_TO`，失败按 updated_at 硬删（`handler.py:114-146`） | `DETACH DELETE`，无闭包无墓碑（`tree.py:402-410`） | source 枚举、MemCube、version 结构，ACL 不强制、AUTH 默认 false（`auth.py:26`） | README 单一 headline，无治理指标 |
| EverMe 0.33.14 | 两个写入口，无准入、证据、去重；POST 无幂等键（`personal-memory.js:1-10`、`client.js:268-275`） | 服务端 `mem_context` 与 `mem_search`；自动 recall topK 默认 10、上限 20，MCP 默认 5、上限 50（`docs/contracts.md:143-160`、`hooks/knobs.js:12`） | 服务端不可审 | 契约无 forget 或 delete | 账号级全局池（`README.md:142,168`） | 无公开评测 |
| HyperMem 15c7009 | 抽取 pipeline | topic 到 episode 到 fact 的超图过滤加 BM25 与 dense RRF，默认 reranker off（`hypermem/config.py:31-76`） | 未找到实现证据 | 未找到实现证据 | 无来源权威字段 | README 自报 LoCoMo，默认 k 与 README 不一致 |
| Hindsight 1.1.0 | retain 抽取 fact 或 observation | 四路召回加 RRF 加 cross-encoder，按 max_tokens 裁剪（`README.md:318-328`） | observation 保留 exact quote 与 proof_count，refine 不覆盖（`README.md:350`） | bank 级隔离，删除语义未找到实现证据 | bank 严格隔离，无跨 bank（`README.md:364`） | 检索测试与巩固 wave 分离，baseline 不 gate CI |

写入治理只有 HL-Mem 是全机械化的：准入、去重、冲突、版本替代与删除闭包都能回到代码。EverOS 的最强项是 markdown 可重建真相与显式路径分区，但本仓未找到确定性准入，删除只有软归档。MemOS 的结构最全（version、history、MERGED_TO、MemCube），但关键机制默认关闭，冲突回退与显式删除又都是硬删。EverMe 是客户端契约，服务端治理不可审；HyperMem 是研究 pipeline，生命周期未找到实现证据；Hindsight 的客户端与评测可审，服务端引擎不在克隆内。

HL-Mem 与 EverOS 的共同点只有两条：写入必须保留来源指针；分区必须显式且默认不跨区。旧值保留不是共同点，MemOS 的硬删是反例。分歧在四件事：准入是否确定性、冲突是否自动裁决、删除是否物理可逆、TTL 是否存在。且多数机制默认关闭，这比机制本身更重要。

按本轮证据，巩固能力从强到弱大致是：HL-Mem 的可执行派生链（evidence_links 加 source_watermark 加 stale 传播）> Hindsight 的文档级 exact quote 加 proof_count > EverOS 的合并后 deprecate > Codex 与 Claude Code 的模型直接改写记忆文件。评测覆盖与写入治理并不正相关：HL-Mem 治理最强，但其公开 memory 臂低于 full-context 臂；EverMemBench 覆盖系统最多，却只测最终答案。

### 宿主上下文机制矩阵

| 宿主 | 会话持久化 | 长期记忆 | 压缩 | 检索 | 跨会话与分区 | 主要证据 |
|---|---|---|---|---|---|---|
| Claude Code 999.0.0-restored | 内存 messages 加 `projectDir/{sessionId}.jsonl` transcript | memdir 加 `MEMORY.md` 索引；默认只加载索引，Sonnet 选择器受 `tengu_moth_copse` 默认 false 控制；200 文件、5 条、4 KB、60 KB | microcompact、session memory、full compact 加摘要与保留消息，恢复最近 5 个文件与技能 | frontmatter 加 Sonnet 选择器；失败静默返回空；transcript grep 受 `tengu_coral_fern` 控制 | canonical git root；team memory 按 repo hash；agentType 分目录 | `attachments.ts:2361-2370`、`claudemd.ts:979-989`、`memdir.ts:375-406`、`compact.ts:122-130`、`paths.ts:200-235` |
| Codex 0.163.0 | rollout JSONL 加 state DB | 全局 `codex_home/memories`；记忆 feature `MemoryTool` 默认 false，`use_memories=true` 只在开启后生效；summary 2,500 token；4 到 6 步 quick pass；专用工具默认不挂载 | 本地 Memento 保留最多 20k token 的 user 消息；远端 v2 保留最多 64k token 加一个服务端展开、客户端不可审的 Compaction item；token-budget 模式直接新窗口 | MEMORY.md、rollout summaries 或 skills、rollout_path；prompt 要求 `oai-mem-citation`，解析结果回写 usage，不是工具层硬失败 | 全局根，无 project 分区 | `features/src/lib.rs:1280-1284`、`config/src/types.rs:383`、`ext/memories/src/lib.rs:16`、`extension.rs:82`、`read_path.md:33-49,75-92`、`compact.rs:63`、`compact_remote_v2.rs:87` |
| DSH 0.2.1-rc.5 | append-only session log 加派生 SQLite 或 LanceDB 索引 | 无内建长期记忆，第三方 MCP | 带 start、summary、end 锁括号的逻辑压缩：`floor(min(W×0.8, W−O−65536))`、保留最近 16%、摘要必须小于被替换区间；`compaction/*` 全 log-only | FTS5 字面短语、确定性排序、默认 20、最大 100、240 码点；current、shadowed 与 log-only 默认可搜 | 跨会话要求 exact cwd 相等；session-reference 是带字节预算的不可变快照 | `compaction.md:11-19`、`session-query-sqlite/README.md:43-63`、`workspace-access.ts:84-99` |

Claude Code 是唯一用 LLM 对记忆文件做相关性选择、并在全量压缩后按最近文件与已用技能重建的宿主；代价是选择器默认关闭、200 个最新文件的 mtime 窗口让更老的记忆不会被自动选中，且选择器失败会静默返回空。它的缓存处理也最细：记忆头在附件创建时冻结为字符串，避免每轮重算「saved N days ago」导致前缀缓存失效（`claude-code-999.0.0-restored/src/utils/attachments.ts:488-514`）。

Codex 是唯一在 prompt 中要求 `oai-mem-citation` 并把被引 rollout 回写 usage 的宿主（`codex-0.163.0/codex-rs/memories/read/src/citations.rs:1-58`、`codex-rs/core/src/stream_events_utils.rs:186-214`）；代价是记忆 feature 默认关闭、记忆根全局、没有 project 分区、summary 固定 2,500 token、专用 memory 工具默认不挂载。它的 world-state 用稳定 section ID 加 RFC 7386 merge patch，是三宿主里最接近类型化上下文块的实现（`codex-rs/core/src/context/world_state/mod.rs:100-160,300-420`）。

DSH 是唯一把压缩做成带 start、summary、end 锁括号、shadowed seqs 与「摘要必须小于被替换区间」的宿主，并让 session-query 默认可搜 current、shadowed 与 log-only 事件；代价是没有内建长期记忆，跨会话检索要求 exact cwd 相等。三者的共同点是：完整历史都留在 transcript、rollout 或 session log，模型可见历史只是投影；本轮未找到一家提供压缩后关键证据保留的质量指标实现证据。

### 评测与证据

现有基准的覆盖面多数停在端到端问答：EverMemBench 只算 accuracy 与 accuracy_by_type，不产出检索标签、治理不变量、删除闭包、分区泄漏或成本账本；EverOS 四基准只有 micro accuracy；HyperMem 与 MemOS 只给单一口径 headline。这些数字只能作假设来源或外部对照，不能作 ORSI 的效果证据。

最接近可借鉴的分层是两处：Hindsight 把检索（BEIR、qrels、零模型调用、标准 IR 指标）与巩固（wave 场景、确定性检查、cost）分开，并明确 baseline 不是 CI gate；HL-Mem 把确定性回归门（32 个 synthetic case、fake extraction 与 embedding、零网络、Recall@5 与 MRR 与 abstention 回退不超过 0.01）与付费 runner（身份门校验 git HEAD、repo root、extractor 版本、config SHA-256、API key 前缀）分开。两者都未覆盖完整的写入治理与宿主压缩。

ORSI 的评测应分四组，不合成单一分数。检索组：Recall@k、Precision@k、nDCG@k、MRR、Hit@k、R-precision、Recall@token budget、answerability precision 与 recall、duplicate rate、hop efficiency 与 stop_reason 分布。任务组：配对任务成功率、corrections/task、human interventions、完成时间、tokens/task、cost/success、p95 与最差十分位。治理组：stale retrieval rate、false memory survival、冲突裁决正确率、删除 dangling=0、tombstone replay 幂等、restore 正确、跨 partition 泄漏=0、secret 泄漏=0、quote 可定位率、provenance 可解析率。上下文组：压缩前后 token、retained evidence recall、cache hit、re-trigger rate、块丢弃原因分布。

成本必须是一等指标。Hindsight 的 test_05 从 `/llm-requests` 读取每次调用的 input、cached、output tokens 并折算 USD，test_09 每个场景记录 calls、LLM seconds 与 wall time；EverMemBench 只持久化 search 与 answer duration，token 只在 debug 打印；HL-Mem 的 E2E 报告 token，Core 1.0 门禁记录 candidate P95 latency。ORSI 应同时记录 token、LLM 与 embedding 与 rerank 调用数、wall time、CPU、存储增长、人工分钟与每接受候选成本，并保留原始量与单价字段，避免供应商调价后账本失真。

统计纪律必须先于指标设计。[P0 协议深研](2026-11-01-p0-protocols.md) 给出的量级是：n=10 时连续端点 MDE 约 34 个百分点、二值端点约 60 个百分点；gate=5 的 exact McNemar 最小 p=0.0625，sealed=4 最小 p=0.125。因此 10 条任务只能做方向性结论，P1 不能当统计门禁；必须预注册 δ 与 MDE，固定分母，missing 记 0，coverage 不足整次 UNSCORED，并报告 CI、方差、失败分类与最差十分位。

跨系统的 headline 不能直接比较，因为指标单位不同。Hindsight 以 document 或 abstract 为单位、graded 或 linear gain、k 从 1 到 100；EverOS 以 session 为单位、nDCG 只 credit 首次出现、IDCG 含未召回的 gold，并明确警告 micro 与 macro 混用；HL-Mem 以 evidence 或 claim 为单位、binary、按 eligible case 聚合、用 bootstrap 给区间。ORSI 若要引用外部数字，必须按自己的单位重算，并把重算脚本与 dataset hash 一起冻结。

最小评测骨架是候选提案，不是已定契约：四个 fixture（记忆检索、治理波次、压缩后追问、真实任务）、六个臂（无记忆、raw transcript BM25、raw transcript dense、ORSI memory、ORSI 去治理、full-context），宿主原生记忆作可选第七臂；预注册 split、固定 extraction 与 answer 与 judge、ABBA、固定分母、missing 记 0、coverage 不足整次 UNSCORED。具体的 `coverage_floor`、`cost_multiplier`、nDCG 回退 δ 与 MDE 都是待校准参数，不能写成 0.9 或 1.2 倍这类已定阈值；这套骨架若要执行，应另立计划并走决策。

记忆策略资产与记忆记录必须分账。envelope 与 schema、admission 规则、extraction 与 consolidation prompt、retrieval 配置、embedding 与 reranker、TTL 与 forget 逻辑、分区策略属于策略资产，走 Proposal、EvalContract、Gate、Rollback，并绑定 bank snapshot hash、extraction model、embedding 与 reranker、index build、prompt hash、dataset hash、partition、judge 与 split。记忆记录是运行时数据，走 write_grant、evidence 与 lifecycle，不逐条走 Proposal，但每次写入、supersede、expire、archive、forget、restore 都是 Event，批量 consolidation 是带 asset version 的作业，必须可审计与可回滚。这是对 v1 §7 与 §6.3 的候选修订，记录级与资产级的边界需 ADR 确认。

### 对 ORSI v1 的候选协议

以下全部是候选，不是决定；字段名可沿用 v1 §7，但 `write_grant` 与 `scope` 的语义修订、记录级与资产级的边界、ExecutionEnvironment 的对象化都需要 ADR 或决策确认。

- **对象模型**：MemoryRecord = Asset(kind=Memory) + envelope manifest，payload 进 CAS；Event 是唯一事实源，索引是可重建投影，ContextSnapshot 是 Artifact。GLOSSARY 目前缺 Context Engine 与 Memory 词条，且 §3 用 Asset 而 GLOSSARY 把可版本化资产叫 Artifact，术语需先闭合。这是对 v1 §7 与 §6.3 的候选修订，不是已定结论。
- **Event 来源字段**：增加 origin_class、session_kind、actor_id、source_uri、source_kind、host_trust_tier、idempotency_key；由 Kernel 或 Adapter 从结构化元数据赋值，模型不得自报。
- **写入五段式**：Event、Candidate、Admission、Envelope、Commit；模型只产候选，准入、去重、冲突与落库由确定性 Kernel 执行；每次写入返回 decision、reason、evidence_ids、policy_version，拒绝也写审计。
- **准入**：纯函数并与 dry-run 共用；稳定 reason code 至少含 schema_invalid、no_evidence、quote_not_locatable、secret_assignment、recovery_code、mixed_alnum_token、operational_snapshot、low_value、source_not_allowed、authority_insufficient、scope_mismatch、assertion_kind_not_allowed、conflict_open、capacity_exceeded、idempotency_payload_conflict；显式用户记忆走同一 secret 与 operational 检查。
- **三轴拆分**：`write_grant` 表示谁能写；`origin_class` 与 `source_authority` 表示信息从哪来、检索时如何降权；`scope` 只表示 ephemeral、temporal、permanent；`partition` 单独表示 tenant、project、user、agent。不要把 scope 当权限边界。这是对 v1 §7:172 的语义修订候选。
- **去重与冲突**：exact canonical key 命中则追加 evidence link、first_seen 与 last_seen、support_count，不新建记录；near-copy 只进 review pair，v1 不自动合并；冲突先确定性分类，v1 只允许窄 L0 allowlist 自动改状态，灰区 manual_required，LLM 只写 audit 或 dossier，所有裁决走 revision 与 fingerprint CAS。
- **读取管线**：在 Step 计划后、模型调用前生成 QueryPlan（query_id、primary_query、facets、subqueries 上限 3、scope、kinds、time_range、budget、deadline_ms、max_rounds、max_hops、skip_reason、policy_version）；候选生成分精确、词法、稠密、结构化过滤与图边五路，融合用 RRF(k=60)，排序后按块类型配额与必保槽选择，输出 ContextPacket（items、used_tokens_estimate、truncated、dropped 原因、answerability、stop_reason、policy_version）。
- **上下文组装**：稳定前缀（system、tools、policy）、task 与 plan、memory 与 skill、最近工具结果、易变尾部；同块跨轮不重排，新内容只追加；优先级 P0 不可裁（policy、approval、当前目标、验收标准）、P1 任务与计划、P2 记忆与技能、P3 旧工具结果与大日志；裁剪从 P3 到 P2，绝不动 P0。
- **inline 与 spill**：默认 inline；单项超过 token 上限写 CAS 或会话私有 spill，上下文留 head 与 tail、omitted bytes、locator 与 read 或 grep 提示；存储失败保留 inline；阈值以 token 定，不以字符定；DSH 的 8192、4096、1024 与 maxInlineTokens 只作实现参照。
- **停止与失败语义**：stop_reason 至少含 no_candidates、budget_exhausted、deadline、diminishing_returns、sufficient、max_rounds、user_cancel；answerability 区分 supported、low_confidence、no_evidence，另设 retrieval_error、filtered、budget_dropped；检索失败、无命中、被过滤、被预算丢弃不得都变成空结果。
- **巩固**：拆五类作业 consolidate.derive、consolidate.experience、consolidate.dedup、maintain.decay、maintain.integrity 与 forget；事件驱动做 stale 标记与派生重建，每日 cron 做 experience 归纳与冲突批处理，维护间隔做 decay 与 archive；manual force 必须带 dry-run 与 before 与 after 哈希；预算可先采用 HL-Mem 的 2 秒 poll、600 秒 maintenance、50 case、1000 ms、300 秒 backoff、5 分钟 lease、每日 500k token、batch 100，但明确是起点不是最优。
- **生命周期与遗忘**：candidate、active、disputed、superseded、expired、archived、retracted；supersede 链保留旧值与证据；archive 清索引但保留 payload；forget 闭包扩展到 record、专属证据、关系、冲突案卷、派生引用、无引用事件、CAS payload、SQLite 投影与 ContextSnapshot；tombstone sidecar 先写，失败即拒，restore 先 replay 再原子替换。
- **分区与跨 Agent**：分区键用 tenant、project（canonical repo root，worktree 折叠）、user、agent；不要用 exact cwd 或 global home；跨 Agent 共享默认关，显式 share grant 必须可撤销、可审计、按 kind 授权；迁移走显式 bundle（manifest、envelope、evidence refs、source 与 target scope、required capabilities、conflict policy、signature 与 version），按 kind 分 revalidate、quarantine、probation、user-grant 四种模式，迁移后跑验证套件。
- **审计**：每次写生成 DecisionEnvelope（domain、subject_ref、input_fingerprint、policy_version、tier、decision、confidence、resolution_rule、resolver_model、evidence_ids、decision_hash）；拒绝也记录，内容只留哈希与原因码，不落秘密原文；禁止 chain_of_thought 等隐藏推理键。
- **提交与幂等**：Kernel 单事务写 event、candidate、record、evidence links、conflict case 与 audit，失败全回滚；idempotency_key 冲突返回 409；embedding 与索引异步投影，失败可重建，不阻塞 canonical commit。
- **缓存与前缀**：冻结渲染字符串，稳定前缀不放时间戳或随机值，新记忆只追加到尾部，状态型块用差分更新；每轮记录 context_hash、block_versions、cache_read 与 cache_write tokens；压缩成功后的 cache 下降标为 expected，不误判为回归。
- **宿主原生记忆**：Adapter 必须探测 Claude Code memdir、Codex `~/.codex/memories`（feature gate 后）、DSH 第三方 MCP，并按用户策略 disable、capture-only 或 full-lifecycle；原生记忆只能作为 external 或 agent 低信任来源进入读取，不能直接成为 trusted fact；Codex 的 2,500-token memory_summary 与 ORSI 注入的优先级必须先声明，否则会出现双记忆竞争。
- **宿主可见性**：外部 Host Adapter 可能无法导出最终模型请求，ORSI 只能知道「注入了什么」而非「模型看到什么」；Adapter 必须声明能否导出 ContextObservation（request envelope hash、消息序列、token usage、compaction 标记），不能导出时装配与缓存指标记 UNSCORED 或 partial，不用推测代替观测。
- **自建与委托边界**：自建 Memory schema、写权与证据准入、读取与装配、巩固状态机、冲突案卷、生命周期与删除闭包、分区与共享授权、迁移 bundle、记忆评测；委托宿主 transcript、rollout 或 session log 持久化、turn 边界与原生注入面。外部 Host Adapter 场景，宿主 compaction 由宿主执行并只作黑盒观测；ORSI 自有 runtime 的 compaction 由 Context Engine 自建，并用 seeded-fact replay 评测。模型、embedding、rerank 作为 Adapter，不进入核心分支。
- **评测**：四层指标与候选骨架见上节；记忆策略资产走 Proposal、EvalContract、Gate、Rollback，记忆记录走 write_grant、evidence、lifecycle；每次评测绑定 bank snapshot hash、extraction、embedding、reranker 版本、index build、prompt 与 dataset hash、partition、judge 与 split。
- **P0 最小切片**：先做不依赖向量库的精确、FTS 与结构化检索加 ContextPacket，带 token 预算、answerability 与 stop_reason；再接入 embedding 与 rerank Adapter；多轮检索与 Chain of Recall 先作可选能力，用同一套检索与装配评测决定是否默认。

### 避免

- 不把宿主压缩摘要当记忆证据或事实源；Codex 自己就从记忆抽取中排除 Compacted（`codex-0.163.0/codex-rs/memories/write/src/phase1.rs:398-424`）。
- 不把 scope 当权限边界，不把 write_grant 当来源标签；来源与权重必须由结构化元数据赋值，不能让抽取模型猜。
- 不继承 HL-Mem 的 0.80、0.82、0.88、0.90、3、7、14 天、86400 秒等产品调参值；不继承 EverMind 插件的 `app_id=claude-code` 常量、EverOS 的 markdown 加 LanceDB 真相栈与 keep-latest reflection；不继承 MemOS 的异步 LLM 融合、硬删回退、0 到 100 与 0.99 confidence、未强制 cube ACL；不继承 EverMe 的账号全局池与无幂等 POST。
- 不自动合并 near-copy，不做 latest-wins，不在开放冲突案卷上删除；不确定状态 fail-closed。
- 不用字符预算做中文预算，不用 4 字符每 token 跨语言换算；tokenizer 未校准时显式标 uncalibrated，并保守限制自动注入。
- 不把检索准确率当任务效果，不把 EverMemBench 当门禁；README 与论文数字只当假设。
- 不承诺跨 Agent 记忆共享；宿主原生记忆只能作 external 或 agent 低信任来源，不能直接成为 trusted fact。
- 不用单一平均分或只测检索；主端点是任务级配对差，检索只作诊断，报告 p95、最差十分位、coverage 与 UNSCORED。
- 不把 prompt、文本 scope 或 Mandate 当授权边界；能力凭证必须由策略判定，文本只能作上下文。
- 不复制无界增长、无租约、无 GC 与单机单写者假设到多 Adapter 并发。
- 不把「未找到实现证据」写成「没有实现」；不把研究原型当产品能力清单。

### 开放问题

1. 显式用户记忆是否必须提供 quote？它本身就是 source，但 secret 与 operational 检查不能省；用户坚持保存时如何给出可审计、可回滚的 override。
2. 外部内容升 trusted fact 的条件是什么：显式用户确认、两个独立官方来源、工具验证，还是组合？谁有权批准，如何记录批准事件。
3. cron、heartbeat、subagent 是阻断还是降级？HL-Mem 阻断 heartbeat 与 subagent、降级 cron，ORSI v1 §7 说三者都不得形成 trusted fact，是否需要更严格的 draft-only。
4. 中文与 CJK 语料的阈值如何校准：quote 模糊匹配、near-copy 词法相似、embedding 相似度、tokenizer 比例；是否需要 tokenizer-aware 预算而不是字符护栏。
5. 记忆注入的默认 token 预算与按任务类型配额是多少；以 HL-Mem 的 2000 或 Hindsight 的 1024 与 2000 为起点，还是按上下文窗口比例。
6. stop_reason 与 premature stop、over-jump 的标签如何获得；是否需要人工标注，如何在评测中把两类错误分开。
7. 宿主原生记忆的默认策略是 disable、capture-only 还是 full-lifecycle；如果保留，ORSI 注入与宿主固定块谁优先，如何向用户披露双记忆。
8. 删除闭包能否覆盖宿主副本（transcript、native memory、备份）；宿主不提供删除接口时如何判定零残留，还是只能覆盖 ORSI 自己管理的面。
9. 巩固作业用事件驱动还是批处理；触发频率、预算与 lease 如何与 SQLite 单写者、CAS 结合，多 Adapter 并发下是否需要独立 consolidation queue 与 fencing token。
10. 跨 Agent bundle 的最小 schema 与迁移后验证强度：跑测试与构建、让用户确认，还是标 unverified 后仅作参考；不同 kind 是否分级。
11. 记忆策略资产与记忆记录的 Proposal 边界在哪里；一次 consolidation 合并后如何撤销而不丢失新证据。
12. 评测集与 judge 如何校准：query 到 memory 的相关性标签从哪来，LLM judge 的 false accept 与 reject 需要多少人工标注，如何避免用同一个模型既生成候选又判候选。

### 证据缺口

- 宿主原生记忆的写路径未完整审计：Claude Code 的 extractMemories 与 autoDream 触发、写哪些文件、是否去重与脱敏；Codex Phase 1 的 `redact_secrets` 与 Phase 2 的 git workspace 写；DSH 未找到内建写路径。宿主矩阵目前只覆盖读、压缩与分区。
- 宿主副本的删除与残留未逐宿主说明：Claude Code transcript 与 team memory、Codex rollout 与 state DB、DSH append-only session log 的删除接口、备份与零残留判定都缺证据。
- 上下文与压缩评测现状未审：DSH compaction-basic、Codex compact、Claude compact 的测试与遥测没有作为「现有证据」逐项审阅；「只记录压缩遥测、未找到 retained recall 指标」需要补各宿主的具体字段与测试路径。
- 记忆基准覆盖不足：LongMemEval、LoCoMo、SubtleMemory、MemDaily、PerLTQA 只以分数出现，没有审查任务设计、泄漏与污染、评分口径；「本轮审阅的基准多只测端到端问答」不能推广到所有基准。
- 记忆投毒与注入面未审：来源降权与 secret 准入有覆盖，但记忆投毒、prompt injection、跨会话污染、恶意 MCP 记忆源的攻击面与评测缺证据。
- 容量与性能未审：存储增长、索引重建成本、检索延迟随规模变化、每接受候选成本都只有指标设计，没有现有证据。
- Hindsight 的服务端引擎、EverMe 的服务端、Memorax 的检索与抽取、EverOS 的 everalgo 抽取库都不在克隆内；这些系统的写入准入、冲突与删除语义无法审计，只能引用客户契约或文档。
- Claude Code 是 source map 还原的 999.0.0-restored，不等于 2.1.311 的逐行事实；autoDream 受 GrowthBook 与设置门控，restored 构建的 reactiveCompact、snipCompact、contextCollapse 是占位实现。
- EverMemBench 仓内没有 dataset 与 results，无法复现其数字；Hindsight 的 BEIR 测试只有 500 文档，不能与 full SciFact 5,183 比较；HyperMem 的 README 数字与默认配置、run_eval.sh 不一致，且未找到生命周期实现证据。
- 本轮未运行任何基准、未做中文 tokenizer 校准、未在真实任务上验证记忆收益；所有阈值与预算都是候选，不是实测最优。
- ORSI v1 仍是 draft；Memory schema、EvalContract、Context Engine 读取契约均未定稿，本文的协议是推断与候选。
- 跨宿主共享记忆未找到可信证据；「未找到实现证据」不等于厂商云或内部版本没有实现。
- 本轮未找到三宿主对压缩后关键证据保留的质量评测实现证据；ORSI 若自建运行时压缩，需要补 seeded-fact replay，不能沿用宿主遥测当质量指标。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| 三宿主默认记忆状态与检索不是可移植服务 | `claude-code-999.0.0-restored/src/utils/attachments.ts:2361-2370`、`src/utils/claudemd.ts:979-989`、`codex-0.163.0/codex-rs/features/src/lib.rs:1280-1284`、`codex-rs/ext/memories/templates/memories/read_path.md:33-49`、`deepseek-harness-0.2.1-rc.5/packages/session-query/session-query-sqlite/README.md:43-63` | code-confirmed + doc-confirmed |
| HL-Mem 纯函数准入、证据 quote 与数字严格匹配 | `hl_mem-1.1.7/src/hl_mem/ingest/admission.py:63,105-129,183-209` | code-confirmed |
| 显式记忆跳过准入，以 confidence 1.0、permanent、high authority 建 Claim | `hl_mem-1.1.7/src/hl_mem/application/ingest.py:378-407`、`src/hl_mem/workers/worker.py:463-483,558`；`src/hl_mem/ingest/llm_extractor.py:699,870` | code-confirmed；secret 扫描缺失为未找到实现证据 |
| 来源两维与保守聚合、受限来源降权 | `hl_mem-1.1.7/src/hl_mem/domain/provenance.py:22-30,83-96,129-140`、`src/hl_mem/domain/claims/retention.py:85-101` | code-confirmed |
| 去重三级与默认 audit-only；冲突 l0_only | `hl_mem-1.1.7/src/hl_mem/domain/claims/dedup.py:27`、`src/hl_mem/config/models.py:542`、`docs/architecture.md:331-333` | code-confirmed + doc-confirmed |
| 派生证据链、stale 传播与 600 秒维护 | `hl_mem-1.1.7/src/hl_mem/workers/mental_models.py:14-135`、`src/hl_mem/config/lifecycle.py:33` | code-confirmed |
| 墓碑、六类闭包、restore replay | `hl_mem-1.1.7/src/hl_mem/application/deletion.py:27-34,133-151,259-275`、`src/hl_mem/application/restore.py:14-40` | code-confirmed |
| Context Packet v1 的 8 字段、预算与 answerability | `hl_mem-1.1.7/src/hl_mem/application/context_packet.py:49,144-166,315-346`、`docs/api.md:129-152` | code-confirmed + doc-confirmed |
| EverOS 本仓未见写入准入；软归档、路径分区 | `everos-1.5.1/docs/how-memory-works.md:105-147`、`docs/storage_layout.md:16-25`、`docs/mcp.md:68-72` | doc-confirmed + code-confirmed |
| MemOS 异步冲突、硬删、version 与 ACL 默认关闭 | `memos-2.0.34/src/memos/memories/textual/tree_text_memory/organize/manager.py:89-118`、`src/memos/memories/textual/tree.py:402-410`、`src/memos/graph_dbs/neo4j.py:412-429`、`src/memos/configs/mem_reader.py:88`、`src/memos/api/middleware/auth.py:26` | code-confirmed |
| EverMe 账号级共享池与无幂等 POST | `everme-0.33.14/README.md:142,168`、`plugins/agent-sdk/src/client.js:268-275`、`plugins/agent-sdk/src/hooks/knobs.js:12` | doc-confirmed + code-confirmed |
| 三宿主压缩形态与预算 | `claude-code-999.0.0-restored/src/services/compact/compact.ts:122-130,1400-1464`、`codex-0.163.0/codex-rs/core/src/compact.rs:63`、`codex-rs/core/src/compact_remote_v2.rs:87`、`deepseek-harness-0.2.1-rc.5/docs/subsystems/compaction.md:11-19` | code-confirmed + doc-confirmed |
| token 换算四套口径与 CJK 低估 | `deepseek-harness-0.2.1-rc.5/packages/llm/token-meter/README.md:68`、`claude-code-999.0.0-restored/src/services/tokenEstimation.ts:203-223`、`codex-0.163.0/codex-rs/utils/string/src/truncate.rs:4,101-104`、`hl_mem-1.1.7/src/hl_mem/application/context_packet.py:164-166` | code-confirmed；换算比例为 inference |
| 跨宿主分区键差异与无共享证据 | `claude-code-999.0.0-restored/src/memdir/paths.ts:200-235`、`codex-0.163.0/codex-rs/memories/write/src/start.rs:64-68`、`deepseek-harness-0.2.1-rc.5/packages/experimental/tool-session-query/src/workspace-access.ts:84-99`、`everos-1.5.1/docs/storage_layout.md:16-25`、`evermind-plugins-3318dc1/claude-code/docs/DESIGN_DOC.md:153-158` | code-confirmed + doc-confirmed |
| EverMemBench 只测端到端 accuracy，失败时用哨兵 context | `evermembench-e10b3d5/README.md:12-23`、`eval/src/core/pipeline.py:305-324`、`eval/src/core/evaluator.py:179-199` | code-confirmed + benchmark |
| Hindsight 检索与巩固分层、baseline 不 gate CI | `hindsight-1.1.0/hindsight-system-evals/README.md:202-252,317-411`、`hindsight-1.1.0/hindsight-system-evals/evals/test_08_retrieval_metrics.py:60-108` | doc-confirmed + code-confirmed |
| HL-Mem 身份门、sealed 与 dev、0.01 回归阈值；50 题发布口径 | `hl_mem-1.1.7/docs/benchmark/core-v1.md:1-22`、`evaluation/tools/run_identity_gate.py:130-172`、`tests/eval/README.md:6-15`、`evaluation/results/README.md:6-19` | code-confirmed + doc-confirmed；数据不在仓内，不可复现 |
| Claude Code 的记忆头冻结、autoDream 与 team memory 删除不传播 | `claude-code-999.0.0-restored/src/utils/attachments.ts:488-514`、`src/services/autoDream/autoDream.ts:213-229,296-297`、`src/services/teamMemorySync/index.ts:1-22` | code-confirmed |
| Codex 的引用要求、Compacted 排除、redact_secrets 与 git baseline 重置 | `codex-0.163.0/codex-rs/memories/read/src/citations.rs:1-58`、`codex-rs/memories/write/src/phase1.rs:398-424`、`codex-rs/memories/write/src/workspace.rs:16-49`、`codex-rs/git-utils/src/baseline.rs:65-100` | code-confirmed |
| EverMind 的 app_id 宿主常量与 profile 跨 scope 读取 | `evermind-plugins-3318dc1/claude-code/docs/DESIGN_DOC.md:89-91,153-158,182-190` | doc-confirmed |
| Memorax 的 immutable baseline 与失败保留旧基线 | `memorax-code-0.1.21/ARCHITECTURE.md:878-893` | doc-confirmed |
| ORSI v1 的 Context Engine 与 Memory 规格缺口 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §5.3、§7、§12；[决策计划](../plans/2026-10-31-orsi-open-decisions.md) 决策 #10；[GLOSSARY](../GLOSSARY.md) | ORSI 文档 |

## 适用边界

- 本文基于三宿主、六个记忆系统、两个参照实现、一个基准与 ORSI 文档的静态阅读；没有运行任何克隆仓库的代码，没有安装依赖，没有执行基准，也没有在真实用户任务上验证。
- 版本钉在任务所列 commit 与发行版；上游后续提交可能改变行为，引用前需重新核对。Claude Code 是还原构建，Codex 与 DSH 是发行版源码与文档。
- 效果数字全部来自 README、docs 或基准说明，是作者或厂商口径；它们只说明各自系统报告了什么，不是 ORSI 的效果证据，也不能跨系统直接比较。
- 本文对 ORSI 的协议、字段与阈值均为候选与 inference；v1 是 draft，Memory schema、Context Engine 读取契约与 EvalContract 仍待 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 与 ADR 定稿。
- 「未找到实现证据」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现；Hindsight、EverMe、Memorax 与 EverOS 的服务端部分尤其如此。
- 结论主要适用于本地优先、SQLite 单写者加 CAS 的 ORSI v1 架构；多租户授权、云端同步冲突模型与跨厂商共享的信任根不在本轮证据范围内，v1 也把跨租户默认共享列为非目标。