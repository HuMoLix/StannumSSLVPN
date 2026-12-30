use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use quinn::crypto::rustls::QuicServerConfig;
use quinn::{Connection, Endpoint, RecvStream, SendStream, ServerConfig, TransportConfig};
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use stannum_protocol::{
    build_server_tls_config, decode_datagram, encode_datagram, read_control_frame,
    write_control_frame, ControlFrame, DatagramFrame, ALPN_STP1, CHANNEL_BINDING_CONTEXT,
    CHANNEL_BINDING_LABEL,
};
use tokio::sync::watch;
use tracing::{debug, info, warn};

use super::{run_session, ControlIo, IoFuture, PacketIo, ServerContext};

struct QuicControlIo {
    send: SendStream,
    recv: RecvStream,
    pad: bool,
}

impl ControlIo for QuicControlIo {
    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>> {
        Box::pin(async move { read_control_frame(&mut self.recv).await.map_err(|e| e.to_string()) })
    }

    fn send_control(&mut self, frame: ControlFrame) -> IoFuture<'_, Result<(), String>> {
        let pad = self.pad;
        Box::pin(async move {
            write_control_frame(&mut self.send, &frame, pad)
                .await
                .map_err(|e| e.to_string())
        })
    }
}

struct QuicPacketIo {
    conn: Connection,
    pad: bool,
}

impl PacketIo for QuicPacketIo {
    fn recv_packet(&mut self) -> IoFuture<'_, Result<Bytes, String>> {
        let conn = self.conn.clone();
        Box::pin(async move {
            loop {
                let raw = conn.read_datagram().await.map_err(|e| e.to_string())?;
                match decode_datagram(raw) {
                    Ok(DatagramFrame::IpPacket(pkt)) => return Ok(pkt),
                    Ok(DatagramFrame::Ping { seq, client_ts_ms }) => {
                        let pong = encode_datagram(&DatagramFrame::Pong { seq, client_ts_ms }, false);
                        let _ = conn.send_datagram(pong);
                    }
                    Ok(DatagramFrame::Pong { .. }) => {}
                    Err(err) => debug!(error = %err, "ignored malformed QUIC datagram"),
                }
            }
        })
    }

    fn send_packet(&mut self, pkt: Bytes) -> IoFuture<'_, Result<(), String>> {
        let conn = self.conn.clone();
        let pad = self.pad;
        Box::pin(async move {
            let encoded = encode_datagram(&DatagramFrame::IpPacket(pkt), pad);
            match conn.send_datagram(encoded) {
                Ok(()) => Ok(()),
                Err(quinn::SendDatagramError::TooLarge) => {
                    // Caller stays healthy; MTU-sized packets fit inside RFC 9221 datagrams.
                    debug!("dropped oversized QUIC datagram");
                    Ok(())
                }
                Err(err) => Err(err.to_string()),
            }
        })
    }
}

pub fn bind_endpoint(
    listen_addr: std::net::SocketAddr,
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
) -> Result<Endpoint, String> {
    let mut tls_cfg = build_server_tls_config(certs, key, &[ALPN_STP1]).map_err(|e| e.to_string())?;
    // Strictly disable 0-RTT to prevent replay attacks on tunnel auth.
    tls_cfg.max_early_data_size = 0;

    let quic_crypto = QuicServerConfig::try_from(tls_cfg)
        .map_err(|e| format!("failed to create QUIC TLS 1.3 server config: {e}"))?;
    let mut server_cfg = ServerConfig::with_crypto(Arc::new(quic_crypto));

    let mut transport = TransportConfig::default();
    transport.datagram_receive_buffer_size(Some(2 * 1024 * 1024));
    transport.datagram_send_buffer_size(2 * 1024 * 1024);
    transport.keep_alive_interval(Some(Duration::from_secs(10)));
    transport.max_idle_timeout(Some(
        Duration::from_secs(30)
            .try_into()
            .expect("valid idle timeout"),
    ));
    server_cfg.transport_config(Arc::new(transport));

    Endpoint::server(server_cfg, listen_addr)
        .map_err(|e| format!("failed to bind QUIC UDP socket {listen_addr}: {e}"))
}

pub async fn serve(
    endpoint: Endpoint,
    ctx: Arc<ServerContext>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    if let Ok(addr) = endpoint.local_addr() {
        info!(addr = %addr, "QUIC (TLS 1.3 + RFC 9221 Datagram) listener started");
    }

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    endpoint.close(0u32.into(), b"server shutdown");
                    break;
                }
            }
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else {
                    break;
                };
                let ctx = ctx.clone();
                let shutdown = shutdown_rx.clone();
                tokio::spawn(async move {
                    let conn = match incoming.await {
                        Ok(c) => c,
                        Err(err) => {
                            warn!(error = %err, "QUIC handshake rejected/failed");
                            return;
                        }
                    };
                    let mut cb = [0u8; 32];
                    if let Err(err) = conn.export_keying_material(
                        &mut cb,
                        CHANNEL_BINDING_LABEL,
                        CHANNEL_BINDING_CONTEXT,
                    ) {
                        warn!(error = ?err, "failed to export QUIC TLS channel binding");
                        return;
                    }
                    // Server opens the bi-stream so its immediate ServerHello materializes the
                    // stream on the client's `accept_bi()` with zero extra round trip (RFC 9000).
                    let (send, recv) = match conn.open_bi().await {
                        Ok(pair) => pair,
                        Err(err) => {
                            debug!(error = %err, "QUIC control stream open failed before auth");
                            return;
                        }
                    };
                    let pad = ctx.config.enable_padding;
                    let control = QuicControlIo { send, recv, pad };
                    let packet_io: Option<Box<dyn PacketIo>> = if conn.max_datagram_size().is_some() {
                        Some(Box::new(QuicPacketIo { conn: conn.clone(), pad }))
                    } else {
                        None
                    };
                    run_session(ctx, "QUIC", cb, control, packet_io, shutdown).await;
                    // Allow final control frames (e.g. Kick / Disconnect) to be delivered before CONNECTION_CLOSE.
                    let _ = tokio::time::timeout(Duration::from_millis(150), conn.closed()).await;
                    conn.close(0u32.into(), b"session ended");
                });
            }
        }
    }
}
