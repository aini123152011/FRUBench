//! 自定义 profile 的本地持久化（JSON）。
//!
//! PR2 先用 JSON 文件存（内置 override + 自定义）；PR3 起改用 SQLite 统一管理。
//! 文件位于应用配置目录 `<config_dir>/frubench/profiles.json`。

use std::path::PathBuf;

use crate::core::profile::{PersistedProfiles, ProfileStore};
use crate::error::{FruError, Result};

/// 自定义 profile JSON 文件路径。
fn profiles_path() -> Result<PathBuf> {
    let dir = dirs::config_dir()
        .ok_or_else(|| FruError::Io("无法定位用户配置目录".into()))?
        .join("frubench");
    Ok(dir.join("profiles.json"))
}

/// 从磁盘加载 ProfileStore（内置种子 + 内置 override + 已保存的自定义）。文件不存在则只含内置。
pub fn load_store() -> Result<ProfileStore> {
    let path = profiles_path()?;
    if !path.exists() {
        return Ok(ProfileStore::new());
    }
    let text = std::fs::read_to_string(&path)?;
    let data: PersistedProfiles = serde_json::from_str(&text)
        .map_err(|e| FruError::Io(format!("解析 profiles.json 失败：{e}")))?;
    Ok(ProfileStore::from_persisted(data))
}

/// 把当前 profile 状态持久化到磁盘（覆盖写）。
pub fn save_store(store: &ProfileStore) -> Result<()> {
    let path = profiles_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&store.to_persisted())
        .map_err(|e| FruError::Io(format!("序列化 profiles 失败：{e}")))?;
    std::fs::write(&path, text)?;
    Ok(())
}
