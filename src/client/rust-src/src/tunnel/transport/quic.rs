use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use bytes::{Bytes, BytesMut};
use quinn::congestion::BbrConfig;
use quinn::crypto::rustls::QuicClientConfig;
use quinn::{
    ClientConfig, Connection, Endpoint, MtuDiscoveryConfig, RecvStream, SendStream, TransportConfig,
    VarInt,
};
use stannum_protocol::{
    build_client_tls_config, channel_binding_context, channel_binding_label, decode_datagram,
    encode_datagram_into, tunnel_h3_preface, write_control_frame, write_control_frames_batch,
    AuthMode, ControlFrame, ControlFrameReader, DatagramFrame, ALPN_H3,
};
use tokio::io::AsyncWriteExt;
use tokio::time::timeout;
use zeroize::Zeroizing;

use super::{
    classify_tls_or_transport_error, perform_client_handshake, resolve_target, ControlChannel,
    DialError, DialedSession, IoFuture, PacketChannel, TransportKind,
};
use crate::tunnel::TunnelDialConfig;

const QUIC_CONNECT_TIMEOUT: Duration = Duration::from_millis(2500);
const QUIC_SLAB_CAPACITY: usize = 64 * 1024;

struct QuicControl {
    send: SendStream,
    recv: RecvStream,
    reader: ControlFrameReader,
    pad: bool,
}

impl ControlChannel for QuicControl {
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
}

struct QuicPacket {
    conn: Connection,
    pad: bool,
    wg_mode: bool,
    enc_buf: BytesMut,
}

impl PacketChannel for QuicPacket {
    fn set_wireguard_mode(&mut self, enabled: bool) {
        self.wg_mode = enabled;
    }

    fn max_payload_size(&self) -> Option<usize> {
        self.conn.max_datagram_size().map(|m| m.saturating_sub(2))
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
            match conn.send_datagram(encoded) {
                Ok(()) => Ok(()),
                Err(quinn::SendDatagramError::TooLarge) => Ok(()),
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
                match conn.send_datagram(encoded) {
                    Ok(()) => {}
                    Err(quinn::SendDatagramError::TooLarge) => {}
                    Err(err) => return Err(err.to_string()),
                }
            }
            Ok(())
        })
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
                    Ok(_) | Err(_) => {}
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
            // Wait until at least one packet matching the negotiated engine arrives.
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
                    Ok(_) | Err(_) => {}
                }
            }
            // Cancel-safe biased drain of immediately queued datagrams.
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
                                Ok(_) | Err(_) => {}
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
}

pub async fn dial(cfg: &TunnelDialConfig, mode: AuthMode) -> Result<DialedSession, DialError> {
    crate::security::enforce_runtime_security().map_err(DialError::SecurityRejected)?;
    let (_host, server_addr, server_name) = resolve_target(&cfg.server).await?;
    let sni = match server_name {
        rustls::pki_types::ServerName::DnsName(d) => d.as_ref().to_string(),
        rustls::pki_types::ServerName::IpAddress(ip) => std::net::IpAddr::from(ip).to_string(),
        _ => server_addr.ip().to_string(),
    };

    // Disguise QUIC tunnel under standard HTTP/3 ALPN so DPI sees ordinary H3 traffic.
    let mut tls_cfg = build_client_tls_config(&cfg.tls_policy, &[ALPN_H3])
        .map_err(|e| DialError::SecurityRejected(e.to_string()))?;
    tls_cfg.enable_early_data = false;

    let quic_crypto = QuicClientConfig::try_from(tls_cfg)
        .map_err(|e| DialError::SecurityRejected(format!("QUIC TLS 1.3 配置失败：{e}")))?;
    let mut client_cfg = ClientConfig::new(Arc::new(quic_crypto));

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
    client_cfg.transport_config(Arc::new(transport));

    let bind_addr = if server_addr.is_ipv4() {
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
    } else {
        SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))
    };
    let mut endpoint = Endpoint::client(bind_addr)
        .map_err(|e| DialError::TransportUnavailable(format!("创建 UDP 套接字失败：{e}")))?;
    endpoint.set_default_client_config(client_cfg);

    let connecting = endpoint
        .connect(server_addr, &sni)
        .map_err(|e| classify_tls_or_transport_error(e.to_string()))?;
    let conn = match timeout(QUIC_CONNECT_TIMEOUT, connecting).await {
        Ok(Ok(c)) => c,
        Ok(Err(err)) => return Err(classify_tls_or_transport_error(err.to_string())),
        Err(_) => {
            return Err(DialError::TransportUnavailable(
                "QUIC UDP 连接超时".to_string(),
            ))
        }
    };

    let mut cb = Zeroizing::new([0u8; 32]);
    let cb_label = channel_binding_label();
    let cb_ctx = channel_binding_context();
    conn.export_keying_material(&mut *cb, &cb_label, &cb_ctx)
        .map_err(|e| DialError::SecurityRejected(format!("导出 TLS 通道绑定失败：{e:?}")))?;

    // Open bi-stream and immediately flush MASQUE-style preface so the server verifies
    // the client before emitting ServerHello (active-probe resistance).
    let (mut send, recv) = match timeout(QUIC_CONNECT_TIMEOUT, conn.open_bi()).await {
        Ok(Ok(pair)) => pair,
        Ok(Err(err)) => {
            return Err(DialError::TransportUnavailable(format!(
                "创建 QUIC 控制流失败：{err}"
            )))
        }
        Err(_) => {
            return Err(DialError::TransportUnavailable(
                "创建 QUIC 控制流超时".to_string(),
            ))
        }
    };
    let h3_preface = tunnel_h3_preface();
    timeout(QUIC_CONNECT_TIMEOUT, async {
        send.write_all(&h3_preface).await?;
        send.flush().await
    })
    .await
    .map_err(|_| DialError::TransportUnavailable("发送隧道前置握手超时".to_string()))?
    .map_err(|e| DialError::TransportUnavailable(format!("发送隧道前置握手失败：{e}")))?;

    let mut control = QuicControl {
        send,
        recv,
        reader: ControlFrameReader::new(),
        pad: cfg.enable_padding,
    };
    let (auth, wg) = perform_client_handshake(&mut control, cfg, &cb, mode).await?;

    let packet: Option<Box<dyn PacketChannel>> = if conn.max_datagram_size().is_some() {
        Some(Box::new(QuicPacket {
            conn: conn.clone(),
            pad: cfg.enable_padding,
            wg_mode: wg.is_some(),
            enc_buf: BytesMut::with_capacity(QUIC_SLAB_CAPACITY),
        }))
    } else {
        None
    };

    let conn_for_close = conn.clone();
    let endpoint_for_close = endpoint.clone();
    let close_fn: Box<dyn FnOnce() + Send> = Box::new(move || {
        conn_for_close.close(0u32.into(), b"client disconnect");
        endpoint_for_close.close(0u32.into(), b"client disconnect");
    });

    Ok(DialedSession {
        kind: TransportKind::Quic,
        engine: cfg.engine,
        server_addr,
        auth,
        control: Box::new(control),
        packet,
        wg,
        close_fn,
    })
}
