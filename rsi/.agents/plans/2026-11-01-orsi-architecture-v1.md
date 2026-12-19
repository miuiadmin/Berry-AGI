# ORSI 架构 v1：事件源的 Agent runtime 与内建 RSI

Type: spec
Status: draft
Updated: 2026-12-19

一句话说明：ORSI 是一个以事件日志为唯一事实源、确定性内核调度、能力化运行时执行、进程化适配器扩展、内建 RSI 闭环的 Agent runtime；CLI 是控制面，Host Adapter 是外部 Agent 的执行器，资产与评测贯穿两者。

## 0. 决策摘要

- **形态**：完整 Agent runtime + RSI 改进层；CLI 是控制面，`orsi serve` 是长任务与事件流的常驻面，SDK 与 MCP 是同一协议的绑定。
- **内核**：事件源、确定性状态机、调度器、预算与策略、能力注册表、内容寻址资产库；内核不调用任何模型。
- **运行时**：planner/executor、Context Engine、Model Gateway、Tool Runtime、Agent Runtime（内部子 Agent 与外部 Host Adapter）。
- **RSI**：RSI 不是外挂服务，而是同一 runtime 上的一等任务类型；观察、诊断、提案、评测、应用、监控、回滚都走同一事件日志与门禁。
- **适配器**：JSON-RPC 2.0 over stdio 的独立进程，manifest 声明能力；核心不 import 适配器代码，不出现宿主专有分支。
- **存储**：SQLite WAL 存事件与投影，文件系统内容寻址存资产；本地优先，可导出、可重放、可审计。
- **栈**：Rust 实现内核、CLI 与 daemon；TypeScript 提供 SDK 与第一方适配器；适配器协议允许任意语言。
- **信任**：能力化最小权限、进程隔离、沙箱、签名 bundle、本地信任根、审批 fail-closed；模型输出永远不是权限来源。

这是架构决定稿；实现细节可走 ADR，但以下不变量与分层不在实现中随意改写。

## 1. 设计原则

1. **一个内核，多种表面**：内核只暴露一种协议；CLI、daemon、SDK、MCP 都是同一种协议的客户端，不各自实现一套语义。
2. **确定性内核，随机性工作者**：状态机、调度、预算、权限、哈希与回滚是确定性的；模型与工具是随机性的，只能通过事件与资产影响状态。
3. **事件是唯一事实源**：所有状态变化先写事件，再更新投影；任何 UI、报告、评测与审计都从事件与资产重建。
4. **一切输出都是资产**：计划、上下文、工具结果、交付物、评测报告、提案、经验条目都有内容哈希与 provenance；状态只引用资产 ID。
5. **能力声明，不推断**：工具、模型、Agent 与适配器声明能力、输入输出 schema、成本、副作用与权限；内核按能力路由，绝不按名字分支。
6. **适配器进程化**：适配器是独立进程，通过 JSON-RPC 通信；核心不加载第三方代码，不共享进程内存，不依赖语言 ABI。
7. **RSI 是一等任务**：改进作业与用户任务共用同一 runtime、同一事件日志、同一预算与门禁；评测作业是沙箱任务，提案是资产，应用与回滚是事件。
8. **最小权限与 fail-closed**：副作用工具、网络、文件写入、外部发送都需要能力许可与审批；不确定时拒绝，不静默降级。
9. **本地优先、可回滚**：默认本地存储与本地模型/工具；每个资产变更可定位、可审计、可回滚，外部副作用必须有幂等键与回执。
10. **无宿主分支**：核心不知道 Claude Code、Codex、DSH、Qoder、WorkBuddy 的存在；所有宿主差异在 Host Adapter 与 CapabilitySet 中。

## 2. 分层架构

```text
┌──────────────────────────────────────────────────────────────┐
│ Surfaces: CLI / orsi serve / SDK / MCP                       │
└───────────────────────────┬──────────────────────────────────┘
                            │ 同一协议（JSON-RPC / HTTP+SSE）
┌───────────────────────────▼──────────────────────────────────┐
│ Kernel: 状态机 / 事件日志 / 调度 / 预算 / 策略 / 能力注册表    │
│         / 内容寻址资产库 / 审批 / 审计                         │
└───────────────┬──────────────────────────────┬───────────────┘
                │ 事件与命令                    │ 投影与查询
┌───────────────▼──────────────┐   ┌───────────▼───────────────┐
│ Runtime                      │   │ RSI                        │
│ Planner / Executor           │   │ Observe / Diagnose         │
│ Context Engine               │   │ Propose / Evaluate         │
│ Model Gateway                │   │ Apply / Monitor / Rollback │
│ Tool Runtime                 │   │ Experience Library         │
│ Agent Runtime                │   └───────────┬───────────────┘
└───────────────┬──────────────┘               │
                │ 能力调用                      │ 资产与证据
┌───────────────▼──────────────────────────────▼───────────────┐
│ Adapters: Host / Model / Tool / Storage / Telemetry / Eval   │
│ 每个适配器是独立进程，JSON-RPC 2.0，manifest 声明能力         │
└──────────────────────────────────────────────────────────────┘
```

RSI 与 Runtime 不是上下级：两者都通过 Kernel 提交命令、读取事件、写入资产。RSI 的评测作业本身也是 Runtime 的任务；Runtime 的轨迹是 RSI 的输入。

## 3. 核心对象

| 对象 | 含义 | 关键字段 |
|---|---|---|
| Task | 用户或系统提交的一件工作 | id、goal、inputs、budget、policy、status、parent |
| Plan | 对 Task 的显式计划 | plan_id、steps、dependencies、acceptance、version |
| Run | 一次 Task 执行 | run_id、task_id、attempt、status、started_at、ended_at |
| Attempt | Run 的一次尝试 | attempt_id、run_id、lease、heartbeat、failure_cause |
| Step | Plan 中的一个可调度单元 | step_id、kind、capability、inputs、outputs、budget、status |
| Workspace | 隔离的执行目录 | workspace_id、root、isolation、owner、cleanup |
| Artifact | 内容寻址的输出 | sha256、media_type、provenance、size、refs |
| Event | 不可变事实 | seq、type、actor、task/run/step、payload、prev_hash、hash、time |
| Asset | 可版本化的 harness 资产 | kind、version、manifest、targets、eval_refs、provenance |
| Proposal | 一次候选变更 | proposal_id、assets、diff、predicted_effect、evidence、status |
| Eval | 一次评测作业 | eval_id、contract_id、task_set、baseline、candidate、report |
| Adapter | 一个能力提供者 | id、kind、manifest、capabilities、process、health |

Step 类型只允许六种：`model`、`tool`、`agent`、`human`、`workflow`、`eval`。新增执行语义必须新增 Step 类型并走架构评审，不能在 `tool` 里藏一个隐式循环。

状态机的最小集合：Task `created → planning → running → waiting → succeeded | failed | cancelled`；Run `started → running → waiting → succeeded | failed | cancelled`；Step `pending → ready → running → succeeded | failed | skipped | cancelled`；Proposal `draft → evaluating → approved | rejected → applied → rolled_back`。

## 4. Kernel

Kernel 是唯一可以改变持久状态的地方。它不调用模型、不执行工具、不解析宿主配置。

- **事件日志**：append-only，按 `seq` 单调递增；每条事件有 `prev_hash` 与 `hash`，形成可校验的链；写入与投影在同一 SQLite 事务中完成，崩溃后可重放。
- **状态机**：所有状态迁移由命令触发、由事件确认；非法迁移直接拒绝，不通过异常静默跳过。
- **调度器**：按依赖、优先级、能力与预算选择 ready step；用 lease 与 heartbeat 防止重复执行；支持暂停、恢复、取消、超时与重试。
- **预算**：四层预算（step、run、task、day/round），每条记录 `enforced_by`；预算耗尽产生明确事件，不把失败混成成功。
- **策略与审批**：能力许可、副作用等级、审批等级、网络/文件/外部发送策略、trust tier；审批 fail-closed。
- **能力注册表**：工具、模型、Agent、适配器的能力、schema、成本、副作用、限制；内核只按能力路由。
- **资产库**：内容寻址、manifest、版本、provenance、引用计数；写入幂等，删除走 tombstone。
- **审计**：事件链、操作者、审批证据、哈希；导出为可校验的审计包。

Kernel 的验收标准：相同的命令序列在任意时刻重放，得到相同状态；任何外部副作用都能追到事件、资产、审批与回执。

## 5. Runtime

Runtime 把 Plan 变成执行。它不决定“是否允许”，只执行 Kernel 已授权的 step。

### 5.1 Planner

Planner 是模型驱动的，但输出必须是强类型 Plan：步骤、依赖、能力、输入、输出、预算、验收标准。Plan 先写入事件与资产，再由 Kernel 校验与调度；不能边想边执行。

Planner 的能力：任务分解、能力选择、风险标注、预算估计。它看不到 sealed 评测数据，也不能直接写 canonical 资产。

### 5.2 Executor

Executor 是确定性循环：取 ready step → 构建 Context → 调用能力 → 写事件与资产 → 更新 step 状态。它不自由决定下一步，下一步由 Plan 与调度器决定。

### 5.3 Context Engine

Context 由类型化块组成：task、plan、artifact、memory、skill、tool result、policy、approval。每块有来源、版本、token 估计、优先级与可裁剪性。Context Engine 负责检索、去重、压缩、预算与 provenance；不把隐藏状态塞进 prompt。

### 5.4 Model Gateway

统一模型调用：provider、model、capability、context window、tool calling、streaming、cost、latency、retry、fallback。模型是 Adapter，不是核心分支；模型输出只是候选，Kernel 不信任其自报完成。

### 5.5 Tool Runtime

工具执行在隔离进程中运行：文件、shell、浏览器、MCP、HTTP、脚本。每个工具有能力声明、输入输出 schema、副作用等级、超时、网络策略与产物收集。副作用工具必须有幂等键、回执与 result_unknown 语义。

### 5.6 Agent Runtime

Agent step 有两种执行器：

- **内部子 Agent**：同一 Runtime 的嵌套 Task/Run，独立上下文，通过 Artifact 交接，不共享隐藏对话。
- **外部 Host Adapter**：把 step 委派给 Claude Code、Codex、DSH、Qoder、WorkBuddy；通过 Adapter Protocol 注入任务、收集事件与产物，不修改宿主二进制。

多智能体拓扑只允许显式模式：DAG、lead + workers、planner / worker / judge、map-reduce。禁止自由聊天的 Agent 群；Agent 之间只通过 Artifact、Task 与 Event 交接。

## 6. RSI

RSI 是 ORSI 的一等任务类型，不是旁路服务。每次改进都是一个 Task，包含自己的 Plan、Run、Attempt、Eval 与审批。

### 6.1 闭环

`Observe → Diagnose → Propose → Evaluate → Gate → Apply → Monitor → Rollback`

- **Observe**：从事件日志与资产中抽取轨迹，归一化为 TraceEvent；来源包括内部 Runtime、外部 Host Adapter、工具与用户纠正。
- **Diagnose**：失败分类、归因、置信度；区分提示词缺口、缺技能、工具误用、上下文丢失、验证缺口、流程低效。
- **Propose**：生成候选资产变更（单资产或显式 bundle），记录 hypothesis、predicted_effect、风险与成本。
- **Evaluate**：在沙箱任务中运行 EvalContract；四态 PASS/FAIL/UNVERIFIED/UNSCORED；基线、候选、覆盖率、方差、成本与泄漏检查。
- **Gate**：按风险等级审批；默认 L2，TOOL_CONFIG 默认 L3，v1 禁止自动应用副作用型 TOOL_CONFIG。
- **Apply**：stage → validate → atomic swap → 事件；内容哈希区分受管文件与用户手写文件。
- **Monitor**：应用后的真实轨迹回归；触发自动回滚或人工复核。
- **Rollback**：恢复到上一个已验证版本；保留失败证据与审计。

### 6.2 证据与归因

- **EvalContract** 绑定候选树与基线树哈希、任务集版本、run id、环境指纹、judge 版本、预算与重试策略。
- **四层词表**：task verdict、trial outcome、eval outcome、candidate verdict；缺 trial 记 0、分母固定，coverage 不足整次 UNSCORED。
- **Proposal ledger**：component、hypothesis、predicted_effect、diff、cost、verdict、run_id、evidence；单次单类型 mutation 才允许资产级归因，bundle 必须显式标注。
- **Experience library**：cue、lesson、evidence、confidence、scope、owner、expires_at、supersedes；证据不足写 NO_ENTRY；每个任务从 H0 重启，库只作参考。
- **Judge 隔离**：只给候选产物、任务输入、可观测证据；不给提案理由、另一个臂、gold、sealed、实现者私有推理。

### 6.3 RSI 作用于两层

- **ORSI 自己的 harness**：运行时自己的 planner prompt、context 策略、工具描述、子 Agent 配置、记忆与工作流，也是资产，也能被 RSI 改进。
- **外部 Agent 的 harness**：通过 Host Adapter 注入 skills、rules、hooks、MCP、memory；RSI 读取宿主事件，改进后写回宿主扩展点。
- 两层的资产、评测与回滚共用同一套模型；差异只在 Adapter 的注入与事件方言。

## 7. Memory 与资产

Memory 是四层资产：`fact`、`observation`、`experience`、`skill`。每条记录使用统一 envelope：

`kind`、`layer_owner`、`scope`、`write_grant`、`owner`、`evidence`、`valid_from/valid_to`、`recorded_at/observed_at`、`confidence`、`conditions`、`supersedes`、`status`、`expires_at`、`content_hash`、`eval_refs`、`derived_from`。

- `scope` 管生命周期与检索分区；`write_grant` 管来源许可；二者不能混用。
- 写权：用户直述高于 Agent 经验，Agent 经验高于外部/系统；cron、heartbeat、subagent 不得形成 trusted fact。
- 证据：quote 可定位、数字严格一致；密钥、恢复码、一次性快照硬拒绝；PASS 与 FAIL 都可学习，但 FAIL 不得记成 verified success。
- 生命周期：expires_at、supersede 链、archive 清索引保证据、forget 走删除闭包加 tombstone。
- 分区：默认按 `tenant/project/agent` 分区；跨 Agent 共享默认关，迁移走显式 bundle 与重新验证。

资产类型：Skill、Prompt Fragment、Workflow、Memory、Eval Suite、Tool Config、Runtime Policy。每个资产有 manifest、version、targets、requires、content hash、provenance、eval_refs。资产可以指向外部 Agent 的扩展点，也可以指向 ORSI Runtime 的内部组件。

## 8. Adapter Protocol

所有适配器是独立进程，JSON-RPC 2.0 over stdio。manifest 文件 `orsi-adapter.json` 声明：`id`、`kind`、`protocol`、`version`、`capabilities`、`limits`、`permissions`、`artifacts`。

生命周期：

1. `initialize`：交换协议版本、能力、限制、宿主/提供者信息；未知能力忽略，缺失能力视为不具备。
2. `describe`：返回 manifest 与当前健康状态。
3. `detect`：探测宿主/模型/工具是否存在、版本、配置根、trust 状态。
4. `plan`：对给定 step 生成确定性执行计划；计划必须可复现。
5. `apply`：执行注入/调用；必须幂等，记录 before/after 哈希。
6. `probe`：验证加载或连通性；分为免费探测与起进程握手。
7. `events`：流式返回事件；核心负责去重、归一与入库。
8. `health` / `shutdown`：健康检查与优雅退出。

适配器种类：Host、Model、Tool、Storage、Telemetry、Eval、Distribution。Host Adapter 额外提供 CapabilitySet、install/uninstall、canary、配置补丁与事件方言。

约束：核心不 import 适配器代码；适配器不直接写 Kernel 数据库；所有状态变化通过 JSON-RPC 命令与事件；第三方适配器必须签名、沙箱化、最小权限；适配器崩溃不能拖垮 Kernel。

## 9. Surfaces

- **CLI**：`orsi init`、`run`、`resume`、`status`、`cancel`、`trace`、`assets`、`eval`、`propose`、`apply`、`rollback`、`adapters`、`doctor`、`serve`、`version`。
- **Daemon**：`orsi serve` 提供长任务、事件流、审批与多客户端；与 CLI 共用同一协议。
- **SDK**：TypeScript 优先，薄客户端；同一协议，不复制实现。
- **MCP**：只读工具面与受限操作，不承担安装、评测门禁与审批。

CLI 契约：stdout 只输出一个 envelope；流式命令输出 JSONL；日志走 stderr；退出码 0 成功、1 负结果、2 用法/版本不匹配、3 宿主缺失或不信任、4 需审批、5 可重试失败、130/143 中断；所有写操作有 `--dry-run`、幂等键与 before/after 哈希。

## 10. 分发与信任

- **Bundle**：manifest、content hash、签名、兼容版本、依赖、权限；资产 bundle 与适配器 bundle 分开。
- **Trust tier**：official、verified、community、local；安装时显式选择，默认拒绝未签名第三方代码。
- **InstallLedger**：files、sha256、ownership（whole/partial/shared）、config_patches（before/after hash）、backup_dir、tombstone、orsi_version。
- **卸载**：只删哈希匹配且 ownership=whole 的文件；配置补丁按 JSON pointer/TOML 路径反向恢复；无记录文件不动。
- **Conformance**：plan 确定性、apply 幂等、哈希守卫、正负 canary、卸载零残留、hook 崩溃 fail-open、stdout 纯净、退出码映射、版本漂移。
- **撤销**：bundle 可 revoke；已安装实例在下次 doctor 时标记并给出回滚路径。

## 11. 安全与治理

- **能力权限**：文件、网络、shell、外部发送、模型、记忆写入、资产应用分别授权；最小权限。
- **沙箱**：工具与适配器默认在 OS 级沙箱中运行；容器可选，不是唯一实现。
- **秘密**：secret broker 注入，不进入 prompt、argv、日志、事件与资产；采集时模式化擦除。
- **Prompt injection**：外部内容标记为不可信；工具输出、网页、文档、MCP 资源都经过边界检查；模型不能凭文本获得权限。
- **审批**：本地信任根、显式用户动作、审批 token 走 stdin 或受限文件；无人值守只产 draft。
- **预算**：token、时间、费用、并发、轮次；超限产生事件并停止，不静默继续。
- **审计**：事件链、审批证据、资产哈希、回滚记录；append-only，可导出。

## 12. 存储与并发

- **SQLite WAL** 存事件、投影、索引、租约、审批与预算；单文件、跨平台、无服务。
- **内容寻址文件库** 存 artifact 与 asset；路径按 sha256 分片；manifest 与 refs 在 SQLite。
- **事件链**：`seq`、`prev_hash`、`hash`；定期快照；重放从快照 + 事件恢复。
- **并发**：lease + heartbeat；单写者事件日志；读投影可并发；冲突用 compare-and-swap 与显式重试。
- **崩溃恢复**：未完成 attempt 标记 interrupted；半成品不计入；resume 从最近 checkpoint 继续。
- **导出/同步**：事件日志与资产可导出；云端同步是后续能力，不改变本地真相源。

## 13. 推荐技术栈

- **Kernel / CLI / daemon**：Rust。单二进制、确定性、进程监督、跨平台、性能与安全边界清晰。
- **SDK / 第一方适配器**：TypeScript。生态成熟、迭代快；Host Adapter 可以用 Node/Bun 打包。
- **协议**：JSON-RPC 2.0 over stdio；daemon 用 HTTP + SSE；schema 用 JSON Schema。
- **存储**：SQLite WAL + 文件系统 CAS。
- **可观测性**：OpenTelemetry 导出可选；本地事件日志是主真相源。
- **测试**：Rust 单元/属性测试、协议 conformance、适配器 canary、事件重放、评测校准。
- **许可**：核心与第一方适配器采用 Apache-2.0；第三方适配器独立许可与签名。

选择 Rust 的理由不是性能，而是把「确定性内核、进程隔离、单二进制分发、崩溃恢复」做成结构性优势；适配器协议保证任何语言都能接入，不把生态锁在 Rust。

## 14. P0 里程碑

| 里程碑 | 范围 | 退出标准 |
|---|---|---|
| M0 内核骨架 | 事件日志、状态机、SQLite 投影、CAS、CLI `init/version/doctor`、Adapter Protocol 握手 | 命令序列重放得到相同状态；适配器握手与能力声明通过 conformance |
| M1 Runtime 纵切 | Planner/Executor、Context Engine、Model Gateway、Tool Runtime、单 Agent 任务、事件与资产 | 一个真实任务从 task 到 artifact 全事件可重放；失败可恢复 |
| M2 外部宿主与评测 | Claude Code Host Adapter、canary、EvalContract、10 条任务池、四态判定 | 正负 canary 通过；10 条任务基线可重复；评测报告可校验 |
| M3 RSI 闭环 | Observe/Diagnose/Propose/Evaluate/Apply/Monitor/Rollback、Proposal ledger、Experience library | 一次真实改进被评测、审批、应用、回滚；无静默变更 |
| M4 多智能体与多宿主 | 多 Agent 拓扑、Codex/DSH Host Adapter、分发与信任分级 | 同一资产在至少两个宿主生效；卸载零残留；跨宿主迁移可评测 |

P0 的起手顺序是 M0 → M1 → M2 → M3；M4 与前三阶段并行探索，但不阻塞首个可信闭环。每个里程碑都必须有 conformance 与事件重放测试，不以演示通过为标准。

## 15. 非目标与边界

- 不做模型训练、权重、推理服务。
- 不做以聊天为中心的独立产品；CLI/TUI 与控制面优先。
- 不做无审批的无限自治；副作用工具默认 fail-closed。
- 不做跨租户默认共享记忆；共享必须显式授权并可撤销。
- 不在 Core 里写宿主专有分支；宿主差异只在 Adapter。
- 不把第三方适配器当可信代码；默认沙箱、签名与最小权限。
- 不承诺跨 Agent 行为完全等价；能力差异必须显式降级与披露。

## 16. ADR backlog

以下细节留待实现期 ADR，不阻塞本架构：

- 沙箱实现：macOS sandbox-exec、Linux bubblewrap、Windows Job Object/AppContainer 的跨平台抽象。
- 事件 schema 演进与兼容策略。
- 适配器签名、密钥轮换与撤销分发。
- 云端同步与团队共享的冲突模型。
- TUI/编辑器集成的优先级。
- Windows 路径、文件锁与进程信号语义。
- 模型供应商的流式工具调用差异。
- 大规模事件日志的分片与归档。

## 17. 与 v0 的关系

本文件取代 v0 架构草案（`2026-10-31-orsi-architecture.md`，已翻 superseded）中「ORSI 不接管用户入口、不做 Agent runtime」的范围假设；v0 的 RSI 闭环、资产模型、Adapter Contract、证据包与评测协议仍然有效，作为本架构的子系统保留。v0 文档保留为历史，历史关系与决策因果见 [架构 v1 实现笔记](../notes/implemented/architecture/2026-11-01-architecture-v1.md) 与 [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)。