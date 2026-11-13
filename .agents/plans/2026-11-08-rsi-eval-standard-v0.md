# RSI 评测标准 v0（RES-0）

Type: spec
Status: draft
Updated: 2026-11-13

一句话说明：RES-0 是 ORSI 对「一次自我改进是否成立」的最小评测合同——固定 baseline/candidate、任务集、split、预算与报告字段，用 claim grade 而不是单一分数约束声明。

## 目的与边界

RES-0 解决的不是「哪个 Agent 更强」，而是「一次改动是否带来了可归因、可保留、可迁移的改进」。它不新建 benchmark，不新建 Eval/Gate 对象；它是 [M2 EvalContract](2026-11-04-m2-host-eval-implementation.md) 与 [M3 RSI 闭环](2026-11-04-m3-rsi-loop-implementation.md) 之上的一份 **RSI profile**：复用 TaskCard、EvalContract、SplitManifest、VerifierSpec、JudgeSpec、EvalReport，只补「claim grade」与「影响半径/验证预算」的判定口径。

本文是 v0 草案，只用于 demo 与内部评审。它不覆盖真实宿主、跨用户、跨组织、模型训练、签名与外部审计；这些仍按 M2/M3 的边界处理。

## 评测单位

一次评测是一个 `ChangeCase`：

| 字段 | 含义 |
|---|---|
| `case_id` | 一次改动的稳定 id |
| `baseline` | 改动前的资产 revision 与 digest |
| `candidate` | 改动后的资产 revision 与 digest |
| `task_set` | 任务 id、任务族、split、输入与期望 |
| `splits` | `dev`、`gate`、`anchor`、`transfer` 四类 |
| `verifier` | 确定性验证器；judge 只能作辅助 |
| `budget` | 模型、算力、尝试次数、任务运行次数、成本上限 |
| `claim_scope` | 这次改动声称改的是任务资产、改进机制还是验证器 |

`baseline` 与 `candidate` 必须只差在声明的改动上；memory、cache、会话、模型版本、验证器必须隔离或固定。任何无法固定的差异都要写入 `deviations`，并降级 claim grade。

## Claim grade

RES-0 不使用单一分数，而用五级 claim grade 约束「能说什么」。C0-C4 与诊断 EvidenceRef 的 E0-E4 不同名不同义；诊断证据仍按 [RSI 诊断研究](../research/2026-11-03-rsi-diagnosis-attribution.md) 的 E0-E4，系统级声明只用 C0-C4。

| Grade | 需要什么证据 | 允许的声明 |
|---|---|---|
| `C0` | demo 单例、单任务、或没有 gate 增益 | 「在这个例子上看起来可行」，不得说改进成立 |
| `C1` | 单轮基准增益，未测保留率 | 「这一轮分数涨了」，不得说稳定或可迁移 |
| `C2` | 匹配预算 + gate 增益 + anchor 不回归 | 「在匹配预算下，这次改动没有破坏已有能力」 |
| `C3` | C2 + transfer 增益 + 独立验证 | 「这次改动在任务族之间有迁移」 |
| `C4` | 多轮改进速率复利增长，且改进器自身变好 | 「递归自我改进成立」；v0 不开放 |

`C4` 是保留级，不进入 RES-0 的通过条件。任何没有 C3 证据的系统，不得称「recursive self-improvement」；M3 默认只能到 C2。

## Splits

四个 split 的职责不同，不能混用：

- `dev`：候选设计与调试可见；不进入最终 gate 判断。
- `gate`：本次改动的决策集；读取即 exposure，同一任务不得反复用于选择。
- `anchor`：冻结的保留集，不参与 proposal、diagnosis、selection；只用于检查旧能力是否退化。
- `transfer`：与 gate 不同任务族的迁移集；只用于 C3，不用于 C2。

anchor 与 gate 必须 task-level 不重叠；共享 repo 时记录 `repo_overlap_count`，anchor 只能降级为 sanity/leak check，不能承担效应估计。anchor 任务少时（少于 5 条）只报方向，不报统计显著。本地 demo 的 synthetic fixture 若 `anchor_frozen=false`，仍可在机制演示中给 C3，但必须在 `c3_qualifiers` 明确 anchor retention 是 direction-only，不能把该 C3 读成完整保留证据。

## 五轴报告

每个 `EvalReport` 必须报告五轴，缺一轴不得给出高于 C1 的 grade：

| 轴 | 内容 |
|---|---|
| `gain` | gate 的 paired delta、每任务方向、CI、missing、coverage |
| `retention` | anchor 的通过数变化、回归任务、repo 重叠 |
| `transfer` | transfer 的 paired delta、任务族、是否独立验证 |
| `cost` | 任务运行次数、模型调用、token、wall time、人工小时；baseline 与 candidate 必须匹配 |
| `attribution` | 改动是否单变量、是否有混杂、是否有独立 verifier receipt |

`missing` 记 `NOT_RUN`，不记 0；verifier/judge/infra 失败记 `measurement_failure`，不计入候选失败分母；`UNSCORED` 不等于 `FAIL`。

## 独立性

- 确定性 verifier 优先；只有 candidate-owned、gradeable 的检查能直接产生 PASS/FAIL。
- judge 只作辅助，不得单独触发 PASS、FAIL 或 EffectClaim；judge 必须记录 provider、model revision、prompt/rubric digest、temperature、seed、aggregation 与健康度。
- proposer、diagnoser、verifier、judge 尽量分离；同源时记录 `same_source=true`，置信度封顶并强制人工复核。
- anchor、gold、sealed、grader 不得进入 proposer、diagnoser、judge 或日志；越界是安全事件，不是评测失败。
- 没有独立 verifier 时，最高只能 C1；没有 anchor 时，最高只能 C1；没有 transfer 时，最高只能 C2。
- `C3` 的「独立验证」在本地 demo 中可以是独立 verifier 进程或独立 UID：只要 verifier 的断言与结果比较不在 candidate 可写的进程内存里执行，就可以成立。外部 attestation、签名与审计是生产环境的增强项，不作为本地机制演示的 C3 条件。独立进程不等于 OS sandbox：同 UID 下 candidate 仍可读写文件和使用网络，报告必须如实记录这一边界。

## 决策规则

RES-0 的默认决策是顺序否决，不用加权总分：

1. gate 增益 ≤ 0 → `C0` / reject。
2. anchor 回归 → reject，不论 gate 涨多少。
3. gate 增益 > 0、anchor 不回归、transfer 无增益 → `C2`。
4. gate 增益 > 0、anchor 不回归、transfer 增益 > 0、独立验证通过 → `C3`。
5. 任意关键混杂未控制、coverage 不足、verifier 缺失 → 降级或 `UNSCORED`。
6. 影响半径高于验证预算 → `VerificationBudgetExceeded`，不得进入评测。

## 影响半径与验证预算

RES-0 用四个半径等级与四个预算维度做预检；这是 GatePre 的硬门，不是事后解释：

| 半径 | 例子 | 最低验证 |
|---|---|---|
| `R0` | 单任务 prompt/context | 任务分数 + 小回放 |
| `R1` | 任务族 skill/memory | hold-out + anchor 回归 |
| `R2` | Harness 代码、工具配置、运行时策略 | 编译 + 回归 + 影子回放 |
| `R3` | verifier/judge/EvalContract/Gate policy | 外部审计 + 人类授权；RES-0 不开放 |

预算维度：独立 verifier 数、可执行测试覆盖、anchor 覆盖、任务运行次数/成本、人工评审小时。`R3` 在 RES-0 直接拒绝；`R2` 需要人工 Gate；`R0/R1` 可按默认 Gate 执行。

## 报告格式

最小 JSON 字段：

```json
{
  "schema_version": "res0-1",
  "case_id": "...",
  "baseline_digest": "...",
  "candidate_digest": "...",
  "splits": {"dev": 0, "gate": 0, "anchor": 0, "transfer": 0},
  "gain": {"gate_delta": 0, "per_task": [], "ci": null, "missing": 0},
  "retention": {"anchor_regressions": [], "retained": true},
  "transfer": {"delta": 0, "families": []},
  "cost": {"task_runs": 0, "model_calls": 0, "tokens": 0, "wall_ms": 0},
  "attribution": {"single_change": true, "confounders": []},
  "claim_grade": "C0",
  "decision": "reject"
}
```

生产实现必须把这些字段映射到 M2 的 EvalReport/PAP，不新建第二套报告；demo 的 JSON 只是最小示意。

## Claim audit 的证据规则

`--audit-report <path>` 只读一份本地 JSON 报告（`res0-demo-1`、`res0-demo-summary-2`、`res0-isolated-3`、`res0-shared-4`、`res0-tool-call-3`、`res0-real-suite-2`、`res0-real-1`），检查 `claim_grade`、`decision`、`claim_scope`、`evidence_level` 与报告内可用证据是否自洽，输出 `res0-claim-audit-1`；它只检查字段自洽，不证明报告真实、不验证模型运行、不替代外部审计或 attestation。summary 行自带的 `claim_scope`/`evidence_level` 必须与该 suite 的 canonical 映射一致（tool 行不能改标成 synthetic 机制演示），空 `suites` 数组是 violation。

`res0-demo-1` 是玩具 evaluator 的顶层数组：每个候选一条 entry，suite 记为 `toy:<candidate_id>`；报告现在自带 `claim_scope=toy_rule_engine_demo`、`evidence_level=synthetic_mechanism_demo` 与 `anchor_direction_only`（有 anchor split 时为 true），旧报告缺 `evidence_level` 时按 `synthetic_mechanism_demo` 推断；anchor 条数从 `splits` 的 anchor total 读取，少于 5 条或 `anchor_direction_only=true` 时为 direction-only。toy 的 C2/C3 一律记 `mechanism_only`（synthetic toy、direction-only anchor，只证明判定机制，不是生产保留/迁移证据），不把 4 条 anchor 当违规；但 C3 仍要求 `transfer_gain > 0` 且 `anchor_regressions=[]`，C1/C2/C3 的 gate 增益必须为正，C1 的 `anchor_retained=false` 或 anchor 回归同样是 violation；C0/C1 按 gain/decision 规则记 clean 或 insufficient，C4 是 violation，空数组是 violation，缺字段记 insufficient 而不猜测。单项 `res0-demo-1` 对象不是合法输入，错误信息会说明该 schema 只支持顶层数组。`evidence_level` 的 canonical 值：机制层用 `synthetic_mechanism_demo`，`mechanism_demo` 是同一层级别名；真实公开 harness 证据用 `real_public_harness_smoke`。audit 在单报告与 summary 行都接受两种机制写法（summary 按机制层级归一，不按精确字符串比较），不为统一字符串改报告 schema。

- C2 必须同时具备 `anchor_measured=true`、anchor 冻结且至少 5 条 measured 的 anchor 用例、task-level 与 gate 不重叠、0 回归（`anchor_regressions=[]`、`anchor_retained=true`）、`independent_verifier=true`、`same_source=false`，以及匹配预算（`budget_matched=true` 或 `budget_match_status=matched`，并带 cost 轴）；显式 false / 回归 / same-code anchor / task 或 repo 重叠 / 不匹配预算 / 非独立 verifier 是 violation，字段缺失无法核对是 insufficient。少于 5 条 measured anchor 只报方向，C2 不成立（按本节 draft 阈值执行；决策 2 的 `underpowered` 分档与 10 条以上分档仍待 owner 签署）。
- C3 声称真实数据时，除 C2 全部证据外还必须具备 `transfer_measured=true` 且 `transfer_gain > 0` 且 `transfer_family_disjoint=true`（transfer 任务族与 gate 不相交）、`shared_change=true`、`independent_verifier=true`、`same_source=false`、`verifier_execution=separate_process`（生产为等价或更强隔离）、pins verified、无 measurement failure、无 security event；`tool_call_correctness_only` 的 C2/C3/REJECT 是 violation（tool scope 只报告 C1/C0）；`real_public_harness_smoke` 的 C3 是 violation（当前 real harness 封顶 C1），但该 evidence level 不是 C2 的自动上限：真实 harness 只有在同时满足 C2 全部证据（independent verifier、same_source=false、frozen measured anchor、matched budget 等）时才可报 C2；当前 22 条 real suite 因 same-code anchor 与 same-source verifier 仍是 C1。
- C3 的 `mechanism_only`：报告的 `evidence_level` 为 `mechanism_demo` 或 `synthetic_mechanism_demo`（两者是同一机制层级的别名，包括 isolated/selection 的本地进程隔离）时，只证明 C3 机制，不是真实 C3，也不等于 violation；机制报告仍需通过显式矛盾检查（anchor 回归、负 gain、候选在 verifier 进程内、非独立 verifier、`same_source=true` 等为 violation），并且必须在 `c3_qualifiers` 写明合成 fixture、同 UID 本地隔离、fixture 声明独立性、无外部 attestation（缺失是 insufficient，空数组是 violation），不得写成公共 benchmark、模型能力或 RSI 证据。
- C4 在 v0.1 一律 violation：C4 不开放，任何 v0.1 报告只能写 reserved/NOT_RUN，不能声称 recursive self-improvement。
- C1 必须有正的 gate 增益；`gate_gain <= 0` 是 violation，报告没有 gain 字段或无法核对是 insufficient，不硬判。C1 的 anchor 若已测且出现回归（`anchor_regressions` 非空，或 `anchor_measured=true` 且 `anchor_retained=false`）是 violation：anchor 回归必须 reject，不论 gate 涨多少。
- `C0` 也不能建立在 measurement failure 上：baseline/candidate 的 verifier/judge/infra 失败不是候选失败，报告必须记 `UNSCORED`；把 measurement failure 写成 C0/REJECT 是 violation。
- `NOT_RUN` 与 `UNSCORED` 不是 C0，不按低等级处理，也不进入 grade rank；把 `NOT_RUN`/`UNSCORED` 写成 C0/FAIL/REJECT 是 violation。一致的逐候选 `NOT_RUN` 行是未测量，不是 failure。
- `REJECT` 需要证据：正 gate gain 只有在 anchor 回归或 security veto 证据下才能标 `REJECT`；正 gain 且无拒绝证据是 violation，无 gain 也无拒绝证据是 insufficient。`tool_call_correctness_only` scope 只报告 C1/C0，tool 报告的 C2/C3/REJECT 是 violation。
- 本地 `report_sha256`、`measurement_id`、`run_id`、fixture pin 或 lock file 都是完整性标签，不是签名或外部 attestation；结构化 `attestation` 字段只接受 `none`、`local_process_isolation` 等本地值，声称签名/外部 attestation 是 violation。自由文本 `caveats` 里的此类措辞不做机械判定，audit 只划清边界。

## 统计伴随报告（`--stats`）

`--stats <path>` 只读一份本地 JSON 报告，输出 `res0-stats-1` 统计伴随报告；它与 Claim audit 一样是只读伴随物：不运行 suite、不调用模型、不联网、不写文件，也不改变任何 suite 的 `claim_grade`/`decision`。统计不是新的 grade，不是模型能力或公共 benchmark 证据，不替代 claim audit，也不构成自动 accept/reject 规则。

支持 `res0-demo-1`（顶层数组，逐候选）、`res0-real-suite-2`、`res0-shared-4`、`res0-isolated-3`，以及可选的 `res0-tool-call-3`。demo 的 suite 记为 `toy`；tool 没有 split，也没有 baseline call，行固定为 `split=all` 且 `baseline_passed=0`。其他 schema、`res0-demo-1` 单项对象、缺文件、坏 JSON、空 `cases`/`results`、报告自带 total 与 case 列表不一致（`splits[].total`/pass 计数、tool `candidate.total`/`sample.selected`/`baseline.total`）与不合法字段退出 1；缺值退出 2；`--stats` 只能单独使用（允许 `--json`），与 suite/run-all/ledger/compare/history/out/fetch/audit 等混用退出 2。

每个 suite/候选/相关 split 报告 `n`、`missing`、`baseline_passed`、`candidate_passed`、`delta`、`baseline_rate`、`candidate_rate`、`baseline_ci`、`candidate_ci`、`delta_ci`、`mcnemar_p`、`discordant{b,c}`、`both_pass`、`both_fail`。`delta = candidate_rate - baseline_rate`，`baseline_passed`/`candidate_passed` 的分母是 measured `n`；`measurement_failure`/`UNSCORED`（含顶层 `measurement_failures` 列出的 id）从 `n` 排除并计入 `missing`，missing 不是失败，不记 0；无法匹配任何 case、因而无法归入 split 的 failure id 记报告级 `unaccounted_missing`，不静默丢弃。

统计口径与边界：

- Wilson score interval 固定 `z=1.959963984540054`（95%），把同一 split 内的 measured case 当作独立 Bernoulli 试验；它描述边际通过率，不建模任务相关性。shared/isolated 的 case 按 `family` 分组，族内相关会使区间偏窄。
- paired delta CI 用对 paired cases 有放回重采样的 percentile bootstrap，固定 2000 次与固定 seed（报告记录 `bootstrap_seed`/`bootstrap_iterations`；PRNG 为无依赖 xorshift64*，同输入确定性）。bootstrap 是近似；当所有配对贡献相同 delta（全部同向翻转、全部 concordant 或 n=1）时 percentile 区间会退化为零宽点，实现输出 `delta_ci=null` 并附 caveat，不把零宽点当成确定性。报告还给出未校正 p 值的 family size，供读者自行做 Bonferroni/Holm。
- McNemar 用 exact two-sided p，只取 discordant `b`（baseline pass / candidate fail）与 `c`（baseline fail / candidate pass）；`b+c=0` 时 p=1。它只检验配对边际同分布，不回答样本是否代表总体、任务是否独立或效应是否实际重要。
- 所有统计只描述样本内不确定性：不是总体估计，不是模型能力、RSI 或公共 benchmark 证据，不做 p-hacking、不设显著性地板、不自动 accept/reject。结论仍按 Claim grade 与决策规则执行；`--stats` 不改变报告、ledger 或任何既有 grade。
- 统计不检查 claim 字段是否自洽，也不评估 claim qualifier（`same_code_baseline`、`anchor_measured`、`anchor_same_code_cases`）或 anchor 的 underpowered/direction-only 门槛；这些是 `--audit-report` 的职责。

## Demo 映射

`packages/orsi-eval-demo/` 是 RES-0 的最小可执行演示：

- 12 个确定性分类任务，分 dev/gate/anchor/transfer；
- 4 个候选补丁：good、gate-only、harmful、placebo；
- 期望结果（toy 规则引擎的原始 grade）：good = C3，gate-only = C2，harmful = reject，placebo = C0；经 `--audit-report` 审计时 good/gate-only 记 `mechanism_only`（synthetic toy、4 条 anchor 为 direction-only），不是生产 C2/C3；
- 一个真实任务 smoke：BigCodeBench/0（Apache-2.0），baseline 函数桩 FAIL、candidate canonical solution PASS；只有一个 case、没有 anchor/transfer，最高 C1；
- 一个 22 条真实 suite：BigCodeBench v0.1.4 的 12 gate + 6 anchor，加 Aider Polyglot 仓收录的 4 条 Exercism Python case（Exercism Python track，MIT）。它是 split/verifier harness smoke，不是 C3 证据：
  - gate 0/12→12/12，anchor 6/6→6/6，transfer 槽位 0/4→4/4；
  - anchor baseline 与 candidate 同为 canonical code，6/6→6/6 是 same-code sanity check，报告记 `anchor_measured=false`、`anchor_retained=false`；
  - 4 个 transfer 槽位的 candidate 是逐 case 的 canonical solution，不是共享改动，报告记 `attribution.single_change=false`；
  - verifier 与 candidate 来自同一 benchmark 快照，报告记 `same_source=true`；没有独立 verifier、没有独立 anchor baseline 或没有共享改动时，claim grade 封顶 C1；
  - 因此该 suite 报 C1；真正的 C3 需要共享 candidate 改动 + 独立 anchor baseline + 可核查的独立 verifier；下一条 synthetic suite 只演示判定机制，再下一条 isolated suite 演示独立进程下的 C3 机制；
- 一个 14 条 synthetic shared-change suite（`--shared-suite`）：6 gate + 6 anchor + 2 transfer。同一个 `candidate_code` 跨三个 split；anchor baseline 是 `baseline_code` 而不是 candidate；verifier 是 fixture unittest。报告记录 digest/receipt、anchor manifest 与 lock pins、verifier 只读保护、`verifier_execution=same_process_same_uid`、`candidate_runs_in_verifier_process=true`、`security_events`、`c3_blockers` 与 `c3_qualifiers`；synthetic/direction-only anchor 是 qualifier，不是 blocker。期望 gate 0/6→6/6、anchor 6/6→6/6、transfer 0/2→2/2，但候选代码由 verifier 进程 import，能 monkeypatch 断言或伪造 unittest 摘要，claim 封顶 C1；只演示 C3 判定字段，不是独立证据；
- 一个 14 条 synthetic isolated shared-change suite（`--isolated-suite`）：6 gate + 6 anchor + 2 transfer，case 形式是 `function + args`，不使用 unittest 文本，也不存 expected。同一个 `candidate_code` 改动跨三个 split，anchor 含大于 2^53 的整数（用于数值精度回归）与作为 repeat 文本保留的长数字串（文本保留，不是数值解析）；transfer 使用 gate 中不存在的 `scaling` 任务族。verifier 在 Rust 父进程；每个 case 由父进程启动一个不 import candidate 的可信 runner，runner 在独立 session 里启动嵌套 `python3 -s -B` worker，捕获 candidate 的 stdout/stderr，只中继恰好一条 status 行；父进程只发送 function/args，用自己从 pinned inputs 和 reference 算出的 expected 比较，expected 不落盘也不进报告。worker 失败、超时、没有可用 JSON、重复或 candidate-shaped 结果行、进程拓扑不一致都记 measurement failure；candidate 函数抛异常是普通任务 FAIL。报告记录 `verifier_execution`（由 runner/worker pid 观测推导）、`candidate_runs_in_verifier_process`、`process_topology`、`security_events`、`attestation=local_process_isolation`、`evidence_level=mechanism_demo`、`worker_protocol`、`c3_blockers`/`c3_qualifiers`、digest/receipt、anchor manifest 与 lock pins。期望 gate 0/6→6/6、anchor 6/6→6/6、transfer 0/2→2/2，C3。C3 条件为 gate 有可用测量且增益 > 0、anchor 全部 measured 且 0 regression、transfer 增益 > 0 且任务族不相交、`shared_change=true`、`same_source` 显式 false、观测到 `verifier_execution=separate_process`、`independent_verifier=true`、pins 通过且无 measurement failure/security event。若 gate 没有任何可用测量，报告 `UNSCORED`，不把未测量当成候选失败。边界：本地进程隔离不是 OS sandbox，也不是外部 attestation；candidate 仍可读写文件和使用网络；inner worker 与 candidate 同进程，candidate 可以写那一条被允许的 inner 结果行，但仓内没有 answer key，伪造 PASS 必须自己算出正确结果；anchor 是方向性合成集合，C3 报告必须在 `c3_qualifiers` 明确这些限定。它是 C3 机制演示，不是公共 benchmark 或模型能力证据；`--shared-suite` 仍是 C1（同进程）；
- 一个 4 候选 grade 判别演示（`--selection-suite`）：复用同一份 14 条 synthetic isolated fixture 与同一个 isolated evaluator，每个候选只替换 `candidate_code`；候选 fixture 只存 `id`、`description` 与 `code`，不存 expected/grade。期望 `good` = C3/ACCEPT（gate 0/6→6/6、anchor 6/6→6/6、transfer 0/2→2/2）、`gate-only` = C2/ACCEPT（`scale` 返回 0，transfer 0/2）、`harmful` = REJECT（`int(float(value))` 使 `anchor_add_large_integer` 回归，尽管 gate 6/6、anchor 5/6、transfer 2/2）、`placebo` = C0/REJECT（与 baseline 相同，gate 0/6）。判别层不做评分、排序、阈值或 best-pick：先按 lock 校验 fixture 的 anchor manifest、baseline、verifier receipt 与 provenance，任一漂移返回 typed error；候选作为 `proposal_not_in_lock` 运行，candidate digest 只报告、不声称已被 lock pin。它演示同一个 evaluator 对多个手写候选的 grade 判别，不是 selection policy、模型能力、候选生成质量或公共 benchmark 证据，isolated C3 仍是 `mechanism_demo`；
- 一个仓外 BFCL v3 simple/multiple/live-simple/parallel tool-call smoke（`--tool-suite --bfcl-category simple|multiple|live-simple|parallel`，默认 simple；multiple 为官方 one-expected-call 的 expected_function_only 选择，parallel 为官方 no-order greedy 的 2-8 calls 匹配）：`--bfcl-data <dir>` 必须解析到仓库外（canonicalize 后仓内路径拒绝；questions、possible_answer 与 sidecar 子路径解析到仓内、或 `possible_answer` 目录是符号链接也拒绝），且含所选类别的两个文件：simple 为 `BFCL_v3_simple.json` 与 `possible_answer/BFCL_v3_simple.json`，multiple 为 `BFCL_v3_multiple.json` 与 `possible_answer/BFCL_v3_multiple.json`，live-simple 为 `BFCL_v3_live_simple.json` 与 `possible_answer/BFCL_v3_live_simple.json`，parallel 为 `BFCL_v3_parallel.json` 与 `possible_answer/BFCL_v3_parallel.json`；可选 `REVISION`/`revision.txt` sidecar 记录数据集 revision；可选 `SHA256SUMS`，存在时必须列出所选类别的这两个文件并与字节哈希一致，缺条目或不匹配是 typed error。`--predictions <path>` 读 saved JSONL（每行 `{id, calls:[{name, arguments}]}`，缺失 id 视为空 calls），并记录被评分字节的 `predictions_sha256`；可选 `--candidate-id` 写入报告。默认 `--sample 30 --seed 7`，按 `sha256(id + 0x00 + decimal seed)` 排序取前 N，`sample.ids` 记录选中 id、`coverage=selected/available`，不按难度挑题。Rust 父进程做 derived expected-call 匹配，按官方 BFCL AST checker 在 parsed JSON 值层面的语义：function name 匹配 question schema name，并接受官方 `convert_func_name` 的 dotted→underscore 形态（short possible_answer 名不再代替 schema 名；simple/live-simple 忽略 possible_answer function key，multiple 与 parallel 要求 answer name 精确相等）；parallel 的 candidate 数必须等于 2-8 条 expected calls，并按 possible answers 顺序贪心占用第一个 function name 与参数都匹配的未占用 candidate（官方 `parallel_function_checker_no_order` 语义，不是最大二分匹配）；参数按 schema type 检查 string/integer/float/boolean/array/tuple/dict/any，含 float 的 int→float 转换与官方 variable fallback（第一个非空 possible-answer 类型与 schema 类型不同时跳过 string/dict/list 特殊检查）；string 用官方 `standardize_string`；`dict` 参数把 possible_answer 的 per-key 数组当 allowed values，list-of-dicts 先比长度再逐元素套同样规则；普通数组要求长度与顺序一致（仅顶层字符串标准化）；null 只匹配 null；缺失 required 失败，缺失 optional 仅在 alternatives 含空串 `""` 时允许；额外参数失败；single-call 类别的 candidate calls 必须恰好一个（零个或多个失败），parallel 必须与 expected calls 数相等；所有归一化写 `deviations`。非标准 schema type（如 `object`、union type array）回退到旧的递归 matcher（含 numeric-string coercion），BFCL v3 simple 不触发。报告逐 case 记 `expressible`，并用 `sample.inexpressible`/`sample.reachable`/`dataset.expressible_cases` 给出 derived-matcher reachability，不称官方 ceiling。报告 schema 为 `res0-tool-call-3`，含顶层 `category`（`simple`/`multiple`/`live-simple`/`parallel`）与 `matching_scope`，以及 `dataset`（name/revision/两个文件 SHA-256/`sha256sums_verified`/`pin_verified`/固定 revision 与 hash pin/`expressible_cases`）、`sample`（requested/selected/available/seed/ids/coverage/`inexpressible`/`reachable`）、`oracle`（literal round-trip 与 schema-valid 两套 derived 自检分数及 `semantic_mismatch_cases`）、`baseline`（no-call passed/total）、`candidate`、`gain`、`claim_grade`、`decision`、`caveats`、`gold_visibility=repo_external`、`candidate_authoring`（默认 `hand_written`；自报）、`candidate_id`、`predictions_sha256`、`contamination_status=public_no_sealed`、`verifier=derived_expected_call_match` 与逐 case `results`。claim 只有两档：`gain>0` 为 C1/ACCEPT，`gain=0`（或更差）为 C0/REJECT；anchor/transfer 为 NOT_RUN，报告不出现 C2/C3。不包含 embedded fixture，不复制 question 文本或 possible-answer 值，不调用官方 BFCL AST checker，报告不得写 BFCL accuracy；caveats 说明 candidate 作者与 gold 同 UID 可读、抽样 id 可复算、official-semantics 只覆盖 parsed JSON 值（不解析 Python call 文本；multiple 按官方 one-expected-call 选择语义只匹配 expected function、distractor 不参与，parallel 按官方 no-order greedy 语义但仍是 derived 实现、不模拟 per-model underscore policy）、非标准 schema type 走更宽松的递归 fallback，并分别标注 false-accept 与 false-reject 方向。数据目录/文件缺失、仓内目录、JSONL 坏行、重复 id、ground_truth 结构异常、SHA256SUMS 异常都是 typed error，退出 1 且不产生报告、不写 ledger（缺值、非法 sample/seed、与其他 suite 模式或 `--run-all` 专用 tool 参数混用退出 2；`--tool-suite --ledger` 合法，写一条 tool 记录）。`--run-all` 通过 `--bfcl-data`/`--tool-predictions`/`--tool-sample`/`--tool-seed` 可选纳入本 suite；未提供时 summary 保留 tool 行但 status=not_run、claim_grade=decision=NOT_RUN、case_count=0 且不写 ledger，NOT_RUN 不是 C0 也不是失败。BFCL 的 HF dataset card 标 Apache-2.0，但再分发与法务结论仍是 open gap，数据保持仓外；candidate 是 saved/hand-written caller，不是 Agent 能力或 RSI 证据；tool C1/C0 只是单轮 tool-call correctness，不是 BFCL accuracy；
- 一次仓外 BFCL v3 simple 数据获取（`--fetch-bfcl <dir>`）：按固定 HF revision `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda` 与逐文件 SHA-256（questions `fbc37b2a...`、possible_answer `2911a2bc...`）下载 `BFCL_v3_simple.json` 与 `possible_answer/BFCL_v3_simple.json` 到仓外目录，成功后写 `SHA256SUMS` 与 `REVISION` sidecar，使 `--tool-suite` 的数据身份可复现。下载用 `curl -q --fail --location --silent --show-error --proto =https --proto-redir =https --max-redirs 5 --max-time 300 --max-filesize 10485760 --output <part>` 子进程（不新增 Rust 依赖），先写唯一同目录 `.part` 临时文件并逐文件流式复算 SHA-256；不匹配删除本次临时文件并退出 1，两个文件都通过后才 rename，rename 后回读目标复算哈希，再发布预暂存的两个 sidecar，最后 best-effort fsync 文件与父目录；HF revision 必须是 40 位十六进制。仓库根运行时从目标祖先的 `.git`/带 `[workspace]` 的 `Cargo.toml` 与构建 checkout 发现，目标 canonicalize 后拒绝仓内路径（目标不存在时解析最近已存在祖先再拼回，覆盖 `..` 与符号链接），拒绝时不创建任何文件；`possible_answer` 为符号链接或解析到 target 外、sidecar 最终路径为目录都在下载前拒绝；目标目录不存在时创建。已存在数据文件与 pin 不同默认拒绝覆盖并退出 1；`--force` 只决定这两个数据文件能否替换；sidecar 与本次 `.part` 属于命令自有输出，成功获取时重建 sidecar，不删除已有 `.part` 或其他文件，且 `--force` 只能与 `--fetch-bfcl` 同用。发布不是目录级原子操作，崩溃后重跑可修复。报告 schema 为 `res0-bfcl-fetch-2`（`source`、`target`、`revision`、`files[{name,bytes,sha256}]`、`sha256sums_written`、`revision_written`、`forced`、`license`、`attestation`、`caveats`）。`--fetch-bfcl` 与任何 suite 模式（含 `--tool-suite`/`--run-all`）、`--ledger`、`--compare`、`--history`、`--out` 或 compare 过滤参数混用退出 2；缺值退出 2；目录不可用、源文件缺失、curl 失败、哈希不匹配、非法 revision、仓内路径、`possible_answer` 符号链接或 sidecar 目标非文件退出 1。下载的是第三方数据：HF dataset card 标 `license=apache-2.0`，再分发仍需法务确认；fetch 命令只是本地获取与哈希校验，不是 attestation，也不改变 tool-suite 的 C1 定位，数据不写入仓库。
- 一次汇总与归档（`--run-all` / `--out` / `--ledger` / `--history`）：`--run-all` 先测量可选的外部 BFCL tool suite（若提供；tool 失败时不丢弃仓内结果），再依次跑玩具 evaluator 的 4 个候选、22 条 real suite、14 条 shared suite、14 条 isolated suite 与 4 候选 selection（`--bfcl-data`/`--tool-predictions`/`--tool-sample` 默认 30/`--tool-seed` 默认 7；给出任一 tool 参数时缺 bfcl-data 或 tool-predictions 退出 2；未提供时 summary 仍保留 tool 行，但 status=not_run、claim_grade=NOT_RUN、decision=NOT_RUN、case_count=0，NOT_RUN 不是 C0 也不是失败，且不写 ledger），只调用既有 runner 并汇总 `name`/`status`/`case_count`/`claim_grade`/`decision`/可选 claim_scope/evidence_level/dataset_revision/questions_sha256/possible_answer_sha256/predictions_sha256/dataset_pin_verified/dataset_sha256sums_verified/gold_visibility/contamination_status/selected_ids/`candidates`/`caveats`，不重新评分、不排序、不改变任何既有 suite 的 grade 与结论；tool 行运行时记录 selected count、C1/C0、dataset revision、questions/possible_answer 两个文件 SHA-256、predictions_sha256、dataset_pin_verified、sha256sums_verified、gold_visibility、claim_scope=tool_call_correctness_only、evidence_level=real_public_harness_smoke，tool C1/C0 只表示单轮 tool-call correctness，不是 BFCL accuracy、Agent 能力或 RSI 证据；人类输出 suite / status / cases / claim grade / decision / 关键 caveat 总表，不接受 `--candidate` / `--selection-candidate`，也不接受跑 tool 专用的 `--predictions`/`--sample`/`--seed`/`--candidate-authoring`/`--candidate-id`。`--out <path>` 对所有模式生效（toy 多候选数组、real/shared/isolated 单报告、selection 数组、run-all summary），用同目录临时文件 + fsync + rename 原子写，目标文件不会半写，受控失败尽力删除临时文件（强杀或断电仍可能留下隐藏 `.tmp`），覆盖已有文件时保留其权限；父目录不存在返回 typed error 且不自动创建，父路径非目录返回 `ParentNotDirectory`，目标必须是文件路径而不是目录；缺值或重复给出不同路径退出 2；`--out` 与 `--ledger` 必须指向不同文件（同一路径或经父目录规范化后相同），否则退出 2。summary 的 `schema_version` 为 `res0-demo-summary-2`，`generated_at_unix` 来自 `std::time::SystemTime`（不可用时 null；它是唯一预期随运行变化的字段，`provenance` 的 `python_version` 是环境探测值，同一构建、同一机器且解释器不变时稳定），`provenance` 为本地自报元数据（`orsi_version`、编译期 `build_commit`——未设置 `ORSI_BUILD_COMMIT` 时为 `unknown`、不运行 git、不校验格式或仓库、不记录 dirty 工作树、`target_os`/`target_arch`、embedded fixture 的 `fixture_digest`——哈希对象是检出后的 fixture 字节，仓库用 `.gitattributes` 固定 LF、`python_version`——与 suite 共用解析后的 `python3`，探测失败、超时或缺失为 null），它不是签名或外部 attestation，`fixture_digest` 只检测 fixture 内容漂移、不防同时改 fixture 与代码，`notes` 与每个 suite 的 `caveats` 明确 synthetic/mechanism_demo、real C1、shared C1、isolated C3 mechanism、selection 不做 ranking 与 tool NOT_RUN 语义；toy/selection 的 suite 级 `claim_grade`/`decision` 是最强单个候选而非 suite 整体结论，逐候选以 `candidates` 为准；selection 中与 isolated base candidate 相同的候选若两次评测不一致，summary 以 typed error 中止。`--ledger <path>` 以 append-only JSONL 追加 `res0-ledger-4` 记录：toy/selection 各一条带 `candidates` 数组，real/shared/isolated 各一条，`--tool-suite --ledger` 一条 tool 记录，`--run-all` 无 tool 时五条、有 tool 时六条（toy/real/shared/isolated/selection[/tool]；not_run 的 tool 行不写记录）；字段为 `run_id`、`created_at_unix`、`suite`、`case_count`、`claim_grade`、`decision`、`claim_scope`、`evidence_level`、`measurement_id`、可选 `category`/`dataset_revision`/`questions_sha256`/`possible_answer_sha256`/`predictions_sha256`/`dataset_pin_verified`/`dataset_sha256sums_verified`/`selected_ids`、`candidates[{id,grade,decision}]`、`provenance`、`report_sha256`。`measurement_id` 是本地测量身份，不含 grade/decision：demo suite 为 sha256(suite + case_count + 排序去重后的 candidate ids + provenance.fixture_digest + provenance.orsi_version)，tool 为 sha256("tool" + category + dataset revision + questions 文件 SHA-256 + possible_answer 文件 SHA-256 + predictions_sha256 + tool schema 版本 + verifier + claim_scope + evidence_level + provenance.orsi_version + 排序去重后的 selected ids)，编码为逐段 u64 小端长度 + UTF-8 字节；dataset revision 只是附加标签，两个数据文件哈希才是 dataset 身份，执行器版本也进入 measurement；它不是签名或外部 attestation。`run_id` 由 compact report JSON、时间戳与每条记录唯一的 `run_nonce`（纳秒时钟 + 进程内计数器）的 SHA-256 前 16 位推导，同一报告在同一秒重复运行也会得到不同 id；它不是随机数，按记录逐条计算（同一次 `--run-all` 的各条记录各有不同 `run_id`，它是逐记录标识而非批次标识；旧账本或手工改写仍可能出现重复，`--compare` 遇到重复 `run_id` 退出 1）；`report_sha256` 是本地 JSON 的完整性标签，不是签名或外部 attestation，哈希对象随模式不同（`--run-all` 为 summary 中该条 `SuiteSummary` 行的 compact JSON，单 suite 模式是完整报告，isolated/selection 报告含 PID 与 `wall_ms`，跨模式或跨运行不可直接比对）。每条记录的 `provenance` 与 summary 的字段相同；同一次 `--run-all` 的各条复制同一份值，`build_commit` 可能为 `unknown`，`python_version` 可能为 null，`fixture_digest` 只做 fixture 漂移检查。`claim_scope`、`evidence_level`、`measurement_id` 是必填字段；`res0-ledger-1`、`res0-ledger-2` 与 `res0-ledger-3` 旧记录在解析记录体前按 `UnsupportedSchema` 拒绝，不静默补默认值。每条记录整行追加并 `sync_all`，从不重写既有内容；父目录缺失与目录目标都是 typed error；既有文件非空且末尾不是换行时返回 `TruncatedTail` 并退出 1，拒绝把新记录粘到半行后面；新建文件后 best-effort fsync 父目录。`--history <path>` 只读 JSONL 并打印 `run_id`（截短）/`time`/`suite`/`cases`/`grade`/`decision`/`evidence`/`measurement`（截短）/`prov`（provenance 索引）/`candidates` 表，表尾按完整 `Provenance` 值去重打印 `provenance[0]`、`provenance[1]`… 摘要行，`--history --json` 输出记录数组；坏行按 1-based 行号报错并退出 1，末尾未换行的截断行与未知 `schema_version` 也拒绝；与 suite 模式、`--ledger` 或 `--out` 混用退出 2。ledger 是本地 demo 归档，不是公共 benchmark、模型能力证据或 selection policy 证据；`run_id` 与 `measurement_id` 不是签名，`report_sha256` 不是外部 attestation，也没有防篡改链；summary 本身也只是 demo 汇总，isolated C3 仍是 `mechanism_demo`；
- 一个只读跨运行比较（`--compare`）：`--compare <path>` 读 `--ledger` 的 JSONL，默认比较每个 suite 最近的一对 `measurement_id` 相同的记录（以最后一条记录的 `measurement_id` 向前找最近同 id 记录；找不到时把最后两条标 not comparable，而不是误报 improved/regressed），可用 `--suite` 限制单个 suite（含 `--suite tool`），或用 `--from` / `--to`（`run_id` 前缀至少 4 位、必须成对）指定两条记录；两条记录必须属于同一 suite、彼此不同，且 `--from` 位于 `--to` 之前、`created_at_unix` 不晚于 `--to`。可比性要求同 suite 且同 `measurement_id`：demo suite 的 id 覆盖 case_count、候选 id 集合、`provenance.fixture_digest` 与 `provenance.orsi_version`，tool 的 id 覆盖 category、dataset revision、questions/possible_answer 两个文件的 SHA-256、`predictions_sha256`、tool schema/verifier/claim_scope/evidence_level、`provenance.orsi_version` 与排序后的 selected ids；任一不同即 `comparable=false` 并在 `not_comparable` 列出原因，不同的 grade/decision 值记 `not_comparable`，不产生 improved/regressed。tool 记录的不同 category、dataset revision、数据文件字节、predictions、执行器版本或 selected ids 会明确列出原因，不把 C1 -> C0 误报为 regression。`build_commit` 差异始终只作 provenance warning；`real`/`shared`/`isolated`/`selection` 这些执行 Python 的 demo suite 另要求相同 target 且两侧已知 `python_version` 相同，任一不同即 `comparable=false`，Python 探测缺失时只 warning；`toy` 为纯 Rust，target/python 差异仅 warning；`report_sha256` 不作可比性条件。`UNSCORED` 表示未测量，不进入 grade rank、不等于低于 `C0`；任一侧 `UNSCORED` 的轴记 `not_measured`，比较整体不可比。`NOT_RUN` 不进 ledger；手工写入时按未知 grade 或未知 decision 拒绝，不排成 C0。suite 级 diff `case_count` / `claim_grade` / `decision`，candidates 按 `id` 报 retained / added / removed；候选集不同时 `measurement_id` 不同、整个比较不可比，retained 候选只展示原始值，不标记方向。可比且已测量的轴上，grade rank 为 `C0 < C1 < C2 < C3 < C4`，`REJECT` 单独视为最差/特殊：任何 grade -> `REJECT` 是 regression，`REJECT` -> 任何 grade 是 improvement；任何 rank 下降是 regression，`ACCEPT -> REJECT` 也是 regression；同一测量的 tool C1 -> C0 也计入 regression。`--fail-on-regression` 在存在 regression 或任一 not comparable 时打印结果后退出 1（fail closed），默认退出 0；这里的 regression 只指可比 ledger 记录的 grade/decision 字段变化，不是候选质量回归或模型能力结论；用法错误退出 2，ledger 解析失败、记录找不到、前缀歧义、重复 `run_id`、suite 记录时间顺序非降违反、跨 suite、未知 grade 或未知 decision（含 added/removed/retained 候选与 NOT_RUN）退出 1。比较报告另带 `from_evidence_level`/`to_evidence_level` 与 evidence 差异提示（含 mechanism 别名），但 evidence_level 不是 grade；它只做逐项 diff，不引入总分、排名、加权、阈值或自动选优，也不产生候选；ledger 记录可能来自 synthetic、real 或 tool suite，`measurement_id` 不同即不可比，`--compare` 不改变任何 suite 的 grade。`--compare` 不能与任何 suite 模式（含 tool 参数）、`--ledger`、`--history` 或 `--out` 混用。
- baseline 按 split 取：gate/runner 用函数桩，anchor 用 canonical solution；candidate 全部用逐 case canonical solution。这不是模型能力证据，只是 split 与 verifier 的可执行检查；
- 不调用模型；除显式 `--fetch-bfcl` 的第三方数据下载外不联网，不写用户数据；玩具 evaluator 证明标准能拒绝「gate 涨了但 anchor 坏了」的改动；22 条真实 suite 只证明 split 与 unittest runner 能跑通，最高 C1；14 条 synthetic shared-change suite 只证明 C3 判定与报告字段能闭合，anchor manifest 与 verifier 只读保护只是局部机制，且候选与 verifier 同进程使 claim 封顶 C1；14 条 synthetic isolated suite 用可信 runner + 嵌套 worker 进程演示可辩护的 C3 机制，expected 由父进程运行时计算、不进 fixture/lock/报告，重复或 candidate-shaped 结果行会被拒绝，但仍是合成数据、fixture 声明独立性、同 UID 本地隔离，且 inner worker 与 candidate 同进程，不是外部 attestation 或模型能力/公共 benchmark 证据；多候选 grade 判别演示只复用该 evaluator 做手写候选判别，不改变这些边界。
- `--stats <path>` 对上述报告给出统计伴随视图：Wilson 95% CI、固定 seed 的 2000 次 paired bootstrap delta CI 与 exact McNemar p；它只描述样本内不确定性，排除 measurement_failure/UNSCORED 并记 missing，不改变 toy/real/shared/isolated 的既有 grade，也不是新等级或模型能力证据。

## 非目标

- 不是通用 benchmark，不排名模型或 Agent。
- 不替代 M2 的 EvalContract/PAP，也不替代 M3 的 Gate/Attribution/EffectClaim。
- 不在 v0 处理真实宿主、跨用户、外部副作用、签名与外部审计。
- 不把 C4 复利作为 v0 的通过条件。

## v0.1 决策候选（待 owner 签署）

五个开放问题的推荐决策、理由、备选与签署项见 [RES-0 v0.1 五项决策候选](2026-11-12-res0-v0.1-decisions.md)。该文是 decision package，不是签署结果；在 owner 签署前，推荐项不构成现行规则，本标准仍是 `Status: draft`。

建议摘要：

- 决策 1：保留 C1/C2 两档，把 C1 做成由 `retention_status`、`c1_reasons[]`、`claim_cap` 表达的显式分支。
- 决策 2：生产 C2 最低 5 条冻结 anchor；5 到 9 条标 `underpowered`，少于 5 条只报方向。
- 决策 3：匹配预算改为预注册的 `BudgetContract`，按任务族归一，C2 要求全部必填维度 matched。
- 决策 4：新增与 C 阶梯正交的 D0-D2 诊断路径，不产生 EffectClaim，也不得写成 C0。
- 决策 5：生产 C3 要求实现独立、控制独立、责任独立；外部声明再加不同团队/第三方或外部评审，本地独立进程/UID 保留为 mechanism_demo。

## 开放问题（建议已提出，待 owner 签署）

1. C1 是否需要独立的「未测保留率」分支，还是统一用 C0/C2 两档？建议保留 C1/C2 两档，把 C1 做成显式分支（[决策 1](2026-11-12-res0-v0.1-decisions.md)）；待 owner 签署。
2. anchor 最少几条才能承担保留结论？少于 5 条时是否只报方向？建议生产 C2 最低 5 条冻结 anchor，5 到 9 条标 underpowered，少于 5 条只报方向（[决策 2](2026-11-12-res0-v0.1-decisions.md)）；待 owner 签署。
3. 匹配预算的字段如何跨模型、跨任务族归一？建议改为预注册的 `BudgetContract`，按任务族归一，C2 要求全部必填维度 matched（[决策 3](2026-11-12-res0-v0.1-decisions.md)）；待 owner 签署。
4. 诊断性改动（本轮不涨分、但提高可诊断性）是否应有一条独立的 `D` 路径？建议新增与 C 阶梯正交的 D0-D2，不产生 EffectClaim（[决策 4](2026-11-12-res0-v0.1-decisions.md)）；待 owner 签署。
5. C3 的「独立验证」在生产中是否必须是不同实现/不同团队？RES-0 本地 demo 已明确：独立 verifier 进程/UID 即可作为 C3 的独立验证，外部 attestation 不是本地 C3 条件；生产口径仍待定。建议采用实现独立 + 控制独立 + 责任独立，外部声明再加不同团队/第三方或外部评审（[决策 5](2026-11-12-res0-v0.1-decisions.md)）；待 owner 签署。

## 相关

- [M2 外部宿主与评测实施规格](2026-11-04-m2-host-eval-implementation.md)
- [M3 本地 RSI 闭环实施规格](2026-11-04-m3-rsi-loop-implementation.md)
- [RSI 诊断、归因与经验固化](../research/2026-11-03-rsi-diagnosis-attribution.md)
- [验证器与 Judge 有效性](../research/2026-11-06-verifier-judge-validity.md)
- [编码 Agent 评测与基准设计](../research/2026-11-03-evaluation-benchmark-design.md)
- [RSI 递归之桥评估](../research/2026-11-08-rsi-recursive-bridge.md)