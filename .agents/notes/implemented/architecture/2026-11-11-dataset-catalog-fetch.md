# Agent Note: 评测集目录与 `--fetch-dataset` 获取命令

Status: implemented — 新增 `res0-dataset-catalog-1` 的仓内嵌目录、`--list-datasets`（人类表格与完整目录 JSON）与 `--fetch-dataset <id> --dataset-dir <dir>`；只获取 `acquisition=direct` 到仓外 `<dir>/<id>/<path>`，逐文件唯一 `.part` + 流式 SHA-256/字节校验后 rename，写 `res0-dataset-manifest-1` 的 `MANIFEST.json`，报告为 `res0-dataset-fetch-1`；gated/docker/git/blocked 只登记不下载，BFCL v3 simple 继续走 `--fetch-bfcl`

## Problem

三路侦察已把 56 条评测集收敛成 [catalog.json](../../../../packages/orsi-eval-demo/datasets/catalog.json)，但仓库里没有消费它的命令：用户要手工读 JSON、自己拼 Hugging Face URL、确认 SHA-256，再把第三方数据放到某个目录。这一步容易拿到 unpinned copy、把数据写进仓库，或者把 gated/docker 条目误当成可一键下载。目录本身也需要一个可执行的校验入口：schema 版本、id 唯一、direct 条目至少有一个文件、文件路径相对安全、字节数有效、SHA-256 形态正确、acquisition 取值已知；否则目录漂移只能靠人读。

同时，目录里 23 条 direct 的 pin 状态起初并不齐：16 条 direct 的每个文件都有 64 位 SHA-256；7 条 direct 的 19 个非 LFS JSON/JSONL/CSV 文件在 survey 阶段无法从 Hugging Face tree 取得 SHA-256，按 schema 留空。2026-11-11 获取时对这 19 个文件逐一实测并把 SHA-256 回填到 catalog，现有 23 条 direct / 69 个文件全部 pinned；代码仍保留空值作为未来条目的显式 unpinned 状态，但 bundled 目录不再含空值。

## Decision

- 新增 `packages/orsi-eval-demo/src/dataset_catalog.rs`，用 `include_str!("../datasets/catalog.json")` 加载目录，serde 反序列化 `Catalog`/`CatalogEntry`/`CatalogFile`。`Catalog::from_json_str` 供测试注入合成目录；`Catalog::bundled` 供 CLI 使用。校验 `schema_version == res0-dataset-catalog-1`、id 唯一且是安全单段目录名、acquisition 是 `direct|builtin|git|docker|gated|blocked`、direct 条目至少一个文件、文件 path 是安全的相对路径（拒绝绝对路径、`..`、反斜杠、尾斜杠）、URL 是 HTTPS、bytes 在 `1..=209715200`、sha256 为空或 64 位十六进制、同一 entry 内 path 不重复、core_ids 不重复且都指向 entries。空 sha256 仍是 schema 允许的 unpinned 状态，供未来条目首次获取；2026-11-11 acquisition 已把 bundled 目录的 19 个空值全部实测回填，因此当前 23 条 direct 全部 pinned。
- `--list-datasets` 只读嵌入目录，不联网。人类输出列为 id/category/acquisition/size/files/license/gated，并在表头给出总条数、direct 条数、fully pinned 条数与 core 字节数；`--list-datasets --json` 输出完整的 `res0-dataset-catalog-1` 目录 JSON（条目保留 files/requirements/verifier/adoption/notes）。展示层不做网络探测，也不重新计算 pin。
- `--fetch-dataset <id> --dataset-dir <dir>` 只接受 `acquisition=direct`。目标 `<dir>/<id>` 必须解析到仓库外：复用 `repo_guard` 的构建 checkout 与目标祖先 `.git`/workspace `Cargo.toml` 发现，先解析最近已存在祖先再拼回缺失组件，因此 `..` 穿越、指向仓内的符号链接、复制二进制到另一个 checkout 都会被拒绝，且拒绝发生在创建文件之前。目标已存在时拒绝符号链接，创建后再 canonicalize 校验仍在 `<dir>` 下；每个文件父目录创建后也 canonicalize 校验没有借符号链接逃出目标。
- 每个文件先写唯一的同目录 `.part`（pid、进程内计数器与纳秒后缀），用 `curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --max-redirs 5 --max-time 300 --max-filesize 209715200 --output <part>` 下载；`Local` 源只用于测试，用 `create_new` + `io::copy`。下载后从磁盘流式复算 SHA-256 与字节数，不把响应读进内存；有 pin 时哈希不符、无 pin 时字节数不符，返回 typed error 并删除本次 `.part`。所有文件都通过后才 rename 到最终路径，rename 后回读复算；发布不一致删除该目标并返回 typed error。成功后原子写 `MANIFEST.json`（`res0-dataset-manifest-1`，含 catalog schema、id、source、license、revision、逐文件 path/url/bytes/实测 sha256 与 `fetched_at`，时间用内置的 civil-from-days 算法格式化为 UTC RFC3339，不新增 chrono 依赖）。
- 已有目标文件哈希与 pin 一致时不重新下载；不一致，或条目无 pin，默认返回 `ExistingFileDiffers` 并退出 1。`--force` 只允许替换该条目列出的文件，不删除无关文件，也不删除已有的 `.part`；manifest 是命令自有输出，成功一次就重建。报告 `res0-dataset-fetch-1` 含 id/name/source/license/revision/target/files/bytes/gated/offline/caveats；caveats 固定写明第三方数据、非 provenance attestation、license 未决、数据在仓外，若条目有 unpinned 文件再追加「实测哈希已写入 manifest，但未对上游 pin 校验」。
- CLI 退出码：`--fetch-dataset` 缺值、缺 `--dataset-dir`、`--dataset-dir` 单独出现、与 suite/`--run-all`/`--fetch-bfcl`/`--ledger`/`--compare`/`--history`/`--out`/`--list-datasets` 混用退出 2；`--list-datasets` 与 suite/`--run-all`/`--fetch-bfcl`/`--ledger`/`--compare`/`--history`/`--out`/`--fetch-dataset`/`--dataset-dir` 混用退出 2；未知 flag 与 `--flag=value` 形式也退出 2；未知 id、非 direct、哈希/字节不符、仓内目标、curl 失败退出 1。`--force` 只允许与 `--fetch-dataset` 或既有的 `--fetch-bfcl` 同用。BFCL v3 simple 是 `builtin`，不进 `--fetch-dataset`，继续用 `--fetch-bfcl`。
- 不新增 Rust 依赖：网络仍走 `curl` 子进程，manifest 原子写复用 `report_io::write_json_atomic`，仓内目标拒绝复用 `repo_guard`。测试 `tests/dataset_catalog.rs` 用合成目录与本地源目录覆盖成功、哈希不符、字节不符、已有不同文件、`--force`、无 pin 首次记录、仓内目标、未知 id、非 direct、缺 `--dataset-dir` 与冲突参数；`Local` 分支只在测试使用，CLI 生产路径固定走 Hugging Face。
- 真实验收先获取最小 direct 条目 `assistantbench-dev`（36,058 字节）到 `/tmp/orsi-dataset-real-fetch/assistantbench-dev/`，SHA-256 `c1abd710b99d6f810e2ce95cb6c43f31828dacd778c9e4d9dd4ddad2eaee6ac4` 与 catalog pin 一致；随后用同一命令把 23 条 direct 全部获取到 `/Users/80417957/Documents/datasets/orsi-eval`，69 个文件、37,974,570 字节，逐文件 SHA-256/字节与 catalog pin 一致，顶层 `MANIFEST.json` 记录 23 条 entry；未把数据写入仓库，未运行第三方代码，未使用凭证。

## Alternatives considered

- 把所有 direct 条目强制要求 64 位 SHA-256、空值一律拒绝：否决。schema 需要允许未来条目在 survey 后、首次获取前处于显式 unpinned 状态；强制会让尚未补齐哈希的新目录无法加载。2026-11-11 acquisition 已把当前 bundled 目录的 19 个空值全部回填，23 条 direct 现全部 pinned；测试仍保留 unpinned 路径，防止未来条目静默绕过「实测哈希写入 manifest」的语义。
- 首次获取时把实测 SHA-256 回写 `catalog.json`：否决。fetch 是获取命令，不应改写仓内受版本控制的目录；自动回写还会让同一 binary 在不同时间产出不同 catalog，破坏目录的只读身份。实测值只写进仓外 manifest。
- 引入 HTTP 客户端与 TLS 栈：否决。workspace 未引入 HTTP 依赖，`curl --fail --proto =https` 已能满足 HTTPS、重定向上限与响应大小上限，且与既有 `--fetch-bfcl` 一致。
- 先写最终文件、失败再删除：否决。中途失败会留下半个数据集或覆盖已有文件；`.part` + 全部校验 + rename 让失败路径只清理临时文件。
- 默认覆盖已有不同文件：否决。第三方数据可能被用户自己修正或替换，静默覆盖会破坏本地副本；`--force` 把替换变成显式选择。
- 让 `--fetch-dataset` 支持 builtin、git、docker 或 gated：否决。它们分别由 `--fetch-bfcl`、clone + 运行环境、Docker/VM、登录/许可流程负责；把它们塞进一个“下载”命令会把“可获取”误写成“可离线运行”。
- 把 `--list-datasets` 与 `--fetch-dataset` 合并成一个模式：否决。list 是只读、无网络、可进脚本的目录查询；fetch 会写仓外文件。分开后退出码和冲突矩阵更清楚。

## Consequences

- 用户可以用 `--list-datasets` 在完全离线的情况下查看 56 条目录与 pin 状态，用 `--fetch-dataset` 把 23 条 fully pinned direct 获取到仓外；23 条 direct 共 69 个文件、37,974,570 字节已实测获取，核心集 11 条合计 14,817,211 字节。gated、docker、git 与 blocked 仍只登记，不能通过本命令下载。
- 失败关闭覆盖：仓内目标（含 `..` 与符号链接）、目标符号链接、文件目录穿越、已有不同文件、哈希/字节不符、未知 id、非 direct、缺值与模式混用都会非零退出；哈希或字节不符时本次 `.part` 被删除，目标不留下新数据文件。force 只覆盖 entry 文件，无关文件与既有 `.part` 保留。
- 发布不是目录级原子操作：多个文件 rename 之间崩溃可能留下部分新文件，重新执行可修复；manifest 最后写入，若写 manifest 失败，已发布数据文件仍在，重跑会识别相同文件并补写 manifest。同 UID 本地进程仍可竞争哈希与 rename 窗口，命令不提供跨进程锁。
- 目录 pin 状态：23 条 direct / 69 个文件全部有 64 位 SHA-256，并已全部获取到仓外；parquet direct 条目仍需 Python acquirer 转 JSONL 或新增 Rust parser，获取成功不等于 Rust 侧可消费。gated、docker、git 与 blocked 条目只登记，未下载。
- 测试从 410 项增至 444 项（新增 25 项集成测试 + 9 项单元测试，共 34 项）；`cargo fmt --all`、`cargo test --workspace --offline`、`cargo clippy --workspace --all-targets --offline -- -D warnings` 与 `node .agents/tools/check-docs.mjs --strict` 通过。
- 获取的是第三方数据；catalog 的 license 字段只是登记，不构成许可结论，再分发与本地评测仍需确认。命令不是 attestation，也不改变各数据集 verifier 与官方 harness 的差距。

## Related

- [orsi-eval-demo README](../../../../packages/orsi-eval-demo/README.md)
- [评测集目录](../../../../packages/orsi-eval-demo/datasets/catalog.json)
- [行业评测集目录与调研](../../../research/2026-11-11-industry-eval-datasets.md)
- [BFCL 数据获取命令 `--fetch-bfcl`](2026-11-11-bfcl-pinned-fetch.md)
- [RES-0 评测标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md)
