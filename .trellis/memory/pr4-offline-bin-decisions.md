---
name: pr4-offline-bin-decisions
description: PR4b 离线 bin 编辑：Tauri dialog+fs 插件读写文件，后端 IPC decode/encode_fru_bin
metadata: 
  node_type: memory
  type: project
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench PR4「离线 bin 编辑」实现决策（2026-05-29 确认）：

- **PR4a 已完成**：core/fru_binary.rs 纯算法编解码（decode/encode + 按 section,index get/set，
  56 单测含往返不变量）。
- **文件读写用 Tauri dialog + fs 插件**（tauri-plugin-dialog / tauri-plugin-fs）：选文件、读字节、
  写/覆盖磁盘、记路径。不用浏览器 FileReader（那样不能指定路径/覆盖原文件）。需加插件依赖 +
  capabilities 权限。
- **FRU 解析/重建在后端**：新增 IPC `decode_fru_bin(bytes)->结构化(三区+字段列表)`、
  `encode_fru_bin(结构)->bytes`，复用 PR4a 逻辑。前端传字节数组（Vec<u8> / number[]）。
  需给 fru_binary 的 FruImage/区/Field 配可序列化 DTO（内部类型未 derive Serialize）。
- **前端离线 bin 页**：导入(dialog 选文件→fs 读→decode_fru_bin)→ 三区字段编辑（复用 FRU 读写页
  的卡片/dirty 模式，但字段来自解析结果而非固定模板）→ 导出(encode_fru_bin→fs 写) 或整块写回
  BMC（fru write，需已连接；可复用/扩展 SafeWrite 的整块写）。含界面，先走 /frontend-design。
- 归到「数据」域菜单的「离线 bin 编辑」页（当前占位）。

**How to apply:** 先后端补 IPC（小、可即验），再前端出设计+落地。整块写回若接 BMC 走 SafeWrite
的 fru write 路径（备份→写→校验），与单机写一致的安全闭环。
关联 [[frontend-information-architecture]]、[[fru-write-wizard-flow]]。
