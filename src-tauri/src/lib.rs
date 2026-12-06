mod commands;
mod state;
mod tray;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .manage(state::AppState::bootstrap())
        .setup(|app| {
            tray::setup(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_snapshot,
            commands::add_site,
            commands::remove_site,
            commands::start_service,
            commands::stop_service,
            commands::get_stack_catalog,
            commands::install_stack_component,
            commands::get_database_status,
            commands::initialize_database,
            commands::start_database,
            commands::stop_database,
            commands::update_database_port,
            commands::get_database_log,
            commands::get_database_provisioning,
            commands::create_database,
            commands::get_web_status,
            commands::start_web_service,
            commands::stop_web_service,
            commands::get_web_log,
            commands::update_web_ports
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
