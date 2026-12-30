use crate::models::{
    is_unlimited_role, role_unbind_quota, AdminLicenseStatus, AdminUserItem, AdminUserStatus,
    AppSnapshot, ChangePasswordRequest, LicenseKeyRecord, LoginRequest, RegisterRequest,
    ROLE_BANNED, ROLE_USER,
};
use crate::utils::{format_expiry_after_days, mask_license_key};

use super::seed::{
    GIB, MAX_SERVER_HISTORY, MOCK_ACTIVATION_CODE_PREFIX, MOCK_DEFAULT_PASSWORD,
    MOCK_SERVER_ADDRESS,
};
use super::CoreState;

fn validate_server_address(raw: &str) -> Result<&str, String> {
    let server = raw.trim();
    if server.is_empty() {
        return Err("请输入服务器地址".to_string());
    }
    if !server.eq_ignore_ascii_case(MOCK_SERVER_ADDRESS) {
        return Err("服务器地址不正确，请检查网关地址".to_string());
    }
    Ok(server)
}

fn require_agreed_terms(agreed: bool) -> Result<(), String> {
    if !agreed {
        return Err("请先阅读并同意用户协议和隐私政策".to_string());
    }
    Ok(())
}

impl CoreState {
    pub(in crate::state) fn sync_active_session_from_user(
        &mut self,
        username: &str,
        reset_unbind_remaining: bool,
    ) {
        let user_data = self
            .admin_users
            .iter()
            .find(|u| u.username == username)
            .cloned();
        if let Some(u) = user_data {
            let unlimited = is_unlimited_role(&u.role);
            let old_quota = self.device.unbind_quota;
            let new_quota = role_unbind_quota(&u.role);
            self.profile.role = u.role.clone();
            self.profile.unlimited_access = unlimited;
            self.profile.bound_device_count = u.bound_device_count;
            self.profile.max_device_count = u.max_device_count;
            self.connection.unlimited_traffic = unlimited;
            self.device.unbind_quota = new_quota;
            if reset_unbind_remaining {
                self.device.unbind_remaining = new_quota;
            } else if new_quota > old_quota {
                self.device.unbind_remaining =
                    (self.device.unbind_remaining + (new_quota - old_quota)).min(new_quota);
            } else {
                self.device.unbind_remaining = self.device.unbind_remaining.min(new_quota);
            }

            if unlimited {
                self.profile.activated_at = "免激活".to_string();
                self.profile.expires_at = "永久有效".to_string();
                self.profile.days_remaining = 0;
                self.profile.license_key_masked.clear();
                self.profile.license_key_full.clear();
                self.profile.license_history.clear();
                self.connection.remaining_bytes = 0;
            } else {
                self.profile.days_remaining = u.days_remaining;
                self.profile.expires_at = u.expires_at;
                self.connection.remaining_bytes = u.remaining_bytes;
                let used_licenses: Vec<LicenseKeyRecord> = self
                    .admin_licenses
                    .iter()
                    .filter(|l| l.used_by.as_deref() == Some(username))
                    .enumerate()
                    .map(|(i, l)| LicenseKeyRecord {
                        index: (i + 1) as u32,
                        license_key: l.code.clone(),
                        activated_at: l.created_at.clone(),
                        duration: format!("{} 天", l.duration_days),
                    })
                    .collect();
                if let Some(first) = used_licenses.first() {
                    self.profile.activated_at = first.activated_at.clone();
                    self.profile.license_key_full = first.license_key.clone();
                    self.profile.license_key_masked = mask_license_key(&first.license_key);
                    self.profile.license_history = used_licenses;
                } else {
                    self.profile.activated_at = "2026-12-01 14:10".to_string();
                    self.profile.license_key_full = "KEY-4C1B-77E2-9MTP".to_string();
                    self.profile.license_key_masked = mask_license_key("KEY-4C1B-77E2-9MTP");
                    self.profile.license_history = vec![LicenseKeyRecord {
                        index: 1,
                        license_key: "KEY-4C1B-77E2-9MTP".to_string(),
                        activated_at: "2026-12-01 14:10".to_string(),
                        duration: "30 天".to_string(),
                    }];
                }
            }
        } else {
            self.profile.role = ROLE_USER.to_string();
            self.profile.unlimited_access = false;
            self.connection.unlimited_traffic = false;
            self.device.unbind_quota = 1;
            if reset_unbind_remaining {
                self.device.unbind_remaining = 1;
            }
        }
    }

    pub fn login(&mut self, req: LoginRequest) -> Result<AppSnapshot, String> {
        let server = validate_server_address(&req.server)?;
        let account = req.account.trim();
        if account.is_empty() {
            return Err("请输入账号".to_string());
        }
        if req.password.is_empty() {
            return Err("请输入密码".to_string());
        }
        require_agreed_terms(req.agreed_terms)?;
        match self.mock_users.get(account) {
            Some(expected) if expected == &req.password => {}
            _ => return Err("账号或密码错误".to_string()),
        }
        if let Some(u) = self.admin_users.iter().find(|u| u.username == account) {
            if u.role == ROLE_BANNED || u.status == AdminUserStatus::Disabled {
                return Err("该账号已被封禁".to_string());
            }
        }
        self.sync_active_session_from_user(account, true);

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
        self.connection.server_address = server.to_string();
        self.connection.username = account.to_string();
        self.reset_reconnect_state(true);
        self.mark_offline();
        self.push_log(
            "INFO",
            &format!("login succeeded user={account} server={server}"),
        );

        Ok(self.snapshot())
    }

    pub fn register(&mut self, req: RegisterRequest) -> Result<AppSnapshot, String> {
        let server = validate_server_address(&req.server)?;
        let account = req.account.trim();
        let code = req.activation_code.trim();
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
            return Err("激活码不存在".to_string());
        }
        if let Some(existing_lic) = self
            .admin_licenses
            .iter()
            .find(|l| l.code.eq_ignore_ascii_case(code))
        {
            match existing_lic.status {
                AdminLicenseStatus::Used => return Err("该激活码已被使用".to_string()),
                AdminLicenseStatus::Revoked => return Err("该激活码已作废".to_string()),
                AdminLicenseStatus::Unused => {}
            }
        }
        require_agreed_terms(req.agreed_terms)?;

        let mut lic_days = 30u32;
        let mut lic_quota_gb = 50u64;
        if let Some(lic) = self
            .admin_licenses
            .iter_mut()
            .find(|l| l.code.eq_ignore_ascii_case(code))
        {
            lic.status = AdminLicenseStatus::Used;
            lic.used_by = Some(account.to_string());
            lic_days = lic.duration_days;
            lic_quota_gb = lic.quota_gb as u64;
        }

        // Mock: activate user with default mock password "123456" for testing login flow.
        self.mock_users
            .insert(account.to_string(), MOCK_DEFAULT_PASSWORD.to_string());
        self.admin_users.push(AdminUserItem {
            username: account.to_string(),
            role: ROLE_USER.to_string(),
            status: AdminUserStatus::Active,
            online: false,
            virtual_ip: String::new(),
            expires_at: format_expiry_after_days(lic_days as i32),
            days_remaining: lic_days as i32,
            remaining_bytes: lic_quota_gb * GIB,
            unlimited: false,
            unbind_quota: 1,
            bound_device_count: 1,
            max_device_count: 1,
        });
        self.login_prefs.saved_server = server.to_string();
        self.login_prefs.agreed_terms = true;
        self.push_log(
            "INFO",
            &format!("mock user registered user={account} server={server}"),
        );

        Ok(self.snapshot())
    }

    pub fn logout(&mut self, clear_saved_password: bool) -> AppSnapshot {
        self.reset_reconnect_state(true);
        self.mark_offline();
        self.authenticated = false;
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
}
