//! Tauri IPC command（边界层）。
//!
//! 只做参数转换与错误包装，领域逻辑在 [`crate::core`] / [`crate::infra`]。错误统一转成中文
//! 字符串返回前端。Profile 存储放在 Tauri 托管状态（Mutex），增删改后持久化。

use std::sync::Mutex;

use crate::core::batch::{self, ItemOutcome};
use crate::core::command_builder::{Connection, Section};
use crate::core::fru_binary::{self, BoardArea, ChassisArea, Field, FruImage, ProductArea};
use crate::core::ipmitool::{IpmitoolInfo, IpmitoolResolver};
use crate::core::profile::{Profile, ProfileStore};
use crate::core::safe_write::{self, FieldEdit, PlanStep, ProcessExecutor, SafeWriteResult};
use crate::infra::db::{AuditDb, AuditEntry, AuditRecord};
use crate::infra::{backup, credentials, persist};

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
        let (kind, detail) = outcome_to_kind(&result);
        let _ = db.append(&audit_entry(
            &conn.host,
            &profile_id,
            fru_id,
            &edits,
            &result.backup_path,
            kind,
            detail,
        ));
    }

    Ok(result)
}

/// 把 SafeWriteResult 归类为审计 result 字符串 + 详情（锁回失败优先级最高）。
fn outcome_to_kind(result: &SafeWriteResult) -> (&'static str, Option<String>) {
    if let Some(lf) = &result.lock_back_failure {
        return ("lockback_failed", Some(lf.detail.clone()));
    }
    match &result.outcome {
        safe_write::WriteOutcome::Success => ("success", None),
        safe_write::WriteOutcome::VerifyMismatch { detail } => {
            ("verify_mismatch", Some(detail.clone()))
        }
        safe_write::WriteOutcome::WriteFailed { detail } => ("write_failed", Some(detail.clone())),
    }
}

/// 构造审计记录（changed 为脱敏的字段 JSON，绝不含密码）。
fn audit_entry(
    host: &str,
    profile_id: &str,
    fru_id: u8,
    edits: &[FieldEdit],
    backup_path: &str,
    result: &str,
    detail: Option<String>,
) -> AuditEntry {
    let changed = serde_json::to_string(
        &edits
            .iter()
            .map(|e| serde_json::json!({"section": e.section.tag(), "index": e.index, "new": e.value}))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".into());
    AuditEntry {
        host: host.to_string(),
        profile: profile_id.to_string(),
        fru_id,
        changed,
        backup_path: backup_path.to_string(),
        result: result.to_string(),
        detail,
    }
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

// ===== 批量刷写 =====

/// 解析批量 CSV，返回脱敏预览（host/user/profile/fru_id/字段数；**不返回密码**）。
#[derive(serde::Serialize)]
pub struct BatchPreviewRow {
    pub host: String,
    pub user: String,
    pub profile_id: String,
    pub fru_id: u8,
    pub edit_count: usize,
    /// 该机凭据是否已提供（CSV 内联密码非空）。
    pub has_password: bool,
}

/// 返回示例 CSV 模板文本（供前端「下载模板」）。
#[tauri::command]
pub fn batch_csv_template() -> String {
    batch::csv_template()
}

/// 解析 CSV 文本为脱敏预览行（密码不外传）。
#[tauri::command]
pub fn parse_batch_csv(text: String) -> Result<Vec<BatchPreviewRow>, String> {
    let items = batch::parse_csv(&text).map_err(|e| e.to_user_message())?;
    Ok(items
        .into_iter()
        .map(|it| BatchPreviewRow {
            host: it.host,
            user: it.user,
            profile_id: it.profile_id,
            fru_id: it.fru_id,
            edit_count: it.edits.len(),
            has_password: !it.password.is_empty(),
        })
        .collect())
}

/// 执行批量刷写：解析 CSV → 有限并发逐机 SafeWrite → 落审计 → 返回逐机结局。
///
/// 密码仅在内存逐机执行时取用，绝不进审计/日志/事件。进度通过 `batch://progress` 事件推送
/// （ItemOutcome，已脱敏）。
#[tauri::command]
pub fn execute_batch(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    csv_text: String,
    concurrency: usize,
) -> Result<Vec<ItemOutcome>, String> {
    use tauri::Emitter;

    let items = batch::parse_csv(&csv_text).map_err(|e| e.to_user_message())?;
    if items.is_empty() {
        return Err("CSV 无有效数据行".into());
    }

    // 解析 ipmitool 一次（全批共用）
    let info = IpmitoolResolver::new()
        .detect()
        .map_err(|e| e.to_user_message())?;
    let exec = ProcessExecutor::new(info.path);

    // 预取各 profile（克隆，避免 worker 持锁）
    let profiles: std::collections::HashMap<String, Profile> = {
        let store = state.profiles.lock().unwrap();
        items
            .iter()
            .filter_map(|it| {
                store
                    .find(&it.profile_id)
                    .ok()
                    .map(|p| (it.profile_id.clone(), p.clone()))
            })
            .collect()
    };

    // 审计写入串行化（sqlx 单线程 runtime，不可并发 append）
    let audit_lock = Mutex::new(());

    let run_one = |it: &batch::BatchItem| -> (String, Option<String>) {
        let profile = match profiles.get(&it.profile_id) {
            Some(p) => p,
            None => {
                return (
                    "error".into(),
                    Some(format!("未知 profile：{}", it.profile_id)),
                )
            }
        };
        let conn = Connection {
            host: it.host.clone(),
            user: it.user.clone(),
            password: it.password.clone(), // 明文仅此处内存取用
            cipher: profile.default_cipher,
        };
        let backup = format!("backup-{}-{}-batch.bin", it.host, it.fru_id);
        let result = safe_write::execute(&exec, &conn, profile, it.fru_id, &it.edits, &backup);
        let (kind, detail) = outcome_to_kind(&result);
        // 落审计（串行 + 脱敏；失败不阻断）
        if let Some(db) = &state.audit {
            let _g = audit_lock.lock().unwrap();
            let _ = db.append(&audit_entry(
                &it.host,
                &it.profile_id,
                it.fru_id,
                &it.edits,
                &result.backup_path,
                kind,
                detail.clone(),
            ));
        }
        (kind.to_string(), detail)
    };

    let on_progress = |o: &ItemOutcome| {
        let _ = app.emit("batch://progress", o);
    };

    let outcomes = batch::run_batch(&items, concurrency, run_one, on_progress);
    Ok(outcomes)
}

// ===== 备份 / 恢复 =====

/// 列举统一备份目录下的历史备份 bin（按修改时间倒序）。
#[tauri::command]
pub fn list_backups() -> Result<Vec<backup::BackupFile>, String> {
    backup::list_backups().map_err(|e| e.to_user_message())
}

/// 读取一个备份文件的字节（供前端 decode 查看；备份目录在 fs 插件范围外，故走后端读）。
///
/// `name_or_path` 经 [`backup::resolve_backup_path`] 解析（绝对路径原样、相对名落统一目录，
/// 防目录穿越）。
#[tauri::command]
pub fn read_backup(name_or_path: String) -> Result<Vec<u8>, String> {
    let path = backup::resolve_backup_path(&name_or_path).map_err(|e| e.to_user_message())?;
    std::fs::read(&path).map_err(|e| format!("读取备份失败：{e}"))
}

/// 生成「整块写回恢复」的脱敏预演计划（fru write <fru_id> <backup>）。
///
/// 恢复是高危整块写，UI 先展示此预演供确认；真实执行（接 ipmitool）留真机阶段。
#[tauri::command]
pub fn build_restore_plan(
    conn: Connection,
    fru_id: u8,
    backup_name: String,
) -> Result<Vec<safe_write::PlanStep>, String> {
    use crate::core::ipmitool::render_argv_masked;
    let path = backup::resolve_backup_path(&backup_name).map_err(|e| e.to_user_message())?;
    let path_str = path.to_string_lossy().into_owned();
    let step = safe_write::PlanStep {
        kind: "restore".into(),
        desc: format!("整块写回 fru_id {fru_id}（从备份恢复，覆盖当前 FRU 内容）"),
        commands: vec![render_argv_masked(
            &crate::core::command_builder::fru_write(&conn, fru_id, &path_str),
        )],
        must_run_on_failure: false,
    };
    Ok(vec![step])
}

// ===== 命令清单（关于·帮助 / 设置页应用内展示） =====

/// 命令清单的一组（按 REQUIREMENTS.md 分节）。
#[derive(serde::Serialize)]
pub struct CommandRefItem {
    /// 用途说明（中文）。
    pub label: String,
    /// 脱敏后的命令文本。
    pub command: String,
}

/// 命令清单的一个分节。
#[derive(serde::Serialize)]
pub struct CommandRefSection {
    pub title: String,
    pub desc: String,
    pub items: Vec<CommandRefItem>,
}

/// 生成完整命令清单（结构化、脱敏），供应用内展示（替代指向 docs 的死链）。
///
/// 用 command_builder 以占位连接生成真实 argv，再脱敏渲染——与实际执行同一真相源。
#[tauri::command]
pub fn command_reference() -> Vec<CommandRefSection> {
    use crate::core::command_builder as cb;
    use crate::core::ipmitool::render_argv_masked;

    // 占位连接（host/user/cipher 用尖括号占位，密码经脱敏渲染为 ********）
    let conn = Connection {
        host: "<host>".into(),
        user: "<user>".into(),
        password: "<password>".into(),
        cipher: 3,
    };
    let m = |argv: Vec<String>| render_argv_masked(&argv);
    let item = |label: &str, argv: Vec<String>| CommandRefItem {
        label: label.into(),
        command: m(argv),
    };

    vec![
        CommandRefSection {
            title: "通用读取（全 profile，§1.2）".into(),
            desc: "连接测试与 FRU 读取，所有 profile 通用。".into(),
            items: vec![
                item("测试连接", cb::mc_info(&conn)),
                item("列举 FRU 槽", cb::fru_print_all(&conn)),
                item("文本读取某 FRU", cb::fru_print(&conn, 0)),
                item("整块读出到文件", cb::fru_read(&conn, 0, "<tmpfile>")),
                item("整块写入 FRU", cb::fru_write(&conn, 0, "<bin-file>")),
            ],
        },
        CommandRefSection {
            title: "标准字段写（openbmc / ax / huakun，§1.3）".into(),
            desc: "fru edit field <section> <index>；section：c=机箱 b=主板 p=产品。仅能改已存在非空字段。".into(),
            items: vec![
                item("机箱序列号 (c,1)", cb::fru_edit_field(&conn, 0, Section::Chassis, 1, "<value>")),
                item("主板序列号 (b,2)", cb::fru_edit_field(&conn, 0, Section::Board, 2, "<value>")),
                item("产品序列号 (p,4)", cb::fru_edit_field(&conn, 0, Section::Product, 4, "<value>")),
                item("产品资产标签 (p,5)", cb::fru_edit_field(&conn, 0, Section::Product, 5, "<value>")),
            ],
        },
        CommandRefSection {
            title: "华为 iBMC / OpenUBMC OEM raw（§1.4）".into(),
            desc: "OEM raw 0x30 0x90：清事务 0x03 → 多条写字段 0x04 → 提交事务 0x06。".into(),
            items: vec![
                item("清事务", cb::huawei_clear_txn(&conn, 0)),
                item("写字段（Board serial 示例）", cb::huawei_write_field(&conn, 0, Section::Board, 3, b"<data>")),
                item("提交事务", cb::huawei_commit_txn(&conn, 0)),
            ],
        },
        CommandRefSection {
            title: "OpenBMC A+X 写保护 Hook（§1.5）".into(),
            desc: "Pre 解锁 / Post 锁回；Post 锁回 must_run_on_failure（失败也必须执行）。".into(),
            items: vec![
                item("Pre 解锁", cb::raw_cmd(&conn, &["0x3a", "0x16", "0x00"])),
                item("Pre 解锁", cb::raw_cmd(&conn, &["0x3a", "0x11", "0x03", "148"])),
                item("Post 锁回", cb::raw_cmd(&conn, &["0x3a", "0x11", "0x05", "148"])),
                item("Post 锁回", cb::raw_cmd(&conn, &["0x3a", "0x16", "0x01"])),
            ],
        },
        CommandRefSection {
            title: "OpenBMC HuaKun 写保护（§1.6）".into(),
            desc: "主板(fru 0) 走 Redfish（GET 取 ETag → POST 带 If-Match）；BMC 板(fru 1) 走 GPIO raw。".into(),
            items: vec![
                item("BMC 板 Pre 解锁 (GPIO)", cb::raw_cmd(&conn, &["0x3a", "0x12", "<gpio>", "0x00"])),
                item("BMC 板 Post 锁回 (GPIO)", cb::raw_cmd(&conn, &["0x3a", "0x12", "<gpio>", "0x01"])),
                CommandRefItem {
                    label: "主板 Pre 解锁 (Redfish)".into(),
                    command: "POST https://<bmc>/redfish/v1/Chassis/1/Oem/.../writeRegister  (先 GET 取 ETag → If-Match)".into(),
                },
            ],
        },
    ]
}
