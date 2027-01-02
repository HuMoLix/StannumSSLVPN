#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "windows")]
    {
        let args: Vec<String> = std::env::args().collect();
        if args.len() >= 4 && args[1] == "--tunnel-watchdog" {
            if let Ok(pid) = args[2].parse::<u32>() {
                stannum_core::tunnel::run_tunnel_watchdog(pid, std::path::Path::new(&args[3]));
            }
            return;
        }
    }
    stannum_sslvpn_lib::run();
}
