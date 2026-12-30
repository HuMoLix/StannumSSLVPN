use std::process::Command;

use crate::machine_id::{normalize_and_filter_macs, MachineFingerprint};

fn run_stdout(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn extract_ioreg_value(raw: &str, key: &str) -> String {
    for line in raw.lines() {
        if line.contains(key) {
            if let Some((_, rhs)) = line.split_once('=') {
                return rhs.trim().trim_matches('"').to_string();
            }
        }
    }
    String::new()
}

pub fn collect() -> MachineFingerprint {
    let os_version = format!(
        "{}|{}",
        run_stdout("sw_vers", &["-productVersion"]),
        run_stdout("sw_vers", &["-buildVersion"])
    );
    let cpu_id = format!(
        "{}|{}",
        run_stdout("sysctl", &["-n", "machdep.cpu.brand_string"]),
        run_stdout("sysctl", &["-n", "hw.model"])
    );
    let ioreg = run_stdout("ioreg", &["-rd1", "-c", "IOPlatformExpertDevice"]);
    let bios_id = extract_ioreg_value(&ioreg, "IOPlatformSerialNumber");
    let machine_guid = extract_ioreg_value(&ioreg, "IOPlatformUUID");

    let ifcfg = run_stdout("ifconfig", &[]);
    let mut mac_candidates = Vec::new();
    for line in ifcfg.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("ether ") {
            if let Some(tok) = rest.split_whitespace().next() {
                mac_candidates.push(tok.to_string());
            }
        }
    }

    MachineFingerprint {
        os_tag: "MAC",
        os_version,
        cpu_id,
        mac_id: normalize_and_filter_macs(&mac_candidates),
        bios_id,
        machine_guid,
    }
}
