# brainstorm: FRUBench 桌面端 FRU 工具

## Goal

构建一款桌面端 GUI 工具，替代工程师手敲 `ipmitool` 命令和维护脚本来读写服务器 FRU
信息（机箱/主板/产品的序列号、资产标签、料号等）。核心价值是把 FRU 这类**高风险写操作**
收敛成一条**可确认、可备份、可校验、可回退**的本地流程，并支持多 BMC profile 自动适配、
离线 bin 文件编辑、以及批量刷写。

核心闭环：连接 BMC → 读取 FRU → 查看/编辑字段 → 预演命令 → 写前备份 → 写入 → 读回校验

## What I already know

来自 `docs/REQUIREMENTS.md`（领域命令清单非常完整）：

* **底层执行**：调用 `ipmitool -H <host> -I lanplus -C <cipher> -U <user> -P <password>`，
  要求**结构化传参，不拼 shell 字符串**。
* **支持的 Profile**（6 种）：ibmc、openubmc、openbmc、openbmc-ax、
  openbmc-huakun、generic。每个 profile 有不同的字段写命令、整块写、Hook/解锁流程、默认
  cipher。
* **三种字段写方式**：
  1. 标准 `fru edit field <section> <index> "<value>"`（openbmc / generic 系）—— 只能改
     已存在且非空字段；新增/扩展字段用整块写。
  2. 华为/OpenUBMC OEM raw `0x30 0x90`（清事务 0x03 → 写字段 0x04 → 提交 0x06）。
  3. 整块写 `fru write <fru_id> <bin>`（所有 profile 都支持）。
* **写保护 Hook**：
  * openbmc-ax：IPMI raw 0x3a 解锁/锁回（Mode A/B 都执行，Post-write 必须
    `must_run_on_failure=true`）。
  * openbmc-huakun：主板走 Redfish OEM（GET 取 ETag → POST 带 If-Match，支持自签证书开关），
    BMC 板走 IPMI raw GPIO；Redfish 仅解锁写保护，不读写 FRU 数据。
* **读取命令**（全 profile 通用）：`ipmitool -V` 探测、`mc info` 测连接、`fru print` 列槽、
  `fru read/print <fru_id>` 读整块/文本、`fru write` 写整块。
* **批量刷写**：CSV/模板一次性对一批主机写入，统一任务队列调度，逐机备份/写入/读回校验，
  记录每台成功/失败，支持失败重试。

来自仓库现状：

* 这是一个**全新项目（greenfield）**，除 `docs/REQUIREMENTS.md` 外没有任何源码。
* Trellis 已 init，`.trellis/spec/{backend,frontend}/` 已脚手架化但**全部为空**（待 bootstrap）。
* spec 脚手架同时区分 backend / frontend，暗示项目预期是**前后端分层**（典型桌面框架如
  Tauri/Electron 的 UI 层 + 逻辑层）。

## Assumptions (temporary)

* 桌面端 = 跨平台 GUI，**Windows + Linux + macOS 三平台全覆盖**（已确认）。这要求框架跨平台
  打包成熟、且三平台都能稳定 spawn `ipmitool`。
* `ipmitool` 作为外部 CLI 依赖由工具调用，而非用纯协议库重新实现 IPMI。待确认（research 中）。
* 连接凭据（host/user/password/cipher）**加密持久化，优先 OS 密钥链**（Windows Credential
  Manager / macOS Keychain / Linux Secret Service）（已确认）。密码本身也持久化但必须加密、
  绝不落明文日志。
  * 注意：批量刷写的 CSV/模板若含每台凭据，需单独定义其凭据来源策略（引用密钥链条目 vs
    CSV 内联），后续问题再敲定。
  * ipmitool 传参约定（已确认）：**使用 `-P` 传密码**（不使用 `-E`）。命令构造仍坚持
    **argv 数组、禁拼 shell**（防注入）；密码在**日志与命令预演中必须脱敏**（按 argv 位置遮成
    `********`）。注意已知权衡：`-P` 会使密码出现在 OS 进程列表（`ps`/`/proc/<pid>/cmdline`/
    Windows Process Explorer），属用户明确接受的取舍。

## MVP Scope (confirmed)

三大能力**全部纳入 v1**（已确认）：

1. **单机实时读写（核心闭环）** —— 连接 → 读 → 编辑 → 预演 → 备份 → 写 → 读回校验，
   含 profile 自适配 + 写保护 Hook。
2. **离线 bin 编辑/导入导出** —— 导入 bin、界面编辑、导出/整块写回。
   * **深度：完整解析/重建 FRU 二进制结构**（Common Header / Chassis / Board / Product 区 +
     校验和），界面逐字段编辑后重建 bin 并修正 checksum（与实时编辑共用同一套字段模型/表单）。
3. **批量刷写** —— CSV/模板驱动，任务队列调度，逐机备份/写/校验 + 失败重试。

**交付分期建议（仍属 MVP，但按依赖顺序落地）**：

* 阶段 1：单机实时读写闭环（沉淀 SafeWrite 原语：备份 / 预演 / 写 / 读回 / Hook 锁回）。
* 阶段 2：离线 bin 编辑（复用 FRU 解析/字段模型 + 整块写）。
* 阶段 3：批量刷写（复用阶段 1 的 SafeWrite 原语，叠加队列调度 + CSV）。

> 理由：离线 bin 与批量刷写都建立在单机闭环的安全写原语之上，先把闭环打稳能避免返工。

## Open Questions

全部前期阻塞/偏好问题已解决（平台、框架、MVP 范围、ipmitool 依赖、凭据存储、profile 选择、
失败行为、bin 深度、审计）。剩余待实现阶段细化（非阻塞）：

* 批量刷写 CSV/模板的每台凭据来源策略（引用密钥链条目 vs CSV 内联，明文风险权衡）——
  进入阶段 3 前敲定。
* `fru print` 各 profile 字段标签别名表的具体映射 —— 实现时对照真实设备输出补全。

## Requirements (evolving)

* 连接 BMC 并测试连通性（`mc info`），**手动选择** profile。
* 读取并展示 FRU 字段（机箱/主板/产品三区）。
* 编辑字段，按 profile 选用正确的写命令。
* **写前预演**：展示将要执行的完整命令序列供用户确认。
* **写前自动备份**：写入前先 `fru read` 备份整块 bin。
* **写后读回校验**：写入后重新读取并比对（字段级 `fru print` + 字节级 `fru read`），确认成功。
  * **不一致时**：醒目报错、标记失败，**不自动重试写入**，保留备份，由用户决定下一步（已确认）。
* 自动处理 profile 对应的写保护解锁/锁回 Hook（含失败时必须锁回）。
  * **锁回(post-hook)失败时**：弹醒目警告「设备可能仍处于解锁状态，需手动重锁」并给出具体重锁
    命令，同时尽力重试锁回；该错误不被原写错误吞掉（已确认）。
* **操作审计**：每次写操作记录到**本地 DB**（主机 / profile / 改动字段 / 时间 / 校验结果 /
  备份文件路径），供高危不可逆写的追溯与批量逐机结果查询（已确认）。

## Acceptance Criteria (evolving)

* [ ] 启动时探测 `ipmitool -V`，缺失给可操作提示；解析顺序：配置路径→sidecar→PATH，UI 显示版本。
* [ ] 能连接一个 BMC（`mc info` 测连通）、手动选择 profile 并读出 FRU 字段。
* [ ] 编辑字段后能按 profile 生成正确的命令序列，并在预演中**脱敏**展示全部步骤（含备份/Hook）。
* [ ] 写入前生成时间戳备份 bin（备份失败则中止）；写入后字段+字节读回比对一致才判成功。
* [ ] 读回不一致：醒目报错、不自动重试、保留备份。
* [ ] 写保护 Hook 数据驱动；锁回在失败路径下仍执行；锁回失败弹醒目警告并给重锁命令。
* [ ] 密码用 `-P` 传入但**不落明文日志/预览**（按 argv 位置脱敏）；凭据经 OS 密钥链加密持久化。
* [ ] 离线 bin：可导入→解析三区字段→编辑→重建 bin（修正 checksum）→导出/整块写回。
* [ ] 批量：CSV/模板导入→队列调度→逐机备份/写/校验→记录成败→失败重试。
* [ ] 每次写操作落本地 DB 审计（主机/profile/字段/时间/结果/备份路径）。

## Definition of Done (team quality bar)

* Tests added/updated（命令构造、profile 选择、校验逻辑是重点单测对象）。
* Lint / typecheck / CI green。
* Docs/notes updated if behavior changes。
* Rollout/rollback considered（FRU 写入是高风险操作，备份/回退是核心需求）。
* **代码注释、提交说明、开发者文档用中文**（已确认）。
* **前端界面经 `/frontend-design` 技能产出设计后再实现**（已确认）。

## Out of Scope (explicit)

* **不重新实现 IPMI 协议**：一律通过 `ipmitool` CLI，不引入纯协议库。
* **不做 profile 自动检测**：profile 由用户手动选择（后续可加自动推断为增强）。
* **不做远程/云端服务**：纯本地桌面工具，凭据与审计 DB 均留在本机，不上传。
* **FRU 以外的 BMC 管理**（电源控制、传感器、固件升级、SOL 等）不在范围。
* **读回不一致不自动重写**、**不提供自动回滚**（保留备份供人工 `fru write` 恢复）。
* 批量刷写的高级调度（并发度调优、跨网段发现、定时任务）暂不做，MVP 为顺序/有限并发队列。

## Technical Notes

* 源文档：`docs/REQUIREMENTS.md`（FRU 命令/profile 完整清单）。
* 关键安全点：FRU 写是高风险、可能不可逆的操作；密码会出现在命令行参数中（进程列表泄露风险，
  需注意不落日志、不拼 shell）。
* `must_run_on_failure=true` 的锁回 Hook 是正确性关键路径。

## Technical Approach

* **桌面框架：Tauri 2.x**（Rust 核心 + React + TypeScript 前端）（已确认）。
  * Rust 侧承担 backend 逻辑层：ipmitool 进程编排、SafeWrite 闭环、profile 适配、Redfish HTTP、
    凭据/密钥链、本地 DB（批量任务队列与逐机结果）；通过 Tauri IPC command 暴露给前端。
  * React/TS 侧承担 frontend：连接面板、FRU 字段表单、命令预演确认、批量队列与状态视图。
    前端框架确定为 **React + TypeScript**（已确认）。
    * 前端 UI/UX 设计走 **`/frontend-design` 技能**（已确认）——在实现前端界面前先用该技能产出
      设计，再据此落地组件。**设计方向已选定：C「暖纸档案」**（墨绿 `#3f6b50` + 暖米白纸张 +
      Fraunces 衬线标题 + JetBrains Mono 等宽 + 封蜡红危险）。原型见
      `docs/design/C-warm-archive.html`，落地说明见 `docs/design/README-选定方向C.md`；
      落地时映射到 Ant Design ConfigProvider theme token + 自定义 CSS，亮/暗可切换。
  * 本地持久化（审计日志 + 批量任务队列）用 **SQLite**（Rust 侧 sqlx/SeaORM）（已确认）。
  * **代码注释与文档一律用中文**（已确认）——Rust 与 TS 的注释、提交说明、面向开发者的文档均用
    中文。注：仓库现有 spec 脚手架声明文档用英文，本任务以用户要求的中文为准，spec bootstrap 时
    一并改为中文约定。
  * 这一边界与仓库 `.trellis/spec/{backend,frontend}/` 的拆分天然对应。
* **ipmitool 调用：argv 数组传参，禁用 shell**（`std::process::Command::args`）。密码用
  `-P` 传入（用户明确选择，不用 `-E`）；密码在日志与命令预演中按 argv 位置脱敏成 `********`。
  已知 `-P` 会使密码进入 OS 进程列表，属已接受的取舍。
* **Profile 选择：纯手动**（已确认）。用户连接时从下拉手动选择 BMC profile，工具不自动推断。
  理由：选错 profile = 用错写命令/Hook = 高危，手动选最可控、实现最简单。每个 profile 仍是
  **数据驱动声明**（命令集 + Hook 列表 + 默认 cipher），便于后续扩展新厂商。
* **ipmitool 依赖：混合解析**（已确认）。启动时 `ipmitool -V` 探测；解析优先级
  **用户配置路径 → 内置 sidecar → PATH 回退**，并在 UI 显示检测到的版本。缺失时给可操作提示
  （而非崩溃）。打包内置 sidecar 需遵守 ipmitool 的 GPL 分发条款，Windows 构建的
  `lanplus`/`fru` 行为需早期验证。
* **SafeWrite 原语**：备份(`fru read`→保留时间戳 bin) → 预演确认(脱敏) → pre-hook 解锁 →
  写入 → 读回校验(字段 `fru print` + 字节 `fru read`) → post-hook 锁回(数据驱动、
  `must_run_on_failure` 走 Rust `Drop`/`scopeguard` 保证执行)。备份永不自动删除；备份失败则中止。
* **前端 UI 方案（已确认）**：用 **Ant Design** 组件库 + 桌面规范布局（`Layout.Sider` 折叠侧栏 +
  `Menu` 导航 + 内容区），风格克制规整、信息密度高，**按功能类型分页**。危险操作用 antd 既有语义
  （`danger` 按钮 + `Modal.confirm` + `Alert type=error`），不自造花哨特效。文案中文。
  * **侧栏页面（信息架构，7 页）**：
    1. **连接管理** —— 两列布局：左列连接表单（host/user/password/cipher/FRU ID + 手动选
       profile + 测试连接 `mc info`），右列**最近连接**（最新 5–10 条，点击回填）。ipmitool 探测
       状态在此页或顶栏显示。当前连接为跨页全局态（Zustand），供 FRU 读写/批量复用；密码不进
       前端 store。
    2. **FRU 读写** —— 单机核心闭环：顶部**槽位下拉**（`fru print` 列出 fru_id）→ 读取 →
       三区（机箱/主板/产品）以**两列卡片**展示、**所有字段都显示（含空值/未写入字段）**、输入框
       直接可编（dirty 派生标识）→ 命令预演确认 → 写入 → 结果（成功/读回不一致/锁回失败三态）。
       依赖已选连接。
       * 空字段写入限制：标准 `fru edit field` 只能改已存在非空字段；空字段需整块写或华为 OEM
         raw。UI 显示空字段但标注其写入方式约束，避免误导。
    3. **Profile 管理** —— 增删/编辑自定义 profile，配置其 Hook（解锁/锁回写保护）。**内置 6 个
       profile 只读**，可克隆为自定义后编辑；用户只能改/删自建的。Hook 编辑器按接口类型切换表单：
       **IPMI raw**（raw 字节序列）/ **Redfish**（URL/方法/头/ETag-If-Match/自签证书开关）；每个
       Hook 带 phase（pre/post）与 `must_run_on_failure` 标志。
    4. **离线 bin 编辑**（PR4）　5. **批量刷写**（PR5）　6. **历史审计**（PR3）　7. **设置**
       （ipmitool 路径 / 凭据 / **升级检测** / 全局选项；PR3 起逐步充实）。
  * **PR2 实现「连接管理」「FRU 读写」「Profile 管理」三页**（含 IPMI + Redfish 两种 Hook），
    其余页留占位路由。

## Decision (ADR-lite)

**Context**：全新跨平台桌面工具，需安全编排大量 `ipmitool`/`raw` 命令、自签证书 Redfish、
bin 读写、OS 密钥链、批量队列；仓库 spec 已按 backend/frontend 拆分，暗示 web-UI + 逻辑核架构。

**Decision**：选用 **Tauri 2.x（Rust + React/TS）**。理由：argv 数组 spawn 对高危 raw 命令最安全、
reqwest 处理自签证书/ETag 干净、包体最小、原生 OS 密钥链、IPC 边界 1:1 对应仓库 spec 拆分。

**Consequences**：
* 收益：最小分发体积、端到端类型安全、最强的注入防护。
* 代价/风险：Rust 学习曲线；Linux 端 WebKitGTK 跨发行版渲染差异需在三平台早期联测。
* 退路：若 Rust 投入受阻，可退 Electron（满足全部硬需求，代价是包体与渲染进程加固）。

## Implementation Plan (small PRs)

> 约定：所有代码注释/提交说明/开发者文档用**中文**；每个含前端界面的 PR 在编码前先用
> **`/frontend-design`** 产出该界面的设计稿，再据此实现组件。

* **PR1 脚手架**：Tauri 2.x + React/TS 工程骨架；Rust ipmitool 执行器（argv 数组 + `-P` 传密码，
  禁 shell；密码按 argv 位置脱敏）；`ipmitool -V` 探测 + 混合路径解析；profile 数据模型
  （命令集/Hook/cipher 声明）；单测覆盖命令构造与 profile 选择。【已完成】
* **PR2 SafeWrite 闭环 + BMC 适配**【已完成】（含 PR2a 后端 + PR2b 前端，交互打磨多轮）：
  * 前端（C「暖纸档案」方向，antd 6）：桌面三段外壳 + **四域分组侧栏**（单机操作/批量/数据/系统，
    共 8 页）；PR2b 实现连接管理、FRU 读写、**BMC 适配**（原 Profile 管理改名）、设置（横向 Tabs：
    ipmitool/凭据/升级/关于·帮助）四页，其余占位（含新增「备份/恢复」）。
    - 连接管理：两列（连接表单 + 最近连接点击回填）。
    - FRU 读写：槽位下拉 + 三区全字段（含空值）可编 + dirty 派生；**三合一向导**（预演→执行→
      结果，单 Modal，命令脱敏、逐步状态、三态结果）。
    - BMC 适配：**内置部分可编辑**（Hook/cipher/名称可改、字段写方式锁定、可恢复默认）+ 自定义
      增删改克隆；Hook 编辑器 IPMI raw / Redfish 切换 + **applies_to_fru 适用槽位**。
    - 全局态 Zustand（密码不入 store）；IPC 经 api/ + zod 校验。
  * 后端：
    - profile 可持久化模型（内置 override + 自定义，JSON 存；PR3 并入 SQLite）。**内置部分可编辑**
      （字段写方式锁定、reset_to_default 恢复默认）。**删掉 generic，内置剩 5 个**；`huawei-ibmc`
      改 id 为 `ibmc`、显示名 iBMC。
    - Hook 模型：phase + must_run_on_failure + **applies_to_fru（按 fru_id 过滤）** + action
      （IpmiRaw / Redfish）。修正 HuaKun §1.6：主板(0) Redfish、BMC板(1) GPIO。
    - SafeWrite 闭环：备份(失败即止)→预演(脱敏)→pre-hook→写(标准/华为OEM raw)→读回校验(不一致
      不重试)→post-hook 锁回（scopeguard 保证）；锁回失败独立上报脱敏重锁命令。
    - Redfish hook（reqwest）：**action_url(POST) + etag_url(GET 取 ETag 的资源)** 拆分，自签开关；
      带 Oem 的 action 端点不能直接 GET 取 ETag。run_ipmi_hook 遇 Redfish 显式报错（待真机串联）。
    - IPC：detect_ipmitool / list/add/update/reset/delete/clone_profile / build_write_plan。
  * 单测 41 个（命令构造、profile 持久化与内置可编辑/恢复默认、HuaKun 按 fru 分流、SafeWrite
    备份失败中止/写失败锁回/锁回失败/读回不一致、脱敏全覆盖）；fmt/clippy/test 全绿；前端
    typecheck/lint/build 全绿。
  * **留待后续**：SafeWrite execute 尚未接 IPC（前端向导执行步为模拟）；Redfish hook 未接入
    execute 主编排；字节级读回校验（目前字段级）；ipmitool 真实 executor 串联。
* **PR3 凭据 + 审计**【已完成】（PR3a 后端 + PR3b 前端）：
  * 后端：keyring 3.6.3 凭据（host+user 为 key，三平台 native）；sqlx 0.8 + SQLite(bundled)
    审计库（write_audit 表，同步 API 经专用 tokio runtime 桥接，运行时 query 非宏）；
    **SafeWrite execute 接真实 ipmitool**（ProcessExecutor），执行后落审计（锁回失败优先级最高）；
    新增 execute_safe_write / save·delete·has_credential / list_audit IPC。审计/凭据失败降级不阻断。
  * 前端：历史审计页（Table 接 list_audit）；设置页凭据 tab（接 has/delete_credential，最近连接
    驱动）；FRU 写入向导执行步接 execute_safe_write（真实结果驱动三态，resultKind 归一）；连接
    成功 save_credential 存密钥链。api/types 加 AuditRecord/SafeWriteResult zod。
  * 顺带收掉 PR2 遗留：execute 已接真实 IPC（前端不再模拟）。45 单测；前后端检查全绿。
  * **留待**：真机写入成功路径联调（本机无 ipmitool/BMC）；字节级读回校验；ts 严格日历；
    备份/恢复页仍占位（备份文件已由 SafeWrite 产出，集中管理 UI 待做）。
* **PR4 离线 bin**【已完成】（PR4a 后端 + PR4b 前端）：
  * 后端 core/fru_binary：IPMI FRU 二进制编解码（Common Header + 三区 + Internal Use/MultiRecord
    不透明保留）；checksum/8字节对齐/0xC1 哨兵/type-length；按 (section,index) get/set；核心往返
    不变量 decode(encode(x))==x。IPC decode_fru_bin / encode_fru_bin（DTO 桥接）。
  * 前端 features/bin：tauri-plugin-dialog/fs 选文件/读写；导入→解析三区字段→编辑（复用 dirty/
    原值对比）→导出（重算 checksum）。
  * 56 单测（其中 11 个 fru_binary）；前后端检查全绿。
  * **留待**：整块写回 BMC（走 SafeWrite fru write 路径，需已连接 + 真机）；dialog/fs 真实文件
    读写待 tauri dev 验；6-bit/BCD 字段仅解码不写出（写出统一 ASCII，符合工具惯例）。
* **PR5 批量刷写**【已完成】（PR5a 后端 + PR5b 前端）：
  * 后端 core/batch：CSV 解析（host/user/password/profile/fru_id + c1/b2/p4 字段列，映射 §1.3）；
    run_batch 有限并发（thread::scope + 原子分发，并发上限）逐机 SafeWrite + 进度回调；
    failed_indices 筛重试。IPC parse_batch_csv（脱敏预览）/ execute_batch（并发 + 审计串行加锁 +
    batch://progress 事件）。**CSV 内联明文密码（用户知情确认的红线例外）：仅内存逐机取用，
    绝不进审计/日志/事件/预览，前端密码列脱敏 + 用后删文件警示。**
  * 前端 features/batch：导入 CSV → 脱敏预览表（含明文警示）→ 并发度可选 + 实时进度事件 + 逐机
    结局/失败汇总/detail 展开。
  * 66 单测（含并发峰值≤上限、失败收集、进度回调、密码不入摘要）；前后端检查全绿。
  * **留待**：批量逐机真实写入待真机联调（CSV→预览→进度链路本机可验）；batch_job/batch_item
    跨会话持久化表后续（当前实时事件 + 复用 write_audit）。

> **MVP 三大能力至此全部落地**：单机实时读写闭环（PR2）、离线 bin 编辑（PR4）、批量刷写（PR5），
> 外加凭据 + 审计（PR3）。剩 PR6 收尾（打包 + 三平台联测）。

* **PR6 收尾**【本机可做部分已完成】：正式图标（源图 + tauri icon 全套，替换 1×1 占位）；
  tauri.conf bundle 配置完善（publisher/copyright/category/描述/全套图标）；README；
  docs/ipmitool-sidecar-gpl.md（解析顺序/sidecar 接入/GPL 合规）；**Windows 本地 tauri build
  验证通过（产出 MSI 6.1M + NSIS 4.4M，带正式图标）**。
  * **待目标平台/真机**（本机无法完成）：macOS/Linux 实际打包（需对应 OS 或 CI 矩阵）；真机 BMC +
    ipmitool 端到端联调（读/写/校验/Hook 锁回/批量逐机）；Linux WebKitGTK 跨发行版联测；
    若打包 sidecar：各平台 ipmitool 二进制随附 + GPL 源码义务。

## Research References

* [`research/desktop-framework.md`](research/desktop-framework.md) —— 桌面框架对比；推荐
  **Tauri 2.x（Rust 核 + React/TS）**，Electron 为快速落地的退路，Wails 为折中；WPF/MAUI 不满足
  Linux，Qt/Flutter 与仓库 web-frontend 脚手架冲突。
* [`research/ipmitool-integration.md`](research/ipmitool-integration.md) —— ipmitool 安全集成：
  argv 数组传参（禁 shell）、`-E`/IPMI_PASSWORD 避免 `-P` 进程列表泄露、预演脱敏、备份→写→读回
  校验闭环、数据驱动的 `must_run_on_failure` 锁回 Hook、`-V` 探测、`fru print` 防御式解析。
