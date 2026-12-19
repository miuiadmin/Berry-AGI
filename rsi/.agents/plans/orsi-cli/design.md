# orsi-cli（命令行控制面）总体设计

Type: spec
Status: active
Updated: 2026-11-06
Version: 0.1.0

## 定位

`orsi-cli` 是 ORSI 的命令行控制面，产出单一二进制 `orsi`。它把用户命令翻译成 `orsi-core` 的 `Kernel`、`EventStore`、`OrsiHome` 与 Adapter conformance 调用，自己不拥有持久化逻辑、不直接执行 SQL、不维护第二套状态机。

本文描述当前已落地的命令面与 I/O 契约。命令背后的内核语义见 [orsi-core 总体设计](../orsi-core/design.md)，M0 的实现决策与已知缺口见 [M0 内核实现决策](../../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)，后续命令扩展由 [M1 Runtime 实施规格](../2026-11-03-m1-runtime-implementation.md) 与 [M2 外部宿主与评测实施规格](../2026-11-04-m2-host-eval-implementation.md) 定义。

## 范围

**做**：home 初始化、版本与诊断、Task/Run/Step/Proposal 的创建与迁移、实体状态查询、事件列举、投影重放校验与重建、Adapter manifest 检查与列举。**不做**：守护进程、HTTP/SDK/MCP 控制面、交互式 TUI、调度循环、模型调用与工具执行。这些属于架构 v1 的其他表面，不在本 crate 内实现。

## 命令面

源码入口见 [packages/orsi-cli/src/cli.rs](../../../packages/orsi-cli/src/cli.rs)，二进制入口见 [packages/orsi-cli/src/main.rs](../../../packages/orsi-cli/src/main.rs)。

| 命令 | 作用 | 写入 | 退出码与输出 |
|---|---|---|---|
| `orsi init` | 创建或打开 home，初始化数据库 | 是 | 0；stdout 打印 home 路径 |
| `orsi version` | 打印 ORSI 与 schema 版本 | 否 | 0；两行文本 |
| `orsi doctor [--json]` | 只读诊断 schema、链、投影、CAS、Adapter | 否 | 全通过 0，任一失败 1；`--json` 输出报告 |
| `orsi task create/transition` | 创建 Task 或迁移状态 | 是 | 成功 0；创建时 stdout 打印 id |
| `orsi run create/transition` | 创建 Run 或迁移状态 | 是 | 同上 |
| `orsi step create/transition` | 创建 Step 或迁移状态 | 是 | 同上 |
| `orsi proposal create/transition` | 创建 Proposal 或迁移状态 | 是 | 同上 |
| `orsi status <id> [--json]` | 查询实体状态 | 否 | 找到 0；未找到 1 |
| `orsi events [--limit N] [--json]` | 按 seq 列举事件 | 否 | 0；文本为制表符分隔四列 |
| `orsi replay verify` | 校验链并比对投影摘要 | 否 | 一致 0；链坏或摘要不一致 1 |
| `orsi replay rebuild` | 从事件日志重建投影 | 是 | 成功 0；链坏 1 |
| `orsi adapter check` | 对 manifest 与命令跑 conformance | 否 | 全通过 0，否则 1 |
| `orsi adapter list [--json]` | 列举 home 下已校验的 manifest | 否 | 0；无效 manifest 报错 1 |

`--home` 是全局参数。home 解析顺序为显式 `--home`、非空 `ORSI_HOME`、`$HOME/.orsi`；三者都不可用时返回错误，不落默认相对路径。

## I/O 契约

默认输出为人读文本，`--json` 用于 `doctor`、`status`、`events` 与 `adapter list`。JSON 输出走 stdout，运行错误走 stderr；`doctor --json` 在 home 缺失或诊断抛错时仍输出 `{"ok": false, "error": ...}` 并返回 1，保证调用方总能按 JSON 解析。

退出码语义固定为三档：0 表示成功或诊断通过；1 表示负结果或运行错误（未找到、诊断失败、conformance 失败、重放不一致、链损坏）；2 由 clap 在用法错误时直接返回。创建类命令在省略 `--id` 时生成 id 并打印，使脚本可以接续调用；迁移类命令成功时不输出，失败走 stderr。

## 读写分离

`status`、`events`、`doctor`、`replay verify` 与 `adapter check/list` 不修改 home。前四者通过 `Kernel::open_read_only` 或 `EventStore::open_read_only` 读取稳定快照；`replay verify` 先校验链，再把事件重放进内存库并比对摘要与 head，在线投影全程不被触碰。`replay rebuild` 是唯一显式的投影写入口，链损坏时拒绝重建。

写命令只通过 `Kernel::execute` 提交事件；CLI 不直接持有 `rusqlite::Connection`，也不拼 SQL。这样状态迁移、父引用与自引用校验都留在内核的 append 事务内，CLI 只负责参数解析与结果呈现。

## 不变量

1. CLI 不直接依赖 SQLite；`Cargo.toml` 的依赖只有 `orsi-core` 与 clap/serde/serde_json/anyhow/chrono。
2. 所有状态变更都经 `Kernel::execute`；CLI 不构造事件、不写投影。
3. 只读命令不得修改数据库、创建 sidecar 或触发 checkpoint。
4. 退出码三档不随命令漂移；负结果是 1，不是 0。
5. 创建命令的输出只包含新 id，便于管道消费；诊断与列举的输出格式由测试固定。
6. `--json` 的字段形状由集成测试固定；新增字段只能兼容追加。
7. `adapter list` 只接受能加载且通过 manifest 校验的文件；损坏的 manifest 使命令失败，不静默跳过。

## 验收

集成测试在 [packages/orsi-cli/tests/cli.rs](../../../packages/orsi-cli/tests/cli.rs)，单元测试在 `src/cli.rs` 尾部。当前覆盖：完整生命周期、非法迁移不追加事件、`doctor --json` 在空 home 与缺失 home 下都可解析、`status` 未找到的退出码与 JSON 形状、断链与重算哈希伪造的拒绝、只读 home 下的 `status/events`、`doctor` 与 `replay verify` 不修改数据库、`adapter list` 的排序与无效 manifest 拒绝。

验收命令为 `cargo test --workspace --offline`；CLI 侧通过标准是上述测试全绿，加上 `orsi init → task → run → step → proposal → status → events → replay verify` 的手工序列可重放。

## 演进

本文按 Curia 模块设计文档规则原地演进。M1 增加 Plan/Attempt、Context、Model、Tool 等命令时，在同批更新命令表与 I/O 契约；M2 增加 Host Adapter 与评测命令时同理。已知的 JSON 错误信封不统一问题（`status/events` 在打开失败时仍可能输出纯文本错误）登记在 [M0 内核实现决策](../../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md) 的 Consequences，修复时同批更新本文。

## 相关

- [orsi-core 总体设计](../orsi-core/design.md)
- [ORSI 架构 v1](../2026-11-01-orsi-architecture-v1.md)
- [M0 内核实现决策](../../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)
- [M1 Runtime 实施规格](../2026-11-03-m1-runtime-implementation.md)
- [M2 外部宿主与评测实施规格](../2026-11-04-m2-host-eval-implementation.md)
