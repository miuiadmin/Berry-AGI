# Agent Note: 评测集批量获取与本地校验命令

Status: implemented — 新增 `--fetch-all-datasets --dataset-dir <dir>` 与 `--verify-datasets --dataset-dir <dir>`，分别批量获取全部 `acquisition=direct` 条目、只读校验本地字节与 catalog pin；报告为 `res0-dataset-fetch-all-1` 与 `res0-dataset-verify-1`，并新增 `--fail-fast`

## Problem

`--fetch-dataset` 一次只处理一个 direct 条目；23 条 direct 的日常复现、重复校验与失败盘点都要靠脚本循环，退出码、报告与 caveat 也各自拼装。随着 2026-11-11 把 23 条 direct 全部落到仓外，缺的是两个聚合入口：一个按 catalog 顺序批量获取并汇总每条的状态，另一个在不写文件、不联网的前提下逐文件复核本地字节与 SHA-256，回答「这份仓外副本是否仍与 catalog pin 一致」。

批量获取不能假设目录级原子，也不能假设条目内整条原子：每条先写 `.part`、校验，再逐个 rename，manifest 最后单独写；rename 中途或 manifest 写失败会留下部分数据，报告必须反映磁盘实际状态而不是固定写 0。跨条目没有事务。首次失败就停止会隐藏其余条目的问题，但自动化场景也需要快速失败。校验则必须区分「文件缺失」「字节或哈希不符」「条目本身无 pin」三种状态，并且不能被命令自有的 `MANIFEST.json` 反客为主：manifest 是上一次获取的记录，不是上游 attestation；它还可能损坏、超大或位于符号链接后。

## Decision

- 新增 `dataset_catalog::fetch_all_datasets(&Catalog, &Path, FetchSource, force, fail_fast) -> Result<DatasetFetchAllReport, FetchError>`。先做目录级 preflight（仓内目标、悬空符号链接祖先、已有非目录），再按 catalog 顺序对每个 direct 条目调用既有 `fetch_dataset`。默认收集失败并继续，`fail_fast` 在首个失败处停止；条目级失败只进入报告，不变成函数错误。
- `res0-dataset-fetch-all-1` 报告字段：`dataset_dir`、`catalog`（schema_version/generated_at/sha256/source/path）、`requested`（direct 条目总数）、`attempted`（本次实际尝试数；`--fail-fast` 时小于 `requested`，行数等于 `attempted`）、`fetched`（完成条目数 = kept + downloaded）、`kept_entries`、`downloaded_entries`、`failed`、`stopped`、`total_bytes`（已尝试条目最终路径上匹配 pin 的字节和，包含 kept）、`downloaded_bytes`（本次实际传输字节）、`entries[{id,status:"fetched"|"kept"|"failed",files,bytes,downloaded_bytes,error?}]`、`caveats`。已存在同哈希文件记 `kept`，有实际下载的条目记 `fetched`；失败条目的 `files`/`bytes` 扫描磁盘、报告仍位于最终路径且匹配 pin 的子集（可能来自部分发布或既有 kept 文件），不再固定写 0，`downloaded_bytes` 只为完成条目统计。全 kept 时成功条目保留原 `fetched_at`，只更新 `last_verified_at`。caveats 固定写明第三方数据、非 provenance attestation、catalog 身份、attempted 子集、数据在仓外、gated/docker/git/blocked 未请求、`fetched`/`total_bytes` 不是传输量、每条仍写自己的 manifest、顶层 `MANIFEST.json` 为 legacy 不维护、失败条目磁盘残留语义、批量不是目录级原子且重跑可修复；有 unpinned 文件或 `--fail-fast` 提前停止时追加对应 caveat。
- 新增 `dataset_catalog::verify_datasets(&Catalog, &Path) -> Result<DatasetVerifyReport, VerifyError>`。目录级错误（仓内、目录不存在、非目录、不可读）返回 typed error；逐文件状态进入报告。每个 catalog 文件必须按精确大小写逐段匹配：每级目录用 `read_dir` 找同名项，大小写不敏感文件系统上的大小写变体记为 `missing`；条目目录或中间组件是符号链接即拒绝跟随（`mismatch`），末段必须是 regular file。用既有 `hash_file` 的 64 KiB 缓冲流式复算 SHA-256 与字节数，不整文件读入内存。状态优先级为 `missing > mismatch > unpinned > ok`；无 catalog SHA-256 的文件只校验字节数，条目记 `unpinned`。catalog 加载时把 SHA-256 规范化为小写，manifest 比较使用 `eq_ignore_ascii_case`。
- `res0-dataset-verify-1` 报告字段：`dataset_dir`、`catalog`（同 fetch-all）、`verified`（status=ok 的条目数）、`missing`、`mismatch`、`unpinned`、`manifest_warnings`（含 manifest 警告的条目数）、`total_bytes`（存在且可读文件的实测字节和）、`entries[{id,status,files,bytes,problems[]}]`、`caveats`。extra 文件、`.part` 与缺失的 per-dataset manifest 不判失败；per-dataset manifest 只在是 regular file 且不超过 `MAX_MANIFEST_BYTES`（1 MiB）时读取，否则只产生 warning；损坏、超大、schema/id/revision/source/license/catalog_schema_version/逐文件 url/字节/hash 与 catalog 或实测不一致都只产生 `manifest_warning:` problem，不改变字节状态，也不影响退出码。目录根存在 legacy 顶层 `MANIFEST.json` 时只追加 caveat，不校验也不刷新。
- CLI 新增 `--fetch-all-datasets`、`--verify-datasets`、`--fail-fast` 并加入 `KNOWN_FLAGS`。两个命令互斥，都必须有 `--dataset-dir`；与 `--list-datasets`、`--fetch-dataset`、`--fetch-bfcl`、suite/`--run-all`、`--ledger`、`--compare`、`--history`、`--out`、`--candidate*` 等混用退出 2。`--fail-fast` 只允许与批量获取同用；`--force` 只允许与 `--fetch-bfcl`、`--fetch-dataset` 或 `--fetch-all-datasets` 同用；`--verify-datasets --force` 退出 2。未知 flag、`--flag=value`、缺 `--dataset-dir` 仍退出 2。
- 退出码：批量获取任一条失败退出 1，全部成功退出 0，目录/仓内等前置错误退出 1；校验全部 `ok` 退出 0，任一 `missing`/`mismatch`/`unpinned` 退出 1，目录不存在/不可读/仓内退出 1。manifest 警告单独存在时仍退出 0，因为字节状态是 ok。
- 测试用 `ORSI_EVAL_DATASET_CATALOG_PATH` 让 CLI 读取合成 catalog（未设置时用 `include_str!` 的内嵌目录）；`Local` 源仍只在库测试使用。用法错误与内嵌目录测试使用的 `run()` 会 `env_remove` 该变量，避免开发者或 CI 已导出覆盖时测试失去 hermetic 性。这样 verify 的 CLI 0/1/2、catalog 身份与 JSON shape 可以在不联网、无真实数据的条件下端到端覆盖。批量获取的入口失败用空 `PATH` 让 `curl` spawn 失败，验证「任一条失败退出 1」而不发网络请求；manifest 写失败用只读条目目录注入，断言失败报告与磁盘一致。
- 文档同步 `packages/orsi-eval-demo/README.md`、根 `README.md`、[行业评测集目录与调研](../../../research/2026-11-11-industry-eval-datasets.md)；写明命令、退出码、报告 schema、非 attestation、批量非目录级原子与 parquet 不可消费。

## Alternatives considered

- 批量获取在首个失败即停止：否决为默认。用户需要一次看到全部失败；`--fail-fast` 保留给自动化。失败条目单独记录 error，继续执行不会掩盖它。
- 把目录级 preflight 错误也塞进报告并让每条重复同一错误：否决。仓内目标、非目录是命令级前置条件，typed error 更直接，避免 23 条重复噪声。
- 让 `--verify-datasets` 在 manifest 警告时退出 1：否决。manifest 是命令自有输出、不是权威；一个陈旧的 manifest 不应让字节完全匹配的副本判失败。警告进入 problems 与 `manifest_warnings`，退出码只看 `missing`/`mismatch`/`unpinned`。
- 把 manifest 当作哈希来源、失败时回退到 catalog：否决。manifest 可能来自旧获取或被打断的运行；catalog pin 才是校验基准，manifest 只做交叉检查。
- 校验时把整文件读入内存：否决。69 个文件当前合计 38 MB，但目录允许单文件到 200 MB；流式哈希与既有获取路径保持一致。
- 给两个命令增加独立的值参数（`--fetch-all-datasets <dir>`）：否决。与既有 `--fetch-dataset` 的 `--dataset-dir` 约定保持一致，也让仓外校验路径只有一个来源；缺 `--dataset-dir` 明确退出 2。
- 为 CLI 测试引入 `--catalog <path>` flag：否决。会扩大 CLI 表面与冲突矩阵；测试/目录开发只需要一个环境变量覆盖，正常命令仍只用内嵌目录。
- 删除或清理 extra 文件、`.part` 或 stale manifest：否决。校验是只读命令；批量获取仍沿用「不删除无关文件」的既有语义。
- 失败条目的 `files`/`bytes` 固定写 0：否决。数据文件逐个 rename、manifest 最后写，manifest 写失败或发布中途失败时磁盘上已有数据；固定 0 会与随后 `--verify-datasets` 的 `ok` 矛盾。改为扫描最终路径上匹配 pin 的文件，报告磁盘实际残留；`downloaded_bytes` 仍只为完成条目统计。
- verify 依赖操作系统解析路径或跟随符号链接：否决。macOS 默认大小写不敏感，`<dataset-dir>/<id>` 或中间目录是符号链接时会读到目录外；改为逐段 `read_dir` 精确名匹配并拒绝任何符号链接组件。
- 不记录 catalog 身份：否决。`ORSI_EVAL_DATASET_CATALOG_PATH` 会替换所有 dataset 命令的 catalog，报告必须记录 schema/generated_at/sha256 与 embedded/override 来源，否则无法追溯校验的是哪组 pin。
- 把顶层 `MANIFEST.json` 继续当作聚合权威并刷新：否决。它是早期一次性获取的 legacy 记录，新的批量命令只维护 per-dataset manifest；verify 只对它的存在追加 caveat，不校验也不删除。

## Consequences

- 用户可以用一条命令复现 23 条 direct，并在失败时看到逐条 error；`--fail-fast` 适合自动化门禁。已有同哈希文件会被 kept、不重复下载，报告用 `kept_entries`/`downloaded_entries` 与 `downloaded_bytes` 区分；`--force` 仍只覆盖条目列出的文件。
- 用户可以在不联网的情况下复核仓外副本：23 条 direct、69 个文件、37,974,570 字节逐文件流式哈希；额外文件不影响结果；catalog 身份随报告留档。
- 2026-11-12 真实验收：对 `/Users/80417957/Documents/datasets/orsi-eval` 运行 `--verify-datasets` 得到 23 条 `ok`、69 个文件、37,974,570 字节、0 个 manifest warning、退出 0；同一目录运行 `--fetch-all-datasets` 得到 23 条 `kept`、`downloaded_entries=0`、`downloaded_bytes=0`、0 条失败、退出 0。仓外数据字节与 mtime 未被修改，各条目 `MANIFEST.json` 保留原 `fetched_at` 并更新 `last_verified_at`；顶层 legacy `MANIFEST.json` 未被触碰。此前旧语义已把 per-dataset `fetched_at` 重写为 batch 时间，这一历史值无法回溯，只能保证从本次修复起 kept 不再改写它。
- 批量获取仍不是目录级原子操作：条目之间没有事务，失败或崩溃可能留下部分完成目录，重跑修复。校验也不证明上游 attestation、verifier 等价、许可或可再分发。
- parquet 仍是 Rust 侧不可消费格式：12 条 direct 获得到位也不等于能直接评测。gated/docker/git/blocked 仍只登记，两条命令不会请求它们；builtin BFCL 继续走 `--fetch-bfcl`。
- 测试从 444 项增至 482 项（本功能新增 25 项集成测试；修复验收发现再新增 10 项集成测试与 3 项单元测试，覆盖 kept/downloaded、失败条目磁盘状态、符号链接、精确大小写、manifest 类型/大小/字段漂移与大小写 pin）；`cargo fmt --all -- --check`、`cargo test --workspace --offline`、`cargo clippy --workspace --all-targets --offline -- -D warnings` 与 `node .agents/tools/check-docs.mjs --strict` 通过。

## Related

- [orsi-eval-demo README](../../../../packages/orsi-eval-demo/README.md)
- [评测集目录](../../../../packages/orsi-eval-demo/datasets/catalog.json)
- [行业评测集目录与调研](../../../research/2026-11-11-industry-eval-datasets.md)
- [评测集目录与 `--fetch-dataset` 获取命令](2026-11-11-dataset-catalog-fetch.md)
- [BFCL 数据获取命令 `--fetch-bfcl`](2026-11-11-bfcl-pinned-fetch.md)