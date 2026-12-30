use crate::build_info::{APP_VERSION_TAG, BUILD_DATE, BUILD_HASH};
use crate::models::AboutInfo;

pub fn mask_license_key(code: &str) -> String {
    if let Some(last) = code.rsplit('-').next() {
        format!("KEY-****-****-{last}")
    } else {
        code.to_string()
    }
}

pub fn build_about_info() -> AboutInfo {
    AboutInfo {
        app_name: "Stannum SSLVPN".to_string(),
        version: APP_VERSION_TAG.to_string(),
        build_date: BUILD_DATE.to_string(),
        build_hash: BUILD_HASH.to_string(),
        build_hash_short: BUILD_HASH.chars().take(7).collect(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        build_mode: if cfg!(debug_assertions) {
            "debug".to_string()
        } else {
            "release".to_string()
        },
        runtime: "Tauri 2 · WebView2 · Rust".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_license_key_preserving_last_segment() {
        assert_eq!(mask_license_key("KEY-8F3A-92C1-OKXU"), "KEY-****-****-OKXU");
        assert_eq!(mask_license_key("KEY-2026-DEMO-0001"), "KEY-****-****-0001");
        assert_eq!(mask_license_key("PLAINCODE"), "KEY-****-****-PLAINCODE");
    }
}
