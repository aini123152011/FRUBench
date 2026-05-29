# 目录结构（前端 / React + TypeScript）

> FRUBench 前端 = Tauri 应用的 web 侧（`src/`），通过 Tauri IPC 调用 Rust 后端。界面分四大区：
> 连接面板、FRU 字段编辑、命令预演确认、批量队列。

> 说明：全新工程，以下为团队约定与计划布局。前端界面实现前先用 `/frontend-design` 出设计；PR 落地
> 后用 `trellis-update-spec` 回填真实示例。

---

## 计划目录布局

```
src/
├── main.tsx              # React 入口
├── App.tsx               # 路由/总布局
├── api/                  # Tauri IPC 封装（invoke 包装 + 类型）
│   ├── connection.ts
│   ├── fru.ts
│   ├── binFile.ts
│   └── batch.ts
├── features/             # 按业务功能分目录（非按文件类型）
│   ├── connection/       # 连接面板：组件 + hook + 局部类型
│   ├── fru-editor/       # FRU 字段编辑 + 命令预演确认
│   ├── bin-file/         # 离线 bin 导入/编辑/导出
│   └── batch/            # 批量队列与逐机状态
├── components/           # 跨功能复用的通用组件（按钮、表格、对话框）
├── hooks/                # 跨功能复用 hook
├── types/                # 跨功能共享类型（与后端 IPC 契约对应）
└── lib/                  # 纯工具函数
```

---

## 模块组织约定

- **按功能（feature）分目录**，不按文件类型铺平。一个 feature 内自带它的组件、hook、局部类型。
- 只有被 2+ feature 复用的才上提到 `components/` `hooks/` `types/` `lib/`。
- **IPC 调用集中在 `api/`**，feature 通过 `api/` 调后端，不在组件里直接 `invoke`。

---

## 命名约定

- 组件文件 `PascalCase.tsx`（`ConnectionPanel.tsx`）。
- hook 文件 `camelCase.ts` 且以 `use` 开头（`useFruRead.ts`）。
- 类型/工具文件 `camelCase.ts`。
- 目录 `kebab-case`（`fru-editor`）。

---

## 示例（待回填）

PR2 落地后链接 `features/fru-editor/` 作为"feature 自包含 + 经 api/ 调后端"的范例。
