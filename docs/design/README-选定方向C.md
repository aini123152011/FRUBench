# FRUBench 界面设计 · 选定方向 C「暖纸档案」

> 设计方向经三套对比后选定 **C · 暖纸档案**。原型：[C-warm-archive.html](./C-warm-archive.html)
> （浏览器直接打开，侧栏可点击切换页面；FRU 读写页底部有结果态切换条）。
> demo 为纯 HTML/CSS，落地时映射到 Ant Design + React。

## 设计语言

- **气质**：柔和、专业、人文，像实验室记录本 / 郑重的档案登记，弱化高危工具的冷硬感。
- **亮/暗**：亮色暖调（落地时另配暗色）。
- **配色**：
  - 底色：暖米白纸张 `#ece5d8`（背景）/ `#faf6ee`（面板）/ `#fffdf8`（卡片）
  - 强调：墨绿 `#3f6b50`（主）/ `#5a8a6c`
  - 危险：封蜡红 `#9c3424`（seal）/ `#a83a2c`（danger）
  - 文字：`#33302a` / `#6f6657` / `#a89c87`；线 `#ddd3c0`
- **字体**：标题 Fraunces（衬线）、正文 Newsreader（衬线）、命令/数据/ID JetBrains Mono（等宽）。
- **质感**：纸张层次柔阴影、圆润卡片（≈11px 圆角）、墨绿应用栏、衬线大标题。

## 覆盖页面

三段式桌面外壳（应用栏 / 侧栏 7 项导航 / 底部常驻状态栏）：

1. **连接管理**：两列（连接表单 host/user/password/cipher/FRU ID/profile 下拉 + 测试连接 +
   连接状态 + 本机 ipmitool 版本｜右列最近连接列表点击回填）。
2. **FRU 读写**：槽位下拉 + 读取 + 预演写入；机箱/主板/产品三区两列字段卡，全字段含空值显示、
   可编、改动标识 + 原值对比、空字段标「需整块写」；命令预演 Modal（备份→解锁→写→校验→锁回，
   密码脱敏 ********）；三态结果（成功 / 读回不一致 / 锁回失败带重锁命令）。
3. **Profile 管理**：列表（6 内置只读🔒 + 自定义可增删改）；编辑抽屉含 Hook 列表编辑器，
   每个 Hook 有 Pre/Post 阶段、must_run_on_failure 开关、IPMI raw / Redfish 两种接口表单切换。
4-7. 离线 bin（PR4）/ 批量刷写（PR5）/ 历史审计（PR3）/ 设置（PR3）占位。

## 落地约定

- 映射到 Ant Design：ConfigProvider theme token（`colorPrimary=#3f6b50`、暖色 `colorBgLayout`、
  `borderRadius≈10` 等）+ 自定义 CSS 还原纸张质感与衬线标题；亮/暗主题可切换。
- 文案中文；命令/十六进制/序列号用等宽字体。
- 危险操作文字+图标+颜色三通道（danger 按钮 / Modal.confirm / Alert error）。
- 命令文本与脱敏由后端 IPC 生成，前端只渲染。
