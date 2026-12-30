use crate::models::{AdminLicenseItem, AdminLicenseStatus, AdminSnapshot, GenerateLicensesRequest};
use crate::utils::format_clock_label;

use super::CoreState;

impl CoreState {
    fn gen_license_code(&mut self) -> String {
        const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let mut seg = [String::new(), String::new(), String::new()];
        for s in &mut seg {
            for _ in 0..4 {
                let idx = (self.rng.next_u64() as usize) % CHARS.len();
                s.push(CHARS[idx] as char);
            }
        }
        format!("KEY-{}-{}-{}", seg[0], seg[1], seg[2])
    }

    pub fn admin_generate_licenses(
        &mut self,
        req: GenerateLicensesRequest,
    ) -> Result<AdminSnapshot, String> {
        self.ensure_admin()?;
        if req.count == 0 || req.count > 20 {
            return Err("单次生成数量须在 1 到 20 之间".to_string());
        }
        let duration_days = req.duration_days.max(1);
        let quota_gb = req.quota_gb.max(1);
        let speed_limit_enabled = req.speed_limit_enabled;
        let speed_limit_mbps = if speed_limit_enabled {
            Some(req.speed_limit_mbps.unwrap_or(50).max(1))
        } else {
            None
        };
        let created_at = format_clock_label();
        let mut generated = Vec::with_capacity(req.count as usize);
        for _ in 0..req.count {
            let mut code = self.gen_license_code();
            while self
                .admin_licenses
                .iter()
                .any(|l| l.code.eq_ignore_ascii_case(&code))
            {
                code = self.gen_license_code();
            }
            let item = AdminLicenseItem {
                code: code.clone(),
                duration_days,
                quota_gb,
                speed_limit_enabled,
                speed_limit_mbps,
                status: AdminLicenseStatus::Unused,
                used_by: None,
                created_at: created_at.clone(),
            };
            self.admin_licenses.insert(0, item);
            generated.push(code);
        }
        let speed_text = if let Some(mbps) = speed_limit_mbps {
            format!("限速 {mbps} Mbps")
        } else {
            "不限速".to_string()
        };
        self.push_audit(
            "生成激活码",
            &format!("{} 个激活码", generated.len()),
            &format!("{duration_days} 天 / {quota_gb} GB / {speed_text}"),
        );
        self.push_log(
            "INFO",
            &format!("admin generated {} licenses", generated.len()),
        );
        self.admin_snapshot()
    }

    pub fn admin_revoke_license(&mut self, code: &str) -> Result<AdminSnapshot, String> {
        self.ensure_admin()?;
        let lic = self
            .admin_licenses
            .iter_mut()
            .find(|l| l.code.eq_ignore_ascii_case(code))
            .ok_or_else(|| "未找到该激活码".to_string())?;
        if lic.status != AdminLicenseStatus::Unused {
            return Err("仅可作废未使用的激活码".to_string());
        }
        lic.status = AdminLicenseStatus::Revoked;
        self.push_audit("作废激活码", code, "状态已置为已作废");
        self.admin_snapshot()
    }

    pub fn admin_delete_license(&mut self, code: &str) -> Result<AdminSnapshot, String> {
        self.ensure_admin()?;
        let idx = self
            .admin_licenses
            .iter()
            .position(|l| l.code.eq_ignore_ascii_case(code))
            .ok_or_else(|| "未找到该激活码".to_string())?;
        if self.admin_licenses[idx].status == AdminLicenseStatus::Used {
            return Err("已使用的激活码不可删除".to_string());
        }
        self.admin_licenses.remove(idx);
        self.push_audit("删除激活码", code, "已从列表移除");
        self.admin_snapshot()
    }
}
