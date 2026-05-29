# 质量规范（前端 / React + TypeScript）

> 说明：全新工程，以下为团队约定。PR 落地后用 `trellis-update-spec` 回填真实示例与命令。

---

## 必须遵守的模式

- 函数组件 + hooks；IPC 调用经 `api/` 封装；后端数据经 zod 校验后入状态。
- 危险写流程的 UI 必须：命令预演（脱敏）→ 显式确认 → 执行；读回不一致/锁回失败有醒目区分。
- 前端**界面实现前先用 `/frontend-design` 出设计**（团队要求）。

---

## 禁用模式

- ❌ 组件内直接 `invoke`（绕过 api 层）。
- ❌ `any` / 无依据 `as` 断言 / 未说明的 `@ts-ignore`。
- ❌ 写操作 mutation 配自动重试。
- ❌ 前端长期持有明文密码。
- ❌ 用颜色单独传达危险状态。
- ❌ 英文注释/文案（本项目要求中文）。

---

## 测试要求

- 组件用 React Testing Library 测**行为**（不是实现细节）：重点测危险流程——预演展示正确、未确认
  不触发写、不一致/锁回失败的提示正确渲染。
- hook 逻辑（如改动判定、批量状态推进）单测。
- IPC 边界的 zod 校验有针对畸形输入的测试。

---

## 提交前检查

```bash
npm run lint       # eslint
npm run typecheck  # tsc --noEmit
npm test           # 组件/hook 测试
```

全绿才可提交。

---

## 代码评审清单

- [ ] IPC 调用经 api/ 且 zod 校验？
- [ ] 危险写有预演+确认，不一致/锁回失败有醒目提示？
- [ ] 无 `any`/裸 `as`/无理由 `@ts-ignore`？
- [ ] 写 mutation 没配自动重试？
- [ ] 前端界面是否先经 `/frontend-design`？
- [ ] 注释/文案为中文？
