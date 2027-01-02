use serde::{Deserialize, Serialize};
use stannum_protocol::TunnelEngine;

use super::connection::{
    default_split_default_action, default_split_rules, default_tunnel_mode, AppSplitRule,
    ProxyMode, TunnelMode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseAction {
    Tray,
    Exit,
}

pub fn default_language() -> String {
    "system".to_string()
}

pub fn normalize_language(raw: &str) -> String {
    let tag = raw.trim().to_ascii_lowercase().replace('_', "-");
    match tag.as_str() {
        "system" => "system".to_string(),
        "zh" | "zh-cn" | "zh-hans" | "zh-sg" => "zh-CN".to_string(),
        "zh-tw" | "zh-hk" | "zh-mo" | "zh-hant" => "zh-TW".to_string(),
        "en" | "en-us" | "en-gb" => "en-US".to_string(),
        "ja" | "ja-jp" => "ja-JP".to_string(),
        _ if tag.starts_with("zh-hant") || tag.starts_with("zh-tw") || tag.starts_with("zh-hk") || tag.starts_with("zh-mo") => {
            "zh-TW".to_string()
        }
        _ if tag.starts_with("zh") => "zh-CN".to_string(),
        _ if tag.starts_with("ja") => "ja-JP".to_string(),
        _ if tag.starts_with("en") => "en-US".to_string(),
        _ => "system".to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrustedServerCert {
    pub server: String,
    #[serde(default)]
    pub server_name: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub issuer: String,
    #[serde(default)]
    pub not_before: String,
    #[serde(default)]
    pub not_after: String,
    pub cert_sha256: String,
    pub spki_sha256: String,
    pub fingerprint_display: String,
    #[serde(default)]
    pub trusted_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub auto_start: bool,
    pub auto_reconnect: bool,
    pub close_action: CloseAction,
    #[serde(default)]
    pub remember_close_action: bool,
    #[serde(default = "default_tunnel_mode", alias = "splitMode")]
    pub tunnel_mode: TunnelMode,
    #[serde(default)]
    pub tunnel_engine: TunnelEngine,
    #[serde(default = "default_split_default_action")]
    pub split_default_action: ProxyMode,
    #[serde(default = "default_split_rules")]
    pub split_rules: Vec<AppSplitRule>,
    pub network_optimize_mtu: bool,
    pub tls_verify: bool,
    #[serde(default)]
    pub tls_cert_sha256: Option<String>,
    #[serde(default)]
    pub tls_spki_sha256: Option<String>,
    pub debug_mode: bool,
    #[serde(default = "default_language")]
    pub language: String,
}

impl AppSettings {
    pub const MTU_DEFAULT: u16 = 1420;
    pub const MTU_OPTIMIZED: u16 = 1380;

    pub fn effective_mtu(&self) -> u16 {
        if self.network_optimize_mtu {
            Self::MTU_OPTIMIZED
        } else {
            Self::MTU_DEFAULT
        }
    }

    pub fn active_split_rule_count(&self) -> u32 {
        self.split_rules.iter().filter(|r| r.enabled).count() as u32
    }

    pub fn effective_route_count(&self) -> u32 {
        match self.tunnel_mode {
            TunnelMode::Rule => self.active_split_rule_count(),
            TunnelMode::Global => 2,
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_start: false,
            auto_reconnect: false,
            close_action: CloseAction::Tray,
            remember_close_action: false,
            tunnel_mode: default_tunnel_mode(),
            tunnel_engine: TunnelEngine::default(),
            split_default_action: default_split_default_action(),
            split_rules: default_split_rules(),
            network_optimize_mtu: false,
            tls_verify: true,
            tls_cert_sha256: None,
            tls_spki_sha256: None,
            debug_mode: false,
            language: default_language(),
        }
    }
}
