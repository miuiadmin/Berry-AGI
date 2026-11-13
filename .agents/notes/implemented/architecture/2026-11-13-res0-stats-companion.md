# Agent Note: RES-0 统计伴随报告 `--stats`

Status: implemented — 新增只读 `--stats <path>`，从既有报告计算 Wilson 95% CI、固定 seed paired bootstrap delta CI 与 exact McNemar p，输出 `res0-stats-1`，不改变任何 suite 的 grade/decision

## 背景

RES-0 的 gain 轴要求 paired delta、per-task、CI、missing 与 coverage，但现有报告只有逐任务结果与 delta，没有 CI 或 McNemar；`--audit-report` 只查 claim 字段是否自洽，`--compare` 只比较 ledger 记录。需要一份只读伴随报告，把已有报告里的 paired outcomes 变成样本内统计量，同时不引入新的 grade 层、不调用模型、不改变任何既有结论。

## Decision

- 新增 `--stats <path>`，只读一份本地 JSON 报告，支持 `res0-demo-1` 顶层数组（逐候选，suite 记为 `toy`）、`res0-real-suite-2`、`res0-shared-4`、`res0-isolated-3`，以及可选的 `res0-tool-call-3`（没有 split，也没有 baseline call，行固定为 `split=all` 且 `baseline_passed=0`，caveat 写明）。其他 schema、`res0-demo-1` 单项对象、缺文件、坏 JSON、空 `cases`/`results`、报告自带 total 与 case 列表不一致（`splits[].total`/pass 计数、tool `candidate.total`/`sample.selected`/`baseline.total`）与不合法字段退出 1；`--stats` 只能单独使用（允许 `--json`），与其他任何 flag 混用退出 2；缺值退出 2（与其他 path flag 的用法错误一致）。
- 每个 suite/候选/相关 split 输出 `n`、`missing`、`baseline_passed`、`candidate_passed`、`delta`（candidate_rate - baseline_rate）、两臂 rate 与 Wilson 95% CI（z=1.959963984540054）、paired delta 的 percentile bootstrap 95% CI（固定 2000 次、固定 seed `0x4F525349` 即 1330795337、无依赖 xorshift64*，报告记录 seed/iterations）、exact McNemar two-sided p（只用 discordant `b`/`c`，`b+c=0` 时 p=1）、`discordant{b,c}` 与 `both_pass`/`both_fail`。所有配对贡献相同 delta（全部同向翻转、全部 concordant 或 n=1）时 `delta_ci` 输出 null，避免 percentile 区间退化成零宽点被读成确定性。
- `measurement_failure`/`UNSCORED`（含顶层 `measurement_failures` 列出的 id）从 `n` 排除并计入 `missing`；missing 不是失败，不记 0；`measurement_failures` 中无法匹配任何 case 的 id 记报告级 `unaccounted_missing` 并附 caveat。demo 的布尔字段兼容 `baseline_passed`/`baseline_pass` 两种拼写。
- 输出 `res0-stats-1` 的 `source`、`report_schema`、`bootstrap_seed`、`bootstrap_iterations`、`entries` 与 `caveats`；`--json` 打印 JSON，否则打印人类表格。不写文件、不联网、不调用模型，不读取或改变任何 suite 的 `claim_grade`/`decision`。
- 统计边界写进 caveats 与文档：Wilson 把同一 split 内的 measured case 当作独立 Bernoulli 试验（shared/isolated 的 `family` 族内相关会使区间偏窄）；bootstrap 只对 paired cases 有放回重采样、是近似，且边界退化时输出 null；两者都只描述样本内不确定性，不是总体估计、不是模型能力/RSI/公共 benchmark 证据，也不做多重比较校正、p-hacking 或自动 accept/reject，报告给出未校正 p 值的 family size 供读者自行校正。stats 不检查 claim 字段是否自洽，也不评估 `same_code_baseline`、`anchor_measured`、`anchor_same_code_cases` 或 anchor underpowered/direction-only 门槛，那是 audit 的职责。

验收后补的加固（同一实现批次）：

- 空 `cases`/`results` 不再当作成功空表，按截断报告退出 1；报告自带 total 与 case 列表不符同样退出 1。
- 所有配对贡献相同的退化 bootstrap 输出 `delta_ci=null`，不再打印 `[1.000,1.000]`/`[0.000,0.000]` 这类零宽点。
- 无法归属的任何 `measurement_failures` id 记 `unaccounted_missing` 并附 caveat。
- `--stats` 缺值改为退出 2；Wilson 边界吸附 0/1；`p<1e-4` 人类表格打印 `<0.0001`。
- 新增 `b=3,c=5` McNemar 与固定 bootstrap golden 向量等回归测试。

## 备选

- 不新增命令，直接把 CI/McNemar 写进各 suite 报告：会改多个报告 schema 与既有确定性输出，且每个 suite 重复实现统计；否决。
- 独立脚本或外部统计依赖（如 scipy/statsmodels）：项目不加依赖且有离线约束，需要确定性复现；否决。
- delta 用正态近似 CI：小样本覆盖差，bootstrap 更贴近 paired structure；否决。
- McNemar 只报正态近似 p：小 discordant 数下不准确；改用 exact binomial。
- 支持 `res0-demo-summary-2`/`res0-real-1`：summary 没有 case 级 paired outcome，real-1 只有单 case；无法在样本内做 CI/McNemar；明确按未知 schema 拒绝。

## 后果

- 报告多一份可归档的 `res0-stats-1`，但它是派生视图：源报告仍是权威，stats 不改变 grade、decision、ledger 或 compare。
- 小样本 CI 很宽、bootstrap 与 Wilson 都只是近似；文档明确不应把区间或 p 值当成接受/拒绝规则，避免把统计伴随物误读为新的门槛。
- tool 支持是结构性的：baseline no-call 使 baseline 恒 0，`split=all` 是占位而不是真实 split；caveat 与文档都写清。
- 新增 44 项 `tests/stats.rs`，工作区测试从 594 增至 638。

## 相关

- [RES-0：RSI 评测标准 v0](../../../plans/2026-11-08-rsi-eval-standard-v0.md)
- [RES-0 v0.1 五项决策候选](../../../plans/2026-11-12-res0-v0.1-decisions.md)
- [评测器 README](../../../../packages/orsi-eval-demo/README.md)
- [stats 实现](../../../../packages/orsi-eval-demo/src/stats.rs)
- [stats 测试](../../../../packages/orsi-eval-demo/tests/stats.rs)