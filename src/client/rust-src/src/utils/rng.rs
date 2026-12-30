/// Simple deterministic xorshift64 PRNG for simulated telemetry and mock license codes.
pub struct XorShift64(u64);

impl XorShift64 {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_deterministic_nonzero_sequence() {
        let mut a = XorShift64::new(0x5EED_CAFE_1234_5678);
        let mut b = XorShift64::new(0x5EED_CAFE_1234_5678);
        let seq_a: Vec<u64> = (0..5).map(|_| a.next_u64()).collect();
        let seq_b: Vec<u64> = (0..5).map(|_| b.next_u64()).collect();
        assert_eq!(seq_a, seq_b);
        assert!(seq_a.iter().all(|&v| v != 0));
    }
}
