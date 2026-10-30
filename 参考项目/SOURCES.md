# 参考项目来源与版本记录

记录时间：2026-10-31
原则：文件夹名 = 项目名 + `-` + 版本号；GitHub 项目一律按 **本机已安装 CLI 的版本** 钉在对应 tag 上（`--depth 1` 浅克隆）。

## 清单

| 文件夹 | 项目 | 上游仓库 | 版本 | 对应 tag / 提交 | 本机安装版本 |
|---|---|---|---|---|---|
| `deepseek-harness-0.2.1-rc.5/` | DeepSeek Harness (DSH) | https://github.com/deepseek-ai/deepseek-harness | 0.2.1-rc.5 | `dsh-v0.2.1-rc.5` / `b830ec95` | `dsh 0.2.1-rc.5` |
| `pi-1.1.0/` | pi coding agent | https://github.com/earendil-works/pi | 1.1.0 | `v1.1.0` / `abe508e` | npm `@earendil-works/pi-coding-agent 1.1.0` |
| `codex-0.163.0/` | OpenAI Codex CLI | https://github.com/openai/codex | 0.163.0 | `rust-v0.163.0` / `8308618` | npm `@openai/codex 0.163.0` |
| `claude-code-999.0.0-restored` → 软链接 | Claude Code（还原源码） | 非官方；由 `@anthropic-ai/claude-code` npm 包 source map 还原 | 999.0.0-restored | — | 二进制 `2.1.311` |

## 说明

- **浅克隆**：三个 GitHub 仓库均为 `git clone --depth 1 --branch <tag>`，目录即版本。切换到其他版本：

  ```bash
  git fetch --depth 1 origin tag <新tag> && git checkout FETCH_HEAD
  ```

- **Claude Code**：Anthropic 不开源，无法从 GitHub 获取源码。此处为软链接，指向本机已有的还原源码：
  `/Users/80417957/Documents/code/ee-document/参考源码/ClaudeCode`
  （与 `/Users/80417957/Documents/code/autoaipm/参考源码/ClaudeCode` 内容一致；`l1-platform/参考源码/ClaudeCode` 已被批量替换污染：`tools/`→`deploy_hono/`、`docs`→`文档`，勿用。）
  该源码树 `package.json` 自报版本为 `999.0.0-restored`，未标明对应上游版本；本机安装的 CLI 为 `2.1.311`（分钟级二进制，非该源码构建产物）。
  绝对路径软链接在目标目录移动/删除后会失效，需重建。

- **占用**：约 411MB（deepseek-harness ~205MB、codex ~130MB、claude-code ~41MB、pi ~35MB）。

- **与 Git 的关系**：`orsi` 本地仓库尚未 `git init`。若以后把 `参考项目/` 纳入提交，其中嵌套的 `.git` 目录需按 submodule 处理或移除内层 `.git`。