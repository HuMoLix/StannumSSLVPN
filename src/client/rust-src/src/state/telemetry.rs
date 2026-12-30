use crate::models::{ConnectionStatus, TrafficSample};

use super::seed::MAX_HISTORY_POINTS;
use super::CoreState;

impl CoreState {
    /// Advances simulated tunnel uptime and traffic telemetry by 1 second.
    /// Returns true if state changed and listeners should refresh.
    pub fn tick(&mut self) -> bool {
        if self.is_remote_session {
            return false;
        }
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
        let r1 = self.rng.next_u64() % 280;
        let r2 = self.rng.next_u64() % 1150;
        let up_kbps = 48.0 + r1 as f64;
        let down_kbps = 220.0 + r2 as f64;
        self.connection.up_kbps = up_kbps;
        self.connection.down_kbps = down_kbps;
        let delta_up = (up_kbps * 1024.0 / 8.0) as u64;
        let delta_down = (down_kbps * 1024.0 / 8.0) as u64;
        self.connection.up_bytes += delta_up;
        self.connection.down_bytes += delta_down;
        if !self.connection.unlimited_traffic {
            self.connection.remaining_bytes = self
                .connection
                .remaining_bytes
                .saturating_sub(delta_up + delta_down);
            if let Some(u) = self
                .admin_users
                .iter_mut()
                .find(|u| u.username == self.profile.username)
            {
                u.remaining_bytes = self.connection.remaining_bytes;
            }
        }
        if self.connection.history.len() >= MAX_HISTORY_POINTS {
            self.connection.history.remove(0);
        }
        self.connection
            .history
            .push(TrafficSample { up_kbps, down_kbps });
        true
    }
}
