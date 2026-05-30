# FRUBench

桌面端 FRU 操作工具，替代工程师手敲 `ipmitool` 命令读写服务器 FRU 信息（机箱/主板/产品的
序列号、资产标签、料号等）。核心价值：把 FRU 这类**高风险写操作**收敛成一条
**可确认、可备份、可校验、可回退**的本地流程。

核心闭环：连接 BMC → 读取 FRU → 查看/编辑字段 → **预演命令** → **写前备份** → 写入 → **读回校验**

## 功能

- **单机实时读写**：连接 BMC、手动选 BMC 适配（profile）、读取并编辑机箱/主板/产品三区字段；
  写入走「预演 → 备份 → 解锁 → 写 → 读回校验 → 锁回」安全闭环（三合一向导，命令脱敏展示）。
- **BMC 适配（profile）**：内置 5 种（iBMC / OpenUBMC / OpenBMC / OpenBMC A+X / OpenBMC HuaKun），
  可调写保护 Hook（IPMI raw / Redfish，按 fru_id 适用）与默认 cipher，可克隆/新建自定义。
- **离线 bin 编辑**：导入 FRU `.bin` → 解析三区字段 → 编辑 → 重建（自动修正长度/pad/checksum）→ 导出。
- **批量刷写**：CSV 驱动，有限并发逐机执行同一安全闭环，实时逐机进度 + 失败汇总。
- **凭据与审计**：连接凭据存 OS 密钥链（不落明文）；每次写操作落本地 SQLite 审计（可回溯）。

## 技术栈

- **桌面框架**：Tauri 2（Rust 核心 + React/TypeScript 前端）
- **前端**：React 19 + Ant Design 6 + Zustand + zod（C「暖纸档案」主题，亮/暗可切换）
- **后端**：Rust —— `ipmitool` 进程编排（argv 数组、禁 shell）、SafeWrite 闭环、profile 模型、
  Redfish（reqwest）、OS 密钥链（keyring）、SQLite 审计（sqlx）、FRU 二进制编解码
- **外部依赖**：`ipmitool`（解析顺序：用户配置路径 → 内置 sidecar → 系统 PATH）

## 开发

前置：Node ≥ 20、Rust ≥ 1.77、（Linux 需 WebKitGTK 等 Tauri 系统依赖）。

```bash
npm install            # 安装前端依赖
npm run tauri dev      # 开发模式（启动应用窗口）

# 前端检查
npm run typecheck
npm run lint
npm run build

# 后端检查（在 src-tauri/ 下）
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

## 构建发布

```bash
npm run tauri build    # 在各自目标平台执行：Windows→MSI/NSIS，macOS→.app/.dmg，Linux→.deb/.rpm/.AppImage
```

> 跨平台打包需在对应操作系统上执行（或用 CI 矩阵）。

## 安全说明

- 密码用 `ipmitool -P` 传入，但**日志与命令预演中按 argv 位置脱敏为 `********`**；
  凭据加密存于 OS 密钥链，绝不落明文磁盘/日志。
- **批量 CSV 内联明文密码是唯一例外**（一次性产线场景）：仅内存逐机取用，不进审计/日志/事件；
  执行后请及时删除该 CSV 文件。
- 写保护 Hook 的锁回（如 OpenBMC A+X 的 must_run_on_failure）即使写入失败也保证执行；锁回失败
  会醒目告警并给出手动重锁命令。

## 文档

- 需求与命令清单：[`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md)
- 开发规范（AI/团队）：`.trellis/spec/`
- 设计原型（选定方向 C）：[`docs/design/`](docs/design/)
