# RSI 递归之桥评估：可验证性预算与 ORSI 的递归度边界

Type: survey
Status: current
Updated: 2026-11-08

一句话说明：评估吕明《「RSI」递归之桥的第一性原理、机制谱系与工程边界》的框架与证据，回答哪些可直接用于 ORSI、哪些只是类比，以及 ORSI 当前处在哪个递归度。

## 结论

文章是一份机制导向的概念报告，不是控制实验：它自己写明没有控制实验、没有大规模复现、没有统一评测协议，引用的性能数字来自原作者在特定条件下的报告。它的价值在框架，不在证明。

最有用的三个概念是：三种自我改进形态与递归度 `d`；DNN 的四座桥与 RSI 的四重断桥；可验证性预算与影响半径的匹配规则。三者都能直接转成 ORSI 的设计检查项，而不需要接受文章的全部论断。

最需要警惕的三点：`d` 是风险预算，不是能力分数；文章的 E0-E4 证据阶梯与 ORSI 诊断已有的 E0-E4 同名不同义；文章依赖的 Harness 级综述未在 arXiv 检索到，按灰色文献处理，其「111 篇、绝大多数 d=0」统计不能当独立证据。

按文章定义，ORSI M3 的默认任务资产循环是 `d=0` 的有界自我改进，不是 `d≥1` 的递归自我改进：M3 可以改任务资产，但 EvalContract、VerifierSpec、JudgeSpec、Gate 与 ApprovalGrant 都在循环外。但 M3 有一条隐藏的 `d=1` 通道：诊断研究把诊断策略本身（symptom 词表、诊断 prompt、gold、judge 绑定与阈值）也当作可编辑资产；如果 M3 允许 Proposal 改这些，它就在改「产生下一次诊断/提案」的机制，递归度不再是 0。M4 只要 HandoffAcceptance 与验证器仍固定，也仍是 `d=0`。ORSI 可以把 RSI 作为项目目标与品牌，但 M3 的工程声明应写「bounded self-improvement」，不能写「recursive self-improvement」；诊断策略这条通道必须显式分类与加门。

建议的最小增量是五项：给 Proposal/Gate 加 `recursion_degree`；给 GatePre 加 `impact_radius` 与 `verification_budget` 的硬规则；给 EffectClaim 加 `claim_grade C0-C4`；把 `anchor_set` 定义为现有 sealed/confirmation 的复用而不是新池；把「诊断性改动」作为 M3.x 离线实验，不进入 M3.0。

## 文章与证据

文章标题为《「RSI」递归之桥的第一性原理、机制谱系与工程边界》，作者吕明，公众号「塔罗烩」，发布于 2026-10-24 13:08，正文约 3.1 万字。文章自述受 PrismShadow 团队的 RSI 综述启发，目标是解释「DNN 为什么能训练、Agent/Harness 自改进时这套结构还剩下多少」，并把 2026 年几份 RSI 综述、代表性方法与作者在客户现场的观察整理成「桥—断桥—修桥」的线索。

文章的结构是十五条：引言、RSI 三动作三形态一递归度、DNN 四座桥、RSI 四重失效、显性反馈、十一件借来的工具、九个设计维度、四阶递归、递归治理、造题、证据、自欺与坍缩、八个开放问题、边界与局限、结论。本文不逐节复述，只抽取对 ORSI 有决策价值的部分。

证据审计如下。`核验` 指本文实际读取了 arXiv 摘要或全文；`灰色` 指未找到可核验的一手来源；`作者转述` 指文章给出数字但本文未复算。

| 来源 | 核验 | 用途 |
|---|---|---|
| arXiv:2607.07663《Recursive Self-Improvement in AI》 | 摘要已核验；称覆盖 1,250 篇 2024-2026 论文 | 验证层级、失败模式、治理与测量缺口 |
| arXiv:2607.13104《Self-Improvements in Modern Agentic Systems》 | 摘要已核验；97 页综述 | 把改进写成 self-induced update operator |
| arXiv:2610.14625《From Existing Methods to New Research Ideas》 | 摘要已核验 | 九维分类、与深度学习概念对照 |
| arXiv:2505.22954《Darwin Gödel Machine》 | 摘要已核验；SWE-bench 20.0→50.0，Polyglot 14.2→30.7 | 开放式自修改与基准改进 |
| arXiv:2510.21614《Huxley-Gödel Machine》 | 全文已核验；SWE-Verified-60 56.7%，比 DGM 快 2.38 倍；Polyglot 30.5% | 匹配预算与 CMP |
| arXiv:2609.19526《SIFT》 | 全文已核验；Polyglot 35.1% 对 DGM 30.7%，224 CPU 小时、34.3 美元 | 选择与搜索效率 |
| arXiv:2609.08944《SkillAdam》 | 摘要已核验 | 优化器记忆与编辑预算 |
| arXiv:2609.24972《RRSI》 | 摘要已核验 | 退火编辑预算、critic、pruner |
| arXiv:2609.29803《SEEK》 | 摘要已核验 | 技能路由评测与回放门 |
| arXiv:2609.30861《SkillEvoReg》 | 摘要已核验 | dropout、结构增长控制、因果反例验证 |
| arXiv:2608.07449《SkillProx》 | 摘要已核验 | 单元审计、leave-one-out、验证门 |
| arXiv:2609.22086《Designer-RSI》 | 摘要已核验 | 程序性记忆、replay 接受 |
| arXiv:2601.22628《TTCS》 | 摘要已核验 | 课程合成与难度带 |
| arXiv:2609.05295《RISE》 | 摘要已核验 | 自外推教师与递归蒸馏 |
| arXiv:2510.04618《ACE》 | 摘要已核验 | 上下文演化、review/organize |
| arXiv:2507.19457《GEPA》 | 摘要已核验 | 反思式提示演化、Pareto |
| Harness-Level RSI 综述（Parallax Research, 2026-10-14） | 灰色：未在 arXiv 检索到 | 文章 d 统计与 111 篇数字的来源 |

文章对 HGM 与 SIFT 的数字与全文一致，DGM 的 20→50 与 14.2→30.7 也与摘要一致。这不等于数字可横向比较：文章自己也说这些数字来自原作者在特定条件下的报告，没有匹配预算、没有统一协议。本文沿用这个限定。

## 框架拆解

### 三种形态与递归度

文章把自我改进分成三种形态：自我修订（改动不保留）、持久改进（改动保留，但产生/判定改动的机制不变）、递归改进（改动保留，且产生/判定改动的机制也进入可编辑集合）。只有第三种算 `d≥1`。

`d=0` 时验证器站在循环外，可以是一条测试、一条业务规则或一位审核员；系统再怎么改都要过这一关。`d≥1` 时验证器自己也进了循环，可能被优化、被改写、被「教会」放行。文章另设「半递归」：产生改动的机制被改，判定改动的机制没改；半递归仍有外部锚。

这个区分的价值不在命名，而在权力边界：`d` 衡量的是「谁有权定义什么算好」，不是「改得多不多」。用它当风险预算表可以，用它当能力分数会高估安全性。

### U = R ∘ (F ∘ P)

文章把一轮改进写成 `U(At; D) = R(At, (F ∘ P)(At))`：`P` 生成候选改动，`F` 打分或写评语，`R` 决定保留或丢弃，`D` 是九个设计维度的取值。三个函数可以各自换材质：`P` 可以是语言模型写 diff，也可以是进化采样；`F` 可以是测试，也可以是 judge；`R` 可以是硬门，也可以是统计检验。

对 ORSI 的直接映射是：`P` 对应 Proposal/AssetRevision，`F` 对应 EvalReport/Verifier/Judge，`R` 对应 GateDecision/ApprovalGrant。ORSI 的结构已经覆盖这个回路；文章补的是「三个函数的材质必须与影响半径匹配」这一层。

### 四座桥与四重失效

文章把 DNN 的可训练性拆成四座桥：结构桥（计算图给定，负责归因）、传导桥（局部可微与链式法则，负责传导）、分布桥（i.i.d. 数据，负责泛化）、时间桥（BPTT，负责信用分配）。RSI 把这四座桥都拆掉：拓扑本身成了优化变量；离散编辑没有导数；任务分布是被构造的；延迟归因没有 BPTT。

| 桥 | DNN 形态 | RSI 的断法 | ORSI 的现状 |
|---|---|---|---|
| 结构桥 | 计算图 | 拓扑与接口成为优化变量，归因变成语义搜索 | 事件信封、typed capability、Plan/Step 提供部分结构；Agent 之间的自然语言边界仍不可归因 |
| 传导桥 | 链式法则 | 离散编辑没有局部导数，只有语义建议 | TraceEvent、first_deviation_seq、单变量消融提供经验传导；没有可复用的「文本雅可比」 |
| 分布桥 | i.i.d. 数据 | 任务分布被系统自己构造，验证集有偏且会被污染 | EvalContract、SplitManifest、sealed/confirmation 已覆盖大半；长尾与分布漂移仍靠人工 |
| 时间桥 | BPTT | 改动的影响延迟多轮出现，接受准则只看本轮 | 事件日志、Replay、Monitor 提供时间证据；没有延迟信用定价 |

文章的三个现实不确定性——语义模糊、真值不确定、特征稀疏——分别对应结构桥、传导桥、分布桥的断裂。这个映射是文章的概念贡献，不是实测结论；但它对 ORSI 的诊断分类有直接启发。

### 可验证性预算

文章提出「可验证性预算」：单位改动能够投入的、独立的、可信的验证资源，由验证器强度、验证集覆盖与验证成本决定。核心规则是：一个改动的影响半径不能超过它的可验证性预算；超过了就是赌博。

文章给出验证层级 V1-V6：形式化证明/类型检查、可执行测试/编译、环境观测/真实结果、人类评审、LLM-as-a-judge、内在自评。越往下覆盖越宽、信号越弱、越容易被伪造。这个层级与 ORSI 的 VerifierSpec/JudgeSpec/VQ 研究方向一致，但 ORSI 已有更细的仪器化字段，不需要新增一套 V1-V6 枚举；可以把它当作风险分级语言。

### 治理矩阵与三条分离

文章给出「影响半径 × 更新频率 × 最低验证」的治理矩阵：prompt/context 半径小、频率高、任务分数加小回放；memory 小到中；skill 中、批次级、hold-out 加回归；Harness code 大、版本级、编译加回归加影子回放；verifier/judge 最大、版本化、外部审计加人类授权。

文章还给出三条分离：分权（提议者、执行者、验证者分离）、分时（快中慢元四层频率不同）、分数据（训练、验证、锚集、审计集分离）。这三条与 ORSI 的四权分离（Proposal/Gate/Attribution/EffectClaim）和 Gate/Apply 两次人类动作高度重合，属于「已被 ORSI 采纳的原则」，不是新增项。

### 证据阶梯

文章提出 E0-E4：E0 demo 单例；E1 单轮基准增益；E2 匹配预算加保留率；E3 跨任务族迁移加独立验证；E4 改进速率的复利增长。文章自述目前多数工作停在 E1-E2，E4 尚未看到。

这里有一个必须处理的命名冲突：ORSI 诊断研究已经用 E0-E4 表示 EvidenceRef 的证据等级（E0 无 locator、E1 单次观察、E2 独立复现、E3 已执行单变量干预、E4 干预加 rollback 或人工 gold）。两者同名不同义，不能混用。本文建议把文章的阶梯改名为 `claim_grade C0-C4`，只用于「系统级 RSI 声明」，不用于诊断证据。

## 证据审计

文章的证据强度分三层。第一层是可核验的论文存在性与摘要结论：下表核验了 16 个 arXiv 来源，标题、作者、方法描述与主要数字基本一致。第二层是作者转述的具体性能数字：DGM、HGM、SIFT 的关键数字与全文一致，但文章没有复算，也没有匹配预算；它们只能作为「原作者报告」，不能作为独立证据。第三层是作者自己的推演：四座桥、可验证性预算、能力—可验证性剪刀差、复利缺口、E0-E4 阶梯；这些是概念框架，不是定理。

文章的自我限定值得肯定：它明确说没有控制实验、没有大规模复现、没有统一评测协议，HGM/SIFT/DGM 的数字横向不可直接比较，引用受综述检索截止日期限制。本文接受这些限定，不把文章的概念框架当成已验证的因果模型。

需要打折扣的地方有四处。第一，Harness 级综述未在 arXiv 检索到，文章关于「111 篇、绝大多数 d=0」的统计无法独立核验；`d` 的分类因此应视为作者与灰色报告的联合构造，不是领域共识。第二，「选择比生成更重要」是文章的核心判断，但它的证据主要是 HGM/SIFT 的搜索效率与作者的项目观察，没有固定生成器、只变接受准则的对照实验。第三，「可验证性预算」没有单位、没有估计方法、没有校准数据；它目前是一句工程箴言，不是可计算的预算。第四，「能力—可验证性剪刀差」被文章自己标为工作假设，不能当趋势定律。

文章内部也有一个张力：它一边说 `d≥1` 稀少、E4 证据缺失，一边用 `d` 作为分类主轴。两者并不矛盾，但读者容易把「递归度高」误读成「能力更强」。文章已经提醒「d 是风险预算」，本文建议 ORSI 在采用时把这句话写进字段定义，而不是只写在正文。

## 与 ORSI 的对照

| 文章概念 | ORSI 现有承载 | 判定 |
|---|---|---|
| 三种形态与 `d` | 无字段；M3 只有 Proposal/Asset 类型 | 缺口：需要 `recursion_degree` |
| `U=R∘(F∘P)` | M3 的 Observe→Diagnose→Propose→Evaluate→Attribute→Gate→Apply→Monitor→Consolidate→Rollback | 结构已覆盖 |
| 结构桥 | Event 信封、typed capability、Plan/Step、模块设计 | 部分覆盖；自然语言接口仍不可归因 |
| 传导桥 | TraceEvent、first_deviation_seq、单变量消融 | 部分覆盖；没有文本雅可比 |
| 分布桥 | EvalContract、SplitManifest、sealed/confirmation/transfer | 覆盖较好 |
| 时间桥 | Event log、Replay、Monitor、长时程续跑研究 | 部分覆盖；延迟信用未定价 |
| 验证层级 V1-V6 | VerifierSpec、JudgeSpec、VQ 报告 | 已覆盖且更细；不新增枚举 |
| 可验证性预算 | `risk.blast_radius`、预算字段、GatePre 人工门 | 缺口：没有「半径 ≤ 预算」硬规则 |
| 治理矩阵 | 风险等级 L0-L3、Gate/ApprovalGrant | 部分覆盖；没有频率上限矩阵 |
| E0-E4 证据阶梯 | 诊断 EvidenceRef E0-E4 | 冲突：同名不同义 |
| 锚集 anchor set | sealed、gold、confirmation、transfer split | 已覆盖；缺统一命名与覆盖度指标 |
| 选择比生成重要 | M3 Gate-first、GatePre/GateFinal、SelectionLedger | 已采纳为设计优先级 |
| 延迟信用 | Gate 只看本轮 effect；Monitor 只看窗口 | 缺口：诊断性改动没有合法路径 |
| 分权/分时/分数据 | 四权分离、Gate/Apply 两次动作、五分区 | 已覆盖 |

对照的结论是：ORSI 不需要重写 M3 的闭环，也不需要引入第二套 Eval/Gate。需要补的是四个「声明层」字段和一个「实验路径」：递归度、影响半径与验证预算、系统级 claim grade、anchor set 的统一定义；诊断性改动先做离线实验。

## ORSI 的递归度定位

按文章定义，M3 的默认任务资产循环是 `d=0`。M3 可以改 prompt、context、memory、skill、workflow、tool config 与 runtime policy；这些改动会影响任务执行，但 EvalContract、VerifierSpec、JudgeSpec、GateDecision、ApprovalGrant 都在循环外，判定权没有进入可编辑集合。M3 的 `TOOL_CONFIG`/`RuntimePolicy` 变更仍受 L3 人工门与固定 EvalContract 约束；它们是否构成 `d=1`，取决于是否改变未来 Proposal 的生成/选择机制，而不是取决于资产名字。

隐藏通道在诊断策略。[RSI 诊断研究](2026-11-03-rsi-diagnosis-attribution.md) 把 symptom 词表、诊断规则、诊断 prompt、gold 集、judge 绑定与阈值都定义为可版本化的资产，并让它们走与 Skill/Prompt 相同的 Apply/Monitor/Rollback 路径。如果 M3 允许 Proposal 修改这些，它就在改「产生下一次诊断与提案」的机制，按文章定义是 `d=1` 或半递归，而不是 `d=0`。M3 规格当前没有把这个通道单独标出来，也没有为它定义外部锚与人类元层授权；这是必须补的口径，不是文字问题。

`d=1` 需要改动「产生/选择改动」的机制本身：diagnoser 的策略、proposer 的生成规则、budget/selection policy、或者 Gate 的接受准则。ORSI M3 当前没有把这些全部作为可编辑资产；如果未来允许，必须同时引入外部锚、独立验证与人类元层授权，否则就是把判定权交给被判定者。

`d=2` 需要改动 verifier/judge/eval contract/Gate policy。M3 把 EvalContract、VerifierSpec、JudgeSpec 与 Gate policy 冻结在循环外，Proposal 不能改它们；这类改动应作为独立轨道，不进入 M3。M4 只要 HandoffAcceptance 与验证器仍固定，也仍是 `d=0`；如果 M4 允许 Agent 改 handoff 验收规则，则进入 `d=1`，需要单独 ADR。

这个定位有一个直接后果：ORSI 的 README 与 M3 规格可以继续把 RSI 作为项目目标，但工程声明要分层。M3 应写「bounded self-improvement」或「RSI d0 loop」；诊断策略通道一旦开放，M3 就是半递归，必须按 `d=1` 管制。`d≥1` 的全循环是后续轨道的目标，不能拿 M3 的 fixture 或单条真实任务去声称。品牌不等于证据。

## 建议的工程增量

### A. `recursion_degree`

在 `ProposalHypothesis` 与 `GateDecision` 增加 `recursion_degree`，取值 `d0`/`d1`/`d2`，默认 `d0`。定义必须写死：`d0` 只改任务资产，验证器与 Gate 固定；`d1` 改产生/选择改动的机制，验证器固定；`d2` 改验证器/judge/eval contract/Gate policy。GatePre 对 `d1` 强制外部锚与 L3 人工门；`d2` 在 M3 直接 `UnsupportedChangeClass`，不进入评测。诊断策略、diagnoser prompt、gold 集、judge 绑定与阈值必须显式归入 `d1`，不能因为资产名字是 Prompt/Skill 就按 `d0` 放行。

这条字段的成本低、收益高：它把「能不能改」从口头纪律变成可查询事实。建议与 M3.0 的 Proposal 字段冻结同批做。

### B. `impact_radius` 与 `verification_budget`

在 GatePre 增加 `impact_radius`（R0 任务局部、R1 任务族、R2 Harness/工具/运行时、R3 验证器/评测契约）与 `verification_budget`（独立验证器数量、可执行测试覆盖、anchor 覆盖、预算上限、人工评审小时）。规则是：`impact_radius` 高于预算允许的等级时，GatePre 返回 `VerificationBudgetExceeded`，不得进入 Evaluate。

这条规则把文章的「半径不能超过预算」变成机械门。它不要求新增仪器类型，只要求把现有 VerifierSpec/JudgeSpec/预算字段汇总成一个可比较的等级。建议先做配置表与负例，再决定是否进入 M3.0。

### C. `claim_grade C0-C4`

在 `EffectClaim` 与 `EvalReport` 增加 `claim_grade`，取 `C0`/`C1`/`C2`/`C3`/`C4`：C0 demo 单例；C1 单轮基准增益；C2 匹配预算加保留率；C3 跨任务族迁移加独立验证；C4 复利增长。M3 只允许 `C0`-`C2`；`C3` 需要独立 confirmation 与跨任务迁移；`C4` 在 M3 不可声明。

这条字段解决命名冲突，也解决「M3 完成」与「RSI 成立」的混淆。M3 的 fixture 最多 C0；单条真实任务最多 C1；P2/confirmation 最多 C2；C3 是 M3 之后的事。建议在 M3.0 词表中登记，不进入诊断 EvidenceRef。

### D. `anchor_set`

把文章说的 anchor set 定义为「不参与 proposal/diagnosis/selection、只参与验收的冻结任务集」，复用现有 sealed/confirmation/transfer，不新建第二个池。补一个 `anchor_coverage` 指标：anchor 任务数、与 train/gate 的 repo 重叠、难度带覆盖、最近一次人工确认日期。sealed 任务少时只能做 sanity/leak anchor，不能承担效应估计。

这条是对现有 split 的命名统一，不是新对象。建议与 M2 的 SplitManifest 同批改，不改 M3。

### E. 诊断性改动作为 M3.x 实验

文章指出一类改动：本轮不涨分，但让系统「下一次更可诊断」。M3 的 Gate 只看本轮 effect，这类改动会被拒绝。建议先做一个离线实验，不直接改 M3.0：在 ProposalHypothesis 增加 `change_intent=improvement|diagnostic`；diagnostic 改动不过效果门，只过可观测性门（新增可区分的失败类、日志/状态覆盖、replay 可归因）与回归门；不产生 EffectClaim，只产生 `DiagnosticValue` 观察。

实验规模建议 3-5 个真实失败、单变量、人工复核；如果诊断性改动能稳定预测后续修复收益，再考虑进入 M3.x。不要在没有对照的情况下把它写成「延迟信用」已解决。

### F. 四座桥作为诊断透镜，不新增状态机

文章的四座桥可以作为 Diagnosis 评审的检查表：结构断（接口/契约/归因）、传导断（信号不可回放/不可消融）、分布断（验证集不代表性/被污染）、时间断（延迟归因）。M3 已有 `fault_domain` 与 `mechanism`，不需要再加一套状态机；如果试点证明它能提高 root_cause 一致性，再加可选的 `bridge_break` 字段。

### G. 频率上限

文章治理矩阵的频率建议可以转成 M3 的策略默认值：prompt/context 每步或每轨迹、skill/memory 每批、Harness/工具每版本、验证器每季度或每次人工授权。M3 是单用户本地、无 daemon，不能执行实时频率；但 GatePre 可以检查「同一资产在窗口内的变更次数」，超过上限返回 `ChangeRateExceeded`。这条优先级低于 A-D，可与 MonitorPlan 同批做。

## 不建议采纳

- 不要把 `d` 当能力分数或排行榜指标；它只回答「判定权是否进入循环」，不回答「系统有多强」。
- 不要把文章的 E0-E4 直接搬进 ORSI；ORSI 诊断已有 E0-E4，系统级声明用 `claim_grade C0-C4`。
- 不要新建第二套 anchor/gate/eval；sealed/confirmation 已经是 anchor，缺的是命名与覆盖度。
- 不要在 M3 声称 C3/C4 或「复利」；M3 的证据最多到 C2。
- 不要把 HGM/SIFT/DGM 的数字当独立证据；它们是原作者报告，且没有匹配预算。
- 不要把「选择比生成更重要」写成因果定律；它是设计优先级，ORSI 应把它转成 Gate-first 的资源分配，而不是论文结论。
- 不要因为文章说 `d≥1` 危险就完全禁止；应把 `d1` 作为独立轨道，有外部锚与人类授权才开放。

## 开放问题

1. **匹配预算实验。** 固定基座、算力、探索次数，只变接受准则，测 gain/retention/transfer/cost/attribution 五元组；这是把「选择比生成重要」从判断变成证据的最小实验。
2. **诊断性改动的价值。** 诊断性改动能否预测后续修复收益？用 3-5 个失败做单变量对照，测「新增可区分失败类/日志覆盖」与「下一轮修复成功率」的相关性。
3. **可验证性预算的度量。** 如何把验证器强度、覆盖、成本、人工小时合成一个可比较的预算？是否需要按任务族校准？
4. **anchor set 的功效。** 10-20 条 anchor 在小样本下能承担什么结论？sealed 任务少时如何避免把 sanity 当效应？
5. **`d1` 的边界。** 改 diagnoser prompt 算 `d1` 还是 `d0`？改 proposal selection policy 但不动 verifier 算半递归还是 `d1`？需要一份可判定的变更分类表。
6. **M4 的递归度。** HandoffAcceptance 如果可被 Agent 修改，M4 是否进入 `d1`？这会影响 M4 的 Gate 设计。

## 相关

- [RSI 深度研究](2026-11-01-rsi-deep-dive.md)
- [RSI 诊断、归因与经验固化](2026-11-03-rsi-diagnosis-attribution.md)
- [验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)
- [编码 Agent 评测与基准设计](2026-11-03-evaluation-benchmark-design.md)
- [长时程续跑与压缩](2026-11-05-long-horizon-continuation.md)
- [记录与重放](2026-11-02-recording-replay-determinism.md)
- [M3 本地 RSI 闭环实施规格](../plans/2026-11-04-m3-rsi-loop-implementation.md)
- [ORSI 架构 v1](../plans/2026-11-01-orsi-architecture-v1.md)