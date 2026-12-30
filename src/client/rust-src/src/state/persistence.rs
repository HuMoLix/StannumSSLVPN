use std::path::PathBuf;

use crate::models::AppSnapshot;
use crate::storage;

use super::seed::MAX_SERVER_HISTORY;
use super::CoreState;

impl CoreState {
    pub fn configure_dirs(&mut self, config_dir: PathBuf, log_dir: PathBuf) {
        self.config_dir = Some(config_dir);
        self.log_dir = Some(log_dir);
        self.load_settings_from_disk();
        self.load_server_history_from_disk();
    }

    pub(super) fn load_settings_from_disk(&mut self) {
        let Some(dir) = self.config_dir.as_deref() else {
            return;
        };
        if let Some(parsed) = storage::load_settings(dir) {
            self.settings = parsed;
            self.connection.mtu = self.settings.effective_mtu();
            self.push_log("INFO", "loaded persisted settings from disk");
        }
    }

    pub(super) fn persist_settings(&mut self) {
        let Some(dir) = self.config_dir.clone() else {
            return;
        };
        if let Err(err) = storage::save_settings(&dir, &self.settings) {
            self.push_log("WARN", &err);
        }
    }

    pub(super) fn load_server_history_from_disk(&mut self) {
        let Some(dir) = self.config_dir.as_deref() else {
            return;
        };
        if let Some(list) = storage::load_server_history(dir, MAX_SERVER_HISTORY) {
            self.login_prefs.server_history = list;
            self.push_log("INFO", "loaded persisted server history from disk");
        }
    }

    pub(super) fn persist_server_history(&mut self) {
        let Some(dir) = self.config_dir.clone() else {
            return;
        };
        if let Err(err) = storage::save_server_history(&dir, &self.login_prefs.server_history) {
            self.push_log("WARN", &err);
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
}
