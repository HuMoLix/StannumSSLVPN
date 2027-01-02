mod autostart;
mod avatar;
mod commands;
mod credentials;
pub mod i18n;
mod tray;
mod tunnel_runtime;
mod updater;

use std::sync::atomic::Ordering;

use stannum_core::models::CloseAction;
use stannum_core::state::AppState;
use stannum_core::tunnel::{default_recovery_state_path, rollback_persisted_routes};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewWindow, WindowEvent};
use tunnel_runtime::TunnelRuntime;
use updater::UpdaterState;

pub fn apply_app_locale(app: &AppHandle, setting: &str) {
    let loc = i18n::AppLocale::resolve(setting);
    tray::sync_tray(app);
    if let Some(rules_win) = app.get_webview_window("split-rules") {
        let _ = rules_win.set_title(loc.win_title_split_rules());
    }
    if let Some(admin_win) = app.get_webview_window("admin") {
        let _ = admin_win.set_title(loc.win_title_admin());
    }
}

/// Explicitly requests Windows 11 DWM rounded corners on borderless non-resizable windows
/// (Win11 does not auto-round windows without `WS_CAPTION`/`WS_THICKFRAME`), falling back to
/// `CreateRoundRectRgn` if DWM rejects the attribute (e.g. degraded VM graphics composition).
pub fn apply_windows_rounded_corners(window: &WebviewWindow) {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;

        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWCP_ROUND: u32 = 2;

        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: *mut c_void,
                dw_attribute: u32,
                pv_attribute: *const c_void,
                cb_attribute: u32,
            ) -> i32;
        }
        #[link(name = "gdi32")]
        extern "system" {
            fn CreateRoundRectRgn(
                x1: i32,
                y1: i32,
                x2: i32,
                y2: i32,
                w: i32,
                h: i32,
            ) -> *mut c_void;
        }
        #[link(name = "user32")]
        extern "system" {
            fn SetWindowRgn(hwnd: *mut c_void, h_rgn: *mut c_void, b_redraw: i32) -> i32;
        }

        if let Ok(hwnd_raw) = window.hwnd() {
            let hwnd = hwnd_raw.0 as *mut c_void;
            let pref = DWMWCP_ROUND;
            // SAFETY: valid live HWND and 4-byte u32 attribute value.
            let hr = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&pref as *const u32) as *const c_void,
                    std::mem::size_of::<u32>() as u32,
                )
            };
            if hr != 0 {
                if let Ok(size) = window.outer_size() {
                    let scale = window.scale_factor().unwrap_or(1.0);
                    let diameter = (16.0 * scale).round() as i32;
                    // SAFETY: valid live HWND; Windows takes ownership of h_rgn on success.
                    unsafe {
                        let rgn = CreateRoundRectRgn(
                            0,
                            0,
                            size.width as i32 + 1,
                            size.height as i32 + 1,
                            diameter,
                            diameter,
                        );
                        if !rgn.is_null() {
                            let _ = SetWindowRgn(hwnd, rgn, 1);
                        }
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

#[cfg(target_os = "windows")]
fn install_shutdown_ctrl_handler() {
    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;
    const CTRL_CLOSE_EVENT: u32 = 2;
    const CTRL_LOGOFF_EVENT: u32 = 5;
    const CTRL_SHUTDOWN_EVENT: u32 = 6;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }

    unsafe extern "system" fn ctrl_handler(ctrl_type: u32) -> i32 {
        if matches!(
            ctrl_type,
            CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT
        ) {
            let _ = rollback_persisted_routes(&default_recovery_state_path());
        }
        0
    }

    // SAFETY: static extern "system" callback with no borrowed state.
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(ctrl_handler), 1);
    }
}

pub(crate) fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

fn setup_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    apply_windows_rounded_corners(&window);

    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            let state = app_handle.state::<AppState>();
            if state.quitting.load(Ordering::SeqCst) {
                return;
            }

            let (remember, action) = state
                .inner
                .lock()
                .map(|s| (s.settings.remember_close_action, s.settings.close_action))
                .unwrap_or((false, CloseAction::Tray));

            if remember {
                match action {
                    CloseAction::Tray => {
                        api.prevent_close();
                        hide_main_window(&app_handle);
                    }
                    CloseAction::Exit => {
                        let rt = app_handle.state::<TunnelRuntime>().inner().clone();
                        let app_for_stop = app_handle.clone();
                        tauri::async_runtime::block_on(async move {
                            rt.quit_check(&app_for_stop).await;
                        });
                        state.quitting.store(true, Ordering::SeqCst);
                        if let Some(rules_win) = app_handle.get_webview_window("split-rules") {
                            let _ = rules_win.close();
                        }
                        if let Some(admin_win) = app_handle.get_webview_window("admin") {
                            let _ = admin_win.close();
                        }
                    }
                }
            } else {
                api.prevent_close();
                let _ = app_handle.emit("window://close-requested", ());
            }
        }
    });
}

pub fn run() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let _ = rollback_persisted_routes(&default_recovery_state_path());
    #[cfg(target_os = "windows")]
    install_shutdown_ctrl_handler();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .manage(AppState::default())
        .manage(TunnelRuntime::default())
        .manage(UpdaterState::default())
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            stannum_core::paths::ensure_runtime_dirs();
            let data_dir = stannum_core::paths::data_dir();
            let log_dir = stannum_core::paths::logs_dir();
            if let Ok(mut core) = app.state::<AppState>().inner.lock() {
                core.configure_dirs(data_dir.clone(), log_dir);
                if credentials::load_into_prefs(&data_dir, &mut core.login_prefs) {
                    core.push_log("INFO", "loaded persisted credentials from disk");
                }
                if let Some(sess) =
                    stannum_core::session_store::load_session(&data_dir, &core.device.machine_id)
                {
                    if sess.auto_login {
                        core.login_prefs.saved_server = sess.server.clone();
                        core.login_prefs.saved_account = sess.username.clone();
                        core.login_prefs.remember_password = true;
                        core.login_prefs.auto_login = true;
                        core.login_prefs.agreed_terms = true;
                        core.push_log("INFO", "detected persisted auto-login session token on disk");
                    }
                }
                core.settings.auto_start = autostart::is_enabled();
                if std::env::args().any(|a| a == "--autostart") {
                    core.push_log("INFO", "launched via Windows autostart (--autostart)");
                }
            }
            setup_window(app.handle());
            tray::setup_tray(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::login,
            commands::restore_session,
            commands::register,
            commands::remove_server_history,
            commands::trust_server_certificate,
            commands::reject_server_certificate,
            commands::logout,
            commands::connect_vpn,
            commands::disconnect_vpn,
            commands::switch_gateway,
            commands::update_settings,
            commands::reset_settings,
            commands::set_locale,
            commands::load_locale_files,
            commands::change_password,
            commands::unbind_device,
            commands::export_logs,
            commands::check_update,
            commands::install_update,
            commands::get_avatar,
            commands::pick_avatar,
            commands::pick_executable,
            commands::open_split_rules_window,
            commands::open_admin_window,
            commands::get_admin_snapshot,
            commands::admin_generate_licenses,
            commands::admin_revoke_license,
            commands::admin_delete_license,
            commands::admin_edit_user,
            commands::admin_get_traffic_analytics,
            commands::admin_get_behavior_audit,
            commands::admin_get_user_detail,
            commands::admin_revoke_user_license,
            commands::admin_reset_user,
            commands::admin_toggle_user_device_ban,
            commands::admin_remove_user_device,
            commands::admin_toggle_user_status,
            commands::admin_kick_user,
            commands::admin_update_dns,
            commands::perform_close_action,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Stannum SSLVPN");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit) {
            let rt = app_handle.state::<TunnelRuntime>().inner().clone();
            let app_clone = app_handle.clone();
            tauri::async_runtime::block_on(async move {
                rt.quit_check(&app_clone).await;
            });
            let _ = rollback_persisted_routes(&default_recovery_state_path());
        }
    });
}
