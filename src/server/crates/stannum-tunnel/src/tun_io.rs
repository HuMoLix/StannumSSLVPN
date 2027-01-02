use std::future::Future;
use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::pin::Pin;
use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use tokio::sync::Mutex;

const TUN_SLAB_CAPACITY: usize = 256 * 1024;
const TUN_BATCH_LIMIT: usize = 64;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait ServerDataPlane: Send + Sync {
    fn send_egress(&self, pkt: Bytes) -> BoxFuture<'_, Result<(), String>>;
    fn send_batch(&self, pkts: &[Bytes]) -> BoxFuture<'_, Result<(), String>> {
        let owned = pkts.to_vec();
        Box::pin(async move {
            for pkt in owned {
                self.send_egress(pkt).await?;
            }
            Ok(())
        })
    }
    fn recv_egress(&self) -> BoxFuture<'_, Result<Bytes, String>>;
    fn recv_batch(&self, max_batch: usize) -> BoxFuture<'_, Result<Vec<Bytes>, String>> {
        let _ = max_batch;
        Box::pin(async move { Ok(vec![self.recv_egress().await?]) })
    }
    fn is_real_tun(&self) -> bool;
}

/// No-op egress plane used when `tun_enabled = false` (single-machine dev / tests).
/// Gateway ICMP ping and client-to-client routing still operate normally.
pub struct VirtualLoopbackDataPlane;

impl ServerDataPlane for VirtualLoopbackDataPlane {
    fn send_egress(&self, _pkt: Bytes) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }

    fn recv_egress(&self) -> BoxFuture<'_, Result<Bytes, String>> {
        Box::pin(async { std::future::pending().await })
    }

    fn is_real_tun(&self) -> bool {
        false
    }
}

#[cfg(target_os = "linux")]
struct LinuxServerRecv {
    original_buffer: Vec<u8>,
    bufs: Vec<Vec<u8>>,
    sizes: Vec<usize>,
    slab: BytesMut,
    slot_len: usize,
}

#[cfg(target_os = "linux")]
struct LinuxServerSend {
    gro_table: tun_rs::GROTable,
    send_bufs: Vec<BytesMut>,
}

pub struct RealTunDataPlane {
    device: Arc<tun_rs::AsyncDevice>,
    #[cfg(target_os = "linux")]
    offload_enabled: bool,
    #[cfg(target_os = "linux")]
    recv_state: Arc<Mutex<LinuxServerRecv>>,
    #[cfg(target_os = "linux")]
    send_state: Arc<Mutex<LinuxServerSend>>,
    #[cfg(not(target_os = "linux"))]
    recv_slab: Arc<Mutex<BytesMut>>,
    #[cfg(not(target_os = "linux"))]
    slot_len: usize,
}

impl RealTunDataPlane {
    pub fn open(
        name: &str,
        gateway_ip: Ipv4Addr,
        prefix_len: u8,
        mtu: u16,
    ) -> Result<Self, String> {
        let slot_len = (mtu as usize + 64).max(2048);

        #[cfg(target_os = "linux")]
        {
            let (device, offload_enabled) = match tun_rs::DeviceBuilder::new()
                .name(name)
                .ipv4(gateway_ip, prefix_len, None)
                .mtu(mtu)
                .offload(true)
                .tx_queue_len(1000)
                .build_async()
            {
                Ok(dev) => (dev, true),
                Err(_) => {
                    let dev = tun_rs::DeviceBuilder::new()
                        .name(name)
                        .ipv4(gateway_ip, prefix_len, None)
                        .mtu(mtu)
                        .tx_queue_len(1000)
                        .build_async()
                        .map_err(|e| format!("failed to open server TUN '{name}': {e}"))?;
                    (dev, false)
                }
            };
            let batch_cap = tun_rs::IDEAL_BATCH_SIZE;
            return Ok(Self {
                device: Arc::new(device),
                offload_enabled,
                recv_state: Arc::new(Mutex::new(LinuxServerRecv {
                    original_buffer: vec![0u8; tun_rs::VIRTIO_NET_HDR_LEN + 65_535],
                    bufs: vec![vec![0u8; slot_len]; batch_cap],
                    sizes: vec![0usize; batch_cap],
                    slab: BytesMut::with_capacity(TUN_SLAB_CAPACITY),
                    slot_len,
                })),
                send_state: Arc::new(Mutex::new(LinuxServerSend {
                    gro_table: tun_rs::GROTable::default(),
                    send_bufs: Vec::with_capacity(TUN_BATCH_LIMIT),
                })),
            });
        }

        #[cfg(not(target_os = "linux"))]
        {
            #[allow(unused_mut)]
            let mut builder = tun_rs::DeviceBuilder::new()
                .name(name)
                .ipv4(gateway_ip, prefix_len, None)
                .mtu(mtu);
            #[cfg(target_os = "windows")]
            {
                builder = builder.ring_capacity(0x80_0000);
            }
            let device = builder
                .build_async()
                .map_err(|e| format!("failed to open server TUN '{name}': {e}"))?;
            Ok(Self {
                device: Arc::new(device),
                recv_slab: Arc::new(Mutex::new(BytesMut::with_capacity(TUN_SLAB_CAPACITY))),
                slot_len,
            })
        }
    }
}

impl ServerDataPlane for RealTunDataPlane {
    fn send_egress(&self, pkt: Bytes) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move { self.send_batch(&[pkt]).await })
    }

    #[cfg(target_os = "linux")]
    fn send_batch(&self, pkts: &[Bytes]) -> BoxFuture<'_, Result<(), String>> {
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
                let LinuxServerSend {
                    gro_table,
                    send_bufs,
                } = &mut *st;
                dev.send_multiple(gro_table, send_bufs, offset)
                    .await
                    .map(|_| ())
                    .map_err(|e| format!("server TUN batch send failed: {e}"))
            } else {
                for pkt in &owned {
                    match dev.try_send(pkt) {
                        Ok(_) => {}
                        Err(e) if e.kind() == ErrorKind::WouldBlock => {
                            dev.send(pkt)
                                .await
                                .map(|_| ())
                                .map_err(|err| format!("server TUN send failed: {err}"))?;
                        }
                        Err(e) => return Err(format!("server TUN send failed: {e}")),
                    }
                }
                Ok(())
            }
        })
    }

    #[cfg(not(target_os = "linux"))]
    fn send_batch(&self, pkts: &[Bytes]) -> BoxFuture<'_, Result<(), String>> {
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
                            .map_err(|err| format!("server TUN send failed: {err}"))?;
                    }
                    Err(e) => return Err(format!("server TUN send failed: {e}")),
                }
            }
            Ok(())
        })
    }

    fn recv_egress(&self) -> BoxFuture<'_, Result<Bytes, String>> {
        Box::pin(async move {
            let mut batch = self.recv_batch(1).await?;
            batch
                .pop()
                .ok_or_else(|| "server TUN recv returned empty batch".to_string())
        })
    }

    #[cfg(target_os = "linux")]
    fn recv_batch(&self, max_batch: usize) -> BoxFuture<'_, Result<Vec<Bytes>, String>> {
        let dev = self.device.clone();
        let state = self.recv_state.clone();
        let offload = self.offload_enabled;
        let limit = max_batch.clamp(1, tun_rs::IDEAL_BATCH_SIZE);
        Box::pin(async move {
            let mut st = state.lock().await;
            let LinuxServerRecv {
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
                    .map_err(|e| format!("server TUN batch recv failed: {e}"))?;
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
                        Ok(_) | Err(_) => break,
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
                    .map_err(|e| format!("server TUN recv failed: {e}"))?;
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
    fn recv_batch(&self, max_batch: usize) -> BoxFuture<'_, Result<Vec<Bytes>, String>> {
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
                .map_err(|e| format!("server TUN recv failed: {e}"))?;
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

    fn is_real_tun(&self) -> bool {
        true
    }
}
