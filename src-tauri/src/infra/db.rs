//! 本地 SQLite 审计日志（sqlx）。
//!
//! 每次 FRU 写操作落一条审计：主机/profile/fru_id/改动字段/时间/结果/备份路径。
//! sqlx 为异步，本模块对外提供【同步】API（内部用专用 tokio 运行时 block_on 桥接），
//! 便于在同步的命令/SafeWrite 流程里调用，也便于单测（用内存库）。
//!
//! 密码绝不入审计；changed 只记字段名与新旧值（值非敏感：序列号/料号等）。

use std::sync::OnceLock;

use serde::Serialize;
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions};
use sqlx::Row;

use crate::error::{FruError, Result};

/// 一条审计记录（写入用）。
#[derive(Debug, Clone)]
pub struct AuditEntry {
    pub host: String,
    pub profile: String,
    pub fru_id: u8,
    /// 改动字段的 JSON 文本（如 `[{"field":"Product Serial","old":"A","new":"B"}]`）。
    pub changed: String,
    pub backup_path: String,
    /// 结果：success / verify_mismatch / write_failed / lockback_failed。
    pub result: String,
    pub detail: Option<String>,
}

/// 审计记录（读取用，含 id/时间）。
#[derive(Debug, Clone, Serialize)]
pub struct AuditRecord {
    pub id: i64,
    pub ts: String,
    pub host: String,
    pub profile: String,
    pub fru_id: i64,
    pub changed: String,
    pub backup_path: String,
    pub result: String,
    pub detail: Option<String>,
}

/// 专用运行时：sqlx 异步 → 同步桥接。审计写入不在热路径，单线程运行时足够。
fn rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("创建审计运行时失败")
    })
}

/// 审计库句柄。
#[derive(Clone)]
pub struct AuditDb {
    pool: SqlitePool,
}

impl AuditDb {
    /// 打开（或新建）审计库并建表。`url` 形如 `sqlite://<path>?mode=rwc` 或 `sqlite::memory:`。
    pub fn open(url: &str) -> Result<Self> {
        let pool = rt().block_on(async {
            let pool = SqlitePoolOptions::new()
                .max_connections(1)
                .connect(url)
                .await
                .map_err(|e| FruError::Io(format!("打开审计库失败：{e}")))?;
            init_schema(&pool).await?;
            Ok::<_, FruError>(pool)
        })?;
        Ok(Self { pool })
    }

    /// 打开应用数据目录下的审计库（生产用）。
    pub fn open_default() -> Result<Self> {
        let dir = dirs::data_dir()
            .ok_or_else(|| FruError::Io("无法定位用户数据目录".into()))?
            .join("frubench");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("audit.db");
        // Windows 路径含反斜杠，sqlx 用 file: URI 更稳妥
        let url = format!(
            "sqlite://{}?mode=rwc",
            path.to_string_lossy().replace('\\', "/")
        );
        Self::open(&url)
    }

    /// 追加一条审计。返回新行 id。
    pub fn append(&self, e: &AuditEntry) -> Result<i64> {
        rt().block_on(async {
            let ts = now_iso8601();
            let id = sqlx::query(
                "INSERT INTO write_audit (ts, host, profile, fru_id, changed, backup_path, result, detail)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&ts)
            .bind(&e.host)
            .bind(&e.profile)
            .bind(e.fru_id as i64)
            .bind(&e.changed)
            .bind(&e.backup_path)
            .bind(&e.result)
            .bind(&e.detail)
            .execute(&self.pool)
            .await
            .map_err(|err| FruError::Io(format!("写入审计失败：{err}")))?
            .last_insert_rowid();
            Ok(id)
        })
    }

    /// 最近 N 条审计（按时间倒序）。
    pub fn recent(&self, limit: i64) -> Result<Vec<AuditRecord>> {
        rt().block_on(async {
            let rows = sqlx::query(
                "SELECT id, ts, host, profile, fru_id, changed, backup_path, result, detail
                 FROM write_audit ORDER BY id DESC LIMIT ?",
            )
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|err| FruError::Io(format!("查询审计失败：{err}")))?;
            Ok(rows.into_iter().map(row_to_record).collect())
        })
    }
}

fn row_to_record(r: sqlx::sqlite::SqliteRow) -> AuditRecord {
    AuditRecord {
        id: r.get("id"),
        ts: r.get("ts"),
        host: r.get("host"),
        profile: r.get("profile"),
        fru_id: r.get("fru_id"),
        changed: r.get("changed"),
        backup_path: r.get("backup_path"),
        result: r.get("result"),
        detail: r.get("detail"),
    }
}

async fn init_schema(pool: &SqlitePool) -> Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS write_audit (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            ts          TEXT NOT NULL,
            host        TEXT NOT NULL,
            profile     TEXT NOT NULL,
            fru_id      INTEGER NOT NULL,
            changed     TEXT NOT NULL,
            backup_path TEXT NOT NULL,
            result      TEXT NOT NULL,
            detail      TEXT
        )",
    )
    .execute(pool)
    .await
    .map_err(|e| FruError::Io(format!("建审计表失败：{e}")))?;
    Ok(())
}

/// 简易 ISO8601（UTC，秒精度）。避免引 chrono：用 SystemTime 手算。
fn now_iso8601() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // 仅作时间戳标识；展示层可再格式化。这里给 UNIX 秒 + 简单 UTC 拆分。
    let (days, rem) = (secs / 86400, secs % 86400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // 从 1970-01-01 起算的简化日期（够审计排序/显示，非严格日历库）
    format!("ep{days}T{h:02}:{m:02}:{s:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> AuditEntry {
        AuditEntry {
            host: "10.0.0.7".into(),
            profile: "openbmc-ax".into(),
            fru_id: 0,
            changed: r#"[{"field":"Product Serial","old":"A","new":"B"}]"#.into(),
            backup_path: "/tmp/b.bin".into(),
            result: "success".into(),
            detail: None,
        }
    }

    #[test]
    fn append_and_read_back() {
        let db = AuditDb::open("sqlite::memory:").unwrap();
        let id1 = db.append(&entry()).unwrap();
        assert!(id1 >= 1);
        let mut e2 = entry();
        e2.result = "verify_mismatch".into();
        e2.detail = Some("Asset Tag 不符".into());
        db.append(&e2).unwrap();

        let recent = db.recent(10).unwrap();
        assert_eq!(recent.len(), 2);
        // 倒序：最新（verify_mismatch）在前
        assert_eq!(recent[0].result, "verify_mismatch");
        assert_eq!(recent[0].detail.as_deref(), Some("Asset Tag 不符"));
        assert_eq!(recent[1].result, "success");
        assert_eq!(recent[1].host, "10.0.0.7");
    }

    #[test]
    fn limit_respected() {
        let db = AuditDb::open("sqlite::memory:").unwrap();
        for _ in 0..5 {
            db.append(&entry()).unwrap();
        }
        assert_eq!(db.recent(3).unwrap().len(), 3);
    }
}
