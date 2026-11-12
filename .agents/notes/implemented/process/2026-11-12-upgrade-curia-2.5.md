# Agent Note: 升级到 Curia 2.5.0 并按 1:1 跟随上游

Status: implemented — 载荷整体换成上游 2.5.0 原文，项目自定义内容全部迁出上游管辖载体

## Problem

本仓停在 Curia 2.4.1 时，`.agents/` 里的 `AGENTS.md` 与 `GLOSSARY.md` 是含项目内容的合并件，每次上游升级都要逐件手工合并、判断每条定制项的去留。2.4.1 时官方 `init --diff` 的 24 件载荷里有 3 件「上游已变」，其中 `AGENTS.md` 与 `.agents/GLOSSARY.md` 就是保留的 ORSI 定制，合并件数量只增不减；为什么改为完全跟随见 [1:1 采用上游载荷](2026-11-12-upstream-verbatim-adoption.md)。

## Decision

- 版本标识：上游 2.5.0 是 annotated tag `curia-v2.5.0`，tag 对象 `0cf41ea7ce3a271fbbd74ed45fc914efc92d87af`，指向 commit `0958ae1d658c2aa3182b061bd759e619ef987d56`；`package.json` 的包名是 `create-curia` 2.5.0。
- 上游 2.5.0 只动检查器与措辞：新增 `--health` 与 `--suggest-standards` 两项只读诊断，报告模式在告警大于 0 时附组 0 至组 3 计数；规范、`AGENTS.md` 规则 8、`GLOSSARY.md`、`plans/README.md`、`write-doc` 技能与 `docs/README.md` 同步 2.5 口径。无新增、删除或改名载荷，也没有迁移工具。
- 本次做完全 1:1 跟随：`.agents/` 与 `docs/` 清空重装后 20 件载荷与上游逐字节一致，项目自定义内容不再留在任何上游管辖载体里；产品层级、17 条术语与 `packages/`、`参考项目/` 两条目录契约落在 [charter 设计文档](../../../plans/orsi-rsi-layer-charter/design.md)，charter 对受管面、桥与写作规则只链接不复述。
- 装完用上游 `init --diff` 实测：24 件载荷「未安装 0、已一致 23、上游已变 1」；唯一上游已变件是根 `AGENTS.md`，差异只有第 1 行标题与第 33 行结构速览的 `<你的项目>/` 两处。
- 根 `AGENTS.md` 取上游模板，只换标题为 `# ORSI — 智能体工作区规则`、把结构速览的 `<你的项目>/` 换成 `orsi/`；对上游件 `diff` 的行数是 2（`1c1`、`33c33`），对 `sed` 参照件 `diff` 为空。
- 检查器 `.agents/tools/check-docs.mjs` 与上游同件逐字节一致，sha256 前 8 位 `f523db58`、774 行。
- 旧 `AGENTS.md`「项目特有约束」与旧 `GLOSSARY.md`「ORSI 项目」节的内容迁移到两处：产品层级、17 条术语与 `packages/`、`参考项目/` 契约进 [charter 设计文档](../../../plans/orsi-rsi-layer-charter/design.md)；本仓已启用 Git 提交拦截、`--strict` 即门禁，这条工程约束也落在 charter 的「工程约束（Git 门禁）」节。受管面登记、桥与写作规则属总规格管辖，charter 只链接。
- `.agents/` 下的项目文档全部从 git HEAD 恢复，逐份 `cmp` 与 HEAD 逐字节一致、正文未改：`plans/`、`research/`、`notes/proposed/`、`notes/implemented/architecture/` 的原文照旧；`notes/implemented/architecture/2026-11-12-dataset-fetch-all-verify.md` 与 `research/2026-11-11-industry-eval-datasets.md` 也按 HEAD 恢复（工作树里的在途版本未带回，由并行会话自行重做）。2.4.1 笔记的归档与入链修订见 Consequences。
- 根 `README.md` 取 `git show HEAD:README.md` 后改 Curia 口径：文档入口句改写为 Curia 2.5 并补规范与规则指针，`--health` 只读诊断补一行，提交把关句补 `--strict`、钩子与退出码说明；工作树里的在途改动丢弃，没有带回。

## Alternatives considered

- **沿用逐件手工合并**：否决。合并件每版都要重判同样几条定制项，越并为越多；1:1 跟随把升级成本压到改名两处，`--diff` 的差异从此只来自改名。
- **整份覆盖含项目内容的合并且不迁移内容**：否决。`AGENTS.md`、`GLOSSARY.md` 里的 ORSI 规则、17 条术语与目录契约会被直接丢掉。
- **保留本地改的 `AGENTS.md`、只补上游 2.5 规则 8**：否决。规则 8 已在第 8 条命中上游原文，保留本地改会让 `--diff` 永远报「上游已变」，下次升级仍要找差异。

## Consequences

- `node .agents/tools/check-docs.mjs --strict` 报 86 篇 / 告警 0 条，exit 0；迁移中途旧文尚未全部恢复时曾出现 83 篇 / 3 条与更早的 28 篇 / 40 条，均已随恢复与入链修订清零。
- `plans/orsi-core/design.md` 已按 `git show HEAD:` 写回，与 HEAD 逐字节一致；模块设计 `orsi-core/`、`orsi-cli/`、`orsi-adapter-fixture/` 由此齐全。
- 归档四步：2.4.1 笔记移入 `notes/archived/`、补 `Archived:` 行、按新位置重写自身相对链接，两处入链（`2026-11-08-upgrade-curia-2.4.md` 与 [1:1 采用上游载荷](2026-11-12-upstream-verbatim-adoption.md)）同批改指 `../../archived/` 路径；根 `AGENTS.md` 作为纯上游件不承载项目状态与受管面登记，上游升级只需改标题与 `orsi/` 两处。
- `node .agents/tools/check-docs.mjs --health` 报规范 `Curia 2.5`、检查器 `f523db58`（774 行）、载荷 14/14、三条桥 `symlink-ok`、根 `AGENTS.md` 合并态 `merged`、`docs/` 标准 0 篇且候选 0 篇，exit 0。
- 工程与项目状态（`packages/` 下 M0 已落地、M1 与 M2 未开始）不在本次迁移范围，它属于代码面，口径以根 [README.md](../../../../README.md) 的「当前状态」段与 [M0 内核实现](../../implemented/architecture/2026-11-02-m0-kernel-implementation.md) 为准。
- 载荷替换已由统一提交人按显式路径暂存（91 项删除加新载荷，见 `git status`），提交由提交人复核后落库。

## Related

- [1:1 采用上游载荷](2026-11-12-upstream-verbatim-adoption.md)
- [升级到 Curia 2.4.1（已归档）](../../archived/2026-11-08-upgrade-curia-2.4.1.md)
- [orsi-rsi-layer-charter（ORSI 产品层级契约）总体设计](../../../plans/orsi-rsi-layer-charter/design.md)
- [升级到 Curia 2.4](2026-11-08-upgrade-curia-2.4.md)
- [升级到 Curia 2.3](2026-11-06-upgrade-curia-2.3.md)
- [采用 Curia 管理文档](2026-10-31-adopt-curia.md)
- [Curia 规范](../../../README.md)
- [根 README](../../../../README.md)