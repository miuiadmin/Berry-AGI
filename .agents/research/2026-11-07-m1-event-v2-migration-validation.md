# M1.0 事件 v2、schema v2 与崩溃一致性验证研究

Type: survey
Status: current
Updated: 2026-11-07

一句话说明：对 M1.0 的 ADR-1、ADR-2、ADR-3、ADR-7、ADR-12 做代码、规格与外部证据交叉验证；设计方向可以保留，但按现状不能签字，必须先修一批会导致 v1 兼容失败、迁移不可恢复或幂等失效的缺陷，并补齐 T0/T1 与完整 v2 DDL。

## 结论

M1.0 仍不可实现，原因不是代码尚未写，而是规格里存在会直接产生错误数据的矛盾：v1 哈希键集合没有冻结、迁移顺序把 journal 放在备份之前、旧写入者拒绝机制写反、checkpoint 间隔与后缀窗口冲突、批量幂等比较包含 `recorded_at` 且无内容摘要。这些问题在实现阶段才发现，代价是一次 schema 版本或一批已写事件。

对 26 条候选决策逐条复核后，结果是：1 条只需确认规格原意，17 条建议修改规格，8 条必须由 owner 决策；红队命中至少 18 条 high 级缺陷。M1.0 的最小闭合集是 T0 baseline/tag、3 份 v1 golden、独立 canonical 实现、3 份 v2 golden、完整 v2 DDL 与全部 ADR 文件；这些未完成前，任何「M1.0 可执行」或「v1 已逐字节冻结」的结论都不成立。

签字顺序不能按 ADR 编号逐个来。`envelope_version` 列、`0002` trigger、checkpoint 表字段、idempotency ledger 与迁移 journal 共用同一份 T6 DDL；先单独签 ADR-1 会把不兼容的表形状冻结进去。建议先完成 T0/T1 与 high 项修正，再签 ADR-2 加 ADR-12 的迁移/崩溃联合包，最后把 ADR-1、ADR-3、ADR-7 的字段与算法作为同一 DDL 契约一起签。

## 方法与证据边界

本研究由三路侦察、三路评审、综合、红队与修订组成：侦察覆盖 M0 代码事实、M1 规格条文、本地研究与 `参考项目/` 只读实现；评审分别检查 v1/v2 哈希兼容、SQLite 迁移与崩溃一致性、checkpoint 与批量幂等；红队逐条攻击可实现性与测试可观测性。

证据分三级：代码事实（`packages/` 的 file:line）、规格条文（M1 规格与就绪报告的 file:line）、外部文档（SQLite 官方文档与既有研究）。评审自算的哈希向量只作候选，不能替代 T0 baseline 二进制导出的 v1 golden；真实掉电、fsync 谎报、NFS 与 SQLite 3.46.0 的 WAL-reset 竞态没有在本机实测，相关结论标为外部证据。

本文是验证研究，不修改 M1 规格，也不签署任何 ADR；下文所有「建议」都是待 owner 决策的草案。

## 关键缺陷

### v1 哈希键集合没有冻结

M0 的 v1 哈希不是对 `payload_json` 字节做 sha256，而是对 11 键 map 的 canonical JSON 做域分隔 sha256：`seq`、`event_id`、`event_type`、`actor`、`task_id`、`run_id`、`attempt_id`、`step_id`、`payload`、`prev_hash`、`recorded_at`。四个可选 id 为 `None` 时键完全缺席，不是写 `null`；空串保留为键值；`payload` 使用解析后的 `Value`；`recorded_at` 是不透明字符串，不做时间归一。实现见 `packages/orsi-core/src/event.rs:12-43`，canonical 规则见 `packages/orsi-core/src/canonical.rs:18-59`。

M1 规格只写「v1 分支独立函数、逐字段复刻 M0」，没有冻结键集合。共享 `EventDraft` 新增 `envelope_version`、`principal`、`origin`、`trace_id`、`plan_id` 后，如果 v1 分支复用同一 map 构造，新字段会泄漏进旧哈希；把 `None` 写成 `null`、把空串归一成 `None`、或直接哈希 `payload_json` 字节，都会让旧日志不可验证。

现有 `packages/orsi-core/tests/chain_tamper.rs:57-104` 的 11 个用例缺 `event_id`、`event_type`、`attempt_id`，测试名「every envelope field is hash covered」与实际覆盖不符。T1 必须用 T0 baseline 未改动二进制导出 3 份 v1 JSONL 与 `expected.json`，同时冻结 `canonical_utf8_b64` 与 `hash_input_utf8_b64`；v1 验证只读，永不重算落库。

### v2 信封的固定形状与字段矩阵不完整

v2 需要固定键集合，不能只按 family 写通配规则。M1 的 `EventDraft` 增量列表列了 `envelope_version`、`principal`、`origin`、`trace_id`、`plan_id`、`payload`，没有把 `proposal_id` 与 `payload_version` 放进去，但同一段又说 `proposal_id` 从 payload 提升到信封；`EventTypeMeta` 只有 `event_type`、`family`、`payload_version`、`min_envelope`、`effect`、`scope`，没有机器可读的 required/forbidden 字段。实现只能按 family 猜，registry 无法在写入前拒绝缺字段或多字段。

`run/plan_bound` 是明确的反例。M1 规定 Plan 只激活、step 在 `run/plan_bound` 同批物化，但字段矩阵只为 `run/created` 写了 `task_id` 与 `run_id`，没有给 `run/plan_bound` 单独规定 `plan_id`；若实现按 run 家族处理，`plan_id` 会缺失，无法投影 `run_plan_bindings`。该事件必须单独一行：required `task_id`、`run_id`、`plan_id`，forbidden `attempt_id`、`step_id`、`proposal_id`。

budget 事件名也有漂移风险。M1 实际写入的是 `budget/reserved` 与 `budget/unaccounted`（M1 规格第 87、220 行）；如果 registry 按 scope 拼出 `budget/task_*`、`budget/run_*`、`budget/step_*`、`budget/day_*`，真实事件会被拒绝。字段矩阵必须按精确 `event_type` 冻结，task/day scope 若需要事件，单独命名并在 payload 里定义 scope，不把 scope 拼进事件名。

### 64 KiB 与 external payload 的口径

64 KiB 应按 `canonical_json(payload 逻辑 value)` 的 UTF-8 字节数计：65536 及以下内联，65537 及以上外置，超过 64 MiB 拒绝；信封字段、payload 标签与 envelope 开销都不计入。`PlanV1` 的 `plan/drafted` payload 必须就是 `PlanV1` 对象本身，不允许额外 wrapper；恰好 65536 字节仍内联；CAS 写副本是写穿镜像，不改变 inline/external 分类。测量函数必须与事件哈希使用同一 canonicalizer。

external 的数据库表示需要写死：`payload_json` 是 `NOT NULL`，external 时写精确 4 字节 `null` 作为占位，另写 `payload_state=external`、`payload_ref`、`payload_sha256`、`payload_size`、`payload_media_type`；v2 哈希覆盖序列化的 `PayloadRef`，不覆盖 CAS 字节，因此 Full 验证必须额外重算 CAS 字节的 sha256 与 size 并与 ref 比较，缺失或不等返回 `MissingContent` / `CorruptContent`。

inline 也有两类校验不能省：`payload_json` 必须逐字节等于 `canonical_json(payload value)`；`payload_sha256`、`payload_size`、`payload_media_type` 是派生列，Full 验证必须重算并与列比较。否则只改空白、键序或派生列不会让事件哈希失配。M1 规格第 114 行的 `payload_sha256 = sha256(canonical_json(payload))` 与 v2 的 `EventPayload` 联合体形状有歧义，ADR-1 必须显式 supersede 或改写。

CAS-first 的持久性还缺一层目录 fsync。`packages/orsi-core/src/cas.rs:90-108` 在 rename 后只 sync 分片目录，`cas.rs:253-280` 新建分片后没有 fsync CAS root；掉电可能丢失整个新建分片目录，导致已提交事件引用不到对象。external 写入顺序必须补 CAS root 与分片目录的 fsync，并加「CAS put 完成、事件提交前 kill」与「新建分片、目录 fsync 前 kill」两个注入点。

### 历史重放路径缺失

`packages/orsi-core/src/doctor.rs:147-154` 与 `packages/orsi-cli/src/cli.rs:520-523` 当前都通过 `replay.append(event.draft())` 重放。`EventStore::append` 永远重新分配 seq 与 hash（`store.rs:217-219`），因此 v2 代码无法正确重放 v1 事件；M1 之后 doctor/replay 会直接失败，或产生与存储不同的哈希。

需要新增 `append_historical` / `verify_replay`：只接受已存储的 `EventRecord`，按存储的 `envelope_version` 重算 hash，不分配 seq/hash；强制 `seq == head+1`、`prev_hash == head`，禁止在 v2 之后插入 v1。该入口必须是 `pub(crate)` / test-util，不是公开写路径。doctor、CLI `replay verify`、迁移备份验证都改走它；v1 行的原 13 列值与字节保持不变，0002 新增列中 `envelope_version=1`、`payload_state`/`payload_version` 为 `NULL`。

### 迁移顺序不可执行

M1 规格第 123 行要求「迁移前写 journal，记录 backup_sha256」，但 `backup_sha256` 在备份完成前不存在，顺序不可实现。第 123-125 行又把 `VACUUM INTO` 与单事务 DDL 写成连续步骤，却没有说明 `VACUUM INTO` 不能在 open transaction 内执行、目标必须不存在或为空、中断可能留下不完整文件。

`source_signature` 的采集时点也会自相矛盾。`wal_checkpoint(TRUNCATE)` 会把 WAL 页写回主库并截断 WAL，主库的 size/mtime 可能变化；如果在 checkpoint 之前采集签名，再在 DDL 事务内重验 size/mtime，每次迁移都会误判「源库已变」。签名必须移到 checkpoint 完成之后、`VACUUM INTO` 之前，并重验同一 post-checkpoint 签名。

建议冻结为以下顺序：stop-the-world 并取 writer/maintenance 锁；以读写连接打开，显式 `synchronous=FULL`，macOS 开 `fullfsync`；版本/全链/投影校验、event_type 分布扫描、`quick_check`；`wal_checkpoint(TRUNCATE)` 且要求 busy=0；采集 post-checkpoint source signature；`VACUUM INTO` 唯一 staging（目标不存在或为空、事务外）；fsync 备份文件与父目录并 rename 发布；在备份上跑 `integrity_check`、v1 链/投影、as_of 与签名比对；写 journal `backup_verified`（temp→fsync 文件→rename→fsync 父目录）；`BEGIN IMMEDIATE` 内重验签名，执行 0002 DDL/backfill/v2 投影重建/checkpoint/ledger/maintenance_state/meta bump/user_version，事务内校验后 COMMIT；journal `committed`→`finalized`，释放锁。

`quick_check` 只适合源库前置门，不校验 UNIQUE 与索引内容；备份验证应使用 `integrity_check`。首次 v1→v2 时数据库里没有 journal 表，journal 只能是 home 下的外部文件 `<home>/.orsi/migration-journal.json`（0600），不能等到 0002 之后。

### 旧写入者拒绝机制写反

如果 0002 写成 `ADD COLUMN envelope_version INTEGER NOT NULL DEFAULT 1`，再建一个只检查 `NEW.envelope_version IS NULL` 的 trigger，旧 M0 二进制的 13 列 `INSERT` 会因 DEFAULT 自动得到 1，trigger 永远不命中；`CHECK(envelope_version IN (1,2))` 还会主动接受 1。旧写入者仍然可以在 v2 之后写入 v1 行。

正确做法是：0002 先加可空 `envelope_version INTEGER`，不设 DEFAULT，显式回填已有行为 1；再建 `BEFORE INSERT` trigger，拒绝 `NEW.envelope_version IS NULL OR NEW.envelope_version <> 2`；新写路径显式写 2。测试必须执行真实的旧 13 列 `INSERT`，而不是只插 NULL。

旧二进制不认 `write.lock` / `maintenance_epoch`，已打开的旧连接不会被 epoch 拒绝；能拒绝它的是数据库 trigger 或约束。M1 规格第 473 行「old-binary 并发写被 maintenance epoch 拒绝」需要改成「被 trigger/约束拒绝」，并拆成四条独立断言：v1 库写打开返回 `SchemaUpgradeRequired`；v2 库写打开成功；v3 库返回 `SchemaTooNew`；迁移前已打开的旧连接 append 被拒且事件数不变。把门写成「迁移后新 open 返回 SchemaUpgradeRequired」会让所有已迁移库不可用。

### open 版本门与只读路径冲突

M1 规格第 122 行要求 `EventStore::open` 对旧版本返回 `SchemaUpgradeRequired`，但迁移必须读取并修改 v1 库，不能复用这个入口；`open_read_only` 也在 `store.rs:176` 调用 `validate_initialized`，如果版本门套在只读路径上，doctor/replay 连 v1 库都打不开，doctor 会把它归为 database unreadable，而不是 `migration_required`。备份验证对象也是 v1 库。

需要拆成三个入口：`open_write` 对 v1 返回 typed `SchemaUpgradeRequired`，对 v2 成功，对 v3 返回 `SchemaTooNew`；`open_read_only` 接受 v1/v2 并返回 `SchemaState`（v1=`migration_required`），doctor、replay verify、迁移备份验证都走它；`open_for_migration` 以读写方式打开，只设 pragma，不运行普通 validate/DDL，仅 `orsi migrate` 使用。

### fingerprint、STRICT 与 create 的冲突

`schema_fingerprint` 必须是逻辑 schema：表名、STRICT/WITHOUT ROWID、按 cid 排序的列、按名称排序的索引与索引列、外键、触发器、规范化 CHECK/约束表达式；排除 `sqlite_master.sql` 原文、所有行数据、control 表行与 volatile meta。`ALTER TABLE ADD COLUMN` 会改写存储 SQL，直接哈希 `sqlite_master.sql` 会让 fresh 与 upgraded 不等；`PRAGMA table_info` 不暴露 CHECK，不把 CHECK 纳入 fingerprint 就发现不了约束差异。

fresh 与 upgraded 必须走同一个 `0001→0002` runner，upgraded 补一条 adopted 的 0001 ledger 行；`create` 对已存在库不执行任何 DDL；0002 重跑幂等。M0 的 `store.rs:79-93` 对已有文件先 validate 再无条件 `initialize`，`store.rs:378-397` 的 initialize 非事务且用 `INSERT OR IGNORE`，与幂等 0001 冲突，必须改。

STRICT 也有范围冲突。M1 第 121 行规定 0002 只做 additive DDL，而 readiness 的 G0 要求「STRICT 全绿」。SQLite 的 STRICT 只在 `CREATE TABLE` 上声明，已有非 STRICT 表要转换必须新建表并复制；在 0002 内重建旧六表会破坏 fresh/upgraded 等价性与列顺序。v2 只应对新增 control/checkpoint/ledger 表启用 STRICT，旧六表保持非 STRICT，转换留 v3 的 12 步 shadow rebuild。

### restore 与备份单元

M1 第 124 行说「回滚只恢复到空 home」，第 573 行又说「只有 event_count 未增长才允许恢复到空 home」。空或不存在 home 没有当前 DB、没有 event_count；有当前 DB 的 home 又不是空 home，两套条件互斥，`RestoreWouldLoseEvents` 无法判定。

建议分两种明确模式：空或不存在 home 只验备份 sha256/integrity/链，无增长检查；已有 home 要求当前 event_count/head 等于备份 `as_of` 才允许覆盖，否则 `RestoreWouldLoseEvents`，旧 home 整体移到 `pre-restore-<ts>`，不删除。M1 不提供 `--force` 丢事件。

`VACUUM INTO` 只复制 SQLite 主库，不包含 CAS。恢复到空 home 后，所有 external payload 事件都会因 CAS 缺失而 `MissingContent`。备份单元必须定义成 `orsi.db + cas/ (+ config.json)`；若 M1 只备份 DB，restore 必须要求目标已有匹配 CAS 并逐 `payload_ref` 校验 sha256/size，否则 fail closed。恢复后重设 `journal_mode=WAL`、`synchronous=FULL`，写 `restore_ledger` 并 bump epoch。

### SQLite 版本

`Cargo.toml:18` pin `rusqlite 0.32.1` bundled，`Cargo.lock:377-379` 解析到 `libsqlite3-sys 0.30.1`，内置 SQLite 为 3.46.0。既有存储研究记录 WAL-reset 竞态影响 3.7.0 至 3.51.2，修复在 3.51.3，另有 3.44.6 与 3.50.7 backport；不能写「不低于 3.44.6」放行 3.45 至 3.51.2。详见 [存储与数据生命周期](2026-11-02-storage-durability-lifecycle.md) 第 54 行。

建议升级到 `>=3.51.3`，或精确允许 `==3.44.6` / `==3.50.7` 的已核验 backport，并在 CI 断言 `sqlite_version()` / `SQLITE_VERSION_NUMBER`；doctor 输出 `sqlite_version` 与 source id；home 位于 NFS/SMB 时拒绝启动。若 owner 选择保留 3.46.0，只能把 checkpoint 限制在 stop-the-world 的单连接，并记录残余风险，不得声称并发读下安全。

### checkpoint 语义与盲区

M1 的 `chain_checkpoints(seq,event_hash,event_count,projection_digest,projector_version,updated_at)` 把投影摘要与 projector 版本放进链证据；projector 升级会让整条链 checkpoint 失效。建议 chain 表只承载链证据：`seq` 主键、`event_hash`、`event_count`、`checkpoint_version`、`kind`、`prev_checkpoint_seq`、`prev_checkpoint_hash`、`checkpoint_hash`、`created_at`；projection 表唯一承载 `state_digest`、`projector_version`、`as_of_seq`、前序指针与自哈希。两表都只追加、不更新，并新增四个 meta 锚点。

无密钥自哈希只能检测非一致篡改或误删，不能检测整条 checkpoint 链的一致重写、回滚或整库替换；M1 没有 home 外单调锚点时，这些必须逐字写成不可检测，不能判 PASS。删除或修改最新 checkpoint 行后 append 可能静默回退；中间 checkpoint 行被改只有全量扫描可见。

间隔也有硬冲突：M1 同时定义 `CHAIN_CHECKPOINT_INTERVAL=256` 与 `APPEND_SUFFIX_WINDOW=64`，按 256 写 checkpoint 时正常后缀可达 255，超过 64 就会周期性失败。建议默认 64/64，或至少保证 window ≥ interval，并重测 3000 append p95 与 10k verify；后缀超限必须返回 `AppendSuffixTooLong`，禁止静默回退全链。

projection checkpoint 不能按现文声称可验证。当前 `projection::state_digest` 只计算四张投影表的全量摘要，没有 checkpoint 时点基态；无法只凭当前投影表验证 `seq>checkpoint` 的投影后缀。应把 projection checkpoint 定义为「全重放证明」：在 interval 边界、迁移、replay rebuild 时，在同一事务内用一次 O(n) verify 加 reset/apply_event 全重放并与在线 digest 比较，成功才写 checkpoint；失败则整个 append 回滚。两次 checkpoint 之间存在显式投影漂移窗口，由下一次 checkpoint、doctor/replay 或 `ORSI_STRICT_APPEND=1` 发现。`PROJECTION_CHECKPOINT_INTERVAL` 当前没有定义，必须在 `version.rs` 明确定义并被 DDL CHECK、stale 判定与测试共同引用。

STRICT 环境变量的解析也要收紧：核心库只暴露 `AppendPolicy`，不读环境变量；CLI 启动时只读一次 `ORSI_STRICT_APPEND`，未设置/空串/`0` 为默认 `{Checkpoint,Checkpoint}`，精确 `1` 为 `{Full,Full}`，其他值为 typed `InvalidConfiguration` 并退出 2。`backup`/`seal` 在 M1 没有命令，不能继续列为「强制 Full」。

schema 门也没有覆盖新对象。M0 的 `validate_initialized` 只检查 6 张表和 3 个 meta 键（`store.rs:599-643`），新增 checkpoint/ledger/maintenance_state/backup_catalog 与四个 meta 锚点后，缺表或坏锚点的库会通过 schema 检查，append 才报 raw SQLite 错误。`REQUIRED_TABLES`、meta 必需键、`schema_fingerprint` 与 doctor schema check 必须同源更新。

### 批量幂等

M1 的 `event_id = "cmd-" + sha256("orsi.cmd.v1" || idempotency_key || command_digest || role || ordinal)` 直接拼接字段，没有分隔与长度前缀，字段边界可以碰撞；`ordinal` 在另一处又写成 `index`，`execute_batch(Vec<Command>)` 重排或拆分后全部 id 改变。`Command` 当前只 derive `Debug/Clone/PartialEq/Eq`（`types.rs:308-309`），没有 `Serialize` 或 canonical 表示，无法计算 digest。

建议 preimage 改为显式 canonical map 加域分隔：`orsi.cmd.v1\n` + `{batch_schema_version, principal, idempotency_key, command_digest, role, ordinal, occurrence}`。`principal` 用完整身份（kind、id、delegated_by、delegation_grant_id），不能只用 id；`role` 用事件注册表的精确 `event_type`；`ordinal` 为 0-based；`occurrence` 表示同一 `command_digest` 在本批中第几次出现，取代位置型 `command_index`。批次定义为有序命令向量，拆分/合并视为不同批次，必须写进 ADR 并补负例。

`command_digest` 需要 `CommandCanonicalV1`：每个 `Command` 变体显式映射为固定 map，可选字段显式 null，不包含 `CommandContext`/principal/origin/trace_id/dry_run，域为 `orsi.command.v1`。`idempotency_key` 非空、长度 1..128、仅 ASCII 可见字符。

幂等的「内容一致」不能只比 `event_id` 或 `command_digest`。建议增加 `idempotency_digest`：对固定 canonical map 做域分隔 sha256，域为 `orsi.idem.v1`，排除 `seq`、`prev_hash`、`hash`、`recorded_at`，包含 `event_type`、`actor`、四个可选 id、`plan_id`、`proposal_id`、`envelope_version`、`payload_version`、`payload`（external 用 `ref{sha256,size,media_type}`）以及 command role/ordinal。`idempotency_ledger` 以完整 principal + idempotency_key 为主键，存 `batch_schema_version`、`batch_command_digest`（有序 command_digest 列表的 canonical sha256）、`event_ids_json`、`event_digests_json`、`first_seq`、`last_seq`、`batch_size`、`created_at`，并与事件、meta、checkpoint 在同一 `IMMEDIATE` 事务写入。

当前 `store.rs:242` 先 build，再在 `store.rs:244-267` 查重；`kernel.rs:41-45` 的 build 闭包先做 `entity_status` 与 validate，因此第二次 `CreateTask` 会在到达幂等分支前返回 `AlreadyExists`。必须改成 idempotency-first：`BEGIN IMMEDIATE` → 按 `AppendPolicy` 验证链 → 通过 ledger/确定性 plan 派生全部 `event_id` 并查存在性；全部存在且 digest 一致直接返回 stored events（`appended=false`，不执行 build/validate/apply，不写 checkpoint）；部分存在返回 `BatchPartialExists`，零写入；全部不存在才 validate/build/insert/apply/checkpoint/meta/ledger/commit。空批次返回 `Ok(empty)`，超过 `MAX_BATCH_EVENTS`（建议 256）返回 `BatchTooLarge`。

`recorded_at` 是事件哈希的一部分，`store.rs:259-266` 的幂等比较也包含它；同一 key 跨进程重试会因 `recorded_at` 不同得到 `EventIdConflict`。这是幂等失效的直接原因，必须用排除 `recorded_at` 的 `idempotency_digest` 比较，并对同 key 同命令不同时间重试写测试。

第三写路径也要裁决。`append_event` 若保持公开且不带 idempotency context，budget/context 的 Reserve/Settle/Release/RecordContextSnapshot 重试会重复 reservation/snapshot；建议收为 `pub(crate)`/test-util，或强制带 principal/key/command_digest。无 key 的 UUIDv7 路径只允许非副作用/只读，不得用于 budget/context；并发同 key 由 `BEGIN IMMEDIATE` 串行化，等待超过 busy_timeout 返回 `WriterBusy`，不是 `EventIdConflict`。

### 崩溃矩阵

M1 第 412、492、533 行仍写「40/40 安全」与「≥38/40 自动终态」，但第 412 行同时承认 4 个崩溃点尚未枚举；readiness 已把矩阵拆成 MIG 40、R2 60、R2-R 45、R5 135、M1.x-R 20 clean + 20 forced，并明确不得把旧的 40/40 当已冻结 gate。两个「40」数值相同但矩阵与 oracle 完全不同：MIG 是迁移门，旧 40/40 是恢复门，不能混算。

MIG-01..04 需要精确谓词：MIG-01 在 journal 已 fsync 且 `state=backup_verified`、`BEGIN IMMEDIATE` 之前；MIG-02 在事务内 DDL/backfill 已执行、未 COMMIT；MIG-03 在事务内 ledger/checkpoint 已写、meta bump 之前；MIG-04 在 COMMIT 成功、finalize 之前。每点 10/10，rep 必须变化事务语句序号、crash ordinal、WAL 帧数、源事件数 0/1/3/1000 与备份大小；10 次完全相同只能报 n=1。`failpoint` 必须 ack→SIGSTOP→waitpid(WUNTRACED) 确认→SIGKILL，随机 `kill -9` 不算。

迁移还有多个持久边界不在 4 点内：`VACUUM INTO` 完成但未验证、备份已验证但 journal 未写、finalize 子步、finalize 后 config 同步前。建议注册 MIG-01a/01b/04a/04b，或逐条写 owner 签字的 N/A 理由与 orphan staging 清理规则。

R2 的矩阵是 FP-01..04 × S1..S5 = 20 个 cell，每 cell 3 reps，共 60；研究里「≥14/15」的分母与 20 个 cell 不一致，必须废止。每 cell 要有 expected typed outcome 与至少一个 negative control；任一 `unrecoverable_corruption`、`duplicate_effect`、`silent_false_complete` 即该 cell 失败，不因总数通过而豁免。

R2-R 是 3 个 resume 点 × S1..S5 × 3 reps = 45，三个点已在 [确定性故障注入研究](2026-11-05-deterministic-fault-injection.md) 命名，缺的是逐格 expected typed outcome、两连崩语义与 negative control。FP-02 的事件词表冲突仍未裁决：M1 用 `model/attempt_started`/`model/attempt_finished`，研究期望 `model/call_result_unknown`，M1 规格没有该事件；必须新增事件或改写期望。该冲突已在既有研究登记，本轮确认它仍阻塞 R2 60。

## ADR 建议摘要

下表把 26 条候选决策压缩成可签字项。状态 `spec-decided` 表示规格已定、只需确认；`change` 表示研究建议修改规格；`owner` 表示存在真实取舍，必须由 owner 决定。

| # | ADR | 主题 | 建议 | 状态 |
|---|---|---|---|---|
| 1 | ADR-1 | v1 冻结 | 独立 11 键函数；None 省略、空串保留；payload 走 Value；recorded_at 不归一；golden 由 baseline 导出 | spec-decided |
| 2 | ADR-1 | v2 固定形状 | 固定键集合；可选显式 null；逐 event_type required/forbidden；run/plan_bound 必带 plan_id；budget 用真实事件名 | owner |
| 3 | ADR-1 | 64 KiB | 逻辑 payload 的 canonical UTF-8 字节；65536 含端点；>64 MiB 拒绝；PlanV1 无 wrapper；CAS 副本不改分类 | change |
| 4 | ADR-1 | 混合链 | v1 前缀加 v2 后缀；append_historical/verify_replay 只读；v2 后禁止 v1；doctor/replay 改走历史路径 | change |
| 5 | ADR-1 | external | EventPayload 权威；payload_json 占位 null 加 state/ref/sha/size/media；hash 覆盖 ref；Full 验 CAS 字节；CAS root fsync | change |
| 6 | ADR-2 | 迁移顺序 | lock→verify→checkpoint→signature→VACUUM INTO→verify backup→journal→txn→commit→finalize | change |
| 7 | ADR-2 | 旧写入者 | 可空无默认加回填 1 加 BEFORE INSERT 拒绝 NULL/<>2；真实 13 列 INSERT 测试 | change |
| 8 | ADR-2 | open 入口 | open_write/open_read_only/open_for_migration 分离；v1 只读 migration_required；v2 写成功；v3 too new | change |
| 9 | ADR-2 | fingerprint | 逻辑 schema；排除 sqlite_master.sql/行/volatile meta；含 CHECK；fresh/upgraded 同 runner | change |
| 10 | ADR-2 | restore | 空 home 与 existing-home 两模式；existing 比 as_of；无 --force；旧 home 移 pre-restore | owner |
| 11 | ADR-2 | STRICT | 0002 只新增表 STRICT；旧六表留 v3 shadow rebuild；G0 文案改 | change |
| 12 | ADR-2 | SQLite | 升级 >=3.51.3 或精确 backport；CI 断言；doctor 输出版本；拒绝 NFS | owner |
| 13 | ADR-2 | journal/DDL | journal 外部文件 0600；T6 一次冻结 schema_migrations/backup_catalog/maintenance_state/checkpoints/object_refs/idempotency_ledger | change |
| 14 | ADR-2 | schema 门 | REQUIRED_TABLES/meta 锚点/fingerprint/doctor 纳入新表与锚点；缺表/坏锚点负例 | change |
| 15 | ADR-3 | checkpoint 表 | chain 表只存链证据；projection 表存 digest；主键/prev/self-hash/meta 锚点；明确自哈希上限 | change |
| 16 | ADR-3 | 间隔 | 推荐 64/64；window>=interval；suffix 超限 typed error；禁止静默全链回退 | owner |
| 17 | ADR-3 | projection checkpoint | 定义为全重放证明；interval/stale/rebuild 规则；PROJECTION_CHECKPOINT_INTERVAL 明确定义 | owner |
| 18 | ADR-3 | STRICT env | core 只暴露 AppendPolicy；CLI 读一次；0/1/非法值语义；删除不存在的 backup/seal | change |
| 19 | ADR-7 | event_id | canonical map 加 domain；完整 principal；role=event_type；ordinal 0-based；occurrence 取代 index | owner |
| 20 | ADR-7 | ledger | 主键 principal+key；batch_command_digest 加 event_digests_json；同事务；缺失 fail closed | change |
| 21 | ADR-7 | 顺序 | idempotency-first；全部存在返回 no-op；部分存在 BatchPartialExists；空 Ok；max 256 | change |
| 22 | ADR-7 | 第三路径 | append_event 收为内部或带 idempotency context；无 key 副作用拒绝；并发 WriterBusy | owner |
| 23 | ADR-12 | 分母 | 废止 40/40 与 ≥38/40；MIG 40/R2 60/R2-R 45/R5 135/M1.x-R 20+20 独立 | change |
| 24 | ADR-12 | MIG 点 | 定义 MIG-01..04 精确谓词/期望；补 01a/01b/04a/04b 或 N/A；orphan 清理 | change |
| 25 | ADR-12 | R2 | 20 cell×3=60；每 cell expected 加 negative；禁止 15 分母；FP-02 词表二选一 | owner |
| 26 | ADR-12 | R2-R | 3 resume×S1-S5×3=45；逐格 expected；两连崩；独立统计 | change |

## 最小闭合集与签字顺序

第一层是不可由研究替代的基线：T0 把 untracked 的 `packages/`、`Cargo.toml`、`Cargo.lock`、`.cargo` 提交为 baseline commit 加 tag；T1 用未改动二进制导出 3 份 v1 JSONL 与 `expected.json`。没有这两项，v1 golden 只能是评审自算向量，构成循环证据，K1 无法执行。

第二层是文档与 DDL 修正：把 high 项写回 M1 规格；在 T6 一次冻结完整 v2 DDL，包括 events 新列、chain/projection checkpoints、schema_migrations、backup_catalog、maintenance_state、object_refs、idempotency_ledger 的逐列定义。T6 之后再补表只能升 v3 并重跑 G0/K2，不能修改已发布的 0002。

第三层才是签字。建议先签 ADR-2 加 ADR-12 的迁移/崩溃联合包，再签 ADR-1、ADR-3、ADR-7 的信封/checkpoint/幂等联合包。理由是三组共享同一份 DDL 与同一批测试：`envelope_version` 列、0002 trigger、checkpoint 表字段、idempotency ledger 与 journal 状态机不能分开冻结；先签 ADR-1 的方案层会把不兼容的表形状写成既成事实。

## 验证矩阵

完整矩阵共 35 项，按主题压缩如下。每项都是 gate，缺证据记 `NOT_RUN`，不能记 PASS。

| ID | 断言 |
|---|---|
| T01 | 3 份 v1 golden 由 T0 baseline 二进制导出；canonical/hash_input/hash 逐字节相等 |
| T02 | v1 逐字段篡改，含 event_id/event_type/attempt_id；正确 seq 返回 ChainBroken |
| T03 | v1 四个可选 id 的 NULL/空串/非空，payload 的 null/空串/对象；键集合与 hash 固定 |
| T04 | v2 固定键集合与 EventPayload 形状；删除/省略/改标签失败 |
| T05 | v2 字段矩阵；run/plan_bound 带 plan_id 通过、缺失失败；budget 真实事件名正例 |
| T06 | 64 KiB 边界 65535/65536/65537；PlanV1 恰好 65536 仍 inline；64 MiB+1 拒绝 |
| T07 | external 替换 CAS 字节后 composite verify 失败；删除 CAS 返回 MissingContent |
| T08 | v2 inline 字节 canonical；单独篡改 payload_sha256/size/media_type 被发现 |
| T09 | CAS 新建 shard、put 完成、事件提交前三个注入点；fsync 顺序与无 dangling ref |
| T10 | v1/v2 混合链 verify/replay/rebuild；v2 后插 v1 拒绝；append_historical 非公开 |
| T11 | MIG-01..04 各 10/10；MIG-02/03 无 v2 表/新列/ledger；MIG-04 finalize 幂等 |
| T12 | MIG-01a/01b/04a/04b 或 N/A；orphan staging/备份清理 |
| T13 | 真实旧 13 列 INSERT 被 trigger 拒；v1 写打开 typed error；v2 成功；v3 too new |
| T14 | fresh/upgraded 逻辑 fingerprint 相等；CHECK 差异负例；create-existing 不跑 DDL；0002 幂等 |
| T15 | restore 空/非空两模式；增长返回 RestoreWouldLoseEvents；CAS 缺失 MissingContent；restore_ledger |
| T16 | 只有 allowlist 新表 STRICT；旧六表列/类型/约束不变；0002 无旧表重建 |
| T17 | SQLite 版本断言；doctor 输出 sqlite_version/source_id；NFS/SMB 拒绝 |
| T18 | REQUIRED_TABLES 含全部 control 表；四个 checkpoint meta 锚点缺失/坏值 doctor 失败 |
| T19 | checkpoint 两表 DDL；genesis 行；删 latest/改 prev/改锚点被拒；整链重写记为不可检测 |
| T20 | suffix 1..window 通过，window+1 返回 AppendSuffixTooLong；无静默全链回退 |
| T21 | projection checkpoint 每次写入前全重放；stale/版本不符 fail closed；漂移窗口有测试 |
| T22 | STRICT 环境变量三态；doctor/replay/migrate 一次 verify 加一次重放；10k≤2s |
| T23 | event_id 稳定；重排命令 id 不变；occurrence 区分同 digest；principal 完整身份 |
| T24 | ledger 含 batch/event digest；recorded_at 不同重试为 no-op；缺事件 fail closed |
| T25 | 重复 CreateTask 为 appended=false；部分存在零写入；第 k 条失败全回滚；空 Ok；超限 BatchTooLarge |
| T26 | 两进程同 key 恰好一批；busy timeout 返回 WriterBusy；不泄漏 raw sqlite/unique |
| T27 | append_event 若公开必须带 idempotency context；无 key 副作用拒绝；budget/context 有稳定 key |
| T28 | ledger 或 batch 列的恢复扫描 0/N；若加列则 v2 golden 重生成并覆盖哈希 |
| T29 | G0/G5/K5 不再出现 40/40 或 ≥38/40；各矩阵独立 run manifest；未跑记 NOT_RUN |
| T30 | R2 20 cell×3=60；每 cell expected 加 negative；禁止 15 分母；FP-02 词表可表达 |
| T31 | R2-R 3 点×S1-S5×3=45；逐格 expected；两连崩；一个 terminal closer/0 半批/0 重复 |
| T32 | failpoint ack→SIGSTOP→waitpid→SIGKILL；未命中/漂移记 INVALID；not_observable 不记 PASS |
| T33 | 备份 staging 为空/不存在；sha256/as_of/head 匹配；备份与升级后 integrity_check；签名时点 |
| T34 | release、median 5、硬件 digest；3000 append p95≤25ms；10k verify≤2s；checkpoint≥5× |
| T35 | T0/T1/独立 canonical/T6 DDL/五份 ADR 全部存在；缺一不得进入实现 |

## Owner 决策清单

| 决策 | 选项与建议 | 阻塞 |
|---|---|---|
| SQLite 版本 | 升级 `>=3.51.3`，或精确允许 3.44.6/3.50.7；保留 3.46.0 只接受 stop-the-world 单连接 | T6/G0 |
| 备份单元 | `orsi.db + cas/ (+ config.json)`；只备份 DB 时 restore 必须逐 ref 验 CAS | T6/T15 |
| restore 模式 | 空 home 与 existing-home 两模式；M1 不提供 `--force` | T6/T15 |
| STRICT 范围 | 0002 只新增表 STRICT；旧六表留 v3 shadow rebuild | G0 |
| checkpoint 间隔 | 推荐 64/64；若选 256，window 必须 ≥256 并重测性能 | T7/G0 |
| projection checkpoint | 全重放证明加漂移窗口；或默认 Full 并放弃 25ms 目标 | T7/G7 |
| 回滚/整库替换检测 | M1 无外部锚点时明确不可检测；若要检测，扩展 home 布局或签名 | ADR-3 |
| append_event | 收为内部；或公开但强制 idempotency context | T10/T14 |
| 无 key 副作用 | 全部拒绝；或提供显式非幂等 API 并文档化不可重试 | T14 |
| batch 元数据 | 默认用 idempotency_ledger；若加 batch_id/ordinal 列，v2 golden 重生成 | T6/T10 |
| R2/R2-R 词表 | FP-02 新增 `model/call_result_unknown` 或改写期望；逐格 expected 冻结 | T20/T21 |
| ORSI-CANON-1 | M1 事件链继续用 `orsi.event.v1`/`orsi.event.v2`；M2 的 CANON-1 是否另立 scope | ADR-1/ADR-10 |

## 对现有文档的影响

M1 规格需要修改的段落集中在：第 3.2 节的事件字段与固定形状、第 3.3 节的 payload/CAS、第 3.4 节的迁移顺序与 journal、第 3.6 节的 checkpoint、第 4.2 节的批量幂等、第 7.2 节的测试文件、第 8.2 节的 K5、第 9 节的部分开放问题。本文不直接改规格；修改应与 ADR 签字同批进行，并在 M1 规格上更新版本或加 supersede 条款。

就绪报告需要改两处：G0 的「STRICT 全绿」改为「新增表 STRICT 全绿，旧六表保持原 schema」；ADR 表把 ADR-1/2/3/7/12 的 `blocking, missing` 保持到签字完成，不能因为本文存在就改成已解决。

M0 实现笔记的「事件哈希、单事务 append 不可回退」需要限定：v1 哈希分支不可回退，但 v2 新增第二哈希域；默认 append 从全链加全投影降级为 checkpoint 加后缀，是显式保证降级，不能再用「append 成功即全链未篡改」表述。该限定应与 ADR-3 同批写入。

M2 规格的 ORSI-CANON-1 与 M1 的 `orsi.event.v2` 存在 scope 冲突：M2 文档说 CANON-1 在 M2 才冻结且事件链继续用 `orsi.event.v1`，M1 却新增 `orsi.event.v2`。这需要 ADR-1 或 scope-change note 明确两者关系，不能同时声称。

## 相关

- [M1 Runtime 实施规格](../plans/2026-11-03-m1-runtime-implementation.md)
- [M1 实施就绪报告](../plans/2026-11-06-m1-implementation-readiness.md)
- [M2 外部宿主与评测实施规格](../plans/2026-11-04-m2-host-eval-implementation.md)
- [M0 内核实现决策](../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)
- [orsi-core 总体设计](../plans/orsi-core/design.md)
- [存储与数据生命周期](2026-11-02-storage-durability-lifecycle.md)
- [确定性故障注入与崩溃一致性](2026-11-05-deterministic-fault-injection.md)
- [记录与重放](2026-11-02-recording-replay-determinism.md)
