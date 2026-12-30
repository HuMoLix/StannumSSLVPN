use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use stannum_domain::{
    format_datetime_now, now_unix_secs, DomainError, DomainResult, GenerateLicensesSpec, License,
    LicenseStatus,
};

use crate::audit_service::AuditService;
use crate::ports::LicenseRepo;

pub struct LicenseService {
    repo: Arc<dyn LicenseRepo>,
    audit: Arc<AuditService>,
    rng: AtomicU64,
}

impl LicenseService {
    pub fn new(repo: Arc<dyn LicenseRepo>, audit: Arc<AuditService>) -> Self {
        Self {
            repo,
            audit,
            rng: AtomicU64::new(now_unix_secs() ^ 0x5EED_CAFE_1234_5678),
        }
    }

    fn next_code(&self) -> String {
        const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let mut seed = self.rng.load(Ordering::Relaxed);
        let mut segs = [String::new(), String::new(), String::new()];
        for seg in &mut segs {
            for _ in 0..4 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seg.push(CHARS[(seed as usize) % CHARS.len()] as char);
            }
        }
        self.rng.store(seed, Ordering::Relaxed);
        format!("KEY-{}-{}-{}", segs[0], segs[1], segs[2])
    }

    pub async fn list(&self) -> DomainResult<Vec<License>> {
        self.repo.list_all().await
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
        let duration_days = spec.duration_days.max(1);
        let quota_gb = spec.quota_gb.max(1);
        let speed_limit_mbps = if spec.speed_limit_enabled {
            Some(spec.speed_limit_mbps.unwrap_or(50).max(1))
        } else {
            None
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
                speed_limit_enabled: spec.speed_limit_enabled,
                speed_limit_mbps,
                status: LicenseStatus::Unused,
                used_by: None,
                created_at: created_at.clone(),
            };
            self.repo.insert_front(lic.clone()).await?;
            created.push(lic);
        }

        let speed_text = speed_limit_mbps
            .map(|m| format!("限速 {m} Mbps"))
            .unwrap_or_else(|| "不限速".to_string());
        let _ = self
            .audit
            .record(
                operator,
                "生成激活码",
                &format!("{} 个激活码", created.len()),
                &format!("{duration_days} 天 / {quota_gb} GB / {speed_text}"),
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
        self.repo.update(lic.clone()).await?;
        let _ = self
            .audit
            .record(operator, "作废激活码", code, "状态已置为已作废")
            .await;
        Ok(lic)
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
