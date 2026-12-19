# Agent Note: RES-1 跨入口重复键 parity：共享扫描器提取与全 path/CLI 入口 parse 前拒绝

Status: implemented — `DuplicateKeyScanner` 提取为共享模块 `src/json_dup_keys.rs`，`--res1-plan`/`--res1-anchor-manifest`/`--res1-anchor-sim`/`--audit-report`/`--stats`/ledger JSONL 逐行（`--history`/`--compare`）/catalog 覆盖文件/`--predictions`/`--bfcl-data` 全部加 parse 前重复键拒绝；`--verify-datasets` MANIFEST 与 `orsi-adapter-fixture` 保持文档化例外；不改 schema、caveat、报告 shape、grade 政策与 owner 未签面

## 背景

[机械加固后实施审计](../../../research/2026-11-16-res1-mechanical-hardening-verification.md) §13.1/§13.2 登记：任意对象深度、以 typed duplicate-key error 拒绝的只有 `--res1-check`/`check_path`，其余 value-based 入口全部 last-wins，且已实测可翻转判定与退出码（`--res1-plan` 的 `anchor_n` 29→5 把 `max_claim_grade` C2→C1；`--audit-report` 的 `claim_grade` C3→C1 双向翻转 verdict；`--predictions` 嵌套 `arguments` base 6→7 把 grade C1→C0）。本批把该保证扩展到全部 path/CLI JSON 读取入口。实现见 [json_dup_keys.rs](../../../../packages/orsi-eval-demo/src/json_dup_keys.rs) 与各入口模块，验证与计数见审计 §16。

## Decision

- 扫描器逐字提取为 `src/json_dup_keys.rs`（`lib.rs` 字母序声明），类型/字段改 `pub`；新增 `duplicate_key_message(key)` 返回与原 `check_path` 内联 `format!` 逐字节相同的尾巴，`escape_pointer_token` 一并迁出（`reject_unknown_keys` 改引用）。`check_path` 结构不变（scan 缓存于 parse 前、serde 优先、解析成功后才报重复），只把内联 `format!` 换成 helper 调用。`PointerError`/`pointer_tokens`/`resolve_pointer`/`unescape_pointer_token` 留在 `res1_check`（defeater target_ref 解析，非 scanner）。两个 scanner 单元测试随模块迁移，另加 message 尾巴 pin。`--res1-check` 输出/digest/stderr/exit 逐字节不变。
- 各入口 hook 复刻 4 行 check_path 模式（scan → parse → 报缓存重复），不抽通用闭包 helper：让优先级规则在每个站点可见地相同，也避免对 8 种 error 类型做抽象。错误形态对齐各入口既有 typed error/退出码约定（exit 1、stdout 空、stderr 带 pointer；ledger 带 1-based 行号）。
- 新增三个变体：`AuditError::InvalidReport{path,message}`（镜像 `StatsError::InvalidReport`）、`LedgerError::DuplicateKeyLine{line,pointer,key}`、`CatalogError::DuplicateKey{pointer,key}`。`--stats` 复用既有 `InvalidReport`，tool_suite 复用既有 `BadJsonLine`。
- ledger 顺序决策：重复键检查在该行解析成功后、`schema_version` 检查之前（镜像 check_path 的 duplicates-before-semantics），旧版本行带重复键报 `DuplicateKeyLine` 而非 `UnsupportedSchema`；`TrailingIncompleteLine` 与 serde 语法错误仍优先。一个 hook 覆盖 `--history` 与 `--compare`，空文件仍是合法空 ledger。顺序由测试钉住。
- catalog/tool_suite 保持 serde 对重复**已知**字段的 `duplicate field` message（无 pointer）不变，扫描器只补拒 serde 会跳过的重复**未知**键（带 pointer）：拒绝面 parity，非 message parity，文档明示。tool_suite 重复键错误共享 `invalid JSONL` 前缀，测试断言 pointer 子串。
- 文档化例外不动：`--verify-datasets` MANIFEST 重复键（含未知键）降级 `manifest_warning`/exit 0，byte-derived status 不变，`previous_fetched_at` 回退 `None`；`orsi-adapter-fixture` JSON-RPC 协议不变。value-based `*_value` 入口不提供保证，模块文档声明 path/CLI-only。
- schema 文件不改、caveats 保持 10 条、CLI 13 键 shape 不变、owner 未签语义（cap 维度、grade、日期序、grant、N2/C3/sealed/budget/contamination）不动。合法输入 digest/输出逐字节不变（四个硬 pin 保持，见审计 §16）。

## 备选

- 抽一个通用「scan + parse + 报重复」闭包 helper 跨入口复用：需要对 8 种不同 error 类型与 message 形态做抽象，优先级规则反而被藏进 helper。否决；逐站点 4 行内联让规则可见地一致。
- ledger 把重复键检查放在 `schema_version` 检查之后：旧版本行带重复键会报 `UnsupportedSchema` 而非重复键，与 check_path 的 duplicates-before-semantics 不一致。否决；顺序前置并 pin。
- 给 catalog/tool_suite 的重复已知键也改成 pointer message：会改变既有 serde `duplicate field` 文本（既有测试与文档钉住），且 serde 本就拒绝。否决；只补拒未知键，保持已知键 message 不变。
- 把 MANIFEST 重复键改为 typed 拒绝（exit 1）：违反 `--verify-datasets` 的文档化降级口径（manifest 非权威、parse 错误降级 warning/exit 0）。否决；未知键重复降级为同前缀 warning。
- 同批给 `orsi-adapter-fixture` 加扫描器：它是 red-team 目标而非 claim 读取者，JSON-RPC parse error 回 `-32700` 继续循环是协议行为。否决。

## 后果

- 接受面变化（按批次记录，全部 probe/audit 核实）：各入口重复键注入从 exit 0 last-wins 变为 exit 1 typed error、stdout 空、stderr 带 pointer（ledger 带行号）；旧 ledger 含重复键行变为不可读而非被静默误读。MANIFEST 未知键重复 exit 不变（仍 0）、+1 `manifest_warning`（此前静默）。无重复键输入零变化。
- 测试增量：lib 57→58、res1_plan 68→70、res1_anchor_manifest 44→46、res1_anchor_sim 76→78、claim_audit 69→71、stats 44→46、ledger 27→32、dataset_catalog 64→69、tool_call 95→97；res1_check 191 不变。package 913→936、workspace 1,074→1,097。计数与基线单点证据在审计 §16。
- 技术风险（已登记）：`MAX_SCAN_DEPTH=127` 与 serde 默认 remaining-depth 128 耦合，serde 升级改默认会经 `Unscannable` 静默少报（提取后常量集中单一模块）；含反引号/换行/NUL 的 key 使 message 边界歧义（pointer 仍正确），本批不新增 escaping 政策。
- 仍开放、不在本批：§10.2 四个代码 gap 的 cap 维度归 owner；日期序扩展、one-shot grant 语义、`supersedes` 自引用/digest 投影、根未知键闭合（R1-13/R1-17）、N2/C3/sealed/budget/J-09 与 `horizon.g_min`（R1-10）均未动。`valid=true`/C2 仍是机械结论，不是证据认证或 owner 签署。

## 相关

- [RES-1 机械加固后实施审计（§16 本批验证）](../../../research/2026-11-16-res1-mechanical-hardening-verification.md)
- [RES-1 根字段形状门补全 note](2026-12-19-res1-root-gate-completion.md)
- [RES-1 机械加固 note](2026-11-16-res1-mechanical-hardening.md)
- [RES-1 claim envelope 检查器](2026-11-14-res1-check-validator.md)
- [评测器 README](../../../../packages/orsi-eval-demo/README.md)
- [json_dup_keys 实现](../../../../packages/orsi-eval-demo/src/json_dup_keys.rs)
