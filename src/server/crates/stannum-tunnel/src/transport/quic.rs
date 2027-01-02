use std::sync::Arc;
use std::time::Duration;

use bytes::{Bytes, BytesMut};
use quinn::congestion::BbrConfig;
use quinn::crypto::rustls::QuicServerConfig;
use quinn::{
    Connection, Endpoint, MtuDiscoveryConfig, RecvStream, SendStream, ServerConfig,
    TransportConfig, VarInt,
};
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use stannum_protocol::{
    build_server_tls_config, channel_binding_context, channel_binding_label, constant_time_eq,
    decode_datagram, encode_datagram_into, tunnel_h3_preface, write_control_frame,
    write_control_frames_batch, ControlFrame, ControlFrameReader, DatagramFrame, ALPN_H3,
};
use tokio::sync::watch;
use tracing::{debug, info, warn};

use super::{run_session, ControlIo, IoFuture, PacketIo, ServerContext};

const QUIC_SLAB_CAPACITY: usize = 64 * 1024;
const H3_NO_ERROR: u32 = 0x100;

struct QuicControlIo {
    send: SendStream,
    recv: RecvStream,
    reader: ControlFrameReader,
    pad: bool,
}

impl ControlIo for QuicControlIo {
    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>> {
        Box::pin(async move {
            self.reader
                .read_frame(&mut self.recv)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn recv_control_batch(
        &mut self,
        max_frames: usize,
    ) -> IoFuture<'_, Result<Vec<ControlFrame>, String>> {
        Box::pin(async move {
            self.reader
                .read_frames_batch(&mut self.recv, max_frames)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn send_control(&mut self, frame: ControlFrame) -> IoFuture<'_, Result<(), String>> {
        let pad = self.pad;
        Box::pin(async move {
            write_control_frame(&mut self.send, &frame, pad)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn send_control_batch(&mut self, frames: Vec<ControlFrame>) -> IoFuture<'_, Result<(), String>> {
        let pad = self.pad;
        Box::pin(async move {
            write_control_frames_batch(&mut self.send, &frames, pad)
                .await
                .map_err(|e| e.to_string())
        })
    }
}

struct QuicPacketIo {
    conn: Connection,
    pad: bool,
    wg_mode: bool,
    enc_buf: BytesMut,
}

impl PacketIo for QuicPacketIo {
    fn set_wireguard_mode(&mut self, enabled: bool) {
        self.wg_mode = enabled;
    }

    fn max_payload_size(&self) -> Option<usize> {
        self.conn.max_datagram_size().map(|m| m.saturating_sub(2))
    }

    fn recv_packet(&mut self) -> IoFuture<'_, Result<Bytes, String>> {
        let conn = self.conn.clone();
        let wg_mode = self.wg_mode;
        Box::pin(async move {
            loop {
                let raw = conn.read_datagram().await.map_err(|e| e.to_string())?;
                match decode_datagram(raw) {
                    Ok(DatagramFrame::IpPacket(pkt)) if !wg_mode => return Ok(pkt),
                    Ok(DatagramFrame::WgPacket(pkt)) if wg_mode => return Ok(pkt),
                    Ok(DatagramFrame::Ping { seq, client_ts_ms }) => {
                        let mut slab = BytesMut::with_capacity(32);
                        let pong = encode_datagram_into(
                            &mut slab,
                            &DatagramFrame::Pong { seq, client_ts_ms },
                            false,
                            conn.max_datagram_size(),
                        );
                        let _ = conn.send_datagram(pong);
                    }
                    Ok(DatagramFrame::Pong { .. }) => {}
                    Ok(_) => debug!("dropped datagram frame mismatched with negotiated engine"),
                    Err(err) => debug!(error = %err, "ignored malformed QUIC datagram"),
                }
            }
        })
    }

    fn recv_batch(&mut self, max_batch: usize) -> IoFuture<'_, Result<Vec<Bytes>, String>> {
        let conn = self.conn.clone();
        let wg_mode = self.wg_mode;
        let limit = max_batch.max(1);
        Box::pin(async move {
            let mut batch = Vec::with_capacity(limit.min(64));
            let mut pong_slab = BytesMut::with_capacity(64);
            loop {
                let raw = conn.read_datagram().await.map_err(|e| e.to_string())?;
                match decode_datagram(raw) {
                    Ok(DatagramFrame::IpPacket(pkt)) if !wg_mode => {
                        batch.push(pkt);
                        break;
                    }
                    Ok(DatagramFrame::WgPacket(pkt)) if wg_mode => {
                        batch.push(pkt);
                        break;
                    }
                    Ok(DatagramFrame::Ping { seq, client_ts_ms }) => {
                        let pong = encode_datagram_into(
                            &mut pong_slab,
                            &DatagramFrame::Pong { seq, client_ts_ms },
                            false,
                            conn.max_datagram_size(),
                        );
                        let _ = conn.send_datagram(pong);
                    }
                    Ok(DatagramFrame::Pong { .. }) => {}
                    Ok(_) => debug!("dropped datagram frame mismatched with negotiated engine"),
                    Err(err) => debug!(error = %err, "ignored malformed QUIC datagram"),
                }
            }
            while batch.len() < limit {
                tokio::select! {
                    biased;
                    res = conn.read_datagram() => {
                        match res {
                            Ok(raw) => match decode_datagram(raw) {
                                Ok(DatagramFrame::IpPacket(pkt)) if !wg_mode => batch.push(pkt),
                                Ok(DatagramFrame::WgPacket(pkt)) if wg_mode => batch.push(pkt),
                                Ok(DatagramFrame::Ping { seq, client_ts_ms }) => {
                                    let pong = encode_datagram_into(
                                        &mut pong_slab,
                                        &DatagramFrame::Pong { seq, client_ts_ms },
                                        false,
                                        conn.max_datagram_size(),
                                    );
                                    let _ = conn.send_datagram(pong);
                                }
                                Ok(DatagramFrame::Pong { .. }) => {}
                                Ok(_) => debug!("dropped datagram frame mismatched with negotiated engine"),
                                Err(err) => debug!(error = %err, "ignored malformed QUIC datagram"),
                            },
                            Err(_) => break,
                        }
                    }
                    _ = std::future::ready(()) => break,
                }
            }
            Ok(batch)
        })
    }

    fn send_packet(&mut self, pkt: Bytes) -> IoFuture<'_, Result<(), String>> {
        let max_len = self.conn.max_datagram_size();
        let frame = if self.wg_mode {
            DatagramFrame::WgPacket(pkt)
        } else {
            DatagramFrame::IpPacket(pkt)
        };
        let encoded = encode_datagram_into(&mut self.enc_buf, &frame, self.pad, max_len);
        let conn = self.conn.clone();
        Box::pin(async move {
            let len = encoded.len();
            match conn.send_datagram(encoded) {
                Ok(()) => Ok(()),
                Err(quinn::SendDatagramError::TooLarge) => {
                    warn!(len, max_len = ?max_len, "dropped oversized QUIC datagram");
                    Ok(())
                }
                Err(err) => Err(err.to_string()),
            }
        })
    }

    fn send_batch(&mut self, pkts: &[Bytes]) -> IoFuture<'_, Result<(), String>> {
        let max_len = self.conn.max_datagram_size();
        let mut encoded_batch = Vec::with_capacity(pkts.len());
        for pkt in pkts {
            let frame = if self.wg_mode {
                DatagramFrame::WgPacket(pkt.clone())
            } else {
                DatagramFrame::IpPacket(pkt.clone())
            };
            encoded_batch.push(encode_datagram_into(
                &mut self.enc_buf,
                &frame,
                self.pad,
                max_len,
            ));
        }
        let conn = self.conn.clone();
        Box::pin(async move {
            for encoded in encoded_batch {
                let len = encoded.len();
                match conn.send_datagram(encoded) {
                    Ok(()) => {}
                    Err(quinn::SendDatagramError::TooLarge) => {
                        warn!(len, max_len = ?max_len, "dropped oversized QUIC datagram");
                    }
                    Err(err) => return Err(err.to_string()),
                }
            }
            Ok(())
        })
    }
}

pub fn bind_endpoint(
    listen_addr: std::net::SocketAddr,
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
) -> Result<Endpoint, String> {
    // Advertise only standard `h3` for anti-DPI; no legacy ALPN fallback.
    let mut tls_cfg =
        build_server_tls_config(certs, key, &[ALPN_H3]).map_err(|e| e.to_string())?;
    // Strictly disable 0-RTT to prevent replay attacks on tunnel auth.
    tls_cfg.max_early_data_size = 0;

    let quic_crypto = QuicServerConfig::try_from(tls_cfg)
        .map_err(|e| format!("failed to create QUIC TLS 1.3 server config: {e}"))?;
    let mut server_cfg = ServerConfig::with_crypto(Arc::new(quic_crypto));

    let mut transport = TransportConfig::default();
    transport.congestion_controller_factory(Arc::new(BbrConfig::default()));
    transport.enable_segmentation_offload(true);
    let mut pmtud = MtuDiscoveryConfig::default();
    pmtud.upper_bound(1472);
    pmtud.minimum_change(8);
    transport.mtu_discovery_config(Some(pmtud));
    transport.allow_spin(false);
    transport.datagram_receive_buffer_size(Some(4 * 1024 * 1024));
    transport.datagram_send_buffer_size(4 * 1024 * 1024);
    transport.send_window(16 * 1024 * 1024);
    transport.receive_window(VarInt::from_u32(16 * 1024 * 1024));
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
        info!(
            addr = %addr,
            alpn = "h3 (MASQUE preface)",
            "QUIC (TLS 1.3 + BBR + RFC 9221 Datagram) listener started"
        );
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
                    let cb_label = channel_binding_label();
                    let cb_ctx = channel_binding_context();
                    if let Err(err) = conn.export_keying_material(
                        &mut cb,
                        &cb_label,
                        &cb_ctx,
                    ) {
                        warn!(error = ?err, "failed to export QUIC TLS channel binding");
                        return;
                    }

                    // Active-probe resistance on ALPN `h3`: client must open the bi-stream
                    // and present the exact MASQUE-style preface before we emit ServerHello.
                    let (send, mut recv) =
                        match tokio::time::timeout(Duration::from_secs(5), conn.accept_bi()).await
                        {
                            Ok(Ok(pair)) => pair,
                            _ => {
                                conn.close(H3_NO_ERROR.into(), b"");
                                return;
                            }
                        };
                    let expected_preface = tunnel_h3_preface();
                    let mut preface = vec![0u8; expected_preface.len()];
                    let mut filled = 0usize;
                    let matched = tokio::time::timeout(Duration::from_secs(5), async {
                        while filled < preface.len() {
                            match recv.read(&mut preface[filled..]).await {
                                Ok(Some(n)) if n > 0 => {
                                    let end = filled + n;
                                    if preface[filled..end] != expected_preface[filled..end] {
                                        return false;
                                    }
                                    filled = end;
                                }
                                _ => return false,
                            }
                        }
                        constant_time_eq(&preface, &expected_preface)
                    })
                    .await;
                    let (send, recv) = match matched {
                        Ok(true) => (send, recv),
                        _ => {
                            debug!("closed QUIC h3 probe without valid MASQUE preface");
                            conn.close(H3_NO_ERROR.into(), b"");
                            return;
                        }
                    };

                    let pad = ctx.config.enable_padding;
                    let control = QuicControlIo {
                        send,
                        recv,
                        reader: ControlFrameReader::new(),
                        pad,
                    };
                    let packet_io: Option<Box<dyn PacketIo>> = if conn.max_datagram_size().is_some() {
                        Some(Box::new(QuicPacketIo {
                            conn: conn.clone(),
                            pad,
                            wg_mode: false,
                            enc_buf: BytesMut::with_capacity(QUIC_SLAB_CAPACITY),
                        }))
                    } else {
                        None
                    };
                    run_session(ctx, "QUIC", cb, control, packet_io, shutdown).await;
                    let _ = tokio::time::timeout(Duration::from_millis(150), conn.closed()).await;
                    conn.close(0u32.into(), b"session ended");
                });
            }
        }
    }
}
