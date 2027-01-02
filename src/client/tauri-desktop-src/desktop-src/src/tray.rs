use std::sync::atomic::Ordering;
use std::sync::Mutex;

use stannum_core::models::ConnectionStatus;
use stannum_core::state::AppState;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::i18n::AppLocale;
use crate::tunnel_runtime::TunnelRuntime;

pub const TRAY_ID: &str = "main-tray";
const TRAY_ICON_SIZE: u32 = 64;
const CONNECTED_LOGO_SIZE: u32 = 54;
const CONNECTED_LOGO_OFFSET: u32 = (TRAY_ICON_SIZE - CONNECTED_LOGO_SIZE) / 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayActionKind {
    None,
    Connect { enabled: bool },
    Disconnect { enabled: bool },
}

pub fn resolve_tray_action(authenticated: bool, status: ConnectionStatus) -> TrayActionKind {
    if !authenticated {
        return TrayActionKind::None;
    }
    match status {
        ConnectionStatus::Offline => TrayActionKind::Connect { enabled: true },
        ConnectionStatus::Connecting => TrayActionKind::Connect { enabled: false },
        ConnectionStatus::Online => TrayActionKind::Disconnect { enabled: true },
        ConnectionStatus::Disconnecting => TrayActionKind::Disconnect { enabled: false },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TrayAppliedState {
    authenticated: bool,
    status: ConnectionStatus,
    locale: AppLocale,
}

pub struct TrayController {
    offline_icon: Image<'static>,
    connected_icon: Image<'static>,
    last_applied: Mutex<Option<TrayAppliedState>>,
}

/// Resamples RGBA bytes into `dw x dh` using premultiplied-alpha area averaging when downscaling
/// and bilinear interpolation when upscaling.
fn resample_rgba(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut dst = vec![0u8; (dw * dh * 4) as usize];
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 || src.len() < (sw * sh * 4) as usize {
        return dst;
    }
    let scale_x = sw as f32 / dw as f32;
    let scale_y = sh as f32 / dh as f32;

    if sw >= dw && sh >= dh {
        for dy in 0..dh {
            let y0 = dy as f32 * scale_y;
            let y1 = (dy + 1) as f32 * scale_y;
            let iy0 = y0.floor() as u32;
            let iy1 = y1.ceil().min(sh as f32) as u32;
            for dx in 0..dw {
                let x0 = dx as f32 * scale_x;
                let x1 = (dx + 1) as f32 * scale_x;
                let ix0 = x0.floor() as u32;
                let ix1 = x1.ceil().min(sw as f32) as u32;

                let mut pr = 0.0f32;
                let mut pg = 0.0f32;
                let mut pb = 0.0f32;
                let mut pa = 0.0f32;
                let mut weight_sum = 0.0f32;

                for sy in iy0..iy1 {
                    let wy = (y1.min((sy + 1) as f32) - y0.max(sy as f32)).max(0.0);
                    for sx in ix0..ix1 {
                        let wx = (x1.min((sx + 1) as f32) - x0.max(sx as f32)).max(0.0);
                        let w = wx * wy;
                        if w <= 0.0 {
                            continue;
                        }
                        let si = ((sy * sw + sx) * 4) as usize;
                        let a = src[si + 3] as f32 / 255.0;
                        pr += (src[si] as f32) * a * w;
                        pg += (src[si + 1] as f32) * a * w;
                        pb += (src[si + 2] as f32) * a * w;
                        pa += a * w;
                        weight_sum += w;
                    }
                }

                let di = ((dy * dw + dx) * 4) as usize;
                if pa > 1e-6 && weight_sum > 1e-6 {
                    dst[di] = (pr / pa).clamp(0.0, 255.0).round() as u8;
                    dst[di + 1] = (pg / pa).clamp(0.0, 255.0).round() as u8;
                    dst[di + 2] = (pb / pa).clamp(0.0, 255.0).round() as u8;
                    dst[di + 3] = ((pa / weight_sum) * 255.0).clamp(0.0, 255.0).round() as u8;
                }
            }
        }
        return dst;
    }

    for dy in 0..dh {
        let fy = ((dy as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = fy.floor() as u32;
        let y1 = (y0 + 1).min(sh - 1);
        let ty = fy - y0 as f32;
        for dx in 0..dw {
            let fx = ((dx as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = fx.floor() as u32;
            let x1 = (x0 + 1).min(sw - 1);
            let tx = fx - x0 as f32;

            let sample = |sx: u32, sy: u32| -> [f32; 4] {
                let si = ((sy * sw + sx) * 4) as usize;
                let a = src[si + 3] as f32 / 255.0;
                [src[si] as f32 * a, src[si + 1] as f32 * a, src[si + 2] as f32 * a, a]
            };
            let p00 = sample(x0, y0);
            let p10 = sample(x1, y0);
            let p01 = sample(x0, y1);
            let p11 = sample(x1, y1);

            let lerp = |c: usize| -> f32 {
                let top = p00[c] * (1.0 - tx) + p10[c] * tx;
                let bot = p01[c] * (1.0 - tx) + p11[c] * tx;
                top * (1.0 - ty) + bot * ty
            };
            let pa = lerp(3);
            let di = ((dy * dw + dx) * 4) as usize;
            if pa > 1e-6 {
                dst[di] = (lerp(0) / pa).clamp(0.0, 255.0).round() as u8;
                dst[di + 1] = (lerp(1) / pa).clamp(0.0, 255.0).round() as u8;
                dst[di + 2] = (lerp(2) / pa).clamp(0.0, 255.0).round() as u8;
                dst[di + 3] = (pa * 255.0).clamp(0.0, 255.0).round() as u8;
            }
        }
    }
    dst
}

fn sd_rounded_box(px: f32, py: f32, half_extent: f32, radius: f32) -> f32 {
    let qx = px.abs() - (half_extent - radius);
    let qy = py.abs() - (half_extent - radius);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - radius
}

/// Builds a neutral grayscale 64x64 tray icon indicating disconnected / unauthenticated state.
pub fn build_offline_icon(src_rgba: &[u8], sw: u32, sh: u32) -> Image<'static> {
    let mut rgba = resample_rgba(src_rgba, sw, sh, TRAY_ICON_SIZE, TRAY_ICON_SIZE);
    for px in rgba.chunks_exact_mut(4) {
        if px[3] > 0 {
            let luma = 0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32;
            let gray = (luma * 0.82 + 28.0).clamp(0.0, 232.0).round() as u8;
            px[0] = gray;
            px[1] = gray;
            px[2] = gray;
        }
    }
    Image::new_owned(rgba, TRAY_ICON_SIZE, TRAY_ICON_SIZE)
}

/// Builds a 64x64 tray icon with the original color logo centered inside a crisp emerald ring.
pub fn build_connected_icon(src_rgba: &[u8], sw: u32, sh: u32) -> Image<'static> {
    let mut canvas = vec![0u8; (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize];
    let logo = resample_rgba(src_rgba, sw, sh, CONNECTED_LOGO_SIZE, CONNECTED_LOGO_SIZE);

    for ly in 0..CONNECTED_LOGO_SIZE {
        for lx in 0..CONNECTED_LOGO_SIZE {
            let si = ((ly * CONNECTED_LOGO_SIZE + lx) * 4) as usize;
            let di = (((ly + CONNECTED_LOGO_OFFSET) * TRAY_ICON_SIZE + (lx + CONNECTED_LOGO_OFFSET)) * 4)
                as usize;
            canvas[di..di + 4].copy_from_slice(&logo[si..si + 4]);
        }
    }

    // Smooth anti-aliased #22C55E rounded-square ring hugging the centered logo.
    const RING_R: f32 = 34.0;
    const RING_G: f32 = 197.0;
    const RING_B: f32 = 94.0;
    let center = TRAY_ICON_SIZE as f32 * 0.5;
    for y in 0..TRAY_ICON_SIZE {
        for x in 0..TRAY_ICON_SIZE {
            let px = x as f32 + 0.5 - center;
            let py = y as f32 + 0.5 - center;
            let sdf = sd_rounded_box(px, py, 31.2, 17.5);
            let outer = (0.6 - sdf).clamp(0.0, 1.0);
            let inner = (sdf + 5.2).clamp(0.0, 1.0);
            let ring_a = (outer * inner).clamp(0.0, 1.0);
            if ring_a <= 0.0 {
                continue;
            }
            let di = ((y * TRAY_ICON_SIZE + x) * 4) as usize;
            let dst_a = canvas[di + 3] as f32 / 255.0;
            let out_a = ring_a + dst_a * (1.0 - ring_a);
            if out_a > 1e-6 {
                canvas[di] = ((RING_R * ring_a + canvas[di] as f32 * dst_a * (1.0 - ring_a)) / out_a)
                    .clamp(0.0, 255.0)
                    .round() as u8;
                canvas[di + 1] =
                    ((RING_G * ring_a + canvas[di + 1] as f32 * dst_a * (1.0 - ring_a)) / out_a)
                        .clamp(0.0, 255.0)
                        .round() as u8;
                canvas[di + 2] =
                    ((RING_B * ring_a + canvas[di + 2] as f32 * dst_a * (1.0 - ring_a)) / out_a)
                        .clamp(0.0, 255.0)
                        .round() as u8;
                canvas[di + 3] = (out_a * 255.0).clamp(0.0, 255.0).round() as u8;
            }
        }
    }

    Image::new_owned(canvas, TRAY_ICON_SIZE, TRAY_ICON_SIZE)
}

fn build_menu(app: &AppHandle, action: TrayActionKind, locale: AppLocale) -> tauri::Result<Menu<Wry>> {
    let show_item = MenuItem::with_id(app, "show", locale.tray_show(), true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", locale.tray_quit(), true, None::<&str>)?;

    match action {
        TrayActionKind::None => Menu::with_items(app, &[&show_item, &quit_item]),
        TrayActionKind::Connect { enabled } => {
            let label = if enabled {
                locale.tray_connect()
            } else {
                locale.tray_connecting()
            };
            let item = MenuItem::with_id(app, "connect", label, enabled, None::<&str>)?;
            Menu::with_items(app, &[&show_item, &item, &quit_item])
        }
        TrayActionKind::Disconnect { enabled } => {
            let item =
                MenuItem::with_id(app, "disconnect", locale.tray_disconnect(), enabled, None::<&str>)?;
            Menu::with_items(app, &[&show_item, &item, &quit_item])
        }
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let base_icon = app
        .default_window_icon()
        .expect("default window icon is missing");
    let offline_icon = build_offline_icon(base_icon.rgba(), base_icon.width(), base_icon.height());
    let connected_icon =
        build_connected_icon(base_icon.rgba(), base_icon.width(), base_icon.height());

    let locale = AppLocale::from_app(app);
    let initial_state = TrayAppliedState {
        authenticated: false,
        status: ConnectionStatus::Offline,
        locale,
    };
    let menu = build_menu(app, TrayActionKind::None, locale)?;

    app.manage(TrayController {
        offline_icon: offline_icon.clone(),
        connected_icon,
        last_applied: Mutex::new(Some(initial_state)),
    });

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(offline_icon)
        .tooltip(locale.tray_tooltip(false, ConnectionStatus::Offline))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => crate::show_main_window(app),
            "connect" => {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    let rt = app_clone.state::<TunnelRuntime>();
                    if let Err(err) = rt.connect(app_clone.clone()).await {
                        if let Ok(mut core) = app_clone.state::<AppState>().inner.lock() {
                            core.push_log("WARN", &format!("tray connect failed: {err}"));
                        }
                    }
                });
            }
            "disconnect" => {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    let rt = app_clone.state::<TunnelRuntime>();
                    rt.quit_check(&app_clone).await;
                });
            }
            "quit" => {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    let rt = app_clone.state::<TunnelRuntime>();
                    rt.quit_check(&app_clone).await;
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
                crate::show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    let _ = app.manage(tray);
    Ok(())
}

/// Synchronizes tray icon (gray vs color + green ring), menu actions, and tooltip with live state.
pub fn sync_tray(app: &AppHandle) {
    let (authenticated, status, language) = match app.state::<AppState>().inner.lock() {
        Ok(core) => (
            core.authenticated,
            core.connection.status,
            core.settings.language.clone(),
        ),
        Err(_) => return,
    };
    let locale = AppLocale::resolve(&language);
    let next = TrayAppliedState {
        authenticated,
        status,
        locale,
    };

    let controller = app.state::<TrayController>();
    let prev = {
        let Ok(mut guard) = controller.last_applied.lock() else {
            return;
        };
        if *guard == Some(next) {
            return;
        }
        let old = *guard;
        *guard = Some(next);
        old
    };

    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };

    let next_connected = next.authenticated && next.status == ConnectionStatus::Online;
    let prev_connected = prev
        .map(|p| p.authenticated && p.status == ConnectionStatus::Online)
        .unwrap_or(false);
    if prev.is_none() || next_connected != prev_connected {
        let icon = if next_connected {
            controller.connected_icon.clone()
        } else {
            controller.offline_icon.clone()
        };
        let _ = tray.set_icon(Some(icon));
    }

    let action = resolve_tray_action(next.authenticated, next.status);
    if let Ok(menu) = build_menu(app, action, next.locale) {
        let _ = tray.set_menu(Some(menu));
    }
    let _ = tray.set_tooltip(Some(next.locale.tray_tooltip(next.authenticated, next.status)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_action_state_machine_matches_auth_and_connection_rules() {
        for status in [
            ConnectionStatus::Offline,
            ConnectionStatus::Connecting,
            ConnectionStatus::Online,
            ConnectionStatus::Disconnecting,
        ] {
            assert_eq!(resolve_tray_action(false, status), TrayActionKind::None);
        }

        assert_eq!(
            resolve_tray_action(true, ConnectionStatus::Offline),
            TrayActionKind::Connect { enabled: true }
        );
        assert_eq!(
            resolve_tray_action(true, ConnectionStatus::Connecting),
            TrayActionKind::Connect { enabled: false }
        );
        assert_eq!(
            resolve_tray_action(true, ConnectionStatus::Online),
            TrayActionKind::Disconnect { enabled: true }
        );
        assert_eq!(
            resolve_tray_action(true, ConnectionStatus::Disconnecting),
            TrayActionKind::Disconnect { enabled: false }
        );
    }

    #[test]
    fn offline_icon_is_neutral_grayscale_and_connected_icon_has_green_ring_and_color_logo() {
        let size = 128u32;
        let mut src = vec![0u8; (size * size * 4) as usize];
        for y in 0..size {
            for x in 0..size {
                let i = ((y * size + x) * 4) as usize;
                // Synthetic blue square logo with white band at bottom
                if y < 90 {
                    src[i] = 69;
                    src[i + 1] = 82;
                    src[i + 2] = 223;
                    src[i + 3] = 255;
                } else {
                    src[i] = 255;
                    src[i + 1] = 255;
                    src[i + 2] = 255;
                    src[i + 3] = 255;
                }
            }
        }

        let offline = build_offline_icon(&src, size, size);
        assert_eq!(offline.width(), 64);
        assert_eq!(offline.height(), 64);
        for px in offline.rgba().chunks_exact(4) {
            assert_eq!(px[0], px[1]);
            assert_eq!(px[1], px[2]);
        }

        let connected = build_connected_icon(&src, size, size);
        assert_eq!(connected.width(), 64);
        assert_eq!(connected.height(), 64);
        let rgba = connected.rgba();
        // Top-edge center pixel must be bright emerald green ring.
        let top = ((2 * 64 + 32) * 4) as usize;
        assert!(rgba[top + 1] > rgba[top] + 80, "expected green R/G gap at top ring");
        assert!(rgba[top + 1] > rgba[top + 2] + 40, "expected green G/B gap at top ring");
        assert!(rgba[top + 3] > 200, "expected opaque green ring");
        // Center pixel must preserve the original blue logo.
        let mid = ((24 * 64 + 32) * 4) as usize;
        assert!(rgba[mid + 2] > rgba[mid] + 60, "expected original blue logo in center");
    }
}
