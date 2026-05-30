# ipmitool 依赖、Sidecar 打包与 GPL 合规

FRUBench 通过调用外部 `ipmitool` CLI 完成所有 FRU 读写，**不重新实现 IPMI 协议**。本文说明
ipmitool 的解析策略、可选的 sidecar 打包方式，以及随附分发时的 GPL 合规要求。

## ipmitool 解析顺序（混合策略）

启动时执行 `ipmitool -V` 探测，按以下优先级解析可执行文件，并在 UI 显示检测到的版本与来源：

1. **用户配置路径**（设置页指定）——最高优先，用于固定版本或系统未安装的场景。
2. **内置 sidecar**——随应用打包的 ipmitool（见下）。
3. **系统 PATH**——回退到系统已安装的 ipmitool。

三者都不可用时，给出可操作的中文提示（不崩溃），引导用户安装或指定路径。

- Linux：通常 `apt install ipmitool` / `yum install ipmitool` 即可，走 PATH 回退。
- Windows：默认不自带 ipmitool；建议用户指定路径，或随应用打包 sidecar。
- 各 BMC profile 的默认 cipher 与命令见 [`docs/REQUIREMENTS.md`](REQUIREMENTS.md)。

## Sidecar 打包（可选，当前为占位）

> 当前版本**未**随包内置 ipmitool 二进制（解析仅走「配置路径 → PATH」）。需要内置时按下述接入。

Tauri sidecar 接入步骤（实现期补全）：

1. 将各平台/架构的 `ipmitool` 可执行文件放入 `src-tauri/binaries/`，按 Tauri 命名约定加目标三元组
   后缀，如：
   - `ipmitool-x86_64-pc-windows-msvc.exe`
   - `ipmitool-x86_64-unknown-linux-gnu`
   - `ipmitool-aarch64-apple-darwin`
2. 在 `tauri.conf.json` 的 `bundle.externalBin` 声明该 sidecar。
3. 后端 `IpmitoolResolver` 的 sidecar 路径接入实际解析出的 sidecar 位置（当前留有接口占位）。
4. **验证 Windows 构建的 `lanplus`/`fru` 行为**——Windows 版 ipmitool 较少见，行为需在真机确认。

## GPL 合规（随包分发 ipmitool 时必读）

`ipmitool` 以 **BSD/GPL** 许可分发（其源码协议见上游项目）。一旦把 ipmitool 二进制**随 FRUBench
一起分发**（sidecar 打包），就触发开源许可的分发义务：

- **提供或提议提供对应源码**：随附 ipmitool 的版本号与对应源码获取方式（上游仓库链接或随附源码包）。
- **保留版权与许可声明**：在「关于」页或随附 LICENSE/第三方声明中列出 ipmitool 的版权与许可文本。
- **不得移除/修改其许可头**；如对 ipmitool 打了补丁，需公开补丁。
- FRUBench 自身代码与 ipmitool 是**独立进程调用**（非链接/非派生），FRUBench 的许可不因此被传染；
  但**随包分发的 ipmitool 二进制本身**仍受其原许可约束。

> 仅"要求用户自行安装 ipmitool / 用户指定路径"（不随包分发二进制）则无分发义务——这也是当前
> 默认形态。决定打包 sidecar 前，请确认随附了版本号 + 源码获取方式 + 许可声明。

## 待目标平台/真机执行（本机无法完成）

- macOS / Linux 的实际打包（`tauri build` 需在对应 OS 或 CI 矩阵执行）。
- 真机 BMC + ipmitool 的端到端联调（读/写/校验/Hook 锁回/批量逐机）。
- Linux 端 WebKitGTK 跨发行版渲染联测。
- 若打包 sidecar：各平台 ipmitool 二进制的获取、版本固定、GPL 源码随附。
