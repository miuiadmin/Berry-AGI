# Agent Note: 升级到 Curia 2.4.1

Status: implemented — 已采纳上游 2.4.1 的检查器判据修复
Archived: 2026-11-12 — 已由 Curia 2.5.0 取代

## Problem

[升级到 Curia 2.4](../implemented/process/2026-11-08-upgrade-curia-2.4.md) 采纳的 2.4.0 检查器有两处判据不一致：`CURRENT.proposal` 只含 `active`，与规范「`proposal`/`plan` 的 `draft`/`active`」不符；组 3 的「现行版本是 X」把任何非 `superseded` 终点都当作现行，包括 `done` 与 `historical`。前者会让 draft proposal 作为取代链终点时被误报，后者会把已退役状态叫成现行版本。

上游随后发布 Curia 2.4.1（annotated tag `curia-v2.4.1`，tag 对象 `b875f66`，指向 commit `0bd7605`），提交说明为「fix: CURRENT.proposal 纳入 draft，修正取代链提示」，只改检查器，无迁移、无载荷新增。

## Decision

- 用上游 2.4.1 的 `template/.agents/tools/check-docs.mjs` 替换本仓检查器；其余 23 件载荷与 2.4.0 一致，不动。
- 根 `AGENTS.md` 的采用版本从 `create-curia 2.4.0` 改为 `create-curia 2.4.1`。
- 保留 [升级到 Curia 2.4](../implemented/process/2026-11-08-upgrade-curia-2.4.md) 原样，作为 2.4.0 时点的记录；本篇记录同日补丁，并在两篇之间互链。
- 不本地补丁 2.4.0：上游已给出同一修复，本地改脚本会让后续 `--diff` 多出一件「本地定制」，失去与上游的可比性。

## Alternatives considered

- 保留 2.4.0 并等下一次大版本：否决。两处判据直接影响取代链告警的正确性；当前虽无 draft proposal 链，但规则与机器不一致会留下隐性错误。
- 在 2.4.0 上手工改 `CURRENT.proposal` 与 `resolveChainTerminal`：否决。上游 2.4.1 已包含同样修复，重复定制没有收益。
- 新建 2.4.1 笔记并改写 2.4.0 笔记：否决。2.4.0 笔记是当时决策的因果记录，应保留原样；补丁另开一篇互链。

## Consequences

- 全仓 `node .agents/tools/check-docs.mjs --strict` 通过：69 篇 / 0 告警。
- 官方 `init --diff` 复核：24 件载荷中 21 件已一致、3 件上游已变；其中检查器是本次采纳，`AGENTS.md` 与 `.agents/GLOSSARY.md` 是保留的 ORSI 定制。
- 取代链判据恢复一致：`proposal` 的 `draft` 可作为终点；`done` proposal 作为终点会报「不是现行态」。已用临时命题链验证：draft 终点退出 0，done 终点退出 1 并给出正确告警。
- 2.4.0 笔记中「`CURRENT.proposal` 只含 active」的上游待修记录仍是历史事实；2.4.1 已修复，后续以本篇与检查器为准。

## Related

- [升级到 Curia 2.4](../implemented/process/2026-11-08-upgrade-curia-2.4.md)
- [升级到 Curia 2.3](../implemented/process/2026-11-06-upgrade-curia-2.3.md)
- [Curia 2.5 规范](../../README.md)
- [上游 curia-md](https://github.com/miuiadmin/curia-md)