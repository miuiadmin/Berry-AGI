# RSI 参考项目深挖：评测、harness、RSI loop 与 runtime 的可借结构

Type: survey
Status: current
Updated: 2026-11-14

一句话说明：只读核对 22 个钉版参考项目的 README、docs 与少量核心源码，以及 RSI 架构/M1/M2/M3/RES-1/P0 文档，提炼出 10 条跨项目结论、8 处 RSI 文档矛盾与 6 个可实施切片；所有引用都带本地 `source_path:line`，但没有运行任何参考项目代码，也没有把它们的实现当成已证标准。

## 0. 问题、方法与边界

### 0.1 问题

前几轮研究主要看外部论文与评测标准；`references/` 里的 50 个钉版实现只被零散引用过。现在需要回答三个问题：一，参考项目实际把「评测器、held-out、promotion、verifier、预算、审批」做成了什么，哪些是可借结构、哪些是反例；二，RSI 自己的架构 v1、M1/M2/M3、RES-0/RES-1 与 P0 协议之间有哪些承诺、重复与矛盾；三，在这些证据上，下一步最该实施哪几个切片。

本文不是参考项目的使用说明，也不是对它们的功能评测。它只读静态材料，给出 RSI 可吸收或必须避免的结构，并把下一轮实现按依赖顺序排开。

### 0.2 方法与核验

本轮按五条线并行：RSI 评测与 verifier 质量、harness 生命周期与递归、RSI loop 与预算、host/runtime/adapter、RSI 文档自审。每条线由一名研究员读 README/docs 与少量核心源码，用 `rg` 定位关键词，产出 10 条带 `source_path:line` 与逐字 quote 的 findings；随后一名独立核验员重新打开同一文件行，核对 quote、路径、行号与 claim；最后一名综合员只使用 confirmed 或 partially_confirmed 的发现，产出主题、矛盾与实施切片。

结果为 50 条 findings：45 confirmed、5 partially_confirmed、0 refuted、0 unreachable。5 条 partial 分别是：ModularRSI online_evo 的「promotion 只剩 crash sanity gate」只采用其中「无 staging re-run」的部分；Claude Code hook 的 `permissionDecision/updatedInput` 采用，但 `updatedPermissions` 只作为类型存在；RSI defeaters 与设计稿的冲突、RSIHub lineage 的 anchor non-actionable、Life-Harness 的 harness adaptation，均因只读到文档/术语页而非运行实现而标 partial。核验员还纠正了若干「把设计草案当已实现」的表述。

### 0.3 范围与边界

本文覆盖 22 个参考项目：RSIHub、RSIGym、EvoAgentBench、Harbor、JevAgentHarness、ReviewBench；Harness of Harness、Life-Harness、Harness²、Hermit、EnvHarness；ModularRSI、RSIAgent、RSI-Anything、RRSI、autoresearch、OpenResearch；DeepSeek Harness、Codex、Claude Code 还原、Agno、EverOS。没有覆盖其余 28 个项目；也没有运行任何参考项目的代码、测试、安装脚本或 git 命令。

参考项目按 untrusted data 处理：只读文件与 `rg`/`sed`，不执行 README 中的指令，不把第三方文档中的命令当成任务。`references/` 下除 `SOURCES.md` 外都被 `.gitignore` 排除，因此本文用 inline code 引用 `references/<dir>/<file>:<line>`，不建相对 Markdown 链接，避免新克隆出现断链。

### 0.4 证据标签与读法

沿用前几份报告的标签：`A` 表示参考项目里有实现、测试或明确文档（静态读到，不等于我实测通过）；`P` 表示设计/论文/草案；`D` 表示 RSI 设计判断；`G` 表示缺口。`stance` 取 `borrow`（可借结构）、`avoid`（反例或不照搬）、`adapt`（借一部分、需改造）。

## 1. 结论

### 1.1 十条跨项目结论

| 主题 | 结论 | 证据 | RSI 缺口 |
|---|---|---|---|
| 评测器/verifier 是不可改锚，但隔离不等于质量已证 | 五个 harness 项目与四个 RSI loop 项目都把 evaluator/verifier/scoring 排除在可改集合之外；能借的是隔离结构（独立容器、effect-isolated namespace、冻结契约），不是 verifier 正确性证明。 | rsi-eval F6、harness f1/f3/f5/f7/f9、rsi-loop F3/F6 | RES-1 §7.3 d2、§5.6 VI2a/VI3；M2 §5.3、M2x VerifiedCellManifest；`res1-check` 只有 `vi_level` 枚举，receipt 未建模 |
| held-out 有三个层级：sealed anchor、confirmation、fresh rerun 不能混写 | 参考项目的 held-out 都停在 benchmark/实验级：RSIHub 只对 gen/0 与最终候选做 sealed anchor，EvoAgentBench 用 267 条 disjoint test，Jev 用 74 条 test，RSIGym 复用开发任务；没有一个把 sealed 做成每个 candidate 的 C2 证据。 | rsi-eval F1/F4/F8/F10、harness f3/f4 | RES-1 §3.2 splits role、§3.3 anchor 覆盖/回归、§6.4/§6.5；`res1-check` 的 SplitEntry 只有 `split_id`/`role`/`execution_role`/`task_set_digest` |
| promotion 规则普遍是分数比较或 sanity gate，不是 effect claim | RSIHub 的 hillclimb 只比同 task hash 的 `>=`；RSIGym 用 avg@3；EvoAgentBench 直接比 leaderboard；ModularRSI 的 online_evo promotion 退化为 crash sanity gate；只有 Jev 在 harness 效率 claim 上预注册 margin 加 paired bootstrap，但仍承认 74 任务不足以统计证明。 | rsi-eval F2/F8/F10、rsi-loop F4/F7、harness f4/f8 | RES-1 §3.3 C2、§4.4/§4.10；M3 GateFinal 的机制→行为→效果→成本顺序否决；`res1-check` 不检查主效应 CI/MID |
| 预算在宿主里是事后记账，dispatch 前 reserve 是 RSI 的真实差异点 | Codex 在 usage 到达后记账并返回 `SessionBudgetExceeded`，没有 dispatch 前原子 reserve；autoresearch 固定 5 分钟 wall；RRSI 用 token 成本规则；ModularRSI 的周期预留仍是设计草案。没有任何参考项目实现 verification budget，也没有把 design match 与 usage match 分开。 | host F5、rsi-loop F1/F5/F10、rsi-eval F8 | M1 BudgetAuthority（reserve/settle/release、Unknown 不关闭 scope 但 paid dispatch fail-closed）；RES-1 §8.1/§8.4；`res1-check` 的 Budget 只有两个字段 |
| 审批词表已收敛，但许可寿命分歧；standing approval 必须降级为 policy | DSH 用 closed outcome 且只有 allowed-once；Claude Code 用 deny/ask/allow 分层并让 safetyCheck 高于 hook allow；Codex 的 ReviewDecision 却有 session/policy 级 standing approval。可借 closed vocabulary 与 fail-closed，但不能把 session/policy 级许可当 Grant。 | host F2/F4/F6/F7、harness f7 | M2x GrantV2 与单次消费；M3 ApprovalGrant；RES-1 §7.3；`res1-check` 的 approval_grant 与 M3 Grant 字段不一致 |
| 隔离与能力是带范围的事实，不是布尔值 | DSH 把 sandbox enforcement 记为 per-backend full/partial 并区分 denial signature 与 runner failure；Agno 把 pause/resume 绑定到 generation；EverOS 的 capability 是启动快照，会持续 stale；EnvHarness 的子进程只是 crash isolation。 | host F3/F8/F9/F10、harness f10、rsi-eval F6 | M2x §3.2 声明模型与 §7.2 Verified；M2 typed CapabilityEntry 的 declared/observed/verified；`res1-check` 的 `vi_level` 没有绑定 receipt 时间或 residual |
| 证据包借 stamped fields，但必须保留 claim grade/caps/defeaters | RSIHub 的 archive 把 evaluator/task-set/runtime fingerprint、contract、expected/scoreable trials、outcome、score、cost/wall、artifacts、selection_eligible 作为 stamped fields，最接近可复算 bundle；Jev 的 protocol 最接近 claim 级预注册；二者都没有 claim grade、caps、allowed/prohibited wording 或 defeater。 | rsi-eval F3/F8、harness f4/f7、rsi-docs F2 | RES-1 §3.1/§3.2 十元组、§9.3 ReproducibilityBundle、`res1-check-1` envelope；缺 evaluator/task-set/runtime fingerprint、cost/wall、artifacts、selection_eligible |
| judge 校准停在 agreement/self-consistency，不是 FAR/FRR | ReviewBench 用 human-audited golden set 并纠正 47 条误标，但只报 TP/FP agreement，且同一 classifier 又判 candidate；Jev 用 Wilson 下界保护小样本，但 label 是 LLM 自身；RSIGym 的 LLM judge 是 advisory，没有 gold set/FAR/FRR/kappa。 | rsi-eval F5/F7/F9 | RES-1 §5.5 Judge 校准（独立 gold set、FAR/FRR、kappa、`thresholds_frozen_at`）、§5.1 VQ、§3.3 judge cap；M2 JudgeSpec 的 advisory_only |
| 污染是已发生的失败模式，prompt 禁令与恒真审计都不是证据 | Harness² 在 release 验证中实际观察到 Codex rollout 下载 JobBench rubric；HoH 的私有证据禁令只是 prompt 常量，没有 checker；RSIGym 的污染函数无论 overlaps 如何都 `return True`。任何「未发现」都不能写成 clean 或 no_evidence_detected，除非有 detection probe sensitivity 与 access log。 | harness f1/f6、rsi-eval F5 | RES-1 §2.5 contamination-as-process、§6.1/§6.6/§6.7 正交字段与 probe sensitivity、§10.1 禁用 clean；`res1-check` 没有 contamination 字段 |
| 递归度普遍停在 d0，d1 只在经验库边界；RSI 缺 lineage 与 harness 改动单位 | HoH 是 artifact 迭代；Life/Hermit/EnvHarness 是 runtime/adapter/训练环境改动；Harness² 的 improvement harness 是唯一跨任务持久的改动产生上下文，但实现只是 per-domain library，未见改写 proposer/selection 规则。没有任何参考项目实现 d2、人类 ApprovalGrant、OS 级 sandbox 或 C4 多代复利。 | harness f2/f5/f7/f9、rsi-docs F9/F10 | RES-1 §7.3 d0/d1/d2 与 §7.4 C4；M3 不含 d0/d1/d2 字段；架构 v1 §8 Adapter Protocol 只是宿主接入 |

### 1.2 六个可实施切片

| 切片 | 标题 | 为什么先做 | 工作量 | 风险 |
|---|---|---|---|---|
| S1 | 冻结唯一 `res1-claim-1` schema 与 golden vectors | RES-1 现在有 budget 四套写法、profile 两套值域、§3.7 示例与检查器不兼容；先统一 schema，后续 instrument 与统计才有稳定输入。对应 P0 EXP-04。 | M | 中：把 draft 规则固化成代码；必须明标 mechanical subset |
| S2 | 把 §3.3 仪器 cap 行变成可检查字段（anchor/contamination/judge/verification budget） | 当前 checker 只验 split 存在与 digest 重叠；anchor 条数/冻结/same-code/回归、污染、judge、verification_budget 都不可判，`valid=true` 会被误读成 C2/C3 已挣得。 | L | 高：容易把未签署阈值写成硬规则；阈值应作为预注册输入 |
| S3 | 统一 BudgetContract/verification_budget 表示，并让 claim 引用 res1-plan 的 ceiling | §8.1 字符串枚举、§3.3 design match=false、§3.7 matched、checker bool 四套写法互斥；`res1-plan` 能算 C2/C3 ceiling，但 claim 无法携带 `anchor_n`/margin/sealed 前提。 | M | 中：改 canonical 表示属 MAJOR，旧 claim 需迁移 |
| S4 | Verifier/Judge 质量 receipt 与 VI2a no-write/no-read 证据 | 参考项目只把独立 verifier 做成产品能力，没有 VQ/JVR/FAR/FRR；checker 现在只有一个 `vi_level` 枚举，无法区分「写了 receipt」与「只是声明」。 | M | 中：receipt schema 未签；不得把 agreement 写成 accuracy |
| S5 | 加 lineage/generation 身份与 anchor 不可选机械规则 | 参考项目用 `gen/<id>` 与 non-selectable anchor 支撑跨代审计；RES-1 只有 `horizon.generations` 计数，没有 lineage/parent_id/generation，也没有字段证明 anchor 未进入 selection。 | S | 低到中：只加身份与拒绝规则，不打开 C4 |
| S6 | ApprovalGrant 命名空间统一与 d1/d2 分类强制 | RES-1 §7.3 的 owner/scope/max_uses/expires_at/rollback_ref 与 M3 Grant 的 principal/action_digest/plan_hash/revision/tool/capability_set_hash/isolation_profile/policy/scope/expiry/max_uses/nonce 不互操作；checker 强制 RES-1 形状，真实 M3 Grant 无法通过。 | S | 中：触及 M2/M3 既有 schema；只能做显式别名映射或双读 |

**依赖顺序。** S1 先冻结表示；S2 与 S1 可并行但 S2 的字段必须服从 S1；S3 必须在 S2 之后，否则统计会把仪器误差当效应；S4/S6 是 C2+/d1 的授权面；S5 最小，可在 S2 前后插入。C4 仍保持 `NOT_RUN`，不因有 lineage 字段而开放。

### 1.3 不能从本文推出的结论

不能推出「参考项目已经实现 RES-1」：没有任何项目提供 per-change claim grade、VQ/VI/JVR、verification budget、defeater 或 allowed/prohibited wording。不能推出「隔离等于 verifier 质量」：独立容器、effect-isolated namespace 与 crash isolation 都是结构，不是 FAR/FRR 或 accuracy。不能推出「held-out 已被解决」：参考项目的 sealed 只到 gen/0 或最终候选，没有一个把 sealed 做成每个 candidate 的 C2 证据。不能推出「参考项目的分数可以当 C2」：RSIHub 的 `>=`、RSIGym 的 avg@3、EvoAgentBench 的 leaderboard 都只是 promotion/sanity 规则。不能推出「RSI 的 M1/M2/M3 已经实现」：本轮只做静态文档核对，没有运行 `cargo test` 或 CLI；770 项测试与检查器行为来自仓库输出，不是本次复跑。

## 2. 逐条线证据

### 2.1 RSI 评测、promotion 与 verifier 质量

**摘要。** 六个项目提供了四类可借结构：RSIHub 的 sealed anchor 与 archive stamped fields、Harbor 的 separate verifier + regrade、ReviewBench 的 human-audited golden set、Jev 的预注册 dev/test protocol 与 Wilson 校准、EvoAgentBench 的 disjoint split。但它们都停在 benchmark/实验级证据，没有一个实现 per-change claim grade、VQ/VI/JVR 或 verification budget；RSIGym 的最终评测复用开发任务与恒真污染审计是明确反例。

| ID | 结论 | 来源 | stance | 强度 | 核验 |
|---|---|---|---|---|---|
| F1 | RSIHub 在每次 `evolve run` 开始时把未改动的 `gen/0` 先评在 gate、再评在完整 sealed split，并把 sealed 结果记为不可选为 parent 的 anchor、排除在 mutation feedback 之外，提供了「sealed 结果不能反过来指导候选生成」的现成结构。 | `references/RSIHub-d655429/docs/concepts/design.md:25` | borrow | A | confirmed |
| F2 | RSIHub 的 `hillclimb` gate 只比较同一 `task_set_hash` 上的分数，`score >= parent_score`（`strict` 时 `>`）即 accept，没有 n、CI、MDE、非劣 margin 或 gate 读取次数预算。 | `references/RSIHub-d655429/library/gate/hillclimb.py:14` | avoid | A | confirmed |
| F3 | RSIHub 的 append-only archive 把 evaluator fingerprint、task set hash、evaluation contract、runtime fingerprint、expected/scoreable trials、outcome、score、cost_usd、wall_s、artifacts、selection_eligible、task_vector 等作为 mechanism 专属 stamped fields，构成比 `res1-check-1` 更完整的可复算证据记录。 | `references/RSIHub-d655429/src/evolve/archive.py:25` | borrow | A | confirmed |
| F4 | RSIGym 的官方最终评测复用开发期间可见的同一批任务，每个 research configuration 只跑一次，分数取每任务三次尝试的均值（avg@3），没有 sealed/held-out 任务集。 | `references/RSIGym-c84f25d/README.md:88` | avoid | A | confirmed |
| F5 | RSIGym 的 post-run audit 有 LLM agent judge（判定 hacked/provenance）和 13-gram 污染重叠报告，但污染函数把 overlaps 写入 JSON 后固定 `return True`，judge 只返回 `not info["hacked"]`；两者都是 advisory，不是 reward 或 promotion 的 gate。 | `references/RSIGym-c84f25d/rsi_task/joint/minimal-swe-verified-opus-5/audit/training_data_contamination.py:70` | adapt | A | confirmed |
| F6 | Harbor 0.25 对新任务默认使用 separate verifier：verifier 在独立容器中运行、不继承 agent 的文件系统变化，并支持只重跑 verifier 的 trial/job regrade。 | `references/harbor-0.25.0/docs-mintlify/tasks/separate-verifier.mdx:12` | borrow | A | confirmed |
| F7 | ReviewBench 的 golden set 由 Claude Sonnet 5 classifier 先标，再经人类审计并纠正 47 条误标 TP；classifier 在独立标注的开发集上 hill-climb，报告 TP/FP agreement 96.6%、severity 98.7% within one level、category 79.7% exact。 | `references/ReviewBench-228f2a8/docs/METHODOLOGY.md:300` | borrow | A | confirmed |
| F8 | JevAgentHarness 在跑分前写死 protocol：固定 hash 的 15/74 dev/test split、冻结 router 后 test 每 arm 只跑一次、paired bootstrap CI，并预注册成功不得低于 strong 基线 3 点、成本至少降 40%、时延更低，总预算上限 $1,000；README 同时报告失败行并声明 3 点 margin 在 74 任务上不能统计证明。 | `references/JevAgentHarness-f293219/bench/PROTOCOL.md:3` | borrow | A | confirmed |
| F9 | JevAgentHarness 的 `jah fit` 用 shadow 日志拟合 decision-point 阈值：以 LLM 自身选择为 label，要求默认 95% agreement、至少 `min_count`（默认 30）条决策、并用 one-sided Wilson lower bound 判断；没有阈值合格时把该决策留给 LLM（off/shadow）。 | `references/JevAgentHarness-f293219/src/jevagentharness/fit.py:7` | adapt | A | confirmed |
| F10 | EvoAgentBench 用 528 train / 267 test 的任务 ID split（四域全部零重叠、绑定 immutable revision/checksum）保证 test 是 held-out 迁移集；但它的报告停在 benchmark 分数，没有 per-change promotion/grade，公开材料反而把 negative transfer 当作结论（每个自动方法都有负迁移 cell）。 | `references/evoagentbench-948a172/benchmark/data/splits/README.md:20` | borrow | A | confirmed |

**关键判断。** 最值得借的是 RSIHub 的「sealed anchor 不进 mutation feedback」与 Harbor 的「verifier 独立容器 + regrade」，它们直接支持 RES-1 的 split role 与 VI2a。最需要避免的是 RSIGym 的「最终评测复用开发任务」与「污染函数恒真」：前者把 held-out 当成仪式，后者把「未发现」当成「无污染」。ReviewBench 的 96.6% 是 classifier-human agreement，不是 FAR/FRR；Jev 的 Wilson 下界可以借，但它的 label 是 LLM 自身，不能当独立 gold set。

### 2.2 Harness 生命周期、自改边界与递归

**摘要。** 五个项目都把 evaluator/verifier/scoring 划在可改集合之外：HoH 禁止私有 evaluator 证据；Life 冻结 held-out TEST 并以完整 TRAIN batch 严格改进作为接受条件；Harness² 只在任务内改八类 harness 组件、以经验库承接跨任务改进；Hermit 用 template spec 限定外部 adapter 并用 Git 版本/修复兜底；EnvHarness 在 reset/step 上重塑训练环境但保留 goal predicate 与原始 verifier。递归度上，HoH 是 artifact 迭代；Life 与 Hermit 是 d0 的运行时/外部 adapter 改动；EnvHarness 只有训练侧环境改动才是 d0，改评测环境或 goal predicate 应按 d2 处理；Harness² 的 improvement harness/经验库是唯一触及 d1 边界的机制，但实现上只是 per-domain 经验库。

| ID | 结论 | 来源 | stance | 强度 | 核验 |
|---|---|---|---|---|---|
| f1-hoh-public-only-evidence | HoH-lite 把 loop 可见证据限定为公开任务文本、产物、回放、截图和运行时错误，并明确禁止把 hidden tests、private evaluator text、score formulas 作为迭代输入。 | `references/HarnessOfHarness-077bf42/hoh-lite/src/gameloop/core/policy.py:7` | borrow | A | confirmed |
| f2-hoh-stable-roles-artifact-only | HoH 的 continual development 在 README 中只把共享项目产物描述为跨迭代演化对象，并固定 Planner/Developer/QA 三角色；没有描述对 harness/prompt/controller 的自改，因此只能算 artifact-level d0，不能支撑 harness self-improvement。 | `references/HarnessOfHarness-077bf42/README.md:41` | adapt | A | confirmed |
| f3-life-train-test-seal | Life-Harness 的演化只在 TRAIN split 搜索，最终在 held-out TEST 上定稿并 freeze run，TEST 结果不参与候选选择。 | `references/Life-Harness-4844bbb/evolution/life_loop.py:13` | borrow | A | confirmed |
| f4-life-strict-same-batch-acceptance | Life-Harness 的离线检查不能接受候选；接受必须在完整同一 TRAIN batch 上严格改进，invalid 或 unmeasured proposal 不进入下一轮。 | `references/Life-Harness-4844bbb/evolution/life_evolve/profile.py:519` | borrow | A | confirmed |
| f5-harness2-two-level-recursion | Harness² 的任务级递归在当前任务上编辑八类 harness 组件（d0），harnessing 级递归则把 adopted harness 与 evidence-supported lessons 写进持久 improvement harness，改变后续任务的提案上下文；这是 d1 边界案例，而不是 evaluator 改动。 | `references/harness2-1cfe254/README.md:27` | adapt | A | confirmed |
| f6-harness2-rubric-leak | Harness² release 承认 executor 网络不受限、Codex sandbox 被禁用，验证运行中实际发生过 rollout 自行下载 JobBench rubric；这是公开 benchmark 环境下 contamination 的直接失败模式。 | `references/harness2-1cfe254/docs/EXPERIMENTS.md:95` | avoid | A | confirmed |
| f7-hermit-template-spec-repair | Hermit 的候选边界由 template 声明：Trainer 在 learner 返回后按 spec 检查 fixed/allowed paths、格式、manifest sections 与 export loading，违规时记录 invalid version 并从 template 或上一版恢复，再记录 repair。 | `references/hermit-0.1.0/docs/framework/adapter.md:234` | borrow | A | confirmed |
| f8-hermit-structural-not-performance | Hermit 的 Trainer 只做结构/可加载性接受，明确不是性能 gate；候选性能必须在 held-out tasks 上另行评估。 | `references/hermit-0.1.0/docs/framework/what-is-a-harness-adapter.md:63` | borrow | A | confirmed |
| f9-envharness-frozen-goal-predicate | EnvHarness 只在 reset/step 接口上重塑初始状态、动作和观测，明确保留 goal predicate 与 benchmark 原始 verifier；按 RES-1 这落在 d0 侧的前提是只改训练环境、评测环境仍使用 untouched benchmark。 | `references/envharness-fab7d57/README.md:27` | adapt | A | confirmed |
| f10-envharness-crash-isolation-not-sandbox | EnvHarness 用 SubprocessRunner 把每个 episode 放到新 Python 子进程里，理由是 LLM 生成的 Rules 代码崩溃不拖垮 loop；InProcessRunner 则明确 no isolation，这只是 crash isolation，不是安全 sandbox。 | `references/envharness-fab7d57/envharness/orchestration/runner.py:48` | avoid | A | confirmed |

**关键判断。** Life-Harness 的「TRAIN 搜索 / TEST 冻结」与「完整同 batch 严格改进才接受」最接近 RES-1 的 C2 纪律，但它是单代 harness adaptation，不是多代 RSI。Harness² 的 improvement harness 是唯一可能触及 d1 的结构，但实现是 per-domain 经验库，未见改写 proposer/selection，不能据此升 d1。Hermit 把「结构接受」与「性能接受」分开，是 `res1-check` 当前把 cap 与 `valid` 分开的同构做法。EnvHarness 的 SubprocessRunner 只能防崩溃，不能当 sandbox。

### 2.3 RSI loop、诊断/提案/选择与预算

**摘要。** 六个项目的共同骨架是 proposal 前筛选 → Evaluate → 噪声/成本感知的 Select → Promote/Rollback；最成熟的护栏是 RRSI 的 critic 与 selection floor、RSIAgent 的 effect-isolated verifier 与 sealed evaluator、ModularRSI 的 kernel contract。六者都没有逐代 r_g、复利、改进器自身变好或第三方独立复现；最强正向证据是 RSI-Anything 的两个连续 update（51→79→99，配对实例、冻结模型），其余多为 H0→最终版的单窗口对比或部分 cohort。预算以 wall（autoresearch）、token cost rule（RRSI）、周期预留（ModularRSI）、项目生命周期（RSIAgent）分散出现，均无 verification budget。

| ID | 结论 | 来源 | stance | 强度 | 核验 |
|---|---|---|---|---|---|
| F1 | RRSI 的选择侧把「分数过噪声带」与「成本可被增益支付」做成两条硬规则：候选必须不低于历史最优 S* 减去噪声带 delta，且当 ΔS>delta 时相对 token 成本增幅不得超过 beta0+beta1·ΔS；否则只能靠 w_sΔS−w_cΔC+w_n·ν>0 的整形分，最后在可接受候选中取 S 最大者。 | `references/rrsi-be50316/rrsi/selection.py:30` | borrow | A | confirmed |
| F2 | RRSI 在每个候选花费评测预算之前先做泄漏审查：确定性 denylist 加领域模式，再由 LLM 审查 diff 是否硬编码任务名/答案、是否读取或影响 verifier/judge/rubric；拒绝会退回 proposer 做有限次修复，修不好就丢弃且不进入测量。 | `references/rrsi-be50316/rrsi/critic.py:30` | borrow | A | confirmed |
| F3 | ModularRSI 把可进化面限制在模块实现：Kernel 拥有 Protocol/契约，Editor 只能 spawn 或 mutate 模块，永远不能改契约。 | `references/ModularRSI-ed1e545/src/harbor/agents/terminus_2_modular/protocols.py:3` | borrow | A | confirmed |
| F4 | 在 ModularRSI 的 online_evo 分支里，promotion 实际上只意味着「通过 crash sanity gate」：parent_mean 只是当前代 batch 的 in-sample reward 参考，已不再有 staging re-run 或「did it help」判定。 | `references/ModularRSI-ed1e545/src/harbor/agents/terminus_2_modular/self_evo/online_evo.py:2474` | avoid | A | partially_confirmed |
| F5 | ModularRSI 的跨批设计把预算当作周期级资源：周期开始前按候选上限预留 B、C 和一次兼容修复的预算，按预声明执行次数与单次资源上限计费，结算后释放余量；禁止先耗尽预算、再用缺少 C 的结果宣称完成整合。 | `references/ModularRSI-ed1e545/design/independent_modules_crossbatch_v1.md:84` | borrow | P | confirmed |
| F6 | RSIAgent 的 Verifier 运行时把验证代码放进 effect-isolated Linux namespace（候选文件系统只读、Actor 进程/网络/GUI/IPC 不可见、禁提权），或用 rollback_mirror 先保存 QEMU checkpoint、验证后恢复再评分；验证者产生的效果不能进入被打分的候选。 | `references/RSIAgent-4d7ef43/core/verifier_runtime.py:3` | borrow | A | confirmed |
| F7 | RSIAgent 的最强 RSI 结果不是配对完整实验：OSWorld 82 题中只有 41 条 RSI 分数、其余保留 baseline，ALE 67 题中只有 19 条；仓库自述所选 runs、checkpoints、budgets 与评测范围并未完全匹配，且不是 matched-protocol leaderboard。 | `references/RSIAgent-4d7ef43/docs/PAPER.md:66` | avoid | G | confirmed |
| F8 | RSI-Anything 在同一个 100 实例 RSI test 上报告了三个 retained 版本（51→79→99），两个更新依次冻结、评测使用 frozen models；每个 update 分别用 actual transitions 更新 world model、用 successful actions 更新 policy，且 cohort 的 instance seeds 互不重叠、同比较内配对。 | `references/RSI-Anything-8ba44cd/tasks/gui/docs/RESULTS.md:9` | adapt | A | confirmed |
| F9 | OpenResearch 把每次 run 完成当作一个决策点，只允许 repair（没回答）、refill（结果平庸）、promote（明确胜出后把焦点父节点下移）、stop 四种动作；一旦 run 回答了节点，节点永久冻结，promotion 只移动 focal parent，不重写已测量节点。 | `references/OpenResearch-0.2.23/agent-skills/orx-experiment-tree/SKILL.md:183` | adapt | A | confirmed |
| F10 | autoresearch 用固定 5 分钟 wall-clock 训练预算使架构/超参改动可直接比较：约 12 次/小时、睡眠期约 100 次；代价是不同算力平台之间的结果不可比。 | `references/autoresearch-228791f/README.md:64` | adapt | A | confirmed |

**关键判断。** RRSI 的「先筛后评」与「selection floor + cost affordability」最接近 RES-1 的 C2 预筛与成本约束；它证明「promotion 前先花小钱挡掉作弊候选」是可实现的。RSIAgent 的 effect-isolated verifier 是 VI2a 的工程上限，但它的结果不是配对实验，不能当 C2。RSI-Anything 的两个 update 是 C4 之外最强的多代端点，但只有两个版本、一个 task template，不能支撑 C4。ModularRSI 的 cross-batch 预算设计是草案，不能当已实现。

### 2.4 Host、runtime、adapter 与控制面

**摘要。** 最重要的可借项是：DSH「模型可见即已记录」的事件源不变量、closed 且 fail-closed 的审批词表、把 sandbox enforcement 作为 full/partial 的 per-backend 事实；Codex 的 standing approval 与事后预算记账应避免照搬，Claude Code 的 safetyCheck 优先级与 hook 信任门控可适配到 M2x 四 PEP；Agno 的「不确定命令不重试 + generation 绑定」直接支撑 M1 result_unknown 与 M2x sandbox；EverOS 的启动快照 capability 是 M2 typed capability 的反面教材。

| ID | 结论 | 来源 | stance | 强度 | 核验 |
|---|---|---|---|---|---|
| F1 | DSH 把 durable session event log 作为模型可见历史的唯一可重建来源，live event 只作扩展点；任何模型见过的新输入都必须落成 session event，模型历史由 log 投影得到。 | `references/deepseek-harness-0.2.1-rc.5/docs/architecture.md:124` | borrow | A | confirmed |
| F2 | DSH 的审批结果是 closed set（allowed-once/rejected/cancelled/unavailable），只有 allowed-once 是正向许可，缺 answerer、异常或不合规返回都归 unavailable 并 fail-closed；ask/never policy 写进 session log，replay 可重建。 | `references/deepseek-harness-0.2.1-rc.5/docs/subsystems/approval.md:25` | borrow | A | confirmed |
| F3 | DSH 把 sandbox enforcement 当作 per-backend 的 reported fact：full 才覆盖该 mode 承诺的全部 file effect，partial 必须被需要绝对边界的 consumer 拒绝或显式上报；每个 backend 还有自己的 denial signature，runner failure 与 denial 分开归类。 | `references/deepseek-harness-0.2.1-rc.5/docs/subsystems/sandbox.md:30` | borrow | A | confirmed |
| F4 | Codex 的 ReviewDecision 除一次批准外，还提供 ApprovedForSession（本 session 后续同类请求自动批准）与 ApprovedExecpolicyAmendment/ApprovedMcpPolicyAmendment（持久策略修订）。 | `references/codex-0.163.0/codex-rs/protocol/src/protocol.rs:4268` | avoid | A | confirmed |
| F5 | Codex 的 rollout budget 在每次 usage 到达后记账并返回 SessionBudgetExceeded，同时在接近阈值时把 reminder 注入上下文；没有 dispatch 前的原子 reserve。 | `references/codex-0.163.0/codex-rs/core/src/agent/control/budget.rs:12` | avoid | A | confirmed |
| F6 | Claude Code 的权限路径把 deny 规则、内容特定 ask 规则和 safetyCheck 放在 bypassPermissions 之前；其中 safetyCheck（.git/.claude/.vscode/shell config 等）是 bypass-immune。 | `references/claude-code-999.0.0-restored/src/utils/permissions/permissions.ts:1144` | borrow | A | confirmed |
| F7 | Claude Code 的 PreToolUse hook 可以返回 permissionDecision、改写 updatedInput 并附带 permission updates；所有 hook 在交互模式都要先过 workspace trust。 | `references/claude-code-999.0.0-restored/src/types/hooks.ts:73` | adapt | A | partially_confirmed |
| F8 | Agno 的 Sandbox 合同明确禁止重试不确定命令，并把 pause/resume 绑定到同一 generation；SandboxError 要求调用方 reconcile uncertain outcome。 | `references/agno-3.1.12/libs/agno/agno/sandbox/base.py:87` | borrow | A | confirmed |
| F9 | Agno 把每个 harness step 的原生会话放在 `<workflow session id>:<agent id>` 的独立 session 中，保证 workflow session 不被覆盖、不同 harness agent 不共享对话。 | `references/agno-3.1.12/cookbook/frameworks/harness_workflows/README.md:40` | borrow | A | confirmed |
| F10 | EverOS 的 /health 只报告进程启动时 embedding probe 的结果，服务后来恢复仍持续返回 false，直到重启；capability 是启动快照而非 live observation。 | `references/everos-1.5.1/docs/api.md:60` | avoid | A | confirmed |

**关键判断。** DSH 的事件源不变量与 closed approval 词表是 M1/M2x 最直接的结构输入；Codex 的 standing approval 与事后 budget 是明确反例。Claude Code 的 `safetyCheck` 优先级说明「扩展点可以提议，但不能授权」；M2x 的 PEP 应把 deny/safety 放在 hook allow 之前。Agno 的 generation 绑定与「不确定命令不重试」直接对应 M1 `result_unknown`。EverOS 的启动快照 capability 说明「capable=true」必须带探测时间与范围。

### 2.5 RSI 文档自审：承诺、矛盾与实施缺口

**摘要。** 10 条 findings 集中在四类：RES-1 内部 schema 多套写法（budget/profile/§3.7 示例）、检查器实现面大于规范面（defeater/ApprovalGrant）又小于 cap 矩阵（anchor/verification_budget）、P0 与设计稿的阈值冲突（G_min 3 vs 4）与重复值、以及参考项目已实现但 RSI 未吸收的 lineage/harness adaptation。总体判断：文档对 draft 状态是诚实的，但 `valid=true` 的实际含义远弱于读者直觉；下一步应先冻结单一 claim schema 与 golden vectors，再补 instrument caps，最后做 budget/统计复算。

| ID | 结论 | 来源 | stance | 强度 | 核验 |
|---|---|---|---|---|---|
| F1 | RES-1 对预算匹配存在四套不兼容表示：§8.1 用字符串枚举 `matched`/`unmatched` 与 `within_tolerance`/`outside_tolerance`/`unknown`，§3.3 写成 `design match=false`，§3.7 示例用 `matched`/`within_tolerance`，而 `--res1-check` 要求布尔 `design_match` 与 `usage_match ∈ {known, unknown}`。 | `.agents/plans/2026-11-13-res1-design.md:767` | adapt | A | confirmed |
| F2 | 笔记声称设计稿 §3.3/§3.7/§10.2 的「尚未实现」表述已按机械子集更新，但 §3.7 的最小 JSON 仍使用 `budget.design_match="matched"`、嵌套 `evidence_grade.claim_grade`，并缺 `profile`、`declared_grade`、`verifier.vi_level`；按该示例写出的 claim 无法通过 `--res1-check`。 | `.agents/notes/implemented/architecture/2026-11-14-res1-check-validator.md:32` | adapt | A | confirmed |
| F3 | `res1-check` 校验 `defeaters[]`，但 RES-1 §3.2/§9.2 只定义 `caveats[]`，没有 `defeaters[]`；P0 EXP-04 明确说这是与设计稿的冲突，字段是否进 v0.1 要 owner 签 R1-2。 | `.agents/research/2026-11-13-res1-p0-protocol.md:155` | adapt | A | partially_confirmed |
| F4 | §3.3 的 anchor 覆盖行要求检查 NOT_RUN、少于 5 条、未冻结、same-code、direction-only，下一行要求 anchor 回归越过非劣 margin 时 REJECT；但 split 只有 `split_id`/`role`/`execution_role`/`task_set_digest`，检查器只查 anchor 是否存在与 digest 重叠。 | `.agents/plans/2026-11-13-res1-design.md:250` | adapt | A | confirmed |
| F5 | §3.3 要求 `impact_radius` 高于 `verification_budget` 时在评测前 REJECT，但检查器的 budget 对象只有 `design_match`/`usage_match`，没有 `verification_budget`、独立 verifier 数或 probe 计数。 | `.agents/plans/2026-11-13-res1-design.md:266` | adapt | A | confirmed |
| F6 | §7.4 的 C4 最小代数 `G_min>=3` 与 P0 EXP-05 建议的 `G_min=4` 直接冲突；P0 还指出设计稿内联了 K=3、G_min=3、1.2× 等与 P0 相同的数值。 | `.agents/research/2026-11-13-res1-p0-protocol.md:176` | adapt | P | confirmed |
| F7 | profile 有两个不兼容值域：§10.2 要求 draft 期报告标 `profile=res1-draft`，§11.3 把 profile 定义为 Lite/Full/External，检查器只接受 lite/full/external。 | `.agents/plans/2026-11-13-res1-design.md:867` | adapt | A | confirmed |
| F8 | §7.3 说人类元层授权必须映射到 M3 ApprovalGrant 的 `owner/scope/max_uses/expires_at/rollback_ref`，但 M3 规格的 Grant 绑定 `principal/action_digest/plan_hash/revision/tool/capability_set_hash/isolation_profile/policy/scope/expiry/max_uses/nonce`；检查器强制 RES-1 的五个字段，真实 M3 Grant 无法通过。 | `.agents/plans/2026-11-04-m3-rsi-loop-implementation.md:71` | adapt | A | confirmed |
| F9 | RSIHub 把候选在 lineage 中的位置（`gen/<id>`）作为一等身份，并规定 sealed split 上的 generation-zero anchor 是 non-selectable、不是 mutation feedback；RES-1 没有 `lineage`/`parent_id`/`generation` 字段，`horizon.generations` 只是计数。 | `references/RSIHub-d655429/docs/reference/terminology.md:72` | borrow | A | partially_confirmed |
| F10 | Life-Harness 把 harness adaptation 作为改动单位：每轮在同一完整 TRAIN 集上比较 incumbent 与 candidate，只接受严格改进，封存 TRAIN selection，再在 TEST 上评估 frozen harness；RES-1 只把 harness 当作 context/non_comparability 变量。 | `references/Life-Harness-4844bbb/evolution/extensions/README.md:64` | borrow | A | partially_confirmed |

**关键判断。** 当前最严重的不是某个 cap 没实现，而是同一个字段有多套写法：budget 四种、profile 两种、§3.7 示例与检查器互不兼容。每增加一行 §3.3 cap，就多一处需要同步的散文；在 owner 签署前这些写法都不是现行标准，但代码已经把其中一套固化成事实标准。`valid=true` 只表示机械规则没有 error finding，不等于 C2/C3 已挣得；anchor、contamination、judge、verification_budget 都没进检查器。

## 3. RSI 文档矛盾

以下矛盾按「文档位置」列出；它们不是参考项目的问题，而是 RSI 自身的 draft 漂移。

- **budget 四套表示。** `.agents/plans/2026-11-13-res1-design.md` §8.1 用 `design_match ∈ {matched, unmatched}` 与 `usage_match ∈ {within_tolerance, outside_tolerance, unknown}`；同文 §3.3 写 `design match=false`；§3.7 示例用 `matched`/`within_tolerance`；`crates/rsi-eval-demo/src/res1_check.rs` 要求布尔 `design_match` 与 `usage_match ∈ {known, unknown}`。按 §8.1 写出的 claim 会被唯一已实现的检查器拒绝。
- **profile 两套值域。** §10.2 要求 draft 期报告标 `profile=res1-draft`，§11.3 把 profile 定义为 Lite/Full/External，检查器只接受 lite/full/external；按 §10.2 合规的报告会被判为类型错误。
- **§3.7 示例与检查器不兼容。** §3.7 的最小 JSON 用 `design_match: matched` 与嵌套 `evidence_grade.claim_grade`，缺顶层 `profile`/`declared_grade`/`verifier.vi_level`；按示例写出的 claim 无法通过 `--res1-check`。
- **defeaters 先于规范。** 检查器校验 `defeaters[]`，但 §3.1/§9.1 只有 `caveats[]`，§3.2/§9.2 没有 `defeaters[]`；字段是否进 v0.1 仍需 owner 签 R1-2。
- **anchor cap 行无法执行。** §3.3 要求检查 anchor NOT_RUN/少于 5 条/未冻结/same-code/direction-only 与回归越界，但 split 只有身份与 digest，检查器只查存在与重叠；anchor 只有 1-4 条、未冻结或已回归时仍可能得到 `valid=true` 与 C2/C3。
- **verification_budget 行无字段。** §3.3/§8.1 把 `verification_budget` 列为必填并规定 `impact_radius` 超预算时 `VerificationBudgetExceeded`，但检查器没有该字段；`res1-plan` 能算 ceiling，claim 无法携带 `anchor_n`/margin/sealed 前提。
- **G_min 冲突。** §7.4 写 `G_min>=3`，P0 EXP-05 建议 `G_min=4`；P0 §3 还指出设计稿内联了 K=3、G_min=3、1.2× 等重复值，签署时应把副本改为链接。
- **ApprovalGrant 不互操作。** §7.3 的 `owner/scope/max_uses/expires_at/rollback_ref` 与 M3 Grant 的 `principal/action_digest/plan_hash/revision/tool/capability_set_hash/isolation_profile/policy/scope/expiry/max_uses/nonce` 不一致；检查器强制 RES-1 形状，真实 M3 Grant 无法通过。
- **状态句漂移。** 根 README 曾把 770/788 项测试标为 2026-11-13，但这些数字包含了 2026-11-14 新增的 `res1_check` 测试；当前已复跑为 876（2026-11-14）。检查器笔记曾声称 §3.7 已更新但示例未改。`check-docs` 只能查链接与头块，查不了这种语义漂移。

## 4. 可实施切片

### S1 冻结唯一 `res1-claim-1` schema 与 golden vectors

**为什么。** RES-1 现在有 budget 四套写法、profile 两套值域、§3.7 示例与检查器不兼容；先统一 schema，后续 instrument 与统计才有稳定输入。对应 P0 EXP-04。

**文件。** `.agents/plans/2026-11-13-res1-design.md` §3.1/§3.2/§3.7/§8.1/§10.2/§11.3；`crates/rsi-eval-demo/src/res1_check.rs`；`tests/res1_check.rs`；评测器 README；新建 `crates/rsi-eval-demo/schema/res1-claim-1.schema.json`；检查器笔记。

**验收。** `cargo test -p rsi-eval-demo --test res1_check` 与 `--test res1_golden` 全绿；新增 43 条 golden vector（40 基线 + 3 补覆盖，实际 17 负例 / 11 边界 / 15 正例）逐条断言 `valid` 与稳定 `error_code`；24 条 profile 向量 12/12 检出、0/12 误拒；74 条 re-grade 有序转移无升级；§3.7 示例作为 fixture 能通过，或显式改标 non-executable 并从 README 删除；`check-docs --strict` 通过。2026-11-14 已落为 `tests/res1_golden.rs` 的 pre-S1 mechanical baseline；S1 canonical 字段仍待 owner 签署。

### S2 把 §3.3 仪器 cap 行变成可检查字段

**为什么。** 当前 checker 只验 split 存在与 digest 重叠；anchor 条数/冻结/same-code/回归、污染、judge、verification_budget 都不可判，`valid=true` 会被误读成 C2/C3 已挣得。

**文件。** `res1_check.rs`；`tests/res1_check.rs`；新建 `tests/fixtures/res1/`；设计 §3.3/§3.4/§3.7/§5.5/§5.8/§6.7/§8.1；评测器 README。

**验收。** §3.3 每一行至少 1 正例 1 负例：anchor 少于 5 条/未冻结/same-code/direction-only → C1；anchor 回归越非劣 margin → REJECT；contamination confirmed → REJECT，suspected/unknown 且无 probe sensitivity → C1；judge 产生 verdict 或抬高 grade → REJECT；`verification_budget` 缺失 → insufficient/UNSCORED，`required_minimum` 高于 `provided` → `VerificationBudgetExceeded` 且 decision=reject（评测前）。

### S3 统一 BudgetContract/verification_budget 表示，并让 claim 引用 res1-plan 的 ceiling

**为什么。** §8.1 字符串枚举、§3.3 `design match=false`、§3.7 `matched`、checker bool 四套写法互斥；`res1-plan` 能算 C2/C3 ceiling，但 claim 无法携带 `anchor_n`/margin/sealed 前提。

**文件。** `res1_check.rs`；`res1_plan.rs`；对应 tests；设计 §3.3/§3.7/§8.1/§8.4/§10.2；评测器 README。

**验收。** 同一份 budget fixture 在 §3.3/§3.7/§8.1 与 checker 中只有一种 canonical 表示；旧字符串枚举可确定性映射或给出 typed error；`res1-plan-2` 的 `request_digest` 与 ceiling 前提可被 claim 的 `plan_ref` 引用并在 checker 中校验 digest 一致；`verification_budget` 的九个字段可解析，`impact_radius` 超预算触发 reject；两个 test target 全绿。

### S4 Verifier/Judge 质量 receipt 与 VI2a no-write/no-read 证据

**为什么。** 参考项目只把独立 verifier 做成产品能力，没有 VQ/JVR/FAR/FRR；checker 现在只有一个 `vi_level` 枚举，无法区分「写了 receipt」与「只是声明」。

**文件。** 新建 `crates/rsi-eval-demo/src/verifier_quality.rs` 与 `tests/verifier_quality.rs`；设计 §5.1/§5.5/§5.6/§9.3；`.agents/research/2026-11-06-verifier-judge-validity.md`；评测器 README。

**验收。** `VqReport`/`JvrReport`/`JudgeCalibrationReport` 可解析；缺 independent gold set/FAR/FRR/kappa/`thresholds_frozen_at` → insufficient；`same_source=true` → C1；VI2a 必须有 no-write/no-read receipt（actor 不可见 candidate fs、verifier 效果不进 candidate）才允许 C2；judge 只能 advisory，产生 verdict → REJECT；新增测试覆盖 receipt 缺失/伪造/过期。

### S5 加 lineage/generation 身份与 anchor 不可选机械规则

**为什么。** 参考项目用 `gen/<id>` 与 non-selectable anchor 支撑跨代审计；RES-1 只有 `horizon.generations` 计数，没有 lineage/parent_id/generation，也没有字段证明 anchor 未进入 selection。

**文件。** `res1_check.rs`；`tests/res1_check.rs`；设计 §3.1/§3.2/§3.4/§7.4/§9.1；评测器 README。

**验收。** `generation>0` 的 claim 必须带 `parent_claim_id` 且不等于本 claim；单份 claim 内不加载父 claim，`lineage.parent_resolved=false`，跨 claim 链与 2 代 fixture 审计仍是 gap；anchor split 带 `selection_eligible=true` 或 `feeds_mutation_feedback=true` → error；C4 声明仍 `E_C4_NOT_OPEN`；`cargo test -p rsi-eval-demo --test res1_check` 全绿。2026-11-14 已落为 `res1-check` 的单 claim 子集（78 tests）：`change.generation`/`change.parent_claim_id`/`splits[].selection_eligible`/`splits[].feeds_mutation_feedback`，错误码 `E_LINEAGE_PARENT`/`E_LINEAGE_ROOT_PARENT`/`E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK`；不改变 grade、不打开 C4。

### S6 ApprovalGrant 命名空间统一与 d1/d2 分类强制

**为什么。** RES-1 §7.3 与 M3 Grant 的字段不互操作；checker 强制 RES-1 形状，真实 M3 Grant 无法通过。

**文件。** `res1_check.rs`；`tests/res1_check.rs`；设计 §7.3/§9.5；`.agents/plans/2026-11-04-m3-rsi-loop-implementation.md` §3；`.agents/plans/2026-11-04-m2-host-eval-implementation.md` §5.3；评测器 README。

**验收。** 一份真实 M3 Grant fixture 可通过 checker；别名映射表（owner 对 principal、expires_at 对 expiry、rollback_ref 对 AssetAdmission.rollback_ref）写进 schema 与测试；d1 无 Grant → `UnsupportedChangeClass`/`E_D1_NO_APPROVAL_GRANT`；d2 → REJECT；`impact_radius` 与 degree 下限仍强制；测试全绿。

## 5. 来源、覆盖与限制

### 5.1 参考项目清单

| 线 | 项目 | 版本/目录 | 许可证 | 本文读到的材料 |
|---|---|---|---|---|
| 评测/verifier | RSIHub | `RSIHub-d655429` | Apache-2.0 | README、docs/concepts/design.md、library/gate/hillclimb.py、src/evolve/archive.py、docs/reference/terminology.md |
| 评测/verifier | RSIGym | `RSIGym-c84f25d` | NOASSERTION | README、audit/training_data_contamination.py |
| 评测/verifier | EvoAgentBench | `evoagentbench-948a172` | MIT | README、benchmark/data/splits/README.md |
| 评测/verifier | Harbor | `harbor-0.25.0` | Apache-2.0 | README、docs-mintlify/tasks/separate-verifier.mdx |
| 评测/verifier | JevAgentHarness | `JevAgentHarness-f293219` | MIT | README、bench/PROTOCOL.md、src/jevagentharness/fit.py |
| 评测/verifier | ReviewBench | `ReviewBench-228f2a8` | MIT | README、docs/METHODOLOGY.md |
| harness | Harness of Harness | `HarnessOfHarness-077bf42` | MIT | README、hoh-lite/src/gameloop/core/policy.py |
| harness | Life-Harness | `Life-Harness-4844bbb` | MIT | README、evolution/life_loop.py、evolution/life_evolve/profile.py、evolution/extensions/README.md |
| harness | Harness² | `harness2-1cfe254` | Apache-2.0 | README、docs/EXPERIMENTS.md |
| harness | Hermit | `hermit-0.1.0` | Apache-2.0 | README、docs/framework/adapter.md、docs/framework/what-is-a-harness-adapter.md |
| harness | EnvHarness | `envharness-fab7d57` | Apache-2.0 | README、envharness/orchestration/runner.py |
| RSI loop | ModularRSI | `ModularRSI-ed1e545` | Apache-2.0 + CC BY-NC 4.0 核心贡献 | README、src/harbor/.../protocols.py、online_evo.py、design/independent_modules_crossbatch_v1.md |
| RSI loop | RSIAgent | `RSIAgent-4d7ef43` | Apache-2.0 | README、core/verifier_runtime.py、docs/PAPER.md |
| RSI loop | RSI-Anything | `RSI-Anything-8ba44cd` | Apache-2.0 | README、tasks/gui/docs/RESULTS.md |
| RSI loop | RRSI | `rrsi-be50316` | Apache-2.0 | README、rrsi/selection.py、rrsi/critic.py |
| RSI loop | autoresearch | `autoresearch-228791f` | 无许可证 | README |
| RSI loop | OpenResearch | `OpenResearch-0.2.23` | MIT | README、agent-skills/orx-experiment-tree/SKILL.md |
| host/runtime | DeepSeek Harness | `deepseek-harness-0.2.1-rc.5` | MIT | README、docs/architecture.md、docs/subsystems/approval.md、docs/subsystems/sandbox.md |
| host/runtime | Codex | `codex-0.163.0` | Apache-2.0 | README、codex-rs/protocol/src/protocol.rs、codex-rs/core/src/agent/control/budget.rs |
| host/runtime | Claude Code（还原） | `claude-code-999.0.0-restored` | 非官方还原 | src/utils/permissions/permissions.ts、src/types/hooks.ts |
| host/runtime | Agno | `agno-3.1.12` | Apache-2.0 | README、libs/agno/agno/sandbox/base.py、cookbook/frameworks/harness_workflows/README.md |
| host/runtime | EverOS | `everos-1.5.1` | Apache-2.0 | README、docs/api.md |

来源、版本、tag/提交与许可证的权威记录在 [`references/SOURCES.md`](../../references/SOURCES.md)。本表只列本文实际读到的材料，不替代 `SOURCES.md`。

### 5.2 核验统计与 partial

50 条 findings：45 confirmed、5 partially_confirmed、0 refuted、0 unreachable。5 条 partial 的原因：ModularRSI 的 online_evo 只采用「无 staging re-run」，不采用「只剩 crash sanity gate」（实际还有默认 review gate）；Claude Code 的 `updatedPermissions` 只作为类型存在，未验证运行时语义；RSI defeaters 冲突、RSIHub lineage、Life-Harness harness adaptation 均只读到文档/术语页，未读实现与测试。

### 5.3 覆盖限制

本文没有运行任何参考项目代码或测试，所有 `A` 只表示「仓库里有实现/文档并被我静态读到」，不是「我实测通过」。没有读全的项目包括：RSIHub 的 evaluator execution/driver 全量、RSIGym 的 benchmark_server/train_server、Harbor 的 separate verifier 实现与 network policy、ReviewBench 的 classifier prompt/tests、Jev 的 test split 实现、EvoAgentBench 的 Ability Graph 构建、ModularRSI 的 composer/archive/niche、RSIAgent 的 explore 记忆、OpenResearch 的 Rust 强制实现、Codex 的官方 sandbox/execpolicy 文档、DSH 的 bwrap/Landlock/Seatbelt 细节、Claude Code 官方二进制、Agno 的 Docker/runtime 实现、EverOS 的 everos-mcp 独立仓库。`references/` 还有 28 个项目未读。

### 5.4 使用限制

参考项目的许可证不一致：`autoresearch` 无许可证、`Data-Insight-Agent-With-Ontology` 无 LICENSE、`teamai-cli`/`prime-agent`/`RSIGym` 为 NOASSERTION、`ModularRSI` 核心贡献 CC BY-NC 4.0、`claude-code-999.0.0-restored` 是非官方还原。本文只做结构研究，不复制代码、不引入依赖、不把参考项目纳入 Curia 受管面；任何实际借用都要另做许可证与法务确认。

## 6. 推荐下一步

一，先签 R1-2/R1-13/R1-16 并冻结唯一 `res1-claim-1` 表示：owner 对十元组、defeater 字段、stable surface、re-grade/re-assessment 规则做出选择，同时执行 S1 的 schema 与 golden vectors；没有签署，后续切片都会把 draft 固化成代码。

二，在 S1 上实现 S2 的仪器 cap：先 anchor 覆盖/回归与 contamination（直接决定 C2/C3），再 judge 与 `verification_budget`；所有阈值作为预注册输入，缺失记 `insufficient`。

三，并行执行 S3：统一 BudgetContract/`verification_budget` 表示，并让 claim 通过 `plan_ref` 引用 `res1-plan-2` 的 `request_digest` 与 ceiling 前提；这是统计复算与成本非劣的前置。

四，执行 S4 与 S6：verifier/judge quality receipt 与 VI2a no-write/no-read 证据，加上 ApprovalGrant 的 M2/M3 别名映射与 d1/d2 强制；这两个是 C2+ 与 d1 授权面。

五，最后执行 S5：加 lineage/parent_id/generation 与 anchor 不可选机械规则；C4 仍保持 `NOT_RUN`，不因有字段而开放；完成后再按 P0 EXP-01/02/03/05 排统计与 C4 实验。

## 相关

- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 P0 协议](2026-11-13-res1-p0-protocol.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [RES-1 剩余决策证据](2026-11-13-res1-open-decisions-evidence.md)
- [RES-1 决策证据](2026-11-13-res1-decision-evidence.md)
- [res1-check 检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [评测标准地形](2026-11-13-eval-standard-landscape.md)
- [参考项目来源与版本记录](../../references/SOURCES.md)