use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::build_info::{APP_VERSION_TAG, BUILD_DATE, BUILD_HASH};
use crate::models::{
    AboutInfo, AppSettings, AppSnapshot, ChangePasswordRequest, ConnectionInfo, ConnectionStatus,
    DeviceInfo, ExportLogResult, GatewayOption, LicenseKeyRecord, LoginPrefs, LoginRequest,
    ProfileInfo, RegisterRequest, SplitMode, TrafficSample, UpdateCheckResult,
};

pub const MOCK_SERVER_ADDRESS: &str = "vpn.example.com:443";
pub const MOCK_DEFAULT_ACCOUNT: &str = "HuMoLix";
pub const MOCK_DEFAULT_PASSWORD: &str = "123456";
pub const MOCK_ACTIVATION_CODE_PREFIX: &str = "KEY-";
const MAX_SERVER_HISTORY: usize = 8;
const MAX_HISTORY_POINTS: usize = 20;
const MAX_LOGS: usize = 200;

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn build_about_info() -> AboutInfo {
    AboutInfo {
        app_name: "Stannum SSLVPN".to_string(),
        version: APP_VERSION_TAG.to_string(),
        build_date: BUILD_DATE.to_string(),
        build_hash: BUILD_HASH.to_string(),
        build_hash_short: BUILD_HASH.chars().take(7).collect(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        build_mode: if cfg!(debug_assertions) {
            "debug".to_string()
        } else {
            "release".to_string()
        },
        runtime: "Tauri 2 · WebView2 · Rust".to_string(),
    }
}

fn default_gateways() -> Vec<GatewayOption> {
    vec![GatewayOption {
        host: MOCK_SERVER_ADDRESS.to_string(),
        label: "默认 Mock 网关".to_string(),
        rtt_ms: 18,
    }]
}

fn redact_sensitive(line: &str) -> String {
    let mut out = line.to_string();
    for key in ["password=", "key=", "token="] {
        if let Some(pos) = out.to_ascii_lowercase().find(key) {
            let start = pos + key.len();
            let end = out[start..]
                .find(|c: char| c.is_whitespace() || c == ',' || c == ';')
                .map(|i| start + i)
                .unwrap_or(out.len());
            out.replace_range(start..end, "***REDACTED***");
        }
    }
    out
}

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
    pub logs: VecDeque<String>,
    pub config_dir: Option<PathBuf>,
    pub log_dir: Option<PathBuf>,
    manual_disconnect: bool,
    reconnect_attempts: u32,
    reconnect_countdown_sec: u32,
    rng_seed: u64,
}

impl Default for CoreState {
    fn default() -> Self {
        let gateways = default_gateways();
        let default_host = gateways[0].host.clone();
        let mut mock_users = HashMap::new();
        mock_users.insert(
            MOCK_DEFAULT_ACCOUNT.to_string(),
            MOCK_DEFAULT_PASSWORD.to_string(),
        );
        Self {
            authenticated: false,
            connection: ConnectionInfo {
                status: ConnectionStatus::Offline,
                server_address: default_host.clone(),
                virtual_ip: String::new(),
                username: String::new(),
                uptime_sec: 0,
                rtt_ms: None,
                protocol: "TLS 1.3 (AEAD)".to_string(),
                mtu: 1420,
                packet_loss_pct: None,
                dns_server: String::new(),
                route_count: 0,
                up_bytes: 0,
                down_bytes: 0,
                up_kbps: 0.0,
                down_kbps: 0.0,
                history: vec![TrafficSample {
                    up_kbps: 0.0,
                    down_kbps: 0.0,
                }; MAX_HISTORY_POINTS],
            },
            profile: ProfileInfo {
                username: MOCK_DEFAULT_ACCOUNT.to_string(),
                role: "普通用户".to_string(),
                activated_at: "2026-01-01_20-23-59".to_string(),
                license_key_masked: "KEY-****-****-OKXU".to_string(),
                license_key_full: "KEY-8F3A-92C1-OKXU".to_string(),
                expires_at: "2026-01-30_20-23-59".to_string(),
                days_remaining: 12,
                bound_device_count: 1,
                max_device_count: 1,
                license_history: vec![
                    LicenseKeyRecord {
                        index: 1,
                        license_key: "KEY-8F3A-92C1-OKXU".to_string(),
                        activated_at: "2026-01-01_20-23-59".to_string(),
                        duration: "30 天".to_string(),
                    },
                    LicenseKeyRecord {
                        index: 2,
                        license_key: "KEY-4C1B-77E2-9MTP".to_string(),
                        activated_at: "2025-12-01_14-10-08".to_string(),
                        duration: "30 天".to_string(),
                    },
                    LicenseKeyRecord {
                        index: 3,
                        license_key: "KEY-0A9D-51F8-3KQL".to_string(),
                        activated_at: "2025-10-15_09-05-42".to_string(),
                        duration: "45 天".to_string(),
                    },
                ],
            },
            settings: AppSettings::default(),
            device: DeviceInfo {
                machine_id: "SN-WIN-4A9F-2026".to_string(),
                bound: true,
                unbind_remaining: 1,
                unbind_quota: 1,
            },
            about: build_about_info(),
            login_prefs: LoginPrefs {
                saved_server: String::new(),
                saved_account: String::new(),
                remember_password: false,
                auto_login: false,
                agreed_terms: false,
                server_history: Vec::new(),
            },
            gateways,
            mock_users,
            logs: VecDeque::from(vec![format!(
                "[{}] INFO client initialized ({APP_VERSION_TAG})",
                now_unix_secs()
            )]),
            config_dir: None,
            log_dir: None,
            manual_disconnect: false,
            reconnect_attempts: 0,
            reconnect_countdown_sec: 0,
            rng_seed: 0x5EED_CAFE_1234_5678,
        }
    }
}

impl CoreState {
    pub fn configure_dirs(&mut self, config_dir: PathBuf, log_dir: PathBuf) {
        self.config_dir = Some(config_dir);
        self.log_dir = Some(log_dir);
        self.load_settings_from_disk();
        self.load_server_history_from_disk();
    }

    pub fn push_log(&mut self, level: &str, message: &str) {
        let entry = format!("[{}] {level} {}", now_unix_secs(), redact_sensitive(message));
        if self.logs.len() >= MAX_LOGS {
            self.logs.pop_front();
        }
        self.logs.push_back(entry);
    }

    fn load_settings_from_disk(&mut self) {
        let Some(dir) = &self.config_dir else { return };
        let path = dir.join("settings.json");
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
                self.settings = parsed;
                self.connection.mtu = if self.settings.network_optimize_mtu {
                    1380
                } else {
                    1420
                };
                self.push_log("INFO", "loaded persisted settings from disk");
            }
        }
    }

    fn persist_settings(&mut self) {
        let Some(dir) = self.config_dir.clone() else {
            return;
        };
        if let Err(err) = fs::create_dir_all(&dir) {
            self.push_log("WARN", &format!("failed to create config dir: {err}"));
            return;
        }
        let path = dir.join("settings.json");
        match serde_json::to_string_pretty(&self.settings) {
            Ok(json) => {
                if let Err(err) = fs::write(&path, json) {
                    self.push_log("WARN", &format!("failed to write settings: {err}"));
                }
            }
            Err(err) => self.push_log("WARN", &format!("failed to serialize settings: {err}")),
        }
    }

    fn load_server_history_from_disk(&mut self) {
        let Some(dir) = &self.config_dir else { return };
        let path = dir.join("server_history.json");
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut list) = serde_json::from_str::<Vec<String>>(&raw) {
                list.retain(|s| !s.trim().is_empty());
                list.truncate(MAX_SERVER_HISTORY);
                self.login_prefs.server_history = list;
                self.push_log("INFO", "loaded persisted server history from disk");
            }
        }
    }

    fn persist_server_history(&mut self) {
        let Some(dir) = self.config_dir.clone() else {
            return;
        };
        if let Err(err) = fs::create_dir_all(&dir) {
            self.push_log("WARN", &format!("failed to create config dir: {err}"));
            return;
        }
        let path = dir.join("server_history.json");
        match serde_json::to_string_pretty(&self.login_prefs.server_history) {
            Ok(json) => {
                if let Err(err) = fs::write(&path, json) {
                    self.push_log("WARN", &format!("failed to write server history: {err}"));
                }
            }
            Err(err) => self.push_log("WARN", &format!("failed to serialize server history: {err}")),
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

    fn next_rand(&mut self) -> u64 {
        // Simple deterministic xorshift64 for simulated telemetry
        let mut x = self.rng_seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_seed = x;
        x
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

    pub fn login(&mut self, req: LoginRequest) -> Result<AppSnapshot, String> {
        let server = req.server.trim();
        let account = req.account.trim();
        if server.is_empty() {
            return Err("请输入服务器地址".to_string());
        }
        if !server.eq_ignore_ascii_case(MOCK_SERVER_ADDRESS) {
            return Err("服务器地址不正确，请检查网关地址".to_string());
        }
        if account.is_empty() {
            return Err("请输入账号".to_string());
        }
        if req.password.is_empty() {
            return Err("请输入密码".to_string());
        }
        if !req.agreed_terms {
            return Err("请先阅读并同意用户协议和隐私政策".to_string());
        }
        match self.mock_users.get(account) {
            Some(expected) if expected == &req.password => {}
            _ => return Err("账号或密码错误".to_string()),
        }

        self.login_prefs.saved_server = server.to_string();
        self.login_prefs.saved_account.clear();
        self.login_prefs.remember_password = req.remember_password || req.auto_login;
        self.login_prefs.auto_login = req.auto_login;
        self.login_prefs.agreed_terms = true;

        self.login_prefs
            .server_history
            .retain(|h| !h.eq_ignore_ascii_case(server));
        self.login_prefs
            .server_history
            .insert(0, server.to_string());
        self.login_prefs.server_history.truncate(MAX_SERVER_HISTORY);
        self.persist_server_history();

        self.authenticated = true;
        self.profile.username = account.to_string();
        self.connection.server_address = server.to_string();
        self.connection.username = account.to_string();
        self.mark_online();
        self.push_log(
            "INFO",
            &format!(
                "login succeeded user={account} server={server} password={} key={}",
                req.password, self.profile.license_key_full
            ),
        );

        Ok(self.snapshot())
    }

    pub fn register(&mut self, req: RegisterRequest) -> Result<AppSnapshot, String> {
        let server = req.server.trim();
        let account = req.account.trim();
        let code = req.activation_code.trim();
        if server.is_empty() {
            return Err("请输入服务器地址".to_string());
        }
        if !server.eq_ignore_ascii_case(MOCK_SERVER_ADDRESS) {
            return Err("服务器地址不正确，请检查网关地址".to_string());
        }
        if account.is_empty() {
            return Err("请输入账号".to_string());
        }
        if account.chars().count() < 3 {
            return Err("账号长度至少为 3 位".to_string());
        }
        if self.mock_users.contains_key(account) {
            return Err("该账号已存在，请直接登录".to_string());
        }
        if code.is_empty() {
            return Err("请输入激活码".to_string());
        }
        let code_upper = code.to_ascii_uppercase();
        if !code_upper.starts_with(MOCK_ACTIVATION_CODE_PREFIX) || code_upper.len() < 8 {
            return Err("激活码格式不正确（示例：KEY-2026-DEMO-0001）".to_string());
        }
        if !req.agreed_terms {
            return Err("请先阅读并同意用户协议和隐私政策".to_string());
        }

        // Mock: activate user with default mock password "123456" for testing login flow.
        self.mock_users
            .insert(account.to_string(), MOCK_DEFAULT_PASSWORD.to_string());
        self.login_prefs.saved_server = server.to_string();
        self.login_prefs.saved_account.clear();
        self.login_prefs.agreed_terms = true;
        self.push_log(
            "INFO",
            &format!("mock user registered user={account} server={server} key={code}"),
        );

        Ok(self.snapshot())
    }

    pub fn logout(&mut self, clear_saved_password: bool) -> AppSnapshot {
        self.manual_disconnect = true;
        self.reconnect_attempts = 0;
        self.reconnect_countdown_sec = 0;
        self.mark_offline();
        self.authenticated = false;
        if clear_saved_password {
            self.login_prefs.remember_password = false;
            self.login_prefs.auto_login = false;
        }
        self.push_log(
            "INFO",
            &format!("user signed out clear_saved_password={clear_saved_password}"),
        );
        self.snapshot()
    }

    fn mark_online(&mut self) {
        let host = self.connection.server_address.clone();
        let rtt = self
            .gateways
            .iter()
            .find(|g| g.host == host)
            .map(|g| g.rtt_ms)
            .unwrap_or(22);
        self.manual_disconnect = false;
        self.reconnect_attempts = 0;
        self.reconnect_countdown_sec = 0;
        self.connection.status = ConnectionStatus::Online;
        self.connection.virtual_ip = "10.10.10.1".to_string();
        self.connection.rtt_ms = Some(rtt);
        self.connection.packet_loss_pct = Some(0.0);
        self.connection.dns_server = "10.10.0.1".to_string();
        self.connection.route_count = match self.settings.split_mode {
            SplitMode::Split => 14,
            SplitMode::Global => 2,
        };
        self.connection.mtu = if self.settings.network_optimize_mtu {
            1380
        } else {
            1420
        };
        self.connection.uptime_sec = 0;
        self.connection.up_bytes = 0;
        self.connection.down_bytes = 0;
        self.connection.up_kbps = 128.4;
        self.connection.down_kbps = 540.2;
        self.connection.history = vec![
            TrafficSample {
                up_kbps: 24.0,
                down_kbps: 80.0,
            };
            MAX_HISTORY_POINTS
        ];
    }

    fn mark_offline(&mut self) {
        self.connection.status = ConnectionStatus::Offline;
        self.connection.virtual_ip.clear();
        self.connection.rtt_ms = None;
        self.connection.packet_loss_pct = None;
        self.connection.dns_server.clear();
        self.connection.route_count = 0;
        self.connection.uptime_sec = 0;
        self.connection.up_kbps = 0.0;
        self.connection.down_kbps = 0.0;
        self.connection.history = vec![
            TrafficSample {
                up_kbps: 0.0,
                down_kbps: 0.0,
            };
            MAX_HISTORY_POINTS
        ];
    }

    pub fn connect(&mut self) -> Result<AppSnapshot, String> {
        if !self.authenticated {
            return Err("请先登录账号".to_string());
        }
        self.mark_online();
        let server = self.connection.server_address.clone();
        self.push_log("INFO", &format!("tunnel connected server={server}"));
        Ok(self.snapshot())
    }

    pub fn disconnect(&mut self) -> AppSnapshot {
        self.manual_disconnect = true;
        self.reconnect_attempts = 0;
        self.reconnect_countdown_sec = 0;
        self.mark_offline();
        self.push_log("INFO", "tunnel disconnected by user");
        self.snapshot()
    }

    pub fn handle_unexpected_disconnect(&mut self, reason: &str) -> AppSnapshot {
        self.manual_disconnect = false;
        self.mark_offline();
        if self.authenticated && self.device.bound && self.settings.auto_reconnect {
            let delay = self.next_reconnect_delay();
            self.reconnect_countdown_sec = delay;
            self.connection.status = ConnectionStatus::Connecting;
            self.push_log(
                "WARN",
                &format!("tunnel dropped ({reason}); auto-reconnect scheduled in {delay}s"),
            );
        } else {
            self.reconnect_attempts = 0;
            self.reconnect_countdown_sec = 0;
            self.push_log("WARN", &format!("tunnel dropped ({reason})"));
        }
        self.snapshot()
    }

    fn next_reconnect_delay(&mut self) -> u32 {
        const BACKOFF_SECS: [u32; 5] = [3, 5, 10, 15, 30];
        let idx = (self.reconnect_attempts as usize).min(BACKOFF_SECS.len() - 1);
        self.reconnect_attempts = self.reconnect_attempts.saturating_add(1);
        BACKOFF_SECS[idx]
    }

    pub fn switch_gateway(&mut self, host: String) -> Result<AppSnapshot, String> {
        let trimmed = host.trim();
        if trimmed.is_empty() {
            return Err("网关地址不能为空".to_string());
        }
        let was_online = self.connection.status == ConnectionStatus::Online;
        self.connection.server_address = trimmed.to_string();
        self.login_prefs.saved_server = trimmed.to_string();
        if was_online {
            let rtt = self
                .gateways
                .iter()
                .find(|g| g.host == trimmed)
                .map(|g| g.rtt_ms)
                .unwrap_or(24);
            self.connection.rtt_ms = Some(rtt);
        }
        self.push_log("INFO", &format!("gateway switched to {trimmed}"));
        Ok(self.snapshot())
    }

    pub fn update_settings(&mut self, next: AppSettings) -> AppSnapshot {
        let was_auto_reconnect = self.settings.auto_reconnect;
        self.settings = next;
        if was_auto_reconnect && !self.settings.auto_reconnect {
            self.reconnect_attempts = 0;
            self.reconnect_countdown_sec = 0;
            if self.connection.status == ConnectionStatus::Connecting {
                self.connection.status = ConnectionStatus::Offline;
            }
        }
        self.connection.mtu = if self.settings.network_optimize_mtu {
            1380
        } else {
            1420
        };
        if self.connection.status == ConnectionStatus::Online {
            self.connection.route_count = match self.settings.split_mode {
                SplitMode::Split => 14,
                SplitMode::Global => 2,
            };
        }
        let summary = format!(
            "settings updated auto_reconnect={} auto_start={} split={:?} mtu_opt={} tls_verify={} debug={}",
            self.settings.auto_reconnect,
            self.settings.auto_start,
            self.settings.split_mode,
            self.settings.network_optimize_mtu,
            self.settings.tls_verify,
            self.settings.debug_mode
        );
        self.push_log("INFO", &summary);
        self.persist_settings();
        self.snapshot()
    }

    pub fn reset_settings(&mut self) -> AppSnapshot {
        self.update_settings(AppSettings::default())
    }

    pub fn change_password(&mut self, req: ChangePasswordRequest) -> Result<(), String> {
        if req.new_password.len() < 8 {
            return Err("新密码长度至少为 8 位".to_string());
        }
        let has_alpha = req.new_password.chars().any(|c| c.is_ascii_alphabetic());
        let has_digit = req.new_password.chars().any(|c| c.is_ascii_digit());
        if !(has_alpha && has_digit) {
            return Err("新密码需同时包含英文字母与数字".to_string());
        }
        if !req.confirm_password.is_empty() && req.new_password != req.confirm_password {
            return Err("两次输入的新密码不一致".to_string());
        }
        if !req.current_password.is_empty() && req.new_password == req.current_password {
            return Err("新密码不能与当前密码相同".to_string());
        }
        self.push_log("INFO", "password change requested (mock backend accepted)");
        Ok(())
    }

    pub fn unbind_device(&mut self) -> Result<AppSnapshot, String> {
        if self.device.unbind_remaining == 0 {
            return Err("本月解绑次数已用完（限每月 1 次）".to_string());
        }
        self.device.unbind_remaining -= 1;
        self.device.bound = false;
        self.profile.bound_device_count = 0;
        self.manual_disconnect = true;
        self.reconnect_attempts = 0;
        self.reconnect_countdown_sec = 0;
        self.mark_offline();
        self.push_log("WARN", "device unbound; monthly quota decremented");
        Ok(self.snapshot())
    }

    pub fn export_logs(&mut self) -> Result<ExportLogResult, String> {
        let dir = self
            .log_dir
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("stannum-sslvpn-logs"));
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建日志目录：{e}"))?;

        let file_name = format!("stannum-diag-{}.log", now_unix_secs());
        let path = dir.join(file_name);

        let mut lines: Vec<String> = vec![
            format!("Stannum SSLVPN Diagnostic Log {APP_VERSION_TAG} ({BUILD_HASH})"),
            format!("OS: {} / {}", self.about.os, self.about.arch),
            format!("Debug mode: {}", self.settings.debug_mode),
            format!("TLS verify: {}", self.settings.tls_verify),
            format!("Split mode: {:?}", self.settings.split_mode),
            "---".to_string(),
        ];
        lines.extend(self.logs.iter().cloned());
        let line_count = lines.len();
        fs::write(&path, lines.join("\n")).map_err(|e| format!("日志写入失败：{e}"))?;

        self.push_log("INFO", &format!("diagnostic log exported lines={line_count}"));
        Ok(ExportLogResult {
            path: path.display().to_string(),
            lines: line_count,
        })
    }

    pub fn check_update(&self) -> UpdateCheckResult {
        UpdateCheckResult {
            has_update: false,
            latest_version: APP_VERSION_TAG.to_string(),
            message: format!("当前已是最新版本 {APP_VERSION_TAG}"),
        }
    }

    /// Advances simulated tunnel uptime and traffic telemetry by 1 second.
    /// Returns true if state changed and listeners should refresh.
    pub fn tick(&mut self) -> bool {
        if self.connection.status != ConnectionStatus::Online {
            if self.authenticated
                && self.device.bound
                && self.settings.auto_reconnect
                && !self.manual_disconnect
                && self.reconnect_countdown_sec > 0
            {
                self.reconnect_countdown_sec -= 1;
                if self.reconnect_countdown_sec == 0 {
                    let attempt = self.reconnect_attempts.max(1);
                    self.push_log("INFO", &format!("auto-reconnect attempt #{attempt} succeeded"));
                    self.mark_online();
                    return true;
                }
            }
            return false;
        }
        self.connection.uptime_sec += 1;
        let r1 = self.next_rand() % 280;
        let r2 = self.next_rand() % 1150;
        let up_kbps = 48.0 + r1 as f64;
        let down_kbps = 220.0 + r2 as f64;
        self.connection.up_kbps = up_kbps;
        self.connection.down_kbps = down_kbps;
        self.connection.up_bytes += (up_kbps * 1024.0 / 8.0) as u64;
        self.connection.down_bytes += (down_kbps * 1024.0 / 8.0) as u64;
        if self.connection.history.len() >= MAX_HISTORY_POINTS {
            self.connection.history.remove(0);
        }
        self.connection.history.push(TrafficSample { up_kbps, down_kbps });
        true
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

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_login() -> LoginRequest {
        LoginRequest {
            server: MOCK_SERVER_ADDRESS.to_string(),
            account: MOCK_DEFAULT_ACCOUNT.to_string(),
            password: MOCK_DEFAULT_PASSWORD.to_string(),
            remember_password: true,
            auto_login: false,
            agreed_terms: true,
        }
    }

    #[test]
    fn login_validates_mock_credentials_and_terms() {
        let mut s = CoreState::default();
        let mut bad = valid_login();
        bad.agreed_terms = false;
        assert!(s.login(bad).is_err());

        let mut bad_server = valid_login();
        bad_server.server = "wrong.example.com:443".to_string();
        assert!(s.login(bad_server).is_err());

        let mut bad_pwd = valid_login();
        bad_pwd.password = "wrong".to_string();
        assert!(s.login(bad_pwd).is_err());

        let snap = s.login(valid_login()).expect("valid mock login should pass");
        assert!(snap.authenticated);
        assert_eq!(snap.connection.status, ConnectionStatus::Online);
        assert_eq!(snap.connection.virtual_ip, "10.10.10.1");
    }

    #[test]
    fn register_allows_subsequent_mock_login() {
        let mut s = CoreState::default();
        let dup = s.register(RegisterRequest {
            server: MOCK_SERVER_ADDRESS.to_string(),
            account: MOCK_DEFAULT_ACCOUNT.to_string(),
            activation_code: "KEY-2026-DEMO-0001".to_string(),
            agreed_terms: true,
        });
        assert!(dup.is_err());

        let bad_code = s.register(RegisterRequest {
            server: MOCK_SERVER_ADDRESS.to_string(),
            account: "Alice".to_string(),
            activation_code: "BAD".to_string(),
            agreed_terms: true,
        });
        assert!(bad_code.is_err());

        let reg = s.register(RegisterRequest {
            server: MOCK_SERVER_ADDRESS.to_string(),
            account: "Alice".to_string(),
            activation_code: "KEY-2026-DEMO-0001".to_string(),
            agreed_terms: true,
        });
        assert!(reg.is_ok());
        assert!(s.login_prefs.saved_account.is_empty());

        let snap = s
            .login(LoginRequest {
                server: MOCK_SERVER_ADDRESS.to_string(),
                account: "Alice".to_string(),
                password: MOCK_DEFAULT_PASSWORD.to_string(),
                remember_password: false,
                auto_login: false,
                agreed_terms: true,
            })
            .expect("registered user should login");
        assert!(snap.authenticated);
        assert_eq!(snap.profile.username, "Alice");
        assert!(s.login_prefs.saved_account.is_empty());
    }

    #[test]
    fn logs_redact_passwords_and_keys() {
        let mut s = CoreState::default();
        let _ = s.login(valid_login()).unwrap();
        let joined = s.logs.iter().cloned().collect::<Vec<_>>().join("\n");
        assert!(!joined.contains(MOCK_DEFAULT_PASSWORD));
        assert!(!joined.contains("KEY-8F3A-92C1-OKXU"));
        assert!(joined.contains("***REDACTED***"));
    }

    #[test]
    fn connect_disconnect_and_tick_update_telemetry() {
        let mut s = CoreState::default();
        let _ = s.login(valid_login()).unwrap();
        assert!(s.tick());
        assert_eq!(s.connection.uptime_sec, 1);
        assert!(s.connection.down_bytes > 0);

        let snap = s.disconnect();
        assert_eq!(snap.connection.status, ConnectionStatus::Offline);
        assert!(!s.tick());

        let snap2 = s.connect().unwrap();
        assert_eq!(snap2.connection.status, ConnectionStatus::Online);
    }

    #[test]
    fn password_policy_enforced() {
        let mut s = CoreState::default();
        assert!(s
            .change_password(ChangePasswordRequest {
                current_password: "OldPassword1".to_string(),
                new_password: "short".to_string(),
                confirm_password: "short".to_string(),
            })
            .is_err());
        assert!(s
            .change_password(ChangePasswordRequest {
                current_password: "OldPassword1".to_string(),
                new_password: "onlyletters".to_string(),
                confirm_password: "onlyletters".to_string(),
            })
            .is_err());
        assert!(s
            .change_password(ChangePasswordRequest {
                current_password: "OldPassword1".to_string(),
                new_password: "NewPassword9".to_string(),
                confirm_password: "NewPassword9".to_string(),
            })
            .is_ok());
    }

    #[test]
    fn unbind_device_consumes_monthly_quota() {
        let mut s = CoreState::default();
        let _ = s.login(valid_login()).unwrap();
        let snap = s.unbind_device().unwrap();
        assert!(!snap.device.bound);
        assert_eq!(snap.device.unbind_remaining, 0);
        assert_eq!(snap.connection.status, ConnectionStatus::Offline);
        assert!(s.unbind_device().is_err());
    }

    #[test]
    fn settings_update_mtu_and_route_count() {
        let mut s = CoreState::default();
        let _ = s.login(valid_login()).unwrap();
        let mut next = s.settings.clone();
        next.network_optimize_mtu = true;
        next.split_mode = SplitMode::Global;
        let snap = s.update_settings(next);
        assert_eq!(snap.connection.mtu, 1380);
        assert_eq!(snap.connection.route_count, 2);
    }

    #[test]
    fn server_history_tracks_successful_logins_and_supports_delete() {
        let mut s = CoreState::default();
        assert!(s.login_prefs.server_history.is_empty());

        let mut bad = valid_login();
        bad.server = "bad.example.com:443".to_string();
        assert!(s.login(bad).is_err());
        assert!(s.login_prefs.server_history.is_empty());

        let _ = s.login(valid_login()).unwrap();
        assert_eq!(s.login_prefs.server_history, vec![MOCK_SERVER_ADDRESS]);

        // Re-login does not duplicate entry
        let _ = s.login(valid_login()).unwrap();
        assert_eq!(s.login_prefs.server_history.len(), 1);

        let snap = s.remove_server_history(MOCK_SERVER_ADDRESS);
        assert!(snap.login_prefs.server_history.is_empty());
        assert!(snap.login_prefs.saved_server.is_empty());
    }

    #[test]
    fn auto_reconnect_recovers_unexpected_drop() {
        let mut s = CoreState::default();
        assert!(s.settings.auto_reconnect);
        assert!(!s.settings.auto_start);

        let _ = s.login(valid_login()).unwrap();
        let dropped = s.handle_unexpected_disconnect("mock link loss");
        assert_eq!(dropped.connection.status, ConnectionStatus::Connecting);

        // First backoff is 3 seconds
        assert!(!s.tick());
        assert!(!s.tick());
        assert!(s.tick());
        assert_eq!(s.connection.status, ConnectionStatus::Online);
    }

    #[test]
    fn auto_reconnect_respects_manual_disconnect_and_toggle_off() {
        let mut s = CoreState::default();
        let _ = s.login(valid_login()).unwrap();

        let _ = s.disconnect();
        for _ in 0..5 {
            assert!(!s.tick());
        }
        assert_eq!(s.connection.status, ConnectionStatus::Offline);

        let _ = s.connect().unwrap();
        let _ = s.handle_unexpected_disconnect("timeout");
        assert_eq!(s.connection.status, ConnectionStatus::Connecting);

        let mut next = s.settings.clone();
        next.auto_reconnect = false;
        let snap = s.update_settings(next);
        assert_eq!(snap.connection.status, ConnectionStatus::Offline);
        for _ in 0..5 {
            assert!(!s.tick());
        }
        assert_eq!(s.connection.status, ConnectionStatus::Offline);
    }
}
