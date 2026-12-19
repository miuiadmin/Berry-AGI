# 参考项目来源与版本记录

记录时间：2026-10-31
原则：文件夹名 = 项目名 + `-` + 版本号；GitHub 项目优先按上游 tag 钉版本，无 tag 时用提交短哈希作为版本标识；全部使用 `--depth 1` 浅克隆。

`references/` 是只读参考集合。大型克隆与 Claude Code 软链接被 `.gitignore` 排除，只有本文件随仓库提交；版本与目录以本文件为准。本批微信语料的逐篇目录见 [`.agents/research/2026-10-31-wechat-corpus-catalog.md`](../.agents/research/2026-10-31-wechat-corpus-catalog.md)。

## 已安装 CLI 对照

| 文件夹 | 项目 | 上游仓库 | 版本 | tag / 提交 | 许可证 | 本机安装版本 |
|---|---|---|---|---|---|---|
| `deepseek-harness-0.2.1-rc.5/` | DeepSeek Harness (DSH) | [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) | 0.2.1-rc.5 | dsh-v0.2.1-rc.5 / b830ec95 | MIT | `dsh 0.2.1-rc.5` |
| `pi-1.1.0/` | pi coding agent | [pi coding agent](https://github.com/earendil-works/pi) | 1.1.0 | v1.1.0 / abe508e | MIT | npm `@earendil-works/pi-coding-agent 1.1.0` |
| `codex-0.163.0/` | OpenAI Codex CLI | [OpenAI Codex CLI](https://github.com/openai/codex) | 0.163.0 | rust-v0.163.0 / 8308618 | Apache-2.0 | npm `@openai/codex 0.163.0` |
| `claude-code-999.0.0-restored` | Claude Code（还原源码） | — | 999.0.0-restored | 非官方还原，软链接 | 非官方还原 | 二进制 `2.1.311` |

## RSI / Harness / 工作流研究参考

| 文件夹 | 项目 | 上游仓库 | 版本 | tag / 提交 | 许可证 | 大小 |
|---|---|---|---|---|---|---|
| `harness2-1cfe254/` | [Harness²（Google Research）](https://github.com/google-research/harness2) | 1cfe254 | 无 tag / 1cfe254 | Apache-2.0 | 15M |
| `spec-kit-1.2.5/` | [GitHub Spec Kit](https://github.com/github/spec-kit) | 1.2.5 | v1.2.5 / 4572a67 | MIT | 23M |
| `spec-superflow-2.1.0/` | [spec-superflow](https://github.com/MageByte-Zero/spec-superflow) | 2.1.0 | v2.1.0 / fb5d4d5 | MIT | 3.2M |
| `RSIAgent-4d7ef43/` | [RSIAgent（AetherLabs）](https://github.com/AetherLabsAI/RSIAgent) | 4d7ef43 | 无 tag / 4d7ef43 | Apache-2.0 | 38M |
| `rrsi-be50316/` | [google-research/rrsi](https://github.com/google-research/rrsi) | be50316 | 无 tag / be50316 | Apache-2.0 | 2.5M |
| `hermit-0.1.0/` | [Infini-AI-Lab/hermit](https://github.com/Infini-AI-Lab/hermit) | 0.1.0 | v0.1.0 / v0.1.0 | Apache-2.0 | 25M |
| `RSIHub-d655429/` | [simple-agent-lab/RSIHub](https://github.com/simple-agent-lab/RSIHub) | d655429 | 无 tag / d655429 | Apache-2.0 | 10M |
| `teamai-cli-0.28.1/` | [Tencent/teamai-cli](https://github.com/Tencent/teamai-cli) | 0.28.1 | v0.28.1 / v0.28.1 | NOASSERTION（README 标 MIT） | 34M |
| `skillsgate-0.1.6/` | [skillsgate/skillsgate](https://github.com/skillsgate/skillsgate) | 0.1.6 | v0.1.6 / v0.1.6 | MIT | 12M |
| `JevAgentHarness-f293219/` | [JevAgentHarness/JevAgentHarness](https://github.com/JevAgentHarness/JevAgentHarness) | f293219 | 无 tag / f293219 | MIT | 49M |
| `EvoOntology-c94389b/` | [ruc-datalab/EvoOntology](https://github.com/ruc-datalab/EvoOntology) | c94389b | 无 tag / c94389b | MIT | 30M |
| `memorax-code-0.1.21/` | [memorax-ai/memorax-code](https://github.com/memorax-ai/memorax-code) | 0.1.21 | v0.1.21 / v0.1.21 | MIT | 13M |
| `hl_mem-1.1.7/` | [lohr13/hl_mem](https://github.com/lohr13/hl_mem) | 1.1.7 | v1.1.7 / v1.1.7 | Apache-2.0 | 21M |
| `autoresearch-228791f/` | [karpathy/autoresearch](https://github.com/karpathy/autoresearch) | 228791f | 无 tag / 228791f | 无许可证 | 1.2M |
| `ModularRSI-ed1e545/` | [IQuestLab/ModularRSI](https://github.com/IQuestLab/ModularRSI) | ed1e545 | 无 tag / ed1e545 | Apache-2.0（核心贡献 CC BY-NC 4.0） | 545M |
| `RSIGym-c84f25d/` | [evolvent-ai/RSIGym](https://github.com/evolvent-ai/RSIGym) | c84f25d | 无 tag / c84f25d | NOASSERTION | 156M |
| `HarnessOfHarness-077bf42/` | [Flesymeb/HarnessOfHarness](https://github.com/Flesymeb/HarnessOfHarness) | 077bf42 | 无 tag / 077bf42 | MIT | 360M |
| `Life-Harness-4844bbb/` | [Tianshi-Xu/Life-Harness](https://github.com/Tianshi-Xu/Life-Harness) | 4844bbb | 无 tag / 4844bbb | MIT | 518M |
| `prime-agent-c6d4da9/` | [PrimeIntellect-ai/prime-agent](https://github.com/PrimeIntellect-ai/prime-agent) | c6d4da9 | 无 tag / c6d4da9 | NOASSERTION | 43M |
| `envharness-fab7d57/` | [google-research/envharness](https://github.com/google-research/envharness) | fab7d57 | 无 tag / fab7d57 | Apache-2.0 | 2.9M |
| `book-to-skill-1.4.0/` | [virgiliojr94/book-to-skill](https://github.com/virgiliojr94/book-to-skill) | 1.4.0 | v1.4.0 / v1.4.0 | MIT | 2.9M |
| `ReviewBench-228f2a8/` | [review-bench/ReviewBench](https://github.com/review-bench/ReviewBench) | 228f2a8 | 无 tag / 228f2a8 | MIT | 12M |
| `RSI-Anything-8ba44cd/` | [Gen-Verse/RSI-Anything](https://github.com/Gen-Verse/RSI-Anything) | 8ba44cd | 无 tag / 8ba44cd | Apache-2.0 | 29M |
| `aibuildai-llm-posttrain-agent-c8bd734/` | [aibuildai-inc/aibuildai-llm-posttrain-agent](https://github.com/aibuildai-inc/aibuildai-llm-posttrain-agent) | c8bd734 | 无 tag / c8bd734 | Apache-2.0 | 24M |
| `OpenResearch-0.2.23/` | [alphaXiv/OpenResearch](https://github.com/alphaXiv/OpenResearch) | 0.2.23 | v0.2.23 / v0.2.23 | MIT | 7.9M |
| `hindsight-1.1.0/` | [vectorize-io/hindsight](https://github.com/vectorize-io/hindsight) | 1.1.0 | v1.1.0 / v1.1.0 | MIT | 87M |
| `Raven-0.2.6/` | [EverMind-AI/Raven](https://github.com/EverMind-AI/Raven) | 0.2.6 | v0.2.6 / v0.2.6 | Apache-2.0 | 22M |
| `HiRoute-0.3.1/` | [higress-group/HiRoute](https://github.com/higress-group/HiRoute) | 0.3.1 | v0.3.1 / v0.3.1 | Apache-2.0 | 111M |
| `Data-Insight-Agent-With-Ontology-f9e7cd7/` | [tianputao/Data-Insight-Agent-With-Ontology](https://github.com/tianputao/Data-Insight-Agent-With-Ontology) | f9e7cd7 | 无 tag / f9e7cd7 | 无 LICENSE | 8.0M |
| `agno-3.1.12/` | [agno-agi/agno](https://github.com/agno-agi/agno) | 3.1.12 | v3.1.12 / v3.1.12 | Apache-2.0 | 1.4M |
| `everos-1.5.1/` | [EverMind-AI/EverOS](https://github.com/EverMind-AI/EverOS) | 1.5.1 | v1.5.1 / 5b0979b | Apache-2.0 | 16M |
| `skillcorpus-0.4.0/` | [EverMind-AI/SkillCorpus](https://github.com/EverMind-AI/SkillCorpus) | 0.4.0 | v0.4.0 / 7b3a0ea | Apache-2.0 | 3.8M |
| `open-duet-0.7.0/` | [Anil-matcha/open-duet](https://github.com/Anil-matcha/open-duet) | 0.7.0 | v0.7.0 / b2e462b | Apache-2.0 | 13M |
| `agentic-harness-engineering-182ea06/` | [china-qijizhifeng/agentic-harness-engineering](https://github.com/china-qijizhifeng/agentic-harness-engineering) | 182ea06 | 无 tag / 182ea06 | MIT | 7.5M |
| `skillopt-0.2.0/` | [microsoft/SkillOpt](https://github.com/microsoft/SkillOpt) | 0.2.0 | v0.2.0 / e4ea6a6 | MIT | 5.5M |
| `superpowers-7.0.1/` | [obra/superpowers](https://github.com/obra/superpowers) | 7.0.1 | v7.0.1 / 2ce8aa1 | MIT | 2.7M |
| `memos-2.0.34/` | [MemTensor/MemOS](https://github.com/MemTensor/MemOS) | 2.0.34 | v2.0.34 / 41bf5c7 | Apache-2.0 | 97M |
| `harbor-0.25.0/` | [harbor-framework/harbor](https://github.com/harbor-framework/harbor) | 0.25.0 | v0.25.0 / fdba28f | Apache-2.0 | 145M |
| `everalgo-7398133/` | [EverMind-AI/EverAlgo](https://github.com/EverMind-AI/EverAlgo) | 7398133 | 无 tag / 7398133 | Apache-2.0 | 8.4M |
| `everme-0.33.14/` | [EverMind-AI/EverMe](https://github.com/EverMind-AI/EverMe) | 0.33.14 | v0.33.14 / e77806c | Apache-2.0 | 4.9M |
| `evermembench-e10b3d5/` | [EverMind-AI/EverMemBench](https://github.com/EverMind-AI/EverMemBench) | e10b3d5 | 无 tag / e10b3d5 | 无 LICENSE | 508K |
| `evoagentbench-948a172/` | [EverMind-AI/EvoAgentBench](https://github.com/EverMind-AI/EvoAgentBench) | 948a172 | 无 tag / 948a172 | MIT | 1.5M |
| `hypermem-15c7009/` | [EverMind-AI/HyperMem](https://github.com/EverMind-AI/HyperMem) | 15c7009 | 无 tag / 15c7009 | Apache-2.0 | 780K |
| `evermind-plugins-3318dc1/` | [EverMind-AI/Plugins](https://github.com/EverMind-AI/Plugins) | 3318dc1 | 无 tag / 3318dc1 | Apache-2.0 | 3.0M |

## 说明

- **浅克隆**：全部为 `git clone --depth 1`，目录即版本。切换到其他版本：`git fetch --depth 1 origin tag <新tag> && git checkout FETCH_HEAD`。
- **无 tag 仓库**：`harness2-1cfe254`、`RSIAgent-4d7ef43`、`rrsi-be50316`、`RSIHub-d655429`、`JevAgentHarness-f293219`、`EvoOntology-c94389b`、`autoresearch-228791f`、`ModularRSI-ed1e545`、`RSIGym-c84f25d`、`HarnessOfHarness-077bf42`、`Life-Harness-4844bbb`、`prime-agent-c6d4da9`、`envharness-fab7d57`、`ReviewBench-228f2a8`、`RSI-Anything-8ba44cd`、`aibuildai-llm-posttrain-agent-c8bd734`、`Data-Insight-Agent-With-Ontology-f9e7cd7`、`agentic-harness-engineering-182ea06`、`everalgo-7398133`、`evermembench-e10b3d5`、`evoagentbench-948a172`、`hypermem-15c7009`、`evermind-plugins-3318dc1` 用短提交作为版本标识；其中 `HarnessOfHarness-077bf42` 与 `prime-agent-c6d4da9` 的实际 HEAD 与最初候选提交不同，以目录名为准。
- **稀疏克隆**：`OpenResearch-0.2.23`（agent-skills、src、docs）、`hindsight-1.1.0`（hindsight-api、hindsight-clients、skills、hindsight-system-evals）、`Raven-0.2.6`（agents、evolver、benchmarks、bridge）、`agno-3.1.12`（cookbook/frameworks/harness_teams、cookbook/frameworks/harness_workflows）；其余为完整工作树。
- **许可证注意**：`karpathy/autoresearch` 无许可证；`tianputao/Data-Insight-Agent-With-Ontology` 无 LICENSE；`Tencent/teamai-cli`、`PrimeIntellect-ai/prime-agent`、`evolvent-ai/RSIGym` 的 GitHub API 返回 NOASSERTION，使用前需确认；`IQuestLab/ModularRSI` 主仓 Apache-2.0，但核心贡献标注 CC BY-NC 4.0，只能作研究参考；`claude-code-999.0.0-restored` 为非官方还原源码，版权归 Anthropic。
- **占用**：约 3.0GB（大型数据目录主要在 ModularRSI、Life-Harness、HarnessOfHarness、RSIGym、HiRoute、Harbor、MemOS）。
- **与 Git 的关系**：`references/` 下的克隆与软链接全部被 `.gitignore` 排除，只有本文件与 `.agents/` 下的目录文档随仓库提交。
