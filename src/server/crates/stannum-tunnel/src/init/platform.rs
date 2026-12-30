use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OsFamily {
    Linux,
    Windows,
    MacOs,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinuxDistroFamily {
    CentOs,
    RhelLike,
    Ubuntu,
    Debian,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageManager {
    Yum,
    Dnf,
    Apt,
    Winget,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportTier {
    Supported,
    BestEffort,
    LegacyWarning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub os_family: OsFamily,
    pub arch: String,
    pub distro_id: String,
    pub distro_family: Option<LinuxDistroFamily>,
    pub version_id: String,
    pub major_version: Option<u32>,
    pub minor_version: Option<u32>,
    pub pretty_name: String,
    pub kernel_version: Option<String>,
    pub package_manager: PackageManager,
    pub support_tier: SupportTier,
    pub notes: Vec<String>,
}

pub fn parse_os_release(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim().to_string();
        let val = v.trim();
        let unquoted = if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            val[1..val.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        } else {
            val.to_string()
        };
        map.insert(key, unquoted);
    }
    map
}

/// Parses legacy RHEL/CentOS release files such as:
/// - `CentOS Linux release 7.9.2009 (Core)`
/// - `CentOS Stream release 9`
/// - `Rocky Linux release 9.4 (Blue Onyx)`
pub fn parse_redhat_release(content: &str) -> Option<(String, String, String)> {
    let line = content.lines().map(str::trim).find(|l| !l.is_empty())?;
    let lower = line.to_ascii_lowercase();
    let id = if lower.contains("centos") {
        "centos"
    } else if lower.contains("rocky") {
        "rocky"
    } else if lower.contains("almalinux") {
        "almalinux"
    } else if lower.contains("red hat") {
        "rhel"
    } else if lower.contains("oracle") {
        "ol"
    } else if lower.contains("fedora") {
        "fedora"
    } else {
        "linux"
    };

    let version_id = line
        .split_whitespace()
        .find(|tok| {
            let mut chars = tok.chars();
            matches!(chars.next(), Some(c) if c.is_ascii_digit())
                && tok.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
        .unwrap_or("")
        .to_string();

    Some((id.to_string(), version_id, line.to_string()))
}

pub fn parse_major_minor(version_id: &str) -> (Option<u32>, Option<u32>) {
    let trimmed = version_id.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    let mut parts = trimmed.split('.');
    let major = parts.next().and_then(|p| p.parse::<u32>().ok());
    let minor = parts.next().and_then(|p| p.parse::<u32>().ok());
    (major, minor)
}

pub fn classify_linux_platform(
    os_release: Option<&str>,
    redhat_release: Option<&str>,
    kernel: Option<String>,
    arch: &str,
) -> PlatformInfo {
    let map = os_release.map(parse_os_release).unwrap_or_default();
    let mut id = map
        .get("ID")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let id_like = map
        .get("ID_LIKE")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let mut version_id = map.get("VERSION_ID").cloned().unwrap_or_default();
    let mut pretty_name = map
        .get("PRETTY_NAME")
        .cloned()
        .or_else(|| map.get("NAME").cloned())
        .unwrap_or_default();

    if (id.is_empty() || version_id.is_empty() || pretty_name.is_empty()) && redhat_release.is_some()
    {
        if let Some((rh_id, rh_ver, rh_pretty)) =
            redhat_release.and_then(parse_redhat_release)
        {
            if id.is_empty() {
                id = rh_id;
            }
            if version_id.is_empty() {
                version_id = rh_ver;
            }
            if pretty_name.is_empty() {
                pretty_name = rh_pretty;
            }
        }
    }

    if id.is_empty() {
        id = "unknown".to_string();
    }
    if pretty_name.is_empty() {
        pretty_name = format!("Linux ({id} {version_id})").trim().to_string();
    }

    let (major, minor) = parse_major_minor(&version_id);
    let pretty_lower = pretty_name.to_ascii_lowercase();
    let mut notes = Vec::new();

    let (distro_family, package_manager, support_tier) =
        if id == "centos" || pretty_lower.contains("centos") {
            let tier = match major {
                Some(7) => {
                    notes.push(
                        "CentOS 7 uses yum and firewalld (iptables backend by default)."
                            .to_string(),
                    );
                    SupportTier::Supported
                }
                Some(8) => {
                    notes.push(
                        "CentOS 8 / Stream 8 uses dnf and firewalld (nftables backend) with iptables-nft."
                            .to_string(),
                    );
                    SupportTier::Supported
                }
                Some(m) if m >= 9 => {
                    notes.push(format!(
                        "CentOS Stream {m} uses dnf and native nftables/firewalld; iptables-nft may be optional on minimal images."
                    ));
                    SupportTier::Supported
                }
                Some(_) => {
                    notes.push("Legacy CentOS (<7) detected; upgrade recommended.".to_string());
                    SupportTier::LegacyWarning
                }
                None => SupportTier::BestEffort,
            };
            let pkg = match major {
                Some(m) if m <= 7 => PackageManager::Yum,
                _ => PackageManager::Dnf,
            };
            (LinuxDistroFamily::CentOs, pkg, tier)
        } else if matches!(id.as_str(), "rhel" | "rocky" | "almalinux" | "ol" | "fedora")
            || id_like
                .split_whitespace()
                .any(|tok| matches!(tok, "rhel" | "centos" | "fedora"))
        {
            let pkg = match major {
                Some(m) if m <= 7 && id != "fedora" => PackageManager::Yum,
                _ => PackageManager::Dnf,
            };
            let tier = match major {
                Some(m) if m >= 7 || id == "fedora" => {
                    notes.push(
                        "RHEL-family distro detected; firewalld (or nftables/iptables-nft) is the standard firewall stack."
                            .to_string(),
                    );
                    SupportTier::Supported
                }
                Some(_) => {
                    notes.push("Legacy RHEL-family release (<7) detected.".to_string());
                    SupportTier::LegacyWarning
                }
                None => SupportTier::BestEffort,
            };
            (LinuxDistroFamily::RhelLike, pkg, tier)
        } else if id == "ubuntu" {
            let tier = match major {
                Some(18) => {
                    notes.push(
                        "Ubuntu 18.04 (Bionic) defaults to iptables-legacy and ufw; firewalld is optional."
                            .to_string(),
                    );
                    SupportTier::Supported
                }
                Some(20..=22) => {
                    notes.push(
                        "Ubuntu 20.04/22.04 defaults to iptables-nft (nf_tables backend) and ufw."
                            .to_string(),
                    );
                    SupportTier::Supported
                }
                Some(24..=26) => {
                    notes.push(
                        "Ubuntu 24.04–26.04 uses native nftables (iptables-nft may need `apt install -y iptables` on minimal images); persist sysctl in /etc/sysctl.d/99-stannum-sslvpn.conf and run `sysctl --system`."
                            .to_string(),
                    );
                    SupportTier::Supported
                }
                Some(m) if m < 18 => {
                    notes.push(format!(
                        "Legacy Ubuntu {version_id} (<18.04) detected; upgrade recommended."
                    ));
                    SupportTier::LegacyWarning
                }
                Some(m) if m > 26 => {
                    notes.push(format!(
                        "Ubuntu {m} is newer than the validated 18.04–26.04 matrix; running in best-effort mode."
                    ));
                    SupportTier::BestEffort
                }
                _ => SupportTier::BestEffort,
            };
            (LinuxDistroFamily::Ubuntu, PackageManager::Apt, tier)
        } else if id == "debian" || id_like.split_whitespace().any(|tok| tok == "debian") {
            notes.push(
                "Debian-family distro detected; apt and nftables/iptables-nft are expected."
                    .to_string(),
            );
            (
                LinuxDistroFamily::Debian,
                PackageManager::Apt,
                SupportTier::BestEffort,
            )
        } else {
            notes.push(format!(
                "Unlisted Linux distribution '{id}'; running generic Linux checks."
            ));
            (
                LinuxDistroFamily::Other,
                PackageManager::Unknown,
                SupportTier::BestEffort,
            )
        };

    PlatformInfo {
        os_family: OsFamily::Linux,
        arch: arch.to_string(),
        distro_id: id,
        distro_family: Some(distro_family),
        version_id,
        major_version: major,
        minor_version: minor,
        pretty_name,
        kernel_version: kernel,
        package_manager,
        support_tier,
        notes,
    }
}

pub fn parse_windows_platform(
    product_name: Option<&str>,
    build_number: Option<&str>,
    display_version: Option<&str>,
    installation_type: Option<&str>,
    ver_fallback: Option<&str>,
    arch: &str,
) -> PlatformInfo {
    let build = build_number
        .map(str::trim)
        .and_then(|s| s.parse::<u32>().ok());
    let is_server = installation_type
        .map(|s| s.trim().eq_ignore_ascii_case("Server"))
        .unwrap_or(false);
    let raw_product = product_name.unwrap_or("Windows").trim();
    let display = display_version.map(str::trim).filter(|s| !s.is_empty());

    let mut notes = Vec::new();
    let (resolved_name, major_version, support_tier) = if is_server {
        let (label, major, tier) = match build {
            Some(b) if b >= 26100 => ("Windows Server 2025", Some(2025), SupportTier::Supported),
            Some(b) if b >= 20348 => ("Windows Server 2022", Some(2022), SupportTier::Supported),
            Some(b) if b >= 17763 => ("Windows Server 2019", Some(2019), SupportTier::Supported),
            Some(b) if b >= 14393 => ("Windows Server 2016", Some(2016), SupportTier::BestEffort),
            _ => (raw_product, None, SupportTier::BestEffort),
        };
        if matches!(tier, SupportTier::BestEffort) {
            notes.push("Older Windows Server build detected; Windows Server 2019+ is recommended.".to_string());
        }
        (label.to_string(), major, tier)
    } else if let Some(b) = build {
        // Windows 11 keeps ProductName="Windows 10 ..." in registry for compatibility; fix via build >= 22000.
        let fixed_name = if b >= 22000 && raw_product.starts_with("Windows 10") {
            notes.push(
                "Normalized Windows 11 display name from registry CurrentBuildNumber >= 22000."
                    .to_string(),
            );
            raw_product.replacen("Windows 10", "Windows 11", 1)
        } else {
            raw_product.to_string()
        };
        let major = if b >= 22000 { Some(11) } else { Some(10) };
        let tier = if b >= 19041 {
            SupportTier::Supported
        } else {
            notes.push("Windows build < 19041 detected; Windows 10 2004+ / Windows 11 recommended.".to_string());
            SupportTier::BestEffort
        };
        (fixed_name, major, tier)
    } else {
        let fallback = ver_fallback
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(raw_product);
        (fallback.to_string(), None, SupportTier::BestEffort)
    };

    let mut pretty = resolved_name;
    if let Some(dv) = display {
        if !pretty.contains(dv) {
            pretty.push(' ');
            pretty.push_str(dv);
        }
    }
    if let Some(b) = build {
        pretty.push_str(&format!(" (Build {b})"));
    }

    let version_id = match (display, build) {
        (Some(dv), Some(b)) => format!("{dv}.{b}"),
        (None, Some(b)) => b.to_string(),
        (Some(dv), None) => dv.to_string(),
        (None, None) => String::new(),
    };

    PlatformInfo {
        os_family: OsFamily::Windows,
        arch: arch.to_string(),
        distro_id: if is_server {
            "windows-server".to_string()
        } else {
            "windows".to_string()
        },
        distro_family: None,
        version_id,
        major_version,
        minor_version: build,
        pretty_name: pretty,
        kernel_version: build.map(|b| format!("NT build {b}")),
        package_manager: PackageManager::Winget,
        support_tier,
        notes,
    }
}

#[cfg(target_os = "linux")]
pub fn platform_check() -> PlatformInfo {
    use std::fs;

    let os_release = fs::read_to_string("/etc/os-release").ok();
    let redhat_release = fs::read_to_string("/etc/centos-release")
        .ok()
        .or_else(|| fs::read_to_string("/etc/redhat-release").ok());
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    classify_linux_platform(
        os_release.as_deref(),
        redhat_release.as_deref(),
        kernel,
        std::env::consts::ARCH,
    )
}

#[cfg(target_os = "windows")]
pub fn platform_check() -> PlatformInfo {
    use super::run_cmd;

    fn extract_reg_sz(output: &str, value_name: &str) -> Option<String> {
        for line in output.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix(value_name) {
                let rest = rest.trim_start();
                if let Some(after_type) = rest.strip_prefix("REG_SZ") {
                    return Some(after_type.trim().to_string());
                }
            }
        }
        None
    }

    let reg_out = run_cmd(
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        ],
    )
    .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    .unwrap_or_default();

    let product_name = extract_reg_sz(&reg_out, "ProductName");
    let build_number = extract_reg_sz(&reg_out, "CurrentBuildNumber")
        .or_else(|| extract_reg_sz(&reg_out, "CurrentBuild"));
    let display_version = extract_reg_sz(&reg_out, "DisplayVersion")
        .or_else(|| extract_reg_sz(&reg_out, "ReleaseId"));
    let installation_type = extract_reg_sz(&reg_out, "InstallationType");

    let ver_fallback = if product_name.is_none() || build_number.is_none() {
        run_cmd("cmd.exe", &["/C", "ver"]).map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        None
    };

    parse_windows_platform(
        product_name.as_deref(),
        build_number.as_deref(),
        display_version.as_deref(),
        installation_type.as_deref(),
        ver_fallback.as_deref(),
        std::env::consts::ARCH,
    )
}

#[cfg(target_os = "macos")]
pub fn platform_check() -> PlatformInfo {
    PlatformInfo {
        os_family: OsFamily::MacOs,
        arch: std::env::consts::ARCH.to_string(),
        distro_id: "macos".to_string(),
        distro_family: None,
        version_id: String::new(),
        major_version: None,
        minor_version: None,
        pretty_name: "macOS".to_string(),
        kernel_version: None,
        package_manager: PackageManager::Unknown,
        support_tier: SupportTier::BestEffort,
        notes: vec!["macOS server runtime runs in best-effort mode.".to_string()],
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn platform_check() -> PlatformInfo {
    PlatformInfo {
        os_family: OsFamily::Other,
        arch: std::env::consts::ARCH.to_string(),
        distro_id: std::env::consts::OS.to_string(),
        distro_family: None,
        version_id: String::new(),
        major_version: None,
        minor_version: None,
        pretty_name: std::env::consts::OS.to_string(),
        kernel_version: None,
        package_manager: PackageManager::Unknown,
        support_tier: SupportTier::BestEffort,
        notes: vec!["Unsupported OS for full firewall/sysctl preflight checks.".to_string()],
    }
}
