use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;

use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use stannum_protocol::{
    build_server_tls_config, read_control_frame, write_control_frame, ControlFrame, ALPN_HTTP11,
    ALPN_STP1, CHANNEL_BINDING_CONTEXT, CHANNEL_BINDING_LABEL,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_rustls::server::TlsStream;
use tokio_rustls::TlsAcceptor;
use tracing::{info, warn};

use super::{run_session, ControlIo, IoFuture, ServerContext};

/// Optional handler invoked for TLS 1.3 TCP connections whose negotiated ALPN is not `stannum-stp1`
/// (e.g., `http/1.1` external APIs served by `stannum-api` on the same port).
pub trait HttpsStreamHandler: Send + Sync {
    fn handle(
        &self,
        stream: TlsStream<TcpStream>,
        peer: SocketAddr,
    ) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

struct TlsTcpControlIo {
    stream: TlsStream<TcpStream>,
    pad: bool,
}

impl ControlIo for TlsTcpControlIo {
    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>> {
        Box::pin(async move {
            read_control_frame(&mut self.stream)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn send_control(&mut self, frame: ControlFrame) -> IoFuture<'_, Result<(), String>> {
        let pad = self.pad;
        Box::pin(async move {
            write_control_frame(&mut self.stream, &frame, pad)
                .await
                .map_err(|e| e.to_string())
        })
    }
}

pub fn build_acceptor(
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    enable_https_alpn: bool,
) -> Result<TlsAcceptor, String> {
    let alpn: Vec<&[u8]> = if enable_https_alpn {
        vec![ALPN_STP1, ALPN_HTTP11]
    } else {
        vec![ALPN_STP1]
    };
    let tls_cfg = build_server_tls_config(certs, key, &alpn).map_err(|e| e.to_string())?;
    Ok(TlsAcceptor::from(Arc::new(tls_cfg)))
}

pub async fn serve(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    ctx: Arc<ServerContext>,
    https_handler: Option<Arc<dyn HttpsStreamHandler>>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    if let Ok(addr) = listener.local_addr() {
        let mode = if https_handler.is_some() {
            "stannum-stp1 + http/1.1"
        } else {
            "stannum-stp1"
        };
        info!(addr = %addr, alpn = mode, "TLS 1.3 TCP listener started");
    }

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (tcp, peer) = match accepted {
                    Ok(pair) => pair,
                    Err(err) => {
                        warn!(error = %err, "TCP accept error");
                        continue;
                    }
                };
                let _ = tcp.set_nodelay(true);
                let acceptor = acceptor.clone();
                let ctx = ctx.clone();
                let handler = https_handler.clone();
                let shutdown = shutdown_rx.clone();
                tokio::spawn(async move {
                    let tls = match acceptor.accept(tcp).await {
                        Ok(s) => s,
                        Err(err) => {
                            warn!(peer = %peer, error = %err, "TLS 1.3 TCP handshake rejected/failed");
                            return;
                        }
                    };
                    let negotiated_alpn = tls.get_ref().1.alpn_protocol().map(|p| p.to_vec());
                    if negotiated_alpn.as_deref() == Some(ALPN_STP1) || handler.is_none() {
                        let mut cb = [0u8; 32];
                        if let Err(err) = tls.get_ref().1.export_keying_material(
                            &mut cb,
                            CHANNEL_BINDING_LABEL,
                            Some(CHANNEL_BINDING_CONTEXT),
                        ) {
                            warn!(peer = %peer, error = %err, "failed to export TLS 1.3 channel binding");
                            return;
                        }
                        let pad = ctx.config.enable_padding;
                        let control = TlsTcpControlIo { stream: tls, pad };
                        run_session(ctx, "TLS-TCP", cb, control, None, shutdown).await;
                    } else if let Some(h) = handler {
                        h.handle(tls, peer).await;
                    }
                });
            }
        }
    }
}
