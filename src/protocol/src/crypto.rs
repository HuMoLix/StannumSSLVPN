use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::ProtocolError;

type HmacSha256 = Hmac<Sha256>;

/// Derives a 32-byte password verifier key so plaintext passwords never cross the wire.
pub fn derive_password_key(username: &str, password: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"stannum-pw-v1:");
    hasher.update(username.as_bytes());
    hasher.update(b":");
    hasher.update(password.as_bytes());
    hasher.finalize().into()
}

/// Computes the client's HMAC-SHA256 authentication proof bound to the TLS 1.3 channel.
pub fn compute_client_auth_proof(
    pw_key: &[u8; 32],
    channel_binding: &[u8; 32],
    server_nonce: &[u8; 32],
    client_nonce: &[u8; 32],
    machine_id: &str,
) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(pw_key).expect("HMAC accepts any key length");
    mac.update(b"client-auth-v1");
    mac.update(channel_binding);
    mac.update(server_nonce);
    mac.update(client_nonce);
    mac.update(machine_id.as_bytes());
    mac.finalize().into_bytes().into()
}

/// Computes the server's mutual authentication proof bound to the same TLS 1.3 channel.
pub fn compute_server_auth_proof(
    pw_key: &[u8; 32],
    channel_binding: &[u8; 32],
    client_nonce: &[u8; 32],
    server_nonce: &[u8; 32],
) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(pw_key).expect("HMAC accepts any key length");
    mac.update(b"server-ok");
    mac.update(channel_binding);
    mac.update(client_nonce);
    mac.update(server_nonce);
    mac.finalize().into_bytes().into()
}

/// Constant-time slice equality check to prevent timing side-channel leaks.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Encodes raw bytes into lowercase hex.
pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Decodes a hex string into bytes, ignoring `:`/`-`/whitespace separators.
pub fn decode_hex(raw: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = raw
        .bytes()
        .filter(|b| !matches!(b, b':' | b' ' | b'\t' | b'\r' | b'\n' | b'-'))
        .collect();
    if clean.is_empty() || clean.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for i in (0..clean.len()).step_by(2) {
        let hi = hex_nibble(clean[i])?;
        let lo = hex_nibble(clean[i + 1])?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

/// Computes the SHA-256 digest of a DER-encoded X.509 certificate.
pub fn cert_sha256(cert_der: &[u8]) -> [u8; 32] {
    Sha256::digest(cert_der).into()
}

/// Formats a DER-encoded X.509 certificate SHA-256 fingerprint as uppercase hex.
pub fn cert_sha256_hex(cert_der: &[u8]) -> String {
    let digest = cert_sha256(cert_der);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02X}");
    }
    out
}

/// Computes the SHA-256 digest of a DER-encoded X.509 certificate's SubjectPublicKeyInfo (SPKI).
pub fn cert_spki_sha256(cert_der: &[u8]) -> Result<[u8; 32], ProtocolError> {
    let (_, cert) = x509_parser::parse_x509_certificate(cert_der)
        .map_err(|e| ProtocolError::TlsConfig(format!("failed to parse X.509 certificate: {e}")))?;
    Ok(Sha256::digest(cert.public_key().raw).into())
}

/// Formats a DER-encoded X.509 certificate's SPKI SHA-256 fingerprint as uppercase hex.
pub fn cert_spki_sha256_hex(cert_der: &[u8]) -> Result<String, ProtocolError> {
    let digest = cert_spki_sha256(cert_der)?;
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02X}");
    }
    Ok(out)
}

/// Parses a 64-char SHA-256 hex string, ignoring optional `:` or whitespace separators.
pub fn parse_sha256_hex(raw: &str) -> Option<[u8; 32]> {
    let clean: Vec<u8> = raw
        .bytes()
        .filter(|b| !matches!(b, b':' | b' ' | b'\t' | b'\r' | b'\n' | b'-'))
        .collect();
    if clean.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        let hi = hex_nibble(clean[i * 2])?;
        let lo = hex_nibble(clean[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

/// Parses a primary/backup SHA-256 pin list separated by `,`, `;`, or newlines.
/// Supports optional `sha256/` prefix per entry.
pub fn parse_pin_list(raw: &str) -> Result<Vec<[u8; 32]>, ProtocolError> {
    let mut pins = Vec::new();
    for entry in raw.split(|c| matches!(c, ',' | ';' | '\n' | '\r')) {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let body = trimmed
            .strip_prefix("sha256/")
            .or_else(|| trimmed.strip_prefix("SHA256/"))
            .unwrap_or(trimmed);
        let pin = parse_sha256_hex(body).ok_or_else(|| {
            ProtocolError::TlsConfig(format!("invalid SHA-256 pin entry: {trimmed}"))
        })?;
        pins.push(pin);
    }
    Ok(pins)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Generates a cryptographically strong 32-byte nonce using the OS RNG.
pub fn random_nonce() -> [u8; 32] {
    let mut nonce = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    nonce
}

/// Generates a lowercase hex-encoded random nonce (`byte_len * 2` hex chars).
pub fn random_nonce_hex(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len.max(1)];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    encode_hex(&buf)
}

/// Validates a nonce header value (16..=64 hex characters).
pub fn is_valid_nonce_hex(raw: &str) -> bool {
    let len = raw.len();
    (16..=64).contains(&len) && len % 2 == 0 && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Computes the TLS 1.3 channel-binding HMAC-SHA256 signature for an HTTPS API request.
pub fn compute_api_cb_sig(
    tls_cb: &[u8; 32],
    method: &str,
    path_and_query: &str,
    timestamp_ms: &str,
    nonce: &str,
    wire_body: &[u8],
) -> String {
    let body_hash = Sha256::digest(wire_body);
    let mut mac = HmacSha256::new_from_slice(tls_cb).expect("HMAC accepts any key length");
    mac.update(b"api-req-cb-v1\n");
    mac.update(method.as_bytes());
    mac.update(b"\n");
    mac.update(path_and_query.as_bytes());
    mac.update(b"\n");
    mac.update(timestamp_ms.as_bytes());
    mac.update(b"\n");
    mac.update(nonce.as_bytes());
    mac.update(b"\n");
    mac.update(&body_hash);
    encode_hex(&mac.finalize().into_bytes())
}

/// Verifies a TLS 1.3 channel-binding signature for an HTTPS API request in constant time.
pub fn verify_api_cb_sig(
    tls_cb: &[u8; 32],
    method: &str,
    path_and_query: &str,
    timestamp_ms: &str,
    nonce: &str,
    wire_body: &[u8],
    provided_hex: &str,
) -> bool {
    let Some(provided) = decode_hex(provided_hex) else {
        return false;
    };
    let expected_hex = compute_api_cb_sig(tls_cb, method, path_and_query, timestamp_ms, nonce, wire_body);
    let expected = decode_hex(&expected_hex).expect("valid hex");
    constant_time_eq(&expected, &provided)
}

/// Computes the TLS 1.3 channel-binding HMAC-SHA256 signature for `/api/hi` responses.
pub fn compute_hi_cb_sig(
    tls_cb: &[u8; 32],
    nonce: &str,
    api_enc_pubkey_hex: &str,
    server_time_ms: u64,
) -> String {
    let mut mac = HmacSha256::new_from_slice(tls_cb).expect("HMAC accepts any key length");
    mac.update(b"api-hi-cb-v1\n");
    mac.update(nonce.as_bytes());
    mac.update(b"\n");
    mac.update(api_enc_pubkey_hex.to_ascii_lowercase().as_bytes());
    mac.update(b"\n");
    mac.update(server_time_ms.to_string().as_bytes());
    encode_hex(&mac.finalize().into_bytes())
}

/// Verifies the TLS 1.3 channel-binding signature on a `/api/hi` response in constant time.
pub fn verify_hi_cb_sig(
    tls_cb: &[u8; 32],
    nonce: &str,
    api_enc_pubkey_hex: &str,
    server_time_ms: u64,
    provided_hex: &str,
) -> bool {
    let Some(provided) = decode_hex(provided_hex) else {
        return false;
    };
    let expected_hex = compute_hi_cb_sig(tls_cb, nonce, api_enc_pubkey_hex, server_time_ms);
    let expected = decode_hex(&expected_hex).expect("valid hex");
    constant_time_eq(&expected, &provided)
}
