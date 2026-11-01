# CLI 核心与适配器架构研究

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：验证「CLI 核心 + 渠道器」是否成立，结论是 CLI 应作控制面、核心应是同一契约背后的库、每个宿主一个薄 Host Adapter；「渠道器」不能同时指宿主适配、分发渠道与产品集成面。

> 范围变更（2026-11-01）：创始人决定 ORSI 同时实现完整 Agent runtime。本文「ORSI 不做用户任务编排器」的边界结论已被取代；CLI 控制面、四层切分与 Adapter 契约仍然有效，runtime 需要作为新增层纳入 v1 架构。见 [范围决策笔记](../notes/implemented/architecture/2026-11-01-orsi-scope-decisions.md)。

## 问题

用户提出：ORSI 的核心做成 CLI，方便引入其他产品；核心保持通用，另做「渠道器」适配不同渠道。本调研回答：

1. CLI 是否适合作为 ORSI 的核心产品形态？
2. 「核心 + 渠道器」的切分是否成立，边界应该划在哪？
3. 渠道器适配的是 Agent 宿主、分发渠道，还是其他产品的集成面？
4. CLI 与 library、MCP、daemon、native plugin 各自适用什么条件？
5. 这条路线在什么情况下会失败，P0 先验证什么？

## 方法与来源

- 编排：Workflow 运行 9 个 agent。4 个子课题各一个深度分析 agent 与一个独立核验 agent，最后 1 个综合 agent；Markdown 输出。
- 材料：本机 git 2.54.0、gh 2.102.0、docker 29.8.2、kubectl 1.33.9 的实际命令输出；Terraform、OpenTelemetry、LSP、MCP、Dagger、Nx、Bazel、ESLint、Prettier 的官方文档；`参考项目/` 中的 Hermit、teamai-cli、SkillsGate、spec-kit、superpowers、Harness²、Raven；[宿主能力探测](2026-11-01-host-probe-and-eval-instrumentation.md) 与 [P0 协议深研](2026-11-01-p0-protocols.md)。
- 证据等级：verified（本机执行或源码）、docs（官方文档）、inference（推断）、unknown；核验 agent 尝试推翻架构判断，并纠正了三处先例误读。
- 未实现 ORSI CLI，未做跨宿主安装，未接第三方产品；本文是架构候选，不是已定决策。

## 结论

### Thesis

**ORSI 应该做 CLI 核心，但不应该做把宿主适配与分发合并的「渠道器」。**

CLI 是面向人、CI 与其他产品的主契约；MCP 承担只读次契约；SDK 是同一契约的进程内绑定；核心是同一契约背后的库。每个宿主一个薄 Host Adapter；分发源与产品嵌入面各自独立。

关键是把「CLI vs library」与「进程内 vs 进程外」拆成两个独立决策，不要用一个词同时回答。先例支持 CLI 作控制面，不支持把全部逻辑塞进 CLI。

### 先例给出的共同模式

通用先例沿三条轴切分，不是「一个 CLI 装下全部」：

- **命名空间**：git 的 `git-<command>`、gh 的 `gh-` 扩展、kubectl 的 `kubectl-<name>`、docker CLI 的 `~/.docker/cli-plugins/docker-*`。扩展身份由可执行文件名或 manifest 条目决定，核心不做特例分支。
- **协议**：LSP 在 `initialize` 交换 Client 与 ServerCapabilities，「缺失即不具备」，未知能力忽略且不得使初始化失败；MCP 用 `protocolVersion` 与能力协商，只可使用已协商项。
- **运行时 RPC 或模块加载**：Terraform provider 是独立进程走 RPC，协议 major 是兼容边界、minor 只增；Dagger 模块走工作区与 lock；Bazel 用 bzlmod 与 MVS 选单一版本；ESLint、Prettier 是同进程插件。

共同不变量只有两个：核心持有稳定的窄腰（命令与配置、调度、账本）；可变部分放在进程外或可替换边界内。

版本协商分三档：无协商（git、kubectl、gh、docker CLI 插件，靠命名与 PATH）、能力协商（LSP、MCP、credential helper）、协议加锁（Terraform、OTel、Bazel，major 边界加哈希）。降级几乎都靠「能力不存在就不调用」，而不是运行时回退。

安装与取件并非系统性外包：gh、Terraform、Codex 都会自己取件；docker CLI 插件有 Features 能力表；MCP 当前规范是 2026-07-28，已取消 initialize 握手，改为每请求携带版本加 `server/discover`，2025-11-25 及更早才是 legacy；OpenTelemetry 的稳定核心是集体版本化，contrib 才独立版本。

### 四层边界

| 层 | 职责 | 不做什么 |
|---|---|---|
| **Core** | 资产库、TraceEvent 归一化、EvalContract 与报告、提案与归因、审批治理、安装账本编排 | 不出现宿主专有分支；不做宿主安装细节 |
| **Host Adapter** | 识别宿主产品与运行时、表面映射、注入与卸载、配置补丁、事件方言归一 | 不做取件、registry、评测、审批 |
| **Distribution Source** | npm、Homebrew、各 Agent marketplace、DSH pnpm、企业私有源；取件、digest、更新与撤销 | 不决定资产内容与评测 |
| **Embedding Surface** | 其他产品调用 ORSI 的方式：优先 shell out 到 CLI，其次 SDK，MCP 只做只读工具面 | 不复制第二套实现 |

### 命名建议

- **保留 `Adapter` 作为通用词**，新增 `Adapter Descriptor`、`Distribution Source`、`Embedding Surface`。
- **不要用「渠道器」作对外术语**：它至少指 Agent 宿主、分发渠道、产品集成三种东西，会造成接口与责任混乱。`channel adapter` 也不建议，因为 channel 已被分发渠道占用。
- 若团队内部必须保留「渠道器」，只把它限定为 **Host Adapter 的同义词**；文档中首次出现时写「渠道器（Host Adapter，仅指宿主适配）」。

### 推荐架构

**CLI 命令面候选：**

| 命令 | 作用 |
|---|---|
| `orsi detect` | 探测已安装宿主、产品与运行时版本、配置根、trust 状态 |
| `orsi capabilities` | 输出宿主能力与证据等级，供机器消费 |
| `orsi install` / `uninstall` | 安装/卸载资产，带 plan、dry-run、幂等与回滚 |
| `orsi events ingest` / `watch` | 接收 hook spool 或流式事件，归一化入库 |
| `orsi eval run/status/cancel` | 运行评测作业，输出 contract 与报告 |
| `orsi propose` / `apply` / `rollback` | 提案、应用与回滚资产变更 |
| `orsi doctor` | 诊断配置、残留、版本漂移与 trust |
| `orsi version` / `serve --read-only` | 版本握手；只读服务，不承担用户任务编排 |

六条不变式：

- **stdout 纯净**：每个命令一个 envelope；只有流式命令发 JSONL；日志走 stderr。
- **错误码稳定**：0 成功、1 负结果、2 用法或版本不匹配、3 宿主缺失或不信任、4 需审批、5 可重试失败、130/143 中断。
- **写入幂等可审计**：planHash、idempotency key、before/after sha256；重复 apply 不产生第二次写入。
- **dry-run 零写入**：apply 前重校验；plan 与 apply 的差异必须显式报告。
- **审批 fail-closed**：信任根未定前，只有 token 没有人类证据仍不能放行；审批 token 不进 argv。
- **版本可握手**：消费者 apiVersion、Adapter 协议 major/minor、宿主能力证据三层分开；能力来自 probe，不从版本号推断。

**Adapter 契约拆三层：**

- **Descriptor**：schemaVersion、id、kind、engines、artifacts、provenance。
- **CapabilitySet**：宿主产品、运行时、scope、surface、path、format、install_mode、evidence、probe_kind、observed_at、limits；缺失即不具备，未知字段忽略。
- **Lifecycle**：detect → plan → apply → probe → events；plan 确定性，apply 幂等，probe 分「免费」与「起进程握手」两级。

**hooks 是短命进程，不能承诺跨进程 AsyncIterable。** P0 候选用 spool 契约：hook 写 JSONL 或调 `orsi events ingest`，CLI 去重、归一、入库；offset、checkpoint、背压与崩溃恢复在 P1 设计。

**InstallLedger** 记录 bundle_id、host、host_version_range、scope、files（path、sha256、ownership）、config_patches（before/after hash）、rollback_dir、tombstone、orsi_version；无记录的文件不假定属于 ORSI，卸载只删哈希匹配且 ownership=whole 的文件。

**版本与稳定度**：稳定核心集体版本化，扩展才独立版本；schema 分 Development 与 Stable 两档，不设一个全局版本号。Conformance tests 覆盖 plan 确定性、apply 幂等、哈希守卫、正负 canary、卸载零残留、hook 崩溃 fail-open、stdout 纯净、退出码映射、宿主升级漂移；按 install_mode 分套，guided-manual 不能沿用 native-plugin 的零残留断言。

### 什么时候这条路线是错的

CLI + Adapter 在六种条件下失效：

1. 适配器必须进入宿主数据面逐轮改写 AST 或上下文（ESLint、Prettier 形态）；进程外只能退化为 hook 加二次注入。
2. 宿主没有文档化的 CLI 或插件安装面（Qoder 与 WorkBuddy 本机可用入口是 GUI）；一键安装降级为引导加文件级注入。
3. 核心必须在模型循环内逐轮干预；这时需要 daemon，而不是 CLI 子命令。
4. 消费者全是代码且要求低延迟流式回调；library-first 更合适。
5. 唯一集成面是 MCP；安装与事件采集只能降级为工具调用，不能保证宿主加载资产。
6. 宿主 marketplace 能承载资产且审核有价值；plugin-first 可能压过文件注入，但会把「一个产品」变成「五个产品」。

备选的胜出条件：library-first 在「消费者是产品」时最干净，但最后一公里没人执行；MCP-first 在宿主不可改时最稳，但安装与事件采集弱；daemon-first 在有跨会话、跨宿主状态或 hook 太短命时才值得，代价是生命周期、孤儿进程与 Windows 差异；plugin-first 适合单个宿主生态，不适合跨 Agent。

core+adapter 自身也会失败：宿主数乘能力面超出维护带宽；按交集设计丢能力，按并集设计逼空方法；事件口径随版本漂移而静默丢轨迹；安装耦合进适配器导致路径爆炸；第三方适配器是代码执行面却没有信任分级。

### P0 验证

| 实验 | 依赖 | 内容 | 通过标准 |
|---|---|---|---|
| E1 | 可立即做 | 冻结 CapabilityProbe、InstallLedger、Adapter Descriptor、CLI envelope 与错误/退出码映射；用合成夹具跑 plan 确定性、dry-run 零写入、stdout 纯净、幂等重放 | 宿主描述表与 host-probe 矩阵逐格一致；不一致即第一个 bug |
| E2 | 需实机 | Claude Code 2.1.311 装 no-op skill 加 SessionStart hook，输出 nonce；新会话正 canary → 卸载 → 负 canary → 回滚；trust 绕过单列 | 正 canary 精确回复；卸载后负 canary 失败；无残留 |
| E3 | 需实机，跨宿主 | 同一资产 A 在 Claude 安装、Codex 经共享 skills 目录检索、Claude 卸载后 Codex 不再命中 | 字节残留为零；配置哈希回基线 |
| E4 | 需其他产品集成 | shell out 与 SDK 各 100 次的延迟、错误保真与取消对比；同时测只读 MCP 的观测保真度 | CLI 的错误与取消可被消费者还原；SDK 不复制实现 |
| E5 | 需真实用户任务 | 10 到 20 条任务卡、baseline 三次重复、噪声下限与 δ | 与 E2 之后并行，不与架构实验混在一起 |

### 决策输入

- **#2 首个适配 Agent**：Claude 资产面最全、hooks 最成熟，但二进制 33 个事件与还原源码 27 个不一致、trust 复杂；Codex 证据最干净、plugin CLI 完整，但只有 command 与 mcp_tool hook、无内建降级；DSH 插件形态最深，但桥是实验性的；Qoder 与 WorkBuddy 本机可用入口是 GUI。最早可信 L1 选 Claude，最可复现对照选 Codex，深度插件形态选 DSH；本文不替选。
- **#4 形态组合**：候选是 CLI 作控制面、Host Adapter 作执行者、原生插件作投递壳、MCP 只读兜底、daemon 延后。P0 的 Adapter 可先做进程内模块，但契约按可进程外化设计（描述符、能力握手、JSON/JSONL I/O），升级到独立进程不改核心。若首个目标唯一入口是 GUI，或核心必须在模型循环内生效，这个候选要翻转。
- **#8 TraceEvent 层级与 P0 起手顺序**：三层还是五层由 10 条 Claude 加 10 条 Codex 真实会话的字段填充率决定；至少三层 80% 才考虑五层。P0 第一产物候选是契约、账本与单宿主 canary，不是五宿主矩阵。
- **#11 Workflow 资产与可执行 step**：v1 候选只收声明式 YAML 加 Markdown，步骤只收 prompt、check、gate、handoff，不收 executable primitive；若未来收，必须单列 kind、本地信任根、沙箱与 digest。Workflow 的定义、版本与门禁归核心，执行语义归宿主，Adapter 只物化。
- **#12 本地信任根与外部副作用回滚**：信任必须来自本地显式用户动作，模型文本不能推导；审批 token 不进 argv；TOOL_CONFIG 默认 L3、v1 可考虑禁止自动应用；外部副作用要有幂等键、回执与 result_unknown。宿主退出码要先归一化：Claude 在目标未安装时 uninstall 返回 1，与 ORSI 的幂等 0 语义冲突。

### Unknowns

- Qoder 与 WorkBuddy 的 GUI 加载、未知键回写、插件 ZIP 要求无运行时证据。
- Claude 六个新事件 schema 与交互 trust 未掌握；Codex `exec` 是否触发全部事件、managed 边界未测；DSH headless 的 SessionStart、桥遵循率与 HMR 未验证。
- 事件流归属（hook spool、CLI 拉取还是 daemon）、offset、checkpoint、背压与崩溃恢复未设计。
- 第三方适配器是数据还是代码、信任分级与撤销未定。
- 真实第三方是否需要 SDK、每事件一次 CLI 调用的成本与延迟未估算。
- marketplace 审核、企业私有源、离线与 Windows 语义（PATHEXT、junction、文件锁）未覆盖。
- MCP 2026-07-28 的宿主支持面未知，不能当稳定底座；跨宿主 memory 共享仍受宿主常量分区限制。

## 证据与出处

| 结论 | 主要来源 | 核验状态 |
|---|---|---|
| 扩展身份由可执行名或 manifest 决定 | git `git-<command>`、gh `gh-`、kubectl `kubectl-<name>`、docker CLI 插件目录 | verified（本机） |
| 能力协商与版本边界 | LSP 3.17、MCP 2026-07-28、git remote-helper、Terraform protocol v5/v6、OTel versioning | docs；MCP 版本已按核验更正 |
| 安装账本与锁 | Terraform `.terraform.lock.hcl`、gh `--pin`、Bazel `MODULE.bazel.lock`、Dagger `dagger.lock` | docs |
| 本地先例 | Hermit host adapter、teamai tools/ledger、spec-kit integration manifest、Harness² SurfaceSpec、Raven evolver | source/verified |
| 宿主能力与 GUI 限制 | [宿主能力探测](2026-11-01-host-probe-and-eval-instrumentation.md) | verified/source/docs |
| CLI 六条不变式与退出码 | 本轮综合，参照 git、gh、docker、kubectl 的实际行为 | design proposal，未实现 |

## 适用边界

- 本文基于通用系统文档、本机 CLI 实测与本地先例的静态阅读；没有实现 ORSI CLI，也没有做跨宿主安装或第三方产品集成。
- CLI 的退出码、JSON envelope、spool 契约与 conformance tests 是候选设计，不是已定协议；需要在 E1 中用合成夹具验证。
- Qoder 与 WorkBuddy 只有 GUI 入口；本文的「CLI 控制面」在这两家会降级为引导加文件级注入，不能承诺一键安装。
- 通用先例中 Terraform、OTel、Dagger、Nx、Bazel、ESLint、Prettier 未在本机安装，相关结论为 docs-only；MCP 规范仍在演进，不能当稳定底座。
- 本文不是对决策 #4 的替代；分层、命名与形态组合仍需 [决策计划](../plans/2026-10-31-orsi-open-decisions.md) 定稿。