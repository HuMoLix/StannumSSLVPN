use std::net::{Ipv4Addr, Ipv6Addr};

use rand::RngCore;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use serde::{Deserialize, Serialize};
use x509_parser::extensions::GeneralName;

use crate::crypto::{cert_sha256_hex, cert_spki_sha256_hex};
use crate::ProtocolError;

const CERT_BLOB_MAGIC: &[u8; 4] = b"SNC1";
const CERT_BLOB_NONCE_LEN: usize = 12;
const CERT_BLOB_TAG_LEN: usize = 16;

fn parse_authority_strict(raw: &str) -> Result<(String, u16), ProtocolError> {
    let base = raw.trim();
    let trimmed = if base.len() >= 8 && base[..8].eq_ignore_ascii_case("https://") {
        &base[8..]
    } else if base.len() >= 7 && base[..7].eq_ignore_ascii_case("http://") {
        &base[7..]
    } else {
        base
    };
    let authority = trimmed
        .split('/')
        .next()
        .unwrap_or("")
        .split('?')
        .next()
        .unwrap_or("")
        .trim();
    if authority.is_empty() {
        return Err(ProtocolError::MalformedFrame("empty server host"));
    }

    if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest
            .split_once(']')
            .ok_or(ProtocolError::MalformedFrame("invalid IPv6 host"))?;
        let host = host.trim().to_ascii_lowercase();
        if host.is_empty() || host.chars().any(char::is_whitespace) {
            return Err(ProtocolError::MalformedFrame("invalid IPv6 host"));
        }
        let port = if after.is_empty() {
            443
        } else if let Some(p) = after.strip_prefix(':') {
            let parsed: u16 = p
                .parse()
                .map_err(|_| ProtocolError::MalformedFrame("invalid port"))?;
            if parsed == 0 {
                return Err(ProtocolError::MalformedFrame("port cannot be zero"));
            }
            parsed
        } else {
            return Err(ProtocolError::MalformedFrame("invalid authority suffix"));
        };
        return Ok((format!("[{host}]"), port));
    }

    if let Some((host_part, port_part)) = authority.rsplit_once(':') {
        if !host_part.contains(':') {
            let host = host_part.trim().to_ascii_lowercase();
            if host.is_empty() || host.chars().any(char::is_whitespace) {
                return Err(ProtocolError::MalformedFrame("invalid server host"));
            }
            let port: u16 = port_part
                .parse()
                .map_err(|_| ProtocolError::MalformedFrame("invalid port"))?;
            if port == 0 {
                return Err(ProtocolError::MalformedFrame("port cannot be zero"));
            }
            return Ok((host, port));
        }
        let host = authority.to_ascii_lowercase();
        if host.chars().any(char::is_whitespace) {
            return Err(ProtocolError::MalformedFrame("invalid IPv6 host"));
        }
        return Ok((format!("[{host}]"), 443));
    }

    let host = authority.to_ascii_lowercase();
    if host.chars().any(char::is_whitespace) {
        return Err(ProtocolError::MalformedFrame("invalid server host"));
    }
    Ok((host, 443))
}

/// Normalizes a server address to lowercase `<host>:<port>` (or `[<ipv6>]:<port>`),
/// stripping optional `http(s)://` scheme and trailing path/query, defaulting port to `:443`.
pub fn normalize_server_address(raw: &str) -> String {
    match parse_authority_strict(raw) {
        Ok((host, port)) => format!("{host}:{port}"),
        Err(_) => raw.trim().to_ascii_lowercase(),
    }
}

/// Formats a SHA-256 hex fingerprint into a concise human-verifiable code (`XXXX-XXXX-XXXX-XXXX`).
pub fn format_short_fingerprint(sha256_hex: &str) -> String {
    let cleaned: String = sha256_hex
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(16)
        .collect::<String>()
        .to_ascii_uppercase();
    let bytes = cleaned.as_bytes();
    let mut parts = Vec::with_capacity(4);
    for chunk in bytes.chunks(4) {
        if let Ok(s) = std::str::from_utf8(chunk) {
            parts.push(s);
        }
    }
    parts.join("-")
}

fn encode_base64_standard(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Encodes one or more DER-encoded X.509 certificates as standard 64-column PEM blocks.
pub fn encode_pem_cert_chain(chain_der: &[Vec<u8>]) -> String {
    let mut out = String::new();
    for der in chain_der {
        out.push_str("-----BEGIN CERTIFICATE-----\n");
        let b64 = encode_base64_standard(der);
        for chunk in b64.as_bytes().chunks(64) {
            if let Ok(line) = std::str::from_utf8(chunk) {
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push_str("-----END CERTIFICATE-----\n");
    }
    out
}

/// Parsed leaf X.509 certificate metadata and full PEM chain captured during a TOFU probe.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InspectedServerCert {
    pub server: String,
    pub server_name: String,
    pub subject: String,
    pub issuer: String,
    pub not_before: String,
    pub not_after: String,
    pub sans: Vec<String>,
    pub cert_sha256: String,
    pub spki_sha256: String,
    pub fingerprint_display: String,
    pub leaf_cert_der: Vec<u8>,
    pub chain_pem: String,
}

/// Parses a captured DER certificate chain (leaf first) into human-verifiable metadata.
pub fn parse_inspected_cert_chain(
    server: &str,
    server_name: &str,
    chain_der: &[Vec<u8>],
) -> Result<InspectedServerCert, ProtocolError> {
    let leaf_der = chain_der
        .first()
        .ok_or_else(|| ProtocolError::TlsConfig("peer presented an empty certificate chain".to_string()))?;
    let (_, cert) = x509_parser::parse_x509_certificate(leaf_der)
        .map_err(|e| ProtocolError::TlsConfig(format!("failed to parse leaf X.509 cert: {e}")))?;

    let mut sans = Vec::new();
    if let Ok(Some(san_ext)) = cert.subject_alternative_name() {
        for gn in &san_ext.value.general_names {
            match gn {
                GeneralName::DNSName(dns) => sans.push((*dns).to_string()),
                GeneralName::IPAddress(raw) if raw.len() == 4 => {
                    let ip = Ipv4Addr::new(raw[0], raw[1], raw[2], raw[3]);
                    sans.push(ip.to_string());
                }
                GeneralName::IPAddress(raw) if raw.len() == 16 => {
                    let octets: [u8; 16] = (*raw).try_into().expect("checked length 16");
                    let ip = Ipv6Addr::from(octets);
                    sans.push(ip.to_string());
                }
                _ => {}
            }
        }
    }

    let cert_sha256 = cert_sha256_hex(leaf_der);
    let spki_sha256 = cert_spki_sha256_hex(leaf_der)?;
    let fingerprint_display = format_short_fingerprint(&spki_sha256);

    Ok(InspectedServerCert {
        server: normalize_server_address(server),
        server_name: server_name.to_string(),
        subject: cert.subject().to_string(),
        issuer: cert.issuer().to_string(),
        not_before: cert.validity().not_before.to_string(),
        not_after: cert.validity().not_after.to_string(),
        sans,
        cert_sha256,
        spki_sha256,
        fingerprint_display,
        leaf_cert_der: leaf_der.clone(),
        chain_pem: encode_pem_cert_chain(chain_der),
    })
}

fn build_cert_aad(canonical_server: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(16 + canonical_server.len());
    aad.extend_from_slice(b"stannum-cert-v1\n");
    aad.extend_from_slice(canonical_server.as_bytes());
    aad
}

/// Encrypts a certificate payload with ChaCha20-Poly1305 bound via AAD to `canonical_server`.
/// Wire layout: `b"SNC1" || nonce[12] || ciphertext || tag[16]`.
pub fn seal_cert_blob(
    key_32: &[u8; 32],
    canonical_server: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, ProtocolError> {
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, key_32)
        .map_err(|_| ProtocolError::Crypto("invalid cert AEAD key".to_string()))?;
    let key = LessSafeKey::new(unbound);

    let mut nonce_bytes = [0u8; CERT_BLOB_NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let aad_bytes = build_cert_aad(canonical_server);

    let mut buf = plaintext.to_vec();
    key.seal_in_place_append_tag(nonce, Aad::from(&aad_bytes), &mut buf)
        .map_err(|_| ProtocolError::Crypto("failed to encrypt cert blob".to_string()))?;

    let mut out = Vec::with_capacity(CERT_BLOB_MAGIC.len() + CERT_BLOB_NONCE_LEN + buf.len());
    out.extend_from_slice(CERT_BLOB_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&buf);
    Ok(out)
}

/// Decrypts and authenticates a `seal_cert_blob` payload against `canonical_server`.
pub fn open_cert_blob(
    key_32: &[u8; 32],
    canonical_server: &str,
    blob: &[u8],
) -> Result<Vec<u8>, ProtocolError> {
    let min_len = CERT_BLOB_MAGIC.len() + CERT_BLOB_NONCE_LEN + CERT_BLOB_TAG_LEN;
    if blob.len() < min_len {
        return Err(ProtocolError::Crypto("encrypted cert blob is truncated".to_string()));
    }
    if &blob[..4] != CERT_BLOB_MAGIC {
        return Err(ProtocolError::Crypto("encrypted cert blob magic mismatch".to_string()));
    }

    let nonce_bytes: [u8; CERT_BLOB_NONCE_LEN] = blob[4..16]
        .try_into()
        .map_err(|_| ProtocolError::Crypto("invalid cert nonce".to_string()))?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let aad_bytes = build_cert_aad(canonical_server);

    let unbound = UnboundKey::new(&CHACHA20_POLY1305, key_32)
        .map_err(|_| ProtocolError::Crypto("invalid cert AEAD key".to_string()))?;
    let key = LessSafeKey::new(unbound);

    let mut buf = blob[16..].to_vec();
    let plain = key
        .open_in_place(nonce, Aad::from(&aad_bytes), &mut buf)
        .map_err(|_| ProtocolError::Crypto("encrypted cert authentication failed".to_string()))?;
    Ok(plain.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_server_address_is_canonical() {
        assert_eq!(normalize_server_address("  HTTPS://VPN.Local/  "), "vpn.local:443");
        assert_eq!(normalize_server_address("192.168.233.10:4433"), "192.168.233.10:4433");
        assert_eq!(normalize_server_address("192.168.233.10"), "192.168.233.10:443");
        assert_eq!(normalize_server_address("[2001:DB8::1]:4433"), "[2001:db8::1]:4433");
    }

    #[test]
    fn short_fingerprint_formatting_works() {
        assert_eq!(
            format_short_fingerprint("95013059632ed5e785940a5f9709e6395c9decadcc01a5670ca652e2ddfaae9e"),
            "9501-3059-632E-D5E7"
        );
        assert_eq!(
            format_short_fingerprint("ab:cd:ef:01:23:45:67:89:00"),
            "ABCD-EF01-2345-6789"
        );
    }

    #[test]
    fn seal_and_open_cert_blob_rejects_tamper_and_server_swap() {
        let key = [0x42u8; 32];
        let payload = br#"{"server":"192.168.233.10:4433","chainPem":"-----BEGIN CERTIFICATE-----"}"#;
        let sealed = seal_cert_blob(&key, "192.168.233.10:4433", payload).unwrap();
        assert_eq!(&sealed[..4], b"SNC1");
        assert!(!String::from_utf8_lossy(&sealed).contains("BEGIN CERTIFICATE"));

        let opened = open_cert_blob(&key, "192.168.233.10:4433", &sealed).unwrap();
        assert_eq!(opened, payload);

        // Wrong server AAD must fail.
        assert!(open_cert_blob(&key, "10.0.0.9:4433", &sealed).is_err());

        // Wrong key must fail.
        assert!(open_cert_blob(&[0x43u8; 32], "192.168.233.10:4433", &sealed).is_err());

        // Bit flip must fail.
        let mut tampered = sealed.clone();
        tampered[20] ^= 0x01;
        assert!(open_cert_blob(&key, "192.168.233.10:4433", &tampered).is_err());

        // Wrong magic / truncated must fail.
        assert!(open_cert_blob(&key, "192.168.233.10:4433", b"BAD1xxxxxxxx").is_err());
        let mut bad_magic = sealed;
        bad_magic[0] = b'X';
        assert!(open_cert_blob(&key, "192.168.233.10:4433", &bad_magic).is_err());
    }
}
