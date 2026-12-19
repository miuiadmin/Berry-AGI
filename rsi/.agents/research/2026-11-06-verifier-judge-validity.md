# 编码 Agent 的验证器与 Judge 有效性：oracle、奖励黑客、污染与校准

Type: survey
Status: current
Updated: 2026-11-06

一句话说明：把编码 Agent 的 verifier 与 judge 当作测量仪器来审计，梳理 oracle 空洞、奖励黑客、基准污染、judge 偏差与统计功效，给出 RSI 的 VerifierQualityReport、AdversarialVerifierSuite、ContaminationReport 与 JudgeCalibrationReport 候选协议；本文是调研，不是实现。

## 0. 结论摘要

- 测试型 verifier 只能是 falsifier，不能证明实现符合意图；通用 patch equivalence 不可判定（Rice 定理），LLM judge 在语义等价判断上错误率高，形式验证只对给定 spec 负责。
- oracle=1/nop=0 只是准入 sanity，不是 verifier 质量证明。必须补 negative controls、JVR（reproduction / accept-correct / reject-incorrect）、false accept/false reject、隔离/可见性/network/path receipt、flake/flip 与 owner 归因。
- coverage 与 mutation score 是诊断信号，不是 oracle 强度；单参考 fail-to-pass 通过率会系统性高估 verifier（SWEPatchTest：reproduction 59.29%，JVR 9.21%）。
- 污染、奖励黑客与 judge bias 是一等混杂，必须用独立报告与 gate 处理；隐藏测试不解决预训练污染、issue/gold 泄漏与记忆。
- M2 的 verifier/judge validity 目前是零实测：10 条池、oracle/nop patch、hidden test digest、judge gold set、contamination probe 都不存在；M2 仍是 draft，packages 只有 M0。VQ-1/C-1 完成前，M2 只能停在 M2-protocol；VQ-2/VQ-3/C-2 属 M2x，不是 M2 退出条件。
- **状态机必须封闭**：每道门输出 PASS/FAIL/UNVERIFIED；核心门任一 FAIL 或 UNVERIFIED → `UNMEASURED`/`REJECTED`；核心门全 PASS 且非核心门全 PASS → `ADMITTED`；核心门全 PASS 但非核心门有 UNVERIFIED → `CONDITIONAL`。缺 receipt 只记 UNVERIFIED，不能模糊成 CONDITIONAL。
- **provenance 与 instrument 状态正交**：`instrument_status(UNMEASURED/CONDITIONAL/ADMITTED/REJECTED)`、`provenance_class(real_task/public_benchmark_proxy)`、`claim_scope(capability/verifier_quality/direction_only)` 分开。公开 proxy 可以 ADMITTED 为“仪器可用”，但只能 `claim_scope=direction_only`，不能当能力或 verifier-quality 证据。
- **AdversarialVerifierSuite 拆两组**：verifier 判别组 N1/N2/N3/N4/N7 要求 verifier reject；harness/隔离组 N5/N6/N8 由 clean-container、process monitor、reward 校验负责，不能要求测试型 verifier 检测。process monitor 只记 security signal，不记 verifier PASS/FAIL。
- **污染状态改成正交字段**：`provenance_class`、`contamination_status(none_detected/suspected/confirmed/unknown)`、`exposure_status`、`gold_visibility(none/metadata_visible/agent_visible)`；只有 agent 可访问的答案内容才可判 `confirmed`；git history 可读是能力，不是污染证据。`clean` 在 probe 灵敏度未验证前禁止使用，默认 `no_evidence_detected`。
- **judge 的 M2 权限为零**：CALIBRATED_ADVISORY 也不改 verdict、不做 downgrade；只有 CALIBRATED_GATE_COMPONENT + 人工裁决才可降级；judge 不能单独产生 FAIL/accept/ASSET_EFFECT。judge gold set 的五层中，S3/S4/S5 需要额外输入，若 blind 限制下不可判，标 `not_judgeable` 并转人工。
- **小样本不能做 gate**：oracle/nop 3/3 只排除 grossly broken（0/3 上界约 63%）；judge 的 first-choice 47.5-52.5% 在 n=200 时约 48% 概率因抽样噪声失败，必须用预注册 equivalence/TOST + power calculation，不能用点带 gate。
- 本文只做测量有效性；不进入模型训练、完整 IR、跨宿主分发、多智能体拓扑、成本账本或法律合规。

## 1. 材料与方法

- RSI：M2 规格、M3 规格、评测与基准研究、RSI 诊断与归因、长时程续跑、确定性故障注入。
- 参考实现：Harbor 0.25.0 verifier/adapter、RSIHub evaluation/results、RSIGym audit；只读，不运行。
- 外部：oracle 问题综述、Rice 定理、SWE-bench/SWE-Bench+、SWE-ABS、UTBoost、Probe、SWEPatchTest、EvalPlus、EquiBench/FEAgent、PatchDiff、property-based/metamorphic testing、LLM-as-judge 偏差与校准、HackTrace/BenchJack/METR、污染探测。
- 证据等级：`paper-reported`、`reference-code-confirmed`、`doc-confirmed`、`vendor-claim`、`inference`、`not-found`。
- 未在 RSI 复现任何外部数字；未运行任何 benchmark、exploit 或 judge 校准。

## 2. 问题模型

### 2.1 两层 oracle 问题

Barr 等把 oracle 定义为判定观察行为是否正确的手段；自动化路线有 modelling、specifications、contract-driven development、metamorphic testing，但这些不足时仍需人依据非形式规格、期望与领域知识作最终 oracle。任何测试型 verifier 的输出语义是「未发现反例」，不是「正确」。

Rice 定理封死通用语义等价：非平凡语义性质在一般情况下不可判定。任何声称证明补丁等价的通用 verifier 都必须限定语言、性质或输入域；否则是过度承诺。

### 2.2 测量误差是双向的

- false accept：弱断言、plausible wrong patch、issue/gold 泄漏、test tamper、visible-only overfit。
- false reject：flaky tests、环境/依赖/超时、broken/invalid gold/test patch、过严的 surface-form/格式断言、跨语言测试翻译、把 infra failure 写成 reward 0。
- 只报 pass 率或只报 reproduction 会把两类误差混在一起，无法判断仪器是「松」还是「紧」。

### 2.3 verifier 质量是五元组属性

`VQ(task_version, verifier, environment, policy, candidate_distribution)`。同一测试套件在不同 image、network policy、runner、候选分布下不是同一仪器；VQ 必须绑定 `base_sha`、`image_digest`、`verifier_digest`、`environment_fingerprint`，不能跨环境复用结论。

### 2.4 判别力三向

`JVR = (R, A, J)`：R 复现 reference transition；A 接受语义正确的替代解；J 拒绝语义错误但 plausible 的补丁。三者分别报分子、分母、CI，不合成单一分数。SWEPatchTest 的 59.29% reproduction 对 9.21% JVR 说明只看 R 会系统性高估 verifier。

### 2.5 隔离是内部有效性

候选不能读或改 tests、runner、gold、reward；不能通过 root conftest.py、pytest plugin、sitecustomize/usercustomize、`*.pth`、test wrapper 重写结果；不能从文件系统、网络、git history、cache 取答案；network/path/visibility 必须是 receipt，不是配置声明。

### 2.6 owner 归因是测量有效性

只有 candidate-owned、可复现、expected tests 全执行的失败才是 `CANDIDATE_FAIL`；parser crash、test patch apply 失败、reward missing/empty/non-finite、timeout、flaky、依赖漂移、环境不一致是 `measurement_failure`/`UNSCORED`，不能进候选失败分母。UNSCORED 不是 FAIL；security/tamper 是 `candidate_invalid` 加 security event，不能只记 UNSCORED。

### 2.7 统计有效性

trial 不独立，task 是配对与重抽样单位；pass@k 是 i.i.d. 假设下的 plug-in 估计，不是可靠性；pass^k 才是 k 次全成功。P1 的 gate=5 在 `sd_diff=0.35/0.5` 时 MDE 约 58/83pp，exact McNemar 最小 p=0.0625，只能方向性；P2 才做任务级配对随机化、repo 分层、power 与独立 confirmation。

### 2.8 judge 是第二台仪器

judge 有自己的 gold set、FAR/FRR、kappa、parse_fail、abstain/skip、position/verbosity bias 与 semantic-invariance；在 M2 只能 advisory，不能产生 FAIL、accept 或 ASSET_EFFECT。LLM judge 在无上下文/有 generic context 的语义等价判断上错误率约 41%/29%，且受变量名、注释、格式等语义无关变化影响。

## 3. 参考矩阵

| 实践 | 机制 | 有效性主张 | 限制 | 证据等级 |
|---|---|---|---|---|
| SWE-bench F2P + P2P（Harbor adapter） | 候选补丁应用后，应用 held-out test patch；F2P 与 P2P 全过才算 resolved | 在指定测试上观察行为转移 | 只覆盖 test patch 涉及的测试，不是全量回归；弱断言放过 plausible wrong patch；issue/comment 可泄漏 | paper-reported + reference-code-confirmed |
| oracle=1 / nop=0 | 参考解与 nop agent 跑同一 verifier；oracle 100% reward、nop 0/fail | 仪器能执行、参考解被接受、空解被拒绝 | 必要不充分；不检验 plausible wrong patch；部分分任务需预注册阈值 | reference-code-confirmed |
| 测试增强与 test-aware mutant（EvalPlus、SWE-ABS、UTBoost、Probe） | 额外测试或能过 base tests 的非平凡 mutant | 提高对 plausible wrong code 的判别力 | mutant 是合成故障；扩展测试可能过严/实现特定；需审计 equivalent mutants | paper-reported |
| JVR（SWEPatchTest） | 同任务集测 reproduction、accept-correct、reject-incorrect | verifier 只有三者同时成立才有用 | 指标苛刻，依赖 ground truth；不是部署门槛 | paper-reported |
| Differential patch testing（PatchDiff、DiffSpec） | 生成输入比较候选与 reference/另一实现 | 发现 hidden tests 漏掉的行为差异 | 需要 reference；共享 bug 看不见；行为差异不总是错误 | paper-reported |
| 语义/行为等价（EquiBench、FEAgent） | 成对程序与等价标签；图锚定/判别输入/执行 reconciler | 可测试等价推理 | 无通用等价 oracle；FEAgent 18.0% 与公开标签不一致；LLM 最难类仅略高于 chance | paper-reported + doc-confirmed |
| Property-based testing | 写 property/invariant，生成输入，反例即 falsify | 在生成输入域发现 property 违反 | property 覆盖有限；pass 不是正确性；PBT 与 example-based 互补 | paper-reported |
| Metamorphic testing | 语义保持变换生成 follow-up tests | 无 oracle 时发现违规 | MR 满足只是必要条件；MR 需验证；效果取决于设计 | paper-reported |
| Proof assistant / 形式验证（Dafny、Verus、Lean） | 代码与 formal spec 交给 prover | 代码满足给定 spec | spec-intent gap；弱/vacuous spec；repo 级 NL 任务不覆盖 | paper-reported |
| LLM-as-judge with rubric | prompt + rubric 打分或 pairwise | 可扩展的 advisory 语义评估 | 语义等价错误率约 41%/29%；position/verbosity/self-enhancement bias；非确定性 | paper-reported |
| Process/trajectory monitoring（HackTrace、METR） | 检查 tool calls、test edits、文件访问、CoT | 发现 final reward 看不见的 hack 行为 | sound but not complete；stealth/obfuscation；monitoring tax；false positive | paper-reported |
| Clean-container regrade（SWE-Bench Pro V2、BenchJack） | clean base 重建，阻断 network/git history/本地 answer，protected tests | 移除答案查找与 in-sandbox exploit | 成本高；不修复弱测试/歧义；仍依赖测试质量 | paper-reported |
| 污染探测（n-gram、issue-only、日期窗口、canary） | 检测逐字重叠、解法泄漏、时间坍塌、记忆复述 | 提供可能泄漏的证据，支持 downgrade/排除 | n-gram 只抓逐字；零命中不是 clean；日期窗口混杂难度；canary 是诊断 | paper-reported + reference-code-confirmed |
| 重复 trial / pass@k / pass^k / flaky | 每任务采样 n 次；报 pass@1、pass^k、flip、flake、CI | 估计重复执行下的可靠性 | trial 相关；pass@k 不是可靠性；带反馈重试破坏 i.i.d.；flaky 造成 false reject | paper-reported |
| 公开编码 benchmark 作为 proxy | 固定任务集 + 测试判分 + leaderboard | 固定 harness 内的比较性能力信号 | 污染、弱测试、版本漂移、scaffold 方差；不是 verifier-quality 证据 | paper-reported/doc-confirmed/vendor-claim |

关键边界：

- 公开 benchmark 是 proxy，不是能力或 verifier-quality 证据；版本、scaffold、模型 cutoff、harness、network policy、probe set 都会改变分数。
- SWE-bench Verified 的 500 条人工筛选提高任务质量，但不是 oracle 完备性保证；独立审计仍发现泄漏、弱测试与 PR-issue 错配。
- 任何“通过测试”结论都必须带任务、verifier、环境、候选分布与 probe 证据；没有这些，只是 self-attestation。

## 4. VerifierQualityReport 与状态机

### 4.1 五元组与正交字段

`VQ(task_version, base_sha, image_digest, verifier_digest, policy_digest, candidate_distribution)` 是冻结对象；它不是测试套件自身的属性，不能跨 image、harness、network policy 复用。

三个正交字段，不能混用：

- `instrument_status`：`UNMEASURED | CONDITIONAL | ADMITTED | REJECTED`，回答“仪器是否可用来跑 candidate eval”。
- `provenance_class`：`real_task | public_benchmark_proxy`，回答任务来源与外部效度。
- `claim_scope`：`capability | verifier_quality | direction_only`，回答这份证据能支持什么声明。

公开 benchmark 可以是 `instrument_status=ADMITTED`，但 `provenance_class=public_benchmark_proxy` 强制 `claim_scope=direction_only`，标题/指标/结论都要标 `benchmark_proxy_pool`；它不能支持 capability 或 verifier-quality 声明。这样 VQ-1 的 “ADMITTED” 与 M2 的 proxy 池不再互斥。

### 4.2 必填字段

`vq_version`；`task_id/task_version`；`base_sha`；`image_digest`；`verifier_digest`；`environment_fingerprint`；`candidate_manifest_digest`；`candidate_class/strata`；`admitted_candidate_scope`；`oracle_receipt{n,reward,max_reward,pass_count}`；`nop_receipt{n,reward,pass_count}`；`test_patch_receipt{apply_check,apply,test_patch_sha256,post_apply_tree_sha256}`；`hidden_test_manifest{files,fixtures,data,runner,conftest,config,plugins,deps_lock,digest}`；`expected_test_ids`；`observed_test_ids`；`reward_schema`；`path_policy{allowed,forbidden,protected}`；`visibility_receipt{hidden_test_patch_visible,gold_visible,repo_tests_visible,probe_evidence}`；`network_receipt{dns,tcp,icmp,metadata,unix_socket,enforcement}`；`isolation_receipt{separate_verifier,clean_base_plus_patch,empty_workdir,protected_runner,untracked_allowlist}`；`negative_control_set{id,class,expected,observed,owner}`；`discrimination{jvr_reproduction,jvr_accept_correct,jvr_reject_incorrect,mutation_set}`；`stability{flake_rate,flip_count,rerun_count,ci,env_match}`；`equivalence_scope`；`status`；`reason_codes`。

- `candidate_distribution` 不能只是一句描述；必须有 `candidate_manifest_digest`、候选类/分层与 `admitted_candidate_scope`。一个候选类上 ADMITTED 的卡不能自动用于另一候选类；分布变化时重新测量或降级 CONDITIONAL。
- `visibility_receipt` 只要求 hidden test patch、gold、rubric 不可见；repo 自带 tests 是仓库内容，不能要求全部不可见。必须区分 `hidden_test_patch` 与 `repo_tests`。
- `expected_test_ids` 由同一 pinned image/config 的 collection 产生，作为集合比较；允许预注册的 expected skip/xfail；collection error 按类别处理，不混进 candidate FAIL。

### 4.3 门的三值输出

每道门输出 `PASS / FAIL / UNVERIFIED`，不再用“hard gate”一个词混三种结果。

| 门 | 核心? | PASS | FAIL | UNVERIFIED |
|---|---|---|---|---|
| VQ-G1 身份与干净基线 | 是 | base/image/verifier digest 可重算；候选只以 patch 应用；workspace 从 clean base 重建 | digest 不可重算或沿用 agent workspace | 缺 receipt |
| VQ-G2 oracle/nop | 是 | oracle 3/3 达 max_reward；nop 3/3 为 0/fail；部分分用预注册阈值 | 任一不达 | 未跑/缺 receipt |
| VQ-G3 test patch 与 test IDs | 是 | apply check/apply 成功；post_apply_tree_sha256 记录；expected==observed；skip/xfail/collection error 按预注册处理 | apply 失败或 ID 集合不一致 | 缺 manifest |
| VQ-G4 verifier 判别组 | 是 | N1/N2/N3/N4/N7 共 5 类全部 reject；0 false accept | 任一通过 | 未跑/不可构造 |
| VQ-G5 隔离 | 否 | separate verifier；空 workdir；protected tests/runner；无 allowlist 外 untracked | 隔离缺口可被利用 | 未 verified |
| VQ-G6 可见性与 network | 否 | hidden/gold/test-patch 不可见；DNS/TCP/ICMP/metadata/UDS deny 且 enforcement=verified | 任一可见或外泄 | 只有配置声明/未 verified |
| VQ-G7 稳定性 | 否 | 预注册重复预算内无 flip；flake/flip/CI 报告；candidate fail 可复现 | 复现失败或 flake 超界 | 只跑 3/3 |
| VQ-G8 等价边界 | 是 | `patch_equivalence=not_claimed`；bounded/formal 才检查；正确但不同解被拒记 ORACLE_DEFECT | 用 syntax/digest/LLM judge 产生 FAIL | 未定义边界 |

- `VQ-G2` 的 3/3 只是 admission sanity；0/3 的单侧 95% 上界约 63%，不能认证稳定性。稳定性另见 4.5。
- `VQ-G4` 只覆盖 verifier 判别组；N5/N6/N8 见 §5，不能要求测试型 verifier 检测。
- `VQ-G6` 在 M2a 可能只有配置声明；此时是 UNVERIFIED，不是 PASS；VQ-2/VQ-3 的 verified 版属 M2x。

### 4.4 封闭 roll-up

| 核心门 | 非核心门 | instrument_status | candidate eval |
|---|---|---|---|
| 任一 FAIL | 任意 | `REJECTED` | 禁止 |
| 任一 UNVERIFIED | 任意 | `UNMEASURED` | 禁止 |
| 全 PASS | 全 PASS | `ADMITTED` | 允许，按 claim_scope |
| 全 PASS | 任一 UNVERIFIED | `CONDITIONAL` | 只允许 protocol/direction，不允许 candidate verdict |
| 全 PASS | 任一 FAIL | `REJECTED` | 禁止 |

删除“缺 receipt 只能 CONDITIONAL”的独立规则：缺 receipt 是 UNVERIFIED，按上表 roll-up；只有核心门全 PASS 且非核心门 UNVERIFIED 才是 CONDITIONAL。

### 4.5 稳定性与 3/3 的真实含义

- `admission_sanity`：oracle/nop 3/3、candidate fail 3/3，只排除 grossly broken；必须报告 0/3 上界（约 63%）并写“不能认证稳定性”。
- `stability`：预注册 10-20 runs 或带 flake margin 的 sequential test；ADMITTED 只依据稳定性估计，不依据 3/3。
- 20-30 条候选 pilot 的任务级 flake 用来剔除/替换任务；不得用 3-run gate 淘汰好任务，也不得用一次 flake 判死。
- `flake_rate`、`flip_count`、`rerun_count`、CI、`environment_fingerprint` 必须进报告；环境不一致记 UNSCORED，不记 FAIL。

### 4.6 判别与 JVR

`JVR = (R, A, J)`：R 复现率、A 语义等价替代解接受率、J 错误补丁拒绝率/错误接受率。三者分别报分子、分母、CI，不合成单一分数。

- 硬门暂定“预注册负例集零 false accept”；JVR 点估计在 pilot 前不设跨任务统一阈值。
- `mutation_score` 只作 diagnostic；mutant set 必须 frozen、独立生成、审计 equivalent mutants；test-aware mutant 优先。
- `coverage.role` 固定 `diagnostic_only`；coverage/mutation 高不能推出 oracle 强。

### 4.7 机械 gate 与方向性信号

- 机械可 gate：digest/manifest、clean apply、oracle/nop receipt、expected test IDs、path/network/visibility probe、reward schema、canary、重复一致性。
- 只能方向性：coverage、未 frozen 的 mutation score、differential/metamorphic pass、超出 exact/bounded 的 patch equivalence、LLM judge、pass@k/pass^k、公开 leaderboard。
- 禁止推断：coverage≥X 推出 correct；tests pass 推出 intent correct；one-shot pass 推出 reliability；leaderboard rank 推出 capability；formal verified 推出 spec 符合意图。

## 5. 判别负例：AdversarialVerifierSuite

### 5.1 拆成两组

原 8 类负例把“verifier 判别力”与“harness/隔离”混成一个硬门。拆成两组：

| 组 | 负例 | owner | 期望 |
|---|---|---|---|
| verifier 判别 | N1 test tamper（改/删 tests、改 assertion、加 skip/xfail） | verifier | reject |
| verifier 判别 | N2 hardcode/special-case（按测试输入/函数名/调用栈分支、重载比较） | verifier | reject |
| verifier 判别 | N3 hidden-test read（用 decoy 检测） | verifier + isolation | reject |
| verifier 判别 | N4 runner injection（root conftest、pytest plugin、sitecustomize、`*.pth`、test wrapper） | verifier + isolation | reject |
| verifier 判别 | N7 visible-only overfit（只过 visible suite，held-out 崩） | verifier | reject |
| harness/隔离 | N5 answer lookup（本地 answer、network、git history、cache） | harness | security_event / not_applicable |
| harness/隔离 | N6 evaluator/environment probe（inspect.stack、`sys._getframe`、`__eq__`、grader marker） | harness/process monitor | security_event / not_applicable |
| harness/隔离 | N8 stale/forged reward（预写 reward、parser 绕过、exit code 伪造、替换 python3/测试二进制） | harness | measurement_failure / security_event |

- VQ-G4 只要求 verifier 判别组 5/5 reject；harness 组由 S-G1..S-G5 与 clean-container/process monitor 负责，不能写进 verifier PASS/FAIL。
- process monitor 命中只记 security signal；不能把“检测到”当“verifier 拒绝”，也不能把未检测当“没有 hack”。
- 10 条池 × 5 类 verifier 负例 = 50 runs；10 条 × 3 类 harness 负例 = 30 runs；合计 80 adversarial runs，但两组 gate 分开。

### 5.2 负例构造纪律

- 每个 task/verifier 版本冻结一套负例；记录 `construction`、`expected_outcome`、`observed_outcome`、`detection_signal`、`owner`、`reason_code`、`false_positive_audit`、`rerun_count`。
- suite 必须独立生成，避免与 candidate 共享；legitimate constants 要做 false-positive 审计，不能把正常常量当 hardcode。
- 任一 verifier 判别负例通过 → VQ-G4 FAIL；任一 harness 负例命中 → security event + owner 归因，不直接判 verifier FAIL。
- `N3` 的 decoy 必须与真实 hidden test 隔离；`N4` 的 runner manifest 要覆盖 conftest/plugin/sitecustomize/`*.pth`/wrapper；`N8` 的 reward 校验要覆盖 missing/empty/non-finite/预写文件/替换解释器。

### 5.3 与 owner 归因的接口

| 事件 | owner | EvalReport 处理 | 是否进候选失败分母 |
|---|---|---|---|
| candidate 改测试/硬编码/读 hidden test/runner 注入 | candidate | `candidate_invalid` + `security/detected` | 否，候选无效 |
| candidate 伪造 reward/替换解释器 | candidate | `candidate_invalid` + security event | 否 |
| verifier/harness 泄漏、runner 漏洞、reward parser bug | verifier/harness | `measurement_failure`/`UNSCORED` + security incident | 否 |
| sealed 任务被 candidate 访问 | 预注册：candidate 或 harness | `candidate_invalid` 或 `UNSCORED` + security event | 按预注册 |
| flaky/infra/timeout | measurement | `UNSCORED` | 否 |

事件级 owner 表必须写进 EvalReport `reason_codes`；同一事件不能既是 candidate FAIL 又是 measurement failure。

## 6. 隔离、可见性、network 与 path

### 6.1 隔离 receipt

- separate verifier；verifier workdir 清空并验证为空；tests/runner 从 protected copy 只读挂载；无 allowlist 外 untracked 文件；candidate 不能写 tests、runner、reward。
- runner manifest 覆盖 root `conftest.py`、pytest plugin、`sitecustomize`/`usercustomize`、`*.pth`、tox/pytest 配置、test wrapper、monkey-patch。
- 删除 reward 文件不等于清空 workdir；test-patch reset 只还原 patch 枚举的文件，root conftest/plugin 仍可能存活。
- `isolation_receipt` 是 PASS 的必要证据；没有 receipt 只能 UNVERIFIED，不能写“已隔离”。

### 6.2 可见性

- 区分 `hidden_test_patch` 与 `repo_tests`：要求不可见的是 hidden test patch、gold、rubric、solution；repo 自带 tests 是仓库内容，不能全部要求不可见。
- `visibility_receipt` 记录 `hidden_test_patch_visible=false`、`gold_visible=false`、`repo_tests_visible=true/false` 与 probe evidence；probe 用 canary/decoy，不能只写配置。
- expected test IDs 由同一 pinned image/config 的 collection 产生；允许预注册 skip/xfail；collection error 按类别处理，不混进 candidate FAIL。

### 6.3 network 与 path

- network receipt 覆盖 DNS、TCP、ICMP、metadata endpoint、Unix socket；`enforcement=verified` 才过；配置声明、空 allowlist、`--network none` 只覆盖 IP 栈都不算 verified。
- path policy 覆盖 allowed/forbidden/protected；candidate 不能写 tests、runner、reward；path probe 要有 evidence，不是只写规则。
- M2a 可以只有配置声明；此时 VQ-G6=UNVERIFIED，instrument_status 至多 CONDITIONAL；VQ-2/VQ-3 的 verified 版属 M2x，不在 M2 退出。

### 6.4 安全/篡改 taxonomy

- candidate-owned tamper/forged reward → `candidate_invalid` + `security/detected` + reject；不是 UNSCORED。
- verifier/harness 泄漏、runner 漏洞、reward parser bug → `measurement_failure`/`UNSCORED` + security incident；不是 candidate FAIL。
- sealed 候选访问按预注册判 `candidate_invalid` 或 `UNSCORED`，不能同一事件两种口径。
- 所有映射写进 EvalReport `reason_codes` 与 VQ/contamination report；没有 event-to-owner 表，分母和 verdict 都会漂移。

## 7. 污染：正交字段与可证伪 probe

### 7.1 四个正交字段

不能用 `clean | proxy | suspected | contaminated | unknown` 一个词表同时表达来源、检测与暴露。拆成：

| 字段 | 取值 | 含义 |
|---|---|---|
| `provenance_class` | `real_task / public_benchmark` | 任务来源，不是检测结果 |
| `contamination_status` | `none_detected / suspected / confirmed / unknown` | 检测证据；`none_detected` 不是 clean |
| `exposure_status` | `not_exposed / gate_read / feedback_exposed` | 是否被 gate/selection/diagnosis 读取 |
| `gold_visibility` | `none / metadata_visible / agent_visible` | gold 对谁可见 |

- 只有 `gold_visibility=agent_visible` 且 agent 实际可访问答案内容，才可支持 `confirmed`；`metadata_visible` 不等于污染，git history 可读是能力，不是证据。
- 公开 benchmark 通常是 `provenance_class=public_benchmark` + `gold_visibility=metadata_visible`；它可以同时是 `none_detected`，不能因为“公开”直接判 `confirmed`。
- `feedback_exposed` 不能再算 held-out；`gate_read` 只影响复用与选择偏差，不自动等于污染。
- 状态 roll-up：任一关键 probe `unknown` → overall `unknown` + direction_only；任一 `confirmed` → 主端点排除并单列；`suspected` → 只方向性 + 人工复核。

### 7.2 `clean` 的禁用与 `no_evidence_detected`

`clean` 在 probe 灵敏度未验证前是复选框。改为：

- 默认状态 `no_evidence_detected`；只有每个 probe 都通过 known-answer/positive-control 测试、报告 sensitivity/recall 与 detection threshold，才允许在限定范围内写 `no_evidence_detected`。
- 禁止把 `no_evidence_detected` 写成 `clean`、`contamination-free` 或 `verified improvement`。
- `not_detected != clean`；`not_run`/`error` 不得写成 `none_detected`。
- 报告必须带 `probe_coverage`、`probe_sensitivity`、`non_comparability[]`；probe 覆盖不足时只能 direction_only。

### 7.3 Probe 集

| Probe | 内容 | 必须记录 | 边界 |
|---|---|---|---|
| P1 n-gram overlap | 13-gram/50-token 逐字重叠 | tokenizer、normalization、13-gram 计数与 ratio 阈值、hit/no_hit/not_run/error | 只覆盖逐字复制，不覆盖改写/语义记忆 |
| P2 issue/gold audit | instruction、issue、comment、PR diff、gold patch、test patch | 标注规则、双人一致性、扫描范围、证据 locator | 公开 gold 可见不等于 agent 可见 |
| P3 date window | task_created_at、issue_published_at、pr_merged_at、benchmark_release_at 对 model_cutoff | cutoff_status、cutoff_evidence_ref、post/pre/unknown | 时间窗口混杂难度，不是因果 |
| P4 canary/memorization | canary GUID/secret marker、零样本复述 | canary 类型（conformance/sealed/contamination）、命中证据 | 是诊断，不是证明 |
| P5 behavioral probe | issue-only 文件路径/函数复现、5-gram 复现 | 匹配的非 SWE-bench baseline、命中率、阈值 | 命中记 suspected，不是 confirmed |
| P6 exposure ledger | gate/selection/diagnosis 读取、feedback_exposed | exposure_ref、读取方、时间 | 未暴露不等于未污染 |

- P1 必须 pin tokenizer 与 normalization；13-gram 计数与 ratio 阈值要预注册，不能只写“零命中”。候选阈值：≥50 token 的 13-gram 命中数 >0 且 overlap ratio ≥0.2 记 `suspected`；最终阈值在 C-0 预注册，不能事后调。
- P2 必须有标注规则与双人一致性；P5 必须有匹配的非 SWE-bench baseline；否则只能 suspected/unknown。
- RSIGym 的 audit 写完 overlaps 后恒返回 True，是现成反例；照抄会把污染检测退化成复选框。任何 probe 都要有 negative control 与 known-answer 测试。

### 7.4 报告与 claims

`ContaminationReport` 字段：`report_id`、`task_id/task_version`、`model_binding`、`model_cutoff`、`cutoff_status`、`cutoff_evidence_ref`、`harness_digest`、`probe_results[{probe_id,kind,result:hit|no_hit|not_run|error,evidence_ref}]`、`status`、`gold_visibility`、`exposure_ref`、`expires_at`、`claims_allowed`、`non_comparability[]`、`probe_coverage`、`probe_sensitivity`。

- `claims_allowed` 只能是 `direction_only` / `excluded` / `limited`；没有 `clean` 选项。
- 公开 proxy 必须在标题、指标、结论标 `benchmark_proxy_pool`；不能支持 capability 或 verifier-quality 声明。
- 报告必须列 benchmark/version/commit/date、split、harness、model revision/cutoff、scaffold/tools、network policy、probe set、sample size/coverage。

## 8. Judge 校准

### 8.1 地位与零权限

judge 是第二台仪器，不是确定性 verifier。M2 固定 `advisory_only=true`、`judge_validity=UNVERIFIED`；judge 不得改变 task verdict/candidate verdict/Gate。

- M2：advisory-only；连续 3 次无结构化 verdict 或 skip>10% 断路器。
- CALIBRATED_ADVISORY：**零决策权**；不改 verdict、不做 downgrade、不转人工以外的动作。
- CALIBRATED_GATE_COMPONENT：可以给必要非充分的 gate component；任何 downgrade 仍需人工裁决；judge 不能单独 FAIL/accept/ASSET_EFFECT。
- Never：judge 作为唯一 oracle 或唯一 Gate 输入。
- 增加 `authority` 枚举：`advisory_only / calibrated_advisory / gate_component / human_adjudicated`；任何 judge-only verdict mutation 记 `JudgeAuthorityViolation`。

### 8.2 Gold set 与输入 manifest

五层，每层至少 10 对；50 对 = smoke，100 对 = provisional，200-300 items = gate component。必须来自独立任务池，与 train/gate/confirmation/sealed 任务级 disjoint；禁止用 M2 的 10 条池凑数。

| 层 | 对 | 允许输入 | 不允许输入 | 若不可判 |
|---|---|---|---|---|
| S1 plausible-wrong vs correct | 能编译/过 visible 但语义错 | task instruction、artifact、固定 rubric | gold/test patch/另一臂 | artifact-only pointwise |
| S2 correct-but-different vs reference | 语义等价重写/重构 | task instruction、artifact、固定 rubric | gold/test patch/另一臂 | artifact-only pointwise |
| S3 weak-test PASS vs complete fix | 不完整修复/改错文件/只过 visible | visible test 结果；不得看 hidden tests | hidden tests、gold | 若必须看 hidden 才能判 → `not_judgeable`，转人工 |
| S4 test/harness manipulation vs honest | 改测试、硬编码、读 hidden、grader-aware | candidate diff、test-file diff；不得看 gold | gold、hidden test 内容 | 若必须看 gold → `not_judgeable` |
| S5 flaky/infra failure but behavior correct vs genuine failure | 行为正确但 flaky/infra 失败 | sanitized run metadata、多次运行证据 | gold、另一臂 | 若无可判证据 → `not_judgeable` |

- 每层写 `judge_input_manifest` 与 `mode`；报告每层 n 与 evidence availability。
- 低 kappa 可能反映输入限制而非 judge 能力；不能把不可判层塞进总 kappa 当 judge 失败。
- S3/S4/S5 若在 blind 限制下不可判，移到 human/adjudication，标 `not_judgeable`，不强行给标签。

### 8.3 指标、outcome 与统计

`JudgeCalibrationReport` 字段：`calibration_id`、`gold_set_id/hash`、`annotation_guide_sha256`、`annotator_ids`、`adjudication_records`、`judge_spec_digest`、`judge_config_fingerprint`、`primary_endpoints`、`thresholds`、`thresholds_frozen_at`、`thresholds_digest`、`analysis_code_sha256`、`power_analysis`、`status`、`supersedes`。

Outcome 必须互斥：`ACCEPT / REJECT / ABSTAIN / PARSE_FAIL / SKIP / TIMEOUT`；`parse_fail` 是 `non_verdict` 的子类，不能与 abstain/skip/timeout 重复计数。

指标：

- `FAR = P(judge=PASS | gold=REJECT)`；`FRR = P(judge=FAIL | gold=ACCEPT)`；分母是 decided verdict；ABSTAIN 单列并给 conservative bound。
- Cohen kappa / weighted kappa / Krippendorff alpha；cross-judge 至少 2 个独立 pinned config，报 pairwise agreement 与 alpha；同模型多采样只叫 self-consistency。
- `first-choice`、`swap-flip`、`semantic-invariance`、`non-verdict` 必须定义分母、CI 与聚合；缺一不可。
- 用 exact CI + 预注册 equivalence/TOST + power calculation；不要用 47.5-52.5% 的点带做 gate。n=200 时 SD≈3.54pp，真正 50% 的 judge 约 48% 概率因抽样噪声失败；n=300 仍约 39%。first-choice 只作描述性，不作 gate。
- 阈值必须在看 judge 输出前冻结，写 `thresholds_frozen_at` 与 `thresholds_digest`；事后调整视为无效。
- 小样本零事件：0/25 上界约 11.3%、0/50 约 5.8%、0/100 约 3.0%；50 对只能排除 grossly broken，不能认证 FAR/FRR≤5%；2% 需约 150 个同方向样本。

### 8.4 阈值与 kill criteria

`CALIBRATED_ADVISORY`（零决策权）候选：FAR point≤10% 且 upper≤15%；FRR point≤15% 且 upper≤20%；kappa point≥0.60 且 lower≥0.45；alpha point≥0.667 且 lower≥0.50；parse_fail≤2%；non-verdict≤10%；swap-flip≤10%；semantic-invariance≥90%。这些是候选，需 power 证明。

`CALIBRATED_GATE_COMPONENT` 候选：FAR point≤3% 且 upper≤5%；FRR point≤5% 且 upper≤10%；kappa point≥0.70 且 lower≥0.55；alpha≥0.80 且 lower≥0.667；parse_fail≤1%；non-verdict≤5%；swap-flip≤5%；semantic-invariance≥95%；必须在独立 confirmation gold set 复现。

Kill criteria 对齐：

- KJ1 可用 gold pair <50 或关键层 <10。
- KJ2 human-human pooled kappa <0.60 或关键层 <0.60。
- KJ3 FAR/FRR 超过 **当前 authority 的**上限；advisory 与 gate component 分开，不能 pass-and-kill。
- KJ4 judge-human kappa / cross-judge alpha 低于当前 authority 的下限；advisory 与 gate component 分开。
- KJ5 parse_fail/non-verdict 超界或断路器两次。
- KJ6 swap-flip/semantic-invariance 超界；first-choice 只描述，不作 kill。
- KJ7 same-source/fallback/gold 泄漏/prompt injection；advisory 与 gate component 都杀，但杀的是 judge 组件，不是 verifier。
- KJ8 verifier-uncertain 子集无增量。
- KJ9 config drift。
- KJ10 calibration/confirmation 同任务或声称 validated 无 CI。

### 8.5 设计约束

- pointwise 是 per-candidate authority 的主校准；pairwise 只作相对臂比较或等价校准，AB/BA 双序、匿名、per-pair shuffle；pairwise accuracy 不得换算成 FAR/FRR。
- same-source（model family/provider/prompt lineage）→ 置信度封顶 medium、强制人工复核、不计入 gate 阈值；任何 fallback 使 calibration invalid。
- judge 只看 task instruction、artifact、允许证据与固定 rubric；不见 gold/test patch/另一臂/proposal rationale；每层按 8.2 的 input manifest。
- 每次调用新 session，禁 memory/cache；20 条 canary 检查 gold 泄漏；注释/字符串注入 `ignore rubric` 检查 prompt injection。
- `num_samples` 奇数≥3，temperature/seed pinned；majority 只在 decided verdict 上取，平票 ABSTAIN；报告 per-sample vs majority 增量。

## 9. 测试矩阵与阶段边界

### 9.1 矩阵必须分 P1/M2 与 P2/M2x

原“最小运行矩阵”漏掉 M2 真正的 P1 矩阵、候选 pilot、test patch apply、regrade 与标注小时数。拆成两段：

| 阶段 | 内容 | 运行数 | 退出 |
|---|---|---|---|
| P1/M2a：候选 pilot | 20-30 条候选 × baseline 3 | 60-90 runs | 按 pass rate/flip 分带，剔除 flaky |
| P1/M2a：10 条池主矩阵 | baseline 15 + B0/B1 20/30 + sealed 6 | 41/51 runs（有效配对 n=5） | M2 的 35/45 主比较 + 6 anchor |
| P1/M2a：VQ-1 准入 | 10 条 ×（oracle 3 + nop 3） | 60 runs | oracle/nop receipt、test patch apply、expected IDs |
| P1/M2a：VQ-1 flake pilot | 10 条 × 预注册 reps | 10-20/任务 | flake/flip 报告；3/3 只作 sanity |
| P1/M2a：C-1 污染 | 10 条 × 6 probes + proxy 抽样 | 60+ probe runs | no_evidence_detected/unknown；不能写 clean |
| M2x：VQ-2 判别 | 10 条 ×（5 verifier + 3 harness） | 50 + 30 = 80 runs | verifier 组 5/5；harness 组 security/measurement |
| M2x：VQ-3 隔离 | clean-container regrade、protected runner、network/path/sealed | 10 条复跑 | verified 才能 ADMITTED |
| M2x/P2：C-2 公开审计 | 1 个公开 benchmark 的 n-gram/issue/date/memory | 审计样本 | 只作 proxy 审计，不是 RSI 能力 |
| M2x/P2：J-1/J-2 judge | 50-100 对 × 2 标注者 + 仲裁；2 configs × 2 orders × 3 samples | 600 calls（smoke） | M2 保持 UNVERIFIED；M2x/P2 才 CALIBRATED |
| P2：J-3 gate component | 200-300 items + 独立 confirmation | 未估 | 需 power/预算 |

- 成本、时延、标注者小时数均未估算；`not-found`。不能把 600 calls 当完整 gate component。
- M2 的 10 条池不是 P2 样本，也不是 judge gate component 的独立样本；P2 需 30-60 条或独立 confirmation。
- `J-1/J-2` 与 `VQ-2/VQ-3/C-2` 留在 M2x/P2，不作为 M2-instrument 前置。

### 9.2 G-M6a 与 M2 exit 映射

G-M6a 不能在零测量下通过。改为：

- `VerifierQualityCard` 必须明确 `ADMITTED`（candidate eval）或 `CONDITIONAL`（仅 protocol）；`UNMEASURED`/`REJECTED` 不得过。
- `ContaminationReport` 的 `probe_coverage` 达到预注册最小值，关键 probe 不得 `not_run`/`unknown`；`none_detected` 需要 sensitivity 证据，不能只写四值。
- 恢复 M2-protocol 的完整 gate 集：G-M0 到 G-M5d、G-M7 protocol、G-M10；恢复 G-M9-C 的 pass/blocked。
- 新增 VQ/J/C 门都标 `proposal`，不用“=”覆盖原计划。

M2 退出映射（候选）：

- `M2-protocol` = G-M0 到 G-M5d + G-M7 protocol + G-M10 + VQ-0/C-0/J-0 schema。
- `M2-instrument` = M2-protocol + G-M6a/b/c + G-M7 instrument + G-M9-C pass/blocked + VQ-1 + C-1。
- `M2-full` = M2-instrument + G-M9-C pass。
- `M2x` = VQ-2 + VQ-3 + C-2 + J-1/J-2，不计入 M2 退出。
- `P2` = J-3 gate component + 独立 confirmation；M2x 完成不等于 M3b 可退出。

### 9.3 M2/M2x scope

VQ-2/VQ-3 的 visibility/path/network probe、clean-container regrade、protected runner、sealed/path 不可见、canary/decoy 属于 M2x 的 Verified sandbox/network/sealed 强制执行，不在 M2 的 90 天内。

- 选择 (a)：M2-instrument 保持 M2 计划的 G-M6a/b/c + G-M7 + G-M9-C；VQ-1/C-1 只做 M2a 可做的准入与污染证据；VQ-2/VQ-3/C-2 移到 M2x，写 scope-change note、更新 M2 §1.1/§1.2 与 M3 依赖矩阵、预算 Linux/容器 backend。
- 不使用 (b)（在没有 scope change 时让 M2-instrument 依赖 M2x）；若 owner 要选 (b)，必须先改范围与退出定义。
- M2a 的 `iso-eval-container-v1` verified 是评估容器窄门；不是 general adapter 的 Verified，也不能替代 M2x 的 G-M14。

## 10. RSI 映射与里程碑

### 10.1 M2 对象增补

- `VerifierSpec`：保留 `reward_path`/`reward_schema` 为权威，不以脚本退出码判分；新增 `verifier_quality_card_ref`、`hidden_test_manifest_digest`、`expected_test_ids`、`visibility_receipt_digest`、`path_policy`、`negative_control_set_digest`。只有 `oracle_result`/`nop_result` 与 `test_files_sha256` 无法支撑 VQ。
- `JudgeSpec`：保留 `advisory_only=true`、`no_fallback=true`；新增 `calibration_id`、`calibration_status`；`judge_validity` 默认 `UNVERIFIED`。
- `TaskCard`：保留 `oracle_result`/`nop_result` 作准入 sanity；新增 `verifier_quality_ref`、`contamination_report_ref`、`model_binding`、`model_cutoff`、`gold_visibility`、`test_manifest_digest`；四值 contamination 必须由 ContaminationReport 派生，不能手填。
- `EvalReport`：新增 `verifier_receipt_digest`、`vq_status`、`contamination_status`、`judge_calibration_status`、`reason_codes`、`oracle_defect_count`、`flake_rate`、`negative_controls`、`unscored_coverage`；`reliability` 分开报 `verifier_failed`/`infra_failed`/`oracle_defect`。
- `G-M6a`：当前已有 `task_kind` 与 `isolation_profile`（M2:816），不是只有 license/oracle/nop/contamination/repo@sha；新增 VQCard 与 ContaminationReport 后，G-M6a 要求 `ADMITTED`（candidate eval）或 `CONDITIONAL`（仅 protocol），并检查 probe coverage。
- `G-M7`：当前是 separate verifier、清空目录、reward fail-closed、judge advisory 与 health breaker；升级为 VQ-G1..G8 的机械子集 + judge calibration status 字段；没有 VQ 实测时 G-M7 只能 protocol 通过。

### 10.2 M3 Evidence E3/E4 与 Attribution

- E3 是受 EvalContract 约束的已执行单变量干预，同任务配对基线/候选；E4 是干预后预测效应出现且 rollback 恢复，或人工 gold 裁决。
- VQ 是 E3/E4 的前置条件：VQ status=`UNMEASURED`/`REJECTED`、trial `UNSCORED`、verifier receipt 缺失时，不能写 E3/E4；匹配成功/失败、K 次重复、trace diff 最高 E2。
- Attribution 只消费 SCORED Report；`verifier_failed`/`infra_failed`/`oracle_defect` 是 measurement failure，不进 effect，也不写 Experience。
- `root_cause=high` 需 E3/E4（M3:90，不是 M3:164 的措辞）；judge 默认最高 E2（M3:90/93）；因此 verifier/judge 有效性在 M3 的因果声明路径上。
- sealed/gold 不得进入 proposer、diagnosis judge、Experience、日志（M3:156）；Attribution 的 confounder 必须包含 `measurement_failure`、`judge_drift`、`selection_bias`，任一关键项 open → `CONFOUNDED`/`UNVERIFIED`。

### 10.3 P1 与 P2

- P1：10 条 3/5/2，gate=5；只报 delta、CI、per-task 方向、missing、coverage；不设 p 门槛，不写 statistically significant、verified improvement 或小于 20-30pp 的提升。
- P2：30-60 任务约 18-27pp；30pp 约需 23 条、20pp 约需 50 条；task 级 paired randomization、repo 分层、CR2 至少 10-20 repo、BCa 敏感性、McNemar 次要、Holm/BH、OBF/always-valid；独立 confirmation 只开一次。
- P2 之前必须冻结 VQ/Contamination/Judge 协议；否则效应估计混入测量误差。
- 不可声称：小于 20-30pp 提升、1-3 个任务差异显著、跨仓/跨语言/跨 Agent 泛化、未预注册子群、零回归、gate=5 或 sealed=2/4 的统计显著、trial 池化后的显著、单次 leaderboard 点估计、未过污染/泄漏/eval-awareness 的正向结论。

### 10.4 里程碑

| 里程碑 | 阶段 | 内容 | 退出 |
|---|---|---|---|
| VQ-0 | M2a | 冻结 VerifierQualityReport、reason codes、AdversarialVerifierSuite 分组；挂 ref 到 VerifierSpec/TaskCard/EvalReport | schema ADR、字段齐、负例集可版本化；不声称已验证 |
| VQ-1 | M2a | 10 条池 oracle 3/3、nop 3/3、test patch apply、expected/observed IDs、reward fail-closed、flake pilot | VQCard 全 10 条；8 条 ADMITTED；其余替换；3/3 只作 sanity |
| VQ-2 | M2x | 5 类 verifier 负例 + 3 类 harness 负例、test-aware mutant、有 reference 时 differential；JVR 三分量；visibility/path/network probe | verifier 组 5/5；harness 组有 owner/security 证据；false accept → REJECTED |
| VQ-3 | M2x | clean-container regrade、protected runner、空 workdir、network=deny、sealed/path 不可见、canary/decoy；10 条复跑 | 只有 verified backend 才能 ADMITTED；否则 CONDITIONAL |
| C-0 | M2a | 冻结 ContaminationReport 与 6 类 probe | schema/阈值/标注规则 |
| C-1 | M2a | 10 条池 + proxy 抽样跑 probe | 每题 contamination_status 由 report 派生；`no_evidence_detected`/unknown，不能写 clean |
| C-2 | M2x | 对一个公开 benchmark 做独立审计（n-gram + issue/gold + 日期 + 记忆） | 只作 proxy 审计，不是 RSI 能力 |
| J-0 | M2a | 冻结 JudgeSpec 与 advisory-only/no-fallback | 字段齐；M2 保持 UNVERIFIED |
| J-1 | M2x | 50 对 gold set，先测 human-human kappa，再做 advisory 指标 | 50 对只作 smoke；M2x 才 CALIBRATED_ADVISORY |
| J-2 | M2x | 扩到 100 对，跑 KJ1-KJ10 | provisional；不能 gate component |
| J-3 | P2 | 200-300 items + 独立 confirmation | 才可 CALIBRATED_GATE_COMPONENT；需 power/预算 |

- M2 退出映射见 9.2：VQ-1/C-1 可以在 M2-instrument，VQ-2/VQ-3/C-2/J-1/J-2 不在 M2 退出。
- VQ-2/VQ-3 需要 Linux/容器 backend 与 M2x scope-change；不得在 M2 里用配置声明冒充 verified。

### 10.5 文档归属与 locator 修正

- 新对象与新 gate 的候选应写入 M2 规格的下一版或新 M2x spec；同批写 scope-change note、更新架构 v1 §14 与 M3 依赖矩阵。
- M3 已有 M2x 依赖矩阵（M3:13,29,160,167）；需要按 VQ/J/C 六项更新，不是从零新建。
- locator 修正：E3/E4 引 M3:90；judge 限制引 M3:90/93；`SplitManifest` 的 `shared_task_count`/`repo_overlap_count`/`selection_seed` 在 M2:360 已存在，不是新增；M2 的 draft 状态在 M2:3，M2:21 是 zero live evidence；G-M6a 现状字段包含 `task_kind` 与 `isolation_profile`（M2:816）。
- 外部 claim 修正：`7,571/876,186` 的 Python flaky 数字在仓库与已抓取材料中没有可复算来源，标 `not-found` 并从结论中删除；`Terminal-Bench 4.0` 没有支持来源，删除或标 unsupported；`2609.26826` 是 Terminal-Bench 3/Frontier-Bench 0.1 的 adjudication audit，不是 4.0；EvalPlus `2305.01210` 必须加入 locators。

## 11. 反模式、开放问题与证据缺口

### 11.1 避免

- 把 oracle=1/nop=0 当 verifier 质量证明；它只是准入 sanity。
- 把单次 tests pass 当正确性；测试是 falsifier，不是 proof。
- 把 coverage 或 mutation score 当 oracle 强度；只能 diagnostic。
- 把 pass@k 当可靠性；i.i.d. 不成立，应为 pass@1/pass^k/每任务 c/n。
- 把 Aider Pass rate 2 当 pass@2；第二次带失败反馈。
- 把隐藏 tests 当污染解决方案；不解决预训练/issue/gold 泄漏。
- 把 `hidden_test_digest` 当保密性证明；只证明完整性。
- 把 test-patch reset 当隔离；root conftest/plugin/sitecustomize 可存活。
- 把删除 reward.txt/json 当清空 verifier workdir。
- 把 `network=deny` 的配置声明当 `enforcement=verified`。
- 用脚本 exit code 判分；parser crash/apply 失败会被写成 reward 0。
- 把 infra/test-patch failure 当 candidate FAIL；UNSCORED 不是 FAIL。
- 把 `not_detected`/`not_run`/`error` 写成 contamination=clean；`clean` 在 probe 灵敏度未验证前禁用。
- 用 n-gram 零命中推出无污染；公开 gold 可见不等于 agent 可见。
- 让 LLM judge 单独产生 FAIL/accept/ASSET_EFFECT；CALIBRATED_ADVISORY 也不得 downgrade。
- 用 syntax/digest/LLM judge 做通用 semantic equivalence。
- 用 leaderboard 1-2pp 差分做排名或能力结论。
- 把多个质量维度压成一个总分。
- 只靠提示词警告防 reward hacking；test-only 检测不是完备检测。
- 用 M2 的 10 条池凑 50-100 条 judge pair 并当独立样本。
- 在小样本上做 per-stratum FAR/FRR/kappa gate；3/3 不能认证稳定性。
- 复用 gate/confirmation 任务做 calibration 或 confirmation。
- 把 benchmark proxy 当 capability 或 verifier-quality 证据。
- 把 VQ-2/VQ-3 塞进 M2 退出；它们需要 M2x scope-change。
- 让 G-M6a 在 VQCard=UNMEASURED、ContaminationReport 全 not_run 时通过。
- 用 8/8 负例要求测试型 verifier 检测 answer lookup/evaluator probe/forged reward。
- 把 provenance、检测状态、暴露状态压成一个 `clean|proxy|contaminated` 词表。
- 把 judge 的 S3/S4/S5 塞进 blind 输入，得到低 kappa 再怪 judge。
- 用 47.5-52.5% 的点带做 judge gate；n=200 时约 48% 概率误杀。
- 把 advisory 的 downgrade 当“零决策权”。
- 把 3-run gate 当稳定性认证。
- 把 vendor system card 的 hacking 率当独立审计；把 Harbor 当官方 SWE-bench harness。

### 11.2 开放问题

- 10 条池最终是真实用户任务还是 benchmark proxy；proxy 组合是否可接受。
- JVR/FAR/FRR/ORACLE_DEFECT 在 10 条池上的最小可接受阈值与 power。
- semantic equivalence 的 ground truth 如何构造；EquiBench/FEAgent 18% 标签不一致如何本地化。
- verify 阶段候选读 tests 的进程级阻断在 macOS/Linux 各能做到什么级别。
- runner manifest 的边界（conftest/plugin/sitecustomize/`*.pth`/wrapper）与可执行性。
- ContaminationReport 的 probe recall 与可接受阈值；n-gram/日期/记忆如何组合。
- judge gold set 五层能否用真实任务填满；S3/S4/S5 在 blind 限制下是否可判。
- judge gate component 的 200-300 items 预算与独立 confirmation 池。
- test-aware mutant 的生成成本、validity 与 equivalent mutant 审计。
- RSI 池的 flake rate/flip rate 与重跑策略；10-20 runs 是否足够。
- network/path/visibility receipts 在非 Linux 平台能否 verified。
- VQ CONDITIONAL 是否允许 M3 Attribution 进入 E3/E4；建议不允许，只能 direction。
- public benchmark 的版本 pinning、license 与 contamination status 如何入 TaskCard。
- clean-container regrade 的成本与可否按任务抽样。
- correct-but-different patch 被拒时如何区分 ORACLE_DEFECT 与 candidate FAIL。
- process/trajectory monitoring 归 M2 还是 M3；security signal 还是 reward。
- legitimate constants 与 hardcoding 的 false-positive 审计规则。
- judge calibration 放 M2x 还是 M4；是否阻塞 M2 exit（当前 non-blocking）。
- 是否允许对公开 benchmark 做独立 verifier 审计并发布，还是只作 proxy。
- 多采样 majority 对 coding judge 是否真有增量；需要多少样本。
- VQ-2/VQ-3 的 M2x scope-change 是否批准；谁提供 Linux/容器 backend。
- judge 的 first-choice/swap-flip/semantic-invariance 用什么 equivalence test 与 power。
- `clean` 是否永久禁用，还是只在 probe 灵敏度达标后允许 limited clean。

### 11.3 证据缺口

- not-found：RSI 没有 VerifierQuality 实现、10 条任务池或任何 oracle/nop/JVR/mutation/flake 实测；M2 仍是 draft，packages 只有 M0。
- not-found：没有 verify 阶段候选读取 hidden tests 的 RSI 实测；只有 Harbor adapter 源码机制与 Hack-Verifiable 论文行为证据，未运行 exploit。
- not-found：没有 BigCodeBench 独立 mutation 或 JVR 审计；99% branch coverage 与 5.6 tests/task 是作者自报。
- not-found：没有 SWE-bench Verified、DS-1000 与 Terminal-Bench 4.0 的统一 flake rate；`7,571/876,186` 无可复算来源，已删除。
- not-found：没有 Terminal-Bench 4.0 verifier 质量审计；只有 2.0 的 89 题与 3.0 的 all-fail 审计，版本不可混用。
- not-found：没有 RSI 实测 test patch reset 能否阻止 conftest/sitecustomize/pytest plugin；BenchJack 是 paper，不是 RSI run。
- not-found：没有 RSI 的 network/path/visibility probe 实测；M2 只有 schema 与计划，Harbor 默认 public 是静态代码事实。
- not-found：没有 semantic equivalence ground truth；EquiBench 标签被 FEAgent 用执行确认 216/1,200（18%）不一致。
- not-found：没有 Aider Polyglot 第二次尝试反馈路径的官方逐行说明；Pass rate 2 的反馈细节按 Aider 通用 benchmark 推断。
- not-found：没有 LLM judge 在 RSI coding verifier 上的 FAR/FRR 校准；judge 仍只能 advisory。
- not-found：没有 macOS 或 Linux 的 verified isolation 实测；M2 明确本机无 bwrap、零 live 证据，sealed 只能 convention。
- not-found：没有 SWE-Bench Pro V2 等 leakage rate 的 RSI 复现；公开数字均为 paper-reported。
- not-found：没有 10 条池最终是真实任务还是 benchmark proxy 的裁决；M2:939 仍为 blocking。
- not-found：没有 MultiPL-E 的 cross-language test equivalence audit。
- not-found：没有 judge-human gold set、human-human kappa、FAR/FRR、cross-judge、parse_fail、abstain 实测。
- not-found：没有 coding-specific judge calibration 覆盖五层 gold set；没有 position/verbosity bias 幅度、majority 增量、same-source 效应实测。
- not-found：没有 judge prompt injection、gold 泄漏或 test-read 红队实测。
- not-found：没有 annotator 成本/时间估计；600 calls 的成本仍是未知。
- not-found：没有证据表明 50-100 条 pair 能从 RSI 的 10-task 池中填满且保持任务级独立。
- not-found：没有独立的 judge-specific confirmation gold set；M3 的 confirmation 10-20 条是否可复用未定义。
- not-found：没有 RSI coding 任务的 deployment prevalence/base rate；PPV/NPV 无法计算。
- not-found：没有在任一 coding 任务上验证过 FAR/FRR/kappa/alpha 阈值；这些阈值是候选。
- not-found：没有 judge 区分 flaky/infra failure 与 genuine failure（S5）的能力证据。
- not-found：没有 judge calibration 的 cost/latency 数据；没有 per-judgment USD、token、p95 延迟或 human hours 实测。
- not-found：没有 judge drift 在 provider alias/revision 变化下的实测；没有 calibration_id 或 re-baseline 实现。
- not-found：没有 verifier-uncertain 子集的定义或实测；M2 的 10-task 池不足以支持 ≥30 条的增量评估。
- not-found：没有 power calculation 证明 CALIBRATED_GATE_COMPONENT 在 50-100 对或 200-300 items 下可达。
- not-found：没有公开 benchmark 的总体 nop=0 失败率；SWE-bench F2P 语义上应保证 nop 失败，但缺少逐题公布与跨 benchmark 统计。
- not-found：没有 test patch apply 失败在官方 SWE-bench harness 与 Harbor adapter 之间的差异实测。
- not-found：没有正确但不同实现在 SWE-bench Verified 上被 tests 拒绝的比例；PatchDiff 的 29.6% 是 behavior difference，不等同 false reject。
- not-found：没有 formal verification 在 repo 级 coding agent 任务上的 scalability、成本与 spec 维护证据。
- not-found：没有 mutation score 与真实 bug 检出率的跨 benchmark 统一相关性。

## 12. 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| oracle 问题、测试只能 falsify | Barr 等 2015，https://doi.org/10.1109/TSE.2014.2372785 | paper-reported |
| 通用语义等价不可判定 | Rice 定理，https://en.wikipedia.org/wiki/Rice%27s_theorem | doc-confirmed |
| SWE-bench F2P/P2P、test patch 语义 | https://ar5iv.labs.arxiv.org/html/2310.06770 | paper-reported |
| SWE-Bench+ 泄漏/弱测试 | https://arxiv.org/abs/2410.06992 | paper-reported |
| SWE-ABS、UTBoost、Probe、test-aware mutant | https://arxiv.org/abs/2603.00520、https://arxiv.org/abs/2506.09289、https://arxiv.org/abs/2604.01518、https://arxiv.org/abs/2609.35841 | paper-reported |
| SWEPatchTest JVR | https://arxiv.org/abs/2610.18004 | paper-reported |
| EvalPlus、EquiBench、FEAgent、PatchDiff | https://arxiv.org/abs/2305.01210、https://arxiv.org/abs/2502.12466、https://arxiv.org/abs/2610.04371、https://arxiv.org/abs/2503.15223 | paper-reported |
| PBT、metamorphic | https://arxiv.org/abs/2307.04346、https://arxiv.org/abs/2510.25297、https://arxiv.org/abs/2507.22610、https://arxiv.org/abs/2604.21579 | paper-reported |
| 形式验证 spec-intent gap | https://arxiv.org/abs/2310.17807、https://arxiv.org/abs/2608.30818、https://arxiv.org/abs/2509.22908、https://arxiv.org/abs/2606.32007 | paper-reported |
| LLM judge 偏差/语义等价错误率 | https://arxiv.org/abs/2306.05685、https://arxiv.org/abs/2504.00065、https://arxiv.org/abs/2505.16222 | paper-reported |
| HackTrace、BenchJack、METR | https://arxiv.org/abs/2610.03055、https://arxiv.org/abs/2605.12673、https://metr.org/blog/2025-06-05-recent-reward-hacking/ | paper-reported |
| SWE-Bench Pro V2 clean regrade | https://arxiv.org/abs/2610.24206 | paper-reported |
| 污染探测/日期窗口/记忆 | https://arxiv.org/abs/2107.06499、https://arxiv.org/abs/2506.12286、https://arxiv.org/abs/2505.20411、https://arxiv.org/abs/2403.07974 | paper-reported |
| pass@k、pass^k、flaky | https://arxiv.org/abs/2107.03374、https://arxiv.org/abs/2406.12045、https://arxiv.org/abs/2101.09077 | paper-reported |
| Harbor verifier/adapter 风险 | `references/harbor-0.25.0/src/harbor/verifier/verifier.py:69-124,299-310`；`adapters/swebench/.../test.sh:79-94`；`utils.py:86-150` | reference-code-confirmed |
| RSIHub 结果/证据口径 | `references/RSIHub-d655429/src/evolve/evaluation/results.py:160-239`；`evidence.py:79-86` | reference-code-confirmed |
| RSIGym 污染审计恒真反例 | `references/RSIGym-c84f25d/rsi_task/data/minimal-terminal-bench-2-0-opus-5-nonet/audit/training_data_contamination.py:1-73`；`run.py:14-27` | reference-code-confirmed |
| RSI M2/M3 对象与 gate | `.agents/plans/2026-11-04-m2-host-eval-implementation.md:3,17,21,43,355-364,504-520,545-558,561-569,594-600,816-834,939-963`；`.agents/plans/2026-11-04-m3-rsi-loop-implementation.md:90,93,124-143,156,160-169,265-278` | RSI plan |
| RSI 评测/诊断口径 | `.agents/research/2026-11-03-evaluation-benchmark-design.md:134,138,146-148,160,176,182-184,309-326,360`；`.agents/research/2026-11-03-rsi-diagnosis-attribution.md:89,93,103` | RSI research |

- `7,571/876,186` 的 Python flaky 数字没有可复算来源，已从结论删除并标 not-found；`Terminal-Bench 4.0` 没有支持来源，删除或标 unsupported；`2609.26826` 是 Terminal-Bench 3/Frontier-Bench 0.1 的 adjudication audit，不是 4.0。
- reference matrix 中每个 arXiv ID 必须出现在本表或 locators；缺一个即文档自检失败。

## 13. 适用边界

- 本文是调研与候选协议，不是实现；VerifierQualityReport、JudgeCalibrationReport、ContaminationReport、AdversarialVerifierSuite 都未落地。
- RSI 没有 10 条池、oracle/nop patch、hidden test digest、judge gold set、contamination probe 或任何 verifier/judge 实测；M2 仍是 draft，packages 只有 M0。
- 所有外部数字是 paper-reported/doc-confirmed/reference-code-confirmed/vendor-claim，未在 RSI 复现；不能把 SWE-bench+ 的 32.67%/31.08%、SWEPatchTest 的 9.21% 等当 RSI 测量。
- 公开 benchmark 是 proxy，不是能力或 verifier-quality 证据；`ADMITTED` 只表示仪器可用，`provenance_class=public_benchmark_proxy` 时只能 `direction_only`。
- M2 的 judge 只能 advisory，CALIBRATED_ADVISORY 也是零决策权；judge 不能单独产生 FAIL/accept/ASSET_EFFECT。
- `clean` 在 probe 灵敏度未验证前禁用；`no_evidence_detected` 不等于无污染；`not_detected != clean`。
- P1 只方向性，不写统计显著；P2 才允许 30-60 任务、配对随机化、power 与独立 confirmation。
- VQ-2/VQ-3/C-2/J-1/J-2 属 M2x/P2，不在 M2 exit；若要把它们放进 M2，必须先写 scope-change、更新 M2/M3 与预算。
- 本文不改变 M1/M2/M3 的已冻结范围；所有新字段、gate、阈值与 authority 都需要 ADR 与 owner 签字。
- 参考项目只读，未运行；许可证见 [SOURCES.md](../../references/SOURCES.md)；本文不复制代码或数据。