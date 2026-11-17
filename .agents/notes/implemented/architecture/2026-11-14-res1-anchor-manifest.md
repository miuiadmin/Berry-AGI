# Agent Note: RES-1 anchor frame 确定性选样器 `--res1-anchor-manifest`

Status: implemented — 新增只读 `--res1-anchor-manifest <path>`，从本地 `res1-anchor-frame-1` 生成确定性的 nested anchor manifest、纯 task set `task_set_digest`、绑定 frame/n 的 `selection_digest`、`freeze_receipt` 与 task-ID 级 disjointness（`checked_digest` 原样转交 frame 声明的目标 split digest），输出 `res1-anchor-manifest-1`；不调用模型、不写仓内数据、不联网、不测量、不认证 claim

## 背景

[RES-1 设计草案](../../../plans/2026-11-13-res1-design.md) 要求 anchor 集合按目标样本量冻结，并且同一 frame 的 5/10/29/59 等嵌套集合要能复算、能给出 task set digest 与 freeze receipt。现有 `--res1-check` 只按 claim 自带的 `task_set_digest`/`freeze_receipt` 做结构检查，不生成这些值；`--res1-plan` 只算 planning 数值。缺一个本地、离线、确定性的选样入口，导致实验卡里的 anchor 集合只能手写，无法复算 nested superset 是否成立，也无法机械检查 anchor 与其他 split 的 task-ID overlap。

## Decision

- 新增 `--res1-anchor-manifest <path>`，只读一份本地 `res1-anchor-frame-1` frame，输出 `res1-anchor-manifest-1`。它不跑 suite、不调用模型、不联网、不写文件。
- 必填 `schema_version`（必须 `res1-anchor-frame-1`）、`frame_id`（非空）、`recorded_at`（真实 `YYYY-MM-DD`）、`seed`（非空）、`target_sizes`（非空、严格升序、每项 ≥1）、`min_per_family`（≥1）与 `tasks`（非空）。每个 task 必填 `task_id`（非空且唯一）、`family`（非空）、`provenance_class`（`real_task`/`public_benchmark_proxy`/`synthetic`）、`source`（非空）、`content_sha256`（`sha256:<64 hex>` 或裸 64 hex，统一规范成 `sha256:<64 小写 hex>`）与 `exposure_status`（`not_exposed`/`gate_read`/`feedback_exposed`/`sealed_read`）。可选 `other_splits` 每项 `{split_id（非空且唯一）, task_set_digest（非空）, task_ids}`；`task_ids` 按集合去重排序，splits 按 `split_id` 排序。`other_splits[].task_set_digest` 是该 split 在 claim 侧 `splits[].task_set_digest` 的声明值，manifest 原样回显为 `checked_digest`，不本地重算。未知字段忽略；缺必填、类型、枚举、重复 id、非法 SHA 都是 typed error（退出 1）。
- 选样确定性：family 用 `BTreeMap` 字节序，族内按 `sha256(seed + "\n" + task_id + "\n" + content_sha256)` 升序（平局用 `task_id`），按 family 顺序每轮各取 1 条，直到 `n` 条或耗尽。round-robin 序列与 `n` 无关，`target_sizes` 严格升序，因此较小 `n` 的集合是较大 `n` 集合的前缀，nested superset 是构造性质而不是事后断言。
- 状态：`min_per_family` 是选样下限，不是 frame 级池子门槛。一个 manifest 只有在该 frame 的每个 family 上都选到至少 `min_per_family` 条时才是 `ok`；因此 `n < families × min_per_family` 或某族池子/选中数不足时记 `insufficient`，但选样仍继续。`insufficient_reasons` 给机读原因（`n_exceeds_available`、`family_below_min_per_family`，按该顺序），报告级 `family_pool_counts` 与每 manifest 的 `family_selected_counts`（未覆盖族记 0）给逐族计数，`required_n`/`available_n` 如实输出。选中 task_id 出现在 `other_splits` 中时 `status=overlap`；优先级为 `insufficient` > `overlap` > `ok`。`other_splits` 的零 overlap 条目也全部输出。
- 两个 digest 分工，全部用键排序、无空白、UTF-8 的紧凑 canonical JSON 复算。`task_set_digest = sha256(sorted [{task_id, content_sha256}])` 是纯 task set 身份：与 frame、请求的 `n`、输入顺序无关，同一组任务跨 frame 同值，因此 `--res1-check` 用它做「同一 task set」判断不再被 frame 元数据干扰；claim 的 anchor split `splits[].task_set_digest` 填这个值。`selection_digest = sha256({frame_digest, n, selected})`，`selected` 按选样顺序，绑定 frame 与请求的 `n`；`freeze_receipt = {kind:"anchor-frame-v1", digest: sha256({task_set_digest, selection_digest, frame_digest, n, recorded_at}), recorded_at}`。`frame_digest` 是规范化 frame（只保留已知字段、tasks 按 id、splits 按 id、`other_splits[].task_set_digest` 原值保留、SHA 已规范化、缺省与空 `other_splits` 等价）的 SHA-256，因此未知字段与等价 SHA 拼写不改变 digest，而只改目标 split 的声明 `task_set_digest` 会改变 `frame_digest`，并经由它改变 `selection_digest` 与 `freeze_receipt.digest`（`task_set_digest` 与 `selected_ids_digest` 不变）。
- `disjointness` 每个 split 输出 `{split_id, task_overlap_count, checked_digest, selected_ids_digest}`：`task_overlap_count = |selected ∩ split.task_ids|`（去重集合计数），`checked_digest` 是 frame 中该 split 的 `task_set_digest` 原样回显（即 `--res1-check` 在 `splits[].disjoint_from[].checked_digest` 处要求的值），`selected_ids_digest = sha256(canonical(sorted selected ids))` 只是本次选中集合的 fingerprint。`disjointness` 对应 claim 的 `disjoint_from`，字段可逐个平移。
- CLI 只允许 `--json` 同伴；缺值、多余 positional 与任何其他 flag 混用退出 2；文件缺失、坏 JSON、未知 schema、非法字段退出 1；任一 manifest `status != ok` 也退出 1，但完整输出仍打印。人类摘要每个 `n` 一行，给 status、n、available、families 与每个 split 的 overlap 计数；`insufficient_reasons` 与逐族计数只在 JSON 中输出。
- manifest 到 claim 的填写契约：anchor split 的 `task_set_digest` 用 `manifest.task_set_digest`，`disjoint_from[].checked_digest` 用 `disjointness[].checked_digest`，`task_overlap_count` 用同名计数；anchor split 的 `freeze_receipt` 用 `manifest.freeze_receipt`，并设置 `freeze_state=frozen` 与不晚于 claim `measured_at` 的 `frozen_at`（通常取 `freeze_receipt.recorded_at`）。这些检查是 opt-in：只有 claim 带顶层 `anchor` 对象时 `--res1-check` 才运行 S2 anchor 检查；不带 `anchor` 对象时只报 `W_ANCHOR_NOT_MODELED`、不会报 stale/unfrozen，但 C2/C3 improvement claim 会另加 `anchor.not_modeled` C1（2026-11-16 起）。带 `anchor` 对象时，claim 中目标 split 的 `task_set_digest` 必须等于 frame 的 `other_splits[].task_set_digest`，否则报 `W_ANCHOR_DISJOINT_STALE` 并 cap C1，缺 `freeze_receipt`/未冻结/冻结时间晚于 `measured_at` 报 `W_ANCHOR_UNFROZEN` 并 cap C1。端到端测试同时覆盖匹配、stale 与无 `anchor` 对象三种情况。
- 报告固定 caveats：`self_attested`、not a statistical proof、selection is deterministic not random、disjointness is task-ID level only。`freeze_receipt` 只是本地计算回执，不是外部 attestation。

## 备选

- 让某族不足 `min_per_family` 直接报 typed error：会让一个可用但覆盖不足的 frame 完全无法产出可审计的选样记录；选择 `insufficient` 状态并在输出中保留全部 manifest，更符合「不静默降级、但如实报告」的目标。否决 error 方案。
- 用随机抽样或 Python `random` 风格洗牌：不可复算，也会让每个 `n` 独立抽样破坏 nested superset。否决。
- 只做库函数、不加 CLI：实验卡与人工复核无法直接复算 digest；CLI 与 `--res1-plan`/`--res1-check` 同构，成本低。否决。
- 把 `other_splits` 的 overlap 做成语义/内容级检查：需要额外语料与相似度阈值，超出本轮机械选样范围，也会引入未签署规则；本轮明确只比较 task_id。否决。
- 解析阶段把 `insufficient` 与 `overlap` 合并成单一 warning 字段：输出 schema 需要一个可判定的 status 才能让 CLI 失败关闭；保留三值状态并写清优先级。否决双字段方案。

## 后果

- 仓库现在可以用 `--res1-anchor-manifest` 从一份本地 frame 复算嵌套 anchor 集合、纯 task set digest、selection digest、freeze receipt 与 split overlap；`tests/res1_anchor_manifest.rs` 44 项覆盖 nested superset、确定性、`min_per_family` 选样下限与 insufficient reasons、overlap、typed error、golden digest 向量、只改 `other_splits[].task_set_digest` 时 frame/selection/freeze digest 全变而 task-set 身份不变、Gregorian 日期表驱动边界、输入重排/缺省空 splits/大小写 SHA、逐族计数、manifest→claim→`--res1-check` 库级与 CLI 级端到端（含冻结回执与无 `anchor` 对象反例）、JSON shape、CLI 退出码与不写文件。
- 它不测量 pass rate、不计算非劣/置信区间、不检查内容或血缘；`task_overlap_count=0` 不证明两个 split 独立，`self_attested` 的 frame 仍可被有写权限的人替换成另一份 digest。
- `checked_digest` 只是转交 frame 对目标 split `task_set_digest` 的声明，manifest 不核对它是否等于目标 split 的真实内容摘要；它能让 claim 侧 stale 检查可执行，但不把 frame 的声明变成独立证据。
- 选样只依赖 `seed`、`task_id`、`content_sha256` 与 family 排序；`provenance_class`、`source`、`exposure_status` 只进入规范化 frame digest，不参与排序、`task_set_digest` 或状态。这是有意的：exposure 与 provenance 是 claim 侧检查器的输入，不是选样权重。
- 它不改变 `--res1-check` 的阈值与 cap、不写 ledger、不改变任何 grade；manifest 给出的 `task_set_digest`/`selection_digest`/`freeze_receipt` 与 `disjointness[].checked_digest` 可由 claim 作者直接填写，端到端测试固定了匹配与 stale 两种行为，但 claim 是否如实采用 manifest 值仍由作者与 owner 负责。

## 相关

- [RES-1：change-centric RSI/Agent 评测标准（设计草案）](../../../plans/2026-11-13-res1-design.md)
- [RES-1 决策计算器笔记](2026-11-13-res1-decision-calculator.md)
- [RES-1 claim envelope 检查器笔记](2026-11-14-res1-check-validator.md)
- [评测器 README（`--res1-anchor-manifest` 输入输出与示例）](../../../../packages/orsi-eval-demo/README.md)
- [res1_anchor_manifest 实现](../../../../packages/orsi-eval-demo/src/res1_anchor_manifest.rs)
- [res1_anchor_manifest 测试](../../../../packages/orsi-eval-demo/tests/res1_anchor_manifest.rs)
