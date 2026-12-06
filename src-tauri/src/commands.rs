use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::{AppSnapshot, AppState, VhostStatus, VhostSyncResult};
use localserver_core::database::{
    DatabaseKind, DatabaseProvisioning, DatabaseStatus,
    initialize_database as initialize_database_core,
};
use localserver_core::domain::service::{ServiceId, ServiceStatus};
use localserver_core::domain::site::NewSiteInput;
use localserver_core::download::{
    ComponentKind, DownloadProgress, HttpDownloader, embedded_manifest,
};
use localserver_core::stack::{StackCatalog, build_catalog, install_component, is_installed};
use localserver_core::storage;
use localserver_core::web::{WebServiceKind, WebStatus};

static INSTALL_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static DATABASE_INIT_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static DATABASE_OPERATION_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static WEB_OPERATION_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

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

struct DatabaseOperationGuard;

impl DatabaseOperationGuard {
    fn acquire() -> Result<Self, String> {
        DATABASE_OPERATION_IN_PROGRESS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| "another database start or stop is already running".to_string())
    }
}

impl Drop for DatabaseOperationGuard {
    fn drop(&mut self) {
        DATABASE_OPERATION_IN_PROGRESS.store(false, Ordering::SeqCst);
    }
}

struct WebOperationGuard;

impl WebOperationGuard {
    fn acquire() -> Result<Self, String> {
        WEB_OPERATION_IN_PROGRESS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| "another web service operation is already running".to_string())
    }
}

impl Drop for WebOperationGuard {
    fn drop(&mut self) {
        WEB_OPERATION_IN_PROGRESS.store(false, Ordering::SeqCst);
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
pub fn get_database_status(state: State<'_, AppState>) -> Result<DatabaseStatus, String> {
    state.database_status()
}

#[tauri::command]
pub async fn initialize_database(
    kind: DatabaseKind,
    version: String,
    state: State<'_, AppState>,
) -> Result<DatabaseStatus, String> {
    let _guard = DatabaseInitGuard::acquire()?;
    let manifest = embedded_manifest().map_err(|error| error.to_string())?;
    let stack_root = storage::stack_dir();
    let data_root = storage::data_dir();
    let port = state.database_port(kind);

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
        initialize_database_core(kind, &stack_root, &version, &data_root, port)
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("database initialization task failed: {error}"))??;

    state.database_status()
}

#[tauri::command]
pub async fn start_database(kind: DatabaseKind, app: AppHandle) -> Result<DatabaseStatus, String> {
    let _guard = DatabaseOperationGuard::acquire()?;

    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().start_database(kind))
        .await
        .map_err(|error| format!("database start task failed: {error}"))?
}

#[tauri::command]
pub async fn stop_database(kind: DatabaseKind, app: AppHandle) -> Result<DatabaseStatus, String> {
    let _guard = DatabaseOperationGuard::acquire()?;

    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().stop_database(kind))
        .await
        .map_err(|error| format!("database stop task failed: {error}"))?
}

#[tauri::command]
pub fn update_database_port(
    kind: DatabaseKind,
    port: u16,
    state: State<'_, AppState>,
) -> Result<DatabaseStatus, String> {
    state.update_database_port(kind, port)
}

#[tauri::command]
pub fn get_database_log(
    kind: DatabaseKind,
    max_bytes: Option<usize>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    Ok(state.database_log(kind, max_bytes))
}

#[tauri::command]
pub fn get_database_provisioning(
    state: State<'_, AppState>,
) -> Result<DatabaseProvisioning, String> {
    Ok(state.database_provisioning())
}

#[tauri::command]
pub async fn create_database(
    kind: DatabaseKind,
    database: String,
    username: Option<String>,
    app: AppHandle,
) -> Result<DatabaseProvisioning, String> {
    let _guard = DatabaseOperationGuard::acquire()?;

    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .create_database(kind, &database, username.as_deref())
    })
    .await
    .map_err(|error| format!("database provisioning task failed: {error}"))?
}

#[tauri::command]
pub fn get_web_status(state: State<'_, AppState>) -> Result<WebStatus, String> {
    Ok(state.web_status())
}

#[tauri::command]
pub fn get_vhost_status(state: State<'_, AppState>) -> Result<VhostStatus, String> {
    state.get_vhost_status()
}

#[tauri::command]
pub async fn sync_vhosts(app: AppHandle) -> Result<VhostSyncResult, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().sync_vhosts())
        .await
        .map_err(|error| format!("vhost sync task failed: {error}"))?
}

#[tauri::command]
pub async fn start_web_service(
    kind: WebServiceKind,
    version: Option<String>,
    app: AppHandle,
) -> Result<WebStatus, String> {
    let _guard = WebOperationGuard::acquire()?;

    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().start_web(kind, version))
        .await
        .map_err(|error| format!("web service start task failed: {error}"))?
}

#[tauri::command]
pub async fn stop_web_service(
    kind: WebServiceKind,
    version: Option<String>,
    app: AppHandle,
) -> Result<WebStatus, String> {
    let _guard = WebOperationGuard::acquire()?;

    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().stop_web(kind, version))
        .await
        .map_err(|error| format!("web service stop task failed: {error}"))?
}

#[tauri::command]
pub fn get_web_log(
    kind: WebServiceKind,
    version: Option<String>,
    max_bytes: Option<usize>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    Ok(state.web_log(kind, version.as_deref(), max_bytes))
}

#[tauri::command]
pub fn update_web_ports(
    http_port: u16,
    https_port: u16,
    apache_port: u16,
    state: State<'_, AppState>,
) -> Result<WebStatus, String> {
    let _guard = WebOperationGuard::acquire()?;
    state.update_web_ports(http_port, https_port, apache_port)
}
