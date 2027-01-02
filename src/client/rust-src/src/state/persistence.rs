use std::path::PathBuf;

use stannum_protocol::{
    normalize_server_address, parse_pin_list, parse_sha256_hex, InspectedServerCert,
    TlsVerificationPolicy,
};

use crate::cert_store::{self, StoredServerCert};
use crate::models::{AppSnapshot, TrustedServerCert};
use crate::session_store;
use crate::storage;

use super::{CoreState, MAX_SERVER_HISTORY};

impl CoreState {
    pub fn configure_dirs(&mut self, config_dir: PathBuf, log_dir: PathBuf) {
        let certs_dir = config_dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.join("certs"))
            .unwrap_or_else(|| config_dir.join("certs"));
        self.config_dir = Some(config_dir);
        self.certs_dir = Some(certs_dir);
        self.log_dir = Some(log_dir);
        self.load_settings_from_disk();
        self.load_server_history_from_disk();
        self.load_trusted_certs_from_disk();
        self.load_login_meta_from_disk();
    }

    pub(super) fn load_login_meta_from_disk(&mut self) {
        let Some(dir) = self.config_dir.as_deref() else {
            return;
        };
        if let Some(meta) = session_store::load_login_meta(dir) {
            if !meta.saved_server.trim().is_empty() {
                self.login_prefs.saved_server = meta.saved_server;
            }
            if meta.remember_password || meta.auto_login {
                self.login_prefs.saved_account = meta.saved_account;
            }
            self.login_prefs.remember_password = meta.remember_password;
            self.login_prefs.auto_login = meta.auto_login;
            self.login_prefs.agreed_terms = meta.agreed_terms;
            self.push_log("INFO", "loaded persisted login metadata from disk");
        }
    }

    pub fn effective_certs_dir(&self) -> PathBuf {
        self.certs_dir
            .clone()
            .unwrap_or_else(crate::paths::certs_dir)
    }

    pub(super) fn load_settings_from_disk(&mut self) {
        let Some(dir) = self.config_dir.as_deref() else {
            return;
        };
        if let Some(parsed) = storage::load_settings(dir) {
            self.settings = parsed;
            self.connection.mtu = self.settings.effective_mtu();
            self.push_log("INFO", "loaded persisted settings from disk");
        }
    }

    pub(super) fn persist_settings(&mut self) {
        let Some(dir) = self.config_dir.clone() else {
            return;
        };
        if let Err(err) = storage::save_settings(&dir, &self.settings) {
            self.push_log("WARN", &err);
        }
    }

    pub(super) fn load_server_history_from_disk(&mut self) {
        let Some(dir) = self.config_dir.as_deref() else {
            return;
        };
        if let Some(list) = storage::load_server_history(dir, MAX_SERVER_HISTORY) {
            self.login_prefs.server_history = list;
            self.push_log("INFO", "loaded persisted server history from disk");
        }
    }

    pub(super) fn persist_server_history(&mut self) {
        let Some(dir) = self.config_dir.clone() else {
            return;
        };
        if let Err(err) = storage::save_server_history(&dir, &self.login_prefs.server_history) {
            self.push_log("WARN", &err);
        }
    }

    pub(super) fn load_trusted_certs_from_disk(&mut self) {
        let Some(dir) = self.certs_dir.as_deref() else {
            return;
        };
        match cert_store::list_trusted_certs(dir, &self.device.machine_id) {
            Ok(list) => {
                self.trusted_servers = list;
                self.push_log(
                    "INFO",
                    &format!(
                        "loaded {} encrypted trusted server cert(s) from certs/",
                        self.trusted_servers.len()
                    ),
                );
            }
            Err(err) => {
                self.trusted_servers.clear();
                self.push_log("ERROR", &format!("failed to load encrypted certs/: {err}"));
            }
        }
    }

    fn refresh_trusted_servers(&mut self) {
        if let Some(dir) = self.certs_dir.as_deref() {
            if let Ok(list) = cert_store::list_trusted_certs(dir, &self.device.machine_id) {
                self.trusted_servers = list;
            }
        }
    }

    /// Checks whether an encrypted trusted certificate exists for `server`.
    /// Propagates tamper/corruption errors instead of silently returning `Ok(false)`.
    pub fn has_trusted_cert_for_server(&self, server: &str) -> Result<bool, String> {
        let dir = self.effective_certs_dir();
        Ok(cert_store::load_trusted_cert(&dir, &self.device.machine_id, server)?.is_some())
    }

    /// Encrypts and persists a user-confirmed server certificate under `certs/`.
    pub fn trust_server_certificate(
        &mut self,
        cert: InspectedServerCert,
    ) -> Result<(TrustedServerCert, AppSnapshot), String> {
        let dir = self.effective_certs_dir();
        let stored = StoredServerCert::from_inspected(cert);
        let key = stored.server.clone();
        let short_fp = stored.fingerprint_display.clone();
        cert_store::save_trusted_cert(&dir, &self.device.machine_id, &stored)?;
        let summary = stored.to_summary();

        self.trusted_servers
            .retain(|item| normalize_server_address(&item.server) != key);
        self.trusted_servers.insert(0, summary.clone());
        self.refresh_trusted_servers();

        self.login_prefs.saved_server = key.clone();
        self.login_prefs
            .server_history
            .retain(|h| normalize_server_address(h) != key);
        self.login_prefs.server_history.insert(0, key.clone());
        self.login_prefs.server_history.truncate(MAX_SERVER_HISTORY);
        self.persist_server_history();

        self.push_log(
            "INFO",
            &format!("encrypted server cert saved to certs/ server={key} fp={short_fp}"),
        );
        Ok((summary, self.snapshot()))
    }

    /// Removes a trusted server's encrypted certificate from `certs/`.
    pub fn remove_trusted_server(&mut self, server: &str) -> Result<AppSnapshot, String> {
        let key = normalize_server_address(server);
        let dir = self.effective_certs_dir();
        let removed = cert_store::remove_trusted_cert(&dir, &self.device.machine_id, &key)?;
        self.trusted_servers
            .retain(|item| normalize_server_address(&item.server) != key);
        if removed {
            self.push_log("INFO", &format!("removed encrypted server cert server={key}"));
        }
        Ok(self.snapshot())
    }

    /// Builds the effective TLS 1.3 verification policy for a specific target server:
    /// - If `tls_verify == false`, returns `InsecureSkipVerify`.
    /// - If `server` has an encrypted cert in `certs/`, authenticates it (propagating tamper
    ///   errors!) and returns `PinnedOnly` pinning BOTH its leaf cert SHA-256 and SPKI SHA-256.
    /// - Otherwise uses optional manual pins + WebPKI roots (NO stale `data/ca.pem` bypass,
    ///   ensuring unknown self-signed/private-CA servers trigger the interactive TOFU popup).
    pub fn build_tls_policy_for_server(&self, server: &str) -> Result<TlsVerificationPolicy, String> {
        if !self.settings.tls_verify {
            return Ok(TlsVerificationPolicy::InsecureSkipVerify);
        }

        let mut pinned_cert_sha256 = match self
            .settings
            .tls_cert_sha256
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => {
                parse_pin_list(raw).map_err(|e| format!("TLS 证书 SHA-256 指纹格式不正确：{e}"))?
            }
            None => Vec::new(),
        };

        let certs_dir = self.effective_certs_dir();
        if let Some(stored) =
            cert_store::load_trusted_cert(&certs_dir, &self.device.machine_id, server)?
        {
            let mut spki_pins = Vec::new();
            if let Some(cert_pin) = parse_sha256_hex(&stored.cert_sha256) {
                pinned_cert_sha256.push(cert_pin);
            }
            if let Some(spki_pin) = parse_sha256_hex(&stored.spki_sha256) {
                spki_pins.push(spki_pin);
            }
            if !pinned_cert_sha256.is_empty() || !spki_pins.is_empty() {
                return Ok(TlsVerificationPolicy::PinnedOnly {
                    cert_sha256: pinned_cert_sha256,
                    spki_sha256: spki_pins,
                });
            }
        }

        let pinned_spki_sha256 = match self
            .settings
            .tls_spki_sha256
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => {
                parse_pin_list(raw).map_err(|e| format!("TLS SPKI SHA-256 指纹格式不正确：{e}"))?
            }
            None => Vec::new(),
        };

        if !pinned_cert_sha256.is_empty() || !pinned_spki_sha256.is_empty() {
            Ok(TlsVerificationPolicy::PinnedOnly {
                cert_sha256: pinned_cert_sha256,
                spki_sha256: pinned_spki_sha256,
            })
        } else {
            Ok(TlsVerificationPolicy::StrictWebPki {
                custom_ca_pem: None,
                pinned_cert_sha256,
                pinned_spki_sha256,
            })
        }
    }

    pub fn remove_server_history(&mut self, host: &str) -> AppSnapshot {
        let target = host.trim();
        self.login_prefs
            .server_history
            .retain(|h| !h.eq_ignore_ascii_case(target));
        if self.login_prefs.saved_server.eq_ignore_ascii_case(target) {
            self.login_prefs.saved_server.clear();
        }
        self.persist_server_history();
        self.push_log("INFO", &format!("removed server history entry host={target}"));
        self.snapshot()
    }
}

#[cfg(test)]
mod trusted_server_tests {
    use super::*;
    use std::fs;

    fn sample_inspected(server: &str, cert_byte: u8, spki_byte: u8) -> InspectedServerCert {
        let cert_hex = stannum_protocol::encode_hex(&[cert_byte; 32]).to_ascii_uppercase();
        let spki_hex = stannum_protocol::encode_hex(&[spki_byte; 32]).to_ascii_uppercase();
        InspectedServerCert {
            server: server.to_string(),
            server_name: "hq-gw".to_string(),
            subject: "CN=hq-gw".to_string(),
            issuer: "CN=Stannum Private Root CA".to_string(),
            not_before: "2027-01-01 00:00:00 UTC".to_string(),
            not_after: "2028-01-01 00:00:00 UTC".to_string(),
            sans: vec!["192.168.50.10".to_string()],
            cert_sha256: cert_hex,
            spki_sha256: spki_hex.clone(),
            fingerprint_display: stannum_protocol::format_short_fingerprint(&spki_hex),
            leaf_cert_der: vec![0x30, 0x82, 0x01, 0x00],
            chain_pem: "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n".to_string(),
        }
    }

    #[test]
    fn trust_cert_encrypts_in_certs_dir_pins_both_and_rejects_tamper() {
        let root = std::env::temp_dir().join(format!(
            "stannum-trust-test-{}",
            stannum_protocol::now_unix_ms()
        ));
        let data_dir = root.join("data");
        let logs_dir = root.join("logs");
        let certs_dir = root.join("certs");

        let mut core = CoreState::default();
        core.configure_dirs(data_dir.clone(), logs_dir.clone());
        assert!(!core.has_trusted_cert_for_server("192.168.50.10:4433").unwrap());

        let (summary, _) = core
            .trust_server_certificate(sample_inspected("192.168.50.10:4433", 0x11, 0x3C))
            .unwrap();
        assert_eq!(summary.server, "192.168.50.10:4433");
        assert!(core.has_trusted_cert_for_server("192.168.50.10:4433").unwrap());
        assert!(certs_dir.join("index.sidx").exists());
        assert!(!data_dir.join("trusted_servers.json").exists());

        match core.build_tls_policy_for_server("192.168.50.10:4433").unwrap() {
            TlsVerificationPolicy::PinnedOnly {
                cert_sha256,
                spki_sha256,
            } => {
                assert_eq!(cert_sha256, vec![[0x11; 32]]);
                assert_eq!(spki_sha256, vec![[0x3C; 32]]);
            }
            other => panic!("expected PinnedOnly, got {other:?}"),
        }

        // Unmatched public host still uses StrictWebPki.
        assert!(matches!(
            core.build_tls_policy_for_server("vpn.example.com:443").unwrap(),
            TlsVerificationPolicy::StrictWebPki { .. }
        ));

        // Reload from disk confirms persistence.
        let mut reloaded = CoreState::default();
        reloaded.set_device_machine_id(core.device.machine_id.clone());
        reloaded.configure_dirs(data_dir, logs_dir);
        assert_eq!(reloaded.trusted_servers.len(), 1);
        assert_eq!(reloaded.trusted_servers[0].server, "192.168.50.10:4433");

        // Tampering with encrypted cert file must surface Err (never fall back silently).
        let cert_path = cert_store::cert_file_path(&certs_dir, "192.168.50.10:4433");
        let mut bytes = fs::read(&cert_path).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0xFF;
        fs::write(&cert_path, &bytes).unwrap();
        assert!(reloaded.has_trusted_cert_for_server("192.168.50.10:4433").is_err());
        assert!(reloaded.build_tls_policy_for_server("192.168.50.10:4433").is_err());

        // Remove cleanly restores StrictWebPki.
        reloaded.remove_trusted_server("192.168.50.10:4433").unwrap();
        assert!(reloaded.trusted_servers.is_empty());
        assert!(matches!(
            reloaded.build_tls_policy_for_server("192.168.50.10:4433").unwrap(),
            TlsVerificationPolicy::StrictWebPki { .. }
        ));

        let _ = fs::remove_dir_all(&root);
    }
}
