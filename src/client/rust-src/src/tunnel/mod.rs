pub mod audit;
pub mod device;
pub mod engine;
pub mod probe;
pub mod routing;
pub mod transport;

use stannum_protocol::{
    AuthMode, AuthResponse, QuotaSyncPayload, TlsVerificationPolicy, TunnelAssignConfig,
};
use tokio::sync::{watch, Mutex};
use tokio::task::JoinHandle;
use zeroize::Zeroize;

pub use device::{check_virtual_adapter_ready, ChannelDevice, ChannelDevicePeer, PacketDevice, TunDevice};
pub use engine::{
    attach_raw_fd_and_start, attach_tun_and_start, connect_tun, connect_with_device, dial_tunnel,
    DialedTunnel,
};
pub use probe::{
    check_server_update, download_server_package_to_file, fetch_server_certificate,
    fetch_server_update_version, is_untrusted_cert_error, probe_server_hi, tls_encrypted_post_json,
    tls_encrypted_request, ServerProbeOutcome,
};
pub use routing::{default_recovery_state_path, rollback_persisted_routes};
#[cfg(target_os = "windows")]
pub use routing::run_tunnel_watchdog;
pub use stannum_protocol::{ServerUpdateVersionResponse, TunnelEngine, UpdateCheckResponse};
pub use transport::{dial_with_fallback, DialError, TransportKind};

#[derive(Debug, Clone)]
pub struct TunnelDialConfig {
    pub server: String,
    pub username: String,
    pub pw_key: [u8; 32],
    pub machine_id: String,
    pub requested_mtu: u16,
    pub enable_padding: bool,
    pub tls_policy: TlsVerificationPolicy,
    pub allow_tcp_fallback: bool,
    pub configure_routes: bool,
    pub engine: TunnelEngine,
}

impl Drop for TunnelDialConfig {
    fn drop(&mut self) {
        self.pw_key.zeroize();
    }
}

#[derive(Debug, Clone)]
pub struct TunnelTelemetrySnapshot {
    pub uptime_sec: u64,
    pub rtt_ms: Option<u32>,
    pub packet_loss_pct: Option<f64>,
    pub up_bytes: u64,
    pub down_bytes: u64,
    pub up_kbps: f64,
    pub down_kbps: f64,
}

#[derive(Debug, Clone)]
pub enum TunnelEvent {
    Connected {
        transport: TransportKind,
        protocol_label: String,
        session_id: String,
        auth: AuthResponse,
        assigned: TunnelAssignConfig,
    },
    Telemetry(TunnelTelemetrySnapshot),
    QuotaUpdated(QuotaSyncPayload),
    Kicked(String),
    Disconnected {
        reason: String,
        unexpected: bool,
    },
}

pub struct TunnelHandle {
    pub transport: TransportKind,
    pub session_id: String,
    pub assigned: TunnelAssignConfig,
    pub(crate) stop_tx: watch::Sender<bool>,
    pub(crate) task: Mutex<Option<JoinHandle<()>>>,
}

/// Performs channel-bound TLS 1.3 mutual authentication without opening a TUN tunnel.
pub async fn authenticate_remote(cfg: &TunnelDialConfig) -> Result<AuthResponse, String> {
    let dialed = dial_with_fallback(cfg, AuthMode::AuthOnly)
        .await
        .map_err(|e| e.to_string())?;
    (dialed.close_fn)();
    Ok(dialed.auth)
}
