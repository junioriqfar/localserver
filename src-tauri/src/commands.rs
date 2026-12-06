use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::{AppSnapshot, AppState};
use localserver_core::domain::service::{ServiceId, ServiceStatus};
use localserver_core::domain::site::NewSiteInput;
use localserver_core::download::{
    ComponentKind, DownloadProgress, HttpDownloader, embedded_manifest,
};
use localserver_core::stack::{StackCatalog, build_catalog, install_component};
use localserver_core::storage;

static INSTALL_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

struct InstallGuard;

impl InstallGuard {
    fn acquire() -> Result<Self, String> {
        INSTALL_IN_PROGRESS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| "another stack component install is already running".to_string())
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
        INSTALL_IN_PROGRESS.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StackInstallProgress {
    kind: ComponentKind,
    version: String,
    downloaded: u64,
    total: Option<u64>,
}

#[tauri::command]
pub fn get_app_snapshot(state: State<'_, AppState>) -> AppSnapshot {
    state.snapshot()
}

#[tauri::command]
pub fn add_site(input: NewSiteInput, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    state.add_site(input)
}

#[tauri::command]
pub fn remove_site(id: String, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    state.remove_site(&id)
}

#[tauri::command]
pub fn start_service(id: ServiceId, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    state.set_service_status(id, ServiceStatus::Running)
}

#[tauri::command]
pub fn stop_service(id: ServiceId, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    state.set_service_status(id, ServiceStatus::Stopped)
}

#[tauri::command]
pub fn get_stack_catalog() -> Result<StackCatalog, String> {
    let manifest = embedded_manifest().map_err(|error| error.to_string())?;
    Ok(build_catalog(&storage::stack_dir(), &manifest))
}

#[tauri::command]
pub async fn install_stack_component(
    kind: ComponentKind,
    version: String,
    app: AppHandle,
) -> Result<StackCatalog, String> {
    let _guard = InstallGuard::acquire()?;
    let stack_root = storage::stack_dir();

    tauri::async_runtime::spawn_blocking(move || {
        let manifest = embedded_manifest().map_err(|error| error.to_string())?;
        let downloader = HttpDownloader::new();
        let progress_version = version.clone();
        let mut on_progress = move |progress: DownloadProgress| {
            let _ = app.emit(
                "stack-install-progress",
                StackInstallProgress {
                    kind,
                    version: progress_version.clone(),
                    downloaded: progress.downloaded,
                    total: progress.total,
                },
            );
        };

        install_component(
            &manifest,
            kind,
            &version,
            &stack_root,
            &downloader,
            &mut on_progress,
        )
        .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("stack install task failed: {error}"))?
}
