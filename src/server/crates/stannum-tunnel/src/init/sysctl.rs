use serde::{Deserialize, Serialize};

use super::firewall::ServiceState;
use super::platform::{LinuxDistroFamily, PlatformInfo};
use super::{CheckItem, CheckStatus, InitOptions};

const MIN_QUIC_BUF_BYTES: u64 = 2_500_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SysctlParamStatus {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_value: Option<String>,
    pub expected: String,
    pub status: CheckStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SysctlCheckReport {
    pub overall: CheckStatus,
    pub ip_forward_enabled: Option<bool>,
    pub params: Vec<SysctlParamStatus>,
    pub items: Vec<CheckItem>,
}

#[derive(Debug, Clone, Default)]
pub struct LinuxSysctlProbe {
    pub ip_forward: Option<String>,
    pub conf_all_forwarding: Option<String>,
    pub rmem_max: Option<String>,
    pub wmem_max: Option<String>,
    pub rp_filter: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WindowsSysctlProbe {
    pub ip_enable_router: Option<u32>,
    pub remote_access_state: ServiceState,
    pub winnat_state: ServiceState,
    pub shared_access_state: ServiceState,
}

fn linux_sysctl_remediation(platform: &PlatformInfo, key: &str, value: &str) -> String {
    let ubuntu_modern_note = if matches!(platform.distro_family, Some(LinuxDistroFamily::Ubuntu))
        && platform.major_version.unwrap_or(0) >= 24
    {
        " (note: Ubuntu 24.04+/26.04 deprecates /etc/sysctl.conf; use /etc/sysctl.d/)"
    } else {
        ""
    };
    format!(
        "sudo sysctl -w {key}={value}\necho \"{key}={value}\" | sudo tee /etc/sysctl.d/99-stannum-sslvpn.conf && sudo sysctl --system{ubuntu_modern_note}"
    )
}

pub fn evaluate_linux_sysctl(
    platform: &PlatformInfo,
    opts: &InitOptions,
    probe: LinuxSysctlProbe,
) -> SysctlCheckReport {
    let mut params = Vec::new();
    let mut items = Vec::new();
    let mut overall = CheckStatus::Ok;

    // 1. net.ipv4.ip_forward
    let ip_forward_val = probe.ip_forward.as_deref().map(str::trim);
    let ip_forward_enabled = match ip_forward_val {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    };
    let (fwd_status, fwd_msg, fwd_fix) = match ip_forward_enabled {
        Some(true) => (
            CheckStatus::Ok,
            "net.ipv4.ip_forward=1 (IPv4 packet forwarding enabled)".to_string(),
            None,
        ),
        Some(false) => {
            let st = if opts.tun_enabled {
                CheckStatus::Error
            } else {
                CheckStatus::Warn
            };
            (
                st,
                "net.ipv4.ip_forward=0 (IPv4 forwarding is disabled; VPN clients cannot route external traffic)"
                    .to_string(),
                Some(linux_sysctl_remediation(platform, "net.ipv4.ip_forward", "1")),
            )
        }
        None => (
            CheckStatus::Warn,
            "Unable to read net.ipv4.ip_forward".to_string(),
            Some(linux_sysctl_remediation(platform, "net.ipv4.ip_forward", "1")),
        ),
    };
    overall = overall.merge(fwd_status);
    params.push(SysctlParamStatus {
        key: "net.ipv4.ip_forward".to_string(),
        current_value: ip_forward_val.map(str::to_string),
        expected: "1".to_string(),
        status: fwd_status,
        remediation: fwd_fix.clone(),
    });
    items.push(CheckItem::new(
        "sysctl",
        "net.ipv4.ip_forward",
        fwd_status,
        fwd_msg,
        fwd_fix,
    ));

    // 2. net.ipv4.conf.all.forwarding
    if let Some(val) = probe.conf_all_forwarding.as_deref().map(str::trim) {
        let st = if val == "1" {
            CheckStatus::Ok
        } else if opts.tun_enabled {
            CheckStatus::Warn
        } else {
            CheckStatus::Ok
        };
        let fix = if st == CheckStatus::Warn {
            Some(linux_sysctl_remediation(
                platform,
                "net.ipv4.conf.all.forwarding",
                "1",
            ))
        } else {
            None
        };
        overall = overall.merge(st);
        params.push(SysctlParamStatus {
            key: "net.ipv4.conf.all.forwarding".to_string(),
            current_value: Some(val.to_string()),
            expected: "1".to_string(),
            status: st,
            remediation: fix.clone(),
        });
        items.push(CheckItem::new(
            "sysctl",
            "net.ipv4.conf.all.forwarding",
            st,
            format!("net.ipv4.conf.all.forwarding={val}"),
            fix,
        ));
    }

    // 3. QUIC UDP socket buffer sizes
    if opts.enable_quic {
        for (key, raw) in [
            ("net.core.rmem_max", probe.rmem_max.as_deref()),
            ("net.core.wmem_max", probe.wmem_max.as_deref()),
        ] {
            let trimmed = raw.map(str::trim);
            let parsed = trimmed.and_then(|s| s.parse::<u64>().ok());
            let (st, msg, fix) = match parsed {
                Some(v) if v >= MIN_QUIC_BUF_BYTES => (
                    CheckStatus::Ok,
                    format!("{key}={v} (sufficient for QUIC UDP bursts)"),
                    None,
                ),
                Some(v) => (
                    CheckStatus::Warn,
                    format!(
                        "{key}={v} (below recommended 2500000+ bytes for QUIC throughput)"
                    ),
                    Some(linux_sysctl_remediation(platform, key, "7500000")),
                ),
                None => (
                    CheckStatus::Ok,
                    format!("{key} unreadable (skipped)"),
                    None,
                ),
            };
            overall = overall.merge(st);
            params.push(SysctlParamStatus {
                key: key.to_string(),
                current_value: trimmed.map(str::to_string),
                expected: ">= 2500000 (recommended 7500000)".to_string(),
                status: st,
                remediation: fix.clone(),
            });
            items.push(CheckItem::new("sysctl", key, st, msg, fix));
        }
    }

    // 4. Reverse path filtering check for dual-NIC gateways
    if opts.tun_enabled {
        if let Some(val) = probe.rp_filter.as_deref().map(str::trim) {
            let (st, msg, fix) = if val == "1" {
                (
                    CheckStatus::Warn,
                    "net.ipv4.conf.all.rp_filter=1 (strict mode may drop asymmetric packets on dual-NIC VPN gateways)".to_string(),
                    Some(linux_sysctl_remediation(
                        platform,
                        "net.ipv4.conf.all.rp_filter",
                        "2",
                    )),
                )
            } else {
                (
                    CheckStatus::Ok,
                    format!("net.ipv4.conf.all.rp_filter={val}"),
                    None,
                )
            };
            overall = overall.merge(st);
            params.push(SysctlParamStatus {
                key: "net.ipv4.conf.all.rp_filter".to_string(),
                current_value: Some(val.to_string()),
                expected: "0 or 2".to_string(),
                status: st,
                remediation: fix.clone(),
            });
            items.push(CheckItem::new(
                "sysctl",
                "net.ipv4.conf.all.rp_filter",
                st,
                msg,
                fix,
            ));
        }
    }

    SysctlCheckReport {
        overall,
        ip_forward_enabled,
        params,
        items,
    }
}

pub fn evaluate_windows_sysctl(
    opts: &InitOptions,
    probe: WindowsSysctlProbe,
) -> SysctlCheckReport {
    let mut params = Vec::new();
    let mut items = Vec::new();
    let mut overall = CheckStatus::Ok;

    let ip_forward_enabled = probe.ip_enable_router.map(|v| v != 0);
    let router_remediation = "Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters' -Name IPEnableRouter -Value 1\nSet-NetIPInterface -Forwarding Enabled\n# Reboot or restart RemoteAccess (RRAS) service to apply".to_string();

    let (r_status, r_msg, r_fix) = match ip_forward_enabled {
        Some(true) => (
            CheckStatus::Ok,
            "IPEnableRouter=1 (Windows IPv4 forwarding enabled)".to_string(),
            None,
        ),
        Some(false) => {
            let st = if opts.tun_enabled {
                CheckStatus::Error
            } else {
                CheckStatus::Warn
            };
            (
                st,
                "IPEnableRouter=0 (Windows IPv4 routing/forwarding is disabled)".to_string(),
                Some(router_remediation.clone()),
            )
        }
        None => {
            let st = if opts.tun_enabled {
                CheckStatus::Error
            } else {
                CheckStatus::Warn
            };
            (
                st,
                "IPEnableRouter registry value not found or unreadable".to_string(),
                Some(router_remediation.clone()),
            )
        }
    };
    overall = overall.merge(r_status);
    params.push(SysctlParamStatus {
        key: "HKLM\\...\\Tcpip\\Parameters\\IPEnableRouter".to_string(),
        current_value: probe.ip_enable_router.map(|v| v.to_string()),
        expected: "1".to_string(),
        status: r_status,
        remediation: r_fix.clone(),
    });
    items.push(CheckItem::new(
        "sysctl",
        "IPEnableRouter",
        r_status,
        r_msg,
        r_fix,
    ));

    // RemoteAccess (RRAS)
    let (rras_status, rras_msg, rras_fix) = if probe.remote_access_state == ServiceState::Active {
        (
            CheckStatus::Ok,
            "RemoteAccess (RRAS) service is running".to_string(),
            None,
        )
    } else if opts.tun_enabled {
        (
            CheckStatus::Warn,
            format!(
                "RemoteAccess (RRAS) service state is {:?} (recommended for Windows VPN routing)",
                probe.remote_access_state
            ),
            Some("Enable-Service / configure Routing and Remote Access or run `Set-NetIPInterface -Forwarding Enabled`.".to_string()),
        )
    } else {
        (
            CheckStatus::Ok,
            format!(
                "RemoteAccess (RRAS) service state is {:?} (tun_enabled=false)",
                probe.remote_access_state
            ),
            None,
        )
    };
    overall = overall.merge(rras_status);
    items.push(CheckItem::new(
        "sysctl",
        "RemoteAccess",
        rras_status,
        rras_msg,
        rras_fix,
    ));

    // WinNat / SharedAccess (ICS)
    let nat_active = probe.winnat_state == ServiceState::Active
        || probe.shared_access_state == ServiceState::Active;
    let (nat_status, nat_msg, nat_fix) = if nat_active {
        (
            CheckStatus::Ok,
            format!(
                "Windows NAT services: WinNat={:?}, SharedAccess(ICS)={:?}",
                probe.winnat_state, probe.shared_access_state
            ),
            None,
        )
    } else if opts.tun_enabled {
        (
            CheckStatus::Warn,
            format!(
                "No Windows NAT service active (WinNat={:?}, SharedAccess={:?})",
                probe.winnat_state, probe.shared_access_state
            ),
            Some(format!(
                "Configure NAT via PowerShell: New-NetNat -Name StannumNAT -InternalIPInterfaceAddressPrefix {} (or enable ICS).",
                opts.subnet_cidr
            )),
        )
    } else {
        (
            CheckStatus::Ok,
            format!(
                "Windows NAT services: WinNat={:?}, SharedAccess={:?} (tun_enabled=false)",
                probe.winnat_state, probe.shared_access_state
            ),
            None,
        )
    };
    overall = overall.merge(nat_status);
    items.push(CheckItem::new(
        "sysctl",
        "windows-nat",
        nat_status,
        nat_msg,
        nat_fix,
    ));

    SysctlCheckReport {
        overall,
        ip_forward_enabled,
        params,
        items,
    }
}

#[cfg(target_os = "linux")]
pub fn sysctl_check(platform: &PlatformInfo, opts: &InitOptions) -> SysctlCheckReport {
    use std::fs;

    use super::{find_linux_binary, run_cmd};

    let sysctl_bin = find_linux_binary("sysctl").map(|p| p.display().to_string());
    let read_param = |proc_path: &str, key: &str| -> Option<String> {
        fs::read_to_string(proc_path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                sysctl_bin.as_deref().and_then(|bin| {
                    run_cmd(bin, &["-n", key])
                        .filter(|o| o.status.success())
                        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                        .filter(|s| !s.is_empty())
                })
            })
    };

    evaluate_linux_sysctl(
        platform,
        opts,
        LinuxSysctlProbe {
            ip_forward: read_param("/proc/sys/net/ipv4/ip_forward", "net.ipv4.ip_forward"),
            conf_all_forwarding: read_param(
                "/proc/sys/net/ipv4/conf/all/forwarding",
                "net.ipv4.conf.all.forwarding",
            ),
            rmem_max: read_param("/proc/sys/net/core/rmem_max", "net.core.rmem_max"),
            wmem_max: read_param("/proc/sys/net/core/wmem_max", "net.core.wmem_max"),
            rp_filter: read_param(
                "/proc/sys/net/ipv4/conf/all/rp_filter",
                "net.ipv4.conf.all.rp_filter",
            ),
        },
    )
}

#[cfg(target_os = "windows")]
pub fn sysctl_check(_platform: &PlatformInfo, opts: &InitOptions) -> SysctlCheckReport {
    use super::firewall::{parse_reg_dword, parse_windows_sc_state};
    use super::run_cmd;

    let ip_enable_router = run_cmd(
        "reg.exe",
        &[
            "query",
            r"HKLM\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters",
            "/v",
            "IPEnableRouter",
        ],
    )
    .filter(|o| o.status.success())
    .and_then(|o| parse_reg_dword(&String::from_utf8_lossy(&o.stdout)));

    let query_svc = |name: &str| -> ServiceState {
        run_cmd("sc.exe", &["query", name])
            .map(|o| parse_windows_sc_state(&String::from_utf8_lossy(&o.stdout), o.status.code()))
            .unwrap_or(ServiceState::Unknown)
    };

    evaluate_windows_sysctl(
        opts,
        WindowsSysctlProbe {
            ip_enable_router,
            remote_access_state: query_svc("RemoteAccess"),
            winnat_state: query_svc("WinNat"),
            shared_access_state: query_svc("SharedAccess"),
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn sysctl_check(_platform: &PlatformInfo, _opts: &InitOptions) -> SysctlCheckReport {
    SysctlCheckReport {
        overall: CheckStatus::Skipped,
        ip_forward_enabled: None,
        params: Vec::new(),
        items: vec![CheckItem::new(
            "sysctl",
            "host",
            CheckStatus::Skipped,
            "Sysctl/forwarding check skipped on this operating system".to_string(),
            None,
        )],
    }
}
