# 数据库规范（后端 / SQLite + sqlx）

> 本地 SQLite 承载**写操作审计日志**（高危不可逆操作的追溯）；后续批量刷写任务队列也将入库。
> 不存任何明文密码。

> PR3a 已落地审计库（`src-tauri/src/infra/db.rs`）。下列为真实实现；批量任务表为 PR5 计划。

---

## 选型与真实实现（PR3a）

- 嵌入式 SQLite，访问层 **sqlx 0.8**（`runtime-tokio` + `sqlite`，**bundled** sqlite 免系统依赖）。
- DB 文件在用户数据目录：`<data_dir>/frubench/audit.db`（`AuditDb::open_default()`），不入 git。
- **同步对外 API**：sqlx 是异步的，但审计调用发生在同步的命令/SafeWrite 流程里。`db.rs` 用一个
  **专用 current-thread tokio 运行时**（`OnceLock<Runtime>`）`block_on` 桥接，对外暴露同步的
  `open`/`append`/`recent`。审计不在热路径，单线程运行时足够。
- 连接 URL：`sqlite://<path>?mode=rwc`（Windows 路径反斜杠转 `/`）；内存库 `sqlite::memory:`（单测用）。

> **Convention：用运行时 `sqlx::query()` 而非编译期 `query!` 宏。** 原因：`query!` 宏需要编译期
> 连到一个真实 DB（`DATABASE_URL` 或离线缓存），给 CI/新克隆带来额外门槛。审计 SQL 简单、固定，
> 运行时 `query().bind()` 足够且零构建依赖。**仍坚持参数化绑定（`?`），绝不拼 SQL 字符串。**

---

## 建表（真实）

`init_schema` 在 `open` 时执行 `CREATE TABLE IF NOT EXISTS`（审计表单一、演进少，暂不引 migrations
目录；若将来表结构频繁演进，再迁移到 sqlx `migrate!` + `migrations/*.sql`）。

```sql
CREATE TABLE IF NOT EXISTS write_audit (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts          TEXT NOT NULL,    -- 时间戳（见下，非严格日历）
    host        TEXT NOT NULL,
    profile     TEXT NOT NULL,
    fru_id      INTEGER NOT NULL,
    changed     TEXT NOT NULL,    -- JSON：[{"section","index","new"}]
    backup_path TEXT NOT NULL,
    result      TEXT NOT NULL,    -- success / verify_mismatch / write_failed / lockback_failed
    detail      TEXT              -- 失败详情（已脱敏）
);
```

- `result` 由 `commands::execute_safe_write` 据 `SafeWriteResult` 归类，**锁回失败优先级最高**
  （覆盖其它结果标记）。
- `ts` 当前是 `epNNNT HH:MM:SSZ` 的简化 UTC 戳（避免引 chrono），仅用于排序/显示；若需严格日历
  再引时间库。
- `changed` 只记字段 section/index/新值（序列号/料号等非敏感）；**绝不记密码**。

批量任务表（`batch_job` / `batch_item`）为 **PR5 计划**，届时落地：job 状态 + 逐机 item 状态 +
`audit_id` 外键关联审计；批量逐机更新放事务。

---

## 红线 / 常见错误

- ❌ **审计表存密码**——只记 host/profile/字段改动；凭据走 OS 密钥链（见 `infra/credentials.rs`）。
- ❌ 字符串拼 SQL（注入风险）——一律 `query().bind()`。
- ❌ 把 DB 文件提交进 git。
- ❌ 审计写失败阻断主写操作——审计失败只 `warn` 降级，不影响 SafeWrite 结果返回。
