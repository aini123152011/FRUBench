//! Tauri IPC command（边界层）。
//!
//! 只做参数转换与错误包装，领域逻辑在 [`crate::core`] / [`crate::infra`]。错误统一转成中文
//! 字符串返回前端。Profile 存储放在 Tauri 托管状态（Mutex），增删改后持久化。

use std::sync::Mutex;

use crate::core::command_builder::{Connection, Section};
use crate::core::ipmitool::{IpmitoolInfo, IpmitoolResolver};
use crate::core::profile::{Profile, ProfileStore};
use crate::core::safe_write::{self, FieldEdit, PlanStep};
use crate::infra::persist;

/// Tauri 托管的 profile 存储。
pub struct AppState {
    pub profiles: Mutex<ProfileStore>,
}

impl AppState {
    /// 启动时从磁盘加载（失败则退回仅内置，不阻断启动）。
    pub fn load() -> Self {
        let store = persist::load_store().unwrap_or_else(|e| {
            tracing::warn!(error = %e, "加载自定义 profile 失败，退回仅内置");
            ProfileStore::new()
        });
        Self {
            profiles: Mutex::new(store),
        }
    }
}

/// 探测 ipmitool：返回路径、来源、版本；缺失时返回中文可操作错误。
#[tauri::command]
pub fn detect_ipmitool() -> Result<IpmitoolInfo, String> {
    IpmitoolResolver::new()
        .detect()
        .map_err(|e| e.to_user_message())
}

// ===== Profile 管理 =====

/// 列出全部 profile（内置 + 自定义），供前端下拉/管理页。
#[tauri::command]
pub fn list_profiles(state: tauri::State<AppState>) -> Vec<Profile> {
    let store = state.profiles.lock().unwrap();
    store.all().into_iter().cloned().collect()
}

/// 新增自定义 profile。
#[tauri::command]
pub fn add_profile(state: tauri::State<AppState>, profile: Profile) -> Result<(), String> {
    let mut store = state.profiles.lock().unwrap();
    store.add(profile).map_err(|e| e.to_user_message())?;
    persist::save_store(&store).map_err(|e| e.to_user_message())
}

/// 更新 profile（内置可改 Hook/cipher/名称，字段写方式锁定；自定义全字段可改）。
#[tauri::command]
pub fn update_profile(state: tauri::State<AppState>, profile: Profile) -> Result<(), String> {
    let mut store = state.profiles.lock().unwrap();
    store.update(profile).map_err(|e| e.to_user_message())?;
    persist::save_store(&store).map_err(|e| e.to_user_message())
}

/// 把内置 profile 恢复到出厂默认。
#[tauri::command]
pub fn reset_profile(state: tauri::State<AppState>, id: String) -> Result<(), String> {
    let mut store = state.profiles.lock().unwrap();
    store
        .reset_to_default(&id)
        .map_err(|e| e.to_user_message())?;
    persist::save_store(&store).map_err(|e| e.to_user_message())
}

/// 删除自定义 profile（内置不可删）。
#[tauri::command]
pub fn delete_profile(state: tauri::State<AppState>, id: String) -> Result<(), String> {
    let mut store = state.profiles.lock().unwrap();
    store.remove(&id).map_err(|e| e.to_user_message())?;
    persist::save_store(&store).map_err(|e| e.to_user_message())
}

/// 克隆现有 profile 为新的自定义 profile。
#[tauri::command]
pub fn clone_profile(
    state: tauri::State<AppState>,
    src_id: String,
    new_id: String,
    new_name: String,
) -> Result<(), String> {
    let mut store = state.profiles.lock().unwrap();
    store
        .clone_as(&src_id, &new_id, &new_name)
        .map_err(|e| e.to_user_message())?;
    persist::save_store(&store).map_err(|e| e.to_user_message())
}

// ===== 命令预演 =====

/// 生成写前预演计划（脱敏）。供 UI 写前确认展示。
#[tauri::command]
pub fn build_write_plan(
    state: tauri::State<AppState>,
    conn: Connection,
    profile_id: String,
    fru_id: u8,
    edits: Vec<FieldEditDto>,
    backup_path: String,
) -> Result<Vec<PlanStep>, String> {
    let store = state.profiles.lock().unwrap();
    let profile = store.find(&profile_id).map_err(|e| e.to_user_message())?;
    let edits: Vec<FieldEdit> = edits.into_iter().map(Into::into).collect();
    Ok(safe_write::build_plan(
        &conn,
        profile,
        fru_id,
        &edits,
        &backup_path,
    ))
}

/// 前端传入的字段编辑 DTO（section 用字符串 c/b/p，便于 IPC）。
#[derive(serde::Deserialize)]
pub struct FieldEditDto {
    pub section: String,
    pub index: u8,
    pub value: String,
}
impl From<FieldEditDto> for FieldEdit {
    fn from(d: FieldEditDto) -> Self {
        let section = match d.section.as_str() {
            "c" => Section::Chassis,
            "b" => Section::Board,
            _ => Section::Product,
        };
        FieldEdit {
            section,
            index: d.index,
            value: d.value,
        }
    }
}

// Connection 需要可反序列化（IPC 入参）。
