use std::net::SocketAddr;
use std::time::Instant;

use stannum_protocol::ObfBytes;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityThreat {
    ProxifierInjected(String),
    HookFrameworkInjected(String),
    DebuggerAttached,
    WinsockHooked(String),
    LoopbackHijacked(String),
}

#[derive(Debug, Clone)]
pub struct RuntimeSecurityReport {
    pub threats: Vec<SecurityThreat>,
    pub checked_modules: usize,
    pub elapsed_us: u64,
}

static SIG_PRXDRV: ObfBytes<10> = ObfBytes::new(b"prxdrv.dll", 0x31);
static SIG_PRXDRV64: ObfBytes<12> = ObfBytes::new(b"prxdrv64.dll", 0x47);
static SIG_PROXIFIER: ObfBytes<9> = ObfBytes::new(b"proxifier", 0x59);
static SIG_SSTAP: ObfBytes<5> = ObfBytes::new(b"sstap", 0x6B);
static SIG_SOCKSCAP: ObfBytes<8> = ObfBytes::new(b"sockscap", 0x7D);

static SIG_FRIDA_AGENT: ObfBytes<11> = ObfBytes::new(b"frida-agent", 0x91);
static SIG_FRIDA_GADGET: ObfBytes<12> = ObfBytes::new(b"frida-gadget", 0xA3);
static SIG_FRIDA_GUM: ObfBytes<9> = ObfBytes::new(b"frida-gum", 0xB5);
static SIG_EASYHOOK: ObfBytes<8> = ObfBytes::new(b"easyhook", 0xC7);
static SIG_DETOURED: ObfBytes<12> = ObfBytes::new(b"detoured.dll", 0xD9);
static SIG_MINHOOK: ObfBytes<7> = ObfBytes::new(b"minhook", 0xEB);

/// Scans module names (case-insensitive) against obfuscated transparent-proxy and hook signatures.
pub fn classify_module_names<S: AsRef<str>>(modules: &[S]) -> Vec<SecurityThreat> {
    let proxy_sigs = [
        SIG_PRXDRV.unmask_string(),
        SIG_PRXDRV64.unmask_string(),
        SIG_PROXIFIER.unmask_string(),
        SIG_SSTAP.unmask_string(),
        SIG_SOCKSCAP.unmask_string(),
    ];
    let hook_sigs = [
        SIG_FRIDA_AGENT.unmask_string(),
        SIG_FRIDA_GADGET.unmask_string(),
        SIG_FRIDA_GUM.unmask_string(),
        SIG_EASYHOOK.unmask_string(),
        SIG_DETOURED.unmask_string(),
        SIG_MINHOOK.unmask_string(),
    ];

    let mut threats = Vec::new();
    for module in modules {
        let lower = module.as_ref().to_ascii_lowercase();
        if proxy_sigs.iter().any(|sig| lower.contains(sig.as_str())) {
            threats.push(SecurityThreat::ProxifierInjected(module.as_ref().to_string()));
        } else if hook_sigs.iter().any(|sig| lower.contains(sig.as_str())) {
            threats.push(SecurityThreat::HookFrameworkInjected(
                module.as_ref().to_string(),
            ));
        }
    }
    threats
}

/// Ensures non-loopback target connections were not transparently hijacked onto loopback.
pub fn verify_peer_not_hijacked(
    intended: SocketAddr,
    actual_peer: SocketAddr,
) -> Result<(), String> {
    if !intended.ip().is_loopback() && actual_peer.ip().is_loopback() {
        return Err("检测到异常本地回环流量劫持，已拒绝连接".to_string());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
mod win_probe {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};

    use super::{classify_module_names, SecurityThreat};

    const TH32CS_SNAPMODULE: u32 = 0x0000_0008;
    const TH32CS_SNAPMODULE32: u32 = 0x0000_0010;
    const INVALID_HANDLE_VALUE: *mut c_void = (-1isize) as *mut c_void;

    #[repr(C)]
    struct ModuleEntry32W {
        dw_size: u32,
        th32_module_id: u32,
        th32_process_id: u32,
        glblcnt_usage: u32,
        proccnt_usage: u32,
        mod_base_addr: *mut u8,
        mod_base_size: u32,
        h_module: *mut c_void,
        sz_module: [u16; 256],
        sz_exe_path: [u16; 260],
    }

    #[cfg(target_arch = "x86_64")]
    const _: () = assert!(size_of::<ModuleEntry32W>() == 1080);

    #[link(name = "kernel32")]
    extern "system" {
        fn IsDebuggerPresent() -> i32;
        fn CheckRemoteDebuggerPresent(h_process: *mut c_void, pb_debugger_present: *mut i32) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn GetCurrentProcessId() -> u32;
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
        fn Module32FirstW(h_snapshot: *mut c_void, lpme: *mut ModuleEntry32W) -> i32;
        fn Module32NextW(h_snapshot: *mut c_void, lpme: *mut ModuleEntry32W) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *mut c_void;
    }

    fn utf16_nul_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn wide_lit(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn is_inline_hook_prologue(addr: *const u8) -> bool {
        if addr.is_null() {
            return false;
        }
        // SAFETY: callers pass exported entry-point addresses inside live system DLL ws2_32.dll.
        let bytes = unsafe { std::slice::from_raw_parts(addr, 12) };
        if bytes[0] == 0xE9 {
            return true;
        }
        // 64-bit absolute trampoline: `mov rax, imm64; jmp rax` (explicitly allows standard Windows `48 FF 25` stubs).
        bytes[0] == 0x48 && bytes[1] == 0xB8 && bytes[10] == 0xFF && bytes[11] == 0xE0
    }

    pub fn scan() -> (Vec<SecurityThreat>, usize) {
        let mut threats = Vec::new();

        // SAFETY: Win32 process debugger checks with valid local pointer.
        unsafe {
            let mut remote_dbg: i32 = 0;
            let remote_ok = CheckRemoteDebuggerPresent(GetCurrentProcess(), &mut remote_dbg);
            if IsDebuggerPresent() != 0 || (remote_ok != 0 && remote_dbg != 0) {
                threats.push(SecurityThreat::DebuggerAttached);
            }
        }

        let mut modules = Vec::new();
        // SAFETY: Toolhelp snapshot created for current PID and closed unconditionally.
        unsafe {
            let snap = CreateToolhelp32Snapshot(
                TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32,
                GetCurrentProcessId(),
            );
            if !snap.is_null() && snap != INVALID_HANDLE_VALUE {
                let mut entry: ModuleEntry32W = zeroed();
                entry.dw_size = size_of::<ModuleEntry32W>() as u32;
                if Module32FirstW(snap, &mut entry) != 0 {
                    loop {
                        let name = utf16_nul_string(&entry.sz_module);
                        if !name.is_empty() {
                            modules.push(name);
                        }
                        if Module32NextW(snap, &mut entry) == 0 {
                            break;
                        }
                    }
                }
                CloseHandle(snap);
            }
        }
        let checked_modules = modules.len();
        threats.extend(classify_module_names(&modules));

        // Inspect ws2_32.dll!connect and WSAConnect for inline trampolines.
        let ws2_name = wide_lit("ws2_32.dll");
        // SAFETY: GetModuleHandleW queries already-loaded system DLL without loading untrusted code.
        unsafe {
            let h_ws2 = GetModuleHandleW(ws2_name.as_ptr());
            if !h_ws2.is_null() {
                for sym in [b"connect\0".as_slice(), b"WSAConnect\0".as_slice()] {
                    let proc = GetProcAddress(h_ws2, sym.as_ptr());
                    if is_inline_hook_prologue(proc as *const u8) {
                        let label = String::from_utf8_lossy(&sym[..sym.len() - 1]).into_owned();
                        threats.push(SecurityThreat::WinsockHooked(label));
                    }
                }
            }
        }

        (threats, checked_modules)
    }
}

pub fn inspect_runtime_environment() -> RuntimeSecurityReport {
    let start = Instant::now();
    #[cfg(target_os = "windows")]
    let (threats, checked_modules) = win_probe::scan();
    #[cfg(not(target_os = "windows"))]
    let (threats, checked_modules) = (Vec::new(), 0usize);

    RuntimeSecurityReport {
        threats,
        checked_modules,
        elapsed_us: start.elapsed().as_micros() as u64,
    }
}

/// Blocks connection setup in release builds when transparent-proxy/hook/debugger tampering is detected.
pub fn enforce_runtime_security() -> Result<RuntimeSecurityReport, String> {
    let report = inspect_runtime_environment();
    #[cfg(not(debug_assertions))]
    if !report.threats.is_empty() {
        return Err("安全环境校验未通过，已拒绝建立连接".to_string());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_module_names_detects_proxies_and_hooks_without_false_positives() {
        let clean = ["ntdll.dll", "kernel32.dll", "ws2_32.dll", "crypt32.dll"];
        assert!(classify_module_names(&clean).is_empty());

        let hostile = ["ntdll.dll", "PrxDrv64.dll", "frida-agent-64.dll", "EasyHook64.dll"];
        let threats = classify_module_names(&hostile);
        assert_eq!(threats.len(), 3);
        assert!(matches!(threats[0], SecurityThreat::ProxifierInjected(_)));
        assert!(matches!(threats[1], SecurityThreat::HookFrameworkInjected(_)));
        assert!(matches!(threats[2], SecurityThreat::HookFrameworkInjected(_)));
    }

    #[test]
    fn verify_peer_not_hijacked_blocks_external_to_loopback() {
        let ext: SocketAddr = "1.2.3.4:443".parse().unwrap();
        let lo: SocketAddr = "127.0.0.1:4433".parse().unwrap();
        assert!(verify_peer_not_hijacked(ext, lo).is_err());
        assert!(verify_peer_not_hijacked(ext, ext).is_ok());
        assert!(verify_peer_not_hijacked(lo, lo).is_ok());
    }

    #[test]
    fn live_host_runtime_security_scan_is_clean_and_fast() {
        let report = inspect_runtime_environment();
        assert!(
            report.threats.is_empty(),
            "unexpected threats on clean host: {:?}",
            report.threats
        );
        assert!(
            report.elapsed_us < 50_000,
            "runtime security scan too slow: {} us",
            report.elapsed_us
        );
    }
}
