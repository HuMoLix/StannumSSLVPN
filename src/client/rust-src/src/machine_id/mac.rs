fn parse_mac_bytes(raw: &str) -> Option<[u8; 6]> {
    let cleaned = raw.trim();
    let sep = if cleaned.contains(':') {
        ':'
    } else if cleaned.contains('-') {
        '-'
    } else {
        return None;
    };
    let parts: Vec<&str> = cleaned.split(sep).collect();
    if parts.len() != 6 {
        return None;
    }
    let mut out = [0u8; 6];
    for (slot, part) in out.iter_mut().zip(parts.iter()) {
        if part.len() != 2 || !part.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        *slot = u8::from_str_radix(part, 16).ok()?;
    }
    Some(out)
}

fn format_mac(bytes: [u8; 6]) -> String {
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
    )
}

/// Normalizes MAC addresses, drops zero/multicast entries, and prefers globally unique
/// unicast physical NIC addresses so virtual/VPN adapters do not perturb the machine ID.
pub fn normalize_and_filter_macs(candidates: &[String]) -> String {
    let mut global_unicast = Vec::new();
    let mut local_unicast = Vec::new();

    for raw in candidates {
        let Some(bytes) = parse_mac_bytes(raw) else {
            continue;
        };
        if bytes == [0u8; 6] || (bytes[0] & 0x01) != 0 {
            continue;
        }
        let formatted = format_mac(bytes);
        if (bytes[0] & 0x02) == 0 {
            global_unicast.push(formatted);
        } else {
            local_unicast.push(formatted);
        }
    }

    let mut chosen = if !global_unicast.is_empty() {
        global_unicast
    } else {
        local_unicast
    };
    chosen.sort();
    chosen.dedup();
    chosen.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_filter_normalizes_sorts_and_excludes_virtual() {
        let raw = vec![
            "00-00-00-00-00-00".to_string(),
            "02-42-AC-11-00-02".to_string(), // locally administered (Docker/VPN)
            "01-00-5E-00-00-01".to_string(), // multicast
            "74-56-3c-e1-b4-28".to_string(),
            "14:ac:60:f9:f6:df".to_string(),
            "74:56:3C:E1:B4:28".to_string(), // duplicate
            "invalid".to_string(),
        ];
        assert_eq!(
            normalize_and_filter_macs(&raw),
            "14:AC:60:F9:F6:DF,74:56:3C:E1:B4:28"
        );
    }
}
