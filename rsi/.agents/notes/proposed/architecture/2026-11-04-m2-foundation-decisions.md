# Agent Note: M2 基础裁决：schema v3 归属与 ORSI-CANON-1

Status: proposed — 等待 M2.0 的 ADR-M2-1 签署与实现验证

## Problem

M2 需要新增评测、审批、策略、密钥、隔离、安装与 capability 投影表，但仓库里的 [M3 规格](../../../plans/2026-11-04-m3-rsi-loop-implementation.md) 原先已把 `db_schema v3`、`projection v3`、`state_digest_v3` 预留给 FailureCase 等 RSI 表。若两边都叫 v3，v2 到 v3 的迁移、fresh 与 upgraded fingerprint、`SchemaTooNew` 与重放等价性会冲突，G-M0 无法通过。

同时，[评测研究](../../../research/2026-11-03-evaluation-benchmark-design.md) 原先把规范化写成 RFC 8785 JCS 加 UTF-8 NFC 与自定义浮点十进制。RFC 8785 明确要求字符串不做 Unicode 归一化，数字按 ECMAScript 序列化；M0 的 `canonical_json` 又只接受整数并拒绝浮点。三者不一致会让 `contract_id`、`report_id`、`report_sha256`、`action_digest` 与 Grant 绑定在 Rust 与 TS 两侧分叉，独立重算失效。

## Proposal

- M2 占 `db_schema v3`、`projection v3`、`state_digest v3`；M3 同批改为 `v4`，只做 v3 到 v4。M1 的 v1 与 v2 哈希域不变。ADR-M2-1 为 blocking，裁决人为项目 Owner（黄麟富），裁决日期 2026-11-04，M2.0 正式签署。
- 规范化统一为 `ORSI-CANON-1`：UTF-8 不做 Unicode 归一化，对象键按 Unicode 码点排序，只接受安全整数，指标与概率写成十进制字符串，域分隔为 `orsi.<type>.<version>\n`。M0 的 `canonical_json` 是种子，事件链继续用 `orsi.event.v1`，不回改旧哈希。
- 同批更新 M3 规格的 schema、projection 与 `state_digest` 版本，更新评测研究的 JCS 表述，并在 M1 的 artifact manifest 表述中改用 ORSI-CANON-1。
- 交付 Rust 与 TS 两套至少 12 条向量，覆盖键序、Unicode 无归一化、控制字符转义、负数、零、安全整数边界、非整数拒绝、指标字符串、空对象、空数组、嵌套对象与域分隔。

## Alternatives considered

- M2 只在 v2 上做 additive 表，把 v3 留给 M3：否决。M2 新增三十类对象与二十多张投影表，DB 版本不升会让迁移、fingerprint 与重放语义无法描述实际结构。
- M2 用 v4，M3 用 v3：否决。M2 在 M3 之前，schema 版本必须随里程碑单调递增。
- 真 RFC 8785 JCS：否决。RFC 8785 禁止 Unicode 归一化，数字用 ECMAScript 序列化，与 M0 的整数限制和现有 `canonical_json` 不兼容；跨语言实现成本高，且没法复用 M0 的哈希域。
- 继续叫 JCS 但写自定义规则：否决。名称会暗示标准一致性，替代实现会按标准行为分叉，审计无法接受。

## Consequences

- M2.0 必须包含 fresh v3、v2 到 v3、fresh 与 upgraded fingerprint 相等三组测试；任一失败即停止 M2。
- M3.0 的迁移改为 v3 到 v4；M3 规格中的 schema、projection、`state_digest` 与迁移描述同步修改。
- 评测研究的 `report_id` 与 TaskCard digest 表述改为 ORSI-CANON-1；M1 的 `manifest_digest` 同步改用同一规范化。
- 跨语言向量成为 G-M5 的硬门；Rust 与 TS 任一侧不一致，报告与 Grant 不得封存。
- 签名仍只能 `self_attested`；canonicalization 只保证 byte integrity，不提供 key custody 或第三方可验证。

## Related

- [M2 外部宿主与评测实施规格](../../../plans/2026-11-04-m2-host-eval-implementation.md)
- [M3 本地 RSI 闭环实施规格](../../../plans/2026-11-04-m3-rsi-loop-implementation.md)
- [编码 Agent 评测与基准设计](../../../research/2026-11-03-evaluation-benchmark-design.md)
- [M0 内核实现决策](../../implemented/architecture/2026-11-02-m0-kernel-implementation.md)