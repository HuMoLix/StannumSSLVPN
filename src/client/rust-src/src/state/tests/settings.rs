use crate::models::{
    normalize_language, AppSettings, AppSplitRule, ConnectionStatus, ProxyMode, TunnelEngine,
    TunnelMode,
};
use crate::state::CoreState;

use super::{sample_auth_response, sample_login_request};

#[test]
fn default_tunnel_mode_is_global_with_empty_rules() {
    let s = CoreState::default();
    assert_eq!(s.settings.tunnel_mode, TunnelMode::Global);
    assert!(s.settings.split_rules.is_empty());
    assert!(s.settings.tls_verify);
    assert!(!s.settings.auto_reconnect);
    assert!(!s.settings.auto_start);
    assert!(!s.settings.network_optimize_mtu);
    assert!(!s.settings.debug_mode);
    assert_eq!(s.settings.language, "system");
}

#[test]
fn settings_update_mtu_and_rules_without_mocks() {
    let mut s = CoreState::default();
    let _ = s.apply_remote_login(&sample_login_request(false), &sample_auth_response(false));

    let mut next = s.settings.clone();
    next.network_optimize_mtu = true;
    next.tunnel_mode = TunnelMode::Rule;
    next.split_default_action = ProxyMode::Block;
    next.split_rules.push(AppSplitRule {
        id: "rule-custom".to_string(),
        name: "浏览器".to_string(),
        applications: "chrome.exe".to_string(),
        action: ProxyMode::Proxy,
        enabled: true,
    });
    let updated = s.update_settings(next).unwrap();
    assert_eq!(updated.connection.mtu, 1380);
    assert_eq!(updated.settings.tunnel_mode, TunnelMode::Rule);
    assert_eq!(updated.settings.split_default_action, ProxyMode::Block);
    assert_eq!(updated.settings.split_rules.len(), 1);

    let unbound = s.apply_remote_unbind(0, 1);
    assert!(!unbound.device.bound);
    assert_eq!(unbound.device.unbind_remaining, 0);
    assert_eq!(unbound.connection.status, ConnectionStatus::Offline);
}

#[test]
fn legacy_settings_json_deserializes_cleanly() {
    let legacy_json = r#"{
        "autoStart": false,
        "autoReconnect": true,
        "closeAction": "tray",
        "splitMode": "split",
        "networkOptimizeMtu": false,
        "tlsVerify": true,
        "debugMode": false
    }"#;
    let parsed: AppSettings = serde_json::from_str(legacy_json).expect("legacy settings json");
    assert_eq!(parsed.tunnel_mode, TunnelMode::Rule);
    assert_eq!(parsed.split_default_action, ProxyMode::Direct);
    assert!(parsed.split_rules.is_empty());
    assert_eq!(parsed.language, "system");

    let omitted_mode_json = r#"{
        "autoStart": false,
        "autoReconnect": false,
        "closeAction": "tray",
        "networkOptimizeMtu": false,
        "tlsVerify": true,
        "debugMode": false
    }"#;
    let parsed2: AppSettings = serde_json::from_str(omitted_mode_json).expect("default mode json");
    assert_eq!(parsed2.tunnel_mode, TunnelMode::Global);
    assert_eq!(parsed2.language, "system");
}

#[test]
fn language_normalization_and_update_work() {
    assert_eq!(normalize_language("system"), "system");
    assert_eq!(normalize_language("zh_cn"), "zh-CN");
    assert_eq!(normalize_language("zh-HK"), "zh-TW");
    assert_eq!(normalize_language("zh-Hant-TW"), "zh-TW");
    assert_eq!(normalize_language("en-GB"), "en-US");
    assert_eq!(normalize_language("ja"), "ja-JP");
    assert_eq!(normalize_language("unknown"), "system");

    let mut s = CoreState::default();
    let mut next = s.settings.clone();
    next.language = "ja_jp".to_string();
    let updated = s.update_settings(next).unwrap();
    assert_eq!(updated.settings.language, "ja-JP");
}

#[test]
fn tls_verify_can_be_toggled_off_and_back_on() {
    let mut s = CoreState::default();
    assert!(s.settings.tls_verify);

    let mut off = s.settings.clone();
    off.tls_verify = false;
    let updated_off = s.update_settings(off).unwrap();
    assert!(!updated_off.settings.tls_verify);

    let mut on = updated_off.settings;
    on.tls_verify = true;
    let updated_on = s.update_settings(on).unwrap();
    assert!(updated_on.settings.tls_verify);
}

#[test]
fn tunnel_engine_switch_allowed_only_when_offline() {
    let mut s = CoreState::default();
    assert_eq!(s.settings.tunnel_engine, TunnelEngine::Stp1);

    let mut wg = s.settings.clone();
    wg.tunnel_engine = TunnelEngine::WireGuardObfs;
    let updated = s.update_settings(wg).expect("switch while offline succeeds");
    assert_eq!(updated.settings.tunnel_engine, TunnelEngine::WireGuardObfs);

    for busy_status in [
        ConnectionStatus::Connecting,
        ConnectionStatus::Online,
        ConnectionStatus::Disconnecting,
    ] {
        s.connection.status = busy_status;
        let mut back = s.settings.clone();
        back.tunnel_engine = TunnelEngine::Stp1;
        let err = s
            .update_settings(back)
            .expect_err("engine switch must fail when not offline");
        assert!(err.contains("未连接"), "unexpected error: {err}");
        assert_eq!(s.settings.tunnel_engine, TunnelEngine::WireGuardObfs);
    }

    s.connection.status = ConnectionStatus::Online;
    let reset = s.reset_settings();
    assert_eq!(reset.settings.tunnel_engine, TunnelEngine::WireGuardObfs);

    s.connection.status = ConnectionStatus::Offline;
    let reset_offline = s.reset_settings();
    assert_eq!(reset_offline.settings.tunnel_engine, TunnelEngine::Stp1);
}
