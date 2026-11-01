# Agent Note: 采用事件源 Agent runtime 架构 v1

Status: implemented

## Problem

范围扩展为「完整 Agent runtime + RSI」后，v0 的改进层架构无法承载用户任务编排、多智能体拓扑、长任务恢复与内建评测。需要一个同时满足确定性、可审计、可扩展、可回滚，并能把 RSI 当成一等任务的 runtime 架构。

## Decision

采用 [ORSI 架构 v1](../../../plans/2026-11-01-orsi-architecture-v1.md)：

- **事件源内核**：append-only 事件日志是唯一事实源；状态机、调度、预算、策略、能力注册表与资产库由确定性内核管理；内核不调用模型。
- **能力化运行时**：Plan 是强类型 DAG；Step 只有 model、tool、agent、human、workflow、eval 六种；Context Engine、Model Gateway、Tool Runtime、Agent Runtime 由能力路由，不按宿主分支。
- **进程化适配器**：所有适配器是独立进程，JSON-RPC 2.0 over stdio，manifest 声明能力；核心不 import 适配器代码，第三方代码默认沙箱。
- **RSI 是一等任务**：观察、诊断、提案、评测、应用、监控、回滚都走同一事件日志、预算与门禁；评测作业是沙箱任务，提案是资产。
- **统一表面**：CLI、`orsi serve`、SDK、MCP 共用同一协议；CLI 是控制面，daemon 负责长任务与事件流。
- **存储**：SQLite WAL + 文件系统内容寻址；本地优先、可导出、可重放。
- **技术栈**：Rust 实现 Kernel、CLI 与 daemon；TypeScript 提供 SDK 与第一方适配器；适配器协议允许任意语言。
- **P0 顺序**：M0 内核骨架 → M1 Runtime 纵切 → M2 外部宿主与评测 → M3 RSI 闭环；M4 多智能体与多宿主并行探索。

## Alternatives considered

- **微服务 / server-first**：扩展性强，但本地优先、单二进制分发、可重放与崩溃恢复都更复杂；否决。
- **同进程插件单体**：开发快，但第三方代码与核心共享进程，安全与版本隔离弱；否决。
- **MCP-first**：宿主不可改时最稳，但安装、事件采集与评测门禁弱；只作为只读表面。
- **library-first**：消费者是产品时干净，但最后一公里交付与跨宿主执行无人负责；否决。
- **纯 TypeScript 或纯 Rust**：单一语言简单，但前者缺进程监督与单二进制优势，后者适配器生态窄；选择 Rust kernel + TypeScript SDK/适配器。
- **继续只做改进层**：已被 2026-11-01 范围决策否决。

## Consequences

- 前期工作量显著增加：事件日志、状态机、调度、沙箱、Adapter Protocol 都要先建；但后续 Runtime、RSI、Host Adapter 共用同一底座。
- 事件 schema 成为长期契约，必须版本化与可重放；不能随意改字段语义。
- 适配器生态由协议而不是语言决定；第一方适配器用 TypeScript，第三方可用任意语言。
- 安全边界更清晰：第三方代码在独立进程与沙箱中；模型输出不能直接获得权限。
- P0 不再以「五宿主矩阵」为第一产物，而是以「内核 + Runtime 纵切 + 单宿主 canary + 评测契约」为共同前置。
- v0 架构保留为历史，RSI 闭环、资产模型、证据包与 Adapter Contract 作为 v1 的子系统。

## Related

- [ORSI 架构 v1](../../../plans/2026-11-01-orsi-architecture-v1.md)
- [ORSI 架构草案 v0](../../../plans/2026-10-31-orsi-architecture.md)
- [范围决策笔记](2026-11-01-orsi-scope-decisions.md)
- [CLI 核心与适配器架构研究](../../../research/2026-11-01-cli-core-adapter-architecture.md)
- [P0 协议深研](../../../research/2026-11-01-p0-protocols.md)