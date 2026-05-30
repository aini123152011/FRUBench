# 后端开发规范（FRUBench / Rust 逻辑层）

> FRUBench 后端 = Tauri 应用的 Rust 侧（`src-tauri/`）。承载 ipmitool 进程编排、SafeWrite 闭环、
> profile 适配、Redfish、凭据/密钥链、本地 SQLite。前端 React/TS 见 [`../frontend/`](../frontend/index.md)。

> 本项目技术栈：Tauri 2.x + Rust + SQLite。PR1/PR2 已落地，下列规范多数已有真实代码支撑
> （见 `src-tauri/src/`）；仍有标注"约定/计划"的部分待后续 PR 落实。

---

## 规范索引

| 规范 | 说明 |
|------|------|
| [目录结构](./directory-structure.md) | Tauri/Rust 模块布局，分层依赖（commands/core/infra） |
| [Profile/Hook/SafeWrite 契约](./profile-and-hooks.md) | **profile 模型、Hook(fru_id/Redfish ETag)、SafeWrite 闭环、IPC 清单** |
| [FRU 二进制编解码](./fru-binary.md) | **离线 bin：FruImage 模型、checksum/对齐/哨兵不变量、decode/encode IPC** |
| [批量刷写](./batch.md) | **CSV 格式、明文密码红线例外防护、有限并发编排、审计串行化、IPC** |
| [错误处理](./error-handling.md) | `FruError` 模型、`?` 传播、**SafeWrite 保证锁回** |
| [日志规范](./logging-guidelines.md) | tracing、级别、**密码脱敏红线**、审计字段 |
| [数据库规范](./database-guidelines.md) | SQLite/sqlx、审计表、批量任务、事务 |
| [质量规范](./quality-guidelines.md) | 必守/禁用模式、单测重点、提交前检查 |

跨层思考见 [`../guides/index.md`](../guides/index.md)。

---

## 开发前检查清单（Pre-Development Checklist）

写后端代码前过一遍：

1. 这次改动属于哪一层？（`commands/` 边界 / `core/` 领域 / `infra/` 外部交互）领域逻辑应进 `core/`。
2. 涉及 ipmitool 命令吗？→ 必须 argv 数组、禁 shell；命令来自 `profile.rs` 声明。
3. 涉及密码/凭据吗？→ 用 `-P` 但日志/预览脱敏；凭据走密钥链，不落 DB/日志。
4. 涉及 FRU 写入吗？→ 必须走 SafeWrite：备份（失败即止）→ 预演 → pre-hook → 写 →
   读回校验（不一致不重试）→ post-hook 保证锁回。
5. 要加新 BMC 厂商吗？→ 在 `profile.rs` 加声明，不改控制流。内置部分可编辑但**字段写方式锁定**。
6. 涉及写保护 Hook 吗？→ Hook 有 `applies_to_fru`，按 fru_id 过滤（`hooks_for(phase, fru_id)`）；
   Redfish Hook 的 ETag 走独立 `etag_url` 资源，**不要 GET action_url**。见 [Profile/Hook 契约](./profile-and-hooks.md)。
7. 命令构造/profile/校验逻辑 → 计划怎么单测？

---

## 质量检查（Quality Check）

提交前：

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

并对照 [质量规范的评审清单](./quality-guidelines.md#代码评审清单)。注释与文档一律**中文**。
