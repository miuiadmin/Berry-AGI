# 参考项目来源与版本记录

记录时间：2026-10-31
原则：文件夹名 = 项目名 + `-` + 版本号；GitHub 项目优先按上游 tag 钉版本（`--depth 1` 浅克隆），无 tag 时用提交短哈希作为版本标识。

## 清单

| 文件夹 | 项目 | 上游仓库 | 版本 | 对应 tag / 提交 | 本机安装版本 |
|---|---|---|---|---|---|
| `deepseek-harness-0.2.1-rc.5/` | DeepSeek Harness (DSH) | https://github.com/deepseek-ai/deepseek-harness | 0.2.1-rc.5 | `dsh-v0.2.1-rc.5` / `b830ec95` | `dsh 0.2.1-rc.5` |
| `pi-1.1.0/` | pi coding agent | https://github.com/earendil-works/pi | 1.1.0 | `v1.1.0` / `abe508e` | npm `@earendil-works/pi-coding-agent 1.1.0` |
| `codex-0.163.0/` | OpenAI Codex CLI | https://github.com/openai/codex | 0.163.0 | `rust-v0.163.0` / `8308618` | npm `@openai/codex 0.163.0` |
| `harness2-1cfe254/` | Harness²（Google Research） | https://github.com/google-research/harness2 | 1cfe254 | 无 tag / `1cfe254`（2026-10-14） | 未安装，研究参考 |
| `spec-kit-1.2.5/` | GitHub Spec Kit | https://github.com/github/spec-kit | 1.2.5 | `v1.2.5` / `4572a67` | 未安装，研究参考 |
| `spec-superflow-2.1.0/` | spec-superflow | https://github.com/MageByte-Zero/spec-superflow | 2.1.0 | `v2.1.0` / `fb5d4d5` | 未安装，研究参考 |
| `RSIAgent-4d7ef43/` | RSIAgent（AetherLabs） | https://github.com/AetherLabsAI/RSIAgent | 4d7ef43 | 无 tag / `4d7ef43`（2026-10-02） | 未安装，研究参考 |
| `claude-code-999.0.0-restored` → 软链接 | Claude Code（还原源码） | 非官方；由 `@anthropic-ai/claude-code` npm 包 source map 还原 | 999.0.0-restored | — | 二进制 `2.1.311` |

## 说明

- **浅克隆**：七个 GitHub 仓库均为 `git clone --depth 1`，目录即版本。切换到其他版本：

  ```bash
  git fetch --depth 1 origin tag <新tag> && git checkout FETCH_HEAD
  ```

- **Claude Code**：Anthropic 不开源，无法从 GitHub 获取源码。此处为软链接，指向本机已有的还原源码：
  `/Users/80417957/Documents/code/ee-document/参考源码/ClaudeCode`
  （与 `/Users/80417957/Documents/code/autoaipm/参考源码/ClaudeCode` 内容一致；`l1-platform/参考源码/ClaudeCode` 已被批量替换污染：`tools/`→`deploy_hono/`、`docs`→`文档`，勿用。）
  该源码树 `package.json` 自报版本为 `999.0.0-restored`，未标明对应上游版本；本机安装的 CLI 为 `2.1.311`（分钟级二进制，非该源码构建产物）。
  绝对路径软链接在目标目录移动/删除后会失效，需重建。

- **Harness²**：上游没有 tag 与 release，目录名用 `main` 当时的短提交 `1cfe254` 作为版本标识；许可证 Apache-2.0。调研结论见 [`.agents/research/2026-10-31-harness2-survey.md`](../.agents/research/2026-10-31-harness2-survey.md)。

- **工作流与 RSI 参考**：`spec-kit-1.2.5`（MIT）、`spec-superflow-2.1.0`（MIT）、`RSIAgent-4d7ef43`（Apache-2.0）；RSIAgent 无 tag，目录名用提交短哈希。综合调研见 [`.agents/research/2026-10-31-agent-workflow-and-rsi-landscape.md`](../.agents/research/2026-10-31-agent-workflow-and-rsi-landscape.md)。

- **占用**：约 491MB（deepseek-harness ~205MB、codex ~130MB、claude-code 目标 ~41MB、RSIAgent ~38MB、pi ~35MB、spec-kit ~23MB、harness2 ~15MB、spec-superflow ~3MB）。

- **与 Git 的关系**：`参考项目/` 下的大型克隆与 Claude Code 软链接已在 `.gitignore` 中排除，只有本文件随仓库提交；版本信息以本文件为准。