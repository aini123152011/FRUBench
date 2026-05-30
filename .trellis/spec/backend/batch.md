# 批量刷写契约（后端）

> PR5a/PR5b 落地。源码：`src-tauri/src/core/batch.rs`，IPC 在 `commands/mod.rs`，前端
> `src/features/batch/`。复用 SafeWrite 闭环（[Profile/Hook/SafeWrite 契约](./profile-and-hooks.md)）。

---

## CSV 格式

固定列（大小写不敏感）：`host, user, password, profile, fru_id`。
字段值列：列名形如 `c1` / `b2` / `p4`（section + index，映射 REQUIREMENTS §1.3）；空单元格 = 该机
不改该字段。

```csv
host,user,password,profile,fru_id,c1,p4,p5
10.0.0.1,admin,secret1,openbmc-ax,0,CN-001,PSN-001,ASSET-001
10.0.0.2,admin,secret2,openbmc-ax,0,CN-002,,ASSET-002
```

`parse_csv(text) -> Vec<BatchItem>`：缺固定列或 fru_id 非法 → `InvalidArgument`；空 host 行跳过。

---

## ⚠️ 安全：CSV 内联明文密码（红线例外）

> **这是 PRD"密码绝不落明文"红线的唯一例外，用户知情确认的批量场景。** 必须维持以下防护，
> 改动批量代码时不可削弱：

- 密码**仅在内存逐机执行时取用**（`run_one` 内构造 Connection），任务完成即随 BatchItem 释放。
- **绝不进** 日志 / 审计（write_audit 的 changed 只记字段，`audit_entry` 不含密码）/ 进度事件
  （ItemOutcome 无密码）/ 持久化。
- `parse_batch_csv` IPC 预览**只回 `has_password: bool`**，不回传密码明文。
- `BatchItem::masked_summary()` 不含密码（单测 `masked_summary_has_no_password` 守护）。
- 前端：密码列只显 `●●●●`；导入时醒目警示"执行后删除 CSV"。

---

## 有限并发编排

`run_batch(items, concurrency, run_one, on_progress) -> Vec<ItemOutcome>`：

- `std::thread::scope` + `AtomicUsize` 计数器分发任务；并发上限 = `min(concurrency, n)`。
- `run_one: Fn(&BatchItem)->(result, detail) + Sync`：真实实现内跑 SafeWrite execute；测试用 mock。
- `on_progress: Fn(&ItemOutcome) + Sync`：每台完成回调（线程安全）。
- 结果按 index 升序返回。`failed_indices(outcomes)` 筛非 success 项（供重试）。

> **Gotcha：审计写入必须串行化。** PR3 审计是 sqlx 单线程 runtime block_on，**不可并发 append**。
> `execute_batch` 用 `Mutex<()>` 守护每次 `db.append`，避免 runtime 争用。

---

## IPC

| command | 入参 | 返回 / 行为 |
|---|---|---|
| `parse_batch_csv` | text | `Vec<BatchPreviewRow>`（脱敏，只含 has_password 布尔） |
| `execute_batch` | csv_text, concurrency | `Vec<ItemOutcome>`；逐机走 SafeWrite + 串行审计；每台完成发 `batch://progress` 事件（脱敏 ItemOutcome） |

- `execute_batch` 解析 ipmitool 一次全批共用；预取各 profile（克隆，worker 不持锁）。
- 逐机结局归类同单机（`outcome_to_kind`，锁回失败优先级最高）。
- 前端经 `onBatchProgress` 监听 `batch://progress` 实时更新逐机状态。

---

## 常见错误

- ❌ 把密码写进审计/日志/事件/预览 —— 违反红线例外的防护，绝不允许。
- ❌ 并发 `db.append` 不加锁 —— sqlx 单线程 runtime 会争用/出错。
- ❌ worker 内持 `profiles`/`store` 锁跨执行 —— 预取克隆，避免锁竞争与死锁。
- ❌ 失败项自动重试 —— 与单机一致，读回不一致/锁回失败不自动重试，由人工决定。

> batch_job/batch_item 持久化表为**后续**（当前批量结果实时经事件 + 复用 write_audit；若需
> 跨会话查批次历史再落 batch 表，见 [数据库规范](./database-guidelines.md) 计划）。
