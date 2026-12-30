use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn format_clock_label() -> String {
    let secs = now_unix_secs();
    let tod = secs % 86_400;
    let h = (tod / 3600 + 8) % 24;
    let m = (tod % 3600) / 60;
    let s = tod % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

pub fn format_expiry_after_days(days: i32) -> String {
    if days <= 0 {
        return "已到期".to_string();
    }
    let secs = now_unix_secs() + 8 * 3600 + (days as u64) * 86_400;
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} 23:59")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_handles_zero_negative_and_positive_days() {
        assert_eq!(format_expiry_after_days(0), "已到期");
        assert_eq!(format_expiry_after_days(-5), "已到期");

        let future = format_expiry_after_days(30);
        assert_eq!(future.len(), 16);
        assert!(future.ends_with(" 23:59"), "got {future}");
        let bytes = future.as_bytes();
        assert_eq!(bytes[4], b'-');
        assert_eq!(bytes[7], b'-');
    }

    #[test]
    fn clock_label_uses_hh_mm_ss_format() {
        let label = format_clock_label();
        assert_eq!(label.len(), 8);
        let bytes = label.as_bytes();
        assert_eq!(bytes[2], b':');
        assert_eq!(bytes[5], b':');
        assert!(bytes[0..2].iter().all(|b| b.is_ascii_digit()));
        assert!(bytes[3..5].iter().all(|b| b.is_ascii_digit()));
        assert!(bytes[6..8].iter().all(|b| b.is_ascii_digit()));
    }
}
