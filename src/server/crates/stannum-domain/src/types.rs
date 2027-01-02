use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const GIB: i128 = 1024 * 1024 * 1024;
pub const TIB: i128 = 1024 * GIB;
pub const PIB: i128 = 1024 * TIB;

/// Threshold above which UI displays the infinite symbol (`> 1000 TB`).
pub const INFINITE_TRAFFIC_THRESHOLD_BYTES: i128 = 1000 * TIB;
/// Traffic added when redeeming an "unlimited traffic" activation code (`9999 TB`).
pub const LICENSE_UNLIMITED_TRAFFIC_BYTES: i128 = 9999 * TIB;
/// Initial traffic quota assigned to the Super Admin (`9999 PB`).
pub const SUPER_ADMIN_TRAFFIC_BYTES: i128 = 9999 * PIB;

/// Threshold above which UI displays the infinite symbol (`> 1000 Years`).
pub const INFINITE_DURATION_THRESHOLD_DAYS: i32 = 1000 * 365;
/// Duration added for "unlimited duration" licenses and Super Admin (`9999 Years`).
pub const UNLIMITED_DURATION_DAYS: i32 = 9999 * 365;

pub const DEFAULT_NEW_USER_QUOTA_BYTES: i128 = 50 * GIB;

pub fn is_infinite_duration(days: i32) -> bool {
    days > INFINITE_DURATION_THRESHOLD_DAYS
}

pub fn is_infinite_traffic(bytes: i128) -> bool {
    bytes > INFINITE_TRAFFIC_THRESHOLD_BYTES
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn format_clock_label() -> String {
    let secs = now_unix_secs() + 8 * 3600;
    let tod = secs % 86_400;
    let h = tod / 3600;
    let m = (tod % 3600) / 60;
    let s = tod % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

pub fn format_datetime_now() -> String {
    let secs = now_unix_secs() + 8 * 3600;
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let tod = secs % 86_400;
    let hh = tod / 3600;
    let mm = (tod % 3600) / 60;
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}")
}

pub fn format_datetime_from_unix_secs(unix_secs: u64) -> String {
    let secs = unix_secs.saturating_add(8 * 3600);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let tod = secs % 86_400;
    let hh = tod / 3600;
    let mm = (tod % 3600) / 60;
    let ss = tod % 60;
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}")
}

pub fn format_expiry_after_days(days: i32) -> String {
    if is_infinite_duration(days) {
        return "永久有效".to_string();
    }
    if days <= 0 {
        return "已到期".to_string();
    }
    let secs = now_unix_secs() + 8 * 3600 + (days as u64) * 86_400;
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02} 23:59")
}

fn civil_from_days(z: i64) -> (i64, u64, u64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    (y, m, d)
}

pub fn mask_license_key(code: &str) -> String {
    if let Some(last) = code.rsplit('-').next() {
        format!("KEY-****-****-{last}")
    } else {
        code.to_string()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageQuery {
    #[serde(default = "default_page")]
    pub page: usize,
    #[serde(default = "default_page_size")]
    pub page_size: usize,
}

fn default_page() -> usize {
    1
}

fn default_page_size() -> usize {
    50
}

impl Default for PageQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 50,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageResult<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
}

impl<T> PageResult<T> {
    pub fn paginate(all: Vec<T>, query: &PageQuery) -> Self {
        let total = all.len();
        let page = query.page.max(1);
        let page_size = query.page_size.clamp(1, 200);
        let start = (page - 1).saturating_mul(page_size).min(total);
        let items = all.into_iter().skip(start).take(page_size).collect();
        Self {
            items,
            total,
            page,
            page_size,
        }
    }
}
