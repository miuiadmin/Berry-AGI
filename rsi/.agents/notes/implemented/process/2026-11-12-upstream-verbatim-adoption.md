# Agent Note: 1:1 采用上游 Curia 2.5.0 载荷，不再在受管树里加项目自定义

Status: implemented — 受管载荷重装后与上游逐字节一致，项目内容全部迁出上游管辖载体

## Problem

本仓自 2.3 起在 Curia 载荷上叠加项目内容：根 `AGENTS.md` 混排上游九条规则与 ORSI 的项目特有约束、结构速览与桥命令变体；`.agents/GLOSSARY.md` 在种子术语表后追加评测、写作与 ORSI 三节。按上游「升级靠比对加重跑」的做法，这些文件永远落在「上游已变」一栏，每次升级都要逐件手工合并，合并结果还带着本仓自己的措辞，无法回答「这一件与上游差在哪」。

升级到 2.5.0 时用上游 `init --diff` 对 2.4.1 时的仓对拍，7 件落在「上游已变」：其中只有 `AGENTS.md` 与 `.agents/GLOSSARY.md` 两件是项目内容混在里面，另 5 件（`.agents/README.md`、`plans/README.md`、`write-doc` 技能、`check-docs.mjs`、`docs/README.md`）是 2.5.0 自己的改动，换上新载荷即与上游逐字对上。摊着的自定义越多，下一次升级的比对成本越高，也越容易把项目规则误当成上游规则读。

## Decision

- 文档面整体按上游 1:1 跟随：卸三条桥，载荷树按上游 `init` 重装；重装后 24 件载荷与上游逐字节一致。项目文档不是载荷，清空即丢失，故按 git HEAD 逐份恢复，正文不改。
- 根 `AGENTS.md` 改取上游模板，只做两处替换：标题 `# Curia — 智能体工作区规则` 写成 `# ORSI — 智能体工作区规则`，结构速览的 `<你的项目>/` 写成 `orsi/`；不再有任何项目规则、桥命令变体或登记段。
- 旧 `AGENTS.md` 与旧 `GLOSSARY.md` 的项目内容按性质分流，不再回填上游管辖载体：产品层级（ORSI ⊃ RSI ⊃ Harness ⊃ Adapter × N）、23 条术语（20 条产品专名含「评测」三项，加上游种子表漏掉的取代链、现行态、模块设计文档三条制度词）、`packages/` 与 `参考项目/` 两条目录契约收进 [charter 设计文档](../../../plans/orsi-rsi-layer-charter/design.md)；为什么这样定住本篇。
- 受管面、桥、写作规则、检索配方与钩子挂法一律以[总规格](../../../README.md)为唯一来源，charter 只链接不复述。
- 项目文档从 git HEAD 恢复、正文不改：`notes/proposed/` 1 篇；`notes/implemented/architecture/` 10 篇；`notes/implemented/process/` 3 篇（2.4.1 那篇是升级前的历史，按归档四步移入 `notes/archived/` 并把两处入链改指新路径）；`plans/` 14 篇；`research/` 41 篇；`archive/` 1 篇，合计 70 篇，不含载荷与归档件。
- 根 `README.md` 取 git HEAD 版本，改 Curia 口径的四处句子（文档入口句、检查器代码块、提交把关句与「术语表」索引项），并补两条文档索引项。

## Alternatives considered

- **继续合并件、只补 2.5 增量**：否决。这是上一轮的做法，结果是 7 件「上游已变」长期存在，每次升级的比对成本只增不减；用户明确要求彻底 1:1 跟随。
- **把项目规则留在 `AGENTS.md` 的附加节里**：否决。上游 ADOPTION 推荐并入宿主规则，但并入即意味着该文件永远不是上游件；本仓选择让 `AGENTS.md` 成为纯上游件，项目规则另立 charter。
- **把项目规则与术语散放进多篇笔记**：否决。术语需要一处可查的现行承载点，散放会让 `避免叫法` 与定义各写一份；charter 用 `Type: spec` 承担这件事。
- **让 charter 复述受管面与写作规则**：否决。同一事实两处承载就是双写，且总规格一改 charter 就漂移；改为只链接。

## Consequences

- 升级路径变简单：`init --diff` 的「上游已变」只剩 `AGENTS.md` 一件，且差异仅是标题与项目名两行；以后每次升级先比对这两行即可。
- 项目规则换了家：读者从根 `AGENTS.md` 找不到 ORSI 的项目特有约束，需要去 [charter 设计文档](../../../plans/orsi-rsi-layer-charter/design.md)；`AGENTS.md` 的原位被上游模板取代，历史通过 git 可追。
- 术语表 `GLOSSARY.md` 回到上游种子形态，承载总规格自己的制度与写作术语；ORSI 产品层级的 20 条术语与种子表漏掉的 3 条制度词改由 [charter 设计文档](../../../plans/orsi-rsi-layer-charter/design.md) 承载，根 `README.md` 的「术语表」索引项同批改指 charter。技能的「新术语先进 GLOSSARY」那条留在总规格管辖面，照旧有效。
- 工程状态（M0 已落地、M1 与 M2 未开始）不属于文档面，口径仍在根 `README.md` 的「当前状态」段与 [M0 内核实现](../../implemented/architecture/2026-11-02-m0-kernel-implementation.md)。
- 受管树的这篇与 [升级到 Curia 2.5.0](2026-11-12-upgrade-curia-2.5.md) 分工：本篇记「为什么 1:1」与分流去向，那篇记升级本身做了什么。

## Related

- [升级到 Curia 2.5.0](2026-11-12-upgrade-curia-2.5.md)
- [charter 设计文档](../../../plans/orsi-rsi-layer-charter/design.md)
- [升级到 Curia 2.4.1（已归档）](../../archived/2026-11-08-upgrade-curia-2.4.1.md)
- [Curia 规范](../../../README.md)
- [上游 curia-md](https://github.com/miuiadmin/curia-md)
