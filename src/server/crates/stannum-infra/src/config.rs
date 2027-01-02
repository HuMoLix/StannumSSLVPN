use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeedUserConfig {
    pub username: String,
    pub password: String,
    pub role: String,
    #[serde(default)]
    pub unlimited: bool,
    #[serde(default)]
    pub quota_bytes: u64,
    #[serde(default)]
    pub days_remaining: i32,
    #[serde(default = "default_expires_at")]
    pub expires_at: String,
    #[serde(default)]
    pub speed_limit_mbps: Option<u32>,
    #[serde(default)]
    pub banned: bool,
    #[serde(default = "default_one")]
    pub max_device_count: u32,
    #[serde(default = "default_one")]
    pub unbind_quota: u32,
}

fn default_expires_at() -> String {
    "2027-12-31 23:59".to_string()
}

fn default_one() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub env: String,
    pub server_name: String,
    pub listen_addr: SocketAddr,
    pub api_listen_addr: Option<SocketAddr>,
    pub enable_quic: bool,
    pub enable_tls_tcp: bool,
    pub subnet_cidr: String,
    pub gateway_ip: Ipv4Addr,
    pub dns_servers: Vec<String>,
    pub mtu: u16,
    pub enable_padding: bool,
    pub cert_pem_path: Option<PathBuf>,
    pub key_pem_path: Option<PathBuf>,
    pub cert_storage_dir: Option<PathBuf>,
    pub public_host: Option<String>,
    pub auto_generate_cert: bool,
    pub cert_sans: Vec<String>,
    pub tun_enabled: bool,
    pub tun_name: String,
    pub strict_init_check: bool,
    pub skip_init_check: bool,
    pub database_path: Option<PathBuf>,
    pub init_admin_username: Option<String>,
    pub init_admin_password: Option<String>,
    pub jwt_secret: String,
    pub access_token_ttl_secs: u64,
    pub refresh_token_ttl_secs: u64,
    pub rate_limit_rpm: u32,
    pub server_version: String,
    pub min_client_version: String,
    pub latest_client_version: String,
    pub required_client_version: String,
    pub client_packages_dir: PathBuf,
    pub force_update_below_latest: bool,
    pub api_timestamp_tolerance_secs: i64,
    pub api_enc_private_key_hex: Option<String>,
    pub worker_interval_secs: u64,
    pub users: Vec<SeedUserConfig>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            env: "development".to_string(),
            server_name: "stannum-gw-1".to_string(),
            listen_addr: "0.0.0.0:4433".parse().unwrap(),
            api_listen_addr: None,
            enable_quic: true,
            enable_tls_tcp: true,
            subnet_cidr: "10.10.0.0/16".to_string(),
            gateway_ip: Ipv4Addr::new(10, 10, 0, 1),
            dns_servers: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
            mtu: 1420,
            enable_padding: true,
            cert_pem_path: None,
            key_pem_path: None,
            cert_storage_dir: None,
            public_host: None,
            auto_generate_cert: true,
            cert_sans: vec![
                "localhost".to_string(),
                "127.0.0.1".to_string(),
                "vpn.local".to_string(),
            ],
            tun_enabled: false,
            tun_name: "stannum0".to_string(),
            strict_init_check: false,
            skip_init_check: false,
            database_path: None,
            init_admin_username: None,
            init_admin_password: None,
            jwt_secret: "stannum-dev-secret-change-in-production".to_string(),
            access_token_ttl_secs: 3600,
            refresh_token_ttl_secs: 7 * 86_400,
            rate_limit_rpm: 300,
            server_version: "v202701021952a".to_string(),
            min_client_version: "v202701021952a".to_string(),
            latest_client_version: "v202701021952a".to_string(),
            required_client_version: "v202701021952a".to_string(),
            client_packages_dir: PathBuf::from("data/client-packages"),
            force_update_below_latest: false,
            api_timestamp_tolerance_secs: stannum_protocol::DEFAULT_TIMESTAMP_TOLERANCE_SECS,
            api_enc_private_key_hex: None,
            worker_interval_secs: 60,
            users: Vec::new(),
        }
    }
}

impl ServerConfig {
    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read config {}: {e}", path.display()))?;
        toml::from_str(&raw).map_err(|e| format!("failed to parse config {}: {e}", path.display()))
    }

    pub fn load_layered(config_dir: &Path, env_name: &str) -> Result<Self, String> {
        let mut cfg = Self::default();
        let default_path = config_dir.join("default.toml");
        if default_path.exists() {
            cfg = Self::load_from_file(&default_path)?;
        }
        let env_path = config_dir.join(format!("{env_name}.toml"));
        if env_path.exists() {
            let raw = fs::read_to_string(&env_path)
                .map_err(|e| format!("failed to read {}: {e}", env_path.display()))?;
            let mut base_val =
                toml::Value::try_from(&cfg).map_err(|e| format!("serialize base config: {e}"))?;
            let overlay: toml::Value =
                toml::from_str(&raw).map_err(|e| format!("parse {}: {e}", env_path.display()))?;
            merge_toml(&mut base_val, overlay);
            cfg = base_val
                .try_into()
                .map_err(|e| format!("merge {}: {e}", env_path.display()))?;
        }
        cfg.env = env_name.to_string();
        cfg.apply_env_overrides();
        Ok(cfg)
    }

    pub fn apply_env_overrides(&mut self) {
        if let Ok(v) = std::env::var("STANNUM_LISTEN_ADDR") {
            if let Ok(addr) = v.parse() {
                self.listen_addr = addr;
            }
        }
        if let Ok(v) = std::env::var("STANNUM_API_LISTEN_ADDR") {
            if let Ok(addr) = v.parse() {
                self.api_listen_addr = Some(addr);
            }
        }
        if let Ok(v) = std::env::var("STANNUM_JWT_SECRET") {
            if !v.trim().is_empty() {
                self.jwt_secret = v;
            }
        }
        if let Ok(v) = std::env::var("STANNUM_MIN_CLIENT_VERSION") {
            if !v.trim().is_empty() {
                self.min_client_version = v;
            }
        }
        if let Ok(v) = std::env::var("STANNUM_LATEST_CLIENT_VERSION") {
            if !v.trim().is_empty() {
                self.latest_client_version = v;
            }
        }
        if let Ok(v) = std::env::var("STANNUM_REQUIRED_CLIENT_VERSION") {
            if !v.trim().is_empty() {
                self.required_client_version = v;
            }
        }
        if let Ok(v) = std::env::var("STANNUM_CLIENT_PACKAGES_DIR") {
            if !v.trim().is_empty() {
                self.client_packages_dir = PathBuf::from(v.trim());
            }
        }
        if let Ok(v) = std::env::var("STANNUM_FORCE_UPDATE_BELOW_LATEST") {
            self.force_update_below_latest =
                matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        if let Ok(v) = std::env::var("STANNUM_API_TIMESTAMP_TOLERANCE_SECS") {
            if let Ok(secs) = v.parse::<i64>() {
                if secs > 0 {
                    self.api_timestamp_tolerance_secs = secs;
                }
            }
        }
        if let Ok(v) = std::env::var("STANNUM_API_ENC_PRIVATE_KEY_HEX") {
            if !v.trim().is_empty() {
                self.api_enc_private_key_hex = Some(v.trim().to_string());
            }
        }
        if let Ok(v) = std::env::var("STANNUM_TUN_ENABLED") {
            self.tun_enabled = matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        if let Ok(v) = std::env::var("STANNUM_STRICT_INIT") {
            self.strict_init_check =
                matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        if let Ok(v) = std::env::var("STANNUM_DATABASE_PATH") {
            if !v.trim().is_empty() {
                self.database_path = Some(PathBuf::from(v.trim()));
            }
        }
        if let Ok(v) = std::env::var("STANNUM_INIT_ADMIN_USER") {
            if !v.trim().is_empty() {
                self.init_admin_username = Some(v.trim().to_string());
            }
        }
        if let Ok(v) = std::env::var("STANNUM_INIT_ADMIN_PASS") {
            if !v.trim().is_empty() {
                self.init_admin_password = Some(v.to_string());
            }
        }
        if let Ok(v) = std::env::var("STANNUM_SKIP_INIT_CHECK") {
            self.skip_init_check = matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        if let Ok(v) = std::env::var("STANNUM_CERT_STORAGE_DIR") {
            if !v.trim().is_empty() {
                self.cert_storage_dir = Some(PathBuf::from(v.trim()));
            }
        }
        if let Ok(v) = std::env::var("STANNUM_PUBLIC_HOST") {
            if !v.trim().is_empty() {
                self.public_host = Some(v.trim().to_string());
            }
        }
    }
}

fn merge_toml(base: &mut toml::Value, overlay: toml::Value) {
    match (base, overlay) {
        (toml::Value::Table(b), toml::Value::Table(o)) => {
            for (k, v) in o {
                if let Some(existing) = b.get_mut(&k) {
                    merge_toml(existing, v);
                } else {
                    b.insert(k, v);
                }
            }
        }
        (b, o) => *b = o,
    }
}
