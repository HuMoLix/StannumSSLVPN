use hmac::{Hmac, Mac};
use sha2::Sha256;
use stannum_app::TotpVerifier;
use stannum_protocol::constant_time_eq;

type HmacSha256 = Hmac<Sha256>;

pub struct Rfc6238TotpVerifier;

impl Rfc6238TotpVerifier {
    pub fn compute_code(secret: &str, counter: u64) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key");
        mac.update(&counter.to_be_bytes());
        let digest = mac.finalize().into_bytes();
        let offset = (digest[digest.len() - 1] & 0x0f) as usize;
        let binary = u32::from_be_bytes([
            digest[offset] & 0x7f,
            digest[offset + 1],
            digest[offset + 2],
            digest[offset + 3],
        ]);
        format!("{:06}", binary % 1_000_000)
    }
}

impl TotpVerifier for Rfc6238TotpVerifier {
    fn verify_code(&self, secret: &str, code: &str, now_unix: u64) -> bool {
        let counter = now_unix / 30;
        for delta in [-1i64, 0, 1] {
            let step = (counter as i64 + delta).max(0) as u64;
            let expected = Self::compute_code(secret, step);
            if constant_time_eq(expected.as_bytes(), code.as_bytes()) {
                return true;
            }
        }
        false
    }
}
