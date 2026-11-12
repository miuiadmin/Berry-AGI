# 新增 `--audit-report`：把 RES-0 claim 证据规则做成只读自检

Status: implemented — 新增只读本地报告的 claim 自检命令，并补齐 v0.1 决策候选与证据规则

## 背景

RES-0 的 C0-C4 判定规则此前只能人工执行：ledger 有 `claim_scope`、`evidence_level`、`measurement_id`，但 `--compare` 只比较 `measurement_id` 与 grade/decision，不检查 anchor 条数、预算匹配、transfer 任务族是否相交、C1 封顶原因或 mechanism 限定。

同时，demo 报告与标准之间存在已知口径差：报告没有 `retention_status`、`c1_reasons`、`claim_cap`、`BudgetContract`、`change_intent` 或 D 级别字段；toy 的 4 条 anchor 仍报 C2/C3 且没有 direction-only 标记；shared/isolated/real 的 C3 阻断项不完全一致。

本轮不修 schema、不改任何 suite 的 grade，只先做两件事：把五个开放问题整理成 owner 待签的 decision package，并提供一个只读命令检查「报告字段是否自洽」。

## 变更

- 新增 `--audit-report <path>`：只读一份本地 JSON 报告，不跑 suite、不调用模型、不联网、不写文件；支持 `res0-demo-summary-2`、`res0-isolated-3`、`res0-shared-4`、`res0-tool-call-3`、`res0-real-suite-2`、`res0-real-1`，未知 schema、缺文件或坏 JSON 退出 1。
- 输出 `res0-claim-audit-1`：`source`、`report_schema`、`entries[{suite, claim_grade, status, reasons}]`、`counts` 与 `caveats`；状态为 `clean`、`mechanism_only`、`insufficient`、`violation`，任一 violation 退出 1，只有 mechanism_only/insufficient 退出 0。
- 判定口径：C4 一律 violation；C3 配 tool/real harness smoke scope 一律 violation（封顶 C1）；C3 的 `mechanism_demo` 记 mechanism_only；C3 声称真实数据时要求 independent verifier、shared change、anchor measured 且至少 5 条冻结且 0 回归、transfer 正增益且任务族不相交、`same_source=false`、无 measurement failure/security event；C2 要求 anchor measured/retained 且 0 回归；C1 有 gain 且小于等于 0 是 violation，没有 gain 字段是 insufficient；`NOT_RUN`/`UNSCORED` 不是 C0，不按低等级处理。
- summary 行额外检查 suite 级 grade 是否等于 `candidates` 中的最强候选，避免聚合行与逐候选行自相矛盾；summary 行的 `claim_scope`/`evidence_level` 必须与 suite 的 canonical 映射一致，空 `suites` 数组是 violation，未知 suite 名是 violation，一致的逐候选 `NOT_RUN` 不再被判 violation。
- 验收修复加固了判定口径：C2 增加 anchor 冻结/measured 条数（排除 measurement failure）/same-code=0/task-level 与 gate 不重叠/independent verifier/same_source=false/matched budget/cost 轴检查；C1 已测 anchor 回归是 violation；C0 不得以 measurement failure 为证据；REJECT 正 gain 必须有 anchor 回归或 security veto 证据，tool scope 的 C2/C3/REJECT 都是 violation；机制 C2/C3 先过显式矛盾检查（anchor 回归、负 gain、候选在 verifier 进程、非独立 verifier、same_source=true 等）再记 mechanism_only，单报告机制 C3 要求非空 `c3_qualifiers`；结构化 attestation 声称签名/外部 attestation 是 violation；tool 的 C2 与 C3 一样在 tool scope 直接 violation。
- 新增 owner 待签的 [RES-0 v0.1 五项决策候选](../../../plans/2026-11-12-res0-v0.1-decisions.md)，并在 [RES-0 标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md) 增加「Claim audit 的证据规则」与「v0.1 决策候选」两节；开放问题标为「建议已提出，待 owner 签署」，标准仍是 `Type: spec` / `Status: draft`，没有任何签署声明。
- `--audit-report` 与任何 suite 模式（含 `--run-all`/`--tool-suite`）、fetch/ledger/compare/history/out 等混用退出 2；缺值退出 2。

## 边界

audit 只检查一份本地报告的字段自洽，不证明报告真实、不重跑模型、不验证测量、不替代外部审计或 attestation；`report_sha256`、`measurement_id`、`run_id`、fixture pin 与 lock file 仍然只是完整性标签。

summary 不携带 gain 字段，因此 summary 里的 C1 行会报 `insufficient` 而不是猜测为 clean；isolated/shared/selection 的 C3 会报 `mechanism_only`，不会写成真实 C3。audit 也不读 toy 的 `res0-demo-1` 顶层数组，因此 toy 的 4 条 anchor 不一致不会被 audit 命中；decision package 已按此更正。

本轮没有修 schema、没有改 toy 的 4 条 anchor、没有统一 `evidence_level` 枚举，也没有解决 `measurement_id` 不含 budget_digest 的问题；这些都记在 decision package 的未决项里。

## 测试

新增 `tests/claim_audit.rs` 54 项，覆盖 summary 与单报告、C4、tool C3/C2、机制 C3 的显式矛盾与 `c3_qualifiers`、机制 C2 的 candidate_runs、C2 的 anchor 冻结/measured 条数/same-code/task overlap/independent verifier/same_source/预算、C1 已测 anchor 回归、C0 全 measurement failure、REJECT 证据、NOT_RUN 行的 attestation 声明、summary scope 改标与空 suites、NOT_RUN/UNSCORED、未知 schema、缺文件、坏 JSON、CLI 冲突与不写文件；工作区测试从 524 增至 578，`cargo test --workspace --offline` 全绿。

## 相关

- [RES-0：RSI 评测标准 v0](../../../plans/2026-11-08-rsi-eval-standard-v0.md)
- [RES-0 v0.1 五项决策候选](../../../plans/2026-11-12-res0-v0.1-decisions.md)
- [基准组合评测研究](../../../research/2026-11-12-benchmark-portfolio-evaluation.md)
- [RSI 评测 demo 笔记](2026-11-08-rsi-eval-demo.md)
