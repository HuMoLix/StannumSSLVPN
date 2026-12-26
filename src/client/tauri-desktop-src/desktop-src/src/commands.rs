use tauri::{AppHandle, LogicalSize, Manager, Size, State};

use stannum_core::models::{
    AppSettings, AppSnapshot, ChangePasswordRequest, ExportLogResult, LoginRequest,
    RegisterRequest,
};
use stannum_core::state::{AppState, CoreState};

use crate::autostart;
use crate::updater::{self, UpdaterCheckResult, UpdaterState};

pub const LOGIN_WIDTH: f64 = 800.0;
pub const LOGIN_HEIGHT: f64 = 600.0;
pub const MAIN_WIDTH: f64 = 800.0;
pub const MAIN_HEIGHT: f64 = 600.0;

fn resize_and_center(app: &AppHandle, width: f64, height: f64) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_size(Size::Logical(LogicalSize::new(width, height)));
        let _ = window.center();
    }
}

fn lock_state<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, CoreState>, String> {
    state
        .inner
        .lock()
        .map_err(|_| "后端状态锁不可用".to_string())
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    Ok(lock_state(&state)?.snapshot())
}

#[tauri::command]
pub fn login(
    app: AppHandle,
    req: LoginRequest,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let snap = lock_state(&state)?.login(req)?;
    resize_and_center(&app, MAIN_WIDTH, MAIN_HEIGHT);
    Ok(snap)
}

#[tauri::command]
pub fn register(
    req: RegisterRequest,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    lock_state(&state)?.register(req)
}

#[tauri::command]
pub fn remove_server_history(
    host: String,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    Ok(lock_state(&state)?.remove_server_history(&host))
}

#[tauri::command]
pub fn logout(
    app: AppHandle,
    clear_saved_password: bool,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let snap = lock_state(&state)?.logout(clear_saved_password);
    resize_and_center(&app, LOGIN_WIDTH, LOGIN_HEIGHT);
    Ok(snap)
}

#[tauri::command]
pub fn connect_vpn(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    lock_state(&state)?.connect()
}

#[tauri::command]
pub fn disconnect_vpn(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    Ok(lock_state(&state)?.disconnect())
}

#[tauri::command]
pub fn switch_gateway(host: String, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    lock_state(&state)?.switch_gateway(host)
}

#[tauri::command]
pub fn update_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let prev_auto_start = lock_state(&state)?.settings.auto_start;
    if settings.auto_start != prev_auto_start {
        autostart::set_enabled(settings.auto_start)?;
    }
    Ok(lock_state(&state)?.update_settings(settings))
}

#[tauri::command]
pub fn reset_settings(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let next = AppSettings::default();
    let prev_auto_start = lock_state(&state)?.settings.auto_start;
    if next.auto_start != prev_auto_start {
        autostart::set_enabled(next.auto_start)?;
    }
    Ok(lock_state(&state)?.reset_settings())
}

#[tauri::command]
pub fn change_password(
    req: ChangePasswordRequest,
    state: State<'_, AppState>,
) -> Result<(), String> {
    lock_state(&state)?.change_password(req)
}

#[tauri::command]
pub fn unbind_device(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    lock_state(&state)?.unbind_device()
}

#[tauri::command]
pub fn export_logs(state: State<'_, AppState>) -> Result<ExportLogResult, String> {
    lock_state(&state)?.export_logs()
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    updater_state: State<'_, UpdaterState>,
) -> Result<UpdaterCheckResult, String> {
    updater::check_for_update(&app, &updater_state).await
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    updater_state: State<'_, UpdaterState>,
) -> Result<(), String> {
    updater::install_pending_update(&app, &updater_state).await
}
