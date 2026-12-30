use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use stannum_core::tunnel::{
    authenticate_remote, connect_with_device, ChannelDevice, PacketDevice, TransportKind,
    TunnelDialConfig, TunnelEvent,
};
use stannum_protocol::{
    build_icmp_echo_request, derive_password_key, ipv4_dst, ipv4_src, TlsVerificationPolicy,
};
use stannum_tunnel::{TunnelServer, TunnelServerConfig};
use tokio::sync::mpsc;
use tokio::time::timeout;

fn test_server_config() -> TunnelServerConfig {
    TunnelServerConfig {
        listen_addr: "127.0.0.1:0".parse().unwrap(),
        tun_enabled: false,
        skip_init_check: true,
        ..TunnelServerConfig::default()
    }
}

fn dial_cfg(
    addr: std::net::SocketAddr,
    username: &str,
    password: &str,
    pin: [u8; 32],
) -> TunnelDialConfig {
    TunnelDialConfig {
        server: addr.to_string(),
        username: username.to_string(),
        pw_key: derive_password_key(username, password),
        machine_id: "SN-TEST-E2E".to_string(),
        requested_mtu: 1420,
        enable_padding: true,
        tls_policy: TlsVerificationPolicy::PinnedOnly { sha256: pin },
        allow_tcp_fallback: true,
        configure_routes: false,
    }
}

#[tokio::test]
async fn e2e_quic_tunnel_auth_and_icmp_echo() {
    let server = TunnelServer::start(test_server_config())
        .await
        .expect("server should start");
    let cfg = dial_cfg(server.local_addr, "HuMoLix", "123456", server.cert_sha256);

    let auth = authenticate_remote(&cfg)
        .await
        .expect("auth-only should succeed");
    assert!(auth.ok);
    assert!(auth.unlimited_traffic);

    let (dev, mut peer) = ChannelDevice::pair(64);
    let (ev_tx, mut ev_rx) = mpsc::channel(64);
    let handle = connect_with_device(
        cfg,
        move |_| Ok(dev.clone() as Arc<dyn PacketDevice>),
        ev_tx,
    )
    .await
    .expect("QUIC tunnel should connect");

    assert_eq!(handle.transport, TransportKind::Quic);
    let vip: Ipv4Addr = handle.assigned.virtual_ip.parse().unwrap();
    let gw: Ipv4Addr = handle.assigned.gateway_ip.parse().unwrap();

    let ping = build_icmp_echo_request(vip, gw, 0xABCD, 1, b"stannum-quic-e2e");
    peer.inject_tx.send(Bytes::from(ping)).await.unwrap();

    let reply = timeout(Duration::from_secs(3), peer.capture_rx.recv())
        .await
        .expect("ICMP reply timed out")
        .expect("capture channel open");
    assert_eq!(ipv4_src(&reply), Some(gw));
    assert_eq!(ipv4_dst(&reply), Some(vip));
    assert_eq!(reply[20], 0);

    let mut saw_connected = false;
    let mut saw_telemetry = false;
    let _ = timeout(Duration::from_secs(3), async {
        while let Some(ev) = ev_rx.recv().await {
            match ev {
                TunnelEvent::Connected { transport, .. } => {
                    assert_eq!(transport, TransportKind::Quic);
                    saw_connected = true;
                }
                TunnelEvent::Telemetry(t) if t.up_bytes > 0 && t.down_bytes > 0 => {
                    saw_telemetry = true;
                    break;
                }
                _ => {}
            }
        }
    })
    .await;
    assert!(saw_connected);
    assert!(saw_telemetry);

    handle.disconnect().await;
    server.shutdown().await;
}

#[tokio::test]
async fn e2e_tls_tcp_fallback_when_udp_blocked() {
    let mut cfg_srv = test_server_config();
    cfg_srv.enable_quic = false;
    cfg_srv.enable_tls_tcp = true;
    let server = TunnelServer::start(cfg_srv).await.unwrap();

    let cfg = dial_cfg(server.local_addr, "demo", "123456", server.cert_sha256);
    let (dev, mut peer) = ChannelDevice::pair(64);
    let (ev_tx, _ev_rx) = mpsc::channel(64);
    let handle = connect_with_device(
        cfg,
        move |_| Ok(dev.clone() as Arc<dyn PacketDevice>),
        ev_tx,
    )
    .await
    .expect("TLS 1.3 TCP fallback should succeed when QUIC UDP is unavailable");

    assert_eq!(handle.transport, TransportKind::TlsTcp);
    let vip: Ipv4Addr = handle.assigned.virtual_ip.parse().unwrap();
    let gw: Ipv4Addr = handle.assigned.gateway_ip.parse().unwrap();

    let ping = build_icmp_echo_request(vip, gw, 0x1111, 2, b"stannum-tcp-fallback");
    peer.inject_tx.send(Bytes::from(ping)).await.unwrap();

    let reply = timeout(Duration::from_secs(3), peer.capture_rx.recv())
        .await
        .expect("ICMP reply timed out")
        .expect("capture channel open");
    assert_eq!(ipv4_src(&reply), Some(gw));
    assert_eq!(ipv4_dst(&reply), Some(vip));
    assert_eq!(reply[20], 0);

    handle.disconnect().await;
    server.shutdown().await;
}

#[tokio::test]
async fn e2e_anti_mitm_pin_mismatch_rejected() {
    let server = TunnelServer::start(test_server_config()).await.unwrap();
    let wrong_pin = [0xFF; 32];
    let cfg = dial_cfg(server.local_addr, "HuMoLix", "123456", wrong_pin);

    let err = authenticate_remote(&cfg)
        .await
        .expect_err("wrong SHA-256 pin must be rejected");
    assert!(
        err.contains("TLS") || err.contains("pin") || err.contains("中间人"),
        "unexpected error: {err}"
    );
    assert_eq!(server.sessions.count(), 0);

    server.shutdown().await;
}

#[tokio::test]
async fn e2e_client_to_client_routing_and_anti_spoofing() {
    let server = TunnelServer::start(test_server_config()).await.unwrap();

    let cfg_a = dial_cfg(server.local_addr, "HuMoLix", "123456", server.cert_sha256);
    let cfg_b = dial_cfg(server.local_addr, "vip", "123456", server.cert_sha256);

    let (dev_a, peer_a) = ChannelDevice::pair(64);
    let (dev_b, mut peer_b) = ChannelDevice::pair(64);
    let (tx_a, _rx_a) = mpsc::channel(64);
    let (tx_b, _rx_b) = mpsc::channel(64);

    let h_a = connect_with_device(
        cfg_a,
        move |_| Ok(dev_a.clone() as Arc<dyn PacketDevice>),
        tx_a,
    )
    .await
    .unwrap();
    let h_b = connect_with_device(
        cfg_b,
        move |_| Ok(dev_b.clone() as Arc<dyn PacketDevice>),
        tx_b,
    )
    .await
    .unwrap();

    let vip_a: Ipv4Addr = h_a.assigned.virtual_ip.parse().unwrap();
    let vip_b: Ipv4Addr = h_b.assigned.virtual_ip.parse().unwrap();
    assert_ne!(vip_a, vip_b);

    let good_pkt = build_icmp_echo_request(vip_a, vip_b, 1, 1, b"mesh-ok");
    peer_a.inject_tx.send(Bytes::from(good_pkt)).await.unwrap();
    let arrived = timeout(Duration::from_secs(3), peer_b.capture_rx.recv())
        .await
        .expect("mesh packet timed out")
        .unwrap();
    assert_eq!(ipv4_src(&arrived), Some(vip_a));
    assert_eq!(ipv4_dst(&arrived), Some(vip_b));

    let spoofed = build_icmp_echo_request(Ipv4Addr::new(10, 10, 0, 99), vip_b, 1, 2, b"spoof");
    peer_a.inject_tx.send(Bytes::from(spoofed)).await.unwrap();
    let should_timeout = timeout(Duration::from_millis(350), peer_b.capture_rx.recv()).await;
    assert!(should_timeout.is_err(), "spoofed packet must not be forwarded");

    h_a.disconnect().await;
    h_b.disconnect().await;
    server.shutdown().await;
}

#[tokio::test]
async fn e2e_server_kick_and_banned_user_rejected() {
    let server = TunnelServer::start(test_server_config()).await.unwrap();

    let banned_cfg = dial_cfg(server.local_addr, "zhangsan", "123456", server.cert_sha256);
    let err = authenticate_remote(&banned_cfg).await.unwrap_err();
    assert!(err.contains("封禁"), "unexpected error: {err}");

    let cfg = dial_cfg(server.local_addr, "demo", "123456", server.cert_sha256);
    let (dev, _peer) = ChannelDevice::pair(64);
    let (ev_tx, mut ev_rx) = mpsc::channel(64);
    let handle = connect_with_device(
        cfg,
        move |_| Ok(dev.clone() as Arc<dyn PacketDevice>),
        ev_tx,
    )
    .await
    .unwrap();

    let kicked_count = server.sessions.kick_user("demo", "管理员强制下线").await;
    assert_eq!(kicked_count, 1);

    let mut got_kick = false;
    let _ = timeout(Duration::from_secs(3), async {
        while let Some(ev) = ev_rx.recv().await {
            if let TunnelEvent::Kicked(reason) = ev {
                assert!(reason.contains("强制下线"));
                got_kick = true;
                break;
            }
        }
    })
    .await;
    assert!(got_kick, "client should receive Kick event");

    handle.disconnect().await;
    server.shutdown().await;
}
