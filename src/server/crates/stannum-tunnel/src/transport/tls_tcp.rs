use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use stannum_protocol::{
    build_server_tls_config, channel_binding_context, channel_binding_label, constant_time_eq,
    tunnel_h2_preface, write_control_frame, write_control_frames_batch, ControlFrame,
    ControlFrameReader, ALPN_H2, ALPN_HTTP11,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_rustls::server::TlsStream;
use tokio_rustls::TlsAcceptor;
use tracing::{info, warn};

use super::{run_session, ControlIo, IoFuture, ServerContext};

/// Replays bytes already peeked during ALPN `h2` demultiplexing before delegating to the
/// underlying TLS stream so legitimate HTTP/2 clients work seamlessly on the same port.
pub struct PrefixedStream<S> {
    prefix: Vec<u8>,
    pos: usize,
    inner: S,
}

impl<S> PrefixedStream<S> {
    pub fn new(prefix: Vec<u8>, inner: S) -> Self {
        Self {
            prefix,
            pos: 0,
            inner,
        }
    }

    pub fn empty(inner: S) -> Self {
        Self {
            prefix: Vec::new(),
            pos: 0,
            inner,
        }
    }

    pub fn inner(&self) -> &S {
        &self.inner
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for PrefixedStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.pos < self.prefix.len() {
            let remaining = &self.prefix[self.pos..];
            let take = remaining.len().min(buf.remaining());
            buf.put_slice(&remaining[..take]);
            self.pos += take;
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for PrefixedStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// Optional handler invoked for TLS 1.3 TCP connections carrying HTTPS (`http/1.1` or real `h2`).
pub trait HttpsStreamHandler: Send + Sync {
    fn handle(
        &self,
        stream: PrefixedStream<TlsStream<TcpStream>>,
        peer: SocketAddr,
    ) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

struct TlsTcpControlIo {
    stream: TlsStream<TcpStream>,
    reader: ControlFrameReader,
    pad: bool,
}

impl ControlIo for TlsTcpControlIo {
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
}

pub fn build_acceptor(
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    enable_https_alpn: bool,
) -> Result<TlsAcceptor, String> {
    let alpn: Vec<&[u8]> = if enable_https_alpn {
        vec![ALPN_H2, ALPN_HTTP11]
    } else {
        vec![ALPN_H2]
    };
    let tls_cfg = build_server_tls_config(certs, key, &alpn).map_err(|e| e.to_string())?;
    Ok(TlsAcceptor::from(Arc::new(tls_cfg)))
}

async fn read_preface_prefix(stream: &mut TlsStream<TcpStream>, target_len: usize) -> Vec<u8> {
    let mut peek = vec![0u8; target_len];
    let mut filled = 0usize;
    let deadline = tokio::time::timeout(Duration::from_secs(5), async {
        while filled < target_len {
            match stream.read(&mut peek[filled..]).await {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(_) => break,
            }
        }
    })
    .await;
    let _ = deadline;
    peek.truncate(filled);
    peek
}

async fn launch_tunnel_session(
    ctx: Arc<ServerContext>,
    tls: TlsStream<TcpStream>,
    peer: SocketAddr,
    shutdown: watch::Receiver<bool>,
) {
    let mut cb = [0u8; 32];
    let cb_label = channel_binding_label();
    let cb_ctx = channel_binding_context();
    if let Err(err) = tls.get_ref().1.export_keying_material(
        &mut cb,
        &cb_label,
        Some(&cb_ctx),
    ) {
        warn!(peer = %peer, error = %err, "failed to export TLS 1.3 channel binding");
        return;
    }
    let pad = ctx.config.enable_padding;
    let control = TlsTcpControlIo {
        stream: tls,
        reader: ControlFrameReader::new(),
        pad,
    };
    run_session(ctx, "TLS-TCP", cb, control, None, shutdown).await;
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
            "h2 (tunnel/HTTPS) + http/1.1"
        } else {
            "h2 (tunnel)"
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
                    let mut tls = match acceptor.accept(tcp).await {
                        Ok(s) => s,
                        Err(err) => {
                            warn!(peer = %peer, error = %err, "TLS 1.3 TCP handshake rejected/failed");
                            return;
                        }
                    };
                    let negotiated_alpn = tls.get_ref().1.alpn_protocol().map(|p| p.to_vec());
                    match negotiated_alpn.as_deref() {
                        Some(p) if p == ALPN_H2 => {
                            let expected_preface = tunnel_h2_preface();
                            let peek = read_preface_prefix(&mut tls, expected_preface.len()).await;
                            if peek.len() == expected_preface.len()
                                && constant_time_eq(&peek, &expected_preface)
                            {
                                launch_tunnel_session(ctx, tls, peer, shutdown).await;
                            } else if let Some(h) = handler {
                                h.handle(PrefixedStream::new(peek, tls), peer).await;
                            }
                        }
                        _ => {
                            if let Some(h) = handler {
                                h.handle(PrefixedStream::empty(tls), peer).await;
                            }
                        }
                    }
                });
            }
        }
    }
}
