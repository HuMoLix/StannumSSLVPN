use stannum_protocol::{QuotaSyncPayload, TunnelAssignConfig};

use crate::models::ConnectionStatus;
use crate::state::CoreState;
use crate::tunnel::TunnelTelemetrySnapshot;

use super::{sample_auth_response, sample_login_request};

#[test]
fn remote_tunnel_lifecycle_and_quota_updates() {
    let mut s = CoreState::default();
    let auth = sample_auth_response(false);
    let _ = s.apply_remote_login(&sample_login_request(false), &auth);

    let assigned = TunnelAssignConfig {
        virtual_ip: "10.10.0.2".to_string(),
        prefix_len: 16,
        gateway_ip: "10.10.0.1".to_string(),
        dns_servers: vec!["223.5.5.5".to_string()],
        mtu: 1420,
        routes: vec!["0.0.0.0/1".to_string(), "128.0.0.0/1".to_string()],
    };
    let online = s.apply_remote_connected("STP · QUIC", &auth, &assigned);
    assert_eq!(online.connection.status, ConnectionStatus::Online);
    assert_eq!(online.connection.virtual_ip, "10.10.0.2");
    assert_eq!(online.connection.dns_server, "223.5.5.5");

    let tel = s.apply_remote_telemetry(&TunnelTelemetrySnapshot {
        uptime_sec: 12,
        rtt_ms: Some(15),
        packet_loss_pct: Some(0.0),
        up_bytes: 2048,
        down_bytes: 8192,
        up_kbps: 10.0,
        down_kbps: 40.0,
    });
    assert_eq!(tel.connection.uptime_sec, 12);
    assert_eq!(tel.connection.down_bytes, 8192);

    let q = s.apply_remote_quota(&QuotaSyncPayload {
        remaining_bytes: 512,
        unlimited: false,
        speed_limit_mbs: Some(50),
    });
    assert_eq!(q.connection.remaining_bytes, 512);

    let offline = s.apply_remote_disconnected("logout", false);
    assert_eq!(offline.connection.status, ConnectionStatus::Offline);
    assert!(offline.connection.virtual_ip.is_empty());
}

#[test]
fn unexpected_disconnect_honors_auto_reconnect_toggle() {
    let mut s = CoreState::default();
    let mut next = s.settings.clone();
    next.auto_reconnect = true;
    let _ = s.update_settings(next).unwrap();
    let _ = s.apply_remote_login(&sample_login_request(false), &sample_auth_response(false));

    let dropped = s.handle_unexpected_disconnect("link lost");
    assert_eq!(dropped.connection.status, ConnectionStatus::Connecting);

    let mut off = s.settings.clone();
    off.auto_reconnect = false;
    let stopped = s.update_settings(off).unwrap();
    assert_eq!(stopped.connection.status, ConnectionStatus::Offline);
}
