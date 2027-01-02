use crate::models::{normalize_language, AppSettings, AppSnapshot, ConnectionStatus};

use super::CoreState;

impl CoreState {
    pub fn update_settings(&mut self, mut next: AppSettings) -> Result<AppSnapshot, String> {
        if next.tunnel_engine != self.settings.tunnel_engine
            && self.connection.status != ConnectionStatus::Offline
        {
            return Err("仅允许在未连接状态下切换隧道引擎".to_string());
        }
        let was_auto_reconnect = self.settings.auto_reconnect;
        next.language = normalize_language(&next.language);
        self.settings = next;
        if was_auto_reconnect && !self.settings.auto_reconnect {
            self.reconnect_attempts = 0;
            if self.connection.status == ConnectionStatus::Connecting {
                self.connection.status = ConnectionStatus::Offline;
            }
        }
        self.connection.mtu = self.settings.effective_mtu();
        if self.connection.status == ConnectionStatus::Online {
            self.connection.route_count = self.settings.effective_route_count();
        }
        let summary = format!(
            "settings updated auto_reconnect={} auto_start={} engine={:?} tunnel={:?} split_rules={} split_default={:?} mtu_opt={} tls_verify={} debug={} lang={}",
            self.settings.auto_reconnect,
            self.settings.auto_start,
            self.settings.tunnel_engine,
            self.settings.tunnel_mode,
            self.settings.split_rules.len(),
            self.settings.split_default_action,
            self.settings.network_optimize_mtu,
            self.settings.tls_verify,
            self.settings.debug_mode,
            self.settings.language
        );
        self.push_log("INFO", &summary);
        self.persist_settings();
        Ok(self.snapshot())
    }

    pub fn reset_settings(&mut self) -> AppSnapshot {
        let mut next = AppSettings::default();
        if self.connection.status != ConnectionStatus::Offline {
            next.tunnel_engine = self.settings.tunnel_engine;
        }
        self.update_settings(next).expect("reset preserves engine when connected")
    }

    pub fn apply_remote_unbind(&mut self, unbind_remaining: u32, unbind_quota: u32) -> AppSnapshot {
        self.device.unbind_remaining = unbind_remaining;
        self.device.unbind_quota = unbind_quota;
        self.device.bound = false;
        self.profile.bound_device_count = 0;
        self.reset_reconnect_state(true);
        self.mark_offline();
        self.push_log("WARN", "device unbound by server");
        self.snapshot()
    }
}
