use std::fs;
use std::sync::Arc;
use std::time::Duration;

use stannum_core::models::AppSnapshot;
use stannum_core::state::{AppState, CoreState};
use stannum_core::tunnel::{connect_tun, TunnelDialConfig, TunnelEvent, TunnelHandle};
use stannum_protocol::{parse_sha256_hex, TlsVerificationPolicy};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, watch, Mutex};

const RECONNECT_BACKOFF_SECS: [u64; 5] = [3, 5, 10, 15, 30];

#[derive(Clone)]
pub struct RemoteCredentials {
    pub server: String,
    pub username: String,
    pub pw_key: [u8; 32],
    pub machine_id: String,
}

#[derive(Default)]
struct RuntimeInner {
    creds: Option<RemoteCredentials>,
    active_handle: Option<Arc<TunnelHandle>>,
    reconnect_cancel: Option<watch::Sender<bool>>,
    manual_disconnect: bool,
}

#[derive(Default, Clone)]
pub struct TunnelRuntime {
    inner: Arc<Mutex<RuntimeInner>>,
}

pub fn build_tls_policy(app: &AppHandle, core: &CoreState) -> Result<TlsVerificationPolicy, String> {
    if !core.settings.tls_verify {
        return Ok(TlsVerificationPolicy::InsecureDevSkipVerify);
    }

    let pinned_sha256 = match core
        .settings
        .tls_cert_sha256
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(hex) => Some(
            parse_sha256_hex(hex).ok_or_else(|| "TLS 证书 SHA-256 指纹格式不正确（需 64 位十六进制）".to_string())?,
        ),
        None => None,
    };

    let custom_ca_pem = app
        .path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("ca.pem"))
        .filter(|p| p.exists())
        .and_then(|p| fs::read(p).ok());

    if let (None, Some(sha256)) = (custom_ca_pem.as_ref(), pinned_sha256) {
        // When a user pins a self-signed server certificate without a CA bundle, verify TLS 1.3 signature + exact pin.
        Ok(TlsVerificationPolicy::PinnedOnly { sha256 })
    } else {
        Ok(TlsVerificationPolicy::StrictWebPki {
            custom_ca_pem,
            pinned_sha256,
        })
    }
}

pub fn make_dial_config(
    app: &AppHandle,
    core: &CoreState,
    creds: &RemoteCredentials,
) -> Result<TunnelDialConfig, String> {
    let tls_policy = build_tls_policy(app, core)?;
    Ok(TunnelDialConfig {
        server: creds.server.clone(),
        username: creds.username.clone(),
        pw_key: creds.pw_key,
        machine_id: creds.machine_id.clone(),
        requested_mtu: core.settings.effective_mtu(),
        enable_padding: true,
        tls_policy,
        allow_tcp_fallback: true,
        configure_routes: true,
    })
}

impl TunnelRuntime {
    pub async fn set_credentials(&self, creds: RemoteCredentials) {
        let mut inner = self.inner.lock().await;
        inner.creds = Some(creds);
        inner.manual_disconnect = false;
    }

    pub async fn clear_credentials(&self) {
        let mut inner = self.inner.lock().await;
        inner.creds = None;
    }

    pub async fn cancel_reconnect(&self) {
        let tx = {
            let mut inner = self.inner.lock().await;
            inner.reconnect_cancel.take()
        };
        if let Some(cancel) = tx {
            let _ = cancel.send(true);
        }
    }

    pub async fn connect(&self, app: AppHandle) -> Result<AppSnapshot, String> {
        self.cancel_reconnect().await;
        let creds = {
            let mut inner = self.inner.lock().await;
            inner.manual_disconnect = false;
            inner
                .creds
                .clone()
                .ok_or_else(|| "请先登录远程网关账号".to_string())?
        };

        let dial_cfg = {
            let state = app.state::<AppState>();
            let core = state
                .inner
                .lock()
                .map_err(|_| "后端状态锁不可用".to_string())?;
            make_dial_config(&app, &core, &creds)?
        };

        {
            let state = app.state::<AppState>();
            if let Ok(mut core) = state.inner.lock() {
                let snap = core.apply_remote_connecting();
                let _ = app.emit("state://updated", snap);
            };
        }

        let (event_tx, event_rx) = mpsc::channel::<TunnelEvent>(128);
        let handle = match connect_tun(dial_cfg, event_tx).await {
            Ok(h) => Arc::new(h),
            Err(err) => {
                let state = app.state::<AppState>();
                if let Ok(mut core) = state.inner.lock() {
                    let snap = core.apply_remote_disconnected(&err, false);
                    let _ = app.emit("state://updated", snap);
                }
                return Err(err);
            }
        };

        {
            let mut inner = self.inner.lock().await;
            inner.active_handle = Some(handle.clone());
        }

        let rt_clone = self.inner.clone();
        let app_clone = app.clone();
        spawn_event_driver(app_clone, rt_clone, event_rx);

        // Wait briefly for the Connected event to populate snapshot before returning to UI.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let state = app.state::<AppState>();
        let snap = state
            .inner
            .lock()
            .map_err(|_| "后端状态锁不可用".to_string())?
            .snapshot();
        Ok(snap)
    }

    pub async fn disconnect_now(&self, app: &AppHandle) -> AppSnapshot {
        self.cancel_reconnect().await;
        let handle = {
            let mut inner = self.inner.lock().await;
            inner.manual_disconnect = true;
            inner.active_handle.take()
        };
        if let Some(h) = handle {
            h.disconnect().await;
        }
        let state = app.state::<AppState>();
        let snap = match state.inner.lock() {
            Ok(mut core) => {
                if core.is_remote_session {
                    core.apply_remote_disconnected("用户断开连接", false)
                } else {
                    core.disconnect()
                }
            }
            Err(_) => return AppState::default().inner.lock().unwrap().snapshot(),
        };
        let _ = app.emit("state://updated", &snap);
        snap
    }
}

fn spawn_event_driver(
    app: AppHandle,
    inner: Arc<Mutex<RuntimeInner>>,
    initial_rx: mpsc::Receiver<TunnelEvent>,
) {
    tokio::spawn(async move {
        let mut current_rx = initial_rx;
        loop {
            let Some((creds, cancel_rx)) = drive_events(&app, &inner, current_rx).await else {
                break;
            };
            let Some(next_rx) = run_reconnect_loop(&app, &inner, creds, cancel_rx).await else {
                break;
            };
            current_rx = next_rx;
        }
    });
}

async fn drive_events(
    app: &AppHandle,
    inner: &Arc<Mutex<RuntimeInner>>,
    mut event_rx: mpsc::Receiver<TunnelEvent>,
) -> Option<(RemoteCredentials, watch::Receiver<bool>)> {
    while let Some(ev) = event_rx.recv().await {
        match ev {
            TunnelEvent::Connected {
                protocol_label,
                auth,
                assigned,
                ..
            } => {
                let state = app.state::<AppState>();
                if let Ok(mut core) = state.inner.lock() {
                    let snap = core.apply_remote_connected(&protocol_label, &auth, &assigned);
                    let _ = app.emit("state://updated", snap);
                };
            }
            TunnelEvent::Telemetry(tel) => {
                let state = app.state::<AppState>();
                if let Ok(mut core) = state.inner.lock() {
                    let snap = core.apply_remote_telemetry(&tel);
                    let _ = app.emit("state://updated", snap);
                };
            }
            TunnelEvent::QuotaUpdated(quota) => {
                let state = app.state::<AppState>();
                if let Ok(mut core) = state.inner.lock() {
                    let snap = core.apply_remote_quota(&quota);
                    let _ = app.emit("state://updated", snap);
                };
            }
            TunnelEvent::Kicked(reason) => {
                let mut guard = inner.lock().await;
                guard.active_handle = None;
                guard.manual_disconnect = true;
                drop(guard);

                let state = app.state::<AppState>();
                if let Ok(mut core) = state.inner.lock() {
                    let snap = core.apply_remote_disconnected(&reason, false);
                    let _ = app.emit("state://updated", snap);
                };
                return None;
            }
            TunnelEvent::Disconnected { reason, unexpected } => {
                let (should_reconnect, creds) = {
                    let mut guard = inner.lock().await;
                    guard.active_handle = None;
                    let can_retry = unexpected && !guard.manual_disconnect && guard.creds.is_some();
                    (can_retry, guard.creds.clone())
                };

                let auto_reconnect_enabled = app
                    .state::<AppState>()
                    .inner
                    .lock()
                    .map(|c| c.authenticated && c.settings.auto_reconnect && c.device.bound)
                    .unwrap_or(false);

                if should_reconnect && auto_reconnect_enabled {
                    let state = app.state::<AppState>();
                    if let Ok(mut core) = state.inner.lock() {
                        let snap = core.apply_remote_disconnected(&reason, true);
                        let _ = app.emit("state://updated", snap);
                    };
                    if let Some(creds) = creds {
                        let (cancel_tx, cancel_rx) = watch::channel(false);
                        let mut guard = inner.lock().await;
                        guard.reconnect_cancel = Some(cancel_tx);
                        drop(guard);
                        return Some((creds, cancel_rx));
                    }
                    return None;
                } else {
                    let state = app.state::<AppState>();
                    if let Ok(mut core) = state.inner.lock() {
                        let snap = core.apply_remote_disconnected(&reason, false);
                        let _ = app.emit("state://updated", snap);
                    };
                    return None;
                }
            }
        }
    }
    None
}

async fn run_reconnect_loop(
    app: &AppHandle,
    inner: &Arc<Mutex<RuntimeInner>>,
    creds: RemoteCredentials,
    mut cancel_rx: watch::Receiver<bool>,
) -> Option<mpsc::Receiver<TunnelEvent>> {
    for (idx, delay) in RECONNECT_BACKOFF_SECS.iter().enumerate() {
        tokio::select! {
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    return None;
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(*delay)) => {}
        }

        let dial_cfg = {
            let state = app.state::<AppState>();
            let Ok(core) = state.inner.lock() else {
                return None;
            };
            if !core.authenticated || !core.settings.auto_reconnect {
                let snap = core.snapshot();
                drop(core);
                let _ = app.emit("state://updated", snap);
                return None;
            }
            match make_dial_config(app, &core, &creds) {
                Ok(cfg) => cfg,
                Err(_) => return None,
            }
        };

        let (event_tx, event_rx) = mpsc::channel::<TunnelEvent>(128);
        if let Ok(handle) = connect_tun(dial_cfg, event_tx).await {
            let handle = Arc::new(handle);
            {
                let mut guard = inner.lock().await;
                if guard.manual_disconnect {
                    drop(guard);
                    handle.disconnect().await;
                    return None;
                }
                guard.active_handle = Some(handle);
                guard.reconnect_cancel = None;
            }
            if let Ok(mut core) = app.state::<AppState>().inner.lock() {
                core.push_log(
                    "INFO",
                    &format!("remote auto-reconnect attempt #{} succeeded", idx + 1),
                );
            };
            return Some(event_rx);
        }
    }

    let mut guard = inner.lock().await;
    guard.reconnect_cancel = None;
    drop(guard);

    if let Ok(mut core) = app.state::<AppState>().inner.lock() {
        let snap = core.apply_remote_disconnected("自动重连失败，请检查网络或证书配置", false);
        let _ = app.emit("state://updated", snap);
    };
    None
}
