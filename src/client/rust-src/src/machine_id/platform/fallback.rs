use crate::machine_id::MachineFingerprint;

pub fn collect() -> MachineFingerprint {
    MachineFingerprint {
        os_tag: "UNK",
        os_version: std::env::consts::OS.to_string(),
        cpu_id: std::env::consts::ARCH.to_string(),
        mac_id: String::new(),
        bios_id: String::new(),
        machine_guid: String::new(),
    }
}
