---
name: profile-builtin-editable-policy
description: "内置 BMC profile 可调 Hook/cipher/名称，但字段写方式锁定；可恢复默认。取代\"内置全只读\""
metadata: 
  node_type: memory
  type: feedback
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench 的内置 BMC profile 采用【部分可编辑】策略，**取代之前"内置完全只读 + 必须克隆"**：

- **可编辑**：显示名、默认 cipher、写保护 Hook 列表（IPMI raw / Redfish）。
- **锁定（不可改）**：`field_write` 字段写方式（标准 fru edit field / 华为 OEM raw）——改错=高危
  写出错，故锁死。前端编辑表单里 field_write 对内置置灰只读。
- **可恢复默认**：内置被改后能一键还原到出厂声明（builtin_profiles 种子）。
- 用户自定义 profile 仍可增删改全部字段（含 field_write）。

**Why:** 用户（liuhailong）2026-05-29 指出：从字段写方式看 BMC profile 本质只有两类（标准 /
华为 OEM raw），6 个内置的真正差异在【写保护 Hook】（A+X 的 IPMI raw 解锁、HuaKun 的 Redfish/
GPIO）。把"变种参数"（Hook/cipher）也锁死不合理——用户想微调 A+X 解锁序列不该被迫克隆。

**How to apply（后端）：** ProfileStore.update 放开内置，但校验 field_write 不被改（若提交的
field_write 与内置种子不符则拒绝或忽略）；新增"恢复默认"（按 id 用 builtin_profiles 重置）。
内置仍不可删除。**How to apply（前端）：** BMC 适配页编辑抽屉对内置：field_write 置灰只读，
其余可编；提供"恢复默认"按钮。取代 [[pr2-scope-profile-management]] 的"内置只读+克隆"约束。
