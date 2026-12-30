use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

/// RFC 5705 / RFC 9266 TLS 1.3 keying material exporter label for channel binding.
pub const CHANNEL_BINDING_LABEL: &[u8] = b"EXPORTER-stannum-stp1-cb";
/// Fixed domain context bound into the exported keying material.
pub const CHANNEL_BINDING_CONTEXT: &[u8] = b"stannum-v1";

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
