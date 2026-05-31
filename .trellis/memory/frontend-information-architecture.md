---
name: frontend-information-architecture
description: FRUBench 前端侧栏信息架构：四域分组 + 8 页（含备份/恢复），设置页用横向 Tabs（含关于/帮助）
metadata: 
  node_type: memory
  type: project
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench 前端侧栏按【四个功能域】分组（antd Menu type:'group' + 分组标题），共 8 个一级页：

```
单机操作
  连接管理
  FRU 读写
批量
  批量刷写
数据
  离线 bin 编辑
  备份/恢复管理
  历史审计
系统
  Profile 管理
  设置
```

- **Profile 管理归「系统」**（它是配置怎么读写，非日常操作）。**页面命名为「BMC 适配」**
  （2026-05-29 用户确认，比"Profile 管理"更说人话——适配不同 BMC 的读写方式与解锁流程）。
- **批量刷写**单列一域。
- **离线 bin / 备份恢复 / 历史审计** 同属「数据」（不连实时设备的数据操作/回溯）。
- **新增「备份/恢复管理」页**：PRD 强调备份永不自动删、可回退；集中查看/检索历史备份 bin、
  一键回写恢复。是高危工具的"后悔药"入口。
- **关于/帮助不单独成页**：并进「设置」页，设置页用 antd 横向 Tabs 分
  「ipmitool 路径 / 凭据管理 / 升级检测 / 关于·帮助」。关于含版本、ipmitool 版本、profile 命令
  清单速查。

**Why:** 用户 2026-05-29 反馈：菜单要按功能域分组分隔；从 PRD 业务角度补「备份/恢复管理」；
关于/帮助合并到设置页做 Tab，不单列菜单。

**How to apply:** PR2 实现连接管理/FRU 读写/Profile 管理三页 + 设置页 Tabs 骨架（关于 tab 可先做）；
备份恢复/批量/离线bin/历史审计留占位，归到对应域。菜单分组与顺序按上表。
取代之前 [[pr2-scope-profile-management]] 里的 7 页扁平结构。遵循 [[frontend-use-antd-desktop-layout]]。
