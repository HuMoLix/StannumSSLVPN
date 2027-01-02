use crate::models::AppSnapshot;

use super::CoreState;

impl CoreState {
    pub fn logout(&mut self, clear_saved_password: bool) -> AppSnapshot {
        self.reset_reconnect_state(true);
        self.mark_offline();
        self.authenticated = false;
        self.profile.username.clear();
        self.profile.role.clear();
        self.profile.unlimited_access = false;
        self.profile.activated_at.clear();
        self.profile.license_key_masked.clear();
        self.profile.license_key_full.clear();
        self.profile.expires_at.clear();
        self.profile.days_remaining = 0;
        self.profile.bound_device_count = 0;
        self.profile.max_device_count = 0;
        self.profile.license_history.clear();
        self.connection.username.clear();
        self.connection.remaining_bytes = 0;
        self.connection.unlimited_traffic = false;
        self.device.bound = false;
        if clear_saved_password {
            self.login_prefs.saved_account.clear();
            self.login_prefs.saved_password.clear();
            self.login_prefs.remember_password = false;
            self.login_prefs.auto_login = false;
        }
        self.push_log(
            "INFO",
            &format!("user signed out clear_saved_password={clear_saved_password}"),
        );
        self.snapshot()
    }
}
