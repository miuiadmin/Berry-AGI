# 新增 `--audit-report`：把 RES-0 claim 证据规则做成只读自检

Status: implemented — 新增只读本地报告的 claim 自检命令，并补齐 v0.1 决策候选与证据规则

## 背景

RES-0 的 C0-C4 判定规则此前只能人工执行：ledger 有 `claim_scope`、`evidence_level`、`measurement_id`，但 `--compare` 只比较 `measurement_id` 与 grade/decision，不检查 anchor 条数、预算匹配、transfer 任务族是否相交、C1 封顶原因或 mechanism 限定。

同时，demo 报告与标准之间存在已知口径差（本轮修复前）：报告没有 `retention_status`、`c1_reasons`、`claim_cap`、`BudgetContract`、`change_intent` 或 D 级别字段；toy 的 4 条 anchor 当时仍报 C2/C3 且没有 direction-only 标记；shared/isolated/real 的 C3 阻断项不完全一致。

首轮不升 schema 版本、不改任何 suite 的 grade，只先做两件事：把五个开放问题整理成 owner 待签的 decision package，并提供一个只读命令检查「报告字段是否自洽」。

## 变更

- 新增 `--audit-report <path>`：只读一份本地 JSON 报告，不跑 suite、不调用模型、不联网、不写文件；支持 `res0-demo-1`（顶层数组，逐候选一条 entry）、`res0-demo-summary-2`、`res0-isolated-3`、`res0-shared-4`、`res0-tool-call-3`、`res0-real-suite-2`、`res0-real-1`，未知 schema、缺文件或坏 JSON 退出 1。
- 输出 `res0-claim-audit-1`：`source`、`report_schema`、`entries[{suite, claim_grade, status, reasons}]`、`counts` 与 `caveats`；状态为 `clean`、`mechanism_only`、`insufficient`、`violation`，任一 violation 退出 1，只有 mechanism_only/insufficient 退出 0。
- 判定口径：C4 一律 violation；C3 配 tool/real harness smoke scope 一律 violation（封顶 C1）；C3 的 `mechanism_demo` 记 mechanism_only；C3 声称真实数据时要求 independent verifier、shared change、anchor measured 且至少 5 条冻结且 0 回归、transfer 正增益且任务族不相交、`same_source=false`、无 measurement failure/security event；C2 要求 anchor measured/retained 且 0 回归；C1 有 gain 且小于等于 0 是 violation，没有 gain 字段是 insufficient；`NOT_RUN`/`UNSCORED` 不是 C0，不按低等级处理。
- summary 行额外检查 suite 级 grade 是否等于 `candidates` 中的最强候选，避免聚合行与逐候选行自相矛盾；summary 行的 `claim_scope`/`evidence_level` 必须与 suite 的 canonical 映射一致，空 `suites` 数组是 violation，未知 suite 名是 violation，一致的逐候选 `NOT_RUN` 不再被判 violation。
- 验收修复加固了判定口径：C2 增加 anchor 冻结/measured 条数（排除 measurement failure）/same-code=0/task-level 与 gate 不重叠/independent verifier/same_source=false/matched budget/cost 轴检查；C1 已测 anchor 回归是 violation；C0 不得以 measurement failure 为证据；REJECT 正 gain 必须有 anchor 回归或 security veto 证据，tool scope 的 C2/C3/REJECT 都是 violation；机制 C2/C3 先过显式矛盾检查（anchor 回归、负 gain、候选在 verifier 进程、非独立 verifier、same_source=true 等）再记 mechanism_only，单报告机制 C3 要求非空 `c3_qualifiers`；结构化 attestation 声称签名/外部 attestation 是 violation；tool 的 C2 与 C3 一样在 tool scope 直接 violation。
- 新增 owner 待签的 [RES-0 v0.1 五项决策候选](../../../plans/2026-11-12-res0-v0.1-decisions.md)，并在 [RES-0 标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md) 增加「Claim audit 的证据规则」与「v0.1 决策候选」两节；开放问题标为「建议已提出，待 owner 签署」，标准仍是 `Type: spec` / `Status: draft`，没有任何签署声明。
- `--audit-report` 与任何 suite 模式（含 `--run-all`/`--tool-suite`）、fetch/ledger/compare/history/out 等混用退出 2；缺值退出 2。
- 后续一致性修复：`res0-demo-1` 顶层数组现在按候选审计，suite 记为 `toy:<candidate_id>`，anchor 条数取 `splits` 的 anchor total；toy 的 C2/C3 一律 `mechanism_only`，reason 写明 synthetic toy、anchor N<5 direction-only、不是生产保留/迁移证据，4 条 anchor 不再被当成 audit 盲区，但也不会写成真实 C2/C3。C3 仍要求 `transfer_gain > 0` 且 `anchor_regressions=[]`；C1/C2/C3 的 gate 增益必须为正；C1 的 `anchor_retained=false` 也是 violation；C4、空数组是 violation，缺字段 insufficient。单项 `res0-demo-1` 对象与顶层数组是两种 shape，错误信息会说明该 schema 只支持顶层数组。
- toy 报告本身也补了 `claim_scope=toy_rule_engine_demo`、`evidence_level=synthetic_mechanism_demo` 与 `anchor_direction_only`（有 anchor split 时 true），原始 `--json` 不再只有裸 C3/C2；`--history` 增加 `evidence` 列，`--compare` 增加 `from_evidence_level`/`to_evidence_level` 与 mechanism 提示，ledger 原有 `synthetic_mechanism_demo` 保持一致。schema 名仍是 `res0-demo-1`/`res0-ledger-compare-1`，这些是向后兼容的自描述字段。
- 同批修正 shared suite 的 C3 口径：移除「no external attestation for verifier independence and provenance flags」这一 `c3_blocker`，并把 synthetic/direction-only anchor 从 `c3_blockers` 移到新增的 `c3_qualifiers`（与 isolated 一致）；`c3_blockers` 补齐 gate 非正、anchor 未测量/回归、transfer 缺失/非正/族重叠、shared_change、`same_source`、非独立 verifier、只读保护、pins、measurement failure 与 security event 等真实阻断项。无外部 attestation 继续写在 `attribution`/`provenance`/`scope` 的边界说明里，shared 仍因候选与 verifier 同进程封顶 C1。
- 同批定义 `evidence_level` 词汇：`synthetic_mechanism_demo` 是 canonical 机制值，`mechanism_demo` 是同一机制层级的别名；真实公开 harness 证据用 `real_public_harness_smoke`。audit 在单报告与 summary 行都接受两种机制写法（summary 按机制层级归一，不按精确字符串比较；工具/真实行改标成机制写法仍是 violation），没有为统一字符串改任何报告 schema。

## 边界

audit 只检查一份本地报告的字段自洽，不证明报告真实、不重跑模型、不验证测量、不替代外部审计或 attestation；`report_sha256`、`measurement_id`、`run_id`、fixture pin 与 lock file 仍然只是完整性标签。

summary 不携带 gain 字段，因此 summary 里的 C1 行会报 `insufficient` 而不是猜测为 clean；isolated/shared/selection 的 C3 会报 `mechanism_only`，不会写成真实 C3。toy 的 `res0-demo-1` 顶层数组现在也会被逐候选审计：4 条 direction-only anchor 记 `mechanism_only` 而不是违规，但 toy C2/C3 不写成生产保留/迁移证据。

toy 报告、ledger、history 与 compare 现在都带机制标记；原始 grade 仍是 toy 规则引擎的 grade，`--audit-report` 负责把它限定为 `mechanism_only`。报告 schema 名称没有升版：`res0-demo-1` 新增自描述字段，`res0-ledger-compare-1` 新增两个 evidence 字段。仍未统一 `evidence_level` 的报告 schema，也没有解决 `measurement_id` 不含 budget_digest 的问题；这些都记在 decision package 的未决项里。

## 测试

新增 `tests/claim_audit.rs` 69 项（首轮 54 项 + 上一轮 8 项 toy 数组覆盖 + 本轮 7 项一致性回归），覆盖 summary 与单报告、`res0-demo-1` 顶层数组（good C3/gate-only C2 为 mechanism_only、harmful REJECT/placebo C0 为 clean、anchor 4<5 direction-only、C3 transfer 非正与 anchor 回归 violation、C1 的 `anchor_retained=false` violation、toy 报告记录/推断 evidence_level、toy 改标成 real harness 是 violation、空数组 violation、缺字段 insufficient、单项对象与顶层数组 shape 错误、非 toy 数组拒绝）、summary 接受 `mechanism_demo` 别名但工具行改标成机制写法仍是 violation、C4、tool C3/C2、机制 C3 的显式矛盾与 `c3_qualifiers`、机制 C2 的 candidate_runs、C2 的 anchor 冻结/measured 条数/same-code/task overlap/independent verifier/same_source/预算、C1 已测 anchor 回归、C0 全 measurement failure、REJECT 证据、NOT_RUN 行的 attestation 声明、summary scope 改标与空 suites、NOT_RUN/UNSCORED、未知 schema、缺文件、坏 JSON、CLI 冲突与不写文件；同批在 `tests/demo.rs` 增加 toy 自描述字段与 shared `c3_blockers`/`c3_qualifiers` 断言，在 `tests/compare.rs` 增加 evidence 字段断言；工作区测试从 587 增至 594，`cargo test --workspace --offline` 全绿。

## 相关

- [RES-0：RSI 评测标准 v0](../../../plans/2026-11-08-rsi-eval-standard-v0.md)
- [RES-0 v0.1 五项决策候选](../../../plans/2026-11-12-res0-v0.1-decisions.md)
- [基准组合评测研究](../../../research/2026-11-12-benchmark-portfolio-evaluation.md)
- [RSI 评测 demo 笔记](2026-11-08-rsi-eval-demo.md)
