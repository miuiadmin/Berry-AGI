# Agent Note: RES-1 机械收尾：serde 深度对齐回归 pin、过期事实刷新与 owner 决策提案包

Status: implemented — 只落地修法已确定的纯机械项（serde 深度对齐回归 pin、m1-readiness 过期事实刷新）；全部 owner 政策选择收敛为决策提案包中的未签提案，本轮不实施任何未签政策

## 背景

两个彻底实施批次（根字段形状门补全、跨入口重复键 parity）及其收尾（[机械加固后实施审计](../../../research/2026-11-16-res1-mechanical-hardening-verification.md) §17）之后，剩余项全部是 owner 未签项：§10.2 四个代码 gap 的 cap 维度、日期序扩展、one-shot grant 语义、canonicalization 与根闭合、N2/C3/sealed/budget/contamination 语义、J-09 与 `horizon.g_min` 等（§17.4）。维护面另有一个已登记风险：§12.3 的 `MAX_SCAN_DEPTH=127` 与 serde 默认 remaining-depth 128 版本耦合——serde 升级改默认会经 `Unscannable` 静默少报，此前只有探针实测、没有仓内机械守卫。本轮 owner 口径：只实施「设计/schema 已确定修法、不发明新政策」的纯机械项；真正需要 owner 选择的只产出决策提案，不擅自固化未签政策。

## Decision

- **深度对齐回归 pin（纯测试）**：[json_dup_keys.rs](../../../../packages/orsi-eval-demo/src/json_dup_keys.rs) 的 `tests` 新增 `serde_default_depth_boundary_matches_max_scan_depth`，把 serde_json 1.0.154 的默认接受边界与 `MAX_SCAN_DEPTH=127` 双向钉住：127 层数组/对象/混合嵌套 parse 成功且 scan Clean，128 层 serde 报 Syntax 类「recursion limit exceeded」且 scan Unscannable；边界处（127 容器）重复键仍报精确 RFC 6901 pointer，128 容器 serde 递归错误先赢、无静默 last-wins 缺口。所有文档从 `MAX_SCAN_DEPTH` 常量构造、不写死深度：serde 升级改默认或单边改常量都会红。这是提案包 SCANNER-BOUNDARY 选项 (a)（实施前置条件无、纯测试），给 §12.3 耦合风险一个机械守卫；不改接受面/digest/shape/caveats。
- **m1-readiness 过期事实刷新（纯文档）**：[M1 实施就绪报告](../../../plans/2026-11-06-m1-implementation-readiness.md) 就地更正过期事实——M0 代码自 60c7b23（2026-11-08）起 tracked（`git ls-files packages` 92 文件）、workspace 4 成员、R0 行/T0/S1/R-01/§10.3/§12 措辞同步，Updated 改 2026-12-19。门禁保持开放：T0/S1 不标完成，tag/run-manifest/golden 仍缺，R-01 仍 high，「T0 未完成前不能把 golden/迁移/性能结论当可复现证据」保留；M0 内部事实（14 模块、161 分母）不动。
- **owner 决策提案包**：产出 [RES-1 owner 决策提案包](../../../plans/2026-12-19-res1-owner-decision-dossier.md)（plan/draft），把 §17.4 剩余 owner 项全部收敛为可逐项签署/退回/改选的提案：标准级 R1-1..R1-17 链接表加代码级详表（含四个代码 gap CG-1..CG-4），每项含实施影响、digest pin 风险、依赖与保守推荐、签署位；breaksDigestPin=true 的 6 项与三个实测陷阱集中列明。提案包不是签署、不是现行规则；签署前 checker 只跑已落地机械子集。本轮不实施任何 owner 政策：warning-only 披露与 `\S` 收紧在提案包 §4 列为候选，待 owner 确认后另行批次。
- **文档收尾**：审计追加 §18（收尾后合并树计数单点，引用 §17.2 基线）；评测器 README 测试清单与根 README workspace 总数句就地更新；checker note 追加机械收尾状态条；提案包 pin 单点指针补 [tests/res1_schema.rs](../../../../packages/orsi-eval-demo/tests/res1_schema.rs) 的 C2 bundle 断言位置（独立验证 minor 修复），§4 候选 2 标已落地。

## 备选

- 按审计最低修法直接实施 cap/severity（如 feedback_exposed → C1）：方向是设计明文，但 cap 维度名、severity、角色范围与例外对是 §10.4 明列的 owner 项，§3.3 矩阵没有新对的行，实施即固化未签政策。否决；收敛进提案包 CG-1..CG-4 待签。
- 同批落地 warning-only 披露（机械子修法）：只增 findings、不发明 cap，但改变 findings 面，且本轮口径限定回归 pin 与事实刷新；提案包 §4 已把它列为待 owner 确认的候选。否决（本轮不实施）。
- 测试写死 127/128 深度：只钉 serde 当前行为，`MAX_SCAN_DEPTH` 单边改动不会红；从常量构造让两个方向的漂移都红。否决。
- 借事实刷新把 m1-readiness 的 T0/S1 标完成：tag/run-manifest/golden 仍缺，门禁不成立。否决；只刷事实、门禁保持开放。

## 后果

- §12.3 耦合风险获得仓内机械守卫：serde 升级改默认深度或单边改 `MAX_SCAN_DEPTH` 会立即红，不再只靠探针实测；接受面零变化，四个硬 pin 逐字节不变（单点证据见审计 §18）。
- 计数：lib 单元测试 +1，package/workspace 总数各 +1；收尾后实测计数与逐文件 breakdown 单点记录在审计 §18，本文不手抄。独立验证 pass-with-notes（43 条只读 CLI 探针、全量回归、四 pin CLI 复验），结论与记账项见审计 §18.3。
- 剩余 owner 项全部有提案去向：提案包待 owner 逐项签署，`valid=true`/C2 仍是机械结论，不是证据认证或 owner 签署；pin 破坏项只能进独立 deliberate bump 批次（提案包 §5）。
- 新登记（本轮机械摸底，code-confirmed）：`orsi-core` 的 `AdapterManifest::load` 对本地 manifest 文件重复键 last-wins（`orsi-cli adapter list/check` 使用），在 eval-demo 重复键保证与 §13.1 入口矩阵之外；hook 它须 owner 裁决扫描器 crate 落点、保证范围与 error 措辞，登记于审计 §18.4，本轮不实施、不在提案包 RES-1 项内。
- m1-readiness 门禁保持开放；m2-foundation note 的 Proposal/Status 张力仍留 owner 在 M2.0 澄清（审计 §17.3）。

## 相关

- [RES-1 owner 决策提案包](../../../plans/2026-12-19-res1-owner-decision-dossier.md)
- [RES-1 机械加固后实施审计（§18 本轮收尾）](../../../research/2026-11-16-res1-mechanical-hardening-verification.md)
- [RES-1 claim envelope 检查器](2026-11-14-res1-check-validator.md)
- [RES-1 机械加固 note](2026-11-16-res1-mechanical-hardening.md)
- [RES-1 跨入口重复键 parity note](2026-12-19-res1-dup-key-parity.md)
- [RES-1 设计草案](../../../plans/2026-11-13-res1-design.md)
- [M1 实施就绪报告](../../../plans/2026-11-06-m1-implementation-readiness.md)
- [json_dup_keys 实现](../../../../packages/orsi-eval-demo/src/json_dup_keys.rs)
- [评测器 README](../../../../packages/orsi-eval-demo/README.md)
