---
name: frontend-use-antd-desktop-layout
description: 前端用 Ant Design + 桌面规范布局，克制不花哨，按功能类型分页
metadata: 
  node_type: memory
  type: feedback
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

FRUBench 前端用 **Ant Design** 组件库，走**桌面应用规范布局**（侧栏导航 Layout.Sider + Menu
+ 内容区），风格**克制、规整、信息密度高**，**按功能类型划分页面**。

**Why:** 用户（liuhailong）2026-05-29 反馈第一版 `/frontend-design` 原型（"工业任务控制台"：
扫描线叠层、脉冲动画、磷光色、红黄斜纹告警）**过度花哨**。工程师日常用的运维生产力工具应规整、
可预测、用成熟组件库（表单/表格/对话框/校验/可访问性开箱即用），而非装饰性视觉。

**How to apply:** 后续所有前端 PR 用 antd 组件实现；整体 Layout.Sider + Menu 多页面，按功能分页
（单机操作 / 离线 bin / 批量刷写 / 历史审计 / 设置 等）；避免自定义花哨动画与磷光样式。
危险操作仍要醒目（antd 的 danger 按钮 + Modal.confirm + Alert error），但用框架既有语义而非
自造特效。仍遵守 [[frontend-design-skill-for-ui]]（界面前先出设计）与中文文案。
作废之前的 docs/design/frubench-prototype.html 工业控制台原型。

**桌面应用质感（2026-05-29 二次反馈）：** 不能完全像 web 中后台，要有桌面原生应用的气质，但
仍在 antd 规整骨架上、保持克制（不是回到花哨）。具体：
- **系统标题栏 + 应用栏**（已确认）：保留 Tauri 系统原生标题栏（decorations:true，跨平台零风险），
  应用内部加一条自己的应用栏（品牌 + 全局操作）。不做无边框自绘标题栏。
- **亮/暗主题可切换**（已确认）：用 antd ConfigProvider + theme.defaultAlgorithm / darkAlgorithm，
  提供切换。
- 三段式层次（应用栏 / 侧栏 / 内容区 + 底部常驻**状态栏**：连接状态/ipmitool 版本/当前主机）。
- 桌面化密度：紧凑工具栏、内容贴边、少留白；克制的层次底色、细边框、原生感圆角，而非纯平网页风。

**设计探索方式（2026-05-29 三次反馈，重要）：** 用户连续几版都觉得"和之前没什么变化"——
根因是我自我设限（怕花哨→缩回标准 antd → 又嫌太像网页，来回摇摆）。用户明确要求：
- **重新走 /frontend-design 的完整创作流程**，放开探索，不要一上来就缩进 antd 的安全区。
- **demo 阶段先用纯 HTML/CSS 输出**（不必绑定 antd），把所有页面都画出来；落地实现时再把选定
  方向映射到 Ant Design 组件。
- **一次产出多套风格迥异的方向**供用户挑选，而不是只给一版。
- 选定方向后，落地仍遵循前述 antd + 桌面外壳 + 亮暗 + 中文 + 危险操作语义等约束。
作废之前所有 docs/design 下的原型（工业控制台版、几版 antd 版），重新探索。

**已选定方向：C · 暖纸档案（2026-05-29 确认）。** 留存原型
`docs/design/C-warm-archive.html`，对比说明 `docs/design/README-三套方向对比.md`。落选的 A（蓝图
精密仪器）、B（石墨终端）已删除。C 的设计语言：
- **亮色暖调**：暖米白纸张底（#ece5d8 / #faf6ee）、墨绿强调（#3f6b50）、封蜡红危险（#9c3424）。
- **字体**：标题 Fraunces 衬线、正文 Newsreader 衬线、命令/数据 JetBrains Mono 等宽。
- **质感**：纸张层次柔阴影、圆润卡片（11px 圆角）、墨绿应用栏、衬线大标题、温暖可信赖。
- 三段桌面外壳（应用栏/侧栏/底部状态栏）；危险操作 danger 按钮 + 醒目告警 + 重锁命令；密码脱敏。
落地时把这套视觉令牌映射到 Ant Design 的 ConfigProvider theme token（colorPrimary=#3f6b50 等）+
自定义 CSS，亮/暗主题中暗色另配。



