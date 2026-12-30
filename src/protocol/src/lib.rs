pub mod crypto;
pub mod frame;
pub mod ip;
pub mod messages;
pub mod ratelimit;
pub mod tls;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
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

pub use crypto::{
    cert_sha256, cert_sha256_hex, compute_client_auth_proof, compute_server_auth_proof,
    constant_time_eq, derive_password_key, parse_sha256_hex, random_nonce,
    CHANNEL_BINDING_CONTEXT, CHANNEL_BINDING_LABEL,
};
pub use frame::{
    decode_datagram, encode_datagram, read_control_frame, write_control_frame, ControlFrame,
    DatagramFrame, ALPN_HTTP11, ALPN_STP1, MAX_FRAME_PAYLOAD, PROTOCOL_VERSION,
};
pub use ip::{
    build_icmp_echo_reply, build_icmp_echo_request, internet_checksum, ip_version, ipv4_dst,
    ipv4_src,
};
pub use messages::{
    AuthMode, AuthRequest, AuthResponse, QuotaSyncPayload, ReasonPayload, ServerHello,
    ServerHiResponse, TunnelAssignConfig, STANNUM_PROTOCOL_NAME, STANNUM_SERVER_SERVICE,
};
pub use ratelimit::TokenBucket;
pub use tls::{
    build_client_tls_config, build_server_tls_config, load_certs_from_pem,
    load_private_key_from_pem, TlsVerificationPolicy,
};

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use std::net::Ipv4Addr;
    use tokio::io::duplex;

    #[tokio::test]
    async fn control_frame_round_trips_with_and_without_padding() {
        let (mut tx, mut rx) = duplex(8192);
        let hello = ControlFrame::ServerHello(ServerHello {
            protocol_version: PROTOCOL_VERSION,
            server_nonce: [0x11; 32],
            server_name: "gw-1".to_string(),
            padding_supported: true,
        });
        write_control_frame(&mut tx, &hello, true).await.unwrap();
        let decoded = read_control_frame(&mut rx).await.unwrap();
        assert_eq!(decoded, hello);

        let pkt = ControlFrame::IpPacket(Bytes::from_static(&[0x45, 0x00, 0x00, 0x14]));
        write_control_frame(&mut tx, &pkt, false).await.unwrap();
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), pkt);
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
    }

    #[test]
    fn sha256_pin_parser_tolerates_colons_and_case() {
        let digest = cert_sha256(b"test-cert-der");
        let hex = cert_sha256_hex(b"test-cert-der");
        assert_eq!(parse_sha256_hex(&hex), Some(digest));
        let lower_colon = hex
            .to_ascii_lowercase()
            .as_bytes()
            .chunks(2)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(":");
        assert_eq!(parse_sha256_hex(&lower_colon), Some(digest));
        assert!(parse_sha256_hex("deadbeef").is_none());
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
        assert_eq!(reply[20], 0); // Echo Reply
        assert_eq!(internet_checksum(&reply[..20]), 0);
        assert_eq!(internet_checksum(&reply[20..]), 0);
    }

    #[tokio::test]
    async fn token_bucket_unlimited_is_instant_and_limited_throttles() {
        let unlimited = TokenBucket::new(None);
        unlimited.consume(1_000_000).await;

        let limited = TokenBucket::new(Some(1)); // 125_000 B/s, burst 31_250 B
        let start = tokio::time::Instant::now();
        limited.consume(31_250).await;
        limited.consume(12_500).await; // ~100 ms refill
        assert!(start.elapsed() >= std::time::Duration::from_millis(60));
    }
}
