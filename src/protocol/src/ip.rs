use std::net::Ipv4Addr;

pub fn ip_version(pkt: &[u8]) -> Option<u8> {
    pkt.first().map(|b| b >> 4)
}

pub fn ipv4_header_len(pkt: &[u8]) -> Option<usize> {
    if ip_version(pkt)? != 4 || pkt.len() < 20 {
        return None;
    }
    let ihl = ((pkt[0] & 0x0f) as usize) * 4;
    if ihl < 20 || pkt.len() < ihl {
        return None;
    }
    Some(ihl)
}

pub fn ipv4_src(pkt: &[u8]) -> Option<Ipv4Addr> {
    let _ = ipv4_header_len(pkt)?;
    Some(Ipv4Addr::new(pkt[12], pkt[13], pkt[14], pkt[15]))
}

pub fn ipv4_dst(pkt: &[u8]) -> Option<Ipv4Addr> {
    let _ = ipv4_header_len(pkt)?;
    Some(Ipv4Addr::new(pkt[16], pkt[17], pkt[18], pkt[19]))
}

pub fn internet_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut chunks = data.chunks_exact(2);
    for chunk in &mut chunks {
        sum += u16::from_be_bytes([chunk[0], chunk[1]]) as u32;
    }
    if let Some(&rem) = chunks.remainder().first() {
        sum += (rem as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// If `req_pkt` is a valid IPv4 ICMP Echo Request (type 8, code 0), builds a matching Echo Reply.
pub fn build_icmp_echo_reply(req_pkt: &[u8]) -> Option<Vec<u8>> {
    let ihl = ipv4_header_len(req_pkt)?;
    if req_pkt[9] != 1 {
        // Not ICMP
        return None;
    }
    let total_len = u16::from_be_bytes([req_pkt[2], req_pkt[3]]) as usize;
    if total_len < ihl + 8 || total_len > req_pkt.len() {
        return None;
    }
    let icmp = &req_pkt[ihl..total_len];
    if icmp[0] != 8 || icmp[1] != 0 {
        // Not Echo Request
        return None;
    }

    let mut reply = req_pkt[..total_len].to_vec();
    // Swap source & destination IPv4 addresses
    let src = [req_pkt[12], req_pkt[13], req_pkt[14], req_pkt[15]];
    let dst = [req_pkt[16], req_pkt[17], req_pkt[18], req_pkt[19]];
    reply[12..16].copy_from_slice(&dst);
    reply[16..20].copy_from_slice(&src);
    reply[8] = 64; // Reset TTL

    // Recompute IPv4 header checksum
    reply[10] = 0;
    reply[11] = 0;
    let ip_ck = internet_checksum(&reply[..ihl]).to_be_bytes();
    reply[10..12].copy_from_slice(&ip_ck);

    // Change ICMP type 8 (Echo Request) -> 0 (Echo Reply) and recompute checksum
    reply[ihl] = 0;
    reply[ihl + 1] = 0;
    reply[ihl + 2] = 0;
    reply[ihl + 3] = 0;
    let icmp_ck = internet_checksum(&reply[ihl..total_len]).to_be_bytes();
    reply[ihl + 2..ihl + 4].copy_from_slice(&icmp_ck);

    Some(reply)
}

/// Constructs a valid IPv4 ICMP Echo Request packet for gateway ping probes and tests.
pub fn build_icmp_echo_request(
    src: Ipv4Addr,
    dst: Ipv4Addr,
    ident: u16,
    seq: u16,
    payload: &[u8],
) -> Vec<u8> {
    let total_len = 20 + 8 + payload.len();
    let mut pkt = vec![0u8; total_len];
    pkt[0] = 0x45; // IPv4, IHL=5 (20 bytes)
    pkt[2..4].copy_from_slice(&(total_len as u16).to_be_bytes());
    pkt[6] = 0x40; // Don't Fragment
    pkt[8] = 64; // TTL
    pkt[9] = 1; // ICMP
    pkt[12..16].copy_from_slice(&src.octets());
    pkt[16..20].copy_from_slice(&dst.octets());

    let ip_ck = internet_checksum(&pkt[..20]).to_be_bytes();
    pkt[10..12].copy_from_slice(&ip_ck);

    pkt[20] = 8; // Echo Request
    pkt[21] = 0;
    pkt[24..26].copy_from_slice(&ident.to_be_bytes());
    pkt[26..28].copy_from_slice(&seq.to_be_bytes());
    pkt[28..].copy_from_slice(payload);

    let icmp_ck = internet_checksum(&pkt[20..]).to_be_bytes();
    pkt[22..24].copy_from_slice(&icmp_ck);
    pkt
}
