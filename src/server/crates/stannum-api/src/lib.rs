pub mod dto;
pub mod error;
pub mod metrics;
pub mod middleware;
pub mod openapi;
pub mod response;
pub mod routes;
pub mod state;

use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use async_trait::async_trait;
use axum::extract::ConnectInfo;
use axum::Router;
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto;
use stannum_app::{RuntimeMetricsSnapshot, TunnelControlPort};
use stannum_domain::{
    is_infinite_duration, is_infinite_traffic, now_unix_secs, role_max_devices, SessionRecord,
    SessionStatus, UserStatus, ROLE_BANNED,
};
use stannum_infra::{Database, InfraRuntime, ServerConfig};
use stannum_protocol::{
    api_channel_binding_context, api_channel_binding_label, compute_client_auth_proof,
    compute_server_auth_proof, constant_time_eq, encode_hex, random_nonce, AuthRequest,
    ServerEnvelopeKeypair,
};
use stannum_tunnel::{
    HttpsStreamHandler, PrefixedStream, RunningServer, SessionRegistry, TunnelAuthBackend,
    TunnelServer, TunnelServerConfig, VerifiedUser,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_rustls::server::TlsStream;
use tower_service::Service;
use tracing::{debug, info, warn};

pub use state::{ApiState, NonceReplayCache, TlsChannelBinding};
pub use stannum_tunnel::init;

pub fn build_router(state: ApiState) -> Router {
    routes::build_router(state)
}

#[derive(Debug, Clone)]
struct CachedUserQuota {
    remaining_bytes: i128,
    unlimited: bool,
    pending_deducted: u64,
    banned: bool,
}

/// Adapts `stannum-infra`'s database to `stannum-tunnel`'s synchronous auth/quota hook.
/// Per-packet quota deductions execute purely in memory and flush atomically to SQLite
/// every 2s (via `get_quota`) and immediately on session close (`flush_quota`).
pub struct DbTunnelAuthAdapter {
    db: Arc<Database>,
    quota_cache: Mutex<HashMap<String, CachedUserQuota>>,
}

impl DbTunnelAuthAdapter {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            quota_cache: Mutex::new(HashMap::new()),
        }
    }

    fn prime_cache(
        &self,
        username: &str,
        remaining_bytes: i128,
        unlimited: bool,
        banned: bool,
    ) {
        if let Ok(mut guard) = self.quota_cache.lock() {
            let pending = guard
                .get(username)
                .map(|e| e.pending_deducted)
                .unwrap_or(0);
            guard.insert(
                username.to_string(),
                CachedUserQuota {
                    remaining_bytes: remaining_bytes.saturating_sub(pending as i128),
                    unlimited,
                    pending_deducted: pending,
                    banned,
                },
            );
        }
    }
}

impl TunnelAuthBackend for DbTunnelAuthAdapter {
    fn verify_channel_bound_auth(
        &self,
        req: &AuthRequest,
        channel_binding: &[u8; 32],
        server_nonce: &[u8; 32],
    ) -> Result<VerifiedUser, String> {
        let user = self
            .db
            .find_user_sync(&req.username)
            .map_err(|_| "用户认证服务不可用".to_string())?
            .ok_or_else(|| "账号或密码错误".to_string())?;

        let expected = compute_client_auth_proof(
            &user.pw_key,
            channel_binding,
            server_nonce,
            &req.client_nonce,
            &req.machine_id,
        );
        if !constant_time_eq(&expected, &req.auth_proof) {
            return Err("账号或密码错误".to_string());
        }
        if user.role == ROLE_BANNED || user.status == UserStatus::Disabled {
            return Err("该用户已经在该服务器上被封禁，请联系管理员".to_string());
        }
        if !is_infinite_duration(user.days_remaining) && user.days_remaining <= 0 {
            return Err("账号有效期已到期或为负，请联系管理员续期".to_string());
        }
        if !is_infinite_traffic(user.remaining_bytes) && user.remaining_bytes <= 0 {
            return Err("账号剩余流量不足，请续费或联系管理员".to_string());
        }
        let mid = req.machine_id.trim();
        if !mid.is_empty() {
            if let Some(dev) = user.devices.iter().find(|d| d.device_hash == mid) {
                if dev.is_banned {
                    return Err("该设备已被封禁，请联系管理员".to_string());
                }
            } else if let Some(limit) = role_max_devices(&user.role) {
                if user.devices.len() as u32 >= limit {
                    return Err(format!(
                        "已达到当前角色允许绑定的最大设备数（{}/{}），请先解绑旧设备或联系管理员",
                        user.devices.len(),
                        limit
                    ));
                }
            }
        }

        let is_unl = is_infinite_traffic(user.remaining_bytes);
        self.prime_cache(&user.username, user.remaining_bytes, is_unl, false);

        let server_proof = compute_server_auth_proof(
            &user.pw_key,
            channel_binding,
            &req.client_nonce,
            server_nonce,
        );
        let speed_limit_mbs = user.effective_speed_mbs();
        let bound_device_count = user.devices.len() as u32;
        Ok(VerifiedUser {
            username: user.username,
            server_proof,
            role: user.role,
            unlimited: is_unl,
            remaining_bytes: user.remaining_bytes,
            days_remaining: user.days_remaining,
            expires_at: user.expires_at,
            speed_limit_mbs,
            max_device_count: user.max_device_count,
            bound_device_count,
            unbind_quota: user.unbind_quota,
            unbind_remaining: user.unbind_remaining,
        })
    }

    fn deduct_quota(&self, username: &str, bytes: u64) -> (i128, bool, bool) {
        if let Ok(mut guard) = self.quota_cache.lock() {
            if let Some(entry) = guard.get_mut(username) {
                if entry.banned {
                    return (0, false, true);
                }
                if entry.unlimited {
                    return (entry.remaining_bytes, true, false);
                }
                entry.remaining_bytes = entry.remaining_bytes.saturating_sub(bytes as i128);
                entry.pending_deducted = entry.pending_deducted.saturating_add(bytes);
                let exhausted = entry.remaining_bytes <= 0;
                return (entry.remaining_bytes, false, exhausted);
            }
        }
        // Cache miss (rare): load once from SQLite and apply deduction in memory.
        let Some((rem, unl, _speed, banned)) = self.db.deduct_user_quota_batch_sync(username, 0)
        else {
            return (0, false, true);
        };
        if banned {
            self.prime_cache(username, 0, false, true);
            return (0, false, true);
        }
        if unl {
            self.prime_cache(username, rem, true, false);
            return (rem, true, false);
        }
        let next_rem = rem.saturating_sub(bytes as i128);
        if let Ok(mut guard) = self.quota_cache.lock() {
            guard.insert(
                username.to_string(),
                CachedUserQuota {
                    remaining_bytes: next_rem,
                    unlimited: false,
                    pending_deducted: bytes,
                    banned: false,
                },
            );
        }
        (next_rem, false, next_rem <= 0)
    }

    fn get_quota(&self, username: &str) -> (i128, bool, Option<u32>) {
        let pending = self
            .quota_cache
            .lock()
            .ok()
            .and_then(|mut g| {
                g.get_mut(username)
                    .map(|e| std::mem::take(&mut e.pending_deducted))
            })
            .unwrap_or(0);
        let Some((rem, unl, speed, banned)) =
            self.db.deduct_user_quota_batch_sync(username, pending)
        else {
            if let Ok(mut g) = self.quota_cache.lock() {
                g.remove(username);
            }
            return (0, false, None);
        };
        if let Ok(mut g) = self.quota_cache.lock() {
            let extra_pending = g
                .get(username)
                .map(|e| e.pending_deducted)
                .unwrap_or(0);
            g.insert(
                username.to_string(),
                CachedUserQuota {
                    remaining_bytes: rem.saturating_sub(extra_pending as i128),
                    unlimited: unl,
                    pending_deducted: extra_pending,
                    banned,
                },
            );
        }
        if banned {
            (0, false, speed)
        } else {
            (rem, unl, speed)
        }
    }

    fn flush_quota(&self, username: &str) {
        let pending = self
            .quota_cache
            .lock()
            .ok()
            .and_then(|mut g| {
                g.get_mut(username)
                    .map(|e| std::mem::take(&mut e.pending_deducted))
            })
            .unwrap_or(0);
        if pending > 0 {
            let _ = self.db.deduct_user_quota_batch_sync(username, pending);
        }
    }

    fn on_session_state(&self, username: &str, machine_id: &str, active: bool) {
        if !machine_id.trim().is_empty() {
            self.db
                .set_user_device_active_sync(username, machine_id.trim(), active);
        }
    }

    fn on_telemetry_report(
        &self,
        username: &str,
        machine_id: &str,
        report: &stannum_protocol::ClientTelemetryReport,
    ) {
        self.db
            .record_behavior_audit_sync(username, machine_id.trim(), report);
    }
}

/// Bridges `stannum-app`'s `TunnelControlPort` to the live `stannum-tunnel::SessionRegistry`.
#[derive(Default)]
pub struct LiveTunnelControl {
    registry: RwLock<Option<Arc<SessionRegistry>>>,
    dns_servers: RwLock<Option<Arc<RwLock<Vec<String>>>>>,
    fallback_dns: RwLock<Vec<String>>,
    cert_sha256: RwLock<String>,
    spki_sha256: RwLock<String>,
    tun_enabled: AtomicBool,
    peak_tunnels: AtomicU32,
    sampler: Mutex<metrics::HostMetricsSampler>,
    rate_state: Mutex<Option<(Instant, u64, u64)>>,
    cached_metrics: RwLock<Option<RuntimeMetricsSnapshot>>,
}

impl LiveTunnelControl {
    pub fn attach(
        &self,
        registry: Arc<SessionRegistry>,
        dns_servers: Arc<RwLock<Vec<String>>>,
        cert_sha256_hex: String,
        spki_sha256_hex: String,
        tun_enabled: bool,
    ) {
        if let Ok(mut guard) = self.registry.write() {
            *guard = Some(registry);
        }
        if let Ok(mut guard) = self.dns_servers.write() {
            *guard = Some(dns_servers);
        }
        if let Ok(mut guard) = self.cert_sha256.write() {
            *guard = cert_sha256_hex;
        }
        if let Ok(mut guard) = self.spki_sha256.write() {
            *guard = spki_sha256_hex;
        }
        self.tun_enabled.store(tun_enabled, Ordering::Relaxed);
    }

    fn current_registry(&self) -> Option<Arc<SessionRegistry>> {
        self.registry.read().ok().and_then(|g| g.clone())
    }

    /// Samples host CPU/RAM, active & daily cumulative tunnel traffic, and live throughput.
    /// Called on a 2s background task so `/api/v1/admin/gateways/metrics` never cold-starts at 0%.
    pub fn sample_probe_now(&self) -> RuntimeMetricsSnapshot {
        let (online, daily_peak, rx, tx) = match self.current_registry() {
            Some(reg) => reg.daily_totals(),
            None => (0, 0, 0, 0),
        };
        let peak = self
            .peak_tunnels
            .fetch_max(daily_peak.max(online), Ordering::Relaxed)
            .max(daily_peak)
            .max(online);

        let now = Instant::now();
        let (total_up_kbps, total_down_kbps) = {
            if let Ok(mut guard) = self.rate_state.lock() {
                let rates = match *guard {
                    Some((prev_t, prev_rx, prev_tx)) => {
                        let dt = now.duration_since(prev_t).as_secs_f64();
                        if dt >= 0.05 {
                            let up = if rx >= prev_rx {
                                ((rx - prev_rx) as f64) / 1024.0 / dt
                            } else {
                                0.0
                            };
                            let down = if tx >= prev_tx {
                                ((tx - prev_tx) as f64) / 1024.0 / dt
                            } else {
                                0.0
                            };
                            *guard = Some((now, rx, tx));
                            (up, down)
                        } else {
                            (0.0, 0.0)
                        }
                    }
                    None => {
                        *guard = Some((now, rx, tx));
                        (0.0, 0.0)
                    }
                };
                rates
            } else {
                (0.0, 0.0)
            }
        };

        let host = self
            .sampler
            .lock()
            .map(|mut s| s.sample())
            .unwrap_or_default();
        let fp = self
            .cert_sha256
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        let spki = self
            .spki_sha256
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();

        let snap = RuntimeMetricsSnapshot {
            online_tunnels: online,
            peak_tunnels: peak,
            total_rx_bytes: rx,
            total_tx_bytes: tx,
            total_up_kbps,
            total_down_kbps,
            cpu_usage_pct: host.cpu_usage_pct,
            memory_used_mb: host.memory_used_mb,
            memory_total_mb: host.memory_total_mb,
            tun_enabled: self.tun_enabled.load(Ordering::Relaxed),
            cert_sha256: fp,
            spki_sha256: spki,
        };
        if let Ok(mut cache) = self.cached_metrics.write() {
            *cache = Some(snap.clone());
        }
        snap
    }
}

#[async_trait]
impl TunnelControlPort for LiveTunnelControl {
    async fn list_live_sessions(&self) -> Vec<SessionRecord> {
        let Some(reg) = self.current_registry() else {
            return Vec::new();
        };
        let now = now_unix_secs();
        reg.list_snapshots()
            .into_iter()
            .map(|s| SessionRecord {
                session_id: s.session_id,
                username: s.username,
                virtual_ip: s.virtual_ip,
                transport: s.transport,
                status: SessionStatus::Active,
                rx_bytes: s.rx_bytes,
                tx_bytes: s.tx_bytes,
                connected_at_unix: s.connected_at_unix,
                last_active_unix: now,
            })
            .collect()
    }

    async fn kick_user(&self, username: &str, reason: &str) -> usize {
        let Some(reg) = self.current_registry() else {
            return 0;
        };
        reg.kick_user(username, reason).await
    }

    async fn kick_session(&self, session_id: &str, reason: &str) -> bool {
        let Some(reg) = self.current_registry() else {
            return false;
        };
        reg.kick_session(session_id, reason).await
    }

    async fn server_runtime_metrics(&self) -> RuntimeMetricsSnapshot {
        if let Ok(cache) = self.cached_metrics.read() {
            if let Some(snap) = cache.clone() {
                return snap;
            }
        }
        self.sample_probe_now()
    }

    async fn current_dns_servers(&self) -> Vec<String> {
        if let Ok(guard) = self.dns_servers.read() {
            if let Some(arc) = guard.as_ref() {
                if let Ok(list) = arc.read() {
                    return list.clone();
                }
            }
        }
        self.fallback_dns
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    async fn set_dns_servers(&self, servers: Vec<String>) {
        if let Ok(guard) = self.dns_servers.read() {
            if let Some(arc) = guard.as_ref() {
                if let Ok(mut list) = arc.write() {
                    *list = servers.clone();
                }
            }
        }
        if let Ok(mut fb) = self.fallback_dns.write() {
            *fb = servers;
        }
    }

    async fn active_user_devices(&self) -> Vec<(String, String)> {
        self.current_registry()
            .map(|r| r.active_user_devices())
            .unwrap_or_default()
    }

    async fn live_client_telemetry(&self) -> Vec<(String, String, f64, u32, u32)> {
        self.current_registry()
            .map(|r| r.client_telemetry_snapshots())
            .unwrap_or_default()
    }
}

/// Serves the Axum `Router` over TLS 1.3 TCP streams handed off by `stannum-tunnel` ALPN routing.
pub struct AxumHttpsHandler {
    router: Router,
}

impl AxumHttpsHandler {
    pub fn new(router: Router) -> Self {
        Self { router }
    }
}

impl HttpsStreamHandler for AxumHttpsHandler {
    fn handle(
        &self,
        stream: PrefixedStream<TlsStream<TcpStream>>,
        peer: SocketAddr,
    ) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        let router = self.router.clone();
        Box::pin(async move {
            let mut tls_cb = [0u8; 32];
            let cb_label = api_channel_binding_label();
            let cb_ctx = api_channel_binding_context();
            if let Err(err) = stream.inner().get_ref().1.export_keying_material(
                &mut tls_cb,
                &cb_label,
                Some(&cb_ctx),
            ) {
                debug!(peer = %peer, error = %err, "failed to export HTTPS API TLS channel binding");
                return;
            }
            let io = TokioIo::new(stream);
            let svc = hyper::service::service_fn(move |req: hyper::Request<Incoming>| {
                let mut app = router.clone();
                let mut req = req.map(axum::body::Body::new);
                req.extensions_mut().insert(ConnectInfo(peer));
                req.extensions_mut().insert(TlsChannelBinding(tls_cb));
                async move { app.call(req).await }
            });
            let builder = auto::Builder::new(TokioExecutor::new());
            if let Err(err) = builder.serve_connection(io, svc).await {
                debug!(peer = %peer, error = %err, "HTTPS API connection closed");
            }
        })
    }
}

pub struct RunningApiGateway {
    pub local_addr: SocketAddr,
    pub plain_api_addr: Option<SocketAddr>,
    pub cert_sha256: [u8; 32],
    pub cert_sha256_hex: String,
    pub spki_sha256: [u8; 32],
    pub spki_sha256_hex: String,
    pub ca_pem_path: Option<std::path::PathBuf>,
    pub api_enc_pubkey: [u8; 32],
    pub state: ApiState,
    pub init_report: Option<init::InitReport>,
    pub sessions: Arc<SessionRegistry>,
    tunnel: RunningServer,
    shutdown_tx: watch::Sender<bool>,
    extra_tasks: Vec<JoinHandle<()>>,
}

impl RunningApiGateway {
    pub async fn start(config: ServerConfig) -> Result<Self, String> {
        Self::start_with_report(config, None).await
    }

    pub async fn start_with_report(
        config: ServerConfig,
        preflight: Option<init::InitReport>,
    ) -> Result<Self, String> {
        Self::start_with_options(config, preflight, false).await
    }

    pub async fn start_with_options(
        mut config: ServerConfig,
        preflight: Option<init::InitReport>,
        dns_override_from_cli: bool,
    ) -> Result<Self, String> {
        const DEFAULT_DEV_JWT_SECRET: &str = "stannum-dev-secret-change-in-production";
        if config.jwt_secret.trim().is_empty() {
            let generated = encode_hex(&random_nonce());
            warn!("jwt_secret is empty; generated ephemeral random secret for this process");
            config.jwt_secret = generated;
        } else if config.jwt_secret == DEFAULT_DEV_JWT_SECRET {
            warn!("using default development jwt_secret; set STANNUM_JWT_SECRET or jwt_secret in production");
        }

        let init_report = match preflight {
            Some(r) => Some(r),
            None if !config.skip_init_check => {
                let opts = init::InitOptions {
                    env_name: config.env.clone(),
                    listen_addr: config.listen_addr,
                    enable_quic: config.enable_quic,
                    enable_tls_tcp: config.enable_tls_tcp,
                    tun_enabled: config.tun_enabled,
                    tun_name: config.tun_name.clone(),
                    subnet_cidr: config.subnet_cidr.clone(),
                    strict: config.strict_init_check,
                };
                Some(init::init(&opts).map_err(|e| e.to_string())?)
            }
            None => None,
        };

        let envelope_keys = match config
            .api_enc_private_key_hex
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(hex) => Arc::new(
                ServerEnvelopeKeypair::from_secret_hex(hex)
                    .map_err(|e| format!("invalid api_enc_private_key_hex: {e}"))?,
            ),
            None => Arc::new(ServerEnvelopeKeypair::generate()),
        };
        let api_enc_pubkey = envelope_keys.public_key_bytes();

        let control = Arc::new(LiveTunnelControl::default());
        let infra = InfraRuntime::build(config.clone(), control.clone());

        // Resolve pushed DNS servers: CLI --dns overrides SQLite; otherwise load persisted
        // SQLite value (falling back to config.dns_servers and seeding SQLite).
        let effective_dns = if dns_override_from_cli {
            let encoded = serde_json::to_string(&config.dns_servers).unwrap_or_else(|_| "[]".to_string());
            let _ = infra
                .db
                .set_setting(stannum_app::gateway_service::SETTING_DNS_SERVERS, &encoded);
            config.dns_servers.clone()
        } else if let Ok(Some(raw)) = infra
            .db
            .get_setting(stannum_app::gateway_service::SETTING_DNS_SERVERS)
        {
            serde_json::from_str::<Vec<String>>(&raw)
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| config.dns_servers.clone())
        } else {
            let encoded = serde_json::to_string(&config.dns_servers).unwrap_or_else(|_| "[]".to_string());
            let _ = infra
                .db
                .set_setting(stannum_app::gateway_service::SETTING_DNS_SERVERS, &encoded);
            config.dns_servers.clone()
        };
        control.set_dns_servers(effective_dns.clone()).await;

        let state = ApiState {
            config: Arc::new(infra.config.clone()),
            services: infra.services.clone(),
            db: infra.db.clone(),
            init_report: init_report.clone().map(Arc::new),
            envelope_keys,
            nonce_cache: Arc::new(NonceReplayCache::default()),
            spki_sha256_hex: Arc::new(RwLock::new(String::new())),
        };
        let router = build_router(state.clone());
        let https_handler: Arc<dyn HttpsStreamHandler> =
            Arc::new(AxumHttpsHandler::new(router.clone()));
        let auth_backend: Arc<dyn TunnelAuthBackend> =
            Arc::new(DbTunnelAuthAdapter::new(infra.db.clone()));

        let cert_storage_dir = config.cert_storage_dir.clone().or_else(|| {
            config
                .database_path
                .as_ref()
                .and_then(|p| p.parent())
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.join("certs"))
        });

        let tunnel_cfg = TunnelServerConfig {
            server_name: config.server_name.clone(),
            listen_addr: config.listen_addr,
            enable_quic: config.enable_quic,
            enable_tls_tcp: config.enable_tls_tcp,
            subnet_cidr: config.subnet_cidr.clone(),
            gateway_ip: config.gateway_ip,
            dns_servers: effective_dns,
            mtu: config.mtu,
            enable_padding: config.enable_padding,
            cert_pem_path: config.cert_pem_path.clone(),
            key_pem_path: config.key_pem_path.clone(),
            cert_storage_dir,
            public_host: config.public_host.clone(),
            auto_generate_cert: config.auto_generate_cert,
            cert_sans: config.cert_sans.clone(),
            tun_enabled: config.tun_enabled,
            tun_name: config.tun_name.clone(),
            strict_init_check: config.strict_init_check,
            // Preflight already executed above (or skipped explicitly by config).
            skip_init_check: true,
            users: Vec::new(),
        };

        let tunnel =
            TunnelServer::start_with_hooks(tunnel_cfg, auth_backend, Some(https_handler)).await?;
        state.set_spki_sha256_hex(tunnel.spki_sha256_hex.clone());
        control.attach(
            tunnel.sessions.clone(),
            tunnel.dns_servers.clone(),
            tunnel.cert_sha256_hex.clone(),
            tunnel.spki_sha256_hex.clone(),
            config.tun_enabled,
        );

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let mut extra_tasks = Vec::new();

        // Prime host CPU baseline immediately and sample continuously every 2s.
        let _ = control.sample_probe_now();
        {
            let probe_control = control.clone();
            let mut probe_rx = shutdown_rx.clone();
            extra_tasks.push(tokio::spawn(async move {
                let mut tick = tokio::time::interval(std::time::Duration::from_secs(2));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                // First immediate tick establishes an accurate non-zero CPU delta shortly after boot.
                tokio::select! {
                    _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => {
                        let _ = probe_control.sample_probe_now();
                    }
                    _ = probe_rx.changed() => return,
                }
                loop {
                    tokio::select! {
                        _ = tick.tick() => {
                            let _ = probe_control.sample_probe_now();
                        }
                        _ = probe_rx.changed() => {
                            if *probe_rx.borrow() {
                                break;
                            }
                        }
                    }
                }
            }));
        }

        // Persist per-session traffic deltas every 5s (5s buckets for 1m/15m/1h/24h, hourly for 7d/30d/1y)
        // and prune expired retention windows every 5 minutes.
        {
            let sampler_sessions = tunnel.sessions.clone();
            let sampler_db = infra.db.clone();
            let mut sampler_rx = shutdown_rx.clone();
            extra_tasks.push(tokio::spawn(async move {
                let mut tick = tokio::time::interval(std::time::Duration::from_secs(5));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                let mut prune_counter = 0u32;
                loop {
                    tokio::select! {
                        _ = tick.tick() => {
                            let now = now_unix_secs();
                            let bucket_ts = (now / 5) * 5;
                            for (username, machine_id, drx, dtx) in sampler_sessions.drain_traffic_deltas() {
                                sampler_db.record_traffic_delta_sync(bucket_ts, &username, &machine_id, drx, dtx);
                            }
                            prune_counter = prune_counter.wrapping_add(1);
                            if prune_counter % 60 == 0 {
                                sampler_db.prune_traffic_samples_sync(now);
                            }
                        }
                        _ = sampler_rx.changed() => {
                            if *sampler_rx.borrow() {
                                let bucket_ts = (now_unix_secs() / 5) * 5;
                                for (username, machine_id, drx, dtx) in sampler_sessions.drain_traffic_deltas() {
                                    sampler_db.record_traffic_delta_sync(bucket_ts, &username, &machine_id, drx, dtx);
                                }
                                break;
                            }
                        }
                    }
                }
            }));
        }

        let plain_api_addr = if let Some(bind_addr) = config.api_listen_addr {
            let listener = TcpListener::bind(bind_addr)
                .await
                .map_err(|e| format!("failed to bind API listener {bind_addr}: {e}"))?;
            let bound = listener.local_addr().map_err(|e| e.to_string())?;
            let mut rx = shutdown_rx;
            let app = router.into_make_service_with_connect_info::<SocketAddr>();
            extra_tasks.push(tokio::spawn(async move {
                let _ = axum::serve(listener, app)
                    .with_graceful_shutdown(async move {
                        let _ = rx.changed().await;
                    })
                    .await;
            }));
            info!(addr = %bound, "additional HTTP API listener started");
            Some(bound)
        } else {
            None
        };

        Ok(Self {
            local_addr: tunnel.local_addr,
            plain_api_addr,
            cert_sha256: tunnel.cert_sha256,
            cert_sha256_hex: tunnel.cert_sha256_hex.clone(),
            spki_sha256: tunnel.spki_sha256,
            spki_sha256_hex: tunnel.spki_sha256_hex.clone(),
            ca_pem_path: tunnel.ca_pem_path.clone(),
            api_enc_pubkey,
            state,
            init_report,
            sessions: tunnel.sessions.clone(),
            tunnel,
            shutdown_tx,
            extra_tasks,
        })
    }

    pub fn current_dns_servers(&self) -> Vec<String> {
        self.tunnel
            .dns_servers
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub async fn shutdown(self) {
        let _ = self.shutdown_tx.send(true);
        for task in self.extra_tasks {
            let _ = task.await;
        }
        self.tunnel.shutdown().await;
    }
}

#[cfg(test)]
mod audit_and_dns_tests {
    use super::*;
    use stannum_domain::{DomainError, GenerateLicensesSpec, User, ROLE_ADMIN, ROLE_USER};

    fn test_config() -> ServerConfig {
        let mut cfg = ServerConfig::default();
        cfg.listen_addr = "127.0.0.1:0".parse().unwrap();
        cfg.skip_init_check = true;
        cfg.tun_enabled = false;
        cfg.init_admin_username = Some("admin".to_string());
        cfg.init_admin_password = Some("AdminPass123!".to_string());
        cfg.jwt_secret = "unit-test-secret-key-0123456789".to_string();
        cfg
    }

    #[tokio::test]
    async fn jwt_verification_reflects_live_ban_and_role_demotion() {
        let cfg = test_config();
        let control = Arc::new(LiveTunnelControl::default());
        let infra = InfraRuntime::build(cfg, control);

        infra
            .services
            .auth
            .register("alice", "AlicePass1!", &infra.services.licenses.generate(
                "admin",
                GenerateLicensesSpec {
                    count: 1,
                    duration_days: 30,
                    quota_gb: 10,
                    unlimited_duration: false,
                    unlimited_traffic: false,
                },
            ).await.unwrap()[0].code, Some("dev-1"), Some("AlicePC"), Some("127.0.0.1"))
            .await
            .unwrap();

        // Promote alice to admin and login so her JWT claims role = admin.
        infra
            .services
            .rbac
            .edit_user(
                "admin",
                "超级管理员",
                stannum_app::EditUserCommand {
                    username: "alice".to_string(),
                    new_password: None,
                    days_remaining: Some(30),
                    role: ROLE_ADMIN.to_string(),
                    speed_limit_override_mbs: None,
                },
            )
            .await
            .unwrap();
        let login = infra
            .services
            .auth
            .login("alice", "AlicePass1!", Some("dev-1"), Some("AlicePC"), Some("127.0.0.1"), None)
            .await
            .unwrap();
        let token = login.tokens.access_token;
        let claims = infra.services.auth.verify_access_token(&token).await.unwrap();
        assert_eq!(claims.role, ROLE_ADMIN);

        // Demote alice: her existing JWT must immediately drop admin role.
        infra
            .services
            .rbac
            .edit_user(
                "admin",
                "超级管理员",
                stannum_app::EditUserCommand {
                    username: "alice".to_string(),
                    new_password: None,
                    days_remaining: Some(30),
                    role: ROLE_USER.to_string(),
                    speed_limit_override_mbs: None,
                },
            )
            .await
            .unwrap();
        let demoted = infra.services.auth.verify_access_token(&token).await.unwrap();
        assert_eq!(demoted.role, ROLE_USER);

        // Ban alice: her existing JWT must immediately be rejected.
        infra
            .services
            .rbac
            .toggle_user_status("admin", "超级管理员", "alice")
            .await
            .unwrap();
        assert!(matches!(
            infra.services.auth.verify_access_token(&token).await,
            Err(DomainError::UserBanned(_))
        ));
    }

    #[tokio::test]
    async fn unlimited_licenses_support_all_combos_and_profile_visibility() {
        let cfg = test_config();
        let control = Arc::new(LiveTunnelControl::default());
        let infra = InfraRuntime::build(cfg, control);

        let cases = [
            ("u_fin", false, false, 15u32),
            ("u_perm_d", true, false, 0u32),
            ("u_perm_t", false, true, 45u32),
            ("u_both", true, true, 0u32),
        ];
        for (user, unl_d, unl_t, days) in cases {
            let gen = infra
                .services
                .licenses
                .generate(
                    "admin",
                    GenerateLicensesSpec {
                        count: 1,
                        duration_days: 99,
                        quota_gb: 88,
                        unlimited_duration: unl_d,
                        unlimited_traffic: unl_t,
                    },
                )
                .await
                .unwrap();
            let lic = &gen[0];
            assert_eq!(lic.unlimited_duration, unl_d);
            assert_eq!(lic.unlimited_traffic, unl_t);
            assert_eq!(
                lic.duration_days,
                if unl_d {
                    stannum_domain::UNLIMITED_DURATION_DAYS as u32
                } else {
                    99
                }
            );
            assert_eq!(lic.quota_gb, if unl_t { 0 } else { 88 });

            let created = infra
                .services
                .auth
                .register(user, "ValidPass1!", &lic.code, Some(user), Some("PC"), Some("10.0.0.1"))
                .await
                .unwrap();
            assert_eq!(created.unlimited, unl_t);
            if unl_d {
                assert_eq!(created.days_remaining, stannum_domain::UNLIMITED_DURATION_DAYS);
                assert_eq!(created.expires_at, "永久有效");
            } else {
                assert_eq!(created.days_remaining, 99);
            }
            if unl_t {
                assert_eq!(created.remaining_bytes, stannum_domain::LICENSE_UNLIMITED_TRAFFIC_BYTES);
                let (_, db_unl, _, banned) = infra
                    .db
                    .deduct_user_quota_batch_sync(user, 1_048_576)
                    .unwrap();
                assert!(db_unl);
                assert!(!banned);
            } else {
                assert_eq!(created.remaining_bytes, 88 * stannum_domain::GIB);
            }

            // Regular users with unlimited-traffic codes must still see their license record in profile.
            let profile = infra.services.profile.get_profile(user).await.unwrap();
            assert_eq!(profile.license_history.len(), 1);
            assert_eq!(
                profile.license_history[0].duration,
                if unl_d { "9999 年" } else { "99 天" }
            );
            assert_ne!(profile.activated_at, "免激活");

            // Editing role from User -> VIP must preserve license-granted unlimited traffic.
            let edited = infra
                .services
                .rbac
                .edit_user(
                    "admin",
                    "超级管理员",
                    stannum_app::EditUserCommand {
                        username: user.to_string(),
                        new_password: None,
                        days_remaining: Some(if unl_d {
                            stannum_domain::UNLIMITED_DURATION_DAYS
                        } else {
                            days as i32
                        }),
                        role: stannum_domain::ROLE_VIP.to_string(),
                        speed_limit_override_mbs: None,
                    },
                )
                .await
                .unwrap();
            assert_eq!(edited.unlimited, unl_t);
            assert_eq!(
                edited.days_remaining,
                if unl_d {
                    stannum_domain::UNLIMITED_DURATION_DAYS
                } else {
                    days as i32
                }
            );
        }
    }

    #[tokio::test]
    async fn quota_adapter_batches_in_memory_and_flushes_to_sqlite() {
        let cfg = test_config();
        let db = Arc::new(Database::new(&cfg));
        let adapter = DbTunnelAuthAdapter::new(db.clone());
        let user_repo = stannum_infra::db::repos::SqliteUserRepo(db.clone());
        use stannum_app::UserRepo;
        user_repo
            .insert(User {
                username: "bob".to_string(),
                pw_key: [0x22; 32],
                role: ROLE_USER.to_string(),
                status: UserStatus::Active,
                unlimited: false,
                remaining_bytes: 1000,
                days_remaining: 30,
                expires_at: "2027-12-31 23:59".to_string(),
                speed_limit_override_mbs: Some(50),
                max_device_count: 1,
                bound_device_count: 1,
                unbind_quota: 1,
                unbind_remaining: 1,
                devices: Vec::new(),
                totp_secret: None,
                created_at: "2027-01-01 00:00".to_string(),
            })
            .await
            .unwrap();

        for _ in 0..100 {
            let (_rem, unl, exh) = adapter.deduct_quota("bob", 5);
            assert!(!unl && !exh);
        }
        // Still unflushed in SQLite until get_quota or flush_quota.
        assert_eq!(db.get_user_quota_sync("bob").0, 1000);
        // Periodic sync flushes all 500 bytes in a single atomic DB write.
        let (rem, unl, speed) = adapter.get_quota("bob");
        assert_eq!(rem, 500);
        assert!(!unl);
        assert_eq!(speed, Some(50));
        assert_eq!(db.get_user_quota_sync("bob").0, 500);

        // Deduct remaining 500 and flush on session close.
        let (mem_rem, _, exh) = adapter.deduct_quota("bob", 500);
        assert_eq!(mem_rem, 0);
        assert!(exh);
        adapter.flush_quota("bob");
        assert_eq!(db.get_user_quota_sync("bob").0, 0);
    }

    #[tokio::test]
    async fn gateway_dns_updates_persist_and_hot_reload() {
        let cfg = test_config();
        let gw = RunningApiGateway::start(cfg).await.expect("start gateway");
        assert_eq!(gw.current_dns_servers(), vec!["1.1.1.1", "8.8.8.8"]);

        // Reject invalid / unspecified / empty / >4 entries.
        assert!(gw
            .state
            .services
            .gateways
            .update_dns_servers("admin", vec!["not-an-ip".to_string()])
            .await
            .is_err());
        assert!(gw
            .state
            .services
            .gateways
            .update_dns_servers("admin", vec!["0.0.0.0".to_string()])
            .await
            .is_err());
        assert!(gw
            .state
            .services
            .gateways
            .update_dns_servers("admin", vec![])
            .await
            .is_err());

        let updated = gw
            .state
            .services
            .gateways
            .update_dns_servers(
                "admin",
                vec![
                    "223.5.5.5".to_string(),
                    " 114.114.114.114 ".to_string(),
                    "223.5.5.5".to_string(),
                ],
            )
            .await
            .unwrap();
        assert_eq!(updated, vec!["223.5.5.5", "114.114.114.114"]);
        assert_eq!(gw.current_dns_servers(), vec!["223.5.5.5", "114.114.114.114"]);
        let metrics = gw
            .state
            .services
            .gateways
            .system_metrics("127.0.0.1:4433")
            .await
            .unwrap();
        assert_eq!(metrics.dns_servers, vec!["223.5.5.5", "114.114.114.114"]);
        assert_eq!(metrics.protocol, "STP + WG (QUIC / TLS 1.3)");
        let raw_db = gw
            .state
            .db
            .get_setting(stannum_app::gateway_service::SETTING_DNS_SERVERS)
            .unwrap()
            .unwrap();
        assert!(raw_db.contains("223.5.5.5"));
        gw.shutdown().await;
    }

    #[tokio::test]
    async fn super_admin_profile_uses_creation_date_and_behavior_audit_filters_work() {
        let cfg = test_config();
        let gw = RunningApiGateway::start(cfg).await.expect("start gateway");
        let admin_user = gw.state.db.find_user_sync("admin").unwrap().unwrap();
        let profile = gw
            .state
            .services
            .profile
            .get_profile("admin")
            .await
            .expect("get super admin profile");
        assert_eq!(profile.activated_at, admin_user.created_at);
        assert_ne!(profile.activated_at, "-");
        assert!(!profile.activated_at.is_empty());

        let now = stannum_domain::now_unix_secs();
        gw.state.db.record_behavior_audit_sync(
            "admin",
            "MACHINE-A",
            &stannum_protocol::ClientTelemetryReport {
                ts_unix: now,
                client_cpu_tenths: 185,
                client_mem_used_mb: 6144,
                client_mem_total_mb: 16384,
                flows: vec![
                    stannum_protocol::FlowAuditSample {
                        ts_unix: now,
                        app_name: "curl.exe".to_string(),
                        pid: 1234,
                        protocol: "TCP".to_string(),
                        src_ip: "10.10.0.2:55001".to_string(),
                        dst_ip: "1.1.1.1:443".to_string(),
                        rx_bytes: 4096,
                        tx_bytes: 1024,
                        cpu_tenths: 32,
                        mem_mb: 14,
                    },
                    stannum_protocol::FlowAuditSample {
                        ts_unix: now,
                        app_name: "ICMP".to_string(),
                        pid: 0,
                        protocol: "ICMP".to_string(),
                        src_ip: "10.10.0.2".to_string(),
                        dst_ip: "8.8.8.8".to_string(),
                        rx_bytes: 128,
                        tx_bytes: 128,
                        cpu_tenths: 0,
                        mem_mb: 0,
                    },
                ],
            },
        );
        let all = gw
            .state
            .db
            .query_behavior_audit(None, "5m", None, 50, &[])
            .unwrap();
        assert_eq!(all.total_records, 2);
        assert_eq!(all.total_rx_bytes, 4224);
        assert_eq!(all.total_tx_bytes, 1152);
        assert_eq!(all.clients.len(), 1);
        assert_eq!(all.clients[0].client_cpu_pct, 18.5);
        let filtered = gw
            .state
            .db
            .query_behavior_audit(Some("admin"), "5m", Some("curl"), 50, &[])
            .unwrap();
        assert_eq!(filtered.total_records, 1);
        assert_eq!(filtered.records[0].app_name, "curl.exe");
        assert_eq!(filtered.records[0].cpu_pct, 3.2);
        gw.shutdown().await;
    }
}
