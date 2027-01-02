use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use stannum_core::models::AppSnapshot;
use stannum_core::state::{AppState, CoreState};
use stannum_core::tunnel::{
    attach_tun_and_start, check_virtual_adapter_ready, connect_tun, default_recovery_state_path,
    dial_tunnel, rollback_persisted_routes, TunnelDialConfig, TunnelEvent, TunnelHandle,
};
use stannum_protocol::{normalize_server_address, InspectedServerCert, TlsVerificationPolicy};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, watch, Mutex};
use zeroize::Zeroize;

use crate::i18n::AppLocale;

const RECONNECT_BACKOFF_SECS: [u64; 5] = [3, 5, 10, 15, 30];
const MIN_CONNECT_STAGE_DURATION: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelStageEvent {
    pub stage: String,
    pub message: String,
}

async fn ensure_min_connect_stage(started: Instant) {
    let elapsed = started.elapsed();
    if elapsed < MIN_CONNECT_STAGE_DURATION {
        tokio::time::sleep(MIN_CONNECT_STAGE_DURATION - elapsed).await;
    }
}

fn emit_stage(app: &AppHandle, stage: &str, message: &str) {
    let _ = app.emit(
        "tunnel://stage",
        TunnelStageEvent {
            stage: stage.to_string(),
            message: message.to_string(),
        },
    );
}

#[derive(Clone)]
pub struct RemoteCredentials {
    pub server: String,
    pub username: String,
    pub pw_key: [u8; 32],
    pub machine_id: String,
}

impl Drop for RemoteCredentials {
    fn drop(&mut self) {
        self.pw_key.zeroize();
    }
}

#[derive(Clone)]
pub struct ApiSessionContext {
    pub server: String,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub api_enc_pubkey: [u8; 32],
    pub clock_offset_ms: i64,
}

#[derive(Default)]
struct RuntimeInner {
    creds: Option<RemoteCredentials>,
    server_addr: Option<String>,
    access_token: Option<String>,
    refresh_token: Option<String>,
    active_handle: Option<Arc<TunnelHandle>>,
    reconnect_cancel: Option<watch::Sender<bool>>,
    manual_disconnect: bool,
    clock_offset_ms: i64,
    api_enc_pubkey: Option<[u8; 32]>,
    compatible_servers: HashSet<(String, String)>,
    pending_certs: HashMap<String, InspectedServerCert>,
}

#[derive(Default, Clone)]
pub struct TunnelRuntime {
    inner: Arc<Mutex<RuntimeInner>>,
    connecting_guard: Arc<AtomicBool>,
}

struct ConnectingFlagGuard(Arc<AtomicBool>);

impl Drop for ConnectingFlagGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub fn build_tls_policy_for_server(
    _app: &AppHandle,
    core: &CoreState,
    server: &str,
) -> Result<TlsVerificationPolicy, String> {
    core.build_tls_policy_for_server(server)
}

pub fn make_dial_config(
    app: &AppHandle,
    core: &CoreState,
    creds: &RemoteCredentials,
) -> Result<TunnelDialConfig, String> {
    let tls_policy = build_tls_policy_for_server(app, core, &creds.server)?;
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
        engine: core.settings.tunnel_engine,
    })
}

impl TunnelRuntime {
    pub async fn set_credentials(&self, creds: RemoteCredentials) {
        let mut inner = self.inner.lock().await;
        inner.server_addr = Some(creds.server.clone());
        inner.creds = Some(creds);
        inner.manual_disconnect = false;
    }

    pub async fn clear_credentials(&self) {
        let mut inner = self.inner.lock().await;
        inner.creds = None;
        inner.access_token = None;
        inner.refresh_token = None;
    }

    pub async fn update_pw_key(&self, new_pw_key: [u8; 32]) {
        let mut inner = self.inner.lock().await;
        if let Some(ref mut creds) = inner.creds {
            creds.pw_key = new_pw_key;
        }
    }

    pub async fn set_tokens(&self, access_token: String, refresh_token: String) {
        let mut inner = self.inner.lock().await;
        inner.access_token = Some(access_token);
        inner.refresh_token = Some(refresh_token);
    }

    pub async fn set_server_probe_cache(&self, server: String, offset_ms: i64, pk: [u8; 32]) {
        let mut inner = self.inner.lock().await;
        inner.server_addr = Some(server);
        inner.clock_offset_ms = offset_ms;
        inner.api_enc_pubkey = Some(pk);
    }

    pub async fn server_addr(&self) -> Option<String> {
        self.inner.lock().await.server_addr.clone()
    }

    pub async fn api_context(&self) -> Option<ApiSessionContext> {
        let inner = self.inner.lock().await;
        Some(ApiSessionContext {
            server: inner.server_addr.clone()?,
            access_token: inner.access_token.clone(),
            refresh_token: inner.refresh_token.clone(),
            api_enc_pubkey: inner.api_enc_pubkey?,
            clock_offset_ms: inner.clock_offset_ms,
        })
    }

    pub async fn mark_server_compatible(&self, server: &str, server_version: &str) {
        let mut inner = self.inner.lock().await;
        inner
            .compatible_servers
            .insert((server.trim().to_ascii_lowercase(), server_version.trim().to_string()));
    }

    pub async fn is_server_compatible(&self, server: &str, server_version: &str) -> bool {
        let inner = self.inner.lock().await;
        inner
            .compatible_servers
            .contains(&(server.trim().to_ascii_lowercase(), server_version.trim().to_string()))
    }

    pub async fn set_pending_cert(&self, cert: InspectedServerCert) {
        let key = normalize_server_address(&cert.server);
        let mut inner = self.inner.lock().await;
        inner.pending_certs.insert(key, cert);
    }

    pub async fn take_pending_cert(&self, server: &str) -> Option<InspectedServerCert> {
        let key = normalize_server_address(server);
        let mut inner = self.inner.lock().await;
        inner.pending_certs.remove(&key)
    }

    pub async fn clear_pending_cert(&self, server: &str) {
        let key = normalize_server_address(server);
        let mut inner = self.inner.lock().await;
        inner.pending_certs.remove(&key);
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

    /// Destroys any active tunnel session, cancels reconnection, rolls back persisted OS
    /// routes/DNS, and updates UI state to offline.
    pub async fn quit_check(&self, app: &AppHandle) -> AppSnapshot {
        self.cancel_reconnect().await;
        let handle = {
            let mut inner = self.inner.lock().await;
            inner.manual_disconnect = true;
            inner.active_handle.take()
        };
        if let Some(h) = handle {
            h.disconnect().await;
        }
        let _ = rollback_persisted_routes(&default_recovery_state_path());

        let state = app.state::<AppState>();
        let snap = match state.inner.lock() {
            Ok(mut core) => core.apply_remote_disconnected("隧道已销毁", false),
            Err(_) => return AppState::default().inner.lock().unwrap().snapshot(),
        };
        let _ = app.emit("state://updated", &snap);
        crate::tray::sync_tray(app);
        snap
    }

    pub async fn connect(&self, app: AppHandle) -> Result<AppSnapshot, String> {
        if self
            .connecting_guard
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return app
                .state::<AppState>()
                .inner
                .lock()
                .map(|c| c.snapshot())
                .map_err(|_| AppLocale::from_app(&app).err_state_lock().to_string());
        }
        let _guard = ConnectingFlagGuard(self.connecting_guard.clone());

        let loc = AppLocale::from_app(&app);
        self.cancel_reconnect().await;

        let fail_with = |err: String| {
            emit_stage(&app, "", "");
            let state = app.state::<AppState>();
            if let Ok(mut core) = state.inner.lock() {
                let snap = core.apply_remote_disconnected(&err, false);
                let _ = app.emit("state://updated", snap);
            }
            crate::tray::sync_tray(&app);
            Err(err)
        };

        // Stage 1: Check virtual adapter driver / device node (>= 1s display).
        emit_stage(&app, "checking_adapter", loc.connect_stage_checking_adapter());
        let t1 = Instant::now();
        if let Err(err) = check_virtual_adapter_ready() {
            ensure_min_connect_stage(t1).await;
            return fail_with(err);
        }
        ensure_min_connect_stage(t1).await;

        // Stage 2: Resolve credentials, TLS policy, and tunnel configuration (>= 1s display).
        emit_stage(&app, "fetching_config", loc.connect_stage_fetching_config());
        let t2 = Instant::now();
        let creds = {
            let mut inner = self.inner.lock().await;
            inner.manual_disconnect = false;
            inner.creds.clone()
        };
        let Some(creds) = creds else {
            ensure_min_connect_stage(t2).await;
            return fail_with(loc.err_not_connected().to_string());
        };

        let dial_cfg_res: Result<TunnelDialConfig, String> = {
            let state = app.state::<AppState>();
            let res = match state.inner.lock() {
                Ok(core) => make_dial_config(&app, &core, &creds),
                Err(_) => Err(loc.err_state_lock().to_string()),
            };
            res
        };
        let dial_cfg = match dial_cfg_res {
            Ok(cfg) => cfg,
            Err(err) => {
                ensure_min_connect_stage(t2).await;
                return fail_with(err);
            }
        };

        {
            let state = app.state::<AppState>();
            if let Ok(mut core) = state.inner.lock() {
                let snap = core.apply_remote_connecting();
                let _ = app.emit("state://updated", snap);
            };
        }
        crate::tray::sync_tray(&app);
        ensure_min_connect_stage(t2).await;

        // Stage 3: Dial encrypted QUIC / TLS 1.3 TCP tunnel & authenticate (>= 1s display).
        emit_stage(&app, "building_tunnel", loc.connect_stage_building_tunnel());
        let t3 = Instant::now();
        let dialed = match dial_tunnel(&dial_cfg).await {
            Ok(d) => d,
            Err(err) => {
                ensure_min_connect_stage(t3).await;
                return fail_with(err);
            }
        };
        ensure_min_connect_stage(t3).await;

        // Stage 4: Open TUN/Wintun adapter & apply routes/DNS (>= 1s display).
        emit_stage(&app, "configuring_adapter", loc.connect_stage_configuring_adapter());
        let t4 = Instant::now();
        let (event_tx, event_rx) = mpsc::channel::<TunnelEvent>(128);
        let handle = match attach_tun_and_start(dialed, dial_cfg.configure_routes, event_tx).await {
            Ok(h) => Arc::new(h),
            Err(err) => {
                ensure_min_connect_stage(t4).await;
                return fail_with(err);
            }
        };

        {
            let mut inner = self.inner.lock().await;
            inner.active_handle = Some(handle.clone());
        }

        let rt_clone = self.inner.clone();
        let app_clone = app.clone();
        spawn_event_driver(app_clone, rt_clone, event_rx);
        ensure_min_connect_stage(t4).await;

        // Stage 5: Show connected confirmation briefly (>= 1s display).
        emit_stage(&app, "connected", loc.connect_stage_connected());
        let t5 = Instant::now();
        ensure_min_connect_stage(t5).await;
        emit_stage(&app, "", "");

        let state = app.state::<AppState>();
        let snap = state
            .inner
            .lock()
            .map_err(|_| loc.err_state_lock().to_string())?
            .snapshot();
        crate::tray::sync_tray(&app);
        Ok(snap)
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
                crate::tray::sync_tray(app);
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
                crate::tray::sync_tray(app);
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
                    crate::tray::sync_tray(app);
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
                    crate::tray::sync_tray(app);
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
                crate::tray::sync_tray(app);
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
    crate::tray::sync_tray(app);
    None
}
