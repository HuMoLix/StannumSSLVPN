use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use quinn::crypto::rustls::QuicClientConfig;
use quinn::{ClientConfig, Connection, Endpoint, RecvStream, SendStream, TransportConfig};
use stannum_protocol::{
    build_client_tls_config, decode_datagram, encode_datagram, read_control_frame,
    write_control_frame, AuthMode, ControlFrame, DatagramFrame, ALPN_STP1, CHANNEL_BINDING_CONTEXT,
    CHANNEL_BINDING_LABEL,
};
use tokio::time::timeout;

use super::{
    classify_tls_or_transport_error, perform_client_handshake, resolve_target, ControlChannel,
    DialError, DialedSession, IoFuture, PacketChannel, TransportKind,
};
use crate::tunnel::TunnelDialConfig;

const QUIC_CONNECT_TIMEOUT: Duration = Duration::from_millis(2500);

struct QuicControl {
    send: SendStream,
    recv: RecvStream,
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

    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>> {
        Box::pin(async move { read_control_frame(&mut self.recv).await.map_err(|e| e.to_string()) })
    }
}

struct QuicPacket {
    conn: Connection,
    pad: bool,
}

impl PacketChannel for QuicPacket {
    fn send_packet(&mut self, pkt: Bytes) -> IoFuture<'_, Result<(), String>> {
        let conn = self.conn.clone();
        let pad = self.pad;
        Box::pin(async move {
            let encoded = encode_datagram(&DatagramFrame::IpPacket(pkt), pad);
            match conn.send_datagram(encoded) {
                Ok(()) => Ok(()),
                Err(quinn::SendDatagramError::TooLarge) => Ok(()),
                Err(err) => Err(err.to_string()),
            }
        })
    }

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
                    Err(_) => {}
                }
            }
        })
    }
}

pub async fn dial(cfg: &TunnelDialConfig, mode: AuthMode) -> Result<DialedSession, DialError> {
    let (_host, server_addr, server_name) = resolve_target(&cfg.server).await?;
    let sni = match server_name {
        rustls::pki_types::ServerName::DnsName(d) => d.as_ref().to_string(),
        rustls::pki_types::ServerName::IpAddress(ip) => std::net::IpAddr::from(ip).to_string(),
        _ => server_addr.ip().to_string(),
    };

    let mut tls_cfg = build_client_tls_config(&cfg.tls_policy, &[ALPN_STP1])
        .map_err(|e| DialError::SecurityRejected(e.to_string()))?;
    tls_cfg.enable_early_data = false;

    let quic_crypto = QuicClientConfig::try_from(tls_cfg)
        .map_err(|e| DialError::SecurityRejected(format!("QUIC TLS 1.3 配置失败：{e}")))?;
    let mut client_cfg = ClientConfig::new(Arc::new(quic_crypto));

    let mut transport = TransportConfig::default();
    transport.datagram_receive_buffer_size(Some(2 * 1024 * 1024));
    transport.datagram_send_buffer_size(2 * 1024 * 1024);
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

    let mut cb = [0u8; 32];
    conn.export_keying_material(&mut cb, CHANNEL_BINDING_LABEL, CHANNEL_BINDING_CONTEXT)
        .map_err(|e| DialError::SecurityRejected(format!("导出 TLS 通道绑定失败：{e:?}")))?;

    let (send, recv) = match timeout(QUIC_CONNECT_TIMEOUT, conn.accept_bi()).await {
        Ok(Ok(pair)) => pair,
        Ok(Err(err)) => {
            return Err(DialError::TransportUnavailable(format!(
                "等待 QUIC 控制流失败：{err}"
            )))
        }
        Err(_) => {
            return Err(DialError::TransportUnavailable(
                "等待 QUIC 控制流超时".to_string(),
            ))
        }
    };

    let mut control = QuicControl {
        send,
        recv,
        pad: cfg.enable_padding,
    };
    let auth = perform_client_handshake(&mut control, cfg, &cb, mode).await?;

    let packet: Option<Box<dyn PacketChannel>> = if conn.max_datagram_size().is_some() {
        Some(Box::new(QuicPacket {
            conn: conn.clone(),
            pad: cfg.enable_padding,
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
        server_addr,
        auth,
        control: Box::new(control),
        packet,
        close_fn,
    })
}
