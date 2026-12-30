use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use stannum_app::TokenCodec;
use stannum_domain::{now_unix_secs, DomainError, DomainResult, TokenClaims, TokenKind, TokenPair};
use stannum_protocol::constant_time_eq;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub struct HmacTokenCodec {
    secret: Vec<u8>,
    access_ttl_secs: u64,
    refresh_ttl_secs: u64,
}

impl HmacTokenCodec {
    pub fn new(secret: impl Into<Vec<u8>>, access_ttl_secs: u64, refresh_ttl_secs: u64) -> Self {
        Self {
            secret: secret.into(),
            access_ttl_secs: access_ttl_secs.max(60),
            refresh_ttl_secs: refresh_ttl_secs.max(300),
        }
    }

    fn sign(&self, claims: &TokenClaims) -> DomainResult<String> {
        let payload =
            serde_json::to_vec(claims).map_err(|e| DomainError::Internal(e.to_string()))?;
        let payload_b64 = URL_SAFE_NO_PAD.encode(&payload);
        let mut mac = HmacSha256::new_from_slice(&self.secret)
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        mac.update(payload_b64.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        Ok(format!("{payload_b64}.{sig_b64}"))
    }
}

impl TokenCodec for HmacTokenCodec {
    fn issue_pair(&self, username: &str, role: &str) -> DomainResult<TokenPair> {
        let now = now_unix_secs();
        let access = TokenClaims {
            jti: Uuid::new_v4().to_string(),
            sub: username.to_string(),
            role: role.to_string(),
            kind: TokenKind::Access,
            iat: now,
            exp: now + self.access_ttl_secs,
        };
        let refresh = TokenClaims {
            jti: Uuid::new_v4().to_string(),
            sub: username.to_string(),
            role: role.to_string(),
            kind: TokenKind::Refresh,
            iat: now,
            exp: now + self.refresh_ttl_secs,
        };
        Ok(TokenPair {
            access_token: self.sign(&access)?,
            refresh_token: self.sign(&refresh)?,
            expires_in_secs: self.access_ttl_secs,
        })
    }

    fn verify(&self, token: &str, expected_kind: TokenKind) -> DomainResult<TokenClaims> {
        let (payload_b64, sig_b64) = token
            .split_once('.')
            .ok_or_else(|| DomainError::Unauthorized("令牌格式无效".to_string()))?;
        let sig = URL_SAFE_NO_PAD
            .decode(sig_b64)
            .map_err(|_| DomainError::Unauthorized("令牌签名无效".to_string()))?;
        let mut mac = HmacSha256::new_from_slice(&self.secret)
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        mac.update(payload_b64.as_bytes());
        let expected_sig = mac.finalize().into_bytes();
        if !constant_time_eq(&sig, &expected_sig) {
            return Err(DomainError::Unauthorized("令牌签名校验失败".to_string()));
        }
        let raw = URL_SAFE_NO_PAD
            .decode(payload_b64)
            .map_err(|_| DomainError::Unauthorized("令牌载荷无效".to_string()))?;
        let claims: TokenClaims = serde_json::from_slice(&raw)
            .map_err(|_| DomainError::Unauthorized("令牌解析失败".to_string()))?;
        if claims.kind != expected_kind {
            return Err(DomainError::Unauthorized("令牌类型不匹配".to_string()));
        }
        if claims.exp <= now_unix_secs() {
            return Err(DomainError::Unauthorized("令牌已过期".to_string()));
        }
        Ok(claims)
    }
}
