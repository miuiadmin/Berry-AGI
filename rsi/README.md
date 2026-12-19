# RSI

> 给编码 Agent 装上自我改进与编排的一层。
>
> 项目与产品名：RSI ｜ 核心能力：Recursive Self-Improvement + Agent runtime ｜ 工程底座：Harness

## 一句话

RSI 是一个面向编码任务的 Agent runtime 与 RSI 改进层。它既可以自己编排用户任务与多智能体协作，也可以适配 Claude Code、Codex、DSH、Qoder、WorkBuddy 等现有 Agent，把运行轨迹变成可评测、可回滚、可跨 Agent 迁移的 harness 资产。

## 为什么同时做 runtime 与改进层

- 市面上的 Agent 已经很好，RSI 直接复用它们的模型、工具与生态，而不是从零造一个模型或聊天产品。
- 但用户任务需要跨 Agent 编排、状态、workspace 与 handoff，单靠插件层无法控制任务边界与执行语义。
- 经验、技能与评测需要跨 Agent 携带；只有把 runtime 与 RSI 放在同一闭环里，才能让「编排」和「改进」互相验证。
- 现有 Agent 的扩展面（skills、hooks、plugins、MCP、SDK、RPC）仍然重要，用于 Host Adapter 与外部执行器。

## 边界

| 做 | 不做 |
|---|---|
| Agent runtime 与用户任务编排 | 模型训练、权重与推理服务 |
| 多智能体拓扑、状态、workspace、handoff | 修改第三方 Agent 二进制、逆向破解 |
| 可插拔 RSI 层、资产、评测与回滚 | 静默自我修改、无法审计的自动应用 |
| 适配现有 Agent 作为外部执行器 | 把用户锁死在单一 Agent 或单一模型 |

## 当前状态

早期实现（Pre-alpha）：M0 内核骨架已落地，M1 与 M2 尚未开始，规格已起草。代码在 `crates/` 的 Rust workspace：`rsi-core`（事件链、SQLite 投影、CAS、Task/Run/Step/Proposal 状态机、Adapter 客户端）、`rsi-cli`（`init/version/doctor` 与实验性生命周期命令）、`rsi-adapter-fixture`（握手 conformance 夹具）、`rsi-eval-demo`（RES-0 评测标准的玩具评测器，附真实 smoke、synthetic shared-change C3 判定字段演示、可信 runner + 嵌套 worker 的 isolated C3 机制演示、4 候选 grade 判别演示、仓外评测集目录与获取（本地忽略目录 `datasets/`；`--list-datasets` 默认只读仓内嵌的 56 条 `res0-dataset-catalog-1`，含 23 条 direct（2026-11-11 已全部获取；现统一放在本地忽略目录 `datasets/`）；`--fetch-dataset <id> --dataset-dir <dir>` 只获取 `acquisition=direct` 到仓库外或本地忽略目录 `datasets/` 的 `<dir>/<id>/<path>`，逐文件唯一 `.part` + 流式 SHA-256/字节校验后 rename，写 `res0-dataset-manifest-1` 的 `MANIFEST.json`（BFCL category 条目 `bfcl-v3-multiple`/`bfcl-v3-live-simple`/`bfcl-v3-parallel` 另重建 `SHA256SUMS`/`REVISION` sidecar）；仓内目标（`datasets/` 除外）、未知 id、非 direct、哈希或字节不符退出 1，缺值或与 suite/ledger/compare/history/out/fetch-bfcl 混用退出 2；`--fetch-all-datasets --dataset-dir <dir>` 按 catalog 顺序批量获取全部 direct（默认继续并汇总失败，`--fail-fast` 在首个失败处停止；报告 `res0-dataset-fetch-all-1` 记录 requested/attempted/kept/downloaded/failed、实际 `downloaded_bytes` 与磁盘上匹配 pin 的 `total_bytes`，失败条目报告残留的匹配子集）；`--verify-datasets --dataset-dir <dir>` 不写文件、不联网，逐文件流式校验存在/字节/SHA-256（报告 `res0-dataset-verify-1`，条目状态 ok/missing/mismatch/unpinned，路径按精确大小写逐段匹配并拒绝路径符号链接，per-dataset manifest 只作 warning 且不读取非常规或超大文件）；两份报告都记录 catalog 身份（schema/generated_at/sha256 与 embedded/override 来源），两条命令互斥且都必须有 `--dataset-dir`，混用或缺值退出 2，任一条失败或任一非 ok 退出 1；gated/docker/git/blocked 只登记不下载，BFCL v3 simple 仍走 `--fetch-bfcl`）、仓外/本地 BFCL v3 数据获取与 tool-call smoke（`--fetch-bfcl` 按固定 HF revision 与逐文件 SHA-256 下载 simple 两个文件到仓外或本地忽略目录 `datasets/`，写 SHA256SUMS/REVISION sidecar；`--tool-suite --bfcl-category simple|multiple|live-simple|parallel` 默认 simple，multiple 要求每题 2-4 个函数并按 possible_answer 精确命名的期望函数匹配（`matching_scope=expected_function_only`，即官方 one-expected-call 选择语义，distractor 不参与），live-simple 结构与 simple 相同但文件名/pin 不同且不是 sealed，parallel 要求 2-8 个 expected calls、candidate 数相等并按 possible answers 顺序贪心占用（`matching_scope=parallel_no_order_greedy`，官方 no-order greedy 的 derived 实现，不是最大二分匹配），运行时发现 checkout 并拒绝仓内目标（`datasets/` 除外，含 questions/possible_answer/sidecar 子路径与 `possible_answer` 符号链接），已有不同数据文件需 `--force`（sidecar 由命令重建）；tool-suite 的数据目录拒绝仓内路径（`datasets/` 除外），SHA256SUMS 与固定 revision/hash pin 会校验或标注，matcher 按官方 parsed-JSON 语义处理 schema type、standardize_string、dict/list-of-dict per-key values 与 schema-name，非标准 schema type 才回退递归 matcher；`expressible`/`reachable` 是 derived-matcher 术语，不声称官方上限，predictions 字节 digest 入报告；`--tool-suite --ledger` 可写 tool 记录），以及 `--run-all`/`--out` 汇总归档、`--ledger`/`--history` 跨运行留档与 `--compare` 同 suite 跨运行逐项比较（`--run-all` 通过 `--bfcl-data`/`--tool-predictions`/`--tool-sample`/`--tool-seed` 可选纳入 tool suite；未提供时 summary 保留 `tool` 行但 status=not_run、claim_grade/decision=NOT_RUN、case_count=0，NOT_RUN 不是 C0 也不是失败，且不写 ledger；summary 为 `res0-demo-summary-2`，ledger 为 `res0-ledger-4`，每条记录带 claim_scope/evidence_level/measurement_id；`measurement_id` 覆盖测量输入但不含 grade/decision，`--compare` 只比较 measurement_id 相同的记录，tool 的不同 category/dataset 文件字节/dataset revision/predictions/执行器版本/selected ids 标 not comparable，同一测量的 tool C1->C0 才计入 regression；`UNSCORED` 是未测量，不可比时标 not comparable；`--fail-on-regression` 对不可比失败关闭；measurement_id 只是本地测量身份，不是签名））；另有只读本地报告的 `--audit-report` claim 自检（不联网、不写文件，输出 `res0-claim-audit-1`，只检查字段自洽，不证明报告真实、不替代外部审计）；另有只读本地报告的 `--stats <path>` 统计伴随报告（输出 `res0-stats-1`，支持 `res0-demo-1` 顶层数组、`res0-real-suite-2`、`res0-shared-4`、`res0-isolated-3` 与可选的 `res0-tool-call-3`；只给 Wilson 95% CI、固定 seed 2000 次 paired bootstrap delta CI（配对贡献全同时为 null，不退化成零宽确定性）与 exact McNemar p，排除 measurement_failure/UNSCORED 并记 missing、无法归属的 failure id 记 `unaccounted_missing`，空 cases/results 或与报告 total 不一致按截断拒绝，不改变任何 grade/decision，不是新等级或模型能力证据）；另有只读 `--res1-plan <path>` RES-1 决策计算器（输入 `res1-plan-request-2`，仍接受 legacy `res1-plan-request-1`；输出 `res1-plan-2`，计算零事件 one-sided/two-sided exact 上界与 margin 反推 n、exact McNemar 最小 discordant/条件 power、normal-approx TOST 与单侧非劣样本量、Holm `alpha/k` 与 `m2a`/`m2x` ceiling；可选 `audit`/`nmb`/`mcnemar_table` 段分别追加 exact 超几何零缺陷审计上界、净货币收益样本量与 exact McNemar power 表；只做 planning，不是实测、不是 claim、不是 owner 签署，不改变任何 grade/decision，链接见 [评测器 README](crates/rsi-eval-demo/README.md)）；另有只读 `--res1-check <path>` claim envelope 机械检查（读 `res1-claim-1`、输出 `res1-check-1`，检查必填/枚举/日期（含 `claim_id`/`change.case_id` 非空白与 `grant_ref`/`approval_mode`/`verifier_id`/`calibration_id` 身份形状）、lineage/generation、profile/grade cap、split role 与 digest 重叠、budget/verifier/VQ/VI、judge authority（`verifier.judge`/`judge.calibration` 未知键与非对象形状 typed error）、`verifier.jvr` 与 `visibility_receipt_digest` 的 present 非 null 形状门（对象/字符串，内容不读、不进 digest）、顶层 `supersedes` 的非空白字符串形状门（不投影 digest、不拒绝自引用）、`transfer_edges`/`evidence_refs`/`plan_ref` 的 present 形状门（对象数组/非空字符串数组/对象，内容不读、不进 digest）、`defeaters[]`/`re_grade`/`re_assessment` 的 schema 未知键 parse 层闭合与其余 11 个根字段（`evidence_grade`/`standard`/`status`/`prereg_id`/`caveats`/`population`/`context`/`metric`/`horizon`/`scope`/`contamination`）的 present 顶层形状门（对象/字符串/非空字符串/字符串数组，内容不读、不进 digest；`standard`/`status` 的 enum/default/生命周期未签不强制，`contamination` 只做顶层门）、evidence_level、递归 d1/d2、re_grade 单调性与 defeater 结构，以及 opt-in anchor 的 `anchor.not_modeled`/`anchor.provenance_missing`/`anchor.method`/`anchor.underpowered`/`anchor.synthetic`/`anchor.upper_bound` cap；畸形身份、空白或重复 `split_id` 是 parse 层 typed error，不产出报告；重复 JSON 对象键在 parse 前按原始字节扫描拒绝（任意对象层级，key 按 JSON 解码后比较，RFC 6901 pointer 指向后出现的键；坏 JSON、数字范围与递归深度错误仍由 serde 报 Parse），该拒绝自跨入口重复键 parity 批次起覆盖所有 path/CLI JSON 读取入口（`--res1-plan`/`--res1-anchor-manifest`/`--res1-anchor-sim`/`--audit-report`/`--stats`/ledger JSONL 逐行（`--history`/`--compare`）/catalog 覆盖文件/`--predictions`/`--bfcl-data`），共享扫描器在 `src/json_dup_keys.rs`，各入口按其 typed error 形态 exit 1、stdout 空、stderr 带 pointer（ledger 带行号）；`--verify-datasets` 的 MANIFEST 重复键降级 `manifest_warning`/exit 0、`rsi-adapter-fixture` JSON-RPC 协议不变是文档化例外，value-based `*_value` 入口不提供该保证；defeater 只做 structural-only，不改变 grade；不认证证据真实、不替代 owner 签署）；另有只读 `--res1-anchor-manifest <path>` 确定性 anchor manifest 生成器（读 `res1-anchor-frame-1`、输出 `res1-anchor-manifest-1`，生成嵌套 anchor manifest、纯任务集 `task_set_digest`、`selection_digest`、freeze receipt 与 task-ID disjointness；不调用模型、不写仓内数据、不是冻结真实性证明）；另有只读 `--res1-anchor-sim <path>` 确定性 Monte Carlo anchor 阈值校准器（读 `res1-anchor-sim-request-1`、输出 `res1-anchor-sim-1`，按注入的 `independent`/`fixed_k`/`family_clustered`/`single_disaster`/`run_noise` 模型模拟 reject/C1/C2 比例与 exact 上界；新 kind 参数全部未签；只做模拟，不是实测、不是 power proof、不是 owner 签署）；仓库 1098 项测试（含后审计修复、2026-11-17 机械项收尾、收敛修复、重复键、2026-12-19 schema 闭合第三批、根字段形状门补全、跨入口重复键 parity 与机械收尾深度对齐回归）已在 2026-12-19 用 `~/.cargo/bin/cargo test --workspace --offline` 复跑通过（cargo 1.100.0 / rustc 1.100.0）。已定：四层架构（Core、Host Adapter、Distribution Source、Embedding Surface）、首个适配 Claude Code、范围扩展为完整 Agent runtime + RSI、P1 评测先做 10 条任务的方向性结论、架构 v1（事件源内核 + 能力化 runtime + 进程化适配器 + 内建 RSI，P0 顺序 M0 到 M3）。待定：M1/M2 的具体实现、M2x 强制执行、形态组合与评测参数，见 [范围决策笔记](.agents/notes/implemented/architecture/2026-11-01-rsi-scope-decisions.md)、[M0 实现决策](.agents/notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md) 与 [架构 v1](.agents/plans/2026-11-01-rsi-architecture-v1.md)。

## 快速开始

```bash
cargo test --workspace --offline
cargo run -p rsi-cli -- init --home ./.rsi
cargo run -p rsi-cli -- doctor --home ./.rsi
cargo run -p rsi-eval-demo --offline
```

## 文档入口

本项目使用 Curia 2.7 管理文档（采用 create-curia 2.7.4）。放东西之前先读 [Curia 规范](.agents/README.md)，工作区规则见 [AGENTS.md](AGENTS.md)。

- [RSI 立项提案](.agents/plans/2026-10-31-rsi-proposal.md)：v0 定位、目标与范围变更记录（runtime 扩展已取代原始「不做 Agent」假设）。
- [RSI 架构 v1](.agents/plans/2026-11-01-rsi-architecture-v1.md)：事件源内核、能力化 runtime、进程化适配器与内建 RSI。
- [M0 内核实现决策](.agents/notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)：事件链、单事务 append、只读 doctor、CAS、状态机与 Adapter 握手的落地选择。
- [模块总体设计](.agents/plans/rsi-core/design.md)：[rsi-core](.agents/plans/rsi-core/design.md)、[rsi-cli](.agents/plans/rsi-cli/design.md)、[rsi-adapter-fixture](.agents/plans/rsi-adapter-fixture/design.md) 三个已落地模块的契约、不变量与验收。
- [M1 Runtime 实施规格](.agents/plans/2026-11-03-m1-runtime-implementation.md)：事件 v2、schema v2 迁移、Plan/Attempt、Context、Model、Tool、Executor、Replay 与恢复的单 Agent 纵切规格。
- [M1 实施就绪报告](.agents/plans/2026-11-06-m1-implementation-readiness.md)：从 M0 到单 Agent 纵切的 crate/模块图、任务 DAG、关键路径、spike、ADR、gate 分母与风险。
- [M1.0 事件与迁移验证研究](.agents/research/2026-11-07-m1-event-v2-migration-validation.md)：对 ADR-1/2/3/7/12 的代码、规格与外部证据交叉验证；26 条决策、13 类关键缺陷、35 项验证矩阵与签字顺序。
- [M1.0 ADR 包](.agents/plans/2026-11-08-m1-adr-package.md)：把验证结论收敛为 ADR-1/2/3/7/12 的可签文本、12 项 owner 决策与签署记录；未签前为 draft。
- [RES-0 RSI 评测标准](.agents/plans/2026-11-08-rsi-eval-standard-v0.md)：C0-C3 claim grade、dev/gate/anchor/transfer 四 split、五轴报告与影响半径/验证预算；v0 草案。
- [RES-1 owner 决策提案包](.agents/plans/2026-12-19-res1-owner-decision-dossier.md)：RES-1 标准级与代码级未签决策提案（实施影响、digest pin 风险、保守推荐与签署位），供 owner 逐项裁定；不是现行规则、不是签署。
- [RSI 评测数据集现状](.agents/research/2026-11-08-rsi-eval-datasets.md)：DGM/HGM/SIFT/RSIHub/RSIGym/EvoAgentBench 实际用什么、任务量与许可，以及 RES-0 的接入顺序。
- [Agent 评测数据集调研](.agents/research/2026-11-10-agent-eval-datasets.md)：BFCL/API-Bank/AppWorld/Terminal-Bench/OSWorld/WebArena 等 16 个数据集的许可、verifier、离线可运行性与污染审计；推荐 BFCL v3 simple 作 C1 tool-call harness smoke。
- [行业评测集目录与调研](.agents/research/2026-11-11-industry-eval-datasets.md)：56 条评测集目录（direct 23、builtin 1、git 7、docker 8、gated 6、blocked 11），11 条 direct 核心集与 14.8 MB 体积，逐条许可/verifier/离线边界与 gated、docker、超大集的阻塞点。
- [评测集批量获取与校验命令](.agents/notes/implemented/architecture/2026-11-12-dataset-fetch-all-verify.md)：`--fetch-all-datasets` 逐条批量获取全部 direct（默认继续汇总失败、`--fail-fast` 早停；报告区分 kept/downloaded 与实际传输字节，失败条目报告磁盘残留）与 `--verify-datasets` 只读流式校验本地字节/SHA-256（路径精确大小写匹配、拒绝符号链接；manifest 只作 warning），报告 `res0-dataset-fetch-all-1`/`res0-dataset-verify-1` 并记录 catalog 身份。
- [RSI 产品层级契约](.agents/plans/rsi-layer-charter/design.md)：RSI ⊃ Harness ⊃ Adapter × N 的层级、23 条术语（20 条产品专名含评测三项，加取代链、现行态、模块设计文档三条制度词），以及 `crates/`、`references/` 两条目录契约。
- [1:1 采用上游 Curia 载荷](.agents/notes/implemented/process/2026-11-12-upstream-verbatim-adoption.md)：为什么受管文档面完全跟随上游 2.5.0，项目内容如何迁到 charter。
- [RES-0 玩具评测器](crates/rsi-eval-demo/README.md)：12 个确定性任务与 4 个候选补丁，演示 gate 涨了但 anchor 坏了必须拒绝；附 BigCodeBench 单任务 smoke、22 条真实 suite（12 gate + 6 anchor + 4 runner case，split/verifier harness smoke 封顶 C1；candidate 为人工 canonical，非模型能力证据）、14 条 synthetic shared-change suite（同一 candidate 改动跨 gate/anchor/transfer；anchor baseline 与 candidate 不同并含大整数，transfer 使用独立任务族；anchor manifest 与 verifier 只读保护只是局部机制，且候选与 verifier 同进程使 claim 封顶 C1；演示 C3 判定字段，非 benchmark 证据）与 14 条 synthetic isolated suite（可信 runner + 嵌套 worker 进程，expected 由父进程运行时计算、不进 fixture/lock/报告；重复或 candidate-shaped 结果行被拒绝；C3 机制演示，仍受同 UID 本地隔离与方向性合成 anchor 限制）与 4 候选 grade 判别演示（同一个 isolated evaluator 跑 good / gate-only / harmful / placebo，分别得到 C3 / C2 / REJECT / C0；fixture pins 先按 lock 校验，候选作为 `proposal_not_in_lock` 运行；只演示 grade 判别，不做排序、阈值、best-pick 或候选生成，不改变 isolated C3 的 mechanism_demo 定位，也不是模型能力或公共 benchmark 证据）；`--fetch-bfcl` 按固定 HF revision `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda` 与逐文件 SHA-256 把 BFCL v3 simple 两个文件下载到仓外目录，写 `SHA256SUMS`/`REVISION` sidecar，运行时发现 checkout 并拒绝仓内目标（含 `possible_answer` 符号链接），已有不同数据文件需 `--force`（sidecar 由命令重建）；下载的是第三方数据，许可按 HF dataset card 的 Apache-2.0 口径，再分发仍需法务确认，命令本身不是 attestation。`--tool-suite` 读仓外 BFCL v3 simple/multiple/live-simple/parallel 数据与 saved predictions（`--bfcl-category` 选择类别，默认 simple；multiple 只做 `matching_scope=expected_function_only`，parallel 做官方 no-order greedy 的 `parallel_no_order_greedy`），在 Rust 父进程做 derived expected-call 匹配（schema `res0-tool-call-3`，`--bfcl-data` canonicalize 后拒绝仓内路径，`SHA256SUMS` 与所选类别的固定 revision/hash pin 会校验或标注，matcher 按官方 checker 的 parsed-JSON 语义处理 schema type、standardize_string、dict/list-of-dict per-key values 与 schema-name（含 dotted→underscore），非标准 schema type 回退旧递归 matcher；报告同时给 literal round-trip 与 schema-valid 两套 derived oracle，`expressible`/`reachable` 是 derived-matcher 术语而非官方上限，`predictions_sha256` 固定被评分字节，`gain > 0` 才 C1、`gain = 0` 为 C0，anchor/transfer NOT_RUN，gold 不落仓，不是 BFCL accuracy、Agent 能力或 RSI 证据）；`--run-all` 一次跑完全部 suite 并输出 suite / status / cases / claim grade / decision 总表，可通过 `--bfcl-data`/`--tool-predictions`/`--tool-sample`/`--tool-seed` 可选纳入 tool suite；未提供时仍保留 `tool` 行但 status=not_run、claim_grade/decision=NOT_RUN、case_count=0，NOT_RUN 不是 C0 也不是失败，且不写 ledger。`--out` 对任一模式原子写 JSON（summary 为 `res0-demo-summary-2` demo 汇总，不是公共 benchmark、模型能力或 selection policy 证据）；`--ledger` 以 append-only JSONL 追加 `res0-ledger-4` 记录（tool 记录带 claim_scope/evidence_level/measurement_id、category、dataset revision、questions/possible_answer 文件哈希、dataset_pin_verified、predictions_sha256 与 selected ids；`--run-all` 无 tool 写 5 条、有 tool 写 6 条），`--history` 读回表格或 JSON；`--compare` 只比较 `measurement_id` 相同的记录，tool 的不同 category/dataset 文件字节/dataset revision/predictions/执行器版本/selected ids 标 not comparable，同一测量的 tool C1 -> C0 才计入 regression（summary 与记录带本地自报 provenance，记录 crate 版本、fixture 集合与探测到的环境；源码 revision 仅在构建显式注入 `RSI_BUILD_COMMIT` 时有未经验证的声明值，不是签名或外部 attestation；`build_commit` 可能为 `unknown`，`fixture_digest` 只做 fixture 漂移检查；账本是本地 demo 归档，`run_id` 与 `measurement_id` 不是签名、`report_sha256` 不是外部 attestation，不是公共 benchmark 或模型能力证据）。
- [M2 外部宿主与评测实施规格](.agents/plans/2026-11-04-m2-host-eval-implementation.md)：Host Adapter 0.2、typed capability、TraceEvent 归一、30 类对象、10 条 3/5/2 任务池、35/45 运行矩阵、RSI-CANON-1、direction/decision 双字段与 M2/M2x 边界。
- [M3 本地 RSI 闭环实施规格](.agents/plans/2026-11-04-m3-rsi-loop-implementation.md)：FailureCase 到 Diagnosis、Proposal、评测、Attribution、Gate、Apply、Monitor、Consolidate、Rollback 的本地单用户闭环与 M3a/M3b 边界。
- [RSI 架构草案](.agents/plans/2026-10-31-rsi-architecture.md)：v0 改进层内核、适配器契约、RSI 闭环与资产模型；runtime 架构见 v1。
- [RSI 路线图](.agents/plans/2026-10-31-rsi-roadmap.md)：P0 到 P5 的 RSI 与适配器阶段；runtime 阶段待补充。
- [RSI 决策计划](.agents/plans/2026-10-31-rsi-open-decisions.md)：尚未定稿的问题与优先级。
- [Harness² 深度调研](.agents/research/2026-10-31-harness2-survey.md)：最接近 RSI 的已发表方法，及其可复用机制与产品缺口。
- [Agent 工作流与 RSI 生态调研](.agents/research/2026-10-31-agent-workflow-and-rsi-landscape.md)：四篇微信文章与五个项目的核验结论。
- [RSI 深度研究](.agents/research/2026-11-01-rsi-deep-dive.md)：40 个参考仓库上的 RSI 工程骨架、保留规则、记忆与评测协议。
- [RSI 递归之桥评估](.agents/research/2026-11-08-rsi-recursive-bridge.md)：四座桥、可验证性预算与递归度 d；核验文章引用并判定 RSI M3 为 d=0 有界自我改进。
- [多智能体编排与协作深度研究](.agents/research/2026-11-01-multi-agent-orchestration-deep-dive.md)：编排契约、角色分权、裁判隔离、跨 Agent 分发与协作。
- [P0 协议深研](.agents/research/2026-11-01-p0-protocols.md)：评测统计、资产归因、适配器矩阵与 Workflow 契约的候选协议与实验。
- [宿主能力探测与评测仪器化](.agents/research/2026-11-01-host-probe-and-eval-instrumentation.md)：Qoder/WorkBuddy 产品线、五宿主证据等级、canary 与 TaskPool/Eval Runner。
- [CLI 核心与适配器架构研究](.agents/research/2026-11-01-cli-core-adapter-architecture.md)：CLI 控制面、Host Adapter、分发源与产品嵌入面的四层切分。
- [DeepSeek Super-agent 架构与原型调研](.agents/research/2026-11-01-deepseek-super-agent-architecture.md)：五个模块到 dsh-superagent 原型的实现状态、证据审计与 RSI runtime/RSI 候选映射。
- [Super-agent 第二轮证据与复核](.agents/research/2026-11-01-super-agent-evidence-review.md)：前文采集、文章与原型分歧表、能力矩阵、实验数字复算与第一轮逐条复核。
- [长程记忆与上下文管理](.agents/research/2026-11-01-memory-context-deep-dive.md)：三宿主、六个记忆系统与 EverMemBench 的写入、检索、巩固、遗忘与 RSI 候选协议。
- [事件源内核与调度控制面](.agents/research/2026-11-01-kernel-scheduler-control-plane.md)：事件日志、投影、快照、调度、租约、预算、失败分类与恢复的参考实现矩阵与 RSI 候选协议。
- [工具运行时与执行安全](.agents/research/2026-11-02-tool-runtime-security.md)：沙箱、权限、凭据、网络、审批、注入与副作用边界的参考实现矩阵与 RSI 候选协议。
- [Plan 表示与执行语义](.agents/research/2026-11-02-plan-execution-semantics.md)：Step 类型、依赖边、验收、重规划与人工门的参考实现矩阵与 RSI 候选协议。
- [模型网关与模型策略](.agents/research/2026-11-02-model-gateway-routing-cost.md)：模型描述、路由、回退、用量账本与模型策略评测的参考实现矩阵与 RSI 候选协议。
- [记录与重放](.agents/research/2026-11-02-recording-replay-determinism.md)：ReplayBundle、五档重放模式、副作用安全、差异归因与 ReplayContract 的参考实现矩阵与 RSI 候选协议。
- [Workspace、Artifact 与 Handoff](.agents/research/2026-11-02-workspace-artifact-handoff.md)：隔离模型、工作区快照、Artifact 血缘、交接合并与清理的参考实现矩阵与 RSI 候选协议。
- [Host Adapter Protocol 与事件方言](.agents/research/2026-11-02-host-adapter-protocol.md)：五宿主嵌入面、能力协商、事件归一、安装账本与 C0-C4 conformance 的参考实现矩阵与 RSI 0.2 候选协议。
- [控制面与产品表面](.agents/research/2026-11-02-control-plane-surfaces.md)：CLI、daemon、SDK、MCP、流式事件、多客户端、审批与审计导出的参考实现矩阵与 RSI Control Plane v0 候选协议。
- [分发与供应链](.agents/research/2026-11-02-distribution-supply-chain.md)：Bundle、注册源、签名与 provenance、信任分级、安装/升级/回滚/撤销的参考实现矩阵与 RSI Distribution v0 候选协议。
- [存储与数据生命周期](.agents/research/2026-11-02-storage-durability-lifecycle.md)：SQLite schema 迁移、事件归档与快照、CAS GC、备份恢复与加密的参考实现矩阵与 RSI Storage v0 候选协议。
- [RSI 诊断、归因与经验固化](.agents/research/2026-11-03-rsi-diagnosis-attribution.md)：失败分类、证据分级、单变量归因、诊断质量与 Experience 准入的参考实现矩阵与 RSI Diagnosis v0 候选协议。
- [安全与治理](.agents/research/2026-11-03-security-governance.md)：威胁模型、信任边界、注入传播、策略引擎、密钥治理与事件响应的参考实现矩阵与 RSI Security v0 候选协议。
- [MCP 与工具生态](.agents/research/2026-11-03-mcp-tool-ecosystem.md)：协议断代、传输、OAuth/受众、工具/资源注入、服务器分发与网关聚合的参考实现矩阵与 RSI MCP Profile v0 候选协议。
- [多智能体执行](.agents/research/2026-11-03-multi-agent-execution.md)：admission、父子边、上下文隔离、取消树、预算预留、Handoff 验收与 trace conformance 的参考实现矩阵与 RSI Multi-Agent Execution v0 候选协议。
- [编码 Agent 评测与基准设计](.agents/research/2026-11-03-evaluation-benchmark-design.md)：任务池、TaskCard、验证器与 judge、pass@k/pass^k、MDE、污染与 sealed、RSI 实验与迁移的基准矩阵与 Evaluation & Benchmark Protocol v0 候选协议。
- [RSI 机会地图](.agents/research/2026-11-03-rsi-opportunity-map.md)：七路扫描、四个发散镜头与红队回读后的机会矩阵、Top 5 bets、三轨议程、范围对账与 no-go 清单。
- [跨领域机制迁移](.agents/research/2026-11-03-cross-domain-mechanism-transfer.md)：分布式、OS、编译器、HCI、审计、机器人安全、游戏引擎与免疫/经济的机制迁移矩阵、Top 5 真迁移与假类比清单。
- [经验、技能与负迁移](.agents/research/2026-11-03-skill-experience-lifecycle.md)：Skill 与 Experience 双对象、AssetAdmission、检索暴露、负经验、迁移评测、可执行技能治理与 M3/M4 边界。
- [Agent 事故响应与可验证审计](.agents/research/2026-11-03-incident-response-audit.md)：事故分类/检测、containment、ForensicBundle/Custody、离线验签、撤销/回滚、单用户降级与团队最小流程。
- [SRD 与前瞻学习](.agents/research/2026-11-04-srd-prospective-learning.md)：Self-Retrospection Distillation 的事后经验转事前预见、Pitfall/Knowledge 消融、证据等级与 RSI 的 no-go 边界。
- [长时程续跑与压缩](.agents/research/2026-11-05-long-horizon-continuation.md)：Claude/Codex/DSH/pi 的续跑、压缩与副作用矩阵，M1.5 恢复正确性、M1.x-R 候选协议与 20 条任务 failpoint 评测。
- [确定性故障注入与崩溃一致性](.agents/research/2026-11-05-deterministic-fault-injection.md)：FDB/TigerBeetle/Jepsen/Antithesis/SQLite 的故障模型、RSI 的 D0/D1/D2 分层、failpoint 注册表、R2 60/R5 135 矩阵与 oracle。
- [M2x 强制执行研究](.agents/research/2026-11-05-m2x-enforcement-research.md)：Grant 单次消费、四 PEP、SecretBroker、Verified sandbox、network/sealed 的平台矩阵、负例与 M2a/M2x 边界。
- [验证器与 Judge 有效性](.agents/research/2026-11-06-verifier-judge-validity.md)：oracle 空洞、JVR、奖励黑客、污染分类与 judge 校准；VerifierQuality/Contamination/Judge 报告与 M2/M2x 边界。
- [M4 多智能体与 Handoff](.agents/research/2026-11-06-m4-multi-agent-handoff.md)：M4a 拓扑、admission、ContextPacket、CancelTree、BudgetGrant、HandoffAcceptance 与 M4b 跨宿主边界。
- [微信 Agent 语料目录（2026-10-31 批次）](.agents/research/2026-10-31-wechat-corpus-catalog.md)：47 篇文章、42 个项目、26 个已克隆仓库的检索目录。
- [RSI 术语](.agents/plans/rsi-layer-charter/design.md)：RSI、RSI、Harness、Adapter 等产品层级术语的统一叫法；工作区制度术语（家、桥、归档四步等）见 [术语表](.agents/GLOSSARY.md)。
- [参考项目来源](references/SOURCES.md)：四个参考实现的版本、tag 与注意事项。

## 仓库结构

```text
rsi/
├── README.md           # 本文件
├── AGENTS.md           # 工作区规则；CLAUDE.md 是其符号链接
├── Cargo.toml          # Rust workspace
├── .agents/            # 制度与过程：plans / research / notes / skills / archive / tools
├── docs/               # 外部事实、现行标准与知识（standard 带 Version）
├── packages/           # Rust workspace：rsi-core / rsi-cli / rsi-adapter-fixture / rsi-eval-demo
└── references/           # 只读参考实现（钉住版本的源码）
```

## 参考源码

`references/` 钉住了与本机已安装 CLI 版本一致的参考实现（`deepseek-harness-0.2.1-rc.5/`、`pi-1.1.0/`、`codex-0.163.0/`），以及 44 个研究参考（方法论、RSI、记忆、评测、工作流与适配器，完整清单见 [references/SOURCES.md](references/SOURCES.md)），外加指向本机还原源码的软链接 `claude-code-999.0.0-restored`。这些目录只读，不受 Curia 管理；逐篇来源与入库状态见 [微信 Agent 语料目录](.agents/research/2026-10-31-wechat-corpus-catalog.md)。Curia 文档系统的上游 MIT 许可通知见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 文档管理

Curia 的四句口诀决定文档归属：没做的进 `plans/`，做完的进 `research/`，为什么进 `notes/`，过时的翻状态或归档；可复用的干法进 `skills/`，外部事实与现行标准进 `docs/`（现行标准用 `Type: standard`，带 `Version:`）。改动文档后在仓库根运行：

```bash
node .agents/tools/check-docs.mjs              # 报告模式：列发现，不失败
node .agents/tools/check-docs.mjs --health     # 只读诊断：载荷、桥、AGENTS.md 合并态与 docs 标准覆盖
```

提交把关用 `--strict`（读退出码的门禁必须带它），可自挂钩子；两支只读诊断不改文件、正常退出 0，不是门禁。钩子挂法与退出码语义见 [AGENTS.md](AGENTS.md) 规则 8。
