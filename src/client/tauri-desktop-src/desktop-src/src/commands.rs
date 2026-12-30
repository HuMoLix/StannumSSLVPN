use std::sync::atomic::Ordering;

use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Size, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use stannum_core::build_info::APP_VERSION_TAG;
use stannum_core::models::{
    is_admin_role, AdminSnapshot, AppSettings, AppSnapshot, ChangePasswordRequest, CloseAction,
    EditUserRequest, ExportLogResult, GenerateLicensesRequest, LoginRequest, RegisterRequest,
};
use stannum_core::state::{AppState, CoreState};
use stannum_core::tunnel::{authenticate_remote, probe_server_hi};
use stannum_protocol::derive_password_key;

use crate::autostart;
use crate::avatar;
use crate::credentials;
use crate::tunnel_runtime::{self, RemoteCredentials, TunnelRuntime};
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
pub async fn login(
    app: AppHandle,
    req: LoginRequest,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let snap = if CoreState::is_mock_server(&req.server) {
        let mut core = lock_state(&state)?;
        core.is_remote_session = false;
        core.login(req)?
    } else {
        let server = req.server.trim().to_string();
        let account = req.account.trim().to_string();
        if account.is_empty() {
            return Err("请输入账号".to_string());
        }
        if req.password.is_empty() {
            return Err("请输入密码".to_string());
        }
        if !req.agreed_terms {
            return Err("请先阅读并同意用户协议和隐私政策".to_string());
        }
        let pw_key = derive_password_key(&account, &req.password);
        let (machine_id, tls_policy, dial_cfg) = {
            let core = lock_state(&state)?;
            let creds = RemoteCredentials {
                server: server.clone(),
                username: account.clone(),
                pw_key,
                machine_id: core.device.machine_id.clone(),
            };
            let policy = tunnel_runtime::build_tls_policy(&app, &core)?;
            let cfg = tunnel_runtime::make_dial_config(&app, &core, &creds)?;
            (core.device.machine_id.clone(), policy, cfg)
        };

        // Step 1: Verify server identity and client version compatibility via strict TLS 1.3 `/api/hi`
        // BEFORE sending any login authentication packet.
        let _ = app.emit("login://stage", "正在验证 StannumVPN 服务器...");
        let probe = match probe_server_hi(&server, &tls_policy, APP_VERSION_TAG).await {
            Ok(outcome) => outcome,
            Err(err) => {
                if let Ok(mut core) = lock_state(&state) {
                    core.push_log("WARN", &format!("server /api/hi probe failed server={server}: {err}"));
                }
                return Err(err);
            }
        };

        if let Ok(mut core) = lock_state(&state) {
            core.push_log(
                "INFO",
                &format!(
                    "server /api/hi verified name={} version={} transports={:?}",
                    probe.hi.server_name, probe.hi.server_version, probe.hi.transports
                ),
            );
        }

        if probe.update_available {
            let _ = app.emit(
                "server://update-available",
                serde_json::json!({
                    "currentVersion": APP_VERSION_TAG,
                    "latestVersion": probe.latest_version_display,
                    "serverVersion": probe.hi.server_version,
                    "message": probe.update_message.clone().unwrap_or_default(),
                }),
            );
        }

        // Step 2: Only after `/api/hi` succeeds, perform channel-bound STP-1 mutual authentication.
        let _ = app.emit("login://stage", "服务器验证通过，正在安全登录...");
        let auth = authenticate_remote(&dial_cfg).await?;
        tunnel_rt
            .set_credentials(RemoteCredentials {
                server,
                username: account,
                pw_key,
                machine_id,
            })
            .await;
        lock_state(&state)?.apply_remote_login(&req, &auth)
    };
    if let Ok(dir) = app.path().app_config_dir() {
        if let Err(err) = credentials::save_or_clear(&dir, &snap.login_prefs) {
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("WARN", &format!("failed to persist credentials: {err}"));
            }
        }
    }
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
pub async fn logout(
    app: AppHandle,
    clear_saved_password: bool,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    tunnel_rt.disconnect_now(&app).await;
    tunnel_rt.clear_credentials().await;
    let snap = {
        let mut core = lock_state(&state)?;
        core.is_remote_session = false;
        core.logout(clear_saved_password)
    };
    if clear_saved_password {
        if let Ok(dir) = app.path().app_config_dir() {
            credentials::clear_credentials(&dir);
        }
    }
    if let Some(rules_win) = app.get_webview_window("split-rules") {
        let _ = rules_win.close();
    }
    if let Some(admin_win) = app.get_webview_window("admin") {
        let _ = admin_win.close();
    }
    resize_and_center(&app, LOGIN_WIDTH, LOGIN_HEIGHT);
    Ok(snap)
}

#[tauri::command]
pub async fn connect_vpn(
    app: AppHandle,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let is_remote = lock_state(&state)?.is_remote_session;
    if is_remote {
        tunnel_rt.connect(app).await
    } else {
        lock_state(&state)?.connect()
    }
}

#[tauri::command]
pub async fn disconnect_vpn(
    app: AppHandle,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let is_remote = lock_state(&state)?.is_remote_session;
    if is_remote {
        Ok(tunnel_rt.disconnect_now(&app).await)
    } else {
        Ok(lock_state(&state)?.disconnect())
    }
}

#[tauri::command]
pub async fn switch_gateway(
    app: AppHandle,
    host: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let is_remote = lock_state(&state)?.is_remote_session;
    if is_remote {
        tunnel_rt.disconnect_now(&app).await;
    }
    lock_state(&state)?.switch_gateway(host)
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let prev_auto_start = lock_state(&state)?.settings.auto_start;
    if settings.auto_start != prev_auto_start {
        autostart::set_enabled(settings.auto_start)?;
    }
    let snap = lock_state(&state)?.update_settings(settings);
    let _ = app.emit("state://updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn reset_settings(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let next = AppSettings::default();
    let prev_auto_start = lock_state(&state)?.settings.auto_start;
    if next.auto_start != prev_auto_start {
        autostart::set_enabled(next.auto_start)?;
    }
    let snap = lock_state(&state)?.reset_settings();
    let _ = app.emit("state://updated", &snap);
    Ok(snap)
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

#[tauri::command]
pub fn get_avatar(app: AppHandle) -> Result<Option<String>, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("无法获取配置目录：{e}"))?;
    Ok(avatar::load_saved_avatar(&dir))
}

#[tauri::command]
pub async fn pick_avatar(app: AppHandle) -> Result<Option<String>, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("无法获取配置目录：{e}"))?;
    #[cfg(target_os = "windows")]
    let hwnd_owner = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    #[cfg(not(target_os = "windows"))]
    let hwnd_owner = 0isize;
    tauri::async_runtime::spawn_blocking(move || avatar::pick_and_save_avatar(dir, hwnd_owner))
        .await
        .map_err(|e| format!("调用系统文件选择器失败：{e}"))?
}

#[tauri::command]
pub async fn pick_executable(window: WebviewWindow) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    let hwnd_owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(target_os = "windows"))]
    let hwnd_owner = {
        let _ = &window;
        0isize
    };
    tauri::async_runtime::spawn_blocking(move || avatar::pick_executable_name(hwnd_owner))
        .await
        .map_err(|e| format!("调用系统文件选择器失败：{e}"))?
}

#[tauri::command]
pub async fn open_split_rules_window(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("split-rules") {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    // Must run in an async command on Windows: synchronous WebviewWindowBuilder::build()
    // deadlocks WebView2 initialization on the main UI thread.
    match WebviewWindowBuilder::new(
        &app,
        "split-rules",
        WebviewUrl::App("index.html".into()),
    )
    .title("规则代理")
    .inner_size(560.0, 480.0)
    .resizable(false)
    .maximizable(false)
    .minimizable(true)
    .decorations(false)
    .center()
    .build()
    {
        Ok(_) => Ok(()),
        Err(tauri::Error::WebviewLabelAlreadyExists(_)) => {
            if let Some(existing) = app.get_webview_window("split-rules") {
                let _ = existing.show();
                let _ = existing.unminimize();
                let _ = existing.set_focus();
            }
            Ok(())
        }
        Err(e) => Err(format!("打开规则代理窗口失败：{e}")),
    }
}

#[tauri::command]
pub async fn open_admin_window(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    {
        let core = lock_state(&state)?;
        if !core.authenticated || !is_admin_role(&core.profile.role) {
            return Err("无权访问管理面板".to_string());
        }
    }

    if let Some(existing) = app.get_webview_window("admin") {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    // Must run in an async command on Windows to avoid WebView2 initialization deadlock.
    match WebviewWindowBuilder::new(&app, "admin", WebviewUrl::App("index.html".into()))
        .title("管理面板")
        .inner_size(860.0, 580.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(true)
        .decorations(false)
        .center()
        .build()
    {
        Ok(_) => Ok(()),
        Err(tauri::Error::WebviewLabelAlreadyExists(_)) => {
            if let Some(existing) = app.get_webview_window("admin") {
                let _ = existing.show();
                let _ = existing.unminimize();
                let _ = existing.set_focus();
            }
            Ok(())
        }
        Err(e) => Err(format!("打开管理面板窗口失败：{e}")),
    }
}

fn emit_admin_and_app(app: &AppHandle, admin_snap: &AdminSnapshot, app_snap: &AppSnapshot) {
    let _ = app.emit("admin://updated", admin_snap);
    let _ = app.emit("state://updated", app_snap);
}

#[tauri::command]
pub fn get_admin_snapshot(state: State<'_, AppState>) -> Result<AdminSnapshot, String> {
    lock_state(&state)?.admin_snapshot()
}

#[tauri::command]
pub fn admin_generate_licenses(
    app: AppHandle,
    req: GenerateLicensesRequest,
    state: State<'_, AppState>,
) -> Result<AdminSnapshot, String> {
    let (admin_snap, app_snap) = {
        let mut core = lock_state(&state)?;
        let a = core.admin_generate_licenses(req)?;
        let s = core.snapshot();
        (a, s)
    };
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub fn admin_revoke_license(
    app: AppHandle,
    code: String,
    state: State<'_, AppState>,
) -> Result<AdminSnapshot, String> {
    let (admin_snap, app_snap) = {
        let mut core = lock_state(&state)?;
        let a = core.admin_revoke_license(&code)?;
        let s = core.snapshot();
        (a, s)
    };
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub fn admin_delete_license(
    app: AppHandle,
    code: String,
    state: State<'_, AppState>,
) -> Result<AdminSnapshot, String> {
    let (admin_snap, app_snap) = {
        let mut core = lock_state(&state)?;
        let a = core.admin_delete_license(&code)?;
        let s = core.snapshot();
        (a, s)
    };
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub fn admin_edit_user(
    app: AppHandle,
    req: EditUserRequest,
    state: State<'_, AppState>,
) -> Result<AdminSnapshot, String> {
    let (admin_snap, app_snap) = {
        let mut core = lock_state(&state)?;
        let a = core.admin_edit_user(req)?;
        let s = core.snapshot();
        (a, s)
    };
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub fn admin_toggle_user_status(
    app: AppHandle,
    username: String,
    state: State<'_, AppState>,
) -> Result<AdminSnapshot, String> {
    let (admin_snap, app_snap) = {
        let mut core = lock_state(&state)?;
        let a = core.admin_toggle_user_status(&username)?;
        let s = core.snapshot();
        (a, s)
    };
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub fn admin_kick_user(
    app: AppHandle,
    username: String,
    state: State<'_, AppState>,
) -> Result<AdminSnapshot, String> {
    let (admin_snap, app_snap) = {
        let mut core = lock_state(&state)?;
        let a = core.admin_kick_user(&username)?;
        let s = core.snapshot();
        (a, s)
    };
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn perform_close_action(
    app: AppHandle,
    action: CloseAction,
    remember: bool,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<(), String> {
    if remember {
        let mut core = lock_state(&state)?;
        let mut next = core.settings.clone();
        next.close_action = action;
        next.remember_close_action = true;
        let _ = core.update_settings(next);
    }

    match action {
        CloseAction::Tray => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        CloseAction::Exit => {
            tunnel_rt.disconnect_now(&app).await;
            state.quitting.store(true, Ordering::SeqCst);
            app.exit(0);
        }
    }
    Ok(())
}
