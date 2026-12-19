# P0 协议深研：评测、归因、适配器与 Workflow 契约

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：把 RSI 的 P0 从「采用若干机制」改写为「先立证据分级与可复现契约」，给出四个未决问题的候选协议、可执行实验与决策输入；不是已定决策。

> 范围变更（2026-11-01）：创始人决定 RSI 同时实现完整 Agent runtime。本文「RSI 只拥有评测/提案/监控作业」的边界假设已被取代；评测协议、归因、适配器与 Workflow 契约仍然有效。见 [范围决策笔记](../notes/implemented/architecture/2026-11-01-rsi-scope-decisions.md)。

## 问题

前两轮深研给出了 RSI 与多智能体的机制地图，但没有回答 P0 怎么起步。本轮聚焦四个未决问题：

1. 没有 grader 时，RSI 如何在 10 到 20 个真实任务上判断一次改进值得保留？
2. 一次改进如何归因到具体资产编辑，Memory 应该长什么样？
3. Claude Code、Codex、DSH、Qoder、WorkBuddy 的能力面到底有哪些证据，首个适配目标选谁？
4. Workflow 资产与多智能体评测契约中，哪些能机械强制，哪些只是提示约束？

## 方法与来源

- 编排：Workflow 运行 9 个 agent。4 个子课题各一个深度分析 agent 与一个独立核验 agent，最后 1 个综合 agent；全部使用 Markdown 输出，避免结构化 JSON 解析失败。
- 材料：`references/` 40 个克隆仓库；前两轮深研见 [RSI 深度研究](2026-11-01-rsi-deep-dive.md) 与 [多智能体编排与协作深度研究](2026-11-01-multi-agent-orchestration-deep-dive.md)；语料目录见 [微信 Agent 语料目录](2026-10-31-wechat-corpus-catalog.md)；版本与许可证见 [SOURCES.md](../../references/SOURCES.md)。
- 证据等级：verified、source、docs、assumed、unknown；核验 agent 尝试推翻分析，并检查是否把 assumed 当 verified、把研究代码当产品、把设计提案写成既定决策。
- 未运行任何克隆仓库的代码；本机只做了安装目录与版本探测，没有跑新会话 canary。本文的协议是候选，不是验证结果。

## 结论

### Thesis

这轮研究没有定下 P0 协议，而是把它从「采用若干先进机制」改写成「先立证据分级与可复现契约」。四份报告里真正可采纳的是契约、失败分类、安装账本与泄漏检查；统计功效、资产级归因与记忆收益仍是假设，必须由实机和真实任务校准。

### 评测协议

可采纳的契约来自四个系统：

- RSIHub 的 `EvaluationContractV1` 绑定候选 commit/tree、evaluator tree、task_set_digest、split、repetitions、runtime 与 retry_policy，并生成 contract_id；score 用固定分母，coverage 低于 partial_floor 整次不判，6 类 outcome 区分 candidate_invalid 与 infrastructure_failed。
- Harbor 的 `error_policy` 把「是否重试、是否仍 grade、reward 是否 valid」按异常类型分开；`regrade` 只重跑 verifier，不重跑 agent。
- RSIAgent 在评测前冻结记忆快照、复算 tree_sha256、`host_writeback=false`，并把 PASS/FAIL/UNVERIFIED 三态用于任务判定。
- Harness² 在 judge 输入里扫描 grader verdict marker，judge 失败返回 None 且不进分母；文档明确记录 k=1 时 parallel 与 sequential 的差距是噪声下限，不是结果。

需要修正的三处：

- Harbor 的 `reward_valid` 只出现在定义与测试，聚合仍把 None 当 0；这是向下偏置，不是「把噪声当改进」。
- RSIHub 的契约实际是 21 个字段，不是五元组；missing trial 在 coverage 达标时仍以 0 入分母，与「UNSCORED 不进均值」存在冲突。
- RSIAgent 的三态是 task verdict，不是候选 verdict；candidate verdict 需要 RSI 另设词表。

RSI 的候选协议：

- 任务池：20 条真实任务，冻结 task_id、repo@base_sha、instruction_sha256、allowed_paths、checks（命令、期望退出码、超时）、artifacts、budget、stop_policy、first_read_at。
- split：dev 6、gate 10、sealed 4；n=10 时降为 3/5/2，只允许方向性结论；sealed 不进 proposer、memory 与反馈路径。
- 两臂：B0 为 incumbent bundle，B1 为同 harness 关闭候选；同任务、同模型、同预算，ABBA 交错，每臂 2 次重复。
- 四层词表：task verdict（PASS/FAIL/UNVERIFIED）、trial outcome（completed/invalid/infrastructure）、eval outcome（SCORED/UNSCORED）、candidate verdict（accept/reject/needs-more-evidence）。
- 判定：PASS 需全部预注册正向门通过；FAIL 由任一负向门触发；UNVERIFIED 是默认态；UNSCORED 不进均值、不算 0；missing trial 记 0、分母固定，coverage 不足整次不判。
- 统计：主端点是任务级配对差，按任务重抽样做 10000 次 BCa bootstrap 给 95% CI；二值另给 exact McNemar。δ 由 baseline 3 次重复的 1.96×sd 或最大两两差定。MDE 在 80% power、α=0.05、t 临界下，n=10、sd=0.35 约为 34 个百分点；二值 n=10 需要约 60 个百分点；gate=5 的 exact McNemar 最多 p=0.0625，sealed=4 最多 p=0.125。
- 不能声称：小于 20 到 30 个百分点的提升；1 到 3 个任务差异的显著；跨仓、跨语言、跨 Agent 的泛化；分组或子群结论；零回归；未盲 judge、未过泄漏测试的任何正向结论。以上一律写 UNVERIFIED。

代理信号必须分层，不能合成单一分数：确定性检查（测试、构建）是唯一能直接产出 FAIL 的通道；diff 约束只做否决；用户纠正只做降级（明确否定可把 PASS 打成 FAIL，无抱怨永远不能把 UNVERIFIED 抬成 PASS）；人工 rubric 与 LLM judge 只做确认，并记录盲法与同源风险；行为对比只作归因线索，采用本身不证明编辑有效。

### 归因与 Memory

四套 harness RSI 都没有 identified 的逐编辑因果估计：

- RRSI 把 bundle 的 ΔS 与 ΔC 复制到每条 edit；执行轮退火实际止于 b=2，docstring 的「退火到 1」未实现。
- AHE 做 change 级预测核对，但三套 manifest 格式并存；schema 合规输入会被判 id=unknown、INEFFECTIVE，`still_failed` 只看 flipped，stable-pass 会被误判。
- ModularRSI 一世代一变更加实验级写锁，另有 per-task `is_culprit` 反事实。
- Harness² 用 helped、hurt、no observed effect、confounded，confounded 优先；Shapley 四仓皆无。

候选的 Proposal ledger 与归因协议：

- 每条 proposal 记录 component、hypothesis、predicted_affected、regression_risk、diff、cost、verdict、run_id、asset_tree_sha256、eval_report_sha256。
- 单次单类型 mutation 才允许资产级归因；bundle 必须标 bundle，禁止把 bundle 分数复制给单资产。
- 归因优先级：单编辑 A/B、leave-one-out、n=2 Shapley；交互存在时判 confounded，不硬指 carrier。
- 被拒提案与实现失败分开；后者重试一次后进 taboo；negative evidence 回喂 proposer。

Memory 侧只有 HL-Mem 同时机械化写权、证据门槛与失效；RSIAgent 有 Actor 独占写、冻结快照与 8-gram 隔离；EverOS 有物理分区；MemOS 有 ACL 与 version；Hindsight 有 proof_count 但服务端不在克隆内。「五系统共性」是 RSI 透镜，不是事实。

候选的 Memory envelope v0：

- 字段：kind（fact、observation、experience、skill）、layer_owner、scope、write_grant、owner、evidence、valid_from/valid_to、recorded_at/observed_at、confidence、conditions、supersedes、status、expires_at、content_hash、eval_refs、derived_from。
- `scope` 是生命周期与检索分区，`write_grant` 是来源许可，两者必须分开；scope 不是权限边界。
- 证据门槛：quote 可定位、结构化数字严格一致；密钥、恢复码、一次性操作快照硬拒绝；PASS 与 FAIL 都可学习，但 FAIL 不得记成 verified success。
- 生命周期：expires_at 由 scope、importance、slot、valid_to 计算；supersede 链保留历史；archive 清索引但保留证据；forget 走删除闭包加 tombstone。
- 跨 Agent 共享默认关；EverOS 路径含宿主常量 `app_id`，跨宿主默认不共享。RSIAgent 的 8-gram 是英文词 shingle（`[a-z0-9]+`），中文任务几乎不命中，RSI 必须补字符 n-gram。

### 适配器矩阵

事件数按核验后的口径：Claude Code 2.1.311 为 33（还原源码 27，应降为 source）；Codex 12（11 是 wire 枚举，漏 SessionEnd）；DSH 事件矩阵 82；Qoder Desktop 0.4.11 为 runtime 28 / SDK 18 / docs 23 / UI 10，Qoder IDE 与 CLI 均未安装；WorkBuddy `HookEvent` 枚举 28（14 只是子集数组）。

| 宿主 | skills | rules | hooks | MCP | subagents | memory | 安装通道 | 证据 |
|---|---|---|---|---|---|---|---|---|
| Claude Code | `.claude/skills`、`~/.claude/skills` | `.claude/rules`、CLAUDE.md 四层 | `settings.json`，33 事件 | `.mcp.json`、`~/.claude.json` | `.claude/agents` | `~/.claude/projects/<slug>/memory/MEMORY.md` | `claude plugin install/uninstall` | verified，源码为还原版，需对 2.1.311 复核 |
| Codex | `$CODEX_HOME/skills`、`~/.agents/skills`、项目 `<cwd>/.agents/skills`、`$CODEX_HOME/skills/.system` | `$CODEX_HOME/AGENTS.md` 与项目链 | `$CODEX_HOME/hooks.json`、`.codex/hooks.json`、plugin hooks，12 事件 | `$CODEX_HOME/config.toml` | `$CODEX_HOME/agents`、`.codex/agents` | `$CODEX_HOME/memories` | `codex plugin add/remove` | verified，0.163.0 与源码一致 |
| DSH | 5 级 roots，含 `.dsh/skills` 与 `.agents/skills` | `$DSH_HOME/AGENTS.md` 与项目链 | `dsh-hooks-claude-code`、`dsh-hooks-codex`；native event bus，82 事件 | `dsh-mcp-client` | `packages/subagent/*` | 未见内建；第三方 MCP | `dsh plugin --profile <p> add/remove` | verified，0.2.1-rc.5 与源码一致 |
| Qoder Desktop 0.4.11 | Desktop 已装；skills 根待手测；IDE/CLI 未装 | `.qoder/rules`、`QODER.md`（IDE/CLI 文档） | `settings.json`，runtime 28 / SDK 18 | `settings.json` 的 `mcpServers` | `~/.qoder/agents` | `~/.qoder/memory/MEMORY.md`（CLI 文档） | 仅 GUI marketplace；无 CLI API | verified(bundle)+docs；加载未测 |
| WorkBuddy | `~/.workbuddy/skills`；5.7+ `~/.workbuddy-ai/skills` | 项目 `.codebuddy/rules`；`~/.workbuddy/rules` assumed | `settings.json` 与 plugin hooks，28 事件 | 首存在三文件与项目 `.mcp.json` | `.codebuddy/agents`、`~/.workbuddy/agents` | 项目 memory 的 `MEMORY.md` | 仅 GUI marketplace | source(bundle) + verified(local)，根分裂 |

三个必须分开的歧义：

- Qoder 要分 Desktop、IDE 与 CLI：本机 0.4.11 是 Qoder Desktop（`com.qoder.app`），不是 IDE 或 CLI；IDE 只剩 cache 与 prefs，CLI 未安装。Desktop 的 skills 根、hook 投递与 additionalContext 需 GUI 手测；IDE 与 CLI 只有文档与 spec-kit 描述符，不能把 Desktop 证据当 IDE 或 CLI 证据。
- WorkBuddy 要分旧根与 5.7+ 新根：本机 5.3.14 以 `~/.workbuddy` 为主，teamai 只对 5.7+ 的 `.workbuddy-ai/skills` 有已验证交付，rules、hooks、MCP、agents 仍要求旧根；根切换还受 `WORKBUDDY_CONFIG_DIR` 与发行版影响。
- Claude Code 要分还原源码与本机二进制：`claude-code-999.0.0-restored` 是 source map 还原，不能当作 2.1.311 的逐行事实，hook 事件、plugin 清单与 memory 路径都要在 2.1.311 上复跑。

「安装成功」不能定义为文件已写。验收分四层：L0 静态（文件、schema、哈希、幂等）、L1 加载（新会话发现 skill、注入 rule、触发 hook）、L2 行为（同一任务有无资产的遵循率与成功率差异）、L3 指标（跨会话纠正、返工、token）。P0 只要求 L1。

A1 canary：安装 no-op skill 与 SessionStart 或 UserPromptSubmit hook，hook 输出带 nonce 的 additionalContext；新会话问「RSI canary 是什么」，精确回复即通过。卸载后同一 prompt 必须失败，并做磁盘残留扫描。Claude 用 `claude -p ... --output-format json`；Codex 用 `codex exec --json ...`；DSH 用 `dsh --profile headless ...`；Qoder 与 WorkBuddy 必须在 GUI 新会话手测。

首个适配目标排序（候选）：Claude Code 先跑通，Codex 做可复现对照，DSH 做深度插件形态；Qoder 与 WorkBuddy 只做探测，不排期。Claude 的价值最高但源码漂移，Codex 的证据最干净。

候选 CapabilityProbe 字段：host、host_version、scope、surface、path、format、evidence、probe_kind（file、exec、hook）、loadable、injectable、observable、observed_at。InstallLedger 字段：bundle_id、host、host_version_range、scope、files（path、sha256、ownership）、config_patches（file、pointer、before_hash、after_hash）、rollback_dir、tombstone、rsi_version。

### Workflow 与多智能体评测契约

可机械强制的部分：

- Raven 的 playbook 三段式与图级 confirm；HiRoute 的 permit、期限与幂等发送意图；spec-superflow 的 transition matrix 与哈希收据；Agno 的 HITL row 与条件写；Harbor 的 artifact 清洗；RSIAgent 的 mount 隔离。
- 这些是代码级边界，可以作为 Workflow 资产的 gate 语义参照。

需要降级的部分：

- Raven 没有 LKG，坏 playbook 只进 `_refused`；gate 在没有 ask channel 时 fail-open；stint 只在第 1 轮 gate；evolver 的 immutable path guard 是「evolver-immutable」，不是 human-immutable。
- HoH 的 danger-full-access 需要显式 env opt-in；Agno 的 OnReject 与 OnTimeout 只有 skip、cancel、else、retry，没有 stop 或 expire；Harbor 的 `ErrorPolicy.grade` 与 `failure_cause` 除测试外无消费者，regrade 也不要求 source 成功。
- 「硬控制只在运行时」是 inference，不是 code-confirmed；计划与判定内容仍由模型产出。

Workflow v1 候选：声明式 YAML front matter 加 Markdown body，严格变量 schema，last-known-good，步骤类型只收 prompt、check、gate、handoff；v1 不收 executable primitive；若未来收，必须单列 kind、本地信任根、沙箱与 digest 引用。Workflow A/B 依赖适配器与评测，不能先于 E1 与 E2。

多智能体评测契约候选：角色可见性矩阵（设计提案，不是跨项目事实）、judge 白名单、fail-closed、四态判定、artifact 消毒（setuid、symlink、hardlink、special file）、canary 泄漏测试、regrade。RSIAgent、spec-superflow、Harbor、JevAgentHarness 提供机械边界；Raven 的 owns 与 appends、HoH 的 public-only、AGENTS.md 文字只是提示约束。

### 先做什么

以下按依赖排序，不是对决策 #8 路线 A/B/C/D 的选择。

1. **冻结契约与词表**（可立即做）：EvalContract 与证据包、四层词表、PASS/FAIL/UNVERIFIED/UNSCORED 加 CANDIDATE_INVALID/INFRASTRUCTURE_FAILED、missing 决策表、report schema、CapabilityProbe 与 InstallLedger。
2. **单宿主装、卸、回滚加 A1 canary**（需要实机）：Claude Code 2.1.311，user-scope no-op skill 加 SessionStart hook 加 rule canary；Codex 作可复现对照；依赖第 1 步的 ledger。
3. **10 到 20 条真实任务池加 baseline 3 次重复**（需要真实用户任务）：冻结 task_id、repo@sha、instruction_sha256、allowed_paths、checks 与 budget；测任务级方差、δ、MDE 与 grader 覆盖率。
4. **Proposal ledger 与 Memory envelope v0**（schema 可立即做，验证需真实轨迹）：append-only prediction event 与 eval job 哈希绑定、scope 与 write_grant 分离、证据 gate、supersede tombstone、跨 Agent 分区默认关；用 10 条历史提案回放。
5. **Workflow v1 最小纵切**（需要实机加任务）：prompt、check、gate、handoff，v1 不收 executable primitive；验证宿主 pause/resume、gate 无通道时的 stop/deny/expire、崩溃恢复；依赖第 2、3 步。

### 实验设计

| 实验 | 步骤 | 指标 | 通过标准 | 失败模式 |
|---|---|---|---|---|
| E1 三宿主装、卸、回滚 | Claude、Codex、DSH 各 5 轮 install → canary → uninstall → negative canary → rollback | 正负 canary 通过率、残留字节、配置基线哈希、耗时 | 100% 正 canary、0 残留、负 canary 必失败 | hooks 信任、配置合并损坏、plugin cache 版本漂移 |
| E2 评测校准 | 20 任务 × 3 次 baseline 加 2 臂 × 2 次 | sd(d)、t 临界下的 δ 与 MDE、coverage、UNVERIFIED 率、成本 | coverage=1 且 MDE 可复算 | sd 过大、MDE 高于单资产可信效应 |
| E3 judge 四臂 | 20 好加 20 坏候选，J0 fail-open、J1 fail-closed、J2 UNVERIFIED、J3 确定性优先 | false accept/reject、UNVERIFIED 率、人工一致率、成本 | false accept 不超过 5% 且不劣于人工基线 | 无 ground truth、同源偏差、检查输出泄漏 |
| E4 归因恢复 | 植入 1 条已知有效、1 条已知无效编辑，比较 single、bundle、LOO、n=2 Shapley | 误归因率、confounded 检出率、成本倍数 | LOO 在交互存在时判 confounded 而非硬指 carrier | 交互不可分、2^n 成本失控 |
| E5 泄漏与写权 | 1/2/3 个精确 8-gram 加改写、中文字符 n-gram；memory、handoff、日志、git、env 埋 canary；8 来源 × 7 kind 断言 | 召回、误杀、受限来源违规 | 精确 3-gram 100%、canary 零泄漏、违规为 0 | 中文切分漏检、canary 误杀、scope 与 write_grant 混淆 |

### 决策输入

- **决策 #8 TraceEvent 层级与 P0 起手顺序**：三层还是五层看 10 条 Claude 加 10 条 Codex 真实会话的字段填充率，至少三层 80% 才上五层；契约与 canary 可并行，资产库依赖前两者；「不碰宿主任务状态」需与决策 #14 及架构 Scheduler 同批裁。
- **决策 #9 Eval 协议与判定词表**：可采纳契约、四层词表、missing 分类、coverage 披露、judge 隔离与 fail-closed；统计参数必须由真实任务校准；P1 只允许方向性结论，P2 才要求统计显著；二值端点与 sealed=4 不能当门。
- **决策 #10 Memory schema 与库治理**：HL-Mem 只提供单系统机制，不是跨系统共性；schema 先拆 scope 与 write_grant，补 prediction/evidence refs 与 tombstone；跨 Agent 共享默认关，是否承诺见决策 #16；记忆是否提升成功率是 unknown。
- **决策 #11 Workflow 资产与可执行 step**：声明式资产与宿主运行时的切分有代码支持；v1 是否收 decision 节点、是否收 executable step、五层或三层信封均为开放项；若收 primitive 必须单列 kind、本地信任根、沙箱与 digest。
- **决策 #12 本地信任根与外部副作用回滚**：信任必须来自本地显式用户动作，模型文本不能推导；TOOL_CONFIG 默认 L3，是否一律禁止自动应用仍是决策 #15；外部副作用 v1 可考虑只读或禁用自动应用，需要幂等键、回执与 result_unknown。

### Unknowns

真实任务中具备确定性 grader 的比例、任务级方差、用户纠正的延迟与跨会话归属；Claude 2.1.311 与还原源码的差异、Codex `exec` 是否触发全部 hooks、DSH 原生 hook 与 memory 边界、Qoder IDE 与 CLI 的 payload 差异、WorkBuddy 新根是否覆盖 rules、hooks、MCP；同源 judge 的实际误接受率、中文 canary 召回、检查输出泄漏；记忆与 Workflow 是否真的提升成功率、宿主能否在 step 边界暂停续跑；跨 Agent 迁移与 20 条任务的聚类方差；Hindsight 服务端语义与 MemOS 检索相关性；ModularRSI 的 CC BY-NC 许可边界。

## 证据与出处

| 结论 | 主要来源 | 核验状态 |
|---|---|---|
| 契约、固定分母、失败分类可采纳 | RSIHub `src/evolve/evaluation/contract.py`、`results.py`；Harbor `src/harbor/models/trial/error_policy.py`、`trial/regrade.py` | code-confirmed；RSIHub 字段数与 missing 语义已更正 |
| 三态与冻结快照 | RSIAgent `benchmarks/osworld/task.py`、`core/self_evolving_loop.py`、`explore/commit.py` | code-confirmed；三态是 task verdict |
| 无真值选择与噪声下限 | Harness² `core/selection.py`、`core/judge.py`、`core/report.py` | code-confirmed |
| 统计功效数字 | 本轮推导，依赖 sd 与正态或 t 假设 | 未实现，标 unverified |
| 归因机制 | RRSI `selection.py`、AHE `evolve.py`、ModularRSI `self_evo/online_evo.py`、Harness² `library.py` | code-confirmed；无 Shapley |
| Memory 机制 | HL-Mem `ingest/admission.py`、RSIAgent `explore/commit.py`、EverOS `docs/storage_layout.md`、MemOS ACL | code-confirmed；跨系统共性为 inference |
| 适配器事件数 | Claude 2.1.311、Codex 0.163.0、DSH 0.2.1-rc.5、Qoder Desktop 0.4.11、WorkBuddy 5.3.14 | verified/source/local；还原源码与二进制差异需复核 |
| Workflow 机械边界 | Raven `dag_runner.py`、HiRoute `permit`、spec-superflow `execution-plan.mjs`、Agno HITL、Harbor artifact 清洗 | code-confirmed；Raven LKG、gate fail-open 已更正 |

## 适用边界

- 本文基于 40 个参考仓库与 9 个研究 agent 的静态阅读；没有运行 canary、没有真实任务池、没有统计校准。
- 评测的数字（MDE、δ、false accept 阈值）是候选假设，不是实测；P1 只能作为方向发现器，不能当统计门禁。
- 适配器矩阵的 verified 指源码或本机安装目录可见，不等于新会话加载生效；Qoder 与 WorkBuddy 的 GUI 面仍需实机手测。
- 归因、Memory 与 Workflow 的收益仍是 unknown；本文只给出协议与实验，不承诺效果。
- 所有协议与优先级均为候选，不是决定；决策 #8 到 #16 仍待 [决策计划](../plans/2026-10-31-rsi-open-decisions.md) 定稿。