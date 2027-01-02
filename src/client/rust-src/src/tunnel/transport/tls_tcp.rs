use std::sync::Arc;
use std::time::Duration;

use stannum_protocol::{
    build_client_tls_config, channel_binding_context, channel_binding_label, tunnel_h2_preface,
    write_control_frame, write_control_frames_batch, AuthMode, ControlFrame, ControlFrameReader,
    ALPN_H2,
};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;
use zeroize::Zeroizing;

use super::{
    classify_tls_or_transport_error, perform_client_handshake, resolve_target, ControlChannel,
    DialError, DialedSession, IoFuture, TransportKind,
};
use crate::tunnel::TunnelDialConfig;

const TCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

struct TlsTcpControl {
    stream: TlsStream<TcpStream>,
    reader: ControlFrameReader,
    pad: bool,
}

impl ControlChannel for TlsTcpControl {
    fn send_control(&mut self, frame: ControlFrame) -> IoFuture<'_, Result<(), String>> {
        let pad = self.pad;
        Box::pin(async move {
            write_control_frame(&mut self.stream, &frame, pad)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn send_control_batch(&mut self, frames: Vec<ControlFrame>) -> IoFuture<'_, Result<(), String>> {
        let pad = self.pad;
        Box::pin(async move {
            write_control_frames_batch(&mut self.stream, &frames, pad)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>> {
        Box::pin(async move {
            self.reader
                .read_frame(&mut self.stream)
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
                .read_frames_batch(&mut self.stream, max_frames)
                .await
                .map_err(|e| e.to_string())
        })
    }
}

pub async fn dial(cfg: &TunnelDialConfig, mode: AuthMode) -> Result<DialedSession, DialError> {
    crate::security::enforce_runtime_security().map_err(DialError::SecurityRejected)?;
    let (_host, server_addr, server_name) = resolve_target(&cfg.server).await?;
    // Disguise TLS 1.3 TCP fallback under standard HTTP/2 ALPN.
    let tls_cfg = build_client_tls_config(&cfg.tls_policy, &[ALPN_H2])
        .map_err(|e| DialError::SecurityRejected(e.to_string()))?;
    let connector = TlsConnector::from(Arc::new(tls_cfg));

    let tcp = match timeout(TCP_CONNECT_TIMEOUT, TcpStream::connect(server_addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => {
            return Err(DialError::TransportUnavailable(format!(
                "TCP 连接服务器失败：{err}"
            )))
        }
        Err(_) => {
            return Err(DialError::TransportUnavailable(
                "TCP 连接服务器超时".to_string(),
            ))
        }
    };
    let _ = tcp.set_nodelay(true);
    if let Ok(actual_peer) = tcp.peer_addr() {
        crate::security::verify_peer_not_hijacked(server_addr, actual_peer)
            .map_err(DialError::SecurityRejected)?;
    }

    let mut tls = match timeout(TCP_CONNECT_TIMEOUT, connector.connect(server_name, tcp)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => return Err(classify_tls_or_transport_error(err.to_string())),
        Err(_) => {
            return Err(DialError::TransportUnavailable(
                "TLS 1.3 握手超时".to_string(),
            ))
        }
    };

    let h2_preface = tunnel_h2_preface();
    timeout(TCP_CONNECT_TIMEOUT, async {
        tls.write_all(&h2_preface).await?;
        tls.flush().await
    })
    .await
    .map_err(|_| DialError::TransportUnavailable("发送 H2 隧道前置握手超时".to_string()))?
    .map_err(|e| DialError::TransportUnavailable(format!("发送 H2 隧道前置握手失败：{e}")))?;

    let mut cb = Zeroizing::new([0u8; 32]);
    let cb_label = channel_binding_label();
    let cb_ctx = channel_binding_context();
    tls.get_ref()
        .1
        .export_keying_material(&mut *cb, &cb_label, Some(&cb_ctx))
        .map_err(|e| DialError::SecurityRejected(format!("导出 TLS 通道绑定失败：{e}")))?;

    let mut control = TlsTcpControl {
        stream: tls,
        reader: ControlFrameReader::new(),
        pad: cfg.enable_padding,
    };
    let (auth, wg) = perform_client_handshake(&mut control, cfg, &cb, mode).await?;

    Ok(DialedSession {
        kind: TransportKind::TlsTcp,
        engine: cfg.engine,
        server_addr,
        auth,
        control: Box::new(control),
        packet: None,
        wg,
        close_fn: Box::new(|| {}),
    })
}
