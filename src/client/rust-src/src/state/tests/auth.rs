use crate::models::ConnectionStatus;
use crate::state::CoreState;

use super::{sample_auth_response, sample_login_request};

#[test]
fn initial_state_contains_no_mock_data() {
    let s = CoreState::default();
    assert!(!s.authenticated);
    assert!(s.connection.server_address.is_empty());
    assert!(s.profile.username.is_empty());
    assert!(s.profile.role.is_empty());
    assert!(s.profile.license_history.is_empty());
    assert!(s.gateways.is_empty());
    assert!(s.settings.split_rules.is_empty());
    assert!(!s.device.bound);
}

#[test]
fn logs_never_record_passwords_or_keys() {
    let mut s = CoreState::default();
    let req = sample_login_request(true);
    let auth = sample_auth_response(false);
    let _ = s.apply_remote_login(&req, &auth);
    let joined = s.logs.iter().cloned().collect::<Vec<_>>().join("\n");
    assert!(!joined.contains(&req.password));
    assert!(!joined.contains("password="));
    assert!(!joined.contains("key="));
}

#[test]
fn server_history_tracks_remote_logins_and_supports_delete() {
    let mut s = CoreState::default();
    assert!(s.login_prefs.server_history.is_empty());

    let req = sample_login_request(false);
    let auth = sample_auth_response(true);
    let _ = s.apply_remote_login(&req, &auth);
    assert_eq!(s.login_prefs.server_history, vec!["192.168.233.10:4433"]);
    assert_eq!(s.connection.status, ConnectionStatus::Offline);

    let _ = s.apply_remote_login(&req, &auth);
    assert_eq!(s.login_prefs.server_history.len(), 1);

    let snap = s.remove_server_history("192.168.233.10:4433");
    assert!(snap.login_prefs.server_history.is_empty());
    assert!(snap.login_prefs.saved_server.is_empty());
}

#[test]
fn remember_password_persists_across_normal_logout_and_clears_when_requested() {
    let mut s = CoreState::default();
    let _ = s.apply_remote_login(&sample_login_request(true), &sample_auth_response(false));
    let after_logout = s.logout(false);
    assert!(!after_logout.authenticated);
    assert!(after_logout.profile.username.is_empty());
    assert!(after_logout.login_prefs.remember_password);
    assert_eq!(after_logout.login_prefs.saved_account, "alice");
    assert_eq!(after_logout.login_prefs.saved_password, "StrongPassword123");

    let cleared = s.logout(true);
    assert!(!cleared.login_prefs.remember_password);
    assert!(!cleared.login_prefs.auto_login);
    assert!(cleared.login_prefs.saved_account.is_empty());
    assert!(cleared.login_prefs.saved_password.is_empty());
}

#[test]
fn apply_restored_session_hydrates_auth_profile_and_prefs() {
    let mut s = CoreState::default();
    let cached = crate::session_store::CachedProfileSnapshot {
        role: "VIP".to_string(),
        unlimited_access: false,
        remaining_bytes: 5000,
        speed_limit_mbs: Some(30),
        activated_at: "2027-01-01_12-00".to_string(),
        license_key_masked: "STN-****-9999".to_string(),
        expires_at: "2027-12-31 23:59".to_string(),
        days_remaining: 300,
        bound_device_count: 1,
        max_device_count: 3,
        unbind_quota: 10,
        unbind_remaining: 9,
        license_history: Vec::new(),
    };
    let snap = s.apply_restored_session("192.168.233.10:4433", "vip_user", true, true, &cached);
    assert!(snap.authenticated);
    assert_eq!(snap.profile.username, "vip_user");
    assert_eq!(snap.profile.role, "VIP");
    assert_eq!(snap.profile.max_device_count, 3);
    assert_eq!(snap.device.unbind_quota, 10);
    assert_eq!(snap.device.unbind_remaining, 9);
    assert_eq!(snap.connection.remaining_bytes, 5000);
    assert!(snap.device.bound);
    assert!(snap.login_prefs.auto_login);
    assert!(snap.login_prefs.remember_password);
    assert_eq!(snap.login_prefs.saved_account, "vip_user");
    assert_eq!(snap.connection.status, ConnectionStatus::Offline);
}
