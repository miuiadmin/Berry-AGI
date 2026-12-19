# 确定性故障注入与崩溃一致性：从 FDB/TigerBeetle/Jepsen 到 ORSI failpoint harness

Type: survey
Status: current
Updated: 2026-11-05

一句话说明：比较 FoundationDB、TigerBeetle、Jepsen、Antithesis、SQLite/PostgreSQL 与 Rust 测试生态的故障注入与崩溃一致性方法，结合 ORSI 的 M0/M1 合同，给出分层确定性、failpoint 注册表、oracle 与测试矩阵的候选设计；本文是调研，不实现 harness，也不承诺真实掉电或形式化正确性。

## 0. 结论摘要

- ORSI 当前只有 M0 内核与 161 项通过的测试；M1/M2 仍是 draft，没有 failpoint、kill -9 harness、scenario DSL、run manifest、独立 verifier 或故障注入依赖。
- 161 项已于 2026-11-05 用 `~/.cargo/bin/cargo test --workspace --offline` 复跑通过（cargo 1.99.1 / rustc 1.99.1，日志在本地临时目录）；此前“无 cargo/rustc、未执行”的表述已修正。161 项只覆盖 M0，不是 M1 恢复或崩溃一致性的证据。
- 确定性必须分层，不能照搬“全系统确定性”：
  - D0 进程内确定性模拟：单线程事件循环、虚拟时钟、确定性 ID/RNG、受控 IO、fixture model/tool；同一 `scenario_digest+seed` 可 bit-identical 重放，但只覆盖被 stub 的边界。
  - D1 真实进程 crash harness：真实 SQLite/CAS + 子进程，failpoint 命中后暂停并 SIGKILL；只承诺 failpoint 调度、fixture 响应、事件后缀与 oracle verdict 可复现，不承诺 DB page 字节、WAL frame 顺序、FS journal、墙钟。
  - D2 M2 observe-only：只对 Adapter 进程 kill、`trace.gap`、审批在途取消、install recover、canary；不注入宿主内部。
- 所有 oracle 都是 falsifier，不是正确性证明：FDB/TigerBeetle 的 assertion/checker、SQLite 的 `integrity_check`、Elle 的依赖图、Antithesis 的用户 assertion 都只能抓已建模的反例。
- 中心候选是 `orsi-chaos`，落地为 dev-only 的 `packages/orsi-harness`：FailPointSpec 注册表、HarnessEnv 六类 seam、O1-O9 oracle、run manifest/event log/CAS manifest/oracle report/diff 五件套、negative controls、mutation 自检与 PR/nightly/release/weekly 四档 CI。
- 关键修正（红队 27 条已吸收）：failpoint 命中后必须 `SIGSTOP` 并用 `waitpid(WUNTRACED)` 确认 stopped，再 SIGKILL；随机 kill -9 不是 failpoint；D1 不能注入真实掉电/torn sector/fsync 谎报，这些只能进模拟存储模型或标 `not_observable`；I2 需要 witness 写序/epoch/外部 receipt；gate 必须区分 `proved/checked_in_model/observed/not_observable/not_attempted`；迁移单事务的期望是回滚而不是半提交；矩阵命名必须冻结 M1.5、R2、M1.x-R、R5、MIG、H 六套。
- 测试矩阵：R2 4 点 × 5 场景 × 3 reps = 60；R2-R 3 个 resume 点 × 5 场景 × 3 reps = 45；R5 9 点 × 5 场景 × 3 reps = 135；M1.x-R 另有 20 条任务 clean/forced gate；MIG 4 点 × 10 = 40；M2 H1-H5 约 90。每格必须有 expected typed outcome 与 oracle，不能用“每点 15”掩盖场景不适用。
- 明确不承诺：无 bug、全部 crash point、真实掉电、硬件 torn sector、fsync 谎报、OS/FS journal 顺序、宿主/provider 内部、exactly-once 外部副作用、liveness、性能、Byzantine、模型内部状态、统计显著。
- 范围严格限定在崩溃一致性、恢复合同、副作用账本与完成语义；不进入模型训练/评测质量、多智能体、形式化验证或性能基准。

## 1. 材料与方法

- 外部材料：FoundationDB testing 文档与论文、TigerBeetle VOPR 文档与源码、Jepsen/Knossos/Elle、Antithesis 文档、SQLite TCL/TH3 crash tests、PostgreSQL recovery TAP、CrashMonkey/ACE/B3、ALICE/BOB、dm-log-writes、proptest/quickcheck/loom/shuttle/madsim/turmoil/fail-rs。
- 内部材料：M0 `orsi-core` 源码与测试、M1/M2/M3 规格、长时程续跑研究、存储与重放研究、机会地图。
- 方法：静态源码阅读 + 官方文档 + 论文；WebSearch/WebFetch 抓取外部材料；只读，不运行参考项目代码，不安装依赖。
- 证据等级：`code-confirmed` 直接读到实现；`doc-confirmed` 官方文档声明；`reference-code-confirmed` 参考项目源码；`paper-reported` 论文；`vendor-claim` 厂商自报未独立审计；`inference` 本文推断；`not-found` 没找到。
- 本机环境：`cargo 1.99.1` / `rustc 1.99.1` 在 `~/.cargo/bin`，不在 PATH；`target/.rustc_info.json` 与既有测试二进制存在；`~/.cargo/bin/cargo test --workspace --offline` 161 项全绿。

## 2. 问题模型与命名冻结

### 2.1 四个可证伪命题

问题不是 happy path 功能是否正确，而是四个命题：

1. 已提交事件不丢。
2. 投影等于日志重放。
3. 外部副作用不重复、结果未知不被当成功。
4. 完成不是静默假完成。

这四个命题都不能由现有自证式 replay 或 SQLite `integrity_check` 证明；它们分别需要外部 witness、独立 verifier、intent/receipt 与完成谓词。

### 2.2 现状

- `packages` 只有 `orsi-core`、`orsi-cli`、`orsi-adapter-fixture`；M1 runtime 的 PlanV1/StepV1/Attempt/Model/Tool/Workspace/Budget/Lease/Executor 全部不存在。
- 没有 FailPoint、kill -9 harness、40 次崩溃矩阵、迁移 4 点故障注入实现；没有 proptest/quickcheck 依赖。
- 事件构造硬编码 UUIDv7 与 `Utc::now`；Kernel 命令路径直接调用；SQLite/CAS 直接走真实 `rusqlite`/`std::fs`，没有 Clock、IdSource、Rng、IO seam。
- M0 的 `state_digest` 只覆盖 4 张表，`REQUIRED_TABLES` 只有 6 张；M1 需要 19 张投影表与版本化 digest。
- 现有 replay 用同一 `apply_event`/`compute_event_hash` 自证；`forged_replay` 只证明语义 replay 会拒绝，不是独立 verifier。

### 2.3 命名冻结

三套崩溃矩阵的分子、分母、单位与 oracle 不同，必须先命名分离。本文冻结以下名字；改名前不得写 gate：

| 名字 | 归属 | 矩阵 | 说明 |
|---|---|---|---|
| M1.5 | M1 规格里程碑 | 不是独立 gate | M1 规格的 Executor/Workspace/Artifact/Checkpoint/Replay/Recovery；包含 R2 作为恢复 gate |
| R2 | M1.5 recovery gate | 4 点 × 5 场景 × 3 reps = 60 | FP-01 到 FP-04；不碰 approval/compaction/rehydration |
| M1.x-R | M1 规格的 20 条长任务 gate | 20 clean + 20 forced；≥18/20 终态 | 压缩与长任务行为 gate，不退化为 R5 |
| R5 | M1.x-R 的 9 点扩展矩阵 | 9 点 × 5 场景 × 3 reps = 135 | FP-01 到 FP-09；与 M1.x-R 的 20 条 gate 分开统计 |
| MIG | M1.0 迁移 gate | 4 点 × 10 reps = 40 | MIG-01 到 MIG-04；单事务语义 |
| H | M2 observe-only gate | H1-H5 约 90 | 宿主/Adapter 进程级，不注入宿主内部 |

- 不再使用“M1.5（R1/R2）”“M1.x-R 135”这类混写；每个名字绑定一个矩阵和一个 owner。
- M1 规格的“40 次 fake 崩溃（4 点×10）”没有枚举 4 点，不能作为可执行 gate；在 owner 签字前只能引用 R2 60 或 M1.x-R 20 条 gate，不得把 40/40 与 38/40 写成已冻结口径。
- M1 规格的迁移 4 点改名 MIG-01 到 MIG-04；迁移是单事务，期望是回滚，不是“ledger 已提交、meta 旧版”。

## 3. 参考矩阵

| 实践 | 机制 | failure model | oracle | 确定性 | 成本与限制 | 证据等级 |
|---|---|---|---|---|---|---|
| FoundationDB Simulation + Buggify + swarm | 单线程离散事件模拟整个 cluster；network/disk/clock/PRNG 全部抽象；`-s/--seed`、`--reseed-time`；`KillType` 含 KillInstantly/InjectFaults/FailDisk/Reboot*；`AsyncFileNonDurable` 用 NO_CORRUPTION/DROP_ONLY/FULL_CORRUPTION 模拟掉电；Buggify 按 file:line 缓存，section/fire 0.25、expensive validation 0.05 | machine/rack/DC fail-stop、reboot、网络分区/延迟/连接故障、磁盘损坏、请求级故障 | 生产保留 assertion/checker 加 `TEST()` 条件覆盖宏；无形式化证明 | 同 seed 精确 replay；Buggify 由 deterministicRandom 驱动 | 项目自报 nightly 数万次、约 1 万亿 CPU-hour、real:sim 约 10:1；模拟 harness 重、需 Flow 化；不覆盖性能、第三方库、OS/FS 契约 | doc-confirmed + code-confirmed + paper-reported；规模为 vendor-claim |
| TigerBeetle VOPR | 生产代码确定性模拟；clock/network/disk 全部 stub；seed + Git commit 精确 replay；swarm 随机 packet loss/replay/partition/latency、read/write fault、misdirect、crash/restart/pause/reformat | 网络 drop/reorder/partition/clog/replay/latency；磁盘 sector corruption；crash pending writes；misdirect；single-fault 限制 | 数千条生产 assertion 加 state/storage/journal/grid/manifest checker；caught-up replica byte-for-byte 一致；crash rather than corrupt | seed + commit 精确 | 项目自报 1 分钟 VOPR 等价数天真实测试；storage checker 不校验 WAL headers/prepares、superblock headers、未分配 grid block；replica≤2 时关 grid fault | doc-confirmed + code-confirmed；加速比为 vendor-claim |
| Jepsen / Knossos / Elle | 黑盒：真实 DB 节点、generator 生成操作、client 记录 start/end history、nemesis 注入故障、checker 事后分析 | 真实网络分区、进程 kill/pause、时钟改、文件截断、bitflip；不控制系统/OS/网络时序 | Knossos 非线性化检查（NP-complete、搜索受限、需 hand-verify）；Elle 依赖图/环检测，忽略 predicate、单对象、不能区分 repeatable read/serializability | history 持久化可重跑 checker；seed 不提供系统级重放 | 真实节点成本按云实例计（量级约 $1/hr/node，inference）；系统级不可重放；checker 有搜索边界 | doc-confirmed + code-confirmed + paper-reported |
| Antithesis | 闭源 deterministic hypervisor；RL 引导探索；Multiverse Debugger 可跳到任意 moment、time-travel、log recovery | 网络 latency/partition/clog、node throttle/pause/terminate、thread pause、clock skips、CPU modulation、custom fault | 用户 assertion/property；coverage 只证明代码被执行 | 厂商声称 fully deterministic；文档没有用户可设 seed/RNG 控制；thread pause/CPU modulation 事件不记录 | 闭源商业平台、custom fault 需 FDE；无公开价格或独立 benchmark | vendor-claim；seed/replay API 为 not-found |
| SQLite TCL crash test / TH3 | 子进程随机在写中途崩溃；特殊 VFS 随机重排/破坏未同步写；父进程检查 all-or-nothing 加 `integrity_check`；TH3 内存 VFS 每 N 次 I/O 快照、回滚、注入 power-loss 风格 damage | 进程崩溃、未同步写重排/损坏、模拟掉电；不是真实 power failure | 事务 all-or-nothing + `integrity_check` + DB well-formed；结构性 oracle，不验证应用级不变量 | 随机 damage；页面未描述 seed/replay | 项目自报 TCL 51,445 cases、TH3 50,362 cases、约 2.485 亿 soak；无 crash-specific 覆盖率 | doc-confirmed + vendor-claim + inference |
| PostgreSQL recovery TAP | `src/test/recovery` 59 个 TAP；`013_crash_restart.pl` kill backend 触发 crash-restart；`wal_consistency_checking` 资源密集非默认 | 场景级 crash/restart/recovery/replication；没有逐写 crash-point 或 torn-write 注入器 | restart 成功、WAL consistency checking；无应用级不变量 | 真实 OS/FS，非确定性模拟；不可精确重放 crash 时刻 | 59 个 TAP；wal_consistency_checking 资源密集；fsyncgate 说明 OS 可能丢 buffered I/O 错误 | code-confirmed + doc-confirmed；逐写注入器为 inference |
| 文件系统崩溃一致性（CrashMonkey/ACE/B3、ALICE/BOB、dm-log-writes） | CrashMonkey record-replay 加 ACE 自动 workload 加 B3 bounded ≤3 个文件系统操作；ALICE/BOB 测 persistence properties；dm-log-writes 按 flush 边界记录写并 replay；dm-flakey drop/error/corrupt bio | 掉电、写重排/损坏、drop writes、error reads/writes；bounded workload | 文件系统恢复状态检查；24/26 历史 bug 加 10 个新 bug 加 1 个 FSCQ bug | record-replay 记录实际写序列；不保证跨硬件/FS 一致 | bounded ≤3 ops 使穷举可行；真实 FS/块层实验重；不覆盖所有 workload/硬件 | paper-reported + doc-confirmed |
| proptest / quickcheck | 随机生成 + shrinking + 失败回归持久化；proptest 默认 256 cases、`PROPTEST_CASES`/`PROPTEST_RNG_SEED`/regressions；quickcheck 随机输入 + shrink | 值空间/输入域；不模拟 crash/time/IO/网络 | 用户 property 断言；shrink 出最小反例 | proptest seed + regression 文件可复现；quickcheck 无公开 seed 配置 | cases 可调；适合属性回归，不适合进程崩溃 | code-confirmed + doc-confirmed |
| loom / shuttle | loom 枚举 C11 内存模型子集并发执行，state reduction 控组合爆炸；shuttle 提供 random/PCT/DFS，`check_random_with_seed`，失败输出 encoded schedule | 线程交错/内存序；不覆盖 crash/IO/网络 | 用户 assertion/panic；loom 明确 SeqCst 当 AcqRel、load buffering 不探索，不 sound | loom 探索排列；shuttle seed + schedule replay | 状态爆炸；有界参数；DFS 小规模 | code-confirmed |
| madsim / turmoil | madsim 是 Tokio-like 确定性 runtime，`Runtime::with_seed_and_config`；net 支持 packet_loss_rate/send_latency/clog；buggify 25%；fs 的 `power_fail` 是 TODO；turmoil 单线程多 host，`Builder::rng_seed`，网络 latency/fail_rate/repair_rate/partition/crash/bounce；turmoil-fs 有 sync_probability、可选 block_size torn write（默认 None 原子） | 网络/主机 crash/fsync/torn write（turmoil 可选）；madsim 的文件系统掉电未实现 | 用户 assertion；无内置一致性模型 | seed 可复现；进程内单线程 | 进程内快、便宜；只模拟已 stub 的边界，不覆盖真实 OS/FS | code-confirmed |
| fail-rs / failpoint | `fail_point!` feature-gated；`FAILPOINTS` 环境变量或程序控制；动作 panic/early return/sleep；条件与概率触发 | 仅代码点错误注入；不含时间/网络/磁盘/进程死亡模拟 | 无；只注入 | 配置/环境控制，不是 seed；可重复但需外部编排 | 依赖极小；不能替代 crash harness | doc-confirmed；`docs.rs/failpoint` 404，crates.io API 本环境 403，`failpoints` 存在但未评估 |

可移植结论：

- FDB/TigerBeetle 的确定性来自把 clock/network/disk/PRNG 全部 stub 到进程内；能精确 replay 的只是被建模的故障域。
- Jepsen/SQLite/PostgreSQL 跑真实栈但不可确定性重放；它们证明“真实故障下可能出现问题”，不是“同一 seed 可复现”。
- Antithesis 的 deterministic hypervisor 闭源，没有公开 seed/replay 契约；vendor-claim 不能当独立证据。
- 所有 oracle 都是 falsifier；覆盖率只证明代码被执行，不证明正确。
- ORSI 应采用两层确定性加显式不可证明清单，而不是照搬“全系统确定性”。

## 4. Failure model

failure model 必须冻结成表，每层有 `{注入器、可观测信号、grade、owner、关联不变量}`；否则 gate 不可计算。`[R]` = ORSI-owned 可注入/可检查；`[R-model]` = 只在模拟存储模型内可检查；`[O]` = host observe-only；`[N]` = 不可证明。

| ID | 注入器 | 可观测信号 | grade | owner | 不变量 |
|---|---|---|---|---|---|
| F1 crash-stop | SIGKILL 进程组 | exit code/无 graceful shutdown | [R] | runtime | I1、I2、I7 |
| F2 crash-recovery | kill 后重启并跑 open/doctor/replay | recovery report、chain/projection | [R] | runtime | I1、I2、I5 |
| F3 torn write | SQLite VFS shim 做半扇区写、CAS temp 半写 | `SQLITE_CORRUPT`/checksum/short read/hash mismatch | [R-model]；真实磁盘 [N] | storage | I1、I3 |
| F4 partial write | short write/EIO | typed `IoFatal`/`MissingContent` | [R-model] | storage | I1、I3 |
| F5 fsync lost/lying | VFS drop fsync，或成功返回后注入 ENOSPC/EIO | witness/head mismatch | [R-model]；OS 诚实性 [N] | storage | I2 |
| F6 process kill（含 SIGSTOP/SIGCONT） | pause ack 后 kill，或 stop/cont | pause trace、orphan scan | [R] | runtime | I7、I8 |
| F7 clock jump | VirtualClock 前跳/后跳，注入 NTP 式 offset | lease expiry/fencing | [R] ORSI 时钟域；[O] 宿主时钟 | runtime | I12 |
| F8 disk full | quota/tmpfs，触发 `SQLITE_FULL` | typed `StorageFull`、停止写入 | [R-model] | storage | I1、I3、I8 |
| F9 IO error | dm-flakey/FUSE/EIO | typed `IoFatal`、quarantine | [R-model]；硬件 [N] | storage | I1、I3 |
| F10 network partition | fixture provider/tool 做 half-close、stall、partial frame | 传输四态 complete/truncated/timeout/unknown | [R] ORSI 调用；[O] 宿主内部 | adapter/runtime | I9、I10 |
| F11 host-internal crash | 不可注入，只能观察 trace gap | `trace.gap`/`capture_completeness` | [O] only | host adapter | I10 |
| F12 model/tool unknown | fixture 延迟/响应后 kill，或 dispatch 后无 receipt | `result_unknown`、`unaccounted`、retry=0 | [R] ORSI-owned；[N] 外部 exactly-once | runtime/tool | I9、I10 |
| F13 recovery-internal crash | ResumeRun 事务中、closer 后、recovery lease 后注入 | 重复 closer/半批/双 holder | [R] | runtime | I4、I7、I11 |
| F14 WAL checkpoint crash | `wal.checkpoint.before_flush`/`after_flush_before_sync`/`after_sync` | WAL frames、`-shm`、DB pages 不一致 | [R-model] | storage | I1、I2、I13 |

- **D1 不模拟真实掉电。** 进程被 SIGKILL 后，未 fsync 的脏页仍在 page cache，内核会写回；VFS 层的 `DropWrite`/`FsyncError` 不能制造持久性丢失。F3/F5/F8/F9 的“真实”部分只能标 `not_observable`，或在 D0/模拟存储模型里维护 durable/unsynced 写集合并按顺序应用。若要做真实掉电，必须上 dm-log-writes/FUSE/硬件，单独 D2S 档，不计入 D1 gate。
- **F3 的 torn write 是建模，不是块层证明。** VFS shim 的半扇区写只是页前缀写；WAL/journal frame 的丢弃顺序要显式建模，否则 oracle 检测不到要检测的状态。
- **F11 只能 observe。** 宿主内部压缩/崩溃/重试/工具执行没有注入点；`not_observable` 不是 PASS，也不是 FAIL，是 `not_observable`。
- **F13 是 M1.5 的核心。** ResumeRun 的幂等性必须用“crash→recover→crash again”场景测；只注入一次故障会漏掉重复 closer、半批和双 holder。
- **F14 是 WAL 特有。** SQLite auto-checkpoint 在 commit 期间运行；checkpoint 崩溃是独立状态。没有这个 failpoint，F3/F5 覆盖不到 checkpoint 顺序。

外部覆盖对照：FDB 覆盖 F1、F2、F3、F6、F7（部分）、F8/F9、F10，但只在模拟域；TigerBeetle 覆盖 F1、F2、F3、F6、F10，且受 single-fault 限制；Jepsen 覆盖 F1、F6、F7、F10 的真实版本；Antithesis 覆盖 F1、F6、F7、F10，平台闭源；SQLite 覆盖 F1、F2、F3、F4 的模拟版本；PostgreSQL 只覆盖 F1、F2 的场景级 crash/restart；Rust 生态分工为 proptest/quickcheck 值空间、loom/shuttle 并发、madsim/turmoil 网络/FS、fail-rs 代码点。

永远不可证明：真实掉电、硬件 torn sector、fsync 谎报、文件系统 journal 顺序、宿主/provider/OS 内部、exactly-once 外部副作用、liveness、性能、Byzantine、模型内部状态。任何 gate 不得把它们折进 PASS，只能记 `not_observable` 或 `not_applicable`。

## 5. 不变量、oracle 与 gate

### 5.1 不变量

| ID | 不变量 | 检查方法 | 反例/误报源 | grade |
|---|---|---|---|---|
| I1 | 链完整性 | 从 chain_anchor/retention_floor 起验证 seq 连续、prev_hash、逐事件重算 hash、meta head/count 一致 | 中段改写并重算下游；尾部一致截断；误报源：合法归档裁剪、v1/v2 hash domain 不同 | [R] |
| I2 | 已提交事件不丢 | append commit 后写 `witness{seq,hash,epoch,ack_id}` 并 fsync；恢复时 DB≥witness 视为合法 unacked tail，DB<witness 报 `durability_violation`；kill 前把 receipt 写入外部 journal | fsync 谎报后 head 回退；误报源：restore/PITR 合法回退，用 restore_ledger + epoch 区分 | [R] check / [N] proof；gate 只对“外部已观察 ack”开 |
| I3 | CAS 引用完整性 | 从 event payload + sealed segment manifest + ReplayBundle + WorkspaceSnapshot + InstallLedger + backup catalog + pin/legal hold/audit retain 重建 roots；断言 referenced 是 CAS 子集、每个 ref open_verified、orphan 只在宽限期外 | 只被 ReplayBundle 引用、只被 workspace snapshot 引用的对象被误报 orphan；事件提交后对象被删 | [R] |
| I4 | 状态机合法性 | event_registry 校验 known event、payload_version、合法 edge、writer_class；非法 edge `IllegalTransition`、错写者 `WriterNotPermitted`、未知事件 `UnsupportedEvent`，全部零事件 | `attempt/result_unknown` 后再写 `attempt/finished`；`step/transitioned(Running→Succeeded)` 无 acceptance | [R] |
| I5 | 投影等于重放 | `orsi-verify` 独立实现 canonical、投影与状态机；输入 event range + CAS manifest；按 stage digest 首个不等点定位 | 在线与重放共享同一 apply_event；canonicalizer/projector 版本漂移 | [R] |
| I6 | state_digest 等价 | 19 张 PROJECTED_TABLES + schema/projector/envelope 版本 + canonical 行序；每张表 add/delete/modify 单行必须改变 digest；reset/REQUIRED_TABLES/digest 同源 | 只覆盖 4 表；volatile 列 updated_at/created_at | [R] |
| I7 | 单写者与租约 | OS `flock` 是唯一 writer 权威（崩溃自动释放）；用户态 lock 元数据只作 advisory；新进程 `flock(LOCK_EX or LOCK_NB)` 成功且 lease generation/fencing 通过后才可写；两进程竞争、lease 接管、旧 holder 迟到写必须 `StaleLease` | stale lock 自动接管制造双写者；只读 doctor/replay 并发打开不是第二写者 | [R] |
| I8 | 预算与租约守恒 | reservation 状态机 `reserved → settled / released / unaccounted`；每个 reservation 只能有一个终态；settle/release 不超 reserved；lease generation 严格递增，同 scope 至多一个 live | double settle/double release；Unknown settle 0；terminal 后仍 reserved | [R] |
| I9 | 无重复副作用 | 所有 mutating command 默认 idempotency_key；`UNIQUE(idempotency_key)` 与 `UNIQUE(external_id)`；tool intent/receipt/external_id 唯一；dispatch 后 result_unknown 禁止自动重试，只允许显式 reconcile | 新 call_id 复用同 key；每个 call 各一个 receipt 但外部 effect 重复 | [R] ORSI-owned / [O] host-native / [N] exactly-once |
| I10 | 无静默 false-complete | `is_complete(run)` 等于所有 Step terminal + acceptance `Passed` 已记录 + `attempt/finished` + `run/transitioned`；`run/transitioned(Succeeded)` 前求值；独立 acceptance verifier 重算 evidence digest | 写 Passed 但 evidence 缺失/不匹配；最后 tool receipt 后崩溃却标 Succeeded | [R] |
| I11 | 批次原子 | 一批事件在单个 SQLite 事务内 append，写 batch_id/ordinal；恢复扫描批次边界，断言 0 或 N 且 ordinal 连续；半批 fail-closed | run/plan_bound 前崩溃，一半 step/created 已提交；单事件批次与多事件批次混淆 | [R] |
| I12 | 时钟与 fencing | 事件顺序权威只用 seq；lease 用 `expires_at_mono` + boot_id，wall clock 只展示；每个 effectful 写校验 fencing generation 而非时间 | 时钟回跳 1 小时，过期 lease 仍 assert；NTP slew 容差内误报 | [R] ORSI / [O] 宿主 |

- I12 是候选规格修改：M1 当前 `AttemptLease` 用 `expires_at_ms`；需要增加 `expires_at_mono` + boot_id，wall clock 只展示。改 schema 前先写 ADR，不能把“候选”当已冻结。
| I13 | 版本与迁移一致 | 五轴 db_schema/envelope/payload/projection/storage_format 分开；doctor 输出全部轴；v1/v2 hash 分派且 v1 golden 逐字节；迁移 fingerprint/ledger/journal/backup 可验证；未知事件 fail-closed | 单 schema_version 代替迁移状态；v2 字段矩阵漏 principal/origin | [R] |

### 5.2 Oracle

| Oracle | 检查 | 负例/自检 |
|---|---|---|
| O1 | 链完整性（I1） | 中段改写、尾部截断、v1/v2 混域 |
| O2 | 独立投影重放（I5） | 在线/重放共用 apply_event 的 mutant 必须被独立实现抓住 |
| O3 | state_digest 等价（I6） | 单行 add/delete/modify 必须改变 digest |
| O4 | CAS manifest（I3） | dangling=0、corrupt=0、只被 ReplayBundle/WorkspaceSnapshot 引用的对象不误报 |
| O5 | 状态机 conformance（I4/I7） | 唯一 closer、无多 active attempt、无悬空父引用、错 writer |
| O6 | 副作用台账（I9） | global key/external_id 唯一；result_unknown 不重试；reconcile 四态 |
| O7 | budget/lease 守恒（I8/I12） | double settle/release、terminal 后 reserved、双 holder |
| O8 | 完成语义（I10） | 独立 acceptance verifier；写 Passed 但 evidence 缺失必须被拒 |
| O9 | 版本与迁移（I13） | 五轴、fingerprint、ledger、v1 golden、半迁移负例 |

每个 oracle 必须有 negative control；6 个 mutant 是最低集，不是上限。mutant 至少覆盖：半批、错 writer、stale epoch、wrong CAS digest、double settle、Passed 无 evidence。

### 5.3 Gate grade

单一“proved”会把 I2、F5 这类只能 check/not_observable 的项判死。gate 必须用五态：

| grade | 含义 | 允许的 gate |
|---|---|---|
| `proved` | 在建模范围内被 oracle 证明/穷举 | 可作为硬门 |
| `checked_in_model` | 在 D0/模拟存储模型内检查通过 | 可作为 D1 gate 的辅助，不声称真实掉电 |
| `observed` | 只观测到证据，未证明 | 只能作报告，不能单独 PASS |
| `not_observable` | 要求可观测但当前不可观测 | 该项 FAIL；若 out-of-scope 则 N/A |
| `not_attempted` | 没跑 | 不得写 0，不得 PASS |

- I2 在 D1 是 `checked_in_model`，不是 `proved`；只有外部 receipt journal 已 fsync 且 DB<witness 被检出，才可写 `proved` 的子集。
- `not_observable` 只在“要求可观测但未观测”时失败；真实掉电/宿主内部等 out-of-scope 项写 `not_applicable`，不是 PASS。
- 任何 gate 表必须写每格的 allowed grade；没有 allowed grade 的 cell 视为配置错误。

## 6. Harness architecture

### 6.1 分层与范围

候选名 `orsi-chaos`，落地 crate `packages/orsi-harness`（dev-only，不进入 runtime 依赖）。职责：把 failure model、failpoint、scenario、fixture、oracle、证据与 CI 分层做成可执行件。生产构建默认无副作用：failpoint 站点只在 feature `harness` 下编译；禁止生产读 `ORSI_FAILPOINTS`。

| 层 | 内容 | 可承诺 | 不承诺 |
|---|---|---|---|
| D0 进程内确定性 sim | 单线程事件循环、VirtualClock、IdSource、seeded RNG、固定 ready 排序、in-memory/temp SQLite、IoPolicy、fixture model/tool | 同一 `scenario_digest+seed` 下事件日志/投影/state_digest bit-identical（在建模边界内） | 真实 OS/FS、真实并发、宿主内部、性能 |
| D1 真实进程 crash harness | 真实 SQLite/CAS + 子进程；failpoint 命中后暂停，父进程 SIGKILL；fixture 响应固定 | failpoint 调度、fixture 响应、事件后缀、oracle verdict 可复现 | DB page 字节、WAL frame 顺序、FS journal、墙钟、真实掉电 |
| D2 M2 observe-only | 只对 Adapter 进程 kill、`trace.gap`、审批在途取消、install recover、canary | 进程级故障与 trace 证据 | 宿主内部注入、宿主 native effect 证明 |

**范围纪律。** 先做最小恢复 harness（D1、FP-01 到 FP-04、O1/O3/O5/O6/O7/O8）；D0 模拟器、compaction、M2 H 表后置。D0 必须复用真实 executor 的语义，不能平行实现第二个 runtime；如果 D0 与 D1 行为分叉，bit-identical 只是模拟器的性质，不是 ORSI 的性质。

### 6.2 HarnessEnv 六类 seam

- `Clock{now_wall, now_mono, sleep_until}`：D1 用真实时钟；D0 用虚拟时钟；lease 用 `now_mono` + boot_id。
- `IdSource{next_event_id, next_uuid}`：生产 UUIDv7；D0 counter/hash；D1 固定 seed。
- `Rng{seed, u64}`：所有随机从同一 seed 派生；记录 seed。
- `Scheduler{ready_order, permute}`：固定 ready 排序（priority desc、ready_seq asc、step_id asc）；D0 可 permute。
- `IoPolicy{open, rename, fsync, drop_write, eio, enospc, torn_prefix}`：生产等于现行为；harness 可注入；F3/F5 只在 D0/模拟存储模型里生效。
- `ProcessSpawn/ProcessGroup`：D1 子进程、进程组 kill；D2 Adapter 进程组。

`EventDraft::new` 改为 `DraftFactory` 注入；Kernel 命令路径不再直接 `Utc::now`/UUIDv7。`recorded_at` 进入事件哈希时，D1 必须用固定/规范化值，或 replay 比较使用 normalized event view；否则两次不同墙钟启动的前缀比较会失败。

### 6.3 FailPointSpec 与暂停协议

FailPointSpec 字段：`id`、`site`、`phase`、`predicate`、`action`、`expected_outcome`、`pause_timeout_ms`、`max_hits`、`version`。宏 `orsi_fail_point!(id)` 只做 feature-gated 调用；构建期用 AST 或 grep 交叉校验 registry 与源码 site；未注册或未命中不能算通过。

暂停协议：

1. 子进程命中谓词后，通过专用控制 FD 发 `armed`/`paused`（不写事件日志）。
2. 子进程写完 ack 后 `raise(SIGSTOP)`（或在 barrier 上阻塞）。
3. 父进程 `waitpid(WUNTRACED)` 确认 stopped，再对进程组 SIGKILL。
4. 记录 `post-point marker` 并断言其不存在；增加“ack 后人为延迟 50ms”的负例，证明 harness 能检测到走过谓词。
5. `pause_timeout_ms` 是等待 stopped 的超时；超时、未命中、未确认都是 FAIL/INVALID。

禁止随机 kill -9；没有 ID、谓词、暂停确认和期望后缀的 kill 不是 crash point。

动作枚举：`Kill`、`Abort`、`Panic`、`ReturnError`、`FsyncError`、`TornWrite{prefix}`、`ClockJump{delta}`、`PauseLeaseRenewal`、`CorruptCas`、`DropWrite`、`Enospc`、`Eio`。其中 `DropWrite`/`FsyncError` 只在模拟存储模型内有效；D1 真实进程不得声称它们模拟掉电。

### 6.4 Scenario、fixture 与证据

Scenario DSL 字段：`scenario_id`、`version`、`determinism_level(D0|D1|D2)`、`task_script`、`fixture_manifest`、`failpoint_plan`、`seed_policy`、`reps`、`oracle_set`、`capabilities_required`、`expected_failure_signature`、`timeout_ms`。canonical JSON 后算 `scenario_digest`，覆盖 fixture 字节/digest、failpoint plan、harness 版本。

- Fixtures：`orsi-model-fixture` 按 `(fixture_id, canonical_request_digest)` 返回固定 response/usage；`orsi-tool-fixture` 按 `(fixture_id, call_key, request_digest)` 返回 intent/receipt；cassette key `(run_id, call_key, request_digest)`，不含 `attempt_id`。miss/corrupt 返回 `CassetteMiss`/`CassetteCorrupt`，禁止回退 live。
- 输出 outcome 类型：`success | expected_denial(code, event_suffix) | failure`。oracle report 记录 typed code 并与 `expected_signature` 匹配；错误 denial code 必须被拒绝，不能“任何错误都 PASS”。
- 证据工件 `runs/<run_id>/`：`run_manifest.json`（harness_version、scenario_digest、seed、rng、clock_policy、failpoint hits、env_fingerprint、binary_sha256、fixture_manifest_digest、exit）、events、CAS manifest、oracle_report、diff_report、failpoint_trace、stdout/stderr、`repro.sh`。
- FailureKey = `(scenario_digest, seed, failpoint_id, hit_ordinal, env_fingerprint, binary_sha256)`。replay 比较顺序：env/binary、fixture digest、failpoint 前事件前缀、oracle verdict；差异分别标 `environment_drift`、`scenario_drift`、`harness_nondeterminism`、`oracle_instability`。
- 状态词：`PASS/FAIL/BLOCKED/NOT_OBSERVABLE/UNVERIFIED/NOT_APPLICABLE/INVALID`；`INVALID` 用于 harness 自检失败（未命中、registry 漂移、oracle mutation 未抓住）。
- 重复运行：`rep` 必须定义变化维度（task data、seed、crash ordinal、interleaving、timing）；若同一 cell 的 reps 完全相同，只报 n=1，删掉分数。双跑必须比较 `failpoint_trace`/事件后缀，完全一致才允许合并；不一致标 `harness_nondeterminism` 并 INVALID。

## 7. Failpoint 注册表

注册表共 41 条：32 条来自综合，9 条是红队补充（WAL checkpoint、resume/recovery、M2 拆分）。每条必须归入一个 tier 与 owner；未归入的条目只能 BLOCKED/N/A，不能消失。覆盖率分母是全局 registry 中该 tier 的 applicable 条目，不是每档自选子集。

| 组 | 条目 | 数量 | tier | owner | gate | 状态 |
|---|---|---|---:|---|---|---|
| store.append/initialize | `store.append.before_commit`、`store.append.after_commit`、`store.initialize.after_ddl`、`store.initialize.after_meta` | 4 | M1.0 | storage | O1/O3/O9 | 待实现 |
| CAS | `cas.put.after_file_sync`、`cas.put.after_rename_before_dir_sync`、`cas.put.after_dir_sync`、`cas.get.after_open_torn_read` | 4 | M1.0 | storage | O4 | 待实现 |
| WAL checkpoint | `wal.checkpoint.before_flush`、`wal.checkpoint.after_flush_before_sync`、`wal.checkpoint.after_sync` | 3 | M1.0 | storage | O1/O2/O3 | 红队补充 |
| 迁移 | `migrate.after_backup`、`migrate.after_ddl`、`migrate.before_meta_bump`、`migrate.after_meta_bump` | 4 | M1.0 | storage | O9/MIG | 待实现 |
| 模型 | `model.before_dispatch`、`model.after_provider_before_commit`、`model.after_commit_before_usage`、`model.cassette_miss` | 4 | M1.5/R2 | model | O6/O7/O8 | 待实现 |
| 工具 | `tool.after_intent_before_body`、`tool.after_body_before_receipt`、`tool.after_receipt_before_commit`、`tool.external_send_unknown` | 4 | M1.5/R2 | tool | O5/O6 | 待实现 |
| 预算 | `budget.reserve.after_commit`、`budget.settle.before_commit`、`budget.release.after_commit` | 3 | M1.5/R2 | runtime | O7 | 待实现 |
| 租约 | `lease.acquire.after_commit`、`lease.renew.before_commit`、`lease.expire.tick` | 3 | M1.5/R2 | runtime | O5/O7 | 待实现 |
| 恢复 | `resume.before_commit`、`resume.after_closer_before_commit`、`recovery.after_lease_acquire` | 3 | M1.5/R2 | runtime | O5/O6/O7 | 红队补充 |
| 压缩 | `compaction.start_before_summary`、`compaction.summary_before_surface` | 2 | M1.x-R/R5 | context | O2/O3/O8 | 待实现 |
| 工作区 | `workspace.temp_before_rename`、`workspace.rename_before_manifest` | 2 | M1.x-R/R5 | workspace | O4/O8 | 待实现 |
| M2 observe-only | `adapter.mid_stream_frame`、`approval.pending_crash`、`install.apply_crash`、`trace.partial_frame`、`canary.positive_negative` | 5 | M2/H | adapter | H1-H5 | 待实现 |

### 7.1 FP-01 到 FP-09

| ID | 位置与谓词 | 注入 | 期望后缀 | oracle |
|---|---|---|---|---|
| FP-01 | ModelGateway，`model/call_dispatched` 之前；`expected_absences: [model/call_dispatched]`、`dispatch_event_count=0`（不要写 `hit=0`） | pause ack 后 SIGSTOP + SIGKILL | 无 `model/call_dispatched`；旧 Attempt 只追加唯一 interrupted closer；新 Attempt 不重复计费；reservation 不 settle | O5/O6/O7 |
| FP-02 | provider response 已收，`model/call_finished`/usage/cassette 未提交 | SIGSTOP + SIGKILL | `model/call_result_unknown`；reservation unaccounted；cassette hit 或显式 Unknown；禁止 requeue 与重计费 | O6/O7/O8 |
| FP-03 | `tool/call_dispatched` 已提交、body 未开始；无 receipt、无 external effect | SIGSTOP + SIGKILL | 无 receipt；`attempt/interrupted`；`step/requeued` 允许；`external_effect_count=0` | O5/O6 |
| FP-04 | body 已执行、`tool/call_finished`/receipt 未提交；effect marker 可观测 | SIGSTOP + SIGKILL | `tool/call_result_unknown`；Step Running；Run blocked；retry=0；只允许显式 reconcile | O6/O8 |
| FP-05 | `compaction/started` log-only 已提交、summary 未提交 | abort | start 无 end；回退 raw log；无 surface replacement；orphan lock 可见 | O2/O3/O8 |
| FP-06 | summary 已提交、surface replacement 未发生 | abort | 不完整 boundary 不被使用；回退 raw log；orphan lock 可见 | O2/O3 |
| FP-07 | CAS 写成功、SQLite 事件未提交 | SIGKILL | doctor 报 orphan CAS；事件未提交；无 dangling ref；后续事件可安全引用该对象 | O4/O1 |
| FP-08 | lease 续租暂停 + `ClockJump{±600s}` | 暂停续租 + 时钟跳变 | 旧 holder 迟到写 `StaleLease`；无双执行者；lease generation 单调；不靠墙钟裁决 | O7/O5 |
| FP-09 | workspace temp 半写、rename 前 | SIGKILL | before/after hash 不符；`workspace/lost` + quarantine；不自动合并 | O4/O8 |

### 7.2 注册表纪律

- 新增 failpoint 必须先登记 `id/site/phase/predicate/action/expected_outcome/pause_timeout_ms/max_hits/version`，再写源码站点；未登记的站点不能触发。
- `predicate` 是事件/状态谓词，不是时间猜测；禁止 `sleep` 后 kill。
- `expected_outcome` 是 typed outcome，不是自然语言；oracle 必须能判定 `success | expected_denial(code,event_suffix) | failure`。
- 每个 tier 发布未运行条目列表；BLOCKED/N/A 必须有 owner 与理由；覆盖率报告不得隐藏未运行条目。

### 7.3 Registry → matrix 映射

| 组 | Scenario | Reps | Oracle | Gate |
|---|---|---:|---|---|
| store.append/initialize | S1-S5 | 3 | O1/O3/O9 | R2/R5 基础；0 半批、meta 一致 |
| CAS | S1-S5（S5 主路径） | 3 | O4 | 0 dangling/corrupt；orphan 宽限期 |
| WAL checkpoint | S1-S5（大批次 + `wal_autocheckpoint=1`） | 3 | O1/O2/O3 | checkpoint 后 chain/projection/CAS 不变 |
| 迁移 | MIG-01..04 | 10 | O9 | 10/10 可恢复；0 半 v2；fingerprint exact |
| 模型 | S1-S5 | 3 | O6/O7/O8 | usage 不写 0；result_unknown 不 requeue |
| 工具 | S1-S5 | 3 | O5/O6 | intent/receipt 唯一；external_send 不自动重试 |
| 预算 | S3/S4 主路径，S1-S5 | 3 | O7 | 状态机单终态；terminal_open_reserved=0 |
| 租约 | S3/S4 主路径，S1-S5 | 3 | O5/O7 | 无双 holder；StaleLease |
| 恢复 | S1-S5 + 两连崩 | 3 | O5/O6/O7 | 唯一 closer；0 半批；0 重复 effect |
| 压缩 | S6/S7 | 3 | O2/O3/O8 | 不完整 boundary 不用；P0 digest |
| 工作区 | S1-S5 | 3 | O4/O8 | quarantine；不自动合并 |
| M2 | H1-H5 | 15/30 | H | `not_observable` 判失败；不写 live |

- 组内每个点继承该行的 scenario/reps/oracle/gate；如果某个点不适用，必须在 registry 标 BLOCKED/N/A 并写 owner 与理由。F3/F4/F5/F8/F9 由 store/CAS/WAL 组的 `TornWrite`/`FsyncError`/`Enospc`/`Eio` 动作覆盖；只在 D0/模拟存储模型或 D2S 硬件档开 gate，D1 不声称真实掉电。

## 8. 测试矩阵

### 8.1 R2：M1.5 recovery gate（60 runs）

4 个 failpoint × 5 个 scenario × 3 reps = 60。每个 (failpoint, scenario) 必须有 expected outcome；不能用 per-failpoint 单一期望覆盖所有场景。

Scenario pool（全部 fixture 化，provider=fixture、model=fixture；每个 scenario 都包含 workspace 写与 CAS artifact，以便 FP-07/FP-09 适用）：

| ID | 流程 | 关键路径 |
|---|---|---|
| S1 | model → read-only tool → model | 只读工具、无 external effect |
| S2 | model → effectful idempotent tool → model | 幂等 effect、key/receipt |
| S3 | model → effectful tool → retry → model | retry、budget、result_unknown |
| S4 | model → tool → budget reservation → model | budget reserve/settle/unaccounted |
| S5 | model → artifact/CAS → workspace temp/rename → model | CAS、workspace、manifest |

| FP | S1 | S2 | S3 | S4 | S5 |
|---|---|---|---|---|---|
| FP-01 | `interrupted_before_dispatch`，无 dispatch，新 Attempt | 同 S1 | 同 S1 + budget reservation 不 settle | 同 S1 + reservation 释放/不 settle | 同 S1 + workspace 不动 |
| FP-02 | `model_result_unknown`，usage unaccounted | 同 S1 | 同 S1 + retry 禁止 | 同 S1 + budget unaccounted | 同 S1 + cassette/workspace 不推进 |
| FP-03 | `attempt_interrupted`，`step/requeued`，external_effect=0 | 同 S1 | 同 S1 + retry 不自动 | 同 S1 + reservation 释放 | 同 S1 + workspace 不动 |
| FP-04 | `result_unknown → reconcile(NotApplied) → retry allowed`（只读） | `result_unknown → reconcile; retry only if NotApplied` | 同 S2 + budget unaccounted | `result_unknown; budget unaccounted; no retry` | `result_unknown; workspace quarantine; no auto merge` |

- 每格 3 reps，但 reps 必须变化 seed/crash ordinal/interleaving/timing；如果 3 次完全相同，只报 n=1。
- 每格至少一个 negative control；`external_effect_count=0` 只适用于 FP-03；FP-04 的 effect marker 必须按 scenario 判定，不能一刀切。
- Gate：每格 3/3 到 expected outcome，或按预注册的 per-cell 阈值；任一 `unrecoverable_corruption`、`duplicate_effect`、`silent_false_complete` 即该格失败。聚合 ≥14/15 只在 cell 独立且分母正确时使用。

### 8.1.1 R2-R：resume 内部崩溃附加矩阵（45 runs）

`resume.before_commit`、`resume.after_closer_before_commit`、`recovery.after_lease_acquire` 三个点 × S1-S5 × 3 reps = 45。每个 run 在恢复过程中再注入一次 crash（两连崩），专门测 ResumeRun 幂等性；与 R2 60 分开统计，不混入。

| Failpoint | Scenario | Reps | Runs | 期望 |
|---|---|---|---:|---|
| `resume.before_commit` | S1-S5 | 3 | 15 | 事务回滚或重新恢复；无半批；旧 Attempt 不被改写 |
| `resume.after_closer_before_commit` | S1-S5 | 3 | 15 | 旧 Attempt 恰好一个 terminal closer；重试不重复 closer |
| `recovery.after_lease_acquire` | S1-S5 | 3 | 15 | 旧 recovery lease 在新 generation 后 `StaleLease`；无双 holder |

- Gate：每个 Attempt 恰好一个 terminal closer；0 半批；0 重复副作用；0 双 holder。失败即 R2-R 失败，不因 R2 60 通过而豁免。

### 8.2 R5：M1.x-R 9 点扩展（135 runs）

9 个 failpoint × 5 个 scenario 变体 × 3 reps = 135。为避免 FP-07/FP-09 分母不足，S1-S5 都包含 CAS 与 workspace 写；FP-05/FP-06 使用 S6/S7 作为 S1-S5 的 compaction-enabled 变体，不另减场景。

| FP | Scenario 变体 | 每点 runs | 期望 |
|---|---|---|---|
| FP-01 | S1-S5 | 15 | 同 R2 |
| FP-02 | S1-S5 | 15 | 同 R2 |
| FP-03 | S1-S5 | 15 | 同 R2 |
| FP-04 | S1-S5 | 15 | 同 R2，按 cell 期望 |
| FP-05 | S6×5 | 15 | start 无 end，回退 raw log |
| FP-06 | S7×5 | 15 | 不完整 boundary 不用，orphan lock |
| FP-07 | S1-S5 | 15 | orphan CAS，无 dangling |
| FP-08 | S1-S5（lease 路径） | 15 | StaleLease，无双 holder |
| FP-09 | S1-S5（workspace 路径） | 15 | quarantine，不自动合并 |

- 另有 M1.x-R 的 20 条任务 clean/forced gate：20 clean + 20 forced，≥18/20 终态，0 duplicate；这与 R5 135 分开统计，不混算。
- B0/B1 用 fixture 负例（no P0 carry、naive requeue、auto-retry）作否定控制，不混入 135。
- 每点 15 的统计不是 15 次独立试验；reps 必须变化维度。若 15 次完全相同，只报 n=1。

### 8.3 MIG：迁移 gate（40 runs）

M1 规格是单事务 DDL/backfill/ledger/meta/checkpoint；因此 MIG-02/03 的期望是事务回滚，不是“ledger 已提交、meta 旧版”。如果未来改成分段事务，必须先写 ADR 再改期望。

| ID | 位置 | reps | 期望 |
|---|---|---:|---|
| MIG-01 | `after_backup` | 10 | DB 仍 v1；journal 可恢复；fingerprint 不变；可重跑 migrate |
| MIG-02 | `after_ddl`（事务未提交） | 10 | 事务回滚；DB 仍 v1；无 ledger row；无半 v2；重跑幂等 |
| MIG-03 | `before_meta_bump`（事务未提交） | 10 | 同 MIG-02；不得打开为 v2 |
| MIG-04 | `after_meta_bump`（commit 后、finalize 前） | 10 | DB=v2 + ledger；open/doctor finalize 幂等；fingerprint 一致；不重跑 DDL |

- Gate：每点 10/10 可恢复，0 数据丢失，0 半 v2，fingerprint exact；增加 half-migration 负例。
- 另有 fresh→v2 与 v1→v2 fingerprint 相等、3 份 v1 golden 逐字节、`SchemaTooNew`/`SchemaUpgradeRequired`；不计入 40。

### 8.4 H：M2 observe-only（约 90 runs）

| ID | 注入 | runs | 期望 |
|---|---|---:|---|
| H1 | Adapter 流式帧中途 kill | 5 sessions × 3 = 15 | `trace.gap`、在途请求 result_unknown、无合成 tool_result、Kernel 链 verify |
| H2 | 审批在途 kill | 15 | `approval/cancelled`、无自动 allow、headless `ApprovalUnavailable` 退 4 |
| H3 | install apply/rollback crash | 15 | `install.recover`、residuals 登记、不写 claimed/verified |
| H4 | stdout 半帧/非 JSON | 15 | `stdout_violation`、拒绝部分事件、parser 不崩 |
| H5 | canary 正/负 nonce | 5 × 2 × 3 = 30 | 正 nonce 回显；负 canary deny；只能 claimed |

- H1 的谓词级暂停只允许在 `orsi-adapter-fixture`/trace proxy 的可控流上做；对 live host 只能 proxy 观察帧后 kill，记 frame boundary 并标 `not_observable`，不声称 live adapter 的谓词级崩溃点。
- H2 的 approval 对象在 M2；M1.5 不碰 approval。H3/H5 的 install/canary 也不进 M1。
- 总计 90；host 内部不注入，任何 `not_observable` 记 gate fail，不合成 boundary。

### 8.5 覆盖率、统计与成本

- `failpoint_site_coverage` = 实际命中并执行的注册 site / 该 tier 全部 applicable site；分母来自全局 registry，不是每档自选子集；未运行条目、BLOCKED、N/A 必须列出并带 owner。
- `oracle_coverage` = 该档 required oracle 已执行 / required，100%；`event/edge coverage` = registry 中全部合法 edge 至少跑一次且全部非法 edge 被拒；`denial_code_coverage` 100%；`oracle_mutation_coverage` ≥6/6。
- 覆盖率不足、failpoint 未命中、capability 缺失都记 INVALID/BLOCKED，不记 PASS。run 数不能替代覆盖。
- 统计：15 reps 只作描述性；10/10 的单侧 95% 下界约 74%，14/15 约 72%，15/15 约 82%；真实失败率 1% 时仍以约 86% 概率看到 15/15。矩阵只报每点分子/分母、hard violation、最小反例；不写 reliability、MTTF、统计显著或“已验证无 bug”。
- 成本（planning estimate，仓库无实测）：D1 单 run 约 1-5 秒；60 runs 约 3-10 分钟；135 runs 约 8-25 分钟；MIG 40 约 2-8 分钟；H 90 约 5-15 分钟。CI：PR smoke ≤10 分钟；nightly 60+15+40 ≤30 分钟；release 135+40+15+20+20 加 mutants ≤90 分钟；weekly soak 500-1000 ≤6 小时。超预算记 INCOMPLETE，不算 skip。
- 预算 gate 用 `terminal_open_reserved=0`（只统计仍处 `reserved` 的 reservation）；`unaccounted` 单独报告，不算 open，不写 0。`open_reservation_after_terminal=0` 这种旧写法必须改成前者，否则合法 unaccounted 会被误判。
- 不可证明边界（每档显式列 N/A）：真实掉电、硬件 torn sector、fsync 谎报、FS journal 顺序、宿主/provider/OS 内部、exactly-once 外部副作用、liveness、性能、Byzantine、模型内部状态。Gate 不得把这些折进 PASS。

## 9. ORSI 映射与里程碑

### 9.1 层与改动归属

- **M0 / orsi-core（现状）**：事件链 `append_guarded`、4 表投影、CAS、doctor、状态机、adapter；161 项测试 2026-11-05 复跑通过；无 failpoint、无 witness、无 19 表、无 Attempt。M0 的 future/unknown 接受测试与 6 表 `REQUIRED_TABLES` 是 M1 必须反锁的契约。
- **M1.0**：`version.rs`/`migrate.rs`/`event_registry.rs`/`lock.rs`/`checkpoint.rs`、`migrations/`、event v2、19 表、`state_digest_v2`、`orsi-verify`；存储 failpoint 站点全部放这里（store.append/initialize、cas.put、wal.checkpoint、migrate）；O1/O3/O9；MIG-01..04 ×10；把 4 表 digest、6 表 `REQUIRED_TABLES`、未知事件接受全部改掉。
- **M1.1-M1.4**：Plan/Attempt、scheduler、budget/lease、Model fixture、Tool fixture/supervisor；HarnessEnv 加 fixture/cassette 加 negative controls；O5/O6/O7 先以纯函数或单进程可测。
- **M1.5**：M1 规格里程碑；R2 是它的 recovery gate（60 + R2-R 45）；ResumeRun 单事务、call 级分类、`expected_head_seq`、recovery lease/fencing、budget/released 与 unaccounted 分离、tool reconcile；不碰 approval、compaction、rehydration；workspace 只做 temp+fsync+rename，不做 snapshot/rewind；FP-09 不在 M1.5。
- **M1.x-R**：M1 规格的 20 条长任务 gate（20 clean + 20 forced，≥18/20 终态）；R5 是它的 9 点扩展矩阵（135），两者分开统计。FP-05/06 compaction、FP-07 CAS、FP-08 clock、FP-09 workspace；A0 20 clean 加 A1 20 forced；shrinker；O2 独立 verifier 与 O8 完成语义必须已就绪。
- **M2/M2x**：H1-H5 observe-only；Adapter kill -9、`trace.gap`、`approval/cancelled`、`install.recover`、canary；fixture 最多 C0/C1；G-M9-C 是条件门，只有 M2-full 可称 live；四 PEP、Grant 消费、Verified sandbox 在 M2x；宿主内部不由 ORSI 注入。

### 9.2 里程碑

| 里程碑 | 周期 | 内容 | 退出 |
|---|---|---|---|
| MS0 | 2026-11-05 部分完成 | 161 项已复跑通过；cargo/rustc/SQLite/OS/FS/binary 指纹待记录；SQLite 版本未断言（`Cargo.toml` pin `rusqlite 0.32.1` bundled） | 161/161 通过；指纹与 SQLite 版本记录完成才算 MS0 全完成；否则不得进入 M1.0 |
| MS1 | 1-2 周 | 冻结 F1-F14、I1-I13、event registry、FailPointSpec、scenario DSL；修订 M1 的 40/40 为 R2 60、MIG-01..04 命名、M1.5-C1..C4 alias | 文档评审 + owner 签字；无代码行为变化 |
| MS2 | 2-3 周 | 最小 `orsi-harness`：D1 + HarnessEnv seam + feature-gated `fail_point!` + registry + 6 mutants；O1/O3/O5/O6/O7/O8 | registry 与源码 site 100% 匹配；6/6 mutants 被抓住；生产构建无 harness 符号 |
| MS3 | 3-4 周 | R2 60 + R2-R 45 runs + FP-01..04 + budget/lease/tool 闭合 + resume 内部崩溃（F13）；不碰 approval/compaction | R2 60 与 R2-R 45 每格 expected outcome；0 duplicate/silent_false_complete/unrecoverable；工件齐 |
| MS4 | 3-4 周 | R5 135 + FP-05..09 + M1.x-R 20 clean/forced + shrinker + A0/A1 40 | 每点 15 的分母由表推导；覆盖率 100%；A0 ≥18/20；failure 可最小化并可 replay |
| MS5 | 并行 2 周 | `orsi-verify` 独立实现（Rust 第二 crate 或 Python 第二实现）+ first-divergence + 3 份 golden | mutant 在独立实现与 core 的不同路径均被抓；不得与 core 共享 canonicalizer |
| MS6 | M1 exit 后 | M2 H1-H5 observe-only；Adapter kill、trace gap、approval cancelled、install recover、canary | 每 cell 有 trace 证据；`not_observable` 记失败；不得写 live 结论 |
| MS7 | 可选季度 | D0 进程内确定性 sim + 真实 FS/掉电硬件（dm-log-writes/FUSE）+ weekly soak 500-1000 | D1 稳定后才启动；只提升现实性，不改变 oracle；设备/预算 owner 批准 |

- 先做 MS2/MS3 的最小 harness；D0 模拟器、compaction、M2 H 表后置。D0 必须复用真实 executor 的语义，不能平行实现第二个 runtime。
- 包与文件：新增 `packages/orsi-harness`（dev-only）、`orsi-verify`、`orsi-runtime`、`orsi-model-fixture`、`orsi-tool-fixture`；改 `orsi-core`（feature seam、witness、`state_digest_v2`、registry）、`orsi-cli`（`--expect-head`、harness report）。
- 命名与 gate：R2 60 与 R5 135 分开；M1.x-R 20 条与 R5 135 分开；MIG-01..04 单独；H1-H5 单独。不得把 40/40、38/40 写成已冻结 gate。

## 10. 反模式、开放问题与证据缺口

### 10.1 避免

- 随机 kill -9 冒充 failpoint：没有 ID、谓词、SIGSTOP 确认和期望后缀，最后只能得到一个不可复现的时机，不能算 crash point。
- ack 后直接 SIGKILL、不等待 SIGSTOP：子进程可能已走过谓词并完成 commit；必须 `waitpid(WUNTRACED)` + 50ms 延迟负例。
- 用 40/135 的 run 数当覆盖率：没有注册 site、没有分母、没有 per-cell 命中，数字越大越像证明。
- 未注入写 0：把 `not_attempted` 记成 `not_occurred`，把 `not_observable` 记成 pass；gate 必须用五态 grade。
- 自证式 replay：`verify_projection_in` 和 `forged_replay` 用同一个 `apply_event`/`compute_event_hash`，系统性实现错误会在两条路径同时出现。
- 用 4 表 `state_digest` 冒充全状态等价；M1 需要 19 张 `PROJECTED_TABLES` 加版本加每表单行敏感。
- 没有 `AppendReceipt`/`head.witness` 就声称已提交事件不丢；SQLite 内部一致只证明前缀自洽，不证明外部持久。
- witness 写序/epoch 未定义：witness 在 commit 前写会领先 DB，在 commit 后写会和 DB 一起丢；必须有 ack_id/epoch 与外部 receipt journal。
- 把 `PRAGMA integrity_check` 或 SQLite 的 crash test 当成 ORSI 不变量；它只证明数据库结构，不证明业务完成、副作用与预算。
- 把 fsync 成功当持久；忽略 fsyncgate 与 `IOERR_FSYNC`，真实 OS 可能丢掉 buffered I/O 错误。
- 把 VFS `DropWrite`/`FsyncError` 当真实掉电：SIGKILL 后未 fsync 的脏页仍在 page cache；只能进模拟存储模型或标 `not_observable`。
- 照搬 FDB/TigerBeetle 的全系统确定性，却不把 clock/network/disk/PRNG 全部 stub；真实 SQLite/CAS/宿主会让同一 seed 不可复现。
- 混用 M1.5 的 4 点、R2 60、M1.x-R 20 条、R5 135、迁移 40、H 90；六套分子/分母/oracle 不同，合并成功率没有意义。
- 继续把 M1 的 40 次 fake crash 与 ≥38/40 写进 gate；这组数字从未定义 4 个点的身份，且被 long-horizon 明确要求废弃。
- 把 fixture 结果与 live 结果混算；M2 observe-only 被当成预防措施，fixture 被当真实宿主。
- 对 live host 声称谓词级暂停：ORSI 不能在 Adapter 内部注入 failpoint，只能 proxy 观察帧后 kill；H1 的谓词级只允许 fixture/trace proxy。
- `result_unknown` 后自动重试；把 per-class at-least-once 加 receipt/reconcile 说成 exactly-once 外部副作用。
- stale lock 自动接管；OS `flock` 是唯一 writer 权威，用户态 lock 只作 advisory；新进程在 flock 成功后才能写。
- 用 wall clock 排序或判断 lease 过期；`recorded_at` 进入 hash 又希望 D0 确定，必须固定 `recorded_at` 或使用 normalized event view。
- 只检查 acceptance 事件存在，不校验 evidence digest；写 Passed 但 evidence 缺失的 mutant 必须被 O8 抓住。
- CAS 引用只从 event refs 重建，漏掉 ReplayBundle/WorkspaceSnapshot/InstallLedger/backup/pin/legal hold/audit retain 的 roots。
- budget 用 `reserved = settled + released + open + unaccounted` 当恒等式；必须用 reservation 状态机与终态转移次数抓 double settle/release。
- 只按 `idempotency_key` 查 receipt，不建全局 `UNIQUE(idempotency_key)`/`UNIQUE(external_id)`；新 call_id 复用同 key 会漏。
- lease 用墙钟 `expires_at_ms`；必须有 `expires_at_mono` + boot_id，wall clock 只展示。
- 漏掉 WAL checkpoint 的 `before_flush`/`after_flush_before_sync`/`after_sync`；checkpoint 崩溃是独立状态。
- 迁移单事务却期望“ledger 已提交、meta 旧版”；单事务失败会回滚，期望必须是 DB 仍 v1、无 ledger、重跑幂等。
- 看到失败后改 oracle、缩 scenario 或挑 seed；flake 重跑不保留首败证据，等于把 gate 变成调参。
- 把通过测试说成无 bug、可靠性或统计显著；falsifier 不是证明，15 reps 也不是可靠性数据。
- 只写 run 数不写分母、注入次数、硬件 digest、binary hash 与 oracle report；结果无法复核。
- scope creep 到模型训练/评测质量、多智能体编排、形式化验证或性能基准；本 harness 只回答崩溃一致性与恢复合同。

### 10.2 开放问题

- M1.5 的 4 个点到底指哪四个？建议 alias 为 FP-01..FP-04；若 owner 不认，需要冻结 M1.5-C1..C4 并重写 40/40 口径。
- `resume.before_commit`/`resume.after_closer_before_commit`/`recovery.after_lease_acquire` 是否进 M1.5 R2，还是等 M1.5 后半？建议进 R2，否则 ResumeRun 幂等性没测。
- M1.5 是否包含 store.append/initialize/CAS 的存储崩溃点，还是只做 model/tool 的 commit window？这决定 M1.5 与 M1.0 的 gate 边界。
- `orsi-verify` 的独立性边界：Rust 第二 crate 还是 Python？如何避免与 core 共享 canonical JSON，从而只把同一错误复制一次？
- durability witness 放哪里：独立 `head.witness` 文件、meta 表、调用方 `expected_head`，还是三者组合？各自 fsync 语义与恢复路径不同。
- witness 的写序与 epoch：commit 后写 witness 会不会在 crash 时丢 witness？需要外部 receipt journal 还是 ack_id/epoch 链？
- SQLite 版本门槛：pin `>=3.51.3`、`==3.44.6`、`==3.50.7` 或核验 backport？bundled rusqlite 0.32.1 的 `SQLITE_VERSION_NUMBER` 尚未断言。
- 目标文件系统：macOS/APFS 与 Linux/ext4 哪个是 release gate？共享 CI 是否允许 fsync 稳定性测试？
- 真实掉电/torn sector 是否必须？若必须，dm-log-writes/FUSE 的设备与预算谁提供？若不必须，哪些结论只能标 `not_observable`。
- D0 能否用 in-memory SQLite 代表 file WAL 的 commit 语义？哪些不变量只在 D1 成立，哪些可以在 D0 声称 bit-identical？
- event vocabulary 冻结：`model/attempt_*` 还是 `model/call_*`？cassette key 是否去掉 `attempt_id`？两处冲突必须在写 harness 前裁决。
- M1.5 不碰 approval，M2 才做；approval 的 crash matrix 是否要等 M2，还是 M1.5 只留 observe-only 的 cancelled 事件？
- FP-05/06/09 依赖 compaction/workspace 对象；M1.x-R 之前是否全部标 BLOCKED，还是允许 fixture 空对象？空对象不得写成通过。
- 15 reps 的证据语言：只报 per-cell 分子/分母与 hard violation，还是允许 exact binomial 描述性区间？是否需要更多 reps 才能写可靠性？
- 宿主原生副作用是否进入 duplicate gate？建议不进，只记 observe-only；若 owner 要求进，必须有宿主 receipt 或外部对账。
- CI 预算与 runner：macOS 只 smoke、Linux release？weekly soak 的最大 run 数与最长墙钟是多少？
- fail-rs 依赖还是自研 `fail_point!`？生产构建如何保证零开销、零符号，且不误读环境变量？
- oracle blind spot 的 stop-ship 阈值：6 个 mutant 是否足够？是否还要 half-batch、wrong writer、stale epoch、wrong CAS digest、double settle、Passed 无 evidence 等 mutant？
- `recorded_at` 是否移出事件哈希或只在 D1 固定？如果保留，D0/D1 的 bit-identical 承诺要改成 normalized view。
- 迁移是否要从单事务改成分段事务？若改，必须写 ADR，并把 MIG-02/03 的期望从回滚改成半迁移恢复。
- M2 H1 的 live host 是否只允许 proxy 观察 kill？若是，`not_observable` 的比例如何进入 gate 报告？

### 10.3 证据缺口

- correction：2026-11-05 已用 `~/.cargo/bin/cargo test --workspace --offline` 复跑 161 项通过；cargo 1.99.1 / rustc 1.99.1 在 `~/.cargo/bin`，不在 PATH。仓库仍没有 CI 日志、测试报告或硬件 digest。
- not-found：没有 FailPoint、kill -9 harness、40 次崩溃矩阵、scenario DSL、run manifest、独立 verifier 或迁移 4 点故障注入实现。
- not-found：没有 `packages/orsi-runtime`、`orsi-model-fixture`、`orsi-tool-fixture`、`orsi-tool-supervisor`、`orsi-verify`、`orsi-trace`、`orsi-adapter-claude`。
- not-found：没有 `version.rs`、`migrate.rs`、`event_registry.rs`、`lock.rs`、`checkpoint.rs` 与 `migrations/`。
- not-found：没有 PlanV1/StepV1/Attempt/Workspace/Artifact/Tool/Model/Context 的 Rust 类型、表或投影。
- not-found：没有 `budget.rs`/`lease.rs`/`ToolRuntime`；M1 只有类型签名，没有表、投影或测试。
- not-found：没有 Clock/IdSource/Rng/Scheduler/IoPolicy seam；`EventDraft::new` 硬编码 UUIDv7 与 `Utc::now`，Kernel 命令路径内部调用。
- not-found：没有 `state_digest_v2` 与 19 张 `PROJECTED_TABLES`；当前 digest 只覆盖 4 表，`REQUIRED_TABLES` 只有 6 表。
- not-found：没有每次 append 的 durability witness 或 `expected_head`；I2 无法证明。
- not-found：没有 CAS 引用图/object_refs/orphan/dangling 统计；doctor 只逐对象 verify。
- not-found：没有 proptest/quickcheck 依赖；M1 的 7 类属性测试 0 实现。
- not-found：M1 的 4 个 fake crash 点从未枚举；40/40 与 R2 60/R5 135 无法换算。
- not-found：事件词表冲突未裁决：M1 用 `model/attempt_started`/`model/attempt_finished`，long-horizon 用 `model/call_dispatched`/`model/call_finished`/`model/call_result_unknown`；FP-02 的期望后缀在 M1 规格中不存在。
- not-found：cassette key 冲突未裁决：M1 含 `attempt_id`，long-horizon 明确不得含；没有跨 attempt 命中的测试。
- not-found：没有实测成本或性能；M1 的 25ms/2s/512MiB 等都是设计目标，不是结果。
- not-found：SQLite 版本未断言；storage 研究指出 bundled 3.46.0 落在 WAL-reset 竞态影响范围，修复在 3.51.3/3.44.6/3.50.7，仓库未断言 `SQLITE_VERSION_NUMBER`。
- not-found：真实掉电、torn sector、fsync 谎报未测；SQLite 官方 crash test 也是模拟崩溃且页面未描述 seed replay；fsyncgate 说明 OS 可能丢错误。
- not-found：宿主/provider 内部不可观测；M2 规定 fixture 最多 C0/C1，M2 只允许 Adapter 进程级 kill。
- not-found：M2 未实现；G-M9-C 是条件门，只有 M2-full 可称 live。
- vendor-claim：FDB 声称 nightly 数万次、约 1 万亿 CPU-hour、10:1；TigerBeetle 声称 1 分钟 VOPR 等于数天；SQLite 声称 51,445/50,362 cases 与 2.485 亿 soak；Antithesis 声称 fully deterministic。均无独立审计。
- paper-reported 边界：FDB 明确不覆盖性能/第三方/OS/FS 契约；TigerBeetle 排除 double fault 且 checker 不校验 WAL headers/prepares 与 superblock headers；Elle 忽略 predicate 且需 hand-verify；CrashMonkey/B3 只覆盖 ≤3 个操作。
- not-found：Antithesis 文档没有用户可设 seed/seed value/RNG 控制，thread pause/CPU modulation 事件不记录，平台闭源。
- correction：`docs.rs/failpoint` 返回 404；crates.io API 在本环境返回 403，不能据此断言“不存在”；`failpoints` 存在但未评估。fail-rs 只提供代码点注入，不含时间/网络/磁盘模拟。
- not-found：没有 negative control 或 mutation 结果；6 个 mutant 是否会全部被现有 oracle 抓住未验证。
- not-found：没有 M1.x-R 的 compaction/workspace 对象，FP-05/06/09 在 M1.5 无法执行，只能 BLOCKED。
- not-found：没有跨进程 writer.lock/lease/fencing 或旧二进制 epoch 的故障注入；现有并发测试只是同进程两线程。
- not-found：没有 WAL checkpoint 专项 failpoint；没有 acceptance evidence verifier；没有全局 key/external_id 唯一约束；没有 budget 状态机；没有 monotonic lease。

## 11. 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| FDB 确定性模拟、seed、失败模型、Buggify、限制 | [testing.rst](https://github.com/apple/foundationdb/blob/main/documentation/sphinx/source/testing.rst)、[FDB paper](https://www.foundationdb.org/files/fdb-paper.pdf)、`fdbserver.cpp:622,1674,2893-2901`、`SimulatorKillType.h:28-38`、`AsyncFileNonDurable.h:96-175`、`Buggify.h:36-96` | doc-confirmed + code-confirmed + paper-reported；规模为 vendor-claim |
| TigerBeetle VOPR 确定性、swarm、storage checker、限制 | [vopr.md](https://github.com/tigerbeetle/tigerbeetle/blob/main/docs/internals/vopr.md)、`vopr.zig:374-530`、`storage.zig:68-83,470-500`、`storage_checker.zig:1-20` | doc-confirmed + code-confirmed；加速比为 vendor-claim |
| Jepsen/Elle 黑盒故障与 history checker | [Jepsen README](https://github.com/jepsen-io/jepsen)、`nemesis.clj:190-206,482-558`、[Elle paper](https://arxiv.org/abs/2003.10554) | doc-confirmed + code-confirmed + paper-reported |
| Antithesis 闭源确定性、fault types、seed 缺口 | [Antithesis how it works](https://antithesis.com/docs/how_it_works/)、[fault types](https://antithesis.com/docs/fault_types/) | vendor-claim；seed/replay API 为 not-found |
| SQLite TCL/TH3 crash tests | [SQLite testing](https://www.sqlite.org/testing.html) | doc-confirmed + vendor-claim |
| PostgreSQL recovery TAP、fsyncgate | `postgres/src/test/recovery/README`、`013_crash_restart.pl:4-12`、[LWN 752063](https://lwn.net/Articles/752063/) | code-confirmed + doc-confirmed |
| 文件系统崩溃一致性（CrashMonkey/ACE/B3、ALICE/BOB、dm-log-writes） | [CrashMonkey](https://github.com/utsaslab/crashmonkey)、OSDI14 ACE、ALICE/BOB、[dm-log-writes](https://docs.kernel.org/admin-guide/device-mapper/log-writes.html) | paper-reported + doc-confirmed |
| proptest/quickcheck/loom/shuttle/madsim/turmoil/fail-rs | `proptest config.rs:26-178,429-433`、quickcheck README、loom README、shuttle `lib.rs:90-171`、madsim `runtime/mod.rs:47-56,205-207`、turmoil `builder.rs:56-58,192-205`、[fail-rs](https://github.com/rust-lang/fail-rs) | code-confirmed + doc-confirmed |
| M0 161 项通过、单事务 append、CAS、doctor | `packages/orsi-core/src/store.rs:224-318`、`event.rs:9-48`、`cas.rs:53-111`、`tests/`、`.agents/notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md:13-17`、本地 `cargo test --workspace --offline` 2026-11-05 | code-confirmed + 本地执行 |
| M1 规格的测试矩阵、40 次 fake crash、迁移 4 点、I/O 语义 | `.agents/plans/2026-11-03-m1-runtime-implementation.md:118-125,204-206,220-222,224-247,300-304,408-412,427-431,463-466,492,533,579-588` | ORSI plan |
| 长时程 FP-01..FP-09、R2 60、R5 135、M1.5/M1.x-R 命名 | `.agents/research/2026-11-05-long-horizon-continuation.md:328-342,406-422` | ORSI research |
| 存储 EventLogSnapshot/ProjectionCheckpoint、WAL-reset | `.agents/research/2026-11-02-storage-durability-lifecycle.md:58-64,101-126` | ORSI research |
| replay 分层、exactly-once 上限、外部 receipt 缺口 | `.agents/research/2026-11-02-recording-replay-determinism.md:53,93,165,198` | ORSI research |
| M2 observe-only、Adapter kill、fixture C0/C1、M2-full | `.agents/plans/2026-11-04-m2-host-eval-implementation.md:9-35,252-262,830-834,894` | ORSI plan |

## 12. 适用边界

- 本文是调研与候选设计，不是实现；`orsi-chaos`/`orsi-harness` 尚未存在，所有 failpoint、oracle、矩阵与 CI 档都是候选。
- M0 的 161 项已于 2026-11-05 本地复跑通过，但没有 CI 产物、硬件 digest 或测试报告；M1/M2 代码不存在。
- D0/D1 的确定性只在被建模的边界内成立；不模拟真实掉电、torn sector、fsync 谎报、FS journal、宿主/provider/OS 内部、模型内部状态。
- 所有 oracle 都是 falsifier；通过测试不等于无 bug、可靠性、liveness 或统计显著；15 reps 不是可靠性数据。
- M2 H1-H5 只做 observe-only；fixture 最多 C0/C1，不能替代 live 宿主；host-native effect 不能证明。
- 不承诺 exactly-once 外部副作用；per-class at-least-once + 幂等键 + receipt + 显式 reconcile + 重复检测是上限。
- 本文不改变 M1/M2/M3 的已冻结范围；R2 60、R5 135、MIG 40、H 90 的命名冻结与 M1 40/40 的替换需 owner 签字与 ADR。
- 外部实践只引用公开文档、论文与源码；vendor-claim 未被独立审计；参考项目只读，许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。