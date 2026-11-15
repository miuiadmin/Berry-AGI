# orsi-eval-demo

RES-0 的最小可执行演示：用 12 个确定性分类任务和 4 个候选补丁，展示「为什么单一分数不够、claim grade 如何拒绝 gate 涨了但 anchor 坏了的改动」；另含真实任务 smoke、22 条真实 suite、14 条 synthetic shared-change suite、14 条可信 runner + 嵌套 worker 的 synthetic isolated suite、把 4 个候选送进同一 isolated evaluator 的 `--selection-suite` 多候选 grade 判别演示，以及仓外评测集目录与获取、按固定 Hugging Face revision 与逐文件 SHA-256 把 BFCL v3 simple 下载到仓外的 `--fetch-bfcl`、读仓外 BFCL v3 simple/multiple/live-simple/parallel 数据与 saved predictions 的 `--tool-suite` tool-call smoke（`--bfcl-category` 选择类别，默认 simple；multiple 为 expected-function-only，parallel 为官方 no-order greedy 的 derived 实现；Rust 父进程 derived expected-call 匹配，数据目录必须在仓外，SHA256SUMS 与固定 revision/hash pin 会校验或标注，按官方 checker 的 parsed-JSON 语义实现 schema type、standardize_string、dict/list-of-dict per-key values 与 schema-name 匹配，报告同时给 literal round-trip 与 schema-valid 两套 derived oracle，`expressible`/`reachable` 只是 derived-matcher 术语，claim 固定最高 C1）。`--list-datasets` 默认只读仓内嵌的 56 条 `res0-dataset-catalog-1` 目录；`--fetch-dataset <id> --dataset-dir <dir>` 只获取 `acquisition=direct` 条目到仓外 `<dir>/<id>/<path>`，逐文件 `.part` + SHA-256/字节校验后 rename，并写 `res0-dataset-manifest-1` 的 `MANIFEST.json`。`--run-all` 一次跑完仓库内全部 suite 并输出总表；外部 BFCL tool suite 通过 `--bfcl-data`、`--tool-predictions`、`--tool-sample`、`--tool-seed` 可选纳入，未提供时 summary 仍保留 `tool` 行，但 status 为 `not_run`、claim_grade 与 decision 为 `NOT_RUN`、case_count 为 0，且不写 ledger 记录。`--out` 把任一模式的 JSON 原子写到文件；`--ledger` 把每次实际运行的 suite 结果追加到 `res0-ledger-4` JSONL；`--history` 读回历史表；`--compare` 只读 ledger，只有 `measurement_id` 相同的记录才做逐项比较。`measurement_id` 标识测量输入（suite、case 集、候选集、fixture/tool 版本；tool 为 category、dataset revision、questions/possible_answer 两个数据文件字节、predictions 字节、selected ids 以及 verifier/schema/scope/evidence/orsi 版本），不含 grade/decision，因此同一测量上的结果变化才可能标记 improved/regressed；不同 category、dataset 文件字节、predictions、dataset revision 或 selected ids 的 tool 记录标 not comparable，不误报 regression。`UNSCORED` 表示未测量而不是低等级；不可比或未测量时标 not comparable 并由 `--fail-on-regression` 失败关闭。`measurement_id` 只是本地测量身份，不是签名或外部 attestation。`--stats <path>` 只读一份既有报告，输出 `res0-stats-1` 统计伴随报告：Wilson 95% CI、固定种子 2000 次 paired bootstrap delta CI（配对贡献全同时为 null，不退化成零宽确定性）与 exact McNemar p，measurement_failure/UNSCORED 排除并记 missing、无法归属的 failure id 记 `unaccounted_missing`，空 cases/results 或与报告 total 不一致按截断拒绝；它不运行 suite、不改任何 grade/decision，也不是新等级或模型证据。`--res1-plan <path>` 只读 `res1-plan-request-2` plan request（仍接受 legacy `res1-plan-request-1`），输出 `res1-plan-2`：zero-event exact 上界与 margin 反推 n、exact McNemar 最小 discordant/条件 power、normal-approx TOST/单侧非劣样本量、Holm `alpha/k` 与平台 ceiling，并按可选的 `audit`（exact 超几何零缺陷上界）、`nmb`（净货币收益样本量）与 `mcnemar_table`（exact McNemar power 表）段追加只读 planning；它只做 planning，不是实测、不是 claim、不是 owner 签署，不跑 suite、不写文件、不联网、不调用模型。`--res1-check <path>` 另只读一份 `res1-claim-1` claim envelope，输出 `res1-check-1` 的机械结构检查、cap 计算、lineage/generation 与 anchor 不可选检查、defeater 结构统计与 re-grade 方向检查；claim 带可选 `anchor` 对象时另做 S2 anchor 阈值检查（`min_anchor_n`/`margin_pp`/`method`/`rule` 等阈值来自 claim，代码不写死 5/10/29/59；无 `anchor` 对象时只给 warning，不改变旧 claim 的 grade）。`--res1-anchor-manifest <path>` 只读一份 `res1-anchor-frame-1` frame，输出 `res1-anchor-manifest-1`：按 family 分组、族内按 `sha256(seed + "\n" + task_id + "\n" + content_sha256)` 升序排序后 round-robin 取样的嵌套 anchor manifest、纯 task set `task_set_digest`、绑定 frame/n 的 `selection_digest`、`freeze_receipt` 与 task-ID 级 disjointness（`checked_digest` 原样转交 frame 声明的目标 split digest）；`--res1-anchor-sim <path>` 另只读一份 `res1-anchor-sim-request-1` request，输出 `res1-anchor-sim-1`：按注入的 `independent`/`fixed_k`/`family_clustered`/`single_disaster`/`run_noise` 模型用确定性 Monte Carlo 给每个 `(n, delta_pp, rule, model)` cell 的 reject/C1/C2 比例、Wilson 区间（`fixed_k` 为退化 `[rate, rate]`）与 exact 上界均值；只做模拟，不是实测、不是 power proof、不是 owner 签署。这些命令都不调用模型、不跑 suite、不写文件、不联网，也不测量或认证任何 claim。

这不是正式 evaluator，不调用模型、不写用户数据；除显式 `--fetch-bfcl`、`--fetch-dataset` 与 `--fetch-all-datasets` 的第三方数据下载外不联网。正式实现按 [M2 外部宿主与评测实施规格](../../.agents/plans/2026-11-04-m2-host-eval-implementation.md) 落到 `orsi-eval`，本 demo 只验证标准本身。

## 运行

```bash
cargo run -p orsi-eval-demo --offline
cargo run -p orsi-eval-demo --offline -- --json
cargo run -p orsi-eval-demo --offline -- --candidate harmful
cargo run -p orsi-eval-demo --offline -- --real
cargo run -p orsi-eval-demo --offline -- --real-suite
cargo run -p orsi-eval-demo --offline -- --shared-suite
cargo run -p orsi-eval-demo --offline -- --isolated-suite
cargo run -p orsi-eval-demo --offline -- --selection-suite
cargo run -p orsi-eval-demo --offline -- --selection-suite --candidate harmful
cargo run -p orsi-eval-demo --offline -- --selection-suite --json
cargo run -p orsi-eval-demo --offline -- --list-datasets
cargo run -p orsi-eval-demo --offline -- --list-datasets --json
cargo run -p orsi-eval-demo --offline -- --fetch-dataset humaneval --dataset-dir /tmp/orsi-datasets
cargo run -p orsi-eval-demo --offline -- --fetch-dataset assistantbench-dev --dataset-dir /tmp/orsi-datasets --json
cargo run -p orsi-eval-demo --offline -- --fetch-dataset humaneval --dataset-dir /tmp/orsi-datasets --force
cargo run -p orsi-eval-demo --offline -- --fetch-all-datasets --dataset-dir /tmp/orsi-datasets
cargo run -p orsi-eval-demo --offline -- --fetch-all-datasets --dataset-dir /tmp/orsi-datasets --json
cargo run -p orsi-eval-demo --offline -- --fetch-all-datasets --dataset-dir /tmp/orsi-datasets --fail-fast
cargo run -p orsi-eval-demo --offline -- --verify-datasets --dataset-dir /tmp/orsi-datasets
cargo run -p orsi-eval-demo --offline -- --verify-datasets --dataset-dir /tmp/orsi-datasets --json
cargo run -p orsi-eval-demo --offline -- --fetch-bfcl /tmp/orsi-bfcl-fetched
cargo run -p orsi-eval-demo --offline -- --fetch-bfcl /tmp/orsi-bfcl-fetched --json
cargo run -p orsi-eval-demo --offline -- --fetch-bfcl /tmp/orsi-bfcl-fetched --force
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /tmp/orsi-bfcl-v3-simple --predictions /tmp/orsi-bfcl-predictions.jsonl --sample 30 --seed 7
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /tmp/orsi-bfcl-v3-simple --predictions /tmp/orsi-bfcl-predictions.jsonl --sample 30 --seed 7 --json
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /Users/80417957/Documents/datasets/orsi-eval/bfcl-v3-multiple --bfcl-category multiple --predictions /tmp/orsi-bfcl-predictions.jsonl --sample 30 --seed 7 --json
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /Users/80417957/Documents/datasets/orsi-eval/bfcl-v3-live-simple --bfcl-category live-simple --predictions /tmp/orsi-bfcl-predictions.jsonl --sample 30 --seed 7 --json
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /Users/80417957/Documents/datasets/orsi-eval/bfcl-v3-parallel --bfcl-category parallel --predictions /tmp/orsi-bfcl-predictions.jsonl --sample 30 --seed 7 --json
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /tmp/orsi-bfcl-v3-simple --predictions /tmp/orsi-bfcl-predictions.jsonl --out /tmp/orsi-tool-report.json
cargo run -p orsi-eval-demo --offline -- --tool-suite --bfcl-data /tmp/orsi-bfcl-v3-simple --predictions /tmp/orsi-bfcl-predictions.jsonl --ledger /tmp/orsi-ledger.jsonl
cargo run -p orsi-eval-demo --offline -- --run-all
cargo run -p orsi-eval-demo --offline -- --run-all --json
cargo run -p orsi-eval-demo --offline -- --run-all --out /tmp/orsi-demo-summary.json
cargo run -p orsi-eval-demo --offline -- --run-all --bfcl-data /tmp/orsi-bfcl-v3-simple --tool-predictions /tmp/orsi-bfcl-predictions.jsonl --tool-sample 30 --tool-seed 7
cargo run -p orsi-eval-demo --offline -- --run-all --bfcl-data /tmp/orsi-bfcl-v3-simple --tool-predictions /tmp/orsi-bfcl-predictions.jsonl --tool-sample 30 --tool-seed 7 --json
cargo run -p orsi-eval-demo --offline -- --run-all --bfcl-data /tmp/orsi-bfcl-v3-simple --tool-predictions /tmp/orsi-bfcl-predictions.jsonl --ledger /tmp/orsi-ledger.jsonl
cargo run -p orsi-eval-demo --offline -- --isolated-suite --out /tmp/orsi-isolated.json
cargo run -p orsi-eval-demo --offline -- --run-all --ledger /tmp/orsi-ledger.jsonl
cargo run -p orsi-eval-demo --offline -- --history /tmp/orsi-ledger.jsonl
cargo run -p orsi-eval-demo --offline -- --history /tmp/orsi-ledger.jsonl --json
cargo run -p orsi-eval-demo --offline -- --compare /tmp/orsi-ledger.jsonl
cargo run -p orsi-eval-demo --offline -- --compare /tmp/orsi-ledger.jsonl --json
cargo run -p orsi-eval-demo --offline -- --compare /tmp/orsi-ledger.jsonl --suite tool
cargo run -p orsi-eval-demo --offline -- --compare /tmp/orsi-ledger.jsonl --from run-1a2b --to run-5e6f
cargo run -p orsi-eval-demo --offline -- --compare /tmp/orsi-ledger.jsonl --fail-on-regression
cargo run -p orsi-eval-demo --offline -- --audit-report /tmp/orsi-demo-summary.json
cargo run -p orsi-eval-demo --offline -- --audit-report /tmp/orsi-isolated.json --json
cargo run -p orsi-eval-demo --offline -- --stats /tmp/orsi-toy.json
cargo run -p orsi-eval-demo --offline -- --stats /tmp/orsi-real.json --json
cargo run -p orsi-eval-demo --offline -- --res1-plan /tmp/res1-plan.json
cargo run -p orsi-eval-demo --offline -- --res1-plan /tmp/res1-plan.json --json
cargo run -p orsi-eval-demo --offline -- --res1-check /tmp/res1-claim.json
cargo run -p orsi-eval-demo --offline -- --res1-check /tmp/res1-claim.json --json
cargo run -p orsi-eval-demo --offline -- --res1-anchor-manifest /tmp/res1-anchor-frame.json
cargo run -p orsi-eval-demo --offline -- --res1-anchor-manifest /tmp/res1-anchor-frame.json --json
cargo run -p orsi-eval-demo --offline -- --res1-anchor-sim /tmp/res1-anchor-sim-request.json
cargo run -p orsi-eval-demo --offline -- --res1-anchor-sim /tmp/res1-anchor-sim-request.json --json
cargo test -p orsi-eval-demo --offline
```

## 输出怎么读

| 候选 | gate | anchor | transfer | grade | 含义 |
|---|---|---|---|---|---|
| `good` | 3/3 | 4/4 | 2/2 | C3 | 修好 gate，保留 anchor，且迁移到新任务族 |
| `gate-only` | 3/3 | 4/4 | 0/2 | C2 | 只在 gate 任务上有效，没有迁移证据 |
| `harmful` | 3/3 | 3/4 | 0/2 | REJECT | gate 涨了，但一个 broad rule 破坏了 auth anchor |
| `placebo` | 2/3 | 4/4 | 0/2 | C0 | 没有 gate 增益，不能声称改进 |

`gate-only` 是 C2 而不是坏结果：标准允许「在匹配预算下修好 gate 且不破坏已有能力」的声明。`harmful` 才是必须拒绝的例子：它说明「gate 涨了」不能推出「改好了」。

toy 的 `--json` 每项 `report` 自带 `claim_scope=toy_rule_engine_demo`、`evidence_level=synthetic_mechanism_demo` 与 `anchor_direction_only`（有 anchor split 时为 true）；表中的 C3/C2 是 toy 规则引擎的原始 grade，`--audit-report` 会把它们记为 `mechanism_only`（4 条 anchor 为 direction-only），不是生产保留/迁移证据。`--ledger` 的 toy 记录同样写 `synthetic_mechanism_demo`，`--history` 的 `evidence` 列与 `--compare` 的 `evidence:` 行会显示它。

## `--run-all` 与 `--out`

`--run-all` 一次跑完 demo 的全部 suite：玩具 evaluator 的 4 个候选（good / gate-only / harmful / placebo）、22 条 real suite、14 条 shared suite、14 条 isolated suite、4 个候选的 selection suite，以及可选的外部 BFCL tool suite；它只调用各 suite 现有 runner 并汇总报告字段，不重新评分、不排序、不改变任何既有 suite 的 grade 与结论。人类输出是一张总表（suite / status / cases / claim grade / decision / 关键 caveat），toy 与 selection 另列每候选的 grade/decision。`--run-all` 总是运行仓库内全部 suite，不接受 `--candidate` / `--selection-candidate`，给出即退出 2；也不接受 `--tool-suite` 的 `--predictions` / `--sample` / `--seed` / `--candidate-authoring` / `--candidate-id`，给出即退出 2。selection 中与 isolated base candidate 逐字节相同的候选若两次评测的 grade/decision 不一致，summary 以 typed error 中止，不写出自相矛盾的结果。

外部 tool suite 通过四个可选参数纳入：`--bfcl-data <dir>`、`--tool-predictions <path>`、`--tool-sample N`（默认 30）、`--tool-seed S`（默认 7）。给出任一 tool 参数时必须同时提供 `--bfcl-data` 与 `--tool-predictions`，缺一个、`--tool-sample 0`、或非整数值退出 2；数据或 predictions 加载/测量失败退出 1，不写 summary 或 ledger。tool suite 先于仓内 suite 测量，因此 tool 测量失败不会丢弃已完成的 toy/real/shared/isolated/selection 结果；它的 summary 行仍固定放在最后。没有任何 tool 参数时 summary 仍包含 `tool` 行，但 `status=not_run`、`claim_grade=NOT_RUN`、`decision=NOT_RUN`、`case_count=0`，caveat 明确 NOT_RUN 不是 C0、不是失败，也不是 Agent/RSI 证据。提供数据时调用既有 `tool_suite::run`，`tool` 行记录 selected count、C1/C0、dataset revision、questions/possible_answer 两个文件的 SHA-256、`predictions_sha256`、`dataset_pin_verified`、`sha256sums_verified`（有 sidecar 时）、`gold_visibility`、`claim_scope=tool_call_correctness_only`、`evidence_level=real_public_harness_smoke`、contamination status 与排序后的 selected ids。

`--out <path>` 对所有模式生效：toy 默认写多候选数组，`--real` / `--shared-suite` / `--isolated-suite` 写单报告对象，`--selection-suite` 写数组，`--run-all` 写 summary。写入采用同目录临时文件 + `fsync` + `rename` 的原子替换，目标文件不会半写；受控写入失败会尽力删除临时文件，进程被强杀（SIGKILL）或断电仍可能留下隐藏的 `.{file_name}.*.tmp`。覆盖已有文件时保留其权限；父目录必须已存在，缺失返回 typed error 且不会自动创建，父路径存在但不是目录时返回 `ParentNotDirectory`；目标路径必须是文件路径，不能是目录。`--json` 仍打印 stdout，`--out` 同时写文件，两者可同用且内容逐字节一致（都带结尾换行）。`--out` 缺值，或重复给出不同路径，退出 2。

summary JSON 的 `schema_version` 为 `res0-demo-summary-2`，字段如下：

- `schema_version`：固定 `res0-demo-summary-2`；
- `generated_at_unix`：`std::time::SystemTime` 的 Unix 秒；时钟不可用时为 `null`；这是唯一预期随运行变化的字段，其余 suite 字段由确定性 suite 结果决定；`provenance` 中的 `python_version` 是运行环境探测值，同一构建、同一机器且解释器不变时稳定，不承诺跨环境确定；
- `provenance`：本地自报元数据，含 `orsi_version`（`CARGO_PKG_VERSION`）、`build_commit`（编译期 `ORSI_BUILD_COMMIT` 的未经验证声明值，构建未设置时为 `"unknown"`，不运行 git、不校验格式或仓库、不记录 dirty 工作树）、`target_os`、`target_arch`、`fixture_digest`（对所有 embedded fixture 按固定顺序做 SHA-256，哈希对象是检出后的 fixture 字节，仓库用 `.gitattributes` 固定 LF）与 `python_version`（与 suite 使用同一个解析后的 `python3` 执行 `--version`，stdout+stderr，探测失败、超时或解释器缺失时为 `null`）。它不是签名、外部 attestation 或供应链 pin：`build_commit=unknown` 与 `python_version=null` 都是合法值，不能据此推断版本或环境；任何人可重建或改源码后重写这些值；`fixture_digest` 只检测 embedded fixture 的内容漂移，不能阻止同时修改 fixture 与代码；
- `notes`：summary 级说明，明确这是 demo 汇总，不是公共 benchmark 或模型能力证据，并写明 tool 行在未运行时是 `NOT_RUN`（不是 C0、不是失败）且不写 ledger 记录；
- `suites[]`：必填 `name`、`status`、`case_count`、`claim_grade`、`decision` 与 `caveats`；`status` 为 `run` 或 `not_run`。可选字段为 `claim_scope`、`evidence_level`、`dataset_revision`、`questions_sha256`、`possible_answer_sha256`、`predictions_sha256`、`dataset_pin_verified`、`dataset_sha256sums_verified`、`gold_visibility`、`contamination_status`、`selected_ids`、`candidates`（toy 与 selection 有，单报告 suite 省略该键；每项含 `candidate_id`、`claim_grade`、`decision`）。`case_count` 是 suite 的 case 数；多候选 suite 的每个候选都跑同一组 case，因此它是每候选 case 数（toy 12、selection 14），不是总执行次数（48、56）；tool 行是 selected 的 case 数，未运行时为 0。toy/selection 的 suite 级 `claim_grade` 与 `decision` 都取自该组手写候选中最强的单个候选，不是 suite 整体结论（selection 的 candidates 里同时有 harmful REJECT 与 placebo C0），逐候选结果以 `candidates` 为准；`caveats` 明确这一点，并覆盖 synthetic/mechanism_demo、real C1、shared C1、isolated C3 mechanism 与 selection 不做 ranking。tool 行运行时 `claim_scope=tool_call_correctness_only`、`evidence_level=real_public_harness_smoke`，并记录两个数据文件的 SHA-256、`predictions_sha256`、`dataset_pin_verified` 与（有 sidecar 时的）`dataset_sha256sums_verified`；它只是单轮 tool-call 正确性，不是 BFCL accuracy、Agent 能力或 RSI 证据；`NOT_RUN` 不是 `C0`，也不代表失败。`evidence_level` 是粗粒度强度层级，不是 suite 身份：real 与 tool 同为 `real_public_harness_smoke`，聚合键应用 `claim_scope` 或 suite 名，`--compare` 也只比较同一 suite 内的记录。

```text
RES-0 demo summary: 6 suites (res0-demo-summary-2)
suite       status    cases  grade  decision  key caveat
toy         run          12     C3    ACCEPT  synthetic/mechanism_demo: ...
real        run          22     C1    ACCEPT  real C1: split/verifier harness smoke only ...
shared      run          14     C1    ACCEPT  shared C1: synthetic shared-change fixture ...
isolated    run          14     C3    ACCEPT  isolated C3 mechanism: ...
selection   run          14     C3    ACCEPT  suite-level claim_grade/decision is the strongest single candidate ...
tool        not_run       0 NOT_RUN   NOT_RUN  tool NOT_RUN: no --bfcl-data/--tool-predictions were supplied; NOT_RUN is not C0 ...
provenance: orsi 0.1.0 (build commit unknown), macos/aarch64, fixture sha256 0123456789abcdef..., python Python 3.x.y
```

summary 只是把各 suite 已报告的结论汇总成可归档 JSON，不改变 `--real-suite` 的 C1、`--shared-suite` 的 C1，也不改变 `--isolated-suite` 的 C3 `mechanism_demo` 定位；它不把 tool 的 `NOT_RUN` 写成 `C0`，也不把 tool `C1/C0` 说成 Agent/RSI 结论。它不是公共 benchmark，不是模型能力证据，也不是 selection policy 证据。归档物带 `provenance`，但它是自报的本地元数据，不是签名或外部 attestation；`generated_at_unix` 仍是唯一预期随运行变化的字段；`provenance` 中的 `python_version` 是环境探测值，同一构建、同一机器且解释器不变时稳定，不承诺跨环境确定。

## `--ledger` 与 `--history`：跨运行留档

`--ledger <path>` 是 append-only 的本地运行账本：每次实际运行按 suite 追加 JSONL 记录，toy 与 selection 各写一条带 `candidates` 数组的记录，real/shared/isolated 各写一条（`candidates` 为空数组）；`--tool-suite --ledger` 写一条 `tool` 记录，`--run-all --ledger` 在无 tool 数据时写 5 条（toy / real / shared / isolated / selection），有 tool 数据时写 6 条（末尾追加 tool）。`tool` 行在 `--run-all` 中为 `not_run` 时不写 ledger 记录：ledger 只记录实际运行，summary（始终 6 行）与 ledger（5 或 6 条）数量因此可能差 1，这是有意的。`real` 同时覆盖 `--real` 单任务 smoke 与 `--real-suite`（case_count 分别为 1 与 22）；两者 suite 名相同但 case_count 不同，`measurement_id` 不同，`--compare` 会标记为 not comparable，而不会把 1 条 case 的运行与 22 条 case 的运行当成同一测量的前后两次。`--ledger` 可与 `--out`、`--json` 同用，但 `--out` 与 `--ledger` 必须指向不同文件：`--out` 原子重写整个目标，`--ledger` 只追加一行，同一路径（含经父目录规范化后相同的路径）退出 2，避免把两种格式写进同一个文件；不同路径时两者互不影响。

每条记录的 `schema_version` 为 `res0-ledger-4`，字段如下：

- `run_id`：`"run-" + sha256(compact report_json + created_at_unix 十进制 + 每条记录唯一的 run_nonce) 的前 16 位十六进制`；`run_nonce` 由纳秒时钟与进程内计数器组成，因此同一报告在同一秒重复或并发运行也会得到不同 id。同一次 `--run-all` 的各条记录各有不同 `run_id`（它是逐记录标识，不是批次标识）；它不是签名或唯一性保证，旧账本或手工改写仍可能出现重复，`--compare` 遇到重复 `run_id` 会以 data error 退出 1；
- `created_at_unix`：写入时的 Unix 秒；
- `suite`：`toy` / `real` / `shared` / `isolated` / `selection` / `tool`；
- `case_count`：该 suite 的 case 数（多候选 suite 是每候选 case 数，不是总执行次数；tool 是 selected case 数）；
- `claim_grade`、`decision`：该 suite 报告的 grade/decision；toy 与 selection 取最强单个候选，与 summary 语义一致，逐候选以 `candidates` 为准。ledger 不写 `NOT_RUN` 行；若手工写入 `NOT_RUN`，`--compare` 会按未知 grade 或未知 decision 拒绝（退出 1），而不是把它排成 `C0` 或当成已测量；
- `claim_scope`、`evidence_level`：该记录能声称的范围与证据等级。tool 记录固定为 `tool_call_correctness_only` 与 `real_public_harness_smoke`；demo suite 分别是 `toy_rule_engine_demo`、`split_verifier_harness_smoke`、`shared_change_claim_demo`、`isolated_process_claim_demo`、`candidate_grade_discrimination_demo`，证据等级为 `synthetic_mechanism_demo`（real 为 `real_public_harness_smoke`）。`synthetic_mechanism_demo` 是 canonical 机制值，`mechanism_demo` 是同一机制层级的别名（isolated/shared 单报告使用），audit 在单报告与 summary 行都接受；真实公开 harness 证据用 `real_public_harness_smoke`。`evidence_level` 是粗粒度强度层级而非 suite 身份，real 与 tool 共用 `real_public_harness_smoke`；聚合键用 `claim_scope` 或 suite 名；
- `measurement_id`：本地测量身份，覆盖测量输入但不覆盖结果。demo suite 为 `sha256(suite, case_count, 排序并去重后的 candidate ids, provenance.fixture_digest, provenance.orsi_version)`；tool 为 `sha256("tool", category, dataset revision, questions 文件 SHA-256, possible_answer 文件 SHA-256, predictions_sha256, tool schema 版本, verifier, claim_scope, evidence_level, provenance.orsi_version, 排序并去重后的 selected ids)`。编码是逐段 `u64` 小端字节长度 + UTF-8 字节，避免分隔符歧义。grade/decision 不在其中，因此同一测量上的 C1 -> C0 可被比较；dataset revision 只是附加标签，两个数据文件哈希才让不同 dataset 字节不可比，revision sidecar 缺失或错误不会再让不同数据共享 measurement；verifier/schema/scope/evidence/orsi 版本让执行器变化可见；matcher/verifier 语义变更必须 bump `res0-tool-call` schema 版本，否则同数据可能共享 measurement_id；`measurement_id` 不是签名，也不是外部 attestation，不防篡改；
- `dataset_revision`、`questions_sha256`、`possible_answer_sha256`、`predictions_sha256`、`dataset_pin_verified`、`dataset_sha256sums_verified`、`selected_ids`：仅 tool 记录携带；`selected_ids` 为排序后的 selected case id，demo suite 省略这些键；
- `candidates[]`：每项含 `id`、`grade`、`decision`；单报告 suite 与 tool 为空数组；
- `provenance`：与 summary 相同的本地自报元数据（`orsi_version`、`build_commit`、`target_os`、`target_arch`、`fixture_digest`、`python_version`）。同一次 `--run-all` 的各条记录复制同一份值；它不是签名或外部 attestation，`build_commit` 可能为 `"unknown"`，`python_version` 可能为 `null`，`fixture_digest` 只做 fixture 漂移检查；`report_sha256` 只覆盖报告 JSON，不含 `provenance`，改写 `provenance` 不会被它发现；
- `report_sha256`：该记录所哈希 JSON 的完整 SHA-256，用于本地比对，不是外部 attestation；哈希对象随模式不同——`--run-all` 是 summary 中该条 `SuiteSummary` 行的 compact JSON，单 suite 模式是完整报告，而 isolated/selection 报告含 PID 与 `wall_ms`，同结果重复运行哈希也不同，因此跨模式或跨运行不可直接比对。

追加语义：文件不存在时创建；每条记录一次写入完整一行加换行并 `sync_all`，用 `OpenOptions::create(true).append(true)` 打开，从不重写或截断既有内容；父目录不存在返回 `ParentMissing` typed error 且不自动创建，父路径不是目录返回 `ParentNotDirectory`，目标路径是目录返回 `NotAFile`。若目标文件非空且最后一个字节不是换行（上一次写入被强杀或失败留下半行），追加前返回 `TruncatedTail` typed error 并退出 1，避免把新记录粘到半行后面；先移走账本或删除最后的残行再追加。新建文件后对父目录做 best-effort fsync（不支持打开目录的平台跳过）。`--run-all` 的 5 或 6 条记录不是批次原子写：进程在写入中途被强杀可能只留下前几条；记录一旦写入只能继续追加，ledger 不提供删除、压缩、锁文件或并发写协调。

`--history <path>` 只读账本，打印 `run_id`（截短显示）、`time`（Unix 秒）、`suite`、`cases`、`grade`、`decision`、`evidence`（记录的 `evidence_level`，例如 `synthetic_mechanism_demo` 或 `real_public_harness_smoke`）、`measurement`（截短显示）、`prov`（provenance 索引）与 `candidates` 表；`tool` 记录会以 `tool` suite 出现，并显示其 `measurement_id` 前 12 位。synthetic mechanism 记录在 `evidence` 列直接可见，无需读者从 grade 自行推断。表尾把记录按完整 `Provenance` 值去重，打印 `provenance[0]`、`provenance[1]`… 摘要行，摘要里的 digest 只截前 16 位但去重键用完整值，所以前 16 位相同的不同 digest 不会被合并；逐记录的完整 provenance 以 `--history --json` 为准。`--history --json` 输出记录数组。解析失败会带 1-based 行号报错并退出 1，不跳过坏行；末尾没有换行的截断行按 `TrailingIncompleteLine` 报错，未知 `schema_version` 同样拒绝。解析只校验 JSONL 语法与 `schema_version`，`suite` / `claim_grade` / `decision` 等语义字段按字符串保留，不做枚举校验；未知字段在 `--history --json` 重新序列化时会被丢弃。`--history` 不能与任何 suite 模式（含 `--candidate` / `--selection-candidate` 与 tool 参数）、`--ledger` 或 `--out` 混用，混用退出 2；`--ledger` / `--history` 缺值退出 2。

边界：ledger 是本地 demo 归档，用于跨运行查看各 suite 的既有结论；`run_id` 不是签名，`measurement_id` 不是签名，`report_sha256` 不是外部 attestation，也没有防篡改链或访问控制。`provenance` 同样是自报元数据：它只记录 crate 版本、fixture 集合与探测到的环境；源码 revision 仅在构建显式注入 `ORSI_BUILD_COMMIT` 时有声明值，且该值未经验证，不能证明记录由该二进制产生，也不防篡改。`res0-ledger-4` 把 `claim_scope`、`evidence_level`、`measurement_id` 作为必填字段；`res0-ledger-1`、`res0-ledger-2` 与 `res0-ledger-3` 旧记录在解析记录体之前按 `UnsupportedSchema` 拒绝，不会静默补默认值（v3 的 tool measurement 不含两个数据文件哈希，不能与新公式混用）。它不是公共 benchmark、模型能力证据或 selection policy 证据；任何有文件写权限的人都可以追加或改写内容。

```text
run_id           time      suite      cases  grade  decision  evidence                       measurement   prov  candidates
run-1a2b3c4d     1762...   toy           12     C3   ACCEPT  synthetic_mechanism_demo      9f1c2a3b4d5e     0  good:C3/ACCEPT, gate-only:C2/ACCEPT, harmful:REJECT/REJECT, placebo:C0/REJECT
run-5e6f7a8b     1762...   real          22     C1   ACCEPT  real_public_harness_smoke     0a1b2c3d4e5f     0  -
run-9c0d1e2f     1762...   shared        14     C1   ACCEPT  synthetic_mechanism_demo      1b2c3d4e5f60     0  -
run-3a4b5c6d     1762...   isolated      14     C3   ACCEPT  synthetic_mechanism_demo      2c3d4e5f6071     0  -
run-7e8f9a0b     1762...   selection     14     C3   ACCEPT  synthetic_mechanism_demo      3d4e5f607182     0  good:C3/ACCEPT, gate-only:C2/ACCEPT, harmful:REJECT/REJECT, placebo:C0/REJECT
run-8f9a0b1c     1762...   tool           5     C1   ACCEPT  real_public_harness_smoke     4e5f60718293     0  -
provenance[0]: orsi 0.1.0 (build commit unknown), macos/aarch64, fixture sha256 0123456789abcdef..., python Python 3.x.y
```

## `--compare`：同一 suite 的跨运行逐项比较

`--compare <path>` 只读 `--ledger` 生成的 JSONL，不写文件、不改账本格式，也不调用任何 suite runner。默认比较账本中每个 suite 最近的一对 `measurement_id` 相同且执行环境可比的记录：以最后一条记录为基准向前找最近一条同 id 且环境可比的记录；找不到时把最后两条记录标为 not comparable，而不是把候选集、测量单位或 tool 输入不同的记录误报成 improved/regressed。某 suite 少于两条时跳过。`--suite <name>` 只比较该 suite，找不到该 suite 或只有一条记录退出 1；`--suite tool` 可单独比较 tool 记录。`--from <run_id>` 与 `--to <run_id>` 用 `run_id` 前缀（至少 4 位）指定两条记录，必须同时给出；两条记录必须不同，且 `--from` 在账本中位于 `--to` 之前、`created_at_unix` 不晚于 `--to`，同一条记录自比较或反向 pair 退出 2；前缀未命中、前缀歧义、重复 `run_id` 或两条记录 suite 不同都退出 1；前缀不足 4 位、只给一个 flag，或 `--suite` 与 `--from`/`--to` 任一记录（不是只与 from）的 suite 矛盾，退出 2。

可比性：只有 `suite` 相同且 `measurement_id` 相同的记录才可比较。demo suite 的 `measurement_id` 覆盖 case_count、候选 id 集合、`provenance.fixture_digest` 与 `provenance.orsi_version`；其中 `fixture_digest` 是整仓 11 个 embedded fixture 的 build 指纹，任一 fixture（即使与该 suite 无关）变化都会让 demo 比较不可比，这是保守的 fail-closed 行为，不会产生假 regression。tool 的 `measurement_id` 覆盖 category（`simple`/`multiple`/`live-simple`）、dataset revision、questions 与 possible_answer 两个文件的 SHA-256、`predictions_sha256`、tool schema/verifier/claim_scope/evidence_level、`provenance.orsi_version` 与排序后的 selected ids。任一不同即 `comparable=false`，`not_comparable` 列出原因；不同的 grade/decision 值记为 `not_comparable`，不产生 improved/regressed。tool 记录不同 category、dataset revision、questions/possible_answer 字节、predictions 或 selected ids 时明确列出对应原因，不把 C1 -> C0 误报为 regression；仅执行器版本变化时 measurement 也不同，比较整体不可比。`build_commit` 差异始终只作 provenance warning（它可能是 `unknown`）；`real`/`shared`/`isolated`/`selection` 这些执行 Python 的 demo suite 还把 target 与两侧都可用且不同的 `python_version` 作为可比性键，任一不同即 `comparable=false`，任一侧 Python 探测缺失时只 warning；`toy` 是纯 Rust，target/python 差异也只作 warning。`report_sha256` 不作为可比性条件（isolated/selection 报告含 PID 与 `wall_ms`，逐字节哈希跨运行本就不同）。候选集不同时 `measurement_id` 不同，整个比较不可比；retained 候选行仍展示原始值，但不再标记 improved/regressed。`case_count` 不同（例如 `--real` 的 1 条与 `--real-suite` 的 22 条）时整个比较不可比，但 `case_count{from,to,delta}` 仍原样报告。

`UNSCORED` 表示未测量，不进入 grade rank，也不低于 `C0`；任一侧 `UNSCORED` 的轴记为 `not_measured`，比较整体不可比，`--fail-on-regression` 不会把这种记录当成 regression-free 而退出 0。

比较语义（仅对可比且已测量的轴）：

- grade rank 为 `C0 < C1 < C2 < C3 < C4`；`REJECT` 不进入这条线性 rank，单独视为最差/特殊：任何 grade -> `REJECT` 都是 regression，`REJECT` -> 任何 grade 都是 improvement，`REJECT` -> `REJECT` 不变。任何 rank 下降（如 C3 -> C2）都是 regression；`C0 -> C1` 按 rank 算 improvement。
- decision 只把 `ACCEPT -> REJECT` 记为 regression、`REJECT -> ACCEPT` 记为 improvement；其他不同值报告为 `changed`，本身不标记 regression。
- suite 级比较 `case_count`、`claim_grade` 与 `decision`；`case_count` 变化只报告，同时使比较不可比。
- `candidates` 按 `id` 比较：两侧都有记 `retained`，只在 from 有记 `removed`，只在 to 有记 `added`；added/removed 只作信息，不单独标记 regression。候选集不同使 `measurement_id` 不同、整个比较不可比；只有在 `measurement_id` 相同时（候选集相同），retained 候选的 grade 下降或 decision `ACCEPT -> REJECT` 才计入 regression。
- `Comparison.regression` 为 true 当且仅当可比且已测量的轴出现 grade 下降或 `ACCEPT -> REJECT`；tool 记录只有在 category、dataset revision、两个数据文件哈希、predictions、selected ids 与执行器版本都相同（即 `measurement_id` 相同）时，C1 -> C0 才计入 regression。这里的 regression 只指两条可比 ledger 记录的字段变化，不是候选质量回归，也不是模型能力或统计显著性结论。`regressions` 列出逐条原因；`comparable` 与 `not_comparable` 单独报告不可比原因；回归与不可比是两个维度，不可比不会被说成“无 regression”。

人类输出表列为 suite / from / to / cases / grade change / decision change / regressions，候选 diff 以缩进行列出；不可比时另起一行 `not comparable: ...`，`measurement_id` 不同时打印 `measurement: ... (different)`，provenance 有差异时打印 `provenance:` 行，任一侧是 mechanism 证据时另起一行 `evidence: ...` 并标注这是机制演示、`--audit-report` 会把 C2/C3 记为 `mechanism_only`，retained 候选行同时打印 grade 与 decision 两个方向（例如 `(grade: unchanged, decision: regressed)`）。`--json` 输出 `{"schema_version":"res0-ledger-compare-1","comparisons":[...]}`，每个 comparison 含 `suite`、`from_run_id`、`to_run_id`、`from_measurement_id`、`to_measurement_id`、`from_evidence_level`、`to_evidence_level`、`from_created_at_unix`、`to_created_at_unix`、`case_count{from,to,delta}`、`claim_grade{from,to,direction}`、`decision{from,to,direction}`、`candidates[]{id,status,from_grade,from_decision,to_grade,to_decision,grade,decision}`、`provenance{from_fixture_digest,to_fixture_digest,from_orsi_version,to_orsi_version,from_build_commit,to_build_commit,from_target,to_target,from_python_version,to_python_version,warnings}`、`comparable`、`not_comparable`、`regression` 与 `regressions`。

退出码：比较成功 0（有 regression 或有 not comparable 也仍是 0）；`--fail-on-regression` 保留原名，但语义是 ledger 记录的 grade/decision 字段变化与可比性检查（不是候选质量检验）：在存在 regression **或任一 not comparable** 时打印结果后退出 1（fail closed：未测量、候选集变化、case_count 不同、fixture 漂移或 tool 输入不同都不会被当成“无回归”）；无 regression 且全部可比仍退出 0；ledger 解析失败、记录找不到、前缀歧义、重复 `run_id`、suite 记录时间顺序非降违反、`--from`/`--to` 跨 suite、未知 `claim_grade` 或未知 `decision`（含 added/removed/retained 候选与手工写入的 `NOT_RUN`）、无可比较 suite 或指定 suite 记录不足退出 1；缺值、只给 `--from`/`--to` 之一、前缀不足 4 位、`--suite` 与 from/to 任一记录不符、from 与 to 相同或 from 晚于 to（文件位置或 `created_at_unix`）、`--compare` 与任何 suite 模式（含 `--candidate` / `--selection-candidate` 与 tool 参数）或 `--ledger` / `--history` / `--out` 混用、以及 `--suite` / `--from` / `--to` / `--fail-on-regression` 脱离 `--compare` 使用，退出 2。

边界：`--compare` 只做逐项 diff，不引入总分、排名、加权、阈值或自动选优，也不产生候选；它不改变任何 suite 的 grade。ledger 记录可能来自 synthetic、real 或 tool suite；`measurement_id` 不同的记录不可比，包括不同 suite、不同 `case_count`、不同候选集、不同 `fixture_digest`、不同 `orsi_version`，以及 tool 的不同 category、dataset revision、两个数据文件字节、predictions、selected ids 或执行器版本；执行 Python 的 demo suite 另在 target 不同或两侧已知 `python_version` 不同时不可比。`measurement_id` 只是本地测量身份，不是签名；比较也不等于候选质量或模型能力结论。默认模式与 `--suite` 模式要求同一 suite 的记录按 `created_at_unix` 非降顺序追加，否则以 data error 拒绝按“最后两条”比较（可用显式 `--from`/`--to` 选择）。

```text
suite      from         to           cases        grade change           decision change             regressions
toy        run-1a2b3c4d run-5e6f7a8b 12 -> 12     C3 -> C2 (regressed)   ACCEPT -> ACCEPT (unchanged) suite claim_grade C3 -> C2
  candidate good: C3/ACCEPT -> C2/ACCEPT (grade: regressed, decision: unchanged)
real       run-2b3c4d5e run-6f7a8b9c 1 -> 22      C1 -> C1 (unchanged)   ACCEPT -> ACCEPT (unchanged) -
  not comparable: case_count differs (1 -> 22); the case set changed
selection  run-3c4d5e6f run-7a8b9c0d 14 -> 14     C3 -> C3 (unchanged)   ACCEPT -> ACCEPT (unchanged) -
  not comparable: candidate set differs (from: [good, old], to: [good, new]); the suite-level strongest grade is not comparable
  candidate good: C3/ACCEPT -> C3/ACCEPT (grade: unchanged, decision: unchanged)
  candidate old: removed C1/ACCEPT
  candidate new: added C0/REJECT
item-by-item diff only: no total score, ranking, weighting, or automatic candidate selection; records from different suites or with different case sets, candidate sets, fixture digests or tool versions are not comparable, and UNSCORED means not measured
```

## `--audit-report`：本地报告的 claim 自检（只读）

`--audit-report <path>` 只读一份本地 JSON 报告，不跑 suite、不调用模型、不联网、不写文件。支持 `res0-demo-1`（玩具 evaluator 的顶层数组：每个候选一条 entry，suite 记为 `toy:<candidate_id>`；报告自带 `claim_scope`/`evidence_level`/`anchor_direction_only` 时使用记录值，缺 `evidence_level` 时按 `synthetic_mechanism_demo` 推断；anchor 条数从 `splits` 的 anchor total 读取，少于 5 条或 `anchor_direction_only=true` 视为 direction-only；单项对象不是合法输入，错误信息会说明它只支持顶层数组）、`res0-demo-summary-2`（逐 suite 行检查，包括 suite 行 grade 是否等于 `candidates` 中的最强候选）、`res0-isolated-3`、`res0-shared-4`、`res0-tool-call-3`、`res0-real-suite-2`、`res0-real-1`；其他 schema 退出 1。输出 `res0-claim-audit-1`：`source`、`report_schema`、`entries[{suite, claim_grade, status, reasons}]`、`counts{clean, mechanism_only, insufficient, violation, total}` 与 `caveats`；`--json` 输出 JSON，否则打印 suite/grade/status/reasons 表与 counts。

`evidence_level` 的 canonical 值：机制层写 `synthetic_mechanism_demo`，`mechanism_demo` 是同一机制层级的别名（isolated/shared 单报告用后者）；真实公开 harness 证据写 `real_public_harness_smoke`。audit 在单报告与 summary 行都同时接受两种机制写法：summary 行按机制层级归一，不按精确字符串比较；工具/真实行改标成机制写法仍是 violation。本轮不为统一字符串改任何报告 schema。

toy 数组的判定：C2/C3 一律 `mechanism_only`，reason 写明 synthetic toy、anchor N<5 direction-only、不是生产保留/迁移证据，不会写成真实 C2/C3；4 条 anchor 不判违规（机制演示允许 direction-only）。但显式矛盾仍是 violation：C3 的 `transfer_gain <= 0` 或 `anchor_regressions` 非空、C1/C2/C3 的 gate 增益非正、C0/C1 的 decision 不符、C1 的 `anchor_retained=false` 或 anchor 回归、toy 报告把 `evidence_level` 写成非机制写法或把 `claim_scope` 改标成别的 suite；C4 是 violation，空数组是 violation，缺 `gate_gain`/`claim_grade`/`splits` 等字段记 insufficient 而不猜测。

四种 status：

- `clean`：claim 字段与报告内证据自洽，且该 schema 的文档 scope 支持这个 grade。
- `mechanism_only`：C2/C3 由 `mechanism_demo` 或 `synthetic_mechanism_demo` 支撑（两者是同一机制层级的别名；toy/shared/isolated/selection 的合成本地证据）；只证明判定机制，不是生产保留/迁移证据，也不是 violation。toy 数组的 C2/C3 一律记 `mechanism_only`：synthetic toy、anchor 只有 4 条 direction-only，不写成真实 C2/C3。机制报告若显式矛盾（anchor 回归、负 gain、候选在 verifier 进程内、非独立 verifier、`same_source=true` 等）仍是 violation；单报告 mechanism C3 还必须带非空 `c3_qualifiers`，否则 insufficient。
- `insufficient`：报告缺某条必填证据字段，audit 无法核对；不按失败处理。
- `violation`：报告显式违反 RES-0，例如 v0.1 声称 C4、C2/C3/REJECT 配 `tool_call_correctness_only`、C3 配 `real_public_harness_smoke`、anchor 未测量/未冻结/回归/same-code/条数不足、gate/anchor task 重叠、C1 的 gain 小于等于 0、C1 已测 anchor 回归、measurement failure 写成 C0、正 gain 的 REJECT 无拒绝证据、结构化 attestation 声称外部签名、summary 行把 scope/evidence 改标成别的 suite 等。

判定要点：C4 一律 violation；`tool_call_correctness_only` scope 只允许 C1/C0，C2/C3/REJECT 都是 violation；C3 配 `real_public_harness_smoke` 一律 violation（harness smoke 封顶 C1）；C3 的机制演示记 `mechanism_only`，但要先过显式矛盾检查，并带非空 `c3_qualifiers`；C3 声称真实数据时要求 independent verifier、shared change、anchor measured 且至少 5 条 measured 且冻结且 0 回归、task-level 与 gate 不相交、transfer gain 大于 0 且任务族不相交、`same_source=false`、`verifier_execution=separate_process`、pins verified、无 measurement failure/security event；C2 要求 anchor measured/retained/0 回归、anchor 冻结且至少 5 条 measured、same-code=0、task-level 不重叠、`independent_verifier=true`、`same_source=false` 与 matched budget/cost 轴；C1 有 gain 字段且小于等于 0 是 violation，没有 gain 字段是 insufficient，已测 anchor 回归是 violation；C0 以 measurement failure 为证据是 violation；`REJECT` 正 gain 需要 anchor 回归或 security veto 证据；`NOT_RUN`/`UNSCORED` 不是 C0，不按低等级处理；summary 行的 `claim_scope`/`evidence_level` 必须与 suite canonical 映射一致，空 `suites` 是 violation。字段缺失统一记 insufficient，不硬判。

退出码：无 violation 退出 0（只有 `mechanism_only`/`insufficient` 也退出 0）；任一 violation 退出 1；文件缺失、JSON 无效或未知 schema 退出 1；缺值、与任何 suite 模式（含 `--run-all`/`--tool-suite`）或 fetch/ledger/compare/history/out 等混用退出 2。

边界：audit 只检查一份本地报告的字段自洽，不证明报告真实、不重跑模型、不验证测量、不替代外部审计或 attestation；本地 `report_sha256`、`measurement_id`、`run_id`、fixture pin 与 lock file 都不是签名。结构化 `attestation` 字段只接受 `none`/`local_process_isolation` 等本地值，声称签名或外部 attestation 是 violation；自由文本 `caveats` 里的此类措辞不做机械判定。summary 行不含 gain 字段时，C1 行会报 `insufficient` 而不是猜测为 clean。

## `--stats`：只读统计伴随报告（不是新 grade）

`--stats <path>` 只读一份本地 JSON 报告，计算样本内统计量并输出 `res0-stats-1`；它不运行 suite、不调用模型、不联网、不写文件，也不读取或改写任何 suite 的 `claim_grade`/`decision`。它是 [RES-0 标准](../../.agents/plans/2026-11-08-rsi-eval-standard-v0.md) 中 gain/retention/transfer 轴的统计伴随物，不是新等级、不是决策层、不是模型能力或公共 benchmark 证据。

支持 `res0-demo-1`（顶层数组，逐候选一条 entry，suite 记为 `toy`）、`res0-real-suite-2`（`real`）、`res0-shared-4`（`shared`）、`res0-isolated-3`（`isolated`），以及可选的 `res0-tool-call-3`（`tool`）。tool 报告没有 split，也没有 baseline call，因此其行固定为 `split=all` 且 `baseline_passed=0`。`res0-real-1`、`res0-demo-summary-2` 与其他 schema 视为未知 schema；`res0-demo-1` 只能是顶层数组，单项对象会给出 shape 错误。空 `cases`/`results` 按截断报告拒绝（退出 1，与空顶层 toy 数组一致）；报告自带的总数也参与校验：`splits[].total`/`baseline_passed`/`candidate_passed` 必须与 `cases` 实际 measured 结果一致（`splits.total` 与各 suite 实现一致，按 measured 计数、不含 measurement failure），tool 的 `candidate.total`/`sample.selected`/`baseline.total` 必须等于 `results` 条数；不一致即退出 1，避免截断报告静默少算 `n`。

每个 suite/候选/相关 split（dev/gate/anchor/transfer；tool 为 all）输出：`n`（measured case 数）、`missing`、`baseline_passed`、`candidate_passed`、`delta`（candidate_rate - baseline_rate）、`baseline_rate`、`candidate_rate`、`baseline_ci`、`candidate_ci`、`delta_ci`、`mcnemar_p`、`discordant{b,c}`、`both_pass`、`both_fail`。`baseline_passed`/`candidate_passed` 是 measured case 上的通过数，分母是 `n` 而不是 `n+missing`。cases 中的 `measurement_failure`/`UNSCORED`（含顶层 `measurement_failures` 列出的 id）从 `n` 排除并计入 `missing`；missing 不是失败，不按 0 分计入。`measurement_failures` 中无法匹配任何 case 的 id 不能归入某个 split，记在报告级 `unaccounted_missing` 并附 caveat，而不是静默丢弃。

统计口径：Wilson score interval 固定 `z=1.959963984540054`；paired delta 的 95% interval 用对 paired cases 有放回重采样的 percentile bootstrap，固定 2000 次、固定 seed（报告中记录 `bootstrap_seed`/`bootstrap_iterations`，当前为 `0x4F525349`，即 1330795337），PRNG 是无依赖 xorshift64*，因此同输入重复运行逐位一致；McNemar 用 exact two-sided，只取 discordant `b`/`c`，`b+c=0` 时 p=1。Wilson 把同一 split 内的 measured case 当作独立 Bernoulli 试验，bootstrap 只对 paired cases 重采样；两者都只描述样本内不确定性：小样本的 Wilson CI 天然很宽，bootstrap 只是近似，不是总体估计、不是模型能力或 RSI 证据。percentile bootstrap 在边界会退化：当所有配对贡献相同 delta（全部同向翻转、全部 concordant 或 n=1）时区间会收成零宽点，因此实现直接输出 `delta_ci=null`（表格显示 `-`），不把 `[d,d]` 当成确定性。shared/isolated 的 case 按 `family` 分组，Wilson 与 bootstrap 都未建模族内相关性，区间可能偏窄。表格对 `p<1e-4` 打印 `<0.0001`，Wilson 边界在 1e-12 内吸附到精确 0/1。stats 不评估 claim qualifier（`same_code_baseline`、`anchor_measured`、`anchor_same_code_cases`）或 anchor 的 underpowered/direction-only 门槛，也不做多重比较校正；报告给出 family size，读者可自行 Bonferroni/Holm，且不做 p-hacking 或自动 accept/reject。

退出码：文件缺失、坏 JSON、未知 schema 或报告字段不合法（含空 `cases`/`results`、与 `splits`/候选 total 不一致）退出 1；缺值退出 2（与其他 path flag 的用法错误一致）；`--stats` 必须单独使用（只允许 `--json` 同伴），与 suite/run-all/ledger/compare/history/out/fetch/audit 等任何其他 flag 混用退出 2。输出不写文件；`--json` 打印 `res0-stats-1`，否则打印 suite/candidate/split/n/missing/base pass/cand pass/delta/CI/McNemar p/b/c 表与 caveats。

```text
RES-0 stats: /tmp/orsi-real.json (res0-real-suite-2)
bootstrap: 2000 paired resamples, seed 1330795337 (deterministic)

suite      candidate  split       n missing base pass cand pass    delta baseline 95% CI    candidate 95% CI   delta 95% CI        McNemar p    b    c
real       -          gate       12       0      0/12     12/12   +1.000 [0.000, 0.242]     [0.758, 1.000]     -                      0.0005    0   12
real       -          anchor      6       0       6/6       6/6   +0.000 [0.610, 1.000]     [0.610, 1.000]     -                      1.0000    0    0
real       -          transfer    4       0       0/4       4/4   +1.000 [0.000, 0.490]     [0.510, 1.000]     -                      0.1250    0    4
```

边界：stats 只是对既有报告的派生视图，不检查 claim 字段是否自洽（那是 `--audit-report` 的职责），不改变报告、ledger 或任何 grade；`delta_ci` 与 `mcnemar_p` 不构成接受/拒绝规则。CI 横跨 0 或 p 值大小都不自动推出结论；判断仍按 RES-0 的顺序否决与 grade 规则执行。

## `--res1-plan`：RES-1 决策计算器（只读 planning）

`--res1-plan <path>` 只读一份本地 JSON plan request，按 [RES-1 决策证据](../../.agents/research/2026-11-13-res1-decision-evidence.md) 第 3 节的公式计算零事件 exact 上界、exact McNemar 最小 discordant 与条件 power、TOST/单侧非劣样本量、Holm family 阈值与当前平台 ceiling，输出 `res1-plan-2`。三个可选段 `audit`/`nmb`/`mcnemar_table` 分别追加 exact 超几何零缺陷审计上界、净货币收益样本量与 exact McNemar power 表；不提供这些段时输出与 `res1-plan-1` 的既有字段一致（新字段缺省即省略）。它不跑 suite、不调用模型、不联网、不写文件，也不做 accept/reject；它只做 feasibility check，不是实测、不是 claim、不是 owner 签署，不能替代 [RES-1 设计](../../.agents/plans/2026-11-13-res1-design.md) 或 owner 决策。

输入 schema 为 `res1-plan-request-2`（仍接受 legacy `res1-plan-request-1`）。必填 `endpoint`（`binary`/`continuous`）、`margin_pp`（anchor 非劣 margin，百分点，开区间 (0, 100)）、`discordance`（配对 discordant 率 ψ，0 到 1）、`delta_pp`（预期 pass-rate 差或连续差，百分点，-100 到 100）、`transfer_edges`（非负整数）、`gate_n`（1 到 100000 的整数）、`anchor_n`（0 到 100000 的整数）、`sealed_enforcement`（`convention`/`partial`/`verified`）与 `platform`（`m2a`/`m2x`）；`alpha` 默认 0.05，`power` 默认 0.8，`sigma_d` 可选；可选对象段 `audit`、`nmb`、`mcnemar_table` 见下文。单位必须分清：`margin_pp`、`delta_pp`、`tolerable_rate_pp` 与零事件上界是百分点；`discordance`、`sigma_d`、`delta_effect` 与 `sigma_effect` 是 0 到 1 的比例，`sigma_d` 表示配对差的总体 SD（比例尺度），`sigma_d=0.5` 是 50pp 的 SD，不是 0.5pp；代码把 `margin_pp` 除以 100 后与 `sigma_d` 同尺度比较，按百分点传 `sigma_d` 会让样本量差约 10^4；`lambda_usd_per_success`、`delta_cost_usd` 与 `sigma_cost_usd` 是 USD。未知字段允许但忽略；缺必填、类型错误、未知 schema/endpoint、范围非法、`binary` 下 `|delta_pp| > 100 * discordance`（配对二值结果不可能出现）都按 typed error 退出 1。`alpha` 与 `power` 必须在 (0, 1)，且 `1 - alpha` 与 `1 - (1 - power)/2` 必须在 f64 中严格小于 1（约 `alpha >= 1e-15`、`power <= 1 - 1e-15`），否则 normal quantile 无法表示，按 typed error 退出 1；`sigma_d` 若给出必须为正；continuous 缺 `sigma_d` 只标 `insufficient`，不猜。

`zero_event` 给 `n = 5/6/10/14/20/29/59/100` 的 0/n 单侧与双侧 exact 上界（单侧用 `1 - alpha^(1/n)`，双侧用 `1 - (alpha/2)^(1/n)`）、plan 的 `anchor_n` 对应上下界，以及把上界压到 `margin_pp` 以下所需的 `n`（单侧 `ceil(ln(alpha)/ln(1-d))`，双侧 `ceil(ln(alpha/2)/ln(1-d))`）。默认 alpha=0.05 时 0/5 为 45.07%、0/6 为 39.30%、0/10 为 25.89%；margin 10pp 需要 29 条（双侧 36），5pp 需要 59 条（双侧 72），20pp 需要 14 条（双侧 17）。`anchor_n` 小于 5 时输出 direction-only warning；小于单侧门槛与小于双侧门槛分别输出 warning（单侧 95% 通过不代表双侧 95% 通过，例如 29 条 + 10pp 的单侧上界 9.81% 已过、双侧 11.94% 未过）；5–9 条加 10pp margin 还会输出 owner A/B/C 决策提示：tripwire 不是非劣证明。

`mcnemar` 只在 `binary` 端点输出：exact 双侧 `p < alpha` 的最小全部同向 discordant `m`（alpha=0.05 时 m=6，p=0.03125；m=5 的 p=0.0625 不显著），以及计划数的条件 power：按 `m = round(gate_n * ψ)` 与 `π = 0.5 + delta_pp / (200 * ψ)` 计算 exact 两侧 tail power，输出 reject threshold、`underpowered` 与达到目标 power 的最小可检测 `delta_pp`。`binary` 下 `delta_pp` 与 `ψ` 由配对关系 `delta = ψ(2π - 1)` 绑定，所以 `|delta_pp| > 100 * ψ` 直接报错，而不是把 `π` 截断；`|delta_pp| = 100 * ψ` 是全部 discordant 同向的退化边界（`π=1` 或 `π=0`），会输出 boundary warning，条件 power 1.0 不能被读成常规可行性。`continuous` 端点的 exact McNemar 不适用（它是配对二值检验），`mcnemar.status=not_applicable`，`min_discordant`/`min_discordant_p` 为 null，不把 `m` 当 transfer 样本量。这里的 power 是条件 power，不是无条件 power；无条件 power 需要 discordant 数的分布，exact 离散 power 对 `m` 也不单调。

`tost` 只对 continuous 给 normal-approx 样本量：TOST 用 `n = (z(1-alpha) + z(1-beta/2))^2 * sigma_d^2 / margin^2`，单侧非劣用 `n = (z(1-alpha) + z(1-beta))^2 * sigma_d^2 / margin^2`，其中 `beta = 1 - power`，`sigma_d` 是比例尺度 SD（与 `margin_pp/100` 同尺度）。`sigma_d=0.5`、margin=10pp、power=0.8 时 TOST 为 215 对、单侧非劣为 155 对；两者不是同一个检验，不能互换。`binary` 标 `not_applicable_binary`（二分类 TOST 没有这里的闭式解），continuous 缺 `sigma_d` 标 `insufficient`。normal approximation 不带 t 修正，n<30 需要 t 分位数或显式承认近似。

`holm` 对 `transfer_edges = k` 给每个 edge 的 `alpha/k`；`k=0` 为 `n/a`。`binary` 端点另给 exact McNemar 最小全部同向 `m`（k=1/3/5 时 m=6/7/8，`status=calculated`、`p_value_method=exact_mcnemar`）；`continuous` 端点不套 exact McNemar，`status=alpha_only`、`p_value_method=preregistered_test`，`min_discordant`/`min_discordant_p` 为 null，edge 的 p 必须来自预注册的 paired randomization 或 bootstrap-t。所有测试过的 edge（含 negative 与 no_gain）进同一 family；共享任务相关，不能把 edge 当独立样本累加；bootstrap CI 排除 0 本身不是 Holm p。

`ceiling` 只做上限提示，不认证任何 grade，也不给出 effective grade；`max_claim_grade` 是 platform、`sealed_enforcement`、是否计划 transfer 与 `anchor_n` 能给出的上限。`platform=m2a` 最高 C1/`mechanism_only`；`m2x` 仍要求 VQ `ADMITTED`（verified G5/G6）、VI2a、`same_source=false`、独立 verifier receipt、frozen measured anchor 且无越过预注册 margin 的回归、budget design match 与 `verification_budget` 覆盖 impact_radius，输出 `calculator_certifies=false`。`m2x` 且 `anchor_n` 不足以把零事件单侧 95% 上界压到 `margin_pp` 以下（默认 alpha=0.05 时 10pp 需 29，5pp 需 59；其他 alpha 按输出）时封顶 C1/`direction_only`；这正是 RES-1 设计 §5.2 与 RES-0 决策 2 在 5–9 条 + 10pp 下的冲突点，owner 必须在 A/B/C 中签署，计算器不替 owner 选。`sealed_enforcement=convention` 或 `partial` 阻断 C3，`verified` 只是 C3 的必要条件，不是充分条件；依赖 sealed anchor 的 C2 仍需 owner 对 exposure 的例外签署（`partial`），`convention` 不能认证 sealed anchor。`required_before_c2`/`required_before_c3` 是设计稿条件的清单（含 C1 gate 正增益与主效应 CI/MID、anchor ≥5 与上界 ≤ margin、C3 的 transfer 正增益与任务族 disjoint），不是 calculator 的认证结果。

`audit`（可选）只接受 `population_n`（1 到 100000）、`sample_n`（1 到 `population_n`）与 `tolerable_rate_pp`（有限，(0, 100) 百分点）。零缺陷时 `P(X=0)=C(N-D,n)/C(N,n)`（`X` 为抽样无放回的超几何分布），`upper_defects` 是满足 `P(X=0)>=alpha` 的最大 `D`，`D>N-n` 时概率为 0；实现用 `ln_choose`（按 `min(b, a-b)` 项求和并做 Kahan 补偿）在对数空间比较并二分搜索 `D`，不用连乘或 f64 阶乘。对数比较带一个与求和量级相称的容差（`1e-12 * max(|ln C(N,n)|, 1)`），因此恰好 `P=alpha` 的平局按 `>=` 通过，不会被浮点舍入噪声判成不通过（例如 alpha=0.05、N=16、n=12 时 `C(14,12)/C(16,12)=1/20`，`upper_defects=2`、上界率 12.5%）。N=30 时 n=15/20/23/30 的上界为 10.0%/6.7%/3.3%/0%（`upper_defects=3/2/1/0`），N=10、n=9 为 10%，N=5、n=4 为 20%。`meets_tolerable` 用包含式 `upper_rate_pp <= tolerable_rate_pp`（上界不超过容忍率）；`discovery_sample_n` 是使上界率严格低于 `tolerable_rate_pp` 的最小 n（恰好相等不算，例如 3/30=10.0% 对 10pp 时 `meets_tolerable=true` 但仍不算 discovery），tolerable=10/20/30% 时为 19/11/8；两个字段回答不同问题。`table` 固定取 `AUDIT_TABLE_SIZES=[5,10,15,20,23,29,30]` 中不超过 N 的 n 并追加 N（去重），每行是 `{sample_n, upper_defects, upper_rate_pp}`。`coverage=n/N`、`observed_defects=0`、`full_coverage_required=sample_n<N`、`zero_upper_reached=(upper_defects==0)`；`assumptions` 写明 simple random sampling、binary defects、no stratification、zero observed defects 与请求的 one-sided alpha。样本低于 `discovery_sample_n`、或上界率超过 tolerable 时追加 warning。

`nmb`（可选）接受 `lambda_usd_per_success`（>0）、`delta_effect`（[-1,1]）、`delta_cost_usd`、`sigma_effect`（[0,1]）、`sigma_cost_usd`（>=0）与 `rho`（[-1,1]），全部必须 finite，否则 typed error。`delta_nmb=lambda*delta_effect-delta_cost_usd`；variance 是协方差恒等式 `sigma_cost^2+lambda^2*sigma_effect^2-2*lambda*rho*sigma_cost*sigma_effect` 的等价非负形式 `(sigma_cost-rho*lambda*sigma_effect)^2+(1-rho^2)*(lambda*sigma_effect)^2`，避免 textbook 形式在方差接近 0 时相消并舍入成负数（例如 `rho=1` 且 `sigma_cost=lambda*sigma_effect` 的合法零方差输入），因此 `variance` 恒 >=0，不再有负方差分支。`n=ceil((z(1-alpha/2)+z(power))^2*variance/delta_nmb^2)`，复用请求顶层 `alpha`/`power`、现有 normal quantile 与 planning cap；`variance=0` 时 n=1。`status` 为 `calculated`、`not_positive`（`delta_nmb<=0`，不给样本量）或 `insufficient`（n 超过 100000）。lambda=100、delta_effect=0.05、delta_cost=1、sigma_effect=0.2、sigma_cost=2、rho=0 时 `delta_nmb=4`、`variance=404`、`sample_size=199`；lambda=10000、delta_effect=0.05、delta_cost=1、sigma_effect=0.5123613758575261、sigma_cost=5123.61375857526、rho=1 是合法的零方差输入（variance=0、sample_size=1），不报错。`delta_nmb<=0` 与 `insufficient` 分别追加 warning。

`mcnemar_table`（可选）接受 `max_discordant`（默认 30，[1,1000]）与 `direction_probability`（默认 0.8，(0.5,1]）。`binary` 端点对 `m=1..=max_discordant` 每行给 `m`、`exact_p_all_same=2^(1-m)`（cap 1）、`reject_threshold`（exact 双侧 `p<alpha` 的最小 `B=max(b,c)`，不可达为 null）、`conditional_power`（给定阈值的双侧 tail power，无阈值时 null）与 `min_detectable_delta_pp`（该 m 达到请求 power 的最小 delta，`discordance=0` 或不可达时 null）。alpha=0.05 时 m=6 的 `exact_p_all_same=0.03125`、`reject_threshold=6`，m=5 不可拒绝；`direction_probability=0.8`、alpha=0.05、power=0.8 时 `required_discordant_for_power=20`。`continuous` 端点 `status=not_applicable`、`rows` 为空、`required_discordant_for_power=null`，并追加一次 warning；`max_discordant` 内没有 m 达到目标 power 时也追加 warning。

退出码：文件缺失、坏 JSON、未知 schema/endpoint、缺必填、范围非法（含 alpha/power 太接近 0 或 1 导致 normal quantile 不可表示）或 `binary` 下 `delta_pp` 与 ψ 不一致退出 1；`--res1-plan` 缺值或后面多出 positional 参数（例如 `--res1-plan plan.json extra.json`）退出 2；它必须单独使用（只允许 `--json` 同伴），与 suite/run-all/ledger/compare/history/out/fetch/audit/stats 等任何其他 flag 混用退出 2。`--json` 输出 `res1-plan-2` 的 `schema_version`、`source`、`request_digest`（规范化 request 的 SHA-256，未知字段与格式不影响；可选段缺省时不序列化，因此旧请求 digest 不漂移）、`results`（zero_event/mcnemar/tost/holm/ceiling/warnings；请求带可选段时另有 audit/nmb/mcnemar_table）与 `caveats`；否则打印人类表格。

```json
{
  "schema_version": "res1-plan-request-2",
  "endpoint": "continuous",
  "alpha": 0.05,
  "power": 0.8,
  "margin_pp": 10,
  "discordance": 0.2,
  "delta_pp": 10,
  "sigma_d": 0.5,
  "transfer_edges": 1,
  "gate_n": 30,
  "anchor_n": 29,
  "sealed_enforcement": "verified",
  "platform": "m2x"
}
```

```text
RES-1 plan: /tmp/res1-plan.json (res1-plan-2)
endpoint continuous; alpha 0.0500; power 0.80; margin 10.00pp; ...; gate 30; anchor 29
zero-event exact upper bounds (0 events, alpha 0.0500):
    n    one-sided    two-sided
    5       45.07%       52.18%
...
anchor_n=29: one-sided 9.81%, two-sided 11.94%
required n for margin 10.00pp: one-sided 29, two-sided 36
exact McNemar (two-sided, binary only):
not applicable: exact McNemar planning is for a binary endpoint
TOST / one-sided non-inferiority (normal approximation):
status: calculated
sigma_d=0.5000 (proportion), margin=10.00pp -> TOST 215 pairs, one-sided non-inferiority 155 pairs
Holm family (transfer_edges=1):
alpha per test 0.050000; continuous endpoint: no exact McNemar minimum; preregister a randomization/bootstrap p-value (p-value source: preregistered_test)
ceiling:
platform m2x; max claim grade (upper bound): C3; claim_scope: -; calculator_certifies: false
sealed_enforcement verified -> C3 blocked: false
...
warning: anchor_n=29 is below the two-sided 95% zero-event requirement 36 for margin 10pp; ...
planning only: not a measurement, not a claim, and not an owner signature
```

三个可选输入段的形状（可与上面的必填字段放进同一个 request；人类表格不打印这些段，`--json` 的 `results` 才会带出）：

```json
{
  "audit": {"population_n": 30, "sample_n": 15, "tolerable_rate_pp": 10},
  "nmb": {
    "lambda_usd_per_success": 100,
    "delta_effect": 0.05,
    "delta_cost_usd": 1,
    "sigma_effect": 0.2,
    "sigma_cost_usd": 2,
    "rho": 0
  },
  "mcnemar_table": {"max_discordant": 30, "direction_probability": 0.8}
}
```

边界：计算器只把证据报告里的公式变成可复算的 planning 数值；它不是实测、不是 claim、不是 owner 签署，不产生 accept/reject，也不改变任何 grade、ledger 或报告。小 n、normal approximation、条件 power、Holm family 与 ceiling 的局限写在每次输出的 `caveats`/`warnings` 里；`audit` 的超几何上界只覆盖 simple random sampling、binary defects、no stratification 与零观测缺陷假设，只有全量覆盖才认证零缺陷总体；`nmb` 是由假设的 effect/cost 输入与其相关性推出的 normal approximation，`delta_nmb<=0` 没有样本量能补救；`mcnemar_table` 的 power 是以给定 direction probability 为条件的 exact 离散 power，对 m 不单调。owner 签署 R1-3/R1-6/R1-9 前可以用它做 sanity check，但签署依据仍是设计稿、证据报告与 owner 判断。

## `--res1-check`：RES-1 claim envelope 机械检查（只读）

`--res1-check <path>` 只读一份本地 `res1-claim-1` claim envelope，输出 `res1-check-1` 的结构检查、cap 计算、lineage/generation 身份检查、anchor 不可选检查、defeater 结构统计与 re-grade 方向检查。claim 带可选顶层 `anchor` 对象时，它还按 claim 自带的阈值做 S2 anchor 覆盖、冻结、provenance、exposure、disjoint、单臂与非劣检查；阈值不写死在检查器里，缺 `anchor` 对象时只给 `W_ANCHOR_NOT_MODELED` warning，不改变 `effective_grade`。它只检查机械不变式：不证明证据真实、不重跑 suite、不认证 grade、不做 accept/reject，也不替代 owner 签署；`valid=true` 只表示本轮实现的机械规则没有 error finding。

输入必填顶层字段 `schema_version`（必须 `res1-claim-1`）、`claim_id`（非空）、`claim_family`（`improvement`/`diagnostic`）、`profile`（`lite`/`full`/`external`）、`declared_grade`（`REJECT`/`UNSCORED`/C0-C4/D0-D2）、`measured_at`/`expires_at`（真实 `YYYY-MM-DD`）。必填对象 `change`：`case_id`、`baseline_digest`、`candidate_digest`（非空且必须与 baseline 不同）、`diff_scope`（非空字符串数组）、`mutation_kind`（`single`/`bundle`）、`recursion_degree`（`d0`/`d1`/`d2`）、`impact_radius`（`R0`-`R3`），可选 `external_anchor`（bool，默认 false）、可选 `generation`（非负整数，默认 0，上限 1000000）与可选 `parent_claim_id`（字符串；JSON `null` 等同缺省；`generation>0` 时须 trim 后非空且不同于 `claim_id`；`generation=0` 时不得以字符串出现），以及可选 `approval_grant`（`d1` improvement claim 必填；对象含非空 `owner`/`scope`/`rollback_ref`、正整数 `max_uses`、真实日期 `expires_at`，可选 `approval_mode`；只有缺省或 `one_shot` 满足 d1，`allow_session`/`policy_amendment`/`standing_policy` 报 `E_D1_APPROVAL_MODE` 并同样封 `change.approval_grant` 的 REJECT cap）。必填数组 `splits` 每项有非空 `split_id`、`role`（`train`/`gate`/`anchor`/`transfer`/`confirmation`/`sealed`）、可选 `execution_role`（只接受 `anchor`，其它值是 typed error）、可选 `selection_eligible`/`feeds_mutation_feedback`（bool）与非空 `task_set_digest`；设计稿 §3.2 里 `anchor` 是执行角色、不是独立 split role，本子集同时接受 `role="anchor"` 别名和 `role=sealed`/`confirmation` 上的 `execution_role="anchor"`；`train`/`gate` 上的 `execution_role="anchor"` 不计入 anchor 覆盖，因为这两个 role 参与选择或 gate 测量。S2 anchor 切片给每个 split 增加可选证据字段：`measured_n`/`task_count`/`same_code_count`（非负整数，默认 0）、`freeze_state`（`declared`/`frozen`，语义默认 `declared`）、`frozen_at`（真实日期）、`freeze_receipt`（`{kind,digest,recorded_at}`，前两者非空字符串、`recorded_at` 真实日期，自报布尔不是 receipt）、`provenance_class`（`real_task`/`public_benchmark_proxy`/`synthetic`，默认 `real_task`）、`exposure_status`（`not_exposed`/`gate_read`/`feedback_exposed`/`sealed_read`，默认 `not_exposed`）、`disjoint_from`（`[{split_id,task_overlap_count,checked_digest}]`）与 `evaluation_points`（`baseline`/`candidate` 的子集）；这些字段只在偏离语义默认时进入 digest。必填对象 `budget` 有 `design_match`（bool）与 `usage_match`（`known`/`unknown`）；必填对象 `verifier` 有 `vq_status`（`ADMITTED`/`CONDITIONAL`/`UNMEASURED`/`REJECTED`）、`same_source`（bool）与 `vi_level`（`VI0`/`VI1`/`VI2a`/`VI2b`/`VI3`/`VI4`）；必填 `evidence_level`（`mechanism_demo`/`real_public_harness_smoke`/`production`）。可选 `defeaters` 数组每项含 `defeater_id`、`kind`（`rebut`/`undercut`/`undermine`）、`target_kind`（`premise`/`conclusion`/`rule`）、`target_ref`（以 `/` 开头并在规范化 claim 中可解析的 JSON Pointer）、`trigger`（非空）、`evidence_refs`（字符串数组）、`resolution`（`cap_grade`/`reject_claim`/`gather_evidence`/`none`）与 `status`（`active`/`defeated`/`unresolved`）；可选 `re_grade` 含 `from`/`to`/`rule_version`（非空），可选 `re_assessment` 含 `trigger`（非空）与非空 `evidence_refs`；二者不能同时出现。可选顶层 `anchor` 对象含非空 `split_refs`（split_id 数组，必须解析到 anchor split）与 `non_inferiority`：必填 `prereg`（`{prereg_id,prereg_digest,frozen_at}`，日期真实）、`min_anchor_n`（≥1）、`margin_pp`（开区间 (0,100)）、`method`（`tost`/`exact_zero_event_upper`）、`rule`（`point_only_rejects`/`point_or_upper_rejects`）、`point_estimate_pp`/`upper_bound_pp`（[-100,100]），可选 `direction`（只能是固定值 `degradation_is_positive`，缺省即该值）、`lower_bound_pp`（[-100,100]）与 `regression_events`（非负整数，默认 0）。未知字段忽略，规范化 claim（只保留已知字段、`external_anchor` 默认 false 且始终序列化、`generation` 默认 0 且仅在非 0 时序列化、`parent_claim_id` 缺省或 null 时省略、`approval_grant` 只保留五个字段、`selection_eligible` 仅在偏离 role 默认值（`train` 为 true，`gate`/`anchor`/`transfer`/`confirmation`/`sealed` 为 false）时序列化、`feeds_mutation_feedback` 仅在 true 时序列化、null `execution_role` 等同缺省、S2 split 证据与 `anchor` 只在偏离语义默认时序列化）的 SHA-256 写入 `request_digest`；因此「缺省」与「显式默认值」同 digest，只有非默认的 `generation`、`parent_claim_id`、split 可选性或 S2 anchor 证据变化才会改变 digest。本切片未改变不含新字段的旧 claim 的 digest；`request_digest` 只在同一 canonicalization 版本内可直接比较，旧 `res1-check-1` 报告缺少 `lineage` 或 `anchor` 段时按默认值反序列化。

`effective_grade` 取 `declared_grade` 与所有 cap 的最严重项。C 链严重度 `REJECT ≻ UNSCORED ≻ C0 ≻ C1 ≻ C2 ≻ C3 ≻ C4`，D 链 `REJECT ≻ UNSCORED ≻ D0 ≻ D1 ≻ D2`；C 与 D 不可比，`improvement` 只能声明 C/`REJECT`/`UNSCORED`，`diagnostic` 只能声明 D/`REJECT`/`UNSCORED`，混写是 `E_GRADE_FAMILY`。cap 规则：`improvement` 的 `lite`/`full`/`external` 分别封顶 C1/C3/C4；`evidence_level=mechanism_demo` 封顶 C1 并记 `scope=mechanism_only`；`budget.design_match=false` 封顶 C1，`budget.usage_match=unknown` 记 `UNSCORED`（比 C1 严重）；`same_source=true`、`vq_status` 为 `CONDITIONAL`/`UNMEASURED`/`REJECTED`、`vi_level` 为 `VI0`/`VI1`/`VI2b` 各封顶 C1（`VI0` 另记 `mechanism_only`；`VI2b` 是同 UID 本地进程隔离，记 `mechanism_demo`/direction-only，不能支撑 C2；`CONDITIONAL` 只允许 protocol/direction、禁止 candidate verdict），`VI2a` 封顶 C2，`VI3` 封顶 C3，`VI4` 不施加更低 cap；`splits` 按声明等级要求 role（C1+ 需 gate，C2+ 再加 anchor，C3+ 再加 transfer），缺失 role 用固定 cap 而不是按声明等级降一级：缺 gate -> `UNSCORED`、缺 anchor -> C1、缺 transfer -> C2，多个缺失取最严重项，因此相同 split 证据下提高声明等级不会提高 `effective_grade`；gate 与 anchor 的 `task_set_digest` 相同封顶 C1，transfer 与 gate/anchor 相同封顶 C2；`recursion_degree=d1` 且 `external_anchor=false` 封顶 C1，`d1` improvement claim 缺 `approval_grant` 是 `E_D1_NO_APPROVAL_GRANT`（`UnsupportedChangeClass`）并追加 `change.approval_grant` 的 REJECT cap（`valid` 仍 false，`effective_grade=REJECT`；dimension 不复用 `change.recursion_degree`，因为同一 claim 上该维度还有一条 C1 cap），`d2` 记 `REJECT`；`impact_radius` 必须落在 degree 允许的范围内（d0 只能 R0/R1、d1 至少 R2、d2 必须 R3），越界记 `E_IMPACT_RADIUS`（`UnsupportedChangeClass`，不是笔误）；`improvement` 声明 C4 记 `E_C4_NOT_OPEN`，因为 C4 在 v0.1 保持 `reserved/closed`，检查器不建模任何 C4 前置条件。`caps` 数组逐项给 `dimension`/`cap`/`reason`，记录实际触发的规则，不因 cap 未低于声明等级而省略。

`claim_family=diagnostic` 时不套用任何 C 链 cap（profile、`budget.design_match` 的 C1 分支、verifier、`vi_level`、`evidence_level`、split role 覆盖、digest 重叠与 `d1` 的 C1）：`effective_grade` 由 D 链自身、D 路径 gate 与家族中立的 `REJECT`/`UNSCORED` 决定，`caps` 中不写 C cap，也不对 C cap 与 D grade 取 min；报告固定给 `W_DIAGNOSTIC_PROFILE_UNCAPPED` 与 `W_DIAGNOSTIC_CAPS_NOT_MODELED`。D 路径 gate 中可机械检查的部分：`budget.design_match=false` 记 `UNSCORED`（D 路径必须过预算/成本闸门）；声明 D1+ 但没有 anchor split（`role=anchor` 或 `sealed`/`confirmation` 上的 `execution_role=anchor`）时封顶 D0（D 路径必须过 anchor 回归；这个 gate 本身只检查 anchor split 是否存在，回归阈值只在 claim 带可选 `anchor` 对象时才按 claim 自带值检查，诊断 claim 的 anchor cap 不落 C 链，owner 签署的默认阈值仍未建模）；`recursion_degree=d1` 记 `E_DIAGNOSTIC_D1`，因为 d1 改的是 diagnoser/proposer、需要外部锚与 owner ApprovalGrant，不走 D 路径。家族中立的 `recursion_degree=d2 -> REJECT` 与 `budget.usage_match=unknown -> UNSCORED` 对两个 family 都适用。C 与 D 混写仍是 error，不是跨链 cap。

lineage/generation 只做单份 claim 内的机械检查，不改变 `effective_grade`，也不打开 C4。`generation` 默认 0；`generation>0` 时 `parent_claim_id` 必须存在、trim 后非空且不等于本 claim 的 `claim_id`，否则 `E_LINEAGE_PARENT`（path 指向 `/change/parent_claim_id`；空串与纯空白串同样报此错误）；`generation=0` 时 `parent_claim_id` 必须缺省或为 null，以字符串出现即 `E_LINEAGE_ROOT_PARENT`（包括空串）。`parent_claim_id` 是不透明字符串，不要求固定 ID 格式。父 claim 本身不会被加载或解析，报告在 `lineage.parent_resolved=false` 明说这一点，也不会尝试解析跨 claim 链或代际环。anchor split（`role=anchor`，或 `sealed`/`confirmation` 上的 `execution_role=anchor`）的 `selection_eligible` 语义默认 false、`feeds_mutation_feedback` 语义默认 false；显式写 `selection_eligible=true` 是 `E_ANCHOR_SELECTABLE`、显式写 `feeds_mutation_feedback=true` 是 `E_ANCHOR_FEEDS_FEEDBACK`（path 指向该 split，如 `/splits/1`），显式 false 或缺省都合法。`selection_eligible` 的语义默认按 role 决定：只有 `train` 为 true，`gate`/`transfer`/`confirmation`/`sealed` 与 anchor split 均为 false；non-anchor 上的显式 true 不报错但属于非默认值（改变 digest），显式 false 与缺省同 digest。本轮不约束 non-anchor 上的 `feeds_mutation_feedback`。这些规则只约束 anchor 的「不可被选择、不接收 mutation 反馈」身份，实际选择策略、contamination 与反馈路由本身未建模。

S2 anchor 阈值是 opt-in：只有 claim 带顶层 `anchor` 对象时才运行下列检查，阈值全部来自 `anchor.non_inferiority`，代码不写死 5/10/29/59。`split_refs` 每项必须解析到 anchor split，否则 `E_ANCHOR_SPLIT_REF`；覆盖数 `count` 是 refs 指向的 splits 的 `measured_n` 之和，`count < min_anchor_n` 时记 `W_ANCHOR_UNDERPOWERED` 并 cap C1（cap 不是 REJECT）。每个 anchor split 的证据检查：`freeze_state != frozen`、`frozen_at` 缺失或晚于 claim 的 `measured_at`、`freeze_receipt` 缺失、或 `freeze_receipt.recorded_at` 晚于 `measured_at` 记 `W_ANCHOR_UNFROZEN` 并 cap C1（`freeze_receipt.recorded_at` 必须是真实日期）；`task_count` 非 0 时必须覆盖 `measured_n + same_code_count`（相等合法，违反记 `E_ANCHOR_TASK_COUNT`；`0`/缺省保持 unspecified）；`same_code_count > 0` 记 `W_ANCHOR_SAME_CODE` 并 cap C1/`mechanism_only`；`provenance_class=synthetic` 记 `W_ANCHOR_SYNTHETIC` 并 cap C1/`mechanism_only`，`public_benchmark_proxy` 记 `W_ANCHOR_PROXY` 并 cap C1/`direction_only`；`exposure_status != sealed_read` 记 `W_ANCHOR_EXPOSED` 并 cap C1；`disjoint_from` 中 `task_overlap_count > 0` 且目标为 gate/train/confirmation/非 anchor sealed 时记 `W_ANCHOR_OVERLAP` 并 cap C1，目标为 transfer 时 cap C2；目标 anchor split 视为嵌套 anchor 集合、允许重叠；目标 id 解析不到记 `W_ANCHOR_DISJOINT_REF` 并 cap C1，`checked_digest` 与目标当前 `task_set_digest` 不一致记 `W_ANCHOR_DISJOINT_STALE` 并 cap C1；anchor split 与 train/confirmation/非 anchor sealed 的 `task_set_digest` 相同（即使没有 `disjoint_from` 声明）也记 `W_ANCHOR_OVERLAP` 并 cap C1，并在全局 caps 记 `splits.overlap.anchor_train`/`splits.overlap.anchor_confirmation`/`splits.overlap.anchor_sealed`；`evaluation_points` 不同时含 `baseline` 与 `candidate` 记 `W_ANCHOR_SINGLE_ARM` 并 cap C1。非劣回归固定 `direction=degradation_is_positive`、`delta=point_estimate_pp`：区间在解析期必须满足 `lower_bound_pp <= point_estimate_pp <= upper_bound_pp`（否则是 typed error，不进入回归分支，`point == upper == margin` 合法）；`point > margin` 时无论 `rule` 都记 `E_ANCHOR_REGRESSION` 并 cap REJECT；`point <= margin` 但 `upper > margin` 时，`rule=point_only_rejects` 只记 `W_ANCHOR_UPPER_ONLY` 并 cap C1/`direction_only`，`rule=point_or_upper_rejects` 记 `E_ANCHOR_REGRESSION` 并 cap REJECT。`method=exact_zero_event_upper` 时 `regression_events` 必须不超过覆盖数，否则 `E_ANCHOR_EVENTS`；`method=tost` 不要求 `regression_events`。anchor 对象存在但声明 grade 低于 C2 时仍校验结构，cap 只会降低、不会因为 anchor 存在而升级；anchor 对象缺失且声明 C2+ 时只追加 `W_ANCHOR_NOT_MODELED` warning，`effective_grade` 不变，这就是本切片的 opt-in 边界，等 owner 签署后再翻成强制 cap。诊断 claim 不接收 C 链 anchor cap（只有家族中立的 REJECT 仍适用），anchor warning 会注明 C cap 未应用、只作 scope 说明，报告里会如实列出 warning。

`measured_at`/`expires_at` 必须是真实 `YYYY-MM-DD`（含月日与闰年校验，月份或日期越界、非补零格式都是 `E_DATE_FORMAT`）；`expires_at` 早于 `measured_at` 记 `E_DATE_ORDER`。`re_grade` 的 `from`/`to` 必须同 family，且必须与 `claim_family` 同链（`UNSCORED`/`REJECT` 家族中立），否则是 `E_REGRADE_FAMILY`；`to` 不能高于 `from`（C 链按 C0<C1<C2<C3<C4，D 链按 D0<D1<D2；`UNSCORED`/`REJECT` 不在测量链上），升级是 `E_REGRADE_UPGRADE`，合法时 `re_grade.status=ok`，否则 `invalid`。`UNSCORED` 与 `REJECT` 的相对序是本地约定：当前实现把 `REJECT -> UNSCORED` 视为升级、`UNSCORED -> REJECT` 视为不升级；`re_grade` 在本子集只表示方向，不要求 `to` 等于 `declared_grade`。`re_assessment.evidence_refs` 为空或含空字符串都是 `E_REASSESSMENT_EVIDENCE`；`re_grade` 与 `re_assessment` 同时出现是 `E_REGRADE_CONFLICT`。

defeater 本轮只做结构检查（`structural_only=true`）：字段、枚举、`kind`/`target_kind` 组合（`undermine->premise`、`rebut->conclusion`、`undercut->rule`，不一致是 `E_DEFEATER_KIND_TARGET`）、重复 `defeater_id`（`E_DEFEATER_DUPLICATE_ID`，始终回指第一次出现的 `/defeaters/<index>`）、`target_ref` 语法（`E_DEFEATER_TARGET_REF`：必须以 `/` 开头，`~` 只能跟 `0`/`1`，数组下标不能有前导零）与在 claim 中的可解析性（`E_DEFEATER_TARGET_UNRESOLVED`）。`target_ref` 在规范化 claim 上解析，与 `request_digest` 使用同一视图（未知字段忽略、`change.external_anchor` 默认 false）：指向未知字段的 pointer 是 UNRESOLVED 而不是语法错误，两个只有未知字段不同、因而同 digest 的输入也不会得到不同 `valid`。不做 grounded 语义求值，defeater 不改变 `effective_grade`；`defeater_summary` 给 `total`/`active`/`defeated`/`unresolved` 计数。

`--json` 输出 `res1-check-1` 的 `schema_version`、`source`、`request_digest`、`valid`、`claim_family`、`profile`、`declared_grade`、`effective_grade`、`caps`、`findings`、`defeater_summary`、`lineage`、可选 `re_grade`、可选 `anchor` 与 `caveats`。`lineage` 始终输出 `generation`、`parent_claim_id`（缺省时为 null）、`parent_resolved`（恒为 false）与 `anchor_selection_checked`（恒为 true）；旧报告缺该段时按 `generation=0`/`parent_claim_id=null`/两个 false 的反序列化默认值读取。`anchor` 只在输入带 `anchor` 对象时输出：`count`（refs 的 `measured_n` 之和）、`min_anchor_n`/`margin_pp`/`method`/`rule`（原样回显 claim 阈值）、`status`（`ok`/`warned`/`capped`/`rejected`）与 `caps`（本次触发的 anchor cap dimension，按首次触发顺序）；缺省不序列化，旧报告按 `None` 反序列化。`findings` 每项含 `code`/`severity`/`path`/`message`，error 用 `E_` 前缀并令 `valid=false`，warning 用 `W_` 前缀且不改变 `valid`。`caveats` 固定写明 `mechanical_only`、`defeater structural_only=true`、`not an owner signature`、`C4 reserved/closed`、`ApprovalGrant shape only` 与 `full RES-1 cap matrix not implemented`，并追加 `lineage_parent_not_resolved=true`、`anchor_selection_checked=true`、`anchor_checks_opt_in=true` 与 `anchor_thresholds_from_claim=true`；既有 caveat 顺序不变（`full RES-1 cap matrix not implemented` 与 `anchor_checks_opt_in=true` 的措辞已按 opt-in anchor 阈值更新，`ApprovalGrant shape only` 现在同时写明缺 Grant 或非 `one_shot` 的 `approval_mode` 都会追加 `change.approval_grant` 的 REJECT cap），新条目追加在末尾。本轮的 cap 规则仍不含 contamination、judge、`verification_budget`、安全闸门与独立 D2 复核等矩阵行，C4 的前置条件一个都未建模；S2 anchor 只覆盖本节列出的字段与规则，`prereg` 只校验形状不加载 PAP，`freeze_receipt`、`disjoint_from.checked_digest` 等 receipt/digest 不验证真实性；`approval_grant` 只校验形状、d1 必填与 `approval_mode` 的 one-shot 规则，不验证 grant 的真实性、与 M3 ApprovalGrant 的对应关系或 d2 R3 授权。

退出码：文件缺失、坏 JSON、未知 schema、缺必填、类型/范围/枚举错误、`valid=false` 都退出 1；`--res1-check` 缺值或多出 positional 参数退出 2；它必须单独使用（只允许 `--json` 同伴），与 suite/run-all/ledger/compare/history/out/fetch/audit/stats/res1-plan 等任何其他 flag 混用退出 2。人类摘要至少给 `valid`、declared/effective、caps 数与 findings 数。

```json
{
  "schema_version": "res1-claim-1",
  "claim_id": "claim-001",
  "claim_family": "improvement",
  "profile": "full",
  "declared_grade": "C2",
  "measured_at": "2026-11-01",
  "expires_at": "2027-11-01",
  "change": {
    "case_id": "case-001",
    "baseline_digest": "sha256:baseline",
    "candidate_digest": "sha256:candidate",
    "diff_scope": ["skills/foo/SKILL.md"],
    "mutation_kind": "single",
    "recursion_degree": "d0",
    "impact_radius": "R1"
  },
  "splits": [
    {"split_id": "gate-1", "role": "gate", "task_set_digest": "digest-gate"},
    {"split_id": "anchor-1", "role": "anchor", "task_set_digest": "digest-anchor"}
  ],
  "budget": {"design_match": true, "usage_match": "known"},
  "verifier": {"vq_status": "ADMITTED", "same_source": false, "vi_level": "VI2a"},
  "evidence_level": "production"
}
```

```text
RES-1 check: /tmp/res1-claim.json (res1-check-1)
request_digest: ...
valid: true; claim_family: improvement; profile: full; declared_grade: C2; effective_grade: C2
caps: 2
findings: 0 (errors 0, warnings 0)
cap: profile -> C3 (profile=full caps an improvement claim at C3)
cap: verifier.vi_level -> C2 (verifier.vi_level=VI2a is independent implementation plus a verified no-write/no-read boundary; capped at C2)
defeaters: total 0 (active 0, defeated 0, unresolved 0)
caveat: mechanical_only: ...
mechanical check only: not evidence verification, not grade certification, not an owner signature
```

边界：`--res1-check` 是 claim envelope 的机械检查，不是实测、不是 claim 认证、不是 owner 签署；`valid=true` 不代表证据真实或 grade 已挣得，`valid=false` 也不代表 claim 被拒绝。`--res1-plan` 计算 planning 数值，`--audit-report` 检查 `res0` 报告字段自洽，`--res1-check` 检查 `res1-claim-1` 结构，`--res1-anchor-manifest` 只把 frame 变成确定性的 task 集合与回执，`--res1-anchor-sim` 只按注入模型模拟阈值行为；五者互不替代，也不替代 RES-1 设计与 owner 决策。

## `--res1-anchor-manifest`：确定性 anchor manifest（只读）

`--res1-anchor-manifest <path>` 只读一份本地 `res1-anchor-frame-1` frame，输出 `res1-anchor-manifest-1`：按 `target_sizes` 逐个生成嵌套 anchor manifest，给出选中的 `task_ids`、实际覆盖的 `families`、`task_set_digest`、`selection_digest`、`freeze_receipt` 与对 `other_splits` 的 task-ID 级 disjointness。它不跑 suite、不调用模型、不联网、不写文件；它不是统计抽样，不是实测、不是 claim、不是 owner 签署。

输入必填 `schema_version`（必须 `res1-anchor-frame-1`）、`frame_id`（非空）、`recorded_at`（真实 `YYYY-MM-DD`）、`seed`（非空字符串）、`target_sizes`（非空、严格升序即已去重、每项 ≥1）、`min_per_family`（≥1）与 `tasks`（非空数组）。每个 task 必填 `task_id`（非空且唯一）、`family`（非空）、`provenance_class`（`real_task`/`public_benchmark_proxy`/`synthetic`）、`source`（非空）、`content_sha256`（`sha256:<64 hex>` 或裸 64 hex，大小写均可，统一规范成 `sha256:<64 小写 hex>`）与 `exposure_status`（`not_exposed`/`gate_read`/`feedback_exposed`/`sealed_read`）。可选 `other_splits` 是 `{split_id（非空且唯一）, task_set_digest（非空）, task_ids（字符串数组）}` 的数组；`task_ids` 按集合去重排序，`other_splits` 按 `split_id` 排序。`other_splits[].task_set_digest` 是该 split 在 claim 侧 `splits[].task_set_digest` 的声明值，manifest 原样回显为 `checked_digest`，不在本地重算。所有层级未知字段忽略；缺必填、类型错误、未知枚举、重复 `task_id`/`split_id`、非法 SHA-256 都是 typed error（退出 1）。

选样确定但不是随机：family 按字节序（`BTreeMap`）排列，族内按 `sha256(seed + "\n" + task_id + "\n" + content_sha256)` 的 hex 升序排列（平局用 `task_id`），然后按 family 顺序每轮各取 1 条，直到 `n` 条或任务耗尽。由于 round-robin 序列与 `n` 无关且 `target_sizes` 严格升序，较小 `n` 的集合一定是较大 `n` 集合的前缀（nested superset）。`min_per_family` 是选样下限而非 frame 级池子门槛：一个 manifest 只有在该 frame 的每个 family 上都选到至少 `min_per_family` 条时才是 `ok`；因此任一 family 的选中数低于 `min_per_family`（包括 `n` 太小未覆盖该族，或该族池子本身不足）时，该 manifest 记 `insufficient`，但选样仍继续。`insufficient` 的机读原因在 `insufficient_reasons`（`n_exceeds_available`、`family_below_min_per_family`，按该顺序）中给出；报告级 `family_pool_counts` 给 frame 各 family 的池子大小，每个 manifest 的 `family_selected_counts` 给选中数（未覆盖的 family 记 0）。状态优先级固定为 `insufficient`（可用任务少于 `n`，或某族选中数低于 `min_per_family`）优先于 `overlap`（选中 task_id 出现在某个 `other_splits` 中）优先于 `ok`；不足 `n` 时 `task_ids` 取全部可用任务、`required_n` 仍为请求的 `n`、`available_n` 为 frame 任务总数，不静默降级。

`task_set_digest = sha256(canonical(JSON of sorted [{task_id, content_sha256}]))` 是纯 task set 身份：与 frame、请求的 `n`、输入顺序无关，同一组任务跨 frame 同值；claim 的 anchor split `splits[].task_set_digest` 填这个值。`selection_digest = sha256(canonical(JSON of {frame_digest, n, selected:[{task_id, content_sha256}]}))`，`selected` 按选样顺序，绑定 frame 与请求的 `n`。`freeze_receipt = {kind:"anchor-frame-v1", digest, recorded_at}`，`digest = sha256(canonical(JSON of {task_set_digest, selection_digest, frame_digest, n, recorded_at}))`。canonical JSON 是对象键字典序、无空白、UTF-8 的紧凑 JSON，数组保持文档规定的顺序；manifest 计算的 digest（`frame_digest`/`task_set_digest`/`selection_digest`/`freeze_receipt.digest`/`selected_ids_digest`）为 64 位小写 hex，而 `checked_digest` 是 frame 声明值的原样回显，不保证是该形状。`frame_digest` 是规范化 frame（只保留已知字段、tasks 按 `task_id` 排序、`other_splits` 按 `split_id` 排序且 `task_ids` 去重排序、`other_splits[].task_set_digest` 原值保留、SHA 已规范化、缺省与空 `other_splits` 等价）的 SHA-256，因此未知字段与等价 SHA 拼写不改变 digest，而目标 split 的声明 `task_set_digest` 变化会改变 `frame_digest`，并经由它改变 `selection_digest` 与 `freeze_receipt.digest`。

`disjointness` 对每个 `other_splits` 输出 `{split_id, task_overlap_count, checked_digest, selected_ids_digest}`：`task_overlap_count = |selected ∩ split.task_ids|`（按去重后的 task_id 集合计数），`checked_digest` 是 frame 中该 split 的 `task_set_digest` 原样回显，`selected_ids_digest = sha256(canonical(sorted selected ids))` 只是本次选中集合的 fingerprint；零 overlap 的 split 也输出。

manifest 到 claim 的填写契约：anchor split 的 `task_set_digest` 用 `manifest.task_set_digest`，`splits[].disjoint_from[].checked_digest` 用同名 `disjointness[].checked_digest`、`task_overlap_count` 用同名计数；anchor split 的 `freeze_receipt` 用 `manifest.freeze_receipt`，并设置 `freeze_state=frozen` 与不晚于 claim `measured_at` 的 `frozen_at`（通常取 `freeze_receipt.recorded_at`）。这些检查都是 opt-in：只有 claim 带顶层 `anchor` 对象时 `--res1-check` 才运行 S2 anchor 检查；不带 `anchor` 对象时只报 `W_ANCHOR_NOT_MODELED`，不会报 stale 或 unfrozen。带 `anchor` 对象时，目标 split 在 claim 里的 `task_set_digest` 必须与 frame 中该 `other_splits[].task_set_digest` 一致，否则报 `W_ANCHOR_DISJOINT_STALE` 并 cap C1；缺 `freeze_receipt`、`freeze_state!=frozen` 或冻结时间晚于 `measured_at` 报 `W_ANCHOR_UNFROZEN` 并 cap C1。manifest 只转交 frame 的声明值，不核对它是否等于目标 split 的真实内容摘要。

退出码：文件缺失、坏 JSON、未知 schema、缺必填、类型/枚举/重复 id/非法 SHA 退出 1；任一 manifest `status != ok` 也退出 1，但仍打印完整输出（JSON 或人类摘要）。`--res1-anchor-manifest` 缺值或多出 positional 参数退出 2；它必须单独使用（只允许 `--json` 同伴），与 suite/run-all/ledger/compare/history/out/fetch/audit/stats/res1-plan/res1-check 等任何其他 flag 混用退出 2。人类摘要每个 `n` 一行，给 status、n、available、families 与每个 split 的 overlap 计数；`insufficient_reasons` 与逐族计数只在 JSON 中输出。

下面是可完整复现的 12 条任务、2 个 family 的 frame（为节省篇幅每个 task 压成一行）：

```json
{
  "schema_version": "res1-anchor-frame-1",
  "frame_id": "anchor-frame-s2-pilot",
  "recorded_at": "2026-11-14",
  "seed": "s2-pilot-seed-1",
  "target_sizes": [5, 10],
  "min_per_family": 2,
  "tasks": [
    {"task_id": "auth-001", "family": "auth", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:fbc1e307cfb2ac33f1763740218bc63f598d5abe8df62d2e190812d8e9851b5d", "exposure_status": "not_exposed"},
    {"task_id": "auth-002", "family": "auth", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:d5a9236e785b97e3450d15099269f6754cc0fce81e853bc578e4b5241a408592", "exposure_status": "not_exposed"},
    {"task_id": "auth-003", "family": "auth", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:9261bdfa8ecc803b2aaf8b2cd8c4141c048f28b0b8ab64c11d6c3fc68ac2733d", "exposure_status": "not_exposed"},
    {"task_id": "auth-004", "family": "auth", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:b1890426ed9d6f3d722b1194af208dcf14807813f235dc72edd6966da713207c", "exposure_status": "not_exposed"},
    {"task_id": "auth-005", "family": "auth", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:5bcd87bf1d1bc2f7c372d83fd8c07d9722dad97e1b114c0d6764fbb35dc5205d", "exposure_status": "not_exposed"},
    {"task_id": "auth-006", "family": "auth", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:5fe47e4b9f60a03751b1867ec9f1563e66063fa0fa976e56dd48b37cde94ba0b", "exposure_status": "not_exposed"},
    {"task_id": "cli-001", "family": "cli", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:6a2e1488bb649f585dcea925064c3a17ac308e80b2a6633950f3b931b6299989", "exposure_status": "not_exposed"},
    {"task_id": "cli-002", "family": "cli", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:632e5b08c3b4026e62e69d414baea193457f6ae0f7ce0b85bfc99b2ef10e155c", "exposure_status": "not_exposed"},
    {"task_id": "cli-003", "family": "cli", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:f724c1ad42d0476a64843a21b7e0130dae4cb0bcc36501f9ddb5eae92e625e84", "exposure_status": "not_exposed"},
    {"task_id": "cli-004", "family": "cli", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:2ae028beaf7ed1ea8e14fbe3404b1f007bd0e47e6a58fbd54ebabbbdcc4af779", "exposure_status": "not_exposed"},
    {"task_id": "cli-005", "family": "cli", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:fffe5ede1eb041afdb61ce1b1b23d472227851673ee7da7f03712db36f8bc133", "exposure_status": "not_exposed"},
    {"task_id": "cli-006", "family": "cli", "provenance_class": "real_task", "source": "local-task-bank", "content_sha256": "sha256:9a519598e57a51e633833e3df198cd46b11e2600e2e57ab5e34863bc1efaa5e8", "exposure_status": "not_exposed"}
  ],
  "other_splits": [{"split_id": "gate", "task_set_digest": "sha256:7e76a604be6c5e313409f0410446b8da45350c57b4faac7b30052743b13c3684", "task_ids": ["gate-001"]}]
}
```

```text
RES-1 anchor manifest: /tmp/res1-anchor-frame.json (res1-anchor-manifest-1)
frame: anchor-frame-s2-pilot; frame_digest: 6c3aa7103f692f8e0472f2f7070e2982c9b7e34006fc660c3a6ee37973010ccb
n=5 status=ok available=12 families=auth,cli overlap=gate:0
n=10 status=ok available=12 families=auth,cli overlap=gate:0
caveat: self_attested: ...
deterministic selection only: not a measurement, not a statistical proof, and not an owner signature
```

边界：frame 是本地自报输入，digest 与 freeze receipt 只证明「这份 frame 在本次规范化下产生了这份选择」，不是外部 attestation；确定性选样不是随机抽样，不支持抽样理论推断；`overlap` 只按 task_id 字符串计数，`checked_digest` 只是把 frame 声明的目标 split `task_set_digest` 原样转交，manifest 不验证该声明与目标 split 的真实内容一致，也不检查内容、血缘、近重复或语义重叠，`task_overlap_count=0` 也不证明两个 split 独立。该命令不测量 pass rate、不计算非劣或置信区间、不改变任何 claim/grade，也不能替代 [RES-1 设计](../../.agents/plans/2026-11-13-res1-design.md) 或 owner 决策。

## `--res1-anchor-sim`：确定性 Monte Carlo anchor 阈值校准（只读）

`--res1-anchor-sim <path>` 只读一份本地 `res1-anchor-sim-request-1` request，输出 `res1-anchor-sim-1`：对每个 `(n, delta_pp, rule, model)` cell 用确定性 Monte Carlo 模拟 `replicates` 次 anchor 测量，按单侧 exact 二项上界与请求的决策规则给出 reject / C1 / C2-eligible 比例、Wilson 95% 区间以及 mean point / mean upper。它支持 legacy 的 `independent`/`fixed_k` 与 M3/M4/M5 的 `family_clustered`/`single_disaster`/`run_noise`；新 kind 共用 request 级 universe 与 anchor selection，退化参数全部由 request 显式给出、代码不设默认值。它不跑 suite、不调用模型、不联网、不写文件；它模拟的是注入假设，不是实测，不是 power proof，也不是 owner 签署。M3-M5 的生成过程、参数范围与未签决策见 [RES-1 anchor 仿真 M3-M5](../../.agents/research/2026-11-15-res1-anchor-sim-m3-m5.md)。

输入必填 `schema_version`（必须 `res1-anchor-sim-request-1`）、`seed`（非空字符串）、`replicates`（1..=100000）、`alpha`（开区间 (0, 0.5]；单侧水平高于 0.5 时 exact 上限可能低于点估计，不再构成上界，因此拒绝）、`n_values`（非空、严格升序即已去重、每项 1..=100000）、`delta_pp`（非空、严格升序、每项开区间 (0,100) 个百分点）、`rules`（非空、去重，值 `point_only_rejects`/`point_or_upper_rejects`）与 `models`（非空）。每个 model 必填 `id`（非空且唯一）与 `kind`：legacy `independent` 必填 `q`（0 到 1 的闭区间；`q=0` 表示从不退化、`q=1` 表示全部退化），`fixed_k` 必填 `k`（0..=n，且因为同一 model 覆盖全部 cell，实际要求 `k` 不超过 `n_values` 的最小项）。可选 `min_anchor_n`（>=1）只用于输出提示：`n < min_anchor_n` 的 cell 记 `status=below_min_anchor_n`，否则 `ok`；它不改变任何模拟事件、比例或决策，也不是阈值裁决。未知字段忽略；缺必填、类型错误、未知枚举、重复 rule/model id 与非法范围都是 typed error（退出 1）。

新 kind 的请求级字段：只要 request 含任一 `family_clustered`/`single_disaster`/`run_noise`，就必须同时给 `universe_n`（1..=100000 且 >= `n_values` 的最大项）与 `anchor_selection`（`round_robin`/`srs`/`fixed_ids`）。`family_clustered` 或 `disaster_unit=family` 的 `single_disaster` 另需 `family_count`（1..=`universe_n`）；request 没有任何 family-based kind 时 `family_count` 必须缺席。`srs` 另需非空 `selection_seed`；`fixed_ids` 另需唯一、每项 < `universe_n`、长度 >= `n_values` 最大项的整数数组 `anchor_order`（保持给定顺序）。字段放错模式、legacy kind 带新字段、新 kind 带别的 kind 字段（包括 `q`/`k` 出现在新 kind 上）都是 typed error；legacy `independent` 与 `fixed_k` 之间旧的 `q`/`k` 交叉忽略规则原样保留。请求级新字段在 `res1-anchor-sim-request-1` 上属于已知字段：显式 `null` 按缺省处理，但非 null 值出现在纯 legacy request 上不再被「未知字段忽略」吞掉，而是 typed error。新 kind 的参数全部必填：`family_clustered` 的 `affected_family_prob`、`family_q_low`、`family_q_high`（均在 [0,1]，low <= high）；`single_disaster` 的 `base_q`、`disaster_unit`（`task`/`family`）、`disaster_prob`（均在 [0,1]）；`run_noise` 的 `run_count`（1..=64）、`aggregation`（`any_fail`/`majority_fail`/`all_fail`）、`run_shift_prob`、`run_q_low`、`run_q_high`（均在 [0,1]，low <= high）。`majority_fail` 是严格多于 `run_count / 2` 次失败，偶数 `run_count` 的平局不算失败；`run_count=1` 时三种聚合重合。

新 kind 的生成过程：universe `U = {0..universe_n-1}` 按 `family(i) = i mod family_count` 分成 `family_count` 个 family（前 `universe_n mod family_count` 个大小为 ceil，其余 floor）；anchor 集 `A(n)` 由 `anchor_selection` 决定，`round_robin` 取 `{0..n-1}`、`srs` 用 `selection_seed` 无放回抽样、`fixed_ids` 取 `anchor_order` 前 `n` 项，`round_robin` 与 `fixed_ids` 跨 n 嵌套而 `srs` 不嵌套。`family_clustered` 每 replicate 为每个 family 抽 `Z_f ~ Bern(affected_family_prob)`，任务按 `u_i < family_q_high`（`Z=1`）或 `< family_q_low`（`Z=0`）退化；`single_disaster` 先按 `base_q` 逐任务退化，再以 `disaster_prob` 抽一次灾难并按 `disaster_unit` 均匀取位点、把该 unit 内任务置退化（severity 固定 1），退化集是 `R = base ∪ disaster unit` 的并集，unit 内已由 `base_q` 退化的任务只计一次；`run_noise` 每个 replicate 有 `run_count` 个嵌套 run，每 run 共享一个 `Bern(run_shift_prob)` regime，任务按 `aggregation` 汇总各 run 的 trial。point 一律是 `100 * degraded / n`，estimand 是冻结 anchor 集的退化率，不是 `|R| / universe_n`。

模拟确定但不是随机抽样：legacy 每个 replicate 的 PRNG seed 只由 `sha256(seed + "\n" + n + "\n" + replicate_index)` 派生；新 kind 使用五条按 purpose 前缀派生的 n-invariant 流（`universe-task`、`family`、`disaster`、`run`、`trial`），anchor 选择另用 `anchor-selection` 流（keyed on `selection_seed` 与 `n`）。PRNG 为 std-only splitmix64，取 digest 前 8 字节大端作为初始 state，不用系统随机、时间或进程熵，因此同一 request 与同一二进制逐字节复现。同一 `n` 下 legacy cell 仍复用同一组 uniform（common random numbers）。`family_clustered` 与 `single_disaster` 都从 universe-task 流抽任务残差：当 `family_q_low == base_q` 时，`family_clustered` 的 `affected_family_prob=0` 与 `single_disaster` 的 `disaster_prob=0` 逐 replicate 看到同一退化集；阈值不同时两者退化集不同，不构成配对。`run_noise` 只用 run/trial 流，从不读 universe-task。因此以下比较都不是 CRN 配对：legacy 与任一新 kind、`family_clustered` 与 `single_disaster`（除上述 `family_q_low == base_q` 的零效应角落）、任一新 kind 与 `run_noise`、SRS anchor 跨 `n` 或跨 `selection_seed`、以及 legacy 跨 `n`。legacy 与新 kind 的流不同，混合请求不构成跨模型配对，CRN 也不是跨结构不同模型的方差保证。每个 replicate 生成退化事件后 point estimate 为 `100 * degraded / n` 百分点；`q=0`、`q=1`、`fixed_k` 与各新参数角落的行为与 seed 无关或只由显式参数决定。

单侧 exact 上界：`k=0` 用闭式 `U = 1 - alpha^(1/n)`，`k=n` 返回 1，其余用 log-space 的二项 CDF（log-sum-exp 累加，避免下溢）加二分求「满足 `P(X <= k; n, p) >= alpha` 的最大 `p`」；全程不用正态近似。该上界是 iid 任务规则，在 `family_clustered`/`run_noise` 的过散下对 anchor 退化率是 anti-conservative，本轮不实现 corrected bound，报告里以 caveat 标注。决策：`point_only_rejects` 下 `point > delta_pp` 记 reject，否则 `upper > delta_pp` 记 C1，否则 C2-eligible；`point_or_upper_rejects` 下 `upper > delta_pp` 记 reject，否则 C2-eligible。后者是 S2 T-03 规则列的直译（REJECT iff upper > δ），没有 C1 分支，因此该规则下 `c1_rate` 恒为 0，`c2_rate` 也不是 T-03 暂定列把 `point <= δ < upper` 记 C1 的读法；两种读法都未获 owner 签署。比例用 `count/replicates`，另报 `mean_point_pp`、`mean_upper_pp` 与比例的 Wilson 95% 区间（`z=1.959963984540054`，与 `--stats` 同式；边界 1e-12 内吸附到 0/1）；`fixed_k` 的 replicate 完全确定且相同，不是独立 Bernoulli 试验，因此 `fixed_k` cell 的区间直接给退化 `[rate, rate]`，不报 Wilson 伪重复。新 kind 一律报 Wilson 区间，包括退化参数角落；这些区间是 replicate 级 Monte Carlo 摘要，不是对真实任务集的置信陈述。

输出 cell 按 `n_values`、`delta_pp`、`rules`、`models` 的输入顺序嵌套排列，key 为这四元组；cell 键集与 legacy 完全相同（14 个键，不新增 `design_effect`/`represented_families`/`n_eff`）。`--json` 输出 `schema_version`、`source`、`request_digest`、`cells` 与 `caveats`。`request_digest` 是规范化 request 的 SHA-256：只看已知字段，字段重排、JSON 空白与未知字段都不改变 digest；`min_anchor_n` 与新请求级字段只在存在时插入（绝不插 null），`anchor_order` 是顺序数组、canonical JSON 只排序对象键，因此顺序本身进 digest；model 对象按 kind 只序列化自身字段（`family_clustered` 为 id/kind/affected_family_prob/family_q_low/family_q_high，`single_disaster` 为 id/kind/base_q/disaster_unit/disaster_prob，`run_noise` 为 id/kind/run_count/aggregation/run_shift_prob/run_q_low/run_q_high）。`cells[]` 每项含 `n`、`delta_pp`、`rule`、`model_id`、`replicates`、`reject_rate`、`c1_rate`、`c2_rate`、`reject_ci`/`c1_ci`/`c2_ci`（`{low, high}`）、`mean_point_pp`、`mean_upper_pp` 与 `status`。`caveats` 在纯 legacy request 上固定为 `simulation_not_measurement`、`models_are_injected_assumptions`、`thresholds_are_inputs_not_signed`、`not_a_power_proof`、`point_or_upper_is_literal_t03_row`、`min_anchor_n_is_display_only` 六条且顺序不变；含新 kind 时在六条之后追加 `family_clustered_icc_is_declared_not_estimated`、`single_disaster_is_uniform_single_site`、`run_noise_k_reduces_measurement_variance_only`、`cp_upper_is_iid_rule_under_overdispersion`、`new_kind_intervals_are_replicate_level`、`universe_parameters_are_unsigned_inputs`，legacy 与新 kind 混合时再追加 `mixed_kinds_are_not_cross_model_paired`。

退出码：文件缺失、坏 JSON、未知 schema、缺必填、类型/范围/枚举/重复 id、新字段与 kind 错配、`universe_n` 不覆盖最大 n、`family_count` 缺失或多余、selection 字段错配、`anchor_order` 重复/越界/长度不足退出 1；`--res1-anchor-sim` 缺值或多出 positional 参数退出 2；它必须单独使用（只允许 `--json` 同伴），与 suite/run-all/ledger/compare/history/out/fetch/audit/stats/res1-plan/res1-check/res1-anchor-manifest 等任何其他 flag 混用退出 2。人类摘要每个 cell 一行，给 n/delta/rule/model、reject/c1/c2、mean point/mean upper 与 status。

下面是一个可完整复现的 2 个 n、2 条 rule、2 个 model 的 legacy request：

```json
{
  "schema_version": "res1-anchor-sim-request-1",
  "seed": "s2-pilot-seed-1",
  "replicates": 200,
  "alpha": 0.05,
  "n_values": [5, 29],
  "delta_pp": [10],
  "rules": ["point_only_rejects", "point_or_upper_rejects"],
  "models": [
    {"id": "never-degrades", "kind": "independent", "q": 0},
    {"id": "always-degrades", "kind": "independent", "q": 1}
  ],
  "min_anchor_n": 29
}
```

```text
RES-1 anchor simulation: /tmp/res1-anchor-sim-request.json (res1-anchor-sim-1)
request_digest: 969df6c73d1927d2fa0b0d4cd3fa4282b11833c846916df744dd8450de1097f6
n=5 delta=10pp rule=point_only_rejects model=never-degrades reject=0.0000 c1=1.0000 c2=0.0000 mean_point=0.00pp mean_upper=45.07pp status=below_min_anchor_n
n=5 delta=10pp rule=point_only_rejects model=always-degrades reject=1.0000 c1=0.0000 c2=0.0000 mean_point=100.00pp mean_upper=100.00pp status=below_min_anchor_n
n=5 delta=10pp rule=point_or_upper_rejects model=never-degrades reject=1.0000 c1=0.0000 c2=0.0000 mean_point=0.00pp mean_upper=45.07pp status=below_min_anchor_n
n=5 delta=10pp rule=point_or_upper_rejects model=always-degrades reject=1.0000 c1=0.0000 c2=0.0000 mean_point=100.00pp mean_upper=100.00pp status=below_min_anchor_n
n=29 delta=10pp rule=point_only_rejects model=never-degrades reject=0.0000 c1=0.0000 c2=1.0000 mean_point=0.00pp mean_upper=9.81pp status=ok
n=29 delta=10pp rule=point_only_rejects model=always-degrades reject=1.0000 c1=0.0000 c2=0.0000 mean_point=100.00pp mean_upper=100.00pp status=ok
n=29 delta=10pp rule=point_or_upper_rejects model=never-degrades reject=0.0000 c1=0.0000 c2=1.0000 mean_point=0.00pp mean_upper=9.81pp status=ok
n=29 delta=10pp rule=point_or_upper_rejects model=always-degrades reject=1.0000 c1=0.0000 c2=0.0000 mean_point=100.00pp mean_upper=100.00pp status=ok
caveat: simulation_not_measurement: ...
simulation of injected models only: not a measurement, not a power proof, and not an owner-signed threshold
```

下面是一个混合 legacy 与新 kind 的 request（`universe_n=12`、4 个 family、round-robin anchor；含 M3/M4/M5 各一个模型），其 digest 与 8 行输出由 `tests/res1_anchor_sim.rs` 的 golden 测试冻结：

```json
{
  "schema_version": "res1-anchor-sim-request-1",
  "seed": "m3-m5-example-seed",
  "replicates": 200,
  "alpha": 0.05,
  "n_values": [5, 10],
  "delta_pp": [10],
  "rules": ["point_only_rejects"],
  "universe_n": 12,
  "family_count": 4,
  "anchor_selection": "round_robin",
  "models": [
    {"id": "never-degrades", "kind": "independent", "q": 0},
    {"id": "family-effect", "kind": "family_clustered", "affected_family_prob": 0.5, "family_q_low": 0.05, "family_q_high": 0.8},
    {"id": "one-disaster", "kind": "single_disaster", "base_q": 0.05, "disaster_unit": "family", "disaster_prob": 1.0},
    {"id": "run-regime", "kind": "run_noise", "run_count": 3, "aggregation": "any_fail", "run_shift_prob": 0.2, "run_q_low": 0.05, "run_q_high": 0.5}
  ]
}
```

```text
RES-1 anchor simulation: /tmp/res1-anchor-sim-m3m5-request.json (res1-anchor-sim-1)
request_digest: b019d57008606d2b69242b020f007da83fdaf6c080c63c74083437bcc2f9d865
n=5 delta=10pp rule=point_only_rejects model=never-degrades reject=0.0000 c1=1.0000 c2=0.0000 mean_point=0.00pp mean_upper=45.07pp status=ok
n=5 delta=10pp rule=point_only_rejects model=family-effect reject=0.8900 c1=0.1100 c2=0.0000 mean_point=43.60pp mean_upper=79.52pp status=ok
n=5 delta=10pp rule=point_only_rejects model=one-disaster reject=1.0000 c1=0.0000 c2=0.0000 mean_point=29.00pp mean_upper=72.37pp status=ok
n=5 delta=10pp rule=point_only_rejects model=run-regime reject=0.7950 c1=0.2050 c2=0.0000 mean_point=35.30pp mean_upper=73.73pp status=ok
n=10 delta=10pp rule=point_only_rejects model=never-degrades reject=0.0000 c1=1.0000 c2=0.0000 mean_point=0.00pp mean_upper=25.89pp status=ok
n=10 delta=10pp rule=point_only_rejects model=family-effect reject=0.8650 c1=0.1350 c2=0.0000 mean_point=43.65pp mean_upper=69.93pp status=ok
n=10 delta=10pp rule=point_only_rejects model=one-disaster reject=1.0000 c1=0.0000 c2=0.0000 mean_point=29.30pp mean_upper=59.70pp status=ok
n=10 delta=10pp rule=point_only_rejects model=run-regime reject=0.7300 c1=0.2700 c2=0.0000 mean_point=35.55pp mean_upper=62.36pp status=ok
caveat: simulation_not_measurement: ...
simulation of injected models only: not a measurement, not a power proof, and not an owner-signed threshold
```

边界：`q`、`fixed_k` 与 M3/M4/M5 的全部参数都是注入的退化假设，不是拟合参数；比例只描述这个模拟集合，不是任何真实模型或任务集的实测，不是 power calculation，不能保证真实效应会被检出，也不能充当 claim grade 的证据。`alpha`（限定在 (0, 0.5]）、`delta_pp`、`n_values`、`rules`、`universe_n`、`family_count`、`anchor_selection`、`selection_seed` 与 `anchor_order` 都是 request 输入，不是 owner 签署的 RES-1 阈值，本命令不签署、不批准、不改变任何阈值。新 kind 的 ICC/design effect、命中概率与有效 n 都由声明参数解析决定，不在 cell 里输出；`family(i) = i mod family_count` 只是结构替身，不是实测 task pool，`round_robin` 不是概率抽样、`srs` 也不是对任何真实 universe 的概率样本、`fixed_ids` 只是回放外部映射；family 与 anchor selection 都未在本命令中实测。在 `family_clustered`/`run_noise` 的过散下 exact CP 上界是 iid 规则、偏 anti-conservative；`run_count` 只缩小测量方差、不扩大 anchor 样本，`run_count < 3` 不能报 ICC；`single_disaster` 是单一位点、均匀、severity=1 的注入，不是检测能力。同一 `n` 下 legacy cell 共用随机流，跨 rule/delta/model 的差异是配对比较；`family_clustered` 与 `single_disaster` 在 `family_q_low == base_q` 时共享 universe-task 退化集，其余新 kind 组合不配对（`run_noise` 只用 run/trial 流），与 legacy 也不配对，混合请求不构成跨模型配对。`fixed_k` 的区间是退化区间；`independent` 与新 kind 的 Wilson 区间把 replicates 当作独立试验，不建模任务间相关性，区间可能偏窄，新 kind 的角落参数下更会高估精度。`min_anchor_n` 只改 status 标注，不参与模拟。`point_or_upper_rejects` 只编码 T-03 规则列的直译，尚未解决它与暂定 C1 读法的矛盾。它有别于 `--res1-plan`（算 planning 数值）与 `--res1-anchor-manifest`（生成确定性 task 集合），三者互不替代，也不替代 RES-1 设计与 owner 决策。

## 真实任务 smoke

`--real` 跑 BigCodeBench v0.1.4 的 `BigCodeBench/0`：baseline 是函数桩，candidate 是 canonical solution；同一套 unittest 在 `python3 -I` 的临时目录里执行。结果是 baseline FAIL、candidate PASS，因为只有一个 case、没有 anchor/transfer，最高只能 C1。

```text
RES-0 real smoke: BigCodeBench/0 (BigCodeBench v0.1.4, Apache-2.0)
baseline: FAIL (exit Some(1))
candidate: PASS (exit Some(0))
claim_grade: C1 (single case; anchor/transfer NOT_RUN)
decision: ACCEPT
```

fixture 在 `fixtures/real/bigcodebench_0.json`，只含一个任务，来源与许可见字段；这是 smoke，不是 BigCodeBench 全量跑分。

## 22 条真实 suite：split/verifier harness smoke

`--real-suite` 合并 BigCodeBench v0.1.4 的 18 个 stdlib-only 任务（12 gate + 6 anchor）与 Aider Polyglot 仓收录的 4 个 Exercism Python 练习（4 个 runner case）。baseline 按 split 区分：gate 与 runner case 用函数桩（`complete_prompt`），anchor 用 canonical solution；candidate 全部使用该 case 的 canonical solution。这个 suite 只验证 split 分类、unittest runner 与报告字段能跑通，不是 RSI 改进或模型能力证据。

关键限制：

- anchor 的 baseline 与 candidate 是同一份 canonical code，`6/6 -> 6/6` 是 same-code sanity check，不是保留证据；报告记 `anchor_measured=false`、`anchor_retained=false`。
- 4 个 transfer 槽位的 candidate 是该 case 自己的 canonical solution，不是同一个改动；报告记 `attribution.single_change=false`，transfer 增量只作 runner/verifier smoke，不支撑 C3。
- verifier 是 benchmark 自带的 unittest，不是 candidate-owned；报告记录 `verifier`、`independent` 与 `same_source`。
- 因此本 suite 的 claim grade 封顶 C1；C2/C3 由玩具 evaluator 的共享 candidate skill 覆盖。`--shared-suite` 只演示 C3 的判定字段，因为候选代码与 verifier 同进程执行，claim 同样封顶 C1；`--isolated-suite` 把候选放进可信 runner 下的嵌套 Python worker 进程，expected 由父进程运行时计算且不落盘，是在本地机制层面可达到 C3 的演示，但它仍是 synthetic fixture，不是公共 benchmark 或模型能力证据。三者都不是公共 benchmark 证据。

执行方式按 case 区分：BigCodeBench 把代码、测试与 `unittest.main` 拼进 `run.py`，用 `python3 -I run.py`；Aider 的模块题写 `<module>.py` 与 `<module>_test.py`，用 `python3 -s -B -m unittest -q <module>_test.py`（不能用 `-I`，否则当前目录不在 `sys.path`，本地模块导入失败）。runner 只在 unittest 实际打印 `Ran N tests` 时判 PASS/FAIL；没有该摘要的 harness 失败记 `measurement_failure`，从 gain 分母排除并写入 `measurement_failures`。

```text
RES-0 real suite: BigCodeBench v0.1.4 + Exercism Python track (Aider Polyglot copy): split/verifier harness smoke (Mixed: BigCodeBench Apache-2.0 + Exercism Python track MIT, 22 cases)
gate: 0/12 -> 12/12
anchor: 6/6 -> 6/6 (same-code sanity check, not retention)
transfer: 0/4 -> 4/4 (runner smoke, not attributable transfer)
anchor measured: false (6 same-code cases; regressions: [])
verifier: benchmark-supplied unittest (BigCodeBench + Exercism snapshots; not candidate-owned) (independent: true, same_source: true)
attribution: single_change=false, confounders=3
claim_grade: C1 (22 cases; transfer split ran (4 measured cases, gain 4); anchor NOT_RUN: 6 of 6 measured anchor cases use candidate code as baseline; no shared candidate change (per-case canonical solutions); transfer delta is a verifier smoke; verifier and candidate share a benchmark snapshot; ...)
decision: ACCEPT
```

gate 有增益、runner 能跑通；但 anchor 是 same-code、transfer 不是共享改动、verifier 与 candidate 同源，所以只给 C1。它仍不是模型能力证据：candidate 是人工提供的逐 case canonical solution，不是 Agent 产出；suite 也只是一个固定样本。

fixture 在 `fixtures/real/bigcodebench_suite.json`（18 条，Apache-2.0）与 `fixtures/real/aider_polyglot_transfer.json`（4 条，Exercism Python track，MIT）；每条 case 记录 `source`/`license`/`url`，Aider case 另保留完整 `.docs/instructions.md`，并 pin 到 Aider Polyglot commit `7e0611e77b54e2dea774cdc0aa00cf9f7ed6144f` 与内容 SHA-256。`fixtures::combined_suite()` 负责合并并写入混合来源。BigCodeBench/30 的测试写固定路径 `/tmp/test_data.json`，所以 `run_suite` 用进程内互斥锁串行化，避免同一进程内并行 suite 互相删除夹具；跨进程并发仍不受保护，demo 不承诺这种用法。

## 评测集目录与 `--fetch-dataset`

仓内嵌 [`datasets/catalog.json`](datasets/catalog.json)（`res0-dataset-catalog-1`，生成于 2026-11-11）登记 56 条评测集：direct 23、builtin 1、git 7、docker 8、gated 6、blocked 11。目录只含元数据、固定 revision 的 URL 与逐文件字节/哈希，不复制第三方 question/gold。其中 11 条 direct 组成 RES-0 核心集，合计 14,817,211 字节（约 14.1 MiB），覆盖 coding、agentic coding、tool-call、general agent、reasoning、math、knowledge 与 instruction-following；23 条 direct 合计 37,974,570 字节。2026-11-11 已把 23 条 direct 全部由本轮 acquisition 落到仓外 `/Users/80417957/Documents/datasets/orsi-eval`，也可用 `--fetch-dataset` 复现；但这不等于「全部 56 条已下载」：gated、docker、git 与 blocked 只登记获取方式和阻塞点，不下载，也不保证离线可运行。

`--list-datasets` 不联网，人类表格列为 id/category/acquisition/size/files/license/gated，表头另给总条数、direct 条数、fully pinned 条数与 core 字节数；`--list-datasets --json` 输出完整的 `res0-dataset-catalog-1` 目录 JSON（条目保留 files/requirements/verifier/adoption/notes）。23 条 direct 的全部 69 个文件都有 64 位 SHA-256；2026-11-11 已把 23 条 direct 全部获取到仓外 `/Users/80417957/Documents/datasets/orsi-eval`，共 37,974,570 字节，`--fetch-dataset` 可按同一 catalog 复现。gated、docker、git 与 blocked 仍只登记，不下载；12 条 direct 是 parquet，当前 Rust 侧没有 parser。

`--fetch-dataset <id> --dataset-dir <dir>` 只接受 `acquisition=direct`。目标必须解析到仓库外（复用 `repo_guard`：构建 checkout 加目标祖先中的 `.git` 或 workspace `Cargo.toml`，包括 `..` 穿越与符号链接），写入 `<dir>/<id>/<path>`。每个文件先写唯一同目录 `.part`，用 `curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --max-redirs 5 --max-time 300 --max-filesize 209715200 --output <part>` 下载，再流式复算 SHA-256 与字节数；有 pin 时哈希不符、无 pin 时字节数不符，删除本次 `.part` 并退出 1。全部文件通过后才开始逐个 rename 到最终路径，rename 后回读复算；发布是逐文件的，rename 中途失败或最后写 `MANIFEST.json` 失败时可能留下已发布的数据文件（不会保留本次的 `.part`），重跑可修复；`--force` 覆盖中途失败时旧 `MANIFEST.json` 可能保留旧文件哈希，后续 `--verify-datasets` 会把这些差异作为 `manifest_warning` 报出。成功后写 `MANIFEST.json`（`res0-dataset-manifest-1`，含 catalog schema、id、source、license、revision、逐文件 path/url/bytes/实测 sha256、`fetched_at` 与 `last_verified_at`；全部文件 kept 时保留原 `fetched_at`，只更新 `last_verified_at`）。`bfcl-v3-multiple`、`bfcl-v3-live-simple` 与 `bfcl-v3-parallel` 这三个 direct 条目额外重建 `SHA256SUMS`（两行 `<sha256>  <relative path>`）与 `REVISION`（catalog revision 一行），供 `--tool-suite --bfcl-category` 读取；sidecar 是命令自有输出，每次成功获取都重建，其他条目不写这两个文件。`--json` 输出 `res0-dataset-fetch-1` 报告（id/name/source/license/revision/target/files/bytes/gated/offline/caveats）。

已有目标文件的哈希与 pin 一致时不重新下载；不一致（或条目无 pin）时默认拒绝并退出 1。`--force` 只允许覆盖该条目列出的文件，不删除无关文件或已有 `.part`；BFCL category 的 `SHA256SUMS`/`REVISION` sidecar 是命令自有输出，成功获取时无论是否 `--force` 都重建。缺 `--dataset-dir`、`--fetch-dataset` 缺值、与 suite/`--run-all`/`--fetch-bfcl`/`--ledger`/`--compare`/`--history`/`--out`/`--list-datasets` 混用退出 2；未知 id、非 direct、哈希/字节不符、仓内目标退出 1。`--force` 仍可与 `--fetch-bfcl` 同用。BFCL v3 simple 是 `builtin`，继续走 `--fetch-bfcl`，不进 `--fetch-dataset`。

数据是第三方内容：fetch 是本地获取与哈希留档，不是 provenance attestation，也不构成许可结论；各条 license 按 catalog 记录，再分发与本地评测仍需确认。gated（GAIA、HLE、GPQA、AppWorld、WorkArena、PaperBench）、docker（Terminal-Bench 2.1、OSWorld、WebArena 等）、git 与 blocked（LiveCodeBench、APPS、CodeContests 等）只登记，不下载；`offline` 字段描述数据或评测能否离线，不等于「已下载」。调研、逐条阻塞点与 gap 见 [行业评测集目录与调研](../../.agents/research/2026-11-11-industry-eval-datasets.md)。

## 评测集批量获取与校验

`--fetch-all-datasets --dataset-dir <dir>` 通过 `Catalog::cli()` 加载 catalog（默认内嵌；`ORSI_EVAL_DATASET_CATALOG_PATH` 只是测试/开发覆盖，设置后同样替换 `--list-datasets`/`--fetch-dataset`/`--fetch-all-datasets`/`--verify-datasets` 使用的目录），过滤 `acquisition=direct`（当前 23 条），逐条调用 `--fetch-dataset` 的同一获取路径写入 `<dir>/<id>/<path>`；默认在单条失败后继续并汇总，`--fail-fast` 在首个失败处停止。它必须同时给出 `--dataset-dir`，仓外校验复用 `repo_guard`，`--force` 的语义与 `--fetch-dataset` 完全一致（只决定该条目列出的文件能否覆盖，不删除无关文件或既有 `.part`）。报告为 `res0-dataset-fetch-all-1`，每行对应一个**已尝试**条目（`--fail-fast` 会截断，未尝试条目不出现）：`dataset_dir`、`catalog`（schema_version/generated_at/sha256/source/path）、`requested`（direct 条目总数）、`attempted`（本次实际尝试数）、`fetched`（完成条目数，等于 kept + downloaded）、`kept_entries`、`downloaded_entries`、`failed`、`stopped`、`total_bytes`（已尝试条目中位于最终路径且匹配 pin 的字节和，包含 kept）、`downloaded_bytes`（本次实际传输的字节数）、`entries[{id,status:"fetched"|"kept"|"failed",files,bytes,downloaded_bytes,error?}]`、`caveats`。已存在且哈希匹配的文件记为 `kept`，有实际下载的条目记为 `fetched`；`files`/`bytes` 统计条目最终路径上匹配 pin 的 catalog 文件，失败条目报告磁盘上残留的匹配子集（可能来自部分发布或既有 kept 文件），不再固定写 0，而 `downloaded_bytes` 只为完成条目统计——`total_bytes` 不是本次传输量。每条成功条目仍写自己的 `MANIFEST.json`：全 kept 时保留原 `fetched_at`，只更新 `last_verified_at`（没有旧 manifest 时 `fetched_at` 退化为本次记录时间）；BFCL category 条目另重建 `SHA256SUMS`/`REVISION`；命令不写目录级 manifest，也不维护历史顶层 `MANIFEST.json`；条目间没有目录级原子发布：条目按顺序逐条发布，失败或崩溃可能留下前几条已完成、后几条缺失或单条部分发布，重新执行即可修复。人类输出表为 id/status/files/bytes/downloaded/error。任一条失败最终退出 1，全部成功退出 0，目录/仓内等前置错误退出 1，缺值或冲突退出 2。

`--verify-datasets --dataset-dir <dir>` 不写文件、不联网：加载 catalog，逐 direct 条目、逐文件检查存在、字节数与 SHA-256，全部通过才计 `ok`；条目状态优先级为 `missing > mismatch > unpinned > ok`，无 catalog SHA-256 的文件只校验字节数并让该条目成为 `unpinned`。校验按 64 KiB 块流式哈希，不把数据文件整份读入内存。路径按精确大小写逐段匹配：在大小写不敏感文件系统上，catalog 路径与磁盘大小写不同会记为 `missing`（并入 problem 说明磁盘上的大小写变体）；条目目录或中间路径组件是符号链接时拒绝跟随并记为 `mismatch`，末段也必须是 regular file。可选读取 `<dir>/<id>/MANIFEST.json`，但只在它是 regular file 且不超过 `MAX_MANIFEST_BYTES`（1 MiB）时读取，否则产生 `manifest_warning`；manifest 不是权威：损坏、超大、schema/id/revision/source/license/catalog_schema_version/逐文件 url/字节/hash 与 catalog 或实测不符都只产生 `manifest_warning` problem，不改变字节状态，也不影响退出码；`manifest_warnings` 统计含 manifest 警告的条目数。额外文件、`.part` 文件与缺失的 per-dataset manifest 不判失败；若目录根存在历史顶层 `MANIFEST.json`，只追加 legacy caveat，不校验也不刷新。人类输出表为 id/status/files/bytes/first problem；`--json` 输出完整 `res0-dataset-verify-1` 报告（`dataset_dir`、`catalog`、`verified`、`missing`、`mismatch`、`unpinned`、`manifest_warnings`、`total_bytes`、`entries[{id,status,files,bytes,problems[]}]`、`caveats`）。catalog pin 的大写十六进制在加载时规范化为小写，manifest 的 SHA-256 比较也不区分大小写。全部 `ok` 退出 0；任一 `missing`/`mismatch`/`unpinned` 退出 1；目录不存在、目录不可读或仓内目标退出 1；缺值或冲突退出 2。

`--fetch-all-datasets` 与 `--verify-datasets` 互斥，二者都必须有 `--dataset-dir`，并与 `--list-datasets`、`--fetch-dataset`、`--fetch-bfcl`、suite/`--run-all`、`--ledger`、`--compare`、`--history`、`--out`、`--candidate*` 等混用时退出 2。`--fail-fast` 只允许与 `--fetch-all-datasets` 同用；`--force` 只允许与 `--fetch-bfcl`、`--fetch-dataset` 或 `--fetch-all-datasets` 同用，`--verify-datasets --force` 退出 2。未知 flag 与 `--flag=value` 形式仍退出 2。测试与 catalog 开发可用 `ORSI_EVAL_DATASET_CATALOG_PATH` 指向一份合成 catalog；设置后它替换所有 dataset 命令的内嵌目录，报告里的 `catalog.source=override` 与 `catalog.path` 会记录这一事实，未设置时使用内嵌目录（`catalog.source=embedded`）。

两条命令都只处理 `acquisition=direct`：builtin BFCL 继续走 `--fetch-bfcl`，gated/docker/git/blocked 不会被请求。校验只证明本地字节与 catalog pin 一致，不是上游 attestation，不证明 verifier、许可或可再分发；批量获取也不是目录级原子操作，重跑可修复。12 条 direct 仍含 parquet，当前 Rust 侧没有 parser：获得到位不等于可直接消费。2026-11-12 对仓外 `/Users/80417957/Documents/datasets/orsi-eval` 实跑 `--verify-datasets`：23 条 direct 全部 `ok`、69 个文件、37,974,570 字节、0 个 manifest warning、退出 0；同一目录再跑 `--fetch-all-datasets`：23 条全部完成（已有同哈希文件记 `kept`、未重新下载；`kept_entries=23`、`downloaded_entries=0`、`downloaded_bytes=0`），退出 0。

## BFCL v3 simple 数据获取（`--fetch-bfcl`）

`--fetch-bfcl <dir>` 按固定 Hugging Face revision 下载 BFCL v3 simple 的两个文件到仓外目录，并写 `SHA256SUMS` 与 `REVISION` sidecar，供 `--tool-suite` 复现同一数据集身份。固定 pin 为 revision `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda`、`BFCL_v3_simple.json` SHA-256 `fbc37b2ad252bf9af985582e0e07b456173fe627d957491472ea9cef5fb83158`、`possible_answer/BFCL_v3_simple.json` SHA-256 `2911a2bc00df82c4f999ffa64fedb0164cb88e96212ffa5972087eb91fd496ee`；成功报告 schema 为 `res0-bfcl-fetch-2`（`source`、`target`、`revision`、`files[{name,bytes,sha256}]`、`sha256sums_written`、`revision_written`、`forced`、`license`、`attestation`、`caveats`），`--json` 输出该报告，license 与 attestation 限定随报告一起留档；`forced` 表示本次是否真的需要并使用了 `--force`（数据文件字节已匹配时为 false，即使命令传了 `--force`）。

下载用 `curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --max-redirs 5 --max-time 300 --max-filesize 10485760 --output <part>` 子进程：`-q` 忽略 `.curlrc`，`--proto`/`--proto-redir =https` 禁止传输层降级，重定向与响应大小有上限；Hugging Face 源还要求 revision 是 40 位十六进制，避免把非 commit 形态拼进 URL。每次获取写唯一的同目录 `.part` 临时文件（pid、进程内计数器与纳秒后缀），逐文件流式复算 SHA-256，不整文件读入内存；不匹配删除本次临时文件并退出 1。两个文件都通过后才 rename 到目标，rename 后再读取目标复算哈希，不一致删除该目标并退出 1。两个 sidecar 在数据 rename 前先完整写入唯一临时文件，数据发布后才 rename 为 `SHA256SUMS` 与 `REVISION`，因此 sidecar 暂存失败不会留下新数据缺 sidecar；sidecar 内容为两行 `<sha256>  <relative path>` 与一行 revision，目标目录不存在时创建，文件与父目录 best-effort fsync。发布不是目录级原子操作：在两次数据 rename 之间或在 sidecar commit 之前崩溃，可能留下一个新一旧的数据文件或新数据缺 sidecar，重新执行可修复。数据是第三方内容：HF dataset card 标 `license=apache-2.0`，但再分发仍需法务确认；fetch 命令只是本地获取与哈希校验，不是 attestation，也不改变 tool-suite 的 C1 定位。

目标必须在仓库外：运行时先 canonicalize（目标不存在时解析最近的已存在祖先并拼回其余部分），再检查目标是否落在构建 checkout 或目标祖先中发现的任何 checkout（`.git` 或带 `[workspace]` 的 `Cargo.toml`）内；仓内路径（含 `..` 穿越与指向仓内的符号链接）按 typed error 退出 1，且不创建任何文件。`possible_answer` 必须是真实目录：已有符号链接、或解析后落在 target 之外，都在下载前按 typed error 拒绝；两个 sidecar 的最终路径若是目录也在下载前拒绝。已存在数据文件与 pin 不同时默认拒绝覆盖并退出 1；`--force` 只决定这两个数据文件能否替换。`SHA256SUMS`、`REVISION` 与本次 `.part` 是命令自有输出：sidecar 每次成功获取都会重建，命令不删除目标目录中已有的 `.part` 或其他文件。`--force` 只能与 `--fetch-bfcl` 同用。缺 `--fetch-bfcl` 值、与任何 suite 模式（含 `--tool-suite`/`--run-all`）、`--ledger`、`--compare`、`--history`、`--out` 或 compare 过滤参数混用退出 2；目录不可用、源文件缺失、curl 失败、哈希不匹配、非法 revision、仓内路径、`possible_answer` 符号链接或 sidecar 目标非文件退出 1。

## BFCL v3 tool-call smoke（`--tool-suite`，simple/multiple/live-simple/parallel）

`--tool-suite` 读仓外的 BFCL v3 数据与一份 saved predictions JSONL，在 Rust 父进程做 derived expected-call 匹配。`--bfcl-category` 选择 `simple`（默认）、`multiple`、`live-simple` 或 `parallel`。它不调用模型、不执行 candidate 代码、不调用官方 BFCL AST checker，也不把 question 文本或 possible-answer 值复制进仓库。数据目录必须解析到仓库外：`--bfcl-data` 会先 canonicalize，仓内路径（含指向仓内的符号链接）直接按 typed error 拒绝。目录必须含所选类别的两个文件：

- `simple`：`<dir>/BFCL_v3_simple.json` 与 `<dir>/possible_answer/BFCL_v3_simple.json`；
- `multiple`：`<dir>/BFCL_v3_multiple.json` 与 `<dir>/possible_answer/BFCL_v3_multiple.json`；每行 `function` 必须声明 2-4 个函数，`ground_truth` 仍是 1 个函数对象、1 个 call；
- `live-simple`：`<dir>/BFCL_v3_live_simple.json` 与 `<dir>/possible_answer/BFCL_v3_live_simple.json`，结构与 `simple` 相同；
- `parallel`：`<dir>/BFCL_v3_parallel.json` 与 `<dir>/possible_answer/BFCL_v3_parallel.json`；每行 `function` 恰好 1 个函数，`ground_truth` 是 2-8 个单函数对象，每个对象恰好 1 个函数键且必须与 question schema name 精确相等，每个 expected call 保留自己的 alternatives。

`simple`/`live-simple`/`parallel` 的 question 必须恰好 1 个 function；`multiple` 必须 2-4 个，否则按 typed data error 退出 1。`parallel` 的 `ground_truth` 长度必须是 2-8，否则同样按 typed data error 退出 1。可选在 `<dir>/REVISION` 或 `<dir>/revision.txt` 放数据集 revision（trim 后写入报告的 `dataset.revision`）；不提供时为 `null`。可选 `<dir>/SHA256SUMS`：存在时必须列出所选类别的两个文件且哈希与文件字节一致，缺条目或不匹配按 typed data error 退出 1。报告记录两个文件的 SHA-256、`sha256sums_verified`、`pin_verified` 与所选类别的固定 pin（revision 均为 `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda`；`simple` 两文件 SHA-256 `fbc37b2a...` 与 `2911a2bc...`，`multiple` `aef16815...` 与 `244e00ce...`，`live-simple` `b398743e...` 与 `4a198878...`，`parallel` `fad375d6...` 与 `3af54bf0...`）；字节与所选类别的 pin 不一致时 `pin_verified=false`，并在 caveats 注明这是 unpinned copy，不当作文档化的数据集。`--fetch-bfcl` 只下载 `simple` 并使用同一 pin 自动生成 `SHA256SUMS` 与 `REVISION`；`multiple`/`live-simple`/`parallel` 走 `--fetch-dataset bfcl-v3-multiple|bfcl-v3-live-simple|bfcl-v3-parallel --dataset-dir <dir>`（catalog 已固定 revision 与逐文件 SHA-256），这些 category 条目在下载前预检 `SHA256SUMS`/`REVISION` 目标必须是缺失或普通文件（目录与符号链接直接失败），并预检 pinned 文件与 revision 条目，获取成功后自动写这两个 sidecar，因此干净获取即可复现 `sha256sums_verified=true` 与 pinned revision，不需要手工补 sidecar，也不会让这些可预检错误等到数据发布后才暴露。

predictions 是 JSONL，每行一个 case：

```json
{"id": "example_0", "calls": [{"name": "example_tool", "arguments": {"count": 3}}]}
```

缺失的 id 视为空 calls；空文件合法（所有选中 case 都是空 calls）。`simple`/`multiple`/`live-simple` 的 candidate calls 必须恰好一个：零个或多个都判 FAIL。`multiple` 的 expected function 由 `possible_answer` 的 function name 在 question 的 2-4 个函数中选出，必须与某个 question schema name 精确相等（官方 `find_description` 语义）；distractor 函数不参与匹配，candidate 的单个 call 必须命中该期望函数。这与官方 BFCL v3 multiple 的 one-expected-call 选择语义一致，报告记 `matching_scope=expected_function_only`；`simple`/`live-simple` 只有一个 question function，按官方 `simple_function_checker` 的做法忽略 `possible_answer` 的 function key，分别记 `single_function` 与 `single_function_live`。`parallel` 要求 candidate call 数等于 expected call 数（2-8），并按 possible answers 顺序逐个贪心扫描仍未占用的 candidate（按 predictions 原顺序），找到第一个 function name 匹配且参数匹配的 call 就占用；找不到即整体失败。这是官方 `parallel_function_checker_no_order` 的贪心语义，报告记 `matching_scope=parallel_no_order_greedy`；它不是最大二分匹配，官方拒绝的组合不会被接受。parallel 的每个 expected call 函数键必须与唯一 question function 精确相等；candidate 仍可接受官方 `convert_func_name` 的 dotted→underscore 形态。匹配按官方 BFCL AST checker 在 parsed JSON 值层面的语义：function name 匹配 question schema 的 name（question schema 名与 possible_answer 名不同时，short possible_answer 名不再代替 schema 名）；`possible_answer` key 只用于 multiple 的期望函数选择，因此 multiple 中不精确的 answer name 按数据错误拒绝。参数按 schema type 检查 string/integer/float/boolean/array/tuple/dict/any：float 参数接受 int（官方 int→float 转换）；第一个非空 possible-answer 类型与 schema 类型不同时按官方 variable 语义处理（跳过 string/dict/list 特殊检查，只比较 allowed values）；string 用官方 `standardize_string`（去空格与 `,./-_*^`、转小写、单引号转双引号）；`dict` 参数把 `possible_answer[param]` 的 per-key 数组当 allowed values（多余 key 失败，缺 key 仅当该 key 的 allowed values 含 `""` 才允许）；array of dict 先比长度再逐元素套同样规则；普通数组要求长度与顺序一致，仅顶层字符串做标准化；alternatives 中的空串 `""` 按官方 `list_checker`/`list_dict_checker` 的迭代语义视为空数组 `[]`，因此 optional array 可用 `[]` 表示无值；null 只匹配 null；缺失 required 参数失败；缺失 optional 参数只有在 alternatives 含空串 `""` 时才允许；额外参数失败；所有归一化写入 `deviations`。非标准 schema type（例如 `object` 或 union type array）回退到旧的递归 matcher（允许 numeric string、对象键集合严格一致）；BFCL v3 simple 只使用标准类型。

抽样由 `--sample`（默认 30）与 `--seed`（默认 7）控制：对每个 id 计算 `sha256(id + 0x00 + decimal seed)`，按摘要排序取前 N；`sample.ids` 记录选中的 id，`sample.coverage = selected / available`。抽样不按难度挑题，也不保证与 predictions 文件中的 id 重合——predictions 可以只覆盖当前类别全集中的少数 id（simple 400、multiple 200、live-simple 258、parallel 200）。抽样确定且可从数据复算，因此 saved/hand-written candidate 的作者可以看到 same-UID 的仓外 gold 并只针对选中 id 写 call；报告把这一点写进 caveats，并记录 `predictions_sha256`（被评分 JSONL 的精确字节哈希）与可选的 `candidate_id`（`--candidate-id`），但这不是防污染机制。

报告逐 case 记 `expressible`：只有能从 alternatives 构造出 schema-valid candidate call list 时才为 true；`parallel` 要求每一条 expected call 都能构造，任何一条不可构造都记为 inexpressible。`sample.inexpressible` 是选中集中不可构造的 case 数，`sample.reachable = selected - inexpressible`，`dataset.expressible_cases` 是全量计数。这些是 derived-matcher reachability，不是官方 dataset ceiling；0 个不可构造不构成质量证据。报告同时给 `oracle` 两套 derived 自检：literal round-trip（possible_answer 名 + 字面值）与 schema-valid（schema name + per-key 第一个 allowed value），每个 expected call 各构造一条 candidate call；`parallel` 只有整条 candidate call list 通过时该 case 才计入，partial 成功不计。两套分数都不是官方 checker 输出。

报告 schema 为 `res0-tool-call-3`，新增顶层 `category`（`simple`/`multiple`/`live-simple`/`parallel`）与 `matching_scope`，其余旧字段保留；字段包括 `dataset`（name/revision/file hashes/sha256sums_verified/pin_verified/pinned hashes/expressible_cases）、`sample`（requested/selected/available/seed/ids/coverage/inexpressible/reachable）、`oracle`（round_trip_passed/round_trip_total/official_valid_passed/official_valid_total/semantic_mismatch_cases）、`baseline`（no-call，passed/total）、`candidate`（passed/total）、`gain`、`claim_grade`、`decision`、`caveats`、`gold_visibility=repo_external`、`candidate_authoring`（`--candidate-authoring`，默认 `hand_written`；自报）、`candidate_id`（可空）、`predictions_sha256`、`contamination_status=public_no_sealed`、`verifier=derived_expected_call_match`、`deviations` 与逐 case `results`（含 `expressible`）。claim 判定只有两档：`gain > 0` 为 C1/ACCEPT，`gain = 0`（或更差）为 C0/REJECT；anchor 与 transfer 都是 NOT_RUN，报告不会出现 C2/C3。

边界：这是单轮 function-call 匹配，不是 BFCL accuracy 或 leaderboard 分数（不调用官方 AST checker；不解析 Python/Java/JS call 文本；`multiple` 按官方 one-expected-call 选择语义只匹配 `possible_answer` 精确命名的期望函数，distractor 不参与，`simple`/`live-simple` 忽略 possible_answer key；`parallel` 是官方 no-order greedy 语义的 derived 实现，只覆盖 2-8 calls 的已解析 JSON 比较，不是官方 checker 本身；不模拟 per-model `underscore_to_dot` 策略，不递归处理 dict value 内的 nested dict，也不做超过官方一层 `items.type` 的 nested type check；对保留 dot 的模型接受 underscored schema 名是 derived relaxation）。tool 的 C1/C0 只表示单轮 tool-call correctness，不是 BFCL accuracy，不是 Agent 能力、模型能力或 RSI 证据；NOT_RUN 不是失败或 C0。gold 在仓外且 candidate 是 saved/hand-written caller，candidate 作者与 gold 同 UID 可读；数据全公开、无 sealed split，`live-simple` 与 `parallel` 也不是 sealed。BFCL 的 Hugging Face dataset card 标 Apache-2.0，但再分发与法务结论仍是 open gap，因此本仓不新增 embedded fixture，也不复制 question 文本或 possible-answer 值。`--tool-suite --ledger` 写一条 `tool` 记录并带 `category`；`--tool-suite` 需要外部数据，不能与 `--run-all`、其他 suite 模式或 `--run-all` 专用的 `--tool-predictions`/`--tool-sample`/`--tool-seed` 混用；`--bfcl-category` 只允许与 `--tool-suite` 同用。`--run-all` 通过 `--bfcl-data`/`--tool-predictions` 可选纳入本 suite（仍固定 simple，不接受 `--bfcl-category`）；未提供时 summary 保留 `tool` 行但为 `NOT_RUN`，且不写 ledger。tool 记录的 `measurement_id` 含 category、dataset revision、两个数据文件 SHA-256、`predictions_sha256`、tool schema/verifier/claim_scope/evidence_level、orsi 版本与排序 selected ids；`res0-ledger-4` 的 tool 记录同时持久化 `category`、两个文件哈希与 `dataset_pin_verified`/`dataset_sha256sums_verified`，因此无 `REVISION` sidecar 时不同数据副本也不会共享 measurement。旧记录没有 `category` 字段时按 `simple` 解释，但其已存 `measurement_id` 不含 category，`--compare` 会标 not comparable 而不是静默混用。

退出码：缺少 `--bfcl-data`/`--predictions` 值、`--bfcl-category` 缺值或非法值、`--sample`/`--seed` 非法或 `--sample 0`、`--tool-suite` 与其他 suite 模式或 `--run-all` 专用 tool 参数混用、`--bfcl-category` 脱离 `--tool-suite`（含与 `--run-all` 或任何 `--fetch-*` 混用）退出 2；`--tool-suite --ledger` 合法。`--run-all` 的 tool 参数缺少 `--bfcl-data` 或 `--tool-predictions`、`--tool-sample 0`、非整数值、或与 `--tool-suite` 的 `--predictions`/`--sample`/`--seed`/`--candidate-authoring`/`--candidate-id` 混用也退出 2。目录不存在/在仓内、questions/possible_answer 或 sidecar 解析到仓内、`possible_answer` 目录是符号链接、文件缺失、JSONL 坏行、重复 id、ground_truth 结构异常、SHA256SUMS 缺条目或不匹配等测量失败退出 1，不产生报告（`--out` 也不会落盘），也不写 ledger。

```text
RES-0 tool-call smoke: BFCL v3 simple (category simple, matching_scope single_function, revision not supplied)
sample: 30 requested, 30 selected of 400, seed 7, coverage 0.075
derived-matcher reachable: 30/30 (0 selected case(s) have no constructible schema-valid expected call; dataset expressible: 400/400)
derived oracle self-check: round-trip 394/400 expected calls, schema-valid 400/400 expected calls, semantic mismatches 6/400 cases
dataset integrity: SHA256SUMS verified: yes; pinned revision verified: yes (61fc0608cfd831fcfbbaa676ebdfef0ed963eeda)
baseline (no calls): 0/30
candidate: 1/30
gain: 1
verifier: derived_expected_call_match
claim_grade: C1 (single-turn; anchor/transfer NOT_RUN)
decision: ACCEPT
gold_visibility: repo_external, candidate_authoring: hand_written, contamination_status: public_no_sealed
```

## 14 条 synthetic shared-change suite：C3 判定机制演示（claim 封顶 C1）

`--shared-suite` 用一份 synthetic fixture 演示 C3 的判定机制（不是完整证据链）：同一个 candidate 代码改动横跨 gate/anchor/transfer 三个 split；anchor 的 baseline 是 baseline 代码，不是 candidate 自己；verifier 是 fixture 自带的 unittest。verifier 独立性、`same_source` 与来源字段都是 fixture 声明值，不是外部 attestation；省略 `same_source` 时按同源处理（fail-closed）。候选代码由 unittest 进程直接 import，能 monkeypatch 断言或伪造 `Ran N tests ... OK` 摘要，所以报告把 `verifier_execution` 记为 `same_process_same_uid`、`candidate_runs_in_verifier_process=true`，并把 claim 封顶 C1。

anchor 集合另用 `anchor_manifest_sha256` 做漂移检查：期望值放在独立的 `fixtures/shared/shared_suite.lock.json`，不在 fixture 数据里；覆盖锚点 case 按顺序的 `(case_id, split, family, test)` 带长度前缀序列的 SHA-256，与 `verifier_receipt` 复用同一编码 helper。运行时重算；缺 pin 返回 `AnchorManifestMissing`，不相等返回 `AnchorManifestMismatch`，两者都是 typed error，并在运行任何 case 之前中止。lock 文件同时 pin baseline、candidate 与 verifier receipt；任一不匹配记 `pins_verified=false` 并封顶 C1。它只能发现未同步的 fixture 漂移，不能阻止同时改 fixture 与 lock，也不是外部 attestation。报告记录 `anchor_manifest_sha256`、`anchor_manifest_matches_fixture`、`anchor_manifest_scope=fixture_drift_check_only`、`pins_verified`/`pin_failures` 与 `verifier_receipt`；只有 manifest 与 pin 都通过且 anchor 全部 measured 时才允许 `anchor_measured`/`anchor_retained`。

verifier 只读保护是局部同 UID 文件系统机制：每个 case 建独立的 `baseline/`、`candidate/` 与 `verifier/` 目录；verifier 文件设 `0444`、目录设 `0555`，写后回读模式，并用同 UID 的有效写/删探针确认权限位真的生效；每次 run 之后重新读取 verifier 内容与模式。Python 从模块目录用 `python3 -s -B -m unittest discover` 运行，discovery 起点是 verifier 目录，`PYTHONPATH` 指向模块目录（不用 `-I`），所以候选的 cwd 不含 verifier 源码。它只阻止普通的 `open(..., "w")` 与 `unlink`；同 UID 候选仍可 `chmod` 后重写或删除，post-run 检查能发现并记入 `security_events`，但不能阻止。任一模式/探针失败或运行后校验失败时报告 `verifier_readonly_guard=false` 并把 claim 封顶 C1。报告记录 `verifier_execution=same_process_same_uid`、`verifier_isolation_scope`、保护方式与逐 case 失败列表。这不是 OS sandbox：它不提供进程、UID、网络或系统调用隔离，也不是防篡改边界。

fixture 在 `fixtures/shared/shared_suite.json`（ORSI synthetic demo，无外部数据；6 gate / 6 anchor / 2 transfer）。baseline 的 `parse_int` 用 `int(value)`，candidate 用 `int(Decimal(str(value)))`：小数形式的字符串在 baseline 上抛 `ValueError`，在 candidate 上被截断后通过；candidate 同时保留大整数精度。anchor 包含大于 2^53 的整数与长数字串，避免小整数 anchor 掩盖精度回归。transfer 使用 gate 中不存在的 `scaling` 任务族（调用 `scale`），而不是复用 gate 函数的另一组输入。因为三段 split 共用同一个 `candidate_code`，transfer 与 anchor 在同一改动假设下可归因；这不是外部可核查的独立验证。

```text
RES-0 shared-change suite: ORSI synthetic shared-change fixture (ORSI demo fixture (no external data), 14 cases)
gate: 0/6 -> 6/6
anchor: 6/6 -> 6/6 (distinct baseline, retention measured, direction-only)
transfer: 0/2 -> 2/2 (families: scaling; disjoint from gate)
candidate_digest: 6b2acb72...
baseline_digest: eb5a6f55...
verifier_receipt: 87c4908a...
anchor_manifest: matches lock file (fixture_drift_check_only; sha256 cf93240f...)
verifier_readonly_guard: true (per-case baseline/candidate/verifier directories; verifier file mode 0444 and verifier dir mode 0555 with mode readback and an effective same-UID write/delete probe; verifier bytes and modes re-checked after every run; python3 -s -B -m unittest discover runs from the module dir with the verifier dir as the discovery start (no -I))
verifier_execution: same_process_same_uid (candidate in verifier process: true; scope: same_uid_file_modes_only; detects but does not prevent chmod; not a tamper boundary)
attestation: none, evidence_level: mechanism_demo
c3_blockers: candidate code executes in the verifier interpreter (same process, same UID); unittest assertions and the result summary are candidate-writable
c3_qualifiers: anchor retention is direction-only: the fixture is synthetic and not a frozen hold-out; provenance and independence flags are fixture-declared with no external attestation
shared_change: true, same_source: false, independent_verifier: true
provenance: fixture-declared; the anchor manifest is a lock-file drift check only (a coordinated fixture+lock edit is not prevented); the verifier read-only guard is a same-UID file-mode mechanism, and candidate code executes in the verifier interpreter; none of this is external attestation or an OS sandbox
claim_grade: C1
decision: ACCEPT
```

报告显式记录 `baseline_digest`、`candidate_digest`（`sha256(candidate_code)`）、`verifier_receipt`（按 case 顺序对 `(case_id, split, family, test)` 做带长度前缀的规范化序列化后的 SHA-256）、`anchor_manifest_sha256` 与 `anchor_manifest_matches_fixture`/`anchor_manifest_scope`、`pins_verified`/`pin_failures`、`verifier_readonly_guard` 与方法/失败列表、`verifier_execution`/`candidate_runs_in_verifier_process`、`security_events`、`c3_blockers`、`c3_qualifiers`、`attestation`/`evidence_level`、`shared_change=true`、`same_source=false`、`independent_verifier=true`、`gate_families`、`transfer_families`、`anchor_same_code_cases`、`anchor_baseline_failures`、`anchor_frozen`、`anchor_direction_only`、`attribution` 与 `provenance`，并用 `--json` 输出完整 case 结果。判定沿用 RES-0 顺序否决：gate 增益为 0 记 C0；任一 anchor 回归直接 Reject；缺 baseline/candidate digest、lock pin 不匹配、缺 receipt、verifier 不独立、anchor 未全部测量、candidate 非共享、verifier 只读保护未落实、出现 measurement failure 或任一 anchor case 的 baseline 未通过时封顶 C1。C3 还要求 transfer 增益、transfer 任务族与 gate 不相交、`same_source` 显式为 false 与 verifier 执行隔离。本地 mechanism C3 不要求外部 attestation：`c3_blockers` 只列真实阻断项（同进程/verifier 独立性、anchor 未测量或回归、transfer 缺失/非正/族重叠、`same_source`、非独立 verifier、只读保护、pins、measurement failure、security event），synthetic/direction-only anchor 与无外部 attestation 都不是 blocker；前者写入 `c3_qualifiers`，两者都在 `attribution`/`provenance`/`scope` 里作为本地边界说明，isolated suite 采用同一口径。本 suite 因候选与 verifier 同进程而不满足执行隔离，所以即使 gate/anchor/transfer 数字全通过也只报 C1。`same_source` 省略时默认 true（fail-closed）。unittest 摘要出现 `skipped=N`（N>0）或 expected failures 时按 measurement failure 处理，不算 PASS；measurement failure 不计入 gain 分母。

`anchor_frozen=false` 与 `anchor_direction_only=true` 是刻意标注：这 6 条 anchor 是 synthetic fixture 的一部分，不是 candidate 写入前冻结的 hold-out，retention 只作方向性检查。`anchor_manifest_sha256` 与 verifier 只读保护只把「声明」硬化成局部可检查机制：前者防未同步的 fixture 漂移，后者只挡普通写/删；两者都不防恶意同时改 fixture 与 lock，也不是外部 attestation 或 OS sandbox。候选代码与 verifier 同进程，C3 的独立验证不成立，因此本 suite 报 C1，只演示判定字段。真实的 C3 仍需要独立进程/UID/OS sandbox 的 verifier、外部冻结的 hold-out、至少 5 条 anchor 与可核查的独立验证。这是 C3 **判定机制**演示，不是公共 benchmark 证据，也不是模型能力证据：fixture 是手写的 synthetic 数据，candidate 不是 Agent 产出。22 条真实 BigCodeBench/Aider suite 的 C1 结论不变。

## 14 条 synthetic isolated suite：可信结果通道下的 C3 机制演示

`--isolated-suite` 用 `fixtures/shared/isolated_suite.json` 演示进程隔离下的 C3 判定：同一份 `candidate_code` 横跨 gate/anchor/transfer 三个 split，anchor 的 baseline 是 `baseline_code`，6 条 anchor 含大于 2^53 的整数（`9007199254740993`，数值精度回归）与作为 repeat 文本保留的长数字串（文本保留，不是数值解析）；transfer 使用 gate 中不存在的 `scaling` 任务族。case 不是 unittest 文本，而是 `function + args`：6 gate + 6 anchor + 2 transfer。fixture 只存输入，不存 expected；expected 由 Rust verifier 父进程用受信任 reference 在运行时算出（`orsi-rust-reference-v1`），既不落盘也不进报告。

结果通道分两层：父进程为每个 case 启动一个受信任 runner（`python3 -s -B -c <runner> <module> <timeout_ms>`），runner 不 import candidate，而是在独立 session 里启动嵌套的 `python3 -s -B -c <inner> <module>`；candidate 的 stdout/stderr 被 runner 写到私有临时文件，runner 只校验 inner 恰好返回一条 JSON 并把一条 status 行中继给父进程。candidate 在 inner 进程里写出的 `{ok:true,result:...}` 只会进入 runner 的私有临时文件：追加 `atexit` 行、直接 `os.write(1, ...)` 或制造多条响应都会被判 measurement failure，不再有「取最后一条 JSON」的路径；父进程还会拒绝任何没有 `status` 的 candidate-shaped 结果行。

父进程记录 runner/inner 自报的 pid：只有 `parent -> runner -> worker` 拓扑在每条 measured case 上都成立时才报 `verifier_execution=separate_process`；任一 worker pid 等于父进程 pid 报 `in_process`，拓扑缺失或不一致报 `unverified_process_topology` 并记入 `security_events`。runner 用独立 session 跑 inner，超时后 `killpg` 整个 worker 进程组；父进程自身超时也会杀 runner 进程组和已观测的 inner 进程组；inner 的 stdout/stderr 写入临时文件并受 1 MiB `RLIMIT_FSIZE` 限制，父进程读取 runner stdout/stderr 也有 1 MiB 上限，每个 case 用独立临时目录并在下一个 case 前删除，避免 candidate 预写后续 case 的 baseline。worker 环境用 `env_clear` 后只注入 `PATH`/`LANG`/`LC_ALL`/`LC_CTYPE`/`TMPDIR`/`PWD`/`PYTHONIOENCODING`，`PWD` 指向 case 目录。

worker 级失败（无法 spawn、超时、没有可用 JSON、拓扑不一致）记 `measurement_failure`，不计入 gain 分母，并把 claim 封顶 C1；如果 gate 没有任何可用测量，则报 `UNSCORED`/`UNSCORED`，不把「没测到」当成候选失败。candidate 函数抛异常会由 inner worker 返回 `{ok:false}`，按普通任务 FAIL 计入分母，不是 measurement failure。

报告记录 `verifier_execution`、`candidate_runs_in_verifier_process`、`process_topology`、`security_events`、`c3_blockers`、`c3_qualifiers`、`baseline_digest`/`candidate_digest`、按 reference id 与 `(case_id, split, family, function, args)` 带长度前缀规范化的 `verifier_receipt`、`anchor_manifest_sha256`/`anchor_manifest_matches_fixture`/`anchor_manifest_scope=fixture_drift_check_only`、`provenance_digest`、`pins_verified`/`pin_failures`、`gate_families`/`transfer_families` 与 `anchor_direction_only`。lock 文件 pin baseline、candidate、verifier receipt、suite provenance 与 anchor manifest：anchor manifest 缺失/不匹配是 typed error，在运行任何 case 前中止；baseline/candidate/receipt/provenance pin 不匹配记 `pins_verified=false` 并封顶 C1。`same_source`、`independent_verifier`、`shared_change`、`anchor_frozen` 等 suite 级字段进入 provenance digest，单独改 fixture 而不刷新 lock 会变成可见的 pin 失败。

公开报告不序列化 `expected`、`baseline_result`/`candidate_result`、stdout/stderr 与 worker error：这些字段只留在 Rust 侧的调试结构里，避免 gold 进入 proposer/diagnoser/judge 或日志。

```text
RES-0 isolated suite: ORSI synthetic isolated shared-change fixture (ORSI demo fixture (no external data), 14 cases)
gate: 0/6 -> 6/6
anchor: 6/6 -> 6/6 (distinct baseline, retention measured, direction-only)
transfer: 0/2 -> 2/2 (families: scaling; disjoint from gate)
verifier_execution: separate_process (candidate in verifier process: false; ...)
attestation: local_process_isolation, evidence_level: mechanism_demo
c3_blockers: none
shared_change: true, same_source: false, independent_verifier: true
claim_grade: C3
decision: ACCEPT
```

C3 判定要求：gate 有可用测量且增益 > 0；anchor 全部 measured 且 0 regression；transfer 增益 > 0 且任务族与 gate 不相交；`shared_change=true`；`same_source` 显式为 false；`verifier_execution=separate_process`；`independent_verifier=true`；pins 通过；无 measurement failure 且无 topology security event。本 fixture 满足这些条件，因此报 C3，并在 `c3_qualifiers` 明确三条限定：anchor 是 synthetic 方向性集合、不是冻结 hold-out；进程隔离是同 UID 本地机制；inner worker 与 candidate 同进程，candidate 可以写那一条被允许的 inner 结果行，但仓内没有任何 answer key，伪造 PASS 必须自己算出正确结果。

边界要说清楚：进程隔离不是 OS sandbox，也不是外部 attestation。candidate 仍与 verifier 同 UID，仍可读写文件和使用网络，也可尝试篡改同 UID 的 verifier 文件或进程；本机制只保证 verifier 的断言与比较在父进程、结果通道不直接取 candidate 可写的父进程 stdout，并把可检测的重复/伪造行判为 measurement failure。runner 会杀 worker session 的进程组，但 candidate 若主动 double-fork/`setsid` 逃出进程组，仍可能留下后台进程；同 UID 的恶意进程若直接改仓库文件或进程表，也不在本地 demo 的防护范围内。独立性与来源标志仍是 fixture 声明值，anchor 仍是 synthetic 方向性集合；因此 `--isolated-suite` 是 C3 的机制演示，不是公共 benchmark 证据，也不是模型能力证据。`--shared-suite` 仍是 C1，`--real-suite` 仍是 C1 harness smoke。

## 多候选 grade 判别演示：4 个候选经同一 isolated evaluator

`--selection-suite` 用 `fixtures/shared/isolated_candidates.json` 的 4 个候选演示同一个 evaluator 对多个候选的 grade 判别：每个候选 clone 同一份 `isolated_suite.json`，只替换 `candidate_code`，再逐个调用 isolated evaluator。选择层不复制任何评分逻辑，grade/decision 全部来自 isolated evaluator；候选 fixture 只存 `id`、`description` 与 `code`，不存 expected/grade。它不做排序、阈值、最佳候选选择或候选生成，因此不是 selection policy 的演示，只是「同一 evaluator 能否区分不同质量改动」的判别演示。

pin 语义：运行任何候选前，`run_selection` 先用 `verify_fixture_pins` 把 base fixture 的 anchor manifest、baseline、verifier receipt 与 provenance 与 `isolated_suite.lock.json` 比较；漂移返回 typed error（`AnchorManifestMismatch` 或 `FixturePinsMismatch`），不会启动 worker，也不会把漂移后的 digest 写回内存 pin。候选代码不在 base lock 中，因此每行以 `candidate_pin_scope=proposal_not_in_lock` 运行：fixture pins 仍按 lock 校验，candidate digest 只报告、不声称已被 lock pin；`fixture_pins_verified=true`、`candidate_pin_verified` 仅对与 base candidate 逐字节相同的 `good` 为 true。这不是外部 attestation。

| 候选 | gate | anchor | transfer | grade | decision | 说明 |
|---|---|---|---|---|---|---|
| `good` | 6/6 | 6/6 | 2/2 | C3 | ACCEPT | 与 isolated suite 的 candidate 相同：`Decimal` 解析修好 gate，保留 anchor，并迁移到 `scaling` 族 |
| `gate-only` | 6/6 | 6/6 | 0/2 | C2 | ACCEPT | `scale` 返回 0：gate 与 anchor 不坏，但没有 transfer 证据 |
| `harmful` | 6/6 | 5/6 | 2/2 | REJECT | REJECT | `parse_int = int(float(value))`：小数 gate 全过，但大于 2^53 的整数被舍入，`anchor_add_large_integer` 回归 |
| `placebo` | 0/6 | 6/6* | 0/2 | C0 | REJECT | 与 baseline 相同：没有 gate 增益；anchor 是 same-code sanity check，不是 retention |

同一 evaluator 对四行给出四种判定：`good` 通过 gate+anchor+transfer 拿到 C3；`gate-only` 停在 C2；`harmful` 即使 gate 与 transfer 都是满的，仍因大整数 anchor 回归被直接拒绝；`placebo` 没有增益，记 C0。人类输出表格列为 candidate / gate / anchor / transfer / grade / decision，`*` 表示 anchor baseline 与 candidate 相同（same-code sanity check，不是 retention）；表头同时打印 `attestation`、`evidence_level`、`fixture_pins_verified` 与 `candidate_pin_scope`。`--json` 输出数组（每项含 `candidate_id`、`description` 与完整 `report`）；JSON 含观测到的 PID 与 wall time，因此不是逐字节稳定的，只有语义字段稳定。`--candidate <id>`（别名 `--selection-candidate`）只跑选中候选；两个 flag 缺值或给出冲突值时退出 2。

```text
RES-0 multi-candidate grade demo: 4 candidate(s) through one isolated evaluator (baseline gate 0/6, anchor 6/6, transfer 0/2)
attestation: local_process_isolation, evidence_level: mechanism_demo; fixture_pins_verified: true, candidate_pin_scope: proposal_not_in_lock
candidate       gate   anchor  transfer   grade  decision
good             6/6      6/6       2/2      C3    ACCEPT
gate-only        6/6      6/6       0/2      C2    ACCEPT
harmful          6/6      5/6       2/2  REJECT    REJECT
placebo          0/6     6/6*       0/2      C0    REJECT
```

边界：`--selection-suite` 只是多候选 grade 判别演示，不做排序、阈值、best-pick 或候选生成，也不是模型能力、候选生成质量或公共 benchmark 证据；它复用的 `--isolated-suite` 仍是 `mechanism_demo`（同 UID 本地进程隔离，不是 OS sandbox 或外部 attestation），4 个候选都是手写 fixture。`--shared-suite` 仍为 C1，`--real-suite` 仍为 C1 harness smoke。

## 目录

- `fixtures/tasks.json`：12 个任务，split 为 dev 3 / gate 3 / anchor 4 / transfer 2。
- `fixtures/baseline_skill.json`：基线规则；gate 2/3，anchor 4/4，transfer 0/2。
- `fixtures/candidates.json`：4 个候选补丁；`insert_at` 控制规则插入位置，用于制造 broad-rule 回归。
- `src/evaluator.rs`：应用补丁、运行任务、计算 gain/retention/transfer 与 claim grade。
- `src/shared_suite.rs`：运行 synthetic shared-change fixture，校验 lock-file pins 与 anchor manifest，在只读目录跑 verifier 并在每次 run 后回读内容/模式，计算三种 split、digest、verifier receipt、任务族与 C3 判定字段；`c3_blockers` 只列真实阻断项（同进程/verifier 独立性、anchor 未测量或回归、transfer、`same_source`、非独立 verifier、只读保护、pins、measurement failure、security event），不把「无外部 attestation」或「synthetic/direction-only anchor」列为 blocker；direction-only anchor 写入 `c3_qualifiers`，其余边界仍在 `attribution`/`provenance`/`scope` 说明。
- `fixtures/shared/shared_suite.json`：14 条 synthetic shared-change case（6 gate / 6 anchor / 2 transfer）；不含期望摘要。
- `fixtures/shared/shared_suite.lock.json`：anchor manifest、verifier receipt、baseline/candidate digest 的期望值；与 fixture 分开，但仍是仓内漂移 pin，不是外部 attestation。
- `src/isolated_suite.rs`：运行 synthetic isolated fixture；受信任 runner 在独立 session 里启动嵌套 `python3 -s -B` worker，父进程只发送 function/args、用自己算出的 expected 比较，并验证 runner/worker pid 拓扑；计算 digest、receipt、anchor manifest、provenance digest、任务族与 C3 判定字段。
- `fixtures/shared/isolated_suite.json`：14 条 synthetic isolated case（6 gate / 6 anchor / 2 transfer）；case 为 `function + args`，不含 unittest 文本、expected 或答案表。
- `fixtures/shared/isolated_suite.lock.json`：isolated suite 的 anchor manifest、verifier receipt、baseline/candidate digest 与 provenance digest 期望值；同样是仓内漂移 pin，不是外部 attestation，也不存 expected。
- `src/selection_suite.rs`：先按 lock 验证 base fixture pins，再把多个候选逐个作为 `proposal_not_in_lock` 装进同一份 isolated suite；不复制评分逻辑，只做 clone、替换 `candidate_code`、typed drift 检查与结果配对。
- `src/summary.rs`：`--run-all` 的聚合层，先测量可选 tool 行（tool 失败不丢弃仓内 suite 结果，行仍排最后）再调用既有 suite runner，生成 `res0-demo-summary-2` summary（suite、status、case_count、claim_grade、decision、可选 claim_scope/evidence_level/dataset_revision/questions_sha256/possible_answer_sha256/predictions_sha256/dataset_pin_verified/dataset_sha256sums_verified/gold_visibility/contamination_status/selected_ids、candidates、caveats、provenance）；tool 行在无外部数据时为 `not_run`/`NOT_RUN`/`NOT_RUN`/0 且不冒充 C0，有数据时调用 `tool_suite::run` 并记录 tool-call 范围字段与两个数据文件哈希；不重新评分或排序。
- `src/provenance.rs`：summary 与 ledger 共用的本地 provenance（`orsi_version`、未经验证的编译期 `build_commit`、`target_os`/`target_arch`、embedded fixture 的 `fixture_digest`、`python_version`）；fixture 清单由 `src/fixtures.rs` 的单一 macro 同时生成常量与 digest 清单；`python3` 解释器在启动时解析一次并被所有 suite 复用，探测有 5 秒超时与每流 64 KiB 上限，失败返回 `None` 而不 panic；摘要行折叠控制字符与换行。自报元数据，不是签名或外部 attestation。
- `src/report_io.rs`：`--out` 的原子 JSON 写入与 typed error（同目录临时文件 + fsync + rename，父目录缺失不自动创建，父路径非目录返回 `ParentNotDirectory`，目录目标被拒绝，覆盖时保留权限）。
- `src/ledger.rs`：`--ledger` 的 append-only JSONL 记录与 `--history` 读取；`LedgerRecord` / `LedgerCandidate` / `RecordSpec`、`append_records`、`read_records`、`LedgerError`（父目录缺失、目录目标、坏行行号、截断行、残尾拒绝追加与未知 schema 都是 typed error），每条记录带 `claim_scope`、`evidence_level`、`measurement_id`、`provenance`，schema 为 `res0-ledger-4`；`suite_measurement_id` 覆盖 suite/case_count/排序后的 candidate ids/fixture digest/orsi version，`tool_measurement_id` 覆盖 category（simple/multiple/live-simple/parallel）、dataset revision、questions/possible_answer 文件哈希、predictions_sha256、tool schema/verifier/claim_scope/evidence_level、orsi version 与排序后的 selected ids，二者都不含 grade/decision，且只是本地测量身份、不是签名；tool 记录另持久化 category、两个数据文件哈希与 `dataset_pin_verified`/`dataset_sha256sums_verified`；`read_records` 先检查 `schema_version` 再解析记录体，旧 `res0-ledger-1`/`res0-ledger-2`/`res0-ledger-3` 行报 `UnsupportedSchema` 而不是缺字段；新建文件后 best-effort fsync 父目录。
- `src/compare.rs`：`--compare` 的只读逐项比较；`Comparison` / `GradeDelta` / `DecisionDelta` / `CaseCountDelta` / `CandidateDelta` / `ProvenanceDelta`、`compare_records`、`load_and_compare`、`CompareReport` 与带退出码语义的 `CompareError`。可比性要求同 suite 且同 `measurement_id`，执行 Python 的 demo suite 另要求相同 target 且两侧已知 `python_version` 相同；tool 的不同 BFCL category、dataset revision、questions/possible_answer 字节、`predictions_sha256`、执行器版本或 selected ids 会列出对应原因并标 not comparable，不把 C1 -> C0 误报为 regression。grade rank 为 `C0 < C1 < C2 < C3 < C4`，`UNSCORED` 是未测量（`not_measured`，不是低于 C0 的等级），`REJECT` 单独作为最差/特殊值，`NOT_RUN` 不是合法 ledger grade；suite 级 diff case_count/claim_grade/decision，candidates 按 id 报 retained/added/removed；不可比时输出 `comparable=false` 与 `not_comparable` 原因，不做 improved/regressed 判断；不做总分、排名、加权或自动选优，不改变 ledger 格式。
- `fixtures/shared/isolated_candidates.json`：4 个多候选 grade 判别 fixture（good / gate-only / harmful / placebo），只存 `id`、`description` 与 `code`；不存 expected 或 grade，基于 `isolated_suite.json` 的 `baseline_code`。
- `tests/demo.rs`：固定四个候选与两个真实 suite、shared suite、isolated suite、多候选判别的期望结果，并覆盖 anchor manifest 不匹配/缺失、fixture pin 漂移拒绝、lock pin、verifier 只读与 chmod 绕过检测、伪造 unittest 摘要、monkeypatch 断言、强制 guard 失败、shared `c3_blockers` 不含外部 attestation 且保留同进程 blocker、trusted runner/嵌套 worker、伪造结果行拒绝、超时/非 JSON/异常/孙进程持管道、进程拓扑观测、provenance pin、多候选 grade/确定性与 CLI filter/JSON shape、报告去 gold，防止 demo 漂移。
- `tests/report.rs`：固定 `--run-all` 的 toy C3、real C1、shared C1、isolated C3 与 selection 四行（含 suite 级最强候选语义与两次运行的确定性比较），以及 `--out` 的原子写、无 `.tmp`、父目录缺失/父路径非目录 typed error、目录目标拒绝、覆盖保留权限、selection 数组 shape、isolated 单报告 shape、`--out` 缺值/重复冲突退出 2、`--run-all` 拒绝候选 filter 与 `--run-all --json --out` 字节一致。
- `tests/ledger.rs`：固定 `--ledger` 的 isolated 单条记录字段（含 claim_scope/evidence_level/measurement_id）、`--run-all` 无 tool 时五条记录顺序（toy/real/shared/isolated/selection）且不写 tool、selection 四候选记录、`--history` 表格与 `--json` shape、坏行/截断行/未知 schema 行号、旧 `res0-ledger-1`/`res0-ledger-2`/`res0-ledger-3` 按版本拒绝、完整 provenance 去重保留前 16 位 digest 相同的不同记录、残尾拒绝追加且文件不变、父目录缺失/目录目标 typed error、追加不覆盖（real 后 isolated 共 2 行）、`--out` 与 `--ledger` 同路径退出 2 且不落盘、不同路径两产物共存、`run_id` 与 `report_sha256` 可按公式复算、`measurement_id` 排除 grade/decision 且覆盖 candidate ids/fixture digest/orsi version、tool `measurement_id` 覆盖 category/revision/questions/possible_answer/predictions/selected ids 与执行器版本且与 id 顺序无关，旧 tool 记录缺少 `category` 时按 simple 解释但不含 category 的旧 measurement 不与新记录混用、`--ledger`/`--history` 缺值、`--history` 与 suite 模式或 `--out` 混用退出 2。
- `tests/compare.rs`：固定同一 suite 且同一 `measurement_id` 的 C3 -> C2 grade 下降 regression、C1 -> C3 improvement、candidate retained/added/removed、retained 候选 grade 下降计入 regression、不同 `measurement_id` 即使其他字段相同也标 not comparable、每个 suite 取最近一对同 `measurement_id` 记录（候选子集运行不会顶替完整运行；无同 id 对时最后两条标 not comparable；不足两条跳过）、`--from`/`--to` 缺失或未命中/前缀歧义/重复 run_id/跨 suite/前缀过短/自比较/反向 pair/时间戳反向、`--suite` 同时校验 from 与 to、`res0-ledger-compare-1` JSON shape（含 `from_measurement_id`/`to_measurement_id`、`from_evidence_level`/`to_evidence_level`、`comparable`、`not_comparable` 与 provenance 字段）、`--fail-on-regression` 有 regression 退出 1 而无 regression 且可比退出 0、UNSCORED 双向与 C3/REJECT 对照都记 `not_measured` 且 fail closed、未知 grade 在 retained/added/removed 候选上都退出 1、case_count 不同（`--real` 1 条 vs `--real-suite` 22 条）标 not comparable、fixture digest/orsi version 差异标 not comparable 而 build_commit 差异仅告警、执行 Python 的 demo suite 在 target 或两侧已知 python_version 不同时标 not comparable 而探测缺失仅告警、toy 保留 target/python 为 warning、默认配对跳过不同 Python 环境的记录、候选 decision-only 变化同时打印 grade 与 decision 方向、suite 记录时间顺序违反退出 1、tool 记录同 measurement 的 C1 -> C0 计入 regression、不同 category/dataset revision/questions/possible_answer/predictions/selected ids 或执行器版本标 not comparable 且不误报 regression、未知 decision（含 suite 与 added/removed/retained 候选的 `NOT_RUN`）退出 1、`--compare` 缺值与和 suite 模式/`--ledger`/`--history`/`--out` 混用退出 2、ledger 解析失败退出 1。
- `src/claim_audit.rs`：`--audit-report` 的只读 claim 自检；`AuditReport`/`AuditEntry`/`AuditCounts`/`AuditError`、`audit_path` 与 `audit_value`，按 `res0-demo-summary-2` 逐行、`res0-demo-1` 顶层数组逐候选（suite 记为 `toy:<candidate_id>`，anchor 条数取 `splits` 的 anchor total，C2/C3 一律 mechanism_only，C1 的 anchor_retained=false 是 violation）或单报告 schema 归一 `claim_grade`/`decision`/`claim_scope`/`evidence_level`/gain/anchor/transfer/independence/attestation 字段，summary 行的机制 evidence 按 `mechanism_demo`/`synthetic_mechanism_demo` 层级归一但工具/真实行不能改标；交叉检查 summary 行的 canonical scope、anchor 冻结与 measured 条数（排除 measurement failure）、same-code、task-level gate/anchor overlap、matched budget、C3 `c3_qualifiers` 与显式矛盾，输出 `res0-claim-audit-1` 的 `clean`/`mechanism_only`/`insufficient`/`violation`；单项 `res0-demo-1` 对象与顶层数组 shape 错误会给出区分提示；只读一个文件，不联网、不写文件，不证明报告真实，也不替代外部审计。
- `tests/claim_audit.rs`：固定 summary 逐行状态（toy/isolated/selection 机制 C3、real/shared 缺 gain 为 insufficient、tool NOT_RUN 为 clean）、suite 行最强候选自洽、summary 接受机制别名但拒绝工具行改标、单报告机制 C3、C4、tool C3、C2 缺 anchor/回归、C1 gain=0、C1 anchor_retained=false、NOT_RUN/UNSCORED 不是 C0、real smoke 由 paired outcome 推 gain、`res0-demo-1` 顶层数组（good C3 与 gate-only C2 为 mechanism_only 且 reason 写明 anchor 4<5 direction-only、harmful REJECT 与 placebo C0 为 clean、C3 transfer 非正或 anchor 回归为 violation、C1 anchor_retained=false 为 violation、toy 记录/推断 evidence_level、toy 改标成 real harness 为 violation、空数组 violation、缺字段 insufficient、单项对象与顶层数组 shape 错误、非 toy 数组按未知 schema 拒绝）、未知 schema/缺文件/坏 JSON、CLI 与 ledger 或 `--run-all` 冲突、缺值退出 2，以及 audit 不写文件。
- `src/stats.rs`：`--stats` 的只读统计伴随层；`StatsReport`/`StatsEntry`/`Discordant`/`StatsError` 与 `stats_path`/`stats_value`，从 `res0-demo-1` 顶层数组、`res0-real-suite-2`、`res0-shared-4`、`res0-isolated-3` 的 `cases`/`results` 读取 split 与 paired pass，可选支持 `res0-tool-call-3`（无 split、baseline 全 0，行固定 `split=all`）；每 suite/候选/相关 split 输出 n、missing、baseline_passed、candidate_passed、delta（rate 差）、两臂 rate 与 Wilson 95% CI、固定 2000 次固定 seed 的 paired percentile bootstrap delta CI、exact McNemar two-sided p 与 discordant b/c、both_pass/both_fail；空 `cases`/`results` 与 `splits[].total`/pass 计数、tool `candidate.total`/`sample.selected`/`baseline.total` 不一致的报告按截断拒绝；measurement_failure/UNSCORED 与顶层 `measurement_failures` id 排除并记 missing，无法归属 split 的 id 记报告级 `unaccounted_missing`；所有配对贡献相同时 `delta_ci` 为 null 而不是零宽点；Wilson z=1.959963984540054 且边界 1e-12 内吸附到 0/1，PRNG 为无依赖 xorshift64*，输出 `res0-stats-1` 且不改变任何 grade/decision。
- `tests/stats.rs`：固定 toy fixture 的 4 候选（good/gate-only/harmful/placebo）split 统计、toy 数组 split 顺序、Wilson 6/6 与 0/6 已知值与 0/3 边界吸附、3/3 非确定性上界、McNemar b=0,c=2 / b=0,c=6 / b=2,c=0 / b=3,c=5 p=0.7265625 / concordant p=1、bootstrap 同输入两次逐位一致与固定 golden 区间、退化 delta CI 为 null 而混合配对非 null、p<1e-4 人类表格打印 `<0.0001`、measurement_failure/UNSCORED/measurement_failures id 的 missing 排除与 n=0 行、无法归属的 failure id 记 `unaccounted_missing`、空 cases/results 与 splits/tool total 不一致退出 1、real/shared/isolated 单报告、tool baseline 0 与 `split=all`、未知 schema/缺 schema/缺文件/坏 JSON/空数组/单项 demo 对象/缺 pass 字段/未知 split/未知 outcome 退出 1、`--stats` 缺值退出 2、与 suite/run-all/ledger/compare/history/out/audit/fetch 混用退出 2、不写文件、JSON shape 不含 grade/decision 字段与人类表格输出。
- `src/res1_plan.rs`：`--res1-plan` 的只读 RES-1 决策计算器；`PlanReport`/`PlanResults`/`ZeroEventPlan`/`McnemarPlan`/`TostPlan`/`HolmPlan`/`CeilingPlan`/`AuditPlan`/`AuditTableRow`/`NmbPlan`/`McnemarTablePlan`/`McnemarTableRow`/`PlanError` 与 `plan_path`/`plan_value`，读 `res1-plan-request-2`（仍接受 legacy `res1-plan-request-1`）输出 `res1-plan-2`。它用 Clopper-Pearson 反转算零事件单侧/双侧 exact 上界与 margin 所需 n，用 exact conditional binomial 算 binary 端点的 McNemar 最小 discordant、reject threshold、条件 power 与最小可检测 delta（continuous 端点不套 McNemar，min 字段为 null），用 normal-approx TOST/单侧非劣公式算配对样本量（continuous 缺 `sigma_d` 记 `insufficient`，binary 记 `not_applicable_binary`），用 Holm `alpha/k` 算 family 阈值（continuous 为 `alpha_only`，不报 McNemar 最小 m），并按 `platform`/`sealed_enforcement`/`anchor_n` 给 C1/C2/C3 上限提示。可选 `audit` 段用 `ln_choose` 对数组合数与二分搜索算 exact 超几何零缺陷 `upper_defects`/上界率/`discovery_sample_n` 与固定表；可选 `nmb` 段用 `lambda*delta_effect-delta_cost` 与含 `rho` 的 variance 算 normal-approx 样本量（`not_positive`/`insufficient` 不上报样本量）；可选 `mcnemar_table` 段落 `m=1..=max_discordant` 给 exact all-same-direction p、reject threshold、条件 power、最小可检测 delta 与 `required_discordant_for_power`（continuous 为 `not_applicable`）。`m2a` 最高 C1/`mechanism_only`；`m2x` 在 `anchor_n` 压不住 margin 时封顶 C1/`direction_only`，否则按 sealed 与 transfer 给 C2/C3 上限；`calculator_certifies=false`；`convention`/`partial` 阻断 C3；`max_claim_grade` 是上限不是 effective grade。可选段只在请求提供时出现在 `results` 中，缺省字段跳过序列化以保证旧请求 digest 不漂移。只做 planning，不是实测、不是 claim、不是 owner 签署，不写文件、不联网、不调用模型。
- `tests/res1_plan.rs`：固定 `--res1-plan` 的零事件上界（0/5=45.07%、0/6=39.30%、0/10=25.89%、n=1 边界）与 margin 反推（10pp→29/36、5pp→59/72、20pp→14/17）、exact McNemar 最小 m=6（p=0.03125）与 b=6,c=0 显著/b=6,c=1 p=0.125、delta=0 边界、power 随 delta 单调、gate=5 结构性 underpowered、TOST 215 对与单侧非劣 155 对（margin 15pp→96/69、sigma_d=0.35→105/76）、`sigma_d` 缺失 insufficient、Holm k=1/3/5 的 alpha 与 m=6/7/8、k=0 n/a、continuous 端点 McNemar/Holm min 为 null 且 Holm 为 `alpha_only`、m2a→C1/`mechanism_only`、convention 阻断 C3、m2x verified 给 C3 上限但不认证、anchor 不足 margin 时封顶 C1/`direction_only` 与 5–9 条 owner A/B/C 提示、双侧 anchor warning、`|delta_pp| = 100ψ` boundary warning、`|delta_pp| > 100ψ` 报错、alpha 过小 typed error、未知字段忽略与 digest 稳定性、CLI 缺值/冲突/多余 positional/坏 JSON/未知 schema/未知 endpoint/非法范围退出码、JSON shape 与确定性、人类输出与不写文件；另固定 `audit` 的 N=30 n=15/20/23/30 上界与 discovery 19/11/8、N=10 n=9 与 N=5 n=4 上界、表格行与假设、非法输入，`nmb` 的 199、not_positive、variance=0 与非法 rho/sigma，`mcnemar_table` 的 m=6/m=5、required=20、默认值与非法范围、continuous not_applicable，以及 CLI JSON 含新段、legacy `res1-plan-request-1` 仍可用、可选段出现时 digest 变化。
- `src/res1_check.rs`：`--res1-check` 的只读 claim envelope 机械检查；`CheckReport`/`CapReport`/`Finding`/`DefeaterSummary`/`LineageReport`/`ReGradeReport`/`CheckError` 与 `check_path`/`check_value`，读 `res1-claim-1` 输出 `res1-check-1`。它校验必填字段、枚举、日期、split role（`role=anchor` 或 `sealed`/`confirmation` 上的 `execution_role=anchor`）与 digest 重叠、budget/verifier 状态（含 VI2a/VI3 的 C2/C3 cap）、递归 d1/d2 与 `approval_grant`（d1 improvement 缺 Grant 是 `E_D1_NO_APPROVAL_GRANT`，非 `one_shot` 的 `approval_mode` 是 `E_D1_APPROVAL_MODE`，两者都在 `change.approval_grant` 维度追加 REJECT cap）、`impact_radius` 下限、lineage/generation 身份（`generation` 默认 0、上限 1000000，`generation>0` 需要不同于 `claim_id` 的非空且非空白 `parent_claim_id`，root 不能带 parent）、anchor 不可选（anchor split 显式 `selection_eligible=true` 或 `feeds_mutation_feedback=true` 是 error，缺省默认 false）、C4 closed、re-grade 单调性与 claim 同链、re-assessment evidence，并按 §3.3 的本轮子集算 `effective_grade` 与 `caps`；`improvement` 走 C 链，`diagnostic` 不套 C cap，只用 D 链、D 路径的预算/anchor gate 与家族中立的 `REJECT`/`UNSCORED`，不把 C cap 与 D grade 取 min，并给 `W_DIAGNOSTIC_CAPS_NOT_MODELED`。defeater 只做结构与 JSON Pointer 语法/可解析性检查（`structural_only=true`），校验 `kind`/`target_kind` 组合，pointer 在规范化 claim 上解析，不改变 `effective_grade`；`request_digest` 是规范化 claim（未知字段忽略、`external_anchor` 默认 false、`generation` 仅在非 0 时序列化、`parent_claim_id` 缺省/null 省略、`selection_eligible` 仅在偏离 role 默认值时序列化、`feeds_mutation_feedback` 仅在 true 时序列化、null `execution_role` 等同缺省）的 SHA-256；不含新字段的旧 claim digest 保持不变。只读一个文件，不跑 suite、不联网、不写文件，不证明证据真实、不认证 grade、不替代 owner 签署。
- `tests/res1_check.rs`：固定合法 C0/C1/C2/C3、Lite 声明 C2 封顶 C1、external C3、C4 声明 `E_C4_NOT_OPEN`、Full C3 缺 transfer 封顶 C2、缺 gate/anchor/transfer 的固定 cap 与多 role 缺失、`role=sealed`/`confirmation` + `execution_role=anchor`、gate/anchor 与 transfer digest 重叠、budget design mismatch、usage unknown -> `UNSCORED`、same_source、VQ `UNMEASURED`/`REJECTED`/`CONDITIONAL`、VI0/VI1/VI2b/VI2a/VI3、`mechanism_demo`、d1 无 external_anchor、d1 缺/坏 `approval_grant`、d2 `REJECT`、`impact_radius` 下限错误、C/D 混写 error、日期格式/顺序、re_grade 合法/升级/跨链/claim 同链、D 链 re-grade、re_assessment 缺 evidence 或含空字符串、re_grade 与 re_assessment 冲突、defeater 合法统计/坏 target_ref/指针语法（含数组下标）/`kind`-`target_kind` 不一致/重复 id 回指首次、diagnostic 不套 C cap 且 D 路径 budget/anchor gate 与家族中立 cap 生效、未知字段不影响 digest 且 pointer 解析一致、null `execution_role` 与缺省同 digest、generation=0/1 的 lineage 合法性与 `E_LINEAGE_PARENT`/`E_LINEAGE_ROOT_PARENT`、anchor 显式 `selection_eligible`/`feeds_mutation_feedback=true` 的 `E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK`（含 sealed/confirmation + `execution_role=anchor` 形态）、anchor 缺省与显式 false 同 digest、`selection_eligible` 仅在 `train` 默认可选（gate/transfer/confirmation/sealed 缺省不可选，显式默认同 digest、非默认改 digest）、lineage 字段改变 digest 而未知字段不变、旧 fixture 的 golden digest 逐字节稳定、旧 `res1-check-1` 报告缺 `lineage` 仍可反序列化、caveat 追加顺序、C4 + generation>0 仍 `E_C4_NOT_OPEN`、空白 `parent_claim_id` 报 `E_LINEAGE_PARENT`、新字段类型/范围 typed error，缺必填/类型/枚举/execution_role typed error，以及 CLI valid/invalid（含 anchor error 退出 1）/缺值/冲突/多余 positional/缺文件/坏 JSON/未知 schema/JSON shape（含 `lineage`）/确定性/不写文件。共 116 项；d1 缺 `approval_grant` 的用例现在同时断言 `change.approval_grant` 的 REJECT cap 与 `effective_grade=REJECT`，d1 + 完整 grant + `external_anchor=true` 断言没有该 cap，`approval_mode` 非 `one_shot` 报 `E_D1_APPROVAL_MODE` 并封 REJECT，diagnostic d1 只报 `E_DIAGNOSTIC_D1` 且不追加该 cap。
- `tests/res1_golden.rs`：当前 mechanical checker（S5 之后、S1 canonical root 切换前）的 pre-S1 golden baseline，从一份最小合法 C1 claim 加定点 `json!` 补丁生成 17 条 negative（断言稳定 error_code+path）、11 条 boundary 与 15 条 positive 主 vector（覆盖 Lite/Full/External、d0/d1 diagnostic、canonical v1、S5 lineage、anchor 不可选/feedback、gate 上的 execution_role 忽略、re_grade、合法 defeater 与未知字段忽略）、24 条 profile vector（12 negative / 12 positive，逐条断言 effective_grade 与具体 profile cap）、74 条 C 链 7×7 / D 链 5×5 re-grade 有序转移与 15 条 S2 anchor vector（同 family 且 capability_rank 不上升为 ok，升级恰为 `E_REGRADE_UPGRADE` at `/re_grade/to`）；`negative_recursion_d1_no_approval` 的 `effective` 期望改为 `REJECT`，caps 保留 `change.recursion_degree` C1 并新增 `change.approval_grant` REJECT；S1 决策包的 §4.1-4.3 canonical 字段与验收仍待 schema 签署后实现。
- `schemas/res1-claim-1.schema.json`：`res1-claim-1` 的 JSON Schema 2020-12 结构契约，`$id` 为 raw.githubusercontent 绝对 URI。根是 `--res1-check` 今天接受的 active 形状（12 项 required、`profile ∈ {lite, full, external}`、`budget.design_match: boolean` + `usage_match ∈ {known, unknown}`、`splits[].role` 六值且 `anchor` 标 deprecated），active 根的可选字段接受显式 JSON null（等同缺省）；canonical 目标（`matched/unmatched/not_checked`、五值 `usage_match`、`declared_status`、`design`/`actual_usage`）放在不被根引用的 `$defs/canonical_claim`，并补齐 active 根全部 envelope 字段、同族条件规则与 C2+ 的 `design`/`actual_usage` 必填；`budget_active` 与 `canonical_budget` 共用 `normalization_basis`/`normalization_reference`/`verification_coverage`/`design_match_exception`/`price_basis` 五个 `$defs`，`contamination` 带 `provenance_digest`，`verification_budget` 带 deprecated `sealed_access_minutes` 别名。根用 `unevaluatedProperties: false`（有 `allOf` 不能用 `additionalProperties: false`），唯一扩展前缀是 `x-orsi-*`，pending/deprecated 字段用 `x-orsi-status` 标注且不进入根 `required`。canonical 目标另登记 M3 loop envelope（`loop_id`、`intervention_id`、`loop_context_digest`、`feedback_from_claim_ids`、`iteration_outcome`）与 canonical-only budget（`run_count`、`seeds`、`seed_namespace`）以及 `condition_binding`，九个字段都标 `pending_m2`（状态词表保持六值，未签的 `pending_m3` 不进入 schema），都不进 active 根 `required`；`iteration_outcome` 与 `condition_binding` 是闭合 `$defs` 子定义，`condition_binding` 只保留 `condition_digest`、`base_model`、`post_training_condition`，不复制 `model_id`/`model_revision`/`tokenizer_profile_hash`/`price_version`，`--res1-check` 不读这些字段。schema 只校验结构，不认证证据、不认证 grade、不是 owner 签署。
- `tests/fixtures/res1_claim_v0.json`：最小合法 C1 improvement claim（`profile=full`、`declared_grade=C1`、gate-only split、`budget.design_match=true` + `usage_match=known`、`vi_level=VI4`、`evidence_level=production`），同时通过 schema 的 active 根与 `--res1-check`（`valid=true`、`effective_grade=C1`、无 finding、只有 `profile -> C3` 一条非约束 cap）。
- `tests/fixtures/res1_claim_system_v0.json`：checker-neutral system fixture，内容等于 `res1_claim_v0.json` 加九个 schema-only 字段（`loop_id`、`intervention_id`、`loop_context_digest`、`feedback_from_claim_ids`、`iteration_outcome`、`condition_binding`，以及 budget 的 `run_count`、`seeds`、`seed_namespace`），并保留 active 根的 budget 旧值（布尔 `design_match`、`usage_match: known`）。顶层键恰 18 个、budget 键恰 5 个；它只证明新增字段不改变 `request_digest` 与 checker 行为，不是 canonical-valid fixture，也不对 active 根做结构验证；`--res1-check` 忽略这些字段，因此 `valid=true`、`effective_grade=C1` 与 `request_digest` 都与 `res1_claim_v0.json` 相同。
- `tests/fixtures/res1_claim_canonical_loop_v1.json`：canonical-valid system fixture，同样 18 个顶层键与 5 个 budget 键，但 budget 使用 canonical 枚举（`design_match: not_checked`、`usage_match: not_checked`），`condition_binding` 带 `base_model`。它用于 canonical target 的字段形状与枚举断言，并确认 active 根 checker 会拒绝 canonical 预算值；不替换现有 C1 fixture。
- `tests/res1_schema.rs`：schema 与 fixture 的结构断言，不引入 JSON Schema validator crate（只用已有 `serde_json`）。固定 `$schema`/`$id`/title/description、根 `required` 恰为 checker 硬要求的 12 项且 ⊆ `properties`、`profile` 恰三值且不含 `res1-draft`、grade/family/evidence/VQ/VI 枚举与解析器一致、各嵌套 `required`、对象闭合与唯一扩展前缀、`$ref` 闭包可解析且根不引用 `$defs/canonical_claim`、pending 字段的 `x-orsi-status` 合法且不进根 `required`、fixture 字段集与对象闭合、fixture 过 checker 与 digest 为小写 64 位 hex、schema-only 字段与显式默认值不改变 digest、根 required 漂移闸门（逐项删除必得 typed error）、可选字段接受 null 且 checker 对同一批 null 仍 valid、canonical target 覆盖 active 根与 §3.1/§3.2 envelope 字段并保留条件规则与 C2+ `design`/`actual_usage`、两个 budget 形状共用同一批 `$defs`、`contamination.provenance_digest` 与 `sealed_access_minutes` 等 pending 字段声明且 checker 中立，以及负例（`profile=res1-draft`、嵌套 `evidence_grade` 缺顶层 grade、d1 缺 Grant 得 REJECT、`usage_match=within_tolerance` 在 active 根被拒）。另有 6 项 canonical loop 与 canonical fixture 断言：`canonical_loop_fields_are_declared_and_optional`、`canonical_loop_fields_stay_out_of_the_active_root`、`canonical_loop_fixture_matches_declared_shape`、`canonical_loop_fixture_is_checker_neutral`、`canonical_loop_pending_status_is_registered` 与 `canonical_fixture_uses_canonical_budget_enums_and_declared_shape`；`res1_claim_v0.json` 的 `request_digest` 由 `LEGACY_FIXTURE_REQUEST_DIGEST` 常量钉住，`X_ORSI_STATUS_VALUES` 保持六值（含 `opt_in_s2`，不含未签的 `pending_m3`）。
- `src/res1_anchor_manifest.rs`：`--res1-anchor-manifest` 的只读 frame 选样器；`ManifestReport`/`AnchorManifest`/`FreezeReceipt`/`SplitDisjointness`/`FrameTask`/`OtherSplit`/`AnchorFrame`/`ProvenanceClass`/`ExposureStatus`/`ManifestError` 与 `manifest_path`/`manifest_value`，读 `res1-anchor-frame-1` 输出 `res1-anchor-manifest-1`。它校验必填字段（含 `other_splits[].task_set_digest`）、日期、`target_sizes` 严格升序、`min_per_family`、枚举与 SHA-256 形状（`sha256:<64 hex>` 或裸 64 hex，统一规范成小写前缀形式），按 family `BTreeMap` 顺序与族内 `sha256(seed + "\n" + task_id + "\n" + content_sha256)` 升序做 round-robin，因此每个 `n` 的集合是更大 `n` 的前缀（nested superset）；`min_per_family` 是选样下限：frame 的每个 family 都选到至少该数才记 `ok`，否则 `insufficient` 并在 `insufficient_reasons` 给 `n_exceeds_available`/`family_below_min_per_family`（选样继续，`required_n`/`available_n` 与逐族计数如实输出）。选中 task_id 出现在 `other_splits` 时记 `overlap`（`insufficient` 优先），否则 `ok`。`frame_digest` 是规范化 frame（未知字段忽略、tasks 按 id、splits 按 id、SHA 规范化）的 SHA-256；`task_set_digest` 按 sorted `[{task_id, content_sha256}]` 复算（纯 task set 身份，与 frame/n 无关），`selection_digest` 按 `{frame_digest, n, selected}`、`freeze_receipt.digest` 按 `{task_set_digest, selection_digest, frame_digest, n, recorded_at}` 用键排序的紧凑 canonical JSON 复算；`disjointness` 给每个 split 的 task-ID overlap、原样回显的 `checked_digest`（frame 声明的目标 split `task_set_digest`，供 claim 的 `disjoint_from` 直接填写）与 `selected_ids_digest`（`sha256(canonical(sorted selected ids))`）。只读一个文件，不跑 suite、不联网、不写文件、不调用模型；不测量、不认证、不替代 owner 签署。
- `tests/res1_anchor_manifest.rs`：44 项固定 4 个 target sizes 的 nested superset 前缀关系、round-robin 家族配平、同输入两次与输入顺序反转逐字段一致；固定 `n` 超出可用任务、某族选中数低于 `min_per_family` 与两者同时发生的 `insufficient`、`insufficient_reasons`、`required_n`/`available_n` 与逐族计数；固定 `other_splits` 有/无 overlap 的 `overlap`/`ok`、全部 split 输出、`insufficient` 优先于 `overlap`、split 内重复 task_id 只计一次；固定 `task_set_digest`、`selection_digest` 与 freeze receipt 的显式 canonical JSON 复算、golden digest 向量、只改 `other_splits[].task_set_digest` 时 `frame_digest`/`selection_digest`/`freeze_receipt.digest` 全部改变而 `task_set_digest` 不变、`selected_ids_digest` 的 sorted-ids 复算、`checked_digest` 原样回显、`n` 改变 digest、裸/大写 hex 与 `sha256:` 前缀同 digest、未知顶层/task/split 字段不改变报告、缺省/null/空 `other_splits` 等价；固定重复 task_id/split_id、非法 SHA、未知枚举、坏 schema/缺必填/范围错误的 typed error，以及 `recorded_at` 的 Gregorian 日历日期表驱动边界（闰日 2024-02-29/2000-02-29 合法，2025-02-29/1900-02-29、月 13/00、`2026-04-31`、长度错误、尾随字节与非 ASCII 数字非法）；固定 manifest 输出填入 `res1-claim-1` 后 `--res1-check` 不报 stale/unfrozen 且正确报 `W_ANCHOR_OVERLAP`（库级与 CLI 级往返），陈旧 `checked_digest` 的 `W_ANCHOR_DISJOINT_STALE` 与 C1 cap，以及不带 `anchor` 对象时只报 `W_ANCHOR_NOT_MODELED` 不跑 anchor 检查的反例；固定 CLI 缺值/冲突/多余 positional 退出 2，缺文件/坏 JSON/未知 schema/`status!=ok` 退出 1（仍打印完整 JSON）、人类输出每个 n 一行、`--json` 确定性与不写文件。
- `src/res1_anchor_sim.rs`：`--res1-anchor-sim` 的只读确定性 Monte Carlo 校准器；`SimReport`/`SimCell`/`RateInterval`/`SimRequest`/`Model`/`ModelKind`/`AnchorSelection`/`DisasterUnit`/`Aggregation`/`Rule`/`SimError` 与 `sim_path`/`sim_value`，读 `res1-anchor-sim-request-1` 输出 `res1-anchor-sim-1`。每个 `(n, delta_pp, rule, model)` cell 跑 `replicates` 次：legacy `independent` 逐个 Bernoulli 抽 `q` 的退化事件，`fixed_k` 固定 `k` 个退化且不抽 PRNG；legacy 每个 replicate 的 splitmix64 seed 只由 `sha256(seed + "\n" + n + "\n" + replicate_index)` 派生（digest 前 8 字节大端），不用系统随机、时间或进程熵，因此同一 `n` 下所有 legacy cell 共用 random numbers，跨 rule/delta/model 差异是配对比较；point estimate 为 `100*degraded/n`。新 kind 在 request 级 `universe_n`/`family_count`/`anchor_selection`/`selection_seed`/`anchor_order` 上定义 universe、`family(i)=i mod family_count` 与冻结 anchor（round-robin/fixed_ids 嵌套、SRS 不嵌套），用 `universe-task`/`family`/`disaster`/`run`/`trial` 五条 n-invariant purpose 流和 `anchor-selection` 流模拟 `family_clustered`（族级 Bern 随机效应）、`single_disaster`（base 退化 + 单一位点灾难）与 `run_noise`（每 run 共享 regime + `run_count` trial 聚合，majority 平局不算失败）；新参数全部必填、有范围校验、无默认值，新字段出现在错误 kind 或错误模式上是 typed error，`universe_n`/`family_count`/selection 组合在解析后统一 fail-closed 校验。单侧 exact 二项上界（`alpha` 限于 (0, 0.5]）`k=0` 用 `1-alpha^(1/n)`、`k=n` 为 1、其余用 log-space 二项 CDF（log-sum-exp）加二分求最大 `p`，不用正态近似；`point_only_rejects` 记 reject/C1/C2，`point_or_upper_rejects` 只编码 T-03 规则列的直译（reject/C2，无 C1 分支），输出 `count/replicates` 比例、Wilson 95% 区间（`z=1.959963984540054`，1e-12 吸附；`fixed_k` 为退化 `[rate, rate]`，新 kind 一律 Wilson）与 mean point/upper。`min_anchor_n` 只把 `n` 低于它的 cell 标 `below_min_anchor_n`，不改变模拟、比例或决策。`request_digest` 是规范化 request（未知字段忽略、字段重排与 JSON 空白无关、`min_anchor_n` 与新请求字段缺省不序列化、model 按 kind 只序列化自身字段、`anchor_order` 保序）的 SHA-256；caveats 在 legacy 六条之上按是否含新 kind/是否混合条件追加。只读一个文件，不跑 suite、不联网、不写文件、不调用模型；模拟注入假设，不是实测、不是 power proof、不是 owner 签署。
- `tests/res1_anchor_sim.rs`（76 项）与 `src/res1_anchor_sim.rs` 模块内单元测试（14 项）：固定 q=0 时 n=5/delta=10 的 point_only 全 C1 与 mean upper 45.07、point_or_upper 全 reject、n=29 的 C2 与 mean upper 9.81、q=1 全 reject、`fixed_k` k=0/k=n 边界与 k=1 的 exact 上界 65.74/39.42/15.34、exact 上界 k=2/n=5、k=10/n=29、k=999/n=1000 与 log-space 下溢路径、alpha=0.01/0.05 与 delta=9/11 的分类切换、PRNG 金标计数/均值（seed=`prng-golden-seed`、q=0.4、reps=200）、mean_point 对 q 的 3 SE 统计检查、同一 n 的 common random numbers（跨 rule/delta/model 均值逐位相同）、Wilson 0/200 与 150/200 参考值、同 seed 逐字节复现、不同 seed 计数不同但比例接近、cell 输出顺序（n/delta/rule/model 嵌套）与 rates 求和/区间包含比例；固定 `min_anchor_n` 只改 status 且不改变模拟数值而 digest 改变、未知字段与字段重排不改变 digest、canonical digest 独立复算、改 seed/replicates/alpha/n_values/delta 改变 digest；固定 q/k/replicates/alpha/rule/kind/model id/n_values/delta_pp/min_anchor_n/缺 schema/缺 seed 的 typed error（含 alpha>0.5 拒绝、0.5 接受）；固定 README legacy 示例的 digest `969df6c7...` 与 8 行输出逐字节 golden、cell 键集恰为 14 个、legacy canonical 不含新键、混合请求不改 legacy cell 数值；固定新 kind 的 universe/selection 必填、每 kind 必填参数、跨 kind 字段拒绝、`universe_n` 覆盖最大 n 与上限、`family_count` 必需/缺席/边界、三种 selection 字段一致性、`anchor_order` 重复/越界/长度不足、π/q/ρ/run_count/aggregation/disaster_unit 范围；固定 M3 混合均值、`n=F` 时族比例极限、`m3_family_composition_is_ceil_floor`、M4 task 命中 `100/N` 与 reject `n/N` 的 n 不变量、M4 family 超几何（冻结 anchor 的条件期望 0.75 与跨 400 个 selection seed 的平均 0.8409）、round-robin family 饱和、n=N 对 `fixed_k(k=1)`、disaster_prob=0 对 base_q、M5 ρ=0 的三种聚合变换率 27.1/2.8/0.1、K=1 对单族混合均值、聚合排序与 K 单调、majority 平局规则、零失败全 C1；固定 universe 流 n-invariant、round-robin anchor 计数随 n 单调、selection_seed 只换 anchor 不换退化集、`family_q_low == base_q` 时 M3(π=0) 与 M4(disaster_prob=0) 逐 replicate 同退化流、M3 计数方差含 design effect（1.335 且显著高于 iid 1.125）、M5 K=1 regime 混合方差 8.82、新 kind 同 request 重放逐字段一致；固定新字段 digest canonical 复算、逐字段改 digest 而重排/未知字段不变、anchor_order 顺序进 digest、每个新参数单独改变 digest、caveats 条件追加（6/12/13 条）、request-1 接受而 request-2 拒绝；固定 CLI JSON 顶层与 cell 键集、新 kind 非法请求退出 1、人类输出每 cell 一行且字段顺序与 legacy 一致、只读不写文件。
- `src/bfcl_pins.rs`：BFCL v3 simple/multiple/live-simple/parallel pin 的单一归属：`BfclCategory`（`simple`/`multiple`/`live-simple`/`parallel`）、每类 revision、两个文件名、两个文件 SHA-256、catalog id 与 HF base URL；`--fetch-bfcl`、`--tool-suite` 与 `--fetch-dataset` 的 BFCL sidecar 生成共同引用；内嵌 `datasets/catalog.json` 的 BFCL 条目由 `tests/dataset_catalog.rs` 的 catalog-vs-pins 测试逐 revision/逐文件 path/SHA-256 对齐，防止单边更新漂移。
- `src/repo_guard.rs`：运行时仓库根发现：从目标祖先向上找 `.git` 或带 `[workspace]` 的 `Cargo.toml`，并叠加构建 checkout；供 fetch 的仓内目标与 tool-suite 的仓内数据目录共用。
- `src/bfcl_fetch.rs`：`--fetch-bfcl` 的固定 pin 数据获取；Hugging Face revision `61fc0608...` 与两个文件 SHA-256 来自 `bfcl_pins`，下载用 `curl -q --fail --location --proto =https --proto-redir =https ...` 写唯一同目录 `.part` 临时文件，流式校验后 rename 并回读复算；sidecar 先暂存再随数据发布；目标经运行时仓库根检查后拒绝仓内路径，`possible_answer` 符号链接与 sidecar 目录目标在下载前拒绝；已存在且不同的数据文件默认拒绝、`--force` 只覆盖这两个数据文件；报告 schema 为 `res0-bfcl-fetch-2`（含 license/attestation/caveats），不新增 Rust 依赖，也不写仓库。
- `tests/bfcl_fetch.rs`：用 tempdir 合成 BFCL 文件与合成 pins，固定本地源获取与 sidecar、`--tool-suite` 可直接加载结果、哈希不匹配删除 `.part` 且目标无文件、仓内路径与 `..` 穿越拒绝且不创建目录、运行时发现的 fake checkout 也拒绝、`possible_answer` 符号链接（含指向仓内 sentinel）拒绝且不写入、sidecar 目录在数据发布前拒绝、已有 `.part` 不被删除、sidecar 无 `--force` 也重建、非法 HF revision 在 curl 前拒绝、已存在文件无 `--force` 拒绝、有 `--force` 覆盖且不动其他文件、源文件缺失失败、`res0-bfcl-fetch-2` JSON shape，以及 CLI 缺值、`--force` 单独使用、与 `--tool-suite`/`--run-all`/`--ledger`/`--compare`/`--history`/`--out` 混用退出 2。
- `src/tool_suite.rs`：`--tool-suite` 的仓外 BFCL simple/multiple/live-simple/parallel loader（按 category 选文件名与 pin；multiple 必须 2-4 个函数，expected function 由 possible_answer 名称精确选出，distractor 不匹配；simple/live-simple 忽略 possible_answer function key；parallel 必须恰好 1 个 question function、2-8 个 expected calls，每个 expected call 的函数键与 question schema name 精确相等，且每条 expected call 的 alternatives 独立保留）、JSONL predictions 读取与字节 digest、`sha256(id + 0x00 + decimal seed)` 确定性抽样、Rust 父进程 derived expected-call 匹配与 `res0-tool-call-3` 报告（新增 `category` 与 `matching_scope`）；matcher 按官方 checker 的 parsed-JSON 语义处理 schema type（含 possible-answer 类型与 schema 类型不同时的 variable fallback）、standardize_string、dict/list-of-dict per-key allowed values 与 schema-name（含 dotted→underscore），非标准 schema type 回退到旧的递归 matcher；parallel 按官方 `parallel_function_checker_no_order` 的 candidate-count equality 与 possible-answer-order greedy 占用（不是最大二分匹配）；报告同时给 literal round-trip 与 schema-valid 两套 derived oracle，parallel 的计数覆盖所有 expected calls 且只有整条 call list 通过才计入；`--bfcl-data` canonicalize 后拒绝仓内路径，questions/possible_answer/sidecar 子路径解析到仓内或 `possible_answer` 目录为符号链接也拒绝，`SHA256SUMS` 存在时必须与所选类别两个文件一致，文件哈希与固定 revision/hash pin 比较并记 `pin_verified`；逐 case 记 `expressible` 与 `sample.inexpressible`/`sample.reachable`/`dataset.expressible_cases`（derived-matcher reachability，不是官方 ceiling）；expected 只在内存中使用，不写报告或仓库，数据错误为 typed error 且不产生报告。
- `tests/run_all_tool.rs`：用 tempdir 合成 BFCL 数据与 predictions，固定 `--run-all` 无 tool 数据时仍有 6 个 suite、tool 行为 `not_run`/`NOT_RUN`/0 且 ledger 只有 5 条；有 tool 数据时 tool 行 C1/C0、selected count、revision、questions/possible_answer 哈希、predictions digest、dataset_pin_verified、claim_scope/evidence_level、gold/contamination 与排序 selected ids 正确，ledger 写 6 条且 tool `measurement_id` 可复算、`--history` 可见；缺少 `--bfcl-data` 或 `--tool-predictions`、`--tool-sample 0`、非法整数退出 2；`--compare`/`--history` 与 tool 参数混用、`--tool-suite --run-all` 仍退出 2。
- `tests/provenance.rs`：固定连续两次 `run_all(None)` 的 provenance 相等、`fixture_digest` 为 64 位十六进制、`orsi_version` 非空；`--run-all --ledger` 五条记录都含 provenance 且同一批次字段相同；`--run-all --out` 的 summary JSON 含 provenance；未设置 `ORSI_BUILD_COMMIT` 时 `build_commit=unknown`，设置时报告该值；`python_version=None` 序列化为 `null` 且摘要显示 `unavailable`；摘要行折叠换行、制表符与控制字符而 JSON 保留原始探测值。`src/provenance.rs` 的单元测试还用 golden digest 固定 11 个 embedded fixture 的覆盖。
- `tests/tool_call.rs`：固定 matcher 的 official type/string/dict/list-of-dict/name 语义（含 possible-answer 类型与 schema 类型不同时的 variable fallback）、非标准 schema 回退（含 numeric string）、大整数精确比较、数组顺序/长度、dict 多余/缺失/值差异、list-of-dict literal 形状拒绝、标量与数组/null 类型不匹配、缺失 optional（含空串 alternative）/缺失 required、额外参数、零/多个 calls；固定同 seed 抽样确定、不同 seed 变化、`--sample 0` 与孤立 tool flag 退出 2；固定仓外数据目录/文件缺失、仓内目录拒绝、questions/possible_answer/SHA256SUMS 子路径符号链接进入仓内拒绝、`possible_answer` 目录符号链接拒绝、JSONL 坏行行号、SHA256SUMS 不匹配拒绝与匹配后的 `sha256sums_verified`/`pin_verified` 标注、predictions 缺失 id 视为空 calls、revision sidecar、`predictions_sha256` 与 `candidate_id`、数组 alternative 可匹配、空 alternatives 的 `expressible=false` 与 reachable 计数、dict schema 的 schema-valid prediction 通过而 literal 形状失败、simple/live-simple 忽略 possible_answer function key、multiple 要求 answer name 精确相等、short possible_answer 名拒绝与 underscored schema 名接受；固定 `gain > 0` 为 C1/ACCEPT、`gain = 0` 为 C0/REJECT、`res0-tool-call-3` JSON shape 与默认值、caveat 的零字节抽样公式与 reachability/oracle 说明、`--json`/`--out` 字节一致且无 `.tmp`；固定 `--tool-suite --ledger` 写一条 tool 记录（claim_scope/evidence_level/revision/questions/possible_answer 哈希/predictions digest/selected ids/measurement id），`--history` 可见，且 `--run-all` 专用 tool 参数仍与 `--tool-suite` 冲突退出 2；另固定 multiple 合成集（2-4 个函数、expected 为第二个函数）的 expected 命中通过、distractor/0 calls/2 calls 失败，question 1/5 个函数退出 1，live-simple 文件名与 pin，report v3 的 category/matching_scope，`--bfcl-category` 缺值/非法/脱离 `--tool-suite`/与 `--run-all` 或 `--fetch-*` 混用退出 2，以及 multiple ledger 记录的 category 与 measurement。

## 标准

见 [RES-0 规范](../../.agents/plans/2026-11-08-rsi-eval-standard-v0.md)。本 demo 的玩具 evaluator 实现 C0/C1/C2/C3、Reject 与 UNSCORED；C4（复利）未实现。真实 `--real` 是 C1 单 case smoke，`--real-suite` 是 C1 split/verifier harness smoke；`--shared-suite` 用 14 条 synthetic shared-change fixture 演示 C3 判定字段，但因候选代码与 verifier 同进程而把 claim 封顶 C1；`--isolated-suite` 用 14 条 synthetic isolated fixture 做可信 runner + 嵌套 worker 的 C3 机制演示，expected 由父进程运行时计算、不进 fixture/lock/报告，candidate 无法改父进程断言，重复或 candidate-shaped 结果行会被拒绝；但本地进程隔离不是 OS sandbox 或外部 attestation，anchor 是方向性合成集合，该 demo 不是公共 benchmark 证据，也不是模型能力证据。`--selection-suite` 在同一个 isolated evaluator 上跑 4 个手写候选，演示如何接受 good（C3）、降级 gate-only（C2）、拒绝 harmful（大整数 anchor 回归）与 placebo（C0）；fixture pins 先按 lock 校验，候选作为 `proposal_not_in_lock` 运行；它只是多候选 grade 判别演示，不做排序、阈值、best-pick 或候选生成，不改变 isolated C3 的 `mechanism_demo` 定位，也不是模型能力或公共 benchmark 证据。`--tool-suite` 读仓外 BFCL v3 simple/multiple/live-simple/parallel 数据与 saved predictions（`--bfcl-category` 选择，默认 simple；parallel 为 official no-order greedy 的 derived 实现），在 Rust 父进程做 derived expected-call 匹配，不执行 candidate 代码、不调用官方 AST checker；`--bfcl-data` 拒绝仓内路径，`SHA256SUMS` 与所选类别的固定 revision/hash pin 会被校验或标注，matcher 按官方 checker 的 parsed-JSON 语义处理 schema type、standardize_string、dict/list-of-dict per-key values 与 schema-name，非标准 schema type 回退到旧递归 matcher，报告同时给 literal round-trip 与 schema-valid 两套 derived oracle，`expressible`/`reachable` 只是 derived-matcher 术语；multiple 按官方 one-expected-call 选择语义记 `matching_scope=expected_function_only`（exact answer name 选 2-4 个函数中的期望函数，distractor 不参与）；live-simple 的 `matching_scope=single_function_live`；parallel 要求 2-8 个 expected calls、candidate 数相等并按 possible answers 顺序贪心占用，记 `matching_scope=parallel_no_order_greedy`，不是最大二分匹配也不是 leaderboard 分数；三者都不是 sealed。抽样确定且 candidate 作者与 gold 同 UID 可读；`gain > 0` 报 C1、`gain = 0` 报 C0，anchor/transfer NOT_RUN，gold 在仓外，因此它不是 BFCL accuracy、Agent 能力或 RSI 证据；`--run-all` 可通过 `--bfcl-data`/`--tool-predictions` 可选纳入 tool suite，未提供时 summary 保留 `NOT_RUN` 行且不写 ledger 记录。`--run-all` 把上述仓库内 suite 的既有结论与可选 tool 行汇总为 `res0-demo-summary-2`，`--out` 只负责原子写文件；两者都不重新评分、不改变任何 suite 的 grade，summary 是 demo 汇总，不是公共 benchmark、模型能力或 selection policy 证据。`--ledger` 只把同样结论追加到 `res0-ledger-4` 本地 JSONL 归档，`--history` 只读回放；`--compare` 只读同一 ledger 做同 suite 的逐项 diff；只有 `measurement_id` 相同（同 suite、case 集、候选集、fixture/tool 版本；tool 还包括 category、dataset revision、两个数据文件字节、predictions、selected ids 与执行器版本）的记录才标记 improved/regressed，`UNSCORED` 是未测量而不是低于 C0 的等级（标 `not_measured`），`NOT_RUN` 不写成 C0 且不写 ledger；不可比记录标 `not_comparable` 并由 `--fail-on-regression` 失败关闭；grade rank 为 `C0 < C1 < C2 < C3 < C4`，`REJECT` 单独作为最差/特殊值（任何 -> `REJECT` 是 regression，`REJECT` -> 任何是 improvement；`ACCEPT -> REJECT` 也是 regression），不引入总分、排名、加权或自动选优，ledger 记录可能来自 synthetic、real 或 tool suite，`measurement_id` 不同即不可比；summary 与 ledger 记录都带本地 `provenance`，但它只记录 crate 版本、fixture 集合与探测到的环境，不是签名或外部 attestation（`build_commit` 可能为 `unknown` 且是未经验证的声明值，`fixture_digest` 只做 fixture 漂移检查，`python_version` 可能缺失）；`run_id` 不是签名，`measurement_id` 只是本地测量身份、不是签名，`report_sha256` 不是外部 attestation，ledger 同样不是公共 benchmark、模型能力或 selection policy 证据。RES-0 v0.1 的五项决策候选（C1 显式分支、anchor 最低 5 条、`BudgetContract`、D 路径、C3 三层独立）仍待 owner 签署，见 [决策包](../../.agents/plans/2026-11-12-res0-v0.1-decisions.md)；本 demo 没有按尚未签署的推荐项改 schema。`--audit-report` 只检查一份本地报告的字段自洽，不证明报告真实、不重跑模型、不替代外部审计或 attestation。
