mod admin;
pub use admin::*;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use stannum_core::build_info::{APP_VERSION_TAG, BUILD_HASH};
use stannum_core::models::{
    AppSplitRule, ConnectionStatus, LicenseKeyRecord, LoginRequest, ProxyMode, TunnelMode,
};
use stannum_core::session_store::{
    self, CachedProfileSnapshot, PersistedLoginMeta, PersistedSession,
};
use stannum_core::state::CoreState;
use stannum_core::tunnel::{
    attach_raw_fd_and_start, authenticate_remote, dial_tunnel, fetch_server_certificate,
    fetch_server_update_version, is_untrusted_cert_error, probe_server_hi, tls_encrypted_post_json,
    tls_encrypted_request, DialedTunnel, TunnelDialConfig, TunnelEngine, TunnelEvent,
    TunnelHandle,
};
use stannum_core::version::compare_versions;
use stannum_protocol::{
    derive_password_key, encode_hex, normalize_server_address, ApiStatus, ChangePasswordBody,
    InspectedServerCert, LoginBody, LoginResponseDto, LogoutBody, RefreshBody, RegisterBody,
    TlsVerificationPolicy, UnbindResultDto, UserSummaryDto,
};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use zeroize::Zeroize;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MobileError {
    #[error("{detail}")]
    InvalidInput { detail: String },
    #[error("{detail}")]
    ServerInvalid { detail: String },
    #[error("{detail}")]
    ForceUpdateRequired { detail: String },
    #[error("{detail}")]
    AuthFailed { detail: String },
    #[error("{detail}")]
    Banned { detail: String },
    #[error("{detail}")]
    CertTrustRequired { detail: String },
    #[error("{detail}")]
    CertMismatch { detail: String },
    #[error("{detail}")]
    TunnelFailed { detail: String },
    #[error("{detail}")]
    StateError { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileTunnelEngine {
    Stp,
    Wg,
}

impl From<TunnelEngine> for MobileTunnelEngine {
    fn from(v: TunnelEngine) -> Self {
        match v {
            TunnelEngine::Stp1 => Self::Stp,
            TunnelEngine::WireGuardObfs => Self::Wg,
        }
    }
}

impl From<MobileTunnelEngine> for TunnelEngine {
    fn from(v: MobileTunnelEngine) -> Self {
        match v {
            MobileTunnelEngine::Stp => TunnelEngine::Stp1,
            MobileTunnelEngine::Wg => TunnelEngine::WireGuardObfs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileTunnelMode {
    Global,
    Rule,
}

impl From<TunnelMode> for MobileTunnelMode {
    fn from(v: TunnelMode) -> Self {
        match v {
            TunnelMode::Global => Self::Global,
            TunnelMode::Rule => Self::Rule,
        }
    }
}

impl From<MobileTunnelMode> for TunnelMode {
    fn from(v: MobileTunnelMode) -> Self {
        match v {
            MobileTunnelMode::Global => TunnelMode::Global,
            MobileTunnelMode::Rule => TunnelMode::Rule,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileProxyMode {
    Direct,
    Proxy,
    Block,
}

impl From<ProxyMode> for MobileProxyMode {
    fn from(v: ProxyMode) -> Self {
        match v {
            ProxyMode::Direct => Self::Direct,
            ProxyMode::Proxy => Self::Proxy,
            ProxyMode::Block => Self::Block,
        }
    }
}

impl From<MobileProxyMode> for ProxyMode {
    fn from(v: MobileProxyMode) -> Self {
        match v {
            MobileProxyMode::Direct => ProxyMode::Direct,
            MobileProxyMode::Proxy => ProxyMode::Proxy,
            MobileProxyMode::Block => ProxyMode::Block,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileSplitRule {
    pub id: String,
    pub name: String,
    pub applications: String,
    pub action: MobileProxyMode,
    pub enabled: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileLicenseKeyRecord {
    pub index: u32,
    pub license_key: String,
    pub activated_at: String,
    pub duration: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileUpdateCheck {
    pub action: String,
    pub has_update: bool,
    pub force_update: bool,
    pub current_version: String,
    pub required_version: String,
    pub latest_version: String,
    pub server_version: String,
    pub server_download_available: bool,
    pub message: String,
    pub release_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileConnectionStatus {
    Offline,
    Connecting,
    Online,
    Disconnecting,
}

impl From<ConnectionStatus> for MobileConnectionStatus {
    fn from(v: ConnectionStatus) -> Self {
        match v {
            ConnectionStatus::Offline => Self::Offline,
            ConnectionStatus::Connecting => Self::Connecting,
            ConnectionStatus::Online => Self::Online,
            ConnectionStatus::Disconnecting => Self::Disconnecting,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileServerCheck {
    pub server_name: String,
    pub server_version: String,
    pub required_client_version: String,
    pub latest_client_version: String,
    pub force_update: bool,
    pub update_message: String,
    pub clock_skew_ms: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAssignedTunnel {
    pub virtual_ip: String,
    pub prefix_len: u8,
    pub gateway_ip: String,
    pub dns_servers: Vec<String>,
    pub mtu: u16,
    pub routes: Vec<String>,
    pub protocol_label: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileCertChallenge {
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

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileSnapshot {
    pub authenticated: bool,
    pub status: MobileConnectionStatus,
    pub server_address: String,
    pub virtual_ip: String,
    pub protocol: String,
    pub mtu: u16,
    pub dns_server: String,
    pub uptime_sec: u64,
    pub rtt_ms: Option<u32>,
    pub packet_loss_pct: Option<f64>,
    pub up_bytes: u64,
    pub down_bytes: u64,
    pub up_kbps: f64,
    pub down_kbps: f64,
    pub remaining_bytes: i64,
    pub unlimited_traffic: bool,
    pub speed_limit_mbs: Option<u32>,
    pub username: String,
    pub role: String,
    pub activated_at: String,
    pub license_key_masked: String,
    pub license_key_full: String,
    pub license_history: Vec<MobileLicenseKeyRecord>,
    pub expires_at: String,
    pub days_remaining: i32,
    pub bound_device_count: u32,
    pub max_device_count: u32,
    pub machine_id: String,
    pub device_bound: bool,
    pub unbind_remaining: u32,
    pub unbind_quota: u32,
    pub engine: MobileTunnelEngine,
    pub tunnel_mode: MobileTunnelMode,
    pub split_default_action: MobileProxyMode,
    pub split_rules: Vec<MobileSplitRule>,
    pub tls_verify: bool,
    pub auto_reconnect: bool,
    pub mtu_optimize: bool,
    pub debug_mode: bool,
    pub language: String,
    pub saved_server: String,
    pub saved_account: String,
    pub remember_password: bool,
    pub auto_login: bool,
    pub server_history: Vec<String>,
    pub app_version: String,
    pub build_hash: String,
}

#[uniffi::export(callback_interface)]
pub trait MobileEventListener: Send + Sync {
    fn on_snapshot(&self, snapshot: MobileSnapshot);
    fn on_stage(&self, stage: String, message: String);
    fn on_disconnected(&self, reason: String, unexpected: bool);
}

#[derive(Clone)]
struct MobileCredentials {
    server: String,
    username: String,
    pw_key: [u8; 32],
    machine_id: String,
}

impl Drop for MobileCredentials {
    fn drop(&mut self) {
        self.pw_key.zeroize();
    }
}

#[derive(Default)]
struct SessionHolder {
    creds: Option<MobileCredentials>,
    server_addr: Option<String>,
    access_token: Option<String>,
    refresh_token: Option<String>,
    api_enc_pubkey: Option<[u8; 32]>,
    clock_skew_ms: i64,
    pending_dial: Option<DialedTunnel>,
    active_handle: Option<Arc<TunnelHandle>>,
    pending_certs: HashMap<String, InspectedServerCert>,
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

fn is_tls_security_mismatch(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    lower.contains("pin mismatch")
        || lower.contains("certificate")
        || lower.contains("unknown issuer")
        || lower.contains("signature")
        || lower.contains("tamper")
        || detail.contains("安全校验失败")
}

fn to_mobile_cert_challenge(cert: &InspectedServerCert) -> MobileCertChallenge {
    MobileCertChallenge {
        server: cert.server.clone(),
        server_name: cert.server_name.clone(),
        subject: cert.subject.clone(),
        issuer: cert.issuer.clone(),
        not_before: cert.not_before.clone(),
        not_after: cert.not_after.clone(),
        sans: cert.sans.clone(),
        cert_sha256: cert.cert_sha256.clone(),
        spki_sha256: cert.spki_sha256.clone(),
        fingerprint_display: cert.fingerprint_display.clone(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteProfileView {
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

impl RemoteProfileView {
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

fn to_mobile_snapshot(core: &CoreState) -> MobileSnapshot {
    MobileSnapshot {
        authenticated: core.authenticated,
        status: core.connection.status.into(),
        server_address: core.connection.server_address.clone(),
        virtual_ip: core.connection.virtual_ip.clone(),
        protocol: core.connection.protocol.clone(),
        mtu: core.connection.mtu,
        dns_server: core.connection.dns_server.clone(),
        uptime_sec: core.connection.uptime_sec,
        rtt_ms: core.connection.rtt_ms,
        packet_loss_pct: core.connection.packet_loss_pct,
        up_bytes: core.connection.up_bytes,
        down_bytes: core.connection.down_bytes,
        up_kbps: core.connection.up_kbps,
        down_kbps: core.connection.down_kbps,
        remaining_bytes: core
            .connection
            .remaining_bytes
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64,
        unlimited_traffic: core.connection.unlimited_traffic,
        speed_limit_mbs: core.profile.speed_limit_mbs,
        username: core.profile.username.clone(),
        role: core.profile.role.clone(),
        activated_at: core.profile.activated_at.clone(),
        license_key_masked: core.profile.license_key_masked.clone(),
        license_key_full: core.profile.license_key_full.clone(),
        license_history: core
            .profile
            .license_history
            .iter()
            .map(|r| MobileLicenseKeyRecord {
                index: r.index,
                license_key: r.license_key.clone(),
                activated_at: r.activated_at.clone(),
                duration: r.duration.clone(),
            })
            .collect(),
        expires_at: core.profile.expires_at.clone(),
        days_remaining: core.profile.days_remaining,
        bound_device_count: core.profile.bound_device_count,
        max_device_count: core.profile.max_device_count,
        machine_id: core.device.machine_id.clone(),
        device_bound: core.device.bound,
        unbind_remaining: core.device.unbind_remaining,
        unbind_quota: core.device.unbind_quota,
        engine: core.settings.tunnel_engine.into(),
        tunnel_mode: core.settings.tunnel_mode.into(),
        split_default_action: core.settings.split_default_action.into(),
        split_rules: core
            .settings
            .split_rules
            .iter()
            .map(|r| MobileSplitRule {
                id: r.id.clone(),
                name: r.name.clone(),
                applications: r.applications.clone(),
                action: r.action.into(),
                enabled: r.enabled,
            })
            .collect(),
        tls_verify: core.settings.tls_verify,
        auto_reconnect: core.settings.auto_reconnect,
        mtu_optimize: core.settings.network_optimize_mtu,
        debug_mode: core.settings.debug_mode,
        language: core.settings.language.clone(),
        saved_server: core.login_prefs.saved_server.clone(),
        saved_account: core.login_prefs.saved_account.clone(),
        remember_password: core.login_prefs.remember_password,
        auto_login: core.login_prefs.auto_login,
        server_history: core.login_prefs.server_history.clone(),
        app_version: APP_VERSION_TAG.to_string(),
        build_hash: BUILD_HASH.to_string(),
    }
}

fn build_tls_policy(core: &CoreState, server: &str) -> Result<TlsVerificationPolicy, MobileError> {
    core.build_tls_policy_for_server(server)
        .map_err(|e| MobileError::InvalidInput { detail: e })
}

#[derive(uniffi::Object)]
pub struct StannumMobileClient {
    rt: Runtime,
    data_dir: PathBuf,
    device_name: String,
    core: Arc<Mutex<CoreState>>,
    session: Arc<Mutex<SessionHolder>>,
    listener: Arc<Mutex<Option<Arc<dyn MobileEventListener>>>>,
}

impl StannumMobileClient {
    pub(crate) fn try_refresh_access_token(&self) -> Result<String, MobileError> {
        let (server, refresh_token, api_enc_pubkey, clock_skew_ms) = {
            let sess = self.session.lock().map_err(|_| MobileError::StateError {
                detail: "会话锁不可用".to_string(),
            })?;
            let server = sess.server_addr.clone().ok_or_else(|| MobileError::AuthFailed {
                detail: "请先登录服务器".to_string(),
            })?;
            let rt = sess.refresh_token.clone().ok_or_else(|| MobileError::AuthFailed {
                detail: "登录已过期，请重新登录".to_string(),
            })?;
            let pk = sess.api_enc_pubkey.ok_or_else(|| MobileError::AuthFailed {
                detail: "缺少服务端加密公钥，请重新登录".to_string(),
            })?;
            (server, rt, pk, sess.clock_skew_ms)
        };
        let (tls_policy, machine_id) = {
            let core = self.lock_core()?;
            (build_tls_policy(&core, &server)?, core.device.machine_id.clone())
        };
        let (status, env) = self
            .rt
            .block_on(tls_encrypted_post_json::<RefreshBody, RefreshTokenResponse>(
                &server,
                &tls_policy,
                "/api/v1/auth/refresh",
                APP_VERSION_TAG,
                &machine_id,
                clock_skew_ms,
                &api_enc_pubkey,
                None,
                &RefreshBody { refresh_token },
            ))
            .map_err(|e| MobileError::ServerInvalid { detail: e })?;

        if status != 200 || env.status != ApiStatus::Success {
            if status == 401 || status == 403 {
                session_store::clear_session(&self.data_dir);
            }
            let msg = env
                .message
                .unwrap_or_else(|| "登录已过期，请重新登录".to_string());
            return Err(if status == 403 {
                MobileError::Banned { detail: msg }
            } else {
                MobileError::AuthFailed { detail: msg }
            });
        }
        let pair = env.data.ok_or_else(|| MobileError::AuthFailed {
            detail: "服务端未返回刷新令牌".to_string(),
        })?;
        if let Ok(mut sess) = self.session.lock() {
            sess.access_token = Some(pair.access_token.clone());
            sess.refresh_token = Some(pair.refresh_token.clone());
        }
        if let Some(mut saved) = session_store::load_session(&self.data_dir, &machine_id) {
            saved.access_token = pair.access_token.clone();
            saved.refresh_token = pair.refresh_token;
            let _ = session_store::save_session(&self.data_dir, &machine_id, &saved);
        }
        Ok(pair.access_token)
    }

    fn emit_snapshot(&self, snap: MobileSnapshot) {
        if let Ok(guard) = self.listener.lock() {
            if let Some(cb) = guard.as_ref() {
                cb.on_snapshot(snap);
            }
        }
    }

    fn emit_stage(&self, stage: &str, message: &str) {
        if let Ok(guard) = self.listener.lock() {
            if let Some(cb) = guard.as_ref() {
                cb.on_stage(stage.to_string(), message.to_string());
            }
        }
    }

    fn lock_core(&self) -> Result<std::sync::MutexGuard<'_, CoreState>, MobileError> {
        self.core.lock().map_err(|_| MobileError::StateError {
            detail: "核心状态锁不可用".to_string(),
        })
    }
}

#[uniffi::export]
impl StannumMobileClient {
    #[uniffi::constructor]
    pub fn new(
        data_dir: String,
        logs_dir: String,
        device_id: String,
        device_name: String,
    ) -> Arc<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let data_path = PathBuf::from(data_dir);
        let logs_path = PathBuf::from(logs_dir);
        let _ = fs::create_dir_all(&data_path);
        let _ = fs::create_dir_all(&logs_path);

        let mut core = CoreState::default();
        core.set_device_machine_id(device_id.clone());
        core.configure_dirs(data_path.clone(), logs_path);
        if let Some(saved) = session_store::load_session(&data_path, &device_id) {
            if saved.auto_login {
                core.login_prefs.saved_server = saved.server.clone();
                core.login_prefs.saved_account = saved.username.clone();
                core.login_prefs.remember_password = true;
                core.login_prefs.auto_login = true;
                core.login_prefs.agreed_terms = true;
            }
        }

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to build tokio runtime for stannum-android-ffi");

        Arc::new(Self {
            rt,
            data_dir: data_path,
            device_name: if device_name.trim().is_empty() {
                "Android".to_string()
            } else {
                device_name.trim().to_string()
            },
            core: Arc::new(Mutex::new(core)),
            session: Arc::new(Mutex::new(SessionHolder::default())),
            listener: Arc::new(Mutex::new(None)),
        })
    }

    pub fn set_listener(&self, listener: Option<Box<dyn MobileEventListener>>) {
        if let Ok(mut guard) = self.listener.lock() {
            *guard = listener.map(Arc::from);
        }
    }

    pub fn app_version_tag(&self) -> String {
        APP_VERSION_TAG.to_string()
    }

    pub fn get_snapshot(&self) -> MobileSnapshot {
        self.core
            .lock()
            .map(|c| to_mobile_snapshot(&c))
            .unwrap_or_else(|_| to_mobile_snapshot(&CoreState::default()))
    }

    pub fn probe_server(&self, server: String) -> Result<MobileServerCheck, MobileError> {
        let raw_server = server.trim().to_string();
        if raw_server.is_empty() {
            return Err(MobileError::InvalidInput {
                detail: "请输入服务器地址".to_string(),
            });
        }
        let server = normalize_server_address(&raw_server);
        let (tls_verify, already_trusted, tls_policy, fp) = {
            let core = self.lock_core()?;
            let trusted = core
                .has_trusted_cert_for_server(&server)
                .map_err(|e| MobileError::CertMismatch { detail: e })?;
            (
                core.settings.tls_verify,
                trusted,
                build_tls_policy(&core, &server)?,
                core.device.machine_id.clone(),
            )
        };
        let probe = match self
            .rt
            .block_on(probe_server_hi(&server, &tls_policy, APP_VERSION_TAG, &fp))
        {
            Ok(p) => p,
            Err(detail) => {
                if tls_verify && already_trusted && is_tls_security_mismatch(&detail) {
                    return Err(MobileError::CertMismatch {
                        detail: "服务器证书与本地 certs/ 加密保存的证书不匹配，已拦截疑似中间人攻击"
                            .to_string(),
                    });
                }
                if tls_verify && !already_trusted && is_untrusted_cert_error(&detail) {
                    let inspected = self
                        .rt
                        .block_on(fetch_server_certificate(&server, APP_VERSION_TAG, &fp))
                        .map_err(|e| MobileError::ServerInvalid { detail: e })?;
                    let fp_display = inspected.fingerprint_display.clone();
                    if let Ok(mut sess) = self.session.lock() {
                        sess.pending_certs.insert(server.clone(), inspected);
                    }
                    return Err(MobileError::CertTrustRequired {
                        detail: format!("请核对服务器证书指纹：{fp_display}"),
                    });
                }
                return Err(MobileError::ServerInvalid { detail });
            }
        };
        if let Ok(mut sess) = self.session.lock() {
            sess.server_addr = Some(server);
            sess.clock_skew_ms = probe.clock_skew_ms;
            sess.api_enc_pubkey = Some(probe.api_enc_pubkey);
        }
        Ok(MobileServerCheck {
            server_name: probe.hi.server_name,
            server_version: probe.hi.server_version,
            required_client_version: probe.required_client_version,
            latest_client_version: probe.hi.latest_client_version,
            force_update: probe.force_update,
            update_message: probe.update_message.unwrap_or_default(),
            clock_skew_ms: probe.clock_skew_ms,
        })
    }

    pub fn login(
        &self,
        server: String,
        account: String,
        password: String,
        remember_password: bool,
        auto_login: bool,
    ) -> Result<MobileSnapshot, MobileError> {
        let raw_server = server.trim().to_string();
        let account = account.trim().to_string();
        if raw_server.is_empty() {
            return Err(MobileError::InvalidInput {
                detail: "请输入服务器地址".to_string(),
            });
        }
        if account.is_empty() || password.is_empty() {
            return Err(MobileError::InvalidInput {
                detail: "请输入账号与密码".to_string(),
            });
        }

        let server = normalize_server_address(&raw_server);
        let (tls_verify, already_trusted, tls_policy, machine_id, mtu, engine) = {
            let core = self.lock_core()?;
            let trusted = core
                .has_trusted_cert_for_server(&server)
                .map_err(|e| MobileError::CertMismatch { detail: e })?;
            (
                core.settings.tls_verify,
                trusted,
                build_tls_policy(&core, &server)?,
                core.device.machine_id.clone(),
                core.settings.effective_mtu(),
                core.settings.tunnel_engine,
            )
        };

        self.emit_stage("checking_server", "正在校验服务器信息");
        let probe = match self
            .rt
            .block_on(probe_server_hi(&server, &tls_policy, APP_VERSION_TAG, &machine_id))
        {
            Ok(p) => p,
            Err(detail) => {
                if let Ok(mut core) = self.core.lock() {
                    core.push_log("ERROR", &detail);
                }
                if tls_verify && already_trusted && is_tls_security_mismatch(&detail) {
                    return Err(MobileError::CertMismatch {
                        detail: "服务器证书与本地 certs/ 加密保存的证书不匹配，已拦截疑似中间人攻击；若服务端已重装证书，请删除 certs/ 下对应记录后重试"
                            .to_string(),
                    });
                }
                if tls_verify && !already_trusted && is_untrusted_cert_error(&detail) {
                    match self
                        .rt
                        .block_on(fetch_server_certificate(&server, APP_VERSION_TAG, &machine_id))
                    {
                        Ok(inspected) => {
                            let fp_display = inspected.fingerprint_display.clone();
                            if let Ok(mut sess) = self.session.lock() {
                                sess.pending_certs.insert(server.clone(), inspected);
                            }
                            return Err(MobileError::CertTrustRequired {
                                detail: format!("首次连接请核对服务器证书指纹：{fp_display}"),
                            });
                        }
                        Err(probe_err) => {
                            if let Ok(mut core) = self.core.lock() {
                                core.push_log("ERROR", &probe_err);
                            }
                        }
                    }
                }
                return Err(MobileError::ServerInvalid {
                    detail: "输入的服务器地址错误，请重新输入或联系管理员".to_string(),
                });
            }
        };
        if probe.force_update {
            return Err(MobileError::ForceUpdateRequired {
                detail: probe
                    .update_message
                    .unwrap_or_else(|| "客户端版本过旧，请更新后重试".to_string()),
            });
        }

        self.emit_stage("checking_credentials", "校验账户与密码");
        let login_body = LoginBody {
            username: account.clone(),
            password: password.clone(),
            machine_id: Some(machine_id.clone()),
            device_name: Some(self.device_name.clone()),
            totp_code: None,
        };
        let (status, env) = self
            .rt
            .block_on(tls_encrypted_post_json::<LoginBody, LoginResponseDto>(
                &server,
                &tls_policy,
                "/api/v1/auth/login",
                APP_VERSION_TAG,
                &machine_id,
                probe.clock_skew_ms,
                &probe.api_enc_pubkey,
                None,
                &login_body,
            ))
            .map_err(|e| MobileError::AuthFailed { detail: e })?;

        if status != 200 || env.status != ApiStatus::Success {
            let msg = env
                .message
                .unwrap_or_else(|| format!("登录失败（HTTP {status}）"));
            if env.error_code.as_deref() == Some("USER_BANNED") || status == 403 {
                return Err(MobileError::Banned { detail: msg });
            }
            return Err(MobileError::AuthFailed { detail: msg });
        }
        let login_dto = env.data.ok_or_else(|| MobileError::AuthFailed {
            detail: "服务端未返回登录凭证".to_string(),
        })?;

        self.emit_stage("signing_in", "正在登录服务器");
        let pw_key = derive_password_key(&account, &password);
        let dial_cfg = TunnelDialConfig {
            server: server.clone(),
            username: account.clone(),
            pw_key,
            machine_id: machine_id.clone(),
            requested_mtu: mtu,
            enable_padding: true,
            tls_policy: tls_policy.clone(),
            allow_tcp_fallback: true,
            configure_routes: false,
            engine,
        };
        let auth = self
            .rt
            .block_on(authenticate_remote(&dial_cfg))
            .map_err(|e| MobileError::AuthFailed { detail: e })?;

        let profile_opt = self
            .rt
            .block_on(tls_encrypted_request::<RemoteProfileView>(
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
            ))
            .ok()
            .and_then(|(st, e)| (st == 200 && e.status == ApiStatus::Success).then_some(e.data).flatten());

        let cached_profile = profile_opt
            .as_ref()
            .map(RemoteProfileView::to_cached_profile)
            .or_else(|| {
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

        if let Ok(mut sess) = self.session.lock() {
            sess.server_addr = Some(server.clone());
            sess.access_token = Some(login_dto.access_token.clone());
            sess.refresh_token = Some(login_dto.refresh_token.clone());
            sess.api_enc_pubkey = Some(probe.api_enc_pubkey);
            sess.clock_skew_ms = probe.clock_skew_ms;
            sess.creds = Some(MobileCredentials {
                server: server.clone(),
                username: account.clone(),
                pw_key,
                machine_id: machine_id.clone(),
            });
        }

        let req = LoginRequest {
            server: server.clone(),
            account: account.clone(),
            password,
            remember_password,
            auto_login,
            agreed_terms: true,
        };
        let snap = {
            let mut core = self.lock_core()?;
            core.apply_remote_login(&req, &auth);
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
            }
            to_mobile_snapshot(&core)
        };
        let _ = session_store::save_login_meta(
            &self.data_dir,
            &PersistedLoginMeta {
                saved_server: snap.saved_server.clone(),
                saved_account: snap.saved_account.clone(),
                remember_password: snap.remember_password,
                auto_login: snap.auto_login,
                agreed_terms: true,
            },
        );
        if auto_login {
            let persisted = PersistedSession {
                server,
                username: account,
                access_token: login_dto.access_token,
                refresh_token: login_dto.refresh_token,
                pw_key_hex: encode_hex(&pw_key),
                remember_password: snap.remember_password,
                auto_login: true,
                cached_profile,
            };
            let _ = session_store::save_session(&self.data_dir, &machine_id, &persisted);
        } else {
            session_store::clear_session(&self.data_dir);
        }
        self.emit_stage("", "");
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn has_saved_session(&self) -> bool {
        let machine_id = match self.core.lock() {
            Ok(c) => c.device.machine_id.clone(),
            Err(_) => return false,
        };
        let Some(sess) = session_store::load_session(&self.data_dir, &machine_id) else {
            return false;
        };
        if !sess.auto_login || sess.pw_key_bytes().is_none() {
            return false;
        }
        if let Some(exp) = session_store::extract_token_exp_unix(&sess.refresh_token) {
            if stannum_protocol::now_unix_ms() / 1000 >= exp {
                return false;
            }
        }
        true
    }

    pub fn restore_session(&self) -> Result<MobileSnapshot, MobileError> {
        let machine_id = self.lock_core()?.device.machine_id.clone();
        let Some(mut saved) = session_store::load_session(&self.data_dir, &machine_id) else {
            return Ok(self.get_snapshot());
        };
        if !saved.auto_login {
            return Ok(self.get_snapshot());
        }
        let Some(pw_key) = saved.pw_key_bytes() else {
            session_store::clear_session(&self.data_dir);
            return Ok(self.get_snapshot());
        };
        if let Some(exp) = session_store::extract_token_exp_unix(&saved.refresh_token) {
            if stannum_protocol::now_unix_ms() / 1000 >= exp {
                session_store::clear_session(&self.data_dir);
                return Err(MobileError::AuthFailed {
                    detail: "登录已过期，请重新登录".to_string(),
                });
            }
        }

        let server = normalize_server_address(&saved.server);
        let (tls_verify, already_trusted, tls_policy) = {
            let core = self.lock_core()?;
            let trusted = core
                .has_trusted_cert_for_server(&server)
                .map_err(|e| MobileError::CertMismatch { detail: e })?;
            (
                core.settings.tls_verify,
                trusted,
                build_tls_policy(&core, &server)?,
            )
        };

        let probe = match self
            .rt
            .block_on(probe_server_hi(&server, &tls_policy, APP_VERSION_TAG, &machine_id))
        {
            Ok(p) => p,
            Err(detail) => {
                if let Ok(mut core) = self.core.lock() {
                    core.push_log("WARN", &format!("restore_session /api/hi error: {detail}"));
                }
                if tls_verify
                    && ((already_trusted && is_tls_security_mismatch(&detail))
                        || is_untrusted_cert_error(&detail))
                {
                    return Ok(self.get_snapshot());
                }
                // Transient offline startup: keep session.enc and hydrate cached profile.
                if let Some(cached) = saved.cached_profile.clone() {
                    if let Ok(mut sess) = self.session.lock() {
                        sess.server_addr = Some(server.clone());
                        sess.access_token = Some(saved.access_token.clone());
                        sess.refresh_token = Some(saved.refresh_token.clone());
                        sess.creds = Some(MobileCredentials {
                            server: server.clone(),
                            username: saved.username.clone(),
                            pw_key,
                            machine_id: machine_id.clone(),
                        });
                    }
                    let snap = {
                        let mut core = self.lock_core()?;
                        core.apply_restored_session(
                            &server,
                            &saved.username,
                            saved.remember_password,
                            true,
                            &cached,
                        );
                        to_mobile_snapshot(&core)
                    };
                    self.emit_snapshot(snap.clone());
                    return Ok(snap);
                }
                return Ok(self.get_snapshot());
            }
        };

        if probe.force_update {
            return Err(MobileError::ForceUpdateRequired {
                detail: probe
                    .update_message
                    .unwrap_or_else(|| "客户端版本过旧，请更新后重试".to_string()),
            });
        }

        let (mut status, mut env) = self
            .rt
            .block_on(tls_encrypted_request::<RemoteProfileView>(
                &server,
                &tls_policy,
                "GET",
                "/api/v1/profile",
                APP_VERSION_TAG,
                &machine_id,
                probe.clock_skew_ms,
                &probe.api_enc_pubkey,
                Some(&saved.access_token),
                b"",
            ))
            .map_err(|e| MobileError::ServerInvalid { detail: e })?;

        if status == 401 {
            let (r_status, r_env) = self
                .rt
                .block_on(tls_encrypted_post_json::<RefreshBody, RefreshTokenResponse>(
                    &server,
                    &tls_policy,
                    "/api/v1/auth/refresh",
                    APP_VERSION_TAG,
                    &machine_id,
                    probe.clock_skew_ms,
                    &probe.api_enc_pubkey,
                    None,
                    &RefreshBody {
                        refresh_token: saved.refresh_token.clone(),
                    },
                ))
                .map_err(|e| MobileError::ServerInvalid { detail: e })?;
            if r_status == 200 && r_env.status == ApiStatus::Success {
                if let Some(pair) = r_env.data {
                    saved.access_token = pair.access_token;
                    saved.refresh_token = pair.refresh_token;
                    let _ = session_store::save_session(&self.data_dir, &machine_id, &saved);
                    let retry = self
                        .rt
                        .block_on(tls_encrypted_request::<RemoteProfileView>(
                            &server,
                            &tls_policy,
                            "GET",
                            "/api/v1/profile",
                            APP_VERSION_TAG,
                            &machine_id,
                            probe.clock_skew_ms,
                            &probe.api_enc_pubkey,
                            Some(&saved.access_token),
                            b"",
                        ))
                        .map_err(|e| MobileError::ServerInvalid { detail: e })?;
                    status = retry.0;
                    env = retry.1;
                }
            } else {
                session_store::clear_session(&self.data_dir);
                let msg = r_env
                    .message
                    .unwrap_or_else(|| "登录已过期，请重新登录".to_string());
                return Err(if r_status == 403 {
                    MobileError::Banned { detail: msg }
                } else {
                    MobileError::AuthFailed { detail: msg }
                });
            }
        }

        if status == 401 || status == 403 {
            session_store::clear_session(&self.data_dir);
            let msg = env
                .message
                .unwrap_or_else(|| "登录已过期，请重新登录".to_string());
            return Err(if status == 403 {
                MobileError::Banned { detail: msg }
            } else {
                MobileError::AuthFailed { detail: msg }
            });
        }

        if status != 200 || env.status != ApiStatus::Success {
            if let Some(cached) = saved.cached_profile.clone() {
                if let Ok(mut sess) = self.session.lock() {
                    sess.server_addr = Some(server.clone());
                    sess.access_token = Some(saved.access_token.clone());
                    sess.refresh_token = Some(saved.refresh_token.clone());
                    sess.api_enc_pubkey = Some(probe.api_enc_pubkey);
                    sess.clock_skew_ms = probe.clock_skew_ms;
                    sess.creds = Some(MobileCredentials {
                        server: server.clone(),
                        username: saved.username.clone(),
                        pw_key,
                        machine_id: machine_id.clone(),
                    });
                }
                let snap = {
                    let mut core = self.lock_core()?;
                    core.apply_restored_session(
                        &server,
                        &saved.username,
                        saved.remember_password,
                        true,
                        &cached,
                    );
                    to_mobile_snapshot(&core)
                };
                self.emit_snapshot(snap.clone());
                return Ok(snap);
            }
            return Ok(self.get_snapshot());
        }

        let profile = env.data.ok_or_else(|| MobileError::ServerInvalid {
            detail: "服务端未返回用户资料".to_string(),
        })?;
        let cached = profile.to_cached_profile();
        saved.cached_profile = Some(cached.clone());
        let _ = session_store::save_session(&self.data_dir, &machine_id, &saved);

        if let Ok(mut sess) = self.session.lock() {
            sess.server_addr = Some(server.clone());
            sess.access_token = Some(saved.access_token.clone());
            sess.refresh_token = Some(saved.refresh_token.clone());
            sess.api_enc_pubkey = Some(probe.api_enc_pubkey);
            sess.clock_skew_ms = probe.clock_skew_ms;
            sess.creds = Some(MobileCredentials {
                server: server.clone(),
                username: saved.username.clone(),
                pw_key,
                machine_id,
            });
        }
        let snap = {
            let mut core = self.lock_core()?;
            core.apply_restored_session(
                &server,
                &saved.username,
                saved.remember_password,
                true,
                &cached,
            );
            to_mobile_snapshot(&core)
        };
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn register(
        &self,
        server: String,
        account: String,
        password: String,
        activation_code: String,
    ) -> Result<(), MobileError> {
        let raw_server = server.trim().to_string();
        let account = account.trim().to_string();
        let activation_code = activation_code.trim().to_string();
        if raw_server.is_empty() || account.chars().count() < 3 || password.len() < 8 || activation_code.is_empty() {
            return Err(MobileError::InvalidInput {
                detail: "请检查服务器地址、账号（>=3位）、密码（>=8位）和激活码".to_string(),
            });
        }
        let server = normalize_server_address(&raw_server);
        let (tls_verify, already_trusted, tls_policy, fp) = {
            let core = self.lock_core()?;
            let trusted = core
                .has_trusted_cert_for_server(&server)
                .map_err(|e| MobileError::CertMismatch { detail: e })?;
            (
                core.settings.tls_verify,
                trusted,
                build_tls_policy(&core, &server)?,
                core.device.machine_id.clone(),
            )
        };
        let probe = match self
            .rt
            .block_on(probe_server_hi(&server, &tls_policy, APP_VERSION_TAG, &fp))
        {
            Ok(p) => p,
            Err(detail) => {
                if tls_verify && already_trusted && is_tls_security_mismatch(&detail) {
                    return Err(MobileError::CertMismatch {
                        detail: "服务器证书与本地 certs/ 加密保存的证书不匹配，已拦截疑似中间人攻击"
                            .to_string(),
                    });
                }
                if tls_verify && !already_trusted && is_untrusted_cert_error(&detail) {
                    if let Ok(inspected) = self
                        .rt
                        .block_on(fetch_server_certificate(&server, APP_VERSION_TAG, &fp))
                    {
                        let fp_display = inspected.fingerprint_display.clone();
                        if let Ok(mut sess) = self.session.lock() {
                            sess.pending_certs.insert(server.clone(), inspected);
                        }
                        return Err(MobileError::CertTrustRequired {
                            detail: format!("首次连接请核对服务器证书指纹：{fp_display}"),
                        });
                    }
                }
                return Err(MobileError::ServerInvalid { detail });
            }
        };
        let body = RegisterBody {
            username: account,
            password,
            activation_code,
            device_hash: Some(fp.clone()),
            device_name: Some(self.device_name.clone()),
        };
        let (status, env) = self
            .rt
            .block_on(tls_encrypted_post_json::<RegisterBody, UserSummaryDto>(
                &server,
                &tls_policy,
                "/api/v1/auth/register",
                APP_VERSION_TAG,
                &fp,
                probe.clock_skew_ms,
                &probe.api_enc_pubkey,
                None,
                &body,
            ))
            .map_err(|e| MobileError::AuthFailed { detail: e })?;
        if status != 201 && status != 200 {
            return Err(MobileError::AuthFailed {
                detail: env
                    .message
                    .unwrap_or_else(|| format!("注册失败（HTTP {status}）")),
            });
        }
        Ok(())
    }

    pub fn logout(&self, clear_saved_password: bool) -> Result<MobileSnapshot, MobileError> {
        let _ = self.disconnect();
        let logout_ctx = {
            let mut sess = self.session.lock().map_err(|_| MobileError::StateError {
                detail: "会话锁不可用".to_string(),
            })?;
            let ctx = (
                sess.server_addr.clone(),
                sess.access_token.take(),
                sess.refresh_token.take(),
                sess.api_enc_pubkey,
                sess.clock_skew_ms,
            );
            sess.creds = None;
            ctx
        };
        if let (Some(server), Some(token), refresh_opt, Some(pk), skew) = logout_ctx {
            if let Ok((tls_policy, fp)) = self
                .lock_core()
                .and_then(|c| Ok((build_tls_policy(&c, &server)?, c.device.machine_id.clone())))
            {
                let _ = self.rt.block_on(tls_encrypted_post_json::<LogoutBody, serde_json::Value>(
                    &server,
                    &tls_policy,
                    "/api/v1/auth/logout",
                    APP_VERSION_TAG,
                    &fp,
                    skew,
                    &pk,
                    Some(&token),
                    &LogoutBody {
                        refresh_token: refresh_opt,
                    },
                ));
            }
        }
        session_store::clear_session(&self.data_dir);
        let snap = {
            let mut core = self.lock_core()?;
            core.logout(clear_saved_password);
            to_mobile_snapshot(&core)
        };
        if clear_saved_password {
            session_store::clear_login_meta(&self.data_dir);
        } else {
            let _ = session_store::save_login_meta(
                &self.data_dir,
                &PersistedLoginMeta {
                    saved_server: snap.saved_server.clone(),
                    saved_account: snap.saved_account.clone(),
                    remember_password: snap.remember_password,
                    auto_login: snap.auto_login,
                    agreed_terms: true,
                },
            );
        }
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn change_password(&self, new_password: String) -> Result<(), MobileError> {
        if new_password.len() < 8
            || !new_password.chars().any(|c| c.is_ascii_alphabetic())
            || !new_password.chars().any(|c| c.is_ascii_digit())
        {
            return Err(MobileError::InvalidInput {
                detail: "新密码需至少 8 位且同时包含字母与数字".to_string(),
            });
        }
        let body = ChangePasswordBody {
            current_password: String::new(),
            new_password: new_password.clone(),
            confirm_password: new_password,
        };
        let _: serde_json::Value =
            self.api_write_required("POST", "/api/v1/auth/password", Some(&body))?;
        let (username, machine_id) = {
            let core = self.lock_core()?;
            (core.profile.username.clone(), core.device.machine_id.clone())
        };
        let new_pw_key = derive_password_key(&username, &body.new_password);
        if let Ok(mut sess) = self.session.lock() {
            if let Some(ref mut creds) = sess.creds {
                creds.pw_key = new_pw_key;
            }
        }
        if let Some(mut saved) = session_store::load_session(&self.data_dir, &machine_id) {
            saved.pw_key_hex = encode_hex(&new_pw_key);
            let _ = session_store::save_session(&self.data_dir, &machine_id, &saved);
        }
        Ok(())
    }

    pub fn unbind_device(&self) -> Result<MobileSnapshot, MobileError> {
        let res: UnbindResultDto = self
            .api_write_required::<serde_json::Value, UnbindResultDto>(
                "POST",
                "/api/v1/devices/unbind",
                None,
            )?;
        let _ = self.disconnect();
        session_store::clear_session(&self.data_dir);
        let snap = {
            let mut core = self.lock_core()?;
            core.apply_remote_unbind(res.unbind_remaining, res.unbind_quota);
            to_mobile_snapshot(&core)
        };
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn check_update(
        &self,
        server_override: Option<String>,
    ) -> Result<MobileUpdateCheck, MobileError> {
        let raw_server = server_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                self.session
                    .lock()
                    .ok()
                    .and_then(|s| s.server_addr.clone())
            })
            .or_else(|| {
                self.core
                    .lock()
                    .ok()
                    .map(|c| c.login_prefs.saved_server.clone())
                    .filter(|s| !s.trim().is_empty())
            })
            .ok_or_else(|| MobileError::InvalidInput {
                detail: "请先输入或登录服务器".to_string(),
            })?;
        let server = normalize_server_address(&raw_server);
        let (tls_policy, machine_id) = {
            let core = self.lock_core()?;
            (
                build_tls_policy(&core, &server)?,
                core.device.machine_id.clone(),
            )
        };
        let info = self
            .rt
            .block_on(fetch_server_update_version(
                &server,
                &tls_policy,
                APP_VERSION_TAG,
                &machine_id,
            ))
            .map_err(|e| MobileError::ServerInvalid { detail: e })?;

        let required = if info.required_client_version.trim().is_empty() {
            info.latest_client_version.clone()
        } else {
            info.required_client_version.clone()
        };
        let cmp = compare_versions(&required, APP_VERSION_TAG);
        let (action, has_update, force_update, message) = match cmp {
            Some(Ordering::Greater) => (
                "upgrade".to_string(),
                true,
                true,
                format!("检测到服务端要求版本 {required}，当前为 {APP_VERSION_TAG}，请下载更新"),
            ),
            Some(Ordering::Less) => (
                "downgrade".to_string(),
                true,
                true,
                format!("服务端当前要求版本 {required}，低于客户端 {APP_VERSION_TAG}"),
            ),
            Some(Ordering::Equal) => (
                "none".to_string(),
                false,
                false,
                format!("当前已是最新且兼容的版本（{APP_VERSION_TAG}）"),
            ),
            None => (
                "none".to_string(),
                false,
                false,
                format!("无法比较版本（服务端 {required} / 客户端 {APP_VERSION_TAG}）"),
            ),
        };
        let target = if required.trim().is_empty() {
            info.latest_client_version.clone()
        } else {
            required.clone()
        };
        Ok(MobileUpdateCheck {
            action,
            has_update,
            force_update,
            current_version: APP_VERSION_TAG.to_string(),
            required_version: required,
            latest_version: info.latest_client_version,
            server_version: info.server_version,
            server_download_available: info.download_available,
            message,
            release_url: format!(
                "https://github.com/HuMoLix/StannumSSLVPN/releases/tag/{target}"
            ),
        })
    }

    /// Stage 1 for Android `VpnService`: dials the encrypted gateway and returns assigned
    /// IP/DNS/MTU/routes so Kotlin can call `VpnService.Builder.establish()`.
    pub fn dial_tunnel(&self) -> Result<MobileAssignedTunnel, MobileError> {
        let creds = self
            .session
            .lock()
            .ok()
            .and_then(|s| s.creds.clone())
            .ok_or_else(|| MobileError::AuthFailed {
                detail: "请先登录服务器".to_string(),
            })?;
        let (tls_policy, mtu, engine) = {
            let mut core = self.lock_core()?;
            let snap = {
                let policy = build_tls_policy(&core, &creds.server)?;
                let m = core.settings.effective_mtu();
                let eng = core.settings.tunnel_engine;
                core.apply_remote_connecting();
                (policy, m, eng, to_mobile_snapshot(&core))
            };
            self.emit_snapshot(snap.3);
            (snap.0, snap.1, snap.2)
        };

        self.emit_stage("checking_adapter", "正在检查虚拟网卡");
        self.emit_stage("fetching_config", "正在获取配置");
        self.emit_stage("building_tunnel", "正在建立隧道");
        let dial_cfg = TunnelDialConfig {
            server: creds.server.clone(),
            username: creds.username.clone(),
            pw_key: creds.pw_key,
            machine_id: creds.machine_id.clone(),
            requested_mtu: mtu,
            enable_padding: true,
            tls_policy,
            allow_tcp_fallback: true,
            configure_routes: false,
            engine,
        };
        let dialed = self.rt.block_on(dial_tunnel(&dial_cfg)).map_err(|e| {
            if let Ok(mut core) = self.core.lock() {
                core.apply_remote_disconnected(&e, false);
                self.emit_snapshot(to_mobile_snapshot(&core));
            }
            self.emit_stage("", "");
            MobileError::TunnelFailed { detail: e }
        })?;
        let assigned = dialed.assigned().clone();
        let protocol_label = dialed.protocol_label();
        if let Ok(mut sess) = self.session.lock() {
            if let Some(prev) = sess.pending_dial.replace(dialed) {
                prev.abort();
            }
        }
        Ok(MobileAssignedTunnel {
            virtual_ip: assigned.virtual_ip,
            prefix_len: assigned.prefix_len,
            gateway_ip: assigned.gateway_ip,
            dns_servers: assigned.dns_servers,
            mtu: assigned.mtu,
            routes: assigned.routes,
            protocol_label,
        })
    }

    /// Stage 2 for Android `VpnService`: transfers ownership of a detached TUN fd from
    /// `ParcelFileDescriptor.detachFd()` into the shared `stannum-core` packet pump.
    pub fn attach_tun_fd(&self, raw_fd: i32) -> Result<MobileSnapshot, MobileError> {
        let dialed = self
            .session
            .lock()
            .ok()
            .and_then(|mut s| s.pending_dial.take())
            .ok_or_else(|| MobileError::StateError {
                detail: "没有待接管的隧道握手会话".to_string(),
            })?;
        self.emit_stage("configuring_adapter", "正在配置网卡");
        let (ev_tx, mut ev_rx) = mpsc::channel::<TunnelEvent>(128);
        let handle = self
            .rt
            .block_on(attach_raw_fd_and_start(dialed, raw_fd, ev_tx))
            .map_err(|e| {
                if let Ok(mut core) = self.core.lock() {
                    core.apply_remote_disconnected(&e, false);
                    self.emit_snapshot(to_mobile_snapshot(&core));
                }
                self.emit_stage("", "");
                MobileError::TunnelFailed { detail: e }
            })?;
        let handle = Arc::new(handle);
        if let Ok(mut sess) = self.session.lock() {
            sess.active_handle = Some(handle);
        }

        let core_ref = self.core.clone();
        let sess_ref = self.session.clone();
        let listener_ref = self.listener.clone();
        self.rt.spawn(async move {
            while let Some(ev) = ev_rx.recv().await {
                match ev {
                    TunnelEvent::Connected {
                        protocol_label,
                        auth,
                        assigned,
                        ..
                    } => {
                        let snap = core_ref.lock().ok().map(|mut c| {
                            c.apply_remote_connected(&protocol_label, &auth, &assigned);
                            to_mobile_snapshot(&c)
                        });
                        if let (Some(s), Ok(l)) = (snap, listener_ref.lock()) {
                            if let Some(cb) = l.as_ref() {
                                cb.on_stage("connected".to_string(), "成功连接".to_string());
                                cb.on_snapshot(s);
                            }
                        }
                    }
                    TunnelEvent::Telemetry(tel) => {
                        let snap = core_ref.lock().ok().map(|mut c| {
                            c.apply_remote_telemetry(&tel);
                            to_mobile_snapshot(&c)
                        });
                        if let (Some(s), Ok(l)) = (snap, listener_ref.lock()) {
                            if let Some(cb) = l.as_ref() {
                                cb.on_snapshot(s);
                            }
                        }
                    }
                    TunnelEvent::QuotaUpdated(q) => {
                        let snap = core_ref.lock().ok().map(|mut c| {
                            c.apply_remote_quota(&q);
                            to_mobile_snapshot(&c)
                        });
                        if let (Some(s), Ok(l)) = (snap, listener_ref.lock()) {
                            if let Some(cb) = l.as_ref() {
                                cb.on_snapshot(s);
                            }
                        }
                    }
                    TunnelEvent::Kicked(reason) => {
                        if let Ok(mut s) = sess_ref.lock() {
                            s.active_handle = None;
                        }
                        let snap = core_ref.lock().ok().map(|mut c| {
                            c.apply_remote_disconnected(&reason, false);
                            to_mobile_snapshot(&c)
                        });
                        if let Ok(l) = listener_ref.lock() {
                            if let Some(cb) = l.as_ref() {
                                if let Some(s) = snap {
                                    cb.on_snapshot(s);
                                }
                                cb.on_disconnected(reason, false);
                            }
                        }
                        break;
                    }
                    TunnelEvent::Disconnected { reason, unexpected } => {
                        if let Ok(mut s) = sess_ref.lock() {
                            s.active_handle = None;
                        }
                        let snap = core_ref.lock().ok().map(|mut c| {
                            c.apply_remote_disconnected(&reason, false);
                            to_mobile_snapshot(&c)
                        });
                        if let Ok(l) = listener_ref.lock() {
                            if let Some(cb) = l.as_ref() {
                                if let Some(s) = snap {
                                    cb.on_snapshot(s);
                                }
                                cb.on_disconnected(reason, unexpected);
                            }
                        }
                        break;
                    }
                }
            }
        });
        Ok(self.get_snapshot())
    }

    pub fn abort_pending_dial(&self) {
        if let Ok(mut sess) = self.session.lock() {
            if let Some(d) = sess.pending_dial.take() {
                d.abort();
            }
        }
        if let Ok(mut core) = self.core.lock() {
            core.apply_remote_disconnected("VPN 授权已取消", false);
            self.emit_snapshot(to_mobile_snapshot(&core));
        }
        self.emit_stage("", "");
    }

    pub fn disconnect(&self) -> MobileSnapshot {
        let (pending, active) = match self.session.lock() {
            Ok(mut sess) => (sess.pending_dial.take(), sess.active_handle.take()),
            Err(_) => (None, None),
        };
        if let Some(d) = pending {
            d.abort();
        }
        if let Some(h) = active {
            self.rt.block_on(h.disconnect());
        }
        let snap = match self.core.lock() {
            Ok(mut core) => {
                core.apply_remote_disconnected("隧道已销毁", false);
                to_mobile_snapshot(&core)
            }
            Err(_) => to_mobile_snapshot(&CoreState::default()),
        };
        self.emit_stage("", "");
        self.emit_snapshot(snap.clone());
        snap
    }

    pub fn update_settings(
        &self,
        engine: MobileTunnelEngine,
        tunnel_mode: MobileTunnelMode,
        tls_verify: bool,
        auto_reconnect: bool,
        mtu_optimize: bool,
        language: String,
    ) -> Result<MobileSnapshot, MobileError> {
        let snap = {
            let mut core = self.lock_core()?;
            let mut next = core.settings.clone();
            let target_engine: TunnelEngine = engine.into();
            if target_engine != core.settings.tunnel_engine
                && core.connection.status != ConnectionStatus::Offline
            {
                return Err(MobileError::InvalidInput {
                    detail: "仅允许在未连接状态下切换隧道引擎".to_string(),
                });
            }
            next.tunnel_engine = target_engine;
            next.tunnel_mode = tunnel_mode.into();
            next.tls_verify = tls_verify;
            next.auto_reconnect = auto_reconnect;
            next.network_optimize_mtu = mtu_optimize;
            next.language = language;
            core.update_settings(next)
                .map_err(|e| MobileError::InvalidInput { detail: e })?;
            to_mobile_snapshot(&core)
        };
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn remove_server_history(&self, host: String) -> MobileSnapshot {
        let snap = match self.core.lock() {
            Ok(mut core) => {
                core.remove_server_history(&host);
                to_mobile_snapshot(&core)
            }
            Err(_) => to_mobile_snapshot(&CoreState::default()),
        };
        self.emit_snapshot(snap.clone());
        snap
    }

    pub fn get_pending_cert_challenge(&self, server: String) -> Option<MobileCertChallenge> {
        let key = normalize_server_address(&server);
        self.session
            .lock()
            .ok()
            .and_then(|s| s.pending_certs.get(&key).map(to_mobile_cert_challenge))
    }

    pub fn trust_server_certificate(
        &self,
        server: String,
        expected_spki_sha256: String,
    ) -> Result<MobileSnapshot, MobileError> {
        let key = normalize_server_address(&server);
        let inspected = {
            let mut sess = self.session.lock().map_err(|_| MobileError::StateError {
                detail: "会话锁不可用".to_string(),
            })?;
            sess.pending_certs
                .remove(&key)
                .ok_or_else(|| MobileError::InvalidInput {
                    detail: "待确认的服务器证书已过期，请重试".to_string(),
                })?
        };
        if !inspected
            .spki_sha256
            .eq_ignore_ascii_case(expected_spki_sha256.trim())
        {
            return Err(MobileError::CertMismatch {
                detail: "待确认的服务器证书指纹不匹配，已拒绝保存".to_string(),
            });
        }
        let snap = {
            let mut core = self.lock_core()?;
            core.trust_server_certificate(inspected)
                .map_err(|e| MobileError::StateError { detail: e })?;
            to_mobile_snapshot(&core)
        };
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn reject_server_certificate(&self, server: String) {
        let key = normalize_server_address(&server);
        if let Ok(mut sess) = self.session.lock() {
            sess.pending_certs.remove(&key);
        }
    }

    pub fn set_debug_mode(&self, enabled: bool) -> Result<MobileSnapshot, MobileError> {
        let snap = {
            let mut core = self.lock_core()?;
            let mut next = core.settings.clone();
            next.debug_mode = enabled;
            core.update_settings(next)
                .map_err(|e| MobileError::InvalidInput { detail: e })?;
            to_mobile_snapshot(&core)
        };
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn update_split_rules(
        &self,
        default_action: MobileProxyMode,
        rules: Vec<MobileSplitRule>,
    ) -> Result<MobileSnapshot, MobileError> {
        let snap = {
            let mut core = self.lock_core()?;
            let mut next = core.settings.clone();
            next.split_default_action = default_action.into();
            next.split_rules = rules
                .into_iter()
                .map(|r| AppSplitRule {
                    id: r.id,
                    name: r.name,
                    applications: r.applications,
                    action: r.action.into(),
                    enabled: r.enabled,
                })
                .collect();
            core.update_settings(next)
                .map_err(|e| MobileError::InvalidInput { detail: e })?;
            to_mobile_snapshot(&core)
        };
        self.emit_snapshot(snap.clone());
        Ok(snap)
    }

    pub fn get_admin_snapshot(&self) -> Result<MobileAdminSnapshot, MobileError> {
        self.fetch_admin_snapshot_impl()
    }

    pub fn admin_generate_licenses(
        &self,
        count: u32,
        duration_days: u32,
        quota_gb: u32,
        unlimited_duration: bool,
        unlimited_traffic: bool,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_generate_licenses_impl(
            count,
            duration_days,
            quota_gb,
            unlimited_duration,
            unlimited_traffic,
        )
    }

    pub fn admin_revoke_license(&self, code: String) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_revoke_license_impl(code)
    }

    pub fn admin_delete_license(&self, code: String) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_delete_license_impl(code)
    }

    pub fn admin_edit_user(
        &self,
        username: String,
        role: String,
        days_remaining: Option<i32>,
        new_password: Option<String>,
        speed_limit_override_mbs: Option<i32>,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_edit_user_impl(
            username,
            role,
            days_remaining,
            new_password,
            speed_limit_override_mbs,
        )
    }

    pub fn admin_get_user_detail(
        &self,
        username: String,
    ) -> Result<MobileAdminUserDetail, MobileError> {
        self.admin_get_user_detail_impl(username)
    }

    pub fn admin_revoke_user_license(
        &self,
        username: String,
        code: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_revoke_user_license_impl(username, code)
    }

    pub fn admin_reset_user(
        &self,
        username: String,
        reset_traffic: bool,
        reset_duration: bool,
        reset_devices: bool,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_reset_user_impl(username, reset_traffic, reset_duration, reset_devices)
    }

    pub fn admin_toggle_user_device_ban(
        &self,
        username: String,
        device_hash: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_toggle_user_device_ban_impl(username, device_hash)
    }

    pub fn admin_remove_user_device(
        &self,
        username: String,
        device_hash: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_remove_user_device_impl(username, device_hash)
    }

    pub fn admin_toggle_user_status(
        &self,
        username: String,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_toggle_user_status_impl(username)
    }

    pub fn admin_kick_user(&self, username: String) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_kick_user_impl(username)
    }

    pub fn admin_update_dns(
        &self,
        dns_servers: Vec<String>,
    ) -> Result<MobileAdminSnapshot, MobileError> {
        self.admin_update_dns_impl(dns_servers)
    }

    pub fn admin_get_traffic_analytics(
        &self,
        range: String,
    ) -> Result<MobileTrafficAnalytics, MobileError> {
        self.admin_get_traffic_analytics_impl(range)
    }

    pub fn admin_get_behavior_audit(
        &self,
        username: Option<String>,
        range: String,
        query: Option<String>,
        limit: u32,
    ) -> Result<MobileBehaviorAuditResponse, MobileError> {
        self.admin_get_behavior_audit_impl(username, range, query, limit)
    }

    pub fn export_logs(&self) -> Result<String, MobileError> {
        let mut core = self.lock_core()?;
        core.export_logs()
            .map(|r| r.path)
            .map_err(|e| MobileError::StateError { detail: e })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("stannum-android-ffi-{label}-{nanos}"))
    }

    #[test]
    fn mobile_client_persists_settings_and_aligns_version() {
        let root = temp_dir("settings");
        let data = root.join("data");
        let logs = root.join("logs");
        let client = StannumMobileClient::new(
            data.to_string_lossy().to_string(),
            logs.to_string_lossy().to_string(),
            "SN-AND-0123456789ABCDEF0123456789ABCDEF".to_string(),
            "Pixel 9 Pro".to_string(),
        );
        assert_eq!(client.app_version_tag(), APP_VERSION_TAG);
        let init = client.get_snapshot();
        assert_eq!(init.machine_id, "SN-AND-0123456789ABCDEF0123456789ABCDEF");
        assert_eq!(init.engine, MobileTunnelEngine::Stp);
        assert_eq!(init.tunnel_mode, MobileTunnelMode::Global);

        let updated = client
            .update_settings(
                MobileTunnelEngine::Wg,
                MobileTunnelMode::Rule,
                false,
                true,
                true,
                "en-US".to_string(),
            )
            .expect("offline engine switch must succeed");
        assert_eq!(updated.engine, MobileTunnelEngine::Wg);
        assert_eq!(updated.tunnel_mode, MobileTunnelMode::Rule);
        assert!(!updated.tls_verify);
        assert!(updated.auto_reconnect);
        assert!(updated.mtu_optimize);

        // Reload in a fresh client instance to verify persistence under data_dir.
        let reloaded = StannumMobileClient::new(
            data.to_string_lossy().to_string(),
            logs.to_string_lossy().to_string(),
            "SN-AND-0123456789ABCDEF0123456789ABCDEF".to_string(),
            "Pixel 9 Pro".to_string(),
        );
        let snap2 = reloaded.get_snapshot();
        assert_eq!(snap2.engine, MobileTunnelEngine::Wg);
        assert_eq!(snap2.tunnel_mode, MobileTunnelMode::Rule);
        assert!(!snap2.tls_verify);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mobile_client_rejects_engine_switch_when_connected() {
        let root = temp_dir("lock");
        let client = StannumMobileClient::new(
            root.join("data").to_string_lossy().to_string(),
            root.join("logs").to_string_lossy().to_string(),
            "SN-AND-TEST".to_string(),
            "Pixel 9".to_string(),
        );
        client.lock_core().unwrap().connection.status = ConnectionStatus::Online;
        let err = client.update_settings(
            MobileTunnelEngine::Wg,
            MobileTunnelMode::Global,
            true,
            false,
            false,
            "system".to_string(),
        );
        assert!(matches!(err, Err(MobileError::InvalidInput { .. })));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mobile_client_trusts_encrypts_and_persists_certs() {
        let root = temp_dir("certs");
        let data = root.join("data");
        let logs = root.join("logs");
        let client = StannumMobileClient::new(
            data.to_string_lossy().to_string(),
            logs.to_string_lossy().to_string(),
            "SN-AND-CERTS".to_string(),
            "Pixel 9".to_string(),
        );
        let cert_hex = stannum_protocol::encode_hex(&[0x11; 32]).to_ascii_uppercase();
        let spki_hex = stannum_protocol::encode_hex(&[0x77; 32]).to_ascii_uppercase();
        let inspected = InspectedServerCert {
            server: "192.168.100.10:4433".to_string(),
            server_name: "Branch".to_string(),
            subject: "CN=Branch".to_string(),
            issuer: "CN=Stannum Private Root CA".to_string(),
            not_before: "2027-01-01 00:00:00 UTC".to_string(),
            not_after: "2028-01-01 00:00:00 UTC".to_string(),
            sans: vec!["192.168.100.10".to_string()],
            cert_sha256: cert_hex,
            spki_sha256: spki_hex.clone(),
            fingerprint_display: stannum_protocol::format_short_fingerprint(&spki_hex),
            leaf_cert_der: vec![0x30, 0x82, 0x01, 0x00],
            chain_pem: "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n".to_string(),
        };
        client
            .session
            .lock()
            .unwrap()
            .pending_certs
            .insert("192.168.100.10:4433".to_string(), inspected);
        assert!(client
            .get_pending_cert_challenge("192.168.100.10:4433".to_string())
            .is_some());

        let _snap = client
            .trust_server_certificate("192.168.100.10:4433".to_string(), spki_hex)
            .expect("trust cert");
        assert!(root.join("certs").join("index.sidx").exists());

        let reloaded = StannumMobileClient::new(
            data.to_string_lossy().to_string(),
            logs.to_string_lossy().to_string(),
            "SN-AND-CERTS".to_string(),
            "Pixel 9".to_string(),
        );
        assert!(reloaded
            .lock_core()
            .unwrap()
            .has_trusted_cert_for_server("192.168.100.10:4433")
            .unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mobile_client_tracks_persisted_auto_login_session() {
        let root = temp_dir("session");
        let data = root.join("data");
        let logs = root.join("logs");
        let mid = "SN-AND-SESSION-001".to_string();

        let client = StannumMobileClient::new(
            data.to_string_lossy().to_string(),
            logs.to_string_lossy().to_string(),
            mid.clone(),
            "Pixel 9".to_string(),
        );
        assert!(!client.has_saved_session());

        // Valid future refresh_token exp (eyJleHAiOjIwMDAwMDAwMDB9 = {"exp":2000000000}).
        let saved = PersistedSession {
            server: "192.168.233.10:4433".to_string(),
            username: "alice".to_string(),
            access_token: "acc.sig".to_string(),
            refresh_token: "eyJleHAiOjIwMDAwMDAwMDB9.sig".to_string(),
            pw_key_hex: encode_hex(&[0x42; 32]),
            remember_password: true,
            auto_login: true,
            cached_profile: None,
        };
        session_store::save_session(&data, &mid, &saved).unwrap();

        let reloaded = StannumMobileClient::new(
            data.to_string_lossy().to_string(),
            logs.to_string_lossy().to_string(),
            mid.clone(),
            "Pixel 9".to_string(),
        );
        assert!(reloaded.has_saved_session());
        let snap = reloaded.get_snapshot();
        assert!(snap.auto_login);
        assert_eq!(snap.saved_account, "alice");
        assert_eq!(snap.saved_server, "192.168.233.10:4433");

        // Expired refresh_token must return false from has_saved_session.
        let expired = PersistedSession {
            server: saved.server.clone(),
            username: saved.username.clone(),
            access_token: saved.access_token.clone(),
            refresh_token: "eyJleHAiOjEwMDAwMDAwMDB9.sig".to_string(),
            pw_key_hex: saved.pw_key_hex.clone(),
            remember_password: saved.remember_password,
            auto_login: saved.auto_login,
            cached_profile: saved.cached_profile.clone(),
        };
        session_store::save_session(&data, &mid, &expired).unwrap();
        assert!(!reloaded.has_saved_session());

        session_store::clear_session(&data);
        assert!(!reloaded.has_saved_session());
        let _ = fs::remove_dir_all(&root);
    }
}
