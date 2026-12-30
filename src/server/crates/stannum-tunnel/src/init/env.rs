use serde::{Deserialize, Serialize};

use super::firewall::{firewall_check, FirewallCheckReport};
use super::platform::{OsFamily, PlatformInfo};
use super::sysctl::{sysctl_check, SysctlCheckReport};
use super::{CheckItem, CheckStatus, InitOptions};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvCheckReport {
    pub overall: CheckStatus,
    pub privileged: Option<bool>,
    pub tun_device_ready: Option<bool>,
    pub items: Vec<CheckItem>,
    pub firewall: FirewallCheckReport,
    pub sysctl: SysctlCheckReport,
}

/// Parses Linux `/proc/self/status` and returns `(is_root, has_cap_net_admin, has_cap_net_bind_service)`.
pub fn parse_linux_proc_status_privileges(content: &str) -> (bool, bool, bool) {
    let mut is_root = false;
    let mut cap_net_admin = false;
    let mut cap_net_bind = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Uid:") {
            let mut cols = rest.split_whitespace();
            let _real = cols.next();
            if let Some(effective) = cols.next() {
                if effective == "0" {
                    is_root = true;
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("CapEff:") {
            let hex = rest.trim();
            if let Ok(mask) = u64::from_str_radix(hex, 16) {
                cap_net_bind = (mask & (1u64 << 10)) != 0;
                cap_net_admin = (mask & (1u64 << 12)) != 0;
            }
        }
    }

    (is_root, cap_net_admin, cap_net_bind)
}

/// Checks Windows mandatory integrity label SIDs from `whoami.exe /groups`:
/// - `S-1-16-12288`: High Mandatory Level (elevated Administrator)
/// - `S-1-16-16384`: System Mandatory Level
pub fn parse_windows_whoami_elevated(output: &str) -> bool {
    output.contains("S-1-16-12288") || output.contains("S-1-16-16384")
}

#[cfg(target_os = "linux")]
fn check_privileges(_opts: &InitOptions) -> (Option<bool>, String, Option<String>) {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return (
            None,
            "Unable to read /proc/self/status to inspect privileges".to_string(),
            None,
        );
    };
    let (is_root, cap_net_admin, cap_net_bind) = parse_linux_proc_status_privileges(&status);
    let priv_ok = is_root || cap_net_admin;
    let msg = format!(
        "Linux privileges: root={is_root}, CAP_NET_ADMIN={cap_net_admin}, CAP_NET_BIND_SERVICE={cap_net_bind}"
    );
    let fix = if priv_ok {
        None
    } else {
        Some(
            "Run as root or grant capabilities: sudo setcap cap_net_admin,cap_net_bind_service+eip $(which stannum-api)"
                .to_string(),
        )
    };
    (Some(priv_ok), msg, fix)
}

#[cfg(target_os = "windows")]
fn check_privileges(_opts: &InitOptions) -> (Option<bool>, String, Option<String>) {
    use super::run_cmd;

    let Some(out) = run_cmd("whoami.exe", &["/groups"]) else {
        return (
            None,
            "Unable to run whoami.exe /groups to inspect elevation".to_string(),
            None,
        );
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let elevated = parse_windows_whoami_elevated(&text);
    let msg = if elevated {
        "Windows process is running elevated (Administrator/System)".to_string()
    } else {
        "Windows process is NOT elevated (Administrator required for Wintun, routing, and firewall changes)".to_string()
    };
    let fix = if elevated {
        None
    } else {
        Some("Restart stannum-api / stannum-tunnel from an elevated Administrator PowerShell or service.".to_string())
    };
    (Some(elevated), msg, fix)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn check_privileges(_opts: &InitOptions) -> (Option<bool>, String, Option<String>) {
    (
        None,
        "Privilege check skipped on this operating system".to_string(),
        None,
    )
}

#[cfg(target_os = "linux")]
fn check_tun_device() -> (Option<bool>, String, Option<String>) {
    let exists = std::path::Path::new("/dev/net/tun").exists();
    if exists {
        (
            Some(true),
            "/dev/net/tun is present".to_string(),
            None,
        )
    } else {
        (
            Some(false),
            "/dev/net/tun is missing (kernel tun module not loaded or container lacks device mapping)".to_string(),
            Some("sudo modprobe tun && ls -l /dev/net/tun".to_string()),
        )
    }
}

#[cfg(target_os = "windows")]
fn check_tun_device() -> (Option<bool>, String, Option<String>) {
    // Windows MSVC builds embed wintun.dll via tun-rs `wintun-embed`.
    (
        Some(true),
        "Windows Wintun driver is embedded in build (requires Administrator privilege to create adapter)".to_string(),
        None,
    )
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn check_tun_device() -> (Option<bool>, String, Option<String>) {
    (
        None,
        "TUN device check skipped on this operating system".to_string(),
        None,
    )
}

pub fn env_check_init(platform: &PlatformInfo, opts: &InitOptions) -> EnvCheckReport {
    let mut items = Vec::new();
    let mut overall = CheckStatus::Ok;

    // 1. Transport sanity
    if !opts.enable_quic && !opts.enable_tls_tcp {
        overall = overall.merge(CheckStatus::Error);
        items.push(CheckItem::new(
            "env",
            "transports",
            CheckStatus::Error,
            "Both enable_quic and enable_tls_tcp are disabled; server cannot accept any connections"
                .to_string(),
            Some("Enable at least one transport (enable_quic=true or enable_tls_tcp=true).".to_string()),
        ));
    } else {
        items.push(CheckItem::new(
            "env",
            "transports",
            CheckStatus::Ok,
            format!(
                "Transports: QUIC/UDP={}, TLS-TCP={}",
                opts.enable_quic, opts.enable_tls_tcp
            ),
            None,
        ));
    }

    // 2. Listen address sanity
    if opts.tun_enabled && opts.listen_addr.ip().is_loopback() {
        overall = overall.merge(CheckStatus::Warn);
        items.push(CheckItem::new(
            "env",
            "listen_addr",
            CheckStatus::Warn,
            format!(
                "tun_enabled=true but listen_addr={} is loopback; remote VPN clients cannot connect",
                opts.listen_addr
            ),
            Some("Bind listen_addr to 0.0.0.0:4433 or your LAN interface IP (e.g., 192.168.56.10:4433).".to_string()),
        ));
    } else {
        items.push(CheckItem::new(
            "env",
            "listen_addr",
            CheckStatus::Ok,
            format!("listen_addr={} (tun_enabled={})", opts.listen_addr, opts.tun_enabled),
            None,
        ));
    }

    // 3. Privilege check
    let (privileged, priv_msg, priv_fix) = check_privileges(opts);
    let priv_status = match privileged {
        Some(true) => CheckStatus::Ok,
        Some(false) => {
            if opts.tun_enabled {
                CheckStatus::Error
            } else if matches!(platform.os_family, OsFamily::Linux) && opts.listen_addr.port() < 1024
            {
                CheckStatus::Warn
            } else {
                CheckStatus::Warn
            }
        }
        None => CheckStatus::Skipped,
    };
    overall = overall.merge(priv_status);
    items.push(CheckItem::new(
        "env",
        "privileges",
        priv_status,
        priv_msg,
        priv_fix,
    ));

    // 4. TUN device readiness
    let (tun_device_ready, tun_msg, tun_fix) = check_tun_device();
    let tun_status = match tun_device_ready {
        Some(true) => CheckStatus::Ok,
        Some(false) => {
            if opts.tun_enabled {
                CheckStatus::Error
            } else {
                CheckStatus::Warn
            }
        }
        None => CheckStatus::Skipped,
    };
    overall = overall.merge(tun_status);
    items.push(CheckItem::new("env", "tun_device", tun_status, tun_msg, tun_fix));

    // 5. Sub-checks: firewall & sysctl / forwarding
    let firewall = firewall_check(platform, opts);
    let sysctl = sysctl_check(platform, opts);
    overall = overall.merge(firewall.overall).merge(sysctl.overall);

    EnvCheckReport {
        overall,
        privileged,
        tun_device_ready,
        items,
        firewall,
        sysctl,
    }
}
