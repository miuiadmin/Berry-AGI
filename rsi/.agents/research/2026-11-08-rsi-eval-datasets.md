# RSI 评测数据集现状：人家到底用什么

Type: survey
Status: current
Updated: 2026-11-10

一句话说明：核对 2026 年 RSI/自改进论文与评测框架实际使用的数据集、任务量、验证器、split 与许可，回答 RES-0 应该先接哪些、哪些不能直接当 sealed、哪些只是复用编码基准。

## 结论

RSI 没有一个独立的「RSI 数据集」家族。绝大多数工作直接复用编码与 Agent 基准，再自己加 split、预算和接受准则；真正接近 RSI 专用评测的是 RSIHub、RSIGym 与 EvoAgentBench，但它们也分别复用 Terminal-Bench、SWE-bench、LiveCodeBench、GDPval 等任务。

用得最多的三件套是：SWE-bench Verified（500 条）做 repo 级修 bug，Terminal-Bench 2.0（89 条）做终端 Agent，Aider Polyglot（225 条、6 语言）做便宜的代码编辑代理。DGM、HGM、SIFT 都用其中至少两件；HGM 用 SWE-bench Verified-60 子集，SIFT 用 Polyglot-225。

RSI 专用评测的三种形态：RSIHub 用 Terminal-Bench 2（50 train / 19 gate / 20 sealed）与 Tau³ Banking（50/20/27）做有 sealed 的 harness 进化；RSIGym 用五个域（100 SWE-bench Verified、89 Terminal-Bench、60 AIME、100 GPQA、37 SkillsBench）算 RSI-Index，预算 500 美元；EvoAgentBench 用四域 528/267 测能力迁移。

许可要看清：SWE-bench MIT、Terminal-Bench Apache-2.0、BigCodeBench Apache-2.0、LiveCodeBench MIT、ReviewBench MIT、RSIHub Apache-2.0、EvoAgentBench 网站 MIT/benchmark Apache-2.0；RSIGym 是 CC BY-NC 4.0，不能商用；Aider Polyglot 的仓库没有清楚的整体许可，练习内容来自 Exercism，引用前要单独核对。本次接入的 4 个 Python 练习来自 Exercism Python track，按该 track 的 MIT 许可使用并已在 `THIRD_PARTY_NOTICES.md` 归属。

RES-0 的推荐路径：v0 用玩具任务加 BigCodeBench smoke、Aider Polyglot 仓的 Exercism Python runner smoke 与 14 条 synthetic shared-change suite（C3 判定字段演示，claim 封顶 C1，已完成）；v0 另接 BFCL v3 simple 的仓外 tool-call smoke（`--tool-suite`，saved predictions 在 Rust 父进程做 derived expected-call 匹配，按官方 checker 的 parsed-JSON 语义实现 schema type、standardize_string、dict/list-of-dict per-key values 与 schema-name 匹配；数据目录拒绝仓内路径、SHA256SUMS 与固定 revision/hash pin 会校验或标注，报告同时给 literal round-trip 与 schema-valid 两套 derived oracle 自检，`expressible`/`reachable` 只是 derived-matcher 术语而非官方上限，claim 最高 C1，见 [Agent 评测数据集调研](2026-11-10-agent-eval-datasets.md)）；v1 用 Terminal-Bench 2 或 SWE-bench Verified 的小子集做 gate，用 RSIHub 的 split 思路加 anchor；v2 用 EvoAgentBench 做跨域 transfer，用 RSIGym 做预算化多域 RSI-Index。不要把 SWE-bench Verified 当 sealed；它公开且没有隐藏 split。

## 方法与来源

本文只读核对了官方 GitHub/HuggingFace 页面、arXiv 摘要/全文，以及本仓 `references/` 里已钉版本的 RSIHub、RSIGym、EvoAgentBench、ReviewBench、RRSI 与 Harbor。已有 [编码 Agent 评测与基准设计](2026-11-03-evaluation-benchmark-design.md) 已给出一张更细的基准矩阵；本文不重复那张表，只补「RSI 场景实际怎么用、许可与可得性、对 RES-0 的选择」。

证据等级：`官方` 指官方仓库/数据集页/论文原文；`本地` 指 `references/` 的钉版 README/代码；`既有` 指本仓既有研究已核对的数字；`未核实` 指只有二手描述。

## 论文实际用什么

| 工作 | 数据集 | 任务量 | 关键用法 |
|---|---|---|---|
| DGM | SWE-bench、Aider Polyglot | SWE-bench 20.0→50.0；Polyglot 14.2→30.7 | 自改代码，开放式树搜索 |
| HGM | SWE-bench Verified-60、Polyglot | Verified-60 56.7%；比 DGM 快 2.38 倍 | CMP 估计后代潜力 |
| SIFT | Polyglot-225 | 35.1% 对 DGM 30.7%；224 CPU 小时、34.3 美元 | 用 LLM judge 排序候选，减少全量评测 |
| RRSI | Terminal-Bench 2.1、SWE-bench Verified、Harvey LAB、JobBench、GDPval、APEX-Agents、EngDesign、Frontier-Eng | Terminal-Bench 89；Harvey LAB 160（120 evolve/40 held-out）；GDPval 185；APEX-Agents 480；EngDesign 61；Frontier-Eng 47 | 退火编辑预算、critic、noise floor、成本规则 |
| RSIHub | Terminal-Bench 2、Tau³ Banking | 50/19/20；50/20/27 | train/gate/sealed，Harbor 执行，pass@1 |
| RSIGym | SWE-bench Verified、Terminal-Bench 2.0、AIME 2024/2025、GPQA Diamond、SkillsBench | 100 / 89 / 60 / 100 / 37 | 五域 RSI-Index，$500 平台预算，avg@3 |
| EvoAgentBench | BrowseComp-Plus、LiveCodeBench、SWE-bench Verified、GDPval | 154/65、182/86、87/56、105/60（总 528/267） | 能力迁移，四域等权，OpenClaw/Nanobot |
| SkillAdam | SearchQA、SpreadsheetBench、OfficeQA、DocVQA、LiveMathematicianBench、ALFWorld、DeepPlanning | 未给统一总数 | 技能编辑的稳定性与编辑预算 |
| SkillEvoReg / SkillProx | SkillOpt、SkillEvolBench、ContinualSkillBench 等 | 未给统一总数 | 技能过拟合、剪枝、验证门 |
| ReviewBench | GitHub PR 评审 | 25 test / 219 full | golden findings，precision/recall，非 RSI 主池 |

这张表说明一件事：**RSI 论文的「数据集」大多是借用来的**。真正被 RSI 方法改造的是 split、预算、接受准则与报告方式，不是任务本身。

## 数据集清单

| 数据集 | 任务量 | 任务单位 | 验证器 | 许可 | 适合 RES-0 的角色 |
|---|---:|---|---|---|---|
| SWE-bench full | 2,294 test / 225 dev / ~19k train | repo@base_commit + issue → patch | FAIL_TO_PASS + PASS_TO_PASS 单测 | MIT | gate 候选；无 sealed |
| SWE-bench Verified | 500 | 同上，人工确认可解 | 同上 | 未在数据集页标注；仓库 MIT | 最常用的 gate；不能当 sealed |
| SWE-bench Lite | 300 | 同上，轻量子集 | 同上 | 同上 | 便宜 smoke |
| SWE-bench Multimodal | 480 | 含图像/多模态 issue | 同上 | 同上 | 暂不适合 RSI |
| Terminal-Bench 2.0 | 89 | 终端 instruction + test script + oracle | 每任务 test script | Apache-2.0 | Agentic gate；RSIHub 加 50/19/20 split |
| Aider Polyglot | 225 / 6 语言 | Exercism 编辑题，已有 stub | 单元测试 | 仓库未标整体许可；内容来自 Exercism（Python track MIT） | 便宜编辑代理；已用于 Python runner smoke |
| LiveCodeBench | v6 1,055 | 竞赛题生成/自修复/执行预测 | APPS checker，pass@1/5 | MIT | 算法推理；按发布日期防污染 |
| BigCodeBench | 1,140 / Hard 148 | 函数级生成，复杂 API | unittest，pass@k | Apache-2.0 | 已用于单任务 smoke；可扩到 10-20 条 |
| RepoBench | 未给统一总数 | repo 级补全，跨文件 | EM/ES/CodeBLEU，无执行验证 | CC-BY-4.0 | 不适合做主 gate；可做辅助 |
| ReviewBench | 25 test / 219 full | PR 评审 | golden findings + judge | MIT | 评审专项；非 RSI 主池 |
| EvoAgentBench | 528/267（四域） | 四域任务，能力迁移 | 上游 benchmark verifier | benchmark Apache-2.0；网站 MIT | transfer/C3 首选 |
| RSIHub | Terminal-Bench 2 + Tau³ Banking | 两套有 train/gate/sealed 的任务 | Harbor + 冻结 evaluator | Apache-2.0 | split/contract 参考；最接近 RES-0 |
| RSIGym | 100/89/60/100/37 | 五域任务 + 预算化研究任务 | Harbor + 服务端 evaluator | CC BY-NC 4.0 | 预算化 RSI-Index；不能商用 |
| WebArena | 812 | Web 任务 | evaluation harness | Apache-2.0 | 通用 Agent 补充；非编码主池 |
| AgentBench | 5/8 环境 | 多环境 Agent | 环境自带 | Apache-2.0 | 通用 Agent 补充 |

数据量以官方页面/论文为准；SWE-bench Lite 300 与 Multimodal 480 来自既有矩阵，未在本次官方页面逐条复核。EvoAgentBench 的 HuggingFace 卡片当前列的是 1,373 条（1,006 train + 367 test，含 OmniMath 五域），而 benchmark 代码/论文用 528/267 四域；这不是笔误，是版本差异，接入时必须 pin 版本并写清用的是哪一套。

## 许可与可得性

商用风险最高的是 RSIGym：CC BY-NC 4.0，非商业。RSI 如果做商业产品，不能把 RSIGym 的任务或衍生数据直接打包；可以读它的协议与 RSI-Index 设计，但不能复制数据。

Aider Polyglot 的许可最模糊：仓库没有整体 LICENSE，练习内容来自 Exercism，README 只说「in accordance with Exercism's open source licenses」。本次接入的 4 个 Python 练习已逐条核对到 Exercism Python track，该 track 为 MIT（版权 (c) 2021 Exercism），因此按 MIT 保留归属；其他语言与未核对的题目不要照此推断，再分发前仍要逐题核对。

SWE-bench、Terminal-Bench、BigCodeBench、LiveCodeBench、ReviewBench、RSIHub、EvoAgentBench 的许可相对清楚；但「代码许可」不等于「任务内容许可」，SWE-bench 的 issue/PR 文本还受原仓库许可约束，打包分发时要保留来源与许可。

RSIGym 还有一个评测语义问题：README 明说 final evaluations reuse tasks available during development。这意味着它的最终分数不是严格 sealed；用于 C3/C4 时要显式降级或另找 held-out。

## 对 RES-0 的建议

**v0（已完成）**：玩具任务 + BigCodeBench/0 单任务 smoke（最高 C1）+ BigCodeBench 18 条 split suite；再加 Aider Polyglot 仓收录的 4 条 Exercism Python runner case。18 条与 22 条 suite 的 anchor baseline 都与 candidate 同为 canonical code，candidate 又逐 case 独立，因此只能作 split/verifier harness smoke（C1），不能把 6/6→6/6 或 0/4→4/4 当作保留/迁移证据。另有 14 条 synthetic shared-change suite（6 gate / 6 anchor / 2 transfer）作为 C3 判定字段演示：同一个 candidate code 改动跨三个 split，anchor baseline 是 baseline 代码且包含大于 2^53 的整数，transfer 使用独立于 gate 的 `scaling` 任务族；fixture 用独立 lock 文件里的 `anchor_manifest_sha256` pin 锚点 case 的 `(case_id, split, family, test)` 序列，运行时重算，缺失/不等中止，baseline/candidate/receipt pin 不匹配则封顶 C1。verifier 在独立目录运行，文件 0444、目录 0555，并回读模式、做同 UID 有效写/删探针、每次 run 后重读内容与模式；这些措施只挡普通写/删，同 UID 候选仍可 chmod 后重写/删除，post-run 校验只能发现不能阻止。候选代码由 verifier 进程 import，能 monkeypatch 断言或伪造 unittest 摘要，因此该 suite 的 claim 封顶 C1。manifest 与只读保护都是局部机制，不是外部 attestation；独立性与来源字段仍由 fixture 声明，anchor 仍是方向性集合而非外部冻结 hold-out。它不放宽真实 BigCodeBench/Aider suite 的 C1 结论，也不是模型能力证据。玩具任务证明标准能拒绝 anchor 回归；真实 suite 证明 unittest 与四个 split 能跑通；candidate 都是人工 canonical，不是模型能力证据。

**v1 smoke（下一步）**：BigCodeBench 10-20 条 Hard 子集，或扩大 Aider Polyglot Python 的题量。baseline 用 stub/旧 skill，candidate 用 canonical solution/新 skill；跑 gate + anchor 两个 split；transfer 只在 v2 用 EvoAgentBench 等跨域任务接入。成本低，适合每次改动都跑。

**v1 gate（有模型/Agent 后）**：Terminal-Bench 2 的 50/19/20 split（照 RSIHub），或 SWE-bench Verified 的 20-50 条子集 + 另一组 repo 做 anchor。前者 split 干净，后者更贴近 repo 修 bug；两者都不要把公开测试叫 sealed。

**v2 transfer（C3）**：EvoAgentBench 四域 528/267。它的设计就是「训练侧能力迁移到 held-out 任务」，比拿另一个编码 benchmark 冒充 transfer 更合适；接入时 pin 528/267，不要用 HF 的 1,373 混算。

**v2 RSI-Index（预算化）**：RSIGym 的五域与 500 美元预算适合回答「研究 Agent 能不能在预算内改进系统」，但非商用许可与 dev 重用使其只能做内部研究或方向性结论，不能做对外商用 benchmark。

**不建议**：用 SWE-bench Verified 当 sealed；用 Aider Polyglot 做跨语言 transfer 的唯一证据；用 EvoAgentBench 的 HF 新版与论文旧版混算；用 RSIGym 的 RSI-Index 做商用排名。

## 已做与下一步

已做：`crates/rsi-eval-demo --real` 跑 BigCodeBench/0，baseline 函数桩 FAIL、candidate canonical solution PASS，C1；`--real-suite` 合并 BigCodeBench 18 条（12 gate + 6 anchor）与 Aider Polyglot 仓的 4 条 Exercism Python runner case，gate 0/12→12/12、anchor 6/6→6/6、transfer 槽位 0/4→4/4；报告在 anchor same-code、非共享 candidate 与同源 verifier 下封顶 C1；fixture 含逐 case 来源与混合许可（BigCodeBench Apache-2.0 + Exercism Python track MIT）。另有 `--shared-suite` 的 14 条 synthetic shared-change fixture（6 gate / 6 anchor / 2 transfer）：同一 candidate code 改动跨 split、anchor baseline 为 baseline 代码并含大整数、transfer 使用独立 `scaling` 任务族；gate 0/6→6/6、anchor 6/6→6/6、transfer 0/2→2/2，报告记录 digest/receipt、anchor manifest、verifier 只读保护、任务族与 provenance；由于候选代码与 verifier 同进程，claim 封顶 C1，只演示 C3 判定字段。manifest 只防未同步的 fixture 漂移，verifier 只读保护只是同 UID 文件系统约束且可被 chmod 绕过（post-run 校验只能发现），都不是外部 attestation 或 OS sandbox；它仍是 C3 判定机制演示，不是 C3 证据，独立性与 anchor 冻结状态由 fixture 声明，不是公共 benchmark 或模型能力证据，22 条真实 suite 仍为 C1 harness smoke。另有 `--isolated-suite` 的 14 条 synthetic isolated fixture（同样 6 gate / 6 anchor / 2 transfer，case 为 `function + args`，不存 expected）：父进程启动不 import candidate 的可信 runner，runner 在独立 session 里启动嵌套 `python3 -s -B` worker 并只中继一条 status 行；父进程只发送 function/args，用自己从 pinned inputs 与 reference 算出的 expected 比较，expected 不落盘也不进报告；gate 0/6→6/6、anchor 6/6→6/6、transfer 0/2→2/2，报 C3，记录由 pid 观测推导的 `verifier_execution`、`candidate_runs_in_verifier_process`、`process_topology`、`security_events`、`c3_qualifiers`、provenance digest 与 `c3_blockers`；gate 无可用测量时报 `UNSCORED`。重复或 candidate-shaped 结果行、超时、非 JSON 与拓扑不一致记 measurement failure，candidate 异常仍是普通 FAIL。它把「candidate 不能控制父进程结果通道」变成可运行机制，但仍是同 UID 本地进程隔离（可读写文件和使用网络）、fixture 声明独立性、inner worker 与 candidate 同进程（candidate 可写那一条被允许的 inner 结果行，但仓内没有 answer key）与合成方向性 anchor，不是 OS sandbox、外部 attestation、公共 benchmark 或模型能力证据；`--shared-suite` 仍为 C1。另有 `--selection-suite` 复用同一个 isolated evaluator 跑 4 个手写候选（候选 fixture 只存 `id`/`description`/`code`），得到 good C3、gate-only C2、harmful REJECT（大整数 anchor 回归）、placebo C0；运行前先按 lock 校验 fixture 的 anchor manifest、baseline、verifier receipt 与 provenance，候选以 `proposal_not_in_lock` 运行，candidate digest 只报告、不声称已被 lock pin。它只演示同一 evaluator 对多个手写候选的 grade 判别，不做排序、阈值、best-pick 或候选生成，不改变 isolated C3 的 `mechanism_demo` 定位，也不是模型能力或公共 benchmark 证据。另有 `--run-all` 一次跑完玩具 evaluator 的 4 个候选、22 条 real suite、14 条 shared suite、14 条 isolated suite 与 4 候选 selection，并可用 `--out` 原子写 `res0-demo-summary-1` summary（suite、case_count、claim_grade、decision、candidates、caveats、provenance）；它只汇总各 suite 已报告的结论，不重新评分或排序，summary 是 demo 汇总，不是公共 benchmark、模型能力或 selection policy 证据，isolated C3 仍是 `mechanism_demo`。另有 `--ledger`/`--history` 把每次运行的 suite 结果以 append-only JSONL 留档：`res0-ledger-2` 记录含 `run_id`、`created_at_unix`、`suite`、`case_count`、`claim_grade`、`decision`、`candidates`、`provenance` 与 `report_sha256`，`--run-all` 追加 toy/real/shared/isolated/selection 五条；`--history` 读回表格或 JSON。`run_id` 由报告 JSON、时间戳与每条记录唯一 `run_nonce`（纳秒时钟 + 进程内计数器）推导，同一报告在同一秒重复运行也会得到不同 id，不是随机数；`report_sha256` 只是本地完整性标签，不是签名或外部 attestation；summary 与 ledger 的 `provenance` 是自报本地元数据（rsi 版本、未经验证的编译期 `build_commit`、target、embedded fixture digest、与 suite 共用解释器的 python 版本），不是 attestation，`build_commit` 可能为 `unknown`，`fixture_digest` 只检测 fixture 内容漂移，不能据此证明记录由哪个二进制产生；账本本身是本地 demo 归档，不是公共 benchmark 或模型能力证据。另有 `--compare` 只读 ledger 做同 suite 的跨运行逐项比较：默认取每个 suite 最近的一对可比记录（可比性要求同 case_count、候选 id 集合、fixture digest 与 rsi 版本；找不到同 key 记录时把最后两条标 not comparable，而不是误报 improved/regressed），可用 `--suite` 限制单个 suite、`--from`/`--to`（`run_id` 前缀至少 4 位、必须成对，且 from 必须早于 to）指定两条记录；suite 级 diff `case_count`/`claim_grade`/`decision`，candidates 按 id 报 retained/added/removed；可比且已测量的轴上，grade rank 为 `C0 < C1 < C2 < C3 < C4`，`REJECT` 单独视为最差/特殊（任何 grade -> `REJECT` 是 regression，`REJECT` -> 任何 grade 是 improvement），任何 rank 下降或 `ACCEPT -> REJECT` 都是 regression；`UNSCORED` 是未测量而不是低于 C0 的等级，相关轴记 `not_measured` 并使比较不可比；`--fail-on-regression` 在存在 regression 或任一 not comparable 时退出 1（fail closed），默认退出 0，用法错误退出 2、数据错误退出 1。它只做逐项 diff，不引入总分、排名、加权或自动选优；ledger 记录可能来自 synthetic 或 real suite，不同 suite、case_count、候选集、fixture digest 或工具版本的记录不可比，比较不改变任何 suite 的 grade。

下一步建议按顺序：扩大 BigCodeBench Hard 或 Aider Polyglot 的题量；真正的 transfer 证据留给 EvoAgentBench 等跨域设置；再上 Terminal-Bench 2 的 50/19/20 split。前两步不需要模型，只验证评测器与 split；第三步需要 Harbor/Docker 与一个真实 Agent，才进入 M2 的 EvalContract 范围。

## 证据缺口

- SWE-bench Verified 的数据集页未明确写 license；仓库 MIT 不等于任务文本无额外限制。
- Aider Polyglot 的 225 与 Python 34/133 的关系需要按版本核对；仓库未给统一许可。
- EvoAgentBench 的 HF 1,373 与论文 528/267 的版本关系未在官方页面解释，需 pin commit/dataset revision。
- RSIGym 的 RSI-Index 细节、任务注册方式与服务依赖只在 README/论文摘要层核对，未跑通。
- RSIHub 的 sealed 任务是否真正不可见，取决于 Harbor 执行层与 allowlist；本文只核对 README 的 split 声明。
- 许可判断不是法律意见；商用前需要 owner/法务逐项确认。

## 相关

- [RES-0 RSI 评测标准 v0](../plans/2026-11-08-rsi-eval-standard-v0.md)
- [编码 Agent 评测与基准设计](2026-11-03-evaluation-benchmark-design.md)
- [RSI 递归之桥评估](2026-11-08-rsi-recursive-bridge.md)
- [验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)
- [M2 外部宿主与评测实施规格](../plans/2026-11-04-m2-host-eval-implementation.md)