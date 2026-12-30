use std::net::IpAddr;

use stannum_protocol::TunnelAssignConfig;

/// Manages OS routes and DNS while a real TUN tunnel is active, with guaranteed rollback on Drop.
pub struct RouteGuard {
    rolled_back: bool,
    inner: platform::PlatformRouteState,
}

impl RouteGuard {
    pub fn install(
        server_ip: IpAddr,
        assign: &TunnelAssignConfig,
        if_index: Option<u32>,
        adapter_name: &str,
    ) -> Result<Self, String> {
        let inner = platform::install(server_ip, assign, if_index, adapter_name)?;
        Ok(Self {
            rolled_back: false,
            inner,
        })
    }

    pub fn rollback(&mut self) {
        if !self.rolled_back {
            self.rolled_back = true;
            platform::rollback(&self.inner);
        }
    }
}

impl Drop for RouteGuard {
    fn drop(&mut self) {
        self.rollback();
    }
}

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
        added_routes: Vec<(String, String)>, // (dest, mask)
        dns_configured_if: Option<String>,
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

        // For loopback testing, only route virtual VPN subnet(s) so host internet is never hijacked.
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

        // For remote servers: install host bypass route first so encrypted tunnel traffic avoids looping.
        if let (IpAddr::V4(srv_v4), Some(phys_gw)) = (server_ip, detect_default_gateway()) {
            let srv_str = srv_v4.to_string();
            let args = ["add", &srv_str, "mask", "255.255.255.255", &phys_gw, "metric", "1"];
            if run_hidden("route", &args) {
                state.added_routes.push((srv_str, "255.255.255.255".to_string()));
            }
        }

        // Safe split-default routes (take precedence over 0.0.0.0/0 without deleting user's real default route).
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

        // Configure DNS on the TUN adapter only when non-loopback.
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
            let _ = run_hidden(
                "netsh",
                &["interface", "ip", "set", "dns", &name_arg, "dhcp"],
            );
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::process::Command;

    #[derive(Default)]
    pub struct PlatformRouteState {
        added_cidrs: Vec<String>,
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
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::process::Command;

    #[derive(Default)]
    pub struct PlatformRouteState {
        added_nets: Vec<String>,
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
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod platform {
    use super::*;

    #[derive(Default)]
    pub struct PlatformRouteState;

    pub fn install(
        _server_ip: IpAddr,
        _assign: &TunnelAssignConfig,
        _if_index: Option<u32>,
        _adapter_name: &str,
    ) -> Result<PlatformRouteState, String> {
        Ok(PlatformRouteState)
    }

    pub fn rollback(_state: &PlatformRouteState) {}
}
