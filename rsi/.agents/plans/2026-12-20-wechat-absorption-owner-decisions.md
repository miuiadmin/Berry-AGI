# 微信文章吸收批 2：schema 与对象字段 owner 决策提案包

Type: plan
Status: draft
Updated: 2026-12-20

一句话说明：把 [微信文章吸收计划](2026-12-20-wechat-absorption-plan.md) 批 2 涉及的预注册、证据包、换尺子、风险红线、执行回执、经验治理与任务契约字段整理为可逐项签署/退回/改选的 owner 提案包；本文不是签署、不是现行规则，未签前不改 schema、checker 或 M3 对象实现。

## 0. 边界与签署方式

- 来源与证据分级见 [微信文章调研](../research/2026-12-20-wechat-workflow-rsi-articles.md)；现行设计见 [RES-1](2026-11-13-res1-design.md)、[M3](2026-11-04-m3-rsi-loop-implementation.md)、[M2](2026-11-04-m2-host-eval-implementation.md)。
- 批 1 已把原则写入 RES-1/M3 文档（[吸收计划](2026-12-20-wechat-absorption-plan.md) §批 1）；本文件只补「若要把原则变成 schema/对象字段，需要 owner 决定什么」。
- 每项给三个签署位：**签署**（采用保守推荐）、**退回**（维持现状并说明理由）、**改选**（写明备选与理由）。没有 Agent 代签，没有默认同意。
- 未签署前：`rsi-eval-demo` 不增加未签字段；`res1-check` 不读取未签字段；M3 的 schema 冻结不改变。

## 1. 决策清单

| ID | 主题 | 涉及对象/文档 | 保守推荐 | 签署位 |
|---|---|---|---|---|
| AD-1 | 预注册内容契约字段 | M2 `PAP` / M3 `ProposalHypothesis` | 新增 PAP 内容字段（见 §2.1），不改变既有分析字段语义 | □签 □退 □改 |
| AD-2 | Gate/Apply 证据包字段 | M3 `GateDecision`/`ApplyRecord` | 新增可引用证据包结构（见 §2.2），保留现有 digest 计算兼容 | □签 □退 □改 |
| AD-3 | 执行回执核验 | M2 `EvalReport` / M3 `GateDecision` | 新增 `execution_receipt_refs`（见 §2.3）；缺失按 `UNSCORED`/`needs_more_evidence` | □签 □退 □改 |
| AD-4 | 换尺子双口径 | M2 `EvalContract`/`EvalReport`、`measurement_id` | 仪器变更必须新 `measurement_id`；需要对比时新增双口径字段（见 §2.4） | □签 □退 □改 |
| AD-5 | 非对称风险红线 | M2 `PAP` / M3 `GateDecision` | 新增红线指标/阈值/结果字段（见 §2.5），独立否决不参与加权 | □签 □退 □改 |
| AD-6 | 经验/知识治理字段 | M3 `ExperienceRecord`/`ExperienceState` | 补充 `as_of`、`conflict_group_ref` 与 scope-limited negative 语义（见 §2.6） | □签 □退 □改 |
| AD-7 | 任务契约字段 | M1 `TaskCard` / Adapter manifest | 增加目标/工具/禁止手段/停止点结构化字段（见 §2.7） | □签 □退 □改 |
| AD-8 | 批 3 范围边界 | 路线/scope-change | 批 3 四项各自单独立项，不合并进 M3（见 §2.8） | □签 □退 □改 |

## 2. 逐项提案

### 2.1 AD-1 预注册内容契约

- **问题**：RES-1 §4.2 与 M3 §4.1 已要求预测改善切片、可观测竞争解释与放弃判据，但 M2 PAP 字段表尚未给出承载字段。
- **保守推荐**：PAP 增加三个可选但推荐必填的内容字段：`expected_improvement_slice`（string 数组或 task-slice 引用数组）、`competing_explanations`（`[{mechanism, observable_falsifier}]` 数组）、`abandonment_criteria`（string 数组）。三者进入 `pap_sha256`；缺项时报告可仍生成，但确认性解释记 `insufficient`（不直接写 REJECT）。
- **风险/影响**：改 PAP schema 会改变 `pap_sha256` 与相关 golden；需新 schema 版本与 fixture 迁移，不能在旧 fixture 上静默加字段。
- **备选**：只写文档不落字段；或放在 `ProposalHypothesis` 而不进 PAP。

### 2.2 AD-2 Gate/Apply 证据包

- **问题**：`N0R4` 的交付证据包（为何改、改哪、验证路径、请求/日志变化、最终状态、未覆盖风险）目前只能散落在 `evidence_refs`/`reason_codes`，无法机械要求完整。
- **保守推荐**：新增 `EvidenceBundle` 引用对象/结构，至少含 `why_change`、`changed_paths`、`verification_path`、`request_log_delta_refs`、`final_state_refs`、`uncovered_risks`；`GateDecision` 与 `ApplyRecord` 引用其 digest。空 `uncovered_risks` 必须显式写 `[]`，缺失字段记 `needs_more_evidence`。
- **风险/影响**：不改既有 `evidence_refs` 语义；新增对象进入 event payload 与 state_digest 版本需 ADR。
- **备选**：只在 M3 文档作为评审 checklist，不进入 schema。

### 2.3 AD-3 执行回执核验

- **问题**：`yeEJO`/`Pc-jb` 强调以平台运行记录核验实际执行，不能只信 Agent 自报；当前 M2 `EvalReport` 没有专门字段绑定执行回执。
- **保守推荐**：在 `EvalReport` 增加 `execution_receipt_refs`（ref 数组），在 `GateDecision` 可引用其 digest；`measurement_failure`/缺 receipt 时不能记 SCORED；缺失按 `UNSCORED`/`needs_more_evidence`，不得按成功。
- **风险/影响**：receipt 的真实性仍不由 checker 证明，只能证明引用存在；需明确 receipt 来源与签名/自证边界。
- **备选**：只把 receipt 放 `reproducibility_bundle`，不进 EvalReport。

### 2.4 AD-4 换尺子双口径

- **问题**：verifier/rubric/judge/runner/image 变更后，旧 `measurement_id` 不可直接比较；当前只有 `measurement_id` 不可比语义，没有双口径报告字段。
- **保守推荐**：新增 `instrument_digest`/`prior_instrument_digest`（或复用 `VQ` digest）与 `dual_scored` 标记；换尺子对比必须产生新的 `measurement_id`，并同时保留新旧口径分数与差异披露。旧 `measurement_id` 不重写。
- **风险/影响**：改动 `measurement_id` 输入会改变 ledger 可比性；需一次性迁移说明与旧记录 not comparable。
- **备选**：只在文档规定换尺子必须重跑，不加字段。

### 2.5 AD-5 非对称风险红线

- **问题**：高置信误判/张冠李戴/越权/不可逆副作用不能被总分平均掩盖；目前 M3 Gate 顺序有安全/回归否决，但没有 PAP 级红线字段。
- **保守推荐**：PAP 增加 `redline_metrics`（`[{metric, threshold, direction, evidence}]`）与报告 `redline_results`；任一红线越界为独立否决，不进入加权；未预注册红线则确认性 claim 记 `needs_more_evidence`。
- **风险/影响**：新增字段不改变现有 grade 算法；但阈值需 owner 按任务类型给出，不能由 Agent 自定。
- **备选**：沿用现有 guardrail 字段，不新增。

### 2.6 AD-6 经验/知识治理

- **问题**：`ExperienceRecord` 已有 `valid_from/to`、`expires_at`、`counterevidence_refs` 与 `ExperienceState` 的 `disputed`，但缺 `as_of` 与显式冲突组引用；否定性结论的局部范围缺少字段。
- **保守推荐**：增加 `as_of`（证据时点）与 `conflict_group_ref`（冲突双保留组）；在 `scope`/`conditions` 中要求写明否定性结论范围（“此文档未披露” vs 全局不存在）。晋升 active 继续人工评审 + 普适性过滤；查询/推理阶段不写回。
- **风险/影响**：`ExperienceRecord` 是内容寻址 payload，改字段需新 revision/迁移；旧记录缺省值需明确。
- **备选**：只在文档规范约定，不改 schema。

### 2.7 AD-7 任务契约

- **问题**：`Wm1` 的“目标/工具/禁止手段/停止点”提示词结构目前没有结构化字段；CUA/高风险工具权限也缺统一 checklist。
- **保守推荐**：`TaskCard`/Adapter manifest 增加 `task_contract`：`goal`、`allowed_tools`、`prohibitions`、`stop_conditions`；高风险工具默认关闭、授权带 scope/duration、工作区最小化。明确不采纳“任务级完全权限”。
- **风险/影响**：影响 TaskCard schema 与 adapter manifest；需 M2 ADR。
- **备选**：只在 skill/template 层约定，不进 schema。

### 2.8 AD-8 批 3 范围边界

- **保守推荐**：durable runtime、Router–Worker 异步委派、Brain–Hands、Knowledge Wiki 构建/查询分离、CUA adapter、多智能体编排分别单独立项（每项 Type: proposal + 独立评估/回滚），不打包进 M3，不在 M3 内先写兼容代码。
- **风险/影响**：保持 M3 本地单用户闭环与已有 M2/M2x 前置；避免提前引入未评估的运行时/多智能体复杂度。

## 3. 签署后的实施顺序（批 2）

1. AD-1/AD-4/AD-5 先进 M2 PAP/EvalContract/EvalReport 的 schema ADR 与 fixture 迁移计划；
2. AD-2/AD-3/AD-6 进 M3 对象与 event payload/state_digest 版本 ADR；
3. AD-7 进 TaskCard/Adapter manifest ADR；
4. 每项落地前先补 negative/fixture 测试，保持旧 digest pin 的兼容或显式 bump 说明。

## 未完成事项

- [ ] 等待 owner 对 AD-1..AD-8 逐项签署/退回/改选。
- [ ] 签署后按 §3 顺序落 schema ADR、fixture 迁移与测试；未签前不改 checker/schema。
