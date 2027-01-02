use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserAccountConfig {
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
    #[serde(default = "default_device_count")]
    pub max_device_count: u32,
    #[serde(default = "default_unbind_quota")]
    pub unbind_quota: u32,
}

fn default_expires_at() -> String {
    "2027-12-31 23:59".to_string()
}

fn default_device_count() -> u32 {
    1
}

fn default_unbind_quota() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TunnelServerConfig {
    pub server_name: String,
    pub listen_addr: SocketAddr,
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
    pub users: Vec<UserAccountConfig>,
}

impl Default for TunnelServerConfig {
    fn default() -> Self {
        Self {
            server_name: "stannum-gw-1".to_string(),
            listen_addr: "0.0.0.0:4433".parse().unwrap(),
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
            users: Vec::new(),
        }
    }
}

impl TunnelServerConfig {
    pub fn load_from_toml(path: &std::path::Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read config {}: {e}", path.display()))?;
        toml::from_str(&raw).map_err(|e| format!("failed to parse config {}: {e}", path.display()))
    }
}
