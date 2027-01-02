mod mac;
mod md5;
mod platform;

use std::sync::OnceLock;

pub use mac::normalize_and_filter_macs;
pub use md5::md5_hex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineFingerprint {
    pub os_tag: &'static str,
    pub os_version: String,
    pub cpu_id: String,
    pub mac_id: String,
    pub bios_id: String,
    pub machine_guid: String,
}

/// Computes `SN-{OS}-{MD5(OS_VERSION + CPU_ID + MAC_ID + BIOS_ID + MACHINE_GUID)}`.
pub fn compute_machine_id(fp: &MachineFingerprint) -> String {
    let payload = format!(
        "OS={}|OS_VERSION={}|CPU_ID={}|MAC_ID={}|BIOS_ID={}|MACHINE_GUID={}",
        fp.os_tag,
        fp.os_version.trim(),
        fp.cpu_id.trim(),
        fp.mac_id.trim(),
        fp.bios_id.trim(),
        fp.machine_guid.trim()
    );
    format!("SN-{}-{}", fp.os_tag, md5_hex(payload.as_bytes()))
}

#[cfg(all(
    any(target_os = "windows", target_os = "linux"),
    any(target_arch = "x86", target_arch = "x86_64")
))]
pub(crate) fn read_x86_cpuid_signature() -> String {
    #[cfg(target_arch = "x86_64")]
    let res = std::arch::x86_64::__cpuid(1);
    #[cfg(target_arch = "x86")]
    let res = std::arch::x86::__cpuid(1);
    format!("{:08X}{:08X}", res.edx, res.eax)
}

/// Collects hardware and OS identifiers for the current machine.
pub fn collect_fingerprint() -> MachineFingerprint {
    platform::collect()
}

/// Returns the cached machine ID for the current process.
pub fn get_machine_id() -> String {
    static MACHINE_ID: OnceLock<String> = OnceLock::new();
    MACHINE_ID
        .get_or_init(|| compute_machine_id(&collect_fingerprint()))
        .clone()
}

/// Returns a human-readable host/device name for binding records.
pub fn get_device_name() -> String {
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok(name) = std::env::var("HOSTNAME") {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    #[cfg(unix)]
    if let Ok(raw) = std::fs::read_to_string("/etc/hostname") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    #[cfg(target_os = "windows")]
    if let Ok(out) = std::process::Command::new("hostname").output() {
        if out.status.success() {
            let trimmed = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
    }
    "Unknown-Device".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_machine_id_formats_and_sensitivity() {
        let base = MachineFingerprint {
            os_tag: "WIN",
            os_version: "Windows 11|24H2|26100|1".to_string(),
            cpu_id: "GenuineIntel|i7-14700KF".to_string(),
            mac_id: "14:AC:60:F9:F6:DF,74:56:3C:E1:B4:28".to_string(),
            bios_id: "F9|Z790".to_string(),
            machine_guid: "7fc63991-3bf9-4521-9ab6-7ccefbaf2ebd".to_string(),
        };
        let id = compute_machine_id(&base);
        assert!(id.starts_with("SN-WIN-"));
        let hex = id.strip_prefix("SN-WIN-").unwrap();
        assert_eq!(hex.len(), 32);
        assert!(hex
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));

        let mut mac_fp = base.clone();
        mac_fp.os_tag = "MAC";
        assert!(compute_machine_id(&mac_fp).starts_with("SN-MAC-"));

        let mut lin_fp = base.clone();
        lin_fp.os_tag = "LIN";
        assert!(compute_machine_id(&lin_fp).starts_with("SN-LIN-"));

        let mut diff_os = base.clone();
        diff_os.os_version.push('x');
        assert_ne!(id, compute_machine_id(&diff_os));

        let mut diff_cpu = base.clone();
        diff_cpu.cpu_id.push('x');
        assert_ne!(id, compute_machine_id(&diff_cpu));

        let mut diff_mac = base.clone();
        diff_mac.mac_id.push('x');
        assert_ne!(id, compute_machine_id(&diff_mac));

        let mut diff_bios = base.clone();
        diff_bios.bios_id.push('x');
        assert_ne!(id, compute_machine_id(&diff_bios));

        let mut diff_guid = base;
        diff_guid.machine_guid.push('x');
        assert_ne!(id, compute_machine_id(&diff_guid));
    }

    #[test]
    fn host_machine_id_is_valid_and_deterministic() {
        let id1 = get_machine_id();
        let id2 = get_machine_id();
        assert_eq!(id1, id2);
        let expected_prefix = if cfg!(target_os = "windows") {
            "SN-WIN-"
        } else if cfg!(target_os = "macos") {
            "SN-MAC-"
        } else if cfg!(target_os = "linux") {
            "SN-LIN-"
        } else {
            "SN-UNK-"
        };
        assert!(id1.starts_with(expected_prefix), "got {id1}");
        let hex = id1.strip_prefix(expected_prefix).unwrap();
        assert_eq!(hex.len(), 32);
        assert!(hex
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));
    }
}
