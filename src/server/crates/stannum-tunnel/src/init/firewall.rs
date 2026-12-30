use serde::{Deserialize, Serialize};

use super::platform::{LinuxDistroFamily, PackageManager, PlatformInfo};
use super::{CheckItem, CheckStatus, InitOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryStatus {
    Installed,
    NotInstalled,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    Active,
    Inactive,
    NotInstalled,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallToolStatus {
    pub name: String,
    pub binary_status: BinaryStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    pub service_state: ServiceState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

impl FirewallToolStatus {
    pub fn not_installed(name: &str) -> Self {
        Self {
            name: name.to_string(),
            binary_status: BinaryStatus::NotInstalled,
            path: None,
            version: None,
            backend: None,
            service_state: ServiceState::NotInstalled,
            details: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallCheckReport {
    pub overall: CheckStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub firewalld: Option<FirewallToolStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iptables: Option<FirewallToolStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nftables: Option<FirewallToolStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ufw: Option<FirewallToolStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windows_firewall: Option<FirewallToolStatus>,
    pub port_rules_checked: bool,
    pub udp_port_allowed: Option<bool>,
    pub tcp_port_allowed: Option<bool>,
    pub nat_masquerade_detected: Option<bool>,
    pub items: Vec<CheckItem>,
}

#[derive(Debug, Clone, Default)]
pub struct LinuxFirewallProbe {
    pub firewalld_path: Option<String>,
    pub firewall_cmd_path: Option<String>,
    pub firewalld_version: Option<String>,
    pub firewalld_service: ServiceState,
    pub firewalld_ports_output: Option<String>,
    pub firewalld_masquerade: Option<bool>,
    pub iptables_path: Option<String>,
    pub iptables_version_output: Option<String>,
    pub iptables_nat_output: Option<String>,
    pub nft_path: Option<String>,
    pub nft_version_output: Option<String>,
    pub ufw_path: Option<String>,
    pub ufw_status_output: Option<String>,
}

impl Default for ServiceState {
    fn default() -> Self {
        ServiceState::Unknown
    }
}

#[derive(Debug, Clone, Default)]
pub struct WindowsFirewallProbe {
    pub mpssvc_state: ServiceState,
    pub domain_profile_enabled: Option<bool>,
    pub private_profile_enabled: Option<bool>,
    pub public_profile_enabled: Option<bool>,
    pub firewall_rules_output: Option<String>,
}

pub fn parse_iptables_version(output: &str) -> (String, String) {
    let first_line = output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string();
    let lower = first_line.to_ascii_lowercase();
    let backend = if lower.contains("nf_tables") {
        "nf_tables".to_string()
    } else if lower.contains("legacy") {
        "legacy".to_string()
    } else if lower.contains("v1.4") || lower.contains("v1.6") {
        "legacy".to_string()
    } else if first_line.is_empty() {
        "unknown".to_string()
    } else {
        "unknown".to_string()
    };
    (first_line, backend)
}

pub fn parse_iptables_nat_masquerade(output: &str, subnet_cidr: &str) -> bool {
    let mut exact_match = false;
    let mut generic_masquerade = false;
    for line in output.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("-A POSTROUTING") {
            continue;
        }
        let is_nat_action =
            trimmed.contains("-j MASQUERADE") || trimmed.contains("-j SNAT");
        if !is_nat_action {
            continue;
        }
        if trimmed.contains(subnet_cidr) {
            exact_match = true;
        } else {
            generic_masquerade = true;
        }
    }
    exact_match || generic_masquerade
}

fn port_token_matches(token: &str, target_port: u16, proto: &str) -> bool {
    let Some((port_part, tok_proto)) = token.trim().split_once('/') else {
        return false;
    };
    if !tok_proto.eq_ignore_ascii_case(proto) {
        return false;
    }
    if let Some((start, end)) = port_part.split_once('-') {
        if let (Ok(s), Ok(e)) = (start.parse::<u16>(), end.parse::<u16>()) {
            return target_port >= s && target_port <= e;
        }
        return false;
    }
    port_part.parse::<u16>().ok() == Some(target_port)
}

pub fn parse_firewalld_ports(output: &str, port: u16) -> (bool, bool) {
    let mut tcp = false;
    let mut udp = false;
    for tok in output.split_whitespace() {
        if port_token_matches(tok, port, "tcp") {
            tcp = true;
        }
        if port_token_matches(tok, port, "udp") {
            udp = true;
        }
    }
    (tcp, udp)
}

pub fn parse_ufw_status(output: &str, port: u16) -> (ServiceState, Option<bool>, Option<bool>) {
    let lower = output.to_ascii_lowercase();
    if lower.contains("status: inactive") {
        return (ServiceState::Inactive, None, None);
    }
    if !lower.contains("status: active") {
        return (ServiceState::Unknown, None, None);
    }

    let mut tcp_allowed = false;
    let mut udp_allowed = false;
    let port_str = port.to_string();

    for line in output.lines() {
        let trimmed = line.trim();
        let line_lower = trimmed.to_ascii_lowercase();
        if !line_lower.contains("allow") || line_lower.contains("allow out") {
            continue;
        }
        let first_col = line_lower.split_whitespace().next().unwrap_or("");
        if first_col == port_str {
            tcp_allowed = true;
            udp_allowed = true;
        } else if first_col == format!("{port}/tcp") {
            tcp_allowed = true;
        } else if first_col == format!("{port}/udp") {
            udp_allowed = true;
        }
    }

    (ServiceState::Active, Some(tcp_allowed), Some(udp_allowed))
}

fn install_hint(pkg: PackageManager, package_name: &str) -> String {
    match pkg {
        PackageManager::Yum => format!("sudo yum install -y {package_name}"),
        PackageManager::Dnf => format!("sudo dnf install -y {package_name}"),
        PackageManager::Apt => format!("sudo apt update && sudo apt install -y {package_name}"),
        PackageManager::Winget => format!("winget install {package_name}"),
        PackageManager::Unknown => format!("install package '{package_name}'"),
    }
}

pub fn evaluate_linux_firewall(
    platform: &PlatformInfo,
    opts: &InitOptions,
    probe: LinuxFirewallProbe,
) -> FirewallCheckReport {
    let mut items = Vec::new();
    let mut overall = CheckStatus::Ok;
    let port = opts.listen_addr.port();
    let is_rhel_like = matches!(
        platform.distro_family,
        Some(LinuxDistroFamily::CentOs | LinuxDistroFamily::RhelLike)
    );

    let mut port_rules_checked = false;
    let mut udp_port_allowed: Option<bool> = None;
    let mut tcp_port_allowed: Option<bool> = None;
    let mut nat_masquerade_detected: Option<bool> = None;

    // 1. firewalld status
    let firewalld_installed = probe.firewalld_path.is_some() || probe.firewall_cmd_path.is_some();
    let firewalld_status = if firewalld_installed {
        FirewallToolStatus {
            name: "firewalld".to_string(),
            binary_status: BinaryStatus::Installed,
            path: probe
                .firewalld_path
                .clone()
                .or_else(|| probe.firewall_cmd_path.clone()),
            version: probe.firewalld_version.clone(),
            backend: None,
            service_state: probe.firewalld_service,
            details: None,
        }
    } else {
        FirewallToolStatus::not_installed("firewalld")
    };

    if firewalld_installed {
        match probe.firewalld_service {
            ServiceState::Active => {
                let mut msg = format!(
                    "firewalld is installed and active{}",
                    probe
                        .firewalld_version
                        .as_deref()
                        .map(|v| format!(" (v{v})"))
                        .unwrap_or_default()
                );
                let mut status = CheckStatus::Ok;
                let mut fixes = Vec::new();

                if let Some(ports_out) = &probe.firewalld_ports_output {
                    let (tcp_ok, udp_ok) = parse_firewalld_ports(ports_out, port);
                    port_rules_checked = true;
                    tcp_port_allowed = Some(tcp_ok);
                    udp_port_allowed = Some(udp_ok);

                    if opts.enable_quic && !udp_ok {
                        status = status.merge(CheckStatus::Warn);
                        fixes.push(format!(
                            "sudo firewall-cmd --permanent --add-port={port}/udp"
                        ));
                    }
                    if opts.enable_tls_tcp && !tcp_ok {
                        status = status.merge(CheckStatus::Warn);
                        fixes.push(format!(
                            "sudo firewall-cmd --permanent --add-port={port}/tcp"
                        ));
                    }
                    msg.push_str(&format!(
                        "; port {port} tcp_allowed={tcp_ok}, udp_allowed={udp_ok}"
                    ));
                }

                if opts.tun_enabled {
                    match probe.firewalld_masquerade {
                        Some(true) => {
                            nat_masquerade_detected = Some(true);
                            msg.push_str("; masquerade=enabled");
                        }
                        Some(false) => {
                            nat_masquerade_detected = Some(false);
                            status = status.merge(CheckStatus::Warn);
                            msg.push_str("; masquerade=disabled");
                            fixes.push("sudo firewall-cmd --permanent --add-masquerade".to_string());
                        }
                        None => {
                            msg.push_str("; masquerade=unknown (requires root/firewall-cmd access)");
                        }
                    }
                }

                if !fixes.is_empty() {
                    fixes.push("sudo firewall-cmd --reload".to_string());
                }
                overall = overall.merge(status);
                items.push(CheckItem::new(
                    "firewall",
                    "firewalld",
                    status,
                    msg,
                    if fixes.is_empty() {
                        None
                    } else {
                        Some(fixes.join("\n"))
                    },
                ));
            }
            state => {
                let msg = format!(
                    "firewalld is installed (service={state:?}){}",
                    probe
                        .firewalld_version
                        .as_deref()
                        .map(|v| format!(", v{v}"))
                        .unwrap_or_default()
                );
                items.push(CheckItem::new("firewall", "firewalld", CheckStatus::Ok, msg, None));
            }
        }
    } else if is_rhel_like {
        let cmd = install_hint(platform.package_manager, "firewalld");
        let status = CheckStatus::Warn;
        overall = overall.merge(status);
        items.push(CheckItem::new(
            "firewall",
            "firewalld",
            status,
            "firewalld is not installed on this CentOS/RHEL-family host".to_string(),
            Some(format!("{cmd}\nsudo systemctl enable --now firewalld")),
        ));
    } else {
        items.push(CheckItem::new(
            "firewall",
            "firewalld",
            CheckStatus::Ok,
            "firewalld is not installed (optional on Ubuntu/Debian where ufw/nftables is standard)"
                .to_string(),
            None,
        ));
    }

    // 2. iptables status
    let iptables_installed = probe.iptables_path.is_some();
    let (ipt_ver, ipt_backend) = probe
        .iptables_version_output
        .as_deref()
        .map(parse_iptables_version)
        .unwrap_or_default();
    let iptables_status = if iptables_installed {
        FirewallToolStatus {
            name: "iptables".to_string(),
            binary_status: BinaryStatus::Installed,
            path: probe.iptables_path.clone(),
            version: if ipt_ver.is_empty() {
                None
            } else {
                Some(ipt_ver.clone())
            },
            backend: if ipt_backend.is_empty() {
                None
            } else {
                Some(ipt_backend.clone())
            },
            service_state: ServiceState::Unknown,
            details: None,
        }
    } else {
        FirewallToolStatus::not_installed("iptables")
    };

    if iptables_installed {
        let mut msg = format!(
            "iptables is installed ({}, backend={})",
            if ipt_ver.is_empty() {
                "version unknown"
            } else {
                &ipt_ver
            },
            if ipt_backend.is_empty() {
                "unknown"
            } else {
                &ipt_backend
            }
        );
        let mut status = CheckStatus::Ok;
        let mut remediation = None;

        if opts.tun_enabled {
            match &probe.iptables_nat_output {
                Some(nat_out) => {
                    let has_nat = parse_iptables_nat_masquerade(nat_out, &opts.subnet_cidr);
                    if nat_masquerade_detected != Some(true) {
                        nat_masquerade_detected = Some(has_nat);
                    }
                    if has_nat {
                        msg.push_str("; POSTROUTING NAT/MASQUERADE rule detected");
                    } else if probe.firewalld_masquerade != Some(true) {
                        status = status.merge(CheckStatus::Warn);
                        msg.push_str("; no POSTROUTING MASQUERADE/SNAT rule detected");
                        remediation = Some(format!(
                            "sudo iptables -t nat -A POSTROUTING -s {} -o <WAN_IF> -j MASQUERADE\nsudo iptables -A FORWARD -i {} -o <WAN_IF> -j ACCEPT\nsudo iptables -A FORWARD -i <WAN_IF> -o {} -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT\nsudo iptables -t mangle -A FORWARD -o {} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu",
                            opts.subnet_cidr, opts.tun_name, opts.tun_name, opts.tun_name
                        ));
                    }
                }
                None => {
                    msg.push_str("; NAT table check skipped (requires root/CAP_NET_ADMIN)");
                }
            }
        }

        overall = overall.merge(status);
        items.push(CheckItem::new("firewall", "iptables", status, msg, remediation));
    } else {
        let nft_available = probe.nft_path.is_some();
        let pkg_name = match platform.distro_family {
            Some(LinuxDistroFamily::CentOs | LinuxDistroFamily::RhelLike)
                if platform.major_version.unwrap_or(8) >= 8 =>
            {
                "iptables-nft"
            }
            _ => "iptables",
        };
        let status = if !nft_available && !firewalld_installed {
            if opts.tun_enabled {
                CheckStatus::Error
            } else {
                CheckStatus::Warn
            }
        } else {
            CheckStatus::Warn
        };
        overall = overall.merge(status);
        let msg = if nft_available {
            "iptables is not installed (nftables is available as fallback)".to_string()
        } else {
            "iptables is not installed".to_string()
        };
        items.push(CheckItem::new(
            "firewall",
            "iptables",
            status,
            msg,
            Some(install_hint(platform.package_manager, pkg_name)),
        ));
    }

    // 3. nftables status (recorded when detected or when iptables is missing)
    let nftables_status = if probe.nft_path.is_some() {
        let ver = probe
            .nft_version_output
            .as_deref()
            .and_then(|s| s.lines().map(str::trim).find(|l| !l.is_empty()))
            .map(|s| s.to_string());
        items.push(CheckItem::new(
            "firewall",
            "nftables",
            CheckStatus::Ok,
            format!(
                "nftables is installed{}",
                ver.as_deref()
                    .map(|v| format!(" ({v})"))
                    .unwrap_or_default()
            ),
            None,
        ));
        Some(FirewallToolStatus {
            name: "nftables".to_string(),
            binary_status: BinaryStatus::Installed,
            path: probe.nft_path.clone(),
            version: ver,
            backend: Some("nf_tables".to_string()),
            service_state: ServiceState::Unknown,
            details: None,
        })
    } else {
        Some(FirewallToolStatus::not_installed("nftables"))
    };

    // 4. ufw status (especially relevant on Ubuntu 18.04–26.04)
    let (ufw_state, ufw_tcp, ufw_udp) = probe
        .ufw_status_output
        .as_deref()
        .map(|s| parse_ufw_status(s, port))
        .unwrap_or((
            if probe.ufw_path.is_some() {
                ServiceState::Unknown
            } else {
                ServiceState::NotInstalled
            },
            None,
            None,
        ));
    let ufw_status = if probe.ufw_path.is_some() {
        if ufw_state == ServiceState::Active {
            let mut status = CheckStatus::Ok;
            let mut fixes = Vec::new();
            if let (Some(t), Some(u)) = (ufw_tcp, ufw_udp) {
                port_rules_checked = true;
                tcp_port_allowed = Some(tcp_port_allowed.unwrap_or(false) || t);
                udp_port_allowed = Some(udp_port_allowed.unwrap_or(false) || u);
                if opts.enable_quic && !u {
                    status = status.merge(CheckStatus::Warn);
                    fixes.push(format!("sudo ufw allow {port}/udp"));
                }
                if opts.enable_tls_tcp && !t {
                    status = status.merge(CheckStatus::Warn);
                    fixes.push(format!("sudo ufw allow {port}/tcp"));
                }
            }
            if opts.tun_enabled {
                fixes.push(
                    "Set DEFAULT_FORWARD_POLICY=\"ACCEPT\" in /etc/default/ufw if forwarding through ufw"
                        .to_string(),
                );
            }
            overall = overall.merge(status);
            items.push(CheckItem::new(
                "firewall",
                "ufw",
                status,
                format!(
                    "ufw is installed and active (port {port} tcp_allowed={ufw_tcp:?}, udp_allowed={ufw_udp:?})"
                ),
                if fixes.is_empty() {
                    None
                } else {
                    Some(fixes.join("\n"))
                },
            ));
        } else {
            items.push(CheckItem::new(
                "firewall",
                "ufw",
                CheckStatus::Ok,
                format!("ufw is installed (state={ufw_state:?})"),
                None,
            ));
        }
        Some(FirewallToolStatus {
            name: "ufw".to_string(),
            binary_status: BinaryStatus::Installed,
            path: probe.ufw_path.clone(),
            version: None,
            backend: None,
            service_state: ufw_state,
            details: None,
        })
    } else {
        Some(FirewallToolStatus::not_installed("ufw"))
    };

    // 5. Conflict warning: firewalld AND ufw both active
    if probe.firewalld_service == ServiceState::Active && ufw_state == ServiceState::Active {
        overall = overall.merge(CheckStatus::Warn);
        items.push(CheckItem::new(
            "firewall",
            "conflict",
            CheckStatus::Warn,
            "Both firewalld and ufw are active simultaneously; rules may conflict".to_string(),
            Some("Keep only one active firewall frontend (disable either firewalld or ufw).".to_string()),
        ));
    }

    // 6. No firewall/NAT tool at all
    if !firewalld_installed && !iptables_installed && probe.nft_path.is_none() {
        let status = if opts.tun_enabled {
            CheckStatus::Error
        } else {
            CheckStatus::Warn
        };
        overall = overall.merge(status);
        items.push(CheckItem::new(
            "firewall",
            "stack",
            status,
            "No firewall/NAT tooling (firewalld, iptables, or nftables) is installed".to_string(),
            Some(install_hint(platform.package_manager, "iptables")),
        ));
    }

    FirewallCheckReport {
        overall,
        firewalld: Some(firewalld_status),
        iptables: Some(iptables_status),
        nftables: nftables_status,
        ufw: ufw_status,
        windows_firewall: None,
        port_rules_checked,
        udp_port_allowed,
        tcp_port_allowed,
        nat_masquerade_detected,
        items,
    }
}

pub fn parse_reg_dword(output: &str) -> Option<u32> {
    for line in output.lines() {
        let trimmed = line.trim();
        let upper = trimmed.to_ascii_uppercase();
        if let Some(idx) = upper.find("REG_DWORD") {
            let val = trimmed[idx + "REG_DWORD".len()..].trim();
            if let Some(hex) = val
                .strip_prefix("0x")
                .or_else(|| val.strip_prefix("0X"))
            {
                if let Ok(n) = u32::from_str_radix(hex, 16) {
                    return Some(n);
                }
            } else if let Ok(n) = val.parse::<u32>() {
                return Some(n);
            }
        }
    }
    None
}

pub fn parse_windows_sc_state(output: &str, exit_code: Option<i32>) -> ServiceState {
    if exit_code == Some(1060) || output.contains("1060") {
        return ServiceState::NotInstalled;
    }
    for line in output.lines() {
        let upper = line.trim().to_ascii_uppercase();
        if upper.starts_with("STATE") {
            if upper.contains(": 4") || upper.contains("RUNNING") {
                return ServiceState::Active;
            }
            if upper.contains(": 1") || upper.contains("STOPPED") {
                return ServiceState::Inactive;
            }
        }
    }
    ServiceState::Unknown
}

fn lport_spec_matches(spec: &str, target_port: u16) -> bool {
    for part in spec.split(',') {
        let p = part.trim();
        if p == "*" || p.eq_ignore_ascii_case("any") {
            return true;
        }
        if let Some((s, e)) = p.split_once('-') {
            if let (Ok(start), Ok(end)) = (s.trim().parse::<u16>(), e.trim().parse::<u16>()) {
                if target_port >= start && target_port <= end {
                    return true;
                }
            }
        } else if p.parse::<u16>().ok() == Some(target_port) {
            return true;
        }
    }
    false
}

/// Parses `reg.exe query "HKLM\...\FirewallPolicy\FirewallRules"` output (locale-independent).
/// Ignores inbound rules bound to unrelated `App=` executables.
pub fn parse_windows_firewall_rules(output: &str, target_port: u16) -> (bool, bool) {
    let mut tcp_allowed = false;
    let mut udp_allowed = false;

    for line in output.lines() {
        let Some(pos) = line.find("REG_SZ") else {
            continue;
        };
        let rule = line[pos + "REG_SZ".len()..].trim();
        let mut action = "";
        let mut active = "";
        let mut dir = "";
        let mut protocol = "";
        let mut lport = "";
        let mut app: Option<&str> = None;

        for field in rule.split('|') {
            if let Some((k, v)) = field.split_once('=') {
                match k {
                    "Action" => action = v,
                    "Active" => active = v,
                    "Dir" => dir = v,
                    "Protocol" => protocol = v,
                    "LPort" => lport = v,
                    "App" => app = Some(v),
                    _ => {}
                }
            }
        }

        if !action.eq_ignore_ascii_case("Allow")
            || !active.eq_ignore_ascii_case("TRUE")
            || !dir.eq_ignore_ascii_case("In")
        {
            continue;
        }

        if let Some(app_path) = app {
            let lower_app = app_path.to_ascii_lowercase();
            let is_stannum = lower_app.ends_with("stannum-api.exe")
                || lower_app.ends_with("stannum-tunnel.exe");
            if !is_stannum {
                continue;
            }
        }

        if !lport.is_empty() && !lport_spec_matches(lport, target_port) {
            continue;
        }
        if lport.is_empty() && app.is_none() {
            continue;
        }

        match protocol {
            "6" => tcp_allowed = true,
            "17" => udp_allowed = true,
            "" | "256" => {
                // Any protocol rule explicitly matching our app or port.
                if app.is_some() || !lport.is_empty() {
                    tcp_allowed = true;
                    udp_allowed = true;
                }
            }
            _ => {}
        }
    }

    (tcp_allowed, udp_allowed)
}

pub fn evaluate_windows_firewall(
    opts: &InitOptions,
    probe: WindowsFirewallProbe,
) -> FirewallCheckReport {
    let mut items = Vec::new();
    let mut overall = CheckStatus::Ok;
    let port = opts.listen_addr.port();

    let any_profile_enabled = matches!(
        (
            probe.domain_profile_enabled,
            probe.private_profile_enabled,
            probe.public_profile_enabled
        ),
        (Some(true), _, _) | (_, Some(true), _) | (_, _, Some(true))
    );
    let profiles_desc = format!(
        "Domain={}, Private={}, Public={}",
        probe
            .domain_profile_enabled
            .map(|b| if b { "ON" } else { "OFF" })
            .unwrap_or("unknown"),
        probe
            .private_profile_enabled
            .map(|b| if b { "ON" } else { "OFF" })
            .unwrap_or("unknown"),
        probe
            .public_profile_enabled
            .map(|b| if b { "ON" } else { "OFF" })
            .unwrap_or("unknown"),
    );

    let mut port_rules_checked = false;
    let mut tcp_port_allowed: Option<bool> = None;
    let mut udp_port_allowed: Option<bool> = None;

    let mut status = CheckStatus::Ok;
    let mut fixes = Vec::new();

    if probe.mpssvc_state == ServiceState::Active && any_profile_enabled {
        if let Some(rules_out) = &probe.firewall_rules_output {
            let (tcp_ok, udp_ok) = parse_windows_firewall_rules(rules_out, port);
            port_rules_checked = true;
            tcp_port_allowed = Some(tcp_ok);
            udp_port_allowed = Some(udp_ok);
            if opts.enable_quic && !udp_ok {
                status = status.merge(CheckStatus::Warn);
                fixes.push(format!(
                    "netsh advfirewall firewall add rule name=\"Stannum SSLVPN UDP {port}\" dir=in action=allow protocol=UDP localport={port}"
                ));
            }
            if opts.enable_tls_tcp && !tcp_ok {
                status = status.merge(CheckStatus::Warn);
                fixes.push(format!(
                    "netsh advfirewall firewall add rule name=\"Stannum SSLVPN TCP {port}\" dir=in action=allow protocol=TCP localport={port}"
                ));
            }
        }
    }

    let msg = format!(
        "Windows Defender Firewall service MpsSvc={:?}; profiles: {profiles_desc}; port {port} tcp_allowed={tcp_port_allowed:?}, udp_allowed={udp_port_allowed:?}",
        probe.mpssvc_state
    );
    overall = overall.merge(status);
    items.push(CheckItem::new(
        "firewall",
        "windows-firewall",
        status,
        msg,
        if fixes.is_empty() {
            None
        } else {
            Some(fixes.join("\n"))
        },
    ));

    let win_tool = FirewallToolStatus {
        name: "windows-firewall".to_string(),
        binary_status: if probe.mpssvc_state == ServiceState::NotInstalled {
            BinaryStatus::NotInstalled
        } else {
            BinaryStatus::Installed
        },
        path: Some("MpsSvc".to_string()),
        version: None,
        backend: Some("Windows Filtering Platform".to_string()),
        service_state: probe.mpssvc_state,
        details: Some(profiles_desc),
    };

    FirewallCheckReport {
        overall,
        firewalld: None,
        iptables: None,
        nftables: None,
        ufw: None,
        windows_firewall: Some(win_tool),
        port_rules_checked,
        udp_port_allowed,
        tcp_port_allowed,
        nat_masquerade_detected: None,
        items,
    }
}

#[cfg(target_os = "linux")]
pub fn firewall_check(platform: &PlatformInfo, opts: &InitOptions) -> FirewallCheckReport {
    use super::{find_linux_binary, run_cmd};

    let firewalld_path = find_linux_binary("firewalld").map(|p| p.display().to_string());
    let firewall_cmd_path = find_linux_binary("firewall-cmd").map(|p| p.display().to_string());
    let systemctl_path = find_linux_binary("systemctl").map(|p| p.display().to_string());

    let firewalld_service = if firewalld_path.is_some() || firewall_cmd_path.is_some() {
        if let Some(sc) = &systemctl_path {
            match run_cmd(sc, &["is-active", "firewalld"]) {
                Some(out) => {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if s == "active" {
                        ServiceState::Active
                    } else if matches!(s.as_str(), "inactive" | "failed" | "deactivating") {
                        ServiceState::Inactive
                    } else {
                        ServiceState::Unknown
                    }
                }
                None => ServiceState::Unknown,
            }
        } else if let Some(fc) = &firewall_cmd_path {
            match run_cmd(fc, &["--state"]) {
                Some(out) if out.status.success() => ServiceState::Active,
                Some(_) => ServiceState::Inactive,
                None => ServiceState::Unknown,
            }
        } else {
            ServiceState::Unknown
        }
    } else {
        ServiceState::NotInstalled
    };

    let firewalld_version = firewall_cmd_path.as_deref().and_then(|fc| {
        run_cmd(fc, &["--version"])
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    });

    let (firewalld_ports_output, firewalld_masquerade) =
        if firewalld_service == ServiceState::Active {
            if let Some(fc) = &firewall_cmd_path {
                let ports = run_cmd(fc, &["--list-ports"])
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
                let masq = run_cmd(fc, &["--query-masquerade"]).and_then(|o| {
                    let out = String::from_utf8_lossy(&o.stdout).trim().to_ascii_lowercase();
                    if o.status.success() || out == "yes" {
                        Some(true)
                    } else if out == "no" {
                        Some(false)
                    } else {
                        None
                    }
                });
                (ports, masq)
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

    let iptables_path = find_linux_binary("iptables").map(|p| p.display().to_string());
    let iptables_version_output = iptables_path.as_deref().and_then(|ipt| {
        run_cmd(ipt, &["--version"])
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    });
    let iptables_nat_output = if opts.tun_enabled {
        iptables_path.as_deref().and_then(|ipt| {
            run_cmd(ipt, &["-t", "nat", "-S", "POSTROUTING"])
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        })
    } else {
        None
    };

    let nft_path = find_linux_binary("nft").map(|p| p.display().to_string());
    let nft_version_output = nft_path.as_deref().and_then(|nft| {
        run_cmd(nft, &["--version"])
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    });

    let ufw_path = find_linux_binary("ufw").map(|p| p.display().to_string());
    let ufw_status_output = ufw_path.as_deref().and_then(|ufw| {
        run_cmd(ufw, &["status"])
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    });

    evaluate_linux_firewall(
        platform,
        opts,
        LinuxFirewallProbe {
            firewalld_path,
            firewall_cmd_path,
            firewalld_version,
            firewalld_service,
            firewalld_ports_output,
            firewalld_masquerade,
            iptables_path,
            iptables_version_output,
            iptables_nat_output,
            nft_path,
            nft_version_output,
            ufw_path,
            ufw_status_output,
        },
    )
}

#[cfg(target_os = "windows")]
pub fn firewall_check(_platform: &PlatformInfo, opts: &InitOptions) -> FirewallCheckReport {
    use super::run_cmd;

    let mpssvc_state = run_cmd("sc.exe", &["query", "MpsSvc"])
        .map(|o| {
            let text = String::from_utf8_lossy(&o.stdout);
            parse_windows_sc_state(&text, o.status.code())
        })
        .unwrap_or(ServiceState::Unknown);

    let query_profile = |key: &str| -> Option<bool> {
        let out = run_cmd("reg.exe", &["query", key, "/v", "EnableFirewall"])?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        parse_reg_dword(&text).map(|v| v != 0)
    };

    let domain_profile_enabled = query_profile(
        r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile",
    );
    let private_profile_enabled = query_profile(
        r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile",
    );
    let public_profile_enabled = query_profile(
        r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile",
    );

    let firewall_rules_output = run_cmd(
        "reg.exe",
        &[
            "query",
            r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules",
        ],
    )
    .filter(|o| o.status.success())
    .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());

    evaluate_windows_firewall(
        opts,
        WindowsFirewallProbe {
            mpssvc_state,
            domain_profile_enabled,
            private_profile_enabled,
            public_profile_enabled,
            firewall_rules_output,
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn firewall_check(_platform: &PlatformInfo, _opts: &InitOptions) -> FirewallCheckReport {
    FirewallCheckReport {
        overall: CheckStatus::Skipped,
        firewalld: None,
        iptables: None,
        nftables: None,
        ufw: None,
        windows_firewall: None,
        port_rules_checked: false,
        udp_port_allowed: None,
        tcp_port_allowed: None,
        nat_masquerade_detected: None,
        items: vec![CheckItem::new(
            "firewall",
            "host",
            CheckStatus::Skipped,
            "Firewall check skipped on this operating system".to_string(),
            None,
        )],
    }
}
