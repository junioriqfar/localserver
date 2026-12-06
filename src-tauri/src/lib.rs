mod commands;
mod state;
mod tray;

use std::path::Path;

use tauri::Manager;

pub fn run_cli_helper_if_requested() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let Some(index) = args.iter().position(|arg| arg == "--hosts-sync") else {
        return false;
    };

    if let (Some(request), Some(result)) = (args.get(index + 1), args.get(index + 2)) {
        let outcome = run_hosts_sync_helper(Path::new(request));
        let _ = localserver_core::storage::save_json(Path::new(result), &outcome);
    }

    true
}

fn run_hosts_sync_helper(request_path: &Path) -> localserver_core::hosts::HostsSyncResult {
    let request: localserver_core::hosts::HostsSyncRequest =
        match localserver_core::storage::load_json(request_path) {
            Some(request) => request,
            None => {
                return localserver_core::hosts::HostsSyncResult {
                    ok: false,
                    count: 0,
                    message: format!(
                        "failed to read hosts sync request from {}",
                        request_path.display()
                    ),
                };
            }
        };

    match localserver_core::hosts::sync_hosts(
        &localserver_core::hosts::hosts_path(),
        &request.domains,
    ) {
        Ok(result) => result,
        Err(message) => localserver_core::hosts::HostsSyncResult {
            ok: false,
            count: 0,
            message,
        },
    }
}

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
            commands::get_vhost_status,
            commands::sync_vhosts,
            commands::start_web_service,
            commands::stop_web_service,
            commands::get_web_log,
            commands::update_web_ports
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
