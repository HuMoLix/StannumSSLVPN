use axum::body::{to_bytes, Body};
use axum::extract::{OriginalUri, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use serde_json::json;
use stannum_protocol::{
    decode_hex, is_valid_nonce_hex, now_unix_ms, verify_api_cb_sig, ENVELOPE_ALG_V1,
    HEADER_CB_SIG, HEADER_CLIENT_FP, HEADER_ENVELOPE_AAD_TAG, HEADER_ENVELOPE_ALG,
    HEADER_ENVELOPE_EPK, HEADER_NONCE, HEADER_TIMESTAMP,
};

use crate::response;
use crate::state::{ApiState, TlsChannelBinding};

const MAX_API_BODY_BYTES: usize = 1024 * 1024;

fn read_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// P0 + P1 security gateway middleware applied to all `/api/v1/*` routes:
/// 1. 13-digit ms timestamp freshness check
/// 2. Random nonce validation & replay cache rejection
/// 3. TLS 1.3 channel-binding HMAC verification (mandatory on all real TLS connections)
/// 4. Ephemeral X25519 + HKDF-SHA256 + ChaCha20-Poly1305 request decryption / empty-body tag verification
/// 5. Response body encryption under the derived session response key
pub async fn require_api_security_layer(
    State(state): State<ApiState>,
    req: Request,
    next: Next,
) -> Response {
    let now = now_unix_ms();
    let headers = req.headers().clone();

    let Some(ts_raw) = read_header(&headers, HEADER_TIMESTAMP) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "INVALID_TIMESTAMP",
            format!("缺少必需请求头 {HEADER_TIMESTAMP}"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Ok(client_ts_ms) = ts_raw.parse::<u64>() else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "INVALID_TIMESTAMP",
            format!("请求头 {HEADER_TIMESTAMP} 必须为 Unix 毫秒级时间戳（13位整数）"),
            json!({ "serverTimeMs": now }),
        );
    };

    let max_skew_ms = state.config.api_timestamp_tolerance_secs.max(1) * 1000;
    let skew_ms = now as i64 - client_ts_ms as i64;
    if skew_ms.abs() > max_skew_ms {
        return response::error_with_data(
            StatusCode::UNAUTHORIZED,
            "TIMESTAMP_EXPIRED",
            format!(
                "请求时间戳超出允许偏差（±{}s），请先校准时钟或通过 /api/hi 同步时间",
                max_skew_ms / 1000
            ),
            json!({
                "serverTimeMs": now,
                "maxSkewMs": max_skew_ms,
            }),
        );
    }

    let Some(nonce) = read_header(&headers, HEADER_NONCE).filter(|n| is_valid_nonce_hex(n)) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "INVALID_NONCE",
            format!("缺少或无效请求头 {HEADER_NONCE}（需 16~64 位十六进制偶数字符）"),
            json!({ "serverTimeMs": now }),
        );
    };

    if !state
        .nonce_cache
        .check_and_record(nonce, now, (max_skew_ms as u64).saturating_mul(2))
    {
        return response::error_with_data(
            StatusCode::UNAUTHORIZED,
            "NONCE_REPLAYED",
            "检测到重复请求 nonce，已拒绝重放攻击",
            json!({ "serverTimeMs": now }),
        );
    }

    let Some(enc_alg) = read_header(&headers, HEADER_ENVELOPE_ALG) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "ENVELOPE_REQUIRED",
            format!("缺少必需加密信封请求头 {HEADER_ENVELOPE_ALG}"),
            json!({ "serverTimeMs": now }),
        );
    };
    if enc_alg != ENVELOPE_ALG_V1 {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "ENVELOPE_INVALID",
            format!("不支持的信封加密算法：{enc_alg}"),
            json!({ "serverTimeMs": now }),
        );
    }

    let Some(epk_hex) = read_header(&headers, HEADER_ENVELOPE_EPK) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "ENVELOPE_INVALID",
            format!("缺少必需请求头 {HEADER_ENVELOPE_EPK}"),
            json!({ "serverTimeMs": now }),
        );
    };
    let Some(epk_bytes) = decode_hex(epk_hex).and_then(|v| <[u8; 32]>::try_from(v).ok()) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "ENVELOPE_INVALID",
            format!("请求头 {HEADER_ENVELOPE_EPK} 必须为 64 位十六进制 X25519 公钥"),
            json!({ "serverTimeMs": now }),
        );
    };

    let method = req.method().as_str().to_string();
    let orig_uri = req
        .extensions()
        .get::<OriginalUri>()
        .map(|u| u.0.clone())
        .unwrap_or_else(|| req.uri().clone());
    let pq = orig_uri
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or_else(|| orig_uri.path())
        .to_string();
    let fp = read_header(&headers, HEADER_CLIENT_FP).unwrap_or("").to_string();
    let tls_cb = req.extensions().get::<TlsChannelBinding>().copied();

    let (mut parts, body) = req.into_parts();
    let Ok(wire_body) = to_bytes(body, MAX_API_BODY_BYTES).await else {
        return response::error_with_data(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PAYLOAD_TOO_LARGE",
            "请求体超过大小限制（1 MiB）",
            json!({ "serverTimeMs": now }),
        );
    };

    if let Some(TlsChannelBinding(cb)) = tls_cb {
        let Some(sig) = read_header(&headers, HEADER_CB_SIG) else {
            return response::error_with_data(
                StatusCode::UNAUTHORIZED,
                "CHANNEL_BINDING_FAILED",
                format!("缺少 TLS 1.3 通道绑定签名头 {HEADER_CB_SIG}"),
                json!({ "serverTimeMs": now }),
            );
        };
        if !verify_api_cb_sig(&cb, &method, &pq, ts_raw, nonce, &wire_body, sig) {
            return response::error_with_data(
                StatusCode::UNAUTHORIZED,
                "CHANNEL_BINDING_FAILED",
                "TLS 1.3 通道绑定签名校验失败（疑似中间人代理劫持）",
                json!({ "serverTimeMs": now }),
            );
        }
    }

    let Ok(session) = state.envelope_keys.derive_session(&epk_bytes, ts_raw, nonce) else {
        return response::error_with_data(
            StatusCode::BAD_REQUEST,
            "ENVELOPE_INVALID",
            "无效的 X25519 临时公钥",
            json!({ "serverTimeMs": now }),
        );
    };

    let decrypted_body = if wire_body.is_empty() {
        let Some(tag_hex) = read_header(&headers, HEADER_ENVELOPE_AAD_TAG) else {
            return response::error_with_data(
                StatusCode::UNAUTHORIZED,
                "ENVELOPE_AUTH_FAILED",
                format!("空请求体缺少认证标签头 {HEADER_ENVELOPE_AAD_TAG}"),
                json!({ "serverTimeMs": now }),
            );
        };
        if session
            .verify_empty_request_tag(&method, &pq, ts_raw, nonce, &fp, tag_hex)
            .is_err()
        {
            return response::error_with_data(
                StatusCode::UNAUTHORIZED,
                "ENVELOPE_AUTH_FAILED",
                "信封请求认证标签校验失败",
                json!({ "serverTimeMs": now }),
            );
        }
        Vec::new()
    } else {
        match session.open_request(&method, &pq, ts_raw, nonce, &fp, &wire_body) {
            Ok(plain) => plain,
            Err(_) => {
                return response::error_with_data(
                    StatusCode::UNAUTHORIZED,
                    "ENVELOPE_AUTH_FAILED",
                    "信封密文解密或 AAD 校验失败",
                    json!({ "serverTimeMs": now }),
                );
            }
        }
    };

    if !decrypted_body.is_empty() {
        parts.headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
    }
    parts.headers.remove(header::CONTENT_LENGTH);
    if !decrypted_body.is_empty() {
        if let Ok(len_hv) = HeaderValue::from_str(&decrypted_body.len().to_string()) {
            parts.headers.insert(header::CONTENT_LENGTH, len_hv);
        }
    }
    let rebuilt = Request::from_parts(parts, Body::from(decrypted_body));

    let resp = next.run(rebuilt).await;
    let status = resp.status();
    let (mut resp_parts, resp_body) = resp.into_parts();
    let Ok(resp_bytes) = to_bytes(resp_body, MAX_API_BODY_BYTES).await else {
        return response::error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "RESPONSE_TOO_LARGE",
            "响应体超过加密缓冲限制",
        );
    };
    let Ok(sealed_resp) =
        session.seal_response(&method, &pq, status.as_u16(), ts_raw, nonce, &resp_bytes)
    else {
        return response::error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ENVELOPE_SEAL_FAILED",
            "响应信封加密失败",
        );
    };

    resp_parts.headers.remove(header::CONTENT_LENGTH);
    if let Ok(len_hv) = HeaderValue::from_str(&sealed_resp.len().to_string()) {
        resp_parts.headers.insert(header::CONTENT_LENGTH, len_hv);
    }
    resp_parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    resp_parts.headers.insert(
        header::HeaderName::from_static(HEADER_ENVELOPE_ALG),
        HeaderValue::from_static(ENVELOPE_ALG_V1),
    );
    Response::from_parts(resp_parts, Body::from(sealed_resp))
}
