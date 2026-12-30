use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::sync::Mutex;

pub struct IpamPool {
    network: u32,
    broadcast: u32,
    prefix_len: u8,
    gateway_ip: Ipv4Addr,
    allocated: Mutex<BTreeSet<u32>>,
}

impl IpamPool {
    pub fn new(cidr: &str, gateway_ip: Ipv4Addr) -> Result<Self, String> {
        let (addr_str, prefix_str) = cidr
            .split_once('/')
            .ok_or_else(|| format!("invalid CIDR '{cidr}'"))?;
        let base: Ipv4Addr = addr_str
            .parse()
            .map_err(|_| format!("invalid CIDR IP '{addr_str}'"))?;
        let prefix_len: u8 = prefix_str
            .parse()
            .map_err(|_| format!("invalid CIDR prefix '{prefix_str}'"))?;
        if !(8..=30).contains(&prefix_len) {
            return Err(format!("subnet prefix /{prefix_len} out of supported range 8..=30"));
        }
        let mask = u32::MAX << (32 - prefix_len);
        let network = u32::from(base) & mask;
        let broadcast = network | !mask;
        let gw_u32 = u32::from(gateway_ip);
        if gw_u32 <= network || gw_u32 >= broadcast {
            return Err(format!("gateway IP {gateway_ip} is outside subnet {cidr}"));
        }
        Ok(Self {
            network,
            broadcast,
            prefix_len,
            gateway_ip,
            allocated: Mutex::new(BTreeSet::new()),
        })
    }

    pub fn prefix_len(&self) -> u8 {
        self.prefix_len
    }

    pub fn gateway_ip(&self) -> Ipv4Addr {
        self.gateway_ip
    }

    pub fn allocate(&self) -> Result<Ipv4Addr, String> {
        let mut set = self
            .allocated
            .lock()
            .map_err(|_| "IPAM lock poisoned".to_string())?;
        let gw = u32::from(self.gateway_ip);
        for candidate in (self.network + 1)..self.broadcast {
            if candidate == gw || set.contains(&candidate) {
                continue;
            }
            set.insert(candidate);
            return Ok(Ipv4Addr::from(candidate));
        }
        Err("地址池已满，暂无可用虚拟 IP".to_string())
    }

    pub fn release(&self, ip: Ipv4Addr) {
        if let Ok(mut set) = self.allocated.lock() {
            set.remove(&u32::from(ip));
        }
    }
}
