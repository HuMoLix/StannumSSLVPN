use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use serde_json::json;
use stannum_api::RunningApiGateway;
use stannum_core::security::inspect_runtime_environment;
use stannum_core::tunnel::{
    check_server_update, connect_with_device, probe_server_hi, tls_encrypted_post_json,
    ChannelDevice, PacketDevice, TransportKind, TunnelDialConfig,
};
use stannum_infra::{SeedUserConfig, ServerConfig};
use stannum_protocol::{
    build_icmp_echo_request, derive_password_key, TlsVerificationPolicy,
};
use tokio::sync::mpsc;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[tokio::main]
async fn main() {
    println!("=== Stannum End-to-End P0/P1/P2 Performance Benchmark ===");

    // 1. Runtime anti-injection / anti-Proxifier / anti-debug guard latency
    let sec = inspect_runtime_environment();
    println!(
        "Runtime security scan: checked={} modules, threats={}, elapsed={:.2} ms",
        sec.checked_modules,
        sec.threats.len(),
        sec.elapsed_us as f64 / 1000.0
    );

    let mut cfg = ServerConfig::default();
    cfg.listen_addr = "127.0.0.1:0".parse().unwrap();
    cfg.api_listen_addr = None;
    cfg.enable_quic = true;
    cfg.enable_tls_tcp = true;
    cfg.tun_enabled = false;
    cfg.skip_init_check = true;
    cfg.database_path = None;
    cfg.rate_limit_rpm = 1_000_000;
    cfg.users = vec![SeedUserConfig {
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
    }];

    let gw = RunningApiGateway::start(cfg).await.expect("gateway start");
    let server = gw.local_addr.to_string();
    let policy = TlsVerificationPolicy::pinned_spki(vec![gw.spki_sha256]);

    // 2. `/api/hi` handshake (TLS 1.3 + SPKI Pin + CB HMAC verify)
    let t0 = Instant::now();
    let probe = probe_server_hi(&server, &policy, "v202701010320a", "SN-BENCH-FP")
        .await
        .expect("probe_server_hi");
    println!(
        "/api/hi cold probe:    {:.2} ms (SPKI pinned + CB verified)",
        t0.elapsed().as_secs_f64() * 1000.0
    );

    // 3. Sequential P0+P1 encrypted GET /api/v1/updates/check (fresh TLS + X25519 + ChaCha20-Poly1305)
    let seq_n = 100usize;
    let mut seq_lats = Vec::with_capacity(seq_n);
    let t_seq = Instant::now();
    for _ in 0..seq_n {
        let s0 = Instant::now();
        let _ = check_server_update(
            &server,
            &policy,
            "v202701010320a",
            "SN-BENCH-FP",
            probe.clock_skew_ms,
            &probe.api_enc_pubkey,
        )
        .await
        .expect("encrypted check_server_update");
        seq_lats.push(s0.elapsed().as_secs_f64() * 1000.0);
    }
    let dt_seq = t_seq.elapsed();
    seq_lats.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "E2EE GET seq ({seq_n}):   {:.1} req/s | avg={:.2} ms p50={:.2} ms p95={:.2} ms",
        seq_n as f64 / dt_seq.as_secs_f64(),
        seq_lats.iter().sum::<f64>() / seq_n as f64,
        percentile(&seq_lats, 0.50),
        percentile(&seq_lats, 0.95)
    );

    // 4. Concurrent 8-worker P0+P1 encrypted GET /api/v1/updates/check
    let workers = 8usize;
    let per_worker = 25usize;
    let t_conc = Instant::now();
    let mut handles = Vec::with_capacity(workers);
    for w in 0..workers {
        let srv = server.clone();
        let pol = policy.clone();
        let pk = probe.api_enc_pubkey;
        let offset = probe.clock_skew_ms;
        handles.push(tokio::spawn(async move {
            let mut lats = Vec::with_capacity(per_worker);
            for _ in 0..per_worker {
                let s0 = Instant::now();
                let _ = check_server_update(
                    &srv,
                    &pol,
                    "v202701010320a",
                    &format!("SN-W-{w}"),
                    offset,
                    &pk,
                )
                .await
                .expect("concurrent encrypted GET");
                lats.push(s0.elapsed().as_secs_f64() * 1000.0);
            }
            lats
        }));
    }
    let mut conc_lats = Vec::with_capacity(workers * per_worker);
    for h in handles {
        conc_lats.extend(h.await.unwrap());
    }
    let dt_conc = t_conc.elapsed();
    conc_lats.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let total_conc = conc_lats.len();
    println!(
        "E2EE GET 8x25 ({total_conc}):  {:.1} req/s | avg={:.2} ms p50={:.2} ms p95={:.2} ms",
        total_conc as f64 / dt_conc.as_secs_f64(),
        conc_lats.iter().sum::<f64>() / total_conc as f64,
        percentile(&conc_lats, 0.50),
        percentile(&conc_lats, 0.95)
    );

    // 5. Sequential P0+P1 encrypted POST /api/v1/auth/login (full encrypted JSON request + response)
    let post_n = 100usize;
    let mut post_lats = Vec::with_capacity(post_n);
    let body = json!({
        "username": "HuMoLix",
        "password": "123456",
        "machineId": "SN-BENCH-POST",
    });
    let t_post = Instant::now();
    for _ in 0..post_n {
        let s0 = Instant::now();
        let (st, _resp): (u16, stannum_protocol::ApiResponse<serde_json::Value>) =
            tls_encrypted_post_json(
                &server,
                &policy,
                "/api/v1/auth/login",
                "v202701010320a",
                "SN-BENCH-FP",
                probe.clock_skew_ms,
                &probe.api_enc_pubkey,
                None,
                &body,
            )
            .await
            .expect("encrypted POST login");
        assert_eq!(st, 200);
        post_lats.push(s0.elapsed().as_secs_f64() * 1000.0);
    }
    let dt_post = t_post.elapsed();
    post_lats.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "E2EE POST seq ({post_n}):  {:.1} req/s | avg={:.2} ms p50={:.2} ms p95={:.2} ms",
        post_n as f64 / dt_post.as_secs_f64(),
        post_lats.iter().sum::<f64>() / post_n as f64,
        percentile(&post_lats, 0.50),
        percentile(&post_lats, 0.95)
    );

    // 6. QUIC STP-1 v2 (H3 ALPN + BBR + GSO + postcard + slab datagrams) bulk echo throughput
    let dial = TunnelDialConfig {
        server,
        username: "HuMoLix".to_string(),
        pw_key: derive_password_key("HuMoLix", "123456"),
        machine_id: "SN-BENCH-QUIC".to_string(),
        requested_mtu: 1420,
        enable_padding: true,
        tls_policy: policy,
        allow_tcp_fallback: false,
        configure_routes: false,
        engine: stannum_core::tunnel::TunnelEngine::Stp1,
    };
    let (dev, mut peer) = ChannelDevice::pair(4096);
    let (ev_tx, _ev_rx) = mpsc::channel(128);
    let handle = connect_with_device(
        dial,
        move |_| Ok(dev.clone() as Arc<dyn PacketDevice>),
        ev_tx,
    )
    .await
    .expect("QUIC tunnel connect");
    assert_eq!(handle.transport, TransportKind::Quic);

    let vip: Ipv4Addr = handle.assigned.virtual_ip.parse().unwrap();
    let gw_ip: Ipv4Addr = handle.assigned.gateway_ip.parse().unwrap();
    let payload = vec![0x5Au8; 1322]; // 20B IP + 8B ICMP + 1322B payload = 1350B
    let pkt = Bytes::from(build_icmp_echo_request(vip, gw_ip, 0x42, 1, &payload));
    let total_pkts = 10_000usize;
    let pkt_bytes = pkt.len();

    let inject_tx = peer.inject_tx.clone();
    let pkt_clone = pkt.clone();
    let t_quic = Instant::now();
    let sender = tokio::spawn(async move {
        for _ in 0..total_pkts {
            if inject_tx.send(pkt_clone.clone()).await.is_err() {
                break;
            }
        }
    });
    let mut recv_count = 0usize;
    let _ = tokio::time::timeout(Duration::from_secs(15), async {
        while recv_count < total_pkts {
            if peer.capture_rx.recv().await.is_some() {
                recv_count += 1;
            } else {
                break;
            }
        }
    })
    .await;
    let _ = sender.await;
    let dt_quic = t_quic.elapsed();
    let total_bits_bi = (recv_count as f64) * (pkt_bytes as f64) * 8.0 * 2.0; // tx + rx echo
    let mbps = total_bits_bi / dt_quic.as_secs_f64() / 1e6;
    let kpps = (recv_count as f64 * 2.0) / dt_quic.as_secs_f64() / 1e3;
    println!(
        "QUIC STP-1 v2 echo:    {recv_count}/{total_pkts} pkts ({pkt_bytes}B) in {:.2} ms | {:.1} Mbps ({:.1} kpps bi-dir)",
        dt_quic.as_secs_f64() * 1000.0,
        mbps,
        kpps
    );

    handle.disconnect().await;
    gw.shutdown().await;
}
