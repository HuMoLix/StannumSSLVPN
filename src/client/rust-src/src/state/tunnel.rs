use crate::models::{AppSnapshot, ConnectionStatus};

use super::CoreState;

const RECONNECT_BACKOFF_SECS: [u32; 5] = [3, 5, 10, 15, 30];

impl CoreState {
    fn lookup_gateway_rtt(&self, host: &str, fallback: u32) -> u32 {
        self.gateways
            .iter()
            .find(|g| g.host == host)
            .map(|g| g.rtt_ms)
            .unwrap_or(fallback)
    }

    fn next_reconnect_delay(&mut self) -> u32 {
        let idx = (self.reconnect_attempts as usize).min(RECONNECT_BACKOFF_SECS.len() - 1);
        self.reconnect_attempts = self.reconnect_attempts.saturating_add(1);
        RECONNECT_BACKOFF_SECS[idx]
    }

    pub(super) fn mark_online(&mut self) {
        let host = self.connection.server_address.clone();
        let rtt = self.lookup_gateway_rtt(&host, 22);
        let username = self.profile.username.clone();
        self.reset_reconnect_state(false);
        self.connection.status = ConnectionStatus::Online;
        self.connection.virtual_ip = "10.10.10.1".to_string();
        self.connection.rtt_ms = Some(rtt);
        self.connection.packet_loss_pct = Some(0.0);
        self.connection.dns_server = "10.10.0.1".to_string();
        self.connection.route_count = self.settings.effective_route_count();
        self.connection.mtu = self.settings.effective_mtu();
        self.connection.uptime_sec = 0;
        self.connection.up_bytes = 0;
        self.connection.down_bytes = 0;
        self.connection.up_kbps = 128.4;
        self.connection.down_kbps = 540.2;
        self.connection.history = Self::blank_traffic_history(24.0, 80.0);
        let virtual_ip = self.connection.virtual_ip.clone();
        self.set_admin_user_online(&username, true, &virtual_ip);
    }

    pub(super) fn mark_offline(&mut self) {
        let username = self.profile.username.clone();
        self.connection.status = ConnectionStatus::Offline;
        self.connection.virtual_ip.clear();
        self.connection.rtt_ms = None;
        self.connection.packet_loss_pct = None;
        self.connection.dns_server.clear();
        self.connection.route_count = 0;
        self.connection.uptime_sec = 0;
        self.connection.up_kbps = 0.0;
        self.connection.down_kbps = 0.0;
        self.connection.history = Self::blank_traffic_history(0.0, 0.0);
        self.set_admin_user_online(&username, false, "");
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
        self.reset_reconnect_state(true);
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

    pub fn switch_gateway(&mut self, host: String) -> Result<AppSnapshot, String> {
        let trimmed = host.trim();
        if trimmed.is_empty() {
            return Err("网关地址不能为空".to_string());
        }
        let was_online = self.connection.status == ConnectionStatus::Online;
        self.connection.server_address = trimmed.to_string();
        self.login_prefs.saved_server = trimmed.to_string();
        if was_online {
            self.connection.rtt_ms = Some(self.lookup_gateway_rtt(trimmed, 24));
        }
        self.push_log("INFO", &format!("gateway switched to {trimmed}"));
        Ok(self.snapshot())
    }
}
