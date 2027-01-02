use std::hint::black_box;
use std::time::Instant;

use bytes::{Bytes, BytesMut};
use stannum_protocol::{
    cert_sha256, compute_api_cb_sig, decode_datagram, encode_datagram_into, random_nonce_hex,
    tunnel_h2_preface, verify_api_cb_sig, AuthMode, AuthRequest, ControlFrame, DatagramFrame,
    EnvelopeSession, ServerEnvelopeKeypair, ServerHello, TunnelEngine, PROTOCOL_VERSION,
};

fn main() {
    println!("=== Stannum Protocol P0/P1/P2 Microbenchmark ===");

    // 1. ObfBytes unmask
    let n_obf = 200_000usize;
    let t0 = Instant::now();
    for _ in 0..n_obf {
        let v = tunnel_h2_preface();
        black_box(v);
    }
    let dt = t0.elapsed();
    println!(
        "ObfBytes unmask (24B):        {n_obf} ops in {:.2} ms ({:.0} ns/op)",
        dt.as_secs_f64() * 1000.0,
        dt.as_nanos() as f64 / n_obf as f64
    );

    // 2. Cert SHA-256 (pin check baseline)
    let fake_cert = vec![0x30u8; 1024];
    let n_hash = 100_000usize;
    let t0 = Instant::now();
    for _ in 0..n_hash {
        black_box(cert_sha256(black_box(&fake_cert)));
    }
    let dt = t0.elapsed();
    println!(
        "Cert SHA-256 (1 KiB):         {n_hash} ops in {:.2} ms ({:.2} us/op)",
        dt.as_secs_f64() * 1000.0,
        dt.as_micros() as f64 / n_hash as f64
    );

    // 3. TLS Channel-Binding HMAC sign + verify
    let cb = [0x42u8; 32];
    let body = vec![0x5Au8; 1024];
    let nonce = random_nonce_hex(16);
    let ts = "1800000000123";
    let n_cb = 50_000usize;
    let t0 = Instant::now();
    for _ in 0..n_cb {
        let sig = compute_api_cb_sig(&cb, "POST", "/api/v1/auth/login", ts, &nonce, &body);
        assert!(verify_api_cb_sig(&cb, "POST", "/api/v1/auth/login", ts, &nonce, &body, &sig));
    }
    let dt = t0.elapsed();
    println!(
        "TLS CB HMAC sign+verify (1K): {n_cb} ops in {:.2} ms ({:.2} us/op)",
        dt.as_secs_f64() * 1000.0,
        dt.as_micros() as f64 / n_cb as f64
    );

    // 4. Full P1 E2EE envelope (X25519 + HKDF + ChaCha20-Poly1305) req+resp round-trip
    let kp = ServerEnvelopeKeypair::generate();
    let pk = kp.public_key_bytes();
    for &sz in &[256usize, 1024, 16 * 1024] {
        let payload = vec![0x33u8; sz];
        let iters = if sz <= 1024 { 5_000usize } else { 2_000usize };
        let t0 = Instant::now();
        for _ in 0..iters {
            let cs = EnvelopeSession::initiate(&pk, ts, &nonce).unwrap();
            let sealed_req = cs
                .seal_request("POST", "/api/v1/auth/login", ts, &nonce, "SN-FP-BENCH", &payload)
                .unwrap();
            let ss = kp.derive_session(&cs.client_epk_bytes(), ts, &nonce).unwrap();
            let opened_req = ss
                .open_request("POST", "/api/v1/auth/login", ts, &nonce, "SN-FP-BENCH", &sealed_req)
                .unwrap();
            let sealed_resp = ss
                .seal_response("POST", "/api/v1/auth/login", 200, ts, &nonce, &opened_req)
                .unwrap();
            let opened_resp = cs
                .open_response("POST", "/api/v1/auth/login", 200, ts, &nonce, &sealed_resp)
                .unwrap();
            black_box(opened_resp);
        }
        let dt = t0.elapsed();
        println!(
            "P1 Envelope RT ({sz:>5} B):    {iters} ops in {:.2} ms ({:.2} us/op, {:.0} ops/s)",
            dt.as_secs_f64() * 1000.0,
            dt.as_micros() as f64 / iters as f64,
            iters as f64 / dt.as_secs_f64()
        );
    }

    // 5. Postcard vs JSON control frame size & speed
    let auth_req = AuthRequest {
        username: "HuMoLix".to_string(),
        machine_id: "SN-WIN-BENCH-001".to_string(),
        requested_mtu: 1420,
        mode: AuthMode::Tunnel,
        client_nonce: [0x11; 32],
        auth_proof: [0x22; 32],
        enable_padding: true,
        engine: TunnelEngine::Stp1,
        wg_public_key: None,
    };
    let hello = ServerHello {
        protocol_version: PROTOCOL_VERSION,
        server_nonce: [0x33; 32],
        server_name: "stannum-gw-1".to_string(),
        padding_supported: true,
    };
    let pc_auth = postcard::to_allocvec(&auth_req).unwrap();
    let json_auth = serde_json::to_vec(&auth_req).unwrap();
    let pc_hello = postcard::to_allocvec(&hello).unwrap();
    let json_hello = serde_json::to_vec(&hello).unwrap();
    println!(
        "AuthRequest size: postcard={} B vs JSON={} B ({:.1}% smaller)",
        pc_auth.len(),
        json_auth.len(),
        (1.0 - pc_auth.len() as f64 / json_auth.len() as f64) * 100.0
    );
    println!(
        "ServerHello size: postcard={} B vs JSON={} B ({:.1}% smaller)",
        pc_hello.len(),
        json_hello.len(),
        (1.0 - pc_hello.len() as f64 / json_hello.len() as f64) * 100.0
    );

    let n_pc = 100_000usize;
    let t0 = Instant::now();
    for _ in 0..n_pc {
        let b = postcard::to_allocvec(&auth_req).unwrap();
        let d: AuthRequest = postcard::from_bytes(&b).unwrap();
        black_box(d);
    }
    let dt_pc = t0.elapsed();
    let t0 = Instant::now();
    for _ in 0..n_pc {
        let b = serde_json::to_vec(&auth_req).unwrap();
        let d: AuthRequest = serde_json::from_slice(&b).unwrap();
        black_box(d);
    }
    let dt_json = t0.elapsed();
    println!(
        "AuthRequest RT:   postcard={:.2} us/op vs JSON={:.2} us/op ({:.2}x faster)",
        dt_pc.as_micros() as f64 / n_pc as f64,
        dt_json.as_micros() as f64 / n_pc as f64,
        dt_json.as_secs_f64() / dt_pc.as_secs_f64()
    );

    let _ = ControlFrame::ServerHello(hello);

    // 6. Datagram slab encode + decode at 1400B MTU
    let pkt = Bytes::from(vec![0x45u8; 1400]);
    let mut slab = BytesMut::with_capacity(64 * 1024);
    let n_dg = 500_000usize;
    let t0 = Instant::now();
    for _ in 0..n_dg {
        let raw = encode_datagram_into(&mut slab, &DatagramFrame::IpPacket(pkt.clone()), true, Some(1450));
        let dec = decode_datagram(raw).unwrap();
        black_box(dec);
    }
    let dt = t0.elapsed();
    let gbps = (n_dg as f64 * 1400.0 * 8.0) / dt.as_secs_f64() / 1e9;
    let mpps = n_dg as f64 / dt.as_secs_f64() / 1e6;
    println!(
        "Datagram slab (1400 B):       {n_dg} ops in {:.2} ms ({:.2} Mpps, {:.2} Gbps)",
        dt.as_secs_f64() * 1000.0,
        mpps,
        gbps
    );
}
