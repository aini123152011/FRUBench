# 后端开发规范（FRUBench / Rust 逻辑层）

> FRUBench 后端 = Tauri 应用的 Rust 侧（`src-tauri/`）。承载 ipmitool 进程编排、SafeWrite 闭环、
> profile 适配、Redfish、凭据/密钥链、本地 SQLite。前端 React/TS 见 [`../frontend/`](../frontend/index.md)。

> 本项目为全新工程。下列规范是基于已确认技术栈（Tauri 2.x + Rust + SQLite）与领域需求
> （`docs/REQUIREMENTS.md`）的**团队约定**；真实代码示例待 PR1 脚手架落地后用
> `trellis-update-spec` 回填。

---

## 规范索引

| 规范 | 说明 |
|------|------|
| [目录结构](./directory-structure.md) | Tauri/Rust 模块布局，分层依赖（commands/core/infra） |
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
5. 要加新 BMC 厂商吗？→ 在 `profile.rs` 加声明，不改控制流。
6. 命令构造/profile/校验逻辑 → 计划怎么单测？

---

## 质量检查（Quality Check）

提交前：

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

并对照 [质量规范的评审清单](./quality-guidelines.md#代码评审清单)。注释与文档一律**中文**。
