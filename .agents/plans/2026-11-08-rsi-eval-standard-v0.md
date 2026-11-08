# RSI 评测标准 v0（RES-0）

Type: spec
Status: draft
Updated: 2026-11-08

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

anchor 与 gate 必须 task-level 不重叠；共享 repo 时记录 `repo_overlap_count`，anchor 只能降级为 sanity/leak check，不能承担效应估计。anchor 任务少时（少于 5 条）只报方向，不报统计显著。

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

## Demo 映射

`packages/orsi-eval-demo/` 是 RES-0 的最小可执行演示：

- 12 个确定性分类任务，分 dev/gate/anchor/transfer；
- 4 个候选补丁：good、gate-only、harmful、placebo；
- 期望结果：good = C3，gate-only = C2，harmful = reject，placebo = C0；
- 一个真实任务 smoke：BigCodeBench/0（Apache-2.0），baseline 函数桩 FAIL、candidate canonical solution PASS；只有一个 case、没有 anchor/transfer，最高 C1；
- 不调用模型、不联网、不写用户数据；只证明标准能拒绝「gate 涨了但 anchor 坏了」的改动，并在真实 unittest 上跑通 C1。

## 非目标

- 不是通用 benchmark，不排名模型或 Agent。
- 不替代 M2 的 EvalContract/PAP，也不替代 M3 的 Gate/Attribution/EffectClaim。
- 不在 v0 处理真实宿主、跨用户、外部副作用、签名与外部审计。
- 不把 C4 复利作为 v0 的通过条件。

## 开放问题

1. C1 是否需要独立的「未测保留率」分支，还是统一用 C0/C2 两档？
2. anchor 最少几条才能承担保留结论？少于 5 条时是否只报方向？
3. 匹配预算的字段如何跨模型、跨任务族归一？
4. 诊断性改动（本轮不涨分、但提高可诊断性）是否应有一条独立的 `D` 路径？
5. C3 的「独立验证」是否必须是不同实现/不同团队，还是不同 session 即可？

## 相关

- [M2 外部宿主与评测实施规格](2026-11-04-m2-host-eval-implementation.md)
- [M3 本地 RSI 闭环实施规格](2026-11-04-m3-rsi-loop-implementation.md)
- [RSI 诊断、归因与经验固化](../research/2026-11-03-rsi-diagnosis-attribution.md)
- [验证器与 Judge 有效性](../research/2026-11-06-verifier-judge-validity.md)
- [编码 Agent 评测与基准设计](../research/2026-11-03-evaluation-benchmark-design.md)
- [RSI 递归之桥评估](../research/2026-11-08-rsi-recursive-bridge.md)