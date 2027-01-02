use std::net::Ipv4Addr;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use bytes::Bytes;
use stannum_protocol::{
    build_icmp_echo_reply, ipv4_dst, ipv4_src, ControlFrame, QuotaSyncPayload,
};
use tracing::debug;

use crate::auth::TunnelAuthBackend;
use crate::session::{SessionHandle, SessionRegistry};
use crate::tun_io::ServerDataPlane;

pub struct PacketRouter {
    gateway_ip: Ipv4Addr,
    sessions: Arc<SessionRegistry>,
    auth_backend: Arc<dyn TunnelAuthBackend>,
    data_plane: Arc<dyn ServerDataPlane>,
}

impl PacketRouter {
    pub fn new(
        gateway_ip: Ipv4Addr,
        sessions: Arc<SessionRegistry>,
        auth_backend: Arc<dyn TunnelAuthBackend>,
        data_plane: Arc<dyn ServerDataPlane>,
    ) -> Self {
        Self {
            gateway_ip,
            sessions,
            auth_backend,
            data_plane,
        }
    }

    pub async fn handle_client_packet(&self, session: &Arc<SessionHandle>, pkt: Bytes) {
        self.handle_client_packet_batch(session, &[pkt]).await;
    }

    pub async fn handle_client_packet_batch(&self, session: &Arc<SessionHandle>, pkts: &[Bytes]) {
        let mut egress_batch = if self.data_plane.is_real_tun() {
            Vec::with_capacity(pkts.len())
        } else {
            Vec::new()
        };

        for pkt in pkts {
            let Some(src) = ipv4_src(pkt) else {
                continue;
            };
            let Some(dst) = ipv4_dst(pkt) else {
                continue;
            };

            // Anti-IP-spoofing: drop any packet whose source IP does not match this session's assigned IP.
            if src != session.virtual_ip {
                debug!(
                    user = %session.username,
                    assigned = %session.virtual_ip,
                    spoofed_src = %src,
                    "dropped spoofed packet"
                );
                continue;
            }

            // Enforce per-session token bucket bandwidth cap before forwarding.
            session.rate_limiter.consume(pkt.len()).await;
            session
                .rx_bytes
                .fetch_add(pkt.len() as u64, Ordering::Relaxed);

            let (remaining, unlimited, exhausted) = self
                .auth_backend
                .deduct_quota(&session.username, pkt.len() as u64);
            if exhausted && !unlimited {
                let _ = session
                    .tx_control
                    .try_send(ControlFrame::QuotaSync(QuotaSyncPayload {
                        remaining_bytes: 0,
                        unlimited: false,
                        speed_limit_mbs: None,
                    }));
                let _ = session
                    .tx_control
                    .try_send(ControlFrame::Kick("流量配额已用尽".to_string()));
                return;
            }
            let _ = remaining;

            // Built-in gateway ICMP echo responder (works even without OS TUN/NAT).
            if dst == self.gateway_ip {
                if let Some(reply) = build_icmp_echo_reply(pkt) {
                    let bytes = Bytes::from(reply);
                    session
                        .tx_bytes
                        .fetch_add(bytes.len() as u64, Ordering::Relaxed);
                    let _ = session.tx_packet.try_send(bytes);
                }
                continue;
            }

            // Client-to-client virtual LAN mesh forwarding.
            if let Some(peer) = self.sessions.get_by_ip(dst) {
                if peer.session_id != session.session_id {
                    let (peer_rem, peer_unl, peer_exh) = self
                        .auth_backend
                        .deduct_quota(&peer.username, pkt.len() as u64);
                    let _ = peer_rem;
                    if peer_exh && !peer_unl {
                        let _ = peer
                            .tx_control
                            .try_send(ControlFrame::Kick("流量配额已用尽".to_string()));
                        continue;
                    }
                    peer.tx_bytes
                        .fetch_add(pkt.len() as u64, Ordering::Relaxed);
                    let _ = peer.tx_packet.try_send(pkt.clone());
                }
                continue;
            }

            // Collect external packets for a single batched egress write.
            if self.data_plane.is_real_tun() {
                egress_batch.push(pkt.clone());
            }
        }

        if !egress_batch.is_empty() {
            if let Err(err) = self.data_plane.send_batch(&egress_batch).await {
                debug!(error = %err, "egress batch send failed");
            }
        }
    }

    /// Reads return packets in batches from server TUN and dispatches them to matching client sessions.
    pub async fn run_egress_ingress_loop(
        self: Arc<Self>,
        mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
    ) {
        if !self.data_plane.is_real_tun() {
            return;
        }
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                res = self.data_plane.recv_batch(64) => {
                    let Ok(batch) = res else {
                        break;
                    };
                    for pkt in batch {
                        let Some(dst) = ipv4_dst(&pkt) else {
                            continue;
                        };
                        if let Some(session) = self.sessions.get_by_ip(dst) {
                            let (_, unlimited, exhausted) = self
                                .auth_backend
                                .deduct_quota(&session.username, pkt.len() as u64);
                            if exhausted && !unlimited {
                                let _ = session
                                    .tx_control
                                    .try_send(ControlFrame::Kick("流量配额已用尽".to_string()));
                                continue;
                            }
                            session
                                .tx_bytes
                                .fetch_add(pkt.len() as u64, Ordering::Relaxed);
                            let _ = session.tx_packet.try_send(pkt);
                        }
                    }
                }
            }
        }
    }
}
