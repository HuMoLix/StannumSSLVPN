use boringtun::noise::{Tunn, TunnResult};
use boringtun::x25519::{PublicKey, StaticSecret};
use bytes::Bytes;
use rand::rngs::OsRng;
use rand::RngCore;
use zeroize::Zeroize;

const WG_SCRATCH_CAPACITY: usize = 65_536 + 256;

/// Ephemeral X25519 keypair exchanged inside the TLS 1.3 channel-bound STP-1 handshake
/// when `TunnelEngine::WireGuardObfs` is negotiated.
pub struct WgKeypair {
    pub private_key: [u8; 32],
    pub public_key: [u8; 32],
}

impl WgKeypair {
    pub fn generate() -> Self {
        let mut raw = [0u8; 32];
        OsRng.fill_bytes(&mut raw);
        let secret = StaticSecret::from(raw);
        let private_key = secret.to_bytes();
        let public_key = PublicKey::from(&secret).to_bytes();
        raw.zeroize();
        Self {
            private_key,
            public_key,
        }
    }
}

impl Drop for WgKeypair {
    fn drop(&mut self) {
        self.private_key.zeroize();
    }
}

#[derive(Debug, Default)]
pub struct WgDecapOutput {
    pub to_tunnel: Vec<Bytes>,
    pub to_network: Vec<Bytes>,
}

/// Pure-Rust WireGuard Noise_IKpsk2 codec wrapped inside obfuscated TLS 1.3 transport framing.
/// Uses the RFC 9266 TLS 1.3 channel-binding secret as the WireGuard preshared key (PSK).
pub struct WgTunnelCodec {
    tunn: Tunn,
    buf: Vec<u8>,
}

impl WgTunnelCodec {
    pub fn new(
        local_private: [u8; 32],
        peer_public: [u8; 32],
        preshared_key: [u8; 32],
        index: u32,
        persistent_keepalive_secs: Option<u16>,
    ) -> Self {
        let mut local_priv = local_private;
        let secret = StaticSecret::from(local_priv);
        local_priv.zeroize();
        let peer_pub = PublicKey::from(peer_public);
        let tunn = Tunn::new(
            secret,
            peer_pub,
            Some(preshared_key),
            persistent_keepalive_secs,
            index,
            None,
        );
        Self {
            tunn,
            buf: vec![0u8; WG_SCRATCH_CAPACITY],
        }
    }

    pub fn initiate_handshake(&mut self) -> Option<Bytes> {
        match self.tunn.format_handshake_initiation(&mut self.buf, false) {
            TunnResult::WriteToNetwork(pkt) => Some(Bytes::copy_from_slice(pkt)),
            _ => None,
        }
    }

    pub fn encapsulate_ip(&mut self, ip_packet: &[u8]) -> Vec<Bytes> {
        let mut out = Vec::new();
        match self.tunn.encapsulate(ip_packet, &mut self.buf) {
            TunnResult::WriteToNetwork(pkt) => out.push(Bytes::copy_from_slice(pkt)),
            TunnResult::Done | TunnResult::Err(_) => {}
            TunnResult::WriteToTunnelV4(_, _) | TunnResult::WriteToTunnelV6(_, _) => {}
        }
        out
    }

    pub fn decapsulate_wire(&mut self, wire_pkt: &[u8]) -> WgDecapOutput {
        let mut out = WgDecapOutput::default();
        let mut need_drain = false;
        match self.tunn.decapsulate(None, wire_pkt, &mut self.buf) {
            TunnResult::WriteToTunnelV4(pkt, _) | TunnResult::WriteToTunnelV6(pkt, _) => {
                out.to_tunnel.push(Bytes::copy_from_slice(pkt));
            }
            TunnResult::WriteToNetwork(pkt) => {
                out.to_network.push(Bytes::copy_from_slice(pkt));
                need_drain = true;
            }
            TunnResult::Done | TunnResult::Err(_) => {}
        }
        while need_drain {
            match self.tunn.decapsulate(None, &[], &mut self.buf) {
                TunnResult::WriteToNetwork(pkt) => {
                    out.to_network.push(Bytes::copy_from_slice(pkt));
                }
                TunnResult::WriteToTunnelV4(pkt, _) | TunnResult::WriteToTunnelV6(pkt, _) => {
                    out.to_tunnel.push(Bytes::copy_from_slice(pkt));
                }
                TunnResult::Done | TunnResult::Err(_) => {
                    need_drain = false;
                }
            }
        }
        out
    }

    pub fn tick_timers(&mut self) -> Option<Bytes> {
        match self.tunn.update_timers(&mut self.buf) {
            TunnResult::WriteToNetwork(pkt) => Some(Bytes::copy_from_slice(pkt)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use tokio::io::duplex;

    use super::*;
    use crate::frame::{
        decode_datagram, encode_datagram, read_control_frame, write_control_frame, ControlFrame,
        DatagramFrame,
    };
    use crate::ip::build_icmp_echo_request;

    #[test]
    fn wg_codec_handshake_and_bidirectional_ip_exchange() {
        let c_kp = WgKeypair::generate();
        let s_kp = WgKeypair::generate();
        let psk = [0x5A; 32];

        let mut client = WgTunnelCodec::new(c_kp.private_key, s_kp.public_key, psk, 1, Some(25));
        let mut server = WgTunnelCodec::new(s_kp.private_key, c_kp.public_key, psk, 2, Some(25));

        let init = client
            .initiate_handshake()
            .expect("client must emit Noise handshake init");
        let s_out = server.decapsulate_wire(&init);
        assert_eq!(s_out.to_network.len(), 1, "server must emit handshake response");
        assert!(s_out.to_tunnel.is_empty());

        let c_out = client.decapsulate_wire(&s_out.to_network[0]);
        assert!(c_out.to_tunnel.is_empty());
        // Client emits transport keepalive confirming handshake completion.
        let mut s_packets = Vec::new();
        for pkt in &c_out.to_network {
            s_packets.extend(server.decapsulate_wire(pkt).to_tunnel);
        }
        assert!(s_packets.is_empty());

        // Client -> Server IP packet.
        let ip_c2s = build_icmp_echo_request(
            Ipv4Addr::new(10, 10, 0, 2),
            Ipv4Addr::new(10, 10, 0, 1),
            0x4242,
            1,
            b"wg-c2s",
        );
        let wire_c2s = client.encapsulate_ip(&ip_c2s);
        assert_eq!(wire_c2s.len(), 1);
        let decap_s = server.decapsulate_wire(&wire_c2s[0]);
        assert_eq!(decap_s.to_tunnel.len(), 1);
        assert_eq!(&decap_s.to_tunnel[0][..], &ip_c2s[..]);

        // Server -> Client IP packet.
        let ip_s2c = build_icmp_echo_request(
            Ipv4Addr::new(10, 10, 0, 1),
            Ipv4Addr::new(10, 10, 0, 2),
            0x4242,
            2,
            b"wg-s2c",
        );
        let wire_s2c = server.encapsulate_ip(&ip_s2c);
        assert_eq!(wire_s2c.len(), 1);
        let decap_c = client.decapsulate_wire(&wire_s2c[0]);
        assert_eq!(decap_c.to_tunnel.len(), 1);
        assert_eq!(&decap_c.to_tunnel[0][..], &ip_s2c[..]);
    }

    #[test]
    fn wg_codec_rejects_mismatched_psk() {
        let c_kp = WgKeypair::generate();
        let s_kp = WgKeypair::generate();

        let mut client =
            WgTunnelCodec::new(c_kp.private_key, s_kp.public_key, [0x11; 32], 1, Some(25));
        let mut server =
            WgTunnelCodec::new(s_kp.private_key, c_kp.public_key, [0x22; 32], 2, Some(25));

        let init = client.initiate_handshake().unwrap();
        let s_out = server.decapsulate_wire(&init);
        // In WireGuard Noise_IKpsk2, PSK is mixed into the handshake response (msg 2),
        // so the initiator must reject the responder's msg 2 on PSK mismatch.
        assert_eq!(s_out.to_network.len(), 1);
        let c_out = client.decapsulate_wire(&s_out.to_network[0]);
        assert!(
            c_out.to_network.is_empty(),
            "client must reject handshake response with mismatched PSK"
        );
        assert!(c_out.to_tunnel.is_empty());

        // Server cannot decrypt any packet sent under mismatched session keys.
        let ip = build_icmp_echo_request(
            Ipv4Addr::new(10, 10, 0, 2),
            Ipv4Addr::new(10, 10, 0, 1),
            1,
            1,
            b"bad-psk",
        );
        let wire = server.encapsulate_ip(&ip);
        for pkt in wire {
            let decap = client.decapsulate_wire(&pkt);
            assert!(decap.to_tunnel.is_empty());
        }
    }

    #[tokio::test]
    async fn wg_control_and_datagram_frames_round_trip() {
        let sample = Bytes::from_static(b"wg-noise-payload-bytes");
        let dg = DatagramFrame::WgPacket(sample.clone());
        let encoded = encode_datagram(&dg, true);
        assert!(encoded.len() > 2 + sample.len());
        assert_eq!(decode_datagram(encoded).unwrap(), dg);

        let (mut tx, mut rx) = duplex(4096);
        let ctrl = ControlFrame::WgPacket(sample);
        write_control_frame(&mut tx, &ctrl, true).await.unwrap();
        assert_eq!(read_control_frame(&mut rx).await.unwrap(), ctrl);
    }
}
