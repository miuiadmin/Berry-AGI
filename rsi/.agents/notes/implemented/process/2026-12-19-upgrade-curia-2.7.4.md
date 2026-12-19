# Agent Note: 升级到 Curia 2.7.4

Status: implemented — 载荷按上游 2.7.4 采纳（唯一变化是总规格补回「子目录 AGENTS.md 只能追加约束」），检查器与其余载荷不变，版本引用三处同步

## Problem

本仓 Curia 基线停在 `create-curia 2.7.1`（tag `curia-v2.7.1`，commit `0f026c5`）。上游随后发布 2.7.2/2.7.3/2.7.4：2.7.2 与 2.7.3 只对齐上游仓自己的中英文 README、验收断言与载荷计数，2.7.4 在总规格补回「子目录如需更细规则，放该目录的 `AGENTS.md`（只能追加约束，不得放宽根文件）」并给上游检查器测试加回归。本仓受管面含 `.agents/notes/AGENTS.md` 这类子目录规则件，该条款直接管辖它，不采纳会让规范与实践脱节。

## Decision

- 版本标识：上游 2.7.4 是 annotated tag `curia-v2.7.4`，指向 commit `1829fe570b21bfde3406ceeee1319de161febb58`；`package.json` 包名 `create-curia` 2.7.4。本机克隆 `~/Documents/code/curia` 已 fetch 到该 tag，无更新版本。
- 载荷差异核对：`git diff curia-v2.7.1..curia-v2.7.4 -- template/` 只有 `.agents/README.md` +2 行（子目录 AGENTS.md 条款）；检查器、技能、各 README 与 `template/AGENTS.md` 引入块模板均无变化。采纳前先验证本仓 `.agents/README.md` 与 2.7.1 模板逐字节一致（无本地补丁），再整份拷入 2.7.4 原文，保持 1:1 跟随。
- 检查器不变：sha256 前 8 位 `ff16df94`、878 行，与 2.7.1 参考值一致，无本地补丁需撤除。
- 版本引用三处同步：根 `AGENTS.md` 的 Curia 基线行（2.7.1→2.7.4，检查器哈希不变）、根 `README.md` 文档入口句（create-curia 2.7.4）、`THIRD_PARTY_NOTICES.md` 的 tag 与 commit（`curia-v2.7.4`/`1829fe5`）。
- 根 `AGENTS.md` 保持 2.7.1 起的项目自管形态：3 行引入块与 `--print-merge` 输出一致、未动，项目入口节只改版本号；不整份覆盖。

## Alternatives considered

- 停留在 2.7.1（ADOPTION 允许低频仓不升）：本次增量极小且补回的条款直接管辖本仓已有的子目录规则件，采纳成本一行拷贝加三处引用。否决停留。
- 手工并入两行而不是整份拷贝：文件已验证无本地补丁，整份拷贝保证与上游逐字节一致；手工并入引入漂移风险且无收益。否决。

## Consequences

- `init --diff`（2.7.4 生成器对本仓）：载荷 22 件，未安装 0、已一致 21、上游规范件已变 0、项目自管件有变 1（根 `AGENTS.md`，预期差异）；本地独有 113 件项目文档未触碰。
- `node .agents/tools/check-docs.mjs --strict` 124 篇/0 告警（含本篇）；`--health` 报规范 Curia 2.7、检查器 `ff16df94`（878 行）、上游载荷 10/10、三条桥 symlink-ok、根 `AGENTS.md` linked。
- `--health` 同时列出既有建议项（两篇 draft plan 首段自述已被取代、根 README 巨行提醒），均为升级前已存在的观测，不在本批处理。
- 下次升级路径不变：先 `init --diff`，预期唯一差异仍是项目自管的根 `AGENTS.md`。

## Related

- [升级到 Curia 2.5.0](2026-11-12-upgrade-curia-2.5.md)
- [1:1 采用上游 Curia 载荷](2026-11-12-upstream-verbatim-adoption.md)
- [Curia 规范](../../../README.md)
- [上游 curia-md](https://github.com/miuiadmin/curia-md)
- [THIRD_PARTY_NOTICES](../../../../THIRD_PARTY_NOTICES.md)