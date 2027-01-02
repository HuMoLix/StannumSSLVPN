use crate::models::{AppSnapshot, ConnectionStatus};

use super::CoreState;

impl CoreState {
    fn lookup_gateway_rtt(&self, host: &str, fallback: u32) -> u32 {
        self.gateways
            .iter()
            .find(|g| g.host == host)
            .map(|g| g.rtt_ms)
            .unwrap_or(fallback)
    }

    pub(super) fn mark_offline(&mut self) {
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
            self.reconnect_attempts = self.reconnect_attempts.saturating_add(1);
            self.connection.status = ConnectionStatus::Connecting;
            self.push_log(
                "WARN",
                &format!("tunnel dropped ({reason}); auto-reconnect pending"),
            );
        } else {
            self.reconnect_attempts = 0;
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
            self.connection.rtt_ms = Some(self.lookup_gateway_rtt(trimmed, 0));
        }
        self.push_log("INFO", &format!("gateway switched to {trimmed}"));
        Ok(self.snapshot())
    }
}
