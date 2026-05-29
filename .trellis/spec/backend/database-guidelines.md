# 数据库规范（后端 / SQLite + sqlx）

> 本地 SQLite 承载两类数据：**写操作审计日志**（高危不可逆操作的追溯）与**批量刷写任务队列**
> （逐机状态/结果）。不存任何明文密码。

> 说明：全新工程，以下为团队约定与计划表结构。PR1/PR3 后用 `trellis-update-spec` 回填真实迁移与
> 查询示例。

---

## 选型

- 嵌入式 SQLite，访问层用 **sqlx**（编译期校验 SQL，异步）。DB 文件放应用数据目录
  （Tauri `app_data_dir`），不入 git。
- 连接在 `infra/db.rs` 用连接池（`SqlitePool`）初始化，启动时跑迁移。

---

## 迁移

- 迁移文件放 `src-tauri/migrations/`，用 sqlx 的 `migrate!` 在启动时自动应用。
- 一次变更一个迁移文件，文件名带递增序号 + 简述，例：`0001_init_audit.sql`。
- 不手改已发布的迁移；改结构 = 加新迁移。

---

## 计划表结构

```sql
-- 写操作审计：每次 SafeWrite 一行
CREATE TABLE write_audit (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    ts           TEXT NOT NULL,          -- ISO8601
    host         TEXT NOT NULL,
    profile      TEXT NOT NULL,
    fru_id       INTEGER NOT NULL,
    changed      TEXT NOT NULL,          -- JSON：改了哪些字段 old→new
    backup_path  TEXT NOT NULL,          -- 备份 bin 路径（恢复用）
    result       TEXT NOT NULL,          -- success / verify_mismatch / write_failed / lockback_failed
    detail       TEXT                    -- 失败详情（已脱敏）
);

-- 批量刷写任务
CREATE TABLE batch_job (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    created   TEXT NOT NULL,
    name      TEXT NOT NULL,
    status    TEXT NOT NULL              -- queued / running / done / failed
);
CREATE TABLE batch_item (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id    INTEGER NOT NULL REFERENCES batch_job(id),
    host      TEXT NOT NULL,
    status    TEXT NOT NULL,             -- pending / backed_up / written / verified / failed
    attempts  INTEGER NOT NULL DEFAULT 0,
    audit_id  INTEGER REFERENCES write_audit(id)
);
```

---

## 查询模式

- 用 sqlx 的 `query!`/`query_as!` 宏（编译期校验列名/类型）。
- 参数化绑定（`?`），**绝不字符串拼 SQL**。
- 批量写入用事务（`pool.begin()`），逐机结果更新放同一事务边界内保证一致。

---

## 命名约定

- 表名/列名 `snake_case`，表名单数（`write_audit` 而非 `write_audits`）。
- 外键列 `<表>_id`；时间戳列统一 ISO8601 文本（SQLite 无原生时间类型）。

---

## 红线 / 常见错误

- ❌ **审计表存密码**——审计只记 host/profile/字段改动，凭据走密钥链（见 logging / 凭据规范）。
- ❌ 字符串拼 SQL（注入风险）。
- ❌ 批量逐机更新不放事务，中途崩溃导致状态不一致。
- ❌ 把 DB 文件提交进 git。
