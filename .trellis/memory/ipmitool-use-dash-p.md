---
name: ipmitool-use-dash-p
description: FRUBench 调用 ipmitool 用 -P 传密码，不用 -E
metadata: 
  node_type: memory
  type: feedback
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench 调用 `ipmitool` 时**用 `-P <password>` 传密码，不使用 `-E`/IPMI_PASSWORD**。

**Why:** 用户（liuhailong）2026-05-29 明确要求。research（[[../../../research]] 的
ipmitool-integration.md）原本建议用 `-E` 避免密码进 OS 进程列表，但用户接受 `-P` 的取舍
（可能目标 ipmitool 构建不认 `-E` 或环境可信）。

**How to apply:** 构造 ipmitool 命令时密码用 `-P`。仍坚持 argv 数组、禁拼 shell（防注入）；
密码在日志和命令预演里按 argv 位置脱敏成 `********`，绝不落明文。
