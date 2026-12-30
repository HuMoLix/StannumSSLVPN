use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use stannum_protocol::{AuthMode, ControlFrame};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{interval, Instant};

use super::device::{PacketDevice, TunDevice};
use super::routing::RouteGuard;
use super::transport::{dial_with_fallback, ControlChannel, PacketChannel};
use super::{TunnelDialConfig, TunnelEvent, TunnelHandle, TunnelTelemetrySnapshot};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub async fn connect_with_device(
    cfg: TunnelDialConfig,
    device_factory: impl FnOnce(&stannum_protocol::TunnelAssignConfig) -> Result<Arc<dyn PacketDevice>, String>,
    event_tx: mpsc::Sender<TunnelEvent>,
) -> Result<TunnelHandle, String> {
    let dialed = dial_with_fallback(&cfg, AuthMode::Tunnel)
        .await
        .map_err(|e| e.to_string())?;

    let assigned = dialed
        .auth
        .tunnel
        .clone()
        .ok_or_else(|| "服务端未返回隧道分配参数".to_string())?;

    let device = device_factory(&assigned)?;
    let route_guard = if cfg.configure_routes {
        Some(RouteGuard::install(
            dialed.server_addr.ip(),
            &assigned,
            device.if_index(),
            device.adapter_name(),
        )?)
    } else {
        None
    };

    let transport = dialed.kind;
    let protocol_label = transport.protocol_label().to_string();
    let session_id = dialed.auth.session_id.clone();

    let _ = event_tx
        .send(TunnelEvent::Connected {
            transport,
            protocol_label,
            session_id: session_id.clone(),
            auth: dialed.auth.clone(),
            assigned: assigned.clone(),
        })
        .await;

    let (stop_tx, stop_rx) = watch::channel(false);
    let task = tokio::spawn(run_pump(
        dialed.control,
        dialed.packet,
        device,
        route_guard,
        dialed.close_fn,
        event_tx,
        stop_rx,
    ));

    Ok(TunnelHandle {
        transport,
        session_id,
        assigned,
        stop_tx,
        task: tokio::sync::Mutex::new(Some(task)),
    })
}

pub async fn connect_tun(
    cfg: TunnelDialConfig,
    event_tx: mpsc::Sender<TunnelEvent>,
) -> Result<TunnelHandle, String> {
    connect_with_device(
        cfg,
        |assign| {
            let dev = TunDevice::open(assign)?;
            Ok(Arc::new(dev) as Arc<dyn PacketDevice>)
        },
        event_tx,
    )
    .await
}

async fn run_pump(
    mut control: Box<dyn ControlChannel>,
    mut packet: Option<Box<dyn PacketChannel>>,
    device: Arc<dyn PacketDevice>,
    mut route_guard: Option<RouteGuard>,
    close_fn: Box<dyn FnOnce() + Send>,
    event_tx: mpsc::Sender<TunnelEvent>,
    mut stop_rx: watch::Receiver<bool>,
) {
    let started_at = Instant::now();
    let mut telemetry_tick = interval(Duration::from_secs(1));
    telemetry_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut ping_tick = interval(Duration::from_secs(2));
    ping_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut up_bytes: u64 = 0;
    let mut down_bytes: u64 = 0;
    let mut prev_up_bytes: u64 = 0;
    let mut prev_down_bytes: u64 = 0;

    let mut ping_seq: u64 = 0;
    let mut pending_pings: HashMap<u64, Instant> = HashMap::new();
    let mut rtt_ms: Option<u32> = None;
    let mut pings_sent: u64 = 0;
    let mut pings_lost: u64 = 0;

    let disconnect_reason: String;
    let mut unexpected = true;

    loop {
        tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() {
                    let _ = control
                        .send_control(ControlFrame::Disconnect("client disconnect".to_string()))
                        .await;
                    disconnect_reason = "用户断开连接".to_string();
                    unexpected = false;
                    break;
                }
            }
            _ = ping_tick.tick() => {
                ping_seq = ping_seq.saturating_add(1);
                pings_sent = pings_sent.saturating_add(1);
                let now = Instant::now();
                pending_pings.retain(|_, sent| {
                    if now.duration_since(*sent) > Duration::from_secs(6) {
                        pings_lost = pings_lost.saturating_add(1);
                        false
                    } else {
                        true
                    }
                });
                pending_pings.insert(ping_seq, now);
                if control
                    .send_control(ControlFrame::Ping {
                        seq: ping_seq,
                        client_ts_ms: now_ms(),
                    })
                    .await
                    .is_err()
                {
                    disconnect_reason = "控制信道心跳发送失败".to_string();
                    break;
                }
            }
            _ = telemetry_tick.tick() => {
                let delta_up = up_bytes.saturating_sub(prev_up_bytes);
                let delta_down = down_bytes.saturating_sub(prev_down_bytes);
                prev_up_bytes = up_bytes;
                prev_down_bytes = down_bytes;
                let loss_pct = if pings_sent > 0 {
                    Some((pings_lost as f64 / pings_sent as f64) * 100.0)
                } else {
                    Some(0.0)
                };
                let _ = event_tx.try_send(TunnelEvent::Telemetry(TunnelTelemetrySnapshot {
                    uptime_sec: started_at.elapsed().as_secs(),
                    rtt_ms,
                    packet_loss_pct: loss_pct,
                    up_bytes,
                    down_bytes,
                    up_kbps: (delta_up as f64 * 8.0) / 1024.0,
                    down_kbps: (delta_down as f64 * 8.0) / 1024.0,
                }));
            }
            dev_res = device.recv_packet() => {
                match dev_res {
                    Ok(pkt) => {
                        up_bytes = up_bytes.saturating_add(pkt.len() as u64);
                        let send_res = if let Some(p) = packet.as_mut() {
                            p.send_packet(pkt).await
                        } else {
                            control.send_control(ControlFrame::IpPacket(pkt)).await
                        };
                        if send_res.is_err() {
                            disconnect_reason = "上行隧道数据发送失败".to_string();
                            break;
                        }
                    }
                    Err(err) => {
                        disconnect_reason = format!("虚拟网卡读取中断：{err}");
                        break;
                    }
                }
            }
            pkt_res = async {
                match packet.as_mut() {
                    Some(p) => p.recv_packet().await,
                    None => std::future::pending().await,
                }
            } => {
                match pkt_res {
                    Ok(pkt) => {
                        down_bytes = down_bytes.saturating_add(pkt.len() as u64);
                        if let Err(err) = device.send_packet(pkt).await {
                            disconnect_reason = format!("虚拟网卡写入失败：{err}");
                            break;
                        }
                    }
                    Err(err) => {
                        disconnect_reason = format!("下行数据报通道中断：{err}");
                        break;
                    }
                }
            }
            ctrl_res = control.recv_control() => {
                match ctrl_res {
                    Ok(ControlFrame::IpPacket(pkt)) => {
                        down_bytes = down_bytes.saturating_add(pkt.len() as u64);
                        if let Err(err) = device.send_packet(pkt).await {
                            disconnect_reason = format!("虚拟网卡写入失败：{err}");
                            break;
                        }
                    }
                    Ok(ControlFrame::Pong { seq, .. }) => {
                        if let Some(sent_at) = pending_pings.remove(&seq) {
                            rtt_ms = Some(sent_at.elapsed().as_millis() as u32);
                        }
                    }
                    Ok(ControlFrame::QuotaSync(quota)) => {
                        let _ = event_tx.try_send(TunnelEvent::QuotaUpdated(quota));
                    }
                    Ok(ControlFrame::Kick(reason)) => {
                        let _ = event_tx.send(TunnelEvent::Kicked(reason.clone())).await;
                        disconnect_reason = reason;
                        unexpected = false;
                        break;
                    }
                    Ok(ControlFrame::Disconnect(reason)) => {
                        disconnect_reason = reason;
                        break;
                    }
                    Ok(_) => {}
                    Err(err) => {
                        disconnect_reason = format!("控制信道断开：{err}");
                        break;
                    }
                }
            }
        }
    }

    if let Some(mut guard) = route_guard.take() {
        guard.rollback();
    }
    drop(device);
    close_fn();

    let _ = event_tx
        .send(TunnelEvent::Disconnected {
            reason: disconnect_reason,
            unexpected,
        })
        .await;
}

impl TunnelHandle {
    pub async fn disconnect(&self) {
        let _ = self.stop_tx.send(true);
        let handle: Option<JoinHandle<()>> = self.task.lock().await.take();
        if let Some(h) = handle {
            let _ = tokio::time::timeout(Duration::from_secs(3), h).await;
        }
    }
}
