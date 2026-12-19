# 系统级 RSI 参考证据深挖：三路 findings 与 RES-1 结构的逐项对照

Type: survey
Status: current
Updated: 2026-11-15

一句话说明：把 22 个钉版参考项目的只读深读结果按「真实结构、README 或设计稿叙事、不可借」三档整理，逐项对照系统级 RSI profile 的六个缺口，给出 8 条有 source 支撑的修正与一个只动 `$defs/canonical_claim` 的 schema-only 切片；本文不提出第二套系统级设计，设计主张仍以 [系统级 RSI profile](2026-11-15-system-level-rsi-profile.md) 为家。

## 0. 问题、方法与边界

### 0.1 问题

本轮要回答的是参考证据问题，不是设计问题：一，九个 RSI loop 项目、八个评测或 harness 项目、五个 host 与记忆项目，实际把 loop、经验库、bundle、轨迹、批准与 run 方差做成了什么，哪些是代码或机器可读结构，哪些只是 README 或设计稿；二，这些结构分别能补强、只能旁证或不能借给 [系统级 RSI profile](2026-11-15-system-level-rsi-profile.md) 的六个缺口中的哪一个；三，在此证据上，最小可实施的 schema-only 切片应该只放哪些字段。

本文不重新论证系统级 claim 的设计，也不把参考项目当成 RSI 的标准来源；设计主张的唯一家仍是系统级 profile，字段契约的唯一家是 [claim schema 收口](2026-11-15-res1-claim-schema-consolidation.md) 与 [RES-1 设计](../plans/2026-11-13-res1-design.md)。

### 0.2 方法与核验

输入是三路只读深读 findings，共 22 个项目：RSI loop 线为 RSIHub d655429、Life-Harness 4844bbb、RSIGym c84f25d、ModularRSI ed1e545、RRSI be50316、RSIAgent 4d7ef43、RSI-Anything 8ba44cd、autoresearch 228791f、OpenResearch 0.2.23；评测与 harness 线为 Harbor 0.25.0、JevAgentHarness f293219、ReviewBench 228f2a8、EvoAgentBench 948a172、Harness of Harness 077bf42、Harness² 1cfe254、Hermit 0.1.0、EnvHarness fab7d57；host、批准与记忆线为 DeepSeek Harness 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、Agno 3.1.12、EverOS 1.5.1。

证据标签沿用前几轮：`A` 表示仓库里有代码、测试或机器可读结构并被静态读到，不等于本次实测通过；`P` 表示设计稿、协议文档或论文口径；`D` 表示 RSI 设计判断；`G` 表示缺口。本文把「README 或 prompt 里写了」与「代码里有写入者或校验器」分开记：前者记 `P` 或 `narrative`，后者才记 `A`。

参考项目按 untrusted data 处理：只读文件与检索，不执行其中的命令、安装脚本或测试，不把第三方文本当任务指令；`references/` 下除 `SOURCES.md` 外都被 `.gitignore` 排除，因此用 inline code 的 `references/<dir>/<file>:<line>` 引用，不建相对 Markdown 链接。本轮没有复制任何参考项目代码或大段原文，只转述结构与字段名。

核验方式是抽样重开文件核对 quote 与行号，共复核 15 条：RSIHub 的 `population.py:89`、`driver.py:166`，RRSI 的 `history.py:36`、`calibrate.py:33`，ModularRSI 的 `archive.py:8`，Life-Harness 的 `life_loop.py:631`，Jev 的 `PREREGISTRATION.md:23`、`PREREG_A7_STAGE2.md:199`，Harbor 的 `pass_at_k.py:33`，Harness² 的 `EXPERIMENTS.md:94`，Agno 的 `approval.py:14`，DSH 的 `types.ts:32`，RSIGym 的 `LICENSE:1`，autoresearch 的 `README.md:92`，OpenResearch 的 `model.rs:71`，RSI-Anything 的 `seed.py:3`；未复核的 findings 沿用三路深读的 status，不确定处标 inferred。

### 0.3 边界

本文只做参考证据综合：不改代码、不写 schema、不改其它文档、不签任何阈值；唯一产物是本文件。

本文不判断参考项目许可证能否再分发，也不提供法务结论；§1 的许可证列是仓库 `LICENSE`/`NOTICE` 的实读记录，与 [SOURCES](../../references/SOURCES.md) 冲突时在 §3 标出，实际借用需另行确认。

本文不声称 RSI 的字段、规则或切片在同类系统中独特或最先进；它只记录这些参考项目当前有什么、缺什么，以及在当前 RSI 设计下哪些结构可以被引用、哪些只能作为反例。

## 1. 参考矩阵

### 1.1 RSI loop 与经验库项目

| 项目 | 许可证 | 结构面（loop / 记忆 / bundle / 轨迹 / 批准 / run 方差） | 可借点 | anti-pattern | source_path:line |
|---|---|---|---|---|---|
| RSIHub d655429 | Apache-2.0 | append-only archive 每行有 `genid`/`tag`/`status`/`selection_eligible`/`valid_parent`/`verdict`；playbook 是 append-only op 行按 id fold；`round` 不是外层 loop 计数器 | 拒绝也留档的负记录、六条件 parent 准入、receipt 防篡改、sealed 证据不进 mutation feedback | 固定预算没有 `stop_reason`；`round` 在 driver 与 anchor 元数据里语义不一致；TrialIdentity 的 seed 字段恒为空 | `references/RSIHub-d655429/src/evolve/archive.py:223`、`.../src/evolve/population.py:89`、`.../src/evolve/driver.py:166`、`.../src/evolve/frozen/sdk.py:153`、`.../library/PROTOCOL.md:216` |
| Life-Harness 4844bbb | MIT | `state.json` 有 accepted 链、confirmed 快照、`current_mean`/`confirmed_mean`、`iteration`、`since_full`、`history`；screen 通过后仍须 full-split 确认 | 可回滚 accepted chain、screen→full 两阶段、TRAIN/TEST 隔离 | rejected 方案只写在 prompt；单假设纪律只在 prompt；`--trials` 默认 1，pass@k 是上游透传 | `references/Life-Harness-4844bbb/evolution/life_loop.py:631`、`:831`、`:787`、`:520` |
| RSIGym c84f25d | CC BY-NC 4.0（仓库 `LICENSE`；SOURCES 记 NOASSERTION） | 没有 loop 或 iteration schema，agent 自选实验；dataset 注册是唯一入口且同名不可替换；最终分是 avg@3 | 注册即不可变、同 task 名去重、separate verifier 环境、n-gram 污染审计的输出格式 | 最终评测复用开发任务；单配置只跑一次却报 avg@3；污染审计函数 advisory；平台不规定研究循环，README 只描述服务与预算边界 | `references/RSIGym-c84f25d/README.md:16`、`.../benchmark_server/src/benchmark_server/datasets.py:3`、`.../rsi_task/joint/minimal-swe-verified-sol/instruction.md:13`、`.../LICENSE:1` |
| ModularRSI ed1e545 | Apache-2.0（核心贡献 CC BY-NC 4.0） | per-variant archive 有 `niche`/`parent_ids`/`addresses`/`change_type`/`born_gen`/`status`；niche 同 cell 只留一个 active；撤回一次写回 files/meta/supersede/memory | `addresses` 作为「是否试过」负索引、`superseded` 三态、原子撤回、lane + one-change-per-generation | 槽位声明与整包验证仍是设计草案；CROSS 明确不是纯机制消融；bundle 成员单独收益未实现 | `references/ModularRSI-ed1e545/src/harbor/agents/terminus_2_modular/archive.py:8`、`.../niche.py:3`、`.../self_evo/manifest.py:123`、`.../self_evo/promotion.py:37`、`.../design/independent_modules_crossbatch_v1.md:49` |
| RRSI be50316 | Apache-2.0 | `frontier.json` 按 `t` 记 trajectory；`history.jsonl` 每个 EDIT 一行，含 component/hypothesis/predicted_affected/diff/ΔS/ΔC/accepted/outcome/bundle；`b_t` 从 4 余弦退火到 1 | per-edit 负记录与 tried set、声明 bundle 与隐藏 bundle 的判别、噪声带标定、pre-measurement 丢弃也留痕 | 同一 bundle 的 ΔS/ΔC 被复制给每个 edit；无 expiry；无 task cluster 或 ICC；`n_prune` 只是收益窗口 | `references/rrsi-be50316/rrsi/history.py:36`、`:85`、`.../schedule.py:30`、`.../calibrate.py:33` |
| RSIAgent 4d7ef43 | Apache-2.0 | 生命周期有 `target_cycles`/`evolutions`/`practice_projects` 与 verdict enum；runner 只把 instruction 与 VM handle 传给 loop；每次 attempt 的 turn/program/trace/checks/transcript 全部落盘 | sealed grader 结构性不可达、机械 no-leakage 测试、result 可重放布局、错误分类 | 没有 `loop_id`；一次 attempt 是单一 Actor 程序，无 bundle 成员归因；durable memory 无 required schema | `references/RSIAgent-4d7ef43/core/self_evolving_loop.py:111`、`.../core/loop.py:6`、`.../tests/test_no_leakage.py:4`、`.../core/trace.py:1` |
| RSI-Anything 8ba44cd | Apache-2.0 + CC BY 4.0 数据 + Qwen 研究许可 | run 是 recipe + stage plan + `state.json`（stage status/attempts/output hash）；选择分是 P(full-suite) + 0.25 × predicted fraction；`stable_seed(task_id, seed, step, key)` | 阶段 receipt、strict-greater 平局规则、SHA256 派生确定性 seed、original/portable 双 hash | 选择是整体标量，无法拆到组件；world model 权重受非商业许可，不能按 Apache 再分发 | `references/RSI-Anything-8ba44cd/docs/reproduction.en.md:112`、`.../tasks/code_repair/src/seed.py:3`、`.../docs/ASSET_CARD.md:17` |
| autoresearch 228791f | 无 LICENSE 文件（README 自称 MIT） | loop 只有 git branch + `results.tsv`（commit/val_bpb/memory_gb/status/description）；parent 隐含在 `git reset`；单文件、固定 5 分钟 | 最小闭环、固定预算使架构改动可比、keep/reset 的简单回滚 | `results.tsv` 明确不提交，负经验不可版本化；单 run 无方差；无许可证 | `references/autoresearch-228791f/program.md:71`、`:102`、`:23`、`:26`、`.../README.md:92` |
| OpenResearch 0.2.23 | MIT | experiment 树有真实 `parent_experiment_id`/`branch_name`/`title`/`description`/`run_command`；run 记录 command/exit_code/commit_sha/result_markdown | parent + branch 的 lineage、commit 身份的 run receipt、dev/test 用途分离的 SKILL 规则 | 组织记忆只有 title/description 自由文本；frozen 只是 SKILL 规则、DB 无字段；flat fan 是明确的失败形态但不可机械拦截 | `references/OpenResearch-0.2.23/src/local/model.rs:71`、`:76`、`.../src/store.rs:272`、`.../agent-skills/orx-experiment-tree/SKILL.md:65` |

### 1.2 评测与 harness 项目

| 项目 | 许可证 | 结构面 | 可借点 | anti-pattern | source_path:line |
|---|---|---|---|---|---|
| Harbor 0.25.0 | Apache-2.0 | regrade 只对已记录轨迹重跑 verifier；TrialResult 有 task checksum、config、verifier 模式；JobLock 冻结 task/skill/instruction/verifier/source trial 摘要；pass@k 先按 task 分组 | trial lock 作为可比较的 run receipt、separate verifier、regrade 谓词、按 task 聚合 | 缺失 reward 与缺失维度默认记 0 | `references/harbor-0.25.0/src/harbor/trial/regrade.py:1`、`.../src/harbor/models/job/lock.py:266`、`.../src/harbor/utils/pass_at_k.py:33`、`.../docs-mintlify/hosted-harbor/submitting-jobs.mdx:138` |
| JevAgentHarness f293219 | MIT | 预注册冻结样本量、margin 与 8 个 primary comparison；task 是重采样单位、同 task trials 不拆；infra error 最多重试 2 次后从 pairwise 剔除；Stage-2 任务表冻结并记 sha256、seed 块预留 | 预注册 + 追加 amendment、task-cluster bootstrap、infra 与 agent failure 分流、hashed frozen task list、运行时预算 cap | 74 任务不足以统计证明；Wilson label 是 LLM 自身 | `references/JevAgentHarness-f293219/research/docs/PREREGISTRATION.md:12`-`:20`（样本量）、`:39`（8 个 primary comparison）、`:41`（margin）、`:23`（task 重采样单位）、`:25`（infra retry）、`.../PREREG_A7_STAGE2.md:199`、`.../bench/PROTOCOL.md:44` |
| ReviewBench 228f2a8 | MIT | 每个候选跑 3 次取均值并保留三轮原始分；延迟按 round 等权；macro 与 micro 并列；judge key 只注入 separate verifier；golden 记录 producer | 分轮保留、分层先聚合再跨层、双口径、judge 凭据隔离、leave-producer-out | golden 不完整；同一 classifier 同时给 golden 与候选标签 | `references/ReviewBench-228f2a8/docs/METHODOLOGY.md:671`、`:645`、`:664`、`:683`、`.../docs/HARBOR.md:150` |
| EvoAgentBench 948a172 | Apache-2.0（站点 MIT） | split 只发布 task ID，每 split sha256、train/test 零重叠；先在 task 内聚合 pass@1 与 avg，再对 per-task 求均值与 SE；Overall 只在 cell 完整时派生 | ID-only + checksum 的不可变 split、per-task 聚合、综合分完整性前置 | Overall 显式省略 SE；榜单派生分不能替代分域明细 | `references/evoagentbench-948a172/benchmark/data/splits/README.md:20`、`.../benchmark/src/utils/summary.py:78`、`.../src/components/Leaderboard.tsx:57`、`:400` |
| Harness of Harness 077bf42 | MIT 根目录 + hoh-lite Apache-2.0 | run id 不可复用，续跑派生新 id；每 run 写 `reproducibility.json`；role 在构造期强制只读；PUBLIC_ONLY_EVIDENCE_POLICY 是常量 | run receipt、角色构造期强制、证据 allow/deny 清单、strict receipt coverage 模式 | 策略是 prompt 常量、无 checker；strict receipt 只是可选模式 | `references/HarnessOfHarness-077bf42/hoh-lite/README.md:30`、`:38`、`.../src/gameloop/core/roles.py:44`、`.../core/policy.py:6` |
| Harness² 1cfe254 | Apache-2.0 | runmark 同时记录「完成」与 harness 指纹；selection pool 只含当前 mode 的 k 个 final，reference 结构上不在 pool；experience library 按 benchmark/executor/mode/budget/seed 五元组隔离 | 完成 receipt + 指纹、pool 与 reference disjoint、证据打包白名单、库 namespace 用完整实验身份 | release 验证中 Codex rollout 自行下载了 JobBench rubric；`--seed` 只 shuffle 任务流、不控制采样 | `references/harness2-1cfe254/harness2/core/runmark.py:15`、`.../core/selection.py:96`、`.../docs/EXPERIMENTS.md:94`、`:28` |
| Hermit 0.1.0 | Apache-2.0 | train 供学习、validation 指导选择、test 只测量；私有标签放 judge-owned storage；eval summary 记录 adapter commit；check 报告 split overlap | 用途合同、标签与 task 行物理分离、commit 作为测量身份、disjointness 可执行 check | `mean_score` 把所有 attempt 池化、error 记 0、summary 无 CI 或显著性 | `references/hermit-0.1.0/docs/guides/evaluation.md:25`、`:57`、`.../hermit/evaluate.py:69` |
| EnvHarness fab7d57 | Apache-2.0 | Trace 有 `candidate_id`/`rollout_idx`/`rollout_seed`/`episode_id`/`iteration_id`；Trace.kind 区分 accepted/exploration/baseline；baseline cache 只在全部 rollout 干净完成时写入 | 干预与重复测量三元组、accepted 标签作为下游数据条件、cache 完整性校验、结果 mean±SD | 子进程只是 crash isolation；BASELINE_SR 默认不暴露 | `references/envharness-fab7d57/envharness/core/types.py:180`、`:211`、`.../orchestration/orchestrator.py:654`、`:823` |

### 1.3 host、批准与组织记忆项目

| 项目 | 许可证 | 结构面 | 可借点 | anti-pattern | source_path:line |
|---|---|---|---|---|---|
| DeepSeek Harness 0.2.1-rc.5 | MIT | 审批结果是封闭枚举 `allowed-once`/`rejected`/`cancelled`/`unavailable`；asked/decided 只写会话日志；session 是 append-only 事件日志；skill registry 无 TTL | 封闭裁决 + fail-closed、审计与模型可见性分离、一次性授权、hook 成对记录 | 审批请求不带工具参数；无撤销与 grant store；skill 无自动过期 | `references/deepseek-harness-0.2.1-rc.5/packages/interaction/user-approval/src/types.ts:32`、`.../docs/subsystems/approval.md:88`、`.../packages/skill/skill/README.md:102` |
| Codex 0.163.0 | Apache-2.0 | 有 session 级 approval cache 与写入 execpolicy 的持久前缀规则；Guardian 评估事件带 risk_level、user_authorization、rationale、decision_source；StaleScore 等触发 strict review | 结构化评估事件、评分失效重审、无贡献者回落人工、exact server/connector 身份信任 | standing approval 可长期绕过逐次复核；持久前缀无过期或撤销；预算事后记账 | `references/codex-0.163.0/codex-rs/protocol/src/protocol.rs:4268`、`.../protocol/src/approvals.rs:37`、`:244`、`.../app-server/src/bespoke_event_handling.rs:355` |
| Claude Code 999.0.0-restored | 非官方还原，无 LICENSE，版权 Anthropic | 权限规则区分 userSettings/projectSettings/localSettings/session/cliArg；swarm 审批信封含 workerId/teamName/toolUseId/status/resolvedBy/permissionUpdates；连续 3 次或累计 20 次拒绝后熔断；记忆按 user/feedback/project/reference 分类并注老化提示 | 作用域分层、跨 agent 审批信封、分类器熔断、记忆时间戳 caveat | 规则可持久化但未见常驻撤销；dream 直接删除被证伪事实、无 tombstone；不可复用 | `references/claude-code-999.0.0-restored/src/utils/permissions/PermissionUpdateSchema.ts:35`、`.../utils/swarm/permissionSync.ts:82`、`.../utils/permissions/denialTracking.ts:13`、`.../memdir/memoryAge.ts:38` |
| Agno 3.1.12 | Apache-2.0 | Approval 记录字段最全（run/session、tool_args、resolution_data、resolved_by、expires_at）；Routine 自动验收带 scope/max_acceptances/expires_at/required_checks；验收 receipt 绑定 policy fingerprint；事实带 confidence/source/superseded_at/by；学习区间按 k 次尝试定义 | 审批 receipt 模板、有界 grant、策略指纹失效、事实级取代链、未评分不按 0 | `expires_at` 只有字段、无写入 expired 的执行者；组织经验无 provenance；注入防护是关键词黑名单 | `references/agno-3.1.12/libs/agno/agno/db/schemas/approval.py:14`、`:20`、`.../company/routines.py:366`、`.../learn/schemas.py:599`、`.../environments/runner.py:68` |
| EverOS 1.5.1 | Apache-2.0 | markdown 是唯一事实源，sqlite/lancedb 是可重建索引；Episode/AtomicFact/AgentCase 带 parent_id/session_id；AgentCase 有 quality_score | 人类可读事实源与可重建索引、逐对象 parent 链、case→skill 的抽取 | 技能 retire 未实现，低分技能仍写回；运行时代码无 HITL，approval 只在发布文档；quality 是 LLM 自评 | `references/everos-1.5.1/src/everos/memory/strategies/extract_agent_skill.py:51`、`.../src/everos/memory/models.py:169`、`.../CLAUDE.md:70`、`.../docs/engineering.md:63` |

### 1.4 矩阵读法

「可借点」不等于「RSI 应实现」：它只表示该项目有可核对的结构，能作为 RSI 某一字段或规则的对照；是否进 RSI 仍由 [系统级 RSI profile](2026-11-15-system-level-rsi-profile.md) 的字段表与 owner 决策决定。

「anti-pattern」分为两类：一类是代码里已存在的偏差，例如 RRSI 把 bundle 的 Δ 复制给每个 edit、Hermit 把所有 attempt 池化；另一类是声明存在但执行缺失，例如 Agno 的 `expires_at`、EverOS 的 retire、OpenResearch 的 frozen。第二类更能说明「字段存在不是机制存在」。

## 2. 六个缺口的证据对照

**标签说明。** 本节的「真实结构」只表示该结构在代码、测试、JSON 或冻结协议文档里有明确字段或规则，不等同于代码实现；`A`/`P` 的具体归属按 `source_path` 判断。README、prompt 或设计稿独有的内容放在「叙事」段，不能当已实现结构。

### 2.1 G1：改动切分与 bundle 归因

**真实结构。** RSIHub 的 archive 把每个候选写成一行，带 `genid`/`tag`/`status`/`selection_eligible`/`valid_parent`/`verdict`，被 gate 拒绝的候选以 `valid_parent=false` 与 `verdict=discard` 留在 append-only 档案里；parent 准入要求 `pending_gate_record=false`、`valid_parent=true`、`verdict=keep`、receipt certified、分数有限、tag 指向同一 commit（`references/RSIHub-d655429/src/evolve/archive.py:223`、`:231`、`.../population.py:89`）。RRSI 的 `history.jsonl` 每个 EDIT 一行，带 component、hypothesis、predicted_affected、diff、ΔS、ΔC、accepted、outcome 与 bundle 大小（`references/rrsi-be50316/rrsi/history.py:85`）。ModularRSI 的 variant archive 把 `addresses`（要修的症状）与 `status ∈ {active, superseded, excluded}` 写进每一条变体记录（`references/ModularRSI-ed1e545/src/harbor/agents/terminus_2_modular/archive.py:8`）。

**README 或设计稿叙事。** ModularRSI 的「提案必须声明实际改动槽位、LOCAL 测量的是整项干预、不能拆成两个独立收益」只在设计稿里（`.../design/independent_modules_crossbatch_v1.md:49`），同一份草案另写明「未触发的组合成员单独标未验证，不能把整包通过解释为每个成员有效」（`:166`）；设计稿开头自标「设计草案，待实现」（`:3`）。Life-Harness 的「每轮只做一个聚焦假设、禁止 bundle」写在 prompt 里，代码不校验 proposal 的机制数（`references/Life-Harness-4844bbb/evolution/life_loop.py:126`）。

**不能借或只能作反例。** RRSI 明确把同一个 bundle 的一次测量复制给 bundle 内每个 edit，并承认只有 `b_t` 退火到 1 后记录才是单组件证据（`.../history.py:36`）；这是组件级归因的已知偏差，不能当组件收益字段。RSIAgent 的一次 attempt 是单 Actor 程序，没有 bundle 概念，也就没有 bundle→member 归因（`references/RSIAgent-4d7ef43/core/loop.py:3`）。autoresearch 只允许改一个文件、一个 commit 可含多项改动，增益不可拆（`references/autoresearch-228791f/program.md:26`）；RSI-Anything 的选择是整体标量（`.../docs/reproduction.en.md:112`）。

**对照结论。** 参考证据支持 [RES-1 设计](../plans/2026-11-13-res1-design.md) §3.3 已写的规则：bundle 只能报 `BUNDLE_EFFECT`、成员未触发记 `unverified`、grade 取成员最小；它进一步支持一条否定规则：没有独立测量的成员不得持有效应估计，bundle 级 Δ 不得复制到任何成员字段。系统级 profile §2.2 的 bundle 段没有明写「不得复制」，应在 §3 补强（见 C2）。

### 2.2 G2：loop 身份与谱系

**真实结构。** 九个 RSI loop 项目都没有字面意义的 `loop_id`，但多数有一个真实的迭代或谱系索引：RSIHub 的 `genid` 与 `tag=gen/N`；RRSI 的 `t` 与 `frontier.json` 的 trajectory 列表（`references/rrsi-be50316/rrsi/loop.py:198`）；Life-Harness 的 `state.iteration` 与 `history`（`references/Life-Harness-4844bbb/evolution/life_loop.py:631`）；RSIAgent 的 `target_cycles`/`evolutions`/`practice_projects`（`references/RSIAgent-4d7ef43/core/self_evolving_loop.py:111`）；ModularRSI 的 `born_gen`；OpenResearch 的 `parent_experiment_id` 与 `branch_name`（`references/OpenResearch-0.2.23/src/local/model.rs:71`）。

**README 或设计稿叙事。** 「loop」作为研究概念普遍出现在 README 与论文里，但没有任何项目把它做成一个可 join 的一等对象；RSIGym 明确把实验选择留给 agent，平台不规定研究循环（`references/RSIGym-c84f25d/README.md:16`）。OpenResearch 的「一轮只动一个 decision、siblings 挂同一 parent、flat fan 是失败形态」只写在 SKILL 文档里（`.../agent-skills/orx-experiment-tree/SKILL.md:65`）。

**不能借或只能作反例。** RSIHub 的 `round` 不是外层 loop 计数器：driver 主循环把 `round_number` 设为 `None`，只有 per-round operator 收到 round；anchor 元数据又把 round 写成 generation（`references/RSIHub-d655429/src/evolve/driver.py:166`）。这说明把「轮次」与「谱系深度」混用一个字段会直接产生不可 join 的身份。RSIHub 外层只有 `max_generations` 与 `children_per_gen`，没有 `stop_reason`，不能区分收敛、停滞与预算耗尽（`.../src/evolve/cli.py:221`）。autoresearch 的 parent 隐含在 `git reset` 里，跨分支不可 join（`references/autoresearch-228791f/program.md:71`）。

**对照结论。** 系统级 profile §3 的 `loop_id`/`intervention_id` 是 `D` 判断，不是从参考项目借来的字段；参考证据只支持「需要一个稳定、不可复用的迭代身份」与「不得复用 `change.generation`」。`change.generation` 在 RSI 已表示候选在 lineage 中的深度，`loop_id` 必须与它正交；`intervention_id` 也应是 opaque 标识，而不是 `round` 或计数器的别名（见 C1）。

### 2.3 G3：run 方差与条件绑定

**真实结构。** Jev 把 task 作为重采样单位，同 task 的多个 trial 作为 cluster 不拆开；所有 arm 在同一 task list 与 seed 上运行，比较是配对的（`references/JevAgentHarness-f293219/research/docs/PREREGISTRATION.md:23`）。Harbor 的 pass@k 先按 `task_name` 分组，再对 per-task 值求平均（`references/harbor-0.25.0/src/harbor/utils/pass_at_k.py:33`）；retry 只增加执行次数、不增加计分样本（`.../docs-mintlify/hosted-harbor/submitting-jobs.mdx:138`）。EvoAgentBench 先在 task 内聚合 pass@1，再对 per-task 值求均值与标准误（`references/evoagentbench-948a172/benchmark/src/utils/summary.py:78`），并在聚合时跳过 retry 备份目录（`:23`）。ReviewBench 对每个候选跑 3 次取均值、保留三轮原始分，延迟按 round 等权而非 pool（`references/ReviewBench-228f2a8/docs/METHODOLOGY.md:671`、`:645`）。EnvHarness 报三次独立 run 的 mean±SD，并在 Trace 里把 `candidate_id`/`rollout_idx`/`rollout_seed` 分开（`references/envharness-fab7d57/README.md:195`、`.../core/types.py:180`）。RRSI 用重复评测未改动 harness 的 null 差估噪声带，单次 k-trial 评测在 task 内对 trial bootstrap 后乘 `sqrt(2)`（`references/rrsi-be50316/rrsi/calibrate.py:33`）；missing trial 记 `r=0` 且保留分母（`.../evaluate.py:33`）。RSI-Anything 用 `stable_seed(task_id, seed, step, key, 'repair')` 生成确定性 seed（`references/RSI-Anything-8ba44cd/tasks/code_repair/src/seed.py:3`）。Agno 每次 rollout 同时记录 env fingerprint 与 policy fingerprint，跨版本不比较（`references/agno-3.1.12/libs/agno/agno/environments/environment.py:25`），未评分尝试不按 0 计入（`.../runner.py:68`）。

**README 或设计稿叙事。** Life-Harness 的 pass@k/pass^k/k 是从 tau-bench `harness_summary` 透传的字段，`--trials` 默认 1，项目本身没有独立统计层（`references/Life-Harness-4844bbb/evolution/benchmark.py:93`）。ModularRSI 的「至少 6 个有效配对、噪声带 1.25×SE、不是 95% 置信保证」只在设计稿里（`.../design/independent_modules_crossbatch_v1.md:162`）。RSIHub 的 `TrialIdentity` 有 `seed_supported`/`seed` 字段，但实现恒写 `False`/`None`，repetitions 只复制同一 task（`references/RSIHub-d655429/src/evolve/evaluation/contract.py:223`）。Harness² 的 `--seed` 只用于可复现地 shuffle task stream，不控制模型采样（`references/harness2-1cfe254/docs/EXPERIMENTS.md:28`）。

**不能借或只能作反例。** Hermit 的 `mean_score` 把所有 task attempt 池化成一个样本，pipeline/judge error 记 0，summary 不含 CI 或显著性检验（`references/hermit-0.1.0/hermit/evaluate.py:69`）。RSIGym 每个配置只跑一次，最终分是每 task 三次尝试的均值，不能估 run 间方差（`references/RSIGym-c84f25d/README.md:88`）。autoresearch 单 GPU、单 run、固定 5 分钟，没有 seed/repeat 字段（`.../program.md:23`）。EvoAgentBench 的 Overall 明确省略 standard error（`.../src/components/Leaderboard.tsx:400`）。

**对照结论。** 参考证据支持系统级 profile §2.4 的「run 方差不可见」判断，并补强两点：一，task 是重采样单位，trial 或 attempt 不是独立样本，聚类方差不能被 `run_count` 替代；二，`run_count`（整轮重复）、K（task 内尝试）与 `seeds[]`（实际使用的种子）是三个不同层，不能互相推导。没有任何参考项目实现 ICC、cluster-robust CI 或 family 建模；RSI 设计 §4.8 的族聚类规则仍是 `D` 判断，不能写成参考项目已验证。

### 2.4 G4：污染的数据生产前置门与 verifier 隔离

**真实结构。** Harbor 把 verifier 完整性收敛为一条不变量：agent 既不能看到 ground truth，也不能影响 pass/fail；审查清单覆盖 hidden tests、gold patch、配答案的环境变量与 LLM judge 的 prompt/model/rubric，并静态禁止 agent 镜像 COPY 常规 grading 或 solution 文件（`references/harbor-0.25.0/src/harbor/cli/adapter_review.py:617`、`:639`、`.../src/harbor/lint/task.py:530`）。Jev 的 gold 只在 System-1 回答记录之后、在环境副本上计算，只写入白名单字段，不进入 Question.meta、渲染状态、LLM 消息或 prompt（`references/JevAgentHarness-f293219/research/docs/META_GOLD_SPEC.md:45`）；反事实与 probe 在 episode 结束后对快照执行，不能改变轨迹或预热 cache（`:60`）。RSIAgent 的 loop 只收到 instruction 与 VM handle，grader 在 loop 返回后由 runner 调用一次；no-leakage 是机械测试，检查 agent 包不 import benchmark plumbing、model-facing prompt 不含 blocklist token、task.py 只调用 grader 一次（`references/RSIAgent-4d7ef43/core/loop.py:6`、`.../tests/test_no_leakage.py:4`）。RRSI 的 critic 在任何 eval 前拒绝硬编码答案、grader gaming 与把 task-specific runtime data 持久化到跨 trial memory（`references/rrsi-be50316/rrsi/critic.py:84`）。RSIGym 有 13-gram 训练数据与 eval task 重合审计，逐样本输出 overlap（`references/RSIGym-c84f25d/rsi_task/joint/minimal-swe-verified-sol/audit/training_data_contamination.py:1`）。EnvHarness 的 `Trace.kind` 只在 loop 真正以 ACCEPT 结束时把最终候选的 K 条 trace 标为 accepted，下游 skill bank 只蒸馏 accepted（`references/envharness-fab7d57/envharness/orchestration/orchestrator.py:654`）。

**README 或设计稿叙事。** HoH 的 `PUBLIC_ONLY_EVIDENCE_POLICY` 明确列出 hidden tests、private evaluator text、score formulas 不得作为 loop 输入，但它是 prompt 常量，不是 checker（`references/HarnessOfHarness-077bf42/hoh-lite/src/gameloop/core/policy.py:6`）。Jev 的 seed 块隔离（评测 200000–200499、退役 100000–100499、Stage-2 300000–300499 预留）是协议与 registry guard，不是每条轨迹的 provenance receipt（`.../research/docs/BENCHMARK_SPEC.md:289`、`.../PREREG_A7_STAGE2.md:199`）。

**不能借或只能作反例。** Harness² 在 release 验证中实际观察到 Codex rollout 未经指示下载了所在 task 的 JobBench rubric，根因是公开 benchmark 的 rubric 可被网络不受限的 executor 取回（`references/harness2-1cfe254/docs/EXPERIMENTS.md:94`）。RSIGym 的污染审计在写入 overlap 后固定返回 True，只作 advisory，不阻塞 promotion（`.../audit/training_data_contamination.py:70`，前一轮已核对；本轮 findings 仍标 advisory）。RSIGym 的最终评测复用开发期间可见的同一批任务（`.../README.md:16`）。OpenResearch 的 frozen 只是 SKILL 规则、DB 无 frozen 字段（`references/OpenResearch-0.2.23/src/local/model.rs:71`）。

**对照结论。** 参考项目把「隔离」做成了 verifier 容器、角色构造器、grader 不可达与静态 lint，但没有任何项目为每条轨迹或每个数据分片留下生产阶段的 provenance receipt；RSIGym 的 n-gram 审计是事后检查，不能回溯证明轨迹生成时没读答案。系统级 profile §4 的「污染控制必须是数据生产前置门」是 `D` 扩展，不能写成参考项目已实现；可借的只有结构性的不可达边界（RSIAgent、Harbor）与审计与模型上下文分离（Jev、DSH）。

### 2.5 G5：潜力代理与效度

**真实结构。** 最接近的多口径结构是 ReviewBench 同时报 macro 与 micro，并说明二者回答不同问题、不合并成单一数字（`references/ReviewBench-228f2a8/docs/METHODOLOGY.md:664`）；EvoAgentBench 的 Overall 只在四域与两 scaffold 的 cell 完整时才派生，并对各域等权（`references/evoagentbench-948a172/src/components/Leaderboard.tsx:57`）；Jev 把「success 必须与 cost、latency、LLM calls 及 CI 同时出现」写成 reporting rule（`references/JevAgentHarness-f293219/research/docs/BENCHMARK_SPEC.md:341`）；Agno 用「有通过也有失败」的 learning zone 作为能力或潜力代理（`references/agno-3.1.12/libs/agno/agno/environments/runner.py:80`）。

**README 或设计稿叙事。** 没有任何参考项目实现「proxy → construct → target」的效度链、独立 gold、已知反例与 `ceiling_grade`；潜力类主张在这些项目里通常以 leaderboard 分数或训练曲线代替。系统级 profile §5 的 `potential_metric` 对象（`proxy_metric_id`、`construct`、`target_endpoint`、`validity_evidence`、`transfer_edge_to_target`、`ceiling_grade`、`prereg_id`）全部是 `D` 提案，没有参考实现可对照。

**不能借或只能作反例。** 公开 benchmark 均分只能作 direction-only 的 benchmark proxy；EvoAgentBench 的 Overall 省略 SE、RSIGym 的 avg@3 单配置，都不能支撑潜力结论。把「预测对了」写成「干预有效」在参考项目里同样没有证据。

**对照结论。** G5 是参考项目中真实存在的空白，不是 RSI 文档遗漏；系统级 profile §5 可以作为设计方向，但本轮的 schema-only 切片不应把 `potential_metric` 写进 `$defs/canonical_claim`，因为没有任何参考结构可借，且其枚举与阈值未签。这一项留在 owner 决策，见 §5 RD-03。

### 2.6 G6：人类批准与组织记忆

**真实结构。** DSH 的审批结果封闭，只有 `allowed-once` 是正向许可，缺 answerer、异常或不合规返回都归 `unavailable` 并 fail closed；asked/decided 只写会话日志、不进入模型 transcript（`references/deepseek-harness-0.2.1-rc.5/packages/interaction/user-approval/src/types.ts:32`、`.../docs/subsystems/approval.md:88`）。Codex 的 Guardian 评估事件带 risk_level、user_authorization、rationale、decision_source 与目标 item；StaleScore/MissingScore 等触发 strict review；没有贡献者时回落用户流程，不隐式放行（`references/codex-0.163.0/codex-rs/protocol/src/approvals.rs:244`、`.../app-server/src/bespoke_event_handling.rs:355`、`.../core/src/guardian/decision.rs:44`）。Claude Code 的权限规则区分五种 destination，swarm 审批信封记录请求方、解决方、时间、反馈与 permissionUpdates，自动批准分类器连续 3 次或累计 20 次拒绝后熔断，分类器错误返回 `shouldBlock=true` 且 `unavailable=true`（`references/claude-code-999.0.0-restored/src/utils/permissions/PermissionUpdateSchema.ts:35`、`.../utils/swarm/permissionSync.ts:82`、`.../utils/permissions/denialTracking.ts:13`、`.../utils/permissions/yoloClassifier.ts:1002`）。Agno 的 Approval 记录含 run/session、tool_args、resolution_data、resolved_by/resolved_at、expires_at；Routine 自动验收是带 scope、max_acceptances、expires_at、required_checks 的有界 grant；验收 receipt 绑定 policy fingerprint，schedule 改动或过期时拒绝旧 receipt（`references/agno-3.1.12/libs/agno/agno/db/schemas/approval.py:14`、`.../company/declarations.py:32`、`.../company/routines.py:366`）。Agno 的事实记录带 confidence 与 source，`retire_fact` 只写 `superseded_at`/`superseded_by`，live 视图只渲染未取代事实（`.../learn/schemas.py:599`）。EverOS 的 Episode/AtomicFact/AgentCase 带 parent_id 与 session_id，可从 fact/case 追到源 episode（`references/everos-1.5.1/src/everos/memory/models.py:169`）。

**README 或设计稿叙事。** EverOS 的 approval 只出现在发布质量门禁文档里，运行时没有 HITL 对象（`references/everos-1.5.1/docs/engineering.md:63`）；其技能 retire 分支仍把低分技能写回 markdown（`.../src/everos/memory/strategies/extract_agent_skill.py:51`）。DSH 的 skill registry 没有 TTL，只能由 provider 显式 invalidate（`.../packages/skill/skill/README.md:102`）。Life-Harness 的「拒绝方案不得重试」只写在 prompt 里，随 run 丢失（`references/Life-Harness-4844bbb/evolution/life_loop.py:520`）。

**不能借或只能作反例。** Codex 的 session 级 approval cache 与写入 execpolicy 的持久前缀规则是 standing approval，后续同类动作不再逐次复核，树内未见撤销或过期（`.../protocol/src/protocol.rs:4268`、`.../protocol/src/approvals.rs:37`）。Agno 的 `expires_at` 只有字段，全包未检索到把 pending 置 expired 的写入者（`.../db/schemas/approval.py:20`）。Claude Code 的 dream 整合直接删除被证伪事实，未见 tombstone 或 superseded 记录补偿（`.../src/services/autoDream/consolidationPrompt.ts:51`）。EverOS 的 retire 未实现是代码内明确承认的 deferred（`.../extract_agent_skill.py:51`）。

**对照结论。** 参考证据支持系统级 profile §6 的立场：d1/R3 的 Grant 只能是单次、可核、带范围与回滚；session 级或持久策略级许可不能当 Grant；组织记忆的负经验必须进结构化 store，而不是 prompt。它进一步支持两条补强：Grant receipt 要绑定策略指纹并在策略变化时失效（Agno），记忆退役要有写入者或 tombstone（EverOS、Agno、Claude Code 的反例）。见 §3 C5/C6。

## 3. 对系统级报告的修正与补强

本节只列有 source 支撑的修正；没有证据的判断不改。每条都指向 [系统级 RSI profile](2026-11-15-system-level-rsi-profile.md) 的具体节，不重写其设计。

| ID | 修正或补强 | 证据 | 落到系统级报告的哪一节 |
|---|---|---|---|
| C1 | `loop_id` 不得用 `round`、`generation` 或任何既有序号字段别名实现；`intervention_id` 应是 opaque 标识，若需要迭代序号应另名 `iteration_index`。参考项目没有字面 `loop_id`，RSIHub 的 `round` 同时被 driver 与 anchor 元数据赋予不同语义，是直接反例。 | `references/RSIHub-d655429/src/evolve/driver.py:166`、`.../archive.py:223`、`references/rrsi-be50316/rrsi/loop.py:198` | §2.3、§3 的 `loop_id`/`intervention_id` |
| C2 | bundle 级 Δ 不得复制给任何成员；没有独立测量的成员只能标 `unverified`，不能持有成员级效应估计。RRSI 的 bundle→成员复制是已知偏差，ModularRSI 设计稿的整项干预口径支持同一否定规则。 | `references/rrsi-be50316/rrsi/history.py:36`、`references/ModularRSI-ed1e545/design/independent_modules_crossbatch_v1.md:49`、`:166` | §2.2、§7 的 bundle 规则 |
| C3 | `seeds[]` 必须是实际使用的 seed，不是「声明了 seed 字段」；需要同时记录 `seed_namespace`，并区分任务顺序 seed 与模型采样 seed。RSIHub 的 seed 字段恒为空、Harness² 的 `--seed` 只 shuffle，是两个反例。 | `references/RSIHub-d655429/src/evolve/evaluation/contract.py:223`、`references/harness2-1cfe254/docs/EXPERIMENTS.md:28`、`references/RSI-Anything-8ba44cd/tasks/code_repair/src/seed.py:3` | §2.4、§3 的 `seeds[]` |
| C4 | run 方差一节应明写聚合单位：task 是重采样单位，trial 或 attempt 不是独立样本；`run_count` 不能替代 cluster/ICC，K 与 `run_count` 不可互换。Jev、Harbor、Evo、ReviewBench 都按 task 或 round 分层，Hermit 的池化是反例。 | `references/JevAgentHarness-f293219/research/docs/PREREGISTRATION.md:23`、`references/harbor-0.25.0/src/harbor/utils/pass_at_k.py:33`、`references/evoagentbench-948a172/benchmark/src/utils/summary.py:78`、`references/hermit-0.1.0/hermit/evaluate.py:69` | §2.4、§3 的 `run_count`/`seeds[]` |
| C5 | `approval_event` 与 Grant receipt 应绑定 `policy_fingerprint` 或 `policy_digest`；策略、范围、次数或过期变化时旧 receipt 失效，且 `max_uses` 必须有消费记录。Agno 的 routine receipt 已这样做，`expires_at` 无执行者则是反例。 | `references/agno-3.1.12/libs/agno/agno/company/routines.py:366`、`.../company/declarations.py:32`、`.../db/schemas/approval.py:20` | §6.1 的 `approval_event` 字段 |
| C6 | 组织记忆的退役必须是有一等写入者的状态迁移或 tombstone，不能只加 `expires_at`/`status` 字段；被取代条目要保留 `superseded_by`，渲染只取 live 集。EverOS 的 retire 未实现、Agno 的 `expires_at` 无写入者、Claude Code 的 dream 直接删除，三个反例支持这条。 | `references/everos-1.5.1/src/everos/memory/strategies/extract_agent_skill.py:51`、`references/agno-3.1.12/libs/agno/agno/learn/schemas.py:599`、`references/claude-code-999.0.0-restored/src/services/autoDream/consolidationPrompt.ts:51` | §6.3 的组织记忆 |
| C7 | 许可证读法需要修正：RSIGym 仓库 `LICENSE` 实为 CC BY-NC 4.0，`SOURCES.md` 的 NOASSERTION 是 GitHub API 元数据，不是许可结论；autoresearch 的 README 写 MIT 但仓库无 LICENSE 文件，按默认版权不能复制；ModularRSI 主仓 Apache-2.0 与核心贡献 CC BY-NC 4.0 需逐文件确认。 | `references/RSIGym-c84f25d/LICENSE:1`、`references/autoresearch-228791f/README.md:92`、`references/ModularRSI-ed1e545/LICENSE-MODULARRSI.md:5`、[SOURCES](../../references/SOURCES.md) | §8 的 OD-12、§0.3 的许可证边界 |
| C8 | 系统级报告引用 ModularRSI 的槽位声明与整包验证时，必须标为设计稿，不能当作已实现能力；同文的设计开头已写「设计草案，待实现」。 | `references/ModularRSI-ed1e545/design/independent_modules_crossbatch_v1.md:3`、`:49`、`:166` | §3 的 `system_bundle`/`component_scope` 证据栏 |

C1 到 C8 都不改系统级报告的设计主张，只改「证据是 `A` 还是 `P`」「字段能不能复用旧名字」「反例是什么」三类表述；系统级报告里没有 source 支撑的字段与阈值保持原样。

## 4. 最小可实施切片

### 4.1 范围与约束

本切片只做 schema-only：在 `crates/rsi-eval-demo/schemas/res1-claim-1.schema.json` 的 `$defs/canonical_claim` 与其 canonical-only 子定义里登记 pending 字段，新增一份独立 fixture，并加结构测试。不改 active 根，不加 checker cap，不改旧 claim 行为，不改 `$defs/change`、`$defs/context`、`$defs/population`、`$defs/metric`、`$defs/horizon`、`$defs/scope`、`$defs/split`、`$defs/verifier` 这些被 active 根与 canonical target 共用的定义。

选择标准有三条：一，字段在至少两个参考项目里有可核对的结构或明确反例；二，字段只能落在 canonical-only 定义里，不扩大 active 根接受的语言；三，字段不带需要 owner 签署的阈值或 fail-closed 枚举，只登记形状与 `x-rsi-status`。按这三条，`system_bundle` 与 `bundle_members` 扩展被排除（`$defs/change` 被两个根共用，且测试已断言两侧 `change` 必须相等）；`potential_metric` 被排除（没有参考实现）；`project_id` 被排除（population digest 语义未签）；contamination 的 probe type 枚举被排除（S2 未签）。

### 4.2 字段表

| 路径 | 类型 | 归属 | 必填 | pending 标记 | 证据与用途 |
|---|---|---|---|---|---|
| `canonical_claim.loop_id` | string（非空）或 null | canonical envelope | 否 | `pending_m2` | 给一次闭环迭代稳定、不可复用的身份；参考项目无字面 `loop_id`，属 `D`；不得复用 `change.generation` |
| `canonical_claim.intervention_id` | string（非空）或 null | canonical envelope | 否 | `pending_m2` | 标识 loop 内一次干预；对应 RRSI 的 `edit_id`；ModularRSI 的 `born_gen` 只提供代数，不是干预 ID |
| `canonical_claim.loop_context_digest` | string（非空）或 null | canonical envelope | 否 | `pending_m2` | 冻结 harness、任务集、agent 与 verifier 的上下文；对应 RSIHub 的 contract_id 与 Harness² 的 harness 指纹 |
| `canonical_claim.feedback_from_claim_ids` | array（元素为非空 string）或 null，`uniqueItems` | canonical envelope | 否 | `pending_m2` | 记录本轮反馈来自哪些先前 claim；只做追溯，不测量反馈效应 |
| `canonical_claim.iteration_outcome` | object 或 null；见 4.2.1 | canonical envelope（`$defs/iteration_outcome`） | 否 | `pending_m2` | 记录被拒候选、拒绝原因与假设；对应 Life-Harness 的 `history` 与 ModularRSI 的 disposition ledger |
| `canonical_claim.condition_binding` | object 或 null；见 4.2.2 | canonical envelope（未来 `context`，本批留在 canonical） | 否 | `pending_m2` | 固定 base、后训练条件、revision 与 tokenizer；对应 RSIHub 的 model_identity 与 Agno 的 env/policy fingerprint |
| `canonical_budget.run_count` | integer ≥1 或 null | canonical budget（canonical-only） | 否 | `pending_m2` | 让整轮重复运行次数可见；与 K（task 内尝试）分开，不互相推导 |
| `canonical_budget.seeds` | array（元素为 integer ≥0）或 null，`uniqueItems` | canonical budget（canonical-only） | 否 | `pending_m2` | 记录实际使用的 seed；不得像 RSIHub 那样保留恒空字段 |
| `canonical_budget.seed_namespace` | string（非空）或 null | canonical budget（canonical-only） | 否 | `pending_m2` | 区分 seed 命名空间；对应 RSIHub 的 `seed_namespace`，并提示任务顺序 seed 与采样 seed 不同 |

`condition_binding` 的长久归属是 `claim.context`，但 `$defs/context` 被 active 根与 canonical target 共用，本批不能改；因此它先留在 canonical 顶层的 pending 字段里，等 M2 context ADR 签署后再迁移，不建第二份。`run_count`/`seeds`/`seed_namespace` 放在 `$defs/canonical_budget`，该定义只被 canonical target 引用，改它不扩大 active 根。

#### 4.2.1 `iteration_outcome` 子对象

必填只有 `outcome`；`outcome` 取 `accepted`/`rejected`/`invalid`/`eval_error`/`retryable`/`not_run` 六值，来源是 Life-Harness 的 decision 四值，加 ModularRSI 的 retryable，再加 RSI 的 not_run（预算耗尽或未执行）；该枚举登记为 `pending_m2`，在 M2/M3 ADR 签署前不是 fail-closed 标准。

可选 `reason`（string 或 null）、`hypothesis`（string 或 null）、`superseded_by`（非空 string 或 null）。对象闭合，`unevaluatedProperties: false`；整个定义带 `x-rsi-status: pending_m2`。

#### 4.2.2 `condition_binding` 子对象

出现时必填 `condition_digest`（非空 string）；可选 `base_model`、`post_training_condition`，均为 string 或 null。它只补 `context.model_binding` 与 `budget.design` 尚未覆盖的后训练条件，不复制已有的 `model_id`/`model_revision`/`tokenizer_profile_hash`/`price_version`；`model_revision` 与 `tokenizer_profile_hash` 的唯一家仍是 `$defs/design`，`condition_binding` 不重复声明。对象闭合，`unevaluatedProperties: false`；整个定义带 `x-rsi-status: pending_m2`。

### 4.3 fixture

新建 `crates/rsi-eval-demo/tests/fixtures/res1_claim_canonical_loop_v1.json`，内容等于现有 `res1_claim_v0.json` 加九个新字段，并使用 canonical 预算枚举（`design_match=not_checked`、`usage_match=not_checked`）证明 canonical target 的形状。另保留 `res1_claim_system_v0.json` 作为 checker-neutral fixture：它用 active 根旧预算值（`design_match=true`、`usage_match=known`），证明新字段不改变 `request_digest`，且 checker 忽略 schema-only 字段。不得改 `res1_claim_v0.json`：现有 `fixture_matches_the_minimal_c1_shape` 测试钉死了它的顶层键与 budget 键，任何新增都会让该测试失败。

顶层键（排序后 18 个）：`budget`、`change`、`claim_family`、`claim_id`、`condition_binding`、`declared_grade`、`evidence_level`、`expires_at`、`feedback_from_claim_ids`、`intervention_id`、`iteration_outcome`、`loop_context_digest`、`loop_id`、`measured_at`、`profile`、`schema_version`、`splits`、`verifier`。

budget 键（排序后 5 个）：`design_match`、`run_count`、`seed_namespace`、`seeds`、`usage_match`。

fixture 复用现有 `claim_id: res1-c1-fixture-001` 与其余已知字段，唯一目的是断言新增字段不改变 `request_digest`；它不是第二份可发布 claim。该 fixture 不对 active 根做结构校验，只用于 canonical target 与 checker-neutral 断言。

期望 checker 结果：`valid=true`、`effective_grade=C1`、`findings=[]`、`caps` 只有一条 `profile → C3`、`request_digest` 与现有 fixture 完全相同、`defeater_summary` 全 0、`lineage.generation=0` 且 `parent_resolved=false`。

### 4.4 结构测试

新增测试放在 `crates/rsi-eval-demo/tests/res1_schema.rs`，不新建测试文件，复用现有 `schema()`/`def()`/`required_of()` 辅助函数。

| 测试名 | 断言 |
|---|---|
| `canonical_loop_fields_are_declared_and_optional` | 六个 canonical 顶层字段都在 `$defs/canonical_claim.properties` 里；三个 budget 字段都在 `$defs/canonical_budget.properties` 里；九个字段都不在各自 `required` 中；每个字段或其 `$ref` 目标带 `x-rsi-status: pending_m2`；`$defs/iteration_outcome.required == ["outcome"]`、outcome 六值、`unevaluatedProperties=false`；`$defs/condition_binding.required == ["condition_digest"]`、`unevaluatedProperties=false`；`canonical_claim.allOf` 仍为 5 条且 `required_of(canonical_claim) == required_of(root)` |
| `canonical_loop_fields_stay_out_of_the_active_root` | active 根 `properties` 不含 `loop_id`/`intervention_id`/`loop_context_digest`/`feedback_from_claim_ids`/`iteration_outcome`/`condition_binding`；`$defs/budget_active.properties` 不含 `run_count`/`seeds`/`seed_namespace`；`$defs/change.properties` 的键集仍是 `case_id`/`baseline_digest`/`candidate_digest`/`diff_scope`/`mutation_kind`/`recursion_degree`/`impact_radius`/`external_anchor`/`generation`/`parent_claim_id`/`approval_grant`/`bundle_members`；`$defs/context.properties` 仍不含 `condition_binding` |
| `canonical_loop_fixture_matches_declared_shape` | 读取新 fixture，断言顶层键排序后恰为 4.3 的 18 键、budget 键排序后恰为 5 键；每个顶层键都在 canonical 顶层属性里；每个 budget 键都在 `$defs/canonical_budget.properties` 里；`loop_id`/`intervention_id`/`loop_context_digest` 非空；`feedback_from_claim_ids` 元素唯一且非空；`seeds` 为唯一非负整数；`iteration_outcome.outcome` 在六值内；`condition_binding.condition_digest` 非空 |
| `canonical_loop_fixture_is_checker_neutral` | `check_value` 对新 fixture 返回 `valid=true`、`effective_grade=C1`、`findings=[]`、`caps` 恰为 `[("profile","C3")]`、`request_digest` 等于 `res1_claim_v0.json` 的 digest、`defeater_summary` 为默认值、`lineage.generation=0` 且 `parent_claim_id=None` |
| `canonical_loop_pending_status_is_registered` | `X_RSI_STATUS_VALUES` 保持六值；schema 内所有 `x-rsi-status` 都在该常量内；不存在 `pending_m3`；`iteration_outcome`/`condition_binding` 均为 `pending_m2`；若 owner 以后要 `pending_m3`，是 RD-04 的单独扩展，不在本切片内 |

现有测试不扩 `X_RSI_STATUS_VALUES`；`pending_m3` 被明确禁止，九个新字段统一标 `pending_m2`，避免引入未签的第七个状态值。

### 4.5 不做什么

不改 active 根：不加 `required`，不加根 `allOf` 条件，不加新 enum 到根。

不加 checker cap：`run_count`、`seeds`、`loop_id` 等都不进 `cap_findings`，`valid=true` 与 `effective_grade` 不变；`request_digest` 不因这些字段变化。

不改旧 claim 行为：现有 `res1_claim_v0.json` 不改；`fixture()` 仍只读它；新 fixture 由新测试单独读取。

不扩共用定义：`$defs/change`、`$defs/context`、`$defs/population`、`$defs/metric`、`$defs/horizon`、`$defs/scope`、`$defs/split`、`$defs/verifier` 一律不动；`bundle_members` 的条目扩展留给 M2 ADR。

不写阈值：`run_count<3` 的 cap、ICC、family 聚类、`seeds` 的独立性判据都不进本批；它们仍是 owner 未签项。

不写 `potential_metric`、`system_bundle`、`project_id`、contamination probe 枚举；这些字段在 §5 登记为后续决策。

## 5. Owner 决策

以下全部未签；编号 `RD-xx` 是本报告新增的评审引用，不替代系统级 profile 的 `OD-xx`，括号内给出对应关系。

| ID | 待签项 | 选项与影响 |
|---|---|---|
| RD-01 | loop 身份的命名与键形状（对应 OD-02） | `loop_id` 用 opaque string，还是 `run_id` 加 `iteration_index` 的组合；是否保留 `intervention_id` 作为独立字段。影响 claim 能否与 M3 的 run/iteration 对齐。 |
| RD-02 | 新增字段的 M2/M3 ADR 归属（对应 OD-13） | loop 五字段走 M3 ADR；`run_count`/`seeds`/`seed_namespace` 走 BudgetContract ADR；`condition_binding` 走 M2 context 或 BudgetContract ADR。是否同意该分配。 |
| RD-03 | 本批是否进 v0.1（对应 OD-11） | 只做 canonical-only pending 字段，还是同时切根。建议只做 canonical-only；切根是独立的 MINOR/MAJOR 变更。 |
| RD-04 | 是否引入 `pending_m3` 作为第七个 `x-rsi-status` 值 | 本批不引入：九个字段统一 `pending_m2`，`X_RSI_STATUS_VALUES` 保持六值，测试显式禁止 `pending_m3`。若 owner 要按 M3 ADR 细分，需扩词表并同批改测试常量与字段注解。 |
| RD-05 | bundle 成员归因是否进 M2 ADR（对应 OD-01/OD-08） | 需要协调修改 `$defs/change` 与两侧根；本批不做。是否允许成员级 `attribution_status`，还是只允许 bundle 级 `BUNDLE_EFFECT`。 |
| RD-06 | `seeds` 的语义（新增） | 记录 per-run seed 还是 per-trial seed；任务顺序 seed 与模型采样 seed 是否分成两个字段；`seed_namespace` 是否足够表达不支持 seed 的情形。 |
| RD-07 | `run_count<3` 先 warning 还是直接 C1 cap（对应 OD-07） | 本批不加 cap；若 owner 要 cap，需要先签阈值与生效范围。 |
| RD-08 | 许可证与法务（对应 OD-12） | RSIGym 按 CC BY-NC 4.0 处理，只能借结构/思想并署名；autoresearch 无 LICENSE，不能复制；ModularRSI 逐文件区分 Apache-2.0 与 CC BY-NC 4.0；Claude Code 还原树不可复制；ATIF 是 Harbor 上游规范，需按上游许可单独登记。是否做 clean-room 重写需法务确认。 |

## 6. 覆盖与限制

**覆盖。** 本轮深读 22 个项目，覆盖 RSI loop、评测/harness、host/批准/记忆三条线；`references/` 里其余 28 个项目没有在本轮深读，包括 EvoOntology、HiRoute、Raven、hindsight、MemOS、SkillOpt、superpowers、spec-kit 等。它们可能包含 loop 或记忆结构，本文不据此下结论。

**未读到的文件。** RSIHub 的 evaluator execution 与 driver 全量、RSIGym 的 benchmark_server/train_server、Harbor 的 separate verifier 实现与 network policy、Jev 的 test split 实现与 registry guard 全量、ModularRSI 的 composer 与 online_evo 全量、RSIAgent 的 explore 记忆、OpenResearch 的 Rust 强制实现、Codex Guardian 的评分存储与 TTL、Agno 的部署侧 expired sweeper、DSH 的 last-good catalog consumer、Claude Code 的 TEAMMEM 同步与合并语义、EverOS 的 everos-mcp 独立仓库。

**inferred 的结论。** 以下判断是「在所读代码与文档中未发现」，不是穷尽证明：没有任何项目实现 ICC、cluster-robust CI 或 family 建模；没有任何项目实现 per-trajectory 生产阶段 provenance receipt；没有任何项目把潜力代理做成 proxy→construct→target 的效度链；没有任何项目提供统一 per-tool 或 per-trajectory taint 传播模型。若要推翻，需要读到相反实现或测试。

**核验限制。** 本轮没有运行任何参考项目的代码、测试或 CLI；`A` 只表示静态读到，不表示实测通过。抽样复核了 15 条 findings 的 quote 与行号，其余沿用三路深读的 confirmed/partial 状态；三路 findings 没有标 refuted 的条目。

**许可证限制。** 本文只做结构研究，不复制代码、不引入依赖、不把参考项目纳入 Curia 受管面。RSIGym 是 CC BY-NC 4.0，autoresearch 无 LICENSE，ModularRSI 核心贡献是 CC BY-NC 4.0，Claude Code 还原树无授权；这些项目的结构可以读、可以独立重写，文本与代码不能复制。

## 相关

- [系统级 RSI 的 claim 轮廓](2026-11-15-system-level-rsi-profile.md)
- [RES-1 claim 标准收口](2026-11-15-res1-claim-schema-consolidation.md)
- [RES-1 设计](../plans/2026-11-13-res1-design.md)
- [RSI 参考项目深挖](2026-11-14-reference-projects-deep-dive.md)
- [RES-1 就绪评审](2026-11-14-res1-readiness-review.md)
- [参考项目来源与版本记录](../../references/SOURCES.md)
