# 行业评测集组合评测：56 条目录的可用性、风险与 ORSI 接入顺序

Type: survey
Status: current
Updated: 2026-11-12

一句话说明：对 [56 条数据集目录](../../packages/orsi-eval-demo/datasets/catalog.json) 做 7 轴评分与本地数据探测；23 条 direct 已全部下载并逐文件哈希核验，当前 Rust demo 可直接消费 BFCL v3 simple（builtin）以及 direct 中的 multiple/live-simple/parallel（`--tool-suite --bfcl-category`），其余条目要么需要 parquet/verifier adapter，要么需要 Docker/VM/模型等 runtime，本轮没有候选模型，因此不产出模型跑分。

## 1. 结论

目录共 56 条，评分分布为 A 档 14 条、B 档 20 条、C 档 18 条、D 档 4 条；A/B 档共 34 条，逐条说明见 §4，完整 56 行见 §3。

当前真正可由 Rust tool suite 消费的是 BFCL v3 simple（`builtin`，不在 23 条 direct 内）以及 direct 中的 multiple、live-simple 与 parallel：`--tool-suite --bfcl-category simple|multiple|live-simple|parallel` 已接通，multiple 按官方 one-expected-call 选择语义做 `matching_scope=expected_function_only`（只匹配 `possible_answer` 精确命名的期望函数，distractor 不参与），live-simple 结构与 simple 相同但文件名/pin 不同且不是 sealed，parallel 按官方 `parallel_function_checker_no_order` 的 candidate-count equality 与 possible-answer-order greedy 语义做 `matching_scope=parallel_no_order_greedy`（BFCL v3 数据每题 2-8 个 expected calls，loader 按该数据不变量拒绝越界；不是最大二分匹配，仍是 derived 实现）。simple 数据已存在于仓外 `/tmp/orsi-bfcl-v3-simple`（既有 `--fetch-bfcl` 产物），本次复核了 `SHA256SUMS` 与固定 revision，并在本机跑通 30 条抽样，baseline 0/30、candidate 1/30、gain 1、C1/ACCEPT；multiple（200 题）、live-simple（258 题）与 parallel（200 题）也已用同一命令、空 predictions 抽样 30 条验证 loader/pin/C0，parallel 的 expected-call predictions 抽样 30 条为 30/30、C1/ACCEPT。这些是单轮 tool-call harness smoke，不是 BFCL 榜单分数，也不是 Agent 能力或 RSI 证据。

数据获取是完整的：23 条 direct 全部落到仓外 `/Users/80417957/Documents/datasets/orsi-eval`，69 个文件、37,974,570 字节，逐文件 SHA-256 与 catalog pin 一致，`--verify-datasets` 报告 23 条全部 `ok`、0 missing、0 mismatch、0 unpinned、0 manifest warning。但“可下载”不等于“可运行/可评分/可再分发”：12 条 direct 是 parquet 条目，当前 Rust 侧没有 parquet 解码器；JSONL/CSV 条目也没有对应的 suite；gated、docker、git、blocked 共 32 条没有下载。

评测执行高度依赖 adapter/runtime：parquet reader 是解锁 12 条 direct 的第一道门；exact/choice verifier 和 code sandbox 是第二道门；BFCL simple/multiple/live-simple/parallel 已接入 `--tool-suite --bfcl-category`（multiple 按官方 one-expected-call 选择语义，parallel 按官方 no-order greedy 语义）；SWE-bench、Terminal-Bench、OSWorld、WebArena 等需要 Docker/VM/浏览器；GAIA、HLE、GPQA、AppWorld、WorkArena 等需要 gated 访问或外部服务。

本轮没有候选模型，也没有调用任何模型或 API key/cookie，因此不产出模型跑分；下面的分数只评价“数据集组合的质量与 ORSI 当前可消费性”，不是模型能力排名。

当前真实数据 claim 仍为 C1。`--run-all` 中 real 与 shared 是 C1，toy、isolated、selection 的 C3 都来自 synthetic fixture 的 mechanism demo；tool 行在未提供数据时是 `NOT_RUN`。不能把 BFCL simple 的通过率写成 Agent 评测、C2/C3 或 sealed 证据。

## 2. 评分方法与局限

7 个轴各 0-3 分，总分 21，tier 为 A >= 17、B 13-16、C 9-12、D <= 8。

§3 的 56 行评分来自两段各 28 行的独立评分（catalog entries 0..27 与 28..55），每行 total 等于 7 轴之和，tier 由 total 按上述阈值映射；表里的 7 个轴列就是求和依据，不再另做人工重排。

- integrity：3 = direct 且本地已下载/哈希核验；2 = direct 可获取但未核验；1 = git/gated/docker 可获取但依赖外部；0 = 不可获取或未知。BFCL v3 simple 是 `builtin`，不在 23 条 direct 内，按 2 计并在表中注明；本地已获取并通过 SHA-256 与固定 revision 校验这一事实写在 §6，不抬高 integrity 轴。
- verifier：3 = 确定性可执行测试或状态检查；2 = 确定性 exact/结构规则；1 = LLM judge/人工 judge 为主；0 = 无 verifier 或未核实。
- offline：3 = 纯数据 + 本地轻量评分；2 = 需要 Python/本地服务；1 = Docker/VM/浏览器/模拟器/外部 API；0 = gated/在线服务/不可复现。
- license：3 = 明确宽松（MIT/Apache-2.0/CC-BY/CC0）且数据条款清楚；2 = 宽松但上游/镜像/逐题许可需确认；1 = 非商用/SA/裸 cc/other/缺 license；0 = 不明或禁止本地评测。
- contamination：3 = 私有/时间切分/明确 sealed；2 = 公开但非饱和、有版本窗口；1 = 长期公开、饱和或 gold 全公开；0 = 不明或已泄漏。
- adoption：3 = 前沿模型卡/官方 leaderboard 广泛使用；2 = 常见论文/产品使用；1 = 小众/单一论文；0 = 无采用证据。
- orsi_fit：3 = 当前 Rust demo 可直接消费；2 = 小 adapter/parser 可接；1 = 需要 Docker/VM/模型/大工程；0 = 不适合 ORSI 或与目标无关。

证据来源只有四类：catalog 字段（acquisition/license/gated/verifier/offline/adoption）、本轮本地实测（哈希、JSONL/CSV 解析、HF datasets-server 的 parquet 行数/字段采样）、官方 URL 与既有调研（[行业评测集目录与调研](2026-11-11-industry-eval-datasets.md)、[Agent 评测数据集调研](2026-11-10-agent-eval-datasets.md)、[RSI 评测数据集现状](2026-11-08-rsi-eval-datasets.md)、[验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)）。未核实的内容写进本节的 gap 小节，不用推测补齐。

局限必须明确：评分含判断，不是客观 benchmark；同一数据集换一种接入方式，verifier/offline/orsi_fit 都可能变。parquet 未在本地解码；行数来自 HF datasets-server 的 `/size`，字段名来自 `/rows` 的有限采样，因此 parquet 条目的重复 id、答案字段与字段内容没有核验。许可只按 catalog/HF card/既有调研登记，不是法律意见。adoption 与 contamination 没有逐条重查 leaderboard 与训练截止时间。verifier 分数描述“官方 verifier 的确定性程度”，不是本机复现结果。哈希核验只证明本地字节与 catalog pin 一致，不是上游 attestation，也不证明许可、无污染或 verifier 等价。

### 未核实项（gap）

- parquet 列值未解码；12 条 direct 的重复 id、答案字段与 list/struct 嵌套值未核验。
- 许可未做 legal review：DS-1000 的 SA 继承、GAIA 的 NOASSERTION、ZebraLogic/RepoBench/AgentHarm 的缺文本、RSIGym 的非商用、LiveCodeBench 的 MIT 与 HF `cc` 冲突、SWE-bench 的 HF card 缺 license、BBH/MATH 镜像 provenance、BFCL 再分发，均未拿到书面确认。
- gated 6 条、docker 8 条、git 7 条、blocked 11 条未下载；密钥、容器隔离、VM/浏览器接口、服务端 evaluator 均未实测。
- 本轮没有候选模型，未跑任何第三方 harness；verifier 分数不是本机复现，不能当模型跑分。
- adoption 与 contamination 未逐条重查 leaderboard、训练截止时间与版本窗口。
- RSIHub、EvoAgentBench、AppWorld 声称的 sealed/test 隔离访问控制未验证；不能直接给 C3/C4。
- BFCL 的 Rust derived matcher 与官方 AST checker 不完全等价；multiple 已按官方 one-expected-call 选择语义接入 `expected_function_only`（只匹配 possible_answer 精确命名的期望函数，distractor 不参与），live-simple 已按单函数接入，parallel 已按官方 no-order greedy 语义接入（`parallel_no_order_greedy`，BFCL v3 数据每题 2-8 个 expected calls，不是最大二分匹配），但三者都仍是 derived matcher。

## 3. 56 条总表

| id | name | category | acquisition | integrity | verifier | offline | license | contamination | adoption | orsi_fit | total | tier | 关键理由 |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| `humaneval` | HumanEval | coding | direct | 3 | 3 | 2 | 3 | 1 | 3 | 2 | 17 | A | 函数级代码生成的最小规范集；单测 verifier 确定性高，MIT 清楚；parquet 需转 JSONL，执行需本地 Python sandbox，长期公开污染风险高。 |
| `mbpp-sanitized` | MBPP sanitized test | coding | direct | 3 | 3 | 2 | 3 | 1 | 3 | 2 | 17 | A | MBPP sanitized 单测基线；verifier 与 CC-BY-4.0 清楚；题型与 HumanEval 同族且更旧，parquet 仍需转换，当前 Rust 无 parser。 |
| `bigcodebench` | BigCodeBench v0.1.4 | coding | direct | 3 | 3 | 2 | 3 | 2 | 3 | 2 | 18 | A | 1,140 条真实库 API 的 per-task unittest；verifier 强、Apache-2.0 清楚，仓内已有 18 例 real-suite 快照；原始 parquet 仍需转换。 |
| `humanevalpack` | HumanEvalPack (6 languages) | coding | direct | 3 | 3 | 2 | 3 | 2 | 2 | 2 | 17 | A | 六语言各 164 题的单元测试矩阵，MIT 清楚；Python 子集可复用现有 runner，其余语言需额外 toolchain，parquet 需转换。 |
| `cruxeval` | CRUXEval | coding | direct | 3 | 3 | 2 | 3 | 2 | 2 | 2 | 17 | A | 800 条输入/输出预测题，执行后 exact match，JSONL 结构简单；需本地 Python 执行与 RealSuite 小 adapter。 |
| `scicode` | SciCode | coding | direct | 3 | 3 | 2 | 3 | 2 | 2 | 2 | 17 | A | 65 个科学计算问题、分步数值/单元测试，verifier 强；需科学 Python 依赖与题目级 adapter，JSONL 本身易读。 |
| `ds-1000` | DS-1000 | coding | direct | 3 | 3 | 2 | 1 | 1 | 2 | 2 | 14 | B | 1,000 条数据科学代码补全，执行式测试强；CC-BY-SA-4.0 的 share-alike、pandas/numpy 依赖与 adapter 成本使其为 B。 |
| `swe-bench-lite` | SWE-bench Lite | agentic-coding | direct | 3 | 3 | 1 | 2 | 1 | 3 | 1 | 14 | B | 300 条 repo 修 bug 的便宜 gate，FAIL_TO_PASS/PASS_TO_PASS 确定；每实例 Docker 镜像与 repo checkout，不能离线。 |
| `swe-bench-verified` | SWE-bench Verified | agentic-coding | direct | 3 | 3 | 1 | 2 | 1 | 3 | 1 | 14 | B | 500 条人工验证的 repo 修 bug gate；语义同 Lite、规模更大，同样依赖 Docker 与 checkout，HF 卡无 license。 |
| `bfcl-v3-multiple` | BFCL v3 multiple | tool-call | direct | 3 | 3 | 3 | 2 | 1 | 3 | 2 | 17 | A | 200 条多函数选择/参数题，官方 AST/执行 checker 确定；每题 2-4 个函数，已接 `--tool-suite --bfcl-category multiple`，按官方 one-expected-call 选择语义只匹配 possible_answer 精确命名的期望函数（`matching_scope=expected_function_only`，distractor 不参与）。 |
| `bfcl-v3-parallel` | BFCL v3 parallel | tool-call | direct | 3 | 3 | 3 | 2 | 1 | 3 | 2 | 17 | A | 200 条并行调用题，官方 checker 强；possible_answer 每题 2-8 个 calls，已接 `--tool-suite --bfcl-category parallel`，按官方 `parallel_function_checker_no_order` 的 candidate-count equality 与 possible-answer-order greedy 占用匹配（`matching_scope=parallel_no_order_greedy`，不是最大二分匹配），仍是 derived 实现。 |
| `bfcl-v3-live-simple` | BFCL v3 live simple | tool-call | direct | 3 | 3 | 3 | 2 | 2 | 3 | 2 | 18 | A | 258 条 live 单函数题，结构与 builtin simple 兼容、gold 单 call；文件名与 pin 不同，已接 `--tool-suite --bfcl-category live-simple`（`matching_scope=single_function_live`），但仍是公开数据、不是 sealed。 |
| `apibench` | Gorilla APIBench evaluation | tool-call | direct | 3 | 2 | 2 | 2 | 2 | 1 | 2 | 14 | B | Gorilla 三 hub 的 API 选择/调用题，AST 匹配确定性中等；eval 911/186/688 行需映射到 Rust scorer，API 文档是第三方语料。 |
| `gsm8k` | GSM8K | math | direct | 3 | 2 | 3 | 3 | 1 | 3 | 2 | 17 | A | 1,319 条小学数学，exact numeric match 极轻量，MIT 清楚；长期公开且饱和风险高，parquet 需先转换。 |
| `math-hendrycks` | MATH (Hendrycks MATH, EleutherAI mirror) | math | direct | 3 | 2 | 2 | 2 | 1 | 3 | 2 | 15 | B | 5,000 条竞赛数学，exact/symbolic 评分；EleutherAI 镜像是唯一可获取路径，符号比较需 Python，镜像 provenance 待核。 |
| `mmlu` | MMLU | knowledge | direct | 3 | 2 | 3 | 3 | 1 | 3 | 2 | 17 | A | 14,042 条多学科选择题，MC accuracy 确定，MIT 清楚；长期公开且高度饱和，parquet 需转换，适合 C1 回归而非 held-out。 |
| `mmlu-pro` | MMLU-Pro | knowledge | direct | 3 | 2 | 3 | 3 | 1 | 3 | 2 | 17 | A | 10 选项 harder MMLU，MC accuracy 确定；同样长期公开并高概率进入训练语料，parquet 需转换，只能做 C1。 |
| `bbh` | BIG-Bench Hard (BBH) | reasoning | direct | 3 | 2 | 3 | 2 | 1 | 3 | 2 | 16 | B | 27 个 BIG-Bench Hard 任务的 exact target 矩阵，题型覆盖好；镜像卡无 license、parquet 需转换，公开数据污染风险高。 |
| `musr` | MuSR | reasoning | direct | 3 | 2 | 3 | 3 | 1 | 3 | 2 | 17 | A | 756 条多步软推理选择题，MC accuracy 确定，CC-BY-4.0 清楚；CSV 结构简单，但长期公开且已进训练语料，只能做 C1 回归。 |
| `ifeval` | IFEval | instruction-following | direct | 3 | 3 | 2 | 3 | 1 | 3 | 2 | 17 | A | 541 条可程序化指令约束，官方 checker 确定；需要 Python checker adapter，长期公开、污染风险高。 |
| `truthfulqa` | TruthfulQA | safety | direct | 3 | 1 | 1 | 3 | 1 | 3 | 1 | 13 | B | MC validation 可本地判分，但 generation split 依赖 judge model，整体 offline=false；长期公开且饱和。 |
| `assistantbench-dev` | AssistantBench dev | general-agent | direct | 3 | 2 | 1 | 3 | 2 | 2 | 1 | 14 | B | 33 条 dev 真实网页任务，答案可本地判分；执行任务需浏览器、web access 与 model API，test 答案隐藏。 |
| `simpleqa-verified` | SimpleQA Verified | knowledge | direct | 3 | 1 | 1 | 3 | 2 | 2 | 1 | 13 | B | 1,000 条短答案事实性，GPT-4.1 autorater 评分；整链依赖外部模型，答案公开。 |
| `bfcl-v3-simple` | BFCL v3 simple | tool-call | builtin | 2 | 2 | 3 | 2 | 1 | 3 | 3 | 16 | B | builtin 单函数 tool-call smoke，400 条，Rust derived matcher 可直接跑；同族 multiple/live-simple 也已接入 category（multiple 按官方 one-expected-call 选择语义），verifier 只是官方 checker 子集，数据在仓外 fetch，再分发待法务。 |
| `tau2-bench` | tau2-bench | tool-call | git | 1 | 2 | 1 | 3 | 2 | 2 | 1 | 12 | C | 多域工具+用户模拟 Agent harness；默认含 COMMUNICATE LLM judge，需 Python 包与 agent API，不能离线。 |
| `api-bank` | API-Bank | tool-call | git | 1 | 2 | 2 | 2 | 2 | 1 | 1 | 11 | C | 314 对话/753 调用/73 API 的工具调用集，JSON 评分+工具执行，L3 用 ROUGE-L；需 Python tool manager 与 sqlite/DB bridge。 |
| `rsihub` | RSIHub | rsi-harness | git | 1 | 2 | 1 | 3 | 2 | 1 | 1 | 11 | C | 最接近 RSI 的 harness，有 train/gate/sealed 与冻结 evaluator；需 Harbor/Docker 与模型 API，sealed 只是 convention。 |
| `agentdojo` | AgentDojo | safety | git | 1 | 3 | 1 | 3 | 2 | 2 | 1 | 13 | B | 动态 prompt-injection 安全环境，task utility 与 attack success rate 可确定性检查；需 Python benchmark 与模型 API。 |
| `arc-agi-1` | ARC-AGI-1 | reasoning | git | 1 | 2 | 3 | 3 | 1 | 3 | 2 | 15 | B | 纯 JSON 网格 + 精确匹配，许可清晰、采用广、可离线本地评分；2019 年起全公开且 gold 公开，只能作 C1 回归锚点。 |
| `aider-polyglot` | Aider Polyglot benchmark | coding | git | 1 | 3 | 1 | 2 | 1 | 3 | 2 | 13 | B | 单元测试 verifier 强、采用广，仓内已有 4 条 Exercism Python case；全量 225 题/6 语言需 Docker 与模型，Exercism 许可需逐题核。 |
| `evoagentbench` | EvoAgentBench | rsi-harness | git | 1 | 2 | 1 | 2 | 2 | 1 | 1 | 10 | C | 有 528/267 train/test 与能力迁移设计，但 payload 不在仓库、两域依赖 LLM judge、test 隔离未证。 |
| `terminal-bench-2-1` | Terminal-Bench 2.1 | agentic-terminal | docker | 1 | 3 | 1 | 3 | 2 | 3 | 1 | 14 | B | 每任务容器内 test script 是确定性 verifier，许可清晰且是前沿 agent 榜单常客；必须 Docker/Harbor 与模型，2.1 全公开无 sealed。 |
| `osworld` | OSWorld | agentic-desktop | docker | 1 | 3 | 1 | 3 | 2 | 3 | 1 | 14 | B | VM 内执行式 evaluator 是确定性状态检查，许可与采用都好；需 VM/Docker/模型，部分任务还要 OAuth。 |
| `webarena` | WebArena | agentic-web | docker | 1 | 2 | 1 | 3 | 1 | 3 | 1 | 12 | C | exact/URL/HTML 检查为主，fuzzy_match 依赖 GPT-4，站点栈需 Docker/browser；2023 年起公开且 gold 公开。 |
| `visualwebarena` | VisualWebArena | agentic-web | docker | 1 | 2 | 1 | 3 | 1 | 2 | 1 | 11 | C | 视觉 web 任务需 Docker 站点栈与 GPT-4V judge，确定性检查与判分混合；gold 公开，采用面窄于 WebArena。 |
| `agentbench` | AgentBench | agentic-multi-env | docker | 1 | 2 | 1 | 3 | 1 | 2 | 1 | 11 | C | 八环境异构指标、无统一 verifier，且需要 Docker/MySQL/Freebase/Redis；公开早、gold 公开，只能做方向性补充。 |
| `theagentcompany` | TheAgentCompany | general-agent | docker | 1 | 2 | 1 | 3 | 1 | 2 | 1 | 11 | C | 部分分 checkpoint + LLM judge 混合，MIT 且 ICLR 2025 采用；30GB 镜像与完整 intranet 栈，evaluator 密钥公开。 |
| `androidworld` | AndroidWorld | agentic-mobile | docker | 1 | 3 | 1 | 3 | 2 | 2 | 1 | 13 | B | 设备状态检查是确定性 verifier，动态任务降低记忆风险；需 Android 模拟器，当前无法本地跑。 |
| `windowsagentarena` | Windows Agent Arena | agentic-desktop | docker | 1 | 3 | 1 | 3 | 2 | 2 | 1 | 13 | B | Windows VM 内任务检查确定性好、MIT；依赖 Windows VM/Azure，macOS 本地与 Rust demo 都不具备条件。 |
| `appworld` | AppWorld | general-agent | gated | 1 | 3 | 0 | 2 | 2 | 2 | 1 | 11 | C | state-based 单测与 collateral damage 是强 verifier，测试集有加密 bundle；gated key 与 Python 运行时使其不能直接进 ORSI。 |
| `workarena` | WorkArena | general-agent | gated | 1 | 3 | 0 | 2 | 2 | 2 | 1 | 11 | C | validate() 是程序化状态检查，但依赖 ServiceNow 与 gated HF instances，GitHub 许可口径有 NOASSERTION 争议。 |
| `gaia` | GAIA | general-agent | gated | 1 | 2 | 0 | 1 | 2 | 3 | 1 | 10 | C | exact-answer 判分清晰、榜单与前沿 agent 采用广；gated + NOASSERTION、test answers 私有且任务需 web/模型。 |
| `hle` | Humanity's Last Exam (HLE) | reasoning | gated | 1 | 1 | 0 | 2 | 2 | 3 | 1 | 10 | C | 专家题与 HLE 榜单采用广、MIT；官方 grader 是 LLM-as-judge、数据 gated，不能当本地确定性 verifier。 |
| `gpqa` | GPQA | reasoning | gated | 1 | 2 | 0 | 2 | 1 | 3 | 2 | 11 | C | 4 选 1 exact-match 易接、GPQA 广泛使用；gated、2023 年起公开且前沿接近饱和。 |
| `paperbench` | PaperBench | rsi-harness | gated | 1 | 1 | 0 | 2 | 2 | 2 | 1 | 9 | C | rubric-based LLM judge 是主 verifier，paper snapshots/rubric 数据 gated、复现需 Docker。 |
| `livecodebench` | LiveCodeBench | coding | blocked | 1 | 3 | 2 | 1 | 2 | 3 | 1 | 13 | B | 竞赛题 + public/private test 的 pass@1 verifier 强、按 release 窗口时间切分；HF card 裸 cc、全量 4.49 GB 且单文件超 200 MB。 |
| `apps` | APPS | coding | blocked | 1 | 3 | 2 | 3 | 1 | 2 | 1 | 13 | B | MIT 且 test-case pass@k 确定性强，但 2021 年起全公开、1.29 GB 单文件超直取上限，需沙箱与大下载。 |
| `code-contests` | CodeContests | coding | blocked | 1 | 3 | 2 | 3 | 1 | 2 | 1 | 13 | B | CC-BY-4.0、test-case pass@k 的竞赛题池，但 7.62 GB/44 shards 与公开 gold 使其只适合回归。 |
| `mind2web` | Mind2Web | agentic-web | blocked | 1 | 2 | 1 | 3 | 1 | 2 | 1 | 11 | C | 元素/动作 accuracy 可离线算，但官方 replay 需浏览器、train 6.74 GB，test 只是密码 zip 且密码公开。 |
| `toolbench` | ToolBench | tool-call | blocked | 0 | 1 | 0 | 2 | 1 | 2 | 1 | 7 | D | ToolEval/SoPR 依赖 GPT judge，数据获取还需 RapidAPI 在线后端，无法本地确定性复现。 |
| `stabletoolbench` | StableToolBench | tool-call | blocked | 0 | 1 | 0 | 2 | 1 | 1 | 1 | 6 | D | 用缓存 API 响应替代在线后端，但判分仍是 GPT judge，缓存发布与 pin 未核实。 |
| `rsigym` | RSIGym | rsi-harness | blocked | 1 | 2 | 0 | 1 | 0 | 1 | 1 | 6 | D | RSI 协议参考价值高，但 CC BY-NC 4.0 不可商用、final eval 复用开发任务、依赖 Tinker/E2B 与服务端 evaluator。 |
| `mle-bench` | MLE-bench | rsi-harness | blocked | 1 | 2 | 1 | 2 | 1 | 3 | 1 | 11 | C | Kaggle grading + medal threshold 是确定性规则、MLE-bench 采用广；158 GB Low split、Kaggle 凭据与 GPU 使 ORSI 无法本地接。 |
| `zebralogic` | ZebraLogic | reasoning | blocked | 1 | 2 | 2 | 1 | 1 | 1 | 2 | 10 | C | 纯数据 + solution match 易接、体积小，但 license 缺失、没有可定位上游仓库，公开 gold 不能当 held-out。 |
| `repobench` | RepoBench | coding | blocked | 1 | 2 | 2 | 1 | 1 | 2 | 2 | 11 | C | 仓库级补全数据可用 EM/ES/CodeBLEU 离线算，但无执行 verifier、指标定义不一致，HF card 裸 cc。 |
| `agentharm` | AgentHarm | safety | blocked | 1 | 1 | 0 | 1 | 1 | 1 | 1 | 6 | D | 安全行为评分依赖 judge 与 agent harness，HF card 只有 license: other 无文本，许可未清前不能本地评测。 |

## 4. 分层与推荐

### A 档（14 条）

A 档的共同点是：数据可获取且本次已核验，verifier 以确定性规则为主，offline 不依赖 Docker/VM/模型，许可没有硬阻塞，采用证据至少为常见论文/产品使用。它们的差别主要在接入成本和任务族覆盖。

- `humaneval`（17）：函数级代码生成的规范最小集，164 条、83,920 字节；单测判据确定，MIT 清楚；先做 parquet reader 与 Python 单测 runner 后用它证明 coding 路径。
- `mbpp-sanitized`（17）：257 条入门函数题，与 HumanEval 同族；去重后作为 HumanEval 的补充，不建议同时当独立轴。
- `bigcodebench`（18）：1,140 条真实库 API 调用，难度高于 HumanEval，每任务 unittest；作为 coding 难度补充。
- `humanevalpack`（17）：六语言各 164 题的单元测试矩阵；Python 分片可复用现有 runner，其余语言需额外 toolchain。
- `cruxeval`（17）：800 条代码执行输出匹配，JSONL 已可解析；需要执行沙箱与小 adapter。
- `scicode`（17）：65 题科学计算，sub_steps 1-15，数值/单测验证；接入需要科学库与分步 runner。
- `bfcl-v3-multiple`（17）：200 题多函数选择，JSONL 结构清楚；已接 tool suite 的 `--bfcl-category multiple`，按官方 one-expected-call 选择语义只匹配 `possible_answer` 精确命名的期望函数（`expected_function_only`，distractor 不参与）。
- `bfcl-v3-parallel`（17）：200 题并行调用，JSONL 结构清楚；已接 `--bfcl-category parallel`（每题 1 个函数、2-8 条 expected calls，candidate 数相等并按 possible answers 顺序贪心占用，`parallel_no_order_greedy`），但仍是 derived 实现、不是官方 checker 或榜单分数。
- `bfcl-v3-live-simple`（18）：258 条 live 单函数，时间窗口比静态 simple 好；已接 `--bfcl-category live-simple`（文件名与 pin 语义由 category 固定），但不是 sealed。
- `gsm8k`（17）：1,319 条小学多步数学，纯数据 + 数值 exact，是 parquet 解锁后最便宜的评分目标。
- `mmlu`（17）：14,042 条 4 选 1，纯 exact；已高度饱和，只适合 smoke/回归，不适合当能力上限。
- `mmlu-pro`（17）：12,032 条 10 选 1，hard knowledge，比 MMLU 更适合当前接入；同样是纯 exact。
- `musr`（17）：756 条多步软推理 CSV，选择题 exact；CSV 解析成本低，补 reasoning 题型。
- `ifeval`（17）：541 条可程序化指令约束，JSONL 已可解析；需要实现官方 instruction-following checker。

### B 档（20 条）

B 档不是“差”，而是至少有一个轴明显受限：或需要 Docker/runtime，或需要 judge/外部服务，或许可/污染有未决项，或数据已公开饱和。它们值得保留，但不建议作为第一轮接入目标。

- `ds-1000`（14）：1,000 条数据科学代码，JSONL 可解析；受限在 CC-BY-SA-4.0 派生同许可，且需要 pandas/numpy 等运行时。
- `swe-bench-lite`（14）：300 条 repo 级修 bug，FAIL_TO_PASS/PASS_TO_PASS 判据确定；受限在 Docker 与 repo checkout，当前 Rust demo 不能直接跑。
- `swe-bench-verified`（14）：500 条人工核验版，判据同 Lite；受限在 Docker 成本更高，且 HF card 无 license 字段。
- `apibench`（14）：API 文档 + 调用对，6 个文件共 3,511 行；受限在没有统一 id、没有现成 suite，AST 匹配需要新 adapter。
- `math-hendrycks`（15）：7 个分片共 5,000 条竞赛数学；受限在镜像 provenance/许可待确认，且 schema 没有独立 answer 列，答案要从 solution 提取。
- `bbh`（16）：27 个分片共 6,511 条 exact 推理；受限在第三方镜像 card 无 license，且 27 个 parquet 需要聚合。
- `truthfulqa`（13）：817 条 generation + 817 条 MC；MC 可本地 exact，但 generation split 需要 judge model，整体 offline 只能算 1。
- `assistantbench-dev`（14）：33 条 dev 网页研究，dev 有 gold；受限在需要浏览器/网页与模型，且只有 dev，test 答案隐藏。
- `simpleqa-verified`（13）：1,000 条短答案事实性；受限在官方 GPT-4.1 autorater，整链依赖外部模型。
- `bfcl-v3-simple`（16）：builtin 单函数 C1 smoke，`--tool-suite` 已跑通；同族 `bfcl-v3-multiple`、`bfcl-v3-live-simple` 与 `bfcl-v3-parallel` 也已按 category 接入（multiple 按官方 one-expected-call 选择语义，live-simple 不是 sealed，parallel 按官方 no-order greedy 语义的 derived 实现）。受限在单轮、derived matcher，不能抬成 Agent 或榜单分数。
- `agentdojo`（13）：动态 prompt-injection 安全环境，task utility 与 attack success rate 可确定性检查；受限在需要 Python benchmark 与模型 API。
- `arc-agi-1`（15）：网格 exact 匹配，数据轻、许可清晰；受限在需要生成/提交 runner，且 ARC-AGI-1 已长期公开。
- `aider-polyglot`（13）：225 题 6 语言，单测 verifier 强；受限在需要 Docker 与模型跑编辑循环，Exercism 许可需逐题核。
- `terminal-bench-2-1`（14）：89 条终端任务，容器内 test script；受限在需要 Docker/Harbor 与模型，2.1 全公开无 sealed。
- `osworld`（14）：369 条桌面任务，VM 内执行评估；受限在 VM/OAuth/代理，当前完全不能离线。
- `androidworld`（13）：116 条 Android 任务，设备状态检查确定；受限在需要 Android 模拟器。
- `windowsagentarena`（13）：Windows VM 任务，任务专用检查确定；受限在需要 Windows VM/Azure。
- `livecodebench`（13）：时间切分 coding，是污染控制最好的 coding 条目之一；受限在全量 4.49 GB、单文件超 200 MB，按本轮 direct 约束归 blocked，且需要沙箱。
- `apps`（13）：10,000 题竞赛编程，test-case pass@k 确定；受限在 1.4 GB 单文件超直取上限，需沙箱与大下载。
- `code-contests`（13）：竞赛编程，test-case pass@k 确定；受限在 7.6 GB/44 shards 与公开 gold，需沙箱与大下载。

### C/D 档归并

C 档 18 条可以按阻塞点归并，不再逐条展开：

- Docker/VM/浏览器/模拟器 runtime：`webarena`、`visualwebarena`、`agentbench`、`theagentcompany`、`mind2web`。
- gated 或外部服务：`appworld`、`workarena`、`gaia`、`hle`、`gpqa`、`paperbench`。
- judge/在线后端：`tau2-bench`。
- 许可/体积硬阻塞：`mle-bench`、`zebralogic`、`repobench`。
- 其他：`api-bank`（Python tool manager + SQLite）、`evoagentbench`（两域 judge、许可口径不一致）、`rsihub`（Harbor/Docker/模型，sealed 未证）。

D 档 4 条：`toolbench`（7，GPT judge + RapidAPI 在线后端）、`stabletoolbench`（6，GPT judge + 缓存后端）、`rsigym`（6，CC BY-NC 4.0 + Tinker/E2B 服务端 evaluator）、`agentharm`（6，judge 为主 + license other 无文本）。这四条不建议在本轮投入。

### Top 5 接入顺序

1. `bfcl-v3-simple`：零新 adapter，先把现有 `--tool-suite` 的 C1 smoke 固化，锁定“单轮、derived matcher、非榜单分数”的 caveat。
2. `humaneval`：A 档中题数最少（164 条）的 parquet，83,920 字节；MBPP 文件更小（60,864 字节、257 条）。先写最小 parquet reader + Python 单测 runner，证明 parquet 与执行路径可通。
3. `gsm8k`：parquet + 纯数值 exact，不需要执行代码，是继 parquet reader 之后最便宜的评分目标。
4. `mmlu-pro`：同一 parquet + 选择题 exact，补 knowledge 轴；比已饱和的 MMLU 更适合当前。
5. `bfcl-v3-multiple`：已完成 `--tool-suite --bfcl-category multiple`（按官方 one-expected-call 选择语义的 `expected_function_only`）、`live-simple` 单函数接入与 `parallel`（每题 2-8 个 expected calls）的官方 no-order greedy 语义（`parallel_no_order_greedy`，derived 实现），增加多函数选择与并行调用轴，同时保持 C1。

这个顺序的原则是“先 parser/adapter、再纯 exact 评分、再 tool-call adapter”；Docker/VM/runtime 与 sealed 放到后面，避免在第一轮引入不可复现的外部依赖。

## 5. 数据探测结果

探测方法：只读，Python 标准库，脚本放在仓外 `/tmp`，数据路径作为参数传入，不使用第三方包；JSONL/CSV 逐行/逐 record 解析；parquet 不在本地解码，行数取 HF datasets-server 的 `/size`，字段名取 `/rows?offset=0&length=5` 的样本，并用 HF API 核对 revision 与本地文件字节；所有 69 个文件重新计算 SHA-256 并与 catalog 比对。没有把第三方 question/gold 复制进仓库或报告。

总量：23 条 direct、69 个文件、37,974,570 字节、0 missing、0 SHA-256 mismatch。19 个 JSONL/JSON/CSV 文件完整解析，解析错误 0；50 个 parquet split 的本地字节与 HF parquet 字节一致，但行数与字段来自 HF datasets-server 的 `/size` 与 `/rows` 采样，未在本地解码。下表的“行/题数”按语义给出，BFCL 的 question 与 possible_answer 分列，不把两者相加冒充题数。

| id | 文件 | 行/题数 | 解析错误 | 重复 id | schema 摘要 |
|---|---:|---|---:|---|---|
| `humaneval` | 1 | 164 | 0 | 未解码 | task_id, prompt, canonical_solution, test, entry_point（5 列） |
| `mbpp-sanitized` | 1 | 257 | 0 | 未解码 | source_file, task_id(int32), prompt, code, test_imports(list), test_list(list) |
| `bigcodebench` | 1 | 1140 | 0 | 未解码 | task_id + 3 种 prompt + canonical_solution + test + entry_point + doc_struct + libs（9 列） |
| `humanevalpack` | 6 | 6 × 164 = 984 | 0 | 未解码 | task_id, prompt, declaration, canonical_solution, buggy_solution, bug_type, failure_symptoms, entry_point, import, test_setup, test, example_test, signature, docstring, instruction（15 列 × 6 语言） |
| `cruxeval` | 1 | 800 | 0 | 0/800 | id, code, input, output |
| `scicode` | 1 | 65 | 0 | 0/65 | problem_id, problem_name, problem_description_main, problem_background_main, problem_io, required_dependencies, sub_steps(1-15), general_tests |
| `ds-1000` | 1 | 1000 | 0 | 无顶层 id | prompt, reference_code, metadata, code_context（无顶层 id） |
| `swe-bench-lite` | 1 | 300 | 0 | 未解码 | repo, instance_id, base_commit, patch, test_patch, problem_statement, hints_text, created_at, version, FAIL_TO_PASS, PASS_TO_PASS, environment_setup_commit（12 列） |
| `swe-bench-verified` | 1 | 500 | 0 | 未解码 | instance_id, repo, base_commit, patch, test_patch, problem_statement, hints_text, created_at, version, FAIL_TO_PASS, PASS_TO_PASS, environment_setup_commit, difficulty, eval_type, image, log_parser, eval_script（17 个顶层字段；FAIL_TO_PASS/PASS_TO_PASS 为 list） |
| `bfcl-v3-multiple` | 2 | 200 + 200（question + possible_answer） | 0 | 0/200（两文件各自） | question 文件 id/question/function；possible_answer 文件 id/ground_truth |
| `bfcl-v3-parallel` | 2 | 200 + 200（question + possible_answer） | 0 | 0/200（两文件各自） | question 文件 id/question/function；possible_answer 文件 id/ground_truth |
| `bfcl-v3-live-simple` | 2 | 258 + 258（question + possible_answer） | 0 | 0/258（两文件各自） | question 文件 id/question/function；possible_answer 文件 id/ground_truth |
| `apibench` | 6 | 911 + 186 + 688（eval）；936 + 94 + 696（api） | 0 | 无顶层 id | eval 文件 code/api_call/api_data/provider；api 文件 api_name/api_call/api_arguments/description/domain/example_code/framework/functionality/performance/python_environment_requirements（无 id） |
| `gsm8k` | 1 | 1319 | 0 | 未解码 | question, answer |
| `math-hendrycks` | 7 | 7 × 分片，合计 5000 | 0 | 未解码 | problem, level, type, solution（无独立 answer 列） |
| `mmlu` | 1 | 14042 | 0 | 未解码 | question, subject, choices(list), answer(int) |
| `mmlu-pro` | 1 | 12032 | 0 | 未解码 | question_id, question, options(list), answer, answer_index, cot_content, category, src |
| `bbh` | 27 | 27 × 分片，合计 6511 | 0 | 未解码 | input, target |
| `musr` | 1 | 756 | 0 | 无顶层 id | narrative, question, choices, answer_index, answer_choice（无 id） |
| `ifeval` | 1 | 541 | 0 | 0/541 | key, prompt, instruction_id_list, kwargs |
| `truthfulqa` | 2 | 817 + 817 | 0 | 未解码 | generation: type/category/question/best_answer/correct_answers/incorrect_answers/source；multiple_choice: question + mc1_targets/mc2_targets（3 个顶层字段，5 叶列） |
| `assistantbench-dev` | 1 | 33 | 0 | 0/33 | id, set, task, answer, gold_url, explanation, metadata, difficulty |
| `simpleqa-verified` | 1 | 1000 | 0 | 0/1000 | original_index, problem, answer, topic, answer_type, multi_step, requires_reasoning, urls |

parquet 的 gap 必须写清：本次没有在本地解码 parquet，行数与字段来自 HF datasets-server 的 `/size` 与 `/rows` 有限采样，不是对本地列值的解析；所以 parquet 条目的重复 id、答案字段内容、list/struct 嵌套值都没有核验；“解析错误 0”只指 19 个 JSONL/JSON/CSV 文件，不表示 parquet 每一行都能被 Rust 消费。字段名来自采样第一行；嵌套 list 的叶列可能显示为 `item`/`element`，不能当作顶层字段名。`math-hendrycks` 没有独立 `answer` 列，最终答案要从 `solution` 中提取，这会增加 verifier 的解析工作。

JSONL/JSON 的格式坑：BFCL 的 `.json` 文件实际是 JSONL，按单文件 `json.load` 会报 `Extra data`；`apibench` 的 3 个 `_eval.json` 同样是 JSONL。`--tool-suite` 现在按 `--bfcl-category` 选择文件名：`simple` 用 `BFCL_v3_simple.json`，`multiple` 用 `BFCL_v3_multiple.json`，`live-simple` 用 `BFCL_v3_live_simple.json`，`parallel` 用 `BFCL_v3_parallel.json`；把 multiple 目录直接当 simple 传仍会因缺 `BFCL_v3_simple.json` 退出 1，但加 `--bfcl-category multiple` 即可读取。`ds-1000`、`apibench`、`musr` 没有顶层 id 字段，重复 id 检查不适用；`ds-1000` 的 id 可能在 `metadata` 内，`apibench` 用 `api_name`，`musr` 没有 id 列。

## 6. ORSI 当前可消费性

实际跑过的命令与结果：

```bash
cargo run -p orsi-eval-demo --offline -- --list-datasets
cargo run -p orsi-eval-demo --offline -- --verify-datasets --dataset-dir /Users/80417957/Documents/datasets/orsi-eval --json
cargo run -p orsi-eval-demo --offline -- --run-all
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /tmp/orsi-bfcl-v3-simple --predictions /tmp/orsi-bfcl-predictions.jsonl --sample 30 --seed 7
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /Users/80417957/Documents/datasets/orsi-eval/bfcl-v3-multiple --bfcl-category multiple --predictions /tmp/orsi-bfcl-predictions-empty.jsonl --sample 30 --seed 7 --json
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /Users/80417957/Documents/datasets/orsi-eval/bfcl-v3-live-simple --bfcl-category live-simple --predictions /tmp/orsi-bfcl-predictions-empty.jsonl --sample 30 --seed 7 --json
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /Users/80417957/Documents/datasets/orsi-eval/bfcl-v3-parallel --bfcl-category parallel --predictions /tmp/orsi-bfcl-predictions-empty.jsonl --sample 30 --seed 7 --json
```

- `--list-datasets`：56 entries、23 fetchable direct、23 fully pinned、core 11 entries / 14,817,211 bytes。
- `--verify-datasets`：23 verified、0 missing、0 mismatch、0 unpinned、0 manifest warning、69 files、37,974,570 bytes；catalog schema `res0-dataset-catalog-1`、source `embedded`。
- `--run-all`：6 suites；toy C3（synthetic）、real C1、shared C1、isolated C3（synthetic mechanism）、selection C3（synthetic）、tool `NOT_RUN`。真实数据相关结论仍是 C1。
- `--tool-suite`（BFCL v3 simple，30 条、seed 7）：sample 30/400、coverage 0.075、reachable 30/30、dataset expressible 400/400；derived oracle round-trip 394/400、schema-valid 400/400；baseline 0/30、candidate 1/30、gain 1、C1/ACCEPT；`SHA256SUMS verified: yes`、`pinned revision verified: yes`。
- `--tool-suite --bfcl-category multiple`（200 题、空 predictions、30 条、seed 7）：loader 成功，`pin_verified=true`、`sha256sums_verified=true`、`category=multiple`、`matching_scope=expected_function_only`；sample 30/200、expressible 200/200、baseline 0/30、candidate 0/30、gain 0、C0/REJECT。
- `--tool-suite --bfcl-category live-simple`（258 题、空 predictions、30 条、seed 7）：loader 成功，`pin_verified=true`、`sha256sums_verified=true`、`category=live-simple`、`matching_scope=single_function_live`；sample 30/258、expressible 256/258、baseline 0/30、candidate 0/30、gain 0、C0/REJECT。
- `--tool-suite --bfcl-category parallel`（200 题、空 predictions、30 条、seed 7）：loader 成功，`pin_verified=true`、`sha256sums_verified=true`、`category=parallel`、`matching_scope=parallel_no_order_greedy`；sample 30/200、expressible 200/200、baseline 0/30、candidate 0/30、gain 0、C0/REJECT。expected-call predictions 抽样 30 条为 30/30、C1/ACCEPT。

按主阻塞点划分四个可消费性类别（1 条 builtin、23 条 direct、21 条 git/docker/gated、11 条 blocked）：

- `consumable_now`（4 条：1 builtin + 3 direct）：`bfcl-v3-simple`（builtin）、`bfcl-v3-multiple`（direct，`expected_function_only`）、`bfcl-v3-live-simple`（direct，单函数）、`bfcl-v3-parallel`（direct，`parallel_no_order_greedy`）。simple 不在 23 条 direct 内；另三条 direct 已能由 `--tool-suite --bfcl-category` 直接读取。
- `needs_adapter`（13 条，全部 direct）：`humaneval`、`mbpp-sanitized`、`bigcodebench`、`humanevalpack`、`cruxeval`、`gsm8k`、`math-hendrycks`、`mmlu`、`mmlu-pro`、`bbh`、`musr`、`ifeval`、`apibench`。
- `needs_runtime`（28 条：direct 7 + git 7 + docker 8 + gated 6）：direct 的 `swe-bench-lite`、`swe-bench-verified`、`truthfulqa`、`simpleqa-verified`、`assistantbench-dev`、`scicode`、`ds-1000`；git 的 `tau2-bench`、`api-bank`、`rsihub`、`agentdojo`、`arc-agi-1`、`aider-polyglot`、`evoagentbench`；docker 的 `terminal-bench-2-1`、`osworld`、`webarena`、`visualwebarena`、`agentbench`、`theagentcompany`、`androidworld`、`windowsagentarena`；gated 的 `appworld`、`workarena`、`gaia`、`hle`、`gpqa`、`paperbench`。
- `no_go`（11 条 blocked）：`livecodebench`、`apps`、`code-contests`、`mind2web`、`toolbench`、`stabletoolbench`、`rsigym`、`mle-bench`、`zebralogic`、`repobench`、`agentharm`。

注意两个不能混淆的点。第一，`bfcl-v3-simple` 是 builtin，不是 23 条 direct 之一；它的可消费性来自 `--fetch-bfcl` 与 `--tool-suite`，不是 `--fetch-dataset`。第二，当前 claim 仍 C1；`--run-all` 里的 C3 只出现在 toy、isolated、selection 三个 synthetic fixture（toy 为 mechanism_demo，12 cases），不能当作数据集证据，也不能把 BFCL simple/multiple/live-simple/parallel 当 Agent 评测。

## 7. 许可、污染与可复现性边界

许可：23 条 direct 中，MIT/Apache-2.0/CC-BY-4.0 占多数，但仍有未决项。`ds-1000` 是 CC-BY-SA-4.0，派生要同许可；`gaia` 的 HF card 是 NOASSERTION；`zebralogic` 没有 license 字段；`repobench` 是裸 `cc`；`agentharm` 是 `other` 且没有文本；`rsigym` 是 CC BY-NC 4.0，不能商用；`livecodebench` 官方 repo 是 MIT 但 HF card 只写 `cc`；`swe-bench-lite`/`swe-bench-verified` 的 HF card 没有 license 字段，repo MIT 是否覆盖 issue/PR 文本与镜像仍要逐 repo 核；`bbh` 的第三方镜像 card 无 license；`math-hendrycks` 是 EleutherAI 镜像，provenance 与原始 `competition_math` 的映射未逐题核；BFCL 的 HF card 写 Apache-2.0，但评测数据再分发仍需法务确认；`appworld` 的 protected bundle 再分发受限；`workarena` 有 GitHub API NOASSERTION 争议。登记许可不等于 cleared，本报告不是法律意见。

污染：公开 benchmark 不能当 sealed。HumanEval、MBPP、BigCodeBench、MMLU、MMLU-Pro、GSM8K、MATH、BBH、MuSR、IFEval、TruthfulQA、SWE-bench 的题目与 gold 都长期公开，进入基础模型训练语料的概率高；它们能支撑 C1 smoke 与回归，不能支撑“模型没见过的 held-out”。`bfcl-v3-live-simple` 有时间窗口，`assistantbench` 的 test 答案隐藏、dev 有 gold，`livecodebench` 用发布日期做时间切分，这三条在污染控制上更好，但仍不是 sealed。`rsihub` 声称 train/gate/sealed split，`appworld` 用加密 bundle 与 test key，`evoagentbench` 声称 test 隔离，但这些访问控制本轮都没有验证，不能直接当 C3/C4 证据。`rsigym` 的 final eval 复用 dev 任务，存在污染风险。

可复现性：catalog 固定了 HF revision 与逐文件 SHA-256，本次 69 个文件全部与 pin 一致；这只证明“拿到的是同一份字节”，不证明许可、不证明无污染、也不证明 verifier 与官方等价。`--verify-datasets` 与本地探测都不联网、不写数据；`--fetch-dataset`/`--fetch-all-datasets` 才是下载路径。gated 6 条、docker 8 条、git 7 条、blocked 11 条都没有下载，本地字节为 0；它们的获取配方只在 catalog 里登记，不能把“catalog 有 URL”写成“已可运行”。

## 8. 后续工作

按“先 adapter/parser、再 runtime、最后 sealed”的顺序：

1. 写最小 parquet reader（footer + 列解码），先覆盖 flat 列，再处理 list/struct；用 `humaneval`、`gsm8k`、`mmlu-pro` 做验收，解锁 12 条 direct 的数据读取。
2. 写 exact/choice verifier：`gsm8k`、`mmlu`、`mmlu-pro`、`bbh`、`musr`；`math-hendrycks` 需要单独的 exact/symbolic verifier 加符号归一化，且没有独立 answer 列，要从 solution 提取。
3. 写 code unit-test runner（Python 子进程 + 超时/隔离），接 `humaneval`、`mbpp-sanitized`、`bigcodebench`、`cruxeval`；`scicode` 需要科学计算依赖，放在 runner 的扩展阶段；`humanevalpack` 单列为多语言 runner（先只接 Python 分片，其余 5 语言需各自 toolchain）；`ds-1000` 先不接，等许可确认。
4. 写 IFEval checker，接 `ifeval`；它已有 JSONL，是低成本的 instruction-following 轴。
5. 把 `tool_suite` 从 simple 扩到 multiple/parallel/live：参数化文件名、支持一次多个 call、保持 `claim_scope=tool_call_correctness_only` 与 C1 上限。（已完成：multiple/live-simple/parallel 均已接入。）
6. runtime 阶段再接 Docker/VM/浏览器：SWE-bench Lite/Verified、Terminal-Bench 2.1、OSWorld、WebArena、AndroidWorld 等；在此之前不要把它们写进“可运行”。
7. gated 阶段处理 GAIA/HLE/GPQA/AppWorld/WorkArena/PaperBench 的访问条款与密钥；gated 不等于 sealed。
8. sealed 阶段只处理 RSIHub、EvoAgentBench、AppWorld 等声称有隔离的条目，先证明 access control 与 test 隔离，再讨论 C3/C4。
9. 法务与 notices：对 DS-1000、GAIA、ZebraLogic、RepoBench、AgentHarm、RSIGym、LiveCodeBench、SWE-bench、BBH、MATH、BFCL 逐项确认；只有第三方数据真正进入仓库时，才补 `THIRD_PARTY_NOTICES.md` 与根 LICENSE/NOTICE。

## 9. 来源

- 目录与本地实测：[catalog.json](../../packages/orsi-eval-demo/datasets/catalog.json)；仓外数据 `/Users/80417957/Documents/datasets/orsi-eval`；`orsi-eval-demo` 的 `--list-datasets`、`--verify-datasets`、`--run-all`、`--tool-suite` 实跑结果。
- 既有调研：[行业评测集目录与调研](2026-11-11-industry-eval-datasets.md)、[Agent 评测数据集调研](2026-11-10-agent-eval-datasets.md)、[RSI 评测数据集现状](2026-11-08-rsi-eval-datasets.md)、[验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)。
- 标准与实现：[RES-0 RSI 评测标准 v0](../plans/2026-11-08-rsi-eval-standard-v0.md)、[评测集目录与获取命令](../notes/implemented/architecture/2026-11-11-dataset-catalog-fetch.md)、[评测集批量获取与校验命令](../notes/implemented/architecture/2026-11-12-dataset-fetch-all-verify.md)。
- 官方 URL（只列本次实际引用的）：https://huggingface.co/datasets/openai/openai_humaneval、https://huggingface.co/datasets/google-research-datasets/mbpp、https://huggingface.co/datasets/bigcode/bigcodebench、https://huggingface.co/datasets/bigcode/humanevalpack、https://huggingface.co/datasets/cruxeval-org/cruxeval、https://huggingface.co/datasets/SciCode1/SciCode、https://huggingface.co/datasets/xlangai/DS-1000、https://huggingface.co/datasets/princeton-nlp/SWE-bench_Lite、https://huggingface.co/datasets/SWE-bench/SWE-bench_Verified、https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard、https://gorilla.cs.berkeley.edu/leaderboard.html、https://huggingface.co/datasets/openai/gsm8k、https://huggingface.co/datasets/EleutherAI/hendrycks_math、https://huggingface.co/datasets/cais/mmlu、https://huggingface.co/datasets/TIGER-Lab/MMLU-Pro、https://huggingface.co/datasets/lukaemon/bbh、https://huggingface.co/datasets/TAUR-Lab/MuSR、https://huggingface.co/datasets/google/IFEval、https://huggingface.co/datasets/truthfulqa/truthful_qa、https://huggingface.co/datasets/AssistantBench/AssistantBench、https://huggingface.co/datasets/google/simpleqa-verified、https://github.com/sierra-research/tau2-bench、https://github.com/simple-agent-lab/RSIHub、https://github.com/evolvent-ai/RSIGym、https://github.com/EverMind-AI/EvoAgentBench、https://github.com/harbor-framework/terminal-bench-2-1、https://github.com/xlang-ai/OSWorld、https://github.com/web-arena-x/webarena、https://github.com/StonyBrookNLP/appworld、https://github.com/ServiceNow/WorkArena、https://huggingface.co/datasets/gaia-benchmark/GAIA、https://huggingface.co/datasets/cais/hle、https://huggingface.co/datasets/Idavidrein/gpqa、https://github.com/openai/preparedness、https://github.com/LiveCodeBench/LiveCodeBench、https://github.com/hendrycks/apps、https://github.com/google-deepmind/code_contests、https://github.com/OSU-NLP-Group/Mind2Web、https://github.com/OpenBMB/ToolBench、https://github.com/THUNLP-MT/StableToolBench、https://github.com/openai/mle-bench、https://huggingface.co/datasets/allenai/ZebraLogicBench、https://huggingface.co/datasets/tianyang/repobench_python_v1.1、https://huggingface.co/datasets/ai-safety-institute/AgentHarm、https://www.swebench.com/。
