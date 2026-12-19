# orsi-adapter-fixture（Adapter 协议夹具）总体设计

Type: spec
Status: active
Updated: 2026-11-06
Version: 0.1.0

## 定位

`orsi-adapter-fixture` 是 Adapter Protocol 0.1 的可执行测试夹具，产出二进制 `orsi-adapter-fixture`。它不是一个真实 Agent 适配器，也不承担产品能力；它的职责是让 `orsi-core` 的 Adapter 客户端与 conformance 有一台可控的对端，能稳定复现握手、能力声明、协议不匹配、超时、输出上限与子进程回收。

本文描述夹具的协议面与测试开关。Adapter 客户端的契约见 [orsi-core 总体设计](../orsi-core/design.md)，Host Adapter 0.2 的目标设计见 [M2 外部宿主与评测实施规格](../2026-11-04-m2-host-eval-implementation.md)。

## 范围

**做**：单进程、单连接、逐行 JSON-RPC 2.0 over stdio；实现 `initialize`、`describe`、`detect`、`probe`、`health`、`shutdown`；提供 `initialize` 失败与 stdout 洪水的环境变量开关。**不做**：真实宿主探测、能力协商 0.2、事件流、工具执行、持久化、并发连接、认证与安装。夹具不读取或修改 ORSI home，也不依赖 `orsi-core`。

## 协议面

源码入口见 [packages/orsi-adapter-fixture/src/main.rs](../../../packages/orsi-adapter-fixture/src/main.rs)。

- 协议版本固定为 `0.1`，Adapter id 为 `fixture`，版本为 `0.1.0`。这三个值是与内核常量独立写死的，协议漂移由 conformance 测试发现，而不是由共享常量掩盖。
- 传输为 stdin/stdout 上的 UTF-8 行协议，一行一个 JSON 对象；空行忽略；不支持 batch。响应回显请求 `id`；没有 `id` 的通知不产生响应。
- 方法：`initialize` 返回协议版本、adapter 身份与 `skill`/`hook` 能力；`describe` 返回完整 manifest 视图；`detect` 返回一个可用的 `fixture`；`probe` 与 `health` 返回 `{"status":"ok"}`；`shutdown` 返回 `null` 并在刷出响应后以 0 退出。
- 错误码：解析失败 `-32700`（`id` 为 `null` 并继续读下一行）；请求非法 `-32600`；方法不存在 `-32601`；`initialize` 被环境变量强制失败时为 `-32000`。

夹具不随包提供 `orsi-adapter.json`。conformance 测试在临时目录生成 manifest，声明 `id=fixture`、`kind=host`、`protocol=0.1`、`version=0.1.0`、`capabilities={hook,skill}`、空的 `limits`/`permissions`/`artifacts`，再用 `CARGO_BIN_EXE_orsi-adapter-fixture` 启动二进制。这样 manifest 的校验路径与真实适配器一致，夹具本身不靠预置文件绕过校验。

## 测试开关

| 环境变量 | 取值 | 行为 |
|---|---|---|
| `ORSI_FIXTURE_FAIL` | `initialize` | `initialize` 返回 `-32000`，其余方法正常 |
| `ORSI_FIXTURE_FLOOD` | `initialize` | 返回结构合法但含 8 MiB+1 字节字段的 initialize 结果，触发内核单行上限 |
| `ORSI_FIXTURE_FLOOD` | `stream` | 在 `initialize` 时输出 40 条、每条 1 MiB 的不匹配响应后以 1 退出，触发内核未消费字节预算与关闭 stdout 的失败路径 |

洪水开关只用于测试内核的有界读取与子进程回收，不是通用压测工具，也不应带到生产适配器。夹具的 stdout 写失败一律以非零码退出，避免半条响应被当成完整帧。

## 不变量

1. 夹具不依赖 `orsi-core`；生产依赖只有 `serde_json`，避免用被测代码构造对端。
2. 协议版本、id 与版本号独立写死；内核常量变化时由 conformance 测试报错，而不是静默跟随。
3. 一行一帧；响应必须回显 `id`；通知不响应；`shutdown` 刷出响应后退出 0。
4. 解析失败不终止进程，返回 `-32700` 后继续读下一行；写失败终止进程并非零退出。
5. 洪水开关只在 `initialize` 生效，且不改变正常路径的响应形状。
6. 夹具不读写 ORSI home、不启动子进程、不访问网络。

## 验收

测试在 [packages/orsi-adapter-fixture/tests/conformance.rs](../../../packages/orsi-adapter-fixture/tests/conformance.rs)。当前覆盖四项：正常夹具通过全部 5 项 conformance；manifest 协议版本不匹配被拒绝；单行 8 MiB+1 的超大 initialize 响应使 conformance 失败并回收子进程；40 条 1 MiB 的不匹配 stdout 行使客户端在固定预算内失败并回收子进程。

验收命令为 `cargo test -p orsi-adapter-fixture`。通过标准是四项全绿，且进程退出后没有遗留子进程。

## 演进

本文按 Curia 模块设计文档规则原地演进。Host Adapter 0.2 的夹具将由 M2 的独立适配器 crate 承担，不把 0.2 语义塞进本夹具；本夹具在 0.1 客户端仍被测试期间保持只读兼容。若 0.1 客户端退役，本模块随 [orsi-core 总体设计](../orsi-core/design.md) 的 Adapter 契约同批翻状态或归档，不先删除。

## 相关

- [orsi-core 总体设计](../orsi-core/design.md)
- [M0 内核实现决策](../../notes/implemented/architecture/2026-11-02-m0-kernel-implementation.md)
- [M2 外部宿主与评测实施规格](../2026-11-04-m2-host-eval-implementation.md)
- [Host Adapter Protocol 与事件方言](../../research/2026-11-02-host-adapter-protocol.md)
