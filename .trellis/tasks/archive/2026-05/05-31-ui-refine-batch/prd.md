# UI 优化批次：FRU 全区/连接页瘦身/批量模板/bin 复用/备份页/设置页

## Goal

在 MVP 三大能力（PR2 单机闭环、PR4 离线 bin、PR5 批量）已落地基础上，针对实际试用反馈，
对前端多页做一轮可用性 / 信息架构 / 一致性优化。核心是 **FRU 读写页展示全部 area + 全字段 +
按字段类型给正确控件（Chassis Type 枚举下拉 / 制造日期选择器）+ 按 BMC profile 区分区卡片**，
并由此抽出共享 **AreaEditor** 组件，让离线 bin 页复用同一套区卡片，消除两套重复布局。

## Requirements（已 converge）

### 议题2 — FRU 读写页：全 area / 全字段 / 类型化控件（核心）

* **数据来源**：声明式 per-profile schema + 演示值。真实读取（`fru print` 解析 / iBMC OEM raw
  区5/6）留真机阶段接 IPC，本轮用演示值填充。
* **显示所有 area**：
  - 标准三区 Chassis(c) / Board(b) / Product(p)，字段按 REQUIREMENTS §1.3 全列（含空值字段）。
  - profile=ibmc/openubmc 时**额外**显示华为 OEM 区：area 5 Huawei Overview、area 6 Huawei
    System Info（REQUIREMENTS §1.4）。
  - Internal Use / MultiRecord **也成卡片**，以**只读 hex** 展示（后端只作不透明字节保留，
    不解析字段）。
* **类型化控件**（替代裸 Input）：
  - **Chassis Type**：枚举下拉（IPMI 规范值，如 0x01 Other / 0x03 Desktop / 0x17 Rack Mount
    Chassis…），显示「名称 (0x17)」，存 u8。
  - **Board 制造日期**：日期时间选择器（DatePicker showTime），与 bin DTO 的 `mfg_minutes`
    （自 1996-01-01 00:00 的分钟数；0=未指定）双向换算。
  - **（可选）Field Language**：Board/Product 的 lang 字节用下拉（0=English…）。
  - 其余文本字段（序列号/料号/资产标签等）保持等宽 Input。
* 保留现有 dirty 派生标识 + 原值对比 + 空字段「需整块写」约束提示。

### 议题4 — 离线 bin 页复用 AreaEditor

* 抽出共享 **AreaEditor** 组件：区卡片 + 两列字段 + dirty 对比 + 类型化控件（议题2 同款）。
* FRU 读写页与 bin 页都用它；差异只在外层壳：FRU 页顶部=槽位下拉/预演写入，bin 页顶部=导入/导出。
* 数据归一为同一「区模型」。bin DTO 已带 chassis_type/mfg_minutes，正好驱动新控件。

### 议题1 — 连接页瘦身

* 删除连接页底部「本机环境」ipmitool 探测 Descriptions（与设置页「当前探测」+ 底部状态栏重复）。
* 连接页只留：连接表单 + 最近连接。ipmitool 状态仅在设置页 + 底部状态栏一处可见。

### 议题3 — 批量页 CSV 模板

* 加「下载示例 CSV 模板」按钮：tauri save 导出示例 CSV（表头 `host,user,password,profile,fru_id`
  + 常用字段列如 `c1,p4,p5` + 1–2 行示例值）。列名与 batch.rs 解析契约一致。
* 空状态页加「列说明」表：列出必填列 + 字段列命名规则（c/b/p + index，映射 §1.3）+ 明文密码警示。

### 议题5 — 实现备份/恢复页

* 替换 `<Placeholder pr="PR3"/>`，实现真实页面：
  - 集中列出历史备份 bin（数据源复用审计记录的 `backup_path`；或扫描备份目录）+ 检索。
  - 查看某备份：`decode_fru_bin` → 只读 AreaEditor 展示。
  - 一键回写恢复：走 `fru write` 整块写，**先预演确认**（执行待真机）。备份永不自动删。
* 清掉侧栏过期 PR3/PR4/PR5 标签（这些页均已实现）。

### 议题6 — 设置页优化

* **6a 布局**：保留横向 Tabs，只优化各 Tab 内部排版（间距/分组/表单对齐）；把「启动时自动检查
  更新」的裸 `<Input type=checkbox>` 改为 antd Checkbox/Switch。
* **6b 命令清单**：「完整命令清单见 docs/REQUIREMENTS.md」当前是无 href 死链接 →
  改为应用内 Drawer/页展示，渲染分区分 profile 的完整命令表（从结构化数据生成，不跳出应用）。

## Acceptance Criteria

* [ ] FRU 读写页：默认显示标准三区全字段；选 ibmc/openubmc 时额外出现华为 OEM 区5/6 卡片；
      含 Internal Use/MultiRecord 时出现只读 hex 卡片。
* [ ] Chassis Type 为枚举下拉、Board 制造日期为日期选择器（与 mfg_minutes 正确换算）、其余文本字段为 Input。
* [ ] AreaEditor 为单一共享组件，FRU 读写页与 bin 页都引用它；两页字段编辑/dirty 行为一致。
* [ ] bin 页暴露并可编辑 Chassis Type / 制造日期（导出后 decode 回读一致）。
* [ ] 连接页不再有底部 ipmitool「本机环境」块。
* [ ] 批量页可下载示例 CSV 模板（重新导入该模板能解析）；空状态有列说明表。
* [ ] 备份/恢复页可列出/查看备份（decode 只读展示）、提供回写恢复的预演确认；侧栏无过期 PR 标签。
* [ ] 设置页「自动检查更新」为 antd 控件；命令清单在应用内 Drawer/页展示，无死链接。
* [ ] 前端 tsc+eslint+vite 全绿；涉及后端的（CSV 模板/备份列举/枚举映射）fmt+clippy+test 全绿。

## Definition of Done

* Tests added/updated（字段类型↔控件映射、mfg_minutes 换算、每 profile 区定义、CSV 模板/解析往返、
  备份列举是重点）。
* Lint / typecheck / build 全绿。
* 代码注释 / 提交说明 / 文档用中文。
* 含界面的改动遵循暖纸档案方向（克制、antd、信息密度高）。

## Decision (ADR-lite)

**Context**：FRU 读写页此前是写死演示三区裸文本框，缺 OEM/不透明区与类型化控件；bin 页又各自
维护一套近乎相同的区卡片布局。两处都将随真实读取/更多 profile 扩展，重复成本会放大。

**Decision**：以「声明式 per-profile area schema + 共享 AreaEditor 组件」为核心重构，FRU 读写页与
bin 页共用；不透明区以只读 hex 卡片纳入；连接页删冗余、批量页加模板、备份页补齐、设置页内部优化 +
命令清单转应用内展示。真实 BMC/OEM 读取仍留真机阶段（本轮演示值驱动）。

**Consequences**：
* 收益：消除两套布局重复；新增 profile/字段类型只改 schema；信息更完整（OEM/不透明区/类型化）。
* 代价：需定义统一区模型并迁移两页；Chassis Type 枚举表、mfg_minutes 换算需单测护栏。
* 退路：若 AreaEditor 抽象受阻，可先在 FRU 页落地议题2，bin 页二期再并（但避免，因重复正是动机）。

## Out of Scope

* 真实 BMC 读取 / 华为 OEM 区5/6 真机读写（留真机联调；本轮演示值）。
* 备份/恢复的真实 `fru write` 执行（需真机；本轮做到预演确认 + decode 只读查看）。
* 设置页导航形态大改（仅内部排版优化，不改横向 Tabs）。
* profile 自动检测、批量高级调度等既有 Out of Scope 不变。

## Technical Approach

* **统一区模型**：定义一套与 profile 无关的「区 → 字段（key/类型/section/index/值/原值/只读）」
  声明，FRU 读写页（演示值）与 bin 页（decode_fru_bin DTO）都映射到它。
* **字段类型枚举**：text / chassisType(enum) / mfgDate(minutes) / langEnum / hexReadonly。
  AreaEditor 按类型渲染对应 antd 控件。
* **per-profile area schema**：标准三区恒在；HuaweiOemRaw 写方式的 profile 追加 OEM 区5/6；
  decode 到的 internal_use/multirecord 非空时追加只读 hex 卡片。
* **CSV 模板 + 命令清单**：模板字符串/命令表数据可在前端常量或后端 IPC 生成（倾向后端单一真相源，
  与 batch.rs / command_builder.rs 对齐，便于单测）。

## Technical Notes

* 字段定位契约：REQUIREMENTS §1.3（标准 section/index）、§1.4（华为 OEM area/field）。
* bin 编解码：[fru_binary.rs](src-tauri/src/core/fru_binary.rs) 已支持 chassis_type/mfg_minutes/
  不透明区往返；DTO 桥接见 [commands/mod.rs](src-tauri/src/commands/mod.rs)。
* 现状文件：FRU 页 [FruPage.tsx](src/features/fru/FruPage.tsx)+[fruData.ts](src/features/fru/fruData.ts)；
  bin 页 [BinPage.tsx](src/features/bin/BinPage.tsx)；连接页 [ConnectionPage.tsx](src/features/connection/ConnectionPage.tsx)；
  批量页 [BatchPage.tsx](src/features/batch/BatchPage.tsx)；设置页 [SettingsPage.tsx](src/features/settings/SettingsPage.tsx)；
  路由 [App.tsx](src/App.tsx)；侧栏 [navConfig.tsx](src/app/navConfig.tsx)。
* 内存：[[ui-refine-batch-decisions]] [[fru-write-wizard-flow]] [[frontend-information-architecture]]
  [[frontend-use-antd-desktop-layout]] [[frontend-design-skill-for-ui]]。

## Implementation Plan (small PRs)

* **PR-A（核心）**：统一区模型 + 共享 **AreaEditor** 组件 + 类型化控件（Chassis Type 下拉 /
  制造日期选择器 / 只读 hex）；FRU 读写页接入（含 ibmc OEM 区5/6 + 不透明区卡片，演示值驱动）；
  bin 页迁移到 AreaEditor 并暴露 chassis_type/mfg_minutes。（议题2 + 议题4）
* **PR-B**：备份/恢复页实现（列举/检索备份 → decode 只读查看 → 回写预演确认）；清侧栏过期 PR 标签
  + 去 Placeholder。（议题5）
* **PR-C（收尾）**：连接页删本机环境块（议题1）；批量页下载模板 + 列说明表（议题3）；
  设置页内部排版优化 + 自动检查控件修正 + 命令清单转应用内 Drawer/页（议题6）。

> 三个 PR 编码前各自先按暖纸档案方向走 `/frontend-design` 思路定稿界面，再落地。

## 落地状态（2026-05-31）

三个 PR 全部完成，前后端检查全绿（后端 fmt+clippy+72 测试；前端 tsc+eslint+build）。

* **PR-A 已完成**：新增 `areaModel.ts` / `AreaEditor.tsx` / `binMapping.ts`；FRU 读写页与 bin 页
  共用 AreaEditor；全 area（三区 + iBMC OEM 5/6 + 不透明区只读 hex）+ 类型化控件（Chassis Type
  下拉 / 制造日期选择器 / Language 下拉）。dayjs 登记为直接依赖。移除被取代的 `FruField` 类型。
* **PR-B 已完成**：后端 `infra/backup.rs`（统一备份目录 + 列举 + 防穿越路径解析）+ 3 IPC
  （list_backups / read_backup / build_restore_plan）；前端 `BackupPage` + `RestoreWizard`
  （列举/检索 → decode 只读查看 → 回写预演）；清侧栏过期 PR 标签、删 Placeholder。新增 5 个单测。
* **PR-C 已完成**：连接页删「本机环境」块（议题1）；批量页「下载模板」+ 空状态列说明表，后端
  `csv_template()` 与解析同源（议题3，新增 1 单测护栏）；设置页升级 Tab 裸 checkbox → antd
  Checkbox、死链「完整命令清单」→ 应用内 `CommandRefDrawer`，后端 `command_reference()` 用
  command_builder 同源生成脱敏命令表（议题6）。

**留待真机**（与各议题决策一致，本机无 BMC 无法验证）：FRU 真实读取 + 华为 OEM 区5/6 读写；
备份回写的真实 `fru write` 执行。当前 UI 均已明确标注。

