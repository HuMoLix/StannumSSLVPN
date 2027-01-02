use std::path::PathBuf;

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::json;
use stannum_domain::ClientVersionContext;
use stannum_protocol::{
    cert_sha256_hex, compute_hi_cb_sig, is_valid_nonce_hex, now_unix_ms, ForceUpdateReason,
    ServerHiResponse, ServerUpdateVersionResponse, ENVELOPE_ALG_V1, HEADER_CB_SIG,
    HEADER_CLIENT_FP, HEADER_CLIENT_VERSION, HEADER_NONCE, HEADER_PROTOCOL_VERSION,
    HEADER_SERVER_MARKER, HEADER_TIMESTAMP, PROTOCOL_VERSION, STANNUM_SERVER_SERVICE,
};

use crate::openapi;
use crate::response;
use crate::state::{ApiState, TlsChannelBinding};

fn read_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn is_safe_segment(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 64
        && !raw.contains("..")
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

#[derive(Debug, Default, Deserialize)]
struct PackageManifest {
    #[serde(default)]
    version: String,
    #[serde(default)]
    filename: String,
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadQuery {
    #[serde(default = "default_platform")]
    pub platform: String,
    #[serde(default = "default_arch")]
    pub arch: String,
    #[serde(default = "default_version")]
    pub version: String,
}

fn default_platform() -> String {
    "win".to_string()
}

fn default_arch() -> String {
    "amd64".to_string()
}

fn default_version() -> String {
    "latest".to_string()
}

fn resolve_package_path(
    dir: &std::path::Path,
    platform: &str,
    arch: &str,
    version: &str,
    required_version: &str,
) -> Option<(PathBuf, String, Option<String>, Option<u64>)> {
    let manifest_path = dir.join(format!("latest-{platform}-{arch}.json"));
    let manifest = std::fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<PackageManifest>(&raw).ok());

    if version.eq_ignore_ascii_case("latest") {
        if let Some(m) = manifest {
            if is_safe_segment(&m.filename) {
                let candidate = dir.join(&m.filename);
                if candidate.is_file() {
                    let size = m
                        .size
                        .or_else(|| std::fs::metadata(&candidate).ok().map(|md| md.len()));
                    let ver = if m.version.is_empty() {
                        required_version.to_string()
                    } else {
                        m.version
                    };
                    return Some((candidate, ver, m.sha256, size));
                }
            }
        }
        if !required_version.is_empty() && is_safe_segment(required_version) {
            let exact = dir.join(format!("stannum-client-{platform}-{arch}-{required_version}.exe"));
            if exact.is_file() {
                let size = std::fs::metadata(&exact).ok().map(|md| md.len());
                return Some((exact, required_version.to_string(), None, size));
            }
        }
        let prefix = format!("stannum-client-{platform}-{arch}-");
        let mut newest: Option<(std::time::SystemTime, PathBuf, String)> = None;
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if let Some(rest) = name.strip_prefix(&prefix).and_then(|s| s.strip_suffix(".exe"))
                {
                    let mtime = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::UNIX_EPOCH);
                    if newest.as_ref().is_none_or(|(t, _, _)| mtime > *t) {
                        let ver = rest.to_string();
                        newest = Some((mtime, p, ver));
                    }
                }
            }
        }
        if let Some((_, p, ver)) = newest {
            let size = std::fs::metadata(&p).ok().map(|md| md.len());
            return Some((p, ver, None, size));
        }
        return None;
    }

    let exact = dir.join(format!("stannum-client-{platform}-{arch}-{version}.exe"));
    if exact.is_file() {
        let sha = manifest.as_ref().and_then(|m| {
            (m.version == version).then(|| m.sha256.clone()).flatten()
        });
        let size = std::fs::metadata(&exact).ok().map(|md| md.len());
        return Some((exact, version.to_string(), sha, size));
    }
    None
}

/// Discovery endpoint consumed before sending login credentials.
/// Requires client `fp`, `version`, `protocolVersion`, `timestamp` (13-digit ms), and `nonce`,
/// returns the server's X25519 envelope public key and SPKI fingerprint, and attaches a
/// TLS 1.3 channel-binding HMAC (`x-stannum-cb-sig`) on real TLS connections.
pub async fn api_hi(
    State(state): State<ApiState>,
    headers: HeaderMap,
    maybe_cb: Option<Extension<TlsChannelBinding>>,
) -> Response {
    let now = now_unix_ms();
    let Some(fp) = read_header(&headers, HEADER_CLIENT_FP) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "MISSING_CLIENT_HEADERS",
            format!("缺少必需请求头 {HEADER_CLIENT_FP}"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Some(client_version) = read_header(&headers, HEADER_CLIENT_VERSION) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "MISSING_CLIENT_HEADERS",
            format!("缺少必需请求头 {HEADER_CLIENT_VERSION}"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Some(proto_raw) = read_header(&headers, HEADER_PROTOCOL_VERSION) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "MISSING_CLIENT_HEADERS",
            format!("缺少必需请求头 {HEADER_PROTOCOL_VERSION}"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Ok(protocol_version) = proto_raw.parse::<u8>() else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "INVALID_PROTOCOL_VERSION",
            format!("请求头 {HEADER_PROTOCOL_VERSION} 必须为整数"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Some(ts_raw) = read_header(&headers, HEADER_TIMESTAMP) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "INVALID_TIMESTAMP",
            format!("缺少必需请求头 {HEADER_TIMESTAMP}"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Ok(timestamp_ms) = ts_raw.parse::<u64>() else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "INVALID_TIMESTAMP",
            format!("请求头 {HEADER_TIMESTAMP} 必须为 Unix 毫秒级时间戳（13位整数）"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Some(nonce) = read_header(&headers, HEADER_NONCE).filter(|n| is_valid_nonce_hex(n)) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "INVALID_NONCE",
            format!("缺少或无效请求头 {HEADER_NONCE}（需 16~64 位十六进制偶数字符）"),
            json!({ "serverTimeMs": now }),
        );
    };

    let ctx = ClientVersionContext {
        fp: fp.to_string(),
        client_version: client_version.to_string(),
        protocol_version: Some(protocol_version),
        timestamp_ms: Some(timestamp_ms),
    };
    let info = state.services.release.server_hi(&ctx);
    let api_enc_pubkey = state.envelope_keys.public_key_hex();
    let payload = ServerHiResponse {
        service: info.service,
        protocol: info.protocol,
        protocol_version: info.protocol_version,
        server_version: info.server_version,
        min_client_version: info.min_client_version,
        latest_client_version: info.latest_client_version,
        required_client_version: info.required_client_version,
        transports: info.transports,
        server_name: info.server_name,
        server_time_ms: info.server_time_ms,
        update_available: info.update_available,
        force_update: info.force_update,
        force_update_reason: info
            .force_update_reason
            .as_deref()
            .and_then(ForceUpdateReason::from_code),
        update_message: info.update_message,
        clock_skew_ms: info.clock_skew_ms,
        api_enc_pubkey: api_enc_pubkey.clone(),
        api_enc_alg: ENVELOPE_ALG_V1.to_string(),
        spki_sha256: state.current_spki_sha256_hex(),
    };
    let server_time_ms = payload.server_time_ms;
    let mut resp = response::ok(payload).into_response();
    resp.headers_mut().insert(
        header::HeaderName::from_static(HEADER_SERVER_MARKER),
        HeaderValue::from_static(STANNUM_SERVER_SERVICE),
    );
    if let Some(Extension(TlsChannelBinding(cb))) = maybe_cb {
        let cb_sig = compute_hi_cb_sig(&cb, nonce, &api_enc_pubkey, server_time_ms);
        if let Ok(hv) = HeaderValue::from_str(&cb_sig) {
            resp.headers_mut()
                .insert(header::HeaderName::from_static(HEADER_CB_SIG), hv);
        }
    }
    resp
}

/// Returns the server's required/latest client version and local fallback package metadata.
pub async fn api_update_version(
    State(state): State<ApiState>,
    headers: HeaderMap,
    maybe_cb: Option<Extension<TlsChannelBinding>>,
) -> Response {
    let required = if state.config.required_client_version.trim().is_empty() {
        state.config.latest_client_version.clone()
    } else {
        state.config.required_client_version.clone()
    };
    let found = resolve_package_path(
        &state.config.client_packages_dir,
        "win",
        "amd64",
        "latest",
        &required,
    );
    let (download_available, sha256, file_size) = match found {
        Some((_, _, sha, size)) => (true, sha, size),
        None => (false, None, None),
    };
    let payload = ServerUpdateVersionResponse {
        required_client_version: required.clone(),
        latest_client_version: state.config.latest_client_version.clone(),
        min_client_version: state.config.min_client_version.clone(),
        server_version: state.config.server_version.clone(),
        protocol_version: PROTOCOL_VERSION,
        download_available,
        sha256,
        file_size,
        release_notes: Some(format!("服务端要求客户端版本：{required}")),
    };
    let mut resp = response::ok(payload).into_response();
    if let (Some(Extension(TlsChannelBinding(cb))), Some(nonce)) =
        (maybe_cb, read_header(&headers, HEADER_NONCE))
    {
        let api_enc_pubkey = state.envelope_keys.public_key_hex();
        let cb_sig = compute_hi_cb_sig(&cb, nonce, &api_enc_pubkey, PROTOCOL_VERSION as u64);
        if let Ok(hv) = HeaderValue::from_str(&cb_sig) {
            resp.headers_mut()
                .insert(header::HeaderName::from_static(HEADER_CB_SIG), hv);
        }
    }
    resp
}

/// Streams a locally stored client installer package as fallback when GitHub download times out.
pub async fn api_update_download(
    State(state): State<ApiState>,
    Query(query): Query<UpdateDownloadQuery>,
) -> Response {
    let platform = query.platform.trim().to_ascii_lowercase();
    let arch = query.arch.trim().to_ascii_lowercase();
    let version = query.version.trim();

    if !is_safe_segment(&platform) || !is_safe_segment(&arch) || !is_safe_segment(version) {
        return response::error(
            StatusCode::BAD_REQUEST,
            "INVALID_DOWNLOAD_PARAMS",
            "无效的 platform、arch 或 version 参数",
        );
    }

    let required = if state.config.required_client_version.trim().is_empty() {
        state.config.latest_client_version.clone()
    } else {
        state.config.required_client_version.clone()
    };
    let Some((path, resolved_ver, manifest_sha, _)) = resolve_package_path(
        &state.config.client_packages_dir,
        &platform,
        &arch,
        version,
        &required,
    ) else {
        return response::error(
            StatusCode::NOT_FOUND,
            "PACKAGE_NOT_FOUND",
            format!("服务端未找到匹配的客户端安装包（{platform}/{arch}/{version}）"),
        );
    };

    let bytes = match tokio::fs::read(&path).await {
        Ok(b) => b,
        Err(_) => {
            return response::error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "PACKAGE_READ_ERROR",
                "读取服务端安装包失败",
            );
        }
    };
    let sha256 = manifest_sha.unwrap_or_else(|| cert_sha256_hex(&bytes));
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("stannum-setup.exe");

    let mut resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .header(header::CONTENT_LENGTH, bytes.len().to_string())
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());

    if let Ok(hv) = HeaderValue::from_str(&sha256) {
        resp.headers_mut()
            .insert(header::HeaderName::from_static("x-stannum-sha256"), hv);
    }
    if let Ok(hv) = HeaderValue::from_str(&resolved_ver) {
        resp.headers_mut().insert(
            header::HeaderName::from_static("x-stannum-package-version"),
            hv,
        );
    }
    resp
}

pub async fn healthz() -> impl IntoResponse {
    response::ok(json!({ "status": "ok" }))
}

pub async fn readyz(State(state): State<ApiState>) -> impl IntoResponse {
    let metrics = state
        .services
        .gateways
        .system_metrics(&state.config.listen_addr.to_string())
        .await
        .ok();
    let mut body = json!({
        "status": "ready",
        "service": STANNUM_SERVER_SERVICE,
        "serverVersion": state.config.server_version,
        "onlineTunnels": metrics.as_ref().map(|m| m.online_tunnels).unwrap_or(0),
    });
    if let Some(report) = &state.init_report {
        body["init"] = json!({
            "platform": report.platform.pretty_name,
            "overall": report.overall.as_str(),
            "ipForwardEnabled": report.env.sysctl.ip_forward_enabled,
            "warnings": report.warning_count(),
            "errors": report.error_count(),
        });
    }
    response::ok(body)
}

pub async fn openapi_json() -> impl IntoResponse {
    Json(openapi::build_spec())
}
