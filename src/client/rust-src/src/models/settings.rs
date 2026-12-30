use serde::{Deserialize, Serialize};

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
    #[serde(default = "default_split_default_action")]
    pub split_default_action: ProxyMode,
    #[serde(default = "default_split_rules")]
    pub split_rules: Vec<AppSplitRule>,
    pub network_optimize_mtu: bool,
    pub tls_verify: bool,
    #[serde(default)]
    pub tls_cert_sha256: Option<String>,
    pub debug_mode: bool,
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
            split_default_action: default_split_default_action(),
            split_rules: default_split_rules(),
            network_optimize_mtu: false,
            tls_verify: true,
            tls_cert_sha256: None,
            debug_mode: false,
        }
    }
}
