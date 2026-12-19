# SRD 与前瞻学习：事后经验转事前预见的证据与 ORSI 边界

Type: survey
Status: current
Updated: 2026-11-04

一句话说明：拆解 Self-Retrospection Distillation（SRD）如何把交互后的轨迹经验蒸馏为交互前的前瞻预测，核对论文与代码证据，并判定它对 ORSI 的 RSI 闭环哪些机制可迁移、哪些必须拒绝。

## 0. 结论摘要

- 微信公众号文章只是二次摘要，真正可核的材料是 arXiv 2610.08077 与 `SalesforceAIResearch/SRD` 仓库；文章没有独立实验或额外证据。
- SRD 的核心不是“让 Agent 在推理时先预测陷阱”，而是把前瞻预测当作**训练时辅助目标**：教师看到完整轨迹、标准答案与错误标注，学生只看到题目与视角指令，学生把教师的后见分布蒸馏成自己的事前分布。
- 论文报告在 10 个工具集成推理与长时程智能体任务上，SRD 与 RLVR、OPSD、RLSD 互补；单点最大增益是 9B OPSD+SRD 在 AIME26 上的 52.92→77.08（+24.16pp），不是平均增益。
- 最有说服力的场景是奖励静默区：跨模型规模有 37% 到 98% 的 rollout 组奖励一致；2B 设置中 98% 组全失败，纯 RLVR 训练成功率 0.0%，同 rollout 预算加入 SRD 后训练成功率为 60.6%。
- Pitfall 通道是主配置；Knowledge 通道在消融中基本冗余，叠加后可能回退且更耗时。论文没有证明“知识型前瞻”普遍有用。
- 推理时显式生成前瞻的收益很小，且可能把错误预测条件化到整个 episode；这与训练时前瞻是两件事，不能混用。
- 对 ORSI 的裁决：**不实现 SRD，不做模型训练，不新增推理时前瞻步骤**。可迁移的是问题意识与诊断口径：事后轨迹是一等信号、Pitfall 优先、教训必须受预算与执行契约约束、评测要报告 uniform group 与 discordant pair；这些目前只作为候选，SRD 研究不因此改 M1/M2/M3 规格。
- 证据等级：论文数字是 paper-reported；仓库与代码结构是 code-confirmed；没有独立复现、没有种子与置信区间、没有 35B 的正文结果表，文章是 secondary。

## 1. 材料与身份

| 材料 | 身份 | 关键事实 |
|---|---|---|
| 微信公众号文章 | [Agent 自进化除了推理轨迹本身还需要什么？](https://mp.weixin.qq.com/s/oNXs8w2I5F5GbLzNjK26Cg)，公众号“AI论文补给站”，页面标注 10 月 25 日 | 只给论文题目、arXiv 链接与一段方法摘要；没有实验细节、基线数字或作者访谈，不能作为独立证据 |
| 论文 | Self-Retrospection Distillation: Turning Post-hoc Experiences into Prior Foresight，arXiv 2610.08077 | v1 2026-10-06，v2 2026-10-08，v3 2026-10-14；12 位作者；提出 prospective learning 与 SRD |
| 代码仓库 | [SalesforceAIResearch/SRD](https://github.com/SalesforceAIResearch/SRD) | Apache-2.0；默认分支 `main`；最近推送 2026-10-13；约 10.6 MB；README 覆盖 Qwen3.5-4B/9B/35B-A3B |
| 论文 HTML | [arxiv.org/html/2610.08077](https://arxiv.org/html/2610.08077) | 正文、附录、消融与机制分析的主要来源；抓取到约 20 万字符，末尾 F.5 之后被截断 |

- 文章标题用“Agent 自进化”作框架，论文本身是 **RLVR 训练方法**，不是 Agent runtime、工具编排或资产分发；两者的证据边界不同。
- 论文的作者列表以 Haoxiang Zhang、Qinglin Chen、Hiroaki Hayashi 开头，以 Chien-Sheng Wu 结尾；仓库组织是 SalesforceAIResearch。本文不把“Salesforce 出品”当作质量证明，只作为来源标记。
- 论文没有在抓取到的正文中给出独立 Limitations 小节；本文的红队条目来自正文、附录、表格与代码，不替作者补写意图。

## 2. 问题：RLVR 的奖励静默区

RLVR 用交互后的可验证标量奖励训练策略。对 GRPO 这类组相对方法，同一任务采样 G 条轨迹，组内奖励若全相同，优势为

```text
A(τ_i) = (r_i - mean(r)) / std(r) = 0
```

整组没有策略梯度信号，标准实现会丢弃该组并重采样。问题在于：这些轨迹并非没有信息。失败轨迹暴露了任务要求、接口契约与可规避的陷阱；成功轨迹暴露了所需知识与可行路径。标量奖励把整条轨迹压成一个数，组内无对比时连这个数也不产生梯度。

论文的测量：

- 跨模型规模，37% 到 98% 的 rollout 组奖励一致。
- RQ3 中可用预算占比从未超过 63%；被丢弃比例随能力呈 U 形，在四个规模上约为 98.0、39.1、37.0、41.3 个百分点。
- 686 组扫描中 47.2% 为 reward-uniform；其中全失败 24.6%，全成功 22.6%。
- 随策略增强，全零组从 98.0% 降到 13.4%，全一组从 0.0% 升到 27.9%；盲区从失败饱和转向成功饱和。
- 2B 设置中 98% 组全失败；纯 RLVR 训练成功率 0.0%，同 rollout 预算加入 SRD 后训练成功率 60.6%。

这些数字说明的是 **训练信号** 问题，不是评测准确率。ORSI 的 10 条任务池也会遇到类似现象：某条任务在所有 trial 上全过或全败时，它对 A/B 对比没有区分力；但 ORSI 的应对应是任务分层、flip rate、discordant pair 与 coverage，而不是引入 RL 训练。两者的共同点只是“均匀组不提供对比信号”，不是方法可直接移植。

## 3. 方法：prospective learning 与 SRD

### 3.1 前瞻学习的定义

给定任务 x 与环境上下文 e，交互前的前瞻分布是

```text
p_fore = π_θ(· | x, e)
```

交互完成后，后见条件分布是

```text
p_hind = π_θ(· | x, e, z_hind)
```

其中 `z_hind` 是完整轨迹、标准答案或参考解、错误标注等后见信息。前瞻学习最小化二者的差异：

```text
L_pro = E_{x, τ~π_θ}[ D(p_hind || p_fore) ]
```

关键点：它不直接优化动作分布，而是让模型在交互前内化“这条轨迹暴露了什么需求与陷阱”。这与 RLVR 的“把标量奖励回填到动作”不同，也与 OPSD 的“在后见条件下蒸馏动作分布”不同。

### 3.2 SRD 的轨迹级损失

对第 i 条轨迹，成功（r=1）取 Knowledge 视角，失败（r=0）取 Pitfall 视角。学生看到 `x, e, c_i`，教师额外看到 `f_i = (τ_i, y*, ε_i)`，其中 `y*` 是标准答案或参考解，`ε_i` 是适用时的错误标注。学生先采样一条前瞻序列 `z_fore`，教师不自己生成文本，而是在学生已生成的前缀上给出后见条件下的分布：

```text
L_SRD = E[ (1/G) Σ_i Σ_l D(
    π_θ(· | x, e, f_i, z_fore_{<l})
    ||
    π_θ(· | x, e, z_fore_{<l})
) ]
```

教师分支停止梯度，损失用广义 Jensen-Shannon 散度；主实验 λ=0.01，把 SRD 作为辅助项加到 GRPO/OPSD/RLSD 上。SRD 不是替代目标，而是附加信号。

### 3.3 Knowledge 与 Pitfall

- Knowledge：预测交互中可能需要用到的知识；学生提示只给题目，要求输出 `[Knowledge/Rule]` 与 `[Details/Examples]`，1 到 3 个块。
- Pitfall：预测交互中可能遇到的失败模式；要求输出 `[Error]`、`[Rule]`、`[Example]`，1 到 3 个块。
- 教师提示注入真实失败尝试或正确信息；学生提示明确“只看题目，不看尝试与答案”。
- 结构化约束禁止输出最终答案、选项、完整解法或逐步 roadmap；这使前瞻成为可迁移的规则/陷阱块，而不是答案泄漏。

主实验只蒸馏 Pitfall。消融显示 Knowledge 在 Pitfall 之上基本没有额外收益，且是唯一低于基线的设置（4B AMO 下降约 4pp，9B AIME26 62.92 低于无 SRD 的 65.42）；Knowledge 通道的训练散度基本平坦，Pitfall 通道下降约 30% 到 47%。这支持“Pitfall 优先”，但不证明 Knowledge 普遍无用；论文只在它的任务与教师设置下测试。

### 3.4 训练时与推理时

SRD 的前瞻只作为训练目标，推理时不需要显式生成。论文的 RQ5 专门测试了推理时显式前瞻：四个 checkpoint 中只有一个提升 5.00pp，其余变化约为 2、3、11 个 rollout（共 800），基本可视为无变化。F.3 的 ALFWorld 案例更严重：模型预见到“两件物品会有容量问题”，却把限制错误归因于目的地（armchair 能否放两张卡），真实限制在智能体（一次只能拿一件）；一旦在推理时先说出来，错误前瞻会条件化整个 episode。

这与“把经验检索进 prompt”不是同一机制。检索已验证的 pitfall 文本可能在任务前提醒模型；模型自己生成前瞻则是另一个会引入错误条件化的动作。论文只否定了后者在它的设置下的收益，没有否定前者。

### 3.5 代码对应

仓库 `examples/SRD/sdpo.py` 的 group reward 实现可见：

- `_BLIND_PREDICT_SYSTEM` 与 `_PITFALL_PREDICT_SYSTEM` 对应 Knowledge/Pitfall 学生提示。
- `--sdpo-skill-source` 取 `correct | incorrect | all | env_feedback`，决定哪些 trace 生成 skill。
- `blind-correct`、`pitfall-condense`、`both`、`both-blind` 等模式对应 Knowledge/Pitfall 分支。
- 教师信号在 SGLang 路径写入 `sample.opd_reverse_kl`，在 Megatron 路径只写 `sdpo_teacher_prompt_tokens`，由训练侧 `opd.py` 前向并计算 KL。
- JSD 在代码中是标准等权 JSD（β=0.5），top-k 约 100/128，教师用 EMA self-teacher，更新率 0.05/step。
- 仓库入口 `examples/SRD/enroot-run-sdpo-react.sh`，镜像 `radixark/miles:v0.1.0-cu12`，依赖 Megatron-LM、SGLang、Ray，推荐 8×H200。

代码确认的是方法组件与工程路径，不是论文表格的独立复现；抓取到的 README 没有给出一键复现论文 10 任务表的命令，这不等于仓库不可能复现。

## 4. 实验与结果

### 4.1 设置

- 模型：Qwen3.5-4B-Thinking、Qwen3.5-9B-Thinking；README 另列 35B-A3B，但抓取到的论文正文没有 35B 的独立结果表。
- 任务：Math（AIME 2024、AIME 2026、AMO-Bench）、Code（LiveCodeBench-v6、OJBench）、Search（HotpotQA、2WikiMultiHopQA、BrowseComp-Plus）、Agentic（ALFWorld、WebShop），共 10 个。
- 训练数据：DAPO-Math-17K、LCB stdin 划分、Search-R1 配方、ALFWorld/WebShop 标准训练划分；评测 avg@8。
- 每步 16 prompts × 8 rollouts = 128 条轨迹；8×H200；Adam，学习率 1e-6，warmup 10 iter，weight decay 0.1；单轮最大 8,192 tokens，foresight 最大 2,048 tokens，最多 8 次工具调用。
- 基线：Vanilla、GRPO、OPSD、RLSD；每个基线再加 +SRD。

### 4.2 主要结果

下表只列代表性类别平均，不是全部任务；所有数字来自论文表 1 与正文，未独立复现。

| 规模 | 方法 | Math | Code | Search | ALFWorld | WebShop |
|---|---|---|---:|---:|---:|---:|---:|
| 4B | GRPO | 46.22 | 36.85 | 48.29 | 67.75 | 77.21 |
| 4B | GRPO+SRD | 56.25 (+10.03) | 45.18 (+8.33) | 56.34 (+8.05) | 71.00 (+3.25) | 83.13 (+5.92) |
| 4B | OPSD | 41.81 | 31.68 | 42.62 | 52.88 | 85.90 |
| 4B | OPSD+SRD | 48.11 (+6.30) | 37.52 (+5.84) | 52.85 (+10.23) | 66.62 (+13.74) | 87.46 (+1.56) |
| 9B | OPSD | 39.70 | 36.85 | 47.93 | 73.88 | 91.76 |
| 9B | OPSD+SRD | 56.92 (+17.22) | 42.46 (+5.61) | 58.24 (+10.31) | 77.13 (+3.25) | 88.15 (-3.61) |
| 9B | GRPO | 55.06 | 47.43 | 54.99 | 77.13 | 78.06 |
| 9B | GRPO+SRD | 64.61 (+9.55) | 49.65 (+2.22) | 57.43 (+2.44) | 78.25 (+1.12) | 84.18 (+6.12) |
| 9B | RLSD | 52.78 | 41.48 | 54.31 | 66.25 | 90.95 |
| 9B | RLSD+SRD | 59.67 (+6.89) | 45.03 (+3.55) | 56.79 (+2.48) | 77.25 (+11.00) | 91.12 (+0.17) |

- 摘要的最大增益 24.2pp 来自 9B OPSD+SRD 的 AIME26：52.92→77.08（+24.16）；这是单点，不是类别平均。
- 主表唯一明确回退是 9B OPSD 的 WebShop：91.76→88.15（-3.61）。
- 4B GRPO+SRD 的 AIME24 +7.09、AIME26 +16.25、AMO +6.75；OJBench +8.12；BrowseComp-Plus +9.52。
- 9B RLSD+SRD 的 ALFWorld +11.00；4B OPSD+SRD 的 ALFWorld +13.74；增益并不均匀。
- 纯 OPSD 在 9B 不稳定：HotpotQA 62.38 低于 Vanilla 67.88（-5.50），2Wiki 55.87 低于 59.63（-3.76），LCB-v6 53.57 低于 55.75（-2.18）；加入 SRD 后分别高于未训练策略 10.75、11.75、8.54。SRD 在这里更像“修复宿主目标的退化”，不只是额外提升。

### 4.3 消融

- Pitfall vs Knowledge：4B hindsight 前缀下，无 SRD 63.75，+Pitfall 67.08，+Pitfall+Knowledge 67.50；9B 分别为 77.50、84.17、80.42。Pitfall 是主配置；Knowledge 的增益不稳定，且更耗时。
- λ：1.0、0.1、0.01、0.001 的聚合列几乎持平（64.2、64.2、63.7、63.5），但领域间此消彼长；λ=0.01 是跨 Math/Code/Search 的平衡选择，不是逐领域最优。
- 计算：4B/9B 每步约 197 到 279 秒；rollout 占一步的 78% 到 87%；Knowledge 通道的额外 rollout 成本有实际影响。
- 机制：GRPO+SRD 相对 GRPO 的连接性叙述 +8.64 个期望 token/rollout，计划性语言 +3.70，数学符号 -6.69，数字 -4.12；工具调用 2,888 对 2,243，assistant 轮数中位数 4 对 3。不是全局变啰嗦，而是把固定预算从行内计算转向描述问题与计划。
- 更新方向：GRPO 步长 0.39→0.86（同轴延伸 + 新方向），OPSD 步长 1.97→0.57（近似同轴收缩，E_S≈0.28S）；cos(A,E)=0.814，cos(S,E_S)=0.980，cos(A,S)=-0.783。SRD 对稀疏 RL 是 dense signal，对已密集的自蒸馏更像 anchor。

### 4.4 推理时前瞻

RQ5 的四个 checkpoint 中只有一个提升 5.00pp，其余约为 2、3、11 个 rollout（共 800），基本无变化；F.3 的错误归因案例说明，推理时前瞻一旦说错，会条件化后续所有动作。作者的解释是：训练时错误前瞻可以被后续更新纠正，推理时不能。

这个结论对 ORSI 很重要：不要把“训练时前瞻有效”误读成“推理时先让 Agent 预测陷阱有效”。两者是不同干预，后者需要单独 A/B。

## 5. 证据等级与红队

### 5.1 证据等级

| 结论 | 来源 | 等级 |
|---|---|---|
| 文章只给摘要级介绍 | 微信公众号页面 | secondary；无独立事实 |
| SRD 目标、Knowledge/Pitfall、λ=0.01、10 任务与主要数字 | arXiv 2610.08077 正文与附录 | paper-reported；未独立复现 |
| 仓库存在、Apache-2.0、入口脚本、Qwen3.5 规模 | GitHub 仓库元数据与 README | code-confirmed |
| `sdpo.py` 的 skill-KD 分支、JSD、top-k、EMA teacher | 仓库源码静态阅读 | code-confirmed；不等于论文表格复现 |
| 论文数字可直接用于 ORSI 效果声明 | 无 | 不成立；ORSI 未跑该训练 |

### 5.2 红队条目

- **单点最大增益不是平均增益。** 24.2pp 是 9B OPSD+SRD 的 AIME26 单格；类别平均与多数任务远低于此。任何转述都必须带“单点”与“该设置”。
- **没有独立复现、种子与置信区间。** 论文没有报告多 seed 方差、显著性检验或独立实验室复现；表格差异可能包含训练噪声。仓库提供代码不等于结果可复现。
- **Knowledge 通道的证据不利。** 在 Pitfall 上叠加 Knowledge 基本无收益，4B AMO 下降约 4pp，9B AIME26 低于无 SRD；且更耗时。论文自己选择 Pitfall-only，说明“知识型前瞻”不是稳定增益。
- **λ 不是越大越好。** 聚合列几乎持平，领域间此消彼长；λ=0.01 是平衡选择，不是最优。把它当成“SRD 权重 0.01 普适”是误读。
- **推理时前瞻收益很小且可能有害。** RQ5 四个 checkpoint 只有一个 +5.00pp，其余基本无变化；F.3 的错误归因会把整个 episode 条件化到错误方向。训练时前瞻不能外推为推理时步骤。
- **教师有金标与错误标注，学生没有。** 教师看到 `τ, y*, ε`，学生只看题目；这是一种特权信息蒸馏。ORSI 在运行时可用的后见信息通常没有金标，不能假设同样有效。
- **F.3 的 hindsight 也会过度概括。** 第一条 hindsight 建议“遍历所有容器”，在 8 步预算下不可能；说明即使有后见信息，教训也必须受预算与执行契约约束。这对 ORSI 的 Diagnosis/Experience 是直接警告，不是采纳理由。
- **29.9% 是词法代理，不是正确率。** “hindsight-only 29.9%”只说明前瞻提到了接口信息，不说明建议正确或可执行；论文没有盲人标注。
- **论文没有独立 Limitations 小节。** 抓取到的正文在 F.4 后截断；35B 专项表、完整 RQ 表、训练稳定性、伦理声明未出现在可见文本。不能把“没看到”当成“没有”。
- **基准污染未审计。** AIME、LiveCodeBench、HotpotQA 等公开基准存在训练数据重叠与污染风险；论文使用 held-out 与格式/OOD 偏移测试，但没有做 8-gram/canary 污染审计。
- **模型与任务范围窄。** Qwen3.5 4B/9B（README 另提 35B-A3B），10 个任务，单节点 8×H200；不能外推到其他模型家族、编码 Agent runtime 或跨宿主。
- **安全与公平未验证。** 即使论文有伦理声明，也不改变已验证事实：自蒸馏可能放大基座模型、训练数据或反馈中的错误与偏差；基准提升不等于部署安全。
- **“Agent 自进化”是文章框架，不是论文结论。** 论文证明的是 RLVR 训练中的辅助目标，不是 Agent 在运行时自我修改、资产采用或跨任务迁移。

### 5.3 什么会推翻本文的裁决

- 独立实验室在 ORSI 式 runtime 上复现“检索 pitfall 文本”带来的 pass^k 增益，且无有害条件化；这会支持 E-SRD-1，而不是 SRD 训练。
- 多 seed、预注册的复现显示 24.2pp 不是噪声，且增益在 coding-agent 任务上成立；这会提高论文的证据等级，但仍不改变 ORSI 不做模型训练的边界。
- 证明文本级 foresight 与权重级 foresight 在 ORSI 任务上等价；这会挑战“不可迁移”的判断，但需要机制级证据，不是平均分。

## 6. 与 ORSI 的关系

### 6.1 范围边界

ORSI 的产品边界明确写着“不做模型训练、权重与推理服务”。SRD 是 **权重级训练方法**：它改变策略参数，使模型在交互前的前瞻分布靠近后见教师。ORSI 的 M3 是 runtime/asset 闭环：FailureCase、Diagnosis、Proposal、EvalContract、Attribution、Gate、Apply、Monitor、Consolidate、Rollback，改的是资产与配置，不是权重。

因此：

- 直接实现 SRD 会越过 ORSI 的产品边界，也会把“模型能力提升”与“Agent runtime 的 RSI 效果”混为一谈。
- 把 SRD 的“前瞻”存成一段文本再检索，不是同一个机制；文本检索的效果需要独立实验，不能借用论文的 24.2pp。
- ORSI 的 M3 不应新增 `ForesightRecord` 或“推理前预测陷阱”步骤；这会增加一个未被验证的推理阶段，且论文的 RQ5 已给出负面信号。

### 6.2 可迁移的设计原则

| 原则 | 论文证据 | ORSI 对应 | 本轮状态 |
|---|---|---|---|
| 事后轨迹是一等学习信号，不只看标量结果 | 全失败/全成功组仍可提供 Knowledge/Pitfall 监督 | FailureCase/Diagnosis 已把失败轨迹当证据；不需要新对象 | 保持 |
| Pitfall 优先于泛化 Knowledge | Pitfall-only 更稳、更省；Knowledge 冗余且可能回退 | ExperienceRecord 已有 `polarity` 与 `conditions/contraindications`；负经验准入仍从严 | 保持，不新增对象 |
| 教训必须受预算与执行契约约束 | F.3 的“遍历所有容器”在 8 步预算下不可行 | FailureCase/Diagnosis 候选增加 `budget_context`；Diagnosis 候选增加 `execution_contract` | 候选，未改规格 |
| 训练时前瞻不等于推理时前瞻 | RQ5 显式前瞻基本无收益；F.3 错误条件化 | 不新增推理时前瞻步骤；检索已验证经验是另一条待测路径 | 拒绝推理时前瞻 |
| 评测要报告均匀组与不一致对 | 37%-98% 组奖励一致；均匀组不提供对比 | EvalReport 候选增加 `uniform_group_rate` 与 `discordant_pairs` | 候选，未改规格 |

### 6.3 ORSI 对象映射

- `ExperienceRecord`：已有 `cue`、`lesson`、`evidence_refs`、`counterevidence_refs`、`scope`、`owner`、`conditions/contraindications`、`polarity`、`authority`、`content_hash`。Pitfall/Knowledge 可以映射为 `polarity` 与 `conditions` 的组合，不需要新对象。
- `Diagnosis`：已有 `category/secondary`、`fault_domain`、`mechanism`、`causal_role`、`evidence_refs(E0-E4)`、`missing_data`、四轴 confidence、`disposition`。`execution_contract` 是候选 `fault_domain` 值；它描述“题面无法推断、只能从动作反馈发现的接口/携带/预算约束”。
- `FailureCase`：已有 `deviation_kind`、`symptom`、`signal_source`、`capture_status`、`cooccurrence`。`budget_context` 是候选字段，记录 max steps/tokens/wall 与已消耗预算；没有它，诊断容易给出预算不可行的建议。
- `EvalReport`：已有 `per_trial`、`per_task`、`aggregate`、`reliability`、`validity`、`multiplicity`。`uniform_group_rate`（每任务全过/全败 trial 组比例）与 `discordant_pairs`（B0/B1 不一致的配对任务数）是候选报告字段；它们不改变 `decision`，只帮助判断有效 n。
- `ProposalHypothesis`：不新增“foresight”字段；前瞻是训练目标，不是提案输入。提案的 `falsifier` 与 `predicted_effect` 已足够。
- `Monitor`：不把 foresight divergence 当在线信号；论文没有验证它作为监控指标。

候选规格更新的最小集：

| 对象 | 候选字段或值 | 用途 | 状态 |
|---|---|---|---|
| FailureCase | `budget_context`（max steps/tokens/wall 与已消耗） | 诊断时过滤预算不可行的建议 | 未改规格 |
| Diagnosis | `fault_domain=execution_contract` | 区分题面可推断的算法错误与只能从动作反馈发现的接口/携带/预算约束 | 未改规格 |
| EvalReport | `uniform_group_rate` | 每任务全过/全败 trial 组比例，判断任务是否有区分力 | 未改规格 |
| EvalReport | `discordant_pairs` | B0/B1 不一致的配对任务数，直接决定有效 n | 未改规格 |

这些字段都应先作为报告诊断，不作为 Gate 硬门；只有 E-SRD-4 证明它们能预测无区分力任务后，才考虑进入 M2 的 EvalContract/EvalReport 契约。

### 6.4 不可迁移或不应采用

- 模型训练、权重更新、RLVR/GRPO/OPSD/RLSD 的算法实现；这些不在 ORSI 范围。
- 把论文的 24.2pp、37%-98%、60.6% 当作 ORSI runtime 的效果证据；它们是训练设置下的数字。
- 推理时让模型先生成 Knowledge/Pitfall 再执行任务；RQ5 与 F.3 给出负面信号。
- 因为失败轨迹可蒸馏，就放宽 ORSI 的负经验准入；论文的教师有金标与多种失败样本，ORSI 运行时通常没有。
- 把 `ForesightRecord` 加进 M3 schema；它会与 `ExperienceRecord` 重复，并把权重级机制误表示为文本资产。

## 7. 可证伪实验建议

这些实验只属于 ORSI 的 P1 方向性范围，不产生 EffectClaim，不做模型训练。

| 实验 | 问题 | 设计 | 通过或停止 |
|---|---|---|---|
| E-SRD-1 | 检索已验证 pitfall 是否提升任务表现 | 10 条池，B0 无检索，B1 注入 3 条 pitfall；预注册 pass^k、token 成本、有害条件化计数 | 若 pass^k 无提升或有害条件化增加，停止该功能 |
| E-SRD-2 | Pitfall 是否优于 Knowledge | 同池，B1 注入 pitfall，B2 注入 knowledge；同预算、同检索位 | 若 Knowledge 稳定更好，改写优先级；否则保持 pitfall 优先 |
| E-SRD-3 | 预算感知诊断是否减少过度概括 | 在 FailureCase 加 `budget_context`，诊断时过滤超出预算的建议；人工评适用率 | 若适用率不升或诊断成本过高，搁置 |
| E-SRD-4 | 10 条池是否有足够对比信号 | 对现有 run 计算每任务 all-pass/all-fail 与 discordant pairs | 若超过 60% 任务均匀，池不合格，先换任务 |

- 所有实验必须先写预注册的通过/停止条件、任务池 digest、预算与判分规则。
- 不允许用 replay 增 n，不允许用 10 条池写统计显著，不允许把 SRD 论文数字当 ORSI 基线。
- 若 E-SRD-1 与 E-SRD-2 都失败，ORSI 的 Experience 检索仍可保留“诊断/审计”用途，但不得声称行为提升。

## 8. 对 ORSI 的裁决

- M1/M2/M3/M4 均不实现 SRD；不引入模型训练、权重更新或 RLVR/GRPO/OPSD/RLSD。
- 不新增推理时“先预测 Knowledge/Pitfall 再执行”的步骤；若未来要做，必须先有 E-SRD-1 的正结果。
- 不新增 `ForesightRecord`；Pitfall/Knowledge 由 `ExperienceRecord` 的 `polarity`、`conditions/contraindications` 与 `evidence_refs` 承载。
- `budget_context`、`execution_contract`、`uniform_group_rate`、`discordant_pairs` 只作为候选规格更新；本文不因 SRD 改 M2/M3 契约，等实验或下一轮 spec 修订。
- 本文不改变 ORSI 的 P0 顺序（M0 → M1 → M2 → M3）、M2 的 10 条池或 M3 的 M3a/M3b 边界。
- 如果未来把 SRD 作为研究参考，最合适的位置是 M4 的跨宿主/训练研究，而不是 M3 的本地 RSI 闭环。

## 9. 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| 文章标题、公众号、日期与摘要级内容 | [微信公众号文章](https://mp.weixin.qq.com/s/oNXs8w2I5F5GbLzNjK26Cg) | secondary |
| 论文标题、作者、版本、摘要与主要数字 | [arXiv abs](https://arxiv.org/abs/2610.08077)、[arXiv HTML](https://arxiv.org/html/2610.08077) | paper-reported |
| 方法公式、Knowledge/Pitfall、λ、消融、机制分析 | arXiv HTML 正文与附录 | paper-reported |
| 仓库、许可证、入口、依赖与规模 | [SalesforceAIResearch/SRD](https://github.com/SalesforceAIResearch/SRD) | code-confirmed |
| `sdpo.py` 的 skill-KD 分支、JSD、top-k、EMA teacher | [examples/SRD/sdpo.py](https://raw.githubusercontent.com/SalesforceAIResearch/SRD/main/examples/SRD/sdpo.py) | code-confirmed |
| ORSI 不做模型训练、M3 对象与边界 | [README](../../README.md)、[M3 规格](../plans/2026-11-04-m3-rsi-loop-implementation.md) | ORSI 文档 |
| 评测的 uniform/flip/coverage 口径 | [评测与基准设计](2026-11-03-evaluation-benchmark-design.md) | ORSI 文档 |
| Experience 的 polarity/准入规则 | [经验、技能与负迁移](2026-11-03-skill-experience-lifecycle.md) | ORSI 文档 |

## 10. 适用边界

- 本文只覆盖一篇论文、一个代码仓库与一篇公众号摘要；没有独立复现、没有多 seed、没有跨模型家族验证。
- 论文是训练时方法，不是 Agent runtime；ORSI 的 RSI 闭环是资产/配置层，两者的效果不可直接互换。
- 论文的 10 个任务、Qwen3.5 4B/9B、8×H200 与 avg@8 是其适用边界；35B-A3B 只在 README 出现，未在抓取到的正文结果表中确认。
- 文章标题的“Agent 自进化”是二次框架；本文只按论文证据讨论，不把它扩展为 runtime 自我修改或跨宿主迁移。
- 本文不构成对 SRD 的否定；它只否定“把 SRD 直接移植进 ORSI M1-M3”的路线。SRD 作为训练方法在其设置内是强结果，值得在 M4 或独立研究中继续跟踪。
- 参考仓库许可证是 Apache-2.0；论文、数据与模型权重可能有独立条款，本文只引用机制与公开数字，不复制代码或数据。