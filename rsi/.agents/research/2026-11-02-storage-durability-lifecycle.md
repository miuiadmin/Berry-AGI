# 存储、持久化与数据生命周期：SQLite 迁移、事件归档、CAS GC、备份与加密

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对五个参考实现与 SQLite 官方文档，回答 ORSI Storage v0 的 schema 迁移、事件日志增长、快照与投影、CAS 布局与 GC、备份恢复、加密与运维故障应如何设计；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §12 已定义存储与并发：SQLite WAL 存事件、投影、索引、租约、审批与预算；内容寻址文件库存 artifact 与 asset；事件链 seq/prev_hash/hash，定期快照，重放从快照 + 事件恢复；lease + heartbeat，单写者事件日志，读投影可并发；崩溃恢复把未完成 attempt 标 interrupted，resume 从最近 checkpoint 继续；事件日志与资产可导出。M0 已实现 SQLite event/meta/投影、CAS、append_guarded 单事务、EventStore::snapshot、只读稳定副本、read-only doctor 与 replay；但没有 schema 迁移、事件归档、持久事件快照、CAS 引用与 GC、备份/恢复/导出、加密与容量治理。本轮只补四个问题：

- 子问题一：schema 与版本如何分轴，迁移如何执行、回滚、崩溃恢复，单写者与维护锁如何与多进程共存。
- 子问题二：事件表如何增长与归档，快照、checkpoint、投影重建与 retention 如何保持 hash 链可验证。
- 子问题三：CAS 如何布局、引用、GC、处理大对象与损坏，加密覆盖到哪一层。
- 子问题四：备份/恢复/PITR/导出如何做，磁盘满、fsync 失败、WAL/DB 损坏、半写与 split-brain 如何处理。

## 方法与来源

- 材料：`参考项目/` 中钉版的 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、RSIHub d655429、Harbor 0.25.0；ORSI M0 源码；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- DSH：读 session-format-status、persistence-changes、session-persistence-jsonl、session-projection、session-projection-cache、session-checkpoint-policy、storage-sqlite/json/domain、attachment-local、spill-local、workspace-changes、session-log-export、session-query-sqlite、docs/subsystems/persistence.md。
- Codex：读 `codex-rs/state`（migrations、runtime、model）、`rollout`（recorder、policy、list、reconstruction）、`history`、`rollout-trace`、`app-server` state/thread store/log DB、`core/src/session/rollout_reconstruction.rs`。
- Claude Code：读 `src/utils/sessionStorage.ts`、`sessionStoragePortable.ts`、`fileHistory.ts`、`toolResultStorage.ts`、`src/services/api/sessionIngress.ts`、`conversationRecovery.ts`、`queryHelpers.ts`、`plans.ts`、`useFileHistorySnapshotInit.ts`。
- RSIHub/Harbor：读 RSIHub `src/evolve/archive.py`、`candidate/package.py`、`candidate/snapshot.py`、`frozen/public_artifacts.py`、`library/_shared/artifacts.py`、`runtime/files.py`、`workspace.py`；Harbor `trial/artifact_handler.py`、`models/trial/artifact_manifest.py`、`storage/`、`db/`、`viewer/`、`tasks/client.py`、`environments/tar_transfer.py`、`trial/queue.py`、`trial/regrade.py`。
- 外部标准：SQLite WAL/backup/VACUUM/integrity_check/ALTER TABLE/PRAGMA、Litestream restore、SQLCipher design/API、NIST 800-57；官方文档，访问日期 2026-11-03。
- ORSI 现状：读 `packages/orsi-core/src/schema.rs`、`store.rs`、`cas.rs`、`doctor.rs`、`home.rs`、`error.rs`、`projection.rs`、`event.rs`、`packages/orsi-cli/src/cli.rs`、M0 note；核对 schema 版本、单事务 append、CAS 写入与只读副本。
- 编排：五个并行取证 Agent（DSH、Codex、Claude、RSIHub+Harbor、SQLite 标准）→ 四个分析镜头（schema/迁移、事件增长、CAS/GC/加密、备份/恢复）→ 综合 → 红队回读 locator/URL、找过度推断、遗漏故障模式与冲突。
- 纪律：只读；未运行宿主 CLI、未执行 SQLite 实验、未安装依赖；外部标准只引官方文档；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、doc-confirmed、doc-external、test-confirmed、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 边界：静态阅读，不做迁移、备份、恢复、加密或故障注入的实机实验；所有字段与阈值是候选。

## 结论

### 论点

M0 的存储骨架是正确的：Event log 是顺序与链完整性权威，CAS 是字节权威，投影可重建，append 在单事务内完成，doctor/replay 走只读稳定副本。但它只有 schema 1 的 exact-match gate，没有 migration ledger、事件归档、持久事件快照、CAS 引用与 GC、备份/恢复/导出、加密与容量治理；append 还在每次写入时做全链校验与全量投影重放，日志到十万级会先于磁盘耗尽而不可用。

参考实现给出的可借形状各不相同：DSH 用不可变 JSONL generation、header 版本、相邻迁移链、projection `{asOfSeq,values}` 与 attachment CAS，但没有删除 API、事件 hash 链或引用感知 GC；Codex 用 61 个 up-only sqlx migration、checksum、state DB 派生索引与 rollout JSONL，但把权威库损坏视为可重建；Claude 用 transcript 树与 100 个文件历史快照，但没有 seq/hash、备份或 fsync；RSIHub/Harbor 用 archive/result 目录与 per-file sha256，但没有 schema、retention 或互斥。五家都没有同时具备迁移、可验证归档、CAS GC、备份恢复与加密。

候选 Storage v0 的结论是：把「逻辑 Event log」定义为 SQLite hot rows + sealed segment files 两个表示，用 chain anchors 绑定；segment manifest 是该区间的权威字节描述，archive_segments 是控制记录；CAS 用 `cas/v1` 布局、对象 manifest、chunk 流式、object_refs/pin/tombstone 与 mark-sweep；版本拆五轴，迁移用 ledger + 迁移前可验证备份 + journal，不提供 down migration；EventLogSnapshot 只引用段与可选 projection checkpoint，不是日志副本；备份用 SQLite backup API/VACUUM INTO/sqlite3_rsync，PITR 以 `(seq,head_hash)` 为坐标；加密分层为 FDE、可选 SQLCipher、CAS/backup 文件级 AEAD；M1 默认 keep-all，只做手动 seal 与 dry-run GC，M2 再启用 retention、加密与跨机恢复演练。

### 关键发现

1. **DSH 的 JSONL 持久化最接近「不可变 generation」，但没有 hash 链、删除 API 或引用感知 GC。**（代码强制 + 文档声明）每个 Session 一个 append-only JSONL/Zstd，首条 header 带 version，seq 恒等于日志长度并从 0 连续，append 只接受连续批次；格式 0→4 用相邻迁移链，旧读者拒绝更高 version；projection 有 `{asOfSeq,values}` 与持久 cache，允许落后但绝不超前；character checkpoint 只在模型请求前、顶层工具 body 前、每个 agent/pre-step 前 flush，失败 fail-closed；attachment-local 是真 CAS（sha256 分片、hardlink、读校验），spill 有清理，workspace-changes 的 summary/diff 仍在 Host 临时目录；README 明确没有删除 API，reference-aware GC 被推迟（`packages/session/session-persistence-jsonl/README.md:167`、`src/format.ts:79-98,313-324`、`packages/session/session-projection/README.md:58,69,94`、`packages/session/session-checkpoint-policy/README.md:48,114-116`、`packages/attachment/attachment-local/src/store.ts`）。

2. **Codex 的 SQLite state 有 61 个 up-only migration、checksum 与派生索引，但权威日志仍是 rollout JSONL。**（代码强制）`state/migrations/` 有 0001 到 0060 的 sqlx migration，queue migrations 另有目录；rollout 是 per-thread JSONL，transient/persisted 策略、64 KiB 截断、ordinal 可选；state DB 是派生索引，`thread_history` 用 `(byte_offset, ordinal)` 水位并在同事务推进；诊断日志用 10 天/64 MiB、每 thread 10 MiB/1000 行；数据库损坏时 recovery 把库移走并重建，这只能用于派生库，不能用于 ORSI 的权威 events（`codex-rs/state/migrations/`、`codex-rs/state/src/runtime/logs_maintenance.rs:10-79`、`codex-rs/rollout/src/policy.rs`、`codex-rs/state/src/runtime/recovery.rs:96-119`）。

3. **Claude 的 transcript 是树，file history 是文件级快照，二者都不是可验证事件日志。**（代码强制）transcript 用 `uuid`/`parentUuid` 成树，progress 不入链，没有 seq/hash；file history 每用户消息、只覆盖 file-history 跟踪的已编辑文件，最多 100 个快照；tool result 大结果存 path-only sidecar，模型只看到 2 KB 预览；单条消息可 tombstone、文件可截断、可被远端日志覆盖；30 天按 mtime 删整文件，无备份、无 fsync（`src/utils/sessionStorage.ts:128-156,871-914,1596-1611`、`src/utils/fileHistory.ts:54,198-342`、`src/utils/toolResultStorage.ts:465-479`、`src/utils/sessionStoragePortable.ts`）。

4. **RSIHub/Harbor 的 artifact 存储是目录与 manifest，不是 CAS。**（代码强制）RSIHub candidate manifest 逐文件 path/size/sha256/executable 并计算 manifest digest，archive.jsonl 追加事件；Harbor `result.json` 普通 `write_text`，artifact manifest 只有 source/destination/type/status/service/exclude，没有 size/sha256，tar 上传无校验，JobLock 只比较配置身份、不持有 OS 锁，trial retry 用 `rmtree(ignore_errors=True)`。这些是「结果目录」而不是「持久化引擎」，不能作为 ORSI 存储模板（`RSIHub src/evolve/candidate/package.py:42-73`、`archive.py`；Harbor `trial/trial.py:660-667`、`models/trial/artifact_manifest.py:6-21`、`models/job/lock.py:266-288`、`trial/queue.py`、`environments/tar_transfer.py:69-109`）。

5. **M0 的 schema 是单一 exact gate，init 不是事务，append 是 O(n)，CAS 没有引用与 GC。**（代码强制）`meta.schema_version=1` 非 1 直接拒绝；`initialize` 先 `execute_batch` 再逐条插入 meta 默认值，没有显式事务，崩溃可能留下有表但无版本的库；append 每次 `verify_chain_in` 读全部事件、`verify_projection_in` 再读全部事件并内存重放，单次 O(n)、批量 O(n²)；`StoreSnapshot` 是内存视图、不落盘；CAS 的 put/get/verify 整对象读入内存，doctor 对每个对象 verify；migration ledger、archive、持久 snapshot、refs/GC、backup/restore/export、加密、lease/heartbeat 与 maintenance lock 在本轮 `packages/` 中均未找到实现证据（`schema.rs:4`、`store.rs:79-92,224-240,378-397,645-681`、`cas.rs:53-125,309-359`、`doctor.rs:179-190`、`Cargo.toml`）。

6. **SQLite WAL 不支持网络文件系统，且 M0 的 bundled 3.46.0 落在 WAL-reset 竞态影响范围。**（官方文档）WAL 的 wal-index 是共享内存，所有进程必须同一主机，WAL 在网络上不可用；WAL-reset bug 影响 3.7.0 至 3.51.2，修复在 3.51.3，另有 3.44.6 与 3.50.7 backport。不能写「不低于 3.44.6」放行 3.45 至 3.51.2；必须精确允许 `>= 3.51.3`、`== 3.44.6`、`== 3.50.7` 或供应商已核验 backport，并在 CI 断言 `SQLITE_VERSION_NUMBER` 或 source id（https://www.sqlite.org/wal.html、https://www.sqlite.org/howtocorrupt.html，访问 2026-11-03）。

7. **迁移不能提供 down migration；结构性变更必须走 shadow DB/12 步，并在迁移前做可验证备份。**（官方文档）SQLite `ALTER TABLE` 只支持 rename/add/drop 等有限操作，其他变更按官方 12 步 create-copy-drop-rename，`PRAGMA foreign_keys` 要在事务外切换，最后做 `foreign_key_check`；迁移失败的回滚等于 restore，不是反向 DDL。`VACUUM INTO` 目标必须不存在或为空，输出中断可能不完整；普通 `VACUUM` 需要最多两倍原库空闲空间，不能把两倍要求归给 `VACUUM INTO`（https://www.sqlite.org/lang_altertable.html、https://www.sqlite.org/lang_vacuum.html、https://www.sqlite.org/backup.html，访问 2026-11-03）。

8. **事件增长只能前缀归档，不能中段删行；快照不是备份。**（推断 + 代码强制）Event log 的 seq/prev_hash 链是全局的，删中段会同时破坏连续性与 `meta_event_count`；只允许从 retention floor 起连续删除前缀，并用 chain anchors 绑定段。EventLogSnapshot 只证明「截至 seq/head 的事件与段可验证」，不复制字节；ProjectionCheckpoint 只服务读模型；只有 BackupUnit 含 DB+CAS+段+manifest，能在灾难后恢复。把 snapshot 当备份会缺 CAS，把 backup 当 snapshot 会拖慢每次恢复验证。

9. **CAS GC 必须先有引用模型，refcount 不能当权威。**（代码强制 + 推断）没有 `object_refs`、pin、tombstone 与宽限期，按目录扫描或 refcount 删除会在「写成功、事件未提交」与「共享对象」两个窗口丢数据。DSH 明确因 resumed/forked session 共享 attachment 而推迟 GC；ORSI 需要 mark-sweep：roots 包括 event payload ref、段 manifest payload 清单、EventLogSnapshot、ReplayBundle、WorkspaceSnapshot、InstallLedger、Distribution Bundle、backup catalog、active pin、legal hold、audit retain；宽限期覆盖 orphan 窗口；GC 默认 dry-run。

10. **备份只能使用 SQLite backup API、`VACUUM INTO` 或 `sqlite3_rsync`，不能裸 `cp`。**（官方文档）WAL 是数据库持久状态的一部分，主库与 WAL 分离可能丢失已提交事务；backup API 完成时是复制开始时刻的 bitwise 快照，但源并发写时可能重启；`VACUUM INTO` 一致且已真空，但目标必须不存在或为空；`sqlite3_rsync` 是独立二进制，不随 bundled SQLite 提供，3.50.0 之前要求两端 WAL 且 page size 相同，M1 需要 preflight。PITR 以 `(seq,head_hash)` 为坐标，timestamp 只做近似映射；恢复只接受空 home，旧 home 移到 quarantine。

11. **加密要分层，SQLCipher 不是全量加密。**（官方文档）OS FDE 只保护卷锁定时的静态数据；SQLCipher 只加密主库页、WAL 页、rollback journal 与 statement journal，不覆盖其他 transient files、CAS、archive、backup 或 export staging；CAS/backup 需要文件级 AEAD 或独立备份加密。SQLCipher 每次打开都要重放 `cipher_page_size`、`kdf_iter`、`cipher_hmac_algorithm`、`cipher_kdf_algorithm` 等参数；`PRAGMA key` 后必须做一次读探测，错误 key 不会在 key 时立即报错；`PRAGMA rekey` 只能改已加密库，明文转加密要 `sqlcipher_export()`；默认 PBKDF2 256,000 轮，CLI 每命令新建连接会重复支付，建议从 keystore 取 256 位 raw key。

12. **POSIX 权限与所有权是独立于加密的边界，M0 使用默认 umask。**（代码强制）home/目录/config 用默认 umask，CAS 临时文件 `OpenOptions` 没有 mode，默认可能是 0644/0755；同机其他用户可读事件与 artifact，备份也可能继承宽松权限。候选要求 0700 home/目录、0600 DB/config/CAS/backup/export，明确 owner 检查与备份权限保留；doctor 增加权限检查。权限不能替代加密。

13. **tenant 不是 v1 的既有对象，不能把多租户作为 Storage v0 默认。**（ORSI 文档）v1 是本地优先单用户，§3/§12/GLOSSARY 没有 Tenant 对象，§15 只说不做跨租户默认共享记忆。Storage v0 若直接加 `tenant_id`、per-tenant KEK、per-tenant GC 与跨租户 dedupe，就是未经 ADR 的多租户模型。要么先在 §3 定义 Tenant/Workspace ownership 并走 ADR，要么 v0 只做单用户，把这些字段标为未来扩展。

14. **与既有 Distribution Bundle 的三层 digest 不能重定义。**（ORSI 文档）既有分发研究的三层是 `manifest_digest` 身份、`lock_digest` 依赖闭包、`archive_digest` 传输；逐文件 sha256 是 FileEntry/InstallLedger 细节，不是第三层。Storage v0 只能引用这三层，不能把「manifest/archive/file」写成新的三层。InstallLedger 的 `backup_dir` 是路径不是 digest，不能直接作为 object_refs 强边；需要 `backup_manifest_digest` 或控制记录 root。

### 存储实现对照矩阵

| 维度 | DSH | Codex | Claude | RSIHub/Harbor | ORSI M0 |
|---|---|---|---|---|---|
| 权威日志 | 每 Session JSONL/Zstd，header version，seq 连续；无 hash 链 | 每 thread rollout JSONL，state DB 派生索引 | transcript JSONL，parentUuid 树；无 seq/hash | RSIHub archive.jsonl；Harbor trial 目录 | SQLite events，seq/prev_hash/hash；投影同事务 |
| 版本/迁移 | 0→4 相邻迁移链、不可变 generation、旧读者拒绝 | 61 个 up-only sqlx migration、checksum；无 down | 写 app version，加载不读；无迁移 | 无 archive schema；candidate manifest 有 schema_version | schema_version=1 exact gate；migration 表 not-found（本轮 packages/） |
| 投影/水位 | `{asOfSeq,values}`，checkpoint 可落后不可超前 | `(byte_offset,ordinal)` 同事务推进 | 无事件投影；compact boundary 只影响读 | 无投影；viewer 读 JSON | 内存重放比对 digest；持久 checkpoint not-found |
| 增长/归档 | 无删除 API；旧 generation 保留 | 7 天冷压缩；日志 10 天/64 MiB | boundary 不删字节；30 天按 mtime 删整文件 | RSIHub 无 retention；Harbor 无 archive GC | 归档/压缩 not-found；append O(n) |
| 快照 | 只有投影 checkpoint | compaction 是模型上下文边界，非恢复快照 | 无会话快照；file history 是文件字节 | candidate manifest；Harbor trial 无快照 | StoreSnapshot 内存视图，不落盘 |
| CAS/artifact | attachment-local 真 CAS，sha256 分片、hardlink、读校验；无 GC | thread_attachment 是 SQLite JSON TEXT <=64 KiB；无本地 CAS | tool result path-only sidecar；无 digest | RSIHub 目录+manifest sha256；Harbor manifest 无 size/sha256 | CAS 分片、temp+fsync+rename、读校验；refs/GC/streaming not-found |
| GC/retention | 明确推迟 reference-aware GC | 日志预算；rollout 无 TTL；附件随 thread 级联 | 30 天 mtime 删整文件 | RSIHub 无 GC；Harbor delete job 不删 storage | 只清 stale tmp；retention not-found |
| 备份/恢复 | per-session ZIP，无 manifest/checksum | 损坏库移走重建；无 backup API | 无原始备份；/export 纯文本 | RSIHub copytree；Harbor tar 无校验 | 只读稳定副本，不是备份 |
| 加密 | 未找到 | 未找到 | 仅权限控制 | 未找到 | 未找到 |
| 单写/故障 | 每 Session flock，无过期；torn tail 只保留完整记录 | per-thread writer lock、WAL、5s busy | 无跨进程锁；100ms 批写、无 fsync | RSIHub flock 不护 archive；Harbor lock.json 非互斥 | BEGIN IMMEDIATE + 5s busy；lease not-found |

### 候选协议：Storage v0

**三层与权威边界。** 权威层是 Event log 与 CAS：Event log 是顺序、因果、元数据与链完整性的唯一权威；CAS 是事件 payload、Artifact、WorkspaceSnapshot 成员与分发内容的不可变字节权威。派生层是 SQLite 投影、ProjectionCheckpoint、查询索引与统计，必须能从权威层重建。控制层是迁移账本、chain anchors、archive 目录、EventLogSnapshot、object_refs、tombstone、pin、backup catalog 与维护状态，它们是运维记录或证据指针，不是第二事实源。关键定义：逻辑 Event log = SQLite hot rows + sealed segment files 两个表示；segment manifest 是该区间的权威字节描述，archive_segments 是控制记录；如果选择「archive 只是索引」，就不得从 SQLite 删除事件行。二者不能只做一半。

**版本五轴与 schema。** 拆成 `db_schema_version`、`envelope_version`、`payload_version`、`projection_version`、`storage_format_version`；`meta.schema_version` 在一个发布周期内保留为 `db_schema_version` 的别名；doctor 输出全部轴。`db_schema_version=2` 新增控制表：`schema_migrations`（version、name、checksum、prev_version、applied_at、orsi_version、execution_ms、schema_fingerprint、backup_id、maintenance_epoch）、`chain_anchors`、`archive_segments`、`event_log_snapshots`、`projection_checkpoints`、`object_refs`、`object_tombstones`、`object_pins`、`backup_catalog`、`maintenance_state`。事件表新增 `envelope_version`、`payload_version`、`payload_sha256`、`payload_size`、`payload_ref`、`payload_state`；v1 事件 payload 继续内联，v2 可内联或外置。v2 envelope 必须明确 hash 输入是 payload 字节还是 `payload_sha256 + size`：v1 兼容验证器按 `payload_ref` 取回字节后仍可全量重算；外置本身不改变 hash，只有删除 payload 字节才失去全量验证能力，不能把两者混为一谈。`PRAGMA application_id=0x4F525349` 与 `user_version` 只作快速标记，权威是 ledger 与 meta；不要手写 `PRAGMA schema_version`。

**迁移执行。** 把 M0 的 `SCHEMA_SQL` 改写为普通 `CREATE TABLE`/`CREATE INDEX`/`INSERT` 的 `0001_baseline.sql`，不要冻结带 `IF NOT EXISTS`/`INSERT OR IGNORE` 的版本；`create` 也走 migration runner，空库 apply 到 current，已有 v1 库 apply 0002，fresh 与 upgraded 得到同一 normalized fingerprint。`schema_fingerprint` 用规范化逻辑 schema（表、列、类型、约束、默认值、索引、触发器按名称排序）计算，不要直接 hash `sqlite_master.sql`：`ALTER TABLE ADD COLUMN` 会改写存储 SQL，fresh 与 upgraded 未必相等。additive DDL 在一个 `BEGIN IMMEDIATE` 内完成 DDL、ledger、meta 与 `user_version`；结构性变更先做 L2 验证备份，在 shadow DB 上迁移并验证，再在独占维护锁下替换；12 步要包含 `foreign_key_check`，`PRAGMA foreign_keys` 在事务外切换。每个迁移写 journal（from/to、backup_id、backup_sha256、预期 fingerprint、epoch、pid、state），temp+fsync+rename+父目录 fsync；启动按 journal 与 ledger 对账，未知状态 fail-closed。不提供 down migration，回滚等于 restore；旧二进制读新库返回 `SchemaTooNew`，不能静默按旧列读取。`auto_vacuum` 只能在建表前或通过 `VACUUM` 改变，不能在线随手设。

**Home、PRAGMA 与权限。** 候选 home 在 `orsi.db`、`cas/`、`adapters/`、`config.json` 之外增加 `archive/segments/`、`snapshots/`、`backups/`、`migrations/` 与 `.orsi/`；`.orsi/format.json` 明文记录 `storage_format_version`、`encryption_format`、`cas_layout`，密钥不写入。每个写连接显式 `journal_mode=WAL`、`synchronous=FULL`、`busy_timeout`、`journal_size_limit`、`wal_autocheckpoint`；`journal_mode` 持久、`synchronous` 连接级，不要依赖 bundled 默认。checkpoint 由 maintenance 任务或 SQLite autocheckpoint 执行；长读事务会阻止 checkpoint，doctor 报告 WAL 高水位、db/wal/shm 大小与 checkpoint 滞后。home/目录 0700，DB/config/CAS/backup/export 0600，owner 校验，备份保留权限；doctor 检查权限与 db/wal/shm 大小。WAL 不支持网络文件系统，home 必须在本机。SQLite 版本精确允许 `>= 3.51.3`、`== 3.44.6`、`== 3.50.7` 或供应商核验 backport；CI 断言 `SQLITE_VERSION_NUMBER`；升级前把写与 checkpoint 串行到单连接或单进程。

**单写者、维护锁与 epoch。** `<home>/.orsi/writer.lock` 是写者角色锁：daemon 生命周期持有，CLI 写命令期间持有，读者不碰；同一 home 最多一个写者。`<home>/.orsi/maintenance.lock` 是维护锁：migrate、archive seal、GC、restore 独占，backup 共享。两把锁用非阻塞 `flock`/`LockFileEx`，无过期，崩溃由内核释放；不要「到期后接管 stalled writer」。`maintenance_state.epoch` 单调递增，每次迁移/restore/GC 后 bump；append 在 `BEGIN IMMEDIATE` 内读取 schema_version 与 epoch，不匹配以 typed error 拒绝。epoch 不是存储互斥：旧二进制不检查它，breaking migration 必须 stop-the-world。任务/attempt 的 lease/heartbeat 是 Kernel 调度语义，不是存储写锁；存储层只提供 maintenance_state 与 epoch 校验。

**错误分类。** 把 `rusqlite::Error` 映射为 typed `StorageError`：`Busy`、`BusySnapshot`、`BusyRecovery`、`Full`、`IoFatal`、`Corrupt`、`SchemaTooNew`、`SchemaUpgradeRequired`、`SchemaDrift`、`MaintenanceInProgress`、`WrongKey`。`BUSY_SNAPSHOT` 必须回滚整个事务重跑；`BUSY_RECOVERY` 等 WAL 恢复；`SQLITE_FULL` 停止写入；`IOERR_FSYNC`/`IOERR_WRITE` 停止并隔离；`SQLITE_CORRUPT` 停止并走恢复。退出码按 Control Plane：2 版本不匹配、5 可重试、1 负结果或不可恢复；存储错误不得返回 0。

**事件增长、anchor 与归档。** 先加 `chain_checkpoints`（seq、event_hash、event_count、projection_digest、projector_version、updated_at），append 只校验 prev_hash、最近 K 条与最近 checkpoint 连续性，K 起点 64；全链校验移到 doctor、seal、backup verify 与迁移。`chain_anchors` 是可验证裁剪边界：anchor_seq、anchor_hash、prev_anchor_hash、segment_id。`retention_floor_seq/hash` 指向最近被裁掉的前缀末端；verify 从 floor 开始，不从 seq 1。meta 拆 `total_event_count`、`hot_event_count`、`head_seq`、`head_hash`；只允许从 floor 起连续删除前缀，禁止中段删行。归档段 `archive/segments/<segment_id>/events.jsonl.zst` + `manifest.json`：segment_id、first_seq、last_seq、event_count、first_prev_hash、first_hash、last_hash、event_hash_merkle_root、payload_manifest_sha256、file_sha256、manifest_sha256、prev_segment_id、schema_version、hash_domain、compression、created_at。seal 顺序：独占维护锁并 bump epoch → 事务内确认 head/floor/无未完成维护 → 选 cutoff 导出 temp → 逐事件校验并重算 manifest/Merkle → fsync 文件与父目录 → `publish_noclobber` 段目录 → 单事务写 archive_segments/chain_anchors、更新 floor/meta、删除 ≤ cutoff 事件 → commit。文件发布成功但 DB 未提交留 orphan 段，启动扫描按宽限期复用或清理；DB 提交后段缺失 fail-closed。绝不能先删源再写归档，也不能在文件未 fsync 前提交 DB。

**EventLogSnapshot 与 ProjectionCheckpoint。** EventLogSnapshot 是恢复边界，不是日志副本；字段至少 snapshot_id、as_of_seq、as_of_hash、event_count、base_anchor_seq、base_anchor_hash、coverage、segment_refs[{segment_id,first_seq,last_seq,file_sha256,manifest_sha256}]、created_at、manifest_sha256、signature、verify_status。`projection_checkpoint_id` 是可选 metadata，不能成为恢复必需；checkpoint 缺失或损坏时，snapshot 仍应能从段与 hot-tail backup 独立验证和恢复。`coverage=sealed_only` 只覆盖已封存段，`backup_bound` 同时有已验证 backup 覆盖 hot tail；没有 backup 的 snapshot 不能声称可恢复 hot tail。ProjectionCheckpoint 只服务读模型：checkpoint_id、projection_name、projector_version、state_schema、as_of_seq、event_hash、state_sha256、state_ref、created_at；checkpoint 与投影表同事务更新，允许落后、绝不允许超前；重建时从 checkpoint 加载并重放 `as_of_seq+1..head`，版本或 digest 不符就丢弃并从 snapshot 重折；base_anchor 必须 ≤ retention_floor，否则 fail-closed。

**保留与删除闭包。** 默认 keep-all；M1 不做自动删除，只做手动 `orsi archive seal` 与 `orsi gc --dry-run`。M2 再按类别配置 age/size 双预算：hot 事件、EventLogSnapshot、archive segment、CAS、diagnostic log、backup 分开；不要用一个 mtime 删整库。删除闭包是固定点：枚举 roots，沿强边遍历；仍被 ReplayBundle、WorkspaceSnapshot、InstallLedger、Distribution Bundle、EventLogSnapshot、ProjectionCheckpoint、pin、legal hold、active attempt、open handoff、active eval 引用的对象不删。可删段必须已被至少一个 verified EventLogSnapshot 覆盖、存在 verified backup 覆盖该区间、没有 live bundle 引用、retention_until 已到、没有 legal hold、审计已记录；删除只删整段与 payload 字节，不删事件元数据索引、不删 hash、不复用 seq；retention_floor 前移并写 deletion receipt。中段删除不可行；per-tenant 删除只能 purge payload 字节并写 tombstone，保留事件行与 hash 承诺，或未来改 per-stream 链。

**CAS 布局与对象 manifest。** `cas/v1/sha256/<aa>/<digest>` 小对象；`cas/v1/chunks/sha256/<aa>/<digest>` 大对象 chunk；`cas/v1/manifests/<aa>/<manifest_digest>` 对象/chunk manifest；`cas/v1/staging/<uuid>`；`cas/v1/quarantine/<digest>.<ts>`；`cas/v1/LAYOUT` 布局版本。旧 `cas/<2>/<digest>` 只读兼容，迁移用 hardlink/copy，不删旧路径直到 doctor 与引用检查通过。对象 manifest：schema_version、algo、plaintext_digest、plaintext_size、media_type、chunk_manifest_digest、chunks[{digest,size,offset}]、encryption{alg,key_id,nonce,aad_version}、ciphertext_digest、created_at、producer、manifest_sha256。大对象阈值 8 MiB，chunk 4 MiB；`put_stream(expected_size,expected_digest)`、`open_verified(digest)` 流式校验，末校验 root；禁止对大对象 `get()->Vec<u8>`。M0 的 CAS 整对象读写会在 WorkspaceSnapshot/评测归档上 OOM，streaming 与每对象上限是 M1 必做。CAS 新分片创建后要 fsync CAS root，rename 后 fsync shard；M0 只 fsync shard，首次新分片的父目录项可能在崩溃中丢失。

**CAS 引用与 GC。** `object_refs` 是 GC 索引，不是第二事实源；由事件提交、ArtifactManifest、WorkspaceSnapshot、ReplayBundle、InstallLedger、Distribution Bundle 与 backup manifest 写入，并可在 doctor 与这些权威对象对账。强边：event payload ref、ReplayBundle 区间 payload ref、WorkspaceSnapshot member、ArtifactManifest member、InstallLedger backup、Distribution Bundle archive/manifest、EventLogSnapshot segment ref、ProjectionCheckpoint state ref、active attempt/open handoff/active eval。弱边：provenance、replicated_to、审计引用；不阻止删除但删除要记录。GC 以 mark-sweep 为权威，refcount 只作快路径与观测；roots 至少包括未归档事件 payload、段 manifest payload 清单、所有 verified EventLogSnapshot 与段、ReplayBundle、WorkspaceSnapshot、InstallLedger、Distribution Bundle、backup_catalog 对象清单、active pin、legal hold、audit retain。算法：独占维护锁并 bump epoch → 读事务取引用快照 → 标记 roots 与强边可达 → 扫描 CAS → 未标记写 tombstone（delete_after=now+grace）→ 释放锁；宽限期后 `gc --sweep` 再检查 refs/pins、重新验证引用快照、unlink、fsync shard、state=purged。宽限期 72 小时起步，不小于「备份间隔 + 最大事件提交延迟 + pin TTL」；staging 单独 24 小时清理。GC 默认 dry-run；不可达对象超过阈值（5% 或 10 万个）拒绝执行，需 `--force`；未知残留只报告，不自动删。`cleanup_stale_tmp` 只清 `.tmp-*`，不能当 GC。

**损坏、去重与租户。** CAS 目标已存在时先校验，digest 不匹配返回 `CorruptContent`，不覆盖；增加 quarantine 与受控 repair：`orsi cas quarantine <digest>`、`orsi cas repair <digest> --from <source>`，repair 前读该 digest 全部失败，不静默删损坏对象。去重：单用户本地可全局去重；多租户默认不做跨租户 dedupe，因为相同 digest 会向租户 B 确认租户 A 拥有该字节；必须跨租户省空间时用 tenant keyed storage id 或显式 opt-in，manifest 记 `shared=true`；`object_refs` 带 tenant_id，GC 按 tenant，删除前检查其他 tenant 引用。tenant 本身不是 v1 既有对象：要么先在 §3 定义 Tenant/Workspace ownership 并走 ADR，要么 v0 只做单用户，把 tenant 字段标为未来扩展。

**加密与密钥。** 分三层：OS FDE 只保护卷锁定时的静态数据；SQLCipher 只加密主库页、WAL 页、rollback journal 与 statement journal，不覆盖其他 transient files、CAS、archive、backup、export staging 或临时文件；CAS 对象、archive 段、backup tar、export staging 需要文件级 AEAD 或备份加密。SQLCipher 每次打开必须重放 `cipher_page_size`、`kdf_iter`、`cipher_hmac_algorithm`、`cipher_kdf_algorithm` 等参数；`PRAGMA key` 后做一次 `SELECT count(*) FROM sqlite_master` 读探测；`PRAGMA rekey` 只能改已加密库，明文转加密用 `sqlcipher_export()`；默认 PBKDF2 256,000 轮，CLI 每命令新建连接会重复支付，建议从 keystore 取 256 位 raw key。CAS 加密与内容寻址有取舍：plaintext digest 保留去重与读后校验，但暴露相等性；ciphertext digest 失去跨副本去重且解密前无法验证；tenant keyed HMAC(plaintext_digest) 保留租户内去重并隐藏跨租户相等性，但需要 manifest 映射。默认单用户用 plaintext digest；多租户/sealed 用 tenant keyed storage id；事件 hash 仍提交 plaintext payload_sha256，因此事件库本身必须用 SQLCipher 或 FDE 保护，否则 equality 仍可从事件表泄漏。AAD 绑定 tenant_id、plaintext_digest、size、alg_version，不绑定可轮换的 key_id；密钥轮换用 DEK/KEK rewrap，旧 KEK 保留到所有对象重写或恢复窗口结束。密钥分层：per-tenant KEK 在 OS keystore/KMS；per-object DEK 用 KEK wrap；backup 用独立 key/age recipient；SQLCipher DB key 与 backup key 分开；离线 recovery key 单独保管；密钥绝不写入事件、日志、config.json、manifest 或 CAS 明文；manifest 只写 key_id 与 alg；密钥丢失等于数据不可恢复，必须有 escrow 与季度恢复演练。

**备份、恢复与 PITR。** BackupUnit = DB 一致快照 + CAS 对象 + archive 段 + manifest + config/adapters + InstallLedger/Distribution 记录 + backup catalog。Projection 只当 cache，可不备份；EventLogSnapshot 是恢复边界，不是备份本身。`backup_catalog` 字段：backup_id、kind、as_of_seq、head_hash、event_count、retention_floor_seq、db_sha256/size、cas_inventory_sha256、objects_count/bytes、archive_segments、config_sha256、adapters_sha256、schema_version、envelope_versions、encryption、key_id、parent、created_at、verify_status、verify_at、retention_until、legal_hold、location、manifest_sha256。方法只允许 SQLite Online Backup API、`VACUUM INTO` 或 `sqlite3_rsync`，禁止裸 `cp`。默认 hold 共享维护锁、允许写继续，用 backup API 取一致副本；完成后从副本读 meta 得实际 as_of_seq，再按 `object_refs ≤ as_of` 复制 CAS，GC 被共享锁挡住；备份窗口内写太频繁导致重启过多时短暂 writer pause，不能静默接受不完整备份。`sqlite3_rsync` 是独立二进制，3.50.0 之前要求两端 WAL 且 page size 相同，M1 需要 preflight；Litestream 只作外部对照，不作运行时依赖。备份验证 L0 manifest/文件 sha256/大小/版本；L1 `quick_check`；L2 `integrity_check` + 从 floor 验链 + 投影 digest + CAS inventory + 抽样 digest；L3 恢复到全新 home 跑 replay/doctor/抽样读取；L4 跨机/跨 OS 恢复与密钥恢复演练，按季度。`quick_check` 不验证 UNIQUE 与索引内容，`integrity_check` 不检查外键；两者都要跑，且不能替代 ORSI 链与 CAS 校验。恢复只允许目标 home 不存在或为空；已有 home 整体移到 `pre-restore-<ts>`，不删除；staging 物化，先验 manifest 签名/哈希、解密、`integrity_check`、链、投影、CAS inventory，再在独占维护锁下原子替换；删除旧 `-wal/-shm` 前确认无进程持有；写 restore_ledger（source backup、as_of_seq/head_hash、discarded tail、restore_epoch、operator、verify 结果）；恢复后 bump epoch。PITR 权威坐标是 `(seq,head_hash)`，不是墙钟；目标 seq 含端点，只能落在完整事件边界；timestamp 只做近似映射；目标 seq 必须高于 retention floor、低于最新 head；恢复后把丢弃区间写 restore_ledger 并隔离旧 DB/WAL。

**导出与跨机。** `orsi export` 与 backup 分开：backup 是灾难恢复，包含 DB；export 是自描述可移植 bundle，包含 manifest、event segments、CAS inventory 与对象、config/adapters、可选 projection checkpoint、`SHA256SUMS`。`--referenced-only` 只带 ReplayBundle/WorkspaceSnapshot 引用到的 CAS；`--full-cas` 带全部对象。导出必须拒绝缺失 archive 段与 dangling payload ref，不能把不完整 bundle 标 complete。ReplayBundle 仍只引用事件区间与 payload ref；跨 retention floor 或引用已删 payload 时必须 materialize 为 self-contained export，否则报 `bundle_unrecoverable`。WorkspaceSnapshot manifest/成员随 export 复制，索引行只作引用。InstallLedger 与 Distribution Bundle 的 manifest/archive/file digest 随 backup/export 复制，存储层不重算或替代；Distribution Bundle 的 `manifest_digest` 是身份、`lock_digest` 是闭包、`archive_digest` 是传输，逐文件 sha256 在 manifest/ledger 中。InstallLedger 的 `backup_dir` 是路径不是 digest，需 `backup_manifest_digest` 或控制记录 root 才能作为 object_refs 强边。跨机只支持「导出→传输→新 home 恢复」，不支持共享 home、双写、网络文件系统或多主机同时写；WAL 的 `-shm` 是主机本地共享内存。

**故障 runbook。** 磁盘满：写前预检 free_bytes 与配额；`SQLITE_FULL` → `StorageFull`，停止写入，保留 DB/WAL，不自动删 CAS/archive/backup；WAL 满盘无法 checkpoint，恢复需另一卷或清非关键缓存；`VACUUM` 需要两倍空间，不能作为低空间修复；阈值建议 70% 告警、85% 停止非必要写入、95% 只读。fsync 失败：`IOERR_FSYNC`/`IOERR_WRITE` 不是可重试业务错误；停止写入，把 db/-wal/-shm 复制到 quarantine，在副本上 `integrity_check`，失败从 backup/segment 恢复；不要忽略 fsync，不要把 `write_all` 当持久化。WAL 损坏：绝不手删 `orsi.db-wal`/`-shm`；db+wal+shm 整体隔离，在副本上让 SQLite 恢复并 `integrity_check`；只删 `-shm` 只允许在稳定副本上。DB 损坏：先 quarantine，尝试导出可读 events；projection 损坏走 `orsi replay rebuild`；meta 损坏从 events 重算 count/head（前提 events 完整）；events/链损坏只能 restore，不能 create 空库覆盖。Codex 对派生 state DB 的「移走重建」不能照搬到 ORSI 权威 events。半写：archive 段、snapshot manifest、backup、export、migration journal 全部 temp→fsync 文件→校验→原子 rename→fsync 父目录→最后提交 DB catalog；崩溃只留 orphan temp/段，启动按宽限期清理；禁止 `write_text` 直接写最终文件，禁止 `rmtree` 证据目录。孤儿 CAS：doctor 报告 `cas_orphans`，不自动删；GC 宽限期后 tombstone。事件已提交但 CAS 缺失：读路径 `MissingContent` fail-closed，doctor 失败，只能从 backup/export/archive 恢复。备份过期：catalog 记录 last_verified_at，超 RPO 告警；没有 verified backup 时禁止 retention 删除与 breaking migration。split-brain：恢复只允许空 home；恢复后 bump epoch；旧 host 若仍运行，其写会被 epoch 拒绝（前提检查 epoch），旧二进制不检查，跨机恢复必须先停旧 host；不要共享盘，不要把 `lock.json` 当互斥锁。

### v1 修订候选

- §12 改写为三层：Event log 与 CAS 权威、SQLite 投影/ProjectionCheckpoint/查询索引派生、迁移账本/chain anchors/archive 目录/EventLogSnapshot/object_refs/tombstone/pin/backup catalog/维护状态控制记录；控制记录不得成为第二事实源。
- §12 补五轴版本、schema_migrations、normalized schema_fingerprint、迁移前可验证备份、additive 单事务、structural shadow DB、无 down migration、旧二进制 `SchemaTooNew`。
- §12 补 writer role lock、maintenance lock、epoch；任务 lease/heartbeat 与存储写锁分开；SQLite WAL 只在本机文件系统。
- §12 补 chain anchors/retention floor、前缀归档、EventLogSnapshot 字段（projection checkpoint 可选）、ProjectionCheckpoint 只服务读模型、resume 从事件日志快照 + 尾部重放。
- §12 补 CAS v1 布局、对象 manifest、chunk 流式、object_refs/pin/tombstone、mark-sweep、宽限期、跨租户默认不 dedupe。
- §12 补 backup API/VACUUM INTO/sqlite3_rsync、BackupUnit、L0-L4 验证、restore 空 home、PITR `(seq,head_hash)`、导出与跨机。
- §11 补数据生命周期与密钥：SQLCipher 只覆盖 DB 页/journal，不作为全量加密承诺；CAS/archive/backup/export staging 分别定义 at-rest；备份/恢复需独立授权与审计；retention/delete 需 legal hold、引用闭包与 deletion receipt；跨租户默认不共享 CAS/密钥；密钥轮换、escrow 与恢复演练是发布门槛。
- §14 的 M1 增加：fresh/upgraded 同一 normalized fingerprint、迁移 journal 崩溃注入、10 万事件 seal/restore、EventLogSnapshot 恢复到空 home、checkpoint 版本不符重建、CAS refs 与 `gc --dry-run`、backup create/verify/restore、磁盘满/fsync/torn WAL/半写/孤儿 CAS 负例、WAL 版本断言与 busy/full 映射、doctor capacity/integrity。M2 增加 Host Adapter artifact 进 CAS、WorkspaceSnapshot/InstallLedger/Distribution Bundle 引用进 GC roots/backup、跨机 export/restore 与 key escrow、SQLCipher/per-object AEAD 的错误 key/rekey/sqlcipher_export 测试、备份过期阻断 retention/migration。
- GLOSSARY 把现有 Artifact（资产）条目改名为 Asset，新增 Artifact（内容寻址产物）；§3 已有两者定义，术语统一前 schema/API 不要用 Artifact 指资产。

### 避免

- 不要把 archive 段当「只是索引」又从 SQLite 删除事件行；逻辑 Event log 必须明确是 hot rows + sealed segments 两个表示，segment manifest 是该区间的权威字节描述。
- 不要把 EventLogSnapshot 当日志副本；它只引用段与可选 checkpoint，不复制字节；不要把 ProjectionCheckpoint 当恢复执行状态的单元。
- 不要在没有 verified EventLogSnapshot + verified backup + 引用闭包 + 宽限期时删除段或 payload；只能 tombstone。
- 不要中段删事件；全局 seq 与 hash 链只允许从 retention floor 连续前缀删除。
- 不要让 `meta.schema_version` 同时承担 DDL、事件信封、payload、投影与 CAS 布局；五轴分开。
- 不要用 `sqlite_master.sql` 的原始文本做 schema fingerprint；ALTER TABLE 会改写存储 SQL，fresh 与 upgraded 未必相等。
- 不要冻结带 `IF NOT EXISTS`/`INSERT OR IGNORE` 的 `SCHEMA_SQL` 作为 baseline；baseline 用普通 CREATE/INSERT，由 ledger 判断。
- 不要提供 down migration；SQLite 的 ALTER 能力有限，回滚等于 restore，结构性变更走 shadow DB/12 步。
- 不要裸 `cp orsi.db` 备份；WAL 是持久状态，使用 backup API/VACUUM INTO/sqlite3_rsync。
- 不要把手删 `orsi.db-wal`/`-shm` 当修复；WAL 是持久状态，隔离后让 SQLite 在副本恢复。
- 不要把 `open_read_only` 的稳定副本当备份；它是诊断视图，TempDir 随 store 释放。
- 不要在没有 object_refs/pin/tombstone/宽限期时按目录扫描或 refcount 删 CAS；refcount 只作快路径。
- 不要跨租户 dedupe 或共享 KEK；相同 digest 会确认另一租户拥有该字节；tenant 不是 v1 既有对象，先 ADR。
- 不要把 SQLCipher 当 CAS/archive/backup/export 加密；它只覆盖 DB 页、WAL 页、rollback/statement journal。
- 不要用默认 umask 让 home/DB/CAS/backup 变成 0644/0755；0700/0600 与 owner 检查是独立边界。
- 不要把「不低于 3.44.6」当 SQLite 版本门槛；WAL-reset 修复只精确到 3.51.3、3.44.6、3.50.7 或核验 backport。
- 不要用 `VACUUM` 修复低磁盘；普通 VACUUM 需要两倍空间，VACUUM INTO 目标必须不存在/为空且中断可能不完整。
- 不要把 Distribution Bundle 的三层 digest 改成 manifest/archive/file；既有三层是 manifest_digest 身份、lock_digest 闭包、archive_digest 传输。
- 不要把 InstallLedger 的 `backup_dir` 路径当 object_refs 强边；需要 backup_manifest_digest 或控制记录 root。
- 不要把「payload 外置」和「payload 删除」混为一谈；外置后只要字节可取回仍可全量验证，删除才失去全量验证能力。

### 开放问题

- v2 envelope 是否在 M1 前切换；hash 输入是 payload 字节还是 payload_sha256+size；payload inline 阈值；是否同批补 M0 缺的 `proposal_id` 字段。
- archive 段大小、压缩算法、是否允许 per-segment 加密；段 manifest 是否要签名。
- chain checkpoint 的 K 与更新频率；append 只校验最近 K 条是否足够；checkpoint 损坏如何恢复。
- EventLogSnapshot 的 coverage 语义；sealed_only 与 backup_bound 是否需要第三种边界。
- CAS 大对象阈值、chunk 大小、hash 算法迁移、跨租户 keyed storage id。
- GC 宽限期、阈值、legal hold、active pin TTL；是否允许 per-tenant 中段删除。
- SQLCipher 是否进入 v0；keyring/KMS 选型；raw key 与 passphrase 的取舍；rekey 成本。
- backup 用 SQLite backup API 还是 sqlite3_rsync；Litestream 是否只作外部副本；RPO/RTO。
- 备份加密用 age、restic 还是应用层 AEAD；密钥 escrow 的托管方与演练频率。
- 是否支持在线迁移；structural migration 的 stop-the-world 窗口；旧二进制拒绝策略。
- tenant/Workspace ownership 是否进 §3；多租户何时进入 P0/P1。
- doctor 的 capacity/integrity 阈值；磁盘满 70/85/95 是否需要按部署调整。
- 导出 bundle 是否要自包含 DB；ReplayBundle 跨 retention floor 的 materialize 策略。
- 是否引入 `sqlite3_rsync` 作为 backup 方法；3.50.0 之前的 page size/WAL 约束如何 preflight。

### 证据缺口

- 未运行任何迁移、归档、GC、备份、恢复、加密或故障注入实验；所有字段、阈值与顺序是候选。
- DSH 的 JSONL/Zstd、migration verifier、projection cache 与 attachment CAS 只读源码/文档，未做崩溃、torn tail、迁移失败实验。
- Codex 的 61 个 sqlx migration 只读目录与部分代码，未验证 migration 失败、checksum 漂移、rollback 与 state DB 重建边界。
- Claude 的 transcript/file history 只读源码，未验证 tombstone、截断、远端覆盖、100 快照上限与 30 天删除。
- RSIHub/Harbor 的 archive/result 存储只读源码，未验证 tar 上传、rmtree、JobLock、artifact 缺失与跨主机。
- SQLite 官方文档只读，未做 WAL-reset 竞态、backup API 重启、VACUUM INTO 中断、sqlite3_rsync、quick_check/integrity_check 的实机验证。
- SQLCipher 的 design/API 只读，未做 key 探测、rekey、cipher_migrate、明文转加密与性能测试。
- M0 的 schema/append/CAS 只读源码，未做 10 万事件、1 GiB CAS、磁盘满、fsync 失败、WAL 损坏与半写测试。
- 未评估 tenant/KEK、跨租户 dedupe、sealed 数据的实际产品需求。
- 未评估备份加密、key escrow、季度恢复演练的组织成本。
- 未评估 archive 段签名、manifest 签名与 ReplayBundle 的跨机验证。
- 未评估 sqlite3_rsync 的版本可用性、page size 约束与 bundled SQLite 的兼容。
- 未评估 `auto_vacuum=INCREMENTAL` 的迁移路径；它只能在建表前或 VACUUM 改变。
- 未评估 InstallLedger `backup_dir` 到 CAS/backup root 的迁移与引用闭包。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| DSH 每 Session JSONL/Zstd、header version、seq 连续、无删除 API | DSH `packages/session/session-persistence-jsonl/README.md:167`、`src/format.ts:79-98,313-324`、`packages/core/session/src/index.ts:756-826` | code-confirmed + doc-confirmed |
| DSH projection asOfSeq/cache、checkpoint policy | DSH `packages/session/session-projection/README.md:58,69,94`、`session-projection-cache/README.md:65`、`session-checkpoint-policy/README.md:48,114-116` | doc-confirmed |
| DSH attachment CAS 与 spill 清理 | DSH `packages/attachment/attachment-local/src/store.ts:191-228,424-448`、`packages/spill/spill-local/src/cleanup.ts` | code-confirmed |
| Codex 61 个 up-only sqlx migration、checksum、state DB 派生 | Codex `codex-rs/state/migrations/0001-0060`、`state/src/runtime/recovery.rs:96-119`、`rollout/src/policy.rs` | code-confirmed |
| Codex 日志 10 天/64 MiB、每 thread 10 MiB/1000 行 | Codex `state/src/runtime/logs_maintenance.rs:10-79` | code-confirmed |
| Claude transcript 树、file history 100、tool result sidecar | Claude `src/utils/sessionStorage.ts:128-156,871-914`、`fileHistory.ts:54,198-342`、`toolResultStorage.ts:465-479` | code-confirmed |
| RSIHub per-file sha256；Harbor manifest 无 size/sha256、JobLock 非互斥 | RSIHub `candidate/package.py:42-73`；Harbor `models/trial/artifact_manifest.py:6-21`、`models/job/lock.py:266-288`、`trial/trial.py:660-667` | code-confirmed |
| M0 schema 1 exact gate、init 非事务、append O(n)、CAS 整对象 | ORSI `schema.rs:4`、`store.rs:79-92,224-240,378-397,645-681`、`cas.rs:53-125,309-359` | code-confirmed |
| SQLite WAL 不支持网络文件系统；WAL-reset 修复精确版本 | https://www.sqlite.org/wal.html、https://www.sqlite.org/howtocorrupt.html（2026-11-03） | doc-external |
| SQLite ALTER TABLE 12 步、foreign_key_check、事务外切换 FK | https://www.sqlite.org/lang_altertable.html（2026-11-03） | doc-external |
| SQLite backup API/VACUUM INTO 语义 | https://www.sqlite.org/backup.html、https://www.sqlite.org/lang_vacuum.html（2026-11-03） | doc-external |
| Litestream restore 边界/TXID | https://litestream.io/reference/restore/（2026-11-03） | doc-external |
| SQLCipher 覆盖 DB/WAL/rollback/statement journal，key/rekey 语义 | https://www.zetetic.net/sqlcipher/design/、https://www.zetetic.net/sqlcipher/sqlcipher-api/（2026-11-03） | doc-external |
| 架构 v1 §12 的存储与并发要求 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):229-234 | ORSI 文档 |
| Distribution Bundle 三层 digest | [分发与供应链](2026-11-02-distribution-supply-chain.md):104,143,152 | ORSI 文档 |
| ReplayBundle/WorkspaceSnapshot 接口 | [记录与重放](2026-11-02-recording-replay-determinism.md):104、[Workspace、Artifact 与 Handoff](2026-11-02-workspace-artifact-handoff.md):96 | ORSI 文档 |

## 适用边界

- 本文基于五个钉版、M0 源码与 SQLite/SQLCipher/Litestream 官方文档的静态阅读；未运行迁移、归档、GC、备份、恢复、加密或故障注入实验。
- 版本钉在任务所列发行版与 commit；Claude Code 是还原构建，部分存储行为可能被 feature 裁剪；RSIHub 是无 tag 浅克隆；外部标准以 2026-11-03 访问的官方页面为准。
- 「未找到」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现；「官方文档」只证明标准语义，不证明 ORSI 实现。
- 结论适用于本地优先、单机、SQLite 单写者加 CAS 的 Storage v0；多租户、云端同步、共享 home、跨主机备份不在本轮证据范围。
- 文中 Storage v0、chain_anchors、EventLogSnapshot、ProjectionCheckpoint、object_refs/pins/tombstones、BackupUnit、`cas/v1`、五轴版本、C0 等均为候选；v1 仍是 draft，字段、状态词表与 M1/M2 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。