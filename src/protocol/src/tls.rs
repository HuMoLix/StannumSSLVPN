use std::io::Cursor;
use std::sync::{Arc, Mutex};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::{ring, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::version::TLS13;
use rustls::{
    ClientConfig, DigitallySignedStruct, Error as TlsError, RootCertStore, ServerConfig,
    SignatureScheme,
};

use crate::crypto::{cert_sha256, cert_spki_sha256, constant_time_eq};
use crate::ProtocolError;

/// Indicates whether certificate-skipping TLS policy is compiled into this build.
pub const INSECURE_TLS_ALLOWED: bool = true;

/// TLS 1.3 server identity verification policy.
#[derive(Debug, Clone)]
pub enum TlsVerificationPolicy {
    /// Standard WebPKI validation (optionally augmented with a custom CA PEM and cert/SPKI pin lists).
    StrictWebPki {
        custom_ca_pem: Option<Vec<u8>>,
        pinned_cert_sha256: Vec<[u8; 32]>,
        pinned_spki_sha256: Vec<[u8; 32]>,
    },
    /// Validates the TLS 1.3 handshake signature and requires matching leaf cert and/or SPKI pin(s).
    PinnedOnly {
        cert_sha256: Vec<[u8; 32]>,
        spki_sha256: Vec<[u8; 32]>,
    },
    /// Skips X.509 certificate chain validation when explicitly disabled by the user in Settings.
    /// Still enforces TLS 1.3-only transport, handshake signature verification, and P1 E2EE.
    InsecureSkipVerify,
}

impl TlsVerificationPolicy {
    pub fn pinned_cert(sha256: [u8; 32]) -> Self {
        Self::PinnedOnly {
            cert_sha256: vec![sha256],
            spki_sha256: Vec::new(),
        }
    }

    pub fn pinned_certs(pins: Vec<[u8; 32]>) -> Self {
        Self::PinnedOnly {
            cert_sha256: pins,
            spki_sha256: Vec::new(),
        }
    }

    pub fn pinned_spki(pins: Vec<[u8; 32]>) -> Self {
        Self::PinnedOnly {
            cert_sha256: Vec::new(),
            spki_sha256: pins,
        }
    }
}

impl Default for TlsVerificationPolicy {
    fn default() -> Self {
        Self::StrictWebPki {
            custom_ca_pem: None,
            pinned_cert_sha256: Vec::new(),
            pinned_spki_sha256: Vec::new(),
        }
    }
}

pub fn load_certs_from_pem(pem: &[u8]) -> Result<Vec<CertificateDer<'static>>, ProtocolError> {
    let mut reader = Cursor::new(pem);
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| ProtocolError::TlsConfig(format!("failed to parse certificate PEM: {e}")))?;
    if certs.is_empty() {
        return Err(ProtocolError::TlsConfig(
            "certificate PEM contains no certificates".to_string(),
        ));
    }
    Ok(certs)
}

pub fn load_private_key_from_pem(pem: &[u8]) -> Result<PrivateKeyDer<'static>, ProtocolError> {
    let mut reader = Cursor::new(pem);
    rustls_pemfile::private_key(&mut reader)
        .map_err(|e| ProtocolError::TlsConfig(format!("failed to parse private key PEM: {e}")))?
        .ok_or_else(|| {
            ProtocolError::TlsConfig("private key PEM contains no private key".to_string())
        })
}

fn build_root_store(custom_ca_pem: Option<&[u8]>) -> Result<RootCertStore, ProtocolError> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(pem) = custom_ca_pem {
        for cert in load_certs_from_pem(pem)? {
            roots
                .add(cert)
                .map_err(|e| ProtocolError::TlsConfig(format!("invalid custom CA cert: {e}")))?;
        }
    }
    Ok(roots)
}

#[derive(Debug)]
struct PinningServerCertVerifier {
    provider: Arc<CryptoProvider>,
    inner: Option<Arc<WebPkiServerVerifier>>,
    pinned_cert_sha256: Vec<[u8; 32]>,
    pinned_spki_sha256: Vec<[u8; 32]>,
}

fn matches_any_pin(actual: &[u8; 32], pins: &[[u8; 32]]) -> bool {
    let mut matched = false;
    for pin in pins {
        if constant_time_eq(actual, pin) {
            matched = true;
        }
    }
    matched
}

impl ServerCertVerifier for PinningServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if !self.pinned_cert_sha256.is_empty() {
            let actual_cert = cert_sha256(end_entity.as_ref());
            if !matches_any_pin(&actual_cert, &self.pinned_cert_sha256) {
                return Err(TlsError::General(
                    "server certificate SHA-256 pin mismatch".to_string(),
                ));
            }
        }
        if !self.pinned_spki_sha256.is_empty() {
            let actual_spki = cert_spki_sha256(end_entity.as_ref())
                .map_err(|e| TlsError::General(format!("server SPKI parse failed: {e}")))?;
            if !matches_any_pin(&actual_spki, &self.pinned_spki_sha256) {
                return Err(TlsError::General(
                    "server SPKI SHA-256 pin mismatch".to_string(),
                ));
            }
        }
        if let Some(inner) = &self.inner {
            inner.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)?;
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        Err(TlsError::General("TLS 1.2 is disabled; TLS 1.3 required".to_string()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[derive(Debug)]
struct SkipServerCertVerifier {
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for SkipServerCertVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        Err(TlsError::General("TLS 1.2 is disabled; TLS 1.3 required".to_string()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[derive(Debug)]
struct CapturingServerCertVerifier {
    provider: Arc<CryptoProvider>,
    captured_chain: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl ServerCertVerifier for CapturingServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let mut chain = Vec::with_capacity(1 + intermediates.len());
        chain.push(end_entity.as_ref().to_vec());
        for cert in intermediates {
            chain.push(cert.as_ref().to_vec());
        }
        if let Ok(mut guard) = self.captured_chain.lock() {
            *guard = chain;
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        Err(TlsError::General("TLS 1.2 is disabled; TLS 1.3 required".to_string()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Builds a TLS 1.3-only probe configuration that verifies the handshake signature and captures
/// the server's presented X.509 certificate chain (leaf first) for explicit user TOFU confirmation.
pub fn build_cert_probe_tls_config(
    alpn: &[&[u8]],
) -> Result<(ClientConfig, Arc<Mutex<Vec<Vec<u8>>>>), ProtocolError> {
    // Intentionally use `ring` to keep Windows MSVC builds free of CMake/NASM (`aws-lc-sys`).
    #[allow(deprecated)]
    let provider = Arc::new(ring::default_provider());
    let captured_chain = Arc::new(Mutex::new(Vec::new()));
    let verifier = Arc::new(CapturingServerCertVerifier {
        provider: provider.clone(),
        captured_chain: captured_chain.clone(),
    });
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&TLS13])
        .map_err(|e| ProtocolError::TlsConfig(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    config.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    Ok((config, captured_chain))
}

/// Builds a strict TLS 1.3-only `rustls::ClientConfig` using the `ring` crypto provider.
pub fn build_client_tls_config(
    policy: &TlsVerificationPolicy,
    alpn: &[&[u8]],
) -> Result<ClientConfig, ProtocolError> {
    // Intentionally use `ring` to keep Windows MSVC builds free of CMake/NASM (`aws-lc-sys`).
    #[allow(deprecated)]
    let provider = Arc::new(ring::default_provider());
    let builder = ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&TLS13])
        .map_err(|e| ProtocolError::TlsConfig(e.to_string()))?;

    let mut config = match policy {
        TlsVerificationPolicy::StrictWebPki {
            custom_ca_pem,
            pinned_cert_sha256,
            pinned_spki_sha256,
        } => {
            let roots = Arc::new(build_root_store(custom_ca_pem.as_deref())?);
            let inner = WebPkiServerVerifier::builder_with_provider(roots, provider.clone())
                .build()
                .map_err(|e| ProtocolError::TlsConfig(e.to_string()))?;
            if !pinned_cert_sha256.is_empty() || !pinned_spki_sha256.is_empty() {
                let verifier = Arc::new(PinningServerCertVerifier {
                    provider,
                    inner: Some(inner),
                    pinned_cert_sha256: pinned_cert_sha256.clone(),
                    pinned_spki_sha256: pinned_spki_sha256.clone(),
                });
                builder
                    .dangerous()
                    .with_custom_certificate_verifier(verifier)
                    .with_no_client_auth()
            } else {
                builder.with_webpki_verifier(inner).with_no_client_auth()
            }
        }
        TlsVerificationPolicy::PinnedOnly {
            cert_sha256,
            spki_sha256,
        } => {
            if cert_sha256.is_empty() && spki_sha256.is_empty() {
                return Err(ProtocolError::TlsConfig(
                    "PinnedOnly policy requires at least one certificate or SPKI pin".to_string(),
                ));
            }
            let verifier = Arc::new(PinningServerCertVerifier {
                provider,
                inner: None,
                pinned_cert_sha256: cert_sha256.clone(),
                pinned_spki_sha256: spki_sha256.clone(),
            });
            builder
                .dangerous()
                .with_custom_certificate_verifier(verifier)
                .with_no_client_auth()
        }
        TlsVerificationPolicy::InsecureSkipVerify => {
            let verifier = Arc::new(SkipServerCertVerifier { provider });
            builder
                .dangerous()
                .with_custom_certificate_verifier(verifier)
                .with_no_client_auth()
        }
    };

    config.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    Ok(config)
}

/// Builds a strict TLS 1.3-only `rustls::ServerConfig` using the `ring` crypto provider.
pub fn build_server_tls_config(
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    alpn: &[&[u8]],
) -> Result<ServerConfig, ProtocolError> {
    // Intentionally use `ring` to keep Windows MSVC builds free of CMake/NASM (`aws-lc-sys`).
    #[allow(deprecated)]
    let provider = Arc::new(ring::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&TLS13])
        .map_err(|e| ProtocolError::TlsConfig(e.to_string()))?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| ProtocolError::TlsConfig(e.to_string()))?;

    config.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    Ok(config)
}
