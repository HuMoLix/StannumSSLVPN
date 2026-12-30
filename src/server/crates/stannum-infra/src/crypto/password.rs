use stannum_app::PasswordHasher;
use stannum_protocol::{constant_time_eq, derive_password_key};

pub struct StannumPasswordHasher;

impl PasswordHasher for StannumPasswordHasher {
    fn derive_key(&self, username: &str, password: &str) -> [u8; 32] {
        derive_password_key(username, password)
    }

    fn verify_key(&self, expected: &[u8; 32], candidate: &[u8; 32]) -> bool {
        constant_time_eq(expected, candidate)
    }
}
