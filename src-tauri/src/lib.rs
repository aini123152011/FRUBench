//! FRUBench 库入口：组织各模块并构建 Tauri 应用。

pub mod commands;
pub mod core;
pub mod error;
pub mod logging;

/// 构建并运行 Tauri 应用。
pub fn run() {
    logging::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            commands::detect_ipmitool,
            commands::list_profiles,
        ])
        .run(tauri::generate_context!())
        .expect("启动 FRUBench 失败");
}
