use zeroize::Zeroizing;

/// Compile-time XOR-obfuscated byte array so sensitive literals do not appear in plaintext in `.rdata`.
#[derive(Debug, Clone, Copy)]
pub struct ObfBytes<const N: usize> {
    pub key: u8,
    pub data: [u8; N],
}

impl<const N: usize> ObfBytes<N> {
    pub const fn new(plain: &[u8], key: u8) -> Self {
        assert!(plain.len() == N);
        let mut data = [0u8; N];
        let mut i = 0;
        while i < N {
            let mask = key.wrapping_add((i as u8).wrapping_mul(31));
            data[i] = plain[i] ^ mask;
            i += 1;
        }
        Self { key, data }
    }

    pub fn unmask(&self) -> Zeroizing<Vec<u8>> {
        // Prevent optimizer from constant-folding XOR back into plaintext literals.
        let key = std::hint::black_box(self.key);
        let mut out = Vec::with_capacity(N);
        for (i, &b) in self.data.iter().enumerate() {
            let mask = key.wrapping_add((i as u8).wrapping_mul(31));
            out.push(b ^ mask);
        }
        Zeroizing::new(out)
    }

    pub fn unmask_string(&self) -> Zeroizing<String> {
        let raw = self.unmask();
        let s = String::from_utf8_lossy(&raw).into_owned();
        Zeroizing::new(s)
    }
}

/// Tunnel client connection preface over ALPN `h2` (exact 24-byte length; differs at byte 19).
static OBF_TUNNEL_H2_PREFACE: ObfBytes<24> =
    ObfBytes::new(b"PRI * HTTP/2.0\r\n\r\nST\r\n\r\n", 0x5A);

/// MASQUE (RFC 9484 CONNECT-IP style) tunnel preface sent on the QUIC control stream under ALPN `h3`.
static OBF_TUNNEL_H3_PREFACE: ObfBytes<52> =
    ObfBytes::new(b"CONNECT /.well-known/masque/ip/0.0.0.0/0/ HTTP/3\r\n\r\n", 0xA7);

/// RFC 5705 / RFC 9266 TLS 1.3 keying material exporter label for STP-1 tunnel channel binding.
static OBF_CHANNEL_BINDING_LABEL: ObfBytes<24> =
    ObfBytes::new(b"EXPORTER-stannum-stp1-cb", 0x3D);

/// Fixed domain context bound into the exported STP-1 keying material.
static OBF_CHANNEL_BINDING_CONTEXT: ObfBytes<10> = ObfBytes::new(b"stannum-v1", 0xC3);

/// RFC 5705 / RFC 9266 TLS 1.3 exporter label for HTTPS control-plane API channel binding.
static OBF_API_CB_LABEL: ObfBytes<23> = ObfBytes::new(b"EXPORTER-stannum-api-cb", 0x71);

/// Fixed domain context bound into the exported HTTPS API keying material.
static OBF_API_CB_CONTEXT: ObfBytes<14> = ObfBytes::new(b"stannum-api-v1", 0x9E);

pub fn tunnel_h2_preface() -> Zeroizing<Vec<u8>> {
    OBF_TUNNEL_H2_PREFACE.unmask()
}

pub fn tunnel_h3_preface() -> Zeroizing<Vec<u8>> {
    OBF_TUNNEL_H3_PREFACE.unmask()
}

pub fn channel_binding_label() -> Zeroizing<Vec<u8>> {
    OBF_CHANNEL_BINDING_LABEL.unmask()
}

pub fn channel_binding_context() -> Zeroizing<Vec<u8>> {
    OBF_CHANNEL_BINDING_CONTEXT.unmask()
}

pub fn api_channel_binding_label() -> Zeroizing<Vec<u8>> {
    OBF_API_CB_LABEL.unmask()
}

pub fn api_channel_binding_context() -> Zeroizing<Vec<u8>> {
    OBF_API_CB_CONTEXT.unmask()
}
