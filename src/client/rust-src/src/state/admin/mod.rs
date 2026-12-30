mod licenses;
mod users;

use crate::models::{is_admin_role, AdminAuditEntry, AdminSnapshot, AdminSystemInfo};
use crate::utils::format_clock_label;

use super::seed::{GIB, MAX_ADMIN_AUDIT_LOGS};
use super::CoreState;

impl CoreState {
    pub(super) fn ensure_admin(&self) -> Result<(), String> {
        if !self.authenticated || !is_admin_role(&self.profile.role) {
            return Err("无权访问管理面板".to_string());
        }
        Ok(())
    }

    pub(super) fn push_audit(&mut self, action: &str, target: &str, detail: &str) {
        self.audit_seq = self.audit_seq.saturating_add(1);
        let entry = AdminAuditEntry {
            id: format!("audit-{}", self.audit_seq),
            time: format_clock_label(),
            operator: self.profile.username.clone(),
            action: action.to_string(),
            target: target.to_string(),
            detail: detail.to_string(),
        };
        if self.admin_audit_logs.len() >= MAX_ADMIN_AUDIT_LOGS {
            self.admin_audit_logs.pop_back();
        }
        self.admin_audit_logs.push_front(entry);
    }

    pub fn admin_snapshot(&self) -> Result<AdminSnapshot, String> {
        self.ensure_admin()?;
        let online_tunnels = self.admin_users.iter().filter(|u| u.online).count() as u32;
        let base_up = 420.5 + online_tunnels as f64 * 128.4;
        let base_down = 1860.2 + online_tunnels as f64 * 540.2;
        Ok(AdminSnapshot {
            operator: self.profile.username.clone(),
            operator_role: self.profile.role.clone(),
            licenses: self.admin_licenses.clone(),
            users: self.admin_users.clone(),
            system: AdminSystemInfo {
                gateway_host: self.connection.server_address.clone(),
                protocol: self.connection.protocol.clone(),
                uptime_text: "14 天 08 小时 22 分".to_string(),
                cpu_usage_pct: 12.4 + (online_tunnels as f64 * 1.8),
                memory_used_mb: 684 + online_tunnels * 18,
                memory_total_mb: 4096,
                online_tunnels,
                peak_tunnels: online_tunnels.max(6),
                total_up_kbps: base_up,
                total_down_kbps: base_down,
                today_up_bytes: (12 * GIB) + self.connection.up_bytes,
                today_down_bytes: (64 * GIB) + self.connection.down_bytes,
            },
            audit_logs: self.admin_audit_logs.iter().cloned().collect(),
        })
    }
}
