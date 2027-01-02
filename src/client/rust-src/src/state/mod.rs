mod auth;
mod diagnostics;
mod persistence;
mod remote;
mod settings;
mod tunnel;

#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use crate::build_info::APP_VERSION_TAG;
use crate::models::{
    AboutInfo, AppSettings, AppSnapshot, ConnectionInfo, ConnectionStatus, DeviceInfo,
    GatewayOption, LoginPrefs, ProfileInfo, TrafficSample, TrustedServerCert,
};
use crate::utils::{build_about_info, now_unix_secs};

pub(crate) const MAX_SERVER_HISTORY: usize = 8;
pub(crate) const MAX_HISTORY_POINTS: usize = 20;
pub(crate) const MAX_LOGS: usize = 200;

pub struct CoreState {
    pub authenticated: bool,
    pub connection: ConnectionInfo,
    pub profile: ProfileInfo,
    pub settings: AppSettings,
    pub device: DeviceInfo,
    pub about: AboutInfo,
    pub login_prefs: LoginPrefs,
    pub gateways: Vec<GatewayOption>,
    pub trusted_servers: Vec<TrustedServerCert>,
    pub logs: VecDeque<String>,
    pub config_dir: Option<PathBuf>,
    pub certs_dir: Option<PathBuf>,
    pub log_dir: Option<PathBuf>,
    manual_disconnect: bool,
    reconnect_attempts: u32,
}

impl Default for CoreState {
    fn default() -> Self {
        Self {
            authenticated: false,
            connection: ConnectionInfo {
                status: ConnectionStatus::Offline,
                server_address: String::new(),
                virtual_ip: String::new(),
                username: String::new(),
                uptime_sec: 0,
                rtt_ms: None,
                protocol: "STP · QUIC / TLS 1.3".to_string(),
                mtu: AppSettings::MTU_DEFAULT,
                packet_loss_pct: None,
                dns_server: String::new(),
                route_count: 0,
                up_bytes: 0,
                down_bytes: 0,
                remaining_bytes: 0,
                unlimited_traffic: false,
                up_kbps: 0.0,
                down_kbps: 0.0,
                history: Self::blank_traffic_history(0.0, 0.0),
            },
            profile: ProfileInfo {
                username: String::new(),
                role: String::new(),
                unlimited_access: false,
                speed_limit_mbs: None,
                activated_at: String::new(),
                license_key_masked: String::new(),
                license_key_full: String::new(),
                expires_at: String::new(),
                days_remaining: 0,
                bound_device_count: 0,
                max_device_count: 0,
                license_history: Vec::new(),
            },
            settings: AppSettings::default(),
            device: DeviceInfo {
                machine_id: crate::machine_id::get_machine_id(),
                bound: false,
                unbind_remaining: 0,
                unbind_quota: 0,
            },
            about: build_about_info(),
            login_prefs: LoginPrefs {
                saved_server: String::new(),
                saved_account: String::new(),
                saved_password: String::new(),
                remember_password: false,
                auto_login: false,
                agreed_terms: false,
                server_history: Vec::new(),
            },
            gateways: Vec::new(),
            trusted_servers: Vec::new(),
            logs: VecDeque::from(vec![format!(
                "[{}] INFO client initialized ({APP_VERSION_TAG})",
                now_unix_secs()
            )]),
            config_dir: None,
            certs_dir: None,
            log_dir: None,
            manual_disconnect: false,
            reconnect_attempts: 0,
        }
    }
}

impl CoreState {
    pub fn snapshot(&self) -> AppSnapshot {
        AppSnapshot {
            authenticated: self.authenticated,
            connection: self.connection.clone(),
            profile: self.profile.clone(),
            settings: self.settings.clone(),
            device: self.device.clone(),
            about: self.about.clone(),
            login_prefs: self.login_prefs.clone(),
            gateways: self.gateways.clone(),
            trusted_servers: self.trusted_servers.clone(),
        }
    }

    pub fn set_device_machine_id(&mut self, machine_id: String) {
        let trimmed = machine_id.trim();
        if !trimmed.is_empty() {
            self.device.machine_id = trimmed.to_string();
        }
    }

    pub(in crate::state) fn blank_traffic_history(
        up_kbps: f64,
        down_kbps: f64,
    ) -> Vec<TrafficSample> {
        vec![TrafficSample { up_kbps, down_kbps }; MAX_HISTORY_POINTS]
    }

    pub(in crate::state) fn reset_reconnect_state(&mut self, manual_disconnect: bool) {
        self.manual_disconnect = manual_disconnect;
        self.reconnect_attempts = 0;
    }
}

pub struct AppState {
    pub inner: Mutex<CoreState>,
    pub quitting: AtomicBool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(CoreState::default()),
            quitting: AtomicBool::new(false),
        }
    }
}
