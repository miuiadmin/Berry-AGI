# Agent Note: BFCL tool suite 并入 run-all、ledger 与 compare

Status: implemented — `--run-all` 可用 `--bfcl-data`/`--tool-predictions`/`--tool-sample`/`--tool-seed` 纳入外部 BFCL tool suite，未提供时保留 `not_run` 行且不写 ledger；summary 为 `res0-demo-summary-2`，ledger 为 `res0-ledger-4` 并新增 `claim_scope`、`evidence_level`、`measurement_id`；`--compare` 只比较 `measurement_id` 相同的记录，tool 的不同 dataset 文件字节、dataset revision、predictions、执行器版本或 selected ids 标 not comparable

后续：2026-11-12 的 [BFCL tool suite 扩到 multiple、live-simple 与 parallel 类别](2026-11-12-bfcl-category-expansion.md) 在 tool measurement_id 的 `"tool"` 后加入 category 段，并在 ledger tool 记录新增可选 `category`；本笔记中的旧 measurement 公式以新笔记为准。

## Problem

`--run-all` 原先只聚合仓库内 suite，外部 BFCL tool suite 只能单独用 `--tool-suite` 跑，无法和 toy/real/shared/isolated/selection 放在同一份 summary 与 ledger 里；`--tool-suite --ledger` 被当作冲突拒绝。把 tool suite 直接塞进 `--run-all` 也不行：它依赖仓外数据与 predictions，缺失时既不能静默跳过，也不能把「没跑」写成 `C0`，否则会把未测量误读成候选失败。ledger 与 compare 还缺一个稳定的测量身份：旧可比性 key 只看 suite、case_count、候选集、fixture digest 与 orsi 版本，无法表达 tool 的 dataset revision、predictions 字节或 selected ids；不同 predictions 的 C1 -> C0 会被误报成 regression。

## Decision

- `--run-all` 新增四个可选参数：`--bfcl-data <dir>`、`--tool-predictions <path>`、`--tool-sample N`（默认 30）、`--tool-seed S`（默认 7）。给出任一 tool 参数时必须同时提供 `--bfcl-data` 与 `--tool-predictions`，缺一个、`--tool-sample 0` 或非整数值退出 2；数据加载或测量失败退出 1，且不写 summary/ledger。`--run-all` 仍拒绝 `--candidate`/`--selection-candidate`，也拒绝 `--tool-suite` 专用的 `--predictions`/`--sample`/`--seed`/`--candidate-authoring`/`--candidate-id`。
- 没有 tool 参数时 summary 仍为 6 行，`tool` 行为 `status=not_run`、`claim_grade=NOT_RUN`、`decision=NOT_RUN`、`case_count=0`，并写 caveat 说明 NOT_RUN 不是 C0、不是失败，也不是 Agent/RSI 证据；该行不写 ledger。这样 summary 与实际运行数可能差 1，但 ledger 只记录实际运行，`--history` 不会出现一条没有对应测量的 tool 记录。
- 有 tool 数据时先测量 tool suite，再跑仓内 suite；tool 测量失败不会丢弃已完成的 toy/real/shared/isolated/selection 结果。tool 行仍固定排在 summary 最后，记录 selected count、C1/C0、dataset revision、questions/possible_answer 两个数据文件的 SHA-256、`predictions_sha256`、`dataset_pin_verified`、`sha256sums_verified`（有 sidecar 时）、`gold_visibility`、`claim_scope=tool_call_correctness_only`、`evidence_level=real_public_harness_smoke`、contamination status 与排序后的 selected ids。tool C1/C0 只表示单轮 tool-call correctness（derived expected-call match），不是 BFCL accuracy、Agent 能力或 RSI 证据。
- summary schema 保持 `res0-demo-summary-2`；`SuiteSummary` 新增可选 `status`、`claim_scope`、`evidence_level`、`dataset_revision`、`questions_sha256`、`possible_answer_sha256`、`predictions_sha256`、`dataset_pin_verified`、`dataset_sha256sums_verified`、`gold_visibility`、`contamination_status`、`selected_ids`。`NOT_RUN` 只出现在 `status=not_run` 行，不写成 `C0`；`evidence_level` 只是粗粒度强度层级，real 与 tool 共用 `real_public_harness_smoke`，聚合键是 `claim_scope` 或 suite 名。
- ledger schema 升为 `res0-ledger-4`；`LedgerRecord` 新增必填 `claim_scope`、`evidence_level`、`measurement_id`，tool 记录另带可选 `dataset_revision`、`questions_sha256`、`possible_answer_sha256`、`predictions_sha256`、`dataset_pin_verified`、`dataset_sha256sums_verified`、`selected_ids`。demo suite 的 `measurement_id = sha256(suite + case_count + 排序去重后的 candidate ids + provenance.fixture_digest + provenance.orsi_version)`；tool 的 `measurement_id = sha256("tool" + dataset revision + questions 文件 SHA-256 + possible_answer 文件 SHA-256 + predictions_sha256 + tool schema 版本 + VERIFIER + CLAIM_SCOPE + EVIDENCE_LEVEL + provenance.orsi_version + 排序去重后的 selected ids)`。编码为逐段 `u64` 小端字节长度 + UTF-8 字节，避免分隔符歧义；grade/decision 刻意不在其中，因此同一测量上的结果变化仍可比较。dataset revision 只是附加标签，两个数据文件哈希才是 dataset 身份；执行器版本进入 tool measurement，避免 matcher 语义变化被当成候选 regression；matcher/verifier 语义变更必须 bump `res0-tool-call` schema 版本，否则同数据可能共享 measurement_id。它是本地测量身份，不是签名或外部 attestation。
- `--tool-suite --ledger` 改为合法，写一条 `tool` 记录；`--run-all --ledger` 无 tool 写 5 条（toy/real/shared/isolated/selection），有 tool 写 6 条（末尾 tool）。`--history` 增加 `measurement` 截短列，tool 记录可直接看到。
- `--compare` 的可比性主键改为 `measurement_id`：默认配对找最近一条同 `measurement_id` 且执行环境可比的记录，找不到时把最后两条标 not comparable；显式 `--from`/`--to` 也按同一规则。`real`/`shared`/`isolated`/`selection` 这些执行 Python 的 demo suite 另要求相同 target 且两侧已知 `python_version` 相同（缺失探测只 warning）；`toy` 为纯 Rust，target/python 差异仅 warning。tool 记录的不同 dataset revision、questions/possible_answer 文件字节、`predictions_sha256`、执行器版本或 selected ids 会列出对应原因并标 not comparable，不误报 regression；只有 `measurement_id` 相同时，tool C1 -> C0 才计入 regression。`NOT_RUN` 不写 ledger，手工写入时按未知 grade 或未知 decision 拒绝（`UnknownGrade`/`UnknownDecision`，退出 1），不排成 C0。
- 同批更新 `packages/orsi-eval-demo/README.md`、RES-0 标准的 demo 映射、Agent 评测数据集调研与测试；新增 `tests/run_all_tool.rs`，并扩展 ledger/compare/tool_call 覆盖。

## Alternatives considered

- 无条件把 tool suite 放进 `--run-all`：否决。它依赖仓外数据与 predictions，缺失时只能失败或伪造一个结果，两者都会让 `--run-all` 不再是可离线复跑的 demo 汇总。
- 无 tool 数据时把 tool 行写成 `C0`/`REJECT`：否决。`C0` 是「测了但没有增益」，`NOT_RUN` 是「没有测量」；混用会把未运行误读为候选失败。
- 把 grade/decision 也放进 `measurement_id`：否决。这样同一输入上的结果变化会得到不同 id，`--compare` 永远无法把 C1 -> C0 识别为 regression。
- 继续用 suite + case_count + 候选集作为 tool 的可比性 key：否决。tool 记录没有候选行，无法表达 dataset 文件字节、dataset revision、predictions 字节、执行器版本与 selected ids；不同 predictions 会被当成同一测量。
- 只用 dataset revision sidecar 作为 dataset 身份：否决。`REVISION` 可选且文本可任意；两份 questions/possible_answer 不同的数据副本只要 ids、predictions 与 revision 文本相同就会共享 measurement，可能把 gold/schema 变化误报为 regression。改为把两个数据文件 SHA-256 纳入 measurement，revision 仅作附加标签。
- 为 not_run 也写一条 ledger 记录以保持 summary/ledger 数量一致：否决。ledger 的语义是实际运行归档，写入未运行记录会让 `--history` 与 `--compare` 出现没有测量的行；数量差 1 由文档说明。

## Consequences

- `--run-all` 的 summary 固定 6 行，ledger 在无 tool 时 5 条、有 tool 时 6 条；`--history` 只显示实际运行。
- 旧 `res0-ledger-1`、`res0-ledger-2` 与 `res0-ledger-3` 记录按 `UnsupportedSchema` 拒绝，不静默补 `claim_scope`/`evidence_level`/`measurement_id`；v3 的 tool measurement 不含数据集文件哈希，不能与 v4 公式混用。
- `--compare` 对 tool 的不同 dataset 文件字节、dataset revision、predictions、执行器版本或 selected ids 只报告 not comparable；执行 Python 的 demo suite 的 target 或两侧已知 python_version 差异也只报告 not comparable；同一测量上的 C1 -> C0 才计入 regression。`measurement_id` 相同不代表外部 attestation，也不防篡改。
- 测试从 358 项增至 382 项；`cargo test --workspace --offline`、`cargo clippy --workspace --all-targets --offline -- -D warnings`、`cargo fmt --all` 与 `node .agents/tools/check-docs.mjs --strict` 通过。
- 仍不是 BFCL accuracy 或 Agent/RSI 证据：gold 在仓外、candidate 是 saved/hand-written caller、数据公开无 sealed split，tool 只是 C1 tool-call harness smoke。

## Related

- [orsi-eval-demo README](../../../../packages/orsi-eval-demo/README.md)
- [RES-0 评测标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md)
- [Agent 评测数据集调研](../../../research/2026-11-10-agent-eval-datasets.md)
- [BFCL matcher 语义修正](2026-11-10-bfcl-matcher-official-semantics.md)
- [BFCL 数据获取命令 `--fetch-bfcl`](2026-11-11-bfcl-pinned-fetch.md)
- [RES-0 评测标准与玩具评测器](2026-11-08-rsi-eval-demo.md)
