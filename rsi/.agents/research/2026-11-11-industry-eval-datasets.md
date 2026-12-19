# 行业评测集目录与调研：可执行的 RES-0 核心集

Type: survey
Status: current
Updated: 2026-11-12

一句话说明：把 coding/RSI、tool-call/API、agentic/terminal 与 general-agent 三路侦察合并成 [56 条数据集目录](../../packages/orsi-eval-demo/datasets/catalog.json)，并从中选出 11 条 direct 条目组成 14.8 MB 的 RES-0 核心集；目录只存元数据与固定 revision 的 URL，不复制第三方 question/gold。

## 结论

目录共 56 条，按获取方式分为 direct 23 条、builtin 1 条、git 7 条、docker 8 条、gated 6 条、blocked 11 条；direct 条目合计 37,974,570 字节，核心集 11 条合计 14,817,211 字节（约 14.1 MiB），远低于 2 GB 上限。

核心集覆盖 coding（HumanEval、BigCodeBench）、agentic coding（SWE-bench Lite）、tool-call（BFCL v3 multiple）、general agent（AssistantBench dev）、reasoning（BBH、MuSR）、math（GSM8K、Hendrycks MATH）、knowledge（MMLU-Pro）与 instruction-following（IFEval）；其中 SWE-bench Lite 与 AssistantBench 的数据可直取，但完整评测分别需要 Docker 与浏览器/模型，不能当离线评测。

没有 direct 的 terminal 条目：Terminal-Bench 2.1 需要 Docker/Harbor，OSWorld/WebArena/AndroidWorld 需要 VM/模拟器；因此核心集的 agentic 轴由 SWE-bench Lite 代表，terminal 轴留作 Docker 阶段的第一优先项，不靠改标签硬塞。

direct 只描述“数据可直取”，不等于“评测可离线”：SWE-bench Lite 需要 Docker 镜像与仓库 checkout，AssistantBench 需要浏览器与模型；目录用 `requirements` 与 `offline` 明确区分，避免把可下载误写成可运行。

## 方法与证据等级

本轮把三路侦察合并：coding 与 RSI 数据集、tool-call 与 API 数据集、agentic/terminal 与 general-agent 数据集；每路都先按“公开、无凭证、官方来源”筛，再用固定 revision 核文件。

实测部分只做公开元数据读取：Hugging Face dataset API 取 `sha`、`gated`、`license` 与文件树；`curl -sS -I -L` 取每个 direct 文件的 `Content-Length` 与 `x-linked-etag`；GitHub raw 在固定 commit 读 LICENSE/README；`git ls-remote` 取仓库 HEAD commit。没有下载完整数据集，没有运行第三方代码，没有使用 API key、cookie 或登录态。

证据等级分四档：`官方` 指官方仓库、HF dataset card/API、论文或公开 leaderboard；`实测` 指本轮 HF API/HEAD 读取与长度复算；`既有` 指 ORSI 已有调研已核对的数字；`未核实` 直接写进开放问题或 gap，不用推测补齐。

本轮对 69 个 direct 文件 URL 做了 HEAD，全部 `Content-Length` 与 HF tree 一致；侦察时原始 `hendrycks/competition_math` 的 `data/MATH.zip` 返回 HTTP 401（数据集 `disabled=true`），因此核心集改用 `EleutherAI/hendrycks_math` 镜像。50 个 LFS 文件的 `x-linked-etag` 是 SHA-256；2026-11-11 获取时对 19 个非 LFS JSON/CSV 逐一实测 SHA-256 并回填，目录现有 23 条 direct / 69 个文件全部有 64 位 pin，合计 37,974,570 字节。

## 核心集选择

| id | 类别 | 字节 | 选择理由 | verifier | license | offline |
|---|---|---:|---|---|---|---|
| `humaneval` | coding | 83,920 | 函数级代码生成的规范基线，体积极小 | HumanEval unit tests | MIT | 是 |
| `bigcodebench` | coding | 2,362,110 | 复杂真实库 API 的 coding 难度补充 | 每任务 unittest，calibrated pass@1 | Apache-2.0 | 是 |
| `swe-bench-lite` | agentic-coding | 1,119,540 | 唯一可直取数据的 repo 级 agentic 代表 | FAIL_TO_PASS + PASS_TO_PASS，Docker | MIT（repo）；HF card 无 license | 否 |
| `bfcl-v3-multiple` | tool-call | 348,837 | 多函数选择与参数，补 builtin simple 的单函数轴 | BFCL v3 AST/executable checker | Apache-2.0 | 是 |
| `assistantbench-dev` | general-agent | 36,058 | 真实网页研究任务，dev 有 gold | dev answer accuracy/exact match | Apache-2.0 | 否 |
| `bbh` | reasoning | 647,146 | 27 个 BBH 任务的 exact-match 推理矩阵 | exact target match | Apache-2.0（上游）；镜像 card 无 license | 是 |
| `musr` | reasoning | 3,570,465 | 多步软推理，补 BBH 的题型偏置 | multiple-choice accuracy | CC-BY-4.0 | 是 |
| `gsm8k` | math | 419,088 | 小学数学多步推理的最小基线 | exact numeric match | MIT | 是 |
| `math-hendrycks` | math | 1,878,751 | 竞赛数学，补 GSM8K 难度上限 | exact/symbolic answer match | MIT（镜像） | 是 |
| `mmlu-pro` | knowledge | 4,144,185 | 10 选项 hard knowledge，补 MMLU 饱和 | multiple-choice accuracy | MIT | 是 |
| `ifeval` | instruction-following | 207,111 | 可程序化验证的指令约束 | 官方 IFEval checker | Apache-2.0 | 是 |

核心集总字节 14,817,211，选择时按“任务族不重复”去重：HumanEval 与 MBPP 同属函数级生成，保留 HumanEval，MBPP 留在目录；MMLU 与 MMLU-Pro 同属知识选择，保留更难的 MMLU-Pro；GSM8K 与 MATH 虽同为数学，但一个是小学多步、一个是竞赛数学，保留两条以覆盖难度梯度。

BFCL v3 simple 是 `builtin` 而不是 direct，因此不进 core_ids；它仍是 `--fetch-bfcl` 的默认 C1 tool-call smoke。核心集的 `bfcl-v3-multiple` 只补多函数形态，不把 simple 的通过率抬成 Agent 或 RSI 证据。2026-11-12 更新：`--tool-suite` 已支持 `--bfcl-category simple|multiple|live-simple|parallel`；`multiple` 要求每题 2-4 个函数，并按官方 one-expected-call 选择语义只匹配 `possible_answer` 精确命名的期望函数（`matching_scope=expected_function_only`，distractor 不参与），`live-simple` 结构同 simple、文件名与 pin 不同且不是 sealed；`parallel` 每题 1 个函数、2-8 条 expected calls，按官方 `parallel_function_checker_no_order` 的 candidate-count equality 与 possible-answer-order greedy 占用匹配（`matching_scope=parallel_no_order_greedy`，不是最大二分匹配），是 derived 实现、不是 leaderboard 分数。

## 行业采用矩阵

| 任务族 | 目录代表 | 业界采用证据 | RES-0 用法 | 不能声称 |
|---|---|---|---|---|
| 函数级 coding | HumanEval、MBPP、BigCodeBench、HumanEvalPack、CRUXEval、DS-1000、SciCode | OpenAI HumanEval 论文、EvalPlus leaderboard、BigCodeBench leaderboard、BigCode evaluation harness | C1 coding smoke；按 pass@k 看回归 | 不是 repo 级 Agent，不是 RSI |
| repo 级 coding | SWE-bench Lite、SWE-bench Verified | SWE-bench 官方 leaderboard、SWE-agent/OpenHands 基线、RSIHub/RSIGym 使用 | C1 gate；Lite 做便宜 smoke，Verified 做 500 条 gate | 公开无 sealed，不能当 C3/C4 |
| tool-call | BFCL v3 simple/multiple/parallel/live、Gorilla APIBench | Berkeley Function Calling Leaderboard、Gorilla 论文 | C1 tool-call correctness；simple/multiple/live-simple/parallel 已可由 `--tool-suite --bfcl-category` 消费（multiple 按官方 one-expected-call 选择语义只匹配 expected function；parallel 按官方 no-order greedy 语义，2-8 calls） | 不是多步 Agent，不是 BFCL 榜单分数 |
| agentic terminal | Terminal-Bench 2.1 | Terminal-Bench leaderboard、Harbor | Docker 阶段的 C1 gate；2.1 修了 2.0 的 26 个任务 | 不能离线，不是 sealed |
| general agent（web） | AssistantBench、GAIA、WebArena、VisualWebArena、Mind2Web | AssistantBench leaderboard、GAIA leaderboard、WebArena leaderboard | AssistantBench dev 可离线评分；其余需浏览器/站点 | 不能把 gated 或 Docker 当 direct |
| general agent（企业/桌面/移动） | AppWorld、WorkArena、TheAgentCompany、OSWorld、AndroidWorld、Windows Agent Arena、AgentBench | 各自 leaderboard 与论文 | 阶段 2/3 的 gate/anchor 候选 | 需要 key、VM、模拟器或 30 GB 镜像 |
| RSI harness | RSIHub、RSIGym、EvoAgentBench、PaperBench、MLE-bench | RSIHub/RSIGym/EvoAgentBench 论文与 repo、PaperBench/MLE-bench 官方页 | 借用 split、预算、冻结 evaluator 的设计；不作为首版数据 | 不是独立“RSI 数据集”，多数复用上游任务 |
| reasoning/knowledge | MMLU-Pro、BBH、MuSR、GPQA、HLE、ARC-AGI、GSM8K、MATH、IFEval、TruthfulQA、SimpleQA | Open LLM Leaderboard v2 的六项（IFEval、BBH、MATH、GPQA、MuSR、MMLU-Pro）、各自论文/leaderboard | C1 能力 smoke 与回归锚点 | 公开数据大概率已进训练语料，不能当 held-out |

这张矩阵的用途是定 claim ceiling，不是给数据集排座次：同一任务族里越接近“真实工作产物 + 可执行 verifier”，越适合做 gate；越依赖模型 judge、在线服务或 VM，越应该留在阶段 2/3。

## 目录结构与获取分类

| acquisition | 数量 | 代表 | 获取方式与阻塞点 |
|---|---:|---|---|
| `direct` | 23 | HumanEval、BigCodeBench、SWE-bench Lite、BFCL v3 multiple、GSM8K、MMLU-Pro | 公开、无 gated、无需登录；单文件不超过 200 MB；URL 带固定 HF revision；license 已登记，但 SWE-bench HF 卡、BBH 镜像与 Hendrycks MATH 镜像等仍待 legal review，登记不等于 cleared |
| `builtin` | 1 | BFCL v3 simple | `--fetch-bfcl` 把两个文件写到仓外，并写 `SHA256SUMS`/`REVISION`；`files` 为空是 schema 约定。multiple、live-simple 与 parallel 是 direct，用 `--fetch-dataset` 获取后由 `--tool-suite --bfcl-category multiple|live-simple|parallel` 消费 |
| `git` | 7 | tau2-bench、API-Bank、RSIHub、AgentDojo、ARC-AGI-1、Aider Polyglot、EvoAgentBench | 按固定 commit clone；需要 Python、模型 API、Harbor 或上游 benchmark，不能一键直取 |
| `docker` | 8 | Terminal-Bench 2.1、OSWorld、WebArena、VisualWebArena、AgentBench、TheAgentCompany、AndroidWorld、Windows Agent Arena | 需要 Docker/VM/模拟器、站点栈或 30 GB+ 磁盘；容器内 test script 是 verifier，不是数据文件 |
| `gated` | 6 | AppWorld、WorkArena、GAIA、HLE、GPQA、PaperBench | 需要 HF 登录、测试 key、ServiceNow 实例或受控 judge/data；gated 不等于 sealed |
| `blocked` | 11 | LiveCodeBench、APPS、CodeContests、Mind2Web、ToolBench、StableToolBench、RSIGym、MLE-bench、ZebraLogic、RepoBench、AgentHarm | 体积超限、在线后端、非商用许可、license 缺失或 `other` 无文本；不要假装可一键获取 |

direct 的硬门槛按任务要求执行：公开无 gated、无需登录、单文件不超过 200 MB、核心集总量不超过 2 GB、license 允许本地评测、URL 指向固定 revision 的直接文件。目录里 23 条 direct 全部满足 `gated=false` 且单文件最大不超过 6.4 MB；最大的 direct 条目是 SWE-bench Verified 的 6,304,616 字节。

格式上优先 JSON/JSONL：direct 中有 6 条含 JSONL、4 条含 JSON、2 条含 CSV，其余以 parquet 为主。12 条 direct 含 parquet，当前 Rust 侧没有 parquet parser，目录 notes 已逐条写明；这些条目对 Python acquirer 可用，对 Rust 消费方需要先转 JSONL 或新增 parser。

## 许可、污染与可复现性

核心集许可如下：HumanEval MIT、BigCodeBench Apache-2.0、SWE-bench Lite MIT（repo；HF card 无 license 字段）、BFCL Apache-2.0、AssistantBench Apache-2.0、BBH Apache-2.0（上游；`lukaemon/bbh` card 无 license 字段）、MuSR CC-BY-4.0、GSM8K MIT、Hendrycks MATH 镜像 MIT、MMLU-Pro MIT、IFEval Apache-2.0。

非核心但值得单独记的许可风险：DS-1000 是 CC-BY-SA-4.0，derivative 要同许可；LiveCodeBench 官方 repo 是 MIT，但 HF card 只写 `license: cc`；RepoBench 的 HF card 同样是裸 `cc`；AgentHarm 的 HF card 是 `license: other` 且没有 license 文本；ZebraLogic 的 HF card 没有 license 字段；Hendrycks MATH 原数据集 `disabled=true`，HTTP 401，本目录用的是 EleutherAI 的 MIT 镜像，镜像 provenance 与原始发布关系仍需确认。

污染方面，公开 benchmark 不能当 sealed：SWE-bench 的 patch/test patch 全公开且没有隐藏 split；BFCL v3 的 question 与 possible_answer 同 UID 可读；Terminal-Bench 2.1 的任务与 test script 全公开；MMLU、MMLU-Pro、GSM8K、MATH、BBH、MuSR、IFEval 都是长期公开数据，进入基础模型训练语料的概率高。它们能支撑 C1 能力 smoke 与回归，不能支撑“模型没见过的 held-out”或 C3/C4。

少数数据集带污染缓解但仍有边界：AssistantBench 的 test 答案隐藏、只收 HF leaderboard 提交，dev 有 gold，因此本目录只把 dev 放进核心；LiveCodeBench 用发布日期窗口做时间切分，但 HF 全量 4.49 GB 且单文件超 200 MB；Mind2Web 的 test split 用密码 zip 防爬，但 train 6.7 GB；AppWorld 用加密 `.bundle` 与 test key 隔离 test ground truth，但这不是 RSI 意义上的 sealed split。

可复现性边界：目录把 HF revision 与逐文件字节固定下来，69 个 direct 文件的 SHA-256 已全部写入（50 个来自 `x-linked-etag`，19 个非 LFS 文件由首次获取实测回填）。固定 revision 与哈希只证明“拿到的是同一份字节”，不证明许可、不证明无污染、也不证明 verifier 与官方等价。

## No-go 清单

- 把 BFCL 当 Agent 评测或 RSI 证据：它是单轮/多轮函数调用，最高 C1；simple 的通过率不是 BFCL 榜单分数。multiple 按官方 one-expected-call 选择语义只匹配 expected function，live-simple 只是换了文件名与 pin 的单函数集且不是 sealed；parallel 的 2-8 calls 已按官方 no-order greedy 语义接入，但仍是 derived 实现，不是官方 checker 或榜单分数。
- 把 SWE-bench Verified 或 Lite 当 sealed：数据与 patch 全公开，没有隐藏 split；只能做 C1 gate。
- 把 Terminal-Bench 2.1 当首版离线数据：需要 Docker/Harbor，且 leaderboard 要求每任务至少 5 trials；留到 Docker 阶段。
- 把 GAIA、HLE、GPQA 当离线核心：HF 均为 gated，需要登录与模型；gated 不是 sealed。
- 把 AppWorld、WorkArena、PaperBench 当一键获取：分别需要 test key/protected bundle、ServiceNow 实例、受控 data/judge。
- 把 RSIGym 当商用数据：CC BY-NC 4.0，且依赖 Tinker/E2B 与服务端 evaluator。
- 把 MLE-bench 当轻量数据：Low split 158 GB、full 3.3 TB，需要 Docker/Kaggle 凭据/GPU。
- 把 LiveCodeBench、APPS、CodeContests、Mind2Web 直接塞进 direct：全量或单文件超过 200 MB，或 test 是密码 zip。
- 把 ToolBench、StableToolBench 当确定性 tool-call：依赖 RapidAPI/缓存后端与 GPT judge。
- 把 ZebraLogic、AgentHarm、RepoBench 当已清许可：license 缺失、`other` 无文本或裸 `cc`。
- 把原始 `hendrycks/competition_math` 当可用 direct：dataset disabled，文件 401；用 EleutherAI 镜像并继续核 provenance。
- 把 parquet direct 条目当 Rust 侧“开箱即用”：当前 Rust 侧没有 parquet parser，notes 已写明。

## 开放问题

1. BFCL v4 的许可与版本：v4 数据主要在 GitHub，HF 上是否有独立 v4 card 本轮未确认；v3 HF card 写 Apache-2.0，但评测数据的再分发基础仍需 owner/法务确认。
2. SWE-bench Lite/Verified 的 HF card 没有 license 字段；repo MIT 是否覆盖 issue/PR 文本与 Docker 镜像，需要逐 repo 核对。
3. `lukaemon/bbh` 是第三方镜像，card 无 license；上游 BIG-Bench 的 Apache-2.0 是否覆盖该镜像的再分发，未确认。
4. LiveCodeBench 的 HF card 只写 `cc`，官方 repo 是 MIT；两者不一致，需以 repo LICENSE 与论文为准做一次法务确认。
5. RepoBench 的 HF card 同样是裸 `cc`；既有调研写 CC-BY-4.0，但本轮在固定 revision 未找到对应 license 文本。
6. AgentHarm 的 HF card 是 `license: other` 且没有 license 文本；在拿到 AISI 的书面许可前不能进 direct。
7. ZebraLogic 的 HF card 没有 license 字段，上游 repo 未定位；在补 license 前只能 blocked。
8. Rust 侧 parquet parser 的计划：12 条 direct 含 parquet，短期由 acquirer 转 JSONL，长期是否在 `orsi-eval` 内做最小 parquet reader，需要单独决策。
9. Terminal-Bench 2.1 的容器隔离与 test script 只读挂载尚未逐任务证明；5 trials/task 的预算也未核。
10. AssistantBench 只用 dev 是否足以支撑 general-agent 结论；test 答案隐藏意味着 test 上的数字只能通过 leaderboard 取得。
11. EvoAgentBench 的 test 隔离与两域 LLM judge 未核实；HF 镜像只含一个域的 test/train，其他域由 benchmark runner 解析上游。
12. GAIA、HLE、GPQA 的 gating 条款是否允许本地缓存与派生评测；本轮只确认了 `gated=auto`，没有登录核对条款。
13. Hendrycks MATH 的 EleutherAI 镜像与原始 `competition_math` 的题目映射、去重与许可继承关系未逐题核对。
14. 是否在放宽 Docker 后把 Terminal-Bench 2.1 纳入核心集；若纳入，core_bytes 仍远低于 2 GB，但 offline 会变成 false。

## 获取命令落地（2026-11-11）

目录已接进 `orsi-eval-demo` 的只读与获取命令。dataset 命令通过 `Catalog::cli()` 加载 catalog：默认解析 `include_str!` 嵌入的 [catalog.json](../../packages/orsi-eval-demo/datasets/catalog.json)，`ORSI_EVAL_DATASET_CATALOG_PATH` 仅作测试/开发覆盖并替换所有 dataset 命令的 catalog。`--list-datasets` 不联网：人类输出 id/category/acquisition/size/files/license/gated，`--json` 输出完整的 `res0-dataset-catalog-1` 目录 JSON（条目保留 files/requirements/verifier/adoption/notes）。`--fetch-dataset <id> --dataset-dir <dir>` 只接受 `acquisition=direct`，目标必须解析到仓库外（复用 `repo_guard`），数据写到 `<dir>/<id>/<path>`；每个文件先写唯一同目录 `.part`，用 `curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --max-redirs 5 --max-time 300 --max-filesize 209715200` 下载，流式复算 SHA-256 与字节数，通过后才 rename，失败删除本次 `.part`。成功后写 `res0-dataset-manifest-1` 的 `MANIFEST.json`，报告为 `res0-dataset-fetch-1`；已有不同文件需 `--force`，且 `--force` 只覆盖该条目列出的文件。BFCL v3 simple 仍是 `builtin`，继续用 `--fetch-bfcl`。

pin 状态：23 条 direct 的全部 69 个文件都有 64 位 SHA-256；2026-11-11 已把 23 条 direct 全部获取到仓外 `/Users/80417957/Documents/datasets/orsi-eval`，共 37,974,570 字节，并逐文件复核 catalog 哈希。gated、docker、git 与 blocked 只登记，不下载；全部 direct 可公开直取不等于全部 56 条目录已下载或可离线运行。

本轮实现验证先对最小的 direct 条目 `assistantbench-dev` 做真实获取，再用同一命令把 23 条 direct 全部拉到仓外：69 个文件、37,974,570 字节，逐文件 SHA-256/字节与 catalog pin 一致。当时的顶层 `MANIFEST.json` 记录 23 条 entry 与复合摘要，现为 legacy 聚合记录：新的批量获取与校验命令都不写、不校验也不刷新它，状态以 per-dataset `MANIFEST.json` 与 `--verify-datasets` 报告为准。本轮新增数据只落在仓外；仓库内既有 `packages/orsi-eval-demo/fixtures/real/` 的 BigCodeBench/Aider 快照是历史例外（已记录 source/license/url），本轮没有新增或移动它们。gated、docker、git 与 blocked 条目未下载，仍只登记获取配方。数据可获取不等于 Rust 侧可直接消费：12 条 direct 为 parquet，当前没有 parser；也不等于许可已清、verifier 可复现或可再分发。

## 批量获取与校验命令（2026-11-12）

同一 catalog 现在有两条面向整个 direct 集合的命令。`--fetch-all-datasets --dataset-dir <dir>` 按 catalog 顺序逐条调用 `--fetch-dataset` 的获取路径，默认继续执行并汇总失败，`--fail-fast` 在首个失败处停止；每条的 `.part` + SHA-256/字节校验 + rename + per-dataset `MANIFEST.json` 语义不变，`--force` 也只覆盖该条目列出的文件。报告 schema 为 `res0-dataset-fetch-all-1`（`dataset_dir`、`catalog`、`requested`、`attempted`、`fetched`、`kept_entries`、`downloaded_entries`、`failed`、`stopped`、`total_bytes`、`downloaded_bytes`、`entries[{id,status:"fetched"|"kept"|"failed",files,bytes,downloaded_bytes,error?}]`、`caveats`）：每行对应已尝试条目，`requested` 是 direct 总数而 `attempted` 是本次实际尝试数；`fetched` 是完成条目（kept 或 downloaded），`total_bytes` 包含已存在的同哈希 kept 文件，`downloaded_bytes` 才是本次传输量；失败条目的 `files`/`bytes` 报告磁盘上仍匹配 pin 的子集（部分发布或既有 kept 文件），不再固定写 0。全 kept 时保留 manifest 原 `fetched_at`、只更新 `last_verified_at`。人类输出 id/status/files/bytes/downloaded/error；任一条失败退出 1，全部成功退出 0，目录/仓内等前置错误退出 1，缺值/冲突退出 2。批量发布不是目录级原子操作，失败或崩溃后重跑可修复；顶层 `MANIFEST.json` 是 legacy，不被写入或刷新。

`--verify-datasets --dataset-dir <dir>` 不写文件、不联网，逐 direct 条目逐文件检查存在、字节与 SHA-256，流式读取不整文件进内存；状态为 `ok|missing|mismatch|unpinned`，优先级 `missing > mismatch > unpinned > ok`，无 catalog SHA-256 的文件只校验字节。路径按精确大小写逐段匹配：大小写不敏感文件系统上不同大小写的路径记为 `missing`；条目目录或中间组件是符号链接时拒绝跟随并记为 `mismatch`，末段必须是 regular file。catalog 中的大写 SHA-256 在加载时规范化为小写，manifest 的 SHA-256 比较也不区分大小写。可选读取 per-dataset `MANIFEST.json`，但只在它是 regular file 且不超过 1 MiB 时读取；manifest 不是权威：损坏、超大、schema/id/revision/source/license/catalog_schema_version/逐文件 url/字节/hash 与 catalog 或实测不一致只产生 `manifest_warning` problem 与 `manifest_warnings` 计数，不改变字节状态或退出码；额外文件与 `.part` 不判失败。报告 schema 为 `res0-dataset-verify-1`（`dataset_dir`、`catalog`、`verified`、`missing`、`mismatch`、`unpinned`、`manifest_warnings`、`total_bytes`、`entries[{id,status,files,bytes,problems[]}]`、`caveats`），人类输出 id/status/files/bytes/first problem；全部 `ok` 退出 0，任一 `missing`/`mismatch`/`unpinned` 或目录不存在/不可读/仓内退出 1，缺值/冲突退出 2。目录根的历史顶层 `MANIFEST.json` 只作为 legacy caveat，不校验也不刷新。

两条命令互斥且都必须有 `--dataset-dir`，与 `--list-datasets`、`--fetch-dataset`、`--fetch-bfcl`、suite/`--run-all`、ledger/compare/history/out 与 `--candidate*` 混用退出 2；`--fail-fast` 只与批量获取同用，`--verify-datasets --force` 退出 2。`ORSI_EVAL_DATASET_CATALOG_PATH` 是测试/开发覆盖，设置后替换所有 dataset 命令的 catalog，并在新报告 `catalog.source=override`/`catalog.path` 中留痕；未设置时使用内嵌目录（`source=embedded`）。2026-11-12 对仓外 `/Users/80417957/Documents/datasets/orsi-eval` 实跑校验：23 条 direct 全部 `ok`、69 个文件、37,974,570 字节、0 个 manifest warning；同一目录再跑批量获取：23 条全部完成，`kept_entries=23`、`downloaded_entries=0`、`downloaded_bytes=0`，已有同哈希文件未被重新下载。校验只证明本地字节与 catalog pin 一致，不是上游 attestation，不证明 verifier 或许可；批量获取也不是目录级原子；parquet 仍不可被 Rust 侧直接消费。

## 来源

- 目录：[catalog.json](../../packages/orsi-eval-demo/datasets/catalog.json)
- HumanEval：https://huggingface.co/datasets/openai/openai_humaneval
- MBPP：https://huggingface.co/datasets/google-research-datasets/mbpp
- BigCodeBench：https://huggingface.co/datasets/bigcode/bigcodebench
- HumanEvalPack：https://huggingface.co/datasets/bigcode/humanevalpack
- CRUXEval：https://huggingface.co/datasets/cruxeval-org/cruxeval
- SciCode：https://huggingface.co/datasets/SciCode1/SciCode
- DS-1000：https://huggingface.co/datasets/xlangai/DS-1000
- SWE-bench Lite：https://huggingface.co/datasets/princeton-nlp/SWE-bench_Lite
- SWE-bench Verified：https://huggingface.co/datasets/SWE-bench/SWE-bench_Verified
- SWE-bench leaderboard：https://www.swebench.com/
- BFCL：https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard
- BFCL leaderboard：https://gorilla.cs.berkeley.edu/leaderboard.html
- APIBench：https://huggingface.co/datasets/gorilla-llm/APIBench
- GSM8K：https://huggingface.co/datasets/openai/gsm8k
- Hendrycks MATH 镜像：https://huggingface.co/datasets/EleutherAI/hendrycks_math
- 原始 MATH（disabled）：https://huggingface.co/datasets/hendrycks/competition_math
- MMLU：https://huggingface.co/datasets/cais/mmlu
- MMLU-Pro：https://huggingface.co/datasets/TIGER-Lab/MMLU-Pro
- BBH：https://huggingface.co/datasets/lukaemon/bbh
- MuSR：https://huggingface.co/datasets/TAUR-Lab/MuSR
- IFEval：https://huggingface.co/datasets/google/IFEval
- TruthfulQA：https://huggingface.co/datasets/truthfulqa/truthful_qa
- AssistantBench：https://huggingface.co/datasets/AssistantBench/AssistantBench
- AssistantBench 主页：https://assistantbench.github.io/
- SimpleQA Verified：https://huggingface.co/datasets/google/simpleqa-verified
- Open LLM Leaderboard v2：https://huggingface.co/spaces/open-llm-leaderboard/open_llm_leaderboard
- tau2-bench：https://github.com/sierra-research/tau2-bench
- tau2 数据镜像：https://huggingface.co/datasets/HuggingFaceH4/tau2-bench-data
- API-Bank：https://github.com/AlibabaResearch/DAMO-ConvAI
- RSIHub：https://github.com/simple-agent-lab/RSIHub
- RSIGym：https://github.com/evolvent-ai/RSIGym
- EvoAgentBench：https://github.com/EverMind-AI/EvoAgentBench
- EvoAgentBench HF：https://huggingface.co/datasets/EverMind-AI/EvoAgentBench
- AgentDojo：https://github.com/ethz-spylab/agentdojo
- ARC-AGI：https://github.com/fchollet/ARC-AGI
- ARC Prize：https://arcprize.org/
- Aider：https://github.com/Aider-AI/aider
- Terminal-Bench 2.1：https://github.com/harbor-framework/terminal-bench-2-1
- Terminal-Bench HF 镜像：https://huggingface.co/datasets/harborframework/terminal-bench-2.1
- Harbor：https://github.com/laude-institute/harbor
- OSWorld：https://github.com/xlang-ai/OSWorld
- WebArena：https://github.com/web-arena-x/webarena
- VisualWebArena：https://github.com/web-arena-x/visualwebarena
- AgentBench：https://github.com/THUDM/AgentBench
- TheAgentCompany：https://github.com/TheAgentCompany/TheAgentCompany
- AndroidWorld：https://github.com/google-research/android_world
- Windows Agent Arena：https://github.com/microsoft/WindowsAgentArena
- AppWorld：https://github.com/StonyBrookNLP/appworld
- WorkArena：https://github.com/ServiceNow/WorkArena
- GAIA：https://huggingface.co/datasets/gaia-benchmark/GAIA
- HLE：https://huggingface.co/datasets/cais/hle
- GPQA：https://huggingface.co/datasets/Idavidrein/gpqa
- PaperBench：https://github.com/openai/preparedness
- LiveCodeBench：https://github.com/LiveCodeBench/LiveCodeBench
- APPS：https://github.com/hendrycks/apps
- CodeContests：https://github.com/google-deepmind/code_contests
- Mind2Web：https://github.com/OSU-NLP-Group/Mind2Web
- ToolBench：https://github.com/OpenBMB/ToolBench
- StableToolBench：https://github.com/THUNLP-MT/StableToolBench
- MLE-bench：https://github.com/openai/mle-bench
- ZebraLogic：https://huggingface.co/datasets/allenai/ZebraLogicBench
- RepoBench：https://huggingface.co/datasets/tianyang/repobench_python_v1.1
- AgentHarm：https://huggingface.co/datasets/ai-safety-institute/AgentHarm
- AgentHarm 评测代码：https://github.com/UKGovernmentBEIS/inspect_evals
- HumanEval 论文：https://arxiv.org/abs/2107.03374
- MBPP 论文：https://arxiv.org/abs/2108.07732
- BigCodeBench 论文：https://arxiv.org/abs/2406.15877
- SWE-bench 论文：https://arxiv.org/abs/2310.06770
- GSM8K 论文：https://arxiv.org/abs/2110.14168
- MATH 论文：https://arxiv.org/abs/2103.03874
- MMLU 论文：https://arxiv.org/abs/2009.03300
- MMLU-Pro 论文：https://arxiv.org/abs/2406.01574
- BBH 论文：https://arxiv.org/abs/2210.09261
- MuSR 论文：https://arxiv.org/abs/2310.16049
- IFEval 论文：https://arxiv.org/abs/2311.07911
- TruthfulQA 论文：https://arxiv.org/abs/2109.07958
- AssistantBench 论文：https://arxiv.org/abs/2407.15711
- tau2-bench 论文：https://arxiv.org/abs/2506.07982
- OSWorld 论文：https://arxiv.org/abs/2404.07972
- WebArena 论文：https://arxiv.org/abs/2307.13854
- AgentBench 论文：https://arxiv.org/abs/2308.03688
- AppWorld 论文：https://arxiv.org/abs/2407.18901
- TheAgentCompany 论文：https://arxiv.org/abs/2412.14161
- AndroidWorld 论文：https://arxiv.org/abs/2405.14573
- WorkArena 论文：https://arxiv.org/abs/2403.07718
- GAIA 论文：https://arxiv.org/abs/2311.12983
- HLE 论文：https://arxiv.org/abs/2501.14249
- GPQA 论文：https://arxiv.org/abs/2311.12022
- MLE-bench 论文：https://arxiv.org/abs/2410.07095
- PaperBench 论文：https://arxiv.org/abs/2504.01848
- RSIHub / RSIGym / EvoAgentBench 的论文与 repo 见各自 README；EvoAgentBench 论文：https://arxiv.org/abs/2607.05202

## 相关

- [Agent 评测数据集调研：BFCL v3 simple 作为 C1 tool-call harness smoke](2026-11-10-agent-eval-datasets.md)
- [评测集目录与获取命令 `--fetch-dataset`](../notes/implemented/architecture/2026-11-11-dataset-catalog-fetch.md)
- [评测集批量获取与校验命令 `--fetch-all-datasets`/`--verify-datasets`](../notes/implemented/architecture/2026-11-12-dataset-fetch-all-verify.md)
- [RSI 评测数据集现状：人家到底用什么](2026-11-08-rsi-eval-datasets.md)
- [编码 Agent 评测与基准设计](2026-11-03-evaluation-benchmark-design.md)
- [验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)
- [RES-0 RSI 评测标准 v0](../plans/2026-11-08-rsi-eval-standard-v0.md)
