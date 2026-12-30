use std::future::Future;
use std::net::Ipv4Addr;
use std::pin::Pin;
use std::sync::Arc;

use bytes::Bytes;
use stannum_protocol::TunnelAssignConfig;
use tokio::sync::{mpsc, Mutex};

pub type DevFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait PacketDevice: Send + Sync {
    fn recv_packet(&self) -> DevFuture<'_, Result<Bytes, String>>;
    fn send_packet(&self, pkt: Bytes) -> DevFuture<'_, Result<(), String>>;
    fn if_index(&self) -> Option<u32>;
    fn adapter_name(&self) -> &str;
}

pub struct TunDevice {
    device: Arc<tun_rs::AsyncDevice>,
    if_idx: Option<u32>,
    name: String,
}

impl TunDevice {
    pub fn open(assign: &TunnelAssignConfig) -> Result<Self, String> {
        let vip: Ipv4Addr = assign
            .virtual_ip
            .parse()
            .map_err(|_| format!("invalid assigned virtual IP: {}", assign.virtual_ip))?;
        let name = "StannumVPN".to_string();

        #[allow(unused_mut)]
        let mut builder = tun_rs::DeviceBuilder::new()
            .name(&name)
            .ipv4(vip, assign.prefix_len, None)
            .mtu(assign.mtu);

        let device = builder
            .build_async()
            .map_err(|e| format!("创建虚拟网卡失败（请确认以管理员权限运行）：{e}"))?;
        let if_idx = device.if_index().ok();

        Ok(Self {
            device: Arc::new(device),
            if_idx,
            name,
        })
    }
}

impl PacketDevice for TunDevice {
    fn recv_packet(&self) -> DevFuture<'_, Result<Bytes, String>> {
        let dev = self.device.clone();
        Box::pin(async move {
            let mut buf = vec![0u8; 65_535];
            let n = dev
                .recv(&mut buf)
                .await
                .map_err(|e| format!("TUN 接收失败：{e}"))?;
            buf.truncate(n);
            Ok(Bytes::from(buf))
        })
    }

    fn send_packet(&self, pkt: Bytes) -> DevFuture<'_, Result<(), String>> {
        let dev = self.device.clone();
        Box::pin(async move {
            dev.send(&pkt)
                .await
                .map(|_| ())
                .map_err(|e| format!("TUN 发送失败：{e}"))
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

    fn send_packet(&self, pkt: Bytes) -> DevFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.outbound_tx
                .send(pkt)
                .await
                .map_err(|_| "channel device peer dropped".to_string())
        })
    }

    fn if_index(&self) -> Option<u32> {
        None
    }

    fn adapter_name(&self) -> &str {
        "ChannelDevice"
    }
}
