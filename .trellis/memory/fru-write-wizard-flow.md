---
name: fru-write-wizard-flow
description: FRU 写入用三合一向导 Modal（预演→执行→结果），不要页面顶部独立结果横幅与演示切换条
metadata: 
  node_type: memory
  type: feedback
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench 的 FRU 写入流程用【三合一向导 Modal】呈现，不要把预演、结果拆成割裂的 UI。

**Why:** 用户（liuhailong）2026-05-29 指出：FRU 读写页底部那个「无结果/成功/读回不一致/
锁回失败」演示切换条不合理（那本是开发期预览脚手架，不是真实功能，用户不可能去"选"结果）；
且 Modal 预演 + 页面顶部结果横幅是两截、中间执行过程不可见。高危写应把三步连贯成一条可视流程。

**How to apply（三合一向导）：**
- 点「预演并写入」→ 弹一个 Modal/抽屉，**第 1 步预演**：展示完整脱敏命令计划（备份→解锁→写→
  校验→锁回），用户点「确认执行写入」。
- **第 2 步执行**：同一界面内，每步实时跳状态（备份 ✓ → 解锁 ✓ → 写 ✓ → 校验 → 锁回 ✓），
  用 antd Steps 的 status（wait/process/finish/error）驱动。
- **第 3 步结果**：就在该 Modal 末尾给终态——成功 / 读回不一致（期望vs实读，不自动重试）/
  锁回失败（最高级告警 + 脱敏重锁命令可复制）。终态由后端 SafeWrite 返回驱动。
- FRU 读写页**删掉顶部独立结果横幅与底部演示切换条**，回归：槽位下拉 + 字段编辑 + 预演按钮。
遵循 [[frontend-use-antd-desktop-layout]]（C 暖纸方向）与密码脱敏约定。
