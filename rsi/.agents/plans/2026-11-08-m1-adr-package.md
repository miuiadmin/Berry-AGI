# M1.0 ADR 包：事件 v2、迁移、checkpoint 与批量幂等

Type: spec
Status: draft
Updated: 2026-11-08

一句话说明：把 [M1.0 事件与迁移验证研究](../research/2026-11-07-m1-event-v2-migration-validation.md) 的 26 条建议收敛为 ADR-1/2/3/7/12 的可签文本；本包尚未签署，签前不得作为实现依据。

## 使用方式

每份 ADR 的「Decision」是拟签正文；「Evidence」只指向研究文档与代码位置，不复制证据。签字动作是 owner 在 §签署记录 填日期、结论与保留意见；五份 ADR 全部签完后，本文件 `Status` 改 `active`，并按同批修改 M1 规格。

未决项列在 §Owner 决策。未决项未闭合的 ADR 不得签；签了也只能作为 `draft` 实现依据，不得对外声称 v2 已冻结。

本包不替代 [M1 Runtime 实施规格](2026-11-03-m1-runtime-implementation.md)；规格是目标契约，本包只裁决其中被研究判定为矛盾或缺失的部分。冲突时以本包签字文本为准，并在同批回写规格。

## ADR-1 事件信封 v1/v2 与 payload

状态：待签。

### Context

v1 哈希必须逐字节兼容，v2 需要新增信封字段与 external payload；两者共用事件链。M1 规格只写「v1 分支独立函数」，没有冻结键集合；`EventDraft` 新增字段、`None`/`null` 语义、payload 序列化形状都没有写死。external payload 的数据库表示、CAS 完整性与历史重放路径也缺失。

### Decision

**D1 v1 冻结。** 新增 `V1EnvelopeView` 与 `compute_v1_event_hash`，只接受 11 个键：`seq`、`event_id`、`event_type`、`actor`、`task_id`、`run_id`、`attempt_id`、`step_id`、`payload`、`prev_hash`、`recorded_at`。四个可选 id 为 `None` 时键完全缺席，空串保留为键值；`payload` 使用解析后的 `Value` 做 canonical，不是 `payload_json` 字节；`recorded_at` 作为不透明字符串，不做时间归一。v1 验证只读，永不重算落库；v1 分支不复用 v2 的 `EventDraft`/`Event` 构造。

**D2 v2 固定形状。** v2 冻结固定键集合：`seq`、`event_id`、`event_type`、`envelope_version`、`actor`、`principal`、`origin`、`trace_id`、`task_id`、`run_id`、`attempt_id`、`step_id`、`plan_id`、`proposal_id`、`payload_version`、`payload`、`prev_hash`、`recorded_at`。可选字段显式写 `null`，不省略。`EventPayload` 的序列化形状必须逐字节冻结；inline 为逻辑 value，external 为 `PayloadRef{state,sha256,size,media_type}`。字段矩阵按精确 `event_type` 冻结，不使用 family 通配；`run/plan_bound` 必须带 `plan_id`；budget 事件使用 M1 实际名称 `budget/reserved` 与 `budget/unaccounted`，不得按 scope 拼事件名。

**D3 payload 上限。** 64 KiB 按 `canonical_json(payload 逻辑 value)` 的 UTF-8 字节数计：65536 及以下内联，65537 及以上外置，超过 64 MiB 返回 `ContentTooLarge`。信封字段、payload 标签与 envelope 开销不计入。`PlanV1` 的 `plan/drafted` payload 就是 `PlanV1` 对象本身，不允许 wrapper；恰好 65536 字节仍内联；CAS 写副本是写穿镜像，不改变 inline/external 分类。测量函数与事件哈希使用同一 canonicalizer。

**D4 混合链与历史重放。** 允许 v1 前缀后接 v2，`envelope_version` 沿 seq 非降；v2 之后再出现 v1 视为降级并拒绝。新增 `append_historical`/`verify_replay`：只接受已存储的 `EventRecord`，按存储版本重算 hash，不分配 seq/hash；强制 `seq == head+1`、`prev_hash == head`；收为 `pub(crate)`/test-util，不是公开写路径。doctor、CLI `replay verify`、迁移备份验证都改走它。

**D5 external 表示与完整性。** `EventPayload` 是唯一权威，数据库列只做投影。external 时 `payload_json` 写精确 4 字节 `null`，另写 `payload_state=external`、`payload_ref`、`payload_sha256`、`payload_size`、`payload_media_type`；v2 哈希覆盖序列化的 `PayloadRef`，不覆盖 CAS 字节。Full 验证必须重算 CAS 字节的 sha256/size 并与 ref 比较，缺失返回 `MissingContent`，不等返回 `CorruptContent`。inline 时 `payload_json` 必须逐字节等于 `canonical_json(value)`，Full 验证必须重算派生列并与库中值比较。CAS 写入补 CAS root 与分片目录 fsync；CAS put 完成而事件未提交允许 orphan，事件已提交而 CAS 缺失 fail closed。

### Consequences

v1 golden 必须由 T0 baseline 二进制导出，评审自算向量不能作为证据。v2 固定键集合一旦签署，后续增删字段只能升 `envelope_version`；v2 golden 必须由独立 canonical 实现生成。external payload 的 CAS 字节替换只能由 composite verify 发现，备份与恢复必须同时覆盖 CAS。

### Gates

T01-T10。最低通过条件是：3 份 v1 golden 的 `canonical_utf8_b64`、`hash_input_utf8_b64`、`hash` 逐字节相等；v1 逐字段篡改全部 `ChainBroken`；v2 固定形状、字段矩阵、64 KiB 边界、external composite、inline 派生列、CAS 持久性、混合链与历史重放全部通过。

### Evidence

- [M1.0 事件与迁移验证研究](../research/2026-11-07-m1-event-v2-migration-validation.md) 的「v1 哈希键集合」「v2 信封」「64 KiB 与 external payload」「历史重放路径」节。
- M0 哈希实现：`packages/orsi-core/src/event.rs:9-43`；canonical：`packages/orsi-core/src/canonical.rs:18-59`。
- M1 规格：第 3.2、3.3 节。

## ADR-2 schema v2 迁移

状态：待签。

### Context

迁移是用户数据上的一次性写操作。现有规格把 journal 放在备份之前、没有固定 source signature 时点、没有定义旧写入者拒绝机制，也没有把 journal、checkpoint、ledger 与 maintenance_state 的 DDL 一次冻结。任何一步半途失败都可能留下不可恢复的 v1/v2 混合状态。

### Decision

**D1 迁移顺序。** 冻结为：stop-the-world 并取 writer/maintenance 锁；以读写连接打开，显式 `synchronous=FULL`，macOS 开 `fullfsync`；版本/全链/投影校验、event_type 分布扫描、`quick_check`；`wal_checkpoint(TRUNCATE)` 且要求 busy=0；采集 post-checkpoint source signature；`VACUUM INTO` 唯一 staging（目标不存在或为空、事务外）；fsync 备份文件与父目录并 rename 发布；在备份上跑 `integrity_check`、v1 链/投影、as_of 与签名比对；写 journal `backup_verified`；`BEGIN IMMEDIATE` 内重验同一 post-checkpoint 签名，执行 0002 DDL/backfill/v2 投影重建/checkpoint/ledger/maintenance_state/meta bump/user_version，事务内校验后 COMMIT；journal `committed` 后 `finalized`，释放锁。

**D2 journal 物理形态。** 首次 v1→v2 时数据库里没有 journal 表，journal 只能是 `<home>/.orsi/migration-journal.json`（0600），写入顺序为 temp→fsync 文件→rename→fsync 父目录。字段至少含 from/to、backup_id、backup_sha256、expected fingerprint、epoch、pid、state；state 至少 `backup_verified`/`committed`/`finalized`，未知状态 fail closed。启动时按 journal 与 ledger 对账，DB+ledger 永远优先。

**D3 source signature。** 签名必须在 `wal_checkpoint(TRUNCATE)` 完成之后、`VACUUM INTO` 之前采集；含 event_count、head_hash、schema_version 与 dev/ino/size/mtime。不得在 checkpoint 之前采集再跨 checkpoint 重验 size/mtime，否则主库变化会自失效。

**D4 旧写入者拒绝。** 0002 先加可空 `envelope_version INTEGER`，不设 DEFAULT，显式回填已有行为 1；再建 `BEFORE INSERT` trigger，拒绝 `NEW.envelope_version IS NULL OR NEW.envelope_version <> 2`；新写路径显式写 2。不得使用 `NOT NULL DEFAULT 1` 配合只查 `IS NULL` 的 trigger，也不得只靠 `CHECK(1,2)`。旧二进制已打开的连接由 trigger/约束拒绝，不承诺 epoch 拒绝。

**D5 open 入口。** 拆成 `open_write`、`open_read_only`、`open_for_migration`。`open_write` 对 v1 返回 typed `SchemaUpgradeRequired`、对 v2 成功、对 v3 返回 `SchemaTooNew`；`open_read_only` 接受 v1/v2 并返回 `SchemaState`（v1=`migration_required`），doctor、replay verify、备份验证走它；`open_for_migration` 以读写方式打开，只设 pragma，不运行普通 validate/DDL，仅 `orsi migrate` 使用。

**D6 fingerprint。** 采用逻辑 schema：表名、STRICT/WITHOUT ROWID、按 cid 排序的列、按名称排序的索引与索引列、外键、触发器、规范化 CHECK/约束表达式；排除 `sqlite_master.sql` 原文、所有行数据、control 表行与 volatile meta。fresh 与 upgraded 走同一个 `0001→0002` runner，upgraded 补 adopted 的 0001 ledger 行；`create` 对已存在库不执行 DDL；0002 重跑幂等。

**D7 STRICT 范围。** v2 只对新增 control/checkpoint/ledger 表启用 STRICT；M0 六张旧表保持非 STRICT。旧表转 STRICT 留 v3 的 12 步 shadow rebuild，并单独做 fresh/upgraded 等价性与 fingerprint 门。G0 的「STRICT 全绿」改为「新增表 STRICT 全绿，旧表 schema 与列顺序不变」。

**D8 restore 与备份单元。** 分两种模式：空或不存在 home 只验备份 sha256/integrity/链，无增长检查；已有 home 要求当前 event_count/head 等于备份 `as_of` 才允许覆盖，否则 `RestoreWouldLoseEvents`，旧 home 整体移到 `pre-restore-<ts>`，不删除。M1 不提供 `--force`。备份单元定义为 `orsi.db + cas/ (+ config.json)`；只备份 DB 时，restore 必须逐 `payload_ref` 验证目标 CAS 存在且 sha256/size 匹配，否则 `MissingContent` fail closed。恢复后重设 `journal_mode=WAL`、`synchronous=FULL`，写 `restore_ledger` 并 bump epoch。

**D9 SQLite 版本。** 升级到 `>=3.51.3`，或精确允许 `==3.44.6` / `==3.50.7` 的已核验 backport；CI 断言 `sqlite_version()` / `SQLITE_VERSION_NUMBER`；doctor 输出 `sqlite_version` 与 source id；home 位于 NFS/SMB 时拒绝启动。保留 3.46.0 只接受 stop-the-world 单连接，并记录残余风险。

### Consequences

顺序、签名、journal 与 transaction 边界一旦签署，迁移实现不能自行调整。`VACUUM INTO` 中断、真实掉电与 fsync 谎报在 D1 不可观测，只能记为 `not_observable`。备份单元与 restore 是否允许丢事件是 owner 决策，见 §Owner 决策。

### Gates

T11-T18、T33。最低通过条件是：MIG-01..04 各 10/10；fresh/upgraded fingerprint 相等；0002 幂等；真实旧 13 列 INSERT 被拒；v1 只读 `migration_required`、v2 写打开成功、v3 `SchemaTooNew`；restore 两模式与 CAS 校验通过。

### Evidence

- [M1.0 事件与迁移验证研究](../research/2026-11-07-m1-event-v2-migration-validation.md) 的「迁移顺序不可执行」「旧写入者拒绝机制写反」「open 版本门」「fingerprint、STRICT 与 create」「restore 与备份单元」「SQLite 版本」节。
- [存储与数据生命周期](../research/2026-11-02-storage-durability-lifecycle.md) 第 54、93、115 行。
- M1 规格第 3.4 节。

## ADR-3 append 与 projection checkpoint

状态：待签。

### Context

M1 默认把 append 从全链加全投影降级为 checkpoint 加后缀，但没有冻结 checkpoint 字段、间隔、projection checkpoint 语义与保证边界。现有 `CHAIN_CHECKPOINT_INTERVAL=256` 与 `APPEND_SUFFIX_WINDOW=64` 并存会让正常后缀超过窗口；projection checkpoint 也没有可验证的基态。

### Decision

**D1 表字段。** `chain_checkpoints` 只承载链证据：`seq` 主键、`event_hash`、`event_count`、`checkpoint_version`、`kind`、`prev_checkpoint_seq`、`prev_checkpoint_hash`、`checkpoint_hash`、`created_at`；删除 `projection_digest` 与 `updated_at`。`projection_checkpoints` 唯一承载 `state_digest`：`as_of_seq` 主键、`event_hash`、`state_digest`、`projector_version`、`checkpoint_version`、`kind`、前序指针、`checkpoint_hash`、`created_at`。两表只追加、不更新，并新增四个 meta 锚点。`checkpoint_hash` 用域分隔的 canonical JSON 加 SHA-256。

**D2 间隔与后缀。** 默认 `CHAIN_CHECKPOINT_INTERVAL=64`、`APPEND_SUFFIX_WINDOW=64`；若 owner 选 256，window 必须大于等于 interval，并重测 3000 append p95 与 10k verify。append 快速路径取最后事件与 meta head/count 比对，验证最近 checkpoint 及其直接前序、checkpoint 绑定事件、`cp.seq+1..head` 的后缀 seq/prev/hash；后缀超过窗口返回 `AppendSuffixTooLong`，禁止静默全链回退。checkpoint 与事件在同一 `IMMEDIATE` 事务内，事件插入与 apply 之后、meta 更新之前写入；空库写 genesis checkpoint 或从 seq 1 全链验证。

**D3 projection checkpoint。** 定义为「全重放证明」而不是 cache：在 interval 边界、迁移、replay rebuild 时，在同一事务内用一次 O(n) verify 加 reset/apply_event 全重放并与在线 digest 比较，成功才写 checkpoint；失败则整个 append 回滚并返回 `ProjectionMismatch`。`projection:Checkpoint` 只校验 checkpoint 存在、`projector_version` 匹配、`as_of_seq<=head` 且 `head-as_of_seq<=interval`，否则 `ProjectionCheckpointStale`。两次 checkpoint 之间存在显式投影漂移窗口，由下一次 checkpoint、doctor/replay 或 `ORSI_STRICT_APPEND=1` 发现。`PROJECTION_CHECKPOINT_INTERVAL` 必须在 `version.rs` 定义并被 DDL CHECK、stale 判定与测试共同引用。

**D4 STRICT 开关。** 核心库只暴露 `AppendPolicy`，不读环境变量；CLI 启动时只读一次 `ORSI_STRICT_APPEND`：未设置/空串/`0` 为默认 `{Checkpoint,Checkpoint}`，精确 `1` 为 `{Full,Full}`，其他值为 typed `InvalidConfiguration` 并退出 2。`open_write`、doctor、replay verify、replay rebuild、migrate 强制 Full；`backup`/`seal` 在 M1 没有命令，从强制列表删除。doctor/replay/migrate 的全链兜底必须一次 verify 加一次 reset/apply_event，禁止逐事件 `EventStore::append`。

**D5 保证声明。** ADR 正文必须逐字写明：默认 Checkpoint 下 append 成功仅表示 meta head/count、最近 checkpoint 及后缀通过，不表示 checkpoint 之前未篡改、不表示投影后缀与日志一致、不表示未发生回滚/截断/整库替换；无密钥哈希即使 Full 也不能检测从头一致重算的改写。checkpoint 自哈希只能检测非一致篡改或误删；整条 checkpoint 链一致重写、回滚、整库替换在没有 home 外单调锚点时不可检测，不得判 PASS。

**D6 schema 门。** `REQUIRED_TABLES` 包含 T6 冻结的全部 control 表；`chain_checkpoint_seq/hash`、`projection_checkpoint_seq/hash` 加入必需 meta 键；`schema_fingerprint` 覆盖这些表与约束；doctor schema check 报告缺失表、缺失锚点、坏锚点。补缺表、缺锚点、锚点与 checkpoint 行不一致三类负例。

### Consequences

默认路径牺牲即时全链检测换取性能，必须在文档与 CLI 输出中明确保证边界。若 owner 不接受投影漂移窗口，只能默认 `projection:Full`，并承认 3000 append p95≤25ms 目标不成立。checkpoint 表与 meta 锚点必须在 T6 一次冻结，G0 后补表只能升 v3。

### Gates

T19-T22。最低通过条件是：checkpoint 两表 DDL、genesis、删除/篡改/锚点负例通过；suffix window 边界正确；projection checkpoint 每次写入前全重放；STRICT 三态解析正确；10k doctor/replay 一次 verify 加一次重放≤2s。

### Evidence

- [M1.0 事件与迁移验证研究](../research/2026-11-07-m1-event-v2-migration-validation.md) 的「checkpoint 语义与盲区」节。
- M1 规格第 3.6 节；M1 就绪报告 T7、G0、K7。
- M0 全链与投影实现：`packages/orsi-core/src/store.rs:224-312`、`packages/orsi-core/src/projection.rs:259-271`。

## ADR-7 批量幂等与 event_id

状态：待签。

### Context

批量写入需要 all-or-none 与可重试幂等。现有事件哈希包含 `recorded_at`，幂等比较也包含它；event_id 直接拼接字段无分隔，principal 只用 id，位置型 index 会因重排改变 id；ledger 只存 command_digest 与 event_ids，无法证明内容一致。`append_event` 还是未定义幂等的第三写路径。

### Decision

**D1 event_id preimage。** `event_id = "cmd-" + sha256_hex("orsi.cmd.v1\n" + canonical_json({batch_schema_version:1, principal:完整 principal 对象(kind,id,delegated_by,delegation_grant_id), idempotency_key, command_digest, role, ordinal, occurrence}))`。`role` 使用事件注册表的精确 `event_type`；`ordinal` 为 0-based；`occurrence` 表示同一 `command_digest` 在本批中第几次出现，取代位置型 `command_index`。同一批内 event_id 必须唯一。批次定义为有序命令向量；拆分/合并视为不同批次，必须写进 ADR 并补负例。

**D2 command_digest。** 用 `CommandCanonicalV1`：每个 `Command` 变体显式映射为固定 map，可选字段显式 null，不包含 `CommandContext`/principal/origin/trace_id/dry_run，域为 `orsi.command.v1`。`idempotency_key` 非空、长度 1..128、仅 ASCII 可见字符。

**D3 idempotency_digest 与 ledger。** `idempotency_digest` 对固定 canonical map 做域分隔 SHA-256，域为 `orsi.idem.v1`，排除 `seq`、`prev_hash`、`hash`、`recorded_at`，包含 `event_type`、`actor`、四个可选 id、`plan_id`、`proposal_id`、`envelope_version`、`payload_version`、`payload`（external 用 `ref{sha256,size,media_type}`）以及 command role/ordinal。`idempotency_ledger` 以完整 principal + idempotency_key 为主键，存 `batch_schema_version`、`batch_command_digest`、`event_ids_json`、`event_digests_json`、`first_seq`、`last_seq`、`batch_size`、`created_at`，与事件、meta、checkpoint 在同一事务写入。重试比较 batch digest 与每个 event digest；缺行或事件缺失 fail closed；同 event_id 不同 digest 返回 `EventIdConflict`；同 key 不同 batch digest 返回 `IdempotencyKeyReused`。

**D4 idempotency-first 与批量语义。** `BEGIN IMMEDIATE` 后先按 `AppendPolicy` 验证链，再通过 ledger/确定性 plan 派生全部 event_id 并查存在性；全部存在且 digest 一致直接返回 stored events（`appended=false`，不执行 build/validate/apply，不写 checkpoint）；部分存在返回 `BatchPartialExists`，零写入；全部不存在才 validate/build/insert/apply/checkpoint/meta/ledger/commit。空批次返回 `Ok(empty)`，不开启事务；超过 `MAX_BATCH_EVENTS`（建议 256）返回 `BatchTooLarge`；任一条失败整批回滚。

**D5 第三写路径与无 key。** `append_event` 收为 `pub(crate)`/test-util，或公开但强制带 idempotency context；Runtime 所有写入只经 `execute_batch`/`append_batch_guarded`。budget/context 的 Reserve/Settle/Release/RecordContextSnapshot 必须有稳定 idempotency_key；无 key 的 UUIDv7 只允许非副作用/只读路径并文档化为不可重试。并发同 key 由 `BEGIN IMMEDIATE` 串行化，等待超过 busy_timeout 返回 `WriterBusy`，不是 `EventIdConflict`；SQLite UNIQUE 只在重读确认内容后映射，禁止 raw Sqlite 泄漏。

**D6 batch 元数据。** M1 以 `idempotency_ledger` 作为批次权威，不向 events 加 `batch_id`/`ordinal`；ADR 必须记录这是对研究 I11 的偏离，并加 ledger 扫描 0 或 N 的恢复测试。若 owner 要加 batch 列，必须进入 ADR-1 的 v2 哈希并在 T6 前重生成 golden。

### Consequences

`Command` 当前没有 `Serialize`/canonical 表示，需要新增并冻结版本。`recorded_at` 从幂等比较中排除后，事件哈希仍包含它；两者用途不同，不能混用。`append_event` 的公开性与 budget/context 写入路径是 owner 决策，见 §Owner 决策。

### Gates

T23-T28。最低通过条件是：同命令重试 100 次 event_id 相同；重排/拆分有明确语义；principal kind+id 不碰撞；ledger 含 batch/event digest；recorded_at 不同重试为 no-op；部分存在零写入；第 k 条失败全回滚；两进程同 key 恰好一批；append_event 与无 key 路径有明确裁决。

### Evidence

- [M1.0 事件与迁移验证研究](../research/2026-11-07-m1-event-v2-migration-validation.md) 的「批量幂等」节。
- M1 规格第 4.2 节；M0 append：`packages/orsi-core/src/store.rs:224-267`；Command 类型：`packages/orsi-core/src/types.rs:308-309`。

## ADR-12 崩溃矩阵

状态：待签。

### Context

M1 规格仍用「40/40 安全」与「≥38/40 自动终态」，但 4 个崩溃点未枚举；迁移、恢复、续跑是不同矩阵，不能混算。R2 的 15 分母与 20 个 cell 不一致，R2-R 的逐格预期未冻结，FP-02 的事件词表在 M1 registry 中不存在。

### Decision

**D1 分母。** 废止 M1 规格的 40/40 与 ≥38/40。冻结并分开统计：MIG 40（迁移 4×10）、R2 60（recovery 4×5×3）、R2-R 45（resume 内部崩溃 3×5×3）、R5 135、M1.x-R 20 clean + 20 forced。每套矩阵独立 run manifest，缺证据记 `NOT_RUN`；不得把 MIG 40 计入 R2 60，也不得把 R2 60 与 R2-R 45 合并聚合。

**D2 MIG 点。** MIG-01 在 journal 已 fsync 且 `state=backup_verified`、`BEGIN IMMEDIATE` 之前；MIG-02 在事务内 DDL/backfill 已执行、未 COMMIT；MIG-03 在事务内 ledger/checkpoint 已写、meta bump 之前；MIG-04 在 COMMIT 成功、finalize 之前。期望分别为：DB 仍 v1 且备份可重跑；事务回滚且无 v2 表/新列/ledger；同 MIG-02；DB=v2+ledger 并 roll-forward finalize。每点 10/10，rep 变化事务语句序号、crash ordinal、WAL 帧数、源事件数 0/1/3/1000、备份大小；10 次完全相同只报 n=1。另注册 MIG-01a（VACUUM INTO 完成但未验证）、MIG-01b（备份已验证但 journal 未写）、MIG-04a（finalize 中）、MIG-04b（finalize 后 config 同步前）为补充测试或 owner 签字的 N/A，并加 orphan staging/备份清理测试。

**D3 R2。** R2 固定为 FP-01..04 × S1..S5 = 20 个 cell，每 cell 3 reps，共 60；禁止 15 分母。每 cell 必须有 expected typed outcome 与至少一个 negative control；任一 `unrecoverable_corruption`、`duplicate_effect`、`silent_false_complete` 即该 cell 失败，不因总数通过而豁免。FP-02 的 expected suffix 必须能在冻结后的 registry 中表达：新增 `model/call_result_unknown` 或改写为基于 `model/attempt_finished` 的持久状态谓词，由 owner 二选一。

**D4 R2-R。** 3 个 resume 点（`resume.before_commit`、`resume.after_closer_before_commit`、`recovery.after_lease_acquire`）× S1..S5 × 3 reps = 45，独立统计。ADR 必须在 T20b 前冻结每格 expected typed outcome、两连崩语义与 negative control；断言每个 Attempt 恰好一个 terminal closer、0 半批、0 重复副作用、0 双 holder。

**D5 failpoint 协议。** ack→SIGSTOP→waitpid(WUNTRACED) 确认→SIGKILL；随机 kill -9 不算 failpoint。未命中、registry 漂移、未确认记 `INVALID`；`not_observable`/`not_attempted` 不得记 PASS；每格至少一个 negative control。真实掉电、fsync 谎报、硬件 torn sector 在 D1 不可观测，只能记 `not_observable` 或放入 D0/模拟存储模型。

### Consequences

矩阵分母与逐格 expected outcome 必须与 event registry 同步冻结；registry 变更会重开相关 cell。MIG 40 只证明迁移恢复合同，不证明真实掉电安全；R2 60 不证明能力提升，只证明恢复与副作用边界。

### Gates

T29-T32。最低通过条件是：G0/G5/K5 文本不再出现 40/40 或 ≥38/40；各矩阵独立 manifest；MIG-01..04 各 10/10；R2 20×3 与 R2-R 3×5×3 逐格通过；failpoint 协议与 INVALID 规则可审计。

### Evidence

- [M1.0 事件与迁移验证研究](../research/2026-11-07-m1-event-v2-migration-validation.md) 的「崩溃矩阵」节。
- [确定性故障注入与崩溃一致性](../research/2026-11-05-deterministic-fault-injection.md) 第 245、306-327、349-361 行。
- M1 规格第 7、8 节；M1 就绪报告 T0-T9、T20b、K5。

## Owner 决策

| ID | 决策 | 建议 | 阻塞 |
|---|---|---|---|
| O-1 | SQLite 版本 | 升级 `>=3.51.3`，或精确允许 3.44.6/3.50.7；保留 3.46.0 只接受 stop-the-world 单连接 | ADR-2 |
| O-2 | 备份单元 | `orsi.db + cas/ (+ config.json)`；只备份 DB 时 restore 逐 ref 验 CAS | ADR-2 |
| O-3 | restore 模式 | 空 home 与 existing-home 两模式；M1 不提供 `--force` | ADR-2 |
| O-4 | STRICT 范围 | 0002 只新增表 STRICT；旧六表留 v3 shadow rebuild | ADR-2 |
| O-5 | checkpoint 间隔 | 推荐 64/64；若选 256，window 必须 ≥256 并重测性能 | ADR-3 |
| O-6 | projection checkpoint | 全重放证明加漂移窗口；或默认 Full 并放弃 25ms 目标 | ADR-3 |
| O-7 | 回滚/整库替换检测 | M1 无外部锚点时明确不可检测；若要检测，扩展 home 布局或签名 | ADR-3 |
| O-8 | append_event | 收为内部；或公开但强制 idempotency context | ADR-7 |
| O-9 | 无 key 副作用 | 全部拒绝；或提供显式非幂等 API 并文档化不可重试 | ADR-7 |
| O-10 | batch 元数据 | 默认用 idempotency_ledger；若加 batch_id/ordinal 列，v2 golden 重生成 | ADR-7 |
| O-11 | R2/R2-R 词表 | FP-02 新增 `model/call_result_unknown` 或改写期望；逐格 expected 冻结 | ADR-12 |
| O-12 | ORSI-CANON-1 | M1 事件链继续用 `orsi.event.v1`/`orsi.event.v2`；M2 的 CANON-1 另立 scope | ADR-1 |

## 签署记录

| ADR | Owner | 日期 | 结论 | 保留意见 |
|---|---|---|---|---|
| ADR-1 |  |  |  |  |
| ADR-2 |  |  |  |  |
| ADR-3 |  |  |  |  |
| ADR-7 |  |  |  |  |
| ADR-12 |  |  |  |  |

## 对 M1 规格的修改清单

签字同批修改：第 3.2 节的事件固定形状与字段矩阵；第 3.3 节的 payload/CAS；第 3.4 节的迁移顺序、journal、open 门与 fingerprint；第 3.6 节的 checkpoint 字段、间隔、projection checkpoint 与 STRICT 开关；第 4.2 节的批量幂等；第 7.2 节的测试文件；第 8.2 节的 K5；第 9 节的相关开放问题。

同批修改 M1 就绪报告：G0 的「STRICT 全绿」改为「新增表 STRICT 全绿，旧六表保持原 schema」；ADR 表在签字完成前保持 `blocking, missing`，不得因为本包存在就改成已解决。

## 相关

- [M1.0 事件与迁移验证研究](../research/2026-11-07-m1-event-v2-migration-validation.md)
- [M1 Runtime 实施规格](2026-11-03-m1-runtime-implementation.md)
- [M1 实施就绪报告](2026-11-06-m1-implementation-readiness.md)
- [M0 内核实现决策](../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)
- [orsi-core 总体设计](orsi-core/design.md)
