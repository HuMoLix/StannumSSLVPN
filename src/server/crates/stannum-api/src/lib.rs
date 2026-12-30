pub mod dto;
pub mod error;
pub mod middleware;
pub mod openapi;
pub mod response;
pub mod routes;
pub mod state;

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use axum::extract::ConnectInfo;
use axum::Router;
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto;
use stannum_app::TunnelControlPort;
use stannum_domain::{now_unix_secs, SessionRecord, SessionStatus, UserStatus, ROLE_BANNED};
use stannum_infra::{Database, InfraRuntime, ServerConfig};
use stannum_protocol::{
    compute_client_auth_proof, compute_server_auth_proof, constant_time_eq, AuthRequest,
};
use stannum_tunnel::{
    HttpsStreamHandler, RunningServer, SessionRegistry, TunnelAuthBackend, TunnelServer,
    TunnelServerConfig, VerifiedUser,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_rustls::server::TlsStream;
use tower_service::Service;
use tracing::{debug, info};

pub use stannum_tunnel::init;
pub use state::ApiState;

pub fn build_router(state: ApiState) -> Router {
    routes::build_router(state)
}

/// Adapts `stannum-infra`'s database to `stannum-tunnel`'s synchronous auth/quota hook so
/// registrations, edits, bans, and quota changes made via `stannum-api` immediately apply to tunnels.
pub struct DbTunnelAuthAdapter {
    db: Arc<Database>,
}

impl DbTunnelAuthAdapter {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }
}

impl TunnelAuthBackend for DbTunnelAuthAdapter {
    fn verify_channel_bound_auth(
        &self,
        req: &AuthRequest,
        channel_binding: &[u8; 32],
        server_nonce: &[u8; 32],
    ) -> Result<VerifiedUser, String> {
        let guard = self
            .db
            .inner
            .read()
            .map_err(|_| "用户认证服务不可用".to_string())?;
        let user = guard
            .users
            .get(&req.username)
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
            return Err("该账号已被封禁".to_string());
        }

        let server_proof = compute_server_auth_proof(
            &user.pw_key,
            channel_binding,
            &req.client_nonce,
            server_nonce,
        );
        Ok(VerifiedUser {
            username: user.username.clone(),
            server_proof,
            role: user.role.clone(),
            unlimited: user.unlimited,
            remaining_bytes: user.remaining_bytes,
            days_remaining: user.days_remaining,
            expires_at: user.expires_at.clone(),
            speed_limit_mbps: user.speed_limit_mbps,
            max_device_count: user.max_device_count,
            unbind_quota: user.unbind_quota,
        })
    }

    fn deduct_quota(&self, username: &str, bytes: u64) -> (u64, bool, bool) {
        let Ok(mut guard) = self.db.inner.write() else {
            return (0, false, false);
        };
        let Some(user) = guard.users.get_mut(username) else {
            return (0, false, true);
        };
        if user.unlimited {
            return (0, true, false);
        }
        user.remaining_bytes = user.remaining_bytes.saturating_sub(bytes);
        let exhausted = user.remaining_bytes == 0;
        (user.remaining_bytes, false, exhausted)
    }

    fn get_quota(&self, username: &str) -> (u64, bool, Option<u32>) {
        let Ok(guard) = self.db.inner.read() else {
            return (0, false, None);
        };
        guard
            .users
            .get(username)
            .map(|u| (u.remaining_bytes, u.unlimited, u.speed_limit_mbps))
            .unwrap_or((0, false, None))
    }
}

/// Bridges `stannum-app`'s `TunnelControlPort` to the live `stannum-tunnel::SessionRegistry`.
#[derive(Default)]
pub struct LiveTunnelControl {
    registry: RwLock<Option<Arc<SessionRegistry>>>,
    cert_sha256: RwLock<String>,
    tun_enabled: AtomicBool,
    _seq: AtomicU64,
}

impl LiveTunnelControl {
    pub fn attach(
        &self,
        registry: Arc<SessionRegistry>,
        cert_sha256_hex: String,
        tun_enabled: bool,
    ) {
        if let Ok(mut guard) = self.registry.write() {
            *guard = Some(registry);
        }
        if let Ok(mut guard) = self.cert_sha256.write() {
            *guard = cert_sha256_hex;
        }
        self.tun_enabled.store(tun_enabled, Ordering::Relaxed);
    }

    fn current_registry(&self) -> Option<Arc<SessionRegistry>> {
        self.registry.read().ok().and_then(|g| g.clone())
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

    async fn server_runtime_metrics(&self) -> (u32, u64, u64, bool, String) {
        let Some(reg) = self.current_registry() else {
            return (0, 0, 0, false, String::new());
        };
        let snaps = reg.list_snapshots();
        let online = snaps.len() as u32;
        let rx: u64 = snaps.iter().map(|s| s.rx_bytes).sum();
        let tx: u64 = snaps.iter().map(|s| s.tx_bytes).sum();
        let fp = self
            .cert_sha256
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        (online, rx, tx, self.tun_enabled.load(Ordering::Relaxed), fp)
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
        stream: TlsStream<TcpStream>,
        peer: SocketAddr,
    ) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        let router = self.router.clone();
        Box::pin(async move {
            let io = TokioIo::new(stream);
            let svc = hyper::service::service_fn(move |req: hyper::Request<Incoming>| {
                let mut app = router.clone();
                let mut req = req.map(axum::body::Body::new);
                req.extensions_mut().insert(ConnectInfo(peer));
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

        let control = Arc::new(LiveTunnelControl::default());
        let infra = InfraRuntime::build(config.clone(), control.clone());
        let state = ApiState {
            config: Arc::new(infra.config.clone()),
            services: infra.services.clone(),
            db: infra.db.clone(),
            init_report: init_report.clone().map(Arc::new),
        };
        let router = build_router(state.clone());
        let https_handler: Arc<dyn HttpsStreamHandler> =
            Arc::new(AxumHttpsHandler::new(router.clone()));
        let auth_backend: Arc<dyn TunnelAuthBackend> =
            Arc::new(DbTunnelAuthAdapter::new(infra.db.clone()));

        let tunnel_cfg = TunnelServerConfig {
            server_name: config.server_name.clone(),
            listen_addr: config.listen_addr,
            enable_quic: config.enable_quic,
            enable_tls_tcp: config.enable_tls_tcp,
            subnet_cidr: config.subnet_cidr.clone(),
            gateway_ip: config.gateway_ip,
            dns_servers: config.dns_servers.clone(),
            mtu: config.mtu,
            enable_padding: config.enable_padding,
            cert_pem_path: config.cert_pem_path.clone(),
            key_pem_path: config.key_pem_path.clone(),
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
        control.attach(
            tunnel.sessions.clone(),
            tunnel.cert_sha256_hex.clone(),
            config.tun_enabled,
        );

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let mut extra_tasks = Vec::new();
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
            state,
            init_report,
            sessions: tunnel.sessions.clone(),
            tunnel,
            shutdown_tx,
            extra_tasks,
        })
    }

    pub async fn shutdown(self) {
        let _ = self.shutdown_tx.send(true);
        for task in self.extra_tasks {
            let _ = task.await;
        }
        self.tunnel.shutdown().await;
    }
}
