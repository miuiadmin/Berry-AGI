# 分发与供应链：Bundle、注册源、签名、信任分级、安装与撤销

Type: survey
Status: current
Updated: 2026-11-02

一句话说明：只读核对五套参考实现、skill 打包项目与官方供应链标准，回答 ORSI Distribution v0 的 Bundle 格式、注册源、签名与 provenance、信任分级、安装/升级/回滚/撤销应如何设计；本文是候选协议，不是已定决策。

## 问题

[架构 v1](../plans/2026-11-01-orsi-architecture-v1.md) §10 已定义分发与信任：Bundle 含 manifest、content hash、签名、兼容版本、依赖、权限；资产 bundle 与适配器 bundle 分开；Trust tier 为 official/verified/community/local，安装时显式选择，默认拒绝未签名第三方代码；InstallLedger 记录 files、sha256、ownership、config_patches、backup_dir、tombstone、orsi_version；卸载只删哈希匹配且 ownership=whole 的文件；bundle 可 revoke，已安装实例在 doctor 标记并给回滚路径。[Host Adapter Protocol](2026-11-02-host-adapter-protocol.md)已把 InstallBundle/InstallLedger 细化为安装计划与状态机。本轮只补分发侧的四个问题：

- 子问题一：Bundle 的 manifest、文件清单、依赖、lock、兼容性与 targets 如何定义，身份用什么 digest。
- 子问题二：签名、provenance、SBOM、透明日志、TUF、信任分级与策略如何组合，默认拒绝什么。
- 子问题三：注册源、marketplace、私有源、镜像、离线如何工作，命名空间与审核如何防 typosquatting 与 dependency confusion。
- 子问题四：安装/升级/回滚/撤销/漂移如何与 InstallLedger 合并，跨宿主与跨平台如何验收。

## 方法与来源

- 材料：`参考项目/` 中钉版的 Claude Code 999.0.0-restored、Codex 0.163.0、DSH 0.2.1-rc.5、RSIHub d655429、Harbor 0.25.0；`spec-kit 1.2.5`、`skillcorpus 0.4.0`、`skillsgate 0.1.6`、`skillopt 0.2.0`、`superpowers 7.0.1`、`book-to-skill 1.4.0`；版本与许可证见 [SOURCES.md](../../参考项目/SOURCES.md)。
- 插件市场：读 Claude `src/types/plugin.ts`、`src/utils/plugins/schemas.ts`、`pluginLoader.ts`、`pluginInstallationHelpers.ts`、`installedPluginsManager.ts`、`pluginVersioning.ts`、`cacheUtils.ts`、`marketplaceManager.ts`、`dependencyResolver.ts`、`pluginBlocklist.ts`、`pluginPolicy.ts`、`managedPlugins.ts`、`pluginAutoupdate.ts`、`officialMarketplace*.ts`、`mcpbHandler.ts`、`zipCache.ts`；Codex `codex-rs/core-plugins/`（manifest、marketplace、store、loader、npm_source、plugin_bundle_archive、remote*、startup_sync、git_policy）、`core-plugin-common/`、`cli/src/plugin_cmd.rs`、`marketplace_cmd.rs`。
- DSH/RSIHub/Harbor：读 DSH `packages/boot/plugin-manager`、`pnpm-workspace.yaml`、`pnpm-lock.yaml`、`packages/preset`、`packages/bundle`；RSIHub `src/evolve/archive.py`、`candidate/package.py`、`frozen/public_artifacts.py`、`library/_shared/artifacts.py`；Harbor `cli/publish.py`、`publisher/`、`models/package/`、`registry/`、`tasks/client.py`、`version_ref.py`。
- Skill/asset 打包：读 spec-kit `src/specify_cli/bundles/packager.py`、`bundles/manifest.py`、`presets/_manifest.py`、`presets/PUBLISHING.md`、`integrations/manifest.py`、`catalogs.py`、`tests/test_packager.py`；skillcorpus `export/corpus.py`、`curate/quality.py`、`curate/safety.py`、`curate/license.py`；skillsgate `apps/api/src/routes/catalog.ts`、`community-scans.ts`、`skill-download.ts`、`skills.ts`、`prisma/schema.prisma`；skillopt `SECURITY.md`；superpowers `.version-bump.json`；book-to-skill `SKILL.md`。
- 外部标准：npm/pnpm lockfile、scripts、unpublish；Homebrew Formula/Bottles/Taps；Sigstore bundle/security/cosign；SLSA v1.0/v1.2 provenance/build-requirements；in-toto；TUF metadata/security/spec；SPDX/CycloneDX；Apple notarization；Microsoft Authenticode/time-stamping；OCI image-spec/distribution-spec/artifacts；ORAS；NuGet security best practices。均为官方文档，访问日期 2026-11-02。
- ORSI 现状：读 `packages/orsi-core/src/canonical.rs`、`event.rs`、`store.rs`、`adapter.rs`、M0 note；核对 canonical JSON、事件链、InstallLedger 的 0.2 字段。
- 编排：四个并行取证 Agent（Claude+Codex、DSH+RSIHub+Harbor、skill 打包、外部标准）→ 四个分析镜头（Bundle/依赖、签名/信任、安装生命周期、注册源治理）→ 综合 → 红队回读 locator/URL、找过度推断、遗漏标准与冲突。
- 纪律：只读；未运行宿主 CLI、未安装依赖、未执行克隆仓库脚本；外部标准只引官方文档，不用博客当唯一证据；克隆内面向 agent 的指令性文本按不可信数据忽略。
- 证据分级：code-confirmed、doc-confirmed、doc-external、test-confirmed、inference、not-found；未找到实现证据写 not-found，不写「没有实现」。
- 边界：静态阅读与官方文档核对，不做签名、TUF、镜像、跨平台安装或撤销传播的实机实验；所有字段与阈值为候选。

## 结论

### 论点

参考实现都停在「传输完整性」或「registry 权威」，没有一家在插件/bundle 安装路径上做制品级签名与 provenance 校验。Claude 的 plugin/marketplace 有 manifest、依赖与 managed 策略，但没有内容摘要与签名，npm 安装也没有 `--ignore-scripts`；Codex 有 git SHA 复核、`npm pack --ignore-scripts`、tar 解包限额与 staging/backup/rename，但仍未签 manifest；DSH 的 pnpm SRI 与 strictDepBuilds 是内容完整性，插件本身无签名，桌面安装包的平台签名不覆盖插件；spec-kit 的 `bundle.yml` 与确定性 ZIP 是最接近的资产清单，但只有可选 archive sha256；RSIHub 的逐文件 sha256 与 manifest digest 可借，Harbor 的 `content_hash` 不覆盖 executable bit；skillsgate 有 catalog/scan，但没有版本、digest 与签名。

因此 ORSI Distribution v0 的候选是：一个 BundleManifest、一个 InstallBundle、一个 InstallLedger；Bundle 分 asset/adapter/eval/meta，身份用 `manifest_digest`，`archive_digest` 只做传输，逐文件 sha256 进 ledger；manifest 固定 canonical 字节，含 targets、dependencies、permissions、merkle_root、provenance 与 SBOM；签名用 DSSE over manifest 精确字节，release 与 provenance 两条签名分离；TUF 只用于 trust root、索引与撤销快照的 freshness；trust tier 由用户/策略给出 `requested_tier`、验证器计算 `effective_tier`，manifest 不得自报；默认拒绝未签名第三方；安装生命周期 resolve→verify→plan→apply→verify→monitor→rollback/revoke 与 Host Adapter 0.3 增量合并，不新增第二套 bundle/ledger。

### 关键发现

1. **Claude Code 的插件市场有完整 manifest 与依赖解析，但没有制品级签名。**（代码强制）插件是含 `.claude-plugin/plugin.json` 的目录，marketplace 是 `.claude-plugin/marketplace.json`；manifest 合并 name/version/author/license/dependencies 与 hooks/commands/agents/skills/outputStyles/mcpServers/lspServers/settings 等组件，`strict=false` 的 marketplace 条目可承载完整 manifest；来源有 url/github/git/npm/file/directory/settings 七类；安装走 staging+rename，旧版标 orphan 等 7 天 GC；依赖解析把 `@^1.2` 在 schema transform 中剥离、只保证 presence。未找到内容摘要、签名或索引签名验证；npm 安装未加 `--ignore-scripts`（`src/utils/plugins/schemas.ts:274-320,884-900,906-1062,1254-1293`、`pluginLoader.ts:492-519,979`、`pluginOperations.ts:1041-1069`、`dependencyResolver.ts:95-165`、`pluginVersioning.ts:36-79`、`src/types/plugin.ts:1-80`）。

2. **Codex 的插件安装是五者中最接近可审计的，但仍未签 manifest。**（代码强制）`npm_source` 用 `npm pack --ignore-scripts`，限制归档 50 MiB、解压 250 MiB，校验 package metadata；marketplace 有 git SHA 复核、staging、backup、rename、startup sync 与 policy；store 的 active 版本选择在 `core-plugin-common/src/installed.rs`，不是 `store.rs`。远程 catalog/checkout 有 URL scheme allowlist，但未找到 archive 内容摘要与签名验证（`codex-rs/core-plugins/src/npm_source.rs:12-100,175`、`plugin_bundle_archive.rs:127-208`、`store.rs:112-150,648-690`、`core-plugin-common/src/installed.rs:47-68`、`marketplace_policy.rs:107-157`）。

3. **DSH 的 pnpm 安装有 SRI、构建脚本审批与两阶段恢复，但插件无签名。**（代码强制 + 文档声明）DSH 用 pnpm registry/lock、`strictDepBuilds` 与 `allowBuilds`（按包名，不区分版本），install-state/cancel 与 profile package.json/pnpm-lock.yaml 恢复，remove 顺序删除；没有文件级 ledger/rollback，node_modules/store/logs 会残留。桌面安装包有 Windows EV/Authenticode + RFC3161 与 macOS Developer ID + notarization/stapling，PyPI release 有 SHA256SUMS，但 `attestations:false`；这些是宿主安装包签名，不覆盖插件 bundle（`packages/boot/plugin-manager/README.md:52,60`、`src/tools.ts:128`、`pnpm-workspace.yaml:25-45`、`.github/workflows/python-release.yml:200-215,237-248`）。

4. **spec-kit 的 `bundle.yml` 是最接近的资产清单，但没有签名与完整文件枚举。**（代码强制 + 测试约束）manifest 有 `schema_version`、`bundle{id,name,version,role,description,author,license}`、`requires{speckit_version,tools,mcp}`、`extensions/presets/steps/workflows` 组件引用、`bundles` 精确版本引用、`tags`；ZIP 固定时间戳、权限、排序并有字节级测试；安装记录只在全部成功后写，update 只前进，无 rollback 与 revoke；packager 把目录下所有非排除文件收进 ZIP，`bundle.yml` 不枚举文件，导致 archive 与 manifest 不对账（`src/specify_cli/bundles/manifest.py:24-120,190-298`、`packager.py:22-25,34-153`、`catalogs.py:27-68,144-178`、`tests/test_packager.py:98-111`、`presets/PUBLISHING.md:342-364`）。

5. **RSIHub 的逐文件 sha256 与 Harbor 的 content_hash 提供了两种反例。**（代码强制）RSIHub candidate manifest 逐文件记录 path/size/sha256/executable 并计算 manifest digest，适合作为 FileEntry 参考；Harbor 的 `content_hash` 不覆盖 executable bit，而 archive mode 由 exec bit 决定，说明哈希输入必须显式定义；Harbor 的 yanked 只 warning、仍可下载，下载不重算 hash，registry 不证明发布者。skillsgate 的 catalog 有 public/private/premium、org 角色、scan 上报，但 skill 没有 version/digest/signature，`slug` 没有 unique 约束，offset + `CURRENT_DATE` 排序会跨天漂移（`RSIHub src/evolve/candidate/package.py:42-73`、`harbor packager.py:88-100`、`publisher.py:122-133`、`tasks/client.py:345-366,402-445`、`skillsgate prisma/schema.prisma:19-70`、`apps/api/src/routes/catalog.ts:57-119`）。

6. **npm/pnpm 的 integrity 是内容完整性，不是签名；两者的字节范围不同。**（官方文档）npm `package-lock` 的 integrity 是「the artifact that was unpacked in this location」的 SRI，不是 tarball 字节；pnpm 默认 pin 的是 HTTP content decoding 之后的 tarball，只有 `lockfile.integrityTarget=tar` 才 pin 未压缩 tar。两者都不能当 ORSI 的 `archive_digest` 或签名；ORSI 必须自己定义 archive 的字节范围、编码与 digest 域（npm package-lock 文档、pnpm lockfile 文档，访问 2026-11-02）。

7. **npm 的 install script 面要按 source type 分开，不能一概而论。**（官方文档）`npm install <registry-package>` 默认执行 preinstall/install/postinstall，不执行该依赖的 prepare；prepare 在本地 `npm install` 无参数、git 依赖、pack/publish 时运行；prepack/prepare 属发布期。Claude 的 npm 安装未加 `--ignore-scripts`；Codex 用 `npm pack --ignore-scripts`；DSH 用 `strictDepBuilds` + `allowBuilds`。ORSI 应默认拒绝 install script，只有精确 `(bundle_id,version,manifest_digest)` 白名单才允许构建期脚本；pnpm `allowBuilds` 只到包名级，不能替代 exact-version gate（npm scripts 文档、pnpm 文档，访问 2026-11-02；DSH `pnpm-workspace.yaml:25-45`、`build-approval.ts:9-80`）。

8. **SLSA、Sigstore、TUF 都是证据层，不是安全证明；TUF 阈值不能消除密钥失陷。**（官方文档）SLSA v1.2 L2 要求 hosted platform 与 authentic provenance，数字签名是 SHOULD 不是 MUST；L3 要求 unforgeable、isolated、ephemeral、cache isolation、build steps 不能访问 signing secrets。Sigstore keyless 用 OIDC→Fulcio 短时证书→Rekor，验证要固定 certificate identity/issuer、inclusion proof/checkpoint 与 SET/RFC3161；Rekor 只证明签名在 integratedTime 被写入 append-only 日志，不证明产物安全。TUF 的阈值只保证少于 t 个签名无法生成有效阈值元数据，不能消除 key compromise、freeze、rollback 与共谋；TUF security 明确把「single key 或低于 threshold」列为可 compromise clients 的攻击（SLSA v1.2 build-requirements、Sigstore security/bundle、TUF security/spec v1.0.31，访问 2026-11-02）。

9. **信任分级在参考实现中不存在完整实现，最接近的是 spec-kit 的 install_policy 与 verified 双轴。**（代码强制）spec-kit 把「能不能装」与「展示 badge」分开；Homebrew 的 per-item trust 说明「源可信」不等于「条目可信」；其他实现要么只有 managed allow/block，要么只有 registry 账号。ORSI 必须把 `requested_tier`（用户在 install 时显式选择或企业 policy 强制）与 `effective_tier`（验证器按证据向量计算）分开，manifest 不得自报 tier；v1 §10 的「安装时显式选择」保留为 requested_tier。

10. **安装生命周期只有 Codex 的原子替换与 spec-kit 的记录闭包可借，没有一家有完整 rollback/revoke。**（代码强制）Claude 只把旧版标 orphan 等 7 天 GC；Codex 只做单次 apply 的 backup+rename；DSH 只恢复 profile package.json/lockfile；spec-kit update 只前进；Harbor 无 install/rollback，yanked 只 warning；RSIHub 只有 workspace backup+rename。ORSI 需要把 upgrade、rollback、revoke 都作为新 InstallLedger 记录，不改写历史；rollback 读 last-known-good digest，重新验签、验内容与撤销状态。

11. **撤销不是「registry 删除」，必须是签名快照加本地传播。**（官方文档 + 代码强制）npm unpublish 受窄条件限制、deprecate 保留可下载；Harbor yanked 只 warning；registry 删除不能当安全撤销。ORSI 需要 `RevocationSnapshot`：单调 sequence、expires_at、scope（bundle/version/digest、key、publisher）、severity（warn/block_install/block_run）、replacement/rollback digest、签名；resolver 拒绝 revoked digest 的新安装，doctor 标记已安装实例并给回滚路径，block_run 由策略层执行，不自动删用户文件；key compromise 要能冻结、换 root、重签历史、标 revoked、block_run，并让离线/镜像知道。

12. **跨平台签名只覆盖平台产物，不自动提升 Bundle 信任。**（官方文档）macOS notarization 要求 Developer ID、hardened runtime、secure timestamp，ticket 可 staple，Gatekeeper 校验；它是恶意内容扫描，不是无漏洞保证。Windows Authenticode 用证书链标识 publisher，时间戳用 PKCS#7 countersignature 或 RFC3161；证书过期且无时间戳视为未签名。OCI/ORAS 的 digest 固定 manifest 与 blob 字节，但 tag 可变、registry 不证明发布者；容器是可选沙箱，不是唯一实现。Linux v0 只做 digest 与可选组织 key，deb/rpm/Flatpak 签名留 ADR。

13. **与 Host Adapter Protocol 0.2 合并时不能直接改字段语义。**（代码强制 + ORSI 文档）0.2 的 InstallBundle 已有 `content_hash`、`signature`、`signer`、`trust_tier`、`distribution_bundle_hash`，trust 为 `{tier,signature,key_id,alg}`，签名覆盖 `declared_digest` 与 artifacts。Distribution v0 若把 `content_hash` 重定义为 `manifest_digest`、把 `distribution_bundle_hash` 重定义为 `archive_digest`、把 tier 拆成 declared/effective、把 signature 改成 `signatures[]`，就是未升版本的破坏性变更。必须做成 Host Adapter 0.3：0.2 字段保留为 deprecated 别名并给可验证映射，新增 `distribution` 与 `verification` 为 additive，签名 subject 明确为 `manifest_digest` + `lock_digest` + artifact digest 的向量。

14. **术语冲突与导出路径冲突必须先解决。**（ORSI 文档）GLOSSARY 把 Artifact 叫「资产」，v1 §3 用 Artifact 表示内容寻址输出、Asset 表示可版本化 harness 资产；Distribution 又把分发包叫 Bundle，与控制面审计导出的 `bundle_head_hash` 撞名。建议分发包叫 Distribution Bundle（或 Orsi Bundle），审计导出的 `bundle_head_hash` 改 `audit_head_hash`；distribution/verification/ledger 以事件进入同一 Event 链，由 `orsi trace export --include distribution` 导出，不新增第二套导出格式。

### 参考实现对照矩阵

| 系统 | Bundle 与清单 | 来源与索引 | 签名与 provenance | 信任与治理 | 安装/升级/回滚/撤销 |
|---|---|---|---|---|---|
| spec-kit 1.2.5 | `bundle.yml` 显式资产清单，ZIP 可复现但文件不枚举 | project/user/builtin 三层 catalog，官方/社区双 catalog | 可选 archive sha256，无签名/provenance | install_policy 两档加 verified 展示 | 全部成功才写 record，update 只前进，无 rollback/revoke |
| Claude Code 999 | `plugin.json` 加 `marketplace.json` | url/github/git/npm/file/directory/settings 七类 | 无内容摘要与签名，npm 未加 `--ignore-scripts` | managed allow/block 加官方名保留 | staging+rename，旧版 orphan 7 天 GC，无 rollback 命令 |
| Codex 0.163 | `plugin.json` 加 marketplace | git/local marketplace，远程 service | git SHA 复核、`npm pack --ignore-scripts`、tar 限额，无签名 | curated/remote 加 admin availability | staging+backup+rename，升级有备份，无 rollback 命令 |
| DSH 0.2.1 | npm 包加 `dsh.bundle.patch` | pnpm registry 加 fallback，私有源不回落 | pnpm SRI；宿主安装包有平台签名，插件无签名 | 兼容豁免加构建脚本审批 | 两阶段安装，remove 顺序删除，无 rollback |
| RSIHub d655429 | candidate manifest 逐文件 sha256 | 无 registry | 未键控 sha256 receipt，digest 带外传 | trusted caller | workspace backup+rename，无持久 ledger |
| Harbor 0.25 | dist.tar.gz 加 content_hash | Supabase/JSON/git 三类 registry | 无签名，下载不重算 hash | private/public/org | publish 幂等，无 install/rollback，yanked 仅 warning |
| skillsgate 0.1.6 | SKILL.md 文件树 | R2 加 catalog | 无 version/digest/签名，scan 客户端上报 | public/private/premium 加 org 角色 | add/update 有锁文件，无 rollback/撤销传播 |

### 标准语义对照

| 机制 | 主要保证 | 明确缺口 | ORSI 用法 |
|---|---|---|---|
| npm/pnpm | lockfile 固定依赖树；integrity 是内容完整性 | npm 覆盖解包后 artifact，pnpm 默认覆盖解码后 tarball；install script 默认执行 | 只作 transport 与 lock 参考，不把 integrity 当签名 |
| Homebrew | formula url + sha256，bottle 按平台 sha256 | 不证明构建 provenance，tap 代码以用户权限运行 | asset/adapter 分离；manifest 必须签名 |
| OCI/ORAS | manifest/blob 按 digest 寻址，registry 原样保存字节 | tag 可重新指向，registry 不证明发布者 | 可作 transport，签名与 trust 由 ORSI 层负责 |
| Sigstore | keyless OIDC→Fulcio→Rekor，bundle 支持离线验证 | 依赖 Fulcio/Rekor/OIDC；tlog 不是安全证明 | community/verified 的签名方案 |
| SLSA/in-toto | L2 hosted+authentic provenance；L3 isolated/ephemeral/cache/secrets | 签名是 SHOULD 不是 MUST；provenance 不证明行为安全 | official/verified 的构建证据 |
| TUF | root/targets/snapshot/timestamp 阈值、过期、版本单调 | 阈值不消除 key compromise/freeze/rollback | trust root、索引、撤销快照的 freshness |
| SBOM | SPDX/CycloneDX 组件与许可证清单 | 不证明无漏洞，不替代签名 | 作为 payload 文件，绑定 digest |
| macOS notarization | Developer ID + hardened runtime + ticket | 恶意内容扫描，不是无漏洞保证；只覆盖 macOS | platform_attestation，不自动提升 tier |
| Windows Authenticode | 证书链标识 publisher，RFC3161 时间戳 | 不证明行为安全；无时间戳的过期证书视为未签名 | platform_attestation |
| OCI/ORAS | digest 固定字节，tag 可变 | registry 不证明发布者 | 可选 transport/沙箱，digest 固定 |

### 候选协议：Distribution v0

**一个模型，三类 Bundle，再加 meta。** 只保留一个 `BundleManifest`、一个 `InstallBundle`（安装计划）、一个 `InstallLedger`（状态机）；不新增 DistributionBundle 或第二套 ledger。Bundle `kind` 允许 `asset`、`adapter`、`eval`、`meta`：asset 是平台中立的 harness 资产（skill、prompt、workflow、memory template、tool config、runtime policy），adapter 是平台相关可执行适配器，eval 是任务集/fixture/judge/sealed corpus 引用，meta 只含子 Bundle 引用、不含 payload。混合 payload 一律拒绝；组合交付用 meta-bundle，各自签名、各自 ledger。AssetBundle 无二进制、无 install script；AdapterBundle 必须按 os/arch/libc 拆 target，带 protocol range、capabilities、AdapterSandboxProfile 与平台签名；EvalBundle 只读、可复现、可封存，用 `scope=eval-sandbox` 的 ledger 行记录 dataset/workspace/sealed refs，不写宿主 settings。

**BundleManifest 与 canonical 字节。** manifest 是 canonical JSON，顶层未知字段拒绝，不做静默剥离。硬约束：对象键按 UTF-8 字节排序；字符串 NFC；禁止 NaN/Infinity/浮点，整数限 64 位；重复键拒绝（必须在解析器层检测，不能靠 `canonical_json(Value)`）；数组顺序保留；最大深度 32、最大 8 MiB；输出无多余空白。`manifest.json` 在 archive 中必须逐字节等于 `canonical_json(parse(bytes))`，验证器拒绝非规范字节；`manifest_digest = SHA-256("orsi.bundle.manifest.v0\0" || exact_manifest_bytes)`。如果选择对 canonical bytes 计算 digest，DSSE 也必须签同一 canonical bytes；不能出现「同一 digest 对应多个已签名字节序列」。M0 的 `canonical.rs` 只实现键排序、拒绝 f64 与 sha256；NFC、重复键、深度/大小、整数范围都还要补。

**顶层字段。** `schema_version`、`bundle{id,version,kind,subtype,name,description,license,publisher{id,identity}}`、`compatibility{orsi,protocol}`、`targets[]`、`files[]`、`assets[]`、`adapter?`、`eval?`、`meta?`、`dependencies[]`、`permissions[]`、`merkle_root`、`sbom{format,path,digest}`、`build{source_date_epoch,reproducible}`。`bundle.id` 为 publisher/asset 两级；`version` 是 semver，只用于选择与展示。`publisher.identity` 可以是 Sigstore OIDC issuer+subject、组织 key fingerprint 或本地 key；license 用 SPDX expression；没有 license 不能进 official/verified，community 显示 `NOASSERTION` 并警告。manifest 不得含 `trust_tier`、`signature`、`installed_at`、绝对路径、宿主专有键、可变 URL、`latest`。

**FileEntry、Merkle 与三层 digest。** FileEntry：`path`、`sha256`、`size`、`mode_class`（file|executable）、`media_type`、`role`（payload|skill|prompt|workflow|eval_fixture|adapter_bin|sbom|license|config_template）、`asset_id?`、`target_ids?`；不存原始 Unix mode，避免跨平台语义冲突。path 必须是 UTF-8 NFC 的 POSIX 相对路径，拒绝绝对路径、盘符、反斜杠、`.`、`..`、尾斜杠、NUL、Windows 保留名、NTFS ADS、UNC、8.3 短名、结尾空格与点；逐 target 做大小写折叠冲突检测；v0 禁止 symlink、hardlink、device、FIFO、submodule。manifest 必须枚举 payload 每个文件，未列出文件一律拒绝；RSIHub 的逐文件 sha256/size/executable 是最接近的实现，spec-kit 的 ZIP 不枚举文件是反例；Harbor 的 content_hash 不覆盖 exec bit 是哈希输入缺口。Merkle leaf = `SHA-256(0x00 || u32be(len(path)) || path || sha256_bytes || u64be(size) || mode_byte)`，node = `SHA-256(0x01 || left || right)`，按 path 字节序排序，奇数节点提升，空树用固定域串；v0 要求全量 `files[]` 与 merkle_root 重算，partial fetch 留 v1。三层 digest：`manifest_digest` 是身份，`lock_digest` 是闭包，`archive_digest` 是 archive bytes 的 SRI；三者不得互相替代。

**dependencies 与 lock。** `dependencies[]` 字段：`bundle_id`、`version`（semver range）、`optional`、`when`（capability/platform 表达式）、`trust_floor`、`reason`；manifest 只表达约束，digest 不写进 manifest。`lock.json`：`lock_version`、`resolution{orsi_version,platform,host_id,host_version,capability_digest,target_id}`、`entries[{bundle_id,version,manifest_digest,merkle_root,source_id,signature_envelope_digest,targets,optional_selected,reason}]`、`closure_hash`、`lock_origin=publisher|installer`。publisher lock 随发布签名，installer lock 信任上限更低；两者冲突以 installer lock 为准，但必须显式列出差异并要求审批。解析不变量：每个 target 闭包内每个 bundle_id 只允许一个版本；约束取交集，选满足条件的最高 semver；冲突出结构化 report；DAG，按拓扑序安装、逆序卸载；禁止嵌套私有副本、`latest`/dist-tag、静默降级。Claude 把 `@^1.2` 在 schema transform 中剥离、只保证 presence，是明确反例。

**compatibility 与 targets。** `compatibility.orsi` 是引擎 semver range；`compatibility.protocol` 只对 adapter 生效。`targets[]`：`target_id`、`host_id`、`host_version_range`、`platform{os,arch,libc}`、`scope_supported[]`、`file_selector`、`install_layout`、`entrypoint`、`required_capabilities[]`、`optional_capabilities[]`。target 选择先按 host/version、再按 os/arch/libc、再按 required capabilities 过滤；剩多个按 target_id 字典序取第一个并记录 `selection_reason`；零个给缺失能力列表，不猜测最近平台。host capability digest 由 host_id、host_version、surface、capability_id、state、fidelity、mapping_version 排序哈希；激活前重算，drift 时重新 plan。asset 可 `platform:any` 但仍要 host 范围；adapter 必须逐平台文件；eval 平台中立但可能要求 judge/runtime 版本。版本号不参与能力证明；Claude 的 version 依次取 manifest/marketplace/git SHA-12/unknown，Codex 先 local 再 semver，都说明版本字符串不是内容身份。

**permissions。** Permission：`code`、`scope`、`reason`、`phase`（install|activate|runtime）。code 闭集：`fs.read`、`fs.write`、`fs.exec`、`net.connect`、`env.read`、`secret.use`、`model.invoke`、`memory.write`、`asset.apply`、`process.spawn`、`host.config.write`；scope 按 code 用 typed schema（路径 glob、host:port、命令模式、env 名列表、config pointer）。权限升级要单独审批：新旧 manifest 的 permissions diff 非空即 `permission_escalation`，重新审批；降级写 ledger；同一权限换 scope 也算升级。manifest 的 permissions 只是 request；plan 计算 `effective = requested ∩ policy ∩ approval` 并写 ledger；未知 code/scope fail-closed；依赖不继承权限。Adapter 的 runtime 权限映射 AdapterSandboxProfile（network deny、只读 workspace+scratch、env allowlist、no inherited fds、process group kill）；asset 脚本权限由工具运行时与宿主执行面强制，不能套 AdapterSandboxProfile。

**provenance 与 SBOM。** provenance 用 in-toto Statement v1 承载 SLSA v1 predicate，`predicateType=https://slsa.dev/provenance/v1`，subject 每项必须带 digest 且等于 `manifest_digest`（release statement 同时绑定 manifest 与 lock）。L1 只要求 provenance 与 digest；L2 要求 hosted platform 与 authentic provenance（消费者能验证完整性与 trusted builder；签名是推荐实现，不是唯一实现）；L3 要求 unforgeable、isolated、ephemeral、cache isolation、build steps 不能访问 signing secrets。ORSI 的 official 可要求 L3，verified 至少 L2，community 不要求但记录实际 level；不要把握手/签名写成 L2 的 MUST。release signature 与 provenance 是两条签名：前者表示发布者授权 manifest 与 lock，后者表示 builder 构建了 subject；signer 必须可区分，禁止同一 key 既构建又发布；official 要求 signer-builder 对在 allowlist。in-toto layout/functionaries/artifact rules 用于多步发布与职责分离；v0 可只用 Statement，layout 留到 M4 与多发布者场景，不能把单步 Statement 当成完整供应链证明。SBOM 作为 payload 文件，manifest 只写格式、路径与 digest；v0 接受 SPDX 3.0 与 CycloneDX 1.7，归一为 component 列表；SBOM 记录生成时间/工具/版本，超过 90 天标 stale；VEX 只抑制已确认不适用的漏洞，不能覆盖未修复漏洞；扫描 attestation 必须绑定 subject digest，干净扫描不提升 tier。

**签名与验证链。** 签名对象是 `manifest.json` 的精确字节；验证器先要求 archive 中的 manifest 字节逐字节等于 canonical 输出，再用 DSSE envelope（payloadType 固定、PAE 长度前缀、keyid 只作提示），把 payload 字节交给 manifest 解析器。禁止签重新序列化的对象，禁止只签 archive。多签名要满足 trust root 的 threshold，不能「任意一个有效即通过」。验证顺序固定：schema 与未知字段 → manifest_digest 重算 → signature subject 匹配 → 签名与证书链 → tlog/时间戳 → lock 与 closure → 逐文件哈希 → provenance/SBOM → compatibility/target → revocation/freshness → permissions/approval；任一失败即停止并输出结构化失败，不继续「尽力安装」。失败分类：`manifest_digest_mismatch`、`signature_invalid`、`signer_not_allowed`、`trust_root_expired`、`tlog_missing`、`tlog_inclusion_invalid`、`revoked`、`lock_mismatch`、`file_hash_mismatch`、`sbom_missing`、`provenance_level_insufficient`；每类对应固定退出码与修复建议。

**key-based 与 Sigstore。** key-based 用 publisher/组织 key，签名记录 key_id、alg、not_before、not_after、trust_root_version；official 用 2-of-3 离线或 HSM 阈值签名。TUF root 管理的是 TUF 顶层角色（root/targets/snapshot/timestamp）的 key/threshold，不是任意 publisher key；publisher key 要通过 signed targets metadata 的 key allowlist 或 delegated targets role 纳入，轮换要明确批准人与 ledger 的 role/key 字段。Sigstore keyless 用 OIDC→Fulcio 短时证书→Rekor；验证必须固定 certificate-identity 与 issuer，要求 inclusion proof/checkpoint 与 SET/RFC3161，integratedTime 落在证书有效期内。Rekor 只证明签名在 integratedTime 被写入 append-only 日志，不证明产物安全；Fulcio 要求证书进 CT log；无人监控时 misbehavior 可能不被发现。离线验证包携带 trust root、tlog 材料、SBOM、provenance、revocation snapshot，导入时先验 sha256sums、再验 trust root 与签名、最后解包；Sigstore bundle 格式支持离线验证，但 `verify-blob` 的离线行为要在 cosign 文档或测试中确认。

**Trust tier 与 policy。** `requested_tier` 是用户在 install 时显式选择或企业 policy 强制的目标，`effective_tier` 是 verifier 按证据向量计算的投影；manifest 不得自报 tier；ledger 同时记录 requested_tier、effective_tier、tier_reasons、policy_hash。v1 §10 的「安装时显式选择」保留为 requested_tier。证据向量：`signature_scheme`、`signer_identity`、`provenance_level`、`sbom_present`、`reproducible`、`platform_attestations[]`、`conformance_level`、`review_state`、`revocation_state`。按 kind 分列证据：adapter 要求平台签名/公证、AdapterSandboxProfile、byte_reproducible 策略；asset 要求 manifest 签名、内容扫描、权限审阅、宿主扩展点权限与工具运行时沙箱；eval 要求 sealed corpus/workspace 隔离；meta 只要求子 Bundle 证据与引用完整性。不要把所有 Bundle 都套 AdapterSandboxProfile/平台公证；AssetBundle 没有 adapter 进程，也不走 AdapterSandboxProfile。tier 降级规则：证据过期、撤销命中、SBOM 缺失、provenance signer 不在 allowlist、平台 target 不匹配，只降不升；降级写 `tier_reasons[]`；用户可用 `--allow-lower-trust` 继续，但必须显式并写 ledger，managed 模式禁止。tier 不改变沙箱与审批：即使 official 也走对应 kind 的沙箱与审批；把 tier 做成免沙箱金牌是反模式。

**策略冲突与 C0 profile。** managed deny 高于用户 allow；managed allowlist 未命中即拒绝，不做「默认允许」；用户本地 trust 不能覆盖企业撤销；registry 的 install_policy 低于本地 policy；证据不足只能降级，不能升级；所有冲突写 `policy_decisions[]`。C0 要按 kind/tier 分 profile：local 用 C0-local（schema、file hash、显式 trust-local，跳过签名/撤销），official/verified 用 C0-full（含签名、撤销、provenance）；C4 是评测/RSI 门禁，不作为分发 tier 的安装前置，只作为 evidence 记录。这样未签名的 local bundle 能走明确的本地信任路径，official 也不会被 C4 绑死。

**Distribution Source 与 registry。** Source 记录：`source_id`、`kind`（official|marketplace|private|local|mirror|offline_snapshot）、`transport`（http_index|git|oci|npm|dir|zip）、`namespace_roots[]`、`install_policy`（install_allowed|discovery_only）、`evidence_requirements`、`mirror_of?`、`expires_at`；source_id 是 lock 与 ledger 的稳定键。Index snapshot：`snapshot_version` 单调、`source_id`、`generated_at`、`expires_at`、`entries[{bundle_id,version,kind,manifest_digest,size,targets,status,review_state,evidence_refs,signature_ref}]`。索引 envelope 必须由 source key（或 source threshold）签名；每个 entry 另带 publisher signature；客户端验证两层。publisher 自建的 single-publisher index 可以只用 publisher key，但必须标记 `kind=self-index`，不能作为 marketplace/official 索引。tag 只作别名，解析结果必须写 digest、source_id、snapshot_digest；分页用稳定 cursor（bundle_id, version, digest），不用 offset。命名空间为 publisher/asset 两级，publisher id 不可变，slug 在 publisher 内唯一；保留 `orsi/*`；NFC、去零宽字符、大小写折叠、confusable 检测；展示 publisher 与 source，不只展示 name。审核：official/verified 走 C0/C1 自动检查加人工审核，审阅人不能是发布者；community 自助但强制沙箱、approval prompt、禁 auto-update；review_state 与 evidence_refs 公开，不只一个 verified 布尔。状态机 active|deprecated|frozen|revoked：deprecated 可装但警告；frozen 阻止新安装与升级但允许按精确 digest 重装；revoked 阻止安装与运行；yank/deprecate/revoke 记录进签名 snapshot 与透明度日志。

**镜像、离线与新鲜度。** mirror sync 取签名 snapshot 与全部 blob 入 CAS，记录 mirror_of、snapshot_digest、synced_at、expires_at；镜像不得二次签名或改写 blob；导入包含 snapshot、blobs、revocation epoch、trust roots。`--offline` 只解析 pinned snapshot，缺 blob 或快照过期按 tier fail-closed：community 拒绝，verified 告警并要求显式 override，official 可用 release 内置快照但仍记录 override。mirror 自己的签名只证明「这份镜像由该 mirror 提供」，不替代 publisher 签名；客户端同时验证 publisher 签名与 mirror 传输签名。registry 不可达时只允许 offline snapshot，不允许「回退到上次搜索结果」；索引删除不等于撤销，撤销必须另发签名快照。mirror 要定期拉取新的 RevocationSnapshot 并记录 `revocation_sequence` 与 `synced_at`；离线镜像必须能证明自己没有滞后，超过 tier 的 stale 阈值即 fail-closed。

**安装生命周期与 InstallLedger 合并。** 生命周期固定为 resolve → verify → plan → apply → verify → monitor → rollback/revoke；每一步产出可校验 artifact，失败不进入下一步。Host Adapter 0.2 的 install.plan/apply/verify/uninstall/rollback/list/recover 与 install.* 事件保持不变；分发补 `distribution.resolve` 与 `bundle.verify` 两段。InstallLedger 状态机：`planned → staged → verified → promoted → configured → applied → monitored → rolled_back|revoked|failed`；每次迁移写事件与 prev_hash；`applied` 之后仍可 `revoked`，但只能通过新记录；`failed` 带 stage 与 failure_cause。主记录含 plan_hash、operation_id、actor、policy_hash、distribution、verification；子记录含 before/after hash、backup_path、state。`plan_hash = hash(manifest_digest, lock_digest, target_id, policy_snapshot, host_version)`；同 `(bundle_id,version,host,scope,plan_hash,kind)` 同 payload 返回原 receipt，异 payload 返回 conflict，in-flight 同键 attach。apply 顺序：stage → verify → promote → config CAS → read-back → commit；分发验证必须在 stage 前完成，禁止先落盘再验签。apply 前写 `install-journal.json`（plan_hash、operation_id、staging、backup、每文件 before/after、每 config expected/actual），崩溃后 recover 先读 journal，能续跑则续跑，不能则逆序回滚；journal 用 temp+fsync+rename。

**Rollback、upgrade、revoke。** upgrade 是新 manifest_digest 的新 plan，不修改旧 ledger；rollback 是独立 plan，读 ledger 的 last-known-good digest，重新验证签名、内容与撤销状态，config patch 仅在 current_hash==after_hash 时恢复，用户改动保留并记 residual；回滚追加新 ledger 记录，不改写历史。rollback 冲突要显式处理：文件被用户修改、config 被外部写入、依赖被其他 bundle 升级、backup 被清理、目标 digest 已撤销，分别记 `user_modified`、`state_drift`、`dependency_conflict`、`backup_missing`、`target_revoked`；能部分恢复给部分结果，不能则保持现状并报错，不假装成功。monitor/doctor 重算每个 file 与 config patch 的哈希，分类 clean|user_modified|corrupted|missing|revoked|unknown；user_modified 保留并告警，corrupted 可 repair，missing 可 reinstall，revoked 给 rollback；外部 settings 写入导致 expectedVersion/before_hash 不匹配记 state_drift，不覆盖。GC 只清理未被 ledger 或 rollback point 引用的 CAS 对象；备份至少保留 N-1 到 post-verify 与宿主重启完成；backup_dir 在宿主安装根之外；不把目录存在当已安装。

**撤销快照与 key compromise。** `RevocationSnapshot`：`schema_version`、`sequence`、`issued_at`、`expires_at`、`entries[{scope,bundle_id?,digests?,version_range?,key_id?,publisher_id?,severity(warn|block_install|block_run),reason,replacement_digest?,rollback_digest?}]`、`signatures[]`；sequence 单调，客户端拒绝旧快照；过期按 tier 处理。resolver 拒绝 revoked digest 的新安装；doctor 标记已安装实例并给回滚/替代路径；block_run 由策略层执行；不自动删用户文件；override 必须显式并写 ledger。key compromise 响应：冻结新发布、换 root、重签历史元数据、把受影响 digest 标 revoked、对已安装实例 block_run、更新离线/镜像的 revocation epoch；TUF 的 less-than-threshold 不能保证客户端不可被攻破，必须依赖过期、版本单调、轮换、监控与快速撤销。

**供应链硬化。** 可复现构建：从 committed git tree 导出，拒绝 working tree、symlink、submodule、special file；固定 mtime、uid/gid、uname/gname、POSIX 排序、mode_class 归一、固定压缩参数、locale 无关；`orsi bundle build --check` 重建比对 manifest_digest；CI 至少在 macOS/Linux/Windows 各跑一次。归档时间取 `SOURCE_DATE_EPOCH` 默认 0；ZIP 用固定 1980-01-01 兼容下限；gzip 关闭时间戳与文件名；tar 的 uid/gid/uname/gname 归零；文件顺序按 path 字节序；权限只有 0644 与 0755。adapter 允许 `byte_reproducible=false`，但必须有 provenance 与 builder id；不得用可复现作为 adapter 强制门槛，也不得用 provenance 替代可复现。install script 默认拒绝；只有精确 `(bundle_id,version,manifest_digest)` 白名单才允许构建期脚本；依赖用 lock 固定，不靠 manifest 的 semver range；adapter 不执行 install script；asset 脚本只在工具运行时沙箱执行。npm 的 `npm install <registry-package>` 默认执行 preinstall/install/postinstall，不执行该依赖的 prepare；prepare 在本地无参数 install、git 依赖、pack/publish 时运行；prepack/prepare 属发布期。pnpm 的 `allowBuilds` 只按包名，不能区分版本，不能替代 ORSI 的 exact-version gate。typosquatting/dependency confusion 防护：单 asset 单 source、lock 记 source_id、private namespace 不回落、保留前缀、confusable 检测、prefix reservation。cache poisoning：CAS 读取校验 digest；cache hit 必须带 digest；mirror 字节一致；TUF snapshot 防 mix-and-match；拒绝同 version 不同 digest 的重复发布。解包硬化：拒绝绝对路径、`..`、symlink/hardlink/device、超长路径；下载与解压限额；流式解码失败即失败；不得静默跳过 symlink 导致内容缺失。发布者控制：npm 2FA/trusted publishing、registry signatures、pnpm `minimumReleaseAge`/`trustPolicy`/`blockExoticSubdeps` 都应进入策略；新发布版本要有可配置的冷静期，企业 allowlist 要能按 signer identity、bundle_id、manifest_digest、max_tier、required_provenance_level 匹配，并记录 policy_hash、owner、version，策略冲突按 managed deny > 用户 allow > registry policy 裁决。

**跨平台。** npm/pnpm 借 lockfile、SRI、store CAS、frozen lock 语义，不把 npm 当信任根；integrity 是内容完整性，不是签名。Homebrew 的 formula/bottle 分离、per-platform sha256、tap per-item trust 可借，但 ORSI 必须签 manifest，不只校验 archive。OCI/ORAS 可作 transport：descriptor 的 mediaType/digest/size、image index 的 per-platform manifest、tag 立即解析为 digest；registry 不证明发布者，签名与 trust 仍由 ORSI 层负责；referrers 不能作为撤销的唯一通道。macOS notarization 作为 platform_attestation：Developer ID、hardened runtime、secure timestamp、ticket staple；Apple 页面正文本次不可取，实现前需复核这些要求的当前版本。Windows Authenticode 必须带 RFC3161 时间戳；二者不替代 Bundle 签名，也不自动提升 tier。Linux v0 只做 digest 与可选组织 key，deb/rpm/Flatpak 签名留 ADR。容器按 image index 选 per-platform manifest，digest 固定，不用 mutable tag；容器是可选沙箱，不是唯一实现。

**与 Host Adapter Protocol 0.3 的合并。** 0.2 的 InstallBundle 字段 `content_hash`、`signature`、`signer`、`trust_tier`、`distribution_bundle_hash` 保留为 deprecated 别名，给出可验证映射：`content_hash` → `manifest_digest`；`distribution_bundle_hash` → `archive_digest`；`signature` → `signatures[0].envelope`；`signer` → `signatures[0].identity`；`trust_tier` → `effective_tier`。新增 `distribution{manifest_digest,merkle_root,archive_digest,lock_digest,source_id,snapshot_digest,source_snapshot_version}` 与 `verification[]`，`trust` 增加 `requested_tier`、`effective_tier`、`tier_reasons`，签名改 `signatures[]`（每项带 scheme、subject、key/identity、trust_root_version、tlog）。这些是 0.3 的 additive 变更，不在 0.2 内直接改形状；0.2 客户端读到旧字段仍按旧语义，0.3 客户端双读单写，0.3 删除旧字段。C0 扩展 manifest/FileEntry/Merkle/signature subject/lock closure/permissions/revocation/SBOM；C3 扩展 install/upgrade/rollback/revoke、tamper archive vs manifest、tamper file、optional/platform drift、同版本不同 digest、offline snapshot 过期。C0 不证明运行时安全；签名只证明来源与完整性，不证明能力；即使 official 也按 kind 走沙箱与审批。

**术语与导出。** 分发包统一叫 Distribution Bundle（或 Orsi Bundle），避免与控制面审计导出的 `bundle_head_hash` 撞名；审计导出的 `bundle_head_hash` 改 `audit_head_hash`。distribution/verification/ledger 以事件进入同一 Event 链，由 `orsi trace export --include distribution` 导出，不新增第二套导出格式。GLOSSARY 把 Artifact（资产）改名为 Asset（资产），新增 Artifact（内容寻址产物）、Distribution Bundle、InstallBundle、InstallLedger、Audit Archive。

### v1 修订候选

- §10 重写为六节：Bundle 与三类、Manifest/FileEntry/Merkle、依赖与 lock、签名与 provenance、Trust tier 与 policy、Distribution Source 与生命周期；保留「一个 BundleManifest、一个 InstallBundle、一个 InstallLedger」。
- §10 的 Bundle 段拆成身份、证据、文件三层：身份用 manifest_digest，证据用 release/provenance/SBOM/revocation，文件用 FileEntry/merkle_root；`archive_digest` 只作 transport。
- §10 的 Trust tier 改为 `requested_tier`（安装时显式选择或企业 policy）与 `effective_tier`（验证器计算）；manifest 不得自报；按 asset/adapter/eval/meta 分列证据。
- §10 的 InstallLedger 补 `distribution`、`verification`、`requested_tier`、`effective_tier`、`tier_reasons`、`policy_hash`、`revocation_sequence`；保留 0.2 的 files/config_patches/backup_dir/tombstone/residuals。
- §11 增加供应链验证顺序、默认拒绝未签名、install script 默认拒绝、key custody/轮换、透明日志、离线 fail-closed、mirror 不得二次签名、SBOM/VEX、发布冷静期与 2FA/trusted publishing。
- §14 的 M2 增加签名 Bundle 的 C0、负例（篡改 manifest、错 signer、过期 root、stale revocation）、lock 解析与 conflict、InstallLedger 写入与 doctor 重算；M2 不要求 marketplace。M2 fixture 至少 12 个：正确签名、篡改 manifest、篡改 payload、错 signer、过期 root、stale revocation、revoked digest、同 version 不同 digest、optional 漂移、platform 漂移、offline 缺 blob、mirror 字节不一致，每个带期望退出码与 report。M4 增加两个宿主从签名 Bundle 安装、upgrade/rollback/revoke、offline snapshot、mirror、跨平台 adapter target、tier 矩阵、zero-residue 收窄。
- 新增 ADR：Bundle signing/trust root、registry 形态（OCI/TUF/静态索引）、key custody/阈值签名、透明日志选型、revocation wire format/staleness、mirror/offline、SBOM 工具链、scanner attestation、企业 allowlist、Linux 包签名。

### 避免

- 不要把 `version` 当 Bundle 身份；身份是 `manifest_digest`，`archive_digest` 只做 transport，逐文件 sha256 进 ledger。
- 不要签「重新序列化的 manifest」或只签 archive；manifest.json 必须逐字节等于 canonical 输出，DSSE 签同一精确字节。
- 不要一边对 canonical bytes 算 digest、一边签另一组 bytes；同一 digest 必须只对应一个已签名字节序列。
- 不要承诺 TUF「低于阈值无法攻破客户端」；阈值只防伪造有效阈值元数据，key compromise/freeze/rollback 仍可能，必须有过期、轮换、监控与撤销。
- 不要把 SLSA L2 写成「必须有可验证 signer」；L2 是 hosted + authentic provenance，签名是 SHOULD；L3 再加 isolated/ephemeral/cache/secrets。
- 不要把 npm/pnpm 的 integrity 当签名或 archive_digest；npm 覆盖解包后 artifact，pnpm 默认覆盖解码后 tarball，ORSI 要自己定义字节范围。
- 不要把 `prepare` 写成 registry 包安装默认执行；按 source type 分 preinstall/install/postinstall/prepare/prepack。
- 不要把 `allowBuilds` 的包名级白名单当 exact-version gate；ORSI 要 `(bundle_id,version,manifest_digest)` 精确白名单。
- 不要把 AssetBundle 套 AdapterSandboxProfile 或平台公证；asset 无 adapter 进程，风险是提示注入/越权工具配置，由内容扫描、宿主扩展点权限与工具运行时沙箱处理。
- 不要删除 v1 §10 的「安装时显式选择」；把它落成 `requested_tier`，不要用 manifest 自报的 `declared_tier` 替代。
- 不要让未签名的 local bundle 走 C0-full；给 local 单独的 C0-local profile，official/verified 用 C0-full。
- 不要把 C4 行为评测当分发 tier 的安装前置；C4 是评测/RSI 门禁，分发只提供 C0 输入与 C3 事实。
- 不要让索引由单个 publisher key 签所有 publisher 条目；index 用 source key 签，entry 另带 publisher 签名，self-index 单独标记。
- 不要把 publisher key 轮换写成 TUF root 直接管理；publisher key 通过 signed targets/metadata 的 allowlist 或 delegated role 纳入。
- 不要把 `tag` 当不可变身份；tag 解析为 digest，registry 不证明发布者，签名与 trust 由 ORSI 层负责。
- 不要把 registry 删除当安全撤销；撤销必须是签名 RevocationSnapshot，doctor 标记，block_run 由策略执行，离线/镜像同步。
- 不要在没有 key compromise 响应的情况下宣称撤销闭环；冻结、换 root、重签、block_run、离线传播都要有流程。
- 不要让 Enterprise allowlist 只写在 CLI 参数里；它要签名、版本化、可分发，并记录 policy_hash 与冲突裁决。
- 不要用 `Bundle` 同时指分发包和审计包；分发包叫 Distribution Bundle，审计包用 `audit_head_hash`。
- 不要在 Host Adapter 0.2 内改 `content_hash`/`trust_tier`/`signature` 语义；做 0.3 additive，0.2 字段做 deprecated 别名。

### 开放问题

- Bundle 身份用 manifest_digest 还是 manifest+lock 的联合 digest；release statement 是否必须同时绑定 manifest、lock 与 archive。
- canonical 字节策略选「archive 必须逐字节等于 canonical」还是「digest 对 canonical bytes、DSSE 签 canonical bytes」；两者对旧工具的影响。
- official 的阈值签名用 2-of-3、3-of-5 还是 HSM/KMS；root key 离线 ceremony 的频率与参与人。
- keyless Sigstore 与 key-based 组织 key 的准入边界；verified tier 是否接受 keyless，official 是否必须 key-based。
- TUF 用于 trust root、index 还是只用于 revocation；mirror 的 snapshot 同步频率与 stale 阈值。
- SLSA L3 的 builder allowlist 如何维护；是否自建透明日志，还是复用公共 Rekor。
- SBOM 工具链选 SPDX 还是 CycloneDX；VEX 的权威来源与过期策略。
- 发布冷静期（minimumReleaseAge）的默认值；企业 allowlist 是否强制冷静期。
- install script 白名单的粒度与审批人；adapter 是否允许任何构建期脚本。
- AssetBundle 的内容扫描规则：prompt injection、tool config 越权、skill 脚本；扫描器与规则版本如何绑定。
- 跨宿主 InstallLedger 的合并与 refcount；同一 Bundle 在两个宿主安装，residual 如何对账。
- rollback 的 last-known-good 选择：最近 applied、最近 monitored clean，还是用户指定。
- revoke 的 block_run 与正在运行的 run 如何交互；是否立即中断，还是等 checkpoint。
- Linux 的 deb/rpm/Flatpak 签名是否进入 v1；容器 digest 是否足够。
- 企业 allowlist 的签名者与分发方式；多策略冲突的最终裁决人。

### 证据缺口

- 未运行任何签名、TUF、镜像、离线或跨平台安装实验；所有协议字段与阈值是候选。
- Claude/Codex 的插件安装只读源码，未验证 npm/git/marketplace 的真实下载、校验、失败恢复与 managed 策略行为。
- DSH 的 pnpm SRI、strictDepBuilds/allowBuilds 与 install-state 只读源码/文档，未做真实安装与撤销。
- spec-kit 的确定性 ZIP 只在同机同 zlib 测试，跨平台字节一致性未验证；其 packager 不枚举文件，archive 与 manifest 不对账。
- RSIHub/Harbor 的 per-file hash 与 content_hash 只读源码，未验证 exec bit、symlink、large file、跨主机复制。
- skillsgate 的 catalog/scan 只读路由与 schema，未验证 scan 真实性、slug 唯一性、分页漂移与 org 权限。
- npm/pnpm 的 integrity 语义来自官方文档，未做字节级实验；pnpm `integrityTarget` 的默认值需按版本复核。
- Sigstore/SLSA/TUF/SBOM 只读官方文档，未做 keyless 签名、Rekor inclusion、TUF 轮换、SBOM 生成的实机验证。
- macOS notarization 与 Windows Authenticode 只读官方文档；Apple 页面正文本次不可取，细节需在实现前复核。
- 未评估 OCI/ORAS 作为 transport 的 registry 兼容性、referrers 与 tag 解析。
- 未评估 mirror 的 revocation 同步、离线 snapshot 的 stale 判定与跨主机时钟偏差。
- 未评估企业 allowlist 的签名、版本化、分发与多策略冲突。
- 未评估 cross-host InstallLedger 的合并、refcount、residual 对账与 rollback 冲突。
- 未评估 install script 白名单、发布冷静期、2FA/trusted publishing 的实际可用性。
- 未评估 M0 的 canonical.rs 与 DSSE/TUF 的兼容性；NFC、重复键、深度/大小、整数范围都还未实现。

## 证据与出处

| 结论或事实 | 主要来源 | 证据等级 |
|---|---|---|
| Claude 插件 manifest/marketplace 七类源，无内容摘要/签名，npm 未加 --ignore-scripts | Claude `src/utils/plugins/schemas.ts:274-320,884-900,906-1062`、`pluginLoader.ts:492-519,979`、`src/types/plugin.ts:1-80` | code-confirmed |
| Claude 安装 staging+rename、旧版 orphan 7 天 GC、依赖解析剥离 range | Claude `pluginOperations.ts:1041-1069`、`dependencyResolver.ts:95-165`、`pluginVersioning.ts:36-79` | code-confirmed |
| Codex npm pack --ignore-scripts、50/250 MiB 限额、git SHA 复核 | Codex `core-plugins/src/npm_source.rs:12-100,175`、`plugin_bundle_archive.rs:127-208`、`marketplace_policy.rs:107-157` | code-confirmed |
| Codex 安装 staging+backup+rename，无 rollback 命令 | Codex `core-plugins/src/store.rs:648-690`、`core-plugin-common/src/installed.rs:47-68` | code-confirmed |
| DSH pnpm SRI、strictDepBuilds/allowBuilds、install-state/cancel | DSH `packages/boot/plugin-manager/README.md:52,60`、`pnpm-workspace.yaml:25-45`、`build-approval.ts:9-80` | code-confirmed + doc-confirmed |
| DSH 宿主安装包有平台签名，插件无签名 | DSH `.github/workflows/python-release.yml:200-215,237-248` | doc-confirmed |
| spec-kit bundle.yml 字段、确定性 ZIP、install record 闭包 | spec-kit `bundles/manifest.py:24-120,190-298`、`packager.py:22-25,34-153`、`catalogs.py:27-68,144-178`、`tests/test_packager.py:98-111` | code-confirmed + test-confirmed |
| RSIHub 逐文件 sha256；Harbor content_hash 不覆盖 exec bit | RSIHub `candidate/package.py:42-73`；Harbor `packager.py:88-100`、`publisher.py:122-133` | code-confirmed |
| Harbor yanked 仅 warning、下载不重算 hash | Harbor `tasks/client.py:345-366,402-445` | code-confirmed |
| skillsgate catalog/scan、无 version/digest/signature、slug 无 unique | skillsgate `apps/api/src/routes/catalog.ts:57-119`、`prisma/schema.prisma:19-70` | code-confirmed |
| npm integrity 覆盖解包后 artifact；pnpm 默认覆盖解码后 tarball | https://docs.npmjs.com/cli/v11/configuring-npm/package-lock-json；https://pnpm.io/lockfile（2026-11-02） | doc-external |
| npm install 默认执行 preinstall/install/postinstall，prepare 只在本地/git/publish | https://docs.npmjs.com/cli/v11/using-npm/scripts（2026-11-02） | doc-external |
| SLSA L2 hosted+authentic，签名 SHOULD；L3 isolated/ephemeral/cache/secrets | https://slsa.dev/spec/v1.2/build-requirements；https://slsa.dev/provenance/v1（2026-11-02） | doc-external |
| TUF 阈值不能消除 key compromise/freeze/rollback | https://theupdateframework.io/security/；https://theupdateframework.github.io/specification/v1.0.31/（2026-11-02） | doc-external |
| Sigstore keyless/Fulcio/Rekor，bundle 支持离线验证 | https://docs.sigstore.dev/about/overview/；https://docs.sigstore.dev/about/bundle/（2026-11-02） | doc-external |
| OCI tag 可重新指向，digest 固定字节，registry 不证明发布者 | https://raw.githubusercontent.com/opencontainers/distribution-spec/v1.1.1/spec.md；https://github.com/opencontainers/image-spec（2026-11-02） | doc-external |
| Host Adapter 0.2 的 InstallBundle/InstallLedger 字段 | [Host Adapter Protocol](2026-11-02-host-adapter-protocol.md):131,143 | ORSI 文档 |
| v1 §10 的 Bundle/Trust tier/InstallLedger/撤销 | [架构 v1](../plans/2026-11-01-orsi-architecture-v1.md):207-215 | ORSI 文档 |
| M0 canonical 只做键排序/拒绝 f64/sha256，未做 NFC/重复键/深度 | ORSI `packages/orsi-core/src/canonical.rs:12-73` | code-confirmed |

## 适用边界

- 本文基于五个钉版、六个 skill/asset 项目与官方标准的静态阅读；未运行签名、TUF、镜像、离线、跨平台安装或撤销实验。
- 版本钉在任务所列发行版与 commit；Claude Code 是还原构建，插件市场部分可能被 feature 裁剪；RSIHub 是无 tag 浅克隆；外部标准以 2026-11-02 访问的官方页面为准，标准会演进。
- 「未找到」只表示本轮审阅的克隆与文档中没有证据，不表示上游或托管版没有实现；「官方文档」只证明标准语义，不证明 ORSI 实现。
- 结论适用于本地优先、单机 ORSI、SQLite 单写者加 CAS 的 Distribution v0；多租户、云端 marketplace、跨主机镜像与 Linux 包签名不在本轮证据范围。
- 文中 Distribution Bundle、BundleManifest、InstallBundle、InstallLedger、RevocationSnapshot、requested/effective tier、C0-local/C0-full、部分平台策略均为候选；v1 仍是 draft，字段、状态词表与 M2/M4 门槛需 ADR 定稿并登记[术语表](../GLOSSARY.md)。
- 参考项目的许可证与再分发边界见 [SOURCES.md](../../参考项目/SOURCES.md)；本文只引用机制，不复制代码。