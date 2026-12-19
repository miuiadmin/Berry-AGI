# Agent Note: BFCL 数据获取命令 `--fetch-bfcl`

Status: implemented — 新增 `--fetch-bfcl <dir>`，按固定 HF revision 与逐文件 SHA-256 把 BFCL v3 simple 下载到仓外目录，写 `SHA256SUMS`/`REVISION` sidecar；仓内目标（运行时发现的 checkout 与构建 checkout）、`possible_answer` 符号链接、sidecar 目录目标与哈希不匹配分别 typed error / 退出 1，`--force` 只决定两个数据文件能否替换

## Problem

`--tool-suite` 只消费仓外 BFCL v3 simple 数据，但获取步骤原先完全在文档里手工描述：用户要自己找 Hugging Face revision、下载两个文件、确认 SHA-256，再手写 `SHA256SUMS` 与 `REVISION`。这一步容易拿到 unpinned copy，或者把数据放进仓库，导致 `dataset.pin_verified`、`sha256sums_verified` 与 ledger 的 `measurement_id` 无法复现。需要一条固定输入、可失败关闭、且不把第三方数据写入仓库的获取命令。

## Decision

- 新增 `packages/orsi-eval-demo/src/bfcl_fetch.rs` 与 `--fetch-bfcl <dir>`。固定 pin 为 revision `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda`、`BFCL_v3_simple.json` SHA-256 `fbc37b2ad252bf9af985582e0e07b456173fe627d957491472ea9cef5fb83158`、`possible_answer/BFCL_v3_simple.json` SHA-256 `2911a2bc00df82c4f999ffa64fedb0164cb88e96212ffa5972087eb91fd496ee`；常量与文件名收在 `src/bfcl_pins.rs`，fetch 与 tool-suite 共同引用，避免两处 pin 漂移。`fetch_bfcl(target, source)` 使用这些 pins；`fetch_bfcl_with_pins` 允许测试注入合成 pins 与 `Local` 源目录，生产 CLI 始终走 Hugging Face，且 HF 源要求 revision 为 40 位十六进制后才拼进 URL。
- 目标必须在仓库外。运行时用 `src/repo_guard.rs` 从目标祖先向上找 `.git` 或带 `[workspace]` 的 `Cargo.toml`，并叠加构建 checkout；目标不存在时先解析最近的已存在祖先并把剩余组件拼回，再做词法 `..` 归一，因此 `../` 穿越、指向仓内的符号链接、复制二进制到另一个 checkout 后写入该 checkout 都会被拒绝。拒绝是 typed error，且发生在创建任何文件之前。目标目录不存在时创建。
- `possible_answer` 必须是真实目录：已有符号链接（即使指向仓外）在下载前按 typed error 拒绝，创建后再 canonicalize 校验它仍在 target 内且在仓库外；`SHA256SUMS` 与 `REVISION` 最终路径若是目录也在下载前拒绝。两个 sidecar 的内容先完整写入唯一临时文件，数据文件 rename 成功后 sidecar 才 commit，因此 sidecar 暂存失败不会留下新数据缺 sidecar。
- 两个文件先写到唯一同目录 `.part` 临时文件（pid、进程内计数器与纳秒后缀；questions 在目标根，answers 在 `possible_answer/`），每个文件流式复算 SHA-256；不匹配立即返回 typed error 并删除本次 `.part`，目标不保留数据文件。两个文件都通过后才 rename 到最终路径，rename 后回读目标再次复算哈希，不一致删除该目标并返回 typed error。写 `SHA256SUMS`（两行 `<sha256>  <relative path>`）与 `REVISION`（revision 一行），对数据文件与 sidecar best-effort fsync，并 best-effort fsync 父目录。网络下载只用 `curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --max-redirs 5 --max-time 300 --max-filesize 10485760 --output <part>` 子进程，不新增 Rust 依赖；`Local` 源用 `OpenOptions::create_new` + `io::copy`。
- 已存在数据文件采用失败关闭：目标文件字节与 pin 不同而调用方没有 `--force` 时返回 `ExistingFileDiffers` 并退出 1，不下载、不写 sidecar。`--force` 只决定这两个数据文件能否替换；`SHA256SUMS`、`REVISION` 与本次 `.part` 属于命令自有输出，sidecar 每次成功获取都重建，命令不删除已有的 `.part` 或其他文件。字节已经匹配时不需要 `--force`。`--force` 只能与 `--fetch-bfcl` 同用。
- 报告 schema 为 `res0-bfcl-fetch-2`，字段为 `schema_version`、`source`、`target`、`revision`、`files[{name,bytes,sha256}]`、`sha256sums_written`、`revision_written`、`forced`、`license`、`attestation`、`caveats`。`--json` 输出完整报告，license 与 attestation 限定随机器可读报告留档；`forced` 表示本次是否真的需要并使用了 `--force`（数据文件字节已匹配时为 false，即使传了 `--force`）；人类输出打印 source/target/revision、两个文件大小与哈希、sidecar 与 forced 状态及 caveats。
- CLI 退出码：缺 `--fetch-bfcl` 值退出 2；与任何 suite 模式（含 `--tool-suite`/`--run-all`）、`--ledger`、`--compare`、`--history`、`--out` 或 compare 过滤参数混用退出 2；`--force` 不带 `--fetch-bfcl` 退出 2；目录不可用、源文件缺失、curl 失败、哈希不匹配、非法 revision、仓内路径、`possible_answer` 符号链接或 sidecar 目标非文件退出 1。
- 发布不是目录级原子操作：两次数据 rename 之间或 sidecar commit 之前崩溃可能留下一个新一旧的数据文件或新数据缺 sidecar，重新执行可修复；同 UID 本地进程仍可在哈希与 rename 窗口竞争，报告不是针对这类写者的完整性边界。
- 文档同批更新 `packages/orsi-eval-demo/README.md`、根 `README.md`、RES-0 的 demo 映射与 [Agent 评测数据集调研](../../../research/2026-11-10-agent-eval-datasets.md)；新增 `tests/bfcl_fetch.rs`。

## Alternatives considered

- 在 Rust 进程内用 HTTP 客户端下载：否决。workspace 当前只有 `serde`/`serde_json`/`sha2` 等依赖，引入 TLS/HTTP 栈会新增依赖与离线构建负担；`curl` 子进程符合现有「无新增依赖」约束，且 `--fail` 能区分 HTTP 错误。
- 直接写最终文件、失败再删除：否决。中途失败会留下半个数据集或覆盖已有文件；`.part` + 校验 + rename 让失败路径只清理临时文件，成功路径一次替换。
- 目标已存在且不同时默认覆盖：否决。BFCL 数据是第三方内容，静默覆盖可能抹掉用户自己维护的副本；`--force` 把覆盖变成显式选择。
- `--force` 清空目标目录后重写：否决。目标目录可能存放用户的其他文件；命令只拥有两个数据文件与两个 sidecar。
- 允许把数据下载到仓库内再由 `.gitignore` 排除：否决。`--tool-suite` 与 RES-0 的 gold 可见性口径都要求数据在仓外；宁可拒绝路径，也不依赖提交纪律。
- 把 fetch 结果当成 attestation 或 pin 的额外证明：否决。命令只做下载与本地哈希校验；`SHA256SUMS` 与 `REVISION` 是留档 sidecar，不是签名，也不证明数据来源之外的东西。

## Consequences

- 用户可以用一条命令得到与 pin 完全一致的 BFCL v3 simple 副本，`--tool-suite` 在该副本上报告 `sha256sums_verified=true`、`pin_verified=true`，revision sidecar 与报告一致；不再需要手工拼 sidecar。
- 仓内目标（含运行时发现的 fake checkout）、`possible_answer` 符号链接、sidecar 目录目标、已有不同数据文件与哈希不匹配都会在写数据前失败；哈希不匹配时本次 `.part` 被删除，目标不留下数据文件。sidecar 是命令自有输出，重跑总是重建；`--force` 的最小覆盖面由测试固定：只替换两个数据文件，无关文件与已有 `.part` 保留。
- 发布不是目录级原子操作：两次数据 rename 之间或 sidecar commit 之前崩溃可能留下一个新一旧的数据文件或新数据缺 sidecar，重新执行可修复；同 UID 本地进程仍可在哈希与 rename 窗口竞争，命令不提供跨进程锁，报告不是针对这类写者的完整性边界。
- 真实 HF 验收（2026-11-11）：`--fetch-bfcl /tmp/orsi-bfcl-fetched` 退出 0，两文件分别为 280,474 / 60,809 字节，SHA-256 与 pin 一致，`shasum -a 256 -c SHA256SUMS` 两行 OK，`REVISION` 为固定 revision。用该目录跑 `--tool-suite --sample 30 --seed 7`：正确 predictions 得 baseline 0/30、candidate 1/30、gain 1、C1/ACCEPT；空 predictions 得 candidate 0/30、gain 0、C0/REJECT；两次都报告 `sha256sums_verified=true` 与 `pin_verified=true`。
- 测试从 382 项增至 410 项（本次新增 21 项集成测试 + 7 项单元测试，共 28 项）；`cargo fmt --all`、`cargo test --workspace --offline`、`cargo clippy --workspace --all-targets --offline -- -D warnings` 与 `node .agents/tools/check-docs.mjs --strict` 通过。
- 下载的是第三方数据；HF dataset card 的 `license=apache-2.0` 只是卡片口径，再分发仍需法务确认。命令不把数据写入仓库，也不改变 tool-suite 的 C1 tool-call harness smoke 定位；fetch 成功不是 attestation。

## Related

- [orsi-eval-demo README](../../../../packages/orsi-eval-demo/README.md)
- [RES-0 评测标准](../../../plans/2026-11-08-rsi-eval-standard-v0.md)
- [Agent 评测数据集调研](../../../research/2026-11-10-agent-eval-datasets.md)
- [BFCL tool suite 并入 run-all、ledger 与 compare](2026-11-11-bfcl-run-all-ledger-v3.md)
- [BFCL matcher 官方语义修正](2026-11-10-bfcl-matcher-official-semantics.md)
