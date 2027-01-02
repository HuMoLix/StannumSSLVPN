use std::collections::HashSet;
use std::fs;
use std::net::IpAddr;
use std::path::PathBuf;

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose,
};
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use stannum_protocol::{
    cert_sha256, cert_sha256_hex, cert_spki_sha256, cert_spki_sha256_hex, load_certs_from_pem,
    load_private_key_from_pem,
};

use crate::config::TunnelServerConfig;

pub struct ServerIdentity {
    pub certs: Vec<CertificateDer<'static>>,
    pub key: PrivateKeyDer<'static>,
    pub sha256: [u8; 32],
    pub sha256_hex: String,
    pub spki_sha256: [u8; 32],
    pub spki_sha256_hex: String,
    pub self_signed_generated: bool,
    pub persisted: bool,
    pub ca_pem_path: Option<PathBuf>,
    pub detected_ips: Vec<String>,
}

/// Enumerates all non-loopback, non-unspecified, non-link-local interface IPs (IPv4 first).
pub fn detect_local_non_loopback_ips() -> Vec<String> {
    let mut v4 = Vec::new();
    let mut v6 = Vec::new();
    if let Ok(ifaces) = getifaddrs::getifaddrs() {
        for iface in ifaces {
            let Some(ip) = iface.address.ip_addr() else {
                continue;
            };
            match ip {
                IpAddr::V4(addr) => {
                    if !addr.is_loopback() && !addr.is_unspecified() && !addr.is_link_local() {
                        v4.push(addr.to_string());
                    }
                }
                IpAddr::V6(addr) => {
                    if !addr.is_loopback() && !addr.is_unspecified() {
                        let seg0 = addr.segments()[0];
                        if (seg0 & 0xffc0) != 0xfe80 {
                            v6.push(addr.to_string());
                        }
                    }
                }
            }
        }
    }
    v4.sort();
    v4.dedup();
    v6.sort();
    v6.dedup();
    v4.extend(v6);
    v4
}

fn collect_server_sans(cfg: &TunnelServerConfig, detected_ips: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push = |raw: &str| {
        let trimmed = raw
            .trim()
            .strip_prefix("https://")
            .or_else(|| raw.trim().strip_prefix("http://"))
            .unwrap_or(raw.trim());
        let host = if let Some(rest) = trimmed.strip_prefix('[') {
            rest.split(']').next().unwrap_or("").trim()
        } else if let Some((h, p)) = trimmed.rsplit_once(':') {
            if !h.contains(':') && p.parse::<u16>().is_ok() {
                h.trim()
            } else {
                trimmed
            }
        } else {
            trimmed
        };
        if !host.is_empty() && seen.insert(host.to_ascii_lowercase()) {
            out.push(host.to_string());
        }
    };

    if cfg.cert_sans.is_empty() {
        push("localhost");
        push("127.0.0.1");
    } else {
        for s in &cfg.cert_sans {
            push(s);
        }
    }
    if let Some(pub_host) = cfg.public_host.as_deref() {
        push(pub_host);
    }
    for ip in detected_ips {
        push(ip);
    }
    push("localhost");
    push("127.0.0.1");
    out
}

#[cfg(unix)]
fn set_private_key_permissions(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(0o600);
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_private_key_permissions(_path: &std::path::Path) {}

fn identity_from_pem_bytes(
    cert_pem: &[u8],
    key_pem: &[u8],
    self_signed_generated: bool,
    persisted: bool,
    ca_pem_path: Option<PathBuf>,
    detected_ips: Vec<String>,
) -> Result<ServerIdentity, String> {
    let certs = load_certs_from_pem(cert_pem).map_err(|e| e.to_string())?;
    let key = load_private_key_from_pem(key_pem).map_err(|e| e.to_string())?;
    let leaf = certs[0].as_ref();
    let spki_sha256 = cert_spki_sha256(leaf).map_err(|e| e.to_string())?;
    let spki_sha256_hex = cert_spki_sha256_hex(leaf).map_err(|e| e.to_string())?;
    Ok(ServerIdentity {
        sha256: cert_sha256(leaf),
        sha256_hex: cert_sha256_hex(leaf),
        spki_sha256,
        spki_sha256_hex,
        certs,
        key,
        self_signed_generated,
        persisted,
        ca_pem_path,
        detected_ips,
    })
}

pub fn load_or_generate_identity(cfg: &TunnelServerConfig) -> Result<ServerIdentity, String> {
    let detected_ips = detect_local_non_loopback_ips();

    if let (Some(cert_path), Some(key_path)) = (&cfg.cert_pem_path, &cfg.key_pem_path) {
        let cert_pem = fs::read(cert_path)
            .map_err(|e| format!("failed to read cert {}: {e}", cert_path.display()))?;
        let key_pem = fs::read(key_path)
            .map_err(|e| format!("failed to read key {}: {e}", key_path.display()))?;
        let ca_pem_path = cert_path
            .parent()
            .map(|p| p.join("ca.pem"))
            .filter(|p| p.exists());
        return identity_from_pem_bytes(&cert_pem, &key_pem, false, true, ca_pem_path, detected_ips);
    }

    if !cfg.auto_generate_cert {
        return Err("certificate/key PEM paths are required when auto_generate_cert=false".into());
    }

    // Load previously persisted Private CA-issued server identity so restarts keep stable SPKI pins.
    if let Some(dir) = &cfg.cert_storage_dir {
        let cert_path = dir.join("server.crt");
        let key_path = dir.join("server.key");
        if cert_path.exists() && key_path.exists() {
            let cert_pem = fs::read(&cert_path)
                .map_err(|e| format!("failed to read persisted cert {}: {e}", cert_path.display()))?;
            let key_pem = fs::read(&key_path)
                .map_err(|e| format!("failed to read persisted key {}: {e}", key_path.display()))?;
            let ca_pem_path = Some(dir.join("ca.pem")).filter(|p| p.exists());
            return identity_from_pem_bytes(
                &cert_pem,
                &key_pem,
                false,
                true,
                ca_pem_path,
                detected_ips,
            );
        }
    }

    // Generate a fresh Private Root CA + CA-signed server leaf cert covering detected local IPs.
    let mut ca_dn = DistinguishedName::new();
    ca_dn.push(DnType::CommonName, "Stannum Private Root CA");
    let mut ca_params = CertificateParams::default();
    ca_params.distinguished_name = ca_dn;
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let ca_key =
        KeyPair::generate().map_err(|e| format!("failed to generate Private CA keypair: {e}"))?;
    let ca_cert = ca_params
        .self_signed(&ca_key)
        .map_err(|e| format!("failed to self-sign Private CA cert: {e}"))?;
    let issuer = Issuer::from_params(&ca_params, &ca_key);

    let sans = collect_server_sans(cfg, &detected_ips);
    let mut leaf_params = CertificateParams::new(sans)
        .map_err(|e| format!("failed to build server cert SAN params: {e}"))?;
    let mut leaf_dn = DistinguishedName::new();
    leaf_dn.push(DnType::CommonName, &cfg.server_name);
    leaf_params.distinguished_name = leaf_dn;
    leaf_params.is_ca = IsCa::NoCa;
    leaf_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];

    let leaf_key =
        KeyPair::generate().map_err(|e| format!("failed to generate server keypair: {e}"))?;
    let leaf_cert = leaf_params
        .signed_by(&leaf_key, &issuer)
        .map_err(|e| format!("failed to sign server leaf cert by Private CA: {e}"))?;

    let ca_pem = ca_cert.pem();
    let ca_key_pem = ca_key.serialize_pem();
    let leaf_chain_pem = format!("{}{}", leaf_cert.pem(), ca_pem);
    let leaf_key_pem = leaf_key.serialize_pem();

    let mut persisted = false;
    let mut ca_pem_path = None;
    if let Some(dir) = &cfg.cert_storage_dir {
        fs::create_dir_all(dir)
            .map_err(|e| format!("failed to create cert storage dir {}: {e}", dir.display()))?;
        let ca_path = dir.join("ca.pem");
        let ca_key_path = dir.join("ca.key");
        let cert_path = dir.join("server.crt");
        let key_path = dir.join("server.key");
        fs::write(&ca_path, &ca_pem)
            .map_err(|e| format!("failed to write {}: {e}", ca_path.display()))?;
        fs::write(&ca_key_path, &ca_key_pem)
            .map_err(|e| format!("failed to write {}: {e}", ca_key_path.display()))?;
        set_private_key_permissions(&ca_key_path);
        fs::write(&cert_path, &leaf_chain_pem)
            .map_err(|e| format!("failed to write {}: {e}", cert_path.display()))?;
        fs::write(&key_path, &leaf_key_pem)
            .map_err(|e| format!("failed to write {}: {e}", key_path.display()))?;
        set_private_key_permissions(&key_path);
        persisted = true;
        ca_pem_path = Some(ca_path);
    }

    identity_from_pem_bytes(
        leaf_chain_pem.as_bytes(),
        leaf_key_pem.as_bytes(),
        true,
        persisted,
        ca_pem_path,
        detected_ips,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_ca_identity_persists_stable_spki_across_restarts() {
        let dir = std::env::temp_dir().join(format!(
            "stannum-cert-persist-{}",
            stannum_protocol::now_unix_ms()
        ));
        let mut cfg = TunnelServerConfig::default();
        cfg.server_name = "intranet-gw".to_string();
        cfg.cert_storage_dir = Some(dir.clone());
        cfg.public_host = Some("10.20.30.40:4433".to_string());

        let first = load_or_generate_identity(&cfg).unwrap();
        assert!(first.self_signed_generated);
        assert!(first.persisted);
        assert_eq!(first.certs.len(), 2, "leaf + Private Root CA chain expected");
        assert!(dir.join("ca.pem").exists());
        assert!(dir.join("ca.key").exists());
        assert!(dir.join("server.crt").exists());
        assert!(dir.join("server.key").exists());

        let second = load_or_generate_identity(&cfg).unwrap();
        assert!(!second.self_signed_generated);
        assert!(second.persisted);
        assert_eq!(first.sha256, second.sha256);
        assert_eq!(first.spki_sha256, second.spki_sha256);

        let short_fp = stannum_protocol::format_short_fingerprint(&second.spki_sha256_hex);
        assert_eq!(short_fp.len(), 19);

        let _ = fs::remove_dir_all(&dir);
    }
}
