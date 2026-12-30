use stannum_app::ReleaseProvider;
use stannum_domain::{now_unix_secs, ReleaseCheckInfo, ServerHiInfo};
use stannum_protocol::{PROTOCOL_VERSION, STANNUM_PROTOCOL_NAME, STANNUM_SERVER_SERVICE};

use crate::config::ServerConfig;

pub struct ConfigReleaseProvider {
    server_name: String,
    server_version: String,
    min_client_version: String,
    latest_client_version: String,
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
        Self {
            server_name: cfg.server_name.clone(),
            server_version: cfg.server_version.clone(),
            min_client_version: cfg.min_client_version.clone(),
            latest_client_version: cfg.latest_client_version.clone(),
            transports,
        }
    }
}

impl ReleaseProvider for ConfigReleaseProvider {
    fn server_hi(&self) -> ServerHiInfo {
        ServerHiInfo {
            service: STANNUM_SERVER_SERVICE.to_string(),
            protocol: STANNUM_PROTOCOL_NAME.to_string(),
            protocol_version: PROTOCOL_VERSION,
            server_version: self.server_version.clone(),
            min_client_version: self.min_client_version.clone(),
            latest_client_version: self.latest_client_version.clone(),
            transports: self.transports.clone(),
            server_name: self.server_name.clone(),
            server_time_unix: now_unix_secs(),
        }
    }

    fn check_update(&self, client_version: &str) -> ReleaseCheckInfo {
        let force_update = is_older(client_version, &self.min_client_version);
        let has_update = is_older(client_version, &self.latest_client_version);
        let message = if force_update {
            format!(
                "客户端版本过低（当前 {client_version}，最低要求 {}），请更新",
                self.min_client_version
            )
        } else if has_update {
            format!(
                "发现新版本 {}（当前 {client_version}）",
                self.latest_client_version
            )
        } else {
            format!("当前已是最新版本 {client_version}")
        };
        ReleaseCheckInfo {
            has_update,
            current_version: client_version.to_string(),
            latest_version: self.latest_client_version.clone(),
            min_client_version: self.min_client_version.clone(),
            force_update,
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
