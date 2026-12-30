use bytes::{BufMut, Bytes, BytesMut};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::messages::{AuthRequest, AuthResponse, QuotaSyncPayload, ReasonPayload, ServerHello};
use crate::ProtocolError;

pub const PROTOCOL_VERSION: u8 = 1;
pub const ALPN_STP1: &[u8] = b"stannum-stp1";
pub const ALPN_HTTP11: &[u8] = b"http/1.1";
pub const MAX_FRAME_PAYLOAD: usize = 65_535;
pub const FLAG_PADDED: u8 = 0x01;

const CONTROL_HEADER_LEN: usize = 6;
const DATAGRAM_HEADER_LEN: usize = 2;
const PADDING_BUCKETS: &[usize] = &[128, 256, 512, 1024, 1420];

const CT_SERVER_HELLO: u8 = 0x01;
const CT_AUTH_REQUEST: u8 = 0x02;
const CT_AUTH_RESPONSE: u8 = 0x03;
const CT_IP_PACKET: u8 = 0x10;
const CT_PING: u8 = 0x20;
const CT_PONG: u8 = 0x21;
const CT_QUOTA_SYNC: u8 = 0x30;
const CT_KICK: u8 = 0x40;
const CT_DISCONNECT: u8 = 0x41;

const DG_IP_PACKET: u8 = 0x01;
const DG_PING: u8 = 0x02;
const DG_PONG: u8 = 0x03;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlFrame {
    ServerHello(ServerHello),
    AuthRequest(AuthRequest),
    AuthResponse(AuthResponse),
    IpPacket(Bytes),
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
    Kick(String),
    Disconnect(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatagramFrame {
    IpPacket(Bytes),
    Ping { seq: u64, client_ts_ms: u64 },
    Pong { seq: u64, client_ts_ms: u64 },
}

fn compute_padding_len(payload_len: usize, pad_to_bucket: bool) -> usize {
    if !pad_to_bucket {
        return 0;
    }
    for &bucket in PADDING_BUCKETS {
        if payload_len < bucket {
            return (bucket - payload_len).min(u8::MAX as usize);
        }
    }
    0
}

fn encode_control_payload(frame: &ControlFrame) -> Result<(u8, Vec<u8>), ProtocolError> {
    match frame {
        ControlFrame::ServerHello(msg) => Ok((CT_SERVER_HELLO, serde_json::to_vec(msg)?)),
        ControlFrame::AuthRequest(msg) => Ok((CT_AUTH_REQUEST, serde_json::to_vec(msg)?)),
        ControlFrame::AuthResponse(msg) => Ok((CT_AUTH_RESPONSE, serde_json::to_vec(msg)?)),
        ControlFrame::IpPacket(pkt) => Ok((CT_IP_PACKET, pkt.to_vec())),
        ControlFrame::Ping { seq, client_ts_ms } => {
            let mut out = Vec::with_capacity(16);
            out.extend_from_slice(&seq.to_be_bytes());
            out.extend_from_slice(&client_ts_ms.to_be_bytes());
            Ok((CT_PING, out))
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
            Ok((CT_PONG, out))
        }
        ControlFrame::QuotaSync(msg) => Ok((CT_QUOTA_SYNC, serde_json::to_vec(msg)?)),
        ControlFrame::Kick(reason) => Ok((
            CT_KICK,
            serde_json::to_vec(&ReasonPayload {
                reason: reason.clone(),
            })?,
        )),
        ControlFrame::Disconnect(reason) => Ok((
            CT_DISCONNECT,
            serde_json::to_vec(&ReasonPayload {
                reason: reason.clone(),
            })?,
        )),
    }
}

fn decode_control_payload(frame_type: u8, payload: &[u8]) -> Result<ControlFrame, ProtocolError> {
    match frame_type {
        CT_SERVER_HELLO => Ok(ControlFrame::ServerHello(serde_json::from_slice(payload)?)),
        CT_AUTH_REQUEST => Ok(ControlFrame::AuthRequest(serde_json::from_slice(payload)?)),
        CT_AUTH_RESPONSE => Ok(ControlFrame::AuthResponse(serde_json::from_slice(payload)?)),
        CT_IP_PACKET => Ok(ControlFrame::IpPacket(Bytes::copy_from_slice(payload))),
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
        CT_QUOTA_SYNC => Ok(ControlFrame::QuotaSync(serde_json::from_slice(payload)?)),
        CT_KICK => {
            let p: ReasonPayload = serde_json::from_slice(payload)?;
            Ok(ControlFrame::Kick(p.reason))
        }
        CT_DISCONNECT => {
            let p: ReasonPayload = serde_json::from_slice(payload)?;
            Ok(ControlFrame::Disconnect(p.reason))
        }
        other => Err(ProtocolError::UnknownFrameType(other)),
    }
}

pub async fn write_control_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &ControlFrame,
    pad_to_bucket: bool,
) -> Result<(), ProtocolError> {
    let (frame_type, payload) = encode_control_payload(frame)?;
    if payload.len() > MAX_FRAME_PAYLOAD {
        return Err(ProtocolError::FrameTooLarge(payload.len()));
    }
    let pad_len = compute_padding_len(payload.len(), pad_to_bucket);
    let flags = if pad_len > 0 { FLAG_PADDED } else { 0 };

    let mut header = [0u8; CONTROL_HEADER_LEN];
    header[0] = PROTOCOL_VERSION;
    header[1] = frame_type;
    header[2] = flags;
    let len_bytes = (payload.len() as u16).to_be_bytes();
    header[3] = len_bytes[0];
    header[4] = len_bytes[1];
    header[5] = pad_len as u8;

    writer.write_all(&header).await?;
    writer.write_all(&payload).await?;
    if pad_len > 0 {
        let padding = [0u8; 255];
        writer.write_all(&padding[..pad_len]).await?;
    }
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

pub fn encode_datagram(frame: &DatagramFrame, pad_to_bucket: bool) -> Bytes {
    match frame {
        DatagramFrame::IpPacket(pkt) => {
            let pad_len = compute_padding_len(pkt.len(), pad_to_bucket);
            let mut out = BytesMut::with_capacity(DATAGRAM_HEADER_LEN + pkt.len() + pad_len);
            out.put_u8(DG_IP_PACKET);
            out.put_u8(pad_len as u8);
            out.extend_from_slice(pkt);
            if pad_len > 0 {
                out.put_bytes(0, pad_len);
            }
            out.freeze()
        }
        DatagramFrame::Ping { seq, client_ts_ms } => {
            let mut out = BytesMut::with_capacity(DATAGRAM_HEADER_LEN + 16);
            out.put_u8(DG_PING);
            out.put_u8(0);
            out.put_u64(*seq);
            out.put_u64(*client_ts_ms);
            out.freeze()
        }
        DatagramFrame::Pong { seq, client_ts_ms } => {
            let mut out = BytesMut::with_capacity(DATAGRAM_HEADER_LEN + 16);
            out.put_u8(DG_PONG);
            out.put_u8(0);
            out.put_u64(*seq);
            out.put_u64(*client_ts_ms);
            out.freeze()
        }
    }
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
