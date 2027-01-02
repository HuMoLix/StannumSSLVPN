use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stannum_protocol::{cert_sha256, decode_hex, open_cert_blob, seal_cert_blob};
use zeroize::Zeroize;

use crate::models::LicenseKeyRecord;

const SESSION_FILE_NAME: &str = "session.enc";
const LOGIN_META_FILE_NAME: &str = "login_prefs.json";
const SESSION_AAD_SCOPE: &str = "stannum-session-v1";
#[cfg(target_os = "windows")]
const WIN_WRAP_MAGIC: &[u8; 4] = b"SNS1";
#[cfg(not(target_os = "windows"))]
const VAULT_KEY_FILE: &str = ".session.key";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CachedProfileSnapshot {
    pub role: String,
    #[serde(default)]
    pub unlimited_access: bool,
    #[serde(default)]
    pub remaining_bytes: i128,
    #[serde(default)]
    pub speed_limit_mbs: Option<u32>,
    #[serde(default)]
    pub activated_at: String,
    #[serde(default)]
    pub license_key_masked: String,
    #[serde(default)]
    pub expires_at: String,
    #[serde(default)]
    pub days_remaining: i32,
    #[serde(default)]
    pub bound_device_count: u32,
    #[serde(default)]
    pub max_device_count: u32,
    #[serde(default)]
    pub unbind_quota: u32,
    #[serde(default)]
    pub unbind_remaining: u32,
    #[serde(default)]
    pub license_history: Vec<LicenseKeyRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedSession {
    pub server: String,
    pub username: String,
    pub access_token: String,
    pub refresh_token: String,
    pub pw_key_hex: String,
    pub remember_password: bool,
    pub auto_login: bool,
    #[serde(default)]
    pub cached_profile: Option<CachedProfileSnapshot>,
}

impl Drop for PersistedSession {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
        self.pw_key_hex.zeroize();
    }
}

impl PersistedSession {
    pub fn pw_key_bytes(&self) -> Option<[u8; 32]> {
        let bytes = decode_hex(&self.pw_key_hex)?;
        if bytes.len() != 32 {
            return None;
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        Some(out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PersistedLoginMeta {
    pub saved_server: String,
    pub saved_account: String,
    pub remember_password: bool,
    pub auto_login: bool,
    #[serde(default = "default_true")]
    pub agreed_terms: bool,
}

fn default_true() -> bool {
    true
}

pub fn session_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SESSION_FILE_NAME)
}

#[cfg(target_os = "windows")]
mod win_dpapi {
    use std::ffi::c_void;
    use std::ptr;

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[cfg(target_arch = "x86_64")]
    const _: () = assert!(std::mem::size_of::<DataBlob>() == 16);

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn encrypt(plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        if plaintext.is_empty() || plaintext.len() > u32::MAX as usize {
            return Err("invalid session payload length".to_string());
        }
        let data_in = DataBlob {
            cb_data: plaintext.len() as u32,
            pb_data: plaintext.as_ptr() as *mut u8,
        };
        let entropy_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_ptr() as *mut u8,
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        // SAFETY: data_in and entropy_blob point to live slices; data_out is freed via LocalFree.
        let ok = unsafe {
            CryptProtectData(
                &data_in,
                ptr::null(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return Err("DPAPI CryptProtectData failed".to_string());
        }
        // SAFETY: Windows guarantees pb_data..pb_data+cb_data is readable until LocalFree.
        let out = unsafe {
            let slice = std::slice::from_raw_parts(data_out.pb_data, data_out.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(data_out.pb_data as *mut c_void);
            vec
        };
        Ok(out)
    }

    pub fn decrypt(ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        if ciphertext.is_empty() || ciphertext.len() > u32::MAX as usize {
            return Err("invalid encrypted session length".to_string());
        }
        let data_in = DataBlob {
            cb_data: ciphertext.len() as u32,
            pb_data: ciphertext.as_ptr() as *mut u8,
        };
        let entropy_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_ptr() as *mut u8,
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        // SAFETY: data_in and entropy_blob point to live slices; data_out is freed via LocalFree.
        let ok = unsafe {
            CryptUnprotectData(
                &data_in,
                ptr::null_mut(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return Err("DPAPI CryptUnprotectData failed".to_string());
        }
        // SAFETY: Windows guarantees pb_data..pb_data+cb_data is readable until LocalFree.
        let out = unsafe {
            let slice = std::slice::from_raw_parts(data_out.pb_data, data_out.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(data_out.pb_data as *mut c_void);
            vec
        };
        Ok(out)
    }
}

#[cfg(target_os = "windows")]
fn derive_aead_key(_data_dir: &Path, machine_id: &str) -> Result<[u8; 32], String> {
    let mut material = Vec::with_capacity(24 + machine_id.len());
    material.extend_from_slice(b"stannum-session-aead-v1:");
    material.extend_from_slice(machine_id.as_bytes());
    Ok(cert_sha256(&material))
}

#[cfg(not(target_os = "windows"))]
fn load_or_create_vault_key(data_dir: &Path) -> Result<[u8; 32], String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("failed to create data dir: {e}"))?;
    let key_path = data_dir.join(VAULT_KEY_FILE);
    if key_path.exists() {
        let bytes = fs::read(&key_path).map_err(|e| format!("failed to read session key: {e}"))?;
        let key: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "corrupted session vault key".to_string())?;
        return Ok(key);
    }
    let key = stannum_protocol::random_nonce();
    fs::write(&key_path, key).map_err(|e| format!("failed to write session key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&key_path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o600);
            let _ = fs::set_permissions(&key_path, perms);
        }
    }
    Ok(key)
}

#[cfg(not(target_os = "windows"))]
fn derive_aead_key(data_dir: &Path, machine_id: &str) -> Result<[u8; 32], String> {
    let vault_key = load_or_create_vault_key(data_dir)?;
    let mut material = Vec::with_capacity(24 + 32 + 1 + machine_id.len());
    material.extend_from_slice(b"stannum-session-aead-v1:");
    material.extend_from_slice(&vault_key);
    material.push(b':');
    material.extend_from_slice(machine_id.as_bytes());
    Ok(cert_sha256(&material))
}

pub fn save_session(
    data_dir: &Path,
    machine_id: &str,
    session: &PersistedSession,
) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("failed to create data dir: {e}"))?;
    let mut plain =
        serde_json::to_vec(session).map_err(|e| format!("failed to serialize session: {e}"))?;
    let key = derive_aead_key(data_dir, machine_id)?;
    let aead_blob = seal_cert_blob(&key, SESSION_AAD_SCOPE, &plain)
        .map_err(|e| format!("failed to encrypt session: {e}"))?;
    plain.zeroize();

    #[cfg(target_os = "windows")]
    let out = {
        let mut entropy = Vec::with_capacity(24 + SESSION_AAD_SCOPE.len());
        entropy.extend_from_slice(b"stannum-dpapi-sess-v1:");
        entropy.extend_from_slice(SESSION_AAD_SCOPE.as_bytes());
        let wrapped = win_dpapi::encrypt(&aead_blob, &entropy)?;
        let mut buf = Vec::with_capacity(WIN_WRAP_MAGIC.len() + wrapped.len());
        buf.extend_from_slice(WIN_WRAP_MAGIC);
        buf.extend_from_slice(&wrapped);
        buf
    };

    #[cfg(not(target_os = "windows"))]
    let out = aead_blob;

    let path = session_file_path(data_dir);
    fs::write(&path, out).map_err(|e| format!("failed to write session file: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o600);
            let _ = fs::set_permissions(&path, perms);
        }
    }
    Ok(())
}

pub fn load_session(data_dir: &Path, machine_id: &str) -> Option<PersistedSession> {
    let path = session_file_path(data_dir);
    let raw = fs::read(&path).ok()?;

    #[cfg(target_os = "windows")]
    let aead_blob = {
        if raw.len() <= WIN_WRAP_MAGIC.len() || &raw[..4] != WIN_WRAP_MAGIC {
            return None;
        }
        let mut entropy = Vec::with_capacity(24 + SESSION_AAD_SCOPE.len());
        entropy.extend_from_slice(b"stannum-dpapi-sess-v1:");
        entropy.extend_from_slice(SESSION_AAD_SCOPE.as_bytes());
        win_dpapi::decrypt(&raw[4..], &entropy).ok()?
    };

    #[cfg(not(target_os = "windows"))]
    let aead_blob = raw;

    let key = derive_aead_key(data_dir, machine_id).ok()?;
    let mut plain = open_cert_blob(&key, SESSION_AAD_SCOPE, &aead_blob).ok()?;
    let parsed: Option<PersistedSession> = serde_json::from_slice(&plain).ok();
    plain.zeroize();
    let sess = parsed?;
    if sess.server.trim().is_empty()
        || sess.username.trim().is_empty()
        || sess.access_token.trim().is_empty()
        || sess.refresh_token.trim().is_empty()
        || sess.pw_key_bytes().is_none()
    {
        return None;
    }
    Some(sess)
}

pub fn clear_session(data_dir: &Path) {
    let path = session_file_path(data_dir);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

pub fn save_login_meta(data_dir: &Path, meta: &PersistedLoginMeta) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("failed to create data dir: {e}"))?;
    let json = serde_json::to_string_pretty(meta)
        .map_err(|e| format!("failed to serialize login_prefs: {e}"))?;
    fs::write(data_dir.join(LOGIN_META_FILE_NAME), json)
        .map_err(|e| format!("failed to write login_prefs: {e}"))
}

pub fn load_login_meta(data_dir: &Path) -> Option<PersistedLoginMeta> {
    let raw = fs::read_to_string(data_dir.join(LOGIN_META_FILE_NAME)).ok()?;
    serde_json::from_str::<PersistedLoginMeta>(&raw).ok()
}

pub fn clear_login_meta(data_dir: &Path) {
    let path = data_dir.join(LOGIN_META_FILE_NAME);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

fn b64url_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'-' | b'+' => Some(62),
        b'_' | b'/' => Some(63),
        _ => None,
    }
}

fn decode_base64_url_no_pad(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|&b| b != b'=' && !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity((clean.len() * 3) / 4);
    let mut i = 0;
    while i < clean.len() {
        let rem = clean.len() - i;
        if rem == 1 {
            return None;
        }
        let c0 = b64url_val(clean[i])?;
        let c1 = b64url_val(clean[i + 1])?;
        let c2 = if rem >= 3 { b64url_val(clean[i + 2])? } else { 0 };
        let c3 = if rem >= 4 { b64url_val(clean[i + 3])? } else { 0 };
        let triple = (c0 << 18) | (c1 << 12) | (c2 << 6) | c3;
        out.push(((triple >> 16) & 0xff) as u8);
        if rem >= 3 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if rem >= 4 {
            out.push((triple & 0xff) as u8);
        }
        i += 4;
    }
    Some(out)
}

/// Extracts the `exp` UNIX timestamp (seconds) from a signed `payload_b64.sig_b64` token.
/// Does NOT verify the signature (the server always verifies it); used only as a fast local
/// pre-check so expired refresh tokens skip unnecessary network waits.
pub fn extract_token_exp_unix(token: &str) -> Option<u64> {
    let (payload_b64, _) = token.split_once('.')?;
    let raw = decode_base64_url_no_pad(payload_b64)?;
    let val: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    val.get("exp")?.as_u64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use stannum_protocol::encode_hex;

    fn temp_dir(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "stannum-session-store-{label}-{}-{}",
            std::process::id(),
            stannum_protocol::now_unix_ms()
        ))
    }

    #[test]
    fn encrypted_session_round_trips_hides_plaintext_and_rejects_tamper() {
        let dir = temp_dir("rt");
        let mid = "SN-TEST-SESSION-001";
        let pw_hex = encode_hex(&[0xAB; 32]);
        let session = PersistedSession {
            server: "192.168.233.10:4433".to_string(),
            username: "alice_secret".to_string(),
            access_token: "acc.sig123".to_string(),
            refresh_token: "ref.sig456".to_string(),
            pw_key_hex: pw_hex.clone(),
            remember_password: true,
            auto_login: true,
            cached_profile: Some(CachedProfileSnapshot {
                role: "普通用户".to_string(),
                unlimited_access: false,
                remaining_bytes: 1024,
                speed_limit_mbs: Some(10),
                activated_at: "2027-01-01_00-00".to_string(),
                license_key_masked: "STN-****-1234".to_string(),
                expires_at: "2027-12-31 23:59".to_string(),
                days_remaining: 365,
                bound_device_count: 1,
                max_device_count: 1,
                unbind_quota: 1,
                unbind_remaining: 1,
                license_history: Vec::new(),
            }),
        };

        save_session(&dir, mid, &session).unwrap();
        let raw = fs::read(session_file_path(&dir)).unwrap();
        let lossy = String::from_utf8_lossy(&raw);
        assert!(!lossy.contains("alice_secret"));
        assert!(!lossy.contains("acc.sig123"));
        assert!(!lossy.contains("ref.sig456"));
        assert!(!lossy.contains(&pw_hex));

        let loaded = load_session(&dir, mid).expect("session should load");
        assert_eq!(loaded.username, "alice_secret");
        assert_eq!(loaded.access_token, "acc.sig123");
        assert_eq!(loaded.refresh_token, "ref.sig456");
        assert_eq!(loaded.pw_key_bytes(), Some([0xAB; 32]));
        assert!(loaded.auto_login);

        // Wrong machine_id must reject decryption.
        assert!(load_session(&dir, "SN-OTHER-DEVICE").is_none());

        // Single-bit flip must reject decryption.
        let mut flipped = raw.clone();
        let mid_idx = flipped.len() / 2;
        flipped[mid_idx] ^= 0x01;
        fs::write(session_file_path(&dir), &flipped).unwrap();
        assert!(load_session(&dir, mid).is_none());

        clear_session(&dir);
        assert!(!session_file_path(&dir).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_token_exp_unix_parses_valid_and_rejects_malformed() {
        // {"exp":1900000000} -> base64url without padding: eyJleHAiOjE5MDAwMDAwMDB9
        assert_eq!(
            extract_token_exp_unix("eyJleHAiOjE5MDAwMDAwMDB9.dummysig"),
            Some(1_900_000_000)
        );
        assert_eq!(extract_token_exp_unix("not-a-token"), None);
        assert_eq!(extract_token_exp_unix("!!!.sig"), None);
    }

    #[test]
    fn login_meta_round_trips_and_clears() {
        let dir = temp_dir("meta");
        let meta = PersistedLoginMeta {
            saved_server: "vpn.local:4433".to_string(),
            saved_account: "bob".to_string(),
            remember_password: true,
            auto_login: true,
            agreed_terms: true,
        };
        save_login_meta(&dir, &meta).unwrap();
        assert_eq!(load_login_meta(&dir), Some(meta));
        clear_login_meta(&dir);
        assert!(load_login_meta(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
