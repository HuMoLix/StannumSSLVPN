pub mod auth;
pub mod cert;
pub mod config;
pub mod init;
pub mod ipam;
pub mod router;
pub mod session;
pub mod transport;
pub mod tun_io;

use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::info;

pub use auth::{TunnelAuthBackend, UserStore, VerifiedUser};
pub use config::{TunnelServerConfig, UserAccountConfig};
use ipam::IpamPool;
pub use session::{SessionRegistry, SessionSnapshot};
pub use transport::tls_tcp::{HttpsStreamHandler, PrefixedStream};

pub struct RunningServer {
    pub local_addr: SocketAddr,
    pub cert_sha256: [u8; 32],
    pub cert_sha256_hex: String,
    pub spki_sha256: [u8; 32],
    pub spki_sha256_hex: String,
    pub ca_pem_path: Option<std::path::PathBuf>,
    pub self_signed_generated: bool,
    pub init_report: Option<init::InitReport>,
    pub sessions: Arc<SessionRegistry>,
    pub dns_servers: Arc<RwLock<Vec<String>>>,
    shutdown_tx: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
}

impl RunningServer {
    pub async fn shutdown(self) {
        let _ = self.shutdown_tx.send(true);
        for task in self.tasks {
            let _ = task.await;
        }
    }
}

pub struct TunnelServer;

impl TunnelServer {
    /// Starts a standalone STP-1 data plane using the built-in in-memory `UserStore`.
    pub async fn start(config: TunnelServerConfig) -> Result<RunningServer, String> {
        let auth_backend: Arc<dyn TunnelAuthBackend> =
            Arc::new(UserStore::from_configs(&config.users));
        Self::start_with_hooks(config, auth_backend, None).await
    }

    /// Starts the STP-1 data plane with a custom authentication backend and optional HTTPS ALPN
    /// handler (used by `stannum-api` to expose all external HTTP APIs on the same TLS 1.3 port).
    pub async fn start_with_hooks(
        config: TunnelServerConfig,
        auth_backend: Arc<dyn TunnelAuthBackend>,
        https_handler: Option<Arc<dyn HttpsStreamHandler>>,
    ) -> Result<RunningServer, String> {
        if !config.enable_quic && !config.enable_tls_tcp {
            return Err(
                "at least one transport (enable_quic or enable_tls_tcp) must be enabled".into(),
            );
        }

        let init_report = if !config.skip_init_check {
            Some(
                init::init(&init::InitOptions::from_tunnel_config(&config))
                    .map_err(|e| e.to_string())?,
            )
        } else {
            None
        };

        let identity = cert::load_or_generate_identity(&config)?;
        let ipam = Arc::new(IpamPool::new(&config.subnet_cidr, config.gateway_ip)?);
        let sessions = Arc::new(SessionRegistry::default());

        let data_plane: Arc<dyn tun_io::ServerDataPlane> = if config.tun_enabled {
            Arc::new(tun_io::RealTunDataPlane::open(
                &config.tun_name,
                config.gateway_ip,
                ipam.prefix_len(),
                config.mtu,
            )?)
        } else {
            Arc::new(tun_io::VirtualLoopbackDataPlane)
        };

        let router = Arc::new(router::PacketRouter::new(
            config.gateway_ip,
            sessions.clone(),
            auth_backend.clone(),
            data_plane,
        ));

        // Bind TCP first when port == 0 so QUIC UDP can bind to the exact same resolved port.
        let (tcp_listener, local_addr) = if config.enable_tls_tcp {
            let l = TcpListener::bind(config.listen_addr)
                .await
                .map_err(|e| format!("failed to bind TCP {}: {e}", config.listen_addr))?;
            let addr = l.local_addr().map_err(|e| e.to_string())?;
            (Some(l), addr)
        } else {
            (None, config.listen_addr)
        };

        let quic_endpoint = if config.enable_quic {
            let ep = transport::quic::bind_endpoint(
                local_addr,
                identity.certs.clone(),
                identity.key.clone_key(),
            )?;
            Some(ep)
        } else {
            None
        };

        let resolved_addr = match (&quic_endpoint, tcp_listener.as_ref()) {
            (_, Some(l)) => l.local_addr().map_err(|e| e.to_string())?,
            (Some(ep), None) => ep.local_addr().map_err(|e| e.to_string())?,
            (None, None) => unreachable!(),
        };

        let mut cfg_resolved = config;
        cfg_resolved.listen_addr = resolved_addr;
        let dns_servers = Arc::new(RwLock::new(cfg_resolved.dns_servers.clone()));
        let cfg_arc = Arc::new(cfg_resolved);

        let ctx = Arc::new(transport::ServerContext {
            config: cfg_arc.clone(),
            auth_backend,
            ipam,
            sessions: sessions.clone(),
            router: router.clone(),
            dns_servers: dns_servers.clone(),
        });

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let mut tasks = Vec::new();

        tasks.push(tokio::spawn(
            router.run_egress_ingress_loop(shutdown_rx.clone()),
        ));

        if let Some(ep) = quic_endpoint {
            tasks.push(tokio::spawn(transport::quic::serve(
                ep,
                ctx.clone(),
                shutdown_rx.clone(),
            )));
        }

        let spki_short = stannum_protocol::format_short_fingerprint(&identity.spki_sha256_hex);

        if let Some(listener) = tcp_listener {
            let acceptor = transport::tls_tcp::build_acceptor(
                identity.certs,
                identity.key,
                https_handler.is_some(),
            )?;
            tasks.push(tokio::spawn(transport::tls_tcp::serve(
                listener,
                acceptor,
                ctx,
                https_handler,
                shutdown_rx.clone(),
            )));
        }

        info!(
            listen = %resolved_addr,
            cert_sha256 = %identity.sha256_hex,
            spki_sha256 = %identity.spki_sha256_hex,
            spki_short = %spki_short,
            auto_cert = identity.self_signed_generated,
            persisted_cert = identity.persisted,
            tun = cfg_arc.tun_enabled,
            "Stannum STP-1 tunnel data plane ready"
        );

        Ok(RunningServer {
            local_addr: resolved_addr,
            cert_sha256: identity.sha256,
            cert_sha256_hex: identity.sha256_hex,
            spki_sha256: identity.spki_sha256,
            spki_sha256_hex: identity.spki_sha256_hex,
            ca_pem_path: identity.ca_pem_path,
            self_signed_generated: identity.self_signed_generated,
            init_report,
            sessions,
            dns_servers,
            shutdown_tx,
            tasks,
        })
    }
}
