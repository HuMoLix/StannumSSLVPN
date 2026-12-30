mod autostart;
mod avatar;
mod commands;
mod credentials;
mod tunnel_runtime;
mod updater;

use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use stannum_core::models::CloseAction;
use stannum_core::state::AppState;
use tunnel_runtime::TunnelRuntime;
use updater::UpdaterState;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

fn show_main_window(app: &AppHandle) {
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

    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            let state = app_handle.state::<AppState>();
            let quitting = state.quitting.load(Ordering::SeqCst);
            if quitting {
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
                            rt.disconnect_now(&app_for_stop).await;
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

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "打开主窗口", true, None::<&str>)?;
    let disconnect_item = MenuItem::with_id(app, "disconnect", "断开连接", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出程序", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &disconnect_item, &quit_item])?;

    let tray = TrayIconBuilder::with_id("main-tray")
        .icon(
            app.default_window_icon()
                .expect("default window icon is missing")
                .clone(),
        )
        .tooltip("Stannum SSLVPN")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "disconnect" => {
                let is_remote = app
                    .state::<AppState>()
                    .inner
                    .lock()
                    .map(|c| c.is_remote_session)
                    .unwrap_or(false);
                if is_remote {
                    let app_clone = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let rt = app_clone.state::<TunnelRuntime>();
                        rt.disconnect_now(&app_clone).await;
                    });
                } else if let Ok(mut core) = app.state::<AppState>().inner.lock() {
                    let snap = core.disconnect();
                    let _ = app.emit("state://updated", snap);
                }
            }
            "quit" => {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    let rt = app_clone.state::<TunnelRuntime>();
                    rt.disconnect_now(&app_clone).await;
                    app_clone
                        .state::<AppState>()
                        .quitting
                        .store(true, Ordering::SeqCst);
                    app_clone.exit(0);
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    let _ = app.manage(tray);
    Ok(())
}

fn spawn_telemetry_loop(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(1));
        let maybe_snap = {
            let state = app.state::<AppState>();
            let Ok(mut core) = state.inner.lock() else {
                continue;
            };
            if core.tick() {
                Some(core.snapshot())
            } else {
                None
            }
        };
        if let Some(snap) = maybe_snap {
            let _ = app.emit("state://updated", snap);
        }
    });
}

pub fn run() {
    tauri::Builder::default()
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
            if let (Ok(cfg_dir), Ok(log_dir)) =
                (app.path().app_config_dir(), app.path().app_log_dir())
            {
                if let Ok(mut core) = app.state::<AppState>().inner.lock() {
                    core.configure_dirs(cfg_dir.clone(), log_dir);
                    if credentials::load_into_prefs(&cfg_dir, &mut core.login_prefs) {
                        core.push_log("INFO", "loaded persisted credentials from disk");
                    }
                    core.settings.auto_start = autostart::is_enabled();
                    if std::env::args().any(|a| a == "--autostart") {
                        core.push_log("INFO", "launched via Windows autostart (--autostart)");
                    }
                }
            }
            setup_window(app.handle());
            setup_tray(app.handle())?;
            spawn_telemetry_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::login,
            commands::register,
            commands::remove_server_history,
            commands::logout,
            commands::connect_vpn,
            commands::disconnect_vpn,
            commands::switch_gateway,
            commands::update_settings,
            commands::reset_settings,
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
            commands::admin_toggle_user_status,
            commands::admin_kick_user,
            commands::perform_close_action,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stannum SSLVPN");
}
