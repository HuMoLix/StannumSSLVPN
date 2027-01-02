use std::fs;
use std::path::{Path, PathBuf};

const MAX_AVATAR_BYTES: usize = 5 * 1024 * 1024;
const ALLOWED_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp"];

fn mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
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

fn to_data_url(bytes: &[u8], ext: &str, err_msg: &str) -> Result<String, String> {
    let mime = mime_for_ext(ext).ok_or_else(|| err_msg.to_string())?;
    Ok(format!("data:{mime};base64,{}", base64_encode(bytes)))
}

fn remove_old_avatars(config_dir: &Path) {
    for ext in ALLOWED_EXTS {
        let candidate = config_dir.join(format!("avatar.{ext}"));
        if candidate.exists() {
            let _ = fs::remove_file(candidate);
        }
    }
}

pub fn load_saved_avatar(config_dir: &Path) -> Option<String> {
    for ext in ALLOWED_EXTS {
        let path = config_dir.join(format!("avatar.{ext}"));
        if path.is_file() {
            if let Ok(bytes) = fs::read(&path) {
                if !bytes.is_empty() && bytes.len() <= MAX_AVATAR_BYTES {
                    if let Ok(url) = to_data_url(&bytes, ext, "unsupported image format") {
                        return Some(url);
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn open_native_file_dialog(hwnd_owner: isize, filter_str: &str, title_str: &str) -> Option<PathBuf> {
    use std::ffi::c_void;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[cfg(target_arch = "x86_64")]
    const _: () = assert!(std::mem::size_of::<OpenFileNameW>() == 152);

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    const OFN_READONLY_HIDE: u32 = 0x0000_0004;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    let filter: Vec<u16> = filter_str.encode_utf16().collect();
    let title: Vec<u16> = title_str.encode_utf16().collect();
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner,
        h_instance: 0,
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_READONLY_HIDE,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };

    // SAFETY: All pointers reference live UTF-16 buffers on this stack frame for the duration of the call.
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }

    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(OsString::from_wide(&file_buf[..len])))
}

pub fn pick_and_save_avatar(
    config_dir: PathBuf,
    hwnd_owner: isize,
    locale: crate::i18n::AppLocale,
) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let Some(path) = open_native_file_dialog(
            hwnd_owner,
            locale.avatar_dialog_filter(),
            locale.avatar_dialog_title(),
        ) else {
            return Ok(None);
        };

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| ALLOWED_EXTS.contains(&e.as_str()))
            .ok_or_else(|| locale.err_unsupported_image().to_string())?;

        let meta = fs::metadata(&path).map_err(|e| locale.err_avatar_read_meta(&e))?;
        if meta.len() as usize > MAX_AVATAR_BYTES {
            return Err(locale.err_avatar_too_large().to_string());
        }

        let bytes = fs::read(&path).map_err(|e| locale.err_avatar_read(&e))?;
        if bytes.is_empty() {
            return Err(locale.err_avatar_empty().to_string());
        }

        fs::create_dir_all(&config_dir).map_err(|e| locale.err_avatar_save(&e))?;
        remove_old_avatars(&config_dir);
        let dest = config_dir.join(format!("avatar.{ext}"));
        fs::write(&dest, &bytes).map_err(|e| locale.err_avatar_save(&e))?;

        to_data_url(&bytes, &ext, locale.err_unsupported_image()).map(Some)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (config_dir, hwnd_owner);
        Err(locale.err_file_dialog_unsupported().to_string())
    }
}

pub fn pick_executable_name(
    hwnd_owner: isize,
    locale: crate::i18n::AppLocale,
) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let Some(path) = open_native_file_dialog(
            hwnd_owner,
            locale.exe_dialog_filter(),
            locale.exe_dialog_title(),
        ) else {
            return Ok(None);
        };

        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| path.display().to_string());
        Ok(Some(name))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hwnd_owner;
        Err(locale.err_file_dialog_unsupported().to_string())
    }
}
