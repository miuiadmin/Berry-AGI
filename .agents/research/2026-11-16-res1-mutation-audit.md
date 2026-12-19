# RES-1 变异审计：C2 anchor fixture 的 fail-open 面、owner 裁决与第二轮报告回归

Type: survey
Status: current
Updated: 2026-11-17

一句话说明：本报告综合只读变异审计、owner/design 边界裁决与第二轮遗漏审计回归三路结果，用 226 份变异 claim 复核当前 `--res1-check` 的 C2/C3 路径，列出现行 fail-open、owner 待签项、可直接落地的机械检查与最危险的误读；它不认证任何证据，不改代码，不改现有文档。

## 0. 范围、方法与边界

**审计对象。** 当前未提交工作树上的唯一 C2 anchor fixture `packages/orsi-eval-demo/tests/fixtures/res1_claim_c2_anchor_v0.json`；审计时工作树为 14 个已改路径加 8 个未跟踪路径（5 份 research、2 个 workflow 脚本、1 个 fixture），本报告加入后为 9；审计后两个脚本已删除，当前为 6 份 research 加 1 个 fixture（7 个未跟踪）。已改路径含 `res1_check.rs`、4 个 tests、设计草案、根 README、评测器 README 与 2 份实现笔记。

**方法。** 所有变异由同一份 `target/debug/orsi-eval-demo --res1-check <path> --json` 执行，共 226 份 claim：`/tmp/res1-mutations/run.py` 148 条字段/小组合变异加 40 条 digest 对照，`run2.py` 14 条变异加 17 条 digest 对照，`run3.py` 7 条 anchor 洗白与未知键探测；每份写在 `/tmp/res1-mutations/cases*/claim.json`。综合阶段重跑基线、`A10 → N1`、gate provenance、C3 transfer-only、C3 sealed unverified 与 contamination 六组，并重跑 `run3.py`；本报告引用的输出均为当前 tree 实测。

**基线。** `--res1-check` 返回 exit 0、`valid=true`、`effective_grade=C2`、`findings=[]`、`request_digest=92a1891bfcb070f2b29492061174e987260782f8770d8c4f3c4a104643b55137`、caps 恰为 `profile:C3` 与 `verifier.vi_level:C2`、`anchor.status=ok`、`anchor.count=29`。fixture 的 gate-1 声明 `split_id`/`role`/`task_set_digest` 与显式 `provenance_class=real_task`（默认值、不改变 digest），没有 `measured_n`/`task_count`/`evaluation_points`；anchor-1 为 `measured_n=29`、`task_count=29`、`provenance_class=real_task`、`exposure_status=sealed_read`。

**边界。** fixture 是合成测试数据，`evidence_level=production` 只为避开 `mechanism_demo` 的 C1 cap，不能发布、采纳或引用为 C2 证据；变异只证明机械接受面，不证明证据真实、统计有效或 grade 应得。所有变异在 `/tmp`，仓库代码与现有文档未改，本报告是唯一新增文件；CLI 结论只对当前 tree 的调试二进制成立；未做外部 anchor 池、数据许可、独立审计或真实 sealed 平台核查。

**与既有报告的关系。** 本报告增补 [第二轮遗漏审计](2026-11-16-res1-omission-audit-second-pass.md) 的覆盖与文档面，并复核其回归；[第一轮遗漏审计](2026-11-16-res1-omission-audit.md) 记录 fail-closed 批次的规则矩阵，[fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)、[身份字段校验](2026-11-16-res1-identity-validation.md) 与 [覆盖加固](2026-11-16-res1-coverage-hardening.md) 分别是三条已落地批次的实现记录；设计规则以 [RES-1 设计草案](../plans/2026-11-13-res1-design.md) 为准，checker 契约见 [checker note](../notes/implemented/architecture/2026-11-14-res1-check-validator.md) 与 [评测器 README](../../packages/orsi-eval-demo/README.md)。

## 1. 执行摘要

**高危 fail-open（9 条）。** 第一，删除顶层 `anchor` 可把已测 REJECT 洗成 `valid=true`/C1：带 anchor 且 `upper_bound_pp=15 > margin_pp=10` 时 exit 1、`valid=false`、`effective_grade=REJECT`、digest `ededef50…`；删除 anchor 后 exit 0、`valid=true`、C1、digest `afbc4539…`，与干净删除的 digest 完全相同，`E_ANCHOR_REGRESSION` 不留任何 digest 痕迹。第二，非 anchor split 的 provenance 完全不读：gate 的 `synthetic`/`public_benchmark_proxy`/null 仍 C2，transfer 的 `synthetic`/`public_benchmark_proxy`/缺省仍 C3。第三，C3 的 sealed 字段完全不读：没有 sealed split、`sealed_enforcement=unverified`、`verified` 但无 access log、`self_attested`、`sealed="true"` 字符串都仍 C3。第四，C3 的 transfer 质量不读：仅 `role=transfer`、`measured_n=0`、删除 `evaluation_points` 均仍 C3，只有删除 transfer role 才 cap C2。第五，`verification_budget` 缺失、空对象、`below_required` 或只有 id 均被忽略，仍 C2，且不进 digest。第六，gate 没有 `measured_n` 或为 0 仍 C2，无 finding 无 cap；当前唯一 C2 正向 fixture 自身就没有 gate 测量。第七，`min_anchor_n` 由 claim 自报，可降到 1，`measured_n=1` 仍 C2。第八，`margin_pp` 由 claim 自报，95/99 使 50pp point/90pp upper 仍 C2。第九，`contamination.status=confirmed` 不读，仍 C2，digest 与 baseline 相同。

**中危（9 条）。** 缺省/null provenance 与显式 `real_task` 同 digest 但 C1 与 C2 不同；`sealed_enforcement`、`verification_budget`、`contamination`、`plan_ref`、`status`、`visibility_receipt_digest` 均不进 digest；整项删除 `anchor.disjoint_from` 仍 C2；`prereg.frozen_at` 晚于 `measured_at` 仍 C2；`exact_zero_event_upper` 带正 `regression_events` 的 `E_ANCHOR_EVENTS` 可通过改 `method=tost` 洗掉；`mutation_kind=bundle` 无 `bundle_members` 仍 C2；`claim_id`/`change.case_id` 纯空白仍 C2；root/anchor/non_inferiority/split/budget 未知键被静默接受；`anchor.measured_n=1000` 直接计入 coverage，freeze receipt 与 task set 无绑定。

**低危（3 条）。** 重复 `split_id` 不报错且首个匹配生效；`splits` 数组顺序反转改变 digest；`plan_ref`/`scope`/`horizon`/`standard`/`evidence_grade` 不读不投影，属 schema-only/pending。

**owner 裁决。** N2 非 anchor provenance 与 C3 sealed 实现范围归 owner-blocked（执行状态 `:652` 与正文 `:609`/`:621` 冲突，R1-8）；N1 缺 anchor 的 C1 政策本身是设计明文，只有改判 UNSCORED/typed error 或要求 NOT_RUN receipt 归 owner（R1-3），规避披露与回归 pin 可直接做；N4 `canonicalization_version` 归 owner（R1-13/R1-17）；`verification_budget` 归 owner（R1-15）；VQ/VI verified receipt 归 external（R1-7 签要求，M2x 与独立方产出 receipt）；T-03 与 `G_min` 归 owner（R1-3/R1-10）；contamination 与 gate 主效应阈值分别随 R1-8 与 R1-6/R1-17。

**第二轮回归。** 上一轮 7 条 reverify 项全部闭合；执行摘要 `:23` 的「21 篇」已在本轮改为「第二轮时已含 22 篇（含本报告）」，设计 §11.1 随后加入本报告为 23 份 research 加 1 篇笔记；两个 workflow 脚本已删除，当前未跟踪为 6 份 research 加 1 个 fixture（本报告计入）。

**最危险的误读。** 第一，把 `valid=true`/`effective_grade=C2` 当成 C2 证据或已签结论；fixture 是合成数据，C2 路径没有 gate 测量、没有 sealed 证据、没有 budget，且删除 anchor 比报出回归更便宜。第二，把「已在设计执行状态或 caveat 披露」当成「已修」；R1-8 未签前 gate/transfer provenance、sealed、contamination 仍然 fail-open，披露不产生 cap。第三，把唯一 C2 正向 fixture 当成 C2 可验收证明；它固定的是「当前 checker 会给 C2」这条机械路径，不是 C2 主效应或 anchor 证据合格。

**结论。** 当前 `--res1-check` 不能描述成 C2/C3 fail-closed：它会为没有 gate 测量、没有非 anchor provenance、没有 sealed 证据、没有验证预算、且阈值可自报的 claim 授予 C2/C3，并允许删除 anchor 规避已测 REJECT。下一批必须先拿 R1-8/R1-3/R1-15/R1-6/R1-10 的 owner 裁决，再并行做 N1 披露与回归 pin、空白 ID、prereg 日期序、重复 `split_id`、fixture 显式 provenance 与文档卫生。

## 2. 变异矩阵

基线与计数见 §0；以下只列 gap 与关键 notable pass。表内 digest 前缀为实测，`…` 表示省略；caps 只列与结论相关的维度，未列 `profile`/`verifier.vi_level` 时表示它们未变化。

### 2.1 anchor 组

| 变异 | 期望 | 实测 | 证据 |
|---|---|---|---|
| `A10 → N1_anchor_reject_deleted`：`upper_bound_pp=15` 先得 REJECT，再删除顶层 `anchor` | 设计 §3.3 anchor 回归行 `:251` 与 §3.4 `:284`：`point_or_upper_rejects` 下 upper>margin 必须 REJECT，删除证据不得把 REJECT 洗成可发布等级 | 有 anchor：exit 1、`valid=false`、REJECT、digest `ededef50…`、caps 加 `anchor.regression:REJECT`、finding `E_ANCHOR_REGRESSION`；删除后：exit 0、`valid=true`、C1、digest `afbc4539…`、caps 加 `anchor.not_modeled:C1`、finding `W_ANCHOR_NOT_MODELED`；与干净删除同 digest | `packages/orsi-eval-demo/src/res1_check.rs:2440`（缺 anchor 早退）、`:3509`（not_modeled cap） |
| `A04a`（`min_anchor_n=1`，`measured_n=29`）、`A04b`/`X07`（`min_anchor_n=1`，`measured_n=1`、`task_count=1`） | 设计 §3.3 anchor 覆盖 `:250` 与 C2 行 `:234`：少于 5 条 → C1；C2 要求 anchor measured/frozen/≥5 | 均 exit 0、`valid=true`、C2、`findings=[]`；`A04a` digest `373eb879…`，`A04b` digest `c14bfd20…`；`X07` 的 `anchor.count=1` | `res1_check.rs:2492`（用 claim 自报 `min_anchor_n` 比较） |
| `A09`（`margin_pp=95`、point=50、upper=90）、`X08`（`margin_pp=99`、point=50、upper=90） | 设计 §3.3 `:251`/§3.4 `:284`：超过预注册 margin 的回归 REJECT；margin 应来自签署的 prereg（T-03 待签） | 均 exit 0、`valid=true`、C2、`findings=[]`；`A09` digest `208eeabe…` | `res1_check.rs:2913`（直接比较 claim 的 `margin_pp`）、`:1991`（只做 (0,100) 范围校验） |
| `A34`/`Y06`：删除 `splits[1].disjoint_from` 整项 | 设计 §3.3 C3 的任务族 disjoint 与 §3.4 transfer 重叠行 `:262`/`:295`；缺少 disjointness 证据不能支撑 C2 | exit 0、`valid=true`、C2、`findings=[]`，digest `04f07920…` | `res1_check.rs:2735`（只遍历已声明条目，空/缺失不做检查） |
| `A49`（`prereg.frozen_at=2026-11-17` 晚于 `measured_at=2026-11-16`）、`A48`（2026-11-01） | 预注册必须先于测量；C2 依赖预注册 MID/margin | 均 exit 0、`valid=true`、C2、`findings=[]`；`A49` digest `456e344f…` | `res1_check.rs:1974`（只校验日期真实）；split 的同类检查在 `:2549`–`:2557` |
| `A15`/`A16`（exact + 正 events）对照 `A14`/`X06`（同 events 改 `method=tost`） | 设计 §4.10 执行状态 `:526`：exact 要求零事件；TOST 必须用实际数据重算上界，不能看数据后改 method 而不改 bound | exact+events=5：exit 1、`valid=false`、C1、caps 加 `anchor.method:C1`、`E_ANCHOR_EVENTS`；改 tost 后同 events/point/upper：exit 0、`valid=true`、C2、`findings=[]` | `res1_check.rs:2995`（`E_ANCHOR_EVENTS` 只在 exact 分支触发） |
| `A37`：`splits[1].measured_n=1000`、`task_count=1000` | anchor 覆盖应来自实际测量并绑定冻结回执；`freeze_receipt` 应绑定 task set/selection digest | exit 0、`valid=true`、C2、`findings=[]`、`anchor.count=1000`、digest `a19c6052…`；`freeze_receipt.digest` 仍为 `sha256:anchor-freeze-receipt-v1`，与 `task_set_digest=sha256:anchor-tasks-v1` 无关联 | `res1_check.rs:2475`（直接累加 `measured_n`）、`:2561`–`:2575`（receipt 只查日期） |
| `B16`（复制 anchor split，`split_id` 相同）、`B17`（第二个 anchor `split_id=anchor-2`、`task_set_digest` 相同） | `split_id` 应唯一标识 split；重复 id 让 `split_refs` 与 overlap 检查产生歧义 | 均 exit 0、`valid=true`、C2、`findings=[]`；`B16` digest `389331d2…`，`B17` digest `edd34c3f…`；`anchor.count=29` 只计首个匹配 split | `res1_check.rs:1223`（不检查唯一性；查找取首个位置） |
| `A01`/`A02`/`B19`/`A53`/`C53`/`C58`：`anchor.count=999`、`anchor.measured_n=29`、`splits[1].count=5`、`non_inferiority.theta=0.5`、顶层 `foo=1`、`budget.hint=1` | schema 在 root/anchor/non_inferiority/split/budget 声明 `unevaluatedProperties:false`；未知键应被拒绝或报告 | 全部 exit 0、`valid=true`、C2、`findings=[]`；`A01`/`A02`/`B19`/`A53`/`C53`/`C58` digest 均为 `92a1891b…`（未知字段被 canonicalization 丢弃） | `res1_check.rs:1929`（`parse_anchor` 接受额外键）、`:3934`（`normalize_claim` 只投影已知键） |
| `C34`（`claim_id=" "`）、`C35`（`change.case_id=" "`） | schema 的 root `claim_id` 与 `$defs/change.case_id` 是 `string` + `minLength 1` + `pattern "\\S"`；纯空白不是合法 ID | 均 exit 0、`valid=true`、C2、`findings=[]`；digest 仅因空格字面量变为 `ba719903…`/`9bd1ea14…` | `res1_check.rs:1537`（只用 `value.is_empty()`，不 trim、不套 `\\S`） |

**关键 notable pass。**

| 变异 | 期望 | 实测 | 证据 |
|---|---|---|---|
| `A03`/`A38`/`A39`：`min_anchor_n=30`、`measured_n=0`/删除 | C1 `anchor.underpowered`（设计 §3.3 `:250`） | 均 exit 0、`valid=true`、C1、caps 加 `anchor.underpowered:C1` | `res1_check.rs:2508` |
| `A06`/`A10`/`A16`：margin=5、upper=15、exact 正事件 | REJECT 或 `E_ANCHOR_EVENTS` + C1 | `A06`/`A10` exit 1、`valid=false`、REJECT；`A16` exit 1、`valid=false`、C1、`E_ANCHOR_EVENTS` | `res1_check.rs:2913`、`:2995` |
| `A05`/`A11`/`A12`：upper==margin、point==margin、upper=15 + `point_only_rejects` | 严格 `>` 不误报 REJECT；point-only 下 upper 超界为 C1 | `A05`/`A11` C2、`findings=[]`；`A12` C1 `anchor.upper_bound` | `res1_check.rs:2913`、`:2957` |
| `A17`–`A22`：freeze `declared`、删除 `frozen_at`、`frozen_at`/receipt 晚于 measured | C1 `anchor.freeze` | 均 C1、caps 加 `anchor.freeze:C1`、`W_ANCHOR_UNFROZEN` | `res1_check.rs:2593` |
| `A23`–`A30`：`same_code_count>0`、exposure 非 `sealed_read`、缺省/null/synthetic/proxy provenance | C1 `anchor.same_code`/`anchor.exposure`/`anchor.provenance_missing`；显式 `real_task` 不 cap | 均 C1；`A27`（null）与缺省同 cap；显式 `real_task` 不 cap | `res1_check.rs:2618`、`:2725`、`:2631` |
| `A35`/`A36`：`evaluation_points` 只 baseline 或删除 | C1 `anchor.single_arm` | 均 C1、caps 加 `anchor.single_arm:C1` | `res1_check.rs:2900` |
| `A42`/`A43`/`A44`/`A45`：`split_refs` 指向 gate/ghost、空数组、重复 | error + C1；空/重复 typed error | `A42`/`A43` exit 1、`valid=false`、`E_ANCHOR_SPLIT_REF` + C1；`A44`/`A45` exit 1、无报告 | `res1_check.rs:2480` |
| `A46`/`C54`/`A47`：删除 anchor、`anchor:null`、point=11 后删除 anchor | 设计 `:283` 的 C1；N1 洗白需被测出 | 均 C1、digest `afbc4539…`、`W_ANCHOR_NOT_MODELED`；`A47` 证明 REJECT 证据被同一路径洗白 | `res1_check.rs:2440`、`:3509` |
| `B03`/`B04`/`B12`/`B13`：role/sealed 别名、anchor selection/feedback=true | 别名 C2；显式 true 报 error | `B03`/`B04` C2；`B12`/`B13` exit 1、`valid=false`、`E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK` | `res1_check.rs:3783`、`:2349`、`:2359` |
| `X04`/`X05`：point=11 后改 method/rule | 不能把 point 回归降级 | 均 exit 1、`valid=false`、REJECT | `res1_check.rs:2913` |

### 2.2 splits 组

| 变异 | 期望 | 实测 | 证据 |
|---|---|---|---|
| `B05`/`B06`/`B07`：gate-1 的 `provenance_class=synthetic`/`public_benchmark_proxy`/null；`D02`/`D03`/`D04`：C3 的 transfer-1 `synthetic`/`public_benchmark_proxy`/删除 | 设计 §6.2 `:609`「没有 provenance 的分数不能进入 C2+」；§3.3 公开 benchmark 行 `:259` 把 proxy 定为 C1/direction-only；约束对象是「分数」而非仅 anchor | gate：`B05` exit 0/C2/digest `64992bfc…`，`B06` C2/`0aae9829…`，`B07` C2/`92a1891b…`；transfer：`D02` C3/`0fd5af23…`，`D03` C3/`c1ede49b…`，`D04` C3/`37cd0f29…`；全部 `valid=true`、`findings=[]` | `res1_check.rs:2519`（逐 split 区块对所有非 anchor split 直接 `continue`；检查在 `:2631`–`:2655`） |
| `D05`（sealed split，`sealed_enforcement=unverified`，无 access log，`sealed="true"`）、`D06`（`verified`、无 log）、`X09`（sealed + `execution_role=anchor`，unverified、无 log）、`X10`/`X11`（verified，无/有 log）、`X12`（`self_attested`）、`D01`（完全没有 sealed split）、`D15`（`role=sealed` 无 `execution_role`） | 设计 §6.4 `:621`：「`convention` sealed 只作 leak check，永不支撑 C3；没有 access log 的 sealed 只能记 `sealed_declared_only`，不是证明」；§3.3 C3 `:235` 要求 pins verified 且无 security event；§3.4 `:263` pins 未验证 → C2 | 全部 exit 0、`valid=true`、C3、caps 只含 `profile:C3`/`verifier.vi_level:C3`、`findings=[]`；`D05` digest `29b679f8…`，`D06` `d5265e41…`，`D01` `37cd0f29…`，`D15` `826df278…`；`X09`–`X12` 的 `anchor.count=39` | `res1_check.rs:1313`（`SplitEntry` 不解析 sealed 字段）、`:872`（结构定义无这些字段）、`:3606`（只检查 role 是否存在） |
| `D01`（C3 无 sealed split，transfer 字段完整）、`D12`（删 `evaluation_points`）、`D13`（`measured_n=0`）、`D15`（`role=sealed` 无 `execution_role`）；综合阶段另测仅有 `role=transfer` 的 transfer split | 设计 §3.3 C3 `:235`：transfer 正增益达预注册 MDE/CI、任务族 disjoint、`shared_change=true`、pins verified、VI3+；§3.4 `:260`–`:263`：transfer 未测或质量不足 → C2 | `D01`/`D12`/`D13`/`D15` 与仅 role 的 transfer 全部 exit 0、`valid=true`、C3、`findings=[]`；`D01` digest `37cd0f29…`，`D12` `80cca25b…`，`D13` `9008159c…`；只有 `D10` 删除 transfer role → C2 | `res1_check.rs:3774`（C3 只要求 gate/anchor/transfer 的 role 成员关系）、`:3606`（只检查 role 缺失） |
| `B09`：gate-1 `measured_n=0`；baseline 的 gate split 本身无 `measured_n`/`task_count` | 设计 §3.3 等级表 `:233`–`:234`：C1 需要 gate 增益>0，C2 需要主效应 CI 排除 0 且达到 MID；§3.4 `:281`：gate 没有可用测量或主端点 missing → UNSCORED，不是 C2 | 均 exit 0、`valid=true`、C2、caps 只含 `profile:C3`/`verifier.vi_level:C2`、`findings=[]`；`B09` 与 baseline 同 digest `92a1891b…` | `res1_check.rs:3774`（gate 只作 role 成员；全文件没有读取 gate `measured_n`/`task_count`/gain 的代码） |

**关键 notable pass。**

| 变异 | 期望 | 实测 | 证据 |
|---|---|---|---|
| `C01`/`D10`/`D14`：C3 缺 transfer、VI2a | C3 缺 transfer → C2；VI2a → C2 | 均 C2、`findings=[]`；`C01`/`D10` caps 含 `splits.roles:C2`，`D14` caps 含 `verifier.vi_level:C2` | `res1_check.rs:3774`、`:3606`、`:3595` |
| `D08`/`D09`：transfer 与 gate/anchor digest 重叠 | C2，`splits.overlap.transfer` | 均 C2、caps 加 `splits.overlap.transfer:C2`；`D09` 另加 `anchor.overlap.transfer:C2` | `res1_check.rs:3642`、`:2850` |
| `B03`/`B04`：`role=sealed` + `execution_role=anchor`、gate 上的 `execution_role=anchor` | 别名仍 C2；gate 上的执行角色被忽略 | 均 exit 0、`valid=true`、C2、`findings=[]` | `res1_check.rs:3783` |
| `B12`/`B13`：anchor split 的 `selection_eligible=true`/`feeds_mutation_feedback=true` | error，`valid=false` | 均 exit 1、`valid=false`、`E_ANCHOR_SELECTABLE`/`E_ANCHOR_FEEDS_FEEDBACK` | `res1_check.rs:2349`、`:2359` |
| `C08`–`C11`/`C14`–`C22`：`mechanism_demo`、VQ `CONDITIONAL`/`UNMEASURED`/`REJECTED`、VI0/VI1/VI2b、same_source、judge 组合 | 按设计 cap 或 REJECT | `mechanism_demo`、VQ、VI、same_source → C1；judge `advisory_only=false`/缺 `same_source` → authority REJECT；judge `same_source=true` → C1；合规 judge 无 cap | `res1_check.rs:3519`、`:3567`、`:3595`、`:3751` |
| `C23`/`C24`：`budget.design_match=false`、`usage_match=unknown` | C1；UNSCORED | `C23` C1 `budget.design_match`；`C24` UNSCORED `budget.usage_match` | `res1_check.rs:3712`、`:3731` |

### 2.3 envelope 与 digest 组

| 变异 | 期望 | 实测 | 证据 |
|---|---|---|---|
| `C25`（`budget.verification_budget={}`）、`C26`（`status=below_required`）、`C27`/`Y14`（`verification_budget_id`）、`Y15`（对象） | 设计 §3.3 验证预算行 `:266`：impact_radius 要求高于 `verification_budget` → `VerificationBudgetExceeded`、评测前 REJECT；§8.1 `:739`：缺 `verification_budget` 记 insufficient（补不齐 UNSCORED），缺失不得声称 C2+ | 全部 exit 0、`valid=true`、C2、caps 只含 `profile:C3`/`verifier.vi_level:C2`、`findings=[]`、digest `92a1891b…`（与 baseline 相同） | `res1_check.rs:1336`–`:1345`（budget 只读 `design_match`/`usage_match`）、`:3956`–`:3961`（只投影这两个键） |
| `C31`/`Y12`：`contamination.status=confirmed` | 设计 §3.3 污染行 `:257` 与 §3.4 `:290`：`confirmed` → 主端点排除、REJECT；§6.7 `:644` 同 | exit 0、`valid=true`、C2、caps 只含 `profile:C3`/`verifier.vi_level:C2`、`findings=[]`、digest `92a1891b…` | `res1_check.rs:3486`（`cap_findings` 无 contamination 维度）、`:4424`（caveat 自认 contamination 未建模） |
| `Y08`（删除 `splits[1].provenance_class`）与 `Y09`（显式 `real_task`） | request_digest 应唯一标识决定 grade 的测量/证据；两个 effective_grade 不同的 claim 不应共享 digest，或分歧有显式版本标记 | 两者 digest 均为 `92a1891b…`；`Y08` exit 0、`valid=true`、C1、caps 加 `anchor.provenance_missing:C1`；`Y09` exit 0、`valid=true`、C2、`findings=[]` | `res1_check.rs:4296`–`:4304`（`real_task` 为默认时省略键；`provenance_present` 只用于 cap） |
| `E11`（`sealed_enforcement=unverified` vs 缺省）、`E13`（`visibility_receipt_digest=a`/`b`）、`Y12`（contamination）、`Y13`（`plan_ref`）、`Y14`/`Y15`（budget）、`E20`（`status=revoked`） | request_digest 是 claim 规范身份；能改变 cap 或生命周期的字段应进入 digest，或被显式版本化排除 | 全部 digest `92a1891b…`；全部 `valid=true`、C2；`status=revoked` 也 `valid=true`、C2 | `res1_check.rs:3934`（`normalize_claim` 只投影固定子集；`normalize_splits`/`normalize_verifier` 同理） |
| `C36`：`change.mutation_kind=bundle`、无 `bundle_members` | 设计 §3.3 Bundle 段：bundle 必须列出全部成员、预期作用与交互假设；§3.3 base predicate B 要求合法单变量 change 或显式 bundle；§3.4 claim 合法性失败 → REJECT | exit 0、`valid=true`、C2、caps 只含 `profile:C3`/`verifier.vi_level:C2`、`findings=[]`、digest `08c835f1…` | `res1_check.rs:1186`（只接受 literal `single`/`bundle`，不读 `bundle_members`） |
| `C30`（`plan_ref` 对象）、`C32`（`scope.claim_scope=capability`）、`C33`（`horizon.generations=1`）、`C51`（deprecated `evidence_grade`）、`C52`（`standard=res1-0.1`） | 这些是 schema 声明的 envelope 字段；`plan_ref`/`scope`/`horizon` 标 `pending_m2`，checker 可以不读，但 capability scope 或与 plan 不一致时至少应被 surface | 全部 exit 0、`valid=true`、C2、`findings=[]`；digest 均为 `92a1891b…` | `res1_check.rs:1128`（`parse_claim` 不读 `plan_ref`/`scope`/`horizon`/`metric`/`population`/`context`） |
| `E15`：`splits` 数组顺序反转，集合/内容不变 | 相同证据集合应得到相同 digest；`split_id` 键控的数组顺序不是语义 | 反转后 digest `d3140873…`，baseline `92a1891b…`；两者均 `valid=true`、C2 | `res1_check.rs:4219`（`normalize_splits` 按输入顺序 map，不按 `split_id` 排序） |

**关键 notable pass。**

| 变异 | 期望 | 实测 | 证据 |
|---|---|---|---|
| `C02`：声明 C4 | `E_C4_NOT_OPEN`，`anchor.not_modeled` 不套 | exit 1、`valid=false`、`E_C4_NOT_OPEN`；caps 不含 `anchor.not_modeled` | `res1_check.rs:989`、`:2445` |
| `C04`/`C05`/`C06`/`C07`：声明 C0/REJECT/UNSCORED/D1 | 按声明保留；improvement 声明 D1 报 `E_GRADE_FAMILY` | C0/REJECT/UNSCORED 按声明生效、`valid=true`；`C07` exit 1、`E_GRADE_FAMILY` | `res1_check.rs:978` |
| `C38`/`C40`/`C49`/`C50`：generation 无 parent、d0+`impact_radius` R2、`expires_at<measured_at`、日期 2026-02-30 | error，`valid=false` | 均 exit 1、`valid=false`、C2；`C38` `E_LINEAGE_PARENT`，`C40` `E_IMPACT_RADIUS`，`C49` `E_DATE_ORDER`，`C50` `E_DATE_FORMAT` | `res1_check.rs:2281`–`:2331`、`:2308`–`:2331` 的 lineage、`:2281`–`:2297` 的日期 |
| `E03`–`E09`、`E17`–`E19`：缺省 vs 显式默认值成对 | 同 digest | 每对同 digest；`task_count` 缺省/0、freeze `declared`/缺省、exposure `not_exposed`/缺省、`regression_events` 0/缺省、margin 10/10.0、lower null/缺省、evaluation_points 顺序、generation 0/缺省、`approval_mode one_shot`/缺省、linkage 不同值均成对同 digest | `res1_check.rs:4219`、`:3934` |
| `X04`/`X05`：point=11 后改 method/rule | 不能把 point 回归降级 | 均 exit 1、`valid=false`、REJECT | `res1_check.rs:2913` |

## 3. owner 裁决

### 3.1 N2 非 anchor provenance：owner-blocked

**裁决。** owner-blocked。gate/train/transfer 等非 anchor split 的 provenance cap 是否实现属 R1-8，未签前不落地；transfer 不豁免 §6.2 的「分数」约束。

**原文。** 设计 `:652`：「gate/train 等非 anchor split 的 provenance、`sealed_enforcement` 的 `verified`/access log 读取、probe 灵敏度与污染状态本身仍未建模，留待 R1-8 与 owner 签署。」正文 `:609` 又写「没有 provenance 的分数不能进入 C2+」，`:259` 把 `public_benchmark_proxy` 定为 C1/direction-only。

**判断。** 正文规则与执行状态实现范围直接冲突；第一轮 `§2.2` 把两说并列，第二轮 `§3.1`/`§3.5` 判为 owner。实测 gate 缺省/synthetic/proxy 仍 C2、transfer proxy/缺省仍 C3，是真实证据通胀路径，但实现范围已被明文交给 owner。transfer 不例外：§6.2 约束「分数」而非仅 anchor，公开 benchmark 行不限于 anchor，C3 又要求 transfer 正增益。

**owner 问题。** 执行状态 `:652` 是收窄 §6.2/§3.3（provenance cap 只覆盖 anchor split），还是正文生效（覆盖 gate/train/transfer 等全部 split，transfer 不例外）？若正文生效，是否批准下一批把逐 split provenance 检查扩展到非 anchor split，并对 proxy/缺省 transfer provenance 按 §3.3 公开 benchmark 行封 C1？

**安全下一步。** 不写 cap 代码；把「执行状态收窄 vs 正文生效」作为 R1-8 显式选项提交 owner；附现成规格（在 `check_anchor` 之外加逐 split provenance 检查，测试 helper 与 C2 fixture 的 gate split 补显式 `real_task`，digest 不变）；把当前 fail-open 登记为已知缺口，不改校验行为。

### 3.2 N1 缺顶层 anchor：design-implementable（披露与 pin），改判归 R1-3

**裁决。** design-implementable。C1 政策本身是设计明文；只有改判 UNSCORED/typed error、要求显式 NOT_RUN receipt 与 digest/ledger 绑定归 owner（R1-3）。规避披露与回归 pin 可立即做。

**原文。** 设计 `:283`：「anchor NOT_RUN、少于 5 条、未冻结、same-code 或 direction-only | C1（机制演示另记 `mechanism_only`）」；`:233` 的 C1 行同义。

**判断。** R1-3（`:900`）要签的是语义变化，不是 C1 本身。删除顶层 anchor 把已测 REJECT 变 C1/valid 的披露不改政策、不改 digest、不动报告 shape；第二遍 `§3.1`/`§3.5` 也明确「披露与回归 pin 不需改政策」。只有改判与 anchor 入 digest 属 owner；后者还涉及 R1-13/R1-17。

**owner 问题。** C2/C3 improvement 缺顶层 anchor 是否维持 C1，还是改为 UNSCORED/typed error，或要求显式 anchor NOT_RUN receipt 并与 digest/ledger 绑定（R1-3）？是否同时把 anchor 存在性与内容摘要纳入 request_digest（R1-13/R1-17）？

**安全下一步。** 在 README 与一条 caveat 写明「删除顶层 anchor 会把已测 REJECT 降为 C1/valid」，加一条断言该行为的回归测试（A10 → 删除 anchor）；保持 C1 政策与 digest 不变。owner 裁决前不改判。

### 3.3 N4 canonicalization_version：owner-blocked

**裁决。** owner-blocked。落点、版本串与 digest domain 全归 R1-13/R1-17；未签前只允许不改 digest、不改报告 shape 的纯文档说明。

**原文。** 设计 `:779`：「报告与 hash 输入都必须带 `canon_version`，并加 golden-vector 测试，否则两个正确实现会得到不同 hash。哈希函数与规范化版本本身也要进入 bundle。」决策表 `:910`（R1-13）与 `:914`（R1-17）均未签。

**判断。** 任何写进报告或进入 `request_digest` 的值都会改 CLI 13 键 shape 或旧 digest pin，是契约变更而非实现细节。第二轮 `§3.1`/`§3.5` 一致判 owner；连新增 `unversioned` 常量或新增 caveat 也要求 owner 允许。

**owner 问题。** `canonicalization_version` 落在哪里（报告字段/模块常量/仅文档）、版本串取什么、是否进入 `request_digest` 的 canonical 输入？签 R1-13/R1-17 前，是否允许不进入 digest、不改 CLI shape 的纯文档缺口说明？

**安全下一步。** 不动 digest 与报告 shape；只在实现笔记/README 记录「规则 4 改变了 canonical 输入但缺版本标记」的纯文本缺口；不加 caveat、不加序列化常量、不钉版本串。

### 3.4 C3 sealed：owner-blocked（R1-8 + M2x）

**裁决。** owner-blocked。`--res1-check` 是否承担 C3 sealed gate 属 R1-8；`verified` receipt 本身依赖 M2x/Linux-container 与独立方，`--res1-plan` 的负向逻辑是现成参考但未签前不搬。

**原文。** 设计 `:621`：「`convention` sealed 只作 leak check，永不支撑 C3；单用户自批的 allowlist/access log 必须标 `self_attested`，不能支撑对外 claim。没有 access log 的 sealed 只能记 `sealed_declared_only`，不是证明。」`:648` 又写「`sealed_enforcement=convention` 或无 access log：不能当 held-out 证明；C3 需要 `verified` 与独立验证」。

**判断。** 相对设计这是缺口，但执行状态 `:652` 明确把 `sealed_enforcement` 的 `verified`/access log 读取留给 R1-8 与 owner；`verified` 又依赖 M2x 的 mount namespace 与 OS 强制 receipt（M2a 只能到 `convention`）。`--res1-plan` 已按非 verified 发 warning 并计入 `max_claim_grade`/`sealed_blocks_c3`（`res1_plan.rs:1148`、`:1600`–`:1614`），但搬进 `--res1-check` 会改变现有 C3 claim 的 valid/effective。

**owner 问题。** `--res1-check` 是否承担 C3 sealed gate：接受 `sealed_enforcement`，把 convention/partial 封 C2 并令 C3 无效？若是，是否以 `--res1-plan` 的 `sealed_blocks_c3`/`max_claim_grade` 为参考实现？还是保持 check 不读 sealed、plan 只作 planning 直到 R1-8 签署？

**安全下一步。** 不在 check 读取 sealed 字段；文档记录 plan 与 check 的不对称（plan 已按非 verified 封 C2，check 不读）；若 owner 批准，按 plan 现成逻辑移植，并保留 M2x verified receipt 为外部前置。

### 3.5 verification_budget：owner-blocked（R1-15）

**裁决。** owner-blocked。单位、默认值、半径—预算映射与「缺失 → insufficient → UNSCORED」均归 R1-15；当前保持「schema 有、checker 不读」。

**原文。** 设计 `:739`：「默认值、容差与「半径—预算」映射由 owner 在签署时给出（R1-15）；本文只给字段与判定规则，不写已生效数值。」同段又写「`verification_budget` 仍未进 `cap_findings`，所以 `valid=true` 不表示验证预算已满足」；决策表 `:912` 未签。

**判断。** 实测 `C25`/`C26`/`C27`/`Y14`/`Y15` 全部 C2 且同 digest。缺失降级会改变所有省略该对象的旧 C2+ claim；先实现再补签会把未签默认值变成事实。

**owner 问题。** 先签 R1-15：各列单位与 `required_minimum` 默认值、半径—预算映射、以及「缺失记 insufficient、补不齐降 UNSCORED」是否生效？生效后是否一次性实现 `VerificationBudgetExceeded` 与缺失降级？

**安全下一步。** 保持 schema 有、checker 不读与 caveat 声明；owner 签署后作为单一批次实现 `cap_findings` 与评测前 REJECT。

### 3.6 VQ/VI verified receipt：external

**裁决。** external（平台 + 独立方）；owner 签的是要求与阈值（R1-7），不是 receipt 本身。

**原文。** 设计 `:569`：「只有 `VI2a` 可支撑 C2；它需要 M2x 已验证的 VQ-G5/G6（隔离与可见性/network），M2a 在 macOS 只能到 `convention`，所以 M2a 不提供 C2。」`:565` 的 VI 表与 `:904` 的 R1-7 给出同样边界。

**判断。** 产生 verified receipt 需要 M2x/Linux-container 平台与独立 verifier；仓内 checker 只能读自报 `vq_status`/`vi_level`/`same_source`。即使 R1-7 签署，receipt 仍须外部平台产出。

**owner 问题。** v0.1 是否维持「C2 需 VI2a + VQ-G5/G6 verified」为未签要求（R1-7），还是接受 checker 只读自报字段并明确声明 `valid=true` 不等于 verified？verified receipt 的产出是否确认依赖 M2x/外部平台、不在本仓范围？

**安全下一步。** 文档继续声明 `valid=true` 与 C2 fixture 不等于 verified、checker 只读自报字段；不新增 receipt 校验；把 M2x + 独立 verifier 登记为外部阻塞。

### 3.7 T-03 的 point≤margin<upper 读法：owner-blocked（R1-3）

**裁决。** owner-blocked。T-03 的边界、方向与最小 anchor 数必须由 owner 签署；checker 继续用 claim 自报的 `rule`/`margin_pp`。

**原文。** 设计 `:238`：「`point≤margin<upper` 归 C1/insufficient 还是 REJECT 仍未签（T-03），边界、方向与最小 anchor 数必须由 owner 签署。」矩阵 `:251` 把该读法标为待 R1-3。

**判断。** 当前实现按所选 rule 执行严格 `>`；`A05`/`A11` 的边界不误报，`A12` 的 upper 超界在 `point_only_rejects` 下为 C1；这是 rule 自报的直接结果。T-03 改判会改变所有边界 claim 的 effective grade。

**owner 问题。** T-03：`point≤margin<upper` 应读作 C1/insufficient 还是 REJECT？签署前 checker 是否确认只按 claim 自报的 `rule`/`margin_pp` 运行？

**安全下一步。** 不写任何默认读法；把 T-03 作为 R1-3 的显式选项提交 owner；可行性探测只用只读 `--res1-plan`。

### 3.8 G_min：owner-blocked（R1-10）

**裁决。** owner-blocked。`G_min` 是 `horizon.g_min` 预注册输入，状态 `pending_owner`，无默认值；未签值不得当作现行阈值。

**原文。** 设计 `:907`：「`G_min` 是 `horizon.g_min` 预注册输入，状态 `pending_owner`，无默认值：候选 3 是拟合一条斜率的最小代数，候选 4 才能检验加速度；任一未签值都不得当作现行阈值。」§7.4 `:709` 写「建议 ≥3，待签」。

**判断。** checker 目前不读 `horizon`/`G_min`，`C33` 的 `horizon.generations=1` 不进 digest 也不 cap；这属 schema-only/pending，不是本轮可自行写的阈值。minimum anchor 数 5/10/29/59 同属 R1-3/R1-10 待签。

**owner 问题。** G_min 取 3、4 还是别的值？minimum anchor 数 5/10/29/59 分档是否按 RES-0 决策 2 建议签署？签署前 checker 是否确认只按 claim 自报值运行、不写默认阈值？

**安全下一步。** 不写任何默认阈值、不因 `min_anchor_n=1` 拒绝；保持 claim 自报；把 T-03 与 G_min 作为 R1-3/R1-10 的显式选项提交 owner。

## 4. 第二轮报告回归

**上一轮 7 条 reverify 项。** 全部闭合：underpowered 已归 coverage 级（`res1_check.rs:2508` 由 `count < min_anchor_n` 的 coverage 检查触发，第二轮 `§2.3`/`§3.2` 一致）；`--res1-plan` 的 sealed 行为准确（`res1_plan.rs:1148` 对非 verified 发 warning，`:1600`–`:1614` 把 `sealed_enforcement` 计入 `max_claim_grade`/`sealed_blocks_c3`）；scope 扩展归因到位（[身份字段校验](2026-11-16-res1-identity-validation.md):184 写「属于必要 scope 扩展，已在遗漏审计 §9 登记」，[第一轮遗漏审计](2026-11-16-res1-omission-audit.md):272 确在 `## 9. Implementation status（身份校验批次）` 段内）；README 无新链接措辞准确（根 README 有 42 条其它 research 链接、0 条指向四份新报告，评测器 README 仅 `:773` 描述 C2 fixture）；helper 有意省略说明到位（`tests/res1_anchor_manifest.rs:114`–`:120` 明确 `anchor_claim()` 有意省略 `provenance_class`/`exposure_status`/`evaluation_points`、effective grade 为 C1、非 C2 evidence fixture）；caveat「未枚举」措辞成立（主 caveat `res1_check.rs:4424` 含 catch-all「the remaining anchor.* dimensions described by the anchor_checks_opt_in caveat」）；设计 §11.1 已链接第二轮报告并写「二十三份报告」，实际为 23 份 research 加 1 篇 system schema 笔记；本报告已进入该导航。

**新漂移（已修）。** 第二轮执行摘要 `:23` 曾写「§11.1 已含 21 篇并补入 claim schema 收口」，而同报告 `§4.3`/`§5` 与设计 `:918` 均为「二十二份」；现已改为「第二轮时已含 22 篇（含本报告）」。本报告加入后设计 §11.1 为 23 篇，三处口径一致。

**旧行为句与计数（审计时）。** 七份 `Status: current` 文档当时仍保留旧句，逐行命中：全面复盘 `:51`/`:154`（「缺 anchor 只 warning、grade 不变」「C3 的 sealed 与 verification_budget 从不读取」）、C2 anchor readiness `:54`/`:218`、readiness review `:48`、claim schema consolidation `:399`、fail-closed 加固 `:100`（「三份 fixture 都是 C1 gate-only，没有 C2+ fixture」）、身份校验 `:125`、第一轮遗漏审计 `:122`。这些旧句与当前 C2 fixture 及 fail-closed 行为不一致，属文档漂移而非机械错误。审计时（机械加固前）计数可复核：`res1_check.rs` 157、`res1_schema.rs` 29、`res1_golden.rs` 8 个测试函数/166 条 vector（17 negative、12 boundary、15 positive、24 profile、74 re-grade、17 S2、7 judge）、`res1_anchor_manifest.rs` 44；包内 `cargo test -p orsi-eval-demo --offline -- --list` 877 项，workspace 1,038 项；机械加固后为 `res1_check` 163、`res1_schema` 29、包内 883、workspace 1,044（见 [机械加固 note](../notes/implemented/architecture/2026-11-16-res1-mechanical-hardening.md)）；`参考项目/` 47 个真实目录减 3 个已装 CLI 得 44 个研究参考；默认文档面 `node .agents/tools/check-docs.mjs --strict` 为 120 篇/0 告警（不含本报告；本报告加入后为 121 篇/0）；`git diff --check` 退出 0。

**仓库卫生。** 审计时 `git status --porcelain` 为 14 个已改路径加 8 个未跟踪路径：5 份 research（coverage、fail-closed、identity、omission、omission-second-pass）、2 个 workflow 脚本（`res1-omission-second-pass-workflow.js`、`res1-mutation-audit-workflow.js`）、1 个 C2 fixture；本报告加入后为 9。两个 workflow 脚本已在审计后删除；当前未跟踪为 6 份 research 加 1 个 C2 fixture（本报告加入后 7 个）。第二轮 `§4.1` 写「本报告加入后未跟踪为 7」是第二轮成文时快照，不代表当前数。

## 5. 下一批最小项

**按行为风险排序。**

1. 【可直接做】N1 规避披露与回归 pin：在评测器 README 与一条 caveat 写明「删除顶层 anchor 会把已测 REJECT 降为 C1/valid，且 digest 与干净删除相同」，加一条 A10 → 删除 anchor 的回归测试；不改 C1 政策、不改 digest、不动报告 shape。
2. 【owner，R1-8】非 anchor provenance 与 C3 sealed：把「执行状态 `:652` 收窄 vs 正文 `:609`/`:621` 生效」作为显式选项提交 owner；附现成规格（逐 split provenance、sealed enforcement/access log、transfer 不豁免）与 `--res1-plan` 参考实现；未签前不写 cap。
3. 【owner，R1-3】N1 政策与 anchor 身份：缺 anchor 是维持 C1，还是 UNSCORED/typed error/NOT_RUN receipt；anchor 存在性与内容摘要是否入 digest（后者并 R1-13/R1-17）。
4. 【owner，R1-3/R1-10/R1-6】阈值与统计默认值：T-03 的 `point≤margin<upper` 读法、G_min、min_anchor_n 下限、margin 绑定 prereg、TOST 的 alpha/MDE/MID 与 method receipt；未签前 checker 只按 claim 自报值运行。
5. 【owner，R1-15】verification_budget：单位、默认值、半径映射、缺失降级与 `VerificationBudgetExceeded` 一次性实现。
6. 【owner，R1-6/R1-17】gate 主效应：C2 fixture 自身没有 gate 测量，schema 也不携带 gate gain/CI/MID；先定字段与 fixture 形状，再实现「缺失/0 → UNSCORED」。
7. 【owner，R1-13/R1-17】digest 身份：canonicalization_version 落点、provenance presence、sealed/budget/contamination/plan_ref/status/visibility 入 digest、set 类数组排序；未签前不改 digest。
8. 【owner，R1-8/S2】contamination：`confirmed → REJECT`、`suspected/unknown → C1`、probe sensitivity；当前只记 caveat。
9. 【external】VQ/VI verified receipt：M2x 平台与独立 verifier；仓内只读自报字段。
10. 【可直接做】低风险机械检查：`claim_id`/`change.case_id` 加 `trim` 后非空或 `\\S` typed error；`prereg.frozen_at ≤ measured_at`（与 split 的 `:2549`–`:2557` 同法）；重复 `split_id` typed error；测试 helper 与 C2 fixture 的 gate split 补显式 `provenance_class=real_task`（digest 不变）并在 fixture 旁注明它没有 gate 测量、不是 C2 证据。
11. 【待 owner 确认后可直接做】root/anchor/non_inferiority/split/budget 未知键闭合：schema 头与 consolidation `:401` 把对象闭合记为待 owner 确认的实现选择；确认后按 `verifier`/`approval_grant` 同法用 `reject_unknown_keys` 落地。
12. 【需契约后可直接做】freeze receipt 绑定与 disjointness 缺失：anchor manifest 已定义 `freeze_receipt.digest = sha256({task_set_digest, selection_digest, frame_digest, n, recorded_at})`，checker 没有 frame/selection 输入，直接比较不可行；下一批要么引入 manifest receipt/reveal，要么由 owner 定「缺 receipt 即 C1」。缺 `disjoint_from` 的 cap 同属此契约。
13. 【可直接做】文档卫生：第二轮 `:23` 已改为「22 篇（含本报告）」；本报告已加入设计 §11.1 并把「二十二份」改为「二十三份」；两个 workflow 脚本已删除；剩余是把 `§4.1`/`§5` 的未跟踪计数按当前 7 个更新、修第二轮 §4.3 与本报告 §4 列出的七份旧行为句、跑 `node .agents/tools/check-docs.mjs --strict` 与 `git diff --check`，按显式路径暂存。

**不建议的下一批动作。** 一，不得把 `valid=true` 或 C2 fixture 当作「C2 已闭合」的验收依据；二，不得在 R1-8 未签前把非 anchor provenance 或 sealed 读取写成「已实现」；三，不得为了消除 N1 洗白而临时删掉 C1 政策或改 digest 而不走 R1-3/R1-13/R1-17；四，不得用公开 benchmark 或 synthetic 数据补 C2 anchor 缺口。

## 6. 覆盖限制

**变异数量与构成。** 226 份 claim：148 条字段/小组合变异、40 条 digest 对照、14 条 run2 变异、17 条 run2 digest 对照、7 条 run3 探测；全部围绕同一份 C2 fixture，C3 变体由 `make_c3` 追加 transfer split 构造。综合阶段重跑六组关键探测与 `run3.py`；其余结果取自 `/tmp/res1-mutations/results.json`/`results2.json` 与脚本输出。

**未覆盖字段。** `status`/生命周期、`plan_ref`、`scope`、`horizon`、`standard`、`metric`/`population`/`context`、`bundle_members`、`sealed`/`sealed_enforcement`/`sealed_access_log_digest`/`sealed_allowlist_digest`/`self_attested`、`verification_budget` 内部各列、`contamination` 内部字段、`visibility_receipt_digest`、`jvr`、`judge.calibration`、canonical budget 的 `design`/`actual_usage`；这些字段 checker 不读或只作 schema-only，变异只能证明其不影响当前输出，不能证明其语义正确。

**未跑命令。** 综合阶段未重跑 `cargo test --workspace --offline`、`cargo clippy`、`cargo fmt --check`（§4 的计数来自 `cargo --list` 与静态 `rg`，fmt/clippy 结果来自上一轮回归）；未跑 `--res1-plan`/`--res1-anchor-sim`/`--res1-anchor-manifest` 测试目标；未运行 JSON Schema validator（仓内没有 validator crate，`--res1-check` 不跑 schema）；未做外部 anchor 池、数据许可、法务、独立审计、真实 sealed/M2x 平台或跨 claim ledger/replay 核查；未做随机化/fuzz 或跨 fixture 变异。

**构造限制。** 变异均为单文件、字段级或小组合改动，没有多 claim 链、跨代 lineage、多 verifier 或多 principal 场景；没有用 C1/C3 之外的 declared grade 作为 base（C3 由 `make_c3` 构造）；`A37` 的 1000 与 `A04` 的 n=1 是合成极值，不代表真实测量分布；所有 digest 结论只对当前 canonical form 成立。

**相关。** [第二轮遗漏审计](2026-11-16-res1-omission-audit-second-pass.md)、[第一轮遗漏审计](2026-11-16-res1-omission-audit.md)、[fail-closed 加固](2026-11-16-res1-fail-closed-hardening.md)、[身份字段校验](2026-11-16-res1-identity-validation.md)、[覆盖加固](2026-11-16-res1-coverage-hardening.md)、[RES-1 设计草案](../plans/2026-11-13-res1-design.md)、[checker note](../notes/implemented/architecture/2026-11-14-res1-check-validator.md)、[评测器 README](../../packages/orsi-eval-demo/README.md)、[根 README](../../README.md)。