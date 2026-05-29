//! Tauri IPC command（边界层）。
//!
//! 只做参数转换与错误包装，领域逻辑在 [`crate::core`]。错误统一转成中文字符串返回前端。

use crate::core::ipmitool::{IpmitoolInfo, IpmitoolResolver};
use crate::core::profile::{self, Profile};

/// 探测 ipmitool：返回路径、来源、版本；缺失时返回中文可操作错误。
///
/// PR1 暂只用 PATH 回退（无配置路径 / sidecar）；后续 PR 接入用户配置与打包 sidecar。
#[tauri::command]
pub fn detect_ipmitool() -> Result<IpmitoolInfo, String> {
    IpmitoolResolver::new()
        .detect()
        .map_err(|e| e.to_user_message())
}

/// 列出全部内置 BMC profile，供前端下拉【手动选择】。
#[tauri::command]
pub fn list_profiles() -> Vec<Profile> {
    profile::all().to_vec()
}
