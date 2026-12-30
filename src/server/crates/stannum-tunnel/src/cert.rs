use std::fs;

use rcgen::{generate_simple_self_signed, CertifiedKey};
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use stannum_protocol::{
    cert_sha256, cert_sha256_hex, load_certs_from_pem, load_private_key_from_pem,
};

use crate::config::TunnelServerConfig;

pub struct ServerIdentity {
    pub certs: Vec<CertificateDer<'static>>,
    pub key: PrivateKeyDer<'static>,
    pub sha256: [u8; 32],
    pub sha256_hex: String,
    pub self_signed_generated: bool,
}

pub fn load_or_generate_identity(cfg: &TunnelServerConfig) -> Result<ServerIdentity, String> {
    if let (Some(cert_path), Some(key_path)) = (&cfg.cert_pem_path, &cfg.key_pem_path) {
        let cert_pem = fs::read(cert_path)
            .map_err(|e| format!("failed to read cert {}: {e}", cert_path.display()))?;
        let key_pem = fs::read(key_path)
            .map_err(|e| format!("failed to read key {}: {e}", key_path.display()))?;
        let certs = load_certs_from_pem(&cert_pem).map_err(|e| e.to_string())?;
        let key = load_private_key_from_pem(&key_pem).map_err(|e| e.to_string())?;
        let leaf = certs[0].as_ref();
        return Ok(ServerIdentity {
            sha256: cert_sha256(leaf),
            sha256_hex: cert_sha256_hex(leaf),
            certs,
            key,
            self_signed_generated: false,
        });
    }

    if !cfg.auto_generate_cert {
        return Err("certificate/key PEM paths are required when auto_generate_cert=false".into());
    }

    let sans = if cfg.cert_sans.is_empty() {
        vec!["localhost".to_string(), "127.0.0.1".to_string()]
    } else {
        cfg.cert_sans.clone()
    };

    let CertifiedKey { cert, signing_key } = generate_simple_self_signed(sans)
        .map_err(|e| format!("failed to generate self-signed TLS cert: {e}"))?;
    let cert_der: CertificateDer<'static> = cert.der().clone();
    let key_der: PrivateKeyDer<'static> = PrivateKeyDer::Pkcs8(signing_key.serialize_der().into());
    let sha256 = cert_sha256(cert_der.as_ref());
    let sha256_hex = cert_sha256_hex(cert_der.as_ref());

    Ok(ServerIdentity {
        certs: vec![cert_der],
        key: key_der,
        sha256,
        sha256_hex,
        self_signed_generated: true,
    })
}
