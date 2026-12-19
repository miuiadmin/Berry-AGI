# RES-1 readiness 审查：现在到底能做什么，什么还不能做

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：对 RES-1 设计、证据、S1/S2、pilot、代码与外部约束做一次全面 readiness 审查，结论是当前只能按 draft 做 Lite/C0-C1 的只读机械检查与可行性规划，不能产出任何 C2/C3/C4 证据，也不能声称 schema 已冻结或标准已生效；16 项 owner 决策 0 签署（2026-11-14 审查快照；设计 §11.1 现为 R1-1..R1-17 共 17 项，全部未签）。

## 0. 问题、方法与边界

### 0.1 问题

到 2026-11-14，仓库已经有 RES-1 设计、两份决策证据、S1 claim-schema、S2 阈值、S2 pilot、参考项目深挖，以及 `--res1-plan`、`--res1-check`、`--res1-anchor-manifest` 和 golden vectors。但这些材料分散在 10+ 份文档里，且状态词混用（draft/provisional/implemented/verified/blocked）。需要一次全面审查回答：哪些是已实现且验证的，哪些只是 schema 草案，哪些被 owner/平台/外部资源阻塞，下一步最小可做什么。

### 0.2 方法与核验

四条线并行：设计与文档、代码实际面、owner gates、外部约束。每条线读本地文档/代码，产出带 `source_path:line`、逐字 quote、status（implemented/verified/provisional/blocked/contradiction）的 findings；独立核验员重开文件行核对。共 40 条 findings：37 confirmed、3 partially_confirmed、0 refuted。3 条 partial 主要是：把「设计判断」当「已规定」、以及把并发修改中的文件状态当稳定快照。

综合阶段把 findings 合并成 12 行 readiness 矩阵、10 条 top conflicts 与 8 步 next actions。本文没有运行参考项目代码；代码行数/测试数来自静态读取与既有测试输出，未在本文写作时重跑全 workspace。

### 0.3 证据标签与读法

`implemented` = 代码/文档已存在；`verified` = 有测试或静态核对支持；`provisional` = 只有草案/待签默认；`blocked` = 缺 owner/平台/外部资源；`contradiction` = 文档或代码之间互相矛盾。`A/P/D/G` 沿用前几份报告。

### 0.4 边界

本文是 readiness 快照，不是 owner 签署，也不是实测报告。A1 `--res1-anchor-manifest` 已完成独立审查；manifest↔claim digest 契约已修（`other_splits[].task_set_digest` 原样回显为 `disjointness[].checked_digest`，`task_set_digest` 改为纯任务集身份，`selection_digest` 绑定 frame/n），测试 44 项。2026-11-16 只同步了 §2 S2 anchor 行的缺 anchor cap 描述；矩阵其余行、owner 决策计数（0/16）与测试计数仍是 2026-11-14 快照，当前行为见 [checker 实现笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md) 与 [评测器 README](../../packages/orsi-eval-demo/README.md)。

## 1. 结论

**readiness verdict。** RES-1 现在只能按 draft 做 Lite/C0-C1 的只读机械检查与可行性规划（`--res1-plan`、`--res1-check` 机械子集、`--res1-anchor-manifest` 与 golden 回归），不能产出任何 C2/C3/C4 证据，也不能声称 schema 已冻结或标准已生效：16 项 owner 决策 0 签署（2026-11-14 快照；当前 R1-1..R1-17 共 17 项，0/17 签署）、anchor 规则与 profile/budget 仍在文档层冲突、S2 pilot 无实测数据、平台与外部审计均不满足。

**一句话分工。**

- `--res1-plan`：算 planning 数字，不实测、不 claim。
- `--res1-check`：验 claim envelope 的机械子集，`valid=true` 只表示没有机械 error，不表示证据真实或 grade 已挣得。
- `--res1-anchor-manifest`：生成确定性 anchor manifest/freeze/disjoint；`task_set_digest` 是纯任务集身份，`selection_digest` 绑定 frame/n，端到端测试覆盖 manifest→claim→check，但仍不证明冻结真实。
- golden vectors：固定当前 mechanical checker 的回归网，不是 S1 canonical schema 的验收。

## 2. Readiness 矩阵

| 区域 | implemented | verified | provisional | blocked | next |
|---|---|---|---|---|---|
| RES-1 设计/决策 | `Type: spec`、`Status: draft`、`Version: 0.1`；§3.3 24 行矩阵；R1-1..R1-16 全部有建议（2026-11-14 快照；当前 R1-1..R1-17） | 头块与 §11.1 已核对；仓库内 0/16 签署（2026-11-14 快照；当前 0/17） | 全部数值默认（δ、G_min、κ、14/29、1.2×、12 个月 TTL）与 §3.3/§5.2 规则 | owner 未签；R1-1 的 RES-0 successor/profile 共存未裁决 | §11.1 加签署状态列；同批改 Updated 与 §0 现状清单 |
| `--res1-plan` | `res1-plan-2` 零事件上界、margin 反推 n、exact McNemar、TOST/非劣、Holm、ceiling；68 测试 | 源码自述与测试名静态核对；本轮未重跑 | 所有代入值是假设/规划算术，未接实测 σ_d/discordance | R1-3/R1-6/R1-9 未签；B1 未跑 | 只当 feasibility check；B1 实测且 owner 签署后才引用数值 |
| `--res1-check` 机械子集 | profile/evidence_level cap、budget、verifier、split role/overlap、d1/d2、日期、re-grade、defeater 结构、anchor opt-in；115 测试 | caveat 明说完整 §3.3 矩阵未实现；本轮未重跑 | `valid=true` 只表示机械规则无 error；d1 缺 Grant 只发 error，不追加 REJECT cap | contamination、judge、verification_budget、C4、完整 schema 未建模 | 补 caveat 与 C2+ 是否绑定测量报告的规则；扩展 verification_budget；d1 缺 grant 改 REJECT cap |
| S1 canonical schema | S1 决策包提出十项 canonical 与字段表；无 JSON Schema 文件（schema 目录不存在） | S1 自称所有字段在签署前只是 `D`；defeater 在设计稿无家 | profile、budget、role=anchor、verification_budget、contamination/judge、plan_ref、Grant、defeater 十项待签 | R1-2/R1-7/R1-8/R1-13/R1-15 未签；§3.7 示例与 checker 冲突 | owner 签 §1.2 十项；写唯一 JSON Schema；重写 §3.7 为可过 schema+checker 的 fixture |
| S2 anchor | `res1-check` 的 opt-in anchor 覆盖/冻结/同码/provenance/exposure/disjoint/single-arm/回归；`res1-anchor-manifest` 确定性 manifest；44 测试 | 缺 anchor 发 `W_ANCHOR_NOT_MODELED` 并 cap `anchor.not_modeled` C1（effective_grade=C1）；manifest digest 可复算；manifest→claim→check 端到端通过 | 5/10/29/59、margin、point-only vs point-or-upper、单/双侧、direction 全部未签 | 仓内只有 4 family/6 toy anchor，无 59 条；外部任务源与许可未定；R1-3/R1-6 未签 | owner 选 A/B/C 与 rule；统一 §3.3/§3.4/§5.2/§10.5；跑 A1 12 个 manifest 实测 |
| contamination | 设计 §6.1 四字段与 §6.7 cap；S2 T-05..T-07 公式与 14/14+0/29、29/29+0/59 | checker caveat 明说未建模；T-05/T-06 逐字含 0.80/0.10、0.90/0.05 | canonical enum、type→probe、analysis unit、14/29、0.80/0.10、29/59、0.90/0.05 全部未签 | 无 known-positive/negative fixture 与数据许可；C3 需独立 operator，默认不可达 | 先跑 CT1 Stage 1 反恒真门；owner 冻结 enum/映射；再取得有许可的 known-negative |
| judge/JVR | 无 judge 实现；checker 无 `jvr` 字段（0 次）；设计 §5.5–§5.7 的 VQ/VI/JVR 全为 `D` | checker 中 `jvr` 0 次；T-09 的 gate κ 标为休眠 | FAR/FRR 10%/15%、15%/20%、κ 0.60/0.45、五层各 10 对、pair 定义、freeze 信任来源 | 无第二/第三标注者；600 calls 成本与标注工时未估；judge 只能 advisory | 保持 advisory_only；先跑 J1 Stage 1 gold 与 T0/T1 冻结；采购标注者后再跑 Stage 2-3 |
| verification floor/成本 | 设计 §8.1 字段表与 §8.4 cap；checker 只做 budget design_match bool + usage known/unknown；无 floor 实体表 | §8.1 `verification_units` 只有 runs/hours/USD/count（缺 tokens）；required_minimum/provided 只在散文 | 单位、cache 分账、price provenance、provided 语义、human_minutes vs human_review_hours 未冻结 | 无单元成本实测；BudgetAuthority 只 Tokens/WallMs，USD 为 Unaccounted | owner 签 R1-11/R1-15；先跑 VF1 Stage 1-3；再装 floor 表 |
| S2 pilot 数据 | 六张 pilot 卡；A1 Phase 1、B1 B0、C1 仿真、CT1 Stage 1 原则上可离线 | A1 写 n=5/10/29/59 来自 20-40 条仓内任务，同文档又说无 59 条；J1 用休眠 gate κ；C1D1 把 point_or_upper 反事实格写成通过条件 | 所有成功标准、阈值、n、停止常数；六卡无实测产物 | B1 需真实 model/host/预算；J1 需标注者；VF1 需人工 reviewer 与 6 次 sealed run；D1 需 59 条 anchor | 先交付四个离线 stage；其余按预算/人力标 blocked，不把 B0/仿真写成 C2 输入 |
| 平台/M2x | M2x 是候选协议，无代码；checker 无 M2x 集成；macOS 的 sealed 只能 convention | design §5.6：VI2a 需 M2x verified VQ-G5/G6；M2a 在 macOS 不提供 C2 | `local_variant=true` 的本地 C2 变体仍是设计候选 | 无 M2x owner/security reviewer/预算；无 Linux verified sandbox 与 VerifiedCellManifest | owner 决定 Linux M2x 或锁本地 C1/mechanism_only |
| C3/C4 | checker 对 C4 发 `E_C4_NOT_OPEN`；d1/d2 与 impact_radius floor 可执行；C3 attribution 未建模 | C4 closed 逐字；design §7.4 G_min≥3，P0 建议 4 | C3 三轴与三档 certificate 仍是 P0 提案；12 个月 TTL、7 年保留未签 | 无独立复现者、外部锚、独立 auditor、第二 principal；C4 四端点无测量 | 保持 C3/C4 NOT_RUN；owner 裁 G_min；外部 C3 默认不可达写成规则 |
| 文档治理 | 关键文档相对链接有效；Type/Status 头块齐全；无 superseded；check-docs 104 篇 0 告警 | design 头块/§11.1/链接已核对；`--res1-plan`/`--res1-check`/`--res1-anchor-manifest` 已进 §0；design 升 Version 0.2/Updated 2026-11-14 | P0/S2 仍有 stale 实现状态句 | 工作树未提交 | 同批改 P0 §2.4/§4、S2 §3/§4 与 note 措辞；按显式路径提交并复跑 |

## 3. 仍然存在的 top conflicts

- **anchor 回归规则自相反。** 设计 §3.3（line 251）把「点估计或上界越过非劣 margin」映射为 REJECT；§5.2（line 566）对同一 0/5+10pp 情形只判 C2 不成立、最高 C1/direction-only。S2 T-01–T-04 与 checker 也受此影响。owner 必须先选 A/B/C 与 point_only vs point_or_upper。
- **profile 两套值域。** §10.2（line 867）要求 `profile=res1-draft`；§11.3 与 checker 用 `lite/full/external`。同一报告无法同时合规。
- **budget 四套写法。** §8.1 字符串枚举、§3.3 bool、§3.7 matched、checker bool+known/unknown；没有单一 canonical。
- **verification_units 字段漂移。** §8.1 只有 runs/hours/USD/count（缺 tokens），cached 未拆读写，price_version 无 basis/id/date；required_minimum/provided 只在散文。
- **G_min 冲突。** design §7.4 建议 ≥3，P0 建议 4；同一 C4 端点两个 provisional。
- **S2 把 S1 的待签提案写成已定。** S2 §0.1 称 S1 已把字段家定下来，但 S1 明说所有 canonical 字段只是 `D`，且 defeater 在设计稿无家。
- **跨文档实现状态句过时。** P0 仍写「golden vector 仍未做」，实际已有 17/11/15+24+74；S2 仍写 anchor 回归/verification_budget「都还没有进 checker」，实际 anchor opt-in 已实现。
- **§3.7 示例与 checker 冲突且缺 jvr。** 示例嵌套 `evidence_grade`，checker 用顶层 `declared_grade`；示例有 `jvr`，S1/checker 都没有。
- **pilot 内部不一致。** A1 说 n=5/10/29/59 来自 20-40 条仓内任务，又说没有 59 条 anchor-eligible；J1 用休眠 gate κ；CT1 成功标准与缺 probe 的 type 不一致；C1D1 把 point_or_upper 反事实格写成通过条件。
- **d1 缺 Grant 的 cap 语义。** 设计 §3.3 规定无 Grant → REJECT；checker 只发 `E_D1_NO_APPROVAL_GRANT` error，不追加 REJECT cap。
- **manifest↔claim digest 契约（已修）。** `res1-anchor-manifest` 现在把 `other_splits[].task_set_digest` 原样回显为 `disjointness[].checked_digest`；`task_set_digest` 是纯任务集身份，`selection_digest` 绑定 frame/n；端到端测试覆盖 manifest→claim→check。

## 4. 下一步（按依赖顺序）

一，**离线修文档新鲜度**：design §0 补 `--res1-plan`/`--res1-check`/`--res1-anchor-manifest`，Updated 改期、Version 升 0.2；P0 §2.4/§4 与 S2 §3/§4 改状态句；不动任何规则值。

二，**Owner 第一轮签署**：S1 §1.2 十项 canonical；S2 T-01–T-04 的 rule、δ、5/10、单/双侧、direction；R1-10 的 G_min；R1-15 的单位与 provided 语义；同批裁决 R1-1 的 RES-0 successor/profile 关系。

三，**离线统一 anchor 回归**：按选定 rule 同批改 design §3.3/§3.4/§5.2/§10.5、S2 T-01–T-04、S1 `anchor.non_inferiority.rule` 与 checker golden；point_only 与 point_or_upper 各加 vector，断言 0/5+10pp 与 rule 一致。

四，**离线落 schema**：写 `res1-claim-1` JSON Schema，重写 §3.7 为可过 schema+checker 的 fixture（顶层 `declared_grade`/`evidence_level`，`jvr` 明确 diagnostic_only 或 not_in_v0.1），加 schema→checker fixture 测试。

五，**验证 manifest↔claim 契约**：已实现 `other_splits[].task_set_digest` 回显、纯任务集 `task_set_digest` 与 `selection_digest`；保留端到端测试，覆盖正确填充无 stale、target 变化出现 `W_ANCHOR_DISJOINT_STALE`。

六，**离线跑四个 pilot stage**：A1 Phase 1（仓内 5/10 manifest）、B1 Stage B0（确定性 plumbing）、C1D1 C1 仿真、CT1 Stage 1 反恒真门；产物一律标 provisional，不写默认值，不写成 C2 输入。

七，**需预算/外部资源**：B1 真实 model/host、J1 第二/第三标注者与 600 calls、VF1 人工 reviewer 与 6 次 sealed run、有许可的外部 anchor 源、独立 auditor/第二 principal、Linux M2x verified backend；未获资源前显式接受 B0-only 与本地 C1。

八，**离线+owner 收口**：d1 缺 grant 改 REJECT cap 并断言 `effective_grade`；补 caveat；从 clean checkout 复跑 `cargo test` 与 `check-docs`，按显式路径提交并更新测试计数/schema 版本。

## 5. 当前实际实现面

| 工具/资产 | 已实现 | 能证明什么 | 不能证明什么 |
|---|---|---|---|
| `--res1-plan` | 零事件上界、margin 反推 n、exact McNemar、TOST/非劣、Holm、ceiling | 规划算术可复算 | 实测、power、claim、owner 签署 |
| `--res1-check` | 机械子集：profile/grade cap、budget、verifier、split、d1/d2、日期、re-grade、defeater 结构、anchor opt-in | envelope 机械自洽 | 证据真实、C2/C3/C4、完整 §3.3 矩阵 |
| `--res1-anchor-manifest` | 确定性嵌套 anchor manifest、纯任务集 task_set_digest、selection_digest、freeze_receipt、task-ID disjoint | manifest 可复算、交集可查、manifest→claim→check 端到端通过 | 冻结真实、随机选样、跨 frame 证据 |
| `tests/res1_golden.rs` | 17 negative/11 boundary/15 positive、24 profile、74 re-grade | pre-S1 mechanical baseline 回归 | S1 canonical schema 验收 |
| `tests/res1_anchor_manifest.rs` | 44 测试 | manifest 选样/digest/disjoint/端到端回归 | S2-P-A1 的 12 个 manifest 实测、240 条漂移断言 |

## 6. 外部阻塞

- macOS 没有 Linux mount namespace / verified backend，M2x 未实现；本地 sealed 只能 convention，不能支撑 C2/C3。
- BudgetAuthority 只支持 Tokens/WallMs；USD、human_minutes、verification_budget 无运行时执行器。
- 参考项目未做法务审查，不能复制代码或引入依赖；RSIGym 是 CC BY-NC 4.0。
- anchor 外部任务源、contamination known-negative、judge 标注者、独立 auditor、Linux host 与预算都需要 owner 采购/授权。
- 单用户无法产出 human-human κ、第三方审计或独立复现；对外 C3/C4 很可能默认不可达。

## 7. 覆盖与限制

- 四条线共 40 条 findings：37 confirmed、3 partial、0 refuted；本文只使用 confirmed/partial。
- 未通读 `res1_check.rs`/`res1_plan.rs`/`res1_anchor_manifest.rs` 全文；未在本文写作时重跑 `cargo test` 或 CLI；测试计数来自既有 workflow 输出与静态读取。
- 未读全 RES-0、M2/M3、两份 decision-evidence、open-decisions、reference deep dive、benchmark portfolio 原文；这些事实取自四条线已核验的引文。
- 本文是 readiness 快照；A1 独立审查已完成，S2 anchor 行与 manifest↔claim 冲突已按 44 项测试更新。

## 相关

- [RES-1 设计草案](../plans/2026-11-13-res1-design.md)
- [RES-1 claim schema 决策包](2026-11-14-res1-claim-schema-decision.md)
- [RES-1 S2 阈值决策包](2026-11-14-res1-s2-thresholds.md)
- [RES-1 S2 pilot 设计](2026-11-14-res1-s2-pilot-design.md)
- [RES-1 P0 协议](2026-11-13-res1-p0-protocol.md)
- [ORSI 参考项目深挖](2026-11-14-reference-projects-deep-dive.md)
- [res1-check 检查器笔记](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)