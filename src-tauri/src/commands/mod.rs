//! Tauri IPC command（边界层）。
//!
//! 只做参数转换与错误包装，领域逻辑在 [`crate::core`] / [`crate::infra`]。错误统一转成中文
//! 字符串返回前端。Profile 存储放在 Tauri 托管状态（Mutex），增删改后持久化。

use std::sync::Mutex;

use crate::core::command_builder::{Connection, Section};
use crate::core::fru_binary::{self, BoardArea, ChassisArea, Field, FruImage, ProductArea};
use crate::core::ipmitool::{IpmitoolInfo, IpmitoolResolver};
use crate::core::profile::{Profile, ProfileStore};
use crate::core::safe_write::{self, FieldEdit, PlanStep, ProcessExecutor, SafeWriteResult};
use crate::infra::db::{AuditDb, AuditEntry, AuditRecord};
use crate::infra::{credentials, persist};

/// Tauri 托管的应用状态：profile 存储 + 审计库。
pub struct AppState {
    pub profiles: Mutex<ProfileStore>,
    /// 审计库（打开失败则为 None，审计降级为不记录但不阻断写操作）。
    pub audit: Option<AuditDb>,
}

impl AppState {
    /// 启动时从磁盘加载（失败则退回仅内置/无审计，不阻断启动）。
    pub fn load() -> Self {
        let store = persist::load_store().unwrap_or_else(|e| {
            tracing::warn!(error = %e, "加载自定义 profile 失败，退回仅内置");
            ProfileStore::new()
        });
        let audit = AuditDb::open_default()
            .map_err(|e| tracing::warn!(error = %e, "打开审计库失败，审计降级"))
            .ok();
        Self {
            profiles: Mutex::new(store),
            audit,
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

// ===== 凭据（OS 密钥链） =====

/// 保存 BMC 密码到密钥链。
#[tauri::command]
pub fn save_credential(host: String, user: String, password: String) -> Result<(), String> {
    credentials::save_password(&host, &user, &password).map_err(|e| e.to_user_message())
}

/// 删除密钥链中的 BMC 密码。
#[tauri::command]
pub fn delete_credential(host: String, user: String) -> Result<(), String> {
    credentials::delete_password(&host, &user).map_err(|e| e.to_user_message())
}

/// 查询密钥链是否已存某主机/用户的密码（不返回密码本身）。
#[tauri::command]
pub fn has_credential(host: String, user: String) -> Result<bool, String> {
    credentials::get_password(&host, &user)
        .map(|p| p.is_some())
        .map_err(|e| e.to_user_message())
}

// ===== SafeWrite 执行（接真实 ipmitool） =====

/// 执行 FRU 写入闭环（备份→预演已确认→pre-hook→写→读回校验→post-hook 锁回），落审计。
///
/// 真机依赖：本机无 ipmitool/BMC 时探测/执行会失败并返回中文错误（代码已就绪，待真机联调）。
#[tauri::command]
pub fn execute_safe_write(
    state: tauri::State<AppState>,
    conn: Connection,
    profile_id: String,
    fru_id: u8,
    edits: Vec<FieldEditDto>,
    backup_path: String,
) -> Result<SafeWriteResult, String> {
    // 解析 ipmitool（配置→sidecar→PATH）
    let info = IpmitoolResolver::new()
        .detect()
        .map_err(|e| e.to_user_message())?;
    let exec = ProcessExecutor::new(info.path);

    // 取 profile（克隆出来，避免持锁跨越执行）
    let profile = {
        let store = state.profiles.lock().unwrap();
        store
            .find(&profile_id)
            .map_err(|e| e.to_user_message())?
            .clone()
    };
    let edits: Vec<FieldEdit> = edits.into_iter().map(Into::into).collect();

    let result = safe_write::execute(&exec, &conn, &profile, fru_id, &edits, &backup_path);

    // 落审计（失败不阻断返回结果）
    if let Some(db) = &state.audit {
        let (result_kind, detail) = match &result.outcome {
            safe_write::WriteOutcome::Success => ("success", None),
            safe_write::WriteOutcome::VerifyMismatch { detail } => {
                ("verify_mismatch", Some(detail.clone()))
            }
            safe_write::WriteOutcome::WriteFailed { detail } => {
                ("write_failed", Some(detail.clone()))
            }
        };
        // 锁回失败优先级最高，覆盖结果标记
        let (result_kind, detail) = match &result.lock_back_failure {
            Some(lf) => ("lockback_failed", Some(lf.detail.clone())),
            None => (result_kind, detail),
        };
        let changed = serde_json::to_string(
            &edits
                .iter()
                .map(|e| {
                    serde_json::json!({"section": e.section.tag(), "index": e.index, "new": e.value})
                })
                .collect::<Vec<_>>(),
        )
        .unwrap_or_else(|_| "[]".into());
        let entry = AuditEntry {
            host: conn.host.clone(),
            profile: profile_id.clone(),
            fru_id,
            changed,
            backup_path: result.backup_path.clone(),
            result: result_kind.into(),
            detail,
        };
        if let Err(e) = db.append(&entry) {
            tracing::warn!(error = %e, "写审计失败（不影响写操作结果）");
        }
    }

    Ok(result)
}

// ===== 审计查询 =====

/// 最近 N 条写操作审计。
#[tauri::command]
pub fn list_audit(state: tauri::State<AppState>, limit: i64) -> Result<Vec<AuditRecord>, String> {
    match &state.audit {
        Some(db) => db.recent(limit).map_err(|e| e.to_user_message()),
        None => Ok(vec![]),
    }
}

// ===== 离线 bin 编解码（IPC DTO，复用 core::fru_binary） =====

/// 字段 DTO（值 + 类型码）。
#[derive(serde::Serialize, serde::Deserialize)]
pub struct FieldDto {
    pub value: String,
    pub type_code: u8,
}
impl From<&Field> for FieldDto {
    fn from(f: &Field) -> Self {
        Self {
            value: f.value.clone(),
            type_code: f.type_code,
        }
    }
}
impl From<FieldDto> for Field {
    fn from(d: FieldDto) -> Self {
        Field {
            type_code: d.type_code,
            value: d.value,
        }
    }
}

/// FRU 镜像 DTO（前端可读/可回传；不透明区以字节数组保留）。
#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct FruImageDto {
    pub internal_use: Option<Vec<u8>>,
    pub chassis: Option<ChassisDto>,
    pub board: Option<BoardDto>,
    pub product: Option<ProductDto>,
    pub multirecord: Option<Vec<u8>>,
}
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ChassisDto {
    pub chassis_type: u8,
    pub fields: Vec<FieldDto>,
}
#[derive(serde::Serialize, serde::Deserialize)]
pub struct BoardDto {
    pub lang: u8,
    pub mfg_minutes: u32,
    pub fields: Vec<FieldDto>,
}
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ProductDto {
    pub lang: u8,
    pub fields: Vec<FieldDto>,
}

impl From<&FruImage> for FruImageDto {
    fn from(img: &FruImage) -> Self {
        Self {
            internal_use: img.internal_use.clone(),
            chassis: img.chassis.as_ref().map(|a| ChassisDto {
                chassis_type: a.chassis_type,
                fields: a.fields.iter().map(FieldDto::from).collect(),
            }),
            board: img.board.as_ref().map(|a| BoardDto {
                lang: a.lang,
                mfg_minutes: a.mfg_minutes,
                fields: a.fields.iter().map(FieldDto::from).collect(),
            }),
            product: img.product.as_ref().map(|a| ProductDto {
                lang: a.lang,
                fields: a.fields.iter().map(FieldDto::from).collect(),
            }),
            multirecord: img.multirecord.clone(),
        }
    }
}
impl From<FruImageDto> for FruImage {
    fn from(d: FruImageDto) -> Self {
        FruImage {
            internal_use: d.internal_use,
            chassis: d.chassis.map(|c| ChassisArea {
                chassis_type: c.chassis_type,
                fields: c.fields.into_iter().map(Into::into).collect(),
            }),
            board: d.board.map(|b| BoardArea {
                lang: b.lang,
                mfg_minutes: b.mfg_minutes,
                fields: b.fields.into_iter().map(Into::into).collect(),
            }),
            product: d.product.map(|p| ProductArea {
                lang: p.lang,
                fields: p.fields.into_iter().map(Into::into).collect(),
            }),
            multirecord: d.multirecord,
        }
    }
}

/// 解析离线 FRU bin 字节为结构化字段。
#[tauri::command]
pub fn decode_fru_bin(bytes: Vec<u8>) -> Result<FruImageDto, String> {
    fru_binary::decode(&bytes)
        .map(|img| FruImageDto::from(&img))
        .map_err(|e| e.to_user_message())
}

/// 把结构化字段重建为 FRU bin 字节（修正长度/pad/checksum）。
#[tauri::command]
pub fn encode_fru_bin(image: FruImageDto) -> Result<Vec<u8>, String> {
    let img: FruImage = image.into();
    Ok(fru_binary::encode(&img))
}
