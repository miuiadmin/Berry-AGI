# RES-1 C2 anchor readiness：硬条件、候选任务源、当前差距与最小 pilot

Type: survey
Status: current
Updated: 2026-11-16

一句话说明：按 2026-11-15 的 draft 与代码，C2 anchor 是「预注册非劣 margin + 零事件 exact 上界」的复合条件，5 条只是 tripwire、29/59 是 δ=10pp/5pp 的 `n_req(δ)`；仓内与全部公开源都不能提供 real_task + sealed_read + 许可清楚的 29/59 条 anchor，C2-eligible 实为 0，所有阈值与 A/B/C 选择仍待 owner 签署。

## 0. 问题、方法与边界

### 0.1 问题

RES-1 已有设计、S2 阈值、S2 pilot、离线构造、anchor manifest 与 anchor 仿真，但缺一份把「C2 anchor 到底要求什么、现在有没有、差多少、最小怎么补」收在一处的 readiness 研究。

本文回答五个问题：C2 anchor 的硬条件是什么；29/59 到底是什么量的什么；候选任务源能否满足；当前池与外部源的真实差距在哪；拿不到 59 条时还有哪些可说的降级路径。

本文只做 readiness 研究，不下载数据、不运行真实 anchor、不写 fixture、不替 owner 签署，也不改任何现有文档或代码。

### 0.2 方法与核验

三路 findings 并行：硬条件与代码实现面、外部任务源与许可证面、owner 决策与 sign-off 面。每条 finding 带 `source_path:line`、逐字 quote 与 confidence；综合阶段对关键行重开文件核对。

本文把「机械 C2」与「证据 C2」区分开：`--res1-check` 在零签署下也会对无顶层 anchor 对象的 C2/C3 improvement 追加 `W_ANCHOR_NOT_MODELED` 并封 `anchor.not_modeled` C1，机械子集自洽仍只表示 envelope 自洽，不表示 anchor 证据成立；本文按证据 C2 评估。

### 0.3 证据标签与读法

`A` = 仓库/代码/文档已有实现或明确记录；`P` = 方法学公式；`D` = ORSI 设计判断；`G` = 缺口。`unverified` = 未拿到官方页面或书面许可，不得按记忆补数。

### 0.4 边界

本文不把任何 29/59、14/19、δ、margin、rule、direction 写成已生效；不替 owner 选 A/B/C；不把公开 benchmark 或 synthetic 任务写进 C2；不把 `--res1-check` 的 `valid=true` 当 C2。外部许可证状态只表示「当前登记状态」，不是法律意见。

## 1. C2 anchor 硬条件 checklist

C2 是合取，不是「凑够 5 条」。主效应、预算、verifier、污染与 anchor 五项任一不满足都降级，anchor 只是 guardrail 之一（[设计](../plans/2026-11-13-res1-design.md) §3.3、§5.8；[CS](2026-11-15-res1-claim-schema-consolidation.md) §2.11）。

下文简称：`[设计]`、`[S2]`、`[S2 pilot]`、`[S1 决策包]`、`[CS]`、`[离线]`、`[manifest]`、`[sim]`、`[readiness]`、`[schema]`、`[checker]`、`[plan]`、`[README]`、`[portfolio]`、`[profile]`、`[refdeep]` 的解析见文末「相关」。

| # | 条件 | 硬要求 | 机械检查 / 现状 | source |
|---|---|---|---|---|
| 1 | 主效应 | 配对 delta 的 CI 排除 0 且点估计达到预注册 MID；含 0 → C1/direction-only，未达 MID → 方向一致但非实质 | `--res1-check` 未建模主效应精度，只有 caveat 自述 | [设计](../plans/2026-11-13-res1-design.md) §3.3、§4.10；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 3931 |
| 2 | anchor 样本量 | `anchor_n ≥ max(5, n_req(δ))`；5 是 tripwire 覆盖下限，10 是族级率描述门，29/59 是 δ=10pp/5pp 的零事件 `n_req` | `--res1-plan` 编码前件并提示 5–9 冲突；checker 不硬编码 5/10/29/59 | [S2](2026-11-14-res1-s2-thresholds.md) T-01/T-02；[plan](../../packages/orsi-eval-demo/src/res1_plan.rs) line 1082（5–9 warning）、line 1592（C2 前件） |
| 3 | margin / rule / direction | 预注册非劣 margin δ；`point_only_rejects` 看 point>δ、`point_or_upper_rejects` 看 upper>δ；direction 固定 `degradation_is_positive`，正 delta 为退化 | schema 两 rule 平权、无默认；`point≤δ<upper` 归属仍待签。但 checker 当前对 `point_or_upper_rejects` 的 `point≤δ<upper` 直接 REJECT（line 2632–2650），`--res1-anchor-sim` 也按字面 T-03 规则编码（`point_or_upper_is_literal_t03_row`，`c1_rate=0`）；这与 T-03 的暂定 C1/insufficient 读法冲突，owner 未签前不能把现有行为当已解决 | [S2](2026-11-14-res1-s2-thresholds.md) T-03/T-04；[schema](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json) `non_inferiority`；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 2632–2650 |
| 4 | 测量状态 | anchor 必须 measured，baseline 与 candidate 两臂都跑；单臂不能测回归 | 单臂 cap C1；same-code cap C1/mechanism_only；`task_count` 须覆盖 `measured_n + same_code_count`。缺 `task_count` 默认 0，`task_count>0` 守卫使 `E_ANCHOR_TASK_COUNT` 直接跳过（line 2223） | [checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 2559、2306、2223 |
| 5 | frozen | `freeze_state=frozen`、`frozen_at ≤ measured_at`、有 dated `freeze_receipt` | 缺或未冻结或冻结晚于测量报 `W_ANCHOR_UNFROZEN` 并 cap C1；receipt 只是本地计算回执 | [README](../../packages/orsi-eval-demo/README.md) line 391；[manifest](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md) |
| 6 | provenance | `provenance_class=real_task`；public benchmark 强制 direction_only，synthetic 只 mechanism_only；无 provenance 不进 C2+ | `W_ANCHOR_PROXY` cap C1/direction_only；anchor split 缺省或 null `provenance_class` 报 `W_ANCHOR_PROVENANCE_MISSING` 并 cap `anchor.provenance_missing` C1（显式 `real_task` 不 cap）；gate/train/transfer 等非 anchor split 的 provenance 仍未建模、缺省按 `real_task` | [设计](../plans/2026-11-13-res1-design.md) §6.7；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 1292–1310、2728–2747、2783 |
| 7 | exposure | `exposure_status=sealed_read`；被 gate/selection/feedback 读过即 cap C1 | `not_exposed` 声明在机械检查里也不够；anchor 不可 `selection_eligible`/`feeds_mutation_feedback` | [checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 2383、2395；[manifest](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md) |
| 8 | disjoint | 与 gate/train/confirmation/sealed 的 task-ID 交集为 0；transfer overlap 只允许到 C2；`checked_digest` 必须等于目标 split 当前 `task_set_digest` | 交集按目标 role cap；stale digest 在 overlap>0 时才会报 `W_ANCHOR_DISJOINT_STALE` 并 cap C1；checker 先 `if task_overlap_count == 0 { continue; }`，0-overlap 且 stale 的条目不会报；只按 task_id，不查内容/血缘；`disjoint_from` 省略时只查相同 `task_set_digest`（line 2501–2513），未声明的 partial task overlap 不检查 | [checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 2402–2405、2445、2493、2501–2513；[README](../../packages/orsi-eval-demo/README.md) line 432 |
| 9 | verifier | `VQ=ADMITTED`（含 M2x verified 的 VQ-G5/G6）、`VI2a`、`same_source=false`、独立 verifier receipt | M2a 在 macOS 只有 convention sealed 与未 verified 的 G5/G6，本地最高 C1；JVR 只 diagnostic_only，不进 C2 | [设计](../plans/2026-11-13-res1-design.md) §5.6、§5.8、§5.2 |
| 10 | 预算 | `design_match=matched` 加成本非劣；`usage_match=unknown` 记 UNSCORED；`verification_budget` 覆盖 impact_radius，超出评测前 REJECT | checker 只做 design_match bool + usage known/unknown，floor 与 verification_budget 未建模 | [设计](../plans/2026-11-13-res1-design.md) §8.1、§8.4；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 3931 |
| 11 | 污染 | `confirmed` 排除且不能 C2+；`suspected`/`unknown` 只 direction-only；`no_evidence_detected` 需 detection probe sensitivity | checker 未建模 contamination | [设计](../plans/2026-11-13-res1-design.md) §6.7；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 3931 |
| 12 | family | 每族至少 `min_per_family` 条（选样下限）；族数少于 10 只报族级，不用 CR2，不报「总体显著」 | `--res1-anchor-manifest` 按族 round-robin 选样并报 `insufficient`；10 families 是 pilot 目标，不是已签 C2 硬条件 | [manifest](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)；[设计](../plans/2026-11-13-res1-design.md) §4.8 |
| 13 | profile | C2 需 Full；Lite 最高 C1 | 缺层级标注按 Full 缺字段记 insufficient | [设计](../plans/2026-11-13-res1-design.md) §11.3 |
| 14 | claim 侧绑定 | C2+ 是否条件必填 `anchor`/`plan_ref`/`verification_budget`/`contamination` 未签 | 当前缺 anchor 对象发 `W_ANCHOR_NOT_MODELED` 并追加 `anchor.not_modeled` C1（C2/C3 降 C1，C4 仍由 `E_C4_NOT_OPEN` 处理）；删除顶层 anchor 可把已测 REJECT 洗成 valid/C1，改判归 R1-3 | [CS](2026-11-15-res1-claim-schema-consolidation.md) §2.11；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 3937 |

两个必须同时读的边界。第一，设计 §3.3 允许「≥5 条」进入 C2，但 §5.2 要求零事件上界压到 margin 以下；`0/5` 单侧 95% 上界约 45.1%，所以 5 条在 10pp margin 下不成立，两个条款当前自相矛盾，owner 必须先选 A/B/C（[设计](../plans/2026-11-13-res1-design.md) line 524；[S2](2026-11-14-res1-s2-thresholds.md) line 54；[plan](../../packages/orsi-eval-demo/src/res1_plan.rs) line 1082、1592）。

第二，`--res1-check` 的 anchor coverage 只与 claim 自带的 `min_anchor_n` 比较，不把 `min_anchor_n` 与 δ/`n_req` 对照，也不重算 `upper_bound_pp`；一个 claim 可以写很低的 `min_anchor_n` 或自报 upper 而通过结构检查（[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 2185–2196、3939；[S2](2026-11-14-res1-s2-thresholds.md) line 54）。

## 2. 候选任务源矩阵

结论先说：没有公开源能作为 C2 anchor。设计把 `provenance_class=public_benchmark_proxy` 强制为 direction-only、最高 C1（[设计](../plans/2026-11-13-res1-design.md) §6.7；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 2353），而 C2 anchor 需要 real_task + sealed_read + 许可清楚的独立任务。公开 benchmark 的题目与 gold 长期公开，天然不满足 sealed_read（[portfolio](2026-11-12-benchmark-portfolio-evaluation.md) line 251）。

「能否满足 29/59」列的含义：数量上能否凑出 29/59 条任务；全部公开源在数量上多数够，但在 C2 语义上无一满足。

外部行的 task 数、许可证与 post-cutoff 主要来自 [portfolio](2026-11-12-benchmark-portfolio-evaluation.md) 与 2026-11-15 的官方页面探测；未给 URL/访问日期的数量（尤其 APPS 10,000、CodeContests、RepoBench）标为候选线索，不用于 29/59 规划。CrossCodeEval 因 404/401 与版本/许可未确认，已排除出候选池。

| source/version | task 数 | family | post-cutoff | 许可证 | 污染 | 获取路径 | 能否满足 29/59 | 阻塞 |
|---|---|---|---|---|---|---|---|---|
| 仓内 toy/real/shared/isolated | 约 49 个 case ID：toy 12（dev 3/gate 3/anchor 4/transfer 2）、real 22（18+4）、shared/isolated 各 14 | toy 4 family（其中 anchor 2 family）；跨 fixture anchor 家族 5；全部 fixture 家族标签 8 | 否 | Apache-2.0 workspace；仓根无 LICENSE，已有 THIRD_PARTY_NOTICES | 低（toy）但 synthetic/same-code | 仓内 fixture | 数量不足且 0 条 C2-eligible | real_task=0；real suite 6 anchor 同码；shared/isolated 各 6 synthetic 且 `anchor_frozen=false` |
| HumanEval | 164 | 函数级 coding | 否 | MIT | 高（长期公开） | direct parquet→JSONL | 数量够、只能 C1 | public_benchmark_proxy；公开 gold |
| MBPP sanitized | 257 | 函数级 coding | 否 | CC-BY-4.0 | 高 | direct parquet | 数量够、只能 C1 | public proxy；与 HumanEval 同族 |
| BigCodeBench v0.1.4 | 1,140 | 真实库 API coding | 无 time-split | Apache-2.0 | 高（gold 公开） | direct parquet；仓内 18 例快照 | 数量够、只能 C1 | public proxy；无时间切分 |
| SWE-bench Lite | 300 | repo patch | 否 | HF card 无 license，repo MIT 覆盖范围未清 | 高 | direct 但需 Docker/checkout | 数量够、只能 C1 | 许可未清 + 运行时 |
| SWE-bench Verified | 500 | repo patch | 否 | HF card 无 license | 高 | Docker/checkout | 数量够、只能 C1 | 许可未清 + 运行时 |
| Aider Polyglot | 225 / 6 languages | repo patch / Exercism | 否 | repo Apache-2.0；Exercism 逐题许可未清 | 高 | git + Docker | 数量够、只能 C1 | 逐题许可未清 |
| LiveCodeBench release_v6 | 1,055（release_v6；「至 2025-04」unverified，见 §7 第九） | 竞赛 coding | 条件（取决于候选模型 cutoff） | repo MIT 与 HF card `cc` 冲突 | 中（时间切分） | blocked，4.49 GB 单文件超 200 MB | 数量够、只能 C1 | 许可冲突 + 体积；时间切分仍非 sealed |
| DS-1000 | 1,000 | 数据科学补全 | 否 | CC-BY-SA-4.0 share-alike | 高 | direct | 数量够、只能 C1 | share-alike 派生 + 无顶层 id |
| APPS | 10,000 | 竞赛 coding | 否 | MIT | 高 | blocked，1.29 GB | 数量够、只能 C1 | 公开 gold + 体积 |
| CodeContests | 未在此列 | 竞赛 coding | 否 | CC-BY-4.0 | 高 | blocked，7.62 GB / 44 shards | 数量够、只能 C1 | 体积 + 公开 gold |
| RepoBench | 未在此列 | 仓库级补全 | 否 | HF card 裸 `cc` | 高 | blocked | 不能 | 无执行 verifier + 许可未清 |
| CrossCodeEval | unverified | 跨文件补全 | unverified | unverified | unverified | 官方页 2026-11-15 探测 404/401（URL 见 §7 第九） | excluded from candidate set | 版本、任务数、许可均 unverified，不进候选池 |
| BFCL v3 simple/multiple/live-simple/parallel | 400/200/258/200 | tool-call | live-simple 有时间窗 | HF Apache-2.0，再分发待法务 | 高 | builtin/direct | 数量够、只能 C1 | public proxy；derived matcher |

外部源的共同限制：BFCL 结果固定 `public_benchmark_proxy`/最高 C1，不能反哺 anchor C2；任何来自公开 benchmark 的 29/59 条任务都只能支撑 C1，任务数量达标不等于 C2 可达（[S2 pilot](2026-11-14-res1-s2-pilot-design.md) line 126；[离线](2026-11-15-res1-offline-pilot-construction.md) line 142）。

## 3. 当前差距

### 3.1 仓内任务池

仓内 anchor 池：toy 12 个 case、4 family（其中 anchor 4 条、2 family；`fixtures/tasks.json`）、real suite 6 条 same-code、shared/isolated 各 6 条 synthetic；跨 fixture anchor 家族并集 5（auth/search/arithmetic/text_repeat/date_offset），全部 fixture 家族标签 8。旧快照的「6 条 toy anchor」与 real suite 的 6 条 same-code anchor 只是数值巧合、口径不同，不能相加或互相替代。没有 10-family frame，也没有 59 条 anchor-eligible 任务（[S2 pilot](2026-11-14-res1-s2-pilot-design.md) line 137 仍写「4 family、6 条 toy anchor」，按当前 fixture 复核为 toy 4 条 anchor；[README](../../packages/orsi-eval-demo/README.md) line 737）。

real suite 的 6 条 anchor 用 candidate canonical code 作 baseline，`6/6 -> 6/6` 是 same-code sanity check，报告记 `anchor_measured=false`、`anchor_retained=false`（[README](../../packages/orsi-eval-demo/README.md) line 546）。

shared 与 isolated suite 的 anchor 是 synthetic 且 `anchor_frozen=false`，isolated 明说「synthetic direction-only set, not a frozen hold-out」（[README](../../packages/orsi-eval-demo/README.md) shared 段 line 666、isolated 段 line 694；`fixtures/shared/isolated_suite.json` 的 `anchor_frozen=false`）。

仓内全部 case ID 约 49 个（12 toy + 18 BigCodeBench + 4 Aider + 15 shared/isolated 唯一 ID；shared 与 isolated 各 14 条、交集 13），达不到每 detection type 29/59；[离线](2026-11-15-res1-offline-pilot-construction.md) line 173 记 48，按当前 fixture 复核为 49；synthetic 可凑 n 但同作者、分布不代表性（[离线](2026-11-15-res1-offline-pilot-construction.md) line 173）。

因此 C2-eligible 的 real_task anchor 实为 0：现有 anchor 分别落在 same-code、synthetic、未冻结或 toy 四类，全部只能 C1/mechanism_only（[设计](../plans/2026-11-13-res1-design.md) §5.7、line 569）。

### 3.2 外部源

公开 benchmark 全部是 `public_benchmark_proxy`，gated 源答案隐藏或依赖 LLM judge，blocked 源体积或许可不可用，judge-only 源不能作确定性 verifier（[portfolio](2026-11-12-benchmark-portfolio-evaluation.md) §3、§7）。

在污染控制上更好的有三条：LiveCodeBench 用发布日期做时间切分、BFCL v3 live-simple 有时间窗、AssistantBench 的 test 答案隐藏（dev 有 gold）；但三者都不是 sealed，也都不能当 C2 anchor（[portfolio](2026-11-12-benchmark-portfolio-evaluation.md) line 251、§7）。

「catalog 有 URL」不等于「可取到 anchor 任务」：gated 6、docker 8、git 7、blocked 11 共 32 条未下载，本地字节为 0（[portfolio](2026-11-12-benchmark-portfolio-evaluation.md) line 253）。

### 3.3 许可

仓根当前没有 `LICENSE` 文件，只有 `Cargo.toml` 的 Apache-2.0 声明；已有 [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md)（含 BigCodeBench v0.1.4 的 18 条与 Exercism/Aider 的 4 条），再分发新增第三方 anchor 任务前需补根 `LICENSE`，并核对、扩充该 notices（[离线](2026-11-15-res1-offline-pilot-construction.md) line 29）。

许可未做 legal review：DS-1000 的 SA 继承、GAIA 的 NOASSERTION、LiveCodeBench 的 MIT-vs-cc、SWE-bench 的 HF card 缺 license、Aider/Exercism 逐题许可、BFCL 再分发均未拿到书面确认；RSIGym 是 CC BY-NC 4.0，不能商用（[portfolio](2026-11-12-benchmark-portfolio-evaluation.md) line 44、§7）；ModularRSI 主仓 Apache-2.0、核心贡献是 CC BY-NC 4.0，不能商用（[离线](2026-11-15-res1-offline-pilot-construction.md) line 187；[refdeep](2026-11-15-system-rsi-reference-deep-dive.md) C7）。

登记许可不等于 cleared；C2 需要逐 task 的 source URL、license、instruction/gold/test patch source、collection date、transformation history 与 pinned digest（[设计](../plans/2026-11-13-res1-design.md) line 605）。

### 3.4 family 数

当前 toy 只有 4 family（其中 anchor 2 family）；跨 fixture anchor 家族并集 5；全部 fixture 家族标签 8；都少于 10，族数少于 10 时只报族级结果，不用 cluster-robust 调整 CI，也不报「总体显著」（[设计](../plans/2026-11-13-res1-design.md) line 474）。

10 families 是 pilot Phase 2 外部池目标，不是已签 C2 硬条件；`min_per_family` 取值与「每族至少 1 条」仍待 owner 决定（[S2 pilot](2026-11-14-res1-s2-pilot-design.md) line 52 的 Owner 决策；[manifest](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)）。

### 3.5 verifier 与预算

C2 需要 M2x verified 的 VQ-G5/G6 与 VI2a，当前 M2a 在 macOS 只有 `convention`，不提供 C2；本地默认最高 C1/mechanism_only（[设计](../plans/2026-11-13-res1-design.md) line 96、§5.8）。

`verification_budget` 未建模，也没有任何单元成本实测：BudgetAuthority 只有 Tokens/WallMs，USD 只能 post_hoc，human hours 与 sealed hours 无实测（[readiness](2026-11-14-res1-readiness-review.md) §5、§6；[离线](2026-11-15-res1-offline-pilot-construction.md) §4）。

### 3.6 「有数据就能跑」与「没有就不行」

A1/B0/C1 仿真可用现有 fixture 与本地工具（A1 仍要先写 `anchor-frame.json`），产物一律标 provisional，不能作 C2 输入。CT1 Stage 1（反恒真门）不是现有 fixture 直接可跑：仓库当前没有 `fixtures/contamination/`，需先构造 `fixtures/contamination/p01/` 并准备 cl100k_base 本地 tokenizer（[readiness](2026-11-14-res1-readiness-review.md) §4 第 6 条；[离线](2026-11-15-res1-offline-pilot-construction.md) line 15、line 62、line 66）。

没有就不行的：29/59 条 anchor-eligible real_task 与书面许可；Linux M2x verified backend（VI2a/VQ-G5/G6）；真实 stochastic harness（B1 的 σ_d/ICC）；第二/第三标注者与独立 operator；外部 auditor 与第二 principal。缺这些时只能 B0-only/本地 C1，或把 anchor C2 标 provisional/blocked（[S2 pilot](2026-11-14-res1-s2-pilot-design.md) line 64；[readiness](2026-11-14-res1-readiness-review.md) §6）。

## 4. 最小 C2 pilot

最小 pilot 的目标是把 anchor C2 从「规划算术」推到「可复核证据」。四段按依赖顺序：A1 先冻结任务集，B0/B1 估 σ_d/ICC，C1D1 校准阈值与端到端对齐，最后才是真实 anchor 评测。

| 步骤 | 做什么 | 规划样本 | 停止规则 | 产物 | 失败条件 |
|---|---|---|---|---|---|
| A1 | 先写 `anchor-frame.json`，再生成嵌套 manifest、`task_set_digest`、`selection_digest`、`freeze_receipt` 与 task-ID disjoint | 12 manifest = 仓内 frame × 4 集（5/10/29/59）+ 2 个外部 frame × 4 集；仓内池不足 59，repo 59 若生成预期 `insufficient`；每 manifest 20 条漂移断言 = 240；同 seed 重放 3 次 | digest 不可复算或负例未 100% 命中即停；ok 口径只覆盖仓内 5/10/29 与外部 8 个 manifest，repo 59 的 `insufficient` 不算失败 | 12 manifest（含预期 insufficient 的 repo 59）、freeze receipt、交集报告 | 仓内 5/10/29 或外部 frame 任一 manifest `status != ok`；`E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK` 负例漏网 |
| B0 | 确定性 plumbing：跑 shared/isolated 各 14 条任务（6 gate/6 anchor/2 transfer），baseline vs candidate 2 臂；4 个 isolated 候选只用于 selection-suite 多候选判别，不进入 B0 的 2 臂矩阵 | 14 tasks × 2 臂 × K=3 = 84 trials（S2 pilot 的 15 是规划占位；按 15 则 90）；σ_run=0 | 不可估即写 `not_estimable`，不记 0 | σ_d/p_d/σ_run 点估计与 CI（provisional） | 把 σ_run=0 当真实 harness 方差；把 S2 pilot 的 15×4 候选与 B0 的 14×2 臂混读 |
| B1 | 真实 stochastic harness：估 σ_d、discordance、run 方差与 ICC | 15 tasks（3 族×5）×2×3=90；扩到 30 tasks（10 族×3）×2×3=180；run 方差>10% 扩到 30×K=5=300 | run 方差>10% 或 MDE 规则触发即扩样；无预算即停 | σ_d/ICC bootstrap CI、`res1-plan` 实测输入 | 无真实 harness；σ_d 不可估却仍用于签 n |
| C1D1 | C1 仿真（已知退化 Monte Carlo）+ D1 saved-prediction 端到端 | 主网格 7×4×8×5×10,000；D1 59×5×3=885 次注入 | 任一 golden 失败即停 | 11/11 零事件界与 4/4 `n_req` golden、885 条 run | BFCL/toy proxy 被当 anchor C2；MC 被当 power proof |
| 真实 anchor 评测 | 59 条 real_task anchor，baseline vs candidate，K runs，sealed_read，frozen，逐 task license receipt | 59 anchor；K 由 B1 的 σ_d/ICC 决定 | `U(n)>δ`、confirmed 污染、预算 mismatch、许可缺失任一即停 | point + exact upper、族级结果、C2/C1 判定 | 用 same-code/synthetic/public proxy 补足；无书面许可 |

A1 的 sample 来自 [S2 pilot](2026-11-14-res1-s2-pilot-design.md) §2.1；B0/B1 见 §2.2；C1D1 见 §2.3；真实 anchor 评测的 59 条与许可见 [离线](2026-11-15-res1-offline-pilot-construction.md) §2.10。B0 直接用现有 shared/isolated fixture，C1 直接用现有 golden；A1 需先写 `anchor-frame.json`；CT1 Stage 1 不在本表，需先构造 `fixtures/contamination/p01/` 与本地 tokenizer。

A1 的 12 个 manifest 是「仓内 frame 4 集 + 2 个外部 frame 各 4 集」。仓内只有 49 个唯一 case ID（12 toy + 18 BigCodeBench + 4 Aider + 15 shared/isolated 唯一 ID）、没有 59 条 anchor-eligible，[manifest](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md) 在可用任务 < n 时记 `status=insufficient`，且任一 manifest `status != ok` 时 CLI 退出 1；因此 59 条只由外部 frame 承担，repo 59 若生成必然 `insufficient`，应单列为预期退出，或把仓内 frame 只按 5/10/29 跑。A1 的 ok 口径不覆盖 repo 59，不能把 12/12 `status=ok` 写成默认。

C1D1 的「`point_or_upper` 在 n=5、δ≤20pp、q=0 应 FRR=100%」是 [S2 pilot](2026-11-14-res1-s2-pilot-design.md) line 74 的成功标准/预期反事实，不是停止规则；[readiness](2026-11-14-res1-readiness-review.md) line 67 已把「把该反事实格写成通过条件」列为未决内部不一致。

样本量的读法：29/59 是零事件单侧 95% 的 `n_req(δ)`，不是 power 数；若要 TOST/配对设计，σ_d=0.5、power=0.8 时 δ=10pp 需 215/155、δ=5pp 需 857/619，远大于 59；二值端点 exact McNemar 约 20 个 discordant 才有约 80% 条件 power，且无条件 power 还缺 discordance rate（[S2](2026-11-14-res1-s2-thresholds.md) line 52、96）。

停止规则的统计口径：C2 非劣 iff `anchor_n ≥ max(5, n_req(δ))` 且 `point ≤ δ` 且 `U(anchor_n) ≤ δ`；只满足 n 而不满足 upper 仍不成立（[S2](2026-11-14-res1-s2-thresholds.md) T-02）。

## 5. 替代设计

拿不到 59 条时，不同路径能说什么、不能说什么如下。所有路径都仍受主效应、verifier、预算、污染四项约束，且都需要 owner 签署，不由本文代选。

| 路径 | 能说什么 | 不能说什么 |
|---|---|---|
| δ=10pp、29 条 | 「在 10pp 非劣 margin 下，零事件 exact 上界落在 margin 内」 | 「没有破坏已有能力」的 5pp 级强措辞；把 29 当 power 数 |
| 更宽 margin（15pp→19、20pp→14，或 10 条配约 26pp） | 只报对应更粗 margin 的非劣；20pp 边界的结论只在 20pp 下成立 | 把粗 margin 的通过写成细 margin 的能力保留 |
| 5–9 条 + A/B/C | A 扩到 `n_req`；B 只做 point-only tripwire 并禁非劣措辞；C 新增 C2-underpowered（禁用强措辞） | 在 A/B/C 未签前自动声称 C2；用 5 条包装成「稳定保留」 |
| 改预注册为 TOST/配对或二值 McNemar | 按 σ_d 与 power 决定 n，5pp 并不省样本；二值需先测 discordance | 直接套 29/59 或 215/155；无 discordance 就谈 power |
| C1/direction-only | 「这一轮 gate 分数涨了」或方向一致 | 稳定、保留、迁移、能力提升；把 direction 当 effect |
| 外部合作（real_task 池 + 书面许可 + Linux verified backend） | 可支撑证据 C2（仍需 owner 签署与其余四项）；独立 operator 是 C3/T-06 的要求，不是 C2 硬条件 | 用公开 proxy/synthetic 冒充；把 self-attested receipt 当外部 attestation |

只能 C1/mechanism_only 的情形：5–9 条且 owner 未选 A/B/C；public_benchmark_proxy、synthetic、same-code；saved-prediction D1（设计 §1.3 明确 replay 不是独立样本，离线 §2.10 明确 D1 不是真实 stochastic harness）；没有真实 stochastic harness 的 B0-only；少于 10 families 只报族级不报总体（[设计](../plans/2026-11-13-res1-design.md) §1.3、§5.7；[离线](2026-11-15-res1-offline-pilot-construction.md) §2.10；[S2](2026-11-14-res1-s2-thresholds.md) T-01；[plan](../../packages/orsi-eval-demo/src/res1_plan.rs) line 1082、1592）。

拿不到 59 条且不接受降级时，正确状态是 NOT_RUN/blocked，而不是用公开源或 synthetic 凑数（[离线](2026-11-15-res1-offline-pilot-construction.md) line 168，§3 第 10 条）。

## 6. owner 决策依赖图与签署顺序

### 6.1 现在能签（纯政策）

R1-1、R1-2、R1-4、R1-5、R1-9、R1-10、R1-13、R1-14、R1-16、R1-17；R1-3 的 rule/direction/5-10/A-B-C；R1-6 的 alpha/power/multiplicity/missing；R1-7 的 authority；R1-8 的 clean/status/scope；R1-11 的字段与 normalization（1.2× 成本 margin 归 §6.2）；R1-15 的列/单位/provided（数字格归 §6.2）；S1 §1.2 的字段与归属（内嵌的 verification_budget 最小值、anchor margin/条数、contamination/judge 阈值归 §6.2）；T-01..T-04 的政策面、T-05/T-07、T-11；OD-01..OD-06、OD-08、OD-10、OD-11、OD-13、OD-14，以及 OD-07 的字段必填/warning 口径与 OD-09 的 cap-vs-warning 形式选择（这两项的数值阈值归 §6.2）。

（R1 见 [设计](../plans/2026-11-13-res1-design.md) §11.1；T 见 [S2](2026-11-14-res1-s2-thresholds.md) T-01..T-12；OD 见 [profile](2026-11-15-system-level-rsi-profile.md) §8；S1 canonical 见 [S1 决策包](2026-11-14-res1-claim-schema-decision.md) §1.2。[readiness](2026-11-14-res1-readiness-review.md) line 75 只列第一轮签署范围：S1 §1.2、T-01–T-04 的 rule/δ/5-10/单双侧/direction、R1-10 G_min、R1-15 单位/provided、R1-1 的 RES-0 关系；它不是本表全集的来源。）

签的是政策，不是证据；签完仍不能声称 C2，必须等证据与平台门。

### 6.2 需 pilot

R1-3 的 δ/margin/n（A1/C1/B1）；R1-6 的 MID/MDE（B1）；R1-7 的 FAR/FRR/κ/gold（J1）；R1-8 的 calibration（CT1/2）；R1-11 的成本 margin（VF1/B1）；R1-15 的数字格（VF1）；T-02 的 `n_req`、T-05/T-06 的数值、T-08..T-10、T-12；OD-07 的 `run_count<3` cap 阈值（B1）；OD-09 的 `family_clustered` cap 阈值/触发条件（anchor-sim/B1；与 §6.1 的形式选择是同一决策的两半）（[设计](../plans/2026-11-13-res1-design.md) §11.1；[S2](2026-11-14-res1-s2-thresholds.md) T-01..T-12；[profile](2026-11-15-system-level-rsi-profile.md) §8）。

依赖归属按决策面唯一：OD-07、OD-09 各拆成政策面（§6.1）与数值面（本节）两条，不重复计数；OD-05 只归 §6.1，它在 §6.4 第五步的出现仅表示签署顺序。

### 6.3 需外部资源

OD-12/RD-08 法务；M2x/Linux + security；J1 第二/第三标注者；T-06 独立 operator；R1-12 外部审计；外部 anchor 书面许可；CT known-negative 许可（[readiness](2026-11-14-res1-readiness-review.md) §6）。

以上未获资源前，只能显式接受 B0-only 与本地 C1。

### 6.4 最小 7 步 sign-off 路径

一，签 R1-1/13/14/16，并对 §11.1 每行做「明确签署或明确拒绝/延后」的处置；draft 期报告仍标 `standard=res1-draft`、`status=proposed`，不产生现行 claim（[设计](../plans/2026-11-13-res1-design.md) §10.2、§10.6）。

二，签 R1-2 + R1-17 + 「C2+ 是否条件必填 anchor/plan_ref/verification_budget/contamination」；不签则机械 C2 继续 fail-open（[CS](2026-11-15-res1-claim-schema-consolidation.md) §2.11）。

三，先签政策面：R1-3 的 rule/direction/5-10/A-B-C；R1-6 的 alpha/power/multiplicity/missing；R1-7 的 judge authority；R1-8 的 clean/status/scope；R1-11 的字段与 normalization；R1-15 的列/单位/provided；T-01..T-04 的政策面、T-05/T-07、T-11；OD-01..OD-06、OD-08、OD-10、OD-11、OD-13、OD-14，以及 OD-07/OD-09 的字段必填/warning 口径与 cap-vs-warning 形式选择。数值阈值不在这一步签（[S2](2026-11-14-res1-s2-thresholds.md) T-01..T-12；[profile](2026-11-15-system-level-rsi-profile.md) §8）。

四，建证据：A1/B0/B1/C1D1/CT1 Stage 1/VF1。A1 的 repo 59 预期 `insufficient`，不能把 12/12 `status=ok` 当默认；CT1 Stage 1 需先构造 `fixtures/contamination/p01/` 与本地 tokenizer，不是现有 fixture 直接可跑。产出 σ_d/ICC、C1 校准、CT1 反恒真与 VF1 成本（[离线](2026-11-15-res1-offline-pilot-construction.md) §2.9/§2.10）。

五，用第四步证据签数值阈值：R1-3 的 δ/margin/n；R1-6 的 MID/MDE；R1-7 的 FAR/FRR/κ/gold；R1-8 的 calibration；R1-11 的成本 margin；R1-15 的数字格；T-02、T-05/T-06、T-08..T-10、T-12；OD-07/OD-09 的阈值与 cap 数值。未签前这些仍是 provisional，不能写成现行；数字格 `unspecified` → insufficient，预算自报 → 停（[设计](../plans/2026-11-13-res1-design.md) §8.1、§8.4）。

六，真实 anchor 评测：59（或签定 `n_req`）条 real_task + sealed_read + frozen + 书面许可 + Linux M2x verified VQ-G5/G6 + VI2a；无许可或无 verified backend 则停，不用公开源或 synthetic 凑数（[设计](../plans/2026-11-13-res1-design.md) line 96；[离线](2026-11-15-res1-offline-pilot-construction.md) §2.10）。

七，组 Full + d0 + canonical C2 claim：schema 与 check 绿、独立复算、certificate 与 bundle，owner 裁决 active；缺字段 → insufficient/UNSCORED，任一 REJECT → 停；`valid=true` 单独不是 C2。对外 C2 还需 R1-12 的外部审计与可复现 bundle；VI3 是 C3 的独立性条件，不是 C2 前置（[readiness](2026-11-14-res1-readiness-review.md) §4 第 7-8 条；[CS](2026-11-15-res1-claim-schema-consolidation.md) §2.11）。

## 7. 缺口与建议下一步

第一，真实 anchor 池与书面许可是首要阻塞。缺 59 条（或 owner 选定 δ 对应的 `n_req`）条 real_task + sealed_read + 许可清楚的任务，C2 anchor 无法成立；建议先由 owner 回答是否有内部 post-cutoff real_task 池，没有就标 blocked，不用公开源凑数（[离线](2026-11-15-res1-offline-pilot-construction.md) line 146 的 59 条/许可缺失、line 168 的 NOT_RUN 边界；[S2 pilot](2026-11-14-res1-s2-pilot-design.md) line 137）。

第二，先定 A/B/C 与 δ，再设计 anchor 集。`5–9` 条在当前 §5.2 下 C2 不成立，除非 owner 选 A（扩到 `n_req`）、B（point-only tripwire、禁非劣措辞）或 C（新增 C2-underpowered）；δ 决定 29/59，不能用「59 条都公开可得」倒推（[S2](2026-11-14-res1-s2-thresholds.md) line 54；[plan](../../packages/orsi-eval-demo/src/res1_plan.rs) line 1082、1592）。

第三，机械 C2 与证据 C2 的分界要显式签。缺 anchor 对象现在发 `W_ANCHOR_NOT_MODELED` 并 cap `anchor.not_modeled` C1，但 `anchor`/`plan_ref`/`verification_budget`/`contamination` 仍不是 schema 条件必填；删除顶层 anchor 可把已测 REJECT 洗成 valid/C1 的披露已加，政策改判归 R1-3。建议把这四项条件必填写进 schema，或明确保留当前 cap 口径，二选一（[CS](2026-11-15-res1-claim-schema-consolidation.md) §2.11；[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 3937）。

第四，补齐 checker 的 fail-open 缺口：把 `min_anchor_n` 与 δ/`n_req` 对照、重算 `upper_bound_pp`、建模 contamination 与 `verification_budget`；anchor split 的 `provenance_class` 缺省已报 `W_ANCHOR_PROVENANCE_MISSING` 并 cap `anchor.provenance_missing` C1（line 2728–2747），但非 anchor split 仍缺省按 `real_task` 放行、不检查；`task_count` 缺省 0 使 `E_ANCHOR_TASK_COUNT` 守卫跳过（line 2624）、`disjoint_from` 省略只查相同 `task_set_digest`（line 2833–2870）也在其中。建议这些路径改 fail-closed，或在 claim 侧条件必填；否则 `valid=true` 仍只能说明机械子集通过（[checker](../../packages/orsi-eval-demo/src/res1_check.rs) line 2185–2196、2728–2747、3931、3939；[S2](2026-11-14-res1-s2-thresholds.md) line 54）。

第五，Linux verified backend 是本地 C2 的硬前置。macOS 的 M2a 只有 convention sealed 与未 verified 的 G5/G6，本地默认最高 C1/mechanism_only；没有 M2x/Linux-container，VI2a/VQ 证据无法完成（[设计](../plans/2026-11-13-res1-design.md) line 96、§5.8）。

第六，先跑不依赖新数据的四段：A1、B0、C1 仿真、CT1 Stage 1；产物标 provisional，不写成 C2 输入。它们能把签名前的 feasibility 与 golden 回归先固定下来（[readiness](2026-11-14-res1-readiness-review.md) §4 第 6 条）。

第七，readiness 快照需要更新计数。readiness 审查写「16 项 owner 决策 0 签署」，那是 R1-17 加入前的快照；当前 §11.1 有 R1-1..R1-17 全部未签，应为 0/17。这不改变结论，但引用时须用当前计数（[readiness](2026-11-14-res1-readiness-review.md) §1、§2；[设计](../plans/2026-11-13-res1-design.md) §11.1）。

第八，T-02 的双侧列表需要 owner 确认。S2 T-02 把「双侧 36/72/17/122」与「10pp→29、5pp→59、20pp→14、15pp→19」并列，但按 `n_req` 双侧公式，15pp 应为 23，122 对应约 3pp；这可能是笔误或另一组 margin，签署前应以公式复算并统一，不能把 122 当 15pp 的双侧要求（[S2](2026-11-14-res1-s2-thresholds.md) line 36、52）。

第九，CrossCodeEval 等未核实源保持 unverified。本文 2026-11-15 探测：`https://github.com/microsoft/CrossCodeEval` 与 `https://github.com/amazon-science/crosscodeeval` 均返回 404，`https://huggingface.co/datasets/amazon-science/crosscodeeval` 返回 401；任务数、语言与许可都不得凭记忆补，取得书面页面后再进候选池。LiveCodeBench 的官方页 `https://livecodebench.github.io/` 同日抓取写 May 2023–Feb 2024，release_v6 的 1,055 来自本地调研；表中「至 2025-04」没有本地依据，标 unverified。

## 相关

- [RES-1：change-centric RSI/Agent 评测标准（设计草案）](../plans/2026-11-13-res1-design.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [RES-1 S2 pilot 设计](2026-11-14-res1-s2-pilot-design.md)
- [RES-1 离线 pilot 构造](2026-11-15-res1-offline-pilot-construction.md)
- [RES-1 anchor manifest 笔记](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)
- [RES-1 anchor 仿真笔记](../notes/implemented/architecture/2026-11-15-res1-anchor-sim.md)
- [RES-1 readiness 审查](2026-11-14-res1-readiness-review.md)
- [S1 决策包：RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [CS：RES-1 claim schema 收口](2026-11-15-res1-claim-schema-consolidation.md)
- [profile：系统级 RSI profile](2026-11-15-system-level-rsi-profile.md)
- [refdeep：系统级 RSI 参考证据深挖](2026-11-15-system-rsi-reference-deep-dive.md)
- [基准组合评测](2026-11-12-benchmark-portfolio-evaluation.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
