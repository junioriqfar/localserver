use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::{AppSnapshot, AppState};
use localserver_core::database::{
    DatabaseKind, DatabaseStatus, DatabaseStatusEntry,
    initialize_database as initialize_database_core, is_initialized, load_credentials,
};
use localserver_core::domain::service::{ServiceId, ServiceStatus};
use localserver_core::domain::site::NewSiteInput;
use localserver_core::download::{
    ComponentKind, DownloadProgress, HttpDownloader, embedded_manifest,
};
use localserver_core::stack::{StackCatalog, build_catalog, install_component, is_installed};
use localserver_core::storage;

static INSTALL_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static DATABASE_INIT_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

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

struct DatabaseInitGuard;

impl DatabaseInitGuard {
    fn acquire() -> Result<Self, String> {
        DATABASE_INIT_IN_PROGRESS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| "another database initialization is already running".to_string())
    }
}

impl Drop for DatabaseInitGuard {
    fn drop(&mut self) {
        DATABASE_INIT_IN_PROGRESS.store(false, Ordering::SeqCst);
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

#[tauri::command]
pub fn get_database_status() -> Result<DatabaseStatus, String> {
    database_status()
}

#[tauri::command]
pub async fn initialize_database(
    kind: DatabaseKind,
    version: String,
) -> Result<DatabaseStatus, String> {
    let _guard = DatabaseInitGuard::acquire()?;
    let manifest = embedded_manifest().map_err(|error| error.to_string())?;
    let stack_root = storage::stack_dir();
    let data_root = storage::data_dir();

    let component = manifest
        .components
        .iter()
        .find(|component| {
            component.kind == ComponentKind::from(kind) && component.version == version
        })
        .ok_or_else(|| format!("unknown {kind} version {version}"))?;

    if !is_installed(&stack_root, component) {
        return Err(format!("{kind} {version} is not installed"));
    }

    tauri::async_runtime::spawn_blocking(move || {
        initialize_database_core(kind, &stack_root, &version, &data_root)
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("database initialization task failed: {error}"))??;

    database_status()
}

fn database_status() -> Result<DatabaseStatus, String> {
    let manifest = embedded_manifest().map_err(|error| error.to_string())?;
    let stack_root = storage::stack_dir();
    let data_root = storage::data_dir();
    let credentials = load_credentials(&data_root);

    let databases = [DatabaseKind::Mysql, DatabaseKind::Postgres]
        .into_iter()
        .map(|kind| {
            let installed_version = manifest
                .components
                .iter()
                .find(|component| {
                    component.kind == ComponentKind::from(kind)
                        && is_installed(&stack_root, component)
                })
                .map(|component| component.version.clone());

            DatabaseStatusEntry {
                kind,
                installed: installed_version.is_some(),
                version: installed_version,
                initialized: is_initialized(&data_root, kind),
                credential: credentials.get(kind).cloned(),
            }
        })
        .collect();

    Ok(DatabaseStatus { databases })
}
