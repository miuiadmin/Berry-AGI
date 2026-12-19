# RES-1 owner 决策提案包（decision dossier）

Type: plan
Status: draft
Updated: 2026-12-19

一句话说明：本文把 RES-1 的 41 项待 owner 裁定决策（17 项标准级 R1 决策 + 24 项代码级决策，后者含审计 §10.2 的四个代码 gap）整理成可逐项签署/退回/改选的提案包，增量是每项的实施影响、digest pin 风险、依赖与保守推荐；它是决策准备件，不是签署结果。

## 0. 状态、边界与签署方式

**本文不是签署、不是现行规则；所有推荐待 owner 逐项裁定；签署前 checker 只跑已落地机械子集。** `--res1-check` 的 `valid=true`/C2 只表示机械规则未报 error 且未被更强 cap 降级，不是生产 C2 证据、批准或 owner 签署（[机械加固后实施审计](../research/2026-11-16-res1-mechanical-hardening-verification.md) §17.3 同口径）。本文没有任何一项已获批准；「保守推荐」是实施侧建议，不构成现行规则，也不代替 owner 选择。

**与设计表的关系（反双写）。** 标准级 R1-1..R1-17 的决策定义、设计建议与备选/风险已在 [RES-1 设计草案](2026-11-13-res1-design.md) §11.1 决策表（:896-914），本文不复述整表，只链接并补设计表没有的实施侧增量：接受面/cap/digest/报告变化、是否破坏 digest pin、依赖与实施前置条件、保守推荐与理由。代码级决策（§3）是设计 §11.1 表里没有的条目，来源是审计 §10.2/§10.4/§12.3/§13.5/§15.1/§17.4 与第二轮遗漏审计。RES-0 的五个决策（[RES-0 v0.1 决策候选](2026-11-12-res0-v0.1-decisions.md)）仍未签，本文不重复签署，只标依赖。

**清单与计数。** 决策共 41 项：§2 表 17 项（R1-1..R1-17），§3 详表 24 项（CG-1..CG-4、DATE-1/DATE-2、GRANT-1、ROOT-1、SUPERSEDES、N2、C3-SEALED、VBUDGET、CONTAM、J09、GMIN、EXTANCHOR、REVOKED、BUNDLE、DUPDISJOINT、ZEROORDER、WHITESPACE、CANONVER、GATEMAIN、SCANNER-BOUNDARY）。四个代码 gap（CG-1..CG-4）在决策清单与 gap 清单中各出现一次，按同一决策计，不重复计数。

**签署方式。** 每项给三个签署位：签署（按保守推荐或该项写明的选项）、退回（维持现状并说明理由）、改选（写明所选备选与实施批次归属）。没有「Agent 代签」，没有「默认同意」；改选必须写出具体选项，不得只写「同意讨论」。签署触发的治理动作（翻态、链接改指、deliberate bump 批次）见 §5。

**提案时点批次边界（2026-12-19）。** 本轮硬约束：不改 schema 文件；caveats 保持 10 条；CLI 报告 13 键 shape 不变；四个 digest 硬 pin 逐字节不变；变异探针只写 `/tmp`；不 git commit/push。因此 J-09、schema `uniqueItems`/`pattern`/条件必填等需同批改 schema 的项本轮硬阻塞（只提案）；一切 cap 维度/severity/语义/阈值选择只提案不实施。本文自身也不改任何代码或 schema。

**基线与单点。** 提案基线为 HEAD `dd080e7` 工作树；2026-12-19 机械收尾批次在其上只追加纯机械项（深度对齐回归测试与事实刷新，见审计 §18），不改任何待签政策面。测试计数、文档计数与四个硬 pin 的完整值不在本文手抄：计数单点见审计 §18（提案时点基线 §17.2），pin 断言单点见 [tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs) 的 `legacy_pins_unchanged`（:5296，claim()/v0+system/身份三组）与 [tests/res1_schema.rs](../../packages/orsi-eval-demo/tests/res1_schema.rs) 的 `c2_anchor_fixture_matches_active_root_and_checker`（:1914，C2 fixture pin 捆绑，digest 断言 :2072）。本文只用 8 字符前缀标识 pin。文中行号为 2026-12-19 工作树时点，漂移后以符号名/节号定位。

## 1. digest pin 硬约束与三个实测陷阱

**四个硬 pin 与形状约束。** `claim()` 基座 `0cf90557…`；C2 fixture `92a1891b…`（捆绑断言：exit 0、valid=true、effective_grade=C2、findings=[]、caveats=10、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`）；v0 与 system fixture 共用 `a1e0a3fc…`；四身份字段 `53327f12…`。另有 CLI 报告 13 键 shape 与 caveats 恒 10 条。完整值与断言以 §0 所指单点为准。

**breaksDigestPin 判定口径。** true = 按设计自然实施会破至少一个硬 pin（digest 字节，或 C2 pin 捆绑的 grade/caps/findings 断言）或 13 键 shape。本文标 true 的共 6 项：R1-13、R1-15、R1-17、ROOT-1、VBUDGET、CANONVER（后三项是前三项的子决策，陷阱同源）。其余决策在自然实现下 pin 安全：cap/findings 只作用于违规 claim，C2 fixture 不触发（gate 无 `exposure_status`/`disjoint_from`、anchor=sealed_read、无自引用、无 train/confirmation/sealed/第二 transfer、budget 仅两键、无 contamination/supersedes/standard/status 键）。

**陷阱 1：根闭合与 canonical 根切换（R1-13/R1-17/ROOT-1）。** [system fixture](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_system_v0.json) 含 6 个只在 schema `$defs/canonical_claim`（37 properties）声明、不在 active 根 properties 的根键：`loop_id`、`intervention_id`、`loop_context_digest`、`feedback_from_claim_ids`、`iteration_outcome`、`condition_binding`。active 根按 `unevaluatedProperties:false` 闭合会拒绝这六键 → system fixture exit 1 → `a1e0a3fc…` 的 system 侧不可达、`legacy_pins_unchanged` 失败。v0 fixture 根键全在 active properties，闭合后存活。canonical 根切换则改变 normalize 投影（canonical 字段进 digest）→ 四个硬 pin 全破。闭合是 parse 拒绝不是投影变更：合法 claim 的 digest 字节不变，但接受面收窄，旧 ledger 含未知根键的输入不可复现。闭合必须豁免 schema `patternProperties` 的 `^x-orsi-[a-z0-9-]+$`。

**陷阱 2：verification_budget 缺失惩罚（R1-15/VBUDGET）。** [C2 fixture](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json) 的 budget 只有 `design_match`/`usage_match` 两键、无 `verification_budget`。若按设计强制「缺失 → insufficient → UNSCORED/不得 C2+」，effective_grade/caps pin 被破（digest 字节若不投影则不变，但 C2 pin 捆绑 grade 与 caps 断言）。opt-in（present 才查）可保 pin。

**陷阱 3：canonicalization_version 落点（CANONVER/R1-13）。** 进 hash 输入（domain separation）→ 全部 digest 变、四 pin 破；作报告新增字段 → 破 13 键 shape；常量/文档披露最轻，不动 shape/digest。

**次级陷阱：DATE-2 严格不等号。** C2 fixture 的 `freeze_receipt.recorded_at == frozen_at == 2026-10-01`（split 级，实测）：非严格 `≥` 保 pin，严格 `>` 破 C2 grade pin。

**deliberate bump 批次通则。** 凡标 true 的项，实施必须作为独立 MINOR/MAJOR 批次：先迁移 fixture 或显式豁免（如 system 六键），附旧 ledger 不可复现披露与 canonicalization_version 配套（R1-13），绝不混入机械批。

## 2. 标准级决策 R1-1..R1-17（链接表）

决策定义、设计建议与备选/风险见 [设计 §11.1](2026-11-13-res1-design.md)（表 :896-914，全部未签）；外部证据见 [决策证据报告](../research/2026-11-13-res1-decision-evidence.md) 与 [剩余决策证据报告](../research/2026-11-13-res1-open-decisions-evidence.md)。本表只列实施侧增量；子决策详表见 §3 对应小节。签署位：签=按保守推荐签署，退=退回，改=改选（须注明选项与批次）。

| 编号 | 主题 | 实施影响要点（接受面/cap/digest/报告） | pin 风险 | 依赖/实施前置条件 | 保守推荐 | 签署 |
|---|---|---|---|---|---|---|
| R1-1 | RES-1 与 RES-0 关系 | 仅治理/文档面：RES-0 翻 superseded 并触发现行 draft 链接改指（§5 连带清单）；不改 checker 接受面/cap/digest/报告 | 安全 | RES-0 五决策未签（只标依赖）；R1-16 draft 期管辖 | 按设计签 successor，避免双标准漂移；翻态同批执行 §5 链接改指清单；签署前维持 RES-0 唯一现行 draft | □签 □退 □改 |
| R1-2 | Claim 十元组与必填字段 | 固定 envelope 契约基线；canonical 37 props 已起草在 `$defs/canonical_claim`、未被 active 根引用；签十元组不动 active 接受面与 digest；强制 canonical 必填属 R1-17 | 安全 | R1-17 根切换；R1-13 版本规则 | 采用 §3.1/§3.2 现稿；envelope 扩展走 `x-orsi-*` 与 MINOR 规则；不在签署前把 canonical 必填强加到 active 根 | □签 □退 □改 |
| R1-3 | Grade 上限矩阵与 anchor 条数 | cap 矩阵是唯一维度表（§3.3 全序 REJECT≻UNSCORED≻C0≻C1≻C2≻C3≻C4）；签 5/10/29/59 阈值与 T-03 读法改变边界 claim 的 grade；N1 规避（删顶层 anchor 把已测 REJECT 洗成 C1/valid）改判属本项 | 安全（C2 fixture 用 claim 自带 min_anchor_n=29，opt-in） | RES-0 决策 2（5/10 分档）；T-03；R1-6；[S2 阈值决策包](../research/2026-11-14-res1-s2-thresholds.md) 与 [anchor 仿真 M3-M5](../research/2026-11-15-res1-anchor-sim-m3-m5.md) | 按现稿签矩阵；T-03 维持暂定 C1/insufficient 直到有 power 证据；N1 在 UNSCORED/typed error/NOT_RUN receipt 三案中显式选择，不擅自改判 | □签 □退 □改 |
| R1-4 | D 路径进 v0.1 | diagnostic family 机械检查已部分落地（D 不收 C cap、budget design_match=false 记 UNSCORED、D1+ 缺 anchor split 有 cap）；签署正式化 D0-D2 定义与评审人；不动 C 链 pin | 安全 | RES-0 决策 4；R1-5/R1-7 仪器与独立性 | 按设计进入 v0.1，保留 §3.5 反后门约束（D 不写 C0、side_observation 不追溯升级） | □签 □退 □改 |
| R1-5 | C3 独立性定义 | VI3 映射与 C3 gate；对外 C3 需第三方或外部评审（§9.4）；单用户本地只能 mechanism_demo/direction_only；不改 digest | 安全 | R1-12 治理审计；M2x verified receipt；R1-14 External 层 | 采用 §5.6 VI3（内部不同 owner+评审，对外第三方），单用户限制写进证书措辞 | □签 □退 □改 |
| R1-6 | 统计默认值 | 签署后才能建模主效应精度 cap（GATEMAIN，§3.3）与 TOST 默认 alpha；`--res1-plan` 的 audit/nmb/mcnemar_table 是只读 planning，不是签署；不动现有 pin | 安全 | R1-3；S2/S3 pilot 与 P0 实验卡；决策证据报告 R1-6 节 | 维持按实验预注册；默认值只在有 power 证明后签署，不写死统一数值；MDE 只作设计灵敏度，禁 observed power | □签 □退 □改 |
| R1-7 | Verifier 阈值与 judge authority | judge 机械代理已落地待签（advisory_only!=true → E_JUDGE_AUTHORITY + judge.authority REJECT；same_source=true → judge.same_source C1）；J-09 需同批改 schema，本轮硬阻塞（§3.6）；jvr 不进 digest | 安全 | M2 ADR（gate_component/human_adjudicated）；J1 校准 pilot；schema 修改批次许可 | 签 advisory-only + JVR diagnostic_only；J-09 留到允许同批改 schema 的独立批次；签署前保持 jvr_is_still_not_read 现状钉 | □签 □退 □改 |
| R1-8 | 污染与 sealed | 统辖 N2/C3-SEALED/CONTAM 三个代码级子决策（§3.2）；§6.7 cap：confirmed REJECT、suspected/unknown C1 direction-only、proxy C1；按缺省中立/opt-in 实现则 pin 安全 | 安全 | M2x receipt；S2 probe 构造；R1-15；三个子决策各自签署 | 签 §6 现稿；N2 显式裁决「正文生效」（按第二轮现成规格）；sealed 先定 `--res1-check` 是否承担 C3 gate | □签 □退 □改 |
| R1-9 | TaskFamilyGraph 与 cross-agent | transfer_edges 内容建模（现仅对象数组形状门，内容不读不进 digest）；C3 transfer gate（正增益+预注册 n/MDE/CI+族 disjoint+shared_change+pins verified）；逐边报告、负迁移必须报 | 安全 | R1-6 阈值；S4 迁移阶段；R1-3 C3 行 | 采用 §7.1/§7.2 定义；transfer_edges 语义建模与阈值签署同批，不单独提前 | □签 □退 □改 |
| R1-10 | 递归度边界与 C4（含 G_min） | C4 仍 E_C4_NOT_OPEN，g_min/generations minimum 不读（§15.1 刻意放宽），签署前无接受面变化；活缺口是 d1 external_anchor 自报布尔（EXTANCHOR，§3.5）；d1 无 one-shot Grant 已 REJECT（机械代理待签） | 安全 | R1-7 VI 等级；M3 ApprovalGrant；R3 独立轨道；C4 开放需 S6 与外部证据 | 保持 C4 closed、G_min 不写死（GMIN，§3.6）；优先裁决 external_anchor receipt 要求，堵自报 fail-open | □签 □退 □改 |
| R1-11 | BudgetContract 与非劣 margin | canonical budget 在 schema 标 pending_owner_signature；active 根今天只接受 design_match:boolean 与 usage_match∈{known,unknown}（known 只映射 checked_unclassified）；E_BUDGET_MATCH_DISAGREES 重算口径待签；强制 canonical 形状属 R1-17（会破 C2 fixture） | 安全（签字段本身不动 active 接受面） | R1-6；R1-17 根切换；R1-15 verification_budget | 采用 §8.1 字段与匹配规则；1.2× 只作待签参考不是现行阈值；canonical 强制与根切换同批 deliberate bump | □签 □退 □改 |
| R1-12 | 治理与审计 | 治理流程与 certificate/ledger/bundle 对象（M2 未实现，pending_m2）；`--audit-report` 只查字段自洽，不是外部审计；不改 checker digest | 安全 | R1-5；R1-14 External 层；M2 对象实现 | 采用 §9.4；证书措辞强制 self_attested/externally_attested 区分，不把本地 ledger 当防篡改证明 | □签 □退 □改 |
| R1-13 | Schema 版本与兼容 | 版本命名规则本身不动机械面；但根未知键闭合（陷阱 1）、canonicalization_version 进 hash（陷阱 3）、`x-orsi-*` 是否投影进 digest 会动；闭合必须豁免 schema patternProperties | **破（陷阱 1/3）** | R1-17；ROOT-1/CANONVER/SUPERSEDES 子决策（§3.4）；M2 ORSI-CANON-1（报告侧） | 签版本规则（MAJOR 走取代链、MINOR 加字段、PATCH 澄清）；根闭合、canon 版本落点、`x-orsi-*` 投影各自独立 deliberate bump，附 fixture 迁移与旧 ledger 不可复现披露，不混入机械批 | □签 □退 □改 |
| R1-14 | 采用层级 Lite/Full/External | profile cap 已机械实现（profile:C3 等）；签署固定三层字段集合与禁止项；缺标注按 Full 缺失字段处理（insufficient），不能默认 Lite | 安全（C2 fixture profile=full） | R1-3；R1-5/R1-12（External 第三方） | 采用 §11.3 现稿，保留「缺标注按 Full」的 fail-closed 口径 | □签 □退 □改 |
| R1-15 | verification_budget 单位/默认值/半径映射 | 十列 Quantity{value,unit,status}+required_minimum+status 已入 schema（pending_s2），未进 cap_findings；强制「缺失→insufficient→不得 C2+」破 C2 grade/caps pin（陷阱 2）；opt-in 保 pin；VerificationBudgetExceeded 是评测前检查 | **破（陷阱 2）** | R1-6；S2/S3；M2；R1-8 probe/anchor 覆盖列；VBUDGET 子决策（§3.3） | 先签字段与单位集合 {count,runs,hours,tokens,USD_micros}；缺失惩罚二选一：opt-in 渐进（保 pin）或同批迁移 C2 fixture 并 deliberate bump grade pin；半径映射数值必须有 S2 证据再签 | □签 □退 □改 |
| R1-16 | draft 期管辖与 re-grade | standard/status 目前刻意只做 JSON 类型门（§15.1：空串与非 enum 串合法，pending_owner_signature）；签署后收紧 enum 拒绝当前合法的非 enum 串；re_grade/re_assessment 结构已闭合未知键，语义重算只能维持或降低 | 安全（fixture 无 standard/status 键） | R1-1；R1-13；REVOKED 生命周期子决策（§3.7） | 采用 §10.6（签署前 RES-0 管辖；res1-draft 只作 standard 值、status=proposed）；enum 收紧与生命周期语义同批签，不单独提前 | □签 □退 □改 |
| R1-17 | schema 收口与 canonical 字段 | 根切换改变 normalize 投影（canonical 字段进 digest）→ 四硬 pin 全破；C2+ 强制 budget.design/actual_usage 使现 C2 fixture（budget 仅两键）不合格；active 根闭合拒 system 六键（陷阱 1）；schema 落文件不等于签署 | **破（陷阱 1）** | R1-13；R1-2/R1-11 canonical 字段签署；ROOT-1（§3.4）；fixture 迁移计划 | 维持双根现状（active 固定接受面、canonical 不被引用）；根切换与闭合必须独立 deliberate bump，先迁移 system fixture 或显式豁免其六键，绝不混入机械批 | □签 □退 □改 |

## 3. 代码级决策详表（设计 §11.1 表之外的条目）

来源：[机械加固后实施审计](../research/2026-11-16-res1-mechanical-hardening-verification.md)（§10.2/§10.4/§12.3/§13.5/§15.1/§17.4）、[第二轮遗漏审计](../research/2026-11-16-res1-omission-audit-second-pass.md)、[judge authority 实现研究](../research/2026-11-15-res1-judge-authority-implementation.md)。checker 指 [res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs)。每项签署位同 §2 口径；「实施前置条件」未满足前不得动代码。

### 3.1 §10.2 四个代码 gap（CG-1..CG-4）

四项共性：禁例事实多由设计明文（§3.2/§4.6/§6.5），但 cap 维度名/severity/角色范围/例外对/拒绝形态全部归 owner（审计 §10.4 明列），§3.3 上限矩阵没有新对的行；每项都存在 warning-only 披露的纯机械子修法（只增 findings，保 caps/grade/digest/13 键 shape/caveats/pin）。本轮一律不实施 cap 政策。

#### CG-1 非 anchor split 的 exposure_status 不参与判定（high）

- 问题与现状：`exposure_status` 只在 anchor 循环内检查；gate-1 声明 `feedback_exposed` 仍 exit 0/valid/C2/findings=[]（digest `6114e23f…`），`not_exposed` 与 `gate_read` 同样被接受；feedback 污染的 gate/transfer 仍可支撑 C2/C3。
- 设计已定（designDetermined）：§4.6「gate 复用即 exposure……重复使用要报 gate_read_count 并降低 claim 上限」；§6.5「feedback_exposed 不能再算 held-out」；§6.7「gate_read：复用计数进入 claim 上限；不得把 gate 结果当 confirmation」；§6.1 exposure 四值 enum。anchor 侧 sealed_read 要求已实现（checker :3286-3308）。
- 待 owner（needsOwnerChoice）：cap 维度名（候选 `splits.exposure.{role}`）与 severity（审计最低修法建议 C1，但明写「cap 维度归 owner 确认」）；角色范围（gate/transfer/train/confirmation/sealed 哪些参与）；角色矛盾 exposure 值表（如 sealed split 带 gate_read、train 带 sealed_read）及处理；确认 gate_read 对 gate 属正常。
- 机械子修法（mechanicalSubfix）：存在。按 split 遍历（不限 anchor）对 feedback_exposed 与角色矛盾值仅记 warning、不 cap——只增 findings；C2 fixture gate 无 exposure_status、anchor=sealed_read，findings=[] 与四 pin 保持。注意审计最低修法本身含 C1 cap，warning-only 是更弱的不发明 cap 政策的子集。
- 选项（options）：(a) warning-only 披露先行，cap 待 owner；(b) owner 确认维度后实施审计最低修法（feedback_exposed 任意 split → warning+C1）；(c) 完整角色感知 exposure 矩阵（含矛盾表）随 R1-8 签署。
- 实施影响：加判定会改违规 claim 的 caps/findings/effective_grade（降 C1）；digest 不变（exposure_status 非默认值本就投影进 normalize，cap 不进 digest）；warning-only 不动 caps/grade/digest/shape/caveats。
- pin 风险：安全（C2 fixture 不触发）。
- 依赖/实施前置条件：R1-8；owner 确认维度名/severity/角色范围/矛盾表；CG-4 矩阵（confirmation 复用）衔接。
- 推荐（recommendation）：本轮若做只取 (a)；(b)/(c) 必须先经 owner 签署，不擅自固化 C1。理由：方向是设计明文，但维度与 severity 是 §10.4 明列的 owner 项。
- 签署：□签（推荐 a） □退 □改（注明选项）；实施前置条件：cap 方案须 owner 签维度/severity/角色范围后方可实施。

#### CG-2 非 anchor split 的 disjoint_from 不参与判定（high）

- 问题与现状：`disjoint_from` 只在 anchor 循环求值（非 anchor 被 `is_anchor_split` 跳过）；gate-1 声明与 anchor-1 overlap=5 仍 C2/findings=[]（`117fe671…`）；ghost 目标与 stale checked_digest 静默；transfer 侧 C3 场景同样不影响 grade（X04-X06 均 C3）。同一重叠事实按声明方向不对称处理。
- 设计已定（designDetermined）：§3.2 Role 组合「同一 task_set_digest 不得同时承担 gate 与 anchor/transfer」；§3.2 splits 拒绝条件「gate 当 held-out 复用」；§6.5 confirmation 与 train/gate/sealed 任务级 disjoint。对已覆盖禁例对（gate↔anchor），重叠事实本身是设计禁止的，anchor 侧 cap 维度（anchor.overlap.gate C1 等）已存在。
- 待 owner（needsOwnerChoice）：非 anchor 侧声明是否触发 cap 及复用哪个维度名；severity；角色范围（哪些对参与双向求值）；ghost/stale 在非 anchor 侧是否镜像 anchor 侧 C1；同一事实两侧声明的去重政策（避免双 cap）；与 CG-4 矩阵分区/例外对的衔接。
- 机械子修法（mechanicalSubfix）：存在。按 split_id 索引全部声明，对非 anchor 侧 count>0/ghost/stale 仅 warning、不 cap——只增 findings；C2 fixture 的 anchor-1→gate-1 声明 count=0（零重叠跳过）、gate-1 无 disjoint_from，pin 与 findings=[] 保持。双向 cap 复用现有维度虽最接近设计明文，但 §10.4 把维度与角色范围归 owner，仍须确认。
- 选项（options）：(a) warning-only 披露；(b) owner 确认后双向求值、对已覆盖禁例对复用现有 anchor.overlap.* 维度并去重；(c) 完整矩阵随 CG-4 签署后统一实施。
- 实施影响：双向求值对禁例对复用现有维度降 grade；digest 不变；warning-only 只增 findings。
- pin 风险：安全（C2 fixture 零重叠跳过）。
- 依赖/实施前置条件：CG-4 矩阵分区；ZEROORDER（零重叠目标解析顺序）；DUPDISJOINT（重复条目）；owner 确认维度/去重。
- 推荐（recommendation）：本轮只取 (a)；(b) 需 owner 确认维度复用/去重/ghost-stale 镜像后实施，不新增未签维度。理由：禁例是明文，但双向 cap 的维度归属与去重是 owner 项。
- 签署：□签（推荐 a） □退 □改（注明选项）；实施前置条件：cap 方案须 owner 签维度复用与去重政策。

#### CG-3 anchor 自引用 disjoint_from 被嵌套 anchor 豁免跳过（medium）

- 问题与现状：checker :3348-3350 对任何 anchor 目标直接 continue，自引用被吞；anchor-1 声明与自身 overlap=5 仍 C2/anchor.status=ok（`bd390301…`）；stale 自 digest 同样静默（S05 `25ccc6c2…`）。
- 设计已定（designDetermined）：嵌套豁免只适用于不同 anchor 间共享（checker 约定，设计 §3.2 anchor 可落在 sealed/confirmation）；自重叠不可能是嵌套共享（审计明文）。设计 §3.2 明文拒绝父 claim 自指（typed error 先例 E_LINEAGE_PARENT），但对 disjoint 自引用的拒绝形态未明文。
- 待 owner（needsOwnerChoice）：拒绝形态——typed error（valid=false/exit 1，类比父自指）vs warning+C1 cap（类比其余 disjointness finding）；cap 维度名（候选 anchor.overlap.self）；stale 自 digest 是否同批拒绝。检测位置（嵌套豁免之前）审计已指明，形态仍归 owner。
- 机械子修法（mechanicalSubfix）：存在（弱）。在嵌套豁免前按 entry.split_id==split.split_id 检测并仅 warning、不 cap 不 error——只增 findings，pin 安全（fixture 无自引用）。审计建议的两种形态都含 owner 选择，warning-only 是最弱披露。
- 选项（options）：(a) typed error E_ANCHOR_DISJOINT_SELF（畸形声明，类比 E_LINEAGE_PARENT）；(b) warning + anchor.overlap.self C1（fail-closed 降 grade，与 overlap 口径一致）；(c) warning-only 披露。
- 实施影响：typed error 使 valid=false/exit 1；warning+C1 只降 grade；两者都不改 digest（disjoint_from 已投影）。
- pin 风险：安全（C2 fixture 无自引用）。
- 依赖/实施前置条件：owner 选择拒绝形态；与 CG-2 双向求值同批考虑；父自指先例类比。
- 推荐（recommendation）：保守推荐 (b)（与其余 disjointness 的 warning+cap fail-closed 口径一致，保 valid=true 只降 grade）；owner 若按父自指先例视为畸形声明则选 (a)。本轮不擅自固化形态，最多 (c)。
- 签署：□签（推荐 b） □退 □改（注明选项）；实施前置条件：owner 签拒绝形态与维度名。

#### CG-4 跨 role task_set_digest 复用矩阵不完整（high）

- 问题与现状：代码只覆盖 gate↔anchor(C1)、transfer↔gate/anchor(C2)、anchor↔train/confirmation/sealed(C1)（checker :4204-4261）；gate/transfer 与 train/confirmation/sealed 同 digest 不 cap（`f6905ce6…`，C3 场景均 C3）；审计 §13.5 延伸：confirmation↔train/sealed（`75a77698…`/`019c8ff5…`）与两个 transfer 共用 digest（`572e9a1f…`）也不 cap。
- 设计已定（designDetermined）：§3.2「gate 当 held-out 复用」禁例 +「同一 task_set_digest 不得同时承担 gate 与 anchor/transfer」；§6.5「confirmation/calibration/audit 任务必须与 train/gate/sealed 任务级 disjoint；复用 confirmation 做 calibration 会使两者都失效」；§4.6 gate 复用即 exposure。confirmation-disjoint 与 gate-held-out 禁例是设计明文。
- 待 owner（needsOwnerChoice）：必 disjoint 分区全表（gate↔train？gate↔confirmation/sealed？transfer↔train/confirmation/sealed？transfer↔transfer？confirmation↔sealed？）；每对新 cap 维度名与 severity（C1 还是 C2——§3.3 上限矩阵没有这些新对的行，须 owner 增行）；例外对（嵌套 anchor 共享、anchor 执行角色落在 sealed/confirmation、calibration/audit 不在五 role enum）；与 CG-1/CG-2 衔接。
- 机械子修法（mechanicalSubfix）：存在。对当前矩阵外的同 digest 对（含 confirmation↔train/sealed、transfer↔transfer）仅 warning 披露清单、不 cap——只增 findings；C2 fixture 无 train/confirmation/sealed/第二 transfer 且 gate≠anchor digest，pin 与 findings=[] 保持。对设计明文的 confirmation-disjoint 对直接加 C1/C2 仍属发明 severity（矩阵无行），不算纯机械。
- 选项（options）：(a) warning-only 披露矩阵外同 digest 对；(b) owner 增行签维度/severity 后扩展矩阵（优先 §6.5 明文的 confirmation↔train/gate/sealed 与 gate-held-out 对）；(c) 完整分区+例外对一次性签署实施。
- 实施影响：扩展矩阵对新禁例对加 cap 降违规 claim 的 grade；digest 不变；warning-only 只披露同 digest 对清单。
- pin 风险：安全（C2 fixture 无新对角色）。
- 依赖/实施前置条件：owner 确认必 disjoint 分区、每对维度与 severity、例外对；§3.3 矩阵增行；CG-1/CG-2 同批。
- 推荐（recommendation）：本轮只取 (a)；(b)/(c) 必须先由 owner 在 §3.3 矩阵增行并签例外对，不类比现有 C1/C2 擅自定 severity。理由：禁例明文但 severity 无行，类比即发明政策。
- 签署：□签（推荐 a） □退 □改（注明选项）；实施前置条件：owner 签矩阵增行与例外对。

### 3.2 证据语义（R1-8 子决策）

#### N2 非 anchor split 的 provenance（设计正文与执行状态冲突）

- 问题与现状：正文 §6.2(:609)「没有 provenance 的分数不能进入 C2+」、§3.3(:259) public_benchmark_proxy → C1 direction-only 标 benchmark_proxy_pool；但执行状态 §6.7(:652) 明文把 gate/train 等非 anchor split 的 provenance 与 sealed 一起「留待 R1-8 与 owner 签署」。现状 fail-open：C2 fixture 把 gate 改 synthetic 或删 provenance_class 仍 C2；transfer 改 proxy 声明 C3 仍 C3（第二轮 :31）。
- 待 owner：二选一——「执行状态收窄」（维持现状）或「正文生效」（按现成规格实现）。这是唯一仍让 synthetic/missing gate provenance 支撑 C2/C3 的真实证据通胀路径（第二轮 :188），高优先。
- 现成规格（第二轮 :132）：gate/anchor/transfer 的缺省/null 与 proxy/synthetic 至少封 C1；train/confirmation 先只 warning；transfer 不能例外。
- 实施影响：正文生效只需在 check_anchor 之外加逐 split provenance 检查；显式 real_task 不改 digest（normalize_splits 把 provenance_class 默认 real_task 省略，checker :4853）；C2 fixture gate 已于 2026-11-17 补显式 real_task（实测确认）→ 四硬 pin 安全；违规 claim 降 C1/direction-only。
- pin 风险：安全。
- 依赖/实施前置条件：R1-8 范围确认（owner 裁决正文 vs 执行状态）；测试 helper 与 fixture gate 显式 real_task（已具备）。
- 保守推荐：请 owner 显式裁决「正文生效」并按现成规格实施；签前不写代码。理由：规格现成、pin 安全、堵唯一真实证据通胀路径。
- 签署：□签（正文生效+现成规格） □退（执行状态收窄） □改；实施前置条件：owner 裁决落字后方可实施。

#### C3-SEALED --res1-check 是否读取 sealed_enforcement/access log/allowlist

- 问题与现状：设计明文负向结论——§6.4(:621) convention sealed 永不支撑 C3；§6.7(:648) 无 access log 不能当 held-out 证明，C3 需 verified 与独立验证；但执行状态(:652)把读取本身留给 R1-8/owner。`--res1-plan` 已在 planning 侧实现（[res1_plan.rs](../../packages/orsi-eval-demo/src/res1_plan.rs) 的 sealed_blocks_c3/max_claim_grade：非 verified 封 C2，verified+transfer 才 C3）；`--res1-check` 不读这些字段。
- 待 owner：先定 `--res1-check` 是否承担 C3 gate（第二轮 :88）。选项：(a) checker 读 sealed_enforcement，非 verified/无 access log 的 C3 封 C2；(b) 维持 planning-only，checker 不读；(c) 要求 M2x receipt 才认 verified。
- 实施影响：若承担 C3 gate，无 verified sealed 的 C3 claim 降 C2；C2 fixture 是 C2、v0 是 C1 → pin 安全。读取字段若不投影则 digest 不变；投影属 canonicalization。真实 verified receipt 依赖 M2x（macOS M2a 只能 convention）。
- pin 风险：安全。
- 依赖/实施前置条件：R1-8；M2x/Linux-container receipt；R1-5 VI3；owner 定 checker 职责边界。
- 保守推荐：先请 owner 定职责边界；若承担，按 §6.7 明文（convention/无 log → 不能 held-out，C3 封 C2）实施，verified 只认 M2x receipt；本轮不读字段。
- 签署：□签（注明 a/b/c） □退 □改；实施前置条件：owner 定 checker 职责边界；(c) 需 M2x receipt 落地。

#### CONTAM contamination 语义（required/enum/clean/probes/sensitivity/provenance_digest）

- 问题与现状：§6.1 canonical 四正交枚举（provenance_class/contamination_status/exposure_status/gold_visibility）；clean 永久禁用；no_evidence_detected 需 detection probe sensitivity（§6.6）；§6.7 cap：confirmed REJECT 主端点排除、suspected/unknown C1 direction-only、no_evidence_detected 无 sensitivity 按 unknown、proxy C1。schema contamination 标 pending_s2；checker 现仅顶层对象形状门（contamination:{} 合法，§15.1）。顶层门保留已由 owner 2026-12-19 裁定（审计 §15.1/§17.4），归属张力闭合；内部语义仍归 owner。
- 待 owner：强制范围——(a) required 四键+enum+clean 拒绝+probe sensitivity 门（全量）；(b) present-only opt-in（对象存在才查内部，缺省中立）；(c) 维持顶层门。缺省 contamination 是否按 unknown 处理设计未明文（schema 可选）。
- 实施影响：全量强制使 contamination:{} 与缺 required 的 claim 变 typed/insufficient；若缺省→unknown→C1 则 C2 fixture（无 contamination 键，实测确认）grade pin 破。opt-in 且缺省中立保 pin。cap 不进 digest；contamination 内容现不投影，投影属 pending_s2/canonicalization。
- pin 风险：安全（opt-in 且缺省中立）；缺省→unknown 读法会破 fixture，须显式签。
- 依赖/实施前置条件：R1-8；S2 probe 构造与 sensitivity 证据；N2 同批；owner 定缺省语义。
- 保守推荐：opt-in（present 才查 required/enum/clean/probes），缺省中立保 pin；clean 禁用与 confirmed/suspected cap 是设计明文可随 R1-8 签署实施；缺省→unknown 须 owner 显式签（会破 fixture）。
- 签署：□签（推荐 opt-in） □退 □改；实施前置条件：R1-8 签署；缺省语义显式落字。

### 3.3 预算与统计（R1-15/R1-6 子决策）

#### VBUDGET verification_budget 建模（缺失惩罚/单位默认值/半径映射/VerificationBudgetExceeded）

- 问题与现状：§8.1(:739) 字段与判定规则已定（十列 Quantity、required_minimum、status；缺失记 insufficient 补不齐 UNSCORED，缺失时不得声称 C2+；VerificationBudgetExceeded 评测前 reject）；单位集合 {count,runs,hours,tokens,USD_micros} 已定；默认值、容差与半径—预算映射由 owner 签署（R1-15），本文不写已生效数值。旧 verification_units 非空即 E_VERIFICATION_UNITS_DEPRECATED；sealed_access_minutes 是 deprecated 别名。
- 待 owner：缺失惩罚二选一——opt-in（present 才查，保 pin）vs 按设计强制缺失→insufficient/UNSCORED（破 C2 grade pin，陷阱 2，需同批迁移 fixture）；半径映射数值无 S2 证据前不可判。
- 实施影响：强制缺失惩罚改变所有省略该对象的旧 C2+ claim（C2 fixture budget 仅两键，实测确认）；VerificationBudgetExceeded 是评测前 REJECT，改变 decision 面；deprecated 别名拒绝是纯机械（schema 已标）。
- pin 风险：**破（陷阱 2，强制缺失惩罚路径）**；opt-in 路径安全。
- 依赖/实施前置条件：R1-15 签署；S2/S3 证据；M2；R1-8 probe/anchor 列；fixture 迁移计划。
- 保守推荐：先签单位/默认值/半径映射；实施分两步——deprecated 别名与 present 形状/opt-in 检查可先行（保 pin），缺失惩罚与评测前 REJECT 待 owner 选 opt-in 或 fixture 迁移 deliberate bump；本轮保持 caveat not modeled。
- 签署：□签（注明 opt-in 或迁移 bump） □退 □改；实施前置条件：R1-15 签署；强制路径须同批 fixture 迁移与 pin bump 披露。

#### GATEMAIN gate 主效应精度建模（CI 排除 0 + 预注册 MID）

- 问题与现状：§3.3 主效应精度行——增益>0 但 CI 含 0 或未达预注册 MID → C1 direction-only；§4.10 步骤 4 先 CI 后 MID，MDE 不作决策阈值。checker 现不读统计/CI（主 caveat 列 main-effect precision 为 not modeled，第二轮 :63）。
- 待 owner：(a) checker 从 claim 提供的 CI/MID 字段建模主效应 cap（需新输入字段与 R1-6 阈值签署）；(b) 维持 planning/stats 伴随物，checker 不建模；(c) 只读 --stats 输出做只读披露。
- 实施影响：建模需 claim 携带 CI/MID（新字段或引用 report），改变 C1/C2 边界接受面；阈值未签前不可判。现有 fixture 无统计字段 → opt-in 则 pin 安全；强制缺失→insufficient 会破 C2 pin（同陷阱 2）。
- pin 风险：安全（opt-in）；强制缺失路径破 pin。
- 依赖/实施前置条件：R1-6 阈值签署；S3 统计阶段；新输入字段属 schema/canonicalization（R1-17）。
- 保守推荐：留待 R1-6 签署与 S3；本轮不建模、不发明阈值；将来实施走 opt-in 保 pin。
- 签署：□签（推荐留待） □退 □改；实施前置条件：R1-6 签署 + S3 证据 + 新字段 schema 批次。

### 3.4 canonicalization 与接受面闭合（R1-13/R1-17 子决策）

#### ROOT-1 根（及外层容器）未知键闭合与 x-orsi-* 扩展

- 问题与现状：schema active 根已声明 unevaluatedProperties:false + patternProperties `^x-orsi-[a-z0-9-]+$`:true；设计 §11.1 R1-17 把「根只固定 checker 今天接受的形状」列为待签。checker 现状：root/change/splits/anchor/non_inferiority/prereg/budget/disjoint_from/freeze_receipt 未知键静默丢弃且不进 digest（八个闭合对象除外：verifier/approval_grant/grant_ref/verifier.judge/judge.calibration/defeater 项/re_grade/re_assessment）。
- 待 owner：闭合选项——(a) 按 active 根拒绝未知键、豁免 x-orsi-*；(b) 切 canonical 根（投影变、全 pin 破）；(c) 维持忽略+文档披露。x-orsi-* 是否进 digest 属 canonicalization。
- 实施影响：陷阱 1 全文见 §1——system fixture 六键被拒 → a1e0a3fc… system 侧不可达、legacy_pins_unchanged 失败；v0 存活；合法 claim digest 字节不变但接受面收窄、旧 ledger 不可复现。nested 容器闭合同理需逐容器核对 fixture。
- pin 风险：**破（陷阱 1）**。
- 依赖/实施前置条件：R1-13/R1-17 签署；system fixture 迁移或显式豁免；x-orsi-* 投影决策；本轮禁改 schema，只能 checker 侧闭合。
- 保守推荐：本轮不动（硬 pin 约束）。owner 签署后作为独立 MINOR 批次：先决定 system 六键豁免或迁移 fixture，再闭合；x-orsi-* 豁免必须与 schema patternProperties 一致；披露旧 ledger 不可复现面。
- 签署：□签（注明 a/b/c 与豁免/迁移方案） □退 □改；实施前置条件：R1-13/R1-17 签署 + fixture 处置方案落字 + deliberate bump 批次。

#### SUPERSEDES supersedes 自引用拒绝、digest 投影与 parent_claim_id 关系

- 问题与现状：设计 §3.1 列 supersedes 为 envelope；§9.6 superseded 要指向新 claim；§4.2 pap/amended 带 supersedes；§3.2 明文拒绝父 claim 自指（类比依据）。自引用拒绝与 digest 投影设计未明文，审计归 canonicalization（R1-13/R1-17）。形状门已落地（checker :1587-1599）：present 非 null 必须非空白字符串（\S 口径，比 schema minLength:1 严），值不存储不投影，规范化视图无 /supersedes 键，defeater 指向 /supersedes 仍 E_DEFEATER_TARGET_UNRESOLVED。
- 待 owner：(a) 拒绝自引用（supersedes==claim_id → typed error，类比父自指）；(b) present-only 投影进 digest（缺省/null 不投影，保 pin）；(c) 维持现状只形状门。投影后 defeater /supersedes 可解析，接受面变。
- 实施影响：present-only 投影不改四硬 pin（claim()/v0/system/C2 fixture 均无 supersedes 键，实测确认），但带 supersedes 的 claim digest 变、旧 ledger 不可复现；自引用拒绝只影响 supersedes==claim_id 的 claim；defeater target_ref 解析面随投影变化；13 键 shape 与 caveats 不受影响。
- pin 风险：安全（present-only 路径）；带 supersedes 的旧 ledger 不可复现须披露。
- 依赖/实施前置条件：R1-13/R1-17 canonicalization 签署；与 parent_claim_id 语义区分（lineage vs 取代）；defeater 解析同批。
- 保守推荐：owner 签「拒绝自引用（typed error，类比父自指）+ present-only 投影」，作为 canonicalization 批次一部分并披露 digest 变化面；本轮保持形状门现状。
- 签署：□签（推荐 a+b） □退 □改；实施前置条件：canonicalization 批次签署 + digest 变化面披露。

#### CANONVER canonicalization_version 落点、版本串与 digest 域（N4）

- 问题与现状：设计 §9.3 报告与 hash 输入必须带 canon_version（报告侧用 M2 ORSI-CANON-1，非 RFC 8785 JCS），加 golden-vector 测试。request_digest 侧：第二轮 :25 把落点（报告字段、常量还是文档）、具体版本串与 digest 域归 R1-13/R1-17。现状 checker 无 canon 版本字段。
- 待 owner：落点三选一——(a) 报告新增字段 → 破 13 键 shape（本轮禁）；(b) 常量/文档披露 → 不动 shape；(c) 进 hash 输入（domain separation）→ 全部 digest 变、四 pin 破（陷阱 3）。版本串本身待签。
- 实施影响：进 hash 输入是 deliberate 全量 digest bump（须迁移所有 pin 与 ledger）；报告字段破 shape；常量/文档最轻。
- pin 风险：**破（陷阱 3，(a)/(c) 路径）**；(b) 安全。
- 依赖/实施前置条件：R1-13/R1-17；M2 ORSI-CANON-1；13 键 shape 约束（本轮）；golden vector 批次。
- 保守推荐：本轮不动 shape/digest；owner 先签落点与版本串，推荐常量+文档披露起步，domain separation 作为独立 MAJOR bump 批次附全 pin 迁移。
- 签署：□签（注明 a/b/c 与版本串） □退 □改；实施前置条件：R1-13/R1-17 签署；(c) 须全 pin 迁移批次。

#### WHITESPACE anchor.split_refs/disjoint_from[].split_id/checked_digest/freeze_receipt.kind/digest 的 \S 收紧

- 问题与现状：设计未明文；审计 §10.4 列 owner（checker \S 收紧）与 schema（是否加 pattern:\S）两路。现状这些字段用 field_non_empty_string（minLength:1 口径），纯空白合法；supersedes 已有 \S 先例（checker 比 schema 严）。
- 待 owner：(a) checker 侧 \S 收紧（不改 schema，接受面收窄，先例 supersedes）；(b) schema 加 pattern 同批（本轮禁改 schema）；(c) 维持 minLength:1。
- 实施影响：\S 收紧使纯空白值变 typed error；fixture 值均非空白 → pin 安全；digest 不变（合法值投影不变）；旧 ledger 纯空白输入不可复现。
- pin 风险：安全。
- 依赖/实施前置条件：owner 选口径；schema pattern 批次；与 supersedes \S 先例一致性。
- 保守推荐：checker 侧 \S 收紧是纯机械接受面收窄（有先例、不改 schema、保 pin），可作候选机械批；但审计归 owner，建议 owner 确认后与 schema pattern 同批对齐，避免 checker/schema 口径漂移。
- 签署：□签（推荐 a，确认后与 schema 对齐） □退 □改；实施前置条件：owner 确认口径。

#### DUPDISJOINT 重复 disjoint_from 条目的拒绝方式（含 schema uniqueItems）

- 问题与现状：设计未明文规定重复条目拒绝形态；审计 §10.4 把拒绝方式列 owner、uniqueItems 列 schema 决策。现状同一目标 split_id 的多条声明被逐条求值，不拒重复。
- 待 owner：(a) typed error 拒绝重复目标；(b) warning+去重求值；(c) schema 加 uniqueItems（需改 schema，本轮禁）+checker 同批。
- 实施影响：拒绝重复改变接受面（违规 claim exit 1 或降 grade）；C2 fixture 单条目 → pin 安全；digest 不变（disjoint_from 已投影，重复条目本就进 digest）。
- pin 风险：安全。
- 依赖/实施前置条件：owner 选形态；schema uniqueItems 批次；CG-2 双向求值同批考虑去重。
- 保守推荐：owner 选 typed error（与其余结构畸形一致）或 warning+去重；schema uniqueItems 留到允许改 schema 的批次。
- 签署：□签（注明 a/b/c） □退 □改；实施前置条件：owner 签形态；(c) 需 schema 批次许可。

#### ZEROORDER 零重叠（task_overlap_count=0）disjoint_from 目标解析顺序

- 问题与现状：设计未明文；审计 §10.4 列 owner。现状 count==0 的条目直接 continue（checker :3313-3314），不解析目标存在性/checked_digest，ghost 零重叠目标静默。
- 待 owner：(a) 零重叠条目也校验目标存在+digest 匹配（ghost/stale → warning 或 C1）；(b) 维持跳过+文档披露；(c) 只校验存在性不校验 digest。
- 实施影响：校验零重叠目标会拒绝/降 grade ghost 声明；C2 fixture anchor-1→gate-1 count=0 目标存在且 digest 匹配（实测确认）→ pin 安全；digest 不变。
- pin 风险：安全。
- 依赖/实施前置条件：owner 选解析顺序；CG-2 同批。
- 保守推荐：(a) 的 warning 版（零重叠 ghost/stale 披露）先行，cap/typed 待 owner；不擅自把 count=0 升级为 error。
- 签署：□签（推荐 a-warning） □退 □改；实施前置条件：owner 确认解析顺序；cap/typed 须另签。

### 3.5 日期序与授权

#### DATE-1 日期序扩展：anchor.non_inferiority.prereg.frozen_at vs anchor split frozen_at

- 问题与现状：设计只定「PAP 必须在运行前冻结」（§4.2）与 anchor 须 frozen（§3.3）；checker 已实现 prereg.frozen_at≤measured_at（E_DATE_ORDER，:2859-2867）与 split frozen_at≤measured_at。prereg 与 split freeze 之间的先后设计未明文。现状 fail-open：prereg.frozen_at=2026-10-15 晚于 anchor split frozen_at=2026-10-01 但早于 measured_at 仍 C2（`931e1252…`）。
- 待 owner：候选规则 prereg≤split freeze（先预注册再冻 anchor）方向合理但属语义选择——也可主张先冻任务集再冻分析计划；严格/非严格不等号需 owner 定（fixture 用 ≤）。
- 实施影响：若签 prereg≤split frozen_at，违反者走现有 E_DATE_ORDER/anchor.freeze 路径降 grade；C2 fixture prereg=2026-09-01≤anchor frozen=2026-10-01（实测确认）→ pin 安全；digest 不变。
- pin 风险：安全。
- 依赖/实施前置条件：owner 选择方向与不等号；R1-6 预注册语义；DATE-2 同批。
- 保守推荐：请 owner 显式签「prereg.frozen_at ≤ anchor split frozen_at（非严格）」后再实施；本轮不擅自加序，最多披露异常顺序为 warning（方向仍需 owner 认可）。
- 签署：□签（注明方向与不等号） □退 □改；实施前置条件：owner 签方向与不等号。

#### DATE-2 日期序扩展：freeze_receipt.recorded_at vs anchor split frozen_at

- 问题与现状：设计/模块文档只定 freeze_receipt 须有 kind/digest/真实日期且 recorded_at≤measured_at（checker :142-143/:3139-3153）；receipt 与 freeze 事件本身的先后未明文。现状 fail-open：recorded_at=2026-09-01 早于 split frozen_at=2026-10-01 仍 C2（`835009e8…`）——receipt 先于它所证明的冻结事件。
- 待 owner：候选规则 recorded_at≥frozen_at（receipt 记录冻结之后）方向合理但属语义选择；严格/非严格必须显式签。
- 实施影响：若签 recorded_at≥frozen_at，违反者走 anchor.freeze 降 grade。注意 C2 fixture recorded_at==frozen_at==2026-10-01（split 级，实测确认）：非严格 ≥ 保 pin，严格 > 破 C2 grade pin（§1 次级陷阱）；digest 不变。
- pin 风险：安全（非严格 ≥）；严格 > 破 pin，须同批迁移。
- 依赖/实施前置条件：owner 选择方向与严格/非严格；DATE-1 同批。
- 保守推荐：请 owner 签「recorded_at ≥ frozen_at（非严格，允许同日）」；严格不等号会破现有 fixture pin，须同批迁移；本轮不擅自加序。
- 签署：□签（推荐非严格 ≥） □退 □改；实施前置条件：owner 签不等号；严格路径须 fixture 迁移。

#### GRANT-1 one-shot ApprovalGrant 的 max_uses/expires_at 语义

- 问题与现状：设计 §7.3(:701)/§9.5(:789) 只给五必填字段（owner/scope/max_uses/expires_at/rollback_ref）与「没有 Grant 的 d1 一律 UnsupportedChangeClass」，不给 checker 的日期/次数判据（第二轮 :93 明文）。checker 已实现形状门：max_uses 正整数、expires_at 真实 YYYY-MM-DD、approval_mode 缺省或 one_shot、五键闭合。现状 fail-open：d1 带 max_uses=100 或 expires_at=2000-01-01（早已过期）仍 C2（`c49a4156…`/`38a4c028…`）。
- 待 owner：候选语义 one_shot 要求 max_uses=1；expires_at≥measured_at（或当前日期）；违反 → typed error 或 REJECT cap。均属未签政策。规则是否扩到所有 approval_mode 需 owner 明示。
- 实施影响：签 max_uses=1/expires_at≥measured_at 会拒绝或降 grade 违规 d1 claim；C2 fixture 与 claim() 均 d0 无 grant（实测确认），身份 pin 用 allow_session+max_uses=1+expires 2027-11-01 → 自然规则下 pin 安全；digest 不变（grant 形状已投影）。
- pin 风险：安全。
- 依赖/实施前置条件：owner 签语义与拒绝形态；R1-10 d1 条件；M3 ApprovalGrant 对应；schema 条件必填（第二轮 :91 列为 breaking）。
- 保守推荐：owner 签「one_shot ⇒ max_uses=1 且 expires_at≥measured_at，违反记 typed error（与 grant 形状门同层）」；本轮只保持形状门，不擅自加语义判据。
- 签署：□签（推荐语义） □退 □改；实施前置条件：owner 签语义与拒绝形态。

#### EXTANCHOR d1 external_anchor 自报布尔 fail-open（R1-10 披露缺口）

- 问题与现状：设计 §7.3 d1 必须有外部锚（不参与 proposal/diagnosis/selection 的冻结任务集或独立 evaluator）、独立验证、人类元层授权与 rollback；无外部锚最高 C1。checker 现状：change.external_anchor=true 纯自报即免除 d1 C1 cap，不读 receipt 或独立证据（:4263-4268）。审计 §12.4/§13.4 实测：d1+R2+完整 Grant，true→C2（`ca81dafe…`），false→C1（`ec8f7ee1…`）。
- 待 owner：(a) 要求外部锚 receipt/evidence_ref 才认 true（形状+引用校验）；(b) 维持自报但加 warning 披露；(c) 要求独立 evaluator receipt（M2x）。
- 实施影响：要求 receipt 会拒绝/降 grade 无证据的 d1 claim；C2 fixture 与 claim() 均 d0 → pin 安全。external_anchor 已投影进 normalize（默认 false），加 receipt 字段若投影则改带 receipt claim 的 digest（属 canonicalization）；warning-only 只增 findings。
- pin 风险：安全。
- 依赖/实施前置条件：R1-10；M3 ApprovalGrant 形状已实现；外部锚 receipt 格式需 owner/M2 定；R1-7 独立验证。
- 保守推荐：本轮最多 warning 披露「external_anchor 为自报、未验证」；owner 签 receipt 要求后实施形状+引用校验，不擅自把自报布尔当已验证外部锚。
- 签署：□签（注明 a/b/c） □退 □改；实施前置条件：receipt 格式由 owner/M2 定义；投影变更走 canonicalization 批次。

### 3.6 Verifier 与递归

#### J09 J-09：jvr present 且 diagnostic_only!=true 的拒绝规则

- 问题与现状：设计 §5.2/§5.8 v0.1 JVR 是 diagnostic_only，不进 C2 条件；只有 owner 签署阈值后才可升为条件。[judge authority 研究](../research/2026-11-15-res1-judge-authority-implementation.md) :37 候选规则：E_JVR_NOT_DIAGNOSTIC（path /verifier/jvr/diagnostic_only）+ 家族中立 jvr.diagnostic_only REJECT，须同批改 schema（加 diagnostic_only 属性、更新 does-not-read 描述），否则 checker 与 schema 文档互斥。现状 agreed no-op：jvr 任意对象不改变 caps/findings/digest（jvr_is_still_not_read 现状钉）；形状门已落地（缺省/null/对象合法，其它类型 typed error）。
- 待 owner：签拒绝规则，或维持 diagnostic_only 不强制，或升 JVR 为 C2 条件（需阈值 power 证明）。visibility_receipt_digest 的 present-non-null 形状是否同时由 schema 固定同属 schema 批次（§10.4）。
- 实施影响：签署后违规 jvr → REJECT cap + valid=false；jvr 不进 digest，合法 claim pin 安全。**硬阻塞：实现需同批改 schema，本轮硬约束禁改 schema → J-09 本轮不可实施。**
- pin 风险：安全。
- 依赖/实施前置条件：R1-7 签署；schema 修改批次许可；J1 校准 pilot（若升 C2 条件）。
- 保守推荐：本轮保持现状钉；owner 签 R1-7 后在允许改 schema 的独立批次同批落 checker+schema，候选规则按 :37。
- 签署：□签（推荐留待 schema 批次） □退 □改；实施前置条件：R1-7 签署 + schema 批次许可。

#### GMIN horizon.g_min（G_min）取值与读取时机

- 问题与现状：设计 §7.4 最小代数 G_min 建议 ≥3 待签；§11.1 R1-10 G_min 是 horizon.g_min 预注册输入，状态 pending_owner，无默认值：候选 3 是拟合一条斜率的最小代数，候选 4 才能检验加速度；任一未签值都不得当作现行阈值。C4 v0.1 reserved/closed。
- 待 owner：候选 3（最小斜率拟合）vs 4（可检验加速度）vs 其它；是否现在就让 checker 读 horizon.g_min（C4 未开放时读了也不生效）；generations minimum 同属未签（§15.1 不读）。
- 实施影响：C4 仍 E_C4_NOT_OPEN，g_min 现不读不进 digest；签署取值在 C4 开放前无接受面变化；过早写死会把未签阈值变成事实（R1-10 风险列）。
- pin 风险：安全。
- 依赖/实施前置条件：R1-10；C4 开放（S6）需多代复利+改进器端点+外部锚+独立复现；R1-6 趋势模型预注册。
- 保守推荐：不写死 G_min；owner 在开放 C4 的批次里签 3 或 4（推荐 4 若目标是检验加速度，3 只够拟合斜率），并同批定 horizon.generations minimum 与读取规则。
- 签署：□签（注明取值与批次） □退 □改；实施前置条件：C4 开放批次（S6 证据）；本轮不写死任何值。

### 3.7 生命周期与 M2 对象

#### REVOKED status=revoked 生命周期与 standard/status enum/default 收紧

- 问题与现状：设计 §9.6 revoked 必须写原因、evidence refs 与替代 claim；superseded 指向新 claim；stale 不等于错误；expires_at 到期退出现行引用但保留 payload。schema status enum 八值+null、default proposed；standard enum res0/res1-draft/res1-0.1+null、default res0；均标 pending_owner_signature。checker 现仅字符串类型门，空串与非 enum 串合法（§15.1 刻意放宽）。
- 待 owner：(a) 收紧 enum+生命周期必填（revoked 缺原因/替代 → typed）；(b) 维持类型门+文档披露；(c) 分步先 enum 后生命周期。事件族（claim/revoked 等）与 M2/M3 对齐。
- 实施影响：enum 收紧拒绝当前合法的非 enum 串（接受面收窄）；生命周期必填改变 status=revoked claim 的接受面；fixture 无 standard/status 键（实测确认）→ pin 安全；digest 不变（两字段不投影）。
- pin 风险：安全。
- 依赖/实施前置条件：R1-16；R1-13；M2/M3 事件族；schema enum 已在文件（checker 收紧不需改 schema）。
- 保守推荐：与 R1-16 同批签 enum+生命周期；revoked 必填原因/evidence/替代按 §9.6 明文实施；本轮维持类型门。
- 签署：□签（注明 a/b/c） □退 □改；实施前置条件：R1-16 同批签署。

#### BUNDLE bundle_members 必填形状与 grade 契约（M2）

- 问题与现状：设计 §3.3 Bundle——mutation_kind=bundle 必须列全部成员、预期作用、交互假设；只报 BUNDLE_EFFECT；未触发成员 unverified；交互/符号不一致 CONFOUNDED；grade 取成员最小值+交互检查；无交互测量不得称协同。§3.2 change 必填含 bundle 成员。M2 未实现，pending_m2。
- 待 owner：M2 ADR 定 bundle_members 的具体形状与条件必填（第二轮 :91 把 schema 条件必填列为未签 breaking）。现状 checker 不读 bundle_members 内部。
- 实施影响：形状+grade 契约实施改变 bundle claim 接受面；单变量 fixture 不受影响，pin 安全；依赖 M2 对象实现，非本轮机械项。
- pin 风险：安全。
- 依赖/实施前置条件：M2 ADR 与实现；R1-2；schema 条件必填签署。
- 保守推荐：留待 M2 ADR；本轮不发明 bundle 形状。
- 签署：□签（推荐留待 M2） □退 □改；实施前置条件：M2 ADR 签署与实现。

### 3.8 维护边界

#### SCANNER-BOUNDARY 重复键扫描器边界维护（MAX_SCAN_DEPTH=127 与 message escaping）

- 问题与现状：非 owner 政策项，属维护边界。审计 §12.3 登记 [json_dup_keys.rs](../../packages/orsi-eval-demo/src/json_dup_keys.rs) 的 MAX_SCAN_DEPTH=127（:52）与 serde_json 默认 remaining-depth 128 版本耦合（升级改默认会经 Unscannable 静默少报）；含反引号/换行/NUL 的 key 使 duplicate object key message 边界歧义（pointer 仍正确）。§16.3/§17.4 明示本批不新增 escaping 政策、耦合不变；§17.1 已用 120-132 层探针确认当前精确对齐。
- 待 owner/先例：(a) 加机械回归测试钉住 serde 接受深度=127/扫描深度=127 对齐（升级即红）——纯机械；(b) owner/先例定 message escaping 政策（如反引号转义）；(c) 维持现状+文档披露。
- 实施影响：深度守卫测试不改接受面/digest/shape（纯测试）；escaping 政策改 stderr 措辞（不改 pointer/exit code/digest）。两者均保 pin。
- pin 风险：安全。
- 依赖/实施前置条件：serde_json 升级监控；escaping 措辞先例（duplicate_key_message 共享尾巴）。
- 保守推荐：深度对齐回归测试纯机械（不发明政策），选项 (a) 已由 2026-12-19 机械收尾批次落地（`json_dup_keys::tests::serde_default_depth_boundary_matches_max_scan_depth`，见审计 §18）；escaping 措辞留 owner/先例批次，共享 message 尾巴保持逐字节不变。
- 签署：□签（(a) 已落地，余 b/c 待裁） □退 □改；实施前置条件：(a) 无（纯测试，已落地）；(b) 需 owner/先例定措辞。

## 4. 可先行的纯机械候选（候选 2 已落地，其余本轮未实施）

本轮口径下可安全先行的纯机械候选仅以下三类；本文不实施任何一项。候选 2 已由 2026-12-19 机械收尾批次落地（纯测试，见审计 §18）；候选 1/3 供 owner 确认后另行批次实施：

1. **warning-only 披露（CG-1..CG-4 的机械子修法）**：只增 findings，不动 caps/grade/digest/13 键 shape/caveats/四 pin。注意这是比审计最低修法更弱的披露子集，不发明 cap 政策；cap 部分仍待 §3.1 各项签署。
2. **深度对齐回归测试（SCANNER-BOUNDARY 选项 a，已落地）**：钉住 serde 接受深度与 MAX_SCAN_DEPTH=127 对齐，纯测试，升级即红；2026-12-19 机械收尾批次已落地为 `json_dup_keys::tests::serde_default_depth_boundary_matches_max_scan_depth`（见审计 §18）。
3. **\S 收紧（WHITESPACE 选项 a，owner 确认后）**：有 supersedes 先例、不改 schema、保 pin；建议与 schema pattern 同批对齐避免口径漂移。

明确不可先行：J-09 与 schema uniqueItems/pattern/条件必填（本轮禁改 schema，硬阻塞）；一切 cap 维度/severity/角色范围/例外对/拒绝形态/日期序方向/grant 语义/缺省语义/阈值数值（G_min、verification_budget 默认值、统计默认值、1.2× margin）——全部只提案不实施。

## 5. 签署触发的治理动作

**R1-1 翻态连带清单。** 签 successor 时 RES-0（[2026-11-08-rsi-eval-standard-v0.md](2026-11-08-rsi-eval-standard-v0.md)）翻 superseded 并链到设计本文；现行 draft 中指向 RES-0 的链接同批改指取代者：res0-v0.1-decisions L8/L178 与 res1-design L15/L411/L575/L955/L988（审计 §17.3 未来连带清单，行号为审查时点，执行时按实测链接位置复核）。签署前维持 RES-0 唯一现行 draft。

**翻态规则。** 按 write-doc 纪律原地翻态：被取代翻 superseded 并补 Superseded-by 相对链接；本文在全部决策签署完毕、实施批次落地后翻 done（或被后续决策包取代时翻 superseded）。本文不取代设计草案——设计仍是 spec/draft，签署结果应落回设计 §11.1 的签署状态列与相应标准文档。

**pin 破坏项的批次纪律。** §1 所列 6 个 true 项（R1-13/R1-15/R1-17/ROOT-1/VBUDGET/CANONVER）只能进入独立 deliberate bump 批次：fixture 迁移或显式豁免先行、canonicalization_version 配套、旧 ledger 不可复现披露、四 pin 与 13 键 shape 的变更逐字节记录；绝不混入机械批。DATE-2 严格不等号路径同此纪律。

**签署记录方式。** owner 在本文各项签署位勾选并署名/日期（或另发签署记录并回链本文）；改选项写明所选备选与批次归属。签署后由实施批次按 write-note 纪律记录决策因果，本文不代记。

## 6. 来源与核实

**决策来源。** [RES-1 设计草案](2026-11-13-res1-design.md)（§11.1 表 :896-914、§3.2 :197-216、§3.3 矩阵 :242-271、§4.6 :454-460、§6.5 :623-627、§6.7 执行状态 :652、§7.3 :701、§7.4 :709、§8.1 :739、§9.6 :793）；[机械加固后实施审计](../research/2026-11-16-res1-mechanical-hardening-verification.md)（§10.2 :295-311、§10.4 :321-329、§12.3 :401-407、§13.5 :469-473、§14.3/§15.1/§15.3/§16.3/§17.1-§17.4）；[第二轮遗漏审计](../research/2026-11-16-res1-omission-audit-second-pass.md)（N1 :25、N2 :31/:83/:132/:188、verification_budget :86、C3 sealed :88、schema 条件必填 :91、grant 语义 :93、N4 :25）；[judge authority 实现研究](../research/2026-11-15-res1-judge-authority-implementation.md)（J-09 :37）。

**实现与证据文件。** [res1_check.rs](../../packages/orsi-eval-demo/src/res1_check.rs)（checker）、[json_dup_keys.rs](../../packages/orsi-eval-demo/src/json_dup_keys.rs)（共享扫描器）、[res1_plan.rs](../../packages/orsi-eval-demo/src/res1_plan.rs)（planning）、[res1-claim-1.schema.json](../../packages/orsi-eval-demo/schemas/res1-claim-1.schema.json)（active 根与 $defs/canonical_claim）、[tests/res1_check.rs](../../packages/orsi-eval-demo/tests/res1_check.rs)（legacy_pins_unchanged :5296）、[tests/res1_schema.rs](../../packages/orsi-eval-demo/tests/res1_schema.rs)（c2_anchor_fixture_matches_active_root_and_checker :1914，C2 digest :2072）、fixtures（[C2](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json)/[v0](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_v0.json)/[system](../../packages/orsi-eval-demo/tests/fixtures/res1_claim_system_v0.json)）、[评测器 README](../../packages/orsi-eval-demo/README.md)。

**撰写时只读核实（2026-12-19）。** C2 fixture budget 仅 design_match/usage_match、gate 显式 real_task、无 contamination/supersedes/standard/status 键、anchor split frozen_at=2026-10-01 且 freeze_receipt.recorded_at=2026-10-01（split 级）、prereg.frozen_at=2026-09-01、min_anchor_n=29（non_inferiority 内）、profile=full、declared_grade=C2、d0 无 grant；system fixture 六键只在 canonical_claim（37 props）不在 active properties；schema 根 unevaluatedProperties:false 与 patternProperties ^x-orsi-[a-z0-9-]+$；MAX_SCAN_DEPTH=127；四 fixture 均无 supersedes 键。pin 完整值与测试计数未手抄，单点见 §0。

**自检命令。** `node .agents/tools/check-docs.mjs --strict`（头块/链接/取代链）；测试与 pin 复验命令以审计 §18 单点为准（提案时点基线 §17.2）。