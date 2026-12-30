use crate::models::{AppSettings, AppSplitRule, ConnectionStatus, ProxyMode, TunnelMode};
use crate::state::{CoreState, MOCK_DEFAULT_PASSWORD};

use super::{login_request, valid_login};

#[test]
fn unbind_device_consumes_monthly_quota() {
    let mut s = CoreState::default();
    // Regular user has 1 unbind per month.
    let _ = s
        .login(login_request("demo", MOCK_DEFAULT_PASSWORD))
        .unwrap();
    let _ = s.connect().unwrap();
    let snap = s.unbind_device().unwrap();
    assert!(!snap.device.bound);
    assert_eq!(snap.device.unbind_quota, 1);
    assert_eq!(snap.device.unbind_remaining, 0);
    assert_eq!(snap.connection.status, ConnectionStatus::Offline);
    assert!(s.unbind_device().is_err());

    // VIP user has 10 unbinds per month.
    let vip_snap = s
        .login(login_request("vip", MOCK_DEFAULT_PASSWORD))
        .unwrap();
    assert_eq!(vip_snap.device.unbind_quota, 10);
    assert_eq!(vip_snap.device.unbind_remaining, 10);
    let after_vip_unbind = s.unbind_device().unwrap();
    assert_eq!(after_vip_unbind.device.unbind_remaining, 9);
}

#[test]
fn settings_update_mtu_and_route_count() {
    let mut s = CoreState::default();
    let _ = s.login(valid_login()).unwrap();
    let _ = s.connect().unwrap();
    let mut next = s.settings.clone();
    next.network_optimize_mtu = true;
    next.tunnel_mode = TunnelMode::Global;
    let snap = s.update_settings(next);
    assert_eq!(snap.connection.mtu, 1380);
    assert_eq!(snap.connection.route_count, 2);
}

#[test]
fn split_rules_update_route_count_and_back_compat_deserialize() {
    let mut s = CoreState::default();
    let _ = s.login(valid_login()).unwrap();
    let conn = s.connect().unwrap();
    assert_eq!(conn.connection.route_count, 2);

    let mut next = s.settings.clone();
    next.split_default_action = ProxyMode::Block;
    next.split_rules.push(AppSplitRule {
        id: "rule-custom".to_string(),
        name: "浏览器代理".to_string(),
        applications: "chrome.exe; msedge.exe".to_string(),
        action: ProxyMode::Proxy,
        enabled: true,
    });
    next.split_rules[1].enabled = false;
    let updated = s.update_settings(next);
    assert_eq!(updated.connection.route_count, 2);
    assert_eq!(updated.settings.split_default_action, ProxyMode::Block);
    assert_eq!(updated.settings.split_rules.len(), 3);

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
    assert_eq!(parsed.split_rules.len(), 2);

    let status_json = serde_json::to_string(&ConnectionStatus::Disconnecting).unwrap();
    assert_eq!(status_json, "\"disconnecting\"");
}
