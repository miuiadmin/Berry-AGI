# Agent 评测数据集调研：BFCL v3 simple 作为 C1 tool-call harness smoke

Type: survey
Status: current
Updated: 2026-11-12

一句话说明：对 2026 年公开的 Agent/工具调用评测数据集做许可、verifier、离线可运行性与污染审计；结论是当前约束下没有数据集能支撑多步 Agent 证据，第一步只推荐 BFCL v3 simple 子集做 C1 tool-call harness smoke。

## 结论

在「Rust + embedded fixture + 无模型 / 无 Docker / 无 API key」的当前约束下，没有一个公开数据集能提供多步状态化 Agent 任务完成证据。能本地、确定性、低代价接入的只有单轮 function-call 数据集；能代表 Agent 的 AppWorld、Terminal-Bench 2、OSWorld、WebArena 都需要 Python 运行时、Docker/VM、模型或外部服务。

第一步推荐 [BFCL（Berkeley Function Calling Leaderboard）](https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard) v3 simple 子集，pin HF revision `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda`，抽样 30-50 条，作为 `tool_call_harness_smoke`。它只补 tool-call correctness 轴，claim 固定 C1：无 anchor、无 transfer、candidate 是 saved predictions 或手写 caller、gold 与 candidate 同 UID 可读、数据全公开无 sealed。运行器拒绝仓内数据目录，`SHA256SUMS` 存在时必须与文件一致，文件哈希与固定 pin 不一致时标注为 unpinned copy。

不接受以下说法：BFCL 是 Agent 评测、BFCL 子集通过率是 BFCL 分数、C1 smoke 是模型能力或 RSI 证据。BFCL simple 是单轮 function call，不是多步 Agent 任务；本 demo 也不调用官方 AST checker，只做 Rust 侧 derived expected-call 匹配。

若目标必须是 Agent 任务完成或 RSI 证据，先放宽模型、Docker 或外部数据约束，再评估 AppWorld、Terminal-Bench 2 与 EvoAgentBench；不能靠改标签把 BFCL 抬到 C2/C3。

## 方法与证据

本轮由 4 路侦察、2 路评审、综合、红队与修订组成：侦察覆盖 Agentic 基准、tool/function-calling、coding/RSI 与数据集基础设施；评审分别检查 RES-0 集成适配与 verifier/污染效度；红队修正了至少 4 处会影响决策的事实错误（tau2 默认含 LLM judge；TB2 2.x HF 卡无 canary；AppWorld test 无 key 不能完整运行；EvoAgentBench 的 test 隔离未核实）。

证据等级：`官方` 指官方仓库/数据集卡/论文；`实测` 指本轮用 curl/HF API 读取文件并复算；`既有` 指 ORSI 既有研究；`未核实` 写 gap。所有 URL 在 §来源 列出。

BFCL v3 本轮实测：

| 文件 | 行数 | 字节 | SHA-256 |
|---|---:|---:|---|
| `BFCL_v3_simple.json` | 400 | 280,474 | `fbc37b2ad252bf9af985582e0e07b456173fe627d957491472ea9cef5fb83158` |
| `possible_answer/BFCL_v3_simple.json` | 400 | 60,809 | `2911a2bc00df82c4f999ffa64fedb0164cb88e96212ffa5972087eb91fd496ee` |

主文件是 JSONL，单行含 `id`、`question`、`function`；`question` 是 messages 数组，`function` 是函数定义数组。possible_answer 单行含 `id` 与 `ground_truth`，参数值是可接受值数组，例如 `unit: ["units", ""]`，不是单一精确值。HF dataset card 标 `license=apache-2.0`、`gated=false`。

## 候选矩阵

| 数据集 | 类型 | 规模 | verifier | license | 本地/离线 | 对 RES-0 的判断 |
|---|---|---|---|---|---|---|
| BFCL v3 simple | 单轮 function call | 400 simple；整套约 11.7MB | AST/可执行匹配，non-live 无 judge | Apache-2.0（HF 卡；数据集再分发需法务确认） | 可离线评分已保存输出；无需 Docker/模型 | 第一步 C1 harness smoke |
| API-Bank | 单轮/多轮工具调用 | 314 对话 / 753 次调用 / 73 API | JSON 评分 + 工具执行；L3 用 ROUGE-L | Apache-2.0（父仓 MIT 口径待核） | 需 Python tool manager 与 DB bridge | 次选；比 BFCL 多工具运行时 |
| AppWorld | 企业应用 Agent | 750：105 train / 60 dev / 168 test_normal / 417 test_challenge | state-based unit tests + collateral damage | public Apache-2.0；protected bundle 再分发须加密 | FastAPI in-process，无外部服务；test 需 partial/full key | gate/anchor/transfer 语义最好，但许可/密钥/法务不适合第一步 |
| Terminal-Bench 2 | 终端 Agent | 89 | 每任务 test script；Harbor/Docker | Apache-2.0 | 需 Docker；tests 在任务容器内，隔离性未证 | 延后；先证明 tests 独立容器/只读挂载 |
| OSWorld | 桌面 Agent | 369 | VM 内执行式评估脚本 | Apache-2.0 | 需 VM/VMware/Docker，部分任务 OAuth/proxy | 太重；非第一步 |
| WebArena | Web Agent | 812 | exact/URL/HTML；fuzzy_match 用 GPT-4 | Apache-2.0 | 需 Docker 自托管站点 + OpenAI key | 不用于确定性 demo |
| AgentBench | 多环境 Agent | 1,014 test / 269 dev | 各环境自指标，无统一 verifier | Apache-2.0 | Docker + MySQL + Freebase/Virtuoso + Redis | 太重；异构 |
| WorkArena | 企业 Web | L1 33 任务/19,912 实例；WorkArena++ 682 | validate() reward | Apache-2.0（GitHub API NOASSERTION 争议） | gated ServiceNow + HF 认证；不可离线 | no-go |
| AgentCompany | 企业 Web | 175 | eval.py，deterministic + LLM judge 混用 | MIT | Docker Compose、30GB+、GitHub 初始化 | no-go |
| AndroidWorld | 移动 Agent | 116 / 20 apps | 设备状态检查 | Apache-2.0 | Android emulator | 延后 |
| tau2-bench | 工具+用户模拟 Agent | 多域 | 默认 reward_basis `[DB, COMMUNICATE]`，COMMUNICATE 是 LLM judge | MIT | 需 user simulator 与 agent API key | 只有 DB/actions 子集确定性；不作为第一步 |
| ToolBench / StableToolBench | 工具调用 | 大规模 API | ToolEval/SoPR 用 GPT judge；ToolBench 需 RapidAPI | 各不相同 | 在线后端或缓存 | 非确定性，no-go |
| SWE-bench Verified/Lite | repo 修 bug | 500 / 300 | FAIL_TO_PASS + PASS_TO_PASS | 仓库 MIT；HF 卡无 license 字段；issue/PR 文本逐 repo | Docker/repo，公开无 sealed | 已用于现有 real suite；不能当 sealed |
| EvoAgentBench | 能力迁移 | 论文 528/267；HF 当前 1,373 五域 | 上游 benchmark verifier；两域 LLM judge | 三处许可口径不一致 | 数据外置、部分需 Docker/加密 | 延后；先 pin 版本与许可 |
| RSIHub | harness 进化 | Terminal-Bench 2 50/19/20；Tau³ 50/20/27 | Harbor + 冻结 evaluator | Apache-2.0 | 底层任务公开；sealed 访问控制未证 | 协议参考，不作第一步数据 |
| RSIGym | 预算化 RSI | 100/89/60/100/37 | Harbor + 服务端 evaluator | CC BY-NC 4.0 | Tinker/E2B/rollout provider；final eval 复用 dev 任务 | 非商用；不可当 sealed |
| MLE-bench / PaperBench | ML/研究 Agent | Lite 158GB / Full 3.3TB；PaperBench gated | Kaggle/LLM judge | 各异 | 凭据/大数据 | no-go |

## 推荐：BFCL v3 simple 的正确用法

**定位。** 新 suite 名 `tool`，`claim_scope=tool_call_correctness_only`，`evidence_level=real_public_harness_smoke`，`candidate_authoring=hand_written`，claim 固定 C1。summary、ledger 与报告必须显式写 `dataset_revision`、`sampling_seed`、`coverage`、`gold_visibility`、`contamination_status`，并加测试锁定「BFCL 最高 C1，不得出现 C2/C3」。

**数据放置。** `--bfcl-data <path>` 指向仓外目录：运行器先 canonicalize，仓内路径（含指向仓内的符号链接）按 typed error 拒绝，不新增 embedded fixture；目录必须含所选类别的两个文件：simple 为 `BFCL_v3_simple.json` 与 `possible_answer/BFCL_v3_simple.json`，multiple 为 `BFCL_v3_multiple.json` 与 `possible_answer/BFCL_v3_multiple.json`，live-simple 为 `BFCL_v3_live_simple.json` 与 `possible_answer/BFCL_v3_live_simple.json`，parallel 为 `BFCL_v3_parallel.json` 与 `possible_answer/BFCL_v3_parallel.json`；questions、possible_answer 与 sidecar 子路径解析到仓内、或 `possible_answer` 目录是符号链接同样按 typed error 拒绝。可选 `REVISION`/`revision.txt` sidecar 与 `SHA256SUMS`（存在时必须列出所选类别的这两个文件且哈希与字节一致，缺条目或不匹配退出 1）。expected 只由 Rust 父进程读取并保留在内存，不写报告、不落仓、不进入 candidate 输入。candidate 是提前保存的 predictions JSONL（`{id, calls:[{name, arguments}]}`，缺失 id 视为空 calls），因此不存在把 gold 泄漏给 candidate 的运行时通道；但 candidate 作者与 gold 同 UID 可读，抽样 id 也可由数据复算。报告写 `gold_visibility=repo_external`、两个数据文件的 SHA-256、`sha256sums_verified`、`pin_verified` 与被评分 predictions 字节的 `predictions_sha256`（可选 `candidate_id`），这些是留档标签，不是防污染机制。用 `--fetch-bfcl <dir>` 可按同一 pin 直接获取 simple 并生成 sidecar；multiple/live-simple/parallel 用 `--fetch-dataset bfcl-v3-multiple|bfcl-v3-live-simple|bfcl-v3-parallel --dataset-dir <dir>`，BFCL category 条目获取成功后自动重建 `SHA256SUMS`/`REVISION`，干净获取即可复现 `sha256sums_verified=true` 与 pinned revision。

**数据获取（已实现）。** `--fetch-bfcl <dir>` 按固定 HF revision `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda` 与逐文件 SHA-256（questions `fbc37b2a...`、possible_answer `2911a2bc...`）下载两个文件，先写唯一同目录 `.part` 临时文件并逐文件流式校验，不匹配删除本次临时文件并退出 1，两个文件都通过后才 rename，再回读目标复算并写 `SHA256SUMS` 与 `REVISION` sidecar；两个 sidecar 在数据 rename 前先暂存，失败不会留下新数据缺 sidecar；best-effort fsync 文件与父目录。网络只用 `curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --max-redirs 5 --max-time 300 --max-filesize 10485760 --output <part>` 子进程，不新增 Rust 依赖；HF revision 必须是 40 位十六进制。目标运行时 canonicalize 后拒绝仓内路径：仓库根来自目标祖先的 `.git`/`[workspace] Cargo.toml` 与构建 checkout（目标不存在时解析最近已存在祖先再拼回，覆盖 `..` 与符号链接），拒绝时不创建任何文件；`possible_answer` 为符号链接、或解析到 target 外时在下载前拒绝；sidecar 最终路径为目录也在下载前拒绝。已存在数据文件与 pin 不同默认拒绝覆盖并退出 1，`--force` 只决定这两个数据文件能否替换；sidecar 与本次 `.part` 属于命令自有输出，成功获取时重建 sidecar，不删除已有 `.part` 或其他文件。报告 schema 为 `res0-bfcl-fetch-2`（`source`、`target`、`revision`、`files[{name,bytes,sha256}]`、`sha256sums_written`、`revision_written`、`forced`、`license`、`attestation`、`caveats`；`forced` 表示真的需要并使用了 `--force`，文件已匹配时为 false）；缺值、与 suite/run-all/ledger/compare/history/out 混用、`--force` 单独使用退出 2；目录不可用、源文件缺失、curl 失败、哈希不匹配、非法 revision、仓内路径、`possible_answer` 符号链接或 sidecar 目标非文件退出 1。发布不是目录级原子操作，崩溃后重跑可修复。下载的是第三方数据，命令只是本地获取与哈希校验，不是 attestation。

**抽样。** 默认从 400 条 simple 用 `--sample 30 --seed 7` 按 `sha256(id + 0x00 + decimal seed)` 排序取前 N，记录 `sample.ids` 与 `coverage = selected / available`；不做按难度或参数形态的分层，不按难度挑题，也不把 30 条匹配率外推到 400 条或 BFCL 全量。predictions 可以只覆盖少数 id，不保证与选中集重合；反过来，知道数据和 seed 的 candidate 作者可以复算选中 id 并只对这些 id 写 call，因此报告把同 UID gold 可读与抽样可复算写进 caveat。

**Verifier。** Rust 父进程内存比较，按官方 BFCL AST checker 在 parsed JSON 值层面的语义实现：function name 匹配 question schema name，并接受官方 `convert_func_name` 的 dotted→underscore 形态（short possible_answer 名不再代替 schema 名；simple/live-simple 忽略 possible_answer function key，multiple 与 parallel 要求 answer name 精确相等）；parallel 要求 candidate 数等于 2-8 条 expected calls，并按 possible answers 顺序贪心占用第一个 function name 与参数都匹配的未占用 candidate（官方 `parallel_function_checker_no_order` 语义，不是最大二分匹配）；参数按 schema type 检查 string/integer/float/boolean/array/tuple/dict/any，包含 float 参数的 int→float 转换与官方 variable fallback（第一个非空 possible-answer 类型与 schema 类型不同时跳过 string/dict/list 特殊检查、只比较 allowed values）；string 用官方 `standardize_string`（去空格与 `,./-_*^`、转小写、单引号转双引号）；`dict` 参数把 possible_answer 的 per-key 数组当 allowed values，list-of-dicts 先比长度再逐元素套同样规则；普通数组要求长度与顺序一致（仅顶层字符串标准化）；null 只匹配 null；缺失 required 失败，缺失 optional 仅在 alternatives 含空串 `""` 时允许；额外参数失败；single-call 类别 candidate calls 必须恰好一个，parallel 必须与 expected calls 数相等（2-8）；所有归一化写 `deviations`。非标准 schema type（如 `object`、union type array）回退到旧的递归 matcher（含 numeric-string coercion），BFCL v3 simple 不触发。不调用官方 AST checker，因此报告只写 `derived_expected_call_match`，不写 BFCL accuracy 或 leaderboard comparable。仍与官方 checker 有差距：不解析 Python/Java/JS call 文本、不模拟 per-model `underscore_to_dot` 策略、不递归处理 dict value 内的 nested dict、不做超过官方一层 `items.type` 的 nested type check；multiple 按官方 one-expected-call 选择语义只匹配 possible_answer 精确命名的期望函数、distractor 不参与；parallel 按官方 no-order greedy 语义执行但仍是 derived 实现、不是官方 checker；predictions 使用 short possible_answer 名会被拒（官方也拒），dotted 与 underscored 两种 schema 名都接受（对保留 dot 的模型略宽）。报告逐 case 记 `expressible`，并给 `sample.inexpressible`/`sample.reachable`/`dataset.expressible_cases`；这些是 derived-matcher reachability，不是官方 dataset ceiling。

**Runner（已实现）。** `packages/orsi-eval-demo` 新增 `src/tool_suite.rs` 与 `--tool-suite`；不执行 candidate 代码，读仓外所选类别的 questions/possible_answer 与 saved predictions JSONL 后在 Rust 父进程匹配。`--bfcl-data` canonicalize 后拒绝仓内目录；questions/possible_answer/sidecar 子路径解析到仓内、或 `possible_answer` 目录是符号链接也拒绝；`SHA256SUMS` 存在时必须与所选类别两个文件一致；文件哈希与固定 revision/hash pin 比较并记 `pin_verified`；`--predictions` 字节记 `predictions_sha256`，`--candidate-id` 可选写入报告。报告 schema 为 `res0-tool-call-3`，顶层字段为 `category`（`simple`/`multiple`/`live-simple`/`parallel`）与 `matching_scope`，另含 dataset（name/revision/file hashes/`sha256sums_verified`/`pin_verified`/pinned revision 与 hashes/`expressible_cases`）、sample（requested/selected/available/seed/ids/coverage/`inexpressible`/`reachable`）、oracle（`round_trip_passed`/`round_trip_total`/`official_valid_passed`/`official_valid_total`/`semantic_mismatch_cases`）、no-call baseline、candidate、gain、claim_grade、decision、caveats、`gold_visibility=repo_external`、`candidate_authoring`（默认 `hand_written`，自报，可用 `--candidate-authoring` 覆盖）、`candidate_id`、`predictions_sha256`、`contamination_status=public_no_sealed`、`verifier=derived_expected_call_match`、`deviations` 与逐 case results（含 `expressible`）。两个 oracle 都是 derived 自检：round-trip 用 possible_answer 名字和字面值，official-valid 用 schema name 与 per-key 第一个 allowed value；两套分数同时报告，不能把 400/400 当质量证据。数据目录/文件缺失或在仓内、子路径符号链接、JSONL 坏行、重复 id、ground_truth 结构异常、SHA256SUMS 异常都是 typed error，退出 1 且不产生报告、不写 ledger；缺值、非法 sample/seed、与其他 suite 模式或 `--run-all` 专用 tool 参数混用退出 2。`--tool-suite --ledger` 写一条 `tool` 记录；`--run-all` 通过 `--bfcl-data`/`--tool-predictions`/`--tool-sample`/`--tool-seed` 可选纳入本 suite（tool suite 先测量，失败不丢弃仓内结果），summary 的 tool 行记录 selected count、C1/C0、dataset revision、questions/possible_answer 两个文件 SHA-256、`predictions_sha256`、`dataset_pin_verified`、`sha256sums_verified`、`gold_visibility`、`claim_scope=tool_call_correctness_only` 与 `evidence_level=real_public_harness_smoke`；未提供外部数据时 summary 仍保留 tool 行但 status=not_run、claim_grade=decision=NOT_RUN、case_count=0，且不写 ledger。ledger schema 为 `res0-ledger-4`，tool 记录的 `measurement_id` 由 category、dataset revision、questions/possible_answer 两个文件 SHA-256、`predictions_sha256`、tool schema/verifier/claim_scope/evidence_level、orsi 版本与排序后的 selected ids 派生，不含 grade/decision；revision 只是附加标签，文件哈希才是 dataset 身份，执行器版本变化也会改变 measurement。它只是本地测量身份，不是签名。

**Split/claim。** BFCL simple 是单轮，anchor=NOT_RUN、transfer=NOT_RUN，报告不出现 C2/C3。`gain > 0` 为 C1/ACCEPT，`gain = 0`（或更差）为 C0/REJECT；baseline 是 no-call。`NOT_RUN` 只表示未运行，不是失败也不是 `C0`；在 `--run-all` 中它不出现在 ledger。若用 multiple/live-simple/parallel 做覆盖，只称 coverage families，不称 transfer（multiple 按官方 one-expected-call 选择语义只匹配 expected function；parallel 按官方 no-order greedy 语义，但仍是 derived 实现）；绝不把 BFCL gold 送进 `--isolated-suite` 的 C3 路径。

**固定 caveat。** `real public BFCL v3 simple subset; saved or hand-written deterministic caller; C1 tool-call harness smoke; derived expected-call match, not a BFCL leaderboard score; not Agent ability; no sealed split; gold_visibility=repo_external; candidate author had same-UID access to gold and can target the deterministic sample ids; official-semantics matching covers parsed JSON values only (schema type checks, standardize_string, dict/list-of-dicts per-key values, schema-name plus dotted-to-underscore form, official multiple one-expected-call selection and parallel no-order greedy consumption), while Python call-text parsing and the official checker itself are not implemented, simple/live-simple ignore the possible_answer function key as the official checker does, and per-model underscore_to_dot policy is not implemented; numeric-string coercion applies only to non-standard schema types`。报告同时写 `sha256sums_verified`/`pin_verified`、`predictions_sha256` 与 derived oracle 两套自检分数；未匹配固定 pin 的副本标为 unpinned。BFCL 的 HF dataset card 标 Apache-2.0，但再分发与法务结论仍是 open gap，数据保持仓外；`--compare` 只比较 `measurement_id` 相同的记录，BFCL 的不同 category、dataset revision、questions/possible_answer 文件字节、predictions、执行器版本或 selected ids 标 not comparable，不能把不同 predictions 的 C1 -> C0 误报为 regression，BFCL 与 real/shared/isolated 也不可比。

**实跑验收（2026-11-10）。** 用 `/tmp/orsi-bfcl-v3-simple`（400 条，两个文件 SHA-256 与上表一致，目录内 `SHA256SUMS` 与固定 pin 均通过）与只含一个选中 case 正确 call 的 predictions 跑 `--tool-suite --sample 30 --seed 7`，得 baseline 0/30、candidate 1/30、gain 1、C1/ACCEPT，`sample.reachable=30`；空 predictions 得 candidate 0/30、gain 0、C0/REJECT；`--json` 与 `--out` 字节一致且可重新解析。报告内建的 derived oracle 在 400 条上：literal round-trip 394/400（失败的正是 simple_89/94/96/260/337 的 per-key list 字面形状与 simple_363 的 short possible_answer 名），schema-valid 400/400，semantic mismatch 6；`dataset.expressible_cases=400`、`sample.inexpressible=0`。另用 `/tmp/orsi-bfcl-official-schema-name3.jsonl`（schema name + scalar dict values）跑 `--sample 400 --seed 7` 得 candidate 400/400；同一文件在 `--sample 30 --seed 0`（含 simple_260）得 30/30，而 literal oracle 在同一样本只有 29/30。这些 400/400 只说明 matcher 对 official-shaped 派生 oracle 自洽、shape coverage 完整，不是模型能力、官方 checker 结论或 BFCL accuracy；真实 saved candidate 仍只有 sample 30 的 1/30。`tests/tool_call.rs` 的 81 项测试覆盖 official type/string/dict/list-of-dict/name 语义（含 official variable fallback 与简单/多函数 answer-name 规则）、非标准 schema 回退、大整数精确比较、抽样、仓内目录与子路径符号链接拒绝、SHA256SUMS 校验与 unpinned 标注、predictions digest/candidate id、expressible/reachable 计数、oracle 交叉计数、数据错误、report shape 与原子写，以及 `--tool-suite --ledger` 的 tool 记录。

**获取验收（2026-11-11）。** 用 `--fetch-bfcl /tmp/orsi-bfcl-fetched` 从真实 HF 下载，退出 0，两文件 280,474 / 60,809 字节，SHA-256 与 pin 一致，`shasum -a 256 -c SHA256SUMS` 两行 OK，`REVISION` 为固定 revision；随后在该目录用 `--tool-suite --sample 30 --seed 7` 跑正确 predictions 得 baseline 0/30、candidate 1/30、gain 1、C1/ACCEPT，空 predictions 得 candidate 0/30、gain 0、C0/REJECT，两次都 `sha256sums_verified=true`、`pin_verified=true`、revision 一致。新增 `tests/bfcl_fetch.rs` 21 项集成测试与 `bfcl_pins`/`repo_guard`/`bfcl_fetch` 的 7 项单元测试，覆盖本地源获取与 sidecar、`--tool-suite` 直接加载、哈希不匹配删除 `.part` 且目标无文件、仓内路径与 `..` 穿越拒绝、运行时发现的 fake checkout 拒绝、`possible_answer` 符号链接（含指向仓内 sentinel）拒绝且不写入、`possible_answer` 普通文件拒绝、sidecar 目录在数据发布前拒绝、已有 `.part` 不删除、sidecar 无 `--force` 也重建、非法 HF revision 在 curl 前拒绝、已有文件无 `--force` 拒绝/有 `--force` 覆盖且不动其他文件、源文件缺失、`res0-bfcl-fetch-2` JSON shape 与 CLI 退出码；仓库测试从 382 项增至 410 项。

**整合验收（2026-11-11）。** 用同一 `/tmp/orsi-bfcl-v3-simple` 与 `/tmp/orsi-bfcl-predictions.jsonl` 跑 `--run-all --bfcl-data ... --tool-predictions ... --tool-sample 30 --tool-seed 7 --ledger ...`，summary 为 `res0-demo-summary-2` 的 6 行（tool `status=run`、case_count=30、C1/ACCEPT、`claim_scope=tool_call_correctness_only`、`evidence_level=real_public_harness_smoke`、revision `61fc0608...`、predictions SHA-256 与报告一致），ledger 末尾追加 1 条 tool 记录（共 6 条），tool `measurement_id` 由 revision、questions/possible_answer 文件哈希、predictions digest、执行器版本与排序 selected ids 复算一致，`--history` 显示 tool 行与 measurement 截短值。连续第二次相同 run 的 5 个 demo suite 与 tool measurement 均相同，`--compare` 显示全部 unchanged；再用 `/tmp/orsi-bfcl-predictions-empty.jsonl` 跑 `--tool-suite --ledger` 得 C0/REJECT、不同 measurement，`--compare` 对 tool 标 not comparable 并列出 `predictions_sha256 differs`，没有把 C1 -> C0 误报为 regression；同一 measurement 上的 C1 -> C0 regression 由 `tests/compare.rs` 固定。`--run-all` 无 tool 参数时 summary 仍为 6 行，tool 为 `status=not_run`/`NOT_RUN`/0 且 ledger 只有 5 条。

**Parallel 接入验收（2026-11-12）。** 仓外 `/Users/80417957/Documents/datasets/orsi-eval/bfcl-v3-parallel` 原有两个数据文件与 `MANIFEST.json`，没有 sidecar；用 `--fetch-dataset bfcl-v3-parallel --dataset-dir /Users/80417957/Documents/datasets/orsi-eval` 获取后自动重建 `SHA256SUMS` 与 `REVISION`，两文件哈希与 pin 一致。随后 `--tool-suite --bfcl-category parallel --sample 30 --seed 7` 空 predictions 得 `pin_verified=true`、`sha256sums_verified=true`、sample 30/200、`expressible_cases=200`、reachable 30/30、baseline 0/30、candidate 0/30、C0/REJECT；全量 oracle 为 literal round-trip 534/538、schema-valid 538/538 expected calls，`semantic_mismatch_cases=2`（538 是 200 题 2-8 calls 的 expected call 总数）。用 possible_answer 生成的 expected-call predictions（每条 expected call 取第一个非空 alternative）抽样 30 条得 30/30、gain 30、C1/ACCEPT。simple（400）、multiple（200）、live-simple（258）空 predictions 回归仍为 `pin_verified=true`/`sha256sums_verified=true`、C0/REJECT。parallel 的 C1 只说明 derived no-order greedy matcher 能接受 official-shaped expected calls，不是官方 AST checker 结论、BFCL leaderboard 分数、Agent 能力或 RSI 证据；数据公开无 sealed split，gold 仍在仓外。

## 次选与延后

- **API-Bank**：314 对话 / 753 次调用 / 73 API，Level 1/2 确定性较好；需要 Python tool manager、DB bridge 与手写预测 JSONL，接入成本高于 BFCL。
- **AppWorld**：gate/anchor/transfer 语义最好，9 apps/457 APIs、state-based tests；但 protected bundle 再分发须加密，test 需 `APPWORLD_PARTIAL_DATA_KEY`/`APPWORLD_FULL_DATA_KEY`，minimal 不含 test ground truth。放宽外部数据与法务后再接。
- **Terminal-Bench 2**：89 条、Apache-2.0、Harbor/Docker；全部公开无 split，tests 在任务容器内，clean-container/只读挂载尚未证明。延后到 M2。
- **EvoAgentBench**：论文 528/267 四域、HF 当前 1,373 五域；两域 LLM judge、许可三处不一致。延后，先 pin 版本与许可。

## No-go（本轮）

- 把 BFCL 当 Agent 评测、RSI 证据或 BFCL 榜单分数。
- 把 BFCL v4 作为首版 pin：v4 只在 GitHub，无 HF dataset card 与明确数据许可。
- 把 expected_calls 嵌入 fixture 又不记录 `gold_visibility`：candidate 与 verifier 同 UID，可读仓内 gold。
- AppWorld 作为第一步：protected license、test 密钥、Python bridge、法务未决。
- Terminal-Bench 2 作为第一步：Docker/Harbor、无 split、verifier 隔离未证、5 trials/task 预算。
- SWE-bench Verified 当 sealed：公开、无隐藏 split、gold patch 公开。
- tau-bench/tau2：默认 COMMUNICATE 是 LLM judge；完整 episode 需 user simulator 与 API key。
- ToolBench/StableToolBench：GPT judge / RapidAPI 在线后端，非确定性。
- WorkArena/OSWorld/WebArena/AgentBench/AgentCompany/AndroidWorld/WindowsAgentArena：gated 服务、VM/emulator、30GB+ 镜像或 LLM judge，不适合最小 demo。
- RSIGym：CC BY-NC 4.0、服务依赖、final eval 复用开发任务。
- MLE-bench/PaperBench：158GB/3.3TB 或 gated + LLM judge。

## 许可与归属

BFCL 的 HF dataset card 明确 `license=apache-2.0`，但 BFCL README 的许可句只写 models and data used to train the models 为 Apache 2.0；评测数据的再分发基础仍需 owner/法务确认。本仓根目前没有 LICENSE 文件（`Cargo.toml` 只声明 Apache-2.0）。当前 `--fetch-bfcl` 只把第三方数据下载到仓外目录，`--tool-suite` 只读仓外数据，测试 fixture 也是合成内容，仓库不复制 BFCL question 文本或 possible-answer 值，因此 `THIRD_PARTY_NOTICES.md` 暂不需要 BFCL 条目；下载成功、sidecar 哈希一致或 `pin_verified=true` 都不是许可结论，也不是 attestation。若将来把 BFCL 数据或其中片段纳入仓库，必须先补根 LICENSE/NOTICE，并在 `THIRD_PARTY_NOTICES.md` 记录 HF URL、revision、逐文件 SHA-256 与完整许可文本。

如果 owner 不接受仓外数据或金标同 UID 可读，则不新增 BFCL，改为扩展现有 BigCodeBench Hard/Aider Python；那只是同一任务族的样本扩容，不能补 Agent/tool-call 轴。

## 开放问题

1. BFCL v3 与 v4 的许可与版本：v3 HF 卡 Apache-2.0，v4 仅 GitHub、无 dataset card；v3 README 的许可句是否覆盖评测数据未获书面确认。
2. Rust derived matcher 与官方 AST checker 不完全等价：已实现 parsed JSON 值层面的 schema type、standardize_string、dict/list-of-dict per-key allowed values、question schema name、multiple 的 expected-function one-call 选择（simple/live-simple 忽略 possible_answer 的 function key）与 parallel 的 2-8 calls no-order greedy 占用（`parallel_function_checker_no_order` 的 derived 实现）；仍未实现 Python/Java/JS call 文本解析、per-model underscore_to_dot 策略、nested dict 递归、超过一层 items.type 的嵌套类型检查，以及非标准 schema fallback 的逐条官方等价；其余分歧仍未逐条核。
3. BFCL_v3_simple 的 400 条中 AST 与 executable 的逐条分布未核；HF card 只给类别计数。
4. candidate 是否必须来自模型/Agent；若必须，BFCL 手写 caller 不能作为第一步。
5. 是否允许仓外 `--bfcl-data`；若必须 embedded，gold 同 UID 可读、anti-cheat 不成立。
6. AppWorld 0.2.0 实际任务数、minimal 是否含 test evaluation programs、partial/full key 申请与 protected 再分发法务结论。
7. Terminal-Bench 2.0 与 2.1 的逐 task 映射、Harbor tests 是否在 agent 结束后于独立容器执行、5 trials/task 预算。
8. EvoAgentBench 的 test 答案/成功轨迹是否排除出 evolution，HF 1,373 与论文 528/267 的 release 关系，三处许可冲突。
9. 是否存在相对当前基础模型训练截止的时间后置任务或私有 held-out；若没有，任何公开 benchmark 的 C3/C4 都只能标 direction_only。
10. 本仓根 LICENSE/NOTICE 未建立，第三方数据 outbound 许可未确认。

## 来源

- BFCL HF：https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard
- BFCL HF API/tree：https://huggingface.co/api/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard
- BFCL v3 simple：https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard/resolve/61fc0608cfd831fcfbbaa676ebdfef0ed963eeda/BFCL_v3_simple.json
- BFCL v3 possible_answer：https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard/resolve/61fc0608cfd831fcfbbaa676ebdfef0ed963eeda/possible_answer/BFCL_v3_simple.json
- BFCL README：https://raw.githubusercontent.com/ShishirPatil/gorilla/main/berkeley-function-call-leaderboard/README.md
- BFCL v4 data：https://raw.githubusercontent.com/ShishirPatil/gorilla/main/berkeley-function-call-leaderboard/bfcl_eval/data/BFCL_v4_simple_python.json
- API-Bank：https://raw.githubusercontent.com/AlibabaResearch/DAMO-ConvAI/main/api-bank/README.md
- API-Bank evaluator：https://raw.githubusercontent.com/AlibabaResearch/DAMO-ConvAI/main/api-bank/evaluator_by_json.py
- AppWorld：https://github.com/StonyBrookNLP/appworld
- AppWorld paper：https://arxiv.org/abs/2407.18901
- Terminal-Bench 2：https://github.com/laude-institute/terminal-bench-2
- Terminal-Bench 2.1：https://raw.githubusercontent.com/harbor-framework/terminal-bench-2-1/main/README.md
- OSWorld：https://github.com/xlang-ai/OSWorld
- WebArena：https://github.com/web-arena-x/webarena
- AgentBench：https://github.com/THUDM/AgentBench
- WorkArena：https://github.com/ServiceNow/WorkArena
- AgentCompany：https://github.com/TheAgentCompany/TheAgentCompany
- AndroidWorld：https://github.com/google-research/android_world
- tau2-bench：https://github.com/sierra-research/tau2-bench
- tau2 evaluation：https://raw.githubusercontent.com/sierra-research/tau2-bench/main/docs/evaluation.md
- ToolBench：https://github.com/OpenBMB/ToolBench
- StableToolBench：https://github.com/THUNLP-MT/StableToolBench
- SWE-bench Verified：https://huggingface.co/datasets/princeton-nlp/SWE-bench_Verified
- EvoAgentBench：https://github.com/EverMind-AI/EvoAgentBench
- EvoAgentBench HF：https://huggingface.co/datasets/EverMind-AI/EvoAgentBench
- RSIHub：https://github.com/simple-agent-lab/RSIHub
- RSIGym：https://github.com/evolvent-ai/RSIGym
- MLE-bench：https://github.com/openai/mle-bench
- PaperBench：https://huggingface.co/datasets/openai/PaperBench

## 相关

- [RES-0 RSI 评测标准 v0](../plans/2026-11-08-rsi-eval-standard-v0.md)
- [编码 Agent 评测与基准设计](2026-11-03-evaluation-benchmark-design.md)
- [RSI 评测数据集现状](2026-11-08-rsi-eval-datasets.md)
- [验证器与 Judge 有效性](2026-11-06-verifier-judge-validity.md)