# RSI 深度研究

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：基于 40 个参考仓库与 47 篇语料，研究 RSI（递归自我改进）的可迁移工程骨架、保留规则、记忆与评测协议，并给出 ORSI 的候选设计，不是已定决策。

> 范围变更（2026-11-01）：创始人决定 ORSI 同时实现完整 Agent runtime。本文「不做 Agent runtime」的避免项已被取代；RSI 机制、保留规则与评测协议仍然有效。见 [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)。

## 问题

ORSI 的第一重点是 RSI。本调研回答：

1. 冻结模型、只改 harness 的 RSI，在真实工程里由哪些阶段组成？
2. 没有 ground truth 时，如何判断一次改进值得保留、如何拒绝坏改动、如何回滚？
3. 经验、记忆与技能如何版本化、写入、检索、失效与迁移？
4. 哪些机制是 ORSI Core 应吸收的，哪些是研究专用、产品化代价过高？
5. ORSI 的差异化到底在哪里，如何用证据而不是叙事证明？

## 方法与来源

- 编排：Workflow 运行 15 个 agent。6 个子课题各一个深度分析 agent 与一个独立核验 agent；RSI 方向 3 个、多智能体方向 3 个；最后 2 个主题综合与 1 个 ORSI 交叉映射。
- 首轮 5 个子课题以结构化 schema 完成；多智能体 M3 与 RSI 综合两次 schema 解析失败，改用纯 Markdown 补跑，5 个 agent 全部完成，未重复已缓存的分析。
- 材料：`参考项目/` 当前 40 个克隆仓库，版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；47 篇微信语料的逐篇目录见 [微信 Agent 语料目录](2026-10-31-wechat-corpus-catalog.md)；Harness² 与生态背景见 [Harness² 深度调研](2026-10-31-harness2-survey.md) 与 [Agent 工作流与 RSI 生态调研](2026-10-31-agent-workflow-and-rsi-landscape.md)。
- 证据等级：每个机制标注 code-confirmed、paper、article-only 或 inference；核验 agent 会尝试推翻分析，标出代码路径不存在、文档不支持或把研究代码当产品的地方。
- 未运行任何克隆仓库的代码，未在真实用户任务上验证；本文是候选设计与证据清单，不是效果结论。

## 结论

### Thesis

RSI 的可迁移内核不是「让 Agent 改自己」，而是把每次改进压成一条可审计的资产变更链：候选在隔离副本或同任务探针上产生，评测以冻结哈希与预注册 split 产出证据，保留规则显式决定是否替换 incumbent，版本与回滚保证失败可退。

五个 harness 级系统只在抽象层共享这条链，保留规则才是分歧；六个任务级项目共享得更弱，只是「候选→证据→失败保留基线或现任」。记忆与评测把问题继续收敛为写权、证据、失效与披露。

ORSI 的差异不应是「跨 Agent」或「没人做基线」：多个项目已经适配多个 harness，Raven evolver 与 Hermit eval 都有基线、回放与回滚。ORSI 可以做的是资产级 provenance、匹配基线评测、跨 Agent 降级与回滚的组合，并敢把不显著写成 UNVERIFIED。

### 关键发现

**1. 共识在抽象层，分歧在保留规则。** RRSI 用 worktree 隔离候选、退火编辑预算、评测前 diff critic、评测后噪声带与成本规则（`rrsi/selection.py`、`critic.py`）；ModularRSI 的晋升门禁只查 smoke、action、niche、review、sanity，`parent_mean_reward` 仅记录（`self_evo/online_evo.py`）；Hermit 的 Trainer 只保证 `check_spec` 通过，效果门禁交给 GEPA 或 SkillOpt（`hermit/trainer/trainer.py`）。三者代表三种可信度来源：评测前门禁、事后配对回滚、规格合法。

**2. 评测契约要冻结对象，sealed 不进反馈。** RSIHub 的 `EvaluationContractV1` 绑定 candidate commit/tree、evaluator tree、dataset 或 task-set 摘要、split、seed、runtime digest 并生成 contract_id（`evaluation/contract.py`）；sealed 只作 anchor，明确 excluded from mutate feedback（`splits.py`）；缺失 trial 记 0、分母固定，coverage 不足整次不算分（`evaluation/results.py`）。

**3. 小样本要噪声带与成本项。** RRSI 要求 S' ≥ S* − δ，δ 由重复 baseline 校准（其配置中 coding 0.017、workspace 0.004、eng 0.020）；ΔS > δ 时还要求 ΔC ≤ β0 + β1ΔS，带内只接受显著省成本或新增结构（`selection.py`、`calibrate.py`）。这些 δ 是 RRSI 自身配置，不是 10–20 个用户任务的通用值；小样本下 δ 可能大到拒绝所有真实改进。

**4. 任务级闭环的共性很弱。** 在本轮样本中，Harness² 是唯一完整实现 per-task H0 → 参考执行 → 候选探针 → MERGE/ADOPT/KEEP_BASE 的项目，且选择池排除 base（`harness2/core/selection.py`）；SkillOpt 默认严格提升才接受，但 `use_gate=false` 与 slow update 可绕过（`skillopt/evaluation/gate.py`）；Life-Harness 的确认可被 `--num-tasks` 截断（`evolution/life_loop.py`）；Prime Agent 的 `/refine` 只有 LLM review，没有 outcome gate（`auto_refine_trigger.rs`）。Harness² 的 4k/3k 是每种模式的 rollout 与阶段数，不是每任务固定开销。

**5. EXPERIENCE schema 与技能 TDD 是最便宜的可信度来源。** Harness² 条目要求 cue、lesson、evidence 非空，edit verdict 只能是 helped、hurt、no observed effect、confounded，证据不足写 NO_ENTRY（`harness2/core/library.py`）；Superpowers 把「无失败测试不写技能」写成 Iron Law，先跑 pressure scenario 再写最小技能（`skills/writing-skills/SKILL.md`）。

**6. 记忆治理靠写权与证据准入。** HL-Mem 以不可变 Event 为唯一证据源，Claim 带 evidence link 与 valid/recorded 双时间，`admit_claim` 要求 quote 可定位并拒绝密钥与一次性快照（`ingest/admission.py`）；写入按 origin_class × session_kind 降权，heartbeat 与 subagent 停止抽取（`domain/provenance.py`）。RSIAgent 更硬：Actor 独占写入，Host 只搬运与审计；8-gram 比对命中即整包隔离；Phase 3 冻结记忆、复算 tree_sha256、`host_writeback=false`（`explore/commit.py`、`benchmarks/osworld/task.py`）。

**7. 评测最大风险是选择性重试、目标泄漏与同源裁判。** RSIAgent 主表只报 41/82 与 19/67 条目，其余保留 baseline，并含 checkpoint、不同预算与 selective retry（`docs/PAPER.md`）；EvoAgentBench 的 `--success-only` 只从成功轨迹抽技能；EverMemBench 是五个记忆系统加 full-dialogue LLM 对照，没有 native-RAG 臂（`evermembench/README.md`）。ORSI 要预注册 split、披露 coverage 与 attempts、隔离 judge 与 proposer。

**8. 分发有三类已验证范式，`.agents/skills` 已是事实共享根。** SkillsGate 先写 canonical 再建 symlink，失败回退 copy，全局 lock 记来源与时间（`installer.ts`）；SkillCorpus 让宿主共读共享根，自注册 `registry.json`，`enabled` 归用户，读写失败 fail-open（`skillsearch/shared.py`）；superpowers、spec-kit、teamai、Hermit 各生成原生清单或工件。teamai 的 Muse 同时读 `.config/muse/skills`、`.agents/skills`、`.claude/skills`；Codex 与 spec-kit 的 DSH 也读 `.agents/skills`。

**9. 卸载判据是字节，但只有少数项目做到。** 只有 teamai 与 spec-kit 用内容哈希判断归属：teamai 的 `classifyCopy` 只在「有记录且磁盘字节既不同于记录也不同于新版本」时判为用户编辑并保留，无记录且无法证明是自己渲染的就不碰（`delivered-copies.ts`）；spec-kit 只删 SHA-256 匹配且 `ownership == whole` 的文件，其余进 skipped（`integrations/manifest.py`）。SkillsGate 按名字递归删除，SkillCorpus 按 identity marker `rmtree`，不能把「字节账本」说成四者共同点。

**10. `NONE` 不等于能力缺失。** teamai 的 `TOOLS` 用 verified、source、docs、assumed 标证据等级；`NONE` 是「teamai 不在此构建」，表示工具本身没有该能力的是 features 矩阵里的 `—`。DSH 源码有 `packages/subagent/*` 与 `packages/mcp/mcp-client`，因此 `dsh.agents: NONE` 与 `dsh.mcp: NONE` 不能读作 DSH 没有 subagent 或 MCP。记忆行也不能从 teamai 与 spec-kit 源码推出：Claude Code 还原源码有 native memdir，Codex 有 `memories.use_memories`，DSH 的 memory 是第三方 MCP server。

### 项目对比

| 项目 | 机制 | 证据强度 | 对 ORSI 契合度 |
|---|---|---|---|
| RRSI | worktree 候选、退火预算、diff critic、噪声带与成本规则 | 高（源码，研究代码） | 高：门禁与证据；不搬代码级 harness 编辑 |
| RSIHub | Evaluation Contract、train/gate/sealed、outcome taxonomy | 高 | 高：Evidence Pack；不搬完整算子引擎 |
| ModularRSI | 提案状态机、有效性门禁、自然配对回滚 | 高 | 中：retry/taboo 与配对回滚；模块化 Kernel 不可 |
| Hermit | adapter spec、check_spec/repair、host deploy marker | 高 | 高：注入与规格检查；无 uninstall |
| Harness² | per-task H0、probe、compose、EXPERIENCE 库 | 高 | 高：经验 schema；每模式 rollout 成本高 |
| SkillOpt / Sleep | 单技能训练、held-out gate、staged adopt | 高 | 高：P1 技能闭环；必须禁 gate-off |
| Life-Harness | 严格确认、screen/full、整链回滚 | 中高（协议核验，效果二手） | 中：评测纪律；运行时不可搬 |
| RSIAgent | Actor 独占写入、8-gram 审计、冻结记忆、预注册 split | 高（benchmark 协议） | 高：Memory/Eval 协议；非产品 API |
| HL-Mem | 不可变 Event/Claim、双时间、证据准入、来源降权 | 高 | 高：Memory envelope；health gate 分支不可达 |
| teamai-cli | 能力矩阵含证据等级、中立源渲染器、交付账本 | 高 | 高：CapabilitySet 与卸载；Qoder/WorkBuddy 弱 |
| spec-kit | 每宿主 integration 子包、SHA-256 manifest、ownership | 高 | 高：原生清单与哈希卸载 |
| superpowers | 提交式 per-harness manifest、session-start 注入、技能 TDD | 高 | 高：清单与注入；并非每个 manifest 都列全 skill |
| SkillsGate / SkillCorpus | canonical + symlink、共享根 + 自注册 + fail-open | 高 | 中：分发与注册；卸载粒度不足 |
| Raven | CLI Agent 子进程、DAG、evolver 基线/回放/sealed | 高 | 低：编排不做；作边界与评测参照 |

### 对 ORSI 的采纳建议

- **Evidence Pack v0**：候选树与基线树 sha256、任务集版本、eval run id、环境指纹、judge 版本；分数只从这条路径进库。判定用 PASS、FAIL、UNVERIFIED、UNSCORED，CANDIDATE_INVALID 与 INFRASTRUCTURE_FAILED 分开，缺失 trial 记 0，coverage 不足整次 UNSCORED。
- **接受规则**：2 到 3 次 baseline 校准 δ；ΔS > δ 时加成本项；带内只接受省成本或新增结构；10 到 20 个任务用配对 bootstrap，报告 δ、n、方差；技能提案先跑无技能 pressure scenario，生产模式禁止 gate-off。
- **Proposal ledger**：记录 component、hypothesis、predicted_affected、regression_risk、diff、cost、verdict；rejected_proposal 与 rejected_implementation 分开，后者重试一次再 taboo。
- **评测前 diff critic**：确定性 denylist（任务名、实体名、答案、密钥、grader 路径）加异构 LLM 审查；失败回传 proposer 做一次有界修复，记录误杀。
- **CapabilitySet**：verified、source、docs、assumed 四档；未知写 unknown；`.agents/skills` 纳入探测；WorkBuddy 探测 `.workbuddy-ai/`，Qoder 区分 IDE 与 CLI；`NONE` 只表示「此处不构建」。
- **注入与卸载**：提交式原生清单加中性源渲染；sha256 交付账本；只删有记录且字节未变的文件，配 `.removed` 墓碑；ownership 分 whole、partial、shared。
- **Memory envelope**：kind、layer_owner、scope、owner、evidence、双时间、confidence、conditions、supersedes、status、expires_at、content_hash、eval_refs；无 envelope 只能 draft。写权为用户直述高于 Agent 经验，Agent 经验高于外部或系统；cron、heartbeat、subagent 不得形成 trusted fact。
- **验收**：安装成功定义为「新会话自动注入生效」，不是「文件已复制」；split 与 exposure registry 记录任务首次读取；sealed 不进反馈；报告披露 coverage、attempts、方差、成本。

### 避免

- 不做 Agent runtime 或宿主编排；Raven 已实现 CLI Agent 子进程与 DAG，且深度接入需要改写目标 harness 的 prompt assembly。
- 不搬 ModularRSI 的模块化 Kernel、RSIHub 的完整算子引擎、Hermit 的方法 zoo；Core 只保留资产、证据、门禁、回滚。
- 不把 `check_spec` 或 smoke 通过当 improvement；不用单一或同源 LLM judge；不把「用户没抱怨」当 PASS。
- 不承诺跨 Agent 记忆共享；不把 scope 当权限边界。EverOS 的路径含宿主常量 `app_id`，跨宿主默认不共享。
- 不写「没人做基线、回放与回滚」；Raven evolver 与 Hermit eval 已做 harness 级基线、回放与回滚。ORSI 的差异应是资产级 provenance、匹配基线评测与跨 Agent 降级/回滚的组合。
- 不按路径或名字卸载；字节账本是可回滚判据，但要接受它只适用于 teamai 与 spec-kit 这类实现了哈希清单的系统。
- 不把市场与中心化 SkillHub 写成已决定不做；路线图 P4 仍含安装器、市场与包管理，决策计划说全部待定。

### 实验

1. 噪声下限：10 到 20 个真实任务、2 到 3 次 baseline，计算逐任务方差与最小可检测效应，定 δ。
2. 门禁对比：同一候选池跑无门禁、hard、mixed、纯人工四种 gate，测 held-out 精度、误接受率与成本；注入 gate-off 验证 fail-closed。
3. 泄漏 critic 校准：注入 1、2、3 个 8-gram 与改写版，测召回与误杀；同时测无记录卸载的保留行为。
4. 三宿主安装、卸载与回滚：Claude Code、Codex、DSH 各装 no-op skill 与 hook，验证配置回基线、ORSI 与用户字节可区分、新会话自动注入；再做 A 装、B 检索、A 卸、B 不再命中，补并发写与中途崩溃。
5. 跨 Agent 迁移：同一 skill 在三宿主跑同一 10 个任务，测加载率、遵循率、成功率、token，比对 CapabilitySet 声明。
6. 记忆写权矩阵：构造 direct_user、agent、external、system、cron、heartbeat、subagent 七类输入，断言受限来源不能生成 trusted permanent fact；再测双时间、supersede、forget、restore。
7. judge 隔离 A/B：只给产物、任务与可观测证据，对比追加提案理由、其他候选或 Actor 推理，测分差与人工一致率。

### 开放问题

- 无 grader 时 PASS 的代理信号如何组合：测试、构建、diff 约束、用户纠正、人工 rubric；如何避免「没抱怨等于成功」。
- 10 到 20 个任务的统计功效；δ、任务级 bootstrap、贝叶斯区间如何选。
- 资产级归因：bundle 共享分数、单编辑候选、Shapley 消融如何取舍。
- 「生效」的四级证据（注入、加载、遵循、指标提升）如何记录与表述。
- Memory 分区键用 user、repo 还是 agent；跨 repo 复用与污染如何取舍。
- 资产格式选统一 manifest 加降级，还是每宿主原生清单；`.agents/skills` 是否已部分回答。
- 哈希不匹配默认统一为保留并报告吗；旧渲染产物保留多久。
- 多 Agent 协作是否进入 v1：Raven 0.2.6 源码里找不到「共享组记忆」，目前没有可信效果证据。
- WorkBuddy 与 Qoder 的 hooks 与 MCP 只有 source 或 assumed，谁实机验证、回写哪份文档。

### 证据缺口

- RRSI 主论文未读，效果数字来自二手文章；其 30 轮曲线是 Gemini 3.5 Flash，不是主实验 Opus 4.8。五个 harness 项目均为研究代码：RRSI 非官方 Google 产品、RSIHub 是 prototype、ModularRSI 核心 CC BY-NC 4.0、Hermit 0.1.0。
- Harness² 的 4k/3k 是每种模式而非每任务；两模式都跑是 7k/6k，论文没有该表述。
- Life-Harness 88.5% 只见二手；Hindsight「独立复现」只是 README 断言；EverMemBench 在 SOURCES 中无 LICENSE。
- Hindsight 服务端实现不在稀疏克隆内；proof_count 只能算 repo-doc 加 client-model。
- teamai 的 `NONE` 与 `—` 语义、memory 行、DSH MCP 能力已按源码更正；WorkBuddy 与 Qoder 证据仍弱。
- superpowers manifest 是提交在仓库里的，不是安装时生成；只有 Muse 枚举 15 个 skill，Claude plugin 既无 skills 也无 hooks。
- Raven 0.2.6 找不到「共享组记忆」；judge 对 not accomplished 是标记 failed 或 suspended 加 follow-up，不是转异常。
- HL-Mem 有窄范围 latest-wins（config.version），默认 conflict 是 `l0_only` 与 `manual_required`，内置 LLM conflict judge 已退役。
- ORSI 的 Memory schema、Eval 协议、资产格式在 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 中全部待定；本文 v0 是候选方案，不是仓库结论。

## 证据与出处

| 结论 | 主要来源 | 核验状态 |
|---|---|---|
| 保留规则是 harness 级 RSI 的主要分歧 | `rrsi/selection.py`、`ModularRSI/self_evo/online_evo.py`、`hermit/trainer/trainer.py` | 多轮核验，部分表述降级为 partly |
| Evaluation Contract 与 sealed 隔离 | `RSIHub/src/evolve/evaluation/contract.py`、`splits.py`、`results.py` | code-confirmed |
| 噪声带与成本规则 | `rrsi/selection.py`、`calibrate.py`、`domains/*/rrsi.json` | code-confirmed；δ 仅为其配置 |
| 任务级闭环差异 | `harness2/core/recursion.py`、`skillopt/evaluation/gate.py`、`Life-Harness/evolution/life_loop.py`、`prime-agent` refine trigger | code-confirmed 与 partial |
| EXPERIENCE schema 与技能 TDD | `harness2/core/library.py`、`superpowers-7.0.1/skills/writing-skills/SKILL.md` | code-confirmed |
| 记忆写权与证据准入 | `hl_mem-1.1.7/src/hl_mem/ingest/admission.py`、`RSIAgent-4d7ef43/explore/commit.py` | code-confirmed；部分路径需按版本复核 |
| 评测风险与选择性重试 | `RSIAgent/docs/PAPER.md`、`EvoAgentBench`、`EverMemBench` | 论文与代码，效果数字多为二手 |
| 分发与卸载 | `teamai-cli/src/resources/delivered-copies.ts`、`spec-kit/src/specify_cli/integrations/manifest.py` | code-confirmed；字节账本仅这两家 |
| `NONE` 语义与记忆面 | `teamai-cli/src/tools.ts`、`claude-code` memdir、`codex` config types | 核验后更正了原分析 |

## 适用边界

- 本文基于 40 个参考仓库、47 篇语料与 15 个研究 agent 的静态阅读；没有运行 RSI 系统，也没有在真实用户任务上验证。
- 多数参考实现是研究代码，不是产品；许可证与商用边界见 [SOURCES.md](../../参考项目/SOURCES.md)，其中 ModularRSI 核心为 CC BY-NC 4.0，autoresearch 无许可证。
- 效果数字来自论文、README 或二手文章，不能作为 ORSI 自身效果证据；ORSI 必须用自己的匹配基线实验证明。
- 本文的建议与 schema 均为候选，不是决定；Memory、Eval、资产格式、P0 起手顺序仍待 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 定稿。
- WorkBuddy、Qoder 的能力面证据最弱；任何适配排期都应先做实机探测，不能把 assumed 当 verified。