use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use stannum_protocol::{AuthMode, ControlFrame, WgTunnelCodec};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{interval, Instant};

use super::audit::FlowAuditCollector;
use super::device::{PacketDevice, TunDevice};
use super::routing::RouteGuard;
use super::transport::{dial_with_fallback, ControlChannel, DialedSession, PacketChannel};
use super::{TunnelDialConfig, TunnelEvent, TunnelHandle, TunnelTelemetrySnapshot};

pub struct DialedTunnel {
    dialed: DialedSession,
    assigned: stannum_protocol::TunnelAssignConfig,
}

impl DialedTunnel {
    pub fn assigned(&self) -> &stannum_protocol::TunnelAssignConfig {
        &self.assigned
    }

    pub fn protocol_label(&self) -> String {
        self.dialed.kind.protocol_label(self.dialed.engine).to_string()
    }

    pub fn abort(self) {
        (self.dialed.close_fn)();
    }
}

/// Stage helper: authenticates and establishes the encrypted transport stream without yet
/// creating or configuring the OS virtual adapter.
pub async fn dial_tunnel(cfg: &TunnelDialConfig) -> Result<DialedTunnel, String> {
    let dialed = dial_with_fallback(cfg, AuthMode::Tunnel)
        .await
        .map_err(|e| e.to_string())?;
    let Some(assigned) = dialed.auth.tunnel.clone() else {
        (dialed.close_fn)();
        return Err("服务端未返回隧道分配参数".to_string());
    };
    Ok(DialedTunnel { dialed, assigned })
}

/// Stage helper: opens the OS TUN/Wintun adapter, installs OS routes/DNS if enabled, emits
/// `TunnelEvent::Connected`, and spawns the packet pump task.
pub async fn attach_tun_and_start(
    dialed: DialedTunnel,
    configure_routes: bool,
    event_tx: mpsc::Sender<TunnelEvent>,
) -> Result<TunnelHandle, String> {
    attach_device_and_start(
        dialed,
        |assign| {
            let dev = TunDevice::open(assign)?;
            Ok(Arc::new(dev) as Arc<dyn PacketDevice>)
        },
        configure_routes,
        event_tx,
    )
    .await
}

/// Attaches a pre-established platform TUN file descriptor (Android `VpnService`) to a dialed
/// session without attempting desktop route mutations (`configure_routes = false`).
pub async fn attach_raw_fd_and_start(
    dialed: DialedTunnel,
    raw_fd: i32,
    event_tx: mpsc::Sender<TunnelEvent>,
) -> Result<TunnelHandle, String> {
    #[cfg(unix)]
    {
        if raw_fd < 0 {
            dialed.abort();
            return Err("无效的 TUN 文件描述符".to_string());
        }
        return attach_device_and_start(
            dialed,
            |assign| {
                // SAFETY: caller detached ownership of `raw_fd` from Android `ParcelFileDescriptor`.
                let dev = unsafe { TunDevice::from_raw_fd(raw_fd, assign.mtu)? };
                Ok(Arc::new(dev) as Arc<dyn PacketDevice>)
            },
            false,
            event_tx,
        )
        .await;
    }
    #[cfg(not(unix))]
    {
        let _ = (raw_fd, event_tx);
        dialed.abort();
        Err("attach_raw_fd_and_start 仅支持 Unix/Android 平台".to_string())
    }
}

async fn attach_device_and_start(
    dialed_tunnel: DialedTunnel,
    device_factory: impl FnOnce(&stannum_protocol::TunnelAssignConfig) -> Result<Arc<dyn PacketDevice>, String>,
    configure_routes: bool,
    event_tx: mpsc::Sender<TunnelEvent>,
) -> Result<TunnelHandle, String> {
    let DialedTunnel { dialed, assigned } = dialed_tunnel;
    let device = match device_factory(&assigned) {
        Ok(d) => d,
        Err(err) => {
            (dialed.close_fn)();
            return Err(err);
        }
    };
    let route_guard = if configure_routes {
        match RouteGuard::install(
            dialed.server_addr.ip(),
            &assigned,
            device.if_index(),
            device.adapter_name(),
        ) {
            Ok(guard) => Some(guard),
            Err(err) => {
                drop(device);
                (dialed.close_fn)();
                return Err(err);
            }
        }
    } else {
        None
    };

    let transport = dialed.kind;
    let protocol_label = transport.protocol_label(dialed.engine).to_string();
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
        dialed.wg,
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
    let dialed = dial_tunnel(&cfg).await?;
    attach_device_and_start(dialed, device_factory, cfg.configure_routes, event_tx).await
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

async fn send_outbound_batch(
    control: &mut dyn ControlChannel,
    packet: &mut Option<Box<dyn PacketChannel>>,
    is_wg: bool,
    batch: Vec<bytes::Bytes>,
) -> Result<(), String> {
    if batch.is_empty() {
        return Ok(());
    }
    let mut overflow = Vec::new();
    if let Some(p) = packet.as_mut() {
        if let Some(max_payload) = p.max_payload_size() {
            let mut dg_batch = Vec::with_capacity(batch.len());
            for pkt in batch {
                if pkt.len() <= max_payload {
                    dg_batch.push(pkt);
                } else {
                    overflow.push(pkt);
                }
            }
            if !dg_batch.is_empty() {
                p.send_batch(&dg_batch).await?;
            }
        } else {
            p.send_batch(&batch).await?;
        }
    } else {
        overflow = batch;
    }
    if !overflow.is_empty() {
        let frames = overflow
            .into_iter()
            .map(|p| {
                if is_wg {
                    ControlFrame::WgPacket(p)
                } else {
                    ControlFrame::IpPacket(p)
                }
            })
            .collect();
        control.send_control_batch(frames).await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_pump(
    mut control: Box<dyn ControlChannel>,
    mut packet: Option<Box<dyn PacketChannel>>,
    mut wg: Option<WgTunnelCodec>,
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
    let mut audit_tick = interval(Duration::from_secs(5));
    audit_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut wg_tick = interval(Duration::from_millis(250));
    wg_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut flow_audit = FlowAuditCollector::new();

    let mut up_bytes: u64 = 0;
    let mut down_bytes: u64 = 0;
    let mut prev_up_bytes: u64 = 0;
    let mut prev_down_bytes: u64 = 0;

    let mut ping_seq: u64 = 0;
    let mut pending_pings: HashMap<u64, Instant> = HashMap::new();
    let mut rtt_ms: Option<u32> = None;
    let mut pings_sent: u64 = 0;
    let mut pings_lost: u64 = 0;

    let mut disconnect_reason: String = String::new();
    let mut unexpected = true;

    // Kick off WireGuard Noise handshake immediately once the TLS channel is authenticated.
    let mut init_failed = false;
    if let Some(codec) = wg.as_mut() {
        if let Some(init_pkt) = codec.initiate_handshake() {
            if send_outbound_batch(control.as_mut(), &mut packet, true, vec![init_pkt])
                .await
                .is_err()
            {
                disconnect_reason = "WireGuard 握手初始化发送失败".to_string();
                init_failed = true;
            }
        }
    }

    if !init_failed {
        loop {
            tokio::select! {
                _ = stop_rx.changed() => {
                    if *stop_rx.borrow() {
                        let final_report = flow_audit.drain_report();
                        if !final_report.flows.is_empty() || final_report.client_mem_total_mb > 0 {
                            let _ = control
                                .send_control(ControlFrame::TelemetryReport(final_report))
                                .await;
                        }
                        let _ = control
                            .send_control(ControlFrame::Disconnect("client disconnect".to_string()))
                            .await;
                        disconnect_reason = "用户断开连接".to_string();
                        unexpected = false;
                        break;
                    }
                }
                _ = audit_tick.tick() => {
                    let report = flow_audit.drain_report();
                    if !report.flows.is_empty() || report.client_mem_total_mb > 0 {
                        if control
                            .send_control(ControlFrame::TelemetryReport(report))
                            .await
                            .is_err()
                        {
                            disconnect_reason = "控制信道遥测上报失败".to_string();
                            break;
                        }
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
                _ = async {
                    if wg.is_some() {
                        wg_tick.tick().await;
                    } else {
                        std::future::pending::<()>().await;
                    }
                } => {
                    if let Some(codec) = wg.as_mut() {
                        if let Some(wire) = codec.tick_timers() {
                            if send_outbound_batch(control.as_mut(), &mut packet, true, vec![wire])
                                .await
                                .is_err()
                            {
                                disconnect_reason = "WireGuard 保活包发送失败".to_string();
                                break;
                            }
                        }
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
                dev_res = device.recv_batch(64) => {
                    match dev_res {
                        Ok(batch) => {
                            let total: u64 = batch.iter().map(|p| p.len() as u64).sum();
                            up_bytes = up_bytes.saturating_add(total);
                            flow_audit.record_outbound(&batch);
                            if let Some(codec) = wg.as_mut() {
                                let mut wire_batch = Vec::with_capacity(batch.len());
                                for ip in &batch {
                                    wire_batch.extend(codec.encapsulate_ip(ip));
                                }
                                if send_outbound_batch(control.as_mut(), &mut packet, true, wire_batch)
                                    .await
                                    .is_err()
                                {
                                    disconnect_reason = "上行隧道数据发送失败".to_string();
                                    break;
                                }
                            } else if send_outbound_batch(control.as_mut(), &mut packet, false, batch)
                                .await
                                .is_err()
                            {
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
                        Some(p) => p.recv_batch(64).await,
                        None => std::future::pending().await,
                    }
                } => {
                    match pkt_res {
                        Ok(batch) => {
                            if let Some(codec) = wg.as_mut() {
                                let mut replies = Vec::new();
                                let mut ip_batch = Vec::with_capacity(batch.len());
                                for wire in &batch {
                                    let out = codec.decapsulate_wire(wire);
                                    replies.extend(out.to_network);
                                    ip_batch.extend(out.to_tunnel);
                                }
                                if !replies.is_empty()
                                    && send_outbound_batch(control.as_mut(), &mut packet, true, replies)
                                        .await
                                        .is_err()
                                {
                                    disconnect_reason = "WireGuard 响应发送失败".to_string();
                                    break;
                                }
                                if !ip_batch.is_empty() {
                                    let total: u64 = ip_batch.iter().map(|p| p.len() as u64).sum();
                                    down_bytes = down_bytes.saturating_add(total);
                                    flow_audit.record_inbound(&ip_batch);
                                    if let Err(err) = device.send_batch(&ip_batch).await {
                                        disconnect_reason = format!("虚拟网卡写入失败：{err}");
                                        break;
                                    }
                                }
                            } else {
                                let total: u64 = batch.iter().map(|p| p.len() as u64).sum();
                                down_bytes = down_bytes.saturating_add(total);
                                flow_audit.record_inbound(&batch);
                                if let Err(err) = device.send_batch(&batch).await {
                                    disconnect_reason = format!("虚拟网卡写入失败：{err}");
                                    break;
                                }
                            }
                        }
                        Err(err) => {
                            disconnect_reason = format!("下行数据报通道中断：{err}");
                            break;
                        }
                    }
                }
                ctrl_res = control.recv_control_batch(64) => {
                    match ctrl_res {
                        Ok(frames) => {
                            let mut ip_batch = Vec::new();
                            let mut wg_replies = Vec::new();
                            let mut wg_ip_batch = Vec::new();
                            let mut should_break = false;

                            for frame in frames {
                                match frame {
                                    ControlFrame::IpPacket(pkt) if wg.is_none() => {
                                        ip_batch.push(pkt);
                                    }
                                    ControlFrame::WgPacket(wire) => {
                                        if let Some(codec) = wg.as_mut() {
                                            let out = codec.decapsulate_wire(&wire);
                                            wg_replies.extend(out.to_network);
                                            wg_ip_batch.extend(out.to_tunnel);
                                        }
                                    }
                                    ControlFrame::Pong { seq, .. } => {
                                        if let Some(sent_at) = pending_pings.remove(&seq) {
                                            rtt_ms = Some(sent_at.elapsed().as_millis() as u32);
                                        }
                                    }
                                    ControlFrame::QuotaSync(quota) => {
                                        let _ = event_tx.try_send(TunnelEvent::QuotaUpdated(quota));
                                    }
                                    ControlFrame::Kick(reason) => {
                                        let _ = event_tx.send(TunnelEvent::Kicked(reason.clone())).await;
                                        disconnect_reason = reason;
                                        unexpected = false;
                                        should_break = true;
                                        break;
                                    }
                                    ControlFrame::Disconnect(reason) => {
                                        disconnect_reason = reason;
                                        should_break = true;
                                        break;
                                    }
                                    _ => {}
                                }
                            }

                            if !ip_batch.is_empty() {
                                let total: u64 = ip_batch.iter().map(|p| p.len() as u64).sum();
                                down_bytes = down_bytes.saturating_add(total);
                                flow_audit.record_inbound(&ip_batch);
                                if let Err(err) = device.send_batch(&ip_batch).await {
                                    disconnect_reason = format!("虚拟网卡写入失败：{err}");
                                    break;
                                }
                            }
                            if !wg_replies.is_empty() {
                                let reply_frames = wg_replies
                                    .into_iter()
                                    .map(ControlFrame::WgPacket)
                                    .collect();
                                if control.send_control_batch(reply_frames).await.is_err() {
                                    disconnect_reason = "WireGuard 响应发送失败".to_string();
                                    break;
                                }
                            }
                            if !wg_ip_batch.is_empty() {
                                let total: u64 = wg_ip_batch.iter().map(|p| p.len() as u64).sum();
                                down_bytes = down_bytes.saturating_add(total);
                                flow_audit.record_inbound(&wg_ip_batch);
                                if let Err(err) = device.send_batch(&wg_ip_batch).await {
                                    disconnect_reason = format!("虚拟网卡写入失败：{err}");
                                    break;
                                }
                            }
                            if should_break {
                                break;
                            }
                        }
                        Err(err) => {
                            disconnect_reason = format!("控制信道断开：{err}");
                            break;
                        }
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
