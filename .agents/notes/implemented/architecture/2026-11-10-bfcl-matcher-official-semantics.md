# Agent Note: BFCL tool-call matcher 按官方 checker 语义修正

Status: implemented — 把 `--tool-suite` 的递归字面 matcher 改为官方 BFCL AST checker 的 parsed-JSON 语义（schema type、standardize_string、dict/list-of-dict per-key allowed values、schema-name 与 dotted→underscore），大整数不再经 f64 比较，报告改 `res0-tool-call-2` 并新增 expressible/reachable 与两套 derived oracle

## Problem

验收在真实 BFCL v3 simple 400 条上发现，旧 matcher 把 `possible_answer` 的 dict per-key 候选值列表当字面量，schema-valid 的 `{"department": "Science"}` 被判失败，而 oracle 的畸形字面 dict 反而通过；function name 用 possible_answer 名精确匹配，缺官方 dotted→underscore 转换，simple_363 因此同时出现 false negative 与 false positive；matcher 完全类型盲，numeric string、int/float 与 `""` sentinel 比官方 Python checker 更宽，可虚增 gain/C1；字符串未做官方 `standardize_string`；`unmatchable`/`achievable` 是 derived matcher 的自证计数，400 条 0 unmatchable 是构造必然；literal oracle 400/400 只证明 round-trip 自洽，官方语义下其中 6 条并不合法；文档的偏差清单不完整，测试又把字面对象与 numeric-string 宽松锁定为期望行为。

## Decision

- 参数匹配保留 schema 类型并实现官方 `type_checker`：string/integer/float/boolean/array/tuple/dict/any，float 参数接受 int（官方 int→float 转换），candidate 类型等于第一个非空 possible-answer 类型时按 variable 处理；array/tuple 做官方的一层 `items.type` 检查。
- string、list 顶层字符串与 dict value 实现官方 `standardize_string`（删除空格与 `,./-_*^`、转小写、单引号转双引号）；`dict` 用 `dict_checker` 的 per-key allowed values 语义，list-of-dicts 用 `list_dict_checker` 的长度加逐元素规则；普通数组仍要求长度与顺序一致，仅顶层字符串标准化；alternatives 中的空串 `""` 按官方 `list_checker`/`list_dict_checker` 的 `range(len(""))` 迭代语义视为空数组 `[]`（含一层的 nested type 检查），optional array 可用 `[]` 表示无值。
- function name 改为匹配 question schema name，同时接受官方 `convert_func_name` 的 dotted→underscore 形态；possible_answer 的 short 名只在它本来就是 schema name 时通过，simple_363 的 `find_closest` 被拒。
- numeric-string 归一化不再用于标准 BFCL schema type；它只保留在非标准/unknown schema type（如 `object`、union type array）的旧递归 fallback 里，并在 deviations 中标注。没有采用「保留宽松匹配但记 deviation、不计入 C1」的备选，因为它仍会让 pass 与官方语义脱节。
- `numbers_equal` 改为精确比较：int 与 float 只有在 float 有限、整数值、可精确表示且数值相等时才相等，distinct 的 2^53 以上整数不再经 f64 合并。
- 报告把 `matchable`/`unmatchable`/`achievable` 改为 `expressible`/`inexpressible`/`reachable`，并新增 `oracle` 块：literal round-trip 与 schema-valid 两套 derived 自检分数及 `semantic_mismatch_cases`；人类输出改称 derived-matcher reachable，不再写 selected ceiling。
- schema version 升为 `res0-tool-call-2`；research、README、plan、旧 demo note 与本 note 同批更新，偏差清单分别标注 false-accept 与 false-reject 方向。
- 测试从 61 项 tool_call 覆盖起步，新增 dict/list-of-dict 真实形状、schema-valid 预测、字符串标准化、numeric string/int-as-float/non-string `""` 负向、dotted/underscore/short name、大整数与 oracle 交叉计数；旧的 numeric-string 正向断言改为仅覆盖 unknown-schema fallback。

## Consequences

- `/tmp/orsi-bfcl-v3-simple` 400 条：literal round-trip oracle 394/400（simple_89/94/96/260/337 的 per-key list 字面形状与 simple_363 的 short 名失败），schema-valid derived oracle 400/400，semantic mismatch 6；`dataset.expressible_cases=400`。schema name + scalar dict values 的 400 条 predictions 得 400/400；sample 30/seed 0（含 simple_260）得 30/30，而 literal oracle 同样本 29/30。
- 对验收变体逐条对照官方 Python 模拟：numeric-string 392/400、int-as-float 398/400、empty-sentinel 397/400、string-case 399/400、string-punct 398/400，失败 ID 与官方模拟完全一致；underscore-name 变体本仓 399/400，而按不转换的模型模拟是 233/400，差异是本仓按 finding 显式同时接受 dotted 与 underscored schema 名（已写入 false-accept caveat）。
- sample 30/seed 7 的真实 saved candidate 仍是 1/30、gain 1、C1/ACCEPT；空 predictions 仍 0/30、C0/REJECT。修正没有改变这两个验收结论，但去掉了 dict/type/string 方向的 false accept 与 false reject 通道。
- 仍不是官方 BFCL AST checker：不解析 Python/Java/JS call 文本，不模拟 per-model `underscore_to_dot` 策略，不递归处理 dict value 内的 nested dict，也不做数组以外的一层以上 nested type check；报告只写 `derived_expected_call_match`。本笔记写作时 matcher 只覆盖 simple 单 call；multiple 与 parallel 的后续接入见 [BFCL tool suite 扩到 multiple、live-simple 与 parallel 类别](2026-11-12-bfcl-category-expansion.md)。
- `expressible`/`reachable` 与两套 oracle 都是本仓派生量，不是官方 dataset ceiling、官方 checker 输出、模型能力或 BFCL accuracy；400/400 只说明 matcher 对 schema-valid 派生 oracle 自洽。
- `cargo test --workspace --offline` 358 项通过；`cargo clippy --workspace --all-targets --offline -- -D warnings`、`cargo fmt --all`、`node .agents/tools/check-docs.mjs --strict` 通过。

## Related

- [BFCL tool-call matcher 实现](../../../../packages/orsi-eval-demo/src/tool_suite.rs)
- [tool_call 测试](../../../../packages/orsi-eval-demo/tests/tool_call.rs)
- [orsi-eval-demo README](../../../../packages/orsi-eval-demo/README.md)
- [Agent 评测数据集调研](../../../research/2026-11-10-agent-eval-datasets.md)
- [RES-0 评测标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md)