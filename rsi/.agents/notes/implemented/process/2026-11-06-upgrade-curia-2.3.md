# Agent Note: 升级到 Curia 2.3

Status: implemented — 已按上游 curia-md 2.3.2 替换规范/检查器并合并工作区规则

## Problem

本仓原先采用 Curia 2.2。上游 [curia-md](https://github.com/miuiadmin/curia-md) 已发布 Curia 2.3（`curia-v2.3.2`，commit `e6d2472`），新增三类机械约束：`Superseded-by:` 取代链必须终结在现行态类型化文档；模块总体设计固定为 `plans/<模块>/design.md`（`Type: spec` 加 `Version:`）；目录名允许纯中文名，但禁止中英混写。2.2 的检查器不校验这些，继续留在 2.2 会让新规则只停留在口头上。

## Decision

- 用上游 2.3.2 的 `template` 替换三份通用载荷：`.agents/README.md`、`.agents/tools/check-docs.mjs`、`docs/README.md`。
- 合并根 `AGENTS.md` 的通用规则：规则 2 增加模块设计文档，规则 4 增加取代链义务，新增规则 9「用前先解析状态」；保留 ORSI 的项目特有约束、结构速览与桥说明。
- 根 `README.md` 的 Curia 版本改为 2.3。
- 保留上游 MIT 许可通知于根 `THIRD_PARTY_NOTICES.md`；本仓自身代码的许可证仍以各包声明为准，不因引入 Curia 改变。
- 不跑 `init` 直接覆盖工作区；`init` 不覆盖已有不同内容，直接跑会留下半套规则。采用「生成干净 scaffold → diff → 选择性替换/合并」的方式。
- `.agents/skills/` 三份技能与上游 2.3 字节一致，未改；`.agents/GLOSSARY.md` 是 ORSI 项目术语，未改用上游通用占位。

## Alternatives considered

- 直接 `node bin/init.mjs --dir .`：否决。已有 `AGENTS.md`、`.agents/README.md` 与桥会被保留或报冲突，退出码 0 也不代表规则全装上；会留下 2.2/2.3 混合状态。
- 只换 `check-docs.mjs`，不换规范：否决。检查器会按 2.3 判取代链与模块设计，但 `.agents/README.md` 仍是 2.2，规则与判据不一致。
- 停在 2.2：否决。2.3 的取代链终点与模块设计路径是机械可判的，晚升级会让存量 superseded 文档继续积累不可解析的链。

## Consequences

- 全仓 `node .agents/tools/check-docs.mjs --strict` 通过：63 篇 / 0 告警；存量文档没有 `Superseded-by:` 链，因此升级无回溯修复。
- 新文档从现在起受 2.3 约束：模块设计用 `plans/<模块>/design.md` 与 `Version:`；翻 `superseded` 必须同批补链并改引用；检索命中先读头块状态。
- 升级当批没有为现有模块补 `design.md`；2.3 不要求回溯建模块设计，检查器只校验「出现了就必须合规」。后续已按新路径为 `orsi-core`、`orsi-cli`、`orsi-adapter-fixture` 补总体设计（2026-11-06），三份均为 `Type: spec`、`Version: 0.1.0`，只描述已落地模块，不预写 M1/M2 目标态。
- 旧笔记 [采用 Curia 2.2](2026-10-31-adopt-curia.md) 保留原样，作为历史决策；本次升级与它互链。

## Related

- [Curia 2.3 规范](../../../README.md)
- [采用 Curia 2.2](2026-10-31-adopt-curia.md)
- [升级到 Curia 2.4](2026-11-08-upgrade-curia-2.4.md)
- [上游 curia-md](https://github.com/miuiadmin/curia-md)