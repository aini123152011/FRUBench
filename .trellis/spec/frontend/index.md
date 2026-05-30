# 前端开发规范（FRUBench / React + TypeScript）

> FRUBench 前端 = Tauri 应用的 web 侧（`src/`），通过 Tauri IPC 调用 Rust 后端
> （见 [`../backend/`](../backend/index.md)）。桌面三段外壳 + 四域侧栏，详见
> [架构与关键模式](./architecture.md)。

> 技术栈：Tauri 2.x + React 19 + TypeScript + **Ant Design 6** + Zustand + zod。PR2b 已落地
> 连接管理/FRU 读写/BMC 适配/设置四页，下列规范多数已有真实代码支撑。**前端界面实现前先用
> `/frontend-design` 出设计。**

---

## 规范索引

| 规范 | 说明 |
|------|------|
| [架构与关键模式](./architecture.md) | **桌面外壳/四域 IA/C 主题/三合一向导/dirty 派生/Hook 编辑器** |
| [目录结构](./directory-structure.md) | 按 feature 分目录，IPC 集中在 api/ |
| [组件规范](./component-guidelines.md) | 函数组件、危险操作 UI、命令预演确认、可访问性 |
| [Hook 规范](./hook-guidelines.md) | 自定义 hook、数据获取、写操作不自动重试 |
| [状态管理](./state-management.md) | Zustand 全局/局部、密码不入前端 store |
| [类型安全](./type-safety.md) | 严格模式、IPC 契约 zod 校验、判别联合 |
| [质量规范](./quality-guidelines.md) | 必守/禁用模式、测试重点、提交前检查 |

跨层思考见 [`../guides/index.md`](../guides/index.md)。

---

## 开发前检查清单（Pre-Development Checklist）

写前端代码前过一遍：

1. 这是哪个 feature？局部的就放 feature 目录，复用的才上提到 components/hooks/types。
2. 要调后端吗？→ 经 `api/` 封装 + hook，组件不直接 `invoke`；返回值 zod 校验。
3. 是危险写流程吗？→ 必须命令预演（脱敏）+ 显式确认；读回不一致/锁回失败要醒目区分。
4. 这是新界面吗？→ **先用 `/frontend-design` 出设计**再写组件。
5. 状态属于哪类（服务端/全局/局部）？用对应工具，不混。

---

## 质量检查（Quality Check）

提交前：

```bash
npm run typecheck
npm run lint
npm run build
```

（PR2b 尚未引入前端测试框架；如后续加 vitest + RTL，补 `npm test`。）
并对照 [质量规范的评审清单](./quality-guidelines.md#代码评审清单)。注释与文案一律**中文**。
