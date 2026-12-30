use std::sync::Arc;
use std::time::Duration;

use stannum_protocol::{
    build_client_tls_config, read_control_frame, write_control_frame, AuthMode, ControlFrame,
    ALPN_STP1, CHANNEL_BINDING_CONTEXT, CHANNEL_BINDING_LABEL,
};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;

use super::{
    classify_tls_or_transport_error, perform_client_handshake, resolve_target, ControlChannel,
    DialError, DialedSession, IoFuture, TransportKind,
};
use crate::tunnel::TunnelDialConfig;

const TCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

struct TlsTcpControl {
    stream: TlsStream<TcpStream>,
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

    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>> {
        Box::pin(async move {
            read_control_frame(&mut self.stream)
                .await
                .map_err(|e| e.to_string())
        })
    }
}

pub async fn dial(cfg: &TunnelDialConfig, mode: AuthMode) -> Result<DialedSession, DialError> {
    let (_host, server_addr, server_name) = resolve_target(&cfg.server).await?;
    let tls_cfg = build_client_tls_config(&cfg.tls_policy, &[ALPN_STP1])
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

    let tls = match timeout(TCP_CONNECT_TIMEOUT, connector.connect(server_name, tcp)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => return Err(classify_tls_or_transport_error(err.to_string())),
        Err(_) => {
            return Err(DialError::TransportUnavailable(
                "TLS 1.3 握手超时".to_string(),
            ))
        }
    };

    let mut cb = [0u8; 32];
    tls.get_ref()
        .1
        .export_keying_material(&mut cb, CHANNEL_BINDING_LABEL, Some(CHANNEL_BINDING_CONTEXT))
        .map_err(|e| DialError::SecurityRejected(format!("导出 TLS 通道绑定失败：{e}")))?;

    let mut control = TlsTcpControl {
        stream: tls,
        pad: cfg.enable_padding,
    };
    let auth = perform_client_handshake(&mut control, cfg, &cb, mode).await?;

    Ok(DialedSession {
        kind: TransportKind::TlsTcp,
        server_addr,
        auth,
        control: Box::new(control),
        packet: None,
        close_fn: Box::new(|| {}),
    })
}
