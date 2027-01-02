use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::Serialize;
use stannum_protocol::{
    api_channel_binding_context, api_channel_binding_label, build_cert_probe_tls_config,
    build_client_tls_config, cert_sha256_hex, cert_spki_sha256_hex, compute_api_cb_sig, decode_hex,
    normalize_server_address, now_unix_ms, parse_inspected_cert_chain, random_nonce_hex,
    verify_hi_cb_sig, ApiResponse, ApiStatus, EnvelopeSession, ForceUpdateReason,
    InspectedServerCert, ServerHiResponse, ServerUpdateVersionResponse, TlsVerificationPolicy,
    UpdateCheckResponse, ALPN_HTTP11, ENVELOPE_ALG_V1, HEADER_CB_SIG, HEADER_CLIENT_FP,
    HEADER_CLIENT_VERSION, HEADER_ENVELOPE_AAD_TAG, HEADER_ENVELOPE_ALG, HEADER_ENVELOPE_EPK,
    HEADER_NONCE, HEADER_PROTOCOL_VERSION, HEADER_TIMESTAMP, PROTOCOL_VERSION,
    STANNUM_PROTOCOL_NAME, STANNUM_SERVER_SERVICE,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use zeroize::Zeroizing;

use crate::version::format_display_version;

use super::transport::{classify_tls_or_transport_error, resolve_target};

const PROBE_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const PROBE_IO_TIMEOUT: Duration = Duration::from_secs(5);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_HTTP_RESP_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct ServerProbeOutcome {
    pub hi: ServerHiResponse,
    pub update_available: bool,
    pub force_update: bool,
    pub force_update_reason: Option<ForceUpdateReason>,
    pub latest_version_display: String,
    pub required_client_version: String,
    pub update_message: Option<String>,
    pub clock_skew_ms: i64,
    pub api_enc_pubkey: [u8; 32],
}

fn calibrated_unix_ms(clock_offset_ms: i64) -> u64 {
    (now_unix_ms() as i64)
        .saturating_add(clock_offset_ms)
        .max(0) as u64
}

async fn connect_tls_http(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    path_and_query: &str,
) -> Result<(String, tokio_rustls::client::TlsStream<TcpStream>, Zeroizing<[u8; 32]>), String> {
    crate::security::enforce_runtime_security()
        .map_err(|e| format!("GET {server} {path_and_query} error: security guard blocked ({e})"))?;
    let (host, server_addr, server_name) = resolve_target(server)
        .await
        .map_err(|e| format!("GET {server} {path_and_query} error: dns resolve failed ({e})"))?;

    let tls_cfg = build_client_tls_config(tls_policy, &[ALPN_HTTP11])
        .map_err(|e| format!("GET {server} {path_and_query} error: tls config failed ({e})"))?;
    let connector = TlsConnector::from(Arc::new(tls_cfg));

    let tcp = match timeout(PROBE_CONNECT_TIMEOUT, TcpStream::connect(server_addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => {
            return Err(format!(
                "GET {server} {path_and_query} error: tcp connect failed ({err})"
            ));
        }
        Err(_) => {
            return Err(format!(
                "GET {server} {path_and_query} error: tcp connect timeout"
            ));
        }
    };
    let _ = tcp.set_nodelay(true);
    if let Ok(actual_peer) = tcp.peer_addr() {
        crate::security::verify_peer_not_hijacked(server_addr, actual_peer).map_err(|e| {
            format!("GET {server} {path_and_query} error: loopback hijack detected ({e})")
        })?;
    }

    let tls = match timeout(PROBE_CONNECT_TIMEOUT, connector.connect(server_name, tcp)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => {
            let classified = classify_tls_or_transport_error(err.to_string());
            return Err(format!(
                "GET {server} {path_and_query} error: tls handshake failed ({classified})"
            ));
        }
        Err(_) => {
            return Err(format!(
                "GET {server} {path_and_query} error: tls handshake timeout"
            ));
        }
    };

    let mut tls_cb = Zeroizing::new([0u8; 32]);
    let cb_label = api_channel_binding_label();
    let cb_ctx = api_channel_binding_context();
    tls.get_ref()
        .1
        .export_keying_material(&mut *tls_cb, &cb_label, Some(&cb_ctx))
        .map_err(|e| {
            format!("GET {server} {path_and_query} error: tls channel binding export failed ({e})")
        })?;

    Ok((host, tls, tls_cb))
}

/// Returns true when a TLS error indicates an untrusted/self-signed/unrecognized certificate
/// (eligible for first-time Scheme B user confirmation), and strictly false for pin mismatches.
pub fn is_untrusted_cert_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    if lower.contains("pin mismatch") || lower.contains("tamper") {
        return false;
    }
    lower.contains("unknown issuer")
        || lower.contains("unknownissuer")
        || lower.contains("invalid peer certificate")
        || lower.contains("not valid for name")
        || lower.contains("notvalidforname")
        || lower.contains("self-signed")
        || lower.contains("self signed")
        || lower.contains("expired")
        || lower.contains("unknownca")
}

/// Performs a one-shot TLS 1.3 probe (capturing the peer certificate chain) to retrieve the
/// server's X.509 certificate and verify `/api/hi` identity + channel binding + SPKI match
/// before closing immediately without sending any credentials.
pub async fn fetch_server_certificate(
    server: &str,
    client_version: &str,
    client_fp: &str,
) -> Result<InspectedServerCert, String> {
    crate::security::enforce_runtime_security()
        .map_err(|e| format!("CERT-PROBE {server} error: security guard blocked ({e})"))?;
    let (host, server_addr, server_name) = resolve_target(server)
        .await
        .map_err(|e| format!("CERT-PROBE {server} error: dns resolve failed ({e})"))?;

    let (tls_cfg, captured_chain) = build_cert_probe_tls_config(&[ALPN_HTTP11])
        .map_err(|e| format!("CERT-PROBE {server} error: tls config failed ({e})"))?;
    let connector = TlsConnector::from(Arc::new(tls_cfg));

    let tcp = match timeout(PROBE_CONNECT_TIMEOUT, TcpStream::connect(server_addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => {
            return Err(format!("CERT-PROBE {server} error: tcp connect failed ({err})"));
        }
        Err(_) => {
            return Err(format!("CERT-PROBE {server} error: tcp connect timeout"));
        }
    };
    let _ = tcp.set_nodelay(true);
    if let Ok(actual_peer) = tcp.peer_addr() {
        crate::security::verify_peer_not_hijacked(server_addr, actual_peer).map_err(|e| {
            format!("CERT-PROBE {server} error: loopback hijack detected ({e})")
        })?;
    }

    let mut tls = match timeout(PROBE_CONNECT_TIMEOUT, connector.connect(server_name, tcp)).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => {
            let classified = classify_tls_or_transport_error(err.to_string());
            return Err(format!(
                "CERT-PROBE {server} error: tls handshake failed ({classified})"
            ));
        }
        Err(_) => {
            return Err(format!("CERT-PROBE {server} error: tls handshake timeout"));
        }
    };

    let chain_der = captured_chain
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    if chain_der.is_empty() {
        return Err(format!(
            "CERT-PROBE {server} error: server presented empty certificate chain"
        ));
    }

    let mut tls_cb = Zeroizing::new([0u8; 32]);
    let cb_label = api_channel_binding_label();
    let cb_ctx = api_channel_binding_context();
    tls.get_ref()
        .1
        .export_keying_material(&mut *tls_cb, &cb_label, Some(&cb_ctx))
        .map_err(|e| {
            format!("CERT-PROBE {server} error: tls channel binding export failed ({e})")
        })?;

    let ts_ms = now_unix_ms().to_string();
    let nonce = random_nonce_hex(16);
    let req = format!(
        "GET /api/hi HTTP/1.1\r\n\
         Host: {host}\r\n\
         Accept: application/json\r\n\
         Connection: close\r\n\
         User-Agent: Stannum-SSLVPN/{client_version}\r\n\
         {HEADER_CLIENT_FP}: {client_fp}\r\n\
         {HEADER_CLIENT_VERSION}: {client_version}\r\n\
         {HEADER_PROTOCOL_VERSION}: {PROTOCOL_VERSION}\r\n\
         {HEADER_TIMESTAMP}: {ts_ms}\r\n\
         {HEADER_NONCE}: {nonce}\r\n\r\n"
    );
    timeout(PROBE_IO_TIMEOUT, async {
        tls.write_all(req.as_bytes()).await?;
        tls.flush().await
    })
    .await
    .map_err(|_| format!("CERT-PROBE {server} error: /api/hi write timeout"))?
    .map_err(|e| format!("CERT-PROBE {server} error: /api/hi write failed ({e})"))?;

    let mut raw = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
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
    let _ = tls.shutdown().await;

    if read_res.is_err() {
        return Err(format!("CERT-PROBE {server} error: /api/hi read timeout"));
    }
    if let Ok(Err(err)) = read_res {
        return Err(format!("CERT-PROBE {server} error: /api/hi read failed ({err})"));
    }

    let Some(header_end) = find_header_end(&raw) else {
        return Err(format!("CERT-PROBE {server} error: malformed /api/hi response"));
    };
    let head = String::from_utf8_lossy(&raw[..header_end]);
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("CERT-PROBE {server} error: invalid http status ({status_line})"))?;
    if status_code != 200 {
        return Err(format!("CERT-PROBE {server} error: /api/hi http status {status_code}"));
    }

    let mut resp_headers = HashMap::new();
    for line in lines {
        if let Some((name, val)) = line.split_once(':') {
            resp_headers.insert(name.trim().to_ascii_lowercase(), val.trim().to_string());
        }
    }
    let body_start = header_end + 4;
    let raw_body = &raw[body_start..];
    let body = if resp_headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
    {
        decode_chunked_body(raw_body)
            .ok_or_else(|| format!("CERT-PROBE {server} error: invalid chunked body"))?
    } else if let Some(cl) = resp_headers
        .get("content-length")
        .and_then(|s| s.parse::<usize>().ok())
    {
        raw_body[..cl.min(raw_body.len())].to_vec()
    } else {
        raw_body.to_vec()
    };

    let env: ApiResponse<ServerHiResponse> = serde_json::from_slice(&body)
        .map_err(|e| format!("CERT-PROBE {server} error: json schema invalid ({e})"))?;
    if env.status != ApiStatus::Success || env.code != 200 {
        return Err(format!(
            "CERT-PROBE {server} error: envelope status={:?} code={}",
            env.status, env.code
        ));
    }
    let hi = env
        .data
        .ok_or_else(|| format!("CERT-PROBE {server} error: missing data field"))?;
    if hi.service != STANNUM_SERVER_SERVICE {
        return Err(format!(
            "CERT-PROBE {server} error: service marker mismatch ({})",
            hi.service
        ));
    }

    let Some(cb_sig) = resp_headers.get(HEADER_CB_SIG) else {
        return Err(format!(
            "CERT-PROBE {server} error: missing {HEADER_CB_SIG} header"
        ));
    };
    if !verify_hi_cb_sig(&tls_cb, &nonce, &hi.api_enc_pubkey, hi.server_time_ms, cb_sig) {
        return Err(format!(
            "CERT-PROBE {server} error: channel binding verification failed (suspected MITM proxy)"
        ));
    }

    let leaf_spki_hex = cert_spki_sha256_hex(&chain_der[0])
        .map_err(|e| format!("CERT-PROBE {server} error: leaf SPKI parse failed ({e})"))?;
    if !hi.spki_sha256.trim().is_empty()
        && !hi.spki_sha256.trim().eq_ignore_ascii_case(&leaf_spki_hex)
    {
        return Err(format!(
            "CERT-PROBE {server} error: SPKI mismatch between TLS cert and /api/hi (suspected MITM proxy)"
        ));
    }

    parse_inspected_cert_chain(&normalize_server_address(server), &hi.server_name, &chain_der)
        .map_err(|e| format!("CERT-PROBE {server} error: cert parse failed ({e})"))
}

/// Performs a strict TLS 1.3 HTTP/1.1 round-trip with runtime security check, anti-loopback-hijack
/// guard, and optional TLS 1.3 channel-binding signing over the exported keying material.
async fn tls_http_round_trip(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    method: &str,
    path_and_query: &str,
    extra_headers: Vec<(String, String)>,
    body: &[u8],
    cb_signer: Option<(&str, &str, &str, &str)>,
) -> Result<(u16, HashMap<String, String>, Vec<u8>, Zeroizing<[u8; 32]>), String> {
    let (host, mut tls, tls_cb) = connect_tls_http(server, tls_policy, path_and_query).await?;

    let mut req = format!(
        "{method} {path_and_query} HTTP/1.1\r\n\
         Host: {host}\r\n\
         Accept: application/octet-stream, application/json\r\n\
         Connection: close\r\n"
    );
    for (k, v) in extra_headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some((m, pq, ts, nonce)) = cb_signer {
        let sig = compute_api_cb_sig(&tls_cb, m, pq, ts, nonce, body);
        req.push_str(&format!("{HEADER_CB_SIG}: {sig}\r\n"));
    }
    if !body.is_empty() {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");

    timeout(PROBE_IO_TIMEOUT, async {
        tls.write_all(req.as_bytes()).await?;
        if !body.is_empty() {
            tls.write_all(body).await?;
        }
        tls.flush().await
    })
    .await
    .map_err(|_| format!("{method} {server} {path_and_query} error: request write timeout"))?
    .map_err(|e| format!("{method} {server} {path_and_query} error: request write failed ({e})"))?;

    let mut raw = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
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

    if read_res.is_err() {
        return Err(format!(
            "{method} {server} {path_and_query} error: response read timeout"
        ));
    }
    if let Ok(Err(err)) = read_res {
        return Err(format!(
            "{method} {server} {path_and_query} error: response read failed ({err})"
        ));
    }

    let Some(header_end) = find_header_end(&raw) else {
        return Err(format!(
            "{method} {server} {path_and_query} error: malformed http response"
        ));
    };
    let head = String::from_utf8_lossy(&raw[..header_end]);
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| {
            format!("{method} {server} {path_and_query} error: invalid http status line ({status_line})")
        })?;

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, val)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), val.trim().to_string());
        }
    }

    let body_start = header_end + 4;
    let raw_body = &raw[body_start..];
    let resp_body = if headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
    {
        decode_chunked_body(raw_body).ok_or_else(|| {
            format!("{method} {server} {path_and_query} error: invalid chunked body")
        })?
    } else if let Some(cl) = headers
        .get("content-length")
        .and_then(|s| s.parse::<usize>().ok())
    {
        raw_body[..cl.min(raw_body.len())].to_vec()
    } else {
        raw_body.to_vec()
    };

    Ok((status_code, headers, resp_body, tls_cb))
}

/// Sends a strict TLS 1.3 `GET /api/hi` probe before login with client `fp`, version,
/// protocol version, 13-digit ms timestamp, and nonce. Errors contain exact technical
/// details suitable for diagnostic logging (e.g. `GET host:port /api/hi error: ...`).
pub async fn probe_server_hi(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    client_version: &str,
    client_fp: &str,
) -> Result<ServerProbeOutcome, String> {
    let ts_ms = now_unix_ms().to_string();
    let nonce = random_nonce_hex(16);
    let headers = vec![
        ("User-Agent".to_string(), format!("Stannum-SSLVPN/{client_version}")),
        (HEADER_CLIENT_FP.to_string(), client_fp.to_string()),
        (HEADER_CLIENT_VERSION.to_string(), client_version.to_string()),
        (HEADER_PROTOCOL_VERSION.to_string(), PROTOCOL_VERSION.to_string()),
        (HEADER_TIMESTAMP.to_string(), ts_ms),
        (HEADER_NONCE.to_string(), nonce.clone()),
    ];

    let (status, resp_headers, body, tls_cb) =
        tls_http_round_trip(server, tls_policy, "GET", "/api/hi", headers, b"", None).await?;
    if status != 200 {
        return Err(format!("GET {server} /api/hi error: http status {status}"));
    }

    let env: ApiResponse<ServerHiResponse> = serde_json::from_slice(&body)
        .map_err(|e| format!("GET {server} /api/hi error: json schema invalid ({e})"))?;
    if env.status != ApiStatus::Success || env.code != 200 {
        return Err(format!(
            "GET {server} /api/hi error: envelope status={:?} code={}",
            env.status, env.code
        ));
    }
    let hi = env
        .data
        .ok_or_else(|| format!("GET {server} /api/hi error: missing data field"))?;
    if hi.service != STANNUM_SERVER_SERVICE {
        return Err(format!(
            "GET {server} /api/hi error: service marker mismatch ({})",
            hi.service
        ));
    }

    let Some(cb_sig) = resp_headers.get(HEADER_CB_SIG) else {
        return Err(format!(
            "GET {server} /api/hi error: missing {HEADER_CB_SIG} header"
        ));
    };
    if !verify_hi_cb_sig(&tls_cb, &nonce, &hi.api_enc_pubkey, hi.server_time_ms, cb_sig) {
        return Err(format!(
            "GET {server} /api/hi error: channel binding verification failed"
        ));
    }
    if hi.api_enc_alg != ENVELOPE_ALG_V1 {
        return Err(format!(
            "GET {server} /api/hi error: unsupported apiEncAlg ({})",
            hi.api_enc_alg
        ));
    }
    let api_enc_pubkey: [u8; 32] = decode_hex(&hi.api_enc_pubkey)
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| format!("GET {server} /api/hi error: invalid apiEncPubkey"))?;

    let current_display = format_display_version(client_version);
    let latest_display = if hi.latest_client_version.trim().is_empty() {
        current_display.clone()
    } else {
        format_display_version(&hi.latest_client_version)
    };
    let required_client_version = if hi.required_client_version.trim().is_empty() {
        hi.latest_client_version.clone()
    } else {
        hi.required_client_version.clone()
    };

    let protocol_mismatch =
        hi.protocol != STANNUM_PROTOCOL_NAME || hi.protocol_version != PROTOCOL_VERSION;
    let force_update = hi.force_update || protocol_mismatch;
    let force_update_reason = if protocol_mismatch {
        Some(ForceUpdateReason::ProtocolMismatch)
    } else {
        hi.force_update_reason
    };
    let update_available = hi.update_available || force_update;
    let update_message = hi.update_message.clone().or_else(|| {
        if protocol_mismatch {
            Some(format!(
                "服务器隧道协议不匹配（服务端 {} v{}，客户端仅支持 {} v{}），请立即更新客户端",
                hi.protocol, hi.protocol_version, STANNUM_PROTOCOL_NAME, PROTOCOL_VERSION
            ))
        } else if force_update {
            Some(format!(
                "客户端版本过低（当前 {current_display}，最低要求 {}），请先更新客户端",
                format_display_version(&hi.min_client_version)
            ))
        } else if update_available {
            Some(format!(
                "发现服务器推荐的新版本 {latest_display}（当前 {current_display}），建议及时更新"
            ))
        } else {
            None
        }
    });

    Ok(ServerProbeOutcome {
        clock_skew_ms: hi.clock_skew_ms,
        api_enc_pubkey,
        hi,
        update_available,
        force_update,
        force_update_reason,
        latest_version_display: latest_display,
        required_client_version,
        update_message,
    })
}

/// Calls `GET /api/update/version` over strict TLS 1.3 to fetch required client version and
/// fallback package metadata.
pub async fn fetch_server_update_version(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    client_version: &str,
    client_fp: &str,
) -> Result<ServerUpdateVersionResponse, String> {
    let nonce = random_nonce_hex(16);
    let headers = vec![
        ("User-Agent".to_string(), format!("Stannum-SSLVPN/{client_version}")),
        (HEADER_CLIENT_FP.to_string(), client_fp.to_string()),
        (HEADER_CLIENT_VERSION.to_string(), client_version.to_string()),
        (HEADER_PROTOCOL_VERSION.to_string(), PROTOCOL_VERSION.to_string()),
        (HEADER_TIMESTAMP.to_string(), now_unix_ms().to_string()),
        (HEADER_NONCE.to_string(), nonce),
    ];

    let (status, _resp_headers, body, _tls_cb) =
        tls_http_round_trip(server, tls_policy, "GET", "/api/update/version", headers, b"", None)
            .await?;
    if status != 200 {
        return Err(format!(
            "GET {server} /api/update/version error: http status {status}"
        ));
    }
    let env: ApiResponse<ServerUpdateVersionResponse> = serde_json::from_slice(&body)
        .map_err(|e| format!("GET {server} /api/update/version error: json schema invalid ({e})"))?;
    if env.status != ApiStatus::Success || env.code != 200 {
        return Err(env
            .message
            .unwrap_or_else(|| "服务端版本检查失败".to_string()));
    }
    env.data
        .ok_or_else(|| "服务端版本响应缺少 data 字段".to_string())
}

/// Streams a fallback installer package from `GET /api/update/download` over strict TLS 1.3.
pub async fn download_server_package_to_file<F>(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    platform: &str,
    arch: &str,
    version: &str,
    dest_path: &Path,
    mut on_progress: F,
) -> Result<(String, u64), String>
where
    F: FnMut(u64, Option<u64>),
{
    let pq = format!("/api/update/download?platform={platform}&arch={arch}&version={version}");
    let (host, mut tls, _cb) = connect_tls_http(server, tls_policy, &pq).await?;

    let req = format!(
        "GET {pq} HTTP/1.1\r\n\
         Host: {host}\r\n\
         Accept: application/octet-stream\r\n\
         Connection: close\r\n\r\n"
    );
    timeout(PROBE_IO_TIMEOUT, async {
        tls.write_all(req.as_bytes()).await?;
        tls.flush().await
    })
    .await
    .map_err(|_| format!("发送下载请求超时（{pq}）"))?
    .map_err(|e| format!("发送下载请求失败：{e}"))?;

    let mut head_buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 8192];
    let header_end = timeout(PROBE_IO_TIMEOUT, async {
        loop {
            let n = tls.read(&mut tmp).await?;
            if n == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "eof before headers",
                ));
            }
            head_buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = find_header_end(&head_buf) {
                return Ok(pos);
            }
            if head_buf.len() > 32 * 1024 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "headers too large",
                ));
            }
        }
    })
    .await
    .map_err(|_| "等待服务端下载响应超时".to_string())?
    .map_err(|e| format!("读取服务端下载响应头失败：{e}"))?;

    let head = String::from_utf8_lossy(&head_buf[..header_end]);
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("服务端下载响应状态异常：{status_line}"))?;
    if status_code != 200 {
        return Err(format!("服务端安装包下载失败（HTTP {status_code}）"));
    }

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, val)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), val.trim().to_string());
        }
    }
    let total = headers
        .get("content-length")
        .and_then(|s| s.parse::<u64>().ok());
    let expected_sha = headers.get("x-stannum-sha256").cloned();

    if let Some(parent) = dest_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut file_bytes = Vec::with_capacity(total.unwrap_or(4 * 1024 * 1024) as usize);
    let initial_body = &head_buf[header_end + 4..];
    file_bytes.extend_from_slice(initial_body);
    on_progress(file_bytes.len() as u64, total);

    let mut buf = [0u8; 32 * 1024];
    timeout(DOWNLOAD_TIMEOUT, async {
        loop {
            if let Some(exp) = total {
                if file_bytes.len() as u64 >= exp {
                    break;
                }
            }
            let n = tls.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            file_bytes.extend_from_slice(&buf[..n]);
            on_progress(file_bytes.len() as u64, total);
        }
        Ok::<(), std::io::Error>(())
    })
    .await
    .map_err(|_| "从服务端下载安装包超时".to_string())?
    .map_err(|e| format!("读取服务端安装包失败：{e}"))?;

    if let Some(exp) = total {
        if file_bytes.len() as u64 != exp {
            return Err("从服务端下载的安装包不完整".to_string());
        }
    }
    let actual_sha = cert_sha256_hex(&file_bytes);
    if let Some(exp_sha) = expected_sha {
        if !actual_sha.eq_ignore_ascii_case(exp_sha.trim()) {
            return Err("服务端安装包 SHA-256 校验未通过".to_string());
        }
    }

    std::fs::write(dest_path, &file_bytes)
        .map_err(|e| format!("写入本地更新包失败：{e}"))?;
    Ok((actual_sha, file_bytes.len() as u64))
}

/// Executes a P0+P1 protected HTTPS request (TLS 1.3 CB + nonce + X25519/ChaCha20-Poly1305 E2EE).
pub async fn tls_encrypted_request<Resp: DeserializeOwned>(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    method: &str,
    path_and_query: &str,
    client_version: &str,
    client_fp: &str,
    clock_offset_ms: i64,
    server_enc_pubkey: &[u8; 32],
    bearer_token: Option<&str>,
    plain_body: &[u8],
) -> Result<(u16, ApiResponse<Resp>), String> {
    let ts_ms = calibrated_unix_ms(clock_offset_ms).to_string();
    let nonce = random_nonce_hex(16);
    let session = EnvelopeSession::initiate(server_enc_pubkey, &ts_ms, &nonce)
        .map_err(|e| e.to_string())?;

    let mut headers = vec![
        ("User-Agent".to_string(), format!("Stannum-SSLVPN/{client_version}")),
        (HEADER_CLIENT_FP.to_string(), client_fp.to_string()),
        (HEADER_CLIENT_VERSION.to_string(), client_version.to_string()),
        (HEADER_PROTOCOL_VERSION.to_string(), PROTOCOL_VERSION.to_string()),
        (HEADER_TIMESTAMP.to_string(), ts_ms.clone()),
        (HEADER_NONCE.to_string(), nonce.clone()),
        (HEADER_ENVELOPE_ALG.to_string(), ENVELOPE_ALG_V1.to_string()),
        (HEADER_ENVELOPE_EPK.to_string(), session.client_epk_hex()),
    ];
    if let Some(tok) = bearer_token {
        headers.push(("Authorization".to_string(), format!("Bearer {tok}")));
    }

    let wire_body = if plain_body.is_empty() {
        let tag = session
            .seal_empty_request_tag(method, path_and_query, &ts_ms, &nonce, client_fp)
            .map_err(|e| e.to_string())?;
        headers.push((HEADER_ENVELOPE_AAD_TAG.to_string(), tag));
        Vec::new()
    } else {
        headers.push((
            "Content-Type".to_string(),
            "application/octet-stream".to_string(),
        ));
        session
            .seal_request(method, path_and_query, &ts_ms, &nonce, client_fp, plain_body)
            .map_err(|e| e.to_string())?
    };

    let (status, resp_headers, resp_wire, _cb) = tls_http_round_trip(
        server,
        tls_policy,
        method,
        path_and_query,
        headers,
        &wire_body,
        Some((method, path_and_query, &ts_ms, &nonce)),
    )
    .await?;

    let plain_resp = if resp_headers.get(HEADER_ENVELOPE_ALG).map(String::as_str)
        == Some(ENVELOPE_ALG_V1)
    {
        session
            .open_response(method, path_and_query, status, &ts_ms, &nonce, &resp_wire)
            .map_err(|e| format!("响应信封解密失败（HTTP {status}）：{e}"))?
    } else {
        resp_wire
    };

    let parsed: ApiResponse<Resp> = serde_json::from_slice(&plain_resp)
        .map_err(|_| format!("服务器响应解析失败（HTTP {status}）"))?;
    Ok((status, parsed))
}

/// Convenience helper for P0+P1 encrypted JSON POST requests.
pub async fn tls_encrypted_post_json<Req: Serialize, Resp: DeserializeOwned>(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    path_and_query: &str,
    client_version: &str,
    client_fp: &str,
    clock_offset_ms: i64,
    server_enc_pubkey: &[u8; 32],
    bearer_token: Option<&str>,
    body: &Req,
) -> Result<(u16, ApiResponse<Resp>), String> {
    let plain = serde_json::to_vec(body).map_err(|e| e.to_string())?;
    tls_encrypted_request(
        server,
        tls_policy,
        "POST",
        path_and_query,
        client_version,
        client_fp,
        clock_offset_ms,
        server_enc_pubkey,
        bearer_token,
        &plain,
    )
    .await
}

/// Calls `GET /api/v1/updates/check` using full P0+P1 protection.
pub async fn check_server_update(
    server: &str,
    tls_policy: &TlsVerificationPolicy,
    client_version: &str,
    client_fp: &str,
    clock_offset_ms: i64,
    server_enc_pubkey: &[u8; 32],
) -> Result<UpdateCheckResponse, String> {
    let (status, env): (u16, ApiResponse<UpdateCheckResponse>) = tls_encrypted_request(
        server,
        tls_policy,
        "GET",
        "/api/v1/updates/check",
        client_version,
        client_fp,
        clock_offset_ms,
        server_enc_pubkey,
        None,
        b"",
    )
    .await?;

    if status != 200 || env.status != ApiStatus::Success || env.code != 200 {
        return Err(env
            .message
            .unwrap_or_else(|| format!("服务器更新检查失败（HTTP {status}）")));
    }
    env.data
        .ok_or_else(|| "服务器更新检查响应缺少 data 字段".to_string())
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

fn decode_chunked_body(raw: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut pos = 0;
    loop {
        let end = raw[pos..].windows(2).position(|w| w == b"\r\n")?;
        let line = std::str::from_utf8(&raw[pos..pos + end]).ok()?;
        let size_hex = line.split(';').next()?.trim();
        let len = usize::from_str_radix(size_hex, 16).ok()?;
        pos += end + 2;
        if len == 0 {
            return Some(out);
        }
        if pos + len + 2 > raw.len() {
            return None;
        }
        out.extend_from_slice(&raw[pos..pos + len]);
        pos += len + 2;
    }
}
