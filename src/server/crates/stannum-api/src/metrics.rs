#[derive(Debug, Default)]
pub struct HostMetricsSampler {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    last_cpu: Option<(u64, u64)>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HostMetricsSample {
    pub cpu_usage_pct: f64,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
}

impl HostMetricsSampler {
    pub fn sample(&mut self) -> HostMetricsSample {
        #[cfg(target_os = "linux")]
        {
            return self.sample_linux();
        }
        #[cfg(target_os = "windows")]
        {
            return self.sample_windows();
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            HostMetricsSample::default()
        }
    }

    #[cfg(target_os = "linux")]
    fn sample_linux(&mut self) -> HostMetricsSample {
        let mut cpu_usage_pct = 0.0;
        if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
            if let Some(line) = stat.lines().next() {
                let parts: Vec<u64> = line
                    .split_whitespace()
                    .skip(1)
                    .filter_map(|s| s.parse::<u64>().ok())
                    .collect();
                if parts.len() >= 4 {
                    let idle = parts[3].saturating_add(*parts.get(4).unwrap_or(&0));
                    let total: u64 = parts.iter().copied().sum();
                    if let Some((prev_idle, prev_total)) = self.last_cpu {
                        let d_total = total.saturating_sub(prev_total);
                        let d_idle = idle.saturating_sub(prev_idle);
                        if d_total > 0 {
                            cpu_usage_pct =
                                ((d_total.saturating_sub(d_idle) as f64) / (d_total as f64))
                                    * 100.0;
                        }
                    }
                    self.last_cpu = Some((idle, total));
                }
            }
        }

        let (mut total_kb, mut avail_kb, mut free_kb, mut buffers_kb, mut cached_kb) =
            (0u64, None, 0u64, 0u64, 0u64);
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                let mut cols = line.split_whitespace();
                let key = cols.next().unwrap_or("");
                let val = cols.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                match key {
                    "MemTotal:" => total_kb = val,
                    "MemAvailable:" => avail_kb = Some(val),
                    "MemFree:" => free_kb = val,
                    "Buffers:" => buffers_kb = val,
                    "Cached:" => cached_kb = val,
                    _ => {}
                }
            }
        }
        let usable_kb = avail_kb.unwrap_or_else(|| free_kb.saturating_add(buffers_kb).saturating_add(cached_kb));
        let used_kb = total_kb.saturating_sub(usable_kb);

        HostMetricsSample {
            cpu_usage_pct: (cpu_usage_pct * 10.0).round() / 10.0,
            memory_used_mb: used_kb / 1024,
            memory_total_mb: total_kb / 1024,
        }
    }

    #[cfg(target_os = "windows")]
    fn sample_windows(&mut self) -> HostMetricsSample {
        #[repr(C)]
        struct FileTime {
            dw_low_date_time: u32,
            dw_high_date_time: u32,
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

        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemTimes(
                idle_time: *mut FileTime,
                kernel_time: *mut FileTime,
                user_time: *mut FileTime,
            ) -> i32;
            fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        }

        let to_u64 = |ft: &FileTime| ((ft.dw_high_date_time as u64) << 32) | (ft.dw_low_date_time as u64);

        let mut cpu_usage_pct = 0.0;
        let mut idle_ft = FileTime {
            dw_low_date_time: 0,
            dw_high_date_time: 0,
        };
        let mut kernel_ft = FileTime {
            dw_low_date_time: 0,
            dw_high_date_time: 0,
        };
        let mut user_ft = FileTime {
            dw_low_date_time: 0,
            dw_high_date_time: 0,
        };
        // SAFETY: valid initialized stack structs passed to Win32 APIs.
        if unsafe { GetSystemTimes(&mut idle_ft, &mut kernel_ft, &mut user_ft) } != 0 {
            let idle = to_u64(&idle_ft);
            let total = to_u64(&kernel_ft).saturating_add(to_u64(&user_ft));
            if let Some((prev_idle, prev_total)) = self.last_cpu {
                let d_total = total.saturating_sub(prev_total);
                let d_idle = idle.saturating_sub(prev_idle);
                if d_total > 0 {
                    cpu_usage_pct =
                        ((d_total.saturating_sub(d_idle) as f64) / (d_total as f64)) * 100.0;
                }
            }
            self.last_cpu = Some((idle, total));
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
        let (mut used_mb, mut total_mb) = (0u64, 0u64);
        // SAFETY: `dw_length` matches exact struct size.
        if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
            total_mb = mem.ull_total_phys / (1024 * 1024);
            let avail_mb = mem.ull_avail_phys / (1024 * 1024);
            used_mb = total_mb.saturating_sub(avail_mb);
        }

        HostMetricsSample {
            cpu_usage_pct: (cpu_usage_pct * 10.0).round() / 10.0,
            memory_used_mb: used_mb,
            memory_total_mb: total_mb,
        }
    }
}
