use std::cmp::Ordering;
use std::sync::Arc;
use std::time::Duration;

use stannum_protocol::{
    build_client_tls_config, ServerHiResponse, TlsVerificationPolicy, ALPN_HTTP11,
    PROTOCOL_VERSION, STANNUM_PROTOCOL_NAME, STANNUM_SERVER_SERVICE,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;

use crate::version::{compare_versions, format_display_version};

use super::transport::{classify_tls_or_transport_error, resolve_target};

const PROBE_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const PROBE_IO_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HTTP_RESP_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct ServerProbeOutcome {
    pub hi: ServerHiResponse,
    pub update_available: bool,
    pub latest_version_display: String,
    pub update_message: Option<String>,
}

/// Sends a strict TLS 1.3 `GET /api/hi` probe before login to verify that the target is a
/// genuine StannumVPN gateway and check protocol & client version compatibility.
pub async fn probe_server_hi(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    client_version: &str,
) -> Result<ServerProbeOutcome, String> {
    let (host, server_addr, server_name) = resolve_target(server)
        .await
        .map_err(|e| e.to_string())?;

    let tls_cfg = build_client_tls_config(tls_policy, &[ALPN_HTTP11]).map_err(|e| e.to_string())?;
    let connector = TlsConnector::from(Arc::new(tls_cfg));

    let tcp = match timeout(PROBE_CONNECT_TIMEOUT, TcpStream::connect(server_addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => return Err(format!("无法连接服务器（/api/hi）：{err}")),
        Err(_) => return Err("连接服务器超时（/api/hi）".to_string()),
    };
    let _ = tcp.set_nodelay(true);

    let mut tls = match timeout(PROBE_CONNECT_TIMEOUT, connector.connect(server_name, tcp)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => return Err(classify_tls_or_transport_error(err.to_string()).to_string()),
        Err(_) => return Err("TLS 1.3 握手超时（/api/hi）".to_string()),
    };

    let req = format!(
        "GET /api/hi HTTP/1.1\r\n\
         Host: {host}\r\n\
         User-Agent: Stannum-SSLVPN/{client_version}\r\n\
         X-Stannum-Client-Version: {client_version}\r\n\
         X-Stannum-Protocol-Version: {PROTOCOL_VERSION}\r\n\
         Accept: application/json\r\n\
         Connection: close\r\n\r\n"
    );

    timeout(PROBE_IO_TIMEOUT, async {
        tls.write_all(req.as_bytes()).await?;
        tls.flush().await
    })
    .await
    .map_err(|_| "发送 /api/hi 探测请求超时".to_string())?
    .map_err(|e| format!("发送 /api/hi 探测请求失败：{e}"))?;

    let mut raw = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let read_res = timeout(PROBE_IO_TIMEOUT, async {
        loop {
            let n = tls.read(&mut chunk).await?;
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&chunk[..n]);
            if raw.len() >= MAX_HTTP_RESP_BYTES {
                break;
            }
            if let Some(pos) = find_header_end(&raw) {
                if let Some(cl) = parse_content_length(&raw[..pos]) {
                    if raw.len() >= pos + 4 + cl {
                        break;
                    }
                }
            }
        }
        Ok::<(), std::io::Error>(())
    })
    .await;

    if let Err(_) = read_res {
        return Err("等待服务器 /api/hi 响应超时".to_string());
    }
    if let Ok(Err(err)) = read_res {
        return Err(format!("读取服务器 /api/hi 响应失败：{err}"));
    }

    let Some(header_end) = find_header_end(&raw) else {
        return Err("目标地址不是有效的 StannumVPN 服务器（/api/hi 响应异常）".to_string());
    };
    let head = String::from_utf8_lossy(&raw[..header_end]);
    let status_line = head.lines().next().unwrap_or("");
    if !(status_line.starts_with("HTTP/1.1 200") || status_line.starts_with("HTTP/1.0 200")) {
        return Err("目标地址不是有效的 StannumVPN 服务器（/api/hi 响应异常）".to_string());
    }

    let body_start = header_end + 4;
    let body = &raw[body_start..];
    let body = if let Some(cl) = parse_content_length(&raw[..header_end]) {
        &body[..cl.min(body.len())]
    } else {
        body
    };

    let hi: ServerHiResponse = serde_json::from_slice(body)
        .map_err(|_| "目标地址不是有效的 StannumVPN 服务器（服务标识不匹配）".to_string())?;
    if hi.service != STANNUM_SERVER_SERVICE {
        return Err("目标地址不是有效的 StannumVPN 服务器（服务标识不匹配）".to_string());
    }

    if hi.protocol != STANNUM_PROTOCOL_NAME || hi.protocol_version != PROTOCOL_VERSION {
        return Err(format!(
            "服务器隧道协议不匹配（服务端 {} v{}，客户端仅支持 {} v{}），请更新客户端",
            hi.protocol, hi.protocol_version, STANNUM_PROTOCOL_NAME, PROTOCOL_VERSION
        ));
    }

    let current_display = format_display_version(client_version);
    if !hi.min_client_version.trim().is_empty()
        && compare_versions(client_version, &hi.min_client_version) == Some(Ordering::Less)
    {
        return Err(format!(
            "客户端版本过低（当前 {current_display}，服务器最低要求 {}），请先更新客户端后再登录",
            format_display_version(&hi.min_client_version)
        ));
    }

    let latest_display = if hi.latest_client_version.trim().is_empty() {
        current_display.clone()
    } else {
        format_display_version(&hi.latest_client_version)
    };
    let update_available = !hi.latest_client_version.trim().is_empty()
        && compare_versions(client_version, &hi.latest_client_version) == Some(Ordering::Less);
    let update_message = update_available.then(|| {
        format!("发现服务器推荐的新版本 {latest_display}（当前 {current_display}），建议及时更新")
    });

    Ok(ServerProbeOutcome {
        hi,
        update_available,
        latest_version_display: latest_display,
        update_message,
    })
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_content_length(header_bytes: &[u8]) -> Option<usize> {
    let head = std::str::from_utf8(header_bytes).ok()?;
    for line in head.lines().skip(1) {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                return val.trim().parse::<usize>().ok();
            }
        }
    }
    None
}
