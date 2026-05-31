---
name: hook-applies-to-fru-dimension
description: Hook 模型加 applies_to_fru（按 fru_id 适用），修正 HuaKun 主板 Redfish + BMC板 GPIO 两套接口
metadata: 
  node_type: memory
  type: project
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench 的写保护 Hook 模型加一个维度 **applies_to_fru: Option<u8>**（None=所有槽位适用，
Some(n)=仅 fru_id n 适用）。SafeWrite 执行/预演时按【当前操作的 fru_id】过滤 Hook。

**Why:** 用户 2026-05-29 指出内置 Hook 与 PRD 不一致。核对 REQUIREMENTS.md §1.6：
openbmc-huakun 的写保护按 fru_id 分两套接口——
- **主板 fru_id 0**：Pre 走 **Redfish**（POST https://<bmc>/redfish/v1/Chassis/1/Oem/.../
  writeRegister，GET 取 ETag → POST 带 If-Match，自签证书开关）。
- **BMC 板 fru_id 1**：Pre `raw 0x3a 0x12 <gpio> 0x00` / Post `raw 0x3a 0x12 <gpio> 0x01`。
原代码只放了 GPIO 两条、漏了主板 Redfish，且无法区分槽位 → 会对主板误发 GPIO 命令。

其它核对结论（已确认正确，勿改）：
- **openbmc-ax §1.5** 的 Pre(0x3a 0x16 0x00 / 0x3a 0x11 0x03 148 / 0x3a 0x11 0x04 148) +
  Post(0x3a 0x11 0x05 148 / 0x3a 0x11 0x02 148 / 0x3a 0x16 0x01) 与 PRD 逐条一致。
- **huawei-ibmc / openubmc** 的 OEM commit 0x06 归入【写事务流程】（safe_write 华为分支
  clear 0x03→write 0x04→commit 0x06），不作为 profile.hook，hooks 为空——这是有意设计，正确。

**How to apply:**
- profile.rs：Hook 加 `applies_to_fru: Option<u8>`；HuaKun 主板(0) Redfish Pre + BMC板(1)
  GPIO Pre/Post；其余 Hook applies_to_fru=None。
- safe_write.rs：build_plan / execute 过滤 hooks —— 仅取 applies_to_fru==None 或 ==当前 fru_id 的。
- 前端 types(zod)/HookEditor：加"适用槽位"字段（全部 / 指定 fru_id）。
- 更新相关单测。
关联 [[profile-builtin-editable-policy]]、[[pr2-scope-profile-management]]。
