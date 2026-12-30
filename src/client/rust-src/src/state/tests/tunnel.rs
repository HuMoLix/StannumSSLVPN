use crate::models::ConnectionStatus;
use crate::state::{CoreState, MOCK_DEFAULT_PASSWORD};

use super::{login_request, valid_login};

#[test]
fn connect_disconnect_and_tick_update_telemetry() {
    let mut s = CoreState::default();
    // Super admin has unlimited traffic and tick does not deduct remaining_bytes.
    let admin_snap = s.login(valid_login()).unwrap();
    assert!(admin_snap.connection.unlimited_traffic);
    assert!(admin_snap.profile.unlimited_access);
    let _ = s.connect().unwrap();
    assert!(s.tick());
    assert_eq!(s.connection.remaining_bytes, 0);

    // Regular user deducts remaining_bytes on tick.
    let demo_snap = s
        .login(login_request("demo", MOCK_DEFAULT_PASSWORD))
        .unwrap();
    assert!(!demo_snap.connection.unlimited_traffic);
    let initial_demo_remaining = demo_snap.connection.remaining_bytes;
    assert!(!s.tick());
    let _ = s.connect().unwrap();
    assert!(s.tick());
    assert_eq!(s.connection.uptime_sec, 1);
    assert!(s.connection.down_bytes > 0);
    let remaining_after_tick = s.connection.remaining_bytes;
    assert!(remaining_after_tick < initial_demo_remaining);

    let snap = s.disconnect();
    assert_eq!(snap.connection.status, ConnectionStatus::Offline);
    assert_eq!(snap.connection.remaining_bytes, remaining_after_tick);
    assert!(!s.tick());

    let snap2 = s.connect().unwrap();
    assert_eq!(snap2.connection.status, ConnectionStatus::Online);
}

#[test]
fn auto_reconnect_recovers_unexpected_drop() {
    let mut s = CoreState::default();
    assert!(!s.settings.auto_reconnect);
    assert!(!s.settings.auto_start);
    assert!(!s.settings.network_optimize_mtu);
    assert!(!s.settings.debug_mode);
    assert!(!s.settings.remember_close_action);
    assert!(s.settings.tls_verify);

    let mut next = s.settings.clone();
    next.auto_reconnect = true;
    let _ = s.update_settings(next);

    let _ = s.login(valid_login()).unwrap();
    let _ = s.connect().unwrap();
    let dropped = s.handle_unexpected_disconnect("mock link loss");
    assert_eq!(dropped.connection.status, ConnectionStatus::Connecting);

    // First backoff is 3 seconds
    assert!(!s.tick());
    assert!(!s.tick());
    assert!(s.tick());
    assert_eq!(s.connection.status, ConnectionStatus::Online);
}

#[test]
fn auto_reconnect_respects_manual_disconnect_and_toggle_off() {
    let mut s = CoreState::default();
    let mut next = s.settings.clone();
    next.auto_reconnect = true;
    let _ = s.update_settings(next);
    let _ = s.login(valid_login()).unwrap();
    let _ = s.connect().unwrap();

    let _ = s.disconnect();
    for _ in 0..5 {
        assert!(!s.tick());
    }
    assert_eq!(s.connection.status, ConnectionStatus::Offline);

    let _ = s.connect().unwrap();
    let _ = s.handle_unexpected_disconnect("timeout");
    assert_eq!(s.connection.status, ConnectionStatus::Connecting);

    let mut disable = s.settings.clone();
    disable.auto_reconnect = false;
    let snap = s.update_settings(disable);
    assert_eq!(snap.connection.status, ConnectionStatus::Offline);
    for _ in 0..5 {
        assert!(!s.tick());
    }
    assert_eq!(s.connection.status, ConnectionStatus::Offline);
}
