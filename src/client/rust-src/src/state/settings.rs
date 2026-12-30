use crate::models::{AppSettings, AppSnapshot, ConnectionStatus};

use super::CoreState;

impl CoreState {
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
        self.connection.mtu = self.settings.effective_mtu();
        if self.connection.status == ConnectionStatus::Online {
            self.connection.route_count = self.settings.effective_route_count();
        }
        let summary = format!(
            "settings updated auto_reconnect={} auto_start={} tunnel={:?} split_rules={} split_default={:?} mtu_opt={} tls_verify={} debug={}",
            self.settings.auto_reconnect,
            self.settings.auto_start,
            self.settings.tunnel_mode,
            self.settings.split_rules.len(),
            self.settings.split_default_action,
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

    pub fn unbind_device(&mut self) -> Result<AppSnapshot, String> {
        if self.device.unbind_remaining == 0 {
            return Err(format!(
                "本月解绑次数已用完（限每月 {} 次）",
                self.device.unbind_quota
            ));
        }
        self.device.unbind_remaining -= 1;
        self.device.bound = false;
        self.profile.bound_device_count = 0;
        self.reset_reconnect_state(true);
        self.mark_offline();
        self.push_log("WARN", "device unbound; monthly quota decremented");
        Ok(self.snapshot())
    }
}
