use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
use crate::machine_id::read_x86_cpuid_signature;
use crate::machine_id::{normalize_and_filter_macs, MachineFingerprint};

const HKEY_LOCAL_MACHINE: isize = -2_147_483_646; // 0x8000_0002
const RRF_RT_REG_SZ: u32 = 0x0000_0002;
const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
const RRF_RT_REG_MULTI_SZ: u32 = 0x0000_0020;
const RRF_SUBKEY_WOW6464KEY: u32 = 0x0001_0000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FIRMWARE_TABLE_RSMB: u32 = 0x5253_4d42;

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        hkey: isize,
        lp_sub_key: *const u16,
        lp_value: *const u16,
        dw_flags: u32,
        pdw_type: *mut u32,
        pv_data: *mut c_void,
        pcb_data: *mut u32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemFirmwareTable(
        firmware_table_provider_signature: u32,
        firmware_table_id: u32,
        p_firmware_table_buffer: *mut c_void,
        buffer_size: u32,
    ) -> u32;
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_read_string(subkey: &str, value_name: &str) -> Option<String> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_MULTI_SZ | RRF_SUBKEY_WOW6464KEY;
    let mut cb_data: u32 = 0;

    // SAFETY: wide pointers are NUL-terminated and live across the call; pv_data is null to query size.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            flags,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut cb_data,
        )
    };
    if status != 0 || cb_data == 0 {
        return None;
    }

    let word_count = ((cb_data as usize) + 1) / 2;
    let mut buf = vec![0u16; word_count];
    // SAFETY: buf holds at least cb_data bytes and stays live across the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            flags,
            ptr::null_mut(),
            buf.as_mut_ptr() as *mut c_void,
            &mut cb_data,
        )
    };
    if status != 0 {
        return None;
    }

    let valid_words = ((cb_data as usize) / 2).min(buf.len());
    let joined: Vec<String> = buf[..valid_words]
        .split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if joined.is_empty() {
        None
    } else {
        Some(joined.join(" "))
    }
}

fn reg_read_dword(subkey: &str, value_name: &str) -> Option<u32> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    let flags = RRF_RT_REG_DWORD | RRF_SUBKEY_WOW6464KEY;
    let mut val: u32 = 0;
    let mut cb_data: u32 = std::mem::size_of::<u32>() as u32;

    // SAFETY: val is a live 4-byte buffer matching cb_data.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            flags,
            ptr::null_mut(),
            (&mut val as *mut u32) as *mut c_void,
            &mut cb_data,
        )
    };
    if status == 0 {
        Some(val)
    } else {
        None
    }
}

fn hex_encode_slice(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02X}");
    }
    out
}

fn smbios_string(strings: &[String], index: Option<&u8>) -> String {
    match index.copied() {
        Some(i) if i > 0 => strings.get((i - 1) as usize).cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

fn collect_smbios_fields() -> (String, String) {
    // SAFETY: Passing null buffer and size 0 queries the required SMBIOS table length.
    let needed = unsafe { GetSystemFirmwareTable(FIRMWARE_TABLE_RSMB, 0, ptr::null_mut(), 0) };
    if needed < 8 || needed > 4 * 1024 * 1024 {
        return (String::new(), String::new());
    }
    let mut raw = vec![0u8; needed as usize];
    // SAFETY: raw is sized to the exact byte length requested by Windows.
    let written = unsafe {
        GetSystemFirmwareTable(
            FIRMWARE_TABLE_RSMB,
            0,
            raw.as_mut_ptr() as *mut c_void,
            needed,
        )
    };
    if written < 8 || (written as usize) > raw.len() {
        return (String::new(), String::new());
    }
    let raw = &raw[..written as usize];
    let length = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
    let end = raw.len().min(8usize.saturating_add(length));
    let table = &raw[8..end];

    let mut bios_parts = Vec::new();
    let mut cpu_parts = Vec::new();
    let mut pos = 0usize;

    while pos + 4 <= table.len() {
        let stype = table[pos];
        let slen = table[pos + 1] as usize;
        if slen < 4 || pos + slen > table.len() {
            break;
        }
        let formatted = &table[pos..pos + slen];

        let mut spos = pos + slen;
        let mut strings = Vec::new();
        let mut next_pos = table.len();
        while spos < table.len() {
            if table[spos] == 0 {
                if spos + 1 < table.len() && table[spos + 1] == 0 {
                    next_pos = spos + 2;
                    break;
                }
                if strings.is_empty() && spos == pos + slen {
                    // Empty string-set terminated by double zero
                    spos += 1;
                    continue;
                }
                spos += 1;
                continue;
            }
            let start = spos;
            while spos < table.len() && table[spos] != 0 {
                spos += 1;
            }
            let text = String::from_utf8_lossy(&table[start..spos])
                .trim()
                .to_string();
            strings.push(text);
            if spos + 1 < table.len() && table[spos] == 0 && table[spos + 1] == 0 {
                next_pos = spos + 2;
                break;
            }
            spos = spos.saturating_add(1);
        }

        match stype {
            0 => {
                let v = smbios_string(&strings, formatted.get(4));
                let ver = smbios_string(&strings, formatted.get(5));
                let date = smbios_string(&strings, formatted.get(8));
                if !v.is_empty() || !ver.is_empty() {
                    bios_parts.push(format!("T0:{v}|{ver}|{date}"));
                }
            }
            1 => {
                let serial = smbios_string(&strings, formatted.get(7));
                let uuid = formatted
                    .get(8..24)
                    .map(hex_encode_slice)
                    .unwrap_or_default();
                if !serial.is_empty() || !uuid.is_empty() {
                    bios_parts.push(format!("T1:{serial}|{uuid}"));
                }
            }
            2 => {
                let serial = smbios_string(&strings, formatted.get(7));
                if !serial.is_empty() {
                    bios_parts.push(format!("T2:{serial}"));
                }
            }
            4 => {
                if let Some(pid) = formatted.get(8..16) {
                    cpu_parts.push(hex_encode_slice(pid));
                }
            }
            127 => break,
            _ => {}
        }

        if next_pos <= pos {
            break;
        }
        pos = next_pos;
    }

    (bios_parts.join(";"), cpu_parts.join(","))
}

fn collect_macs() -> String {
    let Ok(out) = Command::new("getmac")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return String::new();
    };
    if !out.status.success() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut candidates = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let first_col = trimmed
            .split(',')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('"');
        if !first_col.is_empty() {
            candidates.push(first_col.to_string());
        }
    }
    normalize_and_filter_macs(&candidates)
}

pub fn collect() -> MachineFingerprint {
    let nt_key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let os_version = [
        reg_read_string(nt_key, "ProductName").unwrap_or_default(),
        reg_read_string(nt_key, "DisplayVersion").unwrap_or_default(),
        reg_read_string(nt_key, "CurrentBuildNumber").unwrap_or_default(),
        reg_read_dword(nt_key, "UBR")
            .map(|v| v.to_string())
            .unwrap_or_default(),
    ]
    .join("|");

    let machine_guid =
        reg_read_string(r"SOFTWARE\Microsoft\Cryptography", "MachineGuid").unwrap_or_default();

    let (smbios_bios, smbios_cpu) = collect_smbios_fields();

    let cpu_key = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let mut cpu_parts = vec![
        reg_read_string(cpu_key, "VendorIdentifier").unwrap_or_default(),
        reg_read_string(cpu_key, "Identifier").unwrap_or_default(),
        reg_read_string(cpu_key, "ProcessorNameString").unwrap_or_default(),
    ];
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    cpu_parts.push(read_x86_cpuid_signature());
    if !smbios_cpu.is_empty() {
        cpu_parts.push(smbios_cpu);
    }

    let bios_key = r"HARDWARE\DESCRIPTION\System\BIOS";
    let mut bios_parts = vec![
        reg_read_string(bios_key, "BIOSVendor").unwrap_or_default(),
        reg_read_string(bios_key, "BIOSVersion").unwrap_or_default(),
        reg_read_string(bios_key, "BIOSReleaseDate").unwrap_or_default(),
        reg_read_string(bios_key, "BaseBoardManufacturer").unwrap_or_default(),
        reg_read_string(bios_key, "BaseBoardProduct").unwrap_or_default(),
        reg_read_string(bios_key, "SystemManufacturer").unwrap_or_default(),
        reg_read_string(bios_key, "SystemProductName").unwrap_or_default(),
    ];
    if !smbios_bios.is_empty() {
        bios_parts.push(smbios_bios);
    }

    MachineFingerprint {
        os_tag: "WIN",
        os_version,
        cpu_id: cpu_parts.join("|"),
        mac_id: collect_macs(),
        bios_id: bios_parts.join("|"),
        machine_guid,
    }
}
