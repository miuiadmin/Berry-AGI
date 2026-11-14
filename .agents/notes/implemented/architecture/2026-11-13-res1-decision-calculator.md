# Agent Note: RES-1 决策计算器 `--res1-plan`

Status: implemented — 新增只读 `--res1-plan <path>`，读 `res1-plan-request-2`（仍接受 legacy `res1-plan-request-1`）输出 `res1-plan-2`，把 RES-1 证据报告第 3 节与 P0 协议的零事件上界、exact McNemar、TOST/非劣、Holm、exact 超几何审计上界与 NMB 样本量公式变成可复算的 planning 数值；不实测、不产生 claim、不改变任何 grade

## 背景

RES-1 决策证据已经给出零事件 exact 上界、exact McNemar 最小 discordant 与条件 power、TOST/单侧非劣样本量、Holm `alpha/k` 等公式与数字，但这些数字此前只能手算。owner 在签署 R1-3（anchor 条数与非劣 margin）、R1-6（统计默认值）与 R1-9（transfer/Holm）前，需要一个「当前平台能不能达到这个 claim」的 feasibility check。既有的 `--audit-report` 只检查一份报告的字段自洽，`--stats` 只从既有报告计算样本内统计量，都不能回答「需要多少条 anchor、多少 discordant、多少对样本」。

## Decision

- 新增 `--res1-plan <path>`，只读一份本地 JSON plan request，输出 `res1-plan-2`。输入 schema 为 `res1-plan-request-2`（仍接受 legacy `res1-plan-request-1`）：必填 `endpoint`（`binary`/`continuous`）、`margin_pp`、`discordance`、`delta_pp`、`transfer_edges`、`gate_n`、`anchor_n`、`sealed_enforcement`（`convention`/`partial`/`verified`）与 `platform`（`m2a`/`m2x`）；`alpha` 默认 0.05，`power` 默认 0.8，`sigma_d` 可选。未知字段允许但忽略；缺必填、类型错误、未知 schema/endpoint、范围非法、`binary` 下 `|delta_pp| > 100 * discordance` 都是 typed error。
- 新增三段只读 planning 扩展，全部可选且在缺省时从输出与 request digest 中省略，旧请求行为不变：`audit` 用 `ln_choose` 对数组合数与二分搜索算零发现 exact 超几何上界、`upper_defects`/上界率、`discovery_sample_n` 与固定 n 表；`nmb` 用 `lambda*delta_effect-delta_cost` 与非负 factored variance 算 normal-approx 样本量（`not_positive`/`insufficient` 不上报样本量）；`mcnemar_table` 逐 m 给 exact all-same-direction p、reject threshold、条件 power、最小可检测 delta 与达到 target power 的 `required_discordant_for_power`。审计上界的 `P==alpha` 平局用相对对数容差按 `>=` 通过；NMB variance 用 `(sigma_cost-rho*lambda*sigma_effect)^2 + (1-rho^2)*(lambda*sigma_effect)^2` 避免大数相消，`rho=1` 的合法零方差输入返回 `calculated`/`sample_size=1` 而不是 typed error。
- 输出 `schema_version`、`source`、`request_digest`（规范化 request 的 SHA-256，未知字段与 JSON 格式不影响）、`results` 与 `caveats`。`results` 含 `zero_event`（n=5/6/10/14/20/29/59/100 的单侧与双侧 exact 上界、`anchor_n` 对应上下界、margin 反推 n）、`mcnemar`（仅 binary 端点的 exact 双侧 `p < alpha` 最小全部同向 discordant、reject threshold、按 `m = round(gate_n * ψ)` 与 `π = 0.5 + delta_pp/(200ψ)` 的 exact 条件 power、`underpowered`、最小可检测 delta）、`tost`（normal-approx TOST 与单侧非劣样本量，区分两种检验）、`holm`（`alpha/k`；binary 另给最小 discordant，continuous 为 `alpha_only`）、`ceiling`（平台、sealed 与 anchor 样本共同给出的上限）与 `warnings`。
- exact McNemar 是配对二值检验：continuous 端点的 `mcnemar.status=not_applicable` 且 `min_discordant`/`min_discordant_p` 为 null；`holm` 对 continuous 只报 `alpha/k`（`status=alpha_only`、`p_value_method=preregistered_test`），不把 binary 的 `m` 当成 continuous transfer 的可用样本量。人类的 McNemar 最小值只在 `status=calculated` 时打印。
- `ceiling.max_claim_grade` 是上限，不是 effective grade，也不是认证：`m2a` 封顶 C1/`mechanism_only`；`m2x` 若 `anchor_n` 不足以把零事件单侧 95% 上界压到 `margin_pp` 以下（10pp 需 29、5pp 需 59），封顶 C1/`direction_only` 并发 warning；5–9 条 + 10pp 是 RES-0 决策 2 与 RES-1 设计 §5.2 的冲突点，计算器输出 owner 必须在 A/B/C 中签署的提示，不替 owner 选。`m2x` 在 anchor 足够时按 sealed 与是否计划 transfer 给 C2/C3 上限。`required_before_c2/c3` 补齐设计稿条件（C1 gate 正增益与主效应 CI/MID、anchor ≥5 与上界 ≤ margin、C3 transfer 正增益与任务族 disjoint），并声明是条件清单、非穷举认证。
- `|delta_pp| = 100ψ`（`π=1` 或 `0`）是全部 discordant 同向的退化边界，会输出 boundary warning：条件 power 1.0 不能被读成常规可行性；严格大于仍按不可能组合报错。
- `sigma_d` 是比例尺度 SD（0 到 1，`0.5` 表示 50pp），与 `margin_pp/100` 同尺度；按百分点传会让样本量差约 10^4，README 与 caveat 明写单位。
- `alpha`/`power` 除了在 (0, 1)，还要求 `1 - alpha` 与 `1 - (1 - power)/2` 在 f64 中严格小于 1；否则 normal quantile 无法表示，按 typed error 退出 1，而不是 debug-build panic 或 release NaN。
- `--res1-plan` 只接受一个路径与 `--json`；多出的 positional 参数按用法错误退出 2，不再静默忽略。
- 公式与假设写进模块注释、每次输出的 `caveats` 与评测器 README：Clopper-Pearson 反转 `1 - alpha^(1/n)`（单侧）与 `1 - (alpha/2)^(1/n)`（双侧）；McNemar exact conditional binomial；TOST 与单侧非劣的 normal approximation；Holm。小 n 只给 planning，不是实测，不是 claim，不是 owner 签署，也不是自动 accept/reject。
- `binary` 端点的 `delta_pp` 与 `discordance` 按配对关系 `delta = ψ(2π - 1)` 绑定；请求 `|delta_pp| > 100 * ψ` 时直接报错，因为配对二值结果不可能出现该组合。`delta_pp` 的单位是百分点，`delta_pp=0.2` 是 0.2pp，不是 20pp；20pp 的预期差要写 20，二者在计划文本里必须写清单位，避免把 boundary 的 `π=1` 条件 power 误读成常规可行性。
- `ceiling` 只做上限提示，不认证任何 grade。`platform=m2a` 最高 C1/`mechanism_only`；`m2x` 仍要求 VQ `ADMITTED`（verified G5/G6）、VI2a、`same_source=false`、独立 verifier receipt、frozen measured anchor 且无越过预注册 margin 的回归、budget design match 与 `verification_budget` 覆盖 impact_radius，输出 `calculator_certifies=false`；`sealed_enforcement=convention` 或 `partial` 阻断 C3，`verified` 只是必要条件。
- CLI 上 `--res1-plan` 必须单独使用（只允许 `--json`），与 suite/run-all/ledger/compare/history/out/fetch/audit/stats 等任何其他 flag 混用退出 2，缺值或多出 positional 参数退出 2；文件缺失、坏 JSON、未知 schema/endpoint、缺必填、范围非法（含 alpha/power 太接近 0/1）或 binary 不一致退出 1。命令不写文件、不联网、不调用模型、不新增依赖。
- 新增 `src/res1_plan.rs` 与 `tests/res1_plan.rs`；工作区测试从 638 增至 706（`--res1-plan` 累计新增 68 项：v1 44 + v2 24）。

## 备选

- 把计算塞进 `--stats` 或 `--audit-report`：`--stats` 的输入是既有报告而不是 plan request，`--audit-report` 的职责是字段自洽；混在一起会让两个命令的输入语义与退出码变复杂。否决。
- 用 Python 脚本或外部统计库：项目要求离线、确定性与不加依赖，公式在 Rust 标准库内可完整实现。否决。
- 直接输出 accept/reject 或自动 grade：计算器只有 planning 数字，缺少实验数据、外部证据与 owner 判断；输出只能作为签署前的 feasibility check。否决。
- 对 `binary` 的 `delta_pp`/`discordance` 不做一致性检查、静默截断 `π`：会把不可能的组合算成一个看似可行的 power。否决。

## 后果

- owner 在签署 R1-3/R1-6/R1-9 前可以复算「0/5 上界 45.07%、10pp margin 需 29 条、gate=5 的 exact McNemar 最大 p=0.0625、σ_d=0.5 的 TOST 215 对/单侧非劣 155 对、Holm k=3 的 m=7」等关键数字；计算器不改变任何 grade、ledger 或报告。
- 计算结果仍是 planning：条件 power 不是无条件 power，normal approximation 不带 t 修正，小 n 与 discrete exact power 的非单调性都写在 `caveats`/`warnings` 中；不能把输出当成实测结果或对外 claim。
- `m2a` 的 C1 上限与 `m2x` 的 VQ/VI/预算要求只是提示，不是 calculator 的认证；`sealed_enforcement=verified` 也不自动等于 C3。
- `delta_pp` 的单位与 `binary` 一致性检查会在 plan 文本层面暴露「预期差大于 discordant 率」这类不可能设计，减少把 boundary 条件当成常规可行性的误读。

## 相关

- [RES-1：change-centric RSI/Agent 评测标准（设计草案）](../../../plans/2026-11-13-res1-design.md)
- [RES-1 决策证据：小样本统计、verifier、污染、递归与采用层级](../../../research/2026-11-13-res1-decision-evidence.md)
- [评测器 README（`--res1-plan` 输入输出与示例）](../../../../packages/orsi-eval-demo/README.md)
- [res1_plan 实现](../../../../packages/orsi-eval-demo/src/res1_plan.rs)
- [res1_plan 测试](../../../../packages/orsi-eval-demo/tests/res1_plan.rs)
