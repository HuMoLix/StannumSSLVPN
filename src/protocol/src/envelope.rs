use rand::rngs::OsRng;
use rand::RngCore;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use ring::hkdf::{KeyType, Salt, HKDF_SHA256};
use x25519_dalek::{EphemeralSecret, PublicKey, StaticSecret};
use zeroize::Zeroizing;

use crate::crypto::{constant_time_eq, decode_hex, encode_hex};
use crate::ProtocolError;

pub const ENVELOPE_ALG_V1: &str = "x25519-chacha20poly1305-v1";
pub const ENVELOPE_PAD_BUCKET: usize = 64;

struct OkmLen(usize);

impl KeyType for OkmLen {
    fn len(&self) -> usize {
        self.0
    }
}

/// Long-term server X25519 keypair used to terminate ephemeral E2EE API envelopes.
pub struct ServerEnvelopeKeypair {
    secret: StaticSecret,
    public: PublicKey,
}

impl ServerEnvelopeKeypair {
    pub fn generate() -> Self {
        let secret = StaticSecret::random_from_rng(OsRng);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    pub fn from_secret_hex(raw: &str) -> Result<Self, ProtocolError> {
        let bytes = decode_hex(raw)
            .ok_or_else(|| ProtocolError::Crypto("invalid X25519 private key hex".to_string()))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| ProtocolError::Crypto("X25519 private key must be 32 bytes".to_string()))?;
        let arr = Zeroizing::new(arr);
        let secret = StaticSecret::from(*arr);
        let public = PublicKey::from(&secret);
        Ok(Self { secret, public })
    }

    pub fn public_key_bytes(&self) -> [u8; 32] {
        self.public.to_bytes()
    }

    pub fn public_key_hex(&self) -> String {
        encode_hex(self.public.as_bytes())
    }

    pub fn derive_session(
        &self,
        client_epk: &[u8; 32],
        timestamp_ms: &str,
        nonce: &str,
    ) -> Result<EnvelopeSession, ProtocolError> {
        let shared = Zeroizing::new(self.secret.diffie_hellman(&PublicKey::from(*client_epk)).to_bytes());
        EnvelopeSession::from_shared(&shared, *client_epk, timestamp_ms, nonce)
    }
}

/// Per-request X25519 + HKDF-SHA256 + ChaCha20-Poly1305 session with auto-zeroized keys/IVs.
pub struct EnvelopeSession {
    req_key: Zeroizing<[u8; 32]>,
    req_iv: Zeroizing<[u8; 12]>,
    resp_key: Zeroizing<[u8; 32]>,
    resp_iv: Zeroizing<[u8; 12]>,
    client_epk: [u8; 32],
}

impl EnvelopeSession {
    /// Initiates a fresh forward-secret session using a one-time client X25519 ephemeral keypair.
    pub fn initiate(
        server_pk: &[u8; 32],
        timestamp_ms: &str,
        nonce: &str,
    ) -> Result<Self, ProtocolError> {
        let eph_sk = EphemeralSecret::random_from_rng(OsRng);
        let eph_pk = PublicKey::from(&eph_sk).to_bytes();
        let shared = Zeroizing::new(eph_sk.diffie_hellman(&PublicKey::from(*server_pk)).to_bytes());
        Self::from_shared(&shared, eph_pk, timestamp_ms, nonce)
    }

    fn from_shared(
        shared: &[u8; 32],
        client_epk: [u8; 32],
        timestamp_ms: &str,
        nonce: &str,
    ) -> Result<Self, ProtocolError> {
        if constant_time_eq(shared, &[0u8; 32]) {
            return Err(ProtocolError::Crypto("rejected low-order X25519 public key".to_string()));
        }

        let mut salt_bytes = Vec::with_capacity(64 + timestamp_ms.len() + nonce.len());
        salt_bytes.extend_from_slice(b"stannum-env-v1:");
        salt_bytes.extend_from_slice(timestamp_ms.as_bytes());
        salt_bytes.extend_from_slice(b":");
        salt_bytes.extend_from_slice(nonce.as_bytes());
        salt_bytes.extend_from_slice(b":");
        salt_bytes.extend_from_slice(&client_epk);

        let salt = Salt::new(HKDF_SHA256, &salt_bytes);
        let prk = salt.extract(shared);

        let mut req_key = Zeroizing::new([0u8; 32]);
        let mut req_iv = Zeroizing::new([0u8; 12]);
        let mut resp_key = Zeroizing::new([0u8; 32]);
        let mut resp_iv = Zeroizing::new([0u8; 12]);

        prk.expand(&[b"req-key"], OkmLen(32))
            .map_err(|_| ProtocolError::Crypto("HKDF expand req-key failed".to_string()))?
            .fill(&mut *req_key)
            .map_err(|_| ProtocolError::Crypto("HKDF fill req-key failed".to_string()))?;
        prk.expand(&[b"req-iv"], OkmLen(12))
            .map_err(|_| ProtocolError::Crypto("HKDF expand req-iv failed".to_string()))?
            .fill(&mut *req_iv)
            .map_err(|_| ProtocolError::Crypto("HKDF fill req-iv failed".to_string()))?;
        prk.expand(&[b"resp-key"], OkmLen(32))
            .map_err(|_| ProtocolError::Crypto("HKDF expand resp-key failed".to_string()))?
            .fill(&mut *resp_key)
            .map_err(|_| ProtocolError::Crypto("HKDF fill resp-key failed".to_string()))?;
        prk.expand(&[b"resp-iv"], OkmLen(12))
            .map_err(|_| ProtocolError::Crypto("HKDF expand resp-iv failed".to_string()))?
            .fill(&mut *resp_iv)
            .map_err(|_| ProtocolError::Crypto("HKDF fill resp-iv failed".to_string()))?;

        Ok(Self {
            req_key,
            req_iv,
            resp_key,
            resp_iv,
            client_epk,
        })
    }

    pub fn client_epk_bytes(&self) -> [u8; 32] {
        self.client_epk
    }

    pub fn client_epk_hex(&self) -> String {
        encode_hex(&self.client_epk)
    }

    fn req_aad(
        &self,
        method: &str,
        path_and_query: &str,
        timestamp_ms: &str,
        nonce: &str,
        fp: &str,
    ) -> Vec<u8> {
        let mut aad = Vec::with_capacity(
            64 + method.len() + path_and_query.len() + timestamp_ms.len() + nonce.len() + fp.len(),
        );
        aad.extend_from_slice(b"req-v1\n");
        aad.extend_from_slice(method.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(path_and_query.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(timestamp_ms.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(nonce.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(fp.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(&self.client_epk);
        aad
    }

    fn resp_aad(
        &self,
        method: &str,
        path_and_query: &str,
        status_code: u16,
        timestamp_ms: &str,
        nonce: &str,
    ) -> Vec<u8> {
        let status = status_code.to_string();
        let mut aad = Vec::with_capacity(
            64 + method.len() + path_and_query.len() + status.len() + timestamp_ms.len() + nonce.len(),
        );
        aad.extend_from_slice(b"resp-v1\n");
        aad.extend_from_slice(method.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(path_and_query.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(status.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(timestamp_ms.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(nonce.as_bytes());
        aad.extend_from_slice(b"\n");
        aad.extend_from_slice(&self.client_epk);
        aad
    }

    fn pad_frame(plaintext: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        let plain_len: u32 = plaintext
            .len()
            .try_into()
            .map_err(|_| ProtocolError::Crypto("envelope payload too large".to_string()))?;
        let raw_len = 4 + plaintext.len();
        let rem = raw_len % ENVELOPE_PAD_BUCKET;
        let pad_len = if rem == 0 {
            0
        } else {
            ENVELOPE_PAD_BUCKET - rem
        };
        let mut buf = Vec::with_capacity(raw_len + pad_len + CHACHA20_POLY1305.tag_len());
        buf.extend_from_slice(&plain_len.to_be_bytes());
        buf.extend_from_slice(plaintext);
        if pad_len > 0 {
            let start = buf.len();
            buf.resize(start + pad_len, 0);
            OsRng.fill_bytes(&mut buf[start..]);
        }
        Ok(buf)
    }

    fn unpad_frame(plain_framed: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        if plain_framed.len() < 4 {
            return Err(ProtocolError::Crypto("envelope plaintext truncated".to_string()));
        }
        let plain_len = u32::from_be_bytes(plain_framed[0..4].try_into().unwrap()) as usize;
        if 4 + plain_len > plain_framed.len() {
            return Err(ProtocolError::Crypto("envelope length prefix out of bounds".to_string()));
        }
        Ok(plain_framed[4..4 + plain_len].to_vec())
    }

    fn make_key(raw: &[u8; 32]) -> Result<LessSafeKey, ProtocolError> {
        let unbound = UnboundKey::new(&CHACHA20_POLY1305, raw)
            .map_err(|_| ProtocolError::Crypto("failed to initialize ChaCha20-Poly1305 key".to_string()))?;
        Ok(LessSafeKey::new(unbound))
    }

    pub fn seal_request(
        &self,
        method: &str,
        path_and_query: &str,
        timestamp_ms: &str,
        nonce: &str,
        fp: &str,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let key = Self::make_key(&self.req_key)?;
        let aad = self.req_aad(method, path_and_query, timestamp_ms, nonce, fp);
        let mut buf = Self::pad_frame(plaintext)?;
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(*self.req_iv),
            Aad::from(&aad),
            &mut buf,
        )
        .map_err(|_| ProtocolError::Crypto("envelope request encryption failed".to_string()))?;
        Ok(buf)
    }

    pub fn open_request(
        &self,
        method: &str,
        path_and_query: &str,
        timestamp_ms: &str,
        nonce: &str,
        fp: &str,
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let key = Self::make_key(&self.req_key)?;
        let aad = self.req_aad(method, path_and_query, timestamp_ms, nonce, fp);
        let mut buf = ciphertext.to_vec();
        let plain_framed = key
            .open_in_place(
                Nonce::assume_unique_for_key(*self.req_iv),
                Aad::from(&aad),
                &mut buf,
            )
            .map_err(|_| ProtocolError::Crypto("envelope request authentication failed".to_string()))?;
        Self::unpad_frame(plain_framed)
    }

    /// Computes a 16-byte ChaCha20-Poly1305 tag over `b""` bound to `req_aad` for bodyless GET/DELETE requests.
    pub fn seal_empty_request_tag(
        &self,
        method: &str,
        path_and_query: &str,
        timestamp_ms: &str,
        nonce: &str,
        fp: &str,
    ) -> Result<String, ProtocolError> {
        let key = Self::make_key(&self.req_key)?;
        let aad = self.req_aad(method, path_and_query, timestamp_ms, nonce, fp);
        let mut empty = [];
        let tag = key
            .seal_in_place_separate_tag(
                Nonce::assume_unique_for_key(*self.req_iv),
                Aad::from(&aad),
                &mut empty,
            )
            .map_err(|_| ProtocolError::Crypto("envelope empty tag seal failed".to_string()))?;
        Ok(encode_hex(tag.as_ref()))
    }

    /// Verifies the detached AAD authentication tag for bodyless GET/DELETE requests in constant time.
    pub fn verify_empty_request_tag(
        &self,
        method: &str,
        path_and_query: &str,
        timestamp_ms: &str,
        nonce: &str,
        fp: &str,
        tag_hex: &str,
    ) -> Result<(), ProtocolError> {
        let provided = decode_hex(tag_hex)
            .ok_or_else(|| ProtocolError::Crypto("invalid envelope AAD tag hex".to_string()))?;
        let expected_hex = self.seal_empty_request_tag(method, path_and_query, timestamp_ms, nonce, fp)?;
        let expected = decode_hex(&expected_hex).expect("valid hex");
        if !constant_time_eq(&expected, &provided) {
            return Err(ProtocolError::Crypto("envelope AAD tag mismatch".to_string()));
        }
        Ok(())
    }

    pub fn seal_response(
        &self,
        method: &str,
        path_and_query: &str,
        status_code: u16,
        timestamp_ms: &str,
        nonce: &str,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let key = Self::make_key(&self.resp_key)?;
        let aad = self.resp_aad(method, path_and_query, status_code, timestamp_ms, nonce);
        let mut buf = Self::pad_frame(plaintext)?;
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(*self.resp_iv),
            Aad::from(&aad),
            &mut buf,
        )
        .map_err(|_| ProtocolError::Crypto("envelope response encryption failed".to_string()))?;
        Ok(buf)
    }

    pub fn open_response(
        &self,
        method: &str,
        path_and_query: &str,
        status_code: u16,
        timestamp_ms: &str,
        nonce: &str,
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let key = Self::make_key(&self.resp_key)?;
        let aad = self.resp_aad(method, path_and_query, status_code, timestamp_ms, nonce);
        let mut buf = ciphertext.to_vec();
        let plain_framed = key
            .open_in_place(
                Nonce::assume_unique_for_key(*self.resp_iv),
                Aad::from(&aad),
                &mut buf,
            )
            .map_err(|_| ProtocolError::Crypto("envelope response authentication failed".to_string()))?;
        Self::unpad_frame(plain_framed)
    }
}
