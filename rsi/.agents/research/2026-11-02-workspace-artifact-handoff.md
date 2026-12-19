# Workspace、Artifact 与 Handoff：隔离、快照、合并、血缘与清理

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对五个钉版参考实现如何登记、隔离、快照、交接与清理工作区，回答 RSI v1 的 Workspace、Artifact 与 Handoff 应自建什么、可借什么、哪些只是项目列表或会话恢复；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-rsi-architecture-v1.md) §3 把 Workspace 定义为「隔离的执行目录」，字段只有 workspace_id、root、isolation、owner、cleanup；把 Artifact 定义为「内容寻址的输出」，字段只有 sha256、media_type、provenance、size、refs。§5.6 规定 Agent 之间只通过 Artifact、Task 与 Event 交接，§12 写「定期快照；重放从快照 + 事件恢复」，§14 把「一个真实任务从 task 到 artifact 全事件可重放；失败可恢复」列为 M1 退出标准。这些句子没有回答四个工程问题：

- 子问题一：Workspace 的隔离模型如何选，登记、写权与所有权如何分离，多个 Agent 或 Attempt 如何共享或独占。
- 子问题二：快照记录什么粒度、覆盖哪些文件、如何恢复，与事件日志和 CAS 的权威关系是什么。
- 子问题三：Artifact 如何建立内容身份、血缘、信任与回收，跨主机如何传输与校验。
- 子问题四：Handoff 传什么、如何验证、如何合并、失败如何回滚，清理如何避免误删与残留。

本轮只补 Workspace、Artifact、Handoff、Merge 与 Cleanup 自身。事件信封、hash 链、EventLogSnapshot 与 ProjectionCheckpoint 沿用[内核与调度控制面](2026-11-01-kernel-scheduler-control-plane.md)；payload CAS 单一提交、ReplayBundle 分层与重放模式沿用[记录与重放](2026-11-02-recording-replay-determinism.md)；工具副作用与沙箱权限沿用[工具运行时与执行安全](2026-11-02-tool-runtime-security.md)；Step 与验收沿用[Plan 执行语义](2026-11-02-plan-execution-semantics.md)。本文不重复这些结论，也不另造第二套日志、CAS 或 replay receipt。

## 方法与来源

- 材料：`references/` 中钉版的 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、RSIHub d655429、Harbor 0.25.0；版本与许可证见 [SOURCES.md](../../references/SOURCES.md)。下文 DSH 路径均在 `references/deepseek-harness-0.2.1-rc.5/` 下，其余按各项目根路径书写。
- DSH：读 workspace 注册表、experimental/worktree、tool-worktree、session/working-directory、deliverables/workspace-changes、deliverables/tool-present、api/workspace-files、api/workspace-controller、fs/fs-sandbox、sandbox/sandbox-policy、attachment/attachment-local、subagent、session-persistence-jsonl；文档读 `docs/subsystems/workspace.md`、`worktrees.md`、`deliverables.md`、`filesystem.md` 与 `docs/persistence-changes/2026-09-14-workspace-changes-event.md`。
- Codex：读 `codex-rs/worktree`、`codex-rs/apply-patch`、`codex-rs/git-utils`、`codex-rs/core/src/turn_diff_tracker.rs`、`codex-rs/protocol`、`codex-rs/exec-server`、`codex-rs/state` 与 worktree browser。
- Claude Code：读 `src/utils/worktree.ts`、`EnterWorktreeTool`、`ExitWorktreeTool`、`src/utils/fileHistory.ts`、`useFileHistorySnapshotInit`、`ReviewArtifactTool`、`DesktopHandoff.tsx`、`AgentTool/agentToolUtils.ts`、`swarm/backends/InProcessBackend.ts`、`toolResultStorage.ts`。
- RSIHub：读 `src/evolve/workspace.py`、`candidate/snapshot.py`、`agent_handoff.py`、`patching.py`、`driver.py`、`archive.py`、`runtime/files.py`、`library/_shared/artifacts.py`、`library/mutate/_support/workspace.py`、`library/rollout/parent_evaluation.py`、`skills/evolve-agent/references/workspace-contract.md` 与相关测试。
- Harbor：读 `src/harbor/trial/artifact_handler.py`、`artifact_manifest.py`、`models/task/artifacts.py`、`environments/tar_transfer.py`、`environments/vercel/{scope,snapshots,environment}.py`、`trial/queue.py`、`trial/trial.py`、`trial/regrade.py`，以及 `docs-mintlify/tasks/artifacts.mdx`、`docs-mintlify/jobs/handoff.mdx`。
- 编排：四个并行取证 Agent（DSH、Codex、Claude Code、RSIHub + Harbor）→ 四个分析镜头（隔离与生命周期、快照与恢复、Artifact 与血缘、Handoff 与合并）→ 综合 → 红队回读 locator、找过度推断与遗漏。
- 纪律：只读；未运行任何克隆仓库的代码、未安装依赖、未执行脚本；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed（读到实现与行号）、test-confirmed（读到仓库内测试断言，不是本轮执行）、doc-confirmed（README、docs 或决策笔记）、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 区分：正文逐条标注「代码强制」「测试约束」「文档声明」或「推断」；未标注的候选协议一律是推断。
- 边界：静态阅读五个钉版，不做故障注入、并发实验、跨主机传输或性能基准；所有阈值是候选起点，不是不变量。

## 结论

### 论点

五个钉版各自解决了问题的一部分，但没有一家同时提供 Workspace 隔离、内容寻址 Artifact、可验证 Handoff 与安全 Cleanup。DSH 的 Workspace 只是项目登记，执行隔离来自 Session 的 sandbox policy；DSH、Codex、Claude Code 都用 Git worktree 做隔离，但覆盖、清理与合并语义各不相同；RSIHub 的 `agent_handoff` 是唯一带 staging、backup、digest、symlink 拒绝与崩溃恢复的文件交接实现；Harbor 的 handoff 是会话续聊而不是文件交接。跨 workspace 的 merge、通用 Artifact DAG、引用计数 GC 与 crash-safe cleanup journal，在五个钉版所读范围内均未找到。

候选的 RSI v1 协议是：Workspace 登记、临时写权与目录所有权三分离；隔离默认 `git_worktree`（受信任 Git 写任务）与 `remote_sandbox`（不可信任务）双轨；WorkspaceSnapshot 是一等证据对象，不是事件投影，字节在 CAS，事件只保留索引行；ArtifactManifest 用 artifact_id、digest、locator 三层身份，manifest 摘要排除自身与签名；HandoffBundle 默认 artifact-only，tree/commit 模式必须携带 Git object closure；Merge 只在 snapshot 上做三方比较，`merge/applied` 事件是唯一提交点；Cleanup 用 ownership marker、lease、journal、两阶段 tombstone，删除不等于 Artifact GC。

### 关键发现

1. **DSH 的 Workspace 是项目登记，不是隔离边界，也不构成目录所有权。**（代码强制）`WorkspaceRecord` 只有 path、title、sessionIds、createdAt、updatedAt，没有 isolation、owner、cleanup；创建只校验目录存在与 realpath，不创建目录；删除只更新 registry 与 order，不删目录、文件或 Session 日志。测试断言删除后目录仍存在、重新注册得到新 id 且 sessionIds 为空；README 明确写 registration does not establish ownership of its directory。真正的写边界来自 `sandboxPolicy.resolve` 用 `session.header.cwd` 作为 workspaceRoot（`packages/workspace/workspace/src/spec.ts:24-30`、`src/index.ts:238-244,585-629`、`tests/workspace.spec.ts:514-535`、`README.md:77-79`、`packages/sandbox/sandbox-policy/src/index.ts:164-169`）。

2. **Git worktree 是三个运行时共同的隔离原语，但携带状态、退出语义与清理责任完全不同。**（代码强制 + 文档声明）DSH 从本地 commit 建新分支与 checkout，不复制 staged、unstaged、untracked、ignored 文件，禁用 clean、smudge 与 process filter，离开或失败都保留 checkout 与分支，明确不负责 removal、pruning 与 merge（`packages/experimental/worktree/README.md:1-90`、`src/index.ts:107-175`）。Codex 用 `--detach --no-checkout` 加 reset hard 建托管 worktree，remove 前拒绝含 ignored 本地文件的目录；Desktop 默认自动清理并保留 15 个，CLI 默认不自动清理（`codex-rs/worktree/src/lib.rs:62-166,284-329`、`src/settings.rs:13-89`）。Claude Code 优先从 `origin/<default>` 建 `worktree-<slug>` 分支，取不到远端时才用本地默认分支，支持 `worktree.sparsePaths` 与 `.worktreeinclude` 复制 gitignored 文件，ExitWorktree 只有 keep 与 remove，没有 merge（`src/utils/worktree.ts:240-374,378-504`、`src/tools/ExitWorktreeTool/ExitWorktreeTool.ts:30-44,190-217`）。

3. **在五个钉版所读范围内未找到工作目录级 lease、fencing 或 owner heartbeat。**（代码强制 + not-found）DSH 只有 Session 日志的 kernel 写租约；Codex 的 `codex-thread.json` 是 owner 记录，注释明确 ownership is not activity or exclusion；Claude Code 没有 owner 文件；RSIHub 的 `flock` 只在本机进程间生效。因此目录写权必须由 RSI 自建，不能把 owner 记录、进程存活或 flock 当成互斥证明（DSH `packages/session/session-persistence-jsonl/src/lease.ts:1-29`；Codex `codex-rs/worktree/src/metadata.rs:49-86`、`codex-rs/tui/src/worktree_browser.rs:1`；RSIHub `src/evolve/driver.py:104-149`）。

4. **快照粒度由各实现的显示或评测需求决定，不是由恢复需求决定，且覆盖都不完整。**（代码强制 + 文档声明）DSH 在 `turn/start` 抓 baseline、首次文件变更时抓单文件、`turn/stopping` 记录、必要时 `turn/end` 补记；`snapshotTree` 写入 tracked 修改与 untracked 非 ignored 文件，不写 ignored 与 repo 外路径，也不进入 gitlink 内容，summary 与 tree 只活在 Host 进程内，Session dispose 或 Host 重启后消失（`packages/deliverables/workspace-changes/src/recorder.ts:127-210,329-336`、`src/git.ts:143-171,243-256`、`README.md:80-95`）。Claude Code 的 file history 是每用户消息、仅 file-history 跟踪的已编辑文件，最多 100 个快照（`src/utils/fileHistory.ts:54,198-342`）。Codex 只有内存 TurnDiff（`codex-rs/core/src/turn_diff_tracker.rs:47-120`）。RSIHub 是每 candidate 的私有 index 加 write-tree/commit-tree，只覆盖 include 范围内的 changed paths（`src/evolve/candidate/snapshot.py:25-63`）。

5. **在五个钉版所读范围内未找到通用 ArtifactManifest、artifact-to-artifact 血缘 DAG、引用计数或 GC。**（代码强制 + not-found）DSH 附件用 sha256 去重并在读取时校验，但只覆盖输入附件；`tool-present` 只记路径（`packages/attachment/attachment-local/src/store.ts:191-228,424-448`、`packages/deliverables/tool-present/src/types.ts:4-10`）。Harbor 的 artifact manifest 只有 source、destination、type、status、service、exclude，没有 bytes、sha256、media_type；下载是 best-effort（`src/harbor/models/trial/artifact_manifest.py:6-21`、`src/harbor/trial/artifact_handler.py:140-175`）。RSIHub 的 evaluation index 逐文件记录 path、bytes、sha256 并拒绝多余文件，但仍以 generation、commit 与 evaluation 为中心，不是通用 DAG（`library/rollout/parent_evaluation.py:73-106,174-208`）。

6. **Handoff 在多数实现里是文本、会话或路径交接，只有 RSIHub 提供带 journal 的文件导入。**（代码强制 + 文档声明）DSH subagent 返回最后 assistant blocks、结构化 JSON 与 diagnostic；Codex 的 `InterAgentCommunication` 有 id、author、recipient、other_recipients、content 或 encrypted_content、trigger_turn，但没有 artifact 或 file ref；Claude Code 的 `agentToolResult` schema 是 agentId、agentType、content、工具计数、耗时、token 与 usage，worktreePath 只出现在 AgentTool 的文本 trailer；Harbor 的 handoff 把 native session 复制到本地 CLI 并 `--resume`，明确不恢复 sandbox 文件（DSH `packages/subagent/subagent/src/types.ts:252-277`；Codex `codex-rs/protocol/src/protocol.rs:907-934`；Claude `src/tools/AgentTool/agentToolUtils.ts:227-258`、`AgentTool.tsx:1323-1343`；Harbor `docs-mintlify/jobs/handoff.mdx:28-42`）。RSIHub `agent_handoff` 用 `return-handoff.json`、staging、backup、新旧 digest、symlink 拒绝、fsync 与原子 rename，测试在五次进程退出点验证 roll-forward 一次且保留可执行位（`src/evolve/agent_handoff.py:27-137`、`tests/test_agent_handoff.py:14-61`）。

7. **跨 workspace 的 merge 在五个钉版中未找到；现有能力都是单树 patch 或线性 fork。**（代码强制 + not-found）Codex 的 `git apply --3way` 只作用于单工作树，`apply-patch` 用 fuzzy seek sequence，standalone 默认跟随 symlink；Claude 的 ExitWorktree 只有 keep 与 remove；DSH worktree 明确不拥有 merge policy；RSIHub 只从 certified parent 线性 fork，surface repair 会 checkout 或删除越界改动（Codex `codex-rs/git-utils/src/apply.rs:30-120`、`codex-rs/apply-patch/src/lib.rs:54-70`、`src/seek_sequence.rs:12-80`；Claude `ExitWorktreeTool.ts:30-44`；DSH `packages/experimental/worktree/README.md:85-88`；RSIHub `src/evolve/driver.py:1518-1547`、`src/evolve/patching.py:94-144`）。

8. **清理语义差异很大，但在所读范围内未找到 crash-safe 的 workspace cleanup journal。**（代码强制 + 文档声明）DSH 删除 Workspace 只删登记，目录与 Session 日志永不删；Codex remove 会拒绝含 ignored 文件的目录，Desktop 自动清理保留 15 个，CLI 不自动清理；Claude remove 在有未提交文件或未合并提交时默认拒绝；Harbor retry 直接 `rmtree(ignore_errors=True)` 后原地重建；RSIHub 的 repair 只清 clean managed worktree，外部 worktree 视为 user-owned。DSH 的 `pendingMutation` 只覆盖 registry 的两次写，不是目录删除 journal（DSH `src/index.ts:585-629`、`packages/session/session-persistence-jsonl/README.md:167`；Codex `src/lib.rs:284-329`；Claude `ExitWorktreeTool.ts:190-217`；Harbor `src/harbor/trial/queue.py:194-232`；RSIHub `skills/evolve-agent/references/workspace-contract.md:242-259`）。

9. **路径与 symlink 安全有局部正例，但覆盖不一致。**（代码强制）DSH 用 realpath、dev、ino 与逐级 stat 做 containment，读取默认 `lstat`，最终 symlink 拒绝；Claude 对 worktree slug 做分段白名单与 `..` 拒绝，并只对通过 traversal 检查的目录做 symlink；RSIHub handoff 对每个相对路径拒绝绝对路径、`..` 与 symlink 组件。Codex `apply-patch` 的 `follow_symlinks` 默认 true，core 的调用点是否关闭需要单独审计，不能当默认安全（DSH `packages/fs/fs-sandbox/src/containment.ts:19-76`、`packages/api/workspace-files/src/index.ts:304-323,388-433`；Claude `src/utils/worktree.ts:48-87,100-140`；RSIHub `src/evolve/agent_handoff.py:27-54`、`src/evolve/runtime/files.py:12-99`；Codex `codex-rs/apply-patch/src/lib.rs:54-70`）。

10. **sparse checkout、CRLF 与 Git filter、submodule、LFS 在多数实现中没有进入快照契约。**（代码强制 + not-found）Claude 支持 `worktree.sparsePaths`，但没找到把 sparse 覆盖标为 partial 的通用约定；DSH worktree 禁用 clean、smudge 与 process filter，以免执行仓库配置的程序；DSH workspace-changes 的 snapshot 仍可能因 splitIndex 与 LFS 写 `.git`；Codex 与 RSIHub 未找到 submodule 内容捕获。把这些当完整快照会虚报 coverage（Claude `src/utils/worktree.ts:321-356`；DSH `packages/experimental/worktree/src/index.ts:132-169`、`packages/deliverables/workspace-changes/README.md:87`）。

11. **跨主机 artifact 传输缺少可校验契约。**（代码强制 + not-found）Harbor 的 tar 上传是 best-effort，没有内容摘要；RSIHub 的 handoff 只覆盖 host-local 文件导入；在五个钉版所读范围内未找到 chunked、resumable、加密、接收端复算与 partial-upload 恢复的统一对象（Harbor `src/harbor/environments/tar_transfer.py:69-109`、`src/harbor/trial/artifact_handler.py:270-398`；RSIHub `src/evolve/agent_handoff.py:27-137`）。

12. **术语冲突必须先解决：GLOSSARY 把 Artifact 叫「资产」，而 v1 §3 用 Artifact 表示内容寻址输出、用 Asset 表示可版本化 harness 资产。**（RSI 文档）这不是命名偏好，而是对象身份、GC 与分发信任的混淆来源；本轮所有候选协议按 v1 §3 区分，GLOSSARY 修订见后（[术语表](../GLOSSARY.md):55、[架构 v1](../plans/2026-11-01-rsi-architecture-v1.md):73-76）。

### 隔离模型决策矩阵

| 维度 | in_place | git_worktree | copy | overlay | remote_sandbox |
|---|---|---|---|---|---|
| 隔离保证 | 无，只有路径策略与 sandbox 可写根 | Git checkout、index、branch 独立，object store 与 refs 共享 | 文件树独立，inode 与路径独立 | 视图隔离，upper 可写、lower 只读 | 强边界，进程、网络与文件系统独立 |
| 携带状态 | 全部，含 dirty、ignored、运行中进程 | 只带 commit/tree；不带 staged、unstaged、untracked、ignored、submodule 内容与 LFS content | 可带完整树，含 dirty 与 ignored；需显式排除 secret 与大文件 | 可带完整 base 视图，upper 只存变化 | 只带镜像或 source 声明，不带宿主状态 |
| 成本 | 最低，零复制 | 低到中，取决于 checkout 与对象库 | 高，O(总字节) 且每并发一份 | 中，取决于 COW 与 mount | 高，冷启动、传输与计费 |
| 并发写 | 无目录互斥，最后写入者胜 | 不同 worktree 可并行，同一 worktree 仍需 lease | 副本之间可并行，合并需显式 | 多 upper 可并行，合并需显式 | 天然按 sandbox 隔离，跨 sandbox 需 artifact 交接 |
| 合并 | 直接覆盖，无冲突检测 | 需 patch、commit 或 merge 工具；钉版未找到跨 worktree merge | 需 tree diff 与 manifest 合并 | 需合并 upper 或生成新 upper | 需 artifact 收集与回传，不能假设共享目录 |
| 清理 | 不能删用户目录，只能释放 lease | worktree 默认保留；dirty 与 ignored 阻止删除 | 可整份删除，但需 ownership marker 与 journal | upper 可丢弃，lower 不动；mount 残留需清理 | 依赖 provider 删除与对账，可能留下计费孤儿 |
| 平台 | 全平台 | 需 Git；Windows 路径与大小写需额外处理 | 全平台，但复制语义差异大 | Linux 最成熟，macOS 与 Windows 支持有限 | 取决于 provider |
| 安全 | 不是安全边界 | 不是安全边界，共享 object、hooks 与凭据 | 不是安全边界，复制可能带走 secret | 不是强安全边界，依赖内核与 mount | 唯一适合不可信代码的强边界 |
| RSI 默认 | 只读任务或必须独占的单写者 | 受信任 Git 仓库的写任务 | 非 Git 或必须携带 dirty 状态 | P1 实验项，v1 不依赖 | 不可信、评测、跨主机任务 |

选择规则：受信任 Git 仓库且任务会写文件时用 `git_worktree`，base 固定到 commit 或 tree，不固定到 branch；只读任务用 `in_place` 加 `shared_read` lease；非 Git 目录或必须携带 dirty 与 ignored 状态时用 `copy`；不可信代码、评测与跨主机任务用 `remote_sandbox`；`overlay` 在 v1 只作 P1 实验项。降级阶梯是 `worktree → snapshot-commit worktree → copy → in_place exclusive + per-step snapshot → fail closed`；每次降级写 `degraded_reason` 与 `capability_loss`，不可信任务不允许降到 `in_place`。

### 参考实现矩阵

| 系统 | Workspace 与隔离 | 快照与恢复 | Artifact 与 Handoff | Merge 与 Cleanup | 可借与不可借 |
|---|---|---|---|---|---|
| DSH 0.2.1-rc.5 | Workspace 是项目登记；隔离来自 Session sandbox；worktree 从本地 commit 建、保留、不复制 dirty | 每 turn baseline/stopping tree，覆盖 tracked 修改与 untracked 非 ignored；summary 只在 Host 内存，dispose 即删 | 附件 sha256 去重与读取校验；subagent 只返回文本与结构化 JSON | 未找到 merge；不负责 removal/pruning；删登记不删目录 | 借 worktree filter 禁用、private object store、ownership 分离；不借「登记即隔离」与内存快照 |
| Codex 0.163.0 | 托管 worktree，detached checkout；owner 记录不是 exclusion | 只有内存 TurnDiff；无 workspace 快照 | thread attachment 只有 JSON payload；inter-agent 只有 content/encrypted 加路由 | remove 拒绝 ignored；Desktop 保留 15 个；单树 patch，未找到跨树 merge | 借 worktree 安全删除、pinned base、routing 字段；不借 fuzzy patch 做自动 merge |
| Claude Code 999.0.0-restored | worktree 分支、sparsePaths、`.worktreeinclude`；Exit 只有 keep/remove | file history 每消息、最多 100、仅已编辑文件 | agentToolResult 无 artifact ref；DesktopHandoff 传 session 与 cwd | remove 拒绝未提交修改；未找到 merge | 借 slug 校验、sparse 声明、remove 前变更检查；不借 rewind 当快照 |
| RSIHub d655429 | candidate worktree 线性 fork；flock 只本机 | 私有 index 加 write-tree/commit-tree，只覆盖 include 范围 | 逐文件 sha256 索引；agent_handoff 有 journal、staging、backup、digest、symlink 拒绝与崩溃测试 | repair 只清 clean managed worktree；未找到通用 GC | 借 handoff journal、digest、roll-forward、surface 校验；不借线性 fork 做并行 merge |
| Harbor 0.25.0 | 无 workspace 对象，只有 per-trial environment | 无 workspace 快照；有环境 provider 的 snapshot，语义各异 | artifact manifest 只有路径/类型/状态；handoff 是 session resume，不传文件 | retry rmtree；未找到 artifact retention/pruning | 借声明式 artifact 收集、separate-verifier 清洗、env delete 语义；不借 manifest 当字节证明 |

### 候选协议

**权威与术语。** Event log 仍是排序、因果与存在性的唯一权威；CAS 是不可变字节权威；WorkspaceSnapshot 是一等证据对象，不是事件投影，只有它的索引行是投影；ReplayBundle 只引用事件区间与 payload ref，`workspace_before` 与 `workspace_after` 是区间内的事件 payload 记录，带 `payload_ref`、`payload_sha256` 与 `workspace_snapshot_id`，不另造独立的 manifest 指针层。恢复（restore）、重放（replay）、继续（resume）、重试（retry）与回退（rewind）是五个不同动作：restore 只写 `workspace/restored` 事件与 RestoreReceipt，不生成 ReplayReceipt；resume 产生新 Attempt 与新副作用；retry 复用 Plan 但新 Attempt；rewind 只回到某个 snapshot 边界，不证明中间事件。所有持久对象都带 `schema_version`；MergePolicy 的 `version` 是策略版本，不是 schema 版本。

**WorkspaceSpec 与所有权。** 候选字段：workspace_id（UUIDv7）、schema_version、tenant/project/task/run/attempt/step、parent_workspace_id、root（canonical_path、realpath_verified、dev、ino、locator）、isolation（requested 与 actual：in_place、git_worktree、copy、overlay、remote_sandbox；degraded_reason、capability_loss）、source（empty、dir、git_commit、git_tree、artifact、remote_image；repo_root、base_commit、base_tree、base_snapshot_id）、dirty_policy、sparse_paths、line_ending_policy、filter_policy、submodule_policy、lfs_policy、writable_roots/read_only_roots/denied_paths、capabilities、quota、owner、ownership_kind（rsi_owned、registered_external、borrowed、remote）、ownership_marker_ref、lease_id、snapshot_policy_id、cleanup_policy_id、phase、created_by_event_seq、fingerprint。状态机在 `requested → materializing → ready → in_use → sealing → sealed → releasing → released | retained | quarantined | failed` 之外增加 `lost`：root 不存在、dev/ino 不匹配或 owner marker 缺失时写 `workspace/lost`，不静默重建。

**所有权证明不在 root 内。** 权威 owner marker 放在 `RSI_HOME/workspaces/<tenant>/<workspace_id>/meta/ownership.json`，记录 workspace_id、canonical root、dev、ino、ownership_kind、policy_id、created_by 与 marker_digest；只有 `rsi_owned` 的 root 允许写 `.rsi/`。`registered_external` 与 `borrowed` 永不写 root，除非用户显式 opt-in 且持有 lease；删除同时校验 marker digest、dev、ino、lease 状态与 path containment。DSH 的反面证据是「登记不等于拥有」；RSI 不能把 marker 放进用户目录后再声称所有权（DSH `packages/workspace/workspace/README.md:77-79`）。

**Materialize 与 dirty。** 解析 source；Git source 先验证 commit 存在、tree 可读、repo 状态符合 dirty_policy；copy source 先 quiesce 源目录并做 manifest；remote_image 先申请 sandbox 并记录 provider resource id。dirty_policy 三档：`snapshot` 把源 dirty 纳入 base snapshot 并记录 origin；`exclude` 只取 commit/tree 并声明丢失；`fail` 在源 dirty 时拒绝创建。DSH worktree 只取本地 revision，不复制未提交文件；Codex 从 pinned SHA 建 detached checkout；Claude 只额外复制 `.worktreeinclude` 匹配的 gitignored 文件。三者都不是完整 dirty 携带，不能当默认（DSH `packages/experimental/worktree/README.md:85-88`；Claude `src/utils/worktree.ts:378-504`）。

**WorkspaceLease。** 候选字段：lease_id、workspace_id、generation、holder（principal、tenant、agent_id、run_id、attempt_id、host_id、process_id、boot_id）、mode（exclusive_write、shared_read）、scope、fencing_token、kernel_epoch、acquired_at、heartbeat_at、expires_at、ttl、status、release_reason、idempotency_key。一个 generation 只允许一个 exclusive_write holder；shared_read 只能读不可变 snapshot 或只读挂载。所有写、merge 与 cleanup 命令必须带 token，Kernel 在事务里比较 `(workspace_id, generation, fencing_token, kernel_epoch)`，不匹配返回 `StaleLease`，旧 token 的迟到写入只记审计。lease 续期由独立任务发送，候选 TTL 90 秒、续期间隔 `max(1 秒, TTL/3)`；lease 过期只把 Attempt 标 interrupted，不产生删除权。

**WorkspaceReceipt。** Receipt 是从事件重建的投影，不是第二份真相；字段含 receipt_id、workspace_id、generation、parent_receipt_id、root、isolation_actual、owner、lease 摘要、base/current snapshot 与 manifest digest、dirty 清单、open/accepted/applied handoff、artifact refs、cleanup policy 与 retain_until、status、event_refs、fingerprint。dirty 的 origin 只取 `agent_tool`、`agent_shell`、`user`、`unknown`；unknown 一律按 user 处理。同一路径既有 agent 又有 user 修改时取 unknown，不允许自动合并。Receipt 是 handoff 与 cleanup 的准入凭证，任何需要字节的检查都回到 CAS 或 snapshot manifest。

**WorkspaceSnapshot。** 拆成两个对象：`WorkspaceSnapshotIndexRow` 是事件投影，可由事件重建，字段含 snapshot_id、seq、head_hash、manifest_sha256、kind、coverage；`WorkspaceSnapshot` 是一等证据对象，字段含 snapshot_id、workspace_id、generation、run/attempt/step、seq/head_hash、kind（base、delta、full）、parent_snapshot_id、manifest_ref/manifest_sha256、capture_mode（quiescent、concurrent、crash_recovered）、capture_window、coverage（complete、partial、unavailable；include_untracked、ignored_policy、sparse_paths、excluded_paths_digest）、stats、fidelity（mode_bits、xattr、acl、symlink、hardlink、mtime、uid_gid）、verification、retention_class、provenance、tombstone_at。粒度三档：base 在 materialize 后；delta 在每个可能写 workspace 的 Step 结束；full 在 seal、handoff、export、每 N 个 delta 或 N 分钟；默认不做 per-tool 全量快照。snapshot 的 seq 只表示抓取窗口，事件仍是排序权威。

**捕获与稀疏。** 抓取前取 lease 或等待 tool queue；做不到就标 `capture_mode=concurrent` 并写 capture_window，不能声称 point-in-time。遍历用 `lstat`，不跟 symlink；stat cache 用 dev、ino、size、mtime_ns、ctime_ns，变化才哈希；窗口内检测到再修改，重试一次后标 partial。sparse checkout 必须写 `sparse_paths`，coverage 标 partial 并列出 excluded paths；CRLF 与 filter 要声明 `line_ending_policy` 与 `filter_policy`：Artifact digest 对原始字节，snapshot digest 对 checkout 后字节，两者都记录；LFS 区分 pointer 与 content，未拉取 content 标 partial；submodule 以 gitlink 指向外部 snapshot，未捕获写 `external_ref`。Git backend 用私有 index 与私有 object dir，不写 repo refs 与 index，但 splitIndex 与 LFS 仍可能写 `.git`，必须声明副作用。

**恢复。** 候选模式 `new_workspace`（默认）、`overlay`（需平台支持）、`in_place`（显式破坏性，需 lease 且无 in-flight tool）。算法：校验 snapshot 行与 manifest digest → 沿 parent 链逐级校验 → 取 lease 或建新 workspace → 在 staging 逐项 materialize（目录先，文件用 CAS hardlink 或 copy，symlink/hardlink/special 按 fidelity policy）→ chmod 与 fsync → 重算 manifest → journal 置 `prepared` → journal 置 `swapping` → old 到 quarantine、staging rename 到 root、父目录 fsync → journal 置 `swapped` → 写 `workspace/restored` 事件与 RestoreReceipt，journal 置 `recorded` → 清理 staging 与旧 quarantine，置 `completed`。失败矩阵按 phase 映射：prepared 前失败只删 staging；swapping 中崩溃按 root/quarantine 的实际存在决定 roll-forward；swapped 后、recorded 前崩溃补写 receipt；recorded 后崩溃只清 journal。`in_place` 必须先 snapshot 当前状态，否则拒绝执行；任意 seq 的精确恢复需要 file-effect 事件或逐步快照，不能假装。

**ArtifactManifest。** 字段：schema_version、artifact_id、tenant/project、kind（file、bundle、dir_manifest、workspace_snapshot、tool_result、patch、eval_report、handoff_receipt、redaction）、media_type、digest、size_bytes、locator、members（path、type、digest、size、mode、media_type、symlink_target、xattr_digest、acl_digest）、producer、provenance、refs（ref_type 强/弱、target_kind、target_id、target_digest、role）、lineage_edge_ids、trust（source、integrity、authenticity、confidentiality、scan、tenant）、labels、retention、tombstone、created_at、manifest_digest、signature。摘要必须排除自身：`manifest_core` 去掉 manifest_digest、signature 与 locator，`manifest_digest = sha256("rsi.artifact.v1" || RSI-CANON-1(manifest_core))`，签名覆盖 manifest_digest；计算、落盘、重载、校验要做 roundtrip 测试。identity 分三层：artifact_id 是逻辑身份，digest 是内容身份与去重键，locator 是可变位置；改路径不改 id，重编码或脱敏产生新 digest 与新 id，并用 `redacted_from` 或 `derived_from` 记录来源。

**Artifact 血缘与回收。** 边固定为 produced_by、derived_from、consumed_as_input、member_of、supersedes、repairs、published_as、imported_from、copied_from、redacted_from、attested_by、replicated_to；边只追加，tombstone 不抹边。GC 用 mark-sweep，不靠 refcount：roots 是活跃事件区间、pinned/audit、open handoff、active eval、shared_read lease；event→artifact、handoff→artifact、eval→artifact、snapshot→artifact、asset→artifact 是强边，artifact→event 的 provenance 与 replicated_to 是弱边，derived_from 与 consumed_as_input 是强边以保证可复现；active reader 持有临时 pin。删除走两阶段：`artifact/tombstoned` 事件带 reason、retention_until、legal_hold、replacement_id → 宽限期 7 到 30 天 → 零强可达且无 legal hold 才删字节；元数据、边、id 与 digest 不复用。跨 tenant 或 sealed 边界不自动 dedupe；CAS 读取在 resolve 点检查 tenant 与 access_class，sealed 用独立密钥并写审计事件。

**Artifact 传输。** 跨主机不使用裸路径或单个 commit SHA。候选 `ArtifactTransfer` 字段：transfer_id、artifact_id、manifest_digest、source、target、protocol、chunk_size、compression、encryption、transport_digest、resume_token、received_bytes、status、verified_at；支持 chunked、resumable、接收端逐成员复算 sha256、失败保留 partial 与 resume token。Harbor 的 tar 上传是 best-effort 且无内容摘要，RSIHub 的 handoff 只覆盖 host-local，两者都不能直接作为跨主机契约（Harbor `src/harbor/environments/tar_transfer.py:69-109`；RSIHub `src/evolve/agent_handoff.py:27-137`）。

**HandoffBundle。** 字段：bundle_id、schema_version、kind（subagent_result、ralph_round、workspace_change、artifact_delivery、host_adapter_result）、producer、target、base（workspace_receipt_id、snapshot_id、tree_sha256）、report、artifacts、changes（mode：artifact_only、patch、tree、commit；entries；patch_sha256；commit_sha；object_closure）、validation、provenance、status、idempotency_key、signature。摘要同样排除自身：`bundle_core` 去掉 bundle_id 与 signature，`bundle_id = sha256("rsi.handoff.v1" || RSI-CANON-1(bundle_core))`，签名覆盖 bundle_id。传 Task、ArtifactRef 数组、可选 WorkspaceSnapshotRef、受限 report、验收标准、deadline、幂等键与签名；不传可变 cwd、隐藏对话、绝对路径、secret、sealed 内容、lease 或 approval grant、未经验证的可执行代码。

**Handoff 的 tree/commit 模式必须携带对象闭包。** 只给 `tree_sha256` 或 `commit_sha` 在跨主机、remote sandbox 或不同 object store 下无法 materialize。候选 `object_closure` 含 packfile artifact id 与 digest、base commit/tree、可达 refs 或 shared-object-store 声明；接收方在私有 object dir 先 `git fsck` 与 `cat-file` 验证闭包，再应用；跨主机对象不可达时拒绝，退回 per-file entries、patch 或 artifact_only。验证顺序固定为签名 → tenant → schema → manifest digest → 各 artifact digest → base snapshot 匹配 → scope 与路径 containment → staging 应用 → post-check → receipt；失败区分 digest_mismatch、base_mismatch、scope_violation、path_escape、symlink_rejected、schema_invalid 与 signature_invalid，不统一报「handoff 失败」。

**Handoff 的提交与回滚。** journal 相位 `prepared → applying → applied`；恢复是 roll-forward，不是 rollback；源 workspace 与 artifact 在 accepted 前不得清理，accepted 后只释放 lease 引用，不立即删目录。只有 applied 后 post-check 失败才用 backup 回滚并写 `handoff-rolled-back`；applying 中失败保留 staging、backup 与 journal，接收方 quarantine 等人工。发送方在 TTL 内未收到 ack 只能标 expired，不能假设未应用；接收方重复收到同一 bundle_id 时按 idempotency_key 返回上次 receipt，不重复应用。并行 Agent 默认 artifact_only，每个 writer 一个 generation 与 exclusive lease，写范围用 disjoint scope 表达；父 Agent 不得把子 Session id 当产物，子不得继承父 lease 或直接写父 workspace。

**MergePolicy。** 字段：policy_id、version、scope、allowed_change_modes（artifact_only、add_only、fast_forward、three_way、tree_swap）、base_rule、target_rule（no_user_dirty、no_unknown_dirty、no_open_bundle、lease_required）、path_policy、conflict_rules、preconditions、decision、apply、rollback、post_checks、status。合并只在 snapshot 上计算：输入 base、left、right 三个 snapshot，按 path 比较 sha256；三方相等保留、单边变化取值、双边变化且 base 可用时做内容 3-way，否则生成 conflict Artifact 并引用 base、left、right。冲突类别至少含 path_overlap、rename_delete、binary、same_path_content、symlink_or_mode、scope_violation、base_mismatch；每个冲突必须生成 conflict Artifact，不能只在日志留一行。没有 base snapshot 不允许称 merge，只能 overwrite。

**Merge 的提交点。** 先在 staging 计算合并树并物化结果 snapshot，通过 post-check 后，在同一个 SQLite 事务里比较投影的 `current_snapshot == base` 与 lease fencing，追加 `merge/applied` 事件（带 base/result snapshot id、manifest digest、policy_id、decision_id），并更新投影；`merge/applied` 是唯一提交点，Receipt 由事件重建，禁止先改 Receipt 再补事件。切换前崩溃只留 staging 与 planned 记录，原 snapshot 不受影响；事件后、投影前崩溃由事件重建；结果 snapshot 与事件不一致时 fail-closed。自动门槛：bundle sealed 与 verified、base 精确等于 target.current_snapshot、lease 有效、touched paths 无 user/unknown dirty、无其他 open bundle、变更在 allowlist、三方零冲突、无 symlink/special/mode 变更、digest/base/scope 全通过、post-check 通过、风险 L0/L1。delete/rename、tree_swap、跨 workspace 根、L2 及以上 Asset 变更、lease 争用、未知 provenance、post-check 失败一律人工。

**CleanupPolicy。** 字段：policy_id、schema_version、scope（workspace、worktree、branch、scratch、artifact、snapshot、remote_sandbox）、trigger（on_release、on_attempt_terminal、on_task_terminal、ttl、startup_sweep、manual）、eligibility（lease_released、no_active_attempt、seal_complete、ownership_marker_match、path_contained、min_age、require_clean、require_pushed）、retention（keep_on_failure、keep_days、max_count、max_bytes）、actions（remove_worktree、prune_worktree_registry、delete_branch、delete_root、deregister、tombstone、gc_unreferenced、release_remote）、safety、sweep、audit。状态机 `scheduled → evaluating → eligible | retained | refused`；`eligible → deleting → deleted | delete_failed | quarantined`；失败按 backoff 重试。lease 到期只标 Attempt interrupted，不删 workspace；owner 退出写 lease-released；崩溃后只做只读 doctor 与 recoverable 标记，不自动 rmtree。

**删除与残留。** 删除前重读 receipt 与 marker，验证 lease 已释放、无 open bundle、无 in-flight merge、artifact 已落库；worktree 先 `git worktree remove`（不带 `--force`，除非 policy 显式允许 discard），再 `git worktree prune` 清 registry 残留；目录 rename 到 quarantine 后再删，或直接删但写 tombstone；branch 只在 require_pushed 与 fork 关系确认后删；remote sandbox 按 provider_resource_id 查询真实状态并写 cleanup/verify，provider 孤儿只报告与对账。残留类型至少含 staging/tmp、quarantine、未注册与已注册未 populate 的 worktree、orphan CAS、partial snapshot、remote sandbox/volume、会话临时目录与 handoff backup；每类要有 detection query，未知残留只报告不删除。snapshot GC 用同一 mark-sweep，roots 是 workspace receipt、活跃事件区间、pinned/audit 与 active shared_read，宽限期与 legal hold 同 artifact；ENOSPC 与 inode 耗尽要定义为 partial 或 failed，保留旧 snapshot 与 journal，不推进到 deleted。

**安全不变量。** root 用 realpath 做唯一 canon；拒绝相对路径、drive-relative、`..` 越界；containment 用 dev 与 ino 逐级 stat，不只比字符串；Windows 用 case-insensitive lexical fast path 加 8.3 长名短名校验；读取默认 lstat，最终 symlink 拒绝；symlink 恢复必须校验 target 在允许范围内或标 external_symlink；hardlink 读时校验 digest，跨租户不共享 inode；不恢复 setuid/setgid；xattr/ACL 记 digest，平台不支持时标 partial；uid/gid、atime/ctime 与 Windows ACL owner 默认 drop 并标 partial，需要保留时显式声明；secret 收集前做 allowlist、denylist、secret scan 与 MIME sniff，命中 quarantine；sealed 用独立 tenant 与密钥，禁跨租户 dedupe、自由文本 handoff 与普通日志。

### v1 修订候选

- §3 的 Workspace 行补 root 身份（canonical path、realpath_verified、dev、ino）、isolation 的 requested/actual/degraded_reason/capability_loss、ownership_kind 与 ownership_marker_ref、lease_id、state、snapshot_policy_id 与 cleanup_policy_id；Artifact 行补 artifact_id、manifest、kind 与 refs，并明确 Artifact 是内容寻址输出、Asset 是可版本化 harness 资产。
- §3 新增 WorkspaceLease、WorkspaceReceipt、WorkspaceSnapshot、ArtifactManifest、HandoffBundle、MergePolicy、CleanupPolicy 的对象行与最小状态机；状态迁移只由命令触发、事件确认；interrupted 归 Attempt，restored 归 RestoreReceipt。
- §5.6 把「只通过 Artifact、Task 与 Event 交接」落成 HandoffBundle 契约：默认 artifact-only；写 workspace 必须显式 workspace generation 加 exclusive lease；外部 Adapter 输出必须经 HandoffBundle 与 WorkspaceReceipt 导入；禁止共享可变 cwd。
- §12 的「定期快照」在 v1 原文中没有对象 schema；内核研究已经定义 EventLogSnapshot 与 ProjectionCheckpoint，WorkspaceSnapshot 是新增的第三类，需单独 ADR。补充 CAS 布局、引用表、artifact tombstone、两阶段 GC、workspace cleanup journal 与 ownership marker。
- §14 的 M1 原文是「一个真实任务从 task 到 artifact 全事件可重放；失败可恢复」；缺口不是「失败可恢复」这句话，而是缺少 workspace materialize/seal/restore、snapshot roundtrip、artifact manifest、handoff prepared/applying、merge conflict 与 cleanup journal 的负例。M2 增加 Host Adapter 的 handoff capability conformance。
- §11 增加路径身份（realpath 加 dev/ino 加 Windows 大小写与 8.3）、symlink 与 hardlink、submodule/LFS、权限位与 uid/gid、secret scan、sealed 产物六条不变量。
- GLOSSARY 把当前 Artifact（资产）条目改名为 Asset（资产），新增 Artifact（产物）为内容寻址输出；术语统一前，schema 与 API 不要用 Artifact 指资产。
- 新增 ADR：隔离模型默认、WorkspaceSnapshot manifest 格式、HandoffBundle 签名与 object closure、MergePolicy 自动门槛、Cleanup retention 与 snapshot GC；ADR 前这些字段不是稳定 API。

### 避免

- 不要把 Workspace 登记、workspace_id 或路径当所有权证明；删除前必须校验 owner marker 的 digest、dev、ino。
- 不要把 isolation.actual 直接抄 requested；不要静默降级，不可信任务不得降到 in_place。
- 不要用路径、slug 或 branch 名做身份；workspace_id 用 UUIDv7，root 创建后不可重写。
- 不要把 Git commit/tree 当完整 WorkspaceSnapshot；没有 coverage、excluded_paths、untracked/ignored 声明与事件水位的不算快照。
- 不要 per-tool 全量复制；默认 base 加每 Step delta 加 seal 时 full。
- 不要在未 quiesce 的 live workspace 上做 copy 并声称一致。
- 不要让多个 writer 共享可变 cwd；不要用「独立上下文」推断文件隔离。
- 不要把文本、path、Session id 或 worktreePath 当 handoff 凭证；HandoffBundle 只引用 Artifact 与 digest。
- 不要在 accepted 前清理源 workspace 或 artifact；不要重复 apply 有副作用步骤。
- 不要在没有 base snapshot 时叫 merge；不要用 fuzzy patch 匹配做自动合并；user 或 unknown dirty 必须人工。
- 不要把 manifest 的 path 当字节证明；不要只存路径不存 sha256 与 size。
- 不要在 manifest 摘要里包含 manifest_digest 或 signature 本身；不要先写 Receipt 再补事件。
- 不要跨 tenant 或跨 sealed 边界自动 dedupe；不要用已知 digest 探测存在性。
- 不要恢复 setuid/setgid、symlink 或 special；xattr/ACL 不支持时标 partial。
- 不要删除 unowned、external、leased 或有 open handoff 的对象；不要用 rmtree(ignore_errors) 当清理。
- 不要把 restore、replay、resume、retry、rewind 混成一个动作；restore 不生成 ReplayReceipt。
- 不要把 Artifact 当 Asset；GLOSSARY 修订前不要在 schema 或 API 用 Artifact 指资产。

### 开放问题

- Workspace 是 per-Attempt 还是 per-Run 长期复用？项目根、实验根与任务根如何分层？
- Snapshot 默认粒度选每 Step 还是每 mutating tool？大型 monorepo 的条目与字节阈值、backpressure 与快照窗口如何定？
- Manifest 用 flat 还是 hierarchical Merkle？canonical JSON 用 JCS 还是 CBOR？xattr 与 ACL digest 的跨平台稳定性如何保证？
- WorkspaceLease 的 TTL 与心跳默认值；长工具如何续租；暂停是冻结 expires_at 还是释放 lease。
- 多 daemon 与多主机下 workspace lease 如何实现？SQLite 单写加文件锁是否足够，还是需要外部队列或服务型数据库。
- Git worktree 的 base 默认取 pinned commit、origin/default 还是当前 HEAD；未推送提交与 dirty 的默认策略。
- 非 Git workspace 的 copy 配额、exclude 默认集与 secret 扫描由 Kernel、Adapter 还是用户负责。
- Overlay 的平台支持矩阵与 whiteout、hardlink、xattr 语义；是否进入 M2。
- Submodule、nested repo 与 LFS 的默认：external_ref、pointer-only 还是拒绝创建 workspace。
- Handoff 签名的密钥分发、跨 tenant 授权与 durable mailbox；发送方与接收方谁持有长期密钥。
- Merge 的 base 不可用时是否只允许 overwrite；二进制、重命名与同路径冲突的 UX 与审批路径。
- Cleanup 的 retention 默认值、legal hold、sealed 删除与审计保留如何平衡。
- Remote provider 资源对账的责任与超时策略；provider 孤儿是否计入成本与配额。
- WorkspaceReceipt 是否暴露给用户与 API，还是只作内部投影；receipt 重建失败如何向用户披露。

### 证据缺口

- 五个钉版均未找到工作目录级 lease、owner heartbeat 或 fencing；DSH 只有 Session 日志 kernel lease，RSIHub flock 仅本机，Codex owner 记录明确不是 exclusion。
- 五个钉版均未找到通用 ArtifactManifest、artifact-to-artifact lineage DAG、refcount 或 GC；DSH attachment 无 GC，Harbor manifest 无 hash，RSIHub 靠 Git/archive。
- 五个钉版均未找到跨 workspace/worktree 的 merge、rebase、cherry-pick 或三方合并；Codex git apply --3way 只作用于单树。
- 五个钉版均未找到 workspace 级 crash-safe cleanup journal；DSH pendingMutation 只覆盖 registry 两写，Harbor retry 用 rmtree(ignore_errors)。
- 未找到 xattr、ACL、uid/gid 与时间戳的捕获与恢复实现；未在 Windows 或 macOS 实机执行验证。
- Harbor artifact manifest 非原子写且无 sha256/size/media_type；多服务同路径冲突 first-wins，regrade 只检查存在与类型。
- DSH workspace-changes 临时目录崩溃残留是 inference：代码只有 dispose 删除路径，未找到启动清扫。
- Codex 未 populate 的 worktree 会被 list 过滤、受管 remove 依赖 list，是代码路径推导的 inference，未做 kill -9 测试。
- Claude Code 为还原源码且无测试文件；ReviewArtifactTool 被裁成 null stub，真实 artifact schema 与权限不可考。
- RSIHub 为无 tag 浅克隆 d655429；candidate snapshot 的 binary、submodule、empty-dir 行为未测，ignored untracked 按设计排除。
- 未审计 packages/storage/storage-domain、SSH/remote fs、Codex Desktop 的 worktree auto-cleanup 与 Harbor provider SDK 内部 digest。
- 本轮未运行任何克隆仓库代码、测试或脚本；test-confirmed 仅指阅读仓库内测试断言。
- RSI 尚未实现；WorkspaceSpec、WorkspaceSnapshot、ArtifactManifest、HandoffBundle、MergePolicy、CleanupPolicy 的字段与状态机是 inference，需要 spec 评审与状态机、重放、崩溃注入测试验证。
- GLOSSARY 的 Artifact 定义与 v1 §3 的 Artifact/Asset 区分冲突未解决；术语统一前，workspace 与 artifact 研究会持续混用。
- Snapshot 与 restore 的实际成本、压缩收益和大仓库表现未做基准；所有阈值是候选起点，不是不变量。
- sparse checkout、CRLF/Git filter、submodule/LFS、跨主机 ArtifactTransfer、worktree registry prune、ENOSPC、snapshot GC、artifact 访问控制与 uid/gid 恢复，均只建了候选字段，未找到参考实现可直接借用。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| DSH Workspace 是项目登记，删除不删目录，登记不产生所有权 | DSH `packages/workspace/workspace/src/spec.ts:24-30`、`src/index.ts:238-244,585-629`、`tests/workspace.spec.ts:514-535`、`README.md:77-79` | code-confirmed |
| DSH 写边界来自 sandbox policy 的 session cwd | DSH `packages/sandbox/sandbox-policy/src/index.ts:164-169` | code-confirmed |
| DSH worktree 只取本地 commit、不复制 dirty、禁用 filter、保留不清理 | DSH `packages/experimental/worktree/README.md:1-90`、`src/index.ts:107-175` | doc-confirmed + code-confirmed |
| DSH 每 turn 抓 baseline/stopping，覆盖 tracked 修改与 untracked 非 ignored；summary 只在 Host | DSH `packages/deliverables/workspace-changes/src/recorder.ts:127-210`、`src/git.ts:143-171`、`README.md:80-95` | code-confirmed + doc-confirmed |
| DSH 附件 sha256 去重与读取校验 | DSH `packages/attachment/attachment-local/src/store.ts:191-228,424-448`、`file-store.ts:141-185` | code-confirmed |
| Codex 托管 worktree、remove 拒绝 ignored、Desktop 保留 15 | Codex `codex-rs/worktree/src/lib.rs:62-166,284-329`、`src/settings.rs:13-89` | code-confirmed |
| Codex owner 记录不是 exclusion | Codex `codex-rs/worktree/src/metadata.rs:49-86`、`codex-rs/tui/src/worktree_browser.rs:1` | code-confirmed |
| Codex apply-patch 默认跟随 symlink，单树 fuzzy 应用 | Codex `codex-rs/apply-patch/src/lib.rs:54-70`、`src/seek_sequence.rs:12-80`、`codex-rs/git-utils/src/apply.rs:30-120` | code-confirmed |
| Claude worktree 分支、sparsePaths、`.worktreeinclude`、Exit 只有 keep/remove | Claude `src/utils/worktree.ts:240-374,378-504`、`src/tools/ExitWorktreeTool/ExitWorktreeTool.ts:30-44,190-217` | code-confirmed |
| Claude file history 每消息、最多 100、仅已编辑文件 | Claude `src/utils/fileHistory.ts:54,198-342` | code-confirmed |
| Claude agentToolResult 无 artifact ref；worktreePath 在文本 trailer | Claude `src/tools/AgentTool/agentToolUtils.ts:227-258`、`AgentTool.tsx:1323-1343` | code-confirmed |
| RSIHub candidate snapshot 用私有 index 与 write-tree/commit-tree | RSIHub `src/evolve/candidate/snapshot.py:25-63` | code-confirmed |
| RSIHub agent_handoff 有 journal、staging、backup、digest、symlink 拒绝与崩溃测试 | RSIHub `src/evolve/agent_handoff.py:27-137`、`tests/test_agent_handoff.py:14-61` | code-confirmed + test-confirmed |
| RSIHub repair 只清 clean managed worktree | RSIHub `skills/evolve-agent/references/workspace-contract.md:242-259`、`src/evolve/patching.py:94-144` | doc-confirmed + code-confirmed |
| Harbor artifact manifest 只有路径/类型/状态，无 hash | Harbor `src/harbor/models/trial/artifact_manifest.py:6-21`、`src/harbor/trial/artifact_handler.py:140-175` | code-confirmed |
| Harbor handoff 是 session resume，不恢复 sandbox 文件 | Harbor `docs-mintlify/jobs/handoff.mdx:28-42` | doc-confirmed |
| Harbor per-trial environment 默认 delete，retry rmtree | Harbor `src/harbor/models/trial/config.py:219-232`、`src/harbor/trial/queue.py:194-232` | code-confirmed |
| Harbor Vercel snapshot 是 project-scoped 构建缓存 | Harbor `src/harbor/environments/vercel/scope.py:114-127`、`snapshots.py:148-228` | code-confirmed |
| RSI v1 的 Workspace/Artifact 字段与 M1 退出标准 | [架构 v1](../plans/2026-11-01-rsi-architecture-v1.md):64-83,126-134,227-234,248-258 | RSI 文档 |
| GLOSSARY 把 Artifact 叫资产，与 v1 的 Artifact/Asset 冲突 | [术语表](../GLOSSARY.md):55 | RSI 文档 |

## 适用边界

- 本文基于 DSH 0.2.1-rc.5、Codex 0.163.0、Claude Code 999.0.0-restored、RSIHub d655429、Harbor 0.25.0 与 RSI 文档的静态阅读；未运行克隆代码，未做故障注入、并发实验或性能基准。
- 版本钉在任务所列发行版与 commit；Claude Code 是还原构建，其路径与行为不等于某个发行版的逐行事实；RSIHub 是无 tag 浅克隆。
- 「未找到」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现。
- 结论适用于本地优先、SQLite 单写者加 CAS、单 provider 起步的 RSI v1；多租户、云端同步、多 daemon 并发与跨宿主传输不在本轮证据范围。
- 文中 WorkspaceSpec、WorkspaceLease、WorkspaceReceipt、WorkspaceSnapshot、ArtifactManifest、HandoffBundle、MergePolicy、CleanupPolicy 与 ArtifactTransfer 均为候选；v1 仍是 draft，字段、状态词表与 M1 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../references/SOURCES.md)；本文只引用机制，不复制代码。