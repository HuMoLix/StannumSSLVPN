use std::future::Future;
use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::pin::Pin;
use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use stannum_protocol::TunnelAssignConfig;
use tokio::sync::{mpsc, Mutex};

const TUN_SLAB_CAPACITY: usize = 256 * 1024;
const TUN_BATCH_LIMIT: usize = 64;

#[cfg(all(target_os = "windows", target_env = "msvc"))]
fn is_process_elevated() -> bool {
    use std::ffi::c_void;

    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION_CLASS: u32 = 20;

    #[repr(C)]
    struct TokenElevation {
        token_is_elevated: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(
            process_handle: *mut c_void,
            desired_access: u32,
            token_handle: *mut *mut c_void,
        ) -> i32;
        fn GetTokenInformation(
            token_handle: *mut c_void,
            token_information_class: u32,
            token_information: *mut c_void,
            token_information_length: u32,
            return_length: *mut u32,
        ) -> i32;
    }

    let mut token: *mut c_void = std::ptr::null_mut();
    // SAFETY: valid Win32 handle pointers and exact output struct size.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TokenElevation {
            token_is_elevated: 0,
        };
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            (&mut elevation as *mut TokenElevation).cast::<c_void>(),
            std::mem::size_of::<TokenElevation>() as u32,
            &mut ret_len,
        );
        let _ = CloseHandle(token);
        ok != 0 && elevation.token_is_elevated != 0
    }
}

/// Verifies that the platform's virtual tunnel adapter driver/device node is available
/// before attempting to dial the remote gateway.
pub fn check_virtual_adapter_ready() -> Result<(), String> {
    #[cfg(all(target_os = "windows", target_env = "msvc"))]
    {
        // Windows MSVC builds embed `wintun.dll` directly inside the binary via `tun-rs`
        // (`features = ["async", "wintun-embed"]`), so no standalone DLL exists on disk.
        if is_process_elevated() {
            return Ok(());
        }
        return Err("创建虚拟网卡需要管理员权限，请以管理员身份运行客户端".to_string());
    }
    #[cfg(all(target_os = "windows", not(target_env = "msvc")))]
    {
        let mut candidates = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("wintun.dll"));
            }
        }
        candidates.push(std::path::PathBuf::from("wintun.dll"));
        if let Ok(windir) = std::env::var("SystemRoot") {
            let trimmed = windir.trim();
            if !trimmed.is_empty() {
                candidates.push(std::path::PathBuf::from(trimmed).join("System32").join("wintun.dll"));
            }
        }
        if candidates.iter().any(|p| p.is_file()) {
            return Ok(());
        }
        return Err("未检测到虚拟网卡驱动文件 wintun.dll，请重新安装客户端或联系管理员".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        if std::path::Path::new("/dev/net/tun").exists() {
            return Ok(());
        }
        return Err("系统未启用 /dev/net/tun 虚拟网卡设备".to_string());
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Ok(())
    }
}

pub type DevFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait PacketDevice: Send + Sync {
    fn recv_packet(&self) -> DevFuture<'_, Result<Bytes, String>>;
    fn send_packet(&self, pkt: Bytes) -> DevFuture<'_, Result<(), String>>;
    fn recv_batch(&self, max_batch: usize) -> DevFuture<'_, Result<Vec<Bytes>, String>> {
        let _ = max_batch;
        Box::pin(async move { Ok(vec![self.recv_packet().await?]) })
    }
    fn send_batch(&self, pkts: &[Bytes]) -> DevFuture<'_, Result<(), String>> {
        let owned = pkts.to_vec();
        Box::pin(async move {
            for pkt in owned {
                self.send_packet(pkt).await?;
            }
            Ok(())
        })
    }
    fn if_index(&self) -> Option<u32>;
    fn adapter_name(&self) -> &str;
}

#[cfg(target_os = "linux")]
struct LinuxTunRecv {
    original_buffer: Vec<u8>,
    bufs: Vec<Vec<u8>>,
    sizes: Vec<usize>,
    slab: BytesMut,
    slot_len: usize,
}

#[cfg(target_os = "linux")]
struct LinuxTunSend {
    gro_table: tun_rs::GROTable,
    send_bufs: Vec<BytesMut>,
}

pub struct TunDevice {
    device: Arc<tun_rs::AsyncDevice>,
    if_idx: Option<u32>,
    name: String,
    #[cfg(target_os = "linux")]
    offload_enabled: bool,
    #[cfg(target_os = "linux")]
    recv_state: Arc<Mutex<LinuxTunRecv>>,
    #[cfg(target_os = "linux")]
    send_state: Arc<Mutex<LinuxTunSend>>,
    #[cfg(not(target_os = "linux"))]
    recv_slab: Arc<Mutex<BytesMut>>,
    #[cfg(not(target_os = "linux"))]
    slot_len: usize,
}

impl TunDevice {
    pub fn open(assign: &TunnelAssignConfig) -> Result<Self, String> {
        let vip: Ipv4Addr = assign
            .virtual_ip
            .parse()
            .map_err(|_| format!("invalid assigned virtual IP: {}", assign.virtual_ip))?;
        let name = "StannumVPN".to_string();
        let slot_len = (assign.mtu as usize + 64).max(2048);

        #[cfg(target_os = "linux")]
        {
            let (device, offload_enabled) = match tun_rs::DeviceBuilder::new()
                .name(&name)
                .ipv4(vip, assign.prefix_len, None)
                .mtu(assign.mtu)
                .offload(true)
                .tx_queue_len(1000)
                .build_async()
            {
                Ok(dev) => (dev, true),
                Err(_) => {
                    let dev = tun_rs::DeviceBuilder::new()
                        .name(&name)
                        .ipv4(vip, assign.prefix_len, None)
                        .mtu(assign.mtu)
                        .tx_queue_len(1000)
                        .build_async()
                        .map_err(|e| format!("创建虚拟网卡失败（请确认以管理员权限运行）：{e}"))?;
                    (dev, false)
                }
            };
            let if_idx = device.if_index().ok();
            let batch_cap = tun_rs::IDEAL_BATCH_SIZE;
            return Ok(Self {
                device: Arc::new(device),
                if_idx,
                name,
                offload_enabled,
                recv_state: Arc::new(Mutex::new(LinuxTunRecv {
                    original_buffer: vec![0u8; tun_rs::VIRTIO_NET_HDR_LEN + 65_535],
                    bufs: vec![vec![0u8; slot_len]; batch_cap],
                    sizes: vec![0usize; batch_cap],
                    slab: BytesMut::with_capacity(TUN_SLAB_CAPACITY),
                    slot_len,
                })),
                send_state: Arc::new(Mutex::new(LinuxTunSend {
                    gro_table: tun_rs::GROTable::default(),
                    send_bufs: Vec::with_capacity(TUN_BATCH_LIMIT),
                })),
            });
        }

        #[cfg(target_os = "android")]
        {
            let _ = (vip, name, slot_len);
            return Err(
                "Android 平台请通过 VpnService 获取 TUN 文件描述符并调用 from_raw_fd".to_string(),
            );
        }

        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            #[allow(unused_mut)]
            let mut builder = tun_rs::DeviceBuilder::new()
                .name(&name)
                .ipv4(vip, assign.prefix_len, None)
                .mtu(assign.mtu);
            #[cfg(target_os = "windows")]
            {
                builder = builder.ring_capacity(0x80_0000);
            }
            let device = builder
                .build_async()
                .map_err(|e| format!("创建虚拟网卡失败（请确认以管理员权限运行）：{e}"))?;
            let if_idx = device.if_index().ok();
            Ok(Self {
                device: Arc::new(device),
                if_idx,
                name,
                recv_slab: Arc::new(Mutex::new(BytesMut::with_capacity(TUN_SLAB_CAPACITY))),
                slot_len,
            })
        }
    }

    /// Wraps an already-established OS TUN file descriptor (e.g. Android `VpnService.Builder.establish()`).
    ///
    /// # Safety
    /// Caller must ensure `fd` is a valid, open, uniquely owned TUN file descriptor (detached from
    /// Android's `ParcelFileDescriptor` or equivalent wrapper).
    #[cfg(unix)]
    pub unsafe fn from_raw_fd(fd: std::os::unix::io::RawFd, mtu: u16) -> Result<Self, String> {
        let device = tun_rs::AsyncDevice::from_fd(fd)
            .map_err(|e| format!("接管 TUN 文件描述符失败：{e}"))?;
        let name = "StannumVPN".to_string();
        let slot_len = (mtu as usize + 64).max(2048);

        #[cfg(target_os = "linux")]
        {
            let if_idx = device.if_index().ok();
            let batch_cap = tun_rs::IDEAL_BATCH_SIZE;
            return Ok(Self {
                device: Arc::new(device),
                if_idx,
                name,
                offload_enabled: false,
                recv_state: Arc::new(Mutex::new(LinuxTunRecv {
                    original_buffer: vec![0u8; tun_rs::VIRTIO_NET_HDR_LEN + 65_535],
                    bufs: vec![vec![0u8; slot_len]; batch_cap],
                    sizes: vec![0usize; batch_cap],
                    slab: BytesMut::with_capacity(TUN_SLAB_CAPACITY),
                    slot_len,
                })),
                send_state: Arc::new(Mutex::new(LinuxTunSend {
                    gro_table: tun_rs::GROTable::default(),
                    send_bufs: Vec::with_capacity(TUN_BATCH_LIMIT),
                })),
            });
        }

        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self {
                device: Arc::new(device),
                if_idx: None,
                name,
                recv_slab: Arc::new(Mutex::new(BytesMut::with_capacity(TUN_SLAB_CAPACITY))),
                slot_len,
            })
        }
    }
}

impl PacketDevice for TunDevice {
    fn recv_packet(&self) -> DevFuture<'_, Result<Bytes, String>> {
        Box::pin(async move {
            let mut batch = self.recv_batch(1).await?;
            batch
                .pop()
                .ok_or_else(|| "TUN 接收返回空批次".to_string())
        })
    }

    fn send_packet(&self, pkt: Bytes) -> DevFuture<'_, Result<(), String>> {
        Box::pin(async move { self.send_batch(&[pkt]).await })
    }

    #[cfg(target_os = "linux")]
    fn recv_batch(&self, max_batch: usize) -> DevFuture<'_, Result<Vec<Bytes>, String>> {
        let dev = self.device.clone();
        let state = self.recv_state.clone();
        let offload = self.offload_enabled;
        let limit = max_batch.clamp(1, tun_rs::IDEAL_BATCH_SIZE);
        Box::pin(async move {
            let mut st = state.lock().await;
            let LinuxTunRecv {
                original_buffer,
                bufs,
                sizes,
                slab,
                slot_len,
            } = &mut *st;
            let mut out = Vec::with_capacity(limit.min(TUN_BATCH_LIMIT));
            if offload {
                let count = dev
                    .recv_multiple(original_buffer, bufs, sizes, 0)
                    .await
                    .map_err(|e| format!("TUN 批量接收失败：{e}"))?;
                for i in 0..count {
                    let n = sizes[i];
                    if slab.capacity() < n {
                        *slab = BytesMut::with_capacity(n.max(TUN_SLAB_CAPACITY));
                    }
                    slab.extend_from_slice(&bufs[i][..n]);
                    out.push(slab.split().freeze());
                }
                while out.len() < limit {
                    match dev.try_recv_multiple(original_buffer, bufs, sizes, 0) {
                        Ok(n_pkts) if n_pkts > 0 => {
                            for i in 0..n_pkts {
                                let n = sizes[i];
                                if slab.capacity() < n {
                                    *slab = BytesMut::with_capacity(n.max(TUN_SLAB_CAPACITY));
                                }
                                slab.extend_from_slice(&bufs[i][..n]);
                                out.push(slab.split().freeze());
                            }
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                        Ok(_) => break,
                        Err(_) => break,
                    }
                }
            } else {
                if slab.capacity() < *slot_len {
                    *slab = BytesMut::with_capacity((*slot_len).max(TUN_SLAB_CAPACITY));
                }
                slab.resize(*slot_len, 0);
                let n = dev
                    .recv(slab.as_mut())
                    .await
                    .map_err(|e| format!("TUN 接收失败：{e}"))?;
                slab.truncate(n);
                out.push(slab.split().freeze());
                while out.len() < limit {
                    if slab.capacity() < *slot_len {
                        *slab = BytesMut::with_capacity((*slot_len).max(TUN_SLAB_CAPACITY));
                    }
                    slab.resize(*slot_len, 0);
                    match dev.try_recv(slab.as_mut()) {
                        Ok(n) if n > 0 => {
                            slab.truncate(n);
                            out.push(slab.split().freeze());
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => {
                            slab.clear();
                            break;
                        }
                        Ok(_) | Err(_) => {
                            slab.clear();
                            break;
                        }
                    }
                }
            }
            Ok(out)
        })
    }

    #[cfg(not(target_os = "linux"))]
    fn recv_batch(&self, max_batch: usize) -> DevFuture<'_, Result<Vec<Bytes>, String>> {
        let dev = self.device.clone();
        let slab_lock = self.recv_slab.clone();
        let slot_len = self.slot_len;
        let limit = max_batch.max(1);
        Box::pin(async move {
            let mut slab = slab_lock.lock().await;
            let mut out = Vec::with_capacity(limit.min(TUN_BATCH_LIMIT));
            if slab.capacity() < slot_len {
                *slab = BytesMut::with_capacity(slot_len.max(TUN_SLAB_CAPACITY));
            }
            slab.resize(slot_len, 0);
            let n = dev
                .recv(slab.as_mut())
                .await
                .map_err(|e| format!("TUN 接收失败：{e}"))?;
            slab.truncate(n);
            out.push(slab.split().freeze());

            while out.len() < limit {
                if slab.capacity() < slot_len {
                    *slab = BytesMut::with_capacity(slot_len.max(TUN_SLAB_CAPACITY));
                }
                slab.resize(slot_len, 0);
                match dev.try_recv(slab.as_mut()) {
                    Ok(n) if n > 0 => {
                        slab.truncate(n);
                        out.push(slab.split().freeze());
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        slab.clear();
                        break;
                    }
                    Ok(_) | Err(_) => {
                        slab.clear();
                        break;
                    }
                }
            }
            Ok(out)
        })
    }

    #[cfg(target_os = "linux")]
    fn send_batch(&self, pkts: &[Bytes]) -> DevFuture<'_, Result<(), String>> {
        let dev = self.device.clone();
        let state = self.send_state.clone();
        let offload = self.offload_enabled;
        let owned = pkts.to_vec();
        Box::pin(async move {
            if owned.is_empty() {
                return Ok(());
            }
            if offload {
                let mut st = state.lock().await;
                let offset = tun_rs::VIRTIO_NET_HDR_LEN;
                st.send_bufs.clear();
                for pkt in &owned {
                    let mut buf = BytesMut::with_capacity(offset + pkt.len());
                    buf.resize(offset, 0);
                    buf.extend_from_slice(pkt);
                    st.send_bufs.push(buf);
                }
                let LinuxTunSend {
                    gro_table,
                    send_bufs,
                } = &mut *st;
                dev.send_multiple(gro_table, send_bufs, offset)
                    .await
                    .map(|_| ())
                    .map_err(|e| format!("TUN 批量发送失败：{e}"))
            } else {
                for pkt in &owned {
                    match dev.try_send(pkt) {
                        Ok(_) => {}
                        Err(e) if e.kind() == ErrorKind::WouldBlock => {
                            dev.send(pkt)
                                .await
                                .map(|_| ())
                                .map_err(|err| format!("TUN 发送失败：{err}"))?;
                        }
                        Err(e) => return Err(format!("TUN 发送失败：{e}")),
                    }
                }
                Ok(())
            }
        })
    }

    #[cfg(not(target_os = "linux"))]
    fn send_batch(&self, pkts: &[Bytes]) -> DevFuture<'_, Result<(), String>> {
        let dev = self.device.clone();
        let owned = pkts.to_vec();
        Box::pin(async move {
            for pkt in &owned {
                match dev.try_send(pkt) {
                    Ok(_) => {}
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        dev.send(pkt)
                            .await
                            .map(|_| ())
                            .map_err(|err| format!("TUN 发送失败：{err}"))?;
                    }
                    Err(e) => return Err(format!("TUN 发送失败：{e}")),
                }
            }
            Ok(())
        })
    }

    fn if_index(&self) -> Option<u32> {
        self.if_idx
    }

    fn adapter_name(&self) -> &str {
        &self.name
    }
}

/// In-memory virtual packet device for non-privileged automated E2E tests.
pub struct ChannelDevice {
    inbound_rx: Mutex<mpsc::Receiver<Bytes>>,
    outbound_tx: mpsc::Sender<Bytes>,
}

pub struct ChannelDevicePeer {
    pub inject_tx: mpsc::Sender<Bytes>,
    pub capture_rx: mpsc::Receiver<Bytes>,
}

impl ChannelDevice {
    pub fn pair(buffer: usize) -> (Arc<Self>, ChannelDevicePeer) {
        let (inject_tx, inbound_rx) = mpsc::channel(buffer);
        let (outbound_tx, capture_rx) = mpsc::channel(buffer);
        (
            Arc::new(Self {
                inbound_rx: Mutex::new(inbound_rx),
                outbound_tx,
            }),
            ChannelDevicePeer {
                inject_tx,
                capture_rx,
            },
        )
    }
}

impl PacketDevice for ChannelDevice {
    fn recv_packet(&self) -> DevFuture<'_, Result<Bytes, String>> {
        Box::pin(async move {
            self.inbound_rx
                .lock()
                .await
                .recv()
                .await
                .ok_or_else(|| "channel device closed".to_string())
        })
    }

    fn recv_batch(&self, max_batch: usize) -> DevFuture<'_, Result<Vec<Bytes>, String>> {
        let limit = max_batch.max(1);
        Box::pin(async move {
            let mut rx = self.inbound_rx.lock().await;
            let first = rx
                .recv()
                .await
                .ok_or_else(|| "channel device closed".to_string())?;
            let mut batch = Vec::with_capacity(limit.min(TUN_BATCH_LIMIT));
            batch.push(first);
            while batch.len() < limit {
                match rx.try_recv() {
                    Ok(pkt) => batch.push(pkt),
                    Err(_) => break,
                }
            }
            Ok(batch)
        })
    }

    fn send_packet(&self, pkt: Bytes) -> DevFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.outbound_tx
                .send(pkt)
                .await
                .map_err(|_| "channel device peer dropped".to_string())
        })
    }

    fn send_batch(&self, pkts: &[Bytes]) -> DevFuture<'_, Result<(), String>> {
        let owned = pkts.to_vec();
        Box::pin(async move {
            for pkt in owned {
                self.outbound_tx
                    .send(pkt)
                    .await
                    .map_err(|_| "channel device peer dropped".to_string())?;
            }
            Ok(())
        })
    }

    fn if_index(&self) -> Option<u32> {
        None
    }

    fn adapter_name(&self) -> &str {
        "ChannelDevice"
    }
}
