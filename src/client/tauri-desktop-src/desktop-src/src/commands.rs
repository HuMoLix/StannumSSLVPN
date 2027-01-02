use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::atomic::Ordering as AtomicOrdering;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use stannum_core::build_info::APP_VERSION_TAG;
use stannum_core::models::{
    is_admin_role, AdminAuditEntry, AdminLicenseItem, AdminLicenseStatus, AdminSnapshot,
    AdminSystemInfo, AdminUserDetail, AdminUserDevice, AdminUserItem, AdminUserStatus,
    AppSettings, AppSnapshot, BehaviorAuditResponse, ChangePasswordRequest, CloseAction,
    ConnectionStatus, EditUserRequest, ExportLogResult, GenerateLicensesRequest,
    LicenseKeyRecord, LoginRequest, RegisterRequest, ResetUserRequest, TrafficAnalytics,
    ROLE_BANNED,
};
use stannum_core::session_store::{
    self, CachedProfileSnapshot, PersistedLoginMeta, PersistedSession,
};
use stannum_core::state::{AppState, CoreState};
use stannum_core::tunnel::{
    authenticate_remote, fetch_server_certificate, is_untrusted_cert_error, probe_server_hi,
    tls_encrypted_post_json, tls_encrypted_request,
};
use stannum_core::version::compare_versions;
use stannum_protocol::{
    derive_password_key, encode_hex, normalize_server_address, ApiStatus, ChangePasswordBody,
    DeletedDto, KickResultDto, LoginBody, LoginResponseDto, LogoutBody, RefreshBody,
    RegisterBody, UnbindResultDto, UserSummaryDto,
};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Size, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::autostart;
use crate::avatar;
use crate::credentials;
use crate::i18n::AppLocale;
use crate::tunnel_runtime::{self, RemoteCredentials, TunnelRuntime};
use crate::updater::{self, UpdaterCheckResult, UpdaterState};

pub const LOGIN_WIDTH: f64 = 800.0;
pub const LOGIN_HEIGHT: f64 = 600.0;
pub const MAIN_WIDTH: f64 = 800.0;
pub const MAIN_HEIGHT: f64 = 600.0;
const MIN_LOGIN_STAGE_DURATION: Duration = Duration::from_secs(1);

fn resize_and_center(app: &AppHandle, width: f64, height: f64) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_size(Size::Logical(LogicalSize::new(width, height)));
        let _ = window.center();
        crate::apply_windows_rounded_corners(&window);
    }
}

fn lock_state<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, CoreState>, String> {
    state
        .inner
        .lock()
        .map_err(|_| "Backend state lock unavailable".to_string())
}

async fn ensure_min_stage_duration(started: Instant) {
    let elapsed = started.elapsed();
    if elapsed < MIN_LOGIN_STAGE_DURATION {
        tokio::time::sleep(MIN_LOGIN_STAGE_DURATION - elapsed).await;
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerProfileView {
    #[serde(default)]
    role: String,
    #[serde(default)]
    unlimited_access: bool,
    #[serde(default)]
    remaining_bytes: i128,
    #[serde(default)]
    speed_limit_mbs: Option<u32>,
    #[serde(default)]
    activated_at: String,
    #[serde(default)]
    license_key_masked: String,
    #[serde(default)]
    expires_at: String,
    #[serde(default)]
    days_remaining: i32,
    #[serde(default)]
    bound_device_count: u32,
    #[serde(default)]
    max_device_count: u32,
    #[serde(default)]
    unbind_quota: u32,
    #[serde(default)]
    unbind_remaining: u32,
    #[serde(default)]
    license_history: Vec<LicenseKeyRecord>,
}

impl ServerProfileView {
    fn to_cached_profile(&self) -> CachedProfileSnapshot {
        CachedProfileSnapshot {
            role: self.role.clone(),
            unlimited_access: self.unlimited_access,
            remaining_bytes: self.remaining_bytes,
            speed_limit_mbs: self.speed_limit_mbs,
            activated_at: self.activated_at.clone(),
            license_key_masked: self.license_key_masked.clone(),
            expires_at: self.expires_at.clone(),
            days_remaining: self.days_remaining,
            bound_device_count: self.bound_device_count,
            max_device_count: self.max_device_count,
            unbind_quota: self.unbind_quota,
            unbind_remaining: self.unbind_remaining,
            license_history: self.license_history.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefreshTokenResponse {
    access_token: String,
    refresh_token: String,
    #[serde(default)]
    #[allow(dead_code)]
    expires_in_secs: u64,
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

fn map_license_dto(l: ServerLicenseDto) -> AdminLicenseItem {
    AdminLicenseItem {
        code: l.code,
        duration_days: l.duration_days,
        quota_gb: l.quota_gb,
        unlimited_duration: l.unlimited_duration,
        unlimited_traffic: l.unlimited_traffic,
        status: match l.status.as_str() {
            "used" => AdminLicenseStatus::Used,
            "revoked" => AdminLicenseStatus::Revoked,
            _ => AdminLicenseStatus::Unused,
        },
        used_by: l.used_by,
        used_at: l.used_at,
        revoked_at: l.revoked_at,
        created_at: l.created_at,
    }
}

fn map_user_dto(u: UserSummaryDto, vip: Option<String>) -> AdminUserItem {
    let online = vip.is_some();
    AdminUserItem {
        username: u.username,
        status: if u.role == ROLE_BANNED {
            AdminUserStatus::Disabled
        } else {
            AdminUserStatus::Active
        },
        role: u.role,
        online,
        virtual_ip: vip.unwrap_or_default(),
        expires_at: u.expires_at,
        days_remaining: u.days_remaining,
        remaining_bytes: u.remaining_bytes,
        unlimited: u.unlimited,
        speed_limit_mbs: u.speed_limit_mbs,
        speed_limit_override_mbs: u.speed_limit_override_mbs,
        role_default_speed_mbs: u.role_default_speed_mbs,
        unbind_quota: u.unbind_quota,
        bound_device_count: u.bound_device_count,
        max_device_count: u.max_device_count,
    }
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerCertChallengeDto {
    pub mode: String,
    pub server: String,
    pub server_name: String,
    pub subject: String,
    pub issuer: String,
    pub not_before: String,
    pub not_after: String,
    pub sans: Vec<String>,
    pub cert_sha256: String,
    pub spki_sha256: String,
    pub fingerprint_display: String,
}

fn is_tls_security_mismatch(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    lower.contains("pin mismatch")
        || lower.contains("certificate")
        || lower.contains("unknown issuer")
        || lower.contains("signature")
        || lower.contains("tamper")
        || detail.contains("安全校验失败")
}

const CERT_TRUST_REQUIRED_SENTINEL: &str = "__CERT_TRUST_REQUIRED__";

async fn try_refresh_access_token(
    app: &AppHandle,
    state: &State<'_, AppState>,
    tunnel_rt: &State<'_, TunnelRuntime>,
) -> Result<String, String> {
    let ctx = tunnel_rt
        .api_context()
        .await
        .ok_or_else(|| "登录已过期，请重新登录".to_string())?;
    let refresh_token = ctx
        .refresh_token
        .clone()
        .ok_or_else(|| "登录已过期，请重新登录".to_string())?;
    let (tls_policy, fp) = {
        let core = lock_state(state)?;
        (
            tunnel_runtime::build_tls_policy_for_server(app, &core, &ctx.server)?,
            core.device.machine_id.clone(),
        )
    };
    let (status, env) = tls_encrypted_post_json::<RefreshBody, RefreshTokenResponse>(
        &ctx.server,
        &tls_policy,
        "/api/v1/auth/refresh",
        APP_VERSION_TAG,
        &fp,
        ctx.clock_offset_ms,
        &ctx.api_enc_pubkey,
        None,
        &RefreshBody { refresh_token },
    )
    .await?;
    if status != 200 || env.status != ApiStatus::Success {
        if status == 401 || status == 403 {
            session_store::clear_session(&stannum_core::paths::data_dir());
        }
        return Err(env
            .message
            .unwrap_or_else(|| "登录已过期，请重新登录".to_string()));
    }
    let pair = env
        .data
        .ok_or_else(|| "服务端未返回刷新令牌".to_string())?;
    tunnel_rt
        .set_tokens(pair.access_token.clone(), pair.refresh_token.clone())
        .await;
    let data_dir = stannum_core::paths::data_dir();
    if let Some(mut sess) = session_store::load_session(&data_dir, &fp) {
        sess.access_token = pair.access_token.clone();
        sess.refresh_token = pair.refresh_token;
        let _ = session_store::save_session(&data_dir, &fp, &sess);
    }
    Ok(pair.access_token)
}

async fn api_get_required<Resp: serde::de::DeserializeOwned>(
    app: &AppHandle,
    state: &State<'_, AppState>,
    tunnel_rt: &State<'_, TunnelRuntime>,
    path: &str,
) -> Result<Resp, String> {
    let loc = AppLocale::from_app(app);
    let ctx = tunnel_rt
        .api_context()
        .await
        .ok_or_else(|| loc.err_not_connected().to_string())?;
    let (tls_policy, fp) = {
        let core = lock_state(state)?;
        (
            tunnel_runtime::build_tls_policy_for_server(app, &core, &ctx.server)?,
            core.device.machine_id.clone(),
        )
    };
    let (mut status, mut env) = tls_encrypted_request::<Resp>(
        &ctx.server,
        &tls_policy,
        "GET",
        path,
        APP_VERSION_TAG,
        &fp,
        ctx.clock_offset_ms,
        &ctx.api_enc_pubkey,
        ctx.access_token.as_deref(),
        b"",
    )
    .await?;
    if status == 401 {
        let new_access = try_refresh_access_token(app, state, tunnel_rt).await?;
        let retry = tls_encrypted_request::<Resp>(
            &ctx.server,
            &tls_policy,
            "GET",
            path,
            APP_VERSION_TAG,
            &fp,
            ctx.clock_offset_ms,
            &ctx.api_enc_pubkey,
            Some(new_access.as_str()),
            b"",
        )
        .await?;
        status = retry.0;
        env = retry.1;
    }
    if status < 200 || status >= 300 || env.status != ApiStatus::Success {
        return Err(env
            .message
            .unwrap_or_else(|| loc.err_request_failed(status)));
    }
    env.data.ok_or_else(|| loc.err_missing_data().to_string())
}

async fn api_write_required<Req: serde::Serialize, Resp: serde::de::DeserializeOwned>(
    app: &AppHandle,
    state: &State<'_, AppState>,
    tunnel_rt: &State<'_, TunnelRuntime>,
    method: &str,
    path: &str,
    body: Option<&Req>,
) -> Result<Resp, String> {
    let loc = AppLocale::from_app(app);
    let ctx = tunnel_rt
        .api_context()
        .await
        .ok_or_else(|| loc.err_not_connected().to_string())?;
    let (tls_policy, fp) = {
        let core = lock_state(state)?;
        (
            tunnel_runtime::build_tls_policy_for_server(app, &core, &ctx.server)?,
            core.device.machine_id.clone(),
        )
    };
    let plain = match body {
        Some(b) => serde_json::to_vec(b).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };
    let (mut status, mut env) = tls_encrypted_request::<Resp>(
        &ctx.server,
        &tls_policy,
        method,
        path,
        APP_VERSION_TAG,
        &fp,
        ctx.clock_offset_ms,
        &ctx.api_enc_pubkey,
        ctx.access_token.as_deref(),
        &plain,
    )
    .await?;
    if status == 401 {
        let new_access = try_refresh_access_token(app, state, tunnel_rt).await?;
        let retry = tls_encrypted_request::<Resp>(
            &ctx.server,
            &tls_policy,
            method,
            path,
            APP_VERSION_TAG,
            &fp,
            ctx.clock_offset_ms,
            &ctx.api_enc_pubkey,
            Some(new_access.as_str()),
            &plain,
        )
        .await?;
        status = retry.0;
        env = retry.1;
    }
    if status < 200 || status >= 300 || env.status != ApiStatus::Success {
        return Err(env
            .message
            .unwrap_or_else(|| loc.err_operation_failed(status)));
    }
    env.data.ok_or_else(|| loc.err_missing_data().to_string())
}

async fn fetch_admin_snapshot_remote(
    app: &AppHandle,
    state: &State<'_, AppState>,
    tunnel_rt: &State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let loc = AppLocale::from_app(app);
    let (operator, operator_role) = {
        let core = lock_state(state)?;
        if !core.authenticated || !is_admin_role(&core.profile.role) {
            return Err(loc.err_no_admin_access().to_string());
        }
        (core.profile.username.clone(), core.profile.role.clone())
    };

    let licenses_raw: Vec<ServerLicenseDto> =
        api_get_required(app, state, tunnel_rt, "/api/v1/admin/licenses").await?;
    let users_raw: Vec<UserSummaryDto> =
        api_get_required(app, state, tunnel_rt, "/api/v1/admin/users").await?;
    let sessions_raw: Vec<ServerSessionDto> =
        api_get_required(app, state, tunnel_rt, "/api/v1/admin/sessions").await?;
    let metrics: ServerGatewayMetricsDto =
        api_get_required(app, state, tunnel_rt, "/api/v1/admin/gateways/metrics").await?;
    let audit_logs: Vec<AdminAuditEntry> =
        api_get_required(app, state, tunnel_rt, "/api/v1/admin/audit-logs?limit=100").await?;

    let mut online_map: HashMap<String, String> = HashMap::new();
    for s in sessions_raw {
        online_map.insert(s.username, s.virtual_ip);
    }

    let licenses = licenses_raw.into_iter().map(map_license_dto).collect();

    let users = users_raw
        .into_iter()
        .map(|u| {
            let vip = online_map.get(&u.username).cloned();
            map_user_dto(u, vip)
        })
        .collect();

    Ok(AdminSnapshot {
        operator,
        operator_role,
        licenses,
        users,
        system: AdminSystemInfo {
            gateway_host: metrics.gateway_host,
            protocol: metrics.protocol,
            uptime_text: loc.format_uptime(metrics.uptime_secs),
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
        audit_logs,
    })
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    Ok(lock_state(&state)?.snapshot())
}

#[tauri::command]
pub async fn login(
    app: AppHandle,
    req: LoginRequest,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let loc = AppLocale::from_app(&app);
    let raw_server = req.server.trim().to_string();
    let account = req.account.trim().to_string();
    if raw_server.is_empty() {
        return Err(loc.err_enter_server().to_string());
    }
    if account.is_empty() {
        return Err(loc.err_enter_account().to_string());
    }
    if req.password.is_empty() {
        return Err(loc.err_enter_password().to_string());
    }
    if !req.agreed_terms {
        return Err(loc.err_agree_terms().to_string());
    }

    let pw_key = derive_password_key(&account, &req.password);
    let server = normalize_server_address(&raw_server);
    let (machine_id, tls_verify, already_trusted, tls_policy, dial_cfg) = {
        let core = lock_state(&state)?;
        let trusted = core.has_trusted_cert_for_server(&server)?;
        let creds = RemoteCredentials {
            server: server.clone(),
            username: account.clone(),
            pw_key,
            machine_id: core.device.machine_id.clone(),
        };
        let policy = tunnel_runtime::build_tls_policy_for_server(&app, &core, &server)?;
        let cfg = tunnel_runtime::make_dial_config(&app, &core, &creds)?;
        (
            core.device.machine_id.clone(),
            core.settings.tls_verify,
            trusted,
            policy,
            cfg,
        )
    };
    let mut req = req;
    req.server = server.clone();

    // Stage 1: Validate target server via strict TLS 1.3 `/api/hi` (>= 1s display duration).
    let _ = app.emit("login://stage", loc.login_stage_checking_server());
    let t1 = Instant::now();
    let probe = match probe_server_hi(&server, &tls_policy, APP_VERSION_TAG, &machine_id).await {
        Ok(outcome) => outcome,
        Err(detail) => {
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("ERROR", &detail);
            }
            if tls_verify && already_trusted && is_tls_security_mismatch(&detail) {
                ensure_min_stage_duration(t1).await;
                return Err(loc.err_server_cert_mismatch().to_string());
            }
            if tls_verify && !already_trusted && is_untrusted_cert_error(&detail) {
                match fetch_server_certificate(&server, APP_VERSION_TAG, &machine_id).await {
                    Ok(inspected) => {
                        let challenge = ServerCertChallengeDto {
                            mode: "login".to_string(),
                            server: inspected.server.clone(),
                            server_name: inspected.server_name.clone(),
                            subject: inspected.subject.clone(),
                            issuer: inspected.issuer.clone(),
                            not_before: inspected.not_before.clone(),
                            not_after: inspected.not_after.clone(),
                            sans: inspected.sans.clone(),
                            cert_sha256: inspected.cert_sha256.clone(),
                            spki_sha256: inspected.spki_sha256.clone(),
                            fingerprint_display: inspected.fingerprint_display.clone(),
                        };
                        tunnel_rt.set_pending_cert(inspected).await;
                        let _ = app.emit("server://cert-trust-required", &challenge);
                        return Err(CERT_TRUST_REQUIRED_SENTINEL.to_string());
                    }
                    Err(probe_err) => {
                        if let Ok(mut core) = lock_state(&state) {
                            core.push_log("ERROR", &probe_err);
                        }
                    }
                }
            }
            ensure_min_stage_duration(t1).await;
            return Err(loc.err_invalid_server().to_string());
        }
    };

    tunnel_rt
        .set_server_probe_cache(server.clone(), probe.clock_skew_ms, probe.api_enc_pubkey)
        .await;

    if let Ok(mut core) = lock_state(&state) {
        core.push_log(
            "INFO",
            &format!(
                "GET {server} /api/hi ok server_version={} required={} force_update={} skew_ms={}",
                probe.hi.server_version,
                probe.required_client_version,
                probe.force_update,
                probe.clock_skew_ms
            ),
        );
    }

    let version_mismatch = if probe.force_update {
        true
    } else if !probe.required_client_version.trim().is_empty() {
        compare_versions(APP_VERSION_TAG, &probe.required_client_version)
            != Some(Ordering::Equal)
            && !tunnel_rt
                .is_server_compatible(&server, &probe.hi.server_version)
                .await
    } else {
        false
    };

    if version_mismatch {
        let msg = loc.err_client_outdated().to_string();
        let reason_str = probe.force_update_reason.map(|r| r.as_str());
        if let Ok(mut core) = lock_state(&state) {
            core.push_log(
                "WARN",
                &format!(
                    "login blocked by version policy current={} required={} server_version={}",
                    APP_VERSION_TAG, probe.required_client_version, probe.hi.server_version
                ),
            );
        }
        ensure_min_stage_duration(t1).await;
        let _ = app.emit(
            "server://force-update",
            serde_json::json!({
                "server": server,
                "currentVersion": APP_VERSION_TAG,
                "requiredVersion": probe.required_client_version,
                "latestVersion": probe.latest_version_display,
                "minClientVersion": probe.hi.min_client_version,
                "serverVersion": probe.hi.server_version,
                "forceUpdate": true,
                "reason": reason_str,
                "message": msg,
            }),
        );
        return Err(msg);
    }
    ensure_min_stage_duration(t1).await;

    // Stage 2: Verify username & password via P0+P1 encrypted HTTPS `/api/v1/auth/login` (>= 1s).
    let _ = app.emit("login://stage", loc.login_stage_checking_credentials());
    let t2 = Instant::now();
    let login_body = LoginBody {
        username: account.clone(),
        password: req.password.clone(),
        machine_id: Some(machine_id.clone()),
        device_name: Some(stannum_core::machine_id::get_device_name()),
        totp_code: None,
    };
    let (status, login_env) = match tls_encrypted_post_json::<LoginBody, LoginResponseDto>(
        &server,
        &tls_policy,
        "/api/v1/auth/login",
        APP_VERSION_TAG,
        &machine_id,
        probe.clock_skew_ms,
        &probe.api_enc_pubkey,
        None,
        &login_body,
    )
    .await
    {
        Ok(pair) => pair,
        Err(err) => {
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("ERROR", &format!("POST {server} /api/v1/auth/login error: {err}"));
            }
            ensure_min_stage_duration(t2).await;
            return Err(loc.err_auth_request_failed().to_string());
        }
    };
    if status != 200 || login_env.status != ApiStatus::Success {
        let is_banned = login_env.error_code.as_deref() == Some("USER_BANNED")
            || login_env
                .message
                .as_deref()
                .is_some_and(|m| m.contains("封禁"));
        let msg = if is_banned {
            loc.err_user_banned().to_string()
        } else {
            login_env
                .message
                .unwrap_or_else(|| loc.err_invalid_credentials().to_string())
        };
        if let Ok(mut core) = lock_state(&state) {
            core.push_log(
                "WARN",
                &format!("POST {server} /api/v1/auth/login rejected status={status}"),
            );
        }
        ensure_min_stage_duration(t2).await;
        return Err(msg);
    }
    let login_dto = login_env
        .data
        .ok_or_else(|| loc.err_missing_data().to_string())?;
    ensure_min_stage_duration(t2).await;

    // Stage 3: Complete STP-1 v2 channel-bound authentication and hydrate profile (>= 1s).
    let _ = app.emit("login://stage", loc.login_stage_signing_in());
    let t3 = Instant::now();
    let auth = authenticate_remote(&dial_cfg).await?;
    tunnel_rt
        .set_tokens(login_dto.access_token.clone(), login_dto.refresh_token.clone())
        .await;
    tunnel_rt
        .set_credentials(RemoteCredentials {
            server: server.clone(),
            username: account.clone(),
            pw_key,
            machine_id: machine_id.clone(),
        })
        .await;

    let profile_opt = tls_encrypted_request::<ServerProfileView>(
        &server,
        &tls_policy,
        "GET",
        "/api/v1/profile",
        APP_VERSION_TAG,
        &machine_id,
        probe.clock_skew_ms,
        &probe.api_enc_pubkey,
        Some(&login_dto.access_token),
        b"",
    )
    .await
    .ok()
    .and_then(|(st, env)| (st == 200 && env.status == ApiStatus::Success).then_some(env.data).flatten());

    let cached_profile = profile_opt.as_ref().map(ServerProfileView::to_cached_profile).or_else(|| {
        Some(CachedProfileSnapshot {
            role: auth.role.clone(),
            unlimited_access: auth.unlimited_traffic,
            remaining_bytes: auth.remaining_bytes,
            speed_limit_mbs: auth.speed_limit_mbs,
            activated_at: String::new(),
            license_key_masked: String::new(),
            expires_at: auth.expires_at.clone(),
            days_remaining: auth.days_remaining,
            bound_device_count: auth.bound_device_count,
            max_device_count: auth.max_device_count,
            unbind_quota: auth.unbind_quota,
            unbind_remaining: auth.unbind_remaining,
            license_history: Vec::new(),
        })
    });

    let snap = {
        let mut core = lock_state(&state)?;
        let s = core.apply_remote_login(&req, &auth);
        if let Some(p) = profile_opt {
            core.apply_remote_profile(
                p.activated_at,
                p.license_key_masked,
                p.license_history,
                p.bound_device_count,
                p.max_device_count,
                p.unbind_quota,
                p.unbind_remaining,
            );
            core.snapshot()
        } else {
            s
        }
    };
    ensure_min_stage_duration(t3).await;

    let data_dir = stannum_core::paths::data_dir();
    if let Err(err) = credentials::save_or_clear(&data_dir, &snap.login_prefs) {
        if let Ok(mut core) = lock_state(&state) {
            core.push_log("WARN", &format!("failed to persist credentials: {err}"));
        }
    }
    let _ = session_store::save_login_meta(
        &data_dir,
        &PersistedLoginMeta {
            saved_server: snap.login_prefs.saved_server.clone(),
            saved_account: snap.login_prefs.saved_account.clone(),
            remember_password: snap.login_prefs.remember_password,
            auto_login: snap.login_prefs.auto_login,
            agreed_terms: true,
        },
    );
    if req.auto_login {
        let persisted = PersistedSession {
            server: server.clone(),
            username: account.clone(),
            access_token: login_dto.access_token,
            refresh_token: login_dto.refresh_token,
            pw_key_hex: encode_hex(&pw_key),
            remember_password: snap.login_prefs.remember_password,
            auto_login: true,
            cached_profile,
        };
        if let Err(err) = session_store::save_session(&data_dir, &machine_id, &persisted) {
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("WARN", &format!("failed to persist session token: {err}"));
            }
        }
    } else {
        session_store::clear_session(&data_dir);
    }
    crate::tray::sync_tray(&app);
    resize_and_center(&app, MAIN_WIDTH, MAIN_HEIGHT);
    Ok(snap)
}

#[tauri::command]
pub async fn restore_session(
    app: AppHandle,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let data_dir = stannum_core::paths::data_dir();
    let (machine_id, current_snap) = {
        let core = lock_state(&state)?;
        (core.device.machine_id.clone(), core.snapshot())
    };
    let Some(mut session) = session_store::load_session(&data_dir, &machine_id) else {
        return Ok(current_snap);
    };
    if !session.auto_login {
        return Ok(current_snap);
    }
    let Some(pw_key) = session.pw_key_bytes() else {
        session_store::clear_session(&data_dir);
        return Ok(current_snap);
    };
    let now_unix = stannum_protocol::now_unix_ms() / 1000;
    if let Some(exp) = session_store::extract_token_exp_unix(&session.refresh_token) {
        if now_unix >= exp {
            session_store::clear_session(&data_dir);
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("INFO", "persisted refresh token expired locally; cleared session");
            }
            return Err("登录已过期，请重新登录".to_string());
        }
    }

    let server = normalize_server_address(&session.server);
    let (tls_verify, already_trusted, tls_policy) = {
        let core = lock_state(&state)?;
        let trusted = core.has_trusted_cert_for_server(&server)?;
        let policy = tunnel_runtime::build_tls_policy_for_server(&app, &core, &server)?;
        (core.settings.tls_verify, trusted, policy)
    };

    let probe = match probe_server_hi(&server, &tls_policy, APP_VERSION_TAG, &machine_id).await {
        Ok(p) => p,
        Err(detail) => {
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("WARN", &format!("restore_session /api/hi error: {detail}"));
            }
            if tls_verify && (already_trusted && is_tls_security_mismatch(&detail) || is_untrusted_cert_error(&detail)) {
                return Ok(current_snap);
            }
            // Transient network unreachable: restore encrypted cached snapshot when refresh_token is valid.
            if let Some(cached) = session.cached_profile.clone() {
                tunnel_rt
                    .set_tokens(session.access_token.clone(), session.refresh_token.clone())
                    .await;
                tunnel_rt
                    .set_credentials(RemoteCredentials {
                        server: server.clone(),
                        username: session.username.clone(),
                        pw_key,
                        machine_id: machine_id.clone(),
                    })
                    .await;
                let snap = lock_state(&state)?.apply_restored_session(
                    &server,
                    &session.username,
                    session.remember_password,
                    true,
                    &cached,
                );
                let _ = app.emit("state://updated", &snap);
                crate::tray::sync_tray(&app);
                resize_and_center(&app, MAIN_WIDTH, MAIN_HEIGHT);
                return Ok(snap);
            }
            return Ok(current_snap);
        }
    };

    tunnel_rt
        .set_server_probe_cache(server.clone(), probe.clock_skew_ms, probe.api_enc_pubkey)
        .await;

    let version_mismatch = if probe.force_update {
        true
    } else if !probe.required_client_version.trim().is_empty() {
        compare_versions(APP_VERSION_TAG, &probe.required_client_version) != Some(Ordering::Equal)
            && !tunnel_rt
                .is_server_compatible(&server, &probe.hi.server_version)
                .await
    } else {
        false
    };
    if version_mismatch {
        let loc = AppLocale::from_app(&app);
        let msg = loc.err_client_outdated().to_string();
        let _ = app.emit(
            "server://force-update",
            serde_json::json!({
                "server": server,
                "currentVersion": APP_VERSION_TAG,
                "requiredVersion": probe.required_client_version,
                "latestVersion": probe.latest_version_display,
                "minClientVersion": probe.hi.min_client_version,
                "serverVersion": probe.hi.server_version,
                "forceUpdate": true,
                "reason": probe.force_update_reason.map(|r| r.as_str()),
                "message": msg,
            }),
        );
        return Ok(current_snap);
    }

    let (mut status, mut prof_env) = tls_encrypted_request::<ServerProfileView>(
        &server,
        &tls_policy,
        "GET",
        "/api/v1/profile",
        APP_VERSION_TAG,
        &machine_id,
        probe.clock_skew_ms,
        &probe.api_enc_pubkey,
        Some(&session.access_token),
        b"",
    )
    .await
    .map_err(|e| e)?;

    if status == 401 {
        let (r_status, r_env) = tls_encrypted_post_json::<RefreshBody, RefreshTokenResponse>(
            &server,
            &tls_policy,
            "/api/v1/auth/refresh",
            APP_VERSION_TAG,
            &machine_id,
            probe.clock_skew_ms,
            &probe.api_enc_pubkey,
            None,
            &RefreshBody {
                refresh_token: session.refresh_token.clone(),
            },
        )
        .await?;
        if r_status == 200 && r_env.status == ApiStatus::Success {
            if let Some(pair) = r_env.data {
                session.access_token = pair.access_token;
                session.refresh_token = pair.refresh_token;
                let _ = session_store::save_session(&data_dir, &machine_id, &session);
                let retry = tls_encrypted_request::<ServerProfileView>(
                    &server,
                    &tls_policy,
                    "GET",
                    "/api/v1/profile",
                    APP_VERSION_TAG,
                    &machine_id,
                    probe.clock_skew_ms,
                    &probe.api_enc_pubkey,
                    Some(&session.access_token),
                    b"",
                )
                .await?;
                status = retry.0;
                prof_env = retry.1;
            }
        } else {
            session_store::clear_session(&data_dir);
            let msg = r_env
                .message
                .unwrap_or_else(|| "登录已过期，请重新登录".to_string());
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("WARN", &format!("restore_session refresh rejected status={r_status}"));
            }
            return Err(msg);
        }
    }

    if status == 401 || status == 403 {
        session_store::clear_session(&data_dir);
        let msg = prof_env
            .message
            .unwrap_or_else(|| "登录已过期，请重新登录".to_string());
        return Err(msg);
    }
    if status != 200 || prof_env.status != ApiStatus::Success {
        if let Some(cached) = session.cached_profile.clone() {
            tunnel_rt
                .set_tokens(session.access_token.clone(), session.refresh_token.clone())
                .await;
            tunnel_rt
                .set_credentials(RemoteCredentials {
                    server: server.clone(),
                    username: session.username.clone(),
                    pw_key,
                    machine_id: machine_id.clone(),
                })
                .await;
            let snap = lock_state(&state)?.apply_restored_session(
                &server,
                &session.username,
                session.remember_password,
                true,
                &cached,
            );
            let _ = app.emit("state://updated", &snap);
            crate::tray::sync_tray(&app);
            resize_and_center(&app, MAIN_WIDTH, MAIN_HEIGHT);
            return Ok(snap);
        }
        return Ok(current_snap);
    }

    let profile = prof_env
        .data
        .ok_or_else(|| "服务端未返回用户资料".to_string())?;
    let cached = profile.to_cached_profile();
    session.cached_profile = Some(cached.clone());
    let _ = session_store::save_session(&data_dir, &machine_id, &session);

    tunnel_rt
        .set_tokens(session.access_token.clone(), session.refresh_token.clone())
        .await;
    tunnel_rt
        .set_credentials(RemoteCredentials {
            server: server.clone(),
            username: session.username.clone(),
            pw_key,
            machine_id,
        })
        .await;
    let snap = lock_state(&state)?.apply_restored_session(
        &server,
        &session.username,
        session.remember_password,
        true,
        &cached,
    );
    let _ = app.emit("state://updated", &snap);
    crate::tray::sync_tray(&app);
    resize_and_center(&app, MAIN_WIDTH, MAIN_HEIGHT);
    Ok(snap)
}

#[tauri::command]
pub async fn register(
    app: AppHandle,
    req: RegisterRequest,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let loc = AppLocale::from_app(&app);
    let server = req.server.trim().to_string();
    let account = req.account.trim().to_string();
    let code = req.activation_code.trim().to_string();
    if server.is_empty() {
        return Err(loc.err_enter_server().to_string());
    }
    if account.chars().count() < 3 {
        return Err(loc.err_account_too_short().to_string());
    }
    if req.password.len() < 8 {
        return Err(loc.err_password_too_short().to_string());
    }
    if code.is_empty() {
        return Err(loc.err_enter_activation_code().to_string());
    }
    if !req.agreed_terms {
        return Err(loc.err_agree_terms().to_string());
    }

    let server = normalize_server_address(&server);
    let (tls_verify, already_trusted, tls_policy, fp) = {
        let core = lock_state(&state)?;
        let trusted = core.has_trusted_cert_for_server(&server)?;
        let policy = tunnel_runtime::build_tls_policy_for_server(&app, &core, &server)?;
        (
            core.settings.tls_verify,
            trusted,
            policy,
            core.device.machine_id.clone(),
        )
    };
    let probe = match probe_server_hi(&server, &tls_policy, APP_VERSION_TAG, &fp).await {
        Ok(outcome) => outcome,
        Err(detail) => {
            if let Ok(mut core) = lock_state(&state) {
                core.push_log("ERROR", &detail);
            }
            if tls_verify && already_trusted && is_tls_security_mismatch(&detail) {
                return Err(loc.err_server_cert_mismatch().to_string());
            }
            if tls_verify && !already_trusted && is_untrusted_cert_error(&detail) {
                match fetch_server_certificate(&server, APP_VERSION_TAG, &fp).await {
                    Ok(inspected) => {
                        let challenge = ServerCertChallengeDto {
                            mode: "register".to_string(),
                            server: inspected.server.clone(),
                            server_name: inspected.server_name.clone(),
                            subject: inspected.subject.clone(),
                            issuer: inspected.issuer.clone(),
                            not_before: inspected.not_before.clone(),
                            not_after: inspected.not_after.clone(),
                            sans: inspected.sans.clone(),
                            cert_sha256: inspected.cert_sha256.clone(),
                            spki_sha256: inspected.spki_sha256.clone(),
                            fingerprint_display: inspected.fingerprint_display.clone(),
                        };
                        tunnel_rt.set_pending_cert(inspected).await;
                        let _ = app.emit("server://cert-trust-required", &challenge);
                        return Err(CERT_TRUST_REQUIRED_SENTINEL.to_string());
                    }
                    Err(probe_err) => {
                        if let Ok(mut core) = lock_state(&state) {
                            core.push_log("ERROR", &probe_err);
                        }
                    }
                }
            }
            return Err(loc.err_invalid_server().to_string());
        }
    };
    tunnel_rt
        .set_server_probe_cache(server.clone(), probe.clock_skew_ms, probe.api_enc_pubkey)
        .await;

    let body = RegisterBody {
        username: account,
        password: req.password,
        activation_code: code,
        device_hash: Some(fp.clone()),
        device_name: Some(stannum_core::machine_id::get_device_name()),
    };
    let (status, env) = tls_encrypted_post_json::<RegisterBody, UserSummaryDto>(
        &server,
        &tls_policy,
        "/api/v1/auth/register",
        APP_VERSION_TAG,
        &fp,
        probe.clock_skew_ms,
        &probe.api_enc_pubkey,
        None,
        &body,
    )
    .await?;
    if status != 201 && status != 200 {
        return Err(env
            .message
            .unwrap_or_else(|| loc.err_register_failed(status)));
    }

    let mut core = lock_state(&state)?;
    core.login_prefs.saved_server = server;
    core.login_prefs.agreed_terms = true;
    Ok(core.snapshot())
}

#[tauri::command]
pub fn remove_server_history(
    host: String,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    Ok(lock_state(&state)?.remove_server_history(&host))
}

#[tauri::command]
pub async fn trust_server_certificate(
    app: AppHandle,
    server: String,
    expected_spki_sha256: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let inspected = tunnel_rt
        .take_pending_cert(&server)
        .await
        .ok_or_else(|| "待确认的服务器证书已过期，请重新登录以获取证书".to_string())?;
    if !inspected
        .spki_sha256
        .eq_ignore_ascii_case(expected_spki_sha256.trim())
    {
        return Err("待确认的服务器证书指纹不匹配，已拒绝保存".to_string());
    }
    let (_, snapshot) = lock_state(&state)?.trust_server_certificate(inspected)?;
    let _ = app.emit("state://updated", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn reject_server_certificate(
    server: String,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<(), String> {
    tunnel_rt.clear_pending_cert(&server).await;
    Ok(())
}

#[tauri::command]
pub async fn logout(
    app: AppHandle,
    clear_saved_password: bool,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    // Always execute quit_check() to tear down the active tunnel and roll back routes/DNS.
    tunnel_rt.quit_check(&app).await;

    // Best-effort server token revocation.
    if let Some(ctx) = tunnel_rt.api_context().await {
        if let Some(token) = ctx.access_token {
            if let Ok((tls_policy, fp)) = {
                lock_state(&state).and_then(|core| {
                    Ok((
                        tunnel_runtime::build_tls_policy_for_server(&app, &core, &ctx.server)?,
                        core.device.machine_id.clone(),
                    ))
                })
            } {
                let _ = tls_encrypted_post_json::<LogoutBody, serde_json::Value>(
                    &ctx.server,
                    &tls_policy,
                    "/api/v1/auth/logout",
                    APP_VERSION_TAG,
                    &fp,
                    ctx.clock_offset_ms,
                    &ctx.api_enc_pubkey,
                    Some(&token),
                    &LogoutBody {
                        refresh_token: ctx.refresh_token,
                    },
                )
                .await;
            }
        }
    }

    tunnel_rt.clear_credentials().await;
    let data_dir = stannum_core::paths::data_dir();
    session_store::clear_session(&data_dir);
    let snap = lock_state(&state)?.logout(clear_saved_password);
    if clear_saved_password {
        credentials::clear_credentials(&data_dir);
        session_store::clear_login_meta(&data_dir);
    } else {
        let _ = session_store::save_login_meta(
            &data_dir,
            &PersistedLoginMeta {
                saved_server: snap.login_prefs.saved_server.clone(),
                saved_account: snap.login_prefs.saved_account.clone(),
                remember_password: snap.login_prefs.remember_password,
                auto_login: snap.login_prefs.auto_login,
                agreed_terms: snap.login_prefs.agreed_terms,
            },
        );
    }
    if let Some(rules_win) = app.get_webview_window("split-rules") {
        let _ = rules_win.close();
    }
    if let Some(admin_win) = app.get_webview_window("admin") {
        let _ = admin_win.close();
    }
    crate::tray::sync_tray(&app);
    resize_and_center(&app, LOGIN_WIDTH, LOGIN_HEIGHT);
    Ok(snap)
}

#[tauri::command]
pub async fn connect_vpn(
    app: AppHandle,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    tunnel_rt.connect(app).await
}

#[tauri::command]
pub async fn disconnect_vpn(
    app: AppHandle,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    Ok(tunnel_rt.quit_check(&app).await)
}

#[tauri::command]
pub async fn switch_gateway(
    app: AppHandle,
    host: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    tunnel_rt.quit_check(&app).await;
    let snap = lock_state(&state)?.switch_gateway(host)?;
    crate::tray::sync_tray(&app);
    Ok(snap)
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let loc = AppLocale::from_app(&app);
    let (prev_auto_start, prev_lang, prev_engine, prev_status) = {
        let core = lock_state(&state)?;
        (
            core.settings.auto_start,
            core.settings.language.clone(),
            core.settings.tunnel_engine,
            core.connection.status,
        )
    };
    if settings.tunnel_engine != prev_engine && prev_status != ConnectionStatus::Offline {
        return Err(loc.err_engine_switch_connected().to_string());
    }
    if settings.auto_start != prev_auto_start {
        autostart::set_enabled(settings.auto_start)?;
    }
    let snap = lock_state(&state)?.update_settings(settings)?;
    if snap.settings.language != prev_lang {
        crate::apply_app_locale(&app, &snap.settings.language);
        let _ = app.emit("locale://changed", &snap.settings.language);
    }
    let _ = app.emit("state://updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn reset_settings(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let next = AppSettings::default();
    let (prev_auto_start, prev_lang) = {
        let core = lock_state(&state)?;
        (core.settings.auto_start, core.settings.language.clone())
    };
    if next.auto_start != prev_auto_start {
        autostart::set_enabled(next.auto_start)?;
    }
    let snap = lock_state(&state)?.reset_settings();
    if snap.settings.language != prev_lang {
        crate::apply_app_locale(&app, &snap.settings.language);
        let _ = app.emit("locale://changed", &snap.settings.language);
    }
    let _ = app.emit("state://updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub fn set_locale(
    app: AppHandle,
    locale: String,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let mut next = lock_state(&state)?.settings.clone();
    next.language = locale;
    let snap = lock_state(&state)?.update_settings(next)?;
    crate::apply_app_locale(&app, &snap.settings.language);
    let _ = app.emit("locale://changed", &snap.settings.language);
    let _ = app.emit("state://updated", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn change_password(
    app: AppHandle,
    req: ChangePasswordRequest,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<(), String> {
    let body = ChangePasswordBody {
        current_password: req.current_password,
        new_password: req.new_password.clone(),
        confirm_password: req.confirm_password,
    };
    let _: serde_json::Value = api_write_required(
        &app,
        &state,
        &tunnel_rt,
        "POST",
        "/api/v1/auth/password",
        Some(&body),
    )
    .await?;
    let (username, machine_id, should_save_creds, prefs_snapshot) = {
        let mut core = lock_state(&state)?;
        if core.login_prefs.remember_password {
            core.login_prefs.saved_password = req.new_password.clone();
        }
        (
            core.profile.username.clone(),
            core.device.machine_id.clone(),
            core.login_prefs.remember_password,
            core.login_prefs.clone(),
        )
    };
    let new_pw_key = derive_password_key(&username, &req.new_password);
    tunnel_rt.update_pw_key(new_pw_key).await;
    let data_dir = stannum_core::paths::data_dir();
    if let Some(mut sess) = session_store::load_session(&data_dir, &machine_id) {
        sess.pw_key_hex = encode_hex(&new_pw_key);
        let _ = session_store::save_session(&data_dir, &machine_id, &sess);
    }
    if should_save_creds {
        let _ = credentials::save_or_clear(&data_dir, &prefs_snapshot);
    }
    Ok(())
}

#[tauri::command]
pub async fn unbind_device(
    app: AppHandle,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AppSnapshot, String> {
    let res: UnbindResultDto = api_write_required::<serde_json::Value, UnbindResultDto>(
        &app,
        &state,
        &tunnel_rt,
        "POST",
        "/api/v1/devices/unbind",
        None,
    )
    .await?;
    tunnel_rt.quit_check(&app).await;
    session_store::clear_session(&stannum_core::paths::data_dir());
    let snap = lock_state(&state)?.apply_remote_unbind(res.unbind_remaining, res.unbind_quota);
    crate::tray::sync_tray(&app);
    Ok(snap)
}

#[tauri::command]
pub fn export_logs(state: State<'_, AppState>) -> Result<ExportLogResult, String> {
    lock_state(&state)?.export_logs()
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    server_override: Option<String>,
    updater_state: State<'_, UpdaterState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<UpdaterCheckResult, String> {
    updater::check_for_update(&app, &updater_state, &tunnel_rt, server_override).await
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    updater_state: State<'_, UpdaterState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<(), String> {
    updater::install_pending_update(&app, &updater_state, &tunnel_rt).await
}

#[tauri::command]
pub fn load_locale_files() -> HashMap<String, HashMap<String, String>> {
    let dir = stannum_core::paths::langs_dir();
    let mut out = HashMap::new();
    for code in ["zh-CN", "zh-TW", "en-US", "ja-JP"] {
        let path = dir.join(format!("{code}.json"));
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&raw) {
                out.insert(code.to_string(), map);
            }
        }
    }
    out
}

#[tauri::command]
pub fn get_avatar() -> Result<Option<String>, String> {
    let dir = stannum_core::paths::data_dir();
    Ok(avatar::load_saved_avatar(&dir))
}

#[tauri::command]
pub async fn pick_avatar(app: AppHandle) -> Result<Option<String>, String> {
    let loc = AppLocale::from_app(&app);
    let dir = stannum_core::paths::data_dir();
    #[cfg(target_os = "windows")]
    let hwnd_owner = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    #[cfg(not(target_os = "windows"))]
    let hwnd_owner = 0isize;
    tauri::async_runtime::spawn_blocking(move || avatar::pick_and_save_avatar(dir, hwnd_owner, loc))
        .await
        .map_err(|e| loc.err_file_picker(&e))?
}

#[tauri::command]
pub async fn pick_executable(app: AppHandle, window: WebviewWindow) -> Result<Option<String>, String> {
    let loc = AppLocale::from_app(&app);
    #[cfg(target_os = "windows")]
    let hwnd_owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(target_os = "windows"))]
    let hwnd_owner = {
        let _ = &window;
        0isize
    };
    tauri::async_runtime::spawn_blocking(move || avatar::pick_executable_name(hwnd_owner, loc))
        .await
        .map_err(|e| loc.err_file_picker(&e))?
}

#[tauri::command]
pub async fn open_split_rules_window(app: AppHandle) -> Result<(), String> {
    let loc = AppLocale::from_app(&app);
    if let Some(existing) = app.get_webview_window("split-rules") {
        let _ = existing.set_title(loc.win_title_split_rules());
        crate::apply_windows_rounded_corners(&existing);
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    match WebviewWindowBuilder::new(&app, "split-rules", WebviewUrl::App("index.html".into()))
        .title(loc.win_title_split_rules())
        .inner_size(560.0, 480.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(true)
        .decorations(false)
        .center()
        .build()
    {
        Ok(win) => {
            crate::apply_windows_rounded_corners(&win);
            Ok(())
        }
        Err(tauri::Error::WebviewLabelAlreadyExists(_)) => {
            if let Some(existing) = app.get_webview_window("split-rules") {
                let _ = existing.set_title(loc.win_title_split_rules());
                crate::apply_windows_rounded_corners(&existing);
                let _ = existing.show();
                let _ = existing.unminimize();
                let _ = existing.set_focus();
            }
            Ok(())
        }
        Err(e) => Err(loc.err_open_split_rules(&e)),
    }
}

#[tauri::command]
pub async fn open_admin_window(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let loc = AppLocale::from_app(&app);
    {
        let core = lock_state(&state)?;
        if !core.authenticated || !is_admin_role(&core.profile.role) {
            return Err(loc.err_no_admin_access().to_string());
        }
    }

    if let Some(existing) = app.get_webview_window("admin") {
        let _ = existing.set_title(loc.win_title_admin());
        crate::apply_windows_rounded_corners(&existing);
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    match WebviewWindowBuilder::new(&app, "admin", WebviewUrl::App("index.html".into()))
        .title(loc.win_title_admin())
        .inner_size(860.0, 580.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(true)
        .decorations(false)
        .center()
        .build()
    {
        Ok(win) => {
            crate::apply_windows_rounded_corners(&win);
            Ok(())
        }
        Err(tauri::Error::WebviewLabelAlreadyExists(_)) => {
            if let Some(existing) = app.get_webview_window("admin") {
                let _ = existing.set_title(loc.win_title_admin());
                crate::apply_windows_rounded_corners(&existing);
                let _ = existing.show();
                let _ = existing.unminimize();
                let _ = existing.set_focus();
            }
            Ok(())
        }
        Err(e) => Err(loc.err_open_admin(&e)),
    }
}

fn emit_admin_and_app(app: &AppHandle, admin_snap: &AdminSnapshot, app_snap: &AppSnapshot) {
    let _ = app.emit("admin://updated", admin_snap);
    let _ = app.emit("state://updated", app_snap);
}

#[tauri::command]
pub async fn get_admin_snapshot(
    app: AppHandle,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await
}

#[tauri::command]
pub async fn admin_generate_licenses(
    app: AppHandle,
    req: GenerateLicensesRequest,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let _: Vec<ServerLicenseDto> = api_write_required(
        &app,
        &state,
        &tunnel_rt,
        "POST",
        "/api/v1/admin/licenses",
        Some(&req),
    )
    .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_revoke_license(
    app: AppHandle,
    code: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/licenses/{code}/revoke");
    let _: ServerLicenseDto =
        api_write_required::<serde_json::Value, ServerLicenseDto>(&app, &state, &tunnel_rt, "POST", &path, None)
            .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_delete_license(
    app: AppHandle,
    code: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/licenses/{code}");
    let _: DeletedDto =
        api_write_required::<serde_json::Value, DeletedDto>(&app, &state, &tunnel_rt, "DELETE", &path, None)
            .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_edit_user(
    app: AppHandle,
    req: EditUserRequest,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/users/{}", req.username);
    let body = serde_json::json!({
        "newPassword": req.new_password,
        "daysRemaining": req.days_remaining,
        "role": req.role,
        "speedLimitOverrideMbs": req.speed_limit_override_mbs,
    });
    let _: UserSummaryDto =
        api_write_required(&app, &state, &tunnel_rt, "PUT", &path, Some(&body)).await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_get_traffic_analytics(
    app: AppHandle,
    range: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<TrafficAnalytics, String> {
    let safe_range = match range.trim() {
        "1m" | "15m" | "1h" | "24h" | "7d" | "30d" | "1y" => range.trim(),
        _ => "1h",
    };
    let path = format!("/api/v1/admin/gateways/traffic?range={safe_range}");
    api_get_required(&app, &state, &tunnel_rt, &path).await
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

#[tauri::command]
pub async fn admin_get_behavior_audit(
    app: AppHandle,
    username: Option<String>,
    range: String,
    query: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<BehaviorAuditResponse, String> {
    let safe_range = match range.trim() {
        "5m" | "1h" | "24h" | "7d" | "30d" => range.trim(),
        _ => "1h",
    };
    let safe_limit = limit.unwrap_or(200).clamp(1, 500);
    let mut params = vec![
        format!("range={safe_range}"),
        format!("limit={safe_limit}"),
    ];
    if let Some(u) = username.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "all") {
        params.push(format!("username={}", encode_query_component(u)));
    }
    if let Some(q) = query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        params.push(format!("q={}", encode_query_component(q)));
    }
    let path = format!("/api/v1/admin/audit-logs/behavior?{}", params.join("&"));
    api_get_required(&app, &state, &tunnel_rt, &path).await
}

#[tauri::command]
pub async fn admin_get_user_detail(
    app: AppHandle,
    username: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminUserDetail, String> {
    let path = format!("/api/v1/admin/users/{username}/detail");
    let detail: ServerUserDetailDto = api_get_required(&app, &state, &tunnel_rt, &path).await?;
    let vip = detail
        .devices
        .iter()
        .any(|d| d.is_actived)
        .then(String::new);
    Ok(AdminUserDetail {
        user: map_user_dto(detail.user, vip),
        devices: detail.devices,
        licenses: detail.licenses.into_iter().map(map_license_dto).collect(),
    })
}

#[tauri::command]
pub async fn admin_revoke_user_license(
    app: AppHandle,
    username: String,
    code: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/users/{username}/licenses/{code}/revoke");
    let _: serde_json::Value = api_write_required::<serde_json::Value, serde_json::Value>(
        &app,
        &state,
        &tunnel_rt,
        "POST",
        &path,
        None,
    )
    .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_reset_user(
    app: AppHandle,
    username: String,
    req: ResetUserRequest,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/users/{username}/reset");
    let _: UserSummaryDto =
        api_write_required(&app, &state, &tunnel_rt, "POST", &path, Some(&req)).await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_toggle_user_device_ban(
    app: AppHandle,
    username: String,
    device_hash: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/users/{username}/devices/{device_hash}/toggle-ban");
    let _: UserSummaryDto = api_write_required::<serde_json::Value, UserSummaryDto>(
        &app,
        &state,
        &tunnel_rt,
        "POST",
        &path,
        None,
    )
    .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_remove_user_device(
    app: AppHandle,
    username: String,
    device_hash: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/users/{username}/devices/{device_hash}");
    let _: UserSummaryDto = api_write_required::<serde_json::Value, UserSummaryDto>(
        &app,
        &state,
        &tunnel_rt,
        "DELETE",
        &path,
        None,
    )
    .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_toggle_user_status(
    app: AppHandle,
    username: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/users/{username}/toggle-status");
    let _: UserSummaryDto =
        api_write_required::<serde_json::Value, UserSummaryDto>(&app, &state, &tunnel_rt, "POST", &path, None)
            .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn admin_kick_user(
    app: AppHandle,
    username: String,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let path = format!("/api/v1/admin/users/{username}/kick");
    let _: KickResultDto =
        api_write_required::<serde_json::Value, KickResultDto>(&app, &state, &tunnel_rt, "POST", &path, None)
            .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DnsConfigResponseDto {
    #[allow(dead_code)]
    dns_servers: Vec<String>,
}

#[tauri::command]
pub async fn admin_update_dns(
    app: AppHandle,
    dns_servers: Vec<String>,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<AdminSnapshot, String> {
    let body = serde_json::json!({ "dnsServers": dns_servers });
    let _: DnsConfigResponseDto = api_write_required(
        &app,
        &state,
        &tunnel_rt,
        "PUT",
        "/api/v1/admin/gateways/dns",
        Some(&body),
    )
    .await?;
    let admin_snap = fetch_admin_snapshot_remote(&app, &state, &tunnel_rt).await?;
    let app_snap = lock_state(&state)?.snapshot();
    emit_admin_and_app(&app, &admin_snap, &app_snap);
    Ok(admin_snap)
}

#[tauri::command]
pub async fn perform_close_action(
    app: AppHandle,
    action: CloseAction,
    remember: bool,
    state: State<'_, AppState>,
    tunnel_rt: State<'_, TunnelRuntime>,
) -> Result<(), String> {
    if remember {
        let mut core = lock_state(&state)?;
        let mut next = core.settings.clone();
        next.close_action = action;
        next.remember_close_action = true;
        let _ = core.update_settings(next);
    }

    match action {
        CloseAction::Tray => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        CloseAction::Exit => {
            tunnel_rt.quit_check(&app).await;
            state.quitting.store(true, AtomicOrdering::SeqCst);
            app.exit(0);
        }
    }
    Ok(())
}
