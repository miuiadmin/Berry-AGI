# orsi-core（事件源内核）总体设计

Type: spec
Status: active
Updated: 2026-11-06
Version: 0.1.0

## 定位

`orsi-core` 是 ORSI 的事件源内核 crate，承载 M0 已落地的持久化与状态语义：事件信封与哈希、canonical JSON、SQLite schema 与投影、append-only 事件存储、内容寻址存储（CAS）、Task/Run/Step/Proposal 状态机、命令执行入口、ORSI home 布局、只读诊断与 Adapter 客户端。CLI 与 Adapter fixture 只消费本 crate 的公开 API，不复制内核逻辑。

本文描述当前已落地模块的总体设计；目标态架构见 [ORSI 架构 v1](../2026-11-01-orsi-architecture-v1.md)，实现决策的因果记录见 [M0 内核实现决策](../../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)，后续字段扩展与迁移由 [M1 Runtime 实施规格](../2026-11-03-m1-runtime-implementation.md) 定义。三者冲突时，已实现行为以本文与源码为准；目标行为以 M1 规格为准，并在实现落地时同批更新本文。

## 范围

**做**：M0 退出标准所需的全部内核能力——事件链、投影、状态机、CAS、home 初始化、只读 doctor、Adapter 握手与 conformance。**不做**：Plan/Attempt、Context、Model、Tool、Executor、Workspace/Artifact、ReplayBundle、Recovery 等 M1 能力；Host Adapter 0.2、TraceEvent 与评测对象等 M2 能力；RSI 闭环与多智能体编排。这些能力由各自规格定义，不在本 crate 内提前留桩。

## 结构与依赖

源码入口见 [packages/orsi-core/src/lib.rs](../../../packages/orsi-core/src/lib.rs)。模块职责如下：

| 模块 | 职责 |
|---|---|
| `types` | 共享类型、事件信封、实体状态与 Command 定义；唯一持久化事实形状 |
| `error` | `OrsiError` / `Result`，内核、CLI、Adapter 共用 |
| `canonical` | 确定性 JSON 规范化与 SHA-256；拒绝非整数数字 |
| `event` | 事件哈希计算与校验，含域分隔与创世哈希 |
| `schema` | schema v1 DDL 与版本常量 |
| `store` | 事件追加、全链校验、快照、投影重建、只读打开 |
| `projection` | 事件折叠、引用与迁移复核、状态摘要 |
| `state` | Task/Run/Step/Proposal 最小状态机 |
| `command` | 命令面与实体级校验 |
| `kernel` | 在 append 事务内校验并执行命令 |
| `cas` | 分片内容寻址存储、原子写与摘要校验 |
| `home` | ORSI home 布局、发现与初始化 |
| `doctor` | 只读诊断：schema、链、投影、CAS、Adapter manifest |
| `adapter` | Adapter manifest、JSON-RPC 2.0 客户端与 conformance |

依赖方向以叶子为中心：`error`、`types`、`schema` 不依赖其他内部模块；`canonical` → `event` → `store` → `kernel` 单向加深；`projection`、`state`、`command` 位于 `store` 与 `kernel` 之间；`home` 只依赖 `schema` 与 `store`；`doctor` 聚合 `adapter`、`cas`、`event`、`home`、`store`。`adapter` 与 `doctor` 之间存在类型级互相引用（`CheckResult` 与 `AdapterManifest`），新增依赖不得把它扩大成行为环。只有 `adapter` 模块启动子进程；其余模块不依赖进程、网络或 CLI 解析库。

## 对外契约

### Kernel

`Kernel` 是命令执行的唯一入口：`open`、`open_read_only`、`open_in_memory`、`execute`、`status`、`store`、`store_mut`。

`execute` 在一个 `IMMEDIATE` 事务内完成四件事：读取投影中的当前状态、校验命令与状态迁移、校验父引用与自引用、构造并追加事件。校验读到的状态就是事件写入的状态，不存在先读后写的并发窗口；任一校验失败都不产生事件。

### EventStore

`EventStore` 是事件日志与投影的唯一所有者。构造函数按权限分离：`create` 是唯一执行 DDL 的入口；`open` 只打开已初始化且 schema 可识别的库，绝不补建；`open_read_only` 先把主库与 `-wal`/`-shm` 稳定复制到临时目录，再在副本上读取，不把原库以读写方式打开，也不在原始目录创建 sidecar。

`append_guarded` 在一个 `IMMEDIATE` 事务内依次执行：全链校验、投影与事件日志折叠结果比对、闭包内构造 draft、`event_id` 幂等查重、分配 seq 与前哈希、插入事件、更新投影、更新 meta、提交。相同 `event_id` 与相同内容返回 `appended=false`；相同 `event_id` 与不同内容返回 `EventIdConflict`。全链校验与投影比对放在追加之前，因此中段篡改或投影漂移会阻止后续写入，而不是被新事件掩盖。

`snapshot` 在单个读事务内同时取 meta、事件、head 与状态摘要；`verify_chain` 校验全链；`rebuild_projection` 是显式写操作，链损坏时拒绝执行；`state_digest` 给出投影的确定性摘要。

### OrsiHome

`OrsiHome` 负责 home 的发现、初始化与路径布局。发现顺序是显式路径、`ORSI_HOME`、`$HOME/.orsi`；`init` 先做建库预检（拒绝孤儿 WAL 与空库），再创建目录、config 与数据库。config 只在缺失时写入，不覆盖已有内容。

### ContentStore

CAS 按 sha256 前两位分片存为 `cas/<前两位>/<digest>`。写入走临时文件、`sync_all`、rename 与目录 fsync；读取校验摘要；根目录与分片在进入和每次操作前都用 `symlink_metadata` 复查，静态符号链接被拒绝。路径式 API 仍有 TOCTOU 窗口，因此 CAS 根必须只由 ORSI 进程与可信运维写入。

### Adapter 客户端

Adapter 是独立进程，内核不导入 Adapter 代码。协议为 JSON-RPC 2.0 over stdio，单行上限 8 MiB，未消费字节预算 32 MiB，请求超时 10 秒，shutdown 超时 5 秒；读取通道有界，`Drop` 杀子进程。`conformance` 依次检查 initialize、describe、detect、health、shutdown，并把每项结果写入 `ConformanceReport`。

## 不变量

1. 事件日志是唯一排序权威，投影是派生状态，必须能由事件按 seq 折叠重建。
2. 每次追加前校验完整事件链，不只校验 head；中段篡改必须被发现。
3. 每次追加前比对在线投影与事件日志的新折叠结果；漂移时拒绝写入，直到显式重建。
4. 追加、投影更新与 meta 更新在同一个 `IMMEDIATE` 事务内提交，不存在半写状态。
5. `event_id` 幂等：同 id 同内容为无操作，同 id 不同内容为冲突。
6. 实体 id 跨 Task/Run/Step/Proposal 全局唯一；重放重新校验唯一性与引用类型。
7. 迁移事件的 payload 记录 `from` 与 `to`；重放重新校验迁移合法性与引用存在性，因此重算哈希的伪造事件仍被拒绝。
8. 只读路径不修复、不重建、不 checkpoint；doctor 与 replay verify 都基于稳定快照。
9. 事件哈希覆盖除自身外的全部持久字段与 `prev_hash`，并带域分隔；canonical JSON 拒绝非整数数字，避免浮点格式影响哈希。
10. CAS 读取校验摘要；静态符号链接根或分片一律报 `CorruptContent`。
11. 内核不导入 Adapter 代码；Adapter 崩溃、超时或输出洪水不得让内核无界缓冲或泄漏子进程。

## 验收

当前验收以 `cargo test --workspace --offline` 为准。内核侧测试分布为：`tests/event_store.rs`（追加、快照、投影、meta）、`tests/chain_tamper.rs`（链篡改）、`tests/forged_replay.rs`（重算哈希的语义伪造）、`tests/concurrency.rs`（并发同 id）、`tests/state_machine.rs`（迁移矩阵）、`tests/step_kinds.rs`（Step 类型）、`tests/cas.rs`（CAS 原子性与静态符号链接），以及各模块单元测试。2026-11-05 用 cargo 1.99.1 / rustc 1.99.1 复跑，工作区 161 项全部通过。

通过标准不是测试数量，而是以下四类证据同时存在：链篡改与语义伪造被拒绝；并发同 id 只产生一个事件；只读命令不修改数据库；Adapter 超时、洪水与协议不匹配都能失败并回收子进程。

## 演进

本文按 Curia 模块设计文档规则原地演进：契约不兼容改 `MAJOR`，兼容新增改 `MINOR`，澄清与改字改 `PATCH`，并更新 `Updated:`。M1 落地 event v2 与 schema v2 时，必须同批修改本文的契约与不变量。M2 的 Host Adapter 0.2 是独立适配器进程上的新增协议面；本 crate 的 Adapter 0.1 客户端是否长期 dual-accept 0.1 仍是 M2 的开放问题，不在本文提前定案。

已知限制与残余风险（全链校验的 O(n) 成本、proposal id 暂放 payload、只读快照重试耗尽、Adapter JSON 解析内存上界）登记在 [M0 内核实现决策](../../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md) 的 Consequences，本文不重复。

## 相关

- [ORSI 架构 v1](../2026-11-01-orsi-architecture-v1.md)
- [M0 内核实现决策](../../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)
- [M1 Runtime 实施规格](../2026-11-03-m1-runtime-implementation.md)
- [M1 实施就绪报告](../2026-11-06-m1-implementation-readiness.md)
- [M2 外部宿主与评测实施规格](../2026-11-04-m2-host-eval-implementation.md)
- [源码入口](../../../packages/orsi-core/src/lib.rs)
