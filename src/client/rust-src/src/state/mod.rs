mod admin;
mod auth;
mod diagnostics;
mod persistence;
mod remote;
mod seed;
mod settings;
mod telemetry;
mod tunnel;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use crate::build_info::APP_VERSION_TAG;
use crate::models::{
    AboutInfo, AdminAuditEntry, AdminLicenseItem, AdminUserItem, AppSettings, AppSnapshot,
    ConnectionInfo, ConnectionStatus, DeviceInfo, GatewayOption, LoginPrefs, ProfileInfo,
    TrafficSample, ROLE_SUPER_ADMIN,
};
use crate::utils::{build_about_info, now_unix_secs, XorShift64};

pub use seed::{
    MOCK_ACTIVATION_CODE_PREFIX, MOCK_DEFAULT_ACCOUNT, MOCK_DEFAULT_PASSWORD, MOCK_SERVER_ADDRESS,
};

pub struct CoreState {
    pub authenticated: bool,
    pub connection: ConnectionInfo,
    pub profile: ProfileInfo,
    pub settings: AppSettings,
    pub device: DeviceInfo,
    pub about: AboutInfo,
    pub login_prefs: LoginPrefs,
    pub gateways: Vec<GatewayOption>,
    pub mock_users: HashMap<String, String>,
    pub admin_licenses: Vec<AdminLicenseItem>,
    pub admin_users: Vec<AdminUserItem>,
    pub admin_audit_logs: VecDeque<AdminAuditEntry>,
    pub logs: VecDeque<String>,
    pub config_dir: Option<PathBuf>,
    pub log_dir: Option<PathBuf>,
    pub is_remote_session: bool,
    manual_disconnect: bool,
    reconnect_attempts: u32,
    reconnect_countdown_sec: u32,
    rng: XorShift64,
    audit_seq: u64,
}

impl Default for CoreState {
    fn default() -> Self {
        let gateways = seed::default_gateways();
        let default_host = gateways[0].host.clone();
        Self {
            authenticated: false,
            connection: ConnectionInfo {
                status: ConnectionStatus::Offline,
                server_address: default_host,
                virtual_ip: String::new(),
                username: String::new(),
                uptime_sec: 0,
                rtt_ms: None,
                protocol: "TLS 1.3 (AEAD)".to_string(),
                mtu: AppSettings::MTU_DEFAULT,
                packet_loss_pct: None,
                dns_server: String::new(),
                route_count: 0,
                up_bytes: 0,
                down_bytes: 0,
                remaining_bytes: 0,
                unlimited_traffic: true,
                up_kbps: 0.0,
                down_kbps: 0.0,
                history: Self::blank_traffic_history(0.0, 0.0),
            },
            profile: ProfileInfo {
                username: MOCK_DEFAULT_ACCOUNT.to_string(),
                role: ROLE_SUPER_ADMIN.to_string(),
                unlimited_access: true,
                activated_at: "免激活".to_string(),
                license_key_masked: String::new(),
                license_key_full: String::new(),
                expires_at: "永久有效".to_string(),
                days_remaining: 0,
                bound_device_count: 1,
                max_device_count: 5,
                license_history: Vec::new(),
            },
            settings: AppSettings::default(),
            device: DeviceInfo {
                machine_id: crate::machine_id::get_machine_id(),
                bound: true,
                unbind_remaining: 10,
                unbind_quota: 10,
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
            gateways,
            mock_users: seed::seed_mock_users(),
            admin_licenses: seed::seed_admin_licenses(),
            admin_users: seed::seed_admin_users(),
            admin_audit_logs: seed::seed_admin_audit_logs(),
            logs: VecDeque::from(vec![format!(
                "[{}] INFO client initialized ({APP_VERSION_TAG})",
                now_unix_secs()
            )]),
            config_dir: None,
            log_dir: None,
            is_remote_session: false,
            manual_disconnect: false,
            reconnect_attempts: 0,
            reconnect_countdown_sec: 0,
            rng: XorShift64::new(seed::INITIAL_RNG_SEED),
            audit_seq: seed::INITIAL_AUDIT_SEQ,
        }
    }
}

impl CoreState {
    pub fn is_mock_server(host: &str) -> bool {
        let trimmed = host.trim();
        trimmed.is_empty() || trimmed.eq_ignore_ascii_case(MOCK_SERVER_ADDRESS)
    }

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
        }
    }

    pub(in crate::state) fn blank_traffic_history(
        up_kbps: f64,
        down_kbps: f64,
    ) -> Vec<TrafficSample> {
        vec![TrafficSample { up_kbps, down_kbps }; seed::MAX_HISTORY_POINTS]
    }

    pub(in crate::state) fn reset_reconnect_state(&mut self, manual_disconnect: bool) {
        self.manual_disconnect = manual_disconnect;
        self.reconnect_attempts = 0;
        self.reconnect_countdown_sec = 0;
    }

    pub(in crate::state) fn set_admin_user_online(
        &mut self,
        username: &str,
        online: bool,
        virtual_ip: &str,
    ) {
        if let Some(u) = self.admin_users.iter_mut().find(|u| u.username == username) {
            u.online = online;
            u.virtual_ip = virtual_ip.to_string();
        }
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
