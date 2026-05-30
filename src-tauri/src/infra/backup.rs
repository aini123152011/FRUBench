//! 备份文件管理：统一备份目录 + 列举 + 路径解析。
//!
//! SafeWrite/批量在写入前 `fru read` 出整块 bin 作为备份。本模块统一备份落盘位置到
//! `<data_dir>/frubench/backups/`，并提供列举（供「备份/恢复」页集中查看历史备份）。
//!
//! 设计：
//! - 备份永不自动删除（高危写的回退依据）。
//! - 调用方传相对文件名（如 `backup-<host>-<fru>-<ts>.bin`），由 [`resolve_backup_path`]
//!   解析到统一目录下的绝对路径；已是绝对路径的原样返回（兼容历史/自定义路径）。

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{FruError, Result};

/// 一个历史备份文件（脱敏元信息，供 UI 列举）。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BackupFile {
    /// 文件名（不含目录）。
    pub name: String,
    /// 绝对路径（供读取/恢复）。
    pub path: String,
    /// 字节大小。
    pub size: u64,
    /// 修改时间（UNIX 秒；0 表示未知）。
    pub modified: u64,
}

/// 统一备份目录 `<data_dir>/frubench/backups/`（不存在则创建）。
pub fn backups_dir() -> Result<PathBuf> {
    let dir = dirs::data_dir()
        .ok_or_else(|| FruError::Io("无法定位用户数据目录".into()))?
        .join("frubench")
        .join("backups");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// 把备份文件名/路径解析为统一目录下的绝对路径。
///
/// - 绝对路径：原样返回（兼容历史记录里的绝对 backup_path）。
/// - 相对名/相对路径：取其文件名部分放入统一备份目录（避免目录穿越）。
pub fn resolve_backup_path(name_or_path: &str) -> Result<PathBuf> {
    let p = Path::new(name_or_path);
    if p.is_absolute() {
        return Ok(p.to_path_buf());
    }
    // 仅取文件名，防止 ../ 穿越到目录外
    let file = p
        .file_name()
        .ok_or_else(|| FruError::InvalidArgument(format!("非法备份文件名：{name_or_path}")))?;
    Ok(backups_dir()?.join(file))
}

/// 列举统一备份目录下的所有 .bin 文件（按修改时间倒序，最新在前）。
pub fn list_backups() -> Result<Vec<BackupFile>> {
    let dir = backups_dir()?;
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        // 只列 .bin（备份产物）
        if path.extension().and_then(|e| e.to_str()) != Some("bin") {
            continue;
        }
        let meta = entry.metadata()?;
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        out.push(BackupFile {
            name: path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.to_string_lossy().into_owned(),
            size: meta.len(),
            modified,
        });
    }
    sort_backups(&mut out);
    Ok(out)
}

/// 按修改时间倒序排序（最新在前）；时间相同按文件名降序兜底，保证排序稳定确定。
fn sort_backups(files: &mut [BackupFile]) {
    files.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| b.name.cmp(&a.name))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_absolute_path_passthrough() {
        // 绝对路径原样返回
        #[cfg(windows)]
        let abs = "C:\\tmp\\b.bin";
        #[cfg(not(windows))]
        let abs = "/tmp/b.bin";
        let r = resolve_backup_path(abs).unwrap();
        assert_eq!(r, Path::new(abs));
    }

    #[test]
    fn resolve_relative_takes_filename_only() {
        // 相对路径只取文件名，落到统一备份目录（防目录穿越）
        let r = resolve_backup_path("../../evil.bin").unwrap();
        assert_eq!(r.file_name().unwrap().to_string_lossy(), "evil.bin");
        assert!(r.starts_with(backups_dir().unwrap()));
    }

    #[test]
    fn resolve_plain_name_into_backups_dir() {
        let r = resolve_backup_path("backup-10.0.0.1-0.bin").unwrap();
        assert_eq!(r.parent().unwrap(), backups_dir().unwrap());
        assert_eq!(
            r.file_name().unwrap().to_string_lossy(),
            "backup-10.0.0.1-0.bin"
        );
    }

    #[test]
    fn list_backups_returns_only_bin() {
        // 在统一目录写入若干文件，验证只列 .bin（排序正确性见 sort_backups 纯函数测试）
        let dir = backups_dir().unwrap();
        let a = dir.join("zz-test-frubench-a.bin");
        let b = dir.join("zz-test-frubench-b.bin");
        let txt = dir.join("zz-test-frubench-note.txt");
        std::fs::write(&a, b"\x01\x00").unwrap();
        std::fs::write(&b, b"\x01\x00\x00").unwrap();
        std::fs::write(&txt, b"x").unwrap();

        let list = list_backups().unwrap();
        let names: Vec<&str> = list.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"zz-test-frubench-a.bin"));
        assert!(names.contains(&"zz-test-frubench-b.bin"));
        assert!(!names.contains(&"zz-test-frubench-note.txt"), "不列非 .bin");
        // 大小如实反映
        let fa = list
            .iter()
            .find(|f| f.name == "zz-test-frubench-a.bin")
            .unwrap();
        assert_eq!(fa.size, 2);

        // 清理测试产物
        let _ = std::fs::remove_file(&a);
        let _ = std::fs::remove_file(&b);
        let _ = std::fs::remove_file(&txt);
    }

    #[test]
    fn sort_backups_newest_first_stable() {
        // 排序：修改时间倒序，最新在前；时间相同按名降序兜底（确定）。
        let mk = |name: &str, m: u64| BackupFile {
            name: name.into(),
            path: name.into(),
            size: 0,
            modified: m,
        };
        let mut v = vec![
            mk("a.bin", 100),
            mk("c.bin", 300),
            mk("b.bin", 200),
            mk("d.bin", 300),
        ];
        sort_backups(&mut v);
        let names: Vec<&str> = v.iter().map(|f| f.name.as_str()).collect();
        // 300 的两个在最前（同时间按名降序：d 在 c 前），然后 200、100
        assert_eq!(names, vec!["d.bin", "c.bin", "b.bin", "a.bin"]);
    }
}
