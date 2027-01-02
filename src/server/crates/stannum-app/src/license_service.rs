use std::sync::Arc;

use rand::rngs::OsRng;
use rand::Rng;
use stannum_domain::{
    format_datetime_now, format_expiry_after_days, is_admin_role, is_infinite_traffic,
    DomainError, DomainResult, GenerateLicensesSpec, License, LicenseStatus, User, GIB,
    LICENSE_UNLIMITED_TRAFFIC_BYTES, ROLE_SUPER_ADMIN, UNLIMITED_DURATION_DAYS,
};

use crate::audit_service::AuditService;
use crate::ports::{LicenseRepo, TunnelControlPort, UserRepo};

pub struct LicenseService {
    repo: Arc<dyn LicenseRepo>,
    users: Arc<dyn UserRepo>,
    tunnel: Arc<dyn TunnelControlPort>,
    audit: Arc<AuditService>,
}

impl LicenseService {
    pub fn new(
        repo: Arc<dyn LicenseRepo>,
        users: Arc<dyn UserRepo>,
        tunnel: Arc<dyn TunnelControlPort>,
        audit: Arc<AuditService>,
    ) -> Self {
        Self {
            repo,
            users,
            tunnel,
            audit,
        }
    }

    fn next_code(&self) -> String {
        const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let mut rng = OsRng;
        let mut segs = [String::new(), String::new(), String::new()];
        for seg in &mut segs {
            for _ in 0..4 {
                seg.push(CHARS[rng.gen_range(0..CHARS.len())] as char);
            }
        }
        format!("KEY-{}-{}-{}", segs[0], segs[1], segs[2])
    }

    pub async fn list(&self) -> DomainResult<Vec<License>> {
        self.repo.list_all().await
    }

    pub async fn list_by_user(&self, username: &str) -> DomainResult<Vec<License>> {
        self.repo.list_by_user(username).await
    }

    pub async fn generate(
        &self,
        operator: &str,
        spec: GenerateLicensesSpec,
    ) -> DomainResult<Vec<License>> {
        if spec.count == 0 || spec.count > 20 {
            return Err(DomainError::Validation(
                "单次生成数量须在 1 到 20 之间".to_string(),
            ));
        }
        let duration_days = if spec.unlimited_duration {
            UNLIMITED_DURATION_DAYS as u32
        } else {
            spec.duration_days.max(1)
        };
        let quota_gb = if spec.unlimited_traffic {
            0
        } else {
            spec.quota_gb.max(1)
        };
        let created_at = format_datetime_now();

        let mut created = Vec::with_capacity(spec.count as usize);
        for _ in 0..spec.count {
            let mut code = self.next_code();
            while self.repo.find_by_code(&code).await?.is_some() {
                code = self.next_code();
            }
            let lic = License {
                code,
                duration_days,
                quota_gb,
                unlimited_duration: spec.unlimited_duration,
                unlimited_traffic: spec.unlimited_traffic,
                status: LicenseStatus::Unused,
                used_by: None,
                used_at: None,
                revoked_at: None,
                created_at: created_at.clone(),
            };
            self.repo.insert_front(lic.clone()).await?;
            created.push(lic);
        }

        let duration_text = if spec.unlimited_duration {
            "9999年".to_string()
        } else {
            format!("{duration_days} 天")
        };
        let quota_text = if spec.unlimited_traffic {
            "9999 TB".to_string()
        } else {
            format!("{quota_gb} GB")
        };
        let _ = self
            .audit
            .record(
                operator,
                "生成激活码",
                &format!("{} 个激活码", created.len()),
                &format!("{duration_text} / {quota_text}"),
            )
            .await;
        Ok(created)
    }

    pub async fn revoke(&self, operator: &str, code: &str) -> DomainResult<License> {
        let mut lic = self
            .repo
            .find_by_code(code)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该激活码".to_string()))?;
        if lic.status != LicenseStatus::Unused {
            return Err(DomainError::Validation("仅可作废未使用的激活码".to_string()));
        }
        lic.status = LicenseStatus::Revoked;
        lic.revoked_at = Some(format_datetime_now());
        self.repo.update(lic.clone()).await?;
        let _ = self
            .audit
            .record(operator, "作废激活码", code, "状态已置为已作废")
            .await;
        Ok(lic)
    }

    /// Revokes a redeemed activation code from a specific user, subtracting its duration and
    /// traffic quota from the user's balances (negative balances are explicitly permitted).
    pub async fn revoke_from_user(
        &self,
        operator: &str,
        operator_role: &str,
        username: &str,
        code: &str,
    ) -> DomainResult<(User, License)> {
        let mut user = self
            .users
            .find_by_username(username)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该用户".to_string()))?;

        if operator_role != ROLE_SUPER_ADMIN && is_admin_role(&user.role) {
            return Err(DomainError::Forbidden(
                "普通管理员无权撤回管理员的激活码".to_string(),
            ));
        }

        let mut lic = self
            .repo
            .find_by_code(code)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该激活码".to_string()))?;
        if lic.status != LicenseStatus::Used || lic.used_by.as_deref() != Some(username) {
            return Err(DomainError::Validation(
                "该激活码不属于此用户或已撤回".to_string(),
            ));
        }

        let days_delta: i32 = if lic.unlimited_duration {
            UNLIMITED_DURATION_DAYS
        } else {
            lic.duration_days as i32
        };
        let bytes_delta: i128 = if lic.unlimited_traffic {
            LICENSE_UNLIMITED_TRAFFIC_BYTES
        } else {
            (lic.quota_gb as i128) * GIB
        };

        lic.status = LicenseStatus::Revoked;
        lic.revoked_at = Some(format_datetime_now());
        self.repo.update(lic.clone()).await?;

        user.days_remaining = user.days_remaining.saturating_sub(days_delta);
        user.expires_at = format_expiry_after_days(user.days_remaining);
        user.remaining_bytes = user.remaining_bytes.saturating_sub(bytes_delta);
        user.unlimited = is_infinite_traffic(user.remaining_bytes);
        self.users.update(user.clone()).await?;

        if user.days_remaining <= 0 || user.remaining_bytes <= 0 {
            let _ = self.tunnel.kick_user(username, "激活码已撤回，额度不足").await;
        }

        let _ = self
            .audit
            .record(
                operator,
                "撤回激活码",
                username,
                &format!(
                    "{code} (-{}天 / -{}GB)",
                    days_delta,
                    bytes_delta / GIB
                ),
            )
            .await;
        Ok((user, lic))
    }

    pub async fn delete(&self, operator: &str, code: &str) -> DomainResult<()> {
        let lic = self
            .repo
            .find_by_code(code)
            .await?
            .ok_or_else(|| DomainError::NotFound("未找到该激活码".to_string()))?;
        if lic.status == LicenseStatus::Used {
            return Err(DomainError::Validation("已使用的激活码不可删除".to_string()));
        }
        let _ = self.repo.delete_by_code(code).await?;
        let _ = self
            .audit
            .record(operator, "删除激活码", code, "已从列表移除")
            .await;
        Ok(())
    }
}
