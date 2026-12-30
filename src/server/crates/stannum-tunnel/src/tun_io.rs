use std::future::Future;
use std::net::Ipv4Addr;
use std::pin::Pin;
use std::sync::Arc;

use bytes::Bytes;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait ServerDataPlane: Send + Sync {
    fn send_egress(&self, pkt: Bytes) -> BoxFuture<'_, Result<(), String>>;
    fn recv_egress(&self) -> BoxFuture<'_, Result<Bytes, String>>;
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

pub struct RealTunDataPlane {
    device: Arc<tun_rs::AsyncDevice>,
}

impl RealTunDataPlane {
    pub fn open(
        name: &str,
        gateway_ip: Ipv4Addr,
        prefix_len: u8,
        mtu: u16,
    ) -> Result<Self, String> {
        let device = tun_rs::DeviceBuilder::new()
            .name(name)
            .ipv4(gateway_ip, prefix_len, None)
            .mtu(mtu)
            .build_async()
            .map_err(|e| format!("failed to open server TUN '{name}': {e}"))?;
        Ok(Self {
            device: Arc::new(device),
        })
    }
}

impl ServerDataPlane for RealTunDataPlane {
    fn send_egress(&self, pkt: Bytes) -> BoxFuture<'_, Result<(), String>> {
        let dev = self.device.clone();
        Box::pin(async move {
            dev.send(&pkt)
                .await
                .map(|_| ())
                .map_err(|e| format!("server TUN send failed: {e}"))
        })
    }

    fn recv_egress(&self) -> BoxFuture<'_, Result<Bytes, String>> {
        let dev = self.device.clone();
        Box::pin(async move {
            let mut buf = vec![0u8; 65_535];
            let n = dev
                .recv(&mut buf)
                .await
                .map_err(|e| format!("server TUN recv failed: {e}"))?;
            buf.truncate(n);
            Ok(Bytes::from(buf))
        })
    }

    fn is_real_tun(&self) -> bool {
        true
    }
}
