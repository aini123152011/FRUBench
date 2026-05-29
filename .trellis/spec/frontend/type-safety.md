# 类型安全（前端 / TypeScript）

> FRUBench 前端与 Rust 后端通过 Tauri IPC 通信，**两端类型契约必须一致**：profile、字段、命令预演
> 步骤、批量结果。类型不一致会在高危写场景下酿成隐患。

> 说明：全新工程，以下为团队约定。PR 落地后用 `trellis-update-spec` 回填真实示例。

---

## 类型组织

- 与后端 IPC 契约对应的共享类型放 `src/types/`（`Profile`、`FruField`、`CommandStep`、
  `WriteResult`、`BatchItem` 等）。
- feature 局部类型放各自 feature 目录，不污染共享层。
- 启用 `tsconfig` 严格模式：`strict: true`、`noUncheckedIndexedAccess: true`。

---

## 运行时校验

- 来自后端 IPC 的数据在边界处用 **zod** 校验后再进入 UI 状态，避免后端契约漂移时静默出错。
- `api/` 封装里：`invoke` 返回 → zod parse → 返回强类型。校验失败抛出可读错误。

```ts
const WriteResult = z.object({
  result: z.enum(["success", "verify_mismatch", "write_failed", "lockback_failed"]),
  detail: z.string().optional(),
});
export type WriteResult = z.infer<typeof WriteResult>;
```

---

## 常见模式

- 用判别联合表达"成败 + 不同分支数据"（`result` 作判别字段），让 UI 必须穷尽处理
  `lockback_failed` 这类危险分支。
- 用 `as const` + `z.enum` 让 profile 列表等常量同时是类型与运行时值的单一来源。

---

## 禁用模式

- ❌ `any`（用 `unknown` + 校验）。
- ❌ 无依据的类型断言 `as Foo`（尤其对 IPC 返回值）—— 用 zod parse。
- ❌ `@ts-ignore` / `@ts-expect-error` 不写理由。
- ❌ 前后端各自维护一份不同步的字段定义。
