---
name: redfish-hook-etag-url-split
description: Redfish hook 拆 etag_url(GET取ETag) + action_url(POST写)；删掉 generic 内置
metadata: 
  node_type: memory
  type: feedback
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

两处修正（用户 2026-05-29）：

**1. 删掉 generic 内置 profile。** 内置只留 5 个有明确厂商/机型对应的：huawei-ibmc、openubmc、
openbmc、openbmc-ax、openbmc-huakun。遇未知设备用户自己新建（不再提供 generic 兜底）。
→ builtin_profiles() 去掉 generic；相关单测从"6 个内置"改为"5 个"。

**2. Redfish hook 拆两个 URL。** 原设计单 url + if_match（对同一 url 先 GET 再 POST）是错的：
带 Oem 的写操作 URL（如 .../Oem/.../writeRegister）是 action 端点，GET 它通常 405/无 ETag。
ETag 属于资源对象，不属于 action。正确逻辑：
- `etag_url`（资源，如 redfish/v1/Chassis/1 或某 OEM 配置资源）→ GET 取 ETag
- `action_url`（action 端点）→ POST 带 If-Match: <ETag> + body
HookAction::Redfish 字段改为：method, action_url, etag_url(Option，为空则不取 ETag/不带
If-Match), body, insecure。去掉原 if_match bool（由 etag_url 是否存在决定是否带 If-Match）。

**Why:** 用户指出带 Oem 的 Redfish action 端点不能直接 GET 取 ETag，GET 目标应是资源对象，
与 POST 目标往往不是同一 URL。

**How to apply:**
- profile.rs：HookAction::Redfish 改字段（action_url + etag_url + 去 if_match）；HuaKun 主板
  hook 的 etag_url 给占位资源 URL（如 https://<bmc>/redfish/v1/Chassis/1），action_url 给
  writeRegister 占位。
- infra/redfish.rs：etag_url 非空则先 GET 它取 ETag → 再 POST action_url 带 If-Match；否则直接 POST。
- 前端 types(zod)/HookEditor：Redfish 表单加「ETag 资源 URL（可选）」+「写操作 URL」两个字段，
  去掉原 if_match 开关（改为 etag_url 填了就启用 If-Match）。
关联 [[hook-applies-to-fru-dimension]]。
