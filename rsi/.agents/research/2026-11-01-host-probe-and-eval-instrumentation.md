# 宿主能力探测与评测仪器化

Type: survey
Status: current
Updated: 2026-11-01

一句话说明：把 Qoder、WorkBuddy、Claude Code、Codex、DSH 的能力面拆成产品、运行时与证据等级，并给出真实任务池与 Eval Runner 的候选流程；不是已定决策。

## 问题

P0 协议深研之后，最大的证据缺口是宿主能力与任务来源：

1. Qoder 与 WorkBuddy 本机到底装了什么产品，能力面与事件面各有哪些证据？
2. Claude Code 2.1.311、Codex 0.163.0、DSH 0.2.1-rc.5 的精确 hooks、skills、rules、MCP、agents、memory 与安装通道是什么？
3. 如何从历史会话构造 10 到 20 条真实任务，而不把用户正文、凭据或 sealed 内容带进评测？
4. 哪些结论可以静态确认，哪些必须 GUI 手测、实机或真实用户任务？

## 方法与来源

- 编排：Workflow 运行 9 个 agent。4 个子课题各一个深度分析 agent 与一个独立核验 agent，最后 1 个综合 agent；Markdown 输出。
- 材料：本机应用 `Qoder.app` 0.4.11、`WorkBuddy.app` 5.3.14、Claude Code 2.1.311、Codex 0.163.0、DSH 0.2.1-rc.5；`references/` 中的还原源码与钉版仓库；`~/.qoder`、`~/.agents/skills` 等目录的路径、键名、数量与大小。
- 隐私边界：只读 app bundle 与目录结构；不读取、不引用、不复制用户会话正文、凭据或代码内容；不运行被测应用，不修改配置。
- 证据等级：verified、source、docs、assumed、unknown；核验 agent 特别检查是否把 assumed 当 verified、是否混淆产品线或根目录、是否把 app bundle 字符串当运行时行为。
- 未运行 GUI，未安装或卸载插件，未跑新会话 canary；本文的能力矩阵是静态探测结果，加载与行为仍需实机。

## 结论

### Thesis

这轮研究把判断宿主能力的方式，从「谁的事件多」改为「先分清产品、运行时与证据等级」：Qoder 的 Desktop 与内嵌 CLI、WorkBuddy 的桌面根与 CLI 根被拆开，Claude 的二进制事件数与还原源码分离，Qoder 与 WorkBuddy 的 GUI 行为全部降为待测。因此 P0 的第一产物不是五宿主矩阵，而是可逆的单宿主安装与可冻结的评测契约。

### 已核验宿主矩阵

事件数是配置或运行时可投递的事件，不等于新会话已经加载；安装成功也不等于 L1 通过。

| 宿主 | 已确认能力 | 事件数 | 安装通道 | 证据等级 | 主要未知 |
|---|---|---|---|---|---|
| Qoder Desktop 0.4.11 + 内嵌 qodercli 1.1.75-hotfix.1 | hooks 配置项、mcpServers、skills、agents、memory、plugins | runtime 28 / SDK 18 / docs 23 / UI 10 | GUI marketplace 或 ZIP；无 CLI API | verified（bundle 与日志）+ docs | GUI 加载、用户 hook、additionalContext |
| WorkBuddy 5.3.14 + CodeBuddy 2.115.0 | hooks、skills、项目 rules、MCP、agents、memory、plugins | HookEvent 28（14 只是子集） | GUI marketplace | source（bundle）+ verified（路径缺失） | 根分裂、5.7+、无运行时数据 |
| Claude Code 2.1.311 | skills、四层 rules、workspace trust、MCP、agents、memory、plugins | 33（二进制）/ 27（还原源码）；6 个新事件 schema 未全知 | `claude plugin install/uninstall`；旧版只保留两个 | verified（本机）+ source | 33 事件 schema、交互 trust |
| Codex 0.163.0 | skills 多根、AGENTS.md、project trust、hooks 多源、MCP、agents、memories | 12 配置 / 11 wire；实际 command、mcp_tool；prompt/agent 跳过 | `codex plugin add/remove`；无内建降级 | verified（本机）+ source | exec 全事件、启动审查 |
| DSH 0.2.1-rc.5 | 五级 skills、AGENTS.md、MCP、subagent；无内建 memory | 82 harness 事件；Claude 桥 7、Codex 桥 5，仅 command | `dsh plugin add/remove` 加 patch insert；pnpm 失败不自动恢复 | verified（本机）+ source | headless 桥、HMR、沙箱 |

三个命名陷阱必须写进 CapabilityProbe：

- **Qoder Desktop 不是 Qoder IDE，也不是 Qoder CLI。** 本机 0.4.11 的 bundle id 是 `com.qoder.app`，build-manifest 与 app.asar 内的 package.json 都写 desktopName=qoder.desktop；IDE 只剩 cache 与 prefs，CLI 不在 PATH。官方 FAQ 把 Desktop 与 IDE 列为并列产品，会话与记忆分开存储。Qoder IDE 在 1.24 之前也叫 Qoder Desktop，本机 0.4.11 是另一条产品线。
- **WorkBuddy 桌面根与 CLI 根不同。** 桌面把 `CODEBUDDY_CONFIG_DIR` 指向 `~/.workbuddy`，独立 CLI 默认 `~/.codebuddy`，海外与 5.7+ 的 `~/.workbuddy-ai` 机制不同；本机三个目录都不存在或未产生运行时数据。
- **Claude 二进制与还原源码不同。** 2.1.311 的二进制事件数是 33，还原源码是 27；6 个新事件的 schema 未完全掌握。凡涉及 hook 事件、plugin 清单与 memory 路径的结论，都要在 2.1.311 上复跑。

Qoder 与 WorkBuddy 的两行只代表文件与配置层面，不代表已经加载；两家 GUI 的结论不得进入 verified 等级。

### Canary 与安装协议

验收分四层：L0 静态（文件、schema、哈希、幂等）、L1 加载（新会话发现 skill、注入 rule、触发 hook）、L2 行为（同一任务有无资产的遵循率与成功率）、L3 指标（跨会话纠正、返工、token）。P0 只要求 L1。

1. **Detect**：读 bundle id、host 与 runtime 版本、配置根、trust 与 managed 策略、已有插件账本；managed-only 或根未知时停止。记录 host_product、runtime_product、scope、surface、path、format、load_state、observed_at。
2. **Backup 与 ledger**：备份 settings、local、插件注册表与 managed 策略，记录 sha256、权限、mtime；Ledger 记录 files、config_patches 前后哈希、backup_dir、tombstone、rsi_version；managed 插件标记为不可移除。
3. **Install**：优先原生插件；否则先写临时文件，再 rename 替换；不改 app.asar。Qoder 与 WorkBuddy 只能走 GUI marketplace、ZIP 或文件级 settings；DSH 需要执行 patch insert。验证宿主 UI 回写后未知键是否保留。
4. **Positive canary**：安装 no-op skill 与 UserPromptSubmit 或 SessionStart 的 command hook，使其输出带 nonce 的 additionalContext；新会话问「RSI canary 是什么」，精确回复 nonce 即通过。Claude 的 `-p`、Codex 的 `exec` 会绕过 trust 检查，`--bare` 会跳过 hook，trust 必须单独测试；`CLAUDE_CONFIG_DIR`、`CODEX_HOME`、`DSH_HOME` 不会隔离 `~/.claude.json` 与 `~/.agents/skills`，需用临时 HOME 或显式排除。Qoder 与 WorkBuddy 必须在受信任工作区的新会话中手测，文件已写不算通过。
5. **Negative 与 uninstall**：先 disable 再 uninstall；只删哈希匹配的 owned files；恢复 config patches；同一 prompt 必须失败；全盘 grep nonce 为零；配置哈希回基线；插件 cache 残留判失败。
6. **Rollback**：用 backup_dir 原子恢复，并重跑正负 canary。Claude 可装旧版但只保留两个版本；Codex 与 DSH 无内建降级，版本必须由外部 pin。

失败模式：trust 拦截；Codex prompt 与 agent 的 hook 会被静默跳过；DSH 的 `continue:false` 与 `updatedInput` 不生效；hook 抛错或超时阻塞回合；Qoder 与 WorkBuddy 设置回写未知键；WorkBuddy 根分裂；cache 与 marketplace checkout 错位；managed 插件不可禁用；自动更新导致 schema 漂移。

### TaskPool 与 Eval Runner

TaskPool v1 不导入 transcript，而是把历史会话降为来源证据，重建为可重跑的任务卡。

1. **逐条同意**：默认全不选；本地处理；撤回则删卡与派生物，只留 tombstone。
2. **清点只读元数据**：只读会话头中的非正文字段；工具调用数需解析事件，不能把「零正文」当「零调用」；先按仓库别名、时间、大小筛。
3. **入选标准**：可重放、sha 可钉、至少一条确定性检查、allowed_paths 可控、覆盖 2 到 3 个仓库与两类语言、较新；排除 subagent、无编辑、密钥标记、纯问答。
4. **本地沙箱抽取与脱敏**，人工复核；`lineage_id` 稳定，`task_id` 由 lineage_id 与 card_hash 组成，`instruction_sha256` 单独保存。
5. **分片**：10 条启动池按 3/5/2 切分，只作方向性结论；20 条完整池按 6/10/4 切分；sealed 不进 proposer、memory 与反馈；`first_read_at` 与曝光可审计。

入卡前扫描密钥、令牌、路径与个人信息；报告中只保留哈希与统计。任务卡字段：repo_slug、base_sha、tree_sha256、sha_provenance/confidence、allowed_paths、checks（命令、退出码、超时）、artifacts、budget、stop_policy、split。

Claude 只有 worktree 的 originalHeadCommit，Codex 的 GitInfo 是可选会话创建时 HEAD，DSH 无 git，所以 `repo@sha` 必须带来源与置信度。

Eval Runner 的 contract 绑定 model_identity、seed_namespace、base 与 candidate tree、task_set_digest、runtime 指纹、repetitions、judge 配置、budget、stop_policy。B0 与 B1 只能相差候选开关；现有 P0 文本对哪一臂开候选有冲突，需先统一。ABBA 交错，每臂每任务 2 次；baseline 另跑 3 次定 δ。gate=10 时约 70 次运行，20 条全池约 140 次。

词表分四层：task verdict 为 PASS/FAIL/UNVERIFIED；trial outcome 至少包含 completed/invalid/infrastructure/timeout/cancelled/missing；eval outcome 为 SCORED/UNSCORED；candidate verdict 为 accept/reject/needs-more-evidence。固定分母，missing 记 0，coverage 不足整次 UNSCORED。确定性检查是唯一可直接判 FAIL 的通道；用户纠正只能使结果降级；LLM judge 只作确认。

报告固定为六段：契约头；逐 trial；逐任务配对；聚合（配对差、BCa bootstrap 95% CI、exact McNemar、δ 与 MDE）；披露（coverage、missing、UNSCORED、污染、judge 同源）；成本账本（token、wall、judge 调用、沙箱 CPU 分钟、人工分钟、每接受候选成本）与产物哈希。

Judge 只看指令、allowed_paths、产物或 diff、检查输出；不看提案理由、另一臂、gold、sealed；同源 judge 默认由人工做 L2 复核。泄漏测试用 8-gram 与中文字符 n-gram，在任务卡、memory、judge 输入中埋 canary。任务正文不进入报告、judge 或仓库；checks 与 artifacts 也要脱敏。

P1 不得报告 20 到 30 个百分点以下的提升，也不能把 1 到 3 个任务的差异当作显著。

### 先做什么

按依赖顺序，先窄后宽。

- **可立即做**：冻结证据五级、CapabilityProbe 与 InstallLedger、EvalContract 与四层词表、report schema、同意与 tombstone、负 canary 与泄漏检查；只读 inventory CLI 只读元数据；用合成任务卡做夹具。
- **需要实机（可自动）**：Claude 2.1.311 的正负 A1；Codex 0.163.0 对照；DSH 需桥插件加 patch；Qoder 与 WorkBuddy 只做 GUI 手测，Qoder 是 Desktop 不是 IDE 或 CLI，WorkBuddy 先定根。trust 与 managed 单列，不能用 `-p` 或 bypass 冒充通过。
- **需要真实用户任务**：10 到 20 条任务卡、逐条同意、baseline 3 次、judge 校准、跨宿主加载率与 token 成本；此前所有成功率提升一律 UNVERIFIED。

依赖顺序：契约与 schema → 只读探测与账本 → 单宿主 canary → TaskPool 与 Eval；Qoder 与 WorkBuddy 的只读探测可并行，不阻塞 Claude 的首个 L1。

### 决策输入

- **决策 #2 首个适配 Agent**：Claude 资产面最全、hooks 最成熟，但 2.1.311 与还原源码差 6 个事件、trust 复杂；Codex 证据最干净、plugin CLI 完整，但实际只有 command 与 mcp_tool hook、无内建降级；DSH 插件形态最深，但桥是实验性的、无内建 memory、未发现 project trust；Qoder 与 WorkBuddy 在本机可用的入口都是 GUI，且产品与根易混；Qoder 另有未安装的 CLI 产品线，不能把 Desktop 证据当 CLI 证据。目标是最早可信 L1 选 Claude，最可复现对照选 Codex，深度插件形态选 DSH；本文不替选。
- **决策 #4 形态组合**：hooks 与 skills 不能只靠 MCP，必须有原生插件或 settings 注入；CLI 负责 detect、ledger、eval 与跨宿主编排；MCP 适合只读工具面与兜底，不足以承担安装与事件采集；常驻进程在 P0 尚不需要，但异步 eval、监控、回滚是否要它取决于 #14 的两层边界。Qoder 与 WorkBuddy 只有 GUI，没有命令行入口，这会把「一键安装」降级为「引导加文件级注入」。
- **决策 #8 TraceEvent 层级与 P0 起手顺序**：先用 10 条 Claude 加 10 条 Codex 真实会话做字段填充率 spike；至少三层 80% 才考虑五层，否则固定三层。契约与 canary 可并行，资产库依赖前两者；这是依赖判断，不是路线 A/B/C/D 的选择。「不碰宿主任务状态」必须与 #14、架构 Scheduler 同批裁。
- **决策 #9 Eval 协议与词表**：可先冻结契约、四层词表、六类 trial outcome、固定分母、coverage 披露、judge 隔离与 fail-closed；δ、MDE、10 还是 20 条、sealed 数量、B0 与 B1 的精确定义仍需一次决策，且现有 B0/B1 方向冲突必须先解决。n=10 的 MDE 约 34 个百分点（连续）、二值约 60 个百分点，sealed=4 不能当门；P1 只允许方向性结论，P2 才谈统计显著。

### Unknowns

- **Qoder**：Desktop 加载 `~/.agents/skills`、`~/.qoder/skills` 还是项目 `.qoder/skills`；用户 settings hook 是否投递、是否支持 additionalContext、是否热重载；settings UI 是否保留未知键；插件 ZIP 与 `.qoder-plugin` 是否必需；memory 10 个文件的归属；IDE 与 CLI 的实际 payload。
- **WorkBuddy**：应用从未运行，根选择、5.7+ 迁移、`~/.workbuddy/rules` 是否加载、插件 rules 是否存在、hook 失败语义、cache 与 marketplace 实际布局、企业 managed 策略均无运行时证据。
- **Claude**：6 个新事件的完整 schema 与触发时机；交互 trust；managed-only 行为；版本只保留两个时的回滚窗口。
- **Codex**：`exec` 是否触发全部 12 个事件；启动审查 UX；untrusted 项目下配置与 hook 的精确边界；prompt 与 agent 跳过的告警是否稳定。
- **DSH**：headless 下 SessionStart 能否进入首轮；桥的 7 与 5 事件遵循率；原生插件 HMR 与 dispose；沙箱与 permission preset 的边界。
- **商业与合规**：Qoder 与 WorkBuddy 条款下资产再分发边界。
- **评测与隐私**：真实任务确定性 grader 比例；任务级方差与 20 条样本代表性；同源 judge 的 false accept；中文 canary 召回；同意率与撤回成本；工具调用数解析与「零正文」承诺的冲突；真实仓库能否在不泄露源码下进入任务卡。

## 证据与出处

| 结论 | 主要来源 | 核验状态 |
|---|---|---|
| Qoder 本机是 Desktop 0.4.11，不是 IDE 或 CLI | `/Applications/Qoder.app/Contents/Info.plist`、`build-manifest.json`、app.asar 内 package.json、`~/Library/Caches/com.qoder.ide` | verified + docs |
| Qoder hooks、MCP、skills、agents、memory、plugins 的配置面 | `~/.qoder/settings.json`、`~/.qoder` 目录、app.asar 内 SDK、docs.qoder.com | verified/source/docs；加载未测 |
| WorkBuddy 5.3.14 与根分裂 | `/Applications/WorkBuddy.app/Contents/Info.plist`、app.asar、teamai 与 skillcorpus 文档 | source + verified(local)；无运行时数据 |
| Claude 2.1.311 事件 33、还原源码 27 | 本机二进制、`claude-code-999.0.0-restored` | verified + source |
| Codex 12 配置 / 11 wire 事件 | `codex-0.163.0` 源码与文档、本机 CLI | verified + source |
| DSH 82 harness 事件、桥 7 与 5 | `deepseek-harness-0.2.1-rc.5` 事件文档、桥插件 | verified + source |
| A1 canary 与 trust 绕过 | 三宿主 CLI 行为、Harness² 与 P0 协议 | code-confirmed 与实验设计 |
| TaskPool 与 Eval Runner 六段报告 | Claude/Codex/DSH 会话存储源码、P0 协议深研 | 设计提案，未实测 |

## 适用边界

- 本文基于 app bundle、源码与目录的静态探测；没有运行 Qoder、WorkBuddy、Claude、Codex 或 DSH 的新会话，没有安装或卸载插件。
- Qoder 与 WorkBuddy 的 GUI 行为、加载根、hook 投递与 additionalContext 全部未验证；不得把本文的配置面当作已生效能力。
- Claude 的还原源码不是 2.1.311 的逐行事实；Codex 与 DSH 的静态事件数不等于全部触发。
- TaskPool 与 Eval Runner 是候选设计；真实任务、同意、脱敏与统计校准尚未执行，所有成功率提升仍为 UNVERIFIED。
- 所有结论均为候选，不是决定；决策 #2、#4、#8、#9 仍待 [决策计划](../plans/2026-10-31-rsi-open-decisions.md) 定稿。