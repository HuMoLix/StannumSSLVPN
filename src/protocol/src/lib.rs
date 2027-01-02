pub mod api;
pub mod cert_probe;
pub mod crypto;
pub mod envelope;
pub mod frame;
pub mod ip;
pub mod messages;
pub mod obf;
pub mod ratelimit;
pub mod tls;
pub mod wg;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("binary codec error: {0}")]
    Codec(String),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u8),
    #[error("unknown frame type: 0x{0:02x}")]
    UnknownFrameType(u8),
    #[error("frame payload too large: {0} bytes")]
    FrameTooLarge(usize),
    #[error("malformed frame: {0}")]
    MalformedFrame(&'static str),
    #[error("TLS configuration error: {0}")]
    TlsConfig(String),
}

pub use api::{
    now_unix_ms, ApiResponse, ApiStatus, ChangePasswordBody, DeletedDto, ForceUpdateReason,
    KickResultDto, LoginBody, LoginResponseDto, LogoutBody, RefreshBody, RegisterBody,
    ServerHiResponse, ServerUpdateVersionResponse, UnbindResultDto, UpdateCheckResponse,
    UserSummaryDto, DEFAULT_TIMESTAMP_TOLERANCE_MS, DEFAULT_TIMESTAMP_TOLERANCE_SECS,
    HEADER_CB_SIG, HEADER_CLIENT_FP, HEADER_CLIENT_VERSION, HEADER_ENVELOPE_AAD_TAG,
    HEADER_ENVELOPE_ALG, HEADER_ENVELOPE_EPK, HEADER_NONCE, HEADER_PROTOCOL_VERSION,
    HEADER_SERVER_MARKER, HEADER_TIMESTAMP,
};
pub use crypto::{
    cert_sha256, cert_sha256_hex, cert_spki_sha256, cert_spki_sha256_hex, compute_api_cb_sig,
    compute_client_auth_proof, compute_hi_cb_sig, compute_server_auth_proof, constant_time_eq,
    decode_hex, derive_password_key, encode_hex, is_valid_nonce_hex, parse_pin_list,
    parse_sha256_hex, random_nonce, random_nonce_hex, verify_api_cb_sig, verify_hi_cb_sig,
};
pub use envelope::{EnvelopeSession, ServerEnvelopeKeypair, ENVELOPE_ALG_V1, ENVELOPE_PAD_BUCKET};
pub use frame::{
    decode_datagram, encode_datagram, encode_datagram_into, read_control_frame,
    write_control_frame, write_control_frames_batch, ControlFrame, ControlFrameReader,
    DatagramFrame, ALPN_H2, ALPN_H3, ALPN_HTTP11, HTTP2_CLIENT_PREFACE, MAX_FRAME_PAYLOAD,
    PROTOCOL_VERSION, SMALL_PACKET_PADDING_THRESHOLD,
};
pub use cert_probe::{
    encode_pem_cert_chain, format_short_fingerprint, normalize_server_address, open_cert_blob,
    parse_inspected_cert_chain, seal_cert_blob, InspectedServerCert,
};
pub use ip::{
    build_icmp_echo_reply, build_icmp_echo_request, internet_checksum, ip_version, ipv4_dst,
    ipv4_src,
};
pub use messages::{
    AuthMode, AuthRequest, AuthResponse, ClientTelemetryReport, FlowAuditSample, QuotaSyncPayload,
    ReasonPayload, ServerHello, TunnelAssignConfig, TunnelEngine, STANNUM_PROTOCOL_NAME,
    STANNUM_SERVER_SERVICE,
};
pub use obf::{
    api_channel_binding_context, api_channel_binding_label, channel_binding_context,
    channel_binding_label, tunnel_h2_preface, tunnel_h3_preface, ObfBytes,
};
pub use ratelimit::TokenBucket;
pub use tls::{
    build_cert_probe_tls_config, build_client_tls_config, build_server_tls_config,
    load_certs_from_pem, load_private_key_from_pem, TlsVerificationPolicy, INSECURE_TLS_ALLOWED,
};
pub use wg::{WgDecapOutput, WgKeypair, WgTunnelCodec};

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use std::net::Ipv4Addr;
    use tokio::io::duplex;

    #[tokio::test]
    async fn control_frame_round_trips_with_postcard_binary() {
        let (mut tx, mut rx) = duplex(8192);
        let hello = ControlFrame::ServerHello(ServerHello {
            protocol_version: PROTOCOL_VERSION,
            server_nonce: [0x11; 32],
            server_name: "gw-1".to_string(),
            padding_supported: true,
        });
        write_control_frame(&mut tx, &hello, false).await.unwrap();
        let mut raw_wire = vec![0u8; 6 + 40];
        // Read header first to inspect payload bytes.
        let mut hdr = [0u8; 6];
        tokio::io::AsyncReadExt::read_exact(&mut rx, &mut hdr).await.unwrap();
        assert_eq!(hdr[0], PROTOCOL_VERSION);
        let payload_len = u16::from_be_bytes([hdr[3], hdr[4]]) as usize;
        raw_wire.resize(payload_len, 0);
        tokio::io::AsyncReadExt::read_exact(&mut rx, &mut raw_wire).await.unwrap();
        let raw_str = String::from_utf8_lossy(&raw_wire);
        assert!(!raw_str.contains("serverNonce"), "control frame must not carry JSON field names");
        assert_ne!(raw_wire[0], b'{');

        // Full round-trip with and without padding
        write_control_frame(&mut tx, &hello, true).await.unwrap();
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), hello);

        let pkt = ControlFrame::IpPacket(Bytes::from_static(&[0x45, 0x00, 0x00, 0x14]));
        write_control_frame(&mut tx, &pkt, false).await.unwrap();
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), pkt);

        // Batch write + cancel-safe ControlFrameReader::read_frames_batch (including zero-copy IpPacket/WgPacket).
        let batch = vec![
            ControlFrame::IpPacket(Bytes::from(vec![0x45; 1350])),
            ControlFrame::WgPacket(Bytes::from(vec![0x04; 1312])),
            ControlFrame::Ping {
                seq: 9,
                client_ts_ms: 1_700_000_000_000,
            },
        ];
        write_control_frames_batch(&mut tx, &batch, true).await.unwrap();
        let mut reader = ControlFrameReader::new();
        let mut got = Vec::new();
        while got.len() < batch.len() {
            got.extend(reader.read_frames_batch(&mut rx, 64).await.unwrap());
        }
        assert_eq!(got, batch);
    }

    #[test]
    fn datagram_frame_round_trips_with_padding() {
        let ip = DatagramFrame::IpPacket(Bytes::from_static(b"hello-ip-pkt"));
        let raw = encode_datagram(&ip, true);
        assert!(raw.len() > 2 + 12);
        assert_eq!(decode_datagram(raw).unwrap(), ip);

        let ping = DatagramFrame::Ping {
            seq: 42,
            client_ts_ms: 123_456,
        };
        assert_eq!(decode_datagram(encode_datagram(&ping, false)).unwrap(), ping);
    }

    #[test]
    fn channel_binding_detects_mitm_and_mismatch() {
        let pw_key = derive_password_key("HuMoLix", "123456");
        let cb_real = [0xAA; 32];
        let cb_mitm = [0xBB; 32];
        let s_nonce = [0x01; 32];
        let c_nonce = [0x02; 32];

        let proof_real =
            compute_client_auth_proof(&pw_key, &cb_real, &s_nonce, &c_nonce, "SN-WIN-TEST");
        let proof_mitm =
            compute_client_auth_proof(&pw_key, &cb_mitm, &s_nonce, &c_nonce, "SN-WIN-TEST");
        assert!(constant_time_eq(&proof_real, &proof_real));
        assert!(!constant_time_eq(&proof_real, &proof_mitm));

        let srv_real = compute_server_auth_proof(&pw_key, &cb_real, &c_nonce, &s_nonce);
        let srv_mitm = compute_server_auth_proof(&pw_key, &cb_mitm, &c_nonce, &s_nonce);
        assert!(!constant_time_eq(&srv_real, &srv_mitm));

        let sig = compute_api_cb_sig(&cb_real, "POST", "/api/v1/auth/login", "1800000000000", "abcdef0123456789", b"cipher");
        assert!(verify_api_cb_sig(&cb_real, "POST", "/api/v1/auth/login", "1800000000000", "abcdef0123456789", b"cipher", &sig));
        assert!(!verify_api_cb_sig(&cb_mitm, "POST", "/api/v1/auth/login", "1800000000000", "abcdef0123456789", b"cipher", &sig));
        assert!(!verify_api_cb_sig(&cb_real, "POST", "/api/v1/auth/login", "1800000000000", "abcdef0123456789", b"tamper", &sig));

        let hi_sig = compute_hi_cb_sig(&cb_real, "0123456789abcdef", "aabb", 1800000000000);
        assert!(verify_hi_cb_sig(&cb_real, "0123456789abcdef", "AABB", 1800000000000, &hi_sig));
        assert!(!verify_hi_cb_sig(&cb_mitm, "0123456789abcdef", "AABB", 1800000000000, &hi_sig));
    }

    #[test]
    fn sha256_pin_list_and_obfuscation_work() {
        let digest = cert_sha256(b"test-cert-der");
        let hex = cert_sha256_hex(b"test-cert-der");
        assert_eq!(parse_sha256_hex(&hex), Some(digest));
        let list = parse_pin_list(&format!("sha256/{hex}, {}", "AA".repeat(32))).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], digest);
        assert_eq!(list[1], [0xAA; 32]);
        assert!(parse_pin_list("deadbeef").is_err());

        static SECRET_SAMPLE: ObfBytes<11> = ObfBytes::new(b"frida-agent", 0x42);
        assert_ne!(&SECRET_SAMPLE.data[..], b"frida-agent");
        assert_eq!(SECRET_SAMPLE.unmask_string().as_str(), "frida-agent");

        let h2 = tunnel_h2_preface();
        assert_eq!(h2.len(), HTTP2_CLIENT_PREFACE.len());
        assert_ne!(&h2[..], HTTP2_CLIENT_PREFACE);
        assert_eq!(ALPN_H3, b"h3");
        assert_eq!(ALPN_H2, b"h2");
    }

    #[test]
    fn envelope_e2ee_round_trips_and_rejects_tampering() {
        let server_kp = ServerEnvelopeKeypair::generate();
        let server_pk = server_kp.public_key_bytes();
        let ts = "1800000000123";
        let nonce = random_nonce_hex(16);
        assert!(is_valid_nonce_hex(&nonce));

        let client_sess = EnvelopeSession::initiate(&server_pk, ts, &nonce).unwrap();
        let server_sess = server_kp
            .derive_session(&client_sess.client_epk_bytes(), ts, &nonce)
            .unwrap();

        let body = br#"{"username":"alice","password":"secret"}"#;
        let sealed = client_sess
            .seal_request("POST", "/api/v1/auth/login", ts, &nonce, "SN-FP-1", body)
            .unwrap();
        assert_eq!((sealed.len() - 16) % ENVELOPE_PAD_BUCKET, 0);
        let opened = server_sess
            .open_request("POST", "/api/v1/auth/login", ts, &nonce, "SN-FP-1", &sealed)
            .unwrap();
        assert_eq!(opened, body);

        // Tampering with AAD (fp) or ciphertext must fail authentication.
        assert!(server_sess
            .open_request("POST", "/api/v1/auth/login", ts, &nonce, "SN-FP-EVIL", &sealed)
            .is_err());
        let mut flipped = sealed.clone();
        flipped[0] ^= 0x01;
        assert!(server_sess
            .open_request("POST", "/api/v1/auth/login", ts, &nonce, "SN-FP-1", &flipped)
            .is_err());

        // Empty GET/DELETE AAD tag verification.
        let tag = client_sess
            .seal_empty_request_tag("GET", "/api/v1/updates/check", ts, &nonce, "SN-FP-1")
            .unwrap();
        server_sess
            .verify_empty_request_tag("GET", "/api/v1/updates/check", ts, &nonce, "SN-FP-1", &tag)
            .unwrap();
        assert!(server_sess
            .verify_empty_request_tag("GET", "/api/v1/updates/check", ts, &nonce, "SN-FP-2", &tag)
            .is_err());

        // Response sealing & opening.
        let resp_plain = br#"{"status":"success","code":200}"#;
        let resp_sealed = server_sess
            .seal_response("GET", "/api/v1/updates/check", 200, ts, &nonce, resp_plain)
            .unwrap();
        let resp_opened = client_sess
            .open_response("GET", "/api/v1/updates/check", 200, ts, &nonce, &resp_sealed)
            .unwrap();
        assert_eq!(resp_opened, resp_plain);
        assert!(client_sess
            .open_response("GET", "/api/v1/updates/check", 401, ts, &nonce, &resp_sealed)
            .is_err());
    }

    #[test]
    fn icmp_echo_request_and_reply_have_valid_checksums() {
        let src = Ipv4Addr::new(10, 10, 0, 2);
        let dst = Ipv4Addr::new(10, 10, 0, 1);
        let req = build_icmp_echo_request(src, dst, 0x1234, 7, b"stannum");
        assert_eq!(ip_version(&req), Some(4));
        assert_eq!(ipv4_src(&req), Some(src));
        assert_eq!(ipv4_dst(&req), Some(dst));
        assert_eq!(internet_checksum(&req[..20]), 0);
        assert_eq!(internet_checksum(&req[20..]), 0);

        let reply = build_icmp_echo_reply(&req).expect("should produce ICMP echo reply");
        assert_eq!(ipv4_src(&reply), Some(dst));
        assert_eq!(ipv4_dst(&reply), Some(src));
        assert_eq!(reply[20], 0);
        assert_eq!(internet_checksum(&reply[..20]), 0);
        assert_eq!(internet_checksum(&reply[20..]), 0);
    }

    #[tokio::test]
    async fn token_bucket_unlimited_is_instant_and_limited_throttles() {
        let unlimited = TokenBucket::from_mbytes_per_sec(None);
        unlimited.consume(1_000_000).await;

        let limited = TokenBucket::from_mbytes_per_sec(Some(1));
        let start = tokio::time::Instant::now();
        // Burst is 25% of 1 MiB/s = 262,144 B; consuming 350,000 B forces refill wait (~80 ms).
        limited.consume(262_144).await;
        limited.consume(87_856).await;
        assert!(start.elapsed() >= std::time::Duration::from_millis(50));
    }

    #[tokio::test]
    async fn quota_sync_and_auth_response_round_trip_i128_values() {
        let pb_9999: i128 = 9999 * 1024 * 1024 * 1024 * 1024 * 1024;
        let neg_100g: i128 = -100 * 1024 * 1024 * 1024;
        let (mut tx, mut rx) = duplex(4096);
        let q1 = ControlFrame::QuotaSync(QuotaSyncPayload {
            remaining_bytes: pb_9999,
            unlimited: true,
            speed_limit_mbs: None,
        });
        let q2 = ControlFrame::QuotaSync(QuotaSyncPayload {
            remaining_bytes: neg_100g,
            unlimited: false,
            speed_limit_mbs: Some(30),
        });
        write_control_frame(&mut tx, &q1, false).await.unwrap();
        write_control_frame(&mut tx, &q2, false).await.unwrap();
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), q1);
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), q2);
        let j = serde_json::to_string(&QuotaSyncPayload {
            remaining_bytes: pb_9999,
            unlimited: true,
            speed_limit_mbs: Some(100),
        })
        .unwrap();
        let back: QuotaSyncPayload = serde_json::from_str(&j).unwrap();
        assert_eq!(back.remaining_bytes, pb_9999);
        assert_eq!(back.speed_limit_mbs, Some(100));
    }

    #[test]
    fn random_padding_and_bulk_passthrough_work() {
        let small = DatagramFrame::IpPacket(Bytes::from_static(b"hello-ip-pkt"));
        let raw_small = encode_datagram(&small, true);
        let pad_len = raw_small[1] as usize;
        assert_eq!(pad_len, 128 - 12);
        let pad_slice = &raw_small[raw_small.len() - pad_len..];
        assert!(pad_slice.iter().any(|&b| b != 0));
        assert_eq!(decode_datagram(raw_small).unwrap(), small);

        for sz in [512usize, 1024, 1400] {
            let big = DatagramFrame::IpPacket(Bytes::from(vec![0xAB; sz]));
            let raw = encode_datagram(&big, true);
            assert_eq!(raw[1], 0);
            assert_eq!(raw.len(), 2 + sz);
            assert_eq!(decode_datagram(raw).unwrap(), big);
        }

        let mut slab = bytes::BytesMut::with_capacity(64 * 1024);
        let clamped = encode_datagram_into(&mut slab, &small, true, Some(40));
        assert!(clamped.len() <= 40);
        assert_eq!(decode_datagram(clamped).unwrap(), small);

        let pkt_a = encode_datagram_into(&mut slab, &small, true, Some(1400));
        let pkt_b = encode_datagram_into(&mut slab, &small, true, Some(1400));
        assert_eq!(decode_datagram(pkt_a).unwrap(), small);
        assert_eq!(decode_datagram(pkt_b).unwrap(), small);
    }

    #[tokio::test]
    async fn control_frame_batch_and_large_packet_passthrough() {
        let (mut tx, mut rx) = duplex(16_384);
        let frames = vec![
            ControlFrame::Ping { seq: 1, client_ts_ms: 10 },
            ControlFrame::IpPacket(Bytes::from(vec![0x45; 1024])),
            ControlFrame::Kick("done".to_string()),
        ];
        write_control_frames_batch(&mut tx, &frames, true).await.unwrap();
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), frames[0]);
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), frames[1]);
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), frames[2]);

        let (mut tx2, mut rx2) = duplex(4096);
        let big = ControlFrame::IpPacket(Bytes::from(vec![0x45; 1024]));
        write_control_frame(&mut tx2, &big, true).await.unwrap();
        let mut wire = vec![0u8; 6 + 1024];
        tokio::io::AsyncReadExt::read_exact(&mut rx2, &mut wire).await.unwrap();
        assert_eq!(wire[2], 0);
        assert_eq!(wire[5], 0);
    }

    #[test]
    fn api_response_envelope_and_hi_round_trip() {
        let hi = ServerHiResponse {
            service: STANNUM_SERVER_SERVICE.to_string(),
            protocol: STANNUM_PROTOCOL_NAME.to_string(),
            protocol_version: PROTOCOL_VERSION,
            server_version: "v202612310245a".to_string(),
            min_client_version: "v202612010000a".to_string(),
            latest_client_version: "v202612310245a".to_string(),
            required_client_version: "v202612310245a".to_string(),
            transports: vec!["quic".to_string(), "tls-tcp".to_string()],
            server_name: "gw-1".to_string(),
            server_time_ms: 1_800_000_000_123,
            update_available: true,
            force_update: true,
            force_update_reason: Some(ForceUpdateReason::ProtocolMismatch),
            update_message: Some("please upgrade".to_string()),
            clock_skew_ms: -12_500,
            api_enc_pubkey: "aa".repeat(32),
            api_enc_alg: ENVELOPE_ALG_V1.to_string(),
            spki_sha256: "BB".repeat(32),
        };
        let env = ApiResponse::ok(hi.clone());
        let val = serde_json::to_value(&env).unwrap();
        let obj = val.as_object().unwrap();
        assert_eq!(obj.len(), 4);
        assert_eq!(obj["status"], "success");
        assert_eq!(obj["code"], 200);
        assert!(obj["timestamp"].as_u64().unwrap() > 1_000_000_000_000);
        assert!(obj.get("message").is_none());
        assert!(obj.get("errorCode").is_none());
        assert_eq!(obj["data"]["apiEncAlg"], ENVELOPE_ALG_V1);
        let decoded: ApiResponse<ServerHiResponse> = serde_json::from_value(val).unwrap();
        assert_eq!(decoded.status, ApiStatus::Success);
        assert_eq!(decoded.data, Some(hi));

        let err = ApiResponse::error(401, "TIMESTAMP_EXPIRED", "expired");
        let err_val = serde_json::to_value(&err).unwrap();
        assert_eq!(err_val["status"], "error");
        assert_eq!(err_val["code"], 401);
        assert_eq!(err_val["errorCode"], "TIMESTAMP_EXPIRED");
        assert!(err_val.get("data").is_none());

        let upd = UpdateCheckResponse {
            has_update: true,
            current_version: "v202612300000a".to_string(),
            latest_version: "v202612310000a".to_string(),
            min_client_version: "v202612310000a".to_string(),
            protocol_version: PROTOCOL_VERSION,
            force_update: true,
            force_update_reason: Some(ForceUpdateReason::VersionTooOld),
            message: "upgrade required".to_string(),
        };
        let upd_dec: UpdateCheckResponse =
            serde_json::from_str(&serde_json::to_string(&upd).unwrap()).unwrap();
        assert_eq!(upd_dec, upd);

        let srv_upd = ServerUpdateVersionResponse {
            required_client_version: "v202701010343a".to_string(),
            latest_client_version: "v202701010343a".to_string(),
            min_client_version: "v202612010000a".to_string(),
            server_version: "v202612300549a".to_string(),
            protocol_version: PROTOCOL_VERSION,
            download_available: true,
            sha256: Some("AA".repeat(32)),
            file_size: Some(3_500_000),
            release_notes: Some("release".to_string()),
        };
        let srv_upd_dec: ServerUpdateVersionResponse =
            serde_json::from_str(&serde_json::to_string(&srv_upd).unwrap()).unwrap();
        assert_eq!(srv_upd_dec, srv_upd);
        assert_eq!(HEADER_NONCE, "x-stannum-nonce");
        assert_eq!(HEADER_CB_SIG, "x-stannum-cb-sig");
        assert_eq!(HEADER_ENVELOPE_ALG, "x-stannum-enc");
        assert_eq!(HEADER_ENVELOPE_EPK, "x-stannum-epk");
        assert_eq!(HEADER_ENVELOPE_AAD_TAG, "x-stannum-aad-tag");
    }

    #[test]
    fn insecure_skip_verify_builds_tls13_client_config() {
        assert!(INSECURE_TLS_ALLOWED);
        let cfg = build_client_tls_config(&TlsVerificationPolicy::InsecureSkipVerify, &[ALPN_HTTP11])
            .expect("InsecureSkipVerify must build TLS 1.3 client config");
        assert_eq!(cfg.alpn_protocols, vec![ALPN_HTTP11.to_vec()]);
    }

    #[tokio::test]
    async fn telemetry_report_round_trips_over_control_frame() {
        let (mut tx, mut rx) = duplex(8192);
        let report = ControlFrame::TelemetryReport(ClientTelemetryReport {
            ts_unix: 1_800_000_000,
            client_cpu_tenths: 237,
            client_mem_used_mb: 8192,
            client_mem_total_mb: 16384,
            flows: vec![FlowAuditSample {
                ts_unix: 1_800_000_000,
                app_name: "curl.exe".to_string(),
                pid: 4242,
                protocol: "TCP".to_string(),
                src_ip: "10.10.0.2:52100".to_string(),
                dst_ip: "1.1.1.1:443".to_string(),
                rx_bytes: 12_345,
                tx_bytes: 6_789,
                cpu_tenths: 15,
                mem_mb: 12,
            }],
        });
        write_control_frame(&mut tx, &report, true).await.unwrap();
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), report);
    }

    #[tokio::test]
    async fn control_frame_reader_is_cancel_safe_across_partial_writes() {
        use tokio::io::AsyncWriteExt;
        use tokio::sync::Notify;

        let payload_data: Vec<u8> = (0u32..1400).map(|i| (i.wrapping_mul(37) & 0xff) as u8).collect();
        let expected = ControlFrame::WgPacket(Bytes::from(payload_data));

        let mut encoded = Vec::new();
        // Encode via duplex helper to match exact wire layout including padding.
        let (mut enc_tx, mut enc_rx) = duplex(8192);
        write_control_frame(&mut enc_tx, &expected, true).await.unwrap();
        drop(enc_tx);
        tokio::io::AsyncReadExt::read_to_end(&mut enc_rx, &mut encoded)
            .await
            .unwrap();

        let (mut tx, mut rx) = duplex(8192);
        let mut reader = ControlFrameReader::new();
        let cancel = Notify::new();

        // Write 3 bytes (partial header) and cancel read_frame.
        tx.write_all(&encoded[..3]).await.unwrap();
        tx.flush().await.unwrap();
        let cancelled1 = tokio::select! {
            biased;
            res = reader.read_frame(&mut rx) => panic!("unexpected completion: {res:?}"),
            _ = tokio::time::sleep(std::time::Duration::from_millis(15)) => true,
        };
        assert!(cancelled1);

        // Write next 10 bytes (header + partial payload) and cancel again.
        tx.write_all(&encoded[3..13]).await.unwrap();
        tx.flush().await.unwrap();
        cancel.notify_one();
        let cancelled2 = tokio::select! {
            biased;
            res = reader.read_frame(&mut rx) => panic!("unexpected completion: {res:?}"),
            _ = cancel.notified() => true,
        };
        assert!(cancelled2);

        // Write mid-payload chunk and cancel again.
        tx.write_all(&encoded[13..500]).await.unwrap();
        tx.flush().await.unwrap();
        let cancelled3 = tokio::select! {
            biased;
            res = reader.read_frame(&mut rx) => panic!("unexpected completion: {res:?}"),
            _ = tokio::time::sleep(std::time::Duration::from_millis(15)) => true,
        };
        assert!(cancelled3);

        // Deliver remainder and confirm exact frame recovery.
        tx.write_all(&encoded[500..]).await.unwrap();
        tx.flush().await.unwrap();
        let got = reader.read_frame(&mut rx).await.expect("must decode without framing corruption");
        match (got, expected) {
            (ControlFrame::WgPacket(a), ControlFrame::WgPacket(b)) => assert_eq!(a, b),
            other => panic!("unexpected frame pair: {other:?}"),
        }
    }
}
