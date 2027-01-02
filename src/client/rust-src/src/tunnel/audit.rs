use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use stannum_protocol::{ClientTelemetryReport, FlowAuditSample};

const MAX_FLOWS_PER_REPORT: usize = 48;
const SOCKET_TABLE_CACHE_TTL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlowKey {
    pub proto: u8,
    pub local_ip: Ipv4Addr,
    pub local_port: u16,
    pub remote_ip: Ipv4Addr,
    pub remote_port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedIpFlow {
    pub proto: u8,
    pub src_ip: Ipv4Addr,
    pub src_port: u16,
    pub dst_ip: Ipv4Addr,
    pub dst_port: u16,
}

#[derive(Debug, Clone)]
struct PendingFlow {
    app_name: String,
    pid: u32,
    rx_bytes: u64,
    tx_bytes: u64,
    cpu_tenths: u16,
    mem_mb: u32,
    last_seen_unix: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HostResourceSnapshot {
    pub cpu_tenths: u16,
    pub mem_used_mb: u32,
    pub mem_total_mb: u32,
}

#[derive(Debug, Clone)]
struct ProcessSample {
    app_name: String,
    cpu_tenths: u16,
    mem_mb: u32,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn proto_label(proto: u8) -> String {
    match proto {
        6 => "TCP".to_string(),
        17 => "UDP".to_string(),
        1 => "ICMP".to_string(),
        other => format!("IP-{other}"),
    }
}

fn format_endpoint(ip: Ipv4Addr, port: u16) -> String {
    if port > 0 {
        format!("{ip}:{port}")
    } else {
        ip.to_string()
    }
}

/// Parses an IPv4 packet header (and TCP/UDP ports when present).
pub fn parse_ipv4_flow(pkt: &[u8]) -> Option<ParsedIpFlow> {
    if pkt.len() < 20 {
        return None;
    }
    let version = pkt[0] >> 4;
    if version != 4 {
        return None;
    }
    let ihl = ((pkt[0] & 0x0f) as usize) * 4;
    if ihl < 20 || pkt.len() < ihl {
        return None;
    }
    let proto = pkt[9];
    let src_ip = Ipv4Addr::new(pkt[12], pkt[13], pkt[14], pkt[15]);
    let dst_ip = Ipv4Addr::new(pkt[16], pkt[17], pkt[18], pkt[19]);
    let (src_port, dst_port) = if matches!(proto, 6 | 17) && pkt.len() >= ihl + 4 {
        (
            u16::from_be_bytes([pkt[ihl], pkt[ihl + 1]]),
            u16::from_be_bytes([pkt[ihl + 2], pkt[ihl + 3]]),
        )
    } else {
        (0, 0)
    };
    Some(ParsedIpFlow {
        proto,
        src_ip,
        src_port,
        dst_ip,
        dst_port,
    })
}

/// Tracks per-flow traffic deltas between telemetry flushes and attributes each flow to the
/// owning local application, PID, CPU usage, and memory footprint.
pub struct FlowAuditCollector {
    flows: HashMap<FlowKey, PendingFlow>,
    sampler: PlatformSampler,
}

impl Default for FlowAuditCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl FlowAuditCollector {
    pub fn new() -> Self {
        Self {
            flows: HashMap::new(),
            sampler: PlatformSampler::new(),
        }
    }

    pub fn record_outbound(&mut self, batch: &[Bytes]) {
        if batch.is_empty() {
            return;
        }
        let ts = now_unix_secs();
        for pkt in batch {
            let Some(parsed) = parse_ipv4_flow(pkt) else {
                continue;
            };
            let key = FlowKey {
                proto: parsed.proto,
                local_ip: parsed.src_ip,
                local_port: parsed.src_port,
                remote_ip: parsed.dst_ip,
                remote_port: parsed.dst_port,
            };
            self.record_flow_bytes(key, 0, pkt.len() as u64, ts);
        }
    }

    pub fn record_inbound(&mut self, batch: &[Bytes]) {
        if batch.is_empty() {
            return;
        }
        let ts = now_unix_secs();
        for pkt in batch {
            let Some(parsed) = parse_ipv4_flow(pkt) else {
                continue;
            };
            let key = FlowKey {
                proto: parsed.proto,
                local_ip: parsed.dst_ip,
                local_port: parsed.dst_port,
                remote_ip: parsed.src_ip,
                remote_port: parsed.src_port,
            };
            self.record_flow_bytes(key, pkt.len() as u64, 0, ts);
        }
    }

    fn record_flow_bytes(&mut self, key: FlowKey, rx: u64, tx: u64, ts: u64) {
        if let Some(existing) = self.flows.get_mut(&key) {
            existing.rx_bytes = existing.rx_bytes.saturating_add(rx);
            existing.tx_bytes = existing.tx_bytes.saturating_add(tx);
            existing.last_seen_unix = ts;
            return;
        }

        let (pid, app_name, cpu_tenths, mem_mb) = self.resolve_owner(key);
        self.flows.insert(
            key,
            PendingFlow {
                app_name,
                pid,
                rx_bytes: rx,
                tx_bytes: tx,
                cpu_tenths,
                mem_mb,
                last_seen_unix: ts,
            },
        );
    }

    fn resolve_owner(&mut self, key: FlowKey) -> (u32, String, u16, u32) {
        if key.proto == 1 {
            return (0, "ICMP".to_string(), 0, 0);
        }
        if matches!(key.proto, 6 | 17) {
            if let Some(pid) = self.sampler.lookup_pid(key) {
                if let Some(info) = self.sampler.sample_process(pid) {
                    return (pid, info.app_name, info.cpu_tenths, info.mem_mb);
                }
                return (pid, format!("pid:{pid}"), 0, 0);
            }
        }
        (0, proto_label(key.proto), 0, 0)
    }

    /// Snapshots host CPU/memory and drains accumulated flow samples (top 48 by total bytes).
    pub fn drain_report(&mut self) -> ClientTelemetryReport {
        let ts = now_unix_secs();
        let host = self.sampler.sample_host();

        let mut pid_cache: HashMap<u32, ProcessSample> = HashMap::new();
        let mut drained: Vec<(u64, FlowAuditSample)> = Vec::with_capacity(self.flows.len());
        for (key, mut flow) in self.flows.drain() {
            if flow.pid > 0 {
                let sample = pid_cache
                    .entry(flow.pid)
                    .or_insert_with(|| {
                        self.sampler.sample_process(flow.pid).unwrap_or(ProcessSample {
                            app_name: flow.app_name.clone(),
                            cpu_tenths: flow.cpu_tenths,
                            mem_mb: flow.mem_mb,
                        })
                    });
                if !sample.app_name.is_empty() {
                    flow.app_name = sample.app_name.clone();
                }
                flow.cpu_tenths = sample.cpu_tenths;
                if sample.mem_mb > 0 {
                    flow.mem_mb = sample.mem_mb;
                }
            }
            let total = flow.rx_bytes.saturating_add(flow.tx_bytes);
            if total == 0 {
                continue;
            }
            drained.push((
                total,
                FlowAuditSample {
                    ts_unix: if flow.last_seen_unix > 0 {
                        flow.last_seen_unix
                    } else {
                        ts
                    },
                    app_name: flow.app_name,
                    pid: flow.pid,
                    protocol: proto_label(key.proto),
                    src_ip: format_endpoint(key.local_ip, key.local_port),
                    dst_ip: format_endpoint(key.remote_ip, key.remote_port),
                    rx_bytes: flow.rx_bytes,
                    tx_bytes: flow.tx_bytes,
                    cpu_tenths: flow.cpu_tenths,
                    mem_mb: flow.mem_mb,
                },
            ));
        }

        drained.sort_by(|a, b| b.0.cmp(&a.0));
        drained.truncate(MAX_FLOWS_PER_REPORT);
        let flows = drained.into_iter().map(|(_, s)| s).collect();

        ClientTelemetryReport {
            ts_unix: ts,
            client_cpu_tenths: host.cpu_tenths,
            client_mem_used_mb: host.mem_used_mb,
            client_mem_total_mb: host.mem_total_mb,
            flows,
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::ffi::c_void;

    const AF_INET: u32 = 2;
    const TCP_TABLE_OWNER_PID_ALL: u32 = 5;
    const UDP_TABLE_OWNER_PID: u32 = 1;
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    impl FileTime {
        fn to_u64(self) -> u64 {
            ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
        }
    }

    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MibTcpRowOwnerPid {
        dw_state: u32,
        dw_local_addr: u32,
        dw_local_port: u32,
        dw_remote_addr: u32,
        dw_remote_port: u32,
        dw_owning_pid: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MibUdpRowOwnerPid {
        dw_local_addr: u32,
        dw_local_port: u32,
        dw_owning_pid: u32,
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetExtendedTcpTable(
            p_tcp_table: *mut c_void,
            pdw_size: *mut u32,
            b_order: i32,
            ul_af: u32,
            table_class: u32,
            reserved: u32,
        ) -> u32;

        fn GetExtendedUdpTable(
            p_udp_table: *mut c_void,
            pdw_size: *mut u32,
            b_order: i32,
            ul_af: u32,
            table_class: u32,
            reserved: u32,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(
            lp_idle_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32)
            -> *mut c_void;
        fn QueryFullProcessImageNameW(
            h_process: *mut c_void,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> i32;
        fn GetProcessTimes(
            h_process: *mut c_void,
            lp_creation_time: *mut FileTime,
            lp_exit_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
        fn K32GetProcessMemoryInfo(
            h_process: *mut c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    #[derive(Default)]
    struct SocketTables {
        tcp_exact: HashMap<(u16, Ipv4Addr, u16), u32>,
        tcp_by_port: HashMap<u16, u32>,
        udp_exact: HashMap<(Ipv4Addr, u16), u32>,
        udp_by_port: HashMap<u16, u32>,
    }

    fn port_from_mib(raw: u32) -> u16 {
        u16::from_be((raw & 0xffff) as u16)
    }

    fn ipv4_from_mib(raw: u32) -> Ipv4Addr {
        let bytes = raw.to_ne_bytes();
        Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3])
    }

    fn load_tcp_rows(out: &mut SocketTables) {
        let mut size: u32 = 0;
        // SAFETY: probe buffer size with null pointer.
        let rc = unsafe {
            GetExtendedTcpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                AF_INET,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc != ERROR_INSUFFICIENT_BUFFER && rc != 0 {
            return;
        }
        let mut buf = vec![0u8; (size as usize).saturating_add(256)];
        let mut buf_len = buf.len() as u32;
        // SAFETY: buffer is writable and sized to buf_len.
        let rc2 = unsafe {
            GetExtendedTcpTable(
                buf.as_mut_ptr() as *mut c_void,
                &mut buf_len,
                0,
                AF_INET,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc2 != 0 || buf_len < 4 {
            return;
        }
        let count = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        let row_size = std::mem::size_of::<MibTcpRowOwnerPid>();
        let max_rows = (buf.len().saturating_sub(4)) / row_size;
        let take = count.min(max_rows);
        for i in 0..take {
            let offset = 4 + i * row_size;
            // SAFETY: unaligned read within validated slice bounds.
            let row: MibTcpRowOwnerPid =
                unsafe { std::ptr::read_unaligned(buf.as_ptr().add(offset) as *const _) };
            if row.dw_owning_pid == 0 {
                continue;
            }
            let local_port = port_from_mib(row.dw_local_port);
            let remote_ip = ipv4_from_mib(row.dw_remote_addr);
            let remote_port = port_from_mib(row.dw_remote_port);
            out.tcp_exact
                .insert((local_port, remote_ip, remote_port), row.dw_owning_pid);
            out.tcp_by_port
                .entry(local_port)
                .or_insert(row.dw_owning_pid);
        }
    }

    fn load_udp_rows(out: &mut SocketTables) {
        let mut size: u32 = 0;
        // SAFETY: probe buffer size with null pointer.
        let rc = unsafe {
            GetExtendedUdpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                AF_INET,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if rc != ERROR_INSUFFICIENT_BUFFER && rc != 0 {
            return;
        }
        let mut buf = vec![0u8; (size as usize).saturating_add(256)];
        let mut buf_len = buf.len() as u32;
        // SAFETY: buffer is writable and sized to buf_len.
        let rc2 = unsafe {
            GetExtendedUdpTable(
                buf.as_mut_ptr() as *mut c_void,
                &mut buf_len,
                0,
                AF_INET,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if rc2 != 0 || buf_len < 4 {
            return;
        }
        let count = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        let row_size = std::mem::size_of::<MibUdpRowOwnerPid>();
        let max_rows = (buf.len().saturating_sub(4)) / row_size;
        let take = count.min(max_rows);
        for i in 0..take {
            let offset = 4 + i * row_size;
            // SAFETY: unaligned read within validated slice bounds.
            let row: MibUdpRowOwnerPid =
                unsafe { std::ptr::read_unaligned(buf.as_ptr().add(offset) as *const _) };
            if row.dw_owning_pid == 0 {
                continue;
            }
            let local_ip = ipv4_from_mib(row.dw_local_addr);
            let local_port = port_from_mib(row.dw_local_port);
            out.udp_exact.insert((local_ip, local_port), row.dw_owning_pid);
            out.udp_by_port
                .entry(local_port)
                .or_insert(row.dw_owning_pid);
        }
    }

    pub struct PlatformSampler {
        prev_sys_times: Option<(u64, u64)>, // (idle, total)
        prev_proc_times: HashMap<u32, (Instant, u64)>,
        proc_names: HashMap<u32, String>,
        cached_tables: Option<(Instant, SocketTables)>,
        logical_cpus: u64,
    }

    impl PlatformSampler {
        pub fn new() -> Self {
            let mut s = Self {
                prev_sys_times: None,
                prev_proc_times: HashMap::new(),
                proc_names: HashMap::new(),
                cached_tables: None,
                logical_cpus: std::thread::available_parallelism()
                    .map(|n| n.get() as u64)
                    .unwrap_or(1)
                    .max(1),
            };
            let _ = s.sample_host();
            s
        }

        fn refresh_tables(&mut self) {
            let mut tables = SocketTables::default();
            load_tcp_rows(&mut tables);
            load_udp_rows(&mut tables);
            self.cached_tables = Some((Instant::now(), tables));
        }

        fn find_in_cache(&self, key: FlowKey) -> Option<u32> {
            let (_, tables) = self.cached_tables.as_ref()?;
            match key.proto {
                6 => tables
                    .tcp_exact
                    .get(&(key.local_port, key.remote_ip, key.remote_port))
                    .copied()
                    .or_else(|| tables.tcp_by_port.get(&key.local_port).copied()),
                17 => tables
                    .udp_exact
                    .get(&(key.local_ip, key.local_port))
                    .copied()
                    .or_else(|| tables.udp_exact.get(&(Ipv4Addr::UNSPECIFIED, key.local_port)).copied())
                    .or_else(|| tables.udp_by_port.get(&key.local_port).copied()),
                _ => None,
            }
        }

        pub fn lookup_pid(&mut self, key: FlowKey) -> Option<u32> {
            let stale = self
                .cached_tables
                .as_ref()
                .map(|(t, _)| t.elapsed() >= SOCKET_TABLE_CACHE_TTL)
                .unwrap_or(true);
            if stale {
                self.refresh_tables();
            }
            if let Some(pid) = self.find_in_cache(key) {
                return Some(pid);
            }
            // Refresh once immediately on miss so short-lived CLI processes (e.g. curl.exe) are caught.
            if !stale {
                self.refresh_tables();
                return self.find_in_cache(key);
            }
            None
        }

        pub fn sample_host(&mut self) -> HostResourceSnapshot {
            let mut idle = FileTime {
                dw_low_date_time: 0,
                dw_high_date_time: 0,
            };
            let mut kernel = idle;
            let mut user = idle;
            let mut cpu_tenths: u16 = 0;
            // SAFETY: valid stack pointers for output FILETIMEs.
            if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
                let idle_ticks = idle.to_u64();
                let total_ticks = kernel.to_u64().saturating_add(user.to_u64());
                if let Some((prev_idle, prev_total)) = self.prev_sys_times {
                    let dt = total_ticks.saturating_sub(prev_total);
                    let di = idle_ticks.saturating_sub(prev_idle);
                    if dt > 0 {
                        let busy = dt.saturating_sub(di);
                        let tenths = ((busy as f64 / dt as f64) * 1000.0).round() as u64;
                        cpu_tenths = tenths.min(1000) as u16;
                    }
                }
                self.prev_sys_times = Some((idle_ticks, total_ticks));
            }

            let mut mem = MemoryStatusEx {
                dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
                dw_memory_load: 0,
                ull_total_phys: 0,
                ull_avail_phys: 0,
                ull_total_page_file: 0,
                ull_avail_page_file: 0,
                ull_total_virtual: 0,
                ull_avail_virtual: 0,
                ull_avail_extended_virtual: 0,
            };
            let mut mem_total_mb = 0u32;
            let mut mem_used_mb = 0u32;
            // SAFETY: dw_length initialized to exact struct size.
            if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
                let total = mem.ull_total_phys / (1024 * 1024);
                let used = mem.ull_total_phys.saturating_sub(mem.ull_avail_phys) / (1024 * 1024);
                mem_total_mb = total.min(u32::MAX as u64) as u32;
                mem_used_mb = used.min(u32::MAX as u64) as u32;
            }

            HostResourceSnapshot {
                cpu_tenths,
                mem_used_mb,
                mem_total_mb,
            }
        }

        pub fn sample_process(&mut self, pid: u32) -> Option<ProcessSample> {
            if pid == 0 {
                return None;
            }
            if pid == 4 {
                return Some(ProcessSample {
                    app_name: "System".to_string(),
                    cpu_tenths: 0,
                    mem_mb: 0,
                });
            }
            // SAFETY: Win32 handle opened with minimal query access and closed before returning.
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if handle.is_null() {
                let cached_name = self.proc_names.get(&pid).cloned()?;
                return Some(ProcessSample {
                    app_name: cached_name,
                    cpu_tenths: 0,
                    mem_mb: 0,
                });
            }

            let mut app_name = self.proc_names.get(&pid).cloned().unwrap_or_default();
            if app_name.is_empty() {
                let mut wide = vec![0u16; 512];
                let mut len = wide.len() as u32;
                // SAFETY: wide buffer is writable with capacity `len`.
                if unsafe { QueryFullProcessImageNameW(handle, 0, wide.as_mut_ptr(), &mut len) }
                    != 0
                    && len > 0
                {
                    let full = String::from_utf16_lossy(&wide[..len as usize]);
                    app_name = full
                        .rsplit(['\\', '/'])
                        .next()
                        .unwrap_or(&full)
                        .to_string();
                    self.proc_names.insert(pid, app_name.clone());
                } else {
                    app_name = format!("pid:{pid}");
                }
            }

            let mut mem_mb = 0u32;
            let mut counters = ProcessMemoryCounters {
                cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                page_fault_count: 0,
                peak_working_set_size: 0,
                working_set_size: 0,
                quota_peak_paged_pool_usage: 0,
                quota_paged_pool_usage: 0,
                quota_peak_non_paged_pool_usage: 0,
                quota_non_paged_pool_usage: 0,
                pagefile_usage: 0,
                peak_pagefile_usage: 0,
            };
            // SAFETY: handle valid and cb initialized to struct size.
            if unsafe { K32GetProcessMemoryInfo(handle, &mut counters, counters.cb) } != 0
                && counters.working_set_size > 0
            {
                let mb = counters.working_set_size / (1024 * 1024);
                mem_mb = mb.max(1).min(u32::MAX as usize) as u32;
            }

            let mut creation = FileTime {
                dw_low_date_time: 0,
                dw_high_date_time: 0,
            };
            let mut exit = creation;
            let mut kernel = creation;
            let mut user = creation;
            let mut cpu_tenths: u16 = 0;
            // SAFETY: valid handle and stack output pointers.
            if unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
                != 0
            {
                let total_100ns = kernel.to_u64().saturating_add(user.to_u64());
                let now = Instant::now();
                if let Some((prev_at, prev_100ns)) =
                    self.prev_proc_times.insert(pid, (now, total_100ns))
                {
                    let elapsed_100ns = now.duration_since(prev_at).as_nanos() / 100;
                    let denom = elapsed_100ns.saturating_mul(self.logical_cpus as u128);
                    if denom > 0 {
                        let delta = total_100ns.saturating_sub(prev_100ns) as u128;
                        let tenths = ((delta as f64 / denom as f64) * 1000.0).round() as u64;
                        cpu_tenths = tenths.min(1000) as u16;
                    }
                }
            }

            // SAFETY: handle was returned non-null by OpenProcess.
            unsafe {
                let _ = CloseHandle(handle);
            }

            if self.proc_names.len() > 512 {
                self.proc_names.clear();
            }
            if self.prev_proc_times.len() > 512 {
                self.prev_proc_times.clear();
            }

            Some(ProcessSample {
                app_name,
                cpu_tenths,
                mem_mb,
            })
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::fs;

    #[derive(Default)]
    struct SocketInodes {
        tcp_exact: HashMap<(u16, Ipv4Addr, u16), u64>,
        tcp_by_port: HashMap<u16, u64>,
        udp_by_port: HashMap<u16, u64>,
    }

    fn parse_proc_addr_port(token: &str) -> Option<(Ipv4Addr, u16)> {
        let (ip_hex, port_hex) = token.split_once(':')?;
        let ip_num = u32::from_str_radix(ip_hex, 16).ok()?;
        let bytes = ip_num.to_ne_bytes();
        let ip = Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]);
        let port = u16::from_str_radix(port_hex, 16).ok()?;
        Some((ip, port))
    }

    fn parse_proc_net(path: &str, is_tcp: bool, out: &mut SocketInodes) {
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 10 {
                continue;
            }
            let (Some((_, lport)), Some((rip, rport)), Ok(inode)) = (
                parse_proc_addr_port(cols[1]),
                parse_proc_addr_port(cols[2]),
                cols[9].parse::<u64>(),
            ) else {
                continue;
            };
            if inode == 0 {
                continue;
            }
            if is_tcp {
                out.tcp_exact.insert((lport, rip, rport), inode);
                out.tcp_by_port.entry(lport).or_insert(inode);
            } else {
                out.udp_by_port.entry(lport).or_insert(inode);
            }
        }
    }

    fn find_pid_by_inode(inode: u64) -> Option<u32> {
        let target = format!("socket:[{inode}]");
        let entries = fs::read_dir("/proc").ok()?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid_str) = name.to_str() else {
                continue;
            };
            let Ok(pid) = pid_str.parse::<u32>() else {
                continue;
            };
            let fd_dir = entry.path().join("fd");
            let Ok(fds) = fs::read_dir(fd_dir) else {
                continue;
            };
            for fd in fds.flatten() {
                if let Ok(link) = fs::read_link(fd.path()) {
                    if link.to_string_lossy() == target {
                        return Some(pid);
                    }
                }
            }
        }
        None
    }

    pub struct PlatformSampler {
        prev_sys: Option<(u64, u64)>,
        cached_tables: Option<(Instant, SocketInodes)>,
        inode_pid: HashMap<u64, u32>,
    }

    impl PlatformSampler {
        pub fn new() -> Self {
            let mut s = Self {
                prev_sys: None,
                cached_tables: None,
                inode_pid: HashMap::new(),
            };
            let _ = s.sample_host();
            s
        }

        fn refresh_tables(&mut self) {
            let mut tables = SocketInodes::default();
            parse_proc_net("/proc/net/tcp", true, &mut tables);
            parse_proc_net("/proc/net/udp", false, &mut tables);
            self.cached_tables = Some((Instant::now(), tables));
        }

        pub fn lookup_pid(&mut self, key: FlowKey) -> Option<u32> {
            let stale = self
                .cached_tables
                .as_ref()
                .map(|(t, _)| t.elapsed() >= SOCKET_TABLE_CACHE_TTL)
                .unwrap_or(true);
            if stale {
                self.refresh_tables();
            }
            let inode = {
                let (_, tables) = self.cached_tables.as_ref()?;
                match key.proto {
                    6 => tables
                        .tcp_exact
                        .get(&(key.local_port, key.remote_ip, key.remote_port))
                        .copied()
                        .or_else(|| tables.tcp_by_port.get(&key.local_port).copied()),
                    17 => tables.udp_by_port.get(&key.local_port).copied(),
                    _ => None,
                }
            }?;
            if let Some(&pid) = self.inode_pid.get(&inode) {
                return Some(pid);
            }
            let pid = find_pid_by_inode(inode)?;
            if self.inode_pid.len() > 512 {
                self.inode_pid.clear();
            }
            self.inode_pid.insert(inode, pid);
            Some(pid)
        }

        pub fn sample_host(&mut self) -> HostResourceSnapshot {
            let mut cpu_tenths = 0u16;
            if let Ok(stat) = fs::read_to_string("/proc/stat") {
                if let Some(first) = stat.lines().next() {
                    let vals: Vec<u64> = first
                        .split_whitespace()
                        .skip(1)
                        .filter_map(|v| v.parse::<u64>().ok())
                        .collect();
                    if vals.len() >= 4 {
                        let total: u64 = vals.iter().sum();
                        let idle = vals[3].saturating_add(vals.get(4).copied().unwrap_or(0));
                        if let Some((prev_idle, prev_total)) = self.prev_sys {
                            let dt = total.saturating_sub(prev_total);
                            let di = idle.saturating_sub(prev_idle);
                            if dt > 0 {
                                let busy = dt.saturating_sub(di);
                                cpu_tenths = ((busy as f64 / dt as f64) * 1000.0)
                                    .round()
                                    .min(1000.0) as u16;
                            }
                        }
                        self.prev_sys = Some((idle, total));
                    }
                }
            }

            let mut total_kb = 0u64;
            let mut avail_kb = 0u64;
            if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
                for line in meminfo.lines() {
                    if let Some(rest) = line.strip_prefix("MemTotal:") {
                        total_kb = rest
                            .split_whitespace()
                            .next()
                            .and_then(|v| v.parse::<u64>().ok())
                            .unwrap_or(0);
                    } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                        avail_kb = rest
                            .split_whitespace()
                            .next()
                            .and_then(|v| v.parse::<u64>().ok())
                            .unwrap_or(0);
                    }
                }
            }
            let mem_total_mb = (total_kb / 1024).min(u32::MAX as u64) as u32;
            let mem_used_mb = (total_kb.saturating_sub(avail_kb) / 1024).min(u32::MAX as u64) as u32;

            HostResourceSnapshot {
                cpu_tenths,
                mem_used_mb,
                mem_total_mb,
            }
        }

        pub fn sample_process(&mut self, pid: u32) -> Option<ProcessSample> {
            let comm = fs::read_to_string(format!("/proc/{pid}/comm"))
                .ok()?
                .trim()
                .to_string();
            let mut mem_mb = 0u32;
            if let Ok(statm) = fs::read_to_string(format!("/proc/{pid}/statm")) {
                if let Some(rss_pages) = statm
                    .split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<u64>().ok())
                {
                    let bytes = rss_pages.saturating_mul(4096);
                    if bytes > 0 {
                        mem_mb = (bytes / (1024 * 1024)).max(1).min(u32::MAX as u64) as u32;
                    }
                }
            }
            Some(ProcessSample {
                app_name: if comm.is_empty() {
                    format!("pid:{pid}")
                } else {
                    comm
                },
                cpu_tenths: 0,
                mem_mb,
            })
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod platform {
    use super::*;

    pub struct PlatformSampler;

    impl PlatformSampler {
        pub fn new() -> Self {
            Self
        }

        pub fn lookup_pid(&mut self, _key: FlowKey) -> Option<u32> {
            None
        }

        pub fn sample_host(&mut self) -> HostResourceSnapshot {
            HostResourceSnapshot::default()
        }

        pub fn sample_process(&mut self, _pid: u32) -> Option<ProcessSample> {
            None
        }
    }
}

use platform::PlatformSampler;

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_ipv4(proto: u8, src: [u8; 4], src_port: u16, dst: [u8; 4], dst_port: u16, extra: usize) -> Bytes {
        let mut pkt = vec![0u8; 20 + 4 + extra];
        pkt[0] = 0x45; // IPv4, IHL = 5 (20 bytes)
        let total = pkt.len() as u16;
        pkt[2..4].copy_from_slice(&total.to_be_bytes());
        pkt[9] = proto;
        pkt[12..16].copy_from_slice(&src);
        pkt[16..20].copy_from_slice(&dst);
        if matches!(proto, 6 | 17) {
            pkt[20..22].copy_from_slice(&src_port.to_be_bytes());
            pkt[22..24].copy_from_slice(&dst_port.to_be_bytes());
        }
        Bytes::from(pkt)
    }

    #[test]
    fn parses_ipv4_tcp_udp_and_icmp_flows() {
        let tcp = synthetic_ipv4(6, [10, 10, 0, 2], 54321, [1, 1, 1, 1], 443, 100);
        let parsed = parse_ipv4_flow(&tcp).expect("tcp");
        assert_eq!(parsed.proto, 6);
        assert_eq!(parsed.src_ip, Ipv4Addr::new(10, 10, 0, 2));
        assert_eq!(parsed.src_port, 54321);
        assert_eq!(parsed.dst_ip, Ipv4Addr::new(1, 1, 1, 1));
        assert_eq!(parsed.dst_port, 443);

        let icmp = synthetic_ipv4(1, [10, 10, 0, 2], 0, [1, 1, 1, 1], 0, 32);
        let parsed_icmp = parse_ipv4_flow(&icmp).expect("icmp");
        assert_eq!(parsed_icmp.proto, 1);
        assert_eq!(parsed_icmp.src_port, 0);
        assert_eq!(parsed_icmp.dst_port, 0);

        assert!(parse_ipv4_flow(&[0x60; 40]).is_none()); // IPv6 ignored cleanly
        assert!(parse_ipv4_flow(&[0x45; 10]).is_none()); // truncated header ignored
    }

    #[test]
    fn aggregates_bidirectional_flow_bytes_and_drains_report() {
        let mut collector = FlowAuditCollector::new();
        let out_pkt = synthetic_ipv4(1, [10, 10, 0, 2], 0, [1, 1, 1, 1], 0, 60);
        let in_pkt = synthetic_ipv4(1, [1, 1, 1, 1], 0, [10, 10, 0, 2], 0, 60);
        collector.record_outbound(&[out_pkt.clone(), out_pkt.clone()]);
        collector.record_inbound(&[in_pkt.clone()]);

        let report = collector.drain_report();
        assert_eq!(report.flows.len(), 1);
        let f = &report.flows[0];
        assert_eq!(f.app_name, "ICMP");
        assert_eq!(f.protocol, "ICMP");
        assert_eq!(f.src_ip, "10.10.0.2");
        assert_eq!(f.dst_ip, "1.1.1.1");
        assert_eq!(f.tx_bytes, (out_pkt.len() * 2) as u64);
        assert_eq!(f.rx_bytes, in_pkt.len() as u64);

        #[cfg(any(target_os = "windows", target_os = "linux"))]
        assert!(report.client_mem_total_mb > 0);

        let empty = collector.drain_report();
        assert!(empty.flows.is_empty());
    }
}
