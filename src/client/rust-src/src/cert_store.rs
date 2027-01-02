use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stannum_protocol::{
    cert_sha256, encode_hex, normalize_server_address, open_cert_blob, seal_cert_blob,
    InspectedServerCert,
};

use crate::models::TrustedServerCert;
use crate::utils::now_unix_secs;

const INDEX_FILE_NAME: &str = "index.sidx";
const INDEX_AAD_SCOPE: &str = "stannum-cert-index-v1";
#[cfg(target_os = "windows")]
const WIN_WRAP_MAGIC: &[u8; 4] = b"SNW1";
#[cfg(not(target_os = "windows"))]
const VAULT_KEY_FILE: &str = ".vault.key";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StoredServerCert {
    pub server: String,
    pub server_name: String,
    pub subject: String,
    pub issuer: String,
    pub not_before: String,
    pub not_after: String,
    pub sans: Vec<String>,
    pub cert_sha256: String,
    pub spki_sha256: String,
    pub fingerprint_display: String,
    pub leaf_cert_der: Vec<u8>,
    pub chain_pem: String,
    pub trusted_at_unix: u64,
}

impl StoredServerCert {
    pub fn from_inspected(cert: InspectedServerCert) -> Self {
        Self {
            server: normalize_server_address(&cert.server),
            server_name: cert.server_name,
            subject: cert.subject,
            issuer: cert.issuer,
            not_before: cert.not_before,
            not_after: cert.not_after,
            sans: cert.sans,
            cert_sha256: cert.cert_sha256,
            spki_sha256: cert.spki_sha256,
            fingerprint_display: cert.fingerprint_display,
            leaf_cert_der: cert.leaf_cert_der,
            chain_pem: cert.chain_pem,
            trusted_at_unix: now_unix_secs(),
        }
    }

    pub fn to_summary(&self) -> TrustedServerCert {
        TrustedServerCert {
            server: self.server.clone(),
            server_name: self.server_name.clone(),
            subject: self.subject.clone(),
            issuer: self.issuer.clone(),
            not_before: self.not_before.clone(),
            not_after: self.not_after.clone(),
            cert_sha256: self.cert_sha256.clone(),
            spki_sha256: self.spki_sha256.clone(),
            fingerprint_display: self.fingerprint_display.clone(),
            trusted_at_unix: self.trusted_at_unix,
        }
    }
}

pub fn cert_file_path(certs_dir: &Path, server: &str) -> PathBuf {
    let canonical = normalize_server_address(server);
    let hash = encode_hex(&cert_sha256(canonical.as_bytes()));
    certs_dir.join(format!("{}.scert", &hash[..24]))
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
            return Err("invalid certificate payload length".to_string());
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
        // SAFETY: data_in and entropy_blob point to valid live slices; data_out is freed via LocalFree.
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
            return Err("invalid encrypted certificate length".to_string());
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
        // SAFETY: data_in and entropy_blob point to valid live slices; data_out is freed via LocalFree.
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
fn derive_aead_key(_certs_dir: &Path, machine_id: &str) -> Result<[u8; 32], String> {
    let mut material = Vec::with_capacity(22 + machine_id.len());
    material.extend_from_slice(b"stannum-cert-aead-v1:");
    material.extend_from_slice(machine_id.as_bytes());
    Ok(cert_sha256(&material))
}

#[cfg(not(target_os = "windows"))]
fn load_or_create_vault_key(certs_dir: &Path) -> Result<[u8; 32], String> {
    fs::create_dir_all(certs_dir).map_err(|e| format!("无法创建 certs 目录：{e}"))?;
    let key_path = certs_dir.join(VAULT_KEY_FILE);
    if key_path.exists() {
        let bytes = fs::read(&key_path).map_err(|e| format!("读取 certs 密钥失败：{e}"))?;
        let key: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "certs 密钥文件已损坏".to_string())?;
        return Ok(key);
    }
    let key = stannum_protocol::random_nonce();
    fs::write(&key_path, key).map_err(|e| format!("写入 certs 密钥失败：{e}"))?;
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
fn derive_aead_key(certs_dir: &Path, machine_id: &str) -> Result<[u8; 32], String> {
    let vault_key = load_or_create_vault_key(certs_dir)?;
    let mut material = Vec::with_capacity(22 + 32 + 1 + machine_id.len());
    material.extend_from_slice(b"stannum-cert-aead-v1:");
    material.extend_from_slice(&vault_key);
    material.push(b':');
    material.extend_from_slice(machine_id.as_bytes());
    Ok(cert_sha256(&material))
}

fn seal_scoped(
    certs_dir: &Path,
    machine_id: &str,
    aad_scope: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let key = derive_aead_key(certs_dir, machine_id)?;
    let aead_blob = seal_cert_blob(&key, aad_scope, plaintext)
        .map_err(|e| format!("加密服务器证书失败：{e}"))?;

    #[cfg(target_os = "windows")]
    {
        let mut entropy = Vec::with_capacity(21 + aad_scope.len());
        entropy.extend_from_slice(b"stannum-dpapi-cert-v1:");
        entropy.extend_from_slice(aad_scope.as_bytes());
        let wrapped = win_dpapi::encrypt(&aead_blob, &entropy)?;
        let mut out = Vec::with_capacity(WIN_WRAP_MAGIC.len() + wrapped.len());
        out.extend_from_slice(WIN_WRAP_MAGIC);
        out.extend_from_slice(&wrapped);
        Ok(out)
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(aead_blob)
    }
}

fn open_scoped(
    certs_dir: &Path,
    machine_id: &str,
    aad_scope: &str,
    ciphertext: &[u8],
) -> Result<Vec<u8>, String> {
    let tamper_msg = "本地 certs 目录中的服务器加密证书已损坏或被篡改，已拒绝信任";

    #[cfg(target_os = "windows")]
    let aead_blob = {
        if ciphertext.len() <= WIN_WRAP_MAGIC.len() || &ciphertext[..4] != WIN_WRAP_MAGIC {
            return Err(tamper_msg.to_string());
        }
        let mut entropy = Vec::with_capacity(21 + aad_scope.len());
        entropy.extend_from_slice(b"stannum-dpapi-cert-v1:");
        entropy.extend_from_slice(aad_scope.as_bytes());
        win_dpapi::decrypt(&ciphertext[4..], &entropy).map_err(|_| tamper_msg.to_string())?
    };

    #[cfg(not(target_os = "windows"))]
    let aead_blob = ciphertext.to_vec();

    let key = derive_aead_key(certs_dir, machine_id).map_err(|_| tamper_msg.to_string())?;
    open_cert_blob(&key, aad_scope, &aead_blob).map_err(|_| tamper_msg.to_string())
}

fn load_index(certs_dir: &Path, machine_id: &str) -> Result<Vec<String>, String> {
    let path = certs_dir.join(INDEX_FILE_NAME);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read(&path).map_err(|e| format!("读取 certs 索引失败：{e}"))?;
    let plain = open_scoped(certs_dir, machine_id, INDEX_AAD_SCOPE, &raw)?;
    let list: Vec<String> = serde_json::from_slice(&plain)
        .map_err(|_| "本地 certs 目录中的索引已损坏或被篡改，已拒绝加载".to_string())?;
    Ok(list)
}

fn save_index(certs_dir: &Path, machine_id: &str, servers: &[String]) -> Result<(), String> {
    fs::create_dir_all(certs_dir).map_err(|e| format!("无法创建 certs 目录：{e}"))?;
    let plain = serde_json::to_vec(servers).map_err(|e| format!("序列化 certs 索引失败：{e}"))?;
    let sealed = seal_scoped(certs_dir, machine_id, INDEX_AAD_SCOPE, &plain)?;
    fs::write(certs_dir.join(INDEX_FILE_NAME), sealed)
        .map_err(|e| format!("写入 certs 索引失败：{e}"))
}

/// Encrypts and persists a user-confirmed server certificate under `certs_dir`.
pub fn save_trusted_cert(
    certs_dir: &Path,
    machine_id: &str,
    cert: &StoredServerCert,
) -> Result<PathBuf, String> {
    fs::create_dir_all(certs_dir).map_err(|e| format!("无法创建 certs 目录：{e}"))?;
    let canonical = normalize_server_address(&cert.server);
    let mut normalized = cert.clone();
    normalized.server = canonical.clone();

    let plain =
        serde_json::to_vec(&normalized).map_err(|e| format!("序列化服务器证书失败：{e}"))?;
    let sealed = seal_scoped(certs_dir, machine_id, &canonical, &plain)?;
    let path = cert_file_path(certs_dir, &canonical);
    fs::write(&path, sealed).map_err(|e| format!("保存加密证书失败：{e}"))?;

    let mut index = load_index(certs_dir, machine_id).unwrap_or_default();
    index.retain(|s| normalize_server_address(s) != canonical);
    index.insert(0, canonical);
    save_index(certs_dir, machine_id, &index)?;
    Ok(path)
}

/// Loads and authenticates the encrypted certificate for `server`.
/// Returns `Ok(None)` ONLY when the file does not exist; returns `Err(...)` on ANY tamper/corruption.
pub fn load_trusted_cert(
    certs_dir: &Path,
    machine_id: &str,
    server: &str,
) -> Result<Option<StoredServerCert>, String> {
    let canonical = normalize_server_address(server);
    let path = cert_file_path(certs_dir, &canonical);
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read(&path)
        .map_err(|_| "本地 certs 目录中的服务器加密证书无法读取，已拒绝信任".to_string())?;
    let plain = open_scoped(certs_dir, machine_id, &canonical, &raw)?;
    let parsed: StoredServerCert = serde_json::from_slice(&plain)
        .map_err(|_| "本地 certs 目录中的服务器加密证书已损坏或被篡改，已拒绝信任".to_string())?;
    if normalize_server_address(&parsed.server) != canonical {
        return Err("本地 certs 目录中的服务器加密证书地址不匹配（疑似被替换），已拒绝信任".to_string());
    }
    Ok(Some(parsed))
}

/// Lists summaries of all trusted encrypted certificates recorded in `certs/index.sidx`.
pub fn list_trusted_certs(certs_dir: &Path, machine_id: &str) -> Result<Vec<TrustedServerCert>, String> {
    let index = load_index(certs_dir, machine_id)?;
    let mut out = Vec::with_capacity(index.len());
    for server in index {
        if let Some(cert) = load_trusted_cert(certs_dir, machine_id, &server)? {
            out.push(cert.to_summary());
        }
    }
    Ok(out)
}

/// Removes the encrypted certificate file and index entry for `server`.
pub fn remove_trusted_cert(certs_dir: &Path, machine_id: &str, server: &str) -> Result<bool, String> {
    let canonical = normalize_server_address(server);
    let path = cert_file_path(certs_dir, &canonical);
    let removed = if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("删除本地加密证书失败：{e}"))?;
        true
    } else {
        false
    };
    if certs_dir.join(INDEX_FILE_NAME).exists() {
        let mut index = load_index(certs_dir, machine_id).unwrap_or_default();
        let before = index.len();
        index.retain(|s| normalize_server_address(s) != canonical);
        if index.len() != before {
            save_index(certs_dir, machine_id, &index)?;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_cert_round_trip_hides_plaintext_and_rejects_tamper_and_server_swap() {
        let root = std::env::temp_dir().join(format!(
            "stannum-cert-store-test-{}",
            stannum_protocol::now_unix_ms()
        ));
        let certs_dir = root.join("certs");
        let machine_id = "SN-TEST-MACHINE-001";

        let cert_a = StoredServerCert {
            server: "192.168.233.10:4433".to_string(),
            server_name: "gw-a".to_string(),
            subject: "CN=gw-a".to_string(),
            issuer: "CN=Stannum Private Root CA".to_string(),
            not_before: "2027-01-01 00:00:00 UTC".to_string(),
            not_after: "2028-01-01 00:00:00 UTC".to_string(),
            sans: vec!["192.168.233.10".to_string()],
            cert_sha256: "AA".repeat(32),
            spki_sha256: "BB".repeat(32),
            fingerprint_display: "BBBB-BBBB-BBBB-BBBB".to_string(),
            leaf_cert_der: vec![0x30, 0x82, 0x01, 0x00],
            chain_pem: "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n".to_string(),
            trusted_at_unix: 1_800_000_000,
        };

        let path_a = save_trusted_cert(&certs_dir, machine_id, &cert_a).unwrap();
        assert!(path_a.exists());
        assert!(certs_dir.join(INDEX_FILE_NAME).exists());

        // Raw encrypted files must NOT leak PEM header, server address, or SPKI hex.
        let raw_a = fs::read(&path_a).unwrap();
        let lossy_a = String::from_utf8_lossy(&raw_a);
        assert!(!lossy_a.contains("BEGIN CERTIFICATE"));
        assert!(!lossy_a.contains("192.168.233.10"));
        assert!(!lossy_a.contains(&"BB".repeat(32)));

        let raw_idx = fs::read(certs_dir.join(INDEX_FILE_NAME)).unwrap();
        let lossy_idx = String::from_utf8_lossy(&raw_idx);
        assert!(!lossy_idx.contains("192.168.233.10"));

        // Round-trip & listing succeed.
        let loaded = load_trusted_cert(&certs_dir, machine_id, "192.168.233.10:4433")
            .unwrap()
            .expect("cert should load");
        assert_eq!(loaded, cert_a);
        let list = list_trusted_certs(&certs_dir, machine_id).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].fingerprint_display, "BBBB-BBBB-BBBB-BBBB");

        // Missing server returns Ok(None).
        assert!(load_trusted_cert(&certs_dir, machine_id, "10.0.0.99:4433")
            .unwrap()
            .is_none());

        // Copying Server A's valid ciphertext to Server B's path MUST be rejected.
        let path_b = cert_file_path(&certs_dir, "10.0.0.2:4433");
        fs::copy(&path_a, &path_b).unwrap();
        assert!(load_trusted_cert(&certs_dir, machine_id, "10.0.0.2:4433").is_err());
        let _ = fs::remove_file(&path_b);

        // Single-bit flip in Server A's ciphertext MUST be rejected.
        let mut flipped = raw_a.clone();
        let mid = flipped.len() / 2;
        flipped[mid] ^= 0x01;
        fs::write(&path_a, &flipped).unwrap();
        assert!(load_trusted_cert(&certs_dir, machine_id, "192.168.233.10:4433").is_err());

        // Restore and remove cleanly.
        fs::write(&path_a, &raw_a).unwrap();
        assert!(remove_trusted_cert(&certs_dir, machine_id, "192.168.233.10:4433").unwrap());
        assert!(!path_a.exists());
        assert!(list_trusted_certs(&certs_dir, machine_id).unwrap().is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
