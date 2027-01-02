use std::sync::Arc;

use stannum_domain::{
    format_datetime_now, format_expiry_after_days, is_infinite_traffic, now_unix_secs,
    role_max_devices, role_max_devices_dto, role_unbind_quota, DeviceBinding, DomainError,
    DomainResult, LicenseStatus, TokenClaims, TokenKind, TokenPair, User, UserDeviceRecord,
    UserStatus, GIB, LICENSE_UNLIMITED_TRAFFIC_BYTES, ROLE_BANNED, ROLE_USER,
    UNLIMITED_DURATION_DAYS,
};

use crate::audit_service::AuditService;
use crate::ports::{
    DeviceRepo, LicenseRepo, PasswordHasher, TokenCodec, TokenStore, TotpVerifier, UserRepo,
};

pub struct AuthLoginOutcome {
    pub tokens: TokenPair,
    pub user: User,
}

pub struct AuthService {
    users: Arc<dyn UserRepo>,
    licenses: Arc<dyn LicenseRepo>,
    devices: Arc<dyn DeviceRepo>,
    token_store: Arc<dyn TokenStore>,
    hasher: Arc<dyn PasswordHasher>,
    tokens: Arc<dyn TokenCodec>,
    totp: Arc<dyn TotpVerifier>,
    audit: Arc<AuditService>,
}

impl AuthService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        users: Arc<dyn UserRepo>,
        licenses: Arc<dyn LicenseRepo>,
        devices: Arc<dyn DeviceRepo>,
        token_store: Arc<dyn TokenStore>,
        hasher: Arc<dyn PasswordHasher>,
        tokens: Arc<dyn TokenCodec>,
        totp: Arc<dyn TotpVerifier>,
        audit: Arc<AuditService>,
    ) -> Self {
        Self {
            users,
            licenses,
            devices,
            token_store,
            hasher,
            tokens,
            totp,
            audit,
        }
    }

    pub async fn login(
        &self,
        username: &str,
        password: &str,
        machine_id: Option<&str>,
        device_name: Option<&str>,
        login_ip: Option<&str>,
        totp_code: Option<&str>,
    ) -> DomainResult<AuthLoginOutcome> {
        let account = username.trim();
        if account.is_empty() {
            return Err(DomainError::Validation("请输入账号".to_string()));
        }
        if password.is_empty() {
            return Err(DomainError::Validation("请输入密码".to_string()));
        }
        let mut user = self
            .users
            .find_by_username(account)
            .await?
            .ok_or_else(|| DomainError::Unauthorized("账号或密码错误".to_string()))?;

        let candidate = self.hasher.derive_key(account, password);
        if !self.hasher.verify_key(&user.pw_key, &candidate) {
            return Err(DomainError::Unauthorized("账号或密码错误".to_string()));
        }
        if user.role == ROLE_BANNED || user.status == UserStatus::Disabled {
            return Err(DomainError::UserBanned(
                "该用户已经在该服务器上被封禁，请联系管理员".to_string(),
            ));
        }
        if let Some(secret) = user.totp_secret.as_deref().filter(|s| !s.is_empty()) {
            let code = totp_code.unwrap_or("").trim();
            if !self.totp.verify_code(secret, code, now_unix_secs()) {
                return Err(DomainError::Unauthorized("动态验证码错误".to_string()));
            }
        }

        let now = format_datetime_now();
        let ip_str = login_ip.unwrap_or("").trim().to_string();
        let dname_in = device_name.unwrap_or("").trim().to_string();

        if let Some(mid) = machine_id.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(existing) = user.devices.iter_mut().find(|d| d.device_hash == mid) {
                if existing.is_banned {
                    return Err(DomainError::Forbidden(
                        "该设备已被封禁，请联系管理员".to_string(),
                    ));
                }
                if !dname_in.is_empty() {
                    existing.device_name = dname_in;
                }
                if !ip_str.is_empty() {
                    existing.login_ip = ip_str;
                }
                existing.last_seen_at = now.clone();
            } else {
                if let Some(limit) = role_max_devices(&user.role) {
                    if user.devices.len() as u32 >= limit {
                        return Err(DomainError::Forbidden(format!(
                            "已达到当前角色允许绑定的最大设备数（{}/{}），请先解绑旧设备或联系管理员",
                            user.devices.len(),
                            limit
                        )));
                    }
                }
                let fallback_name = if dname_in.is_empty() {
                    mid.chars().take(12).collect()
                } else {
                    dname_in
                };
                user.devices.push(UserDeviceRecord {
                    device_name: fallback_name,
                    login_ip: ip_str,
                    is_actived: false,
                    is_banned: false,
                    device_hash: mid.to_string(),
                    bound_at: now.clone(),
                    last_seen_at: now.clone(),
                });
            }
            user.bound_device_count = user.devices.len() as u32;
            user.max_device_count = role_max_devices_dto(&user.role);
            self.users.update(user.clone()).await?;
            self.devices
                .upsert(DeviceBinding {
                    username: account.to_string(),
                    machine_id: mid.to_string(),
                    bound: true,
                    last_seen_at: now,
                })
                .await?;
        }

        let pair = self.tokens.issue_pair(&user.username, &user.role)?;
        Ok(AuthLoginOutcome { tokens: pair, user })
    }

    pub async fn register(
        &self,
        username: &str,
        password: &str,
        activation_code: &str,
        device_hash: Option<&str>,
        device_name: Option<&str>,
        login_ip: Option<&str>,
    ) -> DomainResult<User> {
        let account = username.trim();
        let code = activation_code.trim();
        if account.chars().count() < 3 {
            return Err(DomainError::Validation("账号长度至少为 3 位".to_string()));
        }
        if password.len() < 6 {
            return Err(DomainError::Validation("密码长度至少为 6 位".to_string()));
        }
        if self.users.find_by_username(account).await?.is_some() {
            return Err(DomainError::Conflict("该账号已存在，请直接登录".to_string()));
        }
        if code.is_empty() {
            return Err(DomainError::Validation("请输入激活码".to_string()));
        }
        let existing = self
            .licenses
            .find_by_code(code)
            .await?
            .ok_or_else(|| DomainError::NotFound("激活码不存在".to_string()))?;

        match existing.status {
            LicenseStatus::Used => {
                return Err(DomainError::Conflict("该激活码已被使用".to_string()));
            }
            LicenseStatus::Revoked => {
                return Err(DomainError::Validation("该激活码已作废".to_string()));
            }
            LicenseStatus::Unused => {}
        }

        // Atomic conditional claim eliminates TOCTOU double-redemption races.
        let claimed = self
            .licenses
            .claim_unused(code, account)
            .await?
            .ok_or_else(|| DomainError::Conflict("该激活码已被使用或已作废".to_string()))?;

        let days_added: i32 = if claimed.unlimited_duration {
            UNLIMITED_DURATION_DAYS
        } else {
            claimed.duration_days as i32
        };
        let bytes_added: i128 = if claimed.unlimited_traffic {
            LICENSE_UNLIMITED_TRAFFIC_BYTES
        } else {
            (claimed.quota_gb as i128) * GIB
        };
        let now = format_datetime_now();

        let mut devices = Vec::new();
        let mid_opt = device_hash.map(str::trim).filter(|s| !s.is_empty());
        if let Some(mid) = mid_opt {
            let dname = device_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .unwrap_or_else(|| mid.chars().take(12).collect());
            devices.push(UserDeviceRecord {
                device_name: dname,
                login_ip: login_ip.unwrap_or("").trim().to_string(),
                is_actived: false,
                is_banned: false,
                device_hash: mid.to_string(),
                bound_at: now.clone(),
                last_seen_at: now.clone(),
            });
        }

        let user = User {
            username: account.to_string(),
            pw_key: self.hasher.derive_key(account, password),
            role: ROLE_USER.to_string(),
            status: UserStatus::Active,
            unlimited: is_infinite_traffic(bytes_added),
            remaining_bytes: bytes_added,
            days_remaining: days_added,
            expires_at: format_expiry_after_days(days_added),
            speed_limit_override_mbs: None,
            max_device_count: role_max_devices_dto(ROLE_USER),
            bound_device_count: devices.len() as u32,
            unbind_quota: role_unbind_quota(ROLE_USER),
            unbind_remaining: role_unbind_quota(ROLE_USER),
            devices,
            totp_secret: None,
            created_at: now.clone(),
        };
        if let Err(err) = self.users.insert(user.clone()).await {
            let _ = self.licenses.release_claim(&claimed.code, account).await;
            return Err(err);
        }
        if let Some(mid) = mid_opt {
            let _ = self
                .devices
                .upsert(DeviceBinding {
                    username: account.to_string(),
                    machine_id: mid.to_string(),
                    bound: true,
                    last_seen_at: now,
                })
                .await;
        }
        let _ = self
            .audit
            .record(account, "注册账号", account, "使用激活码完成注册")
            .await;
        Ok(user)
    }

    pub async fn refresh(&self, refresh_token: &str) -> DomainResult<TokenPair> {
        let claims = self.tokens.verify(refresh_token, TokenKind::Refresh)?;
        if self.token_store.is_revoked(&claims.jti).await? {
            return Err(DomainError::Unauthorized("刷新令牌已失效".to_string()));
        }
        let user = self
            .users
            .find_by_username(&claims.sub)
            .await?
            .ok_or_else(|| DomainError::Unauthorized("账号不存在".to_string()))?;
        if user.role == ROLE_BANNED || user.status == UserStatus::Disabled {
            return Err(DomainError::UserBanned(
                "该用户已经在该服务器上被封禁，请联系管理员".to_string(),
            ));
        }
        self.token_store.revoke(&claims.jti, claims.exp).await?;
        self.tokens.issue_pair(&user.username, &user.role)
    }

    pub async fn logout(
        &self,
        access_claims: &TokenClaims,
        refresh_token: Option<&str>,
    ) -> DomainResult<()> {
        self.token_store
            .revoke(&access_claims.jti, access_claims.exp)
            .await?;
        if let Some(rt) = refresh_token.filter(|s| !s.trim().is_empty()) {
            if let Ok(r_claims) = self.tokens.verify(rt, TokenKind::Refresh) {
                self.token_store.revoke(&r_claims.jti, r_claims.exp).await?;
            }
        }
        Ok(())
    }

    pub async fn change_password(
        &self,
        username: &str,
        current_password: &str,
        new_password: &str,
        confirm_password: &str,
    ) -> DomainResult<()> {
        if new_password.len() < 8 {
            return Err(DomainError::Validation("新密码长度至少为 8 位".to_string()));
        }
        let has_alpha = new_password.chars().any(|c| c.is_ascii_alphabetic());
        let has_digit = new_password.chars().any(|c| c.is_ascii_digit());
        if !(has_alpha && has_digit) {
            return Err(DomainError::Validation(
                "新密码需同时包含英文字母与数字".to_string(),
            ));
        }
        if !confirm_password.is_empty() && new_password != confirm_password {
            return Err(DomainError::Validation("两次输入的新密码不一致".to_string()));
        }
        if !current_password.is_empty() && new_password == current_password {
            return Err(DomainError::Validation("新密码不能与当前密码相同".to_string()));
        }

        let mut user = self
            .users
            .find_by_username(username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if !current_password.is_empty() {
            let cur_key = self.hasher.derive_key(username, current_password);
            if !self.hasher.verify_key(&user.pw_key, &cur_key) {
                return Err(DomainError::Unauthorized("当前密码不正确".to_string()));
            }
        }

        user.pw_key = self.hasher.derive_key(username, new_password);
        self.users.update(user).await?;
        let _ = self
            .audit
            .record(username, "修改密码", username, "账号密码已更新")
            .await;
        Ok(())
    }

    pub async fn verify_access_token(&self, token: &str) -> DomainResult<TokenClaims> {
        let mut claims = self.tokens.verify(token, TokenKind::Access)?;
        if self.token_store.is_revoked(&claims.jti).await? {
            return Err(DomainError::Unauthorized("访问令牌已注销".to_string()));
        }
        let user = self
            .users
            .find_by_username(&claims.sub)
            .await?
            .ok_or_else(|| DomainError::Unauthorized("用户不存在或已失效".to_string()))?;
        if user.role == ROLE_BANNED || user.status == UserStatus::Disabled {
            return Err(DomainError::UserBanned(
                "该用户已经在该服务器上被封禁，请联系管理员".to_string(),
            ));
        }
        // Always reflect real-time DB role so demotions/promotions take effect immediately.
        claims.role = user.role;
        Ok(claims)
    }
}
