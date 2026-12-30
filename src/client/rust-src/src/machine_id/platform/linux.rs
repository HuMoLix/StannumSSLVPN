use std::fs;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
use crate::machine_id::read_x86_cpuid_signature;
use crate::machine_id::{normalize_and_filter_macs, MachineFingerprint};

fn read_trim(path: &str) -> String {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn collect_os_version() -> String {
    let os_release = read_trim("/etc/os-release");
    let mut pretty = String::new();
    let mut ver_id = String::new();
    for line in os_release.lines() {
        if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
            pretty = v.trim_matches('"').to_string();
        } else if let Some(v) = line.strip_prefix("VERSION_ID=") {
            ver_id = v.trim_matches('"').to_string();
        }
    }
    format!(
        "{pretty}|{ver_id}|{}",
        read_trim("/proc/sys/kernel/osrelease")
    )
}

fn collect_cpu_id() -> String {
    let raw = read_trim("/proc/cpuinfo");
    let mut parts = Vec::new();
    let keys = [
        "vendor_id",
        "cpu family",
        "model",
        "stepping",
        "model name",
        "Hardware",
        "Serial",
    ];
    for key in keys {
        for line in raw.lines() {
            if let Some((lhs, rhs)) = line.split_once(':') {
                if lhs.trim() == key {
                    parts.push(rhs.trim().to_string());
                    break;
                }
            }
        }
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    parts.push(read_x86_cpuid_signature());
    parts.join("|")
}

fn collect_bios_id() -> String {
    [
        "/sys/class/dmi/id/bios_vendor",
        "/sys/class/dmi/id/bios_version",
        "/sys/class/dmi/id/bios_date",
        "/sys/class/dmi/id/board_vendor",
        "/sys/class/dmi/id/board_name",
        "/sys/class/dmi/id/board_serial",
        "/sys/class/dmi/id/product_uuid",
    ]
    .into_iter()
    .map(read_trim)
    .collect::<Vec<_>>()
    .join("|")
}

fn collect_macs() -> String {
    let Ok(entries) = fs::read_dir("/sys/class/net") else {
        return String::new();
    };
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "lo" {
            continue;
        }
        let path = entry.path();
        if let Ok(resolved) = fs::canonicalize(&path) {
            if resolved.to_string_lossy().contains("/virtual/") {
                continue;
            }
        }
        let addr = read_trim(&path.join("address").to_string_lossy());
        if !addr.is_empty() {
            candidates.push(addr);
        }
    }
    normalize_and_filter_macs(&candidates)
}

pub fn collect() -> MachineFingerprint {
    let mut machine_guid = read_trim("/etc/machine-id");
    if machine_guid.is_empty() {
        machine_guid = read_trim("/var/lib/dbus/machine-id");
    }
    MachineFingerprint {
        os_tag: "LIN",
        os_version: collect_os_version(),
        cpu_id: collect_cpu_id(),
        mac_id: collect_macs(),
        bios_id: collect_bios_id(),
        machine_guid,
    }
}
