pub mod quic;
pub mod tls_tcp;

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use stannum_protocol::{
    random_nonce, AuthMode, AuthResponse, ControlFrame, QuotaSyncPayload, ServerHello, TokenBucket,
    TunnelAssignConfig, PROTOCOL_VERSION,
};
use tokio::sync::{mpsc, watch};
use tokio::time::{interval, timeout};
use tracing::{info, warn};

use crate::auth::TunnelAuthBackend;
use crate::config::TunnelServerConfig;
use crate::ipam::IpamPool;
use crate::router::PacketRouter;
use crate::session::{SessionHandle, SessionRegistry};

pub type IoFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait ControlIo: Send {
    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>>;
    fn send_control(&mut self, frame: ControlFrame) -> IoFuture<'_, Result<(), String>>;
}

pub trait PacketIo: Send {
    fn recv_packet(&mut self) -> IoFuture<'_, Result<Bytes, String>>;
    fn send_packet(&mut self, pkt: Bytes) -> IoFuture<'_, Result<(), String>>;
}

pub struct ServerContext {
    pub config: Arc<TunnelServerConfig>,
    pub auth_backend: Arc<dyn TunnelAuthBackend>,
    pub ipam: Arc<IpamPool>,
    pub sessions: Arc<SessionRegistry>,
    pub router: Arc<PacketRouter>,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub async fn run_session<C: ControlIo>(
    ctx: Arc<ServerContext>,
    transport_name: &'static str,
    channel_binding: [u8; 32],
    mut control: C,
    packet_io: Option<Box<dyn PacketIo>>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let server_nonce = random_nonce();
    let hello = ControlFrame::ServerHello(ServerHello {
        protocol_version: PROTOCOL_VERSION,
        server_nonce,
        server_name: ctx.config.server_name.clone(),
        padding_supported: ctx.config.enable_padding,
    });
    if let Err(err) = control.send_control(hello).await {
        warn!(transport = transport_name, error = %err, "failed to send ServerHello");
        return;
    }

    let req = match timeout(Duration::from_secs(10), control.recv_control()).await {
        Ok(Ok(ControlFrame::AuthRequest(req))) => req,
        Ok(Ok(_)) => {
            let _ = control
                .send_control(ControlFrame::AuthResponse(AuthResponse::rejected(
                    "握手顺序错误",
                )))
                .await;
            return;
        }
        Ok(Err(err)) => {
            warn!(transport = transport_name, error = %err, "failed reading AuthRequest");
            return;
        }
        Err(_) => {
            warn!(transport = transport_name, "AuthRequest timed out");
            return;
        }
    };

    let verified = match ctx
        .auth_backend
        .verify_channel_bound_auth(&req, &channel_binding, &server_nonce)
    {
        Ok(u) => u,
        Err(reason) => {
            let _ = control
                .send_control(ControlFrame::AuthResponse(AuthResponse::rejected(reason)))
                .await;
            return;
        }
    };

    if req.mode == AuthMode::AuthOnly {
        let resp = AuthResponse {
            ok: true,
            error: None,
            server_proof: Some(verified.server_proof),
            session_id: String::new(),
            role: verified.role,
            unlimited_traffic: verified.unlimited,
            remaining_bytes: verified.remaining_bytes,
            days_remaining: verified.days_remaining,
            expires_at: verified.expires_at,
            bound_device_count: 1,
            max_device_count: verified.max_device_count,
            unbind_quota: verified.unbind_quota,
            unbind_remaining: verified.unbind_quota,
            speed_limit_mbps: verified.speed_limit_mbps,
            tunnel: None,
        };
        let _ = control.send_control(ControlFrame::AuthResponse(resp)).await;
        return;
    }

    let virtual_ip = match ctx.ipam.allocate() {
        Ok(ip) => ip,
        Err(err) => {
            let _ = control
                .send_control(ControlFrame::AuthResponse(AuthResponse::rejected(err)))
                .await;
            return;
        }
    };

    let session_id = ctx.sessions.next_session_id();
    let effective_mtu = if req.requested_mtu >= 1200 && req.requested_mtu <= 1500 {
        req.requested_mtu.min(ctx.config.mtu)
    } else {
        ctx.config.mtu
    };

    let (tx_packet, mut rx_packet) = mpsc::channel::<Bytes>(512);
    let (tx_control, mut rx_control) = mpsc::channel::<ControlFrame>(64);

    let session = Arc::new(SessionHandle {
        session_id: session_id.clone(),
        username: verified.username.clone(),
        virtual_ip,
        transport_name,
        tx_packet,
        tx_control,
        rx_bytes: Default::default(),
        tx_bytes: Default::default(),
        rate_limiter: Arc::new(TokenBucket::new(verified.speed_limit_mbps)),
        connected_at_unix: now_unix_secs(),
    });
    ctx.sessions.register(session.clone());

    let tunnel_cfg = TunnelAssignConfig {
        virtual_ip: virtual_ip.to_string(),
        prefix_len: ctx.ipam.prefix_len(),
        gateway_ip: ctx.ipam.gateway_ip().to_string(),
        dns_servers: ctx.config.dns_servers.clone(),
        mtu: effective_mtu,
        routes: vec![ctx.config.subnet_cidr.clone()],
    };
    let resp = AuthResponse {
        ok: true,
        error: None,
        server_proof: Some(verified.server_proof),
        session_id: session_id.clone(),
        role: verified.role,
        unlimited_traffic: verified.unlimited,
        remaining_bytes: verified.remaining_bytes,
        days_remaining: verified.days_remaining,
        expires_at: verified.expires_at,
        bound_device_count: 1,
        max_device_count: verified.max_device_count,
        unbind_quota: verified.unbind_quota,
        unbind_remaining: verified.unbind_quota,
        speed_limit_mbps: verified.speed_limit_mbps,
        tunnel: Some(tunnel_cfg),
    };

    if control
        .send_control(ControlFrame::AuthResponse(resp))
        .await
        .is_ok()
    {
        info!(
            session_id = %session_id,
            user = %verified.username,
            vip = %virtual_ip,
            transport = transport_name,
            "tunnel session established"
        );
        run_active_loop(&ctx, &session, &mut control, packet_io, &mut rx_packet, &mut rx_control, &mut shutdown_rx).await;
    }

    ctx.sessions.remove(&session_id);
    ctx.ipam.release(virtual_ip);
    info!(
        session_id = %session_id,
        user = %verified.username,
        vip = %virtual_ip,
        transport = transport_name,
        "tunnel session closed"
    );
}

#[allow(clippy::too_many_arguments)]
async fn run_active_loop<C: ControlIo>(
    ctx: &Arc<ServerContext>,
    session: &Arc<SessionHandle>,
    control: &mut C,
    mut packet_io: Option<Box<dyn PacketIo>>,
    rx_packet: &mut mpsc::Receiver<Bytes>,
    rx_control: &mut mpsc::Receiver<ControlFrame>,
    shutdown_rx: &mut watch::Receiver<bool>,
) {
    let mut quota_tick = interval(Duration::from_secs(2));
    quota_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    let _ = control.send_control(ControlFrame::Disconnect("server shutdown".to_string())).await;
                    break;
                }
            }
            _ = quota_tick.tick() => {
                let (remaining_bytes, unlimited, speed_limit_mbps) = ctx.auth_backend.get_quota(&session.username);
                let sync = ControlFrame::QuotaSync(QuotaSyncPayload {
                    remaining_bytes,
                    unlimited,
                    speed_limit_mbps,
                });
                if control.send_control(sync).await.is_err() {
                    break;
                }
            }
            Some(ctrl) = rx_control.recv() => {
                let is_kick = matches!(ctrl, ControlFrame::Kick(_));
                let _ = control.send_control(ctrl).await;
                if is_kick {
                    break;
                }
            }
            Some(pkt) = rx_packet.recv() => {
                if let Some(io) = packet_io.as_mut() {
                    if io.send_packet(pkt).await.is_err() {
                        break;
                    }
                } else if control.send_control(ControlFrame::IpPacket(pkt)).await.is_err() {
                    break;
                }
            }
            res = async {
                match packet_io.as_mut() {
                    Some(io) => io.recv_packet().await,
                    None => std::future::pending().await,
                }
            } => {
                match res {
                    Ok(pkt) => {
                        ctx.router.handle_client_packet(session, pkt).await;
                    }
                    Err(_) => break,
                }
            }
            res = control.recv_control() => {
                match res {
                    Ok(ControlFrame::IpPacket(pkt)) => {
                        ctx.router.handle_client_packet(session, pkt).await;
                    }
                    Ok(ControlFrame::Ping { seq, client_ts_ms }) => {
                        let ts = if client_ts_ms == 0 { now_unix_ms() } else { client_ts_ms };
                        let pong = ControlFrame::Pong {
                            seq,
                            client_ts_ms: ts,
                            server_rx_bytes: session.rx_bytes.load(Ordering::Relaxed),
                            server_tx_bytes: session.tx_bytes.load(Ordering::Relaxed),
                        };
                        if control.send_control(pong).await.is_err() {
                            break;
                        }
                    }
                    Ok(ControlFrame::Disconnect(_)) => break,
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        }
    }
}
