# Agent Note: 升级到 Curia 2.4

Status: implemented — 已按上游 curia-md 2.4.0 合并规范、检查器与模板载荷

## Problem

本仓原先采用 Curia 2.3.2。上游 [curia-md](https://github.com/miuiadmin/curia-md) 已发布 Curia 2.4.0（annotated tag `curia-v2.4.0`，tag 对象 `de1d5cf`，指向 commit `f614d55`），新增第 10 类文档 `standard`：`docs/` 的现行设计标准、API/数据契约、编码与写作约定可以带 `Type: standard`、`Status:`、`Version:`，进入取代链；`docs/` 自由知识保持无头块。检查器同时新增 docs-only 模式。停留在 2.3 会让这类标准只能写成无版本的 `docs/` 说明，或者被塞进 `.agents/plans/`，与「跨模块、对外、需要现行第几版」的定位不符。

## Decision

- 用上游 2.4.0 的 `template` 替换 8 件纯模板载荷：`.agents/README.md`、`.agents/tools/check-docs.mjs`、`docs/README.md`、`.agents/archive/README.md`、`.agents/plans/README.md`、`.agents/skills/README.md`、`.agents/skills/prose-standard/SKILL.md`、`.agents/skills/write-doc/SKILL.md`。
- 合并根 `AGENTS.md`：版本改为 2.4 并记录 `create-curia 2.4.0`；规则 2 增加「现行标准进 `docs/`（`Type: standard`，带 `Version:` 与 `Status:`）」；规则 9 改为先看 `Type:`，再区分 `docs/` 标准与自由知识；结构速览同步为「过程与过程产物」和「外部事实、现行标准与知识」。保留 ORSI 项目特有约束、桥与结构行。
- 合并 `.agents/GLOSSARY.md`：采纳 2.4 的「10 类文档」「standard」「docs 自由知识」「契约版本」定义，更新两根、家、类型化文档、头块、取代链与现行态；保留 ORSI 项目术语与 2.3 的取代链、模块设计文档条目。
- 根 `README.md` 的 Curia 版本改为 2.4，`docs/` 描述与四句口诀补上现行标准；`THIRD_PARTY_NOTICES.md` 的 Curia 版本改为 2.4。
- 不跑 `init` 直接覆盖工作区。先用 `node bin/init.mjs --diff --dir .` 做只读比对：24 件载荷中 14 件已一致、10 件上游已变、0 件未安装；8 件纯模板直接采纳，`AGENTS.md` 与 `GLOSSARY.md` 因含项目内容手工合并。
- 不批量转换现有 `docs/` 文档；当前 `rg -l '^Type: standard$' docs/` 为 0，规则不回溯，下次实质修改时再按需补头块。
- 不新建 `docs/standards/` 目录、不建 `INDEX.md`；标准直接住 `docs/<主题>.md`，目录即索引。

## Alternatives considered

- 停在 2.3.2：否决。2.4 的 `standard` 类型与 docs-only 检查模式是机械可判的；不升级会让「现行标准」没有合法落点，后续再迁移要改更多引用。
- 整份替换 `.agents/GLOSSARY.md`：否决。上游提供的是种子表，会丢掉 ORSI、RSI、Harness、Adapter 等项目术语；只采纳 2.4 新增与变化的制度条目。
- 直接跑 `init`：否决。`init` 对已存在且内容不同的文件一律保留并列出，直接跑不会完成升级，只会留下 2.3/2.4 混合状态；`--diff` 加逐件合并才是确定路径。
- 把现有 `docs/` 说明批量改成 `standard`：否决。当前 `docs/` 只有目录说明，不是需要版本的契约；批量转换会制造没有消费者的版本号。

## Consequences

- 全仓 `node .agents/tools/check-docs.mjs --strict` 通过：68 篇 / 0 告警；2.4 检查器对现有 2.3 树零回溯报错。
- 新文档从现在起受 2.4 约束：`docs/` 标准必须 `Type: standard` 加 `Status:` 加 `Version:`；`docs/` 自由知识仍无头块；`docs/` 出现其他 `Type:` 会按家归属报错。
- 现有 `.agents/` 文档与 `docs/README.md` 不需要改类型；`standard` 只在真正需要「现行第几版」时启用。
- 2.4 的 `docs/archive/` 是可选归档区；没有标准时不必创建。
- 上游 2.4.0 检查器的 `CURRENT.proposal` 只含 `active`，与规范「`proposal`/`plan` 的 `draft`/`active`」不一致；本仓当前没有 draft proposal 的取代链，未改脚本，记为上游待修，若后续出现此类链再决定是否本地补丁。（上游 2.4.1 已修复；见 [升级到 Curia 2.4.1](../../archived/2026-11-08-upgrade-curia-2.4.1.md)。）
- 旧笔记 [升级到 Curia 2.3](2026-11-06-upgrade-curia-2.3.md) 保留原样，作为历史决策；本次升级与它互链。

## Related

- [Curia 2.4 规范](../../../README.md)
- [升级到 Curia 2.4.1](../../archived/2026-11-08-upgrade-curia-2.4.1.md)
- [升级到 Curia 2.3](2026-11-06-upgrade-curia-2.3.md)
- [上游 curia-md](https://github.com/miuiadmin/curia-md)
