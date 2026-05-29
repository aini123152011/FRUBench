# Hook 规范（前端 / React）

> 数据获取、IPC 调用、有状态逻辑都收进自定义 hook，组件保持纯渲染。

> 说明：全新工程，以下为团队约定。PR 落地后用 `trellis-update-spec` 回填真实示例。

---

## 自定义 hook 模式

- 一个 hook 一件事，封装一段可复用的有状态逻辑或一次 IPC 交互。
- hook 内部调用 `api/` 封装，不直接 `invoke`。
- 返回值结构清晰：`{ data, error, isLoading, ... }` 或明确的动作函数。

---

## 数据获取

- 服务端/后端状态用 **TanStack Query（React Query）** 管理：缓存、加载态、失败重试由它统一处理。
- query key 带关键参数（host、fru_id），保证不同主机/槽位的数据互不串。
- **写操作（mutation）不配置自动重试**——高危写失败必须由用户决定，符合"读回不一致不自动重试"。

```ts
export function useFruRead(host: string, fruId: number) {
  return useQuery({
    queryKey: ["fru", host, fruId],
    queryFn: () => api.fru.read(host, fruId),
  });
}
```

---

## 命名约定

- 一律 `use` 前缀 + 动词/名词短语：`useFruRead`、`useSafeWrite`、`useBatchQueue`、
  `useIpmitoolVersion`。
- 文件名与 hook 同名（`useFruRead.ts`）。

---

## 常见错误

- ❌ 在组件里写数据获取逻辑（应进 hook）。
- ❌ 给写操作 mutation 配 `retry`（违背不自动重试的安全约定）。
- ❌ 违反 hook 规则（条件调用 hook）。
- ❌ query key 漏带 host/fru_id 导致多主机数据缓存串台。
