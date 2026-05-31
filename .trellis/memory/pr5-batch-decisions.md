---
name: pr5-batch-decisions
description: PR5 批量刷写：CSV 内联明文密码（用户知情确认 + 加防护）、有限并发队列
metadata: 
  node_type: memory
  type: feedback
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench PR5 批量刷写实现决策（2026-05-29 用户在知情风险后确认）：

**1. CSV 内联明文密码（偏离"密码不落明文"红线，用户明确确认 + 要求加防护）。**
- CSV 列：host, user, password(明文), profile, fru_id, + 各字段值列。
- **Why 用户选它**：一次性产线/隔离网络/CSV 即用即焚场景，单文件自包含最省事。我已指出与 PRD
  "密码绝不落明文"红线冲突，用户知情确认。
- **必做防护**：① 密码列在 UI 表格/日志/审计里一律脱敏（******）；② 解析后密码不长期留内存，
  仅逐机执行时临时取用，任务完成即清；③ 导入时醒目警示"CSV 含明文密码，执行后请删除该文件"；
  ④ 绝不把密码写进任何持久化（审计/日志/profile）。
- 注意：这是 PRD `[[ipmitool-use-dash-p]]` / 脱敏约定的【批量场景例外入口】，仅 CSV 内联这一处
  允许明文，且只在内存流转。

**2. 有限并发队列（同时 N 台，默认建议 3-5，可配）。**
- SafeWrite execute 是同步的 → 起线程池/有限并发 worker。
- PR3 审计是同步 block_on + 单线程 runtime → 并发写审计需加锁串行化（Mutex<AuditDb> 或串行化
  append），避免 runtime 争用。
- 逐机结果落 batch_item 表（PR5 新增 batch_job/batch_item，见 database-guidelines 计划表）+ 复用
  write_audit。失败可重试（仅重跑失败项）。

**How to apply:** PR5a 后端（CSV 解析 + 批量队列编排 + batch 表 + 并发 worker + 审计加锁）；
PR5b 前端（导入 CSV + 明文警示 + 逐机状态视图 + 失败重试，密码列脱敏）。先走 /frontend-design。
关联 [[pr4-offline-bin-decisions]]、[[frontend-information-architecture]]。
