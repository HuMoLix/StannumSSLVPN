pub mod quic;
pub mod tls_tcp;

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::time::Duration;

use bytes::Bytes;
use rustls::pki_types::ServerName;
use stannum_protocol::{
    compute_client_auth_proof, compute_server_auth_proof, constant_time_eq, random_nonce, AuthMode,
    AuthRequest, AuthResponse, ControlFrame, TunnelEngine, WgKeypair, WgTunnelCodec,
    PROTOCOL_VERSION,
};
use tokio::net::lookup_host;
use tokio::time::timeout;

use super::TunnelDialConfig;

pub type IoFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Quic,
    TlsTcp,
}

impl TransportKind {
    pub fn protocol_label(self, engine: TunnelEngine) -> &'static str {
        match (self, engine) {
            (TransportKind::Quic, TunnelEngine::Stp1) => "STP · QUIC (TLS 1.3 / UDP)",
            (TransportKind::TlsTcp, TunnelEngine::Stp1) => "STP · TLS 1.3 (TCP)",
            (TransportKind::Quic, TunnelEngine::WireGuardObfs) => "WG · QUIC (TLS 1.3 / UDP)",
            (TransportKind::TlsTcp, TunnelEngine::WireGuardObfs) => "WG · TLS 1.3 (TCP)",
        }
    }
}

#[derive(Debug, Clone)]
pub enum DialError {
    TransportUnavailable(String),
    SecurityRejected(String),
    AuthRejected(String),
}

impl DialError {
    pub fn message(&self) -> &str {
        match self {
            Self::TransportUnavailable(m) | Self::SecurityRejected(m) | Self::AuthRejected(m) => m,
        }
    }

    pub fn is_fallback_allowed(&self) -> bool {
        matches!(self, Self::TransportUnavailable(_))
    }
}

impl std::fmt::Display for DialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

pub trait ControlChannel: Send {
    fn send_control(&mut self, frame: ControlFrame) -> IoFuture<'_, Result<(), String>>;
    fn send_control_batch(&mut self, frames: Vec<ControlFrame>) -> IoFuture<'_, Result<(), String>> {
        Box::pin(async move {
            for frame in frames {
                self.send_control(frame).await?;
            }
            Ok(())
        })
    }
    fn recv_control(&mut self) -> IoFuture<'_, Result<ControlFrame, String>>;
    fn recv_control_batch(
        &mut self,
        max_frames: usize,
    ) -> IoFuture<'_, Result<Vec<ControlFrame>, String>> {
        let _ = max_frames;
        Box::pin(async move { Ok(vec![self.recv_control().await?]) })
    }
}

pub trait PacketChannel: Send {
    fn set_wireguard_mode(&mut self, _enabled: bool) {}
    /// Maximum raw packet payload bytes that fit inside a single datagram frame.
    fn max_payload_size(&self) -> Option<usize> {
        None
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
    fn recv_packet(&mut self) -> IoFuture<'_, Result<Bytes, String>>;
    fn recv_batch(&mut self, max_batch: usize) -> IoFuture<'_, Result<Vec<Bytes>, String>> {
        let _ = max_batch;
        Box::pin(async move { Ok(vec![self.recv_packet().await?]) })
    }
}

pub struct DialedSession {
    pub kind: TransportKind,
    pub engine: TunnelEngine,
    pub server_addr: SocketAddr,
    pub auth: AuthResponse,
    pub control: Box<dyn ControlChannel>,
    pub packet: Option<Box<dyn PacketChannel>>,
    pub wg: Option<WgTunnelCodec>,
    pub close_fn: Box<dyn FnOnce() + Send>,
}

pub fn split_host_port(raw: &str) -> Result<(String, u16), DialError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DialError::TransportUnavailable("服务器地址不能为空".to_string()));
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        let (host, after) = rest
            .split_once(']')
            .ok_or_else(|| DialError::TransportUnavailable("IPv6 地址格式不正确".to_string()))?;
        let port = if let Some(p) = after.strip_prefix(':') {
            p.parse::<u16>()
                .map_err(|_| DialError::TransportUnavailable("端口号格式不正确".to_string()))?
        } else if after.is_empty() {
            443
        } else {
            return Err(DialError::TransportUnavailable("服务器地址格式不正确".to_string()));
        };
        return Ok((host.to_string(), port));
    }
    if let Some((host, port_str)) = trimmed.rsplit_once(':') {
        if !host.contains(':') {
            let port = port_str
                .parse::<u16>()
                .map_err(|_| DialError::TransportUnavailable("端口号格式不正确".to_string()))?;
            return Ok((host.to_string(), port));
        }
    }
    Ok((trimmed.to_string(), 443))
}

pub async fn resolve_target(raw: &str) -> Result<(String, SocketAddr, ServerName<'static>), DialError> {
    let (host, port) = split_host_port(raw)?;
    let addrs = lookup_host((host.as_str(), port))
        .await
        .map_err(|e| DialError::TransportUnavailable(format!("无法解析服务器地址 {host}: {e}")))?;
    let mut chosen: Option<SocketAddr> = None;
    for addr in addrs {
        if addr.is_ipv4() {
            chosen = Some(addr);
            break;
        }
        if chosen.is_none() {
            chosen = Some(addr);
        }
    }
    let server_addr = chosen
        .ok_or_else(|| DialError::TransportUnavailable(format!("未解析到服务器 IP: {host}")))?;
    let server_name = ServerName::try_from(host.clone())
        .map_err(|_| DialError::SecurityRejected(format!("无效的 TLS 服务器标识: {host}")))?;
    Ok((host, server_addr, server_name))
}

pub fn classify_tls_or_transport_error(raw: String) -> DialError {
    let lower = raw.to_ascii_lowercase();
    let is_security = lower.contains("certificate")
        || lower.contains("pin mismatch")
        || lower.contains("invalid peer")
        || lower.contains("unknown issuer")
        || lower.contains("signature")
        || lower.contains("tls 1.2")
        || lower.contains("expired")
        || lower.contains("not valid for name")
        || lower.contains("bad certificate");
    if is_security {
        DialError::SecurityRejected(format!("TLS 安全校验失败（已拦截疑似中间人连接）：{raw}"))
    } else {
        DialError::TransportUnavailable(raw)
    }
}

pub async fn perform_client_handshake(
    control: &mut dyn ControlChannel,
    cfg: &TunnelDialConfig,
    channel_binding: &[u8; 32],
    mode: AuthMode,
) -> Result<(AuthResponse, Option<WgTunnelCodec>), DialError> {
    let hello = match timeout(Duration::from_secs(10), control.recv_control()).await {
        Ok(Ok(ControlFrame::ServerHello(h))) => h,
        Ok(Ok(_)) => {
            return Err(DialError::SecurityRejected(
                "服务端握手消息异常（非 ServerHello）".to_string(),
            ))
        }
        Ok(Err(err)) => return Err(DialError::TransportUnavailable(format!("读取握手失败：{err}"))),
        Err(_) => return Err(DialError::TransportUnavailable("等待服务端握手超时".to_string())),
    };

    if hello.protocol_version != PROTOCOL_VERSION {
        return Err(DialError::SecurityRejected(format!(
            "不支持的隧道协议版本：{}",
            hello.protocol_version
        )));
    }

    let wg_kp = if mode == AuthMode::Tunnel && cfg.engine == TunnelEngine::WireGuardObfs {
        Some(WgKeypair::generate())
    } else {
        None
    };

    let client_nonce = random_nonce();
    let auth_proof = compute_client_auth_proof(
        &cfg.pw_key,
        channel_binding,
        &hello.server_nonce,
        &client_nonce,
        &cfg.machine_id,
    );

    let req = ControlFrame::AuthRequest(AuthRequest {
        username: cfg.username.clone(),
        machine_id: cfg.machine_id.clone(),
        requested_mtu: cfg.requested_mtu,
        mode,
        client_nonce,
        auth_proof,
        enable_padding: cfg.enable_padding && hello.padding_supported,
        engine: cfg.engine,
        wg_public_key: wg_kp.as_ref().map(|kp| kp.public_key),
    });
    control
        .send_control(req)
        .await
        .map_err(|e| DialError::TransportUnavailable(format!("发送认证请求失败：{e}")))?;

    let resp = match timeout(Duration::from_secs(10), control.recv_control()).await {
        Ok(Ok(ControlFrame::AuthResponse(r))) => r,
        Ok(Ok(_)) => {
            return Err(DialError::SecurityRejected(
                "服务端认证响应异常".to_string(),
            ))
        }
        Ok(Err(err)) => return Err(DialError::TransportUnavailable(format!("读取认证响应失败：{err}"))),
        Err(_) => return Err(DialError::TransportUnavailable("等待认证响应超时".to_string())),
    };

    if !resp.ok {
        return Err(DialError::AuthRejected(
            resp.error.unwrap_or_else(|| "认证失败".to_string()),
        ));
    }

    // Mutual authentication: verify server proved possession of both pw_key and TLS channel binding.
    let expected_server_proof = compute_server_auth_proof(
        &cfg.pw_key,
        channel_binding,
        &client_nonce,
        &hello.server_nonce,
    );
    match resp.server_proof {
        Some(actual) if constant_time_eq(&actual, &expected_server_proof) => {}
        _ => {
            return Err(DialError::SecurityRejected(
                "服务端双向通道认证失败，疑似存在中间人攻击".to_string(),
            ))
        }
    }

    let wg_codec = if let Some(kp) = wg_kp {
        if resp.engine != TunnelEngine::WireGuardObfs {
            return Err(DialError::SecurityRejected(
                "服务端未确认 WG 引擎协商".to_string(),
            ));
        }
        let server_wg_pub = resp.wg_public_key.ok_or_else(|| {
            DialError::SecurityRejected("服务端未返回 WireGuard 公钥".to_string())
        })?;
        Some(WgTunnelCodec::new(
            kp.private_key,
            server_wg_pub,
            *channel_binding,
            1,
            Some(25),
        ))
    } else {
        None
    };

    Ok((resp, wg_codec))
}

/// Dials QUIC (UDP + TLS 1.3 + RFC 9221 Datagrams) first; falls back to TLS 1.3 TCP ONLY on
/// transport/UDP unavailability — never on TLS certificate/pinning or auth rejection.
pub async fn dial_with_fallback(
    cfg: &TunnelDialConfig,
    mode: AuthMode,
) -> Result<DialedSession, DialError> {
    match quic::dial(cfg, mode).await {
        Ok(session) => Ok(session),
        Err(quic_err) => {
            if !cfg.allow_tcp_fallback || !quic_err.is_fallback_allowed() {
                return Err(quic_err);
            }
            tls_tcp::dial(cfg, mode).await
        }
    }
}
