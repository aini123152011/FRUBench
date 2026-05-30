# 前端架构与关键模式（PR2b 落地）

> PR2b 落地后的真实前端架构（C「暖纸档案」方向）。源码：`src/app/`、`src/features/`、
> `src/stores/`、`src/theme.ts`、`src/global.css`。

---

## 技术栈（真实）

- React 19 + TypeScript（严格模式）+ Vite。
- **Ant Design 6**（`antd` + `@ant-design/icons`），中文 locale（`antd/locale/zh_CN`）。
- 全局态 **Zustand**（`src/stores/appStore.ts`）—— 不用 TanStack Query（PR2b 数据量小，
  按需 `useEffect` + `api/` 调用即可；如后续服务端态变复杂再引入）。
- IPC 边界校验 **zod**（`src/types/index.ts` 的 schema）。
- 无路由库：`App.tsx` 用 `useState(page)` 做简单状态路由（桌面应用页数固定，够用）。

> **注意**：antd 6 弃用 `bordered={false}` → Tag 用 `variant="filled"`、Card 用
> `variant="borderless"`；Divider 标题用 `titlePlacement`（非 `orientation`）。

---

## 桌面三段外壳（`src/app/AppLayout.tsx`）

不是铺满浏览器的 web 中后台，而是桌面应用骨架：

```
应用栏 appbar（46px，深色，品牌+版本+主题切换+设置）
├─ 侧栏（四域分组 Menu，可折叠；折叠宽度 80px——antd 折叠菜单标准，不能用 64）
└─ 内容区（content-head 标题 + content-scroll）
底部状态栏 statusbar（当前连接/连通/ipmitool/FRU·cipher）
```

- 保留系统原生标题栏（不做无边框自绘）。
- 亮/暗主题：`ConfigProvider` 切 `lightTheme`/`darkTheme`（`src/theme.ts`），主题态在 Zustand。

### Convention：四域信息架构（`src/app/navConfig.tsx`）

侧栏按功能域分组（antd Menu `type: 'group'`），共 8 页：

| 域 | 页面 |
|---|---|
| 单机操作 | 连接管理 / FRU 读写 |
| 批量 | 批量刷写(PR5) |
| 数据 | 离线 bin 编辑(PR4) / 备份·恢复(PR3) / 历史审计(PR3) |
| 系统 | BMC 适配（原 Profile 管理改名）/ 设置 |

设置页用横向 Tabs（ipmitool 路径 / 凭据管理 / 升级检测 / 关于·帮助），关于/帮助不单列菜单。

---

## C「暖纸档案」主题令牌（`src/theme.ts`）

- 主色墨绿 `#3f6b50`、危险封蜡红 `#9c3424`、暖米白纸张底；标题 Fraunces 衬线、命令/数据
  JetBrains Mono 等宽（`.mono` / `.serif-title`，`src/global.css`）。
- 亮/暗各一套 token，应用栏/侧栏底色按主题在 AppLayout 内联。

---

## Pattern：三合一写入向导（`src/features/fru/WriteWizard.tsx`）

**问题**：预演与结果割裂、执行过程不可见，对高危写不友好。

**方案**：单 Modal 内三阶段连贯——

1. **预演** `preview`：调后端 `build_write_plan` 取脱敏命令计划（antd Steps 展示），确认。
2. **执行** `running`：同 Modal 内每步实时跳 Steps status（wait/process/finish/error），
   执行中不可关闭。
3. **结果** `done`：顶部给终态 Alert（成功 / 读回不一致带对比 / 锁回失败带脱敏重锁命令可复制）。

- 复位用**父组件传 `key` 重挂载**（FruPage 每次打开自增 wizardKey），不在 effect 里手动 reset
  ——避免 `react-hooks/set-state-in-effect` 告警；effect 只做"与外部系统(IPC)同步"的拉取。
- **不要**在 FRU 页放"结果态切换条"之类演示脚手架，终态由真实写入结果驱动。

---

## Pattern：dirty 字段派生 + 全字段展示（`src/features/fru/`）

- FRU 字段**全部展示，含空值/未写入字段**（空字段标"需整块写"）。
- dirty = 当前值≠原值且非只读，用 `useMemo`/即时比较**派生**，不另存 state（`fruData.ts` 的
  `isDirty`/`isEmpty`）。

---

## Pattern：Hook 编辑器双形态（`src/features/profile/HookEditor.tsx`）

- IPMI raw / Redfish 切换不同表单；Redfish 表单是 **action_url + etag_url 两个 URL 字段**
  （对应后端拆分，见 [`../backend/profile-and-hooks.md`]），不是单 url。
- 含 phase（Pre/Post）、must_run_on_failure、**applies_to_fru**（所有槽位 / 指定 fru_id）。

---

## 状态与 IPC（已有规范的落实）

- 当前连接在 Zustand（非敏感字段）；**密码不进 store**，仅连接/写入时临时传入 IPC。
- 组件不直接 `invoke`，统一经 `src/api/index.ts`；返回值 **zod parse**（契约漂移即时暴露）。
