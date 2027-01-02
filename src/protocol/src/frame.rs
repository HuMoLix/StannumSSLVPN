use std::cell::Cell;

use bytes::{BufMut, Bytes, BytesMut};
use rand::rngs::OsRng;
use rand::RngCore;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::messages::{
    AuthRequest, AuthResponse, ClientTelemetryReport, QuotaSyncPayload, ReasonPayload, ServerHello,
};
use crate::ProtocolError;

pub const PROTOCOL_VERSION: u8 = 5;
/// Standard HTTP/3 ALPN advertised by clients to blend with normal QUIC/H3 traffic.
pub const ALPN_H3: &[u8] = b"h3";
/// Standard HTTP/2 ALPN advertised by clients on TCP/TLS fallback to blend with H2 traffic.
pub const ALPN_H2: &[u8] = b"h2";
/// Standard HTTP/1.1 ALPN used by REST/probe requests.
pub const ALPN_HTTP11: &[u8] = b"http/1.1";

/// RFC 9113 standard HTTP/2 client connection preface (24 bytes).
pub const HTTP2_CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

pub const MAX_FRAME_PAYLOAD: usize = 65_535;
pub const FLAG_PADDED: u8 = 0x01;
/// Data packets at or above this payload size bypass padding so bulk flows run at full wire efficiency.
pub const SMALL_PACKET_PADDING_THRESHOLD: usize = 512;

const CONTROL_HEADER_LEN: usize = 6;
const DATAGRAM_HEADER_LEN: usize = 2;
const SMALL_PADDING_BUCKETS: &[usize] = &[128, 256, 512];
const DEFAULT_SLAB_CAPACITY: usize = 64 * 1024;

const CT_SERVER_HELLO: u8 = 0x01;
const CT_AUTH_REQUEST: u8 = 0x02;
const CT_AUTH_RESPONSE: u8 = 0x03;
const CT_IP_PACKET: u8 = 0x10;
const CT_WG_PACKET: u8 = 0x11;
const CT_PING: u8 = 0x20;
const CT_PONG: u8 = 0x21;
const CT_QUOTA_SYNC: u8 = 0x30;
const CT_TELEMETRY_REPORT: u8 = 0x31;
const CT_KICK: u8 = 0x40;
const CT_DISCONNECT: u8 = 0x41;

const DG_IP_PACKET: u8 = 0x01;
const DG_PING: u8 = 0x02;
const DG_PONG: u8 = 0x03;
const DG_WG_PACKET: u8 = 0x04;

thread_local! {
    static PAD_RNG: Cell<u64> = Cell::new({
        let mut seed = [0u8; 8];
        OsRng.fill_bytes(&mut seed);
        let v = u64::from_le_bytes(seed);
        if v == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            v
        }
    });
}

fn fill_random_padding(dst: &mut [u8]) {
    if dst.is_empty() {
        return;
    }
    PAD_RNG.with(|cell| {
        let mut state = cell.get();
        let mut i = 0;
        while i < dst.len() {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let bytes = state.wrapping_mul(0x2545_f491_4f6c_dd1d).to_le_bytes();
            let take = (dst.len() - i).min(8);
            dst[i..i + take].copy_from_slice(&bytes[..take]);
            i += take;
        }
        cell.set(state);
    });
}

fn compute_padding_len(
    payload_len: usize,
    pad_to_bucket: bool,
    is_data_packet: bool,
    header_len: usize,
    max_frame_len: Option<usize>,
) -> usize {
    if !pad_to_bucket {
        return 0;
    }
    if is_data_packet && payload_len >= SMALL_PACKET_PADDING_THRESHOLD {
        return 0;
    }
    let mut pad_len = 0usize;
    for &bucket in SMALL_PADDING_BUCKETS {
        if payload_len < bucket {
            pad_len = (bucket - payload_len).min(u8::MAX as usize);
            break;
        }
    }
    if let Some(max_len) = max_frame_len {
        let room = max_len.saturating_sub(header_len + payload_len);
        pad_len = pad_len.min(room);
    }
    pad_len
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlFrame {
    ServerHello(ServerHello),
    AuthRequest(AuthRequest),
    AuthResponse(AuthResponse),
    IpPacket(Bytes),
    WgPacket(Bytes),
    Ping {
        seq: u64,
        client_ts_ms: u64,
    },
    Pong {
        seq: u64,
        client_ts_ms: u64,
        server_rx_bytes: u64,
        server_tx_bytes: u64,
    },
    QuotaSync(QuotaSyncPayload),
    TelemetryReport(ClientTelemetryReport),
    Kick(String),
    Disconnect(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatagramFrame {
    IpPacket(Bytes),
    WgPacket(Bytes),
    Ping { seq: u64, client_ts_ms: u64 },
    Pong { seq: u64, client_ts_ms: u64 },
}

fn encode_control_payload(frame: &ControlFrame) -> Result<(u8, Vec<u8>, bool), ProtocolError> {
    let encode_bin = |v: Vec<u8>| v;
    match frame {
        ControlFrame::ServerHello(msg) => Ok((
            CT_SERVER_HELLO,
            encode_bin(postcard::to_allocvec(msg).map_err(|e| ProtocolError::Codec(e.to_string()))?),
            false,
        )),
        ControlFrame::AuthRequest(msg) => Ok((
            CT_AUTH_REQUEST,
            encode_bin(postcard::to_allocvec(msg).map_err(|e| ProtocolError::Codec(e.to_string()))?),
            false,
        )),
        ControlFrame::AuthResponse(msg) => Ok((
            CT_AUTH_RESPONSE,
            encode_bin(postcard::to_allocvec(msg).map_err(|e| ProtocolError::Codec(e.to_string()))?),
            false,
        )),
        ControlFrame::IpPacket(pkt) => Ok((CT_IP_PACKET, pkt.to_vec(), true)),
        ControlFrame::WgPacket(pkt) => Ok((CT_WG_PACKET, pkt.to_vec(), true)),
        ControlFrame::Ping { seq, client_ts_ms } => {
            let mut out = Vec::with_capacity(16);
            out.extend_from_slice(&seq.to_be_bytes());
            out.extend_from_slice(&client_ts_ms.to_be_bytes());
            Ok((CT_PING, out, false))
        }
        ControlFrame::Pong {
            seq,
            client_ts_ms,
            server_rx_bytes,
            server_tx_bytes,
        } => {
            let mut out = Vec::with_capacity(32);
            out.extend_from_slice(&seq.to_be_bytes());
            out.extend_from_slice(&client_ts_ms.to_be_bytes());
            out.extend_from_slice(&server_rx_bytes.to_be_bytes());
            out.extend_from_slice(&server_tx_bytes.to_be_bytes());
            Ok((CT_PONG, out, false))
        }
        ControlFrame::QuotaSync(msg) => Ok((
            CT_QUOTA_SYNC,
            encode_bin(postcard::to_allocvec(msg).map_err(|e| ProtocolError::Codec(e.to_string()))?),
            false,
        )),
        ControlFrame::TelemetryReport(msg) => Ok((
            CT_TELEMETRY_REPORT,
            encode_bin(postcard::to_allocvec(msg).map_err(|e| ProtocolError::Codec(e.to_string()))?),
            false,
        )),
        ControlFrame::Kick(reason) => Ok((
            CT_KICK,
            postcard::to_allocvec(&ReasonPayload {
                reason: reason.clone(),
            })
            .map_err(|e| ProtocolError::Codec(e.to_string()))?,
            false,
        )),
        ControlFrame::Disconnect(reason) => Ok((
            CT_DISCONNECT,
            postcard::to_allocvec(&ReasonPayload {
                reason: reason.clone(),
            })
            .map_err(|e| ProtocolError::Codec(e.to_string()))?,
            false,
        )),
    }
}

fn decode_control_payload(frame_type: u8, payload: &[u8]) -> Result<ControlFrame, ProtocolError> {
    match frame_type {
        CT_SERVER_HELLO => Ok(ControlFrame::ServerHello(
            postcard::from_bytes(payload).map_err(|e| ProtocolError::Codec(e.to_string()))?,
        )),
        CT_AUTH_REQUEST => Ok(ControlFrame::AuthRequest(
            postcard::from_bytes(payload).map_err(|e| ProtocolError::Codec(e.to_string()))?,
        )),
        CT_AUTH_RESPONSE => Ok(ControlFrame::AuthResponse(
            postcard::from_bytes(payload).map_err(|e| ProtocolError::Codec(e.to_string()))?,
        )),
        CT_IP_PACKET => Ok(ControlFrame::IpPacket(Bytes::copy_from_slice(payload))),
        CT_WG_PACKET => Ok(ControlFrame::WgPacket(Bytes::copy_from_slice(payload))),
        CT_PING => {
            if payload.len() != 16 {
                return Err(ProtocolError::MalformedFrame("invalid Ping length"));
            }
            let seq = u64::from_be_bytes(payload[0..8].try_into().unwrap());
            let client_ts_ms = u64::from_be_bytes(payload[8..16].try_into().unwrap());
            Ok(ControlFrame::Ping { seq, client_ts_ms })
        }
        CT_PONG => {
            if payload.len() != 32 {
                return Err(ProtocolError::MalformedFrame("invalid Pong length"));
            }
            let seq = u64::from_be_bytes(payload[0..8].try_into().unwrap());
            let client_ts_ms = u64::from_be_bytes(payload[8..16].try_into().unwrap());
            let server_rx_bytes = u64::from_be_bytes(payload[16..24].try_into().unwrap());
            let server_tx_bytes = u64::from_be_bytes(payload[24..32].try_into().unwrap());
            Ok(ControlFrame::Pong {
                seq,
                client_ts_ms,
                server_rx_bytes,
                server_tx_bytes,
            })
        }
        CT_QUOTA_SYNC => Ok(ControlFrame::QuotaSync(
            postcard::from_bytes(payload).map_err(|e| ProtocolError::Codec(e.to_string()))?,
        )),
        CT_TELEMETRY_REPORT => Ok(ControlFrame::TelemetryReport(
            postcard::from_bytes(payload).map_err(|e| ProtocolError::Codec(e.to_string()))?,
        )),
        CT_KICK => {
            let p: ReasonPayload =
                postcard::from_bytes(payload).map_err(|e| ProtocolError::Codec(e.to_string()))?;
            Ok(ControlFrame::Kick(p.reason))
        }
        CT_DISCONNECT => {
            let p: ReasonPayload =
                postcard::from_bytes(payload).map_err(|e| ProtocolError::Codec(e.to_string()))?;
            Ok(ControlFrame::Disconnect(p.reason))
        }
        other => Err(ProtocolError::UnknownFrameType(other)),
    }
}

fn encode_control_frame_into(
    buf: &mut BytesMut,
    frame: &ControlFrame,
    pad_to_bucket: bool,
) -> Result<(), ProtocolError> {
    // Zero-copy fast path for raw IP / WireGuard tunnel packets (avoids `pkt.to_vec()`).
    let raw_data = match frame {
        ControlFrame::IpPacket(pkt) => Some((CT_IP_PACKET, pkt.as_ref())),
        ControlFrame::WgPacket(pkt) => Some((CT_WG_PACKET, pkt.as_ref())),
        _ => None,
    };
    if let Some((frame_type, payload)) = raw_data {
        if payload.len() > MAX_FRAME_PAYLOAD {
            return Err(ProtocolError::FrameTooLarge(payload.len()));
        }
        let pad_len =
            compute_padding_len(payload.len(), pad_to_bucket, true, CONTROL_HEADER_LEN, None);
        let flags = if pad_len > 0 { FLAG_PADDED } else { 0 };
        buf.reserve(CONTROL_HEADER_LEN + payload.len() + pad_len);
        buf.put_u8(PROTOCOL_VERSION);
        buf.put_u8(frame_type);
        buf.put_u8(flags);
        buf.put_u16(payload.len() as u16);
        buf.put_u8(pad_len as u8);
        buf.extend_from_slice(payload);
        if pad_len > 0 {
            let mut padding = [0u8; 255];
            fill_random_padding(&mut padding[..pad_len]);
            buf.extend_from_slice(&padding[..pad_len]);
        }
        return Ok(());
    }

    let (frame_type, payload, is_data_packet) = encode_control_payload(frame)?;
    if payload.len() > MAX_FRAME_PAYLOAD {
        return Err(ProtocolError::FrameTooLarge(payload.len()));
    }
    let pad_len = compute_padding_len(
        payload.len(),
        pad_to_bucket,
        is_data_packet,
        CONTROL_HEADER_LEN,
        None,
    );
    let flags = if pad_len > 0 { FLAG_PADDED } else { 0 };

    buf.reserve(CONTROL_HEADER_LEN + payload.len() + pad_len);
    buf.put_u8(PROTOCOL_VERSION);
    buf.put_u8(frame_type);
    buf.put_u8(flags);
    buf.put_u16(payload.len() as u16);
    buf.put_u8(pad_len as u8);
    buf.extend_from_slice(&payload);
    if pad_len > 0 {
        let mut padding = [0u8; 255];
        fill_random_padding(&mut padding[..pad_len]);
        buf.extend_from_slice(&padding[..pad_len]);
    }
    Ok(())
}

pub async fn write_control_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &ControlFrame,
    pad_to_bucket: bool,
) -> Result<(), ProtocolError> {
    let mut buf = BytesMut::with_capacity(512);
    encode_control_frame_into(&mut buf, frame, pad_to_bucket)?;
    writer.write_all(&buf).await?;
    writer.flush().await?;
    Ok(())
}

pub async fn write_control_frames_batch<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frames: &[ControlFrame],
    pad_to_bucket: bool,
) -> Result<(), ProtocolError> {
    if frames.is_empty() {
        return Ok(());
    }
    let mut buf = BytesMut::with_capacity(frames.len().saturating_mul(1450).min(64 * 1024));
    for frame in frames {
        encode_control_frame_into(&mut buf, frame, pad_to_bucket)?;
    }
    writer.write_all(&buf).await?;
    writer.flush().await?;
    Ok(())
}

pub async fn read_control_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<ControlFrame, ProtocolError> {
    let mut header = [0u8; CONTROL_HEADER_LEN];
    reader.read_exact(&mut header).await?;

    let version = header[0];
    if version != PROTOCOL_VERSION {
        return Err(ProtocolError::UnsupportedVersion(version));
    }
    let frame_type = header[1];
    let flags = header[2];
    let payload_len = u16::from_be_bytes([header[3], header[4]]) as usize;
    let pad_len = if (flags & FLAG_PADDED) != 0 {
        header[5] as usize
    } else {
        0
    };

    let mut buf = vec![0u8; payload_len + pad_len];
    if !buf.is_empty() {
        reader.read_exact(&mut buf).await?;
    }
    decode_control_payload(frame_type, &buf[..payload_len])
}

/// Cancel-safe buffered reader for `ControlFrame` streams polled inside `tokio::select!`.
///
/// Unlike `read_control_frame` (which calls `read_exact` twice and loses already-consumed
/// bytes if its future is dropped), `ControlFrameReader` persists partial bytes in an
/// internal `BytesMut` and only performs cancel-safe `read_buf` calls.
pub struct ControlFrameReader {
    buf: BytesMut,
}

impl Default for ControlFrameReader {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlFrameReader {
    pub fn new() -> Self {
        Self {
            buf: BytesMut::with_capacity(64 * 1024),
        }
    }

    fn try_decode_buffered(&mut self) -> Result<Option<ControlFrame>, ProtocolError> {
        if self.buf.len() < CONTROL_HEADER_LEN {
            return Ok(None);
        }
        let version = self.buf[0];
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        let frame_type = self.buf[1];
        let flags = self.buf[2];
        let payload_len = u16::from_be_bytes([self.buf[3], self.buf[4]]) as usize;
        if payload_len > MAX_FRAME_PAYLOAD {
            return Err(ProtocolError::FrameTooLarge(payload_len));
        }
        let pad_len = if (flags & FLAG_PADDED) != 0 {
            self.buf[5] as usize
        } else {
            0
        };
        let total_len = CONTROL_HEADER_LEN + payload_len + pad_len;
        if self.buf.len() < total_len {
            return Ok(None);
        }
        let frame_bytes = self.buf.split_to(total_len);
        decode_control_payload(
            frame_type,
            &frame_bytes[CONTROL_HEADER_LEN..CONTROL_HEADER_LEN + payload_len],
        )
        .map(Some)
    }

    pub async fn read_frame<R: AsyncRead + Unpin>(
        &mut self,
        reader: &mut R,
    ) -> Result<ControlFrame, ProtocolError> {
        loop {
            if let Some(frame) = self.try_decode_buffered()? {
                return Ok(frame);
            }
            self.buf.reserve(16 * 1024);
            let n = reader.read_buf(&mut self.buf).await?;
            if n == 0 {
                return Err(ProtocolError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "control stream closed",
                )));
            }
        }
    }

    /// Cancel-safe batch read: awaits the first complete frame, then immediately drains
    /// any additional complete frames already buffered without extra syscalls.
    pub async fn read_frames_batch<R: AsyncRead + Unpin>(
        &mut self,
        reader: &mut R,
        max_frames: usize,
    ) -> Result<Vec<ControlFrame>, ProtocolError> {
        let limit = max_frames.max(1);
        let first = self.read_frame(reader).await?;
        let mut out = Vec::with_capacity(limit.min(64));
        out.push(first);
        while out.len() < limit {
            match self.try_decode_buffered()? {
                Some(frame) => out.push(frame),
                None => break,
            }
        }
        Ok(out)
    }
}

/// Encodes a datagram frame into a reusable `BytesMut` slab to avoid per-packet heap allocations.
pub fn encode_datagram_into(
    slab: &mut BytesMut,
    frame: &DatagramFrame,
    pad_to_bucket: bool,
    max_datagram_len: Option<usize>,
) -> Bytes {
    match frame {
        DatagramFrame::IpPacket(pkt) | DatagramFrame::WgPacket(pkt) => {
            let tag = if matches!(frame, DatagramFrame::WgPacket(_)) {
                DG_WG_PACKET
            } else {
                DG_IP_PACKET
            };
            let pad_len = compute_padding_len(
                pkt.len(),
                pad_to_bucket,
                true,
                DATAGRAM_HEADER_LEN,
                max_datagram_len,
            );
            let needed = DATAGRAM_HEADER_LEN + pkt.len() + pad_len;
            if slab.capacity() < needed {
                *slab = BytesMut::with_capacity(needed.max(DEFAULT_SLAB_CAPACITY));
            }
            slab.put_u8(tag);
            slab.put_u8(pad_len as u8);
            slab.extend_from_slice(pkt);
            if pad_len > 0 {
                let mut padding = [0u8; 255];
                fill_random_padding(&mut padding[..pad_len]);
                slab.extend_from_slice(&padding[..pad_len]);
            }
            slab.split().freeze()
        }
        DatagramFrame::Ping { seq, client_ts_ms } => {
            let needed = DATAGRAM_HEADER_LEN + 16;
            if slab.capacity() < needed {
                *slab = BytesMut::with_capacity(needed.max(DEFAULT_SLAB_CAPACITY));
            }
            slab.put_u8(DG_PING);
            slab.put_u8(0);
            slab.put_u64(*seq);
            slab.put_u64(*client_ts_ms);
            slab.split().freeze()
        }
        DatagramFrame::Pong { seq, client_ts_ms } => {
            let needed = DATAGRAM_HEADER_LEN + 16;
            if slab.capacity() < needed {
                *slab = BytesMut::with_capacity(needed.max(DEFAULT_SLAB_CAPACITY));
            }
            slab.put_u8(DG_PONG);
            slab.put_u8(0);
            slab.put_u64(*seq);
            slab.put_u64(*client_ts_ms);
            slab.split().freeze()
        }
    }
}

pub fn encode_datagram(frame: &DatagramFrame, pad_to_bucket: bool) -> Bytes {
    let mut slab = BytesMut::with_capacity(512);
    encode_datagram_into(&mut slab, frame, pad_to_bucket, None)
}

pub fn decode_datagram(raw: Bytes) -> Result<DatagramFrame, ProtocolError> {
    if raw.len() < DATAGRAM_HEADER_LEN {
        return Err(ProtocolError::MalformedFrame("datagram shorter than header"));
    }
    let frame_type = raw[0];
    let pad_len = raw[1] as usize;
    if raw.len() < DATAGRAM_HEADER_LEN + pad_len {
        return Err(ProtocolError::MalformedFrame("invalid datagram padding length"));
    }
    let payload_end = raw.len() - pad_len;
    let payload = raw.slice(DATAGRAM_HEADER_LEN..payload_end);

    match frame_type {
        DG_IP_PACKET => Ok(DatagramFrame::IpPacket(payload)),
        DG_WG_PACKET => Ok(DatagramFrame::WgPacket(payload)),
        DG_PING => {
            if payload.len() != 16 {
                return Err(ProtocolError::MalformedFrame("invalid datagram Ping length"));
            }
            let seq = u64::from_be_bytes(payload[0..8].try_into().unwrap());
            let client_ts_ms = u64::from_be_bytes(payload[8..16].try_into().unwrap());
            Ok(DatagramFrame::Ping { seq, client_ts_ms })
        }
        DG_PONG => {
            if payload.len() != 16 {
                return Err(ProtocolError::MalformedFrame("invalid datagram Pong length"));
            }
            let seq = u64::from_be_bytes(payload[0..8].try_into().unwrap());
            let client_ts_ms = u64::from_be_bytes(payload[8..16].try_into().unwrap());
            Ok(DatagramFrame::Pong { seq, client_ts_ms })
        }
        other => Err(ProtocolError::UnknownFrameType(other)),
    }
}
