use tauri::State;

use crate::state::{AppSnapshot, AppState};
use localserver_core::domain::service::{ServiceId, ServiceStatus};
use localserver_core::domain::site::NewSiteInput;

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
