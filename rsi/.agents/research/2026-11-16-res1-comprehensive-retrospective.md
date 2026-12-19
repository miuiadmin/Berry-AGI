# RES-1 全面复盘：e245eaa..HEAD 的实现、证据与过程

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：本报告复盘 2026-11-14 至 2026-11-15 两个提交里的 RES-1 工作，结论是四个只读工具与一份 draft schema 已落地、RES-1 相关测试 374 项，但 owner 签署 0/17、C2+ 生产证据为 0（C3 只有 mechanism_demo 原始 grade，不构成 C3 证据；C4 无证据）、C2-eligible real_task anchor 为 0，且机械 C2 与证据 C2 仍被混读；本报告只做复盘，不改代码、不签规则、不把 draft 写成标准。

## 0. 范围、方法与边界

### 0.1 范围

复盘对象是 `/Users/80417957/Documents/code/orsi` 在 `e245eaa..HEAD` 之间的 RES-1 工作：两个提交（`83aaf45`、`9a4e2b9`），时间从 2026-11-14 11:53 到 2026-11-15 23:25（+0800），共 34 个文件、+23,384/−210 行。

范围包括四个只读命令（`--res1-plan`、`--res1-check`、`--res1-anchor-manifest`、`--res1-anchor-sim`）、`res1-claim-1` schema 与三份 fixture、163 条 golden vector、13 份 RES-1 相关 research、4 篇 notes、设计 v0.2，以及窗口内 19 个 workflow 的过程记录。

`res1-plan.rs` 的 1,891 行与 68 项测试是基线 `e245eaa` 已有，本窗口没有改动；本窗口新增的是另外两个新模块（`res1_anchor_manifest`、`res1_anchor_sim`）、`res1_check` 的扩展、schema 与 golden。

### 0.2 方法与证据口径

本报告综合五路只读审计：代码与测试、文档与状态、统计与语义、workflow 过程、外部定位；每条审计都带 `source_path` 与行号，综合时对关键代码路径做了抽查复核。

量化口径固定：提交与增删行用 `git diff --numstat e245eaa..HEAD`；测试数用 `rg -c '^\s*#\[test\]'` 静态计数；行数与字节用 `wc`；文档检查用 `node .agents/tools/check-docs.mjs --strict`；过程数字用 `~/.claude/projects/.../workflows/wf_*.json` 的 `startTime`、`durationMs`、`agentCount` 与 `result`。其中 agent-hours 用 `workflowProgress[].durationMs` 逐 agent 求和（22.85），wall-clock 用 workflow 级 `durationMs` 求和（17.01）；两者的差是并行执行。

统计数字做了抽样复算：0/5、0/29、0/59、0/122 的 Clopper-Pearson 上界，10/5/20/15pp 的单侧与双侧样本量，exact McNemar 的 m=6 与 m=20，TOST 215/155，audit N=30 的 3/2/1/0，结果与代码及审计记录一致。

本报告没有重跑全量测试；测试通过状态引自 `9a4e2b9` 的提交说明与最终 verify 记录，静态计数只证明数量，不证明通过。

### 0.3 边界

本报告是 `Type: survey` / `Status: current` 的复盘，不是标准、不是 owner 签署、不是验收记录；它可以被下一次复盘取代。

「能证明」只指机械范围：一个工具能证明其输入下的结构自洽或算术复现，不能证明证据真实、不能证明 grade 已挣得、不能替代 owner 签署。

外部定位只引用既有的 [评测标准地形](2026-11-13-eval-standard-landscape.md) 与设计 §3.8，不新增文献检索；地形报告的检索边界（GRADE、GSN、UL 4600、ISO 26262 未系统检索）仍是本报告的上界。

本报告不改任何代码与现有文档；唯一写出的文件是本篇。

### 0.4 等级词表

`implemented` 指代码或文档已经存在；`tested` 指有可复现测试或有记录的命令通过；`provisional` 指语义、阈值或参数未获 owner 签署；`blocked` 指依赖 owner、外部资源或数据许可，当前不可达。

一个对象可以同时带多个标签；「机械子集自洽」与「证据成立」是两件事，后者一律要求 `blocked` 或 `NOT_RUN` 的显式判断。

## 1. 执行摘要

这一轮把 RES-1 从「只有设计与公式」推进到「有四个只读工具、一份 draft schema、三份 fixture、163 条 golden vector 与 374 项 RES-1 测试」：`--res1-plan` 复算 planning 算术，`--res1-check` 扩展了 lineage、opt-in anchor 与 judge 两个布尔代理，`--res1-anchor-manifest` 生成确定性 nested manifest 与 task-ID overlap，`--res1-anchor-sim` 覆盖 M1-M5 退化模型；文档面新增 13 份 research（3,553 行）与 4 篇 notes，设计升到 v0.2。

但「做成了工具」不等于「做成了证据」：owner 决策仍是 0/17 签署，C2+ 生产证据为 0（C3 只有 mechanism_demo 原始 grade，不构成 C3 证据；C4 无证据），C2-eligible 的 real_task anchor 为 0，judge 未校准且 JVR 延后，C3 的 sealed、contamination、verification_budget 与 canonical 字段仍未建模，schema 没有 JSON Schema 校验器，四个输出 schema 只存在于 Rust struct 与 README。

最危险的错觉是「`valid=true` 或 `effective_grade=C2` 等于证据 C2」：缺顶层 anchor 的 C2/C3 claim 已被 `anchor.not_modeled` cap 到 C1，`exact_zero_event_upper` 已要求 `regression_events=0`（正数报 `E_ANCHOR_EVENTS` 并 cap `anchor.method` C1），anchor split 缺 provenance 已被 `anchor.provenance_missing` cap 到 C1；仍成立的是 `min_anchor_n` 与阈值完全由 claim 自报（不强制 5/10/29/59）、C3 的 sealed/verification_budget/contamination 从不读取，且 `valid=true` 本身不是证据。一份规避了这些机械 cap 的 claim 仍可能输出高 grade；旧行为（缺 anchor 只 warning、exact 不要求零事件、provenance 缺省不 cap）只作 9a4e2b9 前快照。

第二危险的是文档状态：至少 8 份 RES-1 相关 survey 仍标 `Status: current`，但仍在说 schema 不存在、checker 没有 judge/anchor、golden 未做、测试数是 988/827/116/21/7；HEAD 实际是 1,012/851/133/27/8，check-docs 默认面又不扫根 README 与 package README，漂移长期不可见。

下一步的顺序应是「先冻结机械面的语义，再谈证据」：给输出加 `mechanical_only`/`planning_only` 与 `threshold_source=claim`，把 anchor 的自报与缺省改成 fail-closed 或显式 cap，统一 schema 与 checker，清理 current 快照与重复计数；同时由 owner 裁决 R1-3、R1-6、R1-7、R1-9、R1-17，并在真实 anchor 池与许可到位前把 C2 标 `blocked`/`NOT_RUN`。

## 2. 产出清单

| 类别 | 数量 | 证据口径 |
|---|---|---|
| 提交 | 2（`83aaf45`、`9a4e2b9`） | `git log e245eaa..HEAD` |
| 文件与行数 | 34 个文件，+23,384/−210 | `git diff --stat e245eaa..HEAD` |
| Research | 13 份，+3,553/−0 | `git diff --numstat -- .agents/research` |
| Notes | 4 份，+170/−4 | `git diff --numstat -- .agents/notes` |
| 设计 | 1 份，+77/−113；`Type: spec`、`Status: draft`、`Version: 0.2` | 设计头块 |
| 源码 | 5 个文件，+5,789/−82；RES-1 四模块合计 9,558 行 | `git diff --numstat -- packages/orsi-eval-demo/src`、`wc -l` |
| 工具 | 4 个只读命令：`--res1-plan`、`--res1-check`、`--res1-anchor-manifest`、`--res1-anchor-sim` | `main.rs` 入口与四模块 |
| 测试 | 5 个 `.rs` 文件（过滤 3 份 fixture 后），+10,038/−1；全 `tests/` 目录 8 文件 +10,197/−1（含 fixture 159 行）；被改测试文件内 288 项，较基线净增 242 项（integration 228 + unit 14）；RES-1 合计 374 项 | `git diff --numstat -- packages/orsi-eval-demo/tests`、`rg '#\[test\]'`、基线 `e245eaa` 对照 |
| Schema | 1 份，3,423 行、80,381 字节、35 个 `$defs`、366 个属性声明 | `wc`、静态解析 |
| Fixtures | 3 份，158 行 | `wc -l packages/orsi-eval-demo/tests/fixtures/*.json` |
| Golden | 8 个表驱动测试、163 条 vector | `packages/orsi-eval-demo/tests/res1_golden.rs` 分节计数 |
| Workflow | 19 个、146 个 agent 执行、22.85 agent-hours（`workflowProgress[].durationMs` 逐 agent 求和 / 3,600,000；workflow 级 `durationMs` 求和为 17.01 wall-clock hours）、25,186,719 tokens、8,603 次工具调用、18 completed / 1 failed | workflow JSON 聚合 |
| 代码审查 | 10 个 workflow 带 review，121 条 finding（7 high / 38 medium / 76 low）；93 条 open_issue | workflow `reviews` 聚合 |
| 并发 | 5 对 workflow 时间重叠，最大 45 分钟 | `startTime + durationMs` 交集 |
| 文档检查 | 114 篇（加入本篇前）、115 篇（含本篇）、0 告警；默认面不含根 README 与 package README | `check-docs.mjs --strict` |
| Owner 签署 | 0/17（R1-1..R1-17 全部未签） | 设计 §11.1 |
| C2-eligible anchor | 0 条 real_task | C2 readiness 报告 |
| 外部采用 / 独立审计 / 法务审查 | 0 / 0 / 0 | 设计头块与 C2 readiness |

测试总数口径：workspace 1,012、package 851、RES-1 374（356 integration + 18 unit）；integration 分文件是 plan 68、check 133、golden 8、manifest 44、sim 76、schema 27。

Golden 163 的构成是 17 negative、11 boundary、15 positive、24 profile、74 re-grade、15 S2 anchor、7 judge；re-grade 的 74 来自 C 链 7×7 与 D 链 5×5 的全组合。

Schema 的 `x-orsi-status` 分布是 `pending_m2` 35、`pending_s2` 23、`pending_owner_signature` 16、`deprecated_alias` 9；root 31 个属性、canonical 37 个属性，两者 `required` 各 12 项。

## 3. 证据矩阵

本表用 0.4 的四个等级词；「能证明」限于工具自己解析或复算的范围，「不能证明」列出最容易被误读的越界。

| 对象 | 能证明 | 不能证明 | 当前等级 |
|---|---|---|---|
| `--res1-plan` | 在请求给定的 alpha、power、margin 下复现零事件 CP 上界与反推 n、exact McNemar 最小 discordant 与条件 power、TOST 与单侧非劣 n、Holm 首步、NMB 方差恒等式与 exact 超几何 audit | 真实 `sigma_d` 与 discordance、真实平台可达性、任何 C2 证据；`alpha` 单双侧混用与 Holm 标签仍是未签语义 | implemented + tested（68 项）；算术 tested，语义 provisional |
| `--res1-check` | claim envelope 在 checker 自己的 active-根解析下结构、枚举、cap、lineage、re-grade、defeater 指针与 digest 自洽 | 证据真实、anchor 数值、C3 sealed、verification_budget、canonical 字段、judge 校准、freeze 真实性；多处 fail-open | implemented + tested（133 项）；机械子集，证据层 provisional/fail-open |
| `--res1-anchor-manifest` | 给定 frame 的确定性 nested 选择、`task_set_digest`、`selection_digest`、`freeze_receipt`、task-ID 级 overlap | frame 真实、冻结实际发生、随机选样、跨 frame 证据、资源边界 | implemented + tested（44 项）；provisional |
| `--res1-anchor-sim` | 给定模型与参数下的确定性 MC 比例、exact 单侧上界、Wilson 摘要、M1-M5 闭式均值 | 模型符合现实、统计 power、阈值正确、聚合工作有界 | implemented + tested（76 + 14 项）；新模型参数全部 provisional |
| `res1-claim-1` schema | active 根的结构、枚举、部分条件（由 `res1_schema` 手工遍历断言） | 没有 JSON Schema 校验器执行；canonical、JVR、minLength/oneOf 等未执行；不是标准 | published draft artifact；partially tested |
| Golden vectors | 163 条回归基线，能发现输出变化 | 数值真实、精确 cap/finding 集合、额外的 cap 或无关 error | implemented + tested |
| 设计 v0.2 | 候选规则、证据标签、开放决策清单 | 任何已签署规则；C2 的「≥5」与 §5.2 的 upper-bound 仍互相冲突 | draft；0/17 signed |
| readiness review | 2026-11-14 的实现面快照与 owner gate 清单 | 当前实现面：schema 目录、judge、anchor、测试数与 17 项决策都已过期 | stale current；provisional |
| C2 anchor readiness | C2 硬条件、0 条 C2-eligible anchor、29/59 的来历与 blocked 结论 | 任何 C2 证据；真实任务池与许可 | current；blocked |
| J1 judge 校准 | J1 公式形状、gold 设计、50 对/100 decisions 只是 smoke | judge 已校准、κ 通过、FAR/FRR 达标；JVR 仍不读 | current；blocked（缺第二/第三标注者） |
| claim schema 决策包与 consolidation | 字段候选、冲突清单与 canonical 草案 | 冻结 schema、签署、当前测试数；§3.7 冲突表与计数已过期 | provisional；部分被 consolidation 覆盖，部分 stale |
| S2 thresholds 与 pilot | 阈值公式、A/B/C 选择、pilot 卡与 8 轴网格的意图 | 可执行阈值（T-02 的 15pp 双侧写成 122）、样本可实现性、轴定义完整 | provisional；含已知数值错误与悬空样本量 |
| anchor-sim M3-M5 | 三个退化模型的定义、M4 并集修复、闭式校验 | 真实现象、模型参数、power proof | implemented + tested 模型；参数 unsigned |
| system profile 与参考深挖 | 系统级 claim 轮廓、loop/记忆/bundle/轨迹/批准结构的参考证据 | 实现、采用、schema 强制；多数是 schema-only | provisional；schema-only |

最强的一组证据是 `--res1-anchor-sim` 的 exact 上界、Wilson 与 M3-M5 闭式均值，以及 `--res1-anchor-manifest` 的 `task_set_digest`/`selection_digest`/`freeze_digest` 独立复算；它们能发现实现漂移，但仍不能证明输入事实。最弱的是 `--res1-check` 的 anchor 数值与 C3 证据：checker 只比较 claim 自报的数，没有任何独立复算，也没有读取 sealed 与 verification_budget。

机械 C2 与证据 C2 必须分开写：机械 C2 是「active 根没有 error 且 cap 后落到 C2」，证据 C2 是「主效应、预算、anchor、verifier、污染五项合取并获 owner 签署」；当前工具只能给前者，任何对外引用必须自带 `mechanical_only`。

`schema` 与 `checker` 是两个校验器：schema 的 active 根由手工测试钉住 required 与部分 enum，canonical 目标放在不被根引用的 `$defs/canonical_claim`；`valid=true` 只覆盖 checker 的解析，不等于 schema-valid，更不等于 canonical-valid。

## 4. 代码与测试复盘

### 4.1 工具清单

| 命令 | 输入 → 输出 | 机器可读 schema 文件 | 退出码 | 测试 |
|---|---|---|---|---|
| `--res1-plan` | `res1-plan-request-2`（兼容 legacy `-1`）→ `res1-plan-2` | 无，只有 Rust struct 与 README | 读文件/解析错 1；参数冲突 2 | 68（13 个 CLI） |
| `--res1-check` | `res1-claim-1` → `res1-check-1` | 有 `schemas/res1-claim-1.schema.json`（仅输入侧） | 解析错 1；冲突 2；`valid=false` 1 | 133（10 个 CLI） |
| `--res1-anchor-manifest` | `res1-anchor-frame-1` → `res1-anchor-manifest-1` | 无 | 解析错 1；任一 manifest `status!=ok` 1 | 44（10 个 CLI） |
| `--res1-anchor-sim` | `res1-anchor-sim-request-1` → `res1-anchor-sim-1` | 无 | 解析错 1；合法请求即使 `below_min_anchor_n` 仍 0 | 76 + 14（12 个 CLI） |

四个命令都是只读：不联网、不写仓内数据、不调用模型；`--res1-check` 的 `valid=false` 与 manifest 的任一 `status!=ok` 是仅有的「输入合法但结果不好」退出 1 的路径。

### 4.2 测试健康度

静态计数为 workspace 1,012、package 851、RES-1 374（integration 356 + unit 18）；测试文件合计 12,908 行，源码四模块合计 9,558 行，schema 3,423 行，fixture 158 行，RES-1 相关总行数约 26,047 行。

测试没有 `#[ignore]`、没有 `#[should_panic]`、没有网络/时钟/系统随机依赖；`res1_anchor_sim` 用固定 seed 的 splitmix64 与 SHA-256 派生流，整体确定性好。

慢测试集中在两个 M5 用例：`m5_aggregation_means_match_regime_mixture_closed_form` 与 `m5_zero_shift_matches_transformed_independent` 各约 2.96 秒（`replicates=8000`；2026-11-16 本机 debug 二进制、负载相关；隔离重跑约 1.95–2.07 秒，不能当稳定基准）；另有 `m4_family_hit_matches_hypergeometric` 1.16 秒、`m4_unequal_family_sizes_use_each_family_size` 0.90 秒、`m5_aggregation_ordering` 0.89 秒。没有 flaky 机制，3 SE 容差对随机流改动是确定性失败，不是随机抖动。

45 个 CLI 子进程测试（审计静态计数：plan 13、check 10、manifest 10、sim 12）的主要成本是进程启动；其余测试规模很小，整体时间被 sim 文件主导。

### 4.3 覆盖盲区

`res1_golden` 的 `assert_case` 只断言期望 cap 的维度等级、期望 error 的 code/path 存在、`valid` 与 `effective_grade`；不断言 `caps.len()`、`findings.len()`、warning 集合或「没有额外 cap/error」，额外的 cap 或无关 error 可以在 effective_grade 不变时静默通过（`packages/orsi-eval-demo/tests/res1_golden.rs:173`–`:209`）。

`--res1-check` 的 anchor 数值没有独立复算：`point_estimate_pp`、`upper_bound_pp`、`min_anchor_n`、`measured_n`、`provenance_class`、`exposure_status` 都是 claim 自报，checker 只比较它们之间的大小关系（`packages/orsi-eval-demo/src/res1_check.rs:2225`–`:2286`、`:2667`–`:2746`；阈值来源自述见 `:4099`）。

`--res1-plan` 没有直接测试 `normal_quantile`、`ln_choose`、`binomial_upper_tail`、`mcnemar_reject_threshold`，也没有测试 `planning_sample_size` 返回 `None` 的 MAX_COUNT 分支与 `population_n=100000` 边界（函数定义见 `packages/orsi-eval-demo/src/res1_plan.rs:1513`、`:1664`、`:1773`、`:1813`、`:1843`）。

`res1_schema` 不引入 JSON Schema validator；80 KB、3,423 行、366 个属性声明只有手工路径断言，`minLength`、`minimum`、`pattern`、`oneOf`、`allOf` 的多数语义没有执行（`packages/orsi-eval-demo/tests/res1_schema.rs:1`–`:9` 说明只用 `serde_json` 手工遍历）。

Fixture 只有 3 份 claim JSON；plan、manifest、sim 没有独立 fixture，全部内联构造，输入形状的变化只能靠测试代码本身发现（`packages/orsi-eval-demo/tests/fixtures/`）。

`frame_digest` 只有 pinned 常量，没有像 `task_set_digest`/`selection_digest` 那样的独立 canonical 复算；它是 manifest 所有 digest 的根，却没有根级复算测试（`packages/orsi-eval-demo/tests/res1_anchor_manifest.rs:720`–`:735` 只比对 pinned 值；实现见 `packages/orsi-eval-demo/src/res1_anchor_manifest.rs:811`）。

manifest 的 `target_sizes`、`tasks`、`other_splits` 与 sim 的 `models`、`delta_pp`、`n_values` 没有长度或乘积上限；sim 的 `replicates`/`n_values`/`universe_n` 各有 100000 上限，但 manifest 的 `target_sizes` 只校验 >0 与严格升序，没有单项上限；整体 `n_values × delta_pp × rules × models × replicates` 的工作量无界（`packages/orsi-eval-demo/src/res1_anchor_manifest.rs:435`–`:461`；`packages/orsi-eval-demo/src/res1_anchor_sim.rs:139`–`:144`、`:741`–`:770`）。

### 4.4 fail-open 清单

以下清单是 `e245eaa..HEAD`（2026-11-14 至 2026-11-15）的快照，不是当前行为；四条已落地项与仍开放项见本节末尾的 Implementation status。

anchor 是 opt-in：claim 没有顶层 `anchor` 对象时，C2+ improvement 只发 `W_ANCHOR_NOT_MODELED`，`effective_grade` 不变；零 anchor 证据的 claim 可以输出 `valid=true`、`effective_grade=C2`（`packages/orsi-eval-demo/src/res1_check.rs:2225`–`:2234`）。

anchor 覆盖门槛完全取 claim 自带的 `min_anchor_n`：checker 不强制 5/10/29/59，也不与 `--res1-plan` 的 `required_n` 交叉核对；1 条 anchor 可以配 `min_anchor_n=1` 通过（解析 `packages/orsi-eval-demo/src/res1_check.rs:1904`–`:1909`，比较 `:2276`–`:2296`，阈值来源自述 `:4099`）。

`exact_zero_event_upper` 只要求在 `regression_events > count` 时报 `E_ANCHOR_EVENTS`，不要求 `regression_events=0`，也不按 events/count 重算 point 与 upper；10/10 事件可以声明 upper=5 并通过（`packages/orsi-eval-demo/src/res1_check.rs:2748`–`:2758`）。

anchor coverage 是 `split_refs` 指向的 splits 的 `measured_n` 之和，嵌套 anchor 会重复计数；checker 看不到 task id，跨 digest 的部分任务重叠在未声明 `disjoint_from` 时不可见（`packages/orsi-eval-demo/src/res1_check.rs:2250`–`:2259`；`SplitEntry` 不含 task id，`:850`–`:880`）。

`provenance_class` 缺省或 null 解析为 `real_task`（最宽松的默认）；`same_code_count` 缺省 0 会避开 `mechanism_only` cap；`task_count` 缺省 0 会让 `E_ANCHOR_TASK_COUNT` 守卫跳过（`packages/orsi-eval-demo/src/res1_check.rs:1221`、`:1241`–`:1243`、`:2311`–`:2323`）。

C3 的 `splits[].sealed_enforcement`、`splits[].sealed`（字段，不是 `role=sealed`）、`sealed_access_log_digest`、`sealed_allowlist_digest`、`self_attested` 与 `budget.verification_budget` 没有任何读取代码；`profile=external`、`declared_grade=C3` 加畸形 sealed/budget 仍可 `valid=true`（`SplitEntry` 与 `Budget` 只含 `packages/orsi-eval-demo/src/res1_check.rs:850`–`:886` 的字段，C3 只由 `profile=full` 映射 `:3222`–`:3227`）。

`approval_mode` 被 d1 规则读取并影响 valid/REJECT，但不在 `normalize_change` 的 `approval_grant` 投影里，因此不进 `request_digest`；缺省、`one_shot`、`allow_session` 三种 claim 可以共享同一 digest。同类身份缺口还包括 `verifier.verifier_id`、`verifier.calibration_id` 与 `approval_grant.grant_ref`：`normalize_verifier` 只哈希 `vq_status`/`same_source`/`vi_level`，grant 投影不含 `grant_ref`，因此仅在 verifier 或 grant 身份上不同的 claim 也可得到同一 digest（d1 读取 `packages/orsi-eval-demo/src/res1_check.rs:984`–`:991`；投影 `:3879`–`:3887`；`request_digest` `:3646`）。

one-shot grant 只要求 `max_uses > 0`，`approval_mode=one_shot` 与 `max_uses=100` 可以并存；`approval_grant.expires_at` 与 claim 级 `measured_at` 或当前日期没有比较（claim 顶层 `expires_at` 只与 `measured_at` 比顺序；`packages/orsi-eval-demo/src/res1_check.rs:2031`–`:2037`、`:2041`–`:2046`、`:2069`–`:2090`）。

`freeze_receipt.kind`/`digest` 解析后不使用（结构体带 `#[allow(dead_code)]`），不核对 manifest 的 `anchor-frame-v1` 或 `task_set_digest`；`prereg.frozen_at` 只校验日期格式，不与 `measured_at` 比较（`packages/orsi-eval-demo/src/res1_check.rs:777`–`:779`、`:1707`–`:1727`、`:1895`–`:1900`）。

`design_match=false` 时 checker 无条件 cap C1，完全不读 schema 里的 `design_match_exception`；有合法 owner 例外的 claim 会被错误 cap（`packages/orsi-eval-demo/src/res1_check.rs:3247`–`:3251`）。

C4 声明只报 `E_C4_NOT_OPEN`，不追加 cap；`valid=false` 与 `effective_grade=C4` 可以同时出现。d2 只有 REJECT cap、没有 error，`valid` 仍可为 true（`packages/orsi-eval-demo/src/res1_check.rs:961`–`:967`、`:3479`–`:3485`）。

schema 与 checker 的 judge 条件不一致：checker 只对 improvement 要求 `judge.same_source`，schema 的 judge 对象对所有 family 都 required `[advisory_only, same_source]`；defeater 的 `evidence_refs` 在 schema 是 `minLength: 1`，checker 接受空字符串（checker `packages/orsi-eval-demo/src/res1_check.rs:1019`–`:1024`、`:3458`–`:3466`、`:3118`–`:3124`）。

`request_digest` 没有 `canonicalization_version` 字段；跨 checker 版本的规范化变化会产生不可检测的 digest 漂移（`packages/orsi-eval-demo/src/res1_check.rs:3646`、`:3830`）。

**Implementation status（2026-11-16）。** 本清单中的四条已在 `--res1-check` 落地 fail-closed 修复，设计语义未改：(1) C2/C3 improvement 缺顶层 `anchor` 对象不再保留 C2，而是保留 `W_ANCHOR_NOT_MODELED` 并追加 `anchor.not_modeled` C1；C4 不被该 cap 重新分类，仍只由 `E_C4_NOT_OPEN` 处理。(2) anchor split 缺省或 null 的 `provenance_class` 不再按宽松 `real_task` 放行，而是追加 `W_ANCHOR_PROVENANCE_MISSING` 与 `anchor.provenance_missing` C1；显式 `real_task` 不 cap 且与缺省同 digest，规范化与旧 digest 不变。(3) `method=exact_zero_event_upper` 现在要求 `regression_events=0`，正数（含不超过覆盖数）报 `E_ANCHOR_EVENTS` 并追加 `anchor.method` C1，`method=tost` 仍忽略该字段。(4) `request_digest` 增加 present-only/default-aware 身份投影：非默认 `approval_mode`、present 非 null 的 `verifier_id`/`calibration_id` 与 `grant_ref` 三键进入 digest，不含这些字段的旧 claim digest（`0cf90557…`、`a1e0a3fc…`）逐字节不变。§2/§4 的 1,012/851/133 是 `9a4e2b9` 快照；fail-closed 批次后 workspace 1,023、包内 862、`res1_check` 144，覆盖与机械加固后为 workspace 1,044、包内 883、`res1_check` 163（2026-11-16 实测），详见 [fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md) 与 [机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md)。仍维持 fail-open 或未签的项：anchor coverage 的嵌套 task-set 去重、按 events/count 重算 CP、`min_anchor_n` 5/10/29/59 与 T-03 读法、sealed/contamination/`verification_budget`/VQ-VI receipt、C4 前置条件、`canonicalization_version` 落点，以及 identity 投影的 J-12 口径确认；这些仍需 owner 签署或外部资源，不在本批机械修复内。

### 4.5 代码质量

RES-1 源码没有 TODO/FIXME/XXX/HACK；唯一 `#[allow(dead_code)]` 是 `res1_check` 的 `FreezeReceipt`；没有生产路径的 `unwrap()`。

重复逻辑仍在：`parse_date`/`days_in_month`/`is_leap_year` 在 `res1_check` 与 `res1_anchor_manifest` 逐字相同；`canonical_json`/`write_canonical`/`sha256_hex` 在 manifest 与 sim 逐字相同；`wilson_interval`/`snap_probability` 在 sim 与 `stats.rs` 逐字相同；四套 `required_*`/`optional_*` parser 各自维护。

`effective_grade` 对 cap 字符串调用 `Grade::parse(...).expect("cap strings are grades")`；当前所有 cap 来自静态字面量，但新增 cap 维度写错会 panic 而不是 typed error。

workspace 声明 `rust-version = "1.85"`，但 RES-1 代码使用 let-chains（1.88 稳定）与 `u32::is_multiple_of`（1.87 稳定），package 又没有继承 `rust-version.workspace`；按声明构建会失败。

### 4.6 资源边界

`--res1-anchor-sim` 对 `replicates`、`n_values`、`universe_n` 各自设了 100000 上限，但对 cell 乘积、数组长度与每 task 每 replicate 的 SHA-256 重算没有聚合预算；合法请求可以长时间占满 CPU 或内存。

`--res1-anchor-manifest` 的 `target_sizes`、`tasks`、`other_splits` 同样没有长度或乘积上限；当前没有 wall-clock 或 memory cap。

## 5. 文档与 claim 复盘

### 5.1 冲突表

| 冲突 | 一处写法 | 另一处写法 | 影响 |
|---|---|---|---|
| C2 anchor 最低证据 | 设计 §3.3 第 234 行：anchor measured/frozen/≥5 且无越过非劣边界的回归 | 设计 §5.2 第 524 行：零事件上界未压到 margin 以下则 C2 不成立，最高 C1；29/59 是 10pp/5pp 的 n_req | 同一 anchor 结果可得 C2 或最高 C1；checker 只按 `min_anchor_n` 判 |
| T-03 的 `point≤margin<upper` | S2 T-03 建议归 C1/insufficient；设计第 251 行已写成待签 | checker 与 `--res1-anchor-sim` 按 `point_or_upper_rejects` 字面 REJECT，没有 C1 分支 | 同一结果可得 REJECT 或 C1；owner 未签前不能当已解决 |
| `G_min` | 设计 §7.4 建议 ≥3 | P0 协议 EXP-05 写 4；R1-10 写无默认值、候选 3/4 | C4 开放条件无法唯一确定 |
| 设计版本 | 头块与 §0 写 `Version: 0.2` | §10.2 写 RES-1 spec `Version: 0.1` | 读者无法判断该句指文档版本还是 schema 目标版本 |
| judge 字段 | schema 对所有 family required `[advisory_only, same_source]` | checker 只对 improvement 要求 `same_source` | diagnostic claim 可被 checker 接受、被 schema 拒绝 |
| defeater evidence | schema `items.minLength: 1` | checker 接受空字符串 | schema-valid 消费者与 checker 分歧 |
| budget 例外 | 设计 §3.3 第 252 行：design match=false 且无 owner 例外才 C1 | checker 无条件 C1；schema 有 `design_match_exception` 但无 parser | 带例外的合法 claim 被错误 cap，例外字段无法被检查 |

### 5.2 陈旧计数

| 指标 | 文档里的旧值 | HEAD 实测 |
|---|---|---|
| workspace 测试 | 966、988 | 1,012 |
| package 测试 | 827 | 851 |
| `res1_check` 测试 | 115、116 | 133 |
| `res1_schema` 测试 | 21 | 27 |
| `res1_golden` 测试 | 7 | 8（163 条 vector） |
| check-docs 篇数 | 104 | 114 |
| 设计版本 | 0.1（readiness 与 §10.2） | 0.2 |
| owner 决策数 | 16（readiness） | 17（R1-17 已加入） |
| 仓内 toy anchor | 6 条、4 family（多份文档） | `fixtures/tasks.json` 为 4 family、4 条 anchor |
| offline pilot case ID | 48 | c2 readiness 复核为 49 |

这些旧值不是同一篇文档内部的笔误，而是同一事实在至少六处重复后的多版本漂移：根 README、package README、checker note、claim-schema 决策包、consolidation、readiness 各写一套。

### 5.3 重复事实与 one-fact-one-home

测试计数至少在六处重复，且出现 966/988/1,012 与 115/116/133 两套漂移；anchor 的 0/5=45.1%、0/25=11.3%、0/50=5.8%、29/59、5/10 至少在七处重复；toy anchor 的 4 family/6 条与 4 条两种说法同时存在；s2-pilot 的 15 条×4 候选与 c2-readiness 的 14 tasks×2 臂×K=3 两种分母混用。

按 `AGENTS.md` 第 9 行的 one-fact-one-home，这些重复都属违规：计数应由命令生成或只留在唯一验收记录，阈值推导应留在 decision-evidence §3，阈值表应留在 S2 T-01/T-02，其他文档只链接。

重复的直接后果是每次实现推进都要手工同步多处，而同步又漏掉，形成新的漂移；本窗口的 1,012/851 与 966/988 就是例子。

### 5.4 未支撑 claim 与 stale current

`2026-11-13-res1-decision-evidence.md` 仍写 schema、检查器、VQ/sealed 与 C4 测量「在仓库里都不存在」；schema 与 checker 已存在，checker 有 133 项测试。

`2026-11-13-res1-open-decisions-evidence.md` 仍按 16 项决策写覆盖 15/16；现行设计是 17 项，R1-17 未被覆盖。

`2026-11-14-res1-readiness-review.md` 的矩阵仍写 design Version 0.1、schema 目录不存在、checker 无 judge、115 测试、check-docs 104、0/16 签署；同一文档第 55 行又说 design 升 Version 0.2，内部已自相矛盾。

`2026-11-14-res1-claim-schema-decision.md` 仍写 workspace 988/package 827/check 116/schema 21/golden 7，并说根 README 的 966 是旧值；根 README 现在是 1,012，旧值只存在于这份报告里。

`2026-11-15-res1-claim-schema-consolidation.md` 仍写 §3.7 示例与 checker 有六处硬冲突、§3.3 第 251 行是无条件 REJECT；v0.2 示例已扁平化并通过 checker，第 251 行已条件化。该文第 391 行引用的 §5.2 行号 566 已漂移到无关段落；`2026-11-14-res1-readiness-review.md` 第 60 行引用的「§10.2（line 867）」同样已漂到无关段落（现行 §10.2 在 824 行）。

`2026-11-14-res1-s2-thresholds.md` 仍写 anchor 回归、contamination、judge authority、verification budget 都还没有进 checker；anchor 与 judge 的机械代理已进 checker，只有 contamination 与 verification_budget 未建模。同一文档 T-02 把 15pp 的双侧 n 写成 122（应为 23），并把 15pp 单侧写成 19（正确）。

`2026-11-14-res1-s2-pilot-design.md` 说 Phase 1 用 4 family/6 条 anchor，并让 n=5/10/29/59 来自 20-40 条仓内任务，同文档又说仓内没有 59 条；20-40 条池不可能产生 n=59。该文 B0 同时出现 15 条任务×2 臂×K=3（第 36 行）与 15 条任务×4 候选（第 60 行）两种写法，D1 用的是 59 条 anchor×5 q×3 replicates=885（第 37、72 行）；`2026-11-15-res1-c2-anchor-readiness.md` 第 142 行的 B0 又改用 14 tasks×2 臂×K=3=84 trials。

`2026-11-13-res1-p0-protocol.md` 仍写「完整矩阵与 40 组 golden vector 仍未做」；HEAD 已有 17 negative/11 boundary/15 positive/24 profile/74 re-grade/15 S2 anchor/7 judge 共 163 条。

`2026-11-14-reference-projects-deep-dive.md` 的「8 处 ORSI 文档矛盾」仍说 §3.7 示例因字符串 budget、嵌套 evidence_grade、缺顶层 profile 无法过 checker；v0.2 示例已通过 `--res1-check`（`valid=true`、`effective_grade=C1`、无 finding、只有 `profile→C3` 一条 cap）。

`2026-11-15-res1-judge-calibration.md` 第 230 行说 Harbor `verifier_mode.py` 内部默认 `SHARED`，第 263 行说 v0.25 任务创建路径对新任务默认 separate、旧任务保留原行为；两处默认分属不同代码路径，且第 263 行明确要求 J1 若声称隔离仍必须记录 `verifier_mode=SEPARATE` 与独立 env/network receipt。事实本身成立，但两处相隔 33 行、口径分散，只读前半句会误以为没有支配结论。

根 README 的 `--res1-check` 概述列了 d1/d2、re_grade、defeater，但没有列已实现的 judge authority 与 opt-in anchor；package README 与设计 §3.3 已列。

### 5.5 状态治理

RES-1 相关文档没有一篇 `Status: superseded` 或 `historical`；`.agents/research` 下 59 篇全部 `current`，`.agents/plans` 也没有退役记录。按 `.agents/README.md` 的状态表，`current` 是「时效未过」，但 11-13/11-14 的实现状态句在 11-15 已被改写，继续标 `current` 会让读者把旧快照当现行依据。

`check-docs --strict` 在本报告之前是 114 篇/0 告警、加入本篇后是 115 篇/0 告警，但都只覆盖 `.agents/` 与 `docs/`，不覆盖根 README 与 `packages/orsi-eval-demo/README.md`；两份 README 的计数、链接与实现状态句没有自动检查，这是 966/988/1,012 漂移长期未被发现的机制。

设计 §11.1 的报告清单没有链接 claim-schema-consolidation，而 claim-schema-decision §8 又把 consolidation 作为 profile/budget/anchor/G_min 的 current disposition；从决策表出发的读者看不到 R1-17 与 canonical 收口的现状文档。

## 6. 方法与统计复盘

### 6.1 算术复核

已复现的数值：0/5 单侧 95% 上界 45.07%、0/29 9.81%、0/59 4.95%、0/122 双侧 2.98%；10/5/20/15pp 的单侧 n_req 29/59/14/19，双侧 36/72/17/23；m=6 的 exact McNemar 双侧 p=0.03125，m=20 的条件 power 0.8042；TOST 在 `sigma_d=0.5`、10pp、power 0.8 时为 215/155；audit N=30 的 `upper_defects` 为 3/2/1/0。

公式族覆盖 Clopper-Pearson 与超几何反演、exact McNemar 与条件 power、TOST/单侧非劣、Holm 首步、NMB 方差恒等式、Wilson、splitmix64/CRN；算术层没有发现错误，主要风险在语义与证据边界。

### 6.2 统计语义

Holm 被文档与 `alpha_per_test` 描述成「每个 edge 的 per-test alpha=α/k」，但 Holm 只有第一步用 α/k，后续是 α/(k−i+1)；当前写法实际是 Bonferroni，按它规划会系统性高估 k 条 edge 所需的 discordant 数。

同一个 `alpha` 在 TOST 中按单侧每检验水平使用，在 exact McNemar 与 NMB 中按双侧水平使用；`alpha=0.05` 时 TOST 对应 90% 双侧区间，而 McNemar/NMB 是 95% 双侧，报告笼统写「95%」会混读。

`alpha` 只要求落在 (0,1)；`alpha>0.5` 时 TOST 的 `z(1-alpha)` 为负，样本量可退化为 1，且没有 warning；`--res1-anchor-sim` 已拒绝 alpha>0.5，`--res1-plan` 没有。

McNemar/Holm 只用严格 `p<alpha`，报告 S-4 写 Holm 用 `p≤α/k`；当 alpha 恰等于同向 p 时会差一个 m，应统一 `<` 与 `≤`。

`delta_nmb_usd` 没有 finite 检查；有限但极端的输入可能产生 inf，并输出 `status=calculated`、`sample_size=1`。

### 6.3 证据语义

`exact_zero_event_upper` 现在要求 `regression_events=0`：任何正数（含恰好等于覆盖数的 10）报 `E_ANCHOR_EVENTS` 并 cap `anchor.method` C1；测试 `anchor_exact_events_above_coverage_is_error` 断言 11/10/1 三种事件数都 invalid 并 cap `anchor.method` C1，只有 11 分支断言 `anchor.status=rejected`，10 分支另断言 `effective_grade=C1`，1 分支只断言 invalid、`E_ANCHOR_EVENTS` 与 `anchor.method` C1。旧断言「`regression_events=10`、`count=10` 时 `valid=true`（声明 C2）」是 9a4e2b9 前快照。

anchor coverage 是嵌套 `measured_n` 之和；引用 5 条和 29 条嵌套 anchor 会得 34，唯一任务仍是 29，足以过 `min_anchor_n=29`。

`prereg.frozen_at` 现在与 `measured_at` 比较：晚于即 `E_DATE_ORDER`（`valid=false`、无 cap），但删除顶层 `anchor` 会同时擦掉该 error，已在 caveat/README 披露并加回归 pin；改判仍归 R1-3。

`freeze_receipt.digest` 不与 `task_set_digest`/`selection_digest` 比对；任意带日期的 receipt 可以满足任意 anchor split。

`disjoint_from` 的 `task_overlap_count==0` 在 target 解析与 stale digest 检查之前 `continue`，零 overlap 的 stale digest 与未知 split id 都不报 warning。

VQ/VI cap 只是枚举算术：checker 不读 G5/G6、no-write/no-read、独立 verifier receipt；`visibility_receipt_digest` 可选且不读。`vq_status=ADMITTED`、`vi_level=VI2a` 与 `same_source=false` 三个字段即可到 C2。

judge 只读 `advisory_only`/`same_source`；calibration 与 `jvr` 仍不读取；`verifier_id`/`calibration_id` 不参与 finding/cap，但 present 非 null 时先按 schema 校验形状并作为身份绑定进入 digest，因此「从不读取」不再成立；judge 产生 verdict 或校准抬高 grade 不可机械检测。

### 6.4 仿真语义

`family_clustered_icc_is_declared_not_estimated` 说 n≤family_count 时计数分布与 independent 不可区分，但这只对 round_robin/fixed_ids 成立；SRS 可能同族多条或整族缺席，族效应仍造成任务间相关。

`run_noise_k_reduces_measurement_variance_only` 说增大 K 只降低测量方差，但 `any_fail` 的逐任务失败概率 `q'=1-(1-q)^K` 随 K 上升，改变的是退化概率而不是平均噪声；caveat 应按 aggregation 条件化。

Wilson 区间只对 `fixed_k` 退化；legacy independent 的 q=0/q=1 cell 每个 replicate 完全相同，仍报 Wilson，属于为 fixed_k 拒绝的 pseudoreplication。

`min_anchor_n` 只改 `status` 标注，不改变任何模拟、比例或决策；`below_min_anchor_n` 不是阈值裁决，字段名与 rates 同表容易被下游误读。

### 6.5 对外 caveat

`--res1-plan`：只做 planning，输入是假设不是实测；不是 claim、不是签署、不是平台可达性证明。

`--res1-check`：只检查 claim envelope 的机械子集；`valid=true` 不表示证据真实、不表示 grade 已挣得、不替代 owner 签署。

`--res1-anchor-manifest`：只证明给定 frame 的 manifest 可复算；不证明冻结真实、不证明随机选样、不证明跨 frame 证据。

`--res1-anchor-sim`：只证明给定模型与参数下的模拟行为；不是实测、不是 power proof、不是阈值签署；新 kind 参数全部未签。

`res1-claim-1` schema：只固定 checker 今天接受的 active 根；canonical 与 JVR 未切根，schema 落文件不等于签署。

## 7. 过程复盘

### 7.1 返工清单

| 返工项 | 触发 | 成本 | 当前状态 |
|---|---|---|---|
| M4 `single_disaster` 重复计数 | 两位审查员独立发现 `base_q` 退化与 disaster 位点做加法而非并集；`base_q>0 && disaster_prob>0` 时 k 可超过 n，debug 构建 panic | 同一 workflow 的 Review+Fix 约 56 agent-minutes（整条 9-agent workflow 为 111.9 分钟），README 示例 mean_point 从 30.30/30.35 改为 29.00/29.30，golden 重生成 | 已修为 `base ∪ disaster`，新增两条并集测试 |
| anchor manifest digest 绑定 | 审查发现 `checked_digest`/`task_set_digest` 未按 manifest 契约生成 | 一轮 fix 与独立复算测试 | 已修，task_set/selection/freeze 有独立复算 |
| system fixture canonical 预算 | 审查发现 fixture 名叫 canonical 却用 active 根旧 budget，按 `$defs/canonical_budget` 会失败 | 一轮 fix 与 pinned digest 重算 | 已修，system-schema note 有复审修订段 |
| JVR 验收与「不改 schema」边界冲突 | implement prompt 要求 jvr 非 diagnostic_only → error/REJECT，但设计只要求 diagnostic_only、schema 明写 checker 不读 jvr，且本批禁止改 schema | 7 条验证命令全部 exit 0，semantic verify=fail；high finding 只能降级为 J-09 延后 | 未实现，schema 与 checker 故意不同步 |
| claim-schema synthesis 失败 | synthesis agent 5 次 StructuredOutput 都缺 required 字段 | 13 个 agent、20 分钟后 status=failed、result=null，主会话手工综合 | 报告已落盘，但结构化汇总丢失 |
| 并发 workflow 冲突 | A1 实现与 A1 review-verify 重叠 45 分钟，review 把未提交的 S2/S5 改动误判为范围违规 | 审查结论需人工剔除，提交把多批特性打在一起 | 未加文件锁，只靠 prompt |
| review 允许文件清单过窄 | 根 README 966、offline-pilot 805/966、design §3.1/§3.2 等不在 fix 清单 | 多条 medium finding 只能记 open_issue | 未闭合 |
| 测试计数漂移 | 至少 3 个 workflow 的 review 都在查计数；根 README 从 770→994→1,012，决策包停在 988/827/116/21/7 | 反复人工核对 | HEAD 与根 README 一致，旧文档仍漂移 |
| 最终 workspace 证据缺失 | 提交说明写 workspace 1,012 passed，最终 verify 只跑 package 851 | 提交粒度与验收粒度不一致 | 未补 workspace transcript |
| reverify 不收敛 | C2 13 条、J1 7 条、system profile 12 条 issues_found 后没有第二轮 fix | 三个 workflow 仍标 completed | J1 Harbor 默认值等仍 open |

### 7.2 成功经验

双审加 fix 加 verify 的组合有效：10 个带 review 的 workflow 产生 121 条 finding（7 high / 38 medium / 76 low），6 个 distinct high 里 5 个在提交前修复；M4 并集、anchor digest、manifest `task_set_digest`、system fixture budget 都是单看测试全绿、只有跨文件审查才发现的语义问题。

证据标签与独立核验有效：research workflow 要求每条 finding 带 `source_path`、行号、逐字 quote、confidence 与 implication，独立 verifier 重开文件核对；claim schema 决策包 60 条 findings 为 51 confirmed/9 partial/0 refuted，readiness 40 条为 37/3/0。

只读、允许文件清单与「不要为了通过测试改期望」的约束有效：judge authority 批次的最终 verify 7 条命令全部 exit 0，没有出现 implementer 改测试期望掩盖失败。

system-schema note 的「复审修订」段是本次最有效的 note 结构：它把 reviewer 指出的五个问题与逐条闭合写成可审计链，而不是把复审结果混进状态句。

### 7.3 失败模式

验收条件与 owner 已签规则脱节：JVR 的 error/cap 级别从未被设计规定，验收却要求实现；结果只能 verify=fail 或越界改 schema。

`completed` 掩盖未收敛：19 个 workflow 中 18 个 completed，但 3 个 research workflow 的 reverify 仍返回 issues_found（C2 13 条、J1 7 条、system profile 12 条），顶层状态没有区分 completed_clean 与 completed_with_open_findings。

review verdict 枚举不统一：实际出现 `changes_requested`、`request_changes`、`approve_with_minor_findings`、`approve_with_nits`、`approve_with_followups` 五种拼写，schema 的 verdict 是自由 string，编排脚本无法用单一值判断是否进入 fix。

review 基于活动工作树：A1 review 在实现未完成时审查，把其他批次的改动误判为本批范围；没有冻结 base commit 或 stash snapshot。

合成 schema 过复杂：synthesis agent 的 required 字段太多，5 次重试后仍失败；没有 partial-result 通道，scout/verifier 产物没有结构化汇总。

最终 verify 只跑 package：提交说明的 workspace 1,012 没有对应 transcript；静态计数与通过记录被混为一谈。

### 7.4 Workflow 改进

阶段边界：research-only 与 implementation 拆成两次 workflow；复杂 synthesis 先落报告再起实现，避免 13-agent 的 synthesis 单点失败拖死整批。

并发控制：同一模块同一时间只允许一个 implementation workflow；review/verify 基于冻结的 base commit；需要并行时用文件锁或显式分片。

状态与验收：所有 REVIEW_SCHEMA 用 enum verdict；workflow result 加 `accepted`、`acceptance_met`、`open_findings_count`；verify 分开 `commands_green` 与 `semantic_acceptance`。

未收敛处理：reverify 还有 high/medium 就再跑 fix，最多 2 轮后标 `completed_with_open_findings` 并阻断 commit。

允许修改清单：覆盖所有会被本批语义改变的状态文档；不覆盖时建带 owner 的 status-sync 后续批次，而不是把问题留在 open_issue。

合成 schema：拆成必填小结加可选分节；失败时保留 scout/verifier 的 partial 结果，至少让原始证据落盘。

计数与阈值：不手写；由命令生成状态块，或只链接唯一家；提交说明附命令与日期。

测试矩阵：每个模型/状态的每个非零交叉项至少一个组合，并对 `degraded<=n`、`point<=100` 等不变量加断言。

## 8. 外部定位

### 8.1 可辩护的窄主张

可辩护的第一类主张是负向检索结果：在 2026-11-13 的四条侦察线范围内，未检索到把 per-change 单位、claim grade 与 allowed/prohibited wording、split/budget/verifier 绑定合在同一份正式标准里的工作；这是「本次未检索到」，不是存在性、优先权或「首个」的证明。

可辩护的第二类主张是工具面：仓库有四个可复算的只读规划/一致性/模拟工具与 163 条 golden 回归，且这些工具明确不认证证据真实；可以说「有可复算的机械检查与规划工具」，不能说「评测标准已实现」或「工具已验证证据」。

可辩护的第三类主张是状态：RES-1 是 `Type: spec`、`Status: draft`、`Version: 0.2`，0/17 owner 签署、0 外部采用、0 独立审计、0 法务审查；这些都能由头块与报告核对。

### 8.2 不可辩护的话

「首个/唯一」不可辩护：证据是有限语料上的负向检索，且已有四篇 2026-09 至 11 的直接先例覆盖 claim-indexed reporting、benchmark 复用、verifier 共演化与 RSI 成本核算；地形报告自己写明并非无人研究 claim 与证据对应，也并非无人控制 benchmark 复用误差。

「最先进/领先/最优」不可辩护：没有与任何替代标准或工具的对照评测，没有外部采用，也没有预注册的比较标准。

「行业标准/已被采用/已验证」不可辩护：没有跨框架采用的统一报告 schema，RES-1 是 draft，0 签署、0 采用、0 外部治理；`verified` 只能用于代码测试层面并注明测试对象。

「5 条 anchor 零回归 = 没有破坏已有能力」不可辩护：0/5 的单侧 95% 上界约 45.1%，只能排除 grossly broken；强措辞需要 TOST 或 exact upper 落在预注册 margin 内。

「judge 已校准 / κ 通过 / FAR/FRR 达标」不可辩护：这些需要第二标注者、第三裁决者、真实 judge 与 owner 签署，当前全部未发生。

「schema 已冻结 / 标准已生效」不可辩护：schema 与 fixture 落文件只固定 checker 当前接受的形状，R1-17 明确「schema 落文件不等于签署」。

「C4 / recursive self-improvement 成立」不可辩护：v0.1 的 C4 是 reserved/closed，任何 C4 声明都是 `NOT_RUN` 或拒绝；仓库没有多代复利证据。

用公开 benchmark 分数支撑「能力提升」或 C2 不可辩护：`provenance_class=public_benchmark_proxy` 被强制为 direction-only、最高 C1，公开源没有 sealed_read。

### 8.3 对外模板

约 50 字口径：RES-1 是未签署的 draft，仅有只读规划与机械检查；尚无 C2+ 证据，未获外部采用，不构成标准。

约 150 字口径：RES-1 是未签署的评测标准 draft，约束「一次改动允许说什么」。仅有只读规划、机械一致性检查与 golden 回归，且不认证证据真实；尚无 C2+ 证据，C2-eligible anchor 为 0，judge 仅 advisory 且未校准，未获外部采用、独立审计或法务审查；不得称首个、唯一、最先进或行业标准。

两个模板都保留 draft、未签、无 C2+ 三个限定；对方要求 C2+ 或行业标准措辞时，应转 owner 与法务，不得即兴加码。

### 8.4 升级条件

升级措辞的第一道门是 owner 逐项签署 R1-1..R1-17，没有默认同意；签署后可从 draft 升为现行标准候选，但不能写「已验证」。

证据 C2 需要一条真实 anchor 评测：59 条（或 sign-off 的 n_req）real_task anchor、baseline vs candidate、K runs、sealed_read、frozen、逐 task license receipt，并与主效应、预算、verifier、污染四项合取；当前 0 条 C2-eligible。

升级为「被采用/行业标准」需要至少一个外部组织在真实评测中使用并产生可核对报告；当前没有采用，也没有生产实现。

对外 C3/C4 或强措辞需要独立审计、第二 principal 与独立复现；单用户无法产出 human-human κ、第三方审计或独立复现，因此对外 C3/C4 很可能默认不可达。

法务升级条件包括逐 task 的 source URL、license、instruction/gold/test patch 来源、collection date、transformation history 与 pinned digest；登记许可不等于 cleared，仓根 LICENSE、THIRD_PARTY_NOTICES 与再分发许可仍未完成。

## 9. 风险登记

| 级别 | 风险 | 触发条件 | 影响 | 缓解 | Owner |
|---|---|---|---|---|---|
| P0 | 机械 C2/C3 被当证据等级 | 对外引用 `valid=true` 或 `effective_grade=C2/C3` 的输出、截图或报告 | 证据通胀、错误对外声明 | 输出加 `mechanical_only`/`planning_only`；C2+ 缺 anchor 落 cap 或 `NOT_RUN`；文档统一口径 | 实现 owner + 项目 owner |
| P0 | C3 sealed 与 verification_budget 未建模 | claim 声明 C3 并写畸形 `sealed_*` 或 `verification_budget` | 无证据 C3 可通过 | 要么实现检查，要么把 C3 声明 cap 到 C2 或标 `NOT_RUN` | 项目 owner（R1-8/R1-15）+ 实现 owner |
| P0 | VQ/VI 未 verified | `vq_status=ADMITTED` + `vi_level=VI2a` + `same_source=false` 即可到 C2；checker 不读 VQ-G5/G6、no-write/no-read receipt 或独立 verifier receipt | C2 verifier 条件可伪造；`valid=true` 被当已验证 | 未 verified 时 cap C1/UNSCORED；VQ receipt 绑定；补 `verification_budget` 条件 | 项目 owner + 实现 owner |
| P0 | anchor 自报与 exact 方法漏洞 | `min_anchor_n=1`、嵌套 coverage、10/10 events 配 upper=5、省略 provenance | 机械 C2 无证据；coverage 不是独立样本量 | 要求 `regression_events=0` 或重算 CP；coverage 用唯一 task；阈值表版本化；provenance 必填 | 项目 owner（R1-3/R1-6）+ 实现 owner |
| P0 | 阈值冲突未签 | 按 §3.3 或按 §5.2 规划/判定；按 `point_or_upper` 判 REJECT；`G_min` 3 vs 4 | 同一 anchor 结果可得 C2 或 REJECT；C4 门槛不唯一；pilot 预算差数倍 | owner 签 A/B/C、T-03 与 G_min；文档统一条件式；checker 标注 unsigned interpretation | 项目 owner |
| P0 | C2 anchor 为 0 且无许可任务池 | 对外称 C2 或启动 pilot | 无法产出证据；可能用 proxy 凑数 | 标 `blocked`/`NOT_RUN`；决定内部 post-cutoff 池与逐 task 许可 | 项目 owner + 法务 |
| P1 | schema 与 checker 漂移 | diagnostic judge 缺 `same_source`、defeater 空串、`design_match_exception`、canonical/JVR | 两个校验器语义不一致，schema-valid 与 checker-valid 分叉 | 以 owner 签署口径收敛；drift gate 覆盖条件 required 与 minLength；补四个输出 schema | 实现 owner |
| P1 | 文档 current 快照过期与计数漂移 | 读者按 `Status: current` 引用 readiness/S2/P0 等旧快照 | 误判实现面与样本量 | 逐篇更新或翻 `historical`/`superseded`；计数只留唯一家；check-docs 覆盖两份 README | 文档 owner |
| P1 | digest 身份缺口 | `approval_mode`、`verifier_id`、`calibration_id` 或 `approval_grant.grant_ref` 变化；跨 checker 版本；复用 freeze receipt | ledger 不可追溯；不同效力 claim 共享 digest | 上述身份字段入 normalize；加 `canonicalization_version`；receipt digest 绑定 | 实现 owner |
| P1 | one-shot grant 语义被绕过 | d1 claim 写 `approval_mode=one_shot` 与 `max_uses=100`；`expires_at` 过期 | d1 门槛失效 | 要求 `max_uses=1`；`expires_at` 与 claim `measured_at` 或当前日期比较 | 实现 owner + 项目 owner |
| P1 | 仿真与 manifest 无聚合上限 | 大数组合法请求 | CPU/内存耗尽，CI 不可控 | cell/work cap、按 `(replicate,family)` 缓存、数组长度上限、wall-clock cap | 实现 owner |
| P1 | judge 未校准、JVR 延后 | 对外称 judge 已校准或 C2 verifier 条件成立 | 证据越界；schema 与 checker 故意不同步 | 保持 advisory；J1 pilot 需第二/第三标注者与 600 次调用；JVR 标 `diagnostic_only` | 项目 owner + 外部资源 |
| P1 | 单用户结构性限制 | 需要 C3/C4、human-human κ、独立复现或第三方审计 | 这些等级永不可达 | 配置独立审计者、第二 principal、独立 operator；否则明确 `NOT_RUN` | 项目 owner |
| P1 | 数据与法务许可未清 | 对外发布 anchor、引用第三方数据、商业材料使用 NC 数据 | 许可与再分发风险 | 逐 task license receipt；RSIGym/ModularRSI 的 NC 许可不进商业材料；法务书面意见 | 法务 + 项目 owner |
| P2 | MSRV 声明与实现不符 | 按 `rust-version = "1.85"` 构建 | 使用 let-chains 与 `is_multiple_of` 失败 | 升到 1.88+ 或替换语法；package 继承 workspace MSRV | 实现 owner |
| P2 | 慢测试成本 | CI 跑两个 8000-replicate M5 测试 | 每次约 3 秒，与其余 76 项不成比例 | 降到 2000-4000 或标 bench/ignored | 实现 owner |
| P2 | 重复统计/digest helper | 修改一处 Wilson、日期或 canonical 逻辑 | 三套副本语义漂移 | 抽共享模块并加交叉一致性测试 | 实现 owner |

## 10. 下一步

1. 现在能做：给 `--res1-check`、`--res1-plan`、`--res1-anchor-sim` 的输出加 `mechanical_only`/`planning_only` 与 `threshold_source=claim` 机读字段，让下游无法把机械结果当证据。
2. 现在能做：收紧 anchor fail-open——`exact_zero_event_upper` 要求 `regression_events=0` 或按 events/count 重算 CP；coverage 改唯一 task 集；C2+ 缺 anchor 落 cap 或 `NOT_RUN`。
3. 现在能做：补 digest 与 receipt 绑定——`approval_mode`、`verifier_id`、`calibration_id`、`approval_grant.grant_ref` 入 normalize，`freeze_receipt.digest` 与 `task_set_digest`/`selection_digest` 比对，加 `canonicalization_version`。
4. 现在能做：收敛 schema 与 checker——judge `same_source` 全 family、defeater `minLength`、`design_match_exception` 实现或移除；给四个输出补 JSON Schema 文件或明确标「schema 仅散文」。
5. 现在能做：清理文档状态——逐篇更新或翻 `historical`/`superseded`；删除手写测试计数，改链接唯一家；修 T-02 的 15pp 双侧 23、G_min 3/4、§10.2 版本句、§5.2 行号。
6. 现在能做：测试与资源治理——把两个 8000-replicate M5 测试降规模；golden 加 `caps.len()`/`findings.len()` 精确集合断言；加 anchor 数值独立复算与跨模块 Wilson 一致性测试；加 sim cell/work cap。
7. 现在能做：修 MSRV——`rust-version` 升到 1.88+ 并让 package 继承，或替换 let-chains 与 `is_multiple_of`。
8. 需 owner：签 R1-3（anchor rule、5/10/29/59、δ、单/双侧）与 R1-6（alpha、power、MID、缺失策略）。
9. 需 owner：签 R1-7（judge advisory、JVR `diagnostic_only`）与 R1-17（active 根与 canonical 切换）。
10. 需 owner：签 R1-8/R1-15（sealed 执行边界与 `verification_budget` 单位/默认值），并裁决 C2 在真实 anchor 池到位前是否正式标 `blocked`/`NOT_RUN`。
11. 需外部资源：跑 C2 anchor pilot——59 条（或 sign-off 的 n_req）real_task、sealed_read、frozen、逐 task license receipt；没有许可时保持 `blocked`，不用公开源或 synthetic 凑数。
12. 需外部资源：跑 J1 最小 pilot——第二/第三标注者、600 次 judge 调用、gold 冻结与 κ/FAR/FRR 复算；同时安排独立审计与法务书面意见。

## 11. 教训

1. 状态词必须分层：`implemented` 不等于 `tested`，`tested` 不等于 evidence；任何工具输出都带 `mechanical_only`/`planning_only`，任何报告都带签署状态。
2. 未签规则只能是 `provisional`，不能驱动 REJECT 或验收 fail；验收条件必须来自 owner 已签的规则矩阵，不能由编排脚本自造。
3. 同一模块同一时间只允许一个 implementation workflow；review/verify 必须基于冻结的 base commit，并发需要文件锁而不是只靠 prompt。
4. 每个 workflow 用 enum verdict 与 `acceptance_met`/`open_findings_count`；`completed` 不等于收敛，reverify 有 high/medium 就继续 fix 或阻断。
5. `commands_green` 与 `semantic_acceptance` 分开报告；提交说明必须附 workspace 级命令与 transcript，不能只写静态计数。
6. 允许修改清单必须覆盖所有会被本批语义改变的状态文档；否则建 status-sync 批次，不允许把「review 发现但无权改」留在 open_issue。
7. 计数、阈值、版本不手写：由命令生成，或只留在唯一家并让其他文档链接；每次实现推进同批扫描状态句。
8. 复杂 synthesis schema 拆成必填小结加可选分节；失败时保留 scout/verifier 的 partial 结果，避免整批 13 个 agent 的产出随一次 StructuredOutput 失败消失。
9. 每个模型/状态的测试矩阵覆盖非零交叉项，并对 `degraded<=n`、`point<=100`、`caps.len()` 等不变量加断言；只测零效应角落会漏掉重复计数这类 high bug。
10. 文档复核先解析 `Type`/`Status`；`current` 快照必须带 as-of 日期与失效条件，过期就翻 `historical`/`superseded`，不能靠读者自行判断。

## 相关

- [RES-1 设计草案 v0.2](../plans/2026-11-13-res1-design.md)
- [RES-1 readiness 审查](2026-11-14-res1-readiness-review.md)
- [RES-1 C2 anchor readiness](2026-11-15-res1-c2-anchor-readiness.md)
- [RES-1 J1 judge 校准](2026-11-15-res1-judge-calibration.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [RES-1 claim 标准收口](2026-11-15-res1-claim-schema-consolidation.md)
- [RES-1 anchor 仿真 M3-M5](2026-11-15-res1-anchor-sim-m3-m5.md)
- [系统级 RSI profile](2026-11-15-system-level-rsi-profile.md)
- [评测标准地形](2026-11-13-eval-standard-landscape.md)
- [RES-1 P0 协议](2026-11-13-res1-p0-protocol.md)
- [RES-1 决策证据](2026-11-13-res1-decision-evidence.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [评测器 README](../../packages/orsi-eval-demo/README.md)
- [claim schema 文件](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)
- [RES-1 check 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)
- [RES-1 anchor manifest 实现笔记](../notes/implemented/architecture/2026-11-14-res1-anchor-manifest.md)
- [RES-1 anchor sim 实现笔记](../notes/implemented/architecture/2026-11-15-res1-anchor-sim.md)
- [RES-1 system schema 笔记](../notes/implemented/architecture/2026-11-15-res1-system-schema.md)