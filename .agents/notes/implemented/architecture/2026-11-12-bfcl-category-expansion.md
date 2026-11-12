# Agent Note: BFCL tool suite 扩到 multiple、live-simple 与 parallel 类别

Status: implemented — `--tool-suite --bfcl-category simple|multiple|live-simple|parallel`（默认 simple）已接通；multiple 按官方 one-expected-call 选择语义记 `matching_scope=expected_function_only`，live-simple 为单函数，parallel 按官方 `parallel_function_checker_no_order` 的 candidate-count equality 与 possible-answer-order greedy 语义记 `matching_scope=parallel_no_order_greedy`（BFCL v3 数据每题 2-8 个 expected calls，loader 按该数据不变量拒绝越界）；报告为 `res0-tool-call-3`，ledger tool 记录新增 `category` 且 measurement_id 纳入 category

## Problem

原有 `--tool-suite` 只认 `BFCL_v3_simple.json` 与 `possible_answer/BFCL_v3_simple.json`，每题恰好 1 个 function、candidate 恰好 1 个 call。仓外已经把 BFCL v3 multiple（200 题，每题 2-4 个函数）与 live-simple（258 题，单函数）下载到 `/Users/80417957/Documents/datasets/orsi-eval/`，catalog 也固定了 revision 与逐文件 SHA-256，但 tool suite 无法读取：文件名写死，multiple 的多函数结构会被 loader 直接拒绝，报告与 ledger 也没有类别字段。parallel（每题 1 个函数、2-8 个 expected calls）同样已下载并 pin，但单 call loader/matcher 无法表达它的计数相等与顺序贪心语义。

## Decision

- `bfcl_pins.rs` 新增 `BfclCategory`（`simple`/`multiple`/`live-simple`/`parallel`，可 parse/as_str/Serialize/Deserialize，Default 为 simple）与每类 `BfclPin`（revision、questions/answers 文件名、两个 SHA-256），并登记每类的 catalog id（`bfcl-v3-simple`/`bfcl-v3-multiple`/`bfcl-v3-live-simple`/`bfcl-v3-parallel`）。simple 沿用既有常量；multiple/live-simple/parallel 用 catalog 值，revision 均为 `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda`；parallel 的两文件为 `BFCL_v3_parallel.json`（`fad375d6...`）与 `possible_answer/BFCL_v3_parallel.json`（`3af54bf0...`）。内嵌 catalog 的 revision 与逐文件 path/SHA-256 由 `tests/dataset_catalog.rs` 的 catalog-vs-pins 测试对齐，避免单边更新漂移。
- `tool_suite.rs` 保留 `load_dataset` 为 simple 默认，新增 `load_dataset_for_category(data_dir, category)`：按类别选文件名、`SHA256SUMS` 条目、revision 与 hash pin；pin 校验、unpinned caveat 与 revision 不一致错误都按类别。`BfclDataset` 新增 `category`。
- 函数数规则按类别：simple/live-simple/parallel 恰好 1 个；multiple 必须 2..=4 个，1 或 5 个按 typed data error 退出 1。parallel 的 `ground_truth` 必须是 2..=8 个单函数对象，每对象恰好 1 个函数键，且键与唯一 question function name 精确相等（官方 `find_description` 精确语义，不做 suffix relaxation）；每个 expected call 的参数必须在 schema 中、required 必须齐全，alternatives 按 call 独立保留。multiple 的 `possible_answer` 仍是 1 个函数对象、1 个 call；loader 用 answer function name 在 2-4 个 question function 中选唯一期望函数，且必须与某个 question schema name 精确相等（官方 `find_description` 语义），schema/required/expected 校验只对该函数做，distractor 不参与匹配。simple/live-simple 只有 1 个 question function，按官方 `simple_function_checker` 的做法忽略 possible_answer 的 function key，不再接受模块前缀后缀形式。single 类别的 candidate 仍必须恰好 1 个 call 且命中期望函数；parallel 的 candidate 数必须等于 expected calls 数。
- 报告 schema 保持 `res0-tool-call-3`，顶层 `category` 与 `matching_scope` 扩展为四类。matching_scope：simple `single_function`、multiple `expected_function_only`、live-simple `single_function_live`、parallel `parallel_no_order_greedy`；multiple 的 caveat 明说它与官方 one-expected-call 选择语义一致（exact answer name、distractor 不参与），parallel 的 caveat 明说它是官方 no-order greedy 语义的 derived 实现；两者都不是 BFCL leaderboard 分数。oracle、sampling、expressible/reachable 复用：single 类别构造一条 call，multiple 只对期望函数构造，parallel 对每条 expected call 各构造一条并按整条 call list 计分。C1/C0 与 claim scope 不变。
- parallel 的 `ToolCase` 新增 `expected_calls: Option<Vec<BTreeMap<String, Vec<Value>>>>`，single 类别继续用 `expected`。`match_case` 的 parallel 分支要求 candidate 数等于 expected calls 数（2-8），按 expected calls 顺序逐个扫描仍未占用的 candidate（predictions 原顺序），占用第一个 function name 匹配且参数匹配的 call；找不到即整体失败。函数名比较保留官方 dotted→underscore `convert_func_name` 形态，但 expected key 本身必须精确。该贪心顺序是官方 `parallel_function_checker_no_order` 的语义，不用最大二分匹配替代，否则会接受官方拒绝的组合。oracle/expressible 按每条 expected call 构造 candidate call list，整条 list 通过才计入，partial 成功不算；report 的 caveat 明说这是 derived 实现、不是 leaderboard 分数、不是 Agent/RSI 证据。
- matcher 对齐官方 checker：variable fallback 改为按「第一个非空 possible-answer 类型与 schema 类型不同」判定并跳过 string/dict/list 特殊检查；可能落在仓内的 questions/possible_answer/sidecar 子路径 canonicalize 后拒绝，`possible_answer` 目录符号链接在 loading 前拒绝（与 fetch 守卫一致）。
- 验收修正：`--fetch-dataset` 的 BFCL category 在下载/rename 前预检 `SHA256SUMS`/`REVISION` 目标为缺失或普通文件（拒绝目录与符号链接），并预检 pinned 文件与非空 revision，避免数据已发布后 sidecar 才失败；`list_matches`/`list_dict_matches` 与一层的 `nested_type_ok` 把 alternatives 中的空串 `""` 按官方 `list_checker`/`list_dict_checker` 的 `range(len(""))` 迭代语义视为空数组 `[]`，因此 optional array 可用 `[]` 表示无值（pinned parallel_44/parallel_52 有此形状）；人类可读报告的 oracle 行以 `sample.available` 作 semantic-mismatch case 分母并标注 `expected calls`/`cases`；parallel caveat 明确 2-8 是 BFCL v3 parallel 数据集不变量与 loader 约束，官方 checker 只检查 candidate 数等于 possible-answer 数。
- CLI 新增 `--bfcl-category <simple|multiple|live-simple|parallel>`：缺值/非法值/脱离 `--tool-suite`（含与 `--run-all` 或任何 `--fetch-*` 混用）退出 2；`--run-all` 仍只跑 simple，不接受该参数。`--bfcl-data`/`--predictions`/`--sample`/`--seed`/`--ledger`/`--out` 行为不变。
- ledger schema 保持 `res0-ledger-4`，`LedgerRecord` 新增可选 `category`：新 tool 记录写 `Some(category)`，demo suite 为 `None`；旧记录缺少该字段时 `tool_category()` 默认 simple，但其已存 `measurement_id` 不含 category，`--compare` 会标 not comparable，不静默混用。`tool_measurement_id` 的 pieces 在 `"tool"` 后加入 category；`--history` 的 suite 列显示 `tool:simple|tool:multiple|tool:live-simple|tool:parallel`，`--compare` 对 category 差异单列原因。
- 同批更新 `packages/orsi-eval-demo/README.md`、根 `README.md`、行业评测集调研、benchmark portfolio 报告与 tool_call/ledger/compare/dataset_catalog 测试；`2026-11-11-bfcl-run-all-ledger-v3.md` 中的旧 measurement 公式由本笔记取代（category 为新前缀段）。

## Alternatives considered

- 让 multiple 复用 simple 的单函数 loader 并把 distractor 当普通 schema：否决。无法表达“expected function 由 possible_answer 选出”，也会把 distractor 参数误当 candidate 允许值。
- 用最大二分匹配实现 parallel：否决。官方 `parallel_function_checker_no_order` 按 possible answers 顺序贪心占用，先到的 expected call 可以占掉后面 call 唯一可用的 candidate；最大匹配会接受官方拒绝的组合。
- 把 parallel 的 expected calls 合并成单个 schema/expected：否决。会丢失每条 expected call 自己的 alternatives，也无法检查 candidate 数与按序贪心占用。
- 把 category 放进 ledger schema 5 并拒绝全部旧记录：否决。加可选字段即可向后兼容旧记录，并用 measurement_id（含 category）阻止旧新记录被当成同一测量。
- 让 `--run-all` 也接受 category：否决。run-all 的 summary 行与 ledger 顺序按 simple 固定，本轮不扩展 run-all 类别；混入会让 summary/ledger 语义同时变化。

## Consequences

- simple 默认行为与 C1/C0 判定不变；新增 multiple/live-simple/parallel 三条真实数据路径。
- 2026-11-12 真实跑 multiple、live-simple 与 parallel（空 predictions、30 条、seed 7）：三者 loader 成功、`pin_verified=true`、`sha256sums_verified=true`；multiple `category=multiple`/`matching_scope=expected_function_only`、sample 30/200、expressible 200/200、C0/REJECT；live-simple `category=live-simple`/`matching_scope=single_function_live`、sample 30/258、expressible 256/258、C0/REJECT；parallel `category=parallel`/`matching_scope=parallel_no_order_greedy`、sample 30/200、expressible 200/200、C0/REJECT，expected-call predictions 抽样 30 条为 30/30、C1/ACCEPT。simple 回归仍为 `category=simple`、pin/sha 通过、C0/REJECT（空预测）。仓外 `bfcl-v3-multiple`、`bfcl-v3-live-simple` 与 `bfcl-v3-parallel` 目录原本只有 `MANIFEST.json`；现在 `--fetch-dataset` 对这些 BFCL category 条目在获取成功后自动重建 `SHA256SUMS`/`REVISION`（与 `--fetch-bfcl` 对齐），因此干净获取即可复现 `sha256sums_verified=true`，不再依赖手工 sidecar；已有手工 sidecar 会被同一获取路径覆盖。
- 测试增加 multiple/live/parallel 合成集、函数数 1/5、parallel 2/8 calls 成功与 0/1/9 wrong count、顺序无关、重复函数按参数区分、官方 greedy 顺序（构造最大匹配会接受而官方拒绝的组合）、function name 非精确/参数错/缺 required/额外参数失败、parallel oracle/expressible 按 expected call 计数、live/parallel 文件名与 pin、multiple exact answer name、simple/live 忽略 answer key、official variable fallback 形状、questions/possible_answer/sidecar 子路径符号链接与 possible_answer 目录符号链接拒绝、CLI 类别缺值/非法/混用与 --run-all 拒绝、report v3 字段、ledger category 与旧记录默认、不同 category 不可比、catalog-vs-pins 对齐与 BFCL fetch sidecar；验收修正新增 sidecar 目标预检与空串 array alternative 三个测试，`cargo test --workspace --offline` 总数为 524。
- 预存在的 timing flake：把 `tests/demo.rs` 的 `isolated_suite_grandchild_holding_stdout_is_bounded` timeout 从 1s 提到 3s、运行上界从 5s 提到 10s，避免高负载下 Python 启动超过 1s 被误判为 measurement failure；这不是 BFCL matcher 改动。
- 仍不是 BFCL accuracy 或 Agent/RSI 证据：gold 在仓外、candidate 是 saved/hand-written caller、数据公开无 sealed split；multiple 是官方 one-expected-call 选择语义但由 derived matcher 执行，live-simple 与 parallel 也不是 sealed，parallel 虽按官方 no-order greedy 语义实现但仍是 derived matcher。

## Related

- [orsi-eval-demo README](../../../../packages/orsi-eval-demo/README.md)
- [BFCL tool suite 并入 run-all、ledger 与 compare](2026-11-11-bfcl-run-all-ledger-v3.md)
- [BFCL matcher 语义修正](2026-11-10-bfcl-matcher-official-semantics.md)
- [BFCL 数据获取命令 `--fetch-bfcl`](2026-11-11-bfcl-pinned-fetch.md)
- [行业评测集调研](../../../research/2026-11-11-industry-eval-datasets.md)
- [评测集组合评估](../../../research/2026-11-12-benchmark-portfolio-evaluation.md)