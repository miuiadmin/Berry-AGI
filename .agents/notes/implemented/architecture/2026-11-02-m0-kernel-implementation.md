# Agent Note: M0 内核骨架实现

Status: implemented

## Problem

[架构 v1](../../../plans/2026-11-01-orsi-architecture-v1.md) 把 M0 定义为事件日志、状态机、SQLite 投影、CAS、CLI `init/version/doctor` 与 Adapter Protocol 握手，退出标准是「命令序列重放得到相同状态；适配器握手与能力声明通过 conformance」。此前只有九轮研究稿与候选协议，`packages/` 为空，M0 没有可执行证据。

## Decision

- **Rust workspace**：代码放在 `packages/orsi-core`、`packages/orsi-cli`、`packages/orsi-adapter-fixture`。`orsi-core` 拥有事件信封、canonical JSON、SQLite schema、事件存储、投影、CAS、状态机、Kernel 与 Adapter 客户端；CLI 与 fixture 只消费 core 的公开 API。选择 Rust 的理由沿用架构 §13：确定性、进程隔离、单二进制与崩溃恢复。
- **事件信封与哈希**：事件包含 seq、event_id、event_type、actor、task/run/attempt/step、payload、prev_hash、hash、recorded_at。哈希域分隔为 `orsi.event.v1`，canonical JSON 对对象键排序、拒绝非整数数字，哈希覆盖除自身外的全部持久字段与 prev_hash。`GENESIS_HASH` 是 64 个零。
- **单事务 append**：`EventStore::append_guarded` 在一个 `IMMEDIATE` 事务内依次做全链校验、投影漂移比对、幂等查重、draft 构建、seq/prev/hash 分配、事件插入、投影更新与 meta 更新。`Kernel::execute` 把实体存在性、父引用、自引用与状态迁移校验放进同一个事务，避免「先读后写」的并发窗口。相同 event_id 相同内容返回 `appended=false`，不同内容返回 `EventIdConflict`。
- **只读与初始化分离**：`EventStore::create` 是唯一执行 DDL 与 meta 默认值的构造函数；`open` 只打开已初始化的库；`open_read_only` 先把 db、-wal、-shm 稳定复制到 `TempDir`，再在副本上读取，绝不把原库以读写方式打开，也不在原始目录创建 sidecar。doctor 与 replay verify 使用只读快照，不修复、不重建。
- **状态机与重放**：Task、Run、Step、Proposal 使用架构 §3 的最小状态集；transition payload 记录 `from` 与 `to`，projection 重放时重新校验 from→to、引用存在性、跨类型 id 唯一性与 Step 的六种 kind。这样伪造并重算 hash 的事件也不能通过 replay/rebuild。
- **CAS**：按 sha256 分片为 `cas/<前两位>/<digest>`，临时文件 + `sync_all` + rename + 目录 fsync；读取校验 digest，拒绝 symlink 分片与对象。CAS root 假定只由 ORSI 进程与可信运维写入。
- **Adapter**：JSON-RPC 2.0 over stdio，manifest 声明 id/kind/protocol/version/capabilities/limits/permissions/artifacts；客户端有 10 秒请求超时、5 秒 shutdown 超时、8 MiB 单行上限、32 MiB 未消费字节预算、有界通道与 Drop 杀子进程。conformance 依次检查 initialize、describe、detect、health、shutdown。
- **CLI**：`orsi init`、`version`、`doctor` 是 M0 范围；`task/run/step/proposal create|transition`、`status`、`events`、`replay verify|rebuild`、`adapter check|list` 作为实验性命令先落地，退出码 0 成功、1 负结果或运行错误、2 clap 用法错误。

## Alternatives considered

- **Python 或 TypeScript 原型**：起步快、无编译等待，但与架构 §13 的 Kernel/CLI 选择不一致，后续要重写；否决。
- **JSONL 事件日志，不用 SQLite 事务**：写入简单，但事件与投影无法同事务提交，崩溃后容易出现投影漂移；否决。
- **只读直接 `immutable=1` 打开原库**：无 sidecar，但并发 checkpoint 会读到混合页并报 `SQLITE_CORRUPT`；改为稳定副本后否决该路径。
- **引用校验只放在 Kernel**：append 快，但重放与 doctor 会接受伪造事件；改为 Kernel 与 projection 双保险。
- **append 只校验 head**：O(1)，但中段篡改后仍可追加；M0 选择全链校验，接受 O(n)。

## Consequences

- M0 验收有可执行证据：`cargo test --workspace --offline` 161 项通过，覆盖链篡改、并发同 id、投影漂移、只读 doctor、CAS symlink、Adapter 超时与 flood、CLI 生命周期。2026-11-05 用 `~/.cargo/bin/cargo test --workspace --offline` 复跑 161 项通过（cargo 1.99.1 / rustc 1.99.1）。
- Schema 为 v1，尚无迁移机制；未来改事件字段需要显式 schema 版本与迁移。
- Event 信封没有 `proposal_id`，proposal 事件暂时把 id 放在 payload；这是已知不对称，候选是在信封增加 `proposal_id` 后统一。
- append 每次做全链校验与全量投影重放，单次 O(n)，批量 O(n²)；M0 日志规模可接受，M1 需要 checkpoint/anchor 或增量投影缓存。
- CAS 的静态 symlink 检查已做，但路径式 API 仍有 TOCTOU 窗口；CAS root 不能由不可信方并发写。
- Adapter 的 32 MiB 预算按原始字节乘 8 估算，密集数组解析后的 `serde_json::Value` 内存仍可能高于预算；后续需按节点数或更低单行上限约束。
- 只读快照在持续写入下可能因 5 次复制重试耗尽而返回 `database is changing`，CLI 尚未自动重试；这是可用性问题，不是一致性回退。
- `status/events` 等 `--json` 命令在打开失败时仍可能输出纯文本错误；统一 JSON 错误信封留待后续。
- M1 尚未开始：Workspace、Artifact、Handoff、Model Gateway、Plan 执行语义与 RSI 闭环都还只有研究稿。

## Open questions

- 是否给 Event 信封增加 `proposal_id`，并统一 proposal 事件的 payload 形状。
- append 的全链校验何时改为基于 checkpoint/anchor 的增量校验；日志规模上限如何定。
- CAS 是否改用 `openat`/`O_NOFOLLOW` 或 `cap-std` 消除 TOCTOU；跨平台目录 fsync 如何抽象。
- 所有 `--json` 命令是否统一 `{ok:false,error:...}` 错误信封；退出码是否保持 0/1/2。
- 实验性生命周期命令何时升级为稳定契约；是否需要 `--dry-run` 与幂等键。
- M1 先做 Workspace/Artifact 还是 Model Gateway；两者与事件 schema 的接口如何排。

## Related

- [ORSI 架构 v1](../../../plans/2026-11-01-orsi-architecture-v1.md)
- [事件源内核与调度控制面](../../../research/2026-11-01-kernel-scheduler-control-plane.md)
- [记录与重放](../../../research/2026-11-02-recording-replay-determinism.md)
- [Workspace、Artifact 与 Handoff](../../../research/2026-11-02-workspace-artifact-handoff.md)
- [工具运行时与执行安全](../../../research/2026-11-02-tool-runtime-security.md)
- [项目 README](../../../../README.md)