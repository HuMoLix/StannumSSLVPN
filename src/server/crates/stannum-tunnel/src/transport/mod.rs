pub mod quic;
pub mod tls_tcp;

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use stannum_protocol::{
    random_nonce, AuthMode, AuthResponse, ControlFrame, QuotaSyncPayload, ServerHello, TokenBucket,
    TunnelAssignConfig, TunnelEngine, WgKeypair, WgTunnelCodec, PROTOCOL_VERSION,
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
    fn recv_control_batch(
        &mut self,
        max_frames: usize,
    ) -> IoFuture<'_, Result<Vec<ControlFrame>, String>> {
        let _ = max_frames;
        Box::pin(async move { Ok(vec![self.recv_control().await?]) })
    }
    fn send_control(&mut self, frame: ControlFrame) -> IoFuture<'_, Result<(), String>>;
    fn send_control_batch(&mut self, frames: Vec<ControlFrame>) -> IoFuture<'_, Result<(), String>> {
        Box::pin(async move {
            for frame in frames {
                self.send_control(frame).await?;
            }
            Ok(())
        })
    }
}

pub trait PacketIo: Send {
    fn set_wireguard_mode(&mut self, _enabled: bool) {}
    /// Maximum raw packet payload bytes that fit inside a single datagram frame.
    fn max_payload_size(&self) -> Option<usize> {
        None
    }
    fn recv_packet(&mut self) -> IoFuture<'_, Result<Bytes, String>>;
    fn recv_batch(&mut self, max_batch: usize) -> IoFuture<'_, Result<Vec<Bytes>, String>> {
        let _ = max_batch;
        Box::pin(async move { Ok(vec![self.recv_packet().await?]) })
    }
    fn send_packet(&mut self, pkt: Bytes) -> IoFuture<'_, Result<(), String>>;
    fn send_batch(&mut self, pkts: &[Bytes]) -> IoFuture<'_, Result<(), String>> {
        let owned = pkts.to_vec();
        Box::pin(async move {
            for pkt in owned {
                self.send_packet(pkt).await?;
            }
            Ok(())
        })
    }
}

pub struct ServerContext {
    pub config: Arc<TunnelServerConfig>,
    pub auth_backend: Arc<dyn TunnelAuthBackend>,
    pub ipam: Arc<IpamPool>,
    pub sessions: Arc<SessionRegistry>,
    pub router: Arc<PacketRouter>,
    pub dns_servers: Arc<RwLock<Vec<String>>>,
}

impl ServerContext {
    pub fn current_dns_servers(&self) -> Vec<String> {
        self.dns_servers
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| self.config.dns_servers.clone())
    }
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
    mut packet_io: Option<Box<dyn PacketIo>>,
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
            bound_device_count: verified.bound_device_count,
            max_device_count: verified.max_device_count,
            unbind_quota: verified.unbind_quota,
            unbind_remaining: verified.unbind_remaining,
            speed_limit_mbs: verified.speed_limit_mbs,
            tunnel: None,
            engine: req.engine,
            wg_public_key: None,
        };
        let _ = control.send_control(ControlFrame::AuthResponse(resp)).await;
        return;
    }

    let (wg_codec, wg_server_pub, session_transport_name) = match req.engine {
        TunnelEngine::WireGuardObfs => {
            let Some(client_wg_pub) = req.wg_public_key else {
                let _ = control
                    .send_control(ControlFrame::AuthResponse(AuthResponse::rejected(
                        "缺少 WireGuard 公钥",
                    )))
                    .await;
                return;
            };
            let kp = WgKeypair::generate();
            let codec = WgTunnelCodec::new(
                kp.private_key,
                client_wg_pub,
                channel_binding,
                ctx.sessions.next_wg_index(),
                Some(25),
            );
            let label = if transport_name == "QUIC" {
                "WG / QUIC"
            } else {
                "WG / TLS-TCP"
            };
            (Some(codec), Some(kp.public_key), label)
        }
        TunnelEngine::Stp1 => {
            let label = if transport_name == "QUIC" {
                "STP / QUIC"
            } else {
                "STP / TLS-TCP"
            };
            (None, None, label)
        }
    };

    if wg_codec.is_some() {
        if let Some(io) = packet_io.as_mut() {
            io.set_wireguard_mode(true);
        }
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
    let mut effective_mtu = if req.requested_mtu >= 1200 && req.requested_mtu <= 1500 {
        req.requested_mtu.min(ctx.config.mtu)
    } else {
        ctx.config.mtu
    };
    if packet_io.is_some() {
        if wg_codec.is_some() {
            // Keep WireGuard Noise payload + datagram header inside a single QUIC datagram even on PPPoE links.
            effective_mtu = effective_mtu.min(1280);
        } else if req.requested_mtu <= 1380 {
            // Weak-network MTU optimization requested: match conservative 1280B datagram ceiling.
            effective_mtu = effective_mtu.min(1280);
        } else {
            // Keep STP IP packets inside a single RFC 9221 QUIC datagram (1350 + 2B hdr + ~38B QUIC/AEAD <= 1390B)
            // across Ethernet 1500, PPPoE 1492, Wi-Fi, 4G/5G, and VMware paths without overflowing to control stream.
            effective_mtu = effective_mtu.min(1350);
        }
    } else if wg_codec.is_some() {
        effective_mtu = effective_mtu.min(1280);
    }

    let (tx_packet, mut rx_packet) = mpsc::channel::<Bytes>(2048);
    let (tx_control, mut rx_control) = mpsc::channel::<ControlFrame>(64);

    let session = Arc::new(SessionHandle {
        session_id: session_id.clone(),
        username: verified.username.clone(),
        machine_id: req.machine_id.clone(),
        virtual_ip,
        transport_name: session_transport_name,
        tx_packet,
        tx_control,
        rx_bytes: Default::default(),
        tx_bytes: Default::default(),
        last_sampled_rx: Default::default(),
        last_sampled_tx: Default::default(),
        client_cpu_tenths: Default::default(),
        client_mem_used_mb: Default::default(),
        client_mem_total_mb: Default::default(),
        rate_limiter: Arc::new(TokenBucket::from_mbytes_per_sec(verified.speed_limit_mbs)),
        connected_at_unix: now_unix_secs(),
    });
    ctx.sessions.register(session.clone());
    ctx.auth_backend
        .on_session_state(&verified.username, &req.machine_id, true);

    let tunnel_cfg = TunnelAssignConfig {
        virtual_ip: virtual_ip.to_string(),
        prefix_len: ctx.ipam.prefix_len(),
        gateway_ip: ctx.ipam.gateway_ip().to_string(),
        dns_servers: ctx.current_dns_servers(),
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
        bound_device_count: verified.bound_device_count,
        max_device_count: verified.max_device_count,
        unbind_quota: verified.unbind_quota,
        unbind_remaining: verified.unbind_remaining,
        speed_limit_mbs: verified.speed_limit_mbs,
        tunnel: Some(tunnel_cfg),
        engine: req.engine,
        wg_public_key: wg_server_pub,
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
            transport = session_transport_name,
            mtu = effective_mtu,
            "tunnel session established"
        );
        run_active_loop(
            &ctx,
            &session,
            &mut control,
            packet_io,
            wg_codec,
            &mut rx_packet,
            &mut rx_control,
            &mut shutdown_rx,
        )
        .await;
    }

    ctx.auth_backend.flush_quota(&verified.username);
    ctx.auth_backend
        .on_session_state(&verified.username, &req.machine_id, false);
    ctx.sessions.remove(&session_id);
    ctx.ipam.release(virtual_ip);
    info!(
        session_id = %session_id,
        user = %verified.username,
        vip = %virtual_ip,
        transport = session_transport_name,
        "tunnel session closed"
    );
}

async fn send_outbound_batch<C: ControlIo>(
    control: &mut C,
    packet_io: &mut Option<Box<dyn PacketIo>>,
    is_wg: bool,
    batch: Vec<Bytes>,
) -> Result<(), String> {
    if batch.is_empty() {
        return Ok(());
    }
    let mut overflow = Vec::new();
    if let Some(io) = packet_io.as_mut() {
        if let Some(max_payload) = io.max_payload_size() {
            let mut dg_batch = Vec::with_capacity(batch.len());
            for pkt in batch {
                if pkt.len() <= max_payload {
                    dg_batch.push(pkt);
                } else {
                    overflow.push(pkt);
                }
            }
            if !dg_batch.is_empty() {
                io.send_batch(&dg_batch).await?;
            }
        } else {
            io.send_batch(&batch).await?;
        }
    } else {
        overflow = batch;
    }
    if !overflow.is_empty() {
        let frames = overflow
            .into_iter()
            .map(|p| {
                if is_wg {
                    ControlFrame::WgPacket(p)
                } else {
                    ControlFrame::IpPacket(p)
                }
            })
            .collect();
        control.send_control_batch(frames).await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_active_loop<C: ControlIo>(
    ctx: &Arc<ServerContext>,
    session: &Arc<SessionHandle>,
    control: &mut C,
    mut packet_io: Option<Box<dyn PacketIo>>,
    mut wg: Option<WgTunnelCodec>,
    rx_packet: &mut mpsc::Receiver<Bytes>,
    rx_control: &mut mpsc::Receiver<ControlFrame>,
    shutdown_rx: &mut watch::Receiver<bool>,
) {
    let mut quota_tick = interval(Duration::from_secs(2));
    quota_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut wg_tick = interval(Duration::from_millis(250));
    wg_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    let _ = control.send_control(ControlFrame::Disconnect("server shutdown".to_string())).await;
                    break;
                }
            }
            _ = quota_tick.tick() => {
                let (remaining_bytes, unlimited, speed_limit_mbs) = ctx.auth_backend.get_quota(&session.username);
                let sync = ControlFrame::QuotaSync(QuotaSyncPayload {
                    remaining_bytes,
                    unlimited,
                    speed_limit_mbs,
                });
                if control.send_control(sync).await.is_err() {
                    break;
                }
            }
            _ = async {
                if wg.is_some() {
                    wg_tick.tick().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {
                if let Some(codec) = wg.as_mut() {
                    if let Some(wire) = codec.tick_timers() {
                        if send_outbound_batch(control, &mut packet_io, true, vec![wire])
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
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
                let mut batch = Vec::with_capacity(64);
                batch.push(pkt);
                while batch.len() < 64 {
                    match rx_packet.try_recv() {
                        Ok(next) => batch.push(next),
                        Err(_) => break,
                    }
                }
                if let Some(codec) = wg.as_mut() {
                    let mut wire_batch = Vec::with_capacity(batch.len());
                    for ip in &batch {
                        wire_batch.extend(codec.encapsulate_ip(ip));
                    }
                    if send_outbound_batch(control, &mut packet_io, true, wire_batch)
                        .await
                        .is_err()
                    {
                        break;
                    }
                } else if send_outbound_batch(control, &mut packet_io, false, batch)
                    .await
                    .is_err()
                {
                    break;
                }
            }
            res = async {
                match packet_io.as_mut() {
                    Some(io) => io.recv_batch(64).await,
                    None => std::future::pending().await,
                }
            } => {
                match res {
                    Ok(batch) => {
                        if let Some(codec) = wg.as_mut() {
                            let mut replies = Vec::new();
                            let mut ip_batch = Vec::with_capacity(batch.len());
                            for wire in &batch {
                                let out = codec.decapsulate_wire(wire);
                                replies.extend(out.to_network);
                                ip_batch.extend(out.to_tunnel);
                            }
                            if !replies.is_empty()
                                && send_outbound_batch(control, &mut packet_io, true, replies)
                                    .await
                                    .is_err()
                            {
                                break;
                            }
                            if !ip_batch.is_empty() {
                                ctx.router.handle_client_packet_batch(session, &ip_batch).await;
                            }
                        } else {
                            ctx.router.handle_client_packet_batch(session, &batch).await;
                        }
                    }
                    Err(_) => break,
                }
            }
            res = control.recv_control_batch(64) => {
                match res {
                    Ok(frames) => {
                        let mut ip_batch = Vec::new();
                        let mut wg_replies = Vec::new();
                        let mut wg_ip_batch = Vec::new();
                        let mut should_break = false;

                        for frame in frames {
                            match frame {
                                ControlFrame::IpPacket(pkt) if wg.is_none() => {
                                    ip_batch.push(pkt);
                                }
                                ControlFrame::WgPacket(wire) => {
                                    if let Some(codec) = wg.as_mut() {
                                        let out = codec.decapsulate_wire(&wire);
                                        wg_replies.extend(out.to_network);
                                        wg_ip_batch.extend(out.to_tunnel);
                                    }
                                }
                                ControlFrame::Ping { seq, client_ts_ms } => {
                                    let ts = if client_ts_ms == 0 { now_unix_ms() } else { client_ts_ms };
                                    let pong = ControlFrame::Pong {
                                        seq,
                                        client_ts_ms: ts,
                                        server_rx_bytes: session.rx_bytes.load(Ordering::Relaxed),
                                        server_tx_bytes: session.tx_bytes.load(Ordering::Relaxed),
                                    };
                                    if control.send_control(pong).await.is_err() {
                                        should_break = true;
                                        break;
                                    }
                                }
                                ControlFrame::TelemetryReport(report) => {
                                    session
                                        .client_cpu_tenths
                                        .store(report.client_cpu_tenths as u32, Ordering::Relaxed);
                                    session
                                        .client_mem_used_mb
                                        .store(report.client_mem_used_mb, Ordering::Relaxed);
                                    session
                                        .client_mem_total_mb
                                        .store(report.client_mem_total_mb, Ordering::Relaxed);
                                    ctx.auth_backend.on_telemetry_report(
                                        &session.username,
                                        &session.machine_id,
                                        &report,
                                    );
                                }
                                ControlFrame::Disconnect(_) => {
                                    should_break = true;
                                    break;
                                }
                                _ => {}
                            }
                        }

                        if !ip_batch.is_empty() {
                            ctx.router.handle_client_packet_batch(session, &ip_batch).await;
                        }
                        if !wg_replies.is_empty() {
                            let reply_frames = wg_replies
                                .into_iter()
                                .map(ControlFrame::WgPacket)
                                .collect();
                            if control.send_control_batch(reply_frames).await.is_err() {
                                break;
                            }
                        }
                        if !wg_ip_batch.is_empty() {
                            ctx.router.handle_client_packet_batch(session, &wg_ip_batch).await;
                        }
                        if should_break {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }
}
