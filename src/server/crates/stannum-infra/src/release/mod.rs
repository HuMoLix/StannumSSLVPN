use stannum_app::ReleaseProvider;
use stannum_domain::{ClientVersionContext, ReleaseCheckInfo, ServerHiInfo};
use stannum_protocol::{now_unix_ms, PROTOCOL_VERSION, STANNUM_PROTOCOL_NAME, STANNUM_SERVER_SERVICE};

use crate::config::ServerConfig;

pub struct ConfigReleaseProvider {
    server_name: String,
    server_version: String,
    min_client_version: String,
    latest_client_version: String,
    required_client_version: String,
    force_update_below_latest: bool,
    transports: Vec<String>,
}

impl ConfigReleaseProvider {
    pub fn from_config(cfg: &ServerConfig) -> Self {
        let mut transports = Vec::new();
        if cfg.enable_quic {
            transports.push("quic".to_string());
        }
        if cfg.enable_tls_tcp {
            transports.push("tls-tcp".to_string());
        }
        if cfg.enable_quic || cfg.enable_tls_tcp {
            transports.push("wg-obfs".to_string());
        }
        let required_client_version = if cfg.required_client_version.trim().is_empty() {
            cfg.latest_client_version.clone()
        } else {
            cfg.required_client_version.clone()
        };
        Self {
            server_name: cfg.server_name.clone(),
            server_version: cfg.server_version.clone(),
            min_client_version: cfg.min_client_version.clone(),
            latest_client_version: cfg.latest_client_version.clone(),
            required_client_version,
            force_update_below_latest: cfg.force_update_below_latest,
            transports,
        }
    }

    fn evaluate_version(&self, ctx: &ClientVersionContext) -> (bool, bool, Option<String>, String) {
        let client_ver = ctx.client_version.trim();
        if let Some(pv) = ctx.protocol_version {
            if pv != PROTOCOL_VERSION {
                return (
                    true,
                    true,
                    Some("protocol_mismatch".to_string()),
                    format!(
                        "协议版本不匹配（客户端 v{pv}，服务器要求 v{PROTOCOL_VERSION}），请立即更新客户端"
                    ),
                );
            }
        }
        if !self.min_client_version.trim().is_empty()
            && is_older(client_ver, &self.min_client_version)
        {
            return (
                true,
                true,
                Some("version_too_old".to_string()),
                format!(
                    "客户端版本过低（当前 {client_ver}，最低要求 {}），请立即更新客户端",
                    self.min_client_version
                ),
            );
        }
        if self.force_update_below_latest
            && !self.latest_client_version.trim().is_empty()
            && is_older(client_ver, &self.latest_client_version)
        {
            return (
                true,
                true,
                Some("policy_required".to_string()),
                format!(
                    "服务器已启用强制更新策略（当前 {client_ver}，目标版本 {}），请立即更新客户端",
                    self.latest_client_version
                ),
            );
        }
        if !self.latest_client_version.trim().is_empty()
            && is_older(client_ver, &self.latest_client_version)
        {
            return (
                true,
                false,
                None,
                format!(
                    "发现推荐更新版本 {}（当前 {client_ver}）",
                    self.latest_client_version
                ),
            );
        }
        (
            false,
            false,
            None,
            format!("当前已是最新版本 {client_ver}"),
        )
    }
}

impl ReleaseProvider for ConfigReleaseProvider {
    fn server_hi(&self, ctx: &ClientVersionContext) -> ServerHiInfo {
        let now = now_unix_ms();
        let clock_skew_ms = ctx.timestamp_ms.map(|ts| now as i64 - ts as i64).unwrap_or(0);
        let (update_available, force_update, force_update_reason, msg) =
            self.evaluate_version(ctx);
        ServerHiInfo {
            service: STANNUM_SERVER_SERVICE.to_string(),
            protocol: STANNUM_PROTOCOL_NAME.to_string(),
            protocol_version: PROTOCOL_VERSION,
            server_version: self.server_version.clone(),
            min_client_version: self.min_client_version.clone(),
            latest_client_version: self.latest_client_version.clone(),
            required_client_version: self.required_client_version.clone(),
            transports: self.transports.clone(),
            server_name: self.server_name.clone(),
            server_time_ms: now,
            update_available,
            force_update,
            force_update_reason,
            update_message: update_available.then_some(msg),
            clock_skew_ms,
        }
    }

    fn check_update(&self, ctx: &ClientVersionContext) -> ReleaseCheckInfo {
        let (has_update, force_update, force_update_reason, message) = self.evaluate_version(ctx);
        ReleaseCheckInfo {
            has_update,
            current_version: ctx.client_version.clone(),
            latest_version: self.latest_client_version.clone(),
            min_client_version: self.min_client_version.clone(),
            protocol_version: PROTOCOL_VERSION,
            force_update,
            force_update_reason,
            message,
        }
    }
}

fn parse_comparable(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim();
    if let Some(body) = clean.strip_prefix('v') {
        if body.len() == 13
            && body.as_bytes()[..12].iter().all(|b| b.is_ascii_digit())
            && body.as_bytes()[12].is_ascii_lowercase()
        {
            let year: u64 = body[0..4].parse().ok()?;
            let month: u64 = body[4..6].parse().ok()?;
            let day: u64 = body[6..8].parse().ok()?;
            let hour: u64 = body[8..10].parse().ok()?;
            let min: u64 = body[10..12].parse().ok()?;
            let letter = u64::from(body.as_bytes()[12] - b'a');
            return Some((year, month * 100 + day, (hour * 100 + min) * 26 + letter));
        }
    }
    let sem = clean.strip_prefix('v').unwrap_or(clean).split('-').next()?;
    let mut parts = sem.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next()?.parse().ok()?;
    let patch: u64 = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

fn is_older(current: &str, target: &str) -> bool {
    match (parse_comparable(current), parse_comparable(target)) {
        (Some(a), Some(b)) => a < b,
        _ => false,
    }
}
