---
name: pr2-scope-profile-management
description: PR2 范围扩大：含 Profile 管理页、profile 可持久化、Redfish hook 提前
metadata: 
  node_type: memory
  type: project
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench PR2 范围（2026-05-29 用户细化后确认，体量较大，一把做完）：

- 前端用 Ant Design + Layout.Sider 侧栏，**7 页**信息架构；PR2 实现 3 页：
  1. **连接管理**：两列（连接表单 + 最近连接 5–10 条点击回填）。
  2. **FRU 读写**：槽位下拉(fru print)→ 三区两列卡片 → **全字段含空值都显示**可编 →
     dirty 派生 → 命令预演(脱敏) → 三态结果(成功/读回不一致/锁回失败)。
  3. **Profile 管理**：内置 6 profile **只读 + 可克隆**，自定义可增删改；Hook 编辑器按接口
     切换表单 —— **IPMI raw**（字节序列）/ **Redfish**（URL/方法/头/ETag-If-Match/自签开关），
     每 hook 带 phase(pre/post) + must_run_on_failure。
- 后端关键变化：profile 从 PR1 的**编译期硬编码**改为**可持久化模型**（内置只读种子 + 用户
  自定义，PR2 可先 JSON 存储，PR3 并入 SQLite）；Hook 模型支持 IPMI raw 与 Redfish 两种 step；
  **Redfish hook 提前到 PR2**（reqwest，GET-ETag→POST If-Match，自签证书开关，仅解锁不读写 FRU）。
- 其余页：离线 bin(PR4)、批量刷写(PR5)、历史审计(PR3)、设置(PR3，含升级检测)。

**Why:** 用户细化 PR2 界面需求时提出需要 Profile 管理页（增删 + 配置 Hook），且 PRD 的 Hook
本就涉及 IPMI 与 Redfish 两种接口形态，需在编辑器里按类型切换表单布局。

**How to apply:** PR2 实现按此范围；profile 不再是 PR1 的 const 数组，需重构为可加载/持久化。
遵守 [[frontend-use-antd-desktop-layout]]、[[ipmitool-use-dash-p]]、[[code-comments-chinese]]。
