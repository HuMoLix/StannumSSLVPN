use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::Child;

use serde::{Deserialize, Serialize};
use stannum_protocol::TunnelAssignConfig;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PersistedTunnelRoutes {
    pub added_routes: Vec<(String, String)>,
    pub dns_configured_if: Option<String>,
    pub adapter_name: String,
}

/// Returns the durable recovery state file path used by the process-bound tunnel watchdog.
pub fn default_recovery_state_path() -> PathBuf {
    crate::paths::data_dir().join("active_tunnel.json")
}

fn persist_routes(state_path: &Path, data: &PersistedTunnelRoutes) {
    if let Some(parent) = state_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec(data) {
        let _ = fs::write(state_path, json);
    }
}

fn remove_persisted_state(state_path: &Path) {
    if state_path.exists() {
        let _ = fs::remove_file(state_path);
    }
}

/// Synchronously rolls back routes & DNS recorded in `active_tunnel.json` (used by startup
/// recovery, console/shutdown handlers, and the out-of-process `--tunnel-watchdog`).
pub fn rollback_persisted_routes(state_path: &Path) -> bool {
    let Ok(raw) = fs::read(state_path) else {
        return false;
    };
    let parsed = serde_json::from_slice::<PersistedTunnelRoutes>(&raw).ok();
    if let Some(data) = parsed {
        platform::rollback_persisted(&data);
    }
    remove_persisted_state(state_path);
    true
}

#[cfg(target_os = "windows")]
pub fn run_tunnel_watchdog(parent_pid: u32, state_path: &Path) {
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const INFINITE: u32 = 0xFFFF_FFFF;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut core::ffi::c_void;
        fn WaitForSingleObject(handle: *mut core::ffi::c_void, milliseconds: u32) -> u32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }

    // SAFETY: waits for the parent process object handle to signal on normal exit, crash,
    // Task Manager termination, or forced shutdown, then rolls back persisted routes/DNS.
    unsafe {
        let proc_handle = OpenProcess(SYNCHRONIZE, 0, parent_pid);
        if !proc_handle.is_null() {
            let _ = WaitForSingleObject(proc_handle, INFINITE);
            CloseHandle(proc_handle);
        }
    }
    let _ = rollback_persisted_routes(state_path);
}

#[cfg(target_os = "windows")]
fn spawn_watchdog(state_path: &Path) -> Option<Child> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe().ok()?;
    let pid = std::process::id().to_string();
    Command::new(exe)
        .args(["--tunnel-watchdog", &pid, &state_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()
}

#[cfg(not(target_os = "windows"))]
fn spawn_watchdog(_state_path: &Path) -> Option<Child> {
    None
}

/// Manages OS routes and DNS while a real TUN tunnel is active, with guaranteed rollback on
/// Drop and out-of-process cleanup if the host process is force-killed.
pub struct RouteGuard {
    rolled_back: bool,
    state_path: PathBuf,
    watchdog: Option<Child>,
    inner: platform::PlatformRouteState,
}

impl RouteGuard {
    pub fn install(
        server_ip: IpAddr,
        assign: &TunnelAssignConfig,
        if_index: Option<u32>,
        adapter_name: &str,
    ) -> Result<Self, String> {
        let state_path = default_recovery_state_path();
        let inner = platform::install(server_ip, assign, if_index, adapter_name)?;
        persist_routes(&state_path, &platform::to_persisted(&inner, adapter_name));
        let watchdog = spawn_watchdog(&state_path);
        Ok(Self {
            rolled_back: false,
            state_path,
            watchdog,
            inner,
        })
    }

    pub fn rollback(&mut self) {
        if !self.rolled_back {
            self.rolled_back = true;
            platform::rollback(&self.inner);
            remove_persisted_state(&self.state_path);
            if let Some(mut child) = self.watchdog.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl Drop for RouteGuard {
    fn drop(&mut self) {
        self.rollback();
    }
}

#[cfg(any(target_os = "windows", test))]
fn prefix_to_netmask(prefix_len: u8) -> String {
    if prefix_len == 0 {
        return "0.0.0.0".to_string();
    }
    let mask = if prefix_len >= 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - prefix_len)
    };
    std::net::Ipv4Addr::from(mask).to_string()
}

#[cfg(any(target_os = "windows", test))]
fn parse_cidr(cidr: &str) -> Option<(String, String)> {
    let (ip, pref) = cidr.split_once('/')?;
    let p: u8 = pref.parse().ok()?;
    if p > 32 {
        return None;
    }
    Some((ip.to_string(), prefix_to_netmask(p)))
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::net::Ipv4Addr;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[derive(Default)]
    pub struct PlatformRouteState {
        pub added_routes: Vec<(String, String)>, // (dest, mask)
        pub dns_configured_if: Option<String>,
    }

    pub fn to_persisted(state: &PlatformRouteState, adapter_name: &str) -> PersistedTunnelRoutes {
        PersistedTunnelRoutes {
            added_routes: state.added_routes.clone(),
            dns_configured_if: state.dns_configured_if.clone(),
            adapter_name: adapter_name.to_string(),
        }
    }

    fn run_hidden(program: &str, args: &[&str]) -> bool {
        Command::new(program)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn detect_default_gateway() -> Option<String> {
        let out = Command::new("route")
            .args(["print", "-4", "0.0.0.0"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 && cols[0] == "0.0.0.0" && cols[1] == "0.0.0.0" {
                if cols[2].parse::<Ipv4Addr>().is_ok() {
                    return Some(cols[2].to_string());
                }
            }
        }
        None
    }

    pub fn install(
        server_ip: IpAddr,
        assign: &TunnelAssignConfig,
        if_index: Option<u32>,
        adapter_name: &str,
    ) -> Result<PlatformRouteState, String> {
        let mut state = PlatformRouteState::default();
        let if_str = if_index.map(|i| i.to_string());

        if server_ip.is_loopback() {
            for cidr in &assign.routes {
                if let Some((net, mask)) = parse_cidr(cidr) {
                    let mut args = vec!["add", &net, "mask", &mask, &assign.gateway_ip, "metric", "5"];
                    if let Some(ref idx) = if_str {
                        args.push("IF");
                        args.push(idx);
                    }
                    if run_hidden("route", &args) {
                        state.added_routes.push((net, mask));
                    }
                }
            }
            return Ok(state);
        }

        if let (IpAddr::V4(srv_v4), Some(phys_gw)) = (server_ip, detect_default_gateway()) {
            let srv_str = srv_v4.to_string();
            let args = ["add", &srv_str, "mask", "255.255.255.255", &phys_gw, "metric", "1"];
            if run_hidden("route", &args) {
                state.added_routes.push((srv_str, "255.255.255.255".to_string()));
            }
        }

        for (dest, mask) in [("0.0.0.0", "128.0.0.0"), ("128.0.0.0", "128.0.0.0")] {
            let mut args = vec!["add", dest, "mask", mask, &assign.gateway_ip, "metric", "5"];
            if let Some(ref idx) = if_str {
                args.push("IF");
                args.push(idx);
            }
            if run_hidden("route", &args) {
                state.added_routes.push((dest.to_string(), mask.to_string()));
            }
        }

        if let Some(primary_dns) = assign.dns_servers.first() {
            let name_arg = format!("name={adapter_name}");
            let addr_arg = format!("addr={primary_dns}");
            let _ = run_hidden(
                "netsh",
                &["interface", "ip", "set", "dns", &name_arg, "static", &addr_arg, "validate=no"],
            );
            for (idx, dns) in assign.dns_servers.iter().enumerate().skip(1) {
                let addr_arg = format!("addr={dns}");
                let idx_arg = format!("index={}", idx + 1);
                let _ = run_hidden(
                    "netsh",
                    &["interface", "ip", "add", "dns", &name_arg, &addr_arg, &idx_arg, "validate=no"],
                );
            }
            state.dns_configured_if = Some(adapter_name.to_string());
        }

        Ok(state)
    }

    pub fn rollback(state: &PlatformRouteState) {
        for (dest, mask) in state.added_routes.iter().rev() {
            let _ = run_hidden("route", &["delete", dest, "mask", mask]);
        }
        if let Some(adapter_name) = &state.dns_configured_if {
            let name_arg = format!("name={adapter_name}");
            let _ = run_hidden("netsh", &["interface", "ip", "set", "dns", &name_arg, "dhcp"]);
        }
    }

    pub fn rollback_persisted(data: &PersistedTunnelRoutes) {
        for (dest, mask) in data.added_routes.iter().rev() {
            let _ = run_hidden("route", &["delete", dest, "mask", mask]);
        }
        if let Some(adapter_name) = &data.dns_configured_if {
            let name_arg = format!("name={adapter_name}");
            let _ = run_hidden("netsh", &["interface", "ip", "set", "dns", &name_arg, "dhcp"]);
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::process::Command;

    #[derive(Default)]
    pub struct PlatformRouteState {
        pub added_cidrs: Vec<String>,
    }

    pub fn to_persisted(state: &PlatformRouteState, adapter_name: &str) -> PersistedTunnelRoutes {
        PersistedTunnelRoutes {
            added_routes: state
                .added_cidrs
                .iter()
                .map(|c| (c.clone(), String::new()))
                .collect(),
            dns_configured_if: None,
            adapter_name: adapter_name.to_string(),
        }
    }

    pub fn install(
        server_ip: IpAddr,
        assign: &TunnelAssignConfig,
        _if_index: Option<u32>,
        adapter_name: &str,
    ) -> Result<PlatformRouteState, String> {
        let mut state = PlatformRouteState::default();
        if server_ip.is_loopback() {
            for cidr in &assign.routes {
                if Command::new("ip")
                    .args(["route", "replace", cidr, "dev", adapter_name])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
                {
                    state.added_cidrs.push(cidr.clone());
                }
            }
            return Ok(state);
        }
        for cidr in ["0.0.0.0/1", "128.0.0.0/1"] {
            if Command::new("ip")
                .args(["route", "replace", cidr, "via", &assign.gateway_ip, "dev", adapter_name])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                state.added_cidrs.push(cidr.to_string());
            }
        }
        Ok(state)
    }

    pub fn rollback(state: &PlatformRouteState) {
        for cidr in state.added_cidrs.iter().rev() {
            let _ = Command::new("ip").args(["route", "del", cidr]).status();
        }
    }

    pub fn rollback_persisted(data: &PersistedTunnelRoutes) {
        for (cidr, _) in data.added_routes.iter().rev() {
            let _ = Command::new("ip").args(["route", "del", cidr]).status();
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::process::Command;

    #[derive(Default)]
    pub struct PlatformRouteState {
        pub added_nets: Vec<String>,
    }

    pub fn to_persisted(state: &PlatformRouteState, adapter_name: &str) -> PersistedTunnelRoutes {
        PersistedTunnelRoutes {
            added_routes: state
                .added_nets
                .iter()
                .map(|c| (c.clone(), String::new()))
                .collect(),
            dns_configured_if: None,
            adapter_name: adapter_name.to_string(),
        }
    }

    pub fn install(
        server_ip: IpAddr,
        assign: &TunnelAssignConfig,
        _if_index: Option<u32>,
        _adapter_name: &str,
    ) -> Result<PlatformRouteState, String> {
        let mut state = PlatformRouteState::default();
        let targets: Vec<String> = if server_ip.is_loopback() {
            assign.routes.clone()
        } else {
            vec!["0.0.0.0/1".to_string(), "128.0.0.0/1".to_string()]
        };
        for cidr in targets {
            if Command::new("route")
                .args(["-n", "add", "-net", &cidr, &assign.gateway_ip])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                state.added_nets.push(cidr);
            }
        }
        Ok(state)
    }

    pub fn rollback(state: &PlatformRouteState) {
        for cidr in state.added_nets.iter().rev() {
            let _ = Command::new("route")
                .args(["-n", "delete", "-net", cidr])
                .status();
        }
    }

    pub fn rollback_persisted(data: &PersistedTunnelRoutes) {
        for (cidr, _) in data.added_routes.iter().rev() {
            let _ = Command::new("route")
                .args(["-n", "delete", "-net", cidr])
                .status();
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod platform {
    use super::*;

    #[derive(Default)]
    pub struct PlatformRouteState;

    pub fn to_persisted(_state: &PlatformRouteState, adapter_name: &str) -> PersistedTunnelRoutes {
        PersistedTunnelRoutes {
            added_routes: Vec::new(),
            dns_configured_if: None,
            adapter_name: adapter_name.to_string(),
        }
    }

    pub fn install(
        _server_ip: IpAddr,
        _assign: &TunnelAssignConfig,
        _if_index: Option<u32>,
        _adapter_name: &str,
    ) -> Result<PlatformRouteState, String> {
        Ok(PlatformRouteState)
    }

    pub fn rollback(_state: &PlatformRouteState) {}
    pub fn rollback_persisted(_data: &PersistedTunnelRoutes) {}
}
