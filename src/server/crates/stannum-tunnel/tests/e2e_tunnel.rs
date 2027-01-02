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
    TunnelEngine,
};
use stannum_tunnel::config::UserAccountConfig;
use stannum_tunnel::{TunnelServer, TunnelServerConfig};
use tokio::sync::mpsc;
use tokio::time::timeout;

fn test_server_config() -> TunnelServerConfig {
    let gib = 1024 * 1024 * 1024u64;
    TunnelServerConfig {
        listen_addr: "127.0.0.1:0".parse().unwrap(),
        tun_enabled: false,
        skip_init_check: true,
        users: vec![
            UserAccountConfig {
                username: "HuMoLix".to_string(),
                password: "123456".to_string(),
                role: "超级管理员".to_string(),
                unlimited: true,
                quota_bytes: 0,
                days_remaining: 0,
                expires_at: "永久有效".to_string(),
                speed_limit_mbps: None,
                banned: false,
                max_device_count: 5,
                unbind_quota: 10,
            },
            UserAccountConfig {
                username: "vip".to_string(),
                password: "123456".to_string(),
                role: "VIP".to_string(),
                unlimited: false,
                quota_bytes: 200 * gib,
                days_remaining: 120,
                expires_at: "2027-04-28 23:59".to_string(),
                speed_limit_mbps: None,
                banned: false,
                max_device_count: 2,
                unbind_quota: 10,
            },
            UserAccountConfig {
                username: "demo".to_string(),
                password: "123456".to_string(),
                role: "普通用户".to_string(),
                unlimited: false,
                quota_bytes: 14 * gib,
                days_remaining: 5,
                expires_at: "2027-01-03 18:00".to_string(),
                speed_limit_mbps: Some(50),
                banned: false,
                max_device_count: 1,
                unbind_quota: 1,
            },
            UserAccountConfig {
                username: "zhangsan".to_string(),
                password: "123456".to_string(),
                role: "封禁".to_string(),
                unlimited: false,
                quota_bytes: 0,
                days_remaining: 0,
                expires_at: "2026-12-20 12:00".to_string(),
                speed_limit_mbps: None,
                banned: true,
                max_device_count: 1,
                unbind_quota: 1,
            },
        ],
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
        tls_policy: TlsVerificationPolicy::pinned_cert(pin),
        allow_tcp_fallback: true,
        configure_routes: false,
        engine: TunnelEngine::Stp1,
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

#[tokio::test]
async fn e2e_quic_h3_active_probe_without_preface_closed_silently() {
    use quinn::crypto::rustls::QuicClientConfig;
    use stannum_protocol::{build_client_tls_config, ALPN_H3};
    use tokio::io::AsyncWriteExt;

    let server = TunnelServer::start(test_server_config()).await.unwrap();
    let policy = TlsVerificationPolicy::pinned_cert(server.cert_sha256);
    let tls_cfg = build_client_tls_config(&policy, &[ALPN_H3]).unwrap();
    let quic_crypto = QuicClientConfig::try_from(tls_cfg).unwrap();
    let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    endpoint.set_default_client_config(quinn::ClientConfig::new(Arc::new(quic_crypto)));

    let conn = endpoint
        .connect(server.local_addr, "127.0.0.1")
        .unwrap()
        .await
        .unwrap();
    let (mut send, mut recv) = conn.open_bi().await.unwrap();
    // Send arbitrary HTTP/3-like probe bytes instead of TUNNEL_H3_PREFACE.
    send.write_all(b"GET / HTTP/3\r\nHost: example.com\r\n\r\n")
        .await
        .unwrap();
    send.flush().await.unwrap();

    let mut buf = [0u8; 64];
    let read_res = timeout(Duration::from_secs(3), recv.read(&mut buf))
        .await
        .expect("server should close invalid h3 probe promptly");
    match read_res {
        Ok(None) => {}
        Ok(Some(0)) => {}
        Err(_) => {}
        Ok(Some(n)) => panic!("active h3 probe must not receive ServerHello or data, got {n} bytes"),
    }

    conn.close(0u32.into(), b"done");
    endpoint.close(0u32.into(), b"done");
    server.shutdown().await;
}

#[tokio::test]
async fn e2e_wireguard_obfs_quic_and_daily_totals_persist() {
    let server = TunnelServer::start(test_server_config())
        .await
        .expect("server should start");
    let mut cfg = dial_cfg(server.local_addr, "HuMoLix", "123456", server.cert_sha256);
    cfg.engine = TunnelEngine::WireGuardObfs;

    let (dev, mut peer) = ChannelDevice::pair(64);
    let (ev_tx, mut ev_rx) = mpsc::channel(64);
    let handle = connect_with_device(
        cfg,
        move |_| Ok(dev.clone() as Arc<dyn PacketDevice>),
        ev_tx,
    )
    .await
    .expect("WG-Obfs QUIC tunnel should connect");

    assert_eq!(handle.transport, TransportKind::Quic);
    assert!(handle.assigned.mtu <= 1280);
    let vip: Ipv4Addr = handle.assigned.virtual_ip.parse().unwrap();
    let gw: Ipv4Addr = handle.assigned.gateway_ip.parse().unwrap();

    let ping = build_icmp_echo_request(vip, gw, 0xCAFE, 1, b"stannum-wg-quic");
    peer.inject_tx.send(Bytes::from(ping)).await.unwrap();

    let reply = timeout(Duration::from_secs(5), peer.capture_rx.recv())
        .await
        .expect("WG-Obfs QUIC ICMP reply timed out")
        .expect("capture channel open");
    assert_eq!(ipv4_src(&reply), Some(gw));
    assert_eq!(ipv4_dst(&reply), Some(vip));
    assert_eq!(reply[20], 0);

    // Regression: oversized inner IP packet (1350B payload > initial QUIC datagram size)
    // must overflow cleanly onto the control stream and round-trip intact.
    let big_payload = vec![0x5Au8; 1350];
    let big_ping = build_icmp_echo_request(vip, gw, 0xCAFF, 2, &big_payload);
    peer.inject_tx.send(Bytes::from(big_ping)).await.unwrap();

    let big_reply = timeout(Duration::from_secs(5), peer.capture_rx.recv())
        .await
        .expect("WG-Obfs QUIC oversized ICMP reply timed out")
        .expect("capture channel open");
    assert_eq!(ipv4_src(&big_reply), Some(gw));
    assert_eq!(ipv4_dst(&big_reply), Some(vip));
    assert_eq!(big_reply[20], 0);
    assert_eq!(big_reply.len(), 20 + 8 + big_payload.len());

    let mut saw_wg_label = false;
    let _ = timeout(Duration::from_secs(2), async {
        while let Some(ev) = ev_rx.recv().await {
            if let TunnelEvent::Connected { protocol_label, .. } = ev {
                assert!(protocol_label.contains("WG"));
                saw_wg_label = true;
                break;
            }
        }
    })
    .await;
    assert!(saw_wg_label);

    let (online_before, peak_before, rx_before, tx_before) = server.sessions.daily_totals();
    assert_eq!(online_before, 1);
    assert!(peak_before >= 1);
    assert!(rx_before > 0 && tx_before > 0);

    handle.disconnect().await;
    tokio::time::sleep(Duration::from_millis(150)).await;

    let (online_after, peak_after, rx_after, tx_after) = server.sessions.daily_totals();
    assert_eq!(online_after, 0);
    assert!(peak_after >= 1);
    assert!(rx_after >= rx_before, "daily rx bytes must persist after disconnect");
    assert!(tx_after >= tx_before, "daily tx bytes must persist after disconnect");

    server.shutdown().await;
}

#[tokio::test]
async fn e2e_wireguard_obfs_tls_tcp_fallback_icmp_echo() {
    let mut cfg_srv = test_server_config();
    cfg_srv.enable_quic = false;
    cfg_srv.enable_tls_tcp = true;
    let server = TunnelServer::start(cfg_srv).await.unwrap();

    let mut cfg = dial_cfg(server.local_addr, "vip", "123456", server.cert_sha256);
    cfg.engine = TunnelEngine::WireGuardObfs;

    let (dev, mut peer) = ChannelDevice::pair(64);
    let (ev_tx, _ev_rx) = mpsc::channel(64);
    let handle = connect_with_device(
        cfg,
        move |_| Ok(dev.clone() as Arc<dyn PacketDevice>),
        ev_tx,
    )
    .await
    .expect("WG-Obfs TLS-TCP tunnel should connect");

    assert_eq!(handle.transport, TransportKind::TlsTcp);
    let vip: Ipv4Addr = handle.assigned.virtual_ip.parse().unwrap();
    let gw: Ipv4Addr = handle.assigned.gateway_ip.parse().unwrap();

    let ping = build_icmp_echo_request(vip, gw, 0xBEEF, 2, b"stannum-wg-tcp");
    peer.inject_tx.send(Bytes::from(ping)).await.unwrap();

    let reply = timeout(Duration::from_secs(5), peer.capture_rx.recv())
        .await
        .expect("WG-Obfs TLS-TCP ICMP reply timed out")
        .expect("capture channel open");
    assert_eq!(ipv4_src(&reply), Some(gw));
    assert_eq!(ipv4_dst(&reply), Some(vip));
    assert_eq!(reply[20], 0);

    handle.disconnect().await;
    server.shutdown().await;
}
