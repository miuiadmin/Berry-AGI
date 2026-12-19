# Agent 工作流与 RSI 生态调研

Type: survey
Status: current
Updated: 2026-10-31

一句话说明：用 4 个分析 agent、4 个独立核验 agent 和 1 个综合 agent 研究四篇微信文章及其项目，并与已有的 Harness² 调研合并，判断哪些机制可作为 ORSI 的直接输入、哪些只是营销叙事。

## 问题

ORSI 正在决定 P0 的方法与边界。这批材料覆盖 spec-driven 工作流、Software Factory、无训练 RSI 与 harness 自我改进，需要回答：

1. 这些项目各自解决哪一层问题，彼此是什么关系？
2. 哪些机制有代码或论文证据，哪些只是文章声称？
3. ORSI 应吸收什么，必须与它们保持什么差异？
4. 下一步最小可执行动作是什么？

## 方法与来源

- 编排：Workflow 运行 9 个 agent。4 个分析 agent 各读一篇本地原文并只读克隆对应仓库；4 个核验 agent 独立重读原文、重新核对仓库事实，并尝试推翻分析；1 个综合 agent 合并四篇结果与已有的 [Harness² 深度调研](2026-10-31-harness2-survey.md)。
- 原文：微信页面会拦截直接抓取，五篇文章先落地为本地文本；分析与核验均以本地原文和仓库为准，不用二手转述。
- 仓库：分析阶段核对 stars、license、default_branch 与最新提交；需要看实现时浅克隆到 `/tmp/orsi-research/work/`，只读 README、docs 与关键源码，未运行仓库代码，未修改 ORSI 仓库。
- 材料：
  - [spec-superflow 文章](https://mp.weixin.qq.com/s/s-N8Ihf5aYkCCLZSBfNLvg) / [仓库](https://github.com/MageByte-Zero/spec-superflow)
  - [spec-kit 文章](https://mp.weixin.qq.com/s/RLypJtA5Ra256rvnlwCi7Q) / [仓库](https://github.com/github/spec-kit)
  - [Software Factory 文章](https://mp.weixin.qq.com/s/Ire7h9cVWtmAhw_fsGQsSQ) / [Symphony](https://github.com/openai/symphony)、[eve Software Factory Template](https://github.com/vercel-labs/eve-software-factory-template)
  - [RSIAgent 文章](https://mp.weixin.qq.com/s/_9nfkj5DSqeL4tsa7BP-bg) / [仓库](https://github.com/AetherLabsAI/RSIAgent) / [论文 arXiv:2609.15364](https://arxiv.org/abs/2609.15364)
  - Harness²：已有调研，不再重复分析。
- 运行规模：9 个 agent 全部完成，0 错误，约 170 万 subagent tokens、770 次工具调用。

## 结论

### 1. 总判断

五个项目各补 ORSI 的一层，不是五个竞品。Harness² 给方法论，RSIAgent 给评测纪律，spec-kit 给适配器抽象，spec-superflow 给证据与门禁，Software Factory 给生命周期与治理。错误做法是任选一个当产品模板；正确做法是按层吸收，并把这些系统当作轨迹来源与设计先例。

### 2. 项目速览

| 项目 | 类别 | 核心机制 | 证据强度 | 对 ORSI 的定位 |
|---|---|---|---|---|
| Harness² | 两层递归的 harness 优化研究管线 | Propose–Probe–Compose、八组件、EXPERIENCE 库、H0 重启 | 强（论文、代码、本地 demo） | 方法论蓝本 |
| RSIAgent | 无训练多智能体 RSI 研究系统 | Curriculum/Actor/Verifier、BRS 波次记忆、三态判定、冻结哈希、泄漏测试 | 中（协议强，主表口径受限） | 评测协议参考 |
| spec-kit | Agent 无关的 SDD 工具包与扩展生态 | 三入口、Markdown 产物契约、IntegrationBase、artifact inventory、catalog | 强（机制可核对，效果未证） | 适配器与资产组合参考 |
| spec-superflow | 单 Agent、单仓交付的 spec-first 工作流插件 | Direct/Planned、schema v2 plan、不可变 review、verified/accepted-risk、隔离上下文 | 强（机制可核对，效果未证） | Gate 与证据设计参考 |
| Software Factory（Symphony/eve/Warp/Anthropic） | 长期运行的软件生产生命周期与治理 | Work Item/Run/Workspace/Artifact、trust-at-dispatch、approval predicates、draft PR 上限 | 弱到中（生产数字多为公司自报） | 生命周期与治理参考 |

### 3. 跨项目主题

**规格与产物是意图契约。** spec-superflow 的 proposal/tasks/delta spec、spec-kit 的 spec/plan/tasks/constitution、Anthropic 的 intent/spec/plan/diff/review、Harness² 的 EXPERIENCE.md 是同一件事的不同粒度。ORSI 的 Proposal、Eval 报告与 Memory 也必须是可 diff、可哈希的文件，而不是聊天记录；但 ORSI 不应强制用户先写 spec。

**流程强度按风险分层。** spec-superflow 用 Direct/Planned 双入口，spec-kit 自认完整 SDD 对改错别字很重，Software Factory 用 Gate 决定 draft PR 或人工复核。四篇都承认流程有成本，但没有一篇给出分层阈值的实测。ORSI 的 L0–L3 应成为这种分层的显式实现，默认轻、按风险升级。

**任务生命周期必须越过 Agent 进程。** Software Factory 的判据是「Agent 退出后任务是否还在系统里」；Symphony 把 Issue、Run Attempt、Live Session、Workspace、Retry Entry 分开。ORSI 现在按 session/task 聚合轨迹，缺 Work Item、Run Attempt、Workspace、ArtifactRef 四层，会把一次会话误当一个任务，评测与归因不可重放。

**无训练 RSI 的共同形态。** RSIAgent 与 Harness² 都冻结模型权重，只改 harness 或记忆；前者用课程、执行、验证三角与波次记忆，后者用参考执行、双候选探针与组合。共同点是证据来自行为与结果对比，不是「改了很多资产」。反例同样重要：RSIAgent 主表只覆盖 41/82 与 19/67 个 RSI 条目，Harness² 的选择器会把 95 分候选换成 55 分——改进本身需要对照与披露。

**角色分权与裁判隔离。** RSIAgent 的 Verifier 看不到 Actor 私有记忆，并在 rollback mirror 上判定；eve 的 implementer 与 reviewer 用不同厂商模型、fresh session；Harness² 的编辑器、执行器、选择器分离。让产生方案的上下文去评审方案，会沿同一错误前提自洽。ORSI 的 Evaluator 必须只拿候选产物、任务与可观测证据，并优先用确定性检查。

**记忆与经验库需要写入权与证据门槛。** RSIAgent 的 Actor-owned learning、Harness² 的 EXPERIENCE.md、eve 的 factory brain 与 spec 工作流的文件状态，构成四种记忆模型。共识是写入必须有所有权和证据门槛；分歧在自由格式还是结构化、单租户还是跨任务库。ORSI 的 Memory 需要 provenance、去重、过期与迁移。

**证据链完整，但外部副作用回滚普遍缺失。** spec-superflow 的不可变 review range 与报告哈希、spec-kit 的 manifest 与 SHA-256、eve 的 artifact ID 约束与 trust-at-dispatch、RSIAgent 的冻结树哈希与 no writeback，拼出一条完整证据链；但没有一家覆盖资产应用后的外部副作用回滚，install/update 也普遍不是事务性的。

**平台能力普遍虚标。** spec-kit 用 IntegrationBase 渲染 43 个 integration，含 dsh 与 qodercli；spec-superflow 的平台数有 19、17、9 三套口径，hooks 只有 5 个平台 verified；Symphony 用 tracker adapter 隔离 provider 语义。平台数量不等于能力等价，ORSI 的 CapabilitySet 必须逐能力、逐事件面申报并附证据。

### 4. 证据质量：数字不能直接引用

spec-superflow 的 916 个测试是 release job 内的 `npm test`；tag 流水线跳过了 Build & Test、9 平台 smoke 与 Windows。文章称 `finish` 只对 verified 分支 merge，但代码只拒绝 accepted-risk，不要求 verified，且在 trunk 验证前就 merge。平台数在 README、GitHub description 与 AGENTS.md 中分别是 19、17、9，hooks 仅 5 个平台 verified。

spec-kit 文章引用的 38 integrations、157 extensions、33 presets 是官方文档首页的滞后数字；同仓 catalog 已是 43 条（含 none 与 generic，41 个真实 Agent）、185 个扩展、42 个 preset。文章称「2.x 之后最重要的变化」，但仓库 239 个 tag 从 v0.0.1 到 v1.2.5，没有 v2。artifact inventory 不包含 skills，也没有版本或内容哈希，不能直接映射 ORSI 的 Skill 资产。preset update 是破坏性 remove→add，bundle 安装失败只有 best-effort 删除。

Software Factory 的文章把 Vercel 生产系统与 eve 开源模板混在一起：artifact 交接与 draft PR 上限是模板能力，生产博客只说「人类控制每一次 merge」，没有 artifact 或 draft 表述。文章图示称 Symphony 的 Task 有 risk 与 acceptance criteria、Artifact 保存 spec/plan/diff/test/receipt，但 SPEC 的 Issue 模型没有这些字段，SPEC 也没有 Artifact 实体。Warp 的「Improver」与「每个改进 diff 先跑回归集」也超出官方原文。Vercel 的 25%–35% 合并 PR、超过 75% 关闭 issue 是公司自报，且生产与模板混用。

RSIAgent 的文章把「记忆更新权在验证 agent 手里」写错了：论文与代码是 Actor 独占写入，Verifier 只提供 grounded report，PASS 与 FAIL 都可触发学习。文章称「反超 GPT-6 Astra」只在 partial 指标成立；ALE binary 为 50.75，低于对方的 52.24。主表 OSWorld 82 个任务只有 41 个跑了 RSI，ALE 67 个任务只有 19 个，其余保留基线；主表还含选择性重试、checkpoint 与不同预算。OSWorld 与 ALE 的参考协议是 target-conditioned，四任务消融按「有改进」挑选 cohort，T065 的 0 到 100 还受日期澄清影响。可靠的是协议：角色隔离、PASS/FAIL/UNVERIFIED、冻结树哈希、no writeback、波次屏障、记忆提交闸门与泄漏测试。

Harness² 的证据以已有调研为准：三基准四配置有可核对增益，但工作与用户真实任务仍有距离；选择器会挑到更差交付物，经验库没有清理机制，成本没有统一费用表。

### 5. ORSI 的采纳清单

1. TraceEvent v0 扩为五层：Task 或 Work Item → Run Attempt → Session → Workspace → ArtifactRef；验收句写成「Agent 进程退出后任务仍可重放」。
2. Workspace 与 isolation 上下文：记录 target_root、target_branch、isolation_root、isolation_branch、review_base、change_relative_path；恢复时校验 git common dir、分支、物理路径并拒绝 symlink 穿越；目录名限制字符集并追加至少 64-bit hash。
3. Eval 证据包五元组：候选资产树 sha256、基线树 sha256、任务集版本、eval run id、环境指纹（head、command、env）；报告不可变，哈希变更必须带 confirm 与 reason 并留审计。
4. 判定词表 PASS / FAIL / UNVERIFIED / UNSCORED；基础设施错误不算失败也不算 0 分，单独记录并阻塞推进。
5. 裁判隔离：judge 只拿候选资产、任务输入与可观测证据；不拿提案理由、其他候选或目标 Agent 私有推理；确定性检查优先，LLM judge 用异构模型并记录版本。
6. 冻结、哈希、无写回：冻结资产与记忆目录并记 tree sha256，copy-in 到一次性 worktree 或容器，`host_writeback=false`，评测后复算；哈希变化即作废。
7. 波次屏障：并行候选从同一不可变 pre-wave 快照出发、互不可见；全部评测后按顺序串行应用到最新 canonical 资产；预算只在波次边界检查。
8. 失败回环：稳定 issue id，同一问题最多 3 次未解决进入人工裁决；一次 confirm 只授权一次后续评测；修复范围默认从上一次 head 连续。
9. 不可变评审锚点：记录 review_base 与 head，拒绝空 diff 与 HEAD~1 截断；报告必须是 overlay 内非 symlink 的非空普通文件并存 sha256；验证记录 head、command、env 指纹；采用 verified 或 accepted-risk 双结果，accepted-risk 需 confirm 与 reason 且不得自动合并。
10. Memory 与 EXPERIENCE schema：cue（情境形状）、lesson（点名组件）、evidence（edit rows：change、observed、verdict）、confidence；证据不足写 NO_ENTRY；manifest 增加 scope、owner、expires_at、supersedes、conditions；工作期草稿丢弃，只有完成的学习才提升。
11. 信任与审批：dispatch 或 apply 时从本地显式信任源盖章，不从模型可读内容推导；predicate 返回 not-applicable、user-approval、denied；无人值守只能产出 draft 级结果；TOOL_CONFIG 默认 L3。
12. 写工具 deny-by-default：枚举全部写操作，新增写工具默认禁止直到显式加入 allowlist；安全 eval 覆盖 prompt injection、no-direct-push、write-requires-approval、ship-gate。
13. 资产 manifest 与安装：六类资产（Skill、Prompt、Workflow、Memory、Eval、ToolConfig）带 version、targets、requires、provenance、content hash、eval refs；Apply 与 Uninstall 用内容哈希区分受管文件与用户手写，只删未修改文件；stage、validate、atomic swap、rollback，禁止半装。
14. CapabilitySet 与 SurfaceSpec：逐项声明 inject surfaces（skills、rules、hooks、MCP、subagents、memory）、event surfaces（hooks、SDK、JSONL、logs）、structured output、model override、multi-install、default target、always-on 预算、trust model；adapter 声明 secret env names，由宿主从子进程环境移除；矩阵每格附证据与版本，不报总数。
15. Workflow 资产：YAML front matter（输入、步骤、超时、模型）加 Markdown prompt body；严格变量 schema，未知变量失败；热加载保留 last-known-good；可执行 step 单列一类 primitive，走独立 trust prompt 与沙箱。
16. Artifact inventory 与组合栈：layer（core、preset、extension、project override）、source id、preset id、strategy（replace、wrap、prepend、append）、active、hidden、version、content hash；能回答「这条技能最终来自哪一层、被谁覆盖」。
17. Catalog 两级信任：discovery-only 与 install-allowed；pin version 与 sha256 并记 provenance；第三方 extension、adapter、workflow step 是可执行代码，必须 trust prompt、沙箱与最小权限，默认不自动应用。
18. 条件激活与自举：只有项目内存在 ORSI 状态文件才注入 SessionStart，普通会话静默；ORSI 自身的 CLAUDE.md、skills、hooks 每次变更跑 eval，事故转 eval。

### 6. ORSI 的差异化

- **定位**：ORSI 是改进层，不是交付层或编排层。不接管 work item，不调度 run，不创建 workspace，不做 spec-first 方法论；Factory 的产出是 PR，ORSI 的产出是可评测、可回滚、可跨 Agent 迁移的资产。
- **改进来源**：ORSI 从真实轨迹 Observe → Diagnose → Propose；spec-superflow 与 spec-kit 的改进由作者手写 skill/preset/extension，Warp 的 observer 是厂商内部闭环，RSIAgent 与 Harness² 是研究管线。
- **资产语义**：ORSI Artifact 是 Skill、Prompt、Workflow、Memory、Eval、ToolConfig，带 manifest、version、targets、provenance；spec-kit 的 artifact 是 command/template/script/hook，eve 的 handoff artifact 是研究文档，Symphony 没有 Artifact 实体。
- **跨 Agent**：spec-superflow 是静态 skills/rules，spec-kit 只有一个默认 integration，Symphony 绑 Codex app-server，eve 绑 Vercel/eve；ORSI 要多 Agent 并存、同一资产多目标注入并逐能力降级。
- **评测对象**：ORSI 评用户任务上的资产变更；spec-superflow 的 916 测试是发布正确性，spec-kit 的 analyze 与 converge 只查一致性，Vercel 与 Warp 的分数是公司自报或配置回归。
- **治理默认**：ORSI 本地优先、默认 L2、可回滚、可审计；Factory 的信任依赖签名 webhook 或云身份，Warp 是厂商控制面，RSIAgent 与 Harness² 没有人工 Gate。
- **指标**：ORSI 看人工接受率、返工率、一次通过率、成本与时延；不看提案数量、PR 吞吐、benchmark 绝对分或星数。
- **Core 更薄**：spec-superflow 的 schema v2、receipt、guard、legacy 整套状态机是反面教材；ORSI 只保留资产、证据、门禁与回滚，不复制工作流引擎。
- **不要把非 RSI 包装成 RSI**：Spec Kit 的 extension/preset、Factory 的 25%–35% PR、spec-superflow 的 916 tests、14 万星都不是「Agent 变强」的证据；对外叙事必须用用户任务指标。

### 7. 风险

- **效果证据稀薄**：只有 RSIAgent 与 Harness² 有可核对增益，且都在 curated benchmark；RSIAgent 的底座本身已强，RSI 边际只有 +7.01 partial 与 +1.07 partial。不得把 916 tests、25%–35% PR、14 万星当效果证据。
- **选择偏差与目标泄漏**：RSIAgent 主实验 target-conditioned，消融按改进挑选，T065 有日期澄清。ORSI 必须预注册、留出集、匹配重复运行并披露覆盖率。
- **裁判天花板**：RSIAgent 的 Verifier 会 PASS 不完整工作；Harness² 选择器把 95 分换成 55 分；LLM judge 非确定且可能同源。ORSI 必须确定性检查优先、异构 judge、人工 L2。
- **记忆腐化**：错误规则被 consolidate 后反复复用；eve 的 factory brain 是 public Blob、key 可推导、无去重与过期；Harness² 库没有清理。ORSI 的 Memory 必须有 conditions、expiry、dedup、owner、supersedes。
- **聚合口径**：只报改进后均值会夸大。ORSI 报告固定 baseline、sample size、coverage、variance、失败样本与目标泄漏声明。
- **重流程反噬**：把 spec-superflow 的 schema v2、receipt、guard、legacy 兼容搬进 Core，会让 ORSI 变成难维护的工作流引擎；Core 只保留资产、证据、门禁与回滚。
- **上游不稳**：spec-superflow 一个月从 2.0 到 2.1，tag CI 跳过关键 job；spec-kit 文档数字滞后；Symphony 仍是 Draft v1；eve 0.x breaking；RSIAgent 无 release。适配器需要版本探测与兼容层。
- **供应链**：spec-kit 的 extension、adapter、workflow step 是可执行代码，catalog 只是 discovery、不审计；ORSI 自动应用第三方资产等于自动执行未审计代码。
- **外部副作用不可回滚**：资产版本回滚覆盖不了数据库迁移、CI、部署；需要幂等键、回执与 result_unknown；v1 应禁止自动应用副作用型 TOOL_CONFIG。
- **平台能力虚标**：spec-superflow 的 19、17、9 三套数字与 hooks 仅 5；spec-kit 的 43 含 none 与 generic。ORSI 的 CapabilitySet 必须逐格有证据。
- **本地信任根缺失**：Factory 的 trust-at-dispatch 依赖签名 webhook 或云身份；ORSI 本地 CLI 需要显式本地信任源与审批，不能假设云基础设施。
- **许可证与归属**：spec-superflow 的 `src/` 嵌入 OpenSpec engine，LICENSE 无上游 notice；复用 MIT 或 Apache 代码必须保留声明，拷代码前做许可审计。

### 8. 下一步

- P0 第 1 周：TraceEvent v0 五层字段加一条 Claude Code 真实会话夹具；[架构草案](../plans/2026-10-31-orsi-architecture.md)补「任务在进程退出后仍可重放」验收句。
- P0 第 1 到 2 周：Claude Code adapter 的 detect、install、uninstall 与 SessionStart 条件注入；用内容哈希管理受管文件；退出标准是 no-op skill 装与卸、一条事件、配置回到基线。
- P0：Artifact manifest v0（六类资产、version、targets、requires、provenance、content hash、eval refs）与 stage → validate → atomic swap → rollback 的 Apply 与 Uninstall。
- P0 与 P1：Eval 骨架（10 到 20 个任务、baseline 与 candidate、冻结树哈希、四态判定、覆盖率与方差），至少跑两遍估噪声。
- P1：judge 输入白名单与泄漏测试（improver 不 import eval fixture、prompt 不含任务 token、grader 只调一次）。
- P1：Memory 与 EXPERIENCE v0 与写入闸门（草稿丢弃、证据不足 NO_ENTRY、journal 与归档），先手工审批。
- P1 与 P2：Gate 映射表（变更类型乘风险 → L0 到 L3 与必需证据）；TOOL_CONFIG 默认 L3，v1 禁止自动应用；accepted-risk 需 reason、保留失败证据、禁止自动合并。
- P2：review 与 eval 的不可变锚点（review_base 与 head、拒绝空 diff 与 HEAD~1、报告 sha256 快照、验证指纹）。
- P3：按 spec-kit 的 dsh 与 qodercli 文档先验证 DSH headless skills 与 Qoder `.qoder/skills` 的注入与事件面；WorkBuddy 借 spec-superflow 的插件安装先例。
- P3 与 P4：Workflow 资产格式（YAML front matter 加 Markdown body、严格变量、last-known-good）与 artifact inventory；先只读导入 spec-kit 与 spec-superflow 的资产验证，不直接打进 Core。
- P4：catalog 两级信任、version 与 sha256、provenance、可执行资产沙箱与 trust prompt；此前不开放第三方自动应用。
- 持续：ORSI 自身 CLAUDE.md、skills、hooks 变更跑 eval，事故转 eval；对外报告固定披露 baseline、coverage 与 variance。

### 9. 参考源码状态

| 优先级 | 仓库 | 版本 | 状态与文件夹 | 理由 |
|---|---|---|---|---|
| 高 | `google-research/harness2` | `1cfe254` | 已克隆 `参考项目/harness2-1cfe254` | ORSI 方法论核心：八组件、Propose–Probe–Compose、EXPERIENCE 库、SurfaceSpec |
| 高 | `github/spec-kit` | `v1.2.5` | 已克隆 `参考项目/spec-kit-1.2.5` | 43 个 integration 含 dsh 与 qodercli，IntegrationBase 与 artifact inventory 是 Adapter 的直接先例 |
| 高 | `MageByte-Zero/spec-superflow` | `v2.1.0` | 已克隆 `参考项目/spec-superflow-2.1.0` | Direct 与 Planned 分层、review 锚点、报告哈希、verified 与 accepted-risk、隔离上下文 |
| 高 | `AetherLabsAI/RSIAgent` | `4d7ef43`（无 tag） | 已克隆 `参考项目/RSIAgent-4d7ef43` | 角色分权、三态判定、freeze-hash-no-writeback、波次屏障、泄漏测试 |
| 中 | `openai/symphony` | `be10a1b` | 未克隆 | Issue、Run Attempt、Live Session、Workspace 生命周期与 workspace 路径安全 |
| 中 | `vercel-labs/eve-software-factory-template` | `6bc5feb` | 未克隆 | trust-at-dispatch、approval predicates、artifact ID 约束、deny-by-default 写工具 |
| 低 | `Fission-AI/OpenSpec` | 当前 main | 未克隆 | delta spec 格式上游，用于审计 spec-superflow 内嵌 engine 的归属 |
| 低 | `obra/superpowers` | 当前 main | 未克隆 | 调试、审查与验证纪律的 skill 集合，可作 Workflow 资产候选 |

## 证据与出处

| 结论 | 主要来源 | 核验结果 |
|---|---|---|
| 五项目分层而非竞品 | 综合 agent；各项目 README 与文章 | 5 个项目均核对仓库存在、license 与关键机制 |
| spec-superflow 的 schema v2、review 锚点、隔离 | 仓库 `v2.0.0/v2.1.0`、`scripts/lib/execution-plan.mjs`、`review-range.mjs`、`isolation-context.mjs` | 机制逐条 repo-confirmed；916 tests 仅 release job；tag CI 跳过 build 与平台 smoke |
| spec-kit 的 IntegrationBase、43 integrations、inventory | 仓库 `v1.2.5`、`docs/integrations/index.md`、`catalog` | 43 条含 none 与 generic；官方文档 38/157/33 滞后；无 v2；inventory 不含 skills |
| Software Factory 的生命周期与治理 | Vercel 生产博客、eve 模板、Symphony SPEC、Warp 官方文章、Anthropic Playbook | 模板机制可核对；生产数字为公司自报；Symphony SPEC 无 Artifact 实体；Warp 两处过度串联 |
| RSIAgent 的评测协议 | 论文 arXiv:2609.15364、仓库 `4d7ef43`、`docs/tests` 与 config | 协议可核对；主表 41/82 与 19/67 条目；target-conditioned；消融非匹配；文章记忆归属写错 |
| Harness² 的方法与局限 | [Harness² 深度调研](2026-10-31-harness2-survey.md)、论文 arXiv:2610.14224、仓库 `1cfe254` | 已有本地 demo 验证；选择器与库治理的失败模式来自论文 Appendix E.6 与 F |

## 适用边界

- 本文基于四篇文章的本地文本、五个仓库的只读勘察与一个综合 agent，不是端到端运行验证；没有运行任何 benchmark，也没有在真实用户任务上验证这些流程。
- 文章是二手材料，数字与机制以仓库和论文为准；核验 agent 已标出文章与实现不一致的地方，但未覆盖所有主张。
- 仓库版本固定在上述提交或 tag；spec-kit、spec-superflow 与 RSIAgent 的 main 可能已前进，适配时必须做版本探测。
- Software Factory 一节混合了生产系统、开源模板与厂商方法稿，证据强度不同；文中已分别标注，不要把它们当作同一套实现。
- 本文的建议不是决策：采纳哪些、先做哪个适配器，仍需在 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 中定稿。