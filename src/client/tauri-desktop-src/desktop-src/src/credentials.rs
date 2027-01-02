use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use stannum_core::models::LoginPrefs;
use zeroize::Zeroizing;

const CREDENTIALS_FILE: &str = "credentials.json";

#[derive(Debug, Serialize, Deserialize)]
struct PersistedCredentials {
    saved_server: String,
    saved_account: String,
    password_dpapi_b64: String,
    remember_password: bool,
    auto_login: bool,
    agreed_terms: bool,
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

fn decode_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() || clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    let mut i = 0;
    while i < clean.len() {
        let c0 = decode_val(clean[i])?;
        let c1 = decode_val(clean[i + 1])?;
        let pad2 = clean[i + 2] == b'=';
        let pad3 = clean[i + 3] == b'=';
        let c2 = if pad2 { 0 } else { decode_val(clean[i + 2])? };
        let c3 = if pad3 { 0 } else { decode_val(clean[i + 3])? };
        if pad2 && !pad3 {
            return None;
        }
        if (pad2 || pad3) && i + 4 != clean.len() {
            return None;
        }
        let triple = (c0 << 18) | (c1 << 12) | (c2 << 6) | c3;
        out.push(((triple >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((triple & 0xff) as u8);
        }
        i += 4;
    }
    Some(out)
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

    pub fn encrypt(plaintext: &[u8]) -> Result<Vec<u8>, String> {
        if plaintext.is_empty() || plaintext.len() > u32::MAX as usize {
            return Err("invalid credential length".to_string());
        }
        let data_in = DataBlob {
            cb_data: plaintext.len() as u32,
            pb_data: plaintext.as_ptr() as *mut u8,
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        // SAFETY: data_in points to valid live bytes; data_out is freed via LocalFree on success.
        let ok = unsafe {
            CryptProtectData(
                &data_in,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return Err("CryptProtectData failed".to_string());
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

    pub fn decrypt(ciphertext: &[u8]) -> Option<Vec<u8>> {
        if ciphertext.is_empty() || ciphertext.len() > u32::MAX as usize {
            return None;
        }
        let data_in = DataBlob {
            cb_data: ciphertext.len() as u32,
            pb_data: ciphertext.as_ptr() as *mut u8,
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        // SAFETY: data_in points to valid live bytes; data_out is freed via LocalFree on success.
        let ok = unsafe {
            CryptUnprotectData(
                &data_in,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return None;
        }
        // SAFETY: Windows guarantees pb_data..pb_data+cb_data is readable until LocalFree.
        let out = unsafe {
            let slice = std::slice::from_raw_parts(data_out.pb_data, data_out.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(data_out.pb_data as *mut c_void);
            vec
        };
        Some(out)
    }
}

pub fn clear_credentials(config_dir: &Path) {
    let path = config_dir.join(CREDENTIALS_FILE);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

pub fn save_or_clear(config_dir: &Path, prefs: &LoginPrefs) -> Result<(), String> {
    if !prefs.remember_password || prefs.saved_account.is_empty() || prefs.saved_password.is_empty()
    {
        clear_credentials(config_dir);
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        let encrypted = win_dpapi::encrypt(prefs.saved_password.as_bytes())?;
        let payload = PersistedCredentials {
            saved_server: prefs.saved_server.clone(),
            saved_account: prefs.saved_account.clone(),
            password_dpapi_b64: base64_encode(&encrypted),
            remember_password: true,
            auto_login: prefs.auto_login,
            agreed_terms: prefs.agreed_terms,
        };
        fs::create_dir_all(config_dir).map_err(|e| format!("create config dir failed: {e}"))?;
        let json =
            serde_json::to_string_pretty(&payload).map_err(|e| format!("serialize failed: {e}"))?;
        fs::write(config_dir.join(CREDENTIALS_FILE), json)
            .map_err(|e| format!("write credentials failed: {e}"))?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (config_dir, prefs);
        Ok(())
    }
}

pub fn load_into_prefs(config_dir: &Path, prefs: &mut LoginPrefs) -> bool {
    #[cfg(target_os = "windows")]
    {
        let path = config_dir.join(CREDENTIALS_FILE);
        let Ok(raw) = fs::read_to_string(path) else {
            return false;
        };
        let Ok(parsed) = serde_json::from_str::<PersistedCredentials>(&raw) else {
            return false;
        };
        if !parsed.remember_password {
            return false;
        }
        let Some(cipher) = base64_decode(&parsed.password_dpapi_b64) else {
            return false;
        };
        let Some(plain) = win_dpapi::decrypt(&cipher).map(Zeroizing::new) else {
            return false;
        };
        let Ok(password) = String::from_utf8(plain.to_vec()) else {
            return false;
        };
        if parsed.saved_account.is_empty() || password.is_empty() {
            return false;
        }
        prefs.saved_server = parsed.saved_server;
        prefs.saved_account = parsed.saved_account;
        prefs.saved_password = password;
        prefs.remember_password = true;
        prefs.auto_login = parsed.auto_login;
        prefs.agreed_terms = parsed.agreed_terms;
        true
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (config_dir, prefs);
        false
    }
}
