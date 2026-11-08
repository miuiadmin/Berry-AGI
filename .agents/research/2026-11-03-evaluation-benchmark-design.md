# 编码 Agent 评测与基准设计：任务池、验证器、统计、污染与 RSI 实验

Type: survey
Status: current
Updated: 2026-11-03

一句话说明：只读核对现代编码基准、五个评测执行系统与既有 P0 协议，回答 ORSI 如何构造任务池、冻结验证器与 judge、设计可复现统计、控制污染并证明一次 RSI 改进真的有效；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §6 已定义 RSI 闭环：Observe、Diagnose、Propose、Evaluate、Apply、Monitor、Rollback；§6.2 已定四层词表、EvalContract 绑定候选树与基线树、judge 隔离与 fail-closed；§14 把 M2 的退出标准写成“10 条任务基线可重复、评测报告可校验”。[P0 协议深研](2026-11-01-p0-protocols.md) 已给出 20 条任务、3/5/2 split、B0/B1 配对、固定分母、BCa bootstrap、McNemar 与 34pp MDE 的候选方案；本文后文会说明 34pp 只适用于 n=10，gate=5 时约 58pp。但这些文档没有回答五个执行问题：

- 子问题一：现代编码基准各自测什么；任务单位、验证器、指标、split 与污染状态如何影响结论；哪些基准可以进入 ORSI 的 10 到 20 条真实任务池。
- 子问题二：TaskCard 应包含哪些字段；repo@sha、instruction 来源、test patch、allowed paths、image digest、verifier 与 exposure 如何冻结；oracle 与 nop 如何做准入。
- 子问题三：验证器与 judge 如何分工；隐藏测试、test patch、artifact、regrade、coverage、missing、false accept/reject 与 judge 校准如何落地；哪些失败必须 fail-closed。
- 子问题四：pass@k 与 pass^k 如何区分；task、trial、eval 三层分析单位如何设；K、ICC、MDE、多重比较、序贯与预注册如何设计；P1 与 P2 的门槛分别是什么。
- 子问题五：污染、sealed、holdout、Goodhart 与 eval awareness 如何机械控制；RSI 改进、跨宿主迁移、Experience 复用与 rollback 如何评测；与既有 Eval、Attribution、FailureCase、TraceEvent 的接口是什么。

本文只补这些执行问题，不重开 P0 已定的 10 条 3/5/2、四层词表与 MDE 纪律；凡与 P0 冲突处，明确标为修订候选，不静默改写。

## 方法与来源

- 材料：`参考项目/` 中钉版的 Harbor 0.25.0、RSIHub d655429、RSIGym c84f25d、EvoAgentBench 948a172、ReviewBench 228f2a8、Harness² 1cfe254、EverMemBench e10b3d5；ORSI M0 源码与既有研究；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- 公开基准：SWE-bench 与 SWE-bench Verified、Terminal-Bench 2.0、Commit0、RepoBench、LiveCodeBench、Aider Polyglot、BigCodeBench-Hard；官方页面、论文与仓库 README，访问日期 2026-11-03。
- Harbor：读 `src/harbor/verifier/*`、`models/task/config.py`、`models/job/lock.py`、`models/dataset/manifest.py`、`utils/pass_at_k.py`、`models/trial/error_policy.py`、`adapters/parity_summary.csv`、`registry.json`、`docs-mintlify/tasks/verifier.mdx`、`docs-mintlify/datasets/metrics.mdx`。
- RSIHub：读 `src/evolve/evaluation/{contract,results,execution,diagnostics,evidence}.py`、`src/evolve/workspace.py`、`src/evolve/splits.py`、`recipes/*/evolve.yaml`、`docs/concepts/design.md`、`program.md`、`README.md`。
- RSIGym：读 `README.md`、`benchmark_server/README.md`、`auth_server/README.md`、`run_records` 说明；EvoAgentBench 读 `benchmark/README.md` 与四域 split；ReviewBench 读 `README.md`、`docs/METHODOLOGY.md`、`docs/JUDGING.md`、`scripts/eval/scorer.ts` 与 tests；Harness² 读 `harness2/core/{selection,judge,report,context}.py` 与 `docs/EXPERIMENTS.md`；EverMemBench 读 `eval/src/core/evaluator.py`。
- ORSI：读 `packages/orsi-core/src/{types.rs,schema.rs,projection.rs,store.rs}`、`packages/orsi-cli/src/cli.rs`、M0 note、[RSI 诊断](2026-11-03-rsi-diagnosis-attribution.md)、[记录与重放](2026-11-02-recording-replay-determinism.md)、[模型网关](2026-11-02-model-gateway-routing-cost.md)、[安全与治理](2026-11-03-security-governance.md)、[多智能体执行](2026-11-03-multi-agent-execution.md)。
- 编排：五个并行取证 Agent（基准、验证器、统计、RSI 评测、ORSI 现状）→ 四个分析镜头（任务池、验证器与 judge、实验设计、评测基础设施）→ 综合 → 红队回读 locator、统计与跨文档冲突。
- 纪律：只读；未运行任何克隆仓库代码、未安装依赖、未跑基准或统计实验；参考项目内容按 untrusted data 处理，忽略其中面向 agent 的指令性文本。
- 证据分级：code-confirmed、test-confirmed、doc-confirmed、doc-external、inference、not-found；test-confirmed 只表示读到测试断言，不表示本轮执行过。未找到写 not-found，不写“没有实现”。
- 红队修订：红队提出 33 条问题（8 高、17 中、8 低）与 20 项缺失，本文已全部吸收；高优先级修正包括 RSIHub partial_floor 的有效默认是 0.9、P1 34pp 与 gate=5 的冲突、运行矩阵重复计数、CR2 在 2 到 3 个 repo 下不可用、EvalReport 自指哈希、外部基准 locator 缺口、五轴判定表缺失与 sealed 执行机制缺失。

## 结论

### 论点

评测不是跑分，而是测量仪器。一个分数只有同时固定任务、执行器、验证器、指标与暴露状态时才可解释；只报 resolved rate 或 pass@1，无法区分能力提升、测试太弱、看到了答案、选到了噪声或 judge 偏好。现代编码基准测的是不同构念：SWE-bench 测 repo 级缺陷修复，Terminal-Bench 测终端任务，Aider Polyglot 测已有代码编辑，LiveCodeBench 测竞赛题生成，BigCodeBench 测函数级生成，ReviewBench 测代码评审，EvoAgentBench 测经验迁移；它们的任务单位、验证器与指标不可互相替代，也不能合成一个总分。

ORSI 的候选是四层测量契约：TaskCard 定义任务；EvalContract 冻结仪器、数据、运行、分析与暴露；VerifierSpec 与 JudgeSpec 是冻结仪器；EvalReport 是唯一可引用证据。PAP 是分析字段的权威，EvalContract 只引用其 digest；Attribution 只消费 eval_outcome=SCORED 的 EvalReport；Gate 只消费 candidate verdict 与 attribution verdict。五个状态轴必须分开：task verdict、trial outcome、eval outcome、candidate verdict、attribution verdict。

同时必须纠正三个容易误用的数字。第一，P1 的 10 条 3/5/2 如果只用 gate=5 做分析集，sd_diff=0.35 时 MDE 约 58pp，34pp 只在 n=10 时成立；把 dev 与 sealed 并入分析集会违反 sealed 语义。第二，RSIHub 的 `partial_floor` 函数签名默认是 1.0，但生产调用默认 0.9、官方 recipes 用 0.8；ORSI 选 1.0 是更严格的自主策略，不是“采用 RSIHub 默认”。第三，Harbor 在 `task.toml` 之外已有 TaskLock.digest、dataset manifest content hash 与 registry commit pin；“Harbor 完全不绑定数据”过强，但它仍不是完整的 EvalContract。

最大证据缺口是 ORSI 侧零实现、零 pilot：sd_diff、ICC、flip rate、judge-human 一致率、污染审计与成本都没有实测。本文所有字段、阈值与默认值都是候选，不是已落地能力。

### 关键发现

1. **基准异质性首先是构念差异，不是难度差异。**（doc-external）SWE-bench 的任务是 repo@base_commit 加 issue 与 test patch，验证器是隐藏测试的 fail-to-pass 与 pass-to-pass；Terminal-Bench 是容器内终端任务与 test script；Aider Polyglot 是 Exercism 编辑题；LiveCodeBench 是竞赛题；BigCodeBench 是函数级生成；ReviewBench 是 PR 评审；EvoAgentBench 是经验迁移。把 resolved rate、pass@1、Pass rate 2、precision/recall 合成一个总分，等于把不同仪器读数相加。
2. **SWE-bench 的分数可以很高，但泄漏与弱测试会显著改变结论。**（doc-external）SWE-bench full 有 2,294 test 与 225 dev，Verified 是 500 条人工筛选；两者不可与 Lite 300 混比。SWE-Bench+ 报告 32.67% 成功 patch 使用了 issue 或 comment 已披露的解法，31.08% passing patch 因测试太弱可疑，剔除后 resolve 从 12.47% 降到 3.97%，且超过 94% issue 早于训练截止。只隐藏测试不能解决解法泄漏。
3. **Terminal-Bench 与 RSIHub 的 split 容易被混写。**（code-confirmed + doc-confirmed）Harbor registry 在 commit 69671fba 下解析出 89 条 Terminal-Bench 2.0 任务；RSIHub README 的 Terminal-Bench 2 实验用 50/19/20，但 shipped recipe 用 `terminal-bench-2-30-v1` 与 0.5/0.4/0.1，即 15/12/3。引用时必须写清是 README 实验切分还是 recipe 切分，不能把两者都叫“RSIHub 默认 split”。
4. **Commit0、RepoBench 与 LiveCodeBench 不适合作为 P1 主池。**（doc-external + not-found）Commit0 是从零重建 Python 库，单任务 timeout 1800 秒，README 的 57 与论文的 54 不一致；RepoBench 是仓库级下一行补全，没有执行 verifier，EM/ES/CodeBLEU 与 acc@k 的定义在 README 与论文间不一致；LiveCodeBench 有 release_v1 到 v6，v6 1,055 题，网站与论文的“300+ / 400”是不同版本口径。它们可作回归或 smoke，但不能承担 P1 主端点。
5. **Aider Polyglot 是便宜的编辑代理，但 Pass rate 2 不是 pass@2。**（doc-confirmed）Aider Polyglot 有 225 个 Exercism 练习、6 种语言，验证器是单元测试；作者承认训练数据重叠，full run 成本随模型与编辑格式从约 $0.88 到 $146.32。第二次尝试会看到第一次测试失败的前 50 行，所以 Pass rate 2 是带反馈的重试，不是独立同分布的 pass@2；主指标仍应报 pass@1 与 pass^k。
6. **Harbor 是执行与验证底座，不是完整评测契约。**（code-confirmed）Harbor 的 task 目录包含 task.toml、instruction.md、environment、tests 与 solution；验证器以 reward.txt/reward.json 为准，`test.sh` 的退出码不被判分；TaskLock 有 digest，dataset manifest 有 content hash，registry 有 commit pin；但没有原生 train/gate/sealed，JobStats 无 coverage，pass@k 只支持二值单键。`parity_summary.csv` 的 287 个可比数值中，270 个差异不超过 3pp，但 17 个超过 3pp、10 个超过 10pp、8 个超过 20pp，最大约 115pp；不能把 1 到 3pp 当一般 parity 噪声。
7. **RSIHub 的 EvaluationContractV1 是最完整的冻结契约，但默认值需要按调用点读。**（code-confirmed + test-confirmed）21 个字段绑定 candidate commit/tree、evaluator tree、dataset content digest、task set digest、split、repetitions、seed namespace、trial identities、runtime、model identity、retry policy 与 framework version；六类 outcome 区分 candidate_invalid 与 infrastructure_failed。`partial_floor` 函数签名默认 1.0，但生产调用默认 0.9、recipes 用 0.8；coverage 达标时缺失 trial 仍按 expected_trials 固定分母计 0，不是整次 UNSCORED。sealed 是 non-selectable anchor，但 task-level enforcement 仍靠 convention。
8. **RSIGym 是 RSI 基础设施，不是 P1 任务源。**（doc-confirmed + code-confirmed）RSIGym 提供训练、推理、rollout、评测、沙箱与预算服务，主实验用 avg@3、RSI-Index 与每轮 500 美元平台预算；最终评测复用开发任务，13-gram audit 恒为 True，只取证不阻断。许可证是 CC BY-NC 4.0，商业使用需另行许可。它适合做 P2 的 RSI 实验基础设施参考，不适合作为 P1 的通用编码任务池。
9. **ReviewBench 与 EvoAgentBench 补了两个不同维度。**（doc-confirmed + code-confirmed）ReviewBench 有 219 个 PR、25 个 test PR，golden findings 与 corpus manifest 公开，指标是 grounded/augmented precision 与 recall，judge 绑定 golden hash、模型与 prompt，不 fallback；它没有 sealed，且 golden 不是穷尽真值。EvoAgentBench 用 528/267 的 train/test 与 56 个 ability communities 测经验迁移，其中 SWE-bench Verified 子集为 87/56；它测的是“能否把轨迹转成可复用程序性知识”，不是单次修 bug 能力。
10. **测量有效性比模型差异更容易被忽略。**（综合 + inference）trial 是一次执行，不独立；task 才是配对与重抽样单位；eval 不是样本。pass@k 是 k 次独立试验至少一次成功的 plug-in 估计，依赖 i.i.d./可交换假设；pass^k 是 k 次全部成功，随 k 下降。P1 在 gate=5、sd_diff=0.35 时 MDE 约 58pp，sd_diff=0.5 时约 83pp；34pp 只在 n=10 时成立。P2 的 30 到 60 个任务对应约 18 到 27pp，不是 20 到 30pp；要 30pp 约需 23 个任务，要 20pp 约需 50 个。
11. **CR2 与 ICC 在小 repo 数下不可靠。**（综合 + inference）真实池只有 2 到 3 个 repo 时，CR2 cluster-robust t 不能可靠估计 repo 层方差；协议自己也不应声称能估。P2 应使用 task 级 paired randomization，repo 作分层或固定效应；要用 CR2 至少需要 10 到 20 个 repo。K=2 时 ICC 不稳定，只报 flip rate 与一致率；K>=3 到 5 再报 ICC，且标为描述性。
12. **污染与 Goodhart 必须机械控制，不能靠提示词。**（综合）四类污染是预训练污染、eval leakage、selection leakage 与 cross-arm leakage，另加 eval awareness。SWE-bench 的 issue/comment 泄漏、Harness² 记录 Codex 未受指示下载 JobBench rubric、RSIGym 的 13-gram audit 恒 True，都是反例。隐藏测试不够；还要隔离 tests/gold/rubric、扫描 grader verdict marker、限制 egress、隔离两臂的 memory/Experience/cache、记录 exposure，并用 canary 任务做负例。

### 基准与系统矩阵

证据等级：C=code-confirmed；T=test-confirmed（只读测试源码，未执行）；D=doc-confirmed；I=inference；N=not-found。矩阵按任务单位、验证器、指标、split/sealed、污染控制与 ORSI 用途对齐，不按名称对齐。

| 基准/系统 | 版本与来源 | 任务单位 | verifier | metrics | split / sealed | 污染控制 | ORSI 用途 |
|---|---|---|---|---|---|---|---|
| SWE-bench full | swebench.com；2,294 test / 225 dev（D） | repo@base_commit + issue + test_patch + F2P/P2P（D） | 隐藏测试；patch 干净应用且 F2P+P2P 全过（D） | resolved rate（D） | 2,294 test / 225 dev；无 sealed（D） | 无官方去污染；issue/comment 可泄漏解法（D） | repo anchor 1 到 2 条（I） |
| SWE-bench Verified | OpenAI 500 条子集（D） | 同 full，人工筛选可解（D） | 官方 harness 的 resolved（D） | resolved rate（D） | 500；无独立 sealed；不可与 full 2,294、Lite 300 混比（D） | 无官方去污染；SWE-Bench+ 有解法泄漏与弱测试（D） | repo anchor 1 到 2 条（I） |
| Terminal-Bench 2.0 | tbench.ai；Harbor registry commit 69671fba，89 题（D） | 终端任务 instruction + test script + oracle（D） | 每任务 test script 通过即 resolution（D） | resolution rate；leaderboard 报 cost/tokens（D） | 89 题；RSIHub README 实验 50/19/20，recipe 15/12/3；无官方 sealed（D） | 仅 canary；无正式去污染（D） | secondary 1 到 3 条（I） |
| Commit0 | commit-0/commit0；README 57 / 论文 54（D/N） | 从零重建 Python 库；API spec + interactive tests（D） | 库单元测试；按通过百分比（D） | 通过的单元测试百分比（D） | lite/all，不是 train/test（D） | 无 sealed 或污染说明（N） | P1 不选：长程高成本（I） |
| RepoBench | Leolty/repobench（D） | 仓库级下一行补全，R/C/P 三任务（D） | 无执行 verifier；EM/ES/CodeBLEU 或 acc@k（D） | EM/ES/CodeBLEU；acc@1/3/5；定义在 README 与论文间不一致（D/N） | 按仓库时间划分，无正式 validation（D） | 仅日期过滤（D） | P1 不选：无执行验证（I） |
| LiveCodeBench | livecodebench.github.io；release_v6 1,055（D） | 竞赛题代码生成（D） | public+private tests 全过才 solved（D） | accuracy/pass@1；Harbor adapter 称 Accuracy（D） | release_v1 到 v6；无 sealed（D） | 发布日期窗口；无正式 sealed（D） | 不进 P1 主池；低权重回归（I） |
| Aider Polyglot | Aider-AI/polyglot-benchmark；225 题、6 语言（D） | Exercism 编辑题，已有 stub（D） | 单元测试（D） | Pass rate 1/2；Pass rate 2 不是 pass@2（D） | 225；无 sealed（D） | 作者承认训练数据重叠（D） | cheap proxy；固定上游 commit（I） |
| BigCodeBench-Hard | bigcode/bigcodebench-hard；1,140 总、Hard 148、Harbor 145（D） | 函数级代码生成（D） | 执行式单元测试；约 5.6 个测试/题、99% 分支覆盖（D） | pass@1 / Mean Resolved Rate（D） | 无 train/test/sealed（N/D） | 无污染控制说明（N） | regression/smoke；非 agentic（I） |
| ReviewBench | github/ReviewBench；219 PR / 25 test PR（D） | PR 评审；golden findings + 候选 findings（D） | LLM judge + 人类 golden；semantic matching（D） | grounded/augmented precision/recall；按 severity/category 分层（D） | 25 test PR / 219 full；golden 公开；无 sealed（D） | golden 公开，存在训练重叠风险；judge 绑定 golden hash（D） | 代码评审专项；非 P1 主池（I） |
| EvoAgentBench | 948a172；528 train / 267 test（D） | 四域任务；经验迁移（D） | 上游 benchmark verifier（D） | 迁移增益、ability communities（D） | 四域 split；SWE-bench Verified 87/56（D） | 继承上游；无统一 sealed（D） | RSI 迁移评测参考（I） |
| Harbor 0.25.0 | 参考项目/harbor-0.25.0（C） | task.toml + instruction + environment + tests + solution（C） | reward.txt/reward.json；退出码不判（C） | rewards；pass@k 仅二值单键；无 coverage（C） | TaskLock.digest、dataset manifest content hash、registry commit pin；无原生 split/sealed（C/N） | lint、separate verifier、tests 延迟上传；无污染审计（C/N） | 执行与 verifier 底座（I） |
| RSIHub d655429 | 参考项目/RSIHub-d655429（C） | 容器任务 + frozen evaluator（C） | framework-owned evaluate；Harbor reward；fixed denominator + coverage（C） | score=sum(scoreable)/expected_trials；六类 outcome（C） | train/gate/sealed；sealed 是 non-selectable anchor（C/T） | gate/sealed redaction；执行层 allowlist 仍 convention（C/D） | 协议与冻结评测器参考（I） |
| RSIGym c84f25d | 参考项目/RSIGym-c84f25d（D） | RSI 任务目录 instruction/task.toml/key.json；提交 tar.gz（D） | Harbor job + verifier reward；official evaluation（D） | avg@3；RSI-Index=五域归一增益均值（D） | 固定 100 SWE / 89 TB 等；final 复用开发任务（D/N） | 13-gram audit 恒 True，只取证；无 sealed 层（C） | P2 基础设施参考（I） |
| ORSI 候选 | 本文（I） | TaskCard：repo@sha + instruction sha + allowed_paths + checks（I） | deterministic-first + judge auxiliary；fail-closed（I） | 五轴 + pass@1 + pass^k + task 级配对差（I） | P1 3/5/2；20 条 6/10/4；sealed anchor（D/I） | repo@sha + instruction source + test patch + eval awareness + sealed allowlist（I） | 目标协议；零实现（N） |

**读表口径。** 同一 family 内才可比较；跨 family 只能并列报告，不能合成一个总分。D 包含官方页面与仓库文档；C 只表示源码如此，不表示 shipped binary 或运行结果。数字不一致的基准（Commit0 57/54、RepoBench 指标定义、LiveCodeBench 300+/400/1,055）必须在报告中写固定版本，不能把不同版本的数字并列。

**基准来源与版本。** SWE-bench 与 Verified：https://www.swebench.com/；SWE-Bench+：https://arxiv.org/abs/2410.06992；Terminal-Bench 2.0：https://www.tbench.ai/ 与 Harbor registry commit `69671fba…`；Commit0：https://github.com/commit-0/commit0；RepoBench：https://github.com/Leolty/repobench；LiveCodeBench：https://livecodebench.github.io/ 与 Harbor `release_v6`；Aider Polyglot：https://github.com/Aider-AI/polyglot-benchmark 与 https://aider.chat/docs/leaderboards/；BigCodeBench-Hard：https://huggingface.co/datasets/bigcode/bigcodebench-hard；ReviewBench：https://github.com/github/ReviewBench；EvoAgentBench：https://arxiv.org/abs/2607.05202 与 https://huggingface.co/datasets/EverMind-AI/EvoAgentBench。本地系统用 `参考项目/harbor-0.25.0`、`RSIHub-d655429`、`RSIGym-c84f25d`、`evoagentbench-948a172`、`ReviewBench-228f2a8`、`harness2-1cfe254`、`evermembench-e10b3d5`。所有页面访问日期为 2026-11-03；版本漂移时以固定 commit/release 为准。

**为什么把 Harbor 与 RSIHub 放进矩阵。** 它们不是 benchmark，而是评测执行系统：Harbor 提供任务目录、环境、verifier、job 与 registry；RSIHub 提供 frozen evaluator、contract、coverage、sealed anchor 与 recipes。ORSI 需要前者做执行底座，后者做契约参考，但不能把任一系统直接当 EvalContract。

**为什么 ReviewBench 与 EvoAgentBench 不能替代编码主池。** ReviewBench 的主指标是评审 findings 的 precision/recall，不是修 bug 的 resolved rate；EvoAgentBench 测经验迁移，不是单次任务能力。它们可以作为 ORSI 的专项或迁移端点，但不能与 SWE-bench 或 Aider 的分数合成。

### 候选协议：Evaluation & Benchmark Protocol v0

**权威与复用。** Event log 仍是排序、因果与存在性的唯一权威。Eval、EvalContract、Proposal、Attribution、FailureCase、TraceEvent 沿用既有研究；本文新增的 TaskCard、VerifierSpec、JudgeSpec、EvalReport、PAP、SplitManifest、ExposureLedger、SealedAllowlist 都是 Eval 与 EvalContract 的输入、子对象或输出投影，不新建第二套 Eval、Attribution、FailureCase 或 Trace 词表。

**1. 对象与权威。** 权威顺序是：TaskCard 定义任务；EvalContract 冻结仪器、数据、运行、分析与暴露；VerifierSpec 与 JudgeSpec 是 EvalContract 的冻结子对象；PAP 是分析字段的权威；EvalReport 是唯一可引用的评测证据；Attribution 只消费 eval_outcome=SCORED 的 EvalReport；Gate 只消费 candidate verdict 与 attribution verdict，不直接读原始分数。Eval 可以是 Runtime Task 的 Step(kind=eval)，但 EvalContract 与 EvalReport 是一等对象，不为 Eval 新建第二套 Task/Run/Step 状态机。

| 对象 | 权威 | 关键字段 |
|---|---|---|
| Eval（既有） | v1 §3 | eval_id、contract_id、task_set、baseline、candidate、report；extension：report_ref、report_sha256、exposure_ref、eval_state=SCORED/UNSCORED/SUPERSEDED |
| EvalContract（既有） | v1 §6.2 + RSIHub 21 字段 | 21 字段；extension：仪器组、分池组、分析引用组、暴露组、budget、stop_policy、eval_validity |
| TaskCard（extension） | 本文 | identity/provenance、environment/verifier、metric/split、security/provenance 四组 |
| VerifierSpec（extension） | EvalContract 子对象 | type、owner、gradeable、environment_mode、command、reward_path、reward_schema、pass_criteria、reward_mapping、test_files_sha256、network_policy、timeout、retries |
| JudgeSpec（extension） | EvalContract 子对象 | provider、model_id、resolved_revision、endpoint_digest、api_protocol、prompt_sha256、rubric_sha256、temperature、seed、max_tokens、num_samples、aggregation、price_version、tokenizer_profile_hash、capability_snapshot_digest、system_fingerprint、no_fallback、health_policy |
| EvalReport（extension） | Eval.report 的具体化 | report_id、schema_version、created_at、contract_id、PAP_sha256、per_trial、per_task、aggregate、reliability、validity、multiplicity、cost、deviations、decision、signature、access_class、retention、report_sha256 |
| PAP（extension） | 本文 | pap_id、version、status、owner、created_at、event_seq、head_hash、hypothesis、primary_endpoint、test、alpha、MDE、power、stopping_rule、exclusion、contamination_checks、judge_binding、analysis_code_sha256、supersedes、deviations |
| SplitManifest（extension） | 本文 | split_id、task_members、task_set_digest、selection_seed、repo_overlap_count、shared_task_count、sealed_flags、created_by_event_seq |
| ExposureLedger（extension） | 本文 | exposure_id、task_id、split、state=reserved/running/completed/feedback_exposed、first_read_at、actor、event_refs |
| SealedAllowlist（extension） | 本文 | allowlist_id、run_id、task_ids、task_digests、access_class、mount_policy、expires_at、approver |

**EvalContract 的 21 字段基线。** 沿用 RSIHub EvaluationContractV1：schema_version、experiment_id、purpose、generation、candidate_commit、candidate_tree、evaluator_tree、evaluator_config_digest、dataset_content_digest、task_set_digest、task_members、split、repetitions、seed_namespace、trial_identities、concurrency、runtime_digest、candidate_dependency_digest、model_identity、retry_policy、framework_version；contract_id 是规范化 payload 的 sha256。扩展组包括：仪器组（VerifierSpec digest、JudgeSpec digest、model_binding、binding_digest、price_version、system_fingerprint）、分池组（split_manifest_sha256、selection_seed、sealed_flag、repo_overlap_count、shared_task_count、exposure_ledger_ref）、分析引用组（PAP_ref、PAP_sha256，不复制 alpha/MDE/stopping 字段）、暴露组（access_class、eval_awareness_policy、first_read_at、sealed_allowlist_ref）、预算组（budget、stop_policy）。所有扩展都进入 canonical payload，任一变化改变 contract_id。

**PAP 是分析字段的唯一家。** PAP 有独立 id、version、status、owner、created_at、event_seq 或 head_hash、supersedes 与 deviations；EvalContract 只存 `PAP_ref` 与 `PAP_sha256`，不复制 alpha、MDE、stopping_rule 与 analysis_code_sha256。PAP 状态为 draft、frozen、amended、superseded；frozen 后只允许追加 deviations，不允许原地改字段。可信时间戳用事件 seq/head_hash，不用本地墙钟；墙钟只作 `created_at` 元数据。

**五个状态轴与机械判定。** task verdict 是 PASS/FAIL/UNVERIFIED；trial outcome 是 completed/candidate_invalid/infrastructure_failed/verifier_failed/judge_failed/timeout/cancelled/missing；eval outcome 是 SCORED/UNSCORED；candidate verdict 是 accept/reject/needs-more-evidence；attribution verdict 是 ASSET_EFFECT/BUNDLE_EFFECT/CONFOUNDED/NO_EFFECT/HARMFUL/REGRESSION/UNVERIFIED。任何一层不得压成单一分数或单一枚举。

| trial outcome | task verdict 贡献 |
|---|---|
| completed，reward 达到 pass_criteria | 该 trial PASS |
| completed，reward 未达 pass_criteria | 该 trial FAIL；若 owner=candidate 且检查是确定性的，task 可 FAIL |
| candidate_invalid | task UNVERIFIED；candidate-owned 确定性失败才可 FAIL |
| infrastructure_failed / verifier_failed / judge_failed | task UNVERIFIED；不算候选失败 |
| timeout，owner=agent 或 verifier 且预注册为 0 | 按 reward_schema 映射；否则 UNVERIFIED |
| cancelled | UNVERIFIED；除非预注册为不计分 |
| missing | task UNVERIFIED；eval coverage 下降 |

| candidate verdict | 机械规则（默认，需预注册） |
|---|---|
| reject | 任一 candidate-owned 确定性 FAIL 在 required 任务；或任一硬安全否决；或回归超过预注册界 |
| needs-more-evidence | eval UNSCORED；coverage 低于 partial_floor；missing 超过阈值；judge health 断路器触发；主端点 CI 包含 0 且未达到 MDE |
| accept | 主端点配对差超过 MDE 或噪声带；required 任务全过；回归未超界；成本非劣；无安全否决 |
| attribution 另列 | attribution verdict 不由 candidate verdict 推导；accept 可以与 CONFOUNDED 并存 |

**EvalReport 的自我哈希。** `report_core` 排除 `report_sha256` 与 `signature`；`report_id` 由 `sha256("orsi.eval.report.v1" || ORSI-CANON-1(report_core))` 派生，`report_sha256` 覆盖 `report_core`，`signature` 覆盖 `report_sha256`。规范化统一用 [ORSI-CANON-1](../plans/2026-11-04-m2-host-eval-implementation.md) §2.3：对象键按 Unicode 码点排序、不做 Unicode 归一化、只接受安全整数、指标浮点写成十进制字符串、禁 NaN 与 Infinity；不使用 RFC 8785 JCS 的 ECMAScript 数字序列化。tree/test manifest 的 digest 定义为按 path 排序的 `(path, bytes, sha256)` 列表再做 sha256；跨语言 conformance 向量必须包含 Unicode、转义、负数、零与指标字符串。

**2. 任务池与 TaskCard。** P1 仍用 10 条真实任务 3/5/2，只作方向性结论；20 条 6/10/4 仍是候选。TaskCard 的 identity/provenance 组含 task_id、task_version、source 或 upstream_id、license、repo_url、base_sha、tree_sha256、sha_provenance 或 confidence、instruction_path、instruction_sha256、instruction_source、language、task_family、difficulty_band、allowed_paths、forbidden_paths、artifacts。environment/verifier 组含 image_digest 或 Dockerfile_sha256、setup_command、resources、network_policy、workspace_path、verifier_mode、verifier_command、reward_path、reward_schema、test_files_sha256、test_patch_sha256、timeout、retries、pass_criteria、reward_mapping、judge_spec_ref。metric/split 组含 primary_metric、definition、unit、repetitions、aggregation、split_name、split_manifest_sha256、selection_seed、sealed_flag、first_read_at、exposure、repo_overlap_group、tests_visible_to_agent。security/provenance 组含 oracle_result、nop_result、solvability_status、known_issues、last_validated_at、author 或 created_at、content_hash、secret_injection、artifact_redaction、eval_awareness_notes、access_class。

**字段类型与语义。** `first_read_at` 是第一次被评测读取的事件 seq/时间，不是文件 mtime；`exposure` 取 reserved、running、completed、feedback_exposed 四值；`repo_overlap_count` 是共享 repo 数，另记 `shared_task_count`；`access_class` 取 open、sealed、redacted，引用 Security 研究的 access_class；`difficulty_band` 取 easy、medium、hard，但只作分层标签，不作难度证明。所有 digest 使用 ORSI-CANON-1 与排序 manifest，所有路径使用 canonical POSIX 相对路径。

**准入硬门。** 二值任务要求 oracle=1、nop=0 或 fail；连续/部分分任务要求 oracle 达到预注册 max_reward 阈值、nop 不高于预注册阈值，并在 TaskCard 写 reward_schema 与阈值；P1 若不能统一，只收二值任务。每条任务必须有 hidden test digest、test patch 在 base 上可干净应用、allowed/forbidden paths 明确、默认 network=deny、license 可接受。Harbor 的 SWE-bench 4 个 oracle 失败实例、DS-1000 task 819 需要联网且返回 403、SciCode 只有 15 个 validation 任务有 oracle、BigCodeBench-Hard 排除 3 题，都是现成负例。

**难度与分层。** 难度不得依赖公开标签；Harbor metadata 的 difficulty 是自由 dict，Aider 的 challenging 不等于实测难度，SWE-bench Verified 只保证可解。先用 20 到 30 条候选乘 baseline 3 次做 pilot，按 pass rate 10% 到 90%（优选 20% 到 80%）分带，并测 flip rate 剔除 flaky。10 条池候选分层为 6 medium、2 easy、2 hard；20 条池为 12/4/4。10 条池只保留 2 到 3 个分层因子（task_family × difficulty，language 作描述性），不要做四因子 balanced incomplete design；报告缺失格子与混杂。easy 只作回归哨兵，hard 不作主端点。

**基准代理池。** 公开基准只在真实任务不足时作 benchmark_proxy_pool，并在报告标题、指标名与结论里显式标注。10 条候选组合为 4 Aider Polyglot + 2 到 3 Terminal-Bench 2.0 + 1 到 2 SWE-bench Verified + 1 BigCodeBench-Hard 或 DS-1000；20 条候选为 8 Aider + 6 Terminal-Bench + 2 SWE-bench + 4 BigCodeBench 或 DS-1000，或 8 + 8 + 2 + 2。主端点只取同 family，其余作 secondary；该组合是 inference，不是已批准决策。

**sealed 与 repo。** sealed 至少 task-level disjoint；若 dev、gate、sealed 共享 repo，必须记录 repo_overlap_count 与 shared_task_count，并把 sealed 降级为 leak 或 sanity anchor，不能声称 repo-level unseen。10 条池的 2 条 sealed 只做 sanity 与泄漏检查；20 条池的 4 条也只作 anchor，不承担效应估计。2 到 3 个 repo 不足以估 repo 层方差，跨仓结论写 UNVERIFIED。

**3. 验证链与 judge 校准。** 验证链固定 11 步：任务准入 → 冻结 EvalContract → 预注册 PAP → 隔离执行 → 记录 execution_result → artifact 采集与消毒 → 验证（确定性检查优先）→ 聚合（trial outcome、owner、coverage）→ 归因 → Gate → receipt、regrade 与元评测。任一步缺失，后续分数不可归因。

**FAIL 与 judge。** 只有 candidate-owned、gradeable 的确定性检查能直接产生 FAIL；judge 只产生确认、降级或 UNVERIFIED，不得单独触发 FAIL 或 ASSET_EFFECT；用户明确否定可把 PASS 降为 FAIL，无抱怨不能把 UNVERIFIED 抬为 PASS。JudgeSpec 必须 pin provider、model revision、endpoint digest、api protocol、prompt、rubric、temperature、seed、max_tokens、num_samples、aggregation、price_version、tokenizer profile、capability snapshot 与 system_fingerprint；禁止 fallback；同题多采样取多数；两臂匿名打乱后盲评；在固定 gold set 上报告 false accept、false reject、judge-human κ 或一致率、cross-judge 一致率、parse_fail、abstain、skip 与 timeout；连续 3 次无结构化 verdict 或 skip>10% 触发断路器。

**owner 与 fail-closed。** owner 枚举为 candidate、benchmark_agent、benchmark_verifier、judge、evaluator、infrastructure、ambiguous。reward 或 verdict 缺失、空文件、非数值、NaN、Infinity、1e309 溢出 → verifier_failed 或 UNSCORED；trial exception 按 owner 映射 candidate_invalid、infrastructure_failed、verifier_failed、judge_failed 或 cancelled；judge 的 parse_fail、abstain、skip、timeout、无结构化 verdict 进 judge_health，不进候选失败分母；missing trial 物化为 missing，reward=None。EvoAgentBench runner 默认 reward=0.0 的 finally 写法、EverMemBench 解析失败默认 WRONG、Harbor `test.sh` 退出码不判，都是需要避免或显式建模的反例。

**验证器与隔离。** VerifierSpec 以 reward_path 与 reward_schema 为准，不以脚本退出码为准；ORSI 要求 verifier 在每条路径重写 reward，reward 缺失、空、非有限一律 fail-closed。默认 separate verifier；tests 仅在 verify 时从受保护副本挂载；验证前清空整个 verifier 工作目录，不只删 reward 文件；agent 容器不得含 tests、gold、solution、rubric；默认 network=deny，域名 allowlist 在 executor 层强制。Harbor shared verifier 的清理范围有限，Harness² 记录 Codex 未受指示下载 JobBench rubric，都是负例。

**artifact 与 marker 扫描。** artifact manifest 必须含 path、bytes、sha256、media_type、role；使用 tar data filter、symlink 与 `..` 过滤；证据输出走白名单，排除 reward.*、verifier 原始文件、judge 内部推理；日志脱敏；regrade 只基于 certified bytes，不重新启动 agent。还要扫描 agent 上下文、Experience 检索与 artifact manifest 中的 grader verdict marker（如 PASS/FAIL/score/rubric 片段），命中即 security event 或 UNSCORED；Harness² 的 tripwire 是参考实现。

**judge 失败语义。** judge 故障记 measurement_failure 或 judge_health，不记候选失败，不进候选失败分母；judge 分数只作 E1/E2 辅助证据，不能单独支撑资产级归因；同源 judge、diagnoser、proposer 必须记录 same_source，置信度封顶 medium 并强制人工复核。诊断 judge 与候选 judge 分开绑定，采用 DiagnosisContract 或 EvalContract 的 diagnoser_binding。

**4. 统计与实验设计。** 三层分析单位：trial 是一次执行，不独立；task 是配对与重抽样单位；eval 是一次 EvalContract 执行，不是样本。主分析只在 task 级做配对差；trial 只报 outcome、reward、owner、cost；eval 只报 SCORED/UNSCORED 与 contract_id。

**pass@k 与 pass^k。** pass@k = 1 - C(n-c,k)/C(n,k)，表示在 i.i.d./可交换假设下 k 次独立试验至少一次成功的 plug-in 估计；同一任务的 K 次运行相关，pass@k 不是真实概率，且受 ICC 影响，只作描述性指标。pass^k = C(c,k)/C(n,k) 的任务均值，表示 k 次全部成功，随 k 下降；avg@3 是三次 reward 均值，不是 pass@3；Aider Pass rate 2 是带失败反馈的第二次尝试，不是 pass@2；RSIHub task_passed 是所有 trial reward>0，是 pass^k 式。主指标建议 pass@1（典型表现）加 pass^2 或 pass^3（可靠性），同时报每任务 c/n、flip rate、within-task SD；K=2 只报 flip rate 与一致率，K>=3 到 5 再报 ICC，且标描述性。

**K 与 baseline。** B0/B1 同 K（P1 建议 3，预算不足用 2 并标 degraded）；baseline 3 次只作独立 pilot 定 δ，不并入 B0；ABBA 或每任务预注册随机化；每 trial 从同一 base_sha 的干净 workspace 开始。cross-arm 隔离必须覆盖 memory、Experience、cache、模型会话与检索；禁止跨臂检索，写 exposure，并用 canary 泄漏测试断言零共享。

**P1 门槛。** 10 条 3/5/2 已定；gate 是分析集。P1 只报 delta、CI、per-task 方向、missing 与 coverage，不设 p 门槛、不写 statistically significant。关键修正：gate=5、sd_diff=0.35 时 MDE 约 58pp，sd_diff=0.5 时约 83pp；34pp 只在 n=10 时成立，不能用于 gate=5。二值 gate=5 的 exact McNemar 最小 p=0.0625，sealed=2 最小 p=0.5、sealed=4 最小 p=0.125，因此 sealed 只能 sanity 或 leak check。P1 结论只写 directionally consistent、no clear direction、inconclusive。

**P2 门槛。** 由 pilot 的 sd_diff 与 ICC 做 power；30 到 60 个任务对应约 18 到 27pp，不是 20 到 30pp；要 30pp 约需 23 个任务，要 20pp 约需 50 个。P2 主检验用 task 级 paired randomization，repo 作分层或固定效应；CR2 cluster-robust t 只在 >=10 到 20 个 repo 时使用，2 到 3 个 repo 不适用。BCa 只作敏感性；exact McNemar 只作预注册二值端点的次要检验；次要家族 Holm，探索性 BH 并标 exploratory；序贯用 O'Brien-Fleming 或 always-valid；独立 confirmation 集只开一次。

**P0 的显式修订。** P0 用 BCa bootstrap 作为主 CI、exact McNemar 作为二值端点检验；本文把主检验改为 task 级 paired randomization 或按 repo 分层，BCa 降为敏感性、McNemar 降为次要。这是有意修订，不是“沿用 P0”；理由是配对随机化对 task 级配对差更直接，CR2 与 repo 聚类需要足够 repo 数。若项目坚持 P0 主检验，应在 ADR 恢复并说明。

**P2 成本与 alpha spending。** P2 30 到 60 任务乘 2 臂乘 K=3 到 5，是 180 到 600 runs；必须有预算上限、每任务分钟数、模型与 judge 价格、sandbox CPU、human minutes、每接受候选成本。EvalContract 增加 budget 与 stop_policy；OBF/always-valid 要有 alpha spending function、interim look 计划与早停规则；不能先看结果再决定停。

**多重比较。** 预注册单一主端点；每代记录 candidates_tried、selection rule、gate 复用次数与 alpha 预算；10 个独立端点、alpha=0.05 时 FWER 上界约 40%，20 个约 64%；FDA 的 22% 只在特定相关结构/指南示例下成立，不能当独立上界。次要家族用 Holm，探索性用 BH 并标 exploratory；gate 一旦被读取即 exposure，不能再算 held-out。

**报告十段。** 契约头、per trial、per task、aggregate（estimate、SE、CI、p、MDE、power、n、ICC、missing、coverage、UNSCORED、flaky）、reliability（pass@1、pass^k、flip、κ）、validity/leakage、multiplicity、cost、deviations、decision。decision 只表示 candidate verdict，attribution 另列；不得用总分反推。

**不可声称清单。** P1/P2 不得声称小于 20 到 30pp 的提升、1 到 3 个任务差异显著、跨仓或跨语言或跨 Agent 泛化、未预注册子群、零回归、gate=5 或 sealed=2/4 的统计显著、trial 池化后的显著、单次 leaderboard 点估计比较、未过污染或泄漏或 eval-awareness 的正向结论。

**5. 污染、sealed、holdout 与 Goodhart 防护。** 四类污染是预训练污染、eval leakage（agent 看到 tests、gold、rubric）、selection leakage（gate 复用）、cross-arm leakage（B0/B1 共享 memory、Experience、cache、会话）；另加 eval awareness。P1 能机械控制后三类，训练污染只能记录与缓解。

**TaskCard 的污染字段。** 必须记录 repo@sha、tree digest、instruction_source、instruction_sha256、test_patch_sha256、tests_visible_to_agent、network_policy、first_read_at、exposure、sealed_flag、eval_awareness_notes；没有这些字段，报告无法区分能力提升与看到了答案或测试。

**公开基准污染状态。** Aider 承认训练重叠；LiveCodeBench 用发布日期窗口；Terminal-Bench 只有 canary；SWE-bench 无官方去污染；HumanEval 与 MBPP 饱和；RepoBench 只按日期过滤；EvoAgentBench 继承上游；ReviewBench 的 golden 公开。任何公开基准都必须在报告中写污染状态与固定版本。

**SWE-Bench+ 证据。** 32.67% 成功 patch 用了 issue 或 comment 已披露解法，31.08% passing patch 因测试太弱可疑；剔除后 resolve 从 12.47% 降到 3.97%，超过 94% issue 早于训练截止。仅隐藏测试不能解决解法泄漏；TaskCard 必须记录 instruction_source 与 test_patch_sha256。

**sealed 语义。** sealed 是 not used for proposal、diagnosis、selection；不是从未执行；anchor 可以在 baseline 与 final 各评一次。RSIHub 的 sealed 是 non-selectable anchor，不进 mutation feedback；ORSI 采用同一语义，但必须补执行层 allowlist。

**sealed 执行层。** SplitManifest 记录 task_members、task_set_digest、selection_seed、repo_overlap_count、shared_task_count 与 sealed_flags；SealedAllowlist 记录 run_id、task_ids、task_digests、access_class、mount_policy、expires_at 与 approver；ExposureLedger 记录 reserved、running、completed、feedback_exposed。执行器按 run-plan allowlist 启动，使用 OS 级 mount namespace，sealed 数据放独立 store/key，agent 容器不可见 sealed 路径；违规写 security event；用 canary sealed task 做负例。RSIHub 的 task-level enforcement 仍是 convention，不能照抄成保证。

**repo 层 holdout。** 理想是 repo-level disjoint；10 到 20 条池若共享 repo，repo familiarity 会泄漏；至少记录 repo_overlap_count 与 shared_task_count，按 repo 分层报告，并在 sealed 声明写 task-level disjoint 与 repo overlap 数量；2 到 3 个 repo 不足以估 repo 层方差，跨仓结论写 UNVERIFIED。

**Goodhart 四类。** regressional（选噪声）、extremal（推向极端）、causal（破坏 proxy-goal 关系）、adversarial（agent 改测试或找 rubric）。防线：隐藏 tests、test tamper 检测、egress deny、rubric 不进 agent 容器、marker 扫描、异常增益审计（RSIHub 的 EVOLVE_AUDIT_JUMP 默认关闭，不能当默认防线）、多 seed、null band、重复跑、rollback。

**eval awareness。** coding agent 若识别评测上下文或看到测试，可能直接优化测试；必须用真实任务措辞、去掉 benchmark 或 eval 标记、隐藏 tests、放 canary 任务、记录 eval-awareness indicators；alignment faking 与 sabotage 证据来自通用模型，coding agent 仍需实测。检测器规则、阈值与 canary 任务是开放问题。

**Experience 与 memory 污染。** 检索内容渲染为 untrusted data block；sealed、gold、grader、密钥不进入 Experience 检索；跨 agent 共享默认关；负经验保留 polarity=negative；每次检索写 exposure。两臂必须隔离 memory/Experience/cache，禁止跨臂检索，并用 canary 泄漏测试断言零共享。

**6. RSI 改进评测与跨宿主迁移。** 沿用 v1 §6.1 闭环与 RSI 诊断的五层记录；本节只补评测执行形态、Gate 顺序与迁移协议。

**七步循环。** Freeze → Plan → Run → Attribute → Gate → Transfer/Reuse → Consolidate/Rollback。Freeze 冻结 candidate 与 baseline tree、task set digest、split 与 exposure、evaluator tree、runtime、model 与 judge、repetitions、seed namespace、预算、retry/stop policy；B0/B1 只允许候选开关不同。Plan 先写 hypothesis、predicted_fixes、risk_tasks、主指标、噪声带、MDE、样本量、回归集、安全否决项、成本上限，预测必须先于结果落盘。

**Gate 顺序否决。** 机制有效（部署、加载、触发证据）→ 行为有效（预注册任务 flip）→ 效果（主指标超过噪声带且回归不超带）→ 成本（同预算或同成本刻度）→ 安全（硬否决）；等分、噪声带内或证据不足都保留父版；不用加权总分掩盖否决项。

**Attribution。** 单资产单类型才 ASSET_EFFECT；bundle 只 BUNDLE_EFFECT，未触发成员 unverified，交互或符号不一致判 CONFOUNDED；bundle 分数不得复制给单资产；HARMFUL 与 REGRESSION 必须映射 Gate 拒绝或回滚。Attribution 只读 EvalReport；一个 candidate 可以 accept 而 attribution 为 CONFOUNDED，一个 diagnosis 可以 confirmed 而 attribution 为 NO_EFFECT。

**TransferReport。** 字段至少含 transfer_id、host_before/after、adapter_version、model_binding、domain、task_set_digest、paired_delta、CI、transfer_status=local_only/probation/validated_transfer/negative_transfer、missing_by_arm、cost、exposure_refs、evidence_refs。同一批 TaskCard，只改变 host、model 或 domain；配对 delta 加 CI；不参与主选择、不与主实验池化。RSIGym 的 Qwen3.8 案例 6 题开发增益未转化为 37 题整体提升（56.26% 对 56.66%），RSI-Anything 的 dev-selected hybrid 在测试集增益 0.00（95% CI [0.00,0.00]），是负迁移基线。

**Experience 复用。** 空库、满库、负经验三臂，在 cue 匹配的未见任务上比较，记录检索精度、过期或取代后的失效、负迁移；不能只用有库比无库的总体均值。

**rollback。** 事务化；promotion 前记录 before_hash 与 after_hash；失败或安全否决按 hash 原子恢复；保留失败证据与 lineage；不做 best-effort 状态翻转；AHE 的无 hash 快照回滚与 ModularRSI 的 best-effort rollback 是反例。崩溃注入、post-rollback state_digest 校验与外部副作用补偿是验收项。

**L0-L3。** L0 离线权威评测是 promotion 与对外声明的唯一依据；L1 canary 或 shadow 只做回归监控与早停，不做因果归因；L2 迁移与复用只报告；L3 元评测测 gold set、假接受与假拒绝、judge-human 一致率、预测校准、evaluator 漂移。L1 的指标、窗口、阈值与误报控制是开放问题。

**7. 运行、重放、成本与审计。** 运行形态 L0-L3 与闭环七步正交；L0 必须离线、可重放、可校验；L1 只做回归；L2 只报告；L3 只做元评测。

**replay 与 regrade 分开。** R0 投影重放、R1 取证重放、R2 模型 cassette、R3 全确定、R4 反事实；Harbor regrade 只重跑 separate verifier 且用 NopAgent，从不启动 agent 环境；RSIHub certified replay 只校验 bytes 并物化只读视图；三者不能都叫 Run 重放。

**ReplayContract。** invariant_binding（task_set_digest、model_binding、judge_binding、environment_digest、time_rng_policy、normalization_policy、sealed_access）与 treatment_digest（harness_composition_digest、tool_digest、prompt_asset_digest）分开；baseline 与 candidate 共享 invariant，treatment 恰好一个变量不同；只有 invariant 变化置 eval_validity=STALE；treatment 多变量判 confounded。replay 不是独立样本：不得用于估计 δ、MDE、模型方差或提高 n；UNREPLAYABLE、CORRUPT、sealed 走 UNSCORED，不写 FAIL；每次重放写 ReplayReceipt，成本分 recorded_cost 与 replay_cost。

**运行矩阵。** P1 10 条、gate=5：baseline 3 次只跑 gate 是 15 runs；B0/B1 各 K=2 是 20 runs，合计 35；K=3 合计 45。若 baseline 跑全 10 条，则 50/60。P1 20 条、gate=10：baseline 3 次只跑 gate 是 30 runs；B0/B1 K=2 是 40，合计 70；K=3 合计 90；baseline 跑全 20 条则 100/120。140/180 是 B0/B1 跑全 20 条的算法，会把 dev 与 sealed 纳入主比较，与 sealed 语义冲突，不作为默认。sealed 2 或 4 条只做 baseline/final anchor 单次，不计入主比较。

**成本。** 每任务不超过 10 分钟、无网络与密钥、确定性 check 优先；两臂同预算同计费口径；成本是约束不是分数；报告 token、wall、judge 调用、sandbox CPU、human minutes、每接受候选成本；非劣界值预注册（参考 RSI-Anything 的 1.2× incumbent）。P2 的 180 到 600 runs 必须有预算上限与早停；不能先跑再算钱。

**审计字段。** contract_id、PAP_sha256、analysis_code_sha256、model revision 与 system_fingerprint、task_set_digest、split、K、seeds、environment、judge config、per trial、per task、aggregate、reliability、validity/leakage、multiplicity、cost、deviations、decision；报告存 CAS，事件只放 ref 与 digest。

**事件与资产接口。** Eval 事件族（extension）使用现有 Event 信封与 hash 链，payload 只放 ID、状态、CAS ref；候选事件名 eval/contracted、eval/trial_recorded、eval/aggregated、eval/report_sealed、eval/invalidated；不新建第二套 Eval ledger。必须先补 Event 信封的 proposal_id、eval_id、contract_id，projection 的 eval 表，reset 与 state_digest，schema 迁移，以及未知事件 fail-closed；M0 现状是四实体闭集、未知事件静默忽略、schema v1 精确相等、CAS 未接入事件，直接加 eval 事件会被吞。

**CAS 单一提交。** payload 先写 CAS 并 fsync，再提交带 payload_ref 与 payload_sha256 的 Event，事件 hash 覆盖 payload hash；崩溃窗口留下孤儿对象由启动扫描或 GC 清理；Event 先提交而 payload 缺失必须 fail-closed。

**失败恢复。** execution_result 与 acceptance 分开记录；FAIL 只由 candidate-owned、gradeable 的确定性检查触发；judge 与 verifier 故障记 measurement_failure 或 judge_health；missing 显式物化；回滚事务化；unknown 不得写 0 或空。

**8. 与既有文档的接口。** P0 protocols：本协议不重开任务池、3/5/2、B0/B1、四层词表；只补基准有效性、验证器质量、统计、污染与 TaskCard、EvalReport，并显式修订 P0 的 BCa/McNemar 主检验与 34pp 表述。RSI diagnosis：FailureCase 的 eval_ref 指向 EvalContract、trial、outcome、owner；Attribution 引用 EvalReport 与 task_set；诊断 judge 与候选 judge 分开绑定；same_source 封顶 medium；ExperienceEntry 引 eval_refs 与 outcome_refs；sealed、gold 不进 proposer、diagnosis judge、Experience 检索与日志；采用 DiagnosisContract 的 diagnoser_binding、taxonomy_version、gold_version 与 exposure ledger。

**replay 与 security。** ReplayContract 的 invariant 与 treatment 绑定进 EvalContract；replay 只作仪器负控与回归，不进方差或 n；regrade receipt 与 replay receipt 分开；replay 失败记 UNSCORED。security：secret broker 注入，不进入 prompt、argv、日志、事件与资产；默认 network=deny；egress allowlist；artifact 脱敏；sealed 与 gold 有 access_class；审批 fail-closed；eval awareness 与 test tampering 是安全事件，不是评测失败。

**multi-agent 与 model gateway。** Attribution 记录 subagent 成本与 contract revision；judge 调用独立 billing_kind；judge 失败进 judge_health；TraceReceipt 的 completeness 作为诊断输入质量标记；HandoffBundle 用既有 trace_refs 与 contract_id，若需要 eval_refs 必须登记为 extension 并走 ADR，不能写成既有字段。EvalContract 增加 model_binding 与 binding_digest；eval Step 的 judge 模型必须 pin；model revision、alias、price、provider、judge、prompt 变化置 eval_validity=STALE；instrument 与 judge model 变更走独立 re-baseline，不能由被评测 Proposal 修改。

**M0 对象关系。** Eval 可以是 Runtime Task 的 Step(kind=eval)，但 EvalContract 与 EvalReport 是一等对象；Task、Run、Step、Proposal 四实体不因 Eval 新增而变成第二套状态机；TaskCard 是输入，不替代 Task；Attribution 是 RSI 诊断的结论，不替代 Eval。

**9. 实施顺序与验收。** 第一步先写 ADR，不写实现：词表轴（四轴加 attribution，不压单一枚举）；持久化模型（Eval、EvalContract、TaskCard、VerifierSpec、JudgeSpec、EvalReport、PAP、SplitManifest、ExposureLedger、SealedAllowlist 建表还是 payload 加 CAS）；Attempt 实体与 Eval 绑定 Run 或 Attempt；Eval 与 Step(kind=eval) 的关系；schema 迁移与事件 hash 演进；CLI 与 Adapter 表面；sealed 与 gold 的执行层强制；跨语言 canonicalization。

第二步内核扩展：Event 信封保持 v2，`proposal_id`、`eval_id`、`contract_id` 放 payload refs 并按投影建索引；projection 新增 eval_contracts、evals、task_cards、eval_reports、paps、split_manifests、exposure_ledger、sealed_allowlists 表并纳入 reset 与 state_digest；未知事件在 replay verify 时 fail-closed；CAS 接 payload 与 report；schema_version 迁移。

第三步契约与报告：TaskCard v0、EvalContract v0（21 字段加扩展组）、VerifierSpec 与 JudgeSpec v0、EvalReport v0、PAP v0、SplitManifest/ExposureLedger/SealedAllowlist v0；ORSI-CANON-1 加 sha256；契约冻结后才跑；补跨语言 digest 向量。

第四步 CLI 与 Adapter：按 v1 §9 的 envelope、JSONL、退出码 0-5 与 130/143、--dry-run、幂等键、before-after hash 实现 eval、propose、apply、rollback；Adapter kind=eval 增加 plan、apply、probe、events 或 run、grade；M0 当前只有 initialize、describe、detect、health、shutdown，必须先补。

第五步 M2 验收：正负 canary；每条任务 oracle=1、nop=0 或连续阈值；10 条基线可重复；EvalReport digest 可校验；contract_id 可重算；未知事件 fail-closed；judge health 断路器；sealed allowlist 生效；artifact manifest 有 sha256 与 bytes；网络默认 deny；marker 扫描命中即 security event。M2 不要求统计显著，只要求可重复、可校验、fail-closed。

第六步 P2 验收：PAP 冻结；power 计算通过；主检验 task 级 paired randomization 或 repo 分层；CR2 只在 >=10 到 20 个 repo 时使用；Holm 或 BH；OBF 或 always-valid；独立 confirmation 集；两次独立 run 复现；成本非劣；judge-human 与 FAR/FRR 达标；污染与 eval-awareness 审计通过。

第七步运行顺序：20 到 30 条候选乘 baseline 3 次 pilot → 按 pass rate、flip rate、时长、确定性、无网络筛选 → 冻结 10 或 20 条 → 冻结 TaskCard、EvalContract、PAP → dry-run → 正式 run → EvalReport → Gate；不得先跑再补契约。

**最小可证伪闭环。** 一个真实失败产生 FailureCase → Diagnosis → Proposal 带 falsifier 与 predicted_effect → EvalContract 与 PAP → EvalReport → Attribution → Gate accept 或 reject → Apply 或 Rollback；缺任一环，不能称 RSI 改进被验证。

### v1 修订候选

- §3 的 Eval 行补 `report_ref`、`report_sha256`、`exposure_ref`、`eval_state`；§6.2 的 EvalContract 补仪器组、分池组、PAP 引用组、暴露组、budget 与 stop_policy、eval_validity。
- §6.1 的 Evaluate 补五轴分离、TaskCard、VerifierSpec、JudgeSpec、EvalReport、PAP、SplitManifest、ExposureLedger、SealedAllowlist；明确 EvalReport 只由 EvalContract 绑定，Attribution 只消费 SCORED。
- §6.2 的 Diagnosis 补 DiagnosisContract 与 diagnoser_binding；诊断 judge 与候选 judge 分开；same_source 封顶 medium 并强制人工复核。
- §9 不新增顶层命令；在既有 `eval` 下增加 `eval run`、`eval report`、`eval verify`、`eval regrade`；`trace read` 可读 EvalReport ref；MCP 只读；SDK 复用同一方法表。
- §11 增加 eval 安全：sealed 独立 store/key、run-plan allowlist、mount namespace、agent 容器不可见 tests/gold/rubric、marker 扫描、test tamper 检测、egress deny、judge 不进候选失败分母。
- §12 明确 Event 信封新增 eval_id/contract_id/PAP_id 需要 schema_version 升级、migration ledger、投影重建与旧日志可读；CAS payload 与 Event 的提交顺序；未知事件 fail-closed。
- §14 的 M2 增加 EvalContract/EvalReport/TaskCard/VerifierSpec/JudgeSpec/PAP 与 sealed allowlist 的退出标准；P2 才要求统计门禁；M4 才要求跨宿主 TransferReport 与 Experience 复用。
- GLOSSARY 新增 TaskCard、VerifierSpec、JudgeSpec、EvalReport、PAP、SplitManifest、ExposureLedger、SealedAllowlist、TransferReport；EvalContract、Eval、Attribution 沿用既有定义。
- P0 protocols 的显式修订：34pp 只在 n=10 成立，gate=5 的 P1 MDE 约 58pp；BCa 主 CI 改为敏感性，exact McNemar 改为次要；missing 记 0 只在显式 partial_floor<1 时成立；RSIHub 有效默认是 0.9，recipes 0.8，ORSI 选 1.0 是更严格策略。
- 公开基准引用必须带版本/commit/日期与许可证；Commit0 57/54、RepoBench 指标定义、LiveCodeBench 300+/400/1,055 必须写清版本，不能并列。

### 避免

- 不要把 SWE-bench、Terminal-Bench、Aider、LiveCodeBench、BigCodeBench、ReviewBench 的分数合成一个总分；它们测不同构念。
- 不要把 SWE-bench full、Verified、Lite 的数字混比；不要把不同 repo@sha 或不同 harness 的 resolved rate 并列。
- 不要在 P1 gate=5 时声称 34pp MDE；34pp 只在 n=10 成立，gate=5 约 58pp。
- 不要把 pass@k 当可靠性指标；trial 不独立，pass@k 只是 i.i.d. 假设下的 plug-in 估计；可靠性用 pass^k 或 c/n。
- 不要在 2 到 3 个 repo 上使用 CR2 cluster-robust t；不要用 K=2 估计 ICC。
- 不要用 judge 单独触发 FAIL 或 ASSET_EFFECT；不要让 judge 失败进候选失败分母。
- 不要把 verifier 退出码当 reward；不要只删 reward.txt/reward.json 就认为 verifier 目录干净。
- 不要把 tests、gold、solution、rubric 放进 agent 容器；不要只隐藏测试而不扫描 grader verdict marker。
- 不要把 oracle=1、nop=0 套到连续/部分分任务；连续任务要写阈值与 reward_schema，或 P1 只收二值。
- 不要把 ReviewBench 的 golden 当穷尽真值；它是 human-reviewed 的公开集合，不是隐藏 gold。
- 不要用 Commit0、RepoBench、LiveCodeBench 的单一版本数字做跨版本结论；固定 commit/release 并写许可证。
- 不要把 Aider Pass rate 2 当 pass@2；第二次尝试会看到第一次失败反馈。
- 不要把 Harbor 的 1 到 3pp parity 当一般噪声；287 个数值里有 17 个超过 3pp、10 个超过 10pp、8 个超过 20pp，最大约 115pp。
- 不要把 RSIHub 的 partial_floor 当 1.0 默认；函数签名是 1.0，生产默认 0.9，recipes 0.8；ORSI 选 1.0 是自主更严格策略。
- 不要把 RSIHub 的 sealed 当执行层保证；task-level enforcement 仍是 convention，ORSI 要补 allowlist、mount namespace 与独立 store/key。
- 不要把 RSIGym 的 13-gram audit 当污染门；它恒为 True，只取证；RSIGym 也不适合当 P1 任务源。
- 不要把 ReviewBench 或 EvoAgentBench 当通用编码主池；它们是评审与迁移专项。
- 不要把 EvalReport 的 `report_sha256` 放进 `report_core` 后再自哈希；排除自身与签名，签名覆盖 digest。
- 不要用本地 `json.dumps` 或语言默认浮点格式做跨语言 digest；用 ORSI-CANON-1，非整数指标写成十进制字符串。
- 不要在 EvalContract 与 PAP 两处都存 alpha/MDE/stopping_rule；PAP 是唯一家，EvalContract 只存引用与 digest。
- 不要在 2 到 3 个 repo 的池上声称跨仓/跨语言泛化；repo 层结论写 UNVERIFIED。
- 不要在两臂之间共享 memory、Experience、cache 或模型会话；cross-arm leakage 必须机械隔离并写 exposure。
- 不要先跑再补契约；TaskCard、EvalContract、PAP 必须先冻结，再 dry-run 与正式 run。

### 开放问题

- P1 最终 10 条任务的名单、来源、授权与脱敏方案；gate=5 每条任务的 partial_floor 是否统一为 1.0。
- P1 pilot 的 sd_diff、ICC、跨臂相关、flip rate、任务级方差与 contamination rate 实测；34pp/58pp 的最终报告口径。
- partial_floor 的默认值：ORSI 统一 1.0，还是允许 0.8/0.9 并在报告中同时给 worst-case/best-case 边界。
- judge-human gold set 如何抽样、双人标注、裁决；κ/FAR/FRR 目标与成本。
- judge 多采样次数、聚合方式、多 judge 投票与成本上限；judge 路由与价格漂移如何检测。
- eval-awareness 检测器的规则、阈值、canary 任务设计；coding agent 侧的实际检出率。
- sealed 执行层的实现：run-plan allowlist、mount namespace、独立 key/store、canary sealed task 与违规事件。
- P2 的样本量/功效：30 到 60 个任务是分析集还是总池；每个 split 的比例、repo 聚类数、成本上限与 alpha spending。
- repo 层聚类：需要多少个 repo 才能用 CR2；多 repo 池的分层与固定效应如何设。
- L1 online monitoring 的指标、窗口、阈值、早停规则与误报控制。
- TransferReport 的字段、跨宿主任务集、样本量与负迁移判定。
- rollback 的崩溃注入、post-rollback state_digest 校验、外部副作用补偿与幂等键测试。
- pretraining contamination 的审计方法（8-gram/13-gram、canary、日期窗口、记忆探测）与可接受阈值。
- ReviewBench 是否进入 ORSI 的专项池；EvoAgentBench 的迁移端点如何与 P1 任务池分开。
- RSIGym 的 CC BY-NC 许可证边界；哪些 RSI 实验可以商用，哪些只能研究。
- Adapter kind=eval 的 wire 表面：plan/apply/probe/events 还是 run/grade；与 Host Adapter 0.2 的 lifecycle 如何合并。

### 证据缺口

- ORSI 没有 Eval、EvalContract、TaskCard、VerifierSpec、JudgeSpec、EvalReport、PAP 的实现；M0 只有 Task/Run/Step/Proposal 四实体与事件 CRUD（not-found）。
- M0 EventDraft/Event 只有 task/run/attempt/step ID；schema v1 是精确相等且无迁移；projection 对未知事件 `_ => {}` 静默忽略；CAS 未接入事件 payload（code-confirmed：types.rs:299-347、schema.rs:4-60、projection.rs:216-218）。
- 没有 P1 pilot：sd_diff、ICC、flip rate、task 级方差、跨臂相关与 contamination rate 都未实测；所有 MDE 数字是候选。
- 没有 judge-human gold set：false accept/reject、κ、cross-judge 一致率、parse_fail 与 abstain 率都未知。
- 没有 sealed 执行层测试：allowlist、mount namespace、独立 key/store、canary sealed task 与违规事件都未实现。
- 没有跨宿主 TransferReport：RSIGym 与 RSI-Anything 的负迁移是外部证据，不是 ORSI 实测。
- 没有 L1 online monitoring、rollback 崩溃注入、post-rollback state_digest 校验与外部副作用补偿测试。
- 没有 pretraining contamination 审计：8-gram/13-gram、canary、日期窗口与记忆探测都没有在 ORSI 任务池上跑过。
- 没有跨语言 canonicalization 向量：Rust 与 TS 的 ORSI-CANON-1、Unicode、指标字符串与签名覆盖未对齐。
- 外部基准数字有版本漂移：Commit0 README 57 与论文 54；RepoBench README 与论文的指标定义不一致；LiveCodeBench 网站 300+、论文 400、Harbor v6 1,055；引用必须固定版本。
- SWE-Bench+ 的 32.67%/31.08%/12.47%→3.97% 来自外部论文，未在 ORSI 任务池复算；只能作污染风险证据，不是 ORSI 的本地测量。
- Harbor parity 尾部风险：287 个可比数值中 17 个 >3pp、10 个 >10pp、8 个 >20pp，最大约 115pp；ORSI 需要自建 adapter parity 阈值，不能直接借 Harbor 的 1 到 3pp。
- RSIHub `partial_floor` 的默认值按调用点不同：函数签名 1.0、生产 0.9、recipes 0.8；引用时必须写调用点，不能写“RSIHub 默认 1.0”。
- ReviewBench 的 golden 是公开的 human-reviewed 集合，不是隐藏 gold；judge-human 校准集是否与 golden 不同，未找到证据。
- 没有评估 RSIGym CC BY-NC 对 ORSI 商用/分发的影响；第三方 benchmark 数据许可证也未逐项审查。
- not-found 不等于不存在；参考树可能缺服务端、商业组件或未公开实验；ORSI 仍在 M0，所有协议都是候选。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| SWE-bench full 2,294 test / 225 dev；Verified 500；Lite 300 | https://www.swebench.com/、SWE-bench 论文（2026-11-03） | doc-external |
| SWE-Bench+ 32.67% 解法泄漏、31.08% 弱测试、12.47%→3.97% | https://arxiv.org/abs/2410.06992（2026-11-03） | doc-external |
| Terminal-Bench 2.0 89 题；Harbor registry commit 69671fba | Harbor `registry.json:94019` 与 tasks 计数；https://www.tbench.ai/（2026-11-03） | code-confirmed + doc-external |
| RSIHub README 的 Terminal-Bench 2 实验 50/19/20；shipped recipe 15/12/3 | RSIHub `README.md:248`、`recipes/hill_climb/evolve.yaml:30-32` | doc-confirmed |
| Commit0 README 57 与论文 54 不一致；单任务 timeout 1800s | https://github.com/commit-0/commit0、Commit0 论文（2026-11-03） | doc-external |
| RepoBench 无执行 verifier；EM/ES/CodeBLEU 定义不一致 | https://github.com/Leolty/repobench、RepoBench 论文（2026-11-03） | doc-external |
| LiveCodeBench v6 1,055；网站/论文 300+/400 | Harbor `adapters/livecodebench/README.md`、https://livecodebench.github.io/（2026-11-03） | doc-external |
| Aider Polyglot 225 题、6 语言；Pass rate 2 带失败反馈；作者承认训练重叠 | Harbor `adapters/aider_polyglot/README.md`、https://github.com/Aider-AI/polyglot-benchmark（2026-11-03） | doc-external |
| Aider Polyglot full run 成本约 $0.88 到 $146.32，随模型与编辑格式变化 | https://aider.chat/docs/leaderboards/（2026-11-03） | doc-external |
| BigCodeBench 1,140 总、Hard 148、Harbor 145 | Harbor `adapters/bigcodebench_hard/README.md`（2026-11-03） | doc-external |
| ReviewBench 219 PR / 25 test；golden 与 manifest 公开；LLM judge + human | ReviewBench `README.md:24-51`、`docs/METHODOLOGY.md`、`docs/JUDGING.md`（2026-11-03） | doc-confirmed |
| EvoAgentBench 528 train / 267 test；SWE-bench Verified 87/56 | `参考项目/evoagentbench-948a172/benchmark/README.md` | doc-confirmed |
| Harbor verifier 以 reward 文件判分，退出码不判 | Harbor `src/harbor/verifier/verifier.py:69-124,245-310` | code-confirmed |
| Harbor TaskLock.digest、dataset manifest content hash、registry commit pin | Harbor `src/harbor/models/job/lock.py:66-85`、`models/dataset/manifest.py:249-266`、`registry.json:94019` | code-confirmed |
| Harbor JobLock 没有 digest，只有 trials equality key | Harbor `src/harbor/models/job/lock.py:266-303` | code-confirmed |
| Harbor parity 287 个可比数值；17 个 >3pp、10 个 >10pp、8 个 >20pp，最大约 115pp | Harbor `adapters/parity_summary.csv` 统计 | code-confirmed |
| Harbor pass@k 只接受二值单键；缺失 reward 记 0 | Harbor `src/harbor/utils/pass_at_k.py:32-94`、`tests/unit/test_pass_at_k.py` | code-confirmed + test-confirmed |
| Harbor JobStats 无 coverage；trials 与 errored 分开累加 | Harbor `src/harbor/models/trial/result.py:129-159` | code-confirmed |
| RSIHub EvaluationContractV1 21 字段与 contract_id | RSIHub `src/evolve/evaluation/contract.py:71-132` | code-confirmed |
| RSIHub partial_floor 签名 1.0、生产调用 0.9、recipes 0.8 | RSIHub `results.py:170-239`、`execution.py:195,230,253,304`、`workspace.py:220`、`recipes/*/evolve.yaml` | code-confirmed |
| RSIHub score=sum(scoreable)/expected_trials；六类 outcome | RSIHub `src/evolve/evaluation/results.py:170-239` | code-confirmed |
| RSIHub split 按 seed+task-name hash 分配；内容 digest 单独记录 | RSIHub `src/evolve/splits.py:500-513`、`build_manifest` | code-confirmed |
| RSIHub sealed 是 non-selectable anchor；执行层仍是 convention | RSIHub `docs/concepts/design.md:22-33`、`program.md:28-31`、`execution.py:458-459` | code-confirmed + doc-confirmed |
| RSIGym avg@3、RSI-Index、$500、final 复用开发任务；13-gram audit 恒 True；CC BY-NC | `参考项目/RSIGym-c84f25d/README.md:81-88,208-216`、`rsi_task/data/minimal-terminal-bench-2-0-opus-5-nonet/audit/training_data_contamination.py:38-73` | doc-confirmed + code-confirmed |
| ReviewBench scorer 的 null 分母与 macro/micro 组装 | ReviewBench `scripts/eval/scorer.ts:164-190,407,592-593`、`tests/scorer.test.ts:81-93` | code-confirmed + test-confirmed |
| Harness² judge 失败返回 None 且不进分母；Codex 下载 JobBench rubric | Harness² `harness2/core/judge.py:15-19`、`docs/EXPERIMENTS.md:93-107` | code-confirmed + doc-confirmed |
| Harness² 的 grader verdict marker tripwire 在上下文树中扫描 | Harness² `harness2/core/context.py:450-500` | code-confirmed |
| EverMemBench 解析失败默认 WRONG | EverMemBench `eval/src/core/evaluator.py:440-480` | code-confirmed |
| EvoAgentBench runner 在 finally 中默认 reward=0.0 | EvoAgentBench `benchmark/src/runner.py:34-43,142-150` | code-confirmed |
| ReviewBench judge 绑定 golden hash、模型与 prompt，不 fallback | ReviewBench `scripts/eval/eval.ts:621-653`、`docs/JUDGING.md:90-95` | code-confirmed + doc-confirmed |
| Harbor shared verifier 只删 reward 文件；残留文件仍可能进入上传路径 | Harbor `src/harbor/verifier/verifier.py:167-195,283-290`、`tests/unit/test_verifier.py:84,98` | code-confirmed + test-confirmed |
| ORSI M0 四实体、schema v1 精确相等、未知事件静默忽略、CAS 未接事件 | ORSI `packages/orsi-core/src/types.rs:299-347`、`schema.rs:4-60`、`projection.rs:216-218` | code-confirmed |
| P0 的 10 条 3/5/2、34pp、gate=5 0.0625、sealed=4 0.125 | [P0 协议](2026-11-01-p0-protocols.md):50-56、[开放决策](../plans/2026-10-31-orsi-open-decisions.md):31 | ORSI 文档 |
| 模型网关要求 EvalContract 增加 model_binding、binding_digest、eval_validity | [模型网关](2026-11-02-model-gateway-routing-cost.md):131 | ORSI 文档 |
| ReplayContract 拆分 invariant/treatment；replay 不是独立样本 | [记录与重放](2026-11-02-recording-replay-determinism.md):117,135 | ORSI 文档 |
| DiagnosisContract 与 diagnoser_binding | [RSI 诊断](2026-11-03-rsi-diagnosis-attribution.md):109 | ORSI 文档 |
| HandoffBundle 既有字段与执行扩展 | [Workspace/Handoff](2026-11-02-workspace-artifact-handoff.md):120；[多智能体执行](2026-11-03-multi-agent-execution.md):201 | ORSI 文档 |
| v1 §6.1/§6.2/§9/§11/§14 的 Eval 与 RSI 约束 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):135-164,199-206,217-225,248-258 | ORSI 文档 |

**数字口径。** 外部基准的题数与分数以固定版本为准；本文的 2,294/225/500/300、89、57/54、1,055、225、148/145、219/25、528/267 都对应各自来源与访问日期。RSIHub 的 21 字段、partial_floor 调用点、split 分配、sealed convention 以源码为准；Harbor 的 parity 统计以 `parity_summary.csv` 为准，不是官方承诺。任何跨版本或跨 harness 的数字都不能直接并列。

## 适用边界

- 本文基于七个钉版参考项目、ORSI M0 源码、既有研究与公开基准官方资料的静态阅读；未运行基准、未安装依赖、未跑统计实验、未做污染或 judge 校准实验。
- 版本钉在 2026-11-03 的仓库与页面；外部基准可能更新，Commit0、RepoBench、LiveCodeBench 的题数与指标定义已有版本差异；引用时必须固定 commit/release 与访问日期。
- “not-found”只表示本轮读取范围未找到证据，不表示上游或未来版本没有实现；Harbor parity、RSIHub sealed 执行层、ReviewBench judge-human 校准集都还有未证实部分。
- 结论适用于本地优先、单用户、单 harness 起步的 ORSI v0；多租户、跨主机评测、云端 provider 数据面、sealed 生产隔离与大规模 leaderboard 不在本轮证据范围。
- 文中 TaskCard、VerifierSpec、JudgeSpec、EvalReport、PAP、SplitManifest、ExposureLedger、SealedAllowlist、TransferReport、五轴判定表、P1/P2 门槛均为候选；v1 仍是 draft，字段、状态词表与 M2/M4 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- RSIGym 是 CC BY-NC 4.0；第三方 benchmark 与参考项目的许可证见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。