# orsi-eval-demo

RES-0 的最小可执行演示：用 12 个确定性分类任务和 4 个候选补丁，展示「为什么单一分数不够、claim grade 如何拒绝 gate 涨了但 anchor 坏了的改动」。

这不是正式 evaluator，不调用模型、不联网、不写用户数据。正式实现按 [M2 外部宿主与评测实施规格](../../.agents/plans/2026-11-04-m2-host-eval-implementation.md) 落到 `orsi-eval`，本 demo 只验证标准本身。

## 运行

```bash
cargo run -p orsi-eval-demo --offline
cargo run -p orsi-eval-demo --offline -- --json
cargo run -p orsi-eval-demo --offline -- --candidate harmful
cargo run -p orsi-eval-demo --offline -- --real
cargo test -p orsi-eval-demo --offline
```

## 输出怎么读

| 候选 | gate | anchor | transfer | grade | 含义 |
|---|---|---|---|---|---|
| `good` | 3/3 | 4/4 | 2/2 | C3 | 修好 gate，保留 anchor，且迁移到新任务族 |
| `gate-only` | 3/3 | 4/4 | 0/2 | C2 | 只在 gate 任务上有效，没有迁移证据 |
| `harmful` | 3/3 | 3/4 | 0/2 | REJECT | gate 涨了，但一个 broad rule 破坏了 auth anchor |
| `placebo` | 2/3 | 4/4 | 0/2 | C0 | 没有 gate 增益，不能声称改进 |

`gate-only` 是 C2 而不是坏结果：标准允许「在匹配预算下修好 gate 且不破坏已有能力」的声明。`harmful` 才是必须拒绝的例子：它说明「gate 涨了」不能推出「改好了」。

## 真实任务 smoke

`--real` 跑 BigCodeBench v0.1.4 的 `BigCodeBench/0`：baseline 是函数桩，candidate 是 canonical solution；同一套 unittest 在 `python3 -I` 的临时目录里执行。结果是 baseline FAIL、candidate PASS，因为只有一个 case、没有 anchor/transfer，最高只能 C1。

```text
RES-0 real smoke: BigCodeBench/0 (BigCodeBench v0.1.4, Apache-2.0)
baseline: FAIL (exit Some(1))
candidate: PASS (exit Some(0))
claim_grade: C1 (single case; anchor/transfer NOT_RUN)
decision: ACCEPT
```

fixture 在 `fixtures/real/bigcodebench_0.json`，只含一个任务，来源与许可见字段；这是 smoke，不是 BigCodeBench 全量跑分。

## 目录

- `fixtures/tasks.json`：12 个任务，split 为 dev 3 / gate 3 / anchor 4 / transfer 2。
- `fixtures/baseline_skill.json`：基线规则；gate 2/3，anchor 4/4，transfer 0/2。
- `fixtures/candidates.json`：4 个候选补丁；`insert_at` 控制规则插入位置，用于制造 broad-rule 回归。
- `src/evaluator.rs`：应用补丁、运行任务、计算 gain/retention/transfer 与 claim grade。
- `tests/demo.rs`：固定四个候选的期望结果，防止 demo 漂移。

## 标准

见 [RES-0 规范](../../.agents/plans/2026-11-08-rsi-eval-standard-v0.md)。本 demo 只实现 C0/C2/C3 与 Reject；C1（未测保留率）与 C4（复利）未实现。
