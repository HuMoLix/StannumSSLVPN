pub mod env;
pub mod firewall;
pub mod platform;
pub mod sysctl;

#[cfg(test)]
mod tests;

use std::fmt;
use std::net::SocketAddr;
use std::process::{Command, Output};

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};

use crate::config::TunnelServerConfig;

pub use env::{env_check_init, EnvCheckReport};
pub use firewall::{
    firewall_check, BinaryStatus, FirewallCheckReport, FirewallToolStatus, ServiceState,
};
pub use platform::{
    platform_check, LinuxDistroFamily, OsFamily, PackageManager, PlatformInfo, SupportTier,
};
pub use sysctl::{sysctl_check, SysctlCheckReport, SysctlParamStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Warn,
    Error,
    Skipped,
}

impl CheckStatus {
    pub fn merge(self, other: Self) -> Self {
        use CheckStatus::*;
        match (self, other) {
            (Error, _) | (_, Error) => Error,
            (Warn, _) | (_, Warn) => Warn,
            (Ok, _) | (_, Ok) => Ok,
            (Skipped, Skipped) => Skipped,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            CheckStatus::Ok => "ok",
            CheckStatus::Warn => "warn",
            CheckStatus::Error => "error",
            CheckStatus::Skipped => "skipped",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            CheckStatus::Ok => "OK",
            CheckStatus::Warn => "WARN",
            CheckStatus::Error => "ERROR",
            CheckStatus::Skipped => "SKIP",
        }
    }
}

impl fmt::Display for CheckStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckItem {
    pub category: String,
    pub name: String,
    pub status: CheckStatus,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl CheckItem {
    pub fn new(
        category: impl Into<String>,
        name: impl Into<String>,
        status: CheckStatus,
        message: impl Into<String>,
        remediation: Option<String>,
    ) -> Self {
        Self {
            category: category.into(),
            name: name.into(),
            status,
            message: message.into(),
            remediation,
        }
    }
}

#[derive(Debug, Clone)]
pub struct InitOptions {
    pub env_name: String,
    pub listen_addr: SocketAddr,
    pub enable_quic: bool,
    pub enable_tls_tcp: bool,
    pub tun_enabled: bool,
    pub tun_name: String,
    pub subnet_cidr: String,
    pub strict: bool,
}

impl InitOptions {
    pub fn from_tunnel_config(cfg: &TunnelServerConfig) -> Self {
        Self {
            env_name: std::env::var("STANNUM_ENV").unwrap_or_else(|_| "default".to_string()),
            listen_addr: cfg.listen_addr,
            enable_quic: cfg.enable_quic,
            enable_tls_tcp: cfg.enable_tls_tcp,
            tun_enabled: cfg.tun_enabled,
            tun_name: cfg.tun_name.clone(),
            subnet_cidr: cfg.subnet_cidr.clone(),
            strict: cfg.strict_init_check,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitReport {
    pub platform: PlatformInfo,
    pub env: EnvCheckReport,
    pub overall: CheckStatus,
}

impl InitReport {
    pub fn all_items(&self) -> Vec<&CheckItem> {
        let mut items = Vec::new();
        items.extend(self.env.items.iter());
        items.extend(self.env.firewall.items.iter());
        items.extend(self.env.sysctl.items.iter());
        items
    }

    pub fn has_errors(&self) -> bool {
        self.overall == CheckStatus::Error
    }

    pub fn warning_count(&self) -> usize {
        self.all_items()
            .into_iter()
            .filter(|i| i.status == CheckStatus::Warn)
            .count()
    }

    pub fn error_count(&self) -> usize {
        self.all_items()
            .into_iter()
            .filter(|i| i.status == CheckStatus::Error)
            .count()
    }

    pub fn log_summary(&self) {
        info!(
            os = ?self.platform.os_family,
            platform = %self.platform.pretty_name,
            arch = %self.platform.arch,
            support = ?self.platform.support_tier,
            "platform_check completed"
        );
        for note in &self.platform.notes {
            info!(platform_note = %note, "platform compatibility note");
        }
        for item in self.all_items() {
            match item.status {
                CheckStatus::Ok => info!(
                    category = %item.category,
                    check = %item.name,
                    "{}",
                    item.message
                ),
                CheckStatus::Skipped => info!(
                    category = %item.category,
                    check = %item.name,
                    status = "skipped",
                    "{}",
                    item.message
                ),
                CheckStatus::Warn => warn!(
                    category = %item.category,
                    check = %item.name,
                    remediation = item.remediation.as_deref().unwrap_or(""),
                    "{}",
                    item.message
                ),
                CheckStatus::Error => error!(
                    category = %item.category,
                    check = %item.name,
                    remediation = item.remediation.as_deref().unwrap_or(""),
                    "{}",
                    item.message
                ),
            }
        }
        info!(
            overall = %self.overall,
            warnings = self.warning_count(),
            errors = self.error_count(),
            "init preflight completed"
        );
    }

    pub fn format_human(&self) -> String {
        let mut out = String::new();
        out.push_str("================ Stannum Server Init Check ================\n");
        out.push_str(&format!(
            "Platform:  {} ({:?}, arch={}, support={:?})\n",
            self.platform.pretty_name,
            self.platform.os_family,
            self.platform.arch,
            self.platform.support_tier
        ));
        if let Some(kernel) = &self.platform.kernel_version {
            out.push_str(&format!("Kernel:    {kernel}\n"));
        }
        for note in &self.platform.notes {
            out.push_str(&format!("  [NOTE] {note}\n"));
        }
        out.push_str(&format!(
            "Overall:   {} (warnings={}, errors={})\n",
            self.overall.label(),
            self.warning_count(),
            self.error_count()
        ));
        out.push_str("-----------------------------------------------------------\n");
        for item in self.all_items() {
            out.push_str(&format!(
                "[{:5}] [{}/{}] {}\n",
                item.status.label(),
                item.category,
                item.name,
                item.message
            ));
            if let Some(fix) = &item.remediation {
                for line in fix.lines() {
                    out.push_str(&format!("        -> {line}\n"));
                }
            }
        }
        out.push_str("===========================================================\n");
        out
    }
}

#[derive(Debug)]
pub struct InitError {
    pub report: InitReport,
    pub message: String,
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for InitError {}

/// Executes the server startup preflight pipeline:
/// `init -> platform_check() -> env_check_init() -> firewall_check() & sysctl_check()`.
pub fn init(opts: &InitOptions) -> Result<InitReport, InitError> {
    let platform = platform_check();
    let env = env_check_init(&platform, opts);
    let overall = env.overall;
    let report = InitReport {
        platform,
        env,
        overall,
    };
    report.log_summary();

    if opts.strict && report.has_errors() {
        let msg = format!(
            "server init preflight failed in strict mode ({} error(s), {} warning(s))",
            report.error_count(),
            report.warning_count()
        );
        return Err(InitError {
            report,
            message: msg,
        });
    }

    Ok(report)
}

#[cfg(target_os = "windows")]
pub(crate) fn run_cmd(program: &str, args: &[&str]) -> Option<Output> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn run_cmd(program: &str, args: &[&str]) -> Option<Output> {
    Command::new(program).args(args).output().ok()
}

#[cfg(target_os = "linux")]
pub(crate) fn find_linux_binary(name: &str) -> Option<std::path::PathBuf> {
    use std::path::{Path, PathBuf};

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for dir in ["/usr/sbin", "/sbin", "/usr/bin", "/bin"] {
        let candidate = PathBuf::from(Path::new(dir)).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
