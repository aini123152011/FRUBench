//! FRUBench 库入口：组织各模块并构建 Tauri 应用。

pub mod commands;
pub mod core;
pub mod error;
pub mod infra;
pub mod logging;

/// 构建并运行 Tauri 应用。
pub fn run() {
    logging::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(commands::AppState::load())
        .invoke_handler(tauri::generate_handler![
            commands::detect_ipmitool,
            commands::list_profiles,
            commands::add_profile,
            commands::update_profile,
            commands::reset_profile,
            commands::delete_profile,
            commands::clone_profile,
            commands::build_write_plan,
            commands::save_credential,
            commands::delete_credential,
            commands::has_credential,
            commands::execute_safe_write,
            commands::list_audit,
            commands::decode_fru_bin,
            commands::encode_fru_bin,
            commands::parse_batch_csv,
            commands::execute_batch,
            commands::batch_csv_template,
            commands::command_reference,
            commands::list_backups,
            commands::read_backup,
            commands::build_restore_plan,
        ])
        .run(tauri::generate_context!())
        .expect("启动 FRUBench 失败");
}
