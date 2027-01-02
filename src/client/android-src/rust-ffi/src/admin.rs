use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use stannum_core::models::{
    is_admin_role, AdminAuditEntry, AdminUserDevice, BehaviorAuditResponse,
    GenerateLicensesRequest, ResetUserRequest, TrafficAnalytics, ROLE_BANNED,
};
use stannum_core::tunnel::tls_encrypted_request;
use stannum_protocol::{
    ApiStatus, DeletedDto, KickResultDto, TlsVerificationPolicy, UserSummaryDto,
};
use std::collections::HashMap;

use crate::{build_tls_policy, MobileError, StannumMobileClient};

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileAdminLicenseStatus {
    Unused,
    Used,
    Revoked,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAdminLicenseItem {
    pub code: String,
    pub duration_days: u32,
    pub quota_gb: u32,
    pub unlimited_duration: bool,
    pub unlimited_traffic: bool,
    pub status: MobileAdminLicenseStatus,
    pub used_by: Option<String>,
    pub used_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAdminUserDevice {
    pub device_name: String,
    pub login_ip: String,
    pub is_actived: bool,
    pub is_banned: bool,
    pub device_hash: String,
    pub bound_at: String,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAdminUserItem {
    pub username: String,
    pub role: String,
    pub banned: bool,
    pub online: bool,
    pub virtual_ip: String,
    pub expires_at: String,
    pub days_remaining: i32,
    pub remaining_bytes: i64,
    pub unlimited: bool,
    pub speed_limit_mbs: Option<u32>,
    pub speed_limit_override_mbs: Option<u32>,
    pub role_default_speed_mbs: Option<u32>,
    pub unbind_quota: u32,
    pub bound_device_count: u32,
    pub max_device_count: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAdminUserDetail {
    pub user: MobileAdminUserItem,
    pub devices: Vec<MobileAdminUserDevice>,
    pub licenses: Vec<MobileAdminLicenseItem>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAdminSystemInfo {
    pub gateway_host: String,
    pub protocol: String,
    pub uptime_secs: u64,
    pub cpu_usage_pct: f64,
    pub memory_used_mb: u32,
    pub memory_total_mb: u32,
    pub online_tunnels: u32,
    pub peak_tunnels: u32,
    pub total_up_kbps: f64,
    pub total_down_kbps: f64,
    pub today_up_bytes: u64,
    pub today_down_bytes: u64,
    pub dns_servers: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAdminAuditEntry {
    pub id: String,
    pub time: String,
    pub operator: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAdminSnapshot {
    pub operator: String,
    pub operator_role: String,
    pub licenses: Vec<MobileAdminLicenseItem>,
    pub users: Vec<MobileAdminUserItem>,
    pub system: MobileAdminSystemInfo,
    pub audit_logs: Vec<MobileAdminAuditEntry>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileTrafficPoint {
    pub ts_unix: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileClientTrafficShare {
    pub username: String,
    pub machine_id: String,
    pub device_name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub total_bytes: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileTrafficAnalytics {
    pub range: String,
    pub bucket_secs: u64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub points: Vec<MobileTrafficPoint>,
    pub top_clients: Vec<MobileClientTrafficShare>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileBehaviorAuditItem {
    pub id: i64,
    pub ts_unix: u64,
    pub time_text: String,
    pub username: String,
    pub machine_id: String,
    pub device_name: String,
    pub app_name: String,
    pub pid: u32,
    pub protocol: String,
    pub src_ip: String,
    pub dst_ip: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub cpu_pct: f64,
    pub mem_mb: u32,
    pub client_cpu_pct: f64,
    pub client_mem_used_mb: u32,
    pub client_mem_total_mb: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileBehaviorAuditClientSummary {
    pub username: String,
    pub machine_id: String,
    pub device_name: String,
    pub online: bool,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub client_cpu_pct: f64,
    pub client_mem_used_mb: u32,
    pub client_mem_total_mb: u32,
    pub last_seen_unix: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileBehaviorAuditResponse {
    pub range: String,
    pub total_records: u64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub avg_cpu_pct: f64,
    pub avg_mem_mb: u32,
    pub clients: Vec<MobileBehaviorAuditClientSummary>,
    pub records: Vec<MobileBehaviorAuditItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerLicenseDto {
    code: String,
    duration_days: u32,
    quota_gb: u32,
    #[serde(default)]
    unlimited_duration: bool,
    #[serde(default)]
    unlimited_traffic: bool,
    status: String,
    #[serde(default)]
    used_by: Option<String>,
    #[serde(default)]
    used_at: Option<String>,
    #[serde(default)]
    revoked_at: Option<String>,
    #[serde(default)]
    created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerUserDetailDto {
    user: UserSummaryDto,
    #[serde(default)]
    devices: Vec<AdminUserDevice>,
    #[serde(default)]
    licenses: Vec<ServerLicenseDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerSessionDto {
    username: String,
    #[serde(default)]
    virtual_ip: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerGatewayMetricsDto {
    gateway_host: String,
    protocol: String,
    online_tunnels: u32,
    peak_tunnels: u32,
    total_rx_bytes: u64,
    total_tx_bytes: u64,
    #[serde(default)]
    total_up_kbps: f64,
    #[serde(default)]
    total_down_kbps: f64,
    #[serde(default)]
    cpu_usage_pct: f64,
    #[serde(default)]
    memory_used_mb: u64,
    #[serde(default)]
    memory_total_mb: u64,
    uptime_secs: u64,
    #[serde(default)]
    dns_servers: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DnsConfigResponseDto {
    #[allow(dead_code)]
    dns_servers: Vec<String>,
}

fn map_license(l: ServerLicenseDto) -> MobileAdminLicenseItem {
    let status = match l.status.as_str() {
        "used" => MobileAdminLicenseStatus::Used,
        "revoked" => MobileAdminLicenseStatus::Revoked,
        _ => MobileAdminLicenseStatus::Unused,
    };
    MobileAdminLicenseItem {
        code: l.code,
        duration_days: l.duration_days,
        quota_gb: l.quota_gb,
        unlimited_duration: l.unlimited_duration,
        unlimited_traffic: l.unlimited_traffic,
        status,
        used_by: l.used_by,
        used_at: l.used_at,
        revoked_at: l.revoked_at,
        created_at: l.created_at,
    }
}

fn map_user(u: UserSummaryDto, vip: Option<String>) -> MobileAdminUserItem {
    MobileAdminUserItem {
        username: u.username,
        banned: u.role == ROLE_BANNED,
        role: u.role,
        online: vip.is_some(),
        virtual_ip: vip.unwrap_or_default(),
        expires_at: u.expires_at,
        days_remaining: u.days_remaining,
        remaining_bytes: u
            .remaining_bytes
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64,
        unlimited: u.unlimited,
        speed_limit_mbs: u.speed_limit_mbs,
        speed_limit_override_mbs: u.speed_limit_override_mbs,
        role_default_speed_mbs: u.role_default_speed_mbs,
        unbind_quota: u.unbind_quota,
        bound_device_count: u.bound_device_count,
        max_device_count: u.max_device_count,
    }
}

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

pub(crate) struct AuthedApiContext {
    pub server: String,
    pub token: String,
    pub api_enc_pubkey: [u8; 32],
    pub clock_skew_ms: i64,
    pub tls_policy: TlsVerificationPolicy,
    pub machine_id: String,
}

impl StannumMobileClient {
    pub(crate) fn authed_api_context(&self) -> Result<AuthedApiContext, MobileError> {
        let (server, token, api_enc_pubkey, clock_skew_ms) = {
            let sess = self.session.lock().map_err(|_| MobileError::StateError {
                detail: "会话锁不可用".to_string(),
            })?;
            let server = sess
                .server_addr
                .clone()
                .ok_or_else(|| MobileError::AuthFailed {
                    detail: "请先登录服务器".to_string(),
                })?;
            let token = sess
                .access_token
                .clone()
                .ok_or_else(|| MobileError::AuthFailed {
                    detail: "请先登录服务器".to_string(),
                })?;
            let pk = sess.api_enc_pubkey.ok_or_else(|| MobileError::AuthFailed {
                detail: "缺少服务端加密公钥，请重新登录".to_string(),
            })?;
            (server, token, pk, sess.clock_skew_ms)
        };
        let (tls_policy, machine_id) = {
            let core = self.lock_core()?;
            (
                build_tls_policy(&core, &server)?,
                core.device.machine_id.clone(),
            )
        };
        Ok(AuthedApiContext {
            server,
            token,
            api_enc_pubkey,
            clock_skew_ms,
            tls_policy,
            machine_id,
        })
    }

    pub(crate) fn api_get_required<Resp: DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<Resp, MobileError> {
        let mut ctx = self.authed_api_context()?;
        let (mut status, mut env) = self
            .rt
            .block_on(tls_encrypted_request::<Resp>(
                &ctx.server,
                &ctx.tls_policy,
                "GET",
                path,
                stannum_core::build_info::APP_VERSION_TAG,
                &ctx.machine_id,
                ctx.clock_skew_ms,
                &ctx.api_enc_pubkey,
                Some(&ctx.token),
                b"",
            ))
            .map_err(|e| MobileError::ServerInvalid { detail: e })?;
        if status == 401 {
            if let Ok(new_token) = self.try_refresh_access_token() {
                ctx.token = new_token;
                let retry = self
                    .rt
                    .block_on(tls_encrypted_request::<Resp>(
                        &ctx.server,
                        &ctx.tls_policy,
                        "GET",
                        path,
                        stannum_core::build_info::APP_VERSION_TAG,
                        &ctx.machine_id,
                        ctx.clock_skew_ms,
                        &ctx.api_enc_pubkey,
                        Some(&ctx.token),
                        b"",
                    ))
                    .map_err(|e| MobileError::ServerInvalid { detail: e })?;
                status = retry.0;
                env = retry.1;
            }
        }
        if status < 200 || status >= 300 || env.status != ApiStatus::Success {
            let detail = env
                .message
                .unwrap_or_else(|| format!("请求失败（HTTP {status}）"));
            return Err(if status == 401 || status == 403 {
                MobileError::AuthFailed { detail }
            } else {
                MobileError::ServerInvalid { detail }
            });
        }
        env.data.ok_or_else(|| MobileError::ServerInvalid {
            detail: "服务端响应缺少 data 字段".to_string(),
        })
    }

    pub(crate) fn api_write_required<Req: Serialize, Resp: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<&Req>,
    ) -> Result<Resp, MobileError> {
        let mut ctx = self.authed_api_context()?;
        let plain = match body {
            Some(b) => serde_json::to_vec(b).map_err(|e| MobileError::InvalidInput {
                detail: e.to_string(),
            })?,
            None => Vec::new(),
        };
        let (mut status, mut env) = self
            .rt
            .block_on(tls_encrypted_request::<Resp>(
                &ctx.server,
                &ctx.tls_policy,
                method,
                path,
                stannum_core::build_info::APP_VERSION_TAG,
                &ctx.machine_id,
                ctx.clock_skew_ms,
                &ctx.api_enc_pubkey,
                Some(&ctx.token),
                &plain,
            ))
            .map_err(|e| MobileError::ServerInvalid { detail: e })?;
        if status == 401 {
            if let Ok(new_token) = self.try_refresh_access_token() {
                ctx.token = new_token;
                let retry = self
                    .rt
                    .block_on(tls_encrypted_request::<Resp>(
                        &ctx.server,
                        &ctx.tls_policy,
                        method,
                        path,
                        stannum_core::build_info::APP_VERSION_TAG,
                        &ctx.machine_id,
                        ctx.clock_skew_ms,
                        &ctx.api_enc_pubkey,
                        Some(&ctx.token),
                        &plain,
                    ))
                    .map_err(|e| MobileError::ServerInvalid { detail: e })?;
                status = retry.0;
                env = retry.1;
            }
        }
        if status < 200 || status >= 300 || env.status != ApiStatus::Success {
            let detail = env
                .message
                .unwrap_or_else(|| format!("操作失败（HTTP {status}）"));
            return Err(if status == 401 || status == 403 {
                MobileError::AuthFailed { detail }
            } else {
                MobileError::ServerInvalid { detail }
            });
        }
        env.data.ok_or_else(|| MobileError::ServerInvalid {
            detail: "服务端响应缺少 data 字段".to_string(),
        })
    }

    pub(crate) fn fetch_admin_snapshot_impl(&self) -> Result<MobileAdminSnapshot, MobileError> {
        let (operator, operator_role) = {
            let core = self.lock_core()?;
            if !core.authenticated || !is_admin_role(&core.profile.role) {
                return Err(MobileError::AuthFailed {
                    detail: "当前账号无管理面板权限".to_string(),
                });
            }
            (core.profile.username.clone(), core.profile.role.clone())
        };

        let licenses_raw: Vec<ServerLicenseDto> = self.api_get_required("/api/v1/admin/licenses")?;
        let users_raw: Vec<UserSummaryDto> = self.api_get_required("/api/v1/admin/users")?;
        let sessions_raw: Vec<ServerSessionDto> = self.api_get_required("/api/v1/admin/sessions")?;
        let metrics: ServerGatewayMetricsDto =
            self.api_get_required("/api/v1/admin/gateways/metrics")?;
        let audit_logs: Vec<AdminAuditEntry> =
            self.api_get_required("/api/v1/admin/audit-logs?limit=100")?;

        let mut online_map: HashMap<String, String> = HashMap::new();
        for s in sessions_raw {
            online_map.insert(s.username, s.virtual_ip);
        }

        Ok(MobileAdminSnapshot {
            operator,
            operator_role,
            licenses: licenses_raw.into_iter().map(map_license).collect(),
            users: users_raw
                .into_iter()
                .map(|u| {
                    let vip = online_map.get(&u.username).cloned();
                    map_user(u, vip)
                })
                .collect(),
            system: MobileAdminSystemInfo {
                gateway_host: metrics.gateway_host,
                protocol: metrics.protocol,
                uptime_secs: metrics.uptime_secs,
                cpu_usage_pct: metrics.cpu_usage_pct,
                memory_used_mb: metrics.memory_used_mb.min(u32::MAX as u64) as u32,
                memory_total_mb: metrics.memory_total_mb.min(u32::MAX as u64) as u32,
                online_tunnels: metrics.online_tunnels,
                peak_tunnels: metrics.peak_tunnels,
                total_up_kbps: metrics.total_up_kbps,
                total_down_kbps: metrics.total_down_kbps,
                today_up_bytes: metrics.total_rx_bytes,
                today_down_bytes: metrics.total_tx_bytes,
                dns_servers: metrics.dns_servers,
            },
            audit_logs: audit_logs
                .into_iter()
                .map(|a| MobileAdminAuditEntry {
                    id: a.id,
                    time: a.time,
                    operator: a.operator,
                    action: a.action,
                    target: a.target,
                    detail: a.detail,
                })
                .collect(),
        })
    }

    pub(crate) fn admin_generate_licenses_impl(
        &self,
        count: u32,
        duration_days: u32,
        quota_gb: u32,
        unlimited_duration: bool,
        unlimited_traffic: bool,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let req = GenerateLicensesRequest {
            count,
            duration_days,
            quota_gb,
            unlimited_duration,
            unlimited_traffic,
        };
        let _: Vec<ServerLicenseDto> =
            self.api_write_required("POST", "/api/v1/admin/licenses", Some(&req))?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_revoke_license_impl(
        &self,
        code: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/licenses/{code}/revoke");
        let _: ServerLicenseDto =
            self.api_write_required::<serde_json::Value, ServerLicenseDto>("POST", &path, None)?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_delete_license_impl(
        &self,
        code: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/licenses/{code}");
        let _: DeletedDto =
            self.api_write_required::<serde_json::Value, DeletedDto>("DELETE", &path, None)?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_edit_user_impl(
        &self,
        username: String,
        role: String,
        days_remaining: Option<i32>,
        new_password: Option<String>,
        speed_limit_override_mbs: Option<i32>,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/users/{username}");
        let body = serde_json::json!({
            "newPassword": new_password,
            "daysRemaining": days_remaining,
            "role": role,
            "speedLimitOverrideMbs": speed_limit_override_mbs,
        });
        let _: UserSummaryDto = self.api_write_required("PUT", &path, Some(&body))?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_get_user_detail_impl(
        &self,
        username: String,
    ) -> Result<MobileAdminUserDetail, MobileError> {
        let path = format!("/api/v1/admin/users/{username}/detail");
        let detail: ServerUserDetailDto = self.api_get_required(&path)?;
        let vip = detail.devices.iter().any(|d| d.is_actived).then(String::new);
        Ok(MobileAdminUserDetail {
            user: map_user(detail.user, vip),
            devices: detail
                .devices
                .into_iter()
                .map(|d| MobileAdminUserDevice {
                    device_name: d.device_name,
                    login_ip: d.login_ip,
                    is_actived: d.is_actived,
                    is_banned: d.is_banned,
                    device_hash: d.device_hash,
                    bound_at: d.bound_at,
                    last_seen_at: d.last_seen_at,
                })
                .collect(),
            licenses: detail.licenses.into_iter().map(map_license).collect(),
        })
    }

    pub(crate) fn admin_revoke_user_license_impl(
        &self,
        username: String,
        code: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/users/{username}/licenses/{code}/revoke");
        let _: serde_json::Value = self
            .api_write_required::<serde_json::Value, serde_json::Value>("POST", &path, None)?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_reset_user_impl(
        &self,
        username: String,
        reset_traffic: bool,
        reset_duration: bool,
        reset_devices: bool,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/users/{username}/reset");
        let req = ResetUserRequest {
            reset_traffic,
            reset_duration,
            reset_devices,
        };
        let _: UserSummaryDto = self.api_write_required("POST", &path, Some(&req))?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_toggle_user_device_ban_impl(
        &self,
        username: String,
        device_hash: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/users/{username}/devices/{device_hash}/toggle-ban");
        let _: UserSummaryDto =
            self.api_write_required::<serde_json::Value, UserSummaryDto>("POST", &path, None)?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_remove_user_device_impl(
        &self,
        username: String,
        device_hash: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/users/{username}/devices/{device_hash}");
        let _: UserSummaryDto =
            self.api_write_required::<serde_json::Value, UserSummaryDto>("DELETE", &path, None)?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_toggle_user_status_impl(
        &self,
        username: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/users/{username}/toggle-status");
        let _: UserSummaryDto =
            self.api_write_required::<serde_json::Value, UserSummaryDto>("POST", &path, None)?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_kick_user_impl(
        &self,
        username: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let path = format!("/api/v1/admin/users/{username}/kick");
        let _: KickResultDto =
            self.api_write_required::<serde_json::Value, KickResultDto>("POST", &path, None)?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_update_dns_impl(
        &self,
        dns_servers: Vec<String>,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        let body = serde_json::json!({ "dnsServers": dns_servers });
        let _: DnsConfigResponseDto =
            self.api_write_required("PUT", "/api/v1/admin/gateways/dns", Some(&body))?;
        self.fetch_admin_snapshot_impl()
    }

    pub(crate) fn admin_get_traffic_analytics_impl(
        &self,
        range: String,
    ) -> Result<MobileTrafficAnalytics, MobileError> {
        let safe_range = match range.trim() {
            "1m" | "15m" | "1h" | "24h" | "7d" | "30d" | "1y" => range.trim(),
            _ => "1h",
        };
        let path = format!("/api/v1/admin/gateways/traffic?range={safe_range}");
        let raw: TrafficAnalytics = self.api_get_required(&path)?;
        Ok(MobileTrafficAnalytics {
            range: raw.range,
            bucket_secs: raw.bucket_secs,
            total_rx_bytes: raw.total_rx_bytes,
            total_tx_bytes: raw.total_tx_bytes,
            points: raw
                .points
                .into_iter()
                .map(|p| MobileTrafficPoint {
                    ts_unix: p.ts_unix,
                    rx_bytes: p.rx_bytes,
                    tx_bytes: p.tx_bytes,
                })
                .collect(),
            top_clients: raw
                .top_clients
                .into_iter()
                .map(|c| MobileClientTrafficShare {
                    username: c.username,
                    machine_id: c.machine_id,
                    device_name: c.device_name,
                    rx_bytes: c.rx_bytes,
                    tx_bytes: c.tx_bytes,
                    total_bytes: c.total_bytes,
                    share_pct: c.share_pct,
                })
                .collect(),
        })
    }

    pub(crate) fn admin_get_behavior_audit_impl(
        &self,
        username: Option<String>,
        range: String,
        query: Option<String>,
        limit: u32,
    ) -> Result<MobileBehaviorAuditResponse, MobileError> {
        let safe_range = match range.trim() {
            "5m" | "1h" | "24h" | "7d" | "30d" => range.trim(),
            _ => "1h",
        };
        let safe_limit = limit.clamp(1, 500);
        let mut params = vec![format!("range={safe_range}"), format!("limit={safe_limit}")];
        if let Some(u) = username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all")
        {
            params.push(format!("username={}", encode_query_component(u)));
        }
        if let Some(q) = query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            params.push(format!("q={}", encode_query_component(q)));
        }
        let path = format!("/api/v1/admin/audit-logs/behavior?{}", params.join("&"));
        let raw: BehaviorAuditResponse = self.api_get_required(&path)?;
        Ok(MobileBehaviorAuditResponse {
            range: raw.range,
            total_records: raw.total_records,
            total_rx_bytes: raw.total_rx_bytes,
            total_tx_bytes: raw.total_tx_bytes,
            avg_cpu_pct: raw.avg_cpu_pct,
            avg_mem_mb: raw.avg_mem_mb,
            clients: raw
                .clients
                .into_iter()
                .map(|c| MobileBehaviorAuditClientSummary {
                    username: c.username,
                    machine_id: c.machine_id,
                    device_name: c.device_name,
                    online: c.online,
                    total_rx_bytes: c.total_rx_bytes,
                    total_tx_bytes: c.total_tx_bytes,
                    client_cpu_pct: c.client_cpu_pct,
                    client_mem_used_mb: c.client_mem_used_mb,
                    client_mem_total_mb: c.client_mem_total_mb,
                    last_seen_unix: c.last_seen_unix,
                })
                .collect(),
            records: raw
                .records
                .into_iter()
                .map(|r| MobileBehaviorAuditItem {
                    id: r.id,
                    ts_unix: r.ts_unix,
                    time_text: r.time_text,
                    username: r.username,
                    machine_id: r.machine_id,
                    device_name: r.device_name,
                    app_name: r.app_name,
                    pid: r.pid,
                    protocol: r.protocol,
                    src_ip: r.src_ip,
                    dst_ip: r.dst_ip,
                    rx_bytes: r.rx_bytes,
                    tx_bytes: r.tx_bytes,
                    cpu_pct: r.cpu_pct,
                    mem_mb: r.mem_mb,
                    client_cpu_pct: r.client_cpu_pct,
                    client_mem_used_mb: r.client_mem_used_mb,
                    client_mem_total_mb: r.client_mem_total_mb,
                })
                .collect(),
        })
    }
}
