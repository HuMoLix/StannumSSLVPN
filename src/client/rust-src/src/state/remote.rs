use stannum_protocol::{AuthResponse, QuotaSyncPayload, TunnelAssignConfig};

use crate::models::{AppSnapshot, ConnectionStatus, LicenseKeyRecord, LoginRequest};
use crate::session_store::CachedProfileSnapshot;
use crate::tunnel::TunnelTelemetrySnapshot;

use super::{CoreState, MAX_HISTORY_POINTS, MAX_SERVER_HISTORY};

impl CoreState {
    pub fn apply_remote_login(
        &mut self,
        req: &LoginRequest,
        auth: &AuthResponse,
    ) -> AppSnapshot {
        let server = req.server.trim();
        let account = req.account.trim();
        let should_remember = req.remember_password || req.auto_login;

        self.login_prefs.saved_server = server.to_string();
        self.login_prefs.remember_password = should_remember;
        self.login_prefs.auto_login = req.auto_login;
        if should_remember {
            self.login_prefs.saved_account = account.to_string();
            self.login_prefs.saved_password = req.password.clone();
        } else {
            self.login_prefs.saved_account.clear();
            self.login_prefs.saved_password.clear();
        }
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
        self.profile.role = auth.role.clone();
        self.profile.unlimited_access = auth.unlimited_traffic;
        self.profile.speed_limit_mbs = auth.speed_limit_mbs;
        self.profile.expires_at = auth.expires_at.clone();
        self.profile.days_remaining = auth.days_remaining;
        self.profile.bound_device_count = auth.bound_device_count;
        self.profile.max_device_count = auth.max_device_count;

        self.device.bound = true;
        self.device.unbind_quota = auth.unbind_quota;
        self.device.unbind_remaining = auth.unbind_remaining;

        self.connection.server_address = server.to_string();
        self.connection.username = account.to_string();
        self.connection.unlimited_traffic = auth.unlimited_traffic;
        self.connection.remaining_bytes = auth.remaining_bytes;
        self.reset_reconnect_state(true);
        self.mark_offline();

        self.push_log(
            "INFO",
            &format!("remote login succeeded user={account} server={server}"),
        );
        self.snapshot()
    }

    pub fn apply_remote_profile(
        &mut self,
        activated_at: String,
        license_key_masked: String,
        license_history: Vec<LicenseKeyRecord>,
        bound_device_count: u32,
        max_device_count: u32,
        unbind_quota: u32,
        unbind_remaining: u32,
    ) {
        self.profile.activated_at = activated_at;
        self.profile.license_key_full = license_history
            .first()
            .map(|h| h.license_key.clone())
            .unwrap_or_default();
        self.profile.license_key_masked = license_key_masked;
        self.profile.license_history = license_history;
        self.profile.bound_device_count = bound_device_count;
        self.profile.max_device_count = max_device_count;
        self.device.unbind_quota = unbind_quota;
        self.device.unbind_remaining = unbind_remaining;
    }

    pub fn apply_restored_session(
        &mut self,
        server: &str,
        username: &str,
        remember_password: bool,
        auto_login: bool,
        profile: &CachedProfileSnapshot,
    ) -> AppSnapshot {
        let server = server.trim();
        let account = username.trim();
        let should_remember = remember_password || auto_login;

        self.login_prefs.saved_server = server.to_string();
        self.login_prefs.remember_password = should_remember;
        self.login_prefs.auto_login = auto_login;
        if should_remember {
            self.login_prefs.saved_account = account.to_string();
        }
        self.login_prefs.agreed_terms = true;

        if !server.is_empty() {
            self.login_prefs
                .server_history
                .retain(|h| !h.eq_ignore_ascii_case(server));
            self.login_prefs
                .server_history
                .insert(0, server.to_string());
            self.login_prefs.server_history.truncate(MAX_SERVER_HISTORY);
            self.persist_server_history();
        }

        self.authenticated = true;
        self.profile.username = account.to_string();
        self.profile.role = profile.role.clone();
        self.profile.unlimited_access = profile.unlimited_access;
        self.profile.speed_limit_mbs = profile.speed_limit_mbs;
        self.profile.activated_at = profile.activated_at.clone();
        self.profile.license_key_masked = profile.license_key_masked.clone();
        self.profile.license_key_full = profile
            .license_history
            .first()
            .map(|h| h.license_key.clone())
            .unwrap_or_default();
        self.profile.license_history = profile.license_history.clone();
        self.profile.expires_at = profile.expires_at.clone();
        self.profile.days_remaining = profile.days_remaining;
        self.profile.bound_device_count = profile.bound_device_count;
        self.profile.max_device_count = profile.max_device_count;

        self.device.bound = true;
        self.device.unbind_quota = profile.unbind_quota;
        self.device.unbind_remaining = profile.unbind_remaining;

        self.connection.server_address = server.to_string();
        self.connection.username = account.to_string();
        self.connection.unlimited_traffic = profile.unlimited_access;
        self.connection.remaining_bytes = profile.remaining_bytes;
        self.reset_reconnect_state(true);
        self.mark_offline();

        self.push_log(
            "INFO",
            &format!("restored authenticated session from persisted token user={account} server={server}"),
        );
        self.snapshot()
    }

    pub fn apply_remote_connecting(&mut self) -> AppSnapshot {
        self.connection.status = ConnectionStatus::Connecting;
        self.snapshot()
    }

    pub fn apply_remote_connected(
        &mut self,
        protocol_label: &str,
        auth: &AuthResponse,
        assigned: &TunnelAssignConfig,
    ) -> AppSnapshot {
        self.reset_reconnect_state(false);
        self.connection.status = ConnectionStatus::Online;
        self.connection.protocol = protocol_label.to_string();
        self.connection.virtual_ip = assigned.virtual_ip.clone();
        self.connection.dns_server = assigned
            .dns_servers
            .first()
            .cloned()
            .unwrap_or_default();
        self.connection.mtu = assigned.mtu;
        self.connection.route_count = assigned.routes.len().max(1) as u32;
        self.connection.rtt_ms = Some(0);
        self.connection.packet_loss_pct = Some(0.0);
        self.connection.uptime_sec = 0;
        self.connection.up_bytes = 0;
        self.connection.down_bytes = 0;
        self.connection.up_kbps = 0.0;
        self.connection.down_kbps = 0.0;
        self.connection.unlimited_traffic = auth.unlimited_traffic;
        self.connection.remaining_bytes = auth.remaining_bytes;
        self.connection.history = Self::blank_traffic_history(0.0, 0.0);

        self.profile.unlimited_access = auth.unlimited_traffic;
        self.profile.role = auth.role.clone();
        self.profile.expires_at = auth.expires_at.clone();
        self.profile.days_remaining = auth.days_remaining;

        self.push_log(
            "INFO",
            &format!(
                "remote tunnel connected vip={} protocol={protocol_label} mtu={}",
                assigned.virtual_ip, assigned.mtu
            ),
        );
        self.snapshot()
    }

    pub fn apply_remote_telemetry(&mut self, snap: &TunnelTelemetrySnapshot) -> AppSnapshot {
        self.connection.uptime_sec = snap.uptime_sec;
        self.connection.rtt_ms = snap.rtt_ms;
        self.connection.packet_loss_pct = snap.packet_loss_pct;
        self.connection.up_bytes = snap.up_bytes;
        self.connection.down_bytes = snap.down_bytes;
        self.connection.up_kbps = snap.up_kbps;
        self.connection.down_kbps = snap.down_kbps;
        if self.connection.history.len() >= MAX_HISTORY_POINTS {
            self.connection.history.remove(0);
        }
        self.connection.history.push(crate::models::TrafficSample {
            up_kbps: snap.up_kbps,
            down_kbps: snap.down_kbps,
        });
        self.snapshot()
    }

    pub fn apply_remote_quota(&mut self, quota: &QuotaSyncPayload) -> AppSnapshot {
        self.connection.unlimited_traffic = quota.unlimited;
        self.connection.remaining_bytes = quota.remaining_bytes;
        self.profile.unlimited_access = quota.unlimited;
        self.snapshot()
    }

    pub fn apply_remote_disconnected(&mut self, reason: &str, reconnecting: bool) -> AppSnapshot {
        self.mark_offline();
        if reconnecting {
            self.connection.status = ConnectionStatus::Connecting;
            self.push_log(
                "WARN",
                &format!("remote tunnel dropped ({reason}); scheduling auto-reconnect"),
            );
        } else {
            self.push_log("INFO", &format!("remote tunnel disconnected ({reason})"));
        }
        self.snapshot()
    }
}
